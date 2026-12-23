"""Approvals, deferred commits and simulation of BPA 1.0-rc8 (PH-2 step 1c, DEC-091), with the
corrections of 1.0-rc9 (PH-2 step 4a, DEC-101, findings A-1…A-8): pending
changes (STD-TXN-060), approval requirements (STD-LGS-041), separation of duties
(STD-LGS-042), approval evidence (STD-LGS-043) and historical rule simulation
(STD-LGS-044). Mixed into the reference store."""
import copy
import datetime

from . import BpaError
from .canon import canonical, content_id

SIM_CLASS = 'SimulationRun'


def _plus(now, duration):
    from .expr import parse_duration
    us = parse_duration(duration).us
    t = datetime.datetime.strptime(now, '%Y-%m-%dT%H:%M:%S.%fZ') + datetime.timedelta(microseconds=us)
    return t.strftime('%Y-%m-%dT%H:%M:%S.%fZ')


def requirements(decisions):
    """The requirements of the `require` outcomes of a deferred process (STD-LGS-041):
    one item per step, the approval items with their specification."""
    out = []
    for oid, port, r in decisions:
        for step in r.get('steps') or []:
            item = {'step': step, 'object_id': oid, 'port': port}
            if step == 'approval':
                spec = next((e.get('value') for e in r['explanations']
                             if e.get('name') == 'approvals' and isinstance(e.get('value'), dict)), None) or {}
                item['count'] = spec.get('count', 1)
                item['order'] = spec.get('order', 'any')
                for k in ('roles', 'principals', 'incompatible', 'expires_in', 'approvers'):
                    if spec.get(k) is not None:
                        item[k] = spec[k]
            if not any(x['step'] == item['step'] and x['object_id'] == oid for x in out):
                out.append(item)
    return out


DEFAULT_EXPIRY = 'P30D'    # STD-TXN-060 (1.0-rc9): the expiry of a pending change without `expires_in`


class Approvals:

    # ---- deferred commits (STD-TXN-060) ----

    def _defer(self, run, i, p, result, attempt, decisions, saga_key=None):
        """Store the process's changes as a pending change instead of committing them."""
        if not hasattr(self, 'pending_changes'):
            self.pending_changes = {}
        changes = copy.deepcopy(run.uow)
        reqs = requirements(decisions)
        self._approvers(run, reqs)
        pid = p['process_id']
        preview = content_id('ubos.chunk.v1', {'branch': run.branch, 'changes': [
            {k: v for k, v in c.items() if k != 'derivation'} for c in changes]})
        rec = {'pending_change_id': pid, 'target_branch': run.branch, 'changes': changes, 'preview': preview,
               'requirements': reqs, 'approvals': [], 'state': 'pending',
               'initiator': run.context['principal'], 'process_id': pid,
               # 1.0-rc10 (findings B-2, B-4, T-7): what the applying commit needs beyond the
               # changes — the transitions and guard evaluations of the process, the decision
               # table versions it evaluated and the effects it emitted, which are released
               # with the applying commit and not at the request
               'origins': copy.deepcopy(getattr(run, 'origins', None) or {}),       # 1.0-rc12 (finding LV-12)
               'flow': {'transitions': copy.deepcopy(run.transitions), 'guards': copy.deepcopy(run.guards),
                        'tables': copy.deepcopy(run.tables), 'attachments': copy.deepcopy(run.attachments)},
               'effects': copy.deepcopy(run.effects),
               # 1.0-rc11 (finding F-6): the calls the process made before its commit, compensated
               # when the pending change ends without being applied
               'calls': copy.deepcopy(getattr(run, 'connector_calls', None) or []), 'attempt': attempt}
        if run.starts:      # 1.0-rc13 (STD-ISA-056): the instances the applying commit creates, and who started them
            rec['starts'] = {'instances': list(run.starts), 'who': self._wf_who_of(run)}
        if saga_key is not None:        # 1.0-rc11 (finding SG-5): a deferred step process of a saga
            rec['saga_key'] = saga_key
            rec['result'] = copy.deepcopy(result)
            self.saga_waiting[saga_key] = pid
        # 1.0-rc9 (A-4): every pending change expires; without `expires_in` after the default
        exp = [r['expires_in'] for r in reqs if r.get('expires_in')] or [DEFAULT_EXPIRY]
        rec['expires_at'] = min(_plus(self.now, e) for e in exp)
        # 1.0-rc9 (A-1, A-2, A-4): a re-run of the process of an invalidated pending change
        # stores a new pending change linked to it; it needs new approvals and does not
        # outlive the request it re-runs
        if i.get('rerun_of') is not None:
            old = self.pending_changes.get(i['rerun_of'])
            if old is None:
                raise BpaError('IAM.NOT_FOUND', 'unknown pending change')
            if old['state'] == 'pending':
                self._pc_refresh(old)
            if old['state'] != 'invalidated' or old.get('superseded_by'):
                raise BpaError('MODEL.CONSTRAINT_VIOLATED', {'rerun_of': old['pending_change_id'], 'state': old['state']})
            if old['initiator'] != rec['initiator'] or old['target_branch'] != rec['target_branch']:
                raise BpaError('IAM.DENIED', {'rerun_of': old['pending_change_id']})
            rec['supersedes'] = old['pending_change_id']
            rec['expires_at'] = min(rec['expires_at'], old['expires_at'])
            old['superseded_by'] = pid
        self.pending_changes[pid] = rec
        out = self._finish(run, i, p, result, None, 'ok', attempt, hold_effects=True)
        self._pc_event(rec, 'PendingChangeRequested')
        out['pending'] = self._pc_view(rec)
        return out

    def _approvers(self, run, reqs):
        """STD-LGS-041 (1.0-rc12, finding LV-5): the approvers a requirement derives from its
        object — an L1 expression over `this`, the object as the process read it, whose value
        is a principal or a list of principals. They are fixed when the change is requested."""
        from . import expr as _expr
        st = run.state()
        for r in reqs:
            if not r.get('approvers'):
                continue
            o = st['objects'].get(r['object_id'])
            body = self._cur(o['head']) if o else None
            try:
                if body is None:
                    raise BpaError('LOGIC.NULL_ACCESS', 'no object')
                v = _expr.eval_expr({'expr': r['approvers'], 'classes': list(self.decls.values()),
                                     'class': o['class'], 'this': body}, typed_ref=run.typed_ref,
                                    custom=self.value_types)['value']
            except BpaError as e:
                if e.code not in ('LOGIC.TYPE_ERROR', 'LOGIC.NULL_ACCESS', 'LOGIC.UNKNOWN_FIELD'):
                    raise
                v = None
            vs = v if isinstance(v, list) else [v]
            if not vs or any(not isinstance(x, str) or not x for x in vs):
                raise BpaError('RULE.DECISION_REQUIRES', {'approval': 'no_approver', 'object_id': r['object_id'],
                                                          'port': r['port']})
            r['principals'] = list(dict.fromkeys((r.get('principals') or []) + vs))

    def reassign_pending_change(self, i):
        """STD-LGS-041 (1.0-rc12, finding LV-5): a named approver who has not decided passes
        the place in the requirements to another principal."""
        rec = self._pc(i.get('pending_change_id'))
        who, to = i.get('principal'), i.get('to')
        if not isinstance(to, str) or not to:
            raise BpaError('MODEL.DECLARATION_INCOMPLETE', 'a reassignment names the new approver')
        if rec['state'] != 'pending':
            raise self._pc_ended(rec)
        decided = {a['approver'] for a in rec['approvals']} | {a['on_behalf_of'] for a in rec['approvals']
                                                               if a.get('on_behalf_of')}
        places = [n for n, r in enumerate(rec['requirements'])
                  if r['step'] == 'approval' and who in (r.get('principals') or [])]
        if not places or who in decided:
            raise BpaError('IAM.DENIED', {'approval': 'not_eligible', 'principal': who})
        if to in (rec.get('makers') or [rec['initiator']]):
            raise BpaError('IAM.DENIED', {'sod': 'maker_checker', 'principal': to})
        if to in decided:
            raise BpaError('IAM.DENIED', {'sod': 'one_decision_per_principal', 'principal': to})
        for n in places:
            ps = rec['requirements'][n]['principals']
            if to in ps:
                ps.remove(who)
            else:
                ps[ps.index(who)] = to
        item = {'from': who, 'to': to, 'at': self.now, 'requirements': places}
        if i.get('comment'):
            item['comment'] = i['comment']
        rec.setdefault('reassignments', []).append(item)
        self._pc_event(rec, 'PendingChangeReassigned')
        return self._pc_view(rec)

    @staticmethod
    def _pc_ended(rec):
        """STD-TXN-060 (1.0-rc13, finding LV-21): a decision, a withdrawal or a reassignment of
        a pending change that has ended is refused with its state and changes nothing."""
        return BpaError('FLOW.TRANSITION_NOT_ALLOWED', {'pending_change_id': rec['pending_change_id'],
                                                        'state': rec['state']})

    def _pc_event(self, rec, kind):
        """STD-TXN-060 (1.0-rc10, finding B-7): every transition of a pending change emits an
        event with the identifiers and the principals concerned, never the changes."""
        payload = {'pending_change_id': rec['pending_change_id'], 'state': rec['state'],
                   'initiator': rec['initiator'], 'expires_at': rec['expires_at'],
                   'approvers': [a['approver'] for a in rec['approvals'] + (rec.get('voided') or [])]}
        for k in ('invalid_reason', 'supersedes', 'superseded_by', 'cseq'):
            if rec.get(k) is not None:
                payload[k] = rec[k]
        eid = 'pending-change/%s/%s' % (rec['pending_change_id'], kind)
        if kind == 'PendingChangeReassigned':
            payload['reassigned'] = {k: rec['reassignments'][-1][k] for k in ('from', 'to')}
            eid += '/%d' % len(rec['reassignments'])
        self.outbox.append({'effect_id': eid, 'type': kind,
                            'branch': rec['target_branch'], 'payload': payload})

    def _pc_view(self, rec):
        out = {k: copy.deepcopy(rec[k]) for k in ('pending_change_id', 'target_branch', 'preview', 'requirements',
                                                  'approvals', 'state') if k in rec}
        for k in ('expires_at', 'voided', 'changed_since', 'invalid_reason', 'invalid_details', 'cseq',
                  'supersedes', 'superseded_by', 'withdrawn_by', 'withdraw_reason', 'applying_process',
                  'compensations', 'reassignments'):
            if rec.get(k) is not None:
                out[k] = copy.deepcopy(rec[k])
        return out

    def _pc(self, pcid):
        rec = getattr(self, 'pending_changes', {}).get(pcid)
        if rec is None:
            raise BpaError('IAM.NOT_FOUND', 'unknown pending change')
        if rec['state'] == 'pending':
            self._pc_refresh(rec)
        return rec

    def _pc_void(self, rec, reason, details=None):
        rec['state'] = 'invalidated'
        rec['invalid_reason'] = reason
        if details is not None:
            rec['invalid_details'] = details
        if rec['approvals']:
            rec['voided'] = rec['approvals']
            rec['approvals'] = []
        self._pc_event(rec, 'PendingChangeInvalidated')
        self._pc_discard(rec)

    def _pc_discard(self, rec):
        """1.0-rc11 (findings F-6, SG-5): a pending change that ends without being applied
        compensates the calls its process made before the request, last call first, and
        records the outcome of a saga step it stands for."""
        if rec.get('calls'):
            p = dict(self.processes[rec['process_id']])
            self._compensate_calls(rec['calls'], rec['target_branch'], p, rec.get('attempt', 1))
            rec['calls'] = []
            rec['compensations'] = copy.deepcopy(self.processes[rec['process_id']].get('compensations'))
        self._saga_pending_ended(rec)

    def _pc_refresh(self, rec):
        """FR-FLOW-045: expiry, and invalidation when a subject changed since the request."""
        if rec.get('expires_at') and self.now >= rec['expires_at']:
            rec['state'] = 'expired'
            self._pc_event(rec, 'PendingChangeExpired')
            self._pc_discard(rec)
            return
        st = self._state(rec['target_branch'])[0]
        changed = []
        for c in rec['changes']:
            b = c.get('base')
            oid = c.get('object_id')
            if b is None or oid is None:
                continue
            o = st['objects'].get(oid)
            if o is None or o['head'] != b:
                changed.append({'object_id': oid, 'approved': self.versions[b]['body'],
                                'current': self.versions[o['head']]['body'] if o else None})
        if changed:
            rec['changed_since'] = changed
            self._pc_void(rec, 'TXN.HEAD_MOVED')

    def pending_change(self, i):
        return self._pc_view(self._pc(i.get('pending_change_id')))

    def withdraw_pending_change(self, i):
        """STD-TXN-060 (1.0-rc10, finding B-7): the requester takes a pending change back."""
        rec = self._pc(i.get('pending_change_id'))
        who = i.get('principal')
        if rec['initiator'] != who:
            raise BpaError('IAM.DENIED', {'withdraw': 'requester_only', 'principal': who})
        if rec['state'] != 'pending':
            raise self._pc_ended(rec)
        rec['state'] = 'withdrawn'
        rec['withdrawn_by'] = who
        if i.get('reason'):
            rec['withdraw_reason'] = i['reason']
        if rec['approvals']:
            rec['voided'] = rec['approvals']
            rec['approvals'] = []
        self._pc_event(rec, 'PendingChangeWithdrawn')
        self._pc_discard(rec)
        return self._pc_view(rec)

    # ---- delegations (STD-LGS-041, 1.0-rc9) ----

    def delegation(self, i):
        """Register a delegation in the adapter's directory: `delegate` may act for
        `delegator` from `from` until `until` (instants; open when absent)."""
        d, g = i.get('delegator'), i.get('delegate')
        if not isinstance(d, str) or not isinstance(g, str) or not d or not g:
            raise BpaError('MODEL.DECLARATION_INCOMPLETE', 'a delegation names its delegator and its delegate')
        if d == g:
            raise BpaError('MODEL.INVALID_VALUE', 'a principal does not delegate to itself')
        item = {'delegator': d, 'delegate': g}
        for k in ('from', 'until'):
            if i.get(k) is not None:
                item[k] = i[k]
        if 'from' in item and 'until' in item and item['until'] <= item['from']:
            raise BpaError('MODEL.INVALID_VALUE', 'a delegation ends after it starts')
        if not hasattr(self, 'delegations'):
            self.delegations = {}
        # 1.0-rc10 (finding C-11): `revoke` ends the delegation of the pair now
        if i.get('revoke'):
            item = self.delegations.get((d, g))
            if item is None:
                raise BpaError('IAM.NOT_FOUND', 'no delegation of the pair')
            item.setdefault('revoked_at', self.now)
            return dict(item)
        self.delegations[(d, g)] = item
        return dict(item)

    def _delegated(self, delegator, delegate):
        """The delegate holds a valid delegation from the delegator now (DSN-DVM-745)."""
        item = getattr(self, 'delegations', {}).get((delegator, delegate))
        if item is None or ('from' in item and self.now < item['from']):
            raise BpaError('IAM.DENIED', {'approval': 'no_delegation', 'principal': delegate,
                                          'on_behalf_of': delegator})
        ended = min(x for x in (item.get('until'), item.get('revoked_at')) if x) \
            if item.get('until') or item.get('revoked_at') else None
        if ended is not None and self.now >= ended:
            raise BpaError('IAM.DELEGATION_EXPIRED', {'principal': delegate, 'on_behalf_of': delegator,
                                                      'until': ended})

    # ---- approvals (STD-LGS-041…043) ----

    def _duty(self, rec, actors):
        """STD-LGS-042 `incompatible_duty` over the incompatible duties of all requirements:
        the details of the first violation, or None."""
        for req in rec['requirements']:
            # for a change set the duty is checked on the objects its preview changes (1.0-rc10)
            objects = rec['objects'] if rec.get('objects') is not None else [req['object_id']]
            for port in req.get('incompatible') or []:
                for pid, inv in getattr(self, 'invocations', {}).items():
                    prec = self.processes.get(pid)
                    if inv.get('port') == port and prec and prec['state'] == 'committed' and \
                            self._target_oid(inv) in objects and prec['initiator'] in actors:
                        return {'sod': 'incompatible_duty', 'duty': port, 'principal': prec['initiator']}
        return None

    def _approvals_hold(self, rec):
        """The commit-time checks on the approvals (STD-TXN-060): separation of duties, and
        since 1.0-rc10 (finding C-11) the delegations of the approvals given on behalf.
        Returns the error that voids the approvals, or None."""
        actors = [x for a in rec['approvals'] for x in (a['approver'], a.get('on_behalf_of')) if x]
        duty = self._duty(rec, actors)
        if duty:
            return BpaError('IAM.DENIED', duty)
        for a in rec['approvals']:
            if a.get('on_behalf_of'):
                try:
                    self._delegated(a['on_behalf_of'], a['approver'])
                except BpaError as e:
                    return e
        return None

    def _evidence(self, key, rec):
        """STD-LGS-043 (1.0-rc10, findings C-2, C-3, C-7): the approval evidence of a commit made
        on approvals — what was approved, its preview, the approvers and their decisions."""
        approvals = [a for a in rec['approvals'] if a['decision'] == 'approve']
        return [{key: rec['pending_change_id'], 'preview': rec['preview'],
                 'approvers': [a['approver'] for a in approvals],
                 'decisions': [{k: copy.deepcopy(a[k]) for k in ('approver', 'on_behalf_of', 'decision', 'at',
                                                                 'auth_level', 'comment', 'signature', 'step')
                                if a.get(k) is not None} for a in approvals]}]

    def _eligible(self, rec, i, approver):
        """STD-LGS-041 eligibility and STD-LGS-042 separation of duties. Returns the positions
        of the `approval` requirements the approval counts for."""
        obo = i.get('on_behalf_of')
        actors = [approver] + ([obo] if obo else [])
        makers = rec.get('makers') or [rec['initiator']]      # a change set has several (1.0-rc10)
        for a in actors:
            if a in makers:
                raise BpaError('IAM.DENIED', {'sod': 'maker_checker', 'principal': a})
        done = {a['approver'] for a in rec['approvals']} | {a['on_behalf_of'] for a in rec['approvals']
                                                            if a.get('on_behalf_of')}
        for a in actors:
            if a in done:
                raise BpaError('IAM.DENIED', {'sod': 'one_decision_per_principal', 'principal': a})
        duty = self._duty(rec, actors)
        if duty:
            raise BpaError('IAM.DENIED', duty)
        # 1.0-rc9 (A-6): the approval counts for the principal acted for, who must be
        # eligible; the approver holds a valid delegation from it
        principal = approver
        roles = set(i.get('roles') or [])
        if obo:
            self._delegated(obo, approver)
            principal = obo
            roles = set((getattr(self, 'principals', {}).get(obo) or {}).get('roles') or [])
        # 1.0-rc9 (A-7): the approval counts for every requirement its principal is eligible for
        counts_for, sequence = [], True
        approval_reqs = [(n, r) for n, r in enumerate(rec['requirements']) if r['step'] == 'approval']
        for n, req in approval_reqs:
            if (req.get('principals') or req.get('roles')) and principal not in (req.get('principals') or []) \
                    and not roles & set(req.get('roles') or []):
                continue
            counts_for.append(n)
            if req.get('order') == 'sequence' and req.get('principals'):
                k = sum(1 for a in rec['approvals'] if n in a.get('counts_for', ()))
                if req['principals'][k:k + 1] != [principal]:
                    sequence = False
        if approval_reqs and not counts_for:
            raise BpaError('IAM.DENIED', {'approval': 'not_eligible', 'principal': principal})
        if not sequence:
            raise BpaError('IAM.DENIED', {'approval': 'out_of_sequence', 'principal': principal})
        return counts_for

    def _target_oid(self, inv):
        t = inv.get('target')
        if isinstance(t, str) and t.startswith('ubos://'):
            parts = t.split('/')
            st = self._state(inv.get('branch', 'main'))[0]
            return next((k for k, o in st['objects'].items() if o['class'] == parts[3] and o['slug'] == parts[4]), None)
        return t

    def _satisfied(self, rec):
        approvals = [a for a in rec['approvals'] if a['decision'] == 'approve']
        for n, req in enumerate(rec['requirements']):
            if req['step'] == 'approval' and sum(1 for a in approvals if n in a.get('counts_for', ())) < req['count']:
                return False
            if req['step'] == 'second_person' and not approvals:
                return False
            if req['step'] == 'signature' and not any(a.get('signature') for a in approvals):
                return False
        return True

    def _approval_item(self, rec, i):
        """The `DAT-Approval` item of a decision on a pending change or a change set, after
        the checks of STD-LGS-041…043."""
        approver = i.get('approver')
        decision = i.get('decision', 'approve')
        if not isinstance(approver, str) or not approver:
            raise BpaError('MODEL.DECLARATION_INCOMPLETE', 'an approval names its approver')
        if decision not in ('approve', 'reject'):
            raise BpaError('MODEL.INVALID_VALUE', 'decision is approve or reject')
        # 1.0-rc9 (A-3): the request names the preview it decides on; the adapter operation
        # takes the current preview when the vector gives none
        if i.get('preview') is not None and i['preview'] != rec['preview']:
            raise BpaError('IAM.DENIED', {'approval': 'preview_mismatch', 'principal': approver})
        step = 'approval' if any(r['step'] == 'approval' for r in rec['requirements']) else \
            rec['requirements'][0]['step'] if rec['requirements'] else 'approval'
        counts_for = self._eligible(rec, i, approver)
        a = {'approver': approver, 'decision': decision, 'preview': rec['preview'], 'at': self.now,
             'auth_level': i.get('auth_level', 'basic'), 'step': step}
        if step == 'approval':
            a['counts_for'] = counts_for
        for k in ('on_behalf_of', 'comment', 'signature'):
            if i.get(k) is not None:
                a[k] = i[k]
        return a

    def approve(self, i):
        """STD-LGS-043: record an approval or a rejection of a pending change; the final
        approval applies the change in a new process (STD-TXN-060)."""
        rec = self._pc(i.get('pending_change_id'))
        if rec['state'] != 'pending':
            raise self._pc_ended(rec)
        a = self._approval_item(rec, i)
        rec['approvals'].append(a)
        if a['decision'] == 'reject':
            rec['state'] = 'rejected'
            self._pc_event(rec, 'PendingChangeRejected')
            self._pc_discard(rec)
            return self._pc_view(rec)
        if self._satisfied(rec):
            self._apply(rec)
        return self._pc_view(rec)

    def _apply(self, rec):
        """Final approval: a new process re-validates and commits the changes with the
        approval evidence, or the pending change becomes invalidated."""
        # 1.0-rc9 (A-5): separation of duties holds at the commit; an approver or a principal
        # acted for who performed an incompatible duty since its decision voids the approvals.
        # 1.0-rc10 (C-11): so does a delegation that is no longer in force
        problem = self._approvals_hold(rec)
        if problem is not None:
            self._pc_void(rec, problem.code, problem.detail)
            return
        # 1.0-rc10 (B-2, B-4, C-2, T-7): the applying commit applies the transitions of the
        # deferring process, lists its guard evaluations and table versions in the rule
        # binding, carries the approval evidence and releases the effects held since the request
        # 1.0-rc11 (finding SG-5): the timeout of a saga step fences its deferred process
        if rec.get('saga_key') is not None and rec['saga_key'] in self.saga_results:
            # 1.0-rc12 (finding K11-12): a key that holds the `ok` of another process cancels this one
            kind, res = self.saga_results[rec['saga_key']]
            self._pc_void(rec, 'LOGIC.CANCELLED' if kind == 'ok' else res)
            return
        # 1.0-rc11 (finding AL-8): the applying process has an identifier of its own, kept
        # with the pending change so that a resumed application uses the same one
        p = self._process({'kind': 'action', 'initiator': rec['initiator']})
        rec['applying_process'] = p['process_id']
        flow = dict(copy.deepcopy(rec.get('flow') or {}), approvals=self._evidence('pending_change_id', rec))
        try:
            self._check_active(rec['target_branch'])
            self._origins = rec.get('origins')
            ok_before = self._sys_ok
            if rec.get('starts'):
                self._sys_ok = tuple(ok_before) + ('WorkflowInstance',)
            try:
                res, cid = self._do_commit(rec['target_branch'], copy.deepcopy(rec['changes']), p, flow=flow)
            finally:
                self._origins = None
                self._sys_ok = ok_before
        except BpaError as e:
            self._record(p, 'failed')
            if e.code == 'TXN.HEAD_MOVED':
                self._pc_refresh(rec)
            if rec['state'] != 'invalidated':
                self._pc_void(rec, e.code)
            return
        self._record(p, 'committed', (rec['target_branch'], cid))
        p['effects'] = copy.deepcopy(rec.get('effects') or [])
        # erratum F-1 of 1.0-rc10: the items keep the effect identifiers of the deferring
        # process, `<deferring process>/<n>`, as `emit.event` answered them
        self._effects(p, rec['target_branch'], cid, owner=rec['process_id'])
        rec['state'] = 'applied'
        rec['cseq'] = res['cseq']
        self._pc_event(rec, 'PendingChangeApplied')
        self._saga_pending_ended(rec, cid)
        # 1.0-rc13 (STD-ISA-056, DEC-121 item 2): the instances the deferring process started exist
        # by the applying commit and take their first steps after it, in the role of their creator
        for iid in (rec.get('starts') or {}).get('instances', []):
            self.wf_instances.append((rec['target_branch'], iid))
            self._wf_started_by(rec['target_branch'], iid, rec['starts']['who'])
            self._wf_run(rec['target_branch'], iid)

    # ---- simulation (STD-LGS-044) ----

    RULE_CLASSES = ('GovernanceSheet', 'PropertyDecl', 'DecisionTable', 'RuleAttachment')

    def _is_rule(self, cls):
        """1.0-rc10 (finding S5-13): the rule classes and the classes below them."""
        try:
            lin = self._cls(cls)['linearization']
        except BpaError:
            return cls in self.RULE_CLASSES
        return any(c in lin for c in self.RULE_CLASSES)

    def _sim_rerun(self, pid, name, cseq, candidates):
        """One re-run of a historical call on a new sandbox branch: with the candidate rules,
        or without any as the control (1.0-rc10, finding S5-4)."""
        self.create_branch(name, self.invocations[pid].get('branch', 'main'), cseq)
        st = self._state(name)[0]
        changes = []
        for oid, o in candidates or []:
            v = self.versions[o['head']]
            cur = st['objects'].get(oid)
            # the candidates keep their valid time (finding S5-3 of step 5)
            if v['tombstone']:                  # finding S5-5: a rule ended or deleted on the source
                if cur is not None and not self.versions[cur['head']]['tombstone']:
                    changes.append({'op': 'end', 'object_id': oid, 'base': cur['head'],
                                    'valid': {'from': v['valid']['from']}})
            elif cur is None:
                changes.append({'op': 'create', 'object_id': oid, 'class': o['class'], 'slug': o['slug'],
                                'body': v['body'], 'valid': {'from': (o['timeline'] or [[v['valid']['from']]])[0][0]}})
            elif cur['head'] != o['head']:
                changes.append({'op': 'update', 'object_id': oid, 'base': cur['head'], 'body': v['body'],
                                'valid': {'from': v['valid']['from']}})
        if changes:
            self.commit(name, changes)
        # findings S5-14 and S5-2: the recorded request, `defer` included, at the recorded `now`
        inv = copy.deepcopy(self.invocations[pid])
        inv['branch'] = name
        inv['ctx'] = dict(inv.get('ctx') or {}, profile='simulation')
        saved_now, self.now = self.now, self.journals[pid]['context']['now']
        try:
            out = self.execute(inv)
            return {'outcome': 'pending' if out.get('pending') else 'committed', 'result_hash': content_id('ubos.chunk.v1', out.get('result'))}
        except BpaError as e:
            return {'outcome': 'failed', 'error': e.code}
        finally:
            self.now = saved_now

    def simulate(self, i):
        """FR-RULE-071…073: re-run the historical port calls of a window on sandbox branches
        with the candidate rules of the source branch, compare the outcomes with those of a
        control re-run without them, within a budget, and store the run as an object."""
        source, target = i.get('source'), i.get('target', 'main')
        self._branch(source)
        self._check_active(target)              # 1.0-rc10 (finding S5-12)
        frm, to = i.get('from'), i.get('to')
        budget = (i.get('budget') or {}).get('processes')
        if not isinstance(budget, int) or budget < 1:
            raise BpaError('MODEL.DECLARATION_INCOMPLETE', 'a simulation has a budget of processes')
        rid = i.get('run_id')
        if not isinstance(rid, str):
            raise BpaError('MODEL.DECLARATION_INCOMPLETE', 'run_id')
        if i.get('change_set') is not None:     # 1.0-rc10 (finding S5-8): before anything runs
            cs, _, cbody = self._cs(i['change_set'])
            if cs['target'] != target or cbody.get('source') != source:
                raise BpaError('MODEL.INVALID_VALUE', {'change_set': i['change_set']})
        sel = i.get('select') or {}
        # the historical port calls of the window on the target, in commit order
        procs = []
        for pid, inv in getattr(self, 'invocations', {}).items():
            prec = self.processes.get(pid)
            if inv.get('port') is None or inv.get('branch', 'main') != target or prec is None:
                continue
            if sel.get('port') and inv['port'] != sel['port']:
                continue
            commits = [c for b, c in prec['commits'] if b == target]
            when = self.journals[pid]['context']['now'][:10]
            if (frm and when < frm) or (to and when >= to):
                continue
            procs.append((when, commits[0] if commits else None, pid))
        procs.sort(key=lambda x: (x[0], self.commits[x[1]]['cseq'] if x[1] is not None else -1, x[2]))
        src = self._state(source)[0]
        candidates = sorted((oid, o) for oid, o in src['objects'].items() if self._is_rule(o['class']))
        rule_versions = [o['head'] for _, o in candidates]
        outbox, results, covered = len(self.outbox), [], []
        saved = (copy.deepcopy(self.processes), dict(getattr(self, 'journals', {})),
                 dict(getattr(self, 'invocations', {})), dict(getattr(self, 'meterings', {})),
                 copy.deepcopy(getattr(self, 'pending_changes', {})))
        try:
            for n, (when, cid, pid) in enumerate(procs[:budget], 1):
                actual = self._outcome_of(pid)
                cseq = self.commits[cid]['cseq'] - 1 if cid is not None else self.commits[self.branches[target]['head']]['cseq']
                control = self._sim_rerun(pid, 'sandbox/sim-%s-%d-control' % (rid[:8], n), cseq, None)
                sim = self._sim_rerun(pid, 'sandbox/sim-%s-%d' % (rid[:8], n), cseq, candidates)
                item = {'process_id': pid, 'date': when, 'actual': actual, 'control': control, 'simulated': sim,
                        'changed': control != sim}
                results.append(item)
                covered.append(when)
        finally:
            del self.outbox[outbox:]
            self.processes, self.journals, self.invocations, self.meterings = saved[:4]
            if hasattr(self, 'pending_changes'):
                self.pending_changes = saved[4]
        coverage = {'processes': len(results), 'selected': len(procs), 'complete': len(results) == len(procs)}
        if covered:
            coverage['from'], coverage['to'] = covered[0], covered[-1]
        body = {'source': source, 'target': target, 'window': {'from': frm, 'to': to}, 'budget': {'processes': budget},
                'rule_versions': rule_versions, 'coverage': coverage,
                'results': results, 'changed': sum(1 for r in results if r['changed'])}
        if i.get('change_set') is not None:
            body['change_set'] = i['change_set']
        self._sim_op = True
        try:
            self.commit(target, [{'op': 'create', 'object_id': rid, 'class': SIM_CLASS, 'slug': 'sim-%s' % rid[:8],
                                  'body': body}])
        finally:
            self._sim_op = False
        if i.get('change_set') is not None:
            cs, _, cbody = self._cs(i['change_set'])
            cbody = dict(cbody, simulations=list(cbody.get('simulations') or []) + [rid])
            self._cs_write(i['change_set'], cbody)
        out = dict(body, run_id=rid)
        out.pop('rule_versions')
        return out

    def _outcome_of(self, pid):
        j = self.journals[pid]
        if self.processes[pid]['state'] == 'committed':
            return {'outcome': 'pending' if pid in getattr(self, 'pending_changes', {}) else 'committed', 'result_hash': j['outputs']['result_hash']}
        out = {'outcome': 'failed'}
        if j['outputs'].get('error') is not None:   # 1.0-rc10 (finding S5-1)
            out['error'] = j['outputs']['error']
        return out

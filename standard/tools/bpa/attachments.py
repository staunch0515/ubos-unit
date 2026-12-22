"""Rule attachments of BPA 1.0-rc10 (PH-2 step 6a, DEC-105, finding M-1 of PH-2 step 5;
STD-LGS-046): the attachment of a governance sheet or a decision table to a scope for a
valid-time period, the gate of attached sheets in the cascade, the choice of the version of
an attached table, the attachment versions of the rule binding (STD-TIME-040), the event at
the end of a period and the queries `attachments` and `rule_scope`. Mixed into the
reference store."""
from . import BpaError

ATTACHMENT = 'RuleAttachment'
SHEET = 'GovernanceSheet'
ENDED = 'RuleAttachmentEnded'
SCOPE_KEYS = ('vaes', 'branch_kinds', 'classes')


def _invalid(msg):
    return BpaError('MODEL.INVALID_VALUE', msg)


def _lt(a, b):
    """a < b for period bounds, None meaning open."""
    return b is None or (a is not None and a < b)


class Attachments:

    # ---- the attachments of a state ----

    def _att_objects(self, st):
        """The attachment objects of a state, ended ones included: `[(object id, object, body)]`.
        The rule of an attachment never changes, so the head version tells it."""
        out = []
        for oid in sorted(st['objects']):
            o = st['objects'][oid]
            if o['class'] == ATTACHMENT:
                out.append((oid, o, self.versions[o['head']]['body']))
        return out

    def _att_of(self, st, rule):
        return [(aid, o, b) for aid, o, b in self._att_objects(st) if b.get('rule') == rule]

    def _att_ctx(self, branch, ctx=None):
        from .store import branch_kind
        ctx = dict(ctx or {})
        ctx.setdefault('vae', self.TENANT)
        ctx.setdefault('branch_kind', branch_kind(branch))
        return ctx

    def _att_includes(self, scope, ctx, lin):
        scope = scope or {}
        if scope.get('vaes') and ctx.get('vae') not in scope['vaes']:
            return False
        if scope.get('branch_kinds') and ctx.get('branch_kind') not in scope['branch_kinds']:
            return False
        if lin is not None and scope.get('classes') and not (set(scope['classes']) & set(lin)):
            return False
        return True

    def _att_in_force(self, st, rule, asof, ctx, lin):
        """`(attached, [(attachment id, segment, body)])`: whether any attachment names the
        rule, and those in force at `asof` whose scope includes the context."""
        from .store import tl_at
        named = self._att_of(st, rule)
        found = []
        for aid, o, _ in named:
            seg = tl_at(o['timeline'], asof)
            if seg is None:
                continue
            body = self.versions[seg[2]]['body']
            if self._att_includes(body.get('scope'), ctx, lin):
                found.append((aid, seg, body))
        return bool(named), found

    def _att_bind(self, version):
        for s in (getattr(self, '_att_bound', None), getattr(self, '_run_attachments', None)):
            if s is not None and version not in s:
                s.append(version)

    def _sheet_attached_ok(self, st, sid, asof, ctx, branch, lin):
        """STD-LGS-046: a sheet no attachment names applies by itself; an attached sheet
        applies only where an attachment in force includes the context. Returns
        `(applies, attachment versions)`."""
        attached, found = self._att_in_force(st, sid, asof, self._att_ctx(branch, ctx), lin)
        if not attached:
            return True, []
        return bool(found), sorted(seg[2] for _, seg, _ in found)

    def _table_version(self, st, oid, o, asof, branch, ctx=None):
        """The version of a decision table an evaluation takes at `asof` (STD-LGS-046): of an
        attached table, the version its attachment of the highest priority pins, or its own
        version valid at `asof`; `QRY.NOT_FOUND_AT_TIME` when there is none."""
        from .store import tl_at
        attached, found = self._att_in_force(st, oid, asof, self._att_ctx(branch, ctx), None) \
            if branch is not None else (False, [])
        if attached:
            if not found:
                raise BpaError('QRY.NOT_FOUND_AT_TIME', {'table': oid, 'asof': asof,
                                                         'attachment': 'no attachment of the table is in force for the context'})
            aid, seg, body = max(found, key=lambda x: (x[2].get('priority') or 0, x[1][0], x[0]))
            self._att_bind(seg[2])
            if body.get('version'):
                return body['version']
        seg = tl_at(o['timeline'], asof)
        if seg is None:
            raise BpaError('QRY.NOT_FOUND_AT_TIME', 'no version of the table at asof')
        return seg[2]

    # ---- the check of a commit ----

    def _check_attachments(self, view, st):
        """The attachments a commit writes: `rule` names a governance sheet or a decision
        table of the state and does not change, the scope is well formed, a table takes no
        `classes`, and a pinned `version` is a version of the table."""
        for oid, vh in self._written:
            v = self.versions[vh]
            if v['class'] != ATTACHMENT or v['tombstone']:
                continue
            body = v['body']
            old = view['objects'].get(oid)
            if old is not None and self.versions[old['head']]['body'].get('rule') != body.get('rule'):
                raise _invalid('the rule of an attachment does not change')
            r = st['objects'].get(body.get('rule'))
            sheet = r is not None and r['class'] == SHEET
            table = r is not None and self._is_table(r['class'])
            if not (sheet or table):
                raise BpaError('MODEL.REFERENCE_INVALID', {'rule': body.get('rule'),
                                                           'message': 'rule names a governance sheet or a decision table'})
            scope = body.get('scope')
            if scope is not None:
                if not isinstance(scope, dict) or any(k not in SCOPE_KEYS for k in scope):
                    raise _invalid('scope is {vaes?, branch_kinds?, classes?}')
                for k, x in scope.items():
                    if not isinstance(x, list) or not all(isinstance(n, str) and n for n in x):
                        raise _invalid('scope.%s is a list of names' % k)
                if table and scope.get('classes'):
                    raise _invalid('the attachment of a table has no classes')
                for c in scope.get('classes') or []:
                    if c not in self.decls:
                        raise _invalid('scope.classes names an unknown class %s' % c)
            pin = body.get('version')
            if pin is not None:
                pv = self.versions.get(pin)
                if not table or pv is None or pv['object_id'] != body['rule'] or pv['tombstone']:
                    raise _invalid('version is not a version of the table')

    def _may_apply_together(self, st, a, b):
        """STD-LGS-022 since 1.0-rc10 (finding M-11): two sheets can apply together unless
        their attachments keep them apart — an attached sheet without a period never applies,
        and two attached sheets apply together only where two of their periods overlap with
        scopes that do not exclude each other."""
        def periods(sid):
            named = self._att_of(st, sid)
            if not named:
                return None
            return [(f, t, self.versions[vh]['body'].get('scope') or {}) for _, o, _ in named for f, t, vh in o['timeline']]
        pa, pb = periods(a), periods(b)
        if pa is None and pb is None:
            return True
        if pa == [] or pb == []:
            return False
        if pa is None or pb is None:
            return True
        for fa, ta, sa in pa:
            for fb, tb, sb in pb:
                if not (_lt(fa, tb) and _lt(fb, ta)):
                    continue
                if all(not (sa.get(k) and sb.get(k)) or set(sa[k]) & set(sb[k]) for k in ('vaes', 'branch_kinds')):
                    return True
        return False

    # ---- the end of a period (FR-RULE-062) ----

    def _att_ends(self, branch, st, result):
        """An end the clock has reached is an event of the commit; a later end waits for
        the clock (`_tick`)."""
        for oid in result['versions']:
            o = st['objects'].get(oid)
            if o is None or o['class'] != ATTACHMENT:
                continue
            rule = self.versions[o['head']]['body'].get('rule')
            ends = [t for n, (f, t, _) in enumerate(o['timeline'])
                    if t is not None and not any(f2 == t for f2, _, _ in o['timeline'])]
            # 1.0-rc11 (DEC-107, finding AL-5): an end is released once; when the same end is
            # written again after it was taken back, the identifier carries the commit
            # sequence number
            if not hasattr(self, 'att_seen'):
                self.att_seen = {}
            now_ends = set(ends) if o['timeline'] else {None}
            before = self.att_seen.get((branch, oid), set())
            self.att_seen[(branch, oid)] = now_ends
            if not o['timeline'] and None not in before:
                self._att_ended(branch, oid, rule, None, result.get('cseq'))
            for t in ends:
                if t in before:
                    continue
                if t <= self._today():
                    self._att_ended(branch, oid, rule, t, result.get('cseq'))
                elif ('end', branch, oid, t) not in [s['key'] for s in self.schedule]:
                    self.schedule.append({'key': ('end', branch, oid, t), 'class': ATTACHMENT, 'rule': rule})

    def _att_ended(self, branch, oid, rule, to, cseq=None):
        eid = 'attachment-ended/%s/%s/%s' % (branch, oid, to or 'withdrawn')
        if not hasattr(self, 'att_released'):
            self.att_released = set()
        if eid in self.att_released:
            if cseq is None:
                return
            eid = '%s/%d' % (eid, cseq)
        self.att_released.add(eid)
        payload = {'rule': rule}
        if to is not None:
            payload['valid_to'] = to
        self.outbox.append({'effect_id': eid, 'type': ENDED, 'branch': branch, 'object_id': oid, 'payload': payload})

    def _att_tick(self, s):
        """A scheduled end: True while it stays scheduled."""
        _, branch, oid, t = s['key']
        if t > self._today():
            return True
        o = self._view(branch, self.branches[branch]['head'])[0]['objects'].get(oid)
        if o and any(st == t for _, st, _ in o['timeline']) and not any(f == t for f, _, _ in o['timeline']):
            self._att_ended(branch, oid, s['rule'], t)
        return False

    # ---- queries (FR-RULE-063) ----

    def _rule_object(self, st, ref):
        oid = self._resolve(st, ref) if isinstance(ref, str) and ref.startswith('ubos://') else ref
        o = st['objects'].get(oid) if isinstance(oid, str) else None
        if o is None or not (o['class'] == SHEET or self._is_table(o['class'])):
            raise BpaError('IAM.NOT_FOUND', 'unknown rule')
        return oid, o

    def _att_items(self, st, rule, asof, history):
        out = []
        for aid, o, head in self._att_objects(st):
            if rule is not None and head.get('rule') != rule:
                continue
            for f, t, vh in o['timeline']:
                now = not asof < f and _lt(asof, t)
                if not history and not now:
                    continue
                b = self.versions[vh]['body']
                out.append({'attachment': aid, 'version': vh, 'rule': b['rule'], 'scope': b.get('scope') or {},
                            'rule_version': b.get('version'), 'priority': b.get('priority') or 0,
                            'valid_from': f, 'valid_to': t, 'in_force': now})
        return sorted(out, key=lambda x: (x['rule'], x['valid_from'], x['attachment']))

    def attachments(self, i):
        """`attachments {branch, rule?, asof?, history?}`: the attachments in force at `asof`
        (default: today), of one rule or of all; with `history`, every period."""
        st = self._state(i.get('branch', 'main'), i)[0]
        asof = i.get('asof') or self._today()
        rule = self._rule_object(st, i['rule'])[0] if i.get('rule') is not None else None
        return {'asof': asof, 'attachments': self._att_items(st, rule, asof, i.get('history') is True)}

    def rule_scope(self, i):
        """`rule_scope {branch, rule, asof?, class?, vae?, branch_kind?}`: where a rule is
        effective at `asof` — its own scope, whether it is attached, the attachments in
        force — and whether it applies in one context."""
        from .store import tl_at
        branch = i.get('branch', 'main')
        st = self._state(branch, i)[0]
        asof = i.get('asof') or self._today()
        rule, o = self._rule_object(st, i.get('rule'))
        sheet = o['class'] == SHEET
        ctx = self._att_ctx(branch, {k: i[k] for k in ('vae', 'branch_kind') if i.get(k) is not None})
        lin = self._cls(i['class'])['linearization'] if sheet and i.get('class') else None
        seg = tl_at(o['timeline'], asof)
        own = None
        if seg is not None and sheet:
            own = self.versions[seg[2]]['body'].get('scope')
        attached = bool(self._att_of(st, rule))
        in_force = [a for a in self._att_items(st, rule, asof, False)]
        applies = seg is not None and not self.versions[seg[2]]['tombstone'] and self._att_includes(own, ctx, lin) and (
            not attached or any(self._att_includes(a['scope'], ctx, lin) for a in in_force))
        return {'rule': rule, 'rule_class': o['class'], 'asof': asof, 'rule_version': seg[2] if seg else None,
                'own_scope': own, 'attached': attached, 'attachments': in_force, 'applies': applies}

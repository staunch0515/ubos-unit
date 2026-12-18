"""Vector cases of BPA 1.0-rc10 (PH-2 step 6a, DEC-105): the corrections of the findings
S-1…S-6 (sagas, `verify/models/reports/` §7.4), of PH-2 step 4 (`verify/reports/ph2-4/` §3)
and of PH-2 step 5 (`verify/reports/ph2-5/` §3). The module is generated last, so the vectors
of the earlier releases keep their identifiers. Not required of the PH-0 prototype."""
from .common import uid, NOW, create
from .sheets import op
from . import workflows as wf

T1 = '2026-03-15T10:05:00.000000Z'
T2 = '2026-03-15T10:10:00.000000Z'


def sagas(g):
    BR, A1, A2, S1, URI1, URI2 = wf.BR, wf.A1, wf.A2, wf.S1, wf.URI1, wf.URI2
    step, saga, run, rd, now = wf.step, wf.saga, wf.run, wf.rd, wf.now

    def SG(desc, sg, steps, also=()):
        g.vector('STD-TXN-081', desc, setup=[now(NOW), {'op': 'load_genesis', 'input': {'classes': wf.WF_CLASSES}},
                                             {'op': 'create_branch', 'input': {'name': BR, 'from': 'main'}},
                                             wf.commit([wf.WFA, wf.ACC1, wf.ACC2]), wf.commit([sg], label='s')],
                 steps=steps, prototype=False, also=also)

    def timed(on_timeout=None, **kw):
        last = dict(step('transfer', 'credit', URI2, 30, {'target': URI2, 'port': 'debit', 'params': {'amount': 30}}),
                    timeout='PT5M')
        if on_timeout:
            last['on_timeout'] = on_timeout
        return saga([wf.SAGA_STEPS[0], last], **kw)

    def late(name, phase='forward', attempt=1, port='credit', target=URI2, amount=30):
        return op('execute', None, None, branch=BR, target=target, port=port, params={'amount': amount},
                  process={'kind': 'job', 'saga': S1, 'saga_step': {'step': name, 'attempt': attempt, 'phase': phase}})

    # S-2: recorded outcomes
    SG('the outcome of every step process is recorded once under its key; a failed attempt is recorded',
       saga(wf.SAGA_STEPS + [step('notify', 'fail')]), [run()])
    SG('forward recovery records every failed attempt; each retry is a new attempt',
       saga([step('notify', 'fail')], recovery='forward', max_attempts=2), [run()])
    SG('a repeated invocation under a key that has an outcome does nothing', saga(wf.SAGA_STEPS),
       [run(), late('transfer'), rd(A2)])
    # S-1, S-4: timeouts
    SG('a timeout that passes before the step answers is recorded first under the key of the attempt; '
       'the step is then handled as failed and the completed steps are compensated',
       timed(), [run(interrupt_after=5), now(T1), run(), rd(A1), rd(A2)])
    SG('a step process invoked after its attempt timed out finds the key taken and does nothing',
       timed(), [run(interrupt_after=5), now(T1), run(), late('transfer'), rd(A2)])
    SG('a timeout that passes after the step process committed is void: the saga continues with the recorded outcome',
       timed(), [run(interrupt_after=6), now(T1), run(), rd(A2)])
    SG('a timeout does not pass before its duration', timed(),
       [run(interrupt_after=5), now('2026-03-15T10:04:59.000000Z'), run(), rd(A2)])
    SG('a step that declares escalation ends the saga escalated when it times out; nothing is compensated',
       timed('escalate'), [run(interrupt_after=5), now(T1), run(), rd(A1), rd(S1), run(label='again')])
    SG('a limit termination of a step that declares escalation ends the saga escalated',
       saga([wf.SAGA_STEPS[0], dict(step('wait', 'spin'), on_timeout='escalate')]), [run(), rd(A1)])
    SG('under forward recovery a timed-out attempt is followed by the next attempt',
       timed(recovery='forward', max_attempts=2), [run(interrupt_after=5), now(T1), run(), rd(A2)])
    # S-6: compensations
    give = step('give', 'credit', URI2, 5, {'target': URI2, 'port': 'debit', 'params': {'amount': 50}})
    SG('a failed compensation is retried under a new attempt up to max_attempts',
       saga([give, step('stop', 'fail')], max_attempts=2),
       [run(interrupt_after=8), op('read', 'r', None, branch=BR, object_id=A2),
        wf.commit([{'op': 'update', 'object_id': A2, 'base': {'$ref': 'r/version_hash'}, 'body': {'balance': '100'}}]),
        run(), rd(A2)])
    SG('a compensation that fails max_attempts times ends the saga failed',
       saga([give, step('stop', 'fail')], max_attempts=2), [run(), rd(A2)])
    SG('the timeout of a step applies to its compensation: a timed-out compensation is fenced and retried',
       saga([dict(give, timeout='PT5M'), step('stop', 'fail')], max_attempts=2),
       [run(interrupt_after=7), now(T1), run(), late('give', 'compensate', port='debit', amount=50), rd(S1)])
    SG('a compensation that times out on a step that declares escalation ends the saga escalated',
       saga([dict(give, timeout='PT5M', on_timeout='escalate'), step('stop', 'fail')]),
       [run(interrupt_after=7), now(T1), run()])
    SG('the commit of a saga with a step without a compensation that another step follows returns a warning',
       saga(wf.SAGA_STEPS),
       [wf.commit([saga([step('mark', 'credit', URI2, 5), step('stop', 'fail')], n=301, slug='partial')])])
    # declarations
    def S(desc, sg, error):
        g.vector('STD-TXN-081', desc, setup=[now(NOW), {'op': 'load_genesis', 'input': {'classes': wf.WF_CLASSES}},
                                             {'op': 'create_branch', 'input': {'name': BR, 'from': 'main'}}],
                 steps=[wf.commit([sg], error=error)], prototype=False)
    S('the timeout of a saga step is a positive duration',
      saga([dict(step('a', 'credit', amount=1), timeout='PT0S')]), 'MODEL.INVALID_VALUE')
    S('on_timeout is fail or escalate',
      saga([dict(step('a', 'credit', amount=1), on_timeout='compensate')]), 'MODEL.INVALID_VALUE')


def approvals(g):
    from . import approvals as ap, flow, history as hi
    from .rules import CLASSES as RULE_CLASSES, BR, FB, SHEET, APPROVER
    from .sheets import sheet
    from .execution import asset, fn
    ex, approve, pending, read, commit = ap.ex, ap.approve, ap.pending, ap.read, ap.commit
    MAKER, CHECKER, CHECKER2, PC, cs = ap.MAKER, ap.CHECKER, ap.CHECKER2, ap.PC, hi.cs
    CHECKER3 = 'did:ubos:acme:01900000-0000-7000-8000-000000000023'
    SETUP = [{'op': 'set_now', 'input': {'now': NOW}}]

    from .common import cls, field
    from .model import port
    account = cls('Account', [field('name', 'text', True), field('balance', 'decimal'), field('status', 'text')],
                  ports=[port('rename', 'acme.acct#rename', params=[field('name', 'text', True)]),
                         dict(port('close', 'acme.acct#close'), emits=['AccountClosed'])],
                  events=[{'name': 'AccountClosed', 'description': 'an account was closed'}])
    CLASSES = [account if c['name'] == 'Account' else c for c in RULE_CLASSES]

    def S(clause, desc, steps, classes=None, also=()):
        g.vector(clause, desc, setup=SETUP + [{'op': 'load_genesis', 'input': {'classes': classes or CLASSES}}, FB],
                 steps=steps, prototype=False, also=also)

    # a host program that consults a decision table and emits an event before it writes
    acct = asset(80, 'acme.acct', {
        'rename': fn([{'do': 'read.get', 'args': {'target': 'self_id'}},
                      {'do': 'commit.update', 'args': {'target': 'self_id', 'set': {'name': 'params.name'}}},
                      {'return': 'params.name'}], ['name']),
        'close': fn([{'do': 'read.get', 'args': {'target': 'self_id'}},
                     {'do': 'run.decision', 'args': {'table': '"ubos://acme/DecisionTable/fee-tiers"',
                                                     'inputs': {'amount': '"2500"'}}, 'as': 'o'},
                     {'do': 'commit.update', 'args': {'target': 'self_id', 'set': {'status': '"closed"'}}},
                     {'do': 'emit.event', 'args': {'type': '"AccountClosed"', 'subject': 'self_id', 'payload': {}}},
                     {'return': 'o.tier'}])})
    deploy = [commit([acct, ap.ACC, ap.FEE])]

    def needs(src):
        return deploy + [commit([sheet(SHEET, 'd', src)])]

    def delegation(delegator, delegate, error=None, **kw):
        return op('delegation', None, error, delegator=delegator, delegate=delegate, **kw)

    def withdraw(principal=MAKER, error=None, details=False, **kw):
        s = op('withdraw_pending_change', None, error, pending_change_id=PC, principal=principal, **kw)
        if details:
            s['details'] = True
        return s
    outbox = op('outbox', None, None)
    head = op('commit_info', None, None, branch=BR)
    one, two = 'Account { approvals: 1; }', 'Account { approvals: 2; }'

    # ---- STD-TXN-060: content of a pending change, effects, withdrawal, events (B-2, B-4, B-7, T-7) ----
    S('STD-TXN-060', 'the effects of a deferred process are released with the applying commit, not at the request',
      needs(one) + [ex(), outbox, approve(), outbox])
    S('STD-TXN-060', 'a rejected pending change releases no effect of its process; the rejection emits an event',
      needs(one) + [ex(), approve(decision='reject', comment='not now'), outbox])
    S('STD-TXN-060', 'the applying commit lists the decision table versions the deferred process evaluated',
      needs(one) + [ex(), approve(), head], also=('STD-LGS-040',))
    S('STD-TXN-060', 'the requester withdraws a pending change; its approvals are void and later decisions find it withdrawn',
      needs(two) + [ex(), approve(), withdraw(reason='entered twice'), approve(CHECKER2), read(), outbox])
    S('STD-TXN-060', 'only the requester withdraws a pending change', needs(one) + [
        ex(), withdraw(CHECKER, error='IAM.DENIED', details=True), pending()])
    S('STD-TXN-060', 'a pending change that is no longer pending is not withdrawn', needs(one) + [
        ex(), approve(), withdraw(), read()])
    S('STD-TXN-060', 'the applying commit applies the lifecycle transition of the deferred process',
      [commit([flow.ASSET, flow.lifecycle(), flow.inv()]), commit([sheet(SHEET, 'd', 'Invoice { approvals: 1; }')]),
       flow.ex('submit', defer=True, branch=BR, process={'process_id': PC, 'initiator': MAKER}),
       op('read', None, None, branch=BR, object_id=uid(1)), approve(),
       op('read', None, None, branch=BR, object_id=uid(1)), head],
      classes=flow.CLASSES, also=('STD-ISA-017',))
    S('STD-TXN-060', 'an expired pending change emits an event when its expiry is observed',
      needs('Account { approvals: {count: 1, expires_in: "P1D"}; }') + [
          ex(), op('set_now', None, None, now='2026-03-17T10:00:00.000000Z'), pending(), outbox])

    # ---- STD-LGS-043: the approval evidence is content of the commit (C-2, C-3, C-7, G-2) ----
    S('STD-LGS-043', 'the applying commit carries the approval evidence: the pending change, its preview, the approvers and their decisions',
      needs(two) + [delegation(CHECKER3, CHECKER2), ex(), approve(comment='checked', auth_level='strong'),
                    approve(CHECKER2, on_behalf_of=CHECKER3), head])
    S('STD-LGS-043', 'the commit record shows the approval evidence as content of the commit',
      needs(one) + [ex(), approve(), op('commit_record', None, None, branch=BR)])
    S('STD-LGS-043', 'the merge commit of a change set carries the approval evidence of the change set',
      [cs('open', uid(40), source=BR, target='main', title='promote'), cs('submit', uid(40)),
       cs('approve', uid(40), approver=APPROVER, comment='looks right', auth_level='strong'),
       cs('merge', uid(40)), op('commit_info', None, None, branch='main')], also=('STD-VER-020',))

    # ---- STD-LGS-041: delegations at the commit (C-11), change sets (G-4, G-10) ----
    S('STD-LGS-041', 'a delegation revoked before the final approval voids the approvals when the change is applied',
      needs(two) + [delegation(CHECKER3, CHECKER2), ex(), approve(CHECKER2, on_behalf_of=CHECKER3),
                    delegation(CHECKER3, CHECKER2, revoke=True), approve(), read()])
    S('STD-LGS-041', 'a revoked delegation is refused for a new approval',
      needs(one) + [delegation(CHECKER3, CHECKER2), delegation(CHECKER3, CHECKER2, revoke=True), ex(),
                    approve(CHECKER2, on_behalf_of=CHECKER3, error='IAM.DELEGATION_EXPIRED', details=True)])
    S('STD-LGS-041', 'revoking a delegation that was not given is not found',
      deploy + [delegation(CHECKER3, CHECKER2, revoke=True, error='IAM.NOT_FOUND')])
    BASE, FX = 'feature/base', 'feature/x'
    base = [{'op': 'create_branch', 'input': {'name': BASE, 'from': 'main'}}]

    def on_base(src):
        return base + [commit([acct, ap.ACC, ap.FEE, sheet(SHEET, 'd', src)], branch=BASE),
                       {'op': 'create_branch', 'input': {'name': FX, 'from': BASE}},
                       op('read', 'r', None, branch=FX, object_id=uid(1)),
                       commit([{'op': 'update', 'object_id': uid(1), 'base': {'$ref': 'r/version_hash'},
                                'body': {'balance': '90'}}], branch=FX),
                       cs('open', uid(40), source=FX, target=BASE, title='balance')]
    S('STD-LGS-041', 'a universal block declares the approvals of change sets as of any other class',
      on_base('* { approvals: 2; }') + [cs('submit', uid(40)), cs('approve', uid(40), approver=CHECKER),
                                         cs('approve', uid(40), approver=CHECKER2), cs('merge', uid(40))],
      also=('STD-VER-021',))
    S('STD-LGS-041', 'the approvals of a change set follow the declaration for ChangeSet: an approver without an eligible role is denied',
      on_base('ChangeSet { approvals: {count: 1, roles: ["controller"]}; }') + [
          cs('submit', uid(40)), dict(cs('approve', uid(40), error='IAM.DENIED', approver=CHECKER, roles=['clerk']), details=True),
          cs('approve', uid(40), approver=CHECKER2, roles=['controller'])], also=('STD-VER-021',))

    # ---- STD-LGS-042: separation of duties for change sets (G-1, G-4) ----
    fa = [{'op': 'create_branch', 'input': {'name': 'feature/a', 'from': 'main'}},
          hi.commit([create(uid(1), 'Account', 'a-1', {'name': 'Acme', 'balance': '100', 'status': 'open'})],
                    branch='feature/a', process={'process_id': uid(601), 'initiator': CHECKER2})]

    def denied(approver, **kw):
        return dict(cs('approve', uid(40), error='IAM.DENIED', approver=approver, **kw), details=True)
    S('STD-LGS-042', 'the opener of a change set cannot approve it', fa + [
        cs('open', uid(40), source='feature/a', target='main', title='account', principal=MAKER),
        cs('submit', uid(40), principal=CHECKER), denied(MAKER)], also=('STD-VER-021',))
    S('STD-LGS-042', 'the submitter of a change set cannot approve it', fa + [
        cs('open', uid(40), source='feature/a', target='main', title='account', principal=MAKER),
        cs('submit', uid(40), principal=CHECKER), denied(CHECKER)], also=('STD-VER-021',))
    S('STD-LGS-042', 'the author of a commit that a change set brings cannot approve it', fa + [
        cs('open', uid(40), source='feature/a', target='main', title='account', principal=MAKER),
        cs('submit', uid(40), principal=CHECKER), denied(CHECKER2), cs('approve', uid(40), approver=CHECKER3),
        cs('merge', uid(40))], also=('STD-VER-021',))
    S('STD-LGS-042', 'a maker of a change set cannot approve it through a delegation', fa + [
        delegation(MAKER, CHECKER3),
        cs('open', uid(40), source='feature/a', target='main', title='account', principal=MAKER),
        cs('submit', uid(40), principal=CHECKER), denied(CHECKER3, on_behalf_of=MAKER)], also=('STD-VER-021',))
    S('STD-LGS-042', 'a principal who performed an incompatible duty on an object the change set changes cannot approve it',
      base + [commit([acct, ap.ACC, ap.FEE], branch=BASE),
              ex('rename', pid=2, defer=False, initiator=CHECKER, branch=BASE, params={'name': 'Acme Ltd'}),
              commit([sheet(SHEET, 'd', 'ChangeSet { approvals: {count: 1, incompatible: ["rename"]}; }')], branch=BASE),
              {'op': 'create_branch', 'input': {'name': FX, 'from': BASE}},
              op('read', 'r', None, branch=FX, object_id=uid(1)),
              commit([{'op': 'update', 'object_id': uid(1), 'base': {'$ref': 'r/version_hash'},
                       'body': {'balance': '90'}}], branch=FX),
              cs('open', uid(40), source=FX, target=BASE, title='balance'), cs('submit', uid(40)),
              denied(CHECKER), cs('approve', uid(40), approver=CHECKER2)], also=('STD-VER-021',))

    # ---- STD-VER-020, -021: change-set approvals (G-1, G-3, G-4) ----
    S('STD-VER-020', 'a rejected change set cannot be merged; the rejection is recorded as a decision', fa + [
        cs('open', uid(40), source='feature/a', target='main', title='account'), cs('submit', uid(40)),
        cs('reject', uid(40), approver=APPROVER, comment='not yet'),
        cs('merge', uid(40), error='FLOW.TRANSITION_NOT_ALLOWED'), cs('get', uid(40))])
    S('STD-VER-021', 'a change set into a protected branch needs one approval by a principal other than its makers',
      fa + [cs('open', uid(40), source='feature/a', target='main', title='account', principal=MAKER),
            cs('submit', uid(40), principal=MAKER), denied(MAKER), cs('approve', uid(40), approver=CHECKER)])
    S('STD-VER-021', 'a change set into an unprotected branch without a declaration takes one approval by any principal',
      base + [commit([acct, ap.ACC, ap.FEE], branch=BASE), {'op': 'create_branch', 'input': {'name': FX, 'from': BASE}},
              op('read', 'r', None, branch=FX, object_id=uid(1)),
              commit([{'op': 'update', 'object_id': uid(1), 'base': {'$ref': 'r/version_hash'},
                       'body': {'balance': '90'}}], branch=FX),
              cs('open', uid(40), source=FX, target=BASE, title='balance', principal=MAKER),
              cs('submit', uid(40), principal=MAKER), cs('approve', uid(40), approver=MAKER), cs('merge', uid(40))])
    S('STD-VER-021', 'a change of the declared requirements voids the approvals of a change set',
      on_base('ChangeSet { approvals: 1; }') + [
          cs('submit', uid(40)), cs('approve', uid(40), approver=CHECKER),
          op('read', 's', None, branch=BASE, object_id=SHEET),
          commit([{'op': 'update', 'object_id': SHEET, 'base': {'$ref': 's/version_hash'},
                   'body': {'source': 'ChangeSet { approvals: 2; }'}}], branch=BASE),
          cs('get', uid(40)), cs('merge', uid(40), error='FLOW.TRANSITION_NOT_ALLOWED')])
    S('STD-VER-021', 'approvals of a change set older than expires_in are void',
      on_base('ChangeSet { approvals: {count: 2, expires_in: "P1D"}; }') + [
          cs('submit', uid(40)), cs('approve', uid(40), approver=CHECKER),
          op('set_now', None, None, now='2026-03-17T10:00:00.000000Z'), cs('get', uid(40))])
    S('STD-VER-021', 'a delegation revoked before the merge voids the approvals of a change set',
      on_base('ChangeSet { approvals: 1; }') + [
          delegation(CHECKER3, CHECKER2), cs('submit', uid(40)),
          cs('approve', uid(40), approver=CHECKER2, on_behalf_of=CHECKER3),
          delegation(CHECKER3, CHECKER2, revoke=True),
          cs('merge', uid(40), error='IAM.DELEGATION_EXPIRED'), cs('get', uid(40))])


def ubtp(g):
    from . import ubtp as ub, approvals as ap
    from .sheets import sheet
    U, hs, mutate, vmut, query, commit, BR, FX, PID = ub.U, ub.hs, ub.mutate, ub.vmut, ub.query, ub.commit, ub.BR, ub.FX, ub.PID
    MAKER, CHECKER, CHECKER2 = ap.MAKER, ap.CHECKER, ap.CHECKER2
    T = 'ubos://acme/Account/a-1'
    acct = create(uid(1), 'Account', 'a-1', {'name': 'Acme', 'balance': '100', 'status': 'open'})

    def S(clause, desc, steps, classes=None, also=()):
        g.vector(clause, desc, setup=[{'op': 'set_now', 'input': {'now': NOW}},
                                      {'op': 'load_genesis', 'input': {'classes': classes or ub.CLASSES}}, ub.FB],
                 steps=steps, prototype=False, also=also)

    def needs(src='Account { approvals: 1; }'):
        return [commit([ub.ACCT, acct, sheet(ub.SHEET, 'd', src)])]
    close = {'target': T, 'name': 'close'}
    rd = {'op': 'read', 'input': {'branch': BR, 'object_id': uid(1)}}
    pc = {'$ref': PID}
    request = U([hs(principal=MAKER), mutate(1, port=close, idempotency_key='k')], 'u', session='maker')

    # ---- STD-PROTO-010: a port call always defers (B-6); replay of a deferred request (B-5) ----
    S('STD-PROTO-010', 'a port call that requires approval stores a pending change and answers with it', needs() + [
        request, op('pending_change', None, None, pending_change_id=pc),
        op('approve', None, None, pending_change_id=pc, approver=CHECKER), rd], also=('STD-TXN-060',))
    S('STD-PROTO-010', 'a deferred request repeated under its idempotency key answers with its pending change as it is now',
      needs() + [request, op('approve', None, None, pending_change_id=pc, approver=CHECKER),
                 U([mutate(2, port=close, idempotency_key='k')], session='maker'), rd],
      also=('STD-TXN-060',))

    # ---- STD-PROTO-014: approvals, delegations and workflows as request kinds (W-10, G-9) ----
    S('STD-PROTO-014', 'approve decides on a pending change as the session principal; the final approval applies it',
      needs() + [request, U([hs(principal=CHECKER), vmut(1, 'approve', {'pending_change_id': pc, 'comment': 'checked'})],
                           session='checker'), rd])
    S('STD-PROTO-014', 'approve needs the change.approve permission when the credentials carry grants',
      needs() + [request, U([hs(principal=CHECKER, grants=('read',)), vmut(1, 'approve', {'pending_change_id': pc})],
                           session='checker')])
    S('STD-PROTO-014', 'the requester of a pending change cannot approve it over UBTP',
      needs() + [request, U([hs(principal=MAKER), vmut(1, 'approve', {'pending_change_id': pc})], session='again')])
    S('STD-PROTO-014', 'a rejection over UBTP discards the pending change',
      needs() + [request, U([hs(principal=CHECKER), vmut(1, 'approve', {'pending_change_id': pc, 'decision': 'reject',
                                                                        'comment': 'not now'})], session='checker'), rd])
    S('STD-PROTO-014', 'withdraw takes a pending change back for its requester',
      needs() + [request, U([hs(principal=MAKER), vmut(1, 'withdraw', {'pending_change_id': pc, 'reason': 'entered twice'})],
                           session='again'), rd])
    S('STD-PROTO-014', 'withdraw by another principal is denied',
      needs() + [request, U([hs(principal=CHECKER), vmut(1, 'withdraw', {'pending_change_id': pc})], session='checker')])
    S('STD-PROTO-014', 'the principal of an approval comes from the session, not from the body',
      needs() + [request, U([hs(principal=CHECKER), vmut(1, 'approve', {'pending_change_id': pc, 'approver': CHECKER2})],
                           session='checker')])
    S('STD-PROTO-014', 'delegation gives and revokes a delegation of the session principal',
      needs('Account { approvals: {count: 1, principals: ["%s"]}; }' % CHECKER) + [
          U([hs(principal=CHECKER), vmut(1, 'delegation', {'delegate': CHECKER2})], session='checker'), request,
          U([vmut(2, 'delegation', {'delegate': CHECKER2, 'revoke': True})], session='checker'),
          U([hs(principal=CHECKER2), vmut(1, 'approve', {'pending_change_id': pc, 'on_behalf_of': CHECKER})],
            session='delegate')])
    S('STD-PROTO-014', 'start_workflow, complete_task and deliver_event run a workflow instance over UBTP',
      [{'op': 'create_branch', 'input': {'name': wf.BR, 'from': 'main'}},
       wf.commit([wf.WFA, wf.ACC1, wf.ACC2] + wf.DEFS),
       U([hs(principal=MAKER), vmut(1, 'start_workflow', {'definition': uid(60), 'instance_id': wf.I1,
                                                           'variables': {'amount': 500, 'ref': 'p-1'}}, branch=wf.BR)],
         session='maker'),
       U([hs(principal=wf.CHECKER), vmut(1, 'complete_task', {'instance': wf.I1, 'step': 'review', 'data': True},
                                         branch=wf.BR),
          vmut(2, 'deliver_event', {'event_id': 'e-1', 'event_type': 'PaymentSettled', 'key': 'p-1',
                                    'payload': {'settled': 'p-1'}}, branch=wf.BR)], session='checker'),
       {'op': 'read', 'input': {'branch': wf.BR, 'object_id': wf.A2}}], classes=wf.WF_CLASSES, also=('STD-TXN-091',))
    S('STD-PROTO-014', 'complete_task needs the task.complete permission when the credentials carry grants',
      [{'op': 'create_branch', 'input': {'name': wf.BR, 'from': 'main'}},
       wf.commit([wf.WFA, wf.ACC1, wf.ACC2] + wf.DEFS), wf.start(uid(60), amount=500, ref='p-1'),
       U([hs(principal=wf.CHECKER, grants=('read',)),
          vmut(1, 'complete_task', {'instance': wf.I1, 'step': 'review', 'data': True}, branch=wf.BR)])],
      classes=wf.WF_CLASSES)

    # the change-set vectors of 1.0-rc4 that 1.0-rc10 supersedes (the genesis class ChangeSet changed)
    c2 = ub.cr(2, 'beta', {'country': 'CA', 'rating': 1})
    fx = [{'op': 'create_branch', 'input': {'name': FX, 'from': BR}}, commit([c2], branch=FX)]
    cso = lambda n: vmut(n, 'change_set', {'action': 'open', 'id': uid(700), 'source': FX, 'title': 'beta'})  # noqa: E731
    csa = lambda n, a: vmut(n, 'change_set', {'action': a, 'id': uid(700)})  # noqa: E731
    S('STD-PROTO-014', 'a change set is opened and submitted by one principal, approved by another and merged', fx + [
        U([hs(principal=MAKER), cso(1), csa(2, 'submit')], session='maker'),
        U([hs(principal=ub.DID), csa(1, 'approve'), csa(2, 'merge')], session='checker'),
        {'op': 'read', 'input': {'branch': BR, 'object_id': uid(2)}}])
    S('STD-PROTO-014', 'get returns the state of a submitted change set', fx + [
        U([hs(principal=MAKER), cso(1), csa(2, 'submit'), csa(3, 'get')])])
    S('STD-PROTO-014', 'approving a change set needs the changeset.approve permission when the grants do not carry it', fx + [
        U([hs(grants=('read',)), cso(1), csa(2, 'submit'), csa(3, 'approve')])])
    S('STD-PROTO-014', 'a change set action out of its state is rejected with the transition error', fx + [
        U([hs(), cso(1), csa(2, 'merge')])])

    # ---- STD-PROTO-015: the pending change as a query ----
    S('STD-PROTO-015', 'pending_change returns the stored pending change with its requirements and approvals',
      needs('Account { approvals: 2; }') + [
          request, U([hs(principal=CHECKER), vmut(1, 'approve', {'pending_change_id': pc}),
                      query(2, pending_change={'pending_change_id': pc})], session='checker')])
    S('STD-PROTO-015', 'pending_change of an unknown pending change is not found',
      needs() + [U([hs(), query(1, pending_change={'pending_change_id': uid(999)})])])


def tables(g):
    from . import approvals as ap, flow
    from .rules import CLASSES as RULE_CLASSES, BR, FB, SHEET
    from .sheets import sheet
    from .common import cls, field
    from .execution import asset, fn, SEED
    table, f, commit, ex, approve, pending = ap.table, ap.f, ap.commit, ap.ex, ap.approve, ap.pending
    SETUP = [{'op': 'set_now', 'input': {'now': NOW}}]

    def S(clause, desc, steps, classes=None, also=()):
        g.vector(clause, desc, setup=SETUP + [{'op': 'load_genesis', 'input': {'classes': classes or RULE_CLASSES}}, FB],
                 steps=steps, prototype=False, also=also)

    def bad(desc, rows, error, **kw):
        S('STD-LGS-040', desc, [commit([table(uid(71), 'broken', [f('amount', 'integer')], [f('tier', 'text')], rows, **kw)],
                                       error=error)])
    # ---- STD-LGS-040: the declaration check at the commit (T-1) ----
    bad('a table whose condition does not parse is refused at the commit',
        [{'when': {'amount': 'params.amount <'}, 'then': {'tier': 'a'}}], 'LOGIC.TYPE_ERROR')
    bad('a condition over a name that is not an input is refused at the commit',
        [{'when': {'amount': 'params.total > 1'}, 'then': {'tier': 'a'}}], 'LOGIC.TYPE_ERROR')
    bad('a condition that is not a boolean is refused at the commit',
        [{'when': {'amount': 'params.amount + 1'}, 'then': {'tier': 'a'}}], 'LOGIC.TYPE_ERROR')
    bad('a row that does not give every output is refused at the commit',
        [{'when': {'amount': 'params.amount > 1'}, 'then': {}}], 'MODEL.INVALID_VALUE')
    bad('an aggregator with a hit policy other than collect is refused at the commit',
        [{'when': {}, 'then': {'tier': 'a'}}], 'MODEL.INVALID_VALUE', hit_policy='first', aggregator='count')
    # ---- the warnings of the authoring check (T-2, T-13) ----
    gap = table(uid(77), 'credit', [f('exposure', 'decimal')], [f('approver', 'text')],
                [{'when': {'exposure': 'params.exposure < 1000000'}, 'then': {'approver': 'manager'}},
                 {'when': {'exposure': 'params.exposure >= 2000000'}, 'then': {'approver': 'board'}}])
    over = table(uid(72), 'overlap', [f('rating', 'integer')], [f('limit', 'decimal')],
                 [{'when': {'rating': 'params.rating >= 3'}, 'then': {'limit': '1'}},
                  {'when': {'rating': 'params.rating >= 4'}, 'then': {'limit': '2'}}])
    S('STD-LGS-040', 'the commit of a table with a gap returns a warning with the combinations no row matches',
      [commit([gap])])
    S('STD-LGS-040', 'the commit of a unique table with overlapping rows returns a warning with the combinations and their rows',
      [commit([over]), op('decide_table', None, 'RULE.MULTIPLE_MATCH', branch=BR, table=uid(72), inputs={'rating': 5})])
    S('STD-LGS-040', 'an authoring check that fails on a representative value is a warning; the table is committed unchecked',
      [commit([table(uid(73), 'ratio', [f('amount', 'integer')], [f('tier', 'text')],
                     [{'when': {'amount': 'params.amount < 0'}, 'then': {'tier': 'negative'}},
                      {'when': {'amount': 'div(10, params.amount, 0, "half_even") > 1'}, 'then': {'tier': 'small'}},
                      {'when': {}, 'then': {'tier': 'other'}}], hit_policy='first')]),
       op('decide_table', None, None, branch=BR, table=uid(73), inputs={'amount': 2})])
    # ---- the representative points of dates (T-5, T-6) ----
    g.pure('STD-LGS-040', 'for a date input the authoring check takes each date literal, the day before and the day after',
           'check_table', {'table': table(uid(74), 'seasons', [f('day', 'date')], [f('season', 'text')],
                                          [{'when': {'day': 'params.day < date(2026, 1, 1)'}, 'then': {'season': 'old'}},
                                           {'when': {'day': 'params.day >= date(2026, 7, 1)'}, 'then': {'season': 'new'}}])['body']},
           prototype=False)
    # ---- classes below DecisionTable (T-8), other tenants (T-9) ----
    S('STD-LGS-040', 'an object of a class below DecisionTable is a decision table',
      [commit([dict(ap.FEE, **{'class': 'RateTable'})]),
       op('decide_table', None, None, branch=BR, table=uid(70), inputs={'amount': '2500'})],
      classes=RULE_CLASSES + [cls('RateTable', [field('owner', 'text')], parent='DecisionTable')])
    S('STD-LGS-040', 'a table URI of another tenant names no table',
      [commit([ap.FEE]), op('decide_table', None, 'IAM.NOT_FOUND', branch=BR,
                            table='ubos://other/DecisionTable/fee-tiers', inputs={'amount': '2500'})])

    # ---- tables consulted by sheets and guards (T-11, DEC-104 item 2) ----
    LIMITS = table(uid(75), 'approval-limits', [f('balance', 'decimal')], [f('count', 'integer')],
                   [{'when': {'balance': 'params.balance < 1000'}, 'then': {'count': 1}},
                    {'when': {}, 'then': {'count': 2}}], hit_policy='first')
    URI = 'ubos://acme/DecisionTable/approval-limits'
    acc = lambda bal: create(uid(1), 'Account', 'a-1', {'name': 'Acme', 'balance': bal, 'status': 'open'})  # noqa: E731
    by_table = 'Account { approvals: decide("%s", this.balance); }' % URI
    head = op('commit_info', None, None, branch=BR)
    S('STD-LGS-045', 'a sheet declares a property as the outputs of a decision table for the object',
      [commit([ap.ACCT, acc('100'), LIMITS]), commit([sheet(SHEET, 'd', by_table)]),
       op('cascade', None, None, branch=BR, object_id=uid(1)), ex(), pending()], also=('STD-LGS-041', 'STD-LGS-040'))
    S('STD-LGS-045', 'the table decides per object: a larger balance needs two approvals, and the applying commit binds the table version',
      [commit([ap.ACCT, acc('5000'), LIMITS]), commit([sheet(SHEET, 'd', by_table)]),
       ex(), approve(), approve(ap.CHECKER2), head], also=('STD-LGS-041', 'STD-LGS-040', 'STD-TIME-040'))
    S('STD-LGS-045', 'a member of the outputs gives a scalar property value',
      [commit([ap.ACCT, acc('5000'), LIMITS]),
       commit([sheet(SHEET, 'd', 'Account { approvals: decide("%s", this.balance).count; }' % URI)]),
       op('explain_cascade', None, None, branch=BR, object_id=uid(1), property='approvals')])
    S('STD-LGS-045', 'a sheet that consults a table that does not exist fails where the property is evaluated',
      [commit([ap.ACCT, acc('100')]), commit([sheet(SHEET, 'd', by_table)]),
       op('cascade', None, 'IAM.NOT_FOUND', branch=BR, object_id=uid(1))])
    S('STD-LGS-045', 'a table output that does not fit the schema of the property is refused where it is evaluated',
      [commit([ap.ACCT, acc('100'), table(uid(75), 'approval-limits', [f('balance', 'decimal')], [f('count', 'text')],
                                          [{'when': {}, 'then': {'count': 'many'}}], hit_policy='first')]),
       commit([sheet(SHEET, 'd', by_table)]),
       op('cascade', None, 'MODEL.INVALID_VALUE', branch=BR, object_id=uid(1))])
    S('STD-LGS-045', 'a computed declaration is type-checked against the class of its selector',
      [commit([LIMITS]), commit([sheet(SHEET, 'd', 'Account { approvals: decide("%s", this.total); }' % URI)],
                                error='LOGIC.TYPE_ERROR')])
    g.pure('STD-LGS-045', 'decide is not available to an expression evaluated without a state', 'eval_expr',
           {'expr': 'decide("%s", 5).count' % URI}, error='LOGIC.NOT_AVAILABLE', prototype=False)
    DISC = table(uid(76), 'discounts', [f('amount', 'decimal')], [f('allowed', 'boolean')],
                 [{'when': {'amount': 'params.amount >= 100'}, 'then': {'allowed': True}},
                  {'when': {}, 'then': {'allowed': False}}], hit_policy='first')
    order = cls('Invoice', flow.FIELDS, ports=[flow.p(
        'discount', 'acme.inv#discount', guards=['decide("ubos://acme/DecisionTable/discounts", this.amount).allowed'],
        params=[field('pct', 'integer', True)])])
    for amount, error in (('250', None), ('50', 'FLOW.GUARD_FAILED')):
        S('STD-LGS-045', 'a guard consults a decision table: %s' % (
            'it fails where the table says so' if error else 'it holds, and the commit binds the table version'),
          [commit([flow.ASSET, flow.inv(amount=amount), DISC]),
           flow.ex('discount', {'pct': 5}, branch=BR, error=error)] + ([] if error else [head]),
          classes=[order], also=('STD-ISA-050',))

    # ---- STD-ISA-053: failures of run.decision (T-10) ----
    def R(desc, inputs, tables_, error, tbl='"ubos://acme/DecisionTable/overlap"'):
        prog = asset(85, 'acme.fees', {'main': fn([
            {'do': 'run.decision', 'args': {'table': tbl, 'inputs': inputs}, 'as': 'o'}, {'return': 'o'}], [])},
            caps=('run', 'read'))
        S('STD-ISA-053', desc, [commit([prog] + tables_),
                                op('execute', None, error, branch=BR, asset='acme.fees', function='main', args=[],
                                   process={'process_id': uid(600)}, entropy_seed=SEED)])
    R('run.decision fails when several rows of a unique table match', {'rating': '5'}, [over], 'RULE.MULTIPLE_MATCH')
    R('run.decision fails on an input outside its declared type', {'rating': '"high"'}, [over], 'MODEL.INVALID_VALUE')
    R('run.decision fails without a declared input', {}, [over], 'MODEL.DECLARATION_INCOMPLETE')
    R('run.decision fails on an input the table does not declare', {'rating': '5', 'region': '"EU"'}, [over],
      'MODEL.INVALID_VALUE')


def cases(g):
    sagas(g)
    approvals(g)
    ubtp(g)
    tables(g)

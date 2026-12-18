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

    rt = create(uid(60), 'RuleTest', 't-60', {'name': 'two approvals', 'kind': 'declarations', 'rules': [ub.SHEET],
                                              'given': {'object': T}, 'expect': {'properties': {'approvals': 2}}})
    S('STD-PROTO-014', 'rule_tests runs the rule tests of the branch and needs the rule.test permission under grants',
      needs('Account { approvals: 2; }') + [commit([rt]),
                                            U([hs(principal=MAKER), vmut(1, 'rule_tests', {})], session='maker'),
                                            U([hs(principal=CHECKER, grants=('read',)), vmut(1, 'rule_tests', {})],
                                              session='checker')], also=('STD-LGS-047',))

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


def attachments(g):
    from . import approvals as ap
    from .rules import CLASSES as RULE_CLASSES, BR, FB, SHEET
    from .sheets import sheet, cascade
    table, f, commit, ex, approve = ap.table, ap.f, ap.commit, ap.ex, ap.approve
    SETUP = [{'op': 'set_now', 'input': {'now': NOW}}]
    TODAY, TOMORROW, APRIL = '2026-03-15', '2026-03-16', '2026-04-01'
    DAY2 = '2026-03-16T10:00:00.000000Z'
    S2 = uid(901)

    def S(desc, steps, also=(), clause='STD-LGS-046'):
        g.vector(clause, desc, setup=SETUP + [{'op': 'load_genesis', 'input': {'classes': RULE_CLASSES}}, FB],
                 steps=steps, prototype=False, also=also)

    def att(n, rule, frm=None, to=None, **body):
        ch = create(uid(n), 'RuleAttachment', 'att-%d' % n, dict({'rule': rule}, **body))
        if frm or to:
            ch['valid'] = {k: v for k, v in (('from', frm), ('to', to)) if v}
        return ch

    def end(n, label, day):
        return {'op': 'end', 'object_id': uid(n), 'base': {'$ref': '%s/version_hash' % label}, 'valid': {'from': day}}
    rd = lambda n, label=None: op('read', label, None, branch=BR, object_id=uid(n))  # noqa: E731
    now = lambda t: op('set_now', None, None, now=t)  # noqa: E731
    outbox = op('outbox', None, None)
    head = op('commit_info', None, None, branch=BR)
    two = sheet(SHEET, 'd', 'Account { approvals: 2; }')
    base = [commit([ap.ACCT, ap.ACC, two])]
    casc = lambda **kw: cascade(uid(1), branch=BR, **kw)  # noqa: E731
    scope = lambda **kw: op('rule_scope', None, None, branch=BR, rule=SHEET, **kw)  # noqa: E731

    # ---- periods ----
    S('an attached sheet applies only while an attachment is in force',
      base + [casc(), commit([att(50, SHEET, APRIL)]), casc(), casc(asof=APRIL)], also=('STD-LGS-020',))
    S('a time-boxed attachment is a create with a closed period; after its end the sheet stops applying and an event is emitted',
      base + [commit([att(50, SHEET, TODAY, TOMORROW)]), casc(), outbox, now(DAY2), casc(), outbox],
      also=('STD-TIME-011',))
    S('the end of an attachment that the clock has reached is an event of the commit',
      base + [commit([att(50, SHEET, '2026-03-01', '2026-03-10')]), outbox, casc()])
    S('detaching ends the attachment from a date; a rule whose every attachment was detached applies nowhere',
      base + [commit([att(50, SHEET, '2026-03-01')]), rd(50, 'a'), commit([end(50, 'a', TOMORROW)]), casc(),
              casc(asof=TOMORROW), scope(), scope(asof=TOMORROW)])
    S('an attachment that starts in the future emits BecameEffective at its start',
      base + [commit([att(50, SHEET, TOMORROW)]), outbox, now(DAY2), outbox], also=('STD-TIME-050',))
    S('an attachment detached from a future date emits the event when the date arrives, once',
      base + [commit([att(50, SHEET, TODAY)]), rd(50, 'a'), commit([end(50, 'a', '2026-03-20')]), outbox,
              now('2026-03-20T08:00:00.000000Z'), casc(), outbox, now('2026-03-21T08:00:00.000000Z'), outbox])
    # ---- scopes ----
    S('an attachment scoped to a VAE applies in that VAE only',
      base + [commit([att(50, SHEET, scope={'vaes': ['tokyo']})]), casc(), casc(ctx={'vae': 'tokyo'}),
              scope(vae='tokyo'), scope()])
    S('an attachment scoped to branch kinds applies on branches of those kinds only',
      base + [commit([att(50, SHEET, scope={'branch_kinds': ['main']})]), casc(), scope(), scope(branch_kind='main')])
    S('an attachment scoped to classes applies to objects of those classes only',
      [commit([ap.ACCT, ap.ACC, create(uid(2), 'Customer', 'c-1', {'name': 'Cust'}),
               sheet(SHEET, 'd', '* { approvals: 2; }')]),
       commit([att(50, SHEET, scope={'classes': ['Customer']})]), casc(), cascade(uid(2), branch=BR),
       scope(**{'class': 'Account'}), scope(**{'class': 'Customer'})])
    S('of two attachments of a sheet one in force is enough',
      base + [commit([att(50, SHEET, scope={'vaes': ['tokyo']}), att(51, SHEET, scope={'branch_kinds': ['feature']})]),
              casc(), op('attachments', None, None, branch=BR, rule=SHEET)])
    # ---- the rule binding ----
    S('the commit lists the versions of the attachments its sheets applied through',
      base + [commit([att(50, SHEET)]), rd(1, 'o'),
              commit([{'op': 'update', 'object_id': uid(1), 'base': {'$ref': 'o/version_hash'}, 'body': {'balance': '90'}}]),
              head], also=('STD-TIME-040',))
    S('the attachment versions of a deferred process stay with its pending change to the applying commit',
      base + [commit([att(50, SHEET)]), ex(), approve(), approve(ap.CHECKER2), head],
      also=('STD-TIME-040', 'STD-TXN-060'))
    # ---- tables ----
    v2 = lambda label: {'op': 'update', 'object_id': uid(70), 'base': {'$ref': '%s/version_hash' % label},  # noqa: E731
                        'body': {'rows': [{'when': {}, 'then': {'tier': 'flat', 'fee': '1.00'}}]}}
    dt = lambda error=None, **kw: op('decide_table', None, error, branch=BR, table=uid(70),  # noqa: E731
                                     inputs={'amount': '2500'}, **kw)
    S('an attached table is evaluated only where an attachment is in force',
      [commit([ap.FEE]), dt(), commit([att(50, uid(70), APRIL)]), dt(error='QRY.NOT_FOUND_AT_TIME'), dt(asof=APRIL)],
      also=('STD-LGS-040',))
    S('an attachment pins a version of its table for its period',
      [commit([ap.FEE]), op('read', 't', None, branch=BR, object_id=uid(70)), commit([v2('t')]), dt(),
       commit([att(50, uid(70), version={'$ref': 't/version_hash'})]), dt()], also=('STD-LGS-040',))
    S('of several attachments of a table in force the highest priority decides',
      [commit([ap.FEE]), op('read', 't', None, branch=BR, object_id=uid(70)), commit([v2('t')]),
       commit([att(50, uid(70), version={'$ref': 't/version_hash'}, priority=5), att(51, uid(70), priority=1)]), dt(),
       op('attachments', None, None, branch=BR, rule=uid(70))], also=('STD-LGS-040',))
    S('the commit of a process lists the attachment through which the version of its table was chosen',
      [commit([ap.FEE, ap.ACC, ap.ACCT]), commit([att(50, uid(70))]),
       commit([create(uid(85), 'Logic', 'acme-fees', {
           'name': 'acme.fees', 'tier': 'host', 'abi': '1.0', 'capabilities': ['run', 'read', 'commit'],
           'profile': 'standard', 'state': 'committed', 'exports': ['main'], 'source': {'functions': {'main': {
               'params': [], 'body': [
                   {'do': 'read.get', 'args': {'target': '"ubos://acme/Account/a-1"'}},
                   {'do': 'run.decision', 'args': {'table': '"ubos://acme/DecisionTable/fee-tiers"',
                                                   'inputs': {'amount': '"2500"'}}, 'as': 'o'},
                   {'do': 'commit.update', 'args': {'target': '"ubos://acme/Account/a-1"', 'set': {'status': 'o.tier'}}},
                   {'return': 'o.tier'}]}}}})]),
       op('execute', None, None, branch=BR, asset='acme.fees', function='main', args=[],
          process={'process_id': uid(600)}, entropy_seed='00' * 32), head], also=('STD-TIME-040', 'STD-ISA-053'))
    # ---- the check at the commit ----
    def bad(desc, changes, error, pre=()):
        S(desc, base + list(pre) + [commit(changes, error=error)])
    bad('the rule of an attachment is a governance sheet or a decision table', [att(50, uid(1))], 'MODEL.REFERENCE_INVALID')
    bad('the rule of an attachment does not change',
        [{'op': 'update', 'object_id': uid(50), 'base': {'$ref': 'a/version_hash'}, 'body': {'rule': uid(70)}}],
        'MODEL.INVALID_VALUE', pre=[commit([ap.FEE, att(50, SHEET)]), rd(50, 'a')])
    bad('a scope has the members vaes, branch_kinds and classes only', [att(50, SHEET, scope={'branches': ['main']})],
        'MODEL.INVALID_VALUE')
    bad('scope.classes names declared classes', [att(50, SHEET, scope={'classes': ['Nothing']})], 'MODEL.INVALID_VALUE')
    bad('the attachment of a table has no classes', [ap.FEE, att(50, uid(70), scope={'classes': ['Account']})],
        'MODEL.INVALID_VALUE')
    bad('a pinned version is a version of the table', [ap.FEE, att(50, uid(70), version='sha256:' + '0' * 64)],
        'MODEL.INVALID_VALUE')
    bad('a closed period ends after it starts', [att(50, SHEET, TODAY, TODAY)], 'MODEL.INVALID_VALUE')
    S('an attachment is written on a protected branch through a change set',
      [commit([two], branch='main', error='VER.CHANGE_SET_REQUIRED'),
       commit([two]), commit([att(50, SHEET)]),
       op('change_set', None, None, action='open', id=uid(40), source=BR, target='main', title='attach'),
       op('change_set', None, None, action='submit', id=uid(40)),
       op('change_set', None, None, action='approve', id=uid(40), approver=ap.CHECKER),
       op('change_set', None, None, action='merge', id=uid(40)),
       op('attachments', None, None, branch='main'),
       op('read', 'a', None, branch='main', object_id=uid(50)),
       commit([end(50, 'a', TODAY)], branch='main', error='VER.CHANGE_SET_REQUIRED')], also=('STD-VER-012',))
    # ---- queries ----
    S('attachments lists the periods in force, or every period with history',
      base + [commit([att(50, SHEET, '2026-03-01', '2026-03-10'), att(51, SHEET, TODAY, scope={'vaes': ['acme']})]),
              op('attachments', None, None, branch=BR), op('attachments', None, None, branch=BR, rule=SHEET, history=True),
              op('attachments', None, 'IAM.NOT_FOUND', branch=BR, rule=uid(1))])
    S('rule_scope of a rule without attachments gives its own scope',
      [commit([ap.ACCT, ap.ACC, sheet(SHEET, 'd', 'Account { approvals: 2; }', scope={'branch_kinds': ['feature']})]),
       scope(), scope(branch_kind='main')])
    # ---- the authoring checks (M-11) ----
    other = sheet(S2, 'e', 'Account { audit_level: "strict"; }')
    base2 = [commit([ap.ACCT, ap.ACC, sheet(SHEET, 'd', 'Account { audit_level: "basic"; }')])]
    S('two sheets whose attachments never apply together are not ambiguous',
      base2 + [commit([att(50, SHEET, '2026-01-01', '2026-04-01')]),
              commit([other], error='RULE.AMBIGUOUS_CASCADE'),
              commit([other, att(51, S2, '2026-04-01')]), casc(), casc(asof='2026-04-01')], also=('STD-LGS-022',))
    S('an attachment that brings two conflicting sheets together is refused',
      base2 + [commit([att(50, SHEET, '2026-01-01', '2026-04-01')]), commit([other, att(51, S2, '2026-04-01')]),
              commit([att(52, S2, '2026-03-01', '2026-03-20')], error='RULE.AMBIGUOUS_CASCADE')], also=('STD-LGS-022',))
    S('attachments scoped to different VAEs keep two sheets apart',
      base2 + [commit([att(50, SHEET, scope={'vaes': ['tokyo']})]),
              commit([other, att(51, S2, scope={'vaes': ['hq']})]), casc(ctx={'vae': 'tokyo'}), casc(ctx={'vae': 'hq'})],
      also=('STD-LGS-022',))


def rule_tests(g):
    from . import approvals as ap
    from .rules import CLASSES as RULE_CLASSES, BR, FB, SHEET
    from .sheets import sheet
    commit = ap.commit
    SETUP = [{'op': 'set_now', 'input': {'now': NOW}}]
    T = 'ubos://acme/Account/a-1'

    def S(desc, steps, also=()):
        g.vector('STD-LGS-047', desc, setup=SETUP + [{'op': 'load_genesis', 'input': {'classes': RULE_CLASSES}}, FB],
                 steps=steps, prototype=False, also=also)

    def test(n, kind, given, expect, rules=(SHEET,), **extra):
        return create(uid(n), 'RuleTest', 't-%d' % n, dict({'name': 'test %d' % n, 'kind': kind, 'rules': list(rules),
                                                           'given': given, 'expect': expect}, **extra))
    run = lambda error=None, **kw: op('rule_tests', None, error, **(kw or {'branch': BR}))  # noqa: E731
    rules = sheet(SHEET, 'd', 'Account { approvals: 2; decisions: [{name: "no_close", when: "this.status == \\"closed\\"", '
                              'outcome: "deny"}]; validations: [{name: "named", rule: "len(this.name) > 2", '
                              'severity: "error", message: "a name has three characters"}]; }')
    base = [commit([ap.ACCT, ap.ACC, ap.FEE, rules])]
    decl = test(60, 'declarations', {'object': T}, {'properties': {'approvals': 2}})
    dec = test(61, 'decision', {'object': uid(1), 'port': 'close'}, {'outcome': 'require', 'steps': ['approval']})
    val = test(62, 'validation', {'changes': [create(uid(2), 'Account', 'a-2', {'name': 'X', 'balance': '1'})]},
               {'valid': False, 'violations': ['named']})
    tab = test(63, 'table', {'inputs': {'amount': '2500'}}, {'outputs': {'tier': 'medium', 'fee': '20.00'}, 'rows': [1]},
               rules=[uid(70)])
    wrong = test(64, 'declarations', {'object': T}, {'properties': {'approvals': 3}})

    S('a run evaluates the live tests of a branch by kind and reports each', base + [commit([decl, dec, val, tab]), run()])
    S('a test that does not meet its expectation fails with the actual outcome', base + [commit([decl, wrong]), run()])
    S('a test passes on the error it expects; an evaluation that fails otherwise is a failed test',
      base + [commit([test(60, 'table', {'inputs': {'amount': 'much'}}, {'error': 'MODEL.INVALID_VALUE'}, rules=[uid(70)]),
                      test(61, 'declarations', {'object': 'ubos://acme/Account/none'}, {'properties': {}}),
                      test(62, 'table', {'inputs': {'amount': '5'}}, {'error': 'RULE.NO_MATCH'}, rules=[uid(70)])]),
              run()])
    S('a run is narrowed to tests or to the tests attached to rules',
      base + [commit([decl, dec, val, tab]), run(branch=BR, tests=[uid(61)]), run(branch=BR, rules=[uid(70)])])
    S('a run commits nothing and consumes no process of the branch',
      base + [commit([decl, val]), op('commit_info', 'h', None, branch=BR), run(),
              {'op': 'commit_info', 'input': {'branch': BR}, 'same_as': 'h/'}])
    S('a run on the merged state of a source and a target tests what the merge would bring',
      base + [commit([decl]), run(source=BR, target='main'), run(branch='main')])
    # ---- the check at the commit ----
    S('the kind of a rule test is one of the four', base + [
        commit([test(60, 'call', {'object': T, 'port': 'close'}, {'outcome': 'committed'})],
               error='MODEL.CONSTRAINT_VIOLATED')])
    S('the rules of a test name sheets, tables or attachments of the branch', base + [
        commit([test(60, 'declarations', {'object': T}, {'properties': {}}, rules=[uid(1)])],
               error='MODEL.REFERENCE_INVALID')])
    S('a test is attached to at least one rule', base + [
        commit([test(60, 'declarations', {'object': T}, {'properties': {}}, rules=[])], error='MODEL.INVALID_VALUE')])
    S('given and expect are maps', base + [
        commit([test(60, 'declarations', [T], {'properties': {}})], error='MODEL.INVALID_VALUE')])
    # ---- the gate of merges into protected branches ----
    def cs(action, **kw):
        return op('change_set', None, kw.pop('error', None), action=action, id=kw.pop('id', uid(40)), **kw)

    def promote(n=40, error=None, details=False):
        m = cs('merge', id=uid(n), error=error)
        if details:
            m['details'] = True
        return [cs('open', id=uid(n), source=BR, target='main', title='rules'), cs('submit', id=uid(n)),
                cs('approve', id=uid(n), approver=ap.CHECKER), m]
    main_head = op('commit_info', None, None, branch='main')
    S('a merge into a protected branch that changes a rule runs every live test; its commit carries the summary',
      base + [commit([decl, dec])] + promote() + [main_head], also=('STD-VER-012',))
    S('a failing rule test blocks the merge into a protected branch',
      base + [commit([decl, wrong])] + promote(error='RULE.TESTS_FAILED', details=True) + [
          cs('get'), op('read', None, 'IAM.NOT_FOUND', branch='main', object_id=SHEET)], also=('STD-VER-020',))
    S('a later change of a rule is tested with the tests already on the target: every test runs',
      base + [commit([decl])] + promote() + [
          op('read', 's', None, branch=BR, object_id=SHEET),
          commit([{'op': 'update', 'object_id': SHEET, 'base': {'$ref': 's/version_hash'},
                   'body': {'source': 'Account { approvals: 1; }'}}])] + promote(41, error='RULE.TESTS_FAILED', details=True))
    S('a merge that changes no rule object is not gated',
      base + [commit([decl, wrong])] + [
          {'op': 'create_branch', 'input': {'name': 'feature/data', 'from': 'main'}},
          commit([create(uid(3), 'Customer', 'c-1', {'name': 'Cust'})], branch='feature/data'),
          op('merge', None, None, source='feature/data', target='main'), main_head])
    S('a merge into an unprotected branch is not gated',
      base + [commit([decl, wrong]), {'op': 'create_branch', 'input': {'name': 'feature/next', 'from': 'main'}},
              op('merge', None, None, source=BR, target='feature/next'), run(branch='feature/next')])


def simulation(g):
    """STD-LGS-044 since 1.0-rc10 (findings S5-1, -2, -4, -5, -7, -8, -12, -14 of PH-2 step 5):
    the replacements of VER-CONF-5180…5184 and the new cases."""
    from . import approvals as ap
    from .rules import CLASSES as RULE_CLASSES, BR, FB, SHEET
    from .sheets import sheet
    ex, read, commit = ap.ex, ap.read, ap.commit
    CAND = 'feature/candidate'
    DAY2, DAY3 = '2026-03-16T10:00:00.000000Z', '2026-03-17T10:00:00.000000Z'
    DENY = 'Account { decisions: [{name: "no_close", outcome: "deny"}]; }'

    def S(desc, steps, also=()):
        g.vector('STD-LGS-044', desc, setup=[{'op': 'set_now', 'input': {'now': NOW}},
                                             {'op': 'load_genesis', 'input': {'classes': RULE_CLASSES}}, FB],
                 steps=steps, prototype=False, also=also)

    def now(t):
        return op('set_now', None, None, now=t)

    def backdated(ch, frm='2026-03-01'):
        return dict(ch, valid={'from': frm})

    def sim(budget=10, error=None, **kw):
        return op('simulate', None, error, source=CAND, target=BR, budget={'processes': budget},
                  run_id=uid(700), **kw)
    deploy = [commit([ap.ACCT, ap.ACC])]
    hist = [ex(defer=False, pid=1), now(DAY2), ex('rename', pid=2, defer=False, params={'name': 'Acme Two'}), now(DAY3),
            {'op': 'create_branch', 'input': {'name': CAND, 'from': BR}}]
    cand = hist + [commit([backdated(sheet(SHEET, 'd', DENY))], branch=CAND)]

    S('a simulation re-runs historical port calls with the candidate rules valid at their dates and reports the '
      'outcomes that differ from the control re-run', deploy + cand + [sim(**{'from': '2026-03-01', 'to': '2026-04-01'})])
    S('a budget smaller than the selection gives partial results with the coverage', deploy + cand + [sim(budget=1)])
    S('a selection by port limits the simulated calls', deploy + cand + [sim(select={'port': 'rename'})])
    S('the run is stored as an object with the control outcomes', deploy + cand + [sim(), read(uid(700))])
    S('a simulation releases no effects of its re-runs', deploy + cand + [
        op('outbox', 'o', None), sim(), {'op': 'outbox', 'input': {}, 'same_as': 'o'}])
    S('a candidate applies to a re-run only where it is valid at the date of the call: the re-runs take the recorded now',
      deploy + hist + [commit([sheet(SHEET, 'd', DENY)], branch=CAND), sim()])
    # a historical call that failed: its error code is recorded and compared (S5-1)
    held = [commit([ap.ACCT, ap.ACC, sheet(SHEET, 'd', 'Account { approvals: 1; }')]),
            ex(defer=False, pid=1, error='RULE.DECISION_REQUIRES'), now(DAY3),
            {'op': 'create_branch', 'input': {'name': CAND, 'from': BR}}]
    S('a historical call that failed is compared by its error code: the same failure is no change',
      held + [commit([backdated(create(uid(71), 'GovernanceSheet', 'other', sheet(uid(71), 'other', 'Customer { approvals: 1; }')['body']))],
                     branch=CAND), sim()])
    S('a rule ended on the source is ended on the sandbox of the re-run',
      held + [op('read', 's', None, branch=CAND, object_id=SHEET),
              commit([{'op': 'end', 'object_id': SHEET, 'base': {'$ref': 's/version_hash'}, 'valid': {'from': '2026-03-10'}}],
                     branch=CAND), sim()])
    S('a historical call that was deferred is re-run with its recorded request',
      [commit([ap.ACCT, ap.ACC, sheet(SHEET, 'd', 'Account { approvals: 1; }')]), ex(pid=1), now(DAY3),
       {'op': 'create_branch', 'input': {'name': CAND, 'from': BR}},
       op('read', 's', None, branch=CAND, object_id=SHEET),
       commit([{'op': 'update', 'object_id': SHEET, 'base': {'$ref': 's/version_hash'}, 'body': {'source': DENY},
                'valid': {'from': '2026-03-15'}}], branch=CAND), sim()])
    # the change set of a run (S5-8, S5-7)
    def cs(action, **kw):
        return op('change_set', None, kw.pop('error', None), action=action, id=kw.pop('id', uid(40)), **kw)
    S('an unknown change set fails the simulation before anything runs', deploy + cand + [
        sim(change_set=uid(41), error='IAM.NOT_FOUND'), op('read', None, 'IAM.NOT_FOUND', branch=BR, object_id=uid(700))])
    S('the change set of a simulation is one of its source and its target', deploy + cand + [
        {'op': 'create_branch', 'input': {'name': 'feature/other', 'from': BR}},
        cs('open', source='feature/other', target=BR, title='other'),
        sim(change_set=uid(40), error='MODEL.INVALID_VALUE')])
    S('a run linked from an approved change set leaves its approvals standing', deploy + cand + [
        cs('open', source=CAND, target=BR, title='deny closes'), cs('submit'), cs('approve', approver=ap.CHECKER),
        sim(change_set=uid(40)), cs('get'), cs('merge')], also=('STD-VER-021',))
    S('a simulation on an archived target fails', deploy + cand + [
        now('2026-12-01T10:00:00.000000Z'), sim(error='VER.BRANCH_ARCHIVED')])
    S('a simulation leaves no pending change and no process of its re-runs',
      [commit([ap.ACCT, ap.ACC, sheet(SHEET, 'd', 'Account { approvals: 1; }')]), ex(pid=1), now(DAY3),
       {'op': 'create_branch', 'input': {'name': CAND, 'from': BR}},
       op('pending_change', 'p', None, pending_change_id=ap.PC), sim(),
       {'op': 'pending_change', 'input': {'pending_change_id': ap.PC}, 'same_as': 'p/'}])


def misc(g):
    """Findings E-3 and E-7 of PH-2 step 4."""
    from . import periods as per
    g.pure('STD-EXPR-005', 'money() takes a number: decimal text is a type error', 'eval_expr',
           {'expr': 'money("12.50", "USD")', 'ctx': {}}, error='LOGIC.TYPE_ERROR', prototype=False)
    g.vector('STD-KIND-033', 'the name of a projection is a slug', setup=[{'op': 'set_now', 'input': {'now': NOW}}],
             steps=[{'op': 'load_genesis', 'input': {'classes': [dict(per.BANK, projections=[{'name': n}])]},
                     'error': 'MODEL.INVALID_NAME'} for n in ('By Account', 'bank account', '-bank')] +
                   [{'op': 'load_genesis', 'input': {'classes': [dict(per.BANK, projections=[{'name': 'bank-2'}])]}}],
             prototype=False)


def cases(g):
    misc(g)
    sagas(g)
    approvals(g)
    ubtp(g)
    tables(g)
    attachments(g)
    rule_tests(g)
    simulation(g)

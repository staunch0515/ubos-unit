"""Vector cases of BPA 1.0-rc13 (PH-3 step 7a, DEC-126): the clause needs of PH-3 steps 3 to 6
that DEC-119, DEC-121, DEC-122, DEC-124 and DEC-125 target to this release candidate.
The module is generated last, so the vectors of the earlier releases keep their identifiers.
Not required of the PH-0 prototype."""
import copy

from .common import uid, NOW, create, cls, field
from .model import port
from .sheets import op, sheet


def pending(g):
    """Finding LV-21 (STD-TXN-060): a decision, a withdrawal or a reassignment of a pending change that
    has ended is refused with its state. The vectors replace those of the earlier releases that
    expected the state without an error."""
    from . import approvals as ap
    from . import rc9, rc10                                     # noqa: F401
    C = 'STD-TXN-060'
    BR, MAKER, CHECKER, CHECKER2, PC = ap.BR, ap.MAKER, ap.CHECKER, ap.CHECKER2, ap.PC
    ex, approve, read, pend = ap.ex, ap.approve, ap.read, ap.pending
    one, two = 'Account { approvals: 1; }', 'Account { approvals: 2; }'
    ENDED = 'FLOW.TRANSITION_NOT_ALLOWED'

    def S(desc, steps, also=()):
        g.vector(C, desc, setup=[{'op': 'set_now', 'input': {'now': NOW}},
                                 {'op': 'load_genesis', 'input': {'classes': ap.RULE_CLASSES}}, ap.FB],
                 steps=steps, prototype=False, also=also)
    deploy = [ap.commit([ap.ACCT, ap.ACC])]

    def needs(src):
        return deploy + [ap.commit([sheet(ap.SHEET, 'd', src)])]

    def now(t):
        return op('set_now', None, None, now=t)

    def edit(label='r'):
        return [op('read', label, None, branch=BR, object_id=uid(1)),
                ap.commit([{'op': 'update', 'object_id': uid(1), 'base': {'$ref': '%s/version_hash' % label},
                            'body': {'balance': '90'}}])]

    def withdraw(principal=MAKER, error=None, details=False, **kw):
        s = op('withdraw_pending_change', None, error, pending_change_id=PC, principal=principal, **kw)
        if details:
            s['details'] = True
        return s

    def refused(approver=CHECKER2, **kw):
        return approve(approver, error=ENDED, details=True, **kw)
    outbox = op('outbox', None, None)
    S('a decision on a rejected pending change is refused with its state; the rejection stays',
      needs(one) + [ex(), approve(decision='reject', comment='not now'), refused(), pend(), read()])
    S('an approval after the expiry is refused with the state expired; nothing is applied',
      needs('Account { approvals: {count: 1, expires_in: "P1D"}; }') + [
          ex(), now('2026-03-17T10:00:00.000000Z'), refused(CHECKER), pend(), read()])
    S('an approval after a change of the subject is refused with the state invalidated; the earlier approvals are void',
      needs(two) + [ex(), approve()] + edit() + [refused(), pend(), read()])
    S('a pending change without expires_in expires after the default of 30 days and then refuses a decision',
      needs(one) + [ex(), pend(), now('2026-04-14T09:59:59.000000Z'), pend(),
                    now('2026-04-14T10:00:00.000000Z'), pend(), refused(CHECKER), read()])
    S('a re-run does not extend the expiry of the request it re-runs: a later approval is refused as expired',
      needs('Account { approvals: {count: 1, expires_in: "P3D"}; }') + [ex()] + edit() + [
          pend(), now(rc9.LATER), ex(pid=2, rerun_of=PC), now('2026-03-18T10:00:00.000000Z'),
          approve(pc=uid(502), error=ENDED, details=True), read()])
    S('the requester withdraws a pending change; its approvals are void and a later decision is refused',
      needs(two) + [ex(), approve(), withdraw(reason='entered twice'), refused(), pend(), read(), outbox])
    S('the withdrawal of a pending change that was applied is refused with its state',
      needs(one) + [ex(), approve(), withdraw(error=ENDED, details=True), read()])
    S('a second withdrawal is refused: the pending change is withdrawn',
      needs(one) + [ex(), withdraw(), withdraw(error=ENDED, details=True), pend()])
    S('a decision on an applied pending change is refused and applies nothing twice',
      needs(one) + [ex(), approve(), refused(), read()])
    S('a refused decision records no approval and emits no event',
      needs(one) + [ex(), approve(decision='reject'), outbox, refused(), pend(), outbox])
    S('a principal who is not the requester is denied before the state is judged',
      needs(one) + [ex(), approve(), withdraw(CHECKER, error='IAM.DENIED', details=True)])
    S('a decision on an ended pending change is refused whoever decides, eligible or not',
      needs('Account { approvals: {count: 1, principals: ["%s"]}; }' % CHECKER) + [
          ex(), approve(), refused(MAKER)])
    S('the final approval whose applying commit fails answers the pending change as invalidated, without an error',
      needs('Account { approvals: {count: 2, incompatible: ["peek"]}; }') + [
          ex(), approve(), ex('peek', pid=2, defer=False, initiator=CHECKER), approve(CHECKER2), refused(MAKER), read()],
      also=('STD-LGS-042',))


def saga_pending(g):
    """STD-TXN-081 with LV-21: a decision on the pending change of a deferred step whose attempt timed out."""
    from . import workflows as wf
    BR, A1, S1 = wf.BR, wf.A1, wf.S1
    V1, URIV = uid(3), 'ubos://acme/Vault/v-1'
    VAULT = cls('Vault', [], parent='Account')
    T1 = '2026-03-15T10:05:00.000000Z'
    RESERVE = wf.SAGA_STEPS[0]
    STORE = {'name': 'store', 'process': {'target': URIV, 'port': 'credit', 'params': {'amount': 30}, 'defer': True},
             'compensation': {'target': URIV, 'port': 'debit', 'params': {'amount': 30}}}
    PCREF = {'$ref': 'r/waiting/pending_change_id'}
    pc = op('pending_change', None, None, pending_change_id=PCREF)
    g.vector('STD-TXN-081', 'the timeout of a deferred step ends its pending change when it is recorded; a later approval is refused',
             setup=[wf.now(NOW), {'op': 'load_genesis', 'input': {'classes': wf.WF_CLASSES + [VAULT]}},
                    {'op': 'create_branch', 'input': {'name': BR, 'from': 'main'}},
                    wf.commit([wf.WFA, wf.ACC1, wf.ACC2, sheet(uid(900), 'd', 'Vault { approvals: 1; }'),
                               create(V1, 'Vault', 'v-1', {'name': 'Vault', 'balance': '0', 'status': 'open'})]),
                    wf.commit([wf.saga([RESERVE, dict(STORE, timeout='PT5M')])], label='s')],
             steps=[wf.run(label='r'), wf.now(T1), wf.run(), pc,
                    dict(op('approve', None, 'FLOW.TRANSITION_NOT_ALLOWED', pending_change_id=PCREF, approver=wf.CHECKER),
                         details=True),
                    wf.rd(V1), wf.rd(A1)], prototype=False, also=('STD-TXN-060',))


def ports(g):
    """STD-CLS-003, STD-CLS-050 (DEC-123, DEC-124 item 1a, finding LV-16): `ui.hidden` and `ui.label` of a
    port; a change of `ui` or of the description of a port alone is an annotation."""
    from . import evolution as ev

    def decl(**ui):
        return cls('Order', [field('title', 'text', True)],
                   ports=[dict(port('approve', 'acme.orders#approve'), ui=ui)])

    def load(desc, error=None, **ui):
        g.vector('STD-CLS-003', desc, [op('load_genesis', None, error, classes=[decl(**ui)])] +
                 ([] if error else [op('class_at', None, None, branch='main', **{'class': 'Order'})]),
                 setup=[{'op': 'set_now', 'input': {'now': NOW}}], prototype=False)
    load('a port states ui.hidden and ui.label', hidden=True, label='Approve order')
    load('ui.hidden of a port is a boolean', 'MODEL.INVALID_VALUE', hidden='yes')
    load('ui.label of a port is a text', 'MODEL.INVALID_VALUE', label=7)
    load('other members of ui are kept as given', icon='check', confirm='Approve this order?')

    P1 = port('rate', 'acme.crm#rate', params=[field('stars', 'integer', True)])
    with_ports = lambda *ports_: dict(ev.CUST, ports=list(ports_))  # noqa: E731

    def classify(desc, new_port, old_port=P1):
        g.pure('STD-CLS-050', desc, 'classify_change',
               {'from': with_ports(old_port), 'to': dict(with_ports(new_port), schema_version=2), 'stored': []},
               prototype=False)
    classify('a change of the ui of a port alone is an annotation', dict(P1, ui={'hidden': True}))
    classify('a changed label of a port in ui is an annotation', dict(P1, ui={'label': 'Rate it'}),
             dict(P1, ui={'label': 'Rate'}))
    classify('a changed description of a port is an annotation', dict(P1, description='Rate the customer from 1 to 5'))
    classify('a change of ui together with another member of a port stays breaking',
             dict(P1, ui={'hidden': True}, permission='rate.strict'))
    classify('a change of ui together with an added optional parameter is additive',
             dict(P1, ui={'hidden': True}, params=P1['params'] + [field('note', 'text')]))


def workflows(g):
    """STD-TXN-090, STD-ISA-056 (DEC-119, DEC-121 item 2): an action step that defers, the role an
    instance was started with, and `run.workflow` of a request that is deferred."""
    from . import workflows as w
    from . import rules as r
    from .execution import asset, fn
    T, I = 'STD-TXN-090', 'STD-ISA-056'
    V1, URIV = uid(3), 'ubos://acme/Vault/v-1'
    S1, URIS = uid(4), 'ubos://acme/Safe/s-1'
    VAULT = cls('Vault', [], parent='Account', ports=[port('open', 'acme.vault#open')])
    SAFE = cls('Safe', [], parent='Account',
               ports=[dict(port('seal', 'acme.wf#ok'), guards=['ctx.role == "manager"']),
                      dict(port('robot', 'acme.wf#ok'), guards=['ctx.principal_kind == "service"'])])
    VLT = create(V1, 'Vault', 'v-1', {'name': 'Vault', 'balance': '0', 'status': 'open'})
    SAF = create(S1, 'Safe', 's-1', {'name': 'Safe', 'balance': '0', 'status': 'open'})
    NEEDS = sheet(uid(900), 'd', 'Vault { approvals: 1; }')

    def act(port_='credit', nxt='done', **kw):
        credit = {'params': {'amount': 'params.amount'}, 'result': 'balance'} if port_ == 'credit' else {}
        return dict({'type': 'action', 'target': URIV if port_ == 'credit' else URIS, 'port': port_, 'next': nxt},
                    **dict(credit, **kw))
    STORE = w.wfdef(73, 'store', {'store': act(defer=True), 'done': w.END}, 'store')
    STRICT = w.wfdef(74, 'strict', {'store': act(), 'done': w.END}, 'store')
    SEAL = w.wfdef(75, 'seal', {'seal': act('seal'), 'done': w.END}, 'seal')
    ROBOT = w.wfdef(76, 'robot', {'go': act('robot'), 'done': w.END}, 'go')
    TWO = w.wfdef(77, 'two', {'ask': {'type': 'human_task', 'next': 'seal'}, 'seal': act('seal'), 'done': w.END}, 'ask')
    START = {'do': 'run.workflow', 'args': {'definition': '"ubos://acme/WorkflowDefinition/seal"',
                                            'variables': {'amount': '5'}, 'instance_id': '"%s"' % uid(300)}, 'as': 'wf'}
    OPEN = asset(82, 'acme.vault', {'open': fn([
        {'do': 'read.get', 'args': {'target': 'self_id'}},
        {'do': 'commit.update', 'args': {'target': 'self_id', 'set': {'status': '"sealing"'}}}, START,
        {'return': 'wf.instance_id'}])}, caps=('commit', 'read', 'run'))

    def S(clause, desc, steps, extra=(), also=()):
        g.vector(clause, desc, setup=[w.now(NOW), {'op': 'load_genesis', 'input': {'classes': w.WF_CLASSES + [VAULT, SAFE]}},
                                      {'op': 'create_branch', 'input': {'name': w.BR, 'from': 'main'}},
                                      w.commit([w.WFA, OPEN, w.ACC1, w.ACC2, VLT, SAF, STORE, STRICT, SEAL, ROBOT, TWO] + list(extra),
                                               label='d')],
                 steps=steps, prototype=False, also=also)

    def start(n, iid=w.I1, error=None, **kw):
        return op('start_workflow', None, error, branch=w.BR, definition=uid(n), instance_id=iid,
                  variables={'amount': 30}, **kw)
    events = dict(op('outbox', 'o', None), check=False)
    PCREF = {'$ref': 'o/effects/0/payload/pending_change_id'}
    pc = op('pending_change', None, None, pending_change_id=PCREF)
    ok = op('approve', None, None, pending_change_id=PCREF, approver=w.CHECKER)
    # ---- an action step that defers (DEC-121 item 2) ----
    S(T, 'an action step with defer stores a pending change where the port needs an approval; the step is done',
      [start(73), w.rd(w.I1), w.rd(V1), events, pc, ok, w.rd(V1)], extra=[NEEDS], also=('STD-TXN-060',))
    S(T, 'an action step without defer fails where the port needs an approval',
      [start(74), w.rd(w.I1), w.rd(V1)], extra=[NEEDS])
    S(T, 'an action step with defer whose port needs no approval commits as any action does',
      [start(73), w.rd(w.I1), w.rd(V1)])
    S(T, 'defer of an action step is a boolean',
      [w.commit([w.wfdef(90, 'broken', {'store': act(defer='yes'), 'done': w.END}, 'store')],
                error='MODEL.INVALID_VALUE')])
    # ---- the role and the kind an instance was started with (DEC-119) ----
    S(T, 'the action steps of an instance run in the role it was started with',
      [start(75, ctx={'role': 'manager'}), w.rd(w.I1), w.rd(V1)])
    S(T, 'an instance started without a role has none: a guard on the role fails its action',
      [start(75), w.rd(w.I1), w.rd(V1)])
    S(T, 'an instance started in another role fails the guard of its action',
      [start(75, ctx={'role': 'clerk'}), w.rd(w.I1), w.rd(V1)])
    S(T, 'the kind of the principal an instance was started with is the kind its action steps run as',
      [start(76, ctx={'principal_kind': 'service'}), w.rd(w.I1), w.rd(V1)])
    S(T, 'the role of an instance is that of its start, whoever completes a task of it later',
      [start(77, ctx={'role': 'manager'}), w.task('ask', principal=w.OTHER), w.rd(w.I1), w.rd(V1)],
      also=('STD-TXN-091',))
    S(T, 'the context of a start is a map', [start(75, ctx='manager', error='MODEL.INVALID_VALUE')])
    # ---- run.workflow (STD-ISA-056) ----
    def prog(n, *body):
        return asset(n, 'acme.app%d' % n, {'main': fn(list(body), [])}, caps=('commit', 'read', 'run'))

    def run(n, error=None, label=None, **kw):
        return r.run('acme.app%d' % n, branch=w.BR, error=error, label=label, **kw)

    def open_(**kw):
        return op('execute', None, None, branch=w.BR, target=URIV, port='open', params={}, defer=True,
                  process={'process_id': uid(501), 'initiator': w.OPERATOR}, **kw)
    absent = op('read', None, 'IAM.NOT_FOUND', branch=w.BR, object_id=uid(300))
    decide = lambda **kw: op('approve', None, None, pending_change_id=uid(501), approver=w.CHECKER, **kw)  # noqa: E731
    S(I, 'an instance that run.workflow starts runs in the role of the process that started it',
      [w.commit([prog(85, START, {'return': 'wf.instance_id'})]), run(85, ctx={'role': 'manager'}), w.rd(uid(300))],
      also=(T,))
    S(I, 'an instance that run.workflow starts in a process without a role has none',
      [w.commit([prog(85, START, {'return': 'wf.instance_id'})]), run(85), w.rd(uid(300))], also=(T,))
    S(I, 'run.workflow of a deferred request creates its instance in the commit that applies the pending change',
      [open_(ctx={'role': 'manager'}), absent, w.rd(V1), decide(), w.rd(uid(300)), w.rd(V1)],
      extra=[NEEDS], also=(T, 'STD-TXN-060'))
    S(I, 'the instance of a deferred request runs in the role of the request, not in that of the approver',
      [open_(ctx={'role': 'clerk'}), decide(roles=['manager']), w.rd(uid(300))], extra=[NEEDS], also=(T, 'STD-TXN-060'))
    S(I, 'a deferred request that is rejected starts no instance',
      [open_(ctx={'role': 'manager'}), decide(decision='reject'), absent, w.rd(V1)], extra=[NEEDS], also=('STD-TXN-060',))

def serializable(g):
    """STD-TXN-022, STD-ISA-037 (DEC-122 item 1, finding LV-23): the read set of a serializable process
    holds the totals of its `read.balance` and the objects of its queries; a function states the mode."""
    from . import rules as r
    from .execution import asset, fn
    C = 'STD-TXN-022'
    U1 = 'ubos://acme/Account/a-1'
    ACC = [create(uid(1), 'Account', 'a-1', {'name': 'One', 'balance': '100'}),
           create(uid(2), 'Account', 'a-2', {'name': 'Two', 'balance': '0'})]

    def mv(n, acct, amount, d='2026-03-15'):
        u = 'ubos://acme/Account/%s' % acct
        return {'op': 'append', 'class': 'CashMove', 'ledger_key': {'account': u}, 'entry_id': uid(700 + n), 'valid_at': d,
                'body': {'account': u, 'amount': amount}}
    BAL = {'do': 'read.balance', 'args': {'class': '"CashMove"', 'ledger_key': {'account': '"%s"' % U1}}, 'as': 'b'}
    DRAW = {'do': 'commit.append', 'args': {'class': '"CashMove"', 'ledger_key': {'account': '"%s"' % U1},
                                            'fields': {'account': '"%s"' % U1, 'amount': '5.0'}}}
    QRY = {'do': 'search.query', 'args': {'query': {'from': '"Account"', 'where': '"this.balance > 50"'}}, 'as': 'q'}
    MARK = {'do': 'commit.create', 'args': {'class': '"Account"', 'slug': '"count"',
                                            'fields': {'name': '"Count"'}}}

    def app(n, *body, **extra):
        return asset(n, 'acme.app%d' % n, {'main': fn(list(body), [], **extra)}, caps=('commit', 'read', 'search'))
    sweep = [BAL, DRAW, {'return': 'b.totals.amount'}]
    count = [QRY, MARK, {'return': 'count(q.items)'}]

    def S(desc, steps, also=()):
        g.vector(C, desc, setup=[{'op': 'set_now', 'input': {'now': NOW}},
                                 {'op': 'load_genesis', 'input': {'classes': r.CLASSES}}, r.FB,
                                 r.commit(ACC + [mv(1, 'a-1', '40')], label='d')],
                 steps=steps, prototype=False, also=also)

    def run(n, error=None, details=False, **kw):
        s = r.run('acme.app%d' % n, error=error, **kw)
        if details:
            s['details'] = True
        return s
    other = lambda *ch: [{'attempt': 1, 'changes': list(ch)}]  # noqa: E731
    led = op('read_ledger', None, None, branch=r.BR, **{'class': 'CashMove', 'ledger_key': {'account': U1}})
    NEWACC = create(uid(3), 'Account', 'a-3', {'name': 'Three', 'balance': '70'})
    SMALL = create(uid(3), 'Account', 'a-3', {'name': 'Three', 'balance': '10'})
    B = 'STD-ISA-037'
    S('the totals of a read.balance are in the read set: an entry of the key appended since fails a serializable commit',
      [r.commit([app(85, *sweep)]), run(85, 'TXN.READ_SET_CHANGED', True, serializable=True, interfere=other(mv(2, 'a-1', '5'))),
       led], also=(B,))
    S('an entry of another key leaves the read set of a read.balance unchanged',
      [r.commit([app(85, *sweep)]), run(85, serializable=True, interfere=other(mv(2, 'a-2', '5'))), led], also=(B,))
    S('an entry of the key that is not valid at the asof of the read leaves the read set unchanged',
      [r.commit([app(85, *sweep)]), run(85, serializable=True, interfere=other(mv(2, 'a-1', '5', d='2027-01-01'))), led],
      also=(B,))
    S('a process that is not serializable commits on the totals of its snapshot',
      [r.commit([app(85, *sweep)]), run(85, interfere=other(mv(2, 'a-1', '5'))), led], also=(B,))
    S('a function states serializable: its process is serializable without the request saying so',
      [r.commit([app(85, *sweep, serializable=True)]),
       run(85, 'TXN.READ_SET_CHANGED', True, interfere=other(mv(2, 'a-1', '5'))), led], also=(B, 'STD-CTX-001'))
    S('a retryable serializable function is executed again on the new totals',
      [r.commit([app(85, *sweep, serializable=True, retryable=True)]), run(85, interfere=other(mv(2, 'a-1', '5'))), led],
      also=(B, 'STD-TXN-023'))
    S('the objects of a query are in the read set: an object that joins the result since fails a serializable commit',
      [r.commit([app(86, *count)]), run(86, 'TXN.READ_SET_CHANGED', True, serializable=True, interfere=other(NEWACC))],
      also=('STD-ISA-080',))
    S('a commit that leaves the result of a query as it was does not change the read set',
      [r.commit([app(86, *count)]), run(86, serializable=True, interfere=other(SMALL)),
       op('query', None, None, branch=r.BR, **{'from': 'Account', 'where': 'this.name == "Count"'})], also=('STD-ISA-080',))


def firing(g):
    """STD-TXN-095 (DEC-125 item 3): a firing takes the context and the grants a host states for the
    principal the schedule runs as."""
    from . import rules as r
    C = 'STD-TXN-095'
    BR = r.BR
    JOBS = 'did:ubos:acme:01900000-0000-7000-8000-000000000030'
    S1, A1, T1 = uid(70), uid(1), uid(2)
    TILL = cls('Till', [], parent='Account',
               ports=[dict(port('rename', 'acme.acct#rename', params=[field('name', 'text', True)]),
                           guards=['ctx.role == "treasurer"'])])
    ACCT1 = create(A1, 'Account', 'cash', {'name': 'Cash'})
    TILL1 = create(T1, 'Till', 'till', {'name': 'Till'})
    SLOT, LATER = '2026-03-16T18:00:00.000000Z', '2026-03-16T18:00:05.000000Z'

    def sched(target='ubos://acme/Account/cash', **kw):
        body = {'name': 'nightly', 'rule': {'cron': '0 18 * * 1-5'}, 'run_as': JOBS,
                'target': {'kind': 'port', 'target': target, 'port': 'rename',
                           'params': {'name': {'expr': 'format("Cash {0}", params.date)'}}}}
        body.update(kw)
        return create(S1, 'Schedule', 'nightly', body)

    def V(desc, steps, also=()):
        g.vector(C, desc, setup=[{'op': 'set_now', 'input': {'now': NOW}},
                                 {'op': 'load_genesis', 'input': {'classes': r.CLASSES + [TILL]}}, r.FB,
                                 r.commit([r.ACCT, ACCT1, TILL1])],
                 steps=steps, prototype=False, also=also)
    now = {'op': 'set_now', 'input': {'now': LATER}}

    def fire(error=None, details=False, **kw):
        s = op('fire_schedule', None, error, branch=BR, schedule=S1, slot=SLOT, **kw)
        if details:
            s['details'] = True
        return s
    rd = lambda oid=A1: op('read', None, None, branch=BR, object_id=oid)  # noqa: E731
    TILL_S = sched('ubos://acme/Till/till')
    V('a firing runs in the role the host states for the principal of the schedule',
      [r.commit([TILL_S]), now, fire(ctx={'role': 'treasurer', 'principal_kind': 'service'}), rd(T1)])
    V('a firing without a stated role has none: the guard of the port fails it',
      [r.commit([TILL_S]), now, fire('FLOW.GUARD_FAILED'), rd(T1)])
    V('the principal of a firing is the one the schedule runs as: a context that names another is refused',
      [r.commit([sched()]), now, fire('MODEL.INVALID_VALUE', True, ctx={'principal': r.APPROVER, 'role': 'treasurer'}), rd()])
    V('a context may repeat the principal of the schedule',
      [r.commit([sched()]), now, fire(ctx={'principal': JOBS, 'principal_kind': 'service'}), rd()])
    V('a firing with grants is authorized as a request of the principal: without the permission of the port it is denied',
      [r.commit([sched()]), now, fire('IAM.DENIED', grants=['read']), rd()])
    V('a firing with the grants of the port runs',
      [r.commit([sched()]), now, fire(grants=['read', 'rename', 'update']), rd()])
    V('a firing that was refused has not fired its slot: it is fired when the principal may',
      [r.commit([sched()]), now, fire('IAM.DENIED', grants=['read']), fire(grants=['read', 'rename', 'update']), fire(), rd()])


def protocol(g):
    """STD-PROTO-014 (DEC-121 item 2, findings LV-21 and the reassignment of PH-3 step 4c): the request
    kind `reassign`; a decision on an ended pending change over the protocol."""
    from . import ubtp as ub, approvals as ap
    U, hs, mutate, vmut, commit, BR, PID = ub.U, ub.hs, ub.mutate, ub.vmut, ub.commit, ub.BR, ub.PID
    MAKER, CHECKER, CHECKER2 = ap.MAKER, ap.CHECKER, ap.CHECKER2
    C = 'STD-PROTO-014'
    T = 'ubos://acme/Account/a-1'
    acct = create(uid(1), 'Account', 'a-1', {'name': 'Acme', 'balance': '100', 'status': 'open'})
    NAMED = 'Account { approvals: {count: 1, principals: ["%s"]}; }' % CHECKER

    def S(desc, steps, src=NAMED, also=()):
        g.vector(C, desc, setup=[{'op': 'set_now', 'input': {'now': NOW}},
                                 {'op': 'load_genesis', 'input': {'classes': ub.CLASSES}}, ub.FB,
                                 commit([ub.ACCT, acct, sheet(ub.SHEET, 'd', src)])],
                 steps=steps, prototype=False, also=also)
    close = {'target': T, 'name': 'close'}
    rd = {'op': 'read', 'input': {'branch': BR, 'object_id': uid(1)}}
    pc = {'$ref': PID}
    request = U([hs(principal=MAKER), mutate(1, port=close, idempotency_key='k')], 'u', session='maker')
    seen = op('pending_change', None, None, pending_change_id=pc)

    def as_(who, i, kind, session, grants=None, **value):
        return U([hs(principal=who, grants=grants), vmut(i, kind, dict({'pending_change_id': pc}, **value))], session=session)
    S('reassign passes the place of a named approver to another principal, as the principal of the session',
      [request, as_(CHECKER, 1, 'reassign', 'c1', to=CHECKER2, comment='on leave'), seen,
       as_(CHECKER, 1, 'approve', 'c1b'), as_(CHECKER2, 1, 'approve', 'c2'), rd], also=('STD-LGS-041',))
    S('reassign needs the change.approve permission when the credentials carry grants',
      [request, as_(CHECKER, 1, 'reassign', 'c1', grants=('read',), to=CHECKER2), seen])
    S('a principal who is not a named approver does not reassign over the protocol',
      [request, as_(CHECKER2, 1, 'reassign', 'c2', to=ub.DID), seen],
      also=('STD-LGS-041',))
    S('the principal of a reassignment comes from the session, not from the body',
      [request, as_(CHECKER, 1, 'reassign', 'c1', to=CHECKER2, principal=CHECKER)])
    S('a decision over the protocol on a pending change that has ended is refused with its state',
      [request, as_(CHECKER, 1, 'approve', 'c1', decision='reject'), as_(CHECKER, 2, 'approve', 'c1b'),
       as_(MAKER, 1, 'withdraw', 'm2'), as_(CHECKER, 3, 'reassign', 'c1c', to=CHECKER2), rd], also=('STD-TXN-060',))


def scenarios(g):
    """STD-PKG-003 (DEC-119, DEC-121 item 2 findings LV-18, DEC-122 item 1 finding LV-22): the role of
    the principal of a step, a call that defers, steps that decide a pending change, and the branch
    of a scenario with a clock."""
    from . import packages as pk
    C = 'STD-PKG-003'
    CLOCK = '2027-01-04T09:00:00.000000Z'
    GS = pk.gcls(ports=[dict(port('rename', 'acme.gadgets#rename', params=[field('name', 'text', True)])),
                        dict(port('bless', 'acme.gadgets#rename', params=[field('name', 'text', True)]),
                             guards=['ctx.role == "manager"'])])
    RULE = pk.obj('rules/approvals', pk.SHEET, 'GovernanceSheet', 'gadget-approvals',
                  sheet(pk.SHEET, 'gadget-approvals', 'Gadget { approvals: 1; }', name='acme.gadgets.approvals')['body'])
    ROLES = pk.obj('rules/approvals', pk.SHEET, 'GovernanceSheet', 'gadget-approvals',
                   sheet(pk.SHEET, 'gadget-approvals', 'Gadget { approvals: {count: 1, roles: ["manager"]}; }',
                         name='acme.gadgets.approvals')['body'])
    NAMED = pk.obj('rules/approvals', pk.SHEET, 'GovernanceSheet', 'gadget-approvals',
                   sheet(pk.SHEET, 'gadget-approvals', 'Gadget { approvals: {count: 1, principals: ["%s"]}; }' % pk.CHECKER,
                         name='acme.gadgets.approvals')['body'])
    THIRD = 'did:ubos:acme:01900000-0000-7000-8000-000000000022'

    def buk(steps, *extra, clock=CLOCK):
        sc = {'name': 'flow', 'steps': steps}
        if clock:
            sc['clock'] = clock
        return pk.arch(pk.man(capabilities=['commit', 'read']),
                       [pk.it('classes/gadget', 'class', GS), pk.seed(), pk.LOGIC_ITEM,
                        pk.it('scenarios/flow', 'scenario', sc)] + list(extra))

    def ok(desc, steps, *extra, also=(), clock=CLOCK):
        g.vector(C, desc, [pk.stage(buk(steps, *extra, clock=clock), 1, pk.FB, check=True, strip=('lock', 'categories'))],
                 setup=list(pk.SETUP + pk.FEATURE), prototype=False, also=also)

    def refused(desc, steps, *extra, also=()):
        g.vector(C, desc, [dict(pk.stage(buk(steps, *extra), 1, pk.FB, error='PKG.VALIDATION_FAILED'), details=True)],
                 setup=list(pk.SETUP + pk.FEATURE), prototype=False, also=also)

    def call(name, port_='rename', **kw):
        return dict({'do': 'call', 'target': pk.SEED1, 'port': port_, 'params': {'name': name}}, **kw)
    ask = call('Two', defer=True, label='ask', **{'as': pk.MAKER})
    PCS = {'$step': 'ask/pending/pending_change_id'}
    is_ = lambda name: {'do': 'read', 'object': pk.SEED1, 'expect': {'name': name}}  # noqa: E731
    # ---- the role of the principal of a step (DEC-119) ----
    ok('a step runs in the role it names for its principal',
       [call('Blessed', 'bless', role='manager', **{'as': pk.MAKER}), is_('Blessed')])
    ok('a step without a role runs in none: the guard on the role fails as the step expects',
       [call('Blessed', 'bless', error='FLOW.GUARD_FAILED', **{'as': pk.MAKER}), is_('One')])
    # ---- a call that defers and the decisions on its pending change (finding LV-18) ----
    ok('a call step defers, a later step approves its pending change and the change is applied',
       [ask, is_('One'), {'do': 'approve', 'pending_change': PCS, 'as': pk.CHECKER, 'expect': {'state': 'applied'}},
        is_('Two')], RULE, also=('STD-TXN-060',))
    ok('a reject step ends the pending change; a later decision is refused as the step expects',
       [ask, {'do': 'reject', 'pending_change': PCS, 'as': pk.CHECKER, 'comment': 'not now',
              'expect': {'state': 'rejected'}},
        {'do': 'approve', 'pending_change': PCS, 'as': THIRD, 'error': 'FLOW.TRANSITION_NOT_ALLOWED'}, is_('One')],
       RULE, also=('STD-TXN-060',))
    ok('the requester of a pending change does not approve it in a scenario either',
       [ask, {'do': 'approve', 'pending_change': PCS, 'as': pk.MAKER, 'error': 'IAM.DENIED'}, is_('One')], RULE,
       also=('STD-LGS-042',))
    ok('a decision step states the role its principal decides in',
       [ask, {'do': 'approve', 'pending_change': PCS, 'as': pk.CHECKER, 'error': 'IAM.DENIED'},
        {'do': 'approve', 'pending_change': PCS, 'as': pk.CHECKER, 'role': 'manager', 'expect': {'state': 'applied'}},
        is_('Two')], ROLES, also=('STD-LGS-041',))
    ok('a reassign step passes the place of a named approver on',
       [ask, {'do': 'reassign', 'pending_change': PCS, 'as': pk.CHECKER, 'to': THIRD, 'comment': 'on leave'},
        {'do': 'approve', 'pending_change': PCS, 'as': pk.CHECKER, 'error': 'IAM.DENIED'},
        {'do': 'approve', 'pending_change': PCS, 'as': THIRD, 'expect': {'state': 'applied'}}, is_('Two')],
       NAMED, also=('STD-LGS-041',))
    refused('a call step without defer fails where the port needs an approval',
            [call('Two', **{'as': pk.MAKER}), is_('Two')], RULE)
    refused('a decision step whose result is not the expected one fails the scenario',
            [ask, {'do': 'approve', 'pending_change': PCS, 'as': pk.CHECKER, 'expect': {'state': 'pending'}}], RULE)
    # ---- the branch of a scenario with a clock (finding LV-22) ----
    ok('the sandbox of a scenario with a clock does not expire, however far its clock advances',
       [call('Spring', **{'as': pk.MAKER}), {'do': 'advance', 'to': '2027-09-01T09:00:00.000000Z'},
        call('Autumn', **{'as': pk.MAKER}), {'do': 'advance', 'to': '2029-01-04T09:00:00.000000Z'},
        call('Later', **{'as': pk.MAKER}), is_('Later')])
    KIND = pk.obj('rules/approvals', pk.SHEET, 'GovernanceSheet', 'gadget-approvals',
                  sheet(pk.SHEET, 'gadget-approvals', 'Gadget:ctx(branch_kind != "feature") { read_only: true; }',
                        name='acme.gadgets.approvals')['body'])
    ok('the steps of a scenario with a clock run on a feature branch of its sandbox: a rule on the kind of the branch sees it',
       [call('Two', **{'as': pk.MAKER}), is_('Two')], KIND, also=('STD-LGS-020',))
    ok('a pending change of a scenario expires as its clock advances',
       [ask, {'do': 'advance', 'to': '2027-03-01T09:00:00.000000Z'},
        {'do': 'approve', 'pending_change': PCS, 'as': pk.CHECKER, 'error': 'FLOW.TRANSITION_NOT_ALLOWED'}, is_('One')],
       RULE, also=('STD-TXN-060',))

    def bad(desc, steps, clock=CLOCK):
        content = {'name': 's', 'steps': steps}
        if clock:
            content['clock'] = clock
        g.pure(C, desc, 'buk_pack', {'manifest': pk.man(), 'items': [pk.it('scenarios/s', 'scenario', content)]},
               'PKG.ARCHIVE_INVALID', prototype=False)
    bad('the role of a step belongs to the principal the step names', [call('Two', role='manager')])
    bad('the role of a step is a text', [call('Two', role=['manager'], **{'as': pk.MAKER})])
    bad('defer of a call step is a boolean', [call('Two', defer='yes')])
    bad('a decision step names the pending change', [{'do': 'approve', 'as': pk.CHECKER}])
    bad('a decision step names the principal who decides', [{'do': 'approve', 'pending_change': pk.u(1)}])
    bad('a reassign step names the new approver',
        [{'do': 'reassign', 'pending_change': pk.u(1), 'as': pk.CHECKER}])
    bad('a scenario that defers a call states a clock', [call('Two', defer=True, **{'as': pk.MAKER})], clock=None)
    bad('a scenario that decides a pending change states a clock',
        [{'do': 'approve', 'pending_change': pk.u(1), 'as': pk.CHECKER}], clock=None)
    bad('a step of an unknown kind is refused', [{'do': 'decide', 'pending_change': pk.u(1), 'as': pk.CHECKER}])


def cases(g):
    pending(g)
    saga_pending(g)
    ports(g)
    workflows(g)
    serializable(g)
    firing(g)
    protocol(g)
    scenarios(g)

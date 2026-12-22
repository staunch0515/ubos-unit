"""Vector cases of BPA 1.0-rc11 (PH-2 step 7a, DEC-107): the findings of PH-2 step 6
(`verify/reports/ph2-6/` §3) decided by DEC-106 or left for this release — workflows (WF-1,
WF-2, WF-5, WF-9), replays (RP-1, RP-2, RP-3), compensations and pending changes (F-2, F-6,
AL-8), sagas (SG-1, SG-4, SG-5, SG-10), attachments (AL-5) — and Buk packages (STD-PKG-*).
The module is generated last, so the vectors of the earlier releases keep their identifiers.
Not required of the PH-0 prototype."""
from .common import uid, NOW, create, cls, field
from .model import port
from .sheets import op
from .execution import asset, fn
from . import workflows as wf
from . import packages

T1 = '2026-03-15T10:05:00.000000Z'
OPERATOR = wf.OPERATOR
CAL = 'ubos://acme/BusinessCalendar/us'


def calendar(holidays=(), base=None):
    body = {'name': 'us', 'holidays': list(holidays)}
    if base is None:
        return dict(create(uid(46), 'BusinessCalendar', 'us', body), valid={'from': '2026-01-01'})
    return {'op': 'update', 'object_id': uid(46), 'base': wf.base(base, uid(46)), 'body': {'holidays': list(holidays)},
            'valid': {'from': '2026-01-01', 'kind': 'supersede_from'}}


def resume(iid=wf.I1, label=None, error=None, **kw):
    return op('resume_workflow', label, error, branch=wf.BR, instance=iid, **kw)


def workflows(g):
    BR, I1, A2, URI2, END = wf.BR, wf.I1, wf.A2, wf.URI2, wf.END
    start, rd, now, commit, wfdef, pay, task, event = wf.start, wf.rd, wf.now, wf.commit, wf.wfdef, wf.pay, wf.task, wf.event
    VARS = wf.VARS + [wf.V('days', 'integer'), wf.V('at', 'instant')]
    DUE = wfdef(72, 'due-date', {'wait': {'type': 'timer', 'next': 'pay',
                                          'due': 'add_business_days(today(), params.days, "%s")' % CAL},
                                 'pay': pay(nxt='done'), 'done': END}, 'wait', VARS)
    AT = wfdef(73, 'due-at', {'wait': {'type': 'timer', 'due': 'params.at', 'next': 'pay'}, 'pay': pay(nxt='done'),
                              'done': END}, 'wait', VARS)
    BAD_DUE = wfdef(74, 'due-number', {'wait': {'type': 'timer', 'due': 'params.days', 'next': 'done'}, 'done': END},
                    'wait', VARS)
    # a routing table without a row for large amounts: the decision step cannot be executed
    ROWS = [{'when': {'amount': 'params.amount < 1000'}, 'then': {'route': 'auto'}}]
    STRICT = create(uid(75), 'DecisionTable', 'strict-routing', {
        'name': 'strict-routing', 'description': 'routing', 'hit_policy': 'first',
        'inputs': [{'name': 'amount', 'type': 'integer'}], 'outputs': [{'name': 'route', 'type': 'text'}], 'rows': ROWS})
    REPAIRED = {'op': 'update', 'object_id': uid(75), 'base': wf.base('x', uid(75)),
                'body': {'rows': ROWS + [{'when': {'amount': '-'}, 'then': {'route': 'manual'}}]}}
    ROUTE = {'type': 'decision', 'table': uid(75), 'inputs': {'amount': 'params.amount'}, 'output': 'route',
             'branches': {'auto': 'done', 'manual': 'done'}, 'default': 'done'}
    ROUTED = wfdef(76, 'routed', {'route': ROUTE, 'done': END}, 'route')

    def beside(n, slug, other):
        return wfdef(n, slug, {'fork': {'type': 'parallel', 'branches': ['other', 'route'], 'join': 'j'},
                               'other': dict(other, next='j'), 'route': dict(ROUTE, branches={'auto': 'j', 'manual': 'j'},
                                                                           default='j'),
                               'j': {'type': 'join', 'next': 'done'}, 'done': END}, 'fork')

    WITH_TASK = beside(77, 'routed-task', {'type': 'human_task', 'assignee': wf.CHECKER})
    WITH_TIMER = beside(78, 'routed-timer', {'type': 'timer', 'after': 'PT1H'})
    WITH_EVENT = beside(79, 'routed-event', {'type': 'wait_event', 'event_type': 'PaymentSettled',
                                             'correlation': 'params.ref'})
    names = ['w%02d' % n for n in range(1, 11)]
    MANY = wfdef(84, 'many', dict({'fork': {'type': 'parallel', 'branches': names, 'join': 'j'},
                                   'j': {'type': 'join', 'next': 'done'}, 'done': END},
                                  **{n: {'type': 'wait_event', 'event_type': 'PaymentSettled',
                                         'correlation': 'params.ref', 'next': 'j'} for n in names}), 'fork')
    DEFS = [DUE, AT, BAD_DUE, STRICT, ROUTED, WITH_TASK, WITH_TIMER, WITH_EVENT, MANY]

    def S(clause, desc, steps, extra=(), also=()):
        g.vector(clause, desc, setup=[now(NOW), {'op': 'load_genesis', 'input': {'classes': wf.WF_CLASSES}},
                                      {'op': 'create_branch', 'input': {'name': BR, 'from': 'main'}},
                                      commit([wf.WFA, wf.ACC1, wf.ACC2] + DEFS + list(extra), label='x')],
                 steps=steps, prototype=False, also=also)

    # ---- WF-1: due rules of timer steps (DEC-106 item 1) ----
    S('STD-TXN-090', 'a timer step names either a delay or a due rule, not both',
      [commit([wfdef(90, 'broken', {'wait': {'type': 'timer', 'after': 'PT1H', 'due': 'today()', 'next': 'done'},
                                    'done': END}, 'wait')], error='MODEL.INVALID_VALUE')])
    S('STD-TXN-091', 'the due time of a timer is computed by its rule when the step is entered, with the stored '
      'calendar of the branch; a date is due when it ends',
      [start(uid(72), days=2, amount=10), now('2026-03-17T23:59:59.999999Z'), rd(I1), now('2026-03-18T00:00:00.000000Z'),
       rd(I1), rd(A2)], extra=[calendar()])
    S('STD-TXN-091', 'a commit that changes a business calendar recomputes the due time of a waiting timer',
      [start(uid(72), days=2, amount=10), commit([calendar(['2026-03-16'], base='x')]), rd(I1),
       now('2026-03-18T00:00:00.000000Z'), rd(I1), now('2026-03-19T00:00:00.000000Z'), rd(I1)], extra=[calendar()])
    S('STD-TXN-091', 'a recomputed due time that has come fires with the calendar change',
      [start(uid(72), days=2, amount=10), now('2026-03-18T06:00:00.000000Z'), rd(I1), commit([calendar([], base='x')]),
       rd(I1), rd(A2)], extra=[calendar(['2026-03-16'])])
    S('STD-TXN-091', 'a due rule that gives an instant is due at that instant',
      [start(uid(73), at='2026-03-15T12:30:00.000000Z', amount=10), now('2026-03-15T12:29:59.999999Z'), rd(I1),
       now('2026-03-15T12:30:00.000000Z'), rd(I1)])
    S('STD-TXN-091', 'a calendar change on another branch does not move a due time',
      [start(uid(72), days=2, amount=10), {'op': 'create_branch', 'input': {'name': 'feature/other', 'from': BR}},
       commit([calendar(['2026-03-16'], base='x')], branch='feature/other'), rd(I1)], extra=[calendar()])
    # ---- WF-9: the order of waiting tokens ----
    S('STD-TXN-091', 'of the steps of one instance that wait for the same event the one that waited longest is woken, tokens in the order of their numbers',
      [start(uid(84), ref='p-1'), event('e-1', 'p-1'), event('e-2', 'p-1')])

    # ---- WF-5: failures of steps and suspension (DEC-106 item 3) ----
    def F(desc, steps, **kw):
        S('STD-TXN-093', desc, steps, **kw)

    F('a step that cannot be executed is recorded as a failure of the instance; the operation that advanced it succeeds',
      [start(uid(76), amount=5000), rd(I1)])
    F('the third failure in succession with the same error suspends the instance and releases an event',
      [start(uid(76), amount=5000), resume(), resume(), rd(I1), op('outbox')])
    F('a suspended instance is resumed by a principal with a reason; the repaired step is executed',
      [start(uid(76), amount=5000), resume(), resume(), commit([REPAIRED]),
       resume(principal=OPERATOR, reason='routing table repaired'), rd(I1)])
    F('resuming a suspended instance names the principal',
      [start(uid(76), amount=5000), resume(), resume(), resume(error='MODEL.DECLARATION_INCOMPLETE')])
    F('a suspended instance whose step still fails counts its failures again after it is resumed',
      [start(uid(76), amount=5000), resume(), resume(), resume(principal=OPERATOR), rd(I1)])
    F('a step that advances clears the failure', [start(uid(76), amount=5000), commit([REPAIRED]), resume(), rd(I1)])
    F('an instance that has ended cannot be resumed',
      [start(uid(76), amount=5), resume(principal=OPERATOR, error='FLOW.TRANSITION_NOT_ALLOWED')])
    F('a task of a suspended instance cannot be completed',
      [start(uid(77), amount=5000), resume(), resume(), task('other', error='FLOW.TRANSITION_NOT_ALLOWED')])
    F('a timer of a suspended instance does not fire before the instance is resumed',
      [start(uid(78), amount=5000), resume(), resume(), now(wf.LATER), rd(I1), commit([REPAIRED]),
       resume(principal=OPERATOR), rd(I1)])
    F('an event does not wake a suspended instance',
      [start(uid(79), amount=5000, ref='p-1'), resume(), resume(), event('e-1', 'p-1'), rd(I1)])
    F('a due rule that gives neither an instant nor a date fails its step', [start(uid(74), days=2), rd(I1)])
    F('the failure of an action is an outcome of its step and is not counted as a failure of the step',
      [start(uid(63)), rd(I1)], extra=[wf.NO_HANDLER])


def dialogues(g):
    """Finding WF-2 (DEC-106 item 2): requests for input, STD-ISA-101."""
    BR = 'feature/dlg'
    MAKER, OTHER = wf.CHECKER, wf.OTHER
    W1, URI = uid(5), 'ubos://acme/Wallet/w-1'
    q = lambda t: '"%s"' % t  # noqa: E731

    def ask(name, form, as_='a', **kw):
        return {'do': 'ask.input', 'args': dict({'name': q(name), 'message': q('Please answer: ' + name), 'form': form},
                                               **kw), 'as': as_}

    WHICH = [{'name': q('account'), 'type': q('text'), 'required': True, 'label': q('Account')},
             {'name': q('amount'), 'type': q('integer'), 'constraints': {'min': 1, 'max': 500}}]
    SURE = [{'name': q('confirmed'), 'type': q('boolean'), 'required': True}]
    GET = {'do': 'read.get', 'args': {'target': 'self_id'}}
    SET = lambda value: {'do': 'commit.update', 'args': {'target': 'self_id', 'set': {'status': value}}}  # noqa: E731
    DLG = asset(81, 'acme.dlg', {
        'choose': fn([GET, ask('which', WHICH), SET('a.account'), {'return': 'a'}]),
        'transfer': fn([GET, ask('which', WHICH), {'if': 'a.amount > 100', 'then': [ask('sure', SURE, 'c')]},
                        SET('a.account'), {'return': 'a.amount'}]),
        'quick': fn([GET, ask('which', WHICH, expires_in=q('PT5M')), {'return': 'a.account'}]),
        'no_form': fn([ask('which', [])]),
        'bad_type': fn([ask('which', [{'name': q('x'), 'type': q('colour')}])]),
        'twice': fn([ask('which', [{'name': q('x'), 'type': q('text')}, {'name': q('x'), 'type': q('text')}])])},
        caps=('commit', 'read', 'ask'))
    MUTE = asset(82, 'acme.mute', {'choose': fn([ask('which', WHICH)])}, caps=('commit', 'read'))
    WALLET = cls('Wallet', [field('name', 'text', True), field('status', 'text')],
                 ports=[port(n, 'acme.dlg#' + n) for n in ('choose', 'transfer', 'quick', 'no_form', 'bad_type', 'twice')] +
                       [port('mute', 'acme.mute#choose')])
    P1 = uid(501)

    def call(port_='choose', pid=1, label=None, error=None, details=False, initiator=MAKER, process=None, **kw):
        inp = {'branch': BR, 'target': URI, 'port': port_, 'params': {},
               'process': dict({'process_id': uid(500 + pid), 'initiator': initiator}, **(process or {})),
               'entropy_seed': '11' * 32}
        inp.update(kw)
        st = op('execute', label, error, **inp)
        if details:
            st['details'] = True
        return st

    def cont(answers, pid=2, port_='choose', **kw):
        return call(port_, pid, dialogue=P1, answers=answers, **kw)

    state = op('dialogue', None, None, dialogue=P1)
    rd = op('read', None, None, branch=BR, object_id=W1)
    info = lambda n: op('process_info', None, None, process_id=uid(500 + n))  # noqa: E731

    def S(desc, steps, clause='STD-ISA-101', also=()):
        g.vector(clause, desc, setup=[wf.now(NOW), {'op': 'load_genesis', 'input': {'classes': [WALLET]}},
                                      {'op': 'create_branch', 'input': {'name': BR, 'from': 'main'}},
                                      wf.commit([DLG, MUTE, create(W1, 'Wallet', 'w-1', {'name': 'W'})], branch=BR)],
                 steps=steps, prototype=False, also=also)

    S('a port that asks for input ends without a commit and answers with the request; the process is aborted',
      [call(), rd, state, info(1), op('commit_info', None, None, branch=BR)])
    S('the continuation with the answers completes the call in one commit',
      [call(), cont({'which': {'account': 'a-9', 'amount': 20}}), rd, state, info(2)])
    S('an answer outside the constraints of its field is refused',
      [call(), cont({'which': {'account': 'a-9', 'amount': 0}}, error='MODEL.CONSTRAINT_VIOLATED', details=True)])
    S('a required field must be answered',
      [call(), cont({'which': {'amount': 5}}, error='MODEL.DECLARATION_INCOMPLETE', details=True)])
    S('an answer names only fields of the form',
      [call(), cont({'which': {'account': 'a-9', 'iban': 'x'}}, error='MODEL.INVALID_VALUE', details=True)])
    S('a continuation that fails leaves the dialogue open',
      [call(), cont({'which': {'amount': 5}}, error='MODEL.DECLARATION_INCOMPLETE'), state,
       cont({'which': {'account': 'a-9'}}, pid=3), rd])
    S('a port asks several requests in turn; the dialogue keeps the answers given so far',
      [call('transfer'), cont({'which': {'account': 'a-9', 'amount': 250}}, port_='transfer'), state, rd,
       cont({'sure': {'confirmed': True}}, pid=3, port_='transfer'), rd, state])
    S('a later request is not asked when the answers before it do not lead to it',
      [call('transfer'), cont({'which': {'account': 'a-9', 'amount': 50}}, port_='transfer'), rd])
    S('a dialogue is continued with the call that opened it',
      [call(), cont({'which': {'account': 'a-9'}}, port_='transfer', error='TXN.IDEMPOTENCY_MISMATCH')])
    S('a dialogue is visible to the principal who opened it',
      [call(), cont({'which': {'account': 'a-9'}}, initiator=OTHER, error='IAM.NOT_FOUND')])
    S('a dialogue expires 30 minutes after its request by default',
      [call(), wf.now('2026-03-15T10:29:59.999999Z'), state, wf.now('2026-03-15T10:30:00.000000Z'),
       cont({'which': {'account': 'a-9'}}, error='FLOW.DIALOGUE_EXPIRED', details=True), state, rd])
    S('a request states its own expiry',
      [call('quick'), wf.now('2026-03-15T10:05:00.000000Z'),
       cont({'which': {'account': 'a-9'}}, port_='quick', error='FLOW.DIALOGUE_EXPIRED')])
    S('a completed dialogue is not continued',
      [call(), cont({'which': {'account': 'a-9'}}), cont({'which': {'account': 'a-7'}}, pid=3,
                                                         error='FLOW.TRANSITION_NOT_ALLOWED'), rd])
    S('a continuation names a known dialogue',
      [call(pid=2, dialogue=uid(777), answers={}, error='IAM.NOT_FOUND')])
    S('answers name their dialogue', [call(answers={'which': {'account': 'a-9'}}, error='MODEL.DECLARATION_INCOMPLETE')])
    S('a process without a caller cannot ask: a job fails with the request unanswered',
      [call(process={'kind': 'job'}, error='LOGIC.NOT_AVAILABLE', details=True)])
    S('a form lists at least one field', [call('no_form', error='MODEL.DECLARATION_INCOMPLETE')])
    S('the fields of a form have distinct names', [call('twice', error='MODEL.DECLARATION_INCOMPLETE')])
    S('the type of a field is a value type', [call('bad_type', error='MODEL.UNKNOWN_TYPE')])
    S('an asset asks only with the capability ask', [call('mute', error='LOGIC.FORBIDDEN_CAPABILITY')])
    S('the replay of a process that ended with a request ends at the same request; the replay of the completed call '
      'serves the answers from the journal',
      [call(), cont({'which': {'account': 'a-9', 'amount': 20}}), op('replay', None, None, process_id=P1),
       op('replay', None, None, process_id=uid(502)), op('journal', None, None, process_id=uid(502))],
      also=('STD-CTX-012',))


def replays(g):
    """Findings RP-1, RP-2 (replayed deliveries, STD-TXN-052) and RP-3 (journal replay, STD-CTX-012), and
    F-2 (compensation keys of a retried process, STD-TXN-051)."""
    from . import integration as it
    CALL, ok, stub, uidp = it.CALL, it.ok, it.stub, lambda n: uid(500 + n)  # noqa: E731
    R11 = asset(83, 'acme.r11', {
        'reserve': fn([dict(CALL('reserve', it.RESERVE), **{'as': 'r'}), {'return': 'r'}]),
        'pay_later': fn([dict(CALL('pay', {'account': '"a-1"', 'amount': '"10.50"'}, 'after_commit'), **{'as': 'e'}),
                         {'return': 'e'}]),
        'mark': fn([{'return': '[ctx.trigger.type, ctx.trigger.ref, ctx.trigger.replay == true]'}]),
        'ref': fn([{'return': 'ctx.trigger.ref'}]),
        'retry': fn([{'do': 'read.get', 'args': {'target': '"ubos://acme/Customer/c-2"'}, 'as': 'c'},
                     CALL('reserve', it.RESERVE),
                     {'if': 'c.fields.name == "Moved"', 'then': [it.FAIL]},
                     {'do': 'commit.update', 'args': {'target': 'c.object_id', 'set': {'name': '"Held"'}}}],
                    retryable=True)},
        caps=('commit', 'read', 'run', 'emit', 'call', 'connector:' + it.BANK_URI))
    REPLAY = {'type': 'event', 'ref': 'evt-1', 'replay': True, 'replay_id': 'replay-7'}

    def ex(function, pid, trigger=None, error=None, **kw):
        process = {'process_id': uidp(pid)}
        if trigger:
            process.update(trigger=trigger, parent_process=uidp(1), kind='handler')
        return it.ex(function, error, a='acme.r11', process=process, **kw)

    first = ex('mark', 1)
    exchanges, outbox = op('exchanges'), op('outbox')

    def S(clause, desc, steps, also=()):
        g.vector(clause, desc, setup=[wf.now(NOW), {'op': 'load_genesis', 'input': {'classes': it.CLASSES}},
                                      {'op': 'create_branch', 'input': {'name': it.BR, 'from': 'main'}},
                                      op('egress_allow', None, None, hosts=[it.HOST]),
                                      it.commit(it.DATA + [R11, it.connector()], label='d')],
                 steps=steps, prototype=False, also=also)

    def R(desc, steps, **kw):
        S('STD-TXN-052', desc, steps, **kw)

    R('logic reads the mark of a replayed delivery in the trigger of its context',
      [first, ex('mark', 2, REPLAY), ex('mark', 3, {'type': 'event', 'ref': 'evt-1'})], also=('STD-CTX-001',))
    R('a replayed delivery makes no exchange for a call before commit; the answer says so and nothing is compensated',
      [first, stub('reserve', ok(reservation='R-1')), ex('reserve', 2, REPLAY), exchanges,
       op('process_info', None, None, process_id=uidp(2))], also=('STD-ISA-090',))
    R('a replayed delivery releases no effect for a call after commit',
      [first, ex('pay_later', 2, REPLAY), outbox], also=('STD-ISA-090',))
    R('a trigger that allows effects makes the calls of a replayed delivery',
      [first, stub('reserve', ok(reservation='R-1')), ex('reserve', 2, dict(REPLAY, allow_effects=True)), exchanges])
    R('the effects a replayed delivery releases are marked as replayed',
      [first, ex('pay_later', 2, dict(REPLAY, allow_effects=True)), outbox, ex('pay_later', 3), outbox])
    R('the journal replay of a replayed delivery restores its trigger and reproduces the suppressed call',
      [first, ex('reserve', 2, REPLAY), op('journal', None, None, process_id=uidp(2)),
       op('replay', None, None, process_id=uidp(2)), exchanges], also=('STD-CTX-012',))
    # RP-3 (DEC-106 item 4)
    S('STD-CTX-012', 'a replay restores the whole trigger of the process: logic that reads it reproduces its outcome',
      [first, ex('ref', 2, {'type': 'event', 'ref': 'evt-9'}), op('replay', None, None, process_id=uidp(2)),
       op('journal', None, None, process_id=uidp(2))], also=('STD-CTX-011',))
    S('STD-CTX-012', 'a replay restores the trigger of a process without a parent',
      [it.ex('ref', a='acme.r11', process={'process_id': uidp(2), 'trigger': {'type': 'external', 'ref': 'wire-3'}}),
       op('replay', None, None, process_id=uidp(2))])
    # F-2
    moved = [{'attempt': 1, 'changes': [{'op': 'update', 'object_id': uid(3), 'base': wf.base('d', uid(3)),
                                         'body': {'name': 'Moved'}}]}]
    S('STD-TXN-051', 'the compensations of a later attempt of a process have keys of their own',
      [stub('reserve', ok(reservation='R-1'), ok(reservation='R-2')), stub('release', ok(), ok()),
       ex('retry', 1, interfere=moved, error='RULE.INVARIANT_VIOLATED'),
       op('process_info', None, None, process_id=uidp(1)), exchanges])
    S('STD-TXN-051', 'the compensation of a later attempt that cannot be made now is queued under its own identifier',
      [stub('reserve', ok(reservation='R-1'), ok(reservation='R-2')), stub('release', ok()),
       ex('retry', 1, interfere=moved, error='RULE.INVARIANT_VIOLATED'), outbox])


def pending(g):
    """Findings F-6 (calls of a deferring process, STD-TXN-051) and AL-8 (the applying process, STD-TXN-060)."""
    from . import integration as it, approvals as ap
    from .sheets import sheet
    CALL, ok, stub = it.CALL, it.ok, it.stub
    MAKER, CHECKER, PC = ap.MAKER, ap.CHECKER, ap.PC
    q = lambda t: '"%s"' % t  # noqa: E731
    GET = {'do': 'read.get', 'args': {'target': 'self_id'}}
    HELD = {'do': 'commit.update', 'args': {'target': 'self_id', 'set': {'name': '"Held"'}}}
    HOLD = asset(84, 'acme.hold', {
        'hold': fn([GET, dict(CALL('reserve', it.RESERVE), **{'as': 'r'}), HELD, {'return': 'r.reservation'}]),
        'hold_ask': fn([GET, CALL('reserve', it.RESERVE),
                        {'do': 'ask.input', 'args': {'name': q('why'), 'message': q('Reason'),
                                                     'form': [{'name': q('reason'), 'type': q('text')}]}, 'as': 'a'},
                        HELD, {'return': 'a.reason'}])},
        caps=('commit', 'read', 'call', 'ask', 'connector:' + it.BANK_URI))
    CUSTOMER = dict(it.CUSTOMER, ports=it.CUSTOMER['ports'] + [port('hold', 'acme.hold#hold'),
                                                              port('hold_ask', 'acme.hold#hold_ask')])
    T = 'ubos://acme/Customer/c-1'

    def call(port_='hold', pid=1, error=None, **kw):
        return op('execute', None, error, branch=it.BR, target=T, port=port_, params={}, entropy_seed='11' * 32,
                  process={'process_id': uid(500 + pid), 'initiator': MAKER}, **kw)

    def S(clause, desc, steps, rule='Customer { approvals: 1; }', also=()):
        g.vector(clause, desc, setup=[wf.now(NOW), {'op': 'load_genesis', 'input': {'classes': [it.PERSON, CUSTOMER]}},
                                      {'op': 'create_branch', 'input': {'name': it.BR, 'from': 'main'}},
                                      op('egress_allow', None, None, hosts=[it.HOST]),
                                      it.commit(it.DATA + [HOLD, it.connector(), sheet(uid(900), 'd', rule)], label='d'),
                                      stub('reserve', ok(reservation='R-1')), stub('release', ok())],
                 steps=steps, prototype=False, also=also)

    view = op('pending_change', 'p', None, pending_change_id=PC)
    exchanges = op('exchanges')
    reject = ap.approve(CHECKER, decision='reject', comment='not now')
    S('STD-TXN-051', 'the calls a deferring process made before its request are compensated when the pending change '
      'is rejected', [call(defer=True), view, reject, view, exchanges,
                      op('process_info', None, None, process_id=PC)], also=('STD-TXN-060',))
    S('STD-TXN-051', 'the calls of a deferring process stay in place when its pending change is applied',
      [call(defer=True), ap.approve(CHECKER), view, exchanges], also=('STD-TXN-060',))
    S('STD-TXN-051', 'the calls of a deferring process are compensated when its pending change expires',
      [call(defer=True), wf.now('2026-03-16T10:00:00.000000Z'), view, exchanges],
      rule='Customer { approvals: {count: 1, expires_in: "P1D"}; }', also=('STD-TXN-060',))
    S('STD-TXN-060', 'the process that applies a pending change has an identifier of its own, which the pending change '
      'keeps', [call(defer=True), view, ap.approve(CHECKER), view,
                op('process_info', None, None, process_id={'$ref': 'p/applying_process'})])
    S('STD-ISA-101', 'a process that ends with a request for input compensates the calls it made before the request',
      [call('hold_ask'), exchanges, op('process_info', None, None, process_id=PC)],
      rule='Person { approvals: 1; }', also=('STD-TXN-051',))
    S('STD-TXN-060', 'a call that was continued with answers is deferred as any call; the applying process serves '
      'the recorded answers',
      [call('hold_ask', defer=True), stub('reserve', ok(reservation='R-2')),
       call('hold_ask', 2, defer=True, dialogue=PC, answers={'why': {'reason': 'audit'}}),
       ap.approve(CHECKER, pc=uid(502)), op('pending_change', None, None, pending_change_id=uid(502)),
       op('read', None, None, branch=it.BR, object_id=it.C1)], also=('STD-ISA-101',))


def sagas(g):
    """Findings SG-1, SG-4, SG-5 and SG-10 of PH-2 step 6 (STD-TXN-080, -081)."""
    from .sheets import sheet
    BR, A1, S1, URI1 = wf.BR, wf.A1, wf.S1, wf.URI1
    V1, URIV = uid(3), 'ubos://acme/Vault/v-1'
    VAULT = cls('Vault', [], parent='Account')
    TRANSFER = cls('Transfer', [field('memo', 'text')], parent='Saga')
    run, rd, now, commit, saga, step = wf.run, wf.rd, wf.now, wf.commit, wf.saga, wf.step
    RESERVE = wf.SAGA_STEPS[0]

    def store(defer=True, **kw):
        st = {'name': 'store', 'process': {'target': URIV, 'port': 'credit', 'params': {'amount': 30}},
              'compensation': {'target': URIV, 'port': 'debit', 'params': {'amount': 30}}}
        if defer is not None:
            st['process']['defer'] = defer
        st.update(kw)
        return st

    def S(clause, desc, sg, steps, also=()):
        g.vector(clause, desc, setup=[now(NOW), {'op': 'load_genesis', 'input': {'classes': wf.WF_CLASSES + [VAULT, TRANSFER]}},
                                      {'op': 'create_branch', 'input': {'name': BR, 'from': 'main'}},
                                      commit([wf.WFA, wf.ACC1, wf.ACC2, sheet(uid(900), 'd', 'Vault { approvals: 1; }'),
                                              create(V1, 'Vault', 'v-1', {'name': 'Vault', 'balance': '0',
                                                                          'status': 'open'})]),
                                      commit(sg if isinstance(sg, list) else [sg], label='s')],
                 steps=steps, prototype=False, also=also)

    PCREF = {'$ref': 'r/waiting/pending_change_id'}
    approve = lambda **kw: op('approve', None, kw.pop('error', None), pending_change_id=PCREF,  # noqa: E731
                              approver=wf.CHECKER, **kw)
    pc = op('pending_change', None, None, pending_change_id=PCREF)
    two = saga([RESERVE, store()])
    # ---- SG-5: deferred step processes ----
    S('STD-TXN-081', 'a deferred step process stores a pending change and records no outcome yet: the saga waits',
      two, [run(label='r'), pc, rd(S1), run()], also=('STD-TXN-080',))
    S('STD-TXN-081', 'the commit that applies the pending change of a step records its outcome; the saga continues',
      two, [run(label='r'), approve(), pc, run(), rd(V1)], also=('STD-TXN-060',))
    S('STD-TXN-081', 'a rejected pending change records its step as failed; the completed steps are compensated',
      two, [run(label='r'), approve(decision='reject', comment='no'), run(), rd(A1), rd(V1)], also=('STD-TXN-060',))
    S('STD-TXN-081', 'the timeout of a deferred step keeps running: once it is recorded the pending change is not applied',
      saga([RESERVE, store(timeout='PT5M')]),
      [run(label='r'), now(T1), run(), approve(), pc, rd(V1), rd(A1)], also=('STD-TXN-060',))
    S('STD-TXN-081', 'without defer a step whose decision requires approvals fails',
      saga([RESERVE, store(defer=None)]), [run(), rd(A1)], also=('STD-TXN-080',))
    # ---- SG-1, SG-10: the key of an outcome and its commit ----
    S('STD-TXN-081', 'the outcomes of a saga are recorded per branch, and an outcome ok names the commit of its process',
      saga(wf.SAGA_STEPS),
      [{'op': 'create_branch', 'input': {'name': 'feature/other', 'from': BR}}, run(),
       op('run_saga', None, None, branch='feature/other', saga=S1), rd(A1),
       op('read', None, None, branch='feature/other', object_id=A1)])
    # ---- SG-4: classes below Saga ----
    S('STD-TXN-080', 'an object of a class below Saga is a saga',
      create(S1, 'Transfer', 'transfer', {'name': 'transfer', 'memo': 'm', 'steps': wf.SAGA_STEPS}), [run(), rd(A1)])
    S('STD-TXN-080', 'the declaration of a saga of a class below Saga is checked',
      [], [commit([create(S1, 'Transfer', 'transfer', {'name': 'transfer', 'steps': [{'name': 'x'}]})],
                  error='MODEL.DECLARATION_INCOMPLETE')])
    S('STD-TXN-080', 'defer in a process spec is a boolean',
      [], [commit([saga([dict(RESERVE, process=dict(RESERVE['process'], defer='yes'))])], error='MODEL.INVALID_VALUE')])


def attachments(g):
    """Finding AL-5 of PH-2 step 6 (STD-LGS-046)."""
    from . import approvals as ap
    from .rules import CLASSES as RULE_CLASSES, BR, FB, SHEET
    from .sheets import sheet
    att = dict(create(uid(50), 'RuleAttachment', 'att-50', {'rule': SHEET}), valid={'from': '2026-03-01', 'to': '2026-03-10'})
    ref = lambda label: wf.base(label, uid(50))  # noqa: E731
    g.vector('STD-LGS-046', 'an end that is written again after it was taken back is released under an identifier '
             'with the commit sequence number; rewriting an attachment that keeps its end releases nothing',
             setup=[{'op': 'set_now', 'input': {'now': NOW}}, {'op': 'load_genesis', 'input': {'classes': RULE_CLASSES}},
                    FB, ap.commit([ap.ACCT, ap.ACC, sheet(SHEET, 'd', 'Account { approvals: 2; }')])],
             steps=[ap.commit([att], label='a'),
                    ap.commit([{'op': 'update', 'object_id': uid(50), 'base': ref('a'), 'body': {'priority': 1},
                                'valid': {'kind': 'set_period', 'from': '2026-03-01', 'to': '2026-03-10'}}], label='b'),
                    op('outbox'),
                    ap.commit([{'op': 'update', 'object_id': uid(50), 'base': ref('b'), 'body': {},
                                'valid': {'kind': 'replace_future', 'from': '2026-03-01'}}], label='c'),
                    ap.commit([{'op': 'end', 'object_id': uid(50), 'base': ref('c'), 'valid': {'from': '2026-03-10'}}]),
                    op('outbox')],
             prototype=False, also=('STD-TXN-050',))


def catalogue(g):
    # VER-CONF-3003 asserts the catalogue of 1.0-rc8…rc10: superseded by 1.0-rc11, which adds ask.input
    g.pure('STD-ISA-001', 'the descriptors of ABI 1.0 are normative (since 1.0-rc11)', 'instructions', {},
           prototype=False)


def cases(g):
    catalogue(g)
    workflows(g)
    dialogues(g)
    replays(g)
    pending(g)
    sagas(g)
    attachments(g)
    packages.cases(g)

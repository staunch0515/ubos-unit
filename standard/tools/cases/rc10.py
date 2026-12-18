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


def cases(g):
    sagas(g)

"""DRAFT — vector cases of the erratum BPA 1.0.1 (PH-4 step 1; DEC-134, DEC-138, DEC-139, DEC-140,
DEC-141, DEC-142). The file is a draft kept outside `standard/`: step 1 copies it to
`standard/tools/cases/errata101.py` and names it last in `AREAS` of `genvectors.py`, so that the
vectors of BPA 1.0 keep their identifiers. Not required of the PH-0 prototype."""
from .common import uid, NOW, create, cls, field
from .common import commit as _commit
from .model import port
from .sheets import op, sheet
from .execution import asset, fn, SEED

BR = 'feature/erratum'
FB = {'op': 'create_branch', 'input': {'name': BR, 'from': 'main'}}
ANA = 'did:ubos:acme:01900000-0000-7000-8000-000000000020'
BEN = 'did:ubos:acme:01900000-0000-7000-8000-000000000021'
CAL = 'did:ubos:acme:01900000-0000-7000-8000-000000000022'


def commit(changes, branch=BR, **kw):
    return _commit(changes, branch=branch, **kw)


def setup(classes):
    return [{'op': 'set_now', 'input': {'now': NOW}}, {'op': 'load_genesis', 'input': {'classes': classes}}, FB]


def ex(target, port_, params=None, pid=1, initiator=ANA, error=None, details=False, label=None, **kw):
    inp = {'branch': BR, 'target': target, 'port': port_, 'params': params or {},
           'process': {'process_id': uid(500 + pid), 'initiator': initiator}, 'entropy_seed': SEED}
    inp.update(kw)
    s = {'op': 'execute', 'input': inp}
    if label:
        s['label'] = label
    if error:
        s['error'] = error
    if details:
        s['details'] = True
    return s


def read(oid):
    return op('read', None, None, branch=BR, object_id=oid)


# ---- finding 1 (DEC-134): one answer for an object that is missing and one that is not visible ----

def invisible(g):
    from . import ubtp as u
    DESK = cls('Desk', [field('name', 'text', True)],
               ports=[port('look', 'acme.desk#look', kind='query', params=[field('at', 'text', True)]),
                      port('trail', 'acme.desk#trail', kind='query', params=[field('at', 'text', True)])])
    NOTE = cls('Note', [field('name', 'text', True)])
    LOGIC = asset(81, 'acme.desk', {
        'look': fn([{'do': 'read.get', 'args': {'target': 'params.at'}, 'as': 'o'}, {'return': 'o.fields.name'}], ['at']),
        'trail': fn([{'do': 'read.history', 'args': {'target': 'params.at'}, 'as': 'h'}, {'return': 'count(h.commits)'}],
                    ['at'])}, caps=('read',))
    D = 'ubos://acme/Desk/d-1'
    THERE, NONE = 'ubos://acme/Note/n-1', 'ubos://acme/Note/none'
    data = [commit([LOGIC, create(uid(1), 'Desk', 'd-1', {'name': 'Desk'}), create(uid(2), 'Note', 'n-1', {'name': 'Kept'})])]
    blind = ('look', 'trail')                   # the ports, and no read of any class

    def S(clause, desc, steps):
        g.vector(clause, desc, setup=setup([DESK, NOTE]), steps=data + steps, prototype=False)

    def look(at, grants=blind, port_='look', **kw):
        return ex(D, port_, {'at': at}, grants=list(grants), **kw)

    def frames(*ats, grants=blind, port_='look'):
        return u.U([u.hs(grants=grants)] + [
            u.mutate(n, port={'target': D, 'name': port_, 'params': {'at': at}}, branch=BR) for n, at in enumerate(ats, 1)])
    NF = 'IAM.NOT_FOUND'
    S('STD-ISA-005', 'an object the principal may not read is answered as one that does not exist: the same code and details',
      [look(THERE, error=NF, details=True), look(NONE, pid=2, error=NF, details=True)])
    S('STD-ISA-005', 'addressed by identifier, an object that is not visible and one that is unknown get the same answer',
      [look(uid(2), error=NF, details=True), look(uid(3), pid=2, error=NF, details=True)])
    S('STD-ISA-005', 'the history of an object that is not visible is answered as that of an object that does not exist',
      [look(THERE, port_='trail', error=NF, details=True), look(NONE, pid=2, port_='trail', error=NF, details=True)])
    S('STD-ISA-005', 'with the read permission the same request reads the object',
      [look(THERE, grants=blind + ('read',)), look(NONE, pid=2, grants=blind + ('read',), error=NF, details=True)])
    S('STD-PROTO-001', 'the error frames for an object that is not visible and for one that does not exist differ only '
      'in the address the request gave', [frames(THERE, NONE)])
    S('STD-PROTO-001', 'addressed by identifier the two error frames have the same body', [frames(uid(2), uid(3))])
    S('STD-PROTO-001', 'the session that may read gets the object and the same frame for the missing one',
      [frames(THERE, NONE, grants=blind + ('read',))])


# ---- finding 2 (FR-FLOW-047; DEC-136 item 1, DEC-138 item 3, DEC-139 item 6): the end of a pending change
# ---- reaches the package ----

def notice(g):
    C = 'STD-TXN-060'
    T, PC = 'ubos://acme/Claim/c-1', uid(501)
    ENDS = {'applied': 'granted', 'rejected': 'refused', 'withdrawn': 'refused', 'expired': 'refused',
            'invalidated': 'refused', 'reassigned': 'passed'}
    NOTICE = [field('notice', 'map', True)]

    def claim(on_end=None, **more):
        pay = dict(port('pay', 'acme.claim#pay'), **({'on_end': on_end} if on_end is not None else {}))
        pay.update(more)
        return cls('Claim', [field('name', 'text', True), field('status', 'text'), field('decided_by', 'text'),
                             field('decided_at', 'instant'), field('outcome', 'text'), field('note', 'text')],
                   ports=[pay, port('granted', 'acme.claim#granted', params=NOTICE),
                          port('refused', 'acme.claim#refused', params=NOTICE),
                          port('passed', 'acme.claim#passed', params=NOTICE),
                          port('peek', 'acme.claim#peek', kind='query')])
    LOG = cls('ClaimLog', [field('name', 'text', True), field('approver', 'text')])
    upd = lambda sets: {'do': 'commit.update', 'args': {'target': 'self_id', 'set': sets}}  # noqa: E731
    LOGIC = asset(82, 'acme.claim', {
        'pay': fn([{'do': 'read.get', 'args': {'target': 'self_id'}}, upd({'status': '"paid"'}), {'return': '"paid"'}]),
        # told of the application: the approver and the time, written with the approved change
        'granted': fn([upd({'decided_by': 'params.notice.by', 'decided_at': 'now()', 'outcome': 'params.notice.end'})],
                      ['notice']),
        # told of an end without application: the claim is closed; a claim marked "stuck" cannot be closed
        'refused': fn([{'do': 'read.get', 'args': {'target': 'self_id'}, 'as': 'o'},
                       {'if': 'o.fields.note == "stuck"', 'then': [{'fail': 'FLOW.GUARD_FAILED'}]},
                       upd({'status': '"closed"', 'outcome': 'params.notice.end',
                            'decided_by': 'params.notice.by'})], ['notice']),
        # told of a reassignment: the new approver is noted on another object
        'passed': fn([{'do': 'read.get', 'args': {'target': '"ubos://acme/ClaimLog/log"'}},
                      {'do': 'commit.update', 'args': {'target': '"ubos://acme/ClaimLog/log"',
                                                        'set': {'approver': 'params.notice.to'}}}], ['notice']),
        'peek': fn([{'do': 'read.get', 'args': {'target': 'self_id'}, 'as': 'o'}, {'return': 'o.fields.status'}])})
    DATA = [create(uid(1), 'Claim', 'c-1', {'name': 'Claim 1', 'status': 'open'}),
            create(uid(2), 'ClaimLog', 'log', {'name': 'log'})]

    def S(desc, steps, decl=None, rule='Claim { approvals: 1; }', data=DATA, also=()):
        g.vector(C, desc, setup=setup([decl or claim(ENDS), LOG]),
                 steps=[commit([LOGIC] + data), commit([sheet(uid(900), 'd', rule)])] + steps, prototype=False, also=also)

    def pay(pid=1, **kw):
        return ex(T, 'pay', pid=pid, defer=True, **kw)

    def approve(approver=BEN, error=None, details=False, pc=PC, **kw):
        s = op('approve', None, error, pending_change_id=pc, approver=approver, **kw)
        if details:
            s['details'] = True
        return s

    def withdraw(error=None, **kw):
        return op('withdraw_pending_change', None, error, pending_change_id=PC, principal=ANA, **kw)

    def now(t):
        return op('set_now', None, None, now=t)
    pend, claim1, log = op('pending_change', None, None, pending_change_id=PC), read(uid(1)), read(uid(2))
    hist = op('history', None, None, branch=BR, object_id=uid(1))
    LATER = '2026-03-15T11:30:00.000000Z'
    two = 'Claim { approvals: {count: 1, principals: ["%s", "%s"]}; }' % (BEN, CAL)
    stuck = [create(uid(1), 'Claim', 'c-1', {'name': 'Claim 1', 'status': 'open', 'note': 'stuck'}), DATA[1]]

    S('the port told of the application runs in the applying commit and learns who decided and when',
      [pay(), now(LATER), approve(), claim1, hist, pend])
    S('a rejection of the pending change is told to the port of the object in the same step: the object shows the outcome',
      [pay(), approve(decision='reject', comment='not covered'), claim1, pend])
    S('a withdrawal by the requester is told likewise', [pay(), withdraw(reason='entered twice'), claim1, pend])
    S('an expiry is told when it is established', needs_expiry(pay, now, pend, claim1),
      rule='Claim { approvals: {count: 1, expires_in: "P1D"}; }')
    S('an invalidation is told with its reason',
      [pay(), op('read', 'r', None, branch=BR, object_id=uid(1)),
       commit([{'op': 'update', 'object_id': uid(1), 'base': {'$ref': 'r/version_hash'}, 'body': {'note': 'edited'}}]),
       pend, claim1])
    S('a reassignment is told with the old and the new approver, and the approver who then decides is named',
      [pay(), op('reassign_pending_change', None, None, pending_change_id=PC, principal=BEN, to=CAL), log,
       approve(CAL), claim1], rule='Claim { approvals: {count: 1, principals: ["%s"]}; }' % BEN, also=('STD-LGS-041',))
    S('a rejection whose port fails is refused with the error of the port: the pending change stays pending and can '
      'still be applied', [pay(), approve(decision='reject', error='FLOW.GUARD_FAILED', details=True), pend,
                           approve(CAL), claim1], rule=two, data=stuck)
    S('a withdrawal whose port fails is refused and nothing is recorded',
      [pay(), withdraw(error='FLOW.GUARD_FAILED'), pend, op('outbox', None, None)], data=stuck)
    S('an expiry whose port fails leaves the pending change pending with end_failed; it takes no decision and is '
      'never applied', [pay(), now('2026-03-16T10:00:00.000000Z'), pend, approve(error='FLOW.GUARD_FAILED', details=True),
                        claim1], rule='Claim { approvals: {count: 1, expires_in: "P1D"}; }', data=stuck)
    S('a port that declares no on_end is told nothing: the behaviour of BPA 1.0',
      [pay(), approve(decision='reject'), claim1, pend], decl=claim())
    S('an end the port does not name is told to nobody',
      [pay(), approve(decision='reject'), claim1, pay(pid=2), approve(pc=uid(502)), claim1],
      decl=claim({'applied': 'granted'}))
    S('the port told is called by the implementation: the decider needs no permission for it, and it asks for no approval',
      [pay(grants=['pay', 'read', 'update']), approve(decision='reject'), claim1])

    def load(desc, error, on_end, **more):
        g.vector('STD-CLS-003', desc, [op('load_genesis', None, error, classes=[claim(on_end, **more)])],
                 setup=[{'op': 'set_now', 'input': {'now': NOW}}], prototype=False)
    load('on_end of a port names known ends only', 'MODEL.INVALID_VALUE', {'cancelled': 'refused'})


def needs_expiry(pay, now, pend, claim1):
    return [pay(), now('2026-03-16T09:59:59.000000Z'), pend, now('2026-03-16T10:00:00.000000Z'), pend, claim1]


# ---- finding 3 (DEC-139 item 1; LV-25, RM-8): the label, the description and the default of a parameter ----

def annotations(g):
    from . import evolution as ev
    STARS = field('stars', 'integer', True)
    WHY = field('why', 'text')
    P1 = port('rate', 'acme.crm#rate', params=[STARS, WHY])

    def with_port(p):
        return dict(ev.CUST, ports=[p])

    def classify(desc, new_port, old_port=P1):
        g.pure('STD-CLS-050', desc, 'classify_change',
               {'from': with_port(old_port), 'to': dict(with_port(new_port), schema_version=2), 'stored': []},
               prototype=False)
    classify('a changed label of a parameter of a port is an annotation',
             dict(P1, params=[dict(STARS, label='Stars (1 to 5)'), WHY]))
    classify('a changed description of a parameter is an annotation',
             dict(P1, params=[STARS, dict(WHY, description='why the customer is rated so')]))
    classify('a default given to a parameter that is not required is an annotation',
             dict(P1, params=[STARS, dict(WHY, default='none')]))
    classify('the default of a required parameter is no annotation: removing it stays breaking',
             dict(P1, params=[STARS, WHY]), dict(P1, params=[dict(STARS, default=3), WHY]))
    classify('a changed type of a parameter stays breaking, whatever its label',
             dict(P1, params=[dict(STARS, type='decimal', label='Stars'), WHY]))
    classify('a changed label of a parameter together with an added optional parameter is additive',
             dict(P1, params=[dict(STARS, label='Stars (1 to 5)'), WHY, field('channel', 'text')]))


# ---- finding 4 (DEC-139 item 4; RM-3, RB-3): the parameters of a port call are checked ----

def parameters(g):
    C = 'STD-ISA-050'
    T = 'ubos://acme/Slot/s-1'
    SLOT = cls('Slot', [field('name', 'text', True), field('start', 'instant'), field('seats', 'integer'),
                        field('price', 'decimal'), field('touched', 'boolean')],
               ports=[port('set', 'acme.slot#set', params=[
                   field('start', 'instant', True), field('seats', 'integer', constraints={'min': 1, 'max': 20}),
                   field('price', 'decimal'), field('day', 'date', True, default='2027-03-03')]),
                   port('wrap', 'acme.slot#wrap', params=[field('start', 'json')])])
    upd = {'do': 'commit.update', 'args': {'target': 'self_id', 'set': {'touched': 'true'}}}
    LOGIC = asset(83, 'acme.slot', {
        # the logic marks the object first: a refused call leaves no mark
        'set': fn([{'do': 'read.get', 'args': {'target': 'self_id'}}, upd,
                   {'do': 'commit.update', 'args': {'target': 'self_id', 'set': {
                       'start': 'params.start', 'seats': 'params.seats'}}},
                   {'return': '[params.day, params.price, params.note]'}], ['start', 'seats', 'price', 'day', 'note']),
        'wrap': fn([{'do': 'run.port', 'args': {'target': 'self_id', 'port': '"set"',
                                               'params': {'start': 'params.start'}}, 'as': 'r'},
                    {'return': 'r'}], ['start'])})
    data = [commit([LOGIC, create(uid(1), 'Slot', 's-1', {'name': 'Slot'})])]
    GOOD = '2027-03-03T10:00:00.000000Z'

    def S(desc, steps, clause=C):
        g.vector(clause, desc, setup=setup([SLOT]), steps=data + steps, prototype=False)

    def bad(desc, params, code, port_='set'):
        S(desc, [ex(T, port_, params, error=code, details=True), read(uid(1))])
    bad('a text that is no instant is refused before the logic runs', {'start': 'tomorrow'}, 'MODEL.INVALID_VALUE')
    bad('a number given for an instant is refused', {'start': 5}, 'MODEL.INVALID_VALUE')
    bad('an instant that is not in its canonical form is refused', {'start': '2027-03-03T10:00:00Z'},
        'MODEL.INVALID_VALUE')
    bad('a required parameter without a default that is left out is refused', {'seats': 4}, 'MODEL.CONSTRAINT_VIOLATED')
    bad('a required parameter given as null is refused', {'start': None}, 'MODEL.CONSTRAINT_VIOLATED')
    bad('a value that violates a constraint of the parameter is refused', {'start': GOOD, 'seats': 0},
        'MODEL.CONSTRAINT_VIOLATED')
    bad('the parameters of a port called from logic are checked likewise', {'start': 'tomorrow'},
        'MODEL.INVALID_VALUE', port_='wrap')
    S('parameters of the declared types reach the logic; an optional one may be left out, a required one with a '
      'default too', [ex(T, 'set', {'start': GOOD, 'seats': 4}), read(uid(1))])
    S('a JSON integer is taken for a decimal parameter, and an argument the port does not declare is passed on',
      [ex(T, 'set', {'start': GOOD, 'price': 30, 'note': 'kept'}), read(uid(1))])
    # the vector that replaces VER-CONF-5460 (superseded: its call left out a required parameter)
    from . import ubtp as u
    FAIL = cls('Till', [field('name', 'text', True)], ports=[port('shut', 'acme.till#shut')])
    TILL = asset(84, 'acme.till', {'shut': fn([{'do': 'read.get', 'args': {'target': 'self_id'}},
                                              {'fail': 'FLOW.GUARD_FAILED'}])})
    g.vector('STD-PROTO-010', 'the error of a port call that fails in its logic names its process, with its metering',
             setup=setup([FAIL]),
             steps=[commit([TILL, create(uid(1), 'Till', 't-1', {'name': 'Till'})]),
                    u.U([u.hs(), u.mutate(1, port={'target': 'ubos://acme/Till/t-1', 'name': 'shut', 'params': {}},
                                          branch=BR)], label='u'),
                    u.U([u.query(2, branch=BR, process={'process_id': {'$ref': 'u/responses/1/body/process_id'},
                                                        'metering': True})])], prototype=False)


# ---- finding 5 (DEC-139 item 5; RM-4): a port called on an object the process has already written ----

def same_process(g):
    C = 'STD-LGS-031'
    DESK = 'ubos://acme/Counter/c-1'
    TICKET = cls('Ticket', [field('name', 'text', True), field('status', 'text')],
                 ports=[port('settle', 'acme.counter#settle')])
    COUNTER = cls('Counter', [field('name', 'text', True)],
                  ports=[port('issue', 'acme.counter#issue', params=[field('slug', 'text', True)]),
                         port('settle_one', 'acme.counter#settle_one', params=[field('at', 'text', True)]),
                         port('touch_then_settle', 'acme.counter#touch_then_settle', params=[field('at', 'text', True)])])
    settle = lambda at: {'do': 'run.port', 'args': {'target': at, 'port': '"settle"', 'params': {}}, 'as': 'r'}  # noqa: E731
    LOGIC = asset(85, 'acme.counter', {
        'settle': fn([{'do': 'read.get', 'args': {'target': 'self_id'}},
                      {'do': 'commit.update', 'args': {'target': 'self_id', 'set': {'status': '"settled"'}}},
                      {'return': '"settled"'}]),
        # creates a ticket and calls its governed port in the same process
        'issue': fn([{'do': 'commit.create', 'args': {'class': '"Ticket"', 'slug': 'params.slug',
                                                      'fields': {'name': 'params.slug', 'status': '"new"'}}, 'as': 't'},
                     settle('t.object_id'), {'return': 'r'}], ['slug']),
        # calls the governed port of a ticket the process has not written
        'settle_one': fn([settle('params.at'), {'return': 'r'}], ['at']),
        # changes a stored ticket first and then calls its governed port
        'touch_then_settle': fn([{'do': 'read.get', 'args': {'target': 'params.at'}},
                                 {'do': 'commit.update', 'args': {'target': 'params.at', 'set': {'name': '"touched"'}}},
                                 settle('params.at'), {'return': 'r'}], ['at'])})
    data = [commit([LOGIC, create(uid(1), 'Counter', 'c-1', {'name': 'Counter'}),
                    create(uid(2), 'Ticket', 't-1', {'name': 'T1', 'status': 'new'})]),
            commit([sheet(uid(900), 'd', 'Ticket { approvals: 1; }')])]
    T1 = 'ubos://acme/Ticket/t-1'

    def S(desc, steps):
        g.vector(C, desc, setup=setup([TICKET, COUNTER]), steps=data + steps, prototype=False, also=('STD-ISA-050',))
    S('the decisions of a port called on an object the process created are not evaluated: no approval is asked',
      [ex(DESK, 'issue', {'slug': 't-2'}), op('query', None, None, branch=BR, **{'from': 'Ticket'})])
    S('the decisions of a port called on a stored object the process has not written are evaluated',
      [ex(DESK, 'settle_one', {'at': T1}, error='RULE.DECISION_REQUIRES'), read(uid(2))])
    S('the decisions of a port called on a stored object after the process changed it are not evaluated',
      [ex(DESK, 'touch_then_settle', {'at': T1}), read(uid(2))])


# ---- finding 6 (DEC-140 item 3; RB-9): the directory holds every role of a principal ----

def roles(g):
    from . import approvals as ap
    C = 'STD-LGS-041'
    rule = 'Account { approvals: {count: 1, roles: ["controller"]}; }'

    def S(desc, steps):
        g.vector(C, desc, setup=[{'op': 'set_now', 'input': {'now': NOW}},
                                 {'op': 'load_genesis', 'input': {'classes': ap.RULE_CLASSES}}, ap.FB],
                 steps=[ap.commit([ap.ACCT, ap.ACC]), ap.commit([sheet(ap.SHEET, 'd', rule)])] + steps, prototype=False)

    def who(roles_):
        return op('principal', None, None, did=ap.CHECKER, roles=roles_)
    given = op('delegation', None, None, delegator=ap.CHECKER, delegate=ap.CHECKER2)
    S('a principal acted for who holds several roles in the directory is eligible by any of them',
      [who(['clerk', 'controller']), given, ap.ex(), ap.approve(ap.CHECKER2, on_behalf_of=ap.CHECKER), ap.read()])
    S('a principal acted for none of whose roles is eligible is denied',
      [who(['clerk', 'auditor']), given, ap.ex(),
       ap.approve(ap.CHECKER2, on_behalf_of=ap.CHECKER, error='IAM.DENIED', details=True)])
    S('an approver who states several roles is eligible by any of them',
      [ap.ex(), ap.approve(ap.CHECKER, roles=['clerk', 'controller']), ap.read()])


# ---- finding 7 (DEC-141 item 1, DEC-142; X-1): the start of a workflow is decided for the workflow ----

def workflow_start(g):
    from . import ubtp as u
    from . import workflows as wf
    C = 'STD-PROTO-014'

    def start(n, definition, instance):
        return u.vmut(n, 'start_workflow', {'definition': definition, 'instance_id': instance,
                                           'variables': {'amount': 40, 'ref': 'p-1'}}, branch=wf.BR)

    def S(desc, grants, *starts):
        g.vector(C, desc, setup=[{'op': 'set_now', 'input': {'now': NOW}},
                                 {'op': 'load_genesis', 'input': {'classes': wf.WF_CLASSES}},
                                 {'op': 'create_branch', 'input': {'name': wf.BR, 'from': 'main'}}],
                 steps=[wf.commit([wf.WFA, wf.ACC1, wf.ACC2] + wf.DEFS),
                        u.U([u.hs(principal=ap_maker(), grants=grants)] + list(starts), session='maker')],
                 prototype=False, also=('STD-ISA-005',))
    S('a grant of workflow.start for one definition starts that definition and no other',
      ('workflow.start:payment',), start(1, uid(60), wf.I1), start(2, uid(61), uid(71)))
    S('with a grant for one definition an unknown definition is not found and another one is denied',
      ('workflow.start:payment',), start(1, uid(99), wf.I1), start(2, uid(61), uid(71)))
    S('the grant workflow.start without a definition starts every definition, as before',
      ('workflow.start',), start(1, uid(60), wf.I1), start(2, uid(61), uid(71)))


def ap_maker():
    from . import approvals as ap
    return ap.MAKER


# VER-CONF-5460 of BPA 1.0 is superseded by BPA 1.0.1 (STD-CONF-030; finding 4): step 1 adds this entry to
# SUPERSEDED of genvectors.py. `tools.patch` carries it; it is repeated here for the reader.
SUPERSEDED_BY_1_0_1 = {
    ('STD-PROTO-010', 'the error of a failed port call names its process, with its metering'):
        'superseded in BPA 1.0.1 (DEC-139 item 4, finding RM-3): the call leaves out a required parameter and is '
        'refused before its logic runs (STD-ISA-050); the vector expected the error and the metering of the logic',
}


def cases(g):
    import os
    parts = os.environ.get('BPA_ERRATUM_PARTS', 'AB')
    invisible(g)
    if 'B' in parts:
        notice(g)
    annotations(g)
    parameters(g)
    same_process(g)
    roles(g)
    workflow_start(g)

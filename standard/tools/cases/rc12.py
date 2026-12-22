"""Vector cases of BPA 1.0-rc12 (PH-3 step 1, DEC-117): the findings of PH-2 steps 7 and 22
that DEC-109 and DEC-112 target to this release candidate (`verify/reports/ph2-7/` §3,
`verify/reports/ph2-22/` §3), DM-1 and CL-1 (`verify/reports/ph2-23/23d-closing.md`).
The module is generated last, so the vectors of the earlier releases keep their identifiers.
Not required of the PH-0 prototype."""
import copy

from .common import uid, NOW, create, cls, field, commit
from .model import port
from .sheets import op
from . import evolution as ev


def lenses(g):
    """Findings LN-1, LN-2, LN-3 with DM-5, LN-4, LN-5, LN-6, LN-7, LN-9, LN-10, LV-9."""
    FB, C1, C2, L1 = ev.FB, ev.C1, ev.C2, ev.L1
    VIP = cls('VipCustomer', [field('manager', 'text')], parent='Customer')
    V1 = uid(3)
    VIP1 = create(V1, 'VipCustomer', 'vip-1', {'name': 'Globex', 'email': 'vip@globex.example', 'tier': 'silver',
                                               'manager': 'kim'})
    SILVER = create(C2, 'Customer', 'initech', {'name': 'Initech', 'email': 'ap@initech.example', 'tier': 'silver'})
    NARROW = ev.v(2, [ev.F_NAME, ev.F_EMAIL, field('tier', 'enum', constraints={'allowed_values': ['gold', 'bronze']}),
                      ev.F_LIMIT, ev.F_CREDIT])
    LENS = commit(branch=FB, changes=[ev.lens_obj(L1, ev.RENAME)])
    RENAMED = [LENS, ev.change(ev.V2_RENAME, L1)]

    def S(clause, desc, steps, extra=(), classes=None, also=()):
        g.vector(clause, desc, setup=[{'op': 'set_now', 'input': {'now': NOW}},
                                      {'op': 'load_genesis', 'input': {'classes': classes or [ev.CUST]}},
                                      commit([ev.ACME], label='c'),
                                      op('create_branch', None, None, name=FB, **{'from': 'main'})] + list(extra),
                 steps=steps, prototype=False, also=also)

    # ---- LN-1: declarations are those of the VAE ----
    S('STD-CLS-050', 'a class change named on a working branch is classified on the data of the protected lines too',
      [commit([SILVER]), ev.change(NARROW, error='MODEL.MIGRATION_REQUIRED', details=True)])
    S('STD-CLS-050', 'a class change is in force on every branch, whatever branch it names',
      RENAMED + [ev.rd(branch='main'), ev.rd(branch=FB)])
    # ---- LN-2: subclasses take the step ----
    S('STD-CLS-050', 'a subclass that inherits a changed field takes the schema step of the change',
      [commit([VIP1])] + RENAMED + [ev.rd(V1), ev.rd(V1, schema_version=1),
                                    op('class_at', None, None, branch='main', **{'class': 'VipCustomer'})],
      classes=[ev.CUST, VIP])
    S('STD-CLS-050', 'the stored versions of a subclass take part in the classification of a change of its parent',
      [commit([VIP1]), ev.change(NARROW, error='MODEL.MIGRATION_REQUIRED', details=True)], classes=[ev.CUST, VIP])
    S('STD-CLS-050', 'a subclass written in its earlier schema version after the step of its parent is lensed forward',
      [commit([VIP1])] + RENAMED +
      [commit([dict(create(uid(4), 'VipCustomer', 'vip-2', {'name': 'Hooli', 'email': 'vip@hooli.example'}),
                    schema_version=1)]), ev.rd(uid(4))], classes=[ev.CUST, VIP])
    # ---- LN-9: loading declarations ----
    S('STD-CLS-050', 'loading a declaration with a higher schema version is not a class change and leaves no step',
      [op('load_genesis', None, None, classes=[ev.V2_RENAME]), ev.rd()])
    S('STD-CLS-050', 'loading a declaration never lowers the schema version of a class',
      RENAMED + [op('load_genesis', None, 'MODEL.INVALID_VALUE', classes=[ev.CUST])])
    # ---- LV-9: parameters added to a port ----
    P1 = port('rate', 'acme.crm#rate', params=[field('stars', 'integer', True)])
    with_ports = lambda *ports: dict(ev.CUST, ports=list(ports))  # noqa: E731

    def classify(desc, new_port):
        g.pure('STD-CLS-050', desc, 'classify_change',
               {'from': with_ports(P1), 'to': dict(with_ports(new_port), schema_version=2)}, prototype=False)

    classify('an optional parameter added to a port is an additive change',
             dict(P1, params=P1['params'] + [field('comment', 'text')]))
    classify('a required parameter with a default added to a port is an additive change',
             dict(P1, params=P1['params'] + [field('weight', 'integer', True, default=1)]))
    classify('a required parameter without a default added to a port is a breaking change',
             dict(P1, params=P1['params'] + [field('reviewer', 'text', True)]))
    classify('a removed parameter of a port is a breaking change', dict(P1, params=[]))
    # ---- LN-3, DM-5: every read is lensed ----
    Q = {'branch': 'main', 'from': 'Customer'}
    S('STD-CLS-061', 'a query filters and returns the bodies in the current schema version',
      [commit([SILVER])] + RENAMED +
      [commit([create(uid(5), 'Customer', 'umbrella', {'name': 'Umbrella', 'email_address': 'ap@umbrella.example'})]),
       op('query', None, None, where='this.email_address is not null', order_by=[{'path': 'this.email_address'}], **Q)])
    S('STD-CLS-061', 'a range read and the resolution of a URI give the body in the current schema version',
      RENAMED + [op('read_range', None, None, branch='main', object_id=C1, **{'from': '2026-01-01'}),
                 op('resolve', None, None, uri='ubos://acme/Customer/acme')])
    S('STD-CLS-061', 'a read that names the stored schema version gives the stored body',
      RENAMED + [ev.rd(schema_version=1), ev.rd(schema_version=2)])
    # ---- LN-5: schema versions a change may name ----
    S('STD-CLS-061', 'a create that names a schema version above the current one is refused',
      RENAMED + [commit([dict(create(uid(5), 'Customer', 'umbrella', {'name': 'Umbrella'}), schema_version=3)],
                        error='MODEL.INVALID_VALUE', details=True)])
    S('STD-CLS-061', 'an update that names a schema version the class never had is refused',
      [ev.rd(label='r'), ev.upd({'name': 'Acme Ltd'}, 'r', schema_version=2, error='MODEL.INVALID_VALUE')])
    # ---- LN-4: the end of a version stored in an earlier schema version ----
    S('STD-CLS-061', 'an object stored in an earlier schema version is ended; its earlier time is read through the lens',
      RENAMED + [ev.rd(label='r'),
                 commit([{'op': 'end', 'object_id': C1, 'base': {'$ref': 'r/version_hash'},
                          'valid': {'from': '2026-03-20'}}]),
                 ev.rd(asof='2026-03-19'), op('read', None, 'QRY.NOT_FOUND_AT_TIME', branch='main', object_id=C1,
                                              asof='2026-03-20')])
    # ---- LN-6: archives carry the schema steps ----
    S('STD-CLS-061', 'an imported archive reads a version stored in an earlier schema version through the exported steps',
      RENAMED + [op('export_archive', 'a'), op('reset'), op('set_now', now=NOW),
                 op('import_archive', archive={'$ref': 'a/archive'}), ev.rd(), ev.rd(schema_version=1)],
      also=['STD-PROOF-070'])
    # ---- LN-10: a check that checked nothing ----
    ADDR = field('address', 'composite', True, constraints={'members': {'city': {'type': 'text'}}})
    PLACE = cls('Place', [ADDR, field('note', 'text')])
    PLACE2 = dict(cls('Place', [ADDR, field('remark', 'text')]), schema_version=2)
    NOTE = {'class': 'Place', 'from': 1, 'to': 2, 'ops': [{'op': 'rename', 'from': 'note', 'to': 'remark'}]}
    g.pure('STD-CLS-062', 'a lens that could be checked on no value is not total',
           'check_lens', {'lens': NOTE, 'from': PLACE, 'to': PLACE2}, prototype=False)
    g.pure('STD-CLS-062', 'stored versions make the check where no value can be generated',
           'check_lens', {'lens': NOTE, 'from': PLACE, 'to': PLACE2,
                          'stored': [{'address': {'city': 'Bern'}, 'note': 'x'}]}, prototype=False)
    OWNED = cls('Asset', [field('owner', 'reference', True, constraints={'target_class': 'Customer'}),
                          field('note', 'text')])
    g.pure('STD-CLS-062', 'values are generated for a required reference field',
           'check_lens', {'lens': dict(NOTE, **{'class': 'Asset'}), 'from': OWNED,
                          'to': dict(cls('Asset', [OWNED['fields'][0], field('remark', 'text')]), schema_version=2)},
           prototype=False)


def rules(g):
    """Finding LN-7 (F-9 of PH-2 step 6): a validation or invariant whose result is null."""
    from . import rules as r
    from .sheets import sheet

    def S(desc, steps):
        g.vector('STD-LGS-030', desc, setup=[{'op': 'set_now', 'input': {'now': NOW}},
                                             {'op': 'load_genesis', 'input': {'classes': r.CLASSES}}, r.FB],
                 steps=steps, prototype=False, also=['STD-EXPR-003'])
    LIMIT = sheet(uid(905), 'cap', 'Customer { validations: [{name: "cap", rule: "this.credit_limit <= 1000USD", '
                                   'severity: "error", message: "limit above 1000"}]; }')
    INV = sheet(uid(906), 'inv', 'Party { invariants: [{name: "cap", scope: ["Customer"], '
                                 'rule: "this.credit_limit <= 1000USD", severity: "error", message: "limit above 1000"}]; }')
    OVER = r.c(2, 'big', {'credit_limit': {'amount': '5000.00', 'currency': 'USD'}})
    S('a validation whose result is null is not violated',
      [r.commit([LIMIT]), r.commit([r.c(1, 'acme')]), r.commit([OVER], error='RULE.VALIDATION_FAILED', details=True)])
    S('an invariant whose result is null is not violated',
      [r.commit([INV]), r.commit([r.c(1, 'acme')]), r.commit([OVER], error='RULE.VALIDATION_FAILED', details=True)])


def recreate(g):
    """Finding CL-1 (DEC-117 item 3): an object whose timeline a revert emptied is created again."""
    C1 = ev.C1
    MAIN = dict(branch='main')
    ACME = commit([ev.ACME], **MAIN)
    AGAIN = create(C1, 'Customer', 'acme-again', {'name': 'Acme Again'})
    rd = lambda **kw: ev.rd(branch='main', **kw)  # noqa: E731

    def S(desc, steps, also=()):
        g.vector('STD-OBJ-013', desc, setup=[{'op': 'set_now', 'input': {'now': NOW}},
                                             {'op': 'load_genesis', 'input': {'classes': [ev.CUST, PLACE]}}],
                 steps=steps, prototype=False, also=['STD-VER-070'] + list(also))
    PLACE = cls('Place', [field('name', 'text')])
    REV = [ACME, op('revert', None, None, branch='main', time=1)]
    S('an object whose creation was reverted is created again under the same identifier',
      REV + [commit([AGAIN], **MAIN), rd()])
    S('the earlier history of an object created again stays readable',
      REV + [commit([AGAIN], **MAIN), rd(time=1), op('read', None, 'QRY.NOT_FOUND_AT_TIME', branch='main',
                                                     object_id=C1, time=2), rd(time=3)])
    S('the new timeline starts at the creation and holds nothing of the earlier one',
      REV + [commit([dict(AGAIN, valid={'from': '2026-04-01'})], **MAIN),
             op('read', None, 'QRY.NOT_FOUND_AT_TIME', branch='main', object_id=C1, asof='2026-03-20'),
             rd(asof='2026-04-01'), op('history', None, None, branch='main', object_id=C1)])
    S('an object is created again with the slug, body and valid time of the reverted version',
      [dict(ACME, label='a')] + REV[1:] + [commit([ev.ACME], label='b', **MAIN), rd()])
    S('an object created again is updated and ended like any object',
      REV + [commit([AGAIN], label='c', **MAIN),
             commit([{'op': 'update', 'object_id': C1, 'base': {'$ref': 'c/versions/' + C1},
                      'body': {'tier': 'gold'}}], label='u', **MAIN),
             commit([{'op': 'end', 'object_id': C1, 'base': {'$ref': 'u/versions/' + C1},
                      'valid': {'from': '2026-05-01'}}], **MAIN), rd(asof='2026-04-30')])
    S('a create under another class is refused',
      REV + [commit([create(C1, 'Place', 'acme', {'name': 'Acme'})], error='TXN.ALREADY_EXISTS', **MAIN)])
    S('a create over an object that has a timeline is refused',
      [ACME, commit([AGAIN], error='TXN.ALREADY_EXISTS', **MAIN)])
    S('a create over an ended object is refused',
      [dict(ACME, label='a'),
       commit([{'op': 'end', 'object_id': C1, 'base': {'$ref': 'a/versions/' + C1},
                'valid': {'from': '2026-04-01'}}], label='e', **MAIN),
       commit([AGAIN], error='TXN.ALREADY_EXISTS', **MAIN)])
    S('the revert of the second creation empties the timeline again and the object is created a third time',
      REV + [commit([AGAIN], **MAIN), op('revert', None, None, branch='main', time=3),
             op('read', None, 'QRY.NOT_FOUND_AT_TIME', branch='main', object_id=C1),
             commit([ev.ACME], **MAIN), rd()])


def buks(g):
    """Packages: findings LV-1, DM-1, PK-2, PK-9, FG-4, the opening entries (open point of PH-2 step 7a)
    and CL-1 for a Buk."""
    from . import packages as pk
    u, FB, NS = pk.u, pk.FB, pk.NS
    SETUP, FEATURE = pk.SETUP, pk.FEATURE

    def V(clause, desc, steps, setup=None, also=()):
        g.vector(clause, desc, steps, setup=list(SETUP + FEATURE if setup is None else setup), prototype=False,
                 also=also)

    def scen(steps, name='flow', **kw):
        return pk.it('scenarios/' + name, 'scenario', dict({'name': name, 'steps': steps}, **kw))

    def with_scen(*scens, cls_=pk.G1):
        return pk.arch(its=[pk.it('classes/gadget', 'class', cls_), pk.view()] + list(scens))
    T1, T2 = u(0x950), u(0x951)
    CLOCK = '2027-01-04T09:00:00.000000Z'
    mk = lambda oid=T1, slug='g-test', **b: pk.create_gadget(oid, slug, **(b or {'name': 'T'}))  # noqa: E731
    # ---- LV-1: scenarios with a clock, labels and a principal per step (STD-PKG-003) ----
    flow = scen([{'do': 'commit', 'label': 'made', 'changes': [mk()]},
                 {'do': 'commit', 'changes': [{'op': 'update', 'object_id': T1,
                                               'base': {'$step': 'made/versions/' + T1}, 'body': {'name': 'U'}}]},
                 {'do': 'read', 'object': T1, 'expect': {'name': 'U'}}], clock=CLOCK)
    V('STD-PKG-003', 'a scenario with a clock runs in an isolated sandbox: a step refers to the result of a labelled step',
      [pk.stage(with_scen(flow), 1, FB, check=True, strip=('lock', 'categories'))])
    dated = scen([{'do': 'commit', 'changes': [mk()]}, {'do': 'read', 'object': T1, 'expect': {'name': 'T'}},
                  {'do': 'read', 'object': T1, 'asof': '2027-01-03', 'error': 'QRY.NOT_FOUND_AT_TIME'},
                  {'do': 'advance', 'to': '2027-02-01T09:00:00.000000Z'},
                  {'do': 'commit', 'changes': [mk(T2, 'g-later', name='L')]},
                  {'do': 'read', 'object': T2, 'asof': '2027-01-31', 'error': 'QRY.NOT_FOUND_AT_TIME'},
                  {'do': 'read', 'object': T2, 'expect': {'name': 'L'}}], clock=CLOCK)
    V('STD-PKG-003', 'the clock of a scenario dates its writes and an advance step moves it',
      [pk.stage(with_scen(dated), 1, FB, check=True, strip=('lock', 'categories'))])
    # the data of the target is not seen by an isolated scenario, and is seen by a scenario without a clock
    absent = [{'do': 'read', 'object': pk.X1, 'error': 'IAM.NOT_FOUND'}]
    V('STD-PKG-003', 'an isolated scenario does not see the data of the target',
      pk.install(pk.A1, 1, FB) + [dict(pk.commit([pk.create_gadget()], FB), check=False),
                                  pk.stage(pk.arch(pk.man('1.0.1'), pk.items(pk.G1, scen(absent, clock=CLOCK))), 2, FB,
                                           check=True, strip=('lock', 'categories'))])
    V('STD-PKG-003', 'a scenario without a clock runs on a sandbox of the target and sees its data',
      pk.install(pk.A1, 1, FB) + [dict(pk.commit([pk.create_gadget()], FB), check=False),
                                  dict(pk.stage(pk.arch(pk.man('1.0.1'), pk.items(pk.G1, scen(absent))), 2, FB,
                                                error='PKG.VALIDATION_FAILED'), details=True)])
    V('STD-PKG-003', 'the seeds of the Buk are in the isolated sandbox',
      [pk.stage(pk.arch(its=pk.items(pk.G1, scen([{'do': 'read', 'object': pk.SEED1, 'expect': {'name': 'One'}}],
                                                 clock=CLOCK))), 1, FB, check=True, strip=('lock', 'categories'))])
    who = scen([{'do': 'commit', 'as': pk.MAKER, 'changes': [mk()]},
                {'do': 'commit', 'as': pk.CHECKER, 'changes': [mk(T2, 'g-two')]}], clock=CLOCK)
    V('STD-PKG-003', 'the steps of a scenario run as the principals they name',
      [pk.stage(with_scen(who), 1, FB, check=True, strip=('lock', 'categories'))])
    failing = scen([{'do': 'commit', 'changes': [mk()]}, {'do': 'read', 'object': T1, 'expect': {'name': 'other'}}],
                   clock=CLOCK)
    V('STD-PKG-003', 'a failing step of an isolated scenario refuses the installation',
      [dict(pk.stage(with_scen(failing), 1, FB, error='PKG.VALIDATION_FAILED'), details=True)])
    V('STD-PKG-003', 'a reference to a step that has no label fails the scenario',
      [dict(pk.stage(with_scen(scen([{'do': 'commit', 'changes': [mk()]},
                                     {'do': 'read', 'object': {'$step': 'made/versions'}}], clock=CLOCK)), 1, FB,
                     error='PKG.VALIDATION_FAILED'), details=True)])

    def bad(desc, content):
        g.pure('STD-PKG-003', desc, 'buk_pack',
               {'manifest': pk.man(), 'items': [pk.it('scenarios/s', 'scenario', content)]},
               'PKG.ARCHIVE_INVALID', prototype=False)
    bad('an advance step needs the clock of the scenario',
        {'name': 's', 'steps': [{'do': 'advance', 'to': CLOCK}]})
    bad('an advance step names a later instant',
        {'name': 's', 'clock': CLOCK, 'steps': [{'do': 'advance', 'to': CLOCK}]})
    bad('the label of a step is used once',
        {'name': 's', 'clock': CLOCK, 'steps': [{'do': 'commit', 'label': 'a', 'changes': []},
                                                {'do': 'commit', 'label': 'a', 'changes': []}]})
    bad('the clock of a scenario is an instant', {'name': 's', 'clock': '2027-01-04', 'steps': [{'do': 'commit'}]})
    V('STD-PKG-050', 'the verification runs an isolated scenario at its clock, whatever the date of the verifying VAE',
      [pk.verify(with_scen(dated)), pk.DAY3, pk.verify(with_scen(dated), 'w')], setup=SETUP)
    # ---- PK-2: a refused staging leaves nothing (STD-PKG-020) ----
    V('STD-PKG-020', 'a refused staging leaves no branch, no change set and no installation',
      [dict(pk.stage(with_scen(failing), 1, FB, error='PKG.VALIDATION_FAILED'), check=False),
       op('branch_info', None, 'IAM.NOT_FOUND', branch='loader/gadgets-1-0-0'),
       op('change_set', None, 'IAM.NOT_FOUND', action='get', id=u(1)), pk.buks(FB),
       pk.commit([pk.create_gadget()], FB, error='MODEL.REFERENCE_INVALID'),
       pk.stage(pk.A1, 1, FB, check=True, strip=('lock', 'categories'))])
    # ---- PK-9: the superseded vector of STD-PKG-011 without the text of the error ----
    g.pure('STD-PKG-011', 'a resolution names its requirements (the code of the error)', 'buk_resolve',
           {'requirements': [], 'available': []}, 'MODEL.DECLARATION_INCOMPLETE', prototype=False)
    # ---- FG-4: value types (STD-PKG-003) ----
    SKU = {'name': 'Sku', 'base': 'text', 'description': 'A stock-keeping unit', 'normalize': 'upper(trim(value))',
           'validate': 'len(value) >= 3'}
    GV = pk.gcls(fields=[field('name', 'text', True), field('sku', 'Sku')])
    vt = lambda d=SKU: pk.it('types/sku', 'value_type', d)  # noqa: E731
    TYPED = pk.arch(its=[pk.it('classes/gadget', 'class', GV), vt()])
    V('STD-PKG-003', 'a Buk ships a value type; a field of its class is normalised and validated by it',
      pk.install(TYPED, 1, FB) + [pk.commit([pk.create_gadget(name='x', sku=' ab-1 ')], FB), pk.read(pk.X1, FB),
                                  pk.commit([pk.create_gadget(pk.X2, 'y', name='y', sku='a')], FB,
                                            error='MODEL.CONSTRAINT_VIOLATED')])
    V('STD-PKG-003', 'the plan and the installation record list the value type',
      [pk.stage(TYPED, 1, FB, check=True, strip=('lock',))] + pk.approve(1) + [pk.info(FB)])
    V('STD-PKG-003', 'a later version does not change the declaration of a value type',
      pk.install(TYPED, 1, FB) +
      [dict(pk.stage(pk.arch(pk.man('1.1.0'), [pk.it('classes/gadget', 'class', GV),
                                              vt(dict(SKU, validate='len(value) >= 5'))]), 2, FB,
                     error='PKG.VALIDATION_FAILED'), details=True)])
    other = pk.arch(pk.man(name='acme.widgets', namespaces=['acme.widgets'], description='Widgets'),
                    [pk.it('classes/widget', 'class', pk.WIDGET), vt()])
    V('STD-PKG-003', 'a value type is declared by one Buk',
      pk.install(TYPED, 1, FB) + [dict(pk.stage(other, 2, FB, error='PKG.NAMESPACE_VIOLATION'), details=True)],
      also=('STD-PKG-023',))
    g.pure('STD-PKG-003', 'the declaration of a value type is checked when the archive is packed', 'buk_pack',
           {'manifest': pk.man(), 'items': [vt(dict(SKU, base='composite'))]}, 'PKG.ARCHIVE_INVALID', prototype=False)
    g.pure('STD-PKG-003', 'a class of an archive names a type the archive ships', 'buk_pack',
           {'manifest': pk.man(), 'items': [pk.it('classes/gadget', 'class', GV)]}, 'PKG.ARCHIVE_INVALID',
           prototype=False)
    V('STD-PKG-020', 'a refused staging leaves no value type',
      [dict(pk.stage(pk.arch(its=[pk.it('classes/gadget', 'class', GV), vt(), failing]), 1, FB,
                     error='PKG.VALIDATION_FAILED'), check=False),
       op('validate_value', None, 'MODEL.UNKNOWN_TYPE', type='Sku', value='abc')])
    # ---- opening entries (STD-PKG-003) ----
    MOVE = dict(cls('StockMove', [field('item', 'text', True), field('qty', 'decimal', True)], kind='ledger',
                    ledger={'key': ['item'], 'amounts': ['qty'], 'double_entry': False}), namespace=NS)
    E1, E2 = u(0x960), u(0x961)

    def opening(eid=E1, qty='10', kinds=('main', 'feature'), path='opening/bolts'):
        return pk.it(path, 'opening_entry', {'entry_id': eid, 'class': 'StockMove', 'ledger_key': {'item': 'bolt'},
                                             'body': {'item': 'bolt', 'qty': qty}, 'valid_at': '2026-01-01',
                                             'branch_kinds': list(kinds)})
    stock = lambda v='1.0.0', *its: pk.arch(pk.man(v), [pk.it('classes/move', 'class', MOVE)] + list(its))  # noqa: E731
    led = op('read_ledger', None, None, branch=FB, ledger_key={'item': 'bolt'}, **{'class': 'StockMove'})
    V('STD-PKG-003', 'an opening entry is appended to its ledger by the installation',
      pk.install(stock('1.0.0', opening()), 1, FB) + [led, pk.info(FB)], also=('STD-KIND-020',))
    V('STD-PKG-003', 'an upgrade appends the opening entries it adds and no entry twice',
      pk.install(stock('1.0.0', opening()), 1, FB) +
      pk.install(stock('1.1.0', opening(), opening(E2, '5', path='opening/more')), 2, FB) + [led])
    V('STD-PKG-003', 'an opening entry does not change in a later version',
      pk.install(stock('1.0.0', opening()), 1, FB) +
      [dict(pk.stage(stock('1.1.0', opening(qty='12')), 2, FB, error='PKG.VALIDATION_FAILED'), details=True)])
    V('STD-PKG-003', 'an opening entry is skipped on a branch kind it does not list',
      pk.install(stock('1.0.0', opening(kinds=('main',))), 1, FB) + [led, pk.info(FB)])
    V('STD-PKG-040', 'the opening entries of a removed Buk stay in the ledger',
      pk.install(stock('1.0.0', opening()), 1, FB) +
      [dict(op('buk_remove', buk=NS, target=FB, change_set=u(2), principal=pk.MAKER), check=False)] + pk.approve(2)
      + [led])
    V('STD-PKG-031', 'the revert of an installation reverses its opening entries',
      pk.install(stock('1.0.0', opening()), 1, FB) + [op('revert', None, None, change_set=u(1), reversal_ids={E1: E2}), led],
      also=('STD-VER-070',))
    # ---- DM-1: the record states what the archive was verified over (STD-PKG-050, -051) ----
    V('STD-PKG-050', 'a verification record states the root of the previous version and of the dependencies',
      [pk.verify(pk.A1), pk.verify(pk.A11, 'w', previous=pk.A1), pk.verify(pk.W1, 'x', deps=[pk.A1])], setup=SETUP)
    V('STD-PKG-051', 'an upgrade on main needs a record made over the installed version',
      pk.install(pk.A1, 1) + [dict(pk.verify(pk.A11, 'w'), check=False),
                              dict(pk.stage(pk.A11, 2, error='PKG.NOT_VERIFIED', records=('w',)), details=True),
                              dict(pk.verify(pk.A11, 'x', previous=pk.A1), check=False),
                              pk.stage(pk.A11, 2, records=('x',))] + pk.approve(2) +
      [dict(pk.buks(), strip=('lock', 'history'))], setup=SETUP)
    V('STD-PKG-051', 'a record made over a previous version does not admit a first installation',
      [dict(pk.verify(pk.A11, 'w', previous=pk.A1), check=False),
       dict(pk.stage(pk.A11, 1, error='PKG.NOT_VERIFIED', records=('w',)), details=True)], setup=SETUP)
    V('STD-PKG-051', 'a record names the dependencies the lock selects',
      [dict(pk.verify(pk.A1, 'a'), check=False), dict(pk.verify(pk.W1, 'w'), check=False),
       dict(pk.stage(pk.W1, 1, error='PKG.NOT_VERIFIED', records=('w', 'a'), **{'with': [pk.A1]}), details=True),
       dict(pk.verify(pk.W1, 'x', deps=[pk.A1]), check=False),
       pk.stage(pk.W1, 1, records=('x', 'a'), **{'with': [pk.A1]})] + pk.approve(1) +
      [dict(pk.buks(), strip=('lock', 'history'))], setup=SETUP)
    V('STD-PKG-051', 'a record of a trusted verifier admits a Buk (the record of 1.0-rc12)',
      [op('buk_trust', did=pk.VERIFIER_DID, role='verifier'),
       pk.stage(pk.A1, 1, records=(), verifications=[signed(pk, pk.A1)])] + pk.approve(1)
      + [dict(pk.buks(), strip=('lock', 'history'))], setup=SETUP)
    V('STD-PKG-051', 'a record that does not state what it was made over does not admit a Buk',
      [op('buk_trust', did=pk.VERIFIER_DID, role='verifier'),
       dict(pk.stage(pk.A1, 1, error='PKG.NOT_VERIFIED', records=(), verifications=[signed(pk, pk.A1, old=True)]),
            details=True)], setup=SETUP)
    # ---- CL-1 for a Buk (STD-OBJ-013, STD-PKG-031) ----
    rev = lambda cs: dict(op('revert', None, None, change_set=u(cs)), check=False)  # noqa: E731
    A2B = pk.arch(pk.man('2.0.1'), pk.items(pk.G2R, pk.LENS_ITEM, pk.MIGRATION, seeds=False))
    V('STD-PKG-031', 'after the revert of an upgrade a later version that ships the same objects is installed',
      pk.install(pk.A1, 1, FB) + pk.install(pk.A2, 2, FB) + [rev(2)] +
      [pk.stage(A2B, 3, FB, check=True, strip=('lock', 'categories'))] + pk.approve(3) +
      [dict(pk.buks(FB), strip=('lock', 'history')), pk.read(pk.LENS, FB)], also=('STD-OBJ-013',))
    V('STD-PKG-031', 'after the revert of an installation the Buk is installed again',
      pk.install(pk.A1, 1, FB) + [rev(1)] +
      [pk.stage(pk.A1, 2, FB, check=True, strip=('lock', 'categories'), loader='loader/gadgets-again')] +
      pk.approve(2) + [dict(pk.buks(FB), strip=('lock', 'history')), pk.read(pk.VIEW, FB), pk.read(pk.SEED1, FB)],
      also=('STD-OBJ-013',))


def signed(pk, a, old=False, seed_='33' * 32):
    """A verification record of the verifier `pk.VERIFIER`; `old`: the record of 1.0-rc11."""
    from bpa.store import Store
    from bpa import crypto
    from bpa.canon import content_id
    s = Store()
    s.load_genesis([])
    s.buk_trust({'did': pk.DID})
    rec = s.buk_verify({'archive': a})
    drop = ('signature', 'record_id') + (('previous_root', 'dependency_roots') if old else ())
    body = {k: v for k, v in rec.items() if k not in drop}
    body['verified_by'] = pk.VERIFIER
    rid = content_id('ubos.chunk.v1', {'buk_verification': body})
    return dict(body, record_id=rid, signature=crypto.sign(seed_, rid, pk.VERIFIER, pk.VERIFIER + '#k1', 'notary'))


def schedules(g):
    """STD-TXN-095 (findings LV-13, DM-2, DM-3): schedules, their slots, the misfire policy and a firing."""
    from . import rules as r
    from . import packages as pk
    from . import periods as per
    from .common import CLASSES as LEDGER_CLASSES
    C = 'STD-TXN-095'
    BR = r.BR

    def commit(changes, **kw):
        return r.commit(changes, **kw)
    JOBS = 'did:ubos:acme:01900000-0000-7000-8000-000000000030'
    S1, A1 = uid(70), uid(1)
    ACCT1 = create(A1, 'Account', 'cash', {'name': 'Cash'})
    T0 = '2026-03-15T10:00:00.000000Z'

    def sched(rule=None, target=None, oid=S1, slug='nightly', **kw):
        body = {'name': slug, 'rule': rule or {'cron': '0 18 * * 1-5'}, 'run_as': JOBS,
                'target': target or {'kind': 'port', 'target': 'ubos://acme/Account/cash', 'port': 'rename',
                                     'params': {'name': {'expr': 'format("Cash {0}", params.date)'}}}}
        body.update(kw)
        return create(oid, 'Schedule', slug, body)

    def V(desc, steps, classes=None, now_=T0, also=()):
        g.vector(C, desc, setup=[{'op': 'set_now', 'input': {'now': now_}},
                                 {'op': 'load_genesis', 'input': {'classes': classes or r.CLASSES}}, r.FB],
                 steps=steps, prototype=False, also=also)
    now = lambda t: {'op': 'set_now', 'input': {'now': t}}  # noqa: E731
    slots = lambda f, t, **kw: op('schedule_slots', None, None, branch=BR, schedule=S1, **dict({'from': f, 'to': t}, **kw))  # noqa: E731
    fire = lambda slot, error=None, **kw: op('fire_schedule', None, error, branch=BR, schedule=S1, slot=slot, **kw)  # noqa: E731
    due = lambda after: op('schedule_due', None, None, branch=BR, schedule=S1, after=after)  # noqa: E731
    rd = lambda oid=A1: op('read', None, None, branch=BR, object_id=oid)  # noqa: E731
    # ---- declaration ----
    V('a schedule is a Definition object with a rule, a target and the principal it runs as',
      [commit([sched()]), rd(S1)])
    for desc, body, code in (
            ('a rule is a cron rule or a calendar rule', {'rule': {'every': 'PT1H'}}, 'MODEL.DECLARATION_INCOMPLETE'),
            ('a cron rule has five fields', {'rule': {'cron': '0 18 * *'}}, 'MODEL.INVALID_VALUE'),
            ('a value of a cron field lies in the range of the field', {'rule': {'cron': '61 18 * * *'}},
             'MODEL.INVALID_VALUE'),
            ('the time zone of a schedule is a zone of the time-zone database', {'time_zone': 'Mars/Olympus'},
             'MODEL.INVALID_VALUE'),
            ('the misfire policy is skip, fire_once or fire_all', {'misfire': 'later'}, 'MODEL.INVALID_VALUE'),
            ('a target names its kind and the members of the kind', {'target': {'kind': 'port', 'port': 'rename'}},
             'MODEL.INVALID_VALUE'),
            ('a schedule names the principal it runs as', {'run_as': None}, 'MODEL.CONSTRAINT_VIOLATED')):
        ch = sched()
        ch['body'].update(body)
        ch['body'] = {k: v for k, v in ch['body'].items() if v is not None}
        V(desc, [commit([ch], error=code)])
    # ---- slots ----
    V('the slots of a cron rule in UTC', [commit([sched()]), slots('2026-03-13T00:00:00.000000Z',
                                                                  '2026-03-18T00:00:00.000000Z')])
    V('lists, ranges and steps of a cron rule',
      [commit([sched({'cron': '*/20 8-9 1,15 * *'})]), slots('2026-03-01T00:00:00.000000Z',
                                                              '2026-03-16T00:00:00.000000Z')])
    V('with day and weekday both restricted a day matches either',
      [commit([sched({'cron': '0 6 1 * 1'})]), slots('2026-06-01T00:00:00.000000Z', '2026-06-16T00:00:00.000000Z')])
    V('the local time of a slot is kept across a change of daylight saving time',
      [commit([sched(time_zone='America/New_York')]), slots('2026-03-06T00:00:00.000000Z',
                                                            '2026-03-11T00:00:00.000000Z')], also=('STD-FND-016',))
    V('a local time that does not exist gives the first instant after the gap',
      [commit([sched({'cron': '30 2 * * *'}, time_zone='America/New_York')]),
       slots('2026-03-07T00:00:00.000000Z', '2026-03-10T00:00:00.000000Z')], also=('STD-FND-016',))
    V('a local time that occurs twice gives one slot, at the earlier instant',
      [commit([sched({'cron': '30 1 * * *'}, time_zone='America/New_York')]),
       slots('2026-10-31T00:00:00.000000Z', '2026-11-03T00:00:00.000000Z')], also=('STD-FND-016',))
    V('the active window bounds the slots', [commit([sched(window={'from': '2026-03-16', 'to': '2026-03-18'})]),
                                              slots('2026-03-10T00:00:00.000000Z', '2026-03-25T00:00:00.000000Z')])
    CAL = dict(create(uid(46), 'BusinessCalendar', 'us', {'name': 'us', 'holidays': ['2026-07-03']}),
               valid={'from': '2026-01-01'})
    V('a calendar rule gives one slot on each business day of the calendar',
      [commit([CAL, sched({'calendar': 'ubos://acme/BusinessCalendar/us', 'at': '18:00'},
                          time_zone='America/New_York')]),
       slots('2026-07-01T00:00:00.000000Z', '2026-07-08T00:00:00.000000Z')], also=('STD-TIME-050',))
    # ---- firing ----
    SLOT = '2026-03-16T18:00:00.000000Z'
    LATER = '2026-03-16T18:00:05.000000Z'
    base = [commit([r.ACCT, ACCT1, sched()]), now(LATER)]
    V('a firing runs the port of the target as the principal of the schedule, with parameters over the slot',
      base + [fire(SLOT), rd()])
    V('a slot is fired once', base + [fire(SLOT), fire(SLOT), rd()])
    V('a firing names a slot of the rule', base + [fire('2026-03-16T17:00:00.000000Z', 'MODEL.INVALID_VALUE')])
    V('a slot in the future is not fired', base + [fire('2026-03-17T18:00:00.000000Z', 'MODEL.INVALID_VALUE')])
    V('a paused schedule is not fired',
      [commit([r.ACCT, ACCT1, sched(paused=True)]), now(LATER), fire(SLOT, 'FLOW.TRANSITION_NOT_ALLOWED'), due(T0)])
    V('a committed change of a schedule is in force for the next slot',
      [commit([r.ACCT, ACCT1, sched()], label='c'),
       commit([{'op': 'update', 'object_id': S1, 'base': {'$ref': 'c/versions/' + S1},
                'body': {'rule': {'cron': '0 12 * * *'}}}]),
       slots('2026-03-16T00:00:00.000000Z', '2026-03-17T00:00:00.000000Z')])
    CASH = '"%s"' % A1
    LOGIC = r.prog(81, {'do': 'read.get', 'args': {'target': CASH}},
                   {'do': 'commit.update', 'args': {'target': CASH, 'set': {'status': '"swept"'}}}, {'return': '"done"'})
    V('a logic target runs the function of the asset',
      [commit([r.ACCT, ACCT1, LOGIC, sched(target={'kind': 'logic', 'asset': uid(81), 'function': 'main'})]),
       now(LATER), fire(SLOT), rd()])
    # ---- misfire ----
    FRI = '2026-03-20T09:00:00.000000Z'
    for policy, desc in (('fire_once', 'fire_once fires the latest of the missed slots'),
                         ('fire_all', 'fire_all fires every missed slot in order'),
                         ('skip', 'skip fires no missed slot')):
        V(desc, [commit([r.ACCT, ACCT1, sched(misfire=policy)]), now(FRI), due('2026-03-16T18:00:00.000000Z')])
    V('a slot that is due now is fired whatever the policy; a fired slot is not due again',
      [commit([r.ACCT, ACCT1, sched(misfire='skip')]), now('2026-03-18T18:00:00.000000Z'),
       due('2026-03-16T18:00:00.000000Z'), fire('2026-03-18T18:00:00.000000Z'), due('2026-03-16T18:00:00.000000Z')])
    # ---- close_period (DM-3) ----
    CLOSE = sched({'cron': '0 6 1 * *'}, {'kind': 'close_period',
                                          'period': {'expr': '"ubos://acme/FiscalPeriod/2026-03"'}}, slug='close')
    V('a close_period target closes the period the expression names',
      [commit([per.PER_MAR], label='p'), commit([{'op': 'update', 'object_id': uid(50), 'base': {'$ref': 'p/versions/' + uid(50)}, 'body': {'state': 'closing'}}]), commit([CLOSE]),
       now('2026-04-01T06:00:10.000000Z'), fire('2026-04-01T06:00:00.000000Z'), rd(uid(50))],
      classes=LEDGER_CLASSES, also=('STD-KIND-026',))
    # ---- a Buk ships a schedule (LV-13) ----
    ITEM = pk.obj('schedules/nightly', S1, 'Schedule', 'nightly', sched()['body'])
    g.vector(C, 'a Buk ships a schedule as an object item; the plan counts it under schedules',
             [pk.stage(pk.arch(its=[pk.it('classes/gadget', 'class', pk.G1), ITEM]), 1, pk.FB, check=True,
                       strip=('lock',))] + pk.approve(1) + [pk.read(S1, pk.FB)],
             setup=list(pk.SETUP + pk.FEATURE), prototype=False, also=('STD-PKG-003', 'STD-PKG-021'))
    BAD = pk.obj('schedules/nightly', S1, 'Schedule', 'nightly', dict(sched()['body'], rule={'cron': '0 25 * * *'}))
    g.vector(C, 'a schedule of a Buk that does not have the form of the clause refuses the installation',
             [dict(pk.stage(pk.arch(its=[pk.it('classes/gadget', 'class', pk.G1), BAD]), 1, pk.FB,
                            error='PKG.VALIDATION_FAILED'), details=True)],
             setup=list(pk.SETUP + pk.FEATURE), prototype=False, also=('STD-PKG-020',))


def cases(g):
    lenses(g)
    recreate(g)
    buks(g)
    rules(g)
    schedules(g)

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


def cases(g):
    lenses(g)
    rules(g)

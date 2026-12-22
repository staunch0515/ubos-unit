"""Vector cases of BPA 1.0-rc11 for Buk packages (PH-2 step 7a, DEC-107): the archive and its
manifest, version ranges, resolution and conflicts, installation through a loader branch,
plans, permissions, namespaces, configuration, upgrade, rollback, genesis Buks, removal,
deprecation and verification (STD-PKG-*). Archives are built and signed here with the
reference model and given to the vectors as inputs. Not required of the PH-0 prototype."""
import copy

from bpa import crypto, packages
from bpa.canon import content_id

from .common import NOW, cls, field
from .model import port
from .sheets import op
from .execution import asset, fn

SEED = '11' * 32
OTHER_SEED = '22' * 32
PUB = 'did:web:gadgets.example'
KEY = PUB + '#k1'
DID = {'id': PUB, 'keys': [{'key_id': KEY, 'public_key': crypto.public_key(SEED)}]}
PUB2 = 'did:web:tools.example'
DID2 = {'id': PUB2, 'keys': [{'key_id': PUB2 + '#k1', 'public_key': crypto.public_key(OTHER_SEED)}]}
VERIFIER = 'did:web:verifier.example'
VERIFIER_DID = {'id': VERIFIER, 'keys': [{'key_id': VERIFIER + '#k1', 'public_key': crypto.public_key('33' * 32)}]}
MAKER = 'did:ubos:acme:01900000-0000-7000-8000-000000000020'
CHECKER = 'did:ubos:acme:01900000-0000-7000-8000-000000000021'
FB = 'feature/app'
NS = 'acme.gadgets'


def u(n):
    return '00000000-0000-4000-8000-%012x' % n


VIEW, SEED1, LENS, LOGIC, SHEET = u(0x900), u(0x901), u(0x910), u(0x920), u(0x930)
X1, X2, X3 = u(0x800), u(0x801), u(0x802)


def man(version='1.0.0', **kw):
    m = {'name': NS, 'publisher': PUB, 'version': version, 'abi': '^1.0', 'namespaces': [NS],
         'licence': 'Apache-2.0', 'description': 'Gadgets and their views'}
    m.update(kw)
    return m


def gcls(name='Gadget', fields=None, ns=NS, **kw):
    return dict(cls(name, fields if fields is not None else [field('name', 'text', True)], **kw), namespace=ns)


G1 = gcls()
G2 = gcls(fields=[field('name', 'text', True), field('colour', 'text')], schema_version=2)
G2R = gcls(fields=[field('title', 'text', True)], schema_version=2)
GP = gcls(ports=[port('rename', 'acme.gadgets#rename', params=[field('name', 'text', True)])])


def it(path, kind, content):
    return {'path': path, 'kind': kind, 'content': content}


def obj(path, oid, cls_, slug, body, kind='object', **kw):
    return it(path, kind, dict({'object_id': oid, 'class': cls_, 'slug': slug, 'body': body}, **kw))


def view(description='All gadgets'):
    return obj('views/gadgets', VIEW, 'View', 'gadgets', {'name': 'acme.gadgets', 'description': description,
                                                         'layout': {'columns': ['name']}})


def seed(name='One', kinds=('main', 'feature'), oid=SEED1, path='seeds/one', slug='g-one'):
    return obj(path, oid, 'Gadget', slug, {'name': name}, kind='seed', valid={'from': '2026-01-01'},
               branch_kinds=list(kinds))


def create_gadget(oid=X1, slug='x', **body):
    return {'op': 'create', 'object_id': oid, 'class': 'Gadget', 'slug': slug, 'body': body or {'name': 'x'}}


def scenario(error=None, name='create'):
    steps = [{'do': 'commit', 'changes': [create_gadget(u(0x950), 'g-test', name='T')]},
             {'do': 'read', 'object': u(0x950), 'expect': {'name': 'T'}},
             {'do': 'commit', 'changes': [{'op': 'create', 'object_id': u(0x951), 'class': 'Gadget', 'slug': 'g-bad',
                                           'body': {}}],
              'error': error or 'MODEL.CONSTRAINT_VIOLATED'}]
    return it('scenarios/' + name, 'scenario', {'name': name, 'steps': steps})


LENS_ITEM = obj('lenses/gadget-2', LENS, 'Lens', 'gadget-2', {
    'class': 'Gadget', 'from': 1, 'to': 2, 'ops': [{'op': 'rename', 'from': 'name', 'to': 'title'}]})
ONE_WAY = obj('lenses/gadget-2', LENS, 'Lens', 'gadget-2', {
    'class': 'Gadget', 'from': 1, 'to': 2, 'ops': [{'op': 'rename', 'from': 'name', 'to': 'title'}],
    'one_way': True, 'one_way_reason': 'titles are edited after the upgrade'})
MIGRATION = it('migrations/gadget-2', 'migration', {'class': 'Gadget', 'from': 1, 'to': 2, 'lens': 'lenses/gadget-2'})
_LG = asset(0x920, 'acme.gadgets', {'rename': fn([
    {'do': 'read.get', 'args': {'target': 'self_id'}},
    {'do': 'commit.update', 'args': {'target': 'self_id', 'set': {'name': 'params.name'}}},
    {'return': 'concat("renamed to ", params.name)'}], ['name'])}, caps=('commit', 'read'))
LOGIC_ITEM = obj('logic/gadgets', LOGIC, 'Logic', _LG['slug'], _LG['body'])


def items(g=G1, *extra, seeds=True, scen=True):
    out = [it('classes/gadget', 'class', g), view()]
    if seeds:
        out.append(seed())
    if scen and g is G1:
        out.append(scenario())
    return out + list(extra)


def arch(manifest=None, its=None, sign=True, seed_=SEED, key=KEY):
    a = packages.pack({'manifest': manifest or man(), 'items': items() if its is None else its})
    if sign:
        a = packages.sign_archive({'archive': a, 'seed': seed_, 'key_id': key})
    return a


A1 = arch()
A11 = arch(man('1.1.0'), items(G2))
A2 = arch(man('2.0.0'), items(G2R, LENS_ITEM, MIGRATION, seeds=False))
WIDGET = gcls('Widget', ns='acme.widgets')
W1 = arch(man(name='acme.widgets', namespaces=['acme.widgets'], description='Widgets made of gadgets',
              dependencies=[{'name': NS, 'range': '^1.0'}]),
          [it('classes/widget', 'class', WIDGET)])
PORTS = arch(man(capabilities=['commit', 'read'],
                 configuration=[{'name': 'region', 'type': 'text', 'description': 'Sales region', 'required': True}]),
             [it('classes/gadget', 'class', GP), seed(), LOGIC_ITEM])

SETUP = [{'op': 'set_now', 'input': {'now': NOW}}, {'op': 'load_genesis', 'input': {'classes': []}},
         op('buk_trust', did=DID)]
FEATURE = [op('create_branch', name=FB, **{'from': 'main'})]


def verify(a, label='v', previous=None, deps=(), **kw):
    inp = {'archive': a}
    if previous is not None:
        inp['previous'] = previous
    if deps:
        inp['dependencies'] = list(deps)
    return op('buk_verify', label, None, **dict(inp, **kw))


def ref(label):
    return {'$ref': label + '/'}


def stage(a, cs, target='main', label=None, error=None, records=('v',), check=False, details=False, **kw):
    inp = {'archive': a, 'target': target, 'change_set': u(cs), 'principal': MAKER}
    if records and target == 'main':
        inp['verifications'] = [ref(r) for r in records]
    strip = kw.pop('strip', None)
    inp.update(kw)
    s = op('buk_install', label, error, **inp)
    if strip:
        s['strip'] = strip
    if not check and not error:
        s['check'] = False
    if details:
        s['details'] = True
    return s


def approve(cs, merge_error=None, check=False, label=None, details=False):
    """Submit, approve and merge the change set `cs`."""
    out = [dict(op('change_set', action='submit', id=u(cs), principal=MAKER), check=False),
           dict(op('change_set', action='approve', id=u(cs), approver=CHECKER), check=False)]
    m = op('change_set', label, merge_error, action='merge', id=u(cs))
    if not check and not merge_error:
        m['check'] = False
    if details:
        m['details'] = True
    return out + [m]


def install(a, cs, target='main', v='v', previous=None, deps=(), **kw):
    """Verify (for main), stage and merge."""
    pre = [dict(verify(a, v, previous, deps), check=False)] if target == 'main' else []
    for n, d in enumerate(kw.get('with') or []):
        if target == 'main':
            pre.append(dict(verify(d, '%sd%d' % (v, n)), check=False))
    recs = [v] + ['%sd%d' % (v, n) for n in range(len(kw.get('with') or []))]
    return pre + [stage(a, cs, target, records=recs, **kw)] + approve(cs)


def buks(branch='main', label=None):
    return op('buks', label, None, branch=branch)


def info(branch='main', buk=NS, label=None, error=None):
    return op('buk_info', label, error, branch=branch, buk=buk)


def commit(changes, branch='main', label=None, error=None, details=False):
    s = op('commit', label, error, branch=branch, changes=changes)
    if details:
        s['details'] = True
    return s


def read(oid, branch='main', label=None, error=None, **kw):
    return op('read', label, error, branch=branch, object_id=oid, **kw)


def call(oid, name, branch='main', error=None, details=False, label=None):
    s = op('execute', label, error, branch=branch, target=oid, port='rename', params={'name': name})
    if details:
        s['details'] = True
    return s


def notice(versions='<1.1.0', message='Upgrade to 1.1', seed_=SEED, publisher=PUB, key=KEY, end='2026-12-31'):
    n = {'name': NS, 'versions': versions, 'message': message, 'end_of_support': end, 'publisher': publisher}
    n['signature'] = crypto.sign(seed_, content_id('ubos.chunk.v1', {'buk_notice': dict(n)}), publisher, key, 'signer')
    return n


DAY2 = {'op': 'set_now', 'input': {'now': '2026-03-16T10:00:00.000000Z'}}
DAY3 = {'op': 'set_now', 'input': {'now': '2026-03-17T10:00:00.000000Z'}}


def manifests(g):
    C = 'STD-PKG-001'

    def M(desc, m, error=None, details=True):
        s = {'op': 'buk_manifest', 'input': {'manifest': m}}
        if error:
            s.update(error=error, details=details)
        g.vector(C, desc, [s], prototype=False)

    M('a manifest is returned in canonical form: lists sorted, absent members left out',
      man(namespaces=['acme.gadgets', 'acme.addons'], capabilities=['read', 'commit', 'read'],
          dependencies=[{'name': 'acme.widgets', 'range': '^1.0'}, {'name': 'acme.base', 'range': '>=2.1.0 <3.0.0'}],
          configuration=[{'name': 'region', 'type': 'text', 'description': 'Sales region', 'required': True},
                         {'name': 'calendar', 'type': 'text', 'description': 'Business calendar'}]))
    M('a manifest states its licence', {k: v for k, v in man().items() if k != 'licence'}, 'PKG.MANIFEST_INVALID')
    M('a manifest states the namespaces it owns', man(namespaces=[]), 'PKG.MANIFEST_INVALID')
    M('a member that is not defined is refused', man(homepage='https://gadgets.example'), 'PKG.MANIFEST_INVALID')
    M('the name is lowercase labels joined by dots', man(name='Acme.Gadgets'), 'PKG.MANIFEST_INVALID')
    M('the version is a semantic version', man('1.0'), 'PKG.MANIFEST_INVALID')
    M('the publisher is a DID', man(publisher='Gadgets Inc.'), 'PKG.MANIFEST_INVALID')
    M('the ABI range is a range', man(abi='one'), 'PKG.MANIFEST_INVALID')
    M('a Buk does not depend on itself', man(dependencies=[{'name': NS, 'range': '*'}]), 'PKG.MANIFEST_INVALID')
    M('a dependency is named once', man(dependencies=[{'name': 'acme.base', 'range': '^1.0'},
                                                      {'name': 'acme.base', 'range': '^2.0'}]), 'PKG.MANIFEST_INVALID')
    M('a configuration entry has a name, a type and a description',
      man(configuration=[{'name': 'region', 'type': 'text'}]), 'PKG.MANIFEST_INVALID')
    M('a namespace is written once', man(namespaces=[NS, NS]), 'PKG.MANIFEST_INVALID')


def archives(g):
    C = 'STD-PKG-002'
    raw = items()

    def P(desc, steps, setup=(), also=()):
        g.vector(C, desc, steps, setup=list(setup), prototype=False, also=also)

    P('an archive lists every item with its content identifier, ordered by path, under one root',
      [op('buk_pack', manifest=man(), items=raw)])
    P('the same manifest and content give the same root in whatever order the items are given',
      [op('buk_pack', 'a', None, manifest=man(), items=raw),
       dict(op('buk_pack', manifest=man(), items=list(reversed(raw))), same_as='a')])
    unsigned = arch(sign=False)
    P('the publisher signs the root; the signature is listed with the archive',
      [op('buk_sign', archive=unsigned, seed=SEED, key_id=KEY)])
    P('a sound archive names its root, its Buk and the keys that signed it',
      [op('buk_check', archive=A1, publishers=[DID])])
    bad = copy.deepcopy(A1)
    bad['content']['seeds/one']['body']['name'] = 'Two'
    P('content that does not match its content identifier is refused',
      [dict(op('buk_check', None, 'PKG.ARCHIVE_INVALID', archive=bad), details=True)])
    bad = copy.deepcopy(A1)
    bad['manifest']['version'] = '9.9.9'
    P('a manifest that is not the one under the root is refused',
      [dict(op('buk_check', None, 'PKG.ARCHIVE_INVALID', archive=bad), details=True)])
    bad = copy.deepcopy(A1)
    bad['items'] = list(reversed(bad['items']))
    P('an index that is not ordered by path is refused',
      [dict(op('buk_check', None, 'PKG.ARCHIVE_INVALID', archive=bad), details=True)])
    P('a path names one item', [dict(op('buk_pack', None, 'PKG.ARCHIVE_INVALID', manifest=man(), items=raw + [view()]),
                                     details=True)])
    P('another format is refused', [dict(op('buk_check', None, 'PKG.ARCHIVE_INVALID',
                                            archive=dict(A1, format='ubos.buk.v2')), details=True)])
    P('an unsigned archive is not installed',
      [stage(unsigned, 1, FB, error='PKG.SIGNATURE_INVALID', details=True)], SETUP + FEATURE)
    P('an archive of a publisher the VAE does not trust is not installed',
      [stage(A1, 1, FB, error='PKG.SIGNATURE_INVALID', details=True)], SETUP[:2] + FEATURE)
    forged = arch(seed_=OTHER_SEED)
    P('a signature that does not verify with the key of the publisher is refused',
      [stage(forged, 1, FB, error='PKG.SIGNATURE_INVALID', details=True),
       dict(op('buk_check', None, 'PKG.SIGNATURE_INVALID', archive=forged, publishers=[DID]), details=True)],
      SETUP + FEATURE)
    late = {'id': PUB, 'keys': [dict(DID['keys'][0], valid_to='2025-12-31T00:00:00.000000Z')]}
    P('the key of the signature is valid for the publisher at the time of the installation',
      [stage(A1, 1, FB, error='PKG.SIGNATURE_INVALID', details=True)],
      SETUP[:2] + [op('buk_trust', did=late)] + FEATURE, also=('STD-PROOF-011',))


def content(g):
    C = 'STD-PKG-003'

    def P(desc, its, error, m=None):
        g.vector(C, desc, [dict(op('buk_pack', None, error, manifest=m or man(), items=its), details=True)],
                 prototype=False)

    def S(desc, steps, setup=SETUP + FEATURE, also=()):
        g.vector(C, desc, steps, setup=list(setup), prototype=False, also=also)

    base = [it('classes/gadget', 'class', G1)]
    s = seed()
    P('a seed declares its valid time',
      base + [it('seeds/one', 'seed', {k: v for k, v in s['content'].items() if k != 'valid'})], 'PKG.ARCHIVE_INVALID')
    P('a seed declares the branch kinds it is installed on',
      base + [it('seeds/one', 'seed', {k: v for k, v in s['content'].items() if k != 'branch_kinds'})],
      'PKG.ARCHIVE_INVALID')
    P('a branch kind of a seed is a branch kind', base + [seed(kinds=('production',))], 'PKG.ARCHIVE_INVALID')
    P('a class of a Buk is declared in one of its namespaces',
      [it('classes/gadget', 'class', gcls(ns='acme.finance'))], 'PKG.NAMESPACE_VIOLATION')
    P('a class item is a class declaration',
      [it('classes/gadget', 'class', {k: v for k, v in G1.items() if k != 'label'})], 'PKG.ARCHIVE_INVALID')
    P('a migration is one step of a schema version',
      base + [it('migrations/gadget', 'migration', {'class': 'Gadget', 'from': 1, 'to': 3})], 'PKG.ARCHIVE_INVALID')
    P('the lens of a migration is a Lens item of the archive',
      base + [MIGRATION], 'PKG.ARCHIVE_INVALID')
    P('an item has one of the five kinds', base + [it('docs/readme', 'document', {'text': 'Gadgets'})],
      'PKG.ARCHIVE_INVALID')
    P('a scenario has steps', base + [it('scenarios/empty', 'scenario', {'name': 'empty', 'steps': []})],
      'PKG.ARCHIVE_INVALID')
    P('an object identifier names one item', base + [seed(), seed(path='seeds/two', slug='g-two')],
      'PKG.ARCHIVE_INVALID')
    data = arch(its=base + [obj('data/one', SEED1, 'Gadget', 'g-one', {'name': 'One'})])
    S('data shipped as an object item is refused: data is seed',
      [stage(data, 1, FB, error='PKG.ARCHIVE_INVALID', details=True)])
    main_only = arch(its=base + [seed(kinds=('main',))])
    S('a seed is created with its valid time on a branch kind it names and skipped on another',
      install(main_only, 1, FB) + [info(FB), read(SEED1, FB, error='IAM.NOT_FOUND')]
      + install(main_only, 2, loader='loader/gadgets-main') + [read(SEED1)])
    S('the scenarios of a Buk run on sandbox branches and leave nothing behind',
      install(A1, 1, FB) + [read(u(0x950), FB, error='IAM.NOT_FOUND'), op('branch_info', None, 'IAM.NOT_FOUND',
                                                                         branch='sandbox/buk-acme-gadgets-0')])


def provenance(g):
    C = 'STD-PKG-004'

    def S(desc, steps, also=()):
        g.vector(C, desc, steps, setup=SETUP + install(A1, 1), prototype=False, also=also)

    S('an installed Buk is listed with its URI, its version and its publisher', [buks()])
    S('the record names every item with its content identifier and what it supplied', [info()])
    S('the record is an object of the VAE', [read(packages.record_id(NS))], also=('STD-PKG-020',))
    S('the Buk that supplied an object is named with its version and the item',
      [op('buk_origin', branch='main', object_id=VIEW), op('buk_origin', branch='main', object_id=SEED1)])
    S('the Buk that declared a class is named', [op('buk_origin', branch='main', **{'class': 'Gadget'})])
    S('an object no Buk supplied has no origin',
      [dict(commit([create_gadget()]), check=False), op('buk_origin', None, 'IAM.NOT_FOUND', branch='main', object_id=X1)])


def ranges(g):
    C = 'STD-PKG-010'
    VS = ['0.2.3', '0.2.9', '0.3.0', '1.0.0', '1.2.2', '1.2.3', '1.2.10', '1.3.0', '1.10.0', '2.0.0-rc.1', '2.0.0', '2.1.0']

    def R(desc, rng, versions=VS, error=None):
        g.pure(C, desc, 'buk_range', {'range': rng, 'versions': versions}, error, prototype=False)

    R('a caret range admits the versions below the next major, highest first', '^1.2.3')
    R('a caret range of a 0.x version stays within its minor', '^0.2.3')
    R('a caret range of a 0.0.x version admits that version only', '^0.0.3', ['0.0.2', '0.0.3', '0.0.4', '0.1.0'])
    R('a caret range with a missing patch counts it as 0', '^1.2')
    R('a tilde range stays within its minor', '~1.2.3')
    R('a tilde range of a major alone stays within the major', '~1')
    R('comparators separated by spaces all hold', '>=1.2.3 <2.0.0')
    R('a comparator without an operator is equality', '1.3.0')
    R('the star admits every version without a pre-release', '*')
    R('a pre-release satisfies only a range that names a pre-release of its version',
      '>=2.0.0-rc.1', ['2.0.0-beta.2', '2.0.0-rc.1', '2.0.0-rc.2', '2.0.0', '2.1.0-rc.1', '2.1.0'])
    R('the upper bound of a caret range excludes the pre-releases of the bound', '^1.3.0')
    R('pre-release identifiers are compared as Semantic Versioning orders them', '>=1.0.0-alpha',
      ['1.0.0-alpha', '1.0.0-alpha.1', '1.0.0-alpha.beta', '1.0.0-beta', '1.0.0-beta.2', '1.0.0-beta.11', '1.0.0-rc.1',
       '1.0.0'])
    R('build metadata does not take part in precedence', '=1.2.3', ['1.2.3+build.5', '1.2.4+build.1'])
    R('a range that admits nothing selects nothing', '>=3.0.0')
    R('a range that is not a range is refused', 'latest', error='MODEL.INVALID_VALUE')
    R('a comparator names a full version', '>=1.2', error='MODEL.INVALID_VALUE')
    R('a version of the list is a semantic version', '*', ['1.0'], error='MODEL.INVALID_VALUE')
    g.pure(C, 'a Buk whose ABI range does not contain the ABI is not selected', 'buk_resolve',
           {'requirements': [{'name': NS, 'range': '*'}],
            'available': [{'manifest': man('1.0.0', abi='^2.0'), 'root': 'sha256:' + 'a' * 64}]},
           'PKG.RESOLUTION_FAILED', prototype=False, also=('STD-PKG-012',))
    g.pure(C, 'an ABI range admits the later minor versions of its major', 'buk_resolve',
           {'requirements': [{'name': NS, 'range': '*'}], 'abi': '1.4',
            'available': [{'manifest': man('1.0.0', abi='^1.0'), 'root': 'sha256:' + 'a' * 64},
                          {'manifest': man('1.1.0', abi='^1.5'), 'root': 'sha256:' + 'b' * 64}]}, prototype=False)


def av(name, version, deps=(), ns=None, n=0, **kw):
    m = man(version, name=name, namespaces=[ns or name], dependencies=[{'name': d, 'range': r} for d, r in deps], **kw)
    return {'manifest': m, 'root': 'sha256:%064x' % n}


def resolution(g):
    C = 'STD-PKG-011'
    base = [av('acme.base', '1.0.0', n=1), av('acme.base', '1.4.0', n=2), av('acme.base', '2.0.0', n=3)]
    app = av('acme.app', '1.0.0', [('acme.base', '^1.0'), ('acme.lib', '^1.0')], n=4)
    lib1 = av('acme.lib', '1.0.0', [('acme.base', '>=1.0.0 <1.4.0')], n=5)
    lib2 = av('acme.lib', '1.1.0', [('acme.base', '^2.0')], n=6)
    want = [{'name': 'acme.app', 'range': '^1.0'}]

    def R(desc, inp, error=None, label=None, same_as=None, also=()):
        s = {'op': 'buk_resolve', 'input': inp}
        if error:
            s.update(error=error, details=True)
        return g.vector(C, desc, [s] if same_as is None else [dict(same_as[0], label='a'), dict(s, same_as='a')],
                        prototype=False, also=also)

    R('the highest version that satisfies the requirements is selected, with exact versions and roots in the lock',
      {'requirements': [{'name': 'acme.base', 'range': '^1.0'}], 'available': base})
    R('the dependencies of a selected version are selected with it',
      {'requirements': want, 'available': base + [app, lib1]})
    R('a candidate whose dependencies cannot be selected is passed over for the next one',
      {'requirements': want, 'available': base + [app, lib1, lib2]})
    R('an installed version that satisfies the requirements is kept',
      {'requirements': [{'name': 'acme.base', 'range': '^1.0'}], 'available': base,
       'installed': [{'name': 'acme.base', 'version': '1.0.0'}]})
    R('an installed version that does not satisfy the requirements is replaced',
      {'requirements': [{'name': 'acme.base', 'range': '^1.4'}], 'available': base,
       'installed': [{'name': 'acme.base', 'version': '1.0.0'}]})
    one = {'op': 'buk_resolve', 'input': {'requirements': want, 'available': base + [app, lib1, lib2]}}
    R('the order in which the available versions are given does not change the lock',
      {'requirements': want, 'available': list(reversed(base + [app, lib1, lib2]))}, same_as=[one])
    R('a resolution names its requirements', {'requirements': [], 'available': base}, 'MODEL.DECLARATION_INCOMPLETE')
    g.vector(C, 'the lock is stored with the installation', install(A1, 1) + [info()], setup=SETUP, prototype=False,
             also=('STD-PKG-020',))
    g.vector(C, 'the installed Buks stay at their versions when another Buk is installed',
             install(A1, 1) + install(W1, 2, deps=[A1], **{'with': [A11]}) + [buks()],
             setup=SETUP, prototype=False)


def conflicts(g):
    C = 'STD-PKG-012'
    base = [av('acme.base', '1.0.0', n=1), av('acme.base', '2.0.0', n=3)]
    a = av('acme.app', '1.0.0', [('acme.base', '^1.0')], n=4)
    b = av('acme.tool', '1.0.0', [('acme.base', '^2.0')], n=5)

    def R(desc, reqs, available, **kw):
        g.pure(C, desc, 'buk_resolve', dict({'requirements': [{'name': n, 'range': '*'} for n in reqs],
                                             'available': available}, **kw), 'PKG.RESOLUTION_FAILED', prototype=False)

    R('a Buk that is not available is a conflict', ['acme.app'], [a])
    R('requirements no version satisfies together are reported with the Buks that make them',
      ['acme.app', 'acme.tool'], base + [a, b])
    R('versions excluded by their ABI range are reported', ['acme.base'],
      [av('acme.base', '1.0.0', n=1, abi='^2.0'), av('acme.base', '1.1.0', n=2, abi='>=1.5.0')])
    R('a namespace owned by two Buks is a conflict', ['acme.app', 'acme.addon'],
      [av('acme.app', '1.0.0', n=4), av('acme.addon', '1.0.0', ns='acme.app.reports', n=6)])
    R('a namespace of an installed Buk counts', ['acme.addon'],
      [av('acme.app', '1.0.0', n=4), av('acme.addon', '1.0.0', ns='acme.app', n=6)],
      installed=[{'name': 'acme.app', 'version': '1.0.0'}])
    R('a cycle of dependencies is a conflict', ['acme.app'],
      [av('acme.app', '1.0.0', [('acme.lib', '*')], n=4), av('acme.lib', '1.0.0', [('acme.app', '*')], n=5)])
    R('every conflict is reported, not only the first', ['acme.app', 'acme.tool', 'acme.addon'],
      base + [a, av('acme.tool', '1.0.0', [('acme.base', '^2.0'), ('acme.none', '^1.0')], n=5),
              av('acme.addon', '1.0.0', ns='acme.app.reports', n=6)])
    g.vector(C, 'a version below the installed one is refused before anything changes',
             [stage(A1, 2, FB, error='PKG.RESOLUTION_FAILED', details=True), buks(FB)],
             setup=SETUP + FEATURE + install(A11, 1, FB), prototype=False, also=('STD-PKG-011',))
    g.vector(C, 'a dependency that is neither installed nor given is a conflict of the installation',
             [stage(W1, 1, FB, error='PKG.RESOLUTION_FAILED', details=True), buks(FB),
              op('branch_info', None, 'IAM.NOT_FOUND', branch='loader/acme-widgets-1-0-0')],
             setup=SETUP + FEATURE, prototype=False, also=('STD-PKG-020',))


def installation(g):
    C = 'STD-PKG-020'

    def S(desc, steps, setup=SETUP, also=()):
        g.vector(C, desc, steps, setup=list(setup), prototype=False, also=also)

    S('staging opens a change set from a loader branch and changes nothing of the target',
      [dict(verify(A1), check=False), stage(A1, 1, check=True), buks(), buks('loader/acme-gadgets-1-0-0'),
       commit([create_gadget()], error='MODEL.REFERENCE_INVALID'), read(VIEW, error='IAM.NOT_FOUND'),
       op('change_set', action='get', id=u(1))], also=('STD-PKG-021',))
    S('the merge of the approved change set declares the classes, writes the content and records the installation',
      [dict(verify(A1), check=False), stage(A1, 1)] + approve(1, check=True)
      + [buks(), read(VIEW), read(SEED1), commit([create_gadget()])], also=('STD-VER-020',))
    S('a change set of an installation needs its approval as any other',
      [dict(verify(A1), check=False), stage(A1, 1),
       op('change_set', None, 'FLOW.TRANSITION_NOT_ALLOWED', action='merge', id=u(1)), buks()], also=('STD-VER-021',))
    failing = arch(its=[it('classes/gadget', 'class', G1), scenario('MODEL.REQUIRED_MISSING')])
    S('a scenario that fails refuses the staging with its findings',
      [stage(failing, 1, FB, error='PKG.VALIDATION_FAILED', details=True), buks(FB),
       op('branch_info', None, 'IAM.NOT_FOUND', branch='loader/acme-gadgets-1-0-0')], SETUP + FEATURE)
    invalid = arch(its=[it('classes/gadget', 'class', G1),
                        obj('views/gadgets', VIEW, 'View', 'gadgets', {'name': 'acme.gadgets'})])
    S('content that does not validate refuses the staging with the code of the rule',
      [stage(invalid, 1, FB, error='PKG.VALIDATION_FAILED', details=True)], SETUP + FEATURE)
    S('a class of a Buk is usable on the branches that have its installation record',
      FEATURE + install(A1, 1) + [commit([create_gadget()], FB, error='PKG.NOT_INSTALLED', details=True),
                                  op('create_branch', name='feature/later', **{'from': 'main'}),
                                  commit([create_gadget()], 'feature/later')])
    S('an installation record is written only by the package operations',
      install(A1, 1, FB) + [dict(read(packages.record_id(NS), FB, label='r'), check=False), commit([{
          'op': 'update', 'object_id': packages.record_id(NS), 'base': {'$ref': 'r/version_hash'},
          'body': {'version': '9.0.0'}}], FB, error='IAM.DENIED', details=True),
          commit([{'op': 'create', 'object_id': X3, 'class': 'BukInstallation', 'slug': 'buk-acme-tools', 'body': {
              'name': 'acme.tools', 'version': '1.0.0', 'publisher': PUB, 'archive_root': A1['root'],
              'status': 'installed'}}], FB, error='IAM.DENIED')],
      SETUP + FEATURE)
    S('dependencies given with a Buk are installed by the same change set, before it',
      [stage(W1, 1, FB, check=True, **{'with': [A1]})] + approve(1) + [buks(FB), op('change_set', action='get', id=u(1))],
      SETUP + FEATURE)
    S('installing the installed version again is refused',
      install(A1, 1, FB) + [stage(A1, 2, FB, error='TXN.ALREADY_EXISTS', details=True)], SETUP + FEATURE)
    clash = {'op': 'create', 'object_id': VIEW, 'class': 'View', 'slug': 'local-gadgets',
             'body': {'name': 'local.gadgets', 'description': 'A local view'}}
    S('a merge that cannot complete leaves the target as it was',
      [stage(A1, 1, FB), dict(commit([clash], FB), check=False)]
      + approve(1, merge_error='PKG.VALIDATION_FAILED', details=True)
      + [buks(FB), commit([create_gadget()], FB, error='MODEL.REFERENCE_INVALID'),
         op('change_set', action='get', id=u(1))], SETUP + FEATURE)
    S('a loader branch is named by the Buk and its version unless the operation names it',
      [stage(arch(man('1.0.0-rc.1+build.7')), 1, FB, check=True, strip=('plan', 'lock')),
       stage(arch(man('1.0.1')), 2, FB, check=True, loader='loader/gadgets-hotfix', strip=('plan', 'lock'))],
      SETUP + FEATURE)
    S('an inheriting branch inherits the installation of its parent line',
      install(A1, 1) + [op('create_branch', name='overlay/eu', **{'from': 'main', 'parent_line': {'branch': 'main',
                                                                                                'mode': 'live'}}),
                        buks('overlay/eu'), commit([create_gadget()], 'overlay/eu')], also=('STD-VER-080',))


def plans(g):
    C = 'STD-PKG-021'
    sheet = obj('rules/routing', SHEET, 'DecisionTable', 'gadget-routing', {
        'name': 'gadget-routing', 'description': 'routing', 'hit_policy': 'first',
        'inputs': [{'name': 'amount', 'type': 'integer'}], 'outputs': [{'name': 'route', 'type': 'text'}],
        'rows': [{'when': {'amount': '-'}, 'then': {'route': 'manual'}}]})
    full = arch(man(capabilities=['commit', 'read'],
                    configuration=[{'name': 'region', 'type': 'text', 'description': 'Sales region', 'required': True}]),
                [it('classes/gadget', 'class', GP), view(), seed(), LOGIC_ITEM, sheet])

    def S(desc, steps, setup=SETUP, also=()):
        g.vector(C, desc, steps, setup=list(setup), prototype=False, also=also)

    S('the plan counts what is added by category and names the capabilities and the required configuration',
      [stage(full, 1, FB, check=True, strip=('lock',))], SETUP + FEATURE)
    S('the objects of the plan are the objects the merge adds to the target',
      [dict(verify(full), check=False), stage(full, 1, check=True, strip=('lock', 'categories')),
       dict(op('branch_info', 'b', None, branch='main'), check=False)] + approve(1)
      + [{'op': 'diff', 'input': {'from': {'branch': 'main', 'time': 0}, 'to': {'branch': 'main'}}}],
      also=('STD-VER-030',))
    S('the plan of an upgrade counts what is added, changed and removed against the installed version',
      [stage(arch(man('1.1.0'), [it('classes/gadget', 'class', G2), view('Every gadget'),
                                 seed('Two', oid=u(0x902), path='seeds/two', slug='g-two')]),
             2, FB, check=True, strip=('lock',))], SETUP + FEATURE + install(A1, 1, FB), also=('STD-PKG-030',))
    S('the plan names the Buks installed with the one asked for',
      [stage(W1, 1, FB, check=True, strip=('lock',), **{'with': [A1]})], SETUP + FEATURE)
    S('the plan of a removal lists the assets that end and the classes whose data stays',
      [op('buk_remove', buk=NS, target=FB, change_set=u(2), principal=MAKER)], SETUP + FEATURE + install(A1, 1, FB),
      also=('STD-PKG-040',))


def permissions(g):
    C = 'STD-PKG-022'

    def S(desc, steps, setup=SETUP + FEATURE, also=()):
        g.vector(C, desc, steps, setup=list(setup), prototype=False, also=also)

    S('installing needs the permission buk.install',
      [stage(A1, 1, FB, error='IAM.DENIED', details=True, grants=['buk.upgrade', 'buk.remove']), buks(FB),
       stage(A1, 1, FB, check=True, grants=['buk.install'], strip=('plan', 'lock'))])
    S('upgrading needs the permission buk.upgrade',
      [stage(A11, 2, FB, error='IAM.DENIED', details=True, grants=['buk.install']),
       stage(A11, 2, FB, check=True, grants=['buk.upgrade'], strip=('plan', 'lock'))], SETUP + FEATURE + install(A1, 1, FB))
    S('removing needs the permission buk.remove',
      [dict(op('buk_remove', None, 'IAM.DENIED', buk=NS, target=FB, change_set=u(2), principal=MAKER,
               grants=['buk.install', 'buk.upgrade']), details=True),
       dict(op('buk_remove', buk=NS, target=FB, change_set=u(2), principal=MAKER, grants=['buk.remove']),
            strip=('plan',))], SETUP + FEATURE + install(A1, 1, FB))
    S('the record keeps who installed, upgraded and removed which version, when and by which change set',
      install(A1, 1, FB) + [{'op': 'set_now', 'input': {'now': '2026-02-01T09:00:00.000000Z'}}]
      + install(A11, 2, FB) + [{'op': 'set_now', 'input': {'now': '2026-03-01T09:00:00.000000Z'}},
                               dict(op('buk_remove', buk=NS, target=FB, change_set=u(3), principal=CHECKER), check=False),
                               dict(op('change_set', action='submit', id=u(3), principal=CHECKER), check=False),
                               dict(op('change_set', action='approve', id=u(3), approver=MAKER), check=False),
                               dict(op('change_set', action='merge', id=u(3)), check=False),
                               dict(buks(FB), strip=('lock', 'classes', 'namespaces', 'dependencies'))])
    S('the merge commit carries the change set and its approvals',
      [dict(verify(A1), check=False), stage(A1, 1)] + approve(1, label='m')
      + [op('commit_info', branch='main', time={'$ref': 'm/cseq'})], SETUP, also=('STD-LGS-043',))


def namespaces(g):
    C = 'STD-PKG-023'
    CUSTOMER = cls('Customer', [field('name', 'text', True)])

    def S(desc, steps, setup=SETUP + FEATURE, also=()):
        g.vector(C, desc, steps, setup=list(setup), prototype=False, also=also)

    S('a class that exists in the VAE outside the Buk is not declared again',
      [stage(arch(man(namespaces=['acme.finance']), [it('classes/customer', 'class', CUSTOMER)]), 1, FB,
             error='PKG.NAMESPACE_VIOLATION', details=True)],
      [SETUP[0], {'op': 'load_genesis', 'input': {'classes': [CUSTOMER]}}, SETUP[2]] + FEATURE)
    other = arch(man(name='acme.tools', namespaces=['acme.tools'], description='Tools'),
                 [it('classes/gadget', 'class', gcls(ns='acme.tools'))])
    S('a class is declared by one Buk',
      [stage(other, 2, FB, error='PKG.NAMESPACE_VIOLATION', details=True)], SETUP + FEATURE + install(A1, 1, FB))
    S('the namespaces of the Buks installed on a branch do not overlap',
      [stage(arch(man(name='acme.addon', namespaces=['acme.gadgets.reports'], description='Reports'), []), 2, FB,
             error='PKG.RESOLUTION_FAILED', details=True)], SETUP + FEATURE + install(A1, 1, FB),
      also=('STD-PKG-012',))
    sub = arch(man(namespaces=['acme']), [it('classes/gadget', 'class', gcls(ns='acme.gadgets.core'))])
    S('a namespace of the manifest covers its sub-namespaces', install(sub, 1, FB) + [info(FB)])
    S('a class declared without a Buk belongs to no Buk and is not gated',
      [commit([{'op': 'create', 'object_id': X1, 'class': 'Customer', 'slug': 'c', 'body': {'name': 'C'}}], FB),
       op('buk_origin', None, 'IAM.NOT_FOUND', branch=FB, **{'class': 'Customer'})],
      [SETUP[0], {'op': 'load_genesis', 'input': {'classes': [CUSTOMER]}}, SETUP[2]] + FEATURE + install(A1, 1, FB))


def configuration(g):
    C = 'STD-PKG-024'

    def S(desc, steps, setup=None, also=()):
        g.vector(C, desc, steps, setup=list(setup if setup is not None else SETUP + FEATURE + install(PORTS, 1, FB)),
                 prototype=False, also=also)

    def conf(values, error=None, branch=FB, details=False, label=None, **kw):
        s = op('buk_configure', label, error, branch=branch, buk=NS, values=values, **kw)
        if details:
            s['details'] = True
        return dict(s, strip=('lock', 'items', 'history', 'classes', 'namespaces', 'dependencies'))

    S('a port of a Buk waits for its required configuration',
      [buks(FB), call(SEED1, 'Two', FB, error='PKG.CONFIGURATION_INCOMPLETE', details=True)])
    S('with the values set the ports run', [conf({'region': 'EU'}), call(SEED1, 'Two', FB), read(SEED1, FB)])
    S('data is read and written while configuration is missing',
      [commit([create_gadget()], FB), read(SEED1, FB)])
    S('an entry the manifest does not declare is refused', [conf({'zone': 'EU'}, 'MODEL.INVALID_VALUE', details=True)])
    S('a value is validated against the declared type', [conf({'region': 7}, 'MODEL.INVALID_VALUE')])
    S('clearing a required value disables the ports again',
      [dict(conf({'region': 'EU'}), check=False), conf({'region': None}),
       call(SEED1, 'Two', FB, error='PKG.CONFIGURATION_INCOMPLETE')])
    scoped = arch(man(capabilities=['commit', 'read'], configuration=[
        {'name': 'region', 'type': 'text', 'description': 'Sales region', 'required': True, 'classes': ['Crate']}]),
        [it('classes/gadget', 'class', GP), it('classes/crate', 'class', gcls('Crate')), seed(), LOGIC_ITEM])
    S('an entry that names classes gates the ports of those classes only',
      [call(SEED1, 'Two', FB)], SETUP + FEATURE + install(scoped, 1, FB))
    S('on a protected branch the values arrive by a change set',
      [conf({'region': 'EU'}, 'VER.CHANGE_SET_REQUIRED', branch='main'),
       op('create_branch', name=FB, **{'from': 'main'}), dict(conf({'region': 'EU'}), check=False),
       dict(op('change_set', action='open', id=u(2), source=FB, target='main', title='Region', principal=MAKER),
            check=False)] + approve(2) + [call(SEED1, 'Two')],
      SETUP + install(PORTS, 1), also=('STD-VER-012', 'STD-PKG-051'))
    up = arch(man('1.1.0', capabilities=['commit', 'read'], configuration=[
        {'name': 'region', 'type': 'text', 'description': 'Sales region', 'required': True},
        {'name': 'calendar', 'type': 'text', 'description': 'Business calendar'}]),
        [it('classes/gadget', 'class', GP), seed(), LOGIC_ITEM])
    S('an upgrade keeps the values of the entries the new version declares',
      [dict(conf({'region': 'EU'}), check=False)] + install(up, 2, FB)
      + [dict(buks(FB), strip=('lock', 'history', 'classes', 'namespaces', 'dependencies')), call(SEED1, 'Two', FB)])
    wants = arch(man(capabilities=['commit', 'read'],
                     configuration=[{'name': 'region', 'type': 'text', 'description': 'Sales region', 'required': True}]),
                 [it('classes/gadget', 'class', GP), seed(), LOGIC_ITEM,
                  it('scenarios/rename', 'scenario', {'name': 'rename', 'configuration': {'region': 'EU'}, 'steps': [
                      {'do': 'call', 'target': SEED1, 'port': 'rename', 'params': {'name': 'Two'},
                       'expect': 'renamed to Two'},
                      {'do': 'read', 'object': SEED1, 'expect': {'name': 'Two'}}]})])
    S('a scenario runs with the configuration values it gives',
      install(wants, 1, FB) + [read(SEED1, FB), buks(FB)], SETUP + FEATURE, also=('STD-PKG-003',))


def upgrades(g):
    C = 'STD-PKG-030'

    def S(desc, steps, setup=None, also=()):
        g.vector(C, desc, steps, setup=list(setup if setup is not None else SETUP + FEATURE + install(A1, 1, FB)),
                 prototype=False, also=also)

    S('an additive class change is applied by the merge of the upgrade',
      [stage(A11, 2, FB, check=True, strip=('lock', 'categories'))] + approve(2)
      + [buks(FB), commit([create_gadget(colour='red', name='x')], FB), read(X1, FB)], also=('STD-CLS-050',))
    S('a class change that needs a lens is shipped with one, and stored data is read through it',
      [dict(commit([create_gadget()], FB), check=False), stage(A2, 2, FB, check=True, strip=('lock', 'categories'))]
      + approve(2) + [read(X1, FB), read(X1, FB, schema_version=1),
                      commit([create_gadget(X2, 'y', title='y')], FB)], also=('STD-CLS-061',))
    nolens = arch(man('2.0.0'), [it('classes/gadget', 'class', G2R), view()])
    S('a class change without the lens it needs refuses the staging',
      [stage(nolens, 2, FB, error='PKG.VALIDATION_FAILED', details=True), buks(FB),
       op('class_at', branch=FB, **{'class': 'Gadget'})], also=('STD-CLS-050',))
    GW = gcls(fields=[field('name', 'text', True), field('weight', 'decimal')])
    GWI = gcls(fields=[field('name', 'text', True), field('weight', 'integer')], schema_version=2)
    floor = obj('lenses/gadget-2', LENS, 'Lens', 'gadget-2', {
        'class': 'Gadget', 'from': 1, 'to': 2, 'ops': [{'op': 'convert', 'field': 'weight', 'from_type': 'decimal',
                                                       'to_type': 'integer', 'forward_expr': 'floor(params.weight)',
                                                       'backward_expr': 'params.weight * 1.0'}]})
    S('a lens that is not total refuses the staging',
      [stage(arch(man('2.0.0'), [it('classes/gadget', 'class', GWI), floor, MIGRATION]), 2, FB,
             error='PKG.VALIDATION_FAILED', details=True)],
      SETUP + FEATURE + install(arch(its=[it('classes/gadget', 'class', GW)]), 1, FB), also=('STD-CLS-062',))
    S('an asset the new version no longer ships is ended; seed data stays',
      install(arch(man('1.1.0'), [it('classes/gadget', 'class', G1), seed()]), 2, FB)
      + [read(VIEW, FB, error='QRY.NOT_FOUND_AT_TIME'), read(SEED1, FB),
         dict(info(FB), strip=('lock', 'history', 'namespaces', 'dependencies'))])
    S('a changed asset is updated with the fields the publisher changed',
      [dict(read(VIEW, FB, label='w'), check=False),
       dict(commit([{'op': 'update', 'object_id': VIEW, 'base': {'$ref': 'w/version_hash'},
                     'body': {'layout': {'columns': ['name', 'colour']}}}], FB), check=False)]
      + install(arch(man('1.1.0'), [it('classes/gadget', 'class', G1), view('Every gadget'), seed()]), 2, FB)
      + [read(VIEW, FB)])
    local = {'op': 'update', 'object_id': SEED1, 'base': {'$ref': 'r/version_hash'}, 'body': {'name': 'Uno'}}
    S('an overlay keeps its override of an object an upgrade changes and sees the upstream change',
      [op('create_branch', name='overlay/eu', **{'from': 'main', 'parent_line': {'branch': 'main', 'mode': 'live'}}),
       dict(read(SEED1, 'overlay/eu', label='r'), check=False), dict(commit([local], 'overlay/eu'), check=False)]
      + install(arch(man('1.1.0'), [it('classes/gadget', 'class', G2), view(), seed('First')]), 2, v='v2', previous=A1)
      + [read(SEED1), read(SEED1, 'overlay/eu'), op('upstream_changes', branch='overlay/eu'), buks('overlay/eu')],
      SETUP + install(A1, 1), also=('STD-VER-082',))
    S('the upgrade of a Buk that others depend on must suit them',
      [stage(arch(man('2.0.0'), [it('classes/gadget', 'class', G1)]), 3, FB, error='PKG.RESOLUTION_FAILED',
             details=True)], SETUP + FEATURE + install(A1, 1, FB) + install(W1, 2, FB), also=('STD-PKG-012',))


def rollback(g):
    C = 'STD-PKG-031'

    def S(desc, steps, setup=None, also=()):
        g.vector(C, desc, steps, setup=list(setup if setup is not None else SETUP + FEATURE + install(A1, 1, FB)),
                 prototype=False, also=also)

    rev = lambda cs, error=None, **kw: dict(op('revert', None, error, change_set=u(cs)), **kw)  # noqa: E731
    S('the revert of the change set of an upgrade returns the earlier version in one commit',
      install(A11, 2, FB) + [rev(2), dict(buks(FB), strip=('lock',))], also=('STD-VER-070',))
    S('data written under the new schema is retained and read through the lenses',
      install(A2, 2, FB) + [dict(commit([create_gadget(title='x')], FB), check=False), dict(rev(2), check=False),
                            read(X1, FB), read(X1, FB, schema_version=1), op('class_at', branch=FB, **{'class': 'Gadget'})],
      also=('STD-CLS-061',))
    S('after the revert of an installation the classes of the Buk are not usable and its data stays readable',
      [dict(commit([create_gadget()], FB), check=False), rev(1), buks(FB), read(VIEW, FB, error='QRY.NOT_FOUND_AT_TIME'),
       read(X1, FB), commit([create_gadget(X2, 'y')], FB, error='PKG.NOT_INSTALLED')])
    oneway = arch(man('2.0.0'), items(G2R, ONE_WAY, MIGRATION, seeds=False))
    S('an upgrade with a one-way lens says so in its plan and is not reverted',
      [stage(oneway, 2, FB, check=True, strip=('lock', 'categories'))] + approve(2)
      + [dict(rev(2, 'MODEL.LENS_REQUIRED'), details=True), dict(buks(FB), strip=('lock', 'history'))])
    S('a reverted version is installed again',
      install(A11, 2, FB) + [dict(rev(2), check=False),
                             stage(A11, 3, FB, check=True, strip=('lock', 'categories'), loader='loader/gadgets-again')]
      + approve(3) + [dict(buks(FB), strip=('lock',))])
    S('an earlier version installed after a revert leaves the class at its schema version',
      install(A2, 2, FB) + [dict(rev(2), check=False),
                            stage(arch(man('1.0.1'), items()), 3, FB, check=True, strip=('lock', 'categories'))]
      + approve(3) + [dict(buks(FB), strip=('lock', 'history')), op('class_at', branch=FB, **{'class': 'Gadget'}),
                      commit([create_gadget(title='x')], FB), read(X1, FB, schema_version=1)], also=('STD-CLS-061',))
    S('the revert of a removal makes the Buk usable again',
      [dict(op('buk_remove', buk=NS, target=FB, change_set=u(2), principal=MAKER), check=False)] + approve(2)
      + [commit([create_gadget()], FB, error='PKG.NOT_INSTALLED'), dict(rev(2), check=False),
         commit([create_gadget()], FB), read(VIEW, FB)], also=('STD-PKG-040',))


def genesis(g):
    C = 'STD-PKG-032'
    GA = arch(man(genesis=True))
    GB = arch(man('1.1.0', genesis=True), items(G2))

    def S(desc, steps, setup=SETUP, also=()):
        g.vector(C, desc, steps, setup=list(setup), prototype=False, also=also)

    boot = lambda a, error=None, **kw: dict(op('buk_bootstrap', None, error, archive=a), **kw)  # noqa: E731
    S('bootstrap installs an embedded Buk on main with its record', [boot(GA), buks(), read(SEED1)])
    S('bootstrap is idempotent', [dict(boot(GA), check=False), dict(op('branch_info', 'b', None, branch='main'), check=False),
                                 boot(GA), dict(op('branch_info', branch='main'), same_as='b')])
    S('another version of an installed Buk is not installed by bootstrap',
      [dict(boot(GA), check=False), boot(GB, 'TXN.ALREADY_EXISTS', details=True)])
    S('an embedded Buk is signed by a publisher the VAE trusts',
      [boot(arch(man(genesis=True), sign=False), 'PKG.SIGNATURE_INVALID', details=True)])
    S('a genesis Buk is upgraded as any other Buk: verified, staged, approved and merged',
      [dict(boot(GA), check=False), dict(verify(GB, previous=GA), check=False),
       stage(GB, 1, check=True, strip=('lock', 'categories'))] + approve(1) + [dict(buks(), strip=('lock',))],
      also=('STD-PKG-030', 'STD-PKG-051'))
    S('a genesis Buk does not reach main unverified after bootstrap',
      [dict(boot(GA), check=False), stage(GB, 1, error='PKG.NOT_VERIFIED', details=True, records=())],
      also=('STD-PKG-051',))


def removal(g):
    C = 'STD-PKG-040'
    rm = lambda cs, buk=NS, error=None, **kw: dict(  # noqa: E731
        op('buk_remove', None, error, buk=buk, target=FB, change_set=u(cs), principal=MAKER), **kw)

    def S(desc, steps, setup=None, also=()):
        g.vector(C, desc, steps, setup=list(setup if setup is not None else SETUP + FEATURE + install(A1, 1, FB)),
                 prototype=False, also=also)

    S('removal ends the assets of a Buk and keeps its classes and data readable',
      [dict(commit([create_gadget()], FB), check=False), dict(rm(2), check=False)] + approve(2, check=True)
      + [dict(buks(FB), strip=('lock',)), read(VIEW, FB, error='QRY.NOT_FOUND_AT_TIME'), read(X1, FB), read(SEED1, FB),
         op('list_objects', branch=FB, **{'class': 'Gadget'})])
    S('the data of a removed Buk is read-only',
      [dict(commit([create_gadget()], FB, label='c'), check=False), dict(rm(2), check=False)] + approve(2)
      + [commit([create_gadget(X2, 'y')], FB, error='PKG.NOT_INSTALLED', details=True),
         commit([{'op': 'update', 'object_id': X1, 'base': {'$ref': 'c/versions/' + X1}, 'body': {'name': 'z'}}], FB,
                error='PKG.NOT_INSTALLED')])
    S('the ports of a removed Buk are not called',
      [dict(op('buk_configure', branch=FB, buk=NS, values={'region': 'EU'}), check=False), dict(rm(2), check=False)]
      + approve(2) + [call(SEED1, 'Two', FB, error='PKG.NOT_INSTALLED', details=True)],
      SETUP + FEATURE + install(PORTS, 1, FB))
    S('nothing of the target changes before the merge of the removal',
      [rm(2, strip=('plan',)), read(VIEW, FB), commit([create_gadget()], FB)])
    S('a Buk that an installed Buk depends on is not removed',
      [rm(3, error='PKG.DEPENDENTS_EXIST', details=True), buks(FB)],
      SETUP + FEATURE + install(A1, 1, FB) + install(W1, 2, FB), also=('STD-PKG-012',))
    S('a Buk is removed after its dependents',
      [dict(rm(3, 'acme.widgets'), check=False)] + approve(3) + [dict(rm(4), check=False)] + approve(4)
      + [dict(buks(FB), strip=('lock', 'history', 'namespaces', 'dependencies'))],
      SETUP + FEATURE + install(A1, 1, FB) + install(W1, 2, FB))
    S('a Buk that is not installed is not removed', [rm(2, 'acme.widgets', error='IAM.NOT_FOUND')])
    S('a removed Buk is installed again and its classes are usable',
      [DAY2, dict(rm(2), check=False)] + approve(2)
      + [DAY3, stage(A1, 3, FB, check=True, strip=('lock', 'categories'), loader='loader/gadgets-again')] + approve(3)
      + [dict(buks(FB), strip=('lock',)), commit([create_gadget()], FB), read(VIEW, FB)])


def deprecation(g):
    C = 'STD-PKG-041'
    dep = lambda n, error=None, **kw: dict(op('buk_deprecate', None, error, notice=n), **kw)  # noqa: E731

    def S(desc, steps, setup=None, also=()):
        g.vector(C, desc, steps, setup=list(setup if setup is not None else SETUP + FEATURE + install(A1, 1, FB)),
                 prototype=False, also=also)

    S('a notice is shown with the installed versions in its range',
      [dep(notice()), dict(buks(FB), strip=('lock', 'history', 'classes', 'namespaces', 'dependencies'))])
    S('a notice is shown in the plan of a version in its range and does not block the installation',
      [dict(dep(notice()), check=False), stage(A1, 1, FB, check=True, strip=('lock', 'categories'))] + approve(1)
      + [dict(buks(FB), strip=('lock', 'history', 'classes', 'namespaces', 'dependencies'))], SETUP + FEATURE)
    S('a version outside the range has no warning',
      [dict(dep(notice()), check=False)] + install(A11, 2, FB)
      + [dict(buks(FB), strip=('lock', 'history', 'classes', 'namespaces', 'dependencies'))])
    S('a notice is signed by the publisher',
      [dep(notice(seed_=OTHER_SEED), 'PKG.SIGNATURE_INVALID', details=True)])
    S('a notice of another publisher for an installed Buk is refused',
      [dict(op('buk_trust', did=DID2), check=False),
       dep(notice(seed_=OTHER_SEED, publisher=PUB2, key=PUB2 + '#k1'), 'PKG.SIGNATURE_INVALID', details=True)])
    S('a later notice for the same range replaces the earlier one',
      [dict(dep(notice()), check=False), dep(notice(message='Upgrade to 2.0', end='2027-06-30')),
       dict(buks(FB), strip=('lock', 'history', 'classes', 'namespaces', 'dependencies'))])
    S('a notice has a range, a message and an end-of-support date',
      [dep({k: v for k, v in notice().items() if k != 'end_of_support'}, 'MODEL.DECLARATION_INCOMPLETE')])


def verification(g):
    C = 'STD-PKG-050'

    def S(desc, steps, setup=SETUP, also=()):
        g.vector(C, desc, steps, setup=list(setup), prototype=False, also=also)

    S('a Buk that passes every check is verified, with a signed record', [verify(A1)])
    failing = arch(its=[it('classes/gadget', 'class', G1), scenario('MODEL.REQUIRED_MISSING')])
    S('a failing scenario is listed and the status is not verified', [verify(failing)])
    less = arch(man(capabilities=['read']), [it('classes/gadget', 'class', GP), LOGIC_ITEM])
    S('a Buk that requests fewer capabilities than its logic declares is not verified', [verify(less)])
    bare = gcls(fields=[{'name': 'name', 'type': 'text', 'required': True, 'label': 'name', 'description': ''}])
    S('a field without a description fails the documentation check',
      [verify(arch(its=[it('classes/gadget', 'class', bare)]))])
    nolens = arch(man('2.0.0'), [it('classes/gadget', 'class', G2R), view()])
    S('a class change without its lens fails the lens check against the previous version',
      [verify(nolens, previous=A1)], also=('STD-PKG-030',))
    S('an upgrade with its lens is verified over the previous version', [verify(A2, previous=A1)])
    S('a dependency that is not given fails the dependency check and the later checks do not run', [verify(W1)])
    S('a Buk is verified with its dependencies', [verify(W1, deps=[A1])])
    S('verifying the same archive again gives the same record',
      [verify(A1, 'a'), dict(verify(A1), same_as='a'), {'op': 'set_now', 'input': {'now': '2026-06-01T00:00:00.000000Z'}},
       dict(verify(A1), same_as='a')])
    bad = copy.deepcopy(A1)
    bad['content']['seeds/one']['body']['name'] = 'Two'
    S('an archive that is not sound fails the archive check alone', [verify(bad)])
    S('an archive of an unknown publisher fails the signature check', [verify(A1)], SETUP[:2])
    S('the signature check uses the DID documents given with the operation',
      [verify(A1, publishers=[DID])], SETUP[:2])
    broken = _LG['body'].copy()
    broken['source'] = {'functions': {'rename': fn([{'do': 'emit.event', 'args': {'type': '"Renamed"', 'subject': 'self_id',
                                                                              'payload': {}}}], ['name'])}}
    S('a logic asset that does not pass its own verification fails the logic check',
      [verify(arch(man(capabilities=['commit', 'read']),
                   [it('classes/gadget', 'class', GP), obj('logic/gadgets', LOGIC, 'Logic', _LG['slug'], broken)]))],
      also=('STD-CTX-023',))


def protected(g):
    C = 'STD-PKG-051'

    def S(desc, steps, setup=SETUP, also=()):
        g.vector(C, desc, steps, setup=list(setup), prototype=False, also=also)

    S('a Buk is not installed on main without a verification record',
      [stage(A1, 1, error='PKG.NOT_VERIFIED', details=True, records=()), buks()])
    failing = arch(its=[it('classes/gadget', 'class', G1), scenario('MODEL.REQUIRED_MISSING')])
    S('a record with the status not verified does not admit a Buk',
      [dict(verify(failing), check=False), stage(failing, 1, error='PKG.NOT_VERIFIED', details=True)])
    S('the record is for the root of the archive',
      [dict(verify(A11), check=False), stage(A1, 1, error='PKG.NOT_VERIFIED', details=True)])

    def signed(a, seed_='33' * 32, who=VERIFIER):
        from bpa.store import Store
        s = Store()
        s.load_genesis([])
        s.buk_trust({'did': DID})
        rec = s.buk_verify({'archive': a})
        # the vectors of 1.0-rc11 carry the record of that release (superseded or unchanged in 1.0-rc12)
        body = {k: v for k, v in rec.items() if k not in ('signature', 'record_id', 'previous_root',
                                                          'dependency_roots')}
        body['verified_by'] = who
        rid = content_id('ubos.chunk.v1', {'buk_verification': body})
        return dict(body, record_id=rid, signature=crypto.sign(seed_, rid, who, who + '#k1', 'notary'))

    S('a record signed by a verifier the VAE does not trust does not admit a Buk',
      [stage(A1, 1, error='PKG.NOT_VERIFIED', details=True, records=(), verifications=[signed(A1)])])
    S('a record of a trusted verifier admits a Buk',
      [op('buk_trust', did=VERIFIER_DID, role='verifier'),
       stage(A1, 1, records=(), verifications=[signed(A1)])] + approve(1) + [dict(buks(), strip=('lock', 'history'))])
    S('every dependency installed with a Buk on main is verified',
      [dict(verify(W1, deps=[A1]), check=False),
       stage(W1, 1, error='PKG.NOT_VERIFIED', details=True, **{'with': [A1]})])
    S('a release branch admits verified Buks only',
      [op('create_branch', name='release/2026-03', **{'from': 'main'}),
       stage(A1, 1, 'release/2026-03', error='PKG.NOT_VERIFIED', details=True)])
    S('on a working branch a signed Buk is installed without a record',
      FEATURE + install(A1, 1, FB) + [dict(buks(FB), strip=('lock', 'history'))])
    S('an installation does not reach main by the merge of a working branch',
      FEATURE + install(A1, 1, FB)
      + [dict(op('merge', None, 'PKG.NOT_VERIFIED', source=FB, target='main'), details=True),
         dict(op('change_set', action='open', id=u(2), source=FB, target='main', title='Gadgets', principal=MAKER),
              check=False),
         op('change_set', None, 'PKG.NOT_VERIFIED', action='submit', id=u(2), principal=MAKER), buks()],
      also=('STD-VER-021',))


def cases(g):
    manifests(g)
    archives(g)
    content(g)
    provenance(g)
    ranges(g)
    resolution(g)
    conflicts(g)
    installation(g)
    plans(g)
    permissions(g)
    namespaces(g)
    configuration(g)
    upgrades(g)
    rollback(g)
    genesis(g)
    removal(g)
    deprecation(g)
    verification(g)
    protected(g)

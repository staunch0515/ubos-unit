"""Buk packages (STD-PKG-*, BPA 1.0-rc11, PH-2 step 7a, DEC-107): the manifest and the
content-addressed archive, version ranges, deterministic resolution with a lock, the
installation through a loader branch and a governed change set, upgrades with class changes
and lenses, rollback, removal, deprecation notices and verification records."""
import copy
import hashlib
import re

from .canon import content_id
from . import BpaError
from . import crypto

FORMAT = 'ubos.buk.v1'
VERIFIER = '1.0.0'
ABI = '1.0'
KINDS = ('class', 'object', 'seed', 'migration', 'scenario',
         'value_type', 'opening_entry')       # 1.0-rc12 (findings FG-4, open point of 7a)
RECORD = 'BukInstallation'
NAME = re.compile(r'\A[a-z][a-z0-9-]{0,62}(\.[a-z][a-z0-9-]{0,62}){0,7}\Z')
PATH = re.compile(r'\A[a-z0-9][A-Za-z0-9._-]{0,63}(/[A-Za-z0-9][A-Za-z0-9._-]{0,63}){0,7}\Z')
SEMVER = re.compile(r'\A(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)'
                    r'(?:-((?:0|[1-9]\d*|\d*[A-Za-z-][0-9A-Za-z-]*)(?:\.(?:0|[1-9]\d*|\d*[A-Za-z-][0-9A-Za-z-]*))*))?'
                    r'(?:\+([0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*))?\Z')
PARTIAL = re.compile(r'\A(0|[1-9]\d*)(?:\.(0|[1-9]\d*))?(?:\.(0|[1-9]\d*))?(?:-([0-9A-Za-z.-]+))?'
                     r'(?:\+[0-9A-Za-z.-]+)?\Z')
MANIFEST = ('name', 'publisher', 'version', 'abi', 'namespaces', 'dependencies', 'capabilities', 'configuration',
            'licence', 'description', 'genesis')
PERMISSIONS = {'install': 'buk.install', 'upgrade': 'buk.upgrade', 'remove': 'buk.remove'}
PROTECTED_LINES = ('main', 'release')
CATEGORIES = ('classes', 'extensions', 'sheets', 'logic', 'views', 'seeds', 'subscriptions', 'schedules',
              'connectors', 'other', 'configuration')
SHEET_CLASSES = ('GovernanceSheet', 'PropertyDecl', 'DecisionTable', 'RuleAttachment', 'RuleTest')
ASSET_ROOTS = ('LogicAsset', 'ViewAsset', 'ConfigAsset')
SCENARIO_STEPS = ('commit', 'call', 'read')
# 1.0-rc13 (finding LV-18): steps that decide, reject and reassign a pending change
SCENARIO_DECISIONS = ('approve', 'reject', 'reassign')
# 1.0-rc12 (finding LV-1): a scenario with a clock runs in an isolated sandbox and may move the clock
SCENARIO_MEMBERS = ('name', 'configuration', 'steps', 'clock')
STEP_MEMBERS = {'commit': ('changes',), 'call': ('target', 'port', 'params', 'defer'), 'read': ('object', 'asof'),
                'advance': ('to',), 'approve': ('pending_change', 'comment'), 'reject': ('pending_change', 'comment'),
                'reassign': ('pending_change', 'to', 'comment')}
STEP_COMMON = ('do', 'label', 'as', 'role', 'expect', 'error')
INSTANT = re.compile(r'\A\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}\.\d{6}Z\Z')


def _scenario_check(c, bad):
    steps = c.get('steps')
    clock = c.get('clock')
    kinds = SCENARIO_STEPS + SCENARIO_DECISIONS + (('advance',) if clock is not None else ())
    if not isinstance(c.get('name'), str) or not isinstance(steps, list) or not steps \
            or any(not isinstance(s, dict) or s.get('do') not in kinds for s in steps):
        raise bad('a scenario is {name, steps} of commit, call and read steps')
    if clock is None and not any(k in s for s in steps for k in ('label', 'as', 'role', 'defer')) \
            and all(s['do'] in SCENARIO_STEPS for s in steps) and all(k in SCENARIO_MEMBERS for k in c):
        return      # the scenarios of 1.0-rc11
    if any(k not in SCENARIO_MEMBERS for k in c):
        raise bad('unknown member of a scenario')
    if clock is not None and (not isinstance(clock, str) or not INSTANT.match(clock)):
        raise bad('the clock of a scenario is an instant')
    labels, at = set(), clock
    for s in steps:
        if any(k not in STEP_COMMON + STEP_MEMBERS[s['do']] for k in s):
            raise bad('unknown member of a scenario step')
        lb = s.get('label')
        if lb is not None and (not isinstance(lb, str) or not re.match(r'\A[a-z][a-z0-9_]*\Z', lb) or lb in labels):
            raise bad('the label of a step is a name used once in the scenario')
        labels.add(lb)
        if 'as' in s and (not isinstance(s['as'], str) or not s['as'].startswith('did:')):
            raise bad('the principal of a step is a DID')
        # 1.0-rc13 (DEC-119, finding LV-18): the role of the principal of a step; a call that
        # defers; the decisions on a pending change
        if 'role' in s and (not isinstance(s['role'], str) or not s['role'] or 'as' not in s):
            raise bad('the role of a step is a text and belongs to the principal the step names')
        if 'defer' in s and not isinstance(s['defer'], bool):
            raise bad('defer is a boolean')
        if clock is None and (s.get('defer') or s['do'] in SCENARIO_DECISIONS):
            # a pending change outlives a sandbox branch of the target: such a scenario is isolated
            raise bad('a scenario that defers or decides a pending change states a clock')
        if s['do'] in SCENARIO_DECISIONS:
            pc = s.get('pending_change')
            if 'as' not in s or not (isinstance(pc, str) or (isinstance(pc, dict) and set(pc) == {'$step'})):
                raise bad('a decision step names the pending change and the principal who decides')
            if s['do'] == 'reassign' and not (isinstance(s.get('to'), str) and s['to'].startswith('did:')):
                raise bad('a reassign step names the new approver')
            if 'comment' in s and not isinstance(s['comment'], str):
                raise bad('the comment of a decision is a text')
        if s['do'] == 'advance':
            if not isinstance(s.get('to'), str) or not INSTANT.match(s['to']) or s['to'] <= at \
                    or any(k in s for k in ('label', 'as', 'role', 'expect', 'error')):
                raise bad('an advance step names a later instant')
            at = s['to']


def _scenario_refs(value, results):
    """Replace `{$step: "label/pointer"}` by the member of the result of the labelled step."""
    if isinstance(value, dict):
        if set(value) == {'$step'} and isinstance(value['$step'], str):
            label, _, ptr = value['$step'].partition('/')
            if label not in results:
                raise BpaError('MODEL.INVALID_VALUE', {'reason': 'a reference names an earlier labelled step',
                                                       'label': label})
            cur = results[label]
            for part in [x for x in ptr.split('/') if x]:
                if isinstance(cur, list) and part.isdigit() and int(part) < len(cur):
                    cur = cur[int(part)]
                elif isinstance(cur, dict) and part in cur:
                    cur = cur[part]
                else:
                    raise BpaError('MODEL.INVALID_VALUE', {'reason': 'a reference names a member of the result',
                                                           'label': label, 'pointer': ptr})
            return copy.deepcopy(cur)
        return {k: _scenario_refs(v, results) for k, v in value.items()}
    if isinstance(value, list):
        return [_scenario_refs(v, results) for v in value]
    return value


def _bad(code_, **details):
    return BpaError(code_, details)


# ---- versions and ranges (STD-PKG-010) ----

def parse_version(text):
    m = SEMVER.match(text) if isinstance(text, str) else None
    if not m:
        raise BpaError('MODEL.INVALID_VALUE', 'a version is MAJOR.MINOR.PATCH of Semantic Versioning 2.0.0')
    pre = tuple((0, int(p), '') if p.isdigit() else (1, 0, p) for p in m.group(4).split('.')) if m.group(4) else ()
    return (int(m.group(1)), int(m.group(2)), int(m.group(3)), pre)


def _key(v):
    """Precedence: a version without a pre-release follows its pre-releases."""
    return (v[0], v[1], v[2], 1 if not v[3] else 0, v[3])


def _partial(text, two=False):
    m = PARTIAL.match(text)
    if not m or (m.group(4) and m.group(3) is None):
        raise BpaError('MODEL.INVALID_VALUE', 'not a version in a range: %s' % text)
    parts = [m.group(1), m.group(2), m.group(3)]
    n = sum(p is not None for p in parts)
    pre = ()
    if m.group(4):
        pre = parse_version('0.0.0-' + m.group(4))[3]
    return [int(p) if p is not None else 0 for p in parts], n, pre


def parse_range(text):
    """A range is a list of comparators that all hold: [(op, version, names_prerelease)]."""
    if not isinstance(text, str) or not text.strip():
        raise BpaError('MODEL.INVALID_VALUE', 'a range is text')
    out = []
    for tok in text.split():
        if tok == '*':
            out.append(('>=', (0, 0, 0, ()), False))
            continue
        m = re.match(r'\A(\^|~|>=|<=|>|<|=)?(.+)\Z', tok)
        op, (v, n, pre) = m.group(1) or '=', _partial(m.group(2))
        lo = (v[0], v[1], v[2], pre)
        if op == '^':
            if v[0] > 0 or n == 1:
                hi = (v[0] + 1, 0, 0)
            elif v[1] > 0 or n == 2:
                hi = (0, v[1] + 1, 0)
            else:
                hi = (0, 0, v[2] + 1)
            out += [('>=', lo, bool(pre)), ('<', hi + ((),), False)]
        elif op == '~':
            hi = (v[0] + 1, 0, 0) if n == 1 else (v[0], v[1] + 1, 0)
            out += [('>=', lo, bool(pre)), ('<', hi + ((),), False)]
        else:
            if n != 3:
                raise BpaError('MODEL.INVALID_VALUE', 'a comparator names a full version: %s' % tok)
            out.append((op, lo, bool(pre)))
    return out


def satisfies(version, rng):
    v = parse_version(version) if isinstance(version, str) else version
    comps = parse_range(rng) if isinstance(rng, str) else rng
    if v[3] and not any(named and c[:3] == v[:3] for _, c, named in comps):
        return False        # a pre-release matches only a range that names one of its version
    k = _key(v)
    for op, c, _ in comps:
        ck = _key(c)
        if op == '<' and not c[3] and not v[3]:
            ck = (c[0], c[1], c[2], 0, ())
        ok = {'>=': k >= _key(c), '>': k > _key(c), '<': k < ck, '<=': k <= _key(c), '=': k == _key(c)}[op]
        if not ok:
            return False
    return True


def select(i):
    """`buk_range {range, versions}`: the versions of the list the range admits, in descending
    precedence, and the one selected (the highest)."""
    comps = parse_range(i.get('range'))
    versions = i.get('versions')
    if not isinstance(versions, list):
        raise BpaError('MODEL.INVALID_VALUE', 'versions is a list')
    ok = sorted((v for v in versions if satisfies(v, comps)), key=lambda v: _key(parse_version(v)), reverse=True)
    return {'matching': ok, 'selected': ok[0] if ok else None}


def abi_compatible(rng, abi=ABI):
    """The ABI range of a manifest is a range over MAJOR.MINOR."""
    comps = parse_range(rng)
    m = re.match(r'\A(\d+)\.(\d+)\Z', abi)
    return satisfies((int(m.group(1)), int(m.group(2)), 0, ()), comps)


# ---- the manifest (STD-PKG-001) ----

def check_manifest(m):
    def bad(reason, member=None):
        return _bad('PKG.MANIFEST_INVALID', reason=reason, **({'member': member} if member else {}))
    if not isinstance(m, dict):
        raise bad('a manifest is a map')
    unknown = sorted(k for k in m if k not in MANIFEST)
    if unknown:
        raise bad('unknown member', unknown[0])
    for k in ('name', 'publisher', 'version', 'abi', 'namespaces', 'licence', 'description'):
        if m.get(k) in (None, '', []):
            raise bad('a manifest states its %s' % k, k)
    if not isinstance(m['name'], str) or not NAME.match(m['name']):
        raise bad('the name is lowercase labels joined by dots', 'name')
    if not isinstance(m['publisher'], str) or not m['publisher'].startswith('did:'):
        raise bad('the publisher is a DID', 'publisher')
    try:
        parse_version(m['version'])
        parse_range(m['abi'])
    except BpaError:
        raise bad('the version is a semantic version and abi a range', 'version')
    from .values import GRAMMARS
    ns = m['namespaces']
    if not isinstance(ns, list) or any(not isinstance(n, str) or not GRAMMARS['namespace'].match(n) for n in ns) \
            or len(set(ns)) != len(ns):
        raise bad('namespaces is a list of distinct namespaces', 'namespaces')
    deps = m.get('dependencies') or []
    if not isinstance(deps, list):
        raise bad('dependencies is a list', 'dependencies')
    seen = set()
    for d in deps:
        if not isinstance(d, dict) or set(d) != {'name', 'range'} or not isinstance(d['name'], str) \
                or not NAME.match(d['name']) or d['name'] in seen or d['name'] == m['name']:
            raise bad('a dependency is {name, range}, each name once', 'dependencies')
        seen.add(d['name'])
        try:
            parse_range(d['range'])
        except BpaError:
            raise bad('the range of a dependency is a version range', 'dependencies')
    caps = m.get('capabilities') or []
    if not isinstance(caps, list) or any(not isinstance(c, str) or not c for c in caps):
        raise bad('capabilities is a list of names', 'capabilities')
    conf = m.get('configuration') or []
    names = set()
    for c in conf if isinstance(conf, list) else [None]:
        if not isinstance(c, dict) or not isinstance(c.get('name'), str) or not isinstance(c.get('type'), str) \
                or not isinstance(c.get('description'), str) or c['name'] in names \
                or any(k not in ('name', 'type', 'description', 'required', 'constraints', 'classes') for k in c):
            raise bad('a configuration entry is {name, type, description, required, constraints, classes}',
                      'configuration')
        names.add(c['name'])
    if not isinstance(m['licence'], str) or not isinstance(m['description'], str):
        raise bad('licence and description are text', 'licence')
    if m.get('genesis') not in (None, True, False):
        raise bad('genesis is a boolean', 'genesis')
    out = {k: m[k] for k in MANIFEST if m.get(k) is not None}
    out['dependencies'] = sorted(deps, key=lambda d: d['name'])
    out['capabilities'] = sorted(set(caps))
    out['namespaces'] = sorted(ns)
    out['configuration'] = sorted(conf, key=lambda c: c['name'])
    return out


def in_namespaces(ns, owned):
    return any(ns == o or ns.startswith(o + '.') for o in owned)


# ---- the archive (STD-PKG-002, -003) ----

class _archive_types:
    """The value types an archive ships are known to the class declarations it ships."""

    def __init__(self, contents):
        self.types = {c['name']: c for k, c in contents if k == 'value_type' and isinstance(c, dict)
                      and isinstance(c.get('name'), str)}

    def __enter__(self):
        from . import classes as cl
        self.before = cl.CUSTOM_TYPES
        cl.CUSTOM_TYPES = dict(self.before, **self.types)

    def __exit__(self, *exc):
        from . import classes as cl
        cl.CUSTOM_TYPES = self.before


def _item_check(path, kind, c, manifest):
    def bad(reason):
        return _bad('PKG.ARCHIVE_INVALID', path=path, reason=reason)
    if not isinstance(c, dict):
        raise bad('the content of an item is a map')
    if kind == 'class':
        from .classes import check_decl
        try:
            check_decl(c)
        except BpaError as e:
            raise _bad('PKG.ARCHIVE_INVALID', path=path, reason='class declaration', code=e.code)
        if not in_namespaces(c.get('namespace', ''), manifest['namespaces']):
            raise _bad('PKG.NAMESPACE_VIOLATION', path=path, namespace=c.get('namespace'),
                       reason='the namespace of the class is not one of the Buk')
    elif kind in ('object', 'seed'):
        from .values import GRAMMARS
        if not isinstance(c.get('object_id'), str) or not GRAMMARS['uuid'].match(c['object_id']) \
                or not isinstance(c.get('class'), str) or not isinstance(c.get('slug'), str) \
                or not isinstance(c.get('body'), dict):
            raise bad('an object item is {object_id, class, slug, body}')
        extra = ('valid', 'branch_kinds') if kind == 'seed' else ('valid',)
        if any(k not in ('object_id', 'class', 'slug', 'body') + extra for k in c):
            raise bad('unknown member of an object item')
        if kind == 'seed':
            v, bk = c.get('valid'), c.get('branch_kinds')
            if not isinstance(v, dict) or not isinstance(v.get('from'), str) or any(k not in ('from', 'to') for k in v):
                raise bad('a seed declares its valid time {from, to}')
            from .store import MERGE_TARGETS
            if not isinstance(bk, list) or not bk or any(k not in MERGE_TARGETS for k in bk):
                raise bad('a seed declares the branch kinds it is installed on')
    elif kind == 'value_type':
        from .lang import check_value_type
        try:
            check_value_type(c)
        except BpaError as e:
            raise _bad('PKG.ARCHIVE_INVALID', path=path, reason='value type declaration', code=e.code)
    elif kind == 'opening_entry':
        from .values import GRAMMARS
        from .store import MERGE_TARGETS
        bk = c.get('branch_kinds')
        if not isinstance(c.get('entry_id'), str) or not GRAMMARS['uuid'].match(c['entry_id']) \
                or not isinstance(c.get('class'), str) or not isinstance(c.get('ledger_key'), dict) \
                or not isinstance(c.get('body'), dict) \
                or not isinstance(c.get('valid_at'), str) \
                or any(k not in ('entry_id', 'class', 'ledger_key', 'body', 'valid_at', 'branch_kinds') for k in c):
            raise bad('an opening entry is {entry_id, class, ledger_key, body, valid_at, branch_kinds}')
        if not isinstance(bk, list) or not bk or any(k not in MERGE_TARGETS for k in bk):
            raise bad('an opening entry declares the branch kinds it is appended on')
    elif kind == 'migration':
        if not isinstance(c.get('class'), str) or not isinstance(c.get('from'), int) or c.get('to') != c['from'] + 1 \
                or any(k not in ('class', 'from', 'to', 'lens') for k in c):
            raise bad('a migration is {class, from, to, lens} for one schema version step')
    else:
        _scenario_check(c, bad)


def pack(i):
    """`buk_pack {manifest, items}`: the canonical archive of a Buk, unsigned."""
    manifest = check_manifest(i.get('manifest'))
    items = i.get('items')
    if not isinstance(items, list):
        raise _bad('PKG.ARCHIVE_INVALID', reason='items is a list')
    index, content = [], {}
    with _archive_types([(it.get('kind'), it.get('content')) for it in items if isinstance(it, dict)]):
        _pack_items(items, manifest, index, content)
    return _pack_finish(manifest, index, content)


def _pack_items(items, manifest, index, content):
    for it in items:
        if not isinstance(it, dict) or not isinstance(it.get('path'), str) or not PATH.match(it['path']):
            raise _bad('PKG.ARCHIVE_INVALID', reason='an item has a path', path=it.get('path') if isinstance(it, dict)
                       else None)
        if it['path'] in content:
            raise _bad('PKG.ARCHIVE_INVALID', path=it['path'], reason='a path names one item')
        if it.get('kind') not in KINDS:
            raise _bad('PKG.ARCHIVE_INVALID', path=it['path'], reason='unknown kind of item')
        _item_check(it['path'], it['kind'], it.get('content'), manifest)
        content[it['path']] = copy.deepcopy(it['content'])
        index.append({'path': it['path'], 'kind': it['kind'], 'content_id': content_id('ubos.chunk.v1', it['content'])})


def _pack_finish(manifest, index, content):
    index.sort(key=lambda x: x['path'])
    ids = [content[x['path']]['object_id'] for x in index if x['kind'] in ('object', 'seed')] + \
          [content[x['path']]['entry_id'] for x in index if x['kind'] == 'opening_entry']
    if len(set(ids)) != len(ids):
        raise _bad('PKG.ARCHIVE_INVALID', reason='an object identifier names one item')
    lens = {x['path'] for x in index if x['kind'] == 'object' and content[x['path']]['class'] == 'Lens'}
    for x in index:
        c = content[x['path']]
        if x['kind'] == 'migration' and c.get('lens') is not None and c['lens'] not in lens:
            raise _bad('PKG.ARCHIVE_INVALID', path=x['path'], reason='the lens of a migration is a Lens item of the Buk')
    arch = {'format': FORMAT, 'manifest': manifest, 'items': index, 'content': content, 'signatures': []}
    arch['root'] = archive_root(arch)
    return arch


def archive_root(arch):
    return content_id('ubos.chunk.v1', {'buk': {'format': arch['format'], 'manifest': arch['manifest'],
                                                'items': arch['items']}})


def sign_archive(i):
    """`buk_sign {archive, seed, key_id}`: the archive with the publisher's signature over its root."""
    arch = copy.deepcopy(i.get('archive'))
    check_archive(arch)
    sig = crypto.sign(i.get('seed'), arch['root'], arch['manifest']['publisher'], i.get('key_id'), 'signer')
    arch['signatures'] = [s for s in arch['signatures'] if s.get('key_id') != sig['key_id']] + [sig]
    arch['signatures'].sort(key=lambda s: s['key_id'])
    return arch


def check_archive(arch):
    """The integrity of an archive: its format, manifest, item index, contents and root."""
    if not isinstance(arch, dict) or arch.get('format') != FORMAT:
        raise _bad('PKG.ARCHIVE_INVALID', reason='the format is %s' % FORMAT)
    manifest = check_manifest(arch.get('manifest'))
    if manifest != arch['manifest']:
        raise _bad('PKG.ARCHIVE_INVALID', reason='the manifest is not in canonical form')
    items, content = arch.get('items'), arch.get('content')
    if not isinstance(items, list) or not isinstance(content, dict) or not isinstance(arch.get('signatures'), list):
        raise _bad('PKG.ARCHIVE_INVALID', reason='an archive is {format, manifest, items, content, root, signatures}')
    paths = [x.get('path') if isinstance(x, dict) else None for x in items]
    if paths != sorted(set(p for p in paths if isinstance(p, str))) or sorted(content) != paths:
        raise _bad('PKG.ARCHIVE_INVALID', reason='the index lists every item once, ordered by path')
    with _archive_types([(x.get('kind'), content[x['path']]) for x in items]):
        for x in items:
            if x.get('kind') not in KINDS:
                raise _bad('PKG.ARCHIVE_INVALID', path=x['path'], reason='unknown kind of item')
            if content_id('ubos.chunk.v1', content[x['path']]) != x.get('content_id'):
                raise _bad('PKG.ARCHIVE_INVALID', path=x['path'], reason='the content does not match its hash')
            _item_check(x['path'], x['kind'], content[x['path']], manifest)
    if archive_root(arch) != arch.get('root'):
        raise _bad('PKG.ARCHIVE_INVALID', reason='the root does not match the manifest and the index')
    return manifest


def check_signature(arch, publishers, at=None):
    """The publisher's signature over the root: the key identifiers that verify."""
    pub = arch['manifest']['publisher']
    did = publishers.get(pub) if isinstance(publishers, dict) else None
    if not arch['signatures']:
        raise _bad('PKG.SIGNATURE_INVALID', buk=arch['manifest']['name'], reason='unsigned')
    if did is None:
        raise _bad('PKG.SIGNATURE_INVALID', buk=arch['manifest']['name'], reason='unknown publisher', publisher=pub)
    good = []
    for s in arch['signatures']:
        try:
            crypto.verify(s, arch['root'], did, at)
            good.append(s['key_id'])
        except BpaError:
            raise _bad('PKG.SIGNATURE_INVALID', buk=arch['manifest']['name'], reason='invalid signature',
                       key_id=s.get('key_id') if isinstance(s, dict) else None)
    return sorted(good)


def inspect(i):
    """`buk_check {archive, publishers}`: the identity of a sound archive."""
    arch = i.get('archive')
    m = check_archive(arch)
    out = {'root': arch['root'], 'name': m['name'], 'version': m['version'], 'publisher': m['publisher'],
           'items': len(arch['items'])}
    if i.get('publishers') is not None:
        out['signed_by'] = check_signature(arch, {d.get('id'): d for d in i['publishers']}, i.get('at'))
    return out


# ---- resolution (STD-PKG-011, -012) ----

def resolve(i):
    """`buk_resolve {requirements, available, installed, abi}`: the lock of a deterministic
    resolution, or every conflict."""
    reqs = i.get('requirements')
    if not isinstance(reqs, list) or not reqs:
        raise BpaError('MODEL.DECLARATION_INCOMPLETE', 'requirements is a list of {name, range}')
    abi = i.get('abi', ABI)
    avail = {}
    for a in i.get('available') or []:
        m = check_manifest(a.get('manifest') if isinstance(a, dict) else None)
        avail.setdefault(m['name'], {})[m['version']] = {'manifest': m, 'root': a.get('root')}
    installed = {x['name']: x['version'] for x in i.get('installed') or []}
    for name, ver in installed.items():
        if ver not in avail.get(name, {}):
            raise BpaError('MODEL.DECLARATION_INCOMPLETE', 'the manifest of the installed %s %s is given' % (name, ver))
    root = [{'name': r['name'], 'range': r['range'], 'by': r.get('by', '(root)')} for r in reqs]
    for r in root:
        parse_range(r['range'])

    def order(name, cands):
        cands = sorted(cands, key=lambda v: _key(parse_version(v)), reverse=True)
        if installed.get(name) in cands:                      # the installed version is kept when it satisfies
            cands.remove(installed[name])
            cands.insert(0, installed[name])
        return cands

    def constraints(chosen, extra=()):
        out = {}
        for r in list(root) + list(extra):
            out.setdefault(r['name'], []).append(r)
        for n, v in chosen.items():
            for d in avail[n][v]['manifest']['dependencies']:
                out.setdefault(d['name'], []).append({'name': d['name'], 'range': d['range'], 'by': '%s %s' % (n, v)})
        return out

    def candidates(name, cons):
        return [v for v in order(name, avail.get(name, {}))
                if all(satisfies(v, c['range']) for c in cons) and abi_compatible(avail[name][v]['manifest']['abi'], abi)]

    def search(chosen):
        cons = constraints(chosen)
        for n, v in chosen.items():
            if not all(satisfies(v, c['range']) for c in cons.get(n, [])):
                return None
        todo = sorted(n for n in cons if n not in chosen)
        if not todo:
            return chosen
        name = todo[0]
        for v in candidates(name, cons[name]):
            got = search(dict(chosen, **{name: v}))
            if got is not None:
                return got
        return None

    def cycle(chosen):
        graph = {n: sorted(d['name'] for d in avail[n][v]['manifest']['dependencies']) for n, v in chosen.items()}
        state, path = {}, []

        def visit(n):
            state[n] = 1
            path.append(n)
            for d in graph.get(n, []):
                if state.get(d) == 1:
                    return path[path.index(d):] + [d]
                if d not in state:
                    c = visit(d)
                    if c:
                        return c
            path.pop()
            state[n] = 2
            return None
        for n in sorted(graph):
            if n not in state:
                c = visit(n)
                if c:
                    return c
        return None

    def namespaces(chosen):
        out = []
        owners = sorted((ns, n) for n, v in chosen.items() for ns in avail[n][v]['manifest']['namespaces'])
        for a, (ns, n) in enumerate(owners):
            for ns2, n2 in owners[a + 1:]:
                if n != n2 and (ns2 == ns or ns2.startswith(ns + '.')):
                    out.append({'kind': 'namespace', 'namespace': ns2 if ns2 != ns else ns, 'buks': sorted([n, n2])})
        return out

    chosen = search({})
    conflicts = []
    if chosen is None:
        # the diagnosis: follow the highest candidates and report every name that cannot be chosen
        greedy, done = {}, set()
        while True:
            cons = constraints(greedy)
            todo = sorted(n for n in cons if n not in greedy and n not in done)
            if not todo:
                break
            name = todo[0]
            done.add(name)
            wanted = [{'range': c['range'], 'required_by': c['by']} for c in cons[name]]
            if name not in avail:
                conflicts.append({'kind': 'missing', 'buk': name, 'requirements': wanted})
                continue
            in_range = [v for v in order(name, avail[name]) if all(satisfies(v, c['range']) for c in cons[name])]
            if not in_range:
                conflicts.append({'kind': 'version', 'buk': name, 'requirements': wanted,
                                  'available': order(name, [v for v in avail[name] if installed.get(name) != v] +
                                                     ([installed[name]] if name in installed else []))})
                continue
            ok = [v for v in in_range if abi_compatible(avail[name][v]['manifest']['abi'], abi)]
            if not ok:
                conflicts.append({'kind': 'abi', 'buk': name, 'abi': abi,
                                  'declared': {v: avail[name][v]['manifest']['abi'] for v in in_range}})
                continue
            greedy[name] = ok[0]
        cons = constraints(greedy)
        for n, v in sorted(greedy.items()):
            bad = [{'range': c['range'], 'required_by': c['by']} for c in cons.get(n, []) if not satisfies(v, c['range'])]
            if bad:
                conflicts.append({'kind': 'version', 'buk': n, 'selected': v, 'requirements':
                                  [{'range': c['range'], 'required_by': c['by']} for c in cons[n]],
                                  'available': order(n, list(avail[n]))})
        conflicts += namespaces(greedy)
        c = cycle(greedy)
        if c:
            conflicts.append({'kind': 'cycle', 'path': c})
    else:
        full = dict(chosen)
        for n, v in installed.items():       # an installed Buk outside the selection still owns its namespaces
            full.setdefault(n, v)
        conflicts += namespaces(full)
        c = cycle(chosen)
        if c:
            conflicts.append({'kind': 'cycle', 'path': c})
    if conflicts:
        conflicts.sort(key=lambda x: (x['kind'], x.get('buk') or x.get('namespace') or '', str(x.get('path'))))
        raise BpaError('PKG.RESOLUTION_FAILED', {'conflicts': conflicts})
    packages = [{'name': n, 'version': v, 'archive_root': avail[n][v]['root'],
                 'dependencies': {d['name']: chosen[d['name']] for d in avail[n][v]['manifest']['dependencies']}}
                for n, v in sorted(chosen.items())]
    lock = {'abi': abi, 'packages': packages}
    lock['lock_id'] = content_id('ubos.chunk.v1', {'buk_lock': {'abi': abi, 'packages': packages}})
    return lock


def record_id(name):
    """The object identifier of the installation record of a Buk: derived from its name."""
    h = hashlib.sha256(('ubos.buk:' + name).encode('utf-8')).hexdigest()
    return '%s-%s-8%s-8%s-%s' % (h[:8], h[8:12], h[13:16], h[17:20], h[20:32])


def category(kind, lin, cls):
    if kind == 'class':
        return 'classes'
    if kind == 'seed':
        return 'seeds'
    if cls == 'ClassExtension':
        return 'extensions'
    if any(c in SHEET_CLASSES for c in lin):
        return 'sheets'
    if 'Connector' in lin:
        return 'connectors'
    if 'Subscription' in lin:
        return 'subscriptions'
    if 'Schedule' in lin:
        return 'schedules'
    if 'ViewAsset' in lin:
        return 'views'
    if 'LogicAsset' in lin:
        return 'logic'
    return 'other'


class Packages:
    """Mixed into Store: Buks installed in a VAE."""

    def _pkg_init(self):
        self.buk_publishers = {}        # DID -> DID document of a trusted publisher
        self.buk_verifiers = {}         # DID -> DID document of a trusted verifier (besides the node)
        self.buk_classes = {}           # class name -> Buk name
        self.buk_staged = {}            # change set id -> staging
        self.buk_notices = []           # deprecation notices
        self.buk_archives = {}          # archive root -> archive (the content store of the VAE)
        self.buk_value_types = {}       # value type name -> Buk name (1.0-rc12, FG-4)

    # ---- trust, notices ----

    def buk_trust(self, i):
        did = i.get('did')
        if not isinstance(did, dict) or not isinstance(did.get('id'), str) or not isinstance(did.get('keys'), list):
            raise BpaError('MODEL.INVALID_VALUE', 'a DID document is {id, keys}')
        role = i.get('role', 'publisher')
        if role not in ('publisher', 'verifier'):
            raise BpaError('MODEL.INVALID_VALUE', 'role is publisher or verifier')
        (self.buk_publishers if role == 'publisher' else self.buk_verifiers)[did['id']] = copy.deepcopy(did)
        return {'did': did['id'], 'role': role, 'keys': len(did['keys'])}

    def buk_deprecate(self, i):
        n = i.get('notice')
        if not isinstance(n, dict) or any(not isinstance(n.get(k), str) for k in ('name', 'versions', 'message',
                                                                                  'end_of_support')):
            raise BpaError('MODEL.DECLARATION_INCOMPLETE', 'a notice is {name, versions, message, end_of_support, '
                                                           'publisher, signature}')
        parse_range(n['versions'])
        from .values import validate_value
        validate_value('date', None, n['end_of_support'])
        body = {k: n[k] for k in ('name', 'versions', 'message', 'end_of_support', 'publisher')}
        did = self.buk_publishers.get(n.get('publisher'))
        if did is None:
            raise _bad('PKG.SIGNATURE_INVALID', buk=n['name'], reason='unknown publisher')
        try:
            crypto.verify(n.get('signature'), content_id('ubos.chunk.v1', {'buk_notice': body}), did)
        except BpaError:
            raise _bad('PKG.SIGNATURE_INVALID', buk=n['name'], reason='invalid signature')
        for b in self.buk_archives.values():
            if b['manifest']['name'] == n['name'] and b['manifest']['publisher'] != n['publisher']:
                raise _bad('PKG.SIGNATURE_INVALID', buk=n['name'], reason='a notice is signed by the publisher of the Buk')
        self.buk_notices = [x for x in self.buk_notices if (x['name'], x['versions']) != (n['name'], n['versions'])]
        self.buk_notices.append(dict(body))
        return {'name': n['name'], 'versions': n['versions'], 'notices': len(self.buk_notices)}

    def _buk_warnings(self, name, version):
        return [{'kind': 'deprecated', 'buk': name, 'version': version, 'message': n['message'],
                 'end_of_support': n['end_of_support']}
                for n in sorted(self.buk_notices, key=lambda n: n['versions'])
                if n['name'] == name and satisfies(version, n['versions'])]

    # ---- the records of a branch ----

    def _buk_records(self, st):
        out = {}
        for oid, o in st['objects'].items():
            if o['class'] == RECORD and o['timeline'] and not self.versions[o['head']]['tombstone']:
                b = self.versions[o['head']]['body']
                out[b['name']] = (oid, o, b)
        return out

    def _buk_installed(self, st):
        return {n: b for n, (_, _, b) in self._buk_records(st).items() if b.get('status') == 'installed'}

    def _buk_view(self, b):
        out = {k: copy.deepcopy(b[k]) for k in ('name', 'version', 'publisher', 'archive_root', 'status', 'namespaces',
                                               'dependencies', 'classes', 'configuration', 'genesis', 'verification',
                                               'history', 'staged') if b.get(k) is not None}
        out['uri'] = 'ubos://%s/%s/%s' % (self.TENANT, RECORD, self._buk_slug(b['name']))
        if b.get('lock'):
            out['lock'] = copy.deepcopy(b['lock'])
        w = self._buk_warnings(b['name'], b['version'])
        if w:
            out['warnings'] = w
        missing = self._buk_missing(b)
        if missing:
            out['configuration_missing'] = missing
        return out

    @staticmethod
    def _buk_slug(name):
        return 'buk-' + name.replace('.', '-')

    def _buk_missing(self, b, cls=None):
        """The required configuration entries without a value (those that gate `cls`)."""
        m = (self.buk_archives.get(b.get('archive_root')) or {}).get('manifest') or {}
        conf = b.get('configuration') or {}
        return sorted(c['name'] for c in m.get('configuration') or []
                      if c.get('required') and conf.get(c['name']) is None
                      and (cls is None or not c.get('classes') or cls in c['classes']))

    def buks(self, i):
        st = self._state(i.get('branch', 'main'), i)[0]
        return {'buks': [self._buk_view(b) for _, (_, _, b) in sorted(self._buk_records(st).items())]}

    def buk_info(self, i):
        st = self._state(i.get('branch', 'main'), i)[0]
        rec = self._buk_records(st).get(i.get('buk'))
        if rec is None:
            raise BpaError('IAM.NOT_FOUND', 'no such Buk on the branch')
        out = self._buk_view(rec[2])
        out['items'] = copy.deepcopy(rec[2].get('items') or [])
        return out

    def buk_origin(self, i):
        """STD-PKG-004: the Buk, version and item that supplied an object or a class."""
        st = self._state(i.get('branch', 'main'), i)[0]
        for name, (_, _, b) in sorted(self._buk_records(st).items()):
            for it in b.get('items') or []:
                if (i.get('object_id') is not None and it.get('object_id') == i['object_id']) or \
                        (i.get('class') is not None and it.get('class') == i['class'] and it['kind'] == 'class'):
                    return {'buk': name, 'version': b['version'], 'path': it['path'], 'kind': it['kind'],
                            'status': b['status'],
                            'uri': 'ubos://%s/%s/%s' % (self.TENANT, RECORD, self._buk_slug(name))}
        raise BpaError('IAM.NOT_FOUND', 'no Buk of the branch supplies it')

    # ---- gates: a class of a Buk is in force on a branch through its record ----

    def _buk_of(self, cls):
        if not self.buk_classes or cls not in self.classes:
            return None
        for c in self._cls(cls)['linearization']:
            if c in self.buk_classes:
                return c, self.buk_classes[c]
        return None

    def _buk_gate(self, st, classes, call=False):
        if getattr(self, '_buk_internal', False):
            return
        for cls in sorted(set(classes)):
            hit = self._buk_of(cls)
            if hit is None:
                continue
            rec = self._buk_records(st).get(hit[1])
            b = rec[2] if rec else None
            if b is None or b.get('status') != 'installed' or hit[0] not in (b.get('classes') or {}):
                raise _bad('PKG.NOT_INSTALLED', buk=hit[1], status=b.get('status') if b else None,
                           **{'class': hit[0]})
            if call:
                missing = self._buk_missing(b, hit[0])
                if missing:
                    raise _bad('PKG.CONFIGURATION_INCOMPLETE', buk=hit[1], missing=missing)

    def _buk_gate_commit(self, st, result):
        if getattr(self, '_buk_internal', False):
            return
        if any(st['objects'][oid]['class'] == RECORD for oid in result['versions'] if oid in st['objects']):
            raise _bad('IAM.DENIED', reason='an installation record is written by the package operations')
        if not self.buk_classes:
            return
        classes = [st['objects'][oid]['class'] for oid in result['versions'] if oid in st['objects']]
        for q in st['ledger'].values():
            classes += [e['class'] for e in q if e['entry_id'] in result['entries']]
        self._buk_gate(st, classes)

    def _buk_gate_call(self, i):
        if not self.buk_classes or i.get('target') is None:
            return
        st = self._state(i.get('branch', 'main'))[0]
        try:
            oid = self._resolve(st, i['target']) if str(i['target']).startswith('ubos://') else i['target']
        except BpaError:
            return
        o = st['objects'].get(oid)
        if o is not None:
            self._buk_gate(st, [o['class']], call=True)

    # ---- staging ----

    def _buk_authorize(self, i, action):
        grants = i.get('grants')
        if grants is not None and PERMISSIONS[action] not in grants:
            raise _bad('IAM.DENIED', permission=PERMISSIONS[action], principal=i.get('principal'))

    def _buk_archive(self, arch, protected, verifications):
        """An archive that may be installed: sound, signed by its trusted publisher and, for a
        protected line, verified."""
        m = check_archive(arch)
        check_signature(arch, self.buk_publishers, self.now)
        ver = None
        if protected:
            ver = next((v for v in verifications if isinstance(v, dict) and v.get('archive_root') == arch['root']), None)
            self._buk_verified(arch, ver)
        return m, ver

    def _buk_verified(self, arch, rec):
        name = arch['manifest']['name']
        if rec is None:
            raise _bad('PKG.NOT_VERIFIED', buk=name, reason='no verification record')
        body = {k: v for k, v in rec.items() if k not in ('signature', 'record_id')}
        dids = dict(self.buk_verifiers)
        dids[self.node_did()['id']] = self.node_did()
        did = dids.get(rec.get('verified_by'))
        try:
            if did is None:
                raise BpaError('PROOF.SIGNATURE_INVALID')
            crypto.verify(rec.get('signature'), content_id('ubos.chunk.v1', {'buk_verification': body}), did)
        except BpaError:
            raise _bad('PKG.NOT_VERIFIED', buk=name, reason='the record is not signed by a trusted verifier')
        if rec.get('status') != 'verified':
            raise _bad('PKG.NOT_VERIFIED', buk=name, reason='not verified',
                       failed=[c['name'] for c in rec.get('checks') or [] if c.get('result') != 'pass'])

    def _buk_lock(self, m, arch, others, installed):
        """The lock of installing `arch` beside the installed Buks, `others` being the archives given."""
        avail = [{'manifest': arch['manifest'], 'root': arch['root']}]
        avail += [{'manifest': a['manifest'], 'root': a['root']} for a in others]
        inst = []
        for n, b in sorted(installed.items()):
            if n == m['name']:
                continue
            a = self.buk_archives.get(b['archive_root'])
            if a is not None:
                avail.append({'manifest': a['manifest'], 'root': a['root']})
                inst.append({'name': n, 'version': b['version']})
        # the installed Buks stay in the selection: an upgrade must suit those that depend on it
        reqs = [{'name': m['name'], 'range': '=' + m['version']}] + \
               [{'name': x['name'], 'range': '=' + x['version'], 'by': '(installed)'} for x in inst]
        return resolve({'requirements': reqs, 'available': avail, 'installed': inst, 'abi': ABI})

    def _buk_changes(self, st, arch, old, branch_kind, action='install'):
        """What installing `arch` over the installed archive `old` does: class steps, object
        changes and the items of the record."""
        m, content = arch['manifest'], arch['content']
        owned = m['namespaces']
        items, changes, entries, class_changes, new_classes, new_types = [], [], [], [], [], []
        old_items = {x['path']: x for x in (old or {}).get('items', [])}
        old_content = (old or {}).get('content', {})
        decls = dict(self.decls)
        migrations = {content[x['path']]['class']: content[x['path']] for x in arch['items'] if x['kind'] == 'migration'}
        for x in arch['items']:
            c = content[x['path']]
            it = {'path': x['path'], 'kind': x['kind'], 'content_id': x['content_id']}
            if x['kind'] == 'value_type':
                # STD-PKG-003 (1.0-rc12, FG-4): a value type is declared once and does not change
                name = c['name']
                it['value_type'] = name
                if name in self.value_types and self.buk_value_types.get(name) != m['name']:
                    raise _bad('PKG.NAMESPACE_VIOLATION', path=x['path'], value_type=name,
                               reason='the value type is declared outside the Buk',
                               held_by=self.buk_value_types.get(name))
                if name not in self.value_types:
                    new_types.append(c)
                    entries.append(('classes', {'path': x['path'], 'op': 'add', 'value_type': name}))
                elif self.value_types[name] != c:
                    raise _bad('PKG.VALIDATION_FAILED', findings=[{
                        'path': x['path'], 'value_type': name,
                        'reason': 'the declaration of a value type does not change'}])
            elif x['kind'] == 'opening_entry':
                # STD-PKG-003 (1.0-rc12): an opening entry is appended once
                it['class'], it['entry_id'] = c['class'], c['entry_id']
                prev = old_items.get(x['path'])
                if branch_kind not in c['branch_kinds']:
                    it['skipped'] = True
                elif self._entry_owner(st, c['entry_id'])[1] is not None:
                    if prev is None or prev['content_id'] != x['content_id']:
                        raise _bad('PKG.VALIDATION_FAILED', findings=[{
                            'path': x['path'], 'entry_id': c['entry_id'],
                            'reason': 'an opening entry does not change' if prev else 'the entry exists outside the Buk'}])
                else:
                    changes.append({'op': 'append', 'class': c['class'], 'entry_id': c['entry_id'],
                                    'ledger_key': copy.deepcopy(c['ledger_key']), 'body': copy.deepcopy(c['body']),
                                    'valid_at': c['valid_at']})
                    entries.append((('seed', c['class']), {'path': x['path'], 'op': 'add', 'entry_id': c['entry_id']}))
            elif x['kind'] == 'class':
                name = c['name']
                it['class'] = name
                holder = self.buk_classes.get(name)
                if name in self.decls and holder != m['name']:
                    raise _bad('PKG.NAMESPACE_VIOLATION', path=x['path'], **{'class': name},
                               reason='the class is declared outside the Buk', held_by=holder)
                if not in_namespaces(c['namespace'], owned):
                    raise _bad('PKG.NAMESPACE_VIOLATION', path=x['path'], namespace=c['namespace'],
                               reason='the namespace of the class is not one of the Buk')
                if name not in self.decls:
                    new_classes.append(c)
                    entries.append(('classes', {'path': x['path'], 'op': 'add', 'class': name}))
                elif c.get('schema_version', 1) < self.decls[name].get('schema_version', 1):
                    pass        # an earlier declaration (after a revert): the class stays at its schema version
                elif self.decls[name] != c:
                    mig = migrations.get(name)
                    class_changes.append({'decl': c, 'lens': mig.get('lens') if mig else None, 'path': x['path']})
                    entries.append(('classes', {'path': x['path'], 'op': 'change', 'class': name}))
                if name not in self.decls or c.get('schema_version', 1) >= self.decls[name].get('schema_version', 1):
                    decls[name] = c
            elif x['kind'] in ('object', 'seed'):
                it['object_id'], it['class'] = c['object_id'], c['class']
                if x['kind'] == 'seed' and branch_kind not in c['branch_kinds']:
                    it['skipped'] = True
                    items.append(it)
                    continue
                cat = (x['kind'], c['class'])
                cur = st['objects'].get(c['object_id'])
                live = cur is not None and cur['timeline'] and not self.versions[cur['head']]['tombstone']
                prev = old_items.get(x['path'])
                if cur is None or not cur['timeline']:
                    # STD-OBJ-013 (1.0-rc12, CL-1): an item whose timeline a revert emptied is created again
                    ch = {'op': 'create', 'object_id': c['object_id'], 'class': c['class'], 'slug': c['slug'],
                          'body': copy.deepcopy(c['body'])}
                    if c.get('valid'):
                        ch['valid'] = dict(c['valid'])
                    changes.append(ch)
                    entries.append((cat, {'path': x['path'], 'op': 'add', 'object_id': c['object_id']}))
                elif not live:
                    # an object that was ended (a removed Buk, a reverted item) is valid again
                    # from the date of the merge
                    before = self.versions[cur['head']]['body']
                    patch = copy.deepcopy(c['body'])
                    patch.update({k: None for k in before if k not in c['body']})
                    changes.append({'op': 'update', 'object_id': c['object_id'], 'base': cur['head'], 'body': patch,
                                    'valid': {'from': self._today()}})
                    entries.append((cat, {'path': x['path'], 'op': 'add', 'object_id': c['object_id']}))
                elif prev is None:
                    raise _bad('PKG.VALIDATION_FAILED', findings=[{
                        'path': x['path'], 'object_id': c['object_id'], 'reason': 'the object exists outside the Buk'}])
                elif prev['content_id'] != x['content_id']:
                    before = old_content.get(x['path'], {}).get('body', {})
                    patch = {k: v for k, v in c['body'].items() if before.get(k, ()) != v}
                    patch.update({k: None for k in before if k not in c['body']})
                    if cur['class'] != c['class']:
                        raise _bad('PKG.VALIDATION_FAILED', findings=[{'path': x['path'], 'reason':
                                                                       'an item keeps the class of its object'}])
                    changes.append({'op': 'update', 'object_id': c['object_id'], 'base': cur['head'], 'body': patch})
                    entries.append((cat, {'path': x['path'], 'op': 'change', 'object_id': c['object_id']}))
            items.append(it)
        new_paths = {x['path'] for x in arch['items']}
        for path, x in sorted(old_items.items()):
            if path in new_paths or x['kind'] != 'object':
                continue        # an asset the new version no longer ships is ended; seed data stays
            oc = old_content[path]
            cur = st['objects'].get(oc['object_id'])
            if cur is not None and cur['timeline'] and not self.versions[cur['head']]['tombstone']:
                changes.append({'op': 'end', 'object_id': oc['object_id'], 'base': cur['head'],
                                'valid': {'from': self._today()}})
                entries.append((('object', oc['class']), {'path': path, 'op': 'remove', 'object_id': oc['object_id']}))
        return {'items': items, 'changes': changes, 'entries': entries, 'class_changes': class_changes,
                'new_classes': new_classes, 'decls': decls, 'new_value_types': new_types}

    def _buk_apply(self, branch, arch, prep, lock, action, via, who, verification=None, process=None):
        """Make a prepared installation effective on `branch`: the class declarations and
        changes, then one commit with the content and the record."""
        m = arch['manifest']
        steps = []
        if prep.get('new_value_types'):
            self._load_value_types(list(self.value_types.values()) + prep['new_value_types'])
            for t in prep['new_value_types']:
                self.buk_value_types[t['name']] = m['name']
        if prep['new_classes']:
            self.load_genesis(prep['new_classes'])
        for n in [c['name'] for c in prep['new_classes']]:
            self.buk_classes[n] = m['name']
        st = self._state(branch)[0]
        changes = list(prep['changes'])
        lens_changes = [ch for ch in changes if ch.get('class') == 'Lens']
        self._buk_internal = True
        try:
            if prep['class_changes'] and lens_changes:
                # the lenses of the class changes are committed first: a class change reads its lens
                p = dict(self._process(process, kind='import'))
                r, cid = self._do_commit(branch, lens_changes, p, via_change_set=True)
                self._record(p, 'committed', (branch, cid))
                changes = [ch for ch in changes if ch.get('class') != 'Lens']
            for cc in prep['class_changes']:
                inp = {'branch': branch, 'class': cc['decl']}
                if cc['lens'] is not None:
                    inp['lens'] = arch['content'][cc['lens']]['object_id']
                steps.append(self.change_class(inp))
                self.buk_classes[cc['decl']['name']] = m['name']
            st = self._state(branch)[0]
            recs = self._buk_records(st)
            rid = record_id(m['name'])
            old = recs.get(m['name'])
            classes = {x['path']: arch['content'][x['path']] for x in arch['items'] if x['kind'] == 'class'}
            classes = {c['name']: c.get('schema_version', 1) for c in classes.values()}
            before = (old[2].get('configuration') or {}) if old else {}
            conf = {c['name']: before.get(c['name']) for c in m.get('configuration') or []}
            hist = list((old[2].get('history') or []) if old else [])
            entry = {'action': action, 'version': m['version'], 'by': who, 'at': self.now}
            if old and old[2].get('status') == 'installed' and action == 'upgrade':
                entry['from_version'] = old[2]['version']
            if via is not None:
                entry['change_set'] = via
            hist.append(entry)
            body = {'name': m['name'], 'version': m['version'], 'publisher': m['publisher'], 'archive_root': arch['root'],
                    'status': 'installed', 'namespaces': m['namespaces'], 'dependencies': m['dependencies'],
                    'lock': lock, 'classes': classes, 'items': prep['items'], 'configuration': conf, 'history': hist,
                    'genesis': bool(m.get('genesis')), 'description': m['description'], 'staged': None,
                    'verification': ({'status': verification['status'], 'verified_by': verification['verified_by']}
                                     if verification else None)}
            if old is None:
                changes.append({'op': 'create', 'object_id': rid, 'class': RECORD, 'slug': self._buk_slug(m['name']),
                                'body': body})
            else:
                changes.append({'op': 'update', 'object_id': rid, 'base': old[1]['head'], 'body': body})
            p = dict(self._process(process, kind='import'))
            if who:
                p['initiator'] = who
            result, cid = self._do_commit(branch, changes, p, via_change_set=True)
            self._record(p, 'committed', (branch, cid))
        finally:
            self._buk_internal = False
        self.buk_archives[arch['root']] = copy.deepcopy(arch)
        return {'cseq': result['cseq'], 'class_steps': steps, 'commit': cid}

    def _buk_isolated(self, branch, arch, clock):
        """STD-PKG-003 (1.0-rc12, LV-1): a VAE that holds the Buks installed on `branch` and nothing else,
        its clock at `clock`."""
        from .store import Store
        iso = Store()
        iso.load_genesis([])
        iso.now = clock
        iso.buk_publishers = copy.deepcopy(self.buk_publishers)
        installed = self._buk_installed(self._state(branch)[0])
        archives = {n: self.buk_archives[b['archive_root']] for n, b in installed.items()
                    if b['archive_root'] in self.buk_archives}
        archives[arch['manifest']['name']] = arch
        done = []

        def visit(n):
            if n in done or n not in archives:
                return
            done.append(n)
            for d in sorted(x['name'] for x in archives[n]['manifest'].get('dependencies') or []):
                visit(d)
            a = archives[n]
            st = iso._state('main')[0]
            prep = iso._buk_changes(st, a, None, 'main')
            iso._buk_apply('main', a, prep, iso._buk_lock(a['manifest'], a, [], iso._buk_installed(st)), 'install',
                           None, iso.node_did()['id'])
        for n in sorted(archives):
            visit(n)
        return iso

    def _buk_scenarios(self, branch, arch):
        """Run the scenarios of a Buk on a sandbox branch of this (sandbox) store; the findings."""
        from .ops import subset
        findings = []
        for n, x in enumerate(a for a in arch['items'] if a['kind'] == 'scenario'):
            sc = arch['content'][x['path']]
            sb = 'sandbox/%s-%d' % (self._buk_slug(arch['manifest']['name']), n)
            if sc.get('clock') is not None:
                try:
                    vae, base = self._buk_isolated(branch, arch, sc['clock']), 'main'
                except BpaError as e:
                    findings.append({'scenario': sc['name'], 'step': 0, 'got': e.code})
                    continue
                # 1.0-rc13 (findings LV-22 and K-3 of PH-3 step 4): the steps run on a `feature`
                # branch of the isolated VAE, which does not expire while the scenario runs
                sb = 'feature/scenario'
                vae.create_branch(sb, 'main')
                vae.branches[sb]['permanent'] = True
            else:
                vae, base = self, branch
                vae.create_branch(sb, base)
            if sc.get('configuration'):
                try:
                    vae.buk_configure({'branch': sb, 'buk': arch['manifest']['name'], 'values': sc['configuration']})
                except BpaError as e:
                    findings.append({'scenario': sc['name'], 'step': 0, 'got': e.code})
                    continue
            results = {}
            for k, s in enumerate(sc['steps'], 1):
                try:
                    s = dict(s, **_scenario_refs({m: s[m] for m in ('changes', 'target', 'params', 'object', 'expect',
                                                                    'pending_change') if m in s}, results))
                    proc = {'initiator': s['as']} if s.get('as') else None
                    ctx = {'role': s['role']} if s.get('role') else None
                    if s['do'] in SCENARIO_DECISIONS:
                        # 1.0-rc13 (finding LV-18): a step decides, rejects or reassigns a pending change
                        inp = {'pending_change_id': s['pending_change']}
                        if s.get('comment'):
                            inp['comment'] = s['comment']
                        if s['do'] == 'reassign':
                            full = vae.reassign_pending_change(dict(inp, principal=s['as'], to=s['to']))
                        else:
                            if s.get('role'):
                                inp['roles'] = [s['role']]
                            full = vae.approve(dict(inp, approver=s['as'],
                                                    decision='reject' if s['do'] == 'reject' else 'approve'))
                        got = full
                        if s.get('label'):
                            results[s['label']] = copy.deepcopy(full)
                        if s.get('error') is not None:
                            findings.append({'scenario': sc['name'], 'step': k, 'expected': s['error'], 'got': 'ok'})
                            break
                        if 'expect' in s and not subset(s['expect'], got):
                            findings.append({'scenario': sc['name'], 'step': k,
                                             'reason': 'the result is not the expected one'})
                            break
                        continue
                    if s['do'] == 'advance':
                        vae.set_now(s['to'])
                        continue
                    if s['do'] == 'commit':
                        if ctx:
                            proc = dict(proc, role=s['role'])
                        got = vae.commit(sb, vae._buk_declared(sb, arch, copy.deepcopy(s.get('changes') or [])), proc)
                    elif s['do'] == 'call':
                        inp = {'branch': sb, 'target': s.get('target'), 'port': s.get('port'),
                               'params': copy.deepcopy(s.get('params') or {})}
                        if proc:
                            inp['process'] = proc
                        if ctx:
                            inp['ctx'] = ctx
                        if s.get('defer'):
                            inp['defer'] = True
                        full = vae.execute(inp)
                        got = full.get('result')
                    else:
                        st = vae._state(sb)[0]
                        oid = vae._resolve(st, s['object']) if str(s.get('object')).startswith('ubos://') \
                            else s.get('object')
                        o = st['objects'].get(oid)
                        sv = vae._buk_older(arch).get(o['class']) if o else None
                        full = vae.read(sb, oid, s.get('asof'), {'schema_version': sv} if sv else None)
                        got = full.get('body')
                    if s.get('label'):
                        results[s['label']] = copy.deepcopy(got if s['do'] == 'commit' else full)
                    if s.get('error') is not None:
                        findings.append({'scenario': sc['name'], 'step': k, 'expected': s['error'], 'got': 'ok'})
                        break
                    if 'expect' in s and not subset(s['expect'], got):
                        findings.append({'scenario': sc['name'], 'step': k, 'reason': 'the result is not the expected one'})
                        break
                except BpaError as e:
                    if s.get('error') != e.code:
                        f = {'scenario': sc['name'], 'step': k, 'got': e.code}
                        if s.get('error') is not None:
                            f['expected'] = s['error']
                        findings.append(f)
                        break
        return findings

    def _buk_older(self, arch):
        """Classes the archive declares at a schema version below the current one."""
        out = {}
        for x in arch['items']:
            c = arch['content'][x['path']]
            if x['kind'] == 'class' and c['name'] in self.decls and \
                    c.get('schema_version', 1) < self.decls[c['name']].get('schema_version', 1):
                out[c['name']] = c.get('schema_version', 1)
        return out

    def _buk_declared(self, branch, arch, changes):
        """A scenario writes in the schema versions its Buk declares (STD-CLS-061)."""
        older = self._buk_older(arch)
        if older:
            st = self._state(branch)[0]
            for ch in changes:
                o = st['objects'].get(ch.get('object_id'))
                cls = ch.get('class') or (o['class'] if o else None)
                if cls in older and 'schema_version' not in ch:
                    ch['schema_version'] = older[cls]
        return changes

    def _buk_plan(self, arch, prep, action, old_version, lock, extra):
        m = arch['manifest']
        cats = {c: {'add': 0, 'change': 0, 'remove': 0, 'items': []} for c in CATEGORIES}
        objects = []
        for cat, e in prep['entries']:
            if cat != 'classes':
                kind, cls = cat
                lin = self._cls(cls)['linearization'] if cls in self.classes else \
                    self._buk_lin(prep['decls'], cls)
                cat = category(kind, lin, cls)
                if 'object_id' in e:
                    objects.append({'object_id': e['object_id'], 'class': cls,
                                    'op': {'add': 'added', 'change': 'changed', 'remove': 'ended'}[e['op']]})
            cats[cat][e['op']] += 1
            cats[cat]['items'].append(e)
        conf = [{'name': c['name'], 'type': c['type'], 'required': bool(c.get('required'))}
                for c in m.get('configuration') or []]
        cats['configuration']['items'] = conf
        cats['configuration']['add'] = len(conf)
        for c in cats.values():
            c['count'] = c['add'] + c['change'] + c['remove']
        plan = {'buk': m['name'], 'version': m['version'], 'action': action, 'archive_root': arch['root'],
                'categories': cats, 'objects': sorted(objects, key=lambda o: o['object_id']),
                'capabilities': m['capabilities'], 'packages': [{'name': p['name'], 'version': p['version']}
                                                                for p in lock['packages']],
                'class_changes': extra.get('class_changes', []), 'reversible': extra.get('reversible', True),
                'warnings': self._buk_warnings(m['name'], m['version'])}
        if old_version is not None:
            plan['from_version'] = old_version
        if extra.get('also'):
            plan['also'] = extra['also']
        return plan

    @staticmethod
    def _buk_lin(decls, cls):
        out, seen = [], set()
        while cls in decls and cls not in seen:
            seen.add(cls)
            out.append(cls)
            cls = decls[cls].get('parent')
        from .classes import GENESIS
        while cls in GENESIS and cls not in seen:
            seen.add(cls)
            out.append(cls)
            cls = GENESIS[cls].get('parent')
        return out

    def _buk_check_assets(self, arch, decls):
        """An `object` item is an asset; data is shipped as seed."""
        for x in arch['items']:
            c = arch['content'][x['path']]
            if x['kind'] not in ('object', 'seed'):
                continue
            lin = self._cls(c['class'])['linearization'] if c['class'] in self.classes else self._buk_lin(decls, c['class'])
            if not lin:
                raise _bad('PKG.VALIDATION_FAILED', findings=[{'path': x['path'], 'reason': 'unknown class',
                                                               'class': c['class']}])
            asset = any(r in lin for r in ASSET_ROOTS)
            if x['kind'] == 'object' and not asset:
                raise _bad('PKG.ARCHIVE_INVALID', path=x['path'], reason='an object item is an asset; data is a seed')

    def _buk_sequence(self, target, arch, others, verifications, protected):
        """The archives a staging installs, dependencies first, with the lock and the action of each."""
        m, ver = self._buk_archive(arch, protected, verifications)
        st = self._state(target)[0]
        installed = self._buk_installed(st)
        for a in others:
            check_archive(a)
        lock = self._buk_lock(m, arch, others, installed)
        by_root = {a['root']: a for a in [arch] + list(others)}
        todo, order, names = [], [], {p['name']: p for p in lock['packages']}

        def visit(n):
            if n in order:
                return
            for d in sorted(names[n]['dependencies']):
                visit(d)
            order.append(n)
        for n in sorted(names):
            visit(n)
        for n in order:
            p = names[n]
            cur = installed.get(n)
            if cur is not None and cur['version'] == p['version'] and cur['archive_root'] == p['archive_root']:
                continue
            a = by_root.get(p['archive_root'])
            if a is None:
                raise _bad('PKG.RESOLUTION_FAILED', conflicts=[{'kind': 'missing', 'buk': n, 'requirements': [
                    {'range': '=' + p['version'], 'required_by': '(lock)'}]}])
            am, av = (m, ver) if a is arch else self._buk_archive(a, protected, verifications)
            if cur is not None and _key(parse_version(cur['version'])) > _key(parse_version(p['version'])):
                raise _bad('PKG.RESOLUTION_FAILED', conflicts=[{'kind': 'downgrade', 'buk': n,
                                                                'installed': cur['version'], 'requested': p['version']}])
            if av is not None:
                # STD-PKG-051 (1.0-rc12, finding DM-1): the record was made over what is installed
                deps, stack = set(), list(p['dependencies'])
                while stack:
                    d = stack.pop()
                    if d not in deps:
                        deps.add(d)
                        stack += names[d]['dependencies']
                want = {'previous_root': cur['archive_root'] if cur is not None else None,
                        'dependency_roots': sorted(names[d]['archive_root'] for d in deps)}
                for k, v in want.items():
                    if k not in av:
                        raise _bad('PKG.NOT_VERIFIED', buk=n, reason='the record does not state %s' % k)
                    if av[k] != v:
                        raise _bad('PKG.NOT_VERIFIED', buk=n, reason='the record was made over another %s' % (
                            'installed version' if k == 'previous_root' else 'set of dependencies'),
                            **{k: av[k], 'installed' if k == 'previous_root' else 'locked': v})
            todo.append({'archive': a, 'action': 'upgrade' if cur is not None else 'install',
                         'from_version': cur['version'] if cur is not None else None, 'verification': av})
        return todo, lock

    def _buk_one(self, branch, t, lock, via, who, protected_kind):
        """Prepare and apply one archive on `branch` of this store; (plan parts, class steps)."""
        arch = t['archive']
        st = self._state(branch)[0]
        rec = self._buk_records(st).get(arch['manifest']['name'])
        old = self.buk_archives.get(rec[2]['archive_root']) if rec and rec[2].get('status') in ('installed',
                                                                                              'removed') else None
        prep = self._buk_changes(st, arch, old, protected_kind)
        self._buk_check_assets(arch, prep['decls'])
        applied = self._buk_apply(branch, arch, prep, lock, t['action'], via, who, t.get('verification'))
        if protected_kind in PROTECTED_LINES:
            findings = self._buk_logic(branch, arch)
            if findings:
                raise _bad('PKG.VALIDATION_FAILED', findings=findings)
        return prep, applied

    def _buk_logic(self, branch, arch):
        """The logic assets of a Buk are verified (STD-CTX-023) where it is installed on a
        protected line and when it is verified; the findings of those that fail."""
        findings = []
        for x in arch['items']:
            c = arch['content'][x['path']]
            if x['kind'] != 'object' or 'LogicAsset' not in self._cls(c['class'])['linearization']:
                continue
            body = self.versions[self._state(branch)[0]['objects'][c['object_id']]['head']]['body']
            if body.get('state') in ('verified', 'deprecated') and self.verified(body):
                continue
            res = self.verify_asset(branch, c['object_id'])
            if not res['verified']:
                findings.append({'path': x['path'], 'failed': [k['name'] for k in res['record']['checks']
                                                               if k['result'] != 'pass']})
        return findings

    def buk_install(self, i):
        from . import classes as cl
        try:
            return self._buk_install_do(i)
        finally:
            cl.CUSTOM_TYPES = dict(self.value_types)    # the trial leaves nothing (STD-PKG-020, PK-2)

    def _buk_install_do(self, i):
        """`buk_install {archive, with, target, change_set, principal, grants, verifications}`:
        stage a Buk on a loader branch and open its change set; nothing of the target changes."""
        arch, target = i.get('archive'), i.get('target', 'main')
        self._check_active(target)
        kind = self.branches[target]['kind']
        protected = kind in PROTECTED_LINES
        m = check_archive(arch)
        st = self._state(target)[0]
        cur = self._buk_installed(st).get(m['name'])
        action = 'upgrade' if cur is not None else 'install'
        self._buk_authorize(i, action)
        if cur is not None and cur['version'] == m['version'] and cur['archive_root'] == arch['root']:
            raise _bad('TXN.ALREADY_EXISTS', buk=m['name'], version=m['version'])
        todo, lock = self._buk_sequence(target, arch, i.get('with') or [], i.get('verifications') or [], protected)
        who = i.get('principal') or self.DEFAULT_PRINCIPAL
        cs = i.get('change_set')
        from .values import GRAMMARS
        if not isinstance(cs, str) or not GRAMMARS['uuid'].match(cs):
            raise BpaError('MODEL.INVALID_VALUE', 'a change set id is a UUID')
        loader = i.get('loader') or 'loader/%s-%s' % (
            self._buk_slug(m['name'])[4:], re.sub(r'[^a-z0-9]+', '-', m['version'].lower()))
        if loader in self.branches:
            raise _bad('TXN.ALREADY_EXISTS', branch=loader)
        # the sandbox copy: the installation is made and its scenarios run where nothing remains
        trial = copy.deepcopy(self)
        trial._trial = True
        trial.create_branch(loader, target)
        plans, steps, reversible = [], [], True
        try:
            for t in todo:
                prep, applied = trial._buk_one(loader, t, lock, cs, who, kind)
                cc = [{'class': s['class'], 'from': s['from'], 'to': s['to'], 'classification': s['classification']}
                      for s in applied['class_steps']]
                for c, s in zip(prep['class_changes'], cc):
                    if c['lens'] is not None:
                        s['lens'] = c['lens']
                        if t['archive']['content'][c['lens']]['body'].get('one_way'):
                            s['one_way'] = True
                            reversible = False
                plans.append((t, prep, cc))
                steps += cc
        except BpaError as e:
            if e.code.startswith('PKG.') or e.code == 'VER.CHANGE_SET_REQUIRED':
                raise
            f = {'buk': t['archive']['manifest']['name'], 'code': e.code}
            if isinstance(e.detail, dict):
                f['details'] = e.detail
            raise _bad('PKG.VALIDATION_FAILED', findings=[f])
        findings = []
        for t in todo:
            findings += [dict(f, buk=t['archive']['manifest']['name']) for f in trial._buk_scenarios(loader, t['archive'])]
        if findings:
            raise _bad('PKG.VALIDATION_FAILED', findings=findings)
        t0, prep0, cc0 = plans[-1]
        also = [{'buk': t['archive']['manifest']['name'], 'version': t['archive']['manifest']['version'],
                 'action': t['action']} for t, _, _ in plans[:-1]]
        plan = trial._buk_plan(arch, prep0, action, cur['version'] if cur else None, lock,
                               {'class_changes': cc0, 'reversible': reversible, 'also': also})
        if also:
            objs = list(plan['objects'])
            for t, prep, _ in plans[:-1]:
                p = trial._buk_plan(t['archive'], prep, t['action'], t['from_version'], lock, {})
                objs += p['objects']
            plan['objects'] = sorted(objs, key=lambda o: o['object_id'])
        # staging: the loader branch holds the record of what is staged
        self.create_branch(loader, target)
        rid = record_id(m['name'])
        staged = {'version': m['version'], 'archive_root': arch['root'], 'action': action, 'plan': plan,
                  'lock_id': lock['lock_id'], 'by': who, 'at': self.now}
        rec = self._buk_records(self._state(loader)[0]).get(m['name'])
        self._buk_internal = True
        try:
            if rec is None:
                body = {'name': m['name'], 'version': m['version'], 'publisher': m['publisher'],
                        'archive_root': arch['root'], 'status': 'staged', 'namespaces': m['namespaces'],
                        'dependencies': m['dependencies'], 'description': m['description'], 'staged': staged}
                ch = {'op': 'create', 'object_id': rid, 'class': RECORD, 'slug': self._buk_slug(m['name']), 'body': body}
            else:
                ch = {'op': 'update', 'object_id': rid, 'base': rec[1]['head'], 'body': {'staged': staged}}
            self.commit(loader, [ch], {'kind': 'import', 'initiator': who})
        finally:
            self._buk_internal = False
        for t in todo:
            self.buk_archives.setdefault(t['archive']['root'], copy.deepcopy(t['archive']))
        self.change_set({'action': 'open', 'id': cs, 'source': loader, 'target': target,
                         'title': '%s %s %s' % (action, m['name'], m['version']), 'principal': who})
        self.buk_staged[cs] = {'loader': loader, 'target': target, 'todo': [
            {'root': t['archive']['root'], 'action': t['action'], 'from_version': t['from_version'],
             'verification': t.get('verification')} for t in todo], 'lock': lock, 'who': who, 'kind': kind,
            'action': action, 'reversible': reversible, 'buk': m['name']}
        return {'buk': m['name'], 'version': m['version'], 'action': action, 'loader': loader, 'change_set': cs,
                'plan': plan, 'lock': lock}

    def buk_remove(self, i):
        """`buk_remove {buk, target, change_set, principal, grants}`: stage the removal of a Buk."""
        target, name = i.get('target', 'main'), i.get('buk')
        self._check_active(target)
        self._buk_authorize(i, 'remove')
        st = self._state(target)[0]
        installed = self._buk_installed(st)
        cur = installed.get(name)
        if cur is None:
            raise BpaError('IAM.NOT_FOUND', 'the Buk is not installed on the branch')
        dependents = sorted(n for n, b in installed.items() if any(d['name'] == name for d in b.get('dependencies') or []))
        if dependents:
            raise _bad('PKG.DEPENDENTS_EXIST', buk=name, dependents=[{'buk': n, 'version': installed[n]['version']}
                                                                    for n in dependents])
        who = i.get('principal') or self.DEFAULT_PRINCIPAL
        cs = i.get('change_set')
        from .values import GRAMMARS
        if not isinstance(cs, str) or not GRAMMARS['uuid'].match(cs):
            raise BpaError('MODEL.INVALID_VALUE', 'a change set id is a UUID')
        cats = {c: {'add': 0, 'change': 0, 'remove': 0, 'items': [], 'count': 0} for c in CATEGORIES}
        objects = []
        for it in cur.get('items') or []:
            if it['kind'] != 'object':
                continue
            o = st['objects'].get(it['object_id'])
            if o is None or not o['timeline'] or self.versions[o['head']]['tombstone']:
                continue
            cat = category('object', self._cls(it['class'])['linearization'], it['class'])
            cats[cat]['remove'] += 1
            cats[cat]['count'] += 1
            cats[cat]['items'].append({'path': it['path'], 'op': 'remove', 'object_id': it['object_id']})
            objects.append({'object_id': it['object_id'], 'class': it['class'], 'op': 'ended'})
        plan = {'buk': name, 'version': cur['version'], 'action': 'remove', 'archive_root': cur['archive_root'],
                'categories': cats, 'objects': sorted(objects, key=lambda o: o['object_id']),
                'read_only': sorted(cur.get('classes') or {}), 'reversible': True, 'warnings': []}
        loader = i.get('loader') or 'loader/%s-remove' % self._buk_slug(name)[4:]
        if loader in self.branches:
            raise _bad('TXN.ALREADY_EXISTS', branch=loader)
        self.create_branch(loader, target)
        rec = self._buk_records(self._state(loader)[0])[name]
        self._buk_internal = True
        try:
            self.commit(loader, [{'op': 'update', 'object_id': rec[0], 'base': rec[1]['head'], 'body': {'staged': {
                'action': 'remove', 'version': cur['version'], 'plan': plan, 'by': who, 'at': self.now}}}],
                {'kind': 'import', 'initiator': who})
        finally:
            self._buk_internal = False
        self.change_set({'action': 'open', 'id': cs, 'source': loader, 'target': target,
                         'title': 'remove %s %s' % (name, cur['version']), 'principal': who})
        self.buk_staged[cs] = {'loader': loader, 'target': target, 'todo': [], 'who': who, 'action': 'remove',
                               'buk': name, 'reversible': True, 'kind': self.branches[target]['kind']}
        return {'buk': name, 'version': cur['version'], 'action': 'remove', 'loader': loader, 'change_set': cs,
                'plan': plan}

    # ---- the merge of a Buk change set ----

    def _buk_merged(self, cs):
        """After the merge of the change set `cs`: apply what it staged, in the same step."""
        s = self.buk_staged.get(cs)
        if s is None:
            return None
        try:
            return self._buk_merged_do(cs, s)
        except BpaError as e:
            if e.code.startswith('PKG.'):
                raise
            raise _bad('PKG.VALIDATION_FAILED', findings=[{'buk': s['buk'], 'code': e.code}])

    def _buk_merged_do(self, cs, s):
        target = s['target']
        if s['action'] == 'remove':
            st = self._state(target)[0]
            rid, o, b = self._buk_records(st)[s['buk']]
            changes = []
            for it in b.get('items') or []:
                cur = st['objects'].get(it.get('object_id'))
                if it['kind'] == 'object' and cur is not None and cur['timeline'] \
                        and not self.versions[cur['head']]['tombstone']:
                    changes.append({'op': 'end', 'object_id': it['object_id'], 'base': cur['head'],
                                    'valid': {'from': self._today()}})
            hist = list(b.get('history') or []) + [{'action': 'remove', 'version': b['version'], 'by': s['who'],
                                                    'at': self.now, 'change_set': cs}]
            changes.append({'op': 'update', 'object_id': rid, 'base': o['head'],
                            'body': {'status': 'removed', 'staged': None, 'history': hist}})
            p = dict(self._process({'initiator': s['who']}, kind='import'))
            self._buk_internal = True
            try:
                result, cid = self._do_commit(target, changes, p, via_change_set=True)
                self._record(p, 'committed', (target, cid))
            finally:
                self._buk_internal = False
            commits = [cid]
        else:
            commits = []
            for t in s['todo']:
                before = self.branches[target]['head']
                self._buk_one(target, dict(t, archive=self.buk_archives[t['root']]), s['lock'], cs, s['who'], s['kind'])
                c = self.branches[target]['head']
                while c != before:
                    commits.append(c)
                    c = self.commits[c]['parents'][0]
        self.change_sets[cs]['install'] = commits
        s['done'] = True
        return commits

    def _buk_try(self, i):
        """The merge of a Buk change set is one step: it is tried on a copy first, so that a
        failure leaves the target as it was."""
        trial = copy.deepcopy(self)
        trial._buk_trying = True
        trial._trial = True
        trial.change_set(dict(i))

    def _buk_merge_check(self, target, T, st):
        """STD-PKG-051: on `main` and `release` an installation changes only by the merge of
        its own change set (which carries what is staged) or by bootstrap."""
        if self.branches[target]['kind'] not in PROTECTED_LINES:
            return
        old, new = self._buk_records(T), self._buk_records(st)
        for name, (_, _, b) in sorted(new.items()):
            o = old.get(name)
            if (o is None and b.get('status') != 'staged') or (o is not None and any(
                    o[2].get(k) != b.get(k) for k in ('version', 'archive_root', 'status', 'items', 'classes', 'lock'))):
                raise _bad('PKG.NOT_VERIFIED', buk=name,
                           reason='an installation reaches a protected line by its own change set')

    def _buk_revert_check(self, cs):
        s = getattr(self, 'buk_staged', {}).get(cs)
        if s is not None and not s.get('reversible', True):
            raise _bad('MODEL.LENS_REQUIRED', buk=s['buk'], reason='the upgrade ships a one-way lens')

    # ---- configuration (STD-PKG-024) ----

    def buk_configure(self, i):
        """`buk_configure {branch, buk, values}`: one commit that sets configuration values of
        an installed Buk on a working branch."""
        branch = i.get('branch', 'main')
        self._check_active(branch)
        st = self._state(branch)[0]
        rec = self._buk_records(st).get(i.get('buk'))
        if rec is None or rec[2].get('status') != 'installed':
            raise BpaError('IAM.NOT_FOUND', 'the Buk is not installed on the branch')
        rid, o, b = rec
        m = self.buk_archives[b['archive_root']]['manifest']
        decl = {c['name']: c for c in m.get('configuration') or []}
        values = i.get('values')
        if not isinstance(values, dict) or not values:
            raise BpaError('MODEL.DECLARATION_INCOMPLETE', 'values is a map of configuration entries')
        from .values import validate_value
        conf = dict(b.get('configuration') or {})
        for k, v in sorted(values.items()):
            if k not in decl:
                raise _bad('MODEL.INVALID_VALUE', entry=k, reason='the Buk declares no such configuration entry')
            conf[k] = None if v is None else validate_value(decl[k]['type'], decl[k].get('constraints'), v)
        self._buk_internal = True
        try:
            res = self.commit(branch, [{'op': 'update', 'object_id': rid, 'base': o['head'],
                                        'body': {'configuration': conf}}],
                              {'initiator': i.get('principal') or self.DEFAULT_PRINCIPAL})
        finally:
            self._buk_internal = False
        out = self.buk_info({'branch': branch, 'buk': b['name']})
        out['cseq'] = res['cseq']
        return out

    # ---- genesis (FR-PKG-071, -073) and verification (STD-PKG-050) ----

    def buk_bootstrap(self, i):
        """The bootstrap of a VAE installs its embedded Buks on `main` by platform commits."""
        arch = i.get('archive')
        m = check_archive(arch)
        check_signature(arch, self.buk_publishers, self.now)
        st = self._state('main')[0]
        cur = self._buk_records(st).get(m['name'])
        if cur is not None:
            if cur[2]['archive_root'] == arch['root']:
                return {'buk': m['name'], 'version': m['version'], 'status': 'unchanged'}
            raise _bad('TXN.ALREADY_EXISTS', buk=m['name'], version=cur[2]['version'])
        installed = self._buk_installed(st)
        lock = self._buk_lock(m, arch, [], installed)
        prep = self._buk_changes(st, arch, None, 'main')
        self._buk_check_assets(arch, prep['decls'])
        applied = self._buk_apply('main', arch, prep, lock, 'install', None, self.node_did()['id'])
        return {'buk': m['name'], 'version': m['version'], 'status': 'installed', 'cseq': applied['cseq']}

    def buk_verify(self, i):
        from . import classes as cl
        try:
            return self._buk_verify_do(i)
        finally:
            cl.CUSTOM_TYPES = dict(self.value_types)

    def _buk_verify_do(self, i):
        """`buk_verify {archive, previous, dependencies, publishers}`: the signed verification
        record of an archive, made in a clean VAE; the same inputs give the same record."""
        arch = i.get('archive')
        checks = []

        def check(name, fn):
            try:
                findings = fn() or []
            except BpaError as e:
                d = e.detail if isinstance(e.detail, dict) else {}
                findings = d.get('findings') or [dict({'code': e.code}, **{k: v for k, v in d.items()
                                                                            if isinstance(v, (str, int, list))})]
            checks.append({'name': name, 'result': 'pass' if not findings else 'fail', 'findings': findings})
            return not findings

        publishers = {d['id']: d for d in i.get('publishers') or []} or self.buk_publishers
        sound = check('archive', lambda: check_archive(arch) and None)
        if sound:
            m = arch['manifest']
            check('signature', lambda: check_signature(arch, publishers, self.now) and None)
            check('abi', lambda: None if abi_compatible(m['abi']) else [{'declared': m['abi'], 'abi': ABI}])
            check('capabilities', lambda: self._buk_capabilities(arch))
            check('documentation', lambda: self._buk_documentation(arch))
            from .store import Store
            clean = Store()
            clean.load_genesis([])
            clean.now = self.now
            clean.buk_publishers = copy.deepcopy(publishers)
            state = {}

            def prepare():
                for a in list(i.get('dependencies') or []) + ([i['previous']] if i.get('previous') else []):
                    clean.buk_bootstrap({'archive': a})
                clean.create_branch('sandbox/verify', 'main')
                state['lock'] = clean._buk_lock(m, arch, [], clean._buk_installed(clean._state('sandbox/verify')[0]))

            def install():
                rec = clean._buk_records(clean._state('sandbox/verify')[0]).get(m['name'])
                t = {'archive': arch, 'action': 'upgrade' if rec else 'install',
                     'from_version': rec[2]['version'] if rec else None}
                clean._buk_one('sandbox/verify', t, state['lock'], None, clean.node_did()['id'], 'sandbox')
            check('namespaces', lambda: self._buk_ns(arch))
            ok = check('dependencies', prepare)
            ok = ok and check('lenses', install)
            ok = ok and check('logic', lambda: clean._buk_logic('sandbox/verify', arch))
            if ok:
                check('scenarios', lambda: clean._buk_scenarios('sandbox/verify', arch))
            else:
                for n in ('lenses', 'logic', 'scenarios'):
                    if not any(c['name'] == n for c in checks):
                        checks.append({'name': n, 'result': 'fail', 'findings': [{'reason': 'not run'}]})
        root = arch.get('root') if isinstance(arch, dict) else None
        m = arch.get('manifest') if isinstance(arch, dict) and isinstance(arch.get('manifest'), dict) else {}
        body = {'archive_root': root, 'name': m.get('name'), 'version': m.get('version'), 'verifier_version': VERIFIER,
                'abi': ABI, 'checks': checks,
                # 1.0-rc12 (finding DM-1): what the archive was verified over
                'previous_root': (i.get('previous') or {}).get('root') if isinstance(i.get('previous'), dict) else None,
                'dependency_roots': sorted(a.get('root') for a in i.get('dependencies') or []
                                           if isinstance(a, dict) and isinstance(a.get('root'), str)),
                'status': 'verified' if all(c['result'] == 'pass' for c in checks) else 'not_verified',
                'verified_by': self.node_did()['id']}
        rec = dict(body)
        rec['record_id'] = content_id('ubos.chunk.v1', {'buk_verification': body})
        rec['signature'] = self._node_sign(rec['record_id'], 'notary')
        return rec

    def _buk_ns(self, arch):
        owned = arch['manifest']['namespaces']
        return [{'path': x['path'], 'namespace': arch['content'][x['path']].get('namespace')}
                for x in arch['items'] if x['kind'] == 'class'
                and not in_namespaces(arch['content'][x['path']].get('namespace', ''), owned)]

    def _buk_capabilities(self, arch):
        """The capabilities the logic of a Buk uses are those its manifest requests."""
        asked = set(arch['manifest']['capabilities'])
        out = []
        for x in arch['items']:
            c = arch['content'][x['path']]
            if x['kind'] == 'object' and c['class'] == 'Logic':
                missing = sorted(set(c['body'].get('capabilities') or []) - asked)
                if missing:
                    out.append({'path': x['path'], 'missing': missing})
        return out

    def _buk_documentation(self, arch):
        out = []
        for x in arch['items']:
            c = arch['content'][x['path']]
            if x['kind'] != 'class':
                continue
            if not c.get('description') or not c.get('label'):
                out.append({'path': x['path'], 'reason': 'a class has a label and a description'})
            for f in c.get('fields') or []:
                if not f.get('description') or not f.get('label'):
                    out.append({'path': x['path'], 'field': f.get('name'),
                                'reason': 'a field has a label and a description'})
        return out

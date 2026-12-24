#!/usr/bin/env python3
"""Build a BPA release into standard/ from the specification (DEC-032, DSN-BPA-001).

Steps:
  1. read the clause catalogue of docs/50-system/30-standard and the release scope
     (standard/release/<version>/scope.json);
  2. write the clauses in scope to standard/spec/<file>.md (never edited by hand);
  3. write a JSON Schema for every DAT-* block named by a clause in scope to
     standard/spec/schemas/;
  4. check every vector in standard/vectors/: canonical JSON, DAT-ConformanceVector members,
     ID inside the VER-CONF range of its first clause, clauses in scope, known operations,
     and replay on the reference oracle;
  5. write the coverage report (MUST clauses with a VER-CONF range that have a vector);
  6. write the manifest of SHA-256 hashes of every released file.
Since 1.0-rc12 (DEC-117, STD-CONF-006) a scope may list optional parts: clauses that are not
part of BPA 1.0. They are written to standard/spec/parts/<part>.md, their schemas to
standard/spec/parts/schemas/, and the coverage report and the manifest count them and their
vectors apart from the release; a vector that names a clause of a part is a vector of the part.
A **final release** (BPA 1.0, DEC-126 item 4, DEC-129) states `final: {candidate, tag}` in its
scope: it is the named release candidate released. The builder checks that its clauses and
parts are those of the candidate, that every schema and every vector is the file the candidate
released (same path, same SHA-256, none added, none left out) and that the tag is
`bpa-v<version>`; the manifest states `status: final`, the candidate and the tag. A scope
without `final` is a release candidate.
Prints `errors: N`; exits non-zero on errors.

Usage: python3 standard/tools/build_release.py [version]
"""
import hashlib
import json
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from bpa.canon import canonical, content_id    # noqa: E402
from bpa.ops import OPERATIONS, run_vector     # noqa: E402
from bpa.spec import clauses, REPO, STD_DIR    # noqa: E402
from bpa.scope import rule_scope, rule_parts, clause_part    # noqa: E402

STD = os.path.join(REPO, 'standard')
VECTOR_REQUIRED = ('id', 'clauses', 'profile', 'polarity', 'setup', 'steps', 'description')
VECTOR_MEMBERS = set(VECTOR_REQUIRED) | {'determinism', 'tags'}
TYPE_SCHEMA = {
    'text': {'type': 'string'}, 'integer': {'type': ['integer', 'string']}, 'boolean': {'type': 'boolean'},
    'decimal': {'type': 'string', 'pattern': r'^-?(0|[1-9][0-9]*)(\.[0-9]+)?$'},
    'date': {'type': 'string', 'pattern': r'^[0-9]{4}-[0-9]{2}-[0-9]{2}$'},
    'instant': {'type': 'string', 'pattern': r'^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}\.[0-9]{6}Z$'},
    'period': {'type': 'object', 'required': ['from', 'to']}, 'list': {'type': 'array'},
    'map': {'type': 'object'}, 'composite': {'type': 'object'}, 'json': {}, 'reference': {'type': 'string'},
    'enum': {'type': 'string'}, 'money': {'type': 'object', 'required': ['amount', 'currency']},
}
FIELD = re.compile(r'^  ([a-z_]+): \{ type: ([a-z_]+), required: (true|false), description: "(.*)" \}$')


def std_files():
    """Markdown files of the standard, with subfolders, as paths relative to STD_DIR."""
    out = []
    for dirpath, _, names in os.walk(STD_DIR):
        out += [os.path.relpath(os.path.join(dirpath, n), STD_DIR) for n in names if n.endswith('.md')]
    return sorted(out)


def dat_blocks():
    out = {}
    for f in std_files():
        text = open(os.path.join(STD_DIR, f), encoding='utf-8').read()
        for block in re.findall(r'```yaml\n(.*?)```', text, re.S):
            name = None
            for line in block.splitlines():
                m = re.match(r'^(DAT-[A-Za-z0-9]+):$', line)
                if m:
                    name = m.group(1)
                    out[name] = []
                    continue
                m = FIELD.match(line)
                if m and name:
                    out[name].append(m.groups())
    return out


def json_schema(name, fields):
    props, req = {}, []
    for member, type_, required, desc in fields:
        p = dict(TYPE_SCHEMA.get(type_, {}))
        values = [v.strip() for v in desc.split('|')]
        if type_ == 'enum' and len(values) > 1 and all(re.fullmatch(r'[a-z0-9_-]+', v) for v in values):
            p['enum'] = values
        p['description'] = desc
        props[member] = p
        if required == 'true':
            req.append(member)
    return {'$schema': 'https://json-schema.org/draft/2020-12/schema', '$id': name, 'title': name,
            'type': 'object', 'properties': props, 'required': req}


def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, 'w', encoding='utf-8') as fh:
        fh.write(text)


def main():
    version = sys.argv[1] if len(sys.argv) > 1 else '1.0'
    rel = os.path.join(STD, 'release', version)
    scope_doc = json.load(open(os.path.join(rel, 'scope.json')))
    cat = clauses()
    scope = ['STD-%s-%s' % (a, n) for a, ns in scope_doc['clauses'].items() for n in ns]
    errors = [('scope', 'unknown clause %s' % c) for c in scope if c not in cat]
    scope = [c for c in scope if c in cat]
    ruled = rule_scope(cat, scope_doc, STD)
    if ruled is not None:
        for c in sorted(set(ruled) - set(scope)):
            errors.append(('scope', '%s is required by the scope rule but missing' % c))
        for c in sorted(set(scope) - set(ruled)):
            errors.append(('scope', '%s is not given by the scope rule' % c))
    # optional parts (STD-CONF-006): the Part line of a clause, scope.json and the rule agree
    part_of = {}
    for name, cs in scope_doc.get('parts', {}).items():
        for c in cs:
            if c in part_of or c not in scope:
                errors.append(('scope', 'part %s: %s is listed twice or is not in the scope' % (name, c)))
            part_of[c] = name
    if 'parts' in scope_doc:
        for c in scope:
            stated = clause_part(cat[c])
            if stated != part_of.get(c):
                errors.append(('scope', '%s: the clause states the part %s, scope.json %s' % (c, stated, part_of.get(c))))
        ruled_parts = rule_parts(cat, scope_doc, STD, scope)
        if ruled_parts is not None:
            for c in sorted(ruled_parts - set(part_of)):
                errors.append(('scope', '%s is an optional part by the scope rule but not listed as one' % c))
            for c in sorted(set(part_of) - ruled_parts):
                errors.append(('scope', '%s is listed as an optional part but the scope rule keeps it' % c))
    parts = sorted(set(part_of.values()))
    core = [c for c in scope if c not in part_of]
    # a final release has the clauses and parts of its candidate (DEC-126 item 4)
    final = scope_doc.get('final')
    candidate = None
    if final:
        cand_dir = os.path.join(STD, 'release', final['candidate'])
        cand_scope = json.load(open(os.path.join(cand_dir, 'scope.json')))
        candidate = json.load(open(os.path.join(cand_dir, 'manifest.json')))
        if 'rc' in scope_doc['version'] or not cand_scope['version'].startswith(scope_doc['version'] + '-rc'):
            errors.append(('final', '%s is not a candidate of %s' % (cand_scope['version'], scope_doc['version'])))
        if final.get('tag') != 'bpa-v' + scope_doc['version']:
            errors.append(('final', 'the tag of %s is bpa-v%s' % (scope_doc['version'], scope_doc['version'])))
        for k in ('profiles', 'clauses', 'parts'):
            if scope_doc.get(k) != cand_scope.get(k):
                errors.append(('final', '%s differ from those of %s' % (k, final['candidate'])))

    # 2. clauses
    spec_dir = os.path.join(STD, 'spec')
    for dirpath, _, names in os.walk(spec_dir):
        for f in names:
            if f.endswith('.md'):
                os.remove(os.path.join(dirpath, f))
    by_file = {}
    for c in core:
        by_file.setdefault(cat[c]['file'], []).append(c)
    for f, cs in sorted(by_file.items()):
        src = open(os.path.join(STD_DIR, f), encoding='utf-8').read()
        title = next(l[2:] for l in src.splitlines() if l.startswith('# '))
        body = ['# %s' % title, '',
                '> BPA %s. Generated by `standard/tools/build_release.py` from `docs/50-system/30-standard/%s`;'
                ' do not edit. Clauses outside this release are omitted.' % (scope_doc['version'], f), '']
        body += [cat[c]['block'] for c in cs]
        write(os.path.join(spec_dir, f), '\n'.join(body))
    for name in parts:
        cs = [c for c in scope if part_of.get(c) == name]
        body = ['# BPA optional part — %s' % name, '',
                '> BPA %s, optional part `%s` (STD-CONF-006): not part of BPA 1.0. Generated by'
                ' `standard/tools/build_release.py` from `docs/50-system/30-standard/`; do not edit.'
                % (scope_doc['version'], name), '']
        body += [cat[c]['block'] for c in cs]
        write(os.path.join(spec_dir, 'parts', name.lower() + '.md'), '\n'.join(body))

    # 3. schemas
    dats = dat_blocks()
    schema_dir = os.path.join(spec_dir, 'schemas')
    part_schema_dir = os.path.join(spec_dir, 'parts', 'schemas')
    for d in (schema_dir, part_schema_dir):
        if os.path.isdir(d):
            for f in os.listdir(d):
                os.remove(os.path.join(d, f))

    def named(cs):
        out = set()
        for c in cs:
            m = re.search(r'\*\*Grammar / Schema:\*\*(.*)', cat[c]['block'])
            out |= set(re.findall(r'`(DAT-[A-Za-z0-9]+)`', m.group(1) if m else ''))
        return out
    wanted = sorted(named(core))
    part_wanted = sorted(named(part_of) - set(wanted))      # schemas only optional parts name
    for d in wanted + part_wanted:
        if d not in dats:
            errors.append(('schema', '%s has no YAML block' % d))
            continue
        write(os.path.join(schema_dir if d in wanted else part_schema_dir, d + '.schema.json'),
              json.dumps(json_schema(d, dats[d]), indent=2, sort_keys=True) + '\n')

    # 4. vectors; those a later release supersedes stay as released and are left out (DEC-067)
    vec_dir = os.path.join(STD, 'vectors')
    vectors = []
    superseded = set()
    sup_path = os.path.join(vec_dir, 'superseded.txt')
    if os.path.exists(sup_path):
        superseded = {l.split()[0] for l in open(sup_path, encoding='utf-8') if l.strip() and not l.startswith('#')}
    for prof in sorted(os.listdir(vec_dir)):
        pdir = os.path.join(vec_dir, prof)
        if not os.path.isdir(pdir):
            continue
        for f in sorted(os.listdir(pdir)):
            path = os.path.join(pdir, f)
            raw = open(path, encoding='utf-8').read()
            v = json.loads(raw)
            if v.get('id') in superseded:
                continue
            vectors.append(v)
            where = 'vectors/%s/%s' % (prof, f)
            if raw != canonical(v) + '\n':
                errors.append((where, 'not canonical JSON'))
            missing = [k for k in VECTOR_REQUIRED if k not in v]
            extra = set(v) - VECTOR_MEMBERS
            if missing or extra:
                errors.append((where, 'members missing %s, unknown %s' % (missing, sorted(extra))))
                continue
            if f != v['id'] + '.json' or prof != v['profile'].lower():
                errors.append((where, 'file name or folder does not match id/profile'))
            first = v['clauses'][0]
            for c in v['clauses']:
                if c not in scope:
                    errors.append((where, '%s is not in release %s' % (c, version)))
            rngs = cat.get(first, {}).get('ranges') or []
            num = int(v['id'].split('-')[-1])
            if not any(lo <= num <= hi for lo, hi in rngs):
                errors.append((where, 'id outside the VER-CONF range of %s' % first))
            if cat.get(first, {}).get('profile') != v['profile']:
                errors.append((where, 'profile differs from the clause profile'))
            for s in v['setup'] + v['steps']:
                if s['op'] not in OPERATIONS:
                    errors.append((where, 'unknown operation %s' % s['op']))
            for label, problem in run_vector(v):
                errors.append((where, 'replay %s: %s' % (label, problem)))
    ids = [v['id'] for v in vectors]
    if len(set(ids)) != len(ids):
        errors.append(('vectors', 'duplicate ids'))

    # 5. coverage; a vector that names a clause of an optional part is a vector of the part
    #    (the first part its clauses name) and does not count for the release (STD-CONF-006)
    vector_part = {}
    for v in vectors:
        ps = [part_of[c] for c in v['clauses'] if c in part_of]
        if ps:
            vector_part[v['id']] = ps[0]
    all_vectors = vectors
    vectors = [v for v in all_vectors if v['id'] not in vector_part]
    covered = {}
    for v in vectors:
        for c in v['clauses']:
            covered.setdefault(c, []).append(v['id'])
    part_covered = {}
    for v in all_vectors:
        if v['id'] in vector_part:
            for c in v['clauses']:
                part_covered.setdefault(c, []).append(v['id'])
    lines = ['# BPA %s — Coverage report' % scope_doc['version'], '',
             '> Generated by `standard/tools/build_release.py`. MET-QUAL-003 counts the MUST clauses of the',
             '> release that have a VER-CONF range; clauses without one (vector format, adapter, runner,',
             '> error registry) are verified by inspection (VER-INSP-9000).', '',
             '| Profile | MUST clauses with a range | Covered | Coverage | Vectors | Prototype vectors |',
             '|---|---|---|---|---|---|']
    total_m = total_c = 0
    for prof in scope_doc['profiles']:
        ms = [c for c in core if cat[c]['profile'] == prof and cat[c]['must'] and cat[c]['range']]
        cv = [c for c in ms if c in covered]
        nv = [v for v in vectors if v['profile'] == prof]
        npv = [v for v in nv if 'prototype' in v.get('tags', [])]
        total_m += len(ms)
        total_c += len(cv)
        lines.append('| %s | %d | %d | %s | %d | %d |' % (prof, len(ms), len(cv),
                                                       '%.0f%%' % (100.0 * len(cv) / len(ms)) if ms else '—', len(nv), len(npv)))
    pct = 100.0 * total_c / total_m if total_m else 0
    lines.append('| **All** | **%d** | **%d** | **%.0f%%** | **%d** | **%d** |' % (
        total_m, total_c, pct, len(vectors), sum(1 for v in vectors if 'prototype' in v.get('tags', []))))
    lines += ['', '## Clauses', '', '| Clause | Profile | MUST | Vectors |', '|---|---|---|---|']
    for c in core:
        ids_ = covered.get(c, [])
        rng = 'no range' if not cat[c]['range'] else (
            '%d (%s…%s)' % (len(ids_), ids_[0], ids_[-1]) if ids_ else '**none**')
        lines.append('| %s | %s | %s | %s |' % (c, cat[c]['profile'], 'yes' if cat[c]['must'] else 'no', rng))
    if parts:
        lines += ['', '## Optional parts', '',
                  '> Clauses that are not part of BPA 1.0 (STD-CONF-006, DEC-117). They and their vectors are not',
                  '> counted above; an implementation may claim a part in addition to a profile.', '',
                  '| Part | Clauses | MUST clauses with a range | Covered | Vectors |', '|---|---|---|---|---|']
        for name in parts:
            cs = [c for c in scope if part_of.get(c) == name]
            ms = [c for c in cs if cat[c]['must'] and cat[c]['range']]
            lines.append('| %s | %d | %d | %d | %d |' % (
                name, len(cs), len(ms), len([c for c in ms if c in part_covered]),
                sum(1 for p in vector_part.values() if p == name)))
        lines += ['', '| Clause | Part | Profile | MUST | Vectors |', '|---|---|---|---|---|']
        for c in scope:
            if c in part_of:
                ids_ = part_covered.get(c, [])
                rng = 'no range' if not cat[c]['range'] else (
                    '%d (%s…%s)' % (len(ids_), ids_[0], ids_[-1]) if ids_ else '**none**')
                lines.append('| %s | %s | %s | %s | %s |' % (c, part_of[c], cat[c]['profile'],
                                                             'yes' if cat[c]['must'] else 'no', rng))
    write(os.path.join(rel, 'coverage.md'), '\n'.join(lines) + '\n')

    # 6. manifest
    files = []
    for root in ('spec', 'vectors'):
        for dirpath, _, names in os.walk(os.path.join(STD, root)):
            for n in sorted(names):
                if n == '.gitkeep' or n[:-5] in superseded:
                    continue
                p = os.path.join(dirpath, n)
                files.append({'path': os.path.relpath(p, STD).replace(os.sep, '/'),
                              'sha256': hashlib.sha256(open(p, 'rb').read()).hexdigest()})
    for n in ('scope.json', 'coverage.md', 'notes.md'):
        p = os.path.join(rel, n)
        if not os.path.exists(p):
            continue
        files.append({'path': os.path.relpath(p, STD).replace(os.sep, '/'),
                      'sha256': hashlib.sha256(open(p, 'rb').read()).hexdigest()})
    files.sort(key=lambda x: x['path'])
    if final:
        # every schema and vector is the file the candidate released
        def frozen(fs):
            return {f['path']: f['sha256'] for f in fs if f['path'].startswith('vectors/')
                    or '/schemas/' in f['path']}
        was, now = frozen(candidate['files']), frozen(files)
        for path in sorted(set(was) | set(now)):
            if was.get(path) != now.get(path):
                errors.append(('final', '%s is %s in %s' % (
                    path, 'not' if path not in was else 'another file' if path in now else 'only', final['candidate'])))
        if candidate.get('parts') != {name: {'clauses': [c for c in scope if part_of.get(c) == name],
                                             'vectors': sorted(i for i, p in vector_part.items() if p == name)}
                                      for name in parts}:
            errors.append(('final', 'the optional parts differ from those of %s' % final['candidate']))
    manifest = {'standard': 'BPA', 'version': scope_doc['version'], 'profiles': scope_doc['profiles'],
                'clauses': len(core), 'vectors': len(vectors), 'files': files}
    if 'parts' in scope_doc:
        manifest['parts'] = {name: {'clauses': [c for c in scope if part_of.get(c) == name],
                                    'vectors': sorted(i for i, p in vector_part.items() if p == name)}
                             for name in parts}
    if final:
        manifest.update({'status': 'final', 'candidate': candidate['version'], 'tag': final['tag']})
    manifest['content_id'] = content_id('ubos.pack.v1', {k: manifest[k] for k in ('standard', 'version', 'files')})
    write(os.path.join(rel, 'manifest.json'), json.dumps(manifest, indent=2, sort_keys=True) + '\n')

    print('BPA %s: clauses %d, schemas %d, vectors %d, MUST coverage %d/%d (%.0f%%)' % (
        scope_doc['version'], len(core), len(wanted), len(vectors), total_c, total_m, pct))
    if parts:
        print('optional parts: %d (%s), clauses %d, schemas %d, vectors %d' % (
            len(parts), ', '.join(parts), len(part_of), len(part_wanted), len(vector_part)))
    for where, msg in errors:
        print('ERROR', where, msg)
    print('errors: %d' % len(errors))
    return 1 if errors else 0


if __name__ == '__main__':
    sys.exit(main())

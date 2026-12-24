#!/usr/bin/env python3
"""PH-2 traceability report with evidence (VER-INSP-9501, EXIT-2-15; PH-2 step 23b, DEC-113).

Writes `verify/reports/ph2-23/traceability.md`. It joins

- the traceability of the system volume (the loaders of `docs/tools/gen_results.py`, which
  `docs/tools/gen_traceability.py` uses for the generated UBS-VER-23): the standard clauses and
  design items that realise a requirement, their suites, and the verification items that name it;
- the verification items of the volume (`docs/50-system/60-verification/1*-items-*.md`): suite,
  phase and the **Evidence** field;
- the results of the step-23 reruns: `verify/reports/ph2-23/results.json` (a result and the
  evidence paths per verification item, per suite and per test program; the PH-1 regression
  table), the two signed conformance reports and the two logs of the workspace tests.

A requirement has **passing evidence** when at least one of these passed at step 23 by a
verification method the requirement states:

(a) a verification item of PH-2 that names the requirement (its method is the second part of
    its ID) with the result `passed`;
(b) for the method CONF: a standard clause that satisfies the requirement, has at least one
    vector in the kernel's claim, and whose claimed vectors all pass on both backends;
(c) a test target (`crates/*/tests/*.rs`, method CONF) or a suite program
    (`crates/*/src/bin/*.rs`, the methods `results.json` gives it) whose source names the
    requirement and which passed at step 23 — a test target in both workspace runs.

Otherwise its evidence is **incomplete**: `other method` when one of (a)–(c) passed but by a
method the requirement does not state, `none` when nothing passed. A PH-1 regression suite
that merely belongs to the system of a design item does not count (unlike `gen_results.py`
for PH-1): it was written before the requirement was built.

The script checks its inputs: every path an Evidence field or `results.json` names must exist,
and every test file the Evidence field of a passed PH-2 item names must have passed in both
workspace runs of step 23. A violation is an error (exit status 1).

Usage: python3 verify/tools/trace_ph2.py [--check]
  --check   compare with the file on disk instead of writing it
"""
import collections
import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, os.path.join(REPO, 'docs', 'tools'))
import gen_results as gr  # noqa: E402
import gen_traceability as gt  # noqa: E402
sys.path.insert(0, HERE)
import conf_compare  # noqa: E402

DIR = os.path.join(REPO, 'verify', 'reports', 'ph2-23')
OUT = os.path.join(DIR, 'traceability.md')
RESULTS = os.path.join(DIR, 'results.json')
PHASE = 'PH-2'
ITEM = gt.VER
PATH = re.compile(r'`((?:verify|crates|standard|buks|docs)/[^`\s]*)`')
TEST = re.compile(r'crates/[\w-]+/tests/\w+\.rs')
MOVED = re.compile(r'\*\*Phase note:\*\* Moved from (PH-\d) to PH-\d by DEC-(\d{3})')
ACCEPTED_BY = 115  # the decision that accepted PH-2
ACCEPTED_RELEASE = '1.0-rc11'  # the release the kernel claimed at the acceptance
CLAIM = os.path.join(REPO, 'verify', 'tools', 'ph2_claim.json')  # the claim of the kernel at the acceptance


def items():
    """Verification item → (title, suite, phase, evidence text)."""
    out = {}
    for rel, text in gt.files():
        if not re.match(r'60-verification/1\d-items', rel):
            continue
        for m in ITEM.finditer(text):
            body = m.group(3)
            suite = re.search(r'\*\*Suite:\*\* (SUITE-[A-Z0-9-]+)', body)
            phase = re.search(r'\*\*Phase:\*\* (PH-\d)', body)
            phase = phase.group(1) if phase else ''
            # PH-2 is accepted (DEC-115): an item counts in the phase it had at the acceptance.
            # A later decision that moves it leaves a phase note "Moved from PH-a to PH-b by
            # DEC-nnn"; the earliest such decision after the acceptance gives the phase.
            later = [(int(d), ph) for ph, d in MOVED.findall(body) if int(d) > ACCEPTED_BY]
            if later:
                phase = min(later)[1]
            out[m.group(1)] = (m.group(2).strip(), suite.group(1) if suite else '',
                               phase, gt.field(body, 'Evidence'))
    return out


def test_runs():
    """Test target → passed on both backends in one set of workspace runs of step 23 (the logs
    of `cargo test` of 23a, `workspace-tests-*.txt`, and of the closing round 23d,
    `23d-workspace-tests-*.txt`)."""
    passed = {}
    for prefix in ('', '23d-'):
        seen = collections.defaultdict(list)
        for backend in ('memory', 'postgres'):
            path = os.path.join(DIR, 'runs', '%sworkspace-tests-%s.txt' % (prefix, backend))
            if not os.path.exists(path):
                continue
            target = None
            for line in open(path, encoding='utf-8', errors='replace'):
                m = re.match(r'\s+Running (\S+) \(', line)
                if m:
                    target = m.group(1)
                    continue
                m = re.match(r'test result: (\w+)\. (\d+) passed; (\d+) failed', line)
                if m and target:
                    seen[target].append(m.group(1) == 'ok' and m.group(3) == '0' and int(m.group(2)) > 0)
                    target = None
        for t, v in seen.items():
            passed[t] = passed.get(t, False) or (len(v) == 2 and all(v))
    return passed


def method(ver):
    return ver.split('-')[1]


def main():
    errors = []
    reqs, dsns, vers, stds, suites = gr.load()
    cov = gr.coverage(reqs, dsns, vers, stds, suites)
    its = items()
    res = json.load(open(RESULTS, encoding='utf-8'))
    r_items = res['items']
    tests = test_runs()

    def exists(p):
        return os.path.exists(os.path.join(REPO, p.rstrip('/')))

    for kind, table in (('item', r_items),):
        for k, v in table.items():
            for p in v.get('evidence', []):
                if not exists(p):
                    errors.append('%s %s: evidence path %s does not exist' % (kind, k, p))
    for v, (_, _, phase, ev) in its.items():
        if phase != PHASE:
            continue
        if v not in r_items:
            errors.append('%s: a PH-2 item without a result in results.json' % v)
            continue
        for p in PATH.findall(ev):
            if not exists(p) and not exists(os.path.join('verify/reports/ph2-7/runs', p)):
                errors.append('%s: its Evidence field names %s, which does not exist' % (v, p))
        if r_items[v]['result'] == 'passed':
            for t in set(TEST.findall(ev)):
                short = t.split('/', 2)[2]
                if not tests.get(short):
                    errors.append('%s: %s did not pass in both workspace runs' % (v, t))

    def item_result(v):
        if v in r_items:
            return r_items[v]['result']
        phase = its.get(v, ('', '', '', ''))[2]
        return 'later (%s)' % phase if phase > PHASE else 'no result'

    # (b) clauses: claimed vectors and their outcomes on both backends
    # PH-2 is accepted: the claim and the clauses are those of the release claimed at the acceptance;
    # vectors a later release supersedes and clauses a later release adds do not change the report.
    # The claim is pinned (DEC-132 item 4): the kernel implements more clauses today, and a vector of
    # the accepted release that names one of them was not in the claim of the acceptance.
    pinned = json.load(open(CLAIM, encoding='utf-8'))
    if pinned['accepted_release'] != ACCEPTED_RELEASE:
        errors.append('%s: not the claim of release %s' % (os.path.relpath(CLAIM, REPO), ACCEPTED_RELEASE))
    _, release, _, claimed, _, _, by_clause = conf_compare.claim(pinned=pinned)
    scope = json.load(open(os.path.join(REPO, 'standard', 'release', ACCEPTED_RELEASE, 'scope.json'), encoding='utf-8'))
    in_scope = {'STD-%s-%s' % (a, n) for a, ns in scope['clauses'].items() for n in ns}
    outcomes = []
    for backend in ('memory', 'postgres'):
        rep = json.load(open(os.path.join(DIR, 'runs', 'conformance-%s.json' % backend), encoding='utf-8'))
        outcomes.append({x['vector']: x['outcome'] for x in rep['results']})
    by_std = collections.defaultdict(list)
    for c, sat in stds.items():
        if c not in in_scope:
            continue
        for r in sat:
            by_std[r].append(c)

    def clause(c):
        vs = by_clause.get(c, set())
        ok = sum(1 for v in vs if all(o.get(v) == 'pass' for o in outcomes))
        return len(vs), ok

    # (c) test targets and suite programs that name a requirement
    programs = res['programs']
    named = collections.defaultdict(list)  # requirement → [(path, methods, passed)]
    for d, _, fs in os.walk(os.path.join(REPO, 'crates')):
        rel = os.path.relpath(d, REPO)
        if '/target' in rel or not (rel.endswith('/tests') or rel.endswith('/src/bin') or '/src/bin/' in rel):
            continue
        for f in sorted(fs):
            if not f.endswith('.rs'):
                continue
            path = os.path.join(rel, f)
            text = open(os.path.join(REPO, path), encoding='utf-8').read()
            ids = set(re.findall(r'\b((?:FR|NR|CR)-[A-Z0-9]+-\d{3})\b', text))
            if rel.endswith('/tests'):
                methods, passed = {'CONF'}, bool(tests.get('tests/' + f))
            elif path in programs:
                methods, passed = set(programs[path]['methods']), programs[path]['result'] == 'passed'
            else:
                continue
            for r in ids:
                named[r].append((path, methods, passed))
    for path, e in programs.items():
        if not exists(path):
            errors.append('program %s does not exist' % path)
        for p in e.get('evidence', []):
            if not exists(p):
                errors.append('program %s: evidence path %s does not exist' % (path, p))

    wanted_reqs = sorted(r for r, v in reqs.items() if v[2] == PHASE)
    rows, incomplete = [], []
    counts = collections.Counter()
    sources = collections.Counter()
    for r in wanted_reqs:
        title, prio, _, methods = reqs[r]
        _, vs = cov[r]
        good, other = [], []  # (label, evidence paths)
        for v in vs:
            if item_result(v) == 'passed':
                (good if method(v) in methods else other).append((v, r_items[v].get('evidence', [])[:2], 'a'))
        cl = []
        for c in sorted(by_std.get(r, [])):
            n_c, ok_c = clause(c)
            cl.append('%s %s' % (c, '%d of %d' % (ok_c, n_c) if n_c else 'not claimed'))
            if n_c and ok_c == n_c:
                (good if 'CONF' in methods else other).append((
                    '%s (%d of %d vectors)' % (c, ok_c, n_c),
                    ['verify/reports/ph2-23/runs/conformance-memory.json', 'verify/reports/ph2-23/runs/conformance-postgres.json'], 'b'))
        prog = []
        for (path, p_methods, passed) in sorted(named.get(r, [])):
            short = path.replace('crates/', '')
            prog.append('`%s` (%s)' % (short, 'passed' if passed else 'not passed'))
            if passed:
                ev = programs[path].get('evidence', []) if path in programs else [
                    'verify/reports/ph2-23/runs/workspace-tests-memory.txt', 'verify/reports/ph2-23/runs/workspace-tests-postgres.txt']
                (good if p_methods & methods else other).append(('`%s`' % short, ev, 'c'))
        if good:
            cls = 'passing'
            for k in {g[2] for g in good}:
                sources[k] += 1
        elif other:
            cls = 'incomplete: other method'
        else:
            cls = 'incomplete: none'
        counts[(prio, cls.split(':')[0])] += 1
        ev = list(dict.fromkeys(p for g in good for p in g[1]))
        cell_items = ', '.join('%s (%s; %s)' % (v, its.get(v, ('', '?', '', ''))[1] or '?', item_result(v))
                               for v in vs) or '—'
        if cls == 'passing':
            cell_ev = 'by ' + ', '.join(g[0] for g in good[:5]) + (' …' if len(good) > 5 else '') + ': ' + ', '.join(
                '`%s`' % e.replace('verify/reports/', '') for e in ev[:4])
        else:
            cell_ev = '**evidence incomplete**' + (
                ' — passed by another method: ' + ', '.join(o[0] for o in other[:4]) if other else '')
        rows.append('| %s | %s | %s | %s | %s | %s | %s | %s |' % (
            r, title, prio, ', '.join(sorted(methods)) or '—', cell_items, ', '.join(cl) or '—',
            ', '.join(prog) or '—', cell_ev))
        if cls != 'passing':
            incomplete.append((r, title, prio, sorted(methods), cls, vs, cl, prog, other))

    n = len(wanted_reqs)
    must = [r for r in wanted_reqs if reqs[r][1] == 'Must']
    L = ['# PH-2 traceability with evidence (VER-INSP-9501, EXIT-2-15)', '',
         '> Generated by `verify/tools/trace_ph2.py` from the traceability of the system volume',
         '> (UBS-VER-23), the verification items (UBS-VER-12) and the results of the step-23 reruns',
         '> (`verify/reports/ph2-23/results.json`). Do not edit by hand; edit `results.json` or the',
         '> items and run the script.', '',
         '## 1. Method', '',
         '- The requirements are those whose **Phase** is PH-2 after DEC-108 and DEC-114 (%d; %d Must).' % (n, len(must)),
         '- A requirement has **passing evidence** when one of these passed at step 23 by a verification',
         '  method the requirement states:',
         '  - (a) a verification item of PH-2 that names it in **Verifies**, with the result `passed` (§5);',
         '    the method of an item is the second part of its ID;',
         '  - (b) for the method CONF, a standard clause that satisfies it (STD **Satisfies**), has vectors in',
         '    the claim of the kernel and whose claimed vectors all pass in memory and on PostgreSQL',
         '    (`conformance.md`);',
         '  - (c) a test target `crates/*/tests/*.rs` (method CONF) or a suite program (§6, with the methods of',
         '    its suite) whose source names the requirement and which passed — a test target in both',
         '    workspace runs.',
         '- **Evidence incomplete:** `other method` — one of (a)–(c) passed, but by a method the requirement',
         '  does not state (for example a CONF test for a FAULT requirement); `none` — nothing passed.',
         '- A PH-1 suite that only belongs to the system of a design item is not counted (stricter than the',
         '  PH-1 report `verify/reports/exit-1-20/`): it was written before the requirement was built.',
         '- The coverage is by item, clause and test, not a review of every acceptance criterion. Open parts',
         '  that an item records in its Evidence field are named in §5.', '',
         '## 2. Summary', '',
         '| Priority | Requirements | Passing evidence | Evidence incomplete |', '|---|---|---|---|']
    for prio in ('Must', 'Should', 'Could'):
        tot = sum(1 for r in wanted_reqs if reqs[r][1] == prio)
        if tot:
            L.append('| %s | %d | %d | %d |' % (prio, tot, counts[(prio, 'passing')], counts[(prio, 'incomplete')]))
    L += ['| all | %d | %d | %d |' % (n, sum(c for (p, k), c in counts.items() if k == 'passing'),
                                     sum(c for (p, k), c in counts.items() if k == 'incomplete')), '']
    inc_must = [x for x in incomplete if x[2] == 'Must']
    L += ['Passing evidence by source (a requirement can have several): (a) verification items %d, (b) claimed'
          % sources['a'], 'clauses of BPA %s %d, (c) tests and suite programs naming the requirement %d.' % (
              release, sources['b'], sources['c']), '',
          '## 3. Must requirements with incomplete evidence (%d of %d)' % (len(inc_must), len(must)), '']

    def inc_table(xs):
        out = ['| Requirement | Title | Stated methods | Class | Items (result) | Clauses (claimed vectors passing) | Tests and programs | Assessment |',
               '|---|---|---|---|---|---|---|---|']
        for (r, title, _, methods, cls, vs, cl, prog, other) in xs:
            out.append('| %s | %s | %s | %s | %s | %s | %s | %s |' % (
                r, title, ', '.join(methods) or '—', cls.split(': ')[1],
                ', '.join('%s (%s)' % (v, item_result(v)) for v in vs) or '—', ', '.join(cl) or '—',
                ', '.join(prog) or '—', res.get('assessments', {}).get(r, '—')))
            if r not in res.get('assessments', {}):
                errors.append('%s: incomplete evidence without an assessment in results.json' % r)
        return out + ['']

    L += inc_table(inc_must) if inc_must else ['None.', '']
    inc_other = [x for x in incomplete if x[2] != 'Must']
    L += ['### Should requirements with incomplete evidence (%d)' % len(inc_other), '']
    L += inc_table(inc_other) if inc_other else ['None.', '']
    L += ['## 4. Every PH-2 requirement', '',
          '| Requirement | Title | Priority | Methods | Verification items (suite; result) | Clauses (claimed vectors passing on both backends) | Tests and programs naming it | Evidence |',
          '|---|---|---|---|---|---|---|---|'] + rows + ['']
    L += ['## 5. Verification items of PH-2 at step 23', '',
          '| Item | Title | Suite | Result | Step-23 evidence | Note | Open parts the item records |',
          '|---|---|---|---|---|---|---|']
    for v in sorted(v for v in its if its[v][2] == PHASE):
        title, suite, _, ev = its[v]
        e = r_items.get(v, {})
        m = re.search(r'\bOpen(?: against [^:]+)?: (.*)', ev)
        opened = re.split(r'\. (?:Report|Notes|The run|CI runs)\b', m.group(1))[0].rstrip('.') if m else '—'
        L.append('| %s | %s | %s | %s | %s | %s | %s |' % (
            v, title, suite, e.get('result', 'no result'),
            ', '.join('`%s`' % p.replace('verify/reports/', '') for p in e.get('evidence', [])) or '—',
            e.get('note', ''), opened.replace('|', '\\|')))
    L += ['', '## 6. Suite programs at step 23', '',
          '| Program | Suite | Methods | Result | Evidence |', '|---|---|---|---|---|']
    for path in sorted(programs):
        e = programs[path]
        L.append('| `%s` | %s | %s | %s | %s |' % (
            path, e.get('suite', ''), ', '.join(e['methods']), e['result'],
            ', '.join('`%s`' % p for p in e.get('evidence', [])) or '—'))
    L += ['', 'Test targets (`crates/*/tests/*.rs`) in the two workspace runs: %d targets, %d passed in both.' % (
        len(tests), sum(1 for v in tests.values() if v))]
    L += ['', '## 7. PH-1 regression', '',
          '| Suite or scenario | What ran | Memory | PostgreSQL 16 | Report |', '|---|---|---|---|---|']
    for row in res['regression']:
        L.append('| %s | %s | %s | %s | %s |' % (
            row['suite'], row['what'], row.get('memory', '—'), row.get('postgres', '—'),
            ', '.join('`%s`' % p for p in row.get('evidence', [])) or '—'))
        for p in row.get('evidence', []):
            if not exists(p):
                errors.append('regression %s: evidence path %s does not exist' % (row['suite'], p))
    L += ['', 'Not run at step 23:', '']
    for row in res.get('not_run', []):
        L.append('- **%s** — %s' % (row['what'], row['reason']))
    L.append('')
    text = '\n'.join(L)
    for e in errors:
        print('error: ' + e)
    if '--check' in sys.argv:
        if not os.path.exists(OUT) or open(OUT, encoding='utf-8').read() != text:
            print('error: %s is not current' % os.path.relpath(OUT, REPO))
            errors.append('stale')
    else:
        with open(OUT, 'w', encoding='utf-8') as fh:
            fh.write(text)
    print('PH-2 traceability: %d requirements (%d Must); Must with passing evidence %d, incomplete %d; errors: %d' % (
        n, len(must), counts[('Must', 'passing')], counts[('Must', 'incomplete')], len(errors)))
    sys.exit(1 if errors else 0)


if __name__ == '__main__':
    main()

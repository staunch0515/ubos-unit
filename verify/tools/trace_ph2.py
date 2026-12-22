#!/usr/bin/env python3
"""PH-2 traceability report with evidence (VER-INSP-9501, EXIT-2-15; PH-2 step 23b, DEC-113).

Writes `verify/reports/ph2-23/traceability.md`. It joins

- the traceability of the system volume (the loaders of `docs/tools/gen_results.py`, which
  `docs/tools/gen_traceability.py` uses for the generated UBS-VER-23): the suites that verify a
  requirement's design items and standard clauses, and the verification items that name it;
- the verification items of the volume (`docs/50-system/60-verification/1*-items-*.md`): suite,
  phase and the **Evidence** field;
- the results of the step-23 reruns, `verify/reports/ph2-23/results.json`: a result and an
  evidence path per suite and per verification item, and the PH-1 regression table.

Rules (the PH-1 rules of `gen_results.py`, with the method rule applied to items too):

- an item or suite **counts** for a requirement when it runs one of the verification methods the
  requirement states (the method of an item is the second part of its ID);
- a requirement has **passing evidence** when a counting item of PH-2 or earlier, or a counting
  suite, has the result `passed` in `results.json`;
- otherwise its evidence is **incomplete**: `other method` when something passed but by a method
  the requirement does not state, `none` when nothing passed.

The script checks its inputs: every path an Evidence field or `results.json` names must exist,
and every test file an Evidence field of a passed PH-2 item names must have passed in both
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

DIR = os.path.join(REPO, 'verify', 'reports', 'ph2-23')
OUT = os.path.join(DIR, 'traceability.md')
RESULTS = os.path.join(DIR, 'results.json')
PHASE = 'PH-2'
ITEM = gt.VER
PATH = re.compile(r'`((?:verify|crates|standard|buks|docs)/[^`\s]*)`')
TEST = re.compile(r'crates/[\w-]+/tests/\w+\.rs')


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
            out[m.group(1)] = (m.group(2).strip(), suite.group(1) if suite else '',
                               phase.group(1) if phase else '', gt.field(body, 'Evidence'))
    return out


def test_runs():
    """Test target → passed in every workspace run of step 23 (the logs of `cargo test`)."""
    seen = collections.defaultdict(list)
    for backend in ('memory', 'postgres'):
        path = os.path.join(DIR, 'runs', 'workspace-tests-%s.txt' % backend)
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
    return {t: len(v) == 2 and all(v) for t, v in seen.items()}


def method(ver):
    return ver.split('-')[1]


def main():
    errors = []
    reqs, dsns, vers, stds, suites = gr.load()
    cov = gr.coverage(reqs, dsns, vers, stds, suites)
    by_suite = {s: m for (_, s, m) in suites}
    its = items()
    res = json.load(open(RESULTS, encoding='utf-8'))
    r_suites, r_items = res['suites'], res['items']
    tests = test_runs()

    def exists(p):
        return os.path.exists(os.path.join(REPO, p.rstrip('/')))

    for kind, table in (('suite', r_suites), ('item', r_items)):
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

    def suite_result(s):
        return r_suites.get(s, {}).get('result', 'not run')

    wanted_reqs = sorted(r for r, v in reqs.items() if v[2] == PHASE)
    rows, incomplete = [], []
    counts = collections.Counter()
    for r in wanted_reqs:
        title, prio, _, methods = reqs[r]
        ss, vs = cov[r]
        # coverage() has already kept only the suites that run a stated method
        p_items = [v for v in vs if item_result(v) == 'passed']
        c_items = [v for v in p_items if not methods or method(v) in methods]
        p_suites = [s for s in ss if suite_result(s) == 'passed']
        if c_items or p_suites:
            cls = 'passing'
        elif p_items:
            cls = 'incomplete: other method'
        else:
            cls = 'incomplete: none'
        counts[(prio, cls.split(':')[0])] += 1
        ev = []
        for v in c_items or p_items:
            ev += r_items[v].get('evidence', [])[:2]
        if not c_items:
            for s in p_suites:
                ev += r_suites[s].get('evidence', [])[:1]
        ev = list(dict.fromkeys(ev))
        cell_items = ', '.join('%s (%s; %s)' % (v, its.get(v, ('', '?', '', ''))[1] or '?', item_result(v))
                               for v in vs) or '—'
        cell_suites = ', '.join('%s (%s)' % (s, suite_result(s)) for s in ss) or '—'
        cell_ev = ', '.join('`%s`' % e for e in ev[:4]) if cls == 'passing' else '**evidence incomplete**' + (
            ' — passed by another method: ' + ', '.join(p_items) if p_items else '')
        rows.append('| %s | %s | %s | %s | %s | %s | %s |' % (
            r, title, prio, ', '.join(sorted(methods)) or '—', cell_items, cell_suites, cell_ev))
        if cls != 'passing':
            incomplete.append((r, title, prio, sorted(methods), cls, vs, ss))

    n = len(wanted_reqs)
    must = [r for r in wanted_reqs if reqs[r][1] == 'Must']
    L = ['# PH-2 traceability with evidence (VER-INSP-9501, EXIT-2-15)', '',
         '> Generated by `verify/tools/trace_ph2.py` from the traceability of the system volume',
         '> (UBS-VER-23), the verification items (UBS-VER-12) and the results of the step-23 reruns',
         '> (`verify/reports/ph2-23/results.json`). Do not edit by hand; edit `results.json` or the',
         '> items and run the script.', '',
         '## 1. Method', '',
         '- The requirements are those whose **Phase** is PH-2 after DEC-108.',
         '- Verification items are those that name the requirement in **Verifies**; suites are those',
         '  of the design items and standard clauses that realise it (UBS-VER-23), kept only when the',
         '  suite runs one of the verification methods the requirement states.',
         '- An item counts when its method (the second part of its ID) is one the requirement states.',
         '- **Passing evidence:** a counting item of PH-2, or a counting suite, has the result `passed`',
         '  at step 23, with the report named in the last column.',
         '- **Evidence incomplete:** nothing counting passed. `other method` — an item passed, but by a',
         '  method the requirement does not state (for example CONF for a FAULT requirement);',
         '  `none` — no item and no suite passed.',
         '- The coverage is structural, as in PH-1 (`verify/reports/exit-1-20/` §1): a passing item or',
         '  suite of the right method verifies the requirement; it is not a review of every acceptance',
         '  criterion. Open parts an item records in its Evidence field are in §5.', '',
         '## 2. Summary', '',
         '| Priority | Requirements | Passing evidence | Evidence incomplete |', '|---|---|---|---|']
    for prio in ('Must', 'Should', 'Could'):
        tot = sum(1 for r in wanted_reqs if reqs[r][1] == prio)
        if tot:
            L.append('| %s | %d | %d | %d |' % (prio, tot, counts[(prio, 'passing')], counts[(prio, 'incomplete')]))
    L += ['| all | %d | %d | %d |' % (n, sum(c for (p, k), c in counts.items() if k == 'passing'),
                                     sum(c for (p, k), c in counts.items() if k == 'incomplete')), '']
    inc_must = [x for x in incomplete if x[2] == 'Must']
    L += ['## 3. Must requirements with incomplete evidence (%d of %d)' % (len(inc_must), len(must)), '']
    if inc_must:
        L += ['| Requirement | Title | Stated methods | Class | Items (result) | Counting suites (result) |',
              '|---|---|---|---|---|---|']
        for (r, title, _, methods, cls, vs, ss) in inc_must:
            L.append('| %s | %s | %s | %s | %s | %s |' % (
                r, title, ', '.join(methods) or '—', cls.split(': ')[1],
                ', '.join('%s (%s)' % (v, item_result(v)) for v in vs) or '—',
                ', '.join('%s (%s)' % (s, suite_result(s)) for s in ss) or '—'))
        L.append('')
    else:
        L += ['None.', '']
    inc_other = [x for x in incomplete if x[2] != 'Must']
    L += ['Should requirements with incomplete evidence (%d): %s.' % (
        len(inc_other), ', '.join(x[0] for x in inc_other) or 'none'), '']
    L += ['## 4. Every PH-2 requirement', '',
          '| Requirement | Title | Priority | Methods | Verification items (suite; result) | Counting suites (result) | Evidence |',
          '|---|---|---|---|---|---|---|'] + rows + ['']
    L += ['## 5. Verification items of PH-2 at step 23', '',
          '| Item | Title | Suite | Result | Step-23 evidence | Note |', '|---|---|---|---|---|---|']
    for v in sorted(v for v in its if its[v][2] == PHASE):
        title, suite, _, _ = its[v]
        e = r_items.get(v, {})
        L.append('| %s | %s | %s | %s | %s | %s |' % (
            v, title, suite, e.get('result', 'no result'),
            ', '.join('`%s`' % p for p in e.get('evidence', [])) or '—', e.get('note', '')))
    L += ['', '## 6. Suites at step 23', '',
          '| Suite | Methods | Result | Evidence | Note |', '|---|---|---|---|---|']
    used = sorted({s for r in wanted_reqs for s in cov[r][0]} | set(r_suites))
    for s in used:
        e = r_suites.get(s, {})
        L.append('| %s | %s | %s | %s | %s |' % (
            s, ', '.join(sorted(by_suite.get(s, []))), e.get('result', 'not run'),
            ', '.join('`%s`' % p for p in e.get('evidence', [])) or '—', e.get('note', '')))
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

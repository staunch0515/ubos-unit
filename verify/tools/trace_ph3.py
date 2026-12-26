#!/usr/bin/env python3
"""PH-3 traceability report with evidence (VER-INSP-9502, EXIT-3-13; PH-3 part 8a, DEC-131).

Writes `verify/reports/ph3-8a/traceability.md`. It joins

- the traceability of the system volume (the loaders of `docs/tools/gen_results.py`, which
  `docs/tools/gen_traceability.py` uses for the generated UBS-VER-23): the requirements whose
  **Phase** is PH-3 and the verification items that name each in **Verifies**;
- the verification items of the volume (`docs/50-system/60-verification/1*-items-*.md`): suite,
  phase, environment and the exit criterion each supports;
- `verify/reports/ph3-8a/results.json`: the state of every such item at part 8a, with the paths
  of its evidence and the runs of the regression command that repeat it;
- the report of the regression command (`verify/regression/run.py`): a run that `results.json`
  names for an item must have passed there, and its counts are shown.

States of an item (`results.json`):

- `passed` — its procedure was run in the environment the item states, the pass criterion is met
  and the evidence exists;
- `host` — it passed on the development machine, and the item states the production host as its
  environment: the run on the real host is step 8b (EXIT-3-21);
- `partial` — parts of its procedure are covered by passing tests, but the procedure was not run
  as the item states it or the evidence the item names does not exist;
- `open` — not run.

An item of a later phase is shown as `later (PH-n)` and is not counted. The phase of an item is
the one it had on the PH-3 acceptance build `75c814d` (DEC-137 item 6): a later move to another
phase, stated by a phase note "Moved from PH-a to PH-b by DEC-nnn", is not followed.

A Must requirement is

- **evidenced** when it has items of PH-3 or earlier and every one of them is `passed`;
- **waiting for step 8** when none of its items is `partial` or `open` and at least one is `host`;
- a **gap** otherwise (an item `partial` or `open`, or no item of PH-3 or earlier).

The script checks its inputs: every evidence path must exist, every run named must have passed
in the regression report, every PH-3 item and every item that names a PH-3 requirement needs a
state, and every gap needs an assessment. A violation is an error (exit status 1).

Usage: python3 verify/tools/trace_ph3.py [--check]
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

DIR = os.path.join(REPO, 'verify', 'reports', 'ph3-8a')
OUT = os.path.join(DIR, 'traceability.md')
RESULTS = os.path.join(DIR, 'results.json')
PHASE = 'PH-3'
MOVED = re.compile(r'\*\*Phase note:\*\* Moved from (PH-\d) to PH-\d by DEC-(\d{3})')
BUILT_BEFORE = 137  # the first decision after the PH-3 acceptance build `75c814d` (DEC-137 item 6)
STATES = {'passed': 'passed', 'host': 'passed on the development machine; the real host is step 8b',
          'partial': 'partial', 'open': 'not run'}
CLASSES = ('evidenced', 'waiting for step 8', 'gap')


def items():
    """Verification item → (title, suite, phase, environment, supports)."""
    out = {}
    for rel, text in gt.files():
        if not re.match(r'60-verification/1\d-items', rel):
            continue
        for m in gt.VER.finditer(text):
            body = m.group(3)
            suite = re.search(r'\*\*Suite:\*\* (SUITE-[A-Z0-9-]+)', body)
            phase = re.search(r'\*\*Phase:\*\* (PH-\d)', body)
            phase = phase.group(1) if phase else ''
            # The acceptance of PH-3 runs on the build `75c814d` (DEC-137 item 6): an item counts
            # in the phase it had on that build. A later decision that moves it leaves a phase
            # note "Moved from PH-a to PH-b by DEC-nnn"; the earliest such decision gives the phase.
            later = [(int(d), ph) for ph, d in MOVED.findall(body) if int(d) >= BUILT_BEFORE]
            if later:
                phase = min(later)[1]
            out[m.group(1)] = (m.group(2).strip(), suite.group(1) if suite else '',
                               phase, gt.field(body, 'Environment'),
                               gt.field(body, 'Supports'), gt.expand(gt.field(body, 'Verifies')))
    return out


def main():
    errors = []
    reqs, dsns, vers, stds, suites = gr.load()
    cov = gr.coverage(reqs, dsns, vers, stds, suites)
    its = items()
    res = json.load(open(RESULTS, encoding='utf-8'))
    r_items = res['items']
    reg_path = res['regression']
    reg = json.load(open(os.path.join(REPO, reg_path), encoding='utf-8'))
    reg_dir = os.path.dirname(reg_path)
    runs = {e['id']: e for e in reg['suites']}

    def exists(p):
        return os.path.exists(os.path.join(REPO, p.rstrip('/')))

    def short(p):
        return '`%s`' % p.replace('verify/reports/', '')

    wanted = sorted(r for r, v in reqs.items() if v[2] == PHASE)
    named = sorted({v for r in wanted for v in cov[r][1]} | {v for v in its if its[v][2] == PHASE})
    for v in named:
        phase = its.get(v, ('', '', '', '', '', []))[2]
        if phase > PHASE:
            continue
        e = r_items.get(v)
        if not e:
            errors.append('%s: no state in results.json' % v)
            continue
        if e['state'] not in STATES:
            errors.append('%s: unknown state %s' % (v, e['state']))
        for p in e.get('evidence', []):
            if not exists(p) and os.path.join(REPO, p) != OUT:
                errors.append('%s: evidence path %s does not exist' % (v, p))
        for s in e.get('runs', []):
            if s not in runs:
                errors.append('%s: the regression report has no suite %s' % (v, s))
            elif any(x['result'] != 'pass' for x in runs[s]['runs']):
                errors.append('%s: the regression suite %s did not pass in every run' % (v, s))
        if e['state'] in ('passed', 'host') and not (e.get('evidence') or e.get('runs')):
            errors.append('%s: %s without evidence' % (v, e['state']))
    for v in r_items:
        if v not in its:
            errors.append('%s: results.json names an unknown item' % v)

    def state(v):
        phase = its.get(v, ('', '', '', '', '', []))[2]
        if phase > PHASE:
            return 'later (%s)' % phase
        return r_items.get(v, {}).get('state', 'open')

    def reruns(v):
        out = []
        for s in r_items.get(v, {}).get('runs', []):
            if s in runs:
                out.append('`%s` %s' % (s, '; '.join(
                    '%s: %s%s' % (x['run'], x['result'], ' (%s)' % x['counts'] if x['counts'] else '')
                    for x in runs[s]['runs'])))
        return out

    rows, by_class = [], collections.defaultdict(list)
    for r in wanted:
        title, prio, _, methods = reqs[r]
        vs = cov[r][1]
        counted = [v for v in vs if not state(v).startswith('later')]
        states = [state(v) for v in counted]
        if not counted or any(s in ('partial', 'open') for s in states):
            cls = 'gap'
        elif any(s == 'host' for s in states):
            cls = 'waiting for step 8'
        else:
            cls = 'evidenced'
        by_class[(prio, cls)].append(r)
        ev = list(dict.fromkeys(p for v in counted for p in r_items.get(v, {}).get('evidence', [])[:2]))
        rr = list(dict.fromkeys(s for v in counted for s in r_items.get(v, {}).get('runs', [])))
        rows.append('| %s | %s | %s | %s | %s | %s | %s | **%s** |' % (
            r, title, prio, ', '.join(sorted(methods)) or '—',
            ', '.join('%s (%s)' % (v, state(v)) for v in vs) or '—',
            ', '.join(short(p) for p in ev[:5]) or '—',
            ', '.join('`%s`' % s for s in rr) or '—', cls))
        if cls == 'gap' and r not in res.get('assessments', {}):
            errors.append('%s: a gap without an assessment in results.json' % r)

    must = [r for r in wanted if reqs[r][1] == 'Must']
    n = {c: len(by_class[('Must', c)]) for c in CLASSES}
    L = ['# PH-3 traceability with evidence (VER-INSP-9502, EXIT-3-13)', '',
         '> Generated by `verify/tools/trace_ph3.py` from the traceability of the system volume',
         '> (UBS-VER-23), the verification items (UBS-VER-12, UBS-VER-13), the states of the items at',
         '> part 8a (`verify/reports/ph3-8a/results.json`) and the regression report',
         '> (`%s`). Do not edit by hand; edit `results.json` or the' % reg_path,
         '> items and run the script.', '',
         '## 1. Method', '',
         '- The requirements are those whose **Phase** is PH-3 after DEC-116 (%d; %d Must, %d Should).' % (
             len(wanted), len(must), len(wanted) - len(must)),
         '- The items of a requirement are the verification items that name it in **Verifies**. An item of',
         '  a later phase (`later`) is not counted.',
         '- States of an item at part 8a: `passed` — the procedure was run in the environment the item',
         '  states, the pass criterion is met and the evidence exists; `host` — it passed on the development',
         '  machine and the item states the production host, so the run on the real host is step 8b',
         '  (EXIT-3-21); `partial` — parts of the procedure are covered by passing tests, but the procedure',
         '  was not run as stated or the evidence the item names does not exist; `open` — not run.',
         '- A requirement is **evidenced** when every counted item is `passed`; **waiting for step 8** when',
         '  no item is `partial` or `open` and at least one is `host`; a **gap** otherwise.',
         '- "Repeated at 8a" names the runs of the regression command (`verify/regression/run.py`) that',
         '  repeat an item; each named run passed in the regression report of this part.',
         '- The coverage is by item, not a review of every acceptance criterion of every requirement.',
         '  The verification method USE (usability with people) is stated by %d of the requirements;'
         % sum(1 for r in wanted if 'USE' in reqs[r][3]),
         '  no item of PH-3 measures it with people before step 8c (§5).', '',
         '## 2. Summary', '',
         '| Priority | Requirements | Evidenced | Waiting for step 8 on the real host | Gap |', '|---|---|---|---|---|']
    for prio in ('Must', 'Should', 'Could'):
        tot = [r for r in wanted if reqs[r][1] == prio]
        if tot:
            L.append('| %s | %d | %s | %s | %s |' % ((prio, len(tot)) + tuple(
                '%d' % len(by_class[(prio, c)]) for c in CLASSES)))
    L += ['',
          '- **Evidenced (%d Must):** %s.' % (n['evidenced'], ', '.join(by_class[('Must', 'evidenced')]) or 'none'),
          '- **Waiting for step 8 on the real host (%d Must):** %s.' % (
              n['waiting for step 8'], ', '.join(by_class[('Must', 'waiting for step 8')]) or 'none'),
          '- **Gap (%d Must):** %s.' % (n['gap'], ', '.join(by_class[('Must', 'gap')]) or 'none'), '']
    for line in res.get('summary_notes', []):
        L.append('- ' + line)
    L += ['', '## 3. Every PH-3 requirement', '',
          '| Requirement | Title | Priority | Methods | Verification items (state) | Evidence | Repeated at 8a | Class |',
          '|---|---|---|---|---|---|---|---|'] + rows + ['']

    L += ['## 4. Gaps and what waits for step 8', '',
          '### 4.1 Gaps', '']
    gaps = [r for r in wanted if any(r in by_class[(p, 'gap')] for p in ('Must', 'Should', 'Could'))]
    if gaps:
        L += ['| Requirement | Priority | Items (state) | Assessment |', '|---|---|---|---|']
        for r in gaps:
            L.append('| %s | %s | %s | %s |' % (
                r, reqs[r][1], ', '.join('%s (%s)' % (v, state(v)) for v in cov[r][1]) or '—',
                res.get('assessments', {}).get(r, '—')))
    else:
        L.append('None.')
    L += ['', '### 4.2 Waiting for step 8 on the real host (EXIT-3-21)', '']
    waiting = [r for r in wanted if any(r in by_class[(p, 'waiting for step 8')] for p in ('Must', 'Should', 'Could'))]
    if waiting:
        L += ['| Requirement | Priority | Items that state the production host | What the development machine showed | What step 8b adds |',
              '|---|---|---|---|---|']
        for r in waiting:
            hs = [v for v in cov[r][1] if state(v) == 'host']
            L.append('| %s | %s | %s | %s | %s |' % (
                r, reqs[r][1], ', '.join(hs),
                '; '.join(r_items[v].get('note', '') for v in hs if r_items[v].get('note')) or '—',
                '; '.join(dict.fromkeys(r_items[v].get('remains', '') for v in hs if r_items[v].get('remains'))) or '—'))
    else:
        L.append('None.')

    L += ['', '## 5. Verification items', '',
          '| Item | Title | Phase | Suite | Environment | Supports | State | Evidence | Repeated at 8a | Note | What remains |',
          '|---|---|---|---|---|---|---|---|---|---|---|']
    for v in named:
        title, suite, phase, env, supports, _ = its.get(v, ('?', '', '', '', '', []))
        e = r_items.get(v, {})
        L.append('| %s | %s | %s | %s | %s | %s | %s | %s | %s | %s | %s |' % (
            v, title, phase, suite or '—', env or '—', supports or '—', state(v),
            ', '.join(short(p) for p in e.get('evidence', [])) or '—',
            '; '.join(reruns(v)).replace('|', '\\|') or '—', e.get('note', '') or '—', e.get('remains', '') or '—'))

    L += ['', '## 6. Exit criteria of PH-3', '',
          '| Exit criterion | Items | State at part 8a | Remains |', '|---|---|---|---|']
    for x in res.get('exits', []):
        for v in x.get('items', []):
            if v not in its:
                errors.append('%s: unknown item %s' % (x['exit'], v))
        L.append('| %s | %s | %s | %s |' % (
            x['exit'], ', '.join('%s (%s)' % (v, state(v)) for v in x.get('items', [])) or '—',
            x['state'], x.get('remains', '—')))

    s = reg['summary']
    L += ['', '## 7. Earlier suites (the PH-1 and PH-2 regression)', '',
          'One command, `python3 verify/regression/run.py`, runs every suite of the completed phases that can',
          'run on a development machine. The run of this part (commit `%s`%s, %s build, phases %s):' % (
              reg['commit'][:12], ' with uncommitted changes' if reg.get('dirty') else '', reg['profile'],
              ', '.join('PH-%d' % p for p in reg['phases'])),
          '**%d suites, %d runs: %d passed, %d failed, %d not run.** The table, the commands and what the' % (
              s['suites'], s['runs'], s['passed'], s['failed'], s['not_run']),
          'command cannot run, each with its reason, are in `%s/report.md`.' % reg_dir, '']
    if s['failed']:
        errors.append('the regression report has %d failed runs' % s['failed'])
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
    print('PH-3 traceability: %d requirements (%d Must); Must evidenced %d, waiting for step 8 %d, gap %d; errors: %d' % (
        len(wanted), len(must), n['evidenced'], n['waiting for step 8'], n['gap'], len(errors)))
    sys.exit(1 if errors else 0)


if __name__ == '__main__':
    main()

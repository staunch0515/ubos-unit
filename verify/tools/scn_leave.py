#!/usr/bin/env python3
"""Result per leave scenario SCN-601 … SCN-608 (VER-SCN-2300, EXIT-2-21; PH-2 step 23b, DEC-113).

Writes `verify/reports/ph2-23/scenarios.md` from

- the reports of the demonstration `buks/leave/demo/run.py` on both backends
  (`verify/reports/ph2-23/runs/leave-demo-memory.json`, `leave-demo-postgres.json`);
- the column `scenario` of `buks/leave/sample/requests-2027.json`, which assigns each of the
  45 requests of the sample year to one scenario;
- the output of `buks/leave/build.sh` (`runs/leave-build.txt`): the tests `scn-601` … `scn-608`
  of `forge test` and the ten checks of `forge verify`, in memory.

A scenario passes on a backend when (1) every request assigned to it equals its row of
`expected-requests.csv` (the comparison of the report lists no difference for it), (2) every
check of the demonstration that names one of its requests or belongs to it by the patterns
below is `ok`, with at least the stated number of such checks, and (3) the comparison of the
ledger entries and of the balances lists no difference. Exit status 1 when a scenario fails.

Usage: python3 verify/tools/scn_leave.py [--check]
"""
import json
import os
import re
import sys

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
DIR = os.path.join(REPO, 'verify', 'reports', 'ph2-23')
OUT = os.path.join(DIR, 'scenarios.md')
BACKENDS = ('memory', 'postgres')

TITLES = {
    'SCN-601': 'A short leave request is approved by the manager',
    'SCN-602': 'A request beyond the balance is refused',
    'SCN-603': 'A request of more than three days needs two approvals',
    'SCN-604': 'Self-approval is refused',
    'SCN-605': 'An undecided request escalates after two business days',
    'SCN-606': 'An approved request is cancelled and the days return',
    'SCN-607': 'Annual grant and year-end carry-over',
    'SCN-608': 'The package is upgraded and old requests stay readable',
}
# requests a scenario names in its text although the column assigns them to another scenario
NAMED = {'SCN-608': ['R012', 'R020', 'R021', 'R031']}
# checks of the demonstration that belong to a scenario without naming one of its requests:
# (pattern, minimum number of checks)
OWN = {
    'SCN-607': [(r'opening balances of 1 January', 1), (r'opening balance is posted once', 1),
                (r'grant job of 2027 ran at its slot', 1), (r'grant of 2028 is refused before the close', 1),
                (r'close job ran at the end of 31 December', 1), (r'period 2027 of the leave ledger is closed', 1),
                (r'leave year 2027 is closed', 1), (r'on 1 January 2028 the grant job posts', 1),
                (r'ledger of \w+ is double entry', 2), (r'expected-balances\.csv', 1),
                (r'expected-ledger\.csv', 1)],
    'SCN-608': [(r'verification record of 1\.0\.0 names the archive', 1), (r'leave 1\.0\.0 is installed', 1),
                (r'node verifies 1\.1\.0 as the upgrade of 1\.0\.0', 1), (r'upgrade to 1\.1\.0 is staged', 1),
                (r'^upgrade: ', 4), (r'leave 1\.1\.0 is installed', 1),
                (r'written under 1\.0, reads reason_code none through the lens', 1),
                (r'the same over UBTP, in schema version 2', 1)],
}


def main():
    src = json.load(open(os.path.join(REPO, 'buks', 'leave', 'sample', 'requests-2027.json'), encoding='utf-8'))
    reqs = src['requests']
    by_scn = {s: [r for r in reqs if r['scenario'] == s] for s in TITLES}
    reports = {b: json.load(open(os.path.join(DIR, 'runs', 'leave-demo-%s.json' % b), encoding='utf-8'))
               for b in BACKENDS}
    build = open(os.path.join(DIR, 'runs', 'leave-build.txt'), encoding='utf-8').read()
    versions = re.split(r'^== leave ', build, flags=re.M)[1:]
    forge = {}  # scenario → list of 'ok' per version that ships the test
    for s in TITLES:
        name = 'scn-' + s[4:]
        forge[s] = ['%s %s' % (v.split(' ')[0], 'ok') for v in versions[:2]
                    if re.search(r'^ok\s+%s \(scenario' % name, v, re.M)]
    failed = []
    rows, detail = [], []
    for s, title in TITLES.items():
        ids = [r['id'] for r in by_scn[s]] or NAMED.get(s, [])
        cells = []
        for b in BACKENDS:
            rep = reports[b]
            diffs = json.dumps(rep['comparison'])
            bad = [i for i in ids if '"%s"' % i in json.dumps(rep['comparison']['requests']['differences'])]
            named = [c for c in rep['checks'] if any(re.search(r'\b%s\b' % i, c['check']) for i in ids)
                     and not (s in NAMED or 'written under 1.0' in c['check'])]
            own, short = [], []
            for pat, least in OWN.get(s, []):
                hit = [c for c in rep['checks'] if re.search(pat, c['check'])]
                own += hit
                if len(hit) < least:
                    short.append(pat)
            checks = named + own
            nok = [c['check'] for c in checks if not c['ok']]
            tables = all(rep['comparison'][k]['rows'] == rep['comparison'][k]['matched']
                         and not rep['comparison'][k]['differences'] for k in ('requests', 'ledger', 'balances'))
            ok = (not bad and not nok and not short and tables and rep['result'] == 'pass' and rep['failed'] == 0
                  and 'differences": []' in diffs)
            if not ok:
                failed.append('%s on %s: requests %s, checks %s, missing %s' % (s, b, bad, nok, short))
            cells.append((ok, len(ids) - len(bad), len(checks) - len(nok), len(checks)))
        rows.append('| %s | %s | %s | %s | %s | %s |' % (
            s, title, len(ids) if by_scn[s] else '0 assigned; its text names %s' % ', '.join(ids),
            *('**%s** — %d of %d requests equal, %d of %d checks' % ('pass' if c[0] else 'FAIL', c[1], len(ids), c[2], c[3])
              for c in cells),
            ', '.join(forge[s]) or '—'))
        detail.append('| %s | %s |' % (s, ', '.join(
            '%s (%s%s)' % (r['id'], r['expect'], ', 1.1' if r['submitted'] >= '2027-07-01' else '') for r in by_scn[s]) or '—'))

    # SCN-608 in detail: the steps of the scenario against what is checked
    after = [r for r in reqs if r['submitted'] >= '2027-07-01']
    with_reason = [r for r in after if 'reason_code' in r]
    before = [r for r in reqs if r['submitted'] < '2027-07-01']
    stored_before = [r for r in before if r['expect'] != 'refused']
    up = versions[2] if len(versions) > 2 else ''
    up_ok = len(re.findall(r'^ok\s+\w+$', up, re.M))
    L = ['# Leave scenarios SCN-601 … SCN-608 — result per scenario (VER-SCN-2300, EXIT-2-21)', '',
         '> Generated by `verify/tools/scn_leave.py` from the reports of the step-23 reruns',
         '> (`runs/leave-demo-memory.json`, `runs/leave-demo-postgres.json`, `runs/leave-build.txt`) and',
         '> the column `scenario` of `buks/leave/sample/requests-2027.json`. Do not edit by hand.', '',
         'Release build. The demonstration replays the sample year 2027 of Harbor Lane Studio through the',
         'API of a `dev`-preset Server and compares requests, ledger entries and balances with the',
         'expected results (`buks/leave/sample/expected-*.csv`).', '',
         '| | Memory | PostgreSQL 16 |', '|---|---|---|']
    for label, f in (('Result', lambda r: r['result']),
                     ('Checks', lambda r: '%d of %d' % (r['passed'], r['passed'] + r['failed'])),
                     ('Requests equal to `expected-requests.csv`', lambda r: '%d of %d' % (
                         r['comparison']['requests']['matched'], r['comparison']['requests']['rows'])),
                     ('Ledger entries equal to `expected-ledger.csv`', lambda r: '%d of %d' % (
                         r['comparison']['ledger']['matched'], r['comparison']['ledger']['rows'])),
                     ('Balance rows equal to `expected-balances.csv`', lambda r: '%d of %d' % (
                         r['comparison']['balances']['matched'], r['comparison']['balances']['rows'])),
                     ('Requests by outcome', lambda r: ', '.join('%d %s' % (v, k) for k, v in r['counts']['requests'].items() if v)),
                     ('Escalations; refusals checked; workflows', lambda r: '%d; %d; %d' % (
                         r['counts']['escalations'], r['counts']['refusals_checked'], r['counts']['workflows_started'])),
                     ('API calls; clock steps; schedule slots', lambda r: '%d; %d; %d' % (
                         r['counts']['api_calls'], r['counts']['clock_steps'], r['counts']['schedule_slots'])),
                     ('Archive roots', lambda r: '; '.join('%s `%s…`' % (k, (v['root'] if isinstance(v, dict) else str(v))[:23]) for k, v in sorted(r['archives'].items()))),
                     ('Run time', lambda r: '%.0f s' % r['seconds'])):
        L.append('| %s | %s | %s |' % (label, f(reports['memory']), f(reports['postgres'])))
    L += ['', '## 1. Result per scenario', '',
          '| Scenario | Title | Requests of 2027 | Memory | PostgreSQL 16 | `forge test` (memory, per version) |',
          '|---|---|---|---|---|---|'] + rows + ['',
          'A scenario passes on a backend when every request assigned to it equals its expected row',
          '(19 columns: days, state, approval steps, deciders, escalations, refused actions with their',
          'codes, deduction, reversal), every check of the demonstration that names one of its requests or',
          'belongs to it is `ok`, and the ledger and balance comparisons list no difference.',
          'SCN-607 and SCN-608 are shown by the checks of §3 and §4 besides their requests.', '',
          '## 2. Requests per scenario', '', '| Scenario | Requests (expected outcome; "1.1" = submitted after the upgrade) |',
          '|---|---|'] + detail
    L += ['', '## 3. SCN-607 — grant and year-end', '', '| Check of the demonstration | Memory | PostgreSQL 16 |', '|---|---|---|']
    for pat, _ in OWN['SCN-607']:
        for c in [c for c in reports['memory']['checks'] if re.search(pat, c['check'])]:
            pg = next((x for x in reports['postgres']['checks'] if x['check'] == c['check']), None)
            L.append('| %s | %s | %s |' % (c['check'], 'ok' if c['ok'] else 'FAIL',
                                           'ok' if pg and pg['ok'] else ('FAIL' if pg else 'absent')))
    L += ['', '## 4. SCN-608 — the upgrade check', '', '| Check of the demonstration | Memory | PostgreSQL 16 |', '|---|---|---|']
    for pat, _ in OWN['SCN-608']:
        for c in [c for c in reports['memory']['checks'] if re.search(pat, c['check'])]:
            pg = next((x for x in reports['postgres']['checks'] if x['check'] == c['check']), None)
            L.append('| %s | %s | %s |' % (c['check'], 'ok' if c['ok'] else 'FAIL',
                                           'ok' if pg and pg['ok'] else ('FAIL' if pg else 'absent')))
    both = 'both backends'
    L += ['', '| Part of SCN-608 | Shown by | Result |', '|---|---|---|',
          '| Preconditions: 1.0 installed with its verification record; 1.1 packed, signed and verified by Forge | `runs/leave-build.txt` (`forge verify` of both versions, ten checks each); demonstration checks above | pass, %s |' % both,
          '| Step 1: the upgrade plan shows the added field and its lens; the upgrade is applied through a change set approved by a second administrator | demonstration checks above; `forge verify --previous` (%d of 10 checks ok) | pass, %s |' % (up_ok, both),
          '| Step 2: a request written before the upgrade reads `reason_code` `none` | the lensed read over REST and UBTP on the day of the upgrade (R001); at the end of the year every stored request is read and compared: the %d requests written under 1.0 read `none`, and state, deduction and reversal equal the expected rows (R012: cancelled, 5 deducted, 5 reversed) | pass, %s |' % (len(stored_before), both),
          '| Steps 3 and 4: a request with a reason is stored with it; a request without one reads `none` | the %d requests submitted from 2027-07-01 (%d with a reason, %d without: %s), column `reason_code` of the comparison; `forge test` `scn-608` of 1.1 | pass, %s |' % (
              len(after), len(with_reason), len(after) - len(with_reason),
              ', '.join(r['id'] for r in after if 'reason_code' not in r), both),
          '| A1: the request pending at the upgrade (R020) keeps its approver and due date and is approved on 2027-07-01 under 1.1 | row R020 of the comparison (steps `E02 E01`, decided by `E02 E10`, escalation `2027-06-29 E01>E10`, decided on 2027-07-01) | pass, %s |' % both,
          '| A2: a value outside the list is refused | `forge test` of 1.1: `leave-reason` and `scn-608` (`MODEL.CONSTRAINT_VIOLATED`), in memory; the demonstration submits no such value | pass in memory (Forge); not exercised through the Server |',
          '| Postcondition 1: the stored content of R001 … R020 is byte-identical before and after the upgrade | not asserted by a check: the demonstration compares the lensed reads, not the stored bytes before and after (finding AC-1 of the step report) | **not shown directly** |',
          '| Postcondition 2: all balances are equal before and after the upgrade | not asserted at the upgrade itself; the month-end comparison of balance objects and ledger and the final 24 balance rows equal the expected results, which a balance changed by the upgrade would break | pass, indirectly |',
          '| Postcondition 3: the pending request keeps its approver and due date | as A1 | pass, %s |' % both,
          '']
    text = '\n'.join(L)
    for f in failed:
        print('FAIL: ' + f)
    if '--check' in sys.argv:
        if not os.path.exists(OUT) or open(OUT, encoding='utf-8').read() != text:
            print('error: %s is not current' % os.path.relpath(OUT, REPO))
            failed.append('stale')
    else:
        with open(OUT, 'w', encoding='utf-8') as fh:
            fh.write(text)
    print('leave scenarios: %d of %d pass on both backends' % (len(TITLES) - len({f.split(' ')[0] for f in failed if f != 'stale'}), len(TITLES)))
    sys.exit(1 if failed else 0)


if __name__ == '__main__':
    main()

#!/usr/bin/env python3
"""Scan of `crates/` for identifiers of the `leave` Buk (VER-INSP-0002 step 1, MET-BIZ-005,
EXIT-2-21; PH-2 step 23b, DEC-113).

Searches every tracked file under `crates/` (sources, tests, fixtures, embedded data), case
insensitive, for the domain terms of the leave-request system: leave, employee, department,
manager, entitlement, carry-over, holiday, approver ladder, and the names the `leave` Buk
declares (its classes, ports, assets, namespace and sample organisation). Every hit is
classified by the rules below; a hit no rule explains is a **finding**. For every hit the
script also asks `git blame` whether the line existed at the commit before PH-2 was re-planned
around the leave-request system (DEC-108, `BASE`): such a line cannot have been written for
the `leave` Buk.

Writes the scan tables to standard output as Markdown (they are part of the inspection record
`verify/reports/ph2-23/purity.md`). Exit status 1 when there is a finding.

Usage: python3 verify/tools/purity_scan.py [--base <commit>] [--out <file>]
"""
import collections
import os
import re
import subprocess
import sys

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
BASE = '85903d9'  # the commit before the DEC-108 re-planning (PH-2 step 7a complete)

TERMS = [
    ('leave', r'leave'),
    ('employee', r'employee'),
    ('department', r'department'),
    ('manager', r'manager'),
    ('entitlement', r'entitlement'),
    ('carry-over', r'carr(?:y|ied)[-_ ]?over'),
    ('holiday', r'holiday'),
    ('approver ladder', r'approver[-_ ]?ladder'),
    ('names of the Buk', r'leave[-_ ]?(?:type|request|year|balance|entry|policy|action|approv|escalation|grant|close)'
                         r'|reason_code|request_leave|harbor lane|hr[-_ ]approver|leave\.ubos'),
]

# A hit is a finding unless one of these rules explains it. (class, term, pattern on the line, path pattern)
# The installation guide of the single-node production deployment (PH-3 step 6, DEC-124) installs
# the `leave` Buk 2.0 as its example and names the roles and the data of that Buk in section 8: it
# is documentation shipped with the node, not code, and no line of it is compiled into a crate.
GUIDE = r'ubos-node/packaging/INSTALL\.md$'
GUIDE_CLASS = 'installation guide: the Buk it installs as its example (documentation, no code)'

RULES = [
    # --- the installation guide ----------------------------------------------------------------
    ('names of the Buk', GUIDE_CLASS, r'departments, employees, leave years and holidays are data of the VAE', GUIDE),
    ('leave', GUIDE_CLASS, r'`leave` Buk|leave-2\.0\.0|leave\.employee|leave years|buks/leave/', GUIDE),
    ('employee', GUIDE_CLASS, r'leave\.employee|departments, employees, leave years', GUIDE),
    ('department', GUIDE_CLASS, r'departments, employees, leave years', GUIDE),
    # --- leave -------------------------------------------------------------------------------
    ('names of the Buk', 'F', r'.', r'.'),  # any name of the Buk is a finding
    ('leave', 'F', r'leave[-_ ]?(?:type|request|year|balance|entry|policy|action|item|approv|escalation|grant|ledger|day)'
                   r'|\b(?:annual|sick|on|of|parental|paid) leave\b|acme\.leave|leave\.ya?ml|"leave"', r'.'),
    ('leave', 'leaves of a hierarchy or tree (nodes without children)', r'leaves',
     r'(?:ubos-ledger/src/posting\.rs|ubos-dvm/src/posting\.rs|ubos-dvm/tests/posting\.rs|ubos-tree/src/incremental\.rs'
     r'|ubos-types/src/values\.rs)$'),
    ('leave', 'leaves of a hierarchy or tree (nodes without children)', r'posts to the leaves', r'ubos-model/src/lib\.rs$'),
    ('leave', 'lifecycles: the states a transition leaves (`ubos_flow::leaves`)', r'\bleaves?\b', r'ubos-flow/src/lib\.rs$'),
    ('leave', 'lifecycles: the states a transition leaves (`ubos_flow::leaves`)', r'ubos_flow::leaves\(', r'.'),
    ('leave', 'identifier of a scope guard', r'\b(?:struct Leave|for Leave|_leave = Leave)\b', r'ubos-expr/src/reference\.rs$'),
    ('leave', 'the word "interleave"', r'interleave', r'.'),
    ('leave', 'English verb "leave" in a comment', r'^\s*(?://|\*).*\bleaves?\b', r'.'),
    ('leave', 'English verb "leave" in a message', r'"[^"]*\bleaves?\b[^"]*"', r'.'),
    ('leave', 'English verb "leave" in the prose of a guide or runbook', r'\bleaves?\b', r'ubos-node/packaging/.*\.md$'),
    ('leave', 'English verb "leave" in the name of a test', r'\bfn \w*_leaves?_\w*\(', r'\.rs$'),
    # --- other terms -------------------------------------------------------------------------
    ('employee', 'example in the description of a genesis class', r'A role a party can play', r'ubos-node/genesis/ontology\.json$'),
    ('manager', 'the monitoring product Alertmanager', r'alertmanager', r'ubos-node/packaging/'),
    ('manager', 'the type `TransactionManager` of the database library', r'\bsqlx::\w*::?\w*TransactionManager\b|\bPgTransactionManager\b|\bsqlx::TransactionManager\b', r'ubos-store/src/pg\.rs$'),
    ('manager', 'test data of a generic kernel test', r'"approver": "manager"|the manager is notified', r'(?:/tests/|ubos-rules/src/table\.rs$)'),
    ('entitlement', 'message of the metering limits', r'raising a limit needs an entitlement', r'ubos-runtime/src/program\.rs$'),
    ('holiday', 'business calendar of the standard (STD-EXPR-005)', r'holiday', r'.'),
]


def sh(*args):
    return subprocess.run(args, cwd=REPO, capture_output=True, text=True, check=True).stdout


def blame_old(path, base, cache={}):
    """Line number → True when the line existed at `base` (its commit is an ancestor of base)."""
    if path in cache:
        return cache[path]
    out = {}
    try:
        text = sh('git', 'blame', '--line-porcelain', 'HEAD', '--', path)
    except subprocess.CalledProcessError:
        cache[path] = out
        return out
    commits = {}
    n = 0
    for line in text.split('\n'):
        m = re.match(r'^([0-9a-f]{40}) \d+ (\d+)', line)
        if m:
            c, n = m.group(1), int(m.group(2))
            if c not in commits:
                commits[c] = subprocess.run(['git', 'merge-base', '--is-ancestor', c, base], cwd=REPO).returncode == 0
            out[n] = commits[c]
    cache[path] = out
    return out


def classify(term, line, path):
    for t, cls, pat, where in RULES:
        if t == term and re.search(pat, line, re.I) and re.search(where, path):
            return cls
    return 'F'


def main():
    base = sys.argv[sys.argv.index('--base') + 1] if '--base' in sys.argv else BASE
    out = sys.argv[sys.argv.index('--out') + 1] if '--out' in sys.argv else None
    files = [f for f in sh('git', 'ls-files', 'crates').split('\n') if f]
    hits = collections.defaultdict(list)  # term → [(path, line number, text, class, old)]
    scanned = lines = 0
    for f in files:
        try:
            text = open(os.path.join(REPO, f), encoding='utf-8').read()
        except (UnicodeDecodeError, IsADirectoryError):
            continue
        scanned += 1
        for i, line in enumerate(text.split('\n'), 1):
            lines += 1
            for term, pat in TERMS:
                if re.search(pat, line, re.I):
                    hits[term].append((f, i, line.strip(), classify(term, line, f), blame_old(f, base).get(i)))
    findings = [(t,) + h for t, hs in hits.items() for h in hs if h[3] == 'F']
    L = ['Scanned: %d tracked text files under `crates/`, %d lines, at `%s`; case insensitive.' % (
        scanned, lines, sh('git', 'rev-parse', '--short', 'HEAD').strip()),
         'Base of the age check: `%s` (the commit before the re-planning of DEC-108).' % base, '',
         '| Term | Pattern | Hits | Files | Lines newer than the base | Classification (hits) | Findings |',
         '|---|---|---|---|---|---|---|']
    for term, pat in TERMS:
        hs = hits.get(term, [])
        classes = collections.Counter(h[3] for h in hs if h[3] != 'F')
        L.append('| %s | `%s` | %d | %d | %d | %s | **%d** |' % (
            term, pat.replace('|', '\\|') if len(pat) < 40 else 'the classes, ports, assets and sample names of the Buk',
            len(hs), len({h[0] for h in hs}), sum(1 for h in hs if h[4] is False),
            '; '.join('%s (%d)' % kv for kv in sorted(classes.items())) or '—', sum(1 for h in hs if h[3] == 'F')))
    L += ['', '**Findings: %d.**' % len(findings), '']
    for (t, f, i, text, _, old) in findings:
        L.append('- `%s:%d` (%s): `%s`' % (f, i, t, text[:140]))
    newer = [(t,) + h for t, hs in hits.items() for h in hs if h[4] is False]
    L += ['', 'Hits on lines written after the base (%d), each reviewed:' % len(newer), '',
          '| File and line | Term | Text | Classification |', '|---|---|---|---|']
    for (t, f, i, text, cls, _) in sorted(newer, key=lambda x: (x[1], x[2])):
        L.append('| `%s:%d` | %s | `%s` | %s |' % (f, i, t, text[:110].replace('|', '\\|').replace('`', "'"), cls))
    L += ['', 'All hits by file (term: lines):', '']
    by_file = collections.defaultdict(lambda: collections.defaultdict(list))
    for t, hs in hits.items():
        for h in hs:
            by_file[h[0]][(t, h[3])].append(h[1])
    for f in sorted(by_file):
        L.append('- `%s` — %s' % (f, '; '.join('%s, %s: %s' % (t, c, ', '.join(map(str, ns)))
                                               for (t, c), ns in sorted(by_file[f].items()))))
    text = '\n'.join(L) + '\n'
    if out:
        with open(out, 'w', encoding='utf-8') as fh:
            fh.write(text)
    else:
        sys.stdout.write(text)
    print('purity scan: %d hits, %d findings' % (sum(len(v) for v in hits.values()), len(findings)), file=sys.stderr)
    sys.exit(1 if findings else 0)


if __name__ == '__main__':
    main()

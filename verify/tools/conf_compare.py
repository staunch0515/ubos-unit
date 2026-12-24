#!/usr/bin/env python3
"""Compare two signed runner reports of `forge conform` (VER-CONF-8421, EXIT-2-20).

Given the report of the memory backend and the report of the PostgreSQL backend, it

1. verifies the Ed25519 signature of each report (the runner key is part of the report; the
   signed bytes are the canonical JSON of the report without `signature`);
2. computes the set of vectors the kernel claims exactly as `crates/ubos-forge/tests/
   conformance.rs` does: the vectors of the claimed release, plus the vectors of the release in
   implementation whose clauses are all in the list of implemented clauses, minus the vectors in
   `standard/vectors/superseded.txt`;
3. counts the outcomes per backend, the failures and not-applicable outcomes among the claimed
   vectors, and the vector files whose outcome differs between the two backends.

Exit status 1 when a signature does not verify, a claimed vector does not pass on a backend, or
an outcome differs. Writes a Markdown summary to standard output, or to --out.

Usage: python3 verify/tools/conf_compare.py <memory.json> <postgres.json> [--out <file>]
"""
import collections
import json
import os
import re
import sys

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))


def canonical(v):
    return json.dumps(v, sort_keys=True, separators=(',', ':'), ensure_ascii=False)


def verified(report):
    try:
        from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey
    except ImportError:
        return None
    body = {k: v for k, v in report.items() if k != 'signature'}
    sig = report['signature']
    try:
        Ed25519PublicKey.from_public_bytes(bytes.fromhex(sig['key'])).verify(
            bytes.fromhex(sig['sig']), canonical(body).encode('utf-8'))
        return True
    except Exception:  # noqa: BLE001 - any failure is "does not verify"
        return False


def claim(accepted=None, pinned=None):
    """The claim of the kernel. With `accepted`, the claim as it was when that release was the next
    release: its vectors count although a later release supersedes them, and vectors of later
    releases do not count (the report of an accepted phase stays as accepted). With `pinned` — the
    record of the claim at an acceptance, `{claimed_release, accepted_release, implemented_clauses}` —
    the claim is that record: the clauses the kernel implements since then add no vector to it."""
    src = open(os.path.join(REPO, 'crates', 'ubos-forge', 'tests', 'conformance.rs'), encoding='utf-8').read()
    claimed = re.search(r'const CLAIMED_RELEASE: &str = "([^"]+)"', src).group(1)
    nxt = accepted or re.search(r'const NEXT_RELEASE: &str = "([^"]+)"', src).group(1)
    clauses = set(re.findall(r'"(STD-[A-Z]+-\d{3})"', re.search(r'const RC2_CLAUSES: &\[&str\] = &\[(.*?)\];', src, re.S).group(1)))
    if pinned:
        claimed, nxt, accepted = pinned['claimed_release'], pinned['accepted_release'], pinned['accepted_release']
        clauses = set(pinned['implemented_clauses'])

    def released(version):
        m = json.load(open(os.path.join(REPO, 'standard', 'release', version, 'manifest.json'), encoding='utf-8'))
        return {os.path.basename(f['path'])[:-5] for f in m['files']
                if f['path'].startswith('vectors/') and f['path'].endswith('.json')}

    base, new = released(claimed), released(nxt)
    superseded = set()
    for line in open(os.path.join(REPO, 'standard', 'vectors', 'superseded.txt'), encoding='utf-8'):
        if line.strip() and not line.startswith('#'):
            superseded.add(line.split()[0])
    if accepted:
        superseded -= new
    out, by_clause = set(), collections.defaultdict(set)
    total = 0
    for d, _, fs in os.walk(os.path.join(REPO, 'standard', 'vectors')):
        for f in fs:
            if not f.endswith('.json'):
                continue
            total += 1
            v = json.load(open(os.path.join(d, f), encoding='utf-8'))
            vid = v.get('id', '')
            cl = v.get('clauses') or []
            implemented = vid in new and all(c in clauses for c in cl)
            if (vid in base or implemented) and vid not in superseded:
                out.add(vid)
                for c in cl:
                    by_clause[c].add(vid)
    return claimed, nxt, len(clauses), out, total, superseded, by_clause


def main():
    args = [a for a in sys.argv[1:] if not a.startswith('--')]
    out = sys.argv[sys.argv.index('--out') + 1] if '--out' in sys.argv else None
    if out:
        args.remove(out)
    reports = [json.load(open(p, encoding='utf-8')) for p in args[:2]]
    names = [r['implementation']['backends'][0] for r in reports]
    claimed_release, nxt, nclauses, claimed, files, superseded, _ = claim()
    errors = []
    L = ['# Conformance runs of BPA %s on both backends — comparison (VER-CONF-8421, EXIT-2-20)' % nxt, '',
         '> Written by `verify/tools/conf_compare.py` from `%s` and `%s`.' % tuple(os.path.relpath(p, REPO) for p in args[:2]), '',
         'Claim of the kernel (`crates/ubos-forge/tests/conformance.rs`): release %s, and of the release in' % claimed_release,
         'implementation %s every vector whose clauses are all among the %d implemented clauses, without the' % (nxt, nclauses),
         '%d superseded vectors: **%d claimed vectors** of %d vector files.' % (len(superseded), len(claimed), files), '',
         '| | %s | %s |' % tuple(names), '|---|---|---|']
    outcome = []
    for r in reports:
        outcome.append({x['vector']: x['outcome'] for x in r['results']})
    rows = collections.OrderedDict()
    rows['Build'] = ['`%s`' % (r['implementation']['build_hash'][:12] or '—') for r in reports]
    rows['Profiles'] = [', '.join(r['profiles_claimed']) for r in reports]
    rows['Vector files run'] = [str(len(o)) for o in outcome]
    for k in ('pass', 'fail', 'not_applicable'):
        rows['All files: %s' % k.replace('_', ' ')] = [str(sum(1 for v in o.values() if v == k)) for o in outcome]
    rows['Claimed vectors run'] = [str(len(claimed & set(o))) for o in outcome]
    rows['Claimed vectors: pass'] = [str(sum(1 for v in claimed if o.get(v) == 'pass')) for o in outcome]
    bad = [sorted(v for v in claimed if o.get(v) != 'pass') for o in outcome]
    rows['Claimed vectors: fail, not applicable or missing'] = ['**%d**' % len(b) for b in bad]
    rows['Per profile (pass / fail / n.a.)'] = ['; '.join('%s %d / %d / %d' % (
        p, s.get('pass', 0), s.get('fail', 0), s.get('not_applicable', 0)) for p, s in sorted(r['summary'].items())) for r in reports]
    sigs = [verified(r) for r in reports]
    rows['Runner key (Ed25519, in the report)'] = ['`%s…`' % r['signature']['key'][:16] for r in reports]
    rows['Signature'] = [{True: 'verifies', False: '**does not verify**', None: 'not checked (no `cryptography` module)'}[s] for s in sigs]
    for k, v in rows.items():
        L.append('| %s | %s | %s |' % (k, v[0], v[1]))
    for n, b, s in zip(names, bad, sigs):
        if b:
            errors.append('%d claimed vectors do not pass on %s: %s' % (len(b), n, ', '.join(b[:20])))
        if s is False:
            errors.append('the signature of the %s report does not verify' % n)
    diff = sorted(v for v in set(outcome[0]) | set(outcome[1]) if outcome[0].get(v) != outcome[1].get(v))
    L += ['', '**Vector files whose outcome differs between the backends: %d.**' % len(diff), '']
    for v in diff:
        L.append('- %s: %s on %s, %s on %s' % (v, outcome[0].get(v), names[0], outcome[1].get(v), names[1]))
    if diff:
        errors.append('%d outcomes differ: %s' % (len(diff), ', '.join(diff[:20])))
    # what is outside the claim
    outside = collections.Counter()
    clause_of = {}
    for d, _, fs in os.walk(os.path.join(REPO, 'standard', 'vectors')):
        for f in fs:
            if f.endswith('.json'):
                v = json.load(open(os.path.join(d, f), encoding='utf-8'))
                clause_of[v.get('id', '')] = v.get('clauses') or []
    for v, o in outcome[0].items():
        if v not in claimed:
            outside[o] += 1
    L += ['', 'Outside the claim (%s): %d files — %d pass, %d fail, %d not applicable; %d of them superseded vectors.' % (
        names[0], sum(outside.values()), outside['pass'], outside['fail'], outside['not_applicable'],
        len(superseded & set(outcome[0]))), '']
    failing = collections.Counter()
    for v, o in outcome[0].items():
        if o == 'fail':
            for c in clause_of.get(v, []):
                failing[c] += 1
    L += ['Clauses named by the failing files (%s; a file can name several): %s.' % (
        names[0], ', '.join('%s %d' % (c, n) for c, n in sorted(failing.items()))), '']
    text = '\n'.join(L)
    if out:
        with open(out, 'w', encoding='utf-8') as fh:
            fh.write(text)
    else:
        print(text)
    for e in errors:
        print('error: ' + e, file=sys.stderr)
    print('conformance comparison: %d claimed, not passing %s, differing outcomes %d, signatures %s' % (
        len(claimed), '/'.join(str(len(b)) for b in bad), len(diff), sigs), file=sys.stderr)
    sys.exit(1 if errors else 0)


if __name__ == '__main__':
    main()

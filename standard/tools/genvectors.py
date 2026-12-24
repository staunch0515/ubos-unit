#!/usr/bin/env python3
"""Generate the conformance vectors of a BPA release (DEC-032).

Vector cases are written in cases/*.py as operations with inputs and, for negative steps,
the expected error code. The expected results are computed by the reference oracle in bpa/;
a case whose declared error does not occur, or that fails unexpectedly, stops generation.
Each vector gets the next free ID in the VER-CONF range of its first clause and is written
as canonical JSON to standard/vectors/<profile>/VER-CONF-nnnn.json.

Usage: python3 standard/tools/genvectors.py
"""
import hashlib
import importlib
import json
import os
import shutil
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from bpa.canon import canonical                          # noqa: E402
from bpa.ops import run_step, pointer, run_vector, strip, UBTP_STRIPPED, LEDGER_STRIPPED, LEDGER_OPS  # noqa: E402
from bpa.spec import clauses, REPO                       # noqa: E402
from bpa.store import Store                              # noqa: E402

OUT = os.path.join(REPO, 'standard', 'vectors')
BASE_RELEASE = '1.0-rc13'   # the released version the release in development is opened on; BPA 1.0 is
                            # 1.0-rc13 released (DEC-126 item 4): every vector is a released vector
AREAS = ['fnd', 'obj', 'cls', 'kind', 'ver', 'time', 'txn', 'proof', 'err', 'model', 'history', 'proofs', 'language', 'execution',
         'sheets', 'rules', 'core1b', 'ubtp', 'flow', 'periods', 'approvals', 'workflows', 'evolution',
         'protection', 'integration', 'search',
         'rc9',     # 1.0-rc9 (DEC-101): added last, so that released identifiers keep their vectors
         'rc10',    # 1.0-rc10 (DEC-105)
         'rc11',    # 1.0-rc11 (DEC-107)
         'rc12',    # 1.0-rc12 (DEC-117)
         'rc13']    # 1.0-rc13 (DEC-126)
# Stateful operations whose expected results are stripped of implementation-dependent members
# and compared as subsets by default (STD-CONF-005, rule 6); the operations of step 1b keep
# exact matching.
STRIPPED = ('commit', 'read', 'read_ledger', 'actions', 'merge', 'diff', 'export_state', 'create_branch',
            'branch_info', 'commit_info', 'read_range', 'history', 'tree_diff', 'merge_preview', 'change_set',
            'tag', 'tag_info', 'release', 'revert', 'process_info', 'lineage', 'derivation', 'impact', 'outbox',
            'bulk', 'commit_record', 'prove', 'consistency_proof', 'tenant_root', 'export_archive',
            'import_archive', 'resolve', 'query', 'execute', 'journal', 'metering', 'metering_total', 'replay',
            'verify_asset', 'bpu_descriptor', 'bpu_state', 'verify_bpu', 'cascade', 'explain_cascade', 'decide', 'ubtp',
            'close_period', 'reopen_period', 'match', 'unmatch', 'restate',  # 1.0-rc8 (DEC-090)
            'decide_table', 'pending_change', 'approve', 'simulate',       # 1.0-rc8 (DEC-091)
            'start_workflow', 'deliver_event', 'complete_task', 'migrate_workflow', 'run_saga',
            'quarantine_policy', 'release_quarantine', 'change_class', 'upstream_changes',
            'resolve_upstream',                                             # 1.0-rc8 (DEC-092)
            'subject_key', 'key_availability', 'erase_subject', 'stored_form', 'disclose', 'lookup_key',
            'relations', 'check_access',                                    # 1.0-rc8 (DEC-093)
            'egress_allow', 'connector_stub', 'exchanges', 'principal', 'resolve_path',
            'rest',                                                         # 1.0-rc8 (DEC-094)
            'resolve_view', 'index_lag',                                    # 1.0-rc8 (DEC-095)
            'delegation', 'fx_rate', 'convert', 'calendar', 'business_day', 'ledger_totals',
            'ledger_rollup', 'ledger_hierarchy', 'ingest', 'projections', 'balance',
            'rebuild_projection', 'verify_projections',                                           # 1.0-rc9 (DEC-101)
            'withdraw_pending_change', 'reassign_pending_change', 'attach_rule', 'detach_rule', 'attachments', 'rule_scope',
            'rule_tests',                                                                         # 1.0-rc10 (DEC-105)
            'resume_workflow', 'dialogue',                                                        # 1.0-rc11 (DEC-107)
            'buk_trust', 'buk_install', 'buk_remove', 'buk_bootstrap', 'buks', 'buk_info', 'buk_origin',
            'buk_configure', 'buk_deprecate', 'buk_verify',                                       # 1.0-rc11: packages
            'fire_schedule')                                                                      # 1.0-rc12 (DEC-117)
# (1.0-rc13, DEC-126, adds no operation)


# Released vectors that BPA 1.0-rc10 supersedes (STD-CONF-030, DEC-105), by first clause and
# description: they keep their identifier and their released content and are left out of the
# release; the replacement of each is in cases/rc10.py.
SUPERSEDED = {
    ('STD-VER-020', 'a rejected change set cannot be merged'):
        'the rejection of a change set is recorded as an approval item since BPA 1.0-rc10 '
        '(STD-LGS-043, DEC-105, finding G-1)',
}
# Released vectors that BPA 1.0-rc11 supersedes (STD-CONF-030, DEC-107).
SUPERSEDED[('STD-ISA-001', 'the descriptors of ABI 1.0 are normative (since 1.0-rc8)')] = (
    'the catalogue of ABI 1.0 gains the instruction ask.input in BPA 1.0-rc11 (STD-ISA-101, DEC-107, finding WF-2)')
_SIM = ('a simulation compares with a control re-run and re-runs at the recorded now since BPA 1.0-rc10 '
        '(STD-LGS-044, DEC-105, findings S5-2 and S5-4)')
for _d in ('a simulation re-runs historical port calls with the candidate rules and reports changed outcomes',
           'a budget smaller than the window gives partial results with coverage',
           'a selection limits the simulated port calls',
           'the run is stored as an object',
           'a simulation releases no effects'):
    SUPERSEDED[('STD-LGS-044', _d)] = _SIM
_CS_CLASS = ('the genesis class ChangeSet declares requirements and makers since BPA 1.0-rc10 (STD-VER-020, DEC-105, '
             'finding G-3), so the commits that write a change set have other identifiers')
for _d in ('a change set is opened, submitted, approved by the session principal and merged',
           'get returns the state of a change set',
           'approving a change set needs the changeset.approve permission when the credentials carry grants',
           'a change set action out of its state is rejected'):
    SUPERSEDED[('STD-PROTO-014', _d)] = _CS_CLASS
# Released vectors that BPA 1.0-rc12 supersedes (STD-CONF-030, DEC-117).
SUPERSEDED[('STD-ISA-001', 'the descriptors of ABI 1.0 are normative (since 1.0-rc11)')] = (
    'superseded in 1.0-rc12 (DEC-117): the catalogue gains read.balance (STD-ISA-037, finding LV-10) and '
    'run.workflow (STD-ISA-056, finding LV-6)')
SUPERSEDED[('STD-TXN-081', 'the timeout of a deferred step keeps running: once it is recorded the pending change is '
            'not applied')] = (
    'superseded in 1.0-rc12 (DEC-117, finding K11-9): the pending change of the attempt ends when the timeout is '
    'recorded, not at a later approval')
SUPERSEDED[('STD-PKG-011', 'a resolution names its requirements')] = (
    'the vector compared the text of an error; an error is compared by its code (BPA 1.0-rc12, DEC-117, finding PK-9)')
SUPERSEDED[('STD-PKG-051', 'a record of a trusted verifier admits a Buk')] = (
    'a verification record states previous_root and dependency_roots since BPA 1.0-rc12 (STD-PKG-050, -051, DEC-117, '
    'finding DM-1); a record without them does not admit a Buk on a protected line')
# Released vectors that BPA 1.0-rc13 supersedes (STD-CONF-030, DEC-126): a decision, a withdrawal or a
# reassignment of a pending change that has ended is refused with its state (STD-TXN-060, finding LV-21,
# DEC-121 item 2, DEC-122 item 1); the vectors below expected the pending change without an error.
_ENDED = ('a decision on a pending change that has ended is refused with FLOW.TRANSITION_NOT_ALLOWED and its state '
          'since BPA 1.0-rc13 (STD-TXN-060, DEC-126, finding LV-21); the vector expected the pending change without an error')
for _c, _d in (('STD-TXN-060', 'a rejection discards the pending change'),
               ('STD-TXN-060', 'an expired pending change is not applied'),
               ('STD-TXN-060', 'a change of the subject invalidates the pending change and voids its approvals'),
               ('STD-TXN-060', 'a pending change without expires_in expires after the default of 30 days'),
               ('STD-TXN-060', 'a re-run does not extend the expiry of the request it re-runs'),
               ('STD-TXN-060', 'the requester withdraws a pending change; its approvals are void and later decisions '
                               'find it withdrawn'),
               ('STD-TXN-060', 'a pending change that is no longer pending is not withdrawn'),
               ('STD-TXN-081', 'the timeout of a deferred step ends its pending change when it is recorded')):
    SUPERSEDED[(_c, _d)] = _ENDED


# The time-zone vectors use only transitions that are stable in every tz database release
# since 2024; this is the release they were generated and checked with.
TZDB = '2025b'


def released_expect(vec, phase, i):
    """The expectation of step `i` of a vector as released (the file in `vectors/`, DEC-071)."""
    path = os.path.join(OUT, vec['profile'].lower(), vec['id'] + '.json')
    with open(path, encoding='utf-8') as fh:
        return json.load(fh)[phase][i - 1]['expect']


class Gen:
    def __init__(self):
        self.catalogue = clauses()
        self.next = {}
        self.vectors = []
        self.frozen = {}      # vector id -> reason, for vectors a later release supersedes
        # Released vectors are immutable (STD-CONF-030): path -> SHA-256 in the base release.
        manifest = json.load(open(os.path.join(REPO, 'standard', 'release', BASE_RELEASE, 'manifest.json')))
        self.released = {os.path.basename(f['path'])[:-5]: f['sha256'] for f in manifest['files']
                         if f['path'].startswith('vectors/') and f['path'].endswith('.json')}
        self.kept = 0         # released vectors kept as released although the oracle gives more

    def _released(self, vec):
        path = os.path.join(OUT, vec['profile'].lower(), vec['id'] + '.json')
        with open(path, encoding='utf-8') as fh:
            return json.load(fh)

    def vector(self, clause, description, steps, setup=(), also=(), prototype=True, determinism=None,
               superseded=None):
        """`superseded` is the reason a later release supersedes this released vector
        (STD-CONF-030): the vector keeps its identifier and its released content, and the
        oracle is not consulted."""
        superseded = superseded or SUPERSEDED.get((clause, description))
        cl = self.catalogue[clause]
        # since 1.0-rc12 (DEC-117) a clause whose range is full names further ranges, in ascending order
        n = self.next.get(clause, cl['ranges'][0][0])
        for lo, hi in cl['ranges']:
            n = max(n, lo)
            if n <= hi:
                break
        else:
            raise SystemExit('%s: VER-CONF range exhausted' % clause)
        self.next[clause] = n + 1
        store, results = Store(), {}
        vec = {'id': 'VER-CONF-%04d' % n, 'clauses': [clause] + list(also), 'profile': cl['profile'],
               'description': description, 'setup': [], 'steps': []}
        if superseded:
            vec = self._released(vec)
            self.frozen[vec['id']] = superseded
            self.vectors.append(vec)
            return vec
        for phase, items in (('setup', setup), ('steps', steps)):
            for i, s in enumerate(items, 1):
                label = s.get('label', '%s%d' % (phase[0], i))
                step = {'op': s['op']}
                if 'input_text' in s:
                    step['input_text'] = s['input_text']
                else:
                    step['input'] = s.get('input', {})
                if s.get('frozen'):
                    # A released vector that a later release supersedes (DEC-067): its
                    # expectation is kept as released, the oracle is not consulted. A positive
                    # step keeps the expectation of the released file (DEC-071).
                    step['expect'] = {'error_code': s['error']} if s.get('error') else released_expect(vec, phase, i)
                    vec['steps'].append(step)
                    self.frozen[vec['id']] = s['frozen']
                    continue
                out = run_step(store, step, results)
                if 'label' in s:
                    step['label'] = s['label']
                if out[0] == 'ok':
                    results[label] = out[1]
                if s.get('error'):
                    if out[0] != 'error' or out[1] != s['error']:
                        raise SystemExit('%s %s: expected %s, oracle gave %r' % (vec['id'], label, s['error'], out))
                    step['expect'] = {'error_code': s['error']}
                    if s.get('details'):
                        step['expect']['details'] = out[2]
                elif out[0] == 'error':
                    raise SystemExit('%s %s: oracle error %s %s' % (vec['id'], label, out[1], out[2]))
                elif 'same_as' in s:
                    l, _, p = s['same_as'].partition('/')
                    if out[1] != pointer(results[l], p):
                        raise SystemExit('%s %s: not the same as %s' % (vec['id'], label, s['same_as']))
                    step['expect'] = {'same_as': s['same_as']}
                elif phase == 'steps' and s.get('check', True):
                    stateful = s['op'] in STRIPPED
                    extra = UBTP_STRIPPED if s['op'] in ('ubtp', 'rest', 'exchanges') else \
                        LEDGER_STRIPPED if s['op'] in LEDGER_OPS else ()
                    extra = tuple(extra) + tuple(s.get('strip', ()))   # members a case names (1.0-rc9)
                    res = strip(out[1], extra) if stateful else out[1]
                    step['expect'] = {'result': res, 'match': s.get('match', 'subset' if stateful else 'exact')}
                vec[phase].append(step)
        last = vec['steps'][-1].get('expect', {})
        vec['polarity'] = 'negative' if 'error_code' in last else 'positive'
        tags = ['prototype'] if prototype else []
        if tags:
            vec['tags'] = tags
        if determinism:
            vec['determinism'] = determinism
        if vec['id'] not in self.frozen:
            problems = run_vector(vec)
            if problems:
                raise SystemExit('%s does not replay on the oracle: %r' % (vec['id'], problems))
            sha = self.released.get(vec['id'])
            if sha and hashlib.sha256((canonical(vec) + '\n').encode('utf-8')).hexdigest() != sha:
                # A released vector is never rewritten. When the oracle now gives more than the
                # released expectation (subset matching) and the released vector still replays,
                # it is kept as released; otherwise it has to be superseded by a new vector.
                old = self._released(vec)
                def requests(v):
                    return [[{k: x for k, x in s.items() if k != 'expect'} for s in v[ph]] for ph in ('setup', 'steps')]
                if requests(old) != requests(vec) or run_vector(old):
                    msg = '%s is released in %s and would change: supersede it' % (vec['id'], BASE_RELEASE)
                    if not os.environ.get('BPA_LIST_CHANGED'):    # list them all while a release is written
                        raise SystemExit(msg)
                    print(msg, '|', clause, '|', description)
                    if os.environ.get('BPA_LIST_CHANGED') == '2':
                        print('   ', run_vector(old) or 'requests differ')
                vec = old
                self.kept += 1
        self.vectors.append(vec)
        return vec

    def pure(self, clause, description, op, inp, error=None, text=None, **kw):
        step = {'op': op, 'input': inp} if text is None else {'op': op, 'input_text': text}
        if error:
            step['error'] = error
        return self.vector(clause, description, [step], **kw)


def main():
    g = Gen()
    g.tzdb = TZDB
    for area in AREAS:
        try:
            mod = importlib.import_module('cases.' + area)
        except ModuleNotFoundError:
            continue
        mod.cases(g)
    if os.path.isdir(OUT):
        for d in os.listdir(OUT):
            if os.path.isdir(os.path.join(OUT, d)):
                shutil.rmtree(os.path.join(OUT, d))
    for v in g.vectors:
        d = os.path.join(OUT, v['profile'].lower())
        os.makedirs(d, exist_ok=True)
        with open(os.path.join(d, v['id'] + '.json'), 'w', encoding='utf-8') as fh:
            fh.write(canonical(v) + '\n')
    with open(os.path.join(OUT, 'superseded.txt'), 'w', encoding='utf-8') as fh:
        fh.write('# Vectors of a released BPA version that the release in development supersedes\n'
                 '# (DEC-067): kept as released, excluded from the release in development.\n')
        for vid in sorted(g.frozen):
            fh.write('%s %s\n' % (vid, g.frozen[vid]))
    per = {}
    for v in g.vectors:
        per[v['profile']] = per.get(v['profile'], 0) + 1
    print('vectors: %d (%s)' % (len(g.vectors), ', '.join('%s %d' % kv for kv in sorted(per.items()))))
    if g.kept:
        print('released vectors kept as released: %d' % g.kept)


if __name__ == '__main__':
    main()

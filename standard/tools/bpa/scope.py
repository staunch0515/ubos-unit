"""Scope rule of a BPA release (DEC-039).

A release in development states its rule in scope.json:
  {"base": "<released version>", "gate": "1a", "profiles": [...]}
Its scope is the scope of the base release plus every clause of the listed profiles whose
earliest satisfied requirement lies in PH-0 or in the named gate of PH-1 (the gate of a PH-1
requirement is read from the generated feature list UBS-PHF-1). A clause without a
**Satisfies** line is definitional and belongs to the scope when its profile is listed.

From 1.0-rc8 (DEC-089) a rule may name a phase instead of a gate:
  {"base": "<released version>", "phase": "PH-2", "profiles": [...]}
Its scope adds every clause of the listed profiles that satisfies a requirement of PH-0, PH-1
or the named phase.

A release candidate keeps the scope it was released with. When a later decision moves
requirements to another phase, SCOPED_BEFORE names the first decision the release does not
know: for that release a requirement counts in the phase it had before that decision, read
from its phase note "Moved from PH-a to PH-b by DEC-nnn" (DEC-108 for 1.0-rc11).

From 1.0-rc12 (DEC-117) a rule may also state which clauses of the scope are **optional
parts**, outside BPA 1.0 (STD-CONF-006):
  {"base": ..., "phase": "PH-3", "profiles": [...],
   "parts": {"kept": "<released version>", "decided": {"<clause>": "<decision>"}}}
A clause of the scope is an optional part when it is not in the scope of the `kept` release
(the last release whose clauses an accepted kernel implements in full), it has a
**Satisfies** line, and none of the requirements it satisfies lies in PH-0 … the named phase;
and when `decided` names it with the decision that put it outside. The clause text states the
part in a **Part** line, scope.json lists the parts, and the builder checks that the three
agree.
"""
import json
import os
import re

from .spec import REPO

SYS = os.path.join(REPO, 'docs', '50-system')
REQ = re.compile(r'^### ((?:FR|NR|CR)-[A-Z0-9]+-\d{3}) — .*?\n(.*?)(?=^### |\Z)', re.M | re.S)
GATE_ROW = re.compile(r'\| ((?:FR|NR|CR)-[A-Z0-9]+-\d{3}) \| [A-Za-z]+ \| (1[ab]) \|')
REF = re.compile(r'(?:FR|NR|CR)-[A-Z0-9]+-\d{3}')
MOVED = re.compile(r'\*\*Phase note:\*\* Moved from (PH-\d) to PH-\d by DEC-(\d{3})')
# release version -> number of the first decision made after its scope was fixed
SCOPED_BEFORE = {'1.0.0-rc11': 108}
PART = re.compile(r'^- \*\*Part:\*\* `([A-Za-z]+)`', re.M)


def requirement_phases(before=None):
    """{requirement: 'PH-n' or 'PH-1/1a' | 'PH-1/1b'}; with `before`, the phase a requirement
    had before the decisions numbered `before` and later moved it."""
    phase = {}
    for dirpath, _, names in os.walk(os.path.join(SYS, '10-requirements')):
        for n in names:
            if n.endswith('.md'):
                text = open(os.path.join(dirpath, n), encoding='utf-8').read()
                for m in REQ.finditer(text):
                    p = re.search(r'\*\*Phase:\*\* (PH-\d)', m.group(2))
                    phase[m.group(1)] = p.group(1) if p else '?'
                    if before is not None:
                        later = [(int(d), ph) for ph, d in MOVED.findall(m.group(2)) if int(d) >= before]
                        if later:
                            phase[m.group(1)] = min(later)[1]
    feats = open(os.path.join(SYS, '50-phases', 'PH-1', '01-features.md'), encoding='utf-8').read()
    for m in GATE_ROW.finditer(feats):
        if phase.get(m.group(1)) == 'PH-1':
            phase[m.group(1)] = 'PH-1/' + m.group(2)
    return phase


def _released(std_dir, version):
    doc = json.load(open(os.path.join(std_dir, 'release', version, 'scope.json')))
    return {'STD-%s-%s' % (a, n) for a, ns in doc['clauses'].items() for n in ns}


def _wanted(rule):
    if 'phase' in rule:
        n = int(rule['phase'].split('-')[1])
        return {'PH-%d' % i for i in range(n + 1)} | {'PH-1/1a', 'PH-1/1b'}
    return {'PH-0', 'PH-1/' + rule['gate']}


def _refs(clause):
    sat = re.search(r'\*\*Satisfies:\*\*(.*)', clause['block'])
    return REF.findall(sat.group(1)) if sat else []


def rule_scope(cat, doc, std_dir):
    """The sorted clause list the rule of scope document `doc` gives, or None without a rule."""
    rule = doc.get('rule')
    if not rule:
        return None
    out = _released(std_dir, rule['base'])
    wanted = _wanted(rule)
    phase = requirement_phases(SCOPED_BEFORE.get(doc.get('version')))
    for cid, c in cat.items():
        if c['profile'] not in rule['profiles']:
            continue
        refs = _refs(c)
        if not refs or any(phase.get(r) in wanted for r in refs):
            out.add(cid)
    return sorted(out, key=lambda c: (c.split('-')[1], c))


def rule_parts(cat, doc, std_dir, scope):
    """The clauses of `scope` that the rule of `doc` puts into optional parts (STD-CONF-006,
    DEC-117), as a set; None when the rule states no parts."""
    rule = (doc.get('rule') or {}).get('parts')
    if rule is None:
        return None
    kept = _released(std_dir, rule['kept'])
    wanted = _wanted(doc['rule'])
    phase = requirement_phases(SCOPED_BEFORE.get(doc.get('version')))
    out = set(rule.get('decided', {}))
    for cid in scope:
        refs = _refs(cat[cid])
        if cid not in kept and refs and not any(phase.get(r) in wanted for r in refs):
            out.add(cid)
    return out


def clause_part(clause):
    """The optional part a clause states in its **Part** line, or None."""
    m = PART.search(clause['block'])
    return m.group(1) if m else None


def scope_doc_clauses(clause_ids, order):
    """Group clause IDs by area in the order of `order` (area list), for scope.json."""
    groups = {}
    for c in clause_ids:
        _, area, n = c.split('-')
        groups.setdefault(area, []).append(n)
    return {a: sorted(groups[a]) for a in order if a in groups} | {
        a: sorted(v) for a, v in groups.items() if a not in order}

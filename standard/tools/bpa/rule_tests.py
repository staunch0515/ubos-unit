"""Rule tests of BPA 1.0-rc10 (PH-2 step 6a, DEC-105, finding G-5 of PH-2 step 5;
STD-LGS-047): tests of governance sheets, decision tables and attachments as objects, the
run of the live tests of a branch or of a merged state, and the gate of merges into
protected branches. Mixed into the reference store."""
import copy

from . import BpaError

TEST = 'RuleTest'
KINDS = ('declarations', 'decision', 'validation', 'table')
RULES = ('GovernanceSheet', 'PropertyDecl', 'RuleAttachment', TEST)


def _invalid(msg):
    return BpaError('MODEL.INVALID_VALUE', msg)


class RuleTests:

    def _is_rule(self, cls):
        return cls in RULES or self._is_table(cls)

    def _check_rule_tests(self, st):
        """The rule tests a commit writes: a known kind, `given` and `expect` maps, and
        `rules` naming sheets, tables or attachments of the state."""
        for oid, vh in self._written:
            v = self.versions[vh]
            if v['class'] != TEST or v['tombstone']:
                continue
            b = v['body']
            if b.get('kind') not in KINDS:
                raise _invalid('kind is declarations, decision, validation or table')
            if not isinstance(b.get('given'), dict) or not isinstance(b.get('expect'), dict):
                raise _invalid('given and expect are maps')
            rules = b.get('rules')
            if not isinstance(rules, list) or not rules:
                raise _invalid('rules lists the rules the test is attached to')
            for r in rules:
                o = st['objects'].get(r) if isinstance(r, str) else None
                if o is None or not (o['class'] in ('GovernanceSheet', 'RuleAttachment') or self._is_table(o['class'])):
                    raise BpaError('MODEL.REFERENCE_INVALID', {
                        'rule': r, 'message': 'rules names governance sheets, decision tables or attachments of the branch'})

    # ---- one test ----

    def _rt_object(self, st, ref):
        oid = self._resolve(st, ref) if isinstance(ref, str) and ref.startswith('ubos://') else ref
        if not isinstance(oid, str) or oid not in st['objects']:
            raise BpaError('IAM.NOT_FOUND', 'unknown object')
        return oid

    def _rt_eval(self, branch, st, b):
        """`(actual, passed)` of a test body on a branch."""
        g, e, kind = b['given'], b['expect'], b['kind']
        if kind == 'declarations':
            sel = {'asof': g['asof']} if g.get('asof') else None
            props = self.cascade(branch, self._rt_object(st, g.get('object')), g.get('ctx'), sel)['properties']
            want = e.get('properties') or {}
            actual = {'properties': {k: props.get(k) for k in sorted(want)}}
            ok = all(props.get(k) == v or (isinstance(v, int) and not isinstance(v, bool) and isinstance(props.get(k), dict)
                                          and props[k].get('count') == v) for k, v in want.items())
            return actual, ok
        if kind == 'decision':
            r = self.decide(branch, self._rt_object(st, g.get('object')), g.get('port'), g.get('params'), g.get('ctx'))
            actual = {'outcome': r['outcome'], 'steps': list(r.get('steps') or [])}
            return actual, e.get('outcome') == actual['outcome'] and ('steps' not in e or e['steps'] == actual['steps'])
        if kind == 'validation':
            r = self.validate(branch, copy.deepcopy(g.get('changes') or []))
            actual = {'valid': not r['violations'], 'violations': sorted(x.get('name') or '' for x in r['violations']),
                      'warnings': sorted(x.get('name') or '' for x in r['warnings'])}
            return actual, all(k not in e or (sorted(e[k]) if isinstance(e[k], list) else e[k]) == actual[k]
                               for k in ('valid', 'violations', 'warnings'))
        i = {'branch': branch, 'table': g.get('table') or b['rules'][0], 'inputs': g.get('inputs')}
        if g.get('asof'):
            i['asof'] = g['asof']
        r = self.decide_table(i)
        actual = {'outputs': r['outputs'], 'rows': r['rows']}
        return actual, all(k not in e or e[k] == actual[k] for k in ('outputs', 'rows'))

    def _rt_run(self, branch, tests=None, rules=None):
        """Run the live tests of a branch, in the order of their object identifiers."""
        st = self._state(branch)[0]
        items = []
        for oid in sorted(st['objects']):
            o = st['objects'][oid]
            if o['class'] != TEST or not self._live(st, oid):
                continue
            b = self.versions[o['head']]['body']
            if tests is not None and oid not in tests:
                continue
            if rules is not None and not set(rules) & set(b['rules']):
                continue
            item = {'test': oid, 'name': b.get('name'), 'kind': b['kind'], 'rules': list(b['rules']),
                    'expected': copy.deepcopy(b['expect'])}
            try:
                actual, ok = self._rt_eval(branch, st, b)
                item['actual'] = actual
                item['passed'] = ok and 'error' not in b['expect']
            except BpaError as err:
                item['error'] = {'code': err.code}
                item['passed'] = b['expect'].get('error') == err.code
            items.append(item)
        passed = sum(1 for x in items if x['passed'])
        return {'branch': branch, 'tests': items, 'passed': passed, 'failed': len(items) - passed}

    def _rt_trial(self):
        """A copy of the store: a run and the merge it tests change nothing."""
        trial = copy.deepcopy(self)
        trial._trial = True
        return trial

    def rule_tests(self, i):
        """`rule_tests {branch}` or `{source, target, resolutions}`, with `tests` and `rules`
        to narrow the run: the live rule tests of a branch, or of the merged state of a
        source and a target. Nothing is committed."""
        source = i.get('source')
        target = i.get('target', 'main') if source is not None else i.get('branch', 'main')
        self._branch(target)
        trial = self._rt_trial()
        if source is not None:
            self._branch(source)
            trial.merge(source, target, i.get('resolutions'), None, 'rule-tests')
        out = trial._rt_run(target, i.get('tests'), i.get('rules'))
        if source is not None:
            out['source'], out['target'] = source, target
        return out

    def _rule_gate(self, source, target, resolutions, change_set):
        """STD-LGS-047: a merge into a protected branch that changes a rule object runs every
        live test of the merged state first; `RULE.TESTS_FAILED` when one fails. Returns the
        summary the merge commit carries, or None when the merge is not gated."""
        from .store import PROTECTED
        if getattr(self, '_trial', False) or self.branches[target]['kind'] not in PROTECTED:
            return None
        heads = [self.commits[self.branches[b]['head']]['state'] for b in (source, target)]
        if not any(o['class'] == TEST for st in heads for o in st['objects'].values()):
            return None
        trial = self._rt_trial()
        try:
            r = trial.merge(source, target, resolutions, None, change_set)
        except BpaError:
            return None                      # the merge itself fails with its own error
        if not r.get('merged'):
            return None
        old, new = heads[1], trial._state(target)[0]
        if not any(trial._is_rule(o['class']) and (old['objects'].get(oid) or {}).get('head') != o['head']
                   for oid, o in new['objects'].items()):
            return None
        report = trial._rt_run(target)
        if not report['tests']:
            return None
        if report['failed']:
            raise BpaError('RULE.TESTS_FAILED', {'tests': len(report['tests']), 'passed': report['passed'],
                                                 'failed': [t for t in report['tests'] if not t['passed']]})
        return {'tests': len(report['tests']), 'passed': report['passed']}

"""Schedules of BPA 1.0-rc12 (STD-TXN-095; DEC-117, findings LV-13, DM-2 and DM-3 of PH-2
step 22): the class `Schedule`, the slots of a rule, the misfire policy and the firing of a
slot. Mixed into the reference store."""
import copy
import datetime

from . import BpaError
from .periods import derived_uuid
from .values import local_to_instant, parse_date

SCHEDULE = 'Schedule'
MISFIRE = ('skip', 'fire_once', 'fire_all')
TARGETS = {'port': ('target', 'port', 'params'), 'logic': ('asset', 'function', 'args'),
           'workflow': ('definition', 'variables'), 'close_period': ('period',)}
REQUIRED = {'port': ('target', 'port'), 'logic': ('asset', 'function'), 'workflow': ('definition',),
            'close_period': ('period',)}
MEMBERS = ('name', 'rule', 'time_zone', 'window', 'misfire', 'target', 'run_as', 'enabled', 'paused', 'branch',
           'description')
FIELDS = (('minute', 0, 59), ('hour', 0, 23), ('day', 1, 31), ('month', 1, 12), ('weekday', 0, 6))
MAX_SLOTS = 1000
FMT = '%Y-%m-%dT%H:%M:%S.%fZ'


def _invalid(reason, **kw):
    return BpaError('MODEL.INVALID_VALUE', dict({'reason': reason}, **kw))


def parse_cron(text):
    """`minute hour day month weekday`: numbers, `*`, lists, ranges and steps; weekday 0 is Sunday."""
    parts = text.split() if isinstance(text, str) else []
    if len(parts) != 5:
        raise _invalid('a cron rule has five fields: minute hour day month weekday')
    out = []
    for part, (name, lo, hi) in zip(parts, FIELDS):
        vals = set()
        for item in part.split(','):
            rng, _, step = item.partition('/')
            if (step and (not step.isdigit() or int(step) < 1)) or (not step and '/' in item):
                raise _invalid('a step is a positive number', field=name)
            if rng == '*':
                a, b = lo, hi
            else:
                a, _, b = rng.partition('-')
                if not a.isdigit() or (b and not b.isdigit()) or ('-' in rng and not b):
                    raise _invalid('a field holds numbers, ranges, lists, steps or *', field=name)
                a, b = int(a), int(b) if b else (hi if step else int(a))
            if not lo <= a <= b <= hi:
                raise _invalid('a value is outside the field', field=name)
            vals.update(range(a, b + 1, int(step) if step else 1))
        out.append({'values': vals, 'any': part == '*'})
    return out


def _time(text):
    if not isinstance(text, str) or len(text) != 5 or text[2] != ':' or not (text[:2] + text[3:]).isdigit() \
            or not (int(text[:2]) < 24 and int(text[3:]) < 60):
        raise _invalid('at is a local time HH:MM')
    return text + ':00'


def check_schedule(b):
    """DAT-Schedule (STD-TXN-095)."""
    if any(k not in MEMBERS for k in b):
        raise _invalid('unknown member of a schedule')
    rule = b.get('rule')
    if not isinstance(rule, dict) or (set(rule) != {'cron'} and set(rule) != {'calendar', 'at'}):
        raise BpaError('MODEL.DECLARATION_INCOMPLETE', 'a rule is {cron} or {calendar, at}')
    if 'cron' in rule:
        parse_cron(rule['cron'])
    else:
        if not isinstance(rule['calendar'], str) or not rule['calendar'].startswith('ubos://'):
            raise _invalid('calendar is the URI of a business calendar')
        _time(rule['at'])
    local_to_instant('2026-01-01', '00:00:00', b.get('time_zone', 'UTC'))
    w = b.get('window')
    if w is not None:
        if not isinstance(w, dict) or any(k not in ('from', 'to') for k in w):
            raise _invalid('a window is {from, to} of dates')
        for k in w:
            parse_date(w[k])
        if w.get('from') and w.get('to') and not w['from'] < w['to']:
            raise _invalid('empty window')
    if b.get('misfire', 'fire_once') not in MISFIRE:
        raise _invalid('misfire is skip, fire_once or fire_all')
    t = b.get('target')
    if not isinstance(t, dict) or t.get('kind') not in TARGETS:
        raise BpaError('MODEL.DECLARATION_INCOMPLETE', 'a target is {kind: port | logic | workflow | close_period, …}')
    if any(k not in ('kind',) + TARGETS[t['kind']] for k in t) or any(k not in t for k in REQUIRED[t['kind']]):
        raise _invalid('the members of a %s target are %s' % (t['kind'], ', '.join(TARGETS[t['kind']])))
    from . import expr
    for v in _exprs(t):
        expr.parse(v)
    if not isinstance(b.get('run_as'), str) or not b['run_as'].startswith('did:'):
        raise BpaError('MODEL.DECLARATION_INCOMPLETE', 'run_as is the DID of the principal a firing runs as')


def _exprs(v):
    if isinstance(v, dict):
        if set(v) == {'expr'}:
            if not isinstance(v['expr'], str) or not v['expr'].strip():
                raise _invalid('expr is an L1 expression')
            yield v['expr']
        else:
            for x in v.values():
                yield from _exprs(x)
    elif isinstance(v, list):
        for x in v:
            yield from _exprs(x)


class Schedules:
    """Mixed into Store."""

    def _sched_init(self):
        self.schedule_fired = {}        # (branch, schedule object, slot) -> process id

    def _sched_obj(self, branch, ref):
        st = self._state(branch)[0]
        oid = self._resolve(st, ref) if isinstance(ref, str) and ref.startswith('ubos://') else ref
        o = st['objects'].get(oid) if isinstance(oid, str) else None
        if o is None or SCHEDULE not in self._cls(o['class'])['linearization'] or not o['timeline'] \
                or self.versions[o['head']]['tombstone']:
            raise BpaError('IAM.NOT_FOUND', 'unknown schedule')
        return oid, self._current_body(self.versions[o['head']])

    def _schedule_days(self, branch, b, d):
        """Whether the local date `d` is a day of the rule, and the local times of its slots."""
        rule = b['rule']
        w = b.get('window') or {}
        if (w.get('from') and d.isoformat() < w['from']) or (w.get('to') and d.isoformat() >= w['to']):
            return []
        if 'cron' in rule:
            mi, ho, dom, mon, dow = parse_cron(rule['cron'])
            wd = (d.weekday() + 1) % 7
            if d.month not in mon['values']:
                return []
            in_dom, in_dow = d.day in dom['values'], wd in dow['values']
            # classic cron: when day and weekday are both restricted, either matches
            day_ok = (in_dom or in_dow) if not dom['any'] and not dow['any'] else (in_dom and in_dow)
            if not day_ok:
                return []
            return ['%02d:%02d:00' % (h, m) for h in sorted(ho['values']) for m in sorted(mi['values'])]
        r = self.business_day({'branch': branch, 'calendar': rule['calendar'], 'fn': 'is_business_day',
                               'date': d.isoformat(), 'asof': d.isoformat()})
        return [_time(rule['at'])] if r['value'] else []

    def _schedule_slots(self, branch, b, after, to, inclusive=True):
        """The slots s of the rule with after < s <= to (or < to), in order."""
        tz = b.get('time_zone', 'UTC')
        d0 = datetime.datetime.strptime(after, FMT).date() - datetime.timedelta(days=1)
        d1 = datetime.datetime.strptime(to, FMT).date() + datetime.timedelta(days=1)
        if (d1 - d0).days > 3700:
            raise BpaError('LOGIC.LIMIT_EXCEEDED', 'the range of a schedule read is at most ten years')
        out, d = [], d0
        while d <= d1:
            for t in self._schedule_days(branch, b, d):
                s = local_to_instant(d.isoformat(), t, tz)      # a gap: the first instant after it; a fold: the earlier
                if after < s and (s <= to if inclusive else s < to) and (not out or out[-1] < s):
                    out.append(s)
                    if len(out) > MAX_SLOTS:
                        raise BpaError('LOGIC.LIMIT_EXCEEDED', 'more than %d slots' % MAX_SLOTS)
            d += datetime.timedelta(days=1)
        return out

    def schedule_slots(self, i):
        """`schedule_slots {branch, schedule, from, to}`: the slots s with from <= s < to."""
        branch = i.get('branch', 'main')
        oid, b = self._sched_obj(branch, i.get('schedule'))
        frm = (datetime.datetime.strptime(i['from'], FMT) - datetime.timedelta(microseconds=1)).strftime(FMT)
        return {'schedule': oid, 'slots': self._schedule_slots(branch, b, frm, i['to'], inclusive=False)}

    def schedule_due(self, i):
        """`schedule_due {branch, schedule, after}`: the slots to fire now, after the misfire policy."""
        branch = i.get('branch', 'main')
        oid, b = self._sched_obj(branch, i.get('schedule'))
        if b.get('enabled') is False or b.get('paused'):
            return {'schedule': oid, 'fire': [], 'skipped': []}
        slots = [s for s in self._schedule_slots(branch, b, i['after'], self.now)
                 if (branch, oid, s) not in self.schedule_fired]
        on_time = [s for s in slots if s == self.now]
        missed = [s for s in slots if s < self.now]
        policy = b.get('misfire', 'fire_once')
        fire = missed if policy == 'fire_all' else missed[-1:] if policy == 'fire_once' else []
        return {'schedule': oid, 'fire': fire + on_time, 'skipped': [s for s in missed if s not in fire]}

    def _schedule_value(self, v, env):
        from .expr import eval_expr
        if isinstance(v, dict):
            if set(v) == {'expr'}:
                return eval_expr({'expr': v['expr'], 'params_types': env['types'], 'params': env['values'],
                                  'ctx': {'now': self.now}})['value']
            return {k: self._schedule_value(x, env) for k, x in v.items()}
        if isinstance(v, list):
            return [self._schedule_value(x, env) for x in v]
        return copy.deepcopy(v)

    def fire_schedule(self, i):
        """`fire_schedule {branch, schedule, slot}`: run the target for one slot, once."""
        branch = i.get('branch', 'main')
        self._check_active(branch)
        oid, b = self._sched_obj(branch, i.get('schedule'))
        slot = i.get('slot')
        if b.get('enabled') is False or b.get('paused'):
            raise BpaError('FLOW.TRANSITION_NOT_ALLOWED', {'reason': 'the schedule is disabled or paused'})
        before = (datetime.datetime.strptime(slot, FMT) - datetime.timedelta(microseconds=1)).strftime(FMT)
        if self._schedule_slots(branch, b, before, slot) != [slot]:
            raise _invalid('not a slot of the schedule', slot=slot)
        if slot > self.now:
            raise _invalid('the slot is in the future', slot=slot)
        target = b.get('branch') or branch
        key = (target, oid, slot)
        if key in self.schedule_fired:
            return {'schedule': oid, 'slot': slot, 'status': 'duplicate', 'process_id': self.schedule_fired[key]}
        from zoneinfo import ZoneInfo
        local = datetime.datetime.strptime(slot, FMT).replace(tzinfo=datetime.timezone.utc).astimezone(
            ZoneInfo(b.get('time_zone', 'UTC')))
        env = {'types': {'slot': {'name': 'slot', 'type': 'instant'}, 'date': {'name': 'date', 'type': 'date'},
                         'year': {'name': 'year', 'type': 'integer'}, 'month': {'name': 'month', 'type': 'integer'},
                         'day': {'name': 'day', 'type': 'integer'}},
               'values': {'slot': slot, 'date': local.date().isoformat(), 'year': local.year, 'month': local.month,
                          'day': local.day}}
        t = self._schedule_value({k: v for k, v in b['target'].items() if k != 'kind'}, env)
        pid = derived_uuid('ubos.schedule.v1', oid, slot)
        proc = {'process_id': pid, 'kind': 'schedule', 'initiator': b['run_as'],
                'trigger': {'type': 'schedule', 'schedule': oid, 'slot': slot}}
        kind = b['target']['kind']
        out = {'schedule': oid, 'slot': slot, 'status': 'fired', 'process_id': pid, 'target': dict(t, kind=kind)}
        # 1.0-rc13 (DEC-125 item 3): the host states what its directory says of the principal the
        # firing runs as — its kind and role (`ctx`), the grants of its credential (`grants`).
        # The principal is the schedule's, never the host's.
        host = i.get('ctx')
        if host is not None:
            if not isinstance(host, dict):
                raise BpaError('MODEL.INVALID_VALUE', {'reason': 'the context of a firing is a map', 'field': 'ctx'})
            if host.get('principal') is not None and host['principal'] != b['run_as']:
                raise BpaError('MODEL.INVALID_VALUE', {'reason': 'a firing runs as the principal of the schedule',
                                                       'field': 'ctx'})
        if i.get('grants') is not None and not isinstance(i['grants'], list):
            raise BpaError('MODEL.INVALID_VALUE', {'reason': 'grants is a list', 'field': 'grants'})

        def as_principal(inp):
            if host is not None:
                inp['ctx'] = dict(host, principal=b['run_as'])
            if i.get('grants') is not None:
                inp['grants'] = list(i['grants'])
            return inp
        if kind == 'port':
            out['result'] = self.execute(as_principal({'branch': target, 'target': t['target'], 'port': t['port'],
                                                       'params': t.get('params') or {}, 'process': proc})).get('result')
        elif kind == 'logic':
            out['result'] = self.execute(as_principal({'branch': target, 'asset': t['asset'], 'function': t['function'],
                                                       'args': t.get('args') or [], 'process': proc})).get('result')
        elif kind == 'workflow':
            r = self.start_workflow({'branch': target, 'definition': t['definition'],
                                     'instance_id': derived_uuid('ubos.schedule.instance.v1', oid, slot),
                                     'variables': t.get('variables') or {}, 'process': proc,
                                     'ctx': {k: host[k] for k in ('principal_kind', 'role') if host.get(k) is not None}
                                     if host else {}})
            out['result'] = {'instance_id': r.get('instance_id'), 'status': r.get('status')}
        else:
            st = self._state(target)[0]
            period = self._resolve(st, t['period']) if str(t['period']).startswith('ubos://') else t['period']
            r = self.close_period({'branch': target, 'period': period, 'process': proc,
                                   'artefact_id': derived_uuid('ubos.schedule.close.v1', oid, slot)})
            out['result'] = {k: r[k] for k in ('tag', 'artefact_id', 'cseq') if k in r}
        self.schedule_fired[key] = pid
        return out

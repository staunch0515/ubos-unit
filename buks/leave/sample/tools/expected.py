#!/usr/bin/env python3
"""Expected results of the leave sample organisation.

Reads the hand-written source data of this folder
  organisation.json     departments, employees, leave types, policy, opening balances
  calendar-2027.json    weekend days and holidays (time zone UTC)
  requests-2027.json    the requests of 2027 with the actions taken on them
applies the business rules of the leave requirements (FR-LEAVE-011 ... 052) and writes
  expected-balances.csv   per employee and leave type: the balance at each month end, the
                          days lapsed at the year end and the days carried over
  expected-requests.csv   per request: outcome, approvers, escalations, refused actions
  expected-ledger.csv     every balance entry in posting order

The outputs are generated files: never edit them by hand. The script is independent of any
implementation: Python standard library only.

Usage: python3 buks/leave/sample/tools/expected.py           write the outputs
       python3 buks/leave/sample/tools/expected.py --check   fail if an output is stale
"""
import csv
import io
import json
import os
import sys
from datetime import date, timedelta

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..')
WEEKDAYS = ['Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday', 'Sunday']
DAY = timedelta(days=1)


def load(name):
    with open(os.path.join(ROOT, name), encoding='utf-8') as fh:
        return json.load(fh)


class DataError(Exception):
    pass


class Calendar:
    def __init__(self, data):
        self.weekend = {WEEKDAYS.index(d) for d in data['weekend']}
        self.holidays = {date.fromisoformat(h['date']) for h in data['holidays']}

    def is_business_day(self, d):
        return d.weekday() not in self.weekend and d not in self.holidays

    def business_days(self, first, last):
        """Business days from first to last, both included."""
        n, d = 0, first
        while d <= last:
            n += self.is_business_day(d)
            d += DAY
        return n

    def add_business_days(self, d, n):
        """The n-th business day after d (d itself is not counted)."""
        while n > 0:
            d += DAY
            n -= self.is_business_day(d)
        return d


class Organisation:
    def __init__(self, data):
        self.emp = {e['id']: e for e in data['employees']}
        self.dept = {d['id']: d for d in data['departments']}
        self.hr = data['hr_approver']
        self.types = {t['id']: t for t in data['leave_types']}
        self.two_level_above = data['policy']['two_level_above_days']
        self.escalation_days = data['policy']['escalation_business_days']
        self.opening = data['opening_balances']
        self.year = data['leave_year']
        if data['time_zone'] != 'UTC':
            raise DataError('the sample organisation uses UTC')
        heads = {d['head'] for d in self.dept.values()}
        if self.hr in heads:
            raise DataError('the HR approver must not be a department head')
        for e in self.emp.values():
            d = self.dept[e['department']]
            want = None if e['id'] == d['head'] else d['head'] if e['id'] == d['manager'] else d['manager']
            if e['manager'] != want:
                raise DataError('%s: manager %s, expected %s' % (e['id'], e['manager'], want))

    def ladder(self, requester):
        """Distinct approvers in escalation order: manager, department head, HR approver;
        the requester is never on the ladder of their own request."""
        e = self.emp[requester]
        out = []
        for a in (e['manager'], self.dept[e['department']]['head'], self.hr):
            if a and a != requester and a not in out:
                out.append(a)
        return out

    def chain(self, requester, days):
        """Required approval steps as ladder levels: the first approver, and the department
        head as well when the request is longer than the threshold."""
        ladder = self.ladder(requester)
        steps = [0]
        head = self.dept[self.emp[requester]['department']]['head']
        if days > self.two_level_above and head in ladder and ladder.index(head) > 0:
            steps.append(ladder.index(head))
        return ladder, steps


class Run:
    def __init__(self):
        self.org = Organisation(load('organisation.json'))
        self.cal = Calendar(load('calendar-2027.json'))
        src = load('requests-2027.json')
        self.year = self.org.year
        self.versions = sorted((date.fromisoformat(v['effective']), v) for v in src['package_versions'])
        self.requests = src['requests']
        self.balance = {}            # (employee, type) -> days
        self.ledger = []             # rows of expected-ledger.csv
        self.month_end = {}          # (employee, type) -> [12 balances]
        self.totals = {}             # (employee, type) -> dict of entry kind -> days
        self.state = {}              # request id -> working state
        self.lapsed, self.carried = {}, {}

    # ---- ledger -------------------------------------------------------------------------
    def post(self, day, emp, typ, kind, days, request=''):
        if days == 0:
            return
        key = (emp, typ)
        self.balance[key] = self.balance.get(key, 0) + days
        if self.balance[key] < 0:
            raise DataError('negative balance %s %s on %s' % (emp, typ, day))
        self.totals.setdefault(key, {}).setdefault(kind, 0)
        self.totals[key][kind] += days
        self.ledger.append([len(self.ledger) + 1, day.isoformat(), emp, typ, kind, days, request, self.balance[key]])

    def reserved(self, emp, typ):
        return sum(s['days'] for s in self.state.values()
                   if s['status'] == 'pending' and s['employee'] == emp and s['type'] == typ)

    def version_on(self, day):
        return [v for (d, v) in self.versions if d <= day][-1]

    # ---- request life -------------------------------------------------------------------
    def assign(self, s, level, day):
        s['level'] = level
        s['due'] = self.cal.add_business_days(day, self.org.escalation_days)

    def submit(self, r, day):
        emp, typ = r['employee'], r['type']
        first, last = date.fromisoformat(r['from']), date.fromisoformat(r['to'])
        version = self.version_on(day)
        if 'reason_code' in r:
            adds = version.get('adds')
            if not adds or r['reason_code'] not in adds['values']:
                raise DataError('%s: reason_code not known to version %s' % (r['id'], version['version']))
        s = {'id': r['id'], 'employee': emp, 'type': typ, 'from': first, 'to': last, 'days': None,
             'submitted': day, 'version': version['version'], 'reason_code': r.get('reason_code', 'none'),
             'status': 'refused', 'reason': '', 'ladder': [], 'steps': [], 'decided_by': [], 'decided_on': None,
             'escalations': [], 'refused_actions': [], 'deducted': 0, 'reversed': 0, 'cancelled_on': None}
        self.state[r['id']] = s
        if first > last or first.year != day.year or last.year != day.year:
            s['reason'] = 'invalid_period'
            return
        s['days'] = self.cal.business_days(first, last)
        if s['days'] == 0:
            s['reason'] = 'no_business_days'
            return
        if s['days'] > self.balance.get((emp, typ), 0) - self.reserved(emp, typ):
            s['reason'] = 'insufficient_balance'
            return
        s['ladder'], s['steps'] = self.org.chain(emp, s['days'])
        s['open_steps'] = list(s['steps'])
        s['status'] = 'pending'
        self.assign(s, s['open_steps'][0], day)

    def act(self, r, a, day):
        s, actor, what = self.state[r['id']], a['by'], a['action']

        def refuse(reason):
            s['refused_actions'].append('%s %s %s %s' % (day.isoformat(), actor, what, reason))

        if what in ('approve', 'reject'):
            if s['status'] != 'pending':
                return refuse('not_pending')
            if actor == s['employee']:
                return refuse('self_approval')
            if actor != s['ladder'][s['level']]:
                return refuse('not_current_approver')
            s['decided_by'].append(actor)
            s['decided_on'] = day
            if what == 'reject':
                s['status'] = 'rejected'
                return
            s['open_steps'] = [x for x in s['open_steps'] if x > s['level']]
            if s['open_steps']:
                return self.assign(s, s['open_steps'][0], day)
            s['status'] = 'approved'
            s['deducted'] = s['days']
            self.post(day, s['employee'], s['type'], 'deduction', -s['days'], s['id'])
        elif what == 'cancel':
            if actor != s['employee']:
                return refuse('not_requester')
            if s['status'] == 'pending':
                s['status'], s['cancelled_on'] = 'cancelled', day
            elif s['status'] == 'approved':
                if s['from'] <= day:
                    return refuse('leave_started')
                s['status'], s['cancelled_on'], s['reversed'] = 'cancelled', day, s['days']
                self.post(day, s['employee'], s['type'], 'reversal', s['days'], s['id'])
            else:
                return refuse('not_cancellable')
        else:
            raise DataError('%s: unknown action %s' % (r['id'], what))

    def escalate(self, day):
        for s in self.state.values():
            while s['status'] == 'pending' and s['due'] < day and s['level'] + 1 < len(s['ladder']):
                on = s['due'] + DAY
                s['escalations'].append('%s %s>%s' % (on.isoformat(), s['ladder'][s['level']], s['ladder'][s['level'] + 1]))
                self.assign(s, s['level'] + 1, on)

    # ---- the year -----------------------------------------------------------------------
    def run(self):
        org, year = self.org, self.year
        first = date(year, 1, 1)
        if date.fromisoformat(org.opening['as_of']) != first:
            raise DataError('opening balances must be as of 1 January')
        events = {}
        for r in self.requests:
            events.setdefault(date.fromisoformat(r['submitted']), [[], []])[0].append(r)
            last = date.fromisoformat(r['submitted'])
            for a in r['actions']:
                d = date.fromisoformat(a['date'])
                if d < last:
                    raise DataError('%s: actions out of order' % r['id'])
                last = d
                events.setdefault(d, [[], []])[1].append((r, a))
        if any(d.year != year for d in events):
            raise DataError('every event must lie in %d' % year)
        ids = [r['id'] for r in self.requests]
        if ids != sorted(set(ids)):
            raise DataError('request ids must be unique and ascending')
        keys = [(e, t) for e in org.emp for t in org.types]
        for (e, t) in keys:
            self.post(first, e, t, 'carry_in', org.opening[t][e])
        day = first
        while day.year == year:
            if day == first:                                   # annual grant
                for (e, t) in keys:
                    self.post(day, e, t, 'grant', org.types[t]['entitlement_days'])
            self.escalate(day)                                 # timers before the day's actions
            subs, acts = events.get(day, [[], []])
            for r in subs:
                self.submit(r, day)
            for r, a in acts:
                self.act(r, a, day)
            if (day + DAY).month != day.month:
                for k in keys:
                    self.month_end.setdefault(k, []).append(self.balance.get(k, 0))
            day += DAY
        last = date(year, 12, 31)                              # year-end close
        for s in self.state.values():
            if s['status'] == 'pending':
                s['status'], s['decided_by'], s['decided_on'] = 'rejected', ['year_end'], last
        for (e, t) in keys:
            bal = self.balance.get((e, t), 0)
            carry = min(bal, org.types[t]['carry_over_cap_days'])
            self.post(last, e, t, 'lapse', carry - bal)
            self.lapsed[(e, t)], self.carried[(e, t)] = bal - carry, carry
        for r in self.requests:
            if self.state[r['id']]['status'] != r['expect']:
                raise DataError('%s: outcome %s, the source data expects %s'
                                % (r['id'], self.state[r['id']]['status'], r['expect']))
        return self

    # ---- outputs ------------------------------------------------------------------------
    def tables(self):
        org, year = self.org, self.year
        months = ['%d-%02d' % (year, m) for m in range(1, 13)]
        bal = [['employee', 'name', 'department', 'leave_type', 'carry_in', 'granted', 'deducted', 'reversed']
               + months + ['lapsed', 'carry_over']]
        for e in org.emp:
            for t in org.types:
                tot = self.totals.get((e, t), {})
                row = [e, org.emp[e]['name'], org.emp[e]['department'], t, tot.get('carry_in', 0), tot.get('grant', 0),
                       -tot.get('deduction', 0), tot.get('reversal', 0)] + self.month_end[(e, t)] \
                    + [self.lapsed[(e, t)], self.carried[(e, t)]]
                if row[4] + row[5] - row[6] + row[7] != row[-1] + row[-2] or row[-3] != row[-1] + row[-2]:
                    raise DataError('balance of %s %s does not tie out' % (e, t))
                bal.append(row)
        req = [['request', 'employee', 'leave_type', 'from', 'to', 'days', 'submitted', 'written_in_version',
                'reason_code', 'status', 'refusal_reason', 'approval_steps', 'decided_by', 'decided_on',
                'escalations', 'refused_actions', 'deducted', 'reversed', 'cancelled_on']]
        for r in self.requests:
            s = self.state[r['id']]
            req.append([s['id'], s['employee'], s['type'], s['from'].isoformat(), s['to'].isoformat(),
                        '' if s['days'] is None else s['days'], s['submitted'].isoformat(), s['version'], s['reason_code'],
                        s['status'], s['reason'], ' '.join(s['ladder'][i] for i in s['steps']), ' '.join(s['decided_by']),
                        s['decided_on'].isoformat() if s['decided_on'] else '', '; '.join(s['escalations']),
                        '; '.join(s['refused_actions']), s['deducted'], s['reversed'],
                        s['cancelled_on'].isoformat() if s['cancelled_on'] else ''])
        led = [['seq', 'date', 'employee', 'leave_type', 'entry', 'days', 'request', 'balance_after']] + self.ledger
        return {'expected-balances.csv': bal, 'expected-requests.csv': req, 'expected-ledger.csv': led}


def render(rows):
    buf = io.StringIO()
    csv.writer(buf, lineterminator='\n').writerows(rows)
    return buf.getvalue()


def main():
    check = '--check' in sys.argv
    try:
        run = Run().run()
        tables = run.tables()
    except DataError as e:
        print('leave sample: data error: %s' % e)
        return 1
    stale = []
    for name, rows in tables.items():
        text, path = render(rows), os.path.join(ROOT, name)
        if check:
            old = open(path, encoding='utf-8').read() if os.path.exists(path) else None
            if old != text:
                stale.append(name)
        else:
            with open(path, 'w', encoding='utf-8', newline='') as fh:
                fh.write(text)
    st = [s['status'] for s in run.state.values()]
    print('leave sample: %d employees, %d requests (%s), %d ledger entries, %d escalations'
          % (len(run.org.emp), len(st), ', '.join('%d %s' % (st.count(k), k) for k in ('approved', 'rejected', 'refused', 'cancelled')),
             len(run.ledger), sum(len(s['escalations']) for s in run.state.values())))
    if stale:
        print('leave sample: errors: %d (stale: %s; run tools/expected.py)' % (len(stale), ', '.join(stale)))
        return 1
    print('leave sample: errors: 0' + (' (outputs are current)' if check else ' (outputs written)'))
    return 0


if __name__ == '__main__':
    sys.exit(main())

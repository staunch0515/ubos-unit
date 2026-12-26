#!/usr/bin/env python3
"""Expected outcomes of the rooms sample organisation.

Reads the hand-written source data of this folder
  organisation.json       people, rooms, the room manager, the rooms administrator
  actions-2027-w09.json   every action of the sample week 2027-03-01 ... 2027-03-05, in order
applies the business rules of the meeting-room booking requirements (FR-ROOMS-011 ... 042)
and writes
  expected-bookings.csv   per booking: slot, states, who decides and decided, its history
  expected-refusals.csv   per refused action: the reason, the rule, the slots in the way
  expected-calendar.csv   the rows of every calendar and own-bookings listing of the week

The outputs are generated files: never edit them by hand. The script is independent of any
implementation: Python standard library only.

Usage: python3 buks/rooms/sample/tools/expected.py           write the outputs
       python3 buks/rooms/sample/tools/expected.py --check   fail if an output is stale
"""
import csv
import io
import json
import os
import sys
from datetime import datetime, timedelta

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..')
ACTIONS = 'actions-2027-w09.json'
FORM = '%Y-%m-%dT%H:%MZ'
HOLDING = ('pending', 'confirmed')
FINAL = ('rejected', 'cancelled', 'expired')
LISTINGS = ('calendar', 'my_bookings')
SCENARIOS = ['SCN-70%d' % n for n in range(1, 7)]


def load(name):
    with open(os.path.join(ROOT, name), encoding='utf-8') as fh:
        return json.load(fh)


class DataError(Exception):
    pass


class Refused(Exception):
    """A refusal: an explained error that changes nothing."""

    def __init__(self, reason, rule='', slots=()):
        super().__init__(reason)
        self.reason, self.rule, self.slots = reason, rule, list(slots)


def instant(text):
    try:
        return datetime.strptime(text, FORM)
    except (TypeError, ValueError):
        raise DataError('not an instant in the form 2027-03-01T08:00Z: %r' % (text,))


def text(t):
    return t.strftime(FORM) if t else ''


def one(reasons, what):
    """The single refusal of an action. The requirements give the reasons no order, so the
    sample never breaks two rules with one action."""
    if len(reasons) > 1:
        raise DataError('%s breaks more than one rule (%s); the sample must be unambiguous'
                        % (what, ', '.join(r.reason for r in reasons)))
    if reasons:
        raise reasons[0]


class Sample:
    def __init__(self, org, src):
        if org['time_zone'] != 'UTC':
            raise DataError('the sample organisation uses UTC')
        self.quarter = org['policy']['slot_minutes']
        self.people = {p['id']: p for p in org['people']}
        self.rooms = {r['id']: dict(r, state='active') for r in org['rooms']}
        self.admin = org['rooms_administrator']
        if self.admin not in self.people:
            raise DataError('the rooms administrator is not a person of the organisation')
        if len({r['name'] for r in self.rooms.values()}) != len(self.rooms):
            raise DataError('room names are unique (FR-ROOMS-011)')
        for r in self.rooms.values():
            try:
                self.check_mark(r['requires_approval'], r['manager'])
            except Refused as e:
                raise DataError('room %s: %s' % (r['id'], e.reason))
            if r['capacity'] < 1:
                raise DataError('room %s: the capacity is at least 1' % r['id'])
        self.src = src
        self.now = instant(src['starts_at'])
        self.bookings = {}        # label -> booking, in the order of submission
        self.refusals, self.listings, self.outcomes = [], [], {}

    # ---- rules -------------------------------------------------------------------------
    def check_mark(self, requires_approval, manager):
        """FR-ROOMS-011: the mark needs a room manager, who is not the rooms administrator."""
        if manager is not None and manager not in self.people:
            raise DataError('unknown person %r' % (manager,))
        reasons = []
        if requires_approval and manager is None:
            reasons.append(Refused('manager_required'))
        if manager is not None and manager == self.admin:
            reasons.append(Refused('manager_is_administrator'))
        one(reasons, 'the mark of a room')

    def slot_rule(self, start, end):
        """FR-ROOMS-022, the first three rules: the name of the rule a slot breaks, or None."""
        if not start < end:
            return 'start_before_end'
        broken = []
        # the last instant of the slot is on the day of the start: the end is at most the
        # first instant of the next day (24:00)
        if end > datetime(start.year, start.month, start.day) + timedelta(days=1):
            broken.append('same_day')
        if start.minute % self.quarter or end.minute % self.quarter:
            broken.append('quarter_hours')
        if len(broken) > 1:
            raise DataError('a slot breaks more than one rule (%s)' % ', '.join(broken))
        return broken[0] if broken else None

    def in_the_way(self, room, start, end, but=None):
        """FR-ROOMS-023: the bookings of the room that hold a slot overlapping [start, end),
        in the order of start. The calendar lists the same data (FR-ROOMS-041)."""
        hit = [b for b in self.bookings.values()
               if b['room'] == room and b['state'] in HOLDING and b is not but
               and b['start'] < end and start < b['end']]
        return sorted(hit, key=lambda b: (b['start'], b['n']))

    def slot_reasons(self, room, start, end, but=None):
        reasons = []
        rule = self.slot_rule(start, end)
        if rule:
            reasons.append(Refused('invalid_slot', rule))
        else:
            # the start is later than the time of submission
            if start <= self.now:
                reasons.append(Refused('slot_in_past'))
            hit = self.in_the_way(room, start, end, but)
            if hit:
                reasons.append(Refused('room_occupied', slots=[(b['start'], b['end']) for b in hit]))
        return reasons

    def decider_of(self, room, requester):
        """FR-ROOMS-031: the room manager; the rooms administrator for the manager's own."""
        manager = self.rooms[room]['manager']
        return self.admin if requester == manager else manager

    def step(self, b, by, what, with_slot=False):
        b['history'].append((self.now if by else b['start'], by, what, b['state'],
                             (b['start'], b['end']) if with_slot else None))

    def expire(self):
        """FR-ROOMS-033: a booking still pending at the start of its slot is expired at
        that instant."""
        for b in self.bookings.values():
            if b['state'] == 'pending' and b['start'] <= self.now:
                b['state'], b['closed_at'], b['decider'] = 'expired', b['start'], ''
                self.step(b, '', 'expired')

    # ---- actions -----------------------------------------------------------------------
    def booking(self, a):
        b = self.bookings.get(a.get('booking'))
        if b is None:
            raise DataError('%s names no stored booking' % a['id'])
        return b

    def book(self, a):
        room = self.rooms[a['room']]
        start, end = instant(a['start']), instant(a['end'])
        # FR-ROOMS-021: the requester is the person who acts; no submission names one
        if 'requester' in a:
            raise DataError('%s names a requester: a booking is submitted by the person who acts' % a['id'])
        reasons = []
        if room['state'] == 'retired':
            reasons.append(Refused('room_retired'))
        one(reasons + self.slot_reasons(a['room'], start, end), a['id'])
        label = a.get('booking')
        if not label or label in self.bookings:
            raise DataError('%s is accepted and needs a new booking label' % a['id'])
        b = {'label': label, 'n': len(self.bookings), 'action': a['id'], 'room': a['room'],
             'requester': a['by'], 'title': a['title'], 'start': start, 'end': end,
             'submitted_at': self.now, 'decider': '', 'decided_by': '', 'decided_at': None,
             'reason': '', 'cancelled_by': '', 'closed_at': None, 'moves': 0, 'history': []}
        if room['requires_approval']:
            b['state'], b['decider'] = 'pending', self.decider_of(a['room'], a['by'])
        else:
            b['state'] = 'confirmed'
        b['first_state'] = b['state']
        self.bookings[label] = b
        self.step(b, a['by'], 'submitted', True)
        return b['state'] + (' ' + b['decider'] if b['decider'] else '')

    def decide(self, a):
        b = self.booking(a)
        if b['state'] != 'pending':
            raise DataError('%s decides a booking that is not pending: the sample does not do that' % a['id'])
        if a['by'] != b['decider']:
            raise Refused('not_approver')
        if a['action'] == 'approve':
            b['state'] = 'confirmed'
        else:
            if not a.get('reason'):
                raise DataError('%s: a rejection states a reason (FR-ROOMS-032)' % a['id'])
            b['state'], b['reason'], b['closed_at'] = 'rejected', a['reason'], self.now
        b['decided_by'], b['decided_at'], b['decider'] = a['by'], self.now, ''
        self.step(b, a['by'], 'approved' if a['action'] == 'approve' else 'rejected')
        return b['state']

    def cancel(self, a):
        b = self.booking(a)
        room = self.rooms[b['room']]
        reasons = []
        if a['by'] not in (b['requester'], room['manager'], self.admin):
            reasons.append(Refused('not_allowed'))
        if b['state'] in FINAL or b['end'] <= self.now:
            reasons.append(Refused('not_cancellable'))
        one(reasons, a['id'])
        if a['by'] != b['requester'] and not a.get('reason'):
            raise DataError('%s: the room manager and the rooms administrator state a reason (FR-ROOMS-024)' % a['id'])
        b['state'], b['cancelled_by'], b['closed_at'], b['decider'] = 'cancelled', a['by'], self.now, ''
        b['reason'] = a.get('reason', '')
        self.step(b, a['by'], 'cancelled')
        return 'cancelled'

    def withdraw(self, a):
        """FR-ROOMS-033: the requester withdraws the open decision; the booking is cancelled."""
        b = self.booking(a)
        if b['state'] != 'pending' or a['by'] != b['requester']:
            raise DataError('%s: only the requester of a pending booking withdraws its decision' % a['id'])
        b['state'], b['cancelled_by'], b['closed_at'], b['decider'] = 'cancelled', a['by'], self.now, ''
        self.step(b, a['by'], 'withdrawn')
        return 'cancelled'

    def move(self, a):
        b = self.booking(a)
        if a['by'] != b['requester'] or b['state'] not in HOLDING:
            raise DataError('%s: the sample moves only bookings that hold a slot, by their requester' % a['id'])
        start, end = instant(a['start']), instant(a['end'])
        one(self.slot_reasons(b['room'], start, end, but=b), a['id'])
        b['start'], b['end'], b['moves'] = start, end, b['moves'] + 1
        if self.rooms[b['room']]['requires_approval']:
            # decided again (FR-ROOMS-025)
            b['state'], b['decider'] = 'pending', self.decider_of(b['room'], b['requester'])
            b['decided_by'], b['decided_at'] = '', None
        self.step(b, a['by'], 'moved', True)
        return b['state'] + (' ' + b['decider'] if b['decider'] else '')

    def administrator(self, a):
        if a['by'] != self.admin:
            raise DataError('%s: the sample lets only the rooms administrator maintain the rooms' % a['id'])

    def set_approval(self, a):
        self.administrator(a)
        room = self.rooms[a['room']]
        self.check_mark(a['requires_approval'], a.get('manager'))
        room['requires_approval'], room['manager'] = a['requires_approval'], a.get('manager')
        return 'accepted'

    def set_administrator(self, a):
        self.administrator(a)
        if a['administrator'] not in self.people:
            raise DataError('unknown person %r' % (a['administrator'],))
        if any(r['manager'] == a['administrator'] for r in self.rooms.values()):
            raise Refused('manager_is_administrator')
        self.admin = a['administrator']
        return 'accepted'

    def retire(self, a):
        self.administrator(a)
        room = self.rooms[a['room']]
        if room['state'] != 'active':
            raise DataError('%s retires a room that is not active' % a['id'])
        room['state'] = 'retired'
        return 'accepted'

    def listing(self, a):
        """FR-ROOMS-041: the bookings whose slot starts on one of the days, ordered by
        start, then by room name (then by submission); only those that hold a slot unless
        the final states are asked for. A person's own bookings: every state."""
        if a['action'] == 'my_bookings':
            rows = [b for b in self.bookings.values() if b['requester'] == a['by']]
        else:
            first, last = a['from_day'], a['to_day']
            if first > last:
                raise DataError('%s: the range of days is empty' % a['id'])
            rows = [b for b in self.bookings.values()
                    if first <= b['start'].strftime('%Y-%m-%d') <= last
                    and a.get('room', b['room']) == b['room']
                    and (a.get('include_final') or b['state'] in HOLDING)]
            if a.get('room') and a['room'] not in self.rooms:
                raise DataError('%s: unknown room' % a['id'])
        rows.sort(key=lambda b: (b['start'], self.rooms[b['room']]['name'], b['n']))
        self.listings.append((a, [dict(b) for b in rows]))
        return '%d rows' % len(rows)

    # ---- the week ----------------------------------------------------------------------
    def run(self):
        do = {'book': self.book, 'approve': self.decide, 'reject': self.decide, 'cancel': self.cancel,
              'withdraw': self.withdraw, 'move': self.move, 'set_approval': self.set_approval,
              'set_administrator': self.set_administrator, 'retire': self.retire,
              'calendar': self.listing, 'my_bookings': self.listing}
        seen, groups, last = set(), {}, None
        for a in self.src['actions']:
            if a['id'] in seen:
                raise DataError('action %s is written twice' % a['id'])
            seen.add(a['id'])
            at = instant(a['at'])
            if at < self.now:
                raise DataError('%s is earlier than the action before it' % a['id'])
            if a['by'] not in self.people or a['action'] not in do:
                raise DataError('%s: unknown person or action' % a['id'])
            if a.get('room') is not None and a['room'] not in self.rooms:
                raise DataError('%s: unknown room' % a['id'])
            if a.get('scenario') not in SCENARIOS:
                raise DataError('%s names no scenario SCN-701 ... SCN-706' % a['id'])
            if a.get('via', 'decision') != 'decision' or ('via' in a and a['action'] not in ('reject', 'withdraw')):
                raise DataError('%s: `via` is `decision`, on a rejection or a withdrawal' % a['id'])
            if a.get('same_time'):
                g = groups.setdefault(a['same_time'], [])
                if g and (last is None or last.get('same_time') != a['same_time'] or instant(g[0]['at']) != at):
                    raise DataError('%s: submissions at the same time are written together' % a['id'])
                g.append(a)
            self.now = at
            self.expire()
            try:
                outcome = do[a['action']](a)
            except Refused as e:
                outcome = 'refused ' + e.reason + (' ' + e.rule if e.rule else '')
                if a.get('booking') and a['action'] == 'book':
                    raise DataError('%s is refused and stores no booking: it carries no label' % a['id'])
                self.refusals.append((a, e))
            if outcome != a.get('expect'):
                raise DataError('%s: the rules give "%s", the sample expects "%s"' % (a['id'], outcome, a.get('expect')))
            self.outcomes[a['id']] = outcome
            self.invariants(a['id'])
            last = a
        for name, g in groups.items():
            won = [a for a in g if not self.outcomes[a['id']].startswith('refused')]
            if len(g) < 2 or len(won) != 1 or any(self.outcomes[a['id']] != 'refused room_occupied' for a in g if a not in won):
                raise DataError('group %s: of submissions at the same time exactly one is accepted' % name)
        end = instant(self.src['ends_at'])
        if end < self.now:
            raise DataError('the week ends before its last action')
        self.now = end
        self.expire()
        self.invariants('the end of the week')
        self.coverage()

    def invariants(self, where):
        held = [b for b in self.bookings.values() if b['state'] in HOLDING]
        for i, x in enumerate(held):
            for y in held[i + 1:]:
                if x['room'] == y['room'] and x['start'] < y['end'] and y['start'] < x['end']:
                    raise DataError('after %s: %s and %s overlap' % (where, x['label'], y['label']))
        for b in self.bookings.values():
            # FR-ROOMS-033: pending means exactly one open decision assigned to a person,
            # who is never the requester; nothing is pending at or after the start of its slot
            if (b['state'] == 'pending') != bool(b['decider']):
                raise DataError('after %s: %s is %s with the decider "%s"' % (where, b['label'], b['state'], b['decider']))
            if b['state'] == 'pending' and (b['decider'] == b['requester'] or b['start'] <= self.now):
                raise DataError('after %s: %s is pending and cannot be decided' % (where, b['label']))

    def coverage(self):
        """The sample exercises every state, every reason and every scenario it claims."""
        states = {b['state'] for b in self.bookings.values()}
        if states != set(HOLDING + FINAL) - {'pending'}:
            raise DataError('at the end of the week the bookings are in the states %s' % sorted(states))
        want = {'manager_required', 'manager_is_administrator', 'room_retired', 'invalid_slot',
                'slot_in_past', 'room_occupied', 'not_allowed', 'not_cancellable', 'not_approver'}
        got = {e.reason for _, e in self.refusals}
        if got != want:
            raise DataError('refusal reasons not exercised or unknown: %s' % sorted(got ^ want))
        rules = {e.rule for _, e in self.refusals if e.rule}
        if rules != {'start_before_end', 'same_day', 'quarter_hours'}:
            raise DataError('rules of a valid slot exercised: %s' % sorted(rules))
        if {a['scenario'] for a in self.src['actions']} != set(SCENARIOS):
            raise DataError('a scenario SCN-701 ... SCN-706 has no action')
        # SCN-706, precondition 1
        monday = [b for b in self.bookings.values() if text(b['start'])[:10] == self.src['week']['from']]
        held = [b for b in monday if b['state'] in HOLDING]
        if (len(held), len({b['room'] for b in held}), sorted(b['state'] for b in monday if b['state'] in FINAL)) \
                != (5, 3, ['cancelled', 'rejected']):
            raise DataError('the sample day holds five bookings in three rooms, one cancelled and one rejected (SCN-706)')
        # SCN-706 A2: one booking with the five steps
        if not any([h[2] for h in b['history']] == ['submitted', 'approved', 'moved', 'approved', 'cancelled']
                   for b in self.bookings.values()):
            raise DataError('no booking was submitted, approved, moved, approved again and cancelled (SCN-706 A2)')
        for b in self.bookings.values():
            if not self.src['week']['from'] <= text(b['start'])[:10] <= self.src['week']['to']:
                raise DataError('%s is outside the sample week' % b['label'])

    # ---- outputs -----------------------------------------------------------------------
    def tables(self):
        bookings = [['booking', 'action', 'room', 'requester', 'title', 'start', 'end', 'submitted_at', 'first_state',
                     'state', 'decided_by', 'decided_at', 'reason', 'cancelled_by', 'closed_at', 'moves', 'history']]
        for b in self.bookings.values():
            history = ' | '.join(' '.join(filter(None, [text(at), by or '-', what, state,
                                                        '%s/%s' % (text(slot[0]), text(slot[1])) if slot else '']))
                                 for at, by, what, state, slot in b['history'])
            bookings.append([b['label'], b['action'], b['room'], b['requester'], b['title'], text(b['start']),
                             text(b['end']), text(b['submitted_at']), b['first_state'], b['state'], b['decided_by'],
                             text(b['decided_at']), b['reason'], b['cancelled_by'], text(b['closed_at']),
                             str(b['moves']), history])
        refusals = [['action', 'at', 'by', 'kind', 'room', 'booking', 'start', 'end', 'reason', 'rule',
                     'slots_in_the_way', 'scenario']]
        for a, e in self.refusals:
            b = self.bookings.get(a.get('booking'))
            refusals.append([a['id'], a['at'], a['by'], a['action'], a.get('room') or (b['room'] if b else ''),
                             a.get('booking', ''), a.get('start', ''), a.get('end', ''), e.reason, e.rule,
                             ' '.join('%s/%s' % (text(s), text(t)) for s, t in e.slots), a['scenario']])
        calendar = [['listing', 'at', 'by', 'kind', 'scope', 'from_day', 'to_day', 'final_states', 'row', 'booking',
                     'room', 'start', 'end', 'title', 'requester', 'state']]
        for a, rows in self.listings:
            head = [a['id'], a['at'], a['by'], a['action'], a.get('room', 'all') if a['action'] == 'calendar' else 'own',
                    a.get('from_day', ''), a.get('to_day', ''),
                    'yes' if a.get('include_final') or a['action'] == 'my_bookings' else 'no']
            if not rows:
                # an empty listing keeps one line, with the row number 0
                calendar.append(head + ['0'] + [''] * 7)
            for n, b in enumerate(rows, 1):
                calendar.append(head + [str(n), b['label'], b['room'], text(b['start']), text(b['end']), b['title'],
                                        b['requester'], b['state']])
        return [('expected-bookings.csv', bookings), ('expected-refusals.csv', refusals),
                ('expected-calendar.csv', calendar)]


def render(rows):
    buf = io.StringIO()
    csv.writer(buf, lineterminator='\n').writerows(rows)
    return buf.getvalue()


def main():
    check = '--check' in sys.argv
    try:
        sample = Sample(load('organisation.json'), load(ACTIONS))
        sample.run()
    except DataError as e:
        print('rooms sample: errors: 1\n  ' + str(e))
        return 1
    stale = []
    for name, rows in sample.tables():
        path, new = os.path.join(ROOT, name), render(rows)
        if check:
            old = open(path, encoding='utf-8', newline='').read() if os.path.exists(path) else None
            if old != new:
                stale.append(name)
        else:
            with open(path, 'w', encoding='utf-8', newline='') as fh:
                fh.write(new)
    st = [b['state'] for b in sample.bookings.values()]
    print('rooms sample: %d people, %d rooms, %d actions, %d bookings (%s), %d refusals, %d listings'
          % (len(sample.people), len(sample.rooms), len(sample.src['actions']), len(st),
             ', '.join('%d %s' % (st.count(k), k) for k in HOLDING[1:] + FINAL), len(sample.refusals), len(sample.listings)))
    if stale:
        print('rooms sample: errors: %d\n  stale (run tools/expected.py): %s' % (len(stale), ', '.join(stale)))
        return 1
    print('rooms sample: errors: 0' + (' (outputs are current)' if check else ' (outputs written)'))
    return 0


if __name__ == '__main__':
    sys.exit(main())

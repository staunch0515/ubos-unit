"""Stateful adapter operations of BPA 1.0-rc9 for the ledger mechanisms (PH-2 step 4a,
DEC-101; findings L-1…L-12 and P-1…P-7): stored exchange rates and conversion (STD-KIND-029),
business calendars (STD-KIND-030), hierarchies of ledger keys, totals and roll-ups
(STD-KIND-031), idempotent ingestion (STD-KIND-032) and balance projections (STD-KIND-033).
Mixed into the reference store."""
import datetime

from . import BpaError
from .canon import canonical, content_id
from .values import (GRAMMARS, parse_decimal, fmt_decimal, round_decimal, MINOR_UNITS, ROUNDING, validate_value, parse_date,
                     parse_instant, local_to_instant, CONTENT_ID)
from .periods import derived_uuid, _add, _total

RATE_CLASS = 'FxRate'
CALENDAR_CLASS = 'BusinessCalendar'
NODE_CLASS = 'LedgerNode'
MAX_UNION_DEPTH = 8
BD_FUNCTIONS = ('is_business_day', 'add_business_days', 'next_business_day', 'previous_business_day', 'cutoff',
                'effective_date')
MODES = ('sync', 'async')


def _invalid(what):
    return BpaError('MODEL.INVALID_VALUE', what)


def _currency(code, what='a currency is an ISO 4217 code'):
    if code not in MINOR_UNITS:
        raise _invalid(what)
    return code


def _sum_value(acc):
    """The sums of one amount field: a decimal, or the money values per currency in currency
    order; an empty list when nothing was summed."""
    return _total(acc) if acc else []


class Calendar:
    """A resolved calendar: weekend days, holidays, cut-off and the versions it was read from."""

    def __init__(self, weekend, holidays, cutoff, versions):
        self.weekend, self.holidays, self.cutoff, self.versions = weekend, holidays, cutoff, versions

    def is_bd(self, d):
        return d.isoweekday() not in self.weekend and d.isoformat() not in self.holidays

    def step(self, d, direction):
        for _ in range(3660):
            d += datetime.timedelta(days=direction)
            if self.is_bd(d):
                return d
        raise _invalid('the calendar has no business day within ten years')

    def add(self, d, n):
        for _ in range(abs(n)):
            d = self.step(d, 1 if n > 0 else -1)
        return d

    def value(self):
        return {'weekend': sorted(self.weekend), 'holidays': sorted(self.holidays)}


class Ledger:

    # ---- idempotency of composite operations (STD-TXN-040, 1.0-rc9, finding R-5) ----

    def _composite(self, name, i, fn):
        """A composite operation given an idempotency key stores its own result under the key
        of its initiator; a repeated request returns it without effect."""
        import copy
        from .store import TENANT, PRINCIPAL
        proc = i.get('process') or {}
        key = proc.get('idempotency_key') if isinstance(proc, dict) else None
        if key is None:
            return fn(i)
        k = (TENANT, proc.get('initiator', PRINCIPAL), key)
        h = content_id('ubos.chunk.v1', {'operation': name, 'input': {a: v for a, v in i.items() if a != 'process'}})
        known = self.idempotency.get(k)
        if known is not None:
            if known['hash'] != h:
                raise BpaError('TXN.IDEMPOTENCY_MISMATCH')
            return copy.deepcopy(known['result'])
        r = fn(dict(i, process={a: v for a, v in proc.items() if a != 'idempotency_key'}))
        self.idempotency[k] = {'hash': h, 'result': copy.deepcopy(r), 'at': self.now}
        return r

    # ---- reference data at coordinates (STD-EXPR-005, STD-KIND-029, -030) ----

    def _is_a(self, cls, base):
        return base in self._cls(cls)['linearization']

    def _valid_date(self, i):
        d = i.get('asof') or self._today()
        if not isinstance(d, str):
            raise _invalid('asof is a date')
        parse_date(d[:10])
        return d

    def _held(self, st, base, asof):
        """(object id, object, segment) of the live objects of a class valid at `asof`."""
        from .store import tl_at
        out = []
        for oid in sorted(st['objects']):
            o = st['objects'][oid]
            if not self._is_a(o['class'], base):
                continue
            seg = tl_at(o['timeline'], asof)
            if seg is None or self.versions[seg[2]]['tombstone']:
                continue
            out.append((oid, o, seg))
        return out

    def _knows(self, st, uri, base):
        oid = self._resolve(st, uri) if isinstance(uri, str) else None
        return oid is not None and self._is_a(st['objects'][oid]['class'], base)

    def _quote(self, oid, uri, vh, body, valid=None):
        q = {'rate': body['rate'], 'from': body['from'], 'to': body['to'], 'source': body['source'],
             'rate_type': body['rate_type'], 'object_id': oid, 'uri': uri, 'version': vh}
        if body.get('fixing_time') is not None:
            q['fixing_time'] = body['fixing_time']
        if valid is not None:
            q['valid'] = valid
        return q

    def _quotes(self, st, asof):
        return [self._quote(oid, self._uri(o), seg[2], self.versions[seg[2]]['body'], {'from': seg[0], 'to': seg[1]})
                for oid, o, seg in self._held(st, RATE_CLASS, asof)]

    def _select_rate(self, st, asof, frm, to, source=None, rate_type=None):
        """STD-KIND-029: the rate of a pair at the coordinates; several series need the source
        and the rate type."""
        found = None
        for q in self._quotes(st, asof):
            if q['from'] != frm or q['to'] != to or (source is not None and q['source'] != source) or \
                    (rate_type is not None and q['rate_type'] != rate_type):
                continue
            if found is not None and (found['source'], found['rate_type']) != (q['source'], q['rate_type']):
                raise _invalid('several rates convert %s to %s: name the source and the rate type' % (frm, to))
            if found is None or found['version'] < q['version']:
                found = q
        if found is None:
            raise BpaError('MODEL.CURRENCY_MISMATCH', {'from': frm, 'to': to, 'date': asof, 'message': 'no rate'})
        return found

    def _stored_calendar(self, st, uri, asof, depth=0, seen=()):
        """STD-KIND-030: the calendar of a URI at the coordinates with the calendars it is the
        union of, or None."""
        from .store import tl_at
        oid = self._resolve(st, uri) if isinstance(uri, str) else None
        if oid is None or not self._is_a(st['objects'][oid]['class'], CALENDAR_CLASS):
            return None
        seg = tl_at(st['objects'][oid]['timeline'], asof)
        if seg is None or self.versions[seg[2]]['tombstone']:
            return None
        if uri in seen or depth > MAX_UNION_DEPTH:
            raise BpaError('MODEL.CONSTRAINT_VIOLATED', 'a calendar is not the union of itself')
        b = self.versions[seg[2]]['body']
        union = b.get('union') or []
        weekend = set(b['weekend']) if b.get('weekend') is not None else (set() if union else {6, 7})
        holidays = set(b.get('holidays') or [])
        versions = [{'object_id': oid, 'version': seg[2]}]
        for u in union:
            c = self._stored_calendar(st, u, asof, depth + 1, seen + (uri,))
            if c is None:
                raise BpaError('MODEL.REFERENCE_INVALID', 'calendar %s is not valid at the coordinates' % u)
            weekend |= c.weekend
            holidays |= c.holidays
            versions += c.versions
        cutoff = {'time': b['cutoff_time'], 'tz': b['cutoff_tz']} if b.get('cutoff_time') is not None else None
        uniq = sorted({(v['object_id'], v['version']) for v in versions})
        return Calendar(weekend, holidays, cutoff, [{'object_id': o, 'version': v} for o, v in uniq])

    def reference_data(self, st, asof):
        """The resolver of calendar and rate names inside L1 (STD-EXPR-005, finding L-1): a
        name that is the canonical URI of a stored calendar or rate object is read at the
        coordinates of the evaluation."""
        asof = asof or self._today()

        def calendar(uri):
            c = self._stored_calendar(st, uri, asof)
            return None if c is None else c.value()

        def rate(uri):
            oid = self._resolve(st, uri) if isinstance(uri, str) else None
            if oid is None or not self._is_a(st['objects'][oid]['class'], RATE_CLASS):
                return None
            for o, _, seg in self._held(st, RATE_CLASS, asof):
                if o == oid:
                    b = self.versions[seg[2]]['body']
                    return {'from': b['from'], 'to': b['to'], 'rate': b['rate']}
            return None
        return {'calendar': calendar, 'rate': rate}

    def _check_reference_data(self, st):
        """Checks of rate, calendar and node objects at commit (STD-KIND-029, -030, -031)."""
        from .store import tl_at
        for oid, vh in self._written:
            v = self.versions[vh]
            if v['tombstone']:
                continue
            b = v['body']
            if self._is_a(v['class'], RATE_CLASS):
                _currency(b['from'], 'a rate converts between two currencies')
                _currency(b['to'], 'a rate converts between two currencies')
                if b['from'] == b['to']:
                    raise _invalid('a rate converts between two currencies')
                if parse_decimal(b['rate']) <= 0:
                    raise _invalid('a rate is greater than zero')
            elif self._is_a(v['class'], CALENDAR_CLASS):
                if (b.get('cutoff_time') is None) != (b.get('cutoff_tz') is None):
                    raise _invalid('a cut-off has a time and a time zone')
                if b.get('cutoff_tz') is not None:
                    local_to_instant('2026-01-01', b['cutoff_time'], b['cutoff_tz'])
            elif self._is_a(v['class'], NODE_CLASS):
                for c in b.get('currencies') or []:
                    _currency(c, 'currencies are ISO 4217 codes')
                at, seen, cur = v['valid']['from'], {oid}, b.get('parent')
                while cur is not None:
                    pid = self._resolve(st, cur)
                    if pid is None:
                        break
                    if pid in seen:
                        raise BpaError('MODEL.CONSTRAINT_VIOLATED', {'node': self._uri(st['objects'][oid]),
                                                                    'message': 'a node is not below itself'})
                    seen.add(pid)
                    seg = tl_at(st['objects'][pid]['timeline'], at)
                    cur = self.versions[seg[2]]['body'].get('parent') if seg else None

    # ---- rates and conversion (STD-KIND-029) ----

    def fx_rate(self, i):
        branch = i.get('branch', 'main')
        date = self._valid_date(i)
        frm, to = _currency(i.get('from'), 'from is a currency'), _currency(i.get('to'), 'to is a currency')
        st, _, ev, _ = self._state(branch, i)
        out = dict(self._select_rate(st, date, frm, to, i.get('source'), i.get('rate_type')))
        out['asof'], out['evaluated_at'] = date, ev
        return out

    def convert(self, i):
        branch = i.get('branch', 'main')
        m = i.get('amount')
        if not isinstance(m, dict) or m.get('currency') not in MINOR_UNITS:
            raise _invalid('amount is a money value')
        amount, frm = parse_decimal(m['amount']), m['currency']
        to = _currency(i.get('to'), 'to is a currency')
        mode = i.get('rounding', 'half_even')
        if mode not in ROUNDING:
            raise _invalid('unknown rounding mode')
        n = MINOR_UNITS[to]

        def money(d):
            return {'amount': fmt_decimal(round_decimal(d, n, mode), n), 'currency': to}
        if frm == to:
            return {'amount': money(amount), 'rate': None}
        vh = i.get('rate_version')
        if vh is not None:
            v = self.versions.get(vh) if isinstance(vh, str) and CONTENT_ID.match(vh) else None
            if v is None or v['tombstone'] or not self._is_a(v['class'], RATE_CLASS):
                raise BpaError('MODEL.REFERENCE_INVALID', 'rate_version is a version of a rate object')
            b = v['body']
            if b['from'] != frm or b['to'] != to:
                raise BpaError('MODEL.CURRENCY_MISMATCH', 'the rate converts %s to %s' % (b['from'], b['to']))
            q = self._quote(v['object_id'], None, vh, b)
            del q['uri']
            return {'amount': money(amount * parse_decimal(b['rate'])), 'rate': q}
        date = self._valid_date(i)
        st, _, ev, _ = self._state(branch, i)
        q = self._select_rate(st, date, frm, to, i.get('source'), i.get('rate_type'))
        return {'amount': money(amount * parse_decimal(q['rate'])), 'rate': q, 'asof': date, 'evaluated_at': ev}

    # ---- calendars (STD-KIND-030) ----

    def _calendar_at(self, i):
        uri = i.get('calendar')
        if not isinstance(uri, str):
            raise _invalid('calendar is the URI of a calendar')
        date = self._valid_date(i)
        st, _, ev, _ = self._state(i.get('branch', 'main'), i)
        c = self._stored_calendar(st, uri, date)
        if c is None:
            if self._knows(st, uri, CALENDAR_CLASS):
                raise BpaError('QRY.NOT_FOUND_AT_TIME', 'no calendar version at asof')
            raise BpaError('IAM.NOT_FOUND', 'unknown calendar')
        return c, date, ev

    def calendar(self, i):
        c, date, ev = self._calendar_at(i)
        return {'calendar': c.value(), 'cutoff': c.cutoff, 'versions': c.versions, 'asof': date, 'evaluated_at': ev}

    def business_day(self, i):
        c, asof, ev = self._calendar_at(i)

        def date():
            if not isinstance(i.get('date'), str):
                raise _invalid('date is a date')
            return parse_date(i['date'])

        def cutoff():
            t, z = i.get('cutoff_time'), i.get('cutoff_tz')
            if t is not None and z is not None:
                return t, z
            if t is None and z is None:
                if c.cutoff is None:
                    raise _invalid('the calendar declares no cut-off')
                return c.cutoff['time'], c.cutoff['tz']
            raise _invalid('a cut-off has a time and a time zone')

        def instant(d, t, z):
            if not c.is_bd(d):
                d = c.step(d, 1)
            return local_to_instant(d.isoformat(), validate_value('time', None, t), z, 'earlier')
        fn = i.get('fn')
        if fn == 'is_business_day':
            value = c.is_bd(date())
        elif fn == 'add_business_days':
            n = i.get('days')
            if not isinstance(n, int) or isinstance(n, bool):
                raise _invalid('days is an integer')
            value = c.add(date(), n).isoformat()
        elif fn == 'next_business_day':
            value = c.step(date(), 1).isoformat()
        elif fn == 'previous_business_day':
            value = c.step(date(), -1).isoformat()
        elif fn == 'cutoff':
            value = instant(date(), *cutoff())
        elif fn == 'effective_date':
            if not isinstance(i.get('at'), str):
                raise _invalid('at is an instant')
            at = parse_instant(validate_value('instant', None, i['at']))
            t, z = cutoff()
            from zoneinfo import ZoneInfo
            try:
                local = at.astimezone(ZoneInfo(z)).date()
            except Exception:
                raise _invalid('unknown time zone')
            if c.is_bd(local) and at <= parse_instant(instant(local, t, z)):
                value = local.isoformat()
            else:
                value = c.step(local, 1).isoformat()
        else:
            raise _invalid('unknown business-day function')
        return {'value': value, 'versions': c.versions, 'asof': asof, 'evaluated_at': ev}

    # ---- totals, hierarchies and roll-ups (STD-KIND-031) ----

    def _ledger_decl(self, cls):
        if not isinstance(cls, str) or self._cls(cls)['kind'] != 'ledger':
            raise _invalid('%s is not a ledger class' % cls)
        return self._decl(cls)['ledger']

    def _key_sums(self, st, cls, ledger_key, asof, amounts):
        """(entries, {field: sums}) of one ledger key over the entries valid up to `asof`."""
        sums = {a: {} for a in amounts}
        n = 0
        for e in st['ledger'].get((cls, canonical(ledger_key)), []):
            if asof is not None and e['valid_at'][:len(asof)] > asof:
                continue
            n += 1
            for a in amounts:
                if e['body'].get(a) is not None:
                    _add(sums[a], e['body'][a])
        return n, sums

    def ledger_totals(self, i):
        cls = i.get('class')
        spec = self._ledger_decl(cls)
        lk = i.get('ledger_key')
        if not isinstance(lk, dict) or sorted(lk) != sorted(spec['key']):
            raise _invalid('ledger key fields')
        st, _, ev, _ = self._state(i.get('branch', 'main'), i)
        n, sums = self._key_sums(st, cls, lk, i.get('asof'), spec.get('amounts', []))
        return {'totals': {a: _sum_value(s) for a, s in sums.items()}, 'entries': n, 'evaluated_at': ev}

    def _hierarchy(self, st, asof):
        """The nodes valid at `asof` in pre-order (children by URI): a list of
        {node, parent, depth, lo, hi, leaf, posting, currencies, object_id, version}."""
        decl = {}
        for oid, o, seg in self._held(st, NODE_CLASS, asof):
            b = self.versions[seg[2]]['body']
            decl[self._uri(o)] = {'parent': b.get('parent'), 'posting': b.get('posting'),
                                  'currencies': list(dict.fromkeys(b.get('currencies') or [])),
                                  'object_id': oid, 'version': seg[2]}
        children = {}
        for uri, d in decl.items():
            if d['parent'] is not None and d['parent'] not in decl:
                raise BpaError('MODEL.REFERENCE_INVALID', 'the node above %s is not valid at the coordinates' % uri)
            children.setdefault(d['parent'], []).append(uri)
        out = []

        def walk(uri, depth):
            d = decl[uri]
            row = {'node': uri, 'parent': d['parent'], 'depth': depth, 'lo': len(out)}
            out.append(row)
            kids = sorted(children.get(uri, []))
            for k in kids:
                walk(k, depth + 1)
            row.update(hi=len(out) - 1, leaf=not kids, posting=not kids and d['posting'] is not False,
                       currencies=d['currencies'], object_id=d['object_id'], version=d['version'])
        for root in sorted(children.get(None, [])):
            walk(root, 0)
        if len(out) != len(decl):
            raise BpaError('MODEL.CONSTRAINT_VIOLATED', 'a node is not below itself')
        return out

    @staticmethod
    def _subtree(nodes, uri):
        row = next((n for n in nodes if n['node'] == uri), None)
        if row is None:
            raise BpaError('MODEL.REFERENCE_INVALID', 'unknown node %s' % uri)
        return nodes[row['lo']:row['hi'] + 1]

    def ledger_hierarchy(self, i):
        asof = self._valid_date(i)
        st, _, ev, _ = self._state(i.get('branch', 'main'), i)
        nodes = self._hierarchy(st, asof)
        if i.get('node') is not None:
            nodes = self._subtree(nodes, i['node'])
        return {'nodes': nodes, 'asof': asof, 'evaluated_at': ev}

    def _node_fields(self, cls):
        """The key fields of a ledger class that reference hierarchy nodes."""
        eff = self._cls(cls)
        out = []
        for k in self._decl(cls)['ledger']['key']:
            f = eff['fields'][k]
            tc = (f.get('constraints') or {}).get('target_class')
            if f['type'] == 'reference' and tc and tc in self.classes and self._is_a(tc, NODE_CLASS):
                out.append(k)
        return out

    def ledger_rollup(self, i):
        cls = i.get('class')
        spec = self._ledger_decl(cls)
        amounts, key = spec.get('amounts', []), spec['key']
        cands = self._node_fields(cls)
        field = i.get('key_field')
        if field is not None:
            if field not in cands:
                raise _invalid('%s is no key field of nodes' % field)
        elif len(cands) == 1:
            field = cands[0]
        elif not cands:
            raise _invalid('no key field of %s references nodes' % cls)
        else:
            raise _invalid('key_field names the key field of the nodes')
        fixed = i.get('ledger_key') or {}
        if not isinstance(fixed, dict):
            raise _invalid('ledger_key gives the other key fields')
        fixed = {k: v for k, v in fixed.items() if k != field}
        if any(k != field and k not in fixed for k in key) or any(k not in key for k in fixed):
            raise _invalid('ledger_key gives the other key fields')
        node = i.get('node')
        if not isinstance(node, str):
            raise _invalid('node is the URI of a node')
        asof = self._valid_date(i)
        st, _, ev, _ = self._state(i.get('branch', 'main'), i)
        members = self._subtree(self._hierarchy(st, asof), node)
        own, counts = {}, {}
        for m in members:
            counts[m['node']], own[m['node']] = self._key_sums(st, cls, dict(fixed, **{field: m['node']}), asof, amounts)

        def rolled(m):
            acc = {a: {} for a in amounts}
            for x in members:
                if m['lo'] <= x['lo'] <= m['hi']:
                    for a in amounts:
                        for c, v in own[x['node']][a].items():
                            acc[a][c] = acc[a].get(c, 0) + v
            return {a: _sum_value(s) for a, s in acc.items()}
        out = {'node': node, 'key_field': field, 'totals': rolled(members[0]), 'entries': sum(counts.values()),
               'nodes': len(members), 'leaves': sum(1 for m in members if m['leaf']),
               'hierarchy': [{'node': m['node'], 'object_id': m['object_id'], 'version': m['version']}
                             for m in members],
               'asof': asof, 'evaluated_at': ev}
        if i.get('detail') is True:
            out['members'] = [{'node': m['node'], 'depth': m['depth'], 'leaf': m['leaf'], 'entries': counts[m['node']],
                               'own': {a: _sum_value(s) for a, s in own[m['node']].items()}, 'totals': rolled(m)}
                              for m in members]
        return out

    def _check_postings(self, st, appended):
        """STD-CLS-041 and STD-KIND-031 (1.0-rc9, findings L-9, D-2): a reference in a ledger
        key resolves at the entry's valid time; an entry posted to a hierarchy node goes to a
        leaf that takes entries and accepts its currencies."""
        from .store import tl_at
        for e in appended:
            eff = self._cls(e['class'])
            for k, uri in e['ledger_key'].items():
                f = eff['fields'][k]
                if f['type'] != 'reference' or uri is None:
                    continue
                oid = self._target_ok(st, uri, k, eff, instant=e['valid_at'])
                o = st['objects'][oid]
                if not self._is_a(o['class'], NODE_CLASS):
                    continue
                at = e['valid_at'][:10]
                b = self.versions[tl_at(o['timeline'], at)[2]]['body']
                if any(self.versions[s[2]]['body'].get('parent') == uri for _, _, s in self._held(st, NODE_CLASS, at)):
                    raise BpaError('MODEL.CONSTRAINT_VIOLATED',
                                   {'node': uri, 'message': 'entries are posted to the leaves of a hierarchy'})
                if b.get('posting') is False:
                    raise BpaError('MODEL.CONSTRAINT_VIOLATED', {'node': uri, 'message': 'the node takes no entries'})
                allowed = b.get('currencies') or []
                for a in self._amounts(e['class']):
                    v = e['body'].get(a)
                    if allowed and isinstance(v, dict) and v['currency'] not in allowed:
                        raise BpaError('MODEL.CONSTRAINT_VIOLATED',
                                       {'node': uri, 'currency': v['currency'], 'allowed': allowed,
                                        'message': 'the node does not accept the currency'})

    # ---- idempotent ingestion (STD-KIND-032) ----

    def ingest(self, i):
        branch = i.get('branch', 'main')
        for k in ('class', 'source', 'statement'):
            if not isinstance(i.get(k), str) or not i[k]:
                raise BpaError('MODEL.DECLARATION_INCOMPLETE', k)
        if not isinstance(i.get('ledger_key'), dict):
            raise BpaError('MODEL.DECLARATION_INCOMPLETE', 'ledger_key')
        if not isinstance(i.get('lines'), list):
            raise BpaError('MODEL.DECLARATION_INCOMPLETE', 'lines')
        process = i.get('process') or {}
        if not isinstance(process, dict):
            raise _invalid('process is an object')
        self._branch(branch)
        out, ingested, duplicates = [], 0, 0
        for l in i['lines']:
            n = l.get('line') if isinstance(l, dict) else None
            if not isinstance(n, int) or isinstance(n, bool) or n < 0:
                raise BpaError('MODEL.DECLARATION_INCOMPLETE', 'a line has its number')
            if not isinstance(l.get('body'), dict):
                raise BpaError('MODEL.DECLARATION_INCOMPLETE', 'a line has a body')
            content = {'class': i['class'], 'body': l['body'], 'valid_at': l.get('valid_at')}
            key = content_id('ubos.chunk.v1', ['ubos.ingest.v1', i['source'], i['ledger_key'], i['statement'], n,
                                               content_id('ubos.chunk.v1', content)])
            eid = derived_uuid('ubos.ingest.v1', key)
            change = {'op': 'append', 'class': i['class'], 'entry_id': eid, 'ledger_key': dict(i['ledger_key']),
                      'body': l['body']}
            if l.get('valid_at') is not None:
                change['valid_at'] = l['valid_at']
            head = self.commits[self._branch(branch)['head']]['cseq']
            row = {'line': n, 'entry_id': eid}
            try:
                r = self.commit(branch, [change], dict(process, idempotency_key=key))
                row['cseq'] = r.get('cseq')
                dup = r.get('cseq') is None or r['cseq'] <= head
            except BpaError as e:
                if e.code != 'TXN.ALREADY_EXISTS':
                    raise
                dup = True
            row['duplicate'] = dup
            duplicates += dup
            ingested += not dup
            out.append(row)
        return {'lines': out, 'ingested': ingested, 'duplicates': duplicates}

    # ---- balance projections (STD-KIND-033) ----

    def _ledger_init(self):
        self.watermarks = {}                   # (projection, branch) -> cseq an async projection reflects

    def _projection_decls(self, decls=None):
        """{name: declaration with its class} of the projections the ledger classes declare."""
        out = {}
        for n, d in (self.decls if decls is None else decls).items():
            for p in (d.get('projections') or []) if d.get('ledger') else []:
                out[p['name']] = {'name': p['name'], 'class': n,
                                  'group_by': list(p.get('group_by') or d['ledger']['key']),
                                  'amounts': list(p.get('amounts') or d['ledger'].get('amounts', [])),
                                  'mode': p.get('mode', 'sync')}
        return out

    def _check_projections(self, decls, eff):
        """STD-KIND-033: projection declarations are checked when their class is loaded."""
        seen = {}
        for n, d in decls.items():
            ps = d.get('projections')
            if ps is None:
                continue
            if not d.get('ledger'):
                raise _invalid('projections are declared by ledger classes')
            if not isinstance(ps, list):
                raise _invalid('projections is a list of declarations')
            for p in ps:
                if not isinstance(p, dict) or not isinstance(p.get('name'), str) or not p['name']:
                    raise BpaError('MODEL.DECLARATION_INCOMPLETE', 'a projection has a name')
                if not GRAMMARS['slug'].match(p['name']):       # 1.0-rc10 (finding E-7)
                    raise BpaError('MODEL.INVALID_NAME', 'a projection name is a slug')
                if p['name'] in seen:
                    raise _invalid('projection %s is declared twice' % p['name'])
                seen[p['name']] = n
                if p.get('mode', 'sync') not in MODES:
                    raise _invalid('mode is sync or async')
                fields = eff[n]['fields']
                for f in p.get('group_by') or []:
                    if f not in fields:
                        raise _invalid('%s has no field %s' % (n, f))
                for f in p.get('amounts') or []:
                    if f not in fields or fields[f]['type'] not in ('decimal', 'money'):
                        raise _invalid('%s is not a decimal or money field of %s' % (f, n))
        # an async projection reflects the heads at its declaration
        for name, p in self._projection_decls(decls).items():
            if p['mode'] == 'async' and name not in self._projection_decls():
                for b, br in self.branches.items():
                    self.watermarks[(name, b)] = self.commits[br['head']]['cseq']

    def _projection(self, name):
        p = self._projection_decls().get(name)
        if p is None:
            raise BpaError('IAM.NOT_FOUND', 'unknown projection')
        return p

    def _watermark(self, p, branch):
        head = self.commits[self._branch(branch)['head']]['cseq']
        if p['mode'] == 'sync':
            return head
        w = self.watermarks.get((p['name'], branch))
        if w is None:
            w = self.commits[self.branches[branch]['created_from']]['cseq']
        return min(w, head)

    def projections(self, i):
        only = i.get('name')
        if only is not None:
            self._projection(only)
        out = []
        for name, p in sorted(self._projection_decls().items()):
            if only is not None and name != only:
                continue
            rows = []
            for b in sorted(self.branches):
                head = self.commits[self.branches[b]['head']]['cseq']
                w = self._watermark(p, b)
                rows.append({'branch': b, 'state': 'current' if w == head else 'lagging', 'watermark': w,
                             'head': head})
            out.append(dict(p, branches=rows))
        return {'projections': out}

    def rebuild_projection(self, i):
        p = self._projection(i.get('name'))
        branches = [i['branch']] if i.get('branch') is not None else sorted(self.branches)
        out = {}
        for b in branches:
            head = self.commits[self._branch(b)['head']]['cseq']
            if p['mode'] == 'async':
                self.watermarks[(p['name'], b)] = head
            out[b] = {'watermark': head}
        return {'projection': p['name'], 'branches': out}

    def verify_projections(self, i):
        if i.get('name') is not None:
            self._projection(i['name'])
        if i.get('branch') is not None:
            self._branch(i['branch'])
        return {'findings': []}

    def _group(self, p, e):
        return [e['ledger_key'][f] if f in e['ledger_key'] else e['body'].get(f) for f in p['group_by']]

    def _projection_rows(self, p, st, upto, asof):
        rows = {}
        for (cls, _), q in st['ledger'].items():
            if cls != p['class']:
                continue
            for e in q:
                if e['cseq'] > upto or (asof is not None and e['valid_at'][:len(asof)] > asof):
                    continue
                g = self._group(p, e)
                r = rows.setdefault(canonical(g), {'key': dict(zip(p['group_by'], g)), 'entries': 0,
                                                   'sums': {a: {} for a in p['amounts']}})
                r['entries'] += 1
                for a in p['amounts']:
                    if e['body'].get(a) is not None:
                        _add(r['sums'][a], e['body'][a])
        return rows

    def balance(self, i):
        p = self._projection(i.get('projection'))
        branch = i.get('branch', 'main')
        asof = i.get('asof')
        key = i.get('key')
        if key is not None and (not isinstance(key, dict) or sorted(key) != sorted(p['group_by'])):
            raise _invalid('key gives the values of %s' % ', '.join(p['group_by']))
        st, _, ev, cid = self._state(branch, i)
        read = self.commits[cid]
        m = i.get('min_commit')
        if isinstance(m, str):
            m = self.commits[self._by_id(branch, m)]['cseq']
        elif m is not None and (not isinstance(m, int) or isinstance(m, bool)):
            raise _invalid('min_commit is a commit ordinal or identifier')
        scan = i.get('scan') is True
        at = read['cseq'] if scan else min(self._watermark(p, branch), read['cseq'])
        if m is not None and at < m:
            raise BpaError('ANL.PROJECTION_STALE', {'projection': p['name'], 'min_commit': m,
                                                   'watermark': {'branch': branch, 'cseq': at}})
        rows = self._projection_rows(p, st, at, asof)

        def row(r):
            return {'key': r['key'], 'entries': r['entries'], 'amounts': {a: _sum_value(s) for a, s in r['sums'].items()}}
        if key is not None:
            k = canonical([key[f] for f in p['group_by']])
            balances = [row(rows.get(k) or {'key': key, 'entries': 0, 'sums': {a: {} for a in p['amounts']}})]
        else:
            balances = [row(rows[k]) for k in sorted(rows)]
        wc = cid if at == read['cseq'] else self._commit_at(branch, at)
        return {'projection': p['name'], 'class': p['class'], 'group_by': p['group_by'], 'balances': balances,
                'asof': asof, 'evaluated_at': ev,
                'watermark': {'branch': branch, 'cseq': at, 'commit_id': self.commits[wc]['commit_id']},
                'fresh': at == read['cseq'], 'source': 'entries' if scan else 'projection'}

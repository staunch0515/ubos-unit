"""Vector cases of BPA 1.0-rc9 (PH-2 step 4a, DEC-101): the corrections of the findings
A-1…A-8 (approvals, `verify/models/reports/` §6.4), L-1…L-12 and R-1, R-4…R-6 (ledger
mechanisms, `verify/reports/ph2-3/` §3) and P-1…P-7 (projections, `verify/reports/ph2-3e/`
§4). The module is generated last, so the vectors of the earlier releases keep their
identifiers. Not required of the PH-0 prototype."""
from .common import uid, NOW
from .sheets import sheet, op
from .execution import asset, fn, SEED
from .rules import ACCT, CLASSES as RULE_CLASSES, BR, FB, SHEET
from .approvals import MAKER, CHECKER, CHECKER2, ACC, PC, T, commit, ex, approve, pending, read
from .common import create

LATER = '2026-03-17T10:00:00.000000Z'


def approvals(g):
    def S(clause, desc, steps, also=()):
        g.vector(clause, desc, setup=[{'op': 'set_now', 'input': {'now': NOW}},
                                      {'op': 'load_genesis', 'input': {'classes': RULE_CLASSES}}, FB],
                 steps=steps, prototype=False, also=also)

    deploy = [commit([ACCT, ACC])]

    def needs(src):
        return deploy + [commit([sheet(SHEET, 'd', src)])]

    def now(t):
        return op('set_now', None, None, now=t)

    def edit(label='r'):
        return [op('read', label, None, branch=BR, object_id=uid(1)),
                commit([{'op': 'update', 'object_id': uid(1), 'base': {'$ref': '%s/version_hash' % label},
                         'body': {'balance': '90'}}])]

    def delegation(delegator, delegate, **kw):
        return op('delegation', None, None, delegator=delegator, delegate=delegate, **kw)

    # ---- STD-TXN-060: expiry (A-4), re-run (A-1, A-2), commit-time checks (A-5) ----
    S('STD-TXN-060', 'a pending change without expires_in expires after the default of 30 days',
      needs('Account { approvals: 1; }') + [ex(), pending(), now('2026-04-14T09:59:59.000000Z'), pending(),
                                           now('2026-04-14T10:00:00.000000Z'), pending(), approve(), read()])
    S('STD-TXN-060', 'a re-run of the process of an invalidated pending change stores a new pending change '
                     'that needs new approvals', needs('Account { approvals: 2; }') + [
        ex(), approve()] + edit() + [pending(), ex(pid=2, rerun_of=PC), pending(uid(502)),
                                     approve(pc=uid(502)), approve(CHECKER2, pc=uid(502)), read(), pending()])
    S('STD-TXN-060', 'a re-run does not extend the expiry of the request it re-runs',
      needs('Account { approvals: {count: 1, expires_in: "P3D"}; }') + [
          ex()] + edit() + [pending(), now(LATER), ex(pid=2, rerun_of=PC),
                            now('2026-03-18T10:00:00.000000Z'), approve(pc=uid(502)), read()])
    S('STD-TXN-060', 'only an invalidated pending change is re-run', needs('Account { approvals: 1; }') + [
        ex(), ex(pid=2, rerun_of=PC, error='MODEL.CONSTRAINT_VIOLATED')])
    S('STD-TXN-060', 'an invalidated pending change is re-run once', needs('Account { approvals: 1; }') + [
        ex()] + edit() + [ex(pid=2, rerun_of=PC), ex(pid=3, rerun_of=PC, error='MODEL.CONSTRAINT_VIOLATED')])
    S('STD-TXN-060', 'a re-run of an unknown pending change is not found', needs('Account { approvals: 1; }') + [
        ex(pid=2, rerun_of=uid(999), error='IAM.NOT_FOUND')])
    S('STD-TXN-060', 'the final approval does not apply a change whose approver performed an incompatible duty '
                     'since deciding; the pending change is invalidated',
      needs('Account { approvals: {count: 2, incompatible: ["peek"]}; }') + [
          ex(), approve(), ex('peek', pid=2, defer=False, initiator=CHECKER), approve(CHECKER2), read()],
      also=('STD-LGS-042',))

    # ---- STD-LGS-041: delegation (A-6), several requirements (A-7) ----
    named = 'Account { approvals: {count: 1, principals: ["%s"]}; }' % CHECKER
    S('STD-LGS-041', 'a delegate approves for an eligible principal; the approval counts for the principal acted for',
      needs(named) + [delegation(CHECKER, CHECKER2), ex(), approve(CHECKER2, on_behalf_of=CHECKER), read()])
    S('STD-LGS-041', 'an approval on behalf of a principal without a delegation is denied',
      needs(named) + [ex(), approve(CHECKER2, on_behalf_of=CHECKER, error='IAM.DENIED', details=True)])
    S('STD-LGS-041', 'an eligible approver cannot act for a principal who is not eligible',
      needs(named) + [delegation(CHECKER2, CHECKER), ex(),
                      approve(CHECKER, on_behalf_of=CHECKER2, error='IAM.DENIED', details=True)])
    S('STD-LGS-041', 'an expired delegation is refused',
      needs(named) + [delegation(CHECKER, CHECKER2, until='2026-03-16T00:00:00.000000Z'), ex(), now(LATER),
                      approve(CHECKER2, on_behalf_of=CHECKER, error='IAM.DELEGATION_EXPIRED')])
    S('STD-LGS-041', 'the roles of the principal acted for decide the eligibility of a delegated approval',
      needs('Account { approvals: {count: 1, roles: ["controller"]}; }') + [
          op('principal', None, None, did=CHECKER, roles=['controller']), delegation(CHECKER, CHECKER2),
          ex(), approve(CHECKER2, on_behalf_of=CHECKER, roles=['clerk']), read()])
    S('STD-LGS-041', 'a principal acted for decides once: it cannot approve again itself',
      needs('Account { approvals: 2; }') + [
          delegation(CHECKER, CHECKER2), ex(), approve(CHECKER2, on_behalf_of=CHECKER),
          approve(CHECKER, error='IAM.DENIED', details=True)], also=('STD-LGS-042',))
    BETA = create(uid(2), 'Account', 'a-2', {'name': 'Beta', 'balance': '5', 'status': 'open'})
    both = asset(81, 'acme.pair', {'close_both': fn([
        {'do': 'run.port', 'args': {'target': '"ubos://acme/Account/a-1"', 'port': '"close"', 'params': {}}},
        {'do': 'run.port', 'args': {'target': '"ubos://acme/Account/a-2"', 'port': '"close"', 'params': {}}},
        {'return': '"closed"'}])})
    two = 'Account[this.name == "Acme"] { approvals: {count: 1, principals: ["%s"], incompatible: ["rename"]}; } ' \
          'Account[this.name == "Beta"] { approvals: {count: 1, principals: ["%s"]}; }' % (CHECKER, CHECKER2)

    def pair(pid=1, **kw):
        s = op('execute', None, kw.pop('error', None), branch=BR, asset='acme.pair', function='close_both', args=[],
               process={'process_id': uid(500 + pid), 'initiator': MAKER}, entropy_seed=SEED, defer=True)
        return s

    base2 = deploy + [commit([BETA, both]), commit([sheet(SHEET, 'd', two)])]
    S('STD-LGS-041', 'a pending change with two approval requirements is applied when each has its count; '
                     'an approval counts for the requirements its approver is eligible for',
      base2 + [pair(), approve(CHECKER), read(), read(uid(2)), approve(CHECKER2), read(), read(uid(2))])
    S('STD-LGS-041', 'an approver eligible for none of the requirements is denied',
      base2 + [pair(), approve(MAKER.replace('20', '2f'), error='IAM.DENIED', details=True)])
    S('STD-LGS-042', 'the incompatible duties of every requirement are checked, each on its object',
      deploy + [commit([BETA, both]),
                {'op': 'execute', 'input': {'branch': BR, 'target': 'ubos://acme/Account/a-1', 'port': 'rename',
                                            'params': {'name': 'Acme'}, 'entropy_seed': SEED,
                                            'process': {'process_id': uid(509), 'initiator': CHECKER2}}},
                commit([sheet(SHEET, 'd', two.replace(', principals: ["%s"]' % CHECKER, '').replace(
                    ', principals: ["%s"]' % CHECKER2, ''))]),
                pair(), approve(CHECKER2, error='IAM.DENIED', details=True), approve(CHECKER), read(uid(2))])

    # ---- STD-LGS-043: the preview a decision names (A-3) ----
    S('STD-LGS-043', 'an approval that names the current preview is recorded with it',
      needs('Account { approvals: 1; }') + [
          ex(label='e'), approve(preview={'$ref': 'e/pending/preview'}), read()])
    S('STD-LGS-043', 'an approval that names another preview than the current one is denied',
      needs('Account { approvals: 1; }') + [
          ex(), approve(preview='sha256:' + '00' * 32, error='IAM.DENIED', details=True), pending()])
    S('STD-LGS-043', 'an approval on behalf of a principal records the delegator, comment and authentication',
      needs('Account { approvals: 2; }') + [
          delegation(CHECKER2, CHECKER), ex(),
          approve(comment='checked', auth_level='strong', on_behalf_of=CHECKER2)])
    S('STD-LGS-043', 'the approvals of an invalidated pending change stay visible as voided and do not count '
                     'for its re-run', needs('Account { approvals: 2; }') + [
        ex(), approve()] + edit() + [ex(pid=2, rerun_of=PC), pending(),
                                     approve(pc=uid(502)), pending(uid(502))])


# ---------------------------------------------------------------------------------------------
# Ledger mechanisms (findings L-1…L-12, P-1…P-7, R-1, R-4…R-6)
# ---------------------------------------------------------------------------------------------
from .common import CLASSES, cls, field, usd, gl, setup, base            # noqa: E402
from .common import commit as commit0                                    # noqa: E402
from . import periods as per                                             # noqa: E402
from . import ubtp as up                                                 # noqa: E402

RATE_URI = 'ubos://acme/FxRate/eur-usd'
CAL_US = 'ubos://acme/BusinessCalendar/us'
CAL_UK = 'ubos://acme/BusinessCalendar/uk'
CAL_BOTH = 'ubos://acme/BusinessCalendar/us-uk'
N = lambda slug: 'ubos://acme/Account/%s' % slug  # noqa: E731


def money(a, c):
    return {'amount': a, 'currency': c}


def rate(n, slug, frm, to, value, source='ECB', rate_type='spot', valid='2026-03-01', klass='FxRate', **extra):
    body = {'source': source, 'from': frm, 'to': to, 'rate_type': rate_type, 'rate': value}
    body.update(extra)
    return create(uid(n), klass, slug, body, valid={'from': valid})


def later(oid, label, body, frm):
    return {'op': 'update', 'object_id': oid, 'base': base(label, oid), 'body': body,
            'valid': {'kind': 'supersede_from', 'from': frm}}


def cal(n, slug, valid='2026-01-01', **body):
    body.setdefault('name', slug)
    return create(uid(n), 'BusinessCalendar', slug, body, valid={'from': valid})


RATES = [rate(60, 'eur-usd', 'EUR', 'USD', '1.10'), rate(61, 'usd-jpy', 'USD', 'JPY', '150.255')]
CALS = [cal(70, 'us', holidays=['2026-03-17'], cutoff_time='17:00:00', cutoff_tz='America/New_York'),
        cal(71, 'uk', weekend=[5, 6], holidays=['2026-03-18']),
        cal(72, 'us-uk', union=[CAL_US, CAL_UK])]

# a hierarchy of ledger keys: the class below LedgerNode is declared by the Buk
NODE = cls('Account', [field('type', 'text')], parent='LedgerNode')
POST = cls('Posting', [field('account', 'reference', True, constraints={'target_class': 'Account'}),
                       field('book', 'text', True), field('amount', 'money', True), field('qty', 'decimal')],
           kind='ledger', ledger={'key': ['account', 'book'], 'amounts': ['amount', 'qty'], 'double_entry': False},
           projections=[{'name': 'by-account', 'mode': 'sync'},
                        {'name': 'by-book', 'group_by': ['book'], 'amounts': ['amount'], 'mode': 'async'}])
LEDGER_CLASSES = CLASSES + [NODE, POST]


def node(n, slug, parent=None, valid='2026-01-01', **body):
    if parent:
        body['parent'] = N(parent)
    return create(uid(n), 'Account', slug, body, valid={'from': valid})


TREE = [node(10, 'assets'), node(11, 'cash', 'assets'), node(12, 'bank', 'cash', currencies=['USD', 'EUR']),
        node(13, 'till', 'cash'), node(14, 'suspense', 'assets', posting=False), node(15, 'equity')]


def post(n, account, amount, cur='USD', book='gl', valid_at='2026-03-10', qty=None):
    body = {'account': N(account), 'book': book, 'amount': money(amount, cur)}
    if qty is not None:
        body['qty'] = qty
    return {'op': 'append', 'class': 'Posting', 'entry_id': uid(n), 'ledger_key': {'account': N(account), 'book': book},
            'valid_at': valid_at, 'body': body}


POSTS = [post(100, 'bank', '100.00'), post(101, 'bank', '50.00', 'EUR'), post(102, 'till', '7.50', qty='3'),
         post(103, 'bank', '20.00', valid_at='2026-03-20'), post(104, 'equity', '-157.50'),
         post(105, 'bank', '5.00', book='tax')]


def ledger(g):
    def V(clause, desc, steps, classes=None, now_=NOW, also=()):
        g.vector(clause, desc, setup=setup(now_, classes or LEDGER_CLASSES), steps=steps, prototype=False, also=also)

    def now(t):
        return op('set_now', None, None, now=t)

    commit = commit0

    # ---- STD-KIND-029: exchange rates and conversion (L-2, L-5) ----
    rates = [commit(RATES, label='d')]
    newer = commit([later(uid(60), 'd', {'rate': '1.12'}, '2026-03-10')], label='n')
    fx = lambda label=None, error=None, **kw: op('fx_rate', label, error, **dict({'from': 'EUR', 'to': 'USD'}, **kw))  # noqa: E731
    conv = lambda amount, to, label=None, error=None, **kw: op('convert', label, error, amount=amount, to=to, **kw)  # noqa: E731
    V('STD-KIND-029', 'the rate of a pair is the version valid on the date', rates + [
        newer, fx(asof='2026-03-05'), fx(asof='2026-03-12'), fx()])
    V('STD-KIND-029', 'a rate is read as known at the commit of the read', rates + [
        newer, fx(asof='2026-03-12', time={'$ref': 'd/cseq'}), fx(asof='2026-03-12')])
    V('STD-KIND-029', 'no rate on the date is a currency mismatch with the pair and the date', rates + [
        fx(asof='2026-02-27', error='MODEL.CURRENCY_MISMATCH', details=True)])
    V('STD-KIND-029', 'an inverse rate is never derived', rates + [
        op('fx_rate', None, 'MODEL.CURRENCY_MISMATCH', **{'from': 'USD', 'to': 'EUR'})])
    V('STD-KIND-029', 'several series of a pair need the source and the rate type', rates + [
        commit([rate(62, 'eur-usd-fed', 'EUR', 'USD', '1.11', source='FED'),
                rate(63, 'eur-usd-close', 'EUR', 'USD', '1.09', rate_type='month_end')]),
        fx(error='MODEL.INVALID_VALUE'), fx(source='FED'), fx(source='ECB', error='MODEL.INVALID_VALUE'),
        fx(source='ECB', rate_type='month_end')])
    V('STD-KIND-029', 'a rate converts between two different listed currencies and is greater than zero', [
        commit([rate(60, 'eur-eur', 'EUR', 'EUR', '1')], error='MODEL.INVALID_VALUE'),
        commit([rate(60, 'eur-xxx', 'EUR', 'XXX', '1')], error='MODEL.INVALID_VALUE'),
        commit([rate(60, 'eur-usd', 'EUR', 'USD', '0')], error='MODEL.INVALID_VALUE'),
        commit([rate(60, 'eur-usd', 'EUR', 'USD', '-1.1')], error='MODEL.INVALID_VALUE')])
    V('STD-KIND-029', 'a conversion rounds half-even to the minor unit of the target and carries the rate reference',
      rates + [conv(money('10.01', 'USD'), 'JPY'), conv(money('0.005', 'EUR'), 'USD'),
               conv(money('0.015', 'EUR'), 'USD')])
    V('STD-KIND-029', 'a conversion takes another rounding mode', rates + [
        conv(money('10.01', 'USD'), 'JPY', rounding='up'), conv(money('10.01', 'USD'), 'JPY', rounding='down'),
        conv(money('10.01', 'USD'), 'JPY', rounding='nearest', error='MODEL.INVALID_VALUE')])
    V('STD-KIND-029', 'a conversion given a rate version repeats with that version whatever was recorded since',
      rates + [conv(money('100.00', 'EUR'), 'USD', label='c'),
               commit([later(uid(60), 'd', {'rate': '1.20'}, '2026-03-01')]),
               conv(money('100.00', 'EUR'), 'USD'),
               conv(money('100.00', 'EUR'), 'USD', rate_version={'$ref': 'c/rate/version'})])
    V('STD-KIND-029', 'a conversion to the currency of the amount needs no rate', [
        conv(money('12.345', 'USD'), 'USD')])
    V('STD-KIND-029', 'a rate version of another pair or of no rate object is refused', rates + [
        conv(money('1.00', 'EUR'), 'USD', label='c'),
        conv(money('1.00', 'USD'), 'JPY', rate_version={'$ref': 'c/rate/version'}, error='MODEL.CURRENCY_MISMATCH'),
        commit([create(uid(1))], label='o'),
        conv(money('1.00', 'EUR'), 'USD', rate_version={'$ref': 'o/versions/%s' % uid(1)},
             error='MODEL.REFERENCE_INVALID'),
        conv(money('1.00', 'EUR'), 'USD', rate_version='latest', error='MODEL.REFERENCE_INVALID')])
    V('STD-KIND-029', 'a conversion without a rate at the coordinates fails', rates + [
        conv(money('1.00', 'EUR'), 'JPY', error='MODEL.CURRENCY_MISMATCH'),
        conv(money('1.00', 'EUR'), 'USD', asof='2026-02-01', error='MODEL.CURRENCY_MISMATCH'),
        conv(money('1.00', 'EUR'), 'XXX', error='MODEL.INVALID_VALUE')])
    V('STD-KIND-029', 'the rates of a class below FxRate are rates', [
        commit([rate(64, 'eur-usd-desk', 'EUR', 'USD', '1.105', klass='DeskRate', desk='ldn')]), fx(),
        conv(money('200.00', 'EUR'), 'USD')],
      classes=LEDGER_CLASSES + [cls('DeskRate', [field('desk', 'text')], parent='FxRate')])

    # ---- STD-KIND-030: business calendars (L-2, L-5) ----
    cals = [commit(CALS, label='d')]
    calendar = lambda uri=CAL_US, label=None, error=None, **kw: op('calendar', label, error, calendar=uri, **kw)  # noqa: E731
    bd = lambda fn_, uri=CAL_US, error=None, **kw: op('business_day', None, error, calendar=uri, fn=fn_, **kw)  # noqa: E731
    V('STD-KIND-030', 'a calendar without weekend days has Saturday and Sunday; the read names its versions',
      cals + [calendar(), calendar(CAL_UK)])
    V('STD-KIND-030', 'a union has the weekend days and holidays of its members', cals + [calendar(CAL_BOTH)])
    V('STD-KIND-030', 'a calendar is resolved from the versions valid on the date', cals + [
        commit([later(uid(70), 'd', {'holidays': ['2026-03-17', '2026-07-03']}, '2026-06-01')]),
        calendar(asof='2026-05-31'), calendar(asof='2026-06-01'), calendar(CAL_BOTH, asof='2026-06-01')])
    V('STD-KIND-030', 'an unknown calendar and a calendar not valid on the date', cals + [
        calendar('ubos://acme/BusinessCalendar/jp', error='IAM.NOT_FOUND'),
        calendar(asof='2025-12-31', error='QRY.NOT_FOUND_AT_TIME'),
        commit([create(uid(1))]), calendar('ubos://acme/Customer/c-1', error='IAM.NOT_FOUND')])
    V('STD-KIND-030', 'business-day arithmetic on a stored calendar', cals + [
        bd('is_business_day', date='2026-03-17'), bd('is_business_day', date='2026-03-18'),
        bd('add_business_days', date='2026-03-13', days=2), bd('add_business_days', date='2026-03-19', days=-2),
        bd('next_business_day', date='2026-03-13'), bd('previous_business_day', date='2026-03-16'),
        bd('add_business_days', CAL_BOTH, date='2026-03-12', days=2)])
    V('STD-KIND-030', 'the cut-off instant of a date and the effective date of an instant', cals + [
        bd('cutoff', date='2026-03-16'), bd('cutoff', date='2026-03-17'),
        bd('effective_date', at='2026-03-16T20:59:59.000000Z'), bd('effective_date', at='2026-03-16T21:00:00.000000Z'),
        bd('effective_date', at='2026-03-16T21:00:00.000001Z'), bd('effective_date', at='2026-03-14T12:00:00.000000Z')])
    V('STD-KIND-030', 'a cut-off given with the request replaces the declared one; without one the functions fail',
      cals + [bd('cutoff', date='2026-03-16', cutoff_time='12:00:00', cutoff_tz='Europe/London'),
              bd('cutoff', CAL_UK, date='2026-03-16', error='MODEL.INVALID_VALUE'),
              bd('cutoff', date='2026-03-16', cutoff_time='12:00:00', error='MODEL.INVALID_VALUE'),
              bd('effective_date', CAL_UK, at='2026-03-16T12:00:00.000000Z', cutoff_time='16:30:00',
                 cutoff_tz='Europe/London'),
              bd('settle', date='2026-03-16', error='MODEL.INVALID_VALUE')])
    V('STD-KIND-030', 'a cut-off declares its time and its zone together', [
        commit([cal(70, 'us', cutoff_time='17:00:00')], error='MODEL.INVALID_VALUE'),
        commit([cal(70, 'us', cutoff_tz='America/New_York')], error='MODEL.INVALID_VALUE'),
        commit([cal(70, 'us', cutoff_time='17:00:00', cutoff_tz='Mars/Olympus')], error='MODEL.INVALID_VALUE'),
        commit([cal(70, 'us', weekend=[0])], error='MODEL.CONSTRAINT_VIOLATED')])

    # ---- STD-EXPR-005: calendar and rate names are canonical URIs of stored objects (L-1) ----
    INV = cls('Bill', [field('due', 'date', True), field('amount', 'money', True)])
    bills = [commit(CALS + RATES + [create(uid(20 + k), 'Bill', 'b-%d' % k, {'due': d, 'amount': money(a, 'EUR')})
                                    for k, (d, a) in enumerate((('2026-03-16', '10.00'), ('2026-03-17', '20.00'),
                                                                ('2026-03-21', '30.00'), ('2026-07-03', '40.00')))],
                    label='d')]
    q = lambda where, **kw: op('query', None, kw.pop('error', None), branch='main', **{'from': 'Bill', 'where': where}, **kw)  # noqa: E731
    X = lambda desc, steps: V('STD-EXPR-005', desc, steps, classes=LEDGER_CLASSES + [INV])  # noqa: E731
    X('a calendar name in a query is the URI of a stored calendar read at the coordinates of the query', bills + [
        q('is_business_day(this.due, "%s")' % CAL_US), q('not is_business_day(this.due, "%s")' % CAL_BOTH),
        q('add_business_days(this.due, 1, "%s") == date(2026, 3, 18)' % CAL_US)])
    X('a calendar is read at the valid time of the query', bills + [
        commit([later(uid(70), 'd', {'holidays': ['2026-03-17', '2026-07-03']}, '2026-06-01')]),
        q('is_business_day(this.due, "%s")' % CAL_US), q('is_business_day(this.due, "%s")' % CAL_US, asof='2026-06-15')])
    X('a rate name in a query is the URI of a stored rate object', bills + [
        q('convert(this.amount, "USD", "%s") > money(30, "USD")' % RATE_URI),
        q('convert(this.amount, "JPY", "%s") > money(30, "JPY")' % RATE_URI, error='MODEL.CURRENCY_MISMATCH')])
    X('a name that is no calendar or rate at the coordinates fails', bills + [
        q('is_business_day(this.due, "ubos://acme/BusinessCalendar/jp")', error='MODEL.REFERENCE_INVALID'),
        q('is_business_day(this.due, "%s")' % RATE_URI, error='MODEL.REFERENCE_INVALID'),
        q('convert(this.amount, "USD", "%s") > money(1, "USD")' % CAL_US, error='MODEL.REFERENCE_INVALID')])
    DAYS = asset(80, 'acme.days', {
        'settle': fn([{'return': 'add_business_days(date(2026, 3, 13), params.n, "%s")' % CAL_BOTH}], ['n']),
        'usd': fn([{'return': 'amount(convert(money(params.a, "EUR"), "USD", "%s"))' % RATE_URI}], ['a'])},
        caps=('read',))
    run = lambda f, args, **kw: op('execute', None, kw.pop('error', None), branch='main', asset='acme.days', function=f,  # noqa: E731
                                   args=args, entropy_seed=SEED, **kw)
    X('a program reads stored calendars and rates at the coordinates of its process', bills + [
        commit([DAYS]), op('verify_asset', None, None, branch='main', object_id=uid(80)), run('settle', [2]), run('usd', ['100']),
        commit([later(uid(60), 'd', {'rate': '1.20'}, '2026-03-10')]), run('usd', ['100']),
        run('usd', ['100'], ctx={'asof': '2026-03-05'})])

    # ---- STD-FND-023: the currency list (L-3) ----
    V('STD-FND-023', 'money of the listed currencies is scaled to the ISO 4217 minor unit', [
        conv(money('1.5', 'JPY'), 'JPY'), conv(money('1.0005', 'BHD'), 'BHD'), conv(money('2.345', 'CHF'), 'CHF'),
        conv(money('1.00', 'ZZZ'), 'USD', error='MODEL.INVALID_VALUE')])

    # ---- STD-KIND-031: totals, hierarchies and roll-ups (L-2, L-5, D-2) ----
    tree = [commit(TREE, label='t'), commit(POSTS, label='p')]
    totals = lambda account, book='gl', error=None, **kw: op('ledger_totals', None, error, **dict(  # noqa: E731
        {'class': 'Posting', 'ledger_key': {'account': N(account), 'book': book}}, **kw))
    hier = lambda error=None, **kw: op('ledger_hierarchy', None, error, **kw)  # noqa: E731
    roll = lambda n, error=None, **kw: op('ledger_rollup', None, error, **dict(  # noqa: E731
        {'class': 'Posting', 'node': N(n), 'ledger_key': {'book': 'gl'}}, **kw))
    T = lambda desc, steps, classes=None: V('STD-KIND-031', desc, steps, classes=classes)  # noqa: E731
    T('money is totalled per currency, a decimal has one total, a field without values an empty list', tree + [
        totals('bank'), totals('till'), totals('equity')])
    T('totals take the entries valid up to the valid time, as known at the commit', tree + [
        totals('bank', asof='2026-03-15'), totals('bank', time={'$ref': 't/cseq'}), totals('cash')])
    T('totals of a class that is no ledger class or of other key fields fail', tree + [
        op('ledger_totals', None, 'MODEL.INVALID_VALUE', **{'class': 'Account', 'ledger_key': {}}),
        op('ledger_totals', None, 'MODEL.INVALID_VALUE', **{'class': 'Posting', 'ledger_key': {'account': N('bank')}})])
    T('the hierarchy is the forest of the nodes in pre-order with their intervals', tree + [hier()])
    T('the subtree of a node and the hierarchy valid on a date', tree + [
        commit([node(16, 'vault', 'cash', valid='2026-06-01')]), hier(node=N('cash')),
        hier(node=N('cash'), asof='2026-06-01'), hier(node=N('nowhere'), error='MODEL.REFERENCE_INVALID')])
    T('a roll-up totals the entries of a node and of every node below it', tree + [
        roll('assets'), roll('cash'), roll('bank'), roll('equity')])
    T('a roll-up with detail lists the own and the rolled-up totals of each node', tree + [roll('assets', detail=True)])
    T('a roll-up takes the entries valid up to the date over the hierarchy valid on it', tree + [
        roll('assets', asof='2026-03-25'), roll('assets', ledger_key={'book': 'tax'}),
        commit([later(uid(13), 't', {'parent': N('equity')}, '2026-06-01')]),
        roll('cash'), roll('cash', asof='2026-06-01'), roll('equity', asof='2026-06-01')])
    T('a roll-up names its node, the other key fields and a ledger class whose key references nodes', tree + [
        roll('nowhere', error='MODEL.REFERENCE_INVALID'),
        op('ledger_rollup', None, 'MODEL.INVALID_VALUE', **{'class': 'Posting', 'node': N('cash')}),
        op('ledger_rollup', None, 'MODEL.INVALID_VALUE', **{'class': 'GlEntry', 'node': N('cash')}),
        op('ledger_rollup', None, 'MODEL.INVALID_VALUE', **{'class': 'Posting', 'ledger_key': {'book': 'gl'}}),
        roll('cash', key_field='book', error='MODEL.INVALID_VALUE')])
    T('entries are posted to the leaves of a hierarchy', [commit(TREE), commit([post(100, 'cash', '1.00')],
                                                                         error='MODEL.CONSTRAINT_VIOLATED', details=True)])
    T('a node that takes no entries and a node that does not accept the currency', [
        commit(TREE), commit([post(100, 'suspense', '1.00')], error='MODEL.CONSTRAINT_VIOLATED', details=True),
        commit([post(100, 'bank', '1', 'JPY')], error='MODEL.CONSTRAINT_VIOLATED', details=True),
        commit([post(100, 'bank', '1.00', 'EUR')])])
    T('a node is a leaf at the valid time of the entry', [
        commit(TREE), commit([node(16, 'vault', 'till', valid='2026-06-01')]),
        commit([post(100, 'till', '1.00', valid_at='2026-05-31')]),
        commit([post(101, 'till', '1.00', valid_at='2026-06-01')], error='MODEL.CONSTRAINT_VIOLATED')])
    T('a node is not below itself', [
        commit(TREE, label='t'),
        commit([{'op': 'update', 'object_id': uid(10), 'base': base('t', uid(10)), 'body': {'parent': N('bank')}}],
               error='MODEL.CONSTRAINT_VIOLATED'),
        commit([node(17, 'loop', 'loop')], error='MODEL.CONSTRAINT_VIOLATED'),
        commit([node(17, 'x', currencies=['EUR', 'ZZZ'])], error='MODEL.INVALID_VALUE')])

    # ---- STD-CLS-041: a reference in a ledger key (L-9) ----
    V('STD-CLS-041', 'a reference in a ledger key resolves at the valid time of the entry', [
        commit(TREE), commit([post(100, 'nowhere', '1.00')], error='MODEL.REFERENCE_INVALID'),
        commit([post(100, 'till', '1.00', valid_at='2025-12-31')], error='MODEL.REFERENCE_INVALID'),
        commit([post(100, 'till', '1.00')])])
    V('STD-CLS-041', 'a reference in a ledger key has the target class of its field', [
        commit(TREE + [create(uid(1))]),
        commit([dict(post(100, 'till', '1.00'), ledger_key={'account': 'ubos://acme/Customer/c-1', 'book': 'gl'})],
               error='MODEL.REFERENCE_INVALID')])

    # ---- STD-KIND-032: idempotent ingestion (L-5, D-5) ----
    def lines(*rows):
        return [dict({'line': k, 'body': {'account': '1010', 'reference': r, 'amount': usd(a)}},
                     **({'valid_at': v} if v else {})) for k, r, a, v in rows]

    def ingest(rows, error=None, label=None, **kw):
        i = {'class': 'BankLine', 'ledger_key': {'account': '1010'}, 'source': 'bank-a', 'statement': '2026-03',
             'lines': rows}
        i.update(kw)
        return op('ingest', label, error, **i)
    stmt = lines((1, 'r1', '10.00', '2026-03-10'), (2, 'r2', '20.00', '2026-03-11'), (3, 'r3', '30.00', None))
    bank = op('read_ledger', None, None, branch='main', **{'class': 'BankLine', 'ledger_key': {'account': '1010'}})
    I = lambda desc, steps: V('STD-KIND-032', desc, steps, classes=per.MATCH_CLASSES)  # noqa: E731
    I('a statement delivered three times appends each line once', [ingest(stmt), ingest(stmt), ingest(stmt), bank])
    I('the entry identifier of a line is derived from its ingestion key', [
        ingest(stmt[:1], label='a'), ingest(stmt[:1], statement='2026-04', label='b'),
        ingest(stmt[:1], source='bank-b', label='c'), bank])
    I('a delivery repeated with more lines continues after the lines it has', [
        ingest(stmt[:2]), ingest(stmt), bank])
    I('a changed line has another key and is appended as a new entry', [
        ingest(stmt[:1]), ingest(lines((1, 'r1', '11.00', '2026-03-10'))),
        ingest(lines((1, 'r1', '10.00', '2026-03-12'))), bank])
    I('a line that fails stops the delivery; the lines before it stay', [
        ingest(stmt[:1] + [{'line': 2, 'body': {'account': '1010', 'reference': 'r2'}}] + stmt[2:],
               error='MODEL.CONSTRAINT_VIOLATED'), bank, ingest(stmt), bank])
    I('a line delivered by another initiator is still recognised', [
        ingest(stmt[:2]), ingest(stmt[:2], process={'initiator': CHECKER}), bank])
    I('a delivery names its class, source, statement, ledger key and lines', [
        ingest(stmt, source='', error='MODEL.DECLARATION_INCOMPLETE'),
        ingest(stmt, statement=None, error='MODEL.DECLARATION_INCOMPLETE'),
        ingest([{'body': {}}], error='MODEL.DECLARATION_INCOMPLETE'),
        ingest([{'line': 1}], error='MODEL.DECLARATION_INCOMPLETE'),
        ingest(stmt, **{'class': 'Customer', 'error': 'LOGIC.FORBIDDEN_TARGET'})])


def ledger2(g):
    def V(clause, desc, steps, classes=None, now_=NOW, also=()):
        g.vector(clause, desc, setup=setup(now_, classes or LEDGER_CLASSES), steps=steps, prototype=False, also=also)

    def now(t):
        return op('set_now', None, None, now=t)

    commit = commit0

    # ---- STD-KIND-024: what balances, and the details of an imbalance (L-7, L-8) ----
    TWO = cls('TaxEntry', [field('account', 'text', True), field('amount', 'money', True), field('tax', 'money'),
                           field('qty', 'decimal')], kind='ledger',
              ledger={'key': ['account'], 'amounts': ['amount', 'tax', 'qty'], 'double_entry': True,
                      'balance': ['amount', 'tax']})
    D = lambda desc, steps: V('STD-KIND-024', desc, steps, classes=CLASSES + [TWO])  # noqa: E731

    def tx(n, account, amount, tax=None, qty=None, group='g1', cur='USD'):
        body = {'account': account, 'amount': money(amount, cur)}
        if tax is not None:
            body['tax'] = usd(tax)
        if qty is not None:
            body['qty'] = qty
        return {'op': 'append', 'class': 'TaxEntry', 'entry_id': uid(n), 'ledger_key': {'account': account},
                'valid_at': '2026-03-15', 'body': body, 'posting_group': group}
    D('an imbalance names the groups and the difference per field and currency', [
        commit([gl(uid(10), '1010', '100.00'), gl(uid(11), '4000', '-90.00'),
                gl(uid(12), '1010', '5.00', group='g2'), gl(uid(13), '4000', '-5.00', group='g2'),
                tx(14, '1010', '10.00', '1.00'), tx(15, '4000', '-10.00', '-0.25'),
                tx(16, '1010', '3.00', group='g3', cur='EUR'), tx(17, '4000', '-3.00', group='g3')],
               error='LEDG.UNBALANCED', details=True)])
    D('every balancing amount field balances on its own', [
        commit([tx(14, '1010', '10.00', '-10.00'), tx(15, '4000', '5.00', '-5.00')], error='LEDG.UNBALANCED',
               details=True),
        commit([tx(14, '1010', '10.00', '1.00'), tx(15, '4000', '-10.00', '-1.00')])])
    D('an amount field outside the balance list of the class does not balance', [
        commit([tx(14, '1010', '10.00', qty='3'), tx(15, '4000', '-10.00', qty='4')])])
    D('a posting group belongs to one ledger class', [
        commit([gl(uid(10), '1010', '100.00'), tx(14, '4000', '-100.00')], error='LEDG.UNBALANCED', details=True),
        commit([gl(uid(10), '1010', '100.00'), gl(uid(11), '4000', '-100.00'),
                tx(14, '1010', '7.00'), tx(15, '4000', '-7.00')])])
    D('the reversals of a group form the group <group>/reversal, which balances like any other', [
        commit([gl(uid(10), '1010', '100.00'), gl(uid(11), '4000', '-100.00')]),
        commit([{'op': 'reverse', 'entry_id': uid(10), 'new_entry_id': uid(20)}], error='LEDG.UNBALANCED',
               details=True),
        commit([{'op': 'reverse', 'entry_id': uid(10), 'new_entry_id': uid(20)},
                {'op': 'reverse', 'entry_id': uid(11), 'new_entry_id': uid(21)}])])

    # ---- STD-KIND-026: failure of a close; posting dates on the branch's own line (L-11) ----
    closing = per.upd(uid(50), 'p', {'state': 'closing'})
    close = lambda error=None, **kw: op('close_period', None, error, branch='main', period=uid(50),  # noqa: E731
                                        artefact_id=uid(60), **kw)
    V('STD-KIND-026', 'a close whose tag name is taken fails before its commit and leaves the period in closing', [
        commit([per.PER_MAR], label='p'), commit([closing]),
        op('tag', None, None, name='close-2026-03-1', branch='main'),
        close(error='VER.TAG_IMMUTABLE'), op('read', None, None, branch='main', object_id=uid(50))])
    V('STD-KIND-026', 'an entry merged from a branch is posted on the date of the merge commit', [
        commit([per.PER_MAR], label='p'),
        commit([gl(uid(10), '1010', '100.00'), gl(uid(11), '4000', '-100.00')]),
        {'op': 'create_branch', 'input': {'name': 'feature/accruals', 'from': 'main'}},
        commit([gl(uid(12), '1010', '40.00', group='g2'), gl(uid(13), '4000', '-40.00', group='g2')],
               branch='feature/accruals'),
        now(per.APR), {'op': 'merge', 'input': {'source': 'feature/accruals', 'target': 'main'}},
        op('read', 'r', None, branch='main', object_id=uid(50)),
        commit([{'op': 'update', 'object_id': uid(50), 'base': {'$ref': 'r/version_hash'}, 'body': {'state': 'closing'}}]),
        close()], now_=per.MAR)

    # ---- STD-KIND-027: fields of a rule; entries without an amount (L-12) ----
    OPT = cls('MemoLine', [field('account', 'text', True), field('reference', 'text'), field('amount', 'money')],
              kind='ledger', ledger={'key': ['account'], 'amounts': ['amount'], 'double_entry': False})
    MC = per.MATCH_CLASSES + [OPT]

    def memo(n, ref, amount=None):
        body = {'account': '1010', 'reference': ref}
        if amount is not None:
            body['amount'] = usd(amount)
        return {'op': 'append', 'class': 'MemoLine', 'entry_id': uid(n), 'ledger_key': {'account': '1010'},
                'valid_at': '2026-03-10', 'body': body}

    def match(rules_, error=None, label=None, right='BankLine', **kw):
        return op('match', label, error, branch='main', match_set='bank-1010', left=per.side('BookLine'),
                  right=per.side(right), rules=rules_, **kw)
    V('STD-KIND-027', 'an entry without a value of the amount field never matches', [
        commit([per.line('BookLine', 1, 'a', '10.00'), per.line('BookLine', 2, 'b', '20.00'),
                memo(11, 'a'), memo(12, 'b', '20.00'), memo(13, 'b')]),
        match([per.rule('r1')], right='MemoLine'),
        match([per.rule('r2', kind='one_to_many')], right='MemoLine')], classes=MC)
    V('STD-KIND-027', 'a rule names fields of the classes of its sides; the amount is a decimal or money field', [
        commit([per.line('BookLine', 1, 'a', '10.00'), per.line('BankLine', 11, 'a', '10.00')]),
        match([per.rule('r1', equal=(('reference', 'memo'),))], error='MODEL.INVALID_VALUE'),
        match([dict(per.rule('r1'), amount=['total', 'amount'])], error='MODEL.INVALID_VALUE'),
        match([dict(per.rule('r1'), amount=['amount', 'reference'])], error='MODEL.INVALID_VALUE')], classes=MC)

    # ---- STD-KIND-028: a match made again; match records are undone by unmatch only (L-12) ----
    pairs = [commit([per.line('BookLine', 1, 'a', '10.00'), per.line('BankLine', 11, 'a', '10.00')])]
    unmatch = lambda ref_, error=None, label=None: op('unmatch', label, error, branch='main', match_set='bank-1010',  # noqa: E731
                                                     entry_id={'$ref': ref_})
    records = op('read_ledger', None, None, branch='main', **{'class': 'MatchRecord', 'ledger_key': {'match_set': 'bank-1010'}})
    M = lambda desc, steps: V('STD-KIND-028', desc, steps, classes=MC)  # noqa: E731
    M('a match made again after its unmatch names the unmatch record and has an identifier of its own', pairs + [
        match([per.rule('r1')], commit=True, label='m1'), unmatch('m1/matches/0/entry_id', label='u1'),
        match([per.rule('r1')], commit=True, label='m2'), records])
    M('a match is made again after every unmatch', pairs + [
        match([per.rule('r1')], commit=True, label='m1'), unmatch('m1/matches/0/entry_id'),
        match([per.rule('r1')], commit=True, label='m2'), unmatch('m2/matches/0/entry_id'),
        match([per.rule('r1')], commit=True, label='m3'), match([per.rule('r1')]), records])
    M('a match record is not reversed or adjusted', pairs + [
        match([per.rule('r1')], commit=True, label='m1'),
        commit([{'op': 'reverse', 'entry_id': {'$ref': 'm1/matches/0/entry_id'}, 'new_entry_id': uid(30)}],
               error='LOGIC.FORBIDDEN_TARGET'),
        commit([{'op': 'adjust', 'entry_id': {'$ref': 'm1/matches/0/entry_id'}, 'new_entry_id': uid(30),
                 'body': {'match_set': 'bank-1010', 'left': [], 'right': [], 'actor': MAKER}}],
               error='LOGIC.FORBIDDEN_TARGET')])
    M('a commit that appended match records is not reverted; its matches are undone by unmatch', pairs + [
        match([per.rule('r1')], commit=True, label='m1'),
        op('revert', None, 'LOGIC.FORBIDDEN_TARGET', branch='main', time={'$ref': 'm1/cseq'}),
        unmatch('m1/matches/0/entry_id'), match([per.rule('r1')])])

    # ---- STD-KIND-033: balance projections (P-1, P-2, P-4) ----
    tree = [commit(TREE, label='t'), commit(POSTS, label='p')]
    bal = lambda name='by-account', error=None, label=None, **kw: op('balance', label, error, projection=name, **kw)  # noqa: E731
    info = lambda **kw: op('projections', None, kw.pop('error', None), **kw)  # noqa: E731
    rebuild = lambda name='by-book', error=None, **kw: op('rebuild_projection', None, error, name=name, **kw)  # noqa: E731
    more = commit([post(110, 'till', '2.50', book='tax')], label='m')
    B = lambda desc, steps, classes=None, also=(): V('STD-KIND-033', desc, steps, classes=classes, also=also)  # noqa: E731
    B('the declared projections with their defaults and their state on each branch', tree + [
        info(), {'op': 'create_branch', 'input': {'name': 'feature/x', 'from': 'main'}}, info(name='by-book')])
    B('a sync projection reflects every commit: the balances of every group', tree + [bal(), more, bal()])
    B('the balance of one group, of a group without entries and at a valid time', tree + [
        bal(key={'account': N('bank'), 'book': 'gl'}), bal(key={'account': N('cash'), 'book': 'gl'}),
        bal(key={'account': N('bank'), 'book': 'gl'}, asof='2026-03-15')])
    B('a balance is read at a commit of the branch', tree + [
        more, bal(time={'$ref': 'p/cseq'}), bal(commit={'$ref': 't/commit_id'})])
    B('the balances of a projection equal the balances summed from the entries', tree + [
        bal(), bal(scan=True), bal(key={'account': N('till'), 'book': 'gl'}),
        bal(key={'account': N('till'), 'book': 'gl'}, scan=True)])
    B('an async projection reflects the commit of its watermark until it is rebuilt', tree + [
        bal('by-book'), info(name='by-book'), rebuild(), bal('by-book'), more, bal('by-book'), info(name='by-book')])
    B('a read that asks for at least a commit fails while the watermark is before it', tree + [
        rebuild(), more, bal('by-book', min_commit={'$ref': 'm/cseq'}, error='ANL.PROJECTION_STALE', details=True),
        bal('by-book', min_commit={'$ref': 'm/commit_id'}, error='ANL.PROJECTION_STALE'),
        bal('by-book', min_commit={'$ref': 'p/cseq'}), rebuild(), bal('by-book', min_commit={'$ref': 'm/cseq'}),
        bal(min_commit={'$ref': 'm/cseq'})], also=('STD-ERR-002',))
    B('a read with scan sums the entries at the commit read, whatever the state of the projection', tree + [
        bal('by-book', scan=True), bal('by-book', scan=True, min_commit={'$ref': 'p/cseq'})])
    B('the watermark of a branch created later starts at its fork point; a rebuild names its branch', tree + [
        rebuild(), {'op': 'create_branch', 'input': {'name': 'feature/x', 'from': 'main'}},
        commit([post(111, 'till', '1.00')], branch='feature/x'), more,
        bal('by-book', branch='feature/x'), rebuild(branch='feature/x'), bal('by-book', branch='feature/x'),
        info(name='by-book'), rebuild(branch='feature/none', error='IAM.NOT_FOUND')])
    B('a projection groups by fields of the body and sums the amounts it names', [
        commit([per.line('BookLine', 1, 'a', '10.00'), per.line('BookLine', 2, 'a', '5.00', account='2020'),
                per.line('BookLine', 3, 'b', '1.00'), per.line('BookLine', 4, None, '2.00', currency='EUR')]),
        bal('by-reference'), bal('by-reference', key={'reference': None})],
      classes=CLASSES + [dict(per.BOOK, projections=[{'name': 'by-reference', 'group_by': ['reference']}])])
    B('an unknown projection, a key that is not the group fields and a malformed min_commit', tree + [
        bal('by-node', error='IAM.NOT_FOUND'), info(name='by-node', error='IAM.NOT_FOUND'),
        bal(key={'account': N('bank')}, error='MODEL.INVALID_VALUE'),
        bal(key={'account': N('bank'), 'book': 'gl', 'x': 1}, error='MODEL.INVALID_VALUE'),
        bal(min_commit='1', error='IAM.NOT_FOUND'), bal(min_commit=True, error='MODEL.INVALID_VALUE')])
    B('the stored state of the projections verifies against the ledger entries', tree + [
        op('verify_projections', None, None), rebuild(), op('verify_projections', None, None, name='by-book', branch='main'),
        op('verify_projections', None, 'IAM.NOT_FOUND', name='by-node')])

    def decl(error, **p):
        return {'op': 'load_genesis', 'input': {'classes': [dict(per.BANK, projections=[dict({'name': 'bank'}, **p)])]},
                'error': error}
    B('a projection declaration is checked when its class is loaded', [
        decl('MODEL.INVALID_VALUE', group_by=['iban']), decl('MODEL.INVALID_VALUE', amounts=['reference']),
        decl('MODEL.INVALID_VALUE', mode='lazy'), decl('MODEL.INVALID_VALUE', name='by-account'),
        {'op': 'load_genesis', 'input': {'classes': [dict(per.BANK, projections=[{'group_by': ['account']}])]},
         'error': 'MODEL.DECLARATION_INCOMPLETE'},
        {'op': 'load_genesis', 'input': {'classes': [cls('Note', [field('text', 'text')],
                                                         projections=[{'name': 'notes'}])]},
         'error': 'MODEL.INVALID_VALUE'},
        decl(None, group_by=['account', 'reference'], amounts=['amount'], mode='async'), info(name='bank')])


def ledger3(g):
    commit = commit0

    def now(t):
        return op('set_now', None, None, now=t)

    # ---- STD-TIME-042: order of the re-runs, their entropy, the restatement process (L-10, L-11, R-6) ----
    def R(desc, steps, also=()):
        g.vector('STD-TIME-042', desc, setup=setup('2026-01-05T09:00:00.000000Z', per.RESTATE_CLASSES), steps=steps,
                 prototype=False, also=also)

    def calc2(name, method, extra=()):
        return {'name': name, 'tier': 'host', 'abi': '1.0', 'profile': 'standard', 'state': 'committed',
                'capabilities': ['read', 'commit'], 'exports': ['compute'],
                'source': {'functions': {'compute': {'params': ['d', 'fee'], 'body': [
                    {'do': 'read.get', 'args': {'target': '"ubos://acme/Rate/r-1"'}, 'as': 'r'},
                    {'do': 'read.get', 'args': {'target': 'params.fee'}},
                    {'do': 'commit.update', 'args': {'target': 'params.fee',
                                                     'set': {'rate': 'r.fields.value', 'method': '"%s"' % method},
                                                     'timeline': {'op': '"supersede_from"', 'from': 'params.d'}}}]
                    + list(extra) + [{'return': '1'}]}}}}

    def run(pid, fee, d, asset_='acme.fee2', **kw):
        return op('execute', None, None, branch='main', asset=asset_, function='compute', args=[d, 'ubos://acme/Fee/%s' % fee],
                  ctx={'asof': d}, process={'process_id': uid(pid)}, **kw)

    def deploy(logic, runs):
        return [
            commit([create(uid(1), 'Rate', 'r-1', {'value': '0.10'}, valid={'from': '2026-01-01'}),
                    create(uid(2), 'Fee', 'f-1', {'rate': '0', 'method': 'none'}, valid={'from': '2026-01-01'}),
                    create(uid(3), 'Fee', 'f-2', {'rate': '0', 'method': 'none'}, valid={'from': '2026-01-01'}),
                    create(uid(80), 'Logic', 'acme-fee2', logic)], label='d'),
            op('verify_asset', None, None, branch='main', object_id=uid(80)),
            now('2026-02-16T09:00:00.000000Z')] + runs + [
            now('2026-03-05T09:00:00.000000Z'),
            op('read', 'r', None, branch='main', object_id=uid(1)),
            commit([{'op': 'update', 'object_id': uid(1), 'base': {'$ref': 'r/version_hash'}, 'body': {'value': '0.12'},
                     'valid': {'kind': 'supersede_from', 'from': '2026-01-01'}}], label='fix')]

    def restate(name='correction/rate-fix', error=None, label=None, **kw):
        return op('restate', label, error, branch='main', time={'$ref': 'fix/cseq'}, name=name, **kw)
    two = deploy(calc2('acme.fee2', 'v1'), [run(502, 'f-2', '2026-02-10'), run(501, 'f-1', '2026-02-15')])
    R('the processes are re-run in the order of their first commits', two + [restate()])
    R('a restatement is recorded as a process whose children are the re-runs', two + [
        restate(label='s', process={'process_id': uid(600), 'initiator': CHECKER}),
        op('process_info', None, None, process_id=uid(600)),
        op('lineage', None, None, process_id=uid(600), direction='descendants')])
    maker = calc2('acme.fee2', 'v1', extra=[
        {'do': 'commit.create', 'args': {'class': '"Customer"', 'fields': {'name': '"fee note"'}}, 'as': 'c'}])
    R('a re-run draws its identifiers from a seed derived from the recorded seed and the correction branch',
      deploy(maker, [run(501, 'f-1', '2026-02-15', entropy_seed=SEED)]) + [
          restate(), op('list_objects', None, None, branch='correction/rate-fix', **{'class': 'Customer'}),
          op('list_objects', None, None, branch='main', **{'class': 'Customer'})])
    broken = calc2('acme.fee2', 'v2', extra=[{'do': 'read.get', 'args': {'target': '"ubos://acme/Fee/none"'}}])
    R('a re-run that fails leaves the correction branch with the earlier re-runs and the restatement failed', two + [
        op('read', 'l', None, branch='main', object_id=uid(80)),
        commit([{'op': 'update', 'object_id': uid(80), 'base': {'$ref': 'l/version_hash'},
                 'body': {'source': broken['source']}}]),
        op('verify_asset', None, None, branch='main', object_id=uid(80)),
        restate(mode='current', error='IAM.NOT_FOUND', process={'process_id': uid(600)}),
        op('process_info', None, None, process_id=uid(600)),
        op('branch_info', None, None, branch='correction/rate-fix'),
        restate(mode='current', error='TXN.ALREADY_EXISTS'),
        restate(name='correction/rate-fix-2')])

    # ---- STD-TXN-040: idempotency records of composite operations (R-5) ----
    def T(desc, steps, classes=None, now_=per.MAR):
        g.vector('STD-TXN-040', desc, setup=setup(now_, classes or per.MATCH_CLASSES), steps=steps, prototype=False)
    key = lambda k, **kw: dict({'idempotency_key': k}, **kw)  # noqa: E731
    closing = [commit([per.PER_MAR], label='p'), commit([per.upd(uid(50), 'p', {'state': 'closing'})]),
               commit([gl(uid(10), '1010', '100.00'), gl(uid(11), '4000', '-100.00')])]
    close = lambda error=None, label=None, **kw: op('close_period', label, error, branch='main', period=uid(50),  # noqa: E731
                                                    **dict({'artefact_id': uid(60)}, **kw))
    T('a close repeated with its idempotency key returns the stored result of the close', closing + [
        close(label='c', process=key('k-close')), dict(close(process=key('k-close')), same_as='c'),
        close(artefact_id=uid(61), process=key('k-close'), error='TXN.IDEMPOTENCY_MISMATCH'),
        close(process=key('k-other'), error='MODEL.CONSTRAINT_VIOLATED')])
    pairs = [commit([per.line('BookLine', 1, 'a', '10.00'), per.line('BankLine', 11, 'a', '10.00')])]
    match = lambda label=None, error=None, **kw: op('match', label, error, branch='main', match_set='bank-1010',  # noqa: E731
                                                    left=per.side('BookLine'), right=per.side('BankLine'),
                                                    rules=[per.rule('r1')], commit=True, **kw)
    records = op('read_ledger', None, None, branch='main', **{'class': 'MatchRecord', 'ledger_key': {'match_set': 'bank-1010'}})
    T('a committed matching run and an unmatch repeated with their keys return their stored results', pairs + [
        match(label='m', process=key('k-match')), dict(match(process=key('k-match')), same_as='m'),
        op('unmatch', 'u', None, branch='main', match_set='bank-1010', entry_id={'$ref': 'm/matches/0/entry_id'},
           process=key('k-undo')),
        dict(op('unmatch', None, None, branch='main', match_set='bank-1010', entry_id={'$ref': 'm/matches/0/entry_id'},
                process=key('k-undo')), same_as='u'),
        records])
    T('the key of a composite operation is scoped by its initiator and shared with the keys of commits', pairs + [
        match(label='m', process=key('k-1')),
        commit([per.line('BookLine', 2, 'b', '1.00')], process=key('k-1'), error='TXN.IDEMPOTENCY_MISMATCH'),
        match(process=key('k-1', initiator=CHECKER))])
    stmt = [{'line': 1, 'body': {'account': '1010', 'reference': 'r1', 'amount': usd('10.00')}}]
    ing = lambda label=None, error=None, **kw: op('ingest', label, error, **dict(  # noqa: E731
        {'class': 'BankLine', 'ledger_key': {'account': '1010'}, 'source': 'bank-a', 'statement': '2026-03',
         'lines': stmt}, **kw))
    T('a delivery repeated with its idempotency key returns the stored result of the delivery', [
        ing(label='i', process=key('k-ing')), dict(ing(process=key('k-ing')), same_as='i'), ing(),
        ing(statement='2026-04', process=key('k-ing'), error='TXN.IDEMPOTENCY_MISMATCH')])

    # ---- STD-ISA-081: conversion by the stored rates (L-4) ----
    from . import search as sr

    def A(desc, steps):
        g.vector('STD-ISA-081', desc, setup=[
            {'op': 'set_now', 'input': {'now': NOW}}, {'op': 'load_genesis', 'input': {'classes': sr.CLASSES}},
            {'op': 'create_branch', 'input': {'name': sr.BR, 'from': 'main'}},
            sr.commit(sr.DATA + [sr.SRCH] + RATES, label='d')], steps=steps, prototype=False)
    tot = [sr.a('sum', 'amount', 'total'), sr.a('count')]
    A('a conversion without rates uses the stored rates at the coordinates of the query and names them', [
        sr.agg(tot, convert={'currency': 'USD'}), sr.agg(tot, ['region'], convert={'currency': 'USD', 'source': 'ECB',
                                                                               'rate_type': 'spot'})])
    A('the stored rate is the one valid on the valid date of the query', [
        sr.commit([later(uid(60), 'd', {'rate': '1.20'}, '2026-06-01')]),
        sr.agg(tot, convert={'currency': 'USD'}),
        sr.agg(tot, q={'from': 'Invoice', 'asof': '2026-06-01'}, convert={'currency': 'USD'})])
    A('a conversion by stored rates fails without a rate of a currency or with several series', [
        sr.agg(tot, convert={'currency': 'JPY'}, error='MODEL.CURRENCY_MISMATCH'),
        sr.agg(tot, convert={'currency': 'USD', 'source': 'FED'}, error='MODEL.CURRENCY_MISMATCH'),
        sr.commit([rate(62, 'eur-usd-fed', 'EUR', 'USD', '1.11', source='FED')]),
        sr.agg(tot, convert={'currency': 'USD'}, error='MODEL.INVALID_VALUE'),
        sr.agg(tot, convert={'currency': 'USD', 'source': 'FED'})])

    # ---- STD-PROTO-010, -011, -014, -015: the ledger operations as request kinds (R-1, R-4) ----
    BR = up.BR

    def S(clause, desc, steps, classes=None, now_=per.MAR, also=()):
        g.vector(clause, desc, setup=[{'op': 'set_now', 'input': {'now': now_}},
                                      {'op': 'load_genesis', 'input': {'classes': classes or LEDGER_CLASSES + [per.BOOK, per.BANK]}},
                                      up.FB], steps=steps, prototype=False, also=also)
    hs, vmut, query = up.hs, up.vmut, up.query

    def U(messages, **kw):
        # version and commit identifiers inside the frames are implementation-dependent
        return dict(up.U(messages, **kw), strip=('version', 'commits'))
    bc = lambda changes, **kw: commit(changes, branch=BR, **kw)  # noqa: E731
    data = [bc(RATES + CALS + TREE, label='d'), bc(POSTS, label='p')]
    S('STD-PROTO-015', 'the reads of rates, calendars and business days are request kinds of query', data + [
        U([hs(), query(1, fx_rate={'from': 'EUR', 'to': 'USD'}),
           query(2, convert={'amount': money('100.00', 'EUR'), 'to': 'USD'}, asof='2026-03-10'),
           query(3, calendar={'calendar': CAL_BOTH}),
           query(4, business_day={'calendar': CAL_US, 'fn': 'add_business_days', 'date': '2026-03-13', 'days': 2})])])
    S('STD-PROTO-015', 'totals, hierarchies and roll-ups are request kinds of query', data + [
        U([hs(), query(1, ledger_totals={'class': 'Posting', 'ledger_key': {'account': N('bank'), 'book': 'gl'}}),
           query(2, ledger_hierarchy={'node': N('cash')}),
           query(3, ledger_rollup={'class': 'Posting', 'node': N('assets'), 'ledger_key': {'book': 'gl'}},
                 asof='2026-03-25')])])
    S('STD-PROTO-015', 'balances and the state of the projections are request kinds of query', data + [
        U([hs(), query(1, balance={'projection': 'by-account', 'key': {'account': N('bank'), 'book': 'gl'}}),
           query(2, balance={'projection': 'by-book', 'min_commit': 2}), query(3, projections={'name': 'by-book'})])])
    S('STD-PROTO-015', 'a ledger read fails as its operation; a query carries one request kind', data + [
        U([hs(), query(1, fx_rate={'from': 'USD', 'to': 'EUR'}), query(2, calendar={'calendar': CAL_US},
                                                                   fx_rate={'from': 'EUR', 'to': 'USD'}),
           query(3, calendar='us')])])
    bills = cls('Bill', [field('region', 'text'), field('amount', 'money', True)])
    rows = [create(uid(20 + k), 'Bill', 'b-%d' % k, {'region': r, 'amount': money(a, c)})
            for k, (r, a, c) in enumerate((('east', '10.00', 'USD'), ('east', '20.00', 'EUR'), ('west', '5.00', 'USD')))]
    S('STD-PROTO-011', 'an aggregate query answers with groups, and with the rates of a conversion by stored rates', [
        bc(RATES + rows),
        U([hs(), query(1, query={'from': 'Bill', 'group_by': ['region'],
                                 'aggregates': [{'fn': 'sum', 'field': 'amount', 'as': 'total'}]}),
           query(2, query={'from': 'Bill', 'aggregates': [{'fn': 'sum', 'field': 'amount', 'as': 'total'},
                                                          {'fn': 'count', 'as': 'n'}],
                           'convert': {'currency': 'USD'}}),
           query(3, query={'from': 'Bill', 'where': 'this.region == "east"',
                           'aggregates': [{'fn': 'sum', 'field': 'amount', 'as': 'total'}],
                           'convert': {'currency': 'USD', 'rates': {'EUR': '2'}}}),
           query(4, query={'from': 'Bill', 'aggregates': [{'fn': 'sum', 'field': 'amount', 'as': 'total'}],
                           'convert': {'currency': 'JPY'}})])], classes=LEDGER_CLASSES + [bills])
    period = [bc([per.PER_MAR], label='p'), bc([{'op': 'update', 'object_id': uid(50), 'base': base('p', uid(50)),
                                                'body': {'state': 'closing'}}]),
              bc([gl(uid(10), '1010', '100.00'), gl(uid(11), '4000', '-100.00')])]
    S('STD-PROTO-014', 'close_period and reopen_period are request kinds of mutate, run as the session principal',
      period + [U([hs(), vmut(1, 'close_period', {'period': uid(50), 'artefact_id': uid(60)}),
                   vmut(2, 'reopen_period', {'period': uid(50), 'reason': 'late invoice'}),
                   vmut(3, 'reopen_period', {'period': uid(50), 'reason': 'again'})], label='u'),
                op('process_info', None, None, process_id={'$ref': 'u/responses/1/body/process_id'})])
    lines_ = [bc([dict(per.line('BookLine', 1, 'a', '10.00')), dict(per.line('BankLine', 11, 'a', '10.00'))])]
    run_ = {'match_set': 'bank-1010', 'left': per.side('BookLine'), 'right': per.side('BankLine'),
            'rules': [per.rule('r1')]}
    S('STD-PROTO-014', 'match, unmatch and ingest are request kinds of mutate', lines_ + [
        U([hs(), vmut(1, 'match', run_), vmut(2, 'match', dict(run_, commit=True))], label='u'),
        U([vmut(3, 'unmatch', {'match_set': 'bank-1010',
                               'entry_id': {'$ref': 'u/responses/2/body/result/matches/0/entry_id'}}),
           vmut(4, 'ingest', {'class': 'BankLine', 'ledger_key': {'account': '1010'}, 'source': 'bank-a',
                              'statement': '2026-03', 'lines': stmt}),
           vmut(5, 'ingest', {'class': 'BankLine', 'ledger_key': {'account': '1010'}, 'source': 'bank-a',
                              'statement': '2026-03', 'lines': stmt})])])
    S('STD-PROTO-014', 'rebuild_projection is a request kind of mutate', data + [
        U([hs(), vmut(1, 'rebuild_projection', {'name': 'by-book'}), query(2, projections={'name': 'by-book'}),
           vmut(3, 'rebuild_projection', {'name': 'by-node'})])])
    S('STD-PROTO-014', 'the ledger requests need their permissions and take no process or branch of their own',
      period + [U([hs(grants=['read']), vmut(1, 'close_period', {'period': uid(50), 'artefact_id': uid(60)}),
                   vmut(2, 'match', run_), vmut(3, 'ingest', {'lines': []}),
                   vmut(4, 'rebuild_projection', {'name': 'by-book'}), vmut(5, 'restate', {'time': 1, 'name': 'correction/x'})]),
                U([hs(grants=['period.close']),
                   vmut(1, 'close_period', {'period': uid(50), 'artefact_id': uid(60), 'process': {'initiator': CHECKER}}),
                   vmut(2, 'close_period', {'period': uid(50), 'artefact_id': uid(60), 'branch': 'main'}),
                   vmut(3, 'close_period', {'period': uid(50), 'artefact_id': uid(60)}, validate_only=True),
                   vmut(4, 'close_period', {'period': uid(50), 'artefact_id': uid(60)})], session='s2')])
    S('STD-PROTO-010', 'a ledger request repeated with its idempotency key returns the first result', period + [
        U([hs(), vmut(1, 'close_period', {'period': uid(50), 'artefact_id': uid(60)}, idempotency_key='k1'),
           vmut(2, 'close_period', {'period': uid(50), 'artefact_id': uid(60)}, idempotency_key='k1'),
           vmut(3, 'close_period', {'period': uid(50), 'artefact_id': uid(61)}, idempotency_key='k1'),
           vmut(4, 'close_period', {'period': uid(50), 'artefact_id': uid(60)},
                commit={'changes': []})])])


def cases(g):
    approvals(g)
    ledger(g)
    ledger2(g)
    ledger3(g)

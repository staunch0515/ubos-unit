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


def cases(g):
    approvals(g)

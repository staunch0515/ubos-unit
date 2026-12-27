#!/usr/bin/env python3
"""SCN-705 on production: an open decision about a booking is ended through the programming
interface of the Server, not through a page of the application — by the person, at the
administrator's terminal (PH-4 step 5; FR-ROOMS-033, FR-FLOW-047).

    python3 verify/acceptance/ph4/decision.py --url $U list     --username <person>
    python3 verify/acceptance/ph4/decision.py --url $U reject   --username <room manager> --title "Review" --comment "Board meeting"
    python3 verify/acceptance/ph4/decision.py --url $U withdraw --username <requester>    --title "Review 2"

The person types their own password (or `ACCEPT_PERSON_PASSWORD`): the call is that
principal's. `reject` and `withdraw` call the routes of the pending change
(`POST /api/v1/pending/<vae>/changes/<id>/reject|withdraw`), which know nothing of the
package; the booking is then read and its state printed.

**This needs BPA 1.0.1** (PH-4 step 1, parts 2e and 3e): the notice of FR-FLOW-047 is what
tells the booking that its decision ended. On a kernel without it the pending change ends
and the booking stays `pending` with no open decision (finding RM-10), until the workflow
expires it at the start of its slot; the command then prints `NOT FOLLOWED` and its exit
status is 2. Do not run it on production before the release with BPA 1.0.1.
"""

import argparse
import json
import os
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import kit4  # noqa: E402

kit = kit4.kit
import scn_packages as sp  # noqa: E402

PENDING = "/api/v1/pending/%s/changes"
ENDS = {"reject": "rejected", "withdraw": "cancelled"}


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--url", required=True)
    ap.add_argument("--cafile")
    ap.add_argument("--tenant", default="acme")
    sub = ap.add_subparsers(dest="cmd", required=True)
    for name in ("list", "reject", "withdraw"):
        p = sub.add_parser(name)
        p.add_argument("--username", required=True)
        if name != "list":
            p.add_argument("--title", required=True, help="the title of the booking, as the inbox shows it")
            p.add_argument("--comment", help="the reason of a rejection")
    a = ap.parse_args()
    password = os.environ.get("ACCEPT_PERSON_PASSWORD")
    if not password:
        import getpass
        password = getpass.getpass("password of %s: " % a.username)
    api = kit.Api(a.url, a.tenant, a.cafile)
    token = api.sign_in(a.username, password)
    st, box, _ = api.http("GET", "/api/v1/ui/%s/inbox" % a.tenant, token=token)
    if st != 200:
        sys.exit("the inbox of %s: %s %s" % (a.username, st, json.dumps(box)[:300]))
    part = {"list": None, "reject": "approvals", "withdraw": "requested"}[a.cmd]
    if a.cmd == "list":
        for k in ("approvals", "requested"):
            for item in box.get(k, []):
                cards = [s.get("card", {}) for s in item.get("subjects", [])]
                print("%-9s %s  %s" % (k, item.get("pending_change_id"),
                                       "; ".join("%s %s" % (c.get("class"), c.get("title")) for c in cards)))
        return 0
    found = [i for i in box.get(part, []) if a.title in json.dumps(i, ensure_ascii=False)]
    if len(found) != 1:
        sys.exit("%d decisions of %s name %r among the %s of the inbox: `list` shows them" % (len(found), a.username, a.title, part))
    pc = found[0]["pending_change_id"]
    st, r, _ = api.http("POST", "%s/%s/%s" % (PENDING % a.tenant, pc, a.cmd), {"comment": a.comment} if a.comment else {}, token)
    if st != 200:
        print("REFUSED: %s %s" % (st, json.dumps(r, ensure_ascii=False)[:800]))
        return 1
    session, state = sp.Ubtp(api, token), None
    for _ in range(20):                                    # the notice reaches the booking in the same step
        q = session.send("query", {"branch": "main", "query": {"from": "Booking", "limit": 1000}})
        mine = [x for x in (q["body"].get("items", []) if q["type"] == "result" else []) if x["body"].get("title") == a.title]
        state = sorted(x.get("state") for x in mine)
        if state and "pending" not in state:
            break
        time.sleep(0.5)
    if state and ENDS[a.cmd] in state and "pending" not in state:
        print("DONE: the decision %s is ended (%s) by %s; the booking %r is %s" % (pc, a.cmd, a.username, a.title, ENDS[a.cmd]))
        return 0
    print("NOT FOLLOWED: the decision %s is ended (%s), the booking %r is %s — the notice of FR-FLOW-047 did not reach "
          "the booking (a kernel without BPA 1.0.1?)" % (pc, a.cmd, a.title, state))
    return 2


if __name__ == "__main__":
    sys.exit(main())

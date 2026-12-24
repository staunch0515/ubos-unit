#!/usr/bin/env python3
"""A person's leave request under `leave` 1.1, through the API (PH-3 step 8c, SCN-608 on
production, DEC-131 item 3).

`leave` 1.x was built before the Web UI and ships no policy that lets a person read the
pages a browser shows: signed in under 1.1, an employee finds an empty navigation (the
policies of what people read come with 2.0, DEC-123). The requests SCN-608 needs "written
under 1.1" are therefore made here — by the person, at the administrator's terminal, with
the person's own name and password (typed, never stored), so that every call is the call
of that principal. After the upgrade to 2.0 the same people read and decide these requests
in the browser.

  request   submit a request as the employee: the port `request_leave_with_reason` of the
            own employee record (or `request_leave` without `--reason`), then the
            escalation workflow of the request, as under 1.x the requester starts it
            (finding LV-6; `buks/leave/demo/run.py` does the same)
  approve   decide a request as its current approver: the ports `approve`, `reject`
  reject
  cancel    cancel the own request
  list      the requests with their state, read by the administrator

    python3 verify/acceptance/ph3/leave_1x.py --url https://ubos.example.com request \\
        --username yuangong --type annual --first 2027-02-01 --last 2027-02-02 --reason vacation

The password is asked at the terminal (or read from `ACCEPT_PERSON_PASSWORD`). Each call
is appended to `<state>/leave-1x-log.json`, which `admin_setup.py upgrade` does not need
and the acceptance record may quote.
"""

import argparse
import json
import os
import sys
import uuid

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import kit  # noqa: E402
import admin_setup  # noqa: E402

sp = admin_setup.sp
WORKFLOW = "1eafe000-0000-4000-8000-000000000041"      # the escalation workflow of leave 1.x


def password_of(username):
    p = os.environ.get("ACCEPT_PERSON_PASSWORD")
    if not p:
        import getpass
        p = getpass.getpass("password of %s: " % username)
    return p


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--url", required=True)
    ap.add_argument("--cafile")
    ap.add_argument("--tenant", default="acme")
    ap.add_argument("--state", default="~/ubos-acceptance")
    ap.add_argument("--admin-user")
    ap.add_argument("--admin-password-file")
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("request")
    p.add_argument("--username", required=True)
    p.add_argument("--type", required=True, choices=["annual", "sick"])
    p.add_argument("--first", required=True, help="first day, YYYY-MM-DD")
    p.add_argument("--last", required=True, help="last day (included)")
    p.add_argument("--reason", choices=["none", "vacation", "family", "medical", "other"])
    for name in ("approve", "reject", "cancel"):
        p = sub.add_parser(name)
        p.add_argument("--username", required=True)
        p.add_argument("--request", required=True, help="the slug of the request, e.g. a1-1")
    sub.add_parser("list")
    a = ap.parse_args()

    api = kit.Api(a.url, a.tenant, a.cafile)
    state = admin_setup.State(a.state)
    people = {p["username"]: p for p in state.data.get("people", [])}
    log_path = os.path.join(state.dir, "leave-1x-log.json")
    log = json.load(open(log_path, encoding="utf-8")) if os.path.exists(log_path) else []

    if a.cmd == "list":
        admin = kit.administrator(a)
        if not admin:
            sys.exit("the password of the administrator: set ACCEPT_ADMIN_PASSWORD or run at a terminal")
        s = sp.Ubtp(api, api.sign_in(*admin))
        r = s.send("query", {"query": {"from": "LeaveRequest", "limit": 1000}, "branch": "main"})
        names = {p["object_id"]: p["name"] for p in people.values()}
        for x in r["body"].get("items", []):
            b = x["body"]
            print("%-8s %-10s %s … %s  %s days  reason %-9s employee %s  approver %s  due %s" % (
                x["slug"], x.get("state"), b.get("first_day"), b.get("last_day"), b.get("days"), b.get("reason_code"),
                names.get(b.get("employee"), b.get("employee")), names.get(b.get("approver"), b.get("approver") or "—"),
                b.get("due_on") or "—"))
        return

    if a.username not in people:
        sys.exit("%s is not a person of %s" % (a.username, state.path))
    me = people[a.username]
    session = sp.Ubtp(api, api.sign_in(a.username, password_of(a.username)))
    if session.principal != me["did"]:
        sys.exit("signed in as %s, not as the principal of %s" % (session.principal, a.username))

    def port(target, name, params=None):
        r = session.mutate({"port": {"target": target, "name": name, "params": params or {}}})
        return (r["body"]["result"], None) if r["type"] == "result" else (None, r["body"])

    entry = {"at": kit.now(), "by": a.username, "principal": me["did"], "action": a.cmd}
    if a.cmd == "request":
        params = {"leave_type": a.type, "first_day": a.first, "last_day": a.last}
        name = "request_leave"
        if a.reason:
            name, params["reason_code"] = "request_leave_with_reason", a.reason
        res, err = port(me["object_id"], name, params)
        if err is not None:
            print("REFUSED: %s" % json.dumps(err, ensure_ascii=False)[:800])
            entry.update(params=params, refused=err.get("code"))
        else:
            f = res["fields"]
            w = session.mutate({"start_workflow": {"definition": WORKFLOW, "instance_id": str(uuid.uuid4()),
                                                   "variables": {"request": res["object_id"], "due_on": f["due_on"]}}})
            started = w["type"] == "result" and w["body"]["result"]["status"] == "running"
            by_oid = {p["object_id"]: p["name"] for p in people.values()}
            slug = "%s-%d" % (me["code"].lower(), 1 + sum(1 for e in log if e.get("action") == "request"
                                                          and e.get("by") == a.username and e.get("object_id")))
            print("STORED: request %s (%s) — %s days, pending with %s, due on %s; escalation workflow %s"
                  % (slug, res["object_id"], f["days"], by_oid.get(f.get("approver"), f.get("approver")), f["due_on"],
                     "started" if started else "NOT started: %s" % json.dumps(w["body"])[:300]))
            entry.update(params=params, port=name, object_id=res["object_id"], slug=slug, days=f["days"],
                         approver=by_oid.get(f.get("approver"), f.get("approver")), due_on=f["due_on"],
                         escalation_workflow=started)
    else:
        res, err = port("ubos://acme/LeaveRequest/" + a.request, a.cmd)
        entry["request"] = a.request
        if err is not None:
            print("REFUSED: %s" % json.dumps(err, ensure_ascii=False)[:800])
            entry["refused"] = err.get("code")
        else:
            print("DONE: %s of %s by %s" % (a.cmd, a.request, me["name"]))
            entry["done"] = True
    log.append(entry)
    with open(os.open(log_path, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600), "w", encoding="utf-8") as fh:
        json.dump(log, fh, indent=1, ensure_ascii=False)
        fh.write("\n")
    sys.exit(1 if entry.get("refused") else 0)


if __name__ == "__main__":
    main()

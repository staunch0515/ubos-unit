#!/usr/bin/env python3
"""A Server with the `leave` Buk 2.0 and the sample organisation, for the browser checks of
the generated Web UI (PH-3 step 5, DEC-122; EXIT-3-20).

One command starts `ubos-server` in the `dev` preset — for its test clock — with
`--access policy` and the built web client (`--web clients/web/dist`), and prepares what a
person needs to use the leave system in a browser:

  1. a second administrator (maker-checker) and a principal per employee of
     `buks/leave/sample/organisation.json` with the role the policies of the Buk name
     (`leave.employee`; the HR approver `leave.hr`);
  2. the publisher and the verifier trusted; `leave-2.0.0.buk` staged, approved and merged;
  3. the departments, the employees bound to their principals, the leave years, the
     holidays, the HR approver, the opening balances and the annual grant;
  4. the read policies of the organisation (`POLICIES`): the Buk grants its ports, and an
     organisation that lets people use a generated UI also grants what the UI reads — the
     own record, the own requests and those one decides, their history, the leave types;
  5. the clock set to a working day (`--date`).

It then writes a JSON description (`--info FILE`, or standard output): the URL of the
client, the tenant, the VAE, the administrator and the sign-in name and password of every
employee, the approver ladder of each, and the process id of the Server. With `--keep` the
Server stays up until it is stopped (SIGTERM, Ctrl-C); a browser suite starts this script,
reads the description and stops the process when it is done:

    python3 verify/scenarios/web/setup.py --keep --info /tmp/web.json &

As a module, `start(args)` returns `(node, info)`; `node.stop()` stops the Server.

Usage:
  setup.py [--backend memory|postgres] [--database "host=… user=… dbname=…"] [--date 2027-03-01]
           [--web DIR] [--binary ubos-server] [--forge forge] [--work DIR] [--info FILE] [--keep]

Standard library only; the helpers are those of `verify/scenarios/server/scn_packages.py`
and the organisation is loaded as `buks/leave/demo/run.py` loads it.
"""

import argparse
import datetime
import json
import os
import signal
import subprocess
import sys
import tempfile
import time
import uuid

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(HERE)))
BUK = os.path.join(ROOT, "buks", "leave")
SAMPLE, DIST = os.path.join(BUK, "sample"), os.path.join(BUK, "dist")
sys.path.insert(0, os.path.join(ROOT, "verify", "scenarios", "server"))
import scn_packages as sp  # noqa: E402  (Node, Ubtp, the administrators)

PASSWORD = "Employee-pass-1"
YEAR = 2027
POLICY = "1eafe000-0000-4000-8000-000000000002"
CALENDAR = "1eafe000-0000-4000-8000-000000000001"

# What the organisation grants besides the ports of the Buk, so that a generated UI can
# show people their own data (Cedar; one Policy object each). Nothing here lets anybody
# write: every change still goes through a port of the Buk or an approval of the kernel.
ROLES = 'principal in UBOS::Role::"leave.employee" || principal in UBOS::Role::"leave.hr"'
READS = '[UBOS::Action::"read", UBOS::Action::"read_history"]'
POLICIES = [
    ("ui-own-record", "People read their own employee record and its history",
     'permit(principal, action in %s, resource is UBOS::Model::Employee) when { (%s) && resource has principal '
     '&& resource.principal == context.principal };' % (READS, ROLES)),
    ("ui-own-requests", "People read the leave requests they made and those they decide, with their history",
     'permit(principal, action in %s, resource is UBOS::Model::LeaveRequest) when { (%s) && ((resource has requester '
     '&& resource.requester == context.principal) || (resource has approver_principal '
     '&& resource.approver_principal == context.principal)) };' % (READS, ROLES)),
    ("ui-request-list", "People open the list of leave requests; the rows are those they may read",
     'permit(principal, action == UBOS::Action::"read", resource == UBOS::Class::"LeaveRequest") when { %s };' % ROLES),
    ("ui-reference-data", "People read the leave types and the departments",
     'permit(principal, action == UBOS::Action::"read", resource) when { (%s) && (resource in UBOS::Class::"LeaveType" '
     '|| resource in UBOS::Class::"Department") };' % ROLES),
    ("ui-steps-history", "People read the history of the approval steps they may read",
     'permit(principal, action == UBOS::Action::"read_history", resource is UBOS::Model::LeaveStep) when { %s };' % ROLES),
    ("ui-hr", "HR reads every record of the leave system with its history",
     'permit(principal in UBOS::Role::"leave.hr", action in %s, resource) when { resource in UBOS::Class::"Employee" '
     '|| resource in UBOS::Class::"LeaveRequest" || resource in UBOS::Class::"LeaveYear" '
     '|| resource in UBOS::Class::"LeavePolicy" || resource in UBOS::Class::"LeaveAction" };' % READS),
]


def oid(kind, n):
    return "1eafe000-0000-4000-8000-%s%010d" % (kind, n)


def load_json(*path):
    with open(os.path.join(*path), encoding="utf-8") as fh:
        return json.load(fh)


def must(ok, what, detail=None):
    if not ok:
        raise SystemExit("setup: %s failed: %s" % (what, json.dumps(detail, default=str)[:2000]))


def build(a):
    """The Server and Forge binaries, and the archives of the Buk."""
    target = os.path.join(ROOT, "target", "debug")
    a.binary = os.path.abspath(a.binary or os.path.join(target, "ubos-server"))
    a.forge = os.path.abspath(a.forge or os.path.join(target, "forge"))
    if not (os.path.exists(a.binary) and os.path.exists(a.forge)):
        env = dict(os.environ, CARGO_PROFILE_DEV_DEBUG=os.environ.get("CARGO_PROFILE_DEV_DEBUG", "0"))
        subprocess.run(["cargo", "build", "--quiet", "--locked", "-p", "ubos-node", "--bin", "ubos-server",
                        "-p", "ubos-forge", "--bin", "forge"], cwd=ROOT, env=env, check=True)
    need = ["leave-2.0.0.buk", "leave-2.0.0.verification.json", "publisher.json", "verifier.json"]
    if not all(os.path.exists(os.path.join(DIST, n)) for n in need):
        r = subprocess.run(["bash", os.path.join(BUK, "build.sh")], env=dict(os.environ, FORGE=a.forge),
                           capture_output=True, text=True)
        must(r.returncode == 0, "build.sh", r.stdout[-2000:] + r.stderr[-2000:])


class Node(sp.Node):
    """The Server of the scenario helpers, serving the web client."""

    def __init__(self, a, work):
        self.web = a.web
        super().__init__(a, work)


def change_set(maker, checker, cs, what):
    for who, action in ((maker, "submit"), (checker, "approve"), (maker, "merge")):
        r = who.change_set(action, cs)
        must(r["type"] == "result", "%s: %s of the change set" % (what, action), r)


def start(a):
    """Start the Server and prepare the organisation; `(node, info)`."""
    build(a)
    if a.web and not os.path.exists(os.path.join(a.web, "index.html")):
        raise SystemExit("setup: %s holds no index.html: run `npm run build` in clients/web" % a.web)
    work = a.work or tempfile.mkdtemp(prefix="leave-web-")
    os.makedirs(work, exist_ok=True)
    a.access = "policy"
    if a.web:
        # the scenario helper passes the options of `a.binary` on: the web root is one
        a.binary_args = ["--web", os.path.abspath(a.web)]
    node = start_node(a, work)
    try:
        info = prepare(a, node)
    except BaseException:
        node.stop()
        raise
    info["log"] = os.path.join(work, "server.log")
    return node, info


def start_node(a, work):
    """`sp.Node` builds the command line from `a.binary`; a wrapper script adds `--web`."""
    if not getattr(a, "binary_args", None):
        return sp.Node(a, work)
    wrapper = os.path.join(work, "ubos-server-web")
    with open(wrapper, "w") as fh:
        fh.write('#!/bin/sh\nexec "%s" "$@" %s\n' % (a.binary, " ".join('"%s"' % x for x in a.binary_args)))
    os.chmod(wrapper, 0o755)
    b = argparse.Namespace(**vars(a))
    b.binary = wrapper
    return sp.Node(b, work)


def prepare(a, node):
    org, cal = load_json(SAMPLE, "organisation.json"), load_json(SAMPLE, "calendar-2027.json")
    admin = node.sign_in(*sp.ADMIN)
    http = lambda m, p, b=None, t=admin: node.http(m, p, b, t)[:2]  # noqa: E731
    first = datetime.date(YEAR, 1, 1).isoformat() + "T00:00:00.000000Z"
    st, r = http("POST", "/api/v1/admin/clock", {"set": first, "run": True})
    must(st == 200, "the clock", r)

    # 1. principals
    _, p = http("POST", "/api/v1/identity/principals", {"kind": "human", "name": "Checker", "role": "admin"})
    http("POST", "/api/v1/identity/principals/%s/password" % p["did"],
         {"username": sp.CHECKER[0], "password": sp.CHECKER[1]})
    maker, checker = sp.Ubtp(node, admin), sp.Ubtp(node, node.sign_in(*sp.CHECKER))
    hr = org["hr_approver"]
    did, sessions = {}, {}
    for e in org["employees"]:
        role = "leave.hr" if e["id"] == hr else "leave.employee"
        st, p = http("POST", "/api/v1/identity/principals", {"kind": "human", "name": e["name"], "role": role})
        must(st == 200, "the principal of %s" % e["id"], p)
        st, r = http("POST", "/api/v1/identity/principals/%s/password" % p["did"],
                     {"username": e["id"].lower(), "password": PASSWORD})
        must(st == 200, "the password of %s" % e["id"], r)
        did[e["id"]] = p["did"]
    for who in (hr,):
        sessions[who] = sp.Ubtp(node, node.sign_in(who.lower(), PASSWORD))

    # 2. trust and installation
    for name, role in (("publisher.json", None), ("verifier.json", "verifier")):
        body = {"did": load_json(DIST, name)}
        if role:
            body["role"] = role
        st, r = http("POST", "/api/v1/admin/buks/trust", body)
        must(st == 200, "trust of %s" % name, r)
    st, r = http("POST", "/api/v1/admin/buks/install", {
        "archive": load_json(DIST, "leave-2.0.0.buk"),
        "verifications": [load_json(DIST, "leave-2.0.0.verification.json")]})
    must(st == 200 and r.get("action") == "install", "staging of leave 2.0.0", r)
    change_set(maker, checker, r["change_set"], "installation")

    # 3. the organisation
    uri = "ubos://acme/%s/%s"
    emp_oid = {e["id"]: oid("0e", int(e["id"][1:])) for e in org["employees"]}
    changes = []
    for n, d in enumerate(org["departments"], 1):
        changes.append({"op": "create", "class": "Department", "object_id": oid("0d", n), "slug": d["id"].lower(),
                        "body": {"code": d["id"], "name": d["name"], "head": uri % ("Employee", d["head"].lower()),
                                 "manager": uri % ("Employee", d["manager"].lower())}})
    for e in org["employees"]:
        changes.append({"op": "create", "class": "Employee", "object_id": emp_oid[e["id"]], "slug": e["id"].lower(),
                        "body": {"code": e["id"], "name": e["name"], "principal": did[e["id"]],
                                 "department": uri % ("Department", e["department"].lower())}})
    for y in (YEAR, YEAR + 1):
        changes.append({"op": "create", "class": "LeaveYear", "object_id": oid("00", y), "slug": str(y),
                        "body": {"year": y, "start": "%d-01-01" % y, "end": "%d-01-01" % (y + 1), "state": "open"}})
    r = maker.mutate({"commit": {"changes": changes, "message": "%s: departments, employees, leave years"
                                 % org["organisation"]}})
    must(r["type"] == "result", "the organisation", r)
    st, r = http("GET", "/api/v1/acme/BusinessCalendar/leave")
    item = r["items"][0]
    r = maker.mutate({"commit": {"changes": [{
        "op": "update", "class": "BusinessCalendar", "object_id": CALENDAR, "base": item["version_hash"],
        "body": dict(item["body"], holidays=[h["date"] for h in cal["holidays"]])}], "message": "holidays"}})
    must(r["type"] == "result", "the holidays", r)

    def port(who, target, name, params=None):
        r = sessions[who].mutate({"port": {"target": target, "name": name, "params": params or {}}})
        must(r["type"] == "result", "the port %s" % name, r)
        return r["body"]["result"]

    port(hr, POLICY, "set_hr_approver", {"employee": emp_oid[hr]})
    for t in org["leave_types"]:
        for emp, days in org["opening_balances"][t["id"]].items():
            port(hr, emp_oid[emp], "open_balance", {"leave_type": t["id"], "days": days})
    port(hr, oid("00", YEAR), "grant")

    # 4. the read policies of the organisation
    changes = [{"op": "create", "class": "Policy", "object_id": oid("ac", n), "slug": name,
                "body": {"name": name, "description": text, "source": source}}
               for n, (name, text, source) in enumerate(POLICIES, 1)]
    r = maker.mutate({"commit": {"changes": changes, "message": "read policies of the organisation"}})
    if r["type"] != "result":
        # policies on main go through a change set
        cs, branch = str(uuid.uuid4()), "feature/ui-policies"
        must(maker.mutate({"create_branch": {"name": branch}})["type"] == "result", "the policy branch", r)
        r = maker.mutate({"commit": {"changes": changes, "message": "read policies of the organisation"}}, branch)
        must(r["type"] == "result", "the policies", r)
        r = maker.mutate({"change_set": {"action": "open", "id": cs, "source": branch, "target": "main",
                                         "title": "read policies of the organisation"}})
        must(r["type"] == "result", "the change set of the policies", r)
        change_set(maker, checker, cs, "policies")

    # 5. a working day
    st, r = http("POST", "/api/v1/admin/clock", {"set": a.date + "T09:00:00.000000Z", "run": True})
    must(st == 200 and r.get("run", {}).get("quiescent"), "the clock at %s" % a.date, r)

    def ladder(emp):
        e = next(x for x in org["employees"] if x["id"] == emp)
        d = next(x for x in org["departments"] if x["id"] == e["department"])
        out = []
        for x in (e["manager"], d["head"], hr):
            if x and x != emp and x not in out:
                out.append(x)
        return out

    return {
        "url": node.base + ("/app/" if a.web else ""), "base": node.base, "tenant": node.tenant, "vae": "acme",
        "backend": a.backend, "date": a.date, "pid": node.proc.pid,
        "admin": {"username": sp.ADMIN[0], "password": sp.ADMIN[1]},
        "password": PASSWORD, "hr_approver": hr,
        "employees": [{"id": e["id"], "name": e["name"], "username": e["id"].lower(), "password": PASSWORD,
                       "principal": did[e["id"]], "object_id": emp_oid[e["id"]], "department": e["department"],
                       "approvers": ladder(e["id"])} for e in org["employees"]],
    }


def main():
    ap = argparse.ArgumentParser(description="A Server with the leave Buk 2.0 for the browser checks.")
    ap.add_argument("--backend", choices=["memory", "postgres"])
    ap.add_argument("--database", help='PostgreSQL connection string without a password')
    ap.add_argument("--date", default="%d-03-01" % YEAR, help="the day of the test clock (default 2027-03-01)")
    ap.add_argument("--web", default=os.path.join(ROOT, "clients", "web", "dist"),
                    help="the built web client (default clients/web/dist; '' serves none)")
    ap.add_argument("--binary")
    ap.add_argument("--forge")
    ap.add_argument("--work")
    ap.add_argument("--info", help="write the description to this file (default: standard output)")
    ap.add_argument("--keep", action="store_true", help="leave the Server running until SIGTERM or Ctrl-C")
    a = ap.parse_args()
    a.backend = a.backend or ("postgres" if a.database else "memory")
    if a.backend == "postgres" and not a.database:
        ap.error("--backend postgres needs --database")
    if a.backend == "memory":
        a.database = None
    node, info = start(a)
    try:
        text = json.dumps(info, indent=1) + "\n"
        if a.info:
            with open(a.info + ".tmp", "w", encoding="utf-8") as fh:
                fh.write(text)
            os.replace(a.info + ".tmp", a.info)
        else:
            sys.stdout.write(text)
            sys.stdout.flush()
        if a.keep:
            signal.signal(signal.SIGTERM, signal.default_int_handler)
            try:
                while node.proc.poll() is None:
                    time.sleep(0.5)
            except KeyboardInterrupt:
                pass
    finally:
        node.stop()


if __name__ == "__main__":
    main()

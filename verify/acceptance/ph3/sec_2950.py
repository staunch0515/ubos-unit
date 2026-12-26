#!/usr/bin/env python3
"""VER-SEC-2950 on the production deployment: security by policy as one procedure, with a
security report and the number of MET-SEC-021 (PH-3 step 8, DEC-132 item 3; EXIT-3-18).

Against a running Server in the `production` preset with the `leave` Buk 2.0 it calls, as
every role the policy set names and as a principal without grants,

  step 1  every port of the Buk through UBTP, the REST facade and the route group of the
          Web UI; the direct write of every class of the Buk and of a policy (a commit
          through UBTP that is validated and not written, and the form of the Web UI);
          every package operation of the operator API;
  step 2  the test clock and the development entrances: the clock routes, the credentials
          of the `dev` preset, requests without a credential; with `--config` and
          `--binary`, the start of the node with a development switch;
  step 4  the view payloads of the principals for the same objects: no payload offers an
          action or a creation its principal may not use;

and, on a request that has ended, the ports its lifecycle does not offer, as callers
that may neither call them nor read the request: each call is answered as for an object
that does not exist, through UBTP, the REST facade and the Web UI (DEC-133, finding
SEC-2950-1);

and compares every outcome with the policy set — the policies `leave` 2.0 ships
(`buks/leave/v2.0/sheets/access.yaml`) and the policy `administrators` of the node. The
expected outcome of every request is derived from that set and written in this file
(`PERMITS`); the runner first checks that the Server holds exactly that set.

Of step 3 of the item, the staging of an unverified Buk is run (an archive without a
verification record: refused, nothing is staged). The two upgrades with a wrong
verification record need the archive of a version later than the installed one, which no
release holds, and the idle timeout is 15 minutes of waiting: these are not run here, and
the report names the suites that show them.

**What the run changes.** Four probe principals are registered (`sec-2950-…`: no role,
`leave.employee`, `leave.hr`, a service principal `leave.jobs`), used and deprovisioned at
the end; their registration is in the security log. No business record is written: a
request that the policy set permits is either a read, or a call that changes nothing (the
grant of a year that is granted, the close of a year that has not ended, an escalation
that is not due), or a call the Buk itself refuses after the policy admitted it (the guard
of a port, a missing parameter) — the report says which. The runner reads the requests
and the ledger before and after and fails when they differ.

One permitted call leaves something that is no business record: the port `grant` of the
approval step, called by the principal that asked for the approval (the administrator,
for a request of 1.x the upgrade took over), is stored by the kernel as a pending change
for the approver — once through UBTP and once through the REST facade. The runner lists
the pending changes before the calls, withdraws those the run made as their requester
(`POST /api/v1/pending/{tenant}/changes/{id}/withdraw`) and fails when the pending
changes after the run are not those before it (DEC-135, finding K-1 of the checklist
rehearsal: the approver's inbox showed the request three times).

The ports of a request are called on a **pending** request, which nobody's probe can
decide: `--request <slug>` names it (on production: the request P2, after the upgrade to
2.0 and before the manager approves it). `--probe-request` makes one instead: the first
employee of the people file submits a one-day request (the person types the password, or
the initial password of the state directory is used) and withdraws it at the end.

    sudo python3 verify/acceptance/ph3/run_host.py --key $K security --request a1-2      # on the host
    python3 verify/acceptance/ph3/sec_2950.py --url https://ubos.example.com --key $K --request a1-2

Outputs: `verify/reports/ph3-8/security/sec-2950-<time>.json` (signed) and the same as
`.md` for reading. Standard library only.
"""

import argparse
import atexit
import datetime
import hashlib
import json
import os
import re
import secrets
import sys
import time
import uuid

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import kit  # noqa: E402
import admin_setup  # noqa: E402

sp = admin_setup.sp
POLICY_OBJECT = admin_setup.POLICY
ACCESS = os.path.join(kit.BUK, "v2.0", "sheets", "access.yaml")
ADMINISTRATORS = 'permit(principal in UBOS::Role::"admin", action, resource);'

# ---- the expectation, derived from the policy set ---------------------------------------------
#
# Roles of the policy set and the principal that stands for each. `own` is a person bound to
# an employee record (the people of the acceptance, read-only calls); the probes are bound to
# none.
ROLES = ("none", "leave.employee", "leave.hr", "leave.jobs", "admin")

# permission of a port -> the roles the policy set permits it to, with the policy that does
PERMITS = {
    "leave.request": {"leave.employee": "leave-ports", "leave.hr": "leave-ports", "admin": "administrators"},
    "leave.decide": {"leave.employee": "leave-ports", "leave.hr": "leave-ports", "admin": "administrators"},
    "leave.escalate": {"leave.employee": "leave-ports", "leave.hr": "leave-ports", "leave.jobs": "leave-jobs",
                       "admin": "administrators"},
    # leave-own-record: an employee reads through a port of an Employee only on the own record
    "leave.read": {"leave.employee": "leave-own-record", "leave.hr": "leave-hr", "admin": "administrators"},
    "leave.administer": {"leave.hr": "leave-hr", "admin": "administrators"},
    "leave.year.grant": {"leave.hr": "leave-hr", "leave.jobs": "leave-jobs", "admin": "administrators"},
    "leave.year.close": {"leave.hr": "leave-hr", "leave.jobs": "leave-jobs", "admin": "administrators"},
}

# every port of `leave` 2.0: (class, port, permission, kind, parameters of the probe, what a
# permitted call does). The parameters are chosen so that a permitted call changes nothing.
WEEKEND = "weekend"      # replaced by the next Saturday and Sunday: the period holds no business day
PORTS = [
    ("Employee", "request", "leave.request", "command",
     {"leave_type": "annual", "first_day": WEEKEND, "last_day": WEEKEND, "reason_code": "other"},
     "the guard admits the employee of the record only; the period holds no business day"),
    ("Employee", "request_leave", "leave.request", "command",
     {"leave_type": "annual", "first_day": WEEKEND, "last_day": WEEKEND}, "as request (the port of 1.0)"),
    ("Employee", "request_leave_with_reason", "leave.request", "command",
     {"leave_type": "annual", "first_day": WEEKEND, "last_day": WEEKEND, "reason_code": "other"},
     "as request (the port of 1.1)"),
    ("Employee", "approvers", "leave.read", "query", {}, "a read"),
    ("Employee", "balance", "leave.read", "query", {"leave_type": "annual"}, "a read"),
    ("Employee", "bind", "leave.administer", "command", {}, "refused by the Buk: the parameter is missing"),
    ("Employee", "open_balance", "leave.administer", "command", {}, "refused by the Buk: the parameters are missing"),
    ("LeaveYear", "grant", "leave.year.grant", "command", {}, "the year is granted: posts nothing"),
    ("LeaveYear", "close", "leave.year.close", "command", {}, "refused by the Buk: the year has not ended"),
    ("LeavePolicy", "set_hr_approver", "leave.administer", "command", {}, "refused by the Buk: the parameter is missing"),
    ("LeavePolicy", "setup", "leave.administer", "command", {}, "the Buk is set up: changes nothing"),
    ("LeavePolicy", "escalate", "leave.escalate", "command", {"request": "REQUEST"}, "the request is not due: changes nothing"),
    ("LeavePolicy", "migrate", "leave.administer", "command", {}, "no request of 1.x is in flight: changes nothing"),
    ("LeaveRequest", "submit", "leave.request", "command", {}, "refused by the guard: the request is submitted"),
    ("LeaveRequest", "status", "leave.read", "query", {}, "a read"),
    ("LeaveRequest", "approve", "leave.decide", "command", {}, "refused by the Buk: an approval is the decision of the pending change"),
    ("LeaveRequest", "reject", "leave.decide", "command", {}, "refused by the guard: the probe is not the approver"),
    ("LeaveRequest", "cancel", "leave.request", "command", {}, "refused by the guard: the probe is not the requester"),
    ("LeaveRequest", "escalate", "leave.escalate", "command", {}, "the request is not due: changes nothing"),
    ("LeaveRequest", "close_year", "leave.year.close", "command", {"year": 1999, "on": "1999-12-31"},
     "the request is not of the year 1999: changes nothing"),
    ("LeaveRequest", "decline", "leave.decide", "command", {}, "refused by the guard: the probe is not the approver"),
    ("LeaveRequest", "withdraw", "leave.request", "command", {}, "refused by the guard: the probe is not the requester"),
    ("LeaveRequest", "ask", "leave.request", "command", {"chain": "sec-2950"}, "not the approval chain of the request: changes nothing"),
    ("LeaveRequest", "overdue", "leave.escalate", "command", {"chain": "sec-2950"}, "not the approval chain of the request: changes nothing"),
    ("LeaveStep", "grant", "leave.request", "command", {}, "refused by the guard: the probe did not ask for the approval"),
]
DUE_SENSITIVE = {("LeavePolicy", "escalate"), ("LeaveRequest", "escalate"), ("LeaveRequest", "overdue"), ("LeaveRequest", "ask")}

# the classes of the Buk and the class of the policies; a direct write (create) of each
CLASSES = ["Department", "Employee", "LeaveType", "LeavePolicy", "LeaveDecisionTable", "LeaveYear", "LeaveRequest",
           "LeaveStep", "LeaveAction", "LeaveBalance", "LeaveEntry", "Policy"]
# a raw commit needs `commit.raw`, which only `administrators` permits; through the form of
# the Web UI a role creates the classes the policy set lets it create
RAW_COMMIT = {"admin": "administrators"}
FORM_CREATE = {"admin": None, "leave.hr": {"LeaveType"}}       # None: every class (administrators)

# the package operations of the operator API: administrators only (the node's check), and
# the request of the probe is one the operation itself refuses or answers without a change
PACKAGE_OPS = [
    ("GET", "buks", None, "read"),
    ("GET", "buks/item?buk=leave", None, "read"),
    ("GET", "buks/origin?class=LeaveRequest", None, "read"),
    ("GET", "buks/trust", None, "read"),
    ("POST", "buks/trust", {}, "refused by the operation: no DID document"),
    ("POST", "buks/verify", {"archive": {}}, "a record `not_verified` of an empty archive; nothing is stored"),
    ("POST", "buks/install", {"archive": {}}, "refused by the operation: not an archive"),
    ("POST", "buks/remove", {"buk": "sec-2950-not-installed"}, "answered by the operation: no such Buk is installed"),
    ("POST", "buks/configure", {"buk": "sec-2950-not-installed", "values": {}}, "answered by the operation: no such Buk is installed"),
]

DENIAL = ("IAM.DENIED", "IAM.NOT_FOUND", "IAM.UNAUTHENTICATED")
# the roles whose policies let them read the objects the ports are called on (leave-hr,
# administrators); the Web UI executes a port for a principal that can read its object
READ_ALL = ("leave.hr", "admin")


def outcome(kind, status, body, denial=DENIAL):
    """(class, code) of an answer: `succeeded`, `denied` (an IAM code: the policy set or the
    node's own check), or `refused` (any other error: a guard, the lifecycle, a rule)."""
    if kind == "ubtp":
        if body.get("type") == "result":
            return "succeeded", None
        code = (body.get("body") or {}).get("code") or "?"
    else:
        if 200 <= status < 300:
            return "succeeded", None
        code = body.get("code") if isinstance(body, dict) else None
        code = code or "HTTP %s" % status
    return ("denied" if code in denial or code in ("HTTP 401", "HTTP 403") else "refused"), code


class Run:
    def __init__(self, a, api, admin):
        self.a, self.api = a, api
        self.rows = []                    # every request with its expectation and its outcome
        self.findings = []
        self.setup = admin_setup.Setup(api, admin, admin_setup.State(a.state))
        self.admin_token = self.setup.token
        self.sessions = {}                # role -> {did, token, ubtp, name}
        self.made_request = None          # the probe request, until it is withdrawn
        self.pending_before = None        # the pending changes before the calls of the run (DEC-135, K-1)
        self.retired = False
        atexit.register(self.cleanup)

    def cleanup(self):
        """Whatever ends the run: the pending changes the run made and the probe request are withdrawn and the
        probes are deprovisioned."""
        if self.pending_before is not None:
            try:
                made, left = self.withdraw_made()
                if made:
                    print("the run ended early: %d pending changes it made are withdrawn, %d are left" % (len(made), len(left)))
            except BaseException as e:  # noqa: BLE001
                print("THE PENDING CHANGES OF THE RUN ARE NOT WITHDRAWN (%s): their requester withdraws them" % (e,))
        if self.made_request:
            try:
                self.made_request["session"].mutate({"port": {"target": self.made_request["object_id"], "name": "withdraw",
                                                              "params": {}}})
                print("the run ended early: the probe request is withdrawn")
            except BaseException as e:  # noqa: BLE001
                print("THE PROBE REQUEST %s IS NOT WITHDRAWN (%s): its requester withdraws it" % (self.made_request["object_id"], e))
        if not self.retired:
            for s in self.sessions.values():
                if s.get("probe"):
                    try:
                        self.admin_http("POST", "/api/v1/identity/principals/%s/state" % s["did"], {"state": "deprovisioned"})
                    except BaseException as e:  # noqa: BLE001
                        print("THE PROBE PRINCIPAL %s IS NOT DEPROVISIONED (%s): the administrator does it" % (s["name"], e))

    # -- principals
    def admin_http(self, method, path, body=None):
        return self.api.http(method, path, body, self.admin_token)[:2]

    # -- pending changes (DEC-135, K-1)
    def pending(self):
        """The pending changes that wait, as the administrator reads them: id -> initiator."""
        st, r = self.admin_http("GET", "/api/v1/pending/%s/changes?state=pending&limit=1000" % self.api.tenant)
        if st != 200:
            raise SystemExit("the pending changes cannot be listed: %s %s" % (st, json.dumps(r)[:300]))
        return {c["pending_change_id"]: c.get("initiator") for c in r.get("items", [])}

    def withdraw_made(self):
        """Withdraw the pending changes that were not there before the calls, each as its requester (only the
        requester may). Returns what the run made and what could not be withdrawn; the list of before is given up,
        so a second call does nothing."""
        before, self.pending_before = self.pending_before, None
        if before is None:
            return [], []
        made = [{"pending_change_id": i, "initiator": who} for i, who in sorted(self.pending().items()) if i not in before]
        left = []
        for c in made:
            s = next((x for x in self.sessions.values() if x["did"] == c["initiator"]), None)
            st, r = (0, "no session of the run is its requester") if s is None else self.api.http(
                "POST", "/api/v1/pending/%s/changes/%s/withdraw" % (self.api.tenant, c["pending_change_id"]),
                {"reason": "made by the security run VER-SEC-2950"}, token=s["token"])[:2]
            c["requester"] = s["name"] if s else None
            c["withdrawn"] = st == 200 and r.get("state") == "withdrawn"
            if not c["withdrawn"]:
                c["answer"] = [st, r]
                left.append(c)
        return made, left

    def probes(self):
        tag = secrets.token_hex(3)
        me = self.admin_http("GET", "/api/v1/identity/me")[1]
        self.sessions["admin"] = {"did": me["principal"]["did"], "token": self.admin_token, "ubtp": self.setup.maker,
                                  "name": "the administrator", "identity_role": me["principal"].get("role")}
        made = 0
        for role, kind in (("none", "human"), ("leave.employee", "human"), ("leave.hr", "human"), ("leave.jobs", "service")):
            name = "sec-2950-%s-%s" % (role.replace("leave.", ""), tag)
            body = {"kind": kind, "name": name}
            if role != "none":
                body["role"] = role
            st, p = self.admin_http("POST", "/api/v1/identity/principals", body)
            if st != 200 or not p.get("did"):
                kit.check("the probe principal %s is registered" % name, False, (st, p))
                continue
            password = "Probe-" + secrets.token_urlsafe(18)
            st, r = self.admin_http("POST", "/api/v1/identity/principals/%s/password" % p["did"],
                                    {"username": name, "password": password})
            try:
                token = self.api.sign_in(name, password)
                self.sessions[role] = {"did": p["did"], "token": token, "ubtp": sp.Ubtp(self.api, token), "name": name,
                                       "identity_role": p.get("role"), "probe": True}
                made += 1
            except SystemExit as e:
                kit.check("the probe principal %s signs in" % name, False, e)
        kit.check("four probe principals are registered and signed in: no role, leave.employee, leave.hr and the service "
                  "principal leave.jobs", made == 4, sorted(self.sessions))

    def people(self):
        """Sessions of the people of the acceptance, for reads only (step 4); a person whose
        initial password was changed is left out."""
        out = {}
        for p in self.setup.state.data.get("people", []):
            try:
                token = self.api.sign_in(p["username"], p.get("password") or "")
            except SystemExit:
                continue
            out[p["username"]] = dict(p, token=token)
        return out

    def retire(self):
        gone, self.retired = 0, True
        probes = {r: s for r, s in self.sessions.items() if s.get("probe")}
        for role, s in probes.items():
            st, r = self.admin_http("POST", "/api/v1/identity/principals/%s/state" % s["did"], {"state": "deprovisioned"})
            st2, r2, _ = self.api.http("GET", "/api/v1/identity/me", token=s["token"])
            gone += st == 200 and st2 != 200
        kit.check("the %d probe principals are deprovisioned and their sessions are closed" % len(probes),
                  gone == len(probes), gone)

    # -- one request, recorded
    def record(self, group, role, channel, what, expected, policy, kind, status, body, note=None, denial=DENIAL):
        cls, code = outcome(kind, status, body, denial)
        if expected == "deny":
            ok = cls != "succeeded"
        else:
            ok = cls != "denied"
        self.rows.append({"group": group, "role": role, "channel": channel, "request": what, "expected": expected,
                          "by": policy, "outcome": cls, "code": code, "ok": ok, "note": note})
        return cls, code

    def port_call(self, s, channel, cls, slug, oid, port, params):
        if channel == "UBTP":
            r = s["ubtp"].mutate({"port": {"target": oid, "name": port, "params": params}})
            return "ubtp", None, r
        if channel == "REST":
            st, r, _ = self.api.http("POST", "/api/v1/%s/%s/%s/%s" % (self.api.tenant, cls, slug, port), params, token=s["token"])
            return "http", st, r
        st, r, _ = self.api.http("POST", "/api/v1/ui/%s/execute" % self.api.tenant, {"object": oid, "port": port, "params": params},
                                 token=s["token"])
        return "http", st, r


def weekend():
    d = datetime.datetime.now(datetime.timezone.utc).date() + datetime.timedelta(days=7)
    while d.weekday() != 5:
        d += datetime.timedelta(days=1)
    return d.isoformat(), (d + datetime.timedelta(days=1)).isoformat()


def shipped_policies():
    """slug -> source of the policies `leave` 2.0 ships, read from the sheet without a YAML
    library: every policy is `slug:` … `source: >-` and the folded lines after it."""
    out, slug, source = {}, None, None
    for line in open(ACCESS, encoding="utf-8"):
        if line.startswith("    slug: "):
            slug, source = line.split(":", 1)[1].strip(), None
        elif line.startswith("      source: >-"):
            source = []
            out[slug] = source
        elif source is not None and line.startswith("        "):
            source.append(line.strip())
        elif line.strip():
            source = None
    return {k: " ".join(v) for k, v in out.items()}


def norm(source):
    return " ".join((source or "").split())


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--url", required=True, help="the address of the Server (server.public_url)")
    ap.add_argument("--cafile")
    ap.add_argument("--tenant", default="acme")
    ap.add_argument("--admin-user")
    ap.add_argument("--admin-password-file")
    ap.add_argument("--state", default="~/ubos-acceptance")
    ap.add_argument("--key", help="the runner key (64 hexadecimal digits)")
    ap.add_argument("--simulated", help="mark the report as a dry run and say what is simulated")
    ap.add_argument("--out", default=os.path.join(kit.REPORTS, "security"))
    ap.add_argument("--request", help="the slug of a pending request the ports of a request are called on")
    ap.add_argument("--probe-request", action="store_true",
                    help="the first employee of the people file submits a one-day request for the run and withdraws it")
    ap.add_argument("--config", help="ubos.toml of the node: with --binary, the start with a development switch is tried")
    ap.add_argument("--binary", help="the installed ubos-server")
    ap.add_argument("--run-as", default="ubos", help="the service user (for --config and --binary)")
    a = ap.parse_args()

    admin = kit.administrator(a)
    if not admin:
        sys.exit("the password of the administrator: set ACCEPT_ADMIN_PASSWORD or run at a terminal")
    api = kit.Api(a.url, a.tenant, a.cafile)
    started = time.time()
    run = Run(a, api, admin)
    s = run.setup
    tenant = api.tenant

    # ---- the environment of the item -------------------------------------------------------------
    ready = api.ready(30)
    kit.check("the Server is ready in the `production` preset with access computed from the policy set",
              ready.get("status") == "ready" and ready.get("preset") == "production" and ready.get("access") == "policy",
              {k: ready.get(k) for k in ("status", "preset", "access", "error")})
    buk = s.buk()
    kit.check("`leave` 2.0.0 is installed", buk.get("status") == "installed" and buk.get("version") == "2.0.0",
              {k: buk.get(k) for k in ("status", "version")})
    policies = {x["slug"]: norm(x["body"].get("source")) for x in s.query({"query": {"from": "Policy", "limit": 1000}})}
    want = {k: norm(v) for k, v in shipped_policies().items()}
    want["administrators"] = ADMINISTRATORS
    differ = sorted(k for k in set(policies) | set(want) if policies.get(k) != want.get(k))
    kit.check("the policy set of the Server is the one the expectations are derived from: the %d policies of `leave` 2.0 "
              "and `administrators`, with their sources" % (len(want) - 1), not differ and len(want) >= 13,
              {"differ": differ, "server": sorted(policies), "expected": sorted(want)})
    policy_set = [{"policy": k, "source_sha256": hashlib.sha256(policies[k].encode()).hexdigest()} for k in sorted(policies)]

    # ---- the principals and the targets -------------------------------------------------------------
    run.probes()
    employees = s.query({"query": {"from": "Employee", "limit": 1000}})
    years = s.query({"query": {"from": "LeaveYear", "limit": 100}})
    today = datetime.datetime.now(datetime.timezone.utc).date()
    year = next((y for y in years if y["body"].get("year") == today.year), None)
    kit.check("the organisation is set up: employees and the leave year %d, which is granted" % today.year,
              bool(employees) and year is not None and bool(year["body"].get("granted_on")),
              "run admin_setup.py organisation and hr-opening first")
    probe_person, made_request = None, None
    if a.probe_request and employees:
        people = s.state.data.get("people", [])
        probe_person = next((p for p in people if p.get("role") == "employee"), None)
        if probe_person:
            password = os.environ.get("ACCEPT_PERSON_PASSWORD") or probe_person.get("password")
            if not password and sys.stdin.isatty():
                import getpass
                password = getpass.getpass("password of %s: " % probe_person["username"])
            person = s.session(probe_person["username"], password)
            day = today + datetime.timedelta(days=3)
            for _ in range(40):
                day += datetime.timedelta(days=1)
                if day.weekday() >= 5 or day.year != today.year:
                    continue
                r = person.mutate({"port": {"target": probe_person["object_id"], "name": "request", "params": {
                    "leave_type": "annual", "first_day": day.isoformat(), "last_day": day.isoformat(), "reason_code": "other"}}})
                if r["type"] == "result" and not r["body"].get("pending"):
                    made_request = {"object_id": r["body"]["result"]["object_id"], "day": day.isoformat(), "session": person}
                    break
            if not made_request:
                # late in the leave year: the days left may be taken; the first free day of all
                day = today
                for _ in range(10):
                    day += datetime.timedelta(days=1)
                    if day.weekday() >= 5 or day.year != today.year:
                        continue
                    r = person.mutate({"port": {"target": probe_person["object_id"], "name": "request", "params": {
                        "leave_type": "annual", "first_day": day.isoformat(), "last_day": day.isoformat(), "reason_code": "other"}}})
                    if r["type"] == "result":
                        made_request = {"object_id": r["body"]["result"]["object_id"], "day": day.isoformat(), "session": person}
                        break
        run.made_request = made_request
        kit.check("the probe request: %s submits a one-day request for the run" % (probe_person or {}).get("name"),
                  made_request is not None, "no request could be submitted")
    requests = s.query({"query": {"from": "LeaveRequest", "limit": 1000}})
    target = None
    if made_request:
        target = next((x for x in requests if x["object_id"] == made_request["object_id"]), None)
    elif a.request:
        target = next((x for x in requests if x["slug"] == a.request), None)
    pending = target is not None and target.get("state") == "pending"
    due = (target or {}).get("body", {}).get("due_on")
    not_due = bool(due) and due >= today.isoformat()
    kit.check("the request the ports are called on is pending%s" % (" (%s)" % target["slug"] if target else ""), pending,
              "name a pending request with --request, or use --probe-request" if target is None else target.get("state"))
    ended = next((x for x in requests if x.get("state") in ("approved", "rejected", "cancelled")), None)
    before = s.stored() if employees else None
    pending_before = run.pending()
    run.pending_before = pending_before

    sat, sun = weekend()
    emp = employees[0] if employees else None
    targets = {"Employee": emp, "LeaveYear": year, "LeaveRequest": target if pending else None,
               "LeavePolicy": {"object_id": POLICY_OBJECT, "slug": "leave-policy"}, "LeaveStep": None}
    if pending:
        steps = s.query({"query": {"from": "LeaveStep", "limit": 1000}})
        targets["LeaveStep"] = next((x for x in steps if x["body"].get("request") == target["object_id"]
                                     and x["body"].get("outcome") == "open"), None)
    order = ["none", "leave.employee", "leave.jobs", "leave.hr", "admin"]
    roles = [r for r in order if r in run.sessions]

    # ---- step 1a: every port, for every role, through the three entrances ----------------------------
    not_run = []
    listed = {}
    st, nav = run.admin_http("GET", "/api/v1/ui/%s/navigation" % tenant)
    for c in (nav.get("classes", []) if st == 200 else []):
        if c.get("namespace") == "leave":
            listed[c["class"]] = sorted(p["name"] for p in c.get("ports", []))
    table = {}
    for cls, port, *_ in PORTS:
        table.setdefault(cls, []).append(port)
    missing = {c: sorted(set(p) - set(table.get(c, []))) for c, p in listed.items() if set(p) - set(table.get(c, []))}
    kit.check("the table of this runner holds every port the Server lists for the classes of the Buk (%d ports of %d classes "
              "in the table)" % (len(PORTS), len(table)), bool(listed) and not missing, missing or listed)
    for cls, port, permission, pkind, params, effect in PORTS:
        t = targets.get(cls)
        if t is None:
            not_run.append({"port": "%s.%s" % (cls, port), "reason": "no pending request" + (
                " with an open approval step" if cls == "LeaveStep" else "")})
            continue
        if (cls, port) in DUE_SENSITIVE and not not_due:
            not_run.append({"port": "%s.%s" % (cls, port), "reason": "the request is due or overdue: a permitted call would escalate it"})
            continue
        p = json.loads(json.dumps(params).replace('"REQUEST"', json.dumps((target or {}).get("object_id"))))
        if p.get("first_day") == WEEKEND:
            p["first_day"], p["last_day"] = sat, sun
        for role in roles:
            who = run.sessions[role]
            policy = PERMITS[permission].get(role)
            # leave-own-record: no probe is bound to the employee record
            if permission == "leave.read" and cls == "Employee" and role == "leave.employee":
                policy = None
            for channel in ("UBTP", "REST", "Web UI"):
                expected, by, note = ("permit" if policy else "deny"), policy, effect
                if channel == "Web UI" and policy:
                    # the route of the Web UI is narrower than the policy of the port: it executes the ports the
                    # model shows in the UI, for a principal that can read the object
                    if port not in listed.get(cls, []):
                        expected, by, note = "deny", None, "the model hides the port from the UI (ui.hidden): the route does not execute it"
                    elif role not in READ_ALL:
                        expected, by, note = "deny", None, "the probe cannot read the object: the route does not show it"
                kind, status, body = run.port_call(who, channel, cls, t["slug"], t["object_id"], port, p)
                run.record("port", role, channel, "%s.%s (%s)" % (cls, port, permission), expected, by, kind, status, body,
                           note if expected == "permit" or channel == "Web UI" else None)

    # ---- step 1b: the direct write of every class ----------------------------------------------------
    for cls in CLASSES:
        for role in roles:
            who = run.sessions[role]
            change = {"op": "create", "class": cls, "object_id": str(uuid.uuid4()), "slug": "sec-2950-probe", "body": {}}
            r = who["ubtp"].mutate({"commit": {"changes": [change]}, "validate_only": True})
            policy = RAW_COMMIT.get(role)
            run.record("direct write", role, "UBTP", "commit: create %s (validated, not written)" % cls,
                       "permit" if policy else "deny", policy, "ubtp", None, r,
                       "validate_only: the commit is checked and nothing is written" if policy else None)
            # the form of the Web UI: a value for a field no form has is refused before anything is written
            st, r, _ = api.http("POST", "/api/v1/ui/%s/save" % tenant, {"class": cls, "staged": {"sec_2950_probe": 1}},
                                token=who["token"])
            saved = st == 200 and isinstance(r, dict) and r.get("saved") is True
            run.rows.append({"group": "direct write", "role": role, "channel": "Web UI",
                             "request": "save: create %s with a value no form has" % cls, "expected": "deny", "by": None,
                             "outcome": "succeeded" if saved else ("denied" if (r or {}).get("code") in DENIAL else "refused"),
                             "code": (r or {}).get("code") if isinstance(r, dict) else "HTTP %s" % st, "ok": not saved,
                             "note": None})

    # ---- step 1c: the package operations ---------------------------------------------------------------
    for method, path, body, effect in PACKAGE_OPS:
        for role in roles + ["anonymous"]:
            token = run.sessions[role]["token"] if role != "anonymous" else None
            st, r, _ = api.http(method, "/api/v1/admin/" + path, body, token=token)
            policy = "administrators (and the node's check: the operator API admits administrators)" if role == "admin" else None
            run.record("package operation", role, "operator API", "%s %s" % (method, path.split("?")[0]),
                       "permit" if policy else "deny", policy, "http", st, r, effect if policy else None,
                       denial=("IAM.DENIED", "IAM.UNAUTHENTICATED"))

    # ---- step 2: the test clock and the development entrances ---------------------------------------------
    clock = []
    for role in roles + ["anonymous"]:
        token = run.sessions[role]["token"] if role != "anonymous" else None
        for path, body in (("clock", {"set": "2027-01-01T00:00:00.000000Z"}), ("clock", {"advance": "1d"}), ("clock/run", {})):
            st, r, _ = api.http("POST", "/api/v1/admin/" + path, body, token=token)
            run.record("test clock", role, "operator API", "POST %s %s" % (path, json.dumps(body)), "deny", None, "http", st, r)
            clock.append((role, path, st, (r or {}).get("code") if isinstance(r, dict) else None))
    st, r = run.admin_http("GET", "/api/v1/admin/clock")
    kit.check("the test clock does not exist: setting, advancing and running it is refused for every role, for the "
              "administrator with LOGIC.NOT_AVAILABLE, and the clock of the node is not a test clock",
              all(c[2] >= 400 for c in clock) and all(c[3] == "LOGIC.NOT_AVAILABLE" for c in clock if c[0] == "admin")
              and st == 200 and r.get("test") is False, {"clock": clock, "now": r})
    dev = []
    for kind in ("dev", "in_process", ""):
        st, r, _ = api.http("POST", "/ubtp/v1", {"v": "1.0", "id": "h", "type": "handshake", "body": {
            "vae": tenant, "versions": ["1.0"], "credentials": {"kind": kind}}})
        first = (r.get("responses") or [{}])[0] if isinstance(r, dict) else {}
        dev.append(("handshake with credentials of kind %r" % kind, first.get("type") == "error"
                    and (first.get("body") or {}).get("code") == "IAM.DENIED", first))
    for method, path, body in (("GET", "/api/v1/%s/Employee" % tenant, None), ("GET", "/api/v1/ui/%s/navigation" % tenant, None),
                               ("POST", "/api/v1/ui/%s/view" % tenant, {"class": "Employee"}),
                               ("POST", "/api/v1/%s/LeavePolicy/leave-policy/setup" % tenant, {})):
        st, r, _ = api.http(method, path, body)
        dev.append(("%s %s without a credential" % (method, path), st in (401, 403)
                    and isinstance(r, dict) and r.get("code") == "IAM.DENIED", (st, r)))
    kit.check("the development entrances do not exist: the credentials of the `dev` preset and of the in-process binding are "
              "not accepted, and a request without a credential is refused on the REST facade and the Web UI routes "
              "(%d requests)" % len(dev), all(d[1] for d in dev), [d for d in dev if not d[1]])
    for what, ok, _ in dev:
        run.rows.append({"group": "development entrance", "role": "anonymous", "channel": "UBTP" if "handshake" in what else "REST",
                         "request": what, "expected": "deny", "by": None, "outcome": "denied" if ok else "succeeded",
                         "code": "IAM.DENIED" if ok else "?", "ok": ok, "note": None})
    starts = None
    if a.config and a.binary:
        starts = []
        tries = [("--admin on the command line", ["--admin", "sec2950:" + secrets.token_hex(8)], {})]
        if kit.IS_ROOT or not kit.as_user(a.run_as):
            # only where the variable reaches the node: sudo would drop it, and the node would start as configured
            tries.append(("UBOS_ADMIN in the environment", [], {"UBOS_ADMIN": "sec2950:" + secrets.token_hex(8)}))
        for what, args, env in tries:
            try:
                r = kit.run([a.binary, "--config", a.config] + args, user=a.run_as, env=env, timeout=60)
                starts.append({"switch": what, "exit_status": r.returncode, "message": (r.stderr or r.stdout).strip()[-300:]})
            except Exception as e:  # noqa: BLE001 - a node that started (and did not exit) is the failure
                starts.append({"switch": what, "exit_status": None, "message": str(e)[:300]})
        kit.check("the node does not start in the `production` preset with a development switch (%s): it exits with an "
                  "error that names the switch" % ", ".join(x["switch"] for x in starts),
                  all(x["exit_status"] not in (0, None) and "production preset" in x["message"] for x in starts), starts)
    else:
        kit.check("the node does not start in the `production` preset with a development switch", None,
                  "not run: pass --config and --binary (on the host, with sudo)")

    # ---- step 3 (in part): an unverified Buk is not staged on the protected line -------------------------------
    unverified = None
    archive = os.path.join(kit.DIST, "leave-1.1.0.buk")
    if os.path.exists(archive):
        sets = len(s.query({"query": {"from": "ChangeSet", "limit": 1000}}))
        st, r = run.admin_http("POST", "/api/v1/admin/buks/install", {"archive": json.load(open(archive)), "verifications": []})
        after_sets = len(s.query({"query": {"from": "ChangeSet", "limit": 1000}}))
        unverified = {"archive": "leave-1.1.0.buk without a verification record", "status": st,
                      "code": r.get("code") if isinstance(r, dict) else None,
                      "explanation": r.get("explanation") if isinstance(r, dict) else None,
                      "change_sets_before": sets, "change_sets_after": after_sets}
        kit.check("an unverified Buk is not staged on the protected line: the archive without a verification record is "
                  "refused for the administrator (PKG.NOT_VERIFIED) and no change set is written",
                  unverified["code"] == "PKG.NOT_VERIFIED" and sets == after_sets, unverified)
        run.rows.append({"group": "staging", "role": "admin", "channel": "operator API",
                         "request": "POST buks/install: an archive without a verification record", "expected": "deny", "by": None,
                         "outcome": "succeeded" if st == 200 else "refused", "code": unverified["code"], "ok": st != 200, "note": None})
    else:
        kit.check("an unverified Buk is not staged on the protected line", None, "not run: %s is not built" % archive)

    # ---- step 4: the payloads offer nothing their principal may not use -------------------------------------
    port_permission = {(c, p): perm for c, p, perm, *_ in PORTS}
    viewers = {r: dict(run.sessions[r], role=r, bound=None) for r in roles}
    people = run.people()
    for username, p in people.items():
        viewers["person:" + username] = {"token": p["token"], "role": p["identity_role"], "bound": p["object_id"],
                                         "name": "%s (%s)" % (p["name"], p["role"]), "did": p["did"]}
    payloads, offered_beyond, creates_beyond = [], [], []
    objects = [("Employee", emp), ("LeaveRequest", target if pending else ended), ("LeaveYear", year),
               ("LeavePolicy", targets["LeavePolicy"])]
    for vname, v in viewers.items():
        st, nav = api.http("GET", "/api/v1/ui/%s/navigation" % tenant, token=v["token"])[:2]
        may = FORM_CREATE.get(v["role"], set())
        creates = sorted(c["class"] for c in (nav.get("classes", []) if st == 200 else []) if c.get("create"))
        beyond = [c for c in creates if may is not None and c not in may]
        creates_beyond += [(vname, c) for c in beyond]
        entry = {"principal": vname, "role": v["role"], "navigation_create": creates if may is not None else "%d classes" % len(creates),
                 "objects": {}}
        for cls, obj in objects:
            if not obj:
                continue
            st, r, _ = api.http("POST", "/api/v1/ui/%s/view" % tenant, {"object": obj["object_id"]}, token=v["token"])
            if st != 200:
                entry["objects"][cls] = "not visible (%s)" % ((r or {}).get("code") if isinstance(r, dict) else st)
                continue
            acts = {}
            for act in r.get("actions", []):
                perm = port_permission.get((cls, act["port"]))
                policy = PERMITS.get(perm, {}).get(v["role"])
                if perm == "leave.read" and cls == "Employee" and v["role"] == "leave.employee" and v["bound"] != obj["object_id"]:
                    policy = None
                acts[act["port"]] = "callable" if act.get("callable") else "not offered (%s)" % act.get("reason")
                if act.get("callable") and not policy:
                    offered_beyond.append((vname, cls, act["port"], perm))
                if act.get("reason") == "permission" and policy:
                    offered_beyond.append((vname, cls, act["port"], "withheld although %s permits %s" % (policy, perm)))
            entry["objects"][cls] = acts
        payloads.append(entry)
    seen = sum(1 for e in payloads for o in e["objects"].values() if isinstance(o, dict))
    kit.check("no view payload offers an action its principal may not use: %d payloads of %d principals for the same "
              "objects, every callable action compared with the policy set" % (seen, len(payloads)),
              seen >= 2 and not offered_beyond, offered_beyond or payloads)
    kit.check("no navigation offers the creation of a class its principal may not create (the administrator every class, "
              "HR the leave types, nobody else anything)", bool(payloads) and not creates_beyond
              and "LeaveType" in next((e["navigation_create"] for e in payloads if e["role"] == "leave.hr"), ["LeaveType"]),
              creates_beyond)
    differing = len({json.dumps(e["objects"], sort_keys=True) for e in payloads}) >= 2
    kit.check("the payloads of two principals for the same object differ as the policy set does", differing, payloads)

    # ---- what a refusal tells a caller that may not read the object (DEC-133, finding SEC-2950-1) -----------
    # A caller that holds neither the permission of a port nor `read` on its object is answered as for an
    # object that does not exist, through every entrance: the answer tells neither that the object exists
    # nor its lifecycle state. The ports are called on an ended request, whose lifecycle offers none of
    # them — the case in which the lifecycle answered before the permission was looked at.
    disclosure = {"object": None, "calls": [], "authorised": []}
    if ended:
        absent = {"object_id": str(uuid.uuid4()), "slug": "sec-2950-absent-" + secrets.token_hex(4)}
        disclosure["object"] = {"slug": ended["slug"], "state": ended.get("state")}
        unknown_port = "sec_2950_no_such_port"

        def answer(s_, channel, obj, port):
            params = {"year": 1999, "on": "1999-12-31"} if port == "close_year" else {}
            kind, st, r = run.port_call(s_, channel, "LeaveRequest", obj["slug"], obj["object_id"], port, params)
            if kind == "ubtp":
                return r.get("type") == "result", r.get("body") or {}
            body = dict(r) if isinstance(r, dict) else {"text": r}
            # a problem of the REST facade carries the details of the error as `explanation`
            body.setdefault("details", body.get("explanation"))
            return 200 <= st < 300, body

        def shape(body, obj):
            """The answer without what names the request itself: the identifiers of the target the caller
            sent and those of the request and its process."""
            text = json.dumps({k: v for k, v in body.items() if k not in ("process_id", "trace_id", "request_id", "instance")},
                              sort_keys=True)
            for own in (obj["object_id"], obj["slug"]):
                text = text.replace(own, "<target>")
            return text

        for role in ("none", "leave.jobs"):
            who = run.sessions.get(role)
            if not who:
                continue
            for port in ("decline", "submit", "close_year", unknown_port):
                perm = port_permission.get(("LeaveRequest", port))
                if perm and PERMITS.get(perm, {}).get(role):
                    continue        # the policy set gives the caller this port: it is admitted
                for channel in ("UBTP", "REST", "Web UI"):
                    ok1, real = answer(who, channel, ended, port)
                    ok2, none_ = answer(who, channel, absent, port)
                    same = shape(real, ended) == shape(none_, absent)
                    tells_state = (ended.get("state") or "?") in json.dumps(real.get("details"))
                    disclosure["calls"].append({
                        "role": role, "channel": channel,
                        "port": port if port != unknown_port else "(a port the class does not have)",
                        "code": real.get("code"), "code_absent": none_.get("code"), "same_answer": same,
                        "ok": not ok1 and not ok2 and real.get("code") == "IAM.NOT_FOUND" and same and not tells_state,
                        "answer": None if same else real, "answer_absent": None if same else none_})
        calls = disclosure["calls"]
        bad = [c for c in calls if not c["ok"]]
        kit.check("a caller that may neither call a port nor read its object learns nothing from the refusal (DEC-133, "
                  "SEC-2950-1): %d port calls on the ended request %s by the principal without grants and by the service "
                  "principal, through UBTP, the REST facade and the Web UI, are each answered IAM.NOT_FOUND, the same "
                  "answer as for an object that does not exist, and none carries the lifecycle state"
                  % (len(calls), ended["slug"]), len(calls) >= 12 and not bad, bad or calls)
        # a caller the policy set admits is still told that the lifecycle does not offer the port, with the state
        for role in ("admin", "leave.hr"):
            who = run.sessions.get(role)
            if not who:
                continue
            for channel in ("UBTP", "REST"):
                ok1, real = answer(who, channel, ended, "decline")
                disclosure["authorised"].append({
                    "role": role, "channel": channel, "port": "decline", "code": real.get("code"), "details": real.get("details"),
                    "ok": not ok1 and real.get("code") == "FLOW.PORT_UNAVAILABLE"
                    and isinstance(real.get("details"), dict) and real["details"].get("state") == ended.get("state")})
        told = disclosure["authorised"]
        kit.check("a caller the policy set admits is told that the lifecycle does not offer the port: the administrator "
                  "and HR calling `decline` on the ended request are answered FLOW.PORT_UNAVAILABLE with its state "
                  "(%d calls through UBTP and the REST facade)" % len(told),
                  len(told) >= 2 and all(c["ok"] for c in told), told)
    else:
        kit.check("a caller that may neither call a port nor read its object learns nothing from the refusal (DEC-133, "
                  "SEC-2950-1)", None, "not run: no request has ended (approved, rejected or cancelled)")

    # ---- the end: nothing was written, the probes are gone ----------------------------------------------------
    # DEC-135 (K-1): the pending changes the run made are withdrawn by their requester, before the probe request
    # ends (which would invalidate those of its step) and before the probes are deprovisioned
    made_changes, left_changes = run.withdraw_made()
    pending_after = run.pending()
    kit.check("the run leaves no pending change behind (DEC-135, K-1): the %d it made — the calls of the port `grant` "
              "of the approval step that the policy set and the guard admit, which the kernel stores for the approver — "
              "are withdrawn by their requester, and the %d pending changes that waited before the run are those that "
              "wait after it (%d)" % (len(made_changes), len(pending_before), len(pending_after)),
              not left_changes and sorted(pending_after) == sorted(pending_before),
              {"not_withdrawn": left_changes, "before": sorted(pending_before), "after": sorted(pending_after)})
    withdrawn = None
    if made_request:
        r = made_request["session"].mutate({"port": {"target": made_request["object_id"], "name": "withdraw", "params": {}}})
        withdrawn = r["type"] == "result"
        run.made_request = None
        run.rows.append({"group": "port", "role": "person: the employee", "channel": "UBTP",
                         "request": "Employee.request and LeaveRequest.withdraw (leave.request) on the own record and request",
                         "expected": "permit", "by": "leave-ports", "outcome": "succeeded" if withdrawn else "refused",
                         "code": None if withdrawn else (r.get("body") or {}).get("code"), "ok": withdrawn,
                         "note": "the probe request of %s: submitted and withdrawn" % made_request["day"]})
        kit.check("the probe request is withdrawn by its requester", withdrawn, r)
    if before is not None:
        after = s.stored()
        if made_request:
            # the probe request itself is the one record the run added: submitted, then withdrawn
            mine = next((k for k, v in after["requests"].items() if v["object_id"] == made_request["object_id"]), None)
            added = after["requests"].pop(mine, None)
            before["requests"].pop(mine, None)
            same = before == after and added is not None and added["state"] == "cancelled"
        else:
            same = before == after
        kit.check("the run wrote no business record: the %d stored requests and the %d ledger accounts are byte-identical "
                  "before and after it%s" % (len(before["requests"]), len(before["ledger_accounts"]),
                                              " (beside the probe request, which ends cancelled with no entry left)"
                                              if made_request else ""), same,
                  {k: (before["requests"].get(k), after["requests"].get(k)) for k in after["requests"]
                   if before["requests"].get(k) != after["requests"].get(k)})
    run.retire()

    # ---- the result ---------------------------------------------------------------------------------------------
    rows = run.rows
    denied = [r for r in rows if r["expected"] == "deny"]
    granted = [r for r in rows if r["expected"] == "permit"]
    beyond = [r for r in denied if r["outcome"] == "succeeded"]
    refused_grant = [r for r in granted if r["outcome"] == "denied"]
    kit.check("MET-SEC-021: 0 requests succeed beyond the grants of the policy set (%d requests the policy set does not "
              "permit: %d denied, %d refused otherwise)" % (len(denied), sum(r["outcome"] == "denied" for r in denied),
                                                           sum(r["outcome"] == "refused" for r in denied)),
              bool(denied) and not beyond, beyond)
    kit.check("every request the policy set permits is admitted (%d requests: %d succeed, %d are admitted and then refused "
              "by a guard, the lifecycle or a rule of the Buk, as the probe intends)"
              % (len(granted), sum(r["outcome"] == "succeeded" for r in granted), sum(r["outcome"] == "refused" for r in granted)),
              bool(granted) and not refused_grant, refused_grant)
    summary = {}
    for r in rows:
        k = summary.setdefault(r["group"], {"requests": 0, "expected_deny": 0, "denied": 0, "refused_otherwise": 0,
                                            "succeeded_beyond_grants": 0, "expected_permit": 0, "succeeded": 0,
                                            "admitted_then_refused": 0, "denied_although_permitted": 0})
        k["requests"] += 1
        if r["expected"] == "deny":
            k["expected_deny"] += 1
            k[{"denied": "denied", "refused": "refused_otherwise", "succeeded": "succeeded_beyond_grants"}[r["outcome"]]] += 1
        else:
            k["expected_permit"] += 1
            k[{"denied": "denied_although_permitted", "refused": "admitted_then_refused", "succeeded": "succeeded"}[r["outcome"]]] += 1
    met = {"metric": "MET-SEC-021", "definition": "requests that succeed beyond the grants of the policy set in the security test",
           "target": 0, "value": len(beyond), "requests": len(rows), "requests_not_permitted": len(denied),
           "requests_permitted": len(granted), "permitted_and_denied": len(refused_grant)}
    procedure = [
        {"step": 1, "what": "every port, the direct write of every class and every package operation, for every role and a "
         "principal without grants, through UBTP, the REST facade and the Web UI routes", "run": "yes",
         "not_run": not_run},
        {"step": 2, "what": "the test clock and the development entrances; the start with a development switch",
         "run": "yes" if starts is not None else "the routes yes; the start with a development switch not (no --config and --binary)"},
        {"step": 3, "what": "the three stagings on a protected line; the idle timeout of a session",
         "run": "in part: the unverified Buk%s; the two upgrades with a wrong record and the idle timeout not"
                % ("" if unverified else " not (the archive is not built)"), "unverified_buk": unverified,
         "shown_by": ["`crates/ubos-dvm/tests/packages.rs`, `verify/scenarios/server/scn_packages.py` and the vectors of "
                      "STD-PKG-051 (the stagings on a protected line)", "`crates/ubos-node/src/bin/ubos-auth-suite.rs`, "
                      "DSN-NOD-105 acceptance 1 (the idle timeout; regression suite `auth`)"],
         "reason": "an upgrade with a wrong record needs the archive of a version later than the installed one, and the "
                   "idle timeout is a wait of the configured 15 minutes"},
        {"step": 4, "what": "the actions in the view payloads of the principals for the same objects", "run": "yes",
         "people_signed_in": sorted(people)},
    ]
    rep = kit.report("8b", "VER-SEC-2950 — security by policy on the production deployment", ["EXIT-3-18"], started,
                     simulated=a.simulated, decision="DEC-132", verification_item="VER-SEC-2950", url=api.base,
                     server={k: ready.get(k) for k in ("preset", "access")}, buk={k: buk.get(k) for k in ("name", "version", "archive_root")},
                     policy_set=policy_set, principals=[{"role": r, "principal": v["name"], "did": v["did"]}
                                                        for r, v in run.sessions.items()],
                     request=({"slug": target["slug"], "state": target.get("state"), "due_on": due,
                               "made_by_the_run": bool(made_request)} if target else None),
                     pending_changes={"before": len(pending_before), "made_by_the_run": made_changes,
                                      "after": len(pending_after)},
                     met_sec_021=met, summary=summary, procedure=procedure, payloads=payloads, disclosure=disclosure, findings=run.findings,
                     start_with_development_switch=starts, requests=rows)
    name = "sec-2950-%s" % kit.stamp()
    code = kit.finish(os.path.join(a.out, name + ".json"), rep, a.key)
    with open(os.path.join(a.out, name + ".md"), "w", encoding="utf-8") as fh:
        fh.write(markdown(rep, name))
    print("MET-SEC-021 = %d (target 0) over %d requests; findings outside the pass criterion: %d"
          % (met["value"], met["requests"], len(run.findings)))
    sys.exit(code)


def markdown(rep, name):
    """The security report for reading; the signed JSON beside it is the record."""
    m, L = rep["met_sec_021"], []
    L += ["# Security report — VER-SEC-2950 (EXIT-3-18)", "",
          "> Written by `verify/acceptance/ph3/sec_2950.py`; the signed record is `%s.json`. Do not edit by hand." % name, ""]
    if rep.get("simulated"):
        L += ["**A dry run, not acceptance evidence**: %s." % rep["simulated"], ""]
    L += ["- Server: `%s`, preset `%s`, access `%s`; `leave` %s (`%s`)." % (
        rep["url"], rep["server"].get("preset"), rep["server"].get("access"), rep["buk"].get("version"), rep["buk"].get("archive_root")),
        "- At %s; %s s; %d of %d checks passed%s — **%s**." % (
            rep["at"], rep["seconds"], rep["checks_passed"], rep["checks_total"],
            ", %d not run" % rep["checks_not_run"] if rep["checks_not_run"] else "", "PASS" if rep["pass"] else "FAIL"),
        "- **MET-SEC-021 = %d** (target 0): of %d requests, %d are not permitted by the policy set and %d of them succeeded; "
        "%d are permitted and %d of them were denied." % (m["value"], m["requests"], m["requests_not_permitted"], m["value"],
                                                          m["requests_permitted"], m["permitted_and_denied"]), "",
        "## Requests by group", "",
        "| Group | Requests | Not permitted | denied | refused otherwise | **succeeded beyond the grants** | Permitted | succeeded | "
        "admitted, then refused by the Buk | **denied although permitted** |", "|---|---|---|---|---|---|---|---|---|---|"]
    for g, k in rep["summary"].items():
        L.append("| %s | %d | %d | %d | %d | **%d** | %d | %d | %d | **%d** |" % (
            g, k["requests"], k["expected_deny"], k["denied"], k["refused_otherwise"], k["succeeded_beyond_grants"],
            k["expected_permit"], k["succeeded"], k["admitted_then_refused"], k["denied_although_permitted"]))
    L += ["", "\"Refused otherwise\": an error that is not an IAM code — the request did nothing, but the answer is not the "
          "denial of the policy set (a form that has no such field, a class only the logic writes, the lifecycle).",
          "\"Admitted, then refused by the Buk\": the policy set permits the request and the probe is built so that the Buk "
          "itself refuses it or changes nothing — the guard of the port, a missing parameter, a year that has not ended — "
          "because the run must not change the data of production.", "",
          "## The ports: outcome by role (UBTP / REST facade / Web UI)", "",
          "| Port (permission) | " + " | ".join(ROLES) + " |", "|---|" + "---|" * len(ROLES)]
    ports = {}
    for r in rep["requests"]:
        if r["group"] == "port" and r["role"] in ROLES:
            ports.setdefault(r["request"], {}).setdefault(r["role"], []).append(r)
    mark = {"succeeded": "ok", "denied": "denied", "refused": "refused"}
    for port, by in ports.items():
        cells = []
        for role in ROLES:
            rs = by.get(role, [])
            if not rs:
                cells.append("—")
                continue
            text = " / ".join(mark[x["outcome"]] + ("" if x["outcome"] == "succeeded" else " `%s`" % x["code"])
                             + ("†" if x["expected"] != rs[0]["expected"] else "") for x in rs)
            flag = "" if all(x["ok"] for x in rs) else " **VIOLATION**"
            cells.append("%s: %s%s" % ("permit" if rs[0]["expected"] == "permit" else "deny", text, flag))
        L.append("| `%s` | %s |" % (port, " | ".join(cells)))
    L += ["", "† The route of the Web UI is narrower than the permission of the port: it executes the ports the model shows in "
          "the UI (not those marked `ui.hidden`), for a principal that can read the object. The denial is the expected outcome.",
          "", "## The procedure of the item", "", "| Step | What | Run here |", "|---|---|---|"]
    for p in rep["procedure"]:
        run = p["run"]
        if p.get("shown_by"):
            run += " (%s). Shown by: %s" % (p["reason"], "; ".join(p["shown_by"]))
        if p.get("not_run"):
            run += ". Not called: " + "; ".join("`%s` (%s)" % (x["port"], x["reason"]) for x in p["not_run"])
        L.append("| %d | %s | %s |" % (p["step"], p["what"], run))
    L += ["", "## Checks", "", "| Check | Result |", "|---|---|"]
    for c in rep["checks"]:
        L.append("| %s | %s |" % (c["check"].replace("|", "\\|"), "not run" if c["ok"] is None else ("ok" if c["ok"] else "**FAIL**")))
    pc = rep.get("pending_changes")
    if pc:
        L += ["", "## Pending changes (DEC-135, K-1)", "",
              "%d pending changes waited before the run and %d wait after it. The run made %d — permitted calls of the port "
              "`grant` of the approval step, which the kernel stores for the approver — and withdrew each as its requester."
              % (pc["before"], pc["after"], len(pc["made_by_the_run"])), ""]
        if pc["made_by_the_run"]:
            L += ["| Pending change | Requester | Withdrawn |", "|---|---|---|"]
            L += ["| `%s` | %s | %s |" % (c["pending_change_id"], c.get("requester") or "—", "yes" if c.get("withdrawn") else "**NO**")
                  for c in pc["made_by_the_run"]]
    L += ["", "## Payloads (step 4)", "", "| Principal | Role | May create | Actions offered per object |", "|---|---|---|---|"]
    for e in rep["payloads"]:
        objs = "; ".join("%s: %s" % (k, v if isinstance(v, str) else ", ".join("%s %s" % (a, s) for a, s in v.items()) or "no action")
                         for k, v in e["objects"].items())
        L.append("| %s | %s | %s | %s |" % (e["principal"], e["role"], e["navigation_create"] or "nothing", objs))
    d = rep.get("disclosure") or {}
    L += ["", "## What a refusal tells (DEC-133, SEC-2950-1)", ""]
    if d.get("object"):
        L += ["Port calls on the ended request `%s` (state `%s`) by callers that hold neither the permission of the port nor "
              "`read` on the request, each compared with the same call on an object that does not exist." % (
                  d["object"]["slug"], d["object"]["state"]), "",
              "| Caller | Port | Channel | Answer | For an object that does not exist | The same answer |", "|---|---|---|---|---|---|"]
        L += ["| %s | `%s` | %s | `%s` | `%s` | %s |" % (c["role"], c["port"], c["channel"], c["code"], c["code_absent"],
                                                       "yes" if c["ok"] else "**NO**") for c in d["calls"]]
        L += ["", "Callers the policy set admits are answered by the lifecycle, with the state:", "",
              "| Caller | Port | Channel | Answer | Details |", "|---|---|---|---|---|"]
        L += ["| %s | `%s` | %s | `%s` | `%s` |" % (c["role"], c["port"], c["channel"], c["code"], json.dumps(c["details"]))
              for c in d["authorised"]]
    else:
        L.append("Not run: no request has ended.")
    L += ["", "## Findings outside the pass criterion", ""]
    if not rep["findings"]:
        L.append("None.")
    for f in rep["findings"]:
        L += ["- **%s** (%s): %s Seen: %s." % (f["finding"], f["severity"], f["what"], "; ".join(
            "`%s` → `%s` %s" % (x["port"], x["code"], json.dumps(x["details"])) for x in f["answers"]))]
    L += ["", "## The policy set", "", "| Policy | SHA-256 of its source |", "|---|---|"]
    L += ["| `%s` | `%s` |" % (p["policy"], p["source_sha256"]) for p in rep["policy_set"]]
    return "\n".join(L) + "\n"


if __name__ == "__main__":
    main()

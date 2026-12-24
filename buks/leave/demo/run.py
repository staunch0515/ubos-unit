#!/usr/bin/env python3
"""The demonstration of the `leave` Buk (PH-2 step 22c, DEC-111; VER-SCN-2300, EXIT-2-21;
with version 2.0: PH-3 step 4, DEC-120, EXIT-3-19).

One command starts a UBOS Server, installs the Buk, replays the whole of 2027 of the
sample organisation through the API and compares every result with the expected results
of `buks/leave/sample/` (DEC-110), which were computed independently of UBOS:

  1. build the Buk with `build.sh` when `dist/` is missing or older than its sources;
  2. start `ubos-server` in the `dev` preset — for its test clock — with `--access policy`:
     the grants of every principal are computed from the policy set, and a principal
     without a grant is allowed nothing (PH-3 step 3, DEC-119); set the clock to 2027-01-01;
  3. create a second administrator (maker-checker) and a principal per employee with the
     role `leave.employee` — the HR approver with `leave.hr` — and the service principal
     of the schedules with `leave.jobs`, under the DID the schedules of leave 2.0 name:
     the roles the policies of the Buk name;
  4. trust the publisher and the verifier, then stage, approve and merge `leave-1.0.0.buk`;
  5. load the departments, the employees, the holidays and the leave years 2027 and 2028
     as the administrator, and the schedule of the grant of 2027 — a `Schedule` of the
     standard, through a change set (leave 1.x ships none; from 2.0 on the Buk ships the
     schedules of the grant and of the close of every year); name the HR approver and
     post the opening balances as HR; then show that what the policies do not grant is
     refused: an employee posting a balance, reading a colleague's balance, writing a
     balance or reading the ledger directly, using the operator routes, approving a
     change set, and a principal without a role doing anything;
  6. go through 2027 day by day: set the clock to the day with `run: true` (escalation
     timers and schedule slots fire before the answer), submit, approve, reject and
     cancel as the employees — each call as the principal of the employee who acts —
     check the code of every refusal, upgrade to 1.1 on 2027-07-01 and to 2.0 on
     2027-08-24 through the same maker-checker path, read the balances at every month
     end, close the year on 31 December;
  7. compare the request outcomes, every ledger entry and every balance with
     `expected-requests.csv`, `expected-ledger.csv` and `expected-balances.csv`;
  8. write a JSON report.

Under 1.x the approval steps are the logic's and a balance is an object the logic keeps;
the demonstration starts the escalation workflow of every request. From the upgrade to 2.0
(`upgrade20`) the requests in flight are taken over (`LeavePolicy.migrate`), a submission
is one call, an approval is the approval of the pending change the kernel holds for the
approval step of the request (`/api/v1/pending/acme/changes/{id}/approve`, as the
approver), who approved is read from the kernel's evidence, and a balance is read from
the ledger. The results are the same tables.

Everything goes over HTTP: the operator routes of the Server and UBTP over `POST /ubtp/v1`.

Usage:
  python3 buks/leave/demo/run.py [--backend memory|postgres] [--database "host=… user=… dbname=…"]
                                 [--keep] [--report out.json]
                                 [--binary ubos-server] [--forge forge] [--work DIR]

Without `--backend` the Server runs in memory (on PostgreSQL when `--database` is given).
The connection string holds no password: use `PGPASSWORD` or a trusted connection (SV-9).
`--keep` leaves the Server running after the comparison, for a look at the data, until
Ctrl-C. The exit status is 0 when every check passed and the three tables are equal.
Standard library only; the helpers are those of `verify/scenarios/server/scn_packages.py`.
"""

import argparse
import csv
import datetime
import json
import os
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import uuid

HERE = os.path.dirname(os.path.abspath(__file__))
BUK = os.path.dirname(HERE)
ROOT = os.path.dirname(os.path.dirname(BUK))
SAMPLE = os.path.join(BUK, "sample")
DIST = os.path.join(BUK, "dist")
sys.path.insert(0, os.path.join(ROOT, "verify", "scenarios", "server"))
import scn_packages as sp  # noqa: E402  (Node, Ubtp, check, the administrators)

check, CHECKS = sp.check, sp.CHECKS
DAY = datetime.timedelta(days=1)
YEAR = 2027
EMPLOYEE_PASSWORD = "Employee-pass-" + sp.secrets.token_hex(6)

# fixed objects of the Buk (buks/leave/README.md)
# the day of the upgrade to 2.0 (the sample names the day of 1.1 only): a day on which a
# request of 1.1 is in flight (R030, assigned and not decided) and after which the year
# still holds approvals in two steps, escalations, a rejection, cancellations and the close
V20_ON = "%d-08-24" % YEAR
POLICY = "1eafe000-0000-4000-8000-000000000002"
CALENDAR = "1eafe000-0000-4000-8000-000000000001"
WORKFLOW = "1eafe000-0000-4000-8000-000000000041"
TYPES = {"annual": "1eafe000-0000-4000-8000-000000000011", "sick": "1eafe000-0000-4000-8000-000000000012"}
# the slots of the two jobs (LV-13): after the opening balances, and at the end of the last day
GRANT_CRON, GRANT_AT = "5 0 1 1 *", "T00:05:00.000000Z"
CLOSE_AT = "T23:55:00.000000Z"
# What leave 2.0 ships for the jobs of a leave year (v2.0/sheets/schedules.yaml): the two
# schedules, and the DID of the service principal their firings run as, which the
# organisation registers.
JOBS_DID = "did:ubos:acme:1eafe000-0000-4000-8000-0000000000f1"
BUK_GRANT, BUK_CLOSE = "1eafe000-0000-4000-8000-000000000061", "1eafe000-0000-4000-8000-000000000062"

# the registered code of every refusal (buks/leave/README.md, "Refusals")
REFUSALS = {
    "not_self": "IAM.DENIED",
    "invalid_period": "MODEL.CONSTRAINT_VIOLATED",
    "no_business_days": "RULE.VALIDATION_FAILED",
    "insufficient_balance": "RULE.INVARIANT_VIOLATED",
    "not_pending": "FLOW.PORT_UNAVAILABLE",
    "self_approval": "FLOW.GUARD_FAILED",
    "not_current_approver": "IAM.DENIED",
    "not_cancellable": "FLOW.PORT_UNAVAILABLE",
    "not_requester": "IAM.DENIED",
    "leave_started": "FLOW.TRANSITION_NOT_ALLOWED",
}
# 2.0: who may act is a guard of the port or the approval rule of the kernel
REFUSALS_20 = dict(REFUSALS, not_self="FLOW.GUARD_FAILED", not_requester="FLOW.GUARD_FAILED",
                   not_current_approver="FLOW.GUARD_FAILED")
APPROVAL_20 = {"self_approval": "IAM.DENIED", "not_current_approver": "IAM.DENIED"}
GUARDS = {"ctx.principal == this.principal": "not_self",
          "ctx.principal != this.requester": "self_approval",
          "ctx.principal == this.approver_principal": "not_current_approver",
          "ctx.principal == this.requester": "not_requester"}
PENDING = "/api/v1/pending/acme/changes"


def oid(kind, n):
    """Object identifiers of the organisation: departments 0d, employees 0e, years 00,
    schedules 5c."""
    return "1eafe000-0000-4000-8000-%s%010d" % (kind, n)


def instant(day, at="T00:00:00.000000Z"):
    return day.isoformat() + at


def load_json(*path):
    with open(os.path.join(*path), encoding="utf-8") as fh:
        return json.load(fh)


def load_csv(name):
    with open(os.path.join(SAMPLE, name), encoding="utf-8", newline="") as fh:
        return [row for row in csv.reader(fh)]


def detail(err):
    """The message of a refusal: since BPA 1.0-rc12 the details of a failure are a map and
    the message of the `fail` statement is its member `message`."""
    d = err.get("details")
    return d.get("message", d) if isinstance(d, dict) else d


def reason_of(err, what):
    """The business name of a refusal: the first word of the message of a `fail`, the guard
    that failed (2.0), the check of the approval rule that refused (2.0), or the state of
    the request when the kernel refuses the port."""
    d = err.get("details") or err.get("explanation")      # a problem of the REST facade: explanation
    if err.get("code") == "FLOW.GUARD_FAILED" and isinstance(d, dict) and d.get("failed"):
        return GUARDS.get(d["failed"][0].get("guard"), str(d["failed"][0]))
    if err.get("code") == "IAM.DENIED" and isinstance(d, dict) and d.get("sod") == "maker_checker":
        return "self_approval"
    if err.get("code") == "IAM.DENIED" and isinstance(d, dict) and d.get("approval") == "not_eligible":
        return "not_current_approver"
    if err.get("code") == "FLOW.PORT_UNAVAILABLE":
        return "not_cancellable" if what == "cancel" else "not_pending"
    d = detail(err)
    return d.split(":")[0] if isinstance(d, str) else str(d)


class Demo:
    def __init__(self, node, backend):
        self.node, self.backend = node, backend
        self.org = load_json(SAMPLE, "organisation.json")
        self.cal = load_json(SAMPLE, "calendar-2027.json")
        self.src = load_json(SAMPLE, "requests-2027.json")
        self.expected = {n: load_csv("expected-%s.csv" % n) for n in ("requests", "ledger", "balances")}
        self.exp_req = {r[0]: dict(zip(self.expected["requests"][0], r)) for r in self.expected["requests"][1:]}
        self.emp_oid = {e["id"]: oid("0e", int(e["id"][1:])) for e in self.org["employees"]}
        self.emp_code = {v: k for k, v in self.emp_oid.items()}
        self.type_code = {v: k for k, v in TYPES.items()}
        self.sessions, self.did, self.tokens = {}, {}, {}
        self.evidence = {}        # object identifier of an approval step -> who approved it (kernel)
        self.requests = {}        # request id of the sample -> what the run saw of it
        self.by_object = {}       # object identifier of a stored request -> request id
        self.month_end = {}       # (employee, type) -> balances at the month ends
        self.timings, self.calls = {}, 0
        self.counts = {"clock_steps": 0, "timers_fired": 0, "schedule_slots": 0, "workflows_started": 0,
                       "submissions": 0, "actions": 0, "refusals_checked": 0, "kernel_approvals": 0,
                       "taken_over": 0}
        self.version = None       # the version of the sample the requests are written in (1.0, 1.1)
        self.buk = None           # the version of the Buk that is installed
        self.archives, self.records = {}, {}
        self.reassigned = self.decided_twice = False

    # ---- the API ------------------------------------------------------------------------
    def http(self, method, path, body=None, token=None):
        self.calls += 1
        return self.node.http(method, path, body, token)[:2]

    def admin_api(self, method, path, body=None):
        return self.http(method, "/api/v1/admin/" + path, body, self.admin)

    def port(self, who, target, name, params=None):
        """Call a port as the principal of a session; (result, None) or (None, error body)."""
        self.calls += 1
        r = self.sessions[who].mutate({"port": {"target": target, "name": name, "params": params or {}}})
        if r["type"] == "result":
            return r["body"]["result"], None
        return None, r["body"]

    def query(self, body):
        self.calls += 1
        r = self.sessions["admin"].send("query", dict(body, branch="main"))
        if r["type"] != "result":
            raise SystemExit("query %s: %s" % (json.dumps(body), json.dumps(r["body"])))
        return r["body"]["items"]

    def clock(self, to):
        """Set the test clock and run the work that is due at it (IF-NOD-069)."""
        st, r = self.admin_api("POST", "clock", {"set": to, "run": True})
        run = r.get("run", {}) if st == 200 else {}
        if st != 200 or r.get("now") != to or not run.get("quiescent") or run["timers"]["failed"]:
            # what did not run: the jobs that are not done, each with its state and last error
            jobs = []
            for state in ("queued", "running", "dead"):
                js, jr = self.admin_api("GET", "jobs?state=%s" % state)
                for j in (jr.get("items", []) if js == 200 else []):
                    jobs.append({k: j.get(k) for k in ("job_id", "kind", "state", "attempts", "error",
                                                       "payload", "worker") if j.get(k) is not None})
            check("the clock is set to %s and its due work has run" % to, False,
                  {"status": st, "response": r, "jobs_not_done": jobs})
            raise SystemExit(1)
        self.counts["clock_steps"] += 1
        self.counts["timers_fired"] += run["timers"]["fired"]
        self.counts["schedule_slots"] += r["schedules_fired"] + run["schedules_fired"]
        return r

    def timed(self, name, fn):
        t = time.time()
        out = fn()
        self.timings[name] = round(time.time() - t, 3)
        return out

    # ---- 2, 3: the clock, the administrators and the employees ---------------------------
    def principals(self):
        node = self.node
        self.admin = node.sign_in(*sp.ADMIN)
        st, r = self.admin_api("POST", "clock", {"set": instant(datetime.date(YEAR, 1, 1)), "run": True})
        check("the test clock is set to 1 January %d before any data" % YEAR,
              st == 200 and r["test"] is True and r["now"] == instant(datetime.date(YEAR, 1, 1)), (st, r))
        ident = lambda m, p, b=None: self.http(m, "/api/v1/identity/" + p, b, self.admin)  # noqa: E731
        _, p = ident("POST", "principals", {"kind": "human", "name": "Checker", "role": "admin"})
        ident("POST", "principals/%s/password" % p["did"], {"username": sp.CHECKER[0], "password": sp.CHECKER[1]})
        self.sessions["admin"] = sp.Ubtp(node, self.admin)
        self.sessions["checker"] = sp.Ubtp(node, node.sign_in(*sp.CHECKER))
        made = 0
        self.hr = self.org["hr_approver"]
        for e in self.org["employees"]:
            # the roles the policies of the Buk name (sheets/access.yaml)
            role = "leave.hr" if e["id"] == self.hr else "leave.employee"
            st, p = ident("POST", "principals", {"kind": "human", "name": e["name"], "role": role})
            st2, _ = ident("POST", "principals/%s/password" % p.get("did"),
                           {"username": e["id"].lower(), "password": EMPLOYEE_PASSWORD})
            if st == 200 and st2 == 200:
                made += 1
                self.did[e["id"]] = p["did"]
                self.tokens[e["id"]] = node.sign_in(e["id"].lower(), EMPLOYEE_PASSWORD)
                self.sessions[e["id"]] = sp.Ubtp(node, self.tokens[e["id"]])
        check("a principal and a session per employee (%d), the HR approver %s among them"
              % (len(self.org["employees"]), self.org["hr_approver"]),
              made == len(self.org["employees"]) and self.org["hr_approver"] in self.sessions
              and all(self.sessions[e].principal == d for e, d in self.did.items()), made)
        st, r = self.http("POST", "/api/v1/identity/principals",
                          {"did": JOBS_DID, "kind": "service", "name": "leave-jobs", "role": "leave.jobs"}, self.admin)
        check("the service principal of the leave jobs is registered under the DID the schedules of the Buk name",
              st == 200 and r.get("did") == JOBS_DID and r.get("role") == "leave.jobs", (st, r))
        self.jobs_did = JOBS_DID
        st, r = self.http("POST", "/api/v1/identity/principals",
                          {"did": JOBS_DID.replace(":acme:", ":elsewhere:"), "kind": "service", "name": "elsewhere"},
                          self.admin)
        check("a DID that is not one of this VAE or of the directory is not registered",
              st == 422 and r.get("code") == "MODEL.INVALID_VALUE", (st, r))
        # a principal who signs in and has no role: no policy grants it anything
        _, p = ident("POST", "principals", {"kind": "human", "name": "Guest"})
        ident("POST", "principals/%s/password" % p["did"], {"username": "guest", "password": EMPLOYEE_PASSWORD})
        self.guest_token = node.sign_in("guest", EMPLOYEE_PASSWORD)
        self.sessions["guest"] = sp.Ubtp(node, self.guest_token)
        st, r = self.http("GET", "/readyz")
        check("the Server computes grants from the policy set (readiness: access policy)",
              st == 200 and r.get("access") == "policy", (st, r))

    # ---- 4: trust, verification, installation -------------------------------------------
    def change_set(self, cs, what):
        maker, checker = self.sessions["admin"], self.sessions["checker"]
        r = maker.change_set("submit", cs)
        check("%s: the maker submits the change set" % what, r["type"] == "result", r)
        r = maker.change_set("approve", cs)
        check("%s: the maker does not approve it (SV-7)" % what,
              r["type"] == "error" and r["body"]["code"] == "IAM.DENIED", r)
        r = checker.change_set("approve", cs)
        check("%s: the second administrator approves" % what, r["type"] == "result", r)
        r = maker.change_set("merge", cs)
        check("%s: the merge takes effect" % what, r["type"] == "result", r)
        self.calls += 4

    def install(self):
        publisher, verifier = load_json(DIST, "publisher.json"), load_json(DIST, "verifier.json")
        for v in ("1.0.0", "1.1.0", "2.0.0"):
            self.archives[v] = load_json(DIST, "leave-%s.buk" % v)
        self.records["1.0.0"] = load_json(DIST, "leave-1.0.0.verification.json")
        self.records["1.1.0"] = load_json(DIST, "leave-1.1.0.upgrade.verification.json")
        self.records["2.0.0"] = load_json(DIST, "leave-2.0.0.upgrade.verification.json")
        st, r = self.admin_api("POST", "buks/install", {"archive": self.archives["1.0.0"],
                                                        "verifications": [self.records["1.0.0"]]})
        check("before the trust the archive is refused: its publisher is unknown",
              st == 422 and r["code"] == "PKG.SIGNATURE_INVALID", (st, r))
        st, r = self.admin_api("POST", "buks/trust", {"did": publisher})
        check("the publisher %s is trusted" % publisher["id"], st == 200 and r["role"] == "publisher", (st, r))
        st, r = self.admin_api("POST", "buks/trust", {"did": verifier, "role": "verifier"})
        check("the verifier %s is trusted" % verifier["id"], st == 200 and r["role"] == "verifier", (st, r))
        rec = self.records["1.0.0"]
        check("the verification record of 1.0.0 names the archive and passed its 10 checks",
              rec["status"] == "verified" and rec["archive_root"] == self.archives["1.0.0"]["root"]
              and len(rec["checks"]) == 10 and all(c["result"] == "pass" for c in rec["checks"]), rec)
        st, r = self.admin_api("POST", "buks/install", {"archive": self.archives["1.0.0"], "verifications": [rec]})
        plan = r.get("plan", {}).get("categories", {})
        check("the installation of leave 1.0.0 is staged: 10 classes, the logic, 6 seed objects, 8 configuration "
              "objects (the lifecycle, the workflow and the 6 access policies)",
              st == 200 and r["action"] == "install" and r["version"] == "1.0.0" and plan["classes"]["add"] == 10
              and plan["logic"]["add"] == 1 and plan["seeds"]["add"] == 6 and plan["other"]["add"] == 8, (st, r))
        self.change_set(r["change_set"], "installation")
        self.installed("1.0.0", ["install"], verifier["id"])

    def installed(self, version, history, verified_by):
        st, r = self.admin_api("GET", "buks/item?buk=leave")
        check("leave %s is installed, verified by %s" % (version, verified_by),
              st == 200 and r["status"] == "installed" and r["version"] == version
              and r["archive_root"] == self.archives[version]["root"]
              and r["verification"]["verified_by"] == verified_by
              and [h["action"] for h in r["history"]] == history, (st, r))
        self.buk = version[:3]
        # 2.0 changes how the Buk is built, not the requirements: the sample knows 1.0 and 1.1
        self.version = min(self.buk, "1.1")

    # ---- 5: the organisation ------------------------------------------------------------
    def commit(self, changes, message):
        self.calls += 1
        r = self.sessions["admin"].mutate({"commit": {"changes": changes, "message": message}})
        return r["type"] == "result", r

    def organisation(self):
        org, uri = self.org, "ubos://acme/%s/%s"
        changes = []
        for n, d in enumerate(org["departments"], 1):
            changes.append({"op": "create", "class": "Department", "object_id": oid("0d", n), "slug": d["id"].lower(),
                            "body": {"code": d["id"], "name": d["name"], "head": uri % ("Employee", d["head"].lower()),
                                     "manager": uri % ("Employee", d["manager"].lower())}})
        for e in org["employees"]:
            changes.append({"op": "create", "class": "Employee", "object_id": self.emp_oid[e["id"]],
                            "slug": e["id"].lower(),
                            "body": {"code": e["id"], "name": e["name"], "principal": self.did[e["id"]],
                                     "department": uri % ("Department", e["department"].lower())}})
        for y in (YEAR, YEAR + 1):
            changes.append({"op": "create", "class": "LeaveYear", "object_id": oid("00", y), "slug": str(y),
                            "body": {"year": y, "start": "%d-01-01" % y, "end": "%d-01-01" % (y + 1), "state": "open"}})
        ok, r = self.commit(changes, "Harbor Lane Studio: departments, employees, leave years")
        check("%d departments, %d employees and the leave years %d and %d are committed"
              % (len(org["departments"]), len(org["employees"]), YEAR, YEAR + 1), ok, r)

        st, r = self.http("GET", "/api/v1/acme/BusinessCalendar/leave", token=self.admin)
        item = r["items"][0]
        holidays = [h["date"] for h in self.cal["holidays"]]
        ok, r = self.commit([{"op": "update", "class": "BusinessCalendar", "object_id": CALENDAR,
                              "base": item["version_hash"], "body": dict(item["body"], holidays=holidays)}],
                            "the holidays of %d" % YEAR)
        check("the %d holidays of %d are in the calendar of the Buk" % (len(holidays), YEAR), ok, r)

        hr = org["hr_approver"]
        head = org["departments"][0]["head"]
        r, e = self.port(hr, POLICY, "set_hr_approver", {"employee": self.emp_oid[head]})
        check("a department head is refused as the HR approver (hr_approver_is_head)",
              e is not None and e["code"] == "RULE.VALIDATION_FAILED"
              and str(detail(e)).startswith("hr_approver_is_head"), (r, e))
        r, e = self.port(hr, POLICY, "set_hr_approver", {"employee": self.emp_oid[hr]})
        check("the HR approver is %s, named by HR (role leave.hr)" % hr, r == self.emp_oid[hr], (r, e))
        ladders = {}
        for emp in self.emp_oid:
            r, e = self.port(emp, uri % ("Employee", emp.lower()), "approvers")
            ladders[emp] = [self.emp_code.get(x, x) for x in (r or [])]
        want = {e["id"]: self.ladder(e["id"]) for e in org["employees"]}
        check("the approver ladder of every employee follows the organisation", ladders == want, ladders)

        # leave 1.x ships no schedule (LV-13): the organisation writes the schedule of the
        # grant of its first year, a Schedule of the standard (STD-TXN-095). From 2.0 on the
        # Buk ships the schedules of the grant and of the close, for every year.
        self.year_schedule()
        st, r = self.admin_api("POST", "clock/run", {})
        check("the first evaluation of the schedule sets its cursor and fires nothing (SV-5)",
              st == 200 and r["run"]["schedules_fired"] == 0 and r["run"]["quiescent"], (st, r))

        opened = 0
        for t in org["leave_types"]:
            for emp, days in org["opening_balances"][t["id"]].items():
                r, e = self.port(hr, self.emp_oid[emp], "open_balance", {"leave_type": t["id"], "days": days})
                opened += e is None
        check("the opening balances of 1 January are posted by HR (%d accounts)" % opened,
              opened == len(self.emp_oid) * len(TYPES), opened)
        r, e = self.port(hr, self.emp_oid[head], "open_balance", {"leave_type": "annual", "days": 1})
        check("an opening balance is posted once (already_opened)",
              e is not None and e["code"] == "TXN.ALREADY_EXISTS", (r, e))

        # the annual grant: the slot of its schedule
        day = datetime.date(YEAR, 1, 1)
        r = self.clock(instant(day, GRANT_AT))
        job = self.job(oid("5c", 1), instant(day, GRANT_AT))
        n = len(self.emp_oid) * len(TYPES)
        check("the grant job of %d ran at its slot and posted %d grants" % (YEAR, n),
              job is not None and job["state"] == "done" and job["result"]["result"] == n, (r, job))

    # ---- 5b: what the policy set does not grant is refused (PH-3 step 3) ------------------
    def refusals(self):
        """Requests beyond the policies of the Buk (sheets/access.yaml) and of the VAE. A
        principal who may not read an object learns nothing of it: the refusal of a port on
        it is IAM.NOT_FOUND (DSN-DVM-804), otherwise IAM.DENIED."""
        staff = [e["id"] for e in self.org["employees"]
                 if e["id"] != self.hr and all(e["id"] not in (d["head"], d["manager"]) for d in self.org["departments"])]
        a, b = staff[0], staff[1]
        refused = lambda e, codes=("IAM.DENIED", "IAM.NOT_FOUND"): e is not None and e["code"] in codes  # noqa: E731
        r, e = self.port(a, self.emp_oid[a], "balance", {"leave_type": "annual"})
        check("%s reads the own balance (policy leave-own-record)" % a, e is None and r["fields"]["employee_code"] == a, (r, e))
        r, e = self.port(a, self.emp_oid[b], "balance", {"leave_type": "annual"})
        check("%s reading the balance of %s is refused" % (a, b), r is None and refused(e), (r, e))
        r, e = self.port(a, self.emp_oid[b], "approvers")
        check("%s reading the approver ladder of %s is refused" % (a, b), r is None and refused(e), (r, e))
        r, e = self.port(a, self.emp_oid[a], "open_balance", {"leave_type": "annual", "days": 30})
        check("%s posting an opening balance for themselves is refused (leave.administer is HR's)" % a,
              r is None and refused(e), (r, e))
        r, e = self.port(a, POLICY, "set_hr_approver", {"employee": self.emp_oid[a]})
        check("%s naming themselves HR approver is refused (finding DM-7)" % a, r is None and refused(e), (r, e))
        r, e = self.port(a, oid("00", YEAR), "grant")
        check("%s posting the annual grant is refused" % a, r is None and refused(e), (r, e))
        # the writes of the ports are not the caller's own: nothing is written directly
        bal = [x for x in self.query({"query": {"from": "LeaveBalance", "limit": 1000}})
               if x["body"]["employee"] == self.emp_oid[a] and x["body"]["leave_type_code"] == "annual"][0]
        change = [{"op": "update", "class": "LeaveBalance", "object_id": bal["object_id"], "base": bal["version_hash"],
                   "body": dict(bal["body"], balance=99)}]
        for who in (a, self.hr):
            self.calls += 1
            r = self.sessions[who].mutate({"commit": {"changes": change, "message": "more days"}})
            check("%s writing a balance directly is refused: balances change through the ports only (finding LV-12)" % who,
                  r["type"] == "error" and r["body"]["code"] == "IAM.DENIED", r)
        self.calls += 3
        r = self.sessions[a].send("query", {"query": {"from": "LeaveBalance", "limit": 1000}, "branch": "main"})
        check("%s listing the balances directly sees none" % a,
              r["type"] == "error" or r["body"]["items"] == [], r)
        r = self.sessions[a].send("query", {"read": "ubos://acme/Employee/" + b.lower(), "branch": "main"})
        check("%s reading the record of %s directly is refused" % (a, b),
              r["type"] == "error" and r["body"]["code"] == "IAM.NOT_FOUND", r)
        r = self.sessions[a].send("query", {"ledger": {"class": "LeaveEntry", "ledger_key": {"leave_type": "annual", "account": b}},
                                            "branch": "main"})
        check("%s reading the ledger account of %s directly is refused" % (a, b),
              r["type"] == "error" or r["body"]["items"] == [], r)
        # the operator routes and the change sets
        st, r = self.http("POST", "/api/v1/admin/buks/install", {"archive": self.archives["1.1.0"]},
                          self.node.sign_in(a.lower(), EMPLOYEE_PASSWORD))
        check("%s staging a Buk on the operator route is refused" % a, st == 403 and r["code"] == "IAM.DENIED", (st, r))
        self.calls += 2
        r = self.sessions[a].mutate({"buk_install": {"archive": self.archives["1.1.0"], "change_set": str(uuid.uuid4()),
                                                     "verifications": [self.records["1.1.0"]]}})
        check("%s staging the upgrade over UBTP is refused: no policy grants buk.upgrade (finding PK-12)" % a,
              r["type"] == "error" and r["body"]["code"] == "IAM.DENIED", r)
        r = self.sessions[a].mutate({"create_branch": {"name": "feature/mine"}})
        check("%s creating a branch is refused" % a, r["type"] == "error" and r["body"]["code"] == "IAM.DENIED", r)
        # a principal without a role
        g = self.sessions["guest"]
        self.calls += 3
        r = g.mutate({"port": {"target": self.emp_oid[a], "name": "request_leave",
                               "params": {"leave_type": "annual", "first_day": "%d-03-01" % YEAR, "last_day": "%d-03-02" % YEAR}}})
        check("a principal without a role is refused a port", r["type"] == "error"
              and r["body"]["code"] in ("IAM.DENIED", "IAM.NOT_FOUND"), r)
        r = g.send("query", {"query": {"from": "Employee", "limit": 1000}, "branch": "main"})
        check("a principal without a role sees no object", r["type"] == "error" or r["body"]["items"] == [], r)
        r = g.mutate({"commit": {"changes": change, "message": "more days"}})
        check("a principal without a role writes nothing", r["type"] == "error" and r["body"]["code"] == "IAM.DENIED", r)

    def ladder(self, emp):
        e = next(x for x in self.org["employees"] if x["id"] == emp)
        d = next(x for x in self.org["departments"] if x["id"] == e["department"])
        out = []
        for a in (e["manager"], d["head"], self.org["hr_approver"]):
            if a and a != emp and a not in out:
                out.append(a)
        return out

    def year_schedule(self):
        """The organisation's own schedule of the grant of the first year: configuration,
        written on a branch and merged into main by an approved change set (STD-VER-012)."""
        name, branch, cs = "leave-grant-%d" % YEAR, "feature/leave-schedule", oid("c5", 1)
        schedule = {"op": "create", "class": "Schedule", "object_id": oid("5c", 1), "slug": name, "body": {
            "name": name, "rule": {"cron": GRANT_CRON}, "time_zone": "UTC", "run_as": self.jobs_did,
            "target": {"kind": "port", "port": "grant", "target": "ubos://acme/LeaveYear/%d" % YEAR, "params": {}}}}
        admin = self.sessions["admin"]
        self.calls += 3
        steps = [admin.mutate({"create_branch": {"name": branch}}),
                 admin.mutate({"commit": {"changes": [schedule], "message": "the grant of %d" % YEAR}}, branch=branch),
                 admin.mutate({"change_set": {"action": "open", "id": cs, "source": branch, "target": "main",
                                              "title": "the schedule of the grant of %d" % YEAR}})]
        check("the schedule %s is written on a branch and a change set opened for it" % name,
              all(x["type"] == "result" for x in steps), steps)
        self.change_set(cs, "the schedule of the grant")

    def job(self, schedule, slot):
        st, r = self.admin_api("GET", "jobs?kind=schedule")
        for j in r.get("items", []):
            if j["payload"]["schedule"] == schedule and j["payload"]["slot"] == slot:
                return j
        return None

    # ---- 6: the year --------------------------------------------------------------------
    def stored(self):
        """What the store holds of the requests and of the balances, and the entries of the
        leave ledger. A list gives the bodies in the current schema version (STD-CLS-061
        since BPA 1.0-rc12), so every request is read in schema version 1, the version it
        was written in: that read applies no lens and gives the stored body with the hash
        of the stored version."""
        canon = lambda v: json.dumps(v, sort_keys=True, separators=(",", ":"), ensure_ascii=False)  # noqa: E731
        listed = lambda cls: {x["object_id"]: (x["version_hash"], canon(x["body"]))  # noqa: E731
                              for x in self.query({"query": {"from": cls, "limit": 1000}})}
        requests = {}
        for r in self.query({"query": {"from": "LeaveRequest", "limit": 1000}}):
            x = self.query({"read": "ubos://acme/LeaveRequest/" + r["slug"], "schema_version": 1})[0]
            requests[r["object_id"]] = (x["version_hash"], x.get("schema_version"), canon(x["body"]))
        entries = {}
        for t in TYPES:
            for acc in list(self.emp_oid) + ["leave-type"]:
                rows = self.query({"ledger": {"class": "LeaveEntry", "ledger_key": {"leave_type": t, "account": acc}}})
                entries["%s/%s" % (acc, t)] = canon(rows)
        return {"requests": requests, "balances": listed("LeaveBalance"), "entries": entries}

    def upgrade(self):
        v10, v11 = self.archives["1.0.0"], self.archives["1.1.0"]
        before = self.stored()
        st, r = self.admin_api("POST", "buks/verify", {"archive": v11, "previous": v10})
        rec = r.get("record", {})
        check("the node verifies 1.1.0 as the upgrade of 1.0.0 with its own key",
              st == 200 and rec.get("status") == "verified" and rec["verified_by"] == r["verifier"]["id"], (st, r))
        self.records["1.1.0 (node)"] = rec
        st, r = self.admin_api("POST", "buks/install", {"archive": v11, "verifications": [self.records["1.1.0"]]})
        plan = r.get("plan", {})
        changed = sorted(c.get("class") for c in plan.get("class_changes", []))
        lenses = [c.get("lens") for c in plan.get("class_changes", []) if c.get("lens")]
        check("the upgrade to 1.1.0 is staged: Employee and LeaveRequest change, one lens",
              st == 200 and r["action"] == "upgrade" and plan.get("from_version") == "1.0.0"
              and changed == ["Employee", "LeaveRequest"] and len(lenses) == 1, (st, r))
        self.change_set(r["change_set"], "upgrade")
        self.installed("1.1.0", ["install", "upgrade"], self.records["1.1.0"]["verified_by"])
        # SCN-608 postconditions 1 and 2 (finding AC-1 of step 23): the upgrade rewrote nothing
        after = self.stored()
        written = {s["object_id"]: s["id"] for s in self.requests.values() if s.get("object_id")}
        same = [i for o, i in written.items() if o in before["requests"] and before["requests"][o] == after["requests"].get(o)]
        bare = [i for o, i in written.items()
                if '"reason_code"' not in after["requests"].get(o, ("", 1, '"reason_code"'))[2]
                and after["requests"].get(o, ("", 0, ""))[1] == 1]
        self.counts["stored_unchanged"] = len(same)
        check("the stored content of the %d requests written under 1.0 (of R001 … R020) is byte-identical after the "
              "upgrade: read in schema version 1, the same body and version hash, no reason_code stored "
              "(SCN-608 postcondition 1)"
              % len(written),
              len(written) == len(before["requests"]) == len(after["requests"]) and len(written) >= 14
              and sorted(same) == sorted(written.values()) == sorted(bare),
              (sorted(set(written.values()) - set(same)), len(before["requests"]), len(after["requests"])))
        moved = [k for k in before["entries"] if before["entries"][k] != after["entries"].get(k)]
        check("all balances are equal before and after the upgrade: the %d balance objects and the entries of the "
              "%d ledger accounts (SCN-608 postcondition 2)" % (len(before["balances"]), len(before["entries"])),
              len(before["balances"]) == 24 and before["balances"] == after["balances"]
              and before["entries"] == after["entries"] and not moved,
              (moved, [o for o in before["balances"] if before["balances"][o] != after["balances"].get(o)]))
        # SV-1: a request written under 1.0 is read in the current schema version
        first = next(s for s in self.requests.values() if s.get("slug"))
        st, r = self.http("GET", "/api/v1/acme/LeaveRequest/" + first["slug"], token=self.admin)
        body = r["items"][0]["body"] if st == 200 else {}
        check("%s, written under 1.0, reads reason_code none through the lens (SV-1, FR-LEAVE-051)" % first["id"],
              body.get("reason_code") == "none" and r["items"][0].get("schema_version") == 2, (st, r))
        item = self.query({"read": "ubos://acme/LeaveRequest/" + first["slug"]})[0]
        check("and the same over UBTP, in schema version 2",
              item["body"].get("reason_code") == "none" and item.get("schema_version") == 2, item)

    def upgrade20(self):
        """1.1 → 2.0 on a VAE with data (PH-3 step 4, DEC-120): the upgrade rewrites nothing;
        the port migrate of the leave policy then takes the requests of 1.x over."""
        v20 = self.archives["2.0.0"]
        before = self.stored()
        state = {}
        for o, i in self.by_object.items():
            st, r = self.http("GET", "/api/v1/acme/LeaveRequest/" + self.requests[i]["slug"], token=self.admin)
            state[o] = r["items"][0].get("state") if st == 200 and r.get("items") else None
        pending = sorted(self.by_object[o] for o, x in state.items() if x == "pending")
        live = sorted(self.by_object[o] for o, x in state.items() if x in ("pending", "approved"))
        st, r = self.admin_api("POST", "buks/install", {"archive": v20, "verifications": [self.records["2.0.0"]]})
        plan = r.get("plan", {})
        changed = sorted(c.get("class") for c in plan.get("class_changes", []))
        lenses = [c.get("lens") for c in plan.get("class_changes", []) if c.get("lens")]
        cats = plan.get("categories", {})
        check("the upgrade to 2.0.0 is staged: the class LeaveStep is added, Employee, LeavePolicy and LeaveRequest "
              "change (new ports and fields; no port of 1.x changes but for the mark that keeps the internal ones "
              "out of user interfaces), one lens, 9 new configuration objects (the approval sheet, two workflows, "
              "six policies — one for the approvals, five for what people read and for the leave types HR keeps) "
              "and the 2 schedules of the leave year (the grant and the close)",
              st == 200 and r["action"] == "upgrade" and plan.get("from_version") == "1.1.0"
              and changed == ["Employee", "LeavePolicy", "LeaveRequest"] and len(lenses) == 1
              and cats.get("classes", {}).get("add") == 1 and cats.get("other", {}).get("add") == 9
              and cats.get("schedules", {}).get("add") == 2, (st, r))
        self.change_set(r["change_set"], "upgrade to 2.0")
        self.installed("2.0.0", ["install", "upgrade", "upgrade"], self.records["2.0.0"]["verified_by"])
        after = self.stored()
        check("the upgrade to 2.0 rewrote nothing: the %d stored requests, the %d balance objects of 1.x and the "
              "entries of the %d ledger accounts are equal before and after it"
              % (len(before["requests"]), len(before["balances"]), len(before["entries"])),
              before == after and len(before["requests"]) == len(self.by_object), None)
        # the requests of 1.x that are not ended are taken over, by the administrator: who
        # asks for an approval does not give it, and the administrator is no approver
        self.calls += 2
        admin = self.sessions["admin"]
        r = admin.mutate({"port": {"target": POLICY, "name": "migrate", "params": {}}})
        taken = r["body"].get("result") if r["type"] == "result" else None
        check("the port migrate takes over the requests in flight: %d pending (%s), %d not ended"
              % (len(pending), " ".join(pending) or "none", len(live)), taken == len(pending) and len(pending) >= 1, r)
        self.counts["taken_over"] = taken or 0
        r = admin.mutate({"port": {"target": POLICY, "name": "migrate", "params": {}}})
        check("called again it changes nothing", r["type"] == "result" and r["body"].get("result") == 0, r)
        moved = self.stored()
        ended = [o for o in before["requests"] if self.by_object[o] not in live]
        check("data and balances are intact: the %d ended requests are stored as before, and so is every ledger "
              "entry; the %d live ones were written once, with their requester"
              % (len(ended), len(live)),
              all(before["requests"][o] == moved["requests"].get(o) for o in ended)
              and before["entries"] == moved["entries"]
              and all(before["requests"][o] != moved["requests"].get(o) for o in before["requests"] if o not in ended),
              None)
        # lists are read through the lenses (STD-CLS-061 since 1.0-rc12): 1.0 → 1.1 → 2.0
        listed = {x["object_id"]: x for x in self.query({"query": {"from": "LeaveRequest", "limit": 1000}})}
        want = {o: self.did[self.requests[i]["employee"]] if i in live else "" for o, i in self.by_object.items()}
        check("a list of the %d requests gives every one in schema version 3, with its reason and its requester "
              "(empty for an ended request of 1.x), through the lenses" % len(listed),
              set(listed) == set(want) and all("reason_code" in x["body"] and x["body"].get("requester") == want[o]
                                               for o, x in listed.items())
              and all(self.query({"read": "ubos://acme/LeaveRequest/" + x["slug"]})[0].get("schema_version") in (3, None)
                      for x in list(listed.values())[:3]),
              ({self.by_object.get(o): x["body"].get("requester") for o, x in listed.items()
                if x["body"].get("requester") != want.get(o)}, set(listed) == set(want),
               [self.by_object.get(o) for o, x in listed.items() if "reason_code" not in x["body"]],
               [self.query({"read": "ubos://acme/LeaveRequest/" + x["slug"]})[0].get("schema_version")
                for x in list(listed.values())[:3]]))
        st, r = self.http("GET", PENDING + "?state=pending&limit=1000", token=self.admin)
        waiting = {q.get("object_id"): c for c in (r.get("items", []) if st == 200 else [])
                   for q in c.get("requirements", [])}
        ok = True
        for i in pending:
            body = listed[self.requests[i]["object_id"]]["body"]
            c = waiting.get(body.get("step"), {})
            req = [q for q in c.get("requirements", []) if q.get("object_id") == body.get("step")]
            ok = ok and bool(req) and req[0].get("principals") == [body.get("approver_principal")] \
                and body.get("approver_principal") == self.did[self.emp_code[body["approver"]]]
        check("every request taken over waits in a pending change of the kernel for the approver it was assigned "
              "to under 1.1", ok, (st, r))

    def codes(self, what=None):
        """The registered code of every refusal for the installed version."""
        if self.buk != "2.0":
            return REFUSALS
        return dict(REFUSALS_20, **APPROVAL_20) if what == "approve" else REFUSALS_20

    def approve20(self, s, actor, day):
        """An approval under 2.0: the approver approves the pending change the kernel holds
        for the approval step of the request (STD-TXN-060). (result, None) or (None, error)."""
        item = self.query({"read": "ubos://acme/LeaveRequest/" + s["slug"]})[0]
        step = item["body"].get("step")
        token = self.tokens[actor]
        st, r = self.http("GET", PENDING + "?limit=1000", token=token)
        mine = [c for c in (r.get("items", []) if st == 200 else [])
                if any(q.get("object_id") == step for q in c.get("requirements", []))]
        waiting = [c for c in mine if c.get("state") == "pending"]
        if not waiting:
            # no step of the request waits for an approval
            return None, {"code": "FLOW.PORT_UNAVAILABLE", "details": {"pending_changes": [c.get("state") for c in mine]}}
        pc = waiting[0]["pending_change_id"]
        named = [p for q in waiting[0]["requirements"] for p in q.get("principals", [])]
        if not self.reassigned and named == [self.did[actor]]:
            # once: the approver passes the approval to a colleague, who passes it back
            self.reassigned = True
            other = next(e for e in self.emp_oid if e not in (actor, s["employee"]))
            st, v = self.http("POST", "%s/%s/reassign" % (PENDING, pc), {"to": self.did[other]}, token)
            now = [p for q in v.get("requirements", []) for p in q.get("principals", [])] if st == 200 else None
            check("%s %s: %s reassigns the pending change to %s, who is then the approver the kernel admits"
                  % (day, s["id"], actor, other),
                  st == 200 and now == [self.did[other]] and len(v.get("reassignments", [])) == 1, (st, v))
            st, v = self.http("POST", "%s/%s/approve" % (PENDING, pc), {}, token)
            check("%s %s: %s, no longer the approver, is refused (IAM.DENIED, not_eligible)" % (day, s["id"], actor),
                  st == 403 and v.get("code") == "IAM.DENIED", (st, v))
            st, v = self.http("POST", "%s/%s/reassign" % (PENDING, pc), {"to": self.did[actor]}, self.tokens[other])
            check("%s %s: %s passes it back" % (day, s["id"], other),
                  st == 200 and len(v.get("reassignments", [])) == 2, (st, v))
            self.calls += 3
        st, v = self.http("POST", "%s/%s/approve" % (PENDING, pc), {}, token)
        if st != 200:
            return None, v
        self.counts["kernel_approvals"] += 1
        self.evidence[step] = [a.get("approver") for a in v.get("approvals", [])]
        if not self.decided_twice:
            self.decided_twice = True
            st, w = self.http("POST", "%s/%s/approve" % (PENDING, pc), {}, token)
            named = w.get("details") or w.get("explanation") or {}
            st2, now = self.http("GET", "%s/%s" % (PENDING, pc), token=token)
            check("%s %s: the pending change is applied by the approval, with the approver as evidence; a second "
                  "decision is refused with its state (FLOW.TRANSITION_NOT_ALLOWED, applied) and changes nothing"
                  % (day, s["id"]),
                  v.get("state") == "applied" and self.evidence[step] == [self.did[actor]]
                  and st == 409 and w.get("code") == "FLOW.TRANSITION_NOT_ALLOWED"
                  and isinstance(named, dict) and named.get("state") == "applied"
                  and st2 == 200 and now.get("state") == "applied" and now.get("approvals") == v.get("approvals"),
                  (v, st, w, st2, now))
            self.calls += 2
            r, e = self.port(s["employee"], s["object_id"], "approve")
            check("%s %s: the port approve itself approves nothing: without a granted step it is refused"
                  % (day, s["id"]), e is not None and e["code"] in ("FLOW.GUARD_FAILED", "FLOW.PORT_UNAVAILABLE"), (r, e))
        return v, None

    def submit(self, r, day):
        emp, exp = r["employee"], self.exp_req[r["id"]]
        s = {"id": r["id"], "employee": emp, "type": r["type"], "from": r["from"], "to": r["to"],
             "submitted": day.isoformat(), "version": self.version, "refused_actions": [], "refusal": "",
             "object_id": None, "slug": None}
        self.requests[r["id"]] = s
        params = {"leave_type": r["type"], "first_day": r["from"], "last_day": r["to"]}
        name = "request_leave"
        if "reason_code" in r:
            name, params["reason_code"] = "request_leave_with_reason", r["reason_code"]
        if self.buk == "2.0":
            name = "request"              # the port of 2.0; the ports of 1.x pass the call on to it
        res, err = self.port(emp, self.emp_oid[emp], name, params)
        self.counts["submissions"] += 1
        if err is not None:
            reason = reason_of(err, "request")
            s["refusal"] = reason
            self.counts["refusals_checked"] += 1
            check("%s %s: the submission of %s is refused with %s (%s)"
                  % (day, r["id"], emp, exp["refusal_reason"] or "nothing", self.codes().get(exp["refusal_reason"])),
                  r["expect"] == "refused" and reason == exp["refusal_reason"]
                  and err["code"] == self.codes().get(reason), err)
            return
        f = res["fields"]
        s.update(object_id=res["object_id"], days=f["days"], ladder=f["ladder"],
                 steps=[f["ladder"][i] for i in f["steps"]])
        s["slug"] = "%s-%d" % (emp.lower(), sum(1 for x in self.requests.values()
                                                if x["employee"] == emp and x["object_id"]))
        self.by_object[res["object_id"]] = r["id"]
        if r["expect"] == "refused":
            check("%s %s: the submission is refused" % (day, r["id"]), False, res)
        if self.buk == "2.0":
            # the submission started the approval workflow, which asked for the first approval
            self.counts["workflows_started"] += 1
            return
        # 1.x: one instance of the escalation workflow per request (LV-6), started by the requester
        self.calls += 1
        w = self.sessions[emp].mutate({"start_workflow": {"definition": WORKFLOW, "instance_id": str(uuid.uuid4()),
                                                          "variables": {"request": res["object_id"],
                                                                        "due_on": f["due_on"]}}})
        if w["type"] != "result" or w["body"]["result"]["status"] != "running":
            check("%s %s: the escalation workflow is started" % (day, r["id"]), False, w)
        else:
            self.counts["workflows_started"] += 1

    def act(self, r, a, day):
        s, actor, what = self.requests[r["id"]], a["by"], a["action"]
        want = None
        for x in self.exp_req[r["id"]]["refused_actions"].split("; "):
            if x.startswith("%s %s %s " % (day, actor, what)):
                want = x.split(" ")[3]
        self.counts["actions"] += 1
        if not s["object_id"]:
            check("%s %s: %s by %s has a stored request" % (day, r["id"], what, actor), False, s)
            return
        if self.buk == "2.0" and what == "approve":
            res, err = self.approve20(s, actor, day)
        else:
            res, err = self.port(actor, s["object_id"], what)
        if err is not None:
            # a refusal of the kernel (the port is not available in the state) has no message
            reason, codes = reason_of(err, what), self.codes(what)
            s["refused_actions"].append("%s %s %s %s" % (day, actor, what, reason))
            self.counts["refusals_checked"] += 1
            check("%s %s: %s by %s is refused with %s (%s)" % (day, r["id"], what, actor, want, codes.get(want)),
                  reason == want and err["code"] == codes.get(reason), err)
        elif want is not None:
            check("%s %s: %s by %s is refused with %s" % (day, r["id"], what, actor, want), False, res)

    def balances(self):
        """The balance of every employee account: the projection of the ledger, which must
        equal the balance the logic keeps (LV-10)."""
        proj = {}
        for b in self.query({"balance": {"projection": "leave-balance"}})[0]["balances"]:
            proj[(b["key"]["account"], b["key"]["leave_type"])] = int(b["amounts"]["days"])
        out, kept = {}, {}
        for emp in self.emp_oid:
            for t in TYPES:
                out[(emp, t)] = proj.get((emp, t), 0)
                r, e = self.port(self.hr, self.emp_oid[emp], "balance", {"leave_type": t})
                kept[(emp, t)] = r["fields"]["balance"] if r else None
        if out != kept:
            check("the projection leave-balance equals the balances the logic keeps", False,
                  {"%s %s" % k: (out[k], kept[k]) for k in out if out[k] != kept[k]})
        for t in TYPES:
            other = proj.get(("leave-type", t), 0)
            if other != -sum(v for (e, tt), v in out.items() if tt == t):
                check("the two sides of the ledger of %s balance" % t, False, proj)
        return out

    def year(self):
        events = {}
        for r in self.src["requests"]:
            events.setdefault(r["submitted"], ([], []))[0].append(r)
            for a in r["actions"]:
                events.setdefault(a["date"], ([], []))[1].append((r, a))
        upgrade_on = next(v["effective"] for v in self.src["package_versions"] if v["version"] == "1.1")
        day, last = datetime.date(YEAR, 1, 1), datetime.date(YEAR, 12, 31)
        while day <= last:
            if day.day > 1 or day.month > 1:
                self.clock(instant(day))          # the timers of the day fire before its calls
            if day.isoformat() == upgrade_on:
                self.timed("upgrade", self.upgrade)
            if day.isoformat() == V20_ON:
                self.timed("upgrade20", self.upgrade20)
            subs, acts = events.get(day.isoformat(), ([], []))
            for r in subs:
                self.submit(r, day)
            for r, a in acts:
                self.act(r, a, day)
            if (day + DAY).month != day.month:
                for k, v in self.balances().items():
                    self.month_end.setdefault(k, []).append(v)
            day += DAY
        check("the year is replayed: %d submissions, %d actions, %d refusals with their codes, %d workflows, %d timers"
              % (self.counts["submissions"], self.counts["actions"], self.counts["refusals_checked"],
                 self.counts["workflows_started"], self.counts["timers_fired"]),
              self.counts["submissions"] == len(self.src["requests"])
              and self.counts["actions"] == sum(len(r["actions"]) for r in self.src["requests"]), self.counts)

    def close(self):
        last = datetime.date(YEAR, 12, 31)
        year = oid("00", YEAR)
        r, e = self.port(self.hr, oid("00", YEAR + 1), "grant")
        check("the grant of %d is refused before the close of %d (year_not_closed)" % (YEAR + 1, YEAR),
              e is not None and e["code"] == "FLOW.TRANSITION_NOT_ALLOWED"
              and str(detail(e)).startswith("year_not_closed"), (r, e))
        r = self.clock(instant(last, CLOSE_AT))
        job = self.job(BUK_CLOSE, instant(last, CLOSE_AT))
        lapses = sum(1 for row in self.expected["ledger"][1:] if row[4] == "lapse")
        check("the close job of the schedule leave-close, which leave 2.0 ships, ran at the end of 31 December "
              "on the leave year of its slot and posted %d lapses" % lapses,
              job is not None and job["state"] == "done" and job["result"]["result"] == lapses, (r, job))
        self.calls += 1
        r = self.sessions["admin"].mutate({"close_period": {"period": year, "artefact_id": str(uuid.uuid4())}})
        check("the period %d of the leave ledger is closed" % YEAR, r["type"] == "result", r)
        st, y = self.http("GET", "/api/v1/acme/LeaveYear/%d" % YEAR, token=self.admin)
        body = y["items"][0]["body"] if st == 200 else {}
        check("the leave year %d is closed, dated 31 December" % YEAR,
              body.get("closed_on") == last.isoformat() and body.get("granted_on") == "%d-01-01" % YEAR, (st, y))
        self.carried = self.balances()
        # the first day of the next year: the grant of the new year (outside the sample), by
        # the schedule leave-grant of the Buk — nobody writes a schedule for the new year
        first = datetime.date(YEAR + 1, 1, 1)
        self.clock(instant(first))
        self.clock(instant(first, GRANT_AT))
        job, again = self.job(BUK_GRANT, instant(first, GRANT_AT)), self.job(oid("5c", 1), instant(first, GRANT_AT))
        opening = self.balances()
        ent = {t["id"]: t["entitlement_days"] for t in self.org["leave_types"]}
        check("on 1 January %d the grant job of the schedule leave-grant posts the new entitlement on the carry-over, "
              "and the organisation's schedule of %d posts nothing again" % (YEAR + 1, YEAR),
              job is not None and job["state"] == "done" and job["result"]["result"] == len(opening)
              and again is not None and again["state"] == "done" and again["result"]["result"] == 0
              and all(opening[k] == self.carried[k] + ent[k[1]] for k in opening), (job, again))

    # ---- 7: the comparison --------------------------------------------------------------
    def read_results(self):
        """Read the requests, their history and the ledger back from the Server."""
        code = lambda x: self.emp_code.get(x, x)  # noqa: E731
        self.ledger = {}          # (employee, type) -> entries in the order of the ledger
        sides = {}
        for t in TYPES:
            for acc in list(self.emp_oid) + ["leave-type"]:
                rows = self.query({"ledger": {"class": "LeaveEntry", "ledger_key": {"leave_type": t, "account": acc}}})
                year = [x for x in rows if x["valid_at"] < "%d-01-01" % (YEAR + 1)]
                sides[(acc, t)] = year
                if acc != "leave-type":
                    self.ledger[(acc, t)] = year
        for t in TYPES:
            own = sum(len(v) for (a, tt), v in sides.items() if tt == t and a != "leave-type")
            total = sum(int(x["body"]["days"]) for (a, tt), v in sides.items() if tt == t for x in v)
            check("the ledger of %s is double entry: %d postings, the two sides sum to 0" % (t, own),
                  own == len(sides[("leave-type", t)]) and total == 0, (own, len(sides[("leave-type", t)]), total))
        # the requests in one list, read through the lenses, and the approval steps of 2.0
        listed = {x["object_id"]: x for x in self.query({"query": {"from": "LeaveRequest", "limit": 1000}})}
        steps = {x["object_id"]: x["body"] for x in self.query({"query": {"from": "LeaveStep", "limit": 1000}})}
        emp_of = {d: e for e, d in self.did.items()}
        differing, unproven = [], []
        for s in self.requests.values():
            if not s["object_id"]:
                continue
            st, r = self.http("GET", "/api/v1/acme/LeaveRequest/" + s["slug"], token=self.admin)
            item = r["items"][0] if st == 200 and r.get("items") else {}
            if item.get("object_id") != s["object_id"]:
                check("%s is read as %s" % (s["id"], s["slug"]), False, (st, r))
                continue
            s["stored"], s["state"] = item["body"], item.get("state")
            s["history"] = [x["body"] for x in self.query({"query": {
                "from": "LeaveAction", "where": 'this.request == "%s"' % s["object_id"],
                "order_by": [{"path": "this.sequence"}]}})]
            if listed.get(s["object_id"], {}).get("body") != item["body"]:
                differing.append(s["id"])
            # who approved a step of 2.0 is the evidence of the kernel (the approvals of the
            # applied pending change); the history of the request names the approver assigned
            granted = {b["level"]: self.evidence.get(o) for o, b in steps.items()
                       if b["request"] == s["object_id"] and b["outcome"] == "granted"}
            s["decided_by"] = []
            for h in s["history"]:
                if h["action"] not in ("approve", "reject", "year_end"):
                    continue
                who = "year_end" if h["action"] == "year_end" else code(h["actor"])
                if h["action"] == "approve" and h["level"] in granted:
                    by = [emp_of.get(d, d) for d in granted[h["level"]] or []]
                    if by != [who]:
                        unproven.append((s["id"], h["level"], who, by))
                    who = by[-1] if by else "?"
                s["decided_by"].append(who)
            s["escalations"] = ["%s %s>%s" % (h["on"], code(h["from_approver"]), code(h["to_approver"]))
                                for h in s["history"] if h["action"] == "escalate"]

        check("the list of the %d requests, read through the lenses, gives the bodies the requests have one by one"
              % len(listed), not differing and len(listed) == len(self.by_object), differing)
        check("the %d approvals under 2.0 are approvals of the kernel: the approver in the evidence of each applied "
              "pending change is the approver the history of the request names" % self.counts["kernel_approvals"],
              not unproven and self.counts["kernel_approvals"] == len(self.evidence) >= 1, unproven)

    def tables(self):
        org, code = self.org, lambda x: self.emp_code.get(x, x)  # noqa: E731
        req = [self.expected["requests"][0]]
        for r in self.src["requests"]:
            s, exp = self.requests[r["id"]], self.exp_req[r["id"]]
            if not s["object_id"]:
                # a refused submission stores nothing: the days are those of the sample
                req.append([s["id"], s["employee"], s["type"], s["from"], s["to"], exp["days"], s["submitted"],
                            s["version"], r.get("reason_code", "none"), "refused", s["refusal"],
                            "", "", "", "", "", "0", "0", ""])
                continue
            b = s["stored"]
            entries = [x for x in self.ledger[(s["employee"], s["type"])] if x["body"].get("request") == s["object_id"]]
            deducted = -sum(int(x["body"]["days"]) for x in entries if "correction_type" not in x)
            reversed_ = sum(int(x["body"]["days"]) for x in entries if x.get("correction_type") == "reversal")
            req.append([s["id"], code(b["employee"]), self.type_code.get(b["leave_type"]), b["first_day"], b["last_day"],
                        str(b["days"]), b["submitted_on"], s["version"], b.get("reason_code", ""), s["state"], "",
                        " ".join(code(x) for x in s["steps"]), " ".join(s["decided_by"]), b.get("decided_on") or "",
                        "; ".join(s["escalations"]), "; ".join(s["refused_actions"]), str(deducted), str(reversed_),
                        b.get("cancelled_on") or ""])

        # the ledger: the order of the sample within every account (the sample orders the
        # postings of one commit by employee, which the ledger does not record)
        led = [self.expected["ledger"][0][1:]]
        want_led = [self.expected["ledger"][0][1:]]
        totals = {}
        for e in org["employees"]:
            for t in org["leave_types"]:
                k, bal = (e["id"], t["id"]), 0
                for x in self.ledger[k]:
                    kind = "reversal" if x.get("correction_type") == "reversal" else x["body"]["kind"]
                    days = int(x["body"]["days"])
                    bal += days
                    totals.setdefault(k, {}).setdefault(kind, 0)
                    totals[k][kind] += days
                    led.append([x["valid_at"], x["body"]["account"], x["body"]["leave_type"], kind, str(days),
                                self.by_object.get(x["body"].get("request"), x["body"].get("request") or ""), str(bal)])
                want_led += [row[1:] for row in self.expected["ledger"][1:] if (row[2], row[3]) == k]

        bal = [self.expected["balances"][0]]
        for e in org["employees"]:
            for t in org["leave_types"]:
                k = (e["id"], t["id"])
                tot = totals.get(k, {})
                bal.append([e["id"], e["name"], e["department"], t["id"]]
                           + [str(x) for x in [tot.get("carry_in", 0), tot.get("grant", 0), -tot.get("deduction", 0),
                                               tot.get("reversal", 0)] + self.month_end[k]
                              + [-tot.get("lapse", 0), self.carried[k]]])
        return [("requests", "expected-requests.csv", self.expected["requests"], req),
                ("ledger", "expected-ledger.csv (per account)", want_led, led),
                ("balances", "expected-balances.csv", self.expected["balances"], bal)]

    def compare(self):
        self.read_results()
        out = {}
        for name, title, want, got in self.tables():
            head, diffs = want[0], []
            for n in range(1, max(len(want), len(got))):
                w = want[n] if n < len(want) else None
                g = got[n] if n < len(got) else None
                if w != g:
                    cols = [head[i] for i in range(len(head)) if w and g and w[i] != g[i]]
                    diffs.append({"row": n, "columns": cols, "expected": w, "actual": g})
            out[name] = {"rows": len(want) - 1, "matched": len(want) - 1 - len(diffs), "differences": diffs}
            check("%s: %d of %d rows equal" % (title, len(want) - 1 - len(diffs), len(want) - 1), not diffs,
                  "%d rows differ" % len(diffs))
            for d in diffs:
                print("    row %d %s" % (d["row"], ", ".join(d["columns"])))
                print("      - " + ",".join(d["expected"] or ["(no row)"]))
                print("      + " + ",".join(d["actual"] or ["(no row)"]))
        return out


def build(a):
    """The Server and Forge binaries, and the archives of the Buk."""
    target = os.path.join(ROOT, "target", "debug")
    if not a.binary or not a.forge:
        a.binary, a.forge = a.binary or os.path.join(target, "ubos-server"), a.forge or os.path.join(target, "forge")
        if not (os.path.exists(a.binary) and os.path.exists(a.forge)):
            print("building ubos-server and forge", flush=True)
            env = dict(os.environ, CARGO_PROFILE_DEV_DEBUG=os.environ.get("CARGO_PROFILE_DEV_DEBUG", "0"))
            subprocess.run(["cargo", "build", "--quiet", "--locked", "-p", "ubos-node", "--bin", "ubos-server",
                            "-p", "ubos-forge", "--bin", "forge"], cwd=ROOT, env=env, check=True)
    a.binary, a.forge = os.path.abspath(a.binary), os.path.abspath(a.forge)
    need = ["leave-1.0.0.buk", "leave-1.1.0.buk", "leave-2.0.0.buk", "publisher.json", "verifier.json",
            "leave-1.0.0.verification.json", "leave-1.1.0.upgrade.verification.json",
            "leave-2.0.0.upgrade.verification.json"]
    def stale():
        """True when a source file of a Buk version is newer than the oldest packed archive."""
        oldest = min(os.path.getmtime(os.path.join(DIST, n)) for n in need)
        return any(os.path.getmtime(os.path.join(base, f)) > oldest
                   for v in ("v1.0", "v1.1", "v2.0") for base, _, files in os.walk(os.path.join(BUK, v)) for f in files)

    if not all(os.path.exists(os.path.join(DIST, n)) for n in need) or stale():
        print("building the Buk (build.sh)", flush=True)
        r = subprocess.run(["bash", os.path.join(BUK, "build.sh")], env=dict(os.environ, FORGE=a.forge),
                           capture_output=True, text=True)
        if r.returncode != 0:
            raise SystemExit("build.sh failed:\n" + r.stdout[-4000:] + r.stderr[-4000:])


def main():
    ap = argparse.ArgumentParser(description="The demonstration of the leave Buk: the year 2027 through the API.")
    ap.add_argument("--backend", choices=["memory", "postgres"])
    ap.add_argument("--database", help='PostgreSQL connection string without a password, e.g. "host=127.0.0.1 user=u dbname=d"')
    ap.add_argument("--keep", action="store_true", help="leave the Server running after the comparison, until Ctrl-C")
    ap.add_argument("--report", help="write the JSON report to this file")
    ap.add_argument("--binary", help="ubos-server (default: target/debug/ubos-server, built when missing)")
    ap.add_argument("--forge", help="forge (default: target/debug/forge, built when missing)")
    ap.add_argument("--work", help="working directory of the Server log (default: a temporary directory)")
    a = ap.parse_args()
    a.access = "policy"       # grants computed from the policy set (PH-3 step 3)
    a.backend = a.backend or ("postgres" if a.database else "memory")
    if a.backend == "postgres" and not a.database:
        ap.error("--backend postgres needs --database")
    if a.backend == "memory":
        a.database = None
    started = time.time()
    build(a)
    work = a.work or tempfile.mkdtemp(prefix="leave-demo-")
    os.makedirs(work, exist_ok=True)
    node = sp.Node(a, work)
    demo, comparison, failure = Demo(node, a.backend), {}, None
    title = "PostgreSQL" if a.database else "memory"
    try:
        try:
            for name, step in [("principals", demo.principals), ("install", demo.install),
                               ("organisation", demo.organisation), ("refusals", demo.refusals),
                               ("year", demo.year), ("close", demo.close)]:
                print("%s (%s)" % (name, title), flush=True)
                demo.timed(name, step)
            print("comparison with buks/leave/sample (%s)" % title, flush=True)
            comparison = demo.timed("compare", demo.compare)
        except SystemExit as e:
            failure = "stopped: %s" % (e.code,)
        except Exception as e:  # the report is written also when the run breaks
            failure = "%s: %s" % (type(e).__name__, e)
            check("the run completes", False, failure)
        failed = [c for c in CHECKS if not c["ok"]]
        ok = not failed and failure is None and len(comparison) == 3
        states = [s.get("state") or "refused" for s in demo.requests.values()]
        report = {
            "suite": "leave-demo", "scenario": "VER-SCN-2300", "backend": a.backend, "access": a.access,
            "result": "pass" if ok else "fail",
            "failure": failure, "seconds": round(time.time() - started, 1), "timings": demo.timings,
            "archives": {v: {"root": x["root"], "verification_record": demo.records[v]["record_id"],
                             "verified_by": demo.records[v]["verified_by"]} for v, x in demo.archives.items()},
            "counts": dict(demo.counts, api_calls=demo.calls, employees=len(demo.emp_oid),
                           requests={k: states.count(k) for k in ("approved", "rejected", "refused", "cancelled", "pending")},
                           ledger_entries=sum(len(v) for v in getattr(demo, "ledger", {}).values()),
                           escalations=sum(len(s.get("escalations", [])) for s in demo.requests.values())),
            "comparison": comparison, "checks": CHECKS, "passed": len(CHECKS) - len(failed), "failed": len(failed)}
        if a.report:
            with open(a.report, "w", encoding="utf-8") as fh:
                json.dump(report, fh, indent=1)
                fh.write("\n")
        print("%d checks, %d failed; requests %s, ledger %s, balances %s; %.1f s on %s" % (
            len(CHECKS), len(failed),
            *["%d/%d" % (comparison[k]["matched"], comparison[k]["rows"]) if k in comparison else "not compared"
              for k in ("requests", "ledger", "balances")], time.time() - started, title))
        print("leave demonstration: %s" % ("PASS" if ok else "FAIL"), flush=True)
        if a.keep:
            print("the Server stays up at %s (tenant %s, VAE acme); administrator %s / %s; the employees sign in as "
                  "e01 … e12 / %s; Ctrl-C stops it" % (node.base, node.tenant, sp.ADMIN[0], sp.ADMIN[1], EMPLOYEE_PASSWORD),
                  flush=True)
            signal.signal(signal.SIGTERM, signal.default_int_handler)
            try:
                while node.proc.poll() is None:
                    time.sleep(1)
            except KeyboardInterrupt:
                pass
    finally:
        node.stop()
        if not a.work and not a.keep and not [c for c in CHECKS if not c["ok"]]:
            shutil.rmtree(work, ignore_errors=True)
        elif [c for c in CHECKS if not c["ok"]]:
            print("the Server log is in %s" % os.path.join(work, "server.log"))
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()

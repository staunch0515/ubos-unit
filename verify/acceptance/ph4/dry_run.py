#!/usr/bin/env python3
"""A dry run of the PH-4 acceptance kit in a container (PH-4 step 5, DEC-137).

It shows that the kit works; **it is not acceptance evidence**. The host is simulated as
the dry run of the PH-3 kit simulates it (`verify/acceptance/ph3/dry_run.py`, whose
stand-in for `systemctl` and whose `Run` are used; the host and the installation are
those of `verify/ops/ph3-6/run.py`): a directory tree, a PostgreSQL 16 cluster of its own,
a certificate of a test authority, the node in the `production` preset.

  0. the deployment the PH-3 acceptance leaves behind: the node of the **earlier build**
     (`--old-binary`, the PH-3 acceptance build `75c814d`) installed by the guide, the
     PH-3 kit's own set-up (`admin_setup.py` people, service principal, `leave` 2.0, the
     organisation, the opening by HR), one leave request approved and one pending
  1. `kit4.py dates`
  2. `admin_rooms.py baseline`
  3. `run_upgrade.py release` — the binary and the web client of the PH-4 release
  4. `admin_rooms.py leave-upgrade` — `leave` 2.0 → 2.1 in place
  5. `run_upgrade.py point before-rooms`, `admin_rooms.py install` (`rooms` 1.0 beside
     `leave`), `run_upgrade.py point after-rooms --against before-rooms`
  6. `admin_rooms.py people`, `rooms`, `compare`, `status`
  7. the steps of the people's checklists through the API — the dry run has no people:
     SCN-701 … SCN-704, SCN-706 and SCN-707 on the rooms and with the accounts the kit
     made, and the leave request that was pending across the upgrade is approved under 2.1
  8. `decision.py` (SCN-705 through the programming interface): recorded, not a pass
     condition before BPA 1.0.1
  9. `run_upgrade.py drill` — the restore drill with both Buks
 10. `verify/regression/run.py --phases 0,1,2,3,4 --list` (the regression itself takes
     hours and is not run here)

Outputs: `verify/reports/ph4-5/dry-run/` (`host/`, `upgrade/`, `summary.json`, `README.md`).

    python3 verify/acceptance/ph4/dry_run.py --old-binary <ubos-server of 75c814d> \\
        [--binary target/debug/ubos-server] [--web clients/web/dist] [--skip drill,people]
"""

import argparse
import datetime
import json
import os
import shutil
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import kit4  # noqa: E402

kit = kit4.kit
ph3dry = kit4.ph3("dry_run")            # verify/acceptance/ph3/dry_run.py: Run, STANDIN
run_host = kit4.ph3("run_host")
import scn_packages as sp  # noqa: E402

SIM = ("container dry run of PH-4 step 5: a simulated host (directory tree, its own PostgreSQL 16 cluster, a test "
       "certificate authority, a stand-in for systemctl), the people's steps through the API — not acceptance evidence")
PEOPLE = ph3dry.PEOPLE                  # the four people of the PH-3 dry run
ROOMS = {"rooms_administrator": "guanli",
         "people": [{"code": "R1", "name": "Ding Fang", "username": "dingfang", "roles": ["rooms.user"]},
                    {"code": "R2", "username": "jingli", "roles": ["rooms.user"]},
                    {"code": "R3", "name": "Guan Li", "username": "guanli", "roles": ["rooms.admin"]},
                    {"code": "R4", "username": "yuangong", "roles": ["rooms.user"]}],
         "rooms": [{"name": "Atlas", "capacity": 4}, {"name": "Birch", "capacity": 8},
                   {"name": "Boardroom", "capacity": 16, "requires_approval": True, "manager": "jingli"}]}
ROOMS_POLICY = "b00c0000-0000-4000-8000-000000000002"
UI = "/api/v1/ui/acme/"
PENDING = "/api/v1/pending/acme/changes"

NOTE = """# Container dry run of the PH-4 acceptance kit — not acceptance evidence

These files were written by `verify/acceptance/ph4/dry_run.py` in a cloud container on
%(at)s (PH-4 step 5, DEC-137). They show that the kit works. **They are not evidence for
EXIT-4-11 or EXIT-4-20**: the host is simulated (a directory tree, a PostgreSQL 16 cluster
of its own, a certificate of a test authority, a stand-in for `systemctl`), the builds are
debug builds, the deployment "of PH-3" was made minutes before by the PH-3 kit, and no
person took part — the steps of the people's checklists were made through the API. Every
report carries `"simulated"` and `"acceptance_evidence": false` and is signed with a key
made for the run.

Result of the run: %(result)s (%(passed)s of %(total)s checks of `summary.json`%(not_run)s).
The node was upgraded from %(old)s to %(new)s; `leave` %(leave)s and `rooms` %(rooms)s are installed.

| Report | Checks | Result |
|---|---|---|
%(rows)s

Timing on this machine (a container, debug builds — not the figures of the host):

| Step | Seconds |
|---|---|
%(timing)s

The other files are the evidence files those reports name (the node's own upgrade and
restore-drill reports). The evidence of the acceptance itself goes to `../host/`,
`../upgrade/` and `../people/`.
"""


def step(name):
    print("\n==== %s" % name, flush=True)


class Run(ph3dry.Run):
    """The runner of the PH-3 dry run, with the scripts of this kit."""

    def ph4(self, name, script, *args, env=None):
        return self.kit(name, os.path.join(HERE, script), *args, env=env)

    def rooms_admin(self, name, *args):
        h = self.h
        return self.ph4(name, "admin_rooms.py", "--url", h.base, "--cafile", h.ca, "--state", self.state, "--key", self.key,
                        "--simulated", SIM, "--out", os.path.join(self.a.out, "upgrade"), *args)

    def upgrade(self, name, sub, *args):
        h = self.h
        return self.ph4(name, "run_upgrade.py", "--key", self.key, "--out", os.path.join(self.a.out, "host"), "--simulated", SIM,
                        "--config", h.cfg, "--binary", h.bin, "--cafile", h.ca, "--run-as", "postgres", "--systemctl-path", h.shim,
                        "--state", self.state, sub, *args)


class People:
    """The people of both Buks, each on a session of their own (the state directory of the kit)."""

    def __init__(self, api, state_dir):
        self.api = api
        s = json.load(open(os.path.join(state_dir, "state.json"), encoding="utf-8"))
        self.leave = {p["username"]: p for p in s["people"]}
        self.rooms = s["rooms"]
        self.by_code = {p["code"]: p for p in s["rooms"]["people"]}
        self.tokens, self.sessions = {}, {}
        for p in list(self.leave.values()) + [p for p in s["rooms"]["people"] if p.get("password")]:
            self.tokens[p["username"]] = api.sign_in(p["username"], p["password"])
            self.sessions[p["username"]] = sp.Ubtp(api, self.tokens[p["username"]])

    def user(self, code):
        return self.by_code[code]["username"]

    def port(self, who, target, name, params=None):
        r = self.sessions[who].mutate({"port": {"target": target, "name": name, "params": params or {}}})
        return (r["body"].get("result"), None) if r["type"] == "result" else (None, r["body"])

    def book(self, who, room, day, lo, hi, title):
        return self.port(who, self.rooms["rooms"][room], "book", {"title": title, "start": at(day, lo), "end": at(day, hi)})

    def state(self, who, booking, wait_not=None):
        """The state of a booking; with `wait_not`, once the workflow of its approval has acted."""
        for _ in range(60):
            res, err = self.port(who, booking, "status")
            state = (res or {}).get("state") if isinstance(res, dict) else res
            if state != wait_not:
                return state
            time.sleep(0.5)
        return state

    def inbox(self, who):
        st, box, _ = self.api.http("GET", UI + "inbox", token=self.tokens[who])
        return box if st == 200 else {"approvals": [], "requested": [], "status": st}

    def waiting(self, who, text=None):
        return [i for i in self.inbox(who).get("approvals", []) if text is None or text in json.dumps(i, ensure_ascii=False)]

    def approve(self, who, item):
        return self.api.http("POST", "%s/%s/approve" % (PENDING, item["pending_change_id"]), {}, self.tokens[who])[:2]

    def navigation(self, who):
        st, v, _ = self.api.http("GET", UI + "navigation", token=self.tokens[who])
        return sorted(c.get("class") for c in v.get("classes", [])) if st == 200 else ["status %s" % st]


def at(day, hhmm):
    return "%sT%s:00.000000Z" % (day, hhmm)


def refused(err, reason):
    return err is not None and reason in json.dumps(err)


def leave_before(api, state_dir):
    """What people did on the PH-3 deployment under leave 2.0: a request approved, one pending."""
    s = json.load(open(os.path.join(state_dir, "state.json"), encoding="utf-8"))
    by = {p["role"]: p for p in s["people"]}
    emp, mgr = by["employee"], by["manager"]
    today = datetime.datetime.now(datetime.timezone.utc).date()
    days = [d for d in (today + datetime.timedelta(days=n) for n in range(1, 40))
            if d.weekday() < 5 and d.year == today.year and (d.month, d.day) != (12, 31)]
    if len(days) < 2:
        kit.check("requests under leave 2.0 before the upgrade", None, "fewer than 2 business days are left in the leave "
                  "year %d: the upgrade runs on an organisation without requests" % today.year)
        return None
    e = sp.Ubtp(api, api.sign_in(emp["username"], emp["password"]))
    token = api.sign_in(mgr["username"], mgr["password"])
    made = []
    for d in days[:2]:
        r = e.mutate({"port": {"target": emp["object_id"], "name": "request", "params": {
            "leave_type": "annual", "first_day": d.isoformat(), "last_day": d.isoformat()}}})
        made.append(r["type"] == "result")
        if len(made) == 1 and made[0]:
            st, box, _ = api.http("GET", UI + "inbox", token=token)
            items = box.get("approvals", []) if st == 200 else []
            st, r = api.http("POST", "%s/%s/approve" % (PENDING, items[0]["pending_change_id"]), {}, token)[:2] if items else (0, box)
            made.append(st == 200)
    kit.check("on the earlier build, under leave 2.0: %s requests annual leave for %s (approved by %s) and for %s — pending "
              "across the whole upgrade" % (emp["name"], days[0], mgr["name"], days[1]), made == [True, True, True], made)
    return {"employee": emp, "manager": mgr, "pending_day": days[1].isoformat()}


def people_steps(api, state_dir, before):
    """The steps of the checklists 02 … 05 through the API, on the set-up the kit made."""
    p = People(api, state_dir)
    r1, r2, r3, r4 = (p.user(c) for c in ("R1", "R2", "R3", "R4"))
    m = (datetime.datetime.now(datetime.timezone.utc).date() + datetime.timedelta(days=2)).isoformat()
    today = datetime.datetime.now(datetime.timezone.utc).date().isoformat()
    leave_classes, rooms_classes = {"Employee", "LeaveRequest"}, {"Room", "Booking"}
    # SCN-707 steps 2 and 3: the navigation of each person
    nav = {u: set(p.navigation(u)) for u in (r1, r2, r3, r4)}
    hr = next(x["username"] for x in p.leave.values() if x["role"] == "hr")
    nav[hr] = set(p.navigation(hr))
    kit.check("SCN-707: %s and %s (roles of rooms only) see the classes of rooms and none of leave; %s (leave only) sees "
              "none of rooms; %s and %s (roles of both) see both in one navigation" % (r1, r3, hr, r2, r4),
              all(rooms_classes <= nav[u] and not (nav[u] & leave_classes) for u in (r1, r3))
              and leave_classes <= nav[hr] and not (nav[hr] & rooms_classes)
              and all(rooms_classes | leave_classes <= nav[u] for u in (r2, r4)), {k: sorted(v) for k, v in nav.items()})
    # SCN-701
    cal0, _ = p.port(r1, ROOMS_POLICY, "calendar", {"from_day": m, "to_day": m})
    b1, e1 = p.book(r1, "Atlas", m, "02:00", "03:00", "Design review")
    _, x1 = p.book(r1, "Atlas", m, "02:05", "03:00", "X")
    _, x2 = p.book(r1, "Atlas", today, "00:00", "00:15", "X")
    kit.check("SCN-701: the calendar of %s is empty; R1 books Atlas 02:00-03:00 — confirmed at once, nothing in an inbox; "
              "02:05-03:00 is refused (invalid_slot), a slot of this morning too (slot_in_past)" % m,
              cal0 == [] and e1 is None and b1["state"] == "confirmed" and not any(p.waiting(u, "Design review") for u in (r1, r2, r3, r4))
              and refused(x1, "invalid_slot") and refused(x2, "slot_in_past"), (cal0, b1, e1, x1, x2))
    # SCN-702
    _, x3 = p.book(r4, "Atlas", m, "02:30", "03:30", "Planning")
    b2, e2 = p.book(r4, "Atlas", m, "03:00", "04:00", "Planning")
    b3, e3 = p.book(r4, "Birch", m, "02:00", "03:00", "Interviews")
    kit.check("SCN-702: R4 (an employee of leave with rooms.user) — Atlas 02:30-03:30 is refused (room_occupied), "
              "03:00-04:00 and Birch 02:00-03:00 are confirmed", refused(x3, "room_occupied") and e2 is None and e3 is None
              and b2["state"] == "confirmed" and b3["state"] == "confirmed", (x3, b2, e2, b3, e3))
    # SCN-703
    b4, e4 = p.book(r1, "Boardroom", m, "05:00", "07:00", "Offsite")
    mine, others = p.waiting(r2, "Offsite"), p.waiting(r3) + p.waiting(r4)
    _, x4 = p.book(r4, "Boardroom", m, "06:00", "08:00", "Workshop")
    st, r = p.approve(r2, mine[0]) if mine else (0, None)
    kit.check("SCN-703: R1 books the Boardroom 05:00-07:00 — pending, in the inbox of the room manager R2 only; 06:00-08:00 "
              "is refused (room_occupied); R2 approves from the inbox: confirmed",
              e4 is None and b4["state"] == "pending" and len(mine) == 1 and not others and refused(x4, "room_occupied")
              and st == 200 and p.state(r1, b4["booking"], "pending") == "confirmed", (b4, e4, mine, others, x4, st, r))
    b5, e5 = p.book(r4, "Boardroom", m, "08:00", "09:00", "Workshop")
    rej, er = p.port(r2, b5["booking"], "reject", {"reason": "Board meeting"}) if e5 is None else (None, e5)
    b6, e6 = p.book(r2, "Boardroom", m, "09:00", "10:00", "Managers")
    boss = p.waiting(r3, "Managers")
    st, r = p.approve(r3, boss[0]) if boss else (0, None)
    kit.check("SCN-703 A1, A3: R2 rejects R4's booking with a reason — rejected; R2's own booking of the Boardroom waits "
              "in the inbox of the rooms administrator R3, who approves it",
              er is None and p.state(r4, b5["booking"]) == "rejected" and e6 is None and b6["state"] == "pending"
              and len(boss) == 1 and not p.waiting(r2, "Managers") and st == 200
              and p.state(r2, b6["booking"], "pending") == "confirmed", (b5, e5, rej, er, b6, e6, boss, st, r))
    # SCN-704
    _, na = p.port(r1, b3["booking"], "cancel")
    c1, ec = p.port(r1, b1["booking"], "cancel")
    _, again = p.port(r1, b1["booking"], "cancel")
    b8, e8 = p.book(r4, "Atlas", m, "02:00", "03:00", "Retro")
    c4, e4c = p.port(r2, b4["booking"], "cancel", {"reason": "Room closed for repair"})
    kit.check("SCN-704: R1 cancelling R4's booking is refused (not_allowed); R1 cancels the own booking — cancelled, a "
              "second time is refused (the port is not available in the state cancelled); R4 books the freed slot; the room "
              "manager cancels R1's booking of the Boardroom with a reason", refused(na, "not_allowed") and ec is None
              and (refused(again, "not_cancellable") or refused(again, "FLOW.PORT_UNAVAILABLE"))
              and e8 is None and b8["state"] == "confirmed" and e4c is None
              and p.state(r1, b4["booking"]) == "cancelled", (na, c1, ec, again, b8, e8, c4, e4c))
    _, mv = p.port(r4, b2["booking"], "move", {"start": at(m, "02:30"), "end": at(m, "03:30")})
    ok, emv = p.port(r4, b2["booking"], "move", {"start": at(m, "04:00"), "end": at(m, "05:00")})
    mv6, e6m = p.port(r2, b6["booking"], "move", {"start": at(m, "10:00"), "end": at(m, "11:00")})
    boss = p.waiting(r3, "Managers")
    st, r = p.approve(r3, boss[0]) if boss else (0, None)
    kit.check("SCN-704 A4, A5: a move into a held slot is refused (room_occupied), a move to a free one accepted; the "
              "confirmed booking of the Boardroom is pending again after its move and is approved again",
              refused(mv, "room_occupied") and emv is None and e6m is None and len(boss) == 1 and st == 200
              and p.state(r2, b6["booking"], "pending") == "confirmed", (mv, ok, emv, mv6, e6m, boss, st, r))
    # SCN-706
    cal, ecal = p.port(r1, ROOMS_POLICY, "calendar", {"from_day": m, "to_day": m})
    rows = ["%s %s %s %s" % (x["start"][11:16], x.get("room"), x.get("title"), x.get("state")) for x in cal or []]
    final, _ = p.port(r1, ROOMS_POLICY, "calendar", {"from_day": m, "to_day": m, "include_final": True})
    own, _ = p.port(r1, ROOMS_POLICY, "my_bookings")
    want = ["02:00 Atlas Retro confirmed", "02:00 Birch Interviews confirmed", "04:00 Atlas Planning confirmed",
            "10:00 Boardroom Managers confirmed"]
    kit.check("SCN-706: the calendar of %s for all rooms lists the bookings that hold a slot in the order of start, then "
              "room (%s); with the final states the cancelled and the rejected ones too; R1's own bookings show every state"
              % (m, "; ".join(want)), ecal is None and rows == want and len(final or []) == len(want) + 3
              and sorted(x.get("state") for x in own or []) == ["cancelled", "cancelled"], (rows, final, own))
    # SCN-707 step 3 and 4: one inbox for both packages; leave still works under 2.1
    if before:
        b13, e13 = p.book(r1, "Boardroom", m, "12:00", "13:00", "Quarter review")
        box = p.waiting(r2)
        room = [i for i in box if "Quarter review" in json.dumps(i)]
        leave = [i for i in box if "Quarter review" not in json.dumps(i)]
        hr_s = p.sessions[hr]
        bal = lambda: hr_s.mutate({"port": {"target": before["employee"]["object_id"], "name": "balance",  # noqa: E731
                                            "params": {"leave_type": "annual"}}})["body"]["result"]["fields"]["balance"]
        b0 = bal()
        s1, a1 = p.approve(r2, room[0]) if room else (0, None)
        s2, a2 = p.approve(r2, leave[0]) if leave else (0, None)
        booked = p.state(r1, b13["booking"], "pending") if e13 is None else None
        after = b0
        for _ in range(40):
            after = bal()
            if after != b0:
                break
            time.sleep(0.5)
        kit.check("SCN-707: the ONE inbox of R2 — manager of leave and room manager — holds the leave approval that was "
                  "pending across the upgrade and the decision on a booking; both are approved there: the booking is "
                  "confirmed, the leave balance is 1 day lower (%s → %s) under leave 2.1" % (b0, after),
                  e13 is None and len(room) == 1 and len(leave) == 1 and s1 == 200 and s2 == 200 and booked == "confirmed"
                  and float(b0) - float(after) == 1, (b13, e13, box, s1, a1, s2, a2, booked, b0, after))
    return p, m


def scn_705(run, p, m):
    """SCN-705 step 1 through the programming interface: what this build does is recorded."""
    r1, r2 = p.user("R1"), p.user("R2")
    b, e = p.book(r1, "Boardroom", m, "13:00", "14:00", "Review")
    if e is not None:
        return kit.check("SCN-705: a pending booking for decision.py", False, e)
    pw = next(x["password"] for x in p.leave.values() if x["username"] == r2)
    h = run.h
    code = run.kit("decision.py reject (SCN-705 step 1)", os.path.join(HERE, "decision.py"), "--url", h.base, "--cafile", h.ca,
                   "reject", "--username", r2, "--title", "Review", "--comment", "Board meeting",
                   env={"ACCEPT_PERSON_PASSWORD": pw})
    run.results[-1]["informational"] = True            # its exit status is not a pass condition before BPA 1.0.1
    state = p.state(r1, b["booking"])
    if code == 0:
        kit.check("SCN-705: the room manager rejects the open decision through the programming interface; the booking is "
                  "rejected in the same step (FR-FLOW-047)", state == "rejected", state)
    else:
        kit.check("SCN-705: the rejection of the open decision through the programming interface reaches the booking "
                  "(FR-FLOW-047)", None, "this build is without BPA 1.0.1: decision.py ended with status %s, the booking is %s "
                  "(finding RM-10) — the step is finalised after PH-4 step 1 and part 3e" % (code, state))
        _, ec = p.port(r1, b["booking"], "cancel")
        kit.check("… the requester cancels that booking through its port: no booking is left pending without a decision",
                  ec is None and p.state(r1, b["booking"]) == "cancelled", ec)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--old-binary", required=True, help="ubos-server of the PH-3 acceptance build (75c814d)")
    ap.add_argument("--binary", default=os.path.join(kit.ROOT, "target", "debug", "ubos-server"), help="the PH-4 build")
    ap.add_argument("--web", default=os.path.join(kit.ROOT, "clients", "web", "dist"), help="the web client of the PH-4 build")
    ap.add_argument("--old-web", help="the web client of the earlier build (default: the PH-4 one with a marked index.html)")
    ap.add_argument("--work")
    ap.add_argument("--out", default=os.path.join(kit4.REPORTS, "dry-run"))
    ap.add_argument("--pg-bin")
    ap.add_argument("--skip", default="", help="steps to leave out, comma-separated: people, scn705, drill, regression")
    ap.add_argument("--hold", help="before the simulated host is stopped, wait until this file exists")
    ap.add_argument("--keep", action="store_true", help="keep the simulated host")
    a = ap.parse_args()
    skip = set(x for x in a.skip.split(",") if x)
    a.work = a.work or "/var/tmp/ubos-ph4-5-dry-%d" % os.getpid()
    if os.path.exists(a.work):
        sys.exit("%s exists" % a.work)
    os.makedirs(a.work)
    for sub in ("host", "upgrade"):
        shutil.rmtree(os.path.join(a.out, sub), ignore_errors=True)
        os.makedirs(os.path.join(a.out, sub))
    started = time.time()
    new_web = os.path.abspath(a.web)
    if not a.old_web:
        # the web client of the earlier build: the same files with another index.html
        a.old_web = os.path.join(a.work, "web-earlier")
        shutil.copytree(new_web, a.old_web)
        with open(os.path.join(a.old_web, "index.html"), "a", encoding="utf-8") as fh:
            fh.write("<!-- the web client of the earlier build (dry run) -->\n")
    a.web = a.old_web                              # what the installation by the guide puts on the host
    ops = run_host.load_ops()
    h = ops.Host(a)
    run, versions, key = None, {}, os.path.join(a.work, "dry-run-runner.key")
    with open(os.open(key, os.O_WRONLY | os.O_CREAT, 0o600), "w") as fh:
        fh.write(os.urandom(32).hex() + "\n")
    try:
        step("0. the deployment of the PH-3 acceptance: the earlier build installed by the guide, leave 2.0 with data")
        steps = []
        if not ops.install(h, os.path.abspath(a.old_binary), steps):
            raise SystemExit("the simulated installation failed")
        h.systemctl("stop")
        with open(os.path.join(h.shim, "systemctl"), "w") as fh:
            fh.write(ph3dry.STANDIN % {"user": "postgres" if ops.IS_ROOT else os.environ.get("USER", ""), "run": h.run_dir,
                                       "bin": h.bin, "cfg": h.cfg, "log": h.log})
        h.own()
        h.systemctl("start")
        versions["old"] = subprocess.run([h.bin, "version"], capture_output=True, text=True).stdout.strip()
        versions["new"] = subprocess.run([a.binary, "version"], capture_output=True, text=True).stdout.strip()
        kit.check("the simulated host runs the earlier build (%s, another file than the PH-4 build) in the production preset"
                  % versions["old"], h.ready(120).get("status") == "ready" and kit.sha256(h.bin) != kit.sha256(a.binary),
                  ops.tail(h.log), simulated=True)
        run = Run(a, h, key)
        os.makedirs(run.state, mode=0o700)
        people = os.path.join(a.work, "people.json")
        with open(people, "w") as fh:
            json.dump(PEOPLE, fh)
        run.admin("PH-3 kit: people", "people", "--people", people)
        run.admin("PH-3 kit: service-principal", "service-principal")
        run.admin("PH-3 kit: install leave 2.0", "install", "--version", "2.0.0")
        run.admin("PH-3 kit: organisation", "organisation")
        run.admin("PH-3 kit: hr-opening", "hr-opening")
        api = kit.Api(h.base, "acme", h.ca)
        before = leave_before(api, run.state)

        step("1. kit4.py dates")
        d1 = datetime.date(time.gmtime().tm_year + 1, 2, 1)
        while d1.weekday() != 0:
            d1 += datetime.timedelta(days=1)
        run.ph4("kit4.py dates", "kit4.py", "dates", d1.isoformat(), people)
        step("2. admin_rooms.py baseline")
        run.rooms_admin("baseline", "baseline")
        step("3. run_upgrade.py release: the binary and the web client of the PH-4 release")
        run.upgrade("release", "release", "--binary", os.path.abspath(a.binary), "--web", new_web)
        step("4. admin_rooms.py leave-upgrade: leave 2.0 → 2.1 in place")
        run.rooms_admin("leave-upgrade", "leave-upgrade")
        step("5. SCN-707 step 1: the head roots, rooms 1.0 beside leave, the head roots")
        run.upgrade("point before-rooms", "point", "before-rooms")
        run.rooms_admin("install rooms", "install")
        run.upgrade("point after-rooms", "point", "after-rooms", "--against", "before-rooms")
        step("6. the people of rooms, the rooms, leave against the baseline")
        rooms = os.path.join(a.work, "rooms.json")
        with open(rooms, "w") as fh:
            json.dump(ROOMS, fh)
        run.rooms_admin("people of rooms", "people", "--people", rooms)
        run.rooms_admin("rooms", "rooms")
        run.rooms_admin("compare with the baseline", "compare")
        run.rooms_admin("status", "status")
        if "people" not in skip:
            step("7. the steps of the people's checklists through the API")
            p, m = people_steps(api, run.state, before)
            if "scn705" not in skip:
                step("8. decision.py: SCN-705 through the programming interface")
                scn_705(run, p, m)
        if "drill" not in skip:
            step("9. run_upgrade.py drill: the restore drill with both Buks")
            run.upgrade("drill", "drill")
        if "regression" not in skip:
            step("10. verify/regression/run.py --list")
            r = subprocess.run([sys.executable, os.path.join(kit.ROOT, "verify", "regression", "run.py"), "--phases", "0,1,2,3,4",
                                "--list"], capture_output=True, text=True)
            ph4 = [line.split()[0] for line in r.stdout.splitlines() if " PH-4 " in line]
            kit.check("the regression runner lists the suites of PH-0 … PH-3 and, with phase 4, those of PH-4 (%s)" % ", ".join(ph4),
                      r.returncode == 0 and len(ph4) >= 4 and " PH-3 " in r.stdout, r.stdout[-600:] + r.stderr[-600:])
    finally:
        if a.hold:
            print("holding the simulated host until %s exists: %s (cafile %s, state %s, admin %s)"
                  % (a.hold, h.base, h.ca, run.state if run else None, getattr(h, "admin", None)), flush=True)
            while not os.path.exists(a.hold):
                time.sleep(2)
        try:
            h.systemctl("stop")
            h.pg_ctl("-m", "fast", "-w", "stop")
        except Exception as e:  # noqa: BLE001
            print("stop: %s" % e)
        results = run.results if run else []
        failed = [r for r in results if r.get("exit_status") not in (0, None) and not r.get("informational")]
        for r in results:
            if "exit_status" in r and not r.get("informational"):
                kit.check("%s: exit status 0" % r["step"], r["exit_status"] == 0, r)
        reports, facts = [], {}
        for base, _, files in sorted(os.walk(a.out)):
            for f in sorted(files):
                path = os.path.join(base, f)
                if not f.endswith(".json") or f.startswith("summary"):
                    continue
                try:
                    doc = json.load(open(path, encoding="utf-8"))
                except ValueError:
                    continue
                if isinstance(doc, dict) and doc.get("kit") == kit4.NAME:
                    reports.append({"file": os.path.relpath(path, a.out), "pass": doc.get("pass"),
                                    "checks": "%s of %s" % (doc.get("checks_passed"), doc.get("checks_total")),
                                    "not_run": doc.get("checks_not_run"), "signature_valid": kit.verified(doc),
                                    "simulated": bool(doc.get("simulated"))})
                    facts[doc.get("subcommand")] = doc
        kit.check("every report of the dry run carries a valid signature and is marked simulated",
                  reports and all(r["signature_valid"] and r["simulated"] for r in reports), reports)

        def get(sub, *keys):
            v = facts.get(sub, {})
            for k in keys:
                v = v.get(k) if isinstance(v, dict) else None
            return v

        timing = {"release: the whole step": get("release", "timing", "whole_step_seconds"),
                  "release: the command `ubos-server upgrade`": get("release", "timing", "upgrade_command_seconds"),
                  "release: the web client": get("release", "timing", "web_client_seconds"),
                  "leave 2.0 → 2.1 (staged, approved, merged)": get("leave-upgrade", "result", "seconds"),
                  "rooms 1.0 (trusted, staged, approved, merged)": get("install", "result", "seconds")}
        rep = kit4.report("5", "dry run of the PH-4 acceptance kit in a container", [], started, simulated=SIM,
                          steps=results, reports=reports, skipped=sorted(skip), versions=versions, timing=timing,
                          simulated_installation_seconds=sum(s.get("seconds", 0) for s in locals().get("steps", [])),
                          binaries={"earlier": kit.sha256(a.old_binary), "ph4": kit.sha256(a.binary)})
        code = kit.finish(os.path.join(a.out, "summary.json"), rep, key)
        with open(os.path.join(a.out, "README.md"), "w", encoding="utf-8") as fh:
            fh.write(NOTE % {
                "at": rep["at"], "result": "pass" if rep["pass"] else "FAIL", "passed": rep["checks_passed"],
                "total": rep["checks_total"], "not_run": ", %d not run" % rep["checks_not_run"] if rep["checks_not_run"] else "",
                "old": versions.get("old"), "new": versions.get("new"),
                "leave": get("compare", "result", "leave_now") or "?", "rooms": get("install", "result", "version") or "?",
                "rows": "\n".join("| `%s` | %s | %s |" % (r["file"], r["checks"], "pass" if r["pass"] else "FAIL") for r in reports),
                "timing": "\n".join("| %s | %s |" % (k, "—" if v is None else v) for k, v in timing.items())})
        if not a.keep:
            shutil.rmtree(a.work, ignore_errors=True)
    sys.exit(code if not failed else 1)


if __name__ == "__main__":
    main()

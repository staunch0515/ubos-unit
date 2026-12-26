#!/usr/bin/env python3
"""One principal with roles of two Buks on one Server (PH-4 step 4, DEC-140 item 3; RB-9).

One command packs, signs and verifies the `leave` Buk 2.0 and the `rooms` Buk 1.0, starts
`ubos-server` (the `dev` preset for its test clock, grants computed from the policy set:
`--access policy`), installs both by change sets of two administrators and then acts as
people over HTTP — the identity API, the UBTP binding, the routes of pending changes and
the routes of the generated user interface, which are what a browser calls.

Two people hold a role of each Buk (step 3 of SCN-707):

  pat    created with the one role `leave.employee`; an administrator adds `rooms.user`
         later (`POST /api/v1/identity/principals/{did}/roles`), and takes it away again
  quinn  created with the set `rooms.user`, `leave.employee` (the first is the role of the
         execution context)

Each uses both Buks: asks for leave and has it approved, books a room, books a room that
needs approval (the workflow of the booking acts as the requester), decides the request
and the booking of somebody else, sees the classes of both in the navigation and their
lists. The people with one role stay what they were: a person of `leave` is refused
`rooms` and the other way round.

The node itself knows no package name: the roles are texts of the policies the Buks ship.

With `--browser` the Server also serves the built web client (`clients/web/dist`), and
Pat Novak, Chen Wei and Leave Staff sign in to the generated Web UI in Chromium
(`several_roles.mjs`, Playwright; `NODE_PATH`, default /opt/node-tools/node_modules):
the page names the roles, the navigation and the lists are those of both Buks for the
person with both roles.

Usage:
  python3 verify/scenarios/server/several_roles.py [--database "host=… user=… dbname=…"]
                                                   [--browser] [--web DIR]
                                                   [--report out.json] [--binary ubos-server]
                                                   [--forge forge] [--work DIR]

Without `--database` the Server runs in memory. The connection string holds no password
(`PGPASSWORD`); the role is a member of `ubos_app`. Standard library only; the helpers are
those of `scn_packages.py`. The exit status is 0 when every check passed.
"""

import argparse
import json
import os
import secrets
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(HERE)))
sys.path.insert(0, HERE)
import scn_packages as sp  # noqa: E402  (Node, Ubtp, check, the administrators)

check, CHECKS = sp.check, sp.CHECKS
ROOMS_POLICY = "b00c0000-0000-4000-8000-000000000002"
LEAVE_POLICY = "1eafe000-0000-4000-8000-000000000002"
PASSWORD = "Roles-pass-" + secrets.token_hex(6)
PENDING = "/api/v1/pending/acme/changes"
UI = "/api/v1/ui/acme/"
T0 = "2027-03-01T08:00:00.000000Z"
DAY = "2027-03-02"
# who, name, the roles at creation
PEOPLE = [
    ("lhead", "Leave Head", ["leave.employee"]),
    ("lhr", "Leave HR", ["leave.hr"]),
    ("lstaff", "Leave Staff", ["leave.employee"]),
    ("chen", "Chen Wei", ["rooms.user"]),
    ("jonas", "Jonas Berg", ["rooms.admin"]),
    ("pat", "Pat Novak", ["leave.employee"]),
    ("quinn", "Quinn Abara", ["rooms.user", "leave.employee"]),
]
EMPLOYEES = ["lhead", "lhr", "lstaff", "pat", "quinn"]
LEAVE_CLASSES = {"LeaveRequest", "Employee", "LeaveType"}
ROOMS_CLASSES = {"Room", "Booking"}


def at(day, hhmm):
    return "%sT%s:00.000000Z" % (day, hhmm)


def pack(a, work, project, name):
    """Pack, sign and verify a Forge project with keys of this run; archive, DID documents, record."""
    f = lambda n: os.path.join(work, name + "-" + n)  # noqa: E731
    for key in ("publisher.key", "verifier.key"):
        with open(f(key), "w") as fh:
            fh.write(secrets.token_hex(32) + "\n")
    for args in (
        ["pack", project, "--out", f("archive.buk")],
        ["sign", f("archive.buk"), "--key", f("publisher.key"), "--publisher", f("publisher.json")],
        ["verify", f("archive.buk"), "--publishers", f("publisher.json"), "--key", f("verifier.key"),
         "--did", "did:web:verifier.%s.check.ubos.example" % name, "--verifier", f("verifier.json"),
         "--at", "2026-01-01T00:00:00.000000Z", "--out", f("verification.json")],
    ):
        r = subprocess.run([a.forge] + args, capture_output=True, text=True)
        if r.returncode != 0:
            raise SystemExit("forge %s of %s: %s%s" % (args[0], name, r.stdout, r.stderr))
    return [json.load(open(f(n))) for n in ("archive.buk", "publisher.json", "verifier.json", "verification.json")]


def refused(err):
    return err is not None and err.get("code") in ("IAM.DENIED", "IAM.NOT_FOUND")


class Run:
    def __init__(self, node):
        self.node, self.tokens, self.did, self.sessions = node, {}, {}, {}
        self.numbers, self.room, self.emp = {}, {}, {}

    def http(self, method, path, body=None, who=None):
        return self.node.http(method, path, body, self.tokens.get(who) if who else None)[:2]

    def ident(self, method, path, body=None, who="admin"):
        return self.http(method, "/api/v1/identity/" + path, body, who)

    def port(self, who, target, name, params=None):
        r = self.sessions[who].mutate({"port": {"target": target, "name": name, "params": params or {}}})
        return (r["body"].get("result"), None) if r["type"] == "result" else (None, r["body"])

    def book(self, who, room, lo, hi, title):
        return self.port(who, self.room[room], "book", {"title": title, "start": at(DAY, lo), "end": at(DAY, hi)})

    def clock(self, to):
        st, r = self.http("POST", "/api/v1/admin/clock", {"set": to, "run": True}, "admin")
        check("the test clock is set to %s and its due work has run" % to,
              st == 200 and r.get("now") == to and not r.get("run", {}).get("timers", {}).get("failed"), (st, r))

    def approvals(self, who):
        st, box = self.http("GET", UI + "inbox", who=who)
        return box.get("approvals", []) if st == 200 else [("error", st, box)]

    def approve(self, who, pc):
        return self.http("POST", "%s/%s/approve" % (PENDING, pc), {}, who)

    def navigation(self, who):
        st, v = self.http("GET", UI + "navigation", who=who)
        text = json.dumps(v)
        return {c for c in LEAVE_CLASSES | ROOMS_CLASSES if st == 200 and '"%s"' % c in text}

    def rows(self, who, cls):
        st, v = self.http("POST", UI + "view", {"class": cls, "mode": "list"}, who)
        return len(v.get("rows", v.get("items", []))) if st == 200 and isinstance(v, dict) else -1

    def session(self, who):
        """A new protocol session of a person (the handshake states the roles the person holds now)."""
        self.sessions[who] = sp.Ubtp(self.node, self.tokens[who])

    # ---- the administrators, the people and the Buks -----------------------------------
    def setup(self):
        node = self.node
        self.tokens["admin"] = node.sign_in(*sp.ADMIN)
        self.clock(T0)
        _, p = self.ident("POST", "principals", {"kind": "human", "name": "Checker", "role": "admin"})
        self.ident("POST", "principals/%s/password" % p["did"], {"username": sp.CHECKER[0], "password": sp.CHECKER[1]})
        self.tokens["checker"] = node.sign_in(*sp.CHECKER)
        for who in ("admin", "checker"):
            self.session(who)

    def people(self):
        made = {}
        for who, name, roles in PEOPLE:
            # one role as it always was (`role`); several as the set `roles`
            body = {"kind": "human", "name": name}
            body.update({"role": roles[0]} if len(roles) == 1 else {"roles": roles})
            st, p = self.ident("POST", "principals", body)
            made[who] = (st, p)
            self.ident("POST", "principals/%s/password" % p["did"], {"username": who, "password": PASSWORD})
            self.did[who], self.tokens[who] = p["did"], self.node.sign_in(who, PASSWORD)
            self.session(who)
        one = [p for w, (st, p) in made.items() if w not in ("quinn",)]
        check("a principal created with one role is stored and answered as before: `role`, and no member `roles`",
              all(p.get("role") and "roles" not in p for p in one), one)
        q = made["quinn"][1]
        check("a principal created with a set of roles has the first as `role` and the set as `roles`",
              made["quinn"][0] == 200 and q.get("role") == "rooms.user" and q.get("roles") == ["rooms.user", "leave.employee"], q)

    def install(self, name, buk, publisher, verifier, record):
        for doc, role in ((publisher, "publisher"), (verifier, "verifier")):
            st, r = self.http("POST", "/api/v1/admin/buks/trust", {"did": doc, "role": role}, "admin")
            check("the %s of the %s archive is trusted" % (role, name), st == 200, (st, r))
        st, r = self.http("POST", "/api/v1/admin/buks/install", {"archive": buk, "verifications": [record]}, "admin")
        check("the installation of %s %s is staged with its verification record" % (name, buk["manifest"]["version"]),
              st == 200 and r.get("action") == "install", (st, r))
        cs = r.get("change_set")
        maker, checker = self.sessions["admin"], self.sessions["checker"]
        steps = [maker.change_set("submit", cs), checker.change_set("approve", cs), maker.change_set("merge", cs)]
        check("the change set of the installation of %s is submitted, approved by the second administrator and merged"
              % name, all(s["type"] == "result" for s in steps), steps)

    def installed(self):
        st, r = self.http("GET", "/api/v1/admin/buks", who="admin")
        listed = sorted((b.get("name"), b.get("version")) for b in (r.get("buks", []) if st == 200 else []) if not b.get("genesis"))
        self.numbers["buks"] = listed
        check("leave 2.0.0 and rooms 1.0.0 are installed on the one Server",
              listed == [("leave", "2.0.0"), ("rooms", "1.0.0")], (st, r))

    def organisation(self):
        """A department whose manager is Pat Novak; five employees; ten days each for two of them."""
        oid = lambda n: "1eafe000-0000-4000-8000-0000000c0%03d" % n  # noqa: E731
        self.emp = {w: oid(i) for i, w in enumerate(EMPLOYEES, 1)}
        names = {w: n for w, n, _ in PEOPLE}
        ch = [{"op": "create", "class": "Department", "object_id": oid(100), "slug": "roles-a", "body": {
            "code": "ROLES-A", "name": "Roles department", "head": "ubos://acme/Employee/roles-lhead",
            "manager": "ubos://acme/Employee/roles-pat"}}]
        for who in EMPLOYEES:
            ch.append({"op": "create", "class": "Employee", "object_id": self.emp[who], "slug": "roles-" + who, "body": {
                "code": "ROLES-" + who.upper(), "name": names[who], "department": "ubos://acme/Department/roles-a",
                "principal": self.did[who]}})
        ch.append({"op": "create", "class": "LeaveYear", "object_id": oid(200), "slug": "2027", "body": {
            "year": 2027, "start": "2027-01-01", "end": "2028-01-01", "state": "open"}})
        r = self.sessions["admin"].mutate({"commit": {"changes": ch, "message": "the organisation of the check"}})
        check("leave: a department, five employees and the leave year 2027 are committed", r["type"] == "result", r)
        _, e = self.port("lhr", LEAVE_POLICY, "set_hr_approver", {"employee": self.emp["lhr"]})
        errs = [e]
        for who in ("quinn", "lstaff"):
            errs.append(self.port("lhr", self.emp[who], "open_balance", {"leave_type": "annual", "days": 10})[1])
        check("leave: the HR approver is named and ten days of annual leave are opened for Quinn Abara and Leave Staff",
              all(x is None for x in errs), errs)

    def the_rooms(self):
        r, e = self.port("jonas", ROOMS_POLICY, "set_administrator", {"principal": self.did["jonas"]})
        errs = [e]
        for name, seats, extra in (("Atlas", 4, {}), ("Boardroom", 16, {"requires_approval": True, "manager": self.did["pat"]})):
            r, e = self.port("jonas", ROOMS_POLICY, "add_room", dict({"name": name, "capacity": seats}, **extra))
            self.room[name] = (r or {}).get("object_id")
            errs.append(e)
        check("rooms: Jonas Berg is the rooms administrator; Atlas is added, and the Boardroom, which requires approval, "
              "with Pat Novak as its room manager", all(x is None for x in errs) and all(self.room.values()), errs)

    # ---- one role: what it was -------------------------------------------------------
    def one_role(self):
        _, e = self.book("lstaff", "Atlas", "09:00", "10:00", "X")
        _, e2 = self.port("chen", self.emp["lstaff"], "request", {"leave_type": "annual", "first_day": "2027-03-10", "last_day": "2027-03-10"})
        navs = {w: sorted(self.navigation(w)) for w in ("lstaff", "chen")}
        self.numbers["navigation_one_role"] = navs
        check("a person with the one role leave.employee is refused the ports of rooms, a person with the one role "
              "rooms.user those of leave, and the navigation of each shows the classes of the own Buk only",
              refused(e) and refused(e2) and not set(navs["lstaff"]) & ROOMS_CLASSES and "LeaveRequest" in navs["lstaff"]
              and not set(navs["chen"]) & LEAVE_CLASSES and "Booking" in navs["chen"], (e, e2, navs))
        st, s = self.http("GET", UI + "session", who="chen")
        check("the session of a person with one role names the role and no set of roles",
              st == 200 and s.get("role") == "rooms.user" and "roles" not in s, (st, s))

    # ---- Pat Novak: a role added by an administrator ----------------------------------
    def add_role(self):
        _, e = self.book("pat", "Atlas", "09:00", "10:00", "Before")
        nav = self.navigation("pat")
        check("before: Pat Novak (leave.employee) is refused a booking and sees no class of rooms",
              refused(e) and not nav & ROOMS_CLASSES, (e, sorted(nav)))
        st, r = self.ident("POST", "principals/%s/roles" % self.did["pat"], {"add": ["rooms.user"]}, who="chen")
        check("a person who is no administrator does not change roles (IAM.DENIED, admin_required)",
              st == 403 and r.get("code") == "IAM.DENIED", (st, r))
        st, r = self.ident("POST", "principals/%s/roles" % self.did["pat"], {"add": ["rooms.user"]})
        p = r.get("principal", {}) if st == 200 else {}
        check("an administrator adds the role rooms.user to Pat Novak: the first role stays leave.employee, the roles "
              "are leave.employee and rooms.user", p.get("role") == "leave.employee" and p.get("roles") == ["leave.employee", "rooms.user"], (st, r))
        st, r = self.ident("GET", "principals/%s/roles" % self.did["pat"], who="pat")
        check("Pat Novak reads the own roles", st == 200 and r.get("roles") == ["leave.employee", "rooms.user"], (st, r))
        old = self.sessions["pat"].mutate({"port": {"target": ROOMS_POLICY, "name": "calendar", "params": {"from_day": DAY, "to_day": DAY}}})
        check("the protocol session Pat Novak had open is closed by the change (a session states the roles of its "
              "handshake); the sign-in stays", old["type"] == "error", old)
        self.session("pat")
        st, s = self.http("GET", UI + "session", who="pat")
        check("with the same sign-in the session of Pat Novak names the role leave.employee and both roles",
              st == 200 and s.get("role") == "leave.employee" and s.get("roles") == ["leave.employee", "rooms.user"], (st, s))

    # ---- both Buks by one person -----------------------------------------------------
    def both(self):
        navs = {w: sorted(self.navigation(w)) for w in ("pat", "quinn")}
        self.numbers["navigation_two_roles"] = navs
        check("SCN-707 step 3: the navigation of Pat Novak and of Quinn Abara shows the classes of both Buks",
              all(set(n) >= {"LeaveRequest", "Employee", "Room", "Booking"} for n in navs.values()), navs)
        # leave, by the person whose first role is the one of rooms
        q, e = self.port("quinn", self.emp["quinn"], "request", {"leave_type": "annual", "first_day": "2027-03-08", "last_day": "2027-03-09"})
        req = (q or {}).get("object_id")
        box = self.approvals("pat")
        check("leave: Quinn Abara (rooms.user first, leave.employee second) asks for two days; the request is pending "
              "in the inbox of the manager Pat Novak", e is None and req and len(box) == 1, (q, e, box))
        pc = box[0].get("pending_change_id") if len(box) == 1 else None
        st, v = self.approve("chen", pc)
        st2, v2 = self.approve("pat", pc)
        check("leave: a person of rooms only does not decide it; Pat Novak approves it",
              st in (403, 404) and st2 == 200 and v2.get("state") == "applied", (st, v, st2, v2))
        # rooms, by the person whose first role is the one of leave
        b, e = self.book("pat", "Atlas", "09:00", "10:00", "Planning")
        check("rooms: Pat Novak (leave.employee first, rooms.user second) books Atlas 09:00-10:00 — confirmed at once",
              e is None and (b or {}).get("state") == "confirmed", (b, e))
        _, e = self.book("quinn", "Atlas", "09:30", "10:30", "Clash")
        b2, e2 = self.book("quinn", "Atlas", "10:00", "11:00", "Review")
        check("rooms: Quinn Abara is refused the overlapping slot (room_occupied) and books 10:00-11:00",
              e is not None and "room_occupied" in json.dumps(e) and e2 is None and (b2 or {}).get("state") == "confirmed", (e, b2, e2))
        # a booking that needs approval, decided by a person whose second role admits the decision
        c, e = self.book("chen", "Boardroom", "13:00", "14:00", "Offsite")
        box = self.approvals("pat")
        pc = box[0].get("pending_change_id") if len(box) == 1 else None
        st, v = self.approve("lstaff", pc)
        st2, v2 = self.approve("pat", pc)
        s, _ = self.port("chen", (c or {}).get("booking"), "status")
        check("rooms: Chen Wei's booking of the Boardroom is pending in the inbox of its room manager Pat Novak; a "
              "person of leave only does not decide it; Pat Novak approves it and it is confirmed",
              e is None and (c or {}).get("state") == "pending" and c.get("decider") == self.did["pat"] and len(box) == 1
              and st in (403, 404) and st2 == 200 and v2.get("state") == "applied" and (s or {}).get("state") == "confirmed",
              (c, e, box, st, v, st2, v2, s))
        # the workflow of a booking acts as its requester, in every role the requester holds
        m, e = self.book("pat", "Boardroom", "15:00", "16:00", "Board")
        his = self.approvals("jonas")
        pc = his[0].get("pending_change_id") if len(his) == 1 else None
        st, v = self.approve("pat", pc)
        st2, v2 = self.approve("jonas", pc)
        s, _ = self.port("pat", (m or {}).get("booking"), "status")
        check("rooms: Pat Novak books the Boardroom herself — pending with the rooms administrator, whom the approval "
              "workflow of the booking reached acting as Pat Novak; she cannot approve it, Jonas Berg does, and it is confirmed",
              e is None and (m or {}).get("state") == "pending" and m.get("decider") == self.did["jonas"] and len(his) == 1
              and st == 403 and st2 == 200 and v2.get("state") == "applied" and (s or {}).get("state") == "confirmed",
              (m, e, his, st, v, st2, v2, s))
        # the lists of the generated user interface
        rows = {w: {c: self.rows(w, c) for c in ("Booking", "LeaveRequest", "Room")} for w in ("pat", "quinn", "chen", "lstaff")}
        self.numbers["rows"] = rows
        check("the generated lists: Pat Novak and Quinn Abara see bookings, rooms and leave requests; Chen Wei no leave "
              "request, Leave Staff no booking and no room",
              all(rows[w]["Booking"] >= 4 and rows[w]["Room"] == 2 and rows[w]["LeaveRequest"] >= 1 for w in ("pat", "quinn"))
              and rows["chen"]["LeaveRequest"] <= 0 and rows["lstaff"]["Booking"] <= 0 and rows["lstaff"]["Room"] <= 0, rows)
        # the leave request, after the work of its workflow
        self.clock("2027-03-01T09:00:00.000000Z")
        q, e = self.port("quinn", req, "status")
        bal, e2 = self.port("quinn", self.emp["quinn"], "balance", {"leave_type": "annual"})
        fields = (bal or {}).get("fields") or {}
        self.numbers["leave"] = {"state": (q or {}).get("state"), "balance": fields}
        check("leave: the request of Quinn Abara is approved and the balance is 10 - 2 = 8 days, none reserved",
              e is None and e2 is None and (q or {}).get("state") == "approved"
              and {k: fields.get(k) for k in ("balance", "reserved")} == {"balance": 8, "reserved": 0}, (q, e, bal, e2))

    # ---- the same in a browser (--browser) ---------------------------------------------
    def browser(self, work):
        person = lambda who, roles, sees, hidden, lists: {  # noqa: E731
            "name": next(n for w, n, _ in PEOPLE if w == who), "username": who, "password": PASSWORD,
            "roles": roles, "sees": sees, "hidden": hidden, "lists": lists}
        info = {"url": self.node.base + "/app/", "people": [
            person("pat", ["leave.employee", "rooms.user"], ["Booking", "Room", "LeaveRequest", "Employee"], [],
                   {"Booking": 4, "Room": 2, "LeaveRequest": 1}),
            person("chen", ["rooms.user"], ["Booking", "Room"], ["LeaveRequest", "Employee"], {"Booking": 4}),
            person("lstaff", ["leave.employee"], ["LeaveRequest", "Employee"], ["Booking", "Room"], {"Employee": 1}),
        ]}
        path = os.path.join(work, "browser.json")
        with open(path, "w") as fh:
            json.dump(info, fh)
        env = dict(os.environ, NODE_PATH=os.environ.get("NODE_PATH", "/opt/node-tools/node_modules"))
        r = subprocess.run(["node", os.path.join(HERE, "several_roles.mjs"), path], capture_output=True, text=True,
                           env=env, timeout=600)
        try:
            found = json.loads(r.stdout.strip().splitlines()[-1])["checks"]
        except (ValueError, IndexError, KeyError):
            found = [{"check": "browser: the script ran", "ok": False, "detail": (r.stdout + r.stderr)[-1500:]}]
        for c in found:
            check(c["check"], c["ok"], c.get("detail"))
        self.numbers["browser_checks"] = len(found)

    # ---- a role removed ---------------------------------------------------------------
    def remove_role(self):
        st, r = self.ident("POST", "principals/%s/roles" % self.did["pat"], {"remove": ["rooms.user"]})
        p = r.get("principal", {}) if st == 200 else {}
        check("an administrator removes the role rooms.user from Pat Novak: one role is stored as one role again",
              p.get("role") == "leave.employee" and "roles" not in p, (st, r))
        self.session("pat")
        _, e = self.book("pat", "Atlas", "11:00", "12:00", "After")
        nav = self.navigation("pat")
        st, v = self.http("POST", UI + "view", {"object": self.emp["pat"]}, "pat")
        check("after: Pat Novak is refused a booking and sees no class of rooms; her own record of leave is still hers "
              "to read", refused(e) and not nav & ROOMS_CLASSES and "LeaveRequest" in nav and st == 200,
              (e, sorted(nav), st, str(v)[:300]))
        st, log = self.ident("GET", "security-log?limit=1000")
        changes = [x["record"] for x in (log.get("entries", []) if st == 200 else []) if x.get("kind") == "principal.roles"]
        self.numbers["role_changes_logged"] = len(changes)
        check("the security log holds the two changes of the roles of Pat Novak with the roles before and after",
              [(c.get("from"), c.get("to")) for c in changes if c.get("principal") == self.did["pat"]]
              == [(["leave.employee"], ["leave.employee", "rooms.user"]), (["leave.employee", "rooms.user"], ["leave.employee"])],
              changes)


def main():
    ap = argparse.ArgumentParser(description="One principal with roles of two Buks on one Server.")
    ap.add_argument("--database", help='PostgreSQL connection string without a password, e.g. "host=127.0.0.1 user=u dbname=d"')
    ap.add_argument("--report", help="write the JSON report to this file")
    ap.add_argument("--binary", default=os.path.join(ROOT, "target", "debug", "ubos-server"))
    ap.add_argument("--forge", default=os.path.join(ROOT, "target", "debug", "forge"))
    ap.add_argument("--work", help="working directory (default: a temporary directory)")
    ap.add_argument("--browser", action="store_true", help="also sign in to the generated Web UI in Chromium")
    ap.add_argument("--web", default=os.path.join(ROOT, "clients", "web", "dist"), help="the built web client (--browser)")
    a = ap.parse_args()
    a.access = "policy"
    work = a.work or tempfile.mkdtemp(prefix="several-roles-")
    os.makedirs(work, exist_ok=True)
    if a.browser:
        if not os.path.isfile(os.path.join(a.web, "index.html")):
            raise SystemExit("--browser needs the built web client in %s (npm ci && npm run build in clients/web)" % a.web)
        # the Server of the helpers, started with the web client as well
        wrapper = os.path.join(work, "ubos-server-web")
        with open(wrapper, "w") as fh:
            fh.write('#!/bin/sh\nexec "%s" --web "%s" "$@"\n' % (os.path.abspath(a.binary), os.path.abspath(a.web)))
        os.chmod(wrapper, 0o755)
        a.binary = wrapper
    leave = pack(a, work, os.path.join(ROOT, "buks", "leave", "v2.0"), "leave")
    rooms = pack(a, work, os.path.join(ROOT, "buks", "rooms", "v1.0"), "rooms")
    node = sp.Node(a, work)
    run, failure = Run(node), None
    try:
        try:
            run.setup()
            run.install("leave", *leave)
            run.install("rooms", *rooms)
            run.installed()
            run.people()
            run.organisation()
            run.the_rooms()
            for step in (run.one_role, run.add_role, run.both):
                step()
            if a.browser:
                run.browser(work)
            run.remove_role()
        except SystemExit as e:
            failure = "stopped: %s" % (e.code,)
        except Exception as e:  # the report is written also when the run breaks
            import traceback
            failure = "%s: %s\n%s" % (type(e).__name__, e, traceback.format_exc())
            check("the run completes", False, failure)
    finally:
        node.stop()
    failed = [c for c in CHECKS if not c["ok"]]
    ok = not failed and failure is None
    if a.report:
        with open(a.report, "w", encoding="utf-8") as fh:
            json.dump({"suite": "several-roles-server-check", "backend": "postgres" if a.database else "memory",
                       "browser": bool(a.browser), "archives": {"leave": leave[0]["root"], "rooms": rooms[0]["root"]},
                       "result": "pass" if ok else "fail", "failure": failure, "numbers": run.numbers,
                       "checks": CHECKS, "passed": len(CHECKS) - len(failed), "failed": len(failed)}, fh, indent=1)
            fh.write("\n")
    print("%d checks, %d failed on %s" % (len(CHECKS), len(failed), "PostgreSQL" if a.database else "memory"))
    print("several roles on a Server: %s" % ("PASS" if ok else "FAIL"), flush=True)
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()

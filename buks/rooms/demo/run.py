#!/usr/bin/env python3
"""The demonstration of the `rooms` Buk (PH-4 step 3, part 3c; DEC-137, DEC-138;
VER-SCN-4510, EXIT-4-18).

One command starts a UBOS Server, installs the Buk, replays the sample week 2027-03-01 …
2027-03-05 of `buks/rooms/sample/` through the API and compares every outcome with the
expected outcomes, which were computed independently of UBOS (`sample/tools/expected.py`):

  1. find the packed Buk in `buks/rooms/dist/` (built by `buks/rooms/build.sh` when that
     script exists and `dist/` is missing); without it the demonstration is SKIPPED with a
     message and the exit status 0;
  2. start `ubos-server` in the `dev` preset — for its test clock — with `--access policy`
     and set the clock to the start of the week;
  3. create a second administrator (maker-checker) and a principal per person of the sample
     with the role the policies of the Buk name; trust the publisher and the verifier,
     stage, approve and merge the archive;
  4. bring the rooms to the sample organisation by the ports of the rooms policy: the
     rooms administrator names himself, then adds the three rooms — the Boardroom with
     its room manager; the people are principals of this Server;
  5. go through the actions of the week in order: set the clock to the time of the action
     with `run: true` — stopping at the start of every slot whose booking the sample lets
     expire — and act as the person who acts: book, move, cancel, approve, reject, withdraw,
     maintain the rooms, list the calendar and a person's own bookings. Every answer is
     compared with the sample: accepted or refused, the reason, the rule, the slots in
     the way, the state, the inbox the booking is in, the number of stored bookings;
  6. read every booking and its history back and compare the three tables with
     `expected-bookings.csv`, `expected-refusals.csv` and `expected-calendar.csv`;
  7. SCN-702 A2 for real: submissions of one free slot at the same moment, every one on a
     session and a thread of its own, repeated — exactly one is accepted each time;
  8. the requester by construction (DEC-140 item 1, FR-ROOMS-021 criterion 3): the form of
     the submission port takes no requester, and the stored requester of every booking is
     the person who submitted it;
  9. a slot that starts at the instant of its submission is refused (DEC-140 item 2);
 10. write a JSON report.

Everything goes over HTTP: the operator routes of the Server, UBTP over `POST /ubtp/v1`
and the routes of the generated user interface (inbox, history).

The demonstration holds the names of the Buk in ONE place, `NAMES` below: classes, ports,
parameters, fields, roles, the registered codes of the refusals. They are the names of
version 1.0 (`buks/rooms/v1.0/`, `buks/rooms/README.md`); `--names FILE.json` overrides any
of them without a change of this script. The three findings the owner decided with DEC-140
(RB-5, RB-7 and RB-9 of `verify/reports/ph4-3b/README.md`) are in `OPEN` below: RB-5 and
RB-7 are built, RB-9 is part of step 4.

Usage:
  python3 buks/rooms/demo/run.py [--backend memory|postgres] [--database "host=… user=… dbname=…"]
                                 [--report out.json] [--port-ends] [--names FILE.json] [--dist DIR]
                                 [--binary ubos-server] [--forge forge] [--work DIR]

Without `--backend` the Server runs in memory (on PostgreSQL when `--database` is given).
The connection string holds no password: use `PGPASSWORD` or a trusted connection.
`--port-ends` ends a decision "through the programming interface" (SCN-705 steps 1 and 3)
by the ports of the booking (`reject`, `cancel`) instead of the kernel's routes of the
pending change — for a kernel that does not yet tell the package of every end of a decision
(FR-FLOW-047, BPA 1.0.1; DEC-136 item 1). Until then the demonstration passes with this
option only: without it the booking of A044 stays pending. The exit status is 0 when every check passed and the three tables are equal.
Standard library only; the helpers are those of `verify/scenarios/server/scn_packages.py`.
"""

import argparse
import csv
import glob
import json
import os
import secrets
import shutil
import subprocess
import sys
import tempfile
import threading
import time

HERE = os.path.dirname(os.path.abspath(__file__))
BUK = os.path.dirname(HERE)
ROOT = os.path.dirname(os.path.dirname(BUK))
SAMPLE = os.path.join(BUK, "sample")
sys.path.insert(0, os.path.join(ROOT, "verify", "scenarios", "server"))
import scn_packages as sp  # noqa: E402  (Node, Ubtp, check, the administrators)

check, CHECKS = sp.check, sp.CHECKS

# ---- the names of the Buk: the only place this script knows them -------------------------
NAMES = {
    "buk": "rooms",                       # dist/<buk>-<version>.buk, <buk>-<version>.verification.json
    "roles": {"user": "rooms.user", "admin": "rooms.admin"},
    "classes": {"room": "Room", "booking": "Booking", "policy": "RoomsPolicy"},
    # ports: the name, and the names of the parameters
    "ports": {
        "book": {"on": "room", "name": "book", "title": "title", "start": "start", "end": "end"},
        "move": {"on": "booking", "name": "move", "start": "start", "end": "end"},
        "cancel": {"on": "booking", "name": "cancel", "reason": "reason"},
        "reject": {"on": "booking", "name": "reject", "reason": "reason"},
        "set_approval": {"on": "room", "name": "set_approval", "requires_approval": "requires_approval", "manager": "manager"},
        "retire": {"on": "room", "name": "retire"},
        "add_room": {"on": "policy", "name": "add_room", "room": "name", "capacity": "capacity",
                     "requires_approval": "requires_approval", "manager": "manager"},
        "set_administrator": {"on": "policy", "name": "set_administrator", "administrator": "principal"},
        "room_calendar": {"on": "room", "name": "calendar", "from_day": "from_day", "to_day": "to_day", "include_final": "include_final"},
        "calendar": {"on": "policy", "name": "calendar", "from_day": "from_day", "to_day": "to_day", "include_final": "include_final"},
        "my_bookings": {"on": "policy", "name": "my_bookings"},
    },
    # fields of the stored objects
    "room": {"name": "name", "capacity": "capacity", "requires_approval": "requires_approval", "manager": "manager"},
    "policy": {"administrator": "administrator"},
    "booking": {"room": "room_id", "requester": "requester", "title": "title", "start": "start", "end": "end",
                "submitted_at": "submitted_at", "decider": "decider", "decided_by": "decided_by",
                "decided_at": "decided_at", "reason": "reason", "cancelled_by": "cancelled_by"},
    # members of a row of a calendar or own-bookings listing; several names are tried in order
    "row": {"booking": ["booking", "object_id"], "room": ["room", "room_name"], "start": ["start"], "end": ["end"],
            "title": ["title"], "requester": ["requester"], "state": ["state"]},
    # a refusal of the logic is recognised by its business name: the first word of
    # `details.message` (FR-ROOMS, reading rule 4; the head of v1.0/logic/rooms.yaml).
    # Where the kernel refuses by itself — a port that is not available in the state of
    # its object, the approval rule, a failed guard of a port, which has no name (finding
    # RB-6) — the registered code tells, per kind of action.
    "refusals": {
        "book": {"FLOW.PORT_UNAVAILABLE": "room_retired"},
        "move": {"FLOW.GUARD_FAILED": "not_requester"},
        "cancel": {"FLOW.PORT_UNAVAILABLE": "not_cancellable"},
        "approve": {"IAM.DENIED": "not_approver"},
        "reject": {"FLOW.GUARD_FAILED": "not_approver"},
        "set_approval": {}, "set_administrator": {}, "retire": {},
    },
    # the names of the rules of a valid slot (FR-ROOMS-022) in the details of invalid_slot
    "rules": {"start_before_end": "start_before_end", "same_day": "same_day", "quarter_hours": "quarter_hours"},
}
# The three findings that needed the owner (verify/reports/ph4-3b/README.md, RB-5, RB-7,
# RB-9), decided with DEC-140. Every check a decision touches carries its mark in its name.
OPEN = {
    # RB-5 (DEC-140 item 1): `book` takes no requester — the requester is the caller.
    # FR-ROOMS-021 criterion 3 is checked by inspection of the form of the port and by the
    # stored requester of every booking; the sample has no submission in another's name.
    "RB-5": "by_construction",
    # RB-7 (DEC-140 item 2): a slot that starts at the instant of its submission is
    # "refused" with slot_in_past (FR-ROOMS-022: "later than the time of submission").
    "RB-7": "refused",
    # RB-9: a principal has one role, so rooms.admin includes what rooms.user may do; the
    # rooms administrator is created with the role of the administrators only.
    "RB-9": "one_role",
}
REASONS = ["manager_required", "manager_is_administrator", "room_retired", "invalid_slot",
           "slot_in_past", "room_occupied", "not_allowed", "not_cancellable", "not_approver"]
PENDING = "/api/v1/pending/acme/changes"
UI = "/api/v1/ui/acme/"
PASSWORD = "Rooms-pass-" + secrets.token_hex(6)
RACERS, RACE_DAYS = 12, ["2027-03-08", "2027-03-09", "2027-03-10"]


def merge(into, over):
    for k, v in over.items():
        if isinstance(v, dict) and isinstance(into.get(k), dict):
            merge(into[k], v)
        else:
            into[k] = v


def canonical(t):
    """An instant of the sample (2027-03-01T10:00Z) in the canonical form of BPA."""
    return t[:16] + ":00.000000Z" if t else t


def minute(t):
    """An instant of the Server in the form of the sample, to the minute."""
    return t[:16] + "Z" if isinstance(t, str) and len(t) >= 16 else (t or "")


def before(t):
    """One microsecond before a canonical instant on a full minute."""
    import datetime
    d = datetime.datetime.strptime(t[:16], "%Y-%m-%dT%H:%M") - datetime.timedelta(microseconds=1)
    return d.strftime("%Y-%m-%dT%H:%M:%S.%fZ")


def load_json(*path):
    with open(os.path.join(*path), encoding="utf-8") as fh:
        return json.load(fh)


def load_csv(name):
    with open(os.path.join(SAMPLE, name), encoding="utf-8", newline="") as fh:
        return [row for row in csv.reader(fh)]


def reason_of(err, kind):
    """The business name of a refusal, its rule and the slots in the way."""
    d = err.get("details") or err.get("explanation") or {}
    msg = d.get("message", "") if isinstance(d, dict) else d
    first = msg.split(":")[0].strip() if isinstance(msg, str) else ""
    table = NAMES["refusals"].get(kind, {})
    if first in REASONS:
        reason = first
    else:
        reason = table.get(err.get("code"), "%s %s" % (err.get("code"), first))
    rule = d.get("rule", "") if isinstance(d, dict) and reason == "invalid_slot" else ""
    rule = {v: k for k, v in NAMES["rules"].items()}.get(rule, rule)
    slots = d.get("slots") if isinstance(d, dict) and reason == "room_occupied" else None
    slots = " ".join("%s/%s" % (minute(s.get("start")), minute(s.get("end"))) for s in slots or [])
    return reason, rule, slots


class Demo:
    def __init__(self, node, a):
        self.node, self.a = node, a
        self.org = load_json(SAMPLE, "organisation.json")
        self.src = load_json(SAMPLE, "actions-2027-w09.json")
        self.expected = {n: load_csv("expected-%s.csv" % n) for n in ("bookings", "refusals", "calendar")}
        rows = lambda n: [dict(zip(self.expected[n][0], r)) for r in self.expected[n][1:]]  # noqa: E731
        self.exp_book = {r["booking"]: r for r in rows("bookings")}
        self.exp_ref = {r["action"]: r for r in rows("refusals")}
        self.exp_cal = {}
        for r in rows("calendar"):
            self.exp_cal.setdefault(r["listing"], []).append(r)
        # the instants at which the sample lets a booking expire: the clock stops there
        self.expiries = {}
        for r in self.exp_book.values():
            for step in r["history"].split(" | "):
                if " expired " in step + " ":
                    self.expiries.setdefault(canonical(step.split(" ")[0]), []).append(r["booking"])
        self.names = {p["id"]: p["name"] for p in self.org["people"]}
        self.sessions, self.did, self.tokens, self.who = {}, {}, {}, {}
        self.rooms, self.room_of = {}, {}      # room id of the sample -> object identifier, and back
        self.policy = None
        self.oid, self.label = {}, {}          # booking label -> object identifier, and back
        self.first_state, self.first_slot, self.stored, self.withdrawn = {}, {}, 0, {}
        self.submitter = {}       # label -> the person who submitted the booking
        self.refused, self.listed = [], []     # rows of the refusals and of the listings, as seen
        self.now, self.calls, self.timings, self.numbers = None, 0, {}, {}
        self.archive = self.record = None

    # ---- the API ------------------------------------------------------------------------
    def http(self, method, path, body=None, who=None):
        self.calls += 1
        return self.node.http(method, path, body, self.tokens.get(who) if who else None)[:2]

    def target(self, port, a=None, booking=None):
        on = NAMES["ports"][port]["on"]
        if on == "policy":
            return self.policy
        return self.rooms.get((a or {}).get("room")) if on == "room" else booking

    def port(self, who, port, target, session=None, **params):
        """Call a port as a person; (result, None) or (None, error body)."""
        spec = NAMES["ports"][port]
        self.calls += 1
        if not target:
            return None, {"code": "DEMO.NO_TARGET", "details": {"message": "no object for the port %s" % port}}
        body = {"port": {"target": target, "name": spec["name"],
                         "params": {spec[k]: v for k, v in params.items() if v is not None}}}
        r = (session or self.sessions[who]).mutate(body)
        return (r["body"].get("result"), None) if r["type"] == "result" else (None, r["body"])

    def query(self, cls):
        self.calls += 1
        r = self.sessions["admin"].send("query", {"query": {"from": cls, "limit": 1000}, "branch": "main"})
        if r["type"] != "result":
            raise SystemExit("query %s: %s" % (cls, json.dumps(r["body"])))
        return r["body"]["items"]

    def clock(self, to):
        """Set the test clock and run the work that is due at it."""
        if to == self.now:
            return
        st, r = self.http("POST", "/api/v1/admin/clock", {"set": to, "run": True}, "admin")
        run = r.get("run", {}) if st == 200 else {}
        if st != 200 or r.get("now") != to or run.get("timers", {}).get("failed"):
            check("the clock is set to %s and its due work has run" % to, False, (st, r))
            raise SystemExit(1)
        self.now = to

    def advance(self, to):
        """Move the clock to an instant, stopping at the start of every slot whose booking
        the sample lets expire: pending one microsecond before, expired at the instant."""
        for t in sorted(x for x in self.expiries if (self.now or "") < x <= to):
            labels = [b for b in self.expiries[t] if b in self.oid]
            self.clock(before(t))
            was = [self.bookings().get(self.oid[b], {}).get("state") for b in labels]
            self.clock(t)
            now = [self.bookings().get(self.oid[b], {}).get("state") for b in labels]
            boxes = [w for w in self.did for b in labels if self.in_inbox(w, self.oid[b])]
            check("%s: %s still pending one microsecond before the start of the slot, expired at the start, in "
                  "nobody's inbox (FR-ROOMS-033)" % (minute(t), ", ".join(self.expiries[t])),
                  labels == self.expiries[t] and set(was) == {"pending"} and set(now) == {"expired"} and not boxes,
                  (labels, was, now, boxes))
        self.clock(to)

    def bookings(self):
        """Every stored booking: object identifier -> {state, body}."""
        return {x["object_id"]: x for x in self.query(NAMES["classes"]["booking"])}

    def inbox(self, who):
        st, box = self.http("GET", UI + "inbox", who=who)
        return box.get("approvals", []) if st == 200 and isinstance(box, dict) else []

    def in_inbox(self, who, oid):
        return bool(oid) and any(oid in json.dumps(i) for i in self.inbox(who))

    def person(self, did):
        return self.who.get(did, did or "")

    # ---- 3: principals and the installation ----------------------------------------------
    def principals(self):
        node = self.node
        self.tokens["admin"] = node.sign_in(*sp.ADMIN)
        self.clock(canonical(self.src["starts_at"]))
        ident = lambda m, p, b=None: self.http(m, "/api/v1/identity/" + p, b, "admin")  # noqa: E731
        _, p = ident("POST", "principals", {"kind": "human", "name": "Checker", "role": "admin"})
        ident("POST", "principals/%s/password" % p["did"], {"username": sp.CHECKER[0], "password": sp.CHECKER[1]})
        self.tokens["checker"] = node.sign_in(*sp.CHECKER)
        admin = self.org["rooms_administrator"]
        for person in self.org["people"]:
            # RB-9: one role per principal — the rooms administrator has the role of the
            # administrators, which includes what a person who books may do
            role = NAMES["roles"]["admin" if person["id"] == admin else "user"]
            st, p = ident("POST", "principals", {"kind": "human", "name": person["name"], "role": role})
            st2, _ = ident("POST", "principals/%s/password" % p.get("did"), {"username": person["id"], "password": PASSWORD})
            if st == 200 and st2 == 200:
                self.did[person["id"]] = p["did"]
                self.tokens[person["id"]] = node.sign_in(person["id"], PASSWORD)
        self.who = {d: w for w, d in self.did.items()}
        for who in self.tokens:
            self.sessions[who] = sp.Ubtp(node, self.tokens[who])
        check("a principal and a session per person of the sample (%d): %s with the role %s, the others with %s "
              "[RB-9: %s]" % (len(self.org["people"]), admin, NAMES["roles"]["admin"], NAMES["roles"]["user"], OPEN["RB-9"]),
              len(self.did) == len(self.org["people"]), self.did)
        st, r = self.http("GET", "/readyz")
        check("the Server computes grants from the policy set (readiness: access policy)",
              st == 200 and r.get("access") == "policy", (st, r))

    def install(self):
        a = self.a
        self.archive, self.record = load_json(a.archive), load_json(a.verification)
        for doc, role in ((load_json(a.dist, "publisher.json"), "publisher"), (load_json(a.dist, "verifier.json"), "verifier")):
            st, r = self.http("POST", "/api/v1/admin/buks/trust", {"did": doc, "role": role}, "admin")
            check("the %s %s is trusted" % (role, doc.get("id")), st == 200, (st, r))
        version = self.archive["manifest"]["version"]
        st, r = self.http("POST", "/api/v1/admin/buks/install", {"archive": self.archive, "verifications": [self.record]}, "admin")
        check("the installation of %s %s is staged" % (NAMES["buk"], version), st == 200 and r.get("action") == "install", (st, r))
        cs = r.get("change_set")
        maker, checker = self.sessions["admin"], self.sessions["checker"]
        steps = [maker.change_set("submit", cs), checker.change_set("approve", cs), maker.change_set("merge", cs)]
        check("the change set of the installation is submitted, approved by the second administrator and merged",
              all(s["type"] == "result" for s in steps), steps)
        st, r = self.http("GET", "/api/v1/admin/buks/item?buk=" + NAMES["buk"], who="admin")
        check("%s %s is installed and verified" % (NAMES["buk"], version),
              st == 200 and r.get("status") == "installed" and r.get("version") == version
              and r.get("archive_root") == self.archive.get("root"), (st, r))

    # ---- 4: the sample organisation -------------------------------------------------------
    def organisation(self):
        """The rooms administrator, then the three rooms by the port that adds a room: the
        Buk ships no room, and nobody writes one directly (finding RB-10)."""
        f, admin = NAMES["room"], self.org["rooms_administrator"]
        policy = self.query(NAMES["classes"]["policy"])
        self.policy = policy[0]["object_id"] if len(policy) == 1 else None
        r, e = self.port("chen", "add_room", self.policy, room="Cedar", capacity=2)
        check("the Buk ships one object of the rooms policy and no room; a person with the role %s does not add one "
              "(IAM.DENIED)" % NAMES["roles"]["user"],
              self.policy is not None and not self.query(NAMES["classes"]["room"]) and (e or {}).get("code") == "IAM.DENIED",
              (len(policy), r, e))
        r, e = self.port(admin, "set_administrator", self.policy, administrator=self.did[admin])
        check("%s (%s) is named the rooms administrator" % (self.names[admin], NAMES["roles"]["admin"]), e is None, (r, e))
        for room in self.org["rooms"]:
            r, e = self.port(admin, "add_room", self.policy, room=room["name"], capacity=room["capacity"],
                             requires_approval=room["requires_approval"], manager=self.did.get(room["manager"]))
            self.rooms[room["id"]] = (r or {}).get("object_id")
            check("the room %s is added by the rooms administrator" % room["name"], e is None and self.rooms[room["id"]], (r, e))
        self.room_of = {v: k for k, v in self.rooms.items()}
        got = {x["body"].get(f["name"]): x for x in self.query(NAMES["classes"]["room"])}
        want = {r["name"]: (self.rooms[r["id"]], r["capacity"], r["requires_approval"], self.did.get(r["manager"]), "active")
                for r in self.org["rooms"]}
        have = {n: (x["object_id"], x["body"].get(f["capacity"]), bool(x["body"].get(f["requires_approval"])),
                    x["body"].get(f["manager"]), x.get("state")) for n, x in got.items()}
        stored = self.query(NAMES["classes"]["policy"])[0]["body"].get(NAMES["policy"]["administrator"])
        check("FR-ROOMS-011: Atlas (4) and Birch (8) without approval, the Boardroom (16) requires approval and names "
              "Ines Moreau; the rooms administrator is Jonas Berg", have == want and stored == self.did[admin], (have, want, stored))
        self.stored = len(self.bookings())
        check("no booking exists before the week", self.stored == 0, self.stored)

    # ---- 5: the week ------------------------------------------------------------------------
    def pending_change(self, oid, actor):
        """The pending change that waits for the decision of a booking: the one whose
        requirements name the booking or an object the booking names."""
        if not oid:
            return None
        body = self.bookings().get(oid, {}).get("body", {})
        near = {oid} | {v for v in body.values() if isinstance(v, str) and len(v) == 36}
        for who in (actor, "admin"):
            st, r = self.http("GET", PENDING + "?state=pending&limit=1000", who=who)
            for c in (r.get("items", []) if st == 200 else []):
                if c.get("state", "pending") == "pending" and (
                        any(q.get("object_id") in near for q in c.get("requirements", [])) or oid in json.dumps(c)):
                    return c["pending_change_id"]
        return None

    def decide(self, a, oid, what, body):
        """A decision on the pending change of a booking through the kernel's route."""
        pc = self.pending_change(oid, a["by"])
        if pc is None:
            return None, {"code": "DEMO.NO_PENDING_CHANGE", "details": {"message": "no pending change waits for the booking"}}
        st, v = self.http("POST", "%s/%s/%s" % (PENDING, pc, what), body, a["by"])
        return (v, None) if st == 200 else (None, v)

    def act(self, a):
        """One action of the sample; (result, error, kind of refusal table)."""
        k, by = a["action"], a["by"]
        oid = self.oid.get(a.get("booking")) if k != "book" else None
        if k == "book":
            # FR-ROOMS-021 (3), DEC-140 item 1: the port takes no requester
            return self.port(by, "book", self.rooms[a["room"]], title=a["title"], start=canonical(a["start"]),
                             end=canonical(a["end"])) + ("book",)
        if k == "move":
            return self.port(by, "move", oid, start=canonical(a["start"]), end=canonical(a["end"])) + ("move",)
        if k == "cancel":
            return self.port(by, "cancel", oid, reason=a.get("reason")) + ("cancel",)
        if k == "approve":
            return self.decide(a, oid, "approve", {}) + ("approve",)
        if k == "reject":
            if a.get("via") == "decision" and not self.a.port_ends:
                return self.decide(a, oid, "reject", {"comment": a["reason"]}) + ("reject",)
            return self.port(by, "reject", oid, reason=a["reason"]) + ("reject",)
        if k == "withdraw":
            if self.a.port_ends:
                return self.port(by, "cancel", oid) + ("cancel",)
            return self.decide(a, oid, "withdraw", {}) + ("cancel",)
        if k == "set_approval":
            return self.port(by, k, self.rooms[a["room"]], requires_approval=a["requires_approval"],
                             manager=self.did.get(a.get("manager"))) + (k,)
        if k == "set_administrator":
            return self.port(by, k, self.policy, administrator=self.did[a["administrator"]]) + (k,)
        if k == "retire":
            return self.port(by, k, self.rooms[a["room"]]) + (k,)
        raise SystemExit("unknown action %s" % k)

    def listing(self, a):
        days = {"from_day": a.get("from_day"), "to_day": a.get("to_day"), "include_final": True if a.get("include_final") else None}
        if a["action"] == "my_bookings":
            rows, e = self.port(a["by"], "my_bookings", self.policy)
        elif a.get("room"):
            rows, e = self.port(a["by"], "room_calendar", self.rooms[a["room"]], **days)
        else:
            rows, e = self.port(a["by"], "calendar", self.policy, **days)
        rows = rows.get("items", rows.get("rows")) if isinstance(rows, dict) else rows
        want = self.exp_cal.get(a["id"], [])
        head = [want[0][c] for c in self.expected["calendar"][0][:8]] if want else [a["id"]]
        got, rooms = [], {r["name"]: r["id"] for r in self.org["rooms"]}
        member = lambda row, m: next((row[n] for n in NAMES["row"][m] if n in row), "")  # noqa: E731
        for row in rows if isinstance(rows, list) else []:
            room = member(row, "room")
            room = rooms.get(room, room)
            got.append([self.label.get(member(row, "booking"), member(row, "booking")), room, minute(member(row, "start")),
                        minute(member(row, "end")), member(row, "title"), self.person(member(row, "requester")), member(row, "state")])
        ordered = [(r[2], r[1]) for r in got] == sorted((r[2], r[1]) for r in got) if a["action"] == "calendar" else True
        # rows of one start and one room have no order in the requirements: by label
        got.sort(key=lambda r: (r[2], next((x["name"] for x in self.org["rooms"] if x["id"] == r[1]), r[1]), r[0]))
        got = [head + [str(n)] + r for n, r in enumerate(got, 1)] or [head + ["0"] + [""] * 7]
        self.listed += got
        exp = [[r[c] for c in self.expected["calendar"][0]] for r in want]
        check("%s %s %s lists %s: %s%s" % (a["id"], minute(self.now), a["by"],
                                           "the own bookings" if a["action"] == "my_bookings" else "the calendar of %s, %s … %s%s"
                                           % (a.get("room", "all rooms"), a["from_day"], a["to_day"], ", final states included" if a.get("include_final") else ""),
                                           a["expect"], ", ordered by start, then room name" if a["action"] == "calendar" else ""),
              e is None and got == exp and ordered, (e, got[:3], exp[:3]))

    def week(self):
        last_group = None
        for a in self.src["actions"]:
            self.advance(canonical(a["at"]))
            if a["action"] in ("calendar", "my_bookings"):
                self.listing(a)
                continue
            result, err, kind = self.act(a)
            exp_ref, what, detail = self.exp_ref.get(a["id"]), a["expect"], None
            stored = self.bookings()
            label = a.get("booking")
            if err is None and a["action"] == "book":
                new = [o for o in stored if o not in self.label]
                oid = result if isinstance(result, str) else (result or {}).get("object_id", (result or {}).get("booking"))
                oid = oid if oid in stored else (new[0] if len(new) == 1 else None)
                if oid and label:
                    self.oid[label], self.label[oid] = oid, label
                    self.submitter[label] = a["by"]
                    self.first_state[label] = stored[oid].get("state")
                    body = stored[oid].get("body", {})
                    self.first_slot[label] = [minute(body.get(NAMES["booking"][m])) for m in ("start", "end")]
                elif oid:
                    self.label[oid] = "(%s)" % a["id"]
            oid = self.oid.get(label)
            if err is None and a["action"] == "withdraw":
                self.withdrawn[label] = self.now
            if err is not None:
                reason, rule, slots = reason_of(err, kind)
                b = self.exp_book.get(label, {})
                self.refused.append([a["id"], a["at"], a["by"], a["action"], a.get("room") or b.get("room", ""), label or "",
                                     a.get("start", ""), a.get("end", ""), reason, rule, slots, a["scenario"]])
                ok = exp_ref is not None and self.refused[-1] == [exp_ref[c] for c in self.expected["refusals"][0]]
                detail = (err, exp_ref)
            elif exp_ref is not None:
                ok, detail = False, ("accepted, the sample expects the refusal", exp_ref["reason"], result)
            elif oid:
                # accepted: the state of the booking, and the inbox it is in
                state = stored.get(oid, {}).get("state")
                want = what.split(" ")
                decider = want[1] if len(want) > 1 else None
                boxes = sorted(w for w in self.did if self.in_inbox(w, oid)) if a["action"] in ("book", "move", "approve", "reject", "withdraw") else None
                ok = state == want[0] and (boxes is None or boxes == ([decider] if decider else []))
                detail = (state, boxes, result)
            else:
                ok, detail = what == "accepted" and a["action"] != "book", result
            ok = ok and len(stored) == len(self.label)      # a refusal stored nothing; nothing was deleted
            check("%s %s %s %s %s: %s" % (a["id"], minute(self.now), a["by"], a["action"],
                                          a.get("booking") or a.get("room") or "", what), ok, detail)
            last_group = a.get("same_time") or last_group
        self.advance(canonical(self.src["ends_at"]))
        self.numbers["same_time_groups_in_written_order"] = last_group

    # ---- 6: the comparison --------------------------------------------------------------------
    def history(self, label):
        """The steps of a booking from the history the kernel keeps (FR-ROOMS-042):
        [(time, person, step, state after, slot)], and who decided last and when."""
        oid, f = self.oid[label], NAMES["booking"]
        requester = self.exp_book[label]["requester"]
        st, h = self.http("GET", UI + "history?object=" + oid, who=requester)
        steps, state, decided = [], None, ("", "")
        for n, item in enumerate(h.get("items", []) if st == 200 and isinstance(h, dict) else []):
            ch = {c["field"]: c for c in item.get("changes", [])}
            to = (item.get("state") or {}).get("to") if isinstance(item.get("state"), dict) else item.get("state")
            moved = n > 0 and (f["start"] in ch or f["end"] in ch)
            if n > 0 and not moved and (to is None or to == state):
                continue
            approval = (item.get("approvals") or [{}])[-1]
            by, at = approval.get("approver") or item.get("by"), approval.get("at") or item.get("at")
            before_, state = state, to or state
            if n == 0:
                what = "submitted"
            elif moved:
                what = "moved"
            else:
                what = {"confirmed": "approved", "rejected": "rejected", "cancelled": "cancelled", "expired": "expired"}.get(state, "%s>%s" % (before_, state))
            # the history of the kernel holds states: a withdrawal is the change to cancelled
            # this run made by the action `withdraw` of the sample
            if what == "cancelled" and self.withdrawn.get(label) == at:
                what = "withdrawn"
            if what in ("approved", "rejected"):
                decided = (self.person(by), minute(at))
            elif what == "moved" and state == "pending":
                decided = ("", "")
            slot = "%s/%s" % (minute(ch.get(f["start"], {}).get("new")), minute(ch.get(f["end"], {}).get("new"))) if n == 0 or moved else ""
            steps.append([minute(at), "-" if what == "expired" else self.person(by), what, state or "", slot])
        return steps, decided

    def tables(self):
        f, stored = NAMES["booking"], self.bookings()
        head = self.expected["bookings"][0]
        got = [head]
        for label, exp in self.exp_book.items():
            if label not in self.oid:
                continue
            x = stored.get(self.oid[label], {})
            body, (steps, decided) = x.get("body", {}), self.history(label)
            # the slot of the submission is the one read at the submission; of a moved slot
            # the history shows the changed member only, the other is the one before
            slot = self.first_slot.get(label, ["", ""])
            for s in steps:
                if s[4]:
                    new = s[4].split("/")
                    slot = [new[0] or slot[0], new[1] or slot[1]]
                    s[4] = "/".join(slot)
            if body.get(f["decided_by"]) and body.get(f["decided_at"]):
                decided = (self.person(body[f["decided_by"]]), minute(body[f["decided_at"]]))
            final = x.get("state") in ("rejected", "cancelled", "expired")
            cancel = next((s for s in reversed(steps) if s[2] in ("cancelled", "withdrawn")), None)
            room = self.room_of.get(body.get(f["room"]), body.get(f["room"]))
            got.append([label, exp["action"], room, self.person(body.get(f["requester"])), body.get(f["title"], ""),
                        minute(body.get(f["start"])), minute(body.get(f["end"])), minute(body.get(f["submitted_at"])),
                        self.first_state.get(label, ""), x.get("state", ""), decided[0], decided[1], body.get(f["reason"]) or "",
                        self.person(body.get(f["cancelled_by"])) or (cancel[1] if cancel and x.get("state") == "cancelled" else ""),
                        steps[-1][0] if final and steps else "", str(sum(s[2] == "moved" for s in steps)),
                        " | ".join(" ".join(filter(None, s)) for s in steps)])
        want = [head] + [[r[c] for c in head] for r in self.exp_book.values()]
        return [("bookings", "bookings with their history", want, got),
                ("refusals", "refusals", self.expected["refusals"], [self.expected["refusals"][0]] + self.refused),
                ("calendar", "calendar and own-bookings listings", self.expected["calendar"], [self.expected["calendar"][0]] + self.listed)]

    def compare(self):
        out = {}
        for name, title, want, got in self.tables():
            # rows are matched by their key: the booking, the action, the listing and its row
            head = want[0]
            key = lambda r: (r[0], r[8]) if name == "calendar" else r[0]  # noqa: E731
            w, g, diffs = {key(r): r for r in want[1:]}, {key(r): r for r in got[1:]}, []
            for k in list(w) + [k for k in g if k not in w]:
                if w.get(k) != g.get(k):
                    cols = [head[i] for i in range(len(head)) if k in w and k in g and w[k][i] != g[k][i]]
                    diffs.append({"row": k, "columns": cols, "expected": w.get(k), "actual": g.get(k)})
            rows = len(want) - 1
            matched = rows - sum(d["expected"] is not None for d in diffs)
            out[name] = {"rows": rows, "matched": matched, "differences": diffs}
            check("%s: %d of %d rows equal" % (title, matched, rows), not diffs and len(g) == len(got) - 1,
                  "%d rows differ" % len(diffs))
            for d in diffs[:12]:
                print("    %s: %s" % (d["row"], ", ".join(d["columns"])))
                print("      - " + ",".join(d["expected"] or ["(no row)"]))
                print("      + " + ",".join(d["actual"] or ["(no row)"]))
        stored = self.bookings()
        pending = [self.label.get(o, o) for o, x in stored.items() if x.get("state") == "pending"]
        st, r = self.http("GET", PENDING + "?state=pending&limit=1000", who="admin")
        left = [c.get("pending_change_id") for c in (r.get("items", []) if st == 200 else [None]) if (c or {}).get("state", "pending") == "pending"]
        check("FR-ROOMS-021, -033: the %d bookings of the week are all stored, none is pending after its slot and no "
              "decision is left open" % len(self.exp_book),
              len(stored) == len(self.exp_book) == len(self.oid) and not pending and not left, (len(stored), pending, left))
        return out

    # ---- 7: submissions at the same moment -----------------------------------------------------
    def race(self):
        people, results = [p for p in self.did if p != self.org["rooms_administrator"]], []
        room = next(r["id"] for r in self.org["rooms"] if not r["requires_approval"])
        for day in RACE_DAYS:
            sessions = [sp.Ubtp(self.node, self.tokens[people[i % len(people)]]) for i in range(RACERS)]
            out, gate = [None] * RACERS, threading.Barrier(RACERS)

            def one(i):
                gate.wait()
                out[i] = self.port(None, "book", self.rooms[room], session=sessions[i], title="Race %d" % i,
                                   start="%sT14:00:00.000000Z" % day, end="%sT15:00:00.000000Z" % day)

            threads = [threading.Thread(target=one, args=(i,)) for i in range(RACERS)]
            [t.start() for t in threads]
            [t.join() for t in threads]
            reasons = [reason_of(e, "book")[0] for _, e in out if e is not None]
            results.append({"day": day, "accepted": sum(e is None for _, e in out),
                            "refused": {r: reasons.count(r) for r in set(reasons)}})
        self.numbers["race"] = results
        check("SCN-702 A2, FR-ROOMS-023: %d submissions of one free slot of %s at the same moment, %d times — each time "
              "exactly one is accepted and the others are refused with room_occupied" % (RACERS, room, len(RACE_DAYS)),
              all(r["accepted"] == 1 and r["refused"] == {"room_occupied": RACERS - 1} for r in results), results)
        check("the race stored %d bookings and no more" % len(RACE_DAYS),
              len(self.bookings()) == len(self.exp_book) + len(RACE_DAYS), len(self.bookings()))

    # ---- 8, 9: the behaviour DEC-140 decided ---------------------------------------------------
    def requester_by_construction(self):
        """RB-5, FR-ROOMS-021 criterion 3: by inspection, the submission port takes no
        requester; the stored requester of every booking is the person who submitted it."""
        spec = NAMES["ports"]["book"]
        room = next(r for r in self.org["rooms"] if not r["requires_approval"])
        st, form = self.http("POST", UI + "port", {"object": self.rooms[room["id"]], "port": spec["name"]}, "chen")
        fields = [f.get("name") for f in form.get("fields", [])] if st == 200 and isinstance(form, dict) else None
        stored = self.bookings()
        got = {label: self.person(stored.get(oid, {}).get("body", {}).get(NAMES["booking"]["requester"]))
               for label, oid in self.oid.items()}
        self.numbers["book_form"] = fields
        check("FR-ROOMS-021 (3): the form of the port %s has the parameters %s and no requester; the stored requester "
              "of each of the %d bookings is the person who submitted it [RB-5: %s]"
              % (spec["name"], ", ".join(spec[k] for k in ("title", "start", "end")), len(self.oid), OPEN["RB-5"]),
              fields is not None and sorted(fields) == sorted(spec[k] for k in ("title", "start", "end"))
              and len(got) == len(self.exp_book) and got == self.submitter, (st, fields, got))

    def slot_starting_now(self):
        """RB-7: a slot that starts at the instant of its submission (FR-ROOMS-022)."""
        room = next(r for r in self.org["rooms"] if not r["requires_approval"])
        end = self.now[:14] + "%02d" % (int(self.now[14:16]) + 15) + self.now[16:]
        before_ = len(self.bookings())
        r, e = self.port("chen", "book", self.rooms[room["id"]], title="Starts now", start=self.now, end=end)
        after = len(self.bookings())
        ok = e is not None and reason_of(e, "book")[0] == "slot_in_past" and after == before_
        self.numbers["slot_starting_now"] = "accepted" if e is None else reason_of(e, "book")[0]
        check("FR-ROOMS-022: at %s a slot of %s that starts at that instant is refused with slot_in_past [RB-7: %s]"
              % (minute(self.now), room["name"], OPEN["RB-7"]), ok, (r, e))

def find(a):
    """The archive of the Buk in dist/; None when it is not there."""
    if not os.path.isdir(a.dist) and os.path.exists(os.path.join(BUK, "build.sh")) and a.dist == os.path.join(BUK, "dist"):
        print("building the Buk (build.sh)", flush=True)
        env = dict(os.environ, **({"FORGE": os.path.abspath(a.forge)} if a.forge else {}))
        r = subprocess.run(["bash", os.path.join(BUK, "build.sh")], env=env, capture_output=True, text=True)
        if r.returncode != 0:
            raise SystemExit("build.sh failed:\n" + r.stdout[-4000:] + r.stderr[-4000:])
    archives = sorted(glob.glob(os.path.join(a.dist, NAMES["buk"] + "-*.buk")))
    need = [os.path.join(a.dist, n) for n in ("publisher.json", "verifier.json")]
    if not archives or not all(os.path.exists(n) for n in need):
        return None
    a.archive = archives[-1]
    a.verification = a.archive[:-len(".buk")] + ".verification.json"
    return a.archive if os.path.exists(a.verification) else None


def main():
    ap = argparse.ArgumentParser(description="The demonstration of the rooms Buk: the sample week through the API.")
    ap.add_argument("--backend", choices=["memory", "postgres"])
    ap.add_argument("--database", help='PostgreSQL connection string without a password, e.g. "host=127.0.0.1 user=u dbname=d"')
    ap.add_argument("--report", help="write the JSON report to this file")
    ap.add_argument("--port-ends", action="store_true",
                    help="end decisions by the ports of the booking instead of the routes of the pending change (before BPA 1.0.1)")
    ap.add_argument("--names", help="a JSON file whose members replace those of NAMES")
    ap.add_argument("--dist", default=os.path.join(BUK, "dist"), help="the directory of the packed Buk (default: buks/rooms/dist)")
    ap.add_argument("--binary", help="ubos-server (default: target/debug/ubos-server, built when missing)")
    ap.add_argument("--forge", help="forge, for build.sh (default: built by build.sh)")
    ap.add_argument("--work", help="working directory of the Server log (default: a temporary directory)")
    a = ap.parse_args()
    if a.names:
        merge(NAMES, load_json(a.names))
    a.access = "policy"
    a.backend = a.backend or ("postgres" if a.database else "memory")
    if a.backend == "postgres" and not a.database:
        ap.error("--backend postgres needs --database")
    if a.backend == "memory":
        a.database = None
    started = time.time()
    if find(a) is None:
        print("rooms demonstration: SKIPPED — no packed and verified `%s` Buk in %s (%s-<version>.buk, its "
              ".verification.json, publisher.json, verifier.json). The Buk is built by buks/rooms/build.sh "
              "(PH-4 part 3b); run this script again after it." % (NAMES["buk"], os.path.relpath(a.dist, ROOT), NAMES["buk"]),
              flush=True)
        sys.exit(0)
    if not a.binary:
        a.binary = os.path.join(ROOT, "target", "debug", "ubos-server")
        if not os.path.exists(a.binary):
            print("building ubos-server", flush=True)
            env = dict(os.environ, CARGO_PROFILE_DEV_DEBUG=os.environ.get("CARGO_PROFILE_DEV_DEBUG", "0"))
            subprocess.run(["cargo", "build", "--quiet", "--locked", "-p", "ubos-node", "--bin", "ubos-server"],
                           cwd=ROOT, env=env, check=True)
    a.binary = os.path.abspath(a.binary)
    work = a.work or tempfile.mkdtemp(prefix="rooms-demo-")
    os.makedirs(work, exist_ok=True)
    node = sp.Node(a, work)
    demo, comparison, failure = Demo(node, a), {}, None
    title = "PostgreSQL" if a.database else "memory"
    try:
        try:
            for name, step in [("principals", demo.principals), ("install", demo.install),
                               ("organisation", demo.organisation), ("week", demo.week)]:
                print("%s (%s)" % (name, title), flush=True)
                t = time.time()
                step()
                demo.timings[name] = round(time.time() - t, 3)
            print("comparison with buks/rooms/sample (%s)" % title, flush=True)
            comparison = demo.compare()
            print("submissions at the same moment (%s)" % title, flush=True)
            demo.race()
            demo.requester_by_construction()
            demo.slot_starting_now()
        except SystemExit as e:
            failure = "stopped: %s" % (e.code,)
        except Exception as e:  # the report is written also when the run breaks
            import traceback
            failure = "%s: %s\n%s" % (type(e).__name__, e, traceback.format_exc())
            check("the run completes", False, failure)
    finally:
        node.stop()
    failed = [c for c in CHECKS if not c["ok"]]
    ok = not failed and failure is None and len(comparison) == 3
    if a.report:
        with open(a.report, "w", encoding="utf-8") as fh:
            json.dump({"suite": "rooms-demo", "scenario": "VER-SCN-4510", "backend": a.backend, "access": a.access,
                       "result": "pass" if ok else "fail", "failure": failure, "seconds": round(time.time() - started, 1),
                       "timings": demo.timings, "port_ends": a.port_ends,
                       "archive": {"file": os.path.basename(a.archive), "root": (demo.archive or {}).get("root"),
                                   "verification_record": (demo.record or {}).get("record_id")},
                       "counts": {"api_calls": demo.calls, "actions": len(demo.src["actions"]), "bookings": len(demo.oid),
                                  "refusals": len(demo.refused), "listing_rows": len(demo.listed)},
                       "numbers": demo.numbers, "comparison": comparison, "checks": CHECKS,
                       "passed": len(CHECKS) - len(failed), "failed": len(failed)}, fh, indent=1)
            fh.write("\n")
    print("%d checks, %d failed; bookings %s, refusals %s, calendar %s; %.1f s on %s" % (
        len(CHECKS), len(failed),
        *["%d/%d" % (comparison[k]["matched"], comparison[k]["rows"]) if k in comparison else "not compared"
          for k in ("bookings", "refusals", "calendar")], time.time() - started, title))
    print("rooms demonstration: %s" % ("PASS" if ok else "FAIL"), flush=True)
    if not failed and failure is None and not a.work:
        shutil.rmtree(work, ignore_errors=True)
    elif not ok:
        print("the Server log is in %s" % os.path.join(work, "server.log"))
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()

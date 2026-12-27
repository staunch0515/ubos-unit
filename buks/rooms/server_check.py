#!/usr/bin/env python3
"""The `rooms` Buk 1.0 on a UBOS Server (PH-4 part 3b).

One command packs, signs and verifies the Buk, starts `ubos-server` (the `dev` preset for
its test clock, grants computed from the policy set: `--access policy`), installs the
archive by a change set of two administrators and then acts as people over HTTP — the
UBTP binding, the REST routes of pending changes and the routes of the generated user
interface — through SCN-701 … SCN-704 and SCN-706 with the rooms and the people of the
scenarios. Every person is a principal of the Server with a role the policies of the Buk
name (`rooms.user`; Jonas Berg `rooms.admin`).

It is the check of part 3b that the Buk works where it will run; the demonstration against
the sample week and its expected results is part 3c (`buks/rooms/demo/`).

With `--with-leave` the `leave` Buk 2.0 is installed first and holds a pending request
when `rooms` is installed beside it (a preview of SCN-707, not its verification): the
objects of `leave` are unchanged by the installation, a person with a role of one Buk
reads nothing of the other, and the pending leave request is decided afterwards.

Usage:
  python3 buks/rooms/server_check.py [--database "host=… user=… dbname=…"] [--with-leave]
                                     [--report out.json] [--binary ubos-server] [--forge forge]
                                     [--work DIR] [--rounds N]

Without `--database` the Server runs in memory. The connection string holds no password
(`PGPASSWORD`); the role is a member of `ubos_app`. Standard library only; the helpers are
those of `verify/scenarios/server/scn_packages.py`. The exit status is 0 when every check
passed.
"""

import argparse
import json
import os
import secrets
import subprocess
import sys
import tempfile
import threading
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, os.path.join(ROOT, "verify", "scenarios", "server"))
import scn_packages as sp  # noqa: E402  (Node, Ubtp, check, the administrators)

check, CHECKS = sp.check, sp.CHECKS
POLICY = "b00c0000-0000-4000-8000-000000000002"
PASSWORD = "Rooms-pass-" + secrets.token_hex(6)
PENDING = "/api/v1/pending/acme/changes"
UI = "/api/v1/ui/acme/"
T0 = "2027-03-01T08:00:00.000000Z"
PEOPLE = [("chen", "Chen Wei", "rooms.user"), ("dana", "Dana Okafor", "rooms.user"), ("grace", "Grace Kim", "rooms.user"),
          ("ines", "Ines Moreau", "rooms.user"), ("jonas", "Jonas Berg", "rooms.admin")]
RACERS = 24
SLOTS = [("10:00", "11:00"), ("10:30", "11:30"), ("10:15", "10:45"), ("10:45", "11:15")]
# the leave side of --with-leave (buks/leave/v2.0): its policy object and three employees
LEAVE_POLICY = "1eafe000-0000-4000-8000-000000000002"
LEAVE_PEOPLE = [("lhead", "Leave Head", "leave.employee"), ("lmanager", "Leave Manager", "leave.hr"),
                ("lstaff", "Leave Staff", "leave.employee")]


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


def name_of(err):
    """The business name of a refusal: the first word of its message."""
    d = (err or {}).get("details") or {}
    text = d.get("message") if isinstance(d, dict) else None
    text = text or (err or {}).get("message") or ""
    return text.split(":")[0] if ":" in text else text


class Run:
    def __init__(self, node, rounds):
        self.node, self.tokens, self.did, self.sessions = node, {}, {}, {}
        self.numbers, self.room, self.rounds = {}, {}, rounds

    def http(self, method, path, body=None, who=None):
        return self.node.http(method, path, body, self.tokens.get(who) if who else None)[:2]

    def port(self, who, target, name, params=None, session=None):
        r = (session or self.sessions[who]).mutate({"port": {"target": target, "name": name, "params": params or {}}})
        return (r["body"].get("result"), None) if r["type"] == "result" else (None, r["body"])

    def book(self, who, room, day, lo, hi, title, session=None):
        return self.port(who, self.room[room], "book", {"title": title, "start": at(day, lo), "end": at(day, hi)}, session)

    def status(self, booking, who="chen"):
        return self.port(who, booking, "status")[0] or {}

    def clock(self, to):
        st, r = self.http("POST", "/api/v1/admin/clock", {"set": to, "run": True}, "admin")
        check("the test clock is set to %s and its due work has run" % to,
              st == 200 and r.get("now") == to and not r.get("run", {}).get("timers", {}).get("failed"), (st, r))
        return r

    def approvals(self, who):
        st, box = self.http("GET", UI + "inbox", who=who)
        return box.get("approvals", []) if st == 200 else [("error", st, box)]

    def people(self, people):
        ident = lambda m, p, b=None: self.http(m, "/api/v1/identity/" + p, b, "admin")  # noqa: E731
        for who, name, role in people:
            _, p = ident("POST", "principals", {"kind": "human", "name": name, "role": role})
            ident("POST", "principals/%s/password" % p["did"], {"username": who, "password": PASSWORD})
            self.did[who], self.tokens[who] = p["did"], self.node.sign_in(who, PASSWORD)
            self.sessions[who] = sp.Ubtp(self.node, self.tokens[who])

    def install(self, name, buk, publisher, verifier, record):
        for doc, role in ((publisher, "publisher"), (verifier, "verifier")):
            st, r = self.http("POST", "/api/v1/admin/buks/trust", {"did": doc, "role": role}, "admin")
            check("the %s of the %s archive is trusted" % (role, name), st == 200, (st, r))
        st, r = self.http("POST", "/api/v1/admin/buks/install", {"archive": buk, "verifications": [record]}, "admin")
        check("the installation of %s %s is staged with its verification record (%d checks)"
              % (name, buk["manifest"]["version"], len(record.get("checks", []))),
              st == 200 and r.get("action") == "install", (st, r))
        cs = r.get("change_set")
        maker, checker = self.sessions["admin"], self.sessions["checker"]
        steps = [maker.change_set("submit", cs), checker.change_set("approve", cs), maker.change_set("merge", cs)]
        check("the change set of the installation of %s is submitted, approved by the second administrator and "
              "merged; its shipped scenarios ran on the sandbox" % name, all(s["type"] == "result" for s in steps), steps)
        st, r = self.http("GET", "/api/v1/admin/buks", who="admin")
        listed = {b.get("name"): b.get("version") for b in (r.get("buks", []) if st == 200 else [])}
        check("%s %s is listed as installed" % (name, buk["manifest"]["version"]),
              listed.get(name) == buk["manifest"]["version"], (st, r))
        return listed

    # ---- the administrators and the people ------------------------------------------
    def setup(self):
        node = self.node
        self.tokens["admin"] = node.sign_in(*sp.ADMIN)
        self.clock(T0)
        ident = lambda m, p, b=None: self.http(m, "/api/v1/identity/" + p, b, "admin")  # noqa: E731
        _, p = ident("POST", "principals", {"kind": "human", "name": "Checker", "role": "admin"})
        ident("POST", "principals/%s/password" % p["did"], {"username": sp.CHECKER[0], "password": sp.CHECKER[1]})
        self.tokens["checker"] = node.sign_in(*sp.CHECKER)
        for who in ("admin", "checker"):
            self.sessions[who] = sp.Ubtp(node, self.tokens[who])

    # ---- FR-ROOMS-011: the rooms ------------------------------------------------------
    def rooms(self):
        r, e = self.port("chen", POLICY, "add_room", {"name": "Cedar", "capacity": 2})
        check("a person with the role rooms.user does not add a room (IAM.DENIED)", e is not None and e["code"] == "IAM.DENIED", (r, e))
        r, e = self.port("jonas", POLICY, "set_administrator", {"principal": self.did["jonas"]})
        check("Jonas Berg (rooms.admin) names himself the rooms administrator", r == self.did["jonas"], (r, e))
        for name, seats, extra in (("Atlas", 4, {}), ("Birch", 8, {}),
                                   ("Boardroom", 16, {"requires_approval": True, "manager": self.did["ines"]})):
            r, e = self.port("jonas", POLICY, "add_room", dict({"name": name, "capacity": seats}, **extra))
            self.room[name] = (r or {}).get("object_id")
            check("the room %s (%d seats) is added" % (name, seats), e is None and self.room[name], (r, e))
        r, e = self.port("jonas", self.room["Atlas"], "set_approval", {"requires_approval": True})
        check("marking Atlas as requiring approval without a room manager is refused (manager_required)",
              e is not None and e["code"] == "RULE.VALIDATION_FAILED" and name_of(e) == "manager_required", (r, e))
        r, e = self.port("jonas", self.room["Atlas"], "set_approval", {"requires_approval": True, "manager": self.did["jonas"]})
        check("the rooms administrator as a room manager is refused (manager_is_administrator)",
              e is not None and e["code"] == "RULE.VALIDATION_FAILED" and name_of(e) == "manager_is_administrator", (r, e))
        st, v = self.http("POST", UI + "view", {"class": "Room", "mode": "list"}, "chen")
        rows = v.get("rows", v.get("items", [])) if st == 200 else []
        self.numbers["room_list"] = {"status": st, "rows": len(rows)}
        check("the generated list of rooms shows a person who books the three rooms", st == 200 and len(rows) == 3, (st, v))
        r, e = self.sessions["chen"].mutate({"commit": {"changes": [{"op": "create", "class": "Booking", "body": {
            "room": "ubos://acme/Room/x", "room_id": self.room["Atlas"], "room_name": "Atlas", "requester": self.did["chen"],
            "title": "Direct", "start": at("2027-03-01", "16:00"), "end": at("2027-03-01", "17:00"),
            "submitted_at": T0}}], "message": "direct"}}), None
        check("nobody writes a booking directly: a commit by a person who books is refused (IAM.DENIED)",
              r["type"] == "error" and r["body"].get("code") == "IAM.DENIED", r)

    # ---- SCN-701 ---------------------------------------------------------------------
    def scn701(self):
        day = "2027-03-01"
        cal, e = self.port("chen", POLICY, "calendar", {"from_day": day, "to_day": day})
        check("SCN-701 1: the calendar of 2027-03-01 for all rooms is empty", cal == [] and e is None, (cal, e))
        b, e = self.book("chen", "Atlas", day, "10:00", "11:00", "Design review")
        self.b701 = (b or {}).get("booking")
        s = self.status(self.b701)
        boxes = {w: self.approvals(w) for w, _, _ in PEOPLE}
        check("SCN-701 2: Chen Wei books Atlas 10:00-11:00 — confirmed at once; nobody's inbox shows anything",
              e is None and b["state"] == "confirmed" and s.get("state") == "confirmed"
              and s["fields"]["requester"] == self.did["chen"] and s["fields"]["submitted_at"] == T0
              and all(v == [] for v in boxes.values()), (b, e, s, boxes))
        cal, e = self.port("chen", POLICY, "calendar", {"from_day": day, "to_day": day})
        mine, _ = self.port("chen", POLICY, "my_bookings")
        want = {"booking": self.b701, "room": "Atlas", "start": at(day, "10:00"), "end": at(day, "11:00"),
                "title": "Design review", "requester": self.did["chen"], "state": "confirmed"}
        check("SCN-701 3: the calendar shows Atlas, 10:00 to 11:00, Design review, Chen Wei, confirmed; the list of "
              "his own bookings agrees", cal == [want] and mine == [want], (cal, mine))
        rules = {}
        for lo, hi, hday in (("10:05", "11:00", day), ("12:00", "12:00", day), ("12:00", "11:30", day), ("23:00", "01:00", "2027-03-02")):
            r, e = self.port("chen", self.room["Atlas"], "book", {"title": "X", "start": at(day, lo), "end": at(hday, hi)})
            rules["%s-%s" % (lo, hi)] = (e or {}).get("code"), name_of(e), ((e or {}).get("details") or {}).get("rule")
        self.numbers["invalid_slot"] = rules
        check("SCN-701 A1: 10:05-11:00, 12:00-12:00, 12:00-11:30 and 23:00-01:00 are refused with invalid_slot, each "
              "naming its rule", [v for v in rules.values()] == [
                  ("MODEL.CONSTRAINT_VIOLATED", "invalid_slot", "quarter_hours"),
                  ("MODEL.CONSTRAINT_VIOLATED", "invalid_slot", "start_before_end"),
                  ("MODEL.CONSTRAINT_VIOLATED", "invalid_slot", "start_before_end"),
                  ("MODEL.CONSTRAINT_VIOLATED", "invalid_slot", "same_day")], rules)
        r, e = self.port("chen", self.room["Atlas"], "book", {"title": "X", "start": "2027-03-01T12:00:00Z", "end": "2027-03-01T13:00:00Z"})
        st, v = self.http("POST", UI + "execute", {"object": self.room["Atlas"], "port": "book", "params": {
            "title": "X", "start": at(day, "10:05"), "end": at(day, "11:00")}}, "chen")
        self.numbers["ui_refusal"] = (st, v)
        check("DEC-139 item 4: an instant that is not in the canonical form is refused by the Buk (invalid_slot, rule "
              "instants); the route of the generated user interface answers a refusal with the error of the form",
              e is not None and e["code"] == "MODEL.CONSTRAINT_VIOLATED" and e["details"].get("rule") == "instants"
              and st != 200 and "invalid_slot" in json.dumps(v), (e, st, v))
        # DEC-140 item 1: the requester is the caller by construction — by inspection of the
        # form of the port (the stored requester of the booking above is Chen Wei)
        st, form = self.http("POST", UI + "port", {"object": self.room["Atlas"], "port": "book"}, "chen")
        fields = sorted(f.get("name") for f in form.get("fields", [])) if st == 200 else None
        check("FR-ROOMS-021: the port book takes a title, a start and an end and no requester — nobody submits a "
              "booking in the name of another person", fields == ["end", "start", "title"], (st, form))
        cal, _ = self.port("chen", POLICY, "calendar", {"from_day": day, "to_day": "2027-03-02"})
        check("SCN-701 A1: nothing of the refused submissions is stored", cal == [want], cal)
        r, e = self.port("jonas", POLICY, "add_room", {"name": "Cedar", "capacity": 6})
        cedar = (r or {}).get("object_id")
        b, _ = self.port("dana", cedar, "book", {"title": "Late", "start": at(day, "16:00"), "end": at(day, "16:30")})
        r, e = self.port("jonas", cedar, "retire")
        r2, e2 = self.port("chen", cedar, "book", {"title": "X", "start": at(day, "15:00"), "end": at(day, "16:00")})
        kept, _ = self.port("chen", cedar, "calendar", {"from_day": day, "to_day": day})
        check("SCN-701 A3: the rooms administrator retires a room; a booking of it is refused (room_retired), and its "
              "earlier booking is still read", r == "retired" and e2 is not None and e2["code"] == "FLOW.PORT_UNAVAILABLE"
              and [x["title"] for x in (kept or [])] == ["Late"], (r, e, r2, e2, kept))
        self.late = (b or {}).get("booking")

    # ---- SCN-702 ---------------------------------------------------------------------
    def scn702(self):
        day = "2027-03-01"
        held = [{"start": at(day, "10:00"), "end": at(day, "11:00")}]
        b, e = self.book("dana", "Atlas", day, "10:30", "11:30", "Planning")
        check("SCN-702 1: Dana Okafor's 10:30-11:30 of Atlas is refused with room_occupied; the refusal states 10:00 to 11:00",
              e is not None and e["code"] == "RULE.INVARIANT_VIOLATED" and name_of(e) == "room_occupied"
              and e["details"].get("slots") == held, (b, e))
        b, e = self.book("dana", "Atlas", day, "11:00", "12:00", "Planning")
        self.b702 = (b or {}).get("booking")
        g, e2 = self.book("grace", "Birch", day, "10:00", "11:00", "Interviews")
        check("SCN-702 2, 3: 11:00-12:00 of Atlas (it starts when the other ends) and 10:00-11:00 of Birch are confirmed",
              e is None and e2 is None and b["state"] == "confirmed" and g["state"] == "confirmed", (b, e, g, e2))
        _, e = self.book("grace", "Atlas", day, "10:15", "10:45", "X")
        _, e2 = self.book("grace", "Atlas", day, "09:00", "12:00", "X")
        both = held + [{"start": at(day, "11:00"), "end": at(day, "12:00")}]
        check("SCN-702 A1: a slot inside the held one is refused; one that covers it is refused stating both slots in its way",
              e is not None and e["details"].get("slots") == held and e2 is not None and e2["details"].get("slots") == both, (e, e2))
        cal, _ = self.port("chen", POLICY, "calendar", {"from_day": day, "to_day": day})
        check("SCN-702: a refused submission left no booking behind (three bookings hold a slot, with the early one of "
              "the retired room four)", len(cal or []) == 4, cal)

    def race(self):
        """SCN-702 A2, FR-ROOMS-023 (4), VER-SCN-4510 step 3: submissions at the same moment, repeated."""
        rounds = []
        for n in range(self.rounds):
            day = "2027-04-%02d" % (n + 1)
            sessions = [sp.Ubtp(self.node, self.tokens[("dana", "grace")[i % 2]]) for i in range(RACERS)]
            out, gate = [None] * RACERS, threading.Barrier(RACERS)

            def one(i):
                gate.wait()
                out[i] = self.book(None, "Atlas", day, "14:00", "15:00", "Race %d" % i, session=sessions[i])

            threads = [threading.Thread(target=one, args=(i,)) for i in range(RACERS)]
            t = time.time()
            [x.start() for x in threads]
            [x.join() for x in threads]
            refused = {}
            for _, e in out:
                if e is not None:
                    key = "%s %s" % (e["code"], name_of(e))
                    refused[key] = refused.get(key, 0) + 1
            cal, _ = self.port("chen", self.room["Atlas"], "calendar", {"from_day": day, "to_day": day})
            rounds.append({"accepted": sum(1 for _, e in out if e is None), "refused": refused, "holding": len(cal or []),
                           "seconds": round(time.time() - t, 2)})
        self.numbers["race_same_slot"] = rounds
        check("SCN-702 A2: %d rounds of %d submissions of Atlas 14:00-15:00 at the same moment, each on a session and a "
              "thread of its own — in every round exactly one is confirmed and the others are refused with room_occupied"
              % (self.rounds, RACERS),
              all(r["accepted"] == 1 and r["holding"] == 1
                  and r["refused"] == {"RULE.INVARIANT_VIOLATED room_occupied": RACERS - 1} for r in rounds), rounds)
        # slots that overlap each other, a move into them and a room that requires approval
        day = "2027-04-20"
        fixed = [self.book("chen", "Boardroom", day, lo, hi, "Fixed")[0] for lo, hi in (("08:00", "09:00"), ("12:00", "13:00"))]
        sessions = [sp.Ubtp(self.node, self.tokens[("dana", "grace")[i % 2]]) for i in range(RACERS)]
        movers = [sp.Ubtp(self.node, self.tokens["chen"]) for _ in fixed]
        out, moved, gate = [None] * RACERS, [None] * len(fixed), threading.Barrier(RACERS + len(fixed))

        def one(i):
            lo, hi = SLOTS[i % len(SLOTS)]
            gate.wait()
            out[i] = self.book(None, "Boardroom", day, lo, hi, "Race %d" % i, session=sessions[i])

        def move(i):
            gate.wait()
            moved[i] = self.port(None, fixed[i]["booking"], "move", {"start": at(day, "10:00"), "end": at(day, "11:00")}, movers[i])

        threads = [threading.Thread(target=one, args=(i,)) for i in range(RACERS)]
        threads += [threading.Thread(target=move, args=(i,)) for i in range(len(fixed))]
        [x.start() for x in threads]
        [x.join() for x in threads]
        cal, _ = self.port("chen", self.room["Boardroom"], "calendar", {"from_day": day, "to_day": day})
        cal = cal or []
        pairs = [(x["start"], y["start"]) for x in cal for y in cal
                 if x["booking"] != y["booking"] and x["start"] < y["end"] and y["start"] < x["end"]]
        accepted = sum(1 for _, e in out if e is None) + sum(1 for _, e in moved if e is None)
        other = [e for _, e in out + moved if e is not None and e["code"] != "RULE.INVARIANT_VIOLATED"]
        open_ = [c for c in self.pending("ines") if c.get("state") == "pending"]
        waiting = [x for x in cal if x["state"] == "pending"]
        self.numbers["race_overlapping"] = {"submissions": RACERS, "moves": len(fixed), "accepted": accepted,
                                            "holding": [(c["start"][11:16], c["end"][11:16], c["state"]) for c in cal],
                                            "pending_changes": len(open_)}
        check("FR-ROOMS-023: %d submissions of four overlapping slots of the Boardroom and %d moves into them at the same "
              "moment — %d accepted; no two bookings that hold a slot overlap, every other one was refused with "
              "room_occupied, and every pending booking has exactly one open pending change"
              % (RACERS, len(fixed), accepted),
              not pairs and not other and 1 <= accepted <= 2 and len(cal) == len(fixed) + accepted - sum(1 for _, e in moved if e is None)
              and len(open_) == len(waiting), (out, moved, cal, len(open_)))
        for x in cal:
            self.port("jonas", x["booking"], "cancel", {"reason": "after the race"})

    def pending(self, who):
        st, r = self.http("GET", PENDING + "?limit=1000", who=who)
        return r.get("items", []) if st == 200 else []

    # ---- SCN-703 ---------------------------------------------------------------------
    def scn703(self):
        day = "2027-03-02"
        b, e = self.book("grace", "Boardroom", day, "13:00", "15:00", "Offsite")
        self.b703 = (b or {}).get("booking")
        boxes = {w: self.approvals(w) for w, _, _ in PEOPLE}
        item = boxes["ines"][0] if len(boxes["ines"]) == 1 else {}
        self.pc = item.get("pending_change_id")
        self.numbers["inbox_item"] = item
        check("SCN-703 1: Grace Kim books the Boardroom 13:00-15:00 — pending, assigned to Ines Moreau, in her inbox only",
              e is None and b["state"] == "pending" and b["decider"] == self.did["ines"] and len(boxes["ines"]) == 1
              and all(v == [] for w, v in boxes.items() if w != "ines"), (b, e, boxes))
        inst = ((item.get("subjects") or [{}])[0]).get("instead") or {}
        check("DEC-135: the item of the inbox offers the ports reject and cancel of the booking in place of the rejection "
              "and the withdrawal of the pending change (ui.approval with object: booking)",
              inst.get("reject", {}).get("object_id") == self.b703 and inst["reject"].get("port") == "reject"
              and inst.get("withdraw", {}).get("object_id") == self.b703 and inst["withdraw"].get("port") == "cancel", item)
        _, e = self.book("dana", "Boardroom", day, "14:00", "16:00", "Workshop")
        check("SCN-703 2: Dana Okafor's 14:00-16:00 is refused with room_occupied: the pending booking holds its slot",
              e is not None and name_of(e) == "room_occupied"
              and e["details"]["slots"] == [{"start": at(day, "13:00"), "end": at(day, "15:00")}], e)
        self.clock("2027-03-01T08:30:00.000000Z")
        st, v = self.http("POST", "%s/%s/approve" % (PENDING, self.pc), {}, "grace")
        st2, v2 = self.http("POST", "%s/%s/approve" % (PENDING, self.pc), {}, "chen")
        _, e3 = self.port("chen", self.b703, "reject", {"reason": "No"})
        _, e4 = self.port("grace", self.b703, "confirm")
        _, e5 = self.port("chen", self.b703, "expire")
        check("SCN-703 A2: Grace Kim and Chen Wei do not decide (not_approver: IAM.DENIED on the pending change, "
              "FLOW.GUARD_FAILED on the port reject); nobody confirms the booking by its port (IAM.DENIED) or expires it "
              "before its slot (not_due); it stays pending",
              st == 403 and v.get("code") == "IAM.DENIED" and st2 == 403 and v2.get("code") == "IAM.DENIED"
              and e3 is not None and e3["code"] == "FLOW.GUARD_FAILED" and e4 is not None and e4["code"] == "IAM.DENIED"
              and e5 is not None and name_of(e5) == "not_due" and self.status(self.b703).get("state") == "pending",
              (st, v, st2, v2, e3, e4, e5))
        st, v = self.http("POST", "%s/%s/approve" % (PENDING, self.pc), {}, "ines")
        s = self.status(self.b703)
        check("SCN-703 3: Ines Moreau approves at 08:30 — the pending change is applied and the booking is confirmed in "
              "that commit; the booking holds no decided_by and no decided_at (DEC-139 item 6)",
              st == 200 and v.get("state") == "applied" and s.get("state") == "confirmed"
              and "decided_by" not in s["fields"] and "decided_at" not in s["fields"]
              and self.approvals("ines") == [], (st, v, s))
        st, h = self.http("GET", UI + "history?object=" + self.b703, who="grace")
        rows = h.get("items", []) if st == 200 else []
        last = rows[-1] if rows else {}
        check("FR-ROOMS-032: who decided and when is in the history of the booking — the confirmation at 08:30 with "
              "Ines Moreau as the approver",
              len(rows) == 2 and last.get("state") == {"from": "pending", "to": "confirmed"}
              and last.get("at") == "2027-03-01T08:30:00.000000Z"
              and [(x.get("approver"), x.get("at")) for x in last.get("approvals", [])]
              == [(self.did["ines"], "2027-03-01T08:30:00.000000Z")], (st, h))
        # A1
        day = "2027-03-03"
        r, _ = self.book("dana", "Boardroom", day, "10:00", "11:00", "Workshop")
        _, e = self.book("chen", "Boardroom", day, "10:00", "11:00", "Review")
        x, e2 = self.port("ines", r["booking"], "reject", {"reason": "Board meeting"})
        s = self.status(r["booking"])
        c, e3 = self.book("chen", "Boardroom", day, "10:00", "11:00", "Review")
        self.pending_chen = (c or {}).get("booking")
        check("SCN-703 A1: Ines Moreau rejects with the reason Board meeting — rejected with the reason, who and when; "
              "the submission refused before is now accepted as pending; her inbox holds that one only",
              e is not None and x == "rejected" and s.get("state") == "rejected" and s["fields"].get("reason") == "Board meeting"
              and s["fields"].get("decided_by") == self.did["ines"] and s["fields"].get("decided_at") == "2027-03-01T08:30:00.000000Z"
              and e3 is None and c["state"] == "pending" and len(self.approvals("ines")) == 1, (e, x, e2, s, c, e3))
        _, e = self.port("dana", r["booking"], "cancel")
        check("FR-ROOMS-021: the rejected booking is final — its requester's cancellation is refused (not_cancellable)",
              e is not None and e["code"] == "FLOW.PORT_UNAVAILABLE" and self.status(r["booking"]).get("state") == "rejected", e)
        # A3
        m, e = self.book("ines", "Boardroom", "2027-03-04", "09:00", "12:00", "Board")
        self.b_ines = (m or {}).get("booking")
        mine, his = self.approvals("ines"), self.approvals("jonas")
        pc = his[0].get("pending_change_id") if len(his) == 1 else None
        st, v = self.http("POST", "%s/%s/approve" % (PENDING, pc), {}, "ines")
        st2, v2 = self.http("POST", "%s/%s/approve" % (PENDING, pc), {}, "jonas")
        check("SCN-703 A3: Ines Moreau books the Boardroom herself — pending in the inbox of the rooms administrator "
              "Jonas Berg only; she cannot approve it, he does",
              e is None and m["state"] == "pending" and m["decider"] == self.did["jonas"] and len(his) == 1 and len(mine) == 1
              and st == 403 and st2 == 200 and v2.get("state") == "applied"
              and self.status(self.b_ines).get("state") == "confirmed", (m, e, mine, his, st, v, st2, v2))

    # ---- SCN-704 ---------------------------------------------------------------------
    def scn704(self):
        day = "2027-03-01"
        x, e = self.port("chen", self.b701, "cancel")
        cal, _ = self.port("chen", self.room["Atlas"], "calendar", {"from_day": day, "to_day": day})
        check("SCN-704 1: Chen Wei cancels his booking — cancelled; the calendar of Atlas no longer shows it",
              x == "cancelled" and self.status(self.b701)["fields"].get("cancelled_by") == self.did["chen"]
              and [c["title"] for c in cal or []] == ["Planning"], (x, e, cal))
        g, e = self.book("grace", "Atlas", day, "10:00", "11:00", "Interviews")
        check("SCN-704 2: Grace Kim books Atlas 10:00-11:00 — confirmed (the slot was free in the same step)",
              e is None and g["state"] == "confirmed", (g, e))
        x, e = self.port("ines", self.b703, "cancel")
        x2, e2 = self.port("ines", self.b703, "cancel", {"reason": "Room closed for repair"})
        s = self.status(self.b703)
        check("SCN-704 3: Ines Moreau cancels Grace Kim's booking of the Boardroom — refused without a reason, then "
              "cancelled, showing the reason and Ines Moreau",
              e is not None and name_of(e) == "reason_required" and x2 == "cancelled" and s.get("state") == "cancelled"
              and s["fields"].get("reason") == "Room closed for repair" and s["fields"].get("cancelled_by") == self.did["ines"],
              (x, e, x2, e2, s))
        _, e = self.port("dana", g["booking"], "cancel")
        _, e2 = self.port("ines", g["booking"], "cancel", {"reason": "Not my room"})
        check("SCN-704 A1: Dana Okafor — and the room manager of another room — cancelling Grace Kim's booking of Atlas "
              "is refused (not_allowed)", all(x is not None and x["code"] == "FLOW.GUARD_FAILED" and name_of(x) == "not_allowed"
                                              for x in (e, e2)), (e, e2))
        _, e = self.port("chen", self.b701, "cancel")
        check("SCN-704 A2: Chen Wei cancels his cancelled booking again — refused (not_cancellable)",
              e is not None and e["code"] == "FLOW.PORT_UNAVAILABLE", e)
        _, e = self.port("dana", self.b702, "move", {"start": at(day, "10:30"), "end": at(day, "11:30")})
        s = self.status(self.b702)
        _, e2 = self.port("chen", self.b702, "move", {"start": at(day, "12:00"), "end": at(day, "13:00")})
        m, e3 = self.port("dana", self.b702, "move", {"start": at(day, "12:00"), "end": at(day, "13:00")})
        f, e4 = self.book("chen", "Atlas", day, "11:00", "12:00", "Sync")
        check("SCN-704 A4: Dana Okafor's move of 11:00-12:00 to 10:30-11:30 is refused with room_occupied and her booking "
              "still holds 11:00-12:00; nobody else moves it (not_requester); the move to 12:00-13:00 is accepted, and "
              "11:00-12:00 is free",
              e is not None and name_of(e) == "room_occupied" and s["fields"]["start"] == at(day, "11:00")
              and e2 is not None and e2["code"] == "FLOW.GUARD_FAILED" and e3 is None and m["start"] == at(day, "12:00")
              and m["state"] == "confirmed" and e4 is None and f["state"] == "confirmed", (e, s, e2, m, e3, f, e4))
        x, e = self.port("jonas", f["booking"], "cancel", {"reason": "Fire drill"})
        check("FR-ROOMS-024: the rooms administrator cancels any booking, stating a reason",
              x == "cancelled" and self.status(f["booking"])["fields"].get("cancelled_by") == self.did["jonas"], (x, e))
        # A5: the confirmed booking of Ines in the Boardroom (decided by Jonas) is moved
        self.clock("2027-03-01T09:00:00.000000Z")
        m, e = self.port("ines", self.b_ines, "move", {"start": at("2027-03-04", "13:00"), "end": at("2027-03-04", "16:00")})
        his = self.approvals("jonas")
        self.clock("2027-03-01T09:15:00.000000Z")
        st, v = self.http("POST", "%s/%s/approve" % (PENDING, his[0].get("pending_change_id") if his else None), {}, "jonas")
        s = self.status(self.b_ines)
        check("SCN-704 A5: the confirmed booking of the Boardroom is moved by its requester — pending again, decided again",
              e is None and m["state"] == "pending" and len(his) == 1 and st == 200 and s.get("state") == "confirmed"
              and s["fields"]["start"] == at("2027-03-04", "13:00"), (m, e, his, st, v, s))
        self.clock("2027-03-01T09:30:00.000000Z")
        x, e = self.port("jonas", self.b_ines, "cancel", {"reason": "Board postponed"})
        st, h = self.http("GET", UI + "history?object=" + self.b_ines, who="ines")
        rows = h.get("items", []) if st == 200 else []
        steps = [{"at": r.get("at"), "by": r.get("by"), "state": r.get("state"),
                  "approvers": [a.get("approver") for a in r.get("approvals", [])],
                  "fields": sorted((r.get("changes") or r.get("fields") or {}).keys()) if isinstance(r.get("changes") or r.get("fields"), dict) else None}
                 for r in rows]
        self.numbers["history"] = steps
        self.numbers["history_raw_last"] = rows[-1] if rows else None
        i, j = self.did["ines"], self.did["jonas"]
        check("SCN-706 A2, FR-ROOMS-042: the history of a booking of the Boardroom that was submitted, approved, moved, "
              "approved again and cancelled by the rooms administrator shows the five steps in order, each with its "
              "person and its time",
              x == "cancelled" and [(r["at"][11:16], r["state"]) for r in steps] == [
                  ("08:30", {"from": None, "to": "pending"}), ("08:30", {"from": "pending", "to": "confirmed"}),
                  ("09:00", {"from": "confirmed", "to": "pending"}), ("09:15", {"from": "pending", "to": "confirmed"}),
                  ("09:30", {"from": "confirmed", "to": "cancelled"})]
              and [r["by"] for r in steps] == [i, i, i, i, j] and [r["approvers"] for r in steps] == [[], [j], [], [j], []],
              (st, steps))

    # ---- SCN-706 ---------------------------------------------------------------------
    def scn706(self):
        day = "2027-03-01"
        self.book("chen", "Birch", day, "14:00", "15:00", "Budget")
        self.book("grace", "Boardroom", day, "13:00", "15:00", "Offsite")
        y, _ = self.book("chen", "Boardroom", day, "11:00", "12:00", "Review")
        self.port("ines", y["booking"], "reject", {"reason": "Board meeting"})
        self.book("chen", "Atlas", "2027-03-03", "10:00", "11:00", "Demo")
        cal, e = self.port("dana", POLICY, "calendar", {"from_day": day, "to_day": day})
        rows = [(c["start"][11:16], c["room"], c["title"], c["state"]) for c in cal or []]
        self.numbers["calendar_day"] = rows
        want = [("10:00", "Atlas", "Interviews", "confirmed"), ("10:00", "Birch", "Interviews", "confirmed"),
                ("12:00", "Atlas", "Planning", "confirmed"), ("13:00", "Boardroom", "Offsite", "pending"),
                ("14:00", "Birch", "Budget", "confirmed"), ("16:00", "Cedar", "Late", "confirmed")]
        check("SCN-706 1: the calendar of 2027-03-01 for all rooms — the bookings that hold a slot in the order of start, "
              "then room name; no cancelled and no rejected booking", rows == want, (rows, e))
        cal, _ = self.port("dana", self.room["Atlas"], "calendar", {"from_day": day, "to_day": "2027-03-05"})
        check("SCN-706 2: the calendar of Atlas from 2027-03-01 to 2027-03-05 — only the bookings of Atlas, in the order of start",
              [(c["start"][:16], c["title"]) for c in cal or []] == [
                  ("2027-03-01T10:00", "Interviews"), ("2027-03-01T12:00", "Planning"), ("2027-03-03T10:00", "Demo")], cal)
        b, e = self.book("dana", "Atlas", day, "11:00", "12:00", "Lunch talk")
        _, e2 = self.book("dana", "Atlas", day, "10:00", "11:00", "X")
        check("SCN-706 3: a slot of Atlas the list shows as free is confirmed; a listed one is refused",
              e is None and b["state"] == "confirmed" and e2 is not None and name_of(e2) == "room_occupied", (b, e, e2))
        self.port("dana", self.late, "cancel")
        mine, _ = self.port("dana", POLICY, "my_bookings")
        states = [(c["start"][:16], c["room"], c["state"]) for c in mine or []]
        self.numbers["my_bookings"] = states
        check("SCN-706 4: Dana Okafor's own bookings in every state — cancelled, confirmed and rejected",
              [s for s in states if s[0] < "2027-04"] == [
                  ("2027-03-01T11:00", "Atlas", "confirmed"), ("2027-03-01T12:00", "Atlas", "confirmed"),
                  ("2027-03-01T16:00", "Cedar", "cancelled"), ("2027-03-03T10:00", "Boardroom", "rejected")]
              and all(c["requester"] == self.did["dana"] for c in mine), states)
        cal, _ = self.port("dana", POLICY, "calendar", {"from_day": day, "to_day": day, "include_final": True})
        final = [(c["start"][11:16], c["room"], c["state"]) for c in cal or [] if c["state"] not in ("pending", "confirmed")]
        check("SCN-706 A1: with the final states included, the cancelled and the rejected bookings of the day appear with "
              "their states", final == [("10:00", "Atlas", "cancelled"), ("11:00", "Atlas", "cancelled"),
                                        ("11:00", "Boardroom", "rejected"), ("16:00", "Cedar", "cancelled")]
              and len(cal) == 10, cal)
        st, v = self.http("POST", UI + "view", {"class": "Booking", "mode": "list"}, "dana")
        rows = v.get("rows", v.get("items", [])) if st == 200 else []
        self.numbers["booking_list"] = {"status": st, "rows": len(rows)}
        check("the generated list of bookings is open to a person who books (DEC-138 item 10)", st == 200 and len(rows) > 0, (st, str(v)[:400]))

    # ---- the expiry, and the past ----------------------------------------------------
    def expiry(self):
        self.clock("2027-03-03T09:59:59.999999Z")
        s1 = self.status(self.pending_chen)
        r = self.clock("2027-03-03T10:00:00.000000Z")
        s2 = self.status(self.pending_chen)
        left = [i for i in self.approvals("ines") if self.pending_chen in json.dumps(i)]
        # (the freed slot is shown by a slot that overlaps it and starts later than now)
        b, e = self.book("grace", "Boardroom", "2027-03-03", "10:15", "11:00", "Standby")
        self.numbers["expiry_clock"] = r.get("run")
        check("the booking nobody decided is pending one microsecond before the start of its slot and expired at the "
              "start; it is in nobody's inbox, and the slot is free in the same step",
              s1.get("state") == "pending" and s2.get("state") == "expired" and left == [] and e is None and b["state"] == "pending",
              (s1, s2, left, b, e))
        _, e = self.book("chen", "Atlas", "2027-03-03", "09:00", "10:00", "X")
        _, e3 = self.book("chen", "Atlas", "2027-03-03", "10:00", "10:15", "X")
        _, e2 = self.port("dana", self.b702, "cancel")
        check("SCN-701 A2, SCN-704 A3: a slot that began before the time of submission, or at it (DEC-140 item 2), is "
              "refused (slot_in_past); a booking whose slot has ended is not cancelled (not_cancellable)",
              e is not None and e["code"] == "RULE.VALIDATION_FAILED" and name_of(e) == "slot_in_past"
              and e3 is not None and e3["code"] == "RULE.VALIDATION_FAILED" and name_of(e3) == "slot_in_past"
              and e2 is not None and e2["code"] == "FLOW.PORT_UNAVAILABLE" and name_of(e2) == "not_cancellable", (e, e2))
        cal, _ = self.port("chen", POLICY, "calendar", {"from_day": "2027-03-01", "to_day": "2027-04-30"})
        cal = cal or []
        pairs = [1 for x in cal for y in cal if x["booking"] != y["booking"] and x["room"] == y["room"]
                 and x["start"] < y["end"] and y["start"] < x["end"]]
        waiting = [x for x in cal if x["state"] == "pending"]
        open_ = {c["pending_change_id"] for w in ("ines", "jonas") for c in self.pending(w) if c.get("state") == "pending"}
        self.numbers["end"] = {"holding": len(cal), "pending": len(waiting), "open_pending_changes": len(open_)}
        check("at the end no two bookings of one room that hold a slot overlap, and every pending booking has exactly "
              "one open pending change", not pairs and len(open_) == len(waiting), (len(cal), waiting, len(open_)))

    # ---- beside the leave Buk (--with-leave) ------------------------------------------
    def leave_before(self):
        """An organisation of three, a balance and a pending leave request, before rooms is installed."""
        oid = lambda n: "1eafe000-0000-4000-8000-0000000b0%03d" % n  # noqa: E731
        self.lemp = {w: oid(i) for i, (w, _, _) in enumerate(LEAVE_PEOPLE, 1)}
        ch = [{"op": "create", "class": "Department", "object_id": oid(100), "slug": "check-a", "body": {
            "code": "CHECK-A", "name": "Check department", "head": "ubos://acme/Employee/check-lhead",
            "manager": "ubos://acme/Employee/check-lmanager"}}]
        for who, name, _ in LEAVE_PEOPLE:
            ch.append({"op": "create", "class": "Employee", "object_id": self.lemp[who], "slug": "check-" + who, "body": {
                "code": "CHECK-" + who.upper(), "name": name, "department": "ubos://acme/Department/check-a",
                "principal": self.did[who]}})
        ch.append({"op": "create", "class": "LeaveYear", "object_id": oid(200), "slug": "2027", "body": {
            "year": 2027, "start": "2027-01-01", "end": "2028-01-01", "state": "open"}})
        r = self.sessions["admin"].mutate({"commit": {"changes": ch, "message": "the organisation of the check"}})
        check("leave: a department, three employees and the leave year 2027 are committed", r["type"] == "result", r)
        x, e = self.port("lmanager", LEAVE_POLICY, "set_hr_approver", {"employee": self.lemp["lmanager"]})
        y, e2 = self.port("lmanager", self.lemp["lstaff"], "open_balance", {"leave_type": "annual", "days": 10})
        q, e3 = self.port("lstaff", self.lemp["lstaff"], "request", {"leave_type": "annual", "first_day": "2027-03-08", "last_day": "2027-03-09"})
        self.lreq = (q or {}).get("object_id")
        box = self.approvals("lmanager")
        check("leave: the staff member asks for two days; the request is pending in the inbox of the manager",
              e is None and e2 is None and e3 is None and len(box) == 1, (x, e, y, e2, q, e3, box))

    def leave_heads(self):
        """What the leave Buk holds: every object of its classes with the hash of its version."""
        out = {}
        for cls in ("Department", "Employee", "LeaveYear", "LeaveType", "LeavePolicy", "LeaveRequest", "LeaveStep",
                    "LeaveAction", "BusinessCalendar"):
            r = self.sessions["admin"].send("query", {"branch": "main", "query": {"from": cls, "limit": 1000}})
            if r["type"] != "result":
                raise SystemExit("query %s: %s" % (cls, json.dumps(r["body"])))
            for it in r["body"]["items"]:
                out["%s/%s" % (cls, it["object_id"])] = it.get("version_hash") or json.dumps(it, sort_keys=True)
        r = self.sessions["admin"].send("query", {"branch": "main", "ledger": {
            "class": "LeaveEntry", "ledger_key": {"leave_type": "annual", "account": "CHECK-LSTAFF"}}})
        out["LeaveEntry"] = json.dumps(r["body"].get("items"), sort_keys=True) if r["type"] == "result" else json.dumps(r["body"])
        st, v = self.http("GET", "/api/v1/admin/buks", who="admin")
        out["buks"] = sorted((b.get("name"), b.get("version")) for b in v.get("buks", []) if not b.get("genesis")) if st == 200 else st
        return out

    def beside(self, before, after):
        self.numbers["leave_objects"] = len(before) - 1
        b2 = dict(before, buks=None)
        a2 = dict(after, buks=None)
        check("SCN-707 preview: the %d objects of the leave Buk have the versions they had before rooms was installed, "
              "and both Buks are listed as installed (%s)" % (len(before) - 1, after.get("buks")),
              b2 == a2 and len(before) > 8 and after.get("buks") == [("leave", "2.0.0"), ("rooms", "1.0.0")],
              {k: (before.get(k), after.get(k)) for k in set(before) | set(after) if before.get(k) != after.get(k)})
        # a person with a role of one Buk reads and does nothing of the other
        r, e = self.port("lstaff", POLICY, "calendar", {"from_day": "2027-03-01", "to_day": "2027-03-01"})
        r2, e2 = self.port("lstaff", self.room["Atlas"], "book", {"title": "X", "start": at("2027-03-05", "10:00"), "end": at("2027-03-05", "11:00")})
        st, v = self.http("POST", UI + "view", {"class": "Booking", "mode": "list"}, "lstaff")
        rows = v.get("rows", v.get("items", [])) if st == 200 and isinstance(v, dict) else []
        check("SCN-707 preview: a person who holds a role of leave only is refused the ports of rooms — its objects "
              "are unknown to that person — and the list of bookings is unknown or empty (404 after DEC-141 X-2)",
              all(x is not None and x["code"] in ("IAM.DENIED", "IAM.NOT_FOUND") for x in (e, e2)) and (st == 404 or (st == 200 and not rows)),
              (r, e, r2, e2, st, str(v)[:300]))
        r, e = self.port("chen", self.lemp["lstaff"], "balance", {"leave_type": "annual"})
        r2, e2 = self.port("chen", self.lemp["lstaff"], "request", {"leave_type": "annual", "first_day": "2027-03-10", "last_day": "2027-03-10"})
        st, v = self.http("POST", UI + "view", {"class": "LeaveRequest", "mode": "list"}, "chen")
        rows = v.get("rows", v.get("items", [])) if st == 200 and isinstance(v, dict) else []
        check("SCN-707 preview: a person who holds a role of rooms only is refused the ports of leave — its objects "
              "are unknown to that person — and the list of leave requests is unknown or empty (404 after DEC-141 X-2)",
              all(x is not None and x["code"] in ("IAM.DENIED", "IAM.NOT_FOUND") for x in (e, e2)) and (st == 404 or (st == 200 and not rows)),
              (r, e, r2, e2, st, str(v)[:300]))
        navs = {}
        for who in ("chen", "lstaff"):
            st, v = self.http("GET", UI + "navigation", who=who)
            text = json.dumps(v)
            navs[who] = sorted(c for c in ("Room", "Booking", "RoomsPolicy", "LeaveRequest", "Employee", "LeaveType") if '"%s"' % c in text)
        self.numbers["navigation"] = navs
        check("SCN-707 preview: the navigation of each shows the classes of the own Buk only",
              not set(navs["chen"]) & {"LeaveRequest", "Employee", "LeaveType"} and "Booking" in navs["chen"]
              and not set(navs["lstaff"]) & {"Room", "Booking", "RoomsPolicy"} and "LeaveRequest" in navs["lstaff"], navs)

    def leave_after(self):
        box = self.approvals("lmanager")
        pc = box[0].get("pending_change_id") if len(box) == 1 else None
        st, v = self.http("POST", "%s/%s/approve" % (PENDING, pc), {}, "lmanager")
        self.clock("2027-03-03T10:05:00.000000Z")
        q, e = self.port("lstaff", self.lreq, "status")
        bal, e2 = self.port("lstaff", self.lemp["lstaff"], "balance", {"leave_type": "annual"})
        self.numbers["leave_after"] = {"state": (q or {}).get("state"), "balance": ((bal or {}).get("fields") or {})}
        check("SCN-707 preview: after every rooms scenario the leave request that was pending is still in the inbox of "
              "the manager, who approves it; the request is approved and the balance is 10 - 2 = 8 days, none reserved",
              len(box) == 1 and st == 200 and v.get("state") == "applied" and e is None and e2 is None
              and (q or {}).get("state") == "approved"
              and {k: bal["fields"].get(k) for k in ("balance", "reserved")} == {"balance": 8, "reserved": 0},
              (box, st, v, q, e, bal, e2))


def main():
    ap = argparse.ArgumentParser(description="The rooms Buk 1.0 on a UBOS Server.")
    ap.add_argument("--database", help='PostgreSQL connection string without a password, e.g. "host=127.0.0.1 user=u dbname=d"')
    ap.add_argument("--report", help="write the JSON report to this file")
    ap.add_argument("--binary", default=os.path.join(ROOT, "target", "debug", "ubos-server"))
    ap.add_argument("--forge", default=os.path.join(ROOT, "target", "debug", "forge"))
    ap.add_argument("--work", help="working directory (default: a temporary directory)")
    ap.add_argument("--rounds", type=int, default=5, help="rounds of submissions at the same moment (default 5)")
    ap.add_argument("--with-leave", action="store_true", help="install the leave Buk 2.0 first (a preview of SCN-707)")
    a = ap.parse_args()
    a.access = "policy"
    work = a.work or tempfile.mkdtemp(prefix="rooms-check-")
    os.makedirs(work, exist_ok=True)
    rooms = pack(a, work, os.path.join(HERE, "v1.0"), "rooms")
    leave = pack(a, work, os.path.join(ROOT, "buks", "leave", "v2.0"), "leave") if a.with_leave else None
    node = sp.Node(a, work)
    run, failure = Run(node, a.rounds), None
    try:
        try:
            run.setup()
            if leave:
                run.install("leave", *leave)
                run.people(LEAVE_PEOPLE)
                run.leave_before()
                before = run.leave_heads()
            run.install("rooms", *rooms)
            run.people(PEOPLE)
            run.rooms()
            if leave:
                run.beside(before, run.leave_heads())
            for step in (run.scn701, run.scn702, run.race, run.scn703, run.scn704, run.scn706, run.expiry):
                step()
            if leave:
                run.leave_after()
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
            json.dump({"suite": "rooms-server-check", "backend": "postgres" if a.database else "memory",
                       "with_leave": bool(leave), "archive_root": rooms[0]["root"],
                       "result": "pass" if ok else "fail", "failure": failure, "numbers": run.numbers,
                       "checks": CHECKS, "passed": len(CHECKS) - len(failed), "failed": len(failed)}, fh, indent=1)
            fh.write("\n")
    print("%d checks, %d failed on %s%s; rounds %s" % (
        len(CHECKS), len(failed), "PostgreSQL" if a.database else "memory", " beside leave 2.0" if leave else "",
        json.dumps([(r["accepted"], r["seconds"]) for r in run.numbers.get("race_same_slot", [])])))
    print("rooms on a Server: %s" % ("PASS" if ok else "FAIL"), flush=True)
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()

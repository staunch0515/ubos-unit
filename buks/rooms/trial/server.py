#!/usr/bin/env python3
"""The trial of PH-4 part 3a on a UBOS Server (verify/reports/ph4-3a/README.md).

One command packs, signs and verifies the trial project, starts `ubos-server` (the `dev`
preset for its test clock, grants computed from the policy set), installs the archive by
a change set and then, as people over HTTP — the UBTP binding and the REST routes:

  1. books a room without approval (confirmed at once);
  2. RM-1: sends submissions of slots that overlap each other at the same moment, every
     submission on a session and a thread of its own, and reads the calendar: no two
     bookings that hold a slot overlap, and every other submission was refused with
     room_occupied;
  3. RM-3: sends an instant that is not in the canonical form;
  4. RM-2, RM-7: books the room that requires approval and reads the inbox of the room
     manager — the item names the ports of the booking that reject and take back
     (`ui.approval` with `object`); then a pending change of a port whose `ui.approval`
     names no object — the ports are those of the target itself;
  5. RM-9: approves as the room manager and reads the booking and its history;
  6. RM-5: lets the start of a slot pass on the test clock: the pending booking expires.

Usage:
  python3 buks/rooms/trial/server.py [--database "host=… user=… dbname=…"] [--report out.json]
                                     [--binary ubos-server] [--forge forge] [--work DIR]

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
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(HERE)))
sys.path.insert(0, os.path.join(ROOT, "verify", "scenarios", "server"))
import scn_packages as sp  # noqa: E402  (Node, Ubtp, check, the administrators)

check, CHECKS = sp.check, sp.CHECKS
ATLAS = "700b5000-0000-4000-8000-000000000101"
BIRCH = "700b5000-0000-4000-8000-000000000102"
BOARD = "700b5000-0000-4000-8000-000000000103"
PROBE = "700b5000-0000-4000-8000-000000000201"
PASSWORD = "Trial-pass-" + secrets.token_hex(6)
PENDING = "/api/v1/pending/acme/changes"
UI = "/api/v1/ui/acme/"
T0 = "2027-03-01T08:00:00.000000Z"
RACERS = 24
SLOTS = [("10:00", "11:00"), ("10:30", "11:30"), ("10:15", "10:45"), ("10:45", "11:15")]


def at(day, hhmm):
    return "%sT%s:00.000000Z" % (day, hhmm)


def archive(a, work):
    """Pack, sign and verify the trial project; the archive, the DID documents, the record."""
    for key in ("publisher.key", "verifier.key"):
        with open(os.path.join(work, key), "w") as fh:
            fh.write(secrets.token_hex(32) + "\n")
    buk, f = os.path.join(work, "roomstrial.buk"), lambda n: os.path.join(work, n)
    for args in (
        ["pack", HERE, "--out", buk],
        ["sign", buk, "--key", f("publisher.key"), "--publisher", f("publisher.json")],
        ["verify", buk, "--publishers", f("publisher.json"), "--key", f("verifier.key"),
         "--did", "did:web:verifier.rooms-trial.ubos.example", "--verifier", f("verifier.json"),
         "--at", "2026-01-01T00:00:00.000000Z", "--out", f("verification.json")],
    ):
        r = subprocess.run([a.forge] + args, capture_output=True, text=True)
        if r.returncode != 0:
            raise SystemExit("forge %s: %s%s" % (args[0], r.stdout, r.stderr))
    return [json.load(open(f(n))) for n in ("roomstrial.buk", "publisher.json", "verifier.json", "verification.json")]


class Trial:
    def __init__(self, node):
        self.node, self.tokens, self.did, self.sessions = node, {}, {}, {}
        self.numbers = {}

    def http(self, method, path, body=None, who=None):
        return self.node.http(method, path, body, self.tokens.get(who) if who else None)[:2]

    def port(self, who, target, name, params=None, session=None):
        r = (session or self.sessions[who]).mutate({"port": {"target": target, "name": name, "params": params or {}}})
        return (r["body"].get("result"), None) if r["type"] == "result" else (None, r["body"])

    def clock(self, to):
        st, r = self.http("POST", "/api/v1/admin/clock", {"set": to, "run": True}, "admin")
        check("the test clock is set to %s and its due work has run" % to,
              st == 200 and r.get("now") == to and not r.get("run", {}).get("timers", {}).get("failed"), (st, r))
        return r

    # ---- people and the installation ------------------------------------------------
    def setup(self, buk, publisher, verifier, record):
        node = self.node
        self.tokens["admin"] = node.sign_in(*sp.ADMIN)
        self.clock(T0)
        ident = lambda m, p, b=None: self.http(m, "/api/v1/identity/" + p, b, "admin")  # noqa: E731
        _, p = ident("POST", "principals", {"kind": "human", "name": "Checker", "role": "admin"})
        ident("POST", "principals/%s/password" % p["did"], {"username": sp.CHECKER[0], "password": sp.CHECKER[1]})
        self.tokens["checker"] = node.sign_in(*sp.CHECKER)
        for who in ("chen", "dana", "ines"):
            _, p = ident("POST", "principals", {"kind": "human", "name": who.capitalize(), "role": "roomstrial.user"})
            ident("POST", "principals/%s/password" % p["did"], {"username": who, "password": PASSWORD})
            self.did[who], self.tokens[who] = p["did"], node.sign_in(who, PASSWORD)
        for who in self.tokens:
            self.sessions[who] = sp.Ubtp(node, self.tokens[who])
        for doc, role in ((publisher, "publisher"), (verifier, "verifier")):
            st, r = self.http("POST", "/api/v1/admin/buks/trust", {"did": doc, "role": role}, "admin")
            check("the %s of the trial archive is trusted" % role, st == 200, (st, r))
        st, r = self.http("POST", "/api/v1/admin/buks/install", {"archive": buk, "verifications": [record]}, "admin")
        check("the installation of roomstrial %s is staged" % buk["manifest"]["version"],
              st == 200 and r.get("action") == "install", (st, r))
        cs = r.get("change_set")
        maker, checker = self.sessions["admin"], self.sessions["checker"]
        steps = [maker.change_set("submit", cs), checker.change_set("approve", cs), maker.change_set("merge", cs)]
        check("the change set of the installation is submitted, approved by the second administrator and merged",
              all(s["type"] == "result" for s in steps), steps)
        # the room manager of the Boardroom is a principal of this Server
        st, r = self.http("POST", UI + "save", {"object": BOARD, "staged": {"manager": self.did["ines"]}}, "admin")
        if st != 200:
            r2 = maker.mutate({"changes": [{"op": "update", "object_id": BOARD, "body": {"manager": self.did["ines"]}}]})
            st = 200 if r2["type"] == "result" else st
            r = (r, r2)
        check("the room manager of the Boardroom is set to the principal of Ines", st == 200, (st, r))

    # ---- 1: a room without approval --------------------------------------------------
    def simple(self):
        b, e = self.port("chen", ATLAS, "book", {"title": "Standup", "start": at("2027-03-01", "10:00"), "end": at("2027-03-01", "11:00")})
        s, _ = self.port("chen", (b or {}).get("object_id"), "status")
        check("Chen books Atlas 10:00-11:00 on main (the installed logic is a verified asset): confirmed at once",
              e is None and (s or {}).get("state") == "confirmed" and s["fields"]["requester"] == self.did["chen"], (b, e, s))
        _, e = self.port("dana", ATLAS, "book", {"title": "B", "start": at("2027-03-01", "10:30"), "end": at("2027-03-01", "11:30")})
        slots = ((e or {}).get("details") or {}).get("slots")
        check("RM-6: Dana's overlapping submission is refused with room_occupied; the refusal lists the slot in the way",
              e is not None and e["code"] == "RULE.INVARIANT_VIOLATED"
              and slots == [{"start": at("2027-03-01", "10:00"), "end": at("2027-03-01", "11:00")}], e)

    # ---- 2: submissions at the same moment ------------------------------------------
    def race(self):
        day = "2027-03-02"
        sessions = [sp.Ubtp(self.node, self.tokens[("chen", "dana")[i % 2]]) for i in range(RACERS)]
        out, gate = [None] * RACERS, threading.Barrier(RACERS)

        def one(i):
            lo, hi = SLOTS[i % len(SLOTS)]
            gate.wait()
            out[i] = self.port(None, BIRCH, "book", {"title": "Race %d" % i, "start": at(day, lo), "end": at(day, hi)},
                               session=sessions[i])

        threads = [threading.Thread(target=one, args=(i,)) for i in range(RACERS)]
        t = time.time()
        [x.start() for x in threads]
        [x.join() for x in threads]
        took = round(time.time() - t, 2)
        accepted = [r for r, e in out if e is None]
        refused = {}
        for _, e in out:
            if e is not None:
                refused[e["code"]] = refused.get(e["code"], 0) + 1
        cal, e = self.port("chen", BIRCH, "calendar", {"from_day": day, "to_day": day})
        cal = cal or []
        pairs = [(x["start"], y["start"]) for x in cal for y in cal
                 if x["booking"] != y["booking"] and x["start"] < y["end"] and y["start"] < x["end"]]
        self.numbers["race"] = {"submissions": RACERS, "accepted": len(accepted), "refused": refused,
                                "holding": [(c["start"][11:16], c["end"][11:16]) for c in cal], "seconds": took}
        check("RM-1: %d submissions of four overlapping slots at the same moment — %d accepted, %s refused; the "
              "calendar holds %d bookings and no two of them overlap"
              % (RACERS, len(accepted), refused, len(cal)),
              e is None and 1 <= len(accepted) <= 2 and len(cal) == len(accepted) and not pairs
              and refused == {"RULE.INVARIANT_VIOLATED": RACERS - len(accepted)}, (out, cal))

    # ---- 3: an instant in another form ----------------------------------------------
    def forms(self):
        _, e = self.port("chen", ATLAS, "book", {"title": "X", "start": "2027-03-03T10:00:00Z", "end": "2027-03-03T11:00:00Z"})
        self.numbers["short_instant"] = e
        check("RM-3: an instant without microseconds reaches the logic as it was sent; the logic refuses it "
              "(invalid_slot, rule instants)",
              e is not None and e["code"] == "MODEL.CONSTRAINT_VIOLATED" and (e.get("details") or {}).get("rule") == "instants", e)
        st, r = self.http("POST", UI + "execute", {"object": ATLAS, "port": "book", "params": {
            "title": "X", "start": "2027-03-03T10:00:00Z", "end": "2027-03-03T11:00:00Z"}}, "chen")
        self.numbers["short_instant_ui"] = (st, r)
        check("RM-3: the same through the route of the generated user interface: the Server does not bring the "
              "instant into the canonical form either", st != 200, (st, r))

    # ---- 4: the inbox ----------------------------------------------------------------
    def inbox(self):
        b, e = self.port("chen", BOARD, "book", {"title": "Board", "start": at("2027-03-01", "13:00"), "end": at("2027-03-01", "14:00")})
        self.board = (b or {}).get("object_id")
        s, _ = self.port("chen", self.board, "status")
        check("Chen books the Boardroom 13:00-14:00: pending, assigned to Ines", e is None and (s or {}).get("state") == "pending"
              and s["fields"]["decider"] == self.did["ines"], (b, e, s))
        st, box = self.http("GET", UI + "inbox", who="ines")
        mine = [i for i in (box.get("approvals", []) if st == 200 else [])]
        item = mine[0] if len(mine) == 1 else {}
        self.pc = item.get("pending_change_id")
        self.numbers["inbox_item"] = item
        inst = ((item.get("subjects") or [{}])[0]).get("instead") or {}
        check("RM-2: the inbox of Ines holds one approval, and nobody else's holds one",
              len(mine) == 1 and all(self.http("GET", UI + "inbox", who=w)[1].get("approvals") == [] for w in ("dana",)), (st, box))
        check("RM-7 (`object` names a field): the item offers the ports reject and cancel of the booking in place of "
              "the rejection and the withdrawal of the pending change",
              inst.get("reject", {}).get("object_id") == self.board and inst["reject"].get("port") == "reject"
              and inst.get("withdraw", {}).get("object_id") == self.board and inst["withdraw"].get("port") == "cancel"
              and inst["reject"].get("params") == 1, item)
        # a port whose ui.approval names no object: the ports of the target itself
        st, r = self.http("POST", UI + "execute", {"object": PROBE, "port": "confirm", "params": {}}, "chen")
        self.numbers["probe_execute"] = (st, r)
        st2, own = self.http("GET", UI + "inbox", who="chen")
        asked = [i for i in (own.get("requested", []) if st2 == 200 else []) if PROBE in json.dumps(i)]
        # the decider of the seeded probe is no principal of this Server, so the item is
        # read from the list of what Chen asked for
        item = (asked or [{}])[0]
        self.numbers["probe_item"] = item
        inst = ((item.get("subjects") or [{}])[0]).get("instead") or {}
        check("RM-7 (no `object`): a call of ProbeClass.confirm through the generated user interface is stored as a "
              "pending change (202), and its item offers the port `other` of the probe itself",
              st == 202 and inst.get("reject", {}).get("object_id") == PROBE and inst["reject"].get("port") == "other"
              and inst.get("withdraw", {}).get("object_id") == PROBE and inst["withdraw"].get("port") == "other", (st, r, asked))

    # ---- 5: the approval -------------------------------------------------------------
    def approve(self):
        self.clock("2027-03-01T08:30:00.000000Z")
        st, v = self.http("POST", "%s/%s/approve" % (PENDING, self.pc), {}, "dana")
        st2, v2 = self.http("POST", "%s/%s/approve" % (PENDING, self.pc), {}, "chen")
        check("FR-ROOMS-032: a third person and the requester do not approve (IAM.DENIED)",
              st == 403 and v.get("code") == "IAM.DENIED" and st2 == 403 and v2.get("code") == "IAM.DENIED", (st, v, st2, v2))
        st, v = self.http("POST", "%s/%s/approve" % (PENDING, self.pc), {}, "ines")
        check("Ines approves at 08:30: the pending change is applied, with Ines as the approver in the kernel's evidence",
              st == 200 and v.get("state") == "applied" and [x.get("approver") for x in v.get("approvals", [])] == [self.did["ines"]], (st, v))
        s, _ = self.port("chen", self.board, "status")
        f = (s or {}).get("fields", {})
        self.numbers["after_approval"] = {"state": (s or {}).get("state"), "decided_by": f.get("decided_by"),
                                          "decided_at": f.get("decided_at"), "chen": self.did["chen"], "ines": self.did["ines"]}
        check("RM-9: the booking is confirmed in that commit, but its fields name the requester and the time the "
              "approval was asked for (decided_by Chen, decided_at 08:00), not Ines at 08:30",
              (s or {}).get("state") == "confirmed" and f.get("decided_by") == self.did["chen"] and f.get("decided_at") == T0, s)
        st, h = self.http("GET", UI + "history?object=" + self.board, who="chen")
        rows = h.get("items", []) if st == 200 else []
        last = rows[-1] if rows else {}
        self.numbers["history"] = [{k: x.get(k) for k in ("at", "by", "op", "state", "approvals")} for x in rows]
        check("RM-9: the history the kernel keeps of the booking (FR-ROOMS-042) has the confirmation at 08:30 with "
              "Ines as the approver — and Chen, who asked, as the principal of the commit",
              len(rows) == 2 and last.get("state") == {"from": "pending", "to": "confirmed"}
              and last.get("at") == "2027-03-01T08:30:00.000000Z" and last.get("by") == self.did["chen"]
              and [(x.get("approver"), x.get("at")) for x in last.get("approvals", [])]
              == [(self.did["ines"], "2027-03-01T08:30:00.000000Z")], (st, h))

    # ---- 6: the expiry ---------------------------------------------------------------
    def expiry(self):
        b, e = self.port("dana", BOARD, "book", {"title": "Late", "start": at("2027-03-01", "16:00"), "end": at("2027-03-01", "17:00")})
        oid = (b or {}).get("object_id")
        self.clock("2027-03-01T15:59:59.999999Z")
        s1, _ = self.port("dana", oid, "status")
        r = self.clock("2027-03-01T16:00:00.000000Z")
        s2, _ = self.port("dana", oid, "status")
        st, box = self.http("GET", UI + "inbox", who="ines")
        left = [i for i in (box.get("approvals", []) if st == 200 else []) if PROBE not in json.dumps(i)]
        self.numbers["expiry_clock"] = r.get("run")
        check("RM-5: Dana's booking of 16:00 is pending one microsecond before 16:00 and expired at 16:00; the inbox "
              "of Ines no longer holds it",
              e is None and (s1 or {}).get("state") == "pending" and (s2 or {}).get("state") == "expired" and left == [],
              (s1, s2, left))
        _, e = self.port("chen", BOARD, "book", {"title": "Free again", "start": at("2027-03-01", "16:00"), "end": at("2027-03-01", "17:00")})
        check("the slot is free in the same step", e is None, e)


def main():
    ap = argparse.ArgumentParser(description="The trial of PH-4 part 3a on a UBOS Server.")
    ap.add_argument("--database", help='PostgreSQL connection string without a password, e.g. "host=127.0.0.1 user=u dbname=d"')
    ap.add_argument("--report", help="write the JSON report to this file")
    ap.add_argument("--binary", default=os.path.join(ROOT, "target", "debug", "ubos-server"))
    ap.add_argument("--forge", default=os.path.join(ROOT, "target", "debug", "forge"))
    ap.add_argument("--work", help="working directory (default: a temporary directory)")
    a = ap.parse_args()
    a.access = "policy"
    work = a.work or tempfile.mkdtemp(prefix="rooms-trial-")
    os.makedirs(work, exist_ok=True)
    parts = archive(a, work)
    node = sp.Node(a, work)
    trial, failure = Trial(node), None
    try:
        try:
            trial.setup(*parts)
            for step in (trial.simple, trial.race, trial.forms, trial.inbox, trial.approve, trial.expiry):
                step()
        except SystemExit as e:
            failure = "stopped: %s" % (e.code,)
        except Exception as e:  # the report is written also when the run breaks
            failure = "%s: %s" % (type(e).__name__, e)
            check("the run completes", False, failure)
    finally:
        node.stop()
    failed = [c for c in CHECKS if not c["ok"]]
    ok = not failed and failure is None
    if a.report:
        with open(a.report, "w", encoding="utf-8") as fh:
            json.dump({"suite": "rooms-trial-server", "backend": "postgres" if a.database else "memory",
                       "result": "pass" if ok else "fail", "failure": failure, "numbers": trial.numbers,
                       "checks": CHECKS, "passed": len(CHECKS) - len(failed), "failed": len(failed)}, fh, indent=1)
            fh.write("\n")
    print("%d checks, %d failed on %s; race %s" % (len(CHECKS), len(failed), "PostgreSQL" if a.database else "memory",
                                                   json.dumps(trial.numbers.get("race"))))
    print("rooms trial on a Server: %s" % ("PASS" if ok else "FAIL"), flush=True)
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()

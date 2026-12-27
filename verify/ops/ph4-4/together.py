#!/usr/bin/env python3
"""The demonstrations of `leave` and of `rooms` on ONE Server, at the same time (PH-4 step
4; SCN-707 step 4, VER-SCN-4530 step 3; MET-OPS-024).

`buks/leave/demo/run.py` replays the year 2027 of its sample organisation and
`buks/rooms/demo/run.py` the week 2027-03-01 … 2027-03-05 of its own; each starts a Server
of its own. This script runs BOTH, unchanged, against one Server (`dev` preset for its test
clock, `--access policy`), interleaved in the order of time:

  * the leave demonstration drives the year day by day, as it always does;
  * when its clock is about to pass an instant at which the rooms demonstration has
    something to do, that demonstration does it first — so on 1 March 2027 `rooms` 1.0 is
    installed beside `leave` (then 1.0, with the requests of two months stored), its people become
    principals, and from Monday to Friday the actions of its week run between the days of
    leave, each at its own instant; the comparison of the week, the race and the checks of
    DEC-140 follow on Friday evening;
  * `leave` is then upgraded to 1.1 and to 2.0 with `rooms` installed, and `rooms` stays in
    use: on the first day of every later month a person books a room, and from the
    upgrade to 2.0 on a booking that needs approval is decided — a pending change of the
    kernel beside those of the leave approvals;
  * at the end of the year both demonstrations have compared every table with their
    expected results (`buks/leave/sample/expected-*.csv`, `buks/rooms/sample/expected-*.csv`).

Neither demonstration is changed or copied: both are loaded as modules, and the only hook
is around their `clock` methods (who moves the clock next). Each keeps its own checks.

With `--browser-suite` the script runs the browser scenarios SCN-601 … SCN-608 of `leave`
(`verify/scenarios/web`: `scn_601_607.mjs`, `scn_608.mjs`, unchanged) on Servers that have
`rooms` 1.0 installed and in use beside `leave`.

Usage:
  together.py [--database "host=… user=… dbname=…"] [--binary ubos-server] [--forge forge]
              [--report out.json] [--work DIR] [--browser-suite [--web clients/web/dist] [--shots DIR]]

Without `--database` the Server runs in memory. The connection string holds no password
(`PGPASSWORD`). Standard library only (the browser part: Node.js with Playwright,
`NODE_PATH`). The exit status is 0 when every check of both demonstrations passed and all
six tables are equal.
"""

import argparse
import importlib.util
import json
import os
import secrets
import shutil
import sys
import tempfile
import threading
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(HERE)))


def load(name, *path):
    spec = importlib.util.spec_from_file_location(name, os.path.join(ROOT, *path))
    mod = importlib.util.module_from_spec(spec)
    sys.modules[name] = mod
    spec.loader.exec_module(mod)
    return mod


leave_demo = load("leave_demo", "buks", "leave", "demo", "run.py")
rooms_demo = load("rooms_demo", "buks", "rooms", "demo", "run.py")
sp = leave_demo.sp
PENDING = "/api/v1/pending/acme/changes"
UI = "/api/v1/ui/acme/"
PASSWORD = "Beside-pass-" + secrets.token_hex(6)


def recorder(prefix):
    """A `check` of its own for a demonstration: the checks of the two are kept apart."""
    checks = []

    def check(name, ok, detail=""):
        checks.append({"check": name, "ok": bool(ok), "detail": None if ok else str(detail)[:2000]})
        print(("  ok   " if ok else "  FAIL ") + prefix + name + ("" if ok else "  " + str(detail)[:900]), flush=True)
        return ok

    return check, checks


class Turns:
    """Who moves the clock next. The leave demonstration runs on the main thread and the
    rooms demonstration on a thread of its own; exactly one of them runs at any moment."""

    def __init__(self, rooms_steps, starts_at):
        self.steps, self.starts_at = rooms_steps, starts_at
        self.limit = None                  # the instant the leave demonstration sets next
        self.rooms, self.leave = threading.Semaphore(0), threading.Semaphore(0)
        self.thread, self.done, self.failure = None, False, None
        self.handovers, self.rooms_clock_steps, self.after = 0, 0, []

    def before_leave_sets(self, to):
        """The leave demonstration is about to set the clock to `to`."""
        if self.done:
            for fn in self.after:
                fn(to)
            return
        if self.thread is None:
            if to <= self.starts_at:
                return
            self.thread = threading.Thread(target=self.run, name="rooms-demo")
            self.limit = to
            self.thread.start()
        else:
            self.limit = to
            self.rooms.release()
        self.handovers += 1
        self.leave.acquire()               # until rooms waits for a later instant, or is done

    def before_rooms_sets(self, to):
        """The rooms demonstration is about to set the clock to `to`."""
        while to >= self.limit:
            self.leave.release()
            self.rooms.acquire()
        self.rooms_clock_steps += 1

    def run(self):
        try:
            for step in self.steps:
                step()
        except SystemExit as e:
            self.failure = "stopped: %s" % (e.code,)
        except Exception as e:  # noqa: BLE001 — reported by the main thread
            import traceback
            self.failure = "%s: %s\n%s" % (type(e).__name__, e, traceback.format_exc())
        finally:
            self.done = True
            self.leave.release()


def at(day, hhmm):
    return "%sT%s:00.000000Z" % (day, hhmm)


# ---- both demonstrations on one Server -------------------------------------------------------

def demonstrations(a, work):
    started = time.time()
    lcheck, lchecks = recorder("leave: ")
    rcheck, rchecks = recorder("rooms: ")
    tcheck, tchecks = recorder("")
    leave_demo.check, rooms_demo.check = lcheck, rcheck
    leave_demo.build(a)
    a.port_ends, a.dist, a.names = True, os.path.join(ROOT, "buks", "rooms", "dist"), None
    if rooms_demo.find(a) is None:
        raise SystemExit("no packed rooms Buk in buks/rooms/dist: run buks/rooms/build.sh")
    node = sp.Node(a, work)
    leave = leave_demo.Demo(node, a.backend)
    rooms = rooms_demo.Demo(node, a)
    title = "PostgreSQL" if a.database else "memory"
    results = {"rooms": {}, "leave": {}}
    numbers = {"bookings_after_the_week": [], "decided_beside_leave_2": 0}

    def rooms_step(name, fn):
        def step():
            print("rooms %s (%s, the clock of leave at %s)" % (name, title, turns.limit), flush=True)
            t = time.time()
            out = fn()
            rooms.timings[name] = round(time.time() - t, 3)
            if name == "comparison":
                results["rooms"]["comparison"] = out
        return step

    def installed_beside():
        st, r = rooms.http("GET", "/api/v1/admin/buks", who="admin")
        listed = sorted((b.get("name"), b.get("version")) for b in (r.get("buks", []) if st == 200 else []) if not b.get("genesis"))
        numbers["installed_on_1_march"] = listed
        flight = [i for i, s in leave.requests.items() if s.get("object_id")
                  and leave.query({"read": "ubos://acme/LeaveRequest/" + s["slug"]})[0].get("state") == "pending"]
        numbers["leave_requests_pending_at_the_installation"] = flight
        tcheck("on 2027-03-01 rooms 1.0.0 is installed beside leave %s on the one Server, with %d leave requests stored and "
               "%d of them pending (%s)" % (dict(listed).get("leave"), len([s for s in leave.requests.values() if s.get("object_id")]),
                                            len(flight), ", ".join(flight)),
               dict(listed).get("rooms") == "1.0.0" and dict(listed).get("leave") in ("1.0.0", "1.1.0", "2.0.0"), (st, r))

    turns = Turns([rooms_step("principals", rooms.principals), rooms_step("install", rooms.install),
                   lambda: installed_beside(),
                   rooms_step("organisation", rooms.organisation), rooms_step("week", rooms.week),
                   rooms_step("comparison", rooms.compare), rooms_step("race", rooms.race),
                   rooms_step("requester", rooms.requester_by_construction), rooms_step("slot", rooms.slot_starting_now)],
                  rooms_demo.canonical(rooms.src["starts_at"]))

    leave_clock, rooms_clock = leave.clock, rooms.clock

    def lclock(to):
        turns.before_leave_sets(to)
        return leave_clock(to)

    def rclock(to):
        if to != rooms.now:
            turns.before_rooms_sets(to)
        return rooms_clock(to)

    leave.clock, rooms.clock = lclock, rclock

    def monthly(to):
        """After its week rooms stays in use: on the first of a month a person books a room;
        beside leave 2.0 a booking that needs approval is decided as well."""
        day = to[:10]
        if to[8:10] != "01" or to[11:19] != "00:00:00" or day in [b["day"] for b in numbers["bookings_after_the_week"]]:
            return
        rooms.now = None           # the leave demonstration moved the clock meanwhile
        atlas = next(r["id"] for r in rooms.org["rooms"] if not r["requires_approval"])
        board = next(r for r in rooms.org["rooms"] if r["requires_approval"])
        meet = to[:8] + "15"       # the fifteenth of the month that begins
        b, e = rooms.port("dana", "book", rooms.rooms[atlas], title="Monthly review", start=at(meet, "10:00"), end=at(meet, "11:00"))
        row = {"day": day, "slot": meet, "leave": leave.buk, "state": (b or {}).get("state"), "error": (e or {}).get("code")}
        if leave.buk == "2.0":
            p, e = rooms.port("grace", "book", rooms.rooms[board["id"]], title="Board", start=at(meet, "13:00"), end=at(meet, "14:00"))
            oid = (p or {}).get("booking")
            pc = rooms.pending_change(oid, board["manager"])
            st, v = rooms.http("POST", "%s/%s/approve" % (PENDING, pc), {}, board["manager"])
            state = rooms.bookings().get(oid, {}).get("state")
            row["approval"] = {"submitted": (p or {}).get("state"), "approve": st, "state": state}
            numbers["decided_beside_leave_2"] += state == "confirmed"
        numbers["bookings_after_the_week"].append(row)

    turns.after.append(monthly)
    comparison, failure = {}, None
    try:
        try:
            for name, step in [("principals", leave.principals), ("install", leave.install),
                               ("organisation", leave.organisation), ("refusals", leave.refusals),
                               ("year", leave.year), ("close", leave.close)]:
                print("leave %s (%s)" % (name, title), flush=True)
                leave.timed(name, step)
            print("leave comparison with buks/leave/sample (%s)" % title, flush=True)
            comparison = leave.timed("compare", leave.compare)
            # the end of the year: both installed, rooms used all the year, the roles apart
            st, r = rooms.http("GET", "/api/v1/admin/buks", who="admin")
            listed = sorted((b.get("name"), b.get("version")) for b in (r.get("buks", []) if st == 200 else []) if not b.get("genesis"))
            tcheck("at the end of the year leave 2.0.0 and rooms 1.0.0 are installed on the one Server",
                   listed == [("leave", "2.0.0"), ("rooms", "1.0.0")], listed)
            rows = numbers["bookings_after_the_week"]
            tcheck("after its week rooms stayed in use: on the first day of each of the %d later months a person booked "
                   "a room — confirmed every time, through the upgrades of leave to 1.1 and 2.0; beside leave 2.0 a booking "
                   "that needs approval was submitted and approved %d times" % (len(rows), numbers["decided_beside_leave_2"]),
                   len(rows) >= 9 and all(x["state"] == "confirmed" for x in rows) and numbers["decided_beside_leave_2"] >= 3
                   and {x["leave"] for x in rows} == {"1.0", "1.1", "2.0"}, rows)
            stored = rooms.bookings()
            tcheck("the bookings of the week are still stored at the end of the year, with those made later (%d bookings)"
                   % len(stored), len(stored) == len(rooms.exp_book) + len(rooms_demo.RACE_DAYS) + len(rows) + numbers["decided_beside_leave_2"],
                   len(stored))
            emp = next(e for e in leave.sessions if e not in ("admin", "checker", "guest"))
            r1, e1 = rooms.port(None, "calendar", rooms.policy, session=leave.sessions[emp], from_day="2027-03-01", to_day="2027-03-05")
            r2, e2 = across(rooms, leave, emp)
            tcheck("at the end of the year an employee of leave is refused the calendar of rooms and a person of rooms the "
                   "balance of an employee (IAM.DENIED or IAM.NOT_FOUND)",
                   (e1 or {}).get("code") in ("IAM.DENIED", "IAM.NOT_FOUND") and (e2 or {}).get("code") in ("IAM.DENIED", "IAM.NOT_FOUND"),
                   (r1, e1, r2, e2))
        except SystemExit as e:
            failure = "stopped: %s" % (e.code,)
        except Exception as e:  # noqa: BLE001 — the report is written also when the run breaks
            import traceback
            failure = "%s: %s\n%s" % (type(e).__name__, e, traceback.format_exc())
            lcheck("the run completes", False, failure)
    finally:
        if turns.thread is not None and not turns.done:
            turns.limit = "9999"
            turns.rooms.release()
            turns.thread.join(600)
        node.stop()
    if turns.failure:
        rcheck("the run completes", False, turns.failure)
    tcheck("the two demonstrations ran interleaved in the order of time: the clock was handed over %d times, and rooms "
           "moved it %d times between the days of leave" % (turns.handovers, turns.rooms_clock_steps),
           turns.done and turns.failure is None and turns.handovers >= 5 and turns.rooms_clock_steps > 20,
           (turns.done, turns.failure, turns.handovers, turns.rooms_clock_steps))
    lfailed, rfailed, tfailed = ([c for c in x if not c["ok"]] for x in (lchecks, rchecks, tchecks))
    rcomp = results["rooms"].get("comparison", {})
    equal = lambda c: len(c) == 3 and all(v["matched"] == v["rows"] and not v["differences"] for v in c.values())  # noqa: E731
    ok = not (lfailed or rfailed or tfailed) and failure is None and equal(comparison) and equal(rcomp)
    report = {
        "suite": "leave-and-rooms-demos-together", "scenario": "SCN-707 step 4", "item": "VER-SCN-4530 step 3", "metric": "MET-OPS-024",
        "backend": a.backend, "access": "policy", "result": "pass" if ok else "fail", "failure": failure or turns.failure,
        "seconds": round(time.time() - started, 1),
        "interleaving": {"handovers": turns.handovers, "rooms_clock_steps": turns.rooms_clock_steps,
                         "rooms_installed_at": rooms.src["starts_at"], "leave_upgrades": "1.1 and 2.0 with rooms installed"},
        "numbers": numbers,
        "leave": {"checks": len(lchecks), "passed": len(lchecks) - len(lfailed), "failed": len(lfailed), "comparison": comparison,
                  "timings": leave.timings, "counts": dict(leave.counts, api_calls=leave.calls), "failed_checks": lfailed},
        "rooms": {"checks": len(rchecks), "passed": len(rchecks) - len(rfailed), "failed": len(rfailed), "comparison": rcomp,
                  "timings": rooms.timings, "port_ends": a.port_ends, "numbers": rooms.numbers, "failed_checks": rfailed},
        "together": tchecks}
    if a.report:
        with open(a.report, "w", encoding="utf-8") as fh:
            json.dump(report, fh, indent=1)
            fh.write("\n")
    table = lambda c: ", ".join("%s %d/%d" % (k, v["matched"], v["rows"]) for k, v in c.items()) or "not compared"  # noqa: E731
    print("leave: %d checks, %d failed; %s" % (len(lchecks), len(lfailed), table(comparison)))
    print("rooms: %d checks, %d failed; %s" % (len(rchecks), len(rfailed), table(rcomp)))
    print("together: %d checks, %d failed; %.0f s on %s" % (len(tchecks), len(tfailed), time.time() - started, title))
    print("leave and rooms on one Server: %s" % ("PASS" if ok else "FAIL"), flush=True)
    return 0 if ok else 1


def across(rooms, leave, emp):
    """A person of rooms asks for the balance of an employee of leave."""
    r = rooms.sessions["chen"].mutate({"port": {"target": leave.emp_oid[emp], "name": "balance", "params": {"leave_type": "annual"}}})
    return (r["body"].get("result"), None) if r["type"] == "result" else (None, r["body"])


# ---- the browser scenarios of leave beside rooms --------------------------------------------

class Beside:
    """`rooms` 1.0 installed and used on a Server that runs `leave`: three people, two rooms,
    a confirmed booking and one that waits for its room manager."""

    PEOPLE = [("chen", "Chen Wei", "rooms.user"), ("ines", "Ines Moreau", "rooms.user"), ("jonas", "Jonas Berg", "rooms.admin")]
    POLICY = "b00c0000-0000-4000-8000-000000000002"

    def __init__(self, node, administrator, day):
        self.node, self.day = node, day
        self.admin = node.sign_in(*administrator)
        http = lambda m, p, b=None: node.http(m, p, b, self.admin)[:2]  # noqa: E731
        dist = os.path.join(ROOT, "buks", "rooms", "dist")
        f = lambda n: json.load(open(os.path.join(dist, n), encoding="utf-8"))  # noqa: E731
        must = lambda ok, what, detail: None if ok else (_ for _ in ()).throw(SystemExit("beside: %s: %s" % (what, str(detail)[:1500])))  # noqa: E731
        st, r = http("POST", "/api/v1/admin/buks/trust", {"did": f("publisher.json")})
        st2, r2 = http("POST", "/api/v1/admin/buks/trust", {"did": f("verifier.json"), "role": "verifier"})
        must(st == 200 and st2 == 200, "trust", (r, r2))
        st, r = http("POST", "/api/v1/admin/buks/install", {"archive": f("rooms-1.0.0.buk"), "verifications": [f("rooms-1.0.0.verification.json")]})
        must(st == 200 and r.get("action") == "install", "staging of rooms", r)
        maker, checker = sp.Ubtp(node, self.admin), sp.Ubtp(node, node.sign_in(*sp.CHECKER))
        for who, action in ((maker, "submit"), (checker, "approve"), (maker, "merge")):
            x = who.change_set(action, r["change_set"])
            must(x["type"] == "result", "%s of the change set" % action, x)
        self.did, self.sessions = {}, {}
        for who, name, role in self.PEOPLE:
            st, p = http("POST", "/api/v1/identity/principals", {"kind": "human", "name": name + " (rooms)", "role": role})
            st2, x = http("POST", "/api/v1/identity/principals/%s/password" % p.get("did"), {"username": "rooms-" + who, "password": PASSWORD})
            must(st == 200 and st2 == 200, "the principal of %s" % who, (p, x))
            self.did[who] = p["did"]
            self.sessions[who] = sp.Ubtp(node, node.sign_in("rooms-" + who, PASSWORD))
        self.port("jonas", self.POLICY, "set_administrator", {"principal": self.did["jonas"]})
        self.atlas = self.port("jonas", self.POLICY, "add_room", {"name": "Atlas", "capacity": 4})["object_id"]
        self.board = self.port("jonas", self.POLICY, "add_room", {"name": "Boardroom", "capacity": 16, "requires_approval": True,
                                                                  "manager": self.did["ines"]})["object_id"]
        self.confirmed = self.port("chen", self.atlas, "book", {"title": "Design review", "start": at(day, "10:00"), "end": at(day, "11:00")})
        self.waiting = self.port("chen", self.board, "book", {"title": "Offsite", "start": at(day, "13:00"), "end": at(day, "15:00")})
        must(self.confirmed["state"] == "confirmed" and self.waiting["state"] == "pending", "the bookings", (self.confirmed, self.waiting))

    def port(self, who, target, name, params=None):
        r = self.sessions[who].mutate({"port": {"target": target, "name": name, "params": params or {}}})
        if r["type"] != "result":
            raise SystemExit("beside: the port %s as %s: %s" % (name, who, json.dumps(r["body"])[:1200]))
        return r["body"]["result"]

    def after(self):
        """After the browser scenarios of leave: rooms is installed and still works."""
        admin = self.node.sign_in(*self.administrator) if hasattr(self, "administrator") else self.admin
        st, r, _ = self.node.http("GET", "/api/v1/admin/buks", None, admin)
        listed = dict((b.get("name"), b.get("version")) for b in (r.get("buks", []) if st == 200 else []) if not b.get("genesis"))
        ses = sp.Ubtp(self.node, self.node.sign_in("rooms-chen", PASSWORD))
        cal = ses.mutate({"port": {"target": self.POLICY, "name": "calendar", "params": {"from_day": self.day, "to_day": self.day}}})
        rows = cal["body"].get("result") if cal["type"] == "result" else []
        # the scenarios of leave moved the clock, into the next year on one of the Servers: a
        # booking that waited may have expired at the start of its slot meanwhile
        day2 = "2028-12-20"
        b = ses.mutate({"port": {"target": self.atlas, "name": "book", "params": {"title": "After", "start": at(day2, "10:00"), "end": at(day2, "11:00")}}})
        waiting = ses.mutate({"port": {"target": self.waiting["booking"], "name": "status", "params": {}}})
        return {"installed": listed.get("rooms") == "1.0.0" and "leave" in listed, "buks": listed,
                "calendar_rows": [(x["room"], x["state"]) for x in rows or []],
                "the_booking_that_waited": waiting["body"].get("result", {}).get("state") if waiting["type"] == "result" else waiting["body"].get("code"),
                "booked_after": b["body"].get("result", {}).get("state") if b["type"] == "result" else b["body"].get("code")}


def browser_suite(a, work):
    webrun = load("web_run", "verify", "scenarios", "web", "run.py")
    setup = webrun.setup
    started = time.time()
    setup.build(a)
    parts, rooms = [], {}
    if a.only != "b":
        print("== A: leave 2.0 beside rooms 1.0, SCN-601 … SCN-607 in the browser (%s)" % a.backend, flush=True)
        b = argparse.Namespace(**vars(a))
        b.work, b.date, b.grant = os.path.join(work, "a"), "2027-01-01", False
        node, info = setup.start(b)
        try:
            beside = Beside(node, (info["admin"]["username"], info["admin"]["password"]), "2027-12-20")
            parts.append(webrun.browser("scn_601_607.mjs", info, work, a, "scn-601-607"))
            rooms["a"] = beside.after()
        finally:
            node.stop()
    if a.only != "a":
        print("== B: leave 1.0 → 1.1 → 2.0 with data, then rooms 1.0 beside it, SCN-608 in the browser (%s)" % a.backend, flush=True)
        b = argparse.Namespace(**vars(a))
        b.work, b.access = os.path.join(work, "b"), "policy"
        os.makedirs(b.work, exist_ok=True)
        leave_demo.build(b)
        b.binary_args = ["--web", os.path.abspath(a.web)]
        node = setup.start_node(b, b.work)
        try:
            demo = leave_demo.Demo(node, a.backend)
            quiet = open(os.path.join(b.work, "prepare.log"), "w", encoding="utf-8")
            shown, sys.stdout = sys.stdout, quiet
            try:
                in_flight = webrun.replay(leave_demo, demo)
            finally:
                sys.stdout = shown
                quiet.close()
            beside = Beside(node, sp.ADMIN, "2027-12-20")
            failed = [c for c in leave_demo.CHECKS if not c["ok"]]
            info = {
                "url": node.base + "/app/", "base": node.base, "tenant": node.tenant, "vae": "acme", "backend": a.backend,
                "date": leave_demo.V20_ON, "buk": demo.buk, "admin": {"username": sp.ADMIN[0], "password": sp.ADMIN[1]},
                "prepared": {"checks": len(leave_demo.CHECKS), "failed": len(failed), "first_failures": failed[:3],
                             "api_calls": demo.calls, "taken_over": demo.counts["taken_over"]},
                "employees": [{"id": e["id"], "name": e["name"], "username": e["id"].lower(),
                               "password": leave_demo.EMPLOYEE_PASSWORD, "principal": demo.did[e["id"]],
                               "object_id": demo.emp_oid[e["id"]]} for e in demo.org["employees"]],
                "requests": {i: {k: s.get(k) for k in ("slug", "object_id", "version", "employee", "submitted")}
                             for i, s in demo.requests.items() if s.get("object_id")},
                "in_flight": in_flight,
            }
            parts.append(webrun.browser("scn_608.mjs", info, work, a, "scn-608"))
            rooms["b"] = beside.after()
        finally:
            node.stop()
    checks = [c for p in parts for c in p["checks"]]
    summary = {}
    for g in webrun.GROUPS:
        mine = [c for c in checks if c["scenario"] == g]
        if mine:
            bad = [c for c in mine if not c["ok"]]
            summary[g] = {"checks": len(mine), "failed": len(bad), "result": "FAIL" if bad else "PASS"}
            print("%-20s %s  (%d checks%s)" % (g, summary[g]["result"], len(mine), ", %d failed" % len(bad) if bad else ""))
    failed = [c for c in checks if not c["ok"]]
    beside_ok = bool(rooms) and all(r["installed"] and r["booked_after"] == "confirmed" and ("Atlas", "confirmed") in [tuple(x) for x in r["calendar_rows"]]
                                    and r["the_booking_that_waited"] in ("pending", "expired") for r in rooms.values())
    ok = not failed and bool(checks) and beside_ok
    report = {"suite": "leave-web-beside-rooms", "scenario": "VER-SCN-3510 on a Server with rooms 1.0 installed", "backend": a.backend,
              "result": "pass" if ok else "fail", "seconds": round(time.time() - started, 1), "summary": summary,
              "passed": len(checks) - len(failed), "failed": len(failed),
              "rooms": {"installed": beside_ok, "servers": rooms}, "problems": [x for p in parts for x in p.get("problems", [])],
              "checks": checks}
    if a.report:
        with open(a.report, "w", encoding="utf-8") as fh:
            json.dump(report, fh, indent=1)
            fh.write("\n")
    print("%d checks, %d failed; rooms beside: %s; %.0f s on %s" % (len(checks), len(failed), json.dumps(rooms), time.time() - started, a.backend))
    print("leave in the browser beside rooms: %s" % ("PASS" if ok else "FAIL"), flush=True)
    return 0 if ok else 1


def main():
    ap = argparse.ArgumentParser(description="The demonstrations of leave and rooms on one Server.")
    ap.add_argument("--backend", choices=["memory", "postgres"])
    ap.add_argument("--database", help='PostgreSQL connection string without a password, e.g. "host=127.0.0.1 user=u dbname=d"')
    ap.add_argument("--report", help="write the JSON report to this file")
    ap.add_argument("--binary", help="ubos-server (default: target/debug/ubos-server, built when missing)")
    ap.add_argument("--forge", help="forge (default: target/debug/forge, built when missing)")
    ap.add_argument("--work", help="working directory of the Server log (default: a temporary directory)")
    ap.add_argument("--browser-suite", action="store_true", help="run the browser scenarios of leave beside rooms instead")
    ap.add_argument("--web", default=os.path.join(ROOT, "clients", "web", "dist"), help="the built web client (--browser-suite)")
    ap.add_argument("--shots", help="directory of the screenshots (--browser-suite; default: none)")
    ap.add_argument("--only", choices=["a", "b"], help="--browser-suite: run one of the two Servers only")
    a = ap.parse_args()
    a.access = "policy"
    a.backend = a.backend or ("postgres" if a.database else "memory")
    if a.backend == "postgres" and not a.database:
        ap.error("--backend postgres needs --database")
    if a.backend == "memory":
        a.database = None
    work = a.work or tempfile.mkdtemp(prefix="leave-rooms-together-")
    os.makedirs(work, exist_ok=True)
    rc = browser_suite(a, work) if a.browser_suite else demonstrations(a, work)
    if rc == 0 and not a.work:
        shutil.rmtree(work, ignore_errors=True)
    elif rc != 0:
        print("the Server log is in %s" % work)
    sys.exit(rc)


if __name__ == "__main__":
    main()

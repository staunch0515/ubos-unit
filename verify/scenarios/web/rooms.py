#!/usr/bin/env python3
"""The generic improvements of the generated Web UI (PH-4 part 3d, DEC-138 items 8 and 10),
walked with the `rooms` Buk in a browser.

    python3 verify/scenarios/web/rooms.py
    python3 verify/scenarios/web/rooms.py --database "host=127.0.0.1 user=U dbname=D"

One command packs, signs and verifies the `rooms` Buk 1.0, starts `ubos-server` (the `dev`
preset for its test clock, `--access policy`, the built web client), installs the Buk by a
change set of two administrators, registers five people and two rooms through the API and
then drives Chromium with Playwright (`rooms.mjs`); every person signs in as their own
principal:

  1. a rooms administrator adds a room and picks its room manager by name in the form
     (the widget `principal`, IF-NOD-079);
  2. a person opens the calendar of all rooms: both days of the form are prefilled with
     today — the date of the clock of the Server — and the bookings are shown as a table
     under the labels the port declares, the times with hours and minutes, the booking as
     a link with its title, the requester by name;
  3. a result whose port declares no shape is a table under the names of its members,
     with the same widgets;
  4. the Server refuses the list of people to a person who may not fill in the form.

The client and the node know nothing of the Buk: what the pages show comes from the
declarations of the ports (`ui: {defaults, widgets, result}`, IF-NOD-075).

It prints the checks, writes the JSON report (`--report`) and the screenshots
(`--shots DIR`). The exit code is 0 when every check passed.

Needs: the binaries `ubos-server` and `forge` (`--binary`, `--forge`), `clients/web/dist`
(`npm ci && npm run build` in clients/web), Node.js with Playwright and its Chromium
(`NODE_PATH`, default /opt/node-tools/node_modules). PostgreSQL: the password comes from
PGPASSWORD; the role is a member of `ubos_app`. The helpers are those of
`verify/scenarios/server/scn_packages.py`.
"""

import argparse
import json
import os
import secrets
import subprocess
import sys
import tempfile
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(HERE)))
sys.path.insert(0, os.path.join(os.path.dirname(HERE), "server"))
import scn_packages as sp  # noqa: E402  (Node, Ubtp, check, the administrators)

check, CHECKS = sp.check, sp.CHECKS
POLICY = "b00c0000-0000-4000-8000-000000000002"
PASSWORD = "Rooms-pass-" + secrets.token_hex(6)
UI = "/api/v1/ui/acme/"
DAY = "2027-03-01"
T0 = DAY + "T08:00:00.000000Z"
# who, name, role
PEOPLE = [
    ("jonas", "Jonas Berg", "rooms.admin"),
    ("ines", "Ines Moreau", "rooms.user"),
    ("chen", "Chen Wei", "rooms.user"),
    ("dana", "Dana Okafor", "rooms.user"),
    ("grace", "Grace Kim", "rooms.user"),
]


def at(hhmm, day=DAY):
    return "%sT%s:00.000000Z" % (day, hhmm)


def pack(a, work):
    """Pack, sign and verify the Forge project with keys of this run."""
    f = lambda n: os.path.join(work, "rooms-" + n)  # noqa: E731
    for key in ("publisher.key", "verifier.key"):
        with open(f(key), "w") as fh:
            fh.write(secrets.token_hex(32) + "\n")
    for args in (
        ["pack", os.path.join(ROOT, "buks", "rooms", "v1.0"), "--out", f("archive.buk")],
        ["sign", f("archive.buk"), "--key", f("publisher.key"), "--publisher", f("publisher.json")],
        ["verify", f("archive.buk"), "--publishers", f("publisher.json"), "--key", f("verifier.key"),
         "--did", "did:web:verifier.rooms.check.ubos.example", "--verifier", f("verifier.json"),
         "--at", "2026-01-01T00:00:00.000000Z", "--out", f("verification.json")],
    ):
        r = subprocess.run([a.forge] + args, capture_output=True, text=True)
        if r.returncode != 0:
            raise SystemExit("forge %s: %s%s" % (args[0], r.stdout, r.stderr))
    return [json.load(open(f(n))) for n in ("archive.buk", "publisher.json", "verifier.json", "verification.json")]


class Run:
    def __init__(self, node):
        self.node, self.tokens, self.did, self.sessions, self.room = node, {}, {}, {}, {}

    def http(self, method, path, body=None, who=None):
        return self.node.http(method, path, body, self.tokens.get(who) if who else None)[:2]

    def port(self, who, target, name, params=None):
        r = self.sessions[who].mutate({"port": {"target": target, "name": name, "params": params or {}}})
        return (r["body"].get("result"), None) if r["type"] == "result" else (None, r["body"])

    def setup(self, buk, publisher, verifier, record):
        node = self.node
        self.tokens["admin"] = node.sign_in(*sp.ADMIN)
        st, r = self.http("POST", "/api/v1/admin/clock", {"set": T0, "run": True}, "admin")
        check("the test clock is set to %s" % T0, st == 200 and r.get("now") == T0, (st, r))
        _, p = self.http("POST", "/api/v1/identity/principals", {"kind": "human", "name": "Checker", "role": "admin"}, "admin")
        self.http("POST", "/api/v1/identity/principals/%s/password" % p["did"],
                  {"username": sp.CHECKER[0], "password": sp.CHECKER[1]}, "admin")
        self.tokens["checker"] = node.sign_in(*sp.CHECKER)
        for who in ("admin", "checker"):
            self.sessions[who] = sp.Ubtp(node, self.tokens[who])
        for doc, role in ((publisher, "publisher"), (verifier, "verifier")):
            self.http("POST", "/api/v1/admin/buks/trust", {"did": doc, "role": role}, "admin")
        st, r = self.http("POST", "/api/v1/admin/buks/install", {"archive": buk, "verifications": [record]}, "admin")
        cs = r.get("change_set")
        maker, checker = self.sessions["admin"], self.sessions["checker"]
        steps = [maker.change_set("submit", cs), checker.change_set("approve", cs), maker.change_set("merge", cs)]
        check("rooms %s is installed by a change set of two administrators" % buk["manifest"]["version"],
              st == 200 and all(s["type"] == "result" for s in steps), (st, r, steps))

    def people(self):
        for who, name, role in PEOPLE:
            _, p = self.http("POST", "/api/v1/identity/principals", {"kind": "human", "name": name, "role": role}, "admin")
            self.http("POST", "/api/v1/identity/principals/%s/password" % p["did"], {"username": who, "password": PASSWORD}, "admin")
            self.did[who], self.tokens[who] = p["did"], self.node.sign_in(who, PASSWORD)
            self.sessions[who] = sp.Ubtp(self.node, self.tokens[who])
        _, e = self.port("jonas", POLICY, "set_administrator", {"principal": self.did["jonas"]})
        errs = [e]
        for name, seats in (("Atlas", 4), ("Birch", 8)):
            r, e = self.port("jonas", POLICY, "add_room", {"name": name, "capacity": seats})
            self.room[name] = (r or {}).get("object_id")
            errs.append(e)
        for who, room, lo, hi, title in (("chen", "Atlas", "09:00", "10:00", "Stand-up"),
                                         ("dana", "Birch", "10:00", "11:30", "Design review"),
                                         ("chen", "Birch", "14:15", "15:00", "Supplier call")):
            errs.append(self.port(who, self.room[room], "book", {"title": title, "start": at(lo), "end": at(hi)})[1])
        errs.append(self.port("grace", self.room["Atlas"], "book",
                              {"title": "Planning", "start": at("09:30", "2027-03-02"), "end": at("11:00", "2027-03-02")})[1])
        check("five people, the rooms Atlas and Birch and four bookings are made through the API",
              all(x is None for x in errs) and all(self.room.values()), errs)

    def api_checks(self):
        """What the routes answer, beside what the pages show."""
        q = "candidates?object=%s&port=add_room&parameter=manager" % POLICY
        st, r = self.http("GET", UI + q, who="jonas")
        names = [i.get("name") for i in r.get("items", [])] if st == 200 else []
        check("IF-NOD-079: the people the parameter of the room manager can name are the active people of the "
              "directory, in the order of their names",
              st == 200 and names == sorted(names) and {n for _, n, _ in PEOPLE} <= set(names), (st, r))
        st, r = self.http("GET", UI + q, who="chen")
        check("IF-NOD-079: a person who is not permitted the port is refused the list of people (IAM.NOT_FOUND)",
              st == 404 and r.get("code") == "IAM.NOT_FOUND", (st, r))
        st, r = self.http("GET", UI + "candidates?object=%s&port=add_room&parameter=name" % POLICY, who="jonas")
        check("IF-NOD-079: a parameter that picks no person has no list of people (IAM.NOT_FOUND)",
              st == 404 and r.get("code") == "IAM.NOT_FOUND", (st, r))
        st, r = self.http("POST", UI + "port", {"object": POLICY, "port": "add_room",
                                                "params": {"name": "X", "capacity": 2, "manager": "Ines"}}, "jonas")
        errs = [(e.get("field"), e.get("code")) for e in r.get("errors", [])] if st == 200 else []
        check("IF-NOD-075: a value of a parameter that picks a person which is no principal is an error of that field",
              errs == [("manager", "MODEL.INVALID_VALUE")], (st, r))
        st, r = self.http("POST", UI + "port", {"object": POLICY, "port": "calendar"}, "chen")
        fields = {f["name"]: f for f in r.get("fields", [])} if st == 200 else {}
        shape = [(f.get("name"), f.get("label"), f.get("widget")) for f in r.get("result_fields", [])]
        check("IF-NOD-075: the days of the calendar start from the date of the clock, and the form names the shape "
              "of the records of the result with a widget each",
              fields.get("from_day", {}).get("default") == DAY and fields.get("to_day", {}).get("default") == DAY
              and ("start", "Start", "instant") in shape and ("booking", "Booking", "reference") in shape
              and ("requester", "Requester", "principal") in shape, (st, r))
        st, r = self.http("POST", UI + "execute", {"object": POLICY, "port": "calendar",
                                                   "params": {"from_day": DAY, "to_day": DAY}}, "chen")
        rows = r.get("result") if st == 200 else None
        related = r.get("related", {}) if st == 200 else {}
        check("IF-NOD-076: the answer of an executed port names the objects its result names (`related`) and the "
              "principals (`principals`)",
              isinstance(rows, list) and len(rows) == 3 and all(x.get("booking") in related for x in rows)
              and all(x.get("requester") in r.get("principals", {}) for x in rows), (st, r))


def browser(a, work, run):
    info = {
        "url": run.node.base + "/app/", "base": run.node.base, "tenant": run.node.tenant, "vae": "acme",
        "backend": "postgres" if a.database else "memory", "day": DAY,
        "admin": {"username": sp.ADMIN[0], "password": sp.ADMIN[1]},
        "people": {who: {"name": name, "username": who, "password": PASSWORD, "principal": run.did[who]}
                   for who, name, _ in PEOPLE},
        "rooms": run.room,
    }
    info_file, out = os.path.join(work, "rooms-info.json"), os.path.join(work, "rooms-out.json")
    with open(info_file, "w", encoding="utf-8") as fh:
        json.dump(info, fh, indent=1)
    env = dict(os.environ, NODE_PATH=os.environ.get("NODE_PATH", "/opt/node-tools/node_modules"))
    cmd = ["node", os.path.join(HERE, "rooms.mjs"), info_file, out] + ([a.shots] if a.shots else [])
    r = subprocess.run(cmd, env=env, cwd=HERE, timeout=1200)
    if not os.path.exists(out):
        check("browser: rooms.mjs runs", False, "exit code %s without a report" % r.returncode)
        return []
    with open(out, encoding="utf-8") as fh:
        found = json.load(fh)
    for c in found["checks"]:
        CHECKS.append({"check": "browser: " + c["check"], "ok": c["ok"], "detail": None if c["ok"] else json.dumps(c.get("detail"))[:2000]})
    check("browser: no script error and no unexpected console error on any page", not found.get("problems"), found.get("problems"))
    return found.get("problems", [])


def main():
    ap = argparse.ArgumentParser(description="The generic Web UI improvements of PH-4 part 3d, walked with rooms in a browser.")
    ap.add_argument("--database", help='PostgreSQL connection string without a password, e.g. "host=127.0.0.1 user=u dbname=d"')
    ap.add_argument("--web", default=os.path.join(ROOT, "clients", "web", "dist"))
    ap.add_argument("--binary", default=os.path.join(ROOT, "target", "debug", "ubos-server"))
    ap.add_argument("--forge", default=os.path.join(ROOT, "target", "debug", "forge"))
    ap.add_argument("--work", help="working directory (default: a temporary directory)")
    ap.add_argument("--shots", help="directory of the screenshots (default: none)")
    ap.add_argument("--report", help="write the JSON report to this file")
    a = ap.parse_args()
    a.access = "policy"
    if a.shots:
        a.shots = os.path.abspath(a.shots)
    if not os.path.isfile(os.path.join(a.web, "index.html")):
        raise SystemExit("%s holds no index.html: run `npm ci && npm run build` in clients/web" % a.web)
    started = time.time()
    work = a.work or tempfile.mkdtemp(prefix="rooms-web-")
    os.makedirs(work, exist_ok=True)
    wrapper = os.path.join(work, "ubos-server-web")
    with open(wrapper, "w") as fh:
        fh.write('#!/bin/sh\nexec "%s" --web "%s" "$@"\n' % (os.path.abspath(a.binary), os.path.abspath(a.web)))
    os.chmod(wrapper, 0o755)
    a.binary = wrapper
    archive = pack(a, work)
    node = sp.Node(a, work)
    run, failure = Run(node), None
    try:
        try:
            run.setup(*archive)
            run.people()
            run.api_checks()
            browser(a, work, run)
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
    backend = "postgres" if a.database else "memory"
    if a.report:
        with open(a.report, "w", encoding="utf-8") as fh:
            json.dump({"suite": "rooms-web", "part": "PH-4 3d", "backend": backend, "archive": archive[0]["root"],
                       "result": "pass" if ok else "fail", "failure": failure, "seconds": round(time.time() - started, 1),
                       "passed": len(CHECKS) - len(failed), "failed": len(failed), "checks": CHECKS}, fh, indent=1)
            fh.write("\n")
    print("%d checks, %d failed; %.0f s on %s" % (len(CHECKS), len(failed), time.time() - started, backend))
    print("rooms in the browser: %s" % ("PASS" if ok else "FAIL"), flush=True)
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()

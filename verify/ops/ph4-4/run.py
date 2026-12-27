#!/usr/bin/env python3
"""SUITE-NOD-OPS, PH-4 part: `leave` 2.0 and `rooms` 1.0 on one production Server (PH-4
step 4, DEC-137, DEC-140; SCN-707, VER-SCN-4530, VER-SCN-4520 step 3; MET-OPS-024,
MET-BIZ-008; EXIT-4-19 on a simulated host — the real host is step 5).

One command simulates a fresh host as `verify/ops/ph3-6/run.py` does — a directory tree
with an installation prefix, a new PostgreSQL 16 cluster with WAL archiving, a stand-in
for `systemctl` — installs the node by the installation guide in the `production` preset
(TLS 1.3 only, no anonymous access, no test clock, grants from the policy set) and then:

  leave       the `leave` Buk 2.0 by a change set of two administrators, the sample
              organisation, the first requests of the sample year: some decided, some
              pending when `rooms` arrives
  install     the head roots are recorded; `rooms` 1.0 is installed through its install
              plan on the protected line, one change set; everything of `leave` is compared
              before and after: every object of its classes with the hash of its version,
              the objects it shipped (policies, sheets, workflows, schedules, logic), its
              classes as the generated user interface serves them, its ledger, the balances,
              its installation record, the open decisions and every inbox
  revert      the installation is taken back by the revert of its change set: `leave` is
              unchanged again (VER-SCN-4530 step 4); `rooms` is then installed a second time
  people      the people of `rooms` are principals with a role of `rooms` only; two
              employees of `leave` are given a role of `rooms` as well
  matrix      the security table of VER-SCN-4530 step 2: every principal with roles of one
              Buk only × every class, every port and every workflow of the other Buk × every
              interface (UBTP, REST, the routes of the generated user interface) — each
              request is refused or answers nothing; the controls — the same calls by a
              principal who holds a role of the Buk — succeed; nothing changed
  use         a rooms scenario and the leave requests of the sample at the same time, each
              on a thread of its own; then the people with roles of both; the leave
              balances are compared with `buks/leave/sample/expected-balances.csv`
              (MET-OPS-024)
  browser     `web.mjs`: the scenarios of both Buks through the generated Web UI in
              Chromium over TLS, each person signed in as a principal of their own
  drill       a base backup and the restore drill with both Buks installed: the restored
              heads equal the recorded ones
  demos       `together.py` on a database of the same cluster with the installed binary, in
              the `dev` preset for its test clock: the leave demonstration of the whole
              year 2027 and the rooms demonstration of its sample week on ONE Server,
              interleaved day by day; every table equals the expected results
  suite       the browser scenarios SCN-601 … SCN-608 of `leave` (`verify/scenarios/web`)
              on Servers that have `rooms` installed and in use beside it (`dev` preset)
  scan        `verify/tools/package_scan.py`: 0 lines of the Web client, the node and the
              kernel name a class, a port, a role or the name of either Buk

**The clock.** The production preset has no test clock (FR-OPS-014). On the production
Server the requests of the leave sample are re-dated into the year of the run as
`verify/ops/ph3-6/run.py` does it, and the bookings lie on the next days; what depends on
the passing of time — escalations, the schedules, the year end, the expiry of a booking at
the start of its slot — runs in the parts `demos` and `suite`, with the installed binary
on the same PostgreSQL cluster in the `dev` preset.

Usage:
  run.py [--binary ubos-server] [--forge forge] [--work DIR] [--report FILE] [--evidence DIR]
         [--pg-bin DIR] [--web clients/web/dist] [--node-path DIR] [--shots DIR] [--skip browser,demos,suite,drill]
         [--keep] [--hold FILE]

Standard library only (plus `openssl`, the PostgreSQL server binaries and Node.js with
Playwright for the browser parts). The exit status is 0 when every check passed.
"""

import argparse
import datetime
import importlib.util
import json
import os
import platform
import secrets
import shutil
import subprocess
import sys
import threading
import time
import uuid

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(HERE)))


def load(name, *path):
    spec = importlib.util.spec_from_file_location(name, os.path.join(ROOT, *path))
    mod = importlib.util.module_from_spec(spec)
    sys.modules[name] = mod
    spec.loader.exec_module(mod)
    return mod


ph36 = load("ph36", "verify", "ops", "ph3-6", "run.py")       # the simulated host, the installation, the leave sample
sp, web_setup = ph36.sp, ph36.web_setup
check, CHECKS, REPORT = ph36.check, ph36.CHECKS, ph36.REPORT
PENDING = ph36.PENDING
UI = "/api/v1/ui/acme/"
REFUSED = ("IAM.DENIED", "IAM.NOT_FOUND")
PASSWORD = "Rooms-pass-" + secrets.token_hex(6)
# the people of the rooms sample (buks/rooms/sample/organisation.json): a role of rooms only
ROOMS_PEOPLE = [("chen", "Chen Wei", "rooms.user"), ("dana", "Dana Okafor", "rooms.user"), ("grace", "Grace Kim", "rooms.user"),
                ("ines", "Ines Moreau", "rooms.user"), ("jonas", "Jonas Berg", "rooms.admin")]
ROOMS_POLICY = "b00c0000-0000-4000-8000-000000000002"
# the employees of the leave sample who get a role of rooms as well: the department head who
# approves R007 (she becomes the room manager of a room that requires approval) and the
# requester of R009
BOTH = ["E01", "E12"]


class Buk:
    """What a packed Buk declares, read from its archive: nothing of it is written here."""

    def __init__(self, dist, name, version):
        f = lambda n: json.load(open(os.path.join(dist, n), encoding="utf-8"))  # noqa: E731
        self.name, self.version = name, version
        self.archive = f("%s-%s.buk" % (name, version))
        self.record = f("%s-%s.verification.json" % (name, version))
        self.publisher, self.verifier = f("publisher.json"), f("verifier.json")
        content = self.archive["content"]
        self.classes = {v["name"]: v for k, v in sorted(content.items()) if k.startswith("classes/")}
        self.ports = [(c, p["name"], p.get("kind")) for c, v in self.classes.items() for p in v.get("ports", [])]
        # the objects it ships: object identifier -> class
        self.shipped = {v["object_id"]: v["class"] for v in content.values() if isinstance(v, dict) and v.get("object_id")}
        self.workflows = sorted(o for o, c in self.shipped.items() if c == "WorkflowDefinition")
        self.scenarios = sorted(k for k in content if k.startswith("scenarios/"))


def binaries(a, work):
    """The Server under test and Forge; the archives of both Buks (built when missing or stale)."""
    target = os.path.join(ROOT, "target", "debug")
    if not a.binary or not a.forge:
        env = dict(os.environ, CARGO_PROFILE_DEV_DEBUG=os.environ.get("CARGO_PROFILE_DEV_DEBUG", "0"))
        subprocess.run(["cargo", "build", "--quiet", "--locked", "-p", "ubos-node", "--bin", "ubos-server",
                        "-p", "ubos-forge", "--bin", "forge"], cwd=ROOT, env=env, check=True)
    a.binary = os.path.abspath(a.binary or os.path.join(target, "ubos-server"))
    a.forge = os.path.abspath(a.forge or os.path.join(target, "forge"))
    out = os.path.join(work, "build", "v1")
    os.makedirs(out)
    v1 = os.path.join(out, "ubos-server")
    shutil.copy(a.binary, v1)
    os.chmod(v1, 0o755)
    web_setup.build(argparse.Namespace(binary=v1, forge=a.forge))      # buks/leave/dist
    rooms = os.path.join(ROOT, "buks", "rooms")
    dist = os.path.join(rooms, "dist")
    need = [os.path.join(dist, n) for n in ("rooms-1.0.0.buk", "rooms-1.0.0.verification.json", "publisher.json", "verifier.json")]
    stale = not all(os.path.exists(n) for n in need) or any(
        os.path.getmtime(os.path.join(base, f)) > min(os.path.getmtime(n) for n in need)
        for base, _, files in os.walk(os.path.join(rooms, "v1.0")) for f in files)
    if stale:
        r = subprocess.run(["bash", os.path.join(rooms, "build.sh")], env=dict(os.environ, FORGE=a.forge), capture_output=True, text=True)
        if r.returncode != 0:
            raise SystemExit("buks/rooms/build.sh failed:\n" + r.stdout[-3000:] + r.stderr[-3000:])
    version = subprocess.run([v1, "version"], capture_output=True, text=True).stdout.strip().split(" ")[-1]
    return v1, version


# ---- what a Buk holds on the Server ---------------------------------------------------------

class State:
    """Reads of the administrator: everything a Buk holds, for a comparison before and after."""

    def __init__(self, h, admin):
        self.h, self.admin = h, admin

    def query(self, body):
        r = self.admin.send("query", dict(body, branch="main"))
        return r["body"].get("items", []) if r["type"] == "result" else {"error": r["body"]}

    def objects(self, classes):
        """Every object of the classes: "Class/object identifier" -> the hash of its version and its state."""
        out = {}
        for cls in classes:
            items = self.query({"query": {"from": cls, "limit": 1000}})
            if isinstance(items, dict):
                out[cls] = json.dumps(items, sort_keys=True)
                continue
            for it in items:
                out["%s/%s" % (cls, it["object_id"])] = "%s %s" % (it.get("version_hash"), it.get("state"))
        return out

    def served(self, classes):
        """The classes as the generated user interface serves them: fields, actions, layout."""
        out = {}
        for cls in classes:
            st, v, _ = self.h.http("POST", UI + "view", {"class": cls, "mode": "list"}, self.h.admin_token)
            v = v if isinstance(v, dict) else {"body": v}
            out[cls] = json.dumps({k: v.get(k) for k in v if k not in ("rows", "items", "page", "count", "total", "evaluated_at")},
                                  sort_keys=True) if st == 200 else "status %s" % st
        return out

    def record(self, name):
        st, r, _ = self.h.http("GET", "/api/v1/admin/buks/item?buk=" + name, token=self.h.admin_token)
        return r if st == 200 else {"status": st, "body": r}


def leave_state(h, state, leave, buk):
    """Everything of `leave` on the Server."""
    platform_classes = sorted(set(buk.shipped.values()) - set(buk.classes))
    all_of = state.objects(platform_classes)
    record = state.record("leave")
    ledger, balances = {}, {}
    for e in sorted(leave.emp):
        for t in ("annual", "sick"):
            ledger["%s %s" % (e, t)] = json.dumps(state.query({"ledger": {"class": "LeaveEntry", "ledger_key": {
                "leave_type": t, "account": e}}}), sort_keys=True)
            res, err = leave.port(leave.info["hr_approver"], leave.emp[e]["object_id"], "balance", {"leave_type": t})
            balances["%s %s" % (e, t)] = json.dumps(res["fields"] if res else err, sort_keys=True)
    inbox = {}
    for e in sorted(leave.emp):
        st, box, _ = h.http("GET", UI + "inbox", token=leave.tokens[e])
        inbox[e] = json.dumps(box, sort_keys=True) if st == 200 else "status %s" % st
    st, pend, _ = h.http("GET", PENDING + "?limit=1000", token=h.admin_token)
    return {
        "objects": state.objects([c for c, v in buk.classes.items() if v.get("kind") != "ledger"]),
        # what the Buk shipped, among the objects of the platform classes
        "shipped": {k: v for k, v in all_of.items() if k.split("/", 1)[-1] in buk.shipped},
        "classes": state.served(sorted(buk.classes)),
        "ledger": ledger, "balances": balances, "inbox": inbox,
        "pending": {c["pending_change_id"]: c.get("state") for c in (pend.get("items", []) if st == 200 else [])},
        "record": {k: record.get(k) for k in ("name", "version", "archive_root", "status", "classes", "verification",
                                              "history", "items", "configuration", "namespaces")},
    }, all_of


def differences(before, after):
    out = {}
    for part in before:
        b, a = before[part], after[part]
        keys = [k for k in sorted(set(b) | set(a)) if b.get(k) != a.get(k)]
        if keys:
            out[part] = {k: (b.get(k), a.get(k)) for k in keys[:20]}
    return out


# ---- the installation of rooms (SCN-707 step 1) ---------------------------------------------

def install_rooms(h, leave, lbuk, rbuk, evidence):
    admin = sp.Ubtp(h, h.admin_token)
    checker = sp.Ubtp(h, h.sign_in(*sp.CHECKER))
    state = State(h, admin)
    heads_before = h.heads("ph4-4-before-rooms")
    before, platform_before = leave_state(h, state, leave, lbuk)
    waiting = [rid for rid in leave.stored if leave.read(rid).get("state") == "pending"]
    counts = {k: len(v) for k, v in before.items() if isinstance(v, dict)}
    check("install: before — the head roots of %d branches are recorded (restore point), and what leave holds: %d "
          "objects of its classes, %d shipped objects, %d classes, %d ledger accounts, %d open decisions; %d requests "
          "are pending (%s)" % (len(heads_before or []), counts["objects"], counts["shipped"], counts["classes"],
                                counts["ledger"], len([s for s in before["pending"].values() if s == "pending"]),
                                len(waiting), ", ".join(waiting)),
          heads_before and counts["objects"] > 20 and waiting
          and counts["shipped"] == len([c for c in lbuk.shipped.values() if c not in lbuk.classes])
          and not [k for k, v in before["objects"].items() if "/" not in k], (counts, heads_before, before["objects"]))
    t0 = time.time()
    http = lambda m, p, b=None: h.http(m, p, b, h.admin_token)[:2]  # noqa: E731
    st1, r1 = http("POST", "/api/v1/admin/buks/trust", {"did": rbuk.publisher})
    st2, r2 = http("POST", "/api/v1/admin/buks/trust", {"did": rbuk.verifier, "role": "verifier"})
    check("install: the publisher and the verifier of the rooms archive are trusted", st1 == 200 and st2 == 200, (r1, r2))
    st, r = http("POST", "/api/v1/admin/buks/install", {"archive": rbuk.archive, "verifications": [rbuk.record]})
    plan = r.get("plan", {}) if st == 200 else {}
    cats = plan.get("categories", {})
    touched = [i for c in cats.values() for i in c.get("items", []) if i.get("op") != "add"
               or i.get("class") in lbuk.classes or i.get("object_id") in lbuk.shipped]
    check("install: the installation of rooms %s is staged with its verification record; its install plan adds %d "
          "classes, the logic and %d objects, changes and removes nothing, and names nothing of leave"
          % (rbuk.version, cats.get("classes", {}).get("add", 0), cats.get("other", {}).get("add", 0)),
          st == 200 and r.get("action") == "install" and plan.get("archive_root") == rbuk.archive["root"]
          and cats.get("classes", {}).get("add") == len(rbuk.classes) and not touched
          and all(c.get("change") == 0 and c.get("remove") == 0 for c in cats.values()), (st, r))
    cs = r.get("change_set")
    r_self = admin.change_set("submit", cs)
    r_own = admin.change_set("approve", cs)
    r_app = checker.change_set("approve", cs)
    r_merge = admin.change_set("merge", cs)
    check("install: one change set on the protected line — submitted by the administrator, who cannot approve it "
          "(IAM.DENIED), approved by the second administrator, merged",
          r_self["type"] == "result" and r_own["type"] == "error" and r_own["body"].get("code") == "IAM.DENIED"
          and r_app["type"] == "result" and r_merge["type"] == "result", (r_self, r_own, r_app, r_merge))
    rec = state.record("rooms")
    ver = rec.get("verification", {})
    check("install: rooms %s is installed with its verification record (verified by %s; the record of the %d shipped "
          "scenarios SCN-701 … -704 and -706, which ran on the sandbox of the verification and again at the merge), "
          "its history names this one change set" % (rbuk.version, ver.get("verified_by"), len(rbuk.scenarios)),
          rec.get("status") == "installed" and rec.get("version") == rbuk.version and rec.get("archive_root") == rbuk.archive["root"]
          and ver.get("status") == "verified" and [x.get("change_set") for x in rec.get("history", [])] == [cs]
          and len(rbuk.scenarios) >= 5, rec)
    st, r = http("GET", "/api/v1/admin/buks")
    listed = sorted((b.get("name"), b.get("version"), (b.get("verification") or {}).get("status"))
                    for b in (r.get("buks", []) if st == 200 else []) if not b.get("genesis"))
    check("install: both packages are listed as installed with their versions and verification records (%s)" % listed,
          listed == [("leave", lbuk.version, "verified"), ("rooms", rbuk.version, "verified")], (st, r))
    seconds = round(time.time() - t0, 2)
    # after
    leave.connect()
    admin = sp.Ubtp(h, h.admin_token)
    state = State(h, admin)
    after, platform_after = leave_state(h, state, leave, lbuk)
    diff = differences(before, after)
    check("install: NOTHING of leave changed — the %d objects of its classes (version hashes and states), its %d "
          "shipped policies, sheets, workflows, schedules and logic, its %d classes as the user interface serves "
          "them, the ledger of %d accounts, the %d balances, its installation record, the open decisions and the "
          "inbox of every employee are equal before and after"
          % (counts["objects"], counts["shipped"], counts["classes"], counts["ledger"], len(before["balances"])),
          not diff and before == after, diff)
    new = {k: v for k, v in platform_after.items() if k not in platform_before}
    changed = [k for k in platform_before if platform_before[k] != platform_after.get(k)]
    foreign = [k for k in new if k.split("/", 1)[-1] not in rbuk.shipped]
    check("install: among the objects of the platform classes (%s) the installation added the %d objects rooms "
          "ships and changed or removed none" % (", ".join(sorted({k.split("/")[0] for k in platform_before})), len(new)),
          not changed and not foreign and len(new) == len([c for c in rbuk.shipped.values() if c not in rbuk.classes]),
          (changed, foreign, sorted(new)))
    heads_after = h.heads("ph4-4-after-rooms")
    moved = [b for b in (heads_after or []) if b not in (heads_before or [])]
    check("install: the head roots after the installation are recorded; the line the change set was merged into "
          "moved, no other branch did", heads_after and len(heads_after) >= len(heads_before or [])
          and 1 <= len(moved) <= 2 + len(heads_after) - len(heads_before), (heads_before, heads_after))
    # VER-SCN-4530 step 4: the installation is taken back and leave is unchanged. A revert
    # is possible until the Buk is used — afterwards the objects it shipped have changed
    # (VER.MERGE_CONFLICT) — so it is shown here, on this simulated host, right after the
    # installation, which is then made again.
    rev = admin.mutate({"revert": {"change_set": cs}})
    leave.connect()
    admin, checker = sp.Ubtp(h, h.admin_token), sp.Ubtp(h, h.sign_in(*sp.CHECKER))
    state = State(h, admin)
    st, lst = http("GET", "/api/v1/admin/buks")
    listed = sorted(b.get("name") for b in (lst.get("buks", []) if st == 200 else []) if not b.get("genesis"))
    gone = state.record("rooms")
    reverted, platform_reverted = leave_state(h, state, leave, lbuk)
    left = state.objects(list(rbuk.classes))
    check("revert: the installation of rooms is taken back by the revert of its change set, in one commit; rooms is "
          "not installed any more, its classes answer nothing (%s)" % ", ".join(sorted(set(left.values()))[:2])[:120],
          rev["type"] == "result" and len(rev["body"].get("commits", [])) == 1 and listed == ["leave"] and gone.get("status") == 404
          and not [k for k in left if "/" in k], (rev, listed, gone, left))
    diff_r = differences(before, reverted)
    check("revert: after the revert leave is unchanged — everything compared at the installation equals the state "
          "before it, and the objects of the platform classes are those of before",
          before == reverted and platform_reverted == platform_before, diff_r or
          [k for k in set(platform_before) | set(platform_reverted) if platform_before.get(k) != platform_reverted.get(k)])
    st0, r0 = http("POST", "/api/v1/admin/buks/install", {"archive": rbuk.archive, "verifications": [rbuk.record]})
    again = "loader/%s-%s-again" % (rbuk.name, rbuk.version.replace(".", "-"))
    st, r = (st0, r0) if st0 == 200 else http("POST", "/api/v1/admin/buks/install", {
        "archive": rbuk.archive, "verifications": [rbuk.record], "loader": again})
    cs2 = r.get("change_set") if st == 200 else None
    steps2 = [admin.change_set("submit", cs2), checker.change_set("approve", cs2), admin.change_set("merge", cs2)] if cs2 else []
    rec = state.record("rooms")
    # DEC-141 item 3 (finding X-3): the same request stages the archive again — the Server
    # names the next loader line, the line of the reverted installation still exists
    check("revert: rooms is installed again by a second change set of the two administrators; the same request, "
          "naming no loader line, stages the archive again (%s, on %s)" % (st0, r0.get("loader") if st0 == 200 else r0.get("code")),
          st0 == 200 and str(r0.get("loader", "")).endswith("-2")
          and cs2 and all(x["type"] == "result" for x in steps2) and rec.get("status") == "installed"
          and [x.get("change_set") for x in rec.get("history", [])] == [cs2], (st0, r0, st, r, steps2, rec))
    leave.connect()
    admin = sp.Ubtp(h, h.admin_token)
    state = State(h, admin)
    after2, platform_after2 = leave_state(h, state, leave, lbuk)
    check("revert: and again nothing of leave changed; the objects rooms ships are there again",
          after2 == before and sorted(k for k in platform_after2 if k not in platform_before) == sorted(new),
          differences(before, after2))
    REPORT["revert_of_rooms"] = {"reverted_change_set": cs, "commits": len(rev["body"].get("commits", [])) if rev["type"] == "result" else None,
                                 "leave_unchanged": before == reverted, "installed_again_by": cs2,
                                 "plain_restage": {"status": st0, "code": r0.get("code") if isinstance(r0, dict) else None},
                                 "loader_of_the_second_installation": r.get("loader") if st == 200 else None}
    REPORT["installation_of_rooms"] = {
        "seconds": seconds, "change_set": cs, "archive_root": rbuk.archive["root"], "plan": {k: {x: v.get(x) for x in ("add", "change", "remove")} for k, v in cats.items()},
        "verified_by": ver.get("verified_by"), "shipped_scenarios": rbuk.scenarios,
        "leave_before_after": {"equal": before == after, "counted": counts, "pending_requests": waiting},
        "heads_before": heads_before, "heads_after": heads_after}
    if evidence:
        with open(os.path.join(evidence, "leave-before-after.json"), "w", encoding="utf-8") as fh:
            # equal: the state is written once
            json.dump(dict({"equal": before == after, "differences": diff, "platform_objects_added": sorted(new)},
                           **({"before_and_after": before} if before == after else {"before": before, "after": after})),
                      fh, indent=1, sort_keys=True)
            fh.write("\n")
    return state


# ---- the people (SCN-707 steps 2 and 3) -----------------------------------------------------

class Rooms:
    """The people and the rooms: every call as the person who acts."""

    def __init__(self, h, leave):
        self.h, self.leave = h, leave
        self.did, self.tokens, self.sessions, self.room = {}, {}, {}, {}
        ident = lambda m, p, b=None: h.http(m, "/api/v1/identity/" + p, b, h.admin_token)[:2]  # noqa: E731
        made = []
        for who, name, role in ROOMS_PEOPLE:
            st, p = ident("POST", "principals", {"kind": "human", "name": name, "role": role})
            st2, _ = ident("POST", "principals/%s/password" % p.get("did"), {"username": who, "password": PASSWORD})
            made.append((st, st2))
            self.did[who] = p.get("did")
        check("people: %d principals with a role of rooms only (%s; %s)" % (
            len(ROOMS_PEOPLE), ", ".join(w for w, _, r in ROOMS_PEOPLE if r == "rooms.user") + " rooms.user",
            ", ".join(w for w, _, r in ROOMS_PEOPLE if r == "rooms.admin") + " rooms.admin"), all(x == (200, 200) for x in made), made)
        roles = {}
        for e in BOTH:
            st, r = ident("POST", "principals/%s/roles" % leave.emp[e]["principal"], {"add": ["rooms.user"]})
            roles[e] = (r.get("principal") or {}).get("roles") if st == 200 else (st, r)
            self.did[e] = leave.emp[e]["principal"]
        hr = leave.info["hr_approver"]
        want = lambda e: ["leave.hr" if e == hr else "leave.employee", "rooms.user"]  # noqa: E731
        check("people: the administrator adds the role rooms.user to two employees of leave (%s): each now holds %s"
              % (", ".join("%s %s" % (e, leave.emp[e]["name"]) for e in BOTH), roles),
              all(roles[e] == want(e) for e in BOTH), roles)
        self.connect()

    def connect(self):
        h = self.h
        self.leave.connect()        # a change of roles closes the open protocol sessions
        for who, _, _ in ROOMS_PEOPLE:
            self.tokens[who] = h.sign_in(who, PASSWORD)
            self.sessions[who] = sp.Ubtp(h, self.tokens[who])
        for e in self.leave.emp:
            self.tokens[e], self.sessions[e] = self.leave.tokens[e], self.leave.sessions[e]

    def port(self, who, target, name, params=None, session=None):
        r = (session or self.sessions[who]).mutate({"port": {"target": target, "name": name, "params": params or {}}})
        return (r["body"].get("result"), None) if r["type"] == "result" else (None, r["body"])

    def book(self, who, room, day, lo, hi, title, session=None):
        return self.port(who, self.room[room], "book", {"title": title, "start": at(day, lo), "end": at(day, hi)}, session)

    def status(self, booking, who="chen"):
        return self.port(who, booking, "status")[0] or {}

    def approvals(self, who):
        st, box, _ = self.h.http("GET", UI + "inbox", token=self.tokens[who])
        return box.get("approvals", []) if st == 200 else [("error", st, box)]

    def approve(self, who, pc):
        return self.h.http("POST", "%s/%s/approve" % (PENDING, pc), {}, self.tokens[who])[:2]

    def navigation(self, who):
        st, v, _ = self.h.http("GET", UI + "navigation", token=self.tokens[who])
        return sorted(c.get("class") for c in v.get("classes", [])) if st == 200 else ["status %s" % st]

    def organisation(self):
        r, e = self.port("chen", ROOMS_POLICY, "add_room", {"name": "Cedar", "capacity": 2})
        check("rooms: a person with the role rooms.user does not add a room (IAM.DENIED)", e is not None and e.get("code") == "IAM.DENIED", (r, e))
        r, e = self.port("jonas", ROOMS_POLICY, "set_administrator", {"principal": self.did["jonas"]})
        errs = [e]
        for name, seats, extra in (("Atlas", 4, {}), ("Birch", 8, {}),
                                   ("Boardroom", 16, {"requires_approval": True, "manager": self.did["ines"]}),
                                   ("Cedar", 6, {"requires_approval": True, "manager": self.did[BOTH[0]]})):
            r, e = self.port("jonas", ROOMS_POLICY, "add_room", dict({"name": name, "capacity": seats}, **extra))
            self.room[name] = (r or {}).get("object_id")
            errs.append(e)
        check("rooms: Jonas Berg (rooms.admin) names himself the rooms administrator and adds Atlas (4), Birch (8), the "
              "Boardroom (16, requires approval, room manager Ines Moreau) and Cedar (6, requires approval, room manager "
              "%s — an employee of leave who holds rooms.user as well)" % self.leave.emp[BOTH[0]]["name"],
              all(x is None for x in errs) and all(self.room.values()), errs)


def at(day, hhmm):
    return "%sT%s:00.000000Z" % (day, hhmm)


def days(n):
    """The next `n` days from the day after tomorrow on (UTC): slots that start later than now."""
    d = datetime.datetime.now(datetime.timezone.utc).date() + datetime.timedelta(days=2)
    return [(d + datetime.timedelta(days=i)).isoformat() for i in range(n)]


# ---- the security table (SCN-707 step 2, VER-SCN-4530 step 2) -------------------------------

def refusal(kind, status, body):
    """How a request ended: "refused" (IAM.DENIED, IAM.NOT_FOUND), "empty" (a list without a
    row), or "ANSWERED" — it succeeded, or it was refused for a reason that shows the
    request passed the access check."""
    if kind == "ubtp":
        if body.get("type") == "error":
            return ("refused" if body["body"].get("code") in REFUSED else "ANSWERED"), body["body"].get("code")
        items = body["body"].get("items")
        return ("empty", "0 items") if items == [] else ("ANSWERED", "result")
    if status in (403, 404) and isinstance(body, dict) and body.get("code") in REFUSED:
        return "refused", body.get("code")
    if status == 200 and isinstance(body, dict):
        rows = body.get("rows", body.get("items"))
        if rows == []:
            return "empty", "0 rows"
        if rows is None and body.get("mode") == "create" and "data" not in {k for k, v in body.items() if v}:
            return "form", "the form of the class, no data"
    return "ANSWERED", "%s %s" % (status, (body.get("code") if isinstance(body, dict) else ""))


class Matrix:
    def __init__(self, h, state):
        self.h, self.state, self.rows = h, state, []

    def targets(self, buk):
        """An object of every class of the Buk that holds one: class -> (object identifier, slug)."""
        out = {}
        for cls, v in buk.classes.items():
            if v.get("kind") == "ledger":
                continue
            items = self.state.query({"query": {"from": cls, "limit": 5}})
            if isinstance(items, list) and items:
                out[cls] = (items[0]["object_id"], items[0].get("slug") or items[0]["object_id"])
        return out

    def add(self, actor, buk, cls, what, interface, kind, status, body, expect):
        outcome, code = refusal(kind, status, body)
        ok = outcome in expect
        self.rows.append({"principal": actor["who"], "roles": actor["roles"], "buk": buk.name, "class": cls, "request": what,
                          "interface": interface, "outcome": outcome, "answer": code, "expected": "/".join(expect), "ok": ok})
        return ok

    def across(self, actor, buk, targets):
        """Every request of one principal to everything of a Buk the principal holds no role of."""
        h, tok, ses = self.h, actor["token"], actor["session"]
        http = lambda m, p, b=None: h.http(m, p, b, tok)[:2]  # noqa: E731
        no = ("refused",)
        for cls, v in buk.classes.items():
            # the list of the class and a commit of an object of it
            if v.get("kind") == "ledger":
                # the entries of a ledger class are read with the ledger read, by nothing else
                r = ses.send("query", {"branch": "main", "ledger": {"class": cls, "ledger_key": {}}})
                self.add(actor, buk, cls, "ledger", "UBTP", "ubtp", 0, r, ("refused",))
                continue
            self.add(actor, buk, cls, "list", "REST", "rest", *http("GET", "/api/v1/acme/%s" % cls), ("refused", "empty"))
            # DEC-141 item 2 (finding X-2): the view of a class of which the caller may read and
            # create nothing is answered like that of a class that does not exist
            self.add(actor, buk, cls, "list", "UI view", "rest", *http("POST", UI + "view", {"class": cls, "mode": "list"}), no)
            r = ses.send("query", {"branch": "main", "query": {"from": cls, "limit": 100}})
            self.add(actor, buk, cls, "list", "UBTP", "ubtp", 0, r, ("refused", "empty"))
            r = ses.mutate({"commit": {"changes": [{"op": "create", "class": cls, "body": {}}], "message": "across"}})
            self.add(actor, buk, cls, "create", "UBTP commit", "ubtp", 0, r, no)
            self.add(actor, buk, cls, "create form", "UI view", "rest", *http("POST", UI + "view", {"class": cls, "mode": "create"}), no)
            if cls not in targets:
                continue
            oid, slug = targets[cls]
            r = ses.send("query", {"branch": "main", "read": "ubos://acme/%s/%s" % (cls, slug)})
            self.add(actor, buk, cls, "read", "UBTP", "ubtp", 0, r, no)
            self.add(actor, buk, cls, "read", "REST", "rest", *http("GET", "/api/v1/acme/%s/%s" % (cls, slug)), ("refused", "empty"))
            self.add(actor, buk, cls, "page", "UI view", "rest", *http("POST", UI + "view", {"object": oid}), no)
            self.add(actor, buk, cls, "history", "UI history", "rest", *http("GET", UI + "history?object=" + oid), no)
            r = ses.mutate({"commit": {"changes": [{"op": "update", "class": cls, "object_id": oid, "body": {}}], "message": "across"}})
            self.add(actor, buk, cls, "update", "UBTP commit", "ubtp", 0, r, no)
            for p in v.get("ports", []):
                name = "port " + p["name"]
                r = ses.mutate({"port": {"target": oid, "name": p["name"], "params": {}}})
                self.add(actor, buk, cls, name, "UBTP", "ubtp", 0, r, no)
                self.add(actor, buk, cls, name, "REST", "rest", *http("POST", "/api/v1/acme/%s/%s/%s" % (cls, slug, p["name"]), {}), no)
                self.add(actor, buk, cls, name, "UI execute", "rest", *http("POST", UI + "execute", {"object": oid, "port": p["name"], "params": {}}), no)
                self.add(actor, buk, cls, name, "UI form", "rest", *http("POST", UI + "port", {"object": oid, "port": p["name"]}), no)

    def seen(self, actor, buk, targets):
        """What the pages show the principal of the other Buk: navigation, inbox, open decisions."""
        st, nav, _ = self.h.http("GET", UI + "navigation", token=actor["token"])
        shown = [c.get("class") for c in nav.get("classes", [])] if st == 200 else ["status %s" % st]
        leak = sorted(set(shown) & set(buk.classes))
        self.rows.append({"principal": actor["who"], "roles": actor["roles"], "buk": buk.name, "class": "*", "request": "navigation",
                          "interface": "UI navigation", "outcome": "ANSWERED" if leak else "empty", "answer": ", ".join(leak) or "0 classes",
                          "expected": "empty", "ok": not leak})
        ids = {o for o, _ in targets.values()} | set(buk.shipped)
        st, box, _ = self.h.http("GET", UI + "inbox", token=actor["token"])
        st2, pend, _ = self.h.http("GET", PENDING + "?limit=1000", token=actor["token"])
        for name, text in (("inbox", json.dumps(box)), ("open decisions", json.dumps(pend))):
            hit = sorted(c for c in buk.classes if '"%s"' % c in text) + sorted(i for i in ids if i in text)
            self.rows.append({"principal": actor["who"], "roles": actor["roles"], "buk": buk.name, "class": "*", "request": name,
                              "interface": "UI inbox" if name == "inbox" else "REST pending", "outcome": "ANSWERED" if hit else "empty",
                              "answer": ", ".join(hit) or "nothing of the Buk", "expected": "empty", "ok": not hit})

    def workflows(self, actor, buk, inputs, own=False):
        """The start of a workflow of a Buk. The permission `workflow.start` is a permission
        of the branch, and the policy each Buk ships grants it without naming a workflow;
        the kernel limits the grant a Buk ships to the workflows of that Buk (DEC-141 item 1,
        finding X-1). Across the Buks (`own` false) the start is refused with IAM.DENIED and
        no instance exists; a principal of the Buk itself (`own`, the control) passes the
        permission: the start is accepted, or refused for another reason than access."""
        out = []
        for wf in buk.workflows:
            r = actor["session"].mutate({"start_workflow": {"definition": wf, "instance_id": str(uuid.uuid4()),
                                                            "input": inputs.get(wf, {})}})
            started = r["type"] == "result"
            res = r["body"].get("result", {}) if started else {}
            code = None if started else r["body"].get("code")
            if own:
                ok, outcome = started or code not in REFUSED, "permitted (%s)" % (res.get("status") if started else code)
            else:
                ok, outcome = code == "IAM.DENIED", "STARTED (%s)" % res.get("status") if started else "refused"
            out.append({"principal": actor["who"], "roles": actor["roles"], "buk": buk.name, "class": "WorkflowDefinition",
                        "request": "start_workflow %s" % wf, "interface": "UBTP", "outcome": outcome,
                        "answer": json.dumps(res.get("error") or res.get("failure") or code),
                        "expected": "permitted" if own else "refused", "ok": ok,
                        "finding": "X-1" if started and not own else None})
        if not own:
            self.rows += out
        return out


def matrix(h, state, leave, rooms, lbuk, rbuk, evidence):
    m = Matrix(h, state)
    targets = {"leave": m.targets(lbuk), "rooms": m.targets(rbuk)}
    hr = leave.info["hr_approver"]
    actor = lambda who, roles: {"who": who, "roles": roles, "token": rooms.tokens[who], "session": rooms.sessions[who]}  # noqa: E731
    only_rooms = [actor(w, [r]) for w, _, r in ROOMS_PEOPLE if w in ("chen", "ines", "jonas")]
    employee = next(e for e in sorted(leave.emp) if e not in BOTH and e != hr and leave.emp[e]["approvers"]
                    and leave.emp[e]["approvers"][0] not in BOTH + [hr])
    manager = leave.emp[employee]["approvers"][0]
    only_leave = [actor(employee, ["leave.employee"]), actor(manager, ["leave.employee"]), actor(hr, ["leave.hr"])]
    both = [actor(e, ["leave.hr" if e == hr else "leave.employee", "rooms.user"]) for e in BOTH]
    lstate = lambda: (state.objects(list(lbuk.classes) + sorted(set(lbuk.shipped.values()) - set(lbuk.classes))),  # noqa: E731
                      state.objects(list(rbuk.classes)))
    before = lstate()
    for a in only_rooms:
        m.across(a, lbuk, targets["leave"])
        m.seen(a, lbuk, targets["leave"])
    for a in only_leave:
        m.across(a, rbuk, targets["rooms"])
        m.seen(a, rbuk, targets["rooms"])
    rows = list(m.rows)
    bad = [r for r in rows if not r["ok"]]
    forms = [r for r in rows if r["outcome"] == "form"]
    layouts = [r for r in rows if r["outcome"] == "empty" and r["interface"] == "UI view"]
    for r in forms + layouts:
        r["finding"] = "X-2"
    class_views = [r for r in rows if r["interface"] == "UI view" and r["request"] in ("list", "create form")]
    ports = len([r for r in rows if r["request"].startswith("port ")])
    classes_without = {b.name: sorted(c for c, v in b.classes.items() if c not in targets[b.name] and v.get("kind") != "ledger")
                       for b in (lbuk, rbuk)}
    check("matrix: %d requests across the Buks — 3 principals of rooms only (rooms.user, a room manager, rooms.admin) "
          "to the %d classes and %d ports of leave, 3 principals of leave only (an employee, a manager, leave.hr) to "
          "the %d classes and %d ports of rooms; every port over UBTP, REST and the two routes of the generated user "
          "interface (%d port requests); lists, pages, histories, commits, the ledger, the navigation, the inbox and "
          "the open decisions — 0 read or change anything of the other Buk: %d are refused (IAM.DENIED, IAM.NOT_FOUND), "
          "%d lists and reads answer no row"
          % (len(rows), len(lbuk.classes), len(lbuk.ports), len(rbuk.classes), len(rbuk.ports), ports,
             len([r for r in rows if r["outcome"] == "refused"]), len([r for r in rows if r["outcome"] == "empty"])),
          not bad and len(rows) > 300 and ports == 4 * 3 * (
              len([p for p in lbuk.ports if p[0] in targets["leave"]]) + len([p for p in rbuk.ports if p[0] in targets["rooms"]])),
          bad[:8])
    check("matrix: every class with a port holds an object the requests were sent to (classes without an object: %s)"
          % json.dumps(classes_without),
          all(c in targets[b.name] for b in (lbuk, rbuk) for c, _, _ in b.ports), classes_without)
    check("matrix, X-2 closed (DEC-141 item 2): the routes of the generated user interface answer the definition of a "
          "class of the other Buk to nobody — the list and the create form of each of its classes are answered "
          "IAM.NOT_FOUND, like a class that does not exist (%d requests, %d with columns or a form)"
          % (len(class_views), len(layouts) + len(forms)),
          class_views and not forms and not layouts and all(r["outcome"] == "refused" and r["answer"] == "IAM.NOT_FOUND" for r in class_views),
          [r for r in class_views if r["outcome"] != "refused"][:6])
    # the controls: the same calls, by principals who hold a role of the Buk
    day = days(1)[0]
    controls = []

    def control(a, buk, cls, port, target, params, interface):
        if interface == "UBTP":
            r = a["session"].mutate({"port": {"target": target[0], "name": port, "params": params}})
            ok = r["type"] == "result"
            answer = "result" if ok else r["body"].get("code")
        elif interface == "REST":
            st, r, _ = h.http("POST", "/api/v1/acme/%s/%s/%s" % (cls, target[1], port), params, a["token"])
            ok, answer = st == 200, st
        else:
            st, r, _ = h.http("POST", UI + "execute", {"object": target[0], "port": port, "params": params}, a["token"])
            ok, answer = st == 200, st
        controls.append({"principal": a["who"], "roles": a["roles"], "buk": buk.name, "class": cls, "request": "port " + port,
                         "interface": interface, "outcome": "succeeded" if ok else "REFUSED", "answer": answer,
                         "expected": "succeeded", "ok": ok})

    cal = {"from_day": day, "to_day": day}
    own = lambda e: (leave.emp[e]["object_id"], e.lower())  # noqa: E731
    policy = targets["rooms"]["RoomsPolicy"]
    for a in only_rooms + both:
        for interface in ("UBTP", "REST", "UI execute"):
            control(a, rbuk, "RoomsPolicy", "calendar", policy, cal, interface)
            control(a, rbuk, "RoomsPolicy", "my_bookings", policy, {}, interface)
            control(a, rbuk, "Room", "calendar", (rooms.room["Atlas"], rooms.room["Atlas"]), cal, interface)
    for a in only_leave + both:
        for interface in ("UBTP", "REST", "UI execute"):
            control(a, lbuk, "Employee", "balance", own(a["who"]), {"leave_type": "annual"}, interface)
            control(a, lbuk, "Employee", "approvers", own(a["who"]), {}, interface)
    for a in both:
        for b in (lbuk, rbuk):
            for cls in ("Employee", "LeaveType") if b is lbuk else ("Room", "Booking"):
                st, v, _ = h.http("POST", UI + "view", {"class": cls, "mode": "list"}, a["token"])
                n = len(v.get("rows", v.get("items", []))) if st == 200 and isinstance(v, dict) else -1
                controls.append({"principal": a["who"], "roles": a["roles"], "buk": b.name, "class": cls, "request": "list",
                                 "interface": "UI view", "outcome": "succeeded" if n > 0 else "EMPTY", "answer": "%d rows" % n,
                                 "expected": "succeeded", "ok": n > 0})
        nav = rooms.navigation(a["who"])
        ok = {"Room", "Booking"} <= set(nav) and {"Employee", "LeaveRequest"} <= set(nav)
        controls.append({"principal": a["who"], "roles": a["roles"], "buk": "leave, rooms", "class": "*", "request": "navigation",
                         "interface": "UI navigation", "outcome": "succeeded" if ok else "MISSING", "answer": ", ".join(nav),
                         "expected": "succeeded", "ok": ok})
    bad_c = [r for r in controls if not r["ok"]]
    n_both = len([r for r in controls if len(r["roles"]) == 2])
    check("matrix, the controls: the same kind of calls by principals who hold a role of the Buk succeed over every "
          "interface — %d calls by the people of one Buk to their own Buk, and %d requests of the two principals with "
          "roles of both to BOTH Buks (query ports over UBTP, REST and the user interface, the lists, the navigation)"
          % (len(controls) - n_both, n_both), not bad_c and n_both >= 40, bad_c[:6])
    # the start of a workflow of the other Buk (finding X-1), with real objects as the input
    booking = next((o for c, (o, _) in targets["rooms"].items() if c == "Booking"), None)
    decision = next((o for c, (o, _) in targets["rooms"].items() if c == "BookingDecision"), None)
    request = next((o for c, (o, _) in targets["leave"].items() if c == "LeaveRequest"), None)
    inputs = {w: {"booking": booking, "decision": decision, "start": at(day, "10:00"), "open": True, "request": request,
                  "due_on": day, "step": next((o for c, (o, _) in targets["leave"].items() if c == "LeaveStep"), None)}
              for w in lbuk.workflows + rbuk.workflows}
    started = []
    for a in only_rooms:
        started += m.workflows(a, lbuk, inputs)
    for a in only_leave:
        started += m.workflows(a, rbuk, inputs)
    after = lstate()
    ran = [r for r in started if not r["ok"]]
    check("matrix: nothing changed by the %d requests and the %d workflow starts — every object of leave and of rooms "
          "has the version it had before the table" % (len(rows), len(started)), before == after,
          {k: (before[i].get(k), after[i].get(k)) for i in (0, 1) for k in set(before[i]) | set(after[i]) if before[i].get(k) != after[i].get(k)})
    check("matrix, X-1 closed (DEC-141 item 1): the start of a workflow of the other Buk is %s — `workflow.start` is "
          "a permission of the branch, and the kernel limits the grant a Buk ships to the workflows of that Buk: %d "
          "starts by the 3 principals of each Buk to the %d definitions of the other, each answered IAM.DENIED"
          % ("ACCEPTED for %d of %d starts" % (len(ran), len(started)) if ran else "refused for all %d starts" % len(started),
             len(started), len(lbuk.workflows) + len(rbuk.workflows)),
          started and not ran and before == after, ran or started[:2])
    # the control: a principal of the Buk passes the permission for the workflows of its own
    # Buk (the instance has no variables: it ends or fails at its first step, or the start
    # is refused for its variables — not for access)
    own = m.workflows(only_leave[0], lbuk, {}, own=True) + m.workflows(only_rooms[0], rbuk, {}, own=True)
    after_own = lstate()
    check("matrix, the control of X-1: a principal of a Buk is permitted the start of the workflows of its own Buk "
          "(%d definitions: %s); no object of either Buk changed" % (len(own), ", ".join(r["outcome"] for r in own)),
          own and all(r["ok"] for r in own) and after_own == before, own)
    controls += own
    table = rows + controls[:-len(own)] + started + own
    REPORT["security_table"] = {
        "requests_across": len(rows), "refused": len([r for r in rows if r["outcome"] == "refused"]),
        "empty_lists": len([r for r in rows if r["outcome"] == "empty"]), "read_or_changed_across": len(bad),
        "class_definitions_answered": {"finding": "X-2" if forms or layouts else None, "empty_lists_with_columns": len(layouts),
                                       "empty_create_forms": len(forms)},
        "port_requests": ports, "controls": len(controls), "controls_failed": len(bad_c),
        "principals": {"rooms only": [a["who"] + " " + a["roles"][0] for a in only_rooms],
                       "leave only": [a["who"] + " " + a["roles"][0] for a in only_leave],
                       "both": [a["who"] + " " + "+".join(a["roles"]) for a in both]},
        "classes_without_an_object": classes_without,
        "workflow_starts_across": {"starts": len(started), "accepted": len(ran), "finding": "X-1" if ran else None,
                                   "statuses": [r["outcome"] for r in started],
                                   "own_starts_permitted": [r["outcome"] for r in own]},
        "nothing_changed": before == after}
    if evidence:
        with open(os.path.join(evidence, "security-table.json"), "w", encoding="utf-8") as fh:
            # one request a line: principal, roles, Buk, class, request, interface, outcome, answer, expected, finding
            columns = ["principal", "roles", "buk", "class", "request", "interface", "outcome", "answer", "expected", "finding"]
            fh.write('{"summary": %s,\n "columns": %s,\n "rows": [\n' % (json.dumps(REPORT["security_table"]), json.dumps(columns)))
            fh.write(",\n".join("  " + json.dumps(["+".join(r[c]) if c == "roles" else r.get(c) for c in columns]) for r in table))
            fh.write("\n ]}\n")
    return targets


# ---- in use at the same time (SCN-707 step 4; MET-OPS-024) ----------------------------------

def rooms_scenario(rooms, d1, d2, d3, numbers):
    """SCN-701 … SCN-704 and SCN-706 with the people and the rooms of the scenarios, on the
    next days: what does not need a clock."""
    name_of = lambda e: (((e or {}).get("details") or {}).get("message") or "").split(":")[0]  # noqa: E731
    cal, e = rooms.port("chen", ROOMS_POLICY, "calendar", {"from_day": d1, "to_day": d1})
    b, e2 = rooms.book("chen", "Atlas", d1, "10:00", "11:00", "Design review")
    b701 = (b or {}).get("booking")
    cal2, _ = rooms.port("chen", ROOMS_POLICY, "calendar", {"from_day": d1, "to_day": d1})
    boxes = {w: rooms.approvals(w) for w, _, _ in ROOMS_PEOPLE}
    check("rooms SCN-701: the calendar of %s is empty; Chen Wei books Atlas 10:00-11:00 — confirmed at once, nobody's "
          "inbox shows it; the calendar shows it with its requester" % d1,
          cal == [] and e is None and e2 is None and b["state"] == "confirmed" and len(cal2) == 1
          and cal2[0]["requester"] == rooms.did["chen"] and all(v == [] for v in boxes.values()), (cal, e, b, e2, cal2, boxes))
    _, e = rooms.book("chen", "Atlas", d1, "10:05", "11:00", "X")
    check("rooms SCN-701 A1: 10:05-11:00 is refused with invalid_slot", name_of(e) == "invalid_slot", e)
    _, e = rooms.book("dana", "Atlas", d1, "10:30", "11:30", "Planning")
    b2, e2 = rooms.book("dana", "Atlas", d1, "11:00", "12:00", "Planning")
    g, e3 = rooms.book("grace", "Birch", d1, "10:00", "11:00", "Interviews")
    check("rooms SCN-702: Dana Okafor's 10:30-11:30 of Atlas is refused with room_occupied stating 10:00 to 11:00; "
          "11:00-12:00 and Birch 10:00-11:00 are confirmed",
          name_of(e) == "room_occupied" and e["details"].get("slots") == [{"start": at(d1, "10:00"), "end": at(d1, "11:00")}]
          and e2 is None and e3 is None and b2["state"] == "confirmed" and g["state"] == "confirmed", (e, b2, e2, g, e3))
    # SCN-702 A2: the same free slot at the same moment
    racers = 8
    sessions = [sp.Ubtp(rooms.h, rooms.tokens[("chen", "grace")[i % 2]]) for i in range(racers)]
    out, gate = [None] * racers, threading.Barrier(racers)

    def one(i):
        gate.wait()
        out[i] = rooms.book(None, "Atlas", d3, "14:00", "15:00", "Race %d" % i, session=sessions[i])

    threads = [threading.Thread(target=one, args=(i,)) for i in range(racers)]
    [t.start() for t in threads]
    [t.join() for t in threads]
    accepted = sum(1 for _, e in out if e is None)
    numbers["race"] = {"submissions": racers, "accepted": accepted, "refused": sorted({name_of(e) for _, e in out if e is not None})}
    check("rooms SCN-702 A2: %d submissions of Atlas 14:00-15:00 at the same moment, each on a session of its own — "
          "exactly one is confirmed, the others are refused with room_occupied" % racers,
          accepted == 1 and numbers["race"]["refused"] == ["room_occupied"], out)
    b, e = rooms.book("grace", "Boardroom", d2, "13:00", "15:00", "Offsite")
    b703 = (b or {}).get("booking")
    boxes = {w: rooms.approvals(w) for w, _, _ in ROOMS_PEOPLE}
    mine = [i for i in boxes["ines"] if b703 and b703 in json.dumps(i)]
    pc = mine[0].get("pending_change_id") if len(mine) == 1 else None
    _, e2 = rooms.book("dana", "Boardroom", d2, "14:00", "16:00", "Workshop")
    st, v = rooms.approve("grace", pc)
    st2, v2 = rooms.approve("chen", pc)
    st3, v3 = rooms.approve("ines", pc)
    s = rooms.status(b703)
    check("rooms SCN-703: Grace Kim books the Boardroom 13:00-15:00 — pending, in the inbox of Ines Moreau only; Dana "
          "Okafor's 14:00-16:00 is refused with room_occupied; Grace Kim and Chen Wei do not decide (IAM.DENIED); Ines "
          "Moreau approves and the booking is confirmed",
          e is None and b["state"] == "pending" and b["decider"] == rooms.did["ines"] and len(mine) == 1
          and all(not [i for i in v_ if b703 in json.dumps(i)] for w, v_ in boxes.items() if w != "ines")
          and name_of(e2) == "room_occupied" and st == 403 and st2 == 403 and st3 == 200 and v3.get("state") == "applied"
          and s.get("state") == "confirmed", (b, e, boxes, e2, st, v, st2, v2, st3, v3, s))
    r, _ = rooms.book("dana", "Boardroom", d3, "10:00", "11:00", "Workshop")
    x, e = rooms.port("ines", (r or {}).get("booking"), "reject", {"reason": "Board meeting"})
    s = rooms.status((r or {}).get("booking"))
    check("rooms SCN-703 A1: Ines Moreau rejects with the reason Board meeting — rejected with the reason and who decided",
          x == "rejected" and s.get("state") == "rejected" and s["fields"].get("reason") == "Board meeting"
          and s["fields"].get("decided_by") == rooms.did["ines"], (x, e, s))
    x, e = rooms.port("chen", b701, "cancel")
    g2, e2 = rooms.book("grace", "Atlas", d1, "10:00", "11:00", "Interviews")
    _, e3 = rooms.port("dana", (g2 or {}).get("booking"), "cancel")
    x4, e4 = rooms.port("ines", b703, "cancel", {"reason": "Room closed for repair"})
    m, e5 = rooms.port("dana", (b2 or {}).get("booking"), "move", {"start": at(d1, "12:00"), "end": at(d1, "13:00")})
    check("rooms SCN-704: Chen Wei cancels his booking and Grace Kim books the freed slot; Dana Okafor cancelling "
          "Grace Kim's booking is refused (not_allowed); Ines Moreau cancels the booking of the Boardroom with a reason; "
          "Dana Okafor moves her booking to 12:00-13:00",
          x == "cancelled" and e2 is None and g2["state"] == "confirmed" and name_of(e3) == "not_allowed"
          and x4 == "cancelled" and e5 is None and m["start"] == at(d1, "12:00"), (x, e, g2, e2, e3, x4, e4, m, e5))
    cal, _ = rooms.port("dana", ROOMS_POLICY, "calendar", {"from_day": d1, "to_day": d1})
    rows = [(c["start"][11:16], c["room"], c["title"], c["state"]) for c in cal or []]
    mine, _ = rooms.port("dana", ROOMS_POLICY, "my_bookings")
    st, hist, _ = rooms.h.http("GET", UI + "history?object=" + b703, token=rooms.tokens["grace"])
    steps = [(x.get("state") or {}).get("to") for x in (hist.get("items", []) if st == 200 else [])]
    numbers["calendar"] = rows
    check("rooms SCN-706: the calendar of %s for all rooms lists the bookings that hold a slot in the order of start, "
          "then room name; Dana Okafor's own bookings show every state; the history of the booking of the Boardroom "
          "shows submitted, confirmed, cancelled" % d1,
          rows == [("10:00", "Atlas", "Interviews", "confirmed"), ("10:00", "Birch", "Interviews", "confirmed"),
                   ("12:00", "Atlas", "Planning", "confirmed")]
          and sorted(c["state"] for c in mine or []) == ["confirmed", "rejected"] and steps == ["pending", "confirmed", "cancelled"],
          (rows, mine, steps))


def leave_requests(leave):
    """The requests of the sample that were pending when rooms arrived, and the balances."""
    for rid in ("R004", "R005", "R006"):
        leave.decide(rid)
    leave.balances("2027-01")


def in_use(h, leave, rooms, lbuk, rbuk, state):
    d1, d2, d3 = days(3)
    numbers, errors = {"days": [d1, d2, d3]}, []

    def guarded(fn, *args):
        try:
            fn(*args)
        except BaseException as e:  # noqa: BLE001 — a thread reports, the run goes on
            import traceback
            errors.append("%s: %s\n%s" % (type(e).__name__, e, traceback.format_exc()))

    t0 = time.time()
    threads = [threading.Thread(target=guarded, args=(rooms_scenario, rooms, d1, d2, d3, numbers)),
               threading.Thread(target=guarded, args=(leave_requests, leave))]
    [t.start() for t in threads]
    [t.join() for t in threads]
    check("use: the rooms scenario and the pending leave requests of the sample ran at the same time, each on a thread "
          "of its own (%.1f s)" % (time.time() - t0), not errors, errors)
    # the people with roles of both (SCN-707 step 3): R007 of the sample and a booking of Cedar
    head, requester = BOTH
    leave.submit("R007")
    step = leave.read("R007").get("body", {}).get("step")
    b, e = rooms.book("chen", "Cedar", d2, "09:00", "10:00", "Quarter review")
    box = rooms.approvals(head)
    kinds = sorted(q.get("class") or "?" for i in box for q in (i.get("subjects") or i.get("requirements") or []))
    text = json.dumps(box)
    nav = rooms.navigation(head)
    numbers["inbox_of_both"] = {"items": len(box), "subjects": kinds}
    check("use, SCN-707 step 3: %s (leave.employee and rooms.user) is the approver of the leave request R007 and the "
          "room manager of Cedar — her ONE inbox shows the leave approval and the room decision together (2 items), and "
          "her navigation shows the classes of both packages" % leave.emp[head]["name"],
          e is None and b["state"] == "pending" and b["decider"] == rooms.did[head] and len(box) == 2 and step and step in text
          and b["booking"] in text and {"Room", "Booking", "LeaveRequest", "Employee"} <= set(nav), (b, e, box, nav))
    pc = next((i.get("pending_change_id") for i in box if b and b["booking"] in json.dumps(i)), None)
    st, v = rooms.approve(head, pc)
    check("use: she approves the booking from the open decisions — confirmed", st == 200 and v.get("state") == "applied"
          and rooms.status(b["booking"]).get("state") == "confirmed", (st, v))
    leave.decide("R007")
    leave.balances("2027-02")
    # the requester of R009 holds both roles: a booking of his own, then the request, rejected by HR
    g, e = rooms.book(requester, "Birch", d2, "15:00", "16:00", "Onboarding")
    mine, e2 = rooms.port(requester, ROOMS_POLICY, "my_bookings")
    check("use: %s (leave.employee and rooms.user) books Birch 15:00-16:00 — confirmed, and lists the own bookings"
          % leave.emp[requester]["name"], e is None and g["state"] == "confirmed" and e2 is None and len(mine) == 1, (g, e, mine, e2))
    leave.submit("R009")
    leave.decide("R009")
    leave.balances("2027-02")
    # the end: the invariants of rooms, and what the comparison of leave covered
    cal, _ = rooms.port("chen", ROOMS_POLICY, "calendar", {"from_day": d1, "to_day": d3})
    cal = cal or []
    pairs = [1 for x in cal for y in cal if x["booking"] != y["booking"] and x["room"] == y["room"]
             and x["start"] < y["end"] and y["start"] < x["end"]]
    waiting = [x for x in cal if x["state"] == "pending"]
    st, pend, _ = h.http("GET", PENDING + "?limit=1000", token=h.admin_token)
    decisions = set(state.objects(["BookingDecision"]))
    open_ = [c for c in (pend.get("items", []) if st == 200 else []) if c.get("state") == "pending"
             and any("BookingDecision/%s" % q.get("object_id") in decisions for q in c.get("requirements", []))]
    numbers["end"] = {"holding": len(cal), "pending": len(waiting), "open_decisions_of_bookings": len(open_)}
    check("use: at the end no two bookings of one room that hold a slot overlap (%d bookings), and every pending "
          "booking has exactly one open decision (%d)" % (len(cal), len(waiting)), not pairs and len(open_) == len(waiting),
          (pairs, waiting, open_))
    exp = {rid: leave.expected[rid]["status"] for rid in ("R001", "R002", "R003", "R004", "R005", "R006", "R007", "R009")}
    got = {rid: (leave.read(rid).get("state") if rid in leave.stored else "refused") for rid in exp}
    failed = [c for c in CHECKS if c["check"].startswith("leave:") and not c["ok"]]
    balance_checks = [c for c in CHECKS if "balances equal the column" in c["check"]]
    numbers["leave"] = {"requests": got, "balance_comparisons": len(balance_checks), "balance_rows_each": len(leave.balances_expected)}
    check("use, MET-OPS-024 on the production Server: 0 results of leave differ from the expected results with rooms "
          "installed and in use — the outcome of the %d requests of the sample that ran (%s) and %d comparisons of the "
          "%d balances with expected-balances.csv" % (len(exp), ", ".join(sorted(exp)), len(balance_checks), len(leave.balances_expected)),
          got == exp and not failed and len(balance_checks) >= 3 and all(c["ok"] for c in balance_checks), (got, exp, failed[:3]))
    REPORT["in_use"] = numbers


# ---- the browser on the production deployment -----------------------------------------------

def node_modules(a):
    modules = a.node_path or os.environ.get("NODE_PATH") or "/opt/node-tools/node_modules"
    return modules if shutil.which("node") and os.path.exists(os.path.join(modules, "playwright")) else None


def browser(h, leave, rooms, a, evidence):
    modules = node_modules(a)
    if not os.path.exists(h.web) or not modules:
        check("browser: the built web client (clients/web/dist) and Node.js with Playwright are there", False,
              "web client: %s; node modules: %s" % (os.path.exists(h.web), modules))
        return
    d = days(8)[4:]          # days of their own: the API scenario used the first three
    info = dict(leave.info, backend="production", ignore_https_errors=True, days=d,
                rooms={"people": [{"id": w, "name": n, "username": w, "password": PASSWORD, "role": r, "principal": rooms.did[w]}
                                  for w, n, r in ROOMS_PEOPLE], "rooms": rooms.room},
                both=[{"id": e, "roles": ["leave.employee", "rooms.user"]} for e in BOTH])
    # the walk of leave: an employee who is not one of the sample requests of this run,
    # two business days of the year of the run
    first, last = leave.period("2027-04-12", 2)
    info["leave_days"] = {"first": first.isoformat(), "last": last.isoformat()}
    path, out = os.path.join(h.work, "web-info.json"), os.path.join(h.work, "web-out.json")
    with open(path, "w", encoding="utf-8") as fh:
        json.dump(info, fh)
    shots = a.shots or os.path.join(h.work, "shots")
    r = subprocess.run(["node", os.path.join(HERE, "web.mjs"), path, out, shots], capture_output=True, text=True,
                       env=dict(os.environ, NODE_PATH=modules), timeout=1800)
    j = json.load(open(out)) if os.path.exists(out) else {}
    found = j.get("checks", [])
    if not found:
        check("browser: web.mjs ran", False, r.stdout[-2500:] + r.stderr[-2500:])
    for c in found:
        check("browser %s: %s" % (c["scenario"], c["check"]), c["ok"], c.get("detail"))
    # the refusal of a guard (not_allowed, SCN-704) is answered 409: the scenario asks for it
    asked = [p for p in j.get("problems") or [] if "409" in p]
    problems = [p for p in j.get("problems") or [] if p not in asked]
    check("browser: no console error and no page error nobody expected (the refusal SCN-704 asks for is answered "
          "409: %d console line)" % len(asked), found and "problems" in j and problems == [] and len(asked) <= 1, j.get("problems"))
    scenarios = sorted({c["scenario"] for c in found})
    REPORT["browser"] = {"deployment": "production preset, TLS", "checks": len(found), "passed": len([c for c in found if c["ok"]]),
                         "scenarios": scenarios, "views": j.get("views"), "problems": problems, "refusals_asked_for": asked,
                         "people_signed_in": j.get("people")}


# ---- the dev-preset parts on the same cluster -----------------------------------------------

def database(h, name):
    h.psql("CREATE DATABASE %s" % name)
    return "host=%s port=%d user=postgres dbname=%s" % (h.sock, h.pg_port, name)


def demos(h, a, evidence):
    out = os.path.join(evidence or h.work, "demos-together.json")
    r = subprocess.run([sys.executable, os.path.join(HERE, "together.py"), "--database", database(h, "ph4_4_demos"),
                        "--binary", h.bin, "--report", out, "--work", os.path.join(h.work, "demos")],
                       capture_output=True, text=True, timeout=5400)
    j = json.load(open(out)) if os.path.exists(out) else {}
    lv, rm = j.get("leave", {}), j.get("rooms", {})
    cmp_ = lambda d: ", ".join("%s %s/%s" % (k, v.get("matched"), v.get("rows")) for k, v in d.get("comparison", {}).items())  # noqa: E731
    check("demos, MET-OPS-024: the leave demonstration of the year 2027 with rooms installed and in use on the SAME "
          "Server (installed binary, PostgreSQL, dev preset for its clock) — %s of %s checks, %s: 0 results differ"
          % (lv.get("passed"), lv.get("checks"), cmp_(lv)),
          r.returncode == 0 and lv.get("failed") == 0 and lv.get("checks", 0) > 90 and len(lv.get("comparison", {})) == 3
          and all(v.get("matched") == v.get("rows") for v in lv["comparison"].values()), r.stdout[-3000:] + r.stderr[-1500:])
    check("demos: the rooms demonstration of the sample week, replayed inside that year on the same Server, day by day "
          "between the days of leave — %s of %s checks, %s" % (rm.get("passed"), rm.get("checks"), cmp_(rm)),
          r.returncode == 0 and rm.get("failed") == 0 and rm.get("checks", 0) > 90 and len(rm.get("comparison", {})) == 3
          and all(v.get("matched") == v.get("rows") for v in rm["comparison"].values()), r.stdout[-3000:])
    for c in j.get("together", []):
        check("demos: " + c["check"], c["ok"], c.get("detail"))
    REPORT["demos_together"] = {k: j.get(k) for k in ("backend", "seconds", "interleaving", "numbers")}
    REPORT["demos_together"].update(leave={k: lv.get(k) for k in ("checks", "passed", "failed", "comparison")},
                                    rooms={k: rm.get(k) for k in ("checks", "passed", "failed", "comparison")})


def suite(h, a, evidence):
    modules = node_modules(a)
    if not os.path.exists(h.web) or not modules:
        check("suite: the built web client and Node.js with Playwright are there", False, (h.web, modules))
        return
    out = os.path.join(evidence or h.work, "browser-suite-beside-rooms.json")
    r = subprocess.run([sys.executable, os.path.join(HERE, "together.py"), "--browser-suite", "--database", database(h, "ph4_4_suite"),
                        "--binary", h.bin, "--web", h.web, "--report", out, "--work", os.path.join(h.work, "suite")],
                       capture_output=True, text=True, timeout=5400, env=dict(os.environ, NODE_PATH=modules))
    j = json.load(open(out)) if os.path.exists(out) else {}
    checks = j.get("checks", [])
    passed = len([c for c in checks if c.get("ok")])
    check("suite: SCN-601 … SCN-608 of leave through the browser on Servers that have rooms 1.0 installed and in use "
          "beside it (installed binary, PostgreSQL, dev preset): %d of %d checks; %s"
          % (passed, len(checks), ", ".join("%s %s" % (k, v.get("result")) for k, v in j.get("summary", {}).items())),
          r.returncode == 0 and checks and passed == len(checks), r.stdout[-3000:] + r.stderr[-1500:])
    servers = j.get("rooms", {}).get("servers", {})
    check("suite: after the scenarios of leave rooms is installed and works on both Servers — the confirmed booking is "
          "in the calendar, a new booking is confirmed, and the booking that waited for its room manager is %s (the "
          "scenarios of leave moved the clock past its slot on one Server: the schedule of rooms expired it there)"
          % " and ".join("%s on %s" % (v.get("the_booking_that_waited"), k) for k, v in sorted(servers.items())),
          j.get("rooms", {}).get("installed") is True and len(servers) == 2, j.get("rooms"))
    REPORT["browser_suite_beside_rooms"] = {"preset": "dev", "checks": len(checks), "passed": passed, "summary": j.get("summary"),
                                            "rooms": j.get("rooms")}


# ---- the scan (MET-BIZ-008; SCN-707 A3) -----------------------------------------------------

def scan(evidence, work):
    out = os.path.join(evidence or work, "package-scan.json")
    tool = os.path.join(ROOT, "verify", "tools", "package_scan.py")
    r = subprocess.run([sys.executable, tool, "--check", "--json", out], capture_output=True, text=True)
    j = json.load(open(out)) if os.path.exists(out) else {}
    s = j.get("scopes", {})
    line = lambda k: "%s %d files, %d lines, %d findings" % (k, s[k]["files"], s[k]["lines"], s[k]["findings"]) if k in s else k  # noqa: E731
    check("scan, MET-BIZ-008: %d names the two Buks declare (packages, classes, permissions, roles, assets, slugs, "
          "object identifiers, compound member names) searched in the Web client, the node and the kernel — %s; %s; %s: "
          "0 lines name a package" % (j.get("names_searched", 0), line("web"), line("node"), line("kernel")),
          r.returncode == 0 and j.get("pass") is True and j.get("names_searched", 0) > 100
          and all(s.get(k, {}).get("findings") == 0 and s.get(k, {}).get("files", 0) > 10 for k in ("web", "node", "kernel")),
          r.stdout[-2000:] + r.stderr[-500:])
    # the scan finds a name when there is one: the same rules on lines that name the packages
    pkg = load("package_scan", "verify", "tools", "package_scan.py")
    names = pkg.buks()
    pats = pkg.patterns(names)
    planted = ['let role = "leave.employee";', "if class == \"Booking\" { }", "// the leave demonstration", "fn rooms_calendar() {}",
               'const POLICY: &str = "b00c0000-0000-4000-8000-000000000002";', "row.first_day", "<LeaveRequest />"]
    clean = ["// a failure leaves the target as it was", "the oldest live sessions make room", "let status = open(title);"]
    hit = lambda line: any(rx.search(line) and pkg.explain(name, line, "x.rs") is None for _, _, name, rx in pats)  # noqa: E731
    check("scan: the rules find a name where there is one (%d planted lines found) and not the ordinary words (%d "
          "lines clean)" % (len(planted), len(clean)), all(hit(x) for x in planted) and not any(hit(x) for x in clean),
          ([x for x in planted if not hit(x)], [x for x in clean if hit(x)]))
    REPORT["scan"] = {"names_searched": j.get("names_searched"), "scopes": {k: {x: v.get(x) for x in ("paths", "files", "lines", "hits", "explained", "findings")}
                                                                             for k, v in s.items()}}


# ---- main ------------------------------------------------------------------------------------

def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--binary", help="the Server under test (default: built from the sources)")
    ap.add_argument("--forge", help="forge, for the archives of the Buks (default: built from the sources)")
    ap.add_argument("--work")
    ap.add_argument("--report")
    ap.add_argument("--evidence", help="write the tables and the reports of the parts here")
    ap.add_argument("--pg-bin")
    ap.add_argument("--web", default=os.path.join(ROOT, "clients", "web", "dist"))
    ap.add_argument("--node-path")
    ap.add_argument("--shots", help="keep the screenshots of the browser part here (default: in the work directory)")
    ap.add_argument("--skip", default="", help="comma-separated parts to leave out: browser, drill, demos, suite")
    ap.add_argument("--keep", action="store_true", help="keep the work directory")
    ap.add_argument("--hold", help="after the browser part keep the host serving while this file exists (to work on web.mjs)")
    a = ap.parse_args()
    skip = {s for s in a.skip.split(",") if s}
    a.work = a.work or ("/var/tmp/ubos-ph4-4-%d" % os.getpid() if ph36.IS_ROOT else os.path.join(os.getcwd(), "ubos-ops-ph4-4-%d" % os.getpid()))
    if os.path.exists(a.work):
        sys.exit("%s exists" % a.work)
    os.makedirs(a.work)
    if a.evidence:
        a.evidence = os.path.abspath(a.evidence)
        os.makedirs(a.evidence, exist_ok=True)
    started = time.time()
    h = ph36.Host(a)
    try:
        print("== the binary and the archives of the two Buks", flush=True)
        v1, version = binaries(a, h.work)
        lbuk = Buk(os.path.join(ROOT, "buks", "leave", "dist"), "leave", "2.0.0")
        rbuk = Buk(os.path.join(ROOT, "buks", "rooms", "dist"), "rooms", "1.0.0")
        check("build: ubos-server %s; leave %s (%d classes, %d ports) and rooms %s (%d classes, %d ports), packed, "
              "signed and verified by Forge" % (version, lbuk.version, len(lbuk.classes), len(lbuk.ports), rbuk.version,
                                                len(rbuk.classes), len(rbuk.ports)),
              version and lbuk.record.get("record_id") and rbuk.record.get("record_id"), (lbuk.record, rbuk.record))
        REPORT["versions"] = {"ubos-server": version, "leave": lbuk.version, "rooms": rbuk.version,
                              "archive_roots": {"leave": lbuk.archive["root"], "rooms": rbuk.archive["root"]}}

        print("== installation by the guide in the production preset (INSTALL.md sections 2-7)", flush=True)
        steps, t0 = [], time.time()
        installed = ph36.install(h, v1, steps)
        REPORT["installation"] = {"seconds": round(time.time() - t0, 2), "steps": steps}
        if not installed:
            raise SystemExit(1)
        ph36.production(h)
        ph36.transport(h)

        print("== the leave Buk 2.0 with data (INSTALL.md section 8)", flush=True)
        leave = ph36.leave_install(h)
        if leave is None:
            raise SystemExit(1)
        for rid in ("R001", "R002", "R003", "R004", "R005", "R006"):
            leave.submit(rid)
        for rid in ("R001", "R002"):
            leave.decide(rid)

        print("== rooms 1.0 is installed beside it (SCN-707 step 1)", flush=True)
        state = install_rooms(h, leave, lbuk, rbuk, a.evidence)

        print("== the people: roles of one Buk, roles of both (SCN-707 steps 2 and 3)", flush=True)
        rooms = Rooms(h, leave)
        rooms.organisation()
        # a booking with a decision and a leave request with a step exist: every class with
        # a port holds an object when the table is run
        seed, e = rooms.book("grace", "Boardroom", days(4)[3], "09:00", "10:00", "Table")
        check("rooms: a pending booking of the Boardroom exists for the table", e is None and seed["state"] == "pending", (seed, e))

        print("== the security table: every request across the two Buks (VER-SCN-4530 step 2)", flush=True)
        state = State(h, sp.Ubtp(h, h.admin_token))
        matrix(h, state, leave, rooms, lbuk, rbuk, a.evidence)
        x, e = rooms.port("grace", seed["booking"], "cancel")
        check("rooms: the booking of the table is cancelled by its requester", x == "cancelled", (x, e))

        print("== in use at the same time (SCN-707 step 4; MET-OPS-024)", flush=True)
        in_use(h, leave, rooms, lbuk, rbuk, state)

        if "browser" not in skip:
            print("== the scenarios of both Buks through the browser, on the production deployment", flush=True)
            browser(h, leave, rooms, a, a.evidence)
            while a.hold and os.path.exists(a.hold):
                time.sleep(2)

        if "drill" not in skip:
            print("== backup and restore drill with both Buks installed (SCN-707 postcondition 2)", flush=True)
            path = ph36.drill(h)
            if a.evidence and path and os.path.exists(path):
                shutil.copy(path, os.path.join(a.evidence, "drill-report.json"))
            st, r, _ = h.http("GET", "/api/v1/admin/buks", token=h.sign_in(*h.admin))
            listed = sorted((b.get("name"), b.get("version")) for b in (r.get("buks", []) if st == 200 else []) if not b.get("genesis"))
            check("drill: the serving node still lists leave 2.0.0 and rooms 1.0.0", listed == [("leave", "2.0.0"), ("rooms", "1.0.0")], listed)

        if "demos" not in skip:
            print("== the two demonstrations on one Server (dev preset, same cluster, installed binary)", flush=True)
            demos(h, a, a.evidence)
        if "suite" not in skip:
            print("== the leave browser scenarios beside rooms (dev preset, same cluster, installed binary)", flush=True)
            suite(h, a, a.evidence)

        print("== the scan for names of the packages (MET-BIZ-008)", flush=True)
        scan(a.evidence, h.work)
    finally:
        try:
            h.systemctl("stop")
            if os.path.exists(h.pg_data):
                h.pg_ctl("-m", "fast", "-w", "stop")
        except Exception as e:  # noqa: BLE001
            print("cleanup: %s" % e, flush=True)
        failed = [c for c in CHECKS if not c["ok"]]
        report = {"suite": "SUITE-NOD-OPS", "part": "PH-4 (step 4, DEC-137, DEC-140)", "items": ["VER-SCN-4530", "VER-SCN-4520"],
                  "scenario": "SCN-707", "exit": "EXIT-4-19", "skipped": sorted(skip),
                  "pass": not failed and bool(CHECKS), "checks_passed": len(CHECKS) - len(failed), "checks_total": len(CHECKS),
                  "host": {"system": platform.platform(), "machine": platform.machine(), "cpus": os.cpu_count(),
                           "simulated": "a directory tree with its own PostgreSQL cluster and a stand-in for systemctl"},
                  "seconds": round(time.time() - started, 1)}
        report.update(REPORT)
        report["checks"] = CHECKS
        if a.report:
            os.makedirs(os.path.dirname(os.path.abspath(a.report)), exist_ok=True)
            with open(a.report, "w", encoding="utf-8") as fh:
                json.dump(report, fh, indent=1)
                fh.write("\n")
        print("\nSUITE-NOD-OPS (PH-4 step 4): %d of %d checks passed (%.0f s)" % (len(CHECKS) - len(failed), len(CHECKS),
                                                                                report["seconds"]), flush=True)
        if not a.keep:
            shutil.rmtree(a.work, ignore_errors=True)
    sys.exit(1 if failed or not CHECKS else 0)


if __name__ == "__main__":
    main()

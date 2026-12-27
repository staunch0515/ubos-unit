#!/usr/bin/env python3
"""The administrator's set-up of the production deployment for the PH-4 acceptance (PH-4
step 5, DEC-137; SCN-707, VER-SCN-4540 step 1): the Buks and the people of `rooms`, as one
command per step. The deployment is the one of the PH-3 acceptance: the state directory
(`--state`, default `~/ubos-acceptance`) is the one `verify/acceptance/ph3/admin_setup.py`
wrote, with the second administrator and the people of `leave`.

  baseline        what `leave` holds before anything of PH-4 is done — every object of its
                  classes with the hash of its version, the ledger, the balances, the open
                  decisions, every inbox — kept in the state directory; signed report
  leave-upgrade   `leave` 2.0 → 2.1 in place, through its upgrade plan and a change set of
                  two administrators; the data of `leave` is compared before and after
                  (nothing is rewritten); timed; signed report
  install         `rooms` 1.0 beside `leave` (SCN-707 step 1): publisher and verifier
                  trusted, the install plan (adds only, names nothing of `leave`), one
                  change set on the protected line; EVERYTHING of `leave` is compared before
                  and after — the comparison of PH-4 step 4; timed; signed report
  people          the people of `rooms` from the rooms file: a new principal per person
                  who has none, and the roles of `rooms` ADDED to the people of the PH-3
                  acceptance who take part (a principal holds several roles, DEC-140)
  rooms           as the rooms administrator: the rooms administrator named, the rooms of
                  the rooms file added (the sample organisation of `buks/rooms/sample/`:
                  Atlas, Birch, the Boardroom with its room manager)
  compare         the data of `leave` now against the baseline: equal across the whole
                  upgrade; signed report
  status          what is installed, who holds which roles, the rooms, what waits

The administrator signs in as `admin_setup.py` of PH-3 does (`--admin-user`,
`ACCEPT_ADMIN_PASSWORD` or the terminal). Names, DIDs and initial passwords stay in the
state directory; `credentials-rooms.txt` there is the sheet for the new people.

    python3 verify/acceptance/ph4/admin_rooms.py --url https://ubos.example.com --key $K install

The code of the PH-3 kit is imported, not copied: `Setup`, `State` and `must` of its
`admin_setup.py`; the comparison is `kit4.LeaveWatch` on `verify/ops/ph4-4/run.py`.
"""

import argparse
import json
import os
import secrets
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import kit4  # noqa: E402

kit = kit4.kit
base = kit4.ph3("admin_setup")         # verify/acceptance/ph3/admin_setup.py
must, load_json = base.must, base.load_json
ROOMS_POLICY = "b00c0000-0000-4000-8000-000000000002"
ROLES = ("rooms.user", "rooms.admin")
OUT = os.path.join(kit4.REPORTS, "upgrade")


def read_rooms(path, known):
    """The rooms file (`rooms.example.json`): the people of rooms and the rooms. `known`
    holds the sign-in names of the people registered already."""
    doc = load_json(path)
    people, rooms, problems = doc.get("people", []), doc.get("rooms", []), []
    for key in ("code", "username"):
        values = [p.get(key) for p in people]
        if len(set(values)) != len(values) or not all(values):
            problems.append("every person has a %s, used once" % key)
    by = {p.get("username"): p for p in people}
    for p in people:
        if not p.get("roles") or any(r not in ROLES for r in p["roles"]):
            problems.append("%s: roles of %s" % (p.get("username"), ", ".join(ROLES)))
        if p.get("username") not in known and not p.get("name"):
            problems.append("%s is not registered yet and needs a name" % p.get("username"))
    admin = doc.get("rooms_administrator")
    if admin not in by or "rooms.admin" not in by[admin].get("roles", []):
        problems.append("rooms_administrator names a person of the file who holds rooms.admin")
    for r in rooms:
        if not r.get("name") or not isinstance(r.get("capacity"), int):
            problems.append("a room has a name and a capacity: %s" % r)
        if r.get("requires_approval") and not r.get("manager"):
            problems.append("%s requires approval and needs a manager" % r.get("name"))
        if r.get("manager") and r["manager"] not in by:
            problems.append("the manager of %s is a person of the file" % r.get("name"))
        if r.get("manager") and r["manager"] == admin:
            problems.append("the manager of %s is not the rooms administrator" % r.get("name"))
    if not any(p.get("username") not in known for p in people):
        problems.append("at least one person holds roles of rooms only (a new principal)")
    if not any(p.get("username") in known for p in people):
        problems.append("at least one person of the PH-3 acceptance takes part (roles of both Buks)")
    if problems:
        raise SystemExit("%s: %s" % (path, "; ".join(sorted(set(problems)))))
    return doc


class Setup(base.Setup):
    """The steps of PH-4 on the deployment the PH-3 kit set up."""

    def watch(self, hr_password=None):
        return kit4.LeaveWatch(self.api, self._admin, self.state.data["people"], hr_password)

    def item(self, name):
        st, r = self.http("GET", "/api/v1/admin/buks/item?buk=" + name)
        return r if st == 200 and isinstance(r, dict) else {}

    def ident(self, method, path, body=None):
        return self.http(method, "/api/v1/identity/" + path, body)

    # -- the baseline and the comparison with it
    def baseline(self, watch):
        snap = watch.snapshot()
        counts = watch.counts(snap)
        must(counts["objects"] >= 1 and counts["ledger_accounts"] >= 2,
             "leave %s holds %d objects of its classes, %d ledger accounts, %d balances, %d open decisions; "
             "the inbox of %d people is read" % (snap["version"], counts["objects"], counts["ledger_accounts"],
                                                counts["balances"], counts["pending_changes"], counts["inboxes"]), counts)
        path = os.path.join(self.state.dir, "ph4-leave-baseline.json")
        with open(os.open(path, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600), "w", encoding="utf-8") as fh:
            json.dump({"at": kit.now(), "version": snap["version"], "state": {k: snap["state"][k] for k in kit4.DATA}}, fh)
        print("the baseline is kept in %s" % path)
        return {"leave": snap["version"], "archive_root": snap["archive_root"], "counted": counts,
                "sha256": watch.digest(snap), "inbox_not_read": snap["inbox_not_read"]}

    def compare(self, watch):
        path = os.path.join(self.state.dir, "ph4-leave-baseline.json")
        must(os.path.exists(path), "the baseline of leave was taken before the upgrade (`baseline`)", path)
        before = load_json(path)
        now = watch.snapshot()
        diff = watch.compare(before, now, kit4.DATA)
        counts = watch.counts(now)
        must(not diff, "across the whole upgrade — the release, leave %s → %s, the installation of rooms, the roles — "
             "the data of leave is equal to the baseline of %s: %d objects of its classes (version hashes and states), "
             "%d ledger accounts, %d balances, the open decisions and every inbox"
             % (before["version"], now["version"], before["at"], counts["objects"], counts["ledger_accounts"],
                counts["balances"]), diff)
        return {"baseline_at": before["at"], "leave_at_baseline": before["version"], "leave_now": now["version"],
                "counted": counts, "sha256": watch.digest(now), "equal": not diff}

    # -- leave 2.0 -> 2.1 in place
    def leave_upgrade(self, version, watch, previous="2.0.0"):
        have = self.buk()
        if have.get("status") == "installed" and have.get("version") == version:
            must(True, "leave %s is installed already" % version)
            return {"already": version}
        must(have.get("status") == "installed" and have.get("version") == previous,
             "leave %s is installed before the upgrade" % previous, have)
        before = watch.snapshot()
        t0 = time.time()
        st, r = self.http("POST", "/api/v1/admin/buks/install", {
            "archive": load_json(kit4.LEAVE_DIST, "leave-%s.buk" % version),
            "verifications": [load_json(kit4.LEAVE_DIST, "leave-%s.upgrade.verification.json" % version)]})
        plan = r.get("plan", {}) if isinstance(r, dict) else {}
        changed = sorted(c.get("class") for c in plan.get("class_changes", []))
        must(st == 200 and r.get("action") == "upgrade" and plan.get("from_version") == previous,
             "the upgrade of leave to %s is staged with its upgrade verification record; the plan names what changes "
             "(classes %s)" % (version, ", ".join(changed) or "none"), r)
        self.change_set(r["change_set"], "upgrade of leave to %s" % version)
        now = self.buk()
        seconds = round(time.time() - t0, 2)
        must(now.get("status") == "installed" and now.get("version") == version,
             "leave %s is installed, verified by %s" % (version, (now.get("verification") or {}).get("verified_by")), now)
        after = watch.snapshot()
        diff = watch.compare(before, after, kit4.DATA)
        counts = watch.counts(before)
        must(not diff, "the upgrade rewrote nothing: the %d objects of the classes of leave (version hashes and states), "
             "the %d ledger accounts, the %d balances, the %d open decisions and every inbox are equal before and after"
             % (counts["objects"], counts["ledger_accounts"], counts["balances"], counts["pending_changes"]), diff)
        other = sorted(watch.compare(before, after, kit4.PACKAGE + kit4.SERVED))
        must("record" in other, "the installation record names the new version and archive root; what the Buk ships "
             "changed as the plan said (%s)" % ", ".join(other), other)
        return {"from": previous, "to": version, "seconds": seconds, "archive_root": now.get("archive_root"),
                "verified_by": (now.get("verification") or {}).get("verified_by"),
                "plan": {"class_changes": changed,
                         "lenses": [c.get("lens") for c in plan.get("class_changes", []) if c.get("lens")],
                         "categories": {k: {x: v.get(x) for x in ("add", "change", "remove")}
                                        for k, v in (plan.get("categories") or {}).items()}},
                "data_equal": not diff, "counted": counts, "changed_with_the_package": other,
                "sha256_before": watch.digest(before), "sha256_after": watch.digest(after),
                "inbox_not_read": after["inbox_not_read"]}

    # -- rooms 1.0 beside leave (SCN-707 step 1)
    def install_rooms(self, version, watch):
        ops = kit4.ops44()
        have = self.item("rooms")
        if have.get("status") == "installed":
            must(have.get("version") == version, "rooms %s is installed already" % have.get("version"), "asked for %s" % version)
            return {"already": version}
        rbuk = ops.Buk(kit4.ROOMS_DIST, "rooms", version)
        before = watch.snapshot()
        lbuk = ops.Buk(kit4.LEAVE_DIST, "leave", before["version"])
        counts = watch.counts(before)
        must(counts["objects"] >= 1, "before: leave %s holds %d objects of its classes, %d shipped objects, %d classes, "
             "%d ledger accounts, %d open decisions" % (before["version"], counts["objects"], counts["shipped"],
                                                        counts["classes"], counts["ledger_accounts"], counts["pending_changes"]), counts)
        t0 = time.time()
        for doc, role in ((rbuk.publisher, None), (rbuk.verifier, "verifier")):
            body = dict({"did": doc}, **({"role": role} if role else {}))
            st, r = self.http("POST", "/api/v1/admin/buks/trust", body)
            must(st == 200, "the %s of the rooms archive is trusted (%s)" % (role or "publisher", doc.get("id")), r)
        st, r = self.http("POST", "/api/v1/admin/buks/install", {"archive": rbuk.archive, "verifications": [rbuk.record]})
        plan = r.get("plan", {}) if st == 200 else {}
        cats = plan.get("categories", {})
        touched = [i for c in cats.values() for i in c.get("items", []) if i.get("op") != "add"
                   or i.get("class") in lbuk.classes or i.get("object_id") in lbuk.shipped]
        must(st == 200 and r.get("action") == "install" and plan.get("archive_root") == rbuk.archive["root"]
             and cats.get("classes", {}).get("add") == len(rbuk.classes) and not touched
             and all(c.get("change") == 0 and c.get("remove") == 0 for c in cats.values()),
             "the installation of rooms %s is staged with its verification record; its install plan adds %s classes, the "
             "logic and %s objects, changes and removes nothing, and names nothing of leave"
             % (version, cats.get("classes", {}).get("add"), cats.get("other", {}).get("add")), (st, r))
        cs = r["change_set"]
        c = self.state.data["checker"]
        checker = self.session(c["username"], c["password"])
        r_sub = self.maker.change_set("submit", cs)
        r_own = self.maker.change_set("approve", cs)
        r_app = checker.change_set("approve", cs)
        r_mrg = self.maker.change_set("merge", cs)
        must(r_sub["type"] == "result" and r_own["type"] == "error" and r_own["body"].get("code") == "IAM.DENIED"
             and r_app["type"] == "result" and r_mrg["type"] == "result",
             "one change set on the protected line — submitted by the administrator, who cannot approve it (IAM.DENIED), "
             "approved by the second administrator, merged", (r_sub, r_own, r_app, r_mrg))
        rec = self.item("rooms")
        ver = rec.get("verification") or {}
        seconds = round(time.time() - t0, 2)
        must(rec.get("status") == "installed" and rec.get("version") == version and rec.get("archive_root") == rbuk.archive["root"]
             and ver.get("status") == "verified" and [x.get("change_set") for x in rec.get("history", [])] == [cs],
             "rooms %s is installed with its verification record (verified by %s; %d shipped scenarios, run on the sandbox "
             "of the verification and again at the merge); its history names this one change set"
             % (version, ver.get("verified_by"), len(rbuk.scenarios)), rec)
        st, lst = self.http("GET", "/api/v1/admin/buks")
        listed = sorted((b.get("name"), b.get("version"), (b.get("verification") or {}).get("status"))
                        for b in (lst.get("buks", []) if st == 200 else []) if not b.get("genesis"))
        must(listed == [("leave", before["version"], "verified"), ("rooms", version, "verified")],
             "both packages are listed as installed with their versions and verification records (%s)" % listed, lst)
        after = watch.snapshot()
        diff = watch.compare(before, after, kit4.DATA + kit4.PACKAGE + kit4.SERVED)
        must(not diff, "NOTHING of leave changed — the %d objects of its classes (version hashes and states), its %d shipped "
             "policies, sheets, workflows, schedules and logic, its %d classes as the user interface serves them, the "
             "ledger of %d accounts, the %d balances, its installation record, the open decisions and every inbox are "
             "equal before and after" % (counts["objects"], counts["shipped"], counts["classes"], counts["ledger_accounts"],
                                         counts["balances"]), diff)
        new = sorted(k for k in after["platform"] if k not in before["platform"])
        moved = [k for k in before["platform"] if before["platform"][k] != after["platform"].get(k)]
        foreign = [k for k in new if k.split("/", 1)[-1] not in rbuk.shipped]
        must(not moved and not foreign and len(new) == len([x for x in rbuk.shipped.values() if x not in rbuk.classes]),
             "among the objects of the platform classes the installation added the %d objects rooms ships and changed or "
             "removed none" % len(new), (moved, foreign, new))
        return {"version": version, "seconds": seconds, "change_set": cs, "archive_root": rbuk.archive["root"],
                "plan": {k: {x: v.get(x) for x in ("add", "change", "remove")} for k, v in cats.items()},
                "verified_by": ver.get("verified_by"), "shipped_scenarios": rbuk.scenarios,
                "leave_before_after": {"equal": not diff, "leave": before["version"], "counted": counts,
                                       "sha256": watch.digest(after, kit4.DATA + kit4.PACKAGE)},
                "platform_objects_added": new, "inbox_not_read": after["inbox_not_read"]}

    # -- the people of rooms
    def roles_of(self, did):
        st, r = self.ident("GET", "principals/%s/roles" % did)
        return (r.get("roles") or ([r["role"]] if r.get("role") else [])) if st == 200 and isinstance(r, dict) else None

    def rooms_people(self, doc):
        s = self.state.data
        leave = {p["username"]: p for p in s.get("people", [])}
        rs = s.setdefault("rooms", {"people": [], "rooms": {}})
        have = {p["username"]: p for p in rs["people"]}
        for p in doc["people"]:
            if p["username"] in have:
                print("  kept  %s holds %s already" % (p["username"], self.roles_of(have[p["username"]]["did"])))
                continue
            entry = {"code": p["code"], "username": p["username"], "roles": p["roles"]}
            if p["username"] in leave:
                old = leave[p["username"]]
                entry.update(name=old["name"], did=old["did"], leave_code=old["code"], leave_role=old["role"])
                before = self.roles_of(old["did"]) or [old.get("identity_role")]
                st, r = self.ident("POST", "principals/%s/roles" % old["did"], {"add": p["roles"]})
                now = (r.get("principal") or {}).get("roles") if st == 200 else None
                must(now == before + [x for x in p["roles"] if x not in before],
                     "%s (%s of leave, %s) is given %s as well and now holds %s" % (
                         old["name"], old["role"], before[0], ", ".join(p["roles"]), now), (st, r))
            else:
                st, r = self.ident("POST", "principals", {"kind": "human", "name": p["name"], "role": p["roles"][0]})
                must(st == 200 and r.get("did"), "the principal of %s (%s)" % (p["name"], ", ".join(p["roles"])), r)
                entry.update(name=p["name"], did=r["did"], password="Init-" + secrets.token_urlsafe(9))
                if len(p["roles"]) > 1:
                    st, r2 = self.ident("POST", "principals/%s/roles" % r["did"], {"add": p["roles"][1:]})
                    must(st == 200, "%s also holds %s" % (p["name"], ", ".join(p["roles"][1:])), r2)
                st, r2 = self.ident("POST", "principals/%s/password" % r["did"],
                                    {"username": p["username"], "password": entry["password"]})
                must(st == 200, "the initial password of %s" % p["username"], r2)
            rs["people"].append(entry)
            self.state.save()
        rs["administrator"] = doc["rooms_administrator"]
        rs["plan"] = doc.get("rooms", [])
        self.state.save()
        sheet = os.path.join(self.state.dir, "credentials-rooms.txt")
        with open(os.open(sheet, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600), "w", encoding="utf-8") as fh:
            fh.write("UBOS meeting-room booking — accounts of the acceptance (hand each line to its person only)\n")
            fh.write("address: %s/app/\n\n" % self.api.base)
            for p in rs["people"]:
                fh.write("%-4s %-24s username %-16s %s   roles of rooms: %s\n" % (
                    p["code"], p["name"], p["username"],
                    "initial password " + p["password"] if p.get("password") else "the account of the leave system (%s)" % p["leave_code"],
                    ", ".join(p["roles"])))
        print("the accounts are in %s (mode 0600): the people of leave keep their accounts" % sheet)

    def rooms(self, password=None):
        rs = self.state.data.get("rooms") or {}
        must(rs.get("administrator"), "the people of rooms are registered (`people`)", rs)
        by = {p["username"]: p for p in rs["people"]}
        boss = by[rs["administrator"]]
        pw = password or boss.get("password")
        must(pw, "the password of the rooms administrator %s is known" % boss["username"], "--ask-password")
        session = self.session(boss["username"], pw)

        def port(target, name, params=None):
            r = session.mutate({"port": {"target": target, "name": name, "params": params or {}}})
            return (r["body"].get("result"), None) if r["type"] == "result" else (None, r["body"])

        res, err = port(ROOMS_POLICY, "set_administrator", {"principal": boss["did"]})
        must(err is None, "%s (rooms.admin) is named the rooms administrator, by that person" % boss["name"], err)
        r = session.send("query", {"branch": "main", "query": {"from": "Room", "limit": 1000}})
        there = {x["body"].get("name"): x["object_id"] for x in (r["body"].get("items", []) if r["type"] == "result" else [])}
        for room in rs.get("plan", []):
            if room["name"] in there:
                rs["rooms"][room["name"]] = there[room["name"]]
                print("  kept  the room %s exists" % room["name"])
                continue
            params = {"name": room["name"], "capacity": room["capacity"]}
            if room.get("requires_approval"):
                params["requires_approval"] = True
            if room.get("manager"):
                params["manager"] = by[room["manager"]]["did"]
            res, err = port(ROOMS_POLICY, "add_room", params)
            must(err is None and (res or {}).get("object_id"), "the room %s (%d seats%s) is added" % (
                room["name"], room["capacity"], ", requires approval, room manager %s" % by[room["manager"]]["name"]
                if room.get("requires_approval") else ""), err or res)
            rs["rooms"][room["name"]] = res["object_id"]
            self.state.save()
        self.state.save()

    def status(self):
        s = self.state.data
        rs = s.get("rooms") or {}
        st, r = self.http("GET", base.PENDING + "?state=pending&limit=1000")
        people = {}
        for p in s.get("people", []) + rs.get("people", []):
            people[p["username"]] = {"name": p["name"], "roles": self.roles_of(p["did"])}
        return {"buks": {n: {k: self.item(n).get(k) for k in ("status", "version", "archive_root")} for n in ("leave", "rooms")},
                "people": people, "rooms_administrator": rs.get("administrator"), "rooms": rs.get("rooms"),
                "pending_changes": len(r.get("items", [])) if st == 200 else None}


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--url", required=True, help="the address of the Server (server.public_url)")
    ap.add_argument("--cafile", help="the certificate authority, when it is not in the store of this machine")
    ap.add_argument("--tenant", default="acme")
    ap.add_argument("--admin-user")
    ap.add_argument("--admin-password-file")
    ap.add_argument("--state", default="~/ubos-acceptance", help="the state directory of the PH-3 acceptance")
    ap.add_argument("--key", help="the runner key that signs the reports (64 hexadecimal digits)")
    ap.add_argument("--simulated", help="mark the report as a dry run and say what is simulated")
    ap.add_argument("--out", default=OUT, help="the directory of the reports (default verify/reports/ph4-5/upgrade)")
    ap.add_argument("--ask-hr-password", action="store_true", help="HR changed the initial password: ask for it")
    sub = ap.add_subparsers(dest="cmd", required=True)
    sub.add_parser("baseline")
    p = sub.add_parser("leave-upgrade")
    p.add_argument("--version", default="2.1.0")
    p = sub.add_parser("install")
    p.add_argument("--version", default="1.0.0")
    p = sub.add_parser("people")
    p.add_argument("--people", required=True, help="the rooms file (rooms.example.json)")
    p = sub.add_parser("rooms")
    p.add_argument("--ask-password", action="store_true", help="ask for the password of the rooms administrator")
    sub.add_parser("compare")
    sub.add_parser("status")
    a = ap.parse_args()

    admin = kit.administrator(a)
    if not admin:
        sys.exit("the password of the administrator: set ACCEPT_ADMIN_PASSWORD or run at a terminal")
    api = kit.Api(a.url, a.tenant, a.cafile)
    state = base.State(a.state)
    if not state.data.get("people") or not state.data.get("checker"):
        sys.exit("%s holds no people of the PH-3 acceptance: --state names the state directory admin_setup.py of PH-3 wrote" % state.path)
    s = Setup(api, admin, state)
    s._admin = admin
    hr_password = None
    if a.ask_hr_password:
        import getpass
        hr_password = getpass.getpass("password of the HR approver: ")
    started = time.time()
    if a.cmd == "people":
        return s.rooms_people(read_rooms(a.people, {p["username"] for p in state.data["people"]}))
    if a.cmd == "rooms":
        import getpass
        return s.rooms(getpass.getpass("password of the rooms administrator: ") if a.ask_password else None)
    if a.cmd == "status":
        return print(json.dumps(s.status(), indent=1, ensure_ascii=False))
    watch = s.watch(hr_password)
    title, exits, name = {
        "baseline": ("leave before the PH-4 upgrade — the baseline", ["EXIT-4-20"], "leave-baseline"),
        "leave-upgrade": ("leave %s in place" % getattr(a, "version", ""), ["EXIT-4-20"], "leave-upgrade"),
        "install": ("SCN-707 step 1 — rooms %s installed beside leave on production" % getattr(a, "version", ""),
                    ["EXIT-4-20"], "rooms-install"),
        "compare": ("leave after the PH-4 upgrade — equal to the baseline", ["EXIT-4-20"], "leave-compare")}[a.cmd]
    try:
        result = {"baseline": lambda: s.baseline(watch), "compare": lambda: s.compare(watch),
                  "leave-upgrade": lambda: s.leave_upgrade(a.version, watch),
                  "install": lambda: s.install_rooms(a.version, watch)}[a.cmd]()
    except SystemExit as e:
        result = {"error": str(e)}
    rep = kit4.report("5", title, exits, started, simulated=a.simulated, scenario="SCN-707", url=api.base,
                      administrator=admin[0], second_administrator=state.data["checker"]["username"],
                      subcommand=a.cmd, result=result)
    sys.exit(kit.finish(os.path.join(a.out, "%s-%s.json" % (name, kit.stamp())), rep, a.key))


if __name__ == "__main__":
    main()

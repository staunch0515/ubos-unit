#!/usr/bin/env python3
"""The administrator's set-up of the production deployment for the acceptance by people
(PH-3 step 8c, DEC-131 item 3): what has no page in the Web UI — the operator routes of
INSTALL.md section 8 — as one command per step, so that the administrator does not type
them by hand.

  people             the second administrator (maker-checker) and a principal per person of
                     the people file, each with the role the policies of the Buk name
                     (`leave.employee`; the HR approver `leave.hr`) and an initial password
  install            trust the publisher and the verifier of the Buk, then stage, approve
                     and merge `leave-1.1.0.buk` (SCN-608 starts on 1.1); `--version 2.0.0`
                     installs 2.0 directly (the acceptance instance, a rehearsal)
  organisation       the department with its head and its manager, an employee record per
                     person bound to the principal, the leave year of today and the next
                     one, the holidays of the people file
  hr-opening         as the HR approver: the HR approver named, the opening balances, the
                     annual grant of the leave year of today (15 days of annual leave, 10
                     of sick leave)
  service-principal  the service principal the schedules of leave 2.0 run as, registered
                     under the DID the Buk names (DEC-128 item 1) — before the upgrade
  upgrade            SCN-608 on production: the stored requests are read, `leave-2.0.0.buk`
                     is staged as the upgrade of 1.1, approved and merged, the requests are
                     read again (nothing was rewritten), the port `migrate` takes the
                     requests in flight over, and a signed report is written
  status             what is installed, who is registered, what waits

The administrator signs in with the name `--admin-user` (default `admin`) and the password
of `ACCEPT_ADMIN_PASSWORD` or typed at the terminal. Names, DIDs and the initial passwords
are kept in the state directory (`--state`, default `~/ubos-acceptance`, mode 0700) and are
never written to the repository; `credentials.txt` there is the sheet the administrator
hands to each person.

    python3 verify/acceptance/ph3/admin_setup.py --url https://ubos.example.com people --people people.json

`--cafile` names the certificate authority when it is not in the store of the host.
The VAE must be `acme`: the `leave` Buk is built for that authority (finding LV-2).
"""

import argparse
import datetime
import json
import os
import secrets
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import kit  # noqa: E402

sys.path.insert(0, os.path.join(kit.ROOT, "verify", "scenarios", "server"))
import scn_packages as sp  # noqa: E402  (Ubtp)

POLICY = "1eafe000-0000-4000-8000-000000000002"
CALENDAR = "1eafe000-0000-4000-8000-000000000001"
JOBS_DID = "did:ubos:acme:1eafe000-0000-4000-8000-0000000000f1"
ROLES = ("employee", "manager", "head", "hr")
PENDING = "/api/v1/pending/acme/changes"


def oid(kind, n):
    """Object identifiers of the organisation, as the demonstration writes them."""
    return "1eafe000-0000-4000-8000-%s%010d" % (kind, n)


def must(ok, what, detail=None):
    """A step that must succeed: recorded as a check (the report of `upgrade` lists them)."""
    if not kit.check(what, ok, json.dumps(detail, default=str, ensure_ascii=False)[:2000]):
        raise SystemExit("admin_setup: %s failed" % what)


def load_json(*path):
    with open(os.path.join(*path), encoding="utf-8") as fh:
        return json.load(fh)


# ---- the state of the set-up (outside the repository) -----------------------------------------

class State:
    def __init__(self, directory):
        self.dir = os.path.abspath(os.path.expanduser(directory))
        os.makedirs(self.dir, mode=0o700, exist_ok=True)
        self.path = os.path.join(self.dir, "state.json")
        self.data = load_json(self.path) if os.path.exists(self.path) else {}

    def save(self):
        tmp = self.path + ".tmp"
        with open(os.open(tmp, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600), "w", encoding="utf-8") as fh:
            json.dump(self.data, fh, indent=1, ensure_ascii=False)
            fh.write("\n")
        os.replace(tmp, self.path)


def read_people(path):
    """The people file: who plays which role (`people.example.json`)."""
    doc = load_json(path)
    people = doc.get("people", [])
    roles = [p.get("role") for p in people]
    problems = []
    for r in ("manager", "head", "hr"):
        if roles.count(r) != 1:
            problems.append("exactly one person has the role %s" % r)
    if roles.count("employee") < 1:
        problems.append("at least one person has the role employee")
    for p in people:
        if p.get("role") not in ROLES or not p.get("name") or not p.get("username") or not p.get("code"):
            problems.append("a person needs code, name, username and a role of %s: %s" % (", ".join(ROLES), p))
    for key in ("code", "username"):
        values = [p.get(key) for p in people]
        if len(set(values)) != len(values):
            problems.append("every %s is used once" % key)
    if problems:
        raise SystemExit("%s: %s" % (path, "; ".join(sorted(set(problems)))))
    return doc


# ---- the steps, on any Server (`api` has http and sign_in) -------------------------------------

class Setup:
    def __init__(self, api, admin, state):
        self.api, self.state = api, state
        self.admin_name = admin[0]
        self.token = api.sign_in(*admin)
        self.maker = sp.Ubtp(api, self.token)

    def http(self, method, path, body=None, token=None):
        return self.api.http(method, path, body, token or self.token)[:2]

    def session(self, username, password):
        return sp.Ubtp(self.api, self.api.sign_in(username, password))

    def person(self, role):
        return next(p for p in self.state.data["people"] if p["role"] == role)

    # -- people
    def people(self, doc):
        s = self.state.data
        s.setdefault("organisation", doc.get("organisation", "Acceptance organisation"))
        s["department"] = doc.get("department", {"code": "ACC", "name": "Acceptance"})
        s["holidays"] = doc.get("holidays", [])
        s["opening_balances"] = doc.get("opening_balances", {})
        if "checker" not in s:
            st, p = self.http("POST", "/api/v1/identity/principals",
                              {"kind": "human", "name": "Second administrator", "role": "admin"})
            must(st == 200 and p.get("did"), "the second administrator (maker-checker) is registered", p)
            c = {"did": p["did"], "username": doc.get("checker_username", "checker"),
                 "password": "Chk-" + secrets.token_urlsafe(12)}
            st, r = self.http("POST", "/api/v1/identity/principals/%s/password" % p["did"],
                              {"username": c["username"], "password": c["password"]})
            must(st == 200, "the second administrator signs in as %s" % c["username"], r)
            s["checker"] = c
            self.state.save()
        known = {p["username"]: p for p in s.get("people", [])}
        s.setdefault("people", [])
        for n, p in enumerate(doc["people"], 1):
            if p["username"] in known:
                print("  kept " + "%s (%s) is registered already" % (p["name"], p["username"]))
                continue
            role = "leave.hr" if p["role"] == "hr" else "leave.employee"
            st, r = self.http("POST", "/api/v1/identity/principals", {"kind": "human", "name": p["name"], "role": role})
            must(st == 200 and r.get("did"), "the principal of %s (%s, role %s)" % (p["name"], p["role"], role), r)
            password = "Init-" + secrets.token_urlsafe(9)
            st, r2 = self.http("POST", "/api/v1/identity/principals/%s/password" % r["did"],
                               {"username": p["username"], "password": password})
            must(st == 200, "the initial password of %s" % p["username"], r2)
            s["people"].append(dict(p, did=r["did"], identity_role=role, password=password,
                                    object_id=oid("0e", len(s["people"]) + 1)))
            self.state.save()
        sheet = os.path.join(self.state.dir, "credentials.txt")
        with open(os.open(sheet, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600), "w", encoding="utf-8") as fh:
            fh.write("UBOS leave system — accounts of the acceptance (hand each line to its person only)\n")
            fh.write("address: %s/app/\n\n" % self.api.base)
            for p in s["people"]:
                fh.write("%-10s %-24s username %-16s initial password %s\n" % (p["role"], p["name"], p["username"], p["password"]))
            fh.write("\nsecond administrator: username %s  password %s\n" % (s["checker"]["username"], s["checker"]["password"]))
        print("the accounts are in %s (mode 0600): hand each person their own line" % sheet)

    # -- the Buk
    def change_set(self, cs, what):
        c = self.state.data["checker"]
        checker = self.session(c["username"], c["password"])
        for who, action in ((self.maker, "submit"), (checker, "approve"), (self.maker, "merge")):
            r = who.change_set(action, cs)
            must(r["type"] == "result", "%s: the change set is %s" % (what, {"submit": "submitted by the administrator",
                 "approve": "approved by the second administrator", "merge": "merged"}[action]), r)

    def buk(self):
        st, r = self.http("GET", "/api/v1/admin/buks/item?buk=leave")
        return r if st == 200 and isinstance(r, dict) else {}

    def install(self, version):
        have = self.buk()
        if have.get("status") == "installed":
            must(have.get("version") == version, "leave %s is installed already" % have.get("version"),
                 "asked for %s: use `upgrade`" % version)
            return have
        for name, role in (("publisher.json", None), ("verifier.json", "verifier")):
            body = {"did": load_json(kit.DIST, name)}
            if role:
                body["role"] = role
            st, r = self.http("POST", "/api/v1/admin/buks/trust", body)
            must(st == 200, "the %s of the Buk is trusted (%s)" % (role or "publisher", body["did"].get("id")), r)
        st, r = self.http("POST", "/api/v1/admin/buks/install", {
            "archive": load_json(kit.DIST, "leave-%s.buk" % version),
            "verifications": [load_json(kit.DIST, "leave-%s.verification.json" % version)]})
        must(st == 200 and r.get("action") == "install", "the installation of leave %s is staged" % version, r)
        self.change_set(r["change_set"], "installation of leave %s" % version)
        have = self.buk()
        must(have.get("status") == "installed" and have.get("version") == version,
             "leave %s is installed, verified by %s" % (version, (have.get("verification") or {}).get("verified_by")), have)
        return have

    # -- the organisation
    def organisation(self, year=None):
        s = self.state.data
        year = year or datetime.datetime.now(datetime.timezone.utc).year
        d, uri = s["department"], "ubos://acme/%s/%s"
        head, manager = self.person("head"), self.person("manager")
        slug = lambda p: p["code"].lower()  # noqa: E731
        changes = [{"op": "create", "class": "Department", "object_id": oid("0d", 1), "slug": d["code"].lower(),
                    "body": {"code": d["code"], "name": d["name"], "head": uri % ("Employee", slug(head)),
                             "manager": uri % ("Employee", slug(manager))}}]
        for p in s["people"]:
            changes.append({"op": "create", "class": "Employee", "object_id": p["object_id"], "slug": slug(p),
                            "body": {"code": p["code"], "name": p["name"], "principal": p["did"],
                                     "department": uri % ("Department", d["code"].lower())}})
        for y in (year, year + 1):
            changes.append({"op": "create", "class": "LeaveYear", "object_id": oid("00", y), "slug": str(y),
                            "body": {"year": y, "start": "%d-01-01" % y, "end": "%d-01-01" % (y + 1), "state": "open"}})
        r = self.maker.mutate({"commit": {"changes": changes, "message": "%s: department, employees, leave years"
                                          % s["organisation"]}})
        must(r["type"] == "result", "the department %s, %d employees and the leave years %d and %d are committed"
             % (d["code"], len(s["people"]), year, year + 1), r)
        st, r = self.http("GET", "/api/v1/acme/BusinessCalendar/leave")
        item = r["items"][0]
        days = sorted(set(item["body"].get("holidays", [])) | set(s.get("holidays", [])))
        r = self.maker.mutate({"commit": {"changes": [{
            "op": "update", "class": "BusinessCalendar", "object_id": CALENDAR, "base": item["version_hash"],
            "body": dict(item["body"], holidays=days)}], "message": "holidays"}})
        must(r["type"] == "result", "the %d holidays of the people file are in the calendar of the Buk" % len(days), r)
        s["year"] = year
        self.state.save()

    def hr_opening(self, hr_password=None):
        s = self.state.data
        hr = self.person("hr")
        session = self.session(hr["username"], hr_password or hr["password"])

        def port(target, name, params=None):
            r = session.mutate({"port": {"target": target, "name": name, "params": params or {}}})
            return (r["body"]["result"], None) if r["type"] == "result" else (None, r["body"])

        res, err = port(POLICY, "set_hr_approver", {"employee": hr["object_id"]})
        must(err is None, "%s is named the HR approver, by HR" % hr["name"], err)
        opened = 0
        for p in s["people"]:
            for t in ("annual", "sick"):
                days = int((s.get("opening_balances", {}).get(t) or {}).get(p["code"], 0))
                res, err = port(p["object_id"], "open_balance", {"leave_type": t, "days": days})
                opened += err is None or err.get("code") == "TXN.ALREADY_EXISTS"
        must(opened == len(s["people"]) * 2, "the opening balances are posted (%d accounts)" % opened, opened)
        res, err = port(oid("00", s["year"]), "grant")
        must(err is None, "the annual grant of %d is posted by HR (%s grants)" % (s["year"], res), err)
        balances = {}
        for p in s["people"]:
            for t in ("annual", "sick"):
                res, err = port(p["object_id"], "balance", {"leave_type": t})
                balances["%s %s" % (p["code"], t)] = res["fields"]["balance"] if res else err
        print("  balances: " + json.dumps(balances, ensure_ascii=False))
        return balances

    def service_principal(self):
        st, r = self.http("POST", "/api/v1/identity/principals",
                          {"did": JOBS_DID, "kind": "service", "name": "leave-jobs", "role": "leave.jobs"})
        already = st != 200 and "exist" in json.dumps(r).lower()
        must((st == 200 and r.get("did") == JOBS_DID) or already,
             "the service principal of the leave schedules is registered under %s (role leave.jobs)%s"
             % (JOBS_DID, " — it was registered already" if already else ""), (st, r))
        self.state.data["service_principal"] = JOBS_DID
        self.state.save()

    # -- SCN-608 on production: the upgrade 1.1 -> 2.0
    def query(self, body):
        r = self.maker.send("query", dict(body, branch="main"))
        if r["type"] != "result":
            raise SystemExit("query %s: %s" % (json.dumps(body), json.dumps(r["body"])[:600]))
        return r["body"]["items"]

    def stored(self):
        """Every stored request in the schema version it was written in (no lens applied):
        slug -> (state, version hash, canonical body); and every ledger account."""
        out = {}
        for x in self.query({"query": {"from": "LeaveRequest", "limit": 1000}}):
            raw = self.query({"read": "ubos://acme/LeaveRequest/" + x["slug"], "schema_version": 2})[0]
            out[x["slug"]] = {"object_id": x["object_id"], "state": x.get("state"), "version_hash": raw["version_hash"],
                              "body_sha256": kit.hashlib.sha256(kit.canonical(raw["body"]).encode()).hexdigest(),
                              "reason_code": x["body"].get("reason_code")}
        entries = {}
        for p in self.state.data["people"] + [{"code": "leave-type"}]:
            for t in ("annual", "sick"):
                rows = self.query({"ledger": {"class": "LeaveEntry", "ledger_key": {"leave_type": t, "account": p["code"]}}})
                entries["%s/%s" % (p["code"], t)] = kit.hashlib.sha256(kit.canonical(rows).encode()).hexdigest()
        return {"requests": out, "ledger_accounts": entries}

    def balances(self, hr_password=None):
        hr = self.person("hr")
        session = self.session(hr["username"], hr_password or hr["password"])
        out = {}
        for p in self.state.data["people"]:
            for t in ("annual", "sick"):
                r = session.mutate({"port": {"target": p["object_id"], "name": "balance", "params": {"leave_type": t}}})
                out["%s %s" % (p["code"], t)] = r["body"]["result"]["fields"]["balance"] if r["type"] == "result" else None
        return out

    def upgrade(self, version, hr_password=None):
        have = self.buk()
        must(have.get("status") == "installed" and have.get("version") == "1.1.0",
             "leave 1.1.0 is installed before the upgrade", have)
        must(self.state.data.get("service_principal"),
             "the service principal of the schedules is registered before the upgrade (DEC-128 item 1)",
             "run `service-principal` first")
        before, balances_before = self.stored(), self.balances(hr_password)
        pending = sorted(k for k, v in before["requests"].items() if v["state"] == "pending")
        live = sorted(k for k, v in before["requests"].items() if v["state"] in ("pending", "approved"))
        must(len(before["requests"]) >= 1, "%d requests were written under 1.1 (%d pending, %d not ended)"
             % (len(before["requests"]), len(pending), len(live)), "no request: do SCN-608 part 1 first")
        st, r = self.http("POST", "/api/v1/admin/buks/install", {
            "archive": load_json(kit.DIST, "leave-%s.buk" % version),
            "verifications": [load_json(kit.DIST, "leave-%s.upgrade.verification.json" % version)]})
        plan = r.get("plan", {}) if isinstance(r, dict) else {}
        must(st == 200 and r.get("action") == "upgrade" and plan.get("from_version") == "1.1.0",
             "the upgrade to %s is staged; the plan names what changes" % version, r)
        print("  plan: classes changed %s; added %s" % (
            sorted(c.get("class") for c in plan.get("class_changes", [])),
            {k: v.get("add") for k, v in (plan.get("categories") or {}).items() if v.get("add")}))
        self.change_set(r["change_set"], "upgrade to %s" % version)
        now = self.buk()
        must(now.get("status") == "installed" and now.get("version") == version, "leave %s is installed" % version, now)
        after = self.stored()
        must(before == after, "the upgrade rewrote nothing: the %d stored requests and the %d ledger accounts are "
             "byte-identical before and after it" % (len(before["requests"]), len(before["ledger_accounts"])),
             {k: (before["requests"][k], after["requests"].get(k)) for k in before["requests"]
              if before["requests"][k] != after["requests"].get(k)})
        r = self.maker.mutate({"port": {"target": POLICY, "name": "migrate", "params": {}}})
        taken = r["body"].get("result") if r["type"] == "result" else None
        must(taken == len(pending), "the port migrate takes the %d pending requests over (%s)"
             % (len(pending), " ".join(pending) or "none"), r)
        moved, balances_after = self.stored(), self.balances(hr_password)
        ended = [k for k in before["requests"] if k not in live]
        must(all(before["requests"][k] == moved["requests"].get(k) for k in ended)
             and before["ledger_accounts"] == moved["ledger_accounts"],
             "the %d ended requests and every ledger entry are stored as before" % len(ended))
        must(balances_before == balances_after, "all %d balances are equal before and after the upgrade"
             % len(balances_before), (balances_before, balances_after))
        st, r = self.http("GET", PENDING + "?state=pending&limit=1000")
        waiting = len(r.get("items", [])) if st == 200 else None
        return {"from": "1.1.0", "to": version, "archive_root": now.get("archive_root"),
                "verified_by": (now.get("verification") or {}).get("verified_by"),
                "plan": {"class_changes": sorted(c.get("class") for c in plan.get("class_changes", [])),
                         "lenses": [c.get("lens") for c in plan.get("class_changes", []) if c.get("lens")],
                         "categories": {k: {x: v.get(x) for x in ("add", "change", "remove")}
                                        for k, v in (plan.get("categories") or {}).items()}},
                "requests_before": before["requests"], "requests_after_upgrade": after["requests"],
                "requests_after_migrate": {k: {"state": v["state"], "reason_code": v["reason_code"]}
                                           for k, v in moved["requests"].items()},
                "pending_taken_over": pending, "migrated": taken, "pending_changes_waiting": waiting,
                "ledger_accounts_equal": before["ledger_accounts"] == moved["ledger_accounts"],
                "balances_before": balances_before, "balances_after": balances_after}

    def status(self):
        b = self.buk()
        st, r = self.http("GET", PENDING + "?state=pending&limit=1000")
        return {"buk": {k: b.get(k) for k in ("status", "version", "archive_root")},
                "people": [{k: p.get(k) for k in ("code", "name", "username", "role", "did")}
                           for p in self.state.data.get("people", [])],
                "service_principal": self.state.data.get("service_principal"),
                "pending_changes": len(r.get("items", [])) if st == 200 else None}


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--url", required=True, help="the address of the Server (server.public_url)")
    ap.add_argument("--cafile", help="the certificate authority, when it is not in the store of this machine")
    ap.add_argument("--tenant", default="acme")
    ap.add_argument("--admin-user")
    ap.add_argument("--admin-password-file")
    ap.add_argument("--state", default="~/ubos-acceptance", help="the state directory (default ~/ubos-acceptance)")
    ap.add_argument("--key", help="the runner key that signs the report of `upgrade` (64 hexadecimal digits)")
    ap.add_argument("--simulated", help="mark the report as a dry run and say what is simulated")
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("people")
    p.add_argument("--people", required=True, help="the people file (people.example.json)")
    p = sub.add_parser("install")
    p.add_argument("--version", default="1.1.0", choices=["1.1.0", "2.0.0"])
    p = sub.add_parser("organisation")
    p.add_argument("--year", type=int, help="the leave year (default: the year of today, UTC)")
    p = sub.add_parser("hr-opening")
    p.add_argument("--ask-hr-password", action="store_true", help="HR changed the initial password: ask for it")
    sub.add_parser("service-principal")
    p = sub.add_parser("upgrade")
    p.add_argument("--version", default="2.0.0")
    p.add_argument("--ask-hr-password", action="store_true")
    p.add_argument("--report", help="default verify/reports/ph3-8/people/scn-608-upgrade-<time>.json")
    sub.add_parser("status")
    a = ap.parse_args()

    admin = kit.administrator(a)
    if not admin:
        sys.exit("the password of the administrator: set ACCEPT_ADMIN_PASSWORD or run at a terminal")
    api = kit.Api(a.url, a.tenant, a.cafile)
    state = State(a.state)
    s = Setup(api, admin, state)
    hr_password = None
    if getattr(a, "ask_hr_password", False):
        import getpass
        hr_password = getpass.getpass("password of the HR approver: ")
    started = time.time()
    if a.cmd == "people":
        s.people(read_people(a.people))
    elif a.cmd == "install":
        s.install(a.version)
    elif a.cmd == "organisation":
        s.organisation(a.year)
    elif a.cmd == "hr-opening":
        s.hr_opening(hr_password)
    elif a.cmd == "service-principal":
        s.service_principal()
    elif a.cmd == "status":
        print(json.dumps(s.status(), indent=1, ensure_ascii=False))
    elif a.cmd == "upgrade":
        try:
            result = s.upgrade(a.version, hr_password)
        except SystemExit as e:
            result = {"error": str(e)}
        rep = kit.report("8c", "SCN-608 — the upgrade of the leave Buk on production", ["EXIT-3-22"], started,
                         simulated=a.simulated, scenario="SCN-608", url=api.base, administrator=admin[0],
                         second_administrator=state.data.get("checker", {}).get("username"), upgrade=result)
        path = a.report or os.path.join(kit.REPORTS, "people", "scn-608-upgrade-%s.json" % kit.stamp())
        sys.exit(kit.finish(path, rep, a.key))


if __name__ == "__main__":
    main()

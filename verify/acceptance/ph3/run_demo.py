#!/usr/bin/env python3
"""The acceptance instance on the production host: the full-year demonstration and SCN-607
(PH-3 step 8d, DEC-131 item 4; EXIT-3-22 with its Phase note).

The `production` preset has no test clock. The demonstration of the sample year 2027 and
SCN-607 (annual grant and year-end carry-over) therefore run on an **acceptance instance**
on the same host: the same installed binary and the same PostgreSQL server, a separate
database and role, the `dev` preset for its test clock, a port of its own on the loopback
interface, not under the production systemd unit. The production deployment is not
touched.

  demo            create the role and the database of the acceptance instance, run
                  `buks/leave/demo/run.py --backend postgres --binary <installed binary>`
                  on it (the Server is started and stopped by the demonstration), keep its
                  report, and write a signed report: 97 of 97 checks and the three tables
                  equal to the expected results. The database is dropped at the end
                  (`--keep` leaves it).
  browser-start   start the acceptance instance for people: `leave` 2.0 and the sample
                  organisation on 1 January 2027 without the annual grant
                  (`verify/scenarios/web/setup.py --keep`), serving the web client. It
                  prints the address, how to reach it from another machine (an SSH tunnel:
                  the `dev` preset speaks plain HTTP and listens on the loopback interface
                  only) and the accounts. People then do SCN-607 in the browser
                  (`checklists/05-hr-zh.md`).
  clock           move the test clock of the running instance — the administrator's step
                  between the days of SCN-607 (there is no page for it):
                  `run_demo.py clock 2027-12-31T23:55:00.000000Z`
  browser-status  what the instance holds: the leave year, the balances, the requests
  browser-stop    read the evidence of SCN-607 from the instance (the leave year granted
                  and closed, every balance, the requests), write a signed report, stop the
                  instance and drop its database (`--keep` leaves both)
  teardown        stop what runs and drop every database and the role of the acceptance
                  instance

    python3 verify/acceptance/ph3/run_demo.py demo --key ~/ubos-acceptance/runner.key
    python3 verify/acceptance/ph3/run_demo.py browser-start
    python3 verify/acceptance/ph3/run_demo.py clock 2027-12-31T23:55:00.000000Z
    python3 verify/acceptance/ph3/run_demo.py browser-stop --key ~/ubos-acceptance/runner.key

Run it as an ordinary operator account that may `sudo -u postgres psql` (run `sudo -v`
first), not as root; the reports go to `verify/reports/ph3-8/demo/`. The state of the
instance (its role, its password, the address, the accounts) is kept in `--state`
(default `~/ubos-acceptance/demo`, mode 0700), outside the repository.
"""

import argparse
import datetime
import json
import os
import re
import secrets
import shutil
import signal
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import kit  # noqa: E402

check = kit.check
ROLE = "ubos_accept"
DEMO_DB, BROWSER_DB = "ubos_accept_demo", "ubos_accept_browser"
YEAR = 2027


class Instance:
    def __init__(self, a):
        self.a = a
        self.dir = os.path.abspath(os.path.expanduser(a.state))
        os.makedirs(self.dir, mode=0o700, exist_ok=True)
        self.path = os.path.join(self.dir, "instance.json")
        self.s = json.load(open(self.path, encoding="utf-8")) if os.path.exists(self.path) else {}

    def save(self):
        tmp = self.path + ".tmp"
        with open(os.open(tmp, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600), "w", encoding="utf-8") as fh:
            json.dump(self.s, fh, indent=1)
        os.replace(tmp, self.path)

    # ---- PostgreSQL, as its superuser over the local socket ----------------------------------
    def psql(self, sql, db="postgres"):
        cmd = ["psql"] + (["-h", self.a.pg_socket] if self.a.pg_socket else []) + [
            "-p", str(self.a.pg_port), "-d", db, "-v", "ON_ERROR_STOP=1", "-At", "-c", sql]
        r = subprocess.run(kit.as_user(self.a.pg_superuser) + cmd, capture_output=True, text=True, cwd="/")
        return r.returncode, (r.stdout + r.stderr).strip()

    def must(self, sql, db="postgres"):
        code, text = self.psql(sql, db)
        if code != 0:
            raise SystemExit("psql as %s: %s\n  (run `sudo -v` first, or pass --pg-superuser)" % (self.a.pg_superuser, text))
        return text

    def role(self):
        """The role of the acceptance instance: not a superuser, a member of ubos_app."""
        password = self.s.get("password") or secrets.token_hex(16)
        if self.must("SELECT count(*) FROM pg_roles WHERE rolname = 'ubos_app'") != "1":
            raise SystemExit("the role ubos_app does not exist: INSTALL.md section 3 creates it with the production database")
        if self.must("SELECT count(*) FROM pg_roles WHERE rolname = '%s'" % ROLE) == "1":
            self.must("ALTER ROLE %s LOGIN PASSWORD '%s'" % (ROLE, password))
        else:
            self.must("CREATE ROLE %s LOGIN PASSWORD '%s'" % (ROLE, password))
        self.must("GRANT ubos_app TO %s" % ROLE)
        self.s["password"] = password
        self.save()

    def database(self, name):
        self.role()
        if self.must("SELECT count(*) FROM pg_database WHERE datname = '%s'" % name) == "1":
            raise SystemExit("the database %s exists: an earlier run was kept — `run_demo.py teardown` drops it" % name)
        self.must("CREATE DATABASE %s OWNER %s" % (name, ROLE))
        return "host=%s port=%d user=%s dbname=%s" % (self.a.pg_host, self.a.pg_port, ROLE, name)

    def drop(self, name):
        self.psql("DROP DATABASE IF EXISTS %s WITH (FORCE)" % name)
        return self.must("SELECT count(*) FROM pg_database WHERE datname = '%s'" % name) == "0"

    def drop_role(self):
        left = self.must("SELECT count(*) FROM pg_database d JOIN pg_roles r ON r.oid = d.datdba WHERE r.rolname = '%s'" % ROLE)
        if left == "0":
            self.psql("DROP ROLE IF EXISTS %s" % ROLE)
        gone = self.must("SELECT count(*) FROM pg_roles WHERE rolname = '%s'" % ROLE) == "0"
        if gone:
            self.s.pop("password", None)
            self.save()
        return gone

    def env(self):
        return dict(os.environ, PGPASSWORD=self.s["password"])

    def facts(self):
        return {"postgresql": self.must("SHOW server_version"), "port": self.a.pg_port, "role": ROLE,
                "role_is_superuser": self.must("SELECT rolsuper FROM pg_roles WHERE rolname = '%s'" % ROLE) == "t",
                "production_database_present": self.must("SELECT count(*) FROM pg_database WHERE datname = 'ubos'") == "1"}


def binary_facts(a):
    r = subprocess.run([a.binary, "version"], capture_output=True, text=True)
    return {"path": a.binary, "version": r.stdout.strip().split(" ")[-1] if r.returncode == 0 else None,
            "sha256": kit.sha256(a.binary), "is_the_installed_binary": os.path.realpath(a.binary) == "/usr/local/bin/ubos-server"}


def forge_of(a):
    """`forge` is needed only when the archives of the Buk are older than their sources; the
    scripts called here ask for an existing file all the same."""
    for p in (a.forge, os.path.join(os.path.dirname(a.binary), "forge"), os.path.join(kit.ROOT, "target", "debug", "forge")):
        if p and os.path.exists(p):
            return p
    return a.binary


def archives_fresh():
    need = ["leave-1.0.0.buk", "leave-1.1.0.buk", "leave-2.0.0.buk", "publisher.json", "verifier.json",
            "leave-1.0.0.verification.json", "leave-1.1.0.upgrade.verification.json", "leave-2.0.0.upgrade.verification.json",
            "leave-2.0.0.verification.json"]
    missing = [n for n in need if not os.path.exists(os.path.join(kit.DIST, n))]
    if missing:
        return False, "missing in buks/leave/dist: %s" % ", ".join(missing)
    oldest = min(os.path.getmtime(os.path.join(kit.DIST, n)) for n in need)
    stale = any(os.path.getmtime(os.path.join(base, f)) > oldest for v in ("v1.0", "v1.1", "v2.0")
                for base, _, files in os.walk(os.path.join(kit.BUK, v)) for f in files)
    return (not stale), ("a source file of the Buk is newer than an archive: copy dist/ after the checkout "
                         "(or `touch buks/leave/dist/*` when the archives are those of this commit)" if stale else "")


def roots():
    out = {}
    for v in ("1.0.0", "1.1.0", "2.0.0"):
        with open(os.path.join(kit.DIST, "leave-%s.buk" % v), encoding="utf-8") as fh:
            out[v] = json.load(fh).get("root")
    return out


# ---- demo -------------------------------------------------------------------------------------

def demo(a, inst, started):
    ok, why = archives_fresh()
    if not ok and forge_of(a) == a.binary:
        raise SystemExit("run_demo: " + why)
    database = inst.database(DEMO_DB)
    stamp = kit.stamp()
    work = os.path.join(inst.dir, "demo-%s" % stamp)
    os.makedirs(work)
    raw = os.path.join(a.out, "leave-demo-postgres-%s.json" % stamp)
    log = os.path.join(a.out, "leave-demo-postgres-%s.log" % stamp)
    os.makedirs(a.out, exist_ok=True)
    cmd = [sys.executable, os.path.join(kit.ROOT, "buks", "leave", "demo", "run.py"), "--backend", "postgres",
           "--database", database, "--binary", a.binary, "--forge", forge_of(a), "--report", raw, "--work", work]
    print("== the full-year demonstration on the acceptance instance (database %s; about 5 to 15 minutes)" % DEMO_DB, flush=True)
    print("   " + " ".join(cmd), flush=True)
    t0 = time.time()
    code = None
    try:
        with open(log, "w", encoding="utf-8") as fh:
            p = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, env=inst.env())
            for line in p.stdout:
                fh.write(line)
                if not line.startswith("  ok"):
                    sys.stdout.write("   | " + line)
                    sys.stdout.flush()
            code = p.wait(timeout=a.timeout)
        rep = json.load(open(raw, encoding="utf-8")) if os.path.exists(raw) else {}
        cmp_ = rep.get("comparison", {})
        total = len(rep.get("checks", []))
        check("the demonstration ends with exit status 0 and the result pass", code == 0 and rep.get("result") == "pass",
              (code, rep.get("result"), rep.get("failure")))
        check("%d of %d checks of the demonstration pass (expected: %d of %d, EXIT-3-22 Phase note)"
              % (rep.get("passed", 0), total, a.expect_checks, a.expect_checks),
              total == a.expect_checks and rep.get("passed") == total and rep.get("failed") == 0,
              [c for c in rep.get("checks", []) if not c.get("ok")][:5] or (total, rep.get("failure")))
        for table in ("requests", "ledger", "balances"):
            c = cmp_.get(table, {})
            check("the %s of the sample year equal buks/leave/sample/expected-%s.csv (%s of %s rows)"
                  % (table, table, c.get("matched"), c.get("rows")), c and c.get("matched") == c.get("rows") and c.get("rows"), c)
        check("it ran on PostgreSQL with access computed from the policy set", rep.get("backend") == "postgres"
              and rep.get("access") == "policy", (rep.get("backend"), rep.get("access")))
        facts, binary = inst.facts(), binary_facts(a)
        check("the acceptance instance used the installed binary (%s, version %s) and the PostgreSQL server of the "
              "host (%s, port %d) with a role that is not a superuser and a database of its own"
              % (a.binary, binary["version"], facts["postgresql"], a.pg_port),
              binary["version"] and (binary["is_the_installed_binary"] or a.simulated) and not facts["role_is_superuser"],
              (binary, facts))
        archive_roots = roots()
        check("the archives it installed are those of buks/leave/dist (roots in the report)",
              all((rep.get("archives", {}).get(v) or {}).get("root") == archive_roots[v] for v in archive_roots),
              (rep.get("archives"), archive_roots))
    finally:
        dropped = None
        if not a.keep:
            dropped = inst.drop(DEMO_DB)
            role_gone = inst.drop_role()        # only when it owns no other database
            check("the database of the demonstration is dropped at the end%s" % (" and the role with it" if role_gone else ""),
                  dropped, "DROP DATABASE failed")
            shutil.rmtree(work, ignore_errors=True)
    files = [{"file": os.path.basename(raw), "bytes": os.path.getsize(raw), "sha256": kit.sha256(raw),
              "what": "the report of buks/leave/demo/run.py"}] if os.path.exists(raw) else []
    if os.path.exists(log):
        files.append({"file": os.path.basename(log), "bytes": os.path.getsize(log), "sha256": kit.sha256(log),
                      "what": "the output of the demonstration"})
    out = kit.report(
        "8d", "the full-year demonstration on the acceptance instance", ["EXIT-3-22"], started, simulated=a.simulated,
        subcommand="demo", scenario="VER-SCN-2300", instance={
            "preset": "dev (for its test clock)", "access": "policy", "database": DEMO_DB, "kept": bool(a.keep),
            "listens": "a free port of the loopback interface, chosen by the demonstration", "under_systemd": False,
            **facts}, binary=binary, archive_roots=archive_roots,
        demonstration={"result": rep.get("result"), "passed": rep.get("passed"), "failed": rep.get("failed"),
                       "checks": total, "expected_checks": a.expect_checks, "seconds": rep.get("seconds"),
                       "comparison": cmp_, "counts": rep.get("counts"), "failure": rep.get("failure"),
                       "wall_seconds": round(time.time() - t0, 1)},
        evidence=files)
    return kit.finish(os.path.join(a.out, "full-year-demo-%s.json" % stamp), out, a.key)


# ---- the instance for people (SCN-607 in the browser) -----------------------------------------

def alive(pid):
    try:
        os.kill(pid, 0)
        return True
    except (OSError, TypeError):
        return False


def browser_start(a, inst):
    if inst.s.get("browser") and alive(inst.s["browser"].get("setup_pid")):
        raise SystemExit("the instance runs already at %s (`run_demo.py browser-stop` ends it)" % inst.s["browser"]["info"]["url"])
    ok, why = archives_fresh()
    if not ok and forge_of(a) == a.binary:
        raise SystemExit("run_demo: " + why)
    web = a.web or next((d for d in ("/usr/local/share/ubos/web", os.path.join(kit.ROOT, "clients", "web", "dist"))
                         if os.path.exists(os.path.join(d, "index.html"))), None)
    if not web:
        raise SystemExit("no built web client: pass --web DIR (the directory web/ of the package)")
    database = inst.database(BROWSER_DB)
    work = os.path.join(inst.dir, "browser-%s" % kit.stamp())
    os.makedirs(work)
    info_file = os.path.join(work, "info.json")
    cmd = [sys.executable, os.path.join(kit.ROOT, "verify", "scenarios", "web", "setup.py"), "--backend", "postgres",
           "--database", database, "--date", "%d-01-01" % YEAR, "--no-grant", "--web", web, "--binary", a.binary,
           "--forge", forge_of(a), "--work", work, "--info", info_file, "--keep"]
    log = open(os.path.join(work, "setup.log"), "w")
    p = subprocess.Popen(cmd, stdout=log, stderr=subprocess.STDOUT, env=inst.env(), start_new_session=True)
    print("== starting the acceptance instance for SCN-607 (database %s; about a minute) …" % BROWSER_DB, flush=True)
    until = time.time() + a.timeout
    while not os.path.exists(info_file):
        if p.poll() is not None or time.time() > until:
            text = open(os.path.join(work, "setup.log")).read()[-3000:]
            if p.poll() is None:
                os.killpg(p.pid, signal.SIGTERM)
            inst.drop(BROWSER_DB)
            raise SystemExit("the instance did not start:\n" + text)
        time.sleep(1)
    info = json.load(open(info_file, encoding="utf-8"))
    inst.s["browser"] = {"setup_pid": p.pid, "work": work, "info": info, "web": web, "started": kit.now(),
                         "binary": binary_facts(a), "clock": [{"at": kit.now(), "set": info.get("date"), "by": "browser-start"}]}
    inst.save()
    port = kit.host_port(info["base"], 80)[1]
    hr = next(e for e in info["employees"] if e["id"] == info["hr_approver"])
    print("""
The acceptance instance runs (dev preset, test clock at %s, leave 2.0, the sample organisation
Harbor Lane Studio, no annual grant yet).

  address on this host      %s
  from another machine      ssh -N -L 8607:127.0.0.1:%d <account>@<this host>
                            then open  http://127.0.0.1:8607/app/  in the browser
  HR approver               %s — username %s, password %s
  employees                 e01 … e12 (the same password); Alice Zhang is e01, Chen Wei e03, Keiko Tanaka e11
  administrator             %s / %s (the clock: `run_demo.py clock <instant>`)

People now do SCN-607 by checklists/05-hr-zh.md. When they are done: `run_demo.py browser-stop`.
""" % (info.get("date"), info["url"], port, hr["name"], hr["username"], hr["password"],
       info["admin"]["username"], info["admin"]["password"]), flush=True)
    return 0


def running(inst):
    b = inst.s.get("browser")
    if not b or not alive(b.get("setup_pid")):
        raise SystemExit("no acceptance instance runs (`run_demo.py browser-start`)")
    info = b["info"]
    api = kit.Api(info["base"], info["tenant"])
    return b, info, api


def clock(a, inst):
    b, info, api = running(inst)
    at = a.instant if "T" in a.instant else a.instant + "T09:00:00.000000Z"
    if not re.fullmatch(r"\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\.\d{6}Z", at):
        raise SystemExit("an instant is written 2027-12-31T23:55:00.000000Z (or a day: 2027-01-04, which means 09:00 UTC)")
    token = api.sign_in(info["admin"]["username"], info["admin"]["password"])
    st, r, _ = api.http("POST", "/api/v1/admin/clock", {"set": at, "run": True}, token=token, timeout=1800)
    if st != 200:
        raise SystemExit("the clock: %s %s" % (st, json.dumps(r)[:600]))
    run = r.get("run", {})
    b["clock"].append({"at": kit.now(), "set": at, "now": r.get("now"), "timers_fired": (run.get("timers") or {}).get("fired"),
                       "schedules_fired": (r.get("schedules_fired") or 0) + (run.get("schedules_fired") or 0),
                       "quiescent": run.get("quiescent")})
    inst.save()
    print("the test clock is at %s; due work ran (timers fired %s, schedule slots %s, quiescent %s)"
          % (r.get("now"), b["clock"][-1]["timers_fired"], b["clock"][-1]["schedules_fired"], run.get("quiescent")))
    return 0


def read_instance(inst):
    """What the instance holds, read as the administrator and — the balances — as HR."""
    sys.path.insert(0, os.path.join(kit.ROOT, "verify", "scenarios", "server"))
    import scn_packages as sp
    b, info, api = running(inst)
    admin = sp.Ubtp(api, api.sign_in(info["admin"]["username"], info["admin"]["password"]))
    hr_e = next(e for e in info["employees"] if e["id"] == info["hr_approver"])
    hr = sp.Ubtp(api, api.sign_in(hr_e["username"], hr_e["password"]))

    def query(body):
        r = admin.send("query", dict(body, branch="main"))
        return r["body"].get("items", []) if r["type"] == "result" else []

    years = {str(x["body"].get("year")): {k: x["body"].get(k) for k in ("state", "granted_on", "closed_on")}
             for x in query({"query": {"from": "LeaveYear", "limit": 100}})}
    names = {e["object_id"]: e["id"] for e in info["employees"]}
    requests = [{"slug": x["slug"], "employee": names.get(x["body"].get("employee")), "state": x.get("state"),
                 "first_day": x["body"].get("first_day"), "last_day": x["body"].get("last_day"), "days": x["body"].get("days"),
                 "reason": x["body"].get("reason")} for x in query({"query": {"from": "LeaveRequest", "limit": 1000}})]
    balances, kinds = {}, {}
    for e in info["employees"]:
        for t in ("annual", "sick"):
            r = hr.mutate({"port": {"target": e["object_id"], "name": "balance", "params": {"leave_type": t}}})
            balances["%s %s" % (e["id"], t)] = r["body"]["result"]["fields"]["balance"] if r["type"] == "result" else None
            rows = query({"ledger": {"class": "LeaveEntry", "ledger_key": {"leave_type": t, "account": e["id"]}}})
            for row in rows:
                k = (row.get("body") or row).get("kind")
                kinds[k] = kinds.get(k, 0) + 1
    st, now, _ = api.http("GET", "/api/v1/admin/clock", token=api.sign_in(info["admin"]["username"], info["admin"]["password"]))
    return {"clock_now": now.get("now") if isinstance(now, dict) else None, "leave_years": years, "balances": balances,
            "ledger_entries_by_kind": kinds, "requests": requests}


def browser_status(a, inst):
    print(json.dumps(read_instance(inst), indent=1, ensure_ascii=False))
    return 0


def stop_instance(inst):
    b = inst.s.get("browser") or {}
    pid, server = b.get("setup_pid"), (b.get("info") or {}).get("pid")
    if alive(pid):
        try:
            os.killpg(pid, signal.SIGTERM)
        except OSError:
            os.kill(pid, signal.SIGTERM)
        for _ in range(60):
            if not alive(pid) and not alive(server):
                break
            time.sleep(0.5)
    if alive(server):
        os.kill(server, signal.SIGKILL)
    return not alive(pid) and not alive(server)


def browser_stop(a, inst, started):
    b, info, api = running(inst)
    state = read_instance(inst)
    y = state["leave_years"].get(str(YEAR), {})
    people = len(info["employees"])
    check("SCN-607 step 1: the annual grant of %d was posted (the leave year reads granted on %s; %s grant entries "
          "for %d employees and 2 leave types)" % (YEAR, y.get("granted_on"), state["ledger_entries_by_kind"].get("grant"), people),
          y.get("granted_on") == "%d-01-01" % YEAR and state["ledger_entries_by_kind"].get("grant") == people * 2, (y, state["ledger_entries_by_kind"]))
    check("SCN-607 step 3: the year %d was closed at its end (closed on %s)" % (YEAR, y.get("closed_on")),
          y.get("closed_on") == "%d-12-31" % YEAR, y)
    annual = {k: v for k, v in state["balances"].items() if k.endswith(" annual")}
    sick = {k: v for k, v in state["balances"].items() if k.endswith(" sick")}
    check("after the close no annual balance is above the carry-over limit of 5 days, and every sick balance is 0",
          len(annual) == people and all(isinstance(v, int) and 0 <= v <= 5 for v in annual.values())
          and all(v == 0 for v in sick.values()), state["balances"])
    pending = [r["slug"] for r in state["requests"] if r["state"] == "pending"]
    check("SCN-607 A1: no request of the year is left pending after the close (%d requests on the instance)"
          % len(state["requests"]), not pending, pending)
    stopped = dropped = None
    if not a.keep:
        stopped = stop_instance(inst)
        dropped = inst.drop(BROWSER_DB)
        check("the acceptance instance is stopped and its database dropped", stopped and dropped, (stopped, dropped))
        shutil.rmtree(b["work"], ignore_errors=True)
        inst.s.pop("browser", None)
        inst.save()
        inst.drop_role()
    out = kit.report(
        "8d", "SCN-607 on the acceptance instance (annual grant and year-end carry-over)", ["EXIT-3-22"], started,
        simulated=a.simulated, subcommand="browser-stop", scenario="SCN-607",
        done_by=a.done_by or "people in the browser (checklists/05-hr-zh.md); this report reads the instance afterwards",
        instance={"preset": "dev (for its test clock)", "access": "policy", "database": BROWSER_DB, "url": info["url"],
                  "started": b.get("started"), "kept": bool(a.keep), "under_systemd": False, "binary": b.get("binary"),
                  "organisation": "Harbor Lane Studio (buks/leave/sample), leave 2.0"},
        clock_steps=b.get("clock"), state=state)
    return kit.finish(os.path.join(a.out, "scn-607-instance-%s.json" % kit.stamp()), out, a.key)


def teardown(a, inst):
    stop_instance(inst)
    for name in (DEMO_DB, BROWSER_DB):
        print("database %s: %s" % (name, "dropped" if inst.drop(name) else "NOT dropped"))
    inst.s.pop("browser", None)
    inst.save()
    print("role %s: %s" % (ROLE, "dropped" if inst.drop_role() else "NOT dropped"))
    return 0


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--key", help="the runner key file that signs the reports")
    ap.add_argument("--out", default=os.path.join(kit.REPORTS, "demo"))
    ap.add_argument("--state", default="~/ubos-acceptance/demo")
    ap.add_argument("--simulated", help="mark the report as a dry run and say what is simulated")
    ap.add_argument("--binary", default="/usr/local/bin/ubos-server", help="the installed binary")
    ap.add_argument("--forge", help="forge, when the archives of the Buk have to be rebuilt (normally not)")
    ap.add_argument("--web", help="the built web client (default /usr/local/share/ubos/web)")
    ap.add_argument("--pg-superuser", default="postgres", help="the operating-system account of the PostgreSQL superuser")
    ap.add_argument("--pg-host", default="127.0.0.1")
    ap.add_argument("--pg-port", type=int, default=5432)
    ap.add_argument("--pg-socket", help="the socket directory of the server, when it is not the default one")
    ap.add_argument("--keep", action="store_true", help="keep the instance and its database")
    ap.add_argument("--timeout", type=int, default=7200)
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("demo")
    p.add_argument("--expect-checks", type=int, default=97, help="the number of checks of the demonstration (EXIT-3-22 Phase note)")
    sub.add_parser("browser-start")
    p = sub.add_parser("clock")
    p.add_argument("instant", help="2027-12-31T23:55:00.000000Z, or a day (09:00 UTC)")
    sub.add_parser("browser-status")
    p = sub.add_parser("browser-stop")
    p.add_argument("--done-by", help="who did the steps of SCN-607 (default: people in the browser)")
    sub.add_parser("teardown")
    a = ap.parse_args()
    a.binary = os.path.abspath(a.binary)
    started = time.time()
    inst = Instance(a)
    if a.cmd == "demo":
        return demo(a, inst, started)
    if a.cmd == "browser-start":
        return browser_start(a, inst)
    if a.cmd == "clock":
        return clock(a, inst)
    if a.cmd == "browser-status":
        return browser_status(a, inst)
    if a.cmd == "browser-stop":
        return browser_stop(a, inst, started)
    return teardown(a, inst)


if __name__ == "__main__":
    sys.exit(main())

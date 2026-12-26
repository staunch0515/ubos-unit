#!/usr/bin/env python3
"""A dry run of the PH-3 acceptance kit in a container (PH-3 step 8a, DEC-131 item 1).

It shows that the kit works; **it is not acceptance evidence**. The host is simulated the
way the step-6 operations harness simulates it (`verify/ops/ph3-6/run.py`, whose `Host`
and `install` are used here): a directory tree with an installation prefix, a new
PostgreSQL 16 cluster with WAL archiving, a certificate of a test authority, the node in
the `production` preset — and a stand-in for `systemctl`, because a container has no
systemd. The stand-in of this dry run restarts the node after a failure, as the unit does
(`Restart=on-failure`), so that the kill check of `verify-install` runs; every check that
goes through it is marked `simulated`.

Then the kit is run as the owner will run it, every report marked as a dry run:

  1. `check_host.py` (after-install)
  2. `run_host.py verify-install`
  3. `admin_setup.py` people, install (leave 1.1), organisation, hr-opening; two requests
     under 1.1 with `leave_1x.py` (one approved, one pending)
  4. `run_host.py drill`
  5. `admin_setup.py` service-principal, upgrade (SCN-608: 1.1 → 2.0 with data); then
     `run_host.py security` (`sec_2950.py`) — the security procedure VER-SEC-2950 on the `production`-preset node
     with `leave` 2.0 (DEC-132 item 3)
  6. `run_host.py upgrade` (the same build applied again)
  7. `run_host.py monitoring` — against a Prometheus and an Alertmanager started here from
     release binaries (`--prometheus-bin`, `--alertmanager-bin`); skipped without them
  8. `run_host.py tls-scan-import` of a `testssl.sh --jsonfile` scan made here
     (`--testssl`); skipped without it
  9. `run_demo.py demo` — the full-year demonstration on an acceptance instance on the
     PostgreSQL server of the simulated host
 10. `run_demo.py browser-start`, the steps of SCN-607 through the API (the dry run has no
     people: HR posts the grant, the clock moves to the year end, HR closes the year),
     `run_demo.py browser-stop`

Outputs: `verify/reports/ph3-8/dry-run/` (`host/`, `people/`, `demo/`, `security/`,
`summary.json`). With `--only security` the run makes the simulated host, steps 3 and 5
and nothing else, and writes `summary-security.json` beside the files of the last whole
run, which it leaves as they are.

    python3 verify/acceptance/ph3/dry_run.py --binary target/debug/ubos-server --web clients/web/dist \\
        [--prometheus-bin prometheus --alertmanager-bin alertmanager --testssl testssl.sh] [--skip demo,…]
        [--only security]
"""

import argparse
import json
import os
import shutil
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import kit  # noqa: E402
import run_host  # noqa: E402

SIM = ("container dry run of step 8a: a simulated host (directory tree, its own PostgreSQL 16 cluster, a test "
       "certificate authority, a stand-in for systemctl) — not acceptance evidence")
PEOPLE = {"organisation": "Dry-run organisation", "department": {"code": "ACC", "name": "Acceptance"}, "holidays": [],
          "people": [{"code": "A1", "role": "employee", "name": "Yuan Gong", "username": "yuangong"},
                     {"code": "A2", "role": "manager", "name": "Jing Li", "username": "jingli"},
                     {"code": "A3", "role": "head", "name": "Fu Zeren", "username": "fuzeren"},
                     {"code": "A4", "role": "hr", "name": "Ren Shi", "username": "renshi"}]}

NOTE = """# Container dry run of the PH-3 acceptance kit — not acceptance evidence

These files were written by `verify/acceptance/ph3/dry_run.py` in a cloud container on
%(at)s (PH-3 step 8a, DEC-131 item 1). They show that the kit works. **They are not
evidence for EXIT-3-21 or EXIT-3-22**: the host is simulated (a directory tree, a
PostgreSQL 16 cluster of its own, a certificate of a test authority, a stand-in for
`systemctl`, Prometheus and Alertmanager started for the run, a TLS scan from the same
machine), the build is a debug build, and no person took part — the steps of people were
made through the API. Every report carries `"simulated"` and `"acceptance_evidence": false`,
and is signed with a key made for the run.

Result of the run: %(result)s (%(passed)s of %(total)s checks of `summary.json`).

| Report | Checks | Result |
|---|---|---|
%(rows)s

The other files are the evidence files those reports name (the node's own restore-drill and
upgrade reports, the report and the output of the demonstration, the monitoring check).
The evidence of the acceptance itself goes to `../host/`, `../people/` and `../demo/`.
"""

ONLY_MARK = "## The security procedure VER-SEC-2950"
ONLY_NOTE = ONLY_MARK + """ (run of its own)

Written by `dry_run.py --only security` on %(at)s (DEC-132 item 3; run again after the fix
of finding SEC-2950-1, DEC-133, whose absence the report checks, and after the fix of
finding K-1 of the checklist rehearsal, DEC-135: the run withdraws the pending changes it
made and checks that those that wait after it are those that waited before): a simulated
host of its own, the administrator's set-up, two requests under 1.1, the upgrade to `leave` 2.0,
then `sec_2950.py`. Like everything here it is a rehearsal and **not acceptance
evidence**; the files above are those of the last whole run and were not made again.

Result: %(result)s (%(passed)s of %(total)s checks of `summary-security.json`).

| Report | Checks | Result |
|---|---|---|
%(rows)s

`security/*.md` is the same report for reading.
"""

STANDIN = r"""#!/bin/sh
# A stand-in for systemctl on the simulated host of the dry run (verify/acceptance/ph3/dry_run.py).
# The unit ubos-server is the installed binary with the configuration of the host, run as the
# service user and started again after a failure (Restart=on-failure), as
# crates/ubos-node/packaging/systemd/ubos-server.service does under systemd.
[ "$(id -u)" = 0 ] && exec runuser -u %(user)s -- "$0" "$@"
RUN="%(run)s"; PID="$RUN/ubos-server.pid"; N="$RUN/restarts"; STOP="$RUN/stop"
BIN="%(bin)s"; CFG="%(cfg)s"; LOG="%(log)s"
alive() { [ -f "$PID" ] && kill -0 "$(cat "$PID")" 2>/dev/null; }
cmd="$1"; shift
case "$cmd" in
  start)
    alive && exit 0
    rm -f "$STOP"; [ -f "$N" ] || echo 0 > "$N"
    nohup sh -c '
      while :; do
        "'"$BIN"'" --config "'"$CFG"'" >>"'"$LOG"'" 2>&1 &
        echo $! > "'"$PID"'"
        wait $!; code=$?
        [ -f "'"$STOP"'" ] && exit 0
        [ "$code" -eq 0 ] && exit 0
        echo $(( $(cat "'"$N"'") + 1 )) > "'"$N"'"
        sleep 1
      done' >/dev/null 2>&1 </dev/null &
    ;;
  stop)
    touch "$STOP"
    if alive; then
      kill "$(cat "$PID")"
      for i in $(seq 300); do alive || break; sleep 0.2; done
      alive && kill -9 "$(cat "$PID")"
    fi
    rm -f "$PID"
    ;;
  restart) "$0" stop "$@"; "$0" start "$@" ;;
  reload) alive && kill -HUP "$(cat "$PID")" ;;
  is-active) if alive; then echo active; else echo inactive; exit 3; fi ;;
  is-enabled)
    case "$1" in ubos-server|ubos-backup.timer|ubos-drill.timer) echo enabled ;; *) echo disabled; exit 1 ;; esac ;;
  show)
    shift
    while [ $# -gt 0 ]; do
      [ "$1" = "-p" ] && shift
      case "$1" in
        MainPID) echo "MainPID=$(alive && cat "$PID" || echo 0)" ;;
        NRestarts) echo "NRestarts=$(cat "$N" 2>/dev/null || echo 0)" ;;
        Restart) echo "Restart=on-failure" ;;
        User) echo "User=%(user)s" ;;
        ActiveState) echo "ActiveState=$(alive && echo active || echo inactive)" ;;
        ExecStart) echo "ExecStart={ path=$BIN ; argv[]=$BIN --config $CFG ; }" ;;
      esac
      shift
    done
    ;;
  *) echo "systemctl stand-in: unknown action $cmd" >&2; exit 2 ;;
esac
"""


def step(name):
    print("\n==== %s" % name, flush=True)


class Run:
    def __init__(self, a, h, key):
        self.a, self.h, self.key, self.results = a, h, key, []
        self.env = dict(os.environ, ACCEPT_ADMIN_USER=h.admin[0], ACCEPT_ADMIN_PASSWORD=h.admin[1], PYTHONUNBUFFERED="1")
        self.state = os.path.join(h.work, "acceptance-state")

    def kit(self, name, script, *args, env=None, timeout=7200):
        """Run a script of the kit; its exit status and its newest report."""
        cmd = [sys.executable, os.path.join(HERE, script)] + [str(x) for x in args]
        print("$ " + " ".join(cmd[1:]).replace(kit.ROOT + "/", ""), flush=True)
        t0 = time.time()
        r = subprocess.run(cmd, env=dict(self.env, **(env or {})), timeout=timeout)
        self.results.append({"step": name, "command": " ".join([script] + [str(x) for x in args]).replace(self.h.work, "<work>"),
                             "exit_status": r.returncode, "seconds": round(time.time() - t0, 1)})
        return r.returncode

    def host(self, name, sub, *args):
        h = self.h
        return self.kit(name, "run_host.py", "--key", self.key, "--out", os.path.join(self.a.out, "host"), "--simulated", SIM,
                        "--config", h.cfg, "--binary", h.bin, "--cafile", h.ca, "--run-as", "postgres",
                        "--systemctl-path", h.shim, sub, *args)

    def admin(self, name, *args, env=None):
        h = self.h
        return self.kit(name, "admin_setup.py", "--url", h.base, "--cafile", h.ca, "--state", self.state, "--key", self.key,
                        "--simulated", SIM, *args, env=env)

    def person(self, name, username, *args):
        h = self.h
        st = json.load(open(os.path.join(self.state, "state.json")))
        password = next(p["password"] for p in st["people"] if p["username"] == username)
        sub = args[0]
        return self.kit(name, "leave_1x.py", "--url", h.base, "--cafile", h.ca, "--state", self.state, sub, "--username", username,
                        *args[1:], env={"ACCEPT_PERSON_PASSWORD": password})

    def security(self, name, *args):
        """As on the host: `run_host.py security`, which runs `sec_2950.py` on the pending request P2."""
        h = self.h
        return self.kit(name, "run_host.py", "--key", self.key, "--out", os.path.join(self.a.out, "security"), "--simulated", SIM,
                        "--config", h.cfg, "--binary", h.bin, "--cafile", h.ca, "--run-as", "postgres", "--url", h.base,
                        "security", "--state", self.state, "--request", "a1-2", *args)

    def demo(self, name, sub, *args):
        h = self.h
        return self.kit(name, "run_demo.py", "--key", self.key, "--out", os.path.join(self.a.out, "demo"), "--simulated", SIM,
                        "--state", os.path.join(self.state, "demo"), "--binary", h.bin, "--web", h.web,
                        "--pg-port", h.pg_port, "--pg-socket", h.sock, sub, *args)


def monitoring_stack(a, h, procs):
    """Prometheus (and Alertmanager) of the dry run, with the files shipped with the node
    installed as INSTALL.md section 9 says; (prometheus URL, alertmanager URL, rule file)."""
    ops = run_host.load_ops()
    d = os.path.join(h.work, "monitoring")
    os.makedirs(os.path.join(d, "rules"))
    mon = os.path.join(kit.PACKAGING, "monitoring")
    rules = os.path.join(d, "rules", "ubos-alerts.yml")
    with open(rules, "w") as fh:
        fh.write(open(os.path.join(mon, "ubos-alerts.yml")).read().replace("${RUNBOOK_BASE}", "https://ops.example.com/ubos"))
    p_port, a_port = ops.free_port(), ops.free_port()
    am_url = None
    text = open(os.path.join(mon, "prometheus.yml")).read()
    text = text.replace("/etc/prometheus/rules/ubos-alerts.yml", rules).replace("127.0.0.1:9464", "127.0.0.1:%d" % h.metrics_port)
    # the dry run does not wait 30 s per scrape; the rules keep their `for:` durations
    text = text.replace("scrape_interval: 30s", "scrape_interval: 5s").replace("evaluation_interval: 30s", "evaluation_interval: 5s")
    if a.alertmanager_bin:
        am_url = "http://127.0.0.1:%d" % a_port
        text += "alerting:\n  alertmanagers:\n    - static_configs:\n        - targets: [\"127.0.0.1:%d\"]\n" % a_port
        cfg = os.path.join(d, "alertmanager.yml")
        with open(cfg, "w") as fh:
            fh.write("route:\n  receiver: none\nreceivers:\n  - name: none\n")
        procs.append(subprocess.Popen([a.alertmanager_bin, "--config.file", cfg, "--storage.path", os.path.join(d, "am"),
                                       "--web.listen-address", "127.0.0.1:%d" % a_port, "--cluster.listen-address", ""],
                                      stdout=open(os.path.join(d, "alertmanager.log"), "w"), stderr=subprocess.STDOUT))
    cfg = os.path.join(d, "prometheus.yml")
    with open(cfg, "w") as fh:
        fh.write(text)
    procs.append(subprocess.Popen([a.prometheus_bin, "--config.file", cfg, "--storage.tsdb.path", os.path.join(d, "tsdb"),
                                   "--web.listen-address", "127.0.0.1:%d" % p_port],
                                  stdout=open(os.path.join(d, "prometheus.log"), "w"), stderr=subprocess.STDOUT))
    url = "http://127.0.0.1:%d" % p_port
    until = time.time() + 60
    while time.time() < until:
        st, t = run_host.prom(url, "/api/v1/targets")
        up = [x for x in (t.get("data", {}).get("activeTargets", []) if st == 200 else []) if x.get("health") == "up"]
        if up:
            break
        time.sleep(1)
    return url, am_url, rules


def scn_607_by_api(h, state_dir):
    """The steps people do in the browser for SCN-607, through the API: the dry run has no people."""
    sys.path.insert(0, os.path.join(kit.ROOT, "verify", "scenarios", "server"))
    import scn_packages as sp
    info = json.load(open(os.path.join(state_dir, "demo", "instance.json")))["browser"]["info"]
    api = kit.Api(info["base"], info["tenant"])
    hr_e = next(e for e in info["employees"] if e["id"] == info["hr_approver"])
    hr = sp.Ubtp(api, api.sign_in(hr_e["username"], hr_e["password"]))
    year = "1eafe000-0000-4000-8000-00%010d" % 2027
    r = hr.mutate({"port": {"target": year, "name": "grant", "params": {}}})
    kit.check("SCN-607 by API: HR posts the annual grant of 2027 (24 grants)", r["type"] == "result" and r["body"]["result"] == 24, r)
    again = hr.mutate({"port": {"target": year, "name": "grant", "params": {}}})
    kit.check("SCN-607 A2 by API: the grant run a second time posts nothing", again["type"] == "result"
              and again["body"]["result"] == 0, again)
    return hr, year


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--binary", default=os.path.join(kit.ROOT, "target", "debug", "ubos-server"))
    ap.add_argument("--web", default=os.path.join(kit.ROOT, "clients", "web", "dist"))
    ap.add_argument("--work")
    ap.add_argument("--out", default=os.path.join(kit.REPORTS, "dry-run"))
    ap.add_argument("--pg-bin")
    ap.add_argument("--prometheus-bin")
    ap.add_argument("--alertmanager-bin")
    ap.add_argument("--testssl", help="testssl.sh")
    ap.add_argument("--skip", default="", help="steps to leave out, comma-separated: people, drill, upgrade, monitoring, tls, "
                    "demo, scn607, security")
    ap.add_argument("--only", choices=["security"], help="security: the simulated host, steps 3 and 5 with sec_2950.py, "
                    "nothing else; the files of the last whole run are kept")
    ap.add_argument("--hold", help="before the simulated host is stopped, wait until this file exists (to try commands)")
    ap.add_argument("--expect-checks", type=int, default=97)
    ap.add_argument("--keep", action="store_true", help="keep the simulated host")
    a = ap.parse_args()
    skip = set(x for x in a.skip.split(",") if x)
    if a.only == "security":
        skip |= {"drill", "upgrade", "monitoring", "tls", "demo", "scn607"}
    a.work = a.work or "/var/tmp/ubos-ph3-8a-dry-%d" % os.getpid()
    if os.path.exists(a.work):
        sys.exit("%s exists" % a.work)
    os.makedirs(a.work)
    for sub in ("host", "people", "demo", "security"):
        os.makedirs(os.path.join(a.out, sub), exist_ok=True)
    # a partial run writes the reports of the steps it repeats to its work directory
    part_out = os.path.join(a.work, "out") if a.only else a.out
    started = time.time()
    ops = run_host.load_ops()
    h = ops.Host(a)
    procs, run = [], None
    key = os.path.join(a.work, "dry-run-runner.key")
    with open(os.open(key, os.O_WRONLY | os.O_CREAT, 0o600), "w") as fh:
        fh.write(os.urandom(32).hex() + "\n")
    try:
        step("the simulated host: installation by INSTALL.md sections 2-7 (verify/ops/ph3-6/run.py)")
        steps, t0 = [], time.time()
        if not ops.install(h, a.binary, steps):
            raise SystemExit("the simulated installation failed")
        install_seconds = round(time.time() - t0, 1)
        # the stand-in of the dry run replaces the one of the harness: it restarts after a failure
        h.systemctl("stop")
        with open(os.path.join(h.shim, "systemctl"), "w") as fh:
            fh.write(STANDIN % {"user": "postgres" if ops.IS_ROOT else os.environ.get("USER", ""), "run": h.run_dir,
                                "bin": h.bin, "cfg": h.cfg, "log": h.log})
        h.own()
        h.systemctl("start")
        kit.check("the simulated host is installed and the node is ready under the stand-in for systemctl",
                  h.ready(120).get("status") == "ready", ops.tail(h.log), simulated=True)
        run = Run(a, h, key)
        os.makedirs(run.state, mode=0o700)

        step("1. host check")
        run.kit("host check", "check_host.py", "--stage", "after-install", "--key", key, "--out", os.path.join(part_out, "host"),
                "--simulated", SIM, "--binary", h.bin, "--web", h.web, "--config", h.cfg, "--port", h.port,
                "--metrics-port", h.metrics_port, "--pg-port", h.pg_port, "--data-dir", h.pg_data, "--backup-dir", h.backups,
                "--min-disk-gb", 10)
        if not a.only:
            step("2. run_host.py verify-install")
            run.host("verify-install", "verify-install")

        if "people" not in skip:
            step("3. the administrator's set-up: people, leave 1.1, the organisation, the opening by HR; requests under 1.1")
            people = os.path.join(a.work, "people.json")
            with open(people, "w") as fh:
                json.dump(PEOPLE, fh)
            run.admin("people", "people", "--people", people)
            run.admin("install leave 1.1", "install", "--version", "1.1.0")
            run.admin("organisation", "organisation")
            run.admin("hr-opening", "hr-opening")
            year = time.gmtime().tm_year
            # two periods late in the leave year of today (days of December that are business days)
            import datetime
            days = [d for d in (datetime.date(year, 12, n) for n in range(31, 20, -1)) if d.weekday() < 5
                    and d > datetime.datetime.now(datetime.timezone.utc).date()]
            if len(days) >= 3:
                run.person("1.1: request W1 (approved under 1.1)", "yuangong", "request", "--type", "annual",
                           "--first", days[2], "--last", days[1] if (days[1] - days[2]).days == 1 else days[2], "--reason", "vacation")
                run.person("1.1: the manager approves W1", "jingli", "approve", "--request", "a1-1")
                run.person("1.1: request W2 (pending at the upgrade)", "yuangong", "request", "--type", "annual",
                           "--first", days[0], "--last", days[0], "--reason", "family")
            else:
                kit.check("requests under 1.1: the leave year of today has business days left", None,
                          "fewer than 3 business days are left in %d" % year)
        if "drill" not in skip:
            step("4. run_host.py drill")
            run.host("drill", "drill")
        if "people" not in skip:
            step("5. SCN-608: the service principal, the upgrade 1.1 → 2.0")
            run.admin("service-principal", "service-principal")
            run.admin("SCN-608 upgrade", "upgrade", "--report", os.path.join(part_out, "people", "scn-608-upgrade-%s.json" % kit.stamp()))
            if "security" not in skip:
                step("5b. run_host.py security (sec_2950.py): VER-SEC-2950 on the production-preset node with leave 2.0")
                run.security("VER-SEC-2950 security procedure")
        if "upgrade" not in skip:
            step("6. run_host.py upgrade (the same build applied again)")
            run.host("upgrade", "upgrade")
        if "monitoring" not in skip:
            step("7. run_host.py monitoring")
            if a.prometheus_bin:
                url, am, rules = monitoring_stack(a, h, procs)
                args = ["--prometheus", url, "--rules", rules] + (["--alertmanager", am] if am else [])
                run.host("monitoring", "monitoring", *args)
            else:
                print("skipped: no --prometheus-bin", flush=True)
                run.results.append({"step": "monitoring", "skipped": "no Prometheus binary on this machine"})
        if "tls" not in skip:
            step("8. run_host.py tls-scan-import")
            if a.testssl:
                scan = os.path.join(a.work, "testssl-localhost.json")
                r = subprocess.run(["bash", a.testssl, "--quiet", "--color", "0", "--warnings", "batch", "-p", "-S",
                                    "--add-ca", h.ca, "--jsonfile", scan, "localhost:%d" % h.port],
                                   capture_output=True, text=True, timeout=1200)
                print(r.stdout[-1500:], flush=True)
                if not os.path.exists(scan):
                    print("skipped: testssl.sh made no scan: %s" % (r.stdout + r.stderr).strip()[-300:], flush=True)
                    run.results.append({"step": "tls-scan-import", "skipped": "testssl.sh made no scan on this machine"})
                    scan = None
                run.kit("tls-scan-import", "run_host.py", "--key", key, "--out", os.path.join(a.out, "host"), "--simulated", SIM,
                        "tls-scan-import", scan, "--host", "localhost", "--scanned-from", "the same container (dry run)",
                        "--private-ca") if scan else None
            else:
                print("skipped: no --testssl", flush=True)
                run.results.append({"step": "tls-scan-import", "skipped": "no testssl.sh on this machine"})
        if "demo" not in skip:
            step("9. run_demo.py demo")
            run.demo("full-year demonstration", "demo", "--expect-checks", a.expect_checks)
        if "scn607" not in skip:
            step("10. run_demo.py browser-start, SCN-607 through the API, browser-stop")
            if run.demo("browser-start", "browser-start") == 0:
                hr, year = scn_607_by_api(h, run.state)
                run.demo("clock to the year end", "clock", "2027-12-31T23:55:00.000000Z")
                r = hr.mutate({"port": {"target": year, "name": "close", "params": {}}})
                kit.check("SCN-607 by API: HR closes the year 2027 (24 balances closed)",
                          r["type"] == "result" and r["body"]["result"] == 24, r)
                run.demo("browser-stop", "browser-stop", "--done-by", "the dry run, through the API (no people in a container)")
            run.demo("teardown", "teardown")
    finally:
        if a.hold:
            print("holding the simulated host until %s exists: %s (cafile %s, state %s, admin %s)"
                  % (a.hold, h.base, h.ca, run.state if run else None, h.admin), flush=True)
            while not os.path.exists(a.hold):
                time.sleep(2)
        for p in procs:
            p.terminate()
        try:
            h.systemctl("stop")
            h.pg_ctl("-m", "fast", "-w", "stop")
        except Exception as e:  # noqa: BLE001
            print("stop: %s" % e)
        results = run.results if run else []
        failed = [r for r in results if r.get("exit_status") not in (0, None)]
        for r in results:
            if "exit_status" in r:
                kit.check("%s: exit status 0" % r["step"], r["exit_status"] == 0, r)
        reports = []
        for base, _, files in sorted(os.walk(os.path.join(a.out, "security") if a.only else a.out)):
            for f in sorted(files):
                p = os.path.join(base, f)
                if f.endswith(".json") and not f.startswith("summary"):
                    try:
                        doc = json.load(open(p, encoding="utf-8"))
                    except ValueError:
                        continue
                    if isinstance(doc, dict) and doc.get("kit") == "ph3-acceptance":
                        reports.append({"file": os.path.relpath(p, a.out), "pass": doc.get("pass"),
                                        "checks": "%s of %s" % (doc.get("checks_passed"), doc.get("checks_total")),
                                        "not_run": doc.get("checks_not_run"), "signature_valid": kit.verified(doc),
                                        "simulated": bool(doc.get("simulated"))})
        kit.check("every report of the dry run carries a valid signature and is marked simulated",
                  reports and all(r["signature_valid"] and r["simulated"] for r in reports), reports)
        rep = kit.report("8a", "dry run of the acceptance kit in a container"
                         + (" — the security procedure only" if a.only else ""), [], started, simulated=SIM,
                         steps=results, reports=reports, skipped=sorted(skip), only=a.only,
                         simulated_installation_seconds=locals().get("install_seconds"),
                         binary={"path": a.binary, "sha256": kit.sha256(a.binary)})
        code = kit.finish(os.path.join(a.out, "summary-security.json" if a.only else "summary.json"), rep, key)
        rows = "\n".join("| `%s` | %s | %s |" % (r["file"], r["checks"], "pass" if r["pass"] else "FAIL") for r in reports)
        readme = os.path.join(a.out, "README.md")
        if a.only:
            # the note of the last whole run stays; the section of this partial run is replaced
            old = open(readme, encoding="utf-8").read() if os.path.exists(readme) else ""
            with open(readme, "w", encoding="utf-8") as fh:
                fh.write(old.split(ONLY_MARK)[0].rstrip("\n") + "\n\n" + ONLY_NOTE % {
                    "at": rep["at"], "result": "pass" if rep["pass"] else "FAIL", "passed": rep["checks_passed"],
                    "total": rep["checks_total"], "rows": rows})
        else:
            with open(readme, "w", encoding="utf-8") as fh:
                fh.write(NOTE % {"at": rep["at"], "result": "pass" if rep["pass"] else "FAIL",
                                 "passed": rep["checks_passed"], "total": rep["checks_total"], "rows": rows})
        if not a.keep:
            shutil.rmtree(a.work, ignore_errors=True)
    sys.exit(code if not failed else 1)


if __name__ == "__main__":
    main()

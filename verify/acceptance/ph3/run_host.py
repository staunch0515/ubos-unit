#!/usr/bin/env python3
"""The runner of the real production host (PH-3 step 8b, DEC-131 item 2; EXIT-3-21).

Run on the host *after* the operator installed the node by
`crates/ubos-node/packaging/INSTALL.md` — the installation itself stays manual, because it
is the timed trial of NR-OPER-001 (the operator fills in
`checklists/installation-timing-sheet-zh.md`). Each subcommand checks one part of
EXIT-3-21 on the real host and writes a signed JSON report under
`verify/reports/ph3-8/host/`:

  verify-install    the `production` preset is in force — the endpoint speaks TLS 1.3 and
                    nothing weaker with a certificate that verifies for its name, access is
                    computed from the policy set (no anonymous access), there is no test
                    clock, the self-checks report no error — and systemd runs the unit,
                    has it enabled with the backup and drill timers, and starts the node
                    again after its process is killed (FR-OPS-014, NR-SEC-004)
  drill             a base backup and a restore drill with `ubos-server drill`: the heads of
                    every VAE equal the recorded ones; the signed drill report is kept
                    (FR-OPS-023, MET-OPS-022)
  upgrade           the in-place upgrade with `ubos-server upgrade --binary`: to the newer
                    build the owner provides, or — when there is none — the installed build
                    applied again, which the report says (FR-OPS-034)
  monitoring        the metrics endpoint is scraped by the Prometheus of the host, the alert
                    rules shipped with the node are loaded, and one alert fires: the kit
                    stops the service, waits until `UbosNodeDown` fires (and reaches
                    Alertmanager, when its address is given), starts the service and waits
                    until the alert is resolved (NR-OBS-002, FR-OPS-043, NR-OPER-004)
  tls-scan-import   the result of a third-party TLS scan made from another machine — SSL
                    Labs (JSON of its API) or `testssl.sh --jsonfile` — is imported and
                    checked: TLS 1.3 only (NR-SEC-004)
  security          VER-SEC-2950 as one procedure (EXIT-3-18, DEC-132 item 3): `sec_2950.py`
                    is run with the configuration and the binary of the host — every port,
                    every direct write and every package operation for every role and for a
                    principal without grants, compared with the policy set; the security
                    report with MET-SEC-021 goes to `verify/reports/ph3-8/security/`. After
                    the upgrade of the Buk to 2.0, on a pending request (`--request`)

Run it as root (sudo): it reads `/etc/ubos/ubos.toml`, stops and starts the service, kills
the process of the node once, and runs `ubos-server` as the service user (`--run-as`,
default `ubos`). The administrator's password is asked at the terminal (or read from
`ACCEPT_ADMIN_PASSWORD`); it is not written anywhere.

    sudo python3 verify/acceptance/ph3/run_host.py verify-install --key ~/ubos-acceptance/runner.key
    sudo python3 verify/acceptance/ph3/run_host.py drill          --key ~/ubos-acceptance/runner.key
    sudo python3 verify/acceptance/ph3/run_host.py upgrade [--binary ./ubos-server-<new>/bin/ubos-server] --key …
    sudo python3 verify/acceptance/ph3/run_host.py monitoring [--alertmanager http://127.0.0.1:9093] --key …
         python3 verify/acceptance/ph3/run_host.py tls-scan-import scan.json --host ubos.example.com --key …
    sudo python3 verify/acceptance/ph3/run_host.py security --request a1-2 --key …

The pieces of the step-6 operations harness are reused: the restore drill is checked by
`drill()` of `verify/ops/ph3-6/run.py`, the monitoring files by
`crates/ubos-node/ops/monitoring_check.py`.

`--simulated TEXT` marks a report as a dry run (the container of step 8a has no systemd):
such a report is not acceptance evidence.
"""

import argparse
import importlib.util
import json
import os
import re
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import kit  # noqa: E402

check = kit.check
UPGRADE_STEPS = ["new version", "configuration", "base backup", "node stopped", "restore point", "migrations", "install",
                 "verification", "start"]


class Host:
    """The installed deployment: its configuration, its binary, its service."""

    def __init__(self, a):
        self.a = a
        self.cfg_path, self.bin = a.config, a.binary
        self.user = a.run_as or None
        self.cfg = kit.load_config(a.config)
        server = self.cfg.get("server", {})
        self.url = (a.url or server.get("public_url") or "").rstrip("/")
        self.host, self.port = kit.host_port(self.url, 443)
        self.tenant = server.get("tenant", "acme")
        self.backups = self.cfg.get("backup", {}).get("dir", "/var/backups/ubos")
        m = self.cfg.get("telemetry", {}).get("metrics_listen", "127.0.0.1:9464")
        self.metrics_url = a.metrics_url or "http://%s/metrics" % m
        self.api = kit.Api(self.url, self.tenant, a.cafile)
        self.simulated = a.simulated
        self.token = None

    def ubos(self, *args, user=None, timeout=3600):
        return kit.run([self.bin] + list(args), user=self.user if user is None else user, timeout=timeout,
                       path_first=self.a.systemctl_path)

    def systemctl(self, *args):
        r = kit.run(["systemctl"] + list(args), path_first=self.a.systemctl_path, timeout=300)
        return r.returncode, (r.stdout + r.stderr).strip()

    def show(self, *props):
        code, text = self.systemctl("show", self.a.service, *[x for p in props for x in ("-p", p)])
        return dict(line.split("=", 1) for line in text.splitlines() if "=" in line) if code == 0 else {}

    def admin(self):
        """The token of the administrator, or None (asked once)."""
        if self.token is None:
            who = None if self.a.no_admin else kit.administrator(self.a)
            try:
                self.token = self.api.sign_in(*who) if who else False
                self.admin_name = who[0] if who else None
            except SystemExit as e:
                print("  " + str(e), flush=True)
                self.token = False
        return self.token or None

    def metrics(self):
        return kit.fetch(self.metrics_url)

    def version(self, binary=None):
        r = kit.run([binary or self.bin, "version"], user=self.user if not binary else None, timeout=60)
        return r.stdout.strip().split(" ")[-1] if r.returncode == 0 and r.stdout.startswith("ubos-server ") else None


def common(h):
    return {"url": h.url, "service": h.a.service, "config": h.cfg_path, "binary": h.bin,
            "binary_sha256": kit.sha256(h.bin) if os.path.exists(h.bin) else None, "version": h.version()}


# ---- verify-install ---------------------------------------------------------------------------

def verify_install(h, out):
    a, sim = h.a, bool(h.a.simulated)
    server = h.cfg.get("server", {})
    r = h.ubos("check-config", h.cfg_path)
    check("the configuration %s names the production preset and `ubos-server check-config` accepts it" % h.cfg_path,
          server.get("preset") == "production" and r.returncode == 0 and "dev" not in h.cfg, (server.get("preset"), r.stdout + r.stderr))
    check("the VAE is acme, the authority the leave Buk is built for", server.get("vae") == "acme", server.get("vae"))
    ready = h.api.ready(60)
    check("the node is ready over TLS at %s: preset production, access policy" % h.url,
          ready.get("status") == "ready" and ready.get("preset") == "production" and ready.get("access") == "policy", ready)

    # the transport: TLS 1.3 only, a certificate that verifies for the name
    tls = kit.tls_probe(h.host, h.port, a.cafile)
    weak = [n for n in ("TLS 1.0", "TLS 1.1", "TLS 1.2") if tls[n]["established"]]
    offered = [n for n in ("TLS 1.0", "TLS 1.1", "TLS 1.2") if not tls[n]["client_cannot_offer"]]
    check("the endpoint accepts TLS 1.3 with a certificate that verifies for %s, and refuses TLS 1.2 (offered by this "
          "host and refused: %s)" % (h.host, ", ".join(offered)),
          tls["TLS 1.3"]["established"] and str(tls["TLS 1.3"]["verify"]).startswith("0 ") and not weak and "TLS 1.2" in offered, tls)
    cert = kit.certificate_facts(h.host, h.port, a.cafile)
    check("the certificate is issued by a certificate authority (not self-signed): %s" % cert.get("issuer"),
          cert.get("subject") and not cert.get("self_signed"), cert)
    answer = b""
    try:
        s = socket.create_connection((h.host, h.port), timeout=10)
        s.sendall(b"GET /readyz HTTP/1.1\r\nHost: %s\r\nConnection: close\r\n\r\n" % h.host.encode())
        s.settimeout(15)
        answer = s.recv(200)
        s.close()
    except OSError:
        pass
    check("plain HTTP on the endpoint gets no HTTP answer", not answer.startswith(b"HTTP/"), answer)

    # access by policy, no test clock
    st, r, _ = h.api.http("GET", "/api/v1/acme/Policy")
    check("a request without a credential is refused (403 IAM.DENIED): no anonymous access",
          st == 403 and isinstance(r, dict) and r.get("code") == "IAM.DENIED", (st, r))
    token = h.admin()
    selfchecks = {}
    if token:
        st, r, _ = h.api.http("POST", "/api/v1/admin/clock", {"set": "2027-01-01T00:00:00.000000Z"}, token=token)
        check("the test clock is refused, for the administrator too (LOGIC.NOT_AVAILABLE)",
              isinstance(r, dict) and r.get("code") == "LOGIC.NOT_AVAILABLE", (st, r))
        # the self-checks run every selfcheck.interval_secs: after a start the first round may be due yet
        until = time.time() + 2 * int(h.cfg.get("selfcheck", {}).get("interval_secs", 60)) + 30
        while True:
            st, hl, _ = h.api.http("GET", "/api/v1/admin/health", token=token)
            selfchecks = {c.get("check"): c.get("status") for c in (hl.get("selfchecks") or [])} if st == 200 else {}
            if selfchecks or st != 200 or time.time() > until:
                break
            time.sleep(5)
        check("the self-checks of the node ran and none reports an error (%s)" % ", ".join(sorted(selfchecks)),
              st == 200 and selfchecks and "error" not in selfchecks.values(), (st, hl))
    else:
        detail = "no administrator credential: set ACCEPT_ADMIN_PASSWORD or answer the question"
        check("the test clock is refused, for the administrator too (LOGIC.NOT_AVAILABLE)", None if a.no_admin else False, detail)
        check("the self-checks of the node ran and none reports an error", None if a.no_admin else False, detail)
    env = "/etc/ubos/ubos.env"
    leaked = [n for n in ("UBOS_ADMIN", "UBOS_FAULT_AFTER_STEP", "UBOS_FAULT_BUK_SIGNATURE")
              if os.path.exists(env) and re.search(r"^\s*%s=" % n, open(env).read(), re.M)]
    check("no development switch is set for the service (%s)" % env, not leaked, leaked)

    # systemd: the unit runs the node, is enabled, and restarts it after a kill
    note = " (stand-in for systemctl)" if sim else ""
    code, active = h.systemctl("is-active", a.service)
    check("systemd runs the unit %s (is-active)%s" % (a.service, note), code == 0, active, simulated=sim)
    code, enabled = h.systemctl("is-enabled", a.service)
    check("the unit is enabled: it starts with the host%s" % note, code == 0 and enabled.splitlines()[0] == "enabled", enabled, simulated=sim)
    props = h.show("MainPID", "NRestarts", "Restart", "User", "ExecStart", "ActiveState")
    check("the unit runs `%s --config %s` as the service user %s with Restart=on-failure%s" % (h.bin, h.cfg_path, a.run_as, note),
          props.get("Restart") == "on-failure" and props.get("User") == a.run_as and h.bin in props.get("ExecStart", "")
          and h.cfg_path in props.get("ExecStart", ""), props, simulated=sim)
    timers = {}
    for t in ("ubos-backup.timer", "ubos-drill.timer"):
        code, text = h.systemctl("is-enabled", t)
        timers[t] = text.splitlines()[0] if text else str(code)
    check("the timers of the daily base backup and of the monthly restore drill are enabled%s" % note,
          all(v == "enabled" for v in timers.values()), timers, simulated=sim)
    restart = {}
    if a.no_kill:
        check("after its process is killed, systemd starts the node again", None, "--no-kill")
    else:
        pid, before = int(props.get("MainPID") or 0), int(props.get("NRestarts") or 0)
        t0 = time.time()
        if pid > 1:
            os.kill(pid, signal.SIGKILL)
        now, new = {}, 0
        while time.time() - t0 < 120:
            now = h.show("MainPID", "NRestarts", "ActiveState")
            new = int(now.get("MainPID") or 0)
            if new > 1 and new != pid and h.api.ready(3).get("status") == "ready":
                break
            time.sleep(1)
        seconds = round(time.time() - t0, 1)
        ready = h.api.ready(5)
        restart = {"killed_pid": pid, "signal": "SIGKILL", "new_pid": new, "seconds_until_ready": seconds,
                   "restarts_before": before, "restarts_after": int(now.get("NRestarts") or 0)}
        check("after its process (pid %d) is killed, systemd starts the node again by itself: a new process, ready "
              "after %.0f s%s" % (pid, seconds, note),
              pid > 1 and new > 1 and new != pid and ready.get("status") == "ready"
              and restart["restarts_after"] > before, (restart, ready), simulated=sim)
    return kit.report("8b", "verify-install — the production preset and the service on the host", ["EXIT-3-21"], h.started,
                      simulated=h.simulated, subcommand="verify-install", requirements=["FR-OPS-014", "NR-SEC-004"],
                      deployment=common(h), readiness=ready, transport=tls, certificate=cert, selfchecks=selfchecks,
                      systemd={"unit": props, "timers": timers, "restart_after_kill": restart,
                               "simulated": "a stand-in for systemctl" if sim else None},
                      administrator=getattr(h, "admin_name", None))


# ---- drill ------------------------------------------------------------------------------------

def load_ops():
    """The step-6 operations harness as a module (`verify/ops/ph3-6/run.py`)."""
    spec = importlib.util.spec_from_file_location("ops_ph3_6", os.path.join(kit.ROOT, "verify", "ops", "ph3-6", "run.py"))
    ops = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(ops)
    ops.check = kit.check          # its checks are recorded with those of the kit
    return ops


class OpsHost:
    """What `drill()` of the operations harness asks of a host, on the real one."""

    def __init__(self, h, work):
        self.h, self.cfg, self.work = h, h.cfg_path, work
        url = kit.secret_ref(h.cfg.get("database", {}).get("url")) or ""
        m = re.search(r"port=(\d+)", url)
        self.pg_port = int(m.group(1)) if m else 5432

    def ubos(self, *args, **kw):
        return self.h.ubos(*args)

    def ready(self, seconds=60):
        return self.h.api.ready(seconds)

    def own(self):
        if kit.IS_ROOT and self.h.user:
            subprocess.run(["chown", "-R", self.h.user, self.work], check=True)


def drill(h, out):
    ops = load_ops()
    work = h.a.work or os.path.join(h.backups, "acceptance-drill-%s" % kit.stamp())
    os.makedirs(work, exist_ok=True)
    oh = OpsHost(h, work)
    oh.own()
    try:
        path = ops.drill(oh)        # a base backup, the drill, the report, its signature, a changed report
    finally:
        shutil.rmtree(work, ignore_errors=True)
    summary = ops.REPORT.get("drill", {})
    files = []
    if path and os.path.exists(path):
        files.append(dict(kit.evidence_file(path, out, "restore-drill-report-%s" % os.path.basename(path)),
                          what="the report `ubos-server drill` signed with the key derived from the backup key",
                          original=path, public_key=summary.get("public_key")))
    check("the signed report of the drill is kept beside this report", bool(files), path)
    return kit.report("8b", "restore drill on the host", ["EXIT-3-21"], h.started, simulated=h.simulated,
                      subcommand="drill", requirements=["FR-OPS-023", "MET-OPS-022"], deployment=common(h),
                      drill=summary, evidence=files)


# ---- upgrade ----------------------------------------------------------------------------------

def buk_item(h):
    token = h.admin()
    if not token:
        return None
    st, r, _ = h.api.http("GET", "/api/v1/admin/buks/item?buk=leave", token=token)
    return {k: r.get(k) for k in ("status", "version", "archive_root")} if st == 200 and isinstance(r, dict) else {"status": st}


def upgrade(h, out):
    a = h.a
    before_version, before_sha = h.version(), kit.sha256(h.bin)
    tmp = None
    if a.new_binary:
        new = os.path.abspath(a.new_binary)
    else:
        # no newer build: the installed build is applied again, from a copy
        tmp = tempfile.mkdtemp(prefix="ubos-upgrade-")
        os.chmod(tmp, 0o755)
        new = os.path.join(tmp, "ubos-server")
        shutil.copy2(h.bin, new)
    new_version, new_sha = h.version(new), kit.sha256(new)
    same = new_sha == before_sha
    print("upgrade from %s to %s%s" % (before_version, new_version, " — the same build applied again" if same else ""), flush=True)
    check("the new binary answers `version` (%s)" % new_version, bool(new_version), new)
    buk_before = buk_item(h)
    h.token = None                      # the sessions end with the process
    r = h.ubos("upgrade", "--config", h.cfg_path, "--binary", new, "--service", a.service, user="")
    j = kit.first_json(r.stdout)
    done = [s["step"] for s in j.get("steps", []) if s.get("ok")]
    check("one command upgrades in place — %s" % ", ".join(UPGRADE_STEPS),
          r.returncode == 0 and j.get("ok") is True and [s for s in done if s in UPGRADE_STEPS] == UPGRADE_STEPS
          and j.get("from") == before_version and j.get("to") == new_version, r.stdout[-2500:] + r.stderr[-800:])
    verification = next((s.get("detail") or {} for s in j.get("steps", []) if s.get("step") == "verification"), {})
    check("the heads of every VAE equal those of the restore point taken before the migrations, and the DVM roots verify",
          verification.get("heads_equal") is True and verification.get("ok") is True, verification)
    ready = h.api.ready(120)
    st, text = h.metrics()
    build = re.search(r'ubos_build_info\{version="([^"]+)"', text if st == 200 else "")
    marker = os.path.join(h.backups, "upgrade.pending.json")
    check("the new version %s serves (readiness, ubos_build_info); the earlier binary is kept as %s.previous; no "
          "marker of an unfinished upgrade is left" % (new_version, os.path.basename(h.bin)),
          ready.get("status") == "ready" and build and build.group(1) == new_version and os.path.exists(h.bin + ".previous")
          and kit.sha256(h.bin) == new_sha and not os.path.exists(marker), (ready, build and build.group(1)))
    code, active = h.systemctl("is-active", a.service)
    check("the service is active after the upgrade", code == 0, active, simulated=bool(a.simulated))
    buk_after = buk_item(h)
    if buk_before is None or buk_after is None:
        check("the Buk is intact: the same version and archive root before and after", None, "no administrator credential")
    else:
        check("the Buk is intact: leave %s installed with the same archive root before and after"
              % buk_after.get("version"), buk_before == buk_after and buk_after.get("status") == "installed",
              (buk_before, buk_after))
    files = []
    path = j.get("report") or ""
    if path and os.path.exists(path):
        files.append(dict(kit.evidence_file(path, out, "upgrade-report-%s" % os.path.basename(path)),
                          what="the report of `ubos-server upgrade`", original=path))
    check("the report of the upgrade command is kept beside this report", bool(files), path)
    if tmp:
        shutil.rmtree(tmp, ignore_errors=True)
    return kit.report("8b", "in-place upgrade on the host", ["EXIT-3-21"], h.started, simulated=h.simulated,
                      subcommand="upgrade", requirements=["FR-OPS-034"], deployment=common(h),
                      upgrade={"from": before_version, "to": new_version, "from_sha256": before_sha, "to_sha256": new_sha,
                               "same_build": same,
                               "note": ("no newer build was provided: the installed build was applied again; the "
                                        "storage migrations had nothing to change" if same else
                                        "two builds provided by the owner"),
                               "point": j.get("point"), "steps": done, "command_seconds": j.get("seconds"),
                               "ownership": j.get("ownership"), "buk_before": buk_before, "buk_after": buk_after},
                      evidence=files)


# ---- monitoring -------------------------------------------------------------------------------

def prom(base, path):
    st, text = kit.fetch(base.rstrip("/") + path)
    try:
        return st, json.loads(text)
    except ValueError:
        return st, {"error": text[:300]}


def alert_state(base, name):
    st, r = prom(base, "/api/v1/alerts")
    alerts = [x for x in (r.get("data", {}).get("alerts", []) if st == 200 else []) if x.get("labels", {}).get("alertname") == name]
    states = [x.get("state") for x in alerts]
    return ("firing" if "firing" in states else "pending" if "pending" in states else "inactive"), alerts


def monitoring(h, out):
    a, sim = h.a, bool(h.a.simulated)
    st, text = h.metrics()
    build = re.search(r'ubos_build_info\{version="([^"]+)"', text if st == 200 else "")
    check("the node exports its metrics at %s (ubos_build_info %s, ubos_ready 1)" % (h.metrics_url, build and build.group(1)),
          st == 200 and build and re.search(r"^ubos_ready(\{[^}]*\})? 1(\.0)?$", text, re.M), (st, text[:300]))
    report_file = os.path.join(out, "monitoring-check-%s.json" % kit.stamp())
    cmd = [sys.executable, os.path.join(kit.ROOT, "crates", "ubos-node", "ops", "monitoring_check.py"), "--binary", h.bin,
           "--metrics-url", h.metrics_url, "--report", report_file]
    if os.path.exists(a.rules):
        cmd += ["--installed-rules", a.rules]
    r = subprocess.run(cmd, capture_output=True, text=True, timeout=600)
    j = json.load(open(report_file)) if os.path.exists(report_file) else {}
    s = j.get("summary", {})
    check("the catalogue, the exported metrics, the dashboard and the alert rules agree, and the installed rule file "
          "links every alert to its runbook (%s of %s; crates/ubos-node/ops/monitoring_check.py)"
          % (s.get("alert_rules_linked"), s.get("alert_rules")),
          r.returncode == 0 and j.get("pass") is True and os.path.exists(a.rules), r.stdout[-2000:] + r.stderr[-600:])
    shipped = re.findall(r"^\s*- alert: (\w+)", open(os.path.join(kit.PACKAGING, "monitoring", "ubos-alerts.yml")).read(), re.M)

    # Prometheus on the host: the target and the rules
    st, t = prom(a.prometheus, "/api/v1/targets")
    targets = [x for x in (t.get("data", {}).get("activeTargets", []) if st == 200 else []) if x.get("labels", {}).get("job") == "ubos"]
    check("Prometheus at %s scrapes the node: the target of the job `ubos` is up" % a.prometheus,
          targets and all(x.get("health") == "up" for x in targets),
          [(x.get("scrapeUrl"), x.get("health"), x.get("lastError")) for x in targets] or (st, t))
    st, rl = prom(a.prometheus, "/api/v1/rules")
    loaded = sorted(x.get("name") for g in (rl.get("data", {}).get("groups", []) if st == 200 else [])
                    for x in g.get("rules", []) if x.get("type") == "alerting")
    check("Prometheus loaded the %d alert rules shipped with the node" % len(shipped),
          set(shipped) <= set(loaded) and shipped, {"missing": sorted(set(shipped) - set(loaded)), "status": st})
    fired = {"alert": a.alert, "triggered_by": None}
    if a.no_trigger:
        state, alerts = alert_state(a.prometheus, a.alert)
        check("the alert %s fires (observed; the kit did not trigger it)" % a.alert, state == "firing", alerts)
        fired.update(state=state, alerts=alerts, triggered_by="the operator")
    else:
        state, _ = alert_state(a.prometheus, a.alert)
        check("before the trial the alert %s does not fire" % a.alert, state == "inactive", state)
        print("  stopping %s until %s fires (up == 0 for 2 minutes; about 3 minutes) …" % (a.service, a.alert), flush=True)
        t0 = time.time()
        code, text = h.systemctl("stop", a.service)
        seen, alerts, am = [], [], None
        try:
            while time.time() - t0 < a.timeout:
                state, alerts = alert_state(a.prometheus, a.alert)
                if not seen or seen[-1][1] != state:
                    seen.append((round(time.time() - t0), state))
                    print("    %4d s  %s" % seen[-1], flush=True)
                if state == "firing":
                    break
                time.sleep(5)
            firing_after = round(time.time() - t0, 1)
            link = (alerts[0].get("annotations", {}).get("runbook_url") if alerts else None) or ""
            check("with the service stopped the alert %s fires after %.0f s, carrying its runbook (%s)"
                  % (a.alert, firing_after, link), code == 0 and state == "firing" and "runbooks.md#rb-" in link
                  and "${" not in link, (seen, alerts, text))
            if a.alertmanager:
                until = time.time() + 180
                while time.time() < until:
                    st, text2 = kit.fetch(a.alertmanager.rstrip("/") + "/api/v2/alerts")
                    try:
                        am = [x for x in json.loads(text2) if x.get("labels", {}).get("alertname") == a.alert]
                    except ValueError:
                        am = []
                    if am:
                        break
                    time.sleep(5)
                check("Alertmanager at %s received the alert" % a.alertmanager, bool(am), (st, text2[:300]))
        finally:
            code, text = h.systemctl("start", a.service)
        ready = h.api.ready(180)
        check("the service is started again and the node is ready", code == 0 and ready.get("status") == "ready", (text, ready))
        t1 = time.time()
        while time.time() - t1 < a.timeout:
            state, _ = alert_state(a.prometheus, a.alert)
            if state == "inactive":
                break
            time.sleep(5)
        check("the alert is resolved %.0f s after the start" % (time.time() - t1), state == "inactive", state)
        fired.update(triggered_by="the kit: `systemctl stop %s`" % a.service, states=seen, firing_after_seconds=firing_after,
                     downtime_seconds=round(t1 - t0, 1), runbook_url=link, alerts=alerts,
                     alertmanager=[{k: x.get(k) for k in ("labels", "startsAt", "status")} for x in (am or [])] if a.alertmanager else None)
    files = [dict({"file": os.path.basename(report_file), "sha256": kit.sha256(report_file)} if os.path.exists(report_file) else {},
                  what="the report of monitoring_check.py")]
    return kit.report("8b", "monitoring on the host — scrape and one alert fired", ["EXIT-3-21"], h.started,
                      simulated=h.simulated, subcommand="monitoring", requirements=["NR-OBS-002", "FR-OPS-043", "NR-OPER-004"],
                      deployment=common(h), prometheus=a.prometheus, alertmanager=a.alertmanager, rules_file=a.rules,
                      rules_shipped=len(shipped), rules_loaded=len(loaded), monitoring_check=s, alert=fired, evidence=files,
                      monitoring_stack=("started by the dry run from release binaries" if sim else "the stack of the host"))


# ---- tls-scan-import --------------------------------------------------------------------------

def findings(doc):
    """Every {id, finding} of a testssl.sh JSON file, flat or pretty."""
    if isinstance(doc, dict):
        if "id" in doc and "finding" in doc:
            yield doc
        for v in doc.values():
            yield from findings(v)
    elif isinstance(doc, list):
        for v in doc:
            yield from findings(v)


def tls_scan_import(a, out, started):
    with open(a.scan, encoding="utf-8") as fh:
        doc = json.load(fh)
    hosts = doc if isinstance(doc, list) and doc and isinstance(doc[0], dict) and "endpoints" in doc[0] else (
        [doc] if isinstance(doc, dict) and "endpoints" in doc else None)
    result = {}
    if hosts is not None:
        # SSL Labs: the JSON of its API (api/v3 or v4 `analyze?host=…&all=done`, or ssllabs-scan)
        tool, x = "Qualys SSL Labs", hosts[0]
        endpoints = x.get("endpoints", [])
        protocols = sorted({"%s %s" % (p.get("name"), p.get("version")) for e in endpoints
                            for p in (e.get("details") or {}).get("protocols", [])})
        grades = [e.get("grade") for e in endpoints]
        result = {"host": x.get("host"), "port": x.get("port"), "status": x.get("status"), "protocols": protocols,
                  "grades": grades, "endpoints": [e.get("ipAddress") for e in endpoints],
                  "scanned_at": x.get("testTime") or x.get("startTime")}
        check("the scan is complete (status READY, %d endpoint(s))" % len(endpoints), x.get("status") == "READY" and endpoints, x.get("status"))
        check("the scan is of the host of the deployment (%s)" % a.host, not a.host or x.get("host") == a.host, x.get("host"))
        check("the only protocol the endpoint offers is TLS 1.3 (scan: %s)" % ", ".join(protocols), protocols == ["TLS 1.3"], protocols)
        check("the certificate is trusted: every endpoint has a grade and none is T (not trusted) or M (name mismatch): %s"
              % ", ".join(str(g) for g in grades), grades and all(g and g[0] in "AB" for g in grades), grades)
    else:
        tool = "testssl.sh"
        items = {}
        target = None
        for f in findings(doc):
            items.setdefault(f["id"], f)
            if not target and f.get("ip", "/") != "/":      # "<name>/<address>"; "/" on notes of the engine
                target = f.get("ip")
        if isinstance(doc, dict) and doc.get("scanResult"):
            target = doc["scanResult"][0].get("targetHost") or target
            tool = "testssl.sh %s" % doc.get("version", "")
        protocols = {k: (items.get(k) or {}).get("finding") for k in ("SSLv2", "SSLv3", "TLS1", "TLS1_1", "TLS1_2", "TLS1_3")}
        result = {"target": target, "protocols": protocols,
                  "certificate": {k: (items.get(k) or {}).get("finding") for k in
                                  ("cert_commonName", "cert_subjectAltName", "cert_trust", "cert_chain_of_trust",
                                   "cert_caIssuers", "cert_notAfter", "cert_expirationStatus")},
                  "overall_grade": (items.get("overall_grade") or {}).get("finding"), "findings": len(items)}
        check("the scan lists the six protocol versions", all(v is not None for v in protocols.values()), protocols)
        check("the scan is of the host of the deployment (%s)" % a.host, not a.host or a.host in str(target), target)
        offered = lambda v: bool(v) and v.lower().startswith("offered")  # noqa: E731
        weak = [k for k in ("SSLv2", "SSLv3", "TLS1", "TLS1_1", "TLS1_2") if not str(protocols[k]).lower().startswith("not offered")]
        check("TLS 1.3 is offered, and SSLv2, SSLv3, TLS 1.0, TLS 1.1 and TLS 1.2 are not", offered(protocols["TLS1_3"]) and not weak,
              protocols)
        trust = result["certificate"]["cert_chain_of_trust"]
        if a.private_ca:
            check("the chain of trust (a private authority, stated by --private-ca): %s" % trust, trust is not None, trust)
        else:
            check("the chain of trust of the certificate passed: %s" % trust, str(trust).lower().startswith("passed"), trust)
    files = [dict(kit.evidence_file(a.scan, out, "tls-scan-%s-%s" % (kit.stamp(), os.path.basename(a.scan))),
                  what="the scan result as imported", tool=tool)]
    return kit.report("8b", "third-party TLS scan of the endpoint", ["EXIT-3-21"], started, simulated=a.simulated,
                      subcommand="tls-scan-import", requirements=["NR-SEC-004"], tool=tool, scanned_from=a.scanned_from,
                      deployment={"host": a.host}, scan=result, private_ca=bool(a.private_ca),
                      evidence=files)


# ---- VER-SEC-2950 ------------------------------------------------------------------------------

def security(a):
    """`sec_2950.py` with the configuration, the binary and the address of the host; the
    report is its own (verify/reports/ph3-8/security/, unless --out is given)."""
    if not kit.IS_ROOT and not a.simulated:
        sys.exit("run_host.py security: run as root (sudo): it reads %s and runs the binary as %s" % (a.config, a.run_as))
    cfg = kit.load_config(a.config)
    url = a.url or cfg.get("server", {}).get("public_url")
    if not url:
        sys.exit("run_host.py security: no --url and no server.public_url in %s" % a.config)
    out = a.out if a.out != os.path.join(kit.REPORTS, "host") else os.path.join(kit.REPORTS, "security")
    args = [sys.executable, os.path.join(HERE, "sec_2950.py"), "--url", url, "--tenant", a.tenant, "--state", a.state,
            "--out", out, "--config", a.config, "--binary", a.binary, "--run-as", a.run_as]
    for flag, value in (("--cafile", a.cafile), ("--key", a.key), ("--simulated", a.simulated), ("--admin-user", a.admin_user),
                        ("--admin-password-file", a.admin_password_file), ("--request", a.request)):
        if value:
            args += [flag, value]
    if a.probe_request:
        args.append("--probe-request")
    return subprocess.run(args).returncode


# ---- main -------------------------------------------------------------------------------------

def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--key", help="the runner key file that signs the reports (64 hexadecimal digits; openssl rand -hex 32)")
    ap.add_argument("--out", default=os.path.join(kit.REPORTS, "host"), help="the directory of the reports")
    ap.add_argument("--simulated", help="mark the report as a dry run and say what is simulated")
    ap.add_argument("--config", default="/etc/ubos/ubos.toml")
    ap.add_argument("--binary", default="/usr/local/bin/ubos-server", help="the installed binary")
    ap.add_argument("--url", help="the address of the Server (default: server.public_url)")
    ap.add_argument("--cafile", help="the certificate authority, when it is not in the store of the host")
    ap.add_argument("--service", default="ubos-server")
    ap.add_argument("--run-as", default="ubos", help="the service user (default ubos; '' runs as the caller)")
    ap.add_argument("--metrics-url", help="default: telemetry.metrics_listen")
    ap.add_argument("--admin-user")
    ap.add_argument("--admin-password-file")
    ap.add_argument("--no-admin", action="store_true", help="do not sign in: the checks that need the administrator are not run")
    ap.add_argument("--systemctl-path", help="a directory put first on the PATH (the stand-in of the dry run)")
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("verify-install")
    p.add_argument("--no-kill", action="store_true", help="do not kill the process of the node")
    p = sub.add_parser("drill")
    p.add_argument("--work", help="where the drill puts its instance (default: under backup.dir)")
    p = sub.add_parser("upgrade")
    p.add_argument("--binary", dest="new_binary", help="the new build (default: the installed build applied again)")
    p = sub.add_parser("monitoring")
    p.add_argument("--prometheus", default="http://127.0.0.1:9090")
    p.add_argument("--alertmanager", help="e.g. http://127.0.0.1:9093: also check that the alert reaches it")
    p.add_argument("--rules", default="/etc/prometheus/rules/ubos-alerts.yml", help="the installed rule file")
    p.add_argument("--alert", default="UbosNodeDown")
    p.add_argument("--timeout", type=int, default=420)
    p.add_argument("--no-trigger", action="store_true", help="only observe that --alert fires (the operator made the condition)")
    p = sub.add_parser("tls-scan-import")
    p.add_argument("scan", help="the JSON file of SSL Labs or of testssl.sh --jsonfile")
    p.add_argument("--host", help="the name of the Server the scan must be of")
    p.add_argument("--scanned-from", help="the machine the scan was run from (for the record)")
    p.add_argument("--private-ca", action="store_true", help="the certificate is of the organisation's own authority")
    p = sub.add_parser("security")
    p.add_argument("--request", help="the slug of a pending request the ports of a request are called on (P2: a1-2)")
    p.add_argument("--probe-request", action="store_true", help="the employee submits a request for the run and withdraws it")
    p.add_argument("--state", default="~/ubos-acceptance")
    p.add_argument("--tenant", default="acme")
    a = ap.parse_args()
    started = time.time()
    if a.cmd == "security":
        sys.exit(security(a))
    os.makedirs(a.out, exist_ok=True)
    name = "%s-%s.json" % (a.cmd, kit.stamp())
    if a.cmd == "tls-scan-import":
        rep = tls_scan_import(a, a.out, started)
    else:
        if not kit.IS_ROOT and not a.simulated:
            sys.exit("run_host.py %s: run as root (sudo): it reads %s and controls the service" % (a.cmd, a.config))
        h = Host(a)
        h.started = started
        print("== %s on %s (%s)" % (a.cmd, kit.host_facts()["hostname"], h.url), flush=True)
        rep = {"verify-install": verify_install, "drill": drill, "upgrade": upgrade, "monitoring": monitoring}[a.cmd](h, a.out)
    sys.exit(kit.finish(os.path.join(a.out, name), rep, a.key))


if __name__ == "__main__":
    main()

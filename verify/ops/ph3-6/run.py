#!/usr/bin/env python3
"""SUITE-NOD-OPS, PH-3 part: the single-node production deployment (PH-3 step 6, DEC-124;
VER-SCN-3520, VER-FAULT-2110, VER-INSP-2600; EXIT-3-21).

One command simulates a fresh host — a clean directory tree with an installation prefix, a
new PostgreSQL 16 cluster and nothing else — and goes through the installation guide
(`crates/ubos-node/packaging/INSTALL.md`) in the `production` preset:

  install     sections 2-7 of the guide, timed: the binary, the PostgreSQL cluster with WAL
              archiving, the role and the database, the keys, a certificate, the
              configuration, the bootstrap of the first administrator, the service, the
              first base backup (NR-OPER-001: at most 30 minutes)
  production  the node runs in the production preset: TLS only, no anonymous access, no
              test clock; it refuses to start with an insecure configuration (FR-OPS-014)
  leave       section 8: the `leave` Buk 2.0 installed through a change set of two
              administrators, the sample organisation, then the January of the sample year
              through the API — every call as the employee who acts
  drill       section 10: a base backup and a restore drill into an instance of its own:
              the heads of every VAE equal the recorded ones, the report is signed
              (FR-OPS-023, MET-OPS-022)
  upgrade     section 11: the in-place upgrade to the next version with one command —
              backup, restore point, migrations, installation, verification of the heads,
              start (FR-OPS-034); then the requests in flight are decided on the new
              version, the balances are compared with the expected results of the sample
              (`buks/leave/sample/expected-*.csv`) and the browser walk of the Web UI runs
              on the upgraded deployment
  faults      VER-FAULT-2110: an upgrade whose storage migration fails after it changed
              the schema, and an upgrade killed between the migration and the start of the
              new version; each stops with a clear error, the node refuses to start, and
              the documented way back (runbook RB-12) returns to the earlier version with
              the heads of before the upgrade
  transport   VER-INSP-2600 step 3: the endpoint accepts TLS 1.3 and refuses TLS 1.2, 1.1
              and 1.0
  monitoring  VER-INSP-2600 steps 1-2: `crates/ubos-node/ops/monitoring_check.py` against
              the metrics the node exports

**What is simulated.** The host is a directory (`--work`): `usr/local/bin`, `etc/ubos`,
`var/backups/ubos`, the PostgreSQL data directory and a stand-in for `systemctl` that
starts and stops the installed binary, so that the upgrade command stops and starts "the
service" as it does under systemd. As root, PostgreSQL and the node run as the `postgres`
user (the `ubos` service user and the `postgres` user of the guide in one). The PostgreSQL
packages are those of the machine; their installation is not timed.

**The next version.** The upgrade goes from the binary under test to the same sources
built with `UBOS_BUILD_VERSION` set (the version the binary reports): a version bump whose
storage migrations change nothing. The harness builds both unless `--binary` and
`--next-binary` are given. The fault cases use a "new binary" that is a wrapper around the
real one: its `migrate` creates a table and fails, or its `verify` kills the upgrade.

**The clock.** The production preset has no test clock (FR-OPS-014), and a leave request
lies in the calendar year of its submission (FR-LEAVE-032). The requests of the sample
(January to March 2027) are therefore submitted and decided at the real time, re-dated
into the year of the run: each keeps its employee, its leave type, its actions and its
number of business days — the harness counts the business days itself, from the weekends
and the holidays of the sample moved to that year — so that the approval steps, the
outcomes and the balances are those of `expected-requests.csv` and
`expected-balances.csv`. What depends on the passing of days (escalations, the
schedules, the year end) is not part of this run; the full year runs in the `dev` preset
(`buks/leave/demo/run.py`). `--browser-suite` also runs
the browser scenarios of VER-SCN-3510 with the upgraded binary in the `dev` preset on a
database of the same cluster.

Usage:
  run.py [--binary ubos-server] [--next-binary ubos-server] [--work DIR] [--report FILE]
         [--evidence DIR] [--pg-bin DIR] [--web clients/web/dist] [--node-path DIR]
         [--browser-suite] [--keep]

Standard library only (plus `openssl`, the PostgreSQL server binaries and, for the browser
walk, Node.js with Playwright). The exit status is 0 when every check passed.
"""

import argparse
import csv
import datetime
import glob
import hashlib
import json
import os
import platform
import re
import secrets
import shutil
import socket
import ssl
import subprocess
import sys
import time
import urllib.error
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(HERE)))
PACKAGING = os.path.join(ROOT, "crates", "ubos-node", "packaging")
BUK = os.path.join(ROOT, "buks", "leave")
SAMPLE = os.path.join(BUK, "sample")
sys.path.insert(0, os.path.join(ROOT, "verify", "scenarios", "server"))
sys.path.insert(0, os.path.join(ROOT, "verify", "scenarios", "web"))
import scn_packages as sp  # noqa: E402  (Ubtp, the administrators)
import setup as web_setup  # noqa: E402  (the organisation of the sample)

IS_ROOT = os.geteuid() == 0
RUN_AS = "postgres" if IS_ROOT else None
CHECKS = []
REPORT = {}
PENDING = "/api/v1/pending/acme/changes"


def check(name, ok, detail=""):
    CHECKS.append({"check": name, "ok": bool(ok), "detail": None if ok else str(detail)[:3000]})
    print(("  ok   " if ok else "  FAIL ") + name + ("" if ok else "  " + str(detail)[:1200]), flush=True)
    return ok


def free_port():
    s = socket.socket()
    s.bind(("127.0.0.1", 0))
    p = s.getsockname()[1]
    s.close()
    return p


def sha256(path):
    return hashlib.sha256(open(path, "rb").read()).hexdigest()


def first_json(text):
    """The first JSON document of a text (a command prints its report, then messages)."""
    text = text.strip()
    if not text.startswith(("{", "[")):
        return {}
    try:
        return json.JSONDecoder().raw_decode(text)[0]
    except ValueError:
        return {}


class Host:
    """The simulated host: its directories, its PostgreSQL cluster and its service."""

    def __init__(self, a):
        self.a = a
        self.work = os.path.abspath(a.work)
        d = lambda *p: os.path.join(self.work, "host", *p)  # noqa: E731
        self.bin_dir, self.etc, self.tls = d("usr", "local", "bin"), d("etc", "ubos"), d("etc", "ubos", "tls")
        self.backups, self.web = d("var", "backups", "ubos"), d("usr", "local", "share", "ubos", "web")
        self.pg_data, self.sock, self.run_dir = d("var", "lib", "postgresql", "16", "main"), d("run", "pg"), d("run")
        self.shim = os.path.join(self.work, "shim")
        self.bin = os.path.join(self.bin_dir, "ubos-server")
        self.cfg = os.path.join(self.etc, "ubos.toml")
        self.log = d("var", "log", "ubos-server.log")
        self.pg_bin = a.pg_bin or self._pg_bin()
        self.pg_port, self.port, self.metrics_port = free_port(), free_port(), free_port()
        self.base = "https://localhost:%d" % self.port
        self.tenant = "acme"
        self.db_password = secrets.token_hex(16)
        self.ca = os.path.join(self.work, "ca", "ca.crt")
        self.context = None

    @staticmethod
    def _pg_bin():
        try:
            return subprocess.run(["pg_config", "--bindir"], capture_output=True, text=True, check=True).stdout.strip()
        except Exception:  # noqa: BLE001
            found = sorted(glob.glob("/usr/lib/postgresql/*/bin"))
            if not found:
                sys.exit("no PostgreSQL server binaries: pass --pg-bin")
            return found[-1]

    # ---- commands -------------------------------------------------------------------------
    def run(self, *args, env=None, timeout=1800, as_root=False, stdin=None):
        args = [str(x) for x in args]
        if RUN_AS and not as_root:
            args = ["runuser", "-u", RUN_AS, "--"] + args
        e = dict(os.environ)
        # the stand-in for systemctl comes first on the PATH; no development switch leaks in
        e["PATH"] = self.shim + os.pathsep + e.get("PATH", "")
        for name in ("UBOS_ADMIN", "UBOS_FAULT_AFTER_STEP", "UBOS_FAULT_BUK_SIGNATURE"):
            e.pop(name, None)
        e.update(env or {})
        return subprocess.run(args, capture_output=True, text=True, env=e, timeout=timeout, input=stdin)

    def own(self):
        if IS_ROOT:
            subprocess.run(["chown", "-R", RUN_AS, self.work], check=True)

    def psql(self, sql, db="postgres", user="postgres"):
        stmts = sql if isinstance(sql, list) else [sql]
        cmd = [os.path.join(self.pg_bin, "psql"), "-h", self.sock, "-p", str(self.pg_port), "-U", user, "-d", db,
               "-v", "ON_ERROR_STOP=1", "-At"]
        for s in stmts:
            cmd += ["-c", s]
        return self.run(*cmd)

    def pg_ctl(self, *args):
        return self.run(os.path.join(self.pg_bin, "pg_ctl"), "-D", self.pg_data, *args)

    def ubos(self, *args, **kw):
        return self.run(self.bin, *args, **kw)

    def systemctl(self, action):
        return self.run("systemctl", action, "ubos-server")

    def database_url(self):
        return "host=127.0.0.1 port=%d user=ubos dbname=ubos password=%s" % (self.pg_port, self.db_password)

    # ---- the API over TLS -----------------------------------------------------------------
    def opener(self):
        if self.context is None:
            self.context = ssl.create_default_context(cafile=self.ca)
            self.context.minimum_version = ssl.TLSVersion.TLSv1_3
        return urllib.request.build_opener(urllib.request.ProxyHandler({}),
                                           urllib.request.HTTPSHandler(context=self.context))

    def http(self, method, path, body=None, token=None, headers=None, timeout=300):
        h = {"content-type": "application/json"}
        if token:
            h["authorization"] = "Bearer " + token
        h.update(headers or {})
        data = None if body is None else json.dumps(body).encode()
        url = path if path.startswith("http") else self.base + path
        req = urllib.request.Request(url, method=method, headers=h, data=data)
        try:
            with self.opener().open(req, timeout=timeout) as r:
                return r.status, json.loads(r.read() or b"null"), r.headers
        except urllib.error.HTTPError as e:
            text = e.read()
            try:
                return e.code, json.loads(text or b"null"), e.headers
            except ValueError:
                return e.code, text.decode(errors="replace"), e.headers

    def sign_in(self, user, password):
        st, r, _ = self.http("POST", "/api/v1/identity/sign-in", {"username": user, "password": password},
                             headers={"ubtp-tenant": self.tenant})
        if st != 200:
            raise SystemExit("sign-in of %s: %s %s" % (user, st, r))
        return r["token"]

    def ready(self, seconds=60):
        until = time.time() + seconds
        last = None
        while time.time() < until:
            try:
                st, r, _ = self.http("GET", "/readyz", timeout=5)
                if st == 200:
                    return r
                last = (st, r)
            except Exception as e:  # noqa: BLE001
                last = e
            time.sleep(0.3)
        return {"error": str(last)}

    def metrics(self):
        opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
        with opener.open("http://127.0.0.1:%d/metrics" % self.metrics_port, timeout=30) as r:
            return r.read().decode()

    def points(self):
        r = self.ubos("backup", "list", "--heads", "--config", self.cfg)
        return {p["name"]: p for p in first_json(r.stdout).get("points", [])}

    def heads(self, name):
        """Create the restore point `name` and return the heads recorded at it."""
        r = self.ubos("backup", "point", name, "--config", self.cfg)
        if r.returncode != 0:
            return None
        return self.points().get(name, {}).get("heads")


# ---- the binaries: the version under test and the next one ---------------------------------

def build(a, work):
    out = os.path.join(work, "build")
    os.makedirs(os.path.join(out, "v1"))
    os.makedirs(os.path.join(out, "v2"))
    target = os.path.join(ROOT, "target", "debug")
    env = dict(os.environ, CARGO_PROFILE_DEV_DEBUG=os.environ.get("CARGO_PROFILE_DEV_DEBUG", "0"))
    cargo = ["cargo", "build", "--quiet", "--locked", "-p", "ubos-node", "--bin", "ubos-server"]
    v1, v2 = os.path.join(out, "v1", "ubos-server"), os.path.join(out, "v2", "ubos-server")
    if a.binary:
        shutil.copy(a.binary, v1)
    else:
        subprocess.run(cargo + ["-p", "ubos-forge", "--bin", "forge"], cwd=ROOT, env=env, check=True)
        shutil.copy(os.path.join(target, "ubos-server"), v1)
    if a.next_binary:
        shutil.copy(a.next_binary, v2)
    else:
        # the same sources with the next version number; then the tree is built back
        subprocess.run(cargo, cwd=ROOT, env=dict(env, UBOS_BUILD_VERSION=a.next_version), check=True)
        shutil.copy(os.path.join(target, "ubos-server"), v2)
        subprocess.run(cargo, cwd=ROOT, env=env, check=True)
    for p in (v1, v2):
        os.chmod(p, 0o755)
    a.forge = os.path.join(target, "forge")
    b = argparse.Namespace(binary=v1, forge=a.forge if os.path.exists(a.forge) else None)
    web_setup.build(b)      # the archives of the Buk (buks/leave/dist), built when missing or stale
    version = lambda p: subprocess.run([p, "version"], capture_output=True, text=True).stdout.strip().split(" ")[-1]  # noqa: E731
    return v1, v2, version(v1), version(v2)


# ---- installation (INSTALL.md sections 2 to 7) ---------------------------------------------

def step(steps, name, t0):
    steps.append({"step": name, "seconds": round(time.time() - t0, 2)})
    return time.time()


def install(h, v1, steps):
    a = h.a
    # section 2: the binary, the documentation, the web client, the directories
    t = time.time()
    for d in (h.bin_dir, h.etc, h.tls, h.backups, h.sock, os.path.dirname(h.log), h.shim, os.path.dirname(h.ca),
              os.path.dirname(h.web)):
        os.makedirs(d, exist_ok=True)
    shutil.copy(v1, h.bin)
    os.chmod(h.bin, 0o755)
    if a.web and os.path.exists(os.path.join(a.web, "index.html")):
        shutil.copytree(a.web, h.web)
    systemctl = os.path.join(h.shim, "systemctl")
    with open(systemctl, "w") as fh:
        fh.write("""#!/bin/sh
# A stand-in for systemctl on the simulated host (verify/ops/ph3-6/run.py): the unit
# ubos-server is the installed binary with the configuration of the host, as in
# packaging/systemd/ubos-server.service.
PID="%(run)s/ubos-server.pid"
alive() { [ -f "$PID" ] && kill -0 "$(cat "$PID")" 2>/dev/null; }
case "$1" in
  start)
    alive && exit 0
    nohup "%(bin)s" --config "%(cfg)s" >>"%(log)s" 2>&1 </dev/null &
    echo $! > "$PID"
    ;;
  stop)
    if alive; then
      kill "$(cat "$PID")"
      for i in $(seq 300); do alive || break; sleep 0.2; done
      alive && kill -9 "$(cat "$PID")"
    fi
    rm -f "$PID"
    ;;
  reload) alive && kill -HUP "$(cat "$PID")" ;;
  is-active) alive ;;
  *) echo "systemctl stand-in: unknown action $1" >&2; exit 2 ;;
esac
""" % {"run": h.run_dir, "bin": h.bin, "cfg": h.cfg, "log": h.log})
    os.chmod(systemctl, 0o755)
    os.chmod(h.work, 0o755)
    h.own()
    r = h.ubos("version")
    check("install: the binary is installed and runs", r.returncode == 0 and r.stdout.startswith("ubos-server "), r.stderr)
    unit = open(os.path.join(PACKAGING, "systemd", "ubos-server.service")).read()
    check("install: the systemd unit of the package runs the binary with the configuration as the service user",
          "ExecStart=/usr/local/bin/ubos-server --config /etc/ubos/ubos.toml" in unit and "User=ubos" in unit
          and "ExecReload=" in unit, unit)
    t = step(steps, "2 binary, directories, web client", t)

    # section 3: PostgreSQL 16 — a new cluster, WAL archiving, the role and the database
    r = h.run(os.path.join(h.pg_bin, "initdb"), "-D", h.pg_data, "-U", "postgres", "--auth-local=trust",
              "--auth-host=scram-sha-256", "-E", "UTF8")
    if not check("install: a new PostgreSQL cluster (initdb)", r.returncode == 0, r.stderr):
        return False
    with open(os.path.join(h.pg_data, "postgresql.conf"), "a") as fh:
        fh.write("\nport = %d\nlisten_addresses = '127.0.0.1'\nunix_socket_directories = '%s'\n"
                 "wal_level = replica\narchive_mode = on\n"
                 "archive_command = '%s backup wal-push %%p %%f --config %s'\narchive_timeout = 60\n"
                 "max_connections = 200\n" % (h.pg_port, h.sock, h.bin, h.cfg))
    with open(os.path.join(h.pg_data, "pg_hba.conf"), "a") as fh:
        fh.write("host  ubos         ubos  127.0.0.1/32  scram-sha-256\n"
                 "host  replication  ubos  127.0.0.1/32  scram-sha-256\n")
    h.own()
    r = h.pg_ctl("-l", h.pg_data + ".log", "-w", "start")
    if not check("install: PostgreSQL started with WAL archiving", r.returncode == 0, r.stderr):
        return False
    version = h.psql("SHOW server_version").stdout.strip()
    REPORT["postgres"] = version
    r = h.psql(["CREATE ROLE ubos_app NOLOGIN",
                "CREATE ROLE ubos LOGIN REPLICATION PASSWORD '%s'" % h.db_password,
                "GRANT ubos_app TO ubos", "CREATE DATABASE ubos OWNER ubos"])
    if r.returncode == 0:
        r = h.psql(["GRANT EXECUTE ON FUNCTION pg_create_restore_point(text) TO ubos",
                    "GRANT EXECUTE ON FUNCTION pg_switch_wal() TO ubos"], db="ubos")
    su = h.psql("SELECT rolsuper FROM pg_roles WHERE rolname = 'ubos'").stdout.strip()
    check("install: PostgreSQL %s, the role ubos (not a superuser) and the database ubos" % version,
          r.returncode == 0 and su == "f" and version.startswith("16"), r.stderr + su)
    t = step(steps, "3 PostgreSQL cluster, role, database", t)

    # section 4: keys, certificate, configuration
    for name in ("root.key", "backup.key"):
        with open(os.path.join(h.etc, name), "w") as fh:
            fh.write(secrets.token_hex(32) + "\n")
    with open(os.path.join(h.etc, "database.url"), "w") as fh:
        fh.write(h.database_url() + "\n")
    certificate(h)
    text = open(os.path.join(PACKAGING, "ubos.production.toml.example")).read()
    for old, new in {
        'listen = "0.0.0.0:443"': 'listen = "127.0.0.1:%d"' % h.port,
        'public_url = "https://ubos.example.com"': 'public_url = "%s"' % h.base,
        "/etc/ubos/": h.etc + "/",
        "/var/backups/ubos": h.backups,
        "/usr/local/share/ubos/web": h.web,
        'metrics_listen = "127.0.0.1:9464"': 'metrics_listen = "127.0.0.1:%d"' % h.metrics_port,
    }.items():
        if old not in text:
            raise SystemExit("ubos.production.toml.example: no %r" % old)
        text = text.replace(old, new)
    if not os.path.exists(h.web):
        text = text.replace('web_root = "%s"' % h.web, '# web_root = "%s"' % h.web)
    with open(h.cfg, "w") as fh:
        fh.write(text)
    for p in glob.glob(os.path.join(h.etc, "*")) + [os.path.join(h.tls, "privkey.pem")]:
        if os.path.isfile(p):
            os.chmod(p, 0o640)
    h.own()
    r = h.ubos("check-config", h.cfg)
    check("install: the configuration written from ubos.production.toml.example is valid", r.returncode == 0,
          r.stdout + r.stderr)
    t = step(steps, "4 keys, certificate, configuration", t)

    # section 5: the bootstrap of the tenant and the first administrator
    r = h.ubos("bootstrap", "--config", h.cfg)
    m = re.search(r"(https://\S+/api/v1/identity/invitations/\S+)", r.stdout)
    check("install: bootstrap creates the tenant, writes the bootstrap policy and prints the invitation (https)",
          r.returncode == 0 and m and "bootstrap policy" in r.stdout and "administrators" in r.stdout, r.stdout + r.stderr)
    t = step(steps, "5 bootstrap", t)

    # section 6: the service and the first base backup
    r = h.systemctl("start")
    ready = h.ready(120)
    check("install: the service starts and is ready over TLS in the production preset with policy access",
          r.returncode == 0 and ready.get("status") == "ready" and ready.get("preset") == "production"
          and ready.get("access") == "policy", (r.stderr, ready, tail(h.log)))
    h.admin = ("admin", "Admin-pass-" + secrets.token_hex(8))
    st = 0
    if m:
        st, r2, _ = h.http("POST", m.group(1), {"password": h.admin[1]})
    try:
        h.admin_token = h.sign_in(*h.admin)
    except SystemExit as e:
        h.admin_token = None
        r2 = str(e)
    check("install: the first administrator sets a password through the invitation and signs in",
          st == 200 and h.admin_token, (st, r2))
    r = h.ubos("backup", "base", "--config", h.cfg)
    check("install: the first base backup", r.returncode == 0, r.stdout[-600:] + r.stderr[-600:])
    t = step(steps, "6 service, administrator, first base backup", t)

    # section 7: checks of the installation
    st, hl, _ = h.http("GET", "/api/v1/admin/health", token=h.admin_token)
    checks = {c.get("check"): c.get("status") for c in (hl.get("selfchecks") or [])} if st == 200 else {}
    check("install: the self-checks ran and none reports an error", st == 200 and checks
          and "error" not in checks.values(), (st, hl))
    REPORT["selfchecks"] = checks
    if os.path.exists(h.web):
        with h.opener().open(h.base + "/app/", timeout=30) as resp:
            page = resp.read().decode(errors="replace")
        check("install: the web client is served at /app/ (server.web_root)", "<html" in page.lower(), page[:200])
    step(steps, "7 checks", t)
    return True


def certificate(h):
    """A certificate authority of the harness and a certificate for localhost signed by it:
    the stand-in for the certificate of the organisation's authority (section 4)."""
    d = os.path.dirname(h.ca)
    run = lambda *args: subprocess.run(["openssl"] + list(args), cwd=d, capture_output=True, text=True, check=True)  # noqa: E731
    ec = ["-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:prime256v1", "-nodes"]
    run("req", "-x509", *ec, "-keyout", "ca.key", "-out", "ca.crt", "-days", "30", "-subj", "/CN=UBOS PH-3 test authority",
        "-addext", "basicConstraints=critical,CA:TRUE", "-addext", "keyUsage=critical,keyCertSign,cRLSign")
    run("req", *ec, "-keyout", "privkey.pem", "-out", "server.csr", "-subj", "/CN=localhost")
    with open(os.path.join(d, "ext.cnf"), "w") as fh:
        fh.write("subjectAltName=DNS:localhost,IP:127.0.0.1\nbasicConstraints=CA:FALSE\n"
                 "keyUsage=critical,digitalSignature\nextendedKeyUsage=serverAuth\n")
    run("x509", "-req", "-in", "server.csr", "-CA", "ca.crt", "-CAkey", "ca.key", "-CAcreateserial", "-days", "30",
        "-extfile", "ext.cnf", "-out", "server.crt")
    with open(os.path.join(h.tls, "fullchain.pem"), "w") as fh:
        fh.write(open(os.path.join(d, "server.crt")).read() + open(os.path.join(d, "ca.crt")).read())
    shutil.copy(os.path.join(d, "privkey.pem"), os.path.join(h.tls, "privkey.pem"))


def tail(path, n=1500):
    try:
        return open(path, errors="replace").read()[-n:]
    except OSError:
        return ""


# ---- the production preset (FR-OPS-014) ----------------------------------------------------

def production(h):
    st, r, _ = h.http("GET", "/api/v1/acme/Policy")
    check("production: a request without a credential is refused (no anonymous access)",
          st == 403 and r.get("code") == "IAM.DENIED", (st, r))
    st, r, _ = h.http("POST", "/api/v1/admin/clock", {"set": "2027-01-01T00:00:00.000000Z"}, token=h.admin_token)
    check("production: the test clock is refused, for an administrator too", r.get("code") == "LOGIC.NOT_AVAILABLE", (st, r))
    r = h.ubos("--config", h.cfg, env={"UBOS_ADMIN": "admin:secret"}, timeout=60)
    check("production: a development switch in the environment stops the start (exit 2, the finding named)",
          r.returncode == 2 and "UBOS_ADMIN" in r.stderr, r.stderr)
    key = os.path.join(h.tls, "privkey.pem")
    os.chmod(key, 0o644)
    r = h.ubos("check-config", h.cfg)
    os.chmod(key, 0o640)
    check("production: a private key every user can read is refused", r.returncode == 2 and "tls.key" in r.stderr, r.stderr)
    bad = h.cfg + ".insecure"
    text = open(h.cfg).read()
    with open(bad, "w") as fh:
        fh.write(re.sub(r"\[tls\]\n(#.*\n)*certificate = .*\nkey = .*\n", "", text)
                 .replace('preset = "production"', 'preset = "production"\naccess = "open"')
                 + '\n[dev]\ntest_clock = "2027-01-01T00:00:00.000000Z"\n')
    h.own()
    r = h.ubos("--config", bad, timeout=60)
    named = [k for k in ("tls.certificate", "tls.key", "server.access", "dev.test_clock") if k in r.stderr]
    check("production: without TLS, with open access and a test clock the node does not start, every error named",
          r.returncode == 2 and len(named) == 4, r.stderr)
    os.remove(bad)


# ---- the leave Buk and the sample year (INSTALL.md section 8) -------------------------------

class Leave:
    """The sample organisation on the deployment: every call as the employee who acts."""

    def __init__(self, h, info):
        self.h, self.info = h, info
        self.emp = {e["id"]: e for e in info["employees"]}
        self.code = {e["object_id"]: e["id"] for e in info["employees"]}
        self.requests = {r["id"]: r for r in json.load(open(os.path.join(SAMPLE, "requests-2027.json")))["requests"]}
        rows = list(csv.reader(open(os.path.join(SAMPLE, "expected-requests.csv"), newline="")))
        self.expected = {r[0]: dict(zip(rows[0], r)) for r in rows[1:]}
        rows = list(csv.reader(open(os.path.join(SAMPLE, "expected-balances.csv"), newline="")))
        self.balances_expected = [dict(zip(rows[0], r)) for r in rows[1:]]
        self.stored, self.count = {}, {}
        self.connect()
        # the year of the run, and the holidays of the sample moved to it
        self.year = datetime.datetime.now(datetime.timezone.utc).year
        cal = json.load(open(os.path.join(SAMPLE, "calendar-2027.json")))
        self.holidays = {self.moved(x["date"]) for x in cal["holidays"]}
        if self.year != web_setup.YEAR:
            st, r, _ = h.http("GET", "/api/v1/acme/BusinessCalendar/leave", token=h.admin_token)
            item = r["items"][0]
            days = sorted(set(item["body"].get("holidays", [])) | {d.isoformat() for d in self.holidays})
            r = self.admin.mutate({"commit": {"changes": [{
                "op": "update", "class": "BusinessCalendar", "object_id": web_setup.CALENDAR,
                "base": item["version_hash"], "body": dict(item["body"], holidays=days)}],
                "message": "the holidays of %d" % self.year}})
            check("leave: the holidays of the sample are entered for %d, the year of the run" % self.year,
                  r["type"] == "result", r)
        # the leave year of the run and its annual grant, posted by the HR approver: the grant
        # of a year is dated its 1 January, so the grant of 2027 counts from that day on
        target = web_setup.oid("00", self.year)
        if self.year not in (web_setup.YEAR, web_setup.YEAR + 1):
            r = self.admin.mutate({"commit": {"changes": [{
                "op": "create", "class": "LeaveYear", "object_id": target, "slug": str(self.year),
                "body": {"year": self.year, "start": "%d-01-01" % self.year, "end": "%d-01-01" % (self.year + 1),
                         "state": "open"}}], "message": "the leave year %d" % self.year}})
            check("leave: the leave year %d, the year of the run, is opened" % self.year, r["type"] == "result", r)
        res, err = self.port(info["hr_approver"], target, "grant")
        check("leave: the annual grant of %d is posted by the HR approver (%s grants)" % (self.year, res),
              err is None and res == len(self.emp) * 2, (res, err))
        first, last = self.period("2027-03-10", 2)
        later = self.period((last + datetime.timedelta(days=1)).isoformat(), 1)[0]
        info["walk"] = {"first": first.isoformat(), "last": last.isoformat(), "later": later.isoformat()}

    def moved(self, day):
        d = datetime.date.fromisoformat(day)
        return datetime.date(self.year, d.month, d.day)

    def business(self, d):
        return d.weekday() < 5 and d not in self.holidays

    def period(self, anchor, n):
        """`n` business days of the year of the run from the month and day of `anchor` on:
        (first day, last day), both business days. Counted here, not by the Server."""
        first = self.moved(anchor)
        while not self.business(first):
            first += datetime.timedelta(days=1)
        last, have = first, 1
        while have < n:
            last += datetime.timedelta(days=1)
            have += self.business(last)
        return first, last

    def connect(self):
        """Sign everybody in (again): the sessions of UBTP end with the process."""
        h = self.h
        h.admin_token = h.sign_in(*h.admin)
        self.admin = sp.Ubtp(h, h.admin_token)
        self.tokens = {e: h.sign_in(x["username"], x["password"]) for e, x in self.emp.items()}
        self.sessions = {e: sp.Ubtp(h, t) for e, t in self.tokens.items()}

    def port(self, who, target, name, params=None):
        r = self.sessions[who].mutate({"port": {"target": target, "name": name, "params": params or {}}})
        return (r["body"]["result"], None) if r["type"] == "result" else (None, r["body"])

    def read(self, rid):
        r = self.admin.send("query", {"read": "ubos://acme/LeaveRequest/" + self.stored[rid]["slug"], "branch": "main"})
        return r["body"]["items"][0] if r["type"] == "result" and r["body"]["items"] else {}

    def submit(self, rid):
        """Submit a request of the sample; check it against the expected results."""
        r, exp = self.requests[rid], self.expected[rid]
        emp = r["employee"]
        first, last = self.period(r["from"], int(exp["days"]))
        res, err = self.port(emp, self.emp[emp]["object_id"], "request",
                             {"leave_type": r["type"], "first_day": first.isoformat(), "last_day": last.isoformat()})
        if exp["status"] == "refused":
            message = json.dumps(err)
            return check("leave: %s of %s is refused (%s)" % (rid, emp, exp["refusal_reason"]),
                         err is not None and exp["refusal_reason"] in message, (res, err))
        if err is not None:
            return check("leave: %s of %s is submitted" % (rid, emp), False, err)
        f = res["fields"]
        self.count[emp] = self.count.get(emp, 0) + 1
        steps = " ".join(self.code.get(f["ladder"][i], "?") for i in f["steps"])
        self.stored[rid] = {"object_id": res["object_id"], "slug": "%s-%d" % (emp.lower(), self.count[emp])}
        return check("leave: %s of %s is submitted (%s to %s): %s business days, approval steps %s (expected-requests.csv)"
                     % (rid, emp, first, last, exp["days"], exp["approval_steps"]),
                     str(f["days"]) == exp["days"] and steps == exp["approval_steps"], (f, exp))

    def approve(self, rid, actor):
        """The approver approves the pending change the kernel holds for the step."""
        step_id = self.read(rid).get("body", {}).get("step")
        st, r, _ = self.h.http("GET", PENDING + "?limit=1000", token=self.tokens[actor])
        waiting = [c for c in (r.get("items", []) if st == 200 else []) if c.get("state") == "pending"
                   and any(q.get("object_id") == step_id for q in c.get("requirements", []))]
        if not waiting:
            return 0, {"pending": r}
        st, r, _ = self.h.http("POST", "%s/%s/approve" % (PENDING, waiting[0]["pending_change_id"]), {}, self.tokens[actor])
        return st, r

    def decide(self, rid):
        """Carry out the actions of the sample on a stored request; check the outcome."""
        r, exp = self.requests[rid], self.expected[rid]
        if rid not in self.stored:
            return check("leave: %s — %s" % (rid, r["note"]), False, "the request was not stored")
        refused = {tuple(x.split(" ")[1:3]): x.split(" ")[3] for x in exp["refused_actions"].split("; ") if x}
        problems = []
        for act in r["actions"]:
            if act["action"] == "approve":
                st, v = self.approve(rid, act["by"])
                ok = st == 200
            else:
                v, err = self.port(act["by"], self.stored[rid]["object_id"], act["action"])
                ok, v = err is None, err or v
            want = (act["by"], act["action"]) not in refused
            if ok != want:
                problems.append((act, v))
        item = self.read(rid)
        return check("leave: %s — %s: the request is %s" % (rid, r["note"], exp["status"]),
                     not problems and item.get("state") == exp["status"], (problems, item.get("state")))

    def balances(self, month):
        """The balance of every account, read by the HR approver, against the month column
        of expected-balances.csv."""
        hr, got, want = self.info["hr_approver"], {}, {}
        for row in self.balances_expected:
            e, t = row["employee"], row["leave_type"]
            res, err = self.port(hr, self.emp[e]["object_id"], "balance", {"leave_type": t})
            got["%s %s" % (e, t)] = res["fields"]["balance"] if res else err
            want["%s %s" % (e, t)] = int(row[month])
        diff = {k: (got[k], want[k]) for k in want if got[k] != want[k]}
        return check("leave: the %d balances equal the column %s of expected-balances.csv" % (len(want), month),
                     not diff and len(want) == len(self.emp) * 2, diff)


def leave_install(h):
    t0 = time.time()
    a = argparse.Namespace(clock=False, administrator=h.admin, web=os.path.exists(h.web), backend="postgres",
                           date=None, grant=False)
    try:
        info = web_setup.prepare(a, h)
    except SystemExit as e:
        check("leave: the Buk 2.0 is installed and the organisation loaded", False, e)
        return None
    info["ignore_https_errors"] = True       # the test authority is not in the browser's store
    st, r, _ = h.http("GET", "/api/v1/admin/buks/item?buk=leave", token=h.admin_token)
    archive = json.load(open(os.path.join(BUK, "dist", "leave-2.0.0.buk")))
    check("leave: leave 2.0.0 is installed through a change set of two administrators, with its verification record",
          st == 200 and r.get("status") == "installed" and r.get("version") == "2.0.0"
          and r.get("archive_root") == archive["root"] and r.get("verification", {}).get("verified_by"), (st, r))
    REPORT["leave"] = {"version": r.get("version"), "archive_root": r.get("archive_root"),
                       "employees": len(info["employees"]), "install_seconds": round(time.time() - t0, 2)}
    return Leave(h, info)


# ---- backup and restore drill (INSTALL.md section 10) ---------------------------------------

def drill(h):
    t0 = time.time()
    r = h.ubos("backup", "base", "--config", h.cfg)
    check("drill: a base backup after the first part of the sample year", r.returncode == 0, r.stderr[-600:])
    r = h.ubos("drill", "--config", h.cfg, "--work", os.path.join(h.work, "drill"), "--archive-wait", "180")
    j = first_json(r.stdout)
    check("drill: the backups restore into an instance of its own and the heads of every VAE equal the recorded ones",
          r.returncode == 0 and j.get("ok") is True and j.get("heads_equal") is True and j.get("mismatches") in ([], None)
          and (j.get("branches") or 0) >= 1, r.stdout[-1500:] + r.stderr[-800:])
    path = j.get("report") or ""
    full = json.load(open(path)) if path and os.path.exists(path) else {}
    done = {s["step"]: s for s in full.get("steps", [])}
    port = (full.get("isolated") or {}).get("port")
    check("drill: the report names the point, the restore on another port of the loopback interface and the comparison",
          full.get("kind") == "restore-drill" and port and port != h.pg_port
          and all(done.get(s, {}).get("ok") for s in ("wal archived", "restore prepared", "restored instance",
                                                      "heads compared")), list(done))
    leftovers = glob.glob(os.path.join(h.work, "drill", "drill-*"))
    check("drill: the restored instance is stopped and its directory removed; the serving node still answers",
          not leftovers and h.ready(10).get("status") == "ready", leftovers)
    c = h.ubos("drill", "--config", h.cfg, "--check", path)
    k = h.ubos("drill", "--config", h.cfg, "--public-key")
    cj = first_json(c.stdout)
    check("drill: the report is signed (Ed25519) and the signature verifies against the public key of the deployment",
          c.returncode == 0 and cj.get("signature") == "valid" and cj.get("public_key") == k.stdout.strip()
          and full.get("signature", {}).get("alg") == "ed25519", c.stdout + c.stderr)
    changed = os.path.join(h.work, "drill-report-changed.json")
    doc = dict(full)
    doc["heads_equal"] = not full.get("heads_equal")
    with open(changed, "w") as fh:
        json.dump(doc, fh)
    h.own()
    c = h.ubos("drill", "--config", h.cfg, "--check", changed)
    check("drill: a changed report does not verify", c.returncode != 0, c.stdout + c.stderr)
    REPORT["drill"] = {"seconds": round(time.time() - t0, 2), "point": j.get("point"), "vaes": j.get("vaes"),
                       "branches": j.get("branches"), "heads_equal": j.get("heads_equal"),
                       "drill_seconds": j.get("seconds"), "public_key": j.get("public_key"),
                       "signature": full.get("signature"), "report": os.path.basename(path)}
    return path


# ---- the in-place upgrade (INSTALL.md section 11) -------------------------------------------

def upgrade(h, v2, version1, version2, leave):
    t0 = time.time()
    before = {rid: leave.read(rid).get("version_hash") for rid in leave.stored}
    if not before:
        check("upgrade: requests of the sample are stored before the upgrade", False, "none")
    r = h.ubos("upgrade", "--config", h.cfg, "--binary", v2, "--service", "ubos-server")
    j = first_json(r.stdout)
    done = [s["step"] for s in j.get("steps", []) if s.get("ok")]
    want = ["new version", "configuration", "base backup", "node stopped", "restore point", "migrations", "install",
            "verification", "start"]
    check("upgrade: one command — %s" % ", ".join(want),
          r.returncode == 0 and j.get("ok") is True and [s for s in done if s in want] == want
          and j.get("from") == version1 and j.get("to") == version2, r.stdout[-2500:] + r.stderr[-800:])
    verification = next((s.get("detail") or {} for s in j.get("steps", []) if s["step"] == "verification"), {})
    check("upgrade: the heads of every VAE equal those of the restore point taken before the migrations, the DVM "
          "roots verify", verification.get("heads_equal") is True and verification.get("ok") is True, verification)
    ready = h.ready(60)
    build_info = re.search(r'ubos_build_info\{version="([^"]+)"', h.metrics())
    check("upgrade: the new version %s serves (readiness, ubos_build_info), the earlier binary is kept, no marker is left"
          % version2, ready.get("status") == "ready" and build_info and build_info.group(1) == version2
          and os.path.exists(h.bin_dir + "/ubos-server.previous")
          and sha256(h.bin) == sha256(v2) and not os.path.exists(os.path.join(h.backups, "upgrade.pending.json")),
          (ready, build_info and build_info.group(1)))
    leave.connect()
    st, b, _ = h.http("GET", "/api/v1/admin/buks/item?buk=leave", token=h.admin_token)
    after = {rid: leave.read(rid).get("version_hash") for rid in leave.stored}
    check("upgrade: the data and the Buk are intact — leave 2.0.0 installed, the %d stored requests unchanged"
          % len(before), st == 200 and b.get("version") == "2.0.0" and b.get("status") == "installed"
          and before == after and all(before.values()), (b, before, after))
    report = j.get("report") or ""
    REPORT["upgrade"] = {"seconds": round(time.time() - t0, 2), "from": j.get("from"), "to": j.get("to"),
                         "point": j.get("point"), "steps": done, "command_seconds": j.get("seconds"),
                         "report": os.path.basename(report)}
    return report


# ---- faults of the upgrade (VER-FAULT-2110) and the way back (runbook RB-12) ----------------

def wrapper(h, name, real, body):
    """A "new binary" for a fault case: the real one, with one command replaced."""
    d = os.path.join(h.work, "fault-" + name)
    os.makedirs(d)
    path = os.path.join(d, "ubos-server")
    psql = "%s -h 127.0.0.1 -p %d -U ubos -d ubos -v ON_ERROR_STOP=1 -q" % (os.path.join(h.pg_bin, "psql"), h.pg_port)
    with open(path, "w") as fh:
        fh.write("#!/bin/sh\n# fault injection of verify/ops/ph3-6/run.py: %s\nREAL=%s\nexport PGPASSWORD=%s\nPSQL='%s'\n%s\n"
                 "exec \"$REAL\" \"$@\"\n" % (name, real, h.db_password, psql, body))
    os.chmod(path, 0o755)
    h.own()
    return path


def way_back(h, marker, earlier_version, n):
    """Runbook RB-12 as INSTALL.md section 11 writes it; the list of what went wrong."""
    problems = []
    point = marker.get("point")
    # 1. the earlier binary
    v = h.ubos("version").stdout.strip().split(" ")[-1]
    if v != earlier_version:
        shutil.copy(h.bin + ".previous", h.bin + ".back")
        os.replace(h.bin + ".back", h.bin)
        h.own()
        v = h.ubos("version").stdout.strip().split(" ")[-1]
    if v != earlier_version:
        problems.append("the installed binary is %s, not %s" % (v, earlier_version))
    # 2. the database restored to the point, in the place of the damaged one
    h.pg_ctl("-m", "fast", "-w", "stop")
    aside = "%s.failed-%d" % (h.pg_data, n)
    os.rename(h.pg_data, aside)
    r = h.ubos("restore", "--config", h.cfg, "--into", h.pg_data, "--point", point, "--port", h.pg_port)
    if r.returncode != 0:
        return problems + ["restore: " + r.stdout[-800:] + r.stderr[-800:]]
    r = h.pg_ctl("-l", h.pg_data + ".log", "-w", "-t", "600", "start")
    if r.returncode != 0:
        return problems + ["the restored cluster did not start: " + r.stderr + tail(h.pg_data + ".log")]
    for _ in range(1200):
        if h.psql("SELECT pg_is_in_recovery()").stdout.strip() == "f":
            break
        time.sleep(0.5)
    else:
        return problems + ["the restored cluster stays in recovery"]
    # 3. verified against the heads recorded at the point
    r = h.ubos("verify", "--config", h.cfg, "--point", point, "--last", "1000")
    vj = first_json(r.stdout)
    if not (r.returncode == 0 and vj.get("ok") is True and vj.get("heads_equal") is True):
        problems.append("verify: " + r.stdout[-800:] + r.stderr[-400:])
    # 4. the recovery settings removed, the cluster serves again with WAL archiving
    h.pg_ctl("-m", "fast", "-w", "stop")
    auto = os.path.join(h.pg_data, "postgresql.auto.conf")
    r = h.run("sed", "-i", "/^# restore prepared by ubos-server/,$d", auto)
    if r.returncode != 0 or "restore_command" in h.run("cat", auto).stdout:
        problems.append("postgresql.auto.conf still holds the recovery settings")
    r = h.pg_ctl("-l", h.pg_data + ".log", "-w", "start")
    if r.returncode != 0:
        return problems + ["the cluster did not start after the restore: " + r.stderr]
    if h.psql("SHOW archive_mode").stdout.strip() != "on":
        problems.append("archive_mode is not on after the restore")
    h.run("rm", "-rf", h.pg_data + ".wal", aside)
    # 5. the marker cleared, the earlier version started, a new base backup
    r = h.ubos("upgrade", "--config", h.cfg, "--clear")
    if r.returncode != 0:
        problems.append("upgrade --clear: " + r.stderr)
    h.systemctl("start")
    ready = h.ready(120)
    if ready.get("status") != "ready":
        problems.append("the earlier version does not serve: %s %s" % (ready, tail(h.log, 600)))
    r = h.ubos("backup", "base", "--config", h.cfg)
    if r.returncode != 0:
        problems.append("the base backup after the restore: " + r.stderr[-600:])
    return problems


def fault(h, n, name, what, new, earlier_version, leave, expect_step, killed):
    t0 = time.time()
    table = "ph3_6c_half_migrated_%d" % n
    before = h.heads("before-fault-%d" % n)
    r = h.ubos("upgrade", "--config", h.cfg, "--binary", new, "--service", "ubos-server")
    j = first_json(r.stdout)
    marker = first_json(h.ubos("upgrade", "--config", h.cfg, "--status").stdout).get("pending") or {}
    if killed:
        check("fault %d (%s): the upgrade command dies; the marker stays at the step it was in (%s)" % (n, what, expect_step),
              r.returncode != 0 and not j and marker.get("state") == "running" and marker.get("step") == expect_step
              and marker.get("point"), (r.returncode, r.stdout[-600:], marker))
    else:
        check("fault %d (%s): the upgrade stops with a clear error naming the step, the cause and the way back" % (n, what),
              r.returncode == 1 and j.get("ok") is False and j.get("failed_step") == expect_step
              and "injected failure" in (j.get("error") or "") and "FAILED at the step `%s`" % expect_step in r.stderr
              and "RB-12" in r.stderr and marker.get("state") == "failed" and marker.get("point") == j.get("point"),
              (r.returncode, r.stdout[-1500:], r.stderr[-800:], marker))
    has = lambda: h.psql("SELECT to_regclass('public.%s') IS NOT NULL" % table, db="ubos").stdout.strip()  # noqa: E731
    damaged = has()
    alive = h.systemctl("is-active").returncode == 0
    s = h.ubos("--config", h.cfg, timeout=120)
    check("fault %d: the node is stopped, the schema was changed by the failed migration, and the node refuses to "
          "start (exit 3) naming the restore point" % n,
          not alive and damaged == "t" and s.returncode == 3 and "did not complete" in s.stderr
          and str(marker.get("point")) in s.stderr, (alive, damaged, s.returncode, s.stderr[-600:]))
    problems = way_back(h, marker, earlier_version, n)
    check("fault %d: the way back of runbook RB-12 — earlier binary, restore to the point, verification, marker "
          "cleared, start" % n, not problems, problems)
    leave.connect()
    after = h.heads("after-fault-%d" % n)
    build_info = re.search(r'ubos_build_info\{version="([^"]+)"', h.metrics())
    check("fault %d: the heads of every VAE equal those before the upgrade (%d branches) and the schema change is gone"
          % (n, len(before or [])), before and before == after and has() == "f", (before, after, has()))
    rid = next(iter(leave.stored), None)
    if rid is None:
        check("fault %d: a stored request to read" % n, False, "none")
        return j.get("report")
    st, b, _ = h.http("GET", "/api/v1/admin/buks/item?buk=leave", token=h.admin_token)
    res, err = leave.port("E03", leave.emp["E03"]["object_id"], "balance", {"leave_type": "annual"})
    check("fault %d: the earlier version %s serves requests — sign-in, a read, a port call; the Buk is installed"
          % (n, earlier_version), build_info and build_info.group(1) == earlier_version and leave.read(rid).get("state")
          and err is None and st == 200 and b.get("version") == "2.0.0", (build_info, err, b))
    REPORT.setdefault("faults", []).append({
        "case": name, "what": what, "seconds": round(time.time() - t0, 2), "failed_step": expect_step,
        "exit_status": r.returncode, "error": j.get("error"), "marker": marker,
        "node_refused_exit": s.returncode, "heads_before": before, "heads_after": after,
        "heads_equal": bool(before) and before == after, "way_back_problems": problems,
        "report": os.path.basename(j.get("report") or "")})
    return j.get("report")


def faults(h, earlier_version, leave):
    real = os.path.join(h.work, "build", "v2", "ubos-server")
    reports = []
    new = wrapper(h, "migration", real, """case "$1" in
  version) echo "ubos-server 9.9.1-fault"; exit 0 ;;
  migrate)
    "$REAL" "$@" || exit $?
    $PSQL -c "CREATE TABLE ph3_6c_half_migrated_1 (id integer)" || exit 97
    echo "migration 9001: injected failure after the schema was changed" >&2
    exit 1 ;;
esac""")
    reports.append(fault(h, 1, "failing-migration", "a storage migration fails after it changed the schema", new,
                         earlier_version, leave, "migrations", False))
    new = wrapper(h, "killed", real, """case "$1" in
  version) echo "ubos-server 9.9.2-fault"; exit 0 ;;
  migrate)
    "$REAL" "$@" || exit $?
    $PSQL -c "CREATE TABLE ph3_6c_half_migrated_2 (id integer)" || exit 97
    exit 0 ;;
  verify) kill -9 $PPID; sleep 2; exit 1 ;;
esac""")
    reports.append(fault(h, 2, "killed-before-start",
                         "the command is killed between the migration and the start of the new version", new,
                         earlier_version, leave, "verification", True))
    return [r for r in reports if r]


# ---- transport (VER-INSP-2600 step 3) -------------------------------------------------------

def transport(h):
    out = {}
    target = "127.0.0.1:%d" % h.port
    for flag, name in (("-tls1", "TLS 1.0"), ("-tls1_1", "TLS 1.1"), ("-tls1_2", "TLS 1.2"), ("-tls1_3", "TLS 1.3")):
        r = subprocess.run(["openssl", "s_client", "-connect", target, "-servername", "localhost", "-CAfile", h.ca, flag],
                           input="", capture_output=True, text=True, timeout=60)
        text = r.stdout + r.stderr
        cipher = re.search(r"Cipher is (\S+)", text)
        established = bool(cipher) and cipher.group(1) not in ("(NONE)", "0000")
        unsupported = "unknown option" in text.lower() or "no protocols available" in text.lower()
        out[name] = {"established": established, "cipher": cipher.group(1) if established else None,
                     "client_cannot_offer": unsupported,
                     "verify": (re.search(r"Verify return code: (\d+ \([^)]*\))", text) or [None, None])[1]}
    weak = [n for n in ("TLS 1.0", "TLS 1.1", "TLS 1.2") if out[n]["established"]]
    offered = [n for n in ("TLS 1.0", "TLS 1.1", "TLS 1.2") if not out[n]["client_cannot_offer"]]
    check("transport: TLS 1.3 is accepted with a verified certificate; TLS 1.2 is refused (scanned: %s refused)"
          % ", ".join(offered), out["TLS 1.3"]["established"] and str(out["TLS 1.3"]["verify"]).startswith("0 ")
          and not weak and "TLS 1.2" in offered, out)
    s = socket.create_connection(("127.0.0.1", h.port), timeout=10)
    s.sendall(b"GET /readyz HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
    s.settimeout(15)
    try:
        answer = s.recv(200)
    except OSError:
        answer = b""
    s.close()
    check("transport: plain HTTP on the endpoint gets no HTTP answer", not answer.startswith(b"HTTP/"), answer)
    out["plain_http_answered"] = answer.startswith(b"HTTP/")
    REPORT["transport"] = out


# ---- monitoring (VER-INSP-2600 steps 1 and 2) -----------------------------------------------

def monitoring(h, evidence):
    out = os.path.join(evidence or h.work, "monitoring-check.json")
    r = subprocess.run([sys.executable, os.path.join(ROOT, "crates", "ubos-node", "ops", "monitoring_check.py"),
                        "--binary", os.path.join(h.work, "build", "v2", "ubos-server"),
                        "--metrics-url", "http://127.0.0.1:%d/metrics" % h.metrics_port, "--report", out],
                       capture_output=True, text=True)
    j = json.load(open(out)) if os.path.exists(out) else {}
    s = j.get("summary", {})
    check("monitoring: the catalogue, the exported metrics, the dashboard and the alert rules agree; %s of %s alert "
          "rules link to a runbook with diagnosis and remediation" % (s.get("alert_rules_linked"), s.get("alert_rules")),
          r.returncode == 0 and j.get("pass") is True and s.get("alert_rules") == s.get("alert_rules_linked"),
          r.stdout[-2500:] + r.stderr[-500:])
    REPORT["monitoring"] = dict(s, checks=len(j.get("checks", [])),
                                loaded_into_a_monitoring_stack=False,
                                note="Prometheus and Grafana are not installed on this machine: the rule file and the "
                                     "dashboard are checked statically, not loaded")


# ---- the browser (the Web UI on the upgraded deployment) ------------------------------------

def browser_walk(h, leave, evidence):
    if not os.path.exists(h.web):
        print("  skip browser: no built web client (clients/web/dist)", flush=True)
        REPORT["browser_walk"] = {"skipped": "no built web client"}
        return
    node = shutil.which("node")
    modules = h.a.node_path or os.environ.get("NODE_PATH") or "/opt/node-tools/node_modules"
    if not node or not os.path.exists(os.path.join(modules, "playwright")):
        print("  skip browser: Node.js with Playwright not found (--node-path)", flush=True)
        REPORT["browser_walk"] = {"skipped": "Node.js with Playwright not found"}
        return
    info = os.path.join(h.work, "web.json")
    with open(info, "w") as fh:
        json.dump(leave.info, fh)
    shots = os.path.join(h.work, "shots")
    os.makedirs(shots, exist_ok=True)
    r = subprocess.run([node, os.path.join(ROOT, "verify", "scenarios", "web", "walk.mjs"), info, shots],
                       capture_output=True, text=True, env=dict(os.environ, NODE_PATH=modules), timeout=900)
    j = first_json(r.stdout)
    check("browser: on the upgraded deployment, over TLS, an employee signs in and submits a request through the "
          "generated form, the approver approves it from the inbox, the history is read (%s screens, no console error)"
          % j.get("screenshots"), r.returncode == 0 and j.get("problems") == [] and j.get("request"),
          r.stdout[-1500:] + r.stderr[-1500:])
    REPORT["browser_walk"] = {"screens": j.get("screenshots"), "problems": j.get("problems"), "request": j.get("request")}


def browser_suite(h, v2, evidence):
    """VER-SCN-3510 with the upgraded binary, in the dev preset (its test clock), on a
    database of the same cluster."""
    h.psql("CREATE DATABASE browser_suite")
    out = os.path.join(evidence or h.work, "browser-suite.json")
    r = subprocess.run([sys.executable, os.path.join(ROOT, "verify", "scenarios", "web", "run.py"), "--backend", "postgres",
                        "--database", "host=%s port=%d user=postgres dbname=browser_suite" % (h.sock, h.pg_port),
                        "--binary", v2, "--report", out], capture_output=True, text=True, timeout=3600,
                       env=dict(os.environ, NODE_PATH=h.a.node_path or os.environ.get("NODE_PATH") or "/opt/node-tools/node_modules"))
    j = json.load(open(out)) if os.path.exists(out) else {}
    checks = j.get("checks", [])
    passed = sum(1 for c in checks if c.get("ok"))
    check("browser suite: SCN-601 … SCN-608 through the browser with the upgraded binary (dev preset, PostgreSQL): "
          "%d of %d checks" % (passed, len(checks)), r.returncode == 0 and checks and passed == len(checks),
          r.stdout[-2000:] + r.stderr[-1000:])
    REPORT["browser_suite"] = {"preset": "dev", "checks": len(checks), "passed": passed}


# ---- main ------------------------------------------------------------------------------------

def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--binary", help="the Server under test (default: built from the sources)")
    ap.add_argument("--next-binary", help="the next version (default: the sources with UBOS_BUILD_VERSION)")
    ap.add_argument("--next-version", default="0.0.1", help="the version the next binary is built to report")
    ap.add_argument("--work")
    ap.add_argument("--report")
    ap.add_argument("--evidence", help="copy the drill, upgrade and fault reports and the monitoring check here")
    ap.add_argument("--pg-bin")
    ap.add_argument("--web", default=os.path.join(ROOT, "clients", "web", "dist"))
    ap.add_argument("--node-path")
    ap.add_argument("--browser-suite", action="store_true",
                    help="also run verify/scenarios/web/run.py with the upgraded binary (dev preset)")
    ap.add_argument("--keep", action="store_true", help="keep the work directory")
    a = ap.parse_args()
    a.work = a.work or ("/var/tmp/ubos-ph3-6-%d" % os.getpid() if IS_ROOT else os.path.join(os.getcwd(), "ubos-ph3-6-%d" % os.getpid()))
    if os.path.exists(a.work):
        sys.exit("%s exists" % a.work)
    os.makedirs(a.work)
    if a.evidence:
        os.makedirs(a.evidence, exist_ok=True)
    started = time.time()
    h = Host(a)
    evidence = []
    try:
        print("== the binaries: the version under test and the next one", flush=True)
        v1, v2, version1, version2 = build(a, h.work)
        check("build: two versions (%s, then %s)" % (version1, version2), version1 and version2 and version1 != version2,
              (version1, version2))
        REPORT["versions"] = {"under_test": version1, "next": version2}

        print("== installation by the guide, timed (INSTALL.md sections 2-7; NR-OPER-001)", flush=True)
        steps, t0 = [], time.time()
        installed = install(h, v1, steps)
        seconds = round(time.time() - t0, 2)
        REPORT["installation"] = {"seconds": seconds, "limit_seconds": 1800, "steps": steps,
                                  "timed": "from the empty host directory to a ready node with a signed-in "
                                           "administrator and the first base backup; scripted, without the download "
                                           "of the packages"}
        check("install: %.0f s from the empty host to a ready node with an administrator and a base backup "
              "(at most 30 minutes)" % seconds, installed and seconds <= 1800, seconds)
        if not installed:
            raise SystemExit(1)

        print("== the production preset (FR-OPS-014)", flush=True)
        production(h)

        print("== the leave Buk 2.0 and the January of the sample year (INSTALL.md section 8)", flush=True)
        leave = leave_install(h)
        if leave is None:
            raise SystemExit(1)
        for rid in ("R001", "R002", "R003", "R004", "R005", "R006"):
            leave.submit(rid)
        for rid in ("R001", "R002"):
            leave.decide(rid)

        print("== backup and restore drill (INSTALL.md section 10; FR-OPS-023)", flush=True)
        evidence.append(("drill-report.json", drill(h)))

        print("== in-place upgrade to the next version (INSTALL.md section 11; FR-OPS-034)", flush=True)
        evidence.append(("upgrade-report.json", upgrade(h, v2, version1, version2, leave)))
        for rid in ("R004", "R005", "R006"):
            leave.decide(rid)
        leave.balances("2027-01")
        leave.submit("R007")
        leave.decide("R007")
        leave.balances("2027-02")
        leave.submit("R009")
        leave.decide("R009")
        leave.balances("2027-02")
        browser_walk(h, leave, a.evidence)
        if a.browser_suite:
            print("== the browser scenarios with the upgraded binary (dev preset)", flush=True)
            browser_suite(h, v2, a.evidence)

        print("== monitoring and transport (VER-INSP-2600)", flush=True)
        monitoring(h, a.evidence)
        transport(h)

        print("== faults of the upgrade and the way back (VER-FAULT-2110, runbook RB-12)", flush=True)
        for i, path in enumerate(faults(h, version2, leave), 1):
            evidence.append(("fault-%d-upgrade-report.json" % i, path))
    finally:
        try:
            h.systemctl("stop")
            if os.path.exists(h.pg_data):
                h.pg_ctl("-m", "fast", "-w", "stop")
        except Exception as e:  # noqa: BLE001
            print("cleanup: %s" % e, flush=True)
        failed = [c for c in CHECKS if not c["ok"]]
        report = {"suite": "SUITE-NOD-OPS", "part": "PH-3 (step 6, DEC-124)",
                  "items": ["VER-SCN-3520", "VER-FAULT-2110", "VER-INSP-2600"], "exit": "EXIT-3-21",
                  "pass": not failed and bool(CHECKS), "checks_passed": len(CHECKS) - len(failed), "checks_total": len(CHECKS),
                  "host": {"system": platform.platform(), "machine": platform.machine(), "cpus": os.cpu_count(),
                           "simulated": "a directory tree with its own PostgreSQL cluster and a stand-in for systemctl"},
                  "seconds": round(time.time() - started, 1)}
        report.update(REPORT)
        report["checks"] = CHECKS
        if a.evidence:
            for name, path in evidence:
                if path and os.path.exists(path):
                    shutil.copy(path, os.path.join(a.evidence, name))
        if a.report:
            os.makedirs(os.path.dirname(os.path.abspath(a.report)), exist_ok=True)
            with open(a.report, "w", encoding="utf-8") as fh:
                json.dump(report, fh, indent=1)
                fh.write("\n")
        print("\nSUITE-NOD-OPS (PH-3): %d of %d checks passed (%.0f s)" % (len(CHECKS) - len(failed), len(CHECKS),
                                                                         report["seconds"]), flush=True)
        if not a.keep:
            shutil.rmtree(a.work, ignore_errors=True)
    sys.exit(1 if failed or not CHECKS else 0)


if __name__ == "__main__":
    main()

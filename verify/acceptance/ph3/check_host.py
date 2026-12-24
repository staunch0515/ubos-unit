#!/usr/bin/env python3
"""The host check of the PH-3 acceptance (PH-3 step 8a/8b, DEC-131 items 1, 2 and 6).

Run on the host the owner provides, before the installation (what INSTALL.md section 1
requires) and again after it. It checks:

  the system      Linux, x86-64, Ubuntu 24.04 LTS (recommended), at least 4 cores, 8 GB of
                  memory and 50 GB of free disk, systemd, Python 3.11 or later, `openssl`,
                  `tar`, `curl`, `jq`
  PostgreSQL      version 16 with its server tools (`pg_ctl`, `pg_basebackup`), the
                  extension `btree_gist`, the server answering on its port
  the clock       synchronised by NTP (`timedatectl`: System clock synchronized: yes)
  the ports       443 (the endpoint), 9464 (metrics, loopback), 5432 (PostgreSQL, loopback),
                  9090 and 9093 (Prometheus, Alertmanager): free before the installation,
                  held by the right process after it
  the software    the `ubos-server` binary (installed, or in the unpacked package), the web
                  client, the archives of the `leave` Buk with their verification records
                  (`buks/leave/dist/`), the monitoring files, and what the kit itself needs

Every finding prints what is missing and how to fix it. Required findings fail the check
(exit status 1); advisory ones are listed and do not. A signed JSON report is written to
`verify/reports/ph3-8/host/check-host-<time>.json`.

    python3 verify/acceptance/ph3/check_host.py [--stage before-install|after-install]
            [--binary PATH] [--web DIR] [--config /etc/ubos/ubos.toml] [--key FILE] [--out DIR]

Standard library only. Run it as root (or with sudo) after the installation, so that it
can read the configuration and see the owners of the listening ports.
"""

import argparse
import glob
import json
import os
import platform
import re
import shutil
import socket
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import kit  # noqa: E402

ADVISORIES = []
ARCHIVES = ["leave-1.0.0.buk", "leave-1.1.0.buk", "leave-2.0.0.buk", "publisher.json", "verifier.json",
            "leave-1.0.0.verification.json", "leave-1.1.0.verification.json", "leave-2.0.0.verification.json",
            "leave-1.1.0.upgrade.verification.json", "leave-2.0.0.upgrade.verification.json"]


def need(name, ok, found, fix, simulated=False):
    """A required finding. In a dry run (`simulated`) what the container cannot have is
    recorded as not run."""
    if simulated and not ok:
        kit.check(name, None, "not checked in the dry run (found: %s)" % (found,), simulated=True)
        return False
    if not kit.check(name, ok, "found: %s" % (found,), simulated=simulated):
        print("         fix: " + fix, flush=True)
        kit.CHECKS[-1]["fix"] = fix
    return bool(ok)


def advise(name, ok, found, fix):
    """An advisory finding: listed, not counted."""
    print(("  ok   " if ok else "  NOTE ") + name + ("" if ok else "  found: %s" % (found,)), flush=True)
    if not ok:
        print("         advice: " + fix, flush=True)
    ADVISORIES.append({"advisory": name, "ok": bool(ok), "found": None if ok else str(found)[:600],
                       "advice": None if ok else fix})
    return bool(ok)


def out(*cmd, timeout=30):
    try:
        r = subprocess.run(list(cmd), capture_output=True, text=True, timeout=timeout)
        return r.returncode, (r.stdout + r.stderr).strip()
    except (OSError, subprocess.TimeoutExpired) as e:
        return 127, str(e)


def listeners():
    """Listening TCP sockets: port -> [(address, process)] (from `ss`)."""
    code, text = out("ss", "-ltnpH")
    found = {}
    if code != 0:
        return None
    for line in text.splitlines():
        cols = line.split()
        if len(cols) < 4:
            continue
        addr, _, port = cols[3].rpartition(":")
        proc = re.search(r'users:\(\("([^"]+)"', line)
        try:
            found.setdefault(int(port), []).append((addr.strip("[]"), proc.group(1) if proc else "?"))
        except ValueError:
            pass
    return found


def system(a, facts):
    rel = kit.os_release()
    facts["os_release"] = {k: rel.get(k) for k in ("ID", "VERSION_ID", "PRETTY_NAME")}
    need("the system is Linux", platform.system() == "Linux", platform.system(), "install on a Linux host (INSTALL.md section 1)")
    need("the architecture is x86-64", platform.machine() in ("x86_64", "amd64"), platform.machine(),
         "DEC-131 item 6 names Linux x86_64; on ARM64 build the package for aarch64 and state it in the acceptance record")
    advise("the distribution is Ubuntu 24.04 LTS (recommended)", rel.get("ID") == "ubuntu" and rel.get("VERSION_ID") == "24.04",
           rel.get("PRETTY_NAME"), "another distribution with systemd and PostgreSQL 16 works; name it in the acceptance record")
    cpus, mem = os.cpu_count() or 0, kit.memory_bytes() or 0
    need("at least 4 CPU cores", cpus >= 4, "%d cores" % cpus, "give the host at least 4 cores (DEC-131 item 6)")
    need("at least 8 GB of memory", mem >= 7.5 * 2 ** 30, "%.1f GiB" % (mem / 2 ** 30), "give the host at least 8 GB (DEC-131 item 6)")
    advise("16 GB of memory (the figure of INSTALL.md section 1)", mem >= 15 * 2 ** 30, "%.1f GiB" % (mem / 2 ** 30),
           "8 GB meets DEC-131; 16 GB is what the installation guide recommends for production")
    disks = {}
    for label, path in (("data", a.data_dir), ("backups", a.backup_dir)):
        p = path
        while p and not os.path.exists(p):
            p = os.path.dirname(p)
        u = shutil.disk_usage(p or "/")
        disks[label] = {"path": path, "checked_at": p, "free_gb": round(u.free / 1e9, 1), "total_gb": round(u.total / 1e9, 1),
                        "device": os.stat(p or "/").st_dev}
    facts["disks"] = disks
    facts["min_disk_gb"] = a.min_disk_gb
    need("at least %d GB of free disk for the data (%s)" % (a.min_disk_gb, a.data_dir), disks["data"]["free_gb"] >= a.min_disk_gb,
         "%s GB free at %s" % (disks["data"]["free_gb"], disks["data"]["checked_at"]),
         "free or add disk space: DEC-131 item 6 asks for 50 GB")
    advise("the backups (%s) are on another file system than the data" % a.backup_dir,
           disks["data"]["device"] != disks["backups"]["device"], "the same device",
           "mount the backup directory from another disk or a network share (INSTALL.md section 1); state it in the record if not")
    need("systemd is the init system", os.path.isdir("/run/systemd/system") and shutil.which("systemctl"),
         "no /run/systemd/system", "the installation guide runs the node under systemd: use a host (not a container) with systemd",
         simulated=bool(a.simulated))
    need("Python 3.11 or later (the kit reads ubos.toml with tomllib)", sys.version_info >= (3, 11), platform.python_version(),
         "apt-get install python3 (Ubuntu 24.04 ships 3.12)")
    for tool, fix in (("openssl", "apt-get install openssl"), ("tar", "apt-get install tar"),
                      ("curl", "apt-get install curl"), ("jq", "apt-get install jq (INSTALL.md section 8 uses it)"),
                      ("ss", "apt-get install iproute2")):
        need("`%s` is installed" % tool, shutil.which(tool), "not on the PATH", fix)
    need("reports can be signed (Python `cryptography`, or `openssl` with Ed25519)", kit.crypto_backend(), "neither",
         "apt-get install openssl (or python3-cryptography)")
    facts["signing"] = kit.crypto_backend()


def postgres(a, facts):
    pg_bin = a.pg_bin or "/usr/lib/postgresql/16/bin"
    code, version = out(os.path.join(pg_bin, "postgres"), "--version")
    if code != 0:
        code, version = out("psql", "--version")
    major = re.search(r"(\d+)\.\d+", version or "")
    facts["postgresql"] = version
    need("PostgreSQL 16 is installed", major and int(major.group(1)) == 16, version or "not found",
         "apt-get install postgresql-16 (INSTALL.md section 1); PostgreSQL 17 or later works too — name it in the record")
    for tool in ("pg_ctl", "pg_basebackup", "initdb"):
        need("the PostgreSQL server tool `%s` is present (the restore drill starts an instance of its own)" % tool,
             os.path.exists(os.path.join(pg_bin, tool)) or shutil.which(tool), "not in %s" % pg_bin,
             "apt-get install postgresql-16, or pass --pg-bin DIR (and `--pg-bin` to `ubos-server drill`)")
    share = glob.glob("/usr/share/postgresql/*/extension/btree_gist.control")
    need("the extension btree_gist is available", bool(share), "no btree_gist.control",
         "apt-get install postgresql-contrib (on Ubuntu it is part of postgresql-16)")
    code, text = out(os.path.join(pg_bin, "pg_isready") if os.path.exists(os.path.join(pg_bin, "pg_isready")) else "pg_isready",
                     "-h", "127.0.0.1", "-p", str(a.pg_port))
    need("the PostgreSQL server answers on 127.0.0.1:%d" % a.pg_port, code == 0, text,
         "systemctl enable --now postgresql (on the container of the dry run: pg_ctlcluster 16 main start)")


def clock(a, facts):
    code, text = out("timedatectl", "show", "-p", "NTPSynchronized", "--value")
    synced = code == 0 and text.strip() == "yes"
    how = "timedatectl"
    if not synced and shutil.which("chronyc"):
        code, text2 = out("chronyc", "tracking")
        synced = code == 0 and "Leap status     : Normal" in text2
        how, text = "chronyc tracking", text2[:200]
    facts["clock"] = {"synchronised": synced, "by": how, "utc_now": kit.now()}
    need("the clock is synchronised by NTP", synced, text or "timedatectl gives no answer",
         "timedatectl set-ntp true (or install chrony); then `timedatectl` must report `System clock synchronized: yes`",
         simulated=bool(a.simulated))


def ports(a, facts, installed):
    found = listeners()
    if found is None:
        need("the listening ports can be read (`ss -ltnp`)", False, "ss failed", "apt-get install iproute2; run as root")
        return
    facts["listeners"] = {str(p): v for p, v in sorted(found.items()) if p in (80, 443, 5432, 9090, 9093, 9464, 3000, a.port)}
    held = found.get(a.port, [])
    names = sorted({p for _, p in held})
    if installed:
        need("port %d is held by ubos-server (the endpoint, TLS 1.3)" % a.port, names == ["ubos-server"] or (names == ["?"] and held),
             names or "nothing listens", "systemctl enable --now ubos-server; journalctl -u ubos-server (INSTALL.md section 6)")
        m = found.get(a.metrics_port, [])
        need("port %d (metrics) listens on the loopback interface only" % a.metrics_port,
             m and all(addr in ("127.0.0.1", "::1") for addr, _ in m), m or "nothing listens",
             'telemetry.metrics_listen = "127.0.0.1:9464" in /etc/ubos/ubos.toml (INSTALL.md sections 9, 13)')
    else:
        need("port %d is free for the endpoint" % a.port, not held, held,
             "stop the service that holds it (a web server, a reverse proxy): the Server terminates TLS itself")
        need("port %d is free for the metrics listener" % a.metrics_port, not found.get(a.metrics_port),
             found.get(a.metrics_port), "stop the process that holds it, or change telemetry.metrics_listen")
    pg = found.get(a.pg_port, [])
    advise("PostgreSQL (port %d) listens on the loopback interface only" % a.pg_port,
           pg and all(addr in ("127.0.0.1", "::1") for addr, _ in pg), pg or "nothing listens",
           "listen_addresses = 'localhost' in postgresql.conf (INSTALL.md section 3)")
    advise("nothing serves plain HTTP on port 80", not found.get(80), found.get(80),
           "the Server does not serve port 80; redirect at the DNS or the load balancer of the organisation")
    for port, what in ((9090, "Prometheus"), (9093, "Alertmanager")):
        p = found.get(port, [])
        if installed:
            advise("%s listens on port %d (needed by `run_host.py monitoring`)" % (what, port), bool(p), "nothing listens",
                   "apt-get install prometheus prometheus-alertmanager and load the files of INSTALL.md section 9")
        else:
            advise("port %d is free for %s" % (port, what), not p, p, "another process holds the port: move it or name the port to the kit")
    code, text = out("ufw", "status")
    facts["firewall"] = text[:600] if code == 0 else "ufw not installed or not readable"
    advise("a firewall admits 443 and SSH only (INSTALL.md section 13)", code == 0 and "Status: active" in text, facts["firewall"][:120],
           "ufw default deny incoming; ufw allow 22/tcp; ufw allow 443/tcp; ufw enable — or the firewall of the network, named in the record")


def software(a, facts, installed):
    binary = a.binary
    if not binary:
        candidates = ["/usr/local/bin/ubos-server"] + sorted(glob.glob(os.path.join(os.getcwd(), "ubos-server-*", "bin", "ubos-server")))
        binary = next((c for c in candidates if os.path.exists(c)), candidates[0])
    code, text = out(binary, "version") if os.path.exists(binary) else (127, "no such file")
    need("the ubos-server binary is present and runs (%s)" % binary, code == 0 and text.startswith("ubos-server "), text,
         "copy the release package to the host and unpack it (INSTALL.md section 2), or pass --binary PATH; "
         "it is built with crates/ubos-node/packaging/build.sh")
    if code == 0:
        facts["binary"] = {"path": binary, "version": text.split()[-1], "sha256": kit.sha256(binary)}
        code, ldd = out("ldd", binary)
        advise("the binary is static (no system library needed)", "not a dynamic executable" in ldd or "statically linked" in ldd,
               ldd[:160], "a dynamic build runs when its libraries are on the host; the release package is static")
    web = a.web or next((d for d in ["/usr/local/share/ubos/web"] + sorted(glob.glob(os.path.join(os.getcwd(), "ubos-server-*", "web")))
                         + [os.path.join(kit.ROOT, "clients", "web", "dist")] if os.path.exists(os.path.join(d, "index.html"))), None)
    need("the built web client is present (index.html)", web and os.path.exists(os.path.join(web, "index.html")), web,
         "use the directory web/ of the package, or build it: cd clients/web && npm ci && npm run build; pass --web DIR")
    facts["web"] = web
    missing = [n for n in ARCHIVES if not os.path.exists(os.path.join(kit.DIST, n))]
    need("the archives of the leave Buk 1.0, 1.1 and 2.0 with their verification records are in buks/leave/dist/",
         not missing, "missing: %s" % ", ".join(missing),
         "copy buks/leave/dist/ from the build machine (bash buks/leave/build.sh writes it; it is not committed)")
    if not missing:
        roots = {}
        for v in ("1.0.0", "1.1.0", "2.0.0"):
            with open(os.path.join(kit.DIST, "leave-%s.buk" % v), encoding="utf-8") as fh:
                roots[v] = json.load(fh).get("root")
        facts["buk_archive_roots"] = roots
        newest_source = max(os.path.getmtime(os.path.join(base, f)) for v in ("v1.0", "v1.1", "v2.0")
                            for base, _, files in os.walk(os.path.join(kit.BUK, v)) for f in files)
        oldest = min(os.path.getmtime(os.path.join(kit.DIST, n)) for n in ARCHIVES)
        need("the archives are not older than the sources of the checkout (otherwise the demonstration rebuilds them, "
             "which needs `forge`)", oldest >= newest_source, "a source file is newer than an archive",
             "copy dist/ after the checkout, or: touch buks/leave/dist/* (when the archives are those of this commit)")
    mon = [os.path.join(kit.PACKAGING, "monitoring", n) for n in ("prometheus.yml", "ubos-alerts.yml", "runbooks.md",
                                                                  "ubos-dashboard.json", "metrics-catalogue.md")]
    need("the monitoring files of the node are in the checkout", all(os.path.exists(p) for p in mon),
         [p for p in mon if not os.path.exists(p)], "check out the repository at the commit of the acceptance")
    need("the demonstration and the scenario helpers are in the checkout",
         all(os.path.exists(os.path.join(kit.ROOT, p)) for p in ("buks/leave/demo/run.py", "verify/scenarios/web/setup.py",
                                                                "verify/scenarios/server/scn_packages.py", "verify/ops/ph3-6/run.py")),
         "missing", "check out the whole repository, not the kit alone")
    code, commit = out("git", "-C", kit.ROOT, "rev-parse", "HEAD")
    facts["repository_commit"] = commit if code == 0 else None
    if installed:
        cfg = None
        try:
            cfg = kit.load_config(a.config)
        except (OSError, ValueError) as e:
            need("the configuration %s can be read" % a.config, False, e, "run as root; INSTALL.md section 4 writes the file")
        if cfg:
            server = cfg.get("server", {})
            need("the configuration names the production preset", server.get("preset") == "production", server.get("preset"),
                 'preset = "production" (ubos.production.toml.example)')
            need("the VAE is acme (the leave Buk is built for that authority, finding LV-2)", server.get("vae") == "acme",
                 server.get("vae"), 'vae = "acme" in [server]; a VAE of another name needs a Buk built for it')
            facts["public_url"] = server.get("public_url")
            host, port = kit.host_port(server.get("public_url", ""), 443)
            try:
                resolved = sorted({x[4][0] for x in socket.getaddrinfo(host, port)})
            except OSError as e:
                resolved = str(e)
            need("the name of the Server (%s) resolves on this host" % host, isinstance(resolved, list), resolved,
                 "add the DNS record of the Server, or the name to /etc/hosts when the host is internal")
            facts["resolves_to"] = resolved


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--stage", choices=["before-install", "after-install"],
                    help="default: after-install when the configuration and the installed binary exist")
    ap.add_argument("--binary", help="ubos-server (default /usr/local/bin/ubos-server, else ./ubos-server-*/bin/ubos-server)")
    ap.add_argument("--web", help="the built web client (default /usr/local/share/ubos/web, the package, clients/web/dist)")
    ap.add_argument("--config", default="/etc/ubos/ubos.toml")
    ap.add_argument("--data-dir", default="/var/lib/postgresql")
    ap.add_argument("--backup-dir", default="/var/backups/ubos")
    ap.add_argument("--pg-bin")
    ap.add_argument("--min-disk-gb", type=int, default=50, help="free disk asked for (DEC-131 item 6: 50)")
    ap.add_argument("--pg-port", type=int, default=5432)
    ap.add_argument("--port", type=int, default=443, help="the port of the endpoint (server.listen)")
    ap.add_argument("--metrics-port", type=int, default=9464)
    ap.add_argument("--key", help="the runner key file that signs the report (64 hexadecimal digits)")
    ap.add_argument("--out", default=os.path.join(kit.REPORTS, "host"))
    ap.add_argument("--simulated", help="mark the report as a dry run and say what is simulated")
    a = ap.parse_args()
    started = time.time()
    installed = a.stage == "after-install" if a.stage else (
        os.path.exists(a.config) and os.path.exists(a.binary or "/usr/local/bin/ubos-server"))
    stage = "after-install" if installed else "before-install"
    facts = {}
    print("== host check (%s)" % stage, flush=True)
    system(a, facts)
    print("== PostgreSQL", flush=True)
    postgres(a, facts)
    print("== clock", flush=True)
    clock(a, facts)
    print("== ports", flush=True)
    ports(a, facts, installed)
    print("== software", flush=True)
    software(a, facts, installed)
    rep = kit.report("8b", "host check (%s)" % stage, ["EXIT-3-21"], started, simulated=a.simulated, stage=stage,
                     facts=facts, advisories=ADVISORIES, advisories_open=sum(1 for x in ADVISORIES if not x["ok"]))
    code = kit.finish(os.path.join(a.out, "check-host-%s-%s.json" % (stage, kit.stamp())), rep, a.key)
    todo = [c for c in kit.CHECKS if c["ok"] is False]
    if todo:
        print("\nmissing (%d):" % len(todo))
        for c in todo:
            print("  - %s\n      fix: %s" % (c["check"], c.get("fix", "")))
    sys.exit(code)


if __name__ == "__main__":
    main()

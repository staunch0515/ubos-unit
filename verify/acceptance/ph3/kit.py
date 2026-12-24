#!/usr/bin/env python3
"""What the scripts of the PH-3 acceptance kit share (PH-3 step 8a, DEC-131 item 1).

- the record of the checks of a run and its report;
- the signature of a report: Ed25519 over the canonical JSON of the report without its
  member `signature`, written as `{"alg": "ed25519", "key": <hex>, "sig": <hex>}` — the form
  of the runner reports of `forge conform --key` (`crates/ubos-forge/src/main.rs`), which
  `verify/tools/conf_compare.py` verifies. The key file holds 64 hexadecimal digits; without
  one the key is made for the run and its public key is part of the report;
- the Server over HTTPS (`Api`), usable by the UBTP helper of the scenario scripts
  (`verify/scenarios/server/scn_packages.py`, `Ubtp`);
- the TLS probe of an endpoint with `openssl s_client`;
- the facts of the host and the configuration of the node.

As a command it checks the signature of reports:

    python3 verify/acceptance/ph3/kit.py check FILE... [--key <public key, hex>]

and prints the date table of the acceptance by people from its first day:

    python3 verify/acceptance/ph3/kit.py dates 2027-01-11 [people.json]

Standard library only, plus `openssl`. Python 3.11 or later (`tomllib`).
"""

import base64
import datetime
import hashlib
import json
import os
import platform
import re
import shutil
import socket
import ssl
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request

KIT = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(KIT)))
REPORTS = os.path.join(ROOT, "verify", "reports", "ph3-8")
PACKAGING = os.path.join(ROOT, "crates", "ubos-node", "packaging")
BUK = os.path.join(ROOT, "buks", "leave")
DIST = os.path.join(BUK, "dist")
IS_ROOT = os.geteuid() == 0

CHECKS = []


def check(name, ok, detail="", simulated=False):
    """Record a check. `ok` None means the check was not run (it does not count as passed)."""
    c = {"check": name, "ok": None if ok is None else bool(ok),
         "detail": None if ok else str(detail)[:3000]}
    if simulated:
        c["simulated"] = True
    CHECKS.append(c)
    mark = "  skip " if ok is None else ("  ok   " if ok else "  FAIL ")
    print(mark + name + ("  [simulated]" if simulated else "") + ("" if ok else "  " + str(detail)[:1200]), flush=True)
    return bool(ok)


def now():
    return datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def stamp():
    return datetime.datetime.now(datetime.timezone.utc).strftime("%Y%m%dT%H%M%SZ")


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as fh:
        for block in iter(lambda: fh.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def first_json(text):
    """The first JSON document of a text (a command prints its report, then messages)."""
    text = (text or "").strip()
    if not text.startswith(("{", "[")):
        return {}
    try:
        return json.JSONDecoder().raw_decode(text)[0]
    except ValueError:
        return {}


# ---- the signature of a report ---------------------------------------------------------------

def canonical(v):
    return json.dumps(v, sort_keys=True, separators=(",", ":"), ensure_ascii=False)


_PKCS8 = bytes.fromhex("302e020100300506032b657004220420")     # an Ed25519 private key, then the 32 bytes
_SPKI = bytes.fromhex("302a300506032b6570032100")               # an Ed25519 public key, then the 32 bytes


def _pem(kind, der):
    return "-----BEGIN %s-----\n%s\n-----END %s-----\n" % (kind, base64.encodebytes(der).decode().strip(), kind)


def _openssl(args, data=None):
    r = subprocess.run(["openssl"] + args, input=data, capture_output=True)
    if r.returncode != 0:
        raise RuntimeError("openssl %s: %s" % (args[0], r.stderr.decode(errors="replace")[:400]))
    return r.stdout


def crypto_backend():
    try:
        import cryptography  # noqa: F401
        return "cryptography"
    except ImportError:
        return "openssl" if shutil.which("openssl") else None


def _sign(seed, message):
    """(public key, signature) of `message` under the Ed25519 key of `seed` (32 bytes)."""
    try:
        from cryptography.hazmat.primitives import serialization
        from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
        key = Ed25519PrivateKey.from_private_bytes(seed)
        public = key.public_key().public_bytes(serialization.Encoding.Raw, serialization.PublicFormat.Raw)
        return public, key.sign(message)
    except ImportError:
        pass
    d = tempfile.mkdtemp(prefix="kit-key-")
    try:
        key, msg = os.path.join(d, "key.pem"), os.path.join(d, "msg")
        with open(os.open(key, os.O_WRONLY | os.O_CREAT, 0o600), "w") as fh:
            fh.write(_pem("PRIVATE KEY", _PKCS8 + seed))
        with open(msg, "wb") as fh:
            fh.write(message)
        public = _openssl(["pkey", "-in", key, "-pubout", "-outform", "DER"])[-32:]
        return public, _openssl(["pkeyutl", "-sign", "-inkey", key, "-rawin", "-in", msg])
    finally:
        shutil.rmtree(d, ignore_errors=True)


def _verify(public, signature, message):
    try:
        from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey
        try:
            Ed25519PublicKey.from_public_bytes(public).verify(signature, message)
            return True
        except Exception:  # noqa: BLE001 - any failure is "does not verify"
            return False
    except ImportError:
        pass
    d = tempfile.mkdtemp(prefix="kit-key-")
    try:
        names = {n: os.path.join(d, n) for n in ("pub.pem", "msg", "sig")}
        with open(names["pub.pem"], "w") as fh:
            fh.write(_pem("PUBLIC KEY", _SPKI + public))
        for n, data in (("msg", message), ("sig", signature)):
            with open(names[n], "wb") as fh:
                fh.write(data)
        r = subprocess.run(["openssl", "pkeyutl", "-verify", "-pubin", "-inkey", names["pub.pem"], "-rawin",
                            "-in", names["msg"], "-sigfile", names["sig"]], capture_output=True)
        return r.returncode == 0
    finally:
        shutil.rmtree(d, ignore_errors=True)


def seed_of(key_file):
    """The 32 bytes of a runner key file (64 hexadecimal digits); None makes a key for the run."""
    if not key_file:
        return os.urandom(32), "made for this run (no --key)"
    text = open(key_file, encoding="utf-8").read().strip()
    if not re.fullmatch(r"[0-9a-fA-F]{64}", text):
        raise SystemExit("%s: a runner key file holds 64 hexadecimal digits (openssl rand -hex 32)" % key_file)
    return bytes.fromhex(text), "file"


def sign(report, key_file=None):
    """Sign a report in place and return it."""
    seed, source = seed_of(key_file)
    report.pop("signature", None)
    report["runner_key"] = source
    public, sig = _sign(seed, canonical(report).encode("utf-8"))
    report["signature"] = {"alg": "ed25519", "key": public.hex(), "sig": sig.hex()}
    return report


def verified(report, public_key=None):
    """True when the signature of a report verifies (and names `public_key`, when given)."""
    sig = report.get("signature") or {}
    if sig.get("alg") != "ed25519" or not sig.get("key") or not sig.get("sig"):
        return False
    if public_key and sig["key"].lower() != public_key.lower():
        return False
    body = {k: v for k, v in report.items() if k != "signature"}
    try:
        return _verify(bytes.fromhex(sig["key"]), bytes.fromhex(sig["sig"]), canonical(body).encode("utf-8"))
    except ValueError:
        return False


def write_report(path, report, key_file=None):
    os.makedirs(os.path.dirname(os.path.abspath(path)), exist_ok=True)
    sign(report, key_file)
    with open(path, "w", encoding="utf-8") as fh:
        json.dump(report, fh, indent=1, ensure_ascii=False)
        fh.write("\n")
    print("report: %s (signed, key %s…)" % (path, report["signature"]["key"][:16]), flush=True)
    return path


def report(part, title, exits, started, simulated=None, **more):
    """The common members of a report of the kit; the checks recorded so far are its checks."""
    counted = [c for c in CHECKS if c["ok"] is not None]
    failed = [c for c in counted if not c["ok"]]
    out = {
        "kit": "ph3-acceptance", "phase": "PH-3", "step": "8", "decision": "DEC-131",
        "part": part, "title": title, "exit": exits,
        "pass": bool(counted) and not failed,
        "checks_passed": len(counted) - len(failed), "checks_total": len(counted),
        "checks_not_run": len(CHECKS) - len(counted),
        "at": now(), "seconds": round(time.time() - started, 1),
        "host": host_facts(),
        # a dry run in the container is not acceptance evidence
        "simulated": simulated,
        "acceptance_evidence": simulated is None,
    }
    out.update(more)
    out["checks"] = list(CHECKS)
    return out


def finish(path, rep, key_file):
    write_report(path, rep, key_file)
    print("%s: %d of %d checks passed%s — %s" % (
        rep["title"], rep["checks_passed"], rep["checks_total"],
        ", %d not run" % rep["checks_not_run"] if rep["checks_not_run"] else "",
        "PASS" if rep["pass"] else "FAIL"), flush=True)
    if rep.get("simulated"):
        print("NOTE: simulated (%s) — a dry run, not acceptance evidence" % rep["simulated"], flush=True)
    return 0 if rep["pass"] else 1


def evidence_file(src, dst_dir, name=None):
    """Copy an evidence file beside the report; its name, size and SHA-256."""
    os.makedirs(dst_dir, exist_ok=True)
    dst = os.path.join(dst_dir, name or os.path.basename(src))
    shutil.copyfile(src, dst)
    return {"file": os.path.basename(dst), "bytes": os.path.getsize(dst), "sha256": sha256(dst)}


# ---- the host ---------------------------------------------------------------------------------

def os_release():
    out = {}
    try:
        for line in open("/etc/os-release", encoding="utf-8"):
            k, _, v = line.strip().partition("=")
            if k:
                out[k] = v.strip('"')
    except OSError:
        pass
    return out


def memory_bytes():
    try:
        for line in open("/proc/meminfo"):
            if line.startswith("MemTotal:"):
                return int(line.split()[1]) * 1024
    except OSError:
        pass
    return None


def host_facts():
    rel = os_release()
    return {"hostname": socket.gethostname(), "system": platform.platform(), "machine": platform.machine(),
            "os": rel.get("PRETTY_NAME"), "cpus": os.cpu_count(), "memory_bytes": memory_bytes(),
            "python": platform.python_version()}


def as_user(user):
    """The prefix that runs a command as `user` (nothing when it is the current user)."""
    if not user:
        return []
    try:
        import pwd
        if pwd.getpwuid(os.geteuid()).pw_name == user:
            return []
    except KeyError:
        pass
    return ["runuser", "-u", user, "--"] if IS_ROOT else ["sudo", "-n", "-u", user, "--"]


def run(args, user=None, env=None, timeout=1800, stdin=None, path_first=None):
    """Run a command (as `user`); no development switch of the node leaks in."""
    e = dict(os.environ)
    for name in ("UBOS_ADMIN", "UBOS_FAULT_AFTER_STEP", "UBOS_FAULT_BUK_SIGNATURE"):
        e.pop(name, None)
    if path_first:
        e["PATH"] = path_first + os.pathsep + e.get("PATH", "")
    e.update(env or {})
    return subprocess.run(as_user(user) + [str(x) for x in args], capture_output=True, text=True, env=e,
                          timeout=timeout, input=stdin)


def load_config(path):
    """The configuration of the node (`ubos.toml`) as a dictionary."""
    import tomllib
    with open(path, "rb") as fh:
        return tomllib.load(fh)


def secret_ref(ref):
    """The text a `file:` reference of the configuration names."""
    if isinstance(ref, str) and ref.startswith("file:"):
        return open(ref[5:], encoding="utf-8").read().strip()
    return None


def host_port(addr, default_port):
    m = re.match(r"^(?:\w+://)?(\[[^\]]+\]|[^:/]+)(?::(\d+))?", addr or "")
    return (m.group(1).strip("[]"), int(m.group(2) or default_port)) if m else (None, default_port)


# ---- the Server over HTTPS ---------------------------------------------------------------------

class Api:
    """The API of a Server at `base` (https, TLS 1.3; `cafile` for a private authority; http
    for the acceptance instance on the loopback interface)."""

    def __init__(self, base, tenant="acme", cafile=None):
        self.base, self.tenant, self.cafile = base.rstrip("/"), tenant, cafile
        handlers = [urllib.request.ProxyHandler({})]
        if self.base.startswith("https"):
            ctx = ssl.create_default_context(cafile=cafile)
            ctx.minimum_version = ssl.TLSVersion.TLSv1_3
            handlers.append(urllib.request.HTTPSHandler(context=ctx))
        self.opener = urllib.request.build_opener(*handlers)

    def http(self, method, path, body=None, token=None, headers=None, timeout=300):
        h = {"content-type": "application/json"}
        if token:
            h["authorization"] = "Bearer " + token
        h.update(headers or {})
        data = None if body is None else json.dumps(body).encode()
        url = path if path.startswith("http") else self.base + path
        req = urllib.request.Request(url, method=method, headers=h, data=data)
        try:
            with self.opener.open(req, timeout=timeout) as r:
                text = r.read()
                try:
                    return r.status, json.loads(text or b"null"), r.headers
                except ValueError:
                    return r.status, text.decode(errors="replace"), r.headers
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
            raise SystemExit("sign-in of %s at %s: %s %s" % (user, self.base, st, json.dumps(r)[:300]))
        return r["token"]

    def ready(self, seconds=60):
        until, last = time.time() + seconds, None
        while True:
            try:
                st, r, _ = self.http("GET", "/readyz", timeout=5)
                if st == 200 and isinstance(r, dict):
                    return r
                last = (st, r)
            except Exception as e:  # noqa: BLE001
                last = e
            if time.time() > until:
                return {"error": str(last)}
            time.sleep(0.5)


def fetch(url, timeout=30):
    """GET a plain-HTTP address of this host (the metrics listener, Prometheus); (status, text)."""
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
    try:
        with opener.open(url, timeout=timeout) as r:
            return r.status, r.read().decode(errors="replace")
    except urllib.error.HTTPError as e:
        return e.code, e.read().decode(errors="replace")
    except Exception as e:  # noqa: BLE001
        return 0, str(e)


def administrator(a):
    """The name and the password of the administrator: the options, the environment
    (`ACCEPT_ADMIN_USER`, `ACCEPT_ADMIN_PASSWORD`) or a question at the terminal. They are
    never written to a report."""
    user = getattr(a, "admin_user", None) or os.environ.get("ACCEPT_ADMIN_USER") or "admin"
    password = os.environ.get("ACCEPT_ADMIN_PASSWORD")
    if not password and getattr(a, "admin_password_file", None):
        password = open(a.admin_password_file, encoding="utf-8").read().strip()
    if not password and sys.stdin.isatty():
        import getpass
        password = getpass.getpass("password of the administrator %s: " % user)
    return (user, password) if password else None


# ---- TLS ---------------------------------------------------------------------------------------

def tls_probe(host, port, cafile=None, connect=None):
    """Offer each protocol version to the endpoint with `openssl s_client`; what it accepts.
    `connect` is the address to connect to when it is not `host` (the name of the certificate)."""
    out = {}
    target = "%s:%d" % (connect or host, port)
    for flag, name in (("-tls1", "TLS 1.0"), ("-tls1_1", "TLS 1.1"), ("-tls1_2", "TLS 1.2"), ("-tls1_3", "TLS 1.3")):
        cmd = ["openssl", "s_client", "-connect", target, "-servername", host, "-verify_hostname", host, flag]
        if cafile:
            cmd += ["-CAfile", cafile]
        try:
            r = subprocess.run(cmd, input="", capture_output=True, text=True, timeout=60)
            text = r.stdout + r.stderr
        except subprocess.TimeoutExpired:
            text = "timeout"
        cipher = re.search(r"Cipher is (\S+)", text)
        established = bool(cipher) and cipher.group(1) not in ("(NONE)", "0000")
        low = text.lower()
        out[name] = {"established": established, "cipher": cipher.group(1) if established else None,
                     "client_cannot_offer": "unknown option" in low or "no protocols available" in low,
                     "verify": (re.search(r"Verify return code: (\d+ \([^)]*\))", text) or [None, None])[1]}
    return out


def certificate_facts(host, port, cafile=None, connect=None):
    """Subject, issuer, validity and names of the certificate the endpoint presents."""
    cmd = ["openssl", "s_client", "-connect", "%s:%d" % (connect or host, port), "-servername", host, "-tls1_3"]
    if cafile:
        cmd += ["-CAfile", cafile]
    try:
        r = subprocess.run(cmd, input="", capture_output=True, text=True, timeout=60)
        m = re.search(r"-----BEGIN CERTIFICATE-----.*?-----END CERTIFICATE-----", r.stdout, re.S)
        if not m:
            return {}
        x = subprocess.run(["openssl", "x509", "-noout", "-subject", "-issuer", "-startdate", "-enddate", "-ext",
                            "subjectAltName"], input=m.group(0), capture_output=True, text=True, timeout=30)
        facts = {}
        for line in x.stdout.splitlines():
            k, sep, v = line.partition("=")
            if sep and k.strip() in ("subject", "issuer", "notBefore", "notAfter"):
                facts[k.strip()] = v.strip()
            elif "DNS:" in line or "IP Address:" in line:
                facts["names"] = line.strip()
        facts["self_signed"] = bool(facts.get("subject")) and facts.get("subject") == facts.get("issuer")
        return facts
    except Exception as e:  # noqa: BLE001
        return {"error": str(e)}


# ---- the command: check reports ----------------------------------------------------------------

def dates(day1, people_file=None):
    """The date table of the acceptance by people (checklists/00-overview-zh.md): the four
    business days of the acceptance from `day1`, and the leave periods of every step, in
    the weeks after it. Business days are Monday to Friday except the holidays of the
    people file — the calendar the Buk is given by `admin_setup.py organisation`."""
    import datetime
    holidays = set()
    if people_file:
        with open(people_file, encoding="utf-8") as fh:
            holidays = set(json.load(fh).get("holidays", []))
    one = datetime.timedelta(days=1)

    def business(d):
        return d.weekday() < 5 and d.isoformat() not in holidays

    def after(d, n):
        while n:
            d += one
            n -= business(d)
        return d

    d1 = datetime.date.fromisoformat(day1)
    if not business(d1):
        sys.exit("%s is not a business day" % day1)
    days = [d1, after(d1, 1), after(d1, 2), after(d1, 3)]
    start = days[3] + datetime.timedelta(days=7)
    while start.weekday() != 0:
        start += one
    pool, d = [], start
    while len(pool) < 30:
        if business(d):
            pool.append(d)
        d += one
    saturday = pool[20] + one
    while saturday.weekday() != 5:
        saturday += one
    rows = [("P1", "employee, under 1.1: annual, 2 days, approved under 1.1", pool[0], pool[1]),
            ("P2", "employee, under 1.1: annual, 1 day, pending at the upgrade", pool[3], pool[3]),
            ("Q1", "SCN-601: annual, 2 days, the manager approves", pool[5], pool[6]),
            ("Q2", "SCN-601 A2: annual, 1 day, the manager rejects", pool[8], pool[8]),
            ("Q3", "SCN-602: annual, 11 business days, refused (insufficient_balance)", pool[19], pool[29]),
            ("Q4", "SCN-602 A4: a Saturday and a Sunday, refused (no_business_days)", saturday, saturday + one),
            ("Q5", "SCN-603: annual, 4 days, manager then department head", pool[10], pool[13]),
            ("Q6", "SCN-604: the manager's own request, annual, 3 days, the head approves", pool[0], pool[2]),
            ("Q7", "SCN-605: annual, 1 day, the manager does not act, escalates", pool[15], pool[15]),
            ("Q8", "SCN-606: annual, 2 days, approved, then withdrawn", pool[17], pool[18])]
    for n, x in enumerate(days, 1):
        print("D%d  %s  %s" % (n, x.isoformat(), x.strftime("%A")))
    print("SCN-605: Q7 is submitted on D1, is due at the end of D3 (%s) and escalates at %sT00:00Z "
          "(08:00 in Beijing on D4)" % (days[2].isoformat(), days[3].isoformat()))
    for code, what, first, last in rows:
        print("%-3s %s .. %s  %s" % (code, first.isoformat(), last.isoformat(), what))
    last = max(r[3] for r in rows)
    if last.year != d1.year or (days[3].month, days[3].day) >= (12, 30):
        print("WARNING: the table crosses the end of the year %d: every request must lie in the leave year of the "
              "acceptance, and the window must not touch 31 December — choose another D1" % d1.year)
        return 1
    return 0


def main():
    args = [x for x in sys.argv[1:] if not x.startswith("--")]
    key = sys.argv[sys.argv.index("--key") + 1] if "--key" in sys.argv else None
    if key in args:
        args.remove(key)
    if args and args[0] == "dates" and len(args) >= 2:
        return dates(args[1], args[2] if len(args) > 2 else None)
    if not args or args[0] != "check" or len(args) < 2:
        sys.exit(__doc__)
    bad = 0
    for path in args[1:]:
        try:
            rep = json.load(open(path, encoding="utf-8"))
        except (OSError, ValueError) as e:
            print("%-60s unreadable: %s" % (path, e))
            bad += 1
            continue
        if not isinstance(rep, dict) or rep.get("kit") != "ph3-acceptance":
            print("%-60s not a report of the kit (an evidence file named by one)" % path)
            continue
        ok = verified(rep, key)
        bad += not ok
        note = "" if rep.get("acceptance_evidence", True) else "  [dry run: not acceptance evidence]"
        print("%-60s signature %s  key %s  pass %s%s" % (
            path, "valid" if ok else "INVALID", (rep.get("signature") or {}).get("key", "?")[:16] + "…",
            rep.get("pass", rep.get("result")), note))
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    sys.exit(main())

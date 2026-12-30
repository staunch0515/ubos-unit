#!/usr/bin/env python3
"""The upgrades of the example Buk b-upgrade on a development Server
(docs/buk-reference/09-upgrades.md): 1.0.0 -> 1.1.0 (a two-way lens), the revert of that
upgrade, the upgrade again, then 2.0.0 (a one-way lens) whose revert is refused.

    bash b-build.sh DIST                       # the archives and their verification records
    ubos-server --memory --preset dev --admin admin:dev-password &
    python3 b-upgrade.py --dist DIST [--server http://127.0.0.1:8080]

A fresh Server is needed: the script installs 1.0.0 itself. Standard library only.
Every line it prints is a check; the exit status is 1 when one fails.
"""
import argparse
import json
import sys
import urllib.error
import urllib.request

VAE = "acme"
CHECKER = ("checker", "dev-checker-password")     # as ubos-dev-install names it
FAILED = []


def expect(what, ok, got=None):
    print(("ok   " if ok else "FAIL ") + what + ("" if ok else "  got " + json.dumps(got)[:900]))
    if not ok:
        FAILED.append(what)
    return ok


class Server:
    def __init__(self, base):
        self.base = base

    def http(self, method, path, body=None, token=None, headers=None):
        h = {"content-type": "application/json"}
        if token:
            h["authorization"] = "Bearer " + token
        h.update(headers or {})
        data = None if body is None else json.dumps(body).encode()
        req = urllib.request.Request(self.base + path, method=method, headers=h, data=data)
        try:
            with urllib.request.urlopen(req, timeout=120) as r:
                return r.status, json.loads(r.read() or b"null"), r.headers
        except urllib.error.HTTPError as e:
            return e.code, json.loads(e.read() or b"null"), e.headers

    def sign_in(self, user, password):
        st, r, _ = self.http("POST", "/api/v1/identity/sign-in", {"username": user, "password": password})
        return r["token"] if st == 200 else None


class Ubtp:
    """A UBTP session over the HTTP binding."""

    def __init__(self, server, token):
        self.server, self.n = server, 0
        hs = {"v": "1.0", "id": "h", "type": "handshake",
              "body": {"vae": VAE, "versions": ["1.0"], "credentials": {"kind": "bearer", "token": token}}}
        _, r, headers = server.http("POST", "/ubtp/v1", hs)
        self.session = headers.get("Ubtp-Session")

    def send(self, type_, body):
        self.n += 1
        msg = {"v": "1.0", "id": "m%d" % self.n, "type": type_, "body": dict(body, branch="main")}
        _, r, _ = self.server.http("POST", "/ubtp/v1", msg, headers={"Ubtp-Session": self.session})
        return r["responses"][0]

    def mutate(self, body):
        return self.send("mutate", body)

    def read(self, target, **selectors):
        r = self.send("query", dict({"read": target}, **selectors))
        return r["body"]["items"][0] if r["type"] == "result" else r["body"]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--dist", required=True)
    ap.add_argument("--server", default="http://127.0.0.1:8080")
    ap.add_argument("--admin", default="admin:dev-password")
    a = ap.parse_args()
    s = Server(a.server)
    load = lambda name: json.load(open("%s/%s" % (a.dist, name)))  # noqa: E731

    # ---- the two administrators: a change set is approved by somebody other than its author
    admin = s.sign_in(*a.admin.split(":", 1))
    if not admin:
        raise SystemExit("sign-in of the administrator failed")
    checker = s.sign_in(*CHECKER)
    if not checker:
        _, p, _ = s.http("POST", "/api/v1/identity/principals", {"kind": "human", "name": "Checker", "role": "admin"}, admin)
        s.http("POST", "/api/v1/identity/principals/%s/password" % p["did"], {"username": CHECKER[0], "password": CHECKER[1]}, admin)
        checker = s.sign_in(*CHECKER)
    maker, second = Ubtp(s, admin), Ubtp(s, checker)
    for role, doc in (("publisher", "publisher.json"), ("verifier", "verifier.json")):
        s.http("POST", "/api/v1/admin/buks/trust", {"did": load(doc), "role": role}, admin)

    def stage(version):
        """Stage the archive of a version; (status, answer)."""
        body = {"archive": load("b-upgrade-%s.buk" % version),
                "verifications": [load("b-upgrade-%s.verification.json" % version)]}
        st, r, _ = s.http("POST", "/api/v1/admin/buks/install", body, admin)
        return st, r

    def merge(change_set):
        """Submit as the maker, approve as the checker, merge as the maker."""
        for who, action in ((maker, "submit"), (second, "approve"), (maker, "merge")):
            r = who.mutate({"change_set": {"action": action, "id": change_set}})
            if r["type"] != "result":
                return r["body"]
        return None

    def installed():
        _, r, _ = s.http("GET", "/api/v1/admin/buks/item?buk=b-upgrade", token=admin)
        return r

    # ---- 1.0.0 ---------------------------------------------------------------------------
    st, r = stage("1.0.0")
    expect("1.0.0 is staged as an installation", st == 200 and r.get("action") == "install", r)
    expect("1.0.0 is merged", merge(r["change_set"]) is None)
    T1, T2, T3, T4 = ("b1009000-0000-4000-8000-0000000000c%d" % n for n in (1, 2, 3, 4))
    U1, U2, U3 = ("ubos://acme/Ticket/t-%d" % n for n in (1, 2, 3))     # a read names a URI
    r = maker.mutate({"commit": {"changes": [
        {"op": "create", "class": "Ticket", "object_id": T1, "slug": "t-1", "body": {"subject": "Printer is offline", "prio": "low", "note": "second floor"}},
        {"op": "create", "class": "Ticket", "object_id": T2, "slug": "t-2", "body": {"subject": "No network", "prio": "high"}}]}})
    expect("two tickets are written under 1.0.0 (schema version 1)", r["type"] == "result", r)
    stored = maker.read(U1)["version_hash"]
    # the organisation changes the phone of the shipped desk
    desk = maker.read("ubos://acme/Desk/main")
    r = maker.mutate({"commit": {"changes": [{"op": "update", "object_id": desk["object_id"], "base": desk["version_hash"], "body": {"phone": "555"}}]}})
    expect("the organisation changes the phone of the shipped desk", r["type"] == "result", r)

    # ---- a version cannot be skipped -------------------------------------------------------
    # the record of 2.0.0 was made over 1.1.0 (forge verify --previous); `forge verify
    # --previous` of 2.0.0 over 1.0.0 fails, because a class takes one schema step per upgrade
    st, r = stage("2.0.0")
    expect("2.0.0 over 1.0.0 is refused: its record was made over another version (PKG.NOT_VERIFIED)",
           st == 409 and r.get("code") == "PKG.NOT_VERIFIED", (st, r))

    # ---- 1.1.0: the upgrade -------------------------------------------------------------
    st, r = stage("1.1.0")
    plan = r.get("plan", {})
    expect("1.1.0 is staged as an upgrade", st == 200 and r.get("action") == "upgrade", r)
    print("      plan:", json.dumps({k: v for k, v in plan.items() if k not in ("categories", "objects")})[:2500])
    up_11 = r["change_set"]
    expect("nothing of the target changes before the merge", "prio" in maker.read(U1)["body"], maker.read(U1))
    expect("1.1.0 is merged", merge(up_11) is None)
    t1 = maker.read(U1)
    expect("a ticket stored under version 1 reads in version 2 through the lens",
           t1["body"] == {"subject": "Printer is offline", "priority": "normal", "note": "second floor", "channel": "email"}, t1)
    expect("the stored version is not rewritten", t1["version_hash"] == stored, (stored, t1["version_hash"]))
    old = maker.read(U2, schema_version=1)
    expect("the same ticket read with schema_version 1", old.get("body") == {"subject": "No network", "prio": "high"}, old)
    desk = maker.read("ubos://acme/Desk/main")["body"]
    expect("seed on upgrade: the changed field of the item is updated, the organisation's change stays",
           desk == {"name": "Main desk", "hours": "8-18", "phone": "555"}, desk)
    night = maker.read("ubos://acme/Desk/night")
    weekend = maker.read("ubos://acme/Desk/weekend")
    expect("seed on upgrade: an item no longer shipped stays, a new item is created",
           night.get("body", {}).get("name") == "Night desk" and weekend.get("body", {}).get("name") == "Weekend desk", (night, weekend))
    r = maker.mutate({"commit": {"changes": [{"op": "create", "class": "Ticket", "object_id": T3, "slug": "t-3", "body": {"subject": "Lost badge", "priority": "urgent", "channel": "phone"}}]}})
    expect("a ticket is written under 1.1.0 (schema version 2)", r["type"] == "result", r)
    back = maker.read(U3, schema_version=1)
    expect("backward: the ticket of version 2 read with schema_version 1", back.get("body", {}).get("prio") == "high", back)
    print("      as version 1:", json.dumps(back.get("body")))

    # ---- the revert of the upgrade ---------------------------------------------------------
    r = maker.mutate({"revert": {"change_set": up_11}})
    expect("the upgrade to 1.1.0 is reverted", r["type"] == "result", r)
    rec = installed()
    expect("the installed version is 1.0.0 again", rec.get("version") == "1.0.0", rec)
    print("      classes of the record:", json.dumps(rec.get("classes")))
    t3 = maker.read(U3)
    expect("the ticket written under version 2 stays, and the class stays at schema version 2",
           t3.get("body", {}).get("priority") == "urgent", t3)
    desk = maker.read("ubos://acme/Desk/main")["body"]
    expect("the seed is that of 1.0.0 again", desk.get("hours") == "9-17", desk)
    r = maker.mutate({"port": {"target": T3, "name": "escalate", "params": {}}})
    r1 = maker.mutate({"port": {"target": T1, "name": "escalate", "params": {}}})
    expect("the logic of 1.0.0 runs on the later schema: it writes prio, the kernel stores priority",
           r1["type"] == "result" and maker.read(U1)["body"].get("priority") == "urgent", (r, r1, maker.read(U1)))

    # ---- the upgrade again, then 2.0.0 ----------------------------------------------------------
    st, r = stage("1.1.0")
    expect("1.1.0 is staged again after the revert", st == 200 and r.get("action") == "upgrade", (st, r))
    expect("1.1.0 is merged again", st == 200 and merge(r["change_set"]) is None)
    st, r = stage("2.0.0")
    plan = r.get("plan", {})
    expect("2.0.0 is staged; its plan states reversible: false", st == 200 and plan.get("reversible") is False, (st, r))
    print("      plan:", json.dumps({k: v for k, v in plan.items() if k not in ("categories", "objects")})[:2500])
    up_20 = r.get("change_set")
    expect("2.0.0 is merged", st == 200 and merge(up_20) is None)
    t3 = maker.read(U3)
    expect("version 3: the channel phone reads as spoken", t3.get("body", {}).get("channel") == "spoken", t3)
    old = maker.read(U3, schema_version=2)
    expect("a version stored in schema version 2 is still read with schema_version 2",
           old.get("body", {}).get("channel") == "phone" and old.get("schema_version") == 2, old)
    r = maker.mutate({"commit": {"changes": [{"op": "create", "class": "Ticket", "object_id": T4, "slug": "t-4", "body": {"subject": "New laptop", "priority": "normal", "channel": "written"}}]}})
    old = maker.read("ubos://acme/Ticket/t-4", schema_version=2)
    expect("a ticket written under version 3 has no form in version 2: the lens is one-way (MODEL.LENS_REQUIRED)",
           r["type"] == "result" and old.get("code") == "MODEL.LENS_REQUIRED", (r, old))
    r = maker.mutate({"revert": {"change_set": up_20}})
    expect("the revert of the upgrade to 2.0.0 is refused with MODEL.LENS_REQUIRED",
           r["type"] == "error" and r["body"].get("code") == "MODEL.LENS_REQUIRED", r)
    expect("the installed version stays 2.0.0", installed().get("version") == "2.0.0", installed())

    print("%d checks failed" % len(FAILED) if FAILED else "all checks passed")
    sys.exit(1 if FAILED else 0)


if __name__ == "__main__":
    main()

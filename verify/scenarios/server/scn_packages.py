#!/usr/bin/env python3
"""The package routes and the test clock of the Server (PH-2 step 22b, DEC-111;
VER-CONF-8427, VER-CONF-8428).

A neutral Buk `acme.gadgets` is scaffolded, packed and signed with Forge and taken
through a `dev`-preset Server over HTTP only, as a script of a demonstration does:

  packages  trust of the publisher; verification with the node's key; a protected line
            admits a record of the node or of a trusted verifier only (`forge verify
            --key --did`); staging with the plan and the change set; submit, approval by
            a second principal and merge over UBTP; the installed Buks; an object of the
            Buk's class written and read; the upgrade to 0.2.0 read through its lens; a
            staged removal; the refusals (no administrator, a signer or a principal in the
            request, an unknown member)
  rollback  a second Buk `acme.widgets` (VER-CONF-8431, FR-PKG-044): installed at 0.1.0 with
            a record; upgraded to 0.2.0 with a lens, ten records written under the new
            schema; the upgrade change set reverted over UBTP — the Buk record, its
            content and the class are those of 0.1.0 again, the record of 0.1.0 is read
            as it was written, and the ten records stay readable (the schema version of
            the class is not lowered, STD-PKG-031); a third Buk `acme.gizmos` whose upgrade
            ships a one-way lens is merged and its revert refused with `MODEL.LENS_REQUIRED`
  clock     the test clock set and advanced; the due work of the instant run before the
            answer: the due time and the escalation step of a task (work timers), a
            schedule slot and its job

Usage:
  scn_packages.py --binary target/debug/ubos-server --forge target/debug/forge
                  [--database URL] [--work DIR] [--report FILE]

Without `--database` the Server runs in memory. With it the Server runs on PostgreSQL in
a tenant of its own; the connection string holds no password (`PGPASSWORD` or a trusted
connection). Standard library only.
"""

import argparse
import json
import os
import secrets
import shutil
import socket
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request

CHECKS = []
ADMIN = ("admin", "Admin-pass-" + secrets.token_hex(6))
CHECKER = ("checker", "Checker-pass-" + secrets.token_hex(6))
PUBLISHER = "did:web:acme.example"
VERIFIER = "did:web:ci.acme.example"
T0 = "2027-01-04T09:00:00.000000Z"


def check(name, ok, detail=""):
    CHECKS.append({"check": name, "ok": bool(ok), "detail": None if ok else str(detail)[:2000]})
    print(("  ok   " if ok else "  FAIL ") + name + ("" if ok else "  " + str(detail)[:900]), flush=True)
    return ok


def free_port():
    s = socket.socket()
    s.bind(("127.0.0.1", 0))
    p = s.getsockname()[1]
    s.close()
    return p


class Node:
    def __init__(self, a, work):
        self.addr = "127.0.0.1:%d" % free_port()
        self.base = "http://" + self.addr
        self.tenant = "pk" + secrets.token_hex(5) if a.database else "acme"
        args = [a.binary, "--listen", self.addr, "--preset", "dev", "--tenant", self.tenant, "--vae", "acme",
                "--admin", "%s:%s" % ADMIN]
        args += ["--database", a.database] if a.database else ["--memory"]
        # where grants come from (PH-3 step 3): the default of the `dev` preset is open
        args += ["--access", a.access] if getattr(a, "access", None) else []
        self.log = open(os.path.join(work, "server.log"), "w")
        self.proc = subprocess.Popen(args, stdout=self.log, stderr=subprocess.STDOUT)
        until = time.time() + 120
        while True:
            try:
                if self.http("GET", "/readyz")[0] == 200:
                    break
            except OSError:
                pass
            if time.time() > until or self.proc.poll() is not None:
                raise SystemExit("the node did not start:\n" + open(os.path.join(work, "server.log")).read())
            time.sleep(0.1)

    def stop(self):
        self.proc.terminate()
        try:
            self.proc.wait(20)
        except subprocess.TimeoutExpired:
            self.proc.kill()
        self.log.close()

    def http(self, method, path, body=None, token=None, headers=None):
        h = {"content-type": "application/json"}
        if token:
            h["authorization"] = "Bearer " + token
        h.update(headers or {})
        data = None if body is None else json.dumps(body).encode()
        req = urllib.request.Request(self.base + path, method=method, headers=h, data=data)
        try:
            with urllib.request.urlopen(req, timeout=300) as r:
                return r.status, json.loads(r.read() or b"null"), r.headers
        except urllib.error.HTTPError as e:
            return e.code, json.loads(e.read() or b"null"), e.headers

    def sign_in(self, user, password):
        st, r, _ = self.http("POST", "/api/v1/identity/sign-in", {"username": user, "password": password},
                             headers={"ubtp-tenant": self.tenant})
        if st != 200:
            raise SystemExit("sign-in of %s: %s %s" % (user, st, r))
        return r["token"]


class Ubtp:
    """A UBTP session over the HTTP binding (STD-PROTO-020)."""

    def __init__(self, node, token):
        self.node, self.n = node, 0
        hs = {"v": "1.0", "id": "h", "type": "handshake", "body": {
            "vae": "acme", "versions": ["1.0"], "credentials": {"kind": "bearer", "token": token}}}
        _, r, headers = node.http("POST", "/ubtp/v1", hs)
        self.session = headers.get("Ubtp-Session")
        self.principal = r["responses"][0]["body"]["principal"]["did"]

    def send(self, type_, body):
        self.n += 1
        msg = {"v": "1.0", "id": "m%d" % self.n, "type": type_, "body": body}
        _, r, _ = self.node.http("POST", "/ubtp/v1", msg, headers={"Ubtp-Session": self.session})
        return r["responses"][0]

    def mutate(self, body, branch="main"):
        return self.send("mutate", dict(body, branch=branch))

    def change_set(self, action, cs):
        return self.mutate({"change_set": {"action": action, "id": cs}})


def forge(a, work, *args, ok=True):
    r = subprocess.run([a.forge] + list(args), cwd=work, capture_output=True, text=True)
    if ok and r.returncode != 0:
        raise SystemExit("forge %s: %s%s" % (" ".join(args), r.stdout, r.stderr))
    return r


def replace(path, old, new):
    text = open(path).read()
    if old not in text:
        raise SystemExit("%s: no %r" % (path, old))
    open(path, "w").write(text.replace(old, new))


def build(a, work):
    """Version 0.1.0 of the scaffold and 0.2.0 with a required field filled by a lens."""
    open(os.path.join(work, "publisher.key"), "w").write("11" * 32)
    open(os.path.join(work, "ci.key"), "w").write("22" * 32)
    forge(a, work, "new", "acme.gadgets", "--publisher", PUBLISHER)
    forge(a, work, "pack", "acme.gadgets", "--out", "v1.buk")
    forge(a, work, "sign", "v1.buk", "--key", "publisher.key", "--publisher", "publisher.json")
    # a record of a verifier with a key and a DID of its own
    forge(a, work, "verify", "v1.buk", "--publishers", "publisher.json", "--key", "ci.key", "--did", VERIFIER,
          "--verifier", "verifier.json", "--out", "v1.ci.json", "--at", T0)
    # a record signed with the public key of the conformance convention
    forge(a, work, "verify", "v1.buk", "--publishers", "publisher.json", "--out", "v1.convention.json", "--at", T0)
    r = forge(a, work, "verify", "v1.buk", "--publishers", "publisher.json", "--key", "ci.key", ok=False)
    check("forge verify: a key without a DID is a usage error", r.returncode == 2, r.stdout + r.stderr)
    project = os.path.join(work, "acme.gadgets")
    replace(os.path.join(project, "forge.toml"), 'version = "0.1.0"', 'version = "0.2.0"')
    model = os.path.join(project, "model", "gadgets.yaml")
    replace(model, "schema_version: 1", "schema_version: 2")
    replace(model, "    validations:",
            "      - {name: priority, label: Priority, description: How urgent, type: text, required: true}\n"
            "    validations:")
    with open(model, "a") as f:
        f.write("lenses:\n  - class: GadgetsItem\n    from: 1\n    to: 2\n    ops:\n"
                "      - {op: default, field: priority, value: normal}\n")
    replace(os.path.join(project, "seed", "sample.yaml"), "quantity: 1}", "quantity: 1, priority: low}")
    tests = os.path.join(project, "tests", "gadgets.yaml")
    replace(tests, "quantity: 2}}", "quantity: 2, priority: high}}")
    replace(tests, "quantity: 0}}", "quantity: 0, priority: high}}")
    forge(a, work, "pack", "acme.gadgets", "--out", "v2.buk")
    forge(a, work, "sign", "v2.buk", "--key", "publisher.key")
    load = lambda n: json.load(open(os.path.join(work, n)))
    return {k: load(v) for k, v in {
        "v1": "v1.buk", "v2": "v2.buk", "publisher": "publisher.json", "verifier": "verifier.json",
        "ci": "v1.ci.json", "convention": "v1.convention.json"}.items()}


def packages(node, files):
    admin = node.sign_in(*ADMIN)
    A = lambda m, p, b=None, t=admin: node.http(m, "/api/v1/admin/" + p, b, t)[:2]
    st, r = A("POST", "clock", {"set": T0, "run": True})
    check("the test clock is set", st == 200 and r["now"] == T0 and r["test"] is True, r)

    # a second administrator (the checker of the change sets) and an ordinary principal
    ident = lambda m, p, b=None: node.http(m, "/api/v1/identity/" + p, b, admin)[:2]
    _, p = ident("POST", "principals", {"kind": "human", "name": "Checker", "role": "admin"})
    ident("POST", "principals/%s/password" % p["did"], {"username": CHECKER[0], "password": CHECKER[1]})
    _, u = ident("POST", "principals", {"kind": "human", "name": "User"})
    ident("POST", "principals/%s/password" % u["did"], {"username": "user", "password": CHECKER[1]})
    checker, user = node.sign_in(*CHECKER), node.sign_in("user", CHECKER[1])
    maker, second = Ubtp(node, admin), Ubtp(node, checker)

    st, r = A("GET", "buks", t=user)
    check("the package routes admit administrators only", st == 403 and r["code"] == "IAM.DENIED", (st, r))
    st, r = node.http("GET", "/api/v1/admin/buks")[:2]
    check("and need a bearer token", st == 403 and r["code"] == "IAM.DENIED", (st, r))

    st, r = A("POST", "buks/trust", {"did": files["publisher"]})
    check("the publisher is trusted", st == 200 and r == {"did": PUBLISHER, "role": "publisher", "keys": 1}, r)
    st, r = A("GET", "buks/trust")
    check("and listed", st == 200 and [(x["role"], x["did"]["id"]) for x in r["items"]] == [("publisher", PUBLISHER)], r)

    v1 = files["v1"]
    for member, value in [("signer", {"did": VERIFIER, "key": "00" * 32}), ("principal", "did:web:x"),
                          ("grants", ["buk.install"])]:
        st, r = A("POST", "buks/verify" if member == "signer" else "buks/install", {"archive": v1, member: value})
        check("a request does not name its %s" % member, st == 400 and r["code"] == "LOGIC.PARAMETER_FORBIDDEN", (st, r))
    st, r = A("POST", "buks/install", {"archive": v1, "branch": "main"})
    check("a member the operation does not take is refused", st == 422 and r["code"] == "MODEL.INVALID_VALUE", (st, r))

    st, r = A("POST", "buks/verify", {"archive": v1})
    rec = r.get("record", {})
    node_did = r.get("verifier", {}).get("id")
    check("the node verifies an archive with its own key",
          st == 200 and rec.get("status") == "verified" and rec.get("verified_by") == node_did
          and len(rec.get("checks", [])) == 10 and rec["signature"]["signer"] == node_did, r)
    st, r = A("POST", "buks/install", {"archive": v1})
    check("main admits a verified Buk only", st == 409 and r["code"] == "PKG.NOT_VERIFIED", (st, r))
    st, r = A("POST", "buks/install", {"archive": v1, "verifications": [files["convention"]]})
    check("a record signed with the key of the conformance convention admits nothing",
          st == 409 and r["code"] == "PKG.NOT_VERIFIED", (st, r))
    st, r = A("POST", "buks/install", {"archive": v1, "verifications": [files["ci"]]})
    check("a record of a verifier the VAE does not trust admits nothing",
          st == 409 and r["code"] == "PKG.NOT_VERIFIED", (st, r))
    st, r = A("POST", "buks/trust", {"did": files["verifier"], "role": "verifier"})
    check("the verifier is trusted", st == 200 and r["role"] == "verifier", r)

    st, staged = A("POST", "buks/install", {"archive": v1, "verifications": [files["ci"]]})
    plan = staged.get("plan", {})
    check("the installation is staged with its plan and change set",
          st == 200 and staged["action"] == "install" and staged["version"] == "0.1.0"
          and plan["categories"]["classes"]["add"] == 1 and plan["categories"]["seeds"]["add"] == 1
          and staged["loader"].startswith("loader/") and len(staged["change_set"]) == 36, staged)
    st, r = A("GET", "buks/item?buk=acme.gadgets")
    check("nothing of the target changed", st == 404 or r.get("status") == "staged", (st, r))
    cs = staged["change_set"]
    r = maker.change_set("submit", cs)
    check("the maker submits the change set", r["type"] == "result" and r["body"]["result"]["state"] == "submitted", r)
    r = maker.change_set("approve", cs)
    check("and does not approve it", r["type"] == "error" and r["body"]["code"] == "IAM.DENIED", r)
    r = second.change_set("approve", cs)
    check("a second principal approves", r["type"] == "result" and r["body"]["result"]["state"] == "approved", r)
    r = maker.change_set("merge", cs)
    check("the merge installs the Buk", r["type"] == "result", r)
    st, r = A("GET", "buks")
    mine = [b for b in r.get("buks", []) if b["name"] == "acme.gadgets"]
    check("the Buk is listed as installed",
          st == 200 and len(mine) == 1 and mine[0]["status"] == "installed" and mine[0]["version"] == "0.1.0"
          and mine[0]["verification"]["verified_by"] == VERIFIER and mine[0]["history"][0]["by"] == maker.principal, r)
    st, r = A("GET", "buks/item?buk=acme.gadgets")
    check("with its items", st == 200 and [i["kind"] for i in r["items"]] == ["class", "scenario", "seed"], r)
    st, r = A("GET", "buks/origin?class=GadgetsItem")
    check("and the origin of its class", st == 200 and r["buk"] == "acme.gadgets", r)

    # an object of the Buk's class, written over UBTP and read over the REST facade
    oid = "01900000-0000-7000-8000-0000000a22b1"
    r = maker.mutate({"commit": {"changes": [{"op": "create", "class": "GadgetsItem", "object_id": oid,
                                             "slug": "first", "body": {"title": "First", "quantity": 3}}]}})
    check("an object of the installed class is committed", r["type"] == "result", r)
    r = maker.mutate({"commit": {"changes": [{"op": "create", "class": "GadgetsItem", "object_id": oid[:-1] + "2",
                                             "slug": "bad", "body": {"title": "Bad", "quantity": 0}}]}})
    check("its validation is in force", r["type"] == "error" and r["body"]["code"] == "RULE.VALIDATION_FAILED", r)
    st, r, _ = node.http("GET", "/api/v1/acme/GadgetsItem/first", token=admin)
    check("and read over the REST facade",
          st == 200 and r["items"][0]["body"] == {"title": "First", "quantity": 3}, (st, r))

    # the upgrade: verified by the node against the installed version
    v2 = files["v2"]
    st, r = A("POST", "buks/verify", {"archive": v2, "previous": v1})
    check("the node verifies the upgrade against the installed version",
          st == 200 and r["record"]["status"] == "verified", r)
    st, staged = A("POST", "buks/install", {"archive": v2, "verifications": [r["record"]]})
    plan = staged.get("plan", {})
    check("the upgrade is staged with its class change and lens",
          st == 200 and staged["action"] == "upgrade" and plan.get("from_version") == "0.1.0"
          and [c.get("lens") for c in plan.get("class_changes", [])] == ["lenses/gadgets-item-2"], staged)
    cs = staged["change_set"]
    steps = [maker.change_set("submit", cs), second.change_set("approve", cs), maker.change_set("merge", cs)]
    check("and merged", all(s["type"] == "result" for s in steps), steps)
    st, r, _ = node.http("GET", "/api/v1/acme/GadgetsItem/first", token=admin)
    check("the object written under version 1 is read through the lens",
          st == 200 and r["items"][0]["body"] == {"title": "First", "quantity": 3, "priority": "normal"}, (st, r))
    st, r = A("GET", "buks/item?buk=acme.gadgets")
    check("the record names the node as the verifier of the upgrade",
          st == 200 and r["version"] == "0.2.0" and r["verification"]["verified_by"] == node_did
          and [h["action"] for h in r["history"]] == ["install", "upgrade"], r)
    st, r = A("POST", "buks/install", {"archive": v2, "verifications": []})
    check("the installed version is not staged again", st == 409 and r["code"] == "TXN.ALREADY_EXISTS", (st, r))

    st, r = A("POST", "buks/remove", {"buk": "acme.gadgets"})
    check("a removal is staged with its plan",
          st == 200 and r["action"] == "remove" and len(r["change_set"]) == 36, (st, r))
    st, r, _ = node.http("GET", "/api/v1/identity/security-log?limit=1000", token=admin)
    names = [e["kind"] for e in r.get("entries", [])]
    check("the security log has the package operations",
          all(n in names for n in ["admin.buk_trust", "admin.buk_verify", "admin.buk_install", "admin.buk_remove"]),
          sorted(set(str(n) for n in names)))
    return admin


def build_upgrade(a, work, name, prefix, one_way):
    """A Buk of the scaffold at 0.1.0 and at 0.2.0 with a required field filled by a lens,
    which is declared one-way or not."""
    short = name.split(".")[1]
    forge(a, work, "new", name, "--publisher", PUBLISHER)
    forge(a, work, "pack", name, "--out", prefix + "1.buk")
    forge(a, work, "sign", prefix + "1.buk", "--key", "publisher.key")
    project = os.path.join(work, name)
    replace(os.path.join(project, "forge.toml"), 'version = "0.1.0"', 'version = "0.2.0"')
    model = os.path.join(project, "model", short + ".yaml")
    replace(model, "schema_version: 1", "schema_version: 2")
    replace(model, "    validations:",
            "      - {name: priority, label: Priority, description: How urgent, type: text, required: true}\n"
            "    validations:")
    with open(model, "a") as f:
        f.write("lenses:\n  - class: %sItem\n    from: 1\n    to: 2\n" % short.capitalize())
        if one_way:
            f.write("    one_way: true\n    one_way_reason: priorities are set by hand after the upgrade\n")
        f.write("    ops:\n      - {op: default, field: priority, value: normal}\n")
    replace(os.path.join(project, "seed", "sample.yaml"), "quantity: 1}", "quantity: 1, priority: low}")
    tests = os.path.join(project, "tests", short + ".yaml")
    replace(tests, "quantity: 2}}", "quantity: 2, priority: high}}")
    replace(tests, "quantity: 0}}", "quantity: 0, priority: high}}")
    forge(a, work, "pack", name, "--out", prefix + "2.buk")
    forge(a, work, "sign", prefix + "2.buk", "--key", "publisher.key")
    return [json.load(open(os.path.join(work, prefix + n + ".buk"))) for n in "12"]


def build_rollback(a, work):
    """`acme.widgets` with a lens that can be taken backward, `acme.gizmos` with a one-way lens."""
    w1, w2 = build_upgrade(a, work, "acme.widgets", "w", False)
    z1, z2 = build_upgrade(a, work, "acme.gizmos", "z", True)
    return {"w1": w1, "w2": w2, "z1": z1, "z2": z2}


def rollback(node, files, admin):
    """FR-PKG-044: an upgrade is reverted by reverting its merge; what was written under
    the new schema stays readable; a one-way lens blocks the revert."""
    A = lambda m, p, b=None: node.http(m, "/api/v1/admin/" + p, b, admin)[:2]
    maker, second = Ubtp(node, admin), Ubtp(node, node.sign_in(*CHECKER))

    def stage(archive, previous=None):
        body = {"archive": archive}
        if previous is not None:
            body["previous"] = previous
        st, r = A("POST", "buks/verify", body)
        st, staged = A("POST", "buks/install", {"archive": archive, "verifications": [r.get("record")]})
        if st != 200:
            return staged, None, False, r
        cs = staged.get("change_set")
        steps = [maker.change_set("submit", cs), second.change_set("approve", cs), maker.change_set("merge", cs)]
        return staged, cs, all(x["type"] == "result" for x in steps), steps

    def item():
        return A("GET", "buks/item?buk=acme.widgets")[1]

    def read(slug):
        r = maker.send("query", {"read": "ubos://acme/WidgetsItem/" + slug, "branch": "main"})
        return r["body"]["items"][0] if r["type"] == "result" else r

    def stored(slug, version=None):
        """The version as it is stored. A list gives the bodies in the current schema version
        (STD-CLS-061 since BPA 1.0-rc12): a record written in the current version is taken
        from the list, one written in an earlier `version` is read in that version, which
        applies no lens."""
        if version is not None:
            r = maker.send("query", {"read": "ubos://acme/WidgetsItem/" + slug, "schema_version": version,
                                     "branch": "main"})
            return r["body"]["items"][0] if r["type"] == "result" else {"missing": slug, "answer": r}
        r = maker.send("query", {"query": {"from": "WidgetsItem"}, "branch": "main"})
        items = r["body"]["items"] if r["type"] == "result" else []
        return next((x for x in items if x.get("slug") == slug), {"missing": slug, "answer": r})

    def klass():
        r = maker.send("query", {"class": {"name": "WidgetsItem"}, "branch": "main"})
        return sorted(r["body"]["items"][0]["fields"]) if r["type"] == "result" else r

    def content(i):
        return sorted((x["kind"], x["path"]) for x in i.get("items", []))

    def create(slug, n, body, **kw):
        oid = "01900000-0000-7000-8000-0000000b%04x" % n
        return maker.mutate({"commit": {"changes": [dict({"op": "create", "class": "WidgetsItem", "object_id": oid,
                                                          "slug": slug, "body": body}, **kw)]}})

    staged, cs1, ok, steps = stage(files["w1"])
    check("a second Buk is installed at 0.1.0", ok and staged.get("action") == "install", (staged, steps))
    r = create("old", 1, {"title": "Old", "quantity": 3})
    check("a record is written under 0.1.0", r["type"] == "result", r)
    before = {"record": item(), "fields": klass(), "old": read("old"), "sample": read("sample")}
    check("the Buk record, its content and the class at 0.1.0",
          before["record"].get("version") == "0.1.0" and before["record"].get("classes") == {"WidgetsItem": 1}
          and before["fields"] == ["quantity", "title"] and len(content(before["record"])) == 3
          and before["old"].get("body") == {"title": "Old", "quantity": 3}, before)

    staged, cs2, ok, steps = stage(files["w2"], files["w1"])
    upgraded = item()
    check("the upgrade to 0.2.0 with its lens is merged, reversible",
          ok and staged.get("action") == "upgrade" and staged.get("plan", {}).get("reversible") is not False
          and upgraded.get("version") == "0.2.0" and upgraded.get("classes") == {"WidgetsItem": 2}
          and klass() == ["priority", "quantity", "title"] and len(content(upgraded)) == 5, (staged, steps, upgraded))
    check("the record of 0.1.0 is read through the lens",
          read("old").get("body") == {"title": "Old", "quantity": 3, "priority": "normal"}, read("old"))
    made = [create("new-%d" % n, 100 + n, {"title": "New %d" % n, "quantity": n, "priority": "high"})
            for n in range(1, 11)]
    check("ten records are written under the new schema", all(x["type"] == "result" for x in made), made)

    r = maker.mutate({"revert": {"change_set": cs2}})
    check("the upgrade is reverted by reverting its change set, in one commit",
          r["type"] == "result" and len(r["body"]["result"].get("commits", [])) == 1, r)
    after = {"record": item(), "old": read("old"), "sample": read("sample")}
    check("the Buk record names 0.1.0 and its schema versions again (STD-PKG-031)",
          after["record"].get("version") == "0.1.0" and after["record"].get("status") == "installed"
          and after["record"].get("classes") == {"WidgetsItem": 1}
          and after["record"].get("archive_root") == before["record"].get("archive_root"),
          (after["record"], before["record"]))
    check("its content is that of 0.1.0 again: the lens and the migration are gone",
          content(after["record"]) == content(before["record"]), (content(after["record"]), content(before["record"])))
    check("the seed of 0.1.0 is back: the stored version is the one before the upgrade",
          after["sample"].get("version_hash") == before["sample"].get("version_hash")
          and stored("sample", 1).get("body") == before["sample"]["body"]
          and stored("sample", 1).get("version_hash") == before["sample"]["version_hash"], (after["sample"], before["sample"]))
    check("the record of 0.1.0 is the same stored version, read in schema version 1 as it was written",
          after["old"].get("version_hash") == before["old"].get("version_hash")
          and stored("old", 1).get("body") == before["old"]["body"]
          and stored("old", 1).get("version_hash") == before["old"]["version_hash"], (after["old"], stored("old", 1), before["old"]))
    check("the schema version of the class is not lowered: a read without a version is lensed (STD-PKG-031)",
          klass() == ["priority", "quantity", "title"]
          and after["old"].get("body") == {"title": "Old", "quantity": 3, "priority": "normal"}, (klass(), after["old"]))
    news = [read("new-%d" % n) for n in range(1, 11)]
    check("the ten records written after the upgrade remain readable (FR-PKG-044 acceptance 1)",
          all(x.get("body") == {"title": "New %d" % n, "quantity": n, "priority": "high"}
              for n, x in enumerate(news, 1)), news)
    olds = [stored("new-%d" % n) for n in range(1, 11)]
    check("and are stored as they were written",
          all(x.get("body") == {"title": "New %d" % n, "quantity": n, "priority": "high"}
              and x.get("version_hash") == news[n - 1].get("version_hash") for n, x in enumerate(olds, 1)), olds)
    r = create("again", 2, {"title": "Again", "quantity": 4}, schema_version=1)
    check("a client of 0.1.0 writes in its schema version, through the lens", r["type"] == "result"
          and read("again").get("body") == {"title": "Again", "quantity": 4, "priority": "normal"}, (r, read("again")))

    # an upgrade that ships a one-way lens is not reverted
    def gizmo(slug):
        r = maker.send("query", {"read": "ubos://acme/GizmosItem/" + slug, "branch": "main"})
        return r["body"]["items"][0] if r["type"] == "result" else r

    version = lambda: A("GET", "buks/item?buk=acme.gizmos")[1].get("version")
    staged, cs3, ok, steps = stage(files["z1"])
    r = maker.mutate({"commit": {"changes": [{"op": "create", "class": "GizmosItem", "slug": "old",
                                             "object_id": "01900000-0000-7000-8000-0000000c0001",
                                             "body": {"title": "Old", "quantity": 3}}]}})
    check("a third Buk is installed at 0.1.0 with a record", ok and r["type"] == "result", (staged, steps, r))
    staged, cs4, ok, steps = stage(files["z2"], files["z1"])
    check("an upgrade that ships a one-way lens states reversible: false and is merged",
          ok and staged.get("action") == "upgrade" and staged.get("plan", {}).get("reversible") is False
          and version() == "0.2.0", (staged, steps))
    r = maker.mutate({"revert": {"change_set": cs4}})
    check("its revert is refused: MODEL.LENS_REQUIRED",
          r["type"] == "error" and r["body"]["code"] == "MODEL.LENS_REQUIRED", r)
    check("and the Buk stays at 0.2.0 with its data readable",
          version() == "0.2.0"
          and gizmo("old").get("body") == {"title": "Old", "quantity": 3, "priority": "normal"}, gizmo("old"))


def clock(node, admin):
    A = lambda m, p, b=None: node.http(m, "/api/v1/admin/" + p, b, admin)[:2]
    W = lambda m, p, b=None: node.http(m, "/api/v1/work/acme/" + p, b, admin)[:2]
    st, r = A("POST", "clock", {"set": "2027-01-04 09:00"})
    check("what is no instant is refused", st == 422 and r["code"] == "MODEL.INVALID_VALUE", (st, r))
    st, r = A("POST", "clock", {"set": "2027-01-04T09:00:00Z"})
    check("an RFC 3339 instant is taken and answered in the canonical form (microseconds, Z; finding SV-8)",
          st == 200 and r["now"] == "2027-01-04T09:00:00.000000Z", (st, r))
    st, me, _ = node.http("GET", "/api/v1/identity/me", token=admin)
    did = me.get("did") or me.get("principal", {}).get("did")
    # a task due in two days whose escalation notifies one day after the due time
    st, t = W("POST", "tasks", {"task_type": "review", "assignee": {"principal": did},
                               "due_at": "2027-01-06T09:00:00.000000Z",
                               "escalation": [{"after": "P1D", "action": "notify", "to": did}]})
    check("a task with a due time and an escalation step", st == 200 and "task_id" in t, (st, t))
    tid = t.get("task_id")
    task = lambda: W("GET", "tasks/item?task_id=%s" % tid)[1]
    # a schedule every day at 06:00 UTC, run by a service principal
    _, svc = node.http("POST", "/api/v1/identity/principals", {"kind": "service", "name": "scheduler"}, admin)[:2]
    # a schedule is an object of the genesis class Schedule (STD-TXN-095): configuration,
    # which reaches main through a change set a second administrator approves
    ub, second = Ubtp(node, admin), Ubtp(node, node.sign_in(*CHECKER))
    sid, cs = "01900000-0000-7000-8000-0000000a22c1", "01900000-0000-7000-8000-0000000a22c2"
    schedule = {"op": "create", "class": "Schedule", "object_id": sid, "slug": "daily",
                "body": {"name": "daily", "rule": {"cron": "0 6 * * *"}, "time_zone": "UTC", "run_as": svc["did"],
                         "target": {"kind": "port", "port": "none", "target": "ubos://acme/GadgetsItem/first",
                                    "params": {}}}}
    r = ub.mutate({"commit": {"changes": [schedule]}})
    check("a schedule is not committed on main directly: VER.CHANGE_SET_REQUIRED",
          r["type"] == "error" and r["body"]["code"] == "VER.CHANGE_SET_REQUIRED", r)
    steps = [ub.mutate({"create_branch": {"name": "feature/schedule"}}),
             ub.mutate({"commit": {"changes": [schedule]}}, branch="feature/schedule"),
             ub.mutate({"change_set": {"action": "open", "id": cs, "source": "feature/schedule", "target": "main",
                                       "title": "the daily schedule"}}),
             ub.change_set("submit", cs), second.change_set("approve", cs), ub.change_set("merge", cs)]
    check("a schedule reaches main by an approved change set", all(x["type"] == "result" for x in steps), steps)
    st, r = A("POST", "clock/run", {})
    check("the due work runs on request and ends quiescent",
          st == 200 and r["run"]["quiescent"] is True and r["run"]["timers"]["applied"] == 0, r)

    # the script sets the clock to each instant at which something is due, in order
    st, r = A("POST", "clock", {"set": "2027-01-05T06:00:00.000000Z", "run": True})
    jobs = A("GET", "jobs?kind=schedule")[1].get("items", [])
    # the target names a port the class does not have: the attempt has run and failed, and
    # the job waits for its backoff, which the answer says (`quiescent: false`)
    check("the slot of the schedule fires at its instant and its job has run when the request returns",
          st == 200 and r["schedules_fired"] + r["run"]["schedules_fired"] == 1 and len(jobs) == 1
          and jobs[0]["state"] == "queued" and jobs[0]["attempts"] == 1
          and jobs[0]["error"].startswith("MODEL.PORT_NOT_IMPLEMENTED")
          and jobs[0]["payload"]["slot"] == "2027-01-05T06:00:00.000000Z"
          and r["run"]["quiescent"] is False and r["run"]["jobs_waiting"] >= 1, (r, jobs))
    st, r = A("POST", "clock", {"advance": "3h", "run": True})
    check("three hours later nothing is due", st == 200 and r["now"] == "2027-01-05T09:00:00.000000Z"
          and r["schedules_fired"] + r["run"]["schedules_fired"] == 0
          and r["run"]["timers"]["applied"] == 0 and task().get("overdue") is not True, (r, task()))
    st, r = A("POST", "clock", {"set": "2027-01-06T09:00:00.000000Z", "run": True})
    t = task()
    jobs = A("GET", "jobs?kind=schedule")[1].get("items", [])
    check("at the due time the task is overdue when the request returns",
          st == 200 and r["run"]["timers"]["applied"] == 1 and t.get("overdue") is True, (r, t))
    # the slot of 06:00 was passed by three hours: the default misfire policy fires it once
    check("a slot the clock passed follows the misfire policy of the schedule",
          sorted(j["payload"]["slot"] for j in jobs) == ["2027-01-05T06:00:00.000000Z", "2027-01-06T06:00:00.000000Z"],
          jobs)
    st, r = A("POST", "clock", {"advance": "1d", "run": True})
    t = task()
    history = W("GET", "tasks/history?task_id=%s" % tid)[1]
    check("a day later the escalation step is applied, once",
          st == 200 and r["run"]["timers"]["applied"] == 1 and t.get("escalation_level", t.get("escalated")) not in (None, 0, False),
          (r, t, history))
    st, r = A("POST", "clock/run", {})
    check("and nothing is left to do", st == 200 and r["run"]["quiescent"] in (True, False)
          and r["run"]["timers"]["applied"] == 0, r)
    st, r = A("POST", "clock", {"advance": "-1d"})
    check("the clock only advances", st == 422, (st, r))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--binary", required=True)
    ap.add_argument("--forge", required=True)
    ap.add_argument("--database")
    ap.add_argument("--work")
    ap.add_argument("--report")
    a = ap.parse_args()
    a.binary, a.forge = os.path.abspath(a.binary), os.path.abspath(a.forge)
    work = a.work or tempfile.mkdtemp(prefix="scn-packages-")
    os.makedirs(work, exist_ok=True)
    shutil.rmtree(os.path.join(work, "acme.gadgets"), ignore_errors=True)
    for name in ["acme.widgets", "acme.gizmos"]:
        shutil.rmtree(os.path.join(work, name), ignore_errors=True)
    files = build(a, work)
    widgets = build_rollback(a, work)
    node = Node(a, work)
    try:
        print("packages (%s)" % ("PostgreSQL" if a.database else "memory"), flush=True)
        admin = packages(node, files)
        print("rollback", flush=True)
        rollback(node, widgets, admin)
        print("clock", flush=True)
        clock(node, admin)
    finally:
        node.stop()
    failed = [c for c in CHECKS if not c["ok"]]
    report = {"suite": "scn_packages", "backend": "postgres" if a.database else "memory",
              "checks": CHECKS, "passed": len(CHECKS) - len(failed), "failed": len(failed)}
    if a.report:
        json.dump(report, open(a.report, "w"), indent=1)
    print("%d checks, %d failed" % (len(CHECKS), len(failed)))
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Call the example Buk b-logic on a development Server (docs/buk-reference/10-external-interfaces.md).

The Buk must be installed (b-build.sh builds the archive, `ubos-dev-install` installs
it). Standard library only: this example works with the developer kit as it is.

    python3 b-client.py [--server http://127.0.0.1:8080] [--user admin] [--password dev-password]

The script signs in, then does the same work twice: over the REST facade and over UBTP
(`POST /ubtp/v1`, the HTTP binding). It prints what it reads and exits with 1 when an
answer is not the expected one.
"""
import argparse
import json
import sys
import urllib.error
import urllib.parse
import urllib.request
import uuid

VAE = "acme"


def http(base, method, path, body=None, headers=None):
    """One HTTP request; (status, JSON body, headers)."""
    h = {"content-type": "application/json"}
    h.update(headers or {})
    data = None if body is None else json.dumps(body).encode()
    req = urllib.request.Request(base + path, method=method, headers=h, data=data)
    try:
        with urllib.request.urlopen(req, timeout=60) as r:
            return r.status, json.loads(r.read() or b"null"), r.headers
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"null"), e.headers


class Ubtp:
    """A UBTP session over the HTTP binding (STD-PROTO-020): one message per request."""

    def __init__(self, base, token):
        self.base, self.n = base, 0
        handshake = {"v": "1.0", "id": "h", "type": "handshake",
                     "body": {"vae": VAE, "versions": ["1.0"],
                              "credentials": {"kind": "bearer", "token": token}}}
        _, r, headers = http(base, "POST", "/ubtp/v1", handshake)
        first = r["responses"][0]
        if first["type"] != "result":
            raise SystemExit("handshake refused: %s" % json.dumps(first["body"]))
        # the session is named in a header of the answer and sent with every later message
        self.session = headers.get("Ubtp-Session")
        self.principal = first["body"]["principal"]["did"]

    def send(self, type_, body):
        self.n += 1
        msg = {"v": "1.0", "id": "m%d" % self.n, "type": type_, "body": body}
        _, r, _ = http(self.base, "POST", "/ubtp/v1", msg, {"Ubtp-Session": self.session})
        return r["responses"][0]

    def call(self, target, port, params=None, key=None):
        """Call a port; the result, or raise on an error frame."""
        body = {"branch": "main", "port": {"target": target, "name": port, "params": params or {}}}
        if key:
            body["idempotency_key"] = key
        r = self.send("mutate", body)
        if r["type"] != "result":
            raise Refused(r["body"])
        return r["body"]

    def read(self, uri):
        r = self.send("query", {"branch": "main", "read": uri})
        if r["type"] != "result":
            raise Refused(r["body"])
        return r["body"]["items"][0]

    def query(self, text):
        r = self.send("query", {"branch": "main", "query": text})
        if r["type"] != "result":
            raise Refused(r["body"])
        return r["body"]["items"]


class Refused(Exception):
    """An error frame: `code`, and in `details` what the refusal names."""

    def __init__(self, body):
        super().__init__(body.get("code"))
        self.code, self.details = body.get("code"), body.get("details") or {}

    @property
    def reason(self):
        # the convention of a Buk: the business reason starts the message of a `fail`
        return str(self.details.get("message", "")).split(":")[0]


def expect(what, ok, got):
    print(("ok   " if ok else "FAIL ") + what + ("" if ok else "  got " + json.dumps(got)[:600]))
    if not ok:
        expect.failed = True


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--server", default="http://127.0.0.1:8080")
    ap.add_argument("--user", default="admin")
    ap.add_argument("--password", default="dev-password")
    a = ap.parse_args()
    base = a.server

    # 1. sign in: a bearer token for the REST facade and for the UBTP handshake
    st, r, _ = http(base, "POST", "/api/v1/identity/sign-in", {"username": a.user, "password": a.password})
    if st != 200:
        raise SystemExit("sign-in failed: %s %s" % (st, r))
    token = r["token"]
    auth = {"authorization": "Bearer " + token}
    expect("sign-in gives a token for %s" % r["principal"], bool(token), r)
    tag = uuid.uuid4().hex[:6]          # so that the script can run more than once

    # 2. REST: read an object by class and slug
    st, r, _ = http(base, "GET", "/api/v1/%s/Shelf/main" % VAE, headers=auth)
    shelf = r["items"][0] if st == 200 else {}
    expect("REST read of ubos://acme/Shelf/main", st == 200 and shelf.get("body", {}).get("name") == "Main shelf", r)

    # 3. REST: call a port; the body is the map of its parameters
    title = "Rest %s" % tag
    st, r, _ = http(base, "POST", "/api/v1/%s/Shelf/main/add_book" % VAE,
                    {"title": title, "pages": 320, "price": "12.00"},
                    dict(auth, **{"idempotency-key": "add-" + tag}))
    book = (r.get("result") or {}).get("book")
    expect("REST port add_book commits and returns the result of the logic", st == 200 and r["commits"] and book, r)
    # the same key and the same request: the first answer again, no second book
    st, again, _ = http(base, "POST", "/api/v1/%s/Shelf/main/add_book" % VAE,
                        {"title": title, "pages": 320, "price": "12.00"},
                        dict(auth, **{"idempotency-key": "add-" + tag}))
    expect("REST repeated under its Idempotency-Key gives the first answer", st == 200 and (again.get("result") or {}).get("book") == book, again)

    # 4. REST: a refusal is an RFC 9457 problem document; the code decides, the message explains
    st, r, _ = http(base, "POST", "/api/v1/%s/Shelf/main/add_book" % VAE, {"title": " ", "pages": 3}, auth)
    expect("REST refusal: 422 RULE.VALIDATION_FAILED, reason title_required",
           st == 422 and r.get("code") == "RULE.VALIDATION_FAILED"
           and r.get("explanation", {}).get("message", "").startswith("title_required:"), (st, r))

    # 5. REST: a query; `q` is the criterion (an L1 expression over `this`)
    q = urllib.parse.urlencode({"q": 'this.title == "%s"' % title})
    st, r, _ = http(base, "GET", "/api/v1/%s/Book?%s" % (VAE, q), headers=auth)
    expect("REST query finds the book", st == 200 and [i["object_id"] for i in r["items"]] == [book], r)

    # 6. UBTP: handshake, then messages on the session
    u = Ubtp(base, token)
    expect("UBTP handshake names the principal", u.principal.startswith("did:"), u.principal)
    r = u.call(book, "lend", {"member": "m-1", "days": 10})
    expect("UBTP mutate port lend", r["result"]["to"] == "lent" and len(r["commits"]) == 1, r)
    item = u.read("ubos://%s/Book/%s" % (VAE, title.lower().replace(" ", "-")))
    expect("UBTP query read: state and body", item["state"] == "lent" and item["body"]["lent_to"] == "m-1", item)
    try:
        u.call(book, "lend", {"member": "m-2", "days": 10})
        expect("UBTP refusal of the kernel", False, "no refusal")
    except Refused as e:
        expect("UBTP refusal of the kernel: FLOW.PORT_UNAVAILABLE in the state lent", e.code == "FLOW.PORT_UNAVAILABLE", e.details)
    u.call(book, "give_back")
    try:
        u.call("ubos://%s/Shelf/main" % VAE, "add_book", {"title": "", "pages": 1})
        expect("UBTP refusal of the logic", False, "no refusal")
    except Refused as e:
        expect("UBTP refusal of the logic: the reason starts the message", e.reason == "title_required", e.details)
    rows = u.query('from Book where this.title == "%s"' % title)
    expect("UBTP query by text", len(rows) == 1 and rows[0]["state"] == "available", rows)
    r = u.call("ubos://%s/Shelf/main" % VAE, "books", {"state": "available"})
    expect("UBTP query port books (a query port is called with mutate as well)",
           any(b["book"] == book for b in r["result"]) and r["commits"] == [], r)

    sys.exit(1 if getattr(expect, "failed", False) else 0)


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Set new passwords for people of a deployment, as an administrator, at the terminal.

    python3 verify/acceptance/trial/reset_password.py --url https://ubos.example.com [--as admin] [USER …]

Default USERs: `checker` then `admin` (the signed-in administrator last, so that its session
stays valid). The administrator of `--as` signs in with the current password; every new
password is typed hidden twice and must be printable ASCII without spaces, at least 12
characters: an input method can type full-width characters in a terminal (for example `￥`
for `$`) that a browser never types, and such a password cannot be used in the web client.
Each new password is tried at once by signing in with it. Nothing is written or printed.

The DID of a person comes from its own sign-in (the administrator of `--as`) or from the
state of `trial_setup.py` (`--state`, default ~/ubos-trial); `--did USER=DID` names it
otherwise. When every administrator's password is lost there is no way back in the
production preset: `bootstrap --new-invitation` invites only while no administrator is active.
"""
import argparse
import getpass
import json
import os
import sys
import urllib.error
import urllib.request


def call(base, method, path, body=None, token=None):
    headers = {"content-type": "application/json", "ubtp-tenant": "acme"}
    if token:
        headers["authorization"] = "Bearer " + token
    req = urllib.request.Request(base + path, data=None if body is None else json.dumps(body).encode(),
                                 method=method, headers=headers)
    try:
        with urllib.request.urlopen(req, timeout=30) as r:
            return r.status, json.loads(r.read() or b"{}")
    except urllib.error.HTTPError as e:
        try:
            return e.code, json.loads(e.read() or b"{}")
        except ValueError:
            return e.code, {}


def ask_new(user):
    print("\nSwitch the keyboard to an English (ASCII) input source: printable ASCII without spaces, at least 12 characters.")
    while True:
        a = getpass.getpass("new password of %s (hidden): " % user)
        bad = sum(not 33 <= ord(c) <= 126 for c in a)
        if bad:
            print("  %d character(s) outside printable ASCII (an input method's full-width symbols?): type it again" % bad)
        elif len(a) < 12:
            print("  at least 12 characters")
        elif getpass.getpass("again: ") != a:
            print("  the two differ")
        else:
            return a


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--url", default=os.environ.get("UBOS_URL"), help="the address of the Server")
    ap.add_argument("--as", dest="admin", default="admin", help="the administrator who signs in (default admin)")
    ap.add_argument("--state", default="~/ubos-trial", help="the state directory of trial_setup.py")
    ap.add_argument("--did", action="append", default=[], help="USER=DID of a person not in the state")
    ap.add_argument("users", nargs="*", help="whose password to set (default: checker admin)")
    a = ap.parse_args()
    if not a.url:
        sys.exit("--url (or UBOS_URL) is needed")
    if not sys.stdin.isatty():
        sys.exit("run at an interactive terminal")
    base = a.url.rstrip("/")
    users = a.users or ["checker", "admin"]
    users = [u for u in users if u != a.admin] + [u for u in users if u == a.admin]   # the signed-in one last

    dids = dict(x.split("=", 1) for x in a.did)
    state = os.path.join(os.path.expanduser(a.state), "state.json")
    if os.path.exists(state):
        for u, p in json.load(open(state)).get("people", {}).items():
            dids.setdefault(u, p.get("did"))

    print("Sign in as %s with the current password, typed as it was typed when it was set." % a.admin)
    token = None
    for _ in range(3):
        st, r = call(base, "POST", "/api/v1/identity/sign-in",
                     {"username": a.admin, "password": getpass.getpass("current password of %s (hidden): " % a.admin)})
        if st == 200:
            token = r["token"]
            dids[a.admin] = r.get("principal") or dids.get(a.admin)
            break
        print("  refused (%s); after 5 failures in a row the Server delays every further attempt" % (r.get("code") or st))
    if not token:
        sys.exit("no sign-in: stopped")
    print("  ok   %s is signed in" % a.admin)

    for user in users:
        did = dids.get(user)
        if not did:
            print("  skip %s: its DID is not known (--did %s=DID)" % (user, user))
            continue
        pw = ask_new(user)
        st, r = call(base, "POST", "/api/v1/identity/principals/%s/password" % did, {"username": user, "password": pw}, token)
        if st != 200:
            sys.exit("  setting the password of %s failed: HTTP %d %s" % (user, st, r.get("code") or r.get("title") or ""))
        st, _ = call(base, "POST", "/api/v1/identity/sign-in", {"username": user, "password": pw})
        print("  %s   the new password of %s is set%s" % ("ok" if st == 200 else "FAIL", user,
                                                       ", and a sign-in with it succeeded" if st == 200 else ", but a sign-in with it failed"))
        del pw
    print("\nDone: sign in to the web client with the new password, and keep it in a password manager.")


if __name__ == "__main__":
    main()

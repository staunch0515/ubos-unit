#!/usr/bin/env python3
"""A trial of a fresh production deployment: both Buks, a small organisation and a walk through
the browser, in one command at the operator's terminal (a trial, not acceptance evidence).

    python3 verify/acceptance/trial/trial_setup.py --url https://ubos.example.com

Run as root on the host of the Server (step 1 runs `ubos-server bootstrap --new-invitation`),
in an interactive terminal, after `install-ubos.sh` or INSTALL.md sections 2 to 7:

  1. the administrator `admin` sets the password through a fresh invitation that is never
     shown (skipped when the state says it is set: then the password is asked)
  2. the second administrator `checker` — its password is typed too: it approves the change
     sets (maker-checker) and is the only way back when the password of `admin` is lost —
     and the demo people, with random passwords held in this process only
  3. `leave` 2.0 and `rooms` 1.0, each by one change set of two administrators
  4. the department, the employees, the leave years, the HR opening and annual grant; the
     rooms administrator and three rooms
  5. the walk through the browser (`walk_trial.mjs`): sign-in, a leave request approved by
     the manager, a room booking — with screenshots

Passwords are typed hidden, must be printable ASCII (an input method can type full-width
characters in a terminal that a browser never types) and are never written or printed.
The state directory (`--state`, default ~/ubos-trial) keeps only user names, DIDs, the
steps done, the log, the result of the walk and the screenshots. The demo people's passwords
are gone when this ends; the administrator gives a person one with
POST /api/v1/identity/principals/<did>/password (`reset_password.py`).

The walk needs Playwright and Chromium once (outside the checkout):
    npm install --prefix ~/ubos-trial playwright && npx --prefix ~/ubos-trial playwright install --with-deps chromium
"""
import argparse
import datetime
import getpass
import json
import os
import re
import secrets
import subprocess
import sys
import urllib.error
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(os.path.dirname(HERE)))
sys.path.insert(0, os.path.join(REPO, "verify", "acceptance", "ph3"))
import kit  # noqa: E402
import admin_setup as base  # noqa: E402

must, oid = base.must, base.oid
ROOMS_DIST = os.path.join(REPO, "buks", "rooms", "dist")
ROOMS_POLICY = "b00c0000-0000-4000-8000-000000000002"

# the demo organisation (codes as the people file of the leave Buk has them)
PEOPLE = [
    {"code": "A1", "role": "employee", "name": "Emma Li", "username": "employee1", "rooms": ["rooms.user"]},
    {"code": "A2", "role": "manager", "name": "Mark Chen", "username": "manager1", "rooms": ["rooms.user"]},
    {"code": "A3", "role": "head", "name": "Helen Wu", "username": "head1", "rooms": []},
    {"code": "A4", "role": "hr", "name": "Hannah Zhao", "username": "hr1", "rooms": []},
]
ROOMS_ADMIN = {"name": "Ryan Rooms", "username": "roomsadmin1"}
ROOMS = [{"name": "Atlas", "capacity": 4}, {"name": "Birch", "capacity": 8},
         {"name": "Boardroom", "capacity": 16, "requires_approval": True, "manager": "manager1"}]


class Tee:
    def __init__(self, *streams):
        self.streams = streams

    def write(self, s):
        for x in self.streams:
            x.write(s)
            x.flush()

    def flush(self):
        for x in self.streams:
            x.flush()


class MemState:
    """admin_setup.State without the file: the data lives in this process only."""
    def __init__(self):
        self.dir, self.data = None, {}

    def save(self):
        pass


class Trial:
    def __init__(self, a):
        self.a = a
        self.dir = os.path.abspath(os.path.expanduser(a.state))
        os.makedirs(self.dir, mode=0o700, exist_ok=True)
        self.path = os.path.join(self.dir, "state.json")
        self.st = json.load(open(self.path)) if os.path.exists(self.path) else {"done": [], "people": {}}

    def save(self):
        with open(self.path + ".tmp", "w") as fh:
            json.dump(self.st, fh, indent=1, ensure_ascii=False)
        os.replace(self.path + ".tmp", self.path)


def step(title):
    print("\n== %s ==" % title)


def ask_new_password(who):
    print("  Switch the keyboard to an English (ASCII) input source: printable ASCII without spaces, at least 12 characters.")
    while True:
        a = getpass.getpass("  new password of %s (hidden): " % who)
        if any(not 33 <= ord(c) <= 126 for c in a):
            print("  it holds characters outside printable ASCII (an input method?): type it again")
        elif len(a) < 12:
            print("  at least 12 characters")
        elif getpass.getpass("  again: ") != a:
            print("  the two differ")
        else:
            return a


def set_admin_password(t):
    step("1. The password of the administrator admin")
    r = subprocess.run(["sudo", "-u", "ubos", "ubos-server", "bootstrap", "--config", t.a.config, "--new-invitation"],
                       capture_output=True, text=True, cwd="/var/lib/ubos")
    links = [x.rstrip("'\"") for x in re.findall(r"https://\S+/invitations/\S+", r.stdout + r.stderr)]
    if r.returncode != 0 or not links:
        sys.exit("no invitation (exit status %d; the output is not shown). An active administrator exists already? "
                 "Then sign in as it, or set the password of admin with reset_password.py" % r.returncode)
    while True:
        pw = ask_new_password("admin")
        req = urllib.request.Request(links[0], data=json.dumps({"password": pw}).encode(), method="POST",
                                     headers={"content-type": "application/json"})
        try:
            with urllib.request.urlopen(req, timeout=30):
                pass
        except urllib.error.HTTPError as e:
            print("  refused: %s" % e.read().decode(errors="replace")[:300])
            continue
        print("  ok   the password of admin is set")
        t.st["admin_password_set"] = True
        t.save()
        return pw


def ensure_person(s, t, name, username, role, extra_roles=(), password=None):
    """A principal with a password held in memory (random unless given); its DID is kept in the state."""
    known = t.st["people"].get(username)
    if known:
        did = known["did"]
    else:
        code, r = s.http("POST", "/api/v1/identity/principals", {"kind": "human", "name": name, "role": role})
        must(code == 200 and r.get("did"), "principal %s (%s, %s)" % (name, username, role), r)
        did = r["did"]
        t.st["people"][username] = {"did": did, "name": name, "role": role}
        t.save()
    for x in extra_roles:
        code, r = s.http("GET", "/api/v1/identity/principals/%s/roles" % did)
        have = (r.get("roles") or [r.get("role")]) if code == 200 else []
        if x not in have:
            code, r = s.http("POST", "/api/v1/identity/principals/%s/roles" % did, {"add": [x]})
            must(code == 200, "%s also holds %s" % (username, x), r)
    password = password or "Trial-" + secrets.token_urlsafe(14)
    code, r = s.http("POST", "/api/v1/identity/principals/%s/password" % did, {"username": username, "password": password})
    must(code == 200, "password of %s set (held in memory only)" % username, {"status": code, "code": (r or {}).get("code")})
    return {"did": did, "username": username, "password": password, "name": name}


def install_rooms(s, version="1.0.0"):
    code, have = s.http("GET", "/api/v1/admin/buks/item?buk=rooms")
    if code == 200 and have.get("status") == "installed":
        print("  kept rooms %s is installed" % have.get("version"))
        return
    load = lambda n: json.load(open(os.path.join(ROOMS_DIST, n)))  # noqa: E731
    for n, role in (("publisher.json", None), ("verifier.json", "verifier")):
        body = dict({"did": load(n)}, **({"role": role} if role else {}))
        code, r = s.http("POST", "/api/v1/admin/buks/trust", body)
        must(code == 200, "the %s of rooms is trusted" % (role or "publisher"), r)
    code, r = s.http("POST", "/api/v1/admin/buks/install", {
        "archive": load("rooms-%s.buk" % version), "verifications": [load("rooms-%s.verification.json" % version)]})
    must(code == 200 and r.get("action") == "install", "the installation of rooms %s is staged" % version, r)
    s.change_set(r["change_set"], "installation of rooms %s" % version)
    code, have = s.http("GET", "/api/v1/admin/buks/item?buk=rooms")
    must(have.get("status") == "installed" and have.get("version") == version,
         "rooms %s is installed, verified by %s" % (version, (have.get("verification") or {}).get("verified_by")), have)


def setup_rooms(s, boss, people):
    session = s.session(boss["username"], boss["password"])

    def port(target, name, params=None):
        r = session.mutate({"port": {"target": target, "name": name, "params": params or {}}})
        return (r["body"].get("result"), None) if r["type"] == "result" else (None, r["body"])

    res, err = port(ROOMS_POLICY, "set_administrator", {"principal": boss["did"]})
    must(err is None, "%s is named the rooms administrator" % boss["name"], err)
    r = session.send("query", {"branch": "main", "query": {"from": "Room", "limit": 1000}})
    there = {x["body"].get("name") for x in (r["body"].get("items", []) if r["type"] == "result" else [])}
    for room in ROOMS:
        if room["name"] in there:
            print("  kept the room %s exists" % room["name"])
            continue
        params = {"name": room["name"], "capacity": room["capacity"]}
        if room.get("requires_approval"):
            params["requires_approval"] = True
        if room.get("manager"):
            params["manager"] = people[room["manager"]]["did"]
        res, err = port(ROOMS_POLICY, "add_room", params)
        must(err is None, "the room %s (%d seats) is added" % (room["name"], room["capacity"]), err or res)


def next_weekday(d):
    d += datetime.timedelta(days=1)
    while d.weekday() >= 5:
        d += datetime.timedelta(days=1)
    return d


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--url", default=os.environ.get("UBOS_URL"), help="the address of the Server (server.public_url)")
    ap.add_argument("--config", default="/etc/ubos/ubos.toml")
    ap.add_argument("--state", default="~/ubos-trial", help="the state directory, outside the checkout (default ~/ubos-trial)")
    ap.add_argument("--node-path", help="node_modules holding playwright (default <state>/node_modules)")
    ap.add_argument("--no-walk", action="store_true", help="set up only; no walk through the browser")
    a = ap.parse_args()
    if not a.url:
        sys.exit("--url (or UBOS_URL) is needed")
    if os.geteuid() != 0 or not sys.stdin.isatty():
        sys.exit("run as root at an interactive terminal")
    url = a.url.rstrip("/")
    t = Trial(a)
    sys.stdout = Tee(sys.__stdout__, open(os.path.join(t.dir, "setup.log"), "a", encoding="utf-8"))
    print("\n######## trial_setup %s ########" % datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="seconds"))

    if not t.st.get("admin_password_set"):
        admin_pw = set_admin_password(t)
    else:
        admin_pw = getpass.getpass("password of admin (hidden): ")
    s = base.Setup(kit.Api(url, "acme", None), ("admin", admin_pw), MemState())
    print("  ok   admin is signed in")

    step("2. The second administrator (password typed) and the demo people (random passwords, in memory only)")
    checker = ensure_person(s, t, "Second administrator", "checker", "admin",
                            password=ask_new_password("the second administrator checker (maker-checker; the way back when "
                                                      "the password of admin is lost)"))
    s.state.data["checker"] = checker
    people = {}
    for n, p in enumerate(PEOPLE, 1):
        role = "leave.hr" if p["role"] == "hr" else "leave.employee"
        q = ensure_person(s, t, p["name"], p["username"], role)
        people[p["username"]] = dict(p, **q, identity_role=role, object_id=oid("0e", n))
    s.state.data.update(people=list(people.values()), organisation="UBOS Trial Co.",
                        department={"code": "OPS", "name": "Operations"}, holidays=[], opening_balances={})

    step("3. leave 2.0 (one change set, two administrators)")
    s.service_principal()
    s.install("2.0.0")

    leave_day = next_weekday(datetime.datetime.now(datetime.timezone.utc).date())
    if "organisation" not in t.st["done"]:
        step("4. The organisation: department, employees, leave years; HR opening and annual grant")
        s.organisation(leave_day.year)
        t.st["done"].append("organisation")
        t.st["year"] = leave_day.year
        t.save()
    else:
        s.state.data["year"] = t.st.get("year", leave_day.year)
    if "hr-opening" not in t.st["done"]:
        s.hr_opening()
        t.st["done"].append("hr-opening")
        t.save()

    step("5. rooms 1.0 (one change set, two administrators) and the rooms")
    install_rooms(s)
    for p in PEOPLE:
        if p["rooms"]:
            people[p["username"]]["password"] = ensure_person(s, t, p["name"], p["username"], "leave.employee",
                                                              p["rooms"])["password"]
    boss = ensure_person(s, t, ROOMS_ADMIN["name"], ROOMS_ADMIN["username"], "rooms.admin")
    setup_rooms(s, boss, people)
    if a.no_walk:
        return

    shots = os.path.join(t.dir, "screenshots")
    step("6. The walk through the browser (screenshots in %s)" % shots)
    info = {
        "url": url + "/app/", "base": url, "tenant": "acme", "vae": "acme", "backend": "trial",
        "admin": {"username": "admin", "password": admin_pw},
        "employees": [
            {"id": "admin", "username": "admin", "name": "Administrator", "password": admin_pw},
            {"id": "emp", **{k: people["employee1"][k] for k in ("username", "password", "name")}},
            {"id": "mgr", **{k: people["manager1"][k] for k in ("username", "password", "name")}},
        ],
        "leave_day": leave_day.isoformat(), "book_day": next_weekday(leave_day).isoformat(),
    }
    env = dict(os.environ, NODE_PATH=a.node_path or os.path.join(t.dir, "node_modules"))
    # the people and their passwords go through a pipe, never to a file
    proc = subprocess.Popen(["node", os.path.join(HERE, "walk_trial.mjs"), "/dev/stdin",
                             os.path.join(t.dir, "walk-result.json"), shots],
                            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, env=env)
    proc.stdin.write(json.dumps(info))
    proc.stdin.close()
    del info, admin_pw
    for line in proc.stdout:
        print(line.rstrip())
    rc = proc.wait()
    print("\nthe walk ended with status %d (0: every check passed); result %s, screenshots %s"
          % (rc, os.path.join(t.dir, "walk-result.json"), shots))
    print("the passwords of the demo people existed in this run only and are gone")
    sys.exit(rc)


if __name__ == "__main__":
    main()

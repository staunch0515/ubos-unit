#!/usr/bin/env python3
"""A screenshot walkthrough of the running system: `leave` 2.0 and `rooms` 1.0 on one
Server, used by people in the generated Web UI.

    python3 verify/demo/walkthrough.py

One command starts `ubos-server` (the `dev` preset for its test clock, in memory,
`--access policy`, the built web client), prepares it through the code of the existing
harnesses and then drives Chromium with Playwright (`walkthrough.mjs`):

  1. `verify/scenarios/web/setup.py` (`start`): `leave` 2.0 installed by a change set of
     two administrators, the sample organisation Harbor Lane Studio
     (`buks/leave/sample/organisation.json`) with a principal per employee, the balances
     and the annual grant, the clock at 2027-03-01 09:00 UTC;
  2. `rooms` 1.0 installed beside it, as `verify/ops/ph4-4/together.py` (`Beside`) installs
     it: the publisher and the verifier of `buks/rooms/dist` trusted, the archive staged,
     the change set submitted, approved by the second administrator and merged;
  3. the organisation of `buks/rooms/sample/organisation.json`: its five people are
     employees of the leave sample under the same names, so each gets the role of rooms
     added to the principal he or she already has (`POST …/principals/{did}/roles`,
     DEC-140 item 3) — `rooms.admin` for the rooms administrator, `rooms.user` for the
     others; then the rooms administrator and the three rooms through the ports;
  4. two bookings of the day made through the API by the people themselves, so that the
     calendar of the day is not empty.

Everything else is done in the browser, by the labels the pages show, and photographed:
`shots/NN-name.png` (1280×800 at a device scale factor of 2) and `shots/captions.json`.
The pictures are reduced to a palette after the run (`pngquant` when installed, else
Pillow when installed, else left as they are).

Usage:
  walkthrough.py [--shots DIR] [--web clients/web/dist] [--binary ubos-server] [--forge forge] [--work DIR]

Needs: the binaries `ubos-server` and `forge`, `clients/web/dist`, the archives of
`buks/leave/dist` and `buks/rooms/dist`, Node.js with Playwright and its Chromium
(`NODE_PATH`, default /opt/node-tools/node_modules). See README.md.
"""

import argparse
import importlib.util
import json
import os
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
ROOMS = os.path.join(ROOT, "buks", "rooms")
ROOMS_POLICY = "b00c0000-0000-4000-8000-000000000002"
DAY = "2027-03-01"


def load(name, *path):
    spec = importlib.util.spec_from_file_location(name, os.path.join(ROOT, *path))
    mod = importlib.util.module_from_spec(spec)
    sys.modules[name] = mod
    spec.loader.exec_module(mod)
    return mod


setup = load("web_setup", "verify", "scenarios", "web", "setup.py")
sp = setup.sp
must = setup.must


def at(hhmm, day=DAY):
    return "%sT%s:00.000000Z" % (day, hhmm)


def rooms_beside(node, info):
    """`rooms` 1.0 beside `leave`, with the organisation of its sample; the people are the
    employees of the same names."""
    dist = os.path.join(ROOMS, "dist")
    need = ["rooms-1.0.0.buk", "rooms-1.0.0.verification.json", "publisher.json", "verifier.json"]
    if not all(os.path.exists(os.path.join(dist, n)) for n in need):
        raise SystemExit("no packed rooms Buk in buks/rooms/dist: run buks/rooms/build.sh")
    admin = node.sign_in(info["admin"]["username"], info["admin"]["password"])
    http = lambda m, p, b=None: node.http(m, p, b, admin)[:2]  # noqa: E731
    f = lambda n: setup.load_json(dist, n)  # noqa: E731
    st, r = http("POST", "/api/v1/admin/buks/trust", {"did": f("publisher.json")})
    st2, r2 = http("POST", "/api/v1/admin/buks/trust", {"did": f("verifier.json"), "role": "verifier"})
    must(st == 200 and st2 == 200, "trust of the publisher and the verifier of rooms", (r, r2))
    st, r = http("POST", "/api/v1/admin/buks/install",
                 {"archive": f("rooms-1.0.0.buk"), "verifications": [f("rooms-1.0.0.verification.json")]})
    must(st == 200 and r.get("action") == "install", "staging of rooms 1.0.0", r)
    setup.change_set(sp.Ubtp(node, admin), sp.Ubtp(node, node.sign_in(*sp.CHECKER)), r["change_set"], "installation of rooms")

    org = setup.load_json(ROOMS, "sample", "organisation.json")
    by_name = {e["name"]: e for e in info["employees"]}
    people, sessions = {}, {}
    for p in org["people"]:
        e = by_name.get(p["name"])
        must(e is not None, "the person %s of the rooms sample is an employee of the leave sample" % p["name"], sorted(by_name))
        role = "rooms.admin" if p["id"] == org["rooms_administrator"] else "rooms.user"
        st, r = http("POST", "/api/v1/identity/principals/%s/roles" % e["principal"], {"add": [role]})
        must(st == 200, "the role %s of %s" % (role, p["name"]), r)
        people[p["id"]] = dict(e, rooms_role=role, roles=(r.get("principal") or {}).get("roles"))
    for who, e in people.items():
        # a change of roles closes the open sessions: everybody signs in after it
        sessions[who] = sp.Ubtp(node, node.sign_in(e["username"], e["password"]))

    def port(who, target, name, params):
        r = sessions[who].mutate({"port": {"target": target, "name": name, "params": params}})
        must(r["type"] == "result", "the port %s as %s" % (name, who), r)
        return r["body"]["result"]

    boss = org["rooms_administrator"]
    port(boss, ROOMS_POLICY, "set_administrator", {"principal": people[boss]["principal"]})
    rooms = {}
    for room in org["rooms"]:
        params = {"name": room["name"], "capacity": room["capacity"]}
        if room["requires_approval"]:
            params.update(requires_approval=True, manager=people[room["manager"]]["principal"])
        rooms[room["name"]] = port(boss, ROOMS_POLICY, "add_room", params)["object_id"]
    seeded = []
    for who, room, lo, hi, title in (("dana", "Birch", "10:00", "11:30", "Design review"),
                                     ("grace", "Atlas", "11:00", "12:00", "Customer call")):
        b = port(who, rooms[room], "book", {"title": title, "start": at(lo), "end": at(hi)})
        seeded.append({"by": who, "room": room, "title": title, "booking": b["booking"], "state": b["state"]})
    st, r = http("GET", "/api/v1/admin/buks")
    installed = sorted("%s %s" % (b.get("name"), b.get("version")) for b in (r.get("buks", []) if st == 200 else []) if not b.get("genesis"))
    must(installed == ["leave 2.0.0", "rooms 1.0.0"], "leave 2.0.0 and rooms 1.0.0 installed together", installed)
    return {"people": people, "rooms": rooms, "seeded": seeded, "organisation": org["name"], "installed": installed}


def reduce(shots):
    """Reduce the pictures to a palette: flat pages lose nothing a person sees."""
    files = sorted(os.path.join(shots, n) for n in os.listdir(shots) if n.endswith(".png"))
    tool = shutil.which("pngquant")
    how = "as written"
    if tool:
        subprocess.run([tool, "--force", "--skip-if-larger", "--ext", ".png", "--quality", "70-95", "--strip"] + files, check=False)
        how = "pngquant"
    else:
        try:
            from PIL import Image
            for path in files:
                before = os.path.getsize(path)
                with Image.open(path) as im:
                    small = im.convert("RGB").quantize(colors=256, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE)
                    small.save(path + ".tmp", format="PNG", optimize=True)
                if os.path.getsize(path + ".tmp") < before:
                    os.replace(path + ".tmp", path)
                else:
                    os.remove(path + ".tmp")
            how = "Pillow"
        except ImportError:
            pass
    return how, files


def main():
    ap = argparse.ArgumentParser(description="A screenshot walkthrough of leave 2.0 and rooms 1.0 on one Server.")
    ap.add_argument("--shots", default=os.path.join(HERE, "shots"), help="directory of the pictures and captions.json")
    ap.add_argument("--web", default=os.path.join(ROOT, "clients", "web", "dist"))
    ap.add_argument("--binary")
    ap.add_argument("--forge")
    ap.add_argument("--work", help="working directory of the Server log (default: a temporary directory)")
    a = ap.parse_args()
    a.backend, a.database, a.date, a.grant, a.access = "memory", None, DAY, True, "policy"
    a.shots = os.path.abspath(a.shots)
    made = a.work is None
    a.work = a.work or tempfile.mkdtemp(prefix="ubos-walkthrough-")
    modules = os.environ.get("NODE_PATH", "/opt/node-tools/node_modules")
    if not (shutil.which("node") and os.path.exists(os.path.join(modules, "playwright"))):
        raise SystemExit("Node.js with Playwright is needed (NODE_PATH=%s)" % modules)
    node, info = setup.start(a)
    rc = 1
    try:
        info["rooms"] = rooms_beside(node, info)
        info["day"] = DAY
        print("%s on %s: %s; the clock at %s 09:00 UTC" % (info["rooms"]["organisation"], info["url"],
                                                          ", ".join(info["rooms"]["installed"]), DAY), flush=True)
        for n in os.listdir(a.shots) if os.path.isdir(a.shots) else []:
            if n.endswith(".png") or n == "captions.json":
                os.remove(os.path.join(a.shots, n))
        path, out = os.path.join(a.work, "info.json"), os.path.join(a.work, "out.json")
        with open(path, "w", encoding="utf-8") as fh:
            json.dump(info, fh, indent=1)
        rc = subprocess.run(["node", os.path.join(HERE, "walkthrough.mjs"), path, out, a.shots],
                            env=dict(os.environ, NODE_PATH=modules), cwd=HERE, timeout=1800).returncode
    finally:
        node.stop()
    if rc == 0:
        how, files = reduce(a.shots)
        total = sum(os.path.getsize(f) for f in files)
        with open(os.path.join(a.shots, "captions.json"), encoding="utf-8") as fh:
            captions = json.load(fh)
        missing = [c["file"] for c in captions if not os.path.exists(os.path.join(a.shots, c["file"]))]
        print("%d pictures, %.1f MB (%s), %d captions%s" % (len(files), total / 1e6, how, len(captions),
                                                           "; missing: %s" % missing if missing else ""))
        rc = 1 if missing or len(captions) != len(files) else 0
    if rc == 0 and made:
        shutil.rmtree(a.work, ignore_errors=True)
    elif rc != 0:
        print("the Server log and the description are in %s" % a.work)
    print("walkthrough: %s" % ("done" if rc == 0 else "FAILED"), flush=True)
    sys.exit(rc)


if __name__ == "__main__":
    main()

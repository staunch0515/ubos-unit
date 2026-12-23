#!/usr/bin/env python3
"""VER-SCN-3510 — the scenarios SCN-601 … SCN-608 of the leave system through the generated
Web UI, in a browser (PH-3 part 5c, DEC-123; EXIT-3-20).

    python3 verify/scenarios/web/run.py --backend memory
    python3 verify/scenarios/web/run.py --backend postgres --database "host=127.0.0.1 user=U dbname=D"

It starts two Servers (`dev` preset for the test clock, `--access policy`, the built web
client) and drives Chromium with Playwright; every person signs in as their own principal:

  A. `leave` 2.0 and the sample organisation (setup.py, without the annual grant) —
     `scn_601_607.mjs`: SCN-601 … SCN-607 day by day, the clock moved by the administrator;
  B. `leave` 1.0, the requests of the sample written under 1.0 and 1.1 through the API and
     the upgrades 1.0 → 1.1 → 2.0 with `migrate`, as `buks/leave/demo/run.py` does them, up
     to the day of the upgrade to 2.0 — `scn_608.mjs`: SCN-608 on the upgraded VAE.

It prints PASS or FAIL per scenario and for the checks of VER-SCN-3510 step 2 (views
generated with no declared view; navigation and actions follow permissions; validation
preview at the field; the inbox with counts; the timeline), writes the JSON report
(`--report`) and the screenshots (`--shots DIR`). The exit code is 0 when everything passed.

Needs: the binaries (built when missing), `clients/web/dist` (`npm ci && npm run build` in
clients/web), Node.js with Playwright and its Chromium (`NODE_PATH`, default
/opt/node-tools/node_modules). PostgreSQL: the password comes from PGPASSWORD.
"""

import argparse
import datetime
import importlib.util
import json
import os
import subprocess
import sys
import tempfile
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(HERE)))
sys.path.insert(0, HERE)
import setup  # noqa: E402

GROUPS = ["SCN-601", "SCN-602", "SCN-603", "SCN-604", "SCN-605", "SCN-606", "SCN-607", "SCN-608", "VER-SCN-3510 step 2"]


def browser(script, info, work, a, name):
    """Run a scenario script against a Server; its report."""
    info_file, out = os.path.join(work, name + "-info.json"), os.path.join(work, name + "-out.json")
    with open(info_file, "w", encoding="utf-8") as fh:
        json.dump(info, fh, indent=1)
    env = dict(os.environ, NODE_PATH=os.environ.get("NODE_PATH", "/opt/node-tools/node_modules"))
    cmd = ["node", os.path.join(HERE, script), info_file, out] + ([a.shots] if a.shots else [])
    r = subprocess.run(cmd, env=env, cwd=HERE, timeout=3600)
    if not os.path.exists(out):
        return {"checks": [{"scenario": name, "check": "%s runs" % script, "ok": False,
                            "detail": "exit code %s without a report" % r.returncode}], "problems": []}
    with open(out, encoding="utf-8") as fh:
        return json.load(fh)


def server_a(a, work):
    b = argparse.Namespace(**vars(a))
    b.work, b.date, b.grant = os.path.join(work, "a"), "2027-01-01", False
    node, info = setup.start(b)
    try:
        return browser("scn_601_607.mjs", info, work, a, "scn-601-607")
    finally:
        node.stop()


def server_b(a, work):
    """The VAE of SCN-608: the sample year through the API up to the upgrade to 2.0."""
    spec = importlib.util.spec_from_file_location("leave_demo", os.path.join(ROOT, "buks", "leave", "demo", "run.py"))
    demo_mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(demo_mod)
    b = argparse.Namespace(**vars(a))
    b.work, b.access = os.path.join(work, "b"), "policy"
    os.makedirs(b.work, exist_ok=True)
    demo_mod.build(b)
    b.binary_args = ["--web", os.path.abspath(a.web)]
    node = setup.start_node(b, b.work)
    try:
        demo = demo_mod.Demo(node, a.backend)
        quiet = open(os.path.join(b.work, "prepare.log"), "w", encoding="utf-8")
        shown, sys.stdout = sys.stdout, quiet            # the checks of the replay go to the log
        try:
            in_flight = replay(demo_mod, demo)
        finally:
            sys.stdout = shown
            quiet.close()
        failed = [c for c in demo_mod.CHECKS if not c["ok"]]
        info = {
            "url": node.base + "/app/", "base": node.base, "tenant": node.tenant, "vae": "acme", "backend": a.backend,
            "date": demo_mod.V20_ON, "buk": demo.buk, "admin": {"username": demo_mod.sp.ADMIN[0], "password": demo_mod.sp.ADMIN[1]},
            "prepared": {"checks": len(demo_mod.CHECKS), "failed": len(failed), "first_failures": failed[:3],
                         "api_calls": demo.calls, "taken_over": demo.counts["taken_over"]},
            "employees": [{"id": e["id"], "name": e["name"], "username": e["id"].lower(),
                           "password": demo_mod.EMPLOYEE_PASSWORD, "principal": demo.did[e["id"]],
                           "object_id": demo.emp_oid[e["id"]]} for e in demo.org["employees"]],
            "requests": {i: {k: s.get(k) for k in ("slug", "object_id", "version", "employee", "submitted")}
                         for i, s in demo.requests.items() if s.get("object_id")},
            "in_flight": in_flight,
        }
        return browser("scn_608.mjs", info, work, a, "scn-608")
    finally:
        node.stop()


def replay(m, demo):
    """`Demo.year` up to the upgrade to 2.0; what the request in flight read before it."""
    demo.principals()
    demo.install()
    demo.organisation()
    events = {}
    for r in demo.src["requests"]:
        events.setdefault(r["submitted"], ([], []))[0].append(r)
        for x in r["actions"]:
            events.setdefault(x["date"], ([], []))[1].append((r, x))
    upgrade_on = next(v["effective"] for v in demo.src["package_versions"] if v["version"] == "1.1")
    day, last = datetime.date(m.YEAR, 1, 1), datetime.date.fromisoformat(m.V20_ON)
    while day <= last:
        if day.day > 1 or day.month > 1:
            demo.clock(m.instant(day))
        if day.isoformat() == upgrade_on:
            demo.upgrade()
        if day == last:
            # the request written under 1.1 that is assigned and not decided
            flight = None
            for i, s in demo.requests.items():
                if not s.get("object_id"):
                    continue
                st, r = demo.http("GET", "/api/v1/acme/LeaveRequest/" + s["slug"], token=demo.admin)
                item = r["items"][0] if st == 200 and r.get("items") else {}
                if item.get("state") == "pending":
                    flight = {"id": i, "slug": s["slug"], "object_id": s["object_id"],
                              "approver": item["body"].get("approver"), "due_on": item["body"].get("due_on")}
            demo.upgrade20()
            return flight
        subs, acts = events.get(day.isoformat(), ([], []))
        for r in subs:
            demo.submit(r, day)
        for r, x in acts:
            demo.act(r, x, day)
        day += m.DAY
    return None


def main():
    ap = argparse.ArgumentParser(description="SCN-601 … SCN-608 through the generated Web UI (VER-SCN-3510).")
    ap.add_argument("--backend", choices=["memory", "postgres"])
    ap.add_argument("--database", help='PostgreSQL connection string without a password')
    ap.add_argument("--web", default=os.path.join(ROOT, "clients", "web", "dist"))
    ap.add_argument("--binary")
    ap.add_argument("--forge")
    ap.add_argument("--work", help="working directory (default: a temporary directory)")
    ap.add_argument("--shots", help="directory of the screenshots (default: none)")
    ap.add_argument("--report", help="write the JSON report to this file")
    ap.add_argument("--only", choices=["a", "b"], help="run one of the two Servers only")
    a = ap.parse_args()
    a.backend = a.backend or ("postgres" if a.database else "memory")
    if a.backend == "postgres" and not a.database:
        ap.error("--backend postgres needs --database")
    if a.backend == "memory":
        a.database = None
    if a.shots:
        a.shots = os.path.abspath(a.shots)
    started = time.time()
    setup.build(a)
    work = a.work or tempfile.mkdtemp(prefix="leave-web-scn-")
    os.makedirs(work, exist_ok=True)
    parts = []
    if a.only != "b":
        print("== A: leave 2.0, SCN-601 … SCN-607 in the browser (%s)" % a.backend, flush=True)
        parts.append(server_a(a, work))
    if a.only != "a":
        print("== B: leave 1.0 → 1.1 → 2.0 with data, SCN-608 in the browser (%s)" % a.backend, flush=True)
        parts.append(server_b(a, work))
    checks = [c for p in parts for c in p["checks"]]
    problems = [x for p in parts for x in p.get("problems", [])]
    print("== %s" % a.backend)
    summary = {}
    for g in GROUPS:
        mine = [c for c in checks if c["scenario"] == g]
        if not mine:
            continue
        bad = [c for c in mine if not c["ok"]]
        summary[g] = {"checks": len(mine), "failed": len(bad), "result": "FAIL" if bad else "PASS"}
        print("%-20s %s  (%d checks%s)" % (g, summary[g]["result"], len(mine), ", %d failed" % len(bad) if bad else ""))
    other = [c for c in checks if c["scenario"] not in GROUPS]
    failed = [c for c in checks if not c["ok"]]
    ok = not failed and not other and bool(checks)
    report = {"suite": "leave-web", "scenario": "VER-SCN-3510", "backend": a.backend, "result": "pass" if ok else "fail",
              "seconds": round(time.time() - started, 1), "summary": summary, "passed": len(checks) - len(failed),
              "failed": len(failed), "views": [p.get("views") for p in parts], "problems": problems, "checks": checks}
    if a.report:
        with open(a.report, "w", encoding="utf-8") as fh:
            json.dump(report, fh, indent=1)
            fh.write("\n")
    print("%d checks, %d failed; %.0f s on %s" % (len(checks), len(failed), time.time() - started, a.backend))
    print("leave in the browser: %s" % ("PASS" if ok else "FAIL"), flush=True)
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())

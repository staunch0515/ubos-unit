#!/usr/bin/env python3
"""The operator's runner of the PH-4 acceptance on the production host (PH-4 step 5,
DEC-137; VER-SCN-4540 step 1, SCN-707): the upgrade of the PH-3 production deployment to
the PH-4 release, and what of SCN-707 is done on the host itself.

  release   the PH-4 release in place: the new binary by the one command of INSTALL.md
            section 11 (`ubos-server upgrade`: base backup, restore point, migrations,
            install, heads compared, start), then the web client of the release in the
            place of `server.web_root` (the earlier one is kept beside it as
            `<web_root>.previous`). `leave` is read before and after: its objects, its
            ledger, its balances, the open decisions, every inbox, what it shipped and its
            installation record are equal; what the new build serves differently is named.
            Timed: the whole step, the upgrade command, the time without service.
  point     a restore point with the head roots of every branch (SCN-707 step 1: before
            and after the installation of `rooms`): `point before-rooms`, `point after-rooms`
  drill     the restore drill with both Buks installed (SCN-707 postcondition 2): the
            drill of the PH-3 kit, and both Buks are still listed afterwards

The Buks themselves — `leave` 2.0 → 2.1, `rooms` 1.0, the people, the rooms — are the
administrator's steps in `admin_rooms.py`.

    sudo python3 verify/acceptance/ph4/run_upgrade.py --key $K release \\
        --binary ./ubos-server-<PH-4 version>-linux-x86_64/bin/ubos-server --web ./ubos-server-<PH-4 version>-linux-x86_64/web

Run as root (it reads `/etc/ubos`, replaces the binary and controls the service). The
runner of the PH-3 kit is imported, not copied: `Host`, `upgrade` and `drill` of
`verify/acceptance/ph3/run_host.py`. Reports: `verify/reports/ph4-5/host/`, signed.
`--simulated TEXT` marks a report as a dry run: not acceptance evidence.
"""

import argparse
import os
import shutil
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import kit4  # noqa: E402

kit = kit4.kit
run_host = kit4.ph3("run_host")       # verify/acceptance/ph3/run_host.py
admin_setup = kit4.ph3("admin_setup")
check = kit.check


def watch(h, a):
    """The comparison of leave, as the administrator and the people of the state directory."""
    who = kit.administrator(a)
    if not who:
        return None
    state = admin_setup.State(a.state)
    if not state.data.get("people"):
        raise SystemExit("%s holds no people of the PH-3 acceptance (--state)" % state.path)
    hr = None
    if getattr(a, "ask_hr_password", False):
        import getpass
        hr = getpass.getpass("password of the HR approver: ")
    return kit4.LeaveWatch(h.api, who, state.data["people"], hr)


def tree(path):
    """The files of a directory with their hashes."""
    out = {}
    for base, _, files in os.walk(path):
        for f in files:
            p = os.path.join(base, f)
            out[os.path.relpath(p, path)] = kit.sha256(p)
    return out


def buks(h):
    token = h.admin()
    if not token:
        return None
    st, r, _ = h.api.http("GET", "/api/v1/admin/buks", token=token)
    return sorted((b.get("name"), b.get("version")) for b in (r.get("buks", []) if st == 200 else []) if not b.get("genesis"))


# ---- release ---------------------------------------------------------------------------------

def web_client(h, a):
    """Put the web client of the release in the place of `server.web_root`."""
    root = h.cfg.get("server", {}).get("web_root")
    new = os.path.abspath(a.web)
    if not check("the configuration names server.web_root (%s) and the release holds a web client (%s/index.html)" % (root, a.web),
                 bool(root) and os.path.exists(os.path.join(new, "index.html")), (root, new)):
        return {"web_root": root}
    before, want = (tree(root) if os.path.isdir(root) else {}), tree(new)
    t0 = time.time()
    staged, previous = root + ".new", root + ".previous"
    for d in (staged, previous):
        shutil.rmtree(d, ignore_errors=True)
    shutil.copytree(new, staged)
    if os.path.isdir(root):
        st = os.stat(root)
        os.rename(root, previous)
        os.rename(staged, root)
        if kit.IS_ROOT:
            # the owner of the directory that was replaced (root by INSTALL.md section 2)
            for base, dirs, files in os.walk(root):
                for n in [base] + [os.path.join(base, f) for f in files]:
                    os.chown(n, st.st_uid, st.st_gid)
    else:
        os.rename(staged, root)
    seconds = round(time.time() - t0, 2)
    check("the web client of the release is installed at %s (%d files%s); the earlier one is kept as %s"
          % (root, len(want), "" if before != want else ", the same files as before", os.path.basename(previous)),
          tree(root) == want and (not before or os.path.isdir(previous)), sorted(set(tree(root)) ^ set(want))[:20])
    status, page, _ = h.api.http("GET", "/app/")
    index = open(os.path.join(new, "index.html"), encoding="utf-8").read()
    check("the node serves the new web client at /app/ without a restart (the page is the index.html of the release)",
          status == 200 and isinstance(page, str) and page.strip() == index.strip(), (status, str(page)[:300]))
    return {"web_root": root, "files": len(want), "same_as_before": before == want, "seconds": seconds,
            "index_sha256": want.get("index.html"), "previous": previous if before else None}


def release(h, a, out):
    w = watch(h, a)
    if not check("the administrator signs in: leave is read before and after the upgrade", w is not None,
                 "ACCEPT_ADMIN_PASSWORD, --admin-password-file or a terminal"):
        return kit4.report("5", "upgrade of the production deployment to the PH-4 release", ["EXIT-4-20"], h.started,
                           simulated=h.simulated, subcommand="release")
    t0 = time.time()
    before = w.snapshot()
    counts = w.counts(before)
    check("before: leave %s holds %d objects of its classes, %d ledger accounts, %d balances, %d open decisions; the inbox "
          "of %d people is read" % (before["version"], counts["objects"], counts["ledger_accounts"], counts["balances"],
                                    counts["pending_changes"], counts["inboxes"]), counts["objects"] >= 1, counts)
    t1 = time.time()
    rep = run_host.upgrade(h, out)                 # the checks of the PH-3 runner are recorded with those of this run
    up = rep.get("upgrade", {})
    binary_seconds = round(time.time() - t1, 2)
    check("the release is another build than the installed one (%s → %s)" % (up.get("from"), up.get("to")),
          up.get("same_build") is False, "the same build was applied again: pass --binary <the PH-4 build>")
    web = web_client(h, a) if a.web else None
    if not a.web:
        check("the web client of the release is installed", None, "no --web: the web client was not replaced")
    after = w.snapshot()
    diff = w.compare(before, after, kit4.DATA + kit4.PACKAGE)
    check("NOTHING of leave changed across the upgrade of the release: the %d objects of its classes (version hashes and "
          "states), the %d ledger accounts, the %d balances, the open decisions, the decisions in every inbox, its %d "
          "shipped policies, sheets, workflows, schedules and logic and its installation record are equal before and after"
          % (counts["objects"], counts["ledger_accounts"], counts["balances"], counts["shipped"]), not diff, diff)
    served = w.compare(before, after, kit4.SERVED)
    # not a pass condition: the new build may describe a class or an inbox item differently
    print("  note  what the new build serves %s" % ("as the earlier one did: the %d classes of leave in the generated user "
          "interface and the inbox of every person" % counts["classes"] if not served else
          "differently, by its own code: %s" % ", ".join("%s (%d)" % (k, len(v)) for k, v in sorted(served.items()))), flush=True)
    return kit4.report("5", "upgrade of the production deployment to the PH-4 release", ["EXIT-4-20"], h.started,
                       simulated=h.simulated, subcommand="release", scenario="SCN-707", requirements=["FR-OPS-034"],
                       deployment=run_host.common(h), upgrade=up, web_client=web,
                       timing={"whole_step_seconds": round(time.time() - t0, 2), "binary_upgrade_seconds": binary_seconds,
                               "upgrade_command_seconds": up.get("command_seconds"),
                               "web_client_seconds": (web or {}).get("seconds"),
                               "note": "the service is stopped inside the upgrade command only"},
                       leave={"version": after["version"], "equal": not diff, "counted": counts,
                              "sha256_before": w.digest(before, kit4.DATA + kit4.PACKAGE),
                              "sha256_after": w.digest(after, kit4.DATA + kit4.PACKAGE),
                              "served_differently_by_the_new_build": {k: sorted(v)[:40] for k, v in served.items()},
                              "inbox_not_read": after["inbox_not_read"]},
                       evidence=rep.get("evidence"))


# ---- point -----------------------------------------------------------------------------------

def point(h, a, out):
    name = "%s-%s" % (a.name, kit.stamp().lower())
    r = h.ubos("backup", "point", name, "--config", h.cfg_path)
    check("the restore point %s is made" % name, r.returncode == 0, r.stdout[-800:] + r.stderr[-800:])
    r = h.ubos("backup", "list", "--heads", "--config", h.cfg_path)
    points = {p.get("name"): p for p in kit.first_json(r.stdout).get("points", [])}
    heads = points.get(name, {}).get("heads")
    check("the head roots of %d branches are recorded at it" % len(heads or []), bool(heads), r.stdout[-800:] + r.stderr[-800:])
    earlier = sorted(n for n in points if n and n != name and n.rsplit("-", 1)[0] != a.name and points[n].get("heads"))
    moved = None
    if a.against:
        base = next((points[n] for n in sorted(points, reverse=True) if n and n.startswith(a.against + "-")), None)
        if check("the restore point %s-… exists" % a.against, base is not None, sorted(points)):
            was = base.get("heads") or []
            moved = [b for b in heads or [] if b not in was]
            check("against %s: %d branches, %d of them new or moved — the line the change set was merged into and the "
                  "loader line; no branch is gone" % (base.get("name"), len(heads or []), len(moved)),
                  heads and len(heads) >= len(was) and 1 <= len(moved) <= 2 + len(heads) - len(was), (was, heads))
    return kit4.report("5", "restore point %s with the head roots" % a.name, ["EXIT-4-20"], h.started, simulated=h.simulated,
                       subcommand="point", scenario="SCN-707", deployment=run_host.common(h), point=name, heads=heads,
                       against=a.against, new_or_moved=moved, earlier_points=earlier[-5:])


# ---- drill -----------------------------------------------------------------------------------

def drill(h, a, out):
    rep = run_host.drill(h, out)
    listed = buks(h)
    if listed is None:
        check("both Buks are listed after the drill", None, "no administrator credential")
    else:
        check("the serving node still lists both Buks after the drill (%s)" % listed,
              [n for n, _ in listed] == ["leave", "rooms"], listed)
    counted = [c for c in kit.CHECKS if c["ok"] is not None]
    rep.update({"title": "restore drill with leave and rooms installed", "scenario": "SCN-707", "buks": listed,
                "checks": list(kit.CHECKS), "checks_total": len(counted),
                "checks_passed": len([c for c in counted if c["ok"]]),
                "checks_not_run": len(kit.CHECKS) - len(counted), "pass": bool(counted) and all(c["ok"] for c in counted)})
    return kit4.relabel(rep, "5", ["EXIT-4-20"])


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--key", help="the runner key file that signs the reports (64 hexadecimal digits)")
    ap.add_argument("--out", default=os.path.join(kit4.REPORTS, "host"), help="the directory of the reports")
    ap.add_argument("--simulated", help="mark the report as a dry run and say what is simulated")
    ap.add_argument("--config", default="/etc/ubos/ubos.toml")
    ap.add_argument("--binary", default="/usr/local/bin/ubos-server", help="the installed binary")
    ap.add_argument("--url", help="the address of the Server (default: server.public_url)")
    ap.add_argument("--cafile", help="the certificate authority, when it is not in the store of the host")
    ap.add_argument("--service", default="ubos-server")
    ap.add_argument("--run-as", default="ubos", help="the service user (default ubos; '' runs as the caller)")
    ap.add_argument("--metrics-url", help="default: telemetry.metrics_listen")
    ap.add_argument("--admin-user")
    ap.add_argument("--admin-password-file")
    ap.add_argument("--no-admin", action="store_true", help=argparse.SUPPRESS)
    ap.add_argument("--systemctl-path", help="a directory put first on the PATH (the stand-in of the dry run)")
    ap.add_argument("--state", default="~/ubos-acceptance", help="the state directory of the PH-3 acceptance")
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("release")
    p.add_argument("--binary", dest="new_binary", required=True, help="the binary of the PH-4 release")
    p.add_argument("--web", help="the web client of the PH-4 release (the directory with index.html)")
    p.add_argument("--ask-hr-password", action="store_true", help="HR changed the initial password: ask for it")
    p = sub.add_parser("point")
    p.add_argument("name", help="before-rooms or after-rooms")
    p.add_argument("--against", help="compare the heads with those of this earlier point (after-rooms: before-rooms)")
    p = sub.add_parser("drill")
    p.add_argument("--work", help="where the drill puts its instance (default: under backup.dir)")
    a = ap.parse_args()
    started = time.time()
    if not kit.IS_ROOT and not a.simulated:
        sys.exit("run_upgrade.py %s: run as root (sudo): it reads %s and controls the service" % (a.cmd, a.config))
    os.makedirs(a.out, exist_ok=True)
    h = run_host.Host(a)
    h.started = started
    print("== %s on %s (%s)" % (a.cmd, kit.host_facts()["hostname"], h.url), flush=True)
    rep = {"release": release, "point": point, "drill": drill}[a.cmd](h, a, a.out)
    sys.exit(kit.finish(os.path.join(a.out, "%s-%s.json" % (a.cmd if a.cmd != "point" else "point-" + a.name, kit.stamp())),
                        rep, a.key))


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""The regression of the completed phases as one command (SUITE-REGRESSION, VER-INSP-9502,
EXIT-3-13; PH-3 part 8a, DEC-131 item 1).

    python3 verify/regression/run.py --database "host=127.0.0.1 user=U dbname=D"

It runs every suite of PH-0, PH-1 and PH-2 that can run on one machine — the programs
`ubos-*-suite`, the conformance runner, the scenario runners, the workspace tests, the
formal models at the CI bounds, the SDK and client checks — in memory and on PostgreSQL
where a suite has both, prints one row per suite and run (suite, verification items,
result, counts), and writes `report.json`, `report.md` and the output of every run to the
report directory. With `--phases 0,1,2,3` the suites of PH-3 that run on one machine are
added (the demonstration of `leave` 2.0, the browser scenarios, the operations runner),
and with `4` the suites of PH-4 that run on one machine (the `rooms` Buk and its
demonstration, one principal with roles of both Buks, both Buks on one production Server).
The regression of EXIT-4-11 — PH-1 … PH-3 on the PH-4 release — is `--phases 0,1,2,3`.

What cannot run here is not left out silently: the table NOT_RUNNABLE names each suite or
size with its reason (reference hardware, other platforms, hours of machine time, an
external party, PH-4 scope), and a suite whose tool is missing on this machine (Node.js,
Java, Chromium, the PostgreSQL server binaries) is reported as `not run` with that reason.
The exit status is 0 when every suite that ran passed; `--strict` also fails when a suite
that could run on a complete machine did not.

Usage:
  run.py [--database "host=… user=… dbname=…"] [--profile debug|release] [--phases 0,1,2]
         [--only ID[,ID…]] [--skip ID[,ID…]] [--out DIR] [--pg-bin DIR] [--chromium PATH]
         [--no-build] [--list] [--strict] [--timeout SECONDS] [--merge]
  run.py --recount DIR

  --database   the PostgreSQL database of the suites that take one (connection string
               without a password: PGPASSWORD or a trusted connection). The role must
               be able to create a database (the edge benchmark runs on one of its own).
               Without it the PostgreSQL runs are reported as not run.
  --profile    the build the suites run (default `debug`, built with
               CARGO_PROFILE_DEV_DEBUG=0 when that variable is not set; CI and the
               acceptance host use `release`). The sized programs — properties, simulation, L2 escape,
               durability, benchmark drivers — are built optimised in both, as in CI.
  --out        the report directory (default verify/reports/regression/<UTC time>).
  --list       print the suites and what cannot run, and stop.
  --merge      with --only and --out of a finished run: the suites named replace their
               rows in that report, the other rows stay; the report marks them.
  --recount    read the counts of the finished run in DIR again from its saved outputs
               and write its two reports again; nothing runs and no result changes.

Standard library only. Runs are sequential: `regen_all.sh` and the cargo builds must not
run at the same time (CLAUDE.md rule 7).
"""

import argparse
import datetime
import json
import os
import platform
import re
import shutil
import subprocess
import sys
import tempfile
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
MEM, PG, ANY = "memory", "postgres", "—"


# ---- counts: how the summary of a run is read from its output or its report ---------------
def last(pattern, flags=0):
    """The last match of `pattern` in the output (the whole match, or its first group)."""
    rx = re.compile(pattern, flags | re.M)

    def f(out, rep):
        m = None
        for m in rx.finditer(out):
            pass
        if not m:
            return None
        return (m.group(1) if m.groups() else m.group(0)).strip()
    return f


def every(pattern, sep="; "):
    """Every match of `pattern`, joined."""
    rx = re.compile(pattern, re.M)

    def f(out, rep):
        got = [(m.group(1) if m.groups() else m.group(0)).strip() for m in rx.finditer(out)]
        return sep.join(got) or None
    return f


def cargo_tests(out, rep):
    ok = failed = targets = bad = 0
    for m in re.finditer(r"^test result: (\w+)\. (\d+) passed; (\d+) failed; (\d+) ignored", out, re.M):
        targets += 1
        ok += int(m.group(2))
        failed += int(m.group(3))
        bad += m.group(1) != "ok"
    if not targets:
        return None
    return "%d passed, %d failed in %d test targets" % (ok, failed, targets)


def conform(out, rep):
    if isinstance(rep, dict) and isinstance(rep.get("results"), list):
        c = {}
        for r in rep["results"]:
            c[r.get("outcome")] = c.get(r.get("outcome"), 0) + 1
        return "%s pass, %s fail, %s not applicable" % (
            format(c.get("pass", 0), ","), c.get("fail", 0),
            sum(v for k, v in c.items() if k not in ("pass", "fail")))
    return last(r"^.*\bpass(?:ed)?\b.*$")(out, rep)


def tagged(out, rep):
    """`forge conform --tag`: the outcomes by profile, summed."""
    m = None
    for m in re.finditer(r"^conformance: (\d+) vectors, (\{.*\})\s*$", out, re.M):
        pass
    f = last(r"^failures: (\d+)")(out, rep)
    if not m or f is None:
        return None
    c = {}
    for outcomes in json.loads(m.group(2)).values():
        for k, v in outcomes.items():
            c[k] = c.get(k, 0) + v
    return "%d pass, %s fail (%d of %s vectors carry the tag)" % (
        c.get("pass", 0), f, sum(v for k, v in c.items() if k != "not_applicable"), format(int(m.group(1)), ","))


def checks(out, rep):
    """The reports of the Python runners: a list of checks, each with `ok`."""
    cs = rep.get("checks") if isinstance(rep, dict) else None
    if isinstance(cs, list) and cs and isinstance(cs[0], dict) and "ok" in cs[0]:
        return "%d of %d checks" % (sum(1 for c in cs if c["ok"]), len(cs))
    return None


def cases(out, rep):
    """The reports of the suite programs: `cases` or `results`, each with a pass mark."""
    if isinstance(rep, dict):
        if isinstance(rep.get("blocked"), int) and isinstance(rep.get("cases"), int):
            return "%d of %d cases blocked" % (rep["blocked"], rep["cases"])
        if isinstance(rep.get("violations"), list) and isinstance(rep.get("seeds"), dict):
            return "%d violations in the seeds %s" % (len(rep["violations"]), "…".join(
                str(rep["seeds"][k]) for k in ("from", "to") if k in rep["seeds"]) or json.dumps(rep["seeds"]))
        rs = rep.get("results")
        if isinstance(rs, list) and rs and isinstance(rs[0], dict) and isinstance(rs[0].get("failures"), list):
            sizes = sorted({r.get("cases") for r in rs if isinstance(r.get("cases"), int)})
            return "%d of %d properties without a failure (%s cases each)" % (
                sum(1 for r in rs if not r["failures"]), len(rs), "–".join(format(x, ",") for x in sizes[:1] + sizes[-1:][len(sizes) == 1:]))
        for key in ("cases", "results", "tests"):
            cs = rep.get(key)
            if isinstance(cs, list) and cs and isinstance(cs[0], dict):
                ok = [c for c in cs if c.get("ok") is True or c.get("pass") is True or c.get("passed") is True
                      or c.get("outcome") in ("pass", "passed") or c.get("result") in ("pass", "passed", "ok")
                      or c.get("status") in ("pass", "passed", "ok")]
                return "%d of %d %s" % (len(ok), len(cs), "cases" if key != "tests" else "tests")
    return None


def tidy(counts):
    """A count as the table shows it: without the roots a Forge line ends with, at most 240 characters."""
    return re.sub(r"; roots genesis .*$", "", counts or "")[:240]


def first_of(*fs):
    def f(out, rep):
        for g in fs:
            v = g(out, rep)
            if v:
                return v
        return None
    return f


TAIL = last(r"^(?!\s*$)(.+)$")           # the last line that is not empty
OF = last(r"\b\d[\d,]* of \d[\d,]*[^\n]*")  # "n of m …"


# ---- the suites ---------------------------------------------------------------------------
# A suite: id, phase, title, the suites of UBS-VER-04 it runs, the exit criteria and
# verification items it gives evidence for, what it needs, and its runs. A run: the backend
# and its steps; a step is an argument list or {"cmd": […], "cwd": …, "env": {…}, "report":
# name, "ok": pattern the output must hold}. Placeholders: {bin} (the build directory),
# {fast} (the optimised build of the sized programs), {db} (the connection string), {out}
# (the report directory), {tmp} (a scratch directory
# of the run), {pgbin}, {chromium}, {edge_db}.
def S(id, phase, title, suites, items, runs, needs=(), counts=None, note=""):
    return {"id": id, "phase": phase, "title": title, "suites": suites, "items": items, "runs": runs,
            "needs": list(needs), "counts": counts or first_of(checks, cases, OF, TAIL), "note": note}


def both(make):
    """The same steps in memory and on PostgreSQL."""
    return [(MEM, make(False)), (PG, make(True))]


def db(pg):
    return ["--database", "{db}"] if pg else []


def backend(pg):
    return ["--backend", "postgres", "--database", "{db}"] if pg else []


BENCH = ["{fast}/ubos-bench", "run", "--objects", "300", "--months", "4", "--seconds", "3", "--database", "{db}"]

SUITES = [
    # ---- gates of every change ------------------------------------------------------------
    S("gates", 0, "Format, lint, dependency graph, generated SDK registries", "—",
      "EXIT-1-11 (dependency graph), AR-031",
      [(ANY, [["cargo", "fmt", "--all", "--check"],
              ["cargo", "clippy", "--workspace", "--all-targets", "--locked", "--", "-D", "warnings"],
              ["python3", "docs/tools/check_deps.py"],
              ["python3", "crates/ubos-sdk/tools/gen_registry.py", "--check"]])],
      counts=lambda out, rep: "4 of 4 commands exit 0"),
    S("spec", 0, "Specification volume, BPA releases with coverage, finance requirements, leave sample",
      "SUITE-BPA-COVERAGE", "EXIT-0-01, EXIT-1-01, EXIT-1-14 (release part), VER-INSP-9006…9011",
      [(ANY, [{"cmd": ["bash", "docs/tools/regen_all.sh"], "ok": r"errors: 0"}])],
      counts=every(r"^(?:.*\berrors: \d+.*)$")),
    S("workspace-tests", 1, "Workspace tests (kernel, Server, Forge, SDK, verifier)",
      "SUITE-DVM-CONF, SUITE-NOD-PROTO, SUITE-NOD-AUTH (test targets)",
      "VER-CONF-84xx, VER-FAULT-2102, -2103, VER-CONF-7000; EXIT-1-15 (part)",
      [(MEM, [{"cmd": ["cargo", "test", "--workspace", "--locked", "{profile_flag}"], "env": {"UBOS_TEST_DATABASE": None}}]),
       (PG, [{"cmd": ["cargo", "test", "--workspace", "--locked", "{profile_flag}"], "env": {"UBOS_TEST_DATABASE": "{db}"}}])],
      counts=cargo_tests),
    # ---- PH-0, PH-1: the kernel ------------------------------------------------------------
    S("conformance", 1, "BPA 1.0 conformance: every vector in scope (the claim holds the PH-1 and PH-2 release candidates)",
      "SUITE-DVM-CONF, SUITE-BPA-COMPAT", "EXIT-1-02, EXIT-1-14, EXIT-2-20, EXIT-3-17; VER-CONF-8401, -8405, -8440",
      both(lambda pg: [{"cmd": ["{bin}/forge", "conform", "--vectors", "standard/vectors", "--standard", "1.0.0"]
                        + backend(pg) + ["--report", "{report}"], "report": "conformance"}]),
      counts=conform),
    S("prototype-vectors", 0, "BPA 0.1 vectors tagged prototype", "SUITE-DVM-CONF", "EXIT-0-03",
      both(lambda pg: [["{bin}/forge", "conform", "--vectors", "standard/vectors", "--tag", "prototype"] + backend(pg)]),
      counts=first_of(tagged, TAIL)),
    S("store", 1, "Storage suite", "SUITE-DVM-STORE", "EXIT-1-03, VER-CONF-8402",
      [(PG, [{"cmd": ["{bin}/ubos-store-suite", "--appends", "1000", "--database", "{db}", "--report", "{report}"],
              "report": "store-suite", "quiet": True}])]),
    S("properties", 1, "Property checks, 10,000 cases each (CI size)", "SUITE-DVM-PROP", "EXIT-1-04 (reduced size)",
      [(MEM, [{"cmd": ["{fast}/ubos-props", "--cases", "10000", "--report", "{report}"], "report": "props"}])]),
    S("simulation", 1, "Concurrency and crash simulation, 2,000 seeds (CI size)", "SUITE-DVM-SIM",
      "EXIT-1-05 (reduced size), VER-SIM-0001",
      [(MEM, [{"cmd": ["{fast}/ubos-sim", "--seeds", "2000", "--threads", "2", "--report", "{report}"], "report": "sim"}])]),
    S("fault", 1, "Durability under SIGKILL, 40 events (CI size)", "SUITE-DVM-FAULT", "EXIT-1-06 (reduced size), VER-FAULT-0001",
      [(PG, [{"cmd": ["{fast}/ubos-fault", "--database", "{db}", "--events", "40", "--workers", "3", "--verify-every", "10",
                      "--report", "{report}"], "report": "fault"}])]),
    S("models", 1, "Formal models at the CI bounds: commit_cas, merge, timeline, group_commit, approval, saga (with liveness)",
      "SUITE-DVM-FORM, SUITE-BPA-MODELS", "EXIT-0-02, EXIT-1-07, EXIT-2-02; VER-FORM-0001…0004, -0100, -0101",
      [(ANY, [["sh", "verify/models/check.sh", "ci"]])], needs=["java"],
      counts=lambda out, rep: "%d of %d models, no error" % (len(re.findall(r"^   ok$", out, re.M)),
                                                             len(re.findall(r"^== ", out, re.M)))),
    S("replay", 1, "Replay corpus on this platform", "SUITE-DVM-REPLAY", "EXIT-1-08 (one platform of three), VER-CONF-8500",
      [(MEM, [{"cmd": ["{bin}/ubos-replay", "check", "--expected", "verify/replay/expected.json", "--report", "{report}"],
               "report": "replay"}])]),
    S("l2-escape", 1, "L2 escape suite", "SUITE-DVM-SEC", "EXIT-1-10, VER-SEC-0100",
      [(MEM, [{"cmd": ["{fast}/ubos-l2-suite", "--cases", "verify/sandbox/l2-escape-cases.json", "--report", "{report}"],
               "report": "l2-suite"}])]),
    S("roundtrip", 1, "Export and import round trip with the independent verifier", "SUITE-DVM-XIMPL",
      "EXIT-1-12, VER-CONF-8403",
      [(PG, [{"cmd": ["{bin}/ubos-roundtrip", "--database", "{db}", "--vaes", "2", "--objects", "60", "--entries", "60",
                      "--months", "2", "--verifier", "{bin}/ubos-verify", "--report", "{report}"], "report": "roundtrip"}])]),
    S("bench-drivers", 1, "Benchmark drivers on a small data set (no target is measured)", "SUITE-DVM-BENCH (drivers)",
      "VER-BENCH-0001, -0100 (drivers only)",
      [(PG, [["{fast}/ubos-bench", "check", "--objects", "300", "--months", "4", "--database", "{db}"]]
        + [BENCH + ["--what", w, "--rate", "50", "--workers", "2"] for w in ("read", "commit", "diff", "branch", "asof")]
        + [BENCH + ["--what", "merge", "--rate", "2"],
           BENCH + ["--what", "read", "--rate", "50", "--workers", "2", "--background", "10"]])],
      counts=lambda out, rep: "8 of 8 driver runs exit 0"),
    # ---- PH-1: Forge and the scenarios -----------------------------------------------------
    S("forge-skeleton", 1, "forge init, check, types and test on the skeleton; forge check of the scenario and SDK fixtures",
      "SUITE-FRG-CLI, SUITE-FRG-CHECK", "DSN-FRG-002, -101, -102, -201…204",
      [(MEM, [["{bin}/forge", "init", "{tmp}/skeleton", "--name", "skeleton"],
              ["{bin}/forge", "check", "{tmp}/skeleton", "--json"],
              ["{bin}/forge", "types", "{tmp}/skeleton", "--json"],
              {"cmd": ["{bin}/forge", "test", "{tmp}/skeleton", "--report", "{report}"], "report": "forge-skeleton"},
              ["{bin}/forge", "check", "verify/scenarios"],
              ["{bin}/forge", "check", "verify/sdk/fixture"]])],
      counts=first_of(last(r"^.*\b\d+ (?:of \d+ )?(?:tests?|passed)\b.*$"), TAIL)),
    S("scenarios", 1, "Gate-1a scenarios and the privacy tests in process", "SUITE-PH1-SCN",
      "EXIT-1-13, VER-SCN-1000",
      both(lambda pg: [{"cmd": ["{bin}/forge", "test", "verify/scenarios"] + backend(pg) + ["--report", "{report}"],
                        "report": "scenarios"}]),
      counts=first_of(last(r"^.*\b\d+ (?:of \d+ )?(?:tests?|passed)\b.*$"), TAIL)),
    S("scenarios-ubtp", 1, "The PH-1 scenarios over UBTP on a dev-preset Server, WebSocket and HTTP", "SUITE-PH1-SCN",
      "EXIT-1-19, VER-SCN-1100",
      [("postgres, " + b, [{"cmd": ["{bin}/forge", "test", "verify/scenarios", "--backend", "ubtp", "--server",
                                    "{bin}/ubos-server", "--database", "{db}", "--binding", b, "--report", "{report}"],
                            "report": "scenarios-ubtp-" + b}]) for b in ("ws", "http")],
      counts=first_of(last(r"^.*\b\d+ (?:of \d+ )?(?:tests?|passed)\b.*$"), TAIL)),
    S("scn-server", 1, "Operator scenarios SCN-001 and SCN-017 on an installed Server", "SUITE-PH1-SCN, SUITE-NOD-OPS",
      "EXIT-1-19",
      [("postgres (own cluster)", [{"cmd": ["python3", "verify/scenarios/server/scn_server.py", "--binary",
                                            "{bin}/ubos-server", "--pg-bin", "{pgbin}", "--report", "{report}"],
                                    "report": "scn-server"}])], needs=["pgbin"]),
    S("scn-packages", 2, "Package routes and the test clock of a dev-preset Server", "SUITE-NOD-PROTO (package routes)",
      "VER-CONF-8427, -8428, -8431",
      both(lambda pg: [{"cmd": ["python3", "verify/scenarios/server/scn_packages.py", "--binary", "{bin}/ubos-server",
                                "--forge", "{bin}/forge"] + db(pg) + ["--report", "{report}"], "report": "scn-packages"}])),
    # ---- PH-1: the Server ------------------------------------------------------------------
    S("node-host", 1, "Host services of the node", "SUITE-NOD-HOST", "DEC-060",
      [(PG, [{"cmd": ["{bin}/ubos-node-suite", "--database", "{db}", "--report", "{report}"], "report": "node-suite"}])]),
    S("genesis", 1, "Embedded genesis Buks verify", "SUITE-NOD-HOST", "DSN-NOD-420",
      [(MEM, [["{bin}/ubos-server", "genesis-verify"]])],
      counts=lambda out, rep: "%d of %d genesis Buks verify" % (len(re.findall(r"^ok ", out, re.M)),
                                                               len(re.findall(r"^(?:ok|FAIL|fail)\b", out, re.M)))),
    S("events", 1, "Events: outbox release, deliveries, replay, crash recovery", "SUITE-NOD-EVENTS", "DEC-076",
      [(PG, [{"cmd": ["{bin}/ubos-events-suite", "--suite", "events", "--database", "{db}", "--report", "{report}"],
              "report": "events-suite"}])]),
    S("jobs", 1, "Jobs: leases with fencing, schedules, timers, dead letters", "SUITE-NOD-JOBS", "DEC-076",
      [(PG, [{"cmd": ["{bin}/ubos-events-suite", "--suite", "jobs", "--database", "{db}", "--report", "{report}"],
              "report": "jobs-suite"}])]),
    S("auth", 1, "Authentication, sessions, revocation", "SUITE-NOD-AUTH", "EXIT-1-15 (identity), VER-CONF-7000",
      both(lambda pg: [{"cmd": ["{bin}/ubos-auth-suite"] + db(pg) + ["--report", "{report}"], "report": "auth-suite"}])),
    S("proto", 1, "UBTP conformance on every binding, version skew, REST equivalence", "SUITE-NOD-PROTO",
      "EXIT-1-15, VER-CONF-7000",
      [(MEM, [{"cmd": ["{bin}/ubos-proto-suite", "--report", "{report}"], "report": "proto-suite"}])]),
    S("isolation", 1, "Tenant isolation through every interface", "SUITE-NOD-ISO", "EXIT-1-16, VER-SEC-2000",
      [(PG, [{"cmd": ["{bin}/ubos-iso-suite", "--database", "{db}", "--report", "{report}"], "report": "iso-suite"}])]),
    S("hygiene", 1, "Secret hygiene and security-event coverage on an installed Server", "SUITE-NOD-ISO (hygiene)",
      "EXIT-1-16, VER-SEC-2001",
      [("postgres (own cluster)", [{"cmd": ["python3", "crates/ubos-node/ops/hygiene_suite.py", "--binary",
                                            "{bin}/ubos-server", "--pg-bin", "{pgbin}", "--report", "{report}"],
                                    "report": "hygiene-suite"}])], needs=["pgbin"]),
    S("ops", 1, "Operations: install, invalid configurations, bootstrap, backups, 10 PITR points, bundle, upgrade (from the binary)",
      "SUITE-NOD-OPS", "EXIT-1-18 (workstation), VER-FAULT-2000",
      [("postgres (own cluster)", [{"cmd": ["python3", "crates/ubos-node/ops/ops_suite.py", "--binary", "{bin}/ubos-server",
                                            "--pg-bin", "{pgbin}", "--report", "{report}"], "report": "ops-suite"}])],
      needs=["pgbin"]),
    S("edge-bench", 1, "Edge benchmark driver, quick mode (no target is measured)", "SUITE-NOD-BENCH (driver)",
      "VER-BENCH-2000 (driver only)",
      [(PG, [{"cmd": ["{bin}/ubos-edge-bench", "--database", "{edge_db}", "--quick", "--report", "{report}"],
              "report": "edge-bench", "quiet": True}])], needs=["edge_db"],
      counts=lambda out, rep: "driver ran"),
    S("ledger", 2, "Ledger routes of the Server", "SUITE-NOD-PROTO (ledger routes)", "PH-2 step 3e, DEC-098",
      both(lambda pg: [{"cmd": ["{bin}/ubos-ledger-suite"] + db(pg) + ["--report", "{report}"], "report": "ledger-suite"}])),
    # ---- PH-1: SDKs and clients ------------------------------------------------------------
    S("sdk-ts", 1, "TypeScript SDK: type check, lint, build, browser core size", "SUITE-SDK-TYPES, SUITE-SDK-SIZE",
      "DSN-SDK-017",
      [(ANY, [{"cmd": ["npm", "ci", "--no-audit", "--no-fund"], "cwd": "packages/sdk-ts", "quiet": True},
              {"cmd": ["npm", "run", "check"], "cwd": "packages/sdk-ts"}])], needs=["node"],
      counts=first_of(last(r"^.*\bgzip.*$", re.I), TAIL)),
    S("sdk", 1, "SDK suites, Rust and TypeScript, over HTTP and WebSocket", "SUITE-SDK-PROTO, SUITE-SDK-NET, SUITE-SDK-TYPES",
      "EXIT-1-15",
      [(PG, [{"cmd": ["npm", "ci", "--no-audit", "--no-fund"], "cwd": "packages/sdk-ts", "quiet": True},
             {"cmd": ["npm", "run", "examples"], "cwd": "packages/sdk-ts", "quiet": True},
             {"cmd": ["python3", "verify/sdk/sdk_suite.py", "--server", "{bin}/ubos-server", "--forge", "{bin}/forge",
                      "--rust", "{bin}/examples/suite", "--ts", "packages/sdk-ts/build/suite/suite.js",
                      "--database", "{db}", "--report", "{report}"], "report": "sdk-suite"}])], needs=["node"],
      counts=lambda out, rep: "; ".join(dict.fromkeys("%s %s" % (m.group(1), m.group(2)) for m in re.finditer(
          r'^\s*"(SUITE-[A-Z-]+)": "(\d+ of \d+)"', out, re.M))) + (last(r"^failed: \d+")(out, rep) and "; " + last(r"^failed: \d+")(out, rep) or "")),
    S("eng-ui", 1, "Engineering UI: checks and the walk-through in Chromium over both bindings", "SUITE-WSP-E2E (engineering UI)",
      "PH-1b acceptance UI",
      [(MEM, [{"cmd": ["npm", "ci", "--no-audit", "--no-fund"], "cwd": "packages/sdk-ts", "quiet": True},
              {"cmd": ["npm", "ci", "--no-audit", "--no-fund"], "cwd": "packages/eng-ui", "quiet": True},
              {"cmd": ["npm", "run", "check"], "cwd": "packages/eng-ui", "quiet": True}]
        + [{"cmd": ["node", "test/e2e.mjs", "--forge", "{bin}/forge", "--server", "{bin}/ubos-server", "--binding", b,
                    "--chromium", "{chromium}"], "cwd": "packages/eng-ui"} for b in ("ws", "http")])],
      needs=["node", "chromium"], counts=every(r"^\d+ ok, \d+ failed$", sep=" and ")),
    S("dev-loop", 1, "forge dev loop on PostgreSQL: install, two script edits, a model change", "SUITE-FRG-DX (driver)",
      "DSN-FRG-501",
      [(PG, [["python3", "verify/tools/dev_loop.py", "--forge", "{bin}/forge", "--server", "{bin}/ubos-server",
              "--database", "{db}", "--edits", "2", "--target-ms", "60000"]])],
      counts=lambda out, rep: "; ".join(m.group(0).strip().rstrip(",").replace('"', "") for m in re.finditer(
          r'^\s*"(?:install_s|edit_rebuild_p\d+_s|model_change_rebuild_s|met)": [^\n]+', out, re.M)) or TAIL(out, rep)),
    # ---- PH-2: the leave Buk ---------------------------------------------------------------
    S("leave-build", 2, "The leave Buk built, tested, packed, signed and verified by Forge: 1.0, 1.1, 2.0 and the upgrades",
      "SUITE-PH2-LEAVE, SUITE-PH3-LEAVE", "EXIT-2-21, EXIT-3-19; VER-SCN-2300, VER-SCN-3500 step 1",
      [(MEM, [{"cmd": ["bash", "buks/leave/build.sh"], "env": {"FORGE": "{bin}/forge"}}])]),
    S("leave-demo", 2, "The demonstration of the leave Buk: the year 2027 through the Server API against the expected results (1.0 → 1.1 → 2.0)",
      "SUITE-PH2-LEAVE, SUITE-PH3-LEAVE", "EXIT-2-21, EXIT-3-19; VER-SCN-2300, VER-SCN-3500 step 2; SCN-601…608",
      both(lambda pg: [{"cmd": ["python3", "buks/leave/demo/run.py", "--binary", "{bin}/ubos-server", "--forge",
                                "{bin}/forge"] + backend(pg) + ["--report", "{report}"], "report": "leave-demo"}]),
      counts=first_of(last(r"^\d+ checks, .*$"), TAIL)),
    S("purity", 2, "Scan of crates/ for names of the leave Buk", "SUITE-PH2-LEAVE (inspection)",
      "MET-BIZ-005, VER-INSP-0002, VER-SCN-3500 step 4",
      [(ANY, [["python3", "verify/tools/purity_scan.py", "--out", "{out}/runs/purity-scan.md"]])],
      counts=last(r"^purity scan: .*$")),
    # ---- PH-3 (with --phases …,3) ----------------------------------------------------------
    S("web-client", 3, "Web client: type check, lint, build", "SUITE-WSP-E2E (build)", "EXIT-3-20 (build)",
      [(ANY, [{"cmd": ["npm", "ci", "--no-audit", "--no-fund"], "cwd": "clients/web", "quiet": True},
              {"cmd": ["npm", "run", "check"], "cwd": "clients/web"}])], needs=["node"],
      counts=lambda out, rep: "type check, lint and build exit 0"),
    S("web-scenarios", 3, "The leave scenarios SCN-601 … SCN-608 through the generated Web UI in a browser",
      "SUITE-WSP-E2E", "EXIT-3-20, VER-SCN-3510",
      both(lambda pg: [{"cmd": ["python3", "verify/scenarios/web/run.py", "--binary", "{bin}/ubos-server", "--forge",
                                "{bin}/forge"] + backend(pg) + ["--report", "{report}"], "report": "web-scenarios"}]),
      needs=["node", "playwright", "webdist"], counts=first_of(checks, last(r"^.*\b\d+ of \d+\b.*$"), TAIL)),
    S("ops-production", 3, "Single-node production deployment: installation by the guide, TLS, restore drill, in-place upgrade, a failing upgrade step, monitoring",
      "SUITE-NOD-OPS", "EXIT-3-21 (container), VER-SCN-3520, VER-FAULT-2110, VER-INSP-2600",
      [("postgres (own cluster)", [{"cmd": ["python3", "verify/ops/ph3-6/run.py", "--pg-bin", "{pgbin}",
                                            "--report", "{report}"], "report": "ops-production",
                                    "env": {"CARGO_PROFILE_DEV_DEBUG": "0"}}])],
      needs=["pgbin", "node", "webdist"]),
    # ---- PH-4 (with --phases …,4): the second Buk and the two Buks on one Server -------------
    # Not part of the PH-1 … PH-3 regression of EXIT-4-11; they join it for every release
    # after PH-4 (UBS-PH-4 §7.6: a kernel change passes the scenarios of both Buks).
    S("rooms-build", 4, "The rooms Buk built, tested, packed, signed and verified by Forge", "SUITE-PH4-PACKAGES",
      "EXIT-4-18; VER-SCN-4510 step 1",
      [(MEM, [{"cmd": ["bash", "buks/rooms/build.sh"], "env": {"FORGE": "{bin}/forge"}}])]),
    S("rooms-demo", 4, "The demonstration of the rooms Buk: the sample week through the Server API against the expected outcomes",
      "SUITE-PH4-PACKAGES", "EXIT-4-18; VER-SCN-4510; SCN-701…706",
      both(lambda pg: [{"cmd": ["python3", "buks/rooms/demo/run.py", "--binary", "{bin}/ubos-server", "--forge", "{bin}/forge",
                                # until BPA 1.0.1 a decision ended on the kernel route is ended by the ports (part 3e)
                                "--port-ends"] + backend(pg) + ["--report", "{report}"], "report": "rooms-demo"}]),
      counts=first_of(last(r"^\d+ checks, .*$"), TAIL)),
    S("several-roles", 4, "One principal with roles of both Buks on one Server (DEC-140)", "SUITE-PH4-PACKAGES",
      "VER-SCN-4530 (roles); SCN-707 step 3",
      both(lambda pg: [{"cmd": ["python3", "verify/scenarios/server/several_roles.py", "--binary", "{bin}/ubos-server",
                                "--forge", "{bin}/forge"] + db(pg) + ["--report", "{report}"], "report": "several-roles"}]),
      counts=first_of(last(r"^\d+ checks, .*$"), TAIL)),
    S("ops-two-buks", 4, "leave and rooms on one production Server: installation beside leave, the security table across the Buks, both in use, browser, restore drill, both demonstrations",
      "SUITE-NOD-OPS", "EXIT-4-19 (container), VER-SCN-4530, VER-SCN-4520 step 3; SCN-707; MET-OPS-024, MET-BIZ-008",
      [("postgres (own cluster)", [{"cmd": ["python3", "verify/ops/ph4-4/run.py", "--binary", "{bin}/ubos-server", "--forge",
                                            "{bin}/forge", "--pg-bin", "{pgbin}", "--report", "{report}"],
                                    "report": "ops-two-buks", "env": {"CARGO_PROFILE_DEV_DEBUG": "0"}}])],
      needs=["pgbin", "node", "playwright", "webdist"]),
]

# What this command does not run, wherever it runs: the reason is the suite's, not the machine's.
NOT_RUNNABLE = [
    ("SUITE-DVM-BENCH, SUITE-NOD-BENCH: the benchmark targets", "EXIT-1-09, EXIT-1-17; MET-PERF-010…017",
     "reference hardware", "the targets are stated for ENV-REF-SERVER and ENV-REF-SMALL; the drivers run here on a small "
     "data set, no target is measured. Results of record: `verify/reports/exit-1-09/`, `exit-1-17/`, `ph3-7c/`, `ph3-7e/`"),
    ("SUITE-DVM-PROP, SUITE-DVM-SIM, SUITE-DVM-FAULT at the size of the criteria", "EXIT-1-04, EXIT-1-05, EXIT-1-06",
     "hours of machine time", "1,000,000 cases, 1,000,000 seeds with 30 clean nights and 10,000 crashes; the CI sizes run "
     "here. Results of record: `verify/reports/exit-1-04/` … `exit-1-06/` and the nightly workflow"),
    ("SUITE-DVM-FORM at the bounds of the verification items (`check.sh full`)", "EXIT-0-02, EXIT-1-07, EXIT-2-02",
     "hours of machine time", "the CI bounds run here; the outputs of the full bounds are in `verify/models/reports/`"),
    ("SUITE-DVM-REPLAY on the two other platforms", "EXIT-1-08",
     "other platforms", "Linux ARM64 and macOS runners (nightly workflow); this machine checks its own platform"),
    ("Coverage and mutation score of the kernel crates", "EXIT-1-11",
     "hours of machine time and tools", "`cargo-llvm-cov` and `cargo-mutants` with 32 weekly shards (`verify/tools/coverage.sh`, "
     "`mutants.sh`, nightly workflow). Result of record: `verify/reports/exit-1-11/`"),
    ("SUITE-NOD-OPS from the packaged archive, the container image, the Compose file and the Helm chart", "EXIT-1-18",
     "packaging toolchain", "the musl target, Docker and Helm (workflow `package.yml`); the same checks run here from the binary"),
    ("SUITE-NOD-OPS on ENV-REF-SMALL and on the real production host", "EXIT-1-18, EXIT-3-21",
     "external hardware", "the installation on a fresh host, a real certificate with a third-party scan and the loaded "
     "monitoring stack are PH-3 parts 8b … 8d on the owner's host (DEC-131)"),
    ("SUITE-PH3-LEAVE: the acceptance by people in the browser", "EXIT-3-22, VER-SCN-3530",
     "people and the real host", "PH-3 part 8c (DEC-131)"),
    ("SUITE-PH4-PACKAGES: the acceptance by people in the browser, on the upgraded production host", "EXIT-4-20, VER-SCN-4540",
     "people and the real host", "PH-4 step 5 (DEC-137): `verify/acceptance/ph4/`"),
    ("SUITE-NOD-PEN, external review, usability studies, accessibility audit", "EXIT-2-08, -10, -11",
     "external party, PH-4 scope", "deferred to PH-4 by DEC-116"),
    ("SUITE-PH2-FINANCE, SUITE-PH3-PILOT, SUITE-DVM-SEC L3, SUITE-NOD-FILES (scan, WORM), SUITE-NOD-SYNC, SUITE-SDK-SKEW, "
     "SUITE-FRG-REPRO across platforms, SUITE-FRG-RESOLVE, the suites of CTL, WSP (full Workspace), STU, AGT, EXC, FED, NTY, BRG",
     "PH-4 and PH-5 exit criteria", "PH-4 or PH-5 scope", "not built in PH-1 … PH-3 (DEC-108, DEC-116); SUITE-PH2-FUND and "
     "SUITE-PH2-CONTRACTS are deferred (DEC-022)"),
]


# ---- running ------------------------------------------------------------------------------
def fill(x, ctx):
    return x.format(**ctx) if isinstance(x, str) else x


def plain(text, ctx):
    """Output without the paths of this machine: the repository root and the scratch directory."""
    for path, name in ((ctx.get("tmp"), "<tmp>"), (ROOT + os.sep, ""), (ROOT, ".")):
        if path:
            text = text.replace(path, name)
    return text


def plain_report(path):
    """A JSON report of a suite without the paths of this machine; a signed report stays as it is."""
    try:
        text = open(path, encoding="utf-8").read()
    except (OSError, ValueError):
        return
    if ROOT in text and '"signature"' not in text and '"sig"' not in text:
        with open(path, "w", encoding="utf-8") as fh:
            fh.write(plain(text, {}))


def run_step(step, ctx, env, log, timeout):
    if isinstance(step, list):
        step = {"cmd": step}
    cmd = [c for c in (fill(c, ctx) for c in step["cmd"]) if c != ""]
    e = dict(env)
    for k, v in step.get("env", {}).items():
        if v is None:
            e.pop(k, None)
        else:
            e[k] = fill(v, ctx)
    cwd = os.path.join(ROOT, step.get("cwd", ""))
    log.write("\n$ %s%s\n" % (plain(" ".join(cmd), ctx), "   (in %s)" % step["cwd"] if step.get("cwd") else ""))
    log.flush()
    t = time.time()
    try:
        p = subprocess.run(cmd, cwd=cwd, env=e, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=timeout)
        out, rc = p.stdout.decode("utf-8", "replace"), p.returncode
    except subprocess.TimeoutExpired as x:
        out, rc = (x.stdout or b"").decode("utf-8", "replace") + "\n[timeout after %d s]\n" % timeout, 124
    except OSError as x:
        out, rc = "[cannot run: %s]\n" % x, 127
    out = plain(out, ctx)
    log.write(out)
    log.write("[exit %d, %.1f s]\n" % (rc, time.time() - t))
    ok = rc == 0 and (not step.get("ok") or re.search(step["ok"], out) is not None)
    return ok, ("" if step.get("quiet") else out)


def which(name):
    return shutil.which(name)


def find_chromium(arg):
    for c in [arg, os.environ.get("CHROMIUM"), which("google-chrome"), which("chromium"), which("chromium-browser")]:
        if c and os.path.exists(c):
            return c
    return None


def find_pgbin(arg):
    cands = [arg] if arg else []
    cands += sorted((os.path.join("/usr/lib/postgresql", v, "bin") for v in os.listdir("/usr/lib/postgresql"))
                    if os.path.isdir("/usr/lib/postgresql") else [], reverse=True)
    p = which("initdb")
    if p:
        cands.append(os.path.dirname(p))
    for c in cands:
        if c and os.path.exists(os.path.join(c, "initdb")):
            return c
    return None


def psql(ctx, env, sql):
    exe = os.path.join(ctx["pgbin"], "psql") if ctx.get("pgbin") else which("psql")
    if not exe or not os.path.exists(exe):
        exe = which("psql")
    if not exe:
        return False
    return subprocess.run([exe, ctx["db"], "-q", "-c", sql], env=env, capture_output=True).returncode == 0


def git(*args):
    try:
        return subprocess.run(["git"] + list(args), cwd=ROOT, capture_output=True, text=True).stdout.strip()
    except OSError:
        return ""


def main():
    ap = argparse.ArgumentParser(description="The regression of the completed phases as one command.")
    ap.add_argument("--database")
    ap.add_argument("--profile", choices=["debug", "release"], default="debug")
    ap.add_argument("--phases", default="0,1,2")
    ap.add_argument("--only")
    ap.add_argument("--skip")
    ap.add_argument("--out")
    ap.add_argument("--pg-bin")
    ap.add_argument("--chromium")
    ap.add_argument("--no-build", action="store_true")
    ap.add_argument("--list", action="store_true")
    ap.add_argument("--strict", action="store_true")
    ap.add_argument("--timeout", type=int, default=7200, help="seconds per command")
    ap.add_argument("--recount", metavar="DIR")
    ap.add_argument("--merge", action="store_true")
    a = ap.parse_args()
    if a.recount:
        return recount(a.recount)

    phases = {int(p) for p in a.phases.split(",") if p.strip()}
    only = set(a.only.split(",")) if a.only else None
    skip = set(a.skip.split(",")) if a.skip else set()
    unknown = ((only or set()) | skip) - {s["id"] for s in SUITES}
    if unknown:
        ap.error("unknown suite: " + ", ".join(sorted(unknown)))
    chosen = [s for s in SUITES if (s["id"] in only if only else s["phase"] in phases) and s["id"] not in skip]

    if a.list:
        for s in SUITES:
            print("%-18s PH-%d  %-34s %s" % (s["id"], s["phase"], s["suites"][:34], s["title"]))
        print("\nnot run by this command:")
        for what, items, why, text in NOT_RUNNABLE:
            print("  %s (%s): %s" % (what, items, why))
        return 0

    stamp = datetime.datetime.now(datetime.timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    out = os.path.abspath(a.out or os.path.join(ROOT, "verify", "reports", "regression", stamp))
    os.makedirs(os.path.join(out, "runs"), exist_ok=True)
    os.makedirs(os.path.join(out, "logs"), exist_ok=True)
    env = dict(os.environ)
    env.setdefault("CARGO_PROFILE_DEV_DEBUG", "0")
    env.setdefault("NODE_PATH", "/opt/node-tools/node_modules")
    ctx = {"bin": os.path.join(ROOT, "target", a.profile), "fast": os.path.join(ROOT, "target", "release"), "db": a.database or "", "out": out, "root": ROOT,
           "pgbin": find_pgbin(a.pg_bin) or "", "chromium": find_chromium(a.chromium) or "", "edge_db": "",
           "profile_flag": "--release" if a.profile == "release" else ""}

    # what this machine has
    have = {"java": bool(which("java")), "node": bool(which("node") and which("npm")),
            "chromium": bool(ctx["chromium"]), "pgbin": bool(ctx["pgbin"]),
            "playwright": os.path.isdir(os.path.join(env["NODE_PATH"], "playwright"))
            or os.path.isdir(os.path.join(env["NODE_PATH"], "playwright-core")),
            "webdist": True, "edge_db": False}
    missing = {"java": "Java is not installed", "node": "Node.js with npm is not installed",
               "chromium": "no Chromium or Chrome (use --chromium)", "pgbin": "the PostgreSQL server binaries are not installed (use --pg-bin)",
               "playwright": "Playwright is not in NODE_PATH", "webdist": "clients/web/dist cannot be built without Node.js",
               "edge_db": "the role cannot create a database for the edge benchmark"}

    started = time.time()
    results = []
    prepare_log = os.path.join(out, "logs", "prepare.txt")
    with open(prepare_log, "w", encoding="utf-8") as log:
        if not a.no_build:
            print("building (%s) …" % a.profile, flush=True)
            cargo = ["cargo", "build", "--locked"] + (["--release"] if a.profile == "release" else [])
            for cmd in (cargo + ["--workspace", "--bins"], cargo + ["-p", "ubos-sdk", "--example", "suite"]):
                ok, _ = run_step(cmd, ctx, env, log, a.timeout)
                if not ok:
                    print("the build failed: see %s" % prepare_log)
                    return 2
            # the sized programs — properties, simulation, durability, L2 escape, benchmark drivers — are
            # built optimised whatever the profile, as CI runs them: their sizes are those of CI
            sized = sorted({os.path.basename(x) for s in chosen for _, steps in s["runs"] for st in steps
                            for x in (st if isinstance(st, list) else st["cmd"])
                            if isinstance(x, str) and x.startswith("{fast}/")})
            if sized and a.profile != "release":
                cmd = ["cargo", "build", "--release", "--locked", "-p", "ubos-dvm"] + [y for b in sized for y in ("--bin", b)]
                ok, _ = run_step(cmd, ctx, env, log, a.timeout)
                if not ok:
                    print("the build failed: see %s" % prepare_log)
                    return 2
        need_web = any("webdist" in s["needs"] for s in chosen)
        if need_web:
            if have["node"]:
                for cmd in (["npm", "ci", "--no-audit", "--no-fund"], ["npm", "run", "build"]):
                    ok, _ = run_step({"cmd": cmd, "cwd": "clients/web"}, ctx, env, log, a.timeout)
                    have["webdist"] = have["webdist"] and ok
                if not have["webdist"]:
                    missing["webdist"] = "clients/web did not build (logs/prepare.txt)"
            else:
                have["webdist"] = False
        if a.database and any("edge_db" in s["needs"] for s in chosen):
            m = re.search(r"dbname=(\S+)", a.database)
            if m:
                name = "%s_edge_%s" % (m.group(1), stamp.lower())
                if psql(ctx, env, 'CREATE DATABASE "%s"' % name):
                    ctx["edge_db"] = re.sub(r"dbname=\S+", "dbname=" + name, a.database)
                    have["edge_db"] = True

    head, dirty = git("rev-parse", "HEAD"), bool(git("status", "--porcelain", "--untracked-files=no"))
    before = None
    if a.merge and os.path.exists(os.path.join(out, "report.json")):
        before = json.load(open(os.path.join(out, "report.json"), encoding="utf-8"))

    def save(results, complete):
        """Write the two reports: after every suite, so that a run that is stopped leaves what it
        has (`complete` is false then), and at the end."""
        merged = []
        if before:
            # the suites of this call replace their rows in the report that was there; the other rows stay
            again = {e["id"]: e for e in results}
            for e in again.values():
                for r in e["runs"]:
                    r["again"] = True
            merged = sorted(set(again) | set(before.get("merged", [])))
            results = [again.pop(e["id"], e) for e in before["suites"]] + list(again.values())
        runs = [r for e in results for r in e["runs"]]
        n = {k: sum(1 for r in runs if r["result"] == k) for k in ("pass", "FAIL", "not run")}
        report = {
            "report": "regression", "item": "VER-INSP-9502", "exit": "EXIT-3-13", "complete": complete,
            "generated": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
            "commit": head, "dirty": dirty,
            "profile": a.profile, "phases": sorted(phases),
            "machine": {"system": platform.system(), "machine": platform.machine(), "cores": os.cpu_count(),
                        "python": platform.python_version()},
            "database": bool(a.database) or bool(before and before.get("database")),
            "seconds": round(time.time() - started + (before.get("seconds", 0) if before else 0), 1),
            "summary": {"suites": len(results), "runs": len(runs), "passed": n["pass"], "failed": n["FAIL"],
                        "not_run": n["not run"]},
            "merged": merged,
            "suites": results,
            "not_runnable": [{"what": w, "items": i, "reason": why, "detail": text} for w, i, why, text in NOT_RUNNABLE],
        }
        with open(os.path.join(out, "report.json"), "w", encoding="utf-8") as fh:
            json.dump(report, fh, indent=1, ensure_ascii=False)
            fh.write("\n")
        with open(os.path.join(out, "report.md"), "w", encoding="utf-8") as fh:
            fh.write(markdown(report))
        return report, n

    print("%-18s %-24s %-8s %s" % ("suite", "run", "result", "counts"), flush=True)
    try:
        for s in chosen:
            entry = {"id": s["id"], "phase": "PH-%d" % s["phase"], "title": s["title"], "suites": s["suites"],
                     "items": s["items"], "runs": []}
            lacking = [n for n in s["needs"] if not have[n]]
            for label, steps in s["runs"]:
                run = {"run": label, "result": None, "counts": None, "seconds": 0, "log": None, "report": None,
                       "commands": []}
                pg = label.startswith("postgres")
                if lacking:
                    run.update(result="not run", counts=missing[lacking[0]])
                elif pg and not a.database and "own cluster" not in label:
                    run.update(result="not run", counts="no --database")
                else:
                    tag = "%s-%s" % (s["id"], re.sub(r"[^a-z]+", "-", label.replace("—", "all")).strip("-"))
                    tmp = tempfile.mkdtemp(prefix="ubos-regression-")
                    c = dict(ctx, tmp=tmp)
                    reports = []
                    log_path = os.path.join(out, "logs", tag + ".txt")
                    text, ok, t = "", True, time.time()
                    with open(log_path, "w", encoding="utf-8") as log:
                        for step in steps:
                            st = {"cmd": step} if isinstance(step, list) else dict(step)
                            if st.get("report"):
                                rp = os.path.join(out, "runs", "%s-%s.json" % (
                                    st["report"], re.sub(r"[^a-z]+", "-", label.replace("—", "all")).strip("-")))
                                c["report"] = rp
                                reports.append(rp)
                            run["commands"].append(" ".join(
                                fill(x, dict(c, bin="target/" + a.profile, fast="target/release", out="<out>", tmp="<tmp>",
                                             report="<report>", db="<database>", edge_db="<database of the edge benchmark>"))
                                for x in st["cmd"]).strip())
                            good, o = run_step(st, c, env, log, a.timeout)
                            text += o
                            if not good:
                                ok = False
                                break
                    shutil.rmtree(tmp, ignore_errors=True)
                    rep = None
                    for rp in reports:
                        if os.path.exists(rp):
                            plain_report(rp)
                            try:
                                rep = json.load(open(rp, encoding="utf-8"))
                            except ValueError:
                                rep = None
                            run["report"] = os.path.relpath(rp, out)
                    try:
                        counts = s["counts"](text, rep)
                    except Exception as x:  # noqa: BLE001 — a count is information, never the result
                        counts = "(no count: %s)" % x
                    run.update(result="pass" if ok else "FAIL", counts=tidy(counts),
                               seconds=round(time.time() - t, 1), log=os.path.relpath(log_path, out))
                entry["runs"].append(run)
                print("%-18s %-24s %-8s %s" % (s["id"], label, run["result"], run["counts"] or ""), flush=True)
            results.append(entry)
            save(results, False)
    finally:
        if ctx["edge_db"]:
            psql(ctx, env, 'DROP DATABASE IF EXISTS "%s"' % re.search(r"dbname=(\S+)", ctx["edge_db"]).group(1))

    report, n = save(results, True)
    results = report["suites"]
    print("\n%d suites, %d runs: %d passed, %d failed, %d not run; %.0f s; report in %s" % (
        len(results), report["summary"]["runs"], n["pass"], n["FAIL"], n["not run"], time.time() - started,
        os.path.relpath(out, ROOT)))
    print("regression: %s" % ("FAIL" if n["FAIL"] or (a.strict and n["not run"]) else "PASS"))
    return 1 if n["FAIL"] or (a.strict and n["not run"]) else 0


def recount(out):
    """Read the counts of a finished run again from its saved outputs and write the two reports
    again; no suite runs and no result changes. The saved outputs lose the paths of the machine."""
    path = os.path.join(out, "report.json")
    report = json.load(open(path, encoding="utf-8"))
    by_id = {s["id"]: s for s in SUITES}
    for e in report["suites"]:
        for run in e["runs"]:
            if not run.get("log"):
                continue
            lp = os.path.join(out, run["log"])
            text = open(lp, encoding="utf-8", errors="replace").read()
            clean = re.sub(r"\S*/ubos-regression-\w+", "<tmp>", plain(text, {}))
            if clean != text:
                with open(lp, "w", encoding="utf-8") as fh:
                    fh.write(clean)
            run["commands"] = [re.sub(r"\S*/ubos-regression-\w+", "<tmp>", plain(c, {})) for c in run["commands"]]
            rep = None
            if run.get("report") and os.path.exists(os.path.join(out, run["report"])):
                plain_report(os.path.join(out, run["report"]))
                try:
                    rep = json.load(open(os.path.join(out, run["report"]), encoding="utf-8"))
                except ValueError:
                    rep = None
            body = "\n".join(x for x in clean.split("\n") if not x.startswith(("$ ", "[exit ")))
            try:
                counts = by_id[e["id"]]["counts"](body, rep)
            except Exception as x:  # noqa: BLE001 — a count is information, never the result
                counts = "(no count: %s)" % x
            run["counts"] = tidy(counts)
    with open(path, "w", encoding="utf-8") as fh:
        json.dump(report, fh, indent=1, ensure_ascii=False)
        fh.write("\n")
    with open(os.path.join(out, "report.md"), "w", encoding="utf-8") as fh:
        fh.write(markdown(report))
    print("counts read again for %d runs in %s" % (sum(len(e["runs"]) for e in report["suites"]), out))
    return 0


def markdown(r):
    s = r["summary"]
    L = ["# Regression of the completed phases (VER-INSP-9502, EXIT-3-13)", "",
         "> Written by `verify/regression/run.py`. Do not edit by hand; run the command again.", "",
         "- Commit `%s`%s; build profile `%s`; phases %s; %s %s, %s cores; PostgreSQL: %s." % (
             r["commit"][:12], " with uncommitted changes" if r["dirty"] else "", r["profile"],
             ", ".join("PH-%d" % p for p in r["phases"]), r["machine"]["system"], r["machine"]["machine"],
             r["machine"]["cores"], "yes" if r["database"] else "no"),
         "- Generated %s; %d s.%s" % (r["generated"], r["seconds"], "" if r.get("complete", True) else
                                      " **The run was stopped before its end: the suites below are those that ran.**"),
         ] + (["- Run again into this report with `--only … --merge` after the first pass (marked †): %s." % ", ".join(
             "`%s`" % x for x in r["merged"])] if r.get("merged") else []) + [
         "- **%d suites, %d runs: %d passed, %d failed, %d not run.**" % (
             s["suites"], s["runs"], s["passed"], s["failed"], s["not_run"]), "",
         "## Suites that ran", "",
         "| Suite | Phase | Suites of UBS-VER-04 | Exit criteria and verification items | Run | Result | Counts | Seconds | Output |",
         "|---|---|---|---|---|---|---|---|---|"]
    for e in r["suites"]:
        for run in e["runs"]:
            files = ", ".join("`%s`" % p for p in (run["log"], run["report"]) if p) or "—"
            L.append("| `%s` — %s | %s | %s | %s | %s | %s | %s | %s | %s |" % (
                e["id"], e["title"], e["phase"], e["suites"], e["items"], run["run"] + (" †" if run.get("again") else ""),
                "**FAIL**" if run["result"] == "FAIL" else run["result"],
                (run["counts"] or "").replace("|", "\\|"), run["seconds"] or "—", files))
    L += ["", "## What this command does not run", "",
          "| Suite or size | Exit criteria | Reason | Detail |", "|---|---|---|---|"]
    for x in r["not_runnable"]:
        L.append("| %s | %s | %s | %s |" % (x["what"], x["items"], x["reason"], x["detail"]))
    L += ["", "## Commands", ""]
    for e in r["suites"]:
        for run in e["runs"]:
            for c in run["commands"]:
                L.append("- `%s` (%s): `%s`" % (e["id"], run["run"], c))
    return "\n".join(L) + "\n"


if __name__ == "__main__":
    sys.exit(main())

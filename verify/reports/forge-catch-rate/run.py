#!/usr/bin/env python3
"""Run every seeded defect of mutations.py through `forge check` and `forge test`.

  run.py --forge PATH --out results-<label>.json [--label L] [--only M01,M02] [--probes]

For the unmutated expense Buk and then for every mutation: copy the Buk to a temporary
directory, apply the mutation, run `forge check`; only if check ends with exit status 0,
run `forge test`. A mutation is

  caught by check   `forge check` ends with a non-zero exit status (error findings);
  caught by test    check passes and `forge test` reports a failed test or a non-zero status;
  not caught        both end with exit status 0.

Findings of `forge check` that are not errors are recorded (`check_findings`) and do not
count as caught. The run stops if the unmutated Buk does not pass both.

With --probes, each mutation that has a probe (a test of the right behaviour, or a check
of `forge verify`, see mutations.py) is also run with that probe, and the result of the
probe alone is recorded under `probe`; the measurement above never includes a probe.
"""
import argparse
import datetime
import hashlib
import json
import pathlib
import subprocess
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import mutations  # noqa: E402

BUK = HERE.parent / "buk-trial-expense" / "expense"


def short(text, limit=400):
    text = " ".join(str(text).split())
    return text if len(text) <= limit else text[:limit] + " …"


def run(cmd, cwd):
    p = subprocess.run(cmd, cwd=cwd, capture_output=True, text=True, timeout=900)
    return p.returncode, p.stdout, p.stderr


def check(forge, buk):
    rc, out, err = run([forge, "check", str(buk), "--json"], buk)
    findings, errors = [], None
    try:
        doc = json.loads(out)
        findings, errors = doc.get("findings", []), doc.get("errors")
    except ValueError:
        findings = [{"raw": short(out + err, 2000)}]
    return {"exit": rc, "errors": errors, "findings": findings}


def test(forge, buk, tmp):
    report = pathlib.Path(tmp) / "report.json"
    if report.exists():
        report.unlink()
    rc, out, err = run([forge, "test", str(buk), "--report", str(report)], buk)
    res = {"exit": rc, "tests": None, "passed": None, "failed_tests": []}
    try:
        doc = json.loads(report.read_text(encoding="utf-8"))
        res["tests"], res["passed"] = doc.get("tests"), doc.get("passed")
        for r in doc.get("results", []):
            if r.get("result") != "pass":
                res["failed_tests"].append({"name": r.get("name"), "file": r.get("file"),
                                            "failure": short(json.dumps(r.get("failure"), ensure_ascii=False))})
    except (OSError, ValueError):
        res["output"] = short(out + err, 2000)
    return res


def measure(forge, mutation_id, tmp, probe=False):
    dest = pathlib.Path(tmp) / (mutation_id or "original") / "expense"
    dest.parent.mkdir()
    mutations.apply(BUK, mutation_id, dest)
    rec = {"check": check(forge, dest), "test": None}
    if rec["check"]["exit"] == 0:
        rec["test"] = test(forge, dest, dest.parent)
    if rec["check"]["exit"] != 0:
        rec["caught_by"] = "check"
    elif rec["test"]["exit"] != 0 or rec["test"]["failed_tests"]:
        rec["caught_by"] = "test"
    else:
        rec["caught_by"] = None
    return rec, dest


def probe(forge, mutation_id, tmp):
    """The probe of a mutation on the mutated Buk and (unless it says otherwise) on the original."""
    m = mutations.BY_ID[mutation_id]
    out = {}
    for name, mid in (("mutated", mutation_id), ("original", None)):
        if name == "original" and not m.get("probe_on_original", True):
            continue
        dest = pathlib.Path(tmp) / f"probe-{mutation_id}-{name}" / "expense"
        dest.parent.mkdir()
        mutations.apply(BUK, mid, dest)
        mutations.add_probe(dest, mutation_id)
        c = check(forge, dest)
        if c["exit"] != 0:
            out[name] = {"check_exit": c["exit"], "findings": c["findings"]}
            continue
        t = test(forge, dest, dest.parent)
        failed = [f for f in t["failed_tests"] if f["name"] == "probe"]
        out[name] = {"probe": "fail" if failed else "pass", "failure": failed[0]["failure"] if failed else None,
                     "other_failed_tests": [f["name"] for f in t["failed_tests"] if f["name"] != "probe"]}
    return out


def probe_verify(forge, mutation_id, tmp):
    """One check of `forge verify` on the packed Buk, mutated and original (the archive is
    not signed, so the check `signature` fails in both; it is not looked at)."""
    name = mutations.BY_ID[mutation_id]["probe_verify"]
    out = {}
    for which, mid in (("mutated", mutation_id), ("original", None)):
        dest = pathlib.Path(tmp) / f"verify-{mutation_id}-{which}" / "expense"
        dest.parent.mkdir()
        mutations.apply(BUK, mid, dest)
        archive, record = dest.parent / "expense.ubk", dest.parent / "record.json"
        rc, o, e = run([forge, "pack", str(dest), "--out", str(archive)], dest)
        if rc != 0:
            out[which] = {"pack_exit": rc, "output": short(o + e)}
            continue
        rc, o, e = run([forge, "verify", str(archive), "--out", str(record)], dest)
        lines = [ln for ln in (o + e).splitlines() if ln.split()[1:2] == [name] or ln.split()[1:2] == [name + ":"]]
        out[which] = {"verify_check": name, "line": short(lines[0]) if lines else None,
                      "probe": "pass" if lines and lines[0].startswith("ok") else "fail"}
    return out


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--forge", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--label")
    ap.add_argument("--only")
    ap.add_argument("--probes", action="store_true")
    a = ap.parse_args()
    forge = str(pathlib.Path(a.forge).resolve())
    only = set(a.only.split(",")) if a.only else None
    sha = hashlib.sha256(pathlib.Path(forge).read_bytes()).hexdigest()

    with tempfile.TemporaryDirectory(prefix="forge-catch-rate-") as tmp:
        base, _ = measure(forge, None, tmp)
        if base["caught_by"] is not None:
            print(json.dumps(base, indent=1, ensure_ascii=False))
            raise SystemExit("the unmutated Buk does not pass forge check and forge test")
        print(f"original: check {base['check']['errors']} errors, test {base['test']['passed']} of {base['test']['tests']}")
        results = []
        for m in mutations.MUTATIONS:
            if only and m["id"] not in only:
                continue
            rec, _ = measure(forge, m["id"], tmp)
            rec = {"id": m["id"], "title": m["title"], **rec}
            if a.probes and "probe" in m:
                rec["probe"] = probe(forge, m["id"], tmp)
            if a.probes and "probe_verify" in m:
                rec["probe"] = probe_verify(forge, m["id"], tmp)
            results.append(rec)
            what = {"check": "check: " + short(json.dumps(rec["check"]["findings"], ensure_ascii=False), 160),
                    "test": "test: " + ", ".join(f["name"] for f in (rec["test"] or {}).get("failed_tests", [])),
                    None: "NOT CAUGHT"}[rec["caught_by"]]
            print(f"{m['id']} {what}", flush=True)

    totals = {"mutations": len(results),
              "caught_by_check": sum(r["caught_by"] == "check" for r in results),
              "caught_by_test": sum(r["caught_by"] == "test" for r in results),
              "not_caught": sum(r["caught_by"] is None for r in results)}
    doc = {"label": a.label or pathlib.Path(a.out).stem.replace("results-", ""),
           "date": datetime.date.today().isoformat(), "forge_sha256": sha,
           "buk": "verify/reports/buk-trial-expense/expense", "original": base,
           "totals": totals, "results": results}
    pathlib.Path(a.out).write_text(json.dumps(doc, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
    print(json.dumps(totals))


if __name__ == "__main__":
    main()

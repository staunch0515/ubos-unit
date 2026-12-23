#!/usr/bin/env python3
"""The monitoring check of the single-node Server (PH-3 step 6, DEC-124; VER-INSP-2600,
FR-OPS-043, NR-OBS-002, NR-OPER-004).

Compares what must agree about the monitoring of a UBOS Server:

  catalogue   the metrics catalogue of the binary (`ubos-server metrics-catalogue`) and
              the table of `packaging/monitoring/metrics-catalogue.md`: the same metrics
              with the same type, unit and labels
  exported    the metrics a running node exports (`--metrics-url`, or a saved exposition
              with `--metrics-file`): every catalogue metric is declared (`# TYPE`) with
              its type, every sample belongs to a catalogue metric and carries exactly its
              labels; without one of the two options this part is skipped and named so
  alerts      every rule of `ubos-alerts.yml` has a severity, uses only catalogue metrics
              (and `up`), and links (`runbook_url`) to a runbook that exists in
              `runbooks.md` with a diagnosis and a remediation. The link is the
              configurable prefix `${RUNBOOK_BASE}` followed by `/runbooks.md#<anchor>`
              (DEC-125); the check substitutes the prefix as the installation guide does
              (`--runbook-base`, an `https` address) and requires that every link then is
              an `https` URL under that prefix whose fragment is an anchor of
              `runbooks.md`. The link of the dashboard takes the same prefix
  dashboard   `ubos-dashboard.json` is a dashboard whose every panel queries catalogue
              metrics only; every catalogue metric is shown by a panel or used by an alert

Usage:
  monitoring_check.py [--binary target/debug/ubos-server] [--dir crates/ubos-node/packaging/monitoring]
                      [--metrics-url http://127.0.0.1:9464/metrics | --metrics-file FILE] [--report FILE]
                      [--runbook-base https://ops.example.com/ubos] [--installed-rules FILE]

`--installed-rules` checks a rule file after the substitution of the installation guide
(for example `/etc/prometheus/rules/ubos-alerts.yml`): no placeholder is left and every
`runbook_url` is an `https` URL that ends in an anchor of `runbooks.md`.

The exit status is 0 when every check passed. Standard library only.
"""

import argparse
import json
import os
import re
import subprocess
import sys
import urllib.parse
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(HERE)))
CHECKS = []
# functions and keywords of PromQL that look like metric names
PROMQL = {"sum", "rate", "by", "increase", "changes", "absent", "time", "and", "or", "unless", "on", "avg", "max",
          "min", "count", "without", "ignoring", "group_left", "group_right", "irate", "delta", "up", "job", "span",
          "state", "check", "path", "version", "preset", "access", "e9"}


def check(name, ok, detail=""):
    CHECKS.append({"check": name, "ok": bool(ok), "detail": None if ok else str(detail)[:2000]})
    print(("  ok   " if ok else "  FAIL ") + name + ("" if ok else "  " + str(detail)[:900]), flush=True)
    return ok


def table(path):
    """The metrics table of the catalogue document: name -> (type, unit, labels)."""
    out = {}
    for line in open(path, encoding="utf-8"):
        m = re.match(r"\| `(ubos_[a-z0-9_]+)` \| (\w+) \| (\S+) \| ([^|]*) \|", line)
        if m:
            labels = sorted(re.findall(r"`([a-z_]+)`", m.group(4)))
            out[m.group(1)] = (m.group(2), m.group(3), labels)
    return out


def exposition(text):
    """A Prometheus text exposition: ({name: type}, [(name, {label: value})])."""
    types, samples = {}, []
    for line in text.splitlines():
        if line.startswith("# TYPE "):
            _, _, name, kind = line.split(" ", 3)
            types[name] = kind.strip()
        elif line and not line.startswith("#"):
            m = re.match(r"([a-zA-Z_:][a-zA-Z0-9_:]*)(\{(.*)\})? (\S+)$", line)
            if not m:
                samples.append((line, None))
                continue
            labels = dict(re.findall(r'([a-zA-Z_][a-zA-Z0-9_]*)="((?:[^"\\]|\\.)*)"', m.group(3) or ""))
            samples.append((m.group(1), labels))
    return types, samples


def metrics_in(expr):
    """The metric names a PromQL expression reads (label matchers and strings removed)."""
    bare = re.sub(r'"(?:[^"\\]|\\.)*"', '""', expr)
    bare = re.sub(r"\{[^}]*\}", "", bare)
    bare = re.sub(r"\[[^\]]*\]", "", bare)
    bare = re.sub(r"\bby\s*\([^)]*\)", "", bare)
    return {w for w in re.findall(r"[a-zA-Z_:][a-zA-Z0-9_:]*", bare) if w not in PROMQL}


def rules(path):
    """The alert rules of a Prometheus rule file of the shape this repository writes:
    [{alert, expr, severity, runbook, runbook_url}]."""
    text = open(path, encoding="utf-8").read()
    out = []
    for block in re.split(r"\n\s*- alert:\s*", text)[1:]:
        lines = block.split("\n")
        r = {"alert": lines[0].strip()}
        i = 1
        while i < len(lines):
            line = lines[i]
            m = re.match(r"\s*expr:\s*(.*)$", line)
            if m:
                value = m.group(1).strip()
                if value in (">-", ">", "|", "|-"):
                    parts = []
                    indent = len(line) - len(line.lstrip())
                    while i + 1 < len(lines) and (len(lines[i + 1]) - len(lines[i + 1].lstrip()) > indent):
                        i += 1
                        parts.append(lines[i].strip())
                    value = " ".join(parts)
                r["expr"] = value
            for key in ("runbook_url", "runbook", "summary"):
                m = re.match(r"\s*%s:\s*(.*)$" % key, line)
                if m:
                    r[key] = m.group(1).strip()
            m = re.search(r"severity:\s*(\w+)", line)
            if m:
                r["severity"] = m.group(1)
            i += 1
        out.append(r)
    return out


def runbooks(path):
    """The runbooks of the document: anchor -> the text of its section."""
    text = open(path, encoding="utf-8").read()
    parts = re.split(r'<a id="([a-z0-9-]+)"></a>\n', text)
    return {parts[i]: parts[i + 1] for i in range(1, len(parts) - 1, 2)}


PLACEHOLDER = "${RUNBOOK_BASE}"


def resolves(url, base, books):
    """Whether a substituted runbook link is an https URL under `base` (any https prefix
    when `base` is None) that ends in `/runbooks.md` with an anchor of the runbooks."""
    u = urllib.parse.urlsplit(url)
    return (u.scheme == "https" and bool(u.netloc) and u.path.endswith("/runbooks.md") and u.fragment in books
            and not u.query and PLACEHOLDER not in url and "$" not in url
            and (base is None or url == "%s/runbooks.md#%s" % (base, u.fragment)))


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--binary", default=os.path.join(ROOT, "target", "debug", "ubos-server"))
    ap.add_argument("--dir", default=os.path.join(ROOT, "crates", "ubos-node", "packaging", "monitoring"))
    ap.add_argument("--metrics-url")
    ap.add_argument("--metrics-file")
    ap.add_argument("--report")
    ap.add_argument("--runbook-base", default="https://ops.example.com/ubos",
                    help="the https prefix the links are checked with (no trailing slash)")
    ap.add_argument("--installed-rules", help="a rule file after the substitution of the installation guide")
    a = ap.parse_args()

    # ---- the catalogue of the binary and of the document
    r = subprocess.run([a.binary, "metrics-catalogue"], capture_output=True, text=True)
    if not check("catalogue: the binary prints its metrics catalogue", r.returncode == 0, r.stderr):
        return finish(a, {})
    binary = {m["name"]: (m["type"], m["unit"], sorted(m["labels"])) for m in json.loads(r.stdout)}
    doc = table(os.path.join(a.dir, "metrics-catalogue.md"))
    check("catalogue: %d metrics in the binary, the same %d in metrics-catalogue.md" % (len(binary), len(doc)),
          set(binary) == set(doc) and len(binary) > 0,
          {"only in the binary": sorted(set(binary) - set(doc)), "only in the document": sorted(set(doc) - set(binary))})
    differing = {n: (binary[n], doc[n]) for n in set(binary) & set(doc) if binary[n] != doc[n]}
    check("catalogue: type, unit and labels of every metric agree", not differing, differing)

    # ---- what a node exports
    text = None
    if a.metrics_file:
        text = open(a.metrics_file, encoding="utf-8").read()
    elif a.metrics_url:
        opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
        with opener.open(a.metrics_url, timeout=30) as resp:
            text = resp.read().decode()
    exported = None
    if text is None:
        print("  skip exported: no --metrics-url and no --metrics-file", flush=True)
    else:
        types, samples = exposition(text)
        exported = {"declared": len(types), "samples": len(samples)}
        check("exported: every catalogue metric is declared with its type (%d)" % len(types),
              {n: binary[n][0] for n in binary} == types,
              {"missing": sorted(set(binary) - set(types)), "unknown": sorted(set(types) - set(binary)),
               "type": {n: (binary[n][0], types[n]) for n in set(binary) & set(types) if binary[n][0] != types[n]}})
        bad = [(n, l) for n, l in samples if l is None or n not in binary or sorted(l) != binary[n][2]]
        check("exported: every sample (%d) is a catalogue metric with exactly its labels" % len(samples),
              not bad and samples, bad[:10])
        seen = {n for n, _ in samples}
        check("exported: the node reports itself (ubos_build_info, ubos_ready, ubos_selfcheck_status)",
              {"ubos_build_info", "ubos_ready", "ubos_selfcheck_status"} <= seen, sorted(seen))
        exported["metrics_with_samples"] = len(seen)
        exported["without_samples"] = sorted(set(binary) - seen)

    # ---- the alert rules and their runbooks
    rs = rules(os.path.join(a.dir, "ubos-alerts.yml"))
    books = runbooks(os.path.join(a.dir, "runbooks.md"))
    check("alerts: the rule file holds alert rules (%d)" % len(rs), len(rs) > 0 and all("expr" in r for r in rs), rs)
    check("alerts: every rule has a severity", all(r.get("severity") in ("critical", "warning", "info") for r in rs),
          [r["alert"] for r in rs if r.get("severity") not in ("critical", "warning", "info")])
    unknown = {r["alert"]: sorted(metrics_in(r.get("expr", "")) - set(binary)) for r in rs
               if metrics_in(r.get("expr", "")) - set(binary)}
    check("alerts: every rule reads catalogue metrics only", not unknown, unknown)
    unlinked, weak = [], []
    for r in rs:
        m = re.fullmatch(re.escape(PLACEHOLDER) + r"/runbooks\.md#([a-z0-9-]+)", r.get("runbook_url", ""))
        if not m or m.group(1) not in books or r.get("runbook", "").lower() != m.group(1):
            unlinked.append(r["alert"])
            continue
        body = books[m.group(1)]
        d = re.search(r"\*\*Diagnosis\*\*\n(.*?)\*\*Remediation\*\*\n(.*)", body, re.S)
        if not d or len(re.findall(r"^\d+\. ", d.group(1), re.M)) < 1 or len(re.findall(r"^\d+\. ", d.group(2), re.M)) < 1 \
                or r["alert"] not in body:
            weak.append(r["alert"])
    linked = len(rs) - len(unlinked)
    check("alerts: %d of %d rules link to an existing runbook (100%% required, NR-OPER-004)" % (linked, len(rs)),
          not unlinked, unlinked)
    check("alerts: every linked runbook names the alert and has diagnosis and remediation steps", not weak, weak)
    # the configurable prefix (DEC-125): substituted as INSTALL.md section 9 does, every link is an https URL
    # under the prefix that ends in an existing anchor
    base = a.runbook_base
    base_ok = urllib.parse.urlsplit(base).scheme == "https" and not base.endswith("/")
    text = open(os.path.join(a.dir, "ubos-alerts.yml"), encoding="utf-8").read()
    urls = re.findall(r"^\s*runbook_url:\s*(\S+)\s*$", text.replace(PLACEHOLDER, base), re.M)
    broken = [u for u in urls if not resolves(u, base, books)]
    check("alerts: with the prefix ${RUNBOOK_BASE} set to %s, the %d links are https URLs that resolve to "
          "existing runbook anchors" % (base, len(urls)), base_ok and len(urls) == len(rs) and not broken,
          broken or "the prefix must be an https address without a trailing slash")
    if a.installed_rules:
        installed = rules(a.installed_rules)
        broken = [r["alert"] for r in installed if not resolves(r.get("runbook_url", ""), None, books)]
        check("installed rules: %d rules as shipped (%d), every runbook_url an https URL that resolves to an "
              "existing runbook anchor, no placeholder left" % (len(installed), len(rs)),
              [(r["alert"], r.get("expr")) for r in installed] == [(r["alert"], r.get("expr")) for r in rs]
              and not broken and PLACEHOLDER not in open(a.installed_rules, encoding="utf-8").read(), broken)

    # ---- the dashboard
    try:
        dash = json.load(open(os.path.join(a.dir, "ubos-dashboard.json"), encoding="utf-8"))
    except Exception as e:  # noqa: BLE001
        dash = None
        check("dashboard: ubos-dashboard.json is JSON", False, e)
    shown = set()
    if dash is not None:
        panels = [p for p in dash.get("panels", []) if p.get("type") != "row"]
        check("dashboard: a Grafana dashboard with a title, a uid, a data-source variable and panels (%d)" % len(panels),
              dash.get("title") and dash.get("uid") and panels
              and any(v.get("type") == "datasource" for v in dash.get("templating", {}).get("list", [])), dash.get("title"))
        ids = [p.get("id") for p in dash.get("panels", [])]
        check("dashboard: panel ids are unique and every panel has a place and a query",
              len(ids) == len(set(ids)) and all(p.get("gridPos") and p.get("targets") and
                                                all(t.get("expr") for t in p["targets"]) for p in panels), ids)
        unknown = {}
        for p in panels:
            for t in p.get("targets", []):
                names = metrics_in(t.get("expr", ""))
                shown |= names & set(binary)
                if names - set(binary):
                    unknown[p.get("title")] = sorted(names - set(binary))
        check("dashboard: every panel queries catalogue metrics only", not unknown, unknown)
        links = [l.get("url", "") for l in dash.get("links", [])]
        check("dashboard: the link to the runbooks takes the same prefix (${RUNBOOK_BASE}/runbooks.md)",
              links == [PLACEHOLDER + "/runbooks.md"], links)
    alerted = set()
    for r in rs:
        alerted |= metrics_in(r.get("expr", "")) & set(binary)
    unused = sorted(set(binary) - shown - alerted)
    check("coverage: every catalogue metric is shown on the dashboard or read by an alert", not unused, unused)
    return finish(a, {"metrics": len(binary), "alert_rules": len(rs), "alert_rules_linked": linked,
                      "runbook_base_checked": base,
                      "runbooks": sorted(books), "dashboard_panels": len(shown) and len(panels),
                      "metrics_on_dashboard": len(shown), "metrics_in_alerts": len(alerted), "exported": exported})


def finish(a, summary):
    failed = [c for c in CHECKS if not c["ok"]]
    report = {"check": "monitoring", "items": ["VER-INSP-2600"], "pass": not failed and bool(CHECKS),
              "summary": summary, "checks": CHECKS}
    if a.report:
        os.makedirs(os.path.dirname(os.path.abspath(a.report)), exist_ok=True)
        with open(a.report, "w", encoding="utf-8") as fh:
            json.dump(report, fh, indent=1)
            fh.write("\n")
    print("\nmonitoring check: %d of %d checks passed" % (len(CHECKS) - len(failed), len(CHECKS)))
    return 1 if failed or not CHECKS else 0


if __name__ == "__main__":
    sys.exit(main())

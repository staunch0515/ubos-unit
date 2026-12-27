#!/usr/bin/env python3
"""Scan of the Web client, the node and the kernel for names of the business packages
(MET-BIZ-008; SCN-707 A3; VER-SCN-4520 step 3, VER-SCN-4530; EXIT-4-18, EXIT-4-19).

The names are not written here: they are read from the sources of every Buk under `buks/`
(every version directory `buks/<buk>/v*/`):

  package    the name, the namespaces and the publisher of `forge.toml`
  class      the classes of `model/*.yaml`
  dotted     every name in a namespace of the Buk (`<namespace>.<word>…`): permissions,
             roles, logic assets, sheets, workflows
  slug       the slugs of the shipped objects
  object id  the first group of the object identifiers the Buk ships
  member     the ports, fields and parameters of the classes and the business names of the
             refusals, where the name is a compound (`first_day`, `room_occupied`)
  word       the ports, fields and parameters that are one ordinary word (`status`, `open`,
             `title`): they are listed and NOT searched — a generic program uses such
             words for its own things, and a hit says nothing

Every tracked source file of the scopes is searched line by line:

  web      clients/web/src        the Web client
  node     crates/ubos-node/src   the node
  kernel   crates/*/src           the other crates (the kernel, Forge, the SDK)

A hit is a **finding** unless a rule below says why the line does not name a package: the
package name `leave` is an English verb as well (`ORDINARY`), and four member names are
names the platform defined for itself (`PLATFORM_NAMES`, listed and not searched). The exit
status is 1 when there is a finding, in a comment or in code alike (SCN-707 A3: 0 lines
name `rooms` or `leave`).

Usage:
  python3 verify/tools/package_scan.py [--check] [--json FILE] [--scope web,node,kernel]

`--check` prints one summary line (the form `docs/tools/regen_all.sh` runs). Standard
library only; no build, no database; under a second.
"""
import argparse
import glob
import json
import os
import re
import subprocess
import sys

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
SCOPES = {
    "web": ["clients/web/src"],
    "node": ["crates/ubos-node/src"],
    "kernel": ["crates/*/src"],          # without the node, which is a scope of its own
}

# A package name that is a word of the language as well ("leave" is an English verb): a hit
# is a finding when the line uses the word as a name — quoted, in a path or an identifier
# of a package (`buks/leave`, `leave.employee`, `leave-2.0.0`), or before a noun of a
# package ("the leave demonstration", "leave request") — and is explained as the ordinary
# word otherwise ("a failure leaves the target as it was").
ORDINARY = {
    "leave": r"""[`"']leave[`"']|buks/leave|\bleave[.:/-][a-z0-9]|\bleave[ _-]?(?:buk|package|demonstration|demo|request|system|"""
             r"""type|year|balance|polic|entr|ledger|approv|escalat|days?\b|sample|organisation|employee|hr\b|job|\d)"""
             r"""|(?-i:\b(?:annual|sick|paid|parental|on|of|for|the|a) leave\b)(?! (?:the|it|its|a|an|them|this|that|no|nothing|every|each|all|out|behind|room)\b)""",
}

# A hit of the name on a line matching `line` in a file matching `path` is explained by
# `why`. Everything else is a finding.
EXPLAINED = [
    ("Room", r"^\s*//.*\bRoom for\b", r".", 'the English word "room" at the start of a sentence'),
]

# Member names of a Buk that the platform defined for itself before the Buk used the word:
# a hit of such a name is the platform's name, not the package's. Each with where the
# platform defines it; the scan lists them and does not search them.
PLATFORM_NAMES = {
    "requires_approval": "a member of an action in the view payloads of the generated user interface (IF-NOD-072 … -077, "
                         "PH-3 step 5a, before `rooms` existed): the port needs an approval; `rooms` has a field of the same name",
    "not_granted": "the reason of a denial by the policy set in the details of IAM.DENIED (the node, PH-3 step 3)",
    "not_self": "the reason of a denial of the identity routes of the node (a principal changes the own record only)",
    "no_approver": "the kernel's detail of RULE.DECISION_REQUIRES when an approval rule names no approver (STD-GOV)",
}


def sh(*args):
    return subprocess.run(args, cwd=REPO, capture_output=True, text=True, check=True).stdout


def buks():
    """The names every Buk declares: {buk: {kind: {name: where}}}."""
    out = {}
    for root in sorted(glob.glob(os.path.join(REPO, "buks", "*"))):
        versions = sorted(glob.glob(os.path.join(root, "v*", "forge.toml")))
        if not versions:
            continue
        names = {k: {} for k in ("package", "class", "dotted", "slug", "object id", "member", "word")}
        add = lambda kind, name, path: names[kind].setdefault(name, os.path.relpath(path, REPO))  # noqa: E731
        spaces = set()
        for toml in versions:
            text = open(toml, encoding="utf-8").read()
            m = re.search(r'^name\s*=\s*"([^"]+)"', text, re.M)
            if m:
                add("package", m.group(1), toml)
            for ns in re.findall(r'"([a-z][a-z0-9_]*)"', (re.search(r"^namespaces\s*=\s*\[(.*?)\]", text, re.M) or [None, ""])[1]):
                spaces.add(ns)
                add("package", ns, toml)
            m = re.search(r'^publisher\s*=\s*"did:web:([^"]+)"', text, re.M)
            if m:
                add("dotted", m.group(1), toml)
        for toml in versions:
            base = os.path.dirname(toml)
            for path in sorted(glob.glob(os.path.join(base, "**", "*.yaml"), recursive=True)):
                if os.sep + "tests" + os.sep in path:
                    continue
                text = open(path, encoding="utf-8").read()
                code = "\n".join(line for line in text.splitlines() if not line.lstrip().startswith("#"))
                if os.sep + "model" + os.sep in path:
                    for name in re.findall(r"^  - name: (\w+)\s*$", code, re.M):
                        add("class", name, path)
                    members = re.findall(r"^      - name: (\w+)\s*$", code, re.M) + re.findall(r"\{name: (\w+),", code)
                    for name in members:
                        add("member" if "_" in name else "word", name, path)
                for ns in spaces:
                    for name in re.findall(r"(?<![\w./-])(%s\.[a-z_][a-z0-9_]*(?:\.[a-z_][a-z0-9_]*)*)" % re.escape(ns), code):
                        add("dotted", name, path)
                for name in re.findall(r"^\s*slug: ([\w.-]+)\s*$", code, re.M):
                    if "-" in name or "_" in name:
                        add("slug", name, path)
                for name in re.findall(r"object_id: ([0-9a-f]{8})-[0-9a-f]{4}-", code):
                    add("object id", name, path)
                # the business name of a refusal: the first word of its message
                for name in re.findall(r"""message: ["']?([a-z]+(?:_[a-z]+)+): """, code):
                    add("member", name, path)
        for name in list(names["member"]):
            if name in PLATFORM_NAMES:
                names.setdefault("platform", {})[name] = PLATFORM_NAMES[name]
                del names["member"][name]
        out[os.path.basename(root)] = names
    return out


def files(scope):
    seen = []
    for pattern in SCOPES[scope]:
        for path in sh("git", "ls-files", "--", *sorted(glob.glob(os.path.join(REPO, pattern)))).splitlines():
            if scope == "kernel" and path.startswith("crates/ubos-node/"):
                continue
            seen.append(path)
    return sorted(set(seen))


def patterns(names):
    """(buk, kind, name, compiled pattern) for every name that is searched."""
    out = []
    for buk, kinds in names.items():
        for kind, found in kinds.items():
            if kind in ("word", "platform"):
                continue
            for name in found:
                if kind == "package":
                    # without regard to case, as a whole word or a part of an identifier
                    # (`leave_request`, `the_leave_buk`); the form in -s of a verb included
                    rx = re.compile(r"(?<![A-Za-z0-9])%s(?:s)?(?![A-Za-z0-9])" % re.escape(name), re.I)
                elif kind == "class":
                    rx = re.compile(r"(?<![A-Za-z0-9_])%s(?![A-Za-z0-9_])" % re.escape(name))
                else:
                    rx = re.compile(r"(?<![A-Za-z0-9_])%s(?![A-Za-z0-9_])" % re.escape(name))
                out.append((buk, kind, name, rx))
    return out


def explain(name, line, path):
    if name in ORDINARY and not re.search(ORDINARY[name], line, re.I):
        return "the ordinary word of the language, not used as a name"
    for key, rx, where, why in EXPLAINED:
        if key == name and re.search(where, path) and re.search(rx, line):
            return why
    return None


def is_comment(line, path):
    s = line.lstrip()
    return s.startswith(("//", "/*", "*", "#")) if path.endswith((".rs", ".ts", ".tsx", ".js", ".css")) else False


def scan(names, scopes):
    pats = patterns(names)
    report = {}
    for scope in scopes:
        listed = files(scope)
        hits, lines = [], 0
        for path in listed:
            try:
                text = open(os.path.join(REPO, path), encoding="utf-8").read()
            except (UnicodeDecodeError, OSError):
                continue
            for n, line in enumerate(text.splitlines(), 1):
                lines += 1
                low = None
                for buk, kind, name, rx in pats:
                    if kind == "package":
                        low = low if low is not None else line.lower()
                        if name.lower() not in low:
                            continue
                    elif name not in line:
                        continue
                    if not rx.search(line):
                        continue
                    why = explain(name, line, path)
                    hits.append({"file": path, "line": n, "buk": buk, "kind": kind, "name": name,
                                 "comment": is_comment(line, path), "text": line.strip()[:200],
                                 "explained": why, "finding": why is None})
        findings = [h for h in hits if h["finding"]]
        report[scope] = {"paths": SCOPES[scope], "files": len(listed), "lines": lines, "hits": len(hits),
                         "explained": len(hits) - len(findings),
                         "findings": len({(h["file"], h["line"]) for h in findings}),
                         "findings_in_code": len({(h["file"], h["line"]) for h in findings if not h["comment"]}),
                         "list": hits}
    return report


def main():
    ap = argparse.ArgumentParser(description="Names of the business packages in the Web client, the node and the kernel.")
    ap.add_argument("--check", action="store_true", help="one summary line; exit status 1 on a finding")
    ap.add_argument("--json", help="write the names and every hit to this file")
    ap.add_argument("--scope", default="web,node,kernel", help="comma-separated: web, node, kernel (default all)")
    a = ap.parse_args()
    scopes = [s for s in a.scope.split(",") if s]
    for s in scopes:
        if s not in SCOPES:
            ap.error("unknown scope %s" % s)
    names = buks()
    if not names or any(not v["package"] or not v["class"] for v in names.values()):
        print("package_scan: no names read from buks/ (%s)" % ", ".join(names) or "no Buk")
        return 1
    report = scan(names, scopes)
    searched = sum(len(v) for k in names.values() for kind, v in k.items() if kind not in ("word", "platform"))
    findings = sum(r["findings"] for r in report.values())
    doc = {"tool": "verify/tools/package_scan.py", "metric": "MET-BIZ-008",
           "buks": {b: {k: sorted(v) for k, v in kinds.items()} for b, kinds in names.items()},
           "names_searched": searched, "findings": findings, "pass": findings == 0, "scopes": report}
    if a.json:
        with open(a.json, "w", encoding="utf-8") as fh:
            json.dump(doc, fh, indent=1)
            fh.write("\n")
    parts = ["%s %d files, %d lines, %d hits, %d findings" % (s, r["files"], r["lines"], r["hits"], r["findings"])
             for s, r in report.items()]
    line = "package scan (MET-BIZ-008): %d names of %s searched; %s" % (searched, ", ".join(sorted(names)), "; ".join(parts))
    if a.check:
        print(line + ("" if findings == 0 else " — FAIL"))
    else:
        print(line)
        for b, kinds in names.items():
            print("\n%s: %s" % (b, "; ".join("%d %s" % (len(v), k) for k, v in kinds.items() if v)))
            print("  not searched (ordinary words): %s" % ", ".join(sorted(kinds["word"])))
        for s, r in report.items():
            for h in r["list"]:
                print("%s %s:%d [%s %s `%s`] %s — %s" % ("FINDING" if h["finding"] else "explained", h["file"], h["line"],
                                                         h["buk"], h["kind"], h["name"], h["text"][:120], h["explained"] or "no rule"))
    if findings:
        for r in report.values():
            for h in r["list"]:
                if h["finding"] and a.check:
                    print("  %s:%d names `%s` (%s of %s): %s" % (h["file"], h["line"], h["name"], h["kind"], h["buk"], h["text"][:140]))
    return 1 if findings else 0


if __name__ == "__main__":
    sys.exit(main())

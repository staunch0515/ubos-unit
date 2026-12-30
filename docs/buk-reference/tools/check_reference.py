#!/usr/bin/env python3
"""Checker of the Buk developer reference (DEC-147).

  python3 docs/buk-reference/tools/check_reference.py [--forge PATH]

1. Coverage. Every keyword of `keywords.json` (written by `inventory.py` from the source
   of Forge and the kernel) is explained in the chapter its group names: it appears in an
   inline code span (`` `keyword` ``, or a span such as `` `kind: buk` `` that holds it as a
   whole word) in the section of that group. The section of a group starts at the anchor
   `<a id="kw-<group id with dashes>"></a>` and ends at the next such anchor; a chapter
   without the anchor is searched as a whole, with a note. A keyword that is missing is
   an error.
2. Quotes. A fenced block that follows the line `<!-- quote: examples/<path> -->` is a
   quote of that example file: its lines must stand in the file, in order and together
   (indentation aside). So a chapter cannot drift from the example Forge checks.
3. Links. A relative link of a chapter names a file that exists.
4. Examples. Every directory `examples/*/` with a `forge.toml` passes `forge check` and
   `forge test`. Forge is given by `--forge PATH` or the environment variable `FORGE`;
   without it the checker says "examples skipped" and does not fail.

`pending.txt` lists what is not checked yet: `group:<id>` (the keywords of a group whose
chapter another author writes) and `file:<name>` (a chapter that does not exist yet).
An entry that is no longer needed is an error, so the file empties itself.

Prints `errors: N`; the exit status is 1 when N is not 0. Standard library only.
"""
import json
import os
import re
import subprocess
import sys
import textwrap

HERE = os.path.dirname(os.path.abspath(__file__))
REF = os.path.normpath(os.path.join(HERE, ".."))
GENERATED = "appendix-b-keyword-index.md"


def read(path):
    with open(path, encoding="utf-8") as f:
        return f.read()


def pending():
    groups, files = set(), set()
    path = os.path.join(HERE, "pending.txt")
    if os.path.exists(path):
        for line in read(path).splitlines():
            line = line.split("#")[0].strip()
            if line.startswith("group:"):
                groups.add(line[6:].strip())
            elif line.startswith("file:"):
                files.add(line[5:].strip())
    return groups, files


def chapters():
    out = {}
    for base, _, names in os.walk(REF):
        if os.sep + "examples" in base or os.sep + "tools" in base:
            continue
        for n in names:
            if n.endswith(".md"):
                p = os.path.join(base, n)
                out[os.path.relpath(p, REF).replace(os.sep, "/")] = read(p)
    return out


def prose(text):
    """The text without fenced code blocks."""
    out, fenced = [], False
    for line in text.splitlines():
        if line.lstrip().startswith("```"):
            fenced = not fenced
            continue
        if not fenced:
            out.append(line)
    return "\n".join(out)


def spans(text):
    return re.findall(r"`([^`\n]+)`", prose(text))


def section(text, gid):
    anchor = '<a id="kw-%s"></a>' % gid.replace(".", "-")
    at = text.find(anchor)
    if at < 0:
        return None
    end = text.find('<a id="kw-', at + len(anchor))
    return text[at:end if end >= 0 else len(text)]


def holds(span_list, keyword):
    tail = r"(?![A-Za-z0-9_])" if re.search(r"[A-Za-z0-9_]$", keyword) else ""
    pat = re.compile(r"(?<![A-Za-z0-9_.$:!])%s%s" % (re.escape(keyword), tail))
    return any(pat.search(s) for s in span_list)


def coverage(docs, errors, notes):
    doc = json.loads(read(os.path.join(HERE, "keywords.json")))
    skip_groups, _ = pending()
    known = {g["id"] for g in doc["groups"]}
    for g in sorted(skip_groups - known):
        errors.append("pending.txt names the unknown group %s" % g)
    checked = skipped = 0
    for g in doc["groups"]:
        ch = g["chapter"]
        if g["id"] in skip_groups:
            skipped += len(g["keywords"])
            # an entry that is no longer needed is removed
            if ch in docs:
                sec = section(docs[ch], g["id"]) or docs[ch]
                sp = spans(sec)
                if all(holds(sp, k["keyword"]) for k in g["keywords"]):
                    errors.append("pending.txt: group:%s is covered by %s; remove the entry" % (g["id"], ch))
            continue
        if ch not in docs:
            errors.append("%s: the chapter of the group %s does not exist" % (ch, g["id"]))
            continue
        sec = section(docs[ch], g["id"])
        if sec is None:
            notes.append("%s has no anchor kw-%s; the whole chapter is searched" % (
                ch, g["id"].replace(".", "-")))
            sec = docs[ch]
        sp = spans(sec)
        for k in g["keywords"]:
            checked += 1
            if not holds(sp, k["keyword"]):
                errors.append("%s: `%s` (%s) is not explained in the section kw-%s" % (
                    ch, k["keyword"], g["title"], g["id"].replace(".", "-")))
    return checked, skipped, doc["counts"]["total"]


def quotes(docs, errors):
    n = 0
    for name, text in sorted(docs.items()):
        lines = text.splitlines()
        for i, line in enumerate(lines):
            m = re.match(r"\s*<!-- quote: (\S+) -->\s*$", line)
            if not m:
                continue
            n += 1
            if i + 1 >= len(lines) or not lines[i + 1].lstrip().startswith("```"):
                errors.append("%s:%d: a quote marker is followed by a fenced block" % (name, i + 1))
                continue
            j = i + 2
            block = []
            while j < len(lines) and not lines[j].lstrip().startswith("```"):
                block.append(lines[j])
                j += 1
            path = os.path.normpath(os.path.join(REF, os.path.dirname(name), m.group(1)))
            if not os.path.isfile(path):
                errors.append("%s:%d: the quoted file %s does not exist" % (name, i + 1, m.group(1)))
                continue
            want = textwrap.dedent("\n".join(block)).rstrip().splitlines()
            want = [w.rstrip() for w in want]
            src = [s.rstrip() for s in read(path).splitlines()]
            found = False
            for a in range(0, len(src) - len(want) + 1):
                window = textwrap.dedent("\n".join(src[a:a + len(want)])).splitlines()
                if [w.rstrip() for w in window] == want:
                    found = True
                    break
            if not found or not want:
                errors.append("%s:%d: the quoted block is not in %s (the example changed, or the quote did)" % (
                    name, i + 1, m.group(1)))
    return n


def links(docs, errors):
    _, skip_files = pending()
    n = 0
    seen_pending = set()
    for name, text in sorted(docs.items()):
        if name == GENERATED:
            body = text
        else:
            body = prose(text)
        for target in re.findall(r"\]\(([^)\s]+)\)", body):
            if re.match(r"[a-z]+:", target) or target.startswith("#"):
                continue
            n += 1
            rel = target.split("#")[0]
            path = os.path.normpath(os.path.join(REF, os.path.dirname(name), rel))
            inside = os.path.relpath(path, REF).replace(os.sep, "/")
            if os.path.exists(path):
                continue
            if inside in skip_files:
                seen_pending.add(inside)
                continue
            e = "%s: the link %s names no file" % (name, target.split("#")[0])
            if e not in errors:
                errors.append(e)
    for f in sorted(skip_files):
        if os.path.exists(os.path.join(REF, f)):
            errors.append("pending.txt: file:%s exists; remove the entry" % f)
    return n


def examples(forge, errors):
    root = os.path.join(REF, "examples")
    dirs = []
    if os.path.isdir(root):
        for n in sorted(os.listdir(root)):
            if os.path.isfile(os.path.join(root, n, "forge.toml")):
                dirs.append(n)
    if not forge:
        print("check_reference: examples skipped (%d found; give --forge PATH or set FORGE to run them)" % len(dirs))
        return 0
    forge = os.path.abspath(forge)
    if not os.path.isfile(forge):
        errors.append("the Forge binary %s does not exist" % forge)
        return 0
    for n in dirs:
        d = os.path.join(root, n)
        for cmd in ("check", "test"):
            try:
                r = subprocess.run([forge, cmd, d], capture_output=True, text=True, timeout=600)
            except (OSError, subprocess.TimeoutExpired) as e:
                errors.append("examples/%s: forge %s: %s" % (n, cmd, e))
                continue
            last = (r.stdout.strip().splitlines() or [""])[-1]
            if r.returncode != 0:
                errors.append("examples/%s: forge %s fails: %s" % (n, cmd, (r.stdout + r.stderr).strip()[-600:]))
            else:
                print("check_reference: examples/%s: %s" % (n, last.split("; roots")[0]))
    return len(dirs)


def main():
    args = sys.argv[1:]
    forge = os.environ.get("FORGE")
    if "--forge" in args:
        i = args.index("--forge")
        if i + 1 >= len(args):
            print("usage: check_reference.py [--forge PATH]")
            return 2
        forge = args[i + 1]
    errors, notes = [], []
    docs = chapters()
    checked, skipped, total = coverage(
        {k: v for k, v in docs.items() if k != GENERATED}, errors, notes)
    nq = quotes(docs, errors)
    nl = links(docs, errors)
    ne = examples(forge, errors)
    for n in notes:
        print("check_reference: note: %s" % n)
    for e in errors:
        print("check_reference: error: %s" % e)
    print("check_reference: %d keywords (%d checked, %d pending), %d quotes, %d links, %d examples run" % (
        total, checked, skipped, nq, nl, ne))
    print("errors: %d" % len(errors))
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())

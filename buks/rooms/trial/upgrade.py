#!/usr/bin/env python3
"""Finding RM-8 of verify/reports/ph4-3a/README.md: what the upgrade check says about
small changes of a declared port and of a field.

For each variant the trial project is copied, changed in one place, given the next
version, packed, signed with a throw-away key and verified as the upgrade of the
unchanged project (`forge verify --previous`). The script prints, per variant, whether
the upgrade is verified and the classification of the change, and exits with 0 when the
results are those the report states.

    python3 upgrade.py <forge binary> <work directory>
"""
import json
import os
import secrets
import shutil
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
PARTS = ["forge.toml", "model", "logic", "sheets", "seed", "tests"]
AT = "2026-01-01T00:00:00.000000Z"
DID = "did:web:verifier.rooms-trial.ubos.example"

CANCEL_REASON = "- {name: reason, label: Reason, description: Why, type: text}"
REJECT_REASON = "- {name: reason, label: Reason, description: Why, type: text, required: true}"
TITLE_FIELD = "- {name: title, label: Title, description: Title of the meeting, type: text, required: true}\n      - {name: start, label: Start, description: Start of the slot, type: instant, required: true}\n      - {name: end, label: End, description: End of the slot (the instant after its last one)"


def replace_once(text, old, new):
    assert text.count(old) == 1, (text.count(old), old)
    return text.replace(old, new)


# name -> (what it changes, edit of model/rooms.yaml, expected status, expected classification;
# the record of a verified upgrade does not list the changes it found compatible)
VARIANTS = {
    "param-default": (
        "`default` added to the existing optional parameter `reason` of `Booking.cancel`",
        lambda m: replace_once(m, CANCEL_REASON, CANCEL_REASON[:-1] + ", default: none}"),
        "not_verified", ("port_changed", "breaking")),
    "param-label": (
        "label of the existing parameter `reason` of `Booking.reject` changed",
        lambda m: replace_once(m, REJECT_REASON, REJECT_REASON.replace("label: Reason", "label: Rejection reason")),
        "not_verified", ("port_changed", "breaking")),
    "param-added": (
        "a new optional parameter `note` with a default added to `Booking.cancel` (the control)",
        lambda m: replace_once(m, CANCEL_REASON, CANCEL_REASON + "\n          - {name: note, label: Note, description: A note, type: text, default: none}"),
        "verified", None),
    "port-description": (
        "description of the port `Booking.cancel` changed (the control)",
        lambda m: replace_once(m, "description: Cancel the booking as its requester", "description: Cancel the booking as the person who asked for it"),
        "verified", None),
    "field-label-default": (
        "label of the field `Booking.title` changed and a `default` added to it",
        lambda m: replace_once(m, TITLE_FIELD, TITLE_FIELD.replace("label: Title, description: Title of the meeting, type: text, required: true}", "label: Subject, description: Title of the meeting, type: text, required: true, default: Meeting}", 1)),
        "verified", None),
}


def run(*args):
    return subprocess.run(args, capture_output=True, text=True)


def build(forge, work, name, edit):
    d = os.path.join(work, name)
    shutil.rmtree(d, ignore_errors=True)
    os.makedirs(d)
    for p in PARTS:
        src = os.path.join(HERE, p)
        (shutil.copytree if os.path.isdir(src) else shutil.copy)(src, os.path.join(d, p))
    if edit:
        path = os.path.join(d, "model", "rooms.yaml")
        m = edit(open(path).read())
        # the changed class is Booking: a changed declaration needs the next schema version
        i = m.index("  - name: Booking\n")
        j = m.index("schema_version: 1", i)
        m = m[:j] + "schema_version: 2" + m[j + len("schema_version: 1"):]
        open(path, "w").write(m)
        toml = os.path.join(d, "forge.toml")
        text = replace_once(open(toml).read(), 'version = "0.1.0"', 'version = "0.2.0"')
        open(toml, "w").write(text)
    buk = os.path.join(work, name + ".buk")
    for step in (
        [forge, "pack", d, "--out", buk],
        [forge, "sign", buk, "--key", os.path.join(work, "publisher.key"), "--publisher", os.path.join(work, "publisher.json")],
    ):
        r = run(*step)
        if r.returncode != 0:
            sys.exit("%s: %s\n%s%s" % (name, " ".join(step[1:3]), r.stdout, r.stderr))
    return buk


def verify(forge, work, buk, previous=None):
    args = [forge, "verify", buk, "--publishers", os.path.join(work, "publisher.json"),
            "--key", os.path.join(work, "verifier.key"), "--did", DID,
            "--verifier", os.path.join(work, "verifier.json"), "--at", AT,
            "--out", buk + ".verification.json", "--json"]
    if previous:
        args += ["--previous", previous]
    r = run(*args)
    try:
        return json.loads(r.stdout)
    except ValueError:
        sys.exit("forge verify: %s%s" % (r.stdout, r.stderr))


def classifications(node, out):
    """Every {change, classification} the record holds, wherever it is."""
    if isinstance(node, dict):
        if "change" in node and "classification" in node:
            out.append((node["change"], node["classification"]))
        for v in node.values():
            classifications(v, out)
    elif isinstance(node, list):
        for v in node:
            classifications(v, out)
    return out


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    forge, work = os.path.abspath(sys.argv[1]), os.path.abspath(sys.argv[2])
    os.makedirs(work, exist_ok=True)
    for key in ("publisher.key", "verifier.key"):
        open(os.path.join(work, key), "w").write(secrets.token_hex(32) + "\n")
    base = build(forge, work, "base", None)
    r = verify(forge, work, base)
    print("base 0.1.0: %s" % r["status"])
    ok = r["status"] == "verified"
    for name, (what, edit, status, change) in VARIANTS.items():
        buk = build(forge, work, name, edit)
        r = verify(forge, work, buk, base)
        found = sorted(set(classifications(r, [])))
        failed = [c["name"] for c in r["record"]["checks"] if c["result"] != "pass"]
        codes = sorted({f.get("code", "") for c in r["record"]["checks"] if c["result"] != "pass" for f in c["findings"]})
        as_stated = r["status"] == status and (change is None or change in found)
        ok = ok and as_stated
        print("%s — %s\n    upgrade %s; breaking changes %s; failed checks %s %s%s" % (
            name, what, r["status"], found, failed, codes, "" if as_stated else "   <-- NOT AS STATED IN THE REPORT"))
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()

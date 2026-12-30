#!/usr/bin/env python3
"""Seeded defects for the measurement of DEC-148 item 5 (VER-SCN-4550 step 4).

Each mutation is one typical AI mistake in the expense Buk of the AI trial
(verify/reports/buk-trial-expense/expense/). `apply` copies the Buk to a new
directory and applies exactly one mutation there; the source Buk is never changed.

A mutation is a list of edits (file, old text, new text). The old text must occur
exactly once in its file, so that a mutation that no longer fits the Buk fails loudly
instead of doing nothing.

A mutation may carry a probe: a test that states the right behaviour (`probe`), or the
name of a check of `forge verify` that must be ok on the packed Buk (`probe_verify`).
`run.py --probes` uses it to show that a defect the Buk's own tests let through is real:
the probe fails on the mutated Buk. A probe is never part of the measurement itself.

Usage:
  mutations.py list
  mutations.py apply <buk dir> <mutation id> <new dir> [--probe]
  mutations.py diff <buk dir> <mutation id>
"""
import difflib
import pathlib
import re
import shutil
import sys

MODEL = "model/expense.yaml"
LOGIC = "logic/expense.yaml"
ACCESS = "sheets/access.yaml"
T_ACCESS = "tests/access.yaml"
PROBE_FILE = "tests/zz_probe.yaml"

DESK = "e0000001-0000-4000-8000-000000000002"

# The policy block that permits workflow.start (sheets/access.yaml), up to the next object.
WORKFLOW_START = re.compile(
    r"  - object_id: e0000001-0000-4000-8000-0000000000a5\n.*?(?=  - object_id: )", re.S)

# The condition of the policy expense-claim-ports.
CLAIM_PORTS_WHEN = (
    'when { (principal in UBOS::Role::"expense.employee" || principal in UBOS::Role::"expense.finance")\n'
    '        && (resource is UBOS::Branch\n'
    '        || (resource is UBOS::Model::ExpenseClaim && (principal in UBOS::Role::"expense.finance"\n'
    '        || (resource has claimant && resource.claimant == context.principal) || (resource has manager && resource.manager == context.principal)))) };'
)

# Set-up shared by the probes of kind buk: two departments, their staff, on the fixed clock.
BUK_SETUP = """\
      - {do: call, as: "did:example:adam", role: expense.admin, target: %(desk)s, port: add_department, params: {name: Sales, manager: "did:example:ines"}}
      - {do: call, as: "did:example:adam", role: expense.admin, target: %(desk)s, port: assign_staff, params: {person: "did:example:chen", department: Sales}}
      - {do: call, as: "did:example:adam", role: expense.admin, target: %(desk)s, port: assign_staff, params: {person: "did:example:fay", department: Sales}}
""" % {"desk": DESK}

# Set-up shared by the probes of kind scenario on the installed fixture (policies asked).
SCN_SETUP = """\
      - {op: create_branch, input: {name: feature/p, from: main}}
      - {op: execute, input: {ctx: {principal: "did:example:adam", role: expense.admin}, branch: feature/p, target: %(desk)s, port: add_department, params: {name: Sales, manager: "did:example:ines"}}}
      - {op: execute, input: {ctx: {principal: "did:example:adam", role: expense.admin}, branch: feature/p, target: %(desk)s, port: assign_staff, params: {person: "did:example:chen", department: Sales}}}
      - {op: execute, label: c, input: {ctx: {principal: "did:example:chen", role: expense.employee}, branch: feature/p, target: %(desk)s, port: submit, params: {spent_on: "2027-03-10", amount: "40", category: meals, description: Lunch, invoice_number: P-1}}, expect: {match: subset, result: {result: {levels: 1}}}}
""" % {"desk": DESK}


def buk_probe(steps):
    return ("tests:\n  - name: probe\n    kind: buk\n    clock: \"2027-03-15T08:00:00.000000Z\"\n    steps:\n"
            + BUK_SETUP + steps)


def scn_probe(steps):
    return ("tests:\n  - name: probe\n    kind: scenario\n    fixture: installed\n"
            "    clock: \"2027-03-15T08:00:00.000000Z\"\n    steps:\n" + SCN_SETUP + steps)


MUTATIONS = [
    {
        "id": "M01", "title": "typo in the field name of a validation rule",
        "edits": [(MODEL, 'rule: "this.amount > 0"', 'rule: "this.amout > 0"')],
    },
    {
        "id": "M02", "title": "syntax error in a guard (`&&` of the policy language)",
        "edits": [(MODEL, 'guards: ["this.level == 1", "ctx.principal == this.manager"]',
                   'guards: ["this.level == 1 && ctx.principal == this.manager"]')],
    },
    {
        "id": "M03", "title": "misspelt class key `validation:`",
        "edits": [(MODEL, "    validations:\n      - name: amount_positive",
                   "    validation:\n      - name: amount_positive")],
        # the right behaviour: the class refuses an amount of 0 whoever writes it
        "probe": buk_probe("""\
      - do: commit
        changes:
          - {op: create, class: ExpenseClaim, object_id: e0000001-0000-4000-8000-0000000000f2, slug: probe-direct, body: {spent_on: "2027-03-10", amount: "0", category: meals, description: Direct, invoice_number: Z-1, invoice_key: Z-1, claimant: "did:example:chen", department: Sales, manager: "did:example:ines", submitted_on: "2027-03-15", levels: 1, level: 1}}
        error: RULE.VALIDATION_FAILED
"""),
    },
    {
        "id": "M04", "title": "port `states` names a state the lifecycle does not have",
        "edits": [(MODEL, "states: [submitted, approved]\n        guards: [\"ctx.principal == this.claimant\"]",
                   "states: [submitted, accepted]\n        guards: [\"ctx.principal == this.claimant\"]")],
    },
    {
        "id": "M05", "title": "port `transition` that the lifecycle does not have",
        "edits": [(MODEL, "ui: {label: 财务驳回 Reject (finance)}\n        states: [submitted]\n        transition: reject",
                   "ui: {label: 财务驳回 Reject (finance)}\n        states: [submitted]\n        transition: reject_finance")],
    },
    {
        "id": "M06", "title": "typo in the lifecycle URI (the name instead of the slug)",
        "edits": [(MODEL, 'lifecycle: "ubos://acme/Lifecycle/expense-claim"',
                   'lifecycle: "ubos://acme/Lifecycle/expense.claim"')],
    },
    {
        "id": "M07", "title": "`this.amout` in the logic",
        "edits": [(LOGIC, "'this.level + 1', 'null', 'this.amount',", "'this.level + 1', 'null', 'this.amout',")],
    },
    {
        "id": "M08", "title": "`params.x` that the port does not declare",
        "edits": [(LOGIC, "set: {manager: 'trim(text(params.manager))'}", "set: {manager: 'trim(text(params.new_manager))'}")],
    },
    {
        "id": "M09", "title": "expression error inside the args of a `do`",
        "edits": [(LOGIC, """invoice_key: 'concat(this.invoice_key, "#rejected#", self_id)'""",
                   """invoice_key: 'concat(this.invoice_key, "#rejected#", self_id'""")],
    },
    {
        "id": "M10", "title": "expression error inside the details of a `fail`",
        "edits": [(LOGIC, """(there is no such department)", details: {fields: '["department"]'}}]""",
                   """(there is no such department)", details: {fields: '["department]'}}]""")],
    },
    {
        "id": "M11", "title": "capability the logic uses is missing from `forge.toml`",
        "edits": [("forge.toml", 'capabilities = ["read", "search", "commit", "run"]',
                   'capabilities = ["read", "search", "commit"]')],
        # the right behaviour: the check `capabilities` of `forge verify` on the packed Buk is ok
        "probe_verify": "capabilities",
    },
    {
        "id": "M12", "title": "the policy for `workflow.start` is removed",
        "edits": [(ACCESS, WORKFLOW_START, "")],
    },
    {
        "id": "M13", "title": "port policy without the row condition (the leak of the trial)",
        "edits": [(ACCESS, CLAIM_PORTS_WHEN,
                   'when { principal in UBOS::Role::"expense.employee" || principal in UBOS::Role::"expense.finance" };')],
    },
    {
        "id": "M14", "title": "row condition on a port policy without the branch alternative (the denial of the trial)",
        "edits": [(ACCESS, "        && (resource is UBOS::Branch\n        || (resource is UBOS::Model::ExpenseClaim",
                   "        && ((resource is UBOS::Model::ExpenseClaim")],
    },
    {
        "id": "M15", "title": "test step names its person with `as:`, which `execute` ignores",
        "edits": [(T_ACCESS,
                   '- {op: execute, input: {ctx: {principal: "did:example:dana", role: expense.employee}, branch: feature/t, target: {"$ref": "c/result/claim"}, port: status}, expect: {error_code: IAM.NOT_FOUND}}',
                   '- {op: execute, as: "did:example:dana", input: {ctx: {role: expense.employee}, branch: feature/t, target: {"$ref": "c/result/claim"}, port: status}, expect: {error_code: IAM.NOT_FOUND}}')],
        # the right behaviour: a step `as:` the claimant runs as the claimant, who gets the state
        "probe": scn_probe("""\
      - {op: execute, as: "did:example:chen", input: {ctx: {role: expense.employee}, branch: feature/p, target: {"$ref": "c/result/claim"}, port: status}, expect: {match: subset, result: {result: {state: submitted}}}}
"""),
        "probe_on_original": False,
    },
    {
        "id": "M16", "title": "`sum` of an empty list used as a number",
        "edits": [(LOGIC, '"paid": sum(filter(items, x -> x.department == t), x -> x.state == "paid" ? decimal(x.amount) : decimal("0"))})',
                   '"paid": sum(filter(items, x -> x.department == t and x.state == "paid"), x -> decimal(x.amount))})')],
    },
    {
        "id": "M17", "title": "missing null check on an optional parameter (three-valued logic)",
        "edits": [(LOGIC, """if: 'params.reason is null or trim(text(params.reason)) == ""'""",
                   """if: 'trim(text(params.reason)) == ""'""")],
    },
    {
        "id": "M18", "title": "class key names a field the class does not have",
        "edits": [(MODEL, "keys: [[invoice_key]]", "keys: [[invoice_no]]")],
    },
    {
        "id": "M19", "title": "misspelt port member `guard:`",
        "edits": [(MODEL, 'guards: ["ctx.principal != this.claimant"]', 'guard: ["ctx.principal != this.claimant"]')],
    },
    {
        "id": "M20", "title": "typo of a field name inside a query string built at run time",
        "edits": [(LOGIC, """where: 'concat("this.invoice_key == \\"", nk, "\\"")'""",
                   """where: 'concat("this.invoice_no == \\"", nk, "\\"")'""")],
    },
]

BY_ID = {m["id"]: m for m in MUTATIONS}


def mutate_text(text, old, new, where):
    """One edit; the old text (a string or a compiled pattern) must occur exactly once."""
    if isinstance(old, re.Pattern):
        found = old.findall(text)
        if len(found) != 1:
            raise SystemExit(f"{where}: pattern occurs {len(found)} times, expected 1")
        return old.sub(new, text, count=1)
    n = text.count(old)
    if n != 1:
        raise SystemExit(f"{where}: text occurs {n} times, expected 1: {old[:70]!r}")
    return text.replace(old, new)


def apply(buk, mutation_id, dest, probe=False):
    """Copy the Buk `buk` to the new directory `dest` and apply one mutation there.

    `mutation_id` None copies the Buk unchanged. With `probe`, the probe test of the
    mutation is added as tests/zz_probe.yaml."""
    buk, dest = pathlib.Path(buk), pathlib.Path(dest)
    if dest.exists():
        raise SystemExit(f"{dest} exists")
    shutil.copytree(buk, dest)
    m = BY_ID[mutation_id] if mutation_id else None
    if m:
        for file, old, new in m["edits"]:
            path = dest / file
            path.write_text(mutate_text(path.read_text(encoding="utf-8"), old, new, f"{m['id']} {file}"),
                            encoding="utf-8")
    return dest


def add_probe(dest, mutation_id):
    (pathlib.Path(dest) / PROBE_FILE).write_text(BY_ID[mutation_id]["probe"], encoding="utf-8")


def diff(buk, mutation_id):
    buk = pathlib.Path(buk)
    out = []
    for file, old, new in BY_ID[mutation_id]["edits"]:
        before = (buk / file).read_text(encoding="utf-8")
        after = mutate_text(before, old, new, f"{mutation_id} {file}")
        out += difflib.unified_diff(before.splitlines(), after.splitlines(), file, file, lineterm="", n=0)
    return "\n".join(out)


def main(argv):
    if len(argv) == 2 and argv[1] == "list":
        for m in MUTATIONS:
            print(m["id"], m["title"])
    elif len(argv) in (5, 6) and argv[1] == "apply":
        dest = apply(argv[2], argv[3], argv[4])
        if "--probe" in argv[5:]:
            add_probe(dest, argv[3])
        print(dest)
    elif len(argv) == 4 and argv[1] == "diff":
        print(diff(argv[2], argv[3]))
    else:
        raise SystemExit(__doc__)


if __name__ == "__main__":
    main(sys.argv)

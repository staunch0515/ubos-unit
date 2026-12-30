# Working agreement for this Buk project

This file tells an AI coding assistant how to work in this folder. It is plain Markdown
with no tool-specific syntax: keep it as `CLAUDE.md`, or copy it unchanged to `AGENTS.md`
for tools that read that name. A person can follow it as well.

This project is a **Buk**: a business package for UBOS, written as YAML in a Forge
project. The kernel of UBOS runs it. Replace the three values below, then leave the rest.

- Project: `<name of the Buk>`
- Developer kit: `<path of the unpacked kit>` (called `$KIT` below; `$KIT/bin` is on the `PATH`)
- Requirement: `docs/requirement.md` (the owner's text; never edit it without being asked)

## 1. Read before you write

Before the first change in a session, read from the reference of the kit, `$KIT/reference/`:

1. `README.md` and `00-overview.md` — what the kernel does and what a Buk does;
2. `12-pitfalls-and-limits.md` — complete, every time;
3. `13-recipes.md` and the example folders it names under `examples/` — find the recipes
   closest to the requirement and read their files;
4. the chapter of whatever you are about to write: `01-forge-toml.md`, `02-model.md`,
   `03-lifecycles.md`, `04-access.md`, `05-approvals-and-workflows.md`, `06-logic.md`,
   `07-seed.md`, `08-tests.md`, `09-upgrades.md`, `10-external-interfaces.md`,
   `11-errors.md`; and `14-generated-ui.md` before you choose labels, design an approval
   or show the result — it says what people will see;
5. `appendix-b-keyword-index.md` whenever you are unsure of a keyword: it lists every
   keyword Forge and the kernel accept, with the section that explains it.

Use only keywords, functions, capabilities and error codes that the reference or an
example shows. A keyword that is not in `appendix-b-keyword-index.md` is not accepted.
If you need something you cannot find there, it does not exist: say so and propose
another way. Never guess a keyword.

`forge new` wrote a sample: one class `<Name>Item` in `model/`, `seed/sample.yaml` and a
test in `tests/`. They are not part of this Buk. Replace the model, delete the sample
seed and the sample test, and set `version`, `description`, `licence` and `capabilities`
in `forge.toml` (`00-overview.md`, section 3.1) before the first rule.

## 2. Restate the requirement and ask about gaps

Before you design anything, write back in plain words what you understood, as numbered
rules (`R1`, `R2`, …), one sentence each, and ask about what the requirement leaves open.
Ask everything at once, give a suggested default with each question, and wait for the
answers. Typical gaps:

- **Who.** Which roles exist? Who is "the manager" of a person — a role, or a named
  person per object or per department? May one person hold two roles?
- **Limits.** Is "up to 500" including 500? Which currency? May an amount be zero or
  negative?
- **Who sees what.** Own records only? Those of a department — how is the department of a
  person known, and who keeps that list? When a department gets another manager, does the
  new one see the old records? Do approvers still see a record after they decided?
- **States.** What can be changed after submission, after approval, after payment? Can a
  request be withdrawn, and until when? What happens to a rejected one?
- **Refusals.** What is "the same" (same number and same vendor? ignoring case and
  blanks?)? What should the person read when something is refused?
- **Time.** Which time zone do dates mean? (The generated user interface shows UTC.) Does
  anything expire or escalate?
- **Approvals.** May the requester approve the own request? (The kernel never lets them.)
  What if the approver is the requester, or nobody is named?
- **Reports.** Per month of which date — submitted, approved or paid? Which states count?

## 3. Propose a design and wait

Then propose, in one message, and wait for the owner's confirmation before writing files:

- the **classes** with their fields, types and keys;
- the **ports** of each class: name, command or query, parameters, permission;
- the **states** and transitions of each lifecycle, and the fields that are read-only in
  each state;
- the **roles**, and the **policies** in words: who may call which port, who reads what —
  and for every "sees only …" rule, each way the rows are reached: reading, every port
  of the object, every list port (`04-access.md`, section 6, "Rows");
- the **approvals**: on which step object, approved by whom, and which fields of the
  step object the approver sees in the inbox;
- the **table of rules and tests** (section 6): for every rule `Rn` the test that will
  prove it;
- which recipes you start from, and anything the requirement asks for that UBOS does not
  do today (`12-pitfalls-and-limits.md`, section "Current limits").

## 4. Never implement what the kernel does

Do not write code, classes or fields for any of these. Declare them.

| Do not build | Declare instead |
|---|---|
| an approval flow, an "approved by" list, a check that the requester is not the approver | a `GovernanceSheet` with `approvals` on a step object, a workflow that asks (`defer: true`) |
| a history or audit table, "changed by" and "changed at" fields | nothing: the kernel keeps the history of every object |
| permission checks in logic (`if ctx.role == …`) | the `permission` of a port and `Policy` objects; a guard for "the person this object names" |
| locks, counters, version fields for concurrent writes | `serializable: true` and `retryable: true` on the function; `keys` on the class |
| status flags and "is locked" fields | a `Lifecycle` with `states`, `transitions`, `field_rules`; `states` and `transition` of a port |
| pages, forms, menus, an inbox | labels, descriptions and `ui` annotations; the user interface is generated |
| arithmetic on floats or on texts | `type: decimal`, `decimal(…)`, `type: date`, `type: instant` |
| a REST or other API layer | nothing: every port is served over UBTP and REST |

If you catch yourself writing a loop that checks who may do something, or a field that
records who approved, stop and reread `00-overview.md`, section 1.

**One thing the kernel does not do: check the parameters of a port.** BPA 1.0 does not
validate port parameters against their declaration — a `required` parameter may be
absent (`null`), a value may have another type than declared, `constraints` of a
parameter are not applied (`12-pitfalls-and-limits.md`, P-3). So every port function
checks, before anything else, each parameter its logic computes or compares with, and
refuses with `fail` and a named reason; and it tests an optional value with `is null`
before it uses it (P-2). What is written into a field is checked by the constraints and
validations of the class. Write a test that calls each port without each parameter.

## 5. After every change: check, test, fix

After every change of a file, run both, in this order, and read the whole output:

```
forge check
forge test
```

- `forge check` must end with `0 findings, 0 errors`.
- `forge test` must end with `n of n tests passed on memory`, and `n` must be the number
  of tests you wrote (a test file that does not parse is left out without a failure).
- If either fails, fix the cause and run both again. Do not go on to the next rule while
  something is red. Do not weaken or delete a test to make it pass; if a test is wrong,
  say why before you change it.
- Do not report work as done without having run both after the last change. Quote the
  last line of each in your report.

Work in small steps: one rule, its test, green, then the next.

## 6. Every business rule becomes a shipped test

- Every rule `Rn` has at least one scenario of `kind: buk` in `tests/shipped.yaml` that
  shows the rule working **and** the refusal when it is broken (the error code).
- **Access rules are not tested by shipped tests.** A shipped scenario (`kind: buk`)
  runs without access control: it does not enforce the policies, so a step that expects
  `IAM.DENIED` for a person without the role simply succeeds
  (`12-pitfalls-and-limits.md`, P-18). Rules about who may call or read what are tested
  in `tests/access.yaml`, a test of `kind: scenario` with `fixture: installed`, which is
  not shipped:
  - `authorize` for one decision (`{principal, role, action, resource}`, expecting
    `allow: true` or `allow: false`) — also for a direct write of each class;
  - `execute` for a port call as a principal with a role (`ctx: {principal, role}`), on
    a feature branch made with `create_branch` (unverified logic does not run on
    `main`).

  Copy the form from `examples/c-own-rows/tests/access.yaml`; `04-access.md`, section 7,
  explains it. Write at least one permitted call per role and one refused call without
  the role; a caller who may not read the object gets `IAM.NOT_FOUND`, not `IAM.DENIED`.
- **For every access rule, write the negative test that would catch a leak through a
  port or a query.** "X does not see Y" is not proved by a refused `read` alone. As a
  person who must not see the object, also (a) `execute` **every port of the object**
  and expect `IAM.NOT_FOUND`, (b) `execute` every list port and expect the exact list
  without the row, (c) `query` the class and expect the exact rows. A row rule on `read`
  does not close a port: the port's permission needs the same condition, together with
  `resource is UBOS::Branch ||` (P-31), and a list port selects for its caller in its
  logic. For an approval by a role, `authorize` the action `approve` on the step object
  with `allow: false` for everybody who must not find it in the inbox (P-35). Check
  each negative test once by breaking the rule on purpose and seeing it fail.
- In an `execute` step the caller is `ctx: {principal: …, role: …}`; `as:` on the step
  or `principal` in the input name the same caller, and two forms that differ are a test
  error. `authorize` alone does not prove that a port can be called: call it.
- The installed fixture decides as a Server with `--access policy`: a step a principal
  makes needs the policy that permits it, the named permissions included
  (`workflow.start` for a `start_workflow` step). A Buk without any policy permits
  nothing but to the role `admin` (`04-access.md`, section 7).
- Put the rule number in a comment above the steps that prove it.
- Keep this table in `docs/rules.md` up to date with every change, and show it to the
  owner at the end:

  | Rule | Requirement (one sentence) | Test file | Test | Steps prove |
  |---|---|---|---|---|
  | R1 | Employees submit expenses in their own name | `tests/shipped.yaml` | `expense-submit` | accepted; stored requester is the caller |

A rule without a row, or a row without a passing test, is not done.

## 7. Keys

- Use the demonstration keys of the kit (`$KIT/examples/rooms/keys/`) for development
  only. They are published; never use them for anything a real Server installs.
- Never create, print, commit or ask for a real signing key. Signing a release is the
  owner's step.
- Never put passwords, tokens or keys into the project.

## 8. Show the result on a development Server

When all tests are green and the owner wants to see it, from the project folder:

```
forge pack
forge sign dist/<name>-<version>.buk --key "$KIT/examples/rooms/keys/demo-publisher.key" \
    --publisher dist/publisher.json
forge verify dist/<name>-<version>.buk --publishers dist/publisher.json \
    --key "$KIT/examples/rooms/keys/demo-verifier.key" --did did:web:verifier.dev.example \
    --verifier dist/verifier.json
```

Start a fresh development Server (it keeps everything in memory; never expose it), in the
background or in a second terminal, and install:

```
"$KIT/bin/ubos-server" --memory --preset dev --admin admin:dev-password --web "$KIT/web"
ubos-dev-install dist/<name>-<version>.buk
```

The Buk ships policies, so `admin` sees no class. Create one person per role and give the
owner their user names (`$KIT/reference/14-generated-ui.md`, section 1, has the
commands).

**Walk the main path in a browser before you declare the Buk done. `forge test` cannot
see problems of the user interface**: an approval in the inbox of the wrong person, a
card that does not show what the approver decides on, an action nobody can reach, a
refusal a user cannot read. Follow `$KIT/reference/14-generated-ui.md`, section 10 —
every step of the requirement as the person who does it, each approval also as a person
who must not see it. If you can drive a browser, do the walk yourself and report what
each screen showed; if you cannot, say so plainly and give the owner the list of steps
to walk — do not report the Buk as done on green tests alone. Mind the known defect of
the web client (P-38: a refusal can vanish from a form).

Then tell the owner: open `http://127.0.0.1:8080/app/`, sign in as each person, and what
to try for each rule. Stop the Server when the owner is done.

A changed Buk is installed again as a new version: raise `version` in `forge.toml` first.

## 9. Boundaries

- Change files of this project only. Never change the kit, the reference or the examples.
- Do not add a tool, a language or a dependency: a Buk is YAML checked by `forge`.
- If the requirement needs something the reference says UBOS does not do, say so and
  propose the nearest thing that works. Do not work around it silently.
- When the requirement changes, update `docs/rules.md` and the tests first, then the Buk.

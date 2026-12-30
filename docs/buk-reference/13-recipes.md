# 13. Recipes

Nine small patterns in eight Buks. Each is a complete Buk under `examples/c-<name>/` that passes
`forge check` and `forge test` — in memory and on PostgreSQL — and `forge pack`,
`forge sign` and `forge verify`. Copy the folder that is closest to the requirement and
change it; do not start from an empty file.

| # | Recipe | Folder | Shows |
|---|---|---|---|
| 1 | [A request form with one approval](#1-a-request-form-with-one-approval) | `examples/c-request/` | step object, approval rule by a person, workflow that asks, roles |
| 2 | [A booking with a conflict check](#2-a-booking-with-a-conflict-check) | `examples/c-booking/` | one function shared by the rule and the calendar; `serializable`, `retryable` |
| 3 | [Two-level approval by an amount threshold](#3-two-level-approval-by-an-amount-threshold) | `examples/c-two-level/` | a chain of step objects; a rule by a person and a rule by a role |
| 4 | [Lock after a final state, and a "paid" step by a role](#4-lock-after-a-final-state-and-a-paid-step-by-a-role) | `examples/c-lock-and-pay/` | `field_rules`, `states` of a port, a permission one role holds |
| 5 | [A monthly summary query](#5-a-monthly-summary-query) | `examples/c-monthly-summary/` | query ports that group and sum exact decimals; a result shown as a table |
| 6 | [A duplicate guard](#6-a-duplicate-guard) | `examples/c-duplicate-guard/` | `keys` as the guarantee, a query as the message |
| 7 | [Header and lines](#7-header-and-lines) | `examples/c-header-and-lines/` | a reference to another class; totals on the header |
| 8 | [Own rows, the department's rows, all rows](#8-own-rows-the-departments-rows-all-rows) | `examples/c-own-rows/` | a row condition on `read`, on the ports of the object and in the list ports; the negative tests that catch a leak |
| 9 | [Departments and managers](#9-departments-and-managers) | `examples/c-own-rows/` | a directory kept by an administrator; the manager looked up and written onto the record; what a change of manager does |

How to run one:

```
forge check examples/c-request
forge test examples/c-request
forge test examples/c-request --backend postgres --database "host=127.0.0.1 user=u dbname=d"
```

Conventions of all of them:

- The Buk is built for the VAE authority `acme` (`vae = "acme"` in `forge.toml`); the
  canonical URIs in the model name it (`ubos://acme/Lifecycle/…`).
- People are principals: a requester or an approver is a DID held in a field of
  `type: text`. The requester is always the caller (`ctx.principal`); no port takes a
  requester as a parameter.
- Objects are created by a command port of one object the Buk ships in `seed/` (the
  "desk", "book" or "register"), so that every write runs the checks
  ([chapter 12](12-pitfalls-and-limits.md), P-28).
- Every port function starts with `read.get` of `self_id` (P-6).
- A refusal the user has to understand is a `fail` with a registered error code and a
  message that starts with the business name of the reason (`"car_taken: …"`).
- `tests/shipped.yaml` holds the scenarios the Buk ships (`kind: buk`): one or more per
  business rule. `tests/access.yaml` and `tests/concurrency.yaml` are tests of
  `kind: scenario` on the installed fixture: who may do what, and submissions at the same
  moment (P-18). The rule numbers in the tables below (`R1`, `B2`, …) are written in the
  comments of the tests.

---

## 1. A request form with one approval

**Requirement.** Employees ask for equipment. Each request is decided by the approver of
the organisation: approved, or rejected with a reason. The requester never decides the own
request. Only an administrator names the approver. People read the requests they made or
decide.

**Files** (`examples/c-request/`).

| File | Content |
|---|---|
| `model/request.yaml` | `RequestDesk` (ports `set_approver`, `submit`, `my_requests`), `EquipmentRequest` (ports `approve`, `reject`), `RequestDecision` (port `grant`) |
| `logic/request.yaml` | the asset `request.logic` |
| `sheets/lifecycle.yaml` | `submitted` → `approved` or `rejected` |
| `sheets/approval.yaml` | the governance sheet and the workflow that asks |
| `sheets/access.yaml` | the roles `request.user` and `request.admin` as six policies |
| `seed/desk.yaml` | the one desk |
| `tests/shipped.yaml`, `tests/access.yaml` | 2 shipped scenarios, 1 access test |

**Key lines.**

The approval rule, in `sheets/approval.yaml`. It is on the step object, because a rule
selects objects and not one port (P-10); `approvers` is an expression over the object:

```yaml
source: 'RequestDecision { approvals: {count: 1, approvers: "this.approver"}; }'
```

The workflow that asks. `defer: true` makes the call of `grant` a pending change for the
approver instead of running it (P-11):

```yaml
steps:
  ask: {type: action, target_expr: params.decision, port: grant, defer: true, next: done}
  done: {type: end}
```

`submit` creates the request and its decision object and starts the workflow:

```yaml
- do: run.workflow
  args:
    definition: '"c0000001-0000-4000-8000-000000000042"'
    variables: {decision: 'd.object_id'}
```

`grant` is what the approver approves. Its changes are stored when the approval is asked
for and applied when it is given; the nested call approves the request in that commit:

```yaml
grant:
  params: []
  body:
    - {do: read.get, args: {target: 'self_id'}, as: d}
    - {do: commit.update, args: {target: 'self_id', set: {outcome: '"granted"'}}}
    - {do: run.port, args: {target: 'this.request', port: '"approve"', params: {}}}
    - {return: '"granted"'}
```

`grant` is guarded so that only the requester asks and only while the decision is open,
and annotated so that the inbox offers the port `reject` of the request in place of the
kernel's rejection (P-13):

```yaml
ui: {hidden: true, approval: {object: request, reject: reject}}
guards: ['this.outcome == "open"', "ctx.principal == this.requester"]
```

`EquipmentRequest.approve` has the permission `request.internal`, which no policy grants,
and checks itself that the decision is granted (P-22). `reject` ends the decision object,
which invalidates the pending change (P-14).

What the Buk does **not** contain: no check that the approver is not the requester of the
approval, no list of who approved, no history table, no inbox. The kernel does these.

**Tests.**

| Rule | Proved by |
|---|---|
| R1 a request is stored in the name of the caller and waits | `request-approved`: `submit`, the `read` of the request, `my_requests` |
| R2 only the approver named approves; never the requester, never a third person | `request-approved`: two `approve` steps with `error: IAM.DENIED`, then the approver; `request-access`: the same on the pending change of the workflow |
| R3 an approved request is final | `request-approved`: `reject` answers `FLOW.PORT_UNAVAILABLE` |
| R4 the approver rejects, with a reason; nobody else does | `request-rejected`: `FLOW.GUARD_FAILED` for the requester, `RULE.VALIDATION_FAILED` without a reason, then `rejected` |
| R5 a rejected request cannot be approved | `request-rejected`: the `approve` step answers `FLOW.TRANSITION_NOT_ALLOWED` |
| R6 without an approver nobody can be asked; the approver submits nothing | `request-approved`: `RULE.NO_MATCH`; `request-rejected`: `RULE.VALIDATION_FAILED` |
| R7 only the administrator names the approver | `request-access`: `IAM.DENIED` for `request.user` |
| R8 people read the requests they made or decide | `request-access`: four `read` steps, two of them `IAM.NOT_FOUND` |

---

## 2. A booking with a conflict check

**Requirement.** People book a pool car for a slot. Two bookings of one car never overlap;
a slot that starts when another ends is fine. The calendar of a car lists its bookings of
a range of days. The driver may cancel, which frees the slot.

**Files** (`examples/c-booking/`): `model/carpool.yaml` (`Car` with `book` and
`calendar`, `CarBooking` with `cancel`), `logic/carpool.yaml`, `sheets/lifecycle.yaml`
(`booked` → `cancelled`), `seed/cars.yaml` (two cars), `tests/shipped.yaml` (2 scenarios),
`tests/concurrency.yaml`. The Buk ships no policy: who may do what is not part of this
recipe.

**Key lines.**

One function, `held`, answers "which bookings of this car hold a slot that overlaps
[lo, hi)". Both the rule of `book` and the query `calendar` call it, so a slot the
calendar shows as free is one the rule accepts. It is not exported; port functions reach
it with `call`:

```yaml
held:
  params: [car, lo, hi]
  body:
    - do: search.query
      args:
        query:
          from: '"CarBooking"'
          where: >-
            concat("this.car_id == \"", params.car, "\" and this.start < t'", text(params.hi), "' and this.end > t'", text(params.lo), "'")
          limit: 1000
      as: found
```

The `where` of a query is a text the logic builds: `t'…'` is an instant literal, and two
slots overlap when each starts before the other ends. The loop that follows reads each
booking and keeps those in the state `booked`.

The rule in `book`:

```yaml
book:
  params: [purpose, start, end]
  serializable: true
  retryable: true
  body:
    …
    - {call: held, args: ['self_id', 'params.start', 'params.end'], as: taken}
    - if: 'count(taken, x -> true) > 0'
      then: [{fail: RULE.INVARIANT_VIOLATED, message: "car_taken: a booking of the car is in the way", details: {slots: 'map(taken, x -> {"start": x.start, "end": x.end})', fields: '["start", "end"]'}}]
```

`serializable: true` and `retryable: true` are the whole concurrency control. What the
function read — the query and the bookings it found — is compared again at its commit; a
submission that another one overtook runs again, finds the other booking and is refused.
Do not add a lock object or a counter.

Before the rule, `book` checks that both parameters are instants (P-3), that the start is
before the end and that it is later than `now()`. The calendar turns its two days into
the range of instants [first instant of `from_day`, first instant after `to_day`) and
calls `held`.

**Tests.**

| Rule | Proved by |
|---|---|
| B1 every kind of overlap is refused | `carpool-overlap`: four `book` steps with `RULE.INVARIANT_VIOLATED` (at the end, at the start, inside, covering) |
| B2 touching slots and another car are accepted | `carpool-overlap`: three accepted `book` steps |
| B3 the calendar lists what the rule sees, ordered by start | `carpool-overlap`: the `calendar` steps, before and after |
| B4 only the driver cancels; a cancelled booking frees its slot | `carpool-overlap`: `FLOW.GUARD_FAILED`, `cancelled`, then a booking inside the freed slot |
| B5 a slot is two instants, the start before the end and in the future | `carpool-slots` |
| B6 of eight submissions of one slot at once, one is accepted | `carpool-concurrent` (`concurrent: 8`, `expect: {ok: 1, errors: {RULE.INVARIANT_VIOLATED: 7}}`) |

---

## 3. Two-level approval by an amount threshold

**Requirement.** Employees submit claims and name their manager. A claim up to USD 500 is
approved by the manager. Above that, the manager approves first, then somebody of
finance. Either may reject with a reason. Nobody approves the own claim. The claimant and
the manager read the claim; finance reads every claim.

**Files** (`examples/c-two-level/`): `model/claims.yaml` (`ClaimOffice` with `submit`,
`Claim` with `advance`, `reject` and `reject_as_finance`, `ClaimStep` with `grant`),
`logic/claims.yaml`, `sheets/lifecycle.yaml`, `sheets/approval.yaml` (one sheet, two
workflows), `sheets/access.yaml` (roles `claims.employee` and `claims.finance`),
`seed/office.yaml` (the limit, `500.00`), `tests/shipped.yaml` (3 scenarios),
`tests/access.yaml`.

**Key lines.**

The threshold is data: `submit` reads it from the office, so the organisation changes it
without a new version of the Buk. Amounts are compared as decimals:

```yaml
- {let: levels, value: 'decimal(params.amount) > this.limit ? 2 : 1'}
```

Two rules on one class, selected by a field of the object. Level 1 is decided by the
person the step names, level 2 by any holder of a role:

```yaml
source: >-
  ClaimStep[this.level == 1] { approvals: {count: 1, approvers: "this.approver"}; }
  ClaimStep[this.level == 2] { approvals: {count: 1, roles: ["claims.finance"]}; }
```

The chain. `grant` cannot create the next level itself, because its changes are computed
when the approval is asked for, not when it is given (P-12). So `grant` starts a second
workflow, which runs when the approval is applied and calls `advance` of the claim:

```yaml
grant:
  body:
    - {do: read.get, args: {target: 'self_id'}, as: s}
    - {do: commit.update, args: {target: 'self_id', set: {outcome: '"granted"'}}}
    - do: run.workflow
      args:
        definition: '"c0000003-0000-4000-8000-000000000043"'
        variables: {claim: 'this.claim'}
```

```yaml
advance:
  body:
    …
    - if: 'this.level < this.levels'
      then:
        - {call: ask, args: ['self_id', 'this.claimant', 'this.level + 1', 'null', 'this.amount', 'this.title'], as: step}
        - {return: '"submitted"'}
    - {do: commit.update, args: {target: 'self_id', set: {step: 'null'}}}
    - {do: commit.transition, args: {target: 'self_id', transition: '"approve"'}}
```

`ask` creates a `ClaimStep` for the level and starts the workflow `claims.approval`,
which asks for its approval as in recipe 1. The port `advance` declares `transition:
approve` although it makes the transition at the last level only — without the
declaration the transition is refused, and inside a workflow nobody sees that (P-7).

Rejection by two roles is two ports with two permissions over one function, because a
guard compares persons and a role is a matter of the policies (P-23):

```yaml
- name: reject
  permission: claims.decide
  guards: ["this.level == 1", "ctx.principal == this.manager"]
- name: reject_as_finance
  permission: claims.finance
  guards: ["this.level == 2", "ctx.principal != this.claimant"]
```

Who reads what is one policy: finance reads the classes; an employee reads a claim whose
`claimant` or `manager` is the caller (`resource.claimant == context.principal`). The
ports of a claim have guards that name the person (`reject`: the manager), so a
colleague gets nothing through them; a query port added to `Claim` would need the row
condition on its permission (recipe 8).

Two things are for the inbox of the web client, which `forge test` does not run
([chapter 05](05-approvals-and-workflows.md#inbox)).

The inbox lists the approval of level 2 — whose rule names a role — for everybody the
policies let `approve` the step. So the `approve` policy says what the rules say: finance
for the steps of level 2, a person for the step that names that person. With `approve`
open to every employee, the manager who had just decided level 1 found the approval of
finance in the inbox (P-35):

```yaml
source: >-
  permit(principal, action == UBOS::Action::"approve", resource is UBOS::Model::ClaimStep)
  when { (principal in UBOS::Role::"claims.finance" && resource has level && resource.level == 2)
  || (resource has approver && resource.approver == context.principal
  && (principal in UBOS::Role::"claims.employee" || principal in UBOS::Role::"claims.finance")) };
```

The card of an approval shows the step object, not the claim. So `ask` copies what the
approver decides on — the amount and the title of the claim — onto every step (P-36):

```yaml
fields: {claim: 'params.claim', claimant: 'params.claimant', amount: 'decimal(text(params.amount))', summary: 'params.summary', level: 'params.level', approver: 'params.approver', outcome: '"open"'}
```

For more levels, or a level chosen by more than one condition, keep the shape — one step
object per level, `advance` deciding what follows — and compute `levels` (or a list of
levels) at the submission.

**Tests.**

| Rule | Proved by |
|---|---|
| T1 a claim up to the limit (500.00 itself) needs the manager only | `claims-one-level`: `levels: 1`; after one approval `step` is empty and `reject` is `FLOW.PORT_UNAVAILABLE` |
| T2 a claim above the limit (500.01) needs the manager, then finance | `claims-two-levels`: after the first approval `level: 2` and a new open step; after the second the claim is final. `claims-access`: the second pending change of the workflow requires `roles: [claims.finance]`, and the claim ends in the state `approved` |
| T3 a rejection at either level ends the claim and its open approval | `claims-rejected`: `rejected` at level 1 and at level 2; the old pending change answers `FLOW.TRANSITION_NOT_ALLOWED` |
| T4 each level is decided by its approver only, never by the claimant | `claims-one-level`, `claims-two-levels`: four `approve` steps with `IAM.DENIED`; `claims-rejected`: the wrong port for the level is `FLOW.GUARD_FAILED`; `claims-access`: `reject_as_finance` by an employee is `IAM.DENIED` |
| T5 an amount is positive; nobody is the own manager | `claims-rejected`: two `RULE.VALIDATION_FAILED` |
| T6 the claimant, the manager and finance read a claim; another employee does not | `claims-access`: four `read` steps |
| T7 the policies let `approve` a step only its approver: at level 1 the manager it names, at level 2 finance | `claims-access`: six `authorize` steps for `approve` — `allow: false` for another employee and for finance at level 1, for the manager and the claimant at level 2 |
| T8 every step carries the amount and the summary of its claim | `claims-two-levels`: both steps read back with `amount: "500.01"`, `summary: Conference`; `claims-access`: the approver of each level reads them |

---

## 4. Lock after a final state, and a "paid" step by a role

**Requirement.** A clerk records a bill and may correct it while it is open. Once
released for payment, its vendor and amount are fixed. Only finance marks it paid, with
the reference of the transfer. A paid bill never changes.

**Files** (`examples/c-lock-and-pay/`): `model/bills.yaml` (`BillBook` with `record`;
`Bill` with `amend`, `remark`, `release`, `pay`), `logic/bills.yaml`,
`sheets/lifecycle.yaml`, `sheets/access.yaml` (roles `bills.clerk` and `bills.finance`),
`seed/book.yaml`, `tests/shipped.yaml` (1 scenario), `tests/access.yaml`.

**Key lines.**

The lock is in the lifecycle. `field_rules` names, per state, the fields nobody changes —
neither a port of the Buk nor a direct write:

```yaml
states: [open, released, paid]
initial: open
final: [paid]
transitions:
  - {name: release, from: [open], to: released}
  - {name: pay, from: [released], to: paid}
field_rules:
  open: {read_only: [recorded_by]}
  released: {read_only: [recorded_by, vendor, amount]}
  paid: {read_only: [recorded_by, vendor, amount, note, paid_by, paid_at, payment_reference]}
```

A port is available in the states it names, and makes the transition it names:

```yaml
- name: pay
  kind: command
  permission: bills.pay
  impl: bills.logic#pay
  states: [released]
  transition: pay
```

The logic contains no check of a state and no lock. `pay` writes who paid and when
together with the transition; after it the fields are read-only:

```yaml
- {do: commit.update, args: {target: 'self_id', set: {paid_by: 'ctx.principal', paid_at: 'now()', payment_reference: 'params.reference'}}}
- {do: commit.transition, args: {target: 'self_id', transition: '"pay"'}}
```

"Only finance" is one policy on the permission of the port:

```
permit(principal in UBOS::Role::"bills.finance", action == UBOS::Action::"bills.pay", resource);
```

`pay` checks its parameter itself: `required: true` of a port parameter is not enforced
by the kernel (P-3).

**Tests.**

| Rule | Proved by |
|---|---|
| L1 an open bill is amended by the person who recorded it | `bills-lock`: `FLOW.GUARD_FAILED` for another person, then `amended` |
| L2 a released bill keeps its vendor and amount; its note still changes | `bills-lock`: `amend` is `FLOW.PORT_UNAVAILABLE`, a direct update of `amount` is `FLOW.FIELD_RULE_VIOLATED`, `remark` works |
| L3 a paid bill keeps everything | `bills-lock`: `pay` and `remark` are `FLOW.PORT_UNAVAILABLE`, a direct update of `note` is `FLOW.FIELD_RULE_VIOLATED`, the last `read` shows the old note |
| L4 a bill is paid after its release, once, with a reference | `bills-lock`: `pay` of an open bill is `FLOW.PORT_UNAVAILABLE`; without a reference `RULE.VALIDATION_FAILED`; the `read` shows `paid_by`, `paid_at`, `payment_reference` |
| L5 only finance marks a bill paid; nobody writes a bill directly | `bills-access`: two `IAM.DENIED` for clerks, a direct update by finance `IAM.DENIED`, then `paid` |

---

## 5. A monthly summary query

**Requirement.** Departments record what they spend. For any month: the number of
records and the total per department, and the number and the total of the month.

**Files** (`examples/c-monthly-summary/`): `model/spend.yaml` (`SpendBook` with `record`
and the query ports `monthly_summary` and `monthly_total`, `SpendRecord`),
`logic/spend.yaml`, `seed/book.yaml`, `tests/shipped.yaml` (1 scenario). No lifecycle, no
policy.

**Key lines.**

A query port is `kind: query`: it reads and returns, and commits nothing. The month is
given by any day of it, so a generated form can start from today. The result is a list of
records of one shape, which a generated user interface shows as a table; `ui.result`
gives its columns, their order and their labels (P-8):

```yaml
- name: monthly_summary
  kind: query
  permission: spend.read
  impl: spend.logic#monthly_summary
  ui:
    defaults: {day: today}
    result:
      fields:
        - {name: department, label: Department, type: text}
        - {name: records, label: Records, type: integer}
        - {name: total, label: Total, type: decimal}
  params:
    - {name: day, label: Month of, description: Any day of the month, type: date, required: true}
```

The function `of_month` selects the records of the month with a query (`d'…'` is a date
literal). Both query ports call it, so the summary and the total are about the same
records:

```yaml
- {let: first, value: 'start_of_month(date(text(params.day)))'}
- {let: last, value: 'end_of_month(date(text(params.day)))'}
- do: search.query
  args:
    query:
      from: '"SpendRecord"'
      where: >-
        concat("this.spent_on >= d'", text(first), "' and this.spent_on <= d'", text(last), "'")
      limit: 1000
  as: found
```

The logic groups the records itself:

```yaml
- {call: of_month, args: ['params.day'], as: items}
- {let: departments, value: 'sort_by(distinct(map(items, x -> x.department)), d -> d)'}
- {return: 'map(departments, d -> {"department": d, "records": count(items, x -> x.department == d), "total": sum(filter(items, x -> x.department == d), x -> decimal(x.amount))})'}
```

The `sum` of an empty list is null, not 0 (P-37). The summary has a row only for a
department with records, so its sums are never empty; the total of a month can be:

```yaml
- {let: total, value: 'sum(items, x -> decimal(x.amount))'}
- {return: '{"month": …, "records": count(items, x -> true), "total": total is null ? decimal("0") : total}'}
```

`amount` is `type: decimal`, so the sums are exact; they are returned in the canonical
form (`"1300.3"`, P-5). What a `call` returns is untyped — an amount arrives as its
text — hence `decimal(x.amount)` before adding. The query reads at most 1000 records of a
month (P-9).

**Tests.**

| Rule | Proved by |
|---|---|
| S1 the summary has one row per department, ordered by department | `spend-summary`: the `expect` of March lists `Engineering`, then `Sales` |
| S2 it holds the records of the month only, its first and last day included | records on 1 and 31 March are counted, those of 28 February and 1 April are not; the summaries of February and April show them |
| S3 totals are exact | `0.10 + 0.20` is `"0.3"`; `1200.00 + 99.95 + 0.05` is `"1300"`; `monthly_total` of March is `"1300.3"` with 5 records |
| S4 a month without records has no rows and the total `"0"`; a day that is no date is refused | the summary and the total of May (`records: 0, total: "0"`); `MODEL.CONSTRAINT_VIOLATED` for `"May"` |

---

## 6. A duplicate guard

**Requirement.** The same invoice number of the same vendor is registered once. A second
registration is refused with a reason a person understands. Spelling does not get round
it: `inv-7` and ` INV-7` are the same number.

**Files** (`examples/c-duplicate-guard/`): `model/invoices.yaml` (`InvoiceRegister` with
`register`, `VendorInvoice`), `logic/invoices.yaml`, `seed/register.yaml`,
`tests/shipped.yaml` (1 scenario), `tests/concurrency.yaml`.

**Key lines.**

The guarantee is the business key of the class. The kernel refuses a second object with
the same key values (`MODEL.KEY_CONFLICT`), whoever writes it:

```yaml
- name: VendorInvoice
  keys: [[vendor_key, number_key]]
  fields:
    - {name: vendor, …}
    - {name: number, …}
    - {name: vendor_key, label: Vendor (key), description: "The vendor as it is compared: trimmed, in lower case", type: text, required: true, constraints: {min_length: 1}}
    - {name: number_key, label: Invoice number (key), description: "The invoice number as it is compared: trimmed, in upper case", type: text, required: true, constraints: {min_length: 1}}
```

A key compares the stored values as they are, so the class keeps what is compared in
fields of their own, and the logic fills them:

```yaml
- {let: vk, value: 'lower(trim(text(params.vendor)))'}
- {let: nk, value: 'upper(trim(text(params.number)))'}
```

The message is a query before the create. It finds the invoice in the way and refuses
with the business name and that invoice in the details:

```yaml
- if: 'count(found.items, x -> true) > 0'
  then: [{fail: RULE.INVARIANT_VIOLATED, message: "duplicate_invoice: this invoice number of the vendor is registered already", details: {existing: 'found.items[0]', fields: '["number"]'}}]
```

The function is `serializable` and `retryable`: of several registrations at the same
moment, the ones overtaken run again and get the same message.

Use the key alone when the kernel's `MODEL.KEY_CONFLICT` is message enough. Do not use
the query alone: a write that does not pass the port would not be checked.

**Tests.**

| Rule | Proved by |
|---|---|
| D1 the same number of the same vendor is refused | `invoices-duplicate`: `RULE.INVARIANT_VIOLATED` |
| D2 another amount, another case or blanks do not get round it | `invoices-duplicate`: `"northwind "`, `" inv-7"` refused |
| D3 another vendor or another number is accepted | `invoices-duplicate`: two accepted registrations |
| D4 a write that does not pass the port meets the key | `invoices-duplicate`: a `commit` step with `error: MODEL.KEY_CONFLICT` |
| D5 of eight registrations at once, one is accepted | `invoices-concurrent` |

---

## 7. Header and lines

**Requirement.** An order has a customer and lines (product, quantity, unit price). The
order shows the number of its lines and their total. Lines are added to and removed from
a draft; a placed order does not change; an order without lines cannot be placed.

A reference from one class to another is supported: a field of `type: reference` with
`constraints: {target_class: …}`. This recipe uses it for the link a person follows, and
an identifier beside it for the queries of the logic (P-30).

**Files** (`examples/c-header-and-lines/`): `model/orders.yaml` (`OrderBook` with
`open_order`; `PurchaseOrder` with `add_line`, `remove_line`, `lines`, `place`;
`OrderLine` with `remove`), `logic/orders.yaml`, `sheets/lifecycle.yaml` (order:
`draft` → `placed`; line: `active` → `removed`), `seed/book.yaml`, `tests/shipped.yaml`
(1 scenario).

**Key lines.**

The line points to its order twice, and its position is unique per order:

```yaml
- name: OrderLine
  keys: [[order_id, position]]
  fields:
    - {name: order, label: Order, description: The order, type: reference, required: true, constraints: {target_class: PurchaseOrder}}
    - {name: order_id, label: Order (identifier), description: Object identifier of the order, type: text, required: true}
```

`add_line` creates the line and updates the header in the same commit, so the header
never disagrees with its lines. `order.uri` is the reference, `self_id` the identifier:

```yaml
- do: commit.create
  args:
    class: '"OrderLine"'
    fields:
      order: 'order.uri'
      order_id: 'self_id'
      position: 'this.next_position'
      …
      amount: 'amount'
- {do: commit.update, args: {target: 'self_id', set: {line_count: 'this.line_count + 1', next_position: 'this.next_position + 1', total: 'this.total + amount'}}}
```

A validation of the line keeps `amount` honest whoever writes it:

```yaml
- name: amount_is_product
  rule: "this.amount == this.quantity * this.unit_price"
```

From the header to its lines is a query on the identifier (`lines`):

```yaml
where: 'concat("this.order_id == \"", self_id, "\"")'
```

A line is removed by a transition of its own lifecycle, not deleted: it keeps its
history and leaves the list and the total. The order cannot make a transition of the
line (P-7), so the line has the port `remove`, and `remove_line` of the order calls it
after checking that the line belongs to this order:

```yaml
- if: 'l.class != "OrderLine" or l.fields.order_id != self_id or l.state != "active"'
  then: [{fail: RULE.NO_MATCH, message: "no_such_line: the order has no such line"}]
- {do: run.port, args: {target: 'params.line', port: '"remove"', params: {}}}
```

The lock of a placed order is `states: [draft]` on `add_line`, `remove_line` and `place`,
and `field_rules` of the state `placed`, as in recipe 4. `add_line` and `remove_line` are
`serializable` and `retryable`, so two lines added at the same moment both count.

**Tests.**

| Rule | Proved by |
|---|---|
| H1 a line belongs to one order and gets the next position | `orders-lines`: positions 1 and 2 on one order, 1 on the other; the `read` of the line shows `order_id` |
| H2 the header follows its lines | `line_count` and `total` after two lines (`"548.3"`), after a removal (`"148.5"`), after another line (`"228.5"`); the `lines` steps |
| H3 only a line of this order is removed, once | `RULE.NO_MATCH` for a line of the other order, for an order, and for the line removed before |
| H4 a placed order does not change | `add_line` and `remove_line` are `FLOW.PORT_UNAVAILABLE`; the port `remove` of a line is `FLOW.GUARD_FAILED` |
| H5 an order without lines is not placed; a line has a quantity of at least 1 and a price that is not negative | `RULE.VALIDATION_FAILED`, `MODEL.CONSTRAINT_VIOLATED`, `RULE.VALIDATION_FAILED` |

---

## 8. Own rows, the department's rows, all rows

**Requirement.** Employees report their absences. An employee sees the own records, a
manager those of the department, HR all of them. Nobody else sees a record — not through
a list, not through a link, not through an action of the record. Only the employee
corrects a record.

**Files** (`examples/c-own-rows/`).

| File | Content |
|---|---|
| `model/absence.yaml` | `AbsenceDesk` (ports `report`, `my_records`, `team_records`, `all_records`, and the directory ports of recipe 9), `AbsenceRecord` (ports `details`, `amend`), `Department`, `StaffMember` |
| `logic/absence.yaml` | the asset `absence.logic` |
| `sheets/access.yaml` | six policies; roles `absence.employee`, `absence.hr`, `absence.admin` |
| `seed/desk.yaml` | the desk |
| `tests/shipped.yaml` | 3 scenarios: the directory, the lists, a change of manager |
| `tests/access.yaml` | the access rules, each with its negative test |

**Key lines.**

"Who sees a record" is not one rule. A record is reached in four ways, and each has
its own place ([chapter 04](04-access.md) §6):

**1. Reading the object** — the page of the record, its history, the list of the class,
a query of a client. The `read` policy decides, row by row. A policy compares fields of
the object with the caller, so the record carries its `employee` and its `manager`:

```yaml
|| (resource is UBOS::Model::AbsenceRecord && ((resource has employee && resource.employee == context.principal)
|| (resource has manager && resource.manager == context.principal)))
```

`resource == UBOS::Class::"AbsenceRecord"` beside it is the class itself: it lets the
employee open the list, which then holds the rows the condition admits. HR gets
`resource in UBOS::Class::"AbsenceRecord"` — the class and every object.

**2. A port of the record.** The `read` policy does not reach it: whoever holds the
permission of a port is admitted, and its logic reads under the logic policy. So the
permissions of `details` and `amend` carry the row condition again. The kernel decides
the permission of a port on the object **and on the branch**, so the policy admits the
branch beside the condition — without `resource is UBOS::Branch` every call answers
`IAM.NOT_FOUND "not visible"`, also for the employee (P-31):

```yaml
source: >-
  permit(principal, action in [UBOS::Action::"absence.view", UBOS::Action::"absence.amend"], resource)
  when { (principal in UBOS::Role::"absence.employee" || principal in UBOS::Role::"absence.hr")
  && (resource is UBOS::Branch
  || (resource is UBOS::Model::AbsenceRecord && (principal in UBOS::Role::"absence.hr"
  || (resource has employee && resource.employee == context.principal)
  || (resource has manager && resource.manager == context.principal)))) };
```

The policy says who reaches the ports of a record; the guard of `amend`
(`ctx.principal == this.employee`) says which of them may correct it. The ports of the
desk (`report`, `my_records`) have no row to select: their policy has no condition on
the resource and needs no branch member.

**3. A list port.** `my_records` runs `search.query` under the logic policy: it would
return every record. What it answers is decided by its `where` alone, so each list
selects for its caller, and the list of everything is a port of its own with a
permission only HR holds (a role is a matter of the policies, P-23):

```yaml
my_records:
  body:
    - {do: read.get, args: {target: 'self_id'}, as: desk}
    - {call: rows, args: ['concat("this.employee == \"", replace(ctx.principal, "\"", ""), "\"")'], as: rows}
    - {return: 'rows'}
```

```yaml
- {name: my_records,   kind: query, permission: absence.list,  …}   # employee == caller
- {name: team_records, kind: query, permission: absence.list,  …}   # manager == caller
- {name: all_records,  kind: query, permission: absence.audit, …}   # HR only
```

**4. The tests.** Every "does not see" has a step that fails when the leak exists. The
caller of an `execute` is `ctx.principal` (`as:` on the step names the same caller):

```yaml
# reading: a colleague of the same department
- {op: read, input: {principal: "did:example:dana", role: absence.employee, branch: feature/t, object_id: {"$ref": "c/result/record"}}, expect: {error_code: IAM.NOT_FOUND}}
# a query of a client: the rows the caller may read, no others
- {op: query, input: {principal: "did:example:dana", role: absence.employee, branch: feature/t, from: AbsenceRecord, where: "this.day is not null", order_by: [{path: this.day}]}, expect: {match: subset, result: {objects: [{"$ref": "d/result/record"}]}}}
# a port of the record
- {op: execute, input: {ctx: *dana, branch: feature/t, target: {"$ref": "c/result/record"}, port: details}, expect: {error_code: IAM.NOT_FOUND}}
# a list port: the whole list is expected, so one row too many fails
- {op: execute, input: {ctx: *dana, branch: feature/t, target: *desk, port: my_records}, expect: {match: subset, result: {result: [{employee: "did:example:dana", reason: Flu}]}}}
```

Each of these was checked by breaking the Buk on purpose: without the row condition on
the port policy the third step fails (the colleague gets day, reason and department);
without `resource is UBOS::Branch` the employee's own `details` fails; with `my_records`
selecting everything the fourth fails; with `in` in place of `==` for the class in the
read policy the first fails.

**Tests.**

| Rule | Proved by |
|---|---|
| V1 a record is read by its employee, by the manager of its department and by HR | `absence-access`: three `read` steps; `authorize` for `read_history` |
| V2 not by a colleague, by the manager of another department, by the administrator or by a stranger | `absence-access`: four `read` steps with `IAM.NOT_FOUND`; six `query` steps, each with the exact rows of its caller (none for the administrator) |
| V3 the ports of a record are closed to whoever may not read it | `absence-access`: `details` and `amend` as a colleague, another manager and the administrator are `IAM.NOT_FOUND`; as the employee, the manager and HR `details` answers |
| V4 a port call is decided on the object and on the branch | `absence-access`: two `authorize` steps for `absence.view`, with the record and without a resource, both `allow: true` |
| V5 a list answers with the rows of its caller; the list of everything is for HR | `absence-lists` (shipped) and `absence-access`: `my_records`, `team_records` per person; `all_records` is `IAM.DENIED` for an employee, a manager and the administrator |
| V6 only the employee corrects a record | `absence-directory`, `absence-access`: `amend` by the manager is `FLOW.GUARD_FAILED` |
| V7 nobody writes directly | `absence-access`: five `authorize` steps with `allow: false` |

On a development Server the same holds for the generated user interface: the list of
`AbsenceRecord` shows each person the own rows, and the address of a record of somebody
else answers as for a record that does not exist.

---

## 9. Departments and managers

**Requirement.** "The manager of the department" approves, or sees, what the people of
the department do. Nobody types the name of the own manager: an administrator keeps
which departments exist, who manages each and who belongs to it.

**Files.** The same Buk, `examples/c-own-rows/`: the classes `Department` (`name`,
`manager`) and `StaffMember` (`person`, `department`), the ports `add_department` and
`assign` of the desk and `set_manager` and `hand_over` of a department, all with the
permission `absence.admin`.

**Key lines.**

The directory is data, kept through ports, so that every write runs the checks (P-28).
The keys of the classes are the guarantee — one department per name, one staff record
per person; the query before the create is the message (recipe 6):

```yaml
- name: Department
  keys: [[name]]
- name: StaffMember
  keys: [[person]]
```

`assign` creates the staff record of a person once and changes it afterwards, so a
person is in one department. People are picked, not typed (`ui: {widgets: {person:
principal}}`).

**The manager is looked up at the submission and written onto the record.** The port
takes no manager and no department; the caller is the employee:

```yaml
report:
  body:
    - {do: read.get, args: {target: 'self_id'}, as: desk}
    - do: search.query
      args: {query: {from: '"StaffMember"', where: 'concat("this.person == \"", replace(ctx.principal, "\"", ""), "\"")', limit: 1}}
      as: staff
    - if: 'count(staff.items, x -> true) == 0'
      then: [{fail: RULE.NO_MATCH, message: "no_department: you are in no department; ask the administrator"}]
    - {do: read.get, args: {target: 'staff.items[0]'}, as: member}
    - {call: department_of, args: ['member.fields.department'], as: dept_id}
    …
    - {do: read.get, args: {target: 'dept_id'}, as: dept}
    - do: commit.create
      args:
        class: '"AbsenceRecord"'
        fields: {day: 'date(text(params.day))', reason: 'trim(text(params.reason))', employee: 'ctx.principal', department: 'dept.fields.name', manager: 'dept.fields.manager'}
```

For an approval, the same lookup gives the approver of the step object
(`approver: 'dept.fields.manager'` in the `ask` of recipe 3, in place of the `manager`
parameter of `submit`); refuse the submission when the manager is the caller
(`own_manager`), because nobody approves the own request.

**The limit: a policy cannot join.** A policy sees one object and the caller. It cannot
read "the department of this record" and then "its manager"; that is why the manager is
a field of the record. The consequence: **a change of manager does not move the records
made before.** After `set_manager`, the new manager reads the records made since, the
former manager still reads the old ones (P-34). The usual remedies:

| Remedy | When | In the example |
|---|---|---|
| **hand the records over**: a port of the administrator writes the manager of today onto the records of the department | the manager of today is responsible for everything of the department | `Department.hand_over`; at most 1000 records per call (P-9) — call it again while it answers `moved` > 0 |
| **leave them**: the record names the manager at the time | the record is evidence of who was responsible then (a decided approval, a closed period) | the default: `set_manager` alone |
| **a role that sees all** | HR, finance, audit — people who must not depend on the directory | `absence.hr` |
| hand over only what is open | approvals in progress follow the new manager, decided ones stay | select by state in the `where` of the hand-over; for a step object of an approval, end the open step and ask again (P-14) |

```yaml
hand_over:
  body:
    - {do: read.get, args: {target: 'self_id'}, as: d}
    - do: search.query
      args:
        query:
          from: '"AbsenceRecord"'
          where: 'concat("this.department == \"", replace(this.name, "\"", ""), "\" and this.manager != \"", replace(this.manager, "\"", ""), "\"")'
          limit: 1000
      as: found
    - each: id
      in: 'found.items'
      body:
        - {do: read.get, args: {target: 'id'}, as: r}
        - {do: commit.update, args: {target: 'id', set: {manager: 'this.manager'}}}
    - {return: '{"moved": count(found.items, x -> true), "manager": this.manager}'}
```

The same limit holds for a person who moves to another department: the old records keep
the old department. And a department is named by its name on the staff record and on
the record, so the example has no port that renames a department.

**Tests.**

| Rule | Proved by |
|---|---|
| D1 the administrator keeps departments and staff; a department exists once; a person is in one department | `absence-directory`: `RULE.INVARIANT_VIOLATED` for a second Sales, `RULE.NO_MATCH` for an unknown department, the second `assign` answers the same staff record. `absence-access`: `add_department` and `set_manager` by an employee are `IAM.DENIED` |
| D2 a report names the department of the caller and its manager as they are now | `absence-directory`: `department: Sales, manager: ines`; after the move `Engineering, mark` |
| D3 a person in no department reports nothing | `absence-directory`: `RULE.NO_MATCH` |
| M1 a change of manager does not move the records made before | `absence-manager-change`: the old record keeps `ines`, a new one gets `nora`. `absence-access`: `read` as the new manager is `IAM.NOT_FOUND`, as the former one it answers |
| M2 `hand_over` moves them | `absence-manager-change`: `moved: 1`, then `moved: 0`. `absence-access`: after it the new manager reads the record and calls `details`; the former manager gets `IAM.NOT_FOUND` for both |

---

## Combining recipes

The expense example of the [Chinese introduction](zh/README.zh.md) is recipes 3, 4, 5,
6, 8 and 9 in one Buk:

| Requirement | Recipe |
|---|---|
| employees submit; up to USD 500 the manager approves, above it the manager and then finance | 3 |
| the manager is the manager of the employee's department, not a name the employee types | 9 |
| employees see their own, managers those of their department, finance all — also through the ports of a claim and through lists | 8 (`sheets/access.yaml`, `tests/access.yaml`) |
| the approver sees the amount in the inbox, and only the own approvals | 3 (the `approve` policy; `amount` and `summary` on the step) |
| the same invoice twice is refused | 6 |
| finance marks an approved expense paid; a paid expense is locked | 4 |
| a monthly summary per department | 5 |

Build it in that order, one rule and its test at a time
([appendix A](appendix-a-ai-working-agreement.md)), and walk it in a browser at the end
([chapter 14](14-generated-ui.md) §10): the inbox and the refusals are not seen by
`forge test`. `verify/reports/buk-trial-expense/` is such a Buk, built by an AI from the
developer kit alone, with the log of what went wrong.

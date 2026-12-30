# 13. Recipes

Seven small patterns. Each is a complete Buk under `examples/c-<name>/` that passes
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

How to run one:

```
forge check examples/c-request
forge test examples/c-request
forge test examples/c-request --backend postgres --database "host=127.0.0.1 user=u dbname=d"
```

Conventions of all seven:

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
        - {call: ask, args: ['self_id', 'this.claimant', 'this.level + 1', 'null'], as: step}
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
`claimant` or `manager` is the caller (`resource.claimant == context.principal`).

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
| S4 a month without records has no rows; a day that is no date is refused | the summary and the total of May; `MODEL.CONSTRAINT_VIOLATED` for `"May"` |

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

## Combining recipes

The expense example of the [Chinese introduction](zh/README.zh.md) is recipes 3, 4, 5
and 6 in one Buk:

| Requirement | Recipe |
|---|---|
| employees submit; up to USD 500 the manager approves, above it the manager and then finance | 3 |
| employees see their own, managers those of their people, finance all | 3 (`sheets/access.yaml`, `tests/access.yaml`) |
| the same invoice twice is refused | 6 |
| finance marks an approved expense paid; a paid expense is locked | 4 |
| a monthly summary per department | 5 |

Build it in that order, one rule and its test at a time
([appendix A](appendix-a-ai-working-agreement.md)).

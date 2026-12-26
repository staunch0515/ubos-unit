# The `leave` Buk — leave requests on UBOS

The first small business package built on UBOS (DEC-108, DEC-110, DEC-111): the
leave-request system of the requirements FR-LEAVE-011 … FR-LEAVE-052
(`docs/50-system/10-requirements/05-functional/20-leave.md`) and the scenarios SCN-601 …
SCN-608 (`docs/50-system/10-requirements/04-scenarios/07-leave.md`). It is a Forge project:
declarations, host-tier logic, seed data and tests. The kernel holds no leave-specific
code (MET-BIZ-005, EXIT-2-21); what the kernel could not do is recorded as the findings
LV-1 … LV-25 in this file. Version 2.0 (PH-3 step 4, DEC-120) is the same
system built on the kernel's approval rules and ledger reads; see "Version 2.0" below.
Version 2.1 (PH-4 step 2, DEC-138) is 2.0 with the fixes left after PH-3; see "Version 2.1".

| Path | Content |
|---|---|
| `v1.0/` | the Forge project of version 1.0.0 |
| `v1.1/` | the Forge project of version 1.1.0: version 1.0 plus the reason of a request (`reason_code`, FR-LEAVE-051) |
| `v2.0/` | the Forge project of version 2.0.0: the same requirements, with approvals by the approval rules of the kernel, balances read from the ledger, guards that name who may act, and the scenarios shipped with the Buk ("Version 2.0" below) |
| `v2.1/` | the Forge project of version 2.1.0: version 2.0 with the fixes of PH-4 step 2 ("Version 2.1" below); in work until part 2e, released once |
| `build.sh` | checks, tests, packs, signs and verifies every version, then verifies 1.1 as the upgrade of 1.0, 2.0 as the upgrade of 1.1 and 2.1 as the upgrade of 2.0 |
| `keys/` | the demonstration keys `build.sh` signs with — published, **not secrets** (`keys/README.md`) |
| `dist/` | the built archives, the publisher document and the verification records; written by `build.sh`, not committed |
| `sample/` | the sample organisation Harbor Lane Studio and its expected results (DEC-110), independent of this implementation |
| `demo/run.py` | the demonstration (step 22c): one command runs the whole of 2027 of the sample on a UBOS Server through the API and compares every result with `sample/expected-*.csv` |

## Build

```
bash buks/leave/build.sh
```

builds `crates/ubos-forge` (or uses `FORGE=<binary>`) and runs, for each version, `forge
check`, `forge test`, `forge pack`, `forge sign` (publisher `did:web:leave.ubos.example`,
key `keys/demo-publisher.key`) and `forge verify --key keys/demo-verifier.key --did
did:web:verifier.leave.ubos.example`; then `forge verify --previous` for 1.1 against 1.0,
for 2.0 against 1.1 and for 2.1 against 2.0.
`forge verify` signs the record with the key and the DID it is given (step 22b; `--key`
and `--did` go together): the records of `dist/` are those of a verifier with a DID of its
own, which a VAE trusts with the role `verifier`. The result in `dist/`:

| File | Content |
|---|---|
| `leave-1.0.0.buk`, `leave-1.1.0.buk`, `leave-2.0.0.buk`, `leave-2.1.0.buk` | the signed archives |
| `publisher.json` | the DID document of the publisher, to be trusted by a VAE before it installs the Buk |
| `verifier.json` | the DID document of the verifier `did:web:verifier.leave.ubos.example`, to be trusted by a VAE with the role `verifier` before `main` admits its records |
| `leave-1.0.0.verification.json`, `leave-1.1.0.verification.json` | the verification records of a fresh installation |
| `leave-1.1.0.upgrade.verification.json` | the verification record of 1.1 installed over 1.0 (lens, logic and scenarios after the upgrade); the record does not name the previous version, so it is the same record as `leave-1.1.0.verification.json` (finding DM-1 of step 22c) |

The build is reproducible: the same sources give the same archive roots, printed at the
end. `forge check` reports two warnings (`later_gate` for the two files of `sheets/`, which
Forge ships without compiling them) and no error.

**Two versions, two directories.** `v1.1/` is a copy of `v1.0/` with the change of version
1.1; `build.sh` fails when the two differ in any file other than `forge.toml`,
`logic/leave.yaml`, `model/leave.yaml`, `model/organisation.yaml` and `tests/reason.yaml`.
A change of the common part is made in both directories. `diff -ru v1.0 v1.1` is the whole
of version 1.1:

- `LeaveRequest` schema version 2 with the field `reason_code` (`none`, `vacation`,
  `family`, `medical`, `other`), and the lens `{op: default, field: reason_code, value:
  none}` from version 1 to 2 — stored requests are not rewritten;
- `Employee` schema version 2 with the new port `request_leave_with_reason` (LV-9);
  `request_leave` is unchanged and gives the reason `none`;
- the tests of `tests/reason.yaml`.

## Layout of a project

| File | Content |
|---|---|
| `forge.toml` | the project and the manifest of the Buk: namespace `leave`, capabilities `read`, `search`, `commit`, `run`, built for the authority `acme` (LV-2) |
| `model/organisation.yaml` | classes `Department`, `Employee`, `LeaveType`, `LeavePolicy`, `LeaveDecisionTable` |
| `model/leave.yaml` | classes `LeaveYear` (period), `LeaveEntry` (ledger), `LeaveBalance`, `LeaveRequest`, `LeaveAction`; in 1.1 the lens |
| `logic/leave.yaml` | the logic asset `leave.logic`: 17 host-tier functions with L1 expressions, the implementations of the ports |
| `seed/policy.yaml` | seed data: the leave types `annual` (15 days, 5 carried over) and `sick` (10, 0), the policy (escalation after 2 business days), the calendar `leave` (Monday to Friday, no holiday yet), the decision tables `leave-approver-ladder` and `leave-approval-levels` |
| `sheets/lifecycle.yaml`, `sheets/escalation.yaml` | configuration objects shipped as `object` items: the lifecycle `leave-request` and the workflow `leave-escalation` |
| `sheets/access.yaml` | the access policies of the Buk, six `Policy` objects shipped as `object` items (see "Access" below); the same file in both versions |
| `tests/shipped.yaml` (and `tests/reason.yaml` in 1.1) | the scenarios of the Buk (`kind: buk`), which run at every installation (LV-1) |
| `tests/concurrency.yaml` (2.0) | submissions of one employee at the same moment (LV-23, part 4d); a test on the installed fixture, not shipped |
| `tests/scenarios.yaml` | SCN-601 … SCN-607 on a small organisation at one instant |
| `tests/acceptance.yaml` | the tests that need the clock: the escalation workflow, the holiday table, the year-end close and the period of the ledger |

## How the kernel is used

| Kernel feature | Use in the Buk |
|---|---|
| Classes, keys, validations | ten classes; keys on the codes, on the principal of an employee and on the year; validations for the balance (`balance >= 0`, `reserved <= balance`), the period of a request and the leave year |
| Ledger in units (`kind: ledger`) | `LeaveEntry`: key `[leave_type, account]`, amount `days` (decimal of scale 0), `double_entry` — every posting is two entries of one posting group, the employee's account and the account `leave-type`; entries are immutable; a cancellation uses the kernel reversal (`commit.reverse`) |
| Periods (`period_scope`) | `LeaveYear` is the period class of the ledger; the port `close` moves it to `closing` and `close_period` closes it with its close artefact |
| Projection | `leave-balance` (sync): the sum of the entries per leave type and account; the tests compare it with the balances the logic keeps |
| Lifecycle | `leave-request`: `pending` (initial), `approved`, `rejected`, `cancelled`; transitions only through the ports that name them; per-state read-only fields (period, days, balance) |
| Decision tables | `leave-approver-ladder` (hit policy `collect`: the roles that decide, in escalation order, by the role of the requester) and `leave-approval-levels` (`unique`: whether the department head is needed as well, by the days); evaluated with `run.decision`; both are data the organisation changes |
| Business calendar | `BusinessCalendar` `leave`: `is_business_day` counts the days of a request, `add_business_days` gives the due day of a step |
| Workflow with a `due` timer | `leave-escalation`: timer on the due day of the request (a timer on a day is due when the day has ended), action (the port `escalate`), decision (wait again or end) |
| Scheduled jobs (DEC-076) | the ports `LeaveYear.grant` and `LeaveYear.close` are idempotent job targets. Version 2.0 ships their schedules, `leave-grant` and `leave-close`, as objects of the genesis class `Schedule` (STD-TXN-095, `sheets/schedules.yaml`; PH-3 part 7b, DEC-126); 1.x ships none (LV-13) and the organisation writes its own |
| Lens | version 1.1: `default reason_code none` from schema version 1 to 2 of `LeaveRequest` |
| Approvals, segregation of duties | **not** the kernel's approval rules (LV-5): the approver ladder, the current approver and the two refusals `self_approval` and `not_current_approver` are logic of the ports `approve` and `reject` |

## Requirements

`scenarios` is `tests/scenarios.yaml`, `acceptance` is `tests/acceptance.yaml`, `shipped` is
`tests/shipped.yaml`, `reason` is `v1.1/tests/reason.yaml`; a name after the file is a test.

| Requirement | Class, rule, table, workflow or job | Test |
|---|---|---|
| FR-LEAVE-011 Employees, departments, HR approver | `Department` (head, manager; validation `head_is_not_manager`), `Employee` (department, principal), `LeavePolicy.hr_approver` set by the port `set_hr_approver` (refusal `hr_approver_is_head`); the manager of an employee is derived in the function `approvers` | shipped `leave-approvers`; scenarios `organisation` |
| FR-LEAVE-012 Leave types and entitlements | `LeaveType` (entitlement_days, carry_over_cap_days); seed `annual` 15/5, `sick` 10/0 | scenarios `organisation`, `scn-607` |
| FR-LEAVE-013 Business days | `BusinessCalendar` `leave` (seed; the holidays are data); `is_business_day`, `add_business_days` in `submit`, `approve`, `escalate_request` | acceptance `year-end` (two holidays and a weekend: 3 days); scenarios `scn-601` (weekend) |
| FR-LEAVE-021 Balance ledger in days | `LeaveEntry` (ledger, double entry, account `leave-type`), projection `leave-balance`; `LeaveBalance` (balance and reserved days, validation `balance_not_negative`); ports `Employee.open_balance` (`carry_in`, once) and `Employee.balance` | acceptance `year-end` (entries, projection, both sides); shipped `leave-balance`; scenarios `scn-602` |
| FR-LEAVE-022 Annual grant | port `LeaveYear.grant`: one `grant` posting per employee and leave type dated 1 January; `granted_on` makes it once; refusal `year_not_closed` | scenarios `organisation`, `scn-607`; acceptance `year-end` |
| FR-LEAVE-023 Year-end close | port `LeaveYear.close`: (1) `LeaveRequest.close_year` rejects the pending requests of the year with `year_end`, (2) `lapse` postings dated 31 December above the carry-over limit; `closed_on` makes it once; refusal `year_not_ended`; then `close_period` | scenarios `scn-607`; acceptance `year-end` (pending request, lapse, second run, closed period) |
| FR-LEAVE-031 Request and its states | `LeaveRequest` with the lifecycle `leave-request`; created by `Employee.request_leave` (refusal `not_self`) and completed by `LeaveRequest.submit` in the same commit; `not_pending` is the kernel's `FLOW.PORT_UNAVAILABLE`; days and period are read-only by the field rules | scenarios `scn-601`, `scn-602`; acceptance `year-end` (direct change of the days refused) |
| FR-LEAVE-032 Period and day count | function `submit`: `invalid_period`, `no_business_days`, the count of business days; validations `invalid_period`, `no_business_days` of the class | scenarios `scn-601`, `scn-602` |
| FR-LEAVE-033 Sufficient balance | function `submit`: `insufficient_balance` against `balance - reserved`; the days of a pending request are reserved on `LeaveBalance`; validation `insufficient_balance` | scenarios `scn-602` |
| FR-LEAVE-034 Cancellation and reversal | port `LeaveRequest.cancel` (transition `cancel`): `not_requester`, `leave_started`; reversal of the two deduction entries with `commit.reverse`; `not_cancellable` is the kernel's `FLOW.PORT_UNAVAILABLE` | scenarios `scn-606`, `scn-604`; acceptance `year-end` (deduction and reversal in the ledger, `leave_started`) |
| FR-LEAVE-041 Approval steps | decision tables `leave-approver-ladder` and `leave-approval-levels`; port `Employee.approvers`; `LeaveRequest.ladder`, `steps`, `level`, `approver` | shipped `leave-approvers`; scenarios `organisation`, `scn-603` |
| FR-LEAVE-042 No self-approval | functions `approve`, `reject`: `self_approval`, `not_current_approver`; the ladder never holds the requester | scenarios `scn-604`, `scn-603`; acceptance `escalation` (the earlier approver after an escalation) |
| FR-LEAVE-043 Decisions and deduction | ports `LeaveRequest.approve` (transition `approve` at the last step, `deduction` posting in the same commit) and `reject`; `LeaveAction` records who and when | scenarios `scn-601`, `scn-603`; acceptance `escalation` (one decision completes two steps) |
| FR-LEAVE-044 Escalation | workflow `leave-escalation`; ports `LeavePolicy.escalate` and `LeaveRequest.escalate`; `LeavePolicy.escalation_business_days`; `LeaveAction` with both persons and the date | acceptance `escalation` (weekend, twice in a row, nobody to escalate to, decision on the due day); scenarios `scn-605` |
| FR-LEAVE-051 Upgrade that adds a field | version 1.1: `reason_code`, the lens, the port `request_leave_with_reason`; `forge verify --previous` | `build.sh` (upgrade verification); reason `leave-reason`, `scn-608` |
| FR-LEAVE-052 History of a request | `LeaveAction` (request, sequence, action, actor, on, level, from, to), the entries of `LeaveEntry` with `request`; read by a query on `LeaveAction` ordered by `sequence` | acceptance `escalation` (submission, escalation, approval, deduction) |

### Refusals

A refusal is an error with a registered code; the business name of the reason is the first
word of the message.

| Port | Reason | Code |
|---|---|---|
| `request_leave` | `not_self` | `IAM.DENIED` |
| | `invalid_period` | `MODEL.CONSTRAINT_VIOLATED` |
| | `no_business_days` | `RULE.VALIDATION_FAILED` |
| | `insufficient_balance` | `RULE.INVARIANT_VIOLATED` |
| `approve`, `reject` | `not_pending` | `FLOW.PORT_UNAVAILABLE` (kernel) |
| | `self_approval` | `FLOW.GUARD_FAILED` |
| | `not_current_approver` | `IAM.DENIED` |
| `cancel` | `not_cancellable` | `FLOW.PORT_UNAVAILABLE` (kernel) |
| | `not_requester` | `IAM.DENIED` |
| | `leave_started` | `FLOW.TRANSITION_NOT_ALLOWED` |
| `set_hr_approver` | `hr_approver_is_head` | `RULE.VALIDATION_FAILED` |
| `grant` | `year_not_closed` | `FLOW.TRANSITION_NOT_ALLOWED` |
| `close` | `year_not_ended` | `FLOW.TRANSITION_NOT_ALLOWED` |
| `open_balance` | `already_opened` | `TXN.ALREADY_EXISTS` |

Three deviations from the requirements, each with its finding:

1. The kernel checks the lifecycle state before the logic runs, so `not_cancellable` comes
   before `not_requester` (FR-LEAVE-034 names `not_requester` first). The sample year has
   no action where both apply.
2. The refusal `insufficient_balance` does not state the days requested and the days
   available (FR-LEAVE-033): the message of a refusal is a constant (LV-11). The port
   `Employee.balance` gives both figures. In 2.0 the details of the refusal state them
   (`requested`, `available`; part 5c, DEC-123); the message stays the constant.
3. A refused action leaves nothing behind, so the Buk keeps no record of refused attempts
   (SCN-604, postcondition 1); they are in the audit trail of the platform, if it records
   refused calls.

## Using the Buk (for the demonstration, step 22c)

**Fixed objects** (all of the seed or of `sheets/`):

| Object | Class | Object identifier | URI |
|---|---|---|---|
| leave policy | `LeavePolicy` | `1eafe000-0000-4000-8000-000000000002` | `ubos://acme/LeavePolicy/leave-policy` |
| calendar | `BusinessCalendar` | `1eafe000-0000-4000-8000-000000000001` | `ubos://acme/BusinessCalendar/leave` |
| annual leave, sick leave | `LeaveType` | `…000000000011`, `…000000000012` | `ubos://acme/LeaveType/annual`, `…/sick` |
| approver ladder, approval levels | `LeaveDecisionTable` | `…000000000021`, `…000000000022` | `…/LeaveDecisionTable/leave-approver-ladder`, `…/leave-approval-levels` |
| lifecycle of requests | `Lifecycle` | `…000000000031` | `ubos://acme/Lifecycle/leave-request` |
| escalation workflow | `WorkflowDefinition` | `…000000000041` | `ubos://acme/WorkflowDefinition/leave-escalation` |
| logic | `Logic` | derived by Forge from the name `leave.logic` | slug `leave-logic` |

The Buk is built for a VAE whose authority is `acme` (LV-2).

**Objects the organisation creates** (ordinary commits): `Department` (`code`, `name`,
`head`, `manager` as references `ubos://acme/Employee/<slug>`), `Employee` (`code`, `name`,
`department` as a reference, `principal` — the DID the employee acts with), `LeaveYear`
(`year`, `start`, `end` = 1 January of the next year, `state: open`), and the holidays of
the calendar (an update of the calendar object). A department and its employees refer to
each other, so they are created in one commit.

**Operations** (ports, called with `execute {branch, target, port, params, ctx}`; a target
is an object identifier or a URI):

| Port | Parameters | Result | Who |
|---|---|---|---|
| `LeavePolicy.set_hr_approver` | `employee` | the object identifier | administrator |
| `Employee.bind` | `principal` | the principal | administrator |
| `Employee.open_balance` | `leave_type` (code), `days` | the object identifier of the balance; posts `carry_in` dated today (nothing for 0 days) | administrator |
| `Employee.request_leave` | `leave_type` (code), `first_day`, `last_day` | the request: `object_id`, `fields` (`days`, `approver`, `due_on`, `steps`, `ladder`, …) | the employee: `ctx.principal` equals `Employee.principal` |
| `Employee.request_leave_with_reason` (1.1) | the same and `reason_code` | the same | the employee |
| `Employee.approvers` | — | the approver ladder, object identifiers | anybody who may read |
| `Employee.balance` | `leave_type` (code) | the `LeaveBalance`: `fields.balance`, `fields.reserved`; null when nothing was posted | anybody who may read |
| `LeaveRequest.status` | — | the request: `state`, `fields` | anybody who may read |
| `LeaveRequest.approve` | — | `pending` (a further step is assigned) or `approved` | the current approver |
| `LeaveRequest.reject` | — | `rejected` | the current approver |
| `LeaveRequest.cancel` | — | `cancelled` | the requester |
| `LeavePolicy.escalate` | `request` (identifier or URI) | the next due day, or null | the escalation workflow |
| `LeaveYear.grant` | — | the number of grants posted (0 on a second run) | the grant job |
| `LeaveYear.close` | — | the number of lapse postings (0 on a second run) | the year-end job |

`LeaveRequest.submit`, `LeaveRequest.escalate`, `LeaveRequest.close_year` and
`LeavePolicy.setup` are called by other ports or by tests only. Permissions named by the
ports: `leave.read`, `leave.request`, `leave.decide`, `leave.escalate`, `leave.administer`,
`leave.year.grant`, `leave.year.close`.

**Access.** The Buk ships its policies (`sheets/access.yaml`); they take effect with the
installation. Where a Server computes grants from the policy set (`--access policy`, the
default outside the `dev` preset), a principal may do what these policies and those of the
organisation permit, and nothing else. The organisation gives each principal one of the
roles the policies name:

| Role | May |
|---|---|
| `leave.employee` | submit and cancel requests and decide as an approver (`leave.request`, `leave.decide`, `leave.escalate` — the logic checks who the requester and the current approver are); read the own record: the approver ladder and the balance of the employee the principal is bound to (`leave.read`); start the escalation workflow of a request |
| `leave.hr` | the same, on the record of every employee, and the administration: opening balances, the HR approver, binding principals (`leave.administer`), the grant and the close of a year |
| `leave.jobs` | the service principal of the schedules: `leave.year.grant`, `leave.year.close`, `leave.escalate` |

| Policy | Content |
|---|---|
| `leave-ports` | the ports of requests for `leave.employee` and `leave.hr` |
| `leave-own-record` | `leave.read` for `leave.employee`; on an `Employee` only where `resource.principal == context.principal` |
| `leave-hr` | `leave.read`, `leave.administer`, `leave.year.grant`, `leave.year.close` for `leave.hr` |
| `leave-jobs` | the three permissions of the jobs for `leave.jobs` |
| `leave-logic` | every instruction that runs as a port of the asset `leave.logic` (`context has origin_port && context.origin_asset == "leave.logic"`, the origin of STD-LGS-020) |
| `leave-escalation-start` | `workflow.start` for `leave.employee` and `leave.hr` (LV-6) |

The policy `leave-logic` answers finding LV-12: what the logic of a port reads and writes
is permitted because it runs as a port of the Buk, and no role is permitted to write a
balance, an entry, a request or an action directly — not HR either. The policies do not
name the classes of the organisation's own data: who commits departments, employees,
holidays and schedules is for the organisation's policies (in the demonstration the
administrator, by the policy `administrators` the Server writes into a VAE without any).
The forge tests and the scenarios of the Buk run without access control (a step can name
a principal, not a role); the demonstration is where the policies are exercised.

**The acting person.** A port compares `ctx.principal` with `Employee.principal`. At the
adapter the caller gives `ctx: {principal: <DID>}`; a Server sets it from the
authenticated session.

**Submitting, deciding, cancelling.**

1. `Employee.request_leave` as the employee. A request gets the slug `<employee code in
   lower case>-<n>`, n counting the stored requests of the employee (a refused submission
   stores nothing), so the first request of E03 is `ubos://acme/LeaveRequest/e03-1`.
2. Start one instance of the escalation workflow for the request:
   `start_workflow {definition: 1eafe000-0000-4000-8000-000000000041, instance_id: <uuid>,
   variables: {request: <object identifier>, due_on: <fields.due_on of the result>}}`.
   The instance ends by itself when the request is decided or nobody is left to escalate
   to. Its steps run as the principal who started it. A workflow is not started by logic
   (LV-6); without an instance a request never escalates.
3. `LeaveRequest.approve` or `reject` as the current approver (`fields.approver`);
   `LeaveRequest.cancel` as the requester.

An escalation is dated by the due day (the day after it), not by the clock, so a timer
that fires late gives the same result. The expected order within a day (escalations before
submissions and actions, `sample/README.md`) holds when the timers of the day fire before
its calls.

**The year.** For the leave year Y:

1. Create `LeaveYear` Y (`state: open`) before anything is posted in Y.
2. On 1 January: `Employee.open_balance` for the carry-over of an organisation that starts
   with the Buk (the sample: the opening balances of 2027-01-01), then `LeaveYear.grant` on
   Y. The grant is refused with `year_not_closed` while an earlier `LeaveYear` has no
   `closed_on`.
3. At the end of 31 December (the clock on the last day of Y or later): `LeaveYear.close`
   on Y, then `close_period {period: <LeaveYear>, artefact_id: <uuid>}`. The close is
   refused with `year_not_ended` before the last day. Postings belong to the period of the
   day they are committed on: run the close on 31 December, so that the lapse is posted in
   the year it belongs to.
4. `LeaveYear.grant` on Y+1.

The two jobs are schedules of the standard (STD-TXN-095), objects of the genesis class
`Schedule` which the node drives: `grant` at 00:05 on 1 January and `close` at 23:55 on
31 December, UTC.

- **Version 2.0 ships them** (`sheets/schedules.yaml`; PH-3 part 7b, DEC-126): `leave-grant`
  and `leave-close`. The target of a firing is computed from its slot — the leave year of
  the slot's date, `ubos://acme/LeaveYear/<year>` — so the two schedules serve every year
  and nobody writes a schedule for a new year (findings LV-13 and DM-2 resolved). The
  organisation writes the `LeaveYear` objects; a firing for a year that does not exist is a
  failed job, retried and then reported by the node.
- **The principal of the firings.** Both schedules name `run_as`
  `did:ubos:acme:1eafe000-0000-4000-8000-0000000000f1`: a DID of the authority the Buk is
  built for, as its URIs are. The organisation registers a service principal under that
  DID with the role `leave.jobs` (`POST /api/v1/identity/principals {did, kind: "service",
  name, role: "leave.jobs"}`; the Server takes a given DID of the directory's authority or
  of a VAE of the tenant, for a service or agent principal); the policy `leave-jobs`
  permits that role the two ports. Until the principal exists the job of a slot ends dead
  for want of it, and an operator retries it.
- **Under 1.x** the Buk ships no schedule. The organisation writes its own `Schedule`
  objects, one per job and year because their target is constant, on a branch and through
  a change set: a schedule is configuration (STD-VER-012). The demonstration writes
  `leave-grant-2027` this way; its close of 2027 and its grant of 2028 are fired by the
  schedules of 2.0, which is installed by then. A schedule of one year fires again a year
  later and posts nothing.

The class `PlatformSchedule` of the node, which carried the schedules until PH-3 step 6, is
retired (DEC-126).

**Reading results.**

- Balances: the port `Employee.balance`, or the projection `leave-balance` (`balance
  {projection: leave-balance}`): the sum of days per `leave_type` and `account`. The
  account of an employee is the employee's `code`; the account of a leave type is
  `leave-type`. `read_ledger {class: LeaveEntry, ledger_key: {leave_type, account}}` lists
  the entries.
- Entry kinds: `body.kind` is `carry_in`, `grant`, `deduction` or `lapse`. A **reversal**
  is the kernel's reversal entry: it has the body of the deduction it reverses with the
  opposite days, `corrects` and `correction_type: reversal` — so the kind `reversal` of
  FR-LEAVE-021 is `correction_type`, not `body.kind`.
- History of a request: `query {from: LeaveAction, where: 'this.request == "<object
  identifier>"', order_by: [{path: this.sequence}]}`; actions are `submit`, `approve`,
  `reject`, `cancel`, `escalate` (with `from_approver`, `to_approver`) and `year_end`.
- Decided by: the `actor` of the `approve` and `reject` actions; `decided_on` and
  `cancelled_on` of the request.

**Installing and upgrading.** A VAE trusts `dist/publisher.json`, installs
`dist/leave-1.0.0.buk` and later upgrades to `dist/leave-1.1.0.buk`. The scenarios of the
Buk run at each of these steps on a sandbox of the VAE; they create and discard objects
with the codes `LEAVE-SCN-*` and change the HR approver on the sandbox only. After the
upgrade a request written under 1.0 reads `reason_code: none`; read with `schema_version:
1` — an input of the adapter operation `read`, not of the Server's API (DM-9 of step 22c) —
it is as it was stored.

## The demonstration

```
python3 buks/leave/demo/run.py                                   # in memory
PGPASSWORD=… python3 buks/leave/demo/run.py --backend postgres \
    --database "host=127.0.0.1 user=<role> dbname=<database>"    # on PostgreSQL 16
```

Options: `--report out.json` (the JSON report), `--keep` (the Server stays up after the
comparison, with the sign-in data printed, until Ctrl-C), `--binary` and `--forge` (the
binaries; `target/debug/ubos-server` and `target/debug/forge` are built when missing),
`--work DIR` (where the Server log goes). The script builds `dist/` with `build.sh` when it
is missing. It needs Python 3 and nothing else; on PostgreSQL the role must be able to
create the role `ubos_app` and the tenant, and the connection string holds no password.

What it does, over HTTP only (operator routes and UBTP):

1. starts `ubos-server` in the `dev` preset — for its test clock — with `--access policy`,
   so that every grant is computed from the policy set, and sets the clock to 2027-01-01;
2. creates a second administrator, a principal with a session for each of the 12
   employees — role `leave.employee`, the HR approver `leave.hr` —, the service principal
   of the schedules (`leave.jobs`, under the DID the schedules of 2.0 name) and a principal
   without a role;
3. trusts the publisher and the verifier, stages the installation of `leave-1.0.0.buk` with
   its verification record, and takes its change set through submit, approval by the second
   administrator and merge;
4. commits the departments, the employees, the 8 holidays and the leave years 2027 and
   2028 as the administrator, and brings the `Schedule` object `leave-grant-2027`
   (1 January, 00:05) to `main` through a change set the second administrator approves;
   names the HR approver
   and posts the opening balances as HR; lets the grant job run at its slot as the service
   principal; then checks that what no policy grants is refused: an employee reading the
   balance or the approver ladder of a colleague, posting an opening balance, naming the
   HR approver, posting the grant, writing a balance directly (HR as well), reading
   balances, a colleague's record or a ledger account directly, staging a Buk, creating a
   branch; and a principal without a role calling a port, querying and committing;
5. goes through 2027 day by day: the clock is set to the day with `run: true`, so the
   escalation timers fire first; then the submissions and the actions of the day are sent
   as the employees who make them, an escalation workflow is started for every stored
   request, and the code of every refusal is checked;
6. on 2027-07-01 verifies 1.1.0 against 1.0.0 with the node, stages the upgrade with the
   record of the verifier, merges it the same way, and reads R001 — written under 1.0 —
   with `reason_code: none`; from then on requests with a reason use
   `request_leave_with_reason`;
7. reads the balances at every month end (the projection `leave-balance`, compared with
   the balances the logic keeps);
8. on 31 December lets the close job run, closes the period with `close_period`, and on
   1 January 2028 lets the grant job of 2028 run on the carry-over;
9. reads every request, its history and every ledger entry back and compares three tables
   with `sample/expected-requests.csv`, `expected-ledger.csv` and `expected-balances.csv`;
   a difference is printed row by row and the exit status is 1.

Result of step 22c, in memory and on PostgreSQL: 53 checks pass, 45 of 45 requests, 90 of
90 ledger entries and 24 of 24 balance rows are equal (`verify/reports/ph2-22/runs/22c-memory.json`,
`22c-postgres.json`; notes and the findings DM-1 … DM-9 in `verify/reports/ph2-22/22c-demo.md`).
The ledger is compared account by account in the order of its entries: the ledger has no
read over all accounts in posting order (DM-4). A refused submission stores nothing, so the
days of a refused request are not read back; its refusal reason and code are.

## Tests

| Test | Kind | Covers |
|---|---|---|
| `leave-approvers`, `leave-balance` (and `leave-reason` in 1.1) | `buk` — shipped, run by `forge test`, `forge verify` and every installation | the approver ladder for every role, `hr_approver_is_head`, the opening balance, `not_self`, one principal per employee; in 1.1 the values of `reason_code` |
| `organisation`, `scn-601` … `scn-607` | `scenario` | SCN-601 … SCN-607 on 7 employees at 2026-01-01; the test principal acts as an employee through `Employee.bind` |
| `escalation` | `scenario` with the clock | SCN-605: the workflow over a weekend, on the due day, twice in a row, with nobody to escalate to; the history of a request |
| `year-end` | `scenario` with the clock | SCN-607 and SCN-606 from 2025-12-22 to 2026-01-01: holidays, a reversal in the ledger, `leave_started`, a request pending at the year end, the lapse, the closed period, the grant |
| `scn-608` (1.1) | `scenario` | a request with a reason, without one, with a value outside the list |

`forge test`: 12 of 12 tests pass for 1.0 and 14 of 14 for 1.1. The full sample year of
2027 with its 45 requests is the demonstration (`demo/run.py`, above), which compares the
results with `sample/expected-*.csv`; a `forge test` fixture cannot hold it, because its
branches end after 180 days.

## Version 2.0

Version 2.0 (PH-3 step 4, DEC-120 item 2) implements the same requirements FR-LEAVE-011 …
FR-LEAVE-052 for the same sample organisation and the same expected results. What changed
is how the Buk is built: the kernel implements BPA 1.0-rc12 and the policy security of
step 3, so the workarounds of the findings LV-5 and LV-10 are gone, and 2.0 upgrades a VAE
that holds the data of 1.1.

### Approvals by the kernel (LV-5)

| Part | Where | What it does |
|---|---|---|
| Approval step | class `LeaveStep` (`model/leave.yaml`) | one assignment of a request to an approver: the request, the principal of the requester, the principal of the approver, the level, the dates, the outcome |
| Approval rule | governance sheet `leave.approvals` (`sheets/approval.yaml`): `LeaveStep { approvals: {count: 1, approvers: "this.approver"}; }` | the port `grant` of a step needs one approval, by the approver the step names — derived from the object (STD-LGS-041 of 1.0-rc12) |
| Asking | workflow `leave.approval`, started by the submission (`run.workflow`); its step `ask` is a deferring request (`defer: true`) | the kernel stores the call as a **pending change** (STD-TXN-060) with the approver as the only principal of its requirement |
| Deciding | `POST /api/v1/pending/{vae}/changes/{id}/approve` as the approver | the kernel checks the approver (`IAM.DENIED` with `approval: not_eligible` for anyone else, `sod: maker_checker` for the requester), applies the change and records who approved, when, on what preview (STD-LGS-043) |
| Completing | workflow `leave.decided`, started by the applied change; it calls the port `approve` of the request | at the day of the approval: the next step of the ladder with its own `leave.approval` instance, or the deduction of the days and the state `approved`. The port refuses unless the step is granted, so a request cannot be approved except through its pending change |
| Reassigning | `POST …/changes/{id}/reassign {to}` as the approver | the approver passes the approval to a colleague (STD-LGS-041 `reassign_pending_change`) |
| Rejecting | port `decline` (and `reject` of 1.x, which passes the call on), guards `ctx.principal != this.requester` and `ctx.principal == this.approver_principal` | ends the request and its step; the changed step invalidates the pending change |
| Escalating | the timer of `leave.approval`, then the port `overdue` | the step is superseded (its pending change invalidated), the next approver of the ladder gets a new step, and the workflow asks again |

The approvers come from the organisation as before: the decision tables
`leave-approver-ladder` and `leave-approval-levels` give the ladder and the steps of a
request; each step names one approver, and its approval rule reads that name. The logic no
longer compares the caller with anybody: `not_self`, `self_approval` and
`not_current_approver` of a rejection and `not_requester` are guards
(`FLOW.GUARD_FAILED`, the details name the guard), and for an approval they are the
kernel's checks.

| Refusal in 2.0 | Code | By |
|---|---|---|
| `not_self` | `FLOW.GUARD_FAILED` | guard of `Employee.request` |
| `self_approval`, `not_current_approver` (approval) | `IAM.DENIED` (`sod: maker_checker`, `approval: not_eligible`) | the approval rule of the kernel |
| `self_approval`, `not_current_approver` (rejection) | `FLOW.GUARD_FAILED` | guards of `LeaveRequest.decline` |
| `not_requester` | `FLOW.GUARD_FAILED` | guard of `LeaveRequest.withdraw` |
| `not_pending`, `not_cancellable` | `FLOW.PORT_UNAVAILABLE` | the kernel, as in 1.x; a decision on a pending change that has ended is refused by the routes of the Server with `FLOW.TRANSITION_NOT_ALLOWED` and its state, and changes nothing (LV-21, part 4d) |
| `invalid_period`, `no_business_days`, `insufficient_balance`, `leave_started`, `hr_approver_is_head`, `year_not_closed`, `year_not_ended`, `already_opened` | as in 1.x | the logic (`fail`) |

### Balances from the ledger (LV-10)

The logic reads the balance of an account with `read.balance` (STD-ISA-037) and counts
the days of the pending requests from the requests. Nothing writes a `LeaveBalance`
object; the class stays declared as it was, so the objects of 1.x stay readable, and
nothing reads them. `Employee.balance` answers `{fields: {employee_code, leave_type_code,
balance, reserved}}` as before. An opening balance is the first entry of an account
(`already_opened` when the account has entries); the year-end close reads every balance at
31 December.

### Ports

The ports of 1.x are declared as they were — a changed or a removed port is a breaking
change of the class, which an upgrade refuses (finding LV-16) — and pass the call on to
the ports of 2.0, which carry the guards:

| Port of 2.0 | Guards | Port of 1.x that calls it |
|---|---|---|
| `Employee.request {leave_type, first_day, last_day, reason_code?}` | `ctx.principal == this.principal` | `request_leave`, `request_leave_with_reason` |
| `LeaveRequest.decline` | `ctx.principal != this.requester`, `ctx.principal == this.approver_principal` | `reject` |
| `LeaveRequest.withdraw` | `ctx.principal == this.requester` | `cancel` |
| `LeaveRequest.ask {chain}`, `LeaveRequest.overdue {chain}` | — (steps of the workflow `leave.approval`; a call with another chain than the one of the request does nothing) | — |
| `LeaveStep.grant` | `this.outcome == "open"`, `ctx.principal == this.asked_by`; needs the approval of `this.approver` | — |
| `LeavePolicy.migrate` | — (permission `leave.administer`) | — |

`LeaveRequest.approve` completes a granted step (called by `leave.decided`);
`LeaveRequest.escalate`, `LeavePolicy.escalate` and `LeavePolicy.setup` do nothing in 2.0.
The logic uses `call` for its shared parts (`post`, `log`, `assign`, `reserved`), typed
dates and a map literal (LV-7, LV-8, LV-14 of 1.x, resolved by 1.0-rc12).

### Access (`sheets/access.yaml`)

The policies of step 3, adapted: the roles `leave.employee`, `leave.hr` and `leave.jobs`
are permitted the ports by their permissions; what the logic reads and writes is permitted
by its origin (`leave-logic`), so no role writes a ledger entry, a request, an approval
step or an action directly; `leave-approval-steps` lets employees and HR read and decide
the pending changes of approval steps — which of them is the approver is the approval
rule's decision, not the policy's.

**What people read (PH-3 part 5c, DEC-123).** A generated user interface shows a person
the records the policies let that person read, so 2.0 ships those policies as well; an
organisation that installs the Buk adds none to let people use the Web UI:

| Policy | Content |
|---|---|
| `leave-approval-steps` | `approve` on `LeaveStep` for `leave.employee` and `leave.hr` (no longer `read`) |
| `leave-own-record-read` | `read` and `read_history` of the `Employee` whose `principal` is the caller |
| `leave-request-readers` | `read` and `read_history` of a `LeaveRequest` and a `LeaveStep` for its requester and for the approvers of its ladder: `resource.readers.contains(context.principal)` — a policy reads a list of texts as a set (DSN-DVM-802) |
| `leave-lists` | `read` of the classes `LeaveRequest` and `LeaveStep` (the lists; the rows are those the person may read) and of the leave types and the departments |
| `leave-hr-reads` | `read` and `read_history` of every record of the leave system for `leave.hr` |
| `leave-hr-leave-types` | `create` and `update` of `LeaveType` for `leave.hr` (FR-LEAVE-012) |

`LeaveRequest.readers` and `LeaveStep.readers` hold the principals of the approvers of the
ladder. The submission writes them (`migrate` for a request of 1.x that is not ended), so
an approver reads a request from its submission on and keeps reading it after the
decision, the escalation or a reassignment — `approver_principal` names the current
approver only and is emptied by a decision. A person an approval is passed on to who is
not on the ladder decides it without reading the request (the Web UI offers the people
who may read and approve).

**Ports kept out of user interfaces (DEC-123).** A port whose declaration says
`ui: {hidden: true}` is no entry of the navigation and no action of a generated page, and
the UI routes do not run it; it stays a port for workflows, logic and the API. Marked:
`LeaveRequest.submit`, `status`, `approve`, `reject`, `cancel`, `escalate`, `close_year`,
`ask`, `overdue`; `LeaveStep.grant`; `Employee.request_leave`,
`request_leave_with_reason`; `LeavePolicy.setup`, `escalate`. People use
`Employee.request`, `balance`, `approvers`, `LeaveRequest.decline`, `withdraw`, and HR
`bind`, `open_balance`, `set_hr_approver`, `migrate`, `LeaveYear.grant`, `close`. A change
of the member `ui` alone is an annotation of a port, so marking the ports of 1.x is no
breaking change of their classes.

**Rejecting and withdrawing from the inbox (DEC-135).** An approval is the kernel's: the
approver approves the pending change of `LeaveStep.grant`. A refusal is not — the
rejection and the withdrawal of a pending change leave the objects as they are
(STD-TXN-060), so a request whose pending change was rejected or withdrawn stayed
`pending` with its days reserved and out of every inbox until its step escalated
(defects D-1 and D-2 of the checklist rehearsal). `LeaveStep.grant` therefore declares
`ui: {hidden: true, approval: {object: request, reject: decline, withdraw: withdraw}}`:
a client that lists the pending change offers, in place of its rejection and its
withdrawal, the ports `decline` and `withdraw` of the request the step names (IF-NOD-073
`instead`), with their guards — the Reject of the approver's inbox item and the Withdraw
of the requester's own item are the same actions as on the page of the request. The
member is an annotation of the port; nothing of the logic changed. A caller of the API
who rejects or withdraws the pending change itself (`POST …/changes/{id}/reject`,
`…/withdraw`, or UBTP) still leaves the request pending until the step escalates: the
kernel tells a package nothing of the end of a pending change (BPA 1.0).

**Refusals at their fields (DEC-123).** The refusals of a submission name the parameters
they are about in the details of the `fail` — `invalid_period`, `no_business_days` and
`insufficient_balance` name `first_day` and `last_day` (`details.fields`), and
`insufficient_balance` states the days `requested` and `available`; a leave type the
organisation does not keep is refused with `unknown_leave_type`
(`MODEL.REFERENCE_INVALID`, `details.field: leave_type`). A form shows each at its field.

### The upgrade 1.1 → 2.0

`forge verify --previous` and the installation accept 2.0 as an upgrade of 1.1: one class
is added (`LeaveStep`), `Employee`, `LeavePolicy` and `LeaveRequest` get ports and
`LeaveRequest` five fields with the lens `2 → 3` (`requester` defaults to empty), and nine
configuration objects are added (the approval sheet, two workflows, six policies). The
upgrade rewrites nothing. Then an administrator who is not an approver calls
`LeavePolicy.migrate` once:

- every request that is pending or approved gets its `requester` (the guards compare it
  with the caller) and its `readers`; a request that ended under 1.x is not rewritten, so
  only HR reads it in the Web UI;
- every pending request gets its approval step — the approver, the level and the dates it
  had under 1.1 — and its `leave.approval` instance, which asks for the approval: the
  request waits in a pending change of the kernel from then on. The caller of `migrate`
  asks for these approvals, so the caller cannot give them;
- the escalation instances of 1.x end at their next timer (`LeavePolicy.escalate` does
  nothing); ended requests, the ledger and the `LeaveBalance` objects are not touched.

### Scenarios shipped with the Buk (`v2.0/tests/shipped.yaml`)

Five scenarios of the kind `buk`, each with a `clock`: they run in an isolated sandbox
with the Buk installed, at their own date, with their own organisation, a principal per
step (`as`) and references between steps (`$step`) — at `forge verify` and at every
installation and upgrade (STD-PKG-003 of 1.0-rc12; LV-1 of 1.x).

| Scenario | Covers |
|---|---|
| `leave-approvers` | SCN-601, FR-LEAVE-011, -041: the ladder of every role, `hr_approver_is_head` |
| `leave-request` | SCN-602, FR-LEAVE-021, -031 … -033: the balance from the ledger, `already_opened`, `not_self` (also behind the port of 1.x), `invalid_period`, `no_business_days`, `insufficient_balance` with reserved days, the approval step of a submission, `RULE.DECISION_REQUIRES` for a `grant` that does not defer, the port `approve` without a granted step |
| `leave-decisions` | SCN-604, SCN-606, FR-LEAVE-034, -042, -043: `self_approval` and `not_current_approver` of a rejection, a rejection, `not_pending`, `not_cancellable`, `not_requester`, a cancellation |
| `leave-escalation` | SCN-605, FR-LEAVE-044: nothing before the end of the due day; the head, then the HR approver, then nobody; the superseded steps |
| `leave-year` | SCN-607, FR-LEAVE-022, -023: the grant once, `year_not_closed`, `year_not_ended`, a pending request rejected with `year_end`, the lapse, the grant of the next year |

A step of a scenario cannot decide a pending change (LV-18), so the approvals themselves —
SCN-601, SCN-603 and the deductions — run in the demonstration. `forge test` runs the five
scenarios on a VAE in which the packed archive is installed (5 of 5), `forge verify` runs
them again.

### The demonstration with 2.0

`demo/run.py` installs 1.0, upgrades to 1.1 on 2027-07-01 and to 2.0 on 2027-08-24 — a day
on which a request of 1.1 is in flight (R030) — and compares the same three tables. From
that day a submission is one call (the logic starts the workflow), an approval is the
approval of a pending change as the approver, and the decider of a step is read from the
kernel's evidence. Checks added for 2.0: the upgrade plan; nothing rewritten by the
upgrade; `migrate` (requests taken over, idempotent, ended requests and the ledger
untouched); the list of the requests read through the lenses; the pending change of a
request taken over; a reassignment and its return; the applied change with its evidence
and a second decision, which is refused with the state `applied`; the port `approve`
without a granted step; the list equal to the single reads; every approval under 2.0
proven by the kernel's evidence.

Result with 2.0 (PH-3 step 4; the schedules of the standard since part 7b), in memory and
on PostgreSQL 16: 97 checks pass — 92 until part 7b; the registration of the service
principal under its DID, the refusal of a DID of another authority and the change set of
the organisation's schedule add seven checks, the two direct commits of schedules are
gone —, 45 of 45
requests, 90 of 90 ledger entries and 24 of 24 balance rows equal the expected results;
1 request taken over at the upgrade, 11 approvals of pending changes, 5 escalations, the
10 refusals of the sample with their codes and the refusals of the policies of step 3.

**The count of timers.** The report counts the work timers fired while the clock goes
through the year (`timers_fired`): 47 on both backends. Step 4 reported 46 in memory and
40 on PostgreSQL with the same outcomes. No timer fired twice and none was missed: the
count was that of the ticks of the request that moved the clock, and the leader's loop of
the Server ticks every second as well, so a timer that fell due with the new instant was
fired by whichever came first — more often by the loop on PostgreSQL, where the request
takes longer to reach its own tick. Since part 4d (DEC-121) `run.timers` of `POST clock`
counts the timers the node applied on the VAE from just before the clock changed to the
end of the run, whoever ticked, so the same business time gives the same count.

### Part 4d (DEC-121): LV-21, LV-22, LV-23

| Finding | Since part 4d |
|---|---|
| LV-21 | resolved at the Server: approve, reject, withdraw and reassign on a pending change that ended answer `FLOW.TRANSITION_NOT_ALLOWED` (HTTP 409) with `{pending_change_id, state}`. The conformance adapter keeps the answer of BPA 1.0-rc12 (the state, no error) unless the request carries `refuse_ended: true`; the refusal becomes the rule with 1.0-rc13. The demonstration checks the refusal of a second approval. |
| LV-22 | resolved: the branch a scenario with a clock runs on in its isolated sandbox has no expiry. `leave-year` starts on 3 January 2000, grants the year, and closes it after the clock has moved to its end. |
| LV-23 | resolved: the ports `request` and `request_leave` are declared `serializable` and `retryable` in `logic/leave.yaml`. The kernel then compares what the submission read — the total of `read.balance`, the result of each query, the objects — again at its commit (`TXN.READ_SET_CHANGED`) and runs the submission again on the new state, where it is accepted or refused with `insufficient_balance`. `tests/concurrency.yaml` (not shipped) sends four submissions of two days at once against five days: two are accepted, two refused; on PostgreSQL (`forge test v2.0 --backend postgres --database …`) the four run in parallel on connections of their own. Before the change the same test gave one accepted submission and three `MODEL.KEY_CONFLICT`: the slug of a request counts the requests of the employee, so two submissions of one employee at the same moment collided on the slug before they could both reserve days — the balance was protected by accident, and the loser got an error that says nothing. With other slugs both would have been accepted, as the kernel test `crates/ubos-dvm/tests/read_sets.rs` shows with neutral data. |

### The findings of 1.x in 2.0

| Finding | In 2.0 |
|---|---|
| LV-1 | resolved: scenarios with a clock, a principal per step and step references (1.0-rc12), after the kernel fix K-3 below |
| LV-2 | remains: the Buk is built for the authority `acme` |
| LV-3 | resolved by step 4a: `forge test` installs the packed archive, so the tests of 2.0 are its shipped scenarios; no duplicate lifecycle or workflow, and the port `setup` does nothing |
| LV-4 | remains: links written by the logic are object identifiers in text fields |
| LV-5 | resolved: approval rule with approvers derived from the object, reassignment, `ctx.principal` in guards; what the rules cannot state is LV-17 … LV-21 |
| LV-6 | resolved: `target_expr` of a workflow action, `run.workflow` in the logic, the steps run as the requester |
| LV-7, LV-8, LV-11, LV-14 | resolved by 1.0-rc12 and used: `call`, typed fields and `date()`, details of a failure, map literals |
| LV-9 | resolved for an added optional parameter; every other change of a port is still breaking (LV-16) |
| LV-10 | resolved: `read.balance`; no balance objects |
| LV-12 | resolved in step 3: the origin of an instruction in the policies |
| LV-13 | resolved in PH-3 part 7b (DEC-126): 2.0 ships the schedules `leave-grant` and `leave-close` as `Schedule` objects of the standard, with the leave year of a firing computed from its slot (DM-2) |
| LV-15 | remains: the logic is host tier with L1 expressions |

### Generic changes of the kernel made for 2.0

None names leave; each is a separate commit.

| No. | Change | Why |
|---|---|---|
| K-1 | A workflow `action` step may carry `defer: true` and then runs as a deferring request, as a saga step may since 1.0-rc11 (`crates/ubos-dvm/src/workflows.rs`) | a workflow could not ask for an approval: its action failed with `RULE.DECISION_REQUIRES` |
| K-2 | The workflow instances a deferred process creates with `run.workflow` run after the commit that applies its pending change, and an instance created by `run.workflow` runs in the role of the principal who created it, as one of `start_workflow` does (`execution.rs`, `pending.rs`) | STD-ISA-056 instances of a deferred process were created by the applying commit and never advanced; under policy access their actions had no role |
| K-3 | A scenario with a clock runs on a feature branch of its isolated VAE, not on its `main` (`packages.rs`), at an installation and in `forge test` | on `main` every port of a Buk failed with `LOGIC.UNVERIFIED_ASSET`: the isolated VAE holds no verification record |
| K-4 | Route `POST /api/v1/pending/{vae}/changes/{id}/reassign {to, comment?}` of the Server (`crates/ubos-node/src/pending.rs`) | `reassign_pending_change` was reachable through the conformance adapter only |
| K-5 (4d) | The read set of a serializable process holds the totals read with `read.balance` and the results of the queries of its logic; they are compared at the head before the commit, and a function declares `serializable: true` as it declares `retryable` (`execution.rs`, `stateful.rs`) | LV-23: only the versions of objects read were compared, and only a request could name the mode |
| K-6 (4d) | `approve` and `withdraw_pending_change` with `refuse_ended: true` refuse an ended pending change with `FLOW.TRANSITION_NOT_ALLOWED` and its state; the routes of the Server ask for it (`pending.rs` of the kernel and of the Server) | LV-21 |
| K-7 (4d) | The branch of a scenario with a clock has no expiry (`ubos-version` branch metadata `lifetime: permanent`, `packages.rs`) | LV-22 |
| K-8 (4d) | `run.timers` of `POST clock` counts the work timers the node applied on the VAE since the clock changed, whoever ticked (`crates/ubos-node/src/server.rs`) | the count of fired timers differed between runs and backends |

## Version 2.1

Version 2.1 (PH-4 step 2, DEC-137, DEC-138) is version 2.0 with the fixes PH-3 left
(DEC-135, DEC-136). Version 2.0 is not changed: the PH-3 acceptance build uses it. `v2.1/`
is a copy of `v2.0/` with the changes below, each marked "2.1" in its file; `build.sh`
refuses any other difference between the two directories. 2.1 is released once, after its
second batch (part 2e); until then `v2.1/` is work in progress and its archive root changes.

### First batch (part 2a)

| Item | In 2.0 | In 2.1 | File |
|---|---|---|---|
| D-3: a balance with no figure | the port `Employee.balance` returns `null` for an account nothing was posted to, and a generated page shows no figure | the same four fields as for any account, with the balance 0 and 0 days reserved. An account without entries has no pending request — a submission against it is refused with `insufficient_balance` — so 0 is what the ledger and the requests give | `logic/leave.yaml` (`balance`) |
| D-4: two fields labelled Reason | `LeaveRequest.reason_code` and `LeaveRequest.reason` both have the label `Reason` | `reason` has the label `Rejection reason`; `reason_code` keeps `Reason`. The class goes to schema version 4 (LV-9: every change of a declaration takes the next version), without a lens (LV-24, fixed in the kernel in part 2f) | `model/leave.yaml` |
| The default of the reason (the Buk side of D-5) | the parameter `reason_code` of `Employee.request` is optional and the logic takes `none` for a missing one, but the declaration does not say so; a form offers an empty choice beside `none` | the port `Employee.request` names the starting value in its `ui` annotation, `ui: {defaults: {reason_code: none}}` (DEC-139 item 1), and a generated form starts from `none` and offers no empty choice. The parameter is declared as in 2.0: `default: none` on it is a breaking change of the class under BPA 1.0 and is refused (LV-25). `Employee` goes to schema version 4 (LV-9), without a lens | `model/organisation.yaml` |

The other side of D-3 is generic work of the Web client (part 2b): what a page shows for an
empty result of a query port.

### The upgrade 2.0 → 2.1

`forge verify --previous` accepts 2.1 as an upgrade of 2.0, and so does a Server: two
classes change (`LeaveRequest` 3 → 4 and `Employee` 3 → 4, annotations, classified
`additive`), the logic asset changes, no lens is added, no object is rewritten and nothing
is to be migrated. The first read of the shipped
scenario `leave-request` — the balance of an employee before anything is posted — expects 0
and 0 (2.0: `null`); the other steps and scenarios are those of 2.0.

Checked once by hand on a Server in memory, at the end of the demonstration of 2.0 (the
year 2027 of the sample, 39 stored requests, 26 ledger accounts): the plan names the one
class change with its lens; after the merge the stored versions and the ledger entries are
equal to those before, every request reads the same body in schema version 4 as it did in
version 3, and the balances read as before. That check was made with the first form of
2.1, which gave `LeaveRequest` an identity lens 3 → 4 (LV-24) and did not change
`Employee`; since part 2f the upgrade is checked by `build.sh` only.

### The demonstration stays on 2.0

`demo/run.py` ends with version 2.0 (97 checks) and does not install 2.1 in this part:
2.1 is not released yet, the demonstration is the evidence of the PH-3 acceptance build,
and the second batch changes what the demonstration must check (an expired last level, the
recorded approver after a reassignment). The demonstration installs 2.1 once, in part 2e;
until then 2.1 is verified by its shipped scenarios, by `tests/concurrency.yaml` and by the
upgrade check of `build.sh`.

### Findings of 2.1

| No. | Severity | Finding | Workaround in the Buk | Recommended generic fix |
|---|---|---|---|---|
| LV-24 | Medium | An installation gives a class change the lens of the **last** migration item the archive holds for the class, whatever step that lens maps (`crates/ubos-dvm/src/packages.rs`: the migrations are collected by class name). A class that has lenses for earlier steps can therefore take no later step without a lens: the step 3 → 4 of `LeaveRequest`, an annotation, was handed the lens 2 → 3 and refused — "the lens maps this class from its current schema version", which `forge verify` shows as `MODEL.INVALID_VALUE` without the message (LV-9). A lens needs at least one operation, and one whose backward direction is not exact (`default`) makes the step `breaking`. | The lens `LeaveRequest` 3 → 4 maps every reason code to itself (`map_enum`): exact in both directions, nothing rewritten. | Choose the migration item whose `from` is the current schema version of the class, and none when the archive holds none for that step. With that fix the lens 3 → 4 goes before 2.1 is released (part 2e). **Fixed in part 2f** (DEC-139 item 2): an installation takes the migration item whose `from` is the current schema version of the class; the identity lens is removed from `model/leave.yaml`. |
| LV-25 | Medium | A `default` declared on an existing parameter of a port is `port_changed`, `breaking` (`MODEL.MIGRATION_REQUIRED`; STD-CLS-050: of a port only `ui` and `description` are annotations; a changed `label` of a parameter is breaking as well). For a field the `label`, the `description` and the `default` are annotations. The Buk cannot tell a client that the optional `reason_code` of `Employee.request` stands for `none` without a new port. | None: the declaration of 2.0 stays, and the logic takes `none` for a missing reason as before. A fourth submission port only for a preselected choice is not worth its cost (LV-9, LV-16). | One of: (a) BPA 1.0.1 counts `label`, `description` and `default` of a parameter as annotations when the parameter stays optional — a change of the standard, for step 1; (b) a presentation hint in `ui` of the port, which is an annotation today (as `ui.approval`, DEC-135), read by the Web client in place of the parameter's `default`. **(b) built in part 2f** (DEC-139 item 1): `ui.defaults` of a port names the starting values of its parameters, and the form of the port (`POST port`) gives them as the defaults of the fields that declare none; (a) is a clause finding for BPA 1.0.1. |

## Findings

Each finding names what the kernel or Forge could not do for this Buk, the workaround used
here and the smallest generic change that would remove it. Nothing in `crates/` was changed
for 1.x; the generic changes made for 2.0 are listed above. LV-16 … LV-23 are the findings
of 2.0, LV-24 and LV-25 those of 2.1 ("Findings of 2.1" above).

| No. | Severity | Finding | Workaround in the Buk | Recommended generic fix |
|---|---|---|---|---|
| LV-1 | High | The scenarios of a Buk run at every installation and upgrade on a sandbox of the target VAE, with its data and at its date; a failing scenario refuses the installation (`PKG.VALIDATION_FAILED`). A scenario has one principal, no clock, no reference to the result of an earlier step, and no update (an update needs the base version). A business flow with dates or several actors cannot be shipped: a scenario of January 2026 would refuse the upgrade of July 2027. In `forge test` a `read` step does not resolve a URI, though `forge verify` does. | Shipped scenarios use their own objects and no day of a year (`tests/shipped.yaml`); SCN-601 … SCN-607 are `kind: scenario` tests, which are not shipped. | Scenario members `clock` (the instant of the sandbox run), `principal` per step, labels with references between steps; run a scenario on an empty sandbox or with a declared fixture; resolve URIs in the `read` step of `forge test`. |
| LV-2 | Medium | Canonical URIs carry the authority of the VAE: the `lifecycle` of a class, the calendar in an expression, the references of seed objects. A Buk is therefore built for one authority. | Built for `acme`. | An authority-relative URI form that a VAE resolves to itself. |
| LV-3 | Medium | The fixture of `forge test` loads the seed on `main` and does not install the archive (FG-2, FG-7): the objects of `sheets/` are missing, and a seed of a configuration class is refused (`VER.CHANGE_SET_REQUIRED`). A lifecycle and a workflow definition must be of exactly the classes `Lifecycle` and `WorkflowDefinition`; a subclass is not found. | Decision tables are of the subclass `LeaveDecisionTable` with direct writes and are seed data. The lifecycle is declared a second time by the port `LeavePolicy.setup`, the workflow a second time in `tests/acceptance.yaml`. | Build the fixture of `forge test` by installing the packed archive. |
| LV-4 | Low | `read.get` gives no slug or URI of an object, so a program cannot write a `reference` to an object it read. | Links written by logic are object identifiers in text fields; the kernel does not check them. | `uri` in the result of `read.get`. |
| LV-5 | Medium | The kernel's approval rules name constant principals or roles: an approver derived from the data of the object (the manager of the requester) cannot be named, and a pending change cannot be reassigned. A guard has no `ctx.principal`. | Approval steps, the current approver, escalation and the two segregation-of-duties refusals are logic of the ports. | An approver expression over `this`; reassignment of a pending change; `ctx.principal` in guards. |
| LV-6 | Medium | A workflow action names a constant target, so an instance cannot act on the object it was started for; logic cannot start a workflow, so submission and the start of the escalation are two calls; an action runs as the principal who started the instance. | The action calls the fixed policy object with the request as a parameter; the caller starts the instance. | `target` as an expression over the variables; an instruction that starts a workflow in the commit of the process. |
| LV-7 | Medium | An asset cannot call its own functions: static analysis reports `unbounded_recursion` for any `run.logic` on the own asset, and at run time `run.logic` needs an import pinned to a version hash, which Forge does not write. A helper as a port is callable by everybody who holds its permission. | The posting of the ledger and the action log are repeated in the functions. | A call statement for functions of the same asset; Forge pins the imports between the assets of a project. |
| LV-8 | Medium | In a host program the parameters of a port and the fields returned by `read.get` are untyped: a date is text, date functions fail with `LOGIC.TYPE_ERROR`, and L1 has no conversion from text to a date. | The request is created first and its port `submit` runs in the same commit, where `this` is typed; a request compares its own year. | Type the parameters from the port declaration and the fields of `read.get` from the class; `date(text)`. |
| LV-9 | Medium | Every change of a class declaration needs the next schema version, and a new optional parameter of a port is classified `breaking` (`MODEL.MIGRATION_REQUIRED`). `forge verify` reports the first as `MODEL.INVALID_VALUE` without the message. | Version 1.1 adds the port `request_leave_with_reason`; `Employee` goes to schema version 2 without a change of its fields. | Classify an added optional parameter as compatible; carry the message of an error into the findings of `forge verify`. |
| LV-10 | Medium | Logic cannot read a ledger balance: no instruction sums entries or reads a projection. | `LeaveBalance` objects hold the balance and the reserved days; the logic writes them in the commit of every posting, and the tests compare them with the projection. | An instruction that reads the balance of a ledger key. |
| LV-11 | Low | `fail` takes a constant message and no details. | The refusal `insufficient_balance` names the rule; the figures are read with `Employee.balance`. | `message` as an expression, or a `details` member. |
| LV-12 | Medium | The writes of a port's logic are authorised as writes of the caller (seen in the code of the kernel, not tested with policies): a policy cannot allow the writes of a class only through its ports. Whoever may approve can also write the working fields of a request or append an entry directly; only the state and the read-only fields are protected. | The lifecycle protects the state, the period, the days and the balance of a request. | A context member that names the port and asset a write comes from, usable in policy conditions. **Built in PH-3 (steps 2c and 3):** `origin`, `origin_port` and `origin_asset`; the policy `leave-logic` uses them and the demonstration checks the refusals. |
| LV-13 | Low | `Schedule` and `Subscription` are classes of the node, not of BPA: a Buk cannot ship a schedule that `forge verify` knows. | The demonstration creates the schedules for `grant` and `close`. | A schedule as an item kind of a Buk. |
| LV-14 | Low | Small gaps met on the way: L1 has no list concatenation and no map literal, so a program cannot build a list result (the history is a query, not a port); an integer becomes a decimal only through `round(x, 0)`; the `ledger_key` of `commit.append` is not copied into the body; `advance` of `forge test` does not fire workflow timers (`set_now` does); the fixture of a test is created at the clock the previous test ended with; a subset match compares lists position by position and in full. | Stated in comments where met. | — |
| LV-15 | Low | L2 has no date or calendar function and is not enabled in `forge verify` (FG-12). | The logic is host tier with L1 expressions. | Date and calendar functions in L2; L2 in the clean VAE of `forge verify`. |
| LV-16 | Medium | Every change of a declared port other than an added optional parameter is `breaking` — its description, its guards, its states, its removal — and an upgrade with a breaking change is refused (`MODEL.MIGRATION_REQUIRED`). (The removal of a class was not tried.) | The ports of 1.x are kept word for word and pass the call on to new ports that carry the guards; `LeaveBalance` stays declared. | Classify a changed description or label of a port as an annotation; let a major version retire a port or a class and add guards, with the plan showing it. |
| LV-17 | Medium | A governance sheet selects a class, not a port: `approvals` on a class makes every command port of it require the approval, and a decision's `when` cannot name the port. | The port that needs the approval (`grant`) is the only command port of a class of its own, `LeaveStep`. | A port qualifier in a selector, or the port in the context of a decision. |
| LV-18 | Medium | A step of a shipped scenario cannot decide a pending change, and a `call` step does not defer. | The scenarios stop at the approval the kernel asks for; approvals run in the demonstration. | Steps `approve`, `reject` and `reassign` of a scenario (with `as`), and `defer` on a `call` step. |
| LV-19 | Medium | The changes of a pending change are computed when it is requested and applied as they are: `today()` is the day of the request, not of the approval; a rejection of the kernel leaves the object untouched. | The pending change only marks the step as granted and starts the workflow `leave.decided`, which completes the request at the day of the approval; a rejection is a port with guards, not the kernel's `reject`. | A port to run when a pending change is applied or rejected (`on_approved`, `on_rejected` of the approval rule), in the applying process. |
| LV-20 | Medium | No instruction reads a pending change or its approvals, and only the named approver reassigns one: a deadline cannot move a pending change to the next approver, and the logic cannot record who approved. | An escalation supersedes the step — which invalidates its pending change — and asks again for the next approver; the history names the approver assigned, and the decider is read from the evidence of the kernel. | An escalation rule of the approval requirement (`escalate_after`, `escalate_to`), and the approvals of the applying process in `ctx`. |
| LV-21 | Low | A decision on a pending change that has ended answers its state with no error. **Resolved in part 4d** (above). | The demonstration treated the answer as `not_pending`. | `FLOW.TRANSITION_NOT_ALLOWED` for a decision on an ended pending change, as a reassignment answers. |
| LV-22 | Low | The branch of a scenario lives as long as a feature branch, so a scenario with a clock cannot span a year. **Resolved in part 4d** (above). | `leave-year` started on 27 December. | No expiry of the branches of an isolated sandbox. |
| LV-23 | Medium | A balance read with `read.balance` and the pending requests found by a query are not part of the conflict check of a commit: two submissions of one employee at the same moment can both pass `insufficient_balance`. Under 1.x the update of the balance object made them conflict. **Resolved in part 4d** (above). | None in the Buk. | A ledger rule for the minimum total of an account (checked at commit), or a read set entry for `read.balance`. |

---
id: UBS-STD-10-02
title: BPA Standard — Instructions run.* and emit.*
status: draft
phase: PH-0
depends_on: [UBS-STD-10]
---

# Instructions `run.*` and `emit.*`

## 1. `run.*`

### STD-ISA-050 — `run.port`
- **Clause:** Invokes a port on an object or class, synchronously within the current process (shared unit of work, STD-TXN-002).

  | Aspect | Value |
  |---|---|
  | Params | `target: uri`, `port: text`, `params: map` |
  | Result | the port's result type |
  | Errors | the port's declared errors, plus `MODEL.PORT_NOT_IMPLEMENTED`, `FLOW.PORT_UNAVAILABLE`, `FLOW.GUARD_FAILED`, `RULE.DECISION_DENIED`, `RULE.DECISION_REQUIRES`, `IAM.DENIED` |
  | Determinism | as the port's implementation |
  | Cost | 20 plus the callee's consumption (shared budget) |
  | Authorization | the port's `permission` |

  Decisions returning `require` MUST raise `RULE.DECISION_REQUIRES` with the list of required steps. The caller may catch it only to report. It MUST NOT be converted into success.

  A port implementation names `<asset>#<function>`; the function sees the target as `this` and its identifier as `self_id` (DEC-044).
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-3400…3429
- **Satisfies:** FR-MODEL-031, FR-FLOW-022, FR-RULE-051
- **Notes:** Nesting depth is limited by the profile (default 32). Since 1.0-rc3 (DEC-071): before the implementation runs, in this order, the port must be available in the object's lifecycle state (`states` of the declaration, and the transition it names must leave the state; `FLOW.PORT_UNAVAILABLE` with `{port, state}`), the permission is checked, the decisions of a command port are evaluated (STD-LGS-031), and the port's `guards` — L1 booleans over `this`, `params` and `ctx` given as text — are evaluated, every failing one reported in `FLOW.GUARD_FAILED` `{port, failed: [{guard}]}`; the guards evaluated are recorded in the rule binding of the commit (STD-TIME-040). Since 1.0-rc9 (DEC-101, finding L-6): the context of a guard is `this`, `params` and `ctx` only. It has no `now`, so that a guard gives the same result when the process is replayed or simulated; a guard on a cut-off compares an instant that the invocation carries in `params` (or a field of `this`) with `cutoff(…)` of a calendar (STD-EXPR-005, STD-KIND-030). Since 1.0-rc12 (DEC-117, findings LV-5, LV-8): a guard reads `ctx.principal` (STD-LGS-041); the parameters the implementation receives have the types the port declares, so a `date` parameter is a date and not its text (STD-CONF-005 for host programs).

### STD-ISA-051 — `run.super`
- **Clause:** Invokes the next implementation of the current port in the linearization (STD-CLS-020), with the same or refined parameters.

  | Aspect | Value |
  |---|---|
  | Errors | `MODEL.PORT_NOT_IMPLEMENTED` |
  | Cost | 10 plus the callee |
  | Authorization | none additional |
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-3430…3439
- **Satisfies:** FR-MODEL-033
- **Notes:** —

### STD-ISA-052 — `run.logic`
- **Clause:** Calls a function exported by a verified logic asset (a library), pinned to the version recorded in the caller's imports.

  | Aspect | Value |
  |---|---|
  | Params | `asset: uri`, `function: text`, `args: list` |
  | Errors | `LOGIC.UNVERIFIED_ASSET`, `LOGIC.ASSET_QUARANTINED`, the callee's errors |
  | Determinism | as the callee |
  | Cost | 10 plus the callee |
  | Authorization | `execute` on the asset |

  Imports are `{name, version}` items with the version hash of the library (DEC-044).
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-3440…3449
- **Satisfies:** FR-LOGIC-043, FR-LOGIC-082
- **Notes:** —

### STD-ISA-053 — `run.decision`
- **Clause:** Evaluates a decision table (FR-RULE-041) with typed inputs and returns its outputs under the table's hit policy. The table version is recorded in the rule binding.

  | Aspect | Value |
  |---|---|
  | Params | `table: uri`, `inputs: map`, `asof: date?` (default: process `asof`) |
  | Errors | `RULE.NO_MATCH` (policy `unique` or `first` without a match), `RULE.MULTIPLE_MATCH` (`unique`) |
  | Determinism | `snapshot` |
  | Cost | 10 + 1 per row evaluated |
  | Authorization | `evaluate` on the table |
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-3450…3469
- **Satisfies:** FR-RULE-041, FR-RULE-043
- **Notes:** Since 1.0-rc8 (DEC-091): the table is evaluated as in STD-LGS-040, in its version valid at `asof`, and the result is its `outputs`; the versions of the tables a process evaluated are listed in the `tables` member of the rule binding of its commit (STD-TIME-040). An unknown table is `IAM.NOT_FOUND`.

  Since 1.0-rc10 (DEC-105; findings T-8, T-9, M-5, M-6 of PH-2 step 5): the table is an object of `DecisionTable` or of a class below it, named by its canonical URI; a URI of another tenant names no table (`IAM.NOT_FOUND`). Where attachments name the table, the version is the one its attachment in force chooses, and the table fails with `QRY.NOT_FOUND_AT_TIME` when no attachment in force includes the context (STD-LGS-046). The L1 function `decide` evaluates a table in guards and sheets (STD-LGS-045).

### STD-ISA-054 — `run.validate`
- **Clause:** Evaluates validations, invariants and commit-point declarations for proposed changes without committing, and returns all findings (the validation preview).

  | Aspect | Value |
  |---|---|
  | Params | `changes: list<change>` or `target: uri` (for current unit-of-work changes) |
  | Result | `{violations: list<explanation>, warnings: list<explanation>}` |
  | Determinism | `snapshot` |
  | Cost | 20 plus the evaluation work |
  | Authorization | `read` on the targets |
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-3470…3479
- **Satisfies:** FR-RULE-035, FR-AI-045
- **Notes:** Since 1.0-rc2 (DEC-067): one of `changes` and `target` is given; with `target`, the changes of the current unit of work on that object are previewed. The preview does not stop the process: a unit of work with error-level violations still fails at its commit.

### STD-ISA-055 — `run.async`
- **Clause:** Requests a new process (a job) to run a port or logic function after commit, with the current process as its parent. The job is created through the outbox.

  | Aspect | Value |
  |---|---|
  | Params | `target: uri`, `port: text` or `asset/function`, `params: map`, `not_before: instant?`, `priority: integer?`, `idempotency_key: text?` |
  | Result | `{job_id}` |
  | Determinism | `deferred` |
  | Cost | 20 |
  | Authorization | as for the target port or function |

  The job request is an effect of type `Job` whose payload holds `job_id`, `port`, `params`, `not_before` and `parent_process` (DEC-044).
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-3480…3489
- **Satisfies:** FR-TXN-014, FR-EVT-031
- **Notes:** —

### STD-ISA-056 — `run.workflow`
- **Clause:** Starts an instance of a workflow definition in the commit of the process.

  | Aspect | Value |
  |---|---|
  | Params | `definition: uri`, `variables: map?`, `instance_id: uuid?` |
  | Result | `{instance_id, definition_version}` |
  | Errors | `IAM.NOT_FOUND`, `MODEL.INVALID_VALUE`, `MODEL.DECLARATION_INCOMPLETE` |
  | Determinism | `snapshot` |
  | Cost | 20 |
  | Authorization | `execute` on the definition |

  The instance is created by the commit of the process, pinned to the version of the definition at the snapshot, with the principal of the process as its initiator (STD-TXN-090). It does not exist when the process does not commit — on an error, on a discarded unit of work or while its changes wait as a pending change. Its first steps run after the commit, as those of an instance started by the workflow operation. Without `instance_id` the identifier is drawn from the entropy of the process (STD-CTX-010). The variables are checked as at a start (STD-TXN-090).
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-6885…6894, VER-CONF-6980…6984
- **Satisfies:** FR-FLOW-061, FR-LOGIC-015
- **Notes:** Since 1.0-rc12 (DEC-117, finding LV-6). Submitting a request and starting its escalation are one commit: either both exist or neither.

  Since 1.0-rc13 (DEC-126; DEC-119, DEC-121 item 2, DEC-124 item 2; parts 4c and 5c of PH-3):
  - **The role of the instance.** The instance runs in the role and the kind of the principal of the process that started it (STD-TXN-090): its action steps see `ctx.role` of that process, and none when the process had none.
  - **A deferred request.** When the process stores a pending change (STD-TXN-060), no instance is created at the request: the result of the instruction still names the `instance_id` the instance will have. The commit that applies the pending change creates the instance, which takes its first steps after that commit, with the requester as its initiator and in the role and kind of the deferring process — not in those of the approver. A pending change that ends without being applied creates no instance.
  - **Evidence.** The approval evidence of the pending change is that of the applying commit; an implementation that keeps audit records carries it to the commits of the instance (STD-LGS-043).

## 2. `emit.*`

### STD-ISA-070 — `emit.event`
- **Clause:** Emits a declared business event after commit.

  | Aspect | Value |
  |---|---|
  | Params | `type: text` (declared on the class), `subject: uri`, `payload: map` (validated against the declared schema) |
  | Result | `{event_id}` |
  | Errors | `EVT.UNKNOWN_EVENT_TYPE`, `MODEL.CONSTRAINT_VIOLATED` (payload) |
  | Determinism | `deferred` |
  | Cost | 20 |
  | Authorization | `emit` on the subject's class |
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-3500…3514
- **Satisfies:** FR-EVT-011, FR-EVT-013
- **Notes:** **Phase note:** PH-1 step 10c (DEC-067): the instruction is in BPA 1.0-rc2 and the reference implementation runs it; its vectors are written with the event declarations of step 15.

### STD-ISA-071 — `emit.notify`
- **Clause:** Requests a notification from a template to recipients (principals, roles or relations) after commit. Rendering happens per recipient with that recipient's permissions (FR-NTF-012).

  | Aspect | Value |
  |---|---|
  | Params | `template: uri`, `subject: uri`, `recipients: list`, `channels: list?`, `priority: enum?`, `action: port-ref?` (for Action Messages) |
  | Result | `{notification_id}` |
  | Determinism | `deferred` |
  | Cost | 20 + 2 per recipient |
  | Authorization | `notify` on the subject |
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-3515…3524
- **Satisfies:** FR-NTF-011, FR-OFFICE-061
- **Part:** `Notifications` — optional part, not part of BPA 1.0 (STD-CONF-006, DEC-117)
- **Notes:** Since 1.0-rc8 (DEC-094):
  - **Templates.** A template is an object of the genesis class `NotificationTemplate` with `title` and `body`; `{{this.<field>}}` placeholders take the subject's values.
  - **Recipients.** Recipients are DIDs, `role:<name>` (the principals of the adapter's directory with that role, operation `principal`) or `relation:<name>` (the principals the subject's relation reaches, STD-LGS-050); other forms fail with `MODEL.INVALID_VALUE`.
  - **Rendering.** After commit, each recipient and channel gets an effect `notification` with `{notification_id, recipient, channel, priority, title, body, action}`, rendered with the recipient's clearances and masks (STD-LGS-052); hidden fields render empty. A process that fails sends nothing.
  - **Defaults.** `channels` defaults to `in_app`, and `priority` to `normal` (`low`, `normal`, `high`).

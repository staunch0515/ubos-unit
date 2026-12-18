# BPA 1.0.0-rc10 — Release notes

Release candidate 10 of BPA 1.0 (PH-2 step 6a, DEC-105): BPA 1.0-rc9 with the findings of the
saga model (PH-2 step 2b), of the kernel parts 4b–4e (PH-2 step 4, DEC-102) and of the kernel
parts 5a–5d (PH-2 step 5, DEC-104). The kernel parts 6b–6f implement this text and the kernel passes
its claimed vectors (part 6f); the tag `bpa-v1.0.0-rc10` is set and signed by the owner
(DSN-BPA-001) on the merge commit of step 6, and the candidate is frozen once tagged. The manifest (`release/1.0-rc10/manifest.json`) lists every file with its
SHA-256. BPA 1.0-rc9 stays frozen as tagged.

## Content

| Item | Value |
|---|---|
| Profiles | Core, Bitemporal, Ledger, Proof, Governance, Protocol |
| Clauses | 247 (scope by phase, `scope.json`, base 1.0-rc9, phase PH-2): the 243 clauses of BPA 1.0-rc9 and 4 new ones (STD-TXN-081, STD-LGS-045, -046, -047) |
| Schemas | 59: those of BPA 1.0-rc9 and `DAT-SagaOutcome`, `DAT-TableWarning`, `DAT-RuleAttachment`, `DAT-RuleTest` |
| MUST clauses with a vector range | 209, 209 covered (`coverage.md`) |
| Vectors | 2,305: those of BPA 1.0-rc9 without the 10 superseded ones, and 147 new ones |

## Changes since BPA 1.0-rc9

Clauses are changed in place; each change is marked "Since 1.0-rc10 (DEC-105, finding …)". The
findings are those of `verify/models/reports/README.md` §7.4 (S), `verify/reports/ph2-4/` §3
(B, W, C, E) and `verify/reports/ph2-5/` §3 (T, M, S5, G).

### Sagas (S-1…S-6)

- **STD-TXN-081 — Saga outcomes, timeouts and concurrent executions** (new; VER-CONF-2815…2831; `DAT-SagaOutcome`):
  - the outcome of every step and compensation process — `ok`, `error` or `timed_out` — is recorded once under the key `(saga, step, attempt, phase)`, and the execution acts only on recorded outcomes (S-2);
  - a timeout is recorded under the key before the saga acts on it, which fences the attempt (S-1);
  - a step declares `timeout` and `on_timeout: fail | escalate`; the status `escalated` is new (S-4; `DAT-Saga`);
  - every transition of the saga is a commit on the head of the saga object as base (S-5);
  - the timeout also applies to compensations, and a failed or timed-out compensation is attempted again up to `max_attempts` (S-6).
- **`FLOW.STEP_TIMED_OUT`** is registered (STD-ERR-002).
- **Formal model:** `verify/models/saga.tla` follows the clause (`reports/README.md` §7.6); DSN-DVM-564…566 and VER-FORM-0101 are reworded (S-3).

### Pending changes and approvals (B-2…B-7, C-2, C-3, C-7, C-11)

- **Deferred commits** (STD-TXN-060; VER-CONF-2205…2212; `DAT-PendingChange`):
  - a pending change holds the transitions, guards, table versions, attachment versions and effects of its process, and its effects are released with the applying commit (B-2, B-4, T-7);
  - validation at the request is a MAY (B-3, no vector);
  - a deferred request repeated under its idempotency key answers with its pending change (B-5);
  - the fifth final state `withdrawn` and the events `PendingChangeRequested`, `…Applied`, `…Rejected`, `…Expired`, `…Invalidated`, `…Withdrawn` (B-7);
  - the delegations of the approvals are checked again at the commit (C-11).
- **Approval requirements and separation of duties** (STD-LGS-041, -042; VER-CONF-5143…5147, -5155…5159): delegations at the commit and their revocation (C-11); the same rules for change sets (G-4); universal sheet blocks also apply to change sets (G-10).
- **Approval evidence** (STD-LGS-043, STD-VER-001; VER-CONF-5174…5176; `DAT-Commit`): the evidence `approvals: [{pending_change_id | change_set_id, preview, approvers, decisions}]` is part of the hashed commit record (C-2), is shown by `commit_info` and `commit_record` (C-3) and lists the decisions (C-7).

### Change sets (G-1…G-4)

- **One approval mechanism** (STD-VER-020, -021; VER-CONF-1316, -1335…1339; `DAT-ChangeSet`):
  - a change set into a protected branch needs one approval by a principal who is not one of its makers, unless the sheets of the target declare other requirements for it (G-1);
  - the requirements and the makers are members of the change set, fixed at submit (G-3);
  - eligibility, order, delegation, separation of duties, `expires_in` and the evidence are those of pending changes (G-2, G-4).

### Decision tables (T-1…T-13)

- **STD-LGS-040** (VER-CONF-5112…5122; `DAT-TableWarning`): the declaration is checked at the commit (T-1); gaps and overlaps are warnings of the commit (T-2), also when the check itself fails (T-13); date literals and the representative points of dates (T-5, T-6); table versions through a deferred commit (T-7); classes below `DecisionTable` (T-8); naming by canonical URI (T-9).
- **STD-ISA-053** (VER-CONF-3453…3456): failures of `run.decision` (T-10).
- **STD-LGS-045 — Decision tables in sheets and guards** (new, T-11; VER-CONF-5385…5393): the L1 function `decide(table, v1, …, vn)` in guards, and as the value of a sheet declaration (`property: decide(…).member;`); STD-EXPR-005 lists the function.

### Rule attachments (M-1…M-11)

- **STD-LGS-046 — Rule attachments** (new; VER-CONF-5885…5913; `DAT-RuleAttachment`): the genesis Definition class `RuleAttachment` attaches a sheet or a table to a scope `{vaes, branch_kinds, classes}` for a valid-time period (M-1, M-4); the attached mode by existence (M-2) and dates (M-3) as DEC-104 decided; priority and version pin for tables; the event `RuleAttachmentEnded`; `attachments` in the rule binding (M-6, STD-TIME-040; `DAT-RuleBinding`), after the sheet versions in the bindings of a cascade (M-5); the head of an ended attachment (M-9); the authoring checks of sheets take attachments into account (M-11, STD-LGS-022).
- **Create with a closed period** (M-7, STD-TIME-011): `valid: {from, to}` on a create.

### Simulation (S5-1…S5-14)

- **STD-LGS-044** (VER-CONF-5186…5199): a control re-run without candidates, and `changed` against it (S5-4); re-runs with the recorded request and the recorded `now` (S5-2, S5-14); candidates keep their valid time (S5-3, G-8); ended rules (S5-5); the error code of a failed call (S5-1); classes below the rule classes and `RuleAttachment` as candidates (S5-13); checks before the run (S5-8, S5-12); the run does not void the approvals of its change set (S5-7).

### Rule tests (G-5)

- **STD-LGS-047 — Rule tests** (new; VER-CONF-5915…5929; `DAT-RuleTest`): the genesis Definition class `RuleTest` with the kinds `declarations`, `decision`, `validation` and `table`; a run on a branch or on the merged state of a source and a target; the gate of merges into protected branches (`RULE.TESTS_FAILED`), which runs every live test; the summary `rule_tests: {tests, passed}` in the commit record of the merge.

### Protocol (B-6, W-10, G-9)

- **`mutate`** (STD-PROTO-010; VER-CONF-5462, -5463): a port call always defers and answers with its pending change (B-6); a repeated request answers with the pending change as it is now (B-5).
- **Work requests** (STD-PROTO-014; VER-CONF-5635…5645): `approve`, `withdraw`, `delegation`, `start_workflow`, `deliver_event`, `complete_task` and `rule_tests` as `mutate` kinds, with the permissions `change.approve`, `delegation.give`, `workflow.start`, `event.deliver`, `task.complete` and `rule.test`.
- **`pending_change`** as a `query` kind (STD-PROTO-015; VER-CONF-5671, -5672); `commit_info` shows the evidence.

### Smaller changes (E-3, E-4, E-7, E-8, W-7)

- **`money()`** (E-3, STD-EXPR-005; VER-CONF-4593): the amount is a number; text is a type error.
- **Restatement** (E-4, STD-TIME-042): always a recorded process.
- **Projections** (E-7, E-8, STD-KIND-033; VER-CONF-2798): the name is a slug; `verify_projections` may return more than `findings`.
- **Tasks outside workflows** (W-7): no clause. `Task` and `WorkQueue` stay platform classes outside BPA 1.0, like `Job` (DEC-076); the standard has the tasks of workflows (STD-TXN-091) and their request kind `complete_task`.

### Adapter operations (STD-CONF-005)

- New: `withdraw_pending_change`, `attachments`, `rule_scope`, `rule_tests`.
- Changed: `approve` and `pending_change` (state `withdrawn`), `delegation` (`revoke`), `change_set` (`principal`, the approval members, `requirements`), `simulate` (`control`), `run_saga` (`outcomes`, `escalated`), `execute` (`process: {saga, saga_step}`), `commit_info` and `commit_record` (`approvals`, `rule_tests`), `journal` (`outputs.error` of a failed process).
- A commit result carries the warnings of decision tables and sagas in `warnings`.

### Design and verification items revised (no clause change)

DSN-DVM-564, -565, -566 (S-1…S-6), DSN-DVM-710 (M-4), DSN-DVM-746 and the state machine of
pending changes (B-7), VER-FORM-0100, -0101; new VER-INSP-9008. `approval.tla` has the
withdrawal (`reports/README.md` §6.7).

## Choices made where a report left one open

- **STD-TXN-081 is a clause of its own**, not text of STD-TXN-080; the default timeout of a step is the implementation's and may be none.
- **B-3** is a MAY without a vector: a vector would make the validation at the request a MUST.
- **C-7:** the evidence lists the decisions in full; it does not reference them by hash.
- **C-11:** a delegation must be in force when the change is applied; one that ended by its `until` voids the approval like a revoked one.
- **G-1:** there is no declaration that removes the default on a protected target; unprotected targets without a declaration keep "one approval by any principal". The duty check of a change set is on the objects its preview changes.
- **T-11:** `decide` takes the inputs by position; a computed declaration is compared by its text in the static checks.
- **M-1:** `RuleAttachment` is a genesis class (not a platform class); attachments are written as objects.
- **S5-3 with S5-2:** candidates keep their valid time and re-runs take the recorded `now`, so a rule written today does not apply to past calls unless it is backdated on the source branch.
- **S5-13:** `RuleAttachment` is a candidate class; `RuleTest` is not.
- **G-5:** four kinds are standardised; the kind `call`, fixtures, hypothetical objects and coverage are implementation extensions. The gate runs every live test of the merged state.
- **G-9, W-10:** the request kinds and the permission names above.
- **E-3:** text is not accepted by `money()`.
- **E-7:** a projection name is a slug.

## Superseded vectors

Ten vectors of BPA 1.0-rc9 are kept as released and excluded from this release
(`vectors/superseded.txt`, STD-CONF-030):

| Superseded | Reason | Replacement |
|---|---|---|
| VER-CONF-1311 | the rejection of a change set is recorded as an approval item (STD-LGS-043, finding G-1) | VER-CONF-1316 |
| VER-CONF-5180…5184 | a simulation compares with a control re-run and re-runs at the recorded `now`, so a candidate that is not backdated no longer applies to past calls (findings S5-2, S5-4) | VER-CONF-5186…5190 |
| VER-CONF-5613…5616 | the genesis class `ChangeSet` declares `requirements` and `makers`, so the commits that write a change set have other identifiers; a change set into `main` needs an approver other than its maker (findings G-3, G-1) | VER-CONF-5646…5649 |

Every other vector of BPA 1.0-rc9 is unchanged and passes on the reference model of this
release; 57 of them are kept as released where the model now returns more than they expect
(subset matching).

## Errata

Defects found by the kernel parts while the candidate is open (DEC-101 item 3, DEC-105); the
tag `bpa-v1.0.0-rc10` is not yet set, so vectors that 1.0-rc10 added are corrected in place,
and vectors released in BPA 1.0-rc9 are untouched.

| Date | Finding | Erratum |
|---|---|---|
| 2026-12-18 | F-1 of PH-2 step 6b | **Effect identifiers of a deferred process** (STD-TXN-060, B-2). The clause says that the outbox items of the deferring process are written by the applying commit "with their effect identifiers of the deferring process"; the reference model (`tools/bpa/approvals.py`) wrote them under the identifier of the applying process, and VER-CONF-2205 expected `<applying process>/1`. The clause is unchanged. The reference model now releases the held effects as `<deferring process>/<n>`, the identifiers `emit.event` answered at the request, and VER-CONF-2205 expects them. No other vector changed. VER-CONF-2205 is new in 1.0-rc10 and is not superseded (STD-CONF-030 protects the vectors of a released version). |

## Known limits

- **Kernel.** The kernel implements this candidate since PH-2 step 6f (DEC-105): its conformance test takes 1.0-rc10 as the release in implementation and claims 2,123 vectors, all passing in memory and on PostgreSQL (`verify/reports/ph2-6/`). Not claimed, for later steps of PH-2: STD-ADDR-003, -004, STD-CLS-023, -050, -060…062, STD-CTX-031, STD-ISA-071, -081…083, STD-LGS-050…052, STD-OBJ-010, -011, STD-PROTO-021 and STD-VER-082 (EXIT-2-01).
- **Commit identifiers.** Commits that carry approval evidence or a rule-test summary, and commits that write a `ChangeSet` object, have other identifiers than under 1.0-rc9.
- **Formal models.** `saga.tla` was checked at the CI bounds and at one bound with two attempts, and `approval.tla` with the withdrawal at the CI bounds; the exhaustive runs at the stated bounds are open. `approval.tla` does not model a delegation that ends before the commit.
- **Single-principal VAEs** cannot merge a change set into a protected branch (G-1).
- **Not in this release:**
  - lists of pending changes and of tasks by approver or assignee as request kinds;
  - tasks and work queues outside workflows (W-7);
  - a class scope for the attachment of a table (M-10, step 9);
  - a permission of its own for evaluating a table (T-12, step 8);
  - the option to apply candidates of a simulation from the start of the window (G-8, step 16);
  - `decide` in validations, derived fields, selector qualifiers and table cells;
  - the limits listed for BPA 1.0-rc9 that this release does not lift.

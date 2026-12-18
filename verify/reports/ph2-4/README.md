# PH-2 step 4 — approvals and work in the kernel, BPA 1.0-rc9 (DEC-101)

| Item | Value |
|---|---|
| Scope | Parts 4a–4e of DEC-101: BPA 1.0-rc9 opened on 1.0-rc8 with the fixes of findings A-1…A-8, L-1…L-12, P-1…P-7, R-1, R-4…R-6 and the design items D-1…D-5 (4a); deferred commits and pending changes (4b); approval requirements, separation of duties and approval evidence (4c); tasks, work queues, service levels, escalation and delegation (4d); the kernel aligned with 1.0-rc9, the claims of the conformance test, the PostgreSQL run of every vector and this report (4e). |
| Crates | Kernel modules `crates/ubos-dvm/src/{pending,approvals,tasks,delegation}.rs`; store migrations `0018_pending_change.sql` and `0020_work.sql` (no migration 0019); Server route groups `crates/ubos-node/src/{pending,work}.rs`; 4e in `ubos-dvm`, `ubos-ledger`, `ubos-model`, `ubos-expr`, `ubos-store` and `ubos-node`. No finance vocabulary in non-test kernel code (EXIT-2-04). |
| Execution | AI sessions in separate worktrees, merged by the coordinating session: one session for 4a; 4b and then 4c in sequence, 4d in parallel with them; one session for 4e. Commits `f61df08` (opening), `f0775a1`, `1708a77`, `ac02532`, `264740a`, `1b441bb` (4a), `2c21d71`, `faac44d` (4b), `e327fcb`, `41c133d` (4d), `f4b8f4d` (merge of 4b and 4d), `ccf9378` (4c), `b2eaa2d` (4e), `d59ded2` (SDK registries, finding E-1), and the closing commit with this report. |
| Environment | development workstation (4 vCPU, linux x86_64), PostgreSQL 16; tests in debug build, the conformance runs in release build; 2026-12-12 |

## 1. What was built

| Part | Items | Built |
|---|---|---|
| 4a | BPA 1.0-rc9; STD-TXN-060, STD-LGS-041…043, STD-VER-021, STD-KIND-024, -026…028, STD-TIME-042, STD-EXPR-005, STD-FND-023, STD-ISA-050, -081, STD-CLS-041, STD-TXN-040, STD-PROTO-010, -011, -014, -015, STD-ERR-002, STD-CONF-005; new STD-KIND-029…033 | Release `standard/release/1.0-rc9/` opened by the scope rule on 1.0-rc8: 243 clauses (5 new: exchange rates and conversion, business calendars, hierarchies of ledger keys with totals and roll-ups, idempotent ingestion, balance projections), 55 schemas, 2,168 vectors (116 new: 20 for the approval findings, 96 for the ledger, projection and protocol findings; VER-CONF-5165 superseded by VER-CONF-5172), MUST coverage 205 of 205. Reference model and cases for every change; `approval.tla` checks `SoDAtCommit` as an invariant. Design items DSN-DVM-409, -410, -420, -421, -423, -440…447, -550…552, -745, -746 and FR-LEDG-052 revised. Notes in `standard/release/1.0-rc9/notes.md`; VER-INSP-9007. |
| 4b | STD-TXN-060; DSN-DVM-550…552; FR-FLOW-042, -045; IF-DVM-028, IF-NOD-026 (new) | Pending changes of deferred commits (`pending.rs`): a port call with `defer` whose decisions require steps stores its changes with the bases and the preview hash and commits nothing; decisions recorded with the pending change; the final approval applies the change in a new process with the requester as initiator, after re-validation at the head; a moved base invalidates for good and a re-run is a new pending change (`rerun_of`, `supersedes`); expiry of every pending change (`expires_in`, else `txn.pending_change_expiry_days`, default 30); withdrawal; every write a compare-and-set; the application window (`applying`) with resumption after a crash; sweep on the engine's tick. Migration 0018. Port mutations over UBTP defer. Server routes `/api/v1/pending/{vae}/…` (5 routes). |
| 4c | STD-LGS-041…043; DSN-DVM-740…742, -745; FR-FLOW-041, -043, -044 | `approvals.rs`: eligibility by principals and roles, the order of a sequence, `counts_for` over several requirements; `maker_checker` (also for the principal the requester acted for), one decision per principal, `incompatible_duty` at the decision and again at the commit, each over the approver and the principal named in `on_behalf_of`; approvals on behalf of a principal with a delegation in force that covers the requirement; the directory of principals (adapter operation `principal`); approval evidence `approvals: [{pending_change_id, preview, approvers}]` in the record of the applying commit and in the audit trail; one task per requirement of a pending change, completed or cancelled with it (`Engine::approval_tasks`, set by the Server). |
| 4d | DSN-DVM-743…745, -751 (in part); FR-FLOW-051…054, -081…083, -091…093; DSN-NOD-227, -231; IF-NOD-027 (new) | `tasks.rs`, `delegation.rs`: platform classes `Task` and `WorkQueue` (System kind, `ubos.platform`) with a neutral subject `{kind, id}`, assignee (principal, role, queue), the states open, claimed, completed, cancelled, and optimistic concurrency on the version read; queues with the assignment rules manual, round robin, least loaded and match; the inbox; due rules as L1 expressions over stored business calendars with evidence; escalation chains (notify, reassign, raise priority) driven by work timers and applied once; the attainment report; the delegation directory with period, scope, revisions and revocation, and `Engine::delegated` as the single check for approvals and tasks. Migration 0020 (`work_timer`, `delegation`). Server routes `/api/v1/work/{vae}/…` (18 routes) and the due-date and escalation job on the leader's tick. |
| 4e | STD-KIND-024, -027…033, STD-TIME-042, STD-TXN-040, STD-EXPR-005, STD-PROTO-010, -011, -014, -015, STD-CONF-005 | The kernel of parts 3a–3f aligned with 1.0-rc9: projections declared by the class and built when the genesis is loaded or an archive imported; `rebuild_projection` answers `{projection, branches}` and `verify_projections` `{findings}`; double entry per amount field with the optional `ledger.balance`, differences `{field, currency, difference}`; a match recorded again carries `supersedes`, and match records cannot be reversed, adjusted or reverted; a restatement is a process of kind `job` whose children are the re-runs, each with a derived seed; composite operations keep their own idempotency record, which the ledger routes replay after a restart; `ledger_totals` and `ledger_rollup` without the key text; stored calendars and rates in L1 charged as `ref`; the adapter operations of STD-CONF-005; the ledger request kinds of UBTP `mutate` and `query` and the aggregate answer with `groups` and `rates`. |

## 2. Verification

| Check | Result |
|---|---|
| BPA 1.0-rc9 (`regen_all.sh`, `coverage.md`) | 243 clauses, 55 schemas, 2,168 vectors, MUST coverage 205 of 205; every vector passes on the reference model; BPA 1.0-rc8 unchanged as released |
| Conformance test (`cargo test -p ubos-forge --test conformance`, release in implementation 1.0-rc9) | 1,881 claimed vectors run, all pass (1,747 at the end of step 3); 113 of the 116 vectors added in 1.0-rc9 are claimed. Clauses added to the claim: STD-KIND-024, -029…033, STD-EXPR-005, STD-TXN-040, -060, STD-CLS-041, STD-FND-023, STD-ERR-002, STD-LGS-041…043 |
| Every vector, every profile, release build (`forge conform --profiles Core,Bitemporal,Ledger,Proof,Governance,Protocol`, memory and PostgreSQL 16) | 2,174 vectors on each backend: 1,883 pass, 150 fail, 141 not applicable; **identical outcomes on both backends, 0 failures among the claimed vectors, 0 regressions** (166 failures at the end of step 3). The failures and not-applicable outcomes are vectors of clauses not yet implemented (PH-2 steps 5–13). Signed reports `runs/conformance-memory.json`, `runs/conformance-postgres.json` |
| Clauses of step 4 | STD-TXN-060 16 of 16, STD-LGS-041 13 of 13, STD-LGS-042 7 of 7, STD-LGS-043 8 of 8, in memory and on PostgreSQL |
| `crates/ubos-dvm/tests/pending.rs` (VER-CONF-8409) | 11 of 11 in memory and on PostgreSQL |
| `crates/ubos-dvm/tests/approvals.rs` (VER-CONF-8410) | 7 of 7 in memory and on PostgreSQL |
| `crates/ubos-dvm/tests/tasks.rs` (VER-CONF-8411, -8412) | 8 of 8 in memory and on PostgreSQL |
| `crates/ubos-forge/tests/delegation.rs` (the `delegation` steps of the released vectors) | pass on both backends |
| Workspace tests after 4e | 172 tests in memory; 95 on PostgreSQL 16; `ubos-ledger-suite` 7 of 7 on both |
| Formal model | `verify/models/approval.tla` with `SoDAtCommit` at the bounds of CI, 0 violations (the stated bound of VER-FORM-0100 was not run again after the change) |
| `cargo fmt --check`, `clippy -D warnings`, `check_deps.py`, `regen_all.sh` | clean; errors 0, warnings 0, 0 Must gaps |

Not claimed: STD-ISA-081 (3 of the new vectors): it needs the genesis class `View` and the instruction `search.aggregate`, which are built with search in step 13.

Not done in step 4: HTTP suites for the pending and work routes, the reference runs on ENV-REF-SERVER, and scenarios of approvals over UBTP beyond the vectors.

## 3. Findings

### 3.1 Handled in part 4a (BPA 1.0-rc9)

| Findings | Source | Handling in 1.0-rc9 |
|---|---|---|
| A-1…A-8 | `verify/models/reports/README.md` §6 | STD-TXN-060: invalidation is final and a re-run is a new pending change; every pending change expires (default `P30D`, DSN-DVM-552 raised to Must); separation of duties checked again at the commit within the application window. STD-LGS-041: an approval on behalf needs a delegation in force; `counts_for`. STD-LGS-042: incompatible duties over all requirements. STD-LGS-043: a decision names its preview. STD-VER-021: note. 20 vectors. |
| L-1…L-12 | `verify/reports/ph2-3/` §3 | New clauses STD-KIND-029…032; names of calendars and rates in L1 (STD-EXPR-005); the ISO 4217 list named (STD-FND-023); conversion by stored rates (STD-ISA-081); no `now` in guards (STD-ISA-050); double entry per amount field and the details of `LEDG.UNBALANCED` (STD-KIND-024); references in ledger keys (STD-CLS-041); restatement order, derived seed and process (STD-TIME-042); close (STD-KIND-026); matching (STD-KIND-027, -028); three bugs of the reference model fixed. |
| P-1…P-7 | `verify/reports/ph2-3e/` §4 | New clause STD-KIND-033 with `DAT-Projection`; `ANL.PROJECTION_STALE` registered (STD-ERR-002); design items and `DAT-BalanceDelta` follow migration 0017; DSN-DVM-421 and -423 are PH-2. P-6 (cost of an append on a large key) and P-7 (no valid-date buckets) are noted on DSN-DVM-420 and stay open. |
| R-1, R-4…R-6 | `verify/reports/ph2-3/` §3 | Request kinds of `mutate` and `query` for the ledger operations; aggregates over the Protocol with `groups` and `rates`; idempotency records of composite operations (STD-TXN-040); restatement as a process. R-3 stays with step 8 (DEC-100). |
| D-1…D-5 | `verify/reports/ph2-3/` §3 | DSN-DVM-440…446 and FR-LEDG-052 reworded (neutral terms, phase notes); FR-LEDG-052 is a requirement, so its rewording is reported to the owner. |

Open points of 4a: the permission names `period.close`, `ledger.match`, `ledger.ingest`, `restate` and `projection.rebuild` of the UBTP request kinds were chosen by the writing session and need the owner's confirmation; the reference model still holds ten currencies and the kernel's ISO 4217 table is unchecked (L-3, before step 9); close and its tag are two steps with no recovery requirement or vector; expressions evaluated at commit do not read stored calendars or rates; the state `withdrawn` is not in the formal model.

### 3.2 Pending changes (4b)

| ID | Items | Finding | Recommended disposition | Target |
|---|---|---|---|---|
| B-1 | DSN-DVM-550 | A pending change is a kernel record of the VAE (table `pending_change`), not a `PendingChange` object on the target branch: the vectors store one without a commit on the target. | Keep the record and reword DSN-DVM-550 (phase note proposed, pending the owner's confirmation). | owner decision |
| B-2 | STD-TXN-060 | The kernel holds the effects of the deferred process until the change is applied; the reference model releases them at the request. | The clause states that effects are released with the applying commit; reference model corrected. | 1.0-rc10 (step 6) |
| B-3 | STD-TXN-060 | The kernel validates the change when it is requested (a dry run of the commit rules) and again at the application; the clause requires only the second. | State the validation at the request as a MAY, with a vector. | 1.0-rc10 (step 6) |
| B-4 | STD-TXN-060, DSN-DVM-551 | The stored change carries the lifecycle transitions and guards of its process, and the application applies them; the clause does not say what a pending change contains beyond the staged changes. | State the content of a pending change in the clause and in `DAT-PendingChange`. | 1.0-rc10 (step 6) |
| B-5 | STD-TXN-040, -060 | A deferred request repeated under its idempotency key answers with its pending change. | State it in STD-TXN-060; vector. | 1.0-rc10 (step 6) |
| B-6 | STD-PROTO-010, STD-TXN-060 | A port `mutate` over UBTP always defers and stores a pending change; the text of 1.0-rc9 reads as if nothing were stored for a `require` answer. The unreachable `RULE.DECISION_REQUIRES` arm was removed from the binding. | Keep the kernel's behaviour and correct the clause. | owner decision, then 1.0-rc10 |
| B-7 | STD-TXN-060, UBS-SYS-DVM-05 | The states `withdrawn` and `applying` and the events `PendingChange*` are not in 1.0-rc9 (the kernel reports `applying` as awaiting with a flag). | Add `withdrawn` as a fifth final state and the events to the clause, the state machine and `approval.tla` (DSN-DVM-746 lists four). | 1.0-rc10 (step 6) |
| B-8 | STD-LGS-043 | Approval evidence on the applying commit. | **Done in 4c.** | — |
| B-9 | STD-LGS-041 | The members of the `approvals` property of a sheet were added to `ubos-rules` as the vectors use them. | None (follows the reference model). | — |
| B-10 | store | The PostgreSQL store does not persist the phases of a process (`deferred` is derived), a behaviour older than step 4. | Persist the phase with the process record. | step 6 (durable work) |

Also open: the pending routes take no `Idempotency-Key` and have no HTTP suite (step 12).

### 3.3 Tasks, queues and delegation (4d)

| ID | Items | Finding | Recommended disposition | Target |
|---|---|---|---|---|
| W-1 | DSN-DVM-745 | Delegations are directory records of the VAE with revisions, not objects on a branch. | Keep the records and reword DSN-DVM-745 (phase note proposed, pending the owner's confirmation). | owner decision |
| W-2 | DSN-DVM-751 | Work timers are written after the commit of the task, not in its flush. | Write them in the flush with the timers of workflows. | step 6 |
| W-3 | DSN-DVM-751 | Due timers are applied by the tick without leases of the host scheduler (`timers_claim`); no benchmark. | Leases and the measurement with the workflow timers. | step 6 |
| W-4 | DSN-DVM-751 | A change of a calendar does not recompute the due times of existing timers. | Recompute on the commit of a calendar. | step 6 |
| W-5 | STD-ISA-071 | There was no directory of principals. | **Done in 4c** (adapter operation `principal`, VER-CONF-5139); see C-4. | — |
| W-6 | DSN-DVM-743 | The inbox reads all tasks of the VAE. | Index by assignee and state. | step 13 (saved queries) |
| W-7 | platform classes | `Task` and `WorkQueue` are global names of `ubos.platform`, outside BPA 1.0; a Buk cannot declare them. | Clauses for tasks outside workflows, or record them as platform classes like `Job` (DEC-076). | 1.0-rc10 (step 6) |
| W-8 | DSN-DVM-744 | Delays of escalation steps are plain durations, not business-calendar durations. | Accept a due rule as a delay. | step 6 |
| W-9 | IF-NOD-027 | The task routes are not replayed under an `Idempotency-Key` (transitions are guarded by `base`). | Idempotency keys with the REST facade. | step 12 |
| W-10 | STD-PROTO-010, -015 | No UBTP request kinds for tasks and delegations; REST only, not in the SDKs. | Request kinds in the candidate that defines workflow tasks. | 1.0-rc10 (step 6) |
| W-11 | STD-LGS-042 | Separation of duties for a delegate. | **Done in 4c** (checked over the approver and the principal acted for). | — |

Also open: no HTTP suite for the work routes; no row-level visibility of tasks (step 8).

### 3.4 Approvals (4c)

| ID | Items | Finding | Recommended disposition | Target |
|---|---|---|---|---|
| C-1 | DSN-DVM-741 | The incompatible-duty check scans the commits of the object linearly; there is no index of duties. | An index of (object, port, principal) written in the flush; needs a migration. | owner decision; step 8 |
| C-2 | STD-LGS-043 | The approval evidence is in the commit record but not part of the hashed commit content, so the commit identifier does not cover it. | Include it in the content of the commit in the next candidate (changes commit identifiers of applying commits only). | owner decision; 1.0-rc10 |
| C-3 | STD-LGS-043 | The evidence is not shown by the `commit_record` and `log` views of the adapter and UBTP; it is read from the audit trail. | Add the member to both views. | owner decision; 1.0-rc10 |
| C-4 | STD-ISA-071, IF-NOD-030…032 | Two directories of principals: the kernel's (`principal`, roles and clearances per VAE) and the Server's identity store; no listing, no security-log entry on a change, no REST route. | One directory: the Server's identity is the source and writes the kernel's, with listing and security log. | owner decision; step 12 (identity edge) |
| C-5 | STD-LGS-041 | The roles of an approver are taken from the request (the Server passes those of the session); a host that calls the kernel directly is trusted. | Read the roles from the directory once C-4 is settled. | step 12 |
| C-6 | DSN-DVM-745, FR-FLOW-092 | The amount limit of a delegation's scope is not enforced for approvals (classes are). | Enforce the limit against the amount fields of the change. | step 5 |
| C-7 | STD-LGS-043 | The evidence lists the approvers only, not the time, comment, signature or the principal acted for of each decision (these are in the pending change). | Extend the member, or reference the pending change's decisions by hash. | 1.0-rc10 (step 6) |
| C-8 | DSN-DVM-740, FR-FLOW-046 | Change-set approvals (`versioning.rs`) are a separate path from pending-change approvals: "one approval mechanism" is not yet true. | Move change-set approvals onto `approvals.rs`. | owner decision; step 5 |
| C-9 | kernel | A failure to create or close a task of a pending change is swallowed, so that the decision stands. | Record the failure as an event and repair on the sweep. | step 6 |
| C-10 | DSN-DVM-743 | A task of a pending change can be cancelled or reassigned by hand (only completion is guarded). | Guard both. | step 5 |
| C-11 | STD-LGS-041, STD-TXN-060 | A delegation is not checked again at the commit: revoked after the decision, the approval still counts. | Re-check at the commit, like incompatible duties; clause and vector. | owner decision; 1.0-rc10 |

Choices made in 4c and reported: `approval_tasks` is off in the engine and on in the Server; the principal a requester acted for is a maker; a requirement that names neither principals nor roles assigns its task to the role `approver`.

### 3.5 Kernel aligned with 1.0-rc9 (4e)

| ID | Items | Finding | Recommended disposition | Target |
|---|---|---|---|---|
| E-1 | SDK registries | The error registries of the SDKs lacked `ANL.PROJECTION_STALE`. | **Fixed** by the coordinating session (`d59ded2`). | — |
| E-2 | STD-ISA-081 | The kernel's `query` aggregation is not `search.aggregate` of STD-ISA-081; the UBTP binding reshapes its answer into `groups` and `rates`. | Build `search.aggregate` on the `View` class and claim STD-ISA-081. | step 13 |
| E-3 | STD-EXPR-005 | The L1 function `money()` accepts decimal text for the amount. | Decide in the clause whether text is accepted; vector. | 1.0-rc10 (step 6) |
| E-4 | STD-TIME-042 | The process of a restatement is forced to be recorded (`explicit`), whatever the caller's process says. | State that a restatement is always a recorded process. | 1.0-rc10 (step 6) |
| E-5 | store | On PostgreSQL the `restatement` member of the process is kept as a meta record; a column of the process table would be cleaner. | Column with the migration of B-10. | step 6 |
| E-6 | DSN-DVM-420 | Balance reads fall back to scanning the entries on forked branches without rows of their own and under a Group overlay. | Build the rows of a branch at its first read, or state the fallback in the design item. | step 9 (before the finance Buk) |
| E-7 | STD-KIND-033 | The kernel parses projection names more strictly than the clause. | Align the clause with the name grammar of STD-FND. | 1.0-rc10 (step 6) |
| E-8 | STD-KIND-033 | `verify_projections` returns members beyond `{findings}`. | Allow additional members in the clause, or drop them. | 1.0-rc10 (step 6) |

## 4. Open items

- **Owner.** Sign the tag `bpa-v1.0.0-rc9`; confirm the permission names `period.close`, `ledger.match`, `ledger.ingest`, `restate`, `projection.rebuild`; review the rewording of FR-LEDG-052; decide B-1 and W-1 (records instead of objects), B-6, C-1…C-4, C-8, C-11; the ISO 4217 table is checked before step 9.
- **Specification changes proposed, pending the owner's confirmation.** The phase notes of DSN-DVM-550 (B-1) and DSN-DVM-745 (W-1) describe what was built and leave the statements unchanged; DSN-DVM-751 has a phase note on what is built in part (W-2…W-4). No new decision record was written for them.
- **Interfaces.** IF-NOD-025 is updated for 1.0-rc9; IF-NOD-026 (pending changes) and IF-NOD-027 (work) are new; IF-DVM-038 states the answer of a projection rebuild. The Server has no routes for balance projections (UBTP only), no route for the directory of principals, no OpenAPI document for the three route groups (IF-NOD-022) and no SDK methods.
- **Idempotency of the ledger routes.** The key the Server gives the kernel includes the hash of the request, so after a restart of the node another request under a used key runs as a new operation instead of `TXN.IDEMPOTENCY_MISMATCH`. The pending and work routes take no key.
- **Not built in step 4.** STD-ISA-081 (E-2); the amount limit of delegations for approvals (C-6); the unification of change-set approvals (C-8); timers in the flush, leases and recomputation (W-2…W-4); HTTP suites for the pending and work routes; row-level visibility of tasks and pending changes beyond the objects of their requirements (step 8, with R-3).
- **Formal model.** `approval.tla` was run at the bounds of CI after `SoDAtCommit` was added; the stated bound and the state `withdrawn` (B-7) follow with 1.0-rc10.
- Open items of step 3 that remain: `verify/reports/ph2-3/` §4 (projection jobs, hierarchies, periods, ingestion) apart from those closed by 1.0-rc9.

**Owner decision (2026-12-18, DEC-102).** The default suggestions of §3 were confirmed: B-1 and W-1 keep the records and DSN-DVM-550 and DSN-DVM-745 are reworded; B-6, C-2, C-3 and C-11 go into the next release candidate (step 6); C-1 to step 8; C-4 to step 12; C-8 to step 5; the UBTP permission names and the rewording of FR-LEDG-052 are accepted.

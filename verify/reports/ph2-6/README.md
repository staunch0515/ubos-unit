# PH-2 step 6 — durable work and BPA 1.0-rc10 (DEC-105)

| Item | Value |
|---|---|
| Scope | Parts 6a–6f of DEC-105: BPA 1.0-rc10 opened on 1.0-rc9 with the clause findings of steps 2, 4 and 5 (6a); effects after commit, connectors, calls before commit with compensation, bulk (6b); sagas (6c); workflows, work timers in the flush with leases, process-identifier epochs (6d); replay to a subscription, replay safety and projection backfill (6e); the kernel of steps 4 and 5 aligned with 1.0-rc10, the conformance test on 1.0-rc10, the runs, this report and the records (6f). |
| Crates | `ubos-dvm` (new modules `integration.rs`, `sagas.rs`, `workflows.rs`, `timers.rs`, `replay.rs`, `deciding.rs`; changes in `pending.rs`, `approvals.rs`, `delegation.rs`, `versioning.rs`, `tables.rs`, `attachments.rs`, `rule_tests.rs`, `simulation.rs`, `ubtp.rs`, `adapter.rs`), `ubos-store` (migrations 0021 `connector_call`, 0023 `saga_outcome`, 0024 `workflows`, 0026 `replay`, 0027 `change_set_makers`), `ubos-node` (`replay.rs`, operator routes, the work tick), `ubos-model` (genesis classes `Saga`, `WorkflowDefinition`, `WorkflowInstance`, `Connector`, `RuleAttachment`, `RuleTest`), `ubos-rules` and `ubos-expr` (`decide`, date literals), `ubos-version`, `ubos-sdk` (request kinds). No finance vocabulary in non-test kernel code (EXIT-2-04). |
| Execution | AI sessions in separate worktrees, merged by the coordinating session: 6a first; 6b, 6c, 6d, 6e and the alignment of 6f in parallel; then the erratum, the claims and this report. Commits `a9cf4de`…`65e6447` (6a), `ddb5feb` (6b), `f318071` (6d), `80fb6a6` (6c), `dfb1c4d` (6e), `6a96ae8` (alignment), `382f9ce` (erratum F-1), `a502f15` (claims), and the closing commit with this report. |
| Environment | development workstation (4 vCPU, linux x86_64), PostgreSQL 16; tests in debug build, the conformance runs in release build; 2026-12-18 |

## 1. What was built

| Part | Items | Built |
|---|---|---|
| 6a | STD-TXN-081, STD-LGS-045, -046, -047 (new); STD-TXN-060, STD-LGS-040…044, STD-VER-020, -021, STD-PROTO-010, -014, -015 and others changed in place; VER-INSP-9008 | BPA 1.0-rc10 (`standard/release/1.0-rc10/`): 247 clauses (243 of 1.0-rc9 and 4 new), 59 schemas (`DAT-SagaOutcome`, `DAT-TableWarning`, `DAT-RuleAttachment`, `DAT-RuleTest` new), 2,305 vectors (147 new, 10 of 1.0-rc9 superseded), MUST coverage 209 of 209. The reference model and the cases carry the findings S-1…S-6 (sagas), B-2…B-7, C-2, C-3, C-7, C-11 (pending changes and approvals), G-1…G-5, G-9, G-10 (change sets, rule tests), T-1…T-13 (decision tables), M-1…M-11 (attachments), S5-1…S5-14 (simulation), W-10, E-3, E-4, E-7, E-8. `saga.tla` follows STD-TXN-081 and `approval.tla` has the withdrawal; both re-checked with TLC at the CI bounds, 0 violations (`verify/models/reports/README.md` §6.7, §7.6). DSN-DVM-564…566, -710, -746 and VER-FORM-0100, -0101 reworded. |
| 6b | STD-TXN-050, -051, -070, STD-ISA-090, STD-TXN-060 (as changed); DSN-DVM-534…536; FR-TXN-053; IF-DVM-064 (new) | `integration.rs`. Connectors are objects of the genesis class `Connector`: declaration checked at the commit, egress allow-list, request and response schemas, classification, retry, breaker, rate limit, a redacted record of exchanges (`connector_exchange`). A call `when: after_commit` is an effect in the outbox. A call `when: now` is written to the record of the process (`connector_call`, migration 0021) outside its commit before the exchange; a process that fails compensates its calls last call first under `comp:<process>:<seq>`, a compensation that cannot be made is queued as the effect `connector.compensation`; a fence (`committing`) before the commit and a sweep after the lease decide processes that never ended. Bulk processes commit in children and resume (STD-TXN-070). Pending changes hold the effects of the deferring process and release them with the applying commit under its effect identifiers; `withdrawn`, the six `PendingChange*` events, the pending view of a repeated request. |
| 6c | STD-TXN-080, -081; DSN-DVM-564…566, DSN-NOD-230; FR-TXN-061…064; IF-DVM-060 (new) | `sagas.rs`. Genesis class `Saga` whose execution state is written by the execution only. The outcome of every step and compensation process is recorded once under `(branch, saga, step, attempt, phase)` (`saga_outcome`, migration 0023), the `ok` outcome in the flush of the commit of the process; a taken key fails the flush like a moved head. Every transition is a kernel commit on the head of the saga. Timeouts and resumption are work timers of 6d: `timed_out` is recorded first (the fence), then `on_timeout: fail | escalate`; compensations time out and are retried up to `max_attempts`. Commit warning for a step without compensation followed by another step. Operations `run_saga`, `sagas` (by status, failing step, age, `stuck`), `saga`, `saga_resolve` (`retry`, `skip`, `cancel` with principal and reason). |
| 6d | STD-TXN-090, -091, -092; DSN-DVM-750…753, DSN-NOD-227; FR-FLOW-061…064; IF-DVM-034 (realised), IF-DVM-061 (new) | `workflows.rs`, `timers.rs`. Genesis classes `WorkflowDefinition` and `WorkflowInstance`; step types `action`, `wait_event`, `timer`, `human_task`, `decision`, `parallel`, `join`, `sub_workflow`, `end`; every step one commit of the platform; actions as recorded `job` processes with an idempotency key of (instance, step, visit, attempt); events with correlation keys, buffer and repeated delivery; human tasks as tasks of step 4d; migration under an explicit step map. The timers and correlation keys of a work item are written in the flush of its commit (`Flush.work`; tables `workflow_wait`, `workflow_event`, leases on `work_timer`, migration 0024; W-2), claimed under leases with fencing tokens (`timers_claim`, `timer_fire`, `timers_run`; W-3) and recomputed when a business calendar commits (W-4). Generated process identifiers carry the epoch of the session of a reopened VAE (S5-10 fixed). UBTP `mutate` kinds `start_workflow`, `deliver_event`, `complete_task`. |
| 6e | FR-EVT-071…073; DSN-NOD-206, -207; IF-DVM-035 (realised), IF-DVM-062, -063, IF-NOD-065 (new) | `replay.rs` in the kernel and in the node; BPA 1.0-rc10 has no clause on these, so they are kernel and platform behaviour next to the standard. `released_events` reads the effects a range of commits released. A process whose trigger has `replay: true` is a replayed delivery: `call.connector` makes no exchange and writes no effect unless the trigger has `allow_effects: true`; the effects it releases are marked `replay` in the outbox. `backfill_projection` builds the rows of a balance projection from the ledger entries in chunks beside live writes, with durable progress and the switch to live maintenance at the head; `backfill_status`, `projection_build`; `process_replay` (IF-DVM-035). The node replays a range of the event log to one subscription as delivery jobs derived from `(replay, subscription, event)`; operator routes `POST events/replay`, `POST`/`GET projections/backfill`, `GET`/`PUT projections/build`. Migration 0026 indexes the outbox by branch and commit. |
| 6f (alignment) | work list items 3–11 of 6a | The kernel of steps 4 and 5 to 1.0-rc10: delegation revoke and the re-check at the commit; approval evidence and the rule-test summary in the hashed commit record; change sets with `requirements` and `makers` (default one approval by a non-maker on protected targets; opener and submitter kept, migration 0027); decision tables (date literals, `DAT-TableWarning`, `decide()` in guards and computed sheet declarations, `deciding.rs`); genesis `RuleAttachment` and `RuleTest` in place of the platform classes; simulation with a control re-run at the recorded `now`; UBTP kinds `approve`, `withdraw`, `delegation`, `rule_tests`, the query kind `pending_change`; SDK surfaces; adapter operations. |
| 6f (claims) | EXIT-2-01 | Erratum F-1 fixed in the open candidate (§3.1). The conformance test takes 1.0-rc10 as the release in implementation and claims STD-TXN-050, -051, -070, -080, -081, -090, -091, -092, STD-ISA-090, STD-LGS-045, -046, -047, STD-VER-012, -020, -021 and STD-TIME-011 in addition; the runs; specification notes, interface entries, verification items VER-CONF-8417…8420 and the records. |

## 2. Verification

| Check | Result |
|---|---|
| Conformance test (`cargo test -p ubos-forge --test conformance`, release in implementation 1.0-rc10) | 2,123 claimed vectors run, all pass (1,912 at the end of step 5) |
| Every vector, every profile, release build (`forge conform --profiles Core,Bitemporal,Ledger,Proof,Governance,Protocol`, memory and PostgreSQL 16) | 2,321 vector files on each backend (the 2,305 of 1.0-rc10 and the 16 superseded ones): 2,126 pass, 78 fail, 117 not applicable; **identical outcomes on both backends, 0 failures among the 2,123 claimed vectors**. Per profile: Core 1,280 / 63 / 86, Governance 374 / 15 / 17, Protocol 166 / 0 / 14, Bitemporal 73, Ledger 160 and Proof 73 all pass. Signed reports `runs/conformance-memory.json`, `runs/conformance-postgres.json` |
| Clauses of step 6 (vectors passing, both backends) | STD-TXN-050 7 of 7, -051 5 of 5, -060 23 of 23, -070 6 of 6, -080 13 of 13, -081 17 of 17, -090 18 of 18, -091 14 of 14, -092 6 of 6; STD-ISA-090 18 of 18; STD-LGS-040 33 of 33, -045 9 of 9, -046 29 of 29, -047 15 of 15; STD-VER-021 10 of 10; STD-TIME-011 13 of 13 |
| Not claimed (the 78 failures and the not-applicable outcomes outside superseded vectors) | STD-ADDR-003, -004 and STD-ISA-071 (step 13); STD-CLS-023 and STD-ISA-081…083 (the genesis `View` class, step 13); STD-CLS-050, -060…062 (lenses, step 7); STD-VER-082 (upstream changes, step 7); STD-LGS-050…052, STD-OBJ-010, -011 (protection, step 8); STD-PROTO-021 (REST facade, step 12); STD-CTX-031 (quarantine, not in a part of DEC-105; §3.3) |
| Course of the runs | head before 6b: 1,930 pass / 252 fail / 139 not applicable; after 6b 1,956 / 256 / 109; with 6d 1,971 / 203 / 147; with 6c 2,027 / 177 / 117; 6e unchanged (no clause); alignment tree 2,095 / 109 / 117; final 2,126 / 78 / 117. No vector that passed at a merge fails later |
| `crates/ubos-dvm/tests/effects.rs` (VER-CONF-8417) | 9 tests, in memory and on PostgreSQL |
| `crates/ubos-dvm/tests/sagas.rs` (VER-CONF-8418) | 14 tests, in memory and on PostgreSQL, with two concurrent coordinators and a timeout racing the commit of a late step process |
| `crates/ubos-dvm/tests/workflows.rs` (VER-CONF-8419) | 8 tests, in memory and on PostgreSQL, with the reopen cases of S5-10 |
| `crates/ubos-dvm/tests/replay.rs` (VER-CONF-8420) | 8 tests, in memory and on PostgreSQL; unit tests of `ubos-dvm::replay` (2) and `ubos-node::replay` (3) |
| Suites of steps 4 and 5 after the alignment | `pending.rs` 11, `approvals.rs` 7, `tasks.rs` 8, `decision_tables.rs` 6, `attachments.rs` 9, `simulation.rs` 7, `rule_tests.rs` 5, `change_set_approvals.rs` 5, with the expectations of 1.0-rc10 |
| Workspace tests | 277 tests pass in memory (`cargo test --workspace --locked`; 224 at the end of step 5) and on PostgreSQL 16 (`UBOS_TEST_DATABASE`); 0 failures |
| `ubos-ledger-suite` | 7 of 7 cases in memory and on PostgreSQL |
| Formal models | `saga.tla` and `approval.tla` re-checked at the CI bounds after the rewording, 0 violations; the exhaustive runs at the stated bounds of VER-FORM-0100, -0101 are open |
| `regen_all.sh` | errors 0, warnings 0, 0 Must gaps |

No clause covers the replay of events to a subscription, the replay flag or the backfill of a projection: part 6e is verified by its integration tests only.

Not done in step 6: the fault tests with a killed node for sagas, workflows and compensation (FAULT of DSN-DVM-536, -564, -750, DSN-NOD-230; the fault suite of the phase); the benchmarks of DSN-DVM-752 (10,000 waiting instances), DSN-NOD-227 (10,000 timers) and DSN-NOD-207 (10 M objects); an events-suite case for the replay route; the reference runs on ENV-REF-SERVER.

## 3. Findings

BPA 1.0-rc10 is an open candidate until its tag is set; only F-1 was corrected in it. "1.0-rc11 (step 7)" means the next release candidate, which by the PH-2 plan (standard before code, UBS-PH-2 §11) opens with step 7 (models and packages). Vectors that 1.0-rc10 released are then superseded, not changed.

### 3.1 Effects, connectors and pending changes (6b)

| ID | Items | Finding | Recommended disposition | Target |
|---|---|---|---|---|
| F-1 | STD-TXN-060 | The reference model released the held effects of a deferred process under the identifier of the applying process and VER-CONF-2205 expected `<applying process>/1`; the clause says they keep the effect identifiers of the deferring process. | **Done (erratum, `382f9ce`)**: the model follows the clause, VER-CONF-2205 (new in 1.0-rc10, tag not set) regenerated in place, notes §Errata. | — |
| F-2 | STD-TXN-051, DSN-DVM-536 | The calls of a retried attempt are numbered again, so `comp:<process>:<seq>` would repeat across attempts. The kernel adds the attempt from the second on (`comp:<process>:<seq>:<round>`, effect `<process>/c<seq>r<round>`). | State the suffix in the clause; vector. DSN-DVM-536 describes it (phase note). | 1.0-rc11 (step 7) |
| F-3 | vectors | VER-CONF-2207, -2211 needed `commit_info.approvals`; VER-CONF-5896 the genesis `RuleAttachment`. | **Done** by the alignment of 6f. | — |
| F-4 | STD-TXN-060 | The `PendingChange*` events are not written in one storage step with the record of the pending change, so a crash between the two can leave a state without its event. | Write record and event in one step of the store. | step 12 (outbox worker) |
| F-5 | DSN-DVM-536 | Implicit process identifiers restarted per engine; a reused identifier replaced the call record of an earlier process. | Closed for generated identifiers by the epochs of 6d (S5-10); not re-tested against the call record. | — |
| F-6 | STD-TXN-051, -060 | The calls a deferred process made before its commit are not compensated when its pending change is rejected, expires, is withdrawn or invalidated; the clause is silent. | Compensate when a pending change ends without being applied; clause and vector. | 1.0-rc11 (step 7) |
| F-7 | `ubos-forge` test | The delegation case of VER-CONF-5143 (revoke) failed since 1.0-rc10 opened. | **Done** by the alignment of 6f. | — |
| F-8 | DSN-DVM-536 | A process that fails outside the execution path (an error of the host between the call and the end) is not compensated at once; the sweep compensates it after the lease. | Keep (the sweep is the guarantee); shorten by compensating on every failed end. | step 12 |
| F-9 | validations | A validation that reads an absent field fails; seen while writing the 6b tests, not investigated. | Investigate against the null semantics of STD-EXPR. | step 7 |

Also open from 6b: the node has no worker that delivers `connector.call` and `connector.compensation` effects and no job that runs `sweep_connector_calls` (step 12, connector framework); no retention for `connector_call` and `connector_exchange`; the adapter's list of stateful operations is not extended for the new operations.

### 3.2 Sagas (6c)

| ID | Items | Finding | Recommended disposition | Target |
|---|---|---|---|---|
| SG-1 | STD-TXN-081 | The outcome key of the kernel includes the branch; the clause names `(saga, step, attempt, phase)`. | State the branch in the clause (the state of a saga is that of its object on one branch). | 1.0-rc11 (step 7) |
| SG-2 | STD-TXN-081 | The due time of a timeout is taken from the engine clock at the commit that starts the attempt, not from the transaction time of that commit. | Clarify the wording. | 1.0-rc11 (step 7) |
| SG-3 | STD-TXN-081, proofs | Outcome records are rows of the store, not commits: they are in no proof and no archive. The transitions of the saga object are commits and are proven. | State it in the clause; include the outcomes in the evidence pack. | 1.0-rc11 (step 7); PH-3 (evidence) |
| SG-4 | STD-TXN-080 | Only objects of the exact class `Saga` are sagas; classes below it are not accepted (unlike tables, T-8). | Accept subclasses; clause. | 1.0-rc11 (step 7) |
| SG-5 | STD-TXN-081, -060 | A step whose process is deferred (approval required) records no outcome; the clause is silent. | Clause: the attempt waits for the pending change, with the step timeout running. | 1.0-rc11 (step 7) |
| SG-6 | kernel | A step process is recorded only when the caller names its identifier (as WF-11). | Record every step process. | step 12 |
| SG-7 | DSN-NOD-230 | The resume timer can start a second coordinator while a slow step still runs; safe (base of the transitions, outcome keys), but calls before commit are then made twice and compensated. | Resume no earlier than the step timeout, or renew the timer from the running coordinator. | step 12 |
| SG-8 | DSN-DVM-565 | A step without `timeout` has none (the documented default of this implementation). | A configurable default per VAE on the node. | step 12 |
| SG-9 | clause text | The clause header reserves VER-CONF-2815…2839; 2815…2831 are used. | Editorial. | 1.0-rc11 (step 7) |
| SG-10 | `DAT-SagaOutcome` | The outcome carries the commit ordinal of the process, not the commit identifier. | Add the commit identifier. | 1.0-rc11 (step 7) |

Also open from 6c: no Server, Control or Workspace surface for sagas and no permission check for `saga.resolve` beyond the host's (FR-TXN-064; steps 12 and 14); a saga is resumed by its work timer, not by a job kind of its own (DSN-NOD-230, phase note); merges that carry a running saga are not examined.

### 3.3 Workflows and timers (6d)

| ID | Items | Finding | Recommended disposition | Target |
|---|---|---|---|---|
| WF-1 | STD-TXN-090, FR-FLOW-063, DSN-DVM-751 | A timer step of the standard names a duration (`after`) only. FR-FLOW-063 needs business-calendar timers, so the kernel also accepts `due`, an L1 expression giving an instant or a date. | Add the member `due` to the timer step in the next candidate, with the recomputation on a calendar change. | **owner decision**; then 1.0-rc11 |
| WF-2 | FR-FLOW-071, DSN-DVM-735 | Dialogues are **not built**: the standard has no form in which a port states that it needs input (no statement of the logic profile, no result of `execute`). | A clause in the next candidate (a "needs input" result with a typed form request, nothing staged); the kernel with it, before the Workspace forms of step 14. FR-FLOW-071 is a Should. | **owner decision**; then 1.0-rc11 |
| WF-3 | STD-TXN-040 | The stored outcome of an idempotent execution now includes the result of its port. | State in the clause. | 1.0-rc11 (step 7) |
| WF-4 | DSN-DVM-750 | Exactly-once of an action rests on its idempotency record (retention 7 days by default); an action whose port commits nothing has no record and runs again after a crash before the step commit. | Keep the records of an instance while it runs; record an outcome for an action without a commit. | step 12 |
| WF-5 | STD-TXN-090 | A step that fails deterministically is retried at every resumption; there is no poison policy. | After the same error three times (as jobs, DEC-076) the instance is suspended with its error and a task for an operator; clause. | **owner decision**; then 1.0-rc11 |
| WF-6 | DSN-DVM-751, -752 | A merge or revert that brings a waiting instance writes no timer and wait rows, and there is no rebuild for the rows of instances (tasks have `rebuild_work_timers`). | Write the rows at a merge; a rebuild and a verifier. | step 11 |
| WF-7 | DSN-DVM-752 | `sweep_workflow_events` is not scheduled; an event is matched against at most 1,024 waits. | A leader job; state the limit. | step 12 |
| WF-8 | DSN-DVM-751 | The recomputation after a calendar change is automatic only for a commit on `main`; after a port or a merge the host calls `recompute_due` and `recompute_workflow_due`. | The work tick recomputes after any calendar change. | step 12 |
| WF-9 | STD-TXN-091 | The kernel orders tokens numerically; the reference model as text. | Fix the order in the clause. | 1.0-rc11 (step 7) |
| WF-10 | kernel | An epoch holds 2^32 generated identifiers; an attached engine counts from 0 in its epoch. | None; noted. | — |
| WF-11 | kernel | The processes of actions are not recorded when run through the adapter without an identifier (as SG-6). | Record them. | step 12 |
| WF-12 | NOD | No REST routes for workflows; the benchmarks of 10,000 waits and timers were not run. | Routes with the REST facade; benchmarks with the scale runs. | step 12; step 18 |

Also: STD-CTX-031 (quarantine) is not implemented and was in no part of DEC-105; eight of its vectors moved from fail to not applicable. Proposed with the poison policy of WF-5 (step 7, with the packages that carry logic assets).

### 3.4 Replay and backfill (6e)

| ID | Items | Finding | Recommended disposition | Target |
|---|---|---|---|---|
| RP-1 | FR-EVT-071…073 | BPA 1.0-rc10 has no clause for the replay of events, the replay flag or backfill; the trigger members `replay`, `replay_id`, `allow_effects` and the mark in the outbox are extensions. | A clause for the flag and the suppression (handlers are portable only if the flag is standard); backfill stays platform behaviour. | 1.0-rc11 (step 7) |
| RP-2 | FR-EVT-073 | The logic reads `ctx.trigger.replay`; the requirement text says "marked as replays" without a name. | Fix the name with RP-1. | 1.0-rc11 (step 7) |
| RP-3 | STD-CTX-011, -012 | The journal replay rebuilt the invocation without its trigger; 6e restores the trigger of a replayed delivery only. In general a journal does not hold the full trigger (existing before step 6). | The journal records the trigger in full and the replay restores it for every process; clause and vector. | **owner decision**; then 1.0-rc11 |
| RP-4 | store | The PostgreSQL process record keeps the type and reference of a trigger only; the replay mark of effects is taken from the applying trigger. | A column or meta record with the next store migration (with B-10, E-5). | step 7 |
| RP-5 | STD-ISA-071, NOD | `emit.notify` is not implemented; the node does not deliver `connector.call` effects, so the suppression is verified in the kernel only. | With notifications and the connector framework. | step 13; step 12 |
| RP-6 | store | The outbox had no index by branch and commit. | **Done** (migration 0026). | — |
| RP-7 | projections | A checkpoint was written on a branch whose `sync` projection is pending. | **Done** in 6e. | — |
| RP-8 | DSN-NOD-207 | Two nodes can declare or backfill the same projection without a fence between them (each chunk is repeatable, the declaration is not fenced). | A lease per projection. | step 11 |
| RP-9 | DSN-NOD-206 | The route replays from the node's event log, whose retention is per type; the kernel's outbox keeps every effect. Which one is the authority for a replay is not stated. | The outbox (`released_events`) is the authority; the event log is its copy, and the route falls back to the outbox beyond the log's retention. | **owner decision**; then step 12 |
| RP-10 | build | Parallel sessions need separate target directories. | Noted for the coordinating session. | — |

Also open from 6e: `ask.model` is not suppressed in a replayed delivery (**owner decision**, §4); no job kind for a backfill (the operator repeats the bounded request); replay into workflow correlation and sagas is not examined; no SDK or UBTP surface for `replay.run`; DSN-NOD-207 is realised for balance projections only (search indexes keep their rebuild of DEC-074).

### 3.5 Alignment with 1.0-rc10 (6f)

| ID | Items | Finding | Recommended disposition | Target |
|---|---|---|---|---|
| AL-1 | STD-LGS-047 | The kernel's rule-test kind `call` is not one of the four standard kinds; it moved to the platform class `RuleCallTest`. | None (an extension, as the notes say). | — |
| AL-2 | store | Opener and submitter of a change set are kept with its row (migration 0027). | None. | — |
| AL-3 | STD-LGS-047 | The report of a rule-test run names the target as `branch` and the sandbox in `base`. | State in the clause. | 1.0-rc11 (step 7) |
| AL-4 | STD-LGS-045 | `decide` in a computed sheet declaration needs the table as a literal URI (static checks compare text). | State in the clause. | 1.0-rc11 (step 7) |
| AL-5 | STD-LGS-046 | The effect identifier `attachment-ended/{branch}/{oid}/{to}` repeats when an attachment is rewritten with the same end; the kernel adds `/{cseq}`. | State the suffix in the clause. | 1.0-rc11 (step 7) |
| AL-6 | STD-LGS-044 | The kernel keeps the sandbox branches and re-runs of a simulation as evidence; the reference model restores its state. | State it; a retention rule (with G-5). | 1.0-rc11 (step 7) |
| AL-7 | STD-TIME-011 | A create with a closed period works for every class; vectors check tables, attachments and rule tests. | None. | — |
| AL-8 | STD-TXN-060, DSN-DVM-551 | The applying process of a pending change takes the next sequential process identifier (as the reference model and the vectors of 1.0-rc10), kept in the pending change as `applying_process` so that a resumed application uses the same one. 6b had derived the identifier from the pending change. | Keep the sequential identifier with the stored member; state the member in `DAT-PendingChange`. | **owner decision**; then 1.0-rc11 |
| AL-9 | STD-EXPR-005 | `money()` refuses text at the type check; a text that reaches it at run time (VER-CONF-4592 against -4593) is not refused the same way. | Clarify the clause. | 1.0-rc11 (step 7) |

Also open: the attachment versions of a process are still carried in `Flow::tables` with a prefix inside the kernel (the binding member of M-6 is separate).

### 3.6 Findings of earlier steps closed or moved by step 6

Closed, by the clauses of 6a and the kernel parts: S-1…S-6 (DEC-097); B-2…B-7, C-2, C-3, C-7, C-11, W-2, W-3, W-4, W-10, E-3, E-4, E-7, E-8 (step 4); T-1, T-2, T-5…T-11, T-13, M-1, M-4…M-7, M-9, M-11, S5-1, S5-2, S5-4, S5-5, S5-7, S5-8, S5-10, S5-12…S5-14, G-1…G-5, G-10 and the request kinds of G-9 (step 5). Still open and not in a part of DEC-105: C-6 (amount limit of a delegation for approvals) and C-10 (a task of a pending change cancelled or reassigned by hand), proposed for step 8 with C-1; G-6 and G-7 (the timers of future starts and the negative test at a merge; not taken up by a part of step 6), B-10 and E-5 (members of the PostgreSQL process record, with RP-4, step 7). T-12 (step 8), M-10 (step 9), S5-11 (steps 13 and 18) and G-8 (step 16) keep their targets.

## 4. Open items

- **Owner decisions.** Each with the recommendation of §3; the Chinese summary is `docs/reports/ph2-step6-report-zh.md` §4.
  1. WF-1 — the member `due` of a timer step: add it to the standard.
  2. WF-2 — dialogues (FR-FLOW-071, not built): a clause in the next candidate, then the kernel.
  3. WF-5 — poison policy of workflow steps: suspend after the same error three times.
  4. RP-3 — the journal records the full trigger and every replay restores it.
  5. RP-9 — the outbox is the authority of a replay; the event log is its copy.
  6. `ask.model` in a replayed delivery: suppress it like a connector call unless the subscription allows the effects of its replays (a model call costs and is not repeatable); kernel change with step 12.
  7. The permission names of 1.0-rc10 (`change.approve`, `delegation.give`, `workflow.start`, `event.deliver`, `task.complete`, `rule.test`): accept.
  8. G-1 without opt-out: a single-principal VAE cannot merge a change set into a protected branch. Keep (the rule is the point of a protected branch); such a VAE works on unprotected branches or names a second principal.
  9. Simulation at the recorded `now` (S5-2 with S5-3): keep; a rule written today applies to past calls only when backdated on the source branch, and the option of G-8 comes with step 16.
  10. AL-8 — the applying process takes the next sequential identifier, stored as `applying_process`: keep.
  - And: sign the tag `bpa-v1.0.0-rc10` on the merge commit of step 6, which freezes the candidate.
- **Specification notes written, statements unchanged.** Phase notes on DSN-DVM-534…536, -551, -564…566, DSN-NOD-230 and IF-DVM-033 describe what was built and what is open; the notes of 6d and 6e on DSN-DVM-735, -750…753, DSN-NOD-206, -207, -227 and IF-DVM-034, -035 stand. No decision record was written; the completion of the step is recorded when the owner has decided.
- **Interfaces.** New: IF-DVM-060 (sagas), IF-DVM-061 (workflows), IF-DVM-062 (`released_events`), IF-DVM-063 (projection backfill), IF-DVM-064 (connector calls), IF-NOD-065 (replay and backfill routes). The saga, workflow and connector operations are reached through the kernel adapter and, for the three workflow requests, UBTP; the Server has no routes for them.
- **For 1.0-rc11 (step 7).** F-2, F-6; SG-1…SG-5, SG-9, SG-10; WF-3, WF-9 and, after the decisions, WF-1, WF-2, WF-5; RP-1, RP-2 and, after the decision, RP-3; AL-3…AL-6, AL-8, AL-9.
- **Not built in step 6.** Dialogues (FR-FLOW-071, DSN-DVM-735); STD-CTX-031; Server, Control and Workspace surfaces for sagas and workflows; the node's delivery of connector effects and its sweep jobs; a backfill job kind; the fault tests and benchmarks named in §2; C-6 and C-10 of step 4.
- Open items of steps 4 and 5 that remain: `verify/reports/ph2-4/` §4, `verify/reports/ph2-5/` §4.

**Owner decision (2026-12-21, DEC-106).** The default suggestions of the step report were confirmed: WF-1, WF-2, WF-5, RP-3 and AL-8 go into the next release candidate; RP-9 and model calls in replays to step 12; the rc10 permission names, G-1 without opt-out and simulation at the recorded `now` are kept.

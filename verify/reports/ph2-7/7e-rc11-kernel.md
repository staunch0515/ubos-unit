# PH-2 step 7e — the kernel on BPA 1.0-rc11 (DEC-107, DEC-108)

Step 7e brings the clauses the kernel already claims to their text in BPA 1.0-rc11 and
adds the poison policy of workflow steps (STD-TXN-093), so that step 7f can move the
conformance test from 1.0-rc10 to 1.0-rc11. `NEXT_RELEASE` and `RC2_CLAUSES` in
`crates/ubos-forge/tests/conformance.rs` are unchanged.

## 1. Result

Runner: `forge conform --vectors standard/vectors --profiles
Core,Bitemporal,Ledger,Proof,Governance,Protocol`, all 2,564 vector files.
"Claimed on rc11" selects what the conformance test will run after step 7f: the vectors
of the 1.0-rc1 manifest, and the vectors of the 1.0-rc11 manifest whose clauses are all
in `RC2_CLAUSES` plus STD-TXN-093, without the superseded ones — 2,210 vectors.

| Run | Report | All files: pass / fail / n.a. | Claimed on rc11: pass / not pass |
|---|---|---|---|
| before, memory (150fad1) | `runs/7e-before-memory.json` | 2,187 / 120 / 257 | 2,177 / 33 |
| after, memory | `runs/7e-after-memory.json` | 2,221 / 87 / 256 | 2,210 / 0 |
| after, PostgreSQL 16 | `runs/7e-after-postgres.json` | 2,220 / 88 / 256 | 2,210 / 0 |

No baseline run was made on PostgreSQL. Without STD-TXN-093 in the claimed set the
numbers are 2,198 vectors, 22 not passing before and 0 after.

The 33 vectors that failed before: VER-CONF-2185, -2186 (F-2), -2187…-2189 (F-6),
-2213 (AL-8), -2238…-2240 (SG-4, `defer`), -2263, -2279…-2283 (WF-1, WF-9),
-2832…-2837 (SG-1, SG-5, SG-10), -2850…-2860 (WF-5), -4172 (RP-3). VER-CONF-4171
(RP-3) also failed before and passes now; it is outside the claimed set because of
STD-TXN-052.

The 87 files that still fail in memory belong to clauses the kernel does not claim
(STD-ISA-071, -081…-083, -101, STD-CLS-023, STD-LGS-050…-052, STD-ADDR-003, -004,
STD-OBJ-010, STD-CTX-031); the 256 not-applicable ones are mostly STD-PKG. One file
differs between the backends: VER-CONF-2841 (STD-TXN-052, not claimed) passes in memory
and fails on PostgreSQL (finding K11-13).

## 2. What changed in the kernel

| Finding | Clause | Change | Where |
|---|---|---|---|
| WF-1, WF-9 | STD-TXN-090, -091 | A timer step has `after` or `due`, never both. `due` is an L1 expression evaluated at token entry with the variables and the clock of the entry; it reads the stored calendars and rates of the branch of the instance. A date is due at the first instant of the next day. Every commit that writes a business calendar evaluates the waiting `due` timers of its branch again, logs `due_changed {from, to}` and fires what has become due. Waiting tokens are ordered by their number. | `workflows.rs`, `timers.rs`, `money.rs`; hook in `stateful.rs`, `execution.rs`, `pending.rs`, `versioning.rs` |
| WF-5 | STD-TXN-093 | A step that cannot be executed is counted with the instance (`failure`, `DAT-WorkflowFailure`); the third failure with the same error suspends the instance (`status: suspended`, `error`). The suspension emits `WorkflowInstanceSuspended` and, where the host keeps workflow tasks, opens a task `workflow_suspended` for the role `operations`. `resume_workflow {instance, principal, reason?}` clears the failure, completes the task and tries the step again. Genesis `WorkflowInstance` gains `suspended` and `failure`. | `workflows.rs`, `adapter.rs`, `ubos-model` |
| F-2 | STD-TXN-051 | Compensations of attempt `n ≥ 2`: key `comp:<process>:<seq>:<n>`, effect `<process>/c<seq>r<n>`. | `integration.rs` |
| F-6 | STD-TXN-051, -060 | The calls of a process that ended with a pending change stay in its call record (`settled`, `held`). When the pending change ends rejected, expired, invalidated or withdrawn they are compensated, last call first, and listed as `compensations` of the pending change and of the process; when it is applied they are final. A reader completes an end a stopped node left open. | `integration.rs`, `pending.rs`, `execution.rs` |
| AL-8 | STD-TXN-060 | The view of a pending change shows `applying_process`. | `pending.rs` |
| SG-4 | STD-TXN-080 | An object of a class below `Saga` is a saga: declaration check, state guard, `run_saga`, `sagas`, timers. `defer` of a step process is a boolean. | `sagas.rs`, `workflows.rs`, `timers.rs`, `tasks.rs` |
| SG-5 | STD-TXN-081 | A step process with `defer: true` runs as a deferring request. While its pending change has not ended, `run_saga` returns `waiting: {pending_change_id}` and makes no commit. The outcome is recorded when the pending change ends: `ok` in the applying commit, `error` with `RULE.DECISION_DENIED`, the `invalid_reason` or `RULE.DECISION_REQUIRES` otherwise. A key that has an outcome (the timeout) invalidates the pending change with the code of that outcome when it would be applied. | `sagas.rs`, `pending.rs`, `execution.rs` |
| SG-1, SG-10 | STD-TXN-081 | The outcome key already contained the branch (step 6c). `run_saga` now shows `cseq` and `commit_id` of an outcome `ok` whose process committed. | `sagas.rs` |
| RP-3 | STD-CTX-012 | Every replay restores the trigger from the journal and the kind, the parent and the initiator from the process record. | `verification.rs` |

No migration was needed: the call record keeps the four states of migration 0021 (a held
record is `settled` with a member `held`), and the outcome record of migration 0023 is a
chunk that already carried `branch` and `cseq`. The numbers 0030 and 0032 are unused.

Not changed, because their rc11 vectors passed before the step and pass after it (the
code was not inspected again): WF-3 (stored result with the port result), SG-2 (timeout
from the commit that sets `current`), AL-3, AL-4, AL-5, AL-6, AL-9, VER-CONF-3004 (ABI
catalogue with `ask.input`).

Tests: `crates/ubos-dvm/tests/workflows.rs` has one new test
(`a_poisoned_step_suspends_and_is_resumed`) and one changed test
(`a_timer_follows_the_business_calendar` now commits its calendar on the branch of the
instance, see K11-4); `crates/ubos-dvm/tests/effects.rs` expects `comp:<p>:1:2` for the
second attempt.

## 3. Findings

| No. | Finding | Disposition |
|---|---|---|
| K11-1 | **Journal numbering.** The kernel journals a record `decision` before a port runs (DSN-DVM-721); the reference model does not. `<seq>` of `comp:<process>:<seq>` is a journal position, so a port with a decision gave `…:2` where the vectors say `…:1` (VER-CONF-2187…2189). | The call number now skips `decision` records. The standard should say whether a decision is a journal record (STD-CTX-011), or define `<seq>` as the number of the call. |
| K11-2 | **Attempt in the compensation key.** The kernel counts the rounds of calls of a process, not its attempts: a process whose first attempt made no call and whose second did gets no suffix. Keys stay unique. | Open; exact only if the attempt is passed to the call record. |
| K11-3 | **Catalogue entry without host support.** VER-CONF-3004 passes because the catalogue is the text of the clause; the host answers `ask.input` with `LOGIC.NOT_AVAILABLE` ("not available in BPA 1.0-rc1", a stale message). | Recommendation: the catalogue is the vocabulary of the ABI, not a claim of support. A host lists every entry, answers a call of an instruction whose clause it does not claim with `LOGIC.NOT_AVAILABLE` naming the instruction and the clause, and a vector that also names an unclaimed clause (VER-CONF-2214) is outside the claim. STD-CONF should say this. |
| K11-4 | **Branch of a due rule.** Until now the due rule of a timer step read the calendars of `main`; with rc11 it reads those of the branch of the instance. The due rules of tasks still read `main`. | Done for workflows; tasks open. |
| K11-5 | **Time zone of a date.** "The first instant of the next day" is taken in UTC; no business time zone is applied. | Open, for the standard. |
| K11-6 | **Evidence in the rule.** The stored rule keeps `value` and `versions` beside `{expr, params, at}`. | Kept; additional members. |
| K11-7 | **Sub-workflow.** The kernel resolves the definition and the inputs of a sub-workflow before the token waits, so a failure is a failure of the step that can be retried; the model saves the wait first. | Kept. |
| K11-8 | **Operations task.** No code creates an operations task for a dead job today (the node keeps dead letters), so "as jobs do" had no pattern to follow. The task type `workflow_suspended` and the role `operations` are choices of this step, made only when `workflow_tasks` is on. | Open: the name of the role and the same task for jobs. |
| K11-9 | **Timed-out deferred step.** After `timed_out` the pending change stays `pending` until somebody approves it (then it is invalidated with `FLOW.STEP_TIMED_OUT`) or it expires; its held calls are compensated only then. This follows the model and VER-CONF-2835. | For the standard: invalidate at the timeout. |
| K11-10 | **Waiting saga and its resume timer.** While a saga waits, its resume timer stays due and is claimed again in every run of the timer job without effect. | Open: a back-off, or no resume timer while waiting. |
| K11-11 | **Calendar hook.** The kernel also evaluates the due rules after an execution, an applied pending change and a merge that wrote a calendar (the model: every commit but a merge). An action step that writes a calendar while a `due` timer of the same instance waits can meet its own recomputation; the step then fails with `TXN.HEAD_MOVED` and is counted. | Open. |
| K11-12 | **Fence by another `ok`.** A pending change whose saga key holds an outcome `ok` of another process is invalidated with `LOGIC.CANCELLED`; the model has no such case. | Kept. |
| K11-13 | **VER-CONF-2841 on PostgreSQL.** `process_info` of a replayed delivery shows the trigger without `replay` and `replay_id` on PostgreSQL. STD-TXN-052 is not claimed (PH-3); whether this predates the step is unknown (no baseline on PostgreSQL). | Open, with the replayed deliveries. |
| K11-14 | **Identifier blocks.** IF-DVM-080…082 (storage adapter) and IF-NOD-070 (operator commands) were in use when the blocks IF-DVM-080…089 and IF-NOD-070…074 were given to the step. | IF-DVM-083 used; no IF-NOD item needed. |
| K11-15 | **Valid time of reference data.** `Snapshot::build` now takes the day of an instant for classes whose valid time is a date. | Done. |

## 4. New identifiers

IF-DVM-083 (`resume_workflow` and the due rules of waiting timers); phase notes on
IF-DVM-060, -061 and -064; VER-CONF-8430. Unused: IF-DVM-084…089, IF-NOD-071…074,
VER-CONF-8431…8436, migrations 0030 and 0032.

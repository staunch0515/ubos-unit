---
id: UBS-STD-07
title: BPA Standard — Processes and Commit Semantics (TXN)
status: draft
phase: PH-0
depends_on: [UBS-STD-05, UBS-STD-06]
---

# BPA Standard — Processes and Commit Semantics (TXN)

## 1. Processes

### STD-TXN-001 — Process record
- **Clause:** Every state change MUST occur inside a process described by `DAT-Process`. A process has the states `running`, `committed`, `aborted` and `failed`, and ends in exactly one of the last three.
- **Grammar / Schema:** `DAT-Process`
- **Conformance vectors:** VER-CONF-2000…2014
- **Satisfies:** FR-TXN-011, FR-TXN-044
- **Notes:** —

```yaml
DAT-Process:
  process_id: { type: text, required: true, description: "UUID" }
  kind: { type: enum, required: true, description: "action | schedule | job | handler | merge | import | agent_run | sync | kernel" }
  initiator: { type: text, required: true, description: "principal DID" }
  on_behalf_of: { type: text, required: false, description: "principal DID" }
  channel: { type: enum, required: true, description: "workspace | studio | api | sdk | agent | integration | schedule | kernel" }
  client: { type: text, required: false, description: "client application and version" }
  trigger: { type: composite, required: true, description: "{type: user|event|schedule|job|merge|external, ref: text}" }
  parent_process: { type: text, required: false, description: "triggering process id" }
  saga: { type: text, required: false, description: "saga id" }
  bulk: { type: text, required: false, description: "bulk process id" }
  started_at: { type: instant, required: true, description: "host time at start" }
  ended_at: { type: instant, required: false, description: "host time at end" }
  state: { type: enum, required: true, description: "running | committed | aborted | failed" }
  commits: { type: list, required: false, description: "commit ids produced" }
  journal: { type: text, required: false, description: "content-id of the execution journal" }
  idempotency_key: { type: text, required: false, description: "client key" }
  message: { type: text, required: false, description: "commit message; required by audit_level strict (STD-LGS-011); since 1.0-rc2" }
  reason: { type: text, required: false, description: "reason code; required by audit_level strict (STD-LGS-011); since 1.0-rc2" }
```

### STD-TXN-002 — Snapshot and unit of work
- **Clause:** A process MUST read from a snapshot fixed at its first read of each branch. It MUST observe its own uncommitted changes (read-your-writes). Its changes MUST be invisible to other processes until its commit becomes visible.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-2015…2029
- **Satisfies:** FR-TXN-012, FR-TXN-014, FR-VER-103
- **Notes:** —

### STD-TXN-003 — Atomic visibility
- **Clause:** All changes of a process on one branch MUST become visible together in one commit, or not at all. A process that writes several branches produces one commit per branch. These commits are individually atomic, and the process MUST NOT report `committed` until all have been written. If a later branch write fails, the earlier commits MUST be compensated by revert within the same process, and the process ends `failed`.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-2030…2044
- **Satisfies:** FR-TXN-013, FR-VER-013
- **Notes:** Multi-branch processes are rare (for example agent feedback plus audit). Implementations SHOULD avoid them.

### STD-TXN-004 — Flush content
- **Clause:** The flush that makes a commit visible MUST durably write, in one storage transaction:
  - new chunks and versions;
  - entries with their sequence numbers;
  - the commit record and branch head;
  - the kernel indexes and Merkle nodes;
  - the rule binding, the outbox, `sync` projections, the idempotency record and the process state.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-2045…2054
- **Satisfies:** FR-TXN-012, FR-TXN-051
- **Notes:** Chunks already stored in the object store before the transaction are allowed. They are content-addressed and harmless if unreferenced.

## 2. Concurrency

### STD-TXN-020 — Every update names its base
- **Clause:** Every `update`, `end`, `move` and `hide` change MUST carry the version hash it was derived from (`base`). `create` MUST fail if the object already exists on the branch (`TXN.ALREADY_EXISTS`).
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-2060…2069
- **Satisfies:** FR-TXN-021
- **Notes:** —

### STD-TXN-021 — Object-level compare-and-set
- **Clause:** At flush, for each change with a base, the implementation MUST verify that the object's current version on the branch equals the base. If not, the commit MUST fail with `TXN.HEAD_MOVED`, listing every object whose base is stale, with its current version and changed field paths. The branch head moving for unrelated objects MUST NOT cause failure.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-2070…2089
- **Satisfies:** FR-TXN-021, FR-TXN-022, FR-TXN-024
- **Notes:** Commits on one branch are serialised by the branch sequencer. Only object bases are compared.

### STD-TXN-022 — Serializable processes
- **Clause:** A process declared `serializable` MUST additionally record the version of every object it read (its read set). At flush it MUST fail with `TXN.READ_SET_CHANGED` if any of them changed on the branch since its snapshot.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-2090…2099, VER-CONF-6985…6989
- **Satisfies:** FR-TXN-023
- **Notes:** Since 1.0-rc13 (DEC-126; DEC-122 item 1, finding LV-23 of PH-3 step 4):
  - **The read set.** The read set of a serializable process holds, besides the version of every object it read, what its logic read over a set that a later commit can extend: the result of every `read.balance` (STD-ISA-037) — the totals and the number of entries of the ledger key at the `asof` of the read — and the result of every `search.query` (STD-ISA-080) — the identifiers of the objects, in order. At flush each of these reads MUST be made again at the head of the branch, as the same principal, and the process MUST fail with `TXN.READ_SET_CHANGED` when one of them gives another result than the process saw. A page read through a cursor stays at the commit of its cursor and is not part of the read set.
  - **Details.** The error names the reads that changed: `details.reads`, a list of `{kind: balance, class, ledger_key}` and `{kind: query, from, where}` items. A change of an object version alone carries no such list.
  - **What does not change it.** An entry of another ledger key, an entry of the key that is not valid at the `asof` of the read, and a commit that leaves the result of the query as it was do not fail the process. The entries and objects the process writes itself are not part of what it read.
  - **Who declares the mode.** The request declares it (`serializable` of the adapter operation `execute`), or the function the process runs: a function of a logic asset MAY state `serializable: true`, and every process that starts with it is serializable. A function that also states `retryable` is executed again on the new state (STD-TXN-023). A check-then-append over a balance — an overdraft rule, a leave balance — is written this way.
  - **Deferred requests.** A serializable process that stores a pending change (STD-TXN-060) has its read set compared when the pending change is stored; from then on the subject versions of the pending change guard it.
  - A process that is not serializable commits on the totals and results of its snapshot, as before.

### STD-TXN-023 — Automatic retry
- **Clause:** Processes of logic declared `retryable` MAY be re-executed from the start by the implementation after `TXN.HEAD_MOVED` or `TXN.READ_SET_CHANGED`. Each attempt uses a fresh snapshot and the same idempotency key, up to the configured maximum (default 5). Non-deterministic journal values MUST be re-drawn per attempt, and only the successful attempt's journal is kept.

  `retryable` is declared on the exported function. `max_attempts` (default 5) counts all attempts. Each attempt draws its entropy from SHA-256 of the seed and the attempt number (DEC-044).
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-2100…2109
- **Satisfies:** FR-TXN-025
- **Notes:** —

### STD-TXN-024 — Ledger appends and concurrency `[Profile: Ledger]`
- **Clause:** Appends carry no base and never fail with `TXN.HEAD_MOVED`. Invariants over `sync` balance projections MUST be evaluated at flush against the serialised state including all earlier commits of the branch.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-2110…2119
- **Satisfies:** FR-LEDG-034, FR-LEDG-042
- **Notes:** —

## 3. Provenance

### STD-TXN-030 — Derivation records
- **Clause:** For every version or entry written by logic (not by direct field input), the process MUST record a `DAT-Derivation`: the producing logic versions, and the input versions and entries read, as `(object, version, asof)` triples. The record MUST be referenced from the output's `provenance_ref`. When the input set exceeds the configured maximum (default 10,000), it MUST be summarised per class as version ranges plus a Merkle commitment to the full list, which is stored as a chunk.

  In detail (DEC-041): inputs are deduplicated and sorted by object, `asof` and version. The record's content ID (`ubos.chunk.v1`) is the `provenance_ref`, which is part of the version envelope (STD-OBJ-002) and of the entry hash (STD-KIND-020). `mode` defaults to `as_effective`, and `logic` is not empty. `version_range` holds the lowest and highest commit sequence numbers of the input versions of the class, and `inputs_commitment` is the content ID of the full sorted list. An input that names no version of its object fails with `MODEL.REFERENCE_INVALID`.
- **Grammar / Schema:** `DAT-Derivation`
- **Conformance vectors:** VER-CONF-2120…2134
- **Satisfies:** FR-TXN-042, FR-TIME-062, FR-AUD-021
- **Notes:** —

```yaml
DAT-Derivation:
  process_id: { type: text, required: true, description: "producing process" }
  logic: { type: list, required: true, description: "content-ids of logic assets, tables and sheets used" }
  inputs: { type: list, required: false, description: "{object, version, asof} triples" }
  inputs_summary: { type: list, required: false, description: "{class, version_range, count} when truncated" }
  inputs_commitment: { type: text, required: false, description: "content-id of the full input list" }
  mode: { type: enum, required: true, description: "as_originally | as_effective | current (STD-TIME-041)" }
```

### STD-TXN-031 — Trigger lineage
- **Clause:** Every process MUST record its trigger, and its `parent_process` when triggered by an event, job or process. The implementation MUST answer ancestor and descendant queries over these links. A process with trigger type `event` or `job` and no parent fails with `MODEL.DECLARATION_INCOMPLETE`, and a named parent must exist (`IAM.NOT_FOUND`). Ancestors are listed from the nearest parent; descendants are the transitive closure (DEC-041).
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-2135…2144
- **Satisfies:** FR-TXN-041, FR-TXN-043
- **Notes:** —

## 4. Idempotency

### STD-TXN-040 — Idempotency keys
- **Clause:** An idempotency key MUST be scoped by (tenant, VAE, initiator principal, key). The implementation MUST store the payload hash and the result reference with the commit.
  - A request with a known key and an equal payload hash MUST return the stored result without effect.
  - A request with a known key and a different payload hash MUST fail with `TXN.IDEMPOTENCY_MISMATCH`.
  - Records MUST be kept at least 7 days.

  The payload hash is the content ID of the request (branch and changes). Only committed requests store a record, and a replay writes no effects (DEC-041).
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-2150…2164
- **Satisfies:** FR-TXN-031, FR-TXN-032, FR-TXN-033
- **Notes:** Since 1.0-rc9 (DEC-101, finding R-5): an operation that makes more than one commit, or a commit together with another step, under one request (closing and reopening a period, a committed matching run, an unmatch, a restatement, an ingestion) is a composite operation. Given an idempotency key, it MUST store one record of its own under (tenant, VAE, initiator principal, key): the payload hash is the content ID of `{operation, input}`, the input without its process, and the stored result is the result of the operation. A repeated request with an equal hash returns the stored result without effect, also after a restart; another payload fails with `TXN.IDEMPOTENCY_MISMATCH`. The record is stored when the operation has succeeded; the commits inside it carry no key of their own, except the lines of an ingestion, which are idempotent by their ingestion keys (STD-KIND-032).

  Since 1.0-rc11 (DEC-107, finding WF-3): the stored result of a request that calls a port includes the result of the port, so a repeated request returns what the first one returned; an implementation that stores only the commit reference does not satisfy the clause for port calls.

## 5. Outbox

### STD-TXN-050 — Effects after commit
- **Clause:** Effects (events, job enqueues, notifications, deferred connector calls) requested by a process MUST be written to the outbox in the flush, with stable effect IDs. They are released only after the commit is durable, delivered at least once, and ordered per object by commit order. Aborted processes MUST release nothing. Effect IDs are `<process_id>/<n>`, numbered from 1 in request order within the process; delivery follows commit order, and an effect is delivered again until it is acknowledged (DEC-041).
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-2165…2179
- **Satisfies:** FR-TXN-051, FR-TXN-052, FR-EVT-014
- **Notes:** —

### STD-TXN-051 — Pre-commit external calls
- **Clause:** A connector call made before commit MUST be journaled. If its connector declares a compensation operation and the process then aborts or fails, stores a pending change that ends without being applied (STD-TXN-060), or ends with a request for input (STD-ISA-101), the implementation MUST invoke the compensation (at least once, idempotently) and record it.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-2180…2189
- **Satisfies:** FR-TXN-053
- **Notes:** Since 1.0-rc8 (DEC-094):
  - **When it runs.** When a process with successful `now` calls fails (including an attempt that is retried), each call's compensation operation is invoked with the call's request, last call first.
  - **Records.** Each compensation is made under the idempotency key `comp:<process>:<seq>` and recorded in the process record (`compensations`, with `outcome`) and in the exchanges.
  - **At least once.** A compensation that cannot be made now is released as an effect `connector.compensation` for retry.
  - **Exceptions.** An operation declared `compensation: none` is recorded as such. Compensations are not rate-limited.
  - Since 1.0-rc12 (DEC-117, finding K11-1): `<seq>` of the compensation key is the number of the call among the connector calls of the process attempt, from 1 in the order the calls were made. It is not a position in the journal: an implementation MAY journal further records (a decision record, for example) between the calls, and they do not change the keys.

  Since 1.0-rc11 (DEC-107, findings F-2 and F-6 of PH-2 step 6):
  - **Attempts** (F-2). The calls of a process are numbered again in every attempt (STD-TXN-023). The compensations of the first attempt keep the key `comp:<process>:<seq>` and the effect identifier `<process>/c<seq>`; those of attempt `n` from the second on are made under `comp:<process>:<seq>:<n>` and queued as `<process>/c<seq>r<n>`, so that no key repeats across attempts.
  - **Deferred processes** (F-6). The calls a deferring process made before its request stay in place while its pending change is `pending` and when it is `applied`. When the pending change ends `rejected`, `expired`, `invalidated` or `withdrawn`, they are compensated as those of a failed process, last call first, under the keys of the attempt that stored the pending change; the pending change lists them as `compensations`, and so does the record of the deferring process.
  - **Requests for input.** A process that ends with a request for input (STD-ISA-101) compensates its calls before it answers.

  Since 1.0-rc13 (DEC-126; DEC-125 item 3, finding K11-2 of PH-2 step 7):
  - **The attempt in the key.** The `<n>` of `comp:<process>:<seq>:<n>` and of `<process>/c<seq>r<n>` is the number of the attempt of the process that made the call (STD-TXN-023), counted from 1 over every attempt, also those that made no connector call. A call of the second attempt of a process whose first attempt called no connector is compensated under `comp:<process>:<seq>:2`, never under the key of a first attempt.

### STD-TXN-052 — Replayed deliveries
- **Clause:** A process whose trigger carries `replay: true` is a replayed delivery: the delivery of an effect that was released before and is delivered again on request (to a new subscription, or for repair). The context MUST show the mark to the logic as `ctx.trigger.replay`. In a replayed delivery `call.connector` MUST make no exchange and MUST release no effect, unless the trigger carries `allow_effects: true`. Every effect a replayed delivery releases MUST carry `replay: true` in the outbox, and a process that such an effect triggers MUST be a replayed delivery as well.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-2840…2849
- **Satisfies:** FR-EVT-071, FR-EVT-073
- **Part:** `Replay` — optional part, not part of BPA 1.0 (STD-CONF-006, DEC-117)
- **Notes:** Since 1.0-rc11 (DEC-107, findings RP-1 and RP-2 of PH-2 step 6):
  - **Trigger.** The trigger of a process (`DAT-Process.trigger`) MAY carry, besides `type` and `ref`, the members `replay` (boolean), `replay_id` (the identifier of the replay run) and `allow_effects` (boolean). They are set by the host that delivers the effect, never by the logic; `allow_effects` is set only when the subscription allows the effects of its replays explicitly.
  - **Suppressed calls.** The checks of STD-ISA-090 run as in any process. A suppressed call `when: now` answers `{suppressed: true, reason: "replay"}`, which is journaled like a response and counts toward the limit of connector calls of the profile; no exchange is recorded, and nothing is recorded for compensation. A suppressed call `when: after_commit` answers `{effect_id: null, suppressed: true, reason: "replay"}`.
  - **Chains.** The mark on released effects keeps a chain of handlers without external effects: the events and jobs a replayed delivery releases cause replayed deliveries.
  - **Other instructions.** `ask.model` is suppressed in the same way once it is available (STD-ISA-100, DEC-106 item 6).
  - **Journal replay.** `ctx.replay` is another thing: it is true while a process is re-executed from its journal (STD-CTX-012). The journal replay of a replayed delivery restores its trigger and reproduces the suppressed answers.
  - **Outside the standard.** Which effects are replayed to which subscription, and the backfill of projections (FR-EVT-072), are behaviour of the implementation.

## 6. Deferred commits (approvals)

### STD-TXN-060 — Deferred commit semantics `[Profile: Governance]`
- **Clause:** When a decision returns `require: approval`, the implementation MUST store the process's intended changes as a pending change (`DAT-PendingChange`) with their bases and the preview hash, and end the process `committed` without effect on the target. Final approval MUST start a new process that re-validates the changes against the current branch state:
  - if the bases are unchanged, validation passes and separation of duties still holds for the approvals (STD-LGS-042), the changes are committed with the approvals referenced;
  - otherwise the pending change becomes `invalidated`, its approvals are void, and approvers are notified (FR-FLOW-045).

  The final states are `applied`, `rejected`, `expired`, `invalidated` and `withdrawn`; a pending change in a final state never changes again. Every pending change MUST have an expiry. Rejection, expiry or withdrawal discards the pending change. The effects the deferring process emitted MUST be held with the pending change and released with the applying commit, and never otherwise.
- **Grammar / Schema:** `DAT-PendingChange`
- **Conformance vectors:** VER-CONF-2190…2214, VER-CONF-6927…6946
- **Satisfies:** FR-FLOW-042, FR-FLOW-044
- **Notes:** Since 1.0-rc8 (DEC-091):
  - **Request.** A port call made with `defer` stores a pending change when its decisions require steps; without `defer` it fails with `RULE.DECISION_REQUIRES` as before.
  - **Identity.** The pending change is identified by the process that requested it, and `preview` is the content ID of `{branch, changes}`. The requirements are those of STD-LGS-041. `expires_at` is the request time plus the shortest `expires_in`.
  - **States.** At each read or approval, an expired pending change becomes `expired`, and one whose bases are no longer the heads becomes `invalidated`, listing the changed objects with their approved and current bodies (`changed_since`) and keeping the voided approvals.
  - **Application.** The final approval commits the stored changes in a new process with the requester as initiator. A failure of that commit invalidates the pending change with the error code (`invalid_reason`).
  - **Ending.** A rejection ends it as `rejected`; a decision on a pending change that is no longer `pending` returns its state (until 1.0-rc12; since 1.0-rc13 it is refused with its state, see below).
  - Since 1.0-rc12 (DEC-117, finding LV-5): a pending change can be reassigned (STD-LGS-041); the transition emits `PendingChangeReassigned` with `reassigned: {from, to}` and leaves the state `pending`.
  - Since 1.0-rc12 (DEC-117, finding K11-9): the pending change of a saga step ends `invalidated` when its attempt times out (STD-TXN-081).

  Since 1.0-rc9 (DEC-101, findings A-1, A-2, A-4, A-5, A-8):
  - **Invalidation is final.** An invalidated pending change is never applied and never returns to `pending`.
  - **Re-run.** The process of an invalidated pending change MAY be run again as a new process (`rerun_of` names the invalidated pending change). The new process stores a new pending change with a new preview:
    - it carries `supersedes`, and the invalidated one `superseded_by`;
    - it needs new approvals, because no approval of the invalidated pending change counts for it;
    - its initiator and target branch are those of the invalidated pending change (`IAM.DENIED` otherwise);
    - a pending change that is not `invalidated`, or that was already re-run, is not re-run (`MODEL.CONSTRAINT_VIOLATED`); an unknown one is `IAM.NOT_FOUND`.
  - **Expiry.** `expires_at` is always set. Without `expires_in` the pending change expires after the implementation's default period, which MUST be finite; the default is `P30D` unless the implementation is configured otherwise. A re-run does not extend the expiry: its `expires_at` is the earlier of its own and that of the pending change it supersedes.
  - **Commit-time checks.** The applying process evaluates the `incompatible_duty` check of STD-LGS-042 again for every approver and every principal acted for. When one fails, the pending change is invalidated with `invalid_reason` `IAM.DENIED` and the details of the check (`invalid_details`).
  - **Application window.** From the final approval until the applying process ends, the pending change accepts no decision and does not expire. An implementation that applies the change inside the final approval call has no such window.
  - **Result of the deferring process.** The process that stored the pending change ends `committed` with `pending` in its result and no commit; an implementation MAY name this state `deferred` internally.
  - **Limit.** The bases cover the objects the change writes. An object that the decision read and the change does not write (a threshold, a counterparty) may change without invalidating the pending change.

  Since 1.0-rc10 (DEC-105; findings B-2, B-3, B-4, B-5, B-7 and C-11 of PH-2 step 4, T-7 of step 5):
  - **Content** (B-4). Beyond the staged changes a pending change holds what the applying commit needs: the lifecycle transitions and the guard evaluations of the deferring process, the versions of the decision tables it evaluated and of the attachments it went through (`flow`), and the effects it emitted (`effects`). The applying commit applies the transitions and lists the guards, tables and attachments in its rule binding (STD-TIME-040) as the commit of the process would have.
  - **Effects** (B-2). The outbox items of the deferring process are written by the applying commit, with their effect identifiers of the deferring process. A pending change that ends `rejected`, `expired`, `invalidated` or `withdrawn` releases none.
  - **Validation at the request** (B-3). An implementation MAY validate the staged changes when the pending change is requested, as a dry run of the commit rules, and fail the request with the error of the commit; the validation at the application is the one required.
  - **Repeated request** (B-5). A deferred request repeated under its idempotency key (STD-TXN-040) answers with its pending change in its current state and stores nothing.
  - **Withdrawal** (B-7). The requester, and no other principal (`IAM.DENIED`, details `{withdraw: requester_only}`), MAY withdraw a pending change that is `pending`: it ends `withdrawn` with `withdrawn_by` and the reason given, and its approvals are listed as `voided`. A withdrawal of a pending change in a final state returns its state.
  - **Events** (B-7). Every transition emits one event through the outbox: `PendingChangeRequested`, `PendingChangeApplied`, `PendingChangeRejected`, `PendingChangeExpired`, `PendingChangeInvalidated` or `PendingChangeWithdrawn`, with the effect identifier `pending-change/{id}/{type}` and the payload `{pending_change_id, state, initiator, expires_at, approvers}` and, when set, `invalid_reason`, `supersedes`, `superseded_by` and `cseq`. The payload names principals and never the changes. An expiry or an invalidation is emitted when the implementation establishes it, at the latest at the next read or decision.
  - **Commit-time checks** (C-11). Besides the `incompatible_duty` check, the applying process checks again the delegation of every approval given on behalf: when the delegation has ended or was revoked, the pending change is invalidated with `invalid_reason` `IAM.DELEGATION_EXPIRED` (STD-LGS-041).
  - **Application window** (B-7). An implementation MAY report the window between the final approval and the end of the applying process as a state `applying` internally; in the interface the pending change is `pending`.
  - **Adapter.** `withdraw_pending_change {pending_change_id, principal, reason}` returns the pending change.

  Since 1.0-rc11 (DEC-107; findings AL-8 and F-6 of PH-2 step 6, DEC-106 item 7):
  - **Applying process** (AL-8). The process that applies a pending change has an identifier of its own, generated like that of any process without an explicit identifier; it is not derived from the pending change. The identifier is stored in the pending change as `applying_process` when the application starts, and an application that is resumed after an interruption runs under the same identifier.
  - **Calls before the request** (F-6). A pending change that ends without being applied compensates the calls its process made before the request (STD-TXN-051) and lists them as `compensations`.
  - **Saga steps.** The pending change of a deferred step process of a saga records the outcome of the step when it ends (STD-TXN-081).

  Since 1.0-rc13 (DEC-126; DEC-121 item 2 and DEC-122 item 1, finding LV-21 of PH-3 step 4):
  - **A pending change that has ended refuses.** A decision (an approval or a rejection), a withdrawal or a reassignment of a pending change whose state is not `pending` MUST be refused with `FLOW.TRANSITION_NOT_ALLOWED`, the details naming `pending_change_id` and the `state` it ended in; nothing is recorded and no event is emitted. Until 1.0-rc12 such a request returned the pending change without an error, and a client could not tell a decision that counted from one that came too late.
  - **The state is established first.** The request first brings the pending change to the state it has now — `expired` when its expiry has passed, `invalidated` when a base is no longer the head — and that transition stays, with its event, although the request is refused. A request by a principal who could not have made it is refused as before: the withdrawal by another principal than the requester with `IAM.DENIED`, whatever the state.
  - **The final approval.** An approval that meets the last requirement and whose applying commit fails is not refused: it was recorded, and it returns the pending change `invalidated` with `invalid_reason`, as before. A read (`pending_change`) never fails for the state.
  - **Superseded vectors.** VER-CONF-2193, -2194, -2195, -2198, -2200, -2208 and -2210 expected the pending change without an error; they are superseded by VER-CONF-6927…6933 (STD-CONF-030).
  - **No hook of the subject.** A pending change that ends without being applied changes nothing on its subject. A declared reaction of the subject to a rejection (`on_rejected`) is not part of BPA 1.0 (finding LV-19, DEC-121 item 3): a rejection that has to end a business object is a port of that object.

```yaml
DAT-PendingChange:
  target_branch: { type: text, required: true, description: "branch name" }
  changes: { type: list, required: true, description: "DAT-Change items with bases (versions stored as chunks)" }
  preview: { type: text, required: true, description: "content-id of validation and diff at request time" }
  requirements: { type: list, required: true, description: "approval requirements from decisions" }
  approvals: { type: list, required: false, description: "DAT-Approval items" }
  state: { type: enum, required: true, description: "pending | applied | rejected | expired | invalidated | withdrawn (withdrawn since 1.0-rc10)" }
  flow: { type: composite, required: false, description: "{transitions, guards, tables, attachments} of the deferring process, for the applying commit (since 1.0-rc10)" }
  effects: { type: list, required: false, description: "effects of the deferring process, released with the applying commit (since 1.0-rc10)" }
  withdrawn_by: { type: text, required: false, description: "principal DID of the requester who withdrew it (since 1.0-rc10)" }
  withdraw_reason: { type: text, required: false, description: "reason given with the withdrawal (since 1.0-rc10)" }
  expires_at: { type: instant, required: true, description: "expiry; always set since 1.0-rc9" }
  supersedes: { type: text, required: false, description: "the invalidated pending change this one re-runs (since 1.0-rc9)" }
  superseded_by: { type: text, required: false, description: "the pending change of the re-run (since 1.0-rc9)" }
  applying_process: { type: text, required: false, description: "identifier of the process that applies the change, set when the application starts (since 1.0-rc11)" }
  compensations: { type: list, required: false, description: "compensations of the calls the deferring process made, when the pending change ended without being applied (since 1.0-rc11)" }
DAT-Approval:
  approver: { type: text, required: true, description: "principal DID" }
  on_behalf_of: { type: text, required: false, description: "delegator DID" }
  decision: { type: enum, required: true, description: "approve | reject" }
  preview: { type: text, required: true, description: "content-id of the preview approved" }
  at: { type: instant, required: true, description: "time" }
  auth_level: { type: text, required: true, description: "authentication assurance at decision" }
  comment: { type: text, required: false, description: "comment" }
  signature: { type: composite, required: false, description: "DAT-Signature when strong approval is required" }
```

## 7. Bulk processes and sagas

### STD-TXN-070 — Bulk processes
- **Clause:** A bulk process MUST divide its work into child processes of at most the configured change count (default 100,000), linked by `bulk`. In `all_or_nothing` mode, children commit to a staging branch, and completion merges the staging branch once. Resumption MUST continue after the last committed child. Children are `job` processes triggered by the bulk process (`parent_process` and `bulk`). In `all_or_nothing` mode the staging branch is created from the target at the start. A failing child stops the bulk process in state `failed`; resumption divides the work again and starts with the first child that is not committed (DEC-041).
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-2215…2224
- **Satisfies:** FR-TXN-015, FR-MIG-032
- **Notes:** —

### STD-TXN-080 — Sagas
- **Clause:** A saga MUST be a Definition object that lists steps (a process spec and an optional compensation) and the saga state. Each step is a process linked by `saga`. On step failure or timeout, compensations of completed steps MUST run in reverse order, unless the saga declares forward recovery. Saga state transitions MUST be committed, so that execution resumes after crashes without repeating completed steps.
- **Grammar / Schema:** `DAT-Saga`
- **Conformance vectors:** VER-CONF-2225…2244
- **Satisfies:** FR-TXN-061, FR-TXN-062, FR-TXN-063
- **Notes:** Since 1.0-rc8 (DEC-092):
  - **Objects.** A saga is an object of the genesis class `Saga`. Its author writes `name`, `steps`, `recovery` and `max_attempts`. The state members (`status`, `completed`, `compensated`, `current`, `error`, `log`) are written only by the saga's execution; a change that writes them fails with `FLOW.STATE_DIRECT_WRITE`.
  - **Steps.** A step's process and compensation are port calls `{target, port, params}`. Each runs as its own process and commit, and its process record carries `saga` and `saga_step` (`step`, `attempt`, `phase`).
  - **States.** A saga moves from `pending` to `running`, then ends `completed`; on a failure under backward recovery it moves to `compensating` and ends `compensated`. A failed compensation, or forward recovery that has used `max_attempts` attempts, ends it `failed`. A step without a compensation counts as compensated.
  - **Timeouts.** A step whose process ends by a limit termination (`LOGIC.LIMIT_EXCEEDED`) has timed out.
  - **Commits.** Every state transition is one commit, before and after each step process. On resumption, a step whose process committed is not run again; its recorded outcome is used. The adapter operation `run_saga` runs or resumes a saga; with `interrupt_after: n` it stops after n commits, as a crash would.

  Since 1.0-rc10 (DEC-105, findings S-3, S-4, S-6):
  - **Timeouts.** A step MAY declare `timeout` and `on_timeout`; a saga then also ends `escalated`. Recorded outcomes, timeouts, the retry of compensations and concurrent executions are specified by STD-TXN-081.
  - **States.** Every started saga ends: `completed`, `compensated`, `failed` or `escalated`. Under backward recovery it ends `completed` or `compensated` unless a compensation fails for the last time or a step that declares escalation times out. `compensated` means that every declared compensation of a completed step has run once; the effect of a completed step without a compensation stays in place.
  - **Attempts.** `max_attempts` also bounds the attempts of each compensation (STD-TXN-081).

  Since 1.0-rc11 (DEC-107, findings SG-4 and SG-5 of PH-2 step 6):
  - **Classes** (SG-4). An object of a class below `Saga` is a saga: the checks of the declaration, the protection of the state members and the execution apply to it as to an object of `Saga`.
  - **Deferred steps** (SG-5). The process spec of a step or of a compensation MAY carry `defer: true`: the step process is then run as a deferring request (STD-TXN-060), and a decision that requires steps stores a pending change instead of failing the step. Without `defer` such a decision fails the step with `RULE.DECISION_REQUIRES`.

```yaml
DAT-Saga:
  name: { type: text, required: true, description: "name" }
  steps: { type: list, required: true, description: "{name, process, compensation, timeout, on_timeout} items; process and compensation are {target, port, params, defer} (defer since 1.0-rc11); timeout is a duration and on_timeout is fail (default) or escalate (both since 1.0-rc10, STD-TXN-081)" }
  recovery: { type: enum, required: false, description: "backward (default) | forward" }
  max_attempts: { type: integer, required: false, description: "attempts per step under forward recovery and, since 1.0-rc10, per compensation (default 1)" }
  status: { type: enum, required: false, description: "pending | running | compensating | completed | compensated | failed | escalated (written by the execution; escalated since 1.0-rc10)" }
  completed: { type: list, required: false, description: "names of the completed steps (written by the execution)" }
  compensated: { type: list, required: false, description: "names of the compensated steps (written by the execution)" }
  current: { type: composite, required: false, description: "{step, attempt, phase} of the step in progress (written by the execution)" }
  error: { type: composite, required: false, description: "the failed or timed-out step and error code; `compensation: {step, code, attempts}` when a compensation failed or timed out (written by the execution)" }
```

### STD-TXN-081 — Saga outcomes, timeouts and concurrent executions
- **Clause:** The outcome of every step process and compensation process of a saga — committed, failed or timed out — MUST be recorded durably once under the key `(branch, saga, step, attempt, phase)`. The saga's execution MUST act only on recorded outcomes, and an invocation under a key that has an outcome MUST do nothing. When the timeout of an attempt passes and no outcome is recorded under its key, the execution MUST first record the outcome `timed_out` under that key, on the branch of the step, and only then take the action the step declares; when the process recorded its outcome first, the timeout is void and the saga continues with the recorded outcome. Every state transition of a saga MUST be a commit whose base is the head of the saga object (STD-TXN-021); an execution whose commit conflicts MUST read the saga object again, and every decision MUST be derived from the saga object and the recorded outcomes. A failed or timed-out compensation MUST be attempted again, under a new attempt, until `max_attempts` attempts are used.
- **Grammar / Schema:** `DAT-SagaOutcome`; `DAT-Saga` (STD-TXN-080)
- **Conformance vectors:** VER-CONF-2815…2839, VER-CONF-6962…6964
- **Satisfies:** FR-TXN-061, FR-TXN-062, FR-TXN-063
- **Notes:** Since 1.0-rc10 (DEC-105, findings S-1…S-6 of the saga model, `saga.tla`):
  - **Outcomes** (S-2). An outcome is `ok` (the process committed; the outcome is recorded in the commit of its effect), `error` (the process failed; `code` is its error code) or `timed_out` (`code` is `FLOW.STEP_TIMED_OUT`). A failed attempt is final: it is never run again under its key, and a retry is a new attempt. The process record of a step (STD-TXN-001) carries `saga` and `saga_step`, also when the process failed.
  - **Timeouts** (S-1, S-4). The timeout of an attempt runs from the commit that makes it the saga's `current` attempt. A step without `timeout` has the default of the implementation, which MUST be documented and MAY be none; the vectors run without a default. An attempt has timed out when `timed_out` is recorded under its key, or when its process ended by a limit termination (`LOGIC.LIMIT_EXCEEDED`, STD-TXN-080).
  - **Action** (S-4). With `on_timeout: fail`, the default, a timed-out attempt is handled as a failed one under the saga's recovery: compensation under backward recovery, the next attempt or `failed` under forward recovery. With `on_timeout: escalate` the saga ends `escalated`, with `error.step` and `error.code` of the timed-out step; the saga waits for manual resolution and no compensation runs.
  - **Fence** (S-1). Recording `timed_out` under the key fences the attempt: a step process that would still commit finds the key taken and does nothing. An implementation whose step processes run on another branch or VAE records the outcome there, in the commit of the effect.
  - **Compare-and-set** (S-5). Two executions of the same saga (a restarted node and a slow one) are kept apart by the base of each transition; a lease on the saga is an optimisation, not a safety condition.
  - **Compensations** (S-6). The timeout of a step also applies to each attempt of its compensation, with the same fence. A compensation that fails or times out is retried under the next attempt; after `max_attempts` attempts the saga ends `failed`, with `error.compensation: {step, code, attempts}`. A compensation that times out on a step with `on_timeout: escalate` ends the saga `escalated`. Under backward recovery the commit of a saga in which a step without a compensation is followed by another step returns a warning (`MODEL.DECLARATION_INCOMPLETE`, severity `warning`, `name` the step; STD-LGS-030).
  - **Adapter.** `run_saga` returns `outcomes`, the recorded outcomes of the saga in the order recorded. `commits` counts the commits of the saga's transitions and of the step processes that committed; the record of a failed or timed-out outcome is not counted. `execute` with `process: {saga, saga_step: {step, attempt, phase}}` invokes a step process as a late or repeated invocation would: under a key that has an outcome it runs nothing and returns `{result, attempts: 0, saga_outcome: {outcome, code?}}`; under a free key the process runs and its outcome is recorded.
  - Since 1.0-rc12 (DEC-117, findings K11-9, K11-12):
  - **Timeout of a deferred step** (K11-9). When `timed_out` is recorded under the key of an attempt whose process stored a pending change, the pending change ends in the same step: `invalidated` with `invalid_reason` `FLOW.STEP_TIMED_OUT`, its approvals void and the calls its process held compensated (STD-TXN-060, STD-TXN-051). It does not stay `pending` until an approval or its expiry.
  - **A key taken by another process** (K11-12). When the application of a pending change finds an `ok` under its saga key that another process recorded, the pending change ends `invalidated` with `invalid_reason` `LOGIC.CANCELLED`; with an `error` or `timed_out` outcome under the key the reason is the code of that outcome.

  Since 1.0-rc11 (DEC-107, findings SG-1, SG-2, SG-3, SG-5, SG-9 and SG-10 of PH-2 step 6):
  - **Key** (SG-1). The key includes the branch: the state of a saga is that of its object on one branch, and the same saga object on two branches has two executions with separate outcomes.
  - **Start of a timeout** (SG-2). The timeout of an attempt runs from the instant at which the implementation makes the commit that sets the attempt `current`, read from the clock that also decides whether the timeout has passed. This instant need not equal the transaction time of that commit, which is a hybrid logical time (STD-TIME-001).
  - **Evidence** (SG-3). Outcome records are kept beside the commits: they are not part of a commit record, a state root, a proof or an archive of this release. The transitions of the saga object are commits and are proven as such; an outcome `ok` names the commit of its process.
  - **Deferred step processes** (SG-5). A step process that stored a pending change (STD-TXN-080) has no outcome yet: the saga stays in its state with the attempt `current`, and the execution returns. The outcome is recorded when the pending change ends: `ok` in the applying commit; `error` with `RULE.DECISION_DENIED` when it is rejected, with its `invalid_reason` when it is invalidated, and with `RULE.DECISION_REQUIRES` when it expires or is withdrawn. The timeout of the attempt keeps running: when it passes first, `timed_out` is recorded under the key, and the application of the pending change finds the key taken, so the pending change ends `invalidated` with `invalid_reason` `FLOW.STEP_TIMED_OUT`.
  - **Outcome record** (SG-10). `DAT-SagaOutcome` carries `branch` and, for an outcome `ok` whose process committed, `cseq` and `commit_id` of that commit.
  - **Vector range** (SG-9). The range of the clause is an allocation; identifiers inside it that no vector uses are free.
  - **Adapter.** While a step waits for its pending change, `run_saga` returns `waiting: {pending_change_id}`.

  Since 1.0-rc13 (DEC-126; finding LV-21):
  - A decision on the pending change of a deferred step that ended with the timeout of its attempt is refused with `FLOW.TRANSITION_NOT_ALLOWED` and the state `invalidated` (STD-TXN-060). VER-CONF-2838 expected the pending change without an error and is superseded by VER-CONF-6962.

```yaml
DAT-SagaOutcome:
  step: { type: text, required: true, description: "name of the step" }
  attempt: { type: integer, required: true, description: "attempt, from 1" }
  phase: { type: enum, required: true, description: "forward | compensate" }
  outcome: { type: enum, required: true, description: "ok | error | timed_out" }
  code: { type: text, required: false, description: "error code of a failed or timed-out attempt" }
  branch: { type: text, required: false, description: "branch of the saga execution (since 1.0-rc11)" }
  cseq: { type: integer, required: false, description: "commit sequence number of the process, outcome ok (since 1.0-rc11)" }
  commit_id: { type: text, required: false, description: "commit of the process, outcome ok (since 1.0-rc11)" }
```

## 8. Workflows

### STD-TXN-090 — Workflow definitions and instances
- **Clause:** A workflow definition MUST be a versioned Definition object (`DAT-WorkflowDefinition`) with typed variables, a start step and steps of the types `action`, `wait_event`, `timer`, `human_task`, `decision`, `parallel` with `join`, `sub_workflow` and `end`. A workflow instance MUST be a System-kind object, pinned to the definition version current when it started, whose state advances only through the workflow operations. Every step MUST be one committed state change, and an action's port call MUST be idempotent by `(instance, step, visit, attempt)`. A `join` MUST fire once, when all branches of its `parallel` step have arrived.
- **Grammar / Schema:** `DAT-WorkflowDefinition`
- **Conformance vectors:** VER-CONF-2245…2264, VER-CONF-6907…6910, VER-CONF-6952…6961
- **Satisfies:** FR-FLOW-061, FR-FLOW-062
- **Notes:** Since 1.0-rc8 (DEC-092):
  - **Expressions.** Conditions, parameters, correlation keys and sub-workflow inputs are L1 expressions over the variables as `params`.
  - **Steps.**
    - `action` calls a port as a process linked by `workflow` (`instance`, `step`, `visit`, `attempt`) and stores the result in `result`. A failure retries the step up to `retries` times, then follows `on_error`, or else the instance ends `failed`.
    - `decision` follows the first case whose `when` is true, or the branch of a decision table's `output` value; otherwise `default`.
    - `parallel` starts a token per branch; `join` continues once, after the last branch arrives.
    - `sub_workflow` starts a child instance with `inputs` and waits for it to end; `outputs` copy child variables into the parent. A child that fails fails the parent.
    - `end` ends the instance `completed` or `failed`.
  - **Steps of an instance.** A visit counts how often an instance entered a step, so steps in loops keep distinct identities.
  - **Instances.** The adapter operation `start_workflow` creates an instance and advances it until every token waits or it ends. A change that writes a `WorkflowInstance` fails with `LOGIC.FORBIDDEN_TARGET`.
  - Since 1.0-rc12 (DEC-117, finding LV-6): an `action` step names its target either as the constant `target` or as `target_expr`, an L1 expression over the variables whose value is the URI or identifier of the object, evaluated when the step runs; exactly one of the two is given (`MODEL.DECLARATION_INCOMPLETE` otherwise). An instance can so act on the object it was started for, passed as a variable. An instance is also started by the instruction `run.workflow` (STD-ISA-056), in the commit of the process that calls it.

  Since 1.0-rc11 (DEC-107, DEC-106 items 1 and 3; findings WF-1 and WF-5 of PH-2 step 6):
  - **Timer steps** (WF-1). A timer step names either `after`, a delay from the entry into the step, or `due`, an L1 expression that gives the due time; a step with both or neither is refused (`MODEL.INVALID_VALUE`, `MODEL.DECLARATION_INCOMPLETE`). STD-TXN-091 defines the evaluation.
  - **Failures of a step** (WF-5). The instance has the status `suspended` and the members `failure` and `error` of STD-TXN-093.

  Since 1.0-rc13 (DEC-126; DEC-119, DEC-121 item 2, part 4c of PH-3):
  - **An action that defers.** An `action` step MAY state `defer: true`: its port then runs as a deferring request (STD-TXN-060). When the decisions of the port require steps, a pending change is stored, the step is done with the result of the request, and the instance goes on; the change is applied, or not, by its approvals, outside the instance. Without `defer` such a decision is the failure `RULE.DECISION_REQUIRES` of the action, handled by `retries` and `on_error`. A port that requires nothing commits as every action does. A `defer` that is not a boolean is `MODEL.INVALID_VALUE`. A definition that has to wait for the decision waits for an event the applied change emits.
  - **The role of an instance.** An instance keeps the role and the kind of the principal it was started with — those of the process that started it (`ctx.role`, `ctx.principal_kind`). Every action step of the instance runs as the initiator of the instance in that role and kind, whoever advanced the instance: the principal who completed a task, a timer, an event. An instance started without a role has none. The role is not a variable of the instance and a step cannot change it.
  - **Who starts.** For a start over the protocol the role and the kind are those of the session (STD-PROTO-014); for `run.workflow` those of the process (STD-ISA-056); for a schedule those the host states for `run_as` (STD-TXN-095); the adapter operation `start_workflow` takes them as `ctx: {role?, principal_kind?}` (a `ctx` that is not a map is `MODEL.INVALID_VALUE`).

```yaml
DAT-WorkflowDefinition:
  name: { type: text, required: true, description: "name" }
  variables: { type: list, required: false, description: "{name, type, constraints, default} items" }
  start: { type: text, required: true, description: "the first step" }
  steps: { type: composite, required: true, description: "step name -> DAT-WorkflowStep" }
DAT-WorkflowStep:
  type: { type: enum, required: true, description: "action | wait_event | timer | human_task | decision | parallel | join | sub_workflow | end" }
  next: { type: text, required: false, description: "the following step (all types except decision, parallel and end)" }
  target: { type: text, required: false, description: "action: the object URI" }
  port: { type: text, required: false, description: "action: the port" }
  params: { type: composite, required: false, description: "action: parameter -> L1 expression" }
  retries: { type: integer, required: false, description: "action: retries after a failure (default 0)" }
  on_error: { type: text, required: false, description: "action: the step after the last failed attempt" }
  result: { type: text, required: false, description: "the variable that receives the result, event payload or task data" }
  event_type: { type: text, required: false, description: "wait_event: the event type" }
  correlation: { type: text, required: false, description: "wait_event: L1 expression of the correlation key" }
  buffer: { type: duration, required: false, description: "wait_event: how long an earlier event stays deliverable" }
  after: { type: duration, required: false, description: "timer: the delay from entering the step (after or due)" }
  due: { type: text, required: false, description: "timer: L1 expression of the due time, an instant or a date (since 1.0-rc11, STD-TXN-091)" }
  target_expr: { type: text, required: false, description: "action: L1 expression of the target over the variables, in place of target (since 1.0-rc12)" }
  defer: { type: boolean, required: false, description: "action: run the port as a deferring request (since 1.0-rc13)" }
  calendar: { type: text, required: false, description: "timer with due: URI of the business calendar whose time_zone ends a due date (since 1.0-rc12)" }
  assignee: { type: text, required: false, description: "human_task: the principal who completes it" }
  cases: { type: list, required: false, description: "decision: {when, next} items" }
  default: { type: text, required: false, description: "decision: the step when no case applies" }
  table: { type: text, required: false, description: "decision: a decision table (object ID or URI)" }
  inputs: { type: composite, required: false, description: "decision with a table, sub_workflow: name -> L1 expression" }
  output: { type: text, required: false, description: "decision with a table: the output that selects the branch" }
  branches: { type: list, required: false, description: "parallel: the first steps of the branches; decision with a table: output value -> step" }
  join: { type: text, required: false, description: "parallel: the join step" }
  definition: { type: text, required: false, description: "sub_workflow: the child definition (object ID or URI)" }
  outputs: { type: composite, required: false, description: "sub_workflow: parent variable -> child variable" }
  outcome: { type: enum, required: false, description: "end: completed (default) | failed" }
```

### STD-TXN-091 — Workflow events, timers and tasks
- **Clause:** An event MUST be matched to waiting steps by `(event type, correlation key)` and MUST wake at most one of them: the one that has waited longest. An event that matches no waiting step MUST be buffered and delivered to a step that starts waiting within that step's declared `buffer` window. A timer MUST fire when the clock reaches its due time. The due time of a timer step that names a `due` expression MUST be computed when the step is entered and MUST be computed again when a business calendar changes on the branch of the instance. A human task MUST be completed only by its assignee, and completing the same `(instance, step, visit)` again MUST return the first result. An event delivered again under its event ID MUST return the first result.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-2265…2284, VER-CONF-6915…6918
- **Satisfies:** FR-FLOW-064
- **Notes:** Since 1.0-rc8 (DEC-092):
  - **Operations.**
    - `deliver_event {event_type, key, payload, event_id}` returns the woken step or `buffered`.
    - `complete_task {instance, step, principal, data}` continues a human task. A step that does not wait fails with `FLOW.TRANSITION_NOT_ALLOWED`, another principal with `IAM.DENIED`, and other data under the same identity with `TXN.IDEMPOTENCY_MISMATCH`.
    - Timers fire when `set_now` advances the clock, in the order of their due times.
  - **Order of waiting.** Steps that wait for the same type and key are ordered by the sequence number of the commit that made them wait, then by instance and token.
  - Since 1.0-rc12 (DEC-117, finding K11-5): **the business time zone.** A due rule that gives a date is due at the first instant of the following day in the time zone of the business calendar the timer step names with `calendar` (`time_zone` of STD-KIND-030), read on the branch of the instance; without `calendar`, or for a calendar without `time_zone`, the zone is `UTC`. An unknown calendar is a failure of the step (`IAM.NOT_FOUND`, STD-TXN-093). The zone is read again when the due time is computed again.

  Since 1.0-rc11 (DEC-107, DEC-106 item 1; findings WF-1 and WF-9 of PH-2 step 6):
  - **Due rules** (WF-1). The `due` expression of a timer step is evaluated in the commit in which the token enters the step, over the variables as `params`. `now()` and `today()` give the clock of that entry. Names of calendars and rates are canonical URIs of stored objects (STD-EXPR-005), read on the branch of the instance at its head, at the valid date of the entry. An instant is the due time; a date is due when it ends, at the first instant of the following day in the business time zone. Another result fails the step with `LOGIC.TYPE_ERROR` (a failure of the step, STD-TXN-090). The waiting step keeps the rule as `rule: {expr, params, at}` with its `due`.
  - **Calendar changes** (WF-1). A commit that writes an object of the class `BusinessCalendar` or of a class below it is followed by the evaluation of every rule that waits on that branch, with the `params` and the clock `at` of its first evaluation and the calendars as they are now. A due time that changed is written as one committed change of the instance, logged as `due_changed` with `from` and `to`; a due time that is not after the clock fires. A rule that cannot be evaluated any more keeps its due time. An implementation MAY evaluate the rules in the commit of the calendar or right after it, but before any of the timers concerned fires.
  - **Order of waiting** (WF-9). Tokens are ordered by their number (`t2` before `t10`), not as text.

  Since 1.0-rc13 (DEC-126; DEC-125 item 1f, finding O-9 of PH-3 step 5):
  - **Who works a task is not a policy question.** Completing a task is decided by the rule of this clause alone — the assignee completes it, `IAM.DENIED` otherwise — and the commit that records the completion is not put to the access policies of the implementation a second time: a policy cannot say, task by task, who its assignee is, and the assignment is the grant. The permission of the request kind (`task.complete`, STD-PROTO-014) says only that a principal may use the route.
  - An implementation that offers work lists — tasks with queues, a claim and a release (outside BPA 1.0, STD-TXN-093) — decides the claim, the release and the completion of a task the same way, by the eligibility of the task (its assignee, the members of its queue, its owner), and opens the routes with one permission for working tasks (`task.work` in the reference implementation) that a default policy gives to every principal. Reading, creating, reassigning and cancelling tasks stay actions the organisation grants.

### STD-TXN-092 — Workflow migration
- **Clause:** A running instance MUST continue on its pinned definition version after the definition changes. Moving it to another version MUST be an explicit migration that maps every active step (every waiting step and every join not yet fired) to a step of the same type; a migration that leaves a step unmapped MUST fail with `MODEL.MIGRATION_REQUIRED`. The migration MUST be recorded on the instance.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-2285…2294
- **Satisfies:** FR-FLOW-062
- **Notes:** Since 1.0-rc8 (DEC-092): the adapter operation `migrate_workflow {instance, version, step_map}` migrates to `version` (default: the definition's head). A step mapped to a missing step or a step of another type fails with `MODEL.INVALID_VALUE`; an instance that has ended fails with `MODEL.CONSTRAINT_VIOLATED`. `migrations` records the versions and the step map.

### STD-TXN-093 — Failures of workflow steps and suspension
- **Clause:** A step of a workflow instance that cannot be executed MUST be recorded with the instance as a failure, in one commit, without advancing its token and without failing the operation that advanced the instance. A step that fails three times in succession with the same error MUST suspend its instance: status `suspended`, with the error, and the event `WorkflowInstanceSuspended`. A suspended instance MUST NOT advance, fire a timer, consume an event or accept the completion of a task until it is resumed explicitly.
- **Grammar / Schema:** `DAT-WorkflowFailure`
- **Conformance vectors:** VER-CONF-2850…2869
- **Satisfies:** FR-FLOW-061, FR-FLOW-062, FR-EVT-053
- **Notes:** Since 1.0-rc11 (DEC-107, DEC-106 item 3; finding WF-5 of PH-2 step 6). The rule follows that of poison jobs (DEC-076).
  - **Failures.** A step cannot be executed when executing it raises an error that is not the outcome of an action: an expression that cannot be evaluated, a decision table without a match, a value that does not fit its variable, a definition of a sub-workflow that is not found. The failure of an action's port is an outcome of the step, handled by `retries` and `on_error` (STD-TXN-090), and is not counted here.
  - **Record.** Each failure is one committed change of the instance: `failure: {step, visit, token, code, count}` (`DAT-WorkflowFailure`) and a log entry with the outcome `error`, the `code` and the number of `failures`. `count` counts the failures in succession of the same token at the same step and visit with the same error code; another code starts the count at 1, and a step that advances clears `failure`.
  - **The advancing operation.** The operation that advanced the instance — a start, an event, a completed task, a timer, a resume — has done its own part and succeeds; its result shows `failure`. The failed step is attempted again each time the instance is advanced.
  - **Suspension.** With the third failure the same commit sets `status: suspended` and `error: {step, visit, code, failures}` and releases the event `WorkflowInstanceSuspended` with the payload `{instance_id, step, visit, code, failures}`. The instance keeps its tokens and its waiting steps. An event leaves a suspended instance waiting (it is buffered or dropped as for an instance that does not wait for it), its timers stay due, and completing one of its tasks fails with `FLOW.TRANSITION_NOT_ALLOWED`. The threshold of three is fixed in this release.
  - **Operators.** An implementation presents suspended instances to its operators; the reference implementation creates a task in its operations queue from the event. Tasks outside workflows are not part of BPA 1.0.
  - **Resuming.** The adapter operation `resume_workflow {branch, instance, principal, reason}` returns a suspended instance to `running` in one commit that clears `failure` and `error` and logs the outcome `resumed` with the principal and the reason; the instance then advances, so the step is attempted again with a count from 1, and timers that came due meanwhile fire. For a running instance the operation only advances it; for an ended one it fails with `FLOW.TRANSITION_NOT_ALLOWED`.
  - Since 1.0-rc12 (DEC-117, findings K11-7, K11-8):
  - **Sub-workflows** (K11-7). A `sub_workflow` step resolves the definition of its child and evaluates the inputs before its token waits. A child that cannot be started — an unknown definition, an input that does not fit — is a failure of the step as above: the token stays at the step, the failure is counted, the step is attempted again when the instance is advanced, and the third failure suspends the instance.
  - **Operators** (K11-8). An implementation that presents suspended instances as tasks names the task `workflow_suspended` and gives it to the role `operations`. A job that is dead after its attempts (the poison rule) is presented the same way, as a task `job_dead` for the same role. These tasks are outside workflows and outside the conformance of BPA 1.0.

  Since 1.0-rc13 (DEC-126; DEC-125 item 3, finding K11-8 of PH-2 step 7):
  - **The task of a dead job.** A node that presents dead jobs as tasks (the note of 1.0-rc12) opens one task `job_dead` per dead job for the role `operations`, naming the job, its kind and its last error. Retrying the job completes the task; cancelling the job cancels it; a job that dies again after a retry opens a new task. As before, these tasks are outside the conformance of BPA 1.0.

```yaml
DAT-WorkflowFailure:
  step: { type: text, required: true, description: "name of the step that could not be executed" }
  visit: { type: integer, required: true, description: "visit of the step" }
  token: { type: text, required: true, description: "token at the step" }
  code: { type: text, required: true, description: "error code of the failure" }
  count: { type: integer, required: true, description: "failures in succession with this code" }
```


## 9. Schedules

### STD-TXN-095 — Schedules
- **Clause:** A schedule MUST be a Definition object of the genesis class `Schedule` (below `ConfigAsset`) with a rule, a time zone, an optional active window, a misfire policy, a target and the principal its firings run as (`DAT-Schedule`). A schedule that does not have this form MUST be refused at commit (`MODEL.CONSTRAINT_VIOLATED` for a missing required member, as for any class; `MODEL.DECLARATION_INCOMPLETE` for a rule or a target kind that is not one of this clause; otherwise `MODEL.INVALID_VALUE`).

  **Slots.** The rule defines the *slots* of the schedule, each an instant:
  - `{cron}` — five fields `minute hour day month weekday` holding numbers, `*`, lists (`,`), ranges (`-`) and steps (`/n`); weekday 0 is Sunday; when day and weekday are both restricted a date matches when either matches. A slot is each matching local minute in the time zone of the schedule.
  - `{calendar, at}` — one slot at the local time `at` (`HH:MM`) on each business day of the business calendar the URI names (STD-TIME-050), the calendar read at that day.

  The local time of a slot MUST be kept across changes of daylight saving time. A local time that does not exist is the first instant after the gap; a local time that occurs twice gives one slot, at the earlier instant (STD-FND-016). A slot whose local date lies outside the window `{from, to}` (dates, `to` exclusive) is not a slot. The slots are those of the version of the schedule in force when they are computed: a committed change of a schedule MUST be in force for the next slot, without a restart.

  **Firing.** The firing of a slot MUST run the target exactly once per schedule, line and slot, as one process of the kind `schedule` whose initiator is `run_as` and whose trigger names the schedule and the slot; the process identifier is derived from the schedule and the slot, so a second firing of the same slot — by another node, after a failover — starts nothing and reports the process of the first. A firing whose process fails is not a firing: the slot can be fired again. A slot is not fired before its instant, and a schedule that is disabled (`enabled: false`) or paused is not fired (`FLOW.TRANSITION_NOT_ALLOWED`).

  **Targets.** `{kind: port, target, port, params?}` executes the port of the object; `{kind: logic, asset, function, args?}` runs the function of the logic asset; `{kind: workflow, definition, variables?}` starts an instance of the workflow definition (STD-TXN-090); `{kind: close_period, period}` closes the period (STD-KIND-026). The target runs on the line of the schedule object unless the schedule names a `branch`. Wherever a value in a member of the target other than `kind` is a map `{expr}`, the value is the result of that L1 expression (STD-EXPR-001) evaluated for the slot with the parameters `slot` (the instant), `date` (the local date of the slot in the time zone of the schedule), `year`, `month` and `day` (of that date); any other value is a constant. The identifiers a firing needs — the instance of a workflow, the close artefact — are derived from the schedule and the slot.

  **Misfire.** When slots have passed without a firing — the node was down, the schedule was paused — the policy decides which of the missed slots are fired when the schedule runs again: `fire_all` every missed slot in slot order, `fire_once` (the default) the latest missed slot only, `skip` none. A slot that is due at the instant of the evaluation is not a missed slot and is fired under every policy.
- **Grammar / Schema:** `DAT-Schedule`
- **Conformance vectors:** VER-CONF-6835…6874
- **Satisfies:** FR-EVT-041, FR-EVT-042, FR-EVT-043, FR-EVT-044, FR-PKG-011
- **Notes:** Since 1.0-rc12 (DEC-117; findings LV-13, DM-2 and DM-3 of PH-2 step 22). Until 1.0-rc11 schedules were objects of the reference implementation only, so a Buk could not ship one; a target was one constant object with constant parameters, and no target could close a period.
  - **Buks.** A schedule is shipped as an `object` item of the class `Schedule` (STD-PKG-003); the plan counts it in the category `schedules`. `run_as` names a principal of the target VAE; a Buk that cannot know it declares a configuration entry and its installer writes the schedule (the authority-relative URI of STD-ADDR-001 covers the URIs of a target).
  - **Within BPA 1.0 (informative; since 1.0, DEC-128 item 4).** The configuration item of a Buk is defined by STD-PKG-024, which belongs to the optional part `PackageAdministration` and is not part of BPA 1.0 (STD-CONF-006). Within BPA 1.0 a Buk can therefore ship a usable `Schedule` only when it knows the principal DID of the target VAE that `run_as` names. This note changes no requirement and no vector.
  - **What the standard leaves open.** When a node evaluates its schedules, how several nodes agree on who fires a slot, and the operations to pause and resume (a commit that sets `paused`) are the implementation's; the standard fixes the slots, the misfire policy and the effect of a firing. A node records the slot it evaluated last per schedule and line; `after` below is that slot.
  - **Adapter operations.** `schedule_slots {branch, schedule, from, to}` returns `{schedule, slots}`: the slots s with `from <= s < to`, at most 1,000 and over at most ten years (`LOGIC.LIMIT_EXCEEDED`). `schedule_due {branch, schedule, after}` returns `{schedule, fire, skipped}`: of the slots s with `after < s <= now` that were not fired, those to fire now under the misfire policy and those the policy skips; a disabled or paused schedule gives none. `fire_schedule {branch, schedule, slot, ctx?, grants?}` (`ctx` and `grants` since 1.0-rc13, see below) fires one slot and returns `{schedule, slot, status: fired | duplicate, process_id, target, result}`, `target` being the target with its expressions evaluated; a `slot` that is not a slot of the schedule or lies in the future is refused with `MODEL.INVALID_VALUE`.
  - **Rule forms outside 1.0-rc12.** The reference implementation also accepts a calendar rule with `nth` (the n-th business day of a month); it is not part of this clause.
  - `close_period` as a target makes the year-end close one job (finding DM-3); an instruction that closes a period from logic is not defined.

  Since 1.0-rc13 (DEC-126; DEC-125 item 3, part 6b of PH-3):
  - **The principal context of a firing.** A firing runs as `run_as`, and it is authorized as a request of that principal would be. The host that drives the schedules states what its directory of identities says of that principal: `ctx` with its `principal_kind`, its `role` and the `channel`, and `grants` when its credential is scoped (STD-ISA-005). The target then runs in that role and kind — the guards of a port read them, a workflow instance keeps them (STD-TXN-090) — and is denied what the principal may not do (`IAM.DENIED`). The principal is always the schedule's: a `ctx` that names another `principal` MUST be refused with `MODEL.INVALID_VALUE` (details `field: ctx`), and a host never lends a firing its own identity. Without `ctx` the firing has no role and the kind of a default request.
  - **A refused firing** is a failed firing: the slot is not fired and can be fired again, for example after the principal was given the missing permission.
  - **When a node evaluates** (the reference implementation; the standard still leaves it open). The node that leads a VAE reads the `Schedule` objects of `main` — and of the classes below `Schedule` — when the head of `main` moved, and evaluates them every second at its clock with `schedule_due`. Each slot to fire becomes one job whose identifier is derived from the schedule and the slot; the job calls `fire_schedule` with the context above and is retried and dead-lettered as every job (STD-TXN-093).
  - **The cursor.** The node keeps per schedule and line the slot it evaluated last (`after` of `schedule_due`) and moves it after the jobs of an evaluation are enqueued, so a slot is never passed over without its job. A schedule the node sees for the first time gets its cursor at the instant it is seen and fires nothing for the past: the misfire policy applies to slots missed after that. Whatever the cursors of several nodes say, a slot is fired once per schedule, line and slot (the Firing rule of the clause).

```yaml
DAT-Schedule:
  name: { type: text, required: true, description: "name of the schedule" }
  rule: { type: json, required: true, description: "{cron} or {calendar, at}" }
  time_zone: { type: text, required: false, description: "IANA time zone of the rule; UTC when absent" }
  window: { type: json, required: false, description: "{from, to}: local dates between which slots exist, to exclusive" }
  misfire: { type: text, required: false, description: "skip | fire_once | fire_all; fire_once when absent" }
  target: { type: json, required: true, description: "{kind: port | logic | workflow | close_period, …}; values {expr} are L1 expressions over the slot" }
  run_as: { type: text, required: true, description: "DID of the principal a firing runs as" }
  enabled: { type: boolean, required: false, description: "false: the schedule has no firings" }
  paused: { type: boolean, required: false, description: "true: no firing until resumed; the missed slots follow the misfire policy" }
  branch: { type: text, required: false, description: "line the target runs on; the line of the schedule when absent" }
  description: { type: text, required: false, description: "description" }
```

# Model-checking report — PH-0 step 2 (EXIT-0-02)

| Item | Value |
|---|---|
| Date | 2026-09-29 |
| Tool | TLC 2.19 of 08 August 2024 (`tla2tools.jar` release 1.7.4, SHA-256 `936a2620…050e88`) |
| Workstation | 4 vCPU, 15 GB RAM, Java 21, `-XX:+UseParallelGC`, 4 workers |
| Rule | DEC-031: exhaustive where TLC completes; otherwise the largest completing bound plus 1,000,000 simulated behaviours at the stated bound |
| Verdict | **no property violated** in any run below (after the fix of finding F-1) |

## 1. Runs

| Model | Stated bound (VER item) | Exhaustive run | Distinct states | Depth | Time | Simulation at the stated bound | Evidence |
|---|---|---|---|---|---|---|---|
| `commit_cas` | 3 processes × 2 nodes × 3 objects × 4 commits (VER-FORM-0001) | 3 × 2 × 3 × **2 commits** | 279,220 | 21 | 11 s | 1,000,000 behaviours, depth ≤ 60, 508,210,073 states checked, 17 min | `commit_cas.exhaustive.txt`, `commit_cas.simulation.txt` |
| `merge` | 3 branches × 4 commits × 3 objects × 2 ledger keys (VER-FORM-0002) | 3 × **2 commits** × 3 × 2 | 510,037 | 7 | 44 s | 1,000,000 behaviours, depth ≤ 60, 278,194,526 states checked, 1 h 44 min | `merge.exhaustive.txt`, `merge.simulation.txt` |
| `timeline` | 3 objects × 5 operations × 4 commits (VER-FORM-0003) | 3 × 5 × **2 commits** | 19,478,778 | 9 | 11 min | 1,000,000 behaviours, depth ≤ 60, 396,619,754 states checked, 1 h 16 min | `timeline.exhaustive.txt`, `timeline.simulation.txt` |

Bounds that did not complete (stopped, no violation found before stopping; these runs used an
earlier TLC build, 2026.09.25):

| Model | Bound | Reached before stopping |
|---|---|---|
| `commit_cas` | 3 commits | > 151 million distinct states in 50 min, queue still growing |
| `merge` | 3 commits per branch | > 30 million distinct states in 90 min, queue still growing |
| `timeline` | 4 commits (stated bound) | > 61 million distinct states in 1 h 45 min, stopped by memory pressure |

Symmetry reduction is used over interchangeable model values (objects, fields, ledger keys,
nodes and non-serializable processes). Invariants are listed in `../README.md`.

## 2. Findings

| ID | Model | Finding | Resolution |
|---|---|---|---|
| F-1 | `commit_cas` | A node's open commit group formed before another node's commit has a view older than the snapshot of a process that joins it later. Validating that process against the stale view fails its flush with `TXN.HEAD_MOVED` although none of its objects changed, which contradicts STD-TXN-021 ("the branch head moving for unrelated objects MUST NOT cause failure"). Counterexample (depth 8): p1 commits x1 through n1 while p2 waits in a group of n2 formed at head 0; p1 starts again at head 1 and flushes x1 through n2; n2 validates against head 0 and rejects. | DSN-DVM-208 now states that a sequencer must not validate a process against a view older than its snapshot; the process waits for the next group. The model admits a process into a group only then. |
| F-2 | `timeline` | STD-TIME-011 `set_period` depends on an undefined "version lineage". Under the conservative reading used by the model, `set_period` can never split an existing segment (a mutation of the splitting branch of `Remove` is not detectable because that branch is unreachable). | Open question OQ-004. |
| F-3 | `merge` | STD-VER-040 does not define the base of each recursive merge nor conflict handling inside a virtual base. | Open question OQ-005; the model's rule is proposed for the clause. |

## 3. Sensitivity of the properties (mutation checks)

Each model was changed deliberately and re-checked at reduced bounds; the named property
must fail.

| Model | Mutation | Property that failed |
|---|---|---|
| `commit_cas` | install without head compare-and-set | `LinearHistory` |
| `commit_cas` | no read-set validation for serializable processes | `SerializableReads` |
| `commit_cas` | no base validation | `NoLostUpdate` |
| `commit_cas` | every validation fails | `FailuresJustified` |
| `commit_cas` | admission rule of F-1 removed | `FailuresJustified` (at the stated bounds) |
| `merge` | both-sides change taken from the target without conflict | `ConflictsComplete` |
| `merge` | source entries appended without removing those already present | `LedgerWellFormed` |
| `merge` | merge parents `[source, target]` | `MergeParents` |
| `merge` | merge base computed asymmetrically | `Determinism` |
| `merge` | appended entries numbered from 1 | `LedgerWellFormed` |
| `timeline` | impact range of `supersede_from` reduced to its start date | `ImpactComplete` |
| `timeline` | index not updated at one commit | `IndexMatchesLog` |
| `timeline` | `replace_future` without removing later segments | `NoOverlap` |
| `timeline` | segment split after `b` dropped in `Remove` | not detected — unreachable under OQ-004 reading (F-2) |

## 4. Scope limits

- `merge`: no object creation or natural-key conflicts, only the `three_way` field strategy,
  no ledger corrections (`corrects`, `LEDG.CORRECTION_TARGET_MISSING`), no period locks, no
  validation of the merged result (STD-VER-055).
- `timeline`: one level of derivation for the impact set; valid time has three dates.
- `commit_cas`: one branch; retries limited to two attempts per transaction.
- DSN-BPA-004 (model traces converted into vectors) is part of PH-0 steps 3 and 4.

These limits and the bounds reached are for the external reviewer (DEC-030, DEC-031).

## 5. PH-1 step 2 — group commit and ledger sequences (EXIT-1-07, DEC-046)

| Item | Value |
|---|---|
| Date | 2026-09-30 |
| Tool | TLC 2.19 (`tla2tools.jar` release 1.7.4), as in §1 |
| Workstation | 4 vCPU, 15 GB RAM, Java 21, `-XX:+UseParallelGC`, 4 workers |
| Model | `group_commit.tla`, VER-FORM-0004 |
| Verdict | **no property violated** in any run below |

### 5.1 Runs

| Stated bound (DEC-046) | Exhaustive run | Distinct states | Depth | Time | Simulation at the stated bound | Evidence |
|---|---|---|---|---|---|---|
| 3 processes × 2 nodes × 2 objects × 2 ledger keys × batch 3 × 4 commits, 5 transactions, 1 failed storage transaction | 3 × 2 × 2 × 2 × 3 × **2 commits**, 3 transactions | 551,470 | 21 | 27 s | 1,000,000 behaviours, depth ≤ 60, 737,314,895 states checked, 1 h 22 min | `group_commit.exhaustive.txt`, `group_commit.simulation.txt` |

The CI configuration (1 object, 1 ledger key, 3 commits, 4 transactions) completes
exhaustively: 398,687 distinct states, depth 29, 14 s.

Bound that did not complete: 3 commits with 4 transactions, stopped after 34 min with
43,338,581 distinct states and 17,618,872 states still on the queue, no violation found
before stopping.

### 5.2 Findings

None. The model confirms the two-phase flush of W-8 as now stated in DSN-DVM-006. Writing it
made two points of the design explicit (DEC-046): the ledger counter must be transactional
(DSN-DVM-402; a PostgreSQL `SEQUENCE` is not rolled back, see mutation `no_rollback`), and
sequences and balances inside a batch must count the appends accepted earlier in the same
batch (DSN-DVM-402, DSN-DVM-424; mutations `seq_from_storage`, `pre_batch_balance`).

### 5.3 Sensitivity of the properties (mutation checks)

Each mutation is selected by the constant `Mutation` and checked at the CI bounds against
its target property alone; the property must fail.

| Mutation | Meaning | Property that failed |
|---|---|---|
| `no_rollback` | the counter row advances although the storage transaction failed | `GapFree` |
| `seq_from_storage` | sequences allocated from storage only, ignoring earlier appends of the batch | `GapFree`, `PerKeyOrder` |
| `pre_batch_balance` | balance invariant evaluated on the stored balance, ignoring earlier deltas of the batch | `BalanceSafe`, `SerialEquivalent` |
| `no_batch_view` | bases validated against storage only, ignoring earlier writes of the batch | `SerialEquivalent` |
| `appends_cas` | appends take part in compare-and-set on the counter | `NoFalseConflict` |
| `whole_batch_abort` | one failing process aborts every process of its batch | `FailuresJustified` |
| `partial_install` | the last commit of a batch is stored without its object writes | `ProcessAtomic` |

Command (per mutation `M` and property `P`): copy `group_commit.ci.cfg`, set
`Mutation = "M"` and `INVARIANTS P`, and run TLC on it.

### 5.4 Scope limits

- One branch; the branch lock is held from sequencing to the end of the storage transaction,
  as DSN-DVM-006 requires. The lock-free head compare-and-set between nodes is checked by
  `commit_cas` (§1, DSN-DVM-208); leader leases and forwarding are not modelled.
- One balance invariant per key (`balance >= 0`) with deposits and withdrawals of one amount;
  at most one append per key and transaction.
- Child-branch sequences and their reassignment on merge are checked by `merge` (§1,
  DSN-DVM-244).
- The tree is abstracted as a function of the committed state; its incremental update is
  covered by property VER-PROP-0004.

## 6. PH-2 step 2 — approvals and deferred commits (EXIT-2-02, DEC-097)

| Item | Value |
|---|---|
| Date | 2026-12-31 (also §7) |
| Tool | TLC 2.19 (`tla2tools.jar` release 1.7.4), as in §1 |
| Workstation | 4 vCPU, 15 GB RAM, Java 21, `-XX:+UseParallelGC` |
| Model | `approvals.tla`, VER-FORM-0100 |
| Verdict | **no property violated** in any run below |

### 6.1 Runs

| Stated bound (DEC-097) | Exhaustive run | Distinct states | Depth | Time | Simulation at the stated bound | Evidence |
|---|---|---|---|---|---|---|
| 2 approvers × 3 editors × 3 objects × 2 requests, 3 edits, 2 source revisions, 2 duties | 2 × 3 × 3 × **1 request**, all else as stated | 7,050,745 | 16 | 17 min (2 workers) | 1,000,000 behaviours, depth ≤ 60, 40,768,556 states checked, 6 min | `approvals.exhaustive.txt`, `approvals.simulation.txt` |

The exhaustive run covers the bound of VER-FORM-0100, which names no number of requests. The
CI configuration (2 editors, 2 objects, 1 request, 2 edits, 1 revision, 1 duty) completes
with 89,862 distinct states, depth 13, in 10 s.

### 6.2 Findings

| ID | Finding | Resolution |
|---|---|---|
| F-4 | With separation of duties checked at the decision only, as STD-LGS-042 of BPA 1.0-rc8 requires, a2 approves a pending change on x1, then commits a call of an incompatible port that leaves the version of x1 unchanged, and the change is applied on the approval of a2 (6 states, mutation `sod_at_decision_only`). | The commit that applies the change checks every recorded approval again (DSN-DVM-551, DSN-DVM-741); erratum E-1. |
| F-5 | An approval of a change set does not name the preview shown. a2 reads the change set, x1 changes on the target, a2 approves; the approval is recorded for the new preview, which a2 never saw, and the merge accepts it (6 states, mutation `blind_approval`). | An approval names the preview shown and is refused when it is not current (DSN-DVM-221); erratum E-2. |

### 6.3 Sensitivity of the properties (mutation checks)

`sh verify/models/mutate.sh approvals`, at the CI bounds; every property failed as intended.

| Mutation | Meaning | Property that failed |
|---|---|---|
| `blind_approval` | the approval takes the current preview instead of the one shown | `ApprovedAsSeen` |
| `keep_approvals` | a changed preview keeps the approvals of a change set | `NoStaleApproval` |
| `no_revalidation` | the application does not re-validate the request | `NoStaleApproval` |
| `ignore_expiry` | an expired pending change stays pending | `NoExpiredCommit` |
| `no_sod` | no separation of duties | `SoDHolds` |
| `sod_at_decision_only` | separation of duties not checked at application | `SoDHolds` |
| `ignore_delegator` | the delegator is not checked | `SoDHolds` |
| `repeat_approver` | one principal may decide twice | `SoDHolds` |
| `one_is_enough` | one approval applies a change that needs two | `ApprovedBeforeCommit` |
| `split_apply` | the changes and the end of the request are two commits | `AppliedOnce`, `NoEffectBeforeApproval` |
| `any_head_move` | an edit of any object invalidates | `InvalidationJustified` |

### 6.4 Scope limits

- One requirement per request, of 1 or 2 approvals. Roles, sequences, signatures and
  `second_person` are not modelled; the vectors of STD-LGS-041 cover them.
- Changes of the approval rules, or of a delegation, between the request and its application
  are not modelled.
- The maker of a change set is the principal that opened it. Whether other authors of its
  source branch may approve is not stated by STD-LGS-042 and is not checked.
- Every step on a request is one validated commit; concurrent commits are checked by
  `commit_cas` (§1).

## 7. PH-2 step 2 — sagas (EXIT-2-02, DEC-097)

Model `saga.tla`, VER-FORM-0101. Verdict: **no property violated** in any run below.

### 7.1 Runs

| Bound | Distinct states | Depth | Time | Evidence |
|---|---|---|---|---|
| stated (DEC-097): 3 steps × 2 coordinators × 2 crashes × 2 attempts, exhaustive with the temporal properties | 41,066,168 | 44 | 39 min (4 workers) | `saga.exhaustive.txt` |
| CI, takeover: 2 steps × 2 coordinators × 1 crash (`saga.ci.cfg`) | 502,826 | 31 | about 1 min | CI log |
| CI, order of compensations: 3 steps × 1 coordinator × 1 crash (`saga.ci2.cfg`) | 25,356 | 30 | a few seconds | CI log |

The stated bound completes, so DEC-031 asks for no simulation. An earlier run of it was
stopped by a time limit during the last check of the temporal properties and is not used as
evidence. No symmetry reduction is used, because it is unsound for temporal properties.

### 7.2 Findings

| ID | Finding | Resolution |
|---|---|---|
| F-6 | STD-TXN-080 of BPA 1.0-rc8 does not say what decides an attempt whose process has not answered. The coordinator passes the timeout of step 1 and ends the saga `compensated` with nothing to undo; the process of step 1 then commits and is never compensated (9 states, mutation `timeout_without_cancel`). Without a key per attempt, a coordinator that takes over commits a step twice (`no_attempt_key`). | One outcome per attempt, written once in the VAE the step runs in; a timeout records `cancelled` first (DSN-DVM-564, DSN-DVM-565); erratum E-3. |
| F-7 | VER-FORM-0101 and DSN-DVM-566 required every saga to end completed or compensated, which STD-TXN-080 does not promise: a compensation may fail. | `failed` is allowed for the two reasons of STD-TXN-080, checked by `FailedJustified`. |

### 7.3 Sensitivity of the properties (mutation checks)

`sh verify/models/mutate.sh saga`, at the CI bounds; every property failed as intended.

| Mutation | Meaning | Property that failed |
|---|---|---|
| `no_attempt_key` | a step process commits although its attempt has committed | `AtMostOnce` |
| `timeout_without_cancel` | the coordinator goes on after a timeout without recording it | `Accounted`, `EndsClean` |
| `no_state_cas` | saga state written without comparing the version loaded | `Accounted`, `EndIsFinal` |
| `comp_in_order` | compensations run in the order of the steps (needs 3 steps) | `Ordered` |
| `skip_compensation` | a failure ends the saga without compensating | `EndsClean` |
| `give_up_early` | forward recovery fails before its last attempt | `FailedJustified` |
| `no_takeover` | no coordinator resumes after a crash | `Terminates` |

### 7.4 Scope limits

- One saga; compensations have one attempt, as STD-TXN-080 states.
- `Terminates` assumes finitely many crashes and that a coordinator able to act eventually
  acts. It assumes nothing about step processes.
- Escalation instead of compensation after a timeout (DSN-DVM-565) is not modelled.

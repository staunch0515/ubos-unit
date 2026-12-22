---
id: UBS-SYS-DVM-03
title: DVM — Interfaces
status: draft
phase: PH-1
depends_on: [UBS-SYS-DVM-02, UBS-ARC-02]
---

# DVM — Interfaces (IF-DVM-*)

The DVM has three interface groups:

| Group | Range | Direction | Contract |
|---|---|---|---|
| Host API | IF-DVM-001…049, IF-DVM-060…079 | host → DVM | CTR-001 |
| Host services | IF-DVM-050…059 | DVM → host | CTR-002 |
| Storage adapter | IF-DVM-080…099 | DVM → store | CTR-005 |

All host API operations are Rust library APIs in the `ubos-dvm` facade crate. The same
operations are exported through a C ABI (for other hosts) and through `wasm-bindgen`
(browser build). Requests and responses are canonical JSON when they cross a non-Rust
boundary. Every operation returns either its response or a `DAT-Error` (AR-026).

Conventions used below:
- `ctx` is always a `DAT-ExecutionContext` built by the host from authenticated data;
- "snapshot selector" means the selector set of STD-ADDR-002;
- idempotency keys are optional unless stated.

## Host API — lifecycle and processes

### IF-DVM-001 — `open_vae`
- **Kind:** library API
- **Caller → Callee:** NOD → DVM
- **Request:** `{ tenant_id, vae_id, store: StoreHandle, config: DvmConfig }`
- **Response:** `VaeHandle` (holds registries, caches and the branch sequencers of this VAE on this node)
- **Errors:** `NOD.STORAGE_UNAVAILABLE`, `TEN.SUSPENDED`, `INT.VERSION_UNSUPPORTED`
- **Idempotency:** Opening an open VAE returns the existing handle.
- **Authorization:** Host-internal; no principal.
- **Satisfies:** FR-TEN-012, STD-FND-015

### IF-DVM-002 — `create_vae`
- **Kind:** library API
- **Caller → Callee:** NOD → DVM
- **Request:** `{ tenant_id, vae_id, business_time_zone, template?: { vae, release } }`
- **Response:** `{ vae_id, genesis_commit_id, genesis_root }`
- **Errors:** `TXN.ALREADY_EXISTS`, `NOD.STORAGE_UNAVAILABLE`
- **Idempotency:** Keyed by `vae_id`; a repeat returns the same genesis.
- **Authorization:** `vae.create` on the tenant.
- **Satisfies:** FR-TEN-011, FR-TEN-012, STD-CLS-010

### IF-DVM-003 — `begin_process`
- **Kind:** library API
- **Caller → Callee:** NOD, FRG → DVM
- **Request:** `{ ctx: DAT-ExecutionContext, branch, profile, mode: standard | serializable, idempotency_key?, reexecutable: bool }`
- **Response:** `ProcessHandle`
- **Errors:** `LOGIC.CONTEXT_IMMUTABLE`, `IAM.DENIED`, `VER.INVALID_BRANCH_NAME`, `TXN.IDEMPOTENCY_MISMATCH`
- **Idempotency:** With a key, a completed process with the same request hash returns its recorded outcome instead of a handle.
- **Authorization:** `process.begin` on the branch.
- **Satisfies:** FR-TXN-011, FR-TXN-031, STD-TXN-001, STD-CTX-001

### IF-DVM-004 — `invoke_port`
- **Kind:** library API
- **Caller → Callee:** NOD → DVM
- **Request:** `{ process: ProcessHandle, target: uri, port, args }`
- **Response:** `{ result, warnings[], needs_input?: FormRequest }`
- **Errors:** `MODEL.PORT_NOT_IMPLEMENTED`, `RULE.DECISION_DENIED`, `RULE.DECISION_REQUIRES`, `FLOW.GUARD_FAILED`, `LOGIC.*`, `IAM.DENIED`, `IAM.NOT_FOUND`
- **Idempotency:** Through the process idempotency key.
- **Authorization:** `port.invoke:<port>` on the target, then per instruction.
- **Satisfies:** FR-FLOW-022, STD-ISA-050

### IF-DVM-005 — `invoke_batch`
- **Kind:** library API
- **Caller → Callee:** NOD → DVM
- **Request:** `{ ctx, branch, items: [{ target, port, args }], atomic: bool }`
- **Response:** `{ outcomes: [{ index, ok | error }], commit_ids[] }`
- **Errors:** as IF-DVM-004, per item
- **Idempotency:** Per batch key; per-item keys derived as `(batch key, index)`.
- **Authorization:** per item
- **Satisfies:** FR-FLOW-023

### IF-DVM-006 — `stage`
- **Kind:** library API
- **Caller → Callee:** NOD → DVM
- **Request:** `{ process, instruction: commit.* , args }` (direct instruction invocation for generic create, update, end, append, link, transition)
- **Response:** `{ object_id, staged_version_preview }`
- **Errors:** `MODEL.*`, `TIME.*`, `LEDG.*`, `FLOW.STATE_DIRECT_WRITE`, `IAM.DENIED`
- **Idempotency:** Staging is local to the process.
- **Authorization:** per instruction
- **Satisfies:** STD-ISA-010…017

### IF-DVM-007 — `validate`
- **Kind:** library API
- **Caller → Callee:** NOD → DVM
- **Request:** `{ process }`
- **Response:** `{ violations: [DAT-Error detail], warnings[] }`
- **Errors:** none (violations are data)
- **Idempotency:** Pure.
- **Authorization:** none beyond the process.
- **Satisfies:** FR-RULE-035, FR-UX-031

### IF-DVM-008 — `commit`
- **Kind:** library API
- **Caller → Callee:** NOD → DVM
- **Request:** `{ process, reason_code?, message? }`
- **Response:** `{ outcome: committed | deferred | empty, commit_id?, cseq?, pending_change_id?, metering: DAT-MeteringRecord }`
- **Errors:** `TXN.HEAD_MOVED`, `TXN.READ_SET_CHANGED`, `MODEL.*`, `RULE.INVARIANT_VIOLATED`, `LEDG.*`, `VER.CHANGE_SET_REQUIRED`, `NOD.CLOCK_SKEW`, `NOD.STORAGE_UNAVAILABLE`
- **Idempotency:** Via the process idempotency record written in the flush.
- **Authorization:** already checked per instruction; branch write policy re-checked.
- **Satisfies:** FR-TXN-012, FR-TXN-013, STD-TXN-003, STD-TXN-004

### IF-DVM-009 — `abort` and `cancel`
- **Kind:** library API
- **Caller → Callee:** NOD → DVM
- **Request:** `{ process, reason }`
- **Response:** `{ aborted: true, metering }`
- **Errors:** none
- **Idempotency:** Repeat calls are no-ops.
- **Authorization:** caller owns the process or holds `process.cancel`.
- **Satisfies:** STD-CTX-005, NR-PERF-019

## Host API — reads and queries

### IF-DVM-010 — `read`
- **Kind:** library API
- **Caller → Callee:** NOD → DVM
- **Request:** `{ ctx, uri with snapshot selector, expand?: [path], lens?: current | stored }`
- **Response:** `{ object, version_id, provenance, evidence: EvaluationEvidence }`
- **Errors:** `IAM.NOT_FOUND`, `QRY.NOT_FOUND_AT_TIME`, `ADDR.CONFLICTING_SELECTORS`, `MODEL.LENS_REQUIRED`, `PROOF.VALUE_ERASED` (per field), `IAM.KEY_UNAVAILABLE`
- **Idempotency:** Pure for a fixed snapshot.
- **Authorization:** `read` on the object, masking applied.
- **Satisfies:** FR-VER-101, FR-TIME-031, STD-ISA-030, STD-TIME-012

### IF-DVM-011 — `history` and `timeline`
- **Kind:** library API
- **Caller → Callee:** NOD → DVM
- **Request:** `{ ctx, uri, range?, page }`
- **Response:** `{ entries: [{ commit_id, cseq, tx_time, version_id, valid_period, author, reason }], cursor }`
- **Errors:** `IAM.NOT_FOUND`, `INT.CURSOR_EXPIRED`
- **Idempotency:** Pure.
- **Authorization:** `read.history` on the object.
- **Satisfies:** FR-VER-015, FR-TIME-025, STD-ISA-031, STD-ISA-032

### IF-DVM-012 — `query`
- **Kind:** library API
- **Caller → Callee:** NOD → DVM
- **Request:** `{ ctx, query: DAT-Query, snapshot selector, page_size, cursor? }`
- **Response:** `{ rows, cursor?, plan_summary }`
- **Errors:** `QRY.INVALID_QUERY`, `QRY.SCAN_LIMIT`, `INT.CURSOR_EXPIRED`
- **Idempotency:** Pure for a fixed snapshot.
- **Authorization:** residual filter by partial evaluation.
- **Satisfies:** FR-QRY-011, FR-QRY-012, FR-QRY-071, STD-ISA-080

### IF-DVM-013 — `aggregate` and `traverse`
- **Kind:** library API
- **Caller → Callee:** NOD → DVM
- **Request:** `{ ctx, query, group_by?, measures? }` or `{ ctx, start, relation path, depth, limit }`
- **Response:** aggregate rows or traversal nodes and edges
- **Errors:** `QRY.*`, `MODEL.CURRENCY_MISMATCH`
- **Idempotency:** Pure.
- **Authorization:** as IF-DVM-012, per hop for traversals.
- **Satisfies:** FR-QRY-041, FR-MODEL-065, STD-ISA-081, STD-ISA-082

### IF-DVM-014 — `resolve_view`
- **Kind:** library API
- **Caller → Callee:** NOD → DVM
- **Request:** `{ ctx, uri, view_kind: detail | form | list | card, device class, staged_edits? }`
- **Response:** `ViewPayload { view_id, data, field_states, actions, violations }`
- **Errors:** `IAM.NOT_FOUND`
- **Idempotency:** Pure.
- **Authorization:** `read`; field states reflect write permissions.
- **Satisfies:** FR-UX-011, FR-UX-013, STD-CLS-023

### IF-DVM-015 — `available_actions`
- **Kind:** library API
- **Caller → Callee:** NOD → DVM
- **Request:** `{ ctx, uri }`
- **Response:** `{ actions: [{ name, available, reasons[] }] }`
- **Errors:** `IAM.NOT_FOUND`
- **Idempotency:** Pure.
- **Authorization:** `read`.
- **Satisfies:** FR-FLOW-024

### IF-DVM-016 — `explain`
- **Kind:** library API
- **Caller → Callee:** NOD → DVM
- **Request:** `{ ctx, uri, what: cascade | decision | lineage | why_changed, property? }`
- **Response:** `DAT-CascadeExplanation` or lineage graph or causality chain
- **Errors:** `IAM.NOT_FOUND`
- **Idempotency:** Pure.
- **Authorization:** `read.explain`; explanations are masked.
- **Satisfies:** FR-RULE-022, FR-AUD-021, FR-AUD-031, FR-TXN-043, STD-ISA-035

### IF-DVM-017 — `reflect`
- **Kind:** library API
- **Caller → Callee:** NOD, FRG → DVM
- **Request:** `{ ctx, snapshot selector, scope: classes | class | ports | sheets | instructions, format: native | json_schema | openapi | graph }`
- **Response:** reflection document
- **Errors:** `IAM.DENIED`
- **Idempotency:** Pure.
- **Authorization:** `model.read`.
- **Satisfies:** FR-MODEL-101, FR-MODEL-102, FR-MODEL-103, FR-MODEL-104

### IF-DVM-018 — `changes_since`
- **Kind:** library API
- **Caller → Callee:** NOD → DVM
- **Request:** `{ branch, from_cseq, to_cseq }`
- **Response:** `{ changed_objects[], affected_saved_queries[], outbox_range }`
- **Errors:** none
- **Idempotency:** Pure.
- **Authorization:** host-internal (subscription fan-out applies authorization per subscriber).
- **Satisfies:** NR-PERF-015, FR-QRY-051

### IF-DVM-019 — `decide_table` and `check_table`
- **Kind:** library API
- **Caller → Callee:** NOD, FRG → DVM
- **Request:** `decide_table { branch, table, inputs, asof? }` with `table` an object identifier or canonical URI of a `DecisionTable` (or of a class below it); `check_table { table }` with the body of a table (pure, no VAE)
- **Response:** `decide_table`: `{ outputs, rows }` from the version valid at `asof` (default: today), or from the version an attachment in force pins (IF-DVM-048); `check_table`: `{ gaps, overlaps, unchecked, points }`. Inside a process the instruction `run.decision` evaluates a table and the commit lists the versions in `rule_binding.tables`
- **Errors:** `RULE.NO_MATCH`, `RULE.MULTIPLE_MATCH` (both with the input values), `QRY.NOT_FOUND_AT_TIME`, `MODEL.INVALID_VALUE`
- **Idempotency:** Pure.
- **Authorization:** read on the branch; `decide_table` is not yet bound to a permission of its own (finding T-12 of `verify/reports/ph2-5/`).
- **Satisfies:** FR-RULE-041, FR-RULE-042, FR-RULE-043, STD-LGS-040, STD-CONF-005

## Host API — versioning

### IF-DVM-020 — `branch_create`
- **Kind:** library API
- **Caller → Callee:** NOD → DVM
- **Request:** `{ ctx, name, kind, from: snapshot selector, read_through: bool }`
- **Response:** `DAT-BranchRef`
- **Errors:** `VER.INVALID_BRANCH_NAME`, `TXN.ALREADY_EXISTS`, `VER.INHERITANCE_CYCLE`
- **Idempotency:** Keyed by name; repeat with the same source returns the branch.
- **Authorization:** `branch.create` on the source branch.
- **Satisfies:** FR-VER-021, FR-VER-022, FR-VER-027

### IF-DVM-021 — `branch_update`
- **Kind:** library API
- **Caller → Callee:** NOD → DVM
- **Request:** `{ ctx, branch, op: freeze | unfreeze | archive | delete | advance_upstream, upstream_target? }`
- **Response:** `DAT-BranchRef` plus, for `advance_upstream`, an override report
- **Errors:** `IAM.DENIED`, `VER.*`
- **Idempotency:** State-setting operations are idempotent.
- **Authorization:** `branch.admin`.
- **Satisfies:** FR-VER-025, FR-VER-086

### IF-DVM-022 — `diff`
- **Kind:** library API
- **Caller → Callee:** NOD → DVM
- **Request:** `{ ctx, from: selector, to: selector, filter?, semantic: bool, cursor? }`
- **Response:** `{ entries: [DAT-DiffEntry], cursor?, redacted_counts }`
- **Errors:** `INT.CURSOR_EXPIRED`
- **Idempotency:** Pure.
- **Authorization:** `read` per object; masked.
- **Satisfies:** FR-VER-041, FR-VER-042, FR-VER-044, STD-ISA-033

### IF-DVM-023 — `change_set`
- **Kind:** library API
- **Caller → Callee:** NOD → DVM
- **Request:** `{ ctx, op: open | update | submit | approve | reject | comment | withdraw | accept_partial, change_set_id?, args }`
- **Response:** `DAT-ChangeSet` with the current preview hash and summary
- **Errors:** `VER.SELECTION_NOT_CLOSED`, `IAM.DENIED`, `FLOW.TRANSITION_NOT_ALLOWED`
- **Idempotency:** Approvals keyed by `(change set, approver, preview hash)`.
- **Authorization:** per operation (`changeset.approve` subject to SoD).
- **Satisfies:** FR-VER-031…036, STD-VER-020…022

### IF-DVM-024 — `merge_preview`
- **Kind:** library API
- **Caller → Callee:** NOD → DVM
- **Request:** `{ ctx, source, target, resolutions?: [DAT-Resolution] }`
- **Response:** `DAT-MergePreview`
- **Errors:** `IAM.DENIED`
- **Idempotency:** Pure and cached.
- **Authorization:** `read` on both branches.
- **Satisfies:** FR-VER-057, STD-VER-057

### IF-DVM-025 — `merge`
- **Kind:** library API
- **Caller → Callee:** NOD → DVM
- **Request:** `{ ctx, change_set_id | { source, target }, expected_preview_hash, resolutions? }`
- **Response:** `{ merge_commit_id, cseq, ledger_mapping_ref }`
- **Errors:** `VER.MERGE_CONFLICT`, `VER.CHANGE_SET_REQUIRED`, `TXN.HEAD_MOVED`, `IAM.DENIED`
- **Idempotency:** A repeated merge of a merged change set returns the merge commit.
- **Authorization:** `branch.merge` on the target plus valid approvals.
- **Satisfies:** FR-VER-051…056, STD-VER-056

### IF-DVM-026 — `revert`
- **Kind:** library API
- **Caller → Callee:** NOD → DVM
- **Request:** `{ ctx, target: commit | process | change_set, preview: bool }`
- **Response:** preview with dependent processes, or revert commit ID
- **Errors:** `VER.MERGE_CONFLICT`, `LEDG.PERIOD_CLOSED`, `LEDG.ALREADY_REVERSED`
- **Idempotency:** Keyed by target.
- **Authorization:** `revert` on the branch.
- **Satisfies:** FR-VER-071…075

### IF-DVM-027 — `tag` and `release`
- **Kind:** library API
- **Caller → Callee:** NOD → DVM
- **Request:** `{ ctx, name, commit, sign: bool, release?: { notes, compatibility } }`
- **Response:** tag or release object
- **Errors:** `VER.TAG_IMMUTABLE`
- **Idempotency:** Same name and commit returns the existing tag.
- **Authorization:** `tag.create`.
- **Satisfies:** FR-VER-061…064

### IF-DVM-028 — `pending_change`
- **Kind:** library API
- **Caller → Callee:** NOD → DVM
- **Request:** `{ ctx, op: approve | reject | withdraw | read, pending_change_id, expected_preview_hash? }`
- **Response:** `DAT-PendingChange` or commit result
- **Errors:** `IAM.DENIED`, `TXN.HEAD_MOVED`
- **Idempotency:** Keyed by `(pending change, approver, preview hash)`.
- **Authorization:** per approval spec.
- **Satisfies:** STD-TXN-060, FR-FLOW-042

## Host API — time, ledger and operations

### IF-DVM-030 — `due_effective`
- **Kind:** library API
- **Caller → Callee:** NOD → DVM
- **Request:** `{ branch, from, to }`
- **Response:** `{ segments: [{ object_id, version_id, valid_from }] }`
- **Errors:** none
- **Idempotency:** Pure.
- **Authorization:** host-internal.
- **Satisfies:** FR-TIME-051, FR-TIME-052

### IF-DVM-031 — `impact` and `restate`
- **Kind:** library API
- **Caller → Callee:** NOD → DVM
- **Request:** `{ ctx, change: commit | pending change, mode: compute | restate }`
- **Response:** impact set, or `{ correction_branch, proposals }`
- **Errors:** `IAM.DENIED`
- **Idempotency:** `restate` keyed by the change.
- **Authorization:** `impact.read`, `restate.run`.
- **Satisfies:** FR-TIME-042, FR-TIME-043, FR-TIME-045

### IF-DVM-032 — `balance`
- **Kind:** library API
- **Caller → Callee:** NOD → DVM
- **Request:** `{ ctx, projection, key, asof, snapshot selector }`
- **Response:** `{ balances: [{ currency, amount }], evidence }`
- **Errors:** `IAM.NOT_FOUND`
- **Idempotency:** Pure.
- **Authorization:** `read` on the ledger key.
- **Satisfies:** FR-LEDG-031, FR-LEDG-032

### IF-DVM-033 — `outbox_claim` and `outbox_ack`
- **Kind:** library API
- **Caller → Callee:** NOD → DVM
- **Request:** `{ n, lease_ms }` / `{ ids[] }`
- **Response:** `{ rows: [{ id, branch, cseq, index, kind, payload, attempts }] }` / `{ acked }`
- **Errors:** `NOD.STORAGE_UNAVAILABLE`
- **Idempotency:** Ack is idempotent; claims expire.
- **Authorization:** host-internal.
- **Satisfies:** FR-TXN-051, FR-TXN-052
- **Phase note:** PH-2 steps 6b and 6e (DEC-105): `kind` also takes `connector.call` and `connector.compensation`; a row released by a replayed delivery carries `replay: true`. Reading released effects without claiming them is IF-DVM-062.

### IF-DVM-034 — `timers_claim`
- **Kind:** library API
- **Caller → Callee:** NOD → DVM
- **Request:** `{ now, n, lease_ms }`
- **Response:** `{ timers: [{ id, due_at, target, step }] }`
- **Errors:** `NOD.STORAGE_UNAVAILABLE`
- **Idempotency:** Firing is idempotent per `(instance, step, attempt)`.
- **Authorization:** host-internal.
- **Satisfies:** FR-FLOW-063
- **Phase note:** PH-2 step 6d (DEC-105): realised as the kernel operation `timers_claim {limit? (or n), lease_ms?, holder?}` at the engine's clock, which the host sets; a claimed timer is `{id, branch, target, step, due_at, token, holder, lease_until}`, where `token` fences an earlier holder. Beside it: `timer_fire {branch, target, step, token?}` applies one timer and `timers_run` claims and applies.

### IF-DVM-035 — `replay`
- **Kind:** library API
- **Caller → Callee:** NOD, FRG → DVM
- **Request:** `{ ctx, journal_ref | process_id, substitutions?: { sheets?, assets? }, debug: bool }`
- **Response:** `{ reproduced: bool, outcome_hash, divergence?, trace? }`
- **Errors:** `LOGIC.REPLAY_INPUT_MISSING`
- **Idempotency:** Pure.
- **Authorization:** `replay.run`.
- **Satisfies:** FR-LOGIC-073, FR-RULE-071
- **Phase note:** PH-2 step 6e (DEC-105): realised as the kernel operation `process_replay {process_id, debug?}` over the journal replay of STD-CTX-012 (the adapter operation `replay`), with `{reproduced, outcome_hash, divergence?, trace?}`; `outcome_hash` is the content ID of the journaled outputs and `trace` lists `{seq, instruction, args_hash, result_hash}` of the journaled instructions up to the first divergence. Substitutions are the simulation of IF-DVM-036 (PH-2 step 5c); the permission `replay.run` is checked by the host. Beside it, for CAP-EVT-07 (FR-EVT-071…073), which BPA 1.0-rc10 does not cover: `released_events` reads the effects a range of commits released, a process whose trigger has `replay: true` makes no connector call unless the trigger has `allow_effects: true`, and `backfill_projection`, `backfill_status` and `projection_build` build the rows of a projection in chunks beside live writes.

### IF-DVM-036 — `simulate`
- **Kind:** library API
- **Caller → Callee:** NOD, STU, FRG → DVM
- **Request:** `{ ctx, source, target?, from?, to?, select?: { port }, budget: { processes, units? }, run_id, change_set?, candidates?, process? }` (STD-LGS-044, since PH-2 step 5c, DEC-103): `source` is the branch with the candidate rules, `target` the branch whose recorded port calls of the window `from <= day < to` are re-run; `candidates` names further classes written to the sandbox branches with the rules (logic)
- **Response:** `{ run_id, process_id, source, target, window, budget, coverage: { processes, selected, complete }, results: [{ process_id, date, actual, simulated, changed, branch, rerun }], changed, change_set? }`; the run is stored as a `SimulationRun` object on the target and linked from the change set named
- **Errors:** `MODEL.DECLARATION_INCOMPLETE`, `MODEL.INVALID_VALUE`, `IAM.NOT_FOUND`, `TXN.ALREADY_EXISTS` (a run identifier used before); a budget that ends first is not an error (`coverage.complete` is false)
- **Idempotency:** A run is stored once under its `run_id`; a second run needs a new identifier.
- **Authorization:** `simulate.run`.
- **Satisfies:** FR-RULE-071…073, FR-DEV-041, FR-DEV-042, STD-LGS-044

### IF-DVM-037 — `verify`
- **Kind:** library API
- **Caller → Callee:** NOD, FRG → DVM
- **Request:** `{ what: indexes | projections | sequences | signatures | roots, branch, range }`
- **Response:** verification report
- **Errors:** none (findings are data)
- **Idempotency:** Pure.
- **Authorization:** host-internal or `ops.verify`.
- **Satisfies:** NR-DUR-005, FR-ANL-022, FR-LEDG-043

### IF-DVM-038 — `rebuild`
- **Kind:** library API
- **Caller → Callee:** NOD → DVM
- **Request:** `{ what: index | projection, name, branch }`
- **Response:** for a projection `{ projection, branches: { <branch>: { watermark } } }` (STD-KIND-033, since BPA 1.0-rc9, DEC-101): the rows and checkpoints of each branch are replaced in one step; for an index `{ rows, duration, swapped: bool }`
- **Errors:** `NOD.STORAGE_UNAVAILABLE`
- **Idempotency:** Safe to repeat.
- **Authorization:** `ops.rebuild`.
- **Satisfies:** FR-ANL-021, FR-ANL-023

### IF-DVM-039 — `simulation_diff` and `rule_impact`
- **Kind:** library API
- **Caller → Callee:** NOD, STU, FRG → DVM
- **Request:** `simulation_diff { branch?, run_id, process_id? }`; `rule_impact { source, target?, budget?: { objects } }`
- **Response:** `simulation_diff`: `{ run_id, processes: [{ process_id, rerun, branch, actual, simulated, objects: [{ object_id, class, actual, simulated }], entries? }] }` for the calls of a stored run whose outcome or writes differ; `rule_impact`: `{ source, target, rules, counts: { <class>: n }, total, evaluated, skipped, complete }`, the current objects whose effective declarations differ under the rules of the source
- **Errors:** `IAM.NOT_FOUND`
- **Idempotency:** Pure.
- **Authorization:** `simulate.run`.
- **Satisfies:** FR-RULE-071, FR-RULE-074, FR-DEV-041

## Host API — proofs, export, import and sync

### IF-DVM-040 — `prove`
- **Kind:** library API
- **Caller → Callee:** NOD → DVM
- **Request:** `{ ctx, kind: inclusion | non_inclusion | consistency | tenant, commit, key? | other_commit? }`
- **Response:** `DAT-InclusionProof` or consistency proof
- **Errors:** `IAM.NOT_FOUND`
- **Idempotency:** Pure.
- **Authorization:** `proof.read`.
- **Satisfies:** FR-PROOF-032, FR-PROOF-033, FR-PROOF-034

### IF-DVM-041 — `evidence_pack`
- **Kind:** library API
- **Caller → Callee:** NOD → DVM
- **Request:** `{ ctx, scope: query + selector, include: { journals, receipts }, redact: [classification] }`
- **Response:** streamed archive plus `DAT-EvidenceManifest`
- **Errors:** `IAM.DENIED`
- **Idempotency:** Reproducible output (DSN-DVM-941).
- **Authorization:** `evidence.export`, logged.
- **Satisfies:** FR-PROOF-051…054

### IF-DVM-042 — `seal`
- **Kind:** library API
- **Caller → Callee:** NOD → DVM
- **Request:** `{ ctx, document_hash, source: selector, view_id }`
- **Response:** `DAT-Seal`
- **Errors:** `IAM.DENIED`
- **Idempotency:** Keyed by `(document hash, source)`.
- **Authorization:** `seal.create`.
- **Satisfies:** STD-PROOF-055

### IF-DVM-043 — `export`
- **Kind:** library API
- **Caller → Callee:** NOD → DVM
- **Request:** `{ ctx, scope: vae | branch | range, format: portable_archive }`
- **Response:** streamed archive
- **Errors:** `IAM.DENIED`
- **Idempotency:** Reproducible for a fixed selector.
- **Authorization:** `vae.export`, logged.
- **Satisfies:** NR-PORT-003, STD-PROOF-070

### IF-DVM-044 — `import`
- **Kind:** library API
- **Caller → Callee:** NOD → DVM
- **Request:** `{ ctx, archive stream, target: new vae | branch }`
- **Response:** `{ commits, roots_verified: true }`
- **Errors:** `SYNC.INTEGRITY_FAILURE`, `PROOF.SIGNATURE_INVALID`
- **Idempotency:** Content-addressed; re-import is a no-op.
- **Authorization:** `vae.import`.
- **Satisfies:** NR-PORT-003, FR-MIG-013

### IF-DVM-045 — `sync_session`
- **Kind:** library API
- **Caller → Callee:** NOD → DVM
- **Request:** `{ ctx, scope: DAT-SyncScope, peer_heads, have/want messages }`
- **Response:** have/want answers, packs, integration results, rejection records
- **Errors:** `SYNC.INTEGRITY_FAILURE`, `SYNC.UPSTREAM_UNAVAILABLE`, `IAM.DENIED`
- **Idempotency:** Resumable; packs are content-addressed.
- **Authorization:** scope authorization per STD-SYNC-001.
- **Satisfies:** FR-SYNC-011…014, STD-SYNC-001…005

### IF-DVM-046 — `erase_subject`
- **Kind:** library API
- **Caller → Callee:** NOD → DVM
- **Request:** `{ ctx, subject_id, reason, request_ref }`
- **Response:** `{ erased_fields_count, certificate }`
- **Errors:** `AUD.LEGAL_HOLD_ACTIVE`, `IAM.DENIED`
- **Idempotency:** Repeat returns the same certificate.
- **Authorization:** `privacy.erase`, requires approval.
- **Satisfies:** FR-PROOF-073, FR-PROOF-075, NR-PRIV-001

### IF-DVM-047 — `authorize` and access analysis
- **Kind:** library API
- **Caller → Callee:** NOD → DVM
- **Request:** `{ ctx, action, resource }` or `{ who_can | what_can, … }`
- **Response:** decision with reasons, or principal and action lists
- **Errors:** none
- **Idempotency:** Pure.
- **Authorization:** `access.analyse` for analysis queries.
- **Satisfies:** FR-IAM-081, AR-024

## Host API — rule operations

### IF-DVM-048 — `attach_rule`, `detach_rule`, `attachments` and `rule_scope`
- **Kind:** library API
- **Caller → Callee:** NOD, STU → DVM
- **Request:** `attach_rule { branch?, rule, scope?: { vaes?, branch_kinds?, classes? }, from?, to?, version?, priority?, description?, change_set? }`; `detach_rule { branch?, attachment, at? }`; `attachments { branch?, rule?, asof?, history?, snapshot selector }`; `rule_scope { branch?, rule, asof?, class?, vae?, branch_kind?, snapshot selector }`. `rule` names a governance sheet or a decision table; the period `[from, to)` is in dates
- **Response:** `attach_rule`: `{ attachment, version, rule, valid_from, valid_to, cseq, commit_id }`; `detach_rule`: `{ attachment, rule, valid_to, cseq, commit_id }`; `attachments`: `{ asof, attachments: [{ attachment, version, rule, scope, rule_version, priority, valid_from, valid_to, in_force }] }`; `rule_scope`: `{ rule, rule_class, asof, rule_version, own_scope, attached, attachments, applies }`
- **Errors:** `MODEL.INVALID_VALUE`, `MODEL.REFERENCE_INVALID`, `IAM.NOT_FOUND`, `VER.CHANGE_SET_REQUIRED` (an attachment is a `ConfigAsset` and reaches a protected branch through a change set)
- **Idempotency:** The two writes are one commit each and take an idempotency key like a commit; the two reads are pure.
- **Authorization:** the write policy of `ConfigAsset` for the writes; read on the branch for the reads.
- **Satisfies:** FR-RULE-061, FR-RULE-062, FR-RULE-063

### IF-DVM-049 — `rule_test_define` and `rule_tests`
- **Kind:** library API
- **Caller → Callee:** NOD, STU, FRG → DVM
- **Request:** `rule_test_define { branch?, name, kind: declarations | decision | validation | table | call, rules, given, expect, description?, object_id?, change_set? }`; `rule_tests { branch } | { source, target?, resolutions? }` with `tests?`, `rules?`, `run_id?`
- **Response:** `rule_test_define`: `{ test, version, rules, cseq, commit_id }`; `rule_tests`: `{ run_id, process_id, branch, tests: [{ test, name, kind, rules, passed, expected, actual?, error? }], passed, failed, coverage: { sheets, tables, attachments, validations, summary } }`. A merge (IF-DVM-025) into a protected branch that changes a rule object runs the tests of the merged state first
- **Errors:** `MODEL.DECLARATION_INCOMPLETE`, `MODEL.INVALID_VALUE`, `MODEL.REFERENCE_INVALID`, `IAM.NOT_FOUND`; `RULE.TESTS_FAILED` from the merge, listing the failed tests
- **Idempotency:** `rule_test_define` is one commit; `rule_tests` writes only sandbox branches and its run process.
- **Authorization:** the write policy of `ConfigAsset` for the definition; `simulate.run` for a run.
- **Satisfies:** FR-RULE-081, FR-RULE-082, FR-RULE-083

## Host services (implemented by each host)

### IF-DVM-050 — `clock.now`
- **Kind:** library API
- **Caller → Callee:** DVM → NOD
- **Request:** `{}`
- **Response:** `{ instant, source, uncertainty_ms }`
- **Errors:** `NOD.CLOCK_SKEW`
- **Idempotency:** Not idempotent; journaled.
- **Authorization:** —
- **Satisfies:** STD-TIME-001, STD-CTX-010

### IF-DVM-051 — `entropy.fill`
- **Kind:** library API
- **Caller → Callee:** DVM → NOD
- **Request:** `{ bytes }`
- **Response:** random bytes from the OS CSPRNG
- **Errors:** —
- **Idempotency:** Not idempotent; journaled.
- **Authorization:** —
- **Satisfies:** STD-CTX-010

### IF-DVM-052 — `blob.put` and `blob.get`
- **Kind:** library API
- **Caller → Callee:** DVM → NOD
- **Request:** `{ tenant, content_id, bytes }` / `{ tenant, content_id, range? }`
- **Response:** `{ durable: true }` / bytes
- **Errors:** `NOD.BLOB_UNAVAILABLE`, `NOD.STORAGE_UNAVAILABLE`
- **Idempotency:** Content-addressed.
- **Authorization:** tenant-scoped credentials held by the host.
- **Satisfies:** CTR-006, STD-OBJ-008

### IF-DVM-053 — `connector.call`
- **Kind:** library API
- **Caller → Callee:** DVM → NOD
- **Request:** `{ connector_version_id, operation, request, secret_handle, timeout }`
- **Response:** `{ status, response, duration }`
- **Errors:** `LOGIC.CONNECTOR_ERROR`, `LOGIC.CONNECTOR_UNAVAILABLE`
- **Idempotency:** Per connector declaration; request carries an idempotency header when supported.
- **Authorization:** checked by the DVM before the call.
- **Satisfies:** FR-LOGIC-101…105

### IF-DVM-054 — `model.ask`
- **Kind:** library API
- **Caller → Callee:** DVM → NOD (model gateway, AGT)
- **Request:** `{ purpose, model_class, prompt parts with classifications, output schema, budget }`
- **Response:** `{ output, provider, model, tokens, cost }`
- **Errors:** `AI.PROVIDER_UNAVAILABLE`, `AI.BUDGET_EXHAUSTED`
- **Idempotency:** Not idempotent; journaled.
- **Authorization:** classification checked by the DVM.
- **Satisfies:** FR-AI-011, FR-AI-091

### IF-DVM-055 — `keys`
- **Kind:** library API
- **Caller → Callee:** DVM → NOD (key service)
- **Request:** `sign(key_ref, bytes)`, `wrap/unwrap(subject key)`, `destroy(subject key)`, `hmac(key_ref, bytes)`
- **Response:** signature, key material handle, confirmation, token
- **Errors:** `IAM.KEY_UNAVAILABLE`
- **Idempotency:** `destroy` is idempotent.
- **Authorization:** host-internal.
- **Satisfies:** STD-PROOF-010, FR-IAM-092, FR-PROOF-073

### IF-DVM-056 — `index.text` and `index.vector`
- **Kind:** library API
- **Caller → Callee:** DVM → NOD, BRG
- **Request:** `{ tenant, class, query, residual filter, limit }`
- **Response:** candidate hits with object IDs and scores
- **Errors:** `QRY.CLASSIFICATION_NOT_EMBEDDABLE`
- **Idempotency:** Pure.
- **Authorization:** hits re-checked by the DVM.
- **Satisfies:** FR-QRY-021, FR-QRY-031

### IF-DVM-057 — `telemetry.emit`
- **Kind:** library API
- **Caller → Callee:** DVM → NOD
- **Request:** spans, metrics and log records (no field values)
- **Response:** —
- **Errors:** — (best effort)
- **Idempotency:** —
- **Authorization:** —
- **Satisfies:** NR-OBS-001, NR-SEC-009

### IF-DVM-058 — `audit.emit`
- **Kind:** library API
- **Caller → Callee:** DVM → NOD
- **Request:** decision logs, read logs, export logs
- **Response:** `{ accepted }`
- **Errors:** `NOD.STORAGE_UNAVAILABLE` (the DVM fails the operation when audit is mandatory)
- **Idempotency:** Records carry IDs.
- **Authorization:** —
- **Satisfies:** FR-AUD-012, FR-AUD-051, FR-AUD-052

## Host API — durable work

Additions of PH-2 step 6 (DEC-105). The range IF-DVM-001…049 is used up, so the host API
continues at IF-DVM-060.

### IF-DVM-060 — `run_saga`, `sagas`, `saga` and `saga_resolve`
- **Kind:** library API
- **Caller → Callee:** NOD → DVM
- **Request:** `run_saga { branch?, saga, process? }`; `sagas { branch?, status?, step?, stuck?, older_than? }`; `saga { branch?, saga }`; `saga_resolve { branch?, saga, action: retry | skip | cancel, reason, principal? }`
- **Response:** `run_saga`: `{ saga_id, status, completed, compensated, error?, outcomes, commits }` (STD-TXN-080, -081); `sagas`: a list of `{ saga_id, slug, name, status, completed, compensated, current?, error?, attempts, since, age_ms, stuck }`; `saga`: the state of one saga with its outcome records (`DAT-SagaOutcome`, each with the process that recorded it); `saga_resolve`: the saga after the recorded transition
- **Errors:** `IAM.NOT_FOUND`, `MODEL.INVALID_VALUE`, `MODEL.DECLARATION_INCOMPLETE`, `FLOW.TRANSITION_NOT_ALLOWED` (a resolution of a saga that did not fail or escalate), `FLOW.STEP_TIMED_OUT` (in the error of a step), `FLOW.STATE_DIRECT_WRITE` (a commit that writes the execution state of a saga)
- **Idempotency:** `run_saga` resumes: a step whose process recorded an outcome under `(branch, saga, step, attempt, phase)` is not run again, and every transition is a commit on the head of the saga, so concurrent calls make each transition once. `saga_resolve` is one commit on that head.
- **Authorization:** `execute` on the ports of the steps for the principal of the saga; `saga.resolve` for a resolution, checked by the host.
- **Satisfies:** FR-TXN-061, FR-TXN-062, FR-TXN-063, FR-TXN-064

### IF-DVM-061 — Workflow operations
- **Kind:** library API
- **Caller → Callee:** NOD → DVM
- **Request:** `start_workflow { branch?, definition, instance_id, variables?, process? }`; `deliver_event { branch?, event_id, event_type, key, payload? }`; `complete_task { branch?, instance, step, visit?, principal, data? }`; `migrate_workflow { branch?, instance, version?, step_map }`; `workflow { branch?, instance }`; `recompute_workflow_due {}`; `sweep_workflow_events { before, buffered? }`
- **Response:** the view of the instance `{ instance_id, status, definition_version, variables, waiting, error? }` for the first five (for `deliver_event` with what the event did: delivered to a step, buffered, or the first result of a repeated identifier); the timers moved for `recompute_workflow_due`; `{ removed }` for the sweep
- **Errors:** `IAM.NOT_FOUND`, `IAM.DENIED`, `MODEL.INVALID_VALUE`, `MODEL.DECLARATION_INCOMPLETE`, `MODEL.CONSTRAINT_VIOLATED`, `MODEL.MIGRATION_REQUIRED` (an active step without a mapping), `FLOW.TRANSITION_NOT_ALLOWED`, `TXN.ALREADY_EXISTS` (an instance identifier in use), `TXN.IDEMPOTENCY_MISMATCH` (an event identifier repeated with another event), `LOGIC.LIMIT_EXCEEDED`
- **Idempotency:** a start is repeatable under its `instance_id`; an event under its `event_id`; a completion per `(instance, step, visit)`. Every step of an instance is one commit on the version read.
- **Authorization:** `workflow.start`, `event.deliver` and `task.complete` when the request arrives as a `mutate` kind of UBTP (STD-PROTO-014); eligibility for the task of a human-task step (DSN-DVM-743); the migration and the two maintenance operations are host-internal.
- **Satisfies:** FR-FLOW-061, FR-FLOW-062, FR-FLOW-063, FR-FLOW-064

### IF-DVM-062 — `released_events`
- **Kind:** library API
- **Caller → Callee:** NOD → DVM
- **Request:** `{ branch?, from_cseq?, to_cseq?, from?, to?, types?, object_id?, after?, limit? }`
- **Response:** `{ events, next? }`: the effects the commits of the range released, acknowledged or not, in release order, with a cursor for the next page
- **Errors:** `IAM.NOT_FOUND`, `MODEL.INVALID_VALUE`
- **Idempotency:** Pure.
- **Authorization:** host-internal.
- **Satisfies:** FR-EVT-071

### IF-DVM-063 — `backfill_projection`, `backfill_status` and `projection_build`
- **Kind:** library API
- **Caller → Callee:** NOD → DVM
- **Request:** `backfill_projection { name, branch?, chunk?, steps?, restart? }`; `backfill_status { name? }`; `projection_build { mode?: at_once | deferred }`
- **Response:** `backfill_projection`: `{ projection, done, branches }` with the cursor and the state of every branch; `backfill_status`: `{ backfills }`; `projection_build`: `{ mode }`
- **Errors:** `IAM.NOT_FOUND`, `MODEL.INVALID_VALUE`; a read of a `sync` projection that is still pending on a branch fails with `ANL.PROJECTION_STALE` unless it asks for a scan (IF-DVM-032)
- **Idempotency:** a chunk writes the rows that are a function of the ledger entries of its commits, so a repeated or overlapping chunk leaves the same rows; the progress is durable and the switch to live maintenance is one step of the store with the last chunk.
- **Authorization:** host-internal (an operator action on the node, IF-NOD-065).
- **Satisfies:** FR-EVT-072

### IF-DVM-064 — Connector calls of a process
- **Kind:** library API
- **Caller → Callee:** NOD → DVM
- **Request:** `connector_calls { process_id }`; `sweep_connector_calls { limit? }`; `deliver_connector_effect { effect_id }`; `egress_allow { hosts }`; `exchanges {}`
- **Response:** `connector_calls`: the record of the calls a process made before its commit, with its state (`open`, `committing`, `settled`, `compensated`) and the compensations made (DSN-DVM-536); `sweep_connector_calls`: `{ settled, compensated }`; `deliver_connector_effect`: `{ effect_id, outcome, response? }`; `egress_allow`: `{ hosts }`; `exchanges`: `{ exchanges }`, redacted
- **Errors:** `IAM.NOT_FOUND`, `MODEL.INVALID_VALUE`, `LOGIC.CONNECTOR_ERROR`, `LOGIC.CONNECTOR_UNAVAILABLE`, `LOGIC.EGRESS_NOT_ALLOWED`
- **Idempotency:** the sweep and the compensations are compare-and-set on the revision of the record, so the calls of a process are compensated once whatever the number of nodes; a compensation carries the key `comp:<process>:<seq>` and a delivery the effect identifier.
- **Authorization:** host-internal.
- **Satisfies:** FR-TXN-053

### IF-DVM-065 — Class changes and lenses
- **Kind:** library API
- **Caller → Callee:** NOD → DVM
- **Request:** `change_class { class, lens?, branch?, dry_run? }` — `class` is the new declaration with `schema_version` raised by one, `lens` a `Lens` object of the branch (identifier or canonical URI), `branch` the branch whose current versions the change is classified on (default `main`); `classify_change { from, to, stored?, lens? }`; `apply_lens { lens, from, to, body, direction? }`; `check_lens { lens, from, to, stored? }`; `schema_steps { class? }`; `read { …, schema_version? }` and the changes of `commit` with `schema_version` (STD-CLS-061)
- **Response:** `change_class`: `{ class, from, to, classification, changes, totality? }` (STD-CLS-050), with `effective` and `error?` added for a `dry_run`, which changes nothing; `classify_change`: `{ classification, changes, totality? }` over the own fields of two declarations; `apply_lens`: `{ body }`; `check_lens`: the totality report `{ total, generated, stored, failures, ungenerated? }` (STD-CLS-062); `schema_steps`: `{ steps }`, each `{ class, schema_version, classification, lens, one_way }`; a `read` gives the body in the current schema version of the class, or in the one asked for, with `schema_version` when it differs from the stored one or was asked for
- **Errors:** `MODEL.REFERENCE_INVALID` (a class that is not declared), `MODEL.INVALID_VALUE` (a schema version that is not the current one plus one, a lens of another class or version, a schema version outside the history of the class, a malformed lens), `MODEL.DECLARATION_INCOMPLETE`, `MODEL.LENS_REQUIRED` (a lens-required change without a lens, with its items; a read or a write backward through a one-way lens), `MODEL.MIGRATION_REQUIRED` (a breaking change, with the result as details), `LOGIC.NOT_AVAILABLE` (an L2 residual function), `IAM.NOT_FOUND` (the branch or the lens)
- **Idempotency:** a class change is one step of the class: repeated with the same declaration it fails with `MODEL.INVALID_VALUE`, because the schema version it states is no longer the current one plus one. The step is stored before the declaration, and a step above the schema version of its class is not read, so a change that stopped half-way left nothing in force. The other operations change nothing.
- **Authorization:** host-internal: the host admits a class change through the Buk lifecycle or a change set of the model (DSN-DVM-123, -124); the pure operations need none.
- **Satisfies:** FR-MODEL-081, FR-MODEL-082, FR-MODEL-083, FR-MODEL-084, FR-MODEL-085, FR-MODEL-086

### IF-DVM-066 — Buk manifest and archive
- **Kind:** library API
- **Phase note:** Addition of PH-2 step 7c (DEC-107, DEC-108). The pure part of STD-PKG-001…003 of BPA 1.0-rc11 (`crates/ubos-dvm/src/buk.rs`); Forge calls the same functions for `pack`, `sign` and `verify` (step 7d).
- **Caller → Callee:** FRG, NOD → DVM
- **Request:** `buk_manifest { manifest }`; `buk_pack { manifest, items }` with items `{ path, kind, content }` of the kinds `class`, `object`, `seed`, `migration`, `scenario`; `buk_sign { archive, seed, key_id }`; `buk_check { archive, publishers?, at? }`
- **Response:** `buk_manifest`: the manifest in canonical form (`DAT-PkgManifest`); `buk_pack`: the unsigned archive `{ format: "ubos.buk.v1", manifest, items, content, root, signatures: [] }` (`DAT-PkgArchive`), the index ordered by path, the root the content identifier of `{ buk: { format, manifest, items } }` under `ubos.chunk.v1`; `buk_sign`: the archive with the publisher's signature over the root (`DAT-Signature`, role `signer`), one per key, ordered by `key_id`; `buk_check`: `{ root, name, version, publisher, items }` and, with DID documents, `signed_by`
- **Errors:** `PKG.MANIFEST_INVALID` (with `member`), `PKG.ARCHIVE_INVALID` (with `path`), `PKG.NAMESPACE_VIOLATION`, `PKG.SIGNATURE_INVALID` (reason `unsigned`, `unknown publisher` or `invalid signature`), `MODEL.INVALID_VALUE`
- **Idempotency:** pure: the same inputs give the same archive, root and signature.
- **Authorization:** none; the seed of `buk_sign` is the caller's.
- **Satisfies:** FR-PKG-011, FR-PKG-012, FR-PKG-013

### IF-DVM-067 — Version ranges and dependency resolution
- **Kind:** library API
- **Phase note:** Addition of PH-2 step 7c (DEC-107, DEC-108). STD-PKG-010…012 (`crates/ubos-dvm/src/buk.rs`).
- **Caller → Callee:** FRG, NOD → DVM
- **Request:** `buk_range { range, versions }`; `buk_resolve { requirements, available, installed?, abi? }` with requirements `{ name, range }`, available `{ manifest, root }` and installed `{ name, version }`
- **Response:** `buk_range`: `{ selected, matching }`, the admitted versions in descending precedence; `buk_resolve`: the lock `{ abi, packages, lock_id }` (`DAT-PkgLock`), packages ordered by name with their archive root and selected dependencies
- **Errors:** `PKG.RESOLUTION_FAILED` with every conflict (`DAT-PkgConflict`: `missing`, `version`, `abi`, `namespace`, `cycle`, and `downgrade` at staging), ordered by kind and then by Buk or namespace; `MODEL.INVALID_VALUE` (a version or a range), `MODEL.DECLARATION_INCOMPLETE`, `PKG.MANIFEST_INVALID`
- **Idempotency:** pure and deterministic: names are chosen in order, the installed version first and then the highest.
- **Authorization:** none.
- **Satisfies:** FR-PKG-021, FR-PKG-022, FR-PKG-023

### IF-DVM-068 — Installed Buks of a branch
- **Kind:** library API
- **Phase note:** Addition of PH-2 step 7c (DEC-107, DEC-108). STD-PKG-004, -020, -023 (`crates/ubos-dvm/src/packages.rs`). The installation record is an object of the genesis class `BukInstallation`; its identifier is derived from the name of the Buk (`buk::record_id`) and its slug is `buk-` and the name with dots as `-`.
- **Caller → Callee:** NOD, FRG → DVM
- **Request:** `buk_trust { did, role? }` with the role `publisher` (default) or `verifier`; `buks { branch?, time?, commit?, tag? }`; `buk_info { branch?, buk }`; `buk_origin { branch?, object_id | class }`
- **Response:** `buk_trust`: `{ did, role, keys }`; `buks`: `{ buks }`, each record with `name, version, publisher, archive_root, status, namespaces, dependencies, classes, configuration, genesis, verification, history, staged, lock, uri` and `configuration_missing` when required entries have no value; `buk_info`: one record with its `items`; `buk_origin`: `{ buk, version, path, kind, status, uri }`
- **Errors:** `IAM.NOT_FOUND` (no such Buk on the branch; nothing supplies the object or class), `MODEL.INVALID_VALUE`; a commit that writes an installation record outside the package operations fails with `IAM.DENIED`; a commit or a call on a class of a Buk whose record on the branch is absent, staged or removed fails with `PKG.NOT_INSTALLED { buk, status, class }`
- **Idempotency:** reads are pure; `buk_trust` replaces the document of the DID.
- **Authorization:** host-internal; the host decides who may trust a publisher.
- **Satisfies:** FR-PKG-014, FR-PKG-031

### IF-DVM-069 — Staging, merge and revert of a Buk
- **Kind:** library API
- **Phase note:** Addition of PH-2 step 7c (DEC-107, DEC-108). STD-PKG-020…022, -030, -031, -040 (`crates/ubos-dvm/src/packages.rs`).
- **Caller → Callee:** NOD, FRG → DVM
- **Request:** `buk_install { archive, with?, target?, change_set, principal?, grants?, verifications?, loader? }`; `buk_remove { buk, target?, change_set, principal?, grants?, loader? }`; then `change_set { action: submit | approve | merge, id }` and `revert { change_set }`
- **Response:** `{ buk, version, action, loader, change_set, plan, lock? }`: the action is `install`, `upgrade` or `remove`, the plan is `DAT-PkgPlan` (counts by category, the objects added, changed and ended, capabilities, packages, class changes with their lens, `reversible`, `read_only` for a removal). Staging checks the archive, the signature, the dependencies and, on `main` and `release`, the verification record; it applies the installation and runs the scenarios of the Buk on sandbox branches, creates the loader branch with the staged record and opens the change set. Nothing of the target changes before the merge. The merge applies the class declarations and changes, then one commit with the content and the record; it is tried on a sandbox branch first. One `revert` of the change set takes the merge and the applying commits back in one commit.
- **Errors:** `PKG.ARCHIVE_INVALID`, `PKG.SIGNATURE_INVALID`, `PKG.RESOLUTION_FAILED`, `PKG.NAMESPACE_VIOLATION`, `PKG.VALIDATION_FAILED` (findings of the trial and of the scenarios), `PKG.NOT_VERIFIED`, `PKG.DEPENDENTS_EXIST`, `TXN.ALREADY_EXISTS` (the installed version again; a loader branch that exists), `IAM.DENIED` (`grants` without `buk.install`, `buk.upgrade` or `buk.remove`), `IAM.NOT_FOUND`, `MODEL.INVALID_VALUE`, `MODEL.LENS_REQUIRED` (the revert of an upgrade that shipped a one-way lens)
- **Idempotency:** a staging is identified by its change set and its loader branch; repeated, it fails with `TXN.ALREADY_EXISTS`. A merge that fails leaves the target as it was and the change set approved.
- **Authorization:** the host passes the permissions of the principal as `grants`; the approval of the change set is that of any change set (STD-VER-021).
- **Satisfies:** FR-PKG-031, FR-PKG-032, FR-PKG-033, FR-PKG-042, FR-PKG-044, FR-PKG-051, FR-PKG-053

### IF-DVM-070 — Buk verification
- **Kind:** library API
- **Phase note:** Addition of PH-2 step 7c (DEC-107, DEC-108). STD-PKG-050 (`crates/ubos-dvm/src/packages.rs`).
- **Caller → Callee:** FRG, NOD → DVM
- **Request:** `buk_verify { archive, previous?, dependencies?, publishers? }`
- **Response:** the verification record (`DAT-PkgVerification`): `{ archive_root, name, version, verifier_version, abi, checks, status, verified_by, record_id, signature }` with the ten checks in order — `archive`, `signature`, `abi`, `capabilities`, `documentation`, `namespaces`, `dependencies`, `lenses`, `logic`, `scenarios` — each `{ name, result, findings }`; the installation is made in a clean in-memory VAE over the dependencies and the previous version; the record is signed by the node with the role `notary`
- **Errors:** none of the checks: a failed check is a finding of the record (`status: not_verified`); a check that could not run has the finding `{ reason: "not run" }`
- **Idempotency:** the same inputs give the same record and `record_id`.
- **Authorization:** none; the record is admitted where its signer is the node or a trusted verifier.
- **Satisfies:** FR-PKG-061, FR-PKG-063

### IF-DVM-071 — Buk configuration values
- **Kind:** library API
- **Phase note:** Addition of PH-2 step 7c (DEC-107, DEC-108). The operation of STD-PKG-024, built because the scenarios of a Buk and the vectors of STD-PKG-040 use it; the clause itself is deferred to PH-3 (DEC-108) and is not claimed.
- **Caller → Callee:** NOD → DVM
- **Request:** `buk_configure { branch?, buk, values, principal? }`
- **Response:** the record of `buk_info` with `cseq`: one commit that sets the values on the installation record
- **Errors:** `IAM.NOT_FOUND`, `MODEL.DECLARATION_INCOMPLETE`, `MODEL.INVALID_VALUE` (an entry the Buk does not declare, a value outside its type), `VER.CHANGE_SET_REQUIRED` on a protected branch; a call on a class whose required entries have no value fails with `PKG.CONFIGURATION_INCOMPLETE`
- **Idempotency:** setting the same values again is a commit without a change of content.
- **Authorization:** host-internal.
- **Satisfies:** FR-PKG-034

### IF-DVM-072 — Record of a genesis Buk
- **Kind:** library API
- **Phase note:** Addition of PH-2 step 7c (DEC-107, DEC-108). Host-internal; replaces the `system_commit` of a `Buk` object of PH-1 (DEC-077).
- **Caller → Callee:** NOD → DVM
- **Request:** `buk_genesis { name, version, publisher, archive_root, description?, classes, message? }`
- **Response:** `{ buk, version, status, cseq? }` with the status `installed` or, when a record of the same root exists, `present`; the record is a `BukInstallation` object on `main` with `genesis: true`, the classes with their schema versions and one item per class
- **Errors:** `PKG.MANIFEST_INVALID`, `TXN.ALREADY_EXISTS` (another content under the name: genesis upgrades are STD-PKG-032, PH-3)
- **Idempotency:** by the archive root.
- **Authorization:** host-internal: the node verified the signature of the Buk and declared its classes. The classes of a genesis Buk are not gated by its record.
- **Satisfies:** FR-PKG-071, FR-PKG-072

## Storage adapter

### IF-DVM-080 — `StoreTx` flush operations
- **Kind:** library API
- **Caller → Callee:** DVM → PostgreSQL or SQLite adapter
- **Request:** one transaction with `put_chunks`, `put_versions`, `put_entries`, `put_commit`, `cas_branch_head`, `upsert_index_rows`, `put_tree_nodes`, `alloc_sequences`, `outbox_append`, `idempotency_put`
- **Response:** `{ committed: true }`
- **Errors:** `TXN.HEAD_MOVED`, `NOD.STORAGE_UNAVAILABLE`
- **Idempotency:** Content-addressed rows use insert-if-absent; the head CAS makes the transaction single-shot.
- **Authorization:** database role with RLS.
- **Satisfies:** CTR-005, DEC-020

### IF-DVM-081 — `StoreRead` snapshot reads
- **Kind:** library API
- **Caller → Callee:** DVM → adapter
- **Request:** point, range and index scans with `(branch, cseq)` filters
- **Response:** rows
- **Errors:** `NOD.STORAGE_UNAVAILABLE`
- **Idempotency:** Pure.
- **Authorization:** database role with RLS.
- **Satisfies:** CTR-005, STD-TXN-002

### IF-DVM-082 — Storage conformance suite
- **Kind:** library API
- **Caller → Callee:** FRG test runner → adapter
- **Request:** the suite `SUITE-DVM-STORE`
- **Response:** report
- **Errors:** —
- **Idempotency:** —
- **Authorization:** —
- **Satisfies:** NR-PORT-003, CST-002

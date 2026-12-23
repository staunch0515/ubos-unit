---
id: UBS-STD-15
title: BPA Standard — UBTP Protocol (PROTO)
status: draft
phase: PH-0
depends_on: [UBS-STD-10, UBS-STD-14]
---

# BPA Standard — UBTP Protocol (PROTO) `[Profile: Protocol]`

## 1. Envelope and encoding

### STD-PROTO-001 — Message envelope
- **Clause:** Every UBTP message MUST be a `DAT-UbtpEnvelope`, encoded as JSON (UTF-8) or, when negotiated, as CBOR (RFC 8949) with the same data model. Messages are correlated by `id`, and responses carry `reply_to`. A message that is not a well-formed envelope, a request before the handshake, a duplicate `id`, a request carrying `reply_to`, an unknown `type` or a server type sent by the client MUST be answered with `error` `INT.PROTOCOL_ERROR`; an unsupported `v` with `INT.VERSION_UNSUPPORTED`.
- **Grammar / Schema:** `DAT-UbtpEnvelope`
- **Conformance vectors:** VER-CONF-5400…5419
- **Satisfies:** FR-INT-011
- **Notes:** Since 1.0-rc2 (DEC-068): `v` is `"1.0"`; `id` is unique within the session for the client's messages, and the server numbers its own frames; the body of an `error` frame is the error object of STD-ERR-001 (`code`, `message`, `details`); `trace` is carried into the reply unchanged. The in-process binding uses JSON only; CBOR is negotiated by the Server. Since 1.0-rc5 (DEC-082): the `error` answering a `mutate` also carries `process_id` when the request's process was recorded (STD-PROTO-010).

```yaml
DAT-UbtpEnvelope:
  v: { type: text, required: true, description: "protocol version M.m" }
  id: { type: text, required: true, description: "client-unique message id" }
  reply_to: { type: text, required: false, description: "id of the request (responses and errors)" }
  type: { type: enum, required: true, description: "handshake | mutate | query | subscribe | unsubscribe | emit | sync | ack | error | result | ping | pong | cancel" }
  body: { type: json, required: true, description: "type-specific body" }
  trace: { type: text, required: false, description: "W3C traceparent" }
```

### STD-PROTO-002 — Handshake
- **Clause:** The first message on a connection MUST be `handshake`. It carries the supported protocol versions, the ABI range, the widget-catalogue version (clients with UI), encodings, features and credentials (a bearer token, an mTLS-bound identity, or an API key). The server MUST answer with the chosen versions, the session ID, the principal and its authority, and limits. Incompatibility MUST produce `error` with `INT.VERSION_UNSUPPORTED` naming the supported range. A second handshake on an open session is `INT.PROTOCOL_ERROR`.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-5420…5439
- **Satisfies:** FR-INT-013, AR-008
- **Notes:** Since 1.0-rc2 (DEC-068). The request body is `{versions, abi: {min, max}, encodings, features, credentials, widget_catalogue?}`; the result body `{version, abi, session_id, encoding, principal: {did, kind, authority}, limits: {frame_bytes, window, retention}, features}`. The in-process binding (STD-PROTO-020) takes the credentials `{kind: "in_process", principal?, principal_kind?, role?, grants?}` of a trusted caller: the principal defaults to the adapter's default principal, and absent `grants` leave the caller unrestricted while a list restricts it to those permissions (`commit.raw` among them); bearer tokens, mTLS identities and API keys are verified by the Server (PH-1 step 14). The reference limits are a 16 MB frame, a window of 8 and a retention of 100 commits.

## 2. Operations

### STD-PROTO-010 — `mutate`
- **Clause:** The body is `{vae, branch?, port: {target, name, params} | commit: {changes}, base?, idempotency_key, validate_only?, message?, reason?}`. The response `result` MUST carry `{process_id, commits, versions, warnings, result}`, or `error`. A `require` decision MUST store a pending change (STD-TXN-060) and return `result` with `pending`, the pending change with its `steps`; a `deny` decision is `error` `RULE.DECISION_DENIED`. `validate_only` on a `commit` body MUST return `{validated: true, violations, warnings}` without committing (STD-LGS-030). `base`, when given, is the head `cseq` the client saw; a moved head is `TXN.HEAD_MOVED`. A repeated `idempotency_key` of the same principal MUST return the first result for the same payload and `TXN.IDEMPOTENCY_MISMATCH` for another (STD-TXN-040). Since 1.0-rc5, an `error` answering a `mutate` whose process was recorded (STD-TXN-001) MUST carry that process's identifier as `process_id` in the error body, so that the caller can read the record, journal and metering of the failed process (STD-PROTO-015).
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-5440…5469
- **Satisfies:** FR-FLOW-022, FR-TXN-031, FR-FLOW-042
- **Notes:** Raw `commit` bodies are allowed only for principals with `commit.raw` permission (import and Forge). Since 1.0-rc2 (DEC-068): `port` maps to one process of `execute` and `commit` to the adapter's `commit`, with the session's principal, principal kind, role and channel `api` as the process and context; `message` and `reason` go to the process (STD-LGS-011 `audit_level`); `process_id` is assigned by the implementation. The stored pending change of a `require` outcome and its approval come with PH-2 (FR-FLOW-042, DSN-DVM-740): in 1.0-rc2 `pending_change_id` is the process identifier and nothing is stored. `validate_only` on a `port` body is the simulation of PH-2 (`LOGIC.NOT_AVAILABLE`). Since 1.0-rc4 (DEC-079): the versioning requests of STD-PROTO-014 are further alternatives to `port` and `commit`. Since 1.0-rc5 (DEC-082): the error body is `{code, message, details?, process_id?}`; `process_id` is present when the request reached its process (a raw commit or a port call that failed validation, a guard, a limit or a decision, a merge, revert or bulk process that failed) and absent for errors found before (the envelope, the body, the grants, `base`, the idempotency key). The versioning requests carry it under the same rule. Since 1.0-rc9 (DEC-101, finding R-1): the ledger requests of STD-PROTO-014 are further alternatives to `port` and `commit`.

  Since 1.0-rc10 (DEC-102, DEC-105; findings B-6, B-5 of PH-2 step 4):
  - **A port call always defers** (B-6). A `port` body maps to `execute` with `defer`: when its decisions require steps, the pending change is stored and the response carries `process_id`, empty `commits` and `versions`, and `pending`: the members of the pending change the adapter operation `pending_change` returns (STD-CONF-005) with `steps`, the steps of its requirements. `RULE.DECISION_REQUIRES` is never the answer to a `port` body. The sentences on 1.0-rc2 above describe the releases before the Governance profile had pending changes.
  - **Repeated request** (B-5). A `port` request repeated under its idempotency key answers with the first response, its `pending` replaced by the pending change as it is now — so a client that retries learns that its change was applied, rejected or withdrawn.
  - **Further kinds.** The work requests of STD-PROTO-014 are further alternatives to `port` and `commit`.

### STD-PROTO-011 — `query`
- **Clause:** The body is `{vae, read: uri | query: DAT-Query | view: {target, mode} | explain | history | timeline | diff}` with coordinates `{branch?, time?, commit?, asof?}`, exactly one request kind. The response carries the items, the cursor and `evaluated_at`.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-5470…5499
- **Satisfies:** FR-QRY-011, FR-TIME-034, FR-UX-011
- **Notes:** Since 1.0-rc2 (DEC-068): `read` resolves the URI as the operation `resolve`, the message's coordinates completing the selectors the URI lacks, and returns one item; `query` takes a `DAT-Query` or its text (STD-EXPR-010) and returns the matching objects as read items with `object_id` and `class`, paging with the query cursor; `explain` is `{target, kind: cascade | decision, property | port}` (STD-LGS-023, -031); `history` `{target, from?, to?}` and `timeline` `{target, from?, to?}` return the commits and the valid-time segments of the object (STD-TIME-014); `diff` `{from, to}` the `DAT-DiffEntry` items (STD-VER-030). `view` payloads come with the views of PH-1 step 13 (`LOGIC.NOT_AVAILABLE`). Since 1.0-rc4 (DEC-079): the introspection requests of STD-PROTO-015 are further request kinds. Since 1.0-rc9 (DEC-101, finding R-4): a `query` whose `DAT-Query` carries `aggregates` (with `group_by` and `convert`) is the aggregation of STD-ISA-081 for the session's principal: the response carries `groups` and, for a conversion by stored rates, `rates`, with an empty `items` and `evaluated_at`. The ledger requests of STD-PROTO-015 are further request kinds. Since 1.0-rc12 (DEC-117, finding DM-9): a `read` MAY carry `schema_version`; the item then carries the body in that schema version of its class, the stored one included, and names it (`schema_version`). A value that is not a schema version the class has had is `MODEL.INVALID_VALUE` (STD-CLS-061). The REST facade passes the query parameter `schema_version` on.

### STD-PROTO-012 — `subscribe`
- **Clause:** The body is `{vae, branch?, target: uri | query: DAT-Query | events: {types?}, from_cursor?}`, exactly one of the three. The response is `{subscription_id, cursor}`. The server MUST send `emit` messages containing changes in commit order per object, each with a cursor. A client reconnecting with a cursor within the retention window MUST receive every missed change exactly once. Beyond the window, the server MUST send `error` `INT.CURSOR_EXPIRED`, and the client re-queries. `unsubscribe {subscription_id}` ends a subscription.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-5500…5529
- **Satisfies:** FR-INT-014, NR-PERF-015
- **Notes:** Since 1.0-rc2 (DEC-068): a cursor is opaque text denoting a commit of the branch (the reference binding uses `<branch>:<cseq>`); a subscription starts at the head unless `from_cursor` is given. An `emit` body is `{subscription_id, cursor, changes}` for object and query subscriptions, one frame per commit, each change `{object_id, class, op: added | changed | ended, version_hash, cseq}`; a query subscription reports the changed objects of the query's class that match it after the commit; an events subscription emits `{subscription_id, cursor, events}` with the released effects of the commit (STD-TXN-050) filtered by `types`. The in-process binding delivers the emits of a commit with the response that caused it and, for commits made outside the session, on the next call. Since 1.0-rc6 (DEC-083): an events subscription also delivers the effects released without a commit (`BecameEffective`, STD-TIME-050), one frame per effect, after the frames of the commits of its branch, in outbox order. Its position is the pair (commit, n), n the number of such effects released on the branch so far; the reference binding writes the cursor `<branch>:<cseq>.<n>` and omits `.<n>` while n is 0, so cursors of commits are unchanged. `from_cursor` and `ack` accept both forms; a cursor without `.<n>` has n 0, and an n above the effects released is ahead of the branch (`MODEL.INVALID_VALUE`). A subscription without `from_cursor` starts after the effects already released.

### STD-PROTO-013 — Flow control and cancellation
- **Clause:** Clients MUST acknowledge `emit` batches (`ack` with `{subscription_id, cursor}`). Servers MUST NOT exceed the negotiated window of unacknowledged `emit` frames per subscription; further emits wait for an acknowledgement. `cancel {id}` MUST abort an in-flight request; a request already completed answers `result {cancelled: false}`. For a running process, cancellation propagates as `LOGIC.CANCELLED`. `ping` is answered with `pong`.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-5530…5544
- **Satisfies:** FR-INT-014, FR-AI-022
- **Notes:** Since 1.0-rc2 (DEC-068): the window is the `limits.window` of the handshake; an `ack` releases every emit up to its cursor. The in-process binding handles each message to completion, so cancellation of a running process is verified with the Server (PH-1 step 14, SUITE-NOD-PROTO).

### STD-PROTO-014 — Versioning messages
- **Clause:** Since 1.0-rc4, a `mutate` body MAY carry, in place of `port` or `commit`, exactly one of the versioning requests below; the body's `branch` (default `main`) names the branch they act on, and `base`, `idempotency_key`, `message` and `reason` apply as in STD-PROTO-010. The response `result` MUST carry `{commits, versions, warnings, result}`, with `process_id` when the request runs a process (`merge`, `revert`, `bulk`); `commits` lists the identifiers of the commits the request made in order (empty when none), `versions` the version hashes of the objects they changed, and `result` the outcome of the operation named below.

  | Request | Body | Operation and `result` | Permission |
  |---|---|---|---|
  | `create_branch` | `{name, from?, time?}` | creates branch `name` from branch `from` (default: the body's `branch`) at its head or at transaction time `time` (STD-VER-010, -013); `{branch, head}` | `branch.create` |
  | `change_set` | `{action, id, source?, target?, title?, description?, resolutions?}` | the change set action `open`, `get`, `submit`, `approve`, `reject`, `merge` or `abandon` (STD-VER-020, -021); the approver of `approve` and `reject` is the session's principal; `{state, preview?, approvals?, merged_commit?, cseq?}` | `changeset.approve` for `approve` and `reject`, `branch.merge` for `merge` |
  | `merge` | `{source, resolutions?}` | merges branch `source` into the body's `branch` (STD-VER-050…058); the merge result | `branch.merge` |
  | `revert` | `{process_id? \| change_set? \| time? \| commit?, reversal_ids?, resolutions?, dry_run?}` | reverts the commits of a process, a merged change set or one commit of the body's `branch` (STD-VER-070, -071), resolving conflicts with `resolutions` (since 1.0-rc6); `{reverted, dependents, commits?, resolutions?}` | `revert` |
  | `bulk` | `{changes, max_changes?, mode?, staging?, resume?}` | the bulk process of STD-TXN-070 on the body's `branch`, its identifier the `process_id`; `resume` names the `process_id` of a failed bulk process to resume; `{state, children, merge?, error?}` | `commit.raw` |

  Since 1.0-rc9, a `mutate` body MAY instead carry exactly one of the ledger requests below. Its value is the input of the adapter operation of the same name (STD-CONF-005) without `branch` and `process`, which come from the body and the session; the response carries `{commits, versions, warnings, result}` as above, `result` being the result of the operation.

  | Request | Body | Operation and `result` | Permission |
  |---|---|---|---|
  | `close_period`, `reopen_period` | `{period, artefact_id?, signer?}`; `{period, reason}` | closes or reopens a period (STD-KIND-025, -026); `{cseq, commit_id, artefact_id, tag, sequence, balances}`; `{cseq, commit_id, state, reason}` | `period.close` |
  | `match`, `unmatch` | `{match_set, left, right, rules, commit?}`; `{match_set, entry_id, reason?}` | a matching run, committed when `commit` is true, or the undoing of a match record (STD-KIND-027, -028); `{matches, breaks, cseq?}`; `{cseq, entry_id, unmatches}` | `ledger.match` |
  | `restate` | `{time, name, mode?, materiality?}` | the restatement of the commit `time` of the body's `branch` on the correction branch `name` (STD-TIME-042); `{branch, mode, processes, not_rerun, changes, process_id}` | `restate` |
  | `ingest` | `{class, ledger_key, source, statement, lines}` | the ingestion of a statement (STD-KIND-032); `{ingested, duplicates, lines}` | `ledger.ingest` |
  | `rebuild_projection` | `{name, all_branches?}` | rebuilds the projection on the body's `branch`, or on every branch when `all_branches` is given (STD-KIND-033); `{projection, branches}` | `projection.rebuild` |

  The response carries `process_id` for `close_period`, `reopen_period`, `unmatch`, `restate` and a committed `match`; the lines of an `ingest` are processes of their own. A ledger request that names `process`, `principal` or `branch` in its value is `MODEL.INVALID_VALUE`.

  Since 1.0-rc10, a `mutate` body MAY instead carry exactly one of the work requests below. The principal is that of the session and the branch that of the body; a value that names `process`, `principal`, `approver`, `delegator`, `branch` or `roles` is `MODEL.INVALID_VALUE`. The response carries `{commits, versions, warnings, result}`, `commits` listing the commits the request made on the body's branch.

  | Request | Body | Operation and `result` | Permission |
  |---|---|---|---|
  | `approve` | `{pending_change_id, decision?, comment?, on_behalf_of?, signature?, auth_level?, preview?}` | a decision of the session's principal, with the session's role, on a pending change (STD-LGS-041…043); the pending change | `change.approve` |
  | `withdraw` | `{pending_change_id, reason?}` | the withdrawal of a pending change by its requester (STD-TXN-060); the pending change | — |
  | `reassign` | `{pending_change_id, to, comment?}` | since 1.0-rc13: the session's principal, a named approver who has not decided, passes its place to `to` (STD-LGS-041); the pending change | `change.approve` |
  | `delegation` | `{delegate, from?, until?, revoke?}` | gives, replaces or revokes the delegation of the session's principal to `delegate` (STD-LGS-041); the directory entry | `delegation.give` |
  | `start_workflow` | `{definition, instance_id, variables?}` | starts a workflow instance (STD-TXN-090); the instance | `workflow.start` |
  | `deliver_event` | `{event_id, event_type, key, payload?}` | delivers an event to the waiting instances (STD-TXN-091); `{woken}` | `event.deliver` |
  | `complete_task` | `{instance, step, data?, visit?}` | completes a task of a workflow as the session's principal (STD-TXN-091); the instance | `task.complete` |
  | `rule_tests` | `{tests?, rules?}` or `{source, target, resolutions?, tests?, rules?}` | runs the rule tests of the body's branch or of a merged state (STD-LGS-047); the run; nothing is committed | `rule.test` |

  Since 1.0-rc12, a `mutate` body MAY instead carry exactly one of the package requests below. The principal and the grants are those of the session, and the target is the body's `branch`; a value that names `process`, `principal`, `target`, `branch` or `grants` is `MODEL.INVALID_VALUE`. A package request stages its operation on a loader branch and opens a change set (STD-PKG-020): it makes no commit on the body's branch, so `commits` and `versions` are empty and `result` is the result of the adapter operation of the same name (STD-CONF-005). The change set is then submitted, approved and merged with the `change_set` request above.

  | Request | Body | Operation and `result` | Permission |
  |---|---|---|---|
  | `buk_install` | `{archive, change_set, verifications?, with?, loader?}` | stages the installation of a Buk, or its upgrade when a version is installed on the branch (STD-PKG-020, -030); `{buk, version, action, loader, change_set, plan, lock}` | `buk.install` or `buk.upgrade` |
  | `buk_remove` | `{buk, change_set, loader?}` | stages the removal of a Buk (STD-PKG-040); `{buk, version, action, loader, change_set, plan}` | `buk.remove` |

  A body with more than one of `port`, `commit` and the requests above, or with none, is `MODEL.INVALID_VALUE`; so is `validate_only` with a versioning, ledger, work or package request. A session restricted by its grants (STD-PROTO-002) that lacks the permission of the request MUST receive `IAM.DENIED` before anything is changed. The errors of the operation are returned as `error` frames.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-5600…5649, VER-CONF-6919…6926, VER-CONF-6965…6974
- **Satisfies:** FR-INT-011, FR-VER-021, FR-VER-031, FR-VER-051, FR-VER-071, FR-TXN-015
- **Notes:** Since 1.0-rc4 (DEC-079): the requests map to the adapter operations of the same names (STD-CONF-005) with the session's principal, principal kind, role and channel `api` as the process; the emits of the commits they make follow the response (STD-PROTO-012). Change sets carry their `id` from the client because the change set is an object of the target branch (STD-VER-020). The pending change of a `require` decision and its approval remain PH-2 (STD-PROTO-010). Since 1.0-rc6 (DEC-083): `revert` carries `resolutions` (STD-VER-070, -071). Since 1.0-rc9 (DEC-101, finding R-1): the ledger requests map to the adapter operations of the same names with the session's principal, principal kind, role and channel `api` as the process and the message's `idempotency_key` as the key of the composite operation (STD-TXN-040). The permission names are those a session's grants list (STD-PROTO-002); the policies on the classes written apply in addition. Since 1.0-rc12 (DEC-117, findings SV-6, PK-12): the package requests map to the adapter operations of the same names with the session's principal and grants. A session restricted by its grants that lacks the permission of the operation receives `IAM.DENIED`, details `{permission}`, and nothing is staged (STD-PKG-022); the grants of a session are computed by the implementation from its access model, so a package operation over the protocol is never run without a permission check. Trusting a publisher key, bootstrapping a genesis Buk, configuration values and deprecation notices are operations of the installation's administration and have no request kind in 1.0.

  Since 1.0-rc10 (DEC-105; findings W-10 of PH-2 step 4, G-9 and G-1 of step 5):
  - **Work requests.** They map to the adapter operations `approve`, `withdraw_pending_change`, `delegation`, `start_workflow`, `deliver_event`, `complete_task` and `rule_tests` (STD-CONF-005). The approver, the withdrawing principal, the delegator and the principal completing a task are the session's principal, never a member of the body. `withdraw` needs no permission: the operation admits the requester only.
  - **Change sets.** The principal of `open` and `submit` is the session's and becomes a maker of the change set (STD-VER-021); `approve` and `reject` take `comment`, `on_behalf_of`, `signature` and `auth_level` like the approval of a pending change. The `result` carries `requirements` when the change set has them.
  - **Permission names.** `change.approve`, `delegation.give`, `workflow.start`, `event.deliver`, `task.complete` and `rule.test` are new names a session's grants may list; `changeset.approve` stays the permission of change-set approvals.

  Since 1.0-rc13 (DEC-126; DEC-119, DEC-121 item 2; part 4c of PH-3, finding LV-21):
  - **`reassign`.** The request maps to the adapter operation `reassign_pending_change` with the principal of the session; a body that names `principal` is `MODEL.INVALID_VALUE`, as for the other work requests. It makes no commit: `commits` is empty and `result` is the pending change with its `reassignments`.
  - **A pending change that has ended.** `approve`, `withdraw` and `reassign` on a pending change that is no longer `pending` answer with the error frame `FLOW.TRANSITION_NOT_ALLOWED`, the details naming the `state` (STD-TXN-060).
  - **The role of a started instance.** An instance started with `start_workflow` keeps the role and the kind of the principal of the session (STD-TXN-090).
  - **Permissions.** Where the implementation decides access by policies, the permissions of the tables are actions of its policy language on the branch of the message, and the grants of the session only narrow them (STD-ISA-005).

### STD-PROTO-015 — Introspection queries
- **Clause:** Since 1.0-rc4, a `query` body MAY carry, in place of the request kinds of STD-PROTO-011, exactly one of the introspection requests below, with the coordinates `{branch?, time?, commit?, asof?}` of STD-PROTO-011. The response MUST carry `items` and `evaluated_at` as in STD-PROTO-011, and the items MUST be those the named operation gives at the coordinates.

  | Request | Body | Items |
  |---|---|---|
  | `class` | `{name}` | one item: the effective class `name` at the coordinates, with the extensions in force (STD-CLS-012, STD-CLS-030) |
  | `dispatch` | `{class, port, after?}` | one item: the port resolution of STD-CLS-020 at the coordinates |
  | `commit_info` | `{}` | one item: the commit the coordinates select, `{branch, cseq, commit_id, tx_time, parents, rule_binding, process_id?, change_set?, resolutions?, reverts?, root}`, `root` the state root of its commit record (STD-VER-001, STD-PROOF-003) |
  | `merge_preview` | `{source}` | one item: the merge preview of the head of branch `source` into the head of the coordinates' branch (STD-VER-057); `time` and `commit` do not apply |
  | `ledger` | `{class, ledger_key}` | the entries of the ledger key at the coordinates in sequence order, filtered by `asof` (STD-KIND-020, -022) |
  | `process` | `{process_id, journal?, metering?}` | one item: the process record (STD-TXN-001), with its execution journal (STD-CTX-011) when `journal` is true and its metering record (STD-CTX-006) when `metering` is true |
  | `replay` | `{process_id}` | one item: the outcome of re-executing the process from its journal, `{outcome: identical}` or `{outcome: diverged, divergence}` (STD-CTX-012) |

  Since 1.0-rc9, a `query` body MAY also carry exactly one of the ledger requests below. Its value is the input of the adapter operation of the same name (STD-CONF-005) without `branch` and the selector, which are the coordinates of the message. The response carries one item, the result of the operation without `evaluated_at`, which is the `evaluated_at` of the response.

  | Request | Body | Item |
  |---|---|---|
  | `fx_rate` | `{from, to, source?, rate_type?}` | the rate reference in force (STD-KIND-029) |
  | `convert` | `{amount, to, source?, rate_type?, rounding?, rate_version?}` | `{amount, rate}` (STD-KIND-029) |
  | `calendar`, `business_day` | `{calendar}`; `{calendar, fn, date, n?, cutoff_time?, cutoff_tz?}` | `{calendar, cutoff?}`; `{value}` (STD-KIND-030) |
  | `ledger_totals` | `{class, ledger_key}` | `{entries, totals}` (STD-KIND-031) |
  | `ledger_hierarchy` | `{node?}` | `{nodes}` (STD-KIND-031) |
  | `ledger_rollup` | `{class, node, key_field?, ledger_key?, detail?}` | `{node, key_field, nodes, leaves, entries, totals, hierarchy, members?}` (STD-KIND-031) |
  | `balance` | `{projection, key?, min_commit?, scan?}` | `{projection, class, group_by, balances, watermark, fresh, source}` (STD-KIND-033) |
  | `projections` | `{name?}` | `{projections}` (STD-KIND-033) |

  Since 1.0-rc10, a `query` body MAY also carry the request `pending_change` with the body `{pending_change_id}`: one item, the pending change as the adapter operation of the same name returns it with `steps`, the steps of its requirements (STD-TXN-060); `evaluated_at` is empty, a pending change being no state of a branch. An unknown pending change is `IAM.NOT_FOUND`. The item of `commit_info` carries `approvals` and `rule_tests` when the commit record has them (STD-LGS-043, -047).

  A body with more than one request kind, or with none, is `MODEL.INVALID_VALUE`. An unknown process or branch is `IAM.NOT_FOUND` and an unknown class `MODEL.REFERENCE_INVALID`, as for the operations.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-5650…5699
- **Satisfies:** FR-INT-011, FR-QRY-013, FR-MODEL-025, FR-VER-057, FR-LEDG-042, FR-LOGIC-063, FR-LOGIC-072, FR-LOGIC-073
- **Notes:** Since 1.0-rc4 (DEC-079): the requests map to the adapter operations `class_at`, `dispatch` (over the class declarations and extensions in force), `commit_info` with the `root` of `commit_record`, `merge_preview`, `read_ledger`, `process_info`, `journal`, `metering` and `replay` (STD-CONF-005). `replay` re-executes without changing state; the test hooks of the adapter operation (`tamper`, `drop`) are not part of the protocol. A process record, journal and metering record are readable by the process's initiator and by principals with `process.read`; the in-process binding does not restrict them. Since 1.0-rc9 (DEC-101, finding R-1): the ledger requests are reads of the adapter operations of the same names; `asof` of the message is the valid date of the read. They carry no authorization of their own in 1.0-rc9 beyond the session (finding R-3, PH-2 protection step). Since 1.0-rc12 (DEC-117, finding SV-6): a `query` body MAY carry `buks: {}` — the items are the installation records of the Buks on the branch at the coordinates, by name — or `buk_info: {buk}` — one item, the record of that Buk with its history (`IAM.NOT_FOUND` when the branch has none). `asof` does not apply.

  Since 1.0-rc10 (DEC-105, findings W-10 and C-3 of PH-2 step 4): `pending_change` reads a pending change, which expires or is invalidated at that read when due (STD-TXN-060); the commit evidence is read with `commit_info`. Lists of pending changes and of tasks by approver or assignee are not requests of BPA 1.0; they are served by the implementation's work-list interfaces.

  Since 1.0-rc13 (DEC-126; DEC-125 item 3, part 6b of PH-3):
  - **`class` and `dispatch` are reads.** Where the implementation decides access by policies, the requests `class` and `dispatch` are decided as the action `read` on the class they name. A principal who may read no object of the class is refused with `IAM.DENIED` (details: the permission `read`) and learns neither the fields, nor the ports, nor the implementation bindings of the class. A session without restriction, and the in-process binding, read the model as before.

## 3. Bindings

### STD-PROTO-020 — Transport bindings
- **Clause:** Implementations MUST support the bindings below with identical semantics:

  | Binding | Mapping |
  |---|---|
  | WebSocket | subprotocol `ubtp.v1`, one message per frame |
  | HTTP | `POST /ubtp/v1` for request–response messages; `GET /ubtp/v1/stream?cursor=` as server-sent events for `emit` |
  | TCP | length-prefixed frames (4-byte big-endian length), TLS 1.3 |
  | in-process | direct calls on the host API (CTR-001) with the same message structures |
  | QUIC `[from PH-5]` | one bidirectional stream per request and one unidirectional stream per subscription, TLS 1.3 with mTLS |
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-5545…5579
- **Satisfies:** FR-INT-012, FR-INT-015, FR-SYNC-054
- **Notes:** Since 1.0-rc2 (DEC-068): the in-process binding is the adapter operation `ubtp` (STD-CONF-005), which feeds a message sequence to a session and returns the frames produced in order; its vectors verify that the same message structures give the results of the direct operations. **Phase note:** PH-1 step 10d (DEC-068): the WebSocket, HTTP and TCP bindings are implemented by the Server of step 14, which replays these vectors over each binding (SUITE-NOD-PROTO); `sync` frames come with PH-3.

### STD-PROTO-021 — REST facade mapping
- **Clause:** The REST facade MUST map resources and ports to UBTP as follows:
  - `GET /api/v1/{vae}/{Class}/{slug}` maps to a read;
  - `GET /api/v1/{vae}/{Class}?q=` maps to a query;
  - `POST /api/v1/{vae}/{Class}/{slug}/{port}` maps to a mutate.

  `Idempotency-Key` headers are carried through. Errors use RFC 9457 with the `code` and `explanation` extensions.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-5580…5599
- **Satisfies:** FR-INT-021, FR-INT-023
- **Part:** `Rest` — optional part, not part of BPA 1.0 (STD-CONF-006, DEC-117)
- **Notes:** Since 1.0-rc8 (DEC-094):
  - **Requests.** The adapter operation `rest {method, path, query, headers, body, principal}` maps a request onto the caller's UBTP session:
    - a GET of an object is a `read` and returns the item;
    - a GET of a class is a `query` whose `q` is the `where` expression, with `limit` and `cursor`;
    - a POST to a port is a `mutate` of the port with the body as parameters;
    - a POST to a class creates `{object_id, slug, fields}` (201).

    `branch` is a query parameter; authentication is the node's.
  - **Results.** A result is `{status, headers, body}`. `Idempotency-Key` becomes the mutate's idempotency key, so a repeated request returns the first response.
  - **Errors.** An error is `application/problem+json` `{type, title, status, code, explanation}` with the status of the code in STD-ERR-002. Unmapped methods give 405 with `INT.PROTOCOL_ERROR`, and unknown routes 404 with `IAM.NOT_FOUND`.

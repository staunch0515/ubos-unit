---
id: UBS-SYS-NOD-03
title: UBOS Node — Interfaces
status: draft
phase: PH-1
depends_on: [UBS-SYS-NOD-02, UBS-ARC-02]
---

# UBOS Node — Interfaces (IF-NOD-*)

| Group | Range | Contract |
|---|---|---|
| UBTP operations | IF-NOD-001…019 | CTR-003 |
| REST facade and webhooks | IF-NOD-020…029 | CTR-004 |
| Identity endpoints | IF-NOD-030…039 | CTR-052 |
| Files and sync | IF-NOD-040…049 | CTR-006, CTR-060 |
| Worker protocol | IF-NOD-050…054 | CTR-070 |
| Admin and fleet | IF-NOD-060…069 | CTR-050, CTR-051 |
| Operator CLI | IF-NOD-070…079 | — |

UBTP message schemas are normative in STD-PROTO (UBS-STD-15); this document binds them to
node behaviour.

## UBTP operations

### IF-NOD-001 — `Handshake`
- **Kind:** UBTP message
- **Caller → Callee:** SDK → NOD
- **Request:** `{ protocol_versions[], abi_versions[], auth: session_token | oauth_token | api_key | device_proof, tenant_hint?, vae, client: { name, version, device_id? } }`
- **Response:** `{ protocol_version, abi_version, session_id, principal, widget_catalogue_version, limits: { frame_max, rate } }`
- **Errors:** `INT.VERSION_UNSUPPORTED`, `IAM.DENIED`, `TEN.SUSPENDED`
- **Idempotency:** A repeated handshake creates a new connection context on the same session.
- **Authorization:** authentication only.
- **Satisfies:** FR-INT-011, FR-INT-013, STD-PROTO-001

### IF-NOD-002 — `Mutate`
- **Kind:** UBTP message
- **Caller → Callee:** SDK → NOD
- **Request:** `{ id, idempotency_key, branch, operation: port | instructions | changeset_op | merge | revert, payload }`
- **Response:** `{ id, outcome: committed | deferred | empty, commit_id?, cseq?, pending_change_id?, result?, warnings[] }`
- **Errors:** any DVM error, `OPS.QUOTA_EXCEEDED`, `BILL.NOT_ENTITLED`
- **Idempotency:** by `idempotency_key` (DSN-NOD-012).
- **Authorization:** DVM per instruction.
- **Satisfies:** FR-INT-011, FR-TXN-031

### IF-NOD-003 — `Query`
- **Kind:** UBTP message
- **Caller → Callee:** SDK → NOD
- **Request:** `{ id, kind: read | query | aggregate | traverse | history | diff | view | explain | reflect, selector, payload, page }`
- **Response:** streamed frames `{ id, rows | object | payload, cursor?, done }`
- **Errors:** `QRY.*`, `IAM.NOT_FOUND`, `INT.CURSOR_EXPIRED`
- **Idempotency:** pure.
- **Authorization:** DVM.
- **Satisfies:** FR-INT-011, FR-QRY-071

### IF-NOD-004 — `Subscribe` and `Unsubscribe`
- **Kind:** UBTP message
- **Caller → Callee:** SDK → NOD
- **Request:** `{ id, target: object | saved_query | inbox | notifications, branch, cursor? }`
- **Response:** acknowledgement, then `Emit` frames
- **Errors:** `IAM.NOT_FOUND`, `INT.CURSOR_EXPIRED` (reset required)
- **Idempotency:** re-subscribing with the same ID replaces the subscription.
- **Authorization:** read on the target, re-checked per update.
- **Satisfies:** FR-INT-014, NR-PERF-015

### IF-NOD-005 — `Emit`
- **Kind:** UBTP message
- **Caller → Callee:** NOD → SDK
- **Request:** `{ subscription_id, cursor, kind: change | reset | task | notification | session_event | banner, payload }`
- **Response:** none (client acknowledges cursor periodically)
- **Errors:** —
- **Idempotency:** cursors make redelivery detectable.
- **Authorization:** per subscriber.
- **Satisfies:** FR-INT-014, FR-IAM-102

### IF-NOD-006 — `Sync`
- **Kind:** UBTP message
- **Caller → Callee:** NOD(Box) ↔ NOD(Server)
- **Request:** `{ phase: heads | havewant | pack | push | integrate | rejections | wipe, payload }`
- **Response:** phase-specific
- **Errors:** `SYNC.INTEGRITY_FAILURE`, `SYNC.UPSTREAM_UNAVAILABLE`, `IAM.DENIED`
- **Idempotency:** content-addressed packs; resumable.
- **Authorization:** device principal plus scope.
- **Satisfies:** FR-SYNC-011, STD-SYNC-001

### IF-NOD-007 — `Upload`
- **Kind:** UBTP message
- **Caller → Callee:** SDK → NOD
- **Request:** `{ upload_id?, size, media_type, field_ref, chunk_index, bytes }`
- **Response:** `{ upload_id, received_bytes, content_id? }`
- **Errors:** `MODEL.OBJECT_TOO_LARGE`, `OPS.QUOTA_EXCEEDED`
- **Idempotency:** chunk index plus hash.
- **Authorization:** write on the target field.
- **Satisfies:** FR-FILE-011, FR-FILE-012

## REST facade and webhooks

### IF-NOD-020 — Resource endpoints
- **Kind:** HTTP endpoint
- **Caller → Callee:** external client → NOD
- **Request:** `GET|POST|PATCH /v1/{vae}/{class}[/{id}]`, `GET …/{id}/history`, `GET …/{id}/timeline`, query parameters `branch`, `asof`, `time`, `filter`, `sort`, `cursor`
- **Response:** JSON representation, `ETag` = version ID
- **Errors:** RFC 9457 problem details with `code`
- **Idempotency:** `Idempotency-Key` header; `If-Match` for updates.
- **Authorization:** OAuth scopes ∩ principal permissions.
- **Satisfies:** FR-INT-021, FR-INT-023

### IF-NOD-021 — Port endpoints
- **Kind:** HTTP endpoint
- **Caller → Callee:** external client → NOD
- **Request:** `POST /v1/{vae}/{class}/{id}/ports/{port}` with JSON arguments
- **Response:** `{ result, commit_id, cseq }` or `202` with pending change
- **Errors:** problem details
- **Idempotency:** `Idempotency-Key`.
- **Authorization:** as IF-NOD-020.
- **Satisfies:** FR-INT-021, FR-FLOW-022

### IF-NOD-022 — OpenAPI document
- **Kind:** HTTP endpoint
- **Caller → Callee:** external client → NOD
- **Request:** `GET /v1/{vae}/openapi.json`
- **Response:** OpenAPI 3.1 document
- **Errors:** —
- **Idempotency:** pure.
- **Authorization:** `model.read`.
- **Satisfies:** FR-INT-022

### IF-NOD-023 — Outbound webhook delivery
- **Kind:** HTTP endpoint
- **Caller → Callee:** NOD → subscriber
- **Request:** `POST` CloudEvents JSON with headers `webhook-id`, `webhook-timestamp`, `webhook-signature`
- **Response:** 2xx to acknowledge
- **Errors:** non-2xx → retry
- **Idempotency:** `webhook-id` = event ID.
- **Authorization:** HMAC signature.
- **Satisfies:** FR-INT-031, FR-EVT-013

### IF-NOD-024 — Inbound webhook
- **Kind:** HTTP endpoint
- **Caller → Callee:** external system → NOD
- **Request:** `POST /hooks/{tenant}/{connector}` with the sender's signature
- **Response:** `202`
- **Errors:** `401` on signature failure, `409` on replay
- **Idempotency:** sender event ID.
- **Authorization:** connector signature scheme.
- **Satisfies:** FR-INT-032

### IF-NOD-025 — Ledger host operation endpoints
- **Kind:** HTTP endpoint
- **Phase note:** Addition of PH-2 step 3, part 3f (DEC-098): the kernel's host operations of parts 3a–3d on the Server. BPA 1.0-rc8 had no UBTP request kind for them. Since BPA 1.0-rc9 (PH-2 step 4, DEC-101) the Protocol carries them as request kinds of `mutate` and `query` (STD-PROTO-010, -011, -014, -015), which the kernel's UBTP binding serves; this route group stays as the REST form of the same operations. The operations on balance projections (`balance`, `projections`, `rebuild_projection`; STD-KIND-033) have no route in this group and are reached over UBTP.
- **Caller → Callee:** external client → NOD
- **Request:** under `/api/v1/ledger/{vae}`: `GET currencies`, `GET rates`, `POST rates/convert`, `GET calendars`, `POST calendars/business-day`, `POST totals`, `POST rollup`, `GET hierarchy`, `POST aggregates` (reads); `POST periods/close`, `POST periods/reopen`, `POST restatements`, `POST matching/run` (a mutation with `commit`), `POST matching/undo`, `POST ingestion` (mutations). The input of the host operation is the query string of a `GET` and the JSON body of a `POST`, with the coordinates `branch`, `time`, `asof`; the members of the execution context are refused (STD-CTX-002).
- **Response:** the result of the host operation as JSON. `totals` and `rollup` answer without the canonical text of the ledger key (STD-KIND-031); `aggregates` answers with `groups` and, for a conversion by stored rates, `rates` (STD-ISA-081); `restatements` names the process of the restatement (`process_id`, STD-TIME-042).
- **Errors:** RFC 9457 problem details with `code` and `explanation` (for example `LEDG.UNBALANCED` with the differences per group, each `{field, currency, difference}` (STD-KIND-024), `LEDG.PERIOD_CLOSED`, `MODEL.CURRENCY_MISMATCH`); `IAM.NOT_FOUND` for a read the caller may not make, `IAM.DENIED` for a mutation.
- **Idempotency:** `Idempotency-Key` on the mutations: the same key and request return the first answer, another request under the key is `TXN.IDEMPOTENCY_MISMATCH`. The key is the key of the kernel's composite operation, whose idempotency record holds the result of the operation (STD-TXN-040 since BPA 1.0-rc9, FR-TXN-031), so a retry after a restart of the node returns the first answer as well. The key the Server gives the kernel includes the hash of the request; the mismatch is therefore detected only while the node remembers the key, and after a restart another request under a used key runs as a new operation (open item of PH-2 step 4, `verify/reports/ph2-4/` §4). Ingestion is idempotent per line without a key (FR-LEDG-074).
- **Authorization:** as IF-NOD-020: the session's principal, the scopes of the credential ∩ the principal's permissions, then the policy set of the branch decided by the kernel (default deny). A read is decided on the class it reads, a mutation on what its commit writes (DSN-DVM-807); a restatement needs `branch.create` and `execute` on the branch. A mutation is a recorded process of the principal (channel `api`); for a restatement that process is the restatement's own process of kind `job`, whose children the re-runs are (STD-TIME-042).
- **Satisfies:** FR-LOC-021, FR-LOC-022, FR-LOC-041, FR-LOC-042, FR-QRY-042, FR-LEDG-052, FR-LEDG-053, FR-LEDG-062, FR-LEDG-063, FR-LEDG-071, FR-LEDG-073, FR-LEDG-074

### IF-NOD-026 — Pending change endpoints
- **Kind:** HTTP endpoint
- **Phase note:** Addition of PH-2 step 4, part 4b (DEC-101): the kernel's operations on the pending changes of deferred commits (IF-DVM-028) on the Server. BPA 1.0-rc9 has no UBTP request kind for reading or deciding on a pending change, so they are a route group of the REST facade. A port call whose decisions require approvals answers with the pending change (`pending`, HTTP 202) over the Protocol and the REST facade.
- **Phase note:** PH-3 step 4 (DEC-120): the route `POST changes/{id}/reassign` is added for `reassign_pending_change` (STD-LGS-041 since BPA 1.0-rc12). The caller needs the `approve` action, as for a decision; who passes the place on is the session's principal, and the kernel refuses a principal the requirements do not name or who has decided (`IAM.DENIED`, `approval: not_eligible`), the requester as the new approver (`IAM.DENIED`, `sod: maker_checker`), a request without `to` (`MODEL.DECLARATION_INCOMPLETE`) and a pending change that ended (`FLOW.TRANSITION_NOT_ALLOWED` with its state). Verified by the tests of `crates/ubos-node/src/pending.rs`.
- **Phase note:** PH-3 part 4d (DEC-121, finding LV-21): `approve`, `reject`, `withdraw` and `reassign` on a pending change that has ended answer `FLOW.TRANSITION_NOT_ALLOWED` (HTTP 409) with `explanation: {pending_change_id, state}`; nothing of the pending change changes, and a read still answers its state. The routes ask the kernel with `refuse_ended` (IF-DVM-028).
- **Phase note:** PH-3 part 7b (DEC-126 item 2): the kernel refuses a decision on an ended pending change by itself since BPA 1.0-rc13 (IF-DVM-028), so the routes no longer ask for it with `refuse_ended`; their answers are unchanged.
- **Caller → Callee:** external client → NOD
- **Request:** under `/api/v1/pending/{vae}`: `GET changes` (query `state?`, `branch?`, `initiator?`, `limit?`), `GET changes/{id}` (reads); `POST changes/{id}/approve` (`{preview?, comment?, signature?, on_behalf_of?}`), `POST changes/{id}/reject` (`{preview?, comment?}`), `POST changes/{id}/withdraw` (`{reason?}`), `POST changes/{id}/reassign` (`{to, comment?}`: the session's principal, a named approver who has not decided, passes its place to the principal `to`; STD-LGS-041 since BPA 1.0-rc12) (mutations). The approver is the session's principal with its role and authentication level; a body that names `approver`, `decision`, `principal`, `roles` or another member of the execution context is refused (STD-CTX-002).
- **Response:** the view of the pending change (`DAT-PendingChange`; `{items}` for the list). A read brings the pending change up to date first: an expired one answers `expired`, one whose bases moved `invalidated` (STD-TXN-060). The final approval applies the change in a new process of the kernel with the requester as initiator, and the answer carries the commit.
- **Errors:** RFC 9457 problem details with `code` and `explanation`: `IAM.NOT_FOUND` for a pending change the caller may not read, `IAM.DENIED` for a decision the caller may not make or is not eligible for (STD-LGS-041, -042, with the details of the refusal), `IAM.DELEGATION_EXPIRED`, `TXN.HEAD_MOVED` for a decision on a pending change that changed meanwhile, `LOGIC.PARAMETER_FORBIDDEN`.
- **Idempotency:** no `Idempotency-Key` yet (open item of PH-2 step 4). A decision is a compare-and-set on the pending change, a principal decides once per pending change (STD-LGS-042), and final states never change, so a repeated decision is refused and changes nothing.
- **Authorization:** the requester of a pending change may read and withdraw it. Anyone else needs, on every object its requirements name and on the target branch, the `read` action to read it and the `approve` action to decide on it: the scopes of the credential first (STD-ISA-005), then the policy set of the branch decided by the kernel (default deny; a denial is written to the security log). The list leaves out what the caller may not read. Whether the approver is eligible for the requirements is the kernel's decision (STD-LGS-041, -042).
- **Satisfies:** FR-FLOW-042, FR-FLOW-043, FR-FLOW-044, FR-FLOW-045

### IF-NOD-027 — Work endpoints
- **Kind:** HTTP endpoint
- **Phase note:** Addition of PH-2 step 4, part 4d (DEC-101): the kernel's operations on tasks, work queues, due dates, service levels and delegations on the Server. BPA 1.0-rc9 has no UBTP request kind for them, so they are a route group of the REST facade.
- **Caller → Callee:** external client → NOD
- **Request:** under `/api/v1/work/{vae}`: `GET inbox`, `GET tasks`, `GET tasks/item`, `GET tasks/history`, `GET queues`, `GET queues/item`, `POST due-date`, `GET sla`, `GET delegations` (reads); `POST tasks`, `POST tasks/claim`, `POST tasks/release`, `POST tasks/complete`, `POST tasks/reassign`, `POST tasks/cancel`, `POST queues`, `POST delegations`, `POST delegations/revoke` (mutations). The input of the host operation is the query string of a `GET` and the JSON body of a `POST`; a transition names the version of the task it was decided on (`base`). The members of the execution context are refused (STD-CTX-002), except `on_behalf_of` on a claim and a completion, which the kernel accepts only with a delegation in force that covers the task (DSN-DVM-745).
- **Response:** the result of the host operation as JSON (a task, a queue, a delegation, `{items}` for a listing, the inbox with its sources and counts, the attainment per queue for `sla`)
- **Errors:** RFC 9457 problem details with `code` and `explanation`: `IAM.NOT_FOUND` for a principal who may not see tasks, `IAM.DENIED`, `IAM.DELEGATION_EXPIRED`, `TXN.HEAD_MOVED` for a transition on an outdated `base`, `FLOW.TRANSITION_NOT_ALLOWED`, `TXN.ALREADY_EXISTS` for a repeated creation under the same `task_id`, `LOGIC.PARAMETER_FORBIDDEN`.
- **Idempotency:** no `Idempotency-Key` (open item of PH-2 step 4): a transition with `base` succeeds once and its repetition fails on the state of the task; a creation is repeatable when the request names its `task_id`.
- **Authorization:** the permission of the route when the credential is scoped (`task.read`, `task.create`, `task.work`, `task.reassign`, `queue.define`, `delegation.read`, `delegation.write`; STD-ISA-005); then the policy set of `main`, decided by the kernel: `read` on the class `Task` (`WorkQueue` for the queue routes); then the kernel's rule of the operation: eligibility for a claim, the owner for a release and a completion, a supervisor of the queue or the creator for a reassignment and a cancellation. A principal records, revokes and lists its own delegations; a scoped credential with `delegation.admin` does so for any principal (the listing of an access review, FR-FLOW-093). A mutation is a recorded process of the principal (channel `api`). The leader of a VAE applies the due work timers on every tick (DSN-NOD-227, -231): overdue marks and the steps of escalation chains, each once.
- **Satisfies:** FR-FLOW-051, FR-FLOW-052, FR-FLOW-053, FR-FLOW-054, FR-FLOW-081, FR-FLOW-082, FR-FLOW-083, FR-FLOW-091, FR-FLOW-092, FR-FLOW-093

## Identity endpoints

### IF-NOD-030 — OIDC and SAML
- **Kind:** HTTP endpoint
- **Caller → Callee:** browser ↔ NOD ↔ IdP
- **Request:** `/auth/{tenant}/oidc/login`, `/callback`; `/auth/{tenant}/saml/login`, `/acs`, `/metadata`
- **Response:** session cookie or token
- **Errors:** `IAM.DENIED`
- **Idempotency:** state and nonce single-use.
- **Authorization:** IdP assertion.
- **Satisfies:** FR-IAM-021, FR-IAM-022

### IF-NOD-031 — SCIM 2.0
- **Kind:** HTTP endpoint
- **Caller → Callee:** IdP → NOD
- **Request:** `/scim/v2/{tenant}/Users`, `/Groups` (RFC 7644)
- **Response:** SCIM resources
- **Errors:** SCIM error schema
- **Idempotency:** `externalId` matching.
- **Authorization:** SCIM bearer token per tenant.
- **Satisfies:** FR-IAM-071

### IF-NOD-032 — OAuth authorization server
- **Kind:** HTTP endpoint
- **Caller → Callee:** client → NOD
- **Request:** `/oauth/{tenant}/authorize`, `/token`, `/revoke`, `/.well-known/oauth-authorization-server`
- **Response:** tokens per OAuth 2.1
- **Errors:** OAuth error codes
- **Idempotency:** codes single-use.
- **Authorization:** client credentials or user consent.
- **Satisfies:** FR-INT-081, FR-IAM-104

## Files and sync

### IF-NOD-040 — Resumable upload (HTTP)
- **Kind:** HTTP endpoint
- **Caller → Callee:** client → NOD
- **Request:** tus 1.0 protocol at `/files/{vae}/uploads`
- **Response:** upload URL, offsets, final content ID
- **Errors:** `413`, quota errors
- **Idempotency:** offsets.
- **Authorization:** write on the target field.
- **Satisfies:** FR-FILE-011, FR-FILE-012

### IF-NOD-041 — Signed download
- **Kind:** HTTP endpoint
- **Caller → Callee:** client → NOD
- **Request:** `GET /files/{token}` with range support
- **Response:** decrypted bytes
- **Errors:** `403` expired or invalid
- **Idempotency:** pure.
- **Authorization:** signed token bound to principal and version.
- **Satisfies:** FR-FILE-011

## Worker protocol

### IF-NOD-050 — `worker.lease`
- **Kind:** UBTP message
- **Caller → Callee:** Worker → NOD
- **Request:** `{ capabilities, max_jobs }`
- **Response:** `{ jobs: [{ job_id, lease_token, asset_hash, inputs_ref, budget }] }`
- **Errors:** `IAM.DENIED` (quarantined)
- **Idempotency:** leases expire.
- **Authorization:** worker principal.
- **Satisfies:** FR-EVT-061, FR-EVT-062

### IF-NOD-051 — `worker.result`
- **Kind:** UBTP message
- **Caller → Callee:** Worker → NOD
- **Request:** `{ job_id, lease_token, outputs, input_hash, output_hash, journal_ref, metering }`
- **Response:** `{ accepted, commit_id? }`
- **Errors:** `TXN.HEAD_MOVED` (fencing), `LOGIC.UNVERIFIED_ASSET`
- **Idempotency:** by `(job_id, lease_token)`.
- **Authorization:** worker principal and lease.
- **Satisfies:** FR-EVT-063, CTR-070

## Admin and fleet

### IF-NOD-060 — `node.register` and `node.health`
- **Kind:** HTTP endpoint
- **Caller → Callee:** CTL → NOD admin endpoint
- **Request:** registration token / —
- **Response:** node identity and version / health report
- **Errors:** `401`
- **Idempotency:** registration keyed by node ID.
- **Authorization:** mTLS CTL identity.
- **Satisfies:** CTR-050, FR-OPS-081

### IF-NOD-061 — `config.apply`
- **Kind:** HTTP endpoint
- **Caller → Callee:** CTL → NOD
- **Request:** `{ config_version, document, signature }`
- **Response:** `{ applied, restart_required_keys[] }`
- **Errors:** validation errors
- **Idempotency:** by config version.
- **Authorization:** mTLS CTL identity plus signed document.
- **Satisfies:** FR-OPS-091, FR-OPS-093

### IF-NOD-062 — `upgrade.step`
- **Kind:** HTTP endpoint
- **Caller → Callee:** CTL → NOD
- **Request:** `{ target_version, step: drain | stop | start | verify | rollback }`
- **Response:** step status
- **Errors:** step failure details
- **Idempotency:** steps are idempotent.
- **Authorization:** mTLS CTL identity.
- **Satisfies:** FR-OPS-082, FR-OPS-031

### IF-NOD-063 — `tenant.*` lifecycle and migration
- **Kind:** HTTP endpoint
- **Caller → Callee:** CTL → NOD
- **Request:** `tenant.create`, `tenant.suspend`, `tenant.resume`, `tenant.archive`, `tenant.delete`, `tenant.migrate.{export|import|catchup|pause|cutover|retire}`
- **Response:** operation status
- **Errors:** `TXN.ALREADY_EXISTS`, `AUD.LEGAL_HOLD_ACTIVE`
- **Idempotency:** operation IDs.
- **Authorization:** mTLS CTL identity; deletion requires a signed approval from two CTL operators.
- **Satisfies:** FR-TEN-051, FR-TEN-052, FR-TEN-053, FR-TEN-072

### IF-NOD-064 — `usage.push` and heartbeat
- **Kind:** HTTP endpoint
- **Caller → Callee:** NOD → CTL
- **Request:** hash-chained usage records; heartbeat with version and health
- **Response:** acknowledgement with last accepted record
- **Errors:** chain mismatch
- **Idempotency:** record IDs.
- **Authorization:** mTLS node identity.
- **Satisfies:** FR-BILL-011, FR-BILL-012, CTR-051

### IF-NOD-065 — Replay and backfill operator routes
- **Kind:** HTTP endpoint
- **Phase note:** Addition of PH-2 step 6, part 6e (DEC-105). BPA 1.0-rc10 has no clause on the replay of events to a subscription or on the backfill of a projection.
- **Caller → Callee:** operator → NOD
- **Request:** in the operator API under `/api/v1/admin`, for a VAE: `POST events/replay { subscription, branch?, from?, to?, from_cseq?, to_cseq?, types?, replay_id?, after?, limit? }`; `POST projections/backfill { name, branch?, chunk?, steps?, restart? }`; `GET projections/backfill?name=`; `GET projections/build` and `PUT projections/build { mode }`
- **Response:** the replay answers `{ replay_id, subscription, branch, events, matched, deliveries }` and, when `limit` ended the read, `next_after` to continue the same replay; the backfill routes answer with the result of IF-DVM-063
- **Errors:** RFC 9457 problem details: `IAM.NOT_FOUND`, `MODEL.INVALID_VALUE`
- **Idempotency:** the delivery job, its dedupe key and the process of a delivery are derived from `(replay, subscription, event)`: an event is delivered once per replay however often the request is repeated, and a new `replay_id` delivers it again. A backfill request runs a bounded number of chunks and is repeated until `done`.
- **Authorization:** operator credential of the tenant; a replay is audited as `admin.events_replay`. The deliveries run as processes of the subscription's service principal with `replay: true` in the trigger; the kernel makes no connector call in them unless the policy of the subscription has `replay_effects: true`.
- **Satisfies:** FR-EVT-071, FR-EVT-072, FR-EVT-073

### IF-NOD-066 — Genesis Buks as installation records
- **Kind:** library API
- **Phase note:** Addition of PH-2 step 7c (DEC-107, DEC-108). BPA 1.0-rc11 defines the registry of installed Buks as objects of the genesis class `BukInstallation` (STD-PKG-004, -020); the platform class `Buk` of the PH-1 `system` Buk is withdrawn from its manifest (`system` 0.2.0).
- **Caller → Callee:** NOD bootstrap → DVM
- **Request:** `genesis::install(vae, buk)` for every embedded genesis Buk: verify the publisher's signature, declare the classes the VAE lacks, then `buk_genesis` (IF-DVM-072) with the content hash of the manifest as the archive root
- **Response:** `{ buk, version, status }` with `installed` or `present`; the records answer the generic object routes and queries of the class `BukInstallation` (`GET /api/v1/{tenant}/BukInstallation`, UBTP `query { from: "BukInstallation" }`), the slugs are `buk-system` and `buk-ontology`
- **Errors:** `PKG.SIGNATURE_INVALID` (nothing is written), `PKG.NAMESPACE_VIOLATION`, `PKG.MANIFEST_INVALID` (another version is recorded)
- **Idempotency:** a record of the same content hash is left as it is; an interrupted bootstrap completes (FR-PKG-072). A VAE bootstrapped before this step keeps its `Buk` objects as history and receives the records at its next start.
- **Authorization:** the platform; the genesis Buks keep their PH-1 form (a signed manifest of classes) until STD-PKG-032 makes them archives.
- **Satisfies:** FR-PKG-071, FR-PKG-072

### IF-NOD-067 — Package operator routes: trust and verification
- **Kind:** HTTP endpoint
- **Phase note:** Addition of PH-2 step 22b (DEC-111; DEC-109 item 5; findings FG-3 and PK-11 of `verify/reports/ph2-7/`). BPA 1.0-rc11 has no UBTP request kind for the package operations, so they are routes of the operator API (`crates/ubos-node/src/buks.rs`).
- **Caller → Callee:** operator → NOD
- **Request:** in the operator API under `/api/v1/admin`, for a VAE (`?vae=`, the default VAE without it): `GET buks/trust` (query `role?`); `POST buks/trust { did, role? }` with a DID document `{ id, keys }` and the role `publisher` (default) or `verifier`; `POST buks/verify { archive, previous?, dependencies?, publishers? }`. The request names no signer: a body with `signer`, `principal`, `grants` or another member of the execution context is refused (STD-CTX-002), as is a member the operation does not take.
- **Response:** `GET buks/trust`: `{ items }`, each `{ role, did }`; `POST buks/trust`: `{ did, role, keys }`; `POST buks/verify`: `{ record, verifier }` — the verification record of IF-DVM-070 (`DAT-PkgVerification`), made in a clean in-memory VAE that runs `l2` logic and signed by the node of the VAE with its own key (IF-DVM-073), and the DID document of that node. The node key is the key of the node's hierarchy on PostgreSQL (DSN-NOD-134) and, in the memory preset, a key made when the VAE is opened; it is never the public key of the conformance convention (STD-CONF-005).
- **Errors:** RFC 9457 problem details: `IAM.DENIED` (no administrator), `LOGIC.PARAMETER_FORBIDDEN`, `MODEL.INVALID_VALUE`. A check that fails is a finding of the record (`status: not_verified`), not an error.
- **Idempotency:** the same inputs give the same record at the same instant; `buk_trust` replaces the document of the DID.
- **Authorization:** an administrator's bearer token of the tenant (the `admin` role and, for a scoped credential, the `admin` scope), as on every operator route. Trust and verification are written to the tenant's security log (`admin.buk_trust`, `admin.buk_verify`) with the Buk, the root, the record and the caller, never the archive.
- **Satisfies:** FR-PKG-014, FR-PKG-061, FR-PKG-062, FR-PKG-063

### IF-NOD-068 — Package operator routes: staging and installed Buks
- **Kind:** HTTP endpoint
- **Phase note:** Addition of PH-2 step 22b (DEC-111): the Server route for the package operations that step 7 left open (`verify/reports/ph2-7/7c-packages.md` §4). The grants of a package operation computed from the policy set of the target are PH-3 (DEC-109 item 4, finding PK-12): until then the Server passes the kernel's permissions as held by the administrator.
- **Phase note:** PH-4 step 4 (DEC-141 item 3; finding X-3 of `verify/reports/ph4-4/README.md`): a request of `POST buks/install` or `POST buks/remove` that names no `loader` is staged again after its earlier staging has ended. The kernel names the loader branch `loader/{name}-{version}` and refuses one that exists (`TXN.ALREADY_EXISTS`, STD-PKG-020); the branch stays after a merge, so a reverted installation could be staged again only with another `loader` (STD-OBJ-013). The Server now does that itself: when the kernel refuses its loader branch and every change set staged on it (or on a branch the Server named after it) has ended — merged, rejected or abandoned — the Server stages on that name with `-2`, `-3`, … appended, the first that is free. A staging whose change set still waits is refused as before, and so is a `loader` that the request names and that exists. The kernel, UBTP `buk_install` and the standard are unchanged. Not changed either: the revert of an installation whose shipped objects have been changed since is refused with `VER.MERGE_CONFLICT` — an object the reverted merge created and that has changed since is a conflict of the revert (STD-VER-070), which never discards a later change; such a Buk is taken away by `POST buks/remove` (STD-PKG-040).
- **Caller → Callee:** operator → NOD
- **Request:** in the operator API under `/api/v1/admin`, for a VAE: `GET buks` (query `branch?`, `time?`, `commit?`, `tag?`); `GET buks/item` (query `buk`, `branch?`); `GET buks/origin` (query `class` or `object_id`, `branch?`); `POST buks/install { archive, with?, target?, change_set?, verifications?, loader? }`; `POST buks/remove { buk, target?, change_set?, loader? }`; `POST buks/configure { buk, values, branch? }`. An installation of a Buk that is installed on the target is an upgrade. The change set is then submitted, approved and merged through the versioning requests of UBTP (`mutate { change_set: { action: submit | approve | merge, id } }`, STD-PROTO-014), and `mutate { revert: { change_set } }` takes a merged installation back.
- **Response:** the results of IF-DVM-068, -069 and -071: `GET buks`: `{ buks }`; `GET buks/item`: the record with its `items`; `POST buks/install` and `POST buks/remove`: `{ buk, version, action, loader, change_set, plan, lock? }` with the action `install`, `upgrade` or `remove`, the plan (`DAT-PkgPlan`) and the open change set, whose identifier the Server makes when the request names none. Nothing of the target changes before the merge.
- **Errors:** RFC 9457 problem details with the codes of IF-DVM-069 and their HTTP status of STD-ERR-002: `PKG.NOT_VERIFIED` (409; on `main` and `release` without a record of the node or of a trusted verifier), `PKG.ARCHIVE_INVALID`, `PKG.SIGNATURE_INVALID`, `PKG.VALIDATION_FAILED` (422), `PKG.RESOLUTION_FAILED`, `PKG.DEPENDENTS_EXIST`, `TXN.ALREADY_EXISTS` (409), `IAM.NOT_FOUND`, `IAM.DENIED`, `LOGIC.PARAMETER_FORBIDDEN`, `MODEL.INVALID_VALUE`; `NOD.STORAGE_UNAVAILABLE` while the node is read-only.
- **Idempotency:** a staging is identified by its change set and its loader branch; repeated, it fails with `TXN.ALREADY_EXISTS`.
- **Authorization:** an administrator's bearer token of the tenant, as IF-NOD-067. The administrator is the principal of the staging and so the maker of the change set; the approver of the change set is another principal (STD-VER-021). The kernel's permission of the operation (`buk.install`, `buk.upgrade`, `buk.remove`; STD-PKG-022) is passed as held by the administrator. Stagings and configuration are written to the security log (`admin.buk_install`, `admin.buk_remove`, `admin.buk_configure`).
- **Satisfies:** FR-PKG-031, FR-PKG-032, FR-PKG-033, FR-PKG-034, FR-PKG-051

### IF-NOD-069 — Test clock and due work on request
- **Kind:** HTTP endpoint
- **Phase note:** The clock routes exist since PH-1 step 18b (DEC-079) and had no interface item. PH-2 step 22b (DEC-111) adds `run` and `POST clock/run`, so that a script which replays a period of business time sees the work of each instant applied when its request returns.
- **Phase note:** PH-3 part 4d (DEC-121): `run.timers.applied` and `run.timers.fired` count the work timers the node applied on the VAE from just before the clock of the request changed (at `POST clock/run`: from the start of the run) to the end of the run, whoever ticked. The leader's loop applies due work timers every second as well (DSN-NOD-227), so a timer that falls due with the new instant is applied by the loop or by the run, whichever comes first; the count of the ticks of the run alone differed between runs and between backends (the leave demonstration reported 46 timers in memory and 40 on PostgreSQL for the same outcomes; both now report 47). `timers.failed` lists the failures of the ticks of the run.
- **Phase note:** PH-3 step 6b (DEC-124; finding SV-8 of PH-2 step 22b): `set` takes an instant in any RFC 3339 form — an offset, fewer or no fraction digits — and the node keeps it in canonical form (UTC, six fraction digits); `now` of the answer is canonical. An instant finer than a microsecond and a text that is no RFC 3339 instant stay `MODEL.INVALID_VALUE`.
- **Caller → Callee:** operator → NOD (the `dev` preset)
- **Request:** in the operator API under `/api/v1/admin`, for a VAE: `GET clock`; `POST clock { set?, advance?, run?, rounds? }` with `set` an instant in canonical form (`2027-01-04T09:00:00.000000Z`) or `null` for the system clock, and `advance` as `<n>d|h|m|s`; `POST clock/run { rounds? }`. The clock is the clock of the node: every VAE's kernel clock, the became-effective timers, the work timers, the schedules and the event-log sweep follow it; sessions, leases and the job queue keep the system clock.
- **Response:** `{ now, test }`; a `POST clock` adds `pending` and `schedules_fired` of the VAE of the request. With `run: true`, and at `POST clock/run`, the due work of the VAE is run before the answer and reported as `run: { rounds, quiescent, timers: { applied, fired, failed }, schedules_fired, released, jobs_run, jobs_waiting }`: each round fires the became-effective timers, applies the work timers due at the clock (the due times and escalation steps of tasks, the `due` timers and resumptions of workflow instances; STD-TXN-090, -091; DSN-NOD-227, -231), evaluates the schedules (DSN-NOD-224…226), releases the outbox with the deliveries of the subscriptions (DSN-NOD-201) and runs every ready job (deliveries, port, bulk and schedule jobs; DEC-076), waiting for a job the background worker is running; rounds repeat while one did something, at most `rounds` times (50 by default). `quiescent` is `false` when the last round still did something or a job waits (the backoff of a failed attempt, a paused queue).
- **Errors:** RFC 9457 problem details: `LOGIC.NOT_AVAILABLE` (a `POST` outside the `dev` preset), `MODEL.INVALID_VALUE` (an instant that is not canonical, a negative advance: the clock only advances), `IAM.DENIED`
- **Idempotency:** setting the clock to the same instant and running the due work again change nothing: a timer is applied once, a slot fires once (DSN-NOD-224), a job has an identifier derived from its cause.
- **Authorization:** an administrator's bearer token of the tenant; a change of the clock is written to the security log (`admin.clock`).
- **Satisfies:** FR-EVT-041, FR-EVT-043, FR-EVT-044, FR-FLOW-081, FR-FLOW-082

## Generated Web UI (`/api/v1/ui/{vae}`)

The routes a web client that renders only what the Server tells it (DSN-WSP-001) needs: one answer per screen with the model, the data, the field states and the actions of the signed-in principal. Every answer carries `catalogue_version` — the widget catalogue its `widget` names come from (DSN-WSP-002; `1.0`: `text`, `number`, `decimal`, `date`, `instant`, `enum`, `reference`, and since PH-4 part 3d `principal` and `checkbox`; a client renders any other name read-only) — and `principals`, the display names of the principals the answer mentions. A request names its branch with `branch` (default `main`).

### IF-NOD-071 — UI session and navigation
- **Kind:** HTTP endpoint
- **Phase note:** Added in PH-3 step 5, part 5a (DEC-122): BPA 1.0 has no UBTP request kind for view payloads, so the Server exposes what the generated Web UI needs as the route group `/api/v1/ui/{vae}` of its REST facade; the group is generic and names no class of any Buk.
- **Phase note:** PH-3 part 5c (DEC-123): `navigation` leaves out the ports whose declaration says `ui: {hidden: true}` (IF-DVM-014); the `label` of a port is its `ui.label`, else its name.
- **Phase note:** PH-4 step 4 (DEC-140 item 3): the answer of `session` carries `roles` — every role of the principal, `role` first — when the principal holds several (DSN-NOD-109); for a principal with one role the answer is unchanged. The Web client shows the roles beside the name.
- **Caller → Callee:** web client → NOD
- **Request:** `GET /api/v1/ui` (no VAE: where the signed-in client works); under `/api/v1/ui/{vae}`: `GET session`; `GET navigation` with the query `branch?`.
- **Response:** `GET /api/v1/ui`: `{ tenant, principal, vaes }` — the tenant of the bearer token and its VAEs, the default VAE of the Server first (a principal belongs to a tenant, not to a VAE, so a sign-in does not name one). `session`: `{ vae, principal, principal_kind, role?, auth_level?, access }` with `access` the access mode of the VAE (`policy` or `open`). `navigation`: `{ branch, classes: [{ class, label, description?, namespace?, kind, read, create, ports: [{ name, label, kind, params, description? }] }] }` — the classes that are not abstract and that the principal may read or create at class level or of which the principal may read at least one object, each with the ports whose permission the principal holds at class level (DSN-WSP-101). A probe of the navigation writes no denial to the security log.
- **Errors:** RFC 9457 problem details: `IAM.DENIED` (no bearer token, or one that is not valid any more — `explanation.reason` says `bearer_required`, `invalid_token` or why the session ended; a credential scoped without `read`), `IAM.NOT_FOUND` (an unknown VAE, route or branch; an object the caller may not read), `LOGIC.PARAMETER_FORBIDDEN` (a request that names `principal`, `role` or another member of the execution context: identity comes from the session)
- **Idempotency:** reads; no state changes.
- **Authorization:** a bearer token of a sign-in (`POST /api/v1/identity/sign-in`, DEC-078) or a scoped credential with the scope `read`; every decision is taken by the policy set for the principal of the session under the access mode `policy` (DSN-DVM-820)
- **Satisfies:** FR-UX-021, FR-UX-011

### IF-NOD-072 — View payloads: detail, form, card and list
- **Kind:** HTTP endpoint
- **Phase note:** Added in PH-3 step 5, part 5a (DEC-122): BPA 1.0 has no UBTP request kind for view payloads, so the Server exposes what the generated Web UI needs as the route group `/api/v1/ui/{vae}` of its REST facade; the group is generic and names no class of any Buk.
- **Phase note:** PH-3 part 5c (DEC-123): the actions leave out the ports kept out of user interfaces and carry `label` (IF-DVM-014). The errors of the staged values of a form are reported at the fields they are about: a violated validation of the class gives one error per field its rule reads that the form holds (`errors[].field`), not one error of the whole form; a violation that names no field of the form stays an error with `field: null`. Each of `violations` carries `fields`.
- **Phase note:** PH-4 part 2b (DEC-138 item 5): `mode` is a mode of STD-CLS-023, with no alias: of an object `view` (the default), `edit`, `card` or `print`; of a class `create` (the form of a new object) or `list` (the default). The names `detail` and `form`, and a mode of an object asked of a class or the reverse, are `MODEL.INVALID_VALUE`. `fields` come in the order of their declaration; the columns of a list are the first of them (DSN-WSP-106). A field carries `default` where its declaration gives one.
- **Phase note:** PH-4 step 4 (DEC-141 item 2; finding X-2 of `verify/reports/ph4-4/README.md`): the view of a class — `mode` `list` or `create` — is answered only for a class the caller may use, by the rule of the navigation (IF-NOD-071): the caller may read the class or at least one of its objects, or create an object of it. For any other class the answer is `IAM.NOT_FOUND` (404), the same as for a class that does not exist; before, the list answered 200 with the columns and no row, and `create` a form whose fields were all read-only, so every signed-in principal could read the labels and descriptions of the fields of any class. A class the caller may read but not create still answers its read-only form.
- **Caller → Callee:** web client → NOD
- **Request:** `POST view { object?, class?, mode?, staged?, where?, order_by?, limit?, cursor?, device?, locale?, branch? }`. `object` is an object identifier or a `ubos://` address; `mode` is `detail` (default for an object), `form`, `card` or `list` (default for a class). `staged` holds the values a form has not yet saved. A list takes the predicate `where`, `order_by`, `limit` (50 by default, at most 200) and the `cursor` of the page before.
- **Response:** for an object or the form of a new object: the view payload of IF-DVM-014 — `{ class, mode, view, fields: [{ name, type, label, required, read_only, widget, description?, constraints?, masked? }], data, actions, permissions }` — read through the lenses of the class (STD-CLS-061), with `label` and `description` of the class, `title`, `slug` and `state` of the object, and `related`: for every value that names an object the principal may read, `{ object_id, class, label, slug, title, state? }`. Each action is `{ port, kind, available, callable, reason?, guards?, decision?, requires_approval?, params, description?, transition?, to? }`: `reason` is `state`, `permission`, `guard` or `decision`; a port whose decision requires an approval is `callable` and `requires_approval`. Guards are evaluated for the principal of the session. With `staged`, `errors: [{ field, code, severity, message }]` lists the errors of the staged values per field (DSN-WSP-104). For a list: `{ class, mode: "list", label, description?, view, fields, permissions, rows: [{ object_id, class, data, version_hash, state?, title, slug }], related, cursor? }` — the rows are the objects the principal may read, each with the fields the principal may see (DSN-WSP-106).
- **Errors:** RFC 9457 problem details: `IAM.DENIED` (no bearer token, or one that is not valid any more — `explanation.reason` says `bearer_required`, `invalid_token` or why the session ended; a credential scoped without `read`), `IAM.NOT_FOUND` (an unknown VAE, route or branch; an object the caller may not read), `LOGIC.PARAMETER_FORBIDDEN` (a request that names `principal`, `role` or another member of the execution context: identity comes from the session), `MODEL.INVALID_VALUE` (an unknown mode, a request that names neither an object nor a class), `QRY.INVALID` (a predicate or ordering that is not valid)
- **Idempotency:** reads; no state changes.
- **Authorization:** a bearer token of a sign-in (`POST /api/v1/identity/sign-in`, DEC-078) or a scoped credential with the scope `read`; every decision is taken by the policy set for the principal of the session under the access mode `policy` (DSN-DVM-820)
- **Satisfies:** FR-UX-011, FR-UX-012, FR-UX-013, FR-UX-031, FR-UX-032, FR-UX-033

### IF-NOD-073 — Inbox
- **Kind:** HTTP endpoint
- **Phase note:** Added in PH-3 step 5, part 5a (DEC-122): BPA 1.0 has no UBTP request kind for view payloads, so the Server exposes what the generated Web UI needs as the route group `/api/v1/ui/{vae}` of its REST facade; the group is generic and names no class of any Buk.
- **Phase note:** PH-3 part 5c (DEC-123): an item of `approvals` carries `reassignable: true` when a requirement names the principal, who may then pass the place on (IF-NOD-079); the client offers the reassignment only there.
- **Phase note:** DEC-135 (defects D-1 and D-2 of the checklist rehearsal): the rejection and the withdrawal of a pending change leave the object of its port as it is (STD-TXN-060), so a package whose objects follow the decision names the ports a person uses instead. The declaration of a port may carry the presentation hint `ui: {approval: {object?, reject?, withdraw?}}` (a member of `ui` that BPA 1.0 keeps as given, STD-CLS-003): the approval the port asks for is refused by the port `reject` and taken back by the port `withdraw` of the object that the field `object` of the target names — of the target itself without `object`. A subject of `approvals` and `requested` whose port carries the hint has `instead: { reject?, withdraw? }`, each `{ object_id, port, label, title?, available, params }` as IF-NOD-075 reports the port to the caller (`params` is the number of its parameters); a port the caller cannot see is left out. A client offers these ports, executed by IF-NOD-076, in place of `…/reject` and `…/withdraw` of the pending change, and offers neither where `instead` names no port the caller can call. The pending-change routes themselves are unchanged. The route group still names no class of any Buk.
- **Caller → Callee:** web client → NOD
- **Request:** `GET inbox` with the query `limit?`, `branch?`.
- **Response:** `{ principal, tasks, approvals, requested, counts: { tasks, approvals, requested, overdue } }`. `tasks` are the tasks of the principal's inbox (FR-FLOW-054; none for a principal who may not read tasks). `approvals` are the pending changes that wait for the principal's approval: those whose requirements name the principal, and those with an unnamed requirement the principal is permitted to approve; the initiator is never listed for the own change. `requested` are the pending changes the principal initiated. Each is `{ pending_change_id, state, target_branch, initiator, requested_at, expires_at, approvals, reassignments, subjects: [{ step, port?, port_label?, count, principals?, roles?, object_id?, card? }] }` with `card` the card view payload of the subject as the principal may see it (DSN-WSP-112). The decisions are those of the pending-change routes: `POST /api/v1/pending/{vae}/changes/{id}/approve`, `…/reject`, `…/reassign`, `…/withdraw`; the task transitions are those of the work routes.
- **Errors:** RFC 9457 problem details: `IAM.DENIED` (no bearer token, or one that is not valid any more — `explanation.reason` says `bearer_required`, `invalid_token` or why the session ended; a credential scoped without `read`), `IAM.NOT_FOUND` (an unknown VAE, route or branch; an object the caller may not read), `LOGIC.PARAMETER_FORBIDDEN` (a request that names `principal`, `role` or another member of the execution context: identity comes from the session)
- **Idempotency:** reads; no state changes.
- **Authorization:** a bearer token of a sign-in (`POST /api/v1/identity/sign-in`, DEC-078) or a scoped credential with the scope `read`; every decision is taken by the policy set for the principal of the session under the access mode `policy` (DSN-DVM-820)
- **Satisfies:** FR-FLOW-053, FR-FLOW-054

### IF-NOD-074 — Object history
- **Kind:** HTTP endpoint
- **Phase note:** Added in PH-3 step 5, part 5a (DEC-122): BPA 1.0 has no UBTP request kind for view payloads, so the Server exposes what the generated Web UI needs as the route group `/api/v1/ui/{vae}` of its REST facade; the group is generic and names no class of any Buk.
- **Phase note:** PH-3 part 5c (DEC-123): the approvals of a pending change are also shown at the commits of the workflow instances its application started (STD-ISA-056, DSN-DVM-551): a commit of a step of such an instance carries the approval evidence of the pending change (`approvals`, each with the instance it reached the commit through), so the history of an object a workflow changed after an approval names who approved. The kernel keeps the evidence with the instance when the applying commit creates it and puts it into the reason (`why.approvals`) of the audit records of the instance's commits, where the process of the step is recorded (under a Server). BPA 1.0-rc12 defines the evidence for the applying commit only (STD-LGS-043): a clause for 1.0-rc13.
- **Caller → Callee:** web client → NOD
- **Request:** `GET history` with the query `object` (an identifier or a `ubos://` address) and `branch?`.
- **Response:** `{ object_id, class, label, title, slug, state?, items: [{ at, commit_id, by, on_behalf_of?, op, changes?: [{ field, label, path, type, widget, old?, new? }], state?: { from, to }, valid?, message?, reason?, approvals?: [{ approver, decision, at }], channel? }], segments, cursor? }` — the audit trail of the object in commit order (FR-AUD-011) as a timeline: who, when, what and why of each change, the approvals of the pending change a commit applied (STD-LGS-043), and the valid-time segments of the object (DSN-WSP-108). A change of a field the principal may not see is left out; of a masked field only that it changed.
- **Errors:** RFC 9457 problem details: `IAM.DENIED` (no bearer token, or one that is not valid any more — `explanation.reason` says `bearer_required`, `invalid_token` or why the session ended; a credential scoped without `read`), `IAM.NOT_FOUND` (an unknown VAE, route or branch; an object the caller may not read), `LOGIC.PARAMETER_FORBIDDEN` (a request that names `principal`, `role` or another member of the execution context: identity comes from the session) — an object whose history the principal may not read (`read_history`) answers `IAM.NOT_FOUND`
- **Idempotency:** reads; no state changes.
- **Authorization:** a bearer token of a sign-in (`POST /api/v1/identity/sign-in`, DEC-078) or a scoped credential with the scope `read`; every decision is taken by the policy set for the principal of the session under the access mode `policy` (DSN-DVM-820)
- **Satisfies:** FR-UX-051, FR-AUD-011

### IF-NOD-075 — Port form and live validation
- **Kind:** HTTP endpoint
- **Phase note:** Added in PH-3 step 5, part 5a (DEC-122): BPA 1.0 has no UBTP request kind for view payloads, so the Server exposes what the generated Web UI needs as the route group `/api/v1/ui/{vae}` of its REST facade; the group is generic and names no class of any Buk.
- **Phase note:** PH-3 part 5c (DEC-123): a port kept out of user interfaces (`ui: {hidden: true}`, IF-DVM-014) has no form: `IAM.NOT_FOUND`. `port_label` is the `ui.label` of the port, else its name.
- **Phase note:** PH-4 part 2b (DEC-138, D-5 of DEC-135): a parameter whose declaration gives a default carries it as `default` in `fields`; the form starts from it and sends it (DSN-WSP-104).
- **Phase note:** PH-4 part 2f (DEC-139 item 1): the declaration of a port may carry the presentation hint `ui: {defaults: {<parameter>: <value>}}` (a member of `ui` that BPA 1.0 keeps as given, STD-CLS-003, and an annotation of the port, STD-CLS-050), because a `default` added to an existing parameter is a breaking change of the class under BPA 1.0. A parameter that declares no default and is named there carries that value as `default` in `fields`; a declared default stays, and a name that is no parameter gives nothing. The value is the starting value of the form only: `errors` are those of the declaration, so a required parameter that was not sent is still reported. The route group names no class of any Buk.
- **Phase note:** PH-4 part 3d (DEC-138 items 8 and 10): three more presentation hints of a port, all members of `ui` that BPA 1.0 keeps as given (STD-CLS-003) and annotations of the port (STD-CLS-050). (1) In `ui.defaults` the word `today` named for a parameter of the type `date` gives the date of the clock of the VAE in UTC as its `default`; no date is written `today`, and for a parameter of another type the word is a value like any other. (2) `ui: {widgets: {<parameter>: <widget>}}` names a widget of the catalogue for a parameter; the Server takes a name the catalogue has for the type of the parameter — `principal` for `text`: a text that holds a principal — and ignores every other, so the parameter keeps the widget of its type. With `params`, a value of a parameter with the widget `principal` that is not a DID is `MODEL.INVALID_VALUE` at that field; the people to choose from are those of IF-NOD-079. (3) `ui: {result: {fields: [{name, label?, type?, widget?}]}}` declares the shape of the records of the result; the answer carries them as `result_fields: [{ name, type, label, widget, description?, constraints?, read_only: true }]` — `type` defaults to `text`, `label` to the name, `widget` to the widget of the type. The Server does not compare a result with the shape: it is a hint for the client that shows the result (DSN-WSP-107). The route group names no class of any Buk.
- **Caller → Callee:** web client → NOD
- **Request:** `POST port { object, port, params?, branch? }`.
- **Response:** `{ object_id, class, label, title, port, port_label, kind, description?, fields, available, reason?, guards?, decision?, requires_approval? }` with `fields` the parameters of the port as form fields (name, type, label, required, widget, constraints, description). With `params`, `errors: [{ field, code, severity, message }]` lists per field what the declaration of the port refuses: a required parameter that is missing (`MODEL.CONSTRAINT_VIOLATED`), a value that is not of the declared type (`MODEL.INVALID_VALUE`), a value outside `allowed_values`, `min`, `max` or `max_length`, a parameter the port does not declare. Nothing is executed (DSN-WSP-104).
- **Errors:** RFC 9457 problem details: `IAM.DENIED` (no bearer token, or one that is not valid any more — `explanation.reason` says `bearer_required`, `invalid_token` or why the session ended; a credential scoped without `read`), `IAM.NOT_FOUND` (an unknown VAE, route or branch; an object the caller may not read), `LOGIC.PARAMETER_FORBIDDEN` (a request that names `principal`, `role` or another member of the execution context: identity comes from the session) — a port the object does not have, or that the principal is not permitted, answers `IAM.NOT_FOUND`
- **Idempotency:** reads; no state changes.
- **Authorization:** a bearer token of a sign-in (`POST /api/v1/identity/sign-in`, DEC-078) or a scoped credential with the scope `read`; every decision is taken by the policy set for the principal of the session under the access mode `policy` (DSN-DVM-820)
- **Satisfies:** FR-UX-031, FR-UX-033

### IF-NOD-076 — Port execution with per-field errors
- **Kind:** HTTP endpoint
- **Phase note:** Added in PH-3 step 5, part 5a (DEC-122): BPA 1.0 has no UBTP request kind for view payloads, so the Server exposes what the generated Web UI needs as the route group `/api/v1/ui/{vae}` of its REST facade; the group is generic and names no class of any Buk.
- **Phase note:** PH-3 part 5c (DEC-123): a refusal of the kernel or of the logic of the port is reported at the parameters it names, one error per parameter (`errors[].field`): the members `field`, `parameter`, `path` or `fields` of the details of the refusal (a `fail` of the logic states them in its `details`); the violations a refused commit lists, each at the fields the rule of the violated validation reads; a single violated validation named by the refusal likewise. Only parameters of the form are named; a refusal that names none stays one error with `field: null`. The other members of the details stay in `explanation`. A port kept out of user interfaces is not executed through this route (`IAM.NOT_FOUND`); the facade and UBTP run it as before.
- **Phase note:** PH-4 part 3d (DEC-138 item 10): the answer of an executed port also carries `related` — for every text of its result that is an object identifier or a `ubos://` address and names an object the principal may read, `{ object_id, class, label, slug, title, state? }` as in a view payload (IF-NOD-072), at most 500 objects of one result — beside `principals`, the display names of the principals it mentions. A client shows such a value as a link with the title of the object and a principal by name. An object the principal may not read is left out, without a denial in the security log.
- **Caller → Callee:** web client → NOD
- **Request:** `POST execute { object, port, params?, branch? }`.
- **Response:** `200 { result, replayed, … }` — the answer of the port as the `mutate` of the facade gives it; `202` with `pending: { pending_change_id, … }` when the rules require an approval and the call is stored as a pending change (STD-TXN-060).
- **Errors:** RFC 9457 problem details with the member `errors: [{ field, code, severity, message }]`: `422` with the errors of IF-NOD-075 when the parameters do not fit the declaration (the port is not called); the refusal of the kernel or of the logic of the port (`LOGIC.GUARD_FAILED`, `LOGIC.PORT_FAILED`, `MODEL.CONSTRAINT_VIOLATED`, `IAM.DENIED`, `TXN.CONFLICT`, …) with one error whose `field` is `null` unless the refusal names a parameter; `IAM.NOT_FOUND` for a port or an object the principal may not use
- **Idempotency:** as the `mutate` of the facade: the header `Idempotency-Key` makes a repeated call answer the first result (`replayed: true`).
- **Authorization:** as IF-NOD-071, with a scope that admits mutations; the permission of the port, its guards and the approval rules are decided by the kernel for the principal of the session
- **Satisfies:** FR-UX-031, FR-UX-033, FR-FLOW-024

### IF-NOD-077 — Saving the form of an object
- **Kind:** HTTP endpoint
- **Phase note:** Added in PH-3 step 5, part 5a (DEC-122): BPA 1.0 has no UBTP request kind for view payloads, so the Server exposes what the generated Web UI needs as the route group `/api/v1/ui/{vae}` of its REST facade; the group is generic and names no class of any Buk.
- **Phase note:** PH-3 part 5c (DEC-123): the refusal of the commit is reported at the fields it names, as IF-NOD-076 does for a port — a violated validation at the fields its rule reads — and with `field: null` only when it names none; the status and the code are those of the refusal.
- **Phase note:** PH-3 step 6b (DEC-124; findings O-3 and O-6 of PH-3 step 5): a new object is named by the key of its class: without `slug` in the request, the slug is the value of the first key of the class that is one field with a text or whole-number value (`keys`, STD-CLS-001), in lower case with every run of other characters as one `-`, at most 63 characters; an object of a class without such a key is named by its identifier. So an object made in a form is addressed as `ubos://<vae>/<Class>/<key>`, the name logic uses. An error of `errors` carries `details`: the members of the details of the refusal with a text, number or boolean value, other than those that say where it applies (`field`, `fields`, `parameter`, `path`, `class`) or repeat the error (`message`, `code`, `severity`, `rule`, `name`, `violations`); a client shows them with the message. The same holds for the errors of IF-NOD-076.
- **Caller → Callee:** web client → NOD
- **Request:** `POST save { class?, object?, staged, slug?, base?, message?, branch? }` — `class` for a new object, `object` for the change of one; `staged` the values of the form (`null` clears a field); `base` the version the form was read at (default: the current version).
- **Response:** `{ saved: true, object_id, class, commits }` — one commit of the principal: a new object with the staged values (its slug is `slug`, else its identifier), or the object with the staged values over its stored ones.
- **Errors:** RFC 9457 problem details with the member `errors`: `422 MODEL.CONSTRAINT_VIOLATED` with the errors of the staged values per field as the form reports them (IF-NOD-072), including a value for a field the principal does not see or may not write — nothing is written; the refusal of the commit (`IAM.DENIED`, `TXN.CONFLICT`, `MODEL.CONSTRAINT_VIOLATED`, `LOGIC.GUARD_FAILED`) with one error of the whole form
- **Idempotency:** not idempotent for a new object without `slug` (each call creates one); an update on a `base` that is no longer current answers `TXN.CONFLICT`.
- **Authorization:** as IF-NOD-076; the commit is decided by the policy set (`create`, `update` and the field rules of the class)
- **Satisfies:** FR-UX-031, FR-UX-012

### IF-NOD-078 — Static files of the web client
- **Kind:** HTTP endpoint
- **Phase note:** Added in PH-3 step 5, part 5a (DEC-122): BPA 1.0 has no UBTP request kind for view payloads, so the Server exposes what the generated Web UI needs as the route group `/api/v1/ui/{vae}` of its REST facade; the group is generic and names no class of any Buk.
- **Caller → Callee:** web client → NOD
- **Request:** `GET /app/` and `GET /app/{path}`; `GET /` and `GET /app` redirect to `/app/` (`303`). The files are those of the directory `server.web_root` (`ubos-server --web DIR` in the dev mode): the built client of `clients/web`.
- **Response:** the file with its media type; `Cache-Control: no-cache` for `index.html` and `public, max-age=31536000, immutable` for the fingerprinted files under `assets/`; `X-Content-Type-Options: nosniff` and a content security policy that admits only the origin itself (`default-src 'self'`, no framing). A path without a file extension that names no file answers `index.html`, so that an address of the client's own router loads the client.
- **Errors:** `404` when no directory is configured, for a file that does not exist, for a hidden file and for a path that leaves the directory
- **Idempotency:** reads; no state changes.
- **Authorization:** none: the files hold no data; every request of the client carries the bearer token of its sign-in (DEC-078: no cookie)
- **Satisfies:** FR-UX-011

### IF-NOD-079 — People an approval can be passed on to
- **Kind:** HTTP endpoint
- **Phase note:** Added in PH-3 part 5c (DEC-123): the inbox of the generated Web UI asked for the identifier of the person an approval is passed on to (finding of the browser check of part 5b). The route belongs to the group `/api/v1/ui/{vae}` of IF-NOD-071 and names no class of any Buk.
- **Phase note:** PH-4 part 3d (DEC-138 item 8): the same route also answers the people a parameter of a port can name. `GET candidates` with the query `object`, `port` and `parameter` (and no `pending_change`) answers `{ object_id, port, parameter, items: [{ principal, name }] }`: the active human principals of the tenant, in the order of their names, whom the policy set permits to `read` the object of the port — who is named on an object must see it — at most 200. It is answered only to a principal who may fill in the form: the port is one of IF-NOD-075 for the caller and not refused for its permission, and the parameter has the widget `principal` there; an unknown or hidden port, a port the caller is not permitted, and a parameter that picks no person are `IAM.NOT_FOUND`, so nobody else learns the names of the directory. The Server does not check that a principal sent for such a parameter is one of the list: what the port accepts is decided by its logic.
- **Caller → Callee:** web client → NOD
- **Request:** `GET candidates` with the query `pending_change` (the identifier of a pending change) and `branch?`.
- **Response:** `{ pending_change_id, items: [{ principal, name }] }` — the active human principals of the tenant, in the order of their names, whom the policy set permits to `read` and to `approve` what the pending change asks for, without the caller, the initiator, the makers and those who already decided; at most 200. The reassignment itself is the route of pending changes (`POST /api/v1/pending/{vae}/changes/{id}/reassign { to }`, IF-DVM-028; STD-LGS-041), which decides whether it is allowed.
- **Errors:** RFC 9457 problem details: `IAM.DENIED` (no bearer token, or one that is not valid any more), `IAM.NOT_FOUND` (an unknown VAE or pending change; a pending change that is not pending, or that does not wait for the caller as an approver one of its requirements names), `MODEL.INVALID_VALUE` (no pending change named)
- **Idempotency:** reads; no state changes.
- **Authorization:** as IF-NOD-071; the pending change must wait for the principal of the session as a named approver — nobody else learns who could decide it. The names are those of the tenant's directory.
- **Satisfies:** FR-FLOW-053, FR-UX-033

## Operator CLI (`ubos-node`)

### IF-NOD-070 — Operator commands
- **Kind:** CLI command
- **Caller → Callee:** operator → NOD
- **Request:** `ubos-node init | start | check-config | migrate | backup | restore --pitr <time> | verify <what> | rebuild <what> | diag bundle | jobs <list|retry|cancel> | tenant <create|export|import> | keys rotate`
- **Response:** human-readable and `--json` output
- **Errors:** non-zero exit with error code
- **Idempotency:** per command, documented.
- **Authorization:** local operator access; tenant data commands require a tenant administrator token.
- **Satisfies:** NR-OPER-001, NR-OPER-004, FR-OPS-053
- **Phase note:** PH-3 step 6, part 6a (DEC-124): the single-node Server binary is `ubos-server`. Beside `bootstrap`, `check-config`, `config-schema`, `migrate`, `backup base|point|list|prune`, `restore`, `verify`, `diagnostics`, `upgrade --binary NEW [--service UNIT]` and `version` of PH-1, it has `drill [--point NAME] [--work DIR] [--port N] [--pg-bin DIR] [--keep]`, `drill --public-key`, `drill --check REPORT [--key HEX]` (DSN-NOD-622), `upgrade --status` and `upgrade --clear` (DSN-NOD-635), `backup list --heads` and `metrics-catalogue` (DSN-NOD-617). Exit status: 0 success; 1 a failed command; 2 a configuration that is refused (DSN-NOD-607); 3 a node that does not start because an upgrade did not complete (DSN-NOD-635). Also satisfies FR-OPS-014, FR-OPS-023 and FR-OPS-034.

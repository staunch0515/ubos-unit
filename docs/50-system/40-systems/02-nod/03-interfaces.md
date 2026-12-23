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
- **Caller → Callee:** operator → NOD (the `dev` preset)
- **Request:** in the operator API under `/api/v1/admin`, for a VAE: `GET clock`; `POST clock { set?, advance?, run?, rounds? }` with `set` an instant in canonical form (`2027-01-04T09:00:00.000000Z`) or `null` for the system clock, and `advance` as `<n>d|h|m|s`; `POST clock/run { rounds? }`. The clock is the clock of the node: every VAE's kernel clock, the became-effective timers, the work timers, the schedules and the event-log sweep follow it; sessions, leases and the job queue keep the system clock.
- **Response:** `{ now, test }`; a `POST clock` adds `pending` and `schedules_fired` of the VAE of the request. With `run: true`, and at `POST clock/run`, the due work of the VAE is run before the answer and reported as `run: { rounds, quiescent, timers: { applied, fired, failed }, schedules_fired, released, jobs_run, jobs_waiting }`: each round fires the became-effective timers, applies the work timers due at the clock (the due times and escalation steps of tasks, the `due` timers and resumptions of workflow instances; STD-TXN-090, -091; DSN-NOD-227, -231), evaluates the schedules (DSN-NOD-224…226), releases the outbox with the deliveries of the subscriptions (DSN-NOD-201) and runs every ready job (deliveries, port, bulk and schedule jobs; DEC-076), waiting for a job the background worker is running; rounds repeat while one did something, at most `rounds` times (50 by default). `quiescent` is `false` when the last round still did something or a job waits (the backoff of a failed attempt, a paused queue).
- **Errors:** RFC 9457 problem details: `LOGIC.NOT_AVAILABLE` (a `POST` outside the `dev` preset), `MODEL.INVALID_VALUE` (an instant that is not canonical, a negative advance: the clock only advances), `IAM.DENIED`
- **Idempotency:** setting the clock to the same instant and running the due work again change nothing: a timer is applied once, a slot fires once (DSN-NOD-224), a job has an identifier derived from its cause.
- **Authorization:** an administrator's bearer token of the tenant; a change of the clock is written to the security log (`admin.clock`).
- **Satisfies:** FR-EVT-041, FR-EVT-043, FR-EVT-044, FR-FLOW-081, FR-FLOW-082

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

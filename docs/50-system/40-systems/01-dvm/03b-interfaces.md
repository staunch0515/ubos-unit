---
id: UBS-SYS-DVM-03B
title: DVM — Interfaces, part 2
status: draft
phase: PH-2
depends_on: [UBS-SYS-DVM-03]
---

# DVM — Interfaces, part 2 (durable work, models and packages)

Continuation of `03-interfaces.md` (split for length). Interface identifiers keep their numbers.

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
- **Phase note:** PH-2 step 7e (DEC-107): with BPA 1.0-rc11 a step process may declare `defer: true`; while its pending change has not ended `run_saga` returns `waiting: { pending_change_id }` with the saga in its state, and the outcome of the step is recorded when the pending change ends. An outcome `ok` whose process committed carries `cseq` and `commit_id`. Objects of a class below `Saga` are sagas.

### IF-DVM-061 — Workflow operations
- **Kind:** library API
- **Caller → Callee:** NOD → DVM
- **Request:** `start_workflow { branch?, definition, instance_id, variables?, process? }`; `deliver_event { branch?, event_id, event_type, key, payload? }`; `complete_task { branch?, instance, step, visit?, principal, data? }`; `migrate_workflow { branch?, instance, version?, step_map }`; `workflow { branch?, instance }`; `recompute_workflow_due {}`; `sweep_workflow_events { before, buffered? }`
- **Response:** the view of the instance `{ instance_id, status, definition_version, variables, waiting, error? }` for the first five (for `deliver_event` with what the event did: delivered to a step, buffered, or the first result of a repeated identifier); the timers moved for `recompute_workflow_due`; `{ removed }` for the sweep
- **Errors:** `IAM.NOT_FOUND`, `IAM.DENIED`, `MODEL.INVALID_VALUE`, `MODEL.DECLARATION_INCOMPLETE`, `MODEL.CONSTRAINT_VIOLATED`, `MODEL.MIGRATION_REQUIRED` (an active step without a mapping), `FLOW.TRANSITION_NOT_ALLOWED`, `TXN.ALREADY_EXISTS` (an instance identifier in use), `TXN.IDEMPOTENCY_MISMATCH` (an event identifier repeated with another event), `LOGIC.LIMIT_EXCEEDED`
- **Idempotency:** a start is repeatable under its `instance_id`; an event under its `event_id`; a completion per `(instance, step, visit)`. Every step of an instance is one commit on the version read.
- **Authorization:** `workflow.start`, `event.deliver` and `task.complete` when the request arrives as a `mutate` kind of UBTP (STD-PROTO-014); eligibility for the task of a human-task step (DSN-DVM-743); the migration and the two maintenance operations are host-internal.
- **Satisfies:** FR-FLOW-061, FR-FLOW-062, FR-FLOW-063, FR-FLOW-064
- **Phase note:** PH-2 step 7e (DEC-107): with BPA 1.0-rc11 a timer step has `after` or `due`; the view of an instance carries `failure` (`DAT-WorkflowFailure`) and the status `suspended`; `recompute_workflow_due` takes `branch` and `resume_workflow` is added (IF-DVM-083).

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
- **Phase note:** PH-2 step 7e (DEC-107): with BPA 1.0-rc11 the compensations of attempt `n` from the second on carry `comp:<process>:<seq>:<n>`. The calls of a process that ended with a pending change stay in its record, which is `settled` with `held`, and are compensated when the pending change ends rejected, expired, invalidated or withdrawn; the pending change then lists them as `compensations`.

### IF-DVM-083 — `resume_workflow` and the due rules of waiting timers
- **Kind:** library API
- **Caller → Callee:** NOD → DVM
- **Request:** `resume_workflow { branch?, instance, principal?, reason? }`; `recompute_workflow_due { branch? }`
- **Response:** `resume_workflow`: the view of the instance `{ instance_id, status, definition_version, variables, waiting, failure?, error? }` after the step was tried again (STD-TXN-093); `recompute_workflow_due`: `{ moved }`, the timers whose due time changed, each logged with the instance as `due_changed` (STD-TXN-091)
- **Errors:** `IAM.NOT_FOUND`, `MODEL.DECLARATION_INCOMPLETE` (a suspended instance resumed without a principal), `FLOW.TRANSITION_NOT_ALLOWED` (an instance that has ended)
- **Idempotency:** a resumption is one commit on the version of the instance read; a resumption of an instance that runs tries the step of each token that waits for nothing once more. The recomputation commits only the instances whose due time changed, so repeating it changes nothing.
- **Authorization:** host-internal: an operator action. The suspension of an instance is the effect `WorkflowInstanceSuspended` and, where the host keeps tasks for workflows, an open task of type `workflow_suspended` for the role `operations` (DEC-076), which the resumption completes.
- **Satisfies:** FR-FLOW-063, FR-FLOW-064
- **Phase note:** PH-2 step 7e (DEC-107, DEC-108): new with BPA 1.0-rc11. The identifier lies in the block IF-DVM-080…089 given to the step; IF-DVM-080…082 were already storage-adapter items and are not reused. The recomputation also runs after every commit that writes a business calendar, on the branch of that commit.

## Host API — models and packages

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
- **Request:** `buk_verify { archive, previous?, dependencies?, publishers?, signer? }` (the signer since PH-2 step 22b, IF-DVM-073)
- **Response:** the verification record (`DAT-PkgVerification`): `{ archive_root, name, version, verifier_version, abi, checks, status, verified_by, record_id, signature }` with the ten checks in order — `archive`, `signature`, `abi`, `capabilities`, `documentation`, `namespaces`, `dependencies`, `lenses`, `logic`, `scenarios` — each `{ name, result, findings }`; the installation is made in a clean in-memory VAE over the dependencies and the previous version; the record is signed by the node with the role `notary`
- **Errors:** none of the checks: a failed check is a finding of the record (`status: not_verified`); a check that could not run has the finding `{ reason: "not run" }`
- **Idempotency:** the same inputs give the same record and `record_id`.
- **Authorization:** none; the record is admitted where its signer is the node or a trusted verifier (IF-DVM-073).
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

### IF-DVM-073 — Signer of a Buk verification record
- **Kind:** library API
- **Phase note:** Addition of PH-2 step 22b (DEC-111; DEC-109 item 5; findings FG-3 and PK-11). STD-PKG-050 and -051 (`crates/ubos-dvm/src/packages.rs`). Until this step the record was always signed by the node of the calling engine, which in every in-memory adapter and in `forge verify` is the node of the conformance convention (STD-CONF-005, convention 10): its key is public, and two verifiers could not be told apart by DID.
- **Caller → Callee:** FRG, NOD → DVM
- **Request:** `buk_verify { …, signer: { did, key, key_id? } }`: the DID of the verifier, the seed of its Ed25519 key as 64 hexadecimal characters and the key identifier (`<did>#k1` when absent; it is a key of that DID). Without `signer` the record is signed by the node of the VAE: the key of the host's hierarchy where the host installed a signer (DSN-NOD-134), the node record of the store otherwise. `Engine::convention_verifier` says whether a node that keeps the public key of the conformance convention is a trusted verifier: `true` in the conformance adapter, as the vectors of STD-PKG-050 and -051 assume; a host sets it to `false`.
- **Response:** the record of IF-DVM-070 with `verified_by` the DID of the signer and `signature { role: notary, signer, key_id, alg, sig }` by its key. On a `main` or `release` line `buk_install` admits a record whose signer is a verifier the VAE trusts — a DID document of `buk_trust` with the role `verifier` (IF-DVM-068), or the node of the VAE unless it keeps the convention key and `convention_verifier` is `false`.
- **Errors:** `MODEL.INVALID_VALUE` (a signer without a DID or a key, a key identifier of another DID); at staging `PKG.NOT_VERIFIED { buk, reason }` with the reason `the record is not signed by a trusted verifier`
- **Idempotency:** the same inputs and the same signer give the same record and `record_id`.
- **Authorization:** the caller holds the key it signs with; the Server's route takes no signer from a request and signs with the node key (IF-NOD-067). `forge verify --key <file> --did <did or key id>` signs as that verifier and writes its DID document with `--verifier <file>`; `--key` and `--did` go together.
- **Satisfies:** FR-PKG-061, FR-PKG-062

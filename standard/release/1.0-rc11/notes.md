# BPA 1.0.0-rc11 — Release notes

Release candidate 11 of BPA 1.0 (PH-2 step 7a, DEC-107): BPA 1.0-rc10 with the clause findings
of PH-2 step 6 (`verify/reports/ph2-6/` §3, dispositions of DEC-106) and a new area, PKG, for
Buk packages. The kernel parts 7b–7f implement this text; the tag `bpa-v1.0.0-rc11` is set and
signed by the owner (DSN-BPA-001) on the merge of part 7a (DEC-107 item 2), and the candidate
is frozen once tagged. The manifest (`release/1.0-rc11/manifest.json`) lists every file with
its SHA-256. BPA 1.0-rc10 stays as released.

## Content

| Item | Value |
|---|---|
| Profiles | Core, Bitemporal, Ledger, Proof, Governance, Protocol |
| Clauses | 269 (scope by phase, `scope.json`, base 1.0-rc10, phase PH-2): the 247 clauses of BPA 1.0-rc10 and 22 new ones (STD-TXN-052, STD-TXN-093, STD-ISA-101, STD-PKG-001…004, -010…012, -020…024, -030…032, -040, -041, -050, -051) |
| Schemas | 81: those of BPA 1.0-rc10, `DAT-WorkflowFailure`, `DAT-InputRequest`, `DAT-FormField` and the 19 schemas `DAT-Pkg*` |
| MUST clauses with a vector range | 231, 231 covered (`coverage.md`) |
| Vectors | 2,547: those of BPA 1.0-rc10 without the one superseded, and 243 new ones (177 of the area PKG) |
| Error codes | 7 new: `PKG.ARCHIVE_INVALID`, `PKG.RESOLUTION_FAILED`, `PKG.VALIDATION_FAILED`, `PKG.NOT_INSTALLED`, `PKG.DEPENDENTS_EXIST`, `PKG.NOT_VERIFIED` and `FLOW.DIALOGUE_EXPIRED` (STD-ERR-002) |

## Changes since BPA 1.0-rc10

Clauses are changed in place; each change is marked "Since 1.0-rc11 (DEC-107, finding …)". The
findings are those of `verify/reports/ph2-6/README.md` §3 (F, SG, WF, RP, AL).

### Effects and pending changes (F-2, F-6, AL-8, WF-3)

- **Compensation keys across attempts** (STD-TXN-051, F-2; VER-CONF-2185, -2186): the compensations of the first attempt keep `comp:<process>:<seq>` and `<process>/c<seq>`; those of attempt `n` from the second on use `comp:<process>:<seq>:<n>` and `<process>/c<seq>r<n>`.
- **Calls made before a request** (STD-TXN-051, -060, F-6; VER-CONF-2187…2189; `DAT-PendingChange.compensations`): when a pending change ends `rejected`, `expired`, `invalidated` or `withdrawn`, the calls its process made before the request are compensated as those of a failed process and listed on the pending change.
- **Applying process** (STD-TXN-060, AL-8, DEC-106 item 7; VER-CONF-2213): the process that applies a pending change has an identifier of its own, stored as `applying_process`; a resumed application runs under the same identifier.
- **Stored result of a request** (STD-TXN-040, WF-3): the stored result of a request that calls a port includes the result of the port.

### Sagas (SG-1…SG-5, SG-9, SG-10)

- **STD-TXN-080** (VER-CONF-2238…2240): an object of a class below `Saga` is a saga (SG-4); a step or compensation may carry `defer: true` and is then run as a deferring request (SG-5).
- **STD-TXN-081** (VER-CONF-2832…2837; `DAT-SagaOutcome`):
  - the key of an outcome includes the branch (SG-1);
  - the timeout of an attempt runs from the instant of the commit that sets it `current`, on the clock that decides the timeout (SG-2);
  - outcome records are kept beside the commits and are not part of a commit record, state root, proof or archive (SG-3);
  - the outcome of a deferred step is recorded when its pending change ends; the timeout keeps running meanwhile (SG-5);
  - the outcome record carries `branch` and, for `ok`, `cseq` and `commit_id` (SG-10);
  - the vector range of the clause is an allocation (SG-9).
- SG-8 (the trace of a saga across branches) is not a clause matter and stays with step 12.

### Workflows (WF-1, WF-5, WF-9)

- **Due rules of timers** (STD-TXN-090, -091, WF-1, DEC-106 item 1; VER-CONF-2263, -2279…2284): a timer step names either `after` or `due`, an L1 expression evaluated in the commit in which the token enters the step; a date is due at the first instant of the following day in the business time zone; a commit that writes a business calendar is followed by the evaluation of the waiting rules again, and a changed due time is one committed change of the instance (`due_changed`).
- **STD-TXN-093 — Steps that cannot be executed** (new, WF-5, DEC-106 item 3; VER-CONF-2850…2861; `DAT-WorkflowFailure`): each failure is one committed change; the third failure in succession of the same token, step, visit and code sets `status: suspended` and releases `WorkflowInstanceSuspended`; `resume_workflow` returns the instance to `running`. The rule follows that of poison jobs (DEC-076).
- **Order of waiting tokens** (STD-TXN-091, WF-9): by number, not as text.

### Requests for input (WF-2)

- **STD-ISA-101 — `ask.input`** (new, DEC-106 item 2; VER-CONF-3830…3851; `DAT-InputRequest`, `DAT-FormField`): logic asks its caller for typed input; the call returns `needs_input` with the request and a dialogue identifier, stages nothing and compensates its calls; the caller calls again with the dialogue and the answers; a dialogue expires (`FLOW.DIALOGUE_EXPIRED`). The instruction belongs to the family `ask`. The catalogue of ABI 1.0 has one instruction more (VER-CONF-3004 replaces -3003).
- A pending change is not stored by a process that ends with a request for input (STD-TXN-060; VER-CONF-2214).

### Replay (RP-1, RP-2, RP-3)

- **STD-TXN-052 — Replayed deliveries** (new; VER-CONF-2840…2845): the trigger of a process may carry `replay`, `replay_id` and `allow_effects`; in a replayed delivery external calls are suppressed and answer `{suppressed: true, reason: "replay"}` unless the subscription allows effects; released events and jobs carry the mark, so chains stay without external effects.
- **Journal replay** (STD-CTX-001, -011, -012, RP-3, DEC-106 item 4; VER-CONF-4171, -4172): the journaled context holds the whole trigger and the implementation keeps the parent; every replay restores them. `ctx.trigger.replay` marks a replayed delivery; `ctx.replay` stays the mark of a journal replay.

### Rules, tables and simulation (AL-3…AL-6, AL-9)

- **`rule_tests` report** (STD-LGS-047, AL-3): `branch` is the branch whose rules were tested; `base` is implementation-dependent and not compared.
- **`decide` in declarations** (STD-LGS-045, AL-4): the table is a text literal in a computed declaration.
- **Effects of an ended attachment** (STD-LGS-046, AL-5; VER-CONF-5914): an end counts once; an end written again after it was taken back has the identifier with `/{cseq}`.
- **Sandboxes of a simulation** (STD-LGS-044, AL-6): not part of the result; kept ones have the kind `sandbox` and are never merged.
- **`money()`** (STD-EXPR-005, AL-9): a text known at the type check fails before evaluation; a text in the canonical form of a decimal whose type is not known before evaluation is taken as that decimal.

### Buk packages (area PKG, new; chapter 19)

Grounded in FR-PKG-011…073 and DSN-FRG-301…308, and in the form of the PH-1 genesis Buk.

| Clause | Subject | Vectors | Requirements |
|---|---|---|---|
| STD-PKG-001 | Manifest: name, version, publisher, ABI, namespaces, dependencies, capabilities, configuration, documentation (`DAT-PkgManifest`) | 6300…6311 | FR-PKG-011, -021 |
| STD-PKG-002 | Canonical, content-addressed archive `ubos.buk.v1`; root; publisher signature (`DAT-PkgArchive`) | 6320…6332 | FR-PKG-011, -012 |
| STD-PKG-003 | Content items: class, object, seed, migration, scenario | 6340…6352 | FR-PKG-011, -013, -042 |
| STD-PKG-004 | Provenance and addressing: installation record, `buk_origin` (`DAT-PkgInstallation`) | 6360…6365 | FR-PKG-014 |
| STD-PKG-010 | Version ranges and ABI compatibility | 6370…6388 | FR-PKG-021 |
| STD-PKG-011 | Deterministic resolution and lock (`DAT-PkgLock`) | 6390…6398 | FR-PKG-022 |
| STD-PKG-012 | Conflicts, all reported (`DAT-PkgConflict`) | 6410…6418 | FR-PKG-023 |
| STD-PKG-020 | Installation through a loader branch and a change set | 6430…6441 | FR-PKG-031, -022, -013 |
| STD-PKG-021 | Install plan (`DAT-PkgPlan`) | 6460…6464 | FR-PKG-033 |
| STD-PKG-022 | Permissions and audit | 6470…6474 | FR-PKG-032 |
| STD-PKG-023 | Namespace ownership | 6480…6484 | FR-PKG-023 |
| STD-PKG-024 | Required configuration | 6490…6499 | FR-PKG-034 |
| STD-PKG-030 | Upgrade with class changes and lenses | 6500…6507 | FR-PKG-041, -042 |
| STD-PKG-031 | Rollback by reverting the change set | 6520…6526 | FR-PKG-044 |
| STD-PKG-032 | Genesis Buks: bootstrap and upgrade | 6580…6585 | FR-PKG-073 |
| STD-PKG-040 | Removal and dependency protection | 6530…6537 | FR-PKG-051, -053 |
| STD-PKG-041 | Deprecation notices (`DAT-PkgNotice`) | 6540…6546 | FR-PKG-052 |
| STD-PKG-050 | Verification record (`DAT-PkgVerification`) | 6550…6562 | FR-PKG-061 |
| STD-PKG-051 | Verified Buks on protected lines | 6570…6578 | FR-PKG-062 |

- **Class.** `BukInstallation` is a genesis Definition class below `ConfigAsset`; one object per Buk and branch, written only by the package operations.
- **Adapter operations** (STD-CONF-005): pure `buk_manifest`, `buk_pack`, `buk_sign`, `buk_check`, `buk_range`, `buk_resolve`; stateful `buk_trust`, `buk_verify`, `buk_install`, `buk_remove`, `buk_bootstrap`, `buks`, `buk_info`, `buk_origin`, `buk_configure`, `buk_deprecate`.
- **Lenses** (STD-CLS-050, -060, -061, -062): notes say how the class changes of a Buk are classified and checked at staging and take effect with the merge, that a schema version is never lowered, how a version is read backward across an additive step, and that a one-way lens makes an upgrade irreversible.
- **Reference model:** `tools/bpa/packages.py`.

## Choices made

- **F-2, F-6, SG-\*, WF-3, WF-9, RP-1, RP-2, AL-3…AL-6, AL-9:** the recommendation of the step report is taken in each case.
- **WF-5 is a clause of its own** (STD-TXN-093); the threshold of three failures is fixed in this release.
- **RP-1/RP-2 are a clause of its own** (STD-TXN-052); which effects are replayed to which subscription, and the backfill of projections, stay behaviour of the implementation.
- **WF-2:** the request is a typed form (`DAT-InputRequest`); answers are validated against it; the binding of `needs_input` to the protocol is not defined yet.
- **Archive root.** The root is the content identifier of `{"buk": {format, manifest, items}}` under the tag `ubos.chunk.v1`, as the PH-1 genesis Buk computes it; signatures are outside the root.
- **Installation record.** A genesis class of the standard, not a platform class: the gates of the standard (`PKG.NOT_INSTALLED`, configuration, protected lines) read it.
- **Resolution.** The result is defined (the highest versions, the names in order), not the algorithm.
- **One unit.** The merge of the change set makes the class changes, the lenses, the content and the record, and its revert takes them back together.
- **Scenarios.** A Buk carries its own acceptance scenarios; they run in a sandbox at staging and in a clean VAE at verification.
- **Verification.** Ten checks in a fixed order; the record is signed with the role `notary` by a verifier the VAE trusts; `main` and release branches accept only verified Buks, also for genesis Buks after bootstrap.

## Superseded vectors

One vector of BPA 1.0-rc10 is kept as released and excluded from this release
(`vectors/superseded.txt`, STD-CONF-030):

| Superseded | Reason | Replacement |
|---|---|---|
| VER-CONF-3003 | the catalogue of ABI 1.0 gains the instruction `ask.input` (STD-ISA-101, finding WF-2) | VER-CONF-3004 |

Every other vector of BPA 1.0-rc10 is unchanged and passes on the reference model of this
release; 87 vectors of earlier releases are kept as released where the model now returns more
than they expect (subset matching).

## Errata

Defects found by the kernel parts while the candidate is open (DEC-101 item 3, DEC-107) are
listed here; vectors that 1.0-rc11 added are then corrected in place, and vectors released in
BPA 1.0-rc10 are untouched.

| Date | Finding | Erratum |
|---|---|---|
| — | — | none |

## Known limits

- **Kernel.** The kernel implements BPA 1.0-rc10; its conformance test moves to this candidate in part 7f.
- **Class registry.** Class declarations and schema versions are those of the VAE: a class change of an upgrade takes effect for every branch with the merge, and a revert does not lower a schema version (STD-CLS-061).
- **One schema step** per class and Buk version.
- **Logic of an earlier version** after a revert runs on the current schema version; whether it runs unchanged is not defined.
- **Same-day removal.** An asset ended on the day it began cannot be made valid again; a removal merged on the day of the installation is undone by a revert, not by a new installation (STD-PKG-040).
- **Loader branches** stay after the merge; their removal is the implementation's.
- **Not in this release:**
  - ledger opening entries as seed data (FR-PKG-013, second part);
  - staged rollout of upgrades (FR-PKG-043), a matter of the control plane and the Studio, and independent rebuild (FR-PKG-063, PH-4);
  - licences and entitlements (FR-PKG-08x); `licence` is an opaque member of the manifest;
  - keyless signing; registries and the upload of archives;
  - migration processes other than lenses;
  - the protocol binding of `needs_input` and of the package operations;
  - `ask.model` (STD-ISA-100) and its suppression in replays;
  - the limits listed for BPA 1.0-rc10 that this release does not lift.

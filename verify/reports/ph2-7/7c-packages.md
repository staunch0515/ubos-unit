# PH-2 step 7c — Buk packages in the kernel and the Server

Part 7c of PH-2 step 7 (DEC-107, trimmed by DEC-108). Notes for the step report of part
7f; the clauses are those of BPA 1.0-rc11, whose text is frozen.

## 1. What was built

| Item | Where |
|---|---|
| Versions, ranges, the manifest, the archive `ubos.buk.v1`, signatures, the resolver with its lock and conflicts, `record_id`, plan categories (pure) | `crates/ubos-dvm/src/buk.rs` |
| Trust, the records of a branch, staging with the trial and the plan, the merge and the revert of a Buk change set, removal, configuration values, verification, the record of a genesis Buk, the gates | `crates/ubos-dvm/src/packages.rs` |
| Genesis classes `BukInstallation` (below `ConfigAsset`) and `View` (below `ViewAsset`); `Registry::packages` (the Buk that declared a class, the marks of the package operations) | `crates/ubos-model/src/lib.rs` |
| The gate of a commit (before the write policy), the gate of a call, the hooks of the change-set merge and of the revert targets | `crates/ubos-dvm/src/stateful.rs`, `execution.rs`, `versioning.rs` |
| Adapter operations: pure `buk_manifest`, `buk_pack`, `buk_sign`, `buk_check`, `buk_range`, `buk_resolve`; stateful `buk_trust`, `buk_install`, `buk_remove`, `buk_configure`, `buk_verify`, `buks`, `buk_info`, `buk_origin`, `buk_genesis` | `crates/ubos-dvm/src/adapter.rs` |
| Persistence: `Store::buk_rec`, `put_buk_rec`, `buk_recs` over settings keys in memory, table `buk_record` on PostgreSQL (kinds `trust`, `class`, `archive`, `staged`) | `crates/ubos-store/src/lib.rs`, `pg.rs`, migration `0029_buk_record.sql` |
| The node records its genesis Buks as `BukInstallation` objects; the platform class `Buk` leaves the `system` Buk (0.2.0, signed again with the development publisher key) | `crates/ubos-node/src/genesis.rs`, `genesis/system.json`, `system.sig`, `ops/ops_suite.py`, `verify/scenarios/server/scn_server.py` |

How the lifecycle works in the kernel:

- **Staging** (`buk_install`): archive, signature, lock and (on `main`, `release`) the
  verification record are checked; then the installation is applied and the scenarios of
  the Buk run on sandbox branches `sandbox/pkg-<n>…` made from the target. The registry,
  the stored declarations and the process counter are put back when the trial ends. Then
  the loader branch receives the staged record and the change set is opened.
- **Merge**: what the change set staged is tried on a sandbox branch of the target; then
  the loader is merged and the staged archives are applied on the target: new classes are
  declared, the lenses of the class changes are committed, `change_class` (step 7b) makes
  each change, and one commit writes the content and the record. The applying commits are
  kept with the staged record; `revert {change_set}` takes them and the merge back in one
  commit, and fails with `MODEL.LENS_REQUIRED` when the upgrade shipped a one-way lens.
- **Gates**: `commit_on` refuses a written `BukInstallation` outside the package
  operations (`IAM.DENIED`) and a written or appended class whose linearization holds a
  class of a Buk that is not `installed` on the branch (`PKG.NOT_INSTALLED`); `execute`
  does the same for the class of its target.
- **Verification** (`buk_verify`): a new engine over an empty in-memory store is the clean
  VAE, whatever the backend; the record is signed by the node with the role `notary`.

Not built, deferred to PH-3 by DEC-108: STD-PKG-032 (`buk_bootstrap`), STD-PKG-041
(`buk_deprecate`, warnings), STD-PKG-051 (the merge check). The two operations answer
`ADAPTER.UNSUPPORTED`, which the runner counts as not applicable.

## 2. Results

Vectors VER-CONF-6300…6585 (176, all profile Core), by their first clause; the outcomes
are identical on the two backends. Runner reports: `runs/7c-pkg-memory.json`,
`runs/7c-pkg-postgres.json`; full runs: `runs/7c-full-memory.json`,
`runs/7c-full-postgres.json`.

| Clause | Vectors | Memory | PostgreSQL 16 | Remark |
|---|---|---|---|---|
| STD-PKG-001 | 12 | 12 pass | 12 pass | |
| STD-PKG-002 | 13 | 13 pass | 13 pass | |
| STD-PKG-003 | 13 | 13 pass | 13 pass | |
| STD-PKG-004 | 6 | 6 pass | 6 pass | |
| STD-PKG-010 | 19 | 19 pass | 19 pass | |
| STD-PKG-011 | 9 | 9 pass | 9 pass | |
| STD-PKG-012 | 9 | 9 pass | 9 pass | |
| STD-PKG-020 | 12 | 12 pass | 12 pass | |
| STD-PKG-021 | 5 | 5 pass | 5 pass | |
| STD-PKG-022 | 5 | 5 pass | 5 pass | |
| STD-PKG-023 | 5 | 5 pass | 5 pass | |
| STD-PKG-030 | 8 | 7 pass, 1 n/a | 7 pass, 1 n/a | VER-CONF-6506 uses `upstream_changes` (STD-VER-082), PK-6 |
| STD-PKG-031 | 7 | 7 pass | 7 pass | |
| STD-PKG-040 | 8 | 8 pass | 8 pass | |
| STD-PKG-050 | 13 | 13 pass | 13 pass | |
| STD-PKG-024 (deferred) | 10 | 10 pass | 10 pass | operation built, clause not claimed, PK-4 |
| STD-PKG-032 (deferred) | 6 | 6 n/a | 6 n/a | `buk_bootstrap` |
| STD-PKG-041 (deferred) | 7 | 7 n/a | 7 n/a | `buk_deprecate` |
| STD-PKG-051 (deferred) | 9 | 8 pass, 1 fail | 8 pass, 1 fail | VER-CONF-6578, PK-5 |

The six vectors that reach the lens clauses of step 7b through a Buk upgrade
(VER-CONF-6500, -6501, -6502, -6503, -6521, -6525) pass on both backends.

| Check | Memory | PostgreSQL 16 |
|---|---|---|
| `crates/ubos-dvm/tests/packages.rs` | 4 of 4 | 4 of 4 |
| `cargo test --workspace` | 289 pass, 0 fail | 289 pass, 0 fail |
| `forge conform`, all profiles, BPA 1.0-rc11 files (2564 vectors) | 2348 pass, 113 fail, 103 n/a; one failure in the package clauses (VER-CONF-6578, deferred STD-PKG-051), the other 112 in clauses of other parts | 2347 pass, 114 fail, 103 n/a; as in memory plus VER-CONF-2841 (STD-TXN-052) |

The failures of the full run outside STD-PKG are in clauses of 1.0-rc11 that later parts
of step 7 build (the conformance test of `ubos-forge` stays on 1.0-rc10 until part 7f and
passes).

## 3. Findings

| ID | Clause | Finding | Recommendation |
|---|---|---|---|
| PK-1 | STD-PKG-003, STD-CLS-023 | The vectors of nearly every lifecycle clause ship a `View` object as the asset of the Buk; the kernel had no genesis class `View`. The class is now declared (as in the reference model); the selection of a view (STD-CLS-023) is not built and not claimed. | Keep; build STD-CLS-023 with the Workspace. |
| PK-2 | STD-PKG-003, -020 | The reference model tries an installation on a copy of the store. The kernel cannot copy a store, so the trial runs on sandbox branches of the real store (as rule-test runs do). What it declared is taken back, but the branches `sandbox/pkg-<n>…` stay, with objects of classes that are no longer declared when the staging failed; the archive stays in the content store; a schema step above the schema version of its class stays (it is not read). "Leave nothing behind" holds for the target and the model, not for the branch list. | Say in the clause that the trial leaves no change of the target and of the model; or give the store a discardable overlay (a larger change) and delete the trial branches. |
| PK-3 | STD-PKG-020 | "One step" at the merge is a trial followed by the real application; there is no storage transaction over class changes and several commits. If the application fails after a trial that passed (a concurrent change of the target between the two), the target keeps what was applied so far. The trial is made on the target, not on the merged state, and is skipped when the merge preview has conflicts, so that the merge fails as any other. | A group flush over the applying commits and the declarations (DSN-DVM-006) when the model becomes transactional. |
| PK-4 | STD-PKG-024 | `buk_configure` and the configuration gate of a call are built, because scenarios may configure and VER-CONF-6532 (STD-PKG-040) uses the operation; the ten vectors of the clause pass. The clause stays deferred (DEC-108) and is not claimed. | Claim it with PH-3 or already in part 7f; owner decision. |
| PK-5 | STD-PKG-051 | The admission of a staging on `main` and `release` by a verification record (`PKG.NOT_VERIFIED`) is built, because staging needs the record anyway. The merge check is not: an installation made on a working branch reaches `main` by the merge of an ordinary change set without verification (VER-CONF-6578 fails with `VER.CHANGE_SET_REQUIRED` in place of `PKG.NOT_VERIFIED`; through a change set it passes). | Build the merge check before a Buk is installed on a production `main`; it is small (compare the records of the target and of the merged state in `merge_into`). |
| PK-6 | STD-PKG-030, STD-VER-082 | VER-CONF-6506 is not applicable: `upstream_changes` is not an operation of the kernel. | Build with the overlay work; until then the clause is claimed with 7 of 8 vectors. Part 7f decides how the conformance test counts it. |
| PK-7 | STD-PKG-020, -023 | As class declarations (finding LN-1 of step 7b), the Buk that declared a class is VAE-wide. A Buk merged into a working branch declares its classes for every branch; the record gates their use per branch. During a trial the classes are declared for the whole VAE for the time of the operation. | Covered by the decision on LN-1. |
| PK-8 | STD-PKG-004, -032 | The node records its genesis Buks as `BukInstallation` objects (`genesis: true`, the content hash of the PH-1 manifest as `archive_root`). The Buks keep their PH-1 form: a signed manifest of classes, publisher `ubos` (not a DID), no archive, no items beyond the classes; their classes are not gated. The record no longer carries the publisher's signature (the PH-1 `Buk` object did); postcondition 2 of SCN-001 now compares `archive_root`. A VAE bootstrapped before keeps its `Buk` objects and the class `Buk` in its stored declarations. | STD-PKG-032 in PH-3: genesis Buks as archives with `buk_bootstrap`, and the retirement of the old objects. |
| PK-9 | STD-PKG-011 | VER-CONF-6396 compares the text of an error (`details: "requirements is a list of {name, range}"`); the kernel gives that text as details for this one error. | Vectors should not compare free text; drop `details` from the vector in the next release. |
| PK-10 | STD-VER-021 | The PostgreSQL adapter stores three members of a change-set record (`target`, `merge`, `opened_by`) and drops any other silently; the memory store keeps all. The applying commits of a Buk are therefore kept with the staged record (`buk_record`). | Store the record as given on PostgreSQL, or refuse unknown members. |
| PK-11 | STD-PKG-050 | The clean VAE of a verification is always in memory and has the model of the kernel only: custom value types and host services of the node are not part of it, and L2 logic is verified only where the engine runs scripts. The record is signed by the node of the VAE that verified; another node admits it when that node is a trusted verifier (`buk_trust` with the role `verifier`). | State in the clause what a clean VAE contains; Forge (step 7d) signs with the key of the developer or of CI. |
| PK-12 | STD-PKG-022 | The kernel checks the permission against the `grants` the caller passes and does not evaluate policies itself; without `grants` the operation is not checked. | The Server computes `grants` from the policy set of the target (step 7d or the Server route of the package operations). |

## 4. Open points

- The Server has no HTTP or UBTP route for the package operations; step 7d (`forge new`,
  `pack`, `sign`, `verify`) calls the kernel directly.
- `docs/HANDOFF.md` and the status tables are left to the step that merges the parts.
- The full run still fails 113 vectors of rc11 work outside this step: STD-ISA-071, -081,
  -082, -083, -101, STD-LGS-050…052, STD-TXN-051, -060, -080, -081, -090, -091, -093,
  STD-ADDR-003, -004, STD-CTX-012, -031 and STD-OBJ-010 (112 vectors), and VER-CONF-6578.
- On PostgreSQL only, VER-CONF-2841 (STD-TXN-052) fails: the stored process record loses
  `trigger.replay` and `trigger.replay_id`. The process store is outside this step.
- The server scenario suite (`scn_server.py`, SCN-001 and SCN-017) passes 19 of 19 checks
  and the operations suite (`ops_suite.py`, default settings) 33 of 33 with the new record
  class and the re-signed genesis Buk.

## 5. What step 7d can call

- `ubos_dvm::buk`: `check_manifest`, `pack`, `sign`, `check_archive`, `archive_root`,
  `check_signature`, `inspect`, `by_did`, `select`, `satisfies`, `abi_compatible`,
  `resolve`, `record_id`, `record_slug`, constants `FORMAT`, `ABI`, `VERIFIER`.
- `Engine` (or the adapter operations of the same names): `buk_trust`, `buk_verify`,
  `buk_install`, `buk_remove`, `buk_configure`, `buks`, `buk_info`, `buk_origin`,
  `buk_trusted(role)`, `buk_archive(root)`.
- `forge verify` is `buk_verify {archive, previous?, dependencies?, publishers?}` on an
  in-memory adapter; the record it returns is what `buk_install` takes in `verifications`.

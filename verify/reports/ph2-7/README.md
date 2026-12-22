# PH-2 step 7 — models and packages on BPA 1.0-rc11 (DEC-107, DEC-108)

| Item | Value |
|---|---|
| Scope | Parts 7a–7f of DEC-107 as trimmed by DEC-108: BPA 1.0-rc11 opened on 1.0-rc10 with the clause findings of step 6 and the area PKG (7a); schema evolution and lenses (7b); the Buk package lifecycle (7c); `forge new`, `pack`, `sign`, `verify` (7d); the kernel on the rc11 text of the clauses it claims, `due` timers and the poison policy (7e); the conformance test on 1.0-rc11, the runs, this report and the records (7f). |
| Crates | `ubos-model` (`lens.rs`, genesis classes `Lens`, `BukInstallation`, `View`), `ubos-dvm` (new modules `lenses.rs`, `buk.rs`, `packages.rs`; changes in `workflows.rs`, `timers.rs`, `sagas.rs`, `integration.rs`, `pending.rs`, `execution.rs`, `stateful.rs`, `versioning.rs`, `verification.rs`, `rules.rs`, `adapter.rs`), `ubos-version` (`merge.rs`), `ubos-store` (migrations 0028 `schema_step`, 0029 `buk_record`), `ubos-node` (`genesis.rs`, the `system` Buk 0.2.0), `ubos-forge` (`pack.rs`, commands `new`, `pack`, `sign`, `verify`). |
| Execution | AI sessions in separate worktrees, merged by the coordinating session: 7a first; 7b and 7c in parallel; 7d after 7c with 7e in parallel; then 7f. Commits `405e629`…`85903d9` (7a), `75a7b95` (7b), `686a79c` (7c), `c3b7910` (7e), `6f2a2bd` (7d), and the commits of 7f with this report. |
| Environment | development workstation (4 vCPU, linux x86_64), PostgreSQL 16; tests in debug build, the conformance runs in release build; 2026-12-22 |
| Part notes | `7b-lenses.md`, `7c-packages.md`, `7d-forge.md`, `7e-rc11-kernel.md` (what was built, results per part, the findings in full); release notes `standard/release/1.0-rc11/notes.md` |

## 1. What was built

| Part | Items | Built |
|---|---|---|
| 7a | STD-TXN-052, -093, STD-ISA-101, STD-PKG-001…004, -010…012, -020…024, -030…032, -040, -041, -050, -051 (new); STD-TXN-040, -051, -060, -080, -081, -090, -091, STD-CTX-001, -011, -012, STD-LGS-044…047, STD-EXPR-005 changed in place; VER-INSP-9009 | BPA 1.0-rc11 (`standard/release/1.0-rc11/`): 269 clauses (247 of 1.0-rc10 and 22 new), 81 schemas, 2,547 vectors (243 new, 177 of them of the area PKG; VER-CONF-3003 superseded by -3004), MUST coverage 231 of 231, 7 new error codes. The findings F-2, F-6, SG-1…SG-5, SG-9, SG-10, WF-1, WF-2, WF-3, WF-5, WF-9, RP-1…RP-3, AL-3…AL-6, AL-8, AL-9 of step 6 (DEC-106) are in the clauses, the reference model and the vectors; reference model of packages `standard/tools/bpa/packages.py`. |
| 7b | STD-CLS-050, -060, -061, -062; DSN-DVM-108 (classification), -120…122, -124; FR-MODEL-081…086 | Change classification, the nine lens operations, lens application forward and backward and the totality check (`ubos-model::lens`); `change_class` with `dry_run`, the steps of a class kept with the VAE (table `schema_step`, migration 0028), reads and writes in a named schema version, the base of an update and the sides of a merge in the current schema version; a schema version is never lowered; a one-way lens makes its step irreversible (`MODEL.LENS_REQUIRED`). Adapter operations `change_class`, `classify_change`, `apply_lens`, `check_lens`. A validation whose result is `null` is not violated (F-9 of step 6, decided by STD-EXPR-003). |
| 7c | STD-PKG-001…004, -010…012, -020…023, -030, -031, -040, -050; DSN-FRG-301, -303…307; FR-PKG-011…014, -021…023, -031…033, -042, -044, -051, -053, -061 | Versions and ranges, the manifest, the archive `ubos.buk.v1`, signatures, the resolver with lock and conflicts (`buk.rs`); trust, staging with a trial on sandbox branches and the plan, the merge and the revert of a Buk change set as one unit, removal with dependency protection, the verification record of ten checks in a clean VAE, the gates of a commit and of a call (`packages.rs`; table `buk_record`, migration 0029). Genesis classes `BukInstallation` and `View`. The node records its genesis Buks as `BukInstallation` objects. Built beyond the trimmed scope and not claimed: `buk_configure` and the configuration gate (STD-PKG-024), the admission of a staging on protected lines by a verification record (part of STD-PKG-051). Not built (PH-3, DEC-108): `buk_bootstrap` (STD-PKG-032), `buk_deprecate` (STD-PKG-041), the merge check of STD-PKG-051. |
| 7d | FR-DEV-011; DSN-FRG-001, -002, -301, -302, -304, -305, -307; IF-FRG-009, -010 | `forge new` (a Buk project scaffold), `forge pack` (reproducible archive from the project layout of DSN-FRG-002: classes, lenses with their migrations, logic, views and sheets, seed, scenarios of `kind: buk`), `forge sign`, `forge verify` (the ten checks on an in-memory clean VAE, the record `buk_install` takes); `forge check` checks lenses and the package stage; `forge test` runs the scenarios of the Buk. End-to-end test `crates/ubos-forge/tests/buk.rs`: scaffold, check, test, pack twice with equal bytes, sign, verify, install through a change set, upgrade to 0.2.0 with a lens. |
| 7e | STD-TXN-093 (new claim); STD-TXN-051, -060, -080, -081, -090, -091, STD-CTX-012 (rc11 text); IF-DVM-083 (new) | Timer steps with `due` evaluated on the branch of the instance and re-evaluated after every commit that writes a business calendar (`due_changed`); the poison policy — the third failure in succession suspends the instance, event `WorkflowInstanceSuspended`, task `workflow_suspended`, `resume_workflow`; compensation keys of later attempts; the calls of a deferred process held and compensated when its pending change ends without being applied; `applying_process`; subclasses of `Saga`, deferred step processes, `cseq` and `commit_id` of outcomes; every journal replay restores trigger, kind, parent and initiator. No migration. |
| 7f | EXIT-2-20; VER-CONF-8421 | The conformance test takes 1.0-rc11 as the release in implementation and claims STD-TXN-093 and STD-PKG-001…004, -010…012, -020…023, -030, -031, -040, -050 in addition; STD-CLS-050, -060, -061, -062 stay claimed. The runs of §2, this report, the records and the phase notes on DSN-DVM-108, -120…124; the tables `schema_step` and `buk_record` in the data design. No kernel change. |

Not claimed in PH-2 (DEC-108): STD-PKG-024, -032, -041, -051, STD-ISA-101, STD-TXN-052.

## 2. Verification

| Check | Result |
|---|---|
| Conformance test (`cargo test -p ubos-forge --test conformance`, release in implementation 1.0-rc11) | **2,349 claimed vectors run, all pass** (2,123 at the end of step 6); 215 files skipped (outside the claim or superseded) |
| Every vector, every profile, release build (`forge conform --profiles Core,Bitemporal,Ledger,Proof,Governance,Protocol`), memory | 2,564 vector files (the 2,547 of 1.0-rc11 and the 17 superseded ones): 2,382 pass, 80 fail, 102 not applicable. Signed report `runs/7f-memory.json` |
| The same on PostgreSQL 16 | 2,381 pass, 81 fail, 102 not applicable. Signed report `runs/7f-postgres.json` |
| Comparison of the two backends | **0 failures among the 2,349 claimed vectors on each backend; the outcomes of the claimed vectors are identical.** One file of an unclaimed clause differs: VER-CONF-2841 (STD-TXN-052 with STD-ISA-090) passes in memory and fails on PostgreSQL (K11-13, §3.4) |
| Per profile (memory; PostgreSQL the same except Core 1,533 / 65 / 71) | Core 1,534 / 64 / 71, Governance 376 / 16 / 17, Protocol 166 / 0 / 14, Bitemporal 73, Ledger 160 and Proof 73 all pass. Claimed per profile: Core 1,503, Governance 374, Protocol 166, Ledger 160, Bitemporal 73, Proof 73 |
| Clauses of step 7 (vectors that name the clause, without superseded ones; both backends) | STD-CLS-050 15 of 15, -060 21 of 21, -061 14 of 14, -062 7 of 7; STD-TXN-093 12 of 12; STD-PKG-001 12 of 12, -002 13 of 13, -003 14 of 14, -004 6 of 6, -010 19 of 19, -011 10 of 10, -012 13 of 13, -020 15 of 15, -021 6 of 6, -022 5 of 5, -023 5 of 5, -031 7 of 7, -040 10 of 10, -050 13 of 13; STD-PKG-030 9 of 11, the other two not applicable (below). Changed clauses: STD-TXN-080 18 of 18, -081 23 of 23, -090 19 of 19, -091 21 of 21; STD-TXN-051 10 of 11 and -060 34 of 35 (the missing one in each also names STD-ISA-101) |
| VER-CONF-6506 (STD-PKG-030 with STD-VER-082) | Not applicable on both backends: `upstream_changes` is not an operation of the kernel (PK-6). It names the unclaimed clause STD-VER-082 and is therefore outside the claim, as every vector that names an unclaimed clause |
| VER-CONF-3003 (superseded by -3004) | Skipped by `standard/vectors/superseded.txt`; VER-CONF-3004 passes (K11-3) |
| Regressions (VER-CONF-8421 step 3) | No clause claimed on 1.0-rc10 is dropped; every vector claimed at the end of step 6 passes, except VER-CONF-3003, which 1.0-rc11 supersedes |
| Not claimed (the 80 failures and the 85 not-applicable outcomes outside superseded vectors, memory) | PH-3 by DEC-108: STD-ISA-101 (22 fail, three of them with STD-CTX-012, STD-TXN-051 or -060), STD-PKG-032 (6 n.a.), STD-PKG-041 (7 n.a.), STD-PKG-051 (1 fail, VER-CONF-6578, PK-5), STD-TXN-052 (VER-CONF-2841 on PostgreSQL). Steps 8–13 of the earlier plan, now PH-3: STD-ADDR-003, -004, STD-ISA-071, STD-CLS-023 and STD-ISA-081…083 (views), STD-VER-082 (upstream changes), STD-LGS-050…052, STD-OBJ-010, -011 (protection), STD-PROTO-021 (REST facade), STD-CTX-031 (quarantine). STD-PKG-024 is not claimed and its 10 vectors pass (PK-4) |
| Course of the runs (all files, memory) | end of step 6: 2,126 / 78 / 117 of 2,321; before 7e (`150fad1`): 2,187 / 120 / 257 of 2,564; after 7c: 2,348 / 113 / 103; after 7e: 2,221 / 87 / 256 (without 7c); final: 2,382 / 80 / 102 |
| `crates/ubos-dvm/tests/lenses.rs` (VER-CONF-8422) | 6 tests, in memory and on PostgreSQL |
| `crates/ubos-dvm/tests/packages.rs` (VER-CONF-8423) | 4 tests, in memory and on PostgreSQL |
| `crates/ubos-forge/tests/buk.rs` (VER-CONF-8424) | 2 tests, in memory (the commands use no database) |
| `crates/ubos-dvm/tests/workflows.rs` (VER-CONF-8430) | 9 tests, in memory and on PostgreSQL |
| Workspace tests | 292 tests pass in memory (`cargo test --workspace --locked`; 277 at the end of step 6) and 292 on PostgreSQL 16 (`UBOS_TEST_DATABASE`); 0 failures |
| `ubos-ledger-suite` | 7 of 7 cases in memory and on PostgreSQL |
| `regen_all.sh` | errors 0 (system volume, finance requirements, standard), warnings 0, 0 Must gaps |

The PostgreSQL runs used a test role with `SUPERUSER`, dropped after the runs; the role
`ubos_app` exists in the cluster. The reports are signed with the ephemeral runner key of
`forge conform`, whose public key is part of each report, as in step 6.

Not done in step 7: the fault and scale tests of the design items (a migration process
killed mid-way, DSN-DVM-123; the reproducibility of an archive across platforms,
SUITE-FRG-REPRO); a Server route for the package operations; the reference runs on
ENV-REF-SERVER.

## 3. Findings

BPA 1.0-rc11 is the frozen text the parts implemented; no erratum was needed. 49 findings
were recorded by the parts (LN-1…10, PK-1…12, FG-1…12, K11-1…15); their full text is in the
part notes. The targets below are: **step 21** (leave requirements), **step 22** (the
`leave` Buk), **step 23** (acceptance), **PH-3**, or **next RC** — the next release
candidate of BPA 1.0 (1.0-rc12), which by the recommendation of §4 item 9 opens with PH-3
and not before step 22. "—" means nothing remains to be done.

### 3.1 Schema evolution and lenses (7b)

| ID | Items | Finding | Recommended disposition | Target |
|---|---|---|---|---|
| LN-1 | STD-CLS-050, -061; FR-MODEL-084, -085; DSN-DVM-124 | Class declarations and their steps belong to the VAE, not to a branch: a class change made on one branch is in force on every branch. | Keep VAE-wide declarations; say so in the clause and classify the change on the protected branches as well as on the branch named. Versioning the model per branch is a larger change that no PH-2 requirement needs. | **owner decision**; next RC |
| LN-2 | STD-CLS-050, -062 | A change of a parent's fields changes its subclasses without a step of theirs; their versions are neither checked nor lensed. | Clause: a class change steps every subclass that inherits the changed fields, or is refused while such subclasses have instances. The `leave` Buk changes a leaf class only. | next RC; kernel PH-3 |
| LN-3 | STD-CLS-061 | Lenses apply to `read`, to the base of an update and to a merge; `query`, `list_objects`, `history`, `read_range`, views, the reads of a process, `old` of a validation and the field indexes use the stored body (the reference model too). | Name the reads in the clause, then lens them and re-index on a step. Until then the `leave` upgrade is shown through `read`, and the limit is stated in its scenario. | **owner decision**; next RC and PH-3 |
| LN-4 | STD-CLS-061 | An `end` of an object stored in an older schema version: the model writes the stored body under the current schema version, the kernel the lensed body. | Fix the model; vector. | next RC |
| LN-5 | STD-CLS-061 | A change that names a schema version above the current one: accepted by the model, refused by the kernel (`MODEL.INVALID_VALUE`). | State the refusal; vector. | next RC |
| LN-6 | archive (STD-PROOF) | An exported archive carries the class declarations but not the steps. | Add the steps to the archive manifest. | next RC; PH-3 |
| LN-7 | STD-EXPR-003, STD-LGS-030 (F-9 of step 6) | A validation whose result is `null`: the kernel now follows STD-EXPR-003 (not violated); the model still counts it as violated; invariants unchanged. | Align the model, add a vector, decide the same for invariants (recommended: the same rule). | next RC |
| LN-8 | DSN-DVM-121, -122 | The kernel applies the steps one after the other and returns the schema version a body is given in; the design composes and caches a chain. | **Done** for the records (phase notes of this step); compose and cache when a benchmark asks for it. | PH-3 |
| LN-9 | STD-CLS-050 | Loading a declaration with a higher schema version is not a class change and leaves no step; the model's `load_genesis` also lowers a version. | State both in the clause. | next RC |
| LN-10 | STD-CLS-062 | Values are generated for scalar types only; with a required field of another type and no stored version a lens passes with `generated: 0`. | Report `total: false` when nothing was checked; generate the remaining types later. | next RC; PH-3 |

Open from 7b: DSN-DVM-108 beyond the classification and DSN-DVM-123 with FR-MODEL-087 (the migration process of a breaking change; the kernel refuses with `MODEL.MIGRATION_REQUIRED`) — PH-3; L2 residual functions of lenses.

### 3.2 Buk packages (7c)

| ID | Items | Finding | Recommended disposition | Target |
|---|---|---|---|---|
| PK-1 | STD-PKG-003, STD-CLS-023 | The genesis class `View` is declared because the package vectors ship views; view selection is not built. | Keep. | PH-3 (Workspace) |
| PK-2 | STD-PKG-003, -020 | The trial of an installation runs on sandbox branches of the real store; the branches, the archive and unused steps stay after a failed staging. | Clause: the trial leaves no change of the target and of the model. A discardable overlay and the removal of trial branches later. | next RC; PH-3 |
| PK-3 | STD-PKG-020 | "One step" at the merge is a trial followed by the application, not one storage transaction; a failure after a passed trial leaves what was applied. | A group flush over the applying commits and the declarations (DSN-DVM-006). | PH-3 |
| PK-4 | STD-PKG-024 | `buk_configure` and the configuration gate are built and the ten vectors pass; the clause stays unclaimed (DEC-108). | Claim with PH-3, when the Server surface for configuration exists. | PH-3 |
| PK-5 | STD-PKG-051 | A staging on `main` or `release` needs a verification record, but an installation made on a working branch reaches `main` by an ordinary change set without one (VER-CONF-6578 fails). | Build the merge check with STD-PKG-051 and make it a precondition of any production `main`. In PH-2 the `leave` Buk is installed by `buk_install` on `main` with its record. | **owner decision**; PH-3 |
| PK-6 | STD-PKG-030, STD-VER-082 | VER-CONF-6506 needs `upstream_changes`. | Build with the overlay work; the vector is outside the claim (§2). | PH-3 |
| PK-7 | STD-PKG-020, -023 | The Buk that declared a class is VAE-wide; during a trial the classes are declared for the whole VAE. | With LN-1. | with LN-1 |
| PK-8 | STD-PKG-004, -032 | Genesis Buks keep their PH-1 form (a signed manifest of classes, publisher `ubos`, no archive); their record carries the manifest hash. | STD-PKG-032 in PH-3: genesis Buks as archives with `buk_bootstrap`. | PH-3 |
| PK-9 | STD-PKG-011 | VER-CONF-6396 compares the text of an error. | Drop `details` from the vector (supersede it). | next RC |
| PK-10 | STD-VER-021 | The PostgreSQL adapter stores three members of a change-set record and drops any other silently. | Store the record as given, or refuse unknown members. | PH-3 (store) |
| PK-11 | STD-PKG-050 | The clean VAE of a verification is in memory with the model of the kernel only; the record is signed by the node of the verifying VAE. | State in the clause what a clean VAE contains. | next RC; with FG-3 |
| PK-12 | STD-PKG-022 | The kernel checks the permission of a package operation against the `grants` the caller passes; without `grants` nothing is checked. | The Server computes `grants` from the policy set of the target in its route for the package operations; the kernel refuses a package operation without `grants` on a protected target. | **owner decision**; PH-3 (Server route) |

Open from 7c: no HTTP or UBTP route for the package operations (PH-3); `forge install` is not built (PH-3).

### 3.3 Forge (7d)

| ID | Items | Finding | Recommended disposition | Target |
|---|---|---|---|---|
| FG-1 | DSN-FRG-201, STD-PKG-003 | Two scenario forms: PH-1 tests `kind: scenario` and the scenarios of a Buk `kind: buk`; only the latter are shipped. | Keep both; the `leave` Buk writes its acceptance scenarios as `kind: buk`. | step 22 |
| FG-2 | DSN-FRG-203, STD-PKG-020 | `forge test` runs a `kind: buk` test on the PH-1 fixture (genesis classes, no installation record, no configuration); the faithful run is `forge verify`. | Build the fixture by installing the packed archive once the trial is cheap (PK-2); step 22 relies on `forge verify`. | PH-3 |
| FG-3 | STD-PKG-050, STD-CONF-005 | `forge verify` signs the record with the public conformance key unless `--key` is given, and the signer is always the convention DID: a development VAE admits a record anyone can produce, and two verifiers cannot be told apart. | Give `buk_verify` an explicit signer (DID and key) and `forge verify` the option; a VAE admits only verifiers it trusts by `buk_trust`. Small; do it before the `leave` verification record is used as evidence. | **owner decision**; step 22 |
| FG-4 | STD-PKG-003 | An archive has no item for a custom value type; `forge pack` refuses such a project. | An item kind `value_type`, or the statement that a Buk declares classes only. | next RC |
| FG-5 | DSN-FRG-304 | Packing again after signing drops the signatures; the design text (detached signatures, Sigstore) is not what the standard defines. | CI signs after the last pack; reword DSN-FRG-304. | PH-3 |
| FG-6 | DSN-FRG-302 | A seed change without `valid` is packed with 2026-01-01; without `branch_kinds` it installs on every kind. | A seed states `valid`; make the default an error of `forge check`. | step 22 |
| FG-7 | DSN-FRG-101 | `forge check` does not check `views/` and `sheets/`, which `forge pack` ships. | Check them by the trial of an installation (with FG-2). | PH-3 |
| FG-8 | STD-CLS (LN-1, PK-7) | Class names are VAE-wide; two scaffolds with the same last label collide. | With LN-1; the `leave` Buk names its classes itself. | with LN-1 |
| FG-9 | DSN-FRG-301 | Reproducibility is shown on one machine. | A second platform in CI. | PH-3 |
| FG-10 | DSN-FRG-303 | Forge writes no `forge.lock`. | With `forge install`. | PH-3 |
| FG-11 | IF-FRG-001 | Unknown options of the project commands are ignored. | Refuse unknown options in one place. | step 22 |
| FG-12 | STD-PKG-050 | The clean VAE of `forge verify` does not enable the L2 host. | Add `--l2` as `forge conform` has, if the `leave` Buk ships `l2` logic. | step 22 |

### 3.4 The kernel on 1.0-rc11 (7e)

| ID | Items | Finding | Recommended disposition | Target |
|---|---|---|---|---|
| K11-1 | STD-TXN-051, STD-CTX-011, DSN-DVM-721 | `<seq>` of a compensation key is a journal position; the kernel journals a `decision` record the model does not, and now skips it when numbering calls. | Clause: `<seq>` is the number of the call within the process, not a journal position; a decision record is allowed in a journal. | **owner decision**; next RC |
| K11-2 | STD-TXN-051 | The kernel counts the rounds of calls, not the attempts of the process; keys stay unique. | Pass the attempt to the call record. | PH-3 |
| K11-3 | STD-ISA-001, STD-CONF-004 | The ABI catalogue lists `ask.input` (VER-CONF-3004 passes) although the host answers it with `LOGIC.NOT_AVAILABLE` and a stale message. | STD-CONF: the catalogue is the vocabulary of the ABI, not a claim of support; an unclaimed instruction answers `LOGIC.NOT_AVAILABLE` naming the instruction and its clause. Correct the message in the kernel. | **owner decision**; next RC; message step 22 |
| K11-4 | STD-TXN-090, DSN-DVM-744 | The due rules of workflow timers read the calendars of the branch of the instance; those of tasks still read `main`. | Read the branch of the task; the `leave` escalation is tried on sandbox branches when the Buk is staged. | step 22 |
| K11-5 | STD-TXN-090 | "The first instant of the next day in the business time zone": the kernel takes UTC; no business time zone exists. | Clause and a time zone on the business calendar. The leave sample organisation works in one zone and states its dates in UTC. | **owner decision**; next RC; step 21 states the assumption |
| K11-6 | STD-TXN-090 | The stored rule keeps `value` and `versions` beside `{expr, params, at}`. | Keep (additional members). | — |
| K11-7 | STD-TXN-090 | A sub-workflow is resolved before the token waits (a failure is retried); the model saves the wait first. | Keep; align the model. | next RC |
| K11-8 | STD-TXN-093, DEC-076 | The task `workflow_suspended` and the role `operations` are choices of this step; dead jobs open no task. | Fix the role name in the clause and open the same task for a dead job. | next RC; PH-3 |
| K11-9 | STD-TXN-081, -060 | After `timed_out` a deferred step keeps its pending change `pending` until an approval or the expiry; its held calls are compensated only then. | Clause: invalidate the pending change at the timeout. | next RC |
| K11-10 | DSN-NOD-230 | The resume timer of a waiting saga stays due and is claimed in every run of the timer job. | No resume timer while a saga waits for a pending change. | PH-3 |
| K11-11 | STD-TXN-091 | An action step that writes a business calendar while a `due` timer of its own instance waits meets its own recomputation (`TXN.HEAD_MOVED`, counted as a failure). | Recompute after the step commit. | PH-3 |
| K11-12 | STD-TXN-081 | A pending change whose saga key holds an `ok` of another process is invalidated with `LOGIC.CANCELLED`; the model has no such case. | Keep; add the case to the model. | next RC |
| K11-13 | STD-TXN-052; store (RP-4, B-10, E-5) | VER-CONF-2841 passes in memory and fails on PostgreSQL: the stored process record keeps the type and the reference of a trigger only, so `process_info` loses `replay` and `replay_id`. The clause is not claimed. | Store the trigger of a process in full on PostgreSQL (one store migration, with RP-4, B-10 and E-5 of earlier steps), so that the run of step 23 has identical outcomes for every file. | step 22 (before the run of step 23) |
| K11-14 | identifiers | IF-DVM-080…082 and IF-NOD-070 were in use inside the blocks given to the step. | **Done** (IF-DVM-083 used). | — |
| K11-15 | STD-TIME | `Snapshot::build` takes the day of an instant for classes whose valid time is a date. | **Done**. | — |

### 3.5 Open points of 7a (release notes, "Known limits" and "Choices made")

| Items | Open point | Recommended disposition | Target |
|---|---|---|---|
| STD-CLS-061, STD-PKG-030 | One schema step per class and Buk version; class declarations are those of the VAE. | With LN-1. | with LN-1 |
| STD-PKG-031 | Logic of an earlier version after a revert runs on the current schema version; whether it runs unchanged is not defined. | Define with LN-3 (the reads of a process). | next RC |
| STD-PKG-040 | An asset ended on the day it began cannot be made valid again: a removal merged on the day of the installation is undone by a revert only. | Keep; the leave scenarios remove on a later day. | step 21 (scenario dates) |
| STD-PKG-020 | Loader branches stay after the merge. | Remove them with the trial branches (PK-2). | PH-3 |
| STD-ISA-101, STD-PKG | The protocol binding of `needs_input` and of the package operations is not defined. | With dialogues and the Server routes. | next RC; PH-3 |
| FR-PKG-013 | Ledger opening entries as seed data are not in the candidate. | The `leave` Buk posts its opening balances by a scenario step or an annual grant, not as seed. | step 21; next RC |
| STD-TXN-093 | The threshold of three failures is fixed. | Keep. | — |

### 3.6 Findings of step 6 closed or moved by step 7

Closed by the clauses of 7a and the kernel of 7e: F-2, F-6, SG-1, SG-2, SG-4, SG-5, SG-9, SG-10, WF-1, WF-3, WF-5, WF-9, RP-3, AL-3…AL-6, AL-8, AL-9. SG-3 is stated in the clause (the evidence pack stays with PH-3). **F-9** is decided: STD-EXPR-003 governs, a validation whose result is `null` is not violated; the kernel follows it since 7b and the model and a vector follow in the next RC (LN-7). In the candidate and not built in PH-2 (DEC-108): WF-2 (STD-ISA-101), RP-1 and RP-2 (STD-TXN-052). RP-4, B-10 and E-5 (members of the PostgreSQL process record) were routed to step 7 and are not done; they are K11-13 above. Findings routed by earlier reports to steps 8–20 are due in PH-3 (DEC-108).

## 4. Open items

- **Owner decisions.** Each with the recommendation of §3; the Chinese summary is `docs/reports/ph2-step7-report-zh.md` §4.
  1. LN-1 with PK-7 and FG-8 — class declarations are VAE-wide: keep, and state it in the next RC.
  2. LN-3 — lenses on `query`, `history` and the other reads: clause in the next RC, kernel in PH-3; the `leave` upgrade is shown through `read`.
  3. PK-5 — the merge check of verified Buks (STD-PKG-051): PH-3, as a precondition of any production `main`.
  4. PK-12 — the Server computes the `grants` of a package operation: with the Server route in PH-3.
  5. FG-3 with PK-11 — an explicit signer for `buk_verify`: build in step 22.
  6. K11-3 — the ABI catalogue is a vocabulary, not a claim of support: STD-CONF in the next RC.
  7. K11-5 — a business time zone: clause in the next RC; the leave sample organisation uses UTC.
  8. K11-1 — `<seq>` of a compensation key is the number of the call: clause in the next RC.
  9. The next release candidate (1.0-rc12): not before step 22. No finding blocks the `leave` Buk; the findings of steps 21–23 are collected with those of this report and 1.0-rc12 opens with PH-3. A gap that step 22 cannot work around is the exception (RSK-028).
  10. K11-13 — the trigger of a process stored in full on PostgreSQL: do it in step 22, so that VER-CONF-8421 is met for every file at step 23.
- **Tag.** The owner signs `bpa-v1.0.0-rc11` (DEC-107 item 2); the candidate is frozen with the tag.
- **VER-CONF-8421.** Met for the claimed vectors (EXIT-2-20: 2,349 of 2,349 on both backends, identical). Its wider criterion — identical outcomes for every file — is missed by one unclaimed vector (VER-CONF-2841, item 10); the run is repeated at step 23.
- **Kernel changes proposed for step 22**, all small: FG-3, FG-6, FG-11, FG-12, K11-3 (message), K11-4, K11-13.
- **Next.** Step 21 (leave requirements, scenarios, the sample organisation and expected balances); its plan goes to the owner first.

**Owner decision (2026-12-22, DEC-109).** The default suggestions of the step report were confirmed.

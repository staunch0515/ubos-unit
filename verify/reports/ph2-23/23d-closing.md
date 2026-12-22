# PH-2 step 23d — closing round before the acceptance (kernel, runner, tests, demonstration)

> DEC-114. Date: 2026-12-22. Base commit `dafa99f`. Workstation: linux x86-64, PostgreSQL 16.
> This part closes the findings AC-1, AC-2 and AC-4 of `README.md` §6 and builds three of the
> tests that AC-5 names as never built. The requirement files, the decision records and
> `ci.yml` are changed by the coordinating session, not here. All runs use the debug build
> (`CARGO_PROFILE_DEV_DEBUG=0`) except the events and the jobs suite (release build, as in CI;
> see CL-2). Run reports: `runs/23d-*`, listed in `SHA256SUMS`.

## 1. AC-2 — a scenario step names its principal

Since BPA 1.0-rc10 the maker of a change set does not approve it. The in-process runner of
`forge test` passed SCN-004 because the scenario named an approver in the input of the step;
the UBTP runner has one session, whose principal the Server takes as the approver, so the
approval answered `IAM.DENIED`.

| Change | Where |
|---|---|
| A step may carry `as: <principal>`. In process the runner gives the operation that principal (and names it as the approver of an `approve` or `reject` that names none) | `crates/ubos-forge/src/test.rs` |
| Over UBTP the runner opens a second session of the `dev` preset for that principal on the same Server, keeps it for the test and runs the step over it | `crates/ubos-forge/src/ubtp_test.rs`; `Auth::DevAs` in `crates/ubos-sdk/src/session.rs` |
| The approval step of SCN-004 main is the step of the approver | `verify/scenarios/tools/gen_scenarios.py`, regenerated `tests/scn-004.yaml`; `verify/scenarios/README.md` |

Nothing in the runners names a scenario. Result: 40 of 40 tests in process in memory and on
PostgreSQL, 40 of 40 over WebSocket and over HTTP (2 verified in process only, as before) —
`runs/23d-scenarios-memory.json`, `-postgres.json`, `-ubtp-ws.json`, `-ubtp-http.json`.

## 2. AC-4 — a real defect of the PostgreSQL store, not test isolation

**Cause.** A commit on PostgreSQL wrote the became-effective timers of the segments it
touched under random identifiers. A later commit that leaves a future segment in place
names its timer again (the plan is computed from the whole timeline), so the segment had two
timer rows. When the clock passed the start, the tick put two `BecameEffective` events with
the same effect identifier into the outbox; the unique index `outbox_effect` refused the
second, the transaction of the tick failed, and it failed again on every tick: no
became-effective event of that VAE was released any more. The memory store keeps timers by
key and did not show it — a backend divergence. SCN-006 A1 (two future versions of one
object) is the test that left such a VAE in the database; the suites that ran later on the
same database logged the error of that tenant on every tick.

**Fix (generic, three parts).**

| Part | Where |
|---|---|
| The identifier of a timer is derived from the VAE, the branch, the object, the start and the version hash, and the write of a timer that exists resets it (`ON CONFLICT … DO UPDATE SET fired_at = NULL`): one timer per segment start, as in memory | `crates/ubos-store/src/pg.rs` |
| The tick pushes one event per effect identifier of a batch | `crates/ubos-dvm/src/transactions.rs` |
| A push of the tick under an identifier the outbox holds is not a second effect, on both stores (`outbox_push`; PostgreSQL `ON CONFLICT (tenant_id, vae_id, effect_id) DO NOTHING`). This also covers a tick that stopped between the push and the removal of its timer. `outbox_append`, the write of a commit, is unchanged | `crates/ubos-store/src/pg.rs`, `crates/ubos-store/src/lib.rs` |

No migration was needed (number 0031 is not used). A database that already
holds duplicate timer rows is expected to recover at its next tick, since the push is
idempotent and fired timers are removed; this was not run against such a database.

**Test.** `crates/ubos-dvm/tests/became_effective.rs` (VER-CONF-8429), both backends: before
the fix the first test failed on PostgreSQL with the storage error and the second failed in
memory as well; both pass on both backends now. **Logs.** The events and the jobs suite on the database that holds
the tenants of the two UBTP runs: 15 of 15 and 13 of 13, no line with
`NOD.STORAGE_UNAVAILABLE` (`runs/23d-events-suite.txt`, `runs/23d-jobs-suite.txt`; before:
1,405 and 616 lines).

## 3. AC-5 — three tests that were never built

| Item | Requirement | Test | Result |
|---|---|---|---|
| VER-CONF-8431 | FR-PKG-044 | part `rollback` of `verify/scenarios/server/scn_packages.py` (19 checks, over the package routes and UBTP of a Server) and the kernel test `an_upgrade_with_a_lens_is_rolled_back_and_its_data_stays_readable` of `crates/ubos-dvm/tests/packages.rs` | pass in memory and on PostgreSQL: `runs/23d-scn-packages-memory.json`, `-postgres.json` (65 of 65 checks each) |
| VER-FAULT-2102 | FR-TXN-061 | `fault_a_crash_at_any_commit_of_a_saga_runs_every_step_once`, `fault_a_crash_at_any_commit_of_a_compensation_compensates_once` in `crates/ubos-dvm/tests/sagas.rs` | pass on both backends |
| VER-FAULT-2103 | FR-FLOW-062 | `fault_instances_in_flight_continue_once_after_a_crash` in `crates/ubos-dvm/tests/workflows.rs` | pass on both backends |

Notes on what the tests are and are not:

1. **Rollback (STD-PKG-031).** The revert of an upgrade restores the content of the earlier
   version and the Buk record (version, archive root, schema versions); it does **not** lower
   the schema version of a class. After the rollback a record written before the upgrade has
   its stored version back (same version hash) and is read in the current shape through the
   lens; the records written after the upgrade stay stored as written and readable. The
   scenario checks exactly that. Over UBTP a read has no schema-version selector, so the
   scenario reads stored bodies through a list (not lensed, DM-5 of step 22c); the kernel test
   adds the reads with `schema_version: 1`.
2. **A defect found and fixed by the scenario.** The revert of an upgrade that adds a
   required field and changes an object of that class (here: the seed) failed with
   `MODEL.CONSTRAINT_VIOLATED`: the restored version, stored in schema version 1, was checked
   against the current declaration without its lens. `validate_state` now checks the body in
   the current shape (`crates/ubos-dvm/src/versioning.rs`), as a read gives it.
3. **The fault tests crash an engine, not an operating-system process.** On PostgreSQL the
   engine and its connections are dropped at a chosen commit and another engine opens the
   VAE; in memory the run is interrupted at the same point. Every commit boundary of the saga
   is a crash point (19 points of the 11 commits, with a second crash one commit later), so
   the cases "between two steps" and "between the commit of a step and the record of its
   outcome" are both covered. A killed Server process is the subject of the node suites
   (events: `crash_recovery`, `failover`). The simulations that FR-TXN-061 and FR-FLOW-062
   also state (method SIM) are not built.

## 4. AC-1 — SCN-608 postconditions 1 and 2 in the demonstration

`buks/leave/demo/run.py` reads, immediately before the upgrade is staged and after its
change set is merged, the stored versions of every `LeaveRequest` and `LeaveBalance` (a list:
the stored body and the hash of the stored version) and the entries of the 26 ledger accounts
(12 employees and the type account, two leave types). Two checks were added:

| Check | Result on both backends |
|---|---|
| Postcondition 1: the 19 requests of R001 … R020 that are stored (R003 was refused at submission and has no object) have the same stored body and version hash, and no `reason_code` stored | pass |
| Postcondition 2: the 24 balance objects and the entries of the 26 ledger accounts are equal | pass |

`runs/23d-demo-memory.json`, `runs/23d-demo-postgres.json`: 55 of 55 checks, 45 of 45
requests, 90 of 90 ledger entries, 24 of 24 balance rows; `runs/23d-leave-build.txt`: the
archive roots of step 22. Alternate flow A2 of SCN-608 still runs in `forge test` only.

## 5. Checks

| Check | Result | Report |
|---|---|---|
| `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `check_deps.py`, `gen_registry.py --check` | exit 0 each | `runs/23d-gates.txt` |
| `cargo test --workspace --locked` in memory | 299 passed, 0 failed (293 at step 23: +2 became-effective, +2 saga faults, +1 workflow fault, +1 rollback) | `runs/23d-workspace-tests-memory.txt` |
| the same with `UBOS_TEST_DATABASE` | 299 passed, 0 failed | `runs/23d-workspace-tests-postgres.txt` |
| `cargo test -p ubos-forge --test conformance`, memory and PostgreSQL | pass | `runs/23d-conformance-test-memory.txt`, `-postgres.txt` |
| `forge test verify/scenarios`, memory, PostgreSQL, UBTP WebSocket, UBTP HTTP | 40 of 40 each | `runs/23d-scenarios-*.json`, `.txt` |
| events and jobs suites on the database of the UBTP runs (release build) | 15 of 15, 13 of 13, clean output | `runs/23d-events-suite.*`, `runs/23d-jobs-suite.*` |
| `scn_packages.py`, memory and PostgreSQL | 65 of 65 checks each | `runs/23d-scn-packages-*.json` |
| `buks/leave/build.sh`; demonstration, memory and PostgreSQL | pass; 55 of 55 each | `runs/23d-leave-build.txt`, `runs/23d-demo-*.json` |
| `docs/tools/regen_all.sh` | system volume: 0 warnings, 0 Must gaps, and one error, `undefined DEC-114` — the record is written by the coordinating session; standard, finance requirements and leave sample: errors 0 | — |

## 6. Findings of this part

| # | Finding | Effect | Proposal |
|---|---|---|---|
| CL-1 | **After the revert of an upgrade, the upgrade cannot be staged again.** A later version that ships an object the reverted upgrade had created (here the lens) is refused at staging: `PKG.VALIDATION_FAILED` with `QRY.NOT_FOUND_AT_TIME` — the revert ends such an object from the start of its timeline, and the installer then writes an `update` on the empty timeline. The same version again is refused with `TXN.ALREADY_EXISTS` for its loader branch. Not fixed here: the write over an object with an empty timeline needs a decision (a `create` over an existing object identifier is refused by design). The rollback itself and the data are not affected | after a rollback (FR-PKG-044) the corrected upgrade cannot be installed on that VAE | fix in the kernel before a Buk upgrade is rolled back in earnest; a test belongs to VER-CONF-8431 |
| CL-2 | **The case `crash_recovery` of the events suite fails in a debug build**, on the base commit as well (checked with a build of `dafa99f`): a `ping` sent while the deliveries of earlier pings write the same account answers `TXN.HEAD_MOVED`, and the case does not retry. In the release build (CI, step 23, and here) the case passes; presumably the 60 pings finish before the deliveries start. `runs/23d-events-suite-debug.txt` | the suite depends on timing; a client that writes an object while a handler writes it gets a conflict it must retry | let the case retry on `TXN.HEAD_MOVED`, or decide whether such writes should merge |
| CL-3 | `forge test` over UBTP opens the session of a step's principal with the `dev` credentials of the preset; on a Server with another preset a step with `as` cannot run | none for the scenario project, which runs on the `dev` preset | none now |

## 7. Identifiers

New: VER-CONF-8429, VER-CONF-8431, VER-FAULT-2102, VER-FAULT-2103 (UBS-VER-12). Not used of
the numbers reserved for this part: migration 0031, IF-DVM-074 … 079, VER-CONF-8432 … 8436,
VER-FAULT-2104 … 2109.

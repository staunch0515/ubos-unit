# PH-2 step 23 — acceptance reruns and inspection records (parts 23a, 23b)

> DEC-113. Date: 2026-12-22. Base commit `d363323`; the reruns use the release build of
> `c3376c2` (the base with the two renames of §1.1). Workstation: linux x86-64, PostgreSQL 16.15.
> This report prepares the owner's acceptance decision; it does not make it. Part 23c (the
> acceptance report for the owner) is written by the coordinating session.

## 1. Reruns (23a)

All runs use `cargo build --release --workspace --locked`. The reports are in `runs/`; the
conformance reports are signed by the runner key of `forge conform`, the demonstration reports
carry the archive roots of the Buk, and `SHA256SUMS` lists every file of `runs/`.

### 1.1 Renames before the inspection (DEC-112 item 4)

| File | Change |
|---|---|
| `crates/ubos-forge/src/pack.rs` | the example of a doc comment names `purchase-order` and `acme-stock` |
| `crates/ubos-forge/tests/buk.rs` | the fixture Buk is `acme.stock` with the class `StockItem` |

`grep -rni leave crates/` afterwards: only the English verb, leaves of hierarchies and trees —
classified in `purity-scan.md`. The test `buk` passes (2 of 2).

### 1.2 Results

| # | Rerun | Memory | PostgreSQL 16 | Evidence |
|---|---|---|---|---|
| 1 | `buks/leave/build.sh`: `forge check`, `test`, `pack`, `sign`, `verify` of 1.0 and 1.1, and 1.1 as the upgrade of 1.0 | pass: tests 12 of 12 and 14 of 14; 10 verification checks for each; the archive roots of step 22 | — (Forge runs in memory) | `runs/leave-build.txt` |
| 1 | Leave demonstration `buks/leave/demo/run.py` | **pass**: 53 of 53 checks; 45 requests, 90 ledger entries, 24 balance rows equal | **pass**: the same numbers | `runs/leave-demo-memory.json`, `runs/leave-demo-postgres.json`, `scenarios.md` |
| 2 | `forge conform`, all profiles of BPA 1.0-rc11, 2,564 vector files | 2,382 pass, 80 fail, 102 not applicable | 2,382 pass, 80 fail, 102 not applicable; **0 files with a different outcome** | `runs/conformance-memory.json`, `runs/conformance-postgres.json` (signed), `conformance.md` |
| 2 | The claim of the kernel: 2,349 vectors | **2,349 pass, 0 fail** | **2,349 pass, 0 fail** | `conformance.md` |
| 2 | `cargo test -p ubos-forge --test conformance` | pass: 2,349 run, 215 skipped | pass: 2,349 run, 215 skipped | `runs/conformance-test-memory.txt`, `-postgres.txt` |
| 3 | `cargo test --workspace --locked` | 293 pass, 0 fail (83 targets) | 293 pass, 0 fail (`UBOS_TEST_DATABASE`) | `runs/workspace-tests-memory.txt`, `-postgres.txt` |
| 3 | `ubos-ledger-suite` | 7 of 7 | 7 of 7 | `runs/ledger-suite-memory.json`, `-postgres.json` |
| 4 | PH-1 regression | see §4 | see §4: **one scenario fails over UBTP (AC-2)** | `runs/ph1/`, `traceability.md` §7 |
| 5 | Formal models `verify/models/check.sh ci` | 8 of 8 models without error | — | `runs/models-ci.txt` |
| 6 | `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --locked -- -D warnings`; `check_deps.py`; `gen_registry.py --check` | clean; clean; 0 errors; current (121 codes) | — | `runs/gates.txt` |

The 80 failing and 102 not applicable files are outside the claim: clauses the kernel does not
implement yet and the 17 superseded vectors (`conformance.md` lists the clauses). No outcome
differs from the runs of step 22b.

## 2. Inspection records (23b)

| Record | Result | File |
|---|---|---|
| VER-INSP-0002, Buk purity of the kernel | **pass** — 176 hits of the scan terms in `crates/`, each classified, 0 findings; the 12 kernel files of step 22b are generic | `purity.md`, `purity-scan.md` |
| SCN-601 … SCN-608 per backend | **8 of 8 pass in memory and on PostgreSQL** | `scenarios.md` |
| Traceability of the 117 PH-2 requirements | 106 Must: **93 with passing evidence, 13 incomplete**; 11 Should: 5 and 6 | `traceability.md` |

Scenario table (from `scenarios.md`):

| Scenario | Memory | PostgreSQL 16 |
|---|---|---|
| SCN-601 A short leave request is approved by the manager | pass | pass |
| SCN-602 A request beyond the balance is refused | pass | pass |
| SCN-603 A request of more than three days needs two approvals | pass | pass |
| SCN-604 Self-approval is refused | pass | pass |
| SCN-605 An undecided request escalates after two business days | pass | pass |
| SCN-606 An approved request is cancelled and the days return | pass | pass |
| SCN-607 Annual grant and year-end carry-over | pass | pass |
| SCN-608 The package is upgraded and old requests stay readable | pass (AC-1) | pass (AC-1) |

The tools `verify/tools/conf_compare.py`, `scn_leave.py`, `purity_scan.py` and `trace_ph2.py`
write the four generated reports from the files of `runs/` and from `results.json` (the index of
the results per verification item, suite program and regression row, and the assessments of the
requirements with incomplete evidence). `scn_leave.py` and `trace_ph2.py` have `--check`.

### 2.1 How the traceability report counts evidence

A requirement has passing evidence when a method it states is shown at step 23 by (a) a PH-2
verification item that names it and passed, (b) for CONF, a clause of BPA 1.0-rc11 that satisfies
it and whose claimed vectors all pass on both backends, or (c) a test target or suite program that
names it and passed. Membership of a design item in a suite is not counted. This is stricter than
the structural traceability of `60-verification/23-trace-ph2.md`, which shows 0 Must gaps.

The 13 Must requirements with incomplete evidence (each assessed in `traceability.md` §3):

| Group | Requirements |
|---|---|
| The stated fault test, simulation or benchmark was not built; the function passes its conformance tests | FR-TXN-061, FR-FLOW-062, FR-ANL-023 |
| The stated scenario is a fund scenario (deferred, DEC-022) or belongs to the finance scenarios of PH-3; the kernel part passes its vectors | FR-LEDG-062, FR-LEDG-072, FR-TIME-042, FR-TIME-043, FR-TIME-044 |
| The stated scenario or usability test needs the Workspace (PH-3, DEC-108) | FR-FLOW-054 |
| No scenario exercises it (rollback of an upgrade) | FR-PKG-044 |
| Security test not possible while the `dev` preset is unrestricted (DEC-112 item 3) | FR-PKG-032 |
| Evidence exists, the record is missing or labelled with another method | FR-FILE-011, FR-FLOW-046 |

## 3. Exit criteria of PH-2

| Criterion | Status at step 23 | Evidence |
|---|---|---|
| EXIT-2-01 | Deferred to PH-3 (DEC-108) | — |
| **EXIT-2-02** | **Met.** The models of approvals and sagas were checked at the stated bounds in step 2 (DEC-097); the CI bounds were rerun here without error | `verify/models/reports/approval.exhaustive.txt`, `saga.exhaustive.txt`; `runs/models-ci.txt` |
| EXIT-2-03 | Withdrawn (DEC-022) | — |
| EXIT-2-04 | Withdrawn (DEC-108); replaced by EXIT-2-21 | — |
| EXIT-2-05 … EXIT-2-11 | Deferred to PH-3 (DEC-108) | — |
| EXIT-2-12 | Withdrawn (DEC-022) | — |
| EXIT-2-13 | Withdrawn (DEC-023) | — |
| EXIT-2-14 | Deferred to PH-3 (DEC-108) | — |
| **EXIT-2-15** | **Not met as written.** (1) 93 of the 106 Must requirements have passing evidence by a stated method; 13 do not (AC-5). (2) Every PH-1 suite that can run on the workstation passes, except one scenario over UBTP (AC-2); the reference-environment benchmarks and the full-size runs were not repeated (§4) | `traceability.md`, `runs/ph1/` |
| EXIT-2-16 … EXIT-2-19 | Withdrawn (DEC-108) | — |
| **EXIT-2-20** | **Met.** 2,349 claimed vectors of 1.0-rc11 pass in memory and on PostgreSQL; the outcome of each of the 2,564 files is identical | `runs/conformance-memory.json`, `runs/conformance-postgres.json`, `conformance.md` |
| **EXIT-2-21** | **Met, with the four limits of §5.** The `leave` Buk is built, signed and verified by Forge, installed, and upgraded with a lens; SCN-601 … SCN-608 pass on PostgreSQL (and in memory); the balances equal the expected results (MET-BIZ-006); 0 lines of leave-specific kernel code (MET-BIZ-005) | `runs/leave-build.txt`, `runs/leave-demo-postgres.json`, `scenarios.md`, `purity.md` |

## 4. PH-1 regression

The full table is `traceability.md` §7. In short:

| Area | Result |
|---|---|
| Conformance claim (includes the PH-1 releases), prototype vectors | pass on both backends |
| Workspace tests | 293 pass, 0 fail on both backends |
| Store suite, properties (10,000 cases), simulation (2,000 seeds), fault (40 crashes), replay, L2 escape (382), round trip | pass |
| `forge test verify/scenarios` in process | 40 of 40 in memory and on PostgreSQL |
| **`forge test verify/scenarios --backend ubtp`** | **39 of 40 over WebSocket and over HTTP: SCN-004 main fails (AC-2)** |
| Server suites: host 12 of 12, events 15 of 15, jobs 13 of 13, auth 13 of 13 (both backends), protocol 137 vectors on three bindings, isolation 544 of 544, hygiene 15 of 15 | pass (AC-4 for the logs of events and jobs) |
| `scn_server.py` 19 of 19, `ops_suite.py` 33 of 33, `scn_packages.py` 46 of 46 on both backends, `dev_loop.py` | pass |
| SDK suite (Rust and TypeScript, both bindings), engineering UI walk-through (both bindings) | pass |

Not rerun, with the reason (`traceability.md` §7): the reference-environment benchmarks
(EXIT-1-09, EXIT-1-17 — the 13 open gaps of PH-1); the full sizes of the property, simulation and
fault suites; coverage and mutation; replay on the other two platforms; the formal models at the
full bounds; the operations suite from the packaged archive (it ran with `--binary`).

## 5. The four limits of the demonstration (DEC-112)

1. **The Buk's approvals are its own port logic (LV-5).** The approver ladder of the `leave` Buk
   is decided by the Buk's ports and decision tables, not by the kernel's approval requirements,
   because the kernel cannot yet derive approvers from object data.
2. **The `dev` preset is unrestricted (DM-7).** The Server computes no grants from the policy set;
   the demonstration does not show that an employee cannot act as an approver through the API.
3. **The Buk keeps balance objects beside the ledger (LV-10).** Logic cannot read a ledger balance,
   so the Buk maintains `LeaveBalance` objects; the demonstration compares both with the expected
   results.
4. **Lists are not lensed (DM-5).** After the upgrade a list returns objects in the version they
   were written in; a read of one object applies the lens.

All four are assigned to 1.0-rc12 or PH-3 by DEC-112.

## 6. Findings for the owner

| # | Finding | Severity | Proposal |
|---|---|---|---|
| AC-1 | **SCN-608 is shown with two gaps.** No check of the demonstration asserts postcondition 1 (the stored content of R001 … R020 byte-identical before and after the upgrade); postcondition 2 is shown indirectly (reads through the lens); alternate flow A2 (invalid `reason_code`) runs in `forge test` in memory only, not through the Server | low | add two checks to `demo/run.py` in PH-3 with LV-1; accept as is |
| AC-2 | **PH-1 regression: SCN-004 main fails over UBTP on both bindings** — step 24 (approve the change set) answers `IAM.DENIED` (`runs/ph1/scenarios-ubtp-ws.json`, `-http.json`). Since BPA 1.0-rc10 (PH-2 step 6f) the maker of a change set — who opened it, submitted it or wrote its commits — cannot approve it (`crates/ubos-dvm/src/approvals.rs`); the UBTP scenario runner (`crates/ubos-forge/src/ubtp_test.rs`) drives every step with one session principal. The kernel behaves as the standard says (separation of duties); the runner and the scenario file need a second principal. The same scenario passes in process on both backends. Not fixed here: not trivial | medium — a test-harness regression, not a kernel fault; EXIT-1-19 evidence does not repeat | fix the runner with LV-1 (a principal per step) in PH-3, or before the acceptance if the owner wants EXIT-2-15 clean |
| AC-3 | **CI has not run on the working branch.** `ci.yml` runs on pushes to `main` and on pull requests; the branch is 130 commits ahead of `main` with no pull request, so no commit of PH-2 has a check run, and AC-2 went unnoticed since step 6f. The jobs of `ci.yml` were run by hand in this step, but `forge test --backend ubtp` is not among the PH-2 step checks | medium (process) | add the working branch to the triggers of `ci.yml`, or merge to `main` at each step |
| AC-4 | **Storage errors in the logs of passing suites.** The outputs of the events and jobs suites carry 1,405 and 616 lines `NOD.STORAGE_UNAVAILABLE … duplicate key value violates unique constraint "outbox_effect"` from the tick and the work tick of two tenants, `t…-27/acme`. The tenants were left in the shared test database by the UBTP scenario run (the test with index 27 of the WebSocket and of the HTTP run — SCN-006 A1 by the order of the report); every later Server on that database repeats the error on each tick. The suites pass. Cause not examined (no bug hunt in this step) | unknown — a tick that fails permanently for a tenant would matter in production | examine in PH-3: reproduce with that test of `forge test --backend ubtp` and a second Server on the same database |
| AC-5 | **13 PH-2 Must requirements lack passing evidence by a method they state** (§2.1). Three stated fault, simulation or benchmark tests were never built (FR-TXN-061, FR-FLOW-062, FR-ANL-023; recorded as open in VER-CONF-8418 and -8419); five depend on deferred fund or PH-3 finance scenarios; one on the Workspace; FR-PKG-044 and FR-PKG-032 have no scenario or security test; two are record gaps. The structural trace hid this because it counts suite membership | medium — decides EXIT-2-15 | the owner's disposition per group: move the stated method or the requirement to PH-3 by a decision with a **Phase note**, or build the missing tests before closing PH-2 |
| AC-6 | `gen_traceability.py` did not read the long form of a range (`FR-LOGIC-101 … FR-LOGIC-105`) in three **Satisfies** fields, so FR-LOGIC-102 … -104, FR-MODEL-072, -073 and FR-RULE-032, -033 missed a clause in the trace. Fixed in this step (a trivial fix); the trace files were regenerated | low, fixed | — |

Also seen, not counted as findings: `ubos-proto-suite` logs `MODEL.REFERENCE_INVALID: unknown class
Subscription` twice while passing; `forge conform` exits 1 because unclaimed vectors fail, which
is expected.

## 7. How to repeat

```
cargo build --release --workspace --locked
bash buks/leave/build.sh
python3 buks/leave/demo/run.py --binary target/release/ubos-server --forge target/release/forge \
    --report <file> [--backend postgres --database <url>]
target/release/forge conform --vectors standard/vectors \
    --profiles Core,Bitemporal,Ledger,Proof,Governance,Protocol --build <commit> \
    --report <file> [--backend postgres --database <url>]
cargo test --workspace --locked --release           # and with UBOS_TEST_DATABASE=<url>
TLC_WORKERS=2 bash verify/models/check.sh ci
python3 verify/tools/conf_compare.py verify/reports/ph2-23/runs/conformance-memory.json \
    verify/reports/ph2-23/runs/conformance-postgres.json --out verify/reports/ph2-23/conformance.md
python3 verify/tools/scn_leave.py
python3 verify/tools/purity_scan.py --out verify/reports/ph2-23/purity-scan.md
python3 verify/tools/trace_ph2.py
```

The PH-1 suites were started as in `.github/workflows/ci.yml`, with the release binaries.
The PostgreSQL runs used a test role with its own databases, dropped after the step.

## 8. Closing round 23d (DEC-114) — records part

The owner confirmed the closing round on 2026-12-22 (DEC-114). This section records its records
part; §1 … §7 stay as written at 23a and 23b. No test was re-run for it: the evidence is that of
the signed reruns of §1.

| Requirements | Change | Evidence in the traceability report |
|---|---|---|
| FR-LEDG-062, FR-LEDG-072, FR-TIME-042, FR-TIME-043, FR-TIME-044 | **Verification** states the method used in PH-2, CONF; a phase note names the part that stays with the finance scenarios in PH-3 | VER-CONF-8437 (new): the claimed vectors of STD-KIND-026, -027, -028, STD-TIME-031 and -042 on both backends, and the cases `periods`, `matching`, `restatement` of the ledger suite |
| FR-FILE-011 | a record gap closed; the method stays CONF | VER-CONF-8438 (new): the case `file_versions` of `ubos-events-suite` |
| FR-FLOW-046 | **Verification** INSP → CONF; no separate inspection record | VER-CONF-8416 (step 3 compares the approval evidence: one schema), STD-LGS-043 |
| FR-ANL-023, FR-FLOW-054, FR-PKG-032 (Must) | moved to PH-3 with a phase note | no longer PH-2 requirements |
| FR-EVT-053, FR-FLOW-083, FR-LEDG-063, FR-MODEL-087, FR-TIME-045, FR-TXN-064 (Should) | moved to PH-3 with a phase note | no longer PH-2 requirements |

`traceability.md` was regenerated (`results.json` has the two new items):

| | at 23b | after the records part of 23d |
|---|---|---|
| PH-2 requirements | 117 (106 Must, 11 Should) | 108 (103 Must, 5 Should) |
| Must with passing evidence | 93 | 100 |
| Must with incomplete evidence | 13 | 3: FR-FLOW-062, FR-PKG-044, FR-TXN-061 |
| Should with incomplete evidence | 6 | 0 |

The three remaining requirements get their tests in 23d (DEC-114 item 4), with the fixes of AC-1,
AC-2 and AC-4. AC-3: `ci.yml` also runs on pushes to `claude/**`. What the changed methods leave
open is in the Evidence field of VER-CONF-8437: breaks as tasks with age, owner and resolution
code (FR-LEDG-072), the read of an original result with `time=` after the merge of a correction
branch (FR-TIME-044), the property test of FR-TIME-042 and the scenarios SCN-104 and SCN-107.

The release build of BPA 1.0-rc11 did not change: `standard/tools/bpa/scope.py` reads, for
1.0-rc11, the phase a requirement had before DEC-108 and every later decision, so the nine
moves of DEC-114 leave the scope of the candidate as released.

---
id: UBS-PH-2
title: PH-2 — Governance Kernel and a First Small Business Package (Leave Requests)
status: complete
phase: PH-2
depends_on: [UBS-PH-00, UBS-PH-1]
---

# PH-2 — Governance Kernel and a First Small Business Package (Leave Requests)

**Phase note:** Re-planned by DEC-108 (2026-12-22). PH-2 was "First Business Package (Basic
Finance) and Production Server" (DEC-022, DEC-085). Development took too long, so PH-2 no
longer builds the Basic Finance system, the production edge or the clients. It completes the
governance kernel (steps 0–7 of §11) and validates it end to end with a very small
leave-request system, the `leave` Buk (steps 21–23). Steps 8–20 and every requirement, design,
scenario and verification item that was neither built in steps 0–6 nor needed by the trimmed
step 7 or by steps 21–23 moved to PH-3 with a phase note. IDs are unchanged.

## 1. Goal and business value

PH-2 proves that a business package can be built, installed, upgraded and run on the kernel
without kernel code of its own. It completes the governance kernel on PostgreSQL — money and
periods, approvals and work, decision tables and rule operations, durable work, schema
evolution with lenses and the Buk package lifecycle — under BPA 1.0 release candidates, and it
delivers one small business package, the **leave-request** Buk (`leave`), which uses these
capabilities together: leave balances kept by double entry in days, approvers chosen by a
decision table with segregation of duties, escalation on the business calendar, deduction on
approval and reversal on cancellation, an annual grant with year-end carry-over, and a later
Buk version read through a lens. It delivers the first evidence for business goal **G2** (an
application without kernel changes): the `leave` Buk runs with zero kernel code specific to
it. The Basic Finance Buk, the comparison with the owner's Java system (DEC-026), the HA
Server, the production edge and the clients follow in PH-3 (DEC-108).

Measurable outcomes:
1. The `leave` Buk is packed, signed and verified by Forge, installed, and upgraded with a
   lens; the leave scenarios (SCN-601 … SCN-608, step 21) pass in memory and on PostgreSQL
   (MET-QUAL-023).
2. Every leave balance of the sample organisation equals the independently computed expected
   result (MET-BIZ-006), with 0 lines of leave-specific kernel code (MET-BIZ-005).
3. Every vector the kernel claims of the latest BPA 1.0 release candidate passes in memory and
   on PostgreSQL with identical outcomes (MET-QUAL-022, DEC-024).
4. The formal models of approvals and sagas are checked with 0 violations (met in step 2).
5. Every PH-2 Must requirement is covered by passing verification items, and all PH-1 suites
   still pass.

## 2. Systems and components in scope

| System | Components | Depth |
|---|---|---|
| BPA | 1.0 release candidates rc8…rc11, and a later candidate if the `leave` Buk finds a kernel gap (DSN-BPA-010); BPA 1.0 final is released in PH-3 | extended |
| DVM | built in steps 3–6: currencies and rates, business calendars, double entry, periods and close, restatement, matching, balance projections; deferred commits, approvals and segregation of duties, tasks, SLAs and escalation, delegation; decision tables, rule attachments, simulation, rule tests; connectors and effects, sagas, workflows and timers, replay and backfill. Step 7: schema evolution and lenses, the Buk installation registry with install, upgrade, rollback and removal, `due` timers, the poison policy — in memory and on the PostgreSQL adapter | extended |
| NOD | the single-node Server of PH-1 with the routes of the built kernel modules (ledger, pending changes, work, replay and backfill) and the Buk lifecycle of step 7c; from step 22b the package routes of the operator API and due work on request on the test clock (IF-NOD-067…069) | extended |
| FRG | simulator (`forge simulate`), dependency resolution and lock, `forge new`, `pack`, `sign`, `verify` | extended |
| Buks | `leave`: Employee (name, department, manager), LeaveType (annual, sick), leave balances as a ledger in days, LeaveRequest (from, to, days, type, status); two versions, the second adding a field to LeaveRequest | new |

Not in scope (moved to PH-3 by DEC-108): the HA Server and the production edge of NOD, the
Web Workspace (WSP), Studio (STU), Bridge (BRG), the evidence packs of NTY, the SDK
extensions and the `finance` Buk. Also not in scope: SQLite, Box, desktop and mobile apps
(PH-4, DEC-024, DEC-025); the deferred fund-operations and contract packages (DEC-022).

The leave system does not exercise currencies and rates, attachments or external payment;
the conformance vectors and the kernel suites of steps 3–6 cover those kernel features.

## 3. Feature list

The generated list is UBS-PHF-2: 108 FR, 0 NR, 0 CR and 8 scenarios — 92 kernel FR (DEC-108
moved 169 FR, 54 NR, 16 CR and 17 scenarios to PH-3; DEC-114 moved 9 more FR at the closing round 23d) and, from step 21, the 16 leave
requirements FR-LEAVE-011 … FR-LEAVE-052 with the scenarios SCN-601 … SCN-608 (DEC-110). Design coverage: all DSN items with
**Phase** PH-2 across DVM, NOD and FRG.

The `leave` Buk is specified in step 21 (DEC-110) by the leave requirements UBS-REQ-05-20
(the application domain `LEAVE` with the capabilities CAP-LEAVE-01 … CAP-LEAVE-05), the
scenarios SCN-601 … SCN-608 (UBS-REQ-04-07), and the sample organisation in
`buks/leave/sample/`: 12 employees in 3 departments, the 45 requests of 2027 and the expected
results (balances, request outcomes, ledger entries) computed by an independent script. It is built only from
kernel features; a kernel gap found while building it is raised as a standard change
(DSN-BPA-010), never as leave-specific kernel code.

## 4. Dependencies

| Dependency | Kind | Needed by |
|---|---|---|
| EXIT-1-01…20 | prior exit | start |
| the owner's signed tag `bpa-v1.0.0-rc11` | internal | step 7b |
| leave requirements, sample organisation and expected results confirmed by the owner | internal | step 22 |

The external dependencies of the earlier plan (accounting reviewer, HA reference
environment, usability participants, accessibility auditor, penetration-test vendor) move to
PH-3 with their steps.

## 5. Out of scope for this phase

- The Basic Finance Buk, its scenarios SCN-501…510, the migration of the sample company and
  the PH-2 part of the comparison with the owner's Java system (PH-3, DEC-108). The finance
  requirements stay frozen at version 1.0 (DEC-029).
- Protection: relationship authorization, masking, encrypted fields and crypto-shredding,
  access logging (step 8; PH-3, DEC-108).
- HA Server, disaster recovery, rolling upgrades, tenant lifecycle; the integration and
  identity edge; notifications, files and search; the Web Workspace; Studio; Bridge;
  benchmarks at scale; penetration test, accessibility audit and usability study; BPA 1.0
  final (steps 11–20; PH-3, DEC-108).
- From step 7: required configuration of Buks (STD-PKG-024), genesis upgrades (STD-PKG-032),
  deprecation notices (STD-PKG-041), verified Buks on protected lines (STD-PKG-051), the base
  ontology as a Buk (FR-MODEL-094), OpenAPI export (FR-MODEL-103), dialogues (STD-ISA-101,
  FR-FLOW-071) and replayed deliveries (STD-TXN-052) (PH-3, DEC-108).
- A user interface for the leave system. A page generated from the model is optional; the
  step 22 plan decides, and the default is none.
- SQLite adapter, Box, desktop and mobile apps, offline sync (PH-4, DEC-024, DEC-025).
- External portal, War Room, negotiation rounds, contract-only capabilities (PH-5, DEC-022).
- Fund-operations and contract-management packages (deferred, DEC-022).
- AI of any kind (`ask.model` returns `LOGIC.NOT_AVAILABLE`), vector search (PH-3).
- L3 WASM components (PH-3).
- Multi-tenant Cells, Control Plane, public Exchange, workers (PH-4).

## 6. Deliverables

| Deliverable | Form |
|---|---|
| BPA 1.0 release candidates | signed tags `bpa-v1.0.0-rc8` … `bpa-v1.0.0-rc11` with conformance packages |
| Kernel and single-node Server | the workspace crates on `main` with the modules of steps 3–7 |
| Forge | `forge new`, `pack`, `sign`, `verify`, `simulate`, `conform` |
| Leave requirements | requirement items, scenarios, sample organisation and expected results in the requirements volume |
| `leave` Buk 1.0 and 1.1 | signed, verified Buk archives; 1.1 adds a field to LeaveRequest with a lens |
| Demonstration script | a script that runs the leave system through the API and the Forge commands |
| Evidence | step reports `verify/reports/ph2-*/`, signed runner reports of both backends, the scenario report with the balance comparison, the purity inspection, traceability and regression reports |

## 7. Verification plan

### 7.1 Methods used and why

| Method | Why in PH-2 |
|---|---|
| CONF | the kernel features of PH-2 are standard clauses of the 1.0 release candidates; their vectors must pass on both backends |
| FORM | approvals and sagas are new correctness risks (done in step 2) |
| PROP | lens application and schema alignment in step 7b (RSK-023) |
| SCN | the phase goal is defined by the leave scenario family |
| INSP | release coverage of each candidate, purity of the kernel, traceability |

### 7.2 Suites and verification ranges

| Scope | Suite | VER range |
|---|---|---|
| standard vectors of the claimed clauses of the latest release candidate | SUITE-DVM-CONF | VER-CONF-0001…6599 |
| kernel modules of steps 4–7 and the comparison of the two backends | SUITE-DVM-CONF | VER-CONF-8409…8499 |
| approvals and sagas models | SUITE-DVM-FORM | VER-FORM-0100…0199 |
| coverage of each release candidate | SUITE-BPA-COVERAGE | VER-INSP-9006…9099 |
| leave scenario family, balances against expected results, purity of the kernel | SUITE-PH2-LEAVE | VER-SCN-2300…2399, VER-INSP-0002 |
| traceability and PH-1 regression | SUITE-REGRESSION | VER-INSP-9501 |

VER numbering follows the allocation of the verification volume (UBS-VER-00 §3). The ranges
of the suites that moved to PH-3 (HA, edge, files, penetration test, Workspace, usability,
migration, finance, benchmarks) keep their numbers.

### 7.3 Environments and datasets

| Use | Environment |
|---|---|
| conformance, kernel suites and leave scenarios | CI and the development workstation, in memory and on PostgreSQL 16, single node |

Datasets: the conformance fixture models and the leave sample organisation with expected
results (UBS-VER-03). No reference environment is rented for PH-2.

### 7.4 Pass thresholds

| Check | Threshold |
|---|---|
| claimed vectors of the latest release candidate | 100% pass in memory and on PostgreSQL; identical outcomes of all vectors on the two backends; 0 regressions against the earlier candidates |
| formal models | 0 violations at the stated bounds |
| leave scenarios | 100% pass in memory and on PostgreSQL |
| leave balances | every balance of the sample organisation equals the expected result; debits equal credits in every posting group |
| Buk lifecycle | the `leave` Buk verified by Forge, installed, upgraded with a lens, old requests readable in the new shape |
| Buk purity | 0 kernel commits referencing leave names or Buk-specific logic (automated scan plus inspection) |
| traceability | 0 PH-2 Must requirements without passing verification items |

### 7.5 Acceptance

The product owner accepts PH-2 on the evidence of step 23; the owner confirms the leave
requirements and expected results in step 21. No accounting reviewer takes part in PH-2
(DEC-108). Records are DEC entries with evidence hashes.

### 7.6 Regression policy

All PH-1 suites and scenarios re-run on the PH-2 release candidate of step 23; a later kernel
change must pass the leave scenarios before release.

## 8. Metrics

| Metric | Name | Target |
|---|---|---|
| MET-BIZ-005 | leave-specific kernel code | 0 lines |
| MET-BIZ-006 | leave balances of the sample organisation differing from the expected results | 0 |
| MET-QUAL-022 | claimed vectors of the latest BPA 1.0 release candidate passing in memory and on PostgreSQL with identical outcomes | 100% |
| MET-QUAL-023 | leave scenarios passing in memory and on PostgreSQL | 100% |
| MET-BIZ-001 | finance-specific kernel code — deferred to PH-3 (DEC-108) | 0 lines |
| MET-BIZ-002 | sample-company migration reconciliation differences unexplained — deferred to PH-3 (DEC-108) | 0 |
| MET-BIZ-003 | financial-statement lines differing from the expected results — deferred to PH-3 (DEC-108) | 0 |
| MET-BIZ-004 | comparison-protocol records captured for PH-2 work items (DEC-026) — withdrawn (DEC-108): no PH-2 comparison; MET-BIZ-012 covers the comparison in PH-3 | — |
| MET-QUAL-020 | BPA 1.0 vectors passing on PostgreSQL — deferred to PH-3 with BPA 1.0 final (DEC-108) | 100% |
| MET-QUAL-021 | finance scenarios passing on HA Server — deferred to PH-3 (DEC-108) | 100% |
| MET-PERF-020 | sustained simple commits/s (NR-PERF-003) — deferred to PH-3 (DEC-108) | ≥ 2,000 |
| MET-PERF-021 | sustained ledger entries/s (NR-PERF-003) — deferred to PH-3 (DEC-108) | ≥ 5,000 |
| MET-PERF-022 | detail view server time p95 (NR-PERF-014) — deferred to PH-3 (DEC-108) | ≤ 150 ms |
| MET-PERF-023 | commit to client update p95 on WAN (NR-PERF-015) — deferred to PH-3 (DEC-108) | ≤ 1 s |
| MET-OPS-020 | write unavailability on primary loss (NR-AVAIL-002) — deferred to PH-3 (DEC-108) | ≤ 60 s |
| MET-OPS-021 | DR RTO (NR-DUR-003) — deferred to PH-3 (DEC-108) | ≤ 30 min |
| MET-USE-001 | unassisted task success, accountants (NR-USE-001) — deferred to PH-3 (DEC-108) | ≥ 90% |
| MET-USE-002 | SUS accountants / builders (NR-USE-002) — deferred to PH-3 (DEC-108) | ≥ 75 / ≥ 70 |
| MET-USE-003 | new class with lifecycle, 3 rules and views released by a trained architect (NR-USE-004) — deferred to PH-3 (DEC-108) | ≤ 1 working day |
| MET-USE-004 | 50-line journal entered in the Smart Grid by keyboard only, median — deferred to PH-3 (DEC-108) | ≤ 5 min |
| MET-SEC-020 | open critical or high penetration-test findings — deferred to PH-3 (DEC-108) | 0 |

## 9. Exit criteria

Status after DEC-108: EXIT-2-02, -15, -20 and -21 are the exit criteria of PH-2. A deferred
criterion keeps its ID and is due in PH-3; a withdrawn criterion is not reused.

**Phase note (DEC-116):** PH-3 was re-baselined around usable small packages. Of the criteria
that DEC-108 deferred to PH-3, EXIT-2-01 stays in PH-3 and is covered by EXIT-3-17; EXIT-2-05
… EXIT-2-11 and EXIT-2-14 are deferred to PH-4, each with its reason in the table. The
metrics of §8 marked "deferred to PH-3 (DEC-108)" follow their criteria to PH-4, and the
steps of §11 marked "Deferred to PH-3 (DEC-108)" are built in PH-4, except what UBS-PH-3 §11
names: grants from policies and the protected-line check (from step 8), the single-node
operations (from step 11), the minimal Web UI and the inbox (from step 15) and BPA 1.0 final
(from step 19).

**Phase note (DEC-137, 2026-12-26):** PH-4 is re-baselined as a small phase. The exit criteria
that DEC-116 deferred to PH-4 — EXIT-2-05 … EXIT-2-11 and EXIT-2-14 — are deferred to PH-5
with their IDs, with the metrics, risks and steps that follow them. Where the reasons in the
table, §5, §8, §10 and §11 say that work moved to PH-4 or is built in PH-4, it is built in
PH-5; PH-4 builds only what UBS-PH-4 §11 names.

| Exit | Criterion | Evidence |
|---|---|---|
| EXIT-2-01 | **Deferred to PH-3** (DEC-108), with BPA 1.0 final; stays in PH-3 after DEC-116 and is covered by EXIT-3-17 (step 7 of UBS-PH-3 §11): BPA 1.0 is released; 100% of its vectors pass on PostgreSQL (DEC-024). The candidate part is met in PH-2 by the release candidates rc8…rc11 and EXIT-2-20 | release manifest, runner reports |
| EXIT-2-02 | New formal models (approvals, sagas) checked with 0 violations (met in step 2, DEC-097) | model reports |
| EXIT-2-03 | **Withdrawn** (DEC-022): fund and contract Buks deferred; replaced by EXIT-2-16 | — |
| EXIT-2-04 | **Withdrawn** (DEC-108): finance-specific — 0 lines of finance-specific kernel code (MET-BIZ-001); replaced in PH-2 by EXIT-2-21 | — |
| EXIT-2-05 | **Deferred to PH-5** (DEC-137; to PH-4 by DEC-116, to PH-3 by DEC-108) — the benchmarks need the HA reference environment and the finance workloads, which PH-3 does not build: NR-PERF-003, -013, -014, -015, -016, -017 met | benchmark report |
| EXIT-2-06 | **Deferred to PH-5** (DEC-137; to PH-4 by DEC-116, to PH-3 by DEC-108) — scale targets are not needed to put a small package into use on one node: NR-SCAL-001 (PH-2), -003, -004, -005 met | scale report |
| EXIT-2-07 | **Deferred to PH-5** (DEC-137; to PH-4 by DEC-116, to PH-3 by DEC-108) — PH-3 is single-node; HA and DR moved to PH-4 (backup, restore drill and in-place upgrade of one node are EXIT-3-21): HA fault matrix, split-brain test and rolling upgrade pass; DR drill meets RPO and RTO | fault and DR reports |
| EXIT-2-08 | **Deferred to PH-5** (DEC-137; to PH-4 by DEC-116, to PH-3 by DEC-108) — the external penetration test and the supply-chain evidence belong to the external verification, which moved to PH-4 (policy security is tested in PH-3 by EXIT-3-18): Penetration test with 0 open critical or high findings; SBOM and signed artifacts with SLSA L2 provenance | pen-test report, supply-chain report |
| EXIT-2-09 | **Deferred to PH-5** (DEC-137; to PH-4 by DEC-116, to PH-3 by DEC-108) — masking, encrypted fields and crypto-shredding moved to PH-4 with SCN-016: Privacy scenario SCN-016 passes with NR-PRIV-001, -002 and -005 met | scenario and privacy report |
| EXIT-2-10 | **Deferred to PH-5** (DEC-137; to PH-4 by DEC-116, to PH-3 by DEC-108) — the study needs the finance Workspace, which moved to PH-4: Usability study with accountants meets MET-USE-001…004 | study report |
| EXIT-2-11 | **Deferred to PH-5** (DEC-137; to PH-4 by DEC-116, to PH-3 by DEC-108) — the external audit is done on the full Workspace, which moved to PH-4 (the minimal Web UI of PH-3 follows NR-ACC practice without an audit): WCAG 2.2 AA audit passed; Accessibility Conformance Report published | audit report, ACR |
| EXIT-2-12 | **Withdrawn** (DEC-022): E-SIGN/UETA ceremony moves to PH-5 (EXIT-5-09) | — |
| EXIT-2-13 | **Withdrawn** (DEC-023): no design partner; replaced by EXIT-2-17 | — |
| EXIT-2-14 | **Deferred to PH-5** (DEC-137; to PH-4 by DEC-116, to PH-3 by DEC-108) — the rolling upgrade is an HA function; the installation within NR-OPER-001, the in-place upgrade of one node and the runbook links are covered in PH-3 by EXIT-3-21, so only the NR-OPER-002 part remains: Installation (≤ 30 min) and rolling upgrade (≤ 60 min operator time) meet NR-OPER-001 and NR-OPER-002; all alerts link to runbooks | operations report |
| EXIT-2-15 | Traceability report shows every PH-2 Must requirement covered by passing verification items, and all PH-1 suites still pass | traceability and regression reports |
| EXIT-2-16 | **Withdrawn** (DEC-108): the `finance` Buk is not built in PH-2 — it was to be verified by Forge, pass SCN-501…510 on the HA Server and match the expected results signed by the accounting reviewer (MET-BIZ-003) | — |
| EXIT-2-17 | **Withdrawn** (DEC-108): the `finance` Buk is not built in PH-2 — migration of the sample company with 0 unexplained reconciliation differences (MET-BIZ-002) | — |
| EXIT-2-18 | **Withdrawn** (DEC-108): the `finance` Buk is not built in PH-2 — acceptance of the finance workbench by accountants (MET-USE-004) | — |
| EXIT-2-19 | **Withdrawn** (DEC-108): no PH-2 comparison with the owner's Java system — the PH-2 comparison data set under the DEC-026 protocol (MET-BIZ-004) | — |
| EXIT-2-20 | Every vector the kernel claims of the latest BPA 1.0 release candidate passes in memory and on PostgreSQL with identical outcomes (MET-QUAL-022) | signed runner reports of both backends |
| EXIT-2-21 | The `leave` Buk is installed, upgraded with a lens and verified by Forge; the leave scenarios SCN-601 … SCN-608 pass on PostgreSQL; the leave balances equal the expected results (MET-BIZ-006); 0 lines of leave-specific kernel code (MET-BIZ-005) | Buk verification record, scenario report with the balance comparison, code scan and inspection record |

## 10. Risks and mitigations

| Risk | Description | L | I | Mitigation | Early warning | Owner |
|---|---|---|---|---|---|---|
| RSK-020 | **Deferred to PH-3** (DEC-108), with the `finance` Buk: Finance package needs a kernel feature not in the standard. RSK-028 takes its place in PH-2 | H | M | fast standard change process with vectors; kernel team embedded with Buk team | Buk backlog items tagged "kernel gap" > 5 open | product owner |
| RSK-021 | **Deferred to PH-3** (DEC-108), with the Web Workspace: Accountants find branching concepts confusing (ASM-007) | M | H | progressive disclosure, accounting vocabulary, early usability tests at month 3 and 6 | SUS < 70 in the month-3 test | design lead |
| RSK-022 | **Withdrawn** (DEC-023): no design partner in PH-2 | — | — | — | — | — |
| RSK-023 | Lens and schema-merge complexity causes defects | M | H | property tests with generated schemas; FORM for schema alignment; the lens upgrade of the `leave` Buk as an end-to-end check | property failures in nightly runs | kernel lead |
| RSK-024 | **Deferred to PH-3** (DEC-108), with the Web Workspace: Accessibility retrofitting late | M | M | accessible widget catalogue from the start; axe checks in CI | axe violations trending up | design lead |
| RSK-025 | **Withdrawn** (DEC-022): E-SIGN ceremony moves to PH-5 | — | — | — | — | — |
| RSK-026 | **Deferred to PH-3** (DEC-108), with the `finance` Buk: Accounting errors in the Buk (rounding, currency revaluation, period cut-off, 1099 thresholds) go unnoticed because the team lacks accounting expertise | M | H | expected results computed independently and signed by the accounting reviewer; property tests that debits equal credits; statement tie-outs in every scenario | any statement difference from the expected results | Buk lead |
| RSK-027 | **Deferred to PH-3** (DEC-108), with the comparison: Comparison with the Java system is not like for like (different scope, team or effort recording) | M | M | one requirement document, one sample company, one recording protocol (DEC-026); scope differences logged per requirement | comparison records missing for > 10% of work items | product owner |
| RSK-028 | The `leave` Buk needs a kernel feature that is not in the standard, or is too small to show a defect of a kernel feature it does not use (currencies, attachments, external payment) | M | M | a gap becomes a standard change with vectors in a further release candidate (DSN-BPA-010); the unused features stay covered by the conformance vectors and the kernel suites of steps 3–6 (EXIT-2-20) | a leave requirement that cannot be written with kernel features alone | product owner |
| RSK-029 | **Closed** (DEC-116: PH-3 re-baselined around usable small packages; the rest moved to PH-4). The work deferred to PH-3 (steps 8–20) makes PH-3 too large for one phase | H | M | PH-3 is re-baselined by a decision before it starts, with its own step plan and exit criteria for the items received from PH-2 | no PH-3 re-baseline decision at the PH-2 acceptance | product owner |

## 11. Reference duration and team assumption

Non-normative. The reference figures of the earlier plan (9 months, a team of 12–14 with
front-end and Buk developers and an accounting analyst) described the scope before DEC-108;
the deferred scope takes its share of them to PH-3. The growth beyond the 8–12 core follows
ASM-001.

**Phase note (DEC-108):** steps 0–7 and 21–23 are the steps of PH-2. Steps 8–20 are deferred
to PH-3; their rows are kept with their numbers because other records cite them. A finding
that an earlier report routed to one of the steps 8–20 (for example "step 12" or "step 16")
is due in PH-3.

**Execution (DEC-085):** as in PH-1, the phase is executed by the product owner with AI
sessions, one pull request per step part, merged by the owner; `main` is the development line
of PH-2 and PH-1 is kept on the frozen line `release/ph1`. Standard before code (AR-033): a
step that needs a kernel capability without clauses starts with the clauses and vectors of a
BPA 1.0 release candidate. The figures above remain a reference only. Steps:

| Step | Content | Exits |
|---|---|---|
| 0 | alignment: DEC-085, this section, status tracking (`docs/reports/ph2-plan-zh.md`) | — |
| 0b | PH-1 carry-overs (DEC-087): processes read their branch on demand at their snapshot pins instead of a view of the full branch (the finding of PH-1 step 19c); FR-FILE-011 acceptance test; FR-TXN-032 with the idempotency retention sweep of DSN-DVM-531 | — |

Gate 2a — the standard and the kernel on a single node (steps 8–10 deferred to PH-3):

| Step | Content | Exits |
|---|---|---|
| 1 | BPA 1.0 release candidates for the PH-2 kernel: schema evolution and lenses, decision tables (STD-LGS-040), approvals and deferred commits, workflows and sagas, relationship authorization, masking and crypto-shredding, simulation, periods and close, matching, the REST facade (STD-PROTO-021); standard before code, split by clause area (DEC-089: BPA 1.0-rc8, parts 1a–1h) | EXIT-2-01 (candidates) |
| 2 | extended formal models: approvals, sagas (DEC-097: `verify/models/approval.tla`, `saga.tla`, parts 2a–2c) | EXIT-2-02 |
| 3 | money and periods: currencies and rates, business calendars, double entry, period close, retroactive correction and restatement, reconciliation and matching (DEC-098, DEC-100: crate `ubos-ledger`, parts 3a–3f; CAP-LOC-02, -04, CAP-LEDG-05, -06, -07, CAP-TIME-04, -06); declared balance projections and their rebuild (FR-LEDG-031, FR-LEDG-033, FR-ANL-021, DEC-087) | — |
| 4 | approvals and work: deferred commits for `require` decisions, approvals and segregation of duties, tasks and work queues, SLAs and escalation, delegation (DEC-101: BPA 1.0-rc9 and the kernel modules `pending`, `approvals`, `tasks`, `delegation`, parts 4a–4e, done 2026-12-12, report `verify/reports/ph2-4/`; CAP-FLOW-04, -05, -08, -09) | — |
| 5 | decision tables and rule operations: decision tables, attach and detach with effective periods, simulation and impact analysis, rule testing, the simulator (DEC-103: the kernel modules `tables`, `attachments`, `simulation`, `rule_tests` and `forge simulate` on the frozen BPA 1.0-rc9, change-set approvals on the approval path (C-8 of DEC-102), parts 5a–5e, done 2026-12-18, report `verify/reports/ph2-5/`; CAP-RULE-04, -06, -07, -08, CAP-DEV-04) | — |
| 6 | durable work: workflows and sagas, long-running processes, post-commit effects, replay and backfill (DEC-105: BPA 1.0-rc10 and the kernel modules `integration`, `sagas`, `workflows`, `timers`, `replay`, the kernel of steps 4 and 5 aligned with 1.0-rc10, parts 6a–6f, done 2026-12-18, report `verify/reports/ph2-6/`; dialogues of FR-FLOW-071 not built; CAP-FLOW-06, -07, CAP-TXN-05, -06, CAP-EVT-07) | — |
| 7 | models and packages, trimmed by DEC-108 (DEC-107: parts 7a–7f, BPA 1.0-rc11; CAP-MODEL-08, CAP-PKG-01…06): parts 7a–7f done 2026-12-22, report `verify/reports/ph2-7/`, the dispositions of its findings decided by the owner (DEC-109); 7a BPA 1.0-rc11; 7b schema evolution and lenses; 7c the Buk archive, the resolver, the installation record, install, upgrade, rollback and removal with their gates and verification (STD-PKG-001…023, -030, -031, -040, -050); 7d `forge new`, `pack`, `sign`, `verify` (FR-DEV-011, DEC-087); 7e `due` timers, the poison policy (STD-TXN-093) and every 1.0-rc11 change to a clause the kernel already claims; 7f claims and records (the conformance test on 1.0-rc11: 2,349 claimed vectors pass in memory and on PostgreSQL). Deferred to PH-3 (DEC-108): required configuration (STD-PKG-024), genesis upgrades (STD-PKG-032), deprecation (STD-PKG-041), verified Buks on protected lines (STD-PKG-051), the base ontology as a Buk (FR-MODEL-094), OpenAPI export (FR-MODEL-103), dialogues (STD-ISA-101, FR-FLOW-071), replayed deliveries (STD-TXN-052) | EXIT-2-20 |
| 8 | **Deferred to PH-3 (DEC-108).** protection: relationship authorization, masking and filtering, encrypted fields and crypto-shredding, access logging (CAP-IAM-05, -06, CAP-PROOF-07, CAP-AUD-05) | — |
| 9 | **Deferred to PH-3 (DEC-108).** `finance` Buk, part 1: chart of accounts, journals, periods and close, the general ledger and the financial statements of the sample company, tied out to the expected results in process | EXIT-2-04 (inspection) |
| 10 | **Deferred to PH-3 (DEC-108).** `finance` Buk, part 2: receivables, payables with 1099, bank reconciliation, fixed assets, multi-currency (ASC 830), basic state sales tax; SCN-501…510 in process; review by the accounting reviewer | EXIT-2-16 (in process) |

Gate 2b — the production edge, the clients and acceptance (all deferred to PH-3, DEC-108):

| Step | Content | Exits |
|---|---|---|
| 11 | **Deferred to PH-3 (DEC-108).** HA Server and disaster recovery: replication and failover, split-brain protection, rolling upgrades, the VAE hierarchy and tenant lifecycle and portability (CAP-OPS-03, -06, CAP-TEN-04, -05, -06); TLS 1.3 for external and node-to-node traffic, tenant customisation lines on overlays, the metrics catalogue (CR-SOC2-003, NR-SEC-004, FR-TEN-031, NR-OBS-002, DEC-087) | EXIT-2-07, EXIT-2-14 |
| 12 | **Deferred to PH-3 (DEC-108).** integration and identity edge: REST facade, webhooks, connector framework, API credentials, bank file formats, mail; OIDC, SAML, SCIM, step-up, sessions and devices, KMS adapters (CAP-INT-02, -03, -04, -06, -08, CAP-LOGIC-10, CAP-IAM-02, -07, -09, -10) | — |
| 13 | **Deferred to PH-3 (DEC-108).** notifications, files and search: notification rules, channels and digests; content safety, previews and extraction, VFS paths; full-text search, saved queries, aggregation, reports (CAP-NTF-01…03, CAP-FILE-02…04, CAP-QRY-02, -04, -06, CAP-ANL-03) | — |
| 14 | **Deferred to PH-3 (DEC-108).** Web workspace, part 1 (DEC-081): renderer and catalogue, shell, forms, lists and details, progressive disclosure, history and as-of, change review, explanations (CAP-UX-01…06); an early usability check with accountants (RSK-021) | — |
| 15 | **Deferred to PH-3 (DEC-108).** Web workspace, part 2: Smart Grid and keyboard-first entry, registers, report viewer with drill-down, close cockpit, rendering and export, localisation and formats, accessibility (CAP-OFFICE-04, -08, CAP-LOC-01, -05) | — |
| 16 | **Deferred to PH-3 (DEC-108).** Studio (lean) and Forge 1.0: model, sheet, decision-table, lifecycle and view editors, change sets, simulation, releases; replay debugger, LSP, VS Code extension, documentation (CAP-DEV-01, -07, -08, -09) | — |
| 17 | **Deferred to PH-3 (DEC-108).** Bridge: spreadsheet and CSV import, bulk loads with history, mappings, reconciliation; the sample company migrated (CAP-MIG-01, -03, -04, -05) | EXIT-2-17 |
| 18 | **Deferred to PH-3 (DEC-108).** finance on the HA Server: SCN-501…510 and SCN-012…016 through the Workspace and UBTP; the accounting-correctness report signed by the reviewer; benchmarks and scale | EXIT-2-04, -05, -06, -16 |
| 19 | **Deferred to PH-3 (DEC-108).** external verification and release: penetration test, SBOM and SLSA provenance, privacy scenario SCN-016, WCAG 2.2 AA audit, usability study; BPA 1.0 final | EXIT-2-01, -08, -09, -10, -11, -18 |
| 20 | **Replaced by step 23 (DEC-108); the comparison data set is not produced in PH-2.** PH-2 acceptance: traceability and PH-1 regression, the comparison data set (DEC-026), acceptance decision | EXIT-2-15, EXIT-2-19, all |

The leave-request system (DEC-108) — the business package that validates the kernel:

| Step | Content | Exits |
|---|---|---|
| 21 | leave requirements (DEC-110): **drafted 2026-12-22, confirmed by the owner with the default suggestions** (plan and requirements, DEC-110): the application domain `LEAVE` with CAP-LEAVE-01 … CAP-LEAVE-05 and the 16 requirements FR-LEAVE-011 … FR-LEAVE-052 (UBS-REQ-05-20; registered in the capability map, the allocation and the checker), the scenarios SCN-601 … SCN-608 (UBS-REQ-04-07), the sample organisation Harbor Lane Studio in `buks/leave/sample/` (12 employees in 3 departments, the holiday table of 2027, 45 requests of 2027 covering approvals, rejections, refusals, escalations, cancellations, the annual grant and the year-end carry-over), and the expected results (balances at every month end and after the carry-over, request outcomes, ledger entries) computed by the independent script `buks/leave/sample/tools/expected.py`, checked by `docs/tools/regen_all.sh` | — |
| 22 | the `leave` Buk and the demonstration script (DEC-111): **parts 22a–22d done 2026-12-22**, report `verify/reports/ph2-22/`, the dispositions of its 33 findings (LV-1 … LV-15, SV-1 … SV-9, DM-1 … DM-9) decided by the owner (DEC-112). 22a the Buk 1.0 and 1.1 as Forge projects in `buks/leave/` (`forge test` 12 of 12 and 14 of 14; both versions and the upgrade verified; no crate changed); 22b generic kernel and Server items — the explicit signer of `buk_verify` (IF-DVM-073), the whole process record on PostgreSQL (migration 0030), the package routes of the Server (IF-NOD-067, -068), due work on request on the test clock (IF-NOD-069), the lens on the Protocol read; 293 workspace tests pass on both backends and all 2,564 vector files have identical outcomes on both; 22c the demonstration `buks/leave/demo/run.py`: the sample year 2027 through the API, 45 of 45 request outcomes, 90 of 90 ledger entries and 24 of 24 balance rows equal the expected results in memory and on PostgreSQL (VER-SCN-2300); 22d the report and the records. No page was built (DEC-108 default). Planned content: classes Employee, LeaveType, LeaveRequest and the leave ledger in days; a request refused when the balance is insufficient; the decision table of approvers (up to 3 days the manager, more than 3 days also the department head) with segregation of duties; escalation of an unapproved request after 2 business days (`due` timer); deduction posted on approval and reversed on cancellation; the annual grant at the start of each year and the year-end carry-over (periods, scheduled job); version 1.1 adds a field to LeaveRequest with a lens; delivered through the API and the Forge commands | EXIT-2-21 (met in substance; decided at step 23) |
| 23 | PH-2 acceptance: the leave scenarios in memory and on PostgreSQL with the balance comparison, the claimed vectors of the latest release candidate on both backends, the purity inspection, traceability and the PH-1 regression, the acceptance decision (DEC-113): **Done 2026-12-22; PH-2 accepted by the owner (DEC-115).** Parts 23a–23c and the closing round 23d (DEC-114): EXIT-2-02, -15, -20 and -21 met — 103 of 103 PH-2 Must requirements with passing evidence, the PH-1 regression passes, 2,349 claimed vectors of 1.0-rc11 and 299 workspace tests pass on both backends; reports `verify/reports/ph2-23/` and `docs/reports/ph2-acceptance-report-zh.md` | EXIT-2-15, EXIT-2-20, EXIT-2-21, all |


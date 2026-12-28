---
id: UBS-PH-4
title: PH-4 — A Second Small Package and the PH-3 Remainder
status: draft
phase: PH-4
depends_on: [UBS-PH-00, UBS-PH-3]
---

# PH-4 — A Second Small Package and the PH-3 Remainder

**Phase note:** (DEC-137) Re-baselined by DEC-137 (2026-12-26). PH-4 was "Devices, Platform
Scale and Ecosystem" (multi-tenant Cells, the Control Plane, the Exchange, certification,
workers; SQLite, Box, desktop and mobile apps with sync and BPA 1.1 by DEC-024), not scheduled
(DEC-023). DEC-116 (2026-12-22) re-baselined PH-3 around usable small packages and gave PH-4
everything PH-3 no longer built: the `finance` Buk with SCN-501…512, migration and Bridge, the
HA Server and disaster recovery, the integration and identity edge, protection, notifications,
files and search, the full Web Workspace with Smart Grid, Studio, the Forge language server
and debugger, the CPA audit drill, governed AI agents and L3 WASM components — 279 FR, 58 NR,
32 CR, 234 DSN, 26 scenarios and 23 verification items beside its own content. That made PH-4
a programme of many years. The owner decided on 2026-12-26 to continue as in PH-3: a small
phase with something people can use at its end. PH-4 now shows that UBOS is not made for one
package — a second small Buk, `rooms` (meeting-room booking), runs beside `leave` on one
production Server — and closes what PH-3 left. Every requirement, design item, scenario and
verification item of PH-4 that the steps of §11 do not need moved to PH-5 with a phase note
naming DEC-137: 347 FR (247 Must, 92 Should, 8 Could), 71 NR (50 Must, 21 Should), 42 CR (28
Must, 14 Should), 310 DSN (260 Must, 48 Should, 2 Could), 32 scenarios (SCN-012…016, SCN-301,
-302, -304…307, SCN-401…407, SCN-410, SCN-412, SCN-501…512) and 39 verification items; 91
capabilities follow their Must requirements. FR-PKG-073, DSN-NOD-421 and VER-INSP-9504 stay.
The exit criteria EXIT-4-01 … EXIT-4-10 and EXIT-4-12 … EXIT-4-15 are deferred to PH-5 with
their IDs, as are the exit criteria that DEC-116 had deferred to PH-4 (EXIT-3-02, -03, -04,
-05, -07, -10, -11, -12, -14, -15 in UBS-PH-3 §9; EXIT-2-05 … EXIT-2-11 and EXIT-2-14 in
UBS-PH-2 §9); EXIT-4-11 stays, and EXIT-4-16 … EXIT-4-20 are new. New requirements: FR-FLOW-047
and FR-ROOMS-011 … FR-ROOMS-042; new scenarios: SCN-701 … SCN-707. PH-5 is not scheduled
(DEC-023) and is re-baselined by a decision before it starts. Finance stays deferred; the
finance requirements stay frozen at version 1.0 (DEC-029). IDs are unchanged.

## 1. Goal and business value

PH-4 shows that UBOS is not made for one package. PH-3 made the `leave` Buk usable by people
in a browser on a production deployment, with no kernel code and no user-interface code of its
own. One package cannot show that this was not luck: every generic part was shaped while one
package was the only user. PH-4 puts a second small package, the `rooms` Buk for meeting-room
booking, beside `leave` on the same production Server. It is smaller than `leave` and uses
abilities `leave` does not: a room is a resource that holds one booking at a time, a booking
is checked against the other bookings of its room, and approval applies only to some rooms. It
has no amounts and no ledger, so it does not drift towards finance. The phase succeeds when
the second package goes into use with no code for it in the kernel, the node or the Web
client.

PH-4 also closes what PH-3 left: the erratum BPA 1.0.1 (one UBTP text for a missing and an
invisible object, DEC-134; a notice to the package when a pending change ends, DEC-136 item 1)
and the known small defects and open items of the PH-3 acceptance preparation (DEC-129,
DEC-130, DEC-135, DEC-136, FR-PKG-073).

Measurable outcomes:
1. BPA 1.0.1 is released as an erratum of BPA 1.0; 100% of the vectors in its scope pass in
   memory and on PostgreSQL with identical outcomes (MET-QUAL-025); the released files of BPA
   1.0 stay byte-identical.
2. Every item of the PH-3 remainder is fixed and shown, or dispositioned by a decision.
3. The `rooms` Buk passes its shipped scenarios SCN-701 … SCN-706 on both backends with 0
   workarounds for kernel gaps (MET-BIZ-009).
4. `leave` and `rooms` run on one production Server, each under its own policies; with
   `rooms` installed, 0 results of the leave demonstration differ from the expected results
   (MET-OPS-024).
5. 0 lines of code specific to `rooms` or `leave` exist in the kernel, the node and the Web
   client (MET-BIZ-008).
6. People run the scenarios of both Buks in a browser on the real host (MET-QUAL-026), and
   the PH-1 … PH-3 regression passes.

## 2. Systems and components in scope

| System | Components | Depth |
|---|---|---|
| BPA | the erratum BPA 1.0.1: one text for a missing and an invisible object in UBTP error frames; the notice to the package when a pending change ends | erratum |
| DVM | BPA 1.0.1 implemented; the fixes of the PH-3 remainder that lie in the kernel (a page wholly refused by a row policy; pending changes at the last level of a ladder and after a reassignment, where the cause is generic); whatever the overlap rule of `rooms` needs is a clause finding first (RSK-055) | extended |
| NOD | the genesis upgrade as an upgrade change set (FR-PKG-073, DSN-NOD-421) with the removal of the genesis class `PlatformSchedule`; `ubos-server --help`; two Buks on one Server in the `production` preset | extended |
| FRG | the Buk commands as they are, used for a second package; the declarations of BPA 1.0.1 | used |
| WSP | the generated Web UI with the view-mode names and the field order of the standard and the defects D-3 … D-5 fixed generically; a second package without code specific to it | hardened |
| Buks | `rooms` 1.0 with its shipped scenarios and sample data; `leave` with the fixes of the remainder that lie in the package | new, extended |

Not in scope (moved to PH-5 by DEC-137): STU, AGT, NTY, BRG, CTL and EXC as a whole; the HA
Server, the Cell profile, workers, Box and sync of NOD; SQLite; the SDK beyond its present use.
FED stays in PH-5.

## 3. Feature list

The generated list is UBS-PHF-4: 13 FR (11 Must, 2 Should), 0 NR, 0 CR and 7 scenarios.

- **Platform, 2 FR.** FR-PKG-073 (genesis upgrades; it came from PH-2 by DEC-108 and from
  PH-3 by DEC-116 and stays for step 2) and the new FR-FLOW-047 (the end of a pending change
  reaches the package; step 1).
- **The `rooms` Buk, 11 FR.** FR-ROOMS-011 … FR-ROOMS-042 (UBS-REQ-05-21), 9 Must and 2
  Should, in the application domain ROOMS with the capabilities CAP-ROOMS-01 … CAP-ROOMS-04.
  They are business requirements of an application: no system chapter gains a design item for
  them.
- **Scenarios.** SCN-701 … SCN-706 ship with the `rooms` Buk; SCN-707 puts `rooms` beside
  `leave` on one production Server (UBS-REQ-04-08). SCN-601 … SCN-608 of PH-2 are re-run
  beside them.

Design coverage: DSN-NOD-421 is the only design item with **Phase** PH-4. The other work of
the phase changes behaviour that design items of PH-1 … PH-3 already state (DSN-DVM-804,
DSN-DVM-820, DSN-NOD-224, DSN-WSP-112 and the view items of WSP); each change is recorded
there by a phase note when its step is done. The erratum changes clauses that satisfy
requirements of earlier phases; the plan of step 1 names them.

## 4. Dependencies

| Dependency | Kind | Needed by |
|---|---|---|
| the owner's signed tag `bpa-v1.0.0` on the released files of BPA 1.0: `standard/` is not changed before it (DEC-137 item 5) | internal | step 1 |
| the PH-3 acceptance build `75c814d` kept apart from the PH-4 work (DEC-137 item 6): the acceptance kit checks it out on the host, a fix found in the acceptance is made on it and merged back | internal | steps 0 … 4 |
| PH-3 accepted (EXIT-3-13, EXIT-3-21 on the real host, EXIT-3-22), by a decision | prior exit | step 5 |
| the detailed plans of steps 2 and 3, confirmed by the owner (DEC-137, consequences) | internal | steps 2, 3 |
| the production host of PH-3 step 8 (one Linux machine, PostgreSQL 16, a DNS name and a TLS certificate), kept after the PH-3 acceptance | external | steps 4 (real host), 5 |
| people for the acceptance: the owner and at least two more persons, so that requester, room manager and rooms administrator are different people | external | step 5 |

PH-4 work starts while parts 8b … 8e of PH-3 wait for the host and the people (UBS-PH-00
§3.1): DEC-137 is the decision that allows it. The open exit criteria of PH-3 stay criteria of
PH-3 and are met on the acceptance build; nothing of PH-4 is evidence for them.

## 5. Out of scope for this phase

Moved to PH-5 by DEC-137, each item with a phase note:

- What PH-4 received from PH-3 by DEC-116: the `finance` Buk with SCN-501…512, the migration
  of the sample company and the comparison with the owner's Java system (DEC-026); Bridge;
  high availability and disaster recovery, the VAE hierarchy and tenant lifecycle; the
  integration and identity edge beyond local sign-in; protection (relationship authorization,
  masking, encrypted fields, crypto-shredding); notifications, files and search beyond what
  `rooms` needs — it needs none of them; the Web Workspace beyond the minimal generated Web
  UI, Smart Grid, theming and localisation; Studio; the Forge language server, debugger and
  documentation tools; the CPA audit drill with anchoring, evidence packs, the open verifier,
  legal holds and retention; governed AI agents; L3 WASM components; the external
  verification and the benchmarks at scale; all compliance requirements.
- What PH-4 held before DEC-116: multi-tenant Cells and the Control Plane, the Buk Exchange,
  the certification programme, worker pools, the further UI languages and Executable Books;
  SQLite, the Box edition, desktop and mobile apps, device sync and BPA 1.1 with the Sync
  profile (DEC-024).

Also not built in PH-4: a calendar grid, drag and drop, recurring bookings, e-mail or chat
notices about bookings, equipment and catering, and any link between `rooms` and `leave`
(a person on leave can still book a room). A need for one of these is a finding, not work
(RSK-057).

Unchanged: federation, the browser kernel and the contract-only capabilities (PH-5, DEC-022);
the fund-operations and contract-management packages (deferred, DEC-022).

## 6. Deliverables

| Deliverable | Form |
|---|---|
| BPA 1.0.1 | erratum release with conformance package, on the signed BPA 1.0 |
| Kernel, Server, Forge and Web client | the workspace crates and `clients/web/` on the working branch with BPA 1.0.1 and the fixes of the remainder; no code specific to a Buk |
| `rooms` Buk 1.0 | signed, verified Buk archive in `buks/rooms/` with shipped scenarios, sample data and expected outcomes |
| `leave` Buk | the version that carries the fixes of the remainder that lie in the package, upgraded in place |
| Two-package deployment | the production deployment of PH-3 with both Buks, their policies and the acceptance checklists of both |
| Evidence | step reports `verify/reports/ph4-*/`, signed runner reports of both backends, the scenario and browser reports of both Buks, the operations report, the acceptance record, traceability and regression reports |

## 7. Verification plan

### 7.1 Methods used and why

| Method | Why in PH-4 |
|---|---|
| CONF | the erratum is clauses and vectors; the kernel claims BPA 1.0.1 on both backends |
| SCN | the phase goal is a second package in use: its scenarios run as shipped scenarios, through the API, through a browser and by people |
| INSP | the release of the erratum, the `rooms` Buk without workarounds, purity of the kernel, the node and the Web client, traceability |
| SEC | two packages on one Server, each under its own policies: requests across them beyond the grants (a step of VER-SCN-4530; the policy suite of PH-3 is re-run in the regression) |
| BENCH | a page wholly refused by a row policy, in the query benchmark of PH-3 part 7e (a step of VER-SCN-4500) |

### 7.2 Suites and verification ranges

| Scope | Suite | VER range |
|---|---|---|
| the release of the erratum BPA 1.0.1 | SUITE-BPA-COVERAGE | VER-INSP-9012 |
| the vectors of BPA 1.0.1 on both backends | SUITE-DVM-CONF | VER-CONF-0001…6999, VER-CONF-8441 |
| the PH-3 remainder | SUITE-PH4-PACKAGES | VER-SCN-4500 |
| the `rooms` Buk with its shipped scenarios | SUITE-PH4-PACKAGES | VER-SCN-4510 |
| the scenarios of both Buks through the browser on the generated Web UI | SUITE-WSP-E2E | VER-SCN-4520 |
| `leave` and `rooms` on one production Server | SUITE-NOD-OPS | VER-SCN-4530 |
| acceptance on the production deployment | SUITE-PH4-PACKAGES | VER-SCN-4540 |
| traceability and the PH-1 … PH-3 regression | SUITE-REGRESSION | VER-INSP-9504 |

VER numbering follows the allocation of the verification volume (UBS-VER-00 §3). The ranges
of the suites that moved to PH-5 (Cells and the Control Plane, the Exchange, certification,
workers, device sync, the SQLite adapter, and the suites received by DEC-116) keep their
numbers.

### 7.3 Environments and datasets

| Use | Environment |
|---|---|
| conformance, kernel suites, both Buks and the browser scenarios during development | CI and the development workstation, in memory and on PostgreSQL 16, single node; Playwright with Chromium |
| two Buks on one production Server and the acceptance | one Server with PostgreSQL 16 in the `production` preset on the host of §4 |

Datasets: the conformance fixture models; the leave sample organisation Harbor Lane Studio
with its expected results (`buks/leave/sample/`); the room-booking sample data with its
expected outcomes (`buks/rooms/sample/`, written in step 3 from the rooms, persons and slots
of UBS-REQ-04-08). No reference environment is rented for PH-4.

### 7.4 Pass thresholds

| Check | Threshold |
|---|---|
| BPA 1.0.1 | 100% of the vectors in its scope pass in memory and on PostgreSQL with identical outcomes; 0 regressions against BPA 1.0; every released file of BPA 1.0 byte-identical |
| PH-3 remainder | every item fixed and shown by its check, or dispositioned by a decision that names its phase; SCN-601 … SCN-608 and the leave demonstration still pass on both backends |
| `rooms` Buk | 100% of SCN-701 … SCN-706 pass as shipped scenarios and through the API on both backends; 0 outcomes differ from the expected ones; of overlapping submissions made at the same time exactly one is accepted; 0 bookings pending without an open decision; 0 workarounds |
| purity | 0 lines of code specific to `rooms` or `leave` in `crates/` and in the Web client |
| browser scenarios | 100% of SCN-701 … SCN-706 and SCN-601 … SCN-608 pass through the browser on one Server |
| two packages | the installation of `rooms` changes nothing of `leave`; 0 requests succeed across the Buks beyond the grants; 0 leave results differ from the expected results; the restore drill with both Buks gives head roots equal to the recorded ones |
| traceability | 0 PH-4 Must requirements without passing verification items; all PH-1 … PH-3 suites pass |

### 7.5 Acceptance

The product owner accepts PH-4 on the evidence of step 5: on the real host of PH-3 step 8,
upgraded to the PH-4 release with `rooms` installed beside `leave`, people run the scenarios
of both Buks in the browser, each person signed in as a different principal; the traceability
report and the regression of PH-1 … PH-3 are complete. A scenario that needs a clock other
than the real one (the expiry of SCN-705 A1, the dated scenarios of `leave`) runs as PH-3
decided for the leave scenarios (DEC-131): as a shipped scenario on the sandbox, or on the
acceptance instance of the same host. Records are DEC entries with evidence hashes.

### 7.6 Regression policy

All PH-1, PH-2 and PH-3 suites and scenarios re-run on the PH-4 release of step 5
(`verify/regression/run.py`). The vectors of BPA 1.0 stay in the run: a vector the erratum
restates is superseded, not edited, and the superseded vector is reported as such. `leave`
2.0 stays installable on the PH-4 kernel. A later kernel change must pass the scenarios of
both Buks before release.

## 8. Metrics

| Metric | Name | Target |
|---|---|---|
| MET-QUAL-025 | vectors in the scope of BPA 1.0.1 passing in memory and on PostgreSQL with identical outcomes | 100% |
| MET-BIZ-008 | lines of code specific to a business package (`rooms`, `leave`) in the kernel, the node and the Web client | 0 |
| MET-BIZ-009 | workarounds for kernel gaps in the `rooms` Buk (an object or a port that exists only because the kernel lacks an ability) | 0 |
| MET-OPS-024 | results of the leave demonstration that differ from the expected results with `rooms` installed on the same Server | 0 |
| MET-QUAL-026 | scenarios of both Buks (SCN-601 … SCN-608, SCN-701 … SCN-707) passing through the browser on the production deployment | 100% |
| MET-BIZ-020 | third-party Buks listed, licensed and paid out — deferred to PH-5 (DEC-137) | ≥ 3 |
| MET-BIZ-021 | certified third-party implementations or embeddings — deferred to PH-5 (DEC-137) | ≥ 1 |
| MET-PERF-040 | tenants on one Cell with NR-PERF targets met — deferred to PH-5 (DEC-137) | ≥ 1,000 |
| MET-PERF-041 | small-tenant p95 read latency increase under noisy neighbour (NR-PERF-022) — deferred to PH-5 (DEC-137) | ≤ 30% |
| MET-OPS-040 | Cell availability over 60 days (NR-AVAIL-001) — deferred to PH-5 (DEC-137) | ≥ 99.9% |
| MET-OPS-041 | migration write pause (NR-AVAIL-004) — deferred to PH-5 (DEC-137) | ≤ 30 s |
| MET-OPS-042 | cost attributed to tenant and category (NR-COST-004) — deferred to PH-5 (DEC-137) | ≥ 99% |
| MET-SEC-040 | SOC 2 readiness exceptions — deferred to PH-5 (DEC-137) | 0 high |
| MET-PERF-030 | sync of 100 changes in 1 M objects over WAN (NR-PERF-018) — deferred to PH-5 (DEC-137) | ≤ 10 s |
| MET-PERF-031 | Box cold start to usable UI (NR-PERF-023) — deferred to PH-5 (DEC-137) | ≤ 3 s |
| MET-QUAL-040 | BPA vectors and storage suite passing on SQLite — deferred to PH-5 (DEC-137) | 100% |

PH-4 also uses metrics defined in earlier plans with their targets: MET-BIZ-005 and
MET-BIZ-006 of UBS-PH-2 §8 (leave-specific kernel code, 0 lines; leave balances differing from
the expected results, 0) and MET-PERF-016 of UBS-PH-1 §8 (indexed query, first 100 rows p95,
for the page wholly refused by a row policy). The metrics that UBS-PH-3 §8 marks "deferred to
PH-4 (DEC-116)" are due in PH-5 with the rest of that scope.

## 9. Exit criteria

Status after DEC-137: EXIT-4-11 and EXIT-4-16 … EXIT-4-20 are the exit criteria of PH-4. A
deferred criterion keeps its ID and is due in PH-5; it is not reused. The exit criteria that
DEC-116 deferred to PH-4 (EXIT-3-02, -03, -04, -05, -07, -10, -11, -12, -14, -15 and
EXIT-2-05 … EXIT-2-11, EXIT-2-14) are deferred to PH-5 by DEC-137, each marked where it is
defined (UBS-PH-3 §9, UBS-PH-2 §9).

| Exit | Criterion | Evidence |
|---|---|---|
| EXIT-4-01 | **Deferred to PH-5** (DEC-137): A Cell meets NR-SCAL-002 and NR-PERF-022 with WL-TENANTS-1K | scale report |
| EXIT-4-02 | **Deferred to PH-5** (DEC-137): 10 consecutive test migrations and 1 real migration meet NR-AVAIL-004 with equal roots | migration reports |
| EXIT-4-03 | **Deferred to PH-5** (DEC-137): CTL suites pass, including the blindness inspection and penetration test | CTL reports |
| EXIT-4-04 | **Deferred to PH-5** (DEC-137): Exchange live with ≥ 3 third-party Buks listed, licensed, invoiced and paid out | Exchange reports, publisher statements |
| EXIT-4-05 | **Deferred to PH-5** (DEC-137): Certification programme live; reference DVM and ≥ 1 third party certified | certificates |
| EXIT-4-06 | **Deferred to PH-5** (DEC-137): Worker role passes result verification and quarantine tests; SCN-410 passes | worker report |
| EXIT-4-07 | **Deferred to PH-5** (DEC-137): Cell availability ≥ 99.9% over 60 days | SLO report |
| EXIT-4-08 | **Deferred to PH-5** (DEC-137): Residency, SLSA L3 and key-custody requirements met (NR-PRIV-004, NR-SEC-007, NR-SEC-006) | security report |
| EXIT-4-09 | **Deferred to PH-5** (DEC-137): SOC 2 readiness with 0 high exceptions; audit period started | auditor letter |
| EXIT-4-10 | **Deferred to PH-5** (DEC-137): Six UI languages shipped (NR-LOC-001) | release notes, localisation QA report |
| EXIT-4-11 | Traceability shows every PH-4 Must requirement covered by passing verification items; all earlier suites pass (the PH-1 … PH-3 regression) | traceability and regression reports |
| EXIT-4-12 | **Deferred to PH-5** (DEC-137): Sync formal model checked; SUITE-NOD-SYNC passes; NR-PERF-018 met (moved from EXIT-3-06, DEC-024) | model report, sync report |
| EXIT-4-13 | **Deferred to PH-5** (DEC-137): Box desktop and mobile apps pass the device suite on all NR-PORT-001 platforms; NR-PERF-023 met (moved from EXIT-3-08) | device report |
| EXIT-4-14 | **Deferred to PH-5** (DEC-137): BPA 1.1 released with Sync profile vectors; 100% pass (moved from EXIT-3-09) | release manifest, runner reports |
| EXIT-4-15 | **Deferred to PH-5** (DEC-137): The SQLite adapter passes the storage suite and 100% of BPA vectors, with the same results as PostgreSQL (MET-QUAL-040) | runner reports |
| EXIT-4-16 | The erratum BPA 1.0.1 is released on the signed BPA 1.0: UBTP error frames give a missing and an invisible object one text (DEC-134), with the other clause findings of DEC-143; together with it BPA 1.1 is released, in which the package that asked for an approval is told when its pending change ends, however it ends (FR-FLOW-047, DEC-136 item 1, DEC-143); the kernel claims BPA 1.0.1 and BPA 1.1, and 100% of the vectors in its scope pass in memory and on PostgreSQL with identical outcomes (MET-QUAL-025); the released files of BPA 1.0 and of its candidates are byte-identical | release manifest, coverage and notes; signed runner reports of both backends |
| EXIT-4-17 | The PH-3 remainder is closed: DEC-136 items 2 and 3, the defects D-3 … D-6 (DEC-135), a page wholly refused by a row policy (`eq_denied`, DEC-129), the view-mode names and the field order of the Web UI (report of PH-3 part 7d, DEC-130) and the genesis removal of `PlatformSchedule` by a genesis upgrade (FR-PKG-073) — each fixed and shown by its check, or dispositioned by a decision that names its phase; SCN-601 … SCN-608 and the leave demonstration still pass on both backends | step report with a result per item, benchmark report, browser scenario report |
| EXIT-4-18 | The `rooms` Buk is built, signed and verified with Forge and ships its scenarios; SCN-701 … SCN-706 pass as shipped scenarios and through the API in memory and on PostgreSQL, with every outcome equal to the expected one; it uses the notice of FR-FLOW-047; 0 workarounds for kernel gaps (MET-BIZ-009) and 0 lines of code specific to it in the kernel and the node (MET-BIZ-008) | Buk verification record, scenario report with the comparison, inspection record |
| EXIT-4-19 | `leave` and `rooms` are installed together on one Server in the `production` preset, each with its own policies, and neither disturbs the other (SCN-707): the installation of `rooms` changes nothing of `leave`, 0 requests succeed across the Buks beyond the grants, and 0 results of the leave demonstration differ from the expected results (MET-OPS-024); the scenarios of both Buks pass through the browser on the generated Web UI, with 0 lines of package-specific code in the Web client (MET-BIZ-008) | operations report, browser scenario report (Playwright), code scan |
| EXIT-4-20 | Acceptance on the real host of PH-3 step 8: people run the scenarios of both Buks in the browser (SCN-701 … SCN-706, SCN-601 … SCN-608; MET-QUAL-026), each signed in as a different principal, with `rooms` installed beside `leave` on the production deployment (SCN-707) | acceptance record |

**Phase note:** EXIT-4-16 changed by DEC-143. The notice of FR-FLOW-047 adds a feature, which STD-CONF-030 classifies as a minor change, so it is released as BPA 1.1 together with the erratum 1.0.1.

## 10. Risks and mitigations

| Risk | Description | L | I | Mitigation | Early warning | Owner |
|---|---|---|---|---|---|---|
| RSK-040 | **Deferred to PH-5** (DEC-137), with the Cells: Noisy neighbours degrade small tenants | M | H | weighted fair queuing, per-tenant caps, dedicated Cells for large tenants | NR-PERF-022 miss in load tests | platform lead |
| RSK-041 | **Deferred to PH-5** (DEC-137), with the Cells: Migration orchestration corrupts or loses data | L | H | root comparison before cut-over, abort path, 10 rehearsals | any root mismatch in rehearsals | platform lead |
| RSK-042 | **Deferred to PH-5** (DEC-137), with the Exchange and certification: Few third parties publish or implement (ASM-010) | M | H | partner programme, revenue share, first-party templates, developer relations | fewer than 3 publishers in beta at month 4 | ecosystem lead |
| RSK-043 | **Deferred to PH-5** (DEC-137), with the Cells: SOC 2 findings delay GA | M | M | readiness assessment in month 2; control owners named | readiness gaps | security lead |
| RSK-044 | **Deferred to PH-5** (DEC-137), with the Exchange: Exchange becomes a supply-chain attack vector | M | H | reproducible verification, signatures, namespace control, advisories and yanking | suspicious uploads | Exchange operator |
| RSK-045 | **Deferred to PH-5** (DEC-137), with the devices: Mobile embedding of the kernel is unstable (ASM-009) | M | M | thin mobile client fallback without embedded kernel | crash rate > 1% in beta | client lead |
| RSK-046 | **Deferred to PH-5** (DEC-137), with the devices: Offline conflicts confuse users | M | M | clear conflict screen; rejections with reasons; field-worker usability tests | conflict-resolution task success < 80% | design lead |
| RSK-047 | **Deferred to PH-5** (DEC-137), with SQLite: SQLite behaviour differs from PostgreSQL late in the product life (DEC-024) | M | M | the storage adapter contract and all vectors run on both from the first SQLite build; differences are standard errata | any vector passing on one backend only | kernel lead |
| RSK-048 | The signing dependency of step 1: `standard/` cannot change until the owner has signed `bpa-v1.0.0`, so the erratum — and with it the notice the `rooms` Buk uses — waits for the signature | M | M | steps 2 and 3 do not wait: step 3 builds rooms, bookings, the overlap rule and the calendar first and the ends of a decision (FR-ROOMS-033, SCN-705) last; the text and the cases of the erratum are drafted as a proposal outside `standard/`; no file of a release is touched before the tag | step 2 done and no signed tag | product owner |
| RSK-049 | The acceptance build `75c814d` and the working branch drift apart: a fix made in the PH-3 acceptance is not merged back, or PH-4 work reaches the host before PH-3 is accepted | M | H | the acceptance kit checks out the build by its commit and the acceptance record names it; a fix is made on the acceptance build and merged into the branch at once; the traceability of PH-3 reads the phases of that build (`verify/tools/trace_ph3.py`); the host is upgraded to PH-4 only in step 5, after the acceptance decision of PH-3 | a commit on the acceptance line that the branch lacks; a PH-4 binary on the host | product owner |
| RSK-055 | The overlap rule of `rooms` — a new record checked against the other records of the same resource, holding under submissions made at the same time — cannot be declared with BPA 1.0.1 without a workaround | M | H | the plan of step 3 starts with a trial of the rule on the kernel as it is; a gap is a clause finding the owner decides: an erratum with vectors before code (AR-033) or a stated limit of the package, never code specific to the package | the trial needs an object or a port that exists only to serialise submissions | product owner |
| RSK-056 | The generated Web UI does not show room booking well enough (instants with a time of day, a list in the order of time), and code specific to `rooms` is the quick way out | M | M | a need is met from the model for every package, or raised as a finding; VER-SCN-4520 lists every change of the Web client since the acceptance build and scans it for package names | a change of the Web client that names a class or a field | product owner |
| RSK-057 | PH-4 grows again: items of the moved scope return one by one (notifications about bookings, a calendar grid, a third package) | M | M | the feature list is closed (§3, §5); an item returns only by a decision with a phase note; the detailed plans of steps 2 and 3 are confirmed before work starts | a work item that no step of §11 names | product owner |

## 11. Reference duration and team assumption

Non-normative. The earlier figures (9 months, a team of 18–20 with operations, an ecosystem
function and compliance support) described the scope before DEC-137 and move with it to PH-5.
The re-baselined phase is six steps at the pace of the PH-3 steps; no calendar duration is
planned.

**Execution:** as in PH-1 … PH-3 (DEC-085), the phase is executed by the product owner with
AI sessions, one pull request per step part, merged by the owner. Standard before code
(AR-033): what changes observable kernel semantics is in BPA 1.0.1 first. Each step starts
with its plan, confirmed by the owner and recorded as a decision; the detailed plans of steps
2 and 3 go to the owner before work on them starts (DEC-137). Steps:

| Step | Content | Exits |
|---|---|---|
| 0 | **This re-baseline** (DEC-137): UBS-PH-4 rewritten; the items the steps below do not need moved to PH-5 with phase notes; the new requirements, scenarios, verification items and exit criteria; the feature lists and the traceability regenerated. `standard/` is not changed | — |
| 1 | **BPA 1.0.1 erratum and BPA 1.1:** 1.0.1 has one UBTP text for a missing and an invisible object (DEC-134) and the other clause findings of DEC-143; 1.1 has a notice to the Buk when a pending change ends (DEC-136 item 1, FR-FLOW-047, DEC-143). Step 1 starts only after the owner has signed `bpa-v1.0.0` | EXIT-4-16 |
| 2 | **The PH-3 remainder:** DEC-136 items 2 and 3; D-3 … D-6 (DEC-135); a page wholly refused by a row policy (`eq_denied`, DEC-129); the Web UI view-mode names and field order (DEC-130 report); the genesis removal of `PlatformSchedule` (FR-PKG-073) | EXIT-4-17 |
| 3 | **The Buk `rooms`**, meeting-room booking: rooms as resources; bookings with a check for overlapping time slots; approval only for rooms that require it; cancellation; a calendar list. Its scenarios ship with the package. It uses the notice of step 1 | EXIT-4-18 |
| 4 | **`leave` and `rooms` installed together on one production Server**, each with its own policies, neither disturbing the other; no package-specific code in the Web client | EXIT-4-19 |
| 5 | **The PH-4 acceptance** on the real host of PH-3 step 8: people run the scenarios of both Buks in a browser; the PH-1 … PH-3 regression | EXIT-4-11, EXIT-4-20, all |

---
id: UBS-VER-14
title: Verification Items — PH-4
status: draft
phase: PH-4
depends_on: [UBS-VER-01, UBS-PH-4]
---

# Verification Items — PH-4

**Phase note:** DEC-137 (2026-12-26) re-baselined PH-4 as a small phase. The items of the
re-baselined phase come first: VER-INSP-9012, VER-CONF-8441, VER-SCN-4500, VER-SCN-4510,
VER-SCN-4520, VER-SCN-4530, VER-SCN-4540 and VER-SCN-4550 (DEC-148) are new, and VER-INSP-9504 stays. The other items
of this file moved to PH-5 with a phase note; they keep their numbers, their place in this file
and the exit criteria they support. A new item names in **Verifies** only requirements of
PH-4, scenarios, design items and metrics: the requirements of the earlier phases that it
exercises again (the generated Web UI, security by policy, the production preset, the Buk
lifecycle) keep the evidence of their own phase, and the PH-1 … PH-3 regression of
VER-INSP-9504 covers them.

### VER-INSP-9012 — BPA 1.0.1 erratum release inspection
- **Verifies:** FR-FLOW-047, DSN-BPA-003, DSN-DVM-804
- **Suite:** SUITE-BPA-COVERAGE · **Phase:** PH-4
- **Environment:** release pipeline
- **Procedure:**
  1. Check that the owner's signed tag `bpa-v1.0.0` exists and that every released file of BPA 1.0 and of its candidates is byte-identical to the tagged one.
  2. Check the erratum against its two subjects: UBTP error frames give a missing and an invisible object one text (DEC-134), with the vectors that compared the two texts restated as cases and the released ones superseded, not edited (STD-CONF-030); the end of a pending change is told to the package that asked for the approval (FR-FLOW-047, DEC-136 item 1), with its clause, schema and vectors.
  3. Compute the MUST-clause coverage of BPA 1.0.1 per profile and compare its scope with that of BPA 1.0: no clause leaves the scope.
- **Pass criterion:** BPA 1.0 byte-identical; both subjects in the text with vectors; 100% coverage of the scope; the release notes list every superseded vector.
- **Evidence:** coverage report, release manifest and release notes of the erratum release. The conformance run is VER-CONF-8441.
- **Supports:** EXIT-4-16

### VER-CONF-8441 — Claimed vectors of BPA 1.0.1 in memory and on PostgreSQL
- **Verifies:** all STD clauses the kernel claims of BPA 1.0.1; FR-FLOW-047, DSN-DVM-804, MET-QUAL-025
- **Suite:** SUITE-DVM-CONF · **Phase:** PH-4
- **Environment:** CI and workstation, in memory and on PostgreSQL 16, release build
- **Procedure:**
  1. Run the conformance test of BPA 1.0.1 in memory and `forge conform --backend postgres` on PostgreSQL over every vector file of the release.
  2. Compare the outcome of every vector on the two backends.
  3. Compare the claimed set with the claimed set of BPA 1.0: no clause claimed before is dropped (0 regressions).
  4. Read an object that does not exist and an object the caller may not see over UBTP and compare the two error frames.
- **Pass criterion:** 100% of the vectors in the scope pass on both backends with identical outcomes; 0 regressions; the two error frames of step 4 are equal byte for byte.
- **Evidence:** signed runner reports of both backends.
- **Supports:** EXIT-4-16

### VER-SCN-4500 — The PH-3 remainder
- **Verifies:** FR-PKG-073, DSN-NOD-421, DSN-NOD-224, DSN-DVM-820, DSN-WSP-112; SCN-601, SCN-602, SCN-605
- **Suite:** SUITE-PH4-PACKAGES · **Phase:** PH-4
- **Environment:** CI and workstation, in memory and on PostgreSQL 16; Playwright with Chromium
- **Procedure:**
  1. Pending changes of the `leave` Buk (DEC-136 items 2 and 3): let the pending change of a request at the last level of the escalation ladder expire; reassign an approval step and let the new approver approve and, in a second run, reject.
  2. The defects of the checklist rehearsal (DEC-135 item 3): read the balance of an employee without ledger entries (D-3); read the labels of the fields of a leave request (D-4); read lists and choices with references (D-5); run `ubos-server --help` (D-6).
  3. A page wholly refused by a row policy (`eq_denied`, DEC-129 item 2): run the query benchmark of PH-3 part 7e under policy access with a policy that refuses every row of the page.
  4. The view payload of the Web UI (report of PH-3 part 7d): compare its mode names and the order of its fields with the view resolution of the standard (STD-CLS-023).
  5. The genesis upgrade (FR-PKG-073): upgrade a Server whose VAEs hold the platform class `PlatformSchedule` from the earlier genesis to a genesis without it; inspect the upgrade change set of each VAE and the schedules of the installed Buks.
  6. Rerun the leave scenarios and the demonstration of the sample year.
- **Pass criterion:** no request is pending without an open item in some inbox; after a reassignment the Buk and the kernel history name the same approver, and the new approver is offered both decisions; D-3 … D-6 do not occur; the refused page meets MET-PERF-016; the mode names and the field order are those of the standard, or a decision states the difference; the genesis change arrives as an upgrade change set per VAE and every schedule still fires; SCN-601 … SCN-608 and the demonstration pass on both backends. An item of the remainder that is not built is dispositioned by a decision that names its phase.
- **Evidence:** step report with the result per item of the remainder, benchmark report, browser scenario report.
- **Supports:** EXIT-4-17

### VER-SCN-4510 — The `rooms` Buk and its shipped scenarios
- **Verifies:** SCN-701, SCN-702, SCN-703, SCN-704, SCN-705, SCN-706; FR-ROOMS-011, FR-ROOMS-021…025, FR-ROOMS-031…033, FR-ROOMS-041, FR-ROOMS-042; FR-FLOW-047; MET-BIZ-008, MET-BIZ-009
- **Suite:** SUITE-PH4-PACKAGES · **Phase:** PH-4
- **Environment:** CI and workstation, in memory and on PostgreSQL 16
- **Procedure:**
  1. Build, test, pack, sign and verify the `rooms` Buk with Forge; its scenarios SCN-701 … SCN-706 are shipped with the archive and run at the installation on the sandbox.
  2. Install the Buk through its install plan, load the sample data (`buks/rooms/sample/`) and run every scenario through the Server API against the requirements FR-ROOMS-011 … FR-ROOMS-042; compare the outcome of every submission, decision and cancellation and the calendar of every sample day with the expected outcomes.
  3. Send overlapping submissions for one room at the same time, repeated, and count the accepted ones (FR-ROOMS-023).
  4. End pending decisions over UBTP and the REST facade, by withdrawal and by expiry, and read the bookings (FR-ROOMS-033, FR-FLOW-047).
  5. Inspect the Buk: the overlap rule, the approval and the calendar are declared with the means of BPA 1.0.1 — no object or port exists only to work around a gap of the kernel. Scan `crates/` and the Web client for names of the `rooms` Buk.
- **Pass criterion:** all scenarios pass on both backends with identical outcomes; 0 outcomes differ from the expected ones; in every repetition of step 3 exactly one submission is accepted; 0 bookings are pending without an open decision; 0 workarounds (MET-BIZ-009); 0 lines of code specific to the package (MET-BIZ-008).
- **Evidence:** Buk verification record, scenario report with the comparison, inspection record with the code scan.
- **Supports:** EXIT-4-18

### VER-SCN-4520 — The room-booking scenarios through the browser on the generated Web UI
- **Verifies:** SCN-701, SCN-702, SCN-703, SCN-704, SCN-705, SCN-706; FR-ROOMS-031, FR-ROOMS-041; DSN-WSP-101, DSN-WSP-112; MET-BIZ-008, MET-QUAL-026
- **Suite:** SUITE-WSP-E2E · **Phase:** PH-4
- **Environment:** a Server on PostgreSQL 16 with the `leave` Buk 2.0 and the `rooms` Buk; Playwright with Chromium
- **Procedure:**
  1. Drive SCN-701 … SCN-706 through the browser: each actor signs in as a principal of its own, books, moves and cancels through the generated forms, decides through the inbox, and reads the calendar list, the detail pages and the history of a booking.
  2. Rerun SCN-601 … SCN-608 of the `leave` Buk through the browser on the same Server.
  3. Compare the source of the Web client with that of the PH-3 acceptance build: list every change and check that it is generic; scan the source for names of the `rooms` and the `leave` Buk.
- **Pass criterion:** 100% of the scenarios of both Buks pass through the browser; every change of the Web client since the acceptance build is generic; 0 lines of package-specific code in the Web client.
- **Evidence:** browser scenario report with traces, code scan with the list of changes.
- **Supports:** EXIT-4-19

### VER-SCN-4530 — `leave` and `rooms` on one production Server
- **Verifies:** SCN-707; DSN-NOD-622; MET-OPS-024, MET-BIZ-008
- **Suite:** SUITE-NOD-OPS · **Phase:** PH-4
- **Environment:** one Server and PostgreSQL 16 in the `production` preset (the deployment of EXIT-3-21), on the development machine and on the production host of UBS-PH-4 §4
- **Procedure:**
  1. On a Server that runs the `leave` Buk 2.0 with data, record the head roots, install the verified `rooms` Buk on the protected line, and compare the classes, the data and the policies of `leave` before and after.
  2. Grant the roles of each Buk to different principals and to one principal both; as each principal, request every page, list and port of the other Buk.
  3. Run the leave demonstration of the sample year and the room-booking scenarios on the same Server, interleaved; compare the leave results with the expected results of `buks/leave/sample/`.
  4. Revert the installation of `rooms` on a copy of the deployment; upgrade `rooms` while leave requests are pending; take a backup and run the restore drill with both Buks installed.
- **Pass criterion:** the installation changes nothing of `leave`; 0 requests succeed across the two Buks beyond the grants; 0 leave results differ from the expected results (MET-OPS-024); after the revert `leave` is unchanged; the restored head roots equal the recorded ones.
- **Evidence:** operations report with the installation record, the security table of step 2, the demonstration report and the restore-drill report.
- **Supports:** EXIT-4-19

### VER-SCN-4540 — PH-4 acceptance on the production deployment
- **Verifies:** the goal of UBS-PH-4 §1; SCN-601, SCN-602, SCN-603, SCN-604, SCN-605, SCN-606, SCN-607, SCN-608, SCN-701, SCN-702, SCN-703, SCN-704, SCN-705, SCN-706, SCN-707; MET-QUAL-026
- **Suite:** SUITE-PH4-PACKAGES · **Phase:** PH-4
- **Environment:** the production host of UBS-PH-4 §4
- **Procedure:**
  1. The operator upgrades the production deployment of the PH-3 acceptance to the PH-4 release and installs the `rooms` Buk beside the `leave` Buk (SCN-707).
  2. The owner and at least two more persons use both systems in the browser, each signed in as a different principal, through the checklists of SCN-701 … SCN-706 and of SCN-601 … SCN-608; a result is recorded per scenario.
  3. Run the regression of PH-1 … PH-3 on the release.
- **Pass criterion:** every scenario is completed by the persons without help from the API; the regression passes.
- **Evidence:** acceptance record, regression report.
- **Supports:** EXIT-4-20

### VER-SCN-4550 — Forge finds seeded defects and installed tests enforce policies (DEC-148)
- **Verifies:** FR-DEV-014, FR-DEV-015, FR-DEV-054, FR-DEV-055
- **Suite:** SUITE-FRG-CHECK · **Phase:** PH-4
- **Environment:** CI and workstation, in memory
- **Procedure:**
  1. For every defect of FR-DEV-014, seed it once into a valid Buk and run `forge check`; record the finding, its severity, its place and the exit code.
  2. Run `forge check` on the sample Buks `leave` (every version) and `rooms`, on every example of `docs/buk-reference/examples/` and on the Buk of the AI trial (`verify/reports/buk-trial-expense/expense/`).
  3. Remove a policy that a workflow start or a port call needs and run the Buk's installed tests; run `execute` steps whose principal is given by `principal`, `as:` and `ctx.principal` for a person without the right.
  4. Seed about 15 typical AI mistakes into the expense Buk of the AI trial, one at a time, and count those that `forge check` or `forge test` reports, with the Forge of DEC-147 and with the Forge of DEC-148.
- **Pass criterion:** every seeded defect of step 1 is an error naming its file and item; 0 findings in step 2 that the kernel would accept; every refusal of step 3 fails its test as the person would be refused; step 4 reports both counts.
- **Evidence:** Forge test report, the corpus of seeded defects, the comparison of step 4.
- **Supports:** EXIT-4-11

### VER-BENCH-0300 — Multi-tenant scale and fairness
- **Verifies:** NR-SCAL-002, NR-PERF-022, NR-COST-003, FR-TEN-024, DSN-NOD-002, DSN-NOD-222
- **Suite:** SUITE-DVM-BENCH, SUITE-NOD-BENCH · **Phase:** PH-5
- **Environment:** ENV-REF-CELL with WL-TENANTS-1K
- **Procedure:**
  1. Load 1,000 small and 3 large tenants; run WL-MIXED-OLTP per tenant.
  2. Drive one large tenant to 10× load; measure small-tenant p95 read latency and job start latency.
  3. Measure marginal memory and storage per idle small tenant.
- **Pass criterion:** NR-PERF targets met for all tenants; small-tenant latency increase ≤ 30%; job start p95 ≤ 5 s; NR-COST-003 met.
- **Evidence:** scale report.
- **Supports:** EXIT-4-01
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): multi-tenant Cells, the Control Plane, usage metering and history tiering are not needed by the steps of UBS-PH-4 §11.

### VER-FAULT-7500 — Online tenant migration
- **Verifies:** FR-TEN-072, NR-AVAIL-004, DSN-CTL-203, DSN-NOD-411, SCN-404
- **Suite:** SUITE-CTL-ORCH, SUITE-PH4-PLATFORM · **Phase:** PH-5
- **Environment:** two ENV-REF-CELL instances
- **Procedure:**
  1. Migrate 10 test tenants up to 1 TB under write load, injecting CTL and node crashes at each step in some runs.
  2. Migrate one real tenant during a maintenance window agreed with the customer.
  3. Compare roots at cut-over; measure write pause.
- **Pass criterion:** all migrations complete or abort safely; equal roots; write pause ≤ 30 s; reads uninterrupted.
- **Evidence:** migration reports.
- **Supports:** EXIT-4-02
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): multi-tenant Cells, the Control Plane, usage metering and history tiering are not needed by the steps of UBS-PH-4 §11.

### VER-SEC-7500 — Control Plane blindness and orchestration safety
- **Verifies:** AR-006, CST-017, DSN-CTL-001, DSN-CTL-003, DSN-NOD-641
- **Suite:** SUITE-CTL-BLIND · **Phase:** PH-5
- **Environment:** staging Cell and CTL
- **Procedure:**
  1. Architecture inspection of every CTL credential and interface.
  2. Penetration test targeting business-data access from CTL and operator tooling.
  3. Attempt destructive operations with a single operator.
- **Pass criterion:** 0 business-data paths; destructive operations require two approvals.
- **Evidence:** inspection record, pen-test report.
- **Supports:** EXIT-4-03
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): multi-tenant Cells, the Control Plane, usage metering and history tiering are not needed by the steps of UBS-PH-4 §11.

### VER-CONF-8700 — Usage chain and rating reproducibility
- **Verifies:** FR-BILL-011, FR-BILL-012, DSN-CTL-401, DSN-CTL-402, DSN-CTL-404
- **Suite:** SUITE-CTL-USAGE · **Phase:** PH-5
- **Environment:** staging Cell and CTL
- **Procedure:**
  1. Push usage with duplicates, gaps and tampered records; import air-gapped files.
  2. Rate the same usage twice.
- **Pass criterion:** duplicates ignored; gaps and tampering detected; identical rating results.
- **Evidence:** suite report.
- **Supports:** EXIT-4-03
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): multi-tenant Cells, the Control Plane, usage metering and history tiering are not needed by the steps of UBS-PH-4 §11.

### VER-CONF-7900 — Exchange end to end with third parties
- **Verifies:** SCN-403, FR-PKG-061…063, FR-BILL-031, FR-BILL-032, FR-BILL-041, FR-BILL-042, DSN-EXC-001…009
- **Suite:** SUITE-EXC-PUB, SUITE-EXC-VERIFY, SUITE-EXC-LIC, SUITE-EXC-MONEY · **Phase:** PH-5
- **Environment:** production Exchange (pilot publishers)
- **Procedure:**
  1. Three third-party publishers publish Buks; EXC verifies twice on different workers.
  2. Customers license them; nodes validate licences online and offline.
  3. Invoice customers; pay out publishers; reconcile the EXC ledger.
- **Pass criterion:** ≥ 3 Buks listed and paid out; verification records identical; ledger balanced; statements match payouts.
- **Evidence:** Exchange reports, publisher statements.
- **Supports:** EXIT-4-04
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): the Buk Exchange with licences, invoicing and payouts is not needed by the steps of UBS-PH-4 §11.

### VER-CONF-8300 — Certification of the reference DVM and a third party
- **Verifies:** SCN-407, FR-STD-051, FR-STD-052, FR-STD-053, DSN-BPA-008, STD-CONF-020
- **Suite:** SUITE-BPA-CERT · **Phase:** PH-5
- **Environment:** certification environment
- **Procedure:**
  1. The vendor submits a signed report; the steward reproduces the run from the same source.
  2. Issue certificates for passing profiles; publish in the registry; verify certificates with the public API.
- **Pass criterion:** reference DVM certified; ≥ 1 third party certified (MET-BIZ-021).
- **Evidence:** certificates, reproduction reports.
- **Supports:** EXIT-4-05
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): the certification programme, third-party implementations and the extension registry are not needed by the steps of UBS-PH-4 §11.

### VER-SEC-2400 — Worker result verification
- **Verifies:** SCN-410, FR-EVT-061…065, DSN-NOD-240…245
- **Suite:** SUITE-NOD-JOBS · **Phase:** PH-5
- **Environment:** customer-like network with a worker pool
- **Procedure:**
  1. Run a batch on 10 workers; make one worker return corrupted results and one run a tampered component.
- **Pass criterion:** corrupted results detected by sampling or hash mismatch; tampered component refused; offending workers quarantined; batch completes correctly.
- **Evidence:** worker report.
- **Supports:** EXIT-4-06
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): worker pools are not needed by the steps of UBS-PH-4 §11.

### VER-BENCH-7500 — Cell availability SLO
- **Verifies:** NR-AVAIL-001 (PH-4)
- **Suite:** SUITE-CTL-SCALE · **Phase:** PH-5
- **Environment:** production Cell
- **Procedure:**
  1. Measure availability with synthetic probes from three regions every 30 s over 60 days.
- **Pass criterion:** ≥ 99.9% (MET-OPS-040).
- **Evidence:** SLO report.
- **Supports:** EXIT-4-07
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): multi-tenant Cells, the Control Plane, usage metering and history tiering are not needed by the steps of UBS-PH-4 §11.

### VER-SEC-9500 — Residency, supply chain and key custody
- **Verifies:** NR-PRIV-004, NR-SEC-006, NR-SEC-007 (SLSA L3), CR-GDPR-008
- **Suite:** SUITE-REGRESSION · **Phase:** PH-5
- **Environment:** production Cell and build system
- **Procedure:**
  1. Audit storage, processing and model-call locations against residency policies using egress logs and cloud inventories.
  2. Verify SLSA L3 provenance for all artifacts.
  3. Inspect key custody (HSM or KMS) for all platform signing keys.
- **Pass criterion:** 0 out-of-region findings; 100% artifacts with L3 provenance; 100% platform keys in HSM or KMS.
- **Evidence:** security report.
- **Supports:** EXIT-4-08
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): multi-tenant Cells, the Control Plane, usage metering and history tiering are not needed by the steps of UBS-PH-4 §11.

### VER-INSP-9503 — SOC 2 readiness
- **Verifies:** CR-SOC2-001…010
- **Suite:** SUITE-REGRESSION · **Phase:** PH-5
- **Environment:** organisation and Cell service
- **Procedure:**
  1. External auditor readiness assessment over controls, policies and evidence.
- **Pass criterion:** 0 high exceptions; audit period started.
- **Evidence:** auditor letter.
- **Supports:** EXIT-4-09
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): the SOC 2 audit of the Cell service and the compliance of the hosted platform are not needed by the steps of UBS-PH-4 §11.

### VER-INSP-5002 — Localisation QA
- **Verifies:** NR-LOC-001, NR-LOC-002, FR-LOC-011
- **Suite:** SUITE-WSP-E2E · **Phase:** PH-5
- **Environment:** staging
- **Procedure:**
  1. Automated scan for externalised strings; linguistic QA of business and builder screens in ES, FR, DE, JA and ZH.
- **Pass criterion:** 100% externalised; 0 blocking linguistic issues.
- **Evidence:** localisation QA report.
- **Supports:** EXIT-4-10
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): Executable Books and the further UI languages are not needed by the steps of UBS-PH-4 §11.

### VER-INSP-9504 — PH-4 traceability and regression
- **Verifies:** all PH-4 Must FR, NR and CR; all earlier suites
- **Suite:** SUITE-REGRESSION · **Phase:** PH-4
- **Environment:** CI
- **Procedure:**
  1. Generate the traceability report; confirm all earlier suites passed.
- **Pass criterion:** no uncovered Must requirement; all earlier suites green.
- **Evidence:** traceability and regression reports.
- **Supports:** EXIT-4-11
- **Phase note:** Kept in PH-4 by DEC-137 (PH-4 re-baselined as a small phase): the Must requirements of PH-4 are FR-PKG-073, FR-FLOW-047 and the nine Must requirements of the `rooms` Buk; the earlier suites are those of PH-1 … PH-3.

### VER-FORM-0200 — Sync protocol model
- **Phase note:** moved from PH-3 by DEC-024; the number is kept.
- **Verifies:** STD-SYNC-006, FR-SYNC-015, DSN-DVM-952
- **Suite:** SUITE-DVM-FORM · **Phase:** PH-5
- **Environment:** model-checking workstation
- **Procedure:**
  1. Model device and server branches, scopes, have/want, integration and rejections.
  2. Check convergence, no data loss, scope safety (no out-of-scope data on devices).
- **Pass criterion:** 0 violations at 2 devices × 1 server × 3 objects × 4 changes.
- **Evidence:** model and checker output.
- **Supports:** EXIT-4-12
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): SQLite, Box, the desktop and mobile apps and device sync are not needed by the steps of UBS-PH-4 §11.

### VER-SIM-2200 — Offline sync simulation and efficiency
- **Phase note:** moved from PH-3 by DEC-024; the number is kept.
- **Verifies:** FR-SYNC-011…014, FR-SYNC-031…034, NR-PERF-018, DSN-NOD-501…506, SCN-401
- **Suite:** SUITE-NOD-SYNC · **Phase:** PH-5
- **Environment:** simulation cluster; ENV-REF-WAN for efficiency
- **Procedure:**
  1. Simulate 10,000 offline/online cycles with conflicting edits, scope changes and interrupted transfers.
  2. Measure sync of 100 changes in 1 M objects over WAN.
- **Pass criterion:** 0 data loss; convergence in 100% of cycles; NR-PERF-018 met.
- **Evidence:** sync report.
- **Supports:** EXIT-4-12
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): SQLite, Box, the desktop and mobile apps and device sync are not needed by the steps of UBS-PH-4 §11.

### VER-SCN-3200 — Device suite
- **Phase note:** moved from PH-3 by DEC-024; the number is kept.
- **Verifies:** FR-UX-071, FR-UX-072, NR-PORT-001, NR-PERF-023, NR-SCAL-008, DSN-WSP-201…204
- **Suite:** SUITE-WSP-E2E · **Phase:** PH-5
- **Environment:** ENV-REF-BOX (Windows, macOS, Linux), ENV-REF-MOBILE (iOS, Android)
- **Procedure:**
  1. Run install, unlock, offline work, sync, conflict resolution, backup and restore on each platform.
  2. Measure cold start with 100,000 objects and reads with 1 M objects.
- **Pass criterion:** all steps pass on every platform; NR-PERF-023 and NR-SCAL-008 met.
- **Evidence:** device report.
- **Supports:** EXIT-4-13
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): SQLite, Box, the desktop and mobile apps and device sync are not needed by the steps of UBS-PH-4 §11.

### VER-CONF-8406 — BPA 1.1 Sync profile
- **Phase note:** moved from PH-3 by DEC-024; the number is kept.
- **Verifies:** STD-SYNC-001…006 vectors (VER-CONF-5700…5899)
- **Suite:** SUITE-DVM-CONF · **Phase:** PH-5
- **Environment:** ENV-REF-SERVER, ENV-REF-BOX
- **Procedure:**
  1. Run the Sync profile vectors and all earlier vectors.
- **Pass criterion:** 100% pass.
- **Evidence:** signed runner reports, release manifest.
- **Supports:** EXIT-4-14
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): SQLite, Box, the desktop and mobile apps and device sync are not needed by the steps of UBS-PH-4 §11.

### VER-CONF-8408 — SQLite adapter conformance
- **Verifies:** NR-PORT-003, NR-DET-002, DSN-DVM-001, MET-QUAL-040
- **Suite:** SUITE-DVM-STORE, SUITE-DVM-CONF · **Phase:** PH-5
- **Environment:** ENV-REF-BOX
- **Procedure:**
  1. Run the storage adapter suite on SQLite.
  2. Run all BPA vectors of the claimed profiles on SQLite and compare roots and results with the PostgreSQL run.
- **Pass criterion:** 100% pass; identical roots and results on both backends.
- **Evidence:** signed runner reports.
- **Supports:** EXIT-4-15
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): SQLite, Box, the desktop and mobile apps and device sync are not needed by the steps of UBS-PH-4 §11.

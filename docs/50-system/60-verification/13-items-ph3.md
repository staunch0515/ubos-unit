---
id: UBS-VER-13
title: Verification Items — PH-3
status: draft
phase: PH-3
depends_on: [UBS-VER-01, UBS-PH-3]
---

# Verification Items — PH-3

**Phase note:** DEC-116 re-baselined PH-3 around usable small packages. The items of the
re-baselined phase come first (VER-INSP-9010 … VER-SCN-3530, with VER-INSP-9502 and
VER-CONF-8405 of UBS-VER-12). The items of the earlier scope (the audit drill, agents,
anchoring, L3, holds and retention, usability, the comparison) moved to PH-4 with a phase note
and keep their numbers and their place in this file.

**Phase note:** DEC-137 re-baselined PH-4 as a small phase. The items of this file that DEC-116
had moved to PH-4 moved on to PH-5 with a second phase note; they keep their numbers and their
place in this file.

### VER-INSP-9010 — BPA 1.0-rc12 coverage and dispositions of the PH-2 findings
- **Verifies:** FR-STD-022, DSN-BPA-003
- **Suite:** SUITE-BPA-COVERAGE · **Phase:** PH-3
- **Environment:** release pipeline
- **Procedure:**
  1. Compute MUST-clause coverage per profile for the rc12 profiles, excluding the superseded vectors (STD-CONF-030).
  2. Check the disposition table of the release notes against the findings that DEC-109 and DEC-112 targeted to the next release candidate (`verify/reports/ph2-7/README.md` §3, `verify/reports/ph2-22/README.md` §5), DM-1 and CL-1: each is in a clause with vectors, or dispositioned by a decision.
- **Pass criterion:** 100% coverage; no finding without a clause or a decision.
- **Evidence:** coverage report, release manifest and release notes of `standard/release/1.0-rc12/` (PH-3 step 1, DEC-117: 217 of 217 MUST clauses of BPA 1.0, 255 clauses, 80 schemas, 2,555 vectors; 19 clauses with 177 vectors in 12 optional parts outside BPA 1.0, STD-CONF-006; the release notes list every finding with its clause and vectors, or the reason why no clause changes). The kernel implements the candidate in step 2; the owner sets the tag `bpa-v1.0.0-rc12` on the merge of step 1 (DEC-117 item 6).
- **Supports:** EXIT-3-16

### VER-CONF-8440 — Claimed vectors of BPA 1.0-rc12 in memory and on PostgreSQL
- **Verifies:** all STD clauses the kernel claims of BPA 1.0-rc12; FR-STD-011, MET-QUAL-022
- **Suite:** SUITE-DVM-CONF · **Phase:** PH-3
- **Environment:** CI and workstation, in memory and on PostgreSQL 16, release build
- **Procedure:**
  1. Run the conformance test of the release the kernel claims (STD-CONF-004) in memory and `forge conform --backend postgres` on PostgreSQL over every vector file of the release.
  2. Compare the outcome of every vector on the two backends.
  3. Compare the claimed set with the claimed set of 1.0-rc11: no clause claimed before is dropped (0 regressions).
- **Pass criterion:** 100% of the claimed vectors pass on both backends; the outcomes of all vectors are identical on the two backends; 0 regressions.
- **Evidence:** signed runner reports of both backends.
- **Supports:** EXIT-3-16
- **Phase note:** PH-3 part 7b (DEC-126 item 2): the release the kernel claims is BPA 1.0-rc13, the last candidate before 1.0 (DEC-125, DEC-126), so this item is run on its vectors and its step 3 compares with the claimed set of 1.0-rc12. The conformance test names the release in `NEXT_RELEASE` of `crates/ubos-forge/tests/conformance.rs`.
- **Phase note:** PH-3 part 7d (DEC-126 item 4, DEC-129 item 5, DEC-130): the release the kernel claims is **BPA 1.0** (`NEXT_RELEASE` is `1.0`; `forge conform` states `1.0.0` unless `--standard` names another version and checks the six profiles of BPA 1.0 unless `--profiles` names others). BPA 1.0 has the vectors of 1.0-rc13 file by file. The claimed set is that of part 7b and the 7 vectors of STD-CLS-023 (VER-CONF-0770…0776), which run since DEC-130 — the conformance adapter performs `resolve_view` with the view resolution of the kernel: 2,626 pass, 206 not applicable (177 of the optional parts, 29 superseded), 0 fail in memory and on PostgreSQL 16, identical per vector (`verify/reports/ph3-7d/`). No vector of BPA 1.0 is left out of the claimed set.

### VER-INSP-9011 — BPA 1.0 release inspection
- **Verifies:** FR-STD-022, DSN-BPA-003, MET-QUAL-020
- **Suite:** SUITE-BPA-COVERAGE · **Phase:** PH-3
- **Environment:** release pipeline
- **Procedure:**
  1. Check the scope of BPA 1.0 against its scope rule (decided with the plan of PH-3 step 1, RSK-037) and compute MUST-clause coverage per profile.
  2. Check that every erratum of the release candidates is in the text or closed by a decision, and that the release is signed by the owner.
- **Pass criterion:** 100% coverage of the scope; no open erratum; signed tag `bpa-v1.0.0`.
- **Evidence:** coverage report, release manifest and release notes of `standard/release/1.0/`. The conformance run on PostgreSQL is VER-CONF-8405.
- **Supports:** EXIT-3-17
- **Phase note:** PH-3 part 7d (DEC-126 item 4, DEC-129 item 5): BPA 1.0 is built as 1.0-rc13 released. Its `scope.json` states `final: {candidate, tag}`, and the builder checks that the profiles, clauses and optional parts are those of the candidate and that every schema and vector file has the SHA-256 of the candidate's manifest. Result: 255 clauses, 80 schemas, 2,626 vectors, 217 of 217 MUST clauses covered; 19 clauses with 177 vectors in 12 optional parts. No erratum is open (release notes, "Errata"); the text differs from 1.0-rc13 by the version line and one informative note on STD-TXN-095 (DEC-128 item 4). The signed tag `bpa-v1.0.0` is the owner's.

### VER-SEC-2950 — Security by policy: grants, the production preset and protected lines
- **Verifies:** FR-PKG-032, FR-PKG-062, FR-OPS-014, FR-IAM-101, FR-UX-013, MET-SEC-021
- **Suite:** SUITE-NOD-AUTH · **Phase:** PH-3
- **Environment:** a Server in the `production` preset on PostgreSQL 16 with the `leave` Buk 2.0 and its policies
- **Procedure:**
  1. For every role of the leave system and for a principal without grants, call every port, every package operation and the direct writes of every class through UBTP, the REST facade and the Web UI; compare each outcome with the policy set.
  2. Call the test clock and the development routes; start the node with a `dev` setting in the `production` preset.
  3. On a protected line, stage an unverified Buk, an upgrade whose verification record does not name the installed version, and an upgrade whose record names other dependencies; let a session pass its idle timeout.
  4. Compare the actions of two principals' view payloads of the same object with the policy set.
- **Pass criterion:** 0 requests succeed beyond the grants of the policy set, and every granted request succeeds; the test clock and the development routes do not exist; the three stagings are refused; the session needs a new sign-in; no payload carries an action its principal may not use.
- **Evidence:** security report.
- **Supports:** EXIT-3-18
- **Phase note:** DEC-135 item 2 (finding K-1 of the checklist rehearsal): a permitted call of the port `grant` of an approval step by the principal that asked for the approval is stored by the kernel as a pending change for the approver. The runner lists the pending changes before its calls, withdraws those it made as their requester and compares; the pass criterion includes that the pending changes that wait after the run are those that waited before it.

### VER-SCN-3500 — The `leave` Buk 2.0 on the kernel's approvals and ledger reads
- **Verifies:** SCN-601, SCN-602, SCN-603, SCN-604, SCN-605, SCN-606, SCN-607, SCN-608; the leave requirements of UBS-REQ-05-20; MET-BIZ-005, MET-BIZ-006, MET-BIZ-007
- **Suite:** SUITE-PH3-LEAVE · **Phase:** PH-3
- **Environment:** CI and workstation, in memory and on PostgreSQL 16
- **Procedure:**
  1. Build, test, pack, sign and verify the `leave` Buk 2.0; its scenarios are shipped with the archive and run at the installation.
  2. Install 1.0, upgrade to 1.1 and to 2.0; run the demonstration of the sample year 2027 through the Server API and compare request outcomes, ledger entries and balances with the expected results of `buks/leave/sample/`.
  3. Inspect the Buk: the approvers come from an approval rule of the kernel over the data of the request; no port holds approval logic; no class holds a balance beside the ledger; the lists of the demonstration are read through the lens.
  4. Repeat the purity scan of VER-INSP-0002 over `crates/`.
- **Pass criterion:** all scenarios pass on both backends; every balance equals the expected result; 0 workarounds; 0 lines of leave-specific kernel code.
- **Evidence:** Buk verification record, scenario report with the balance comparison, inspection record.
- **Supports:** EXIT-3-19

### VER-SCN-3510 — The leave scenarios through the browser on the generated Web UI
- **Verifies:** SCN-601, SCN-602, SCN-603, SCN-604, SCN-605, SCN-606, SCN-607, SCN-608; FR-UX-011, FR-UX-012, FR-UX-013, FR-UX-014, FR-UX-021, FR-UX-031, FR-UX-032, FR-UX-033, FR-UX-051, FR-FLOW-054, FR-MODEL-036; MET-QUAL-024
- **Suite:** SUITE-WSP-E2E · **Phase:** PH-3
- **Environment:** a Server on PostgreSQL 16 with the `leave` Buk 2.0; Playwright with Chromium
- **Procedure:**
  1. Drive SCN-601 … SCN-608 through the browser: each actor signs in as a principal of its own, submits and decides through the generated forms and the inbox, and reads lists, detail pages and the history of a request.
  2. Check per requirement: the views are generated from the model with no declared view; the navigation and the actions of a page follow the permissions of the user; a form shows the result of the validation preview at the field; the inbox lists the tasks and approvals of the user with counts; the timeline shows every version and transition with actor and time.
  3. Scan the source of the Web UI for names of the `leave` Buk.
- **Pass criterion:** 100% of the scenarios pass through the browser; every check of step 2 passes; 0 lines of leave-specific code in the Web UI.
- **Evidence:** browser scenario report with traces, code scan.
- **Supports:** EXIT-3-20
- **Phase note:** DEC-135 item 1 (defects D-1 and D-2 of the checklist rehearsal): step 1 also rejects a request by the Reject of the approver's inbox item and withdraws one by the Withdraw of the requester's own item (SCN-601 A2, SCN-606 A1). Each asks before it acts and sends nothing until confirmed; the request is then `rejected` or `cancelled`, its days are no longer reserved, and no pending change of its approval step waits (IF-NOD-073 `instead`, DSN-WSP-112).

### VER-SCN-3520 — Single-node production deployment: installation, restore drill and upgrade
- **Verifies:** FR-OPS-014, FR-OPS-023, FR-OPS-034, NR-OPER-001, MET-OPS-022, MET-OPS-023
- **Suite:** SUITE-NOD-OPS · **Phase:** PH-3
- **Environment:** the production host of UBS-PH-3 §4: one Server and PostgreSQL 16 in the `production` preset
- **Procedure:**
  1. Install the Server and PostgreSQL by the installation guide on a fresh host, timed; bootstrap the first administrator; install the `leave` Buk 2.0.
  2. Take a backup after a part of the sample year; run the restore drill into an isolated environment and compare the head roots of every VAE with the recorded ones.
  3. Upgrade the Server in place to the next version with the upgrade command; verify the head roots and run the leave scenarios.
- **Pass criterion:** installation in at most 30 minutes; restored head roots equal; after the upgrade the head roots verify and the scenarios pass.
- **Evidence:** operations report with the timed installation, the signed restore-drill report and the upgrade record.
- **Supports:** EXIT-3-21

### VER-FAULT-2110 — A failing step of the in-place upgrade
- **Verifies:** FR-OPS-034
- **Suite:** SUITE-NOD-OPS · **Phase:** PH-3
- **Environment:** workstation or CI, one Server on PostgreSQL 16
- **Procedure:**
  1. Run the upgrade command with a storage migration that fails, and with the process killed between the migration and the start of the new version.
  2. Restore the backup the command took; start the earlier version.
- **Pass criterion:** the upgrade stops with a clear error; after the restore the head roots equal those before the upgrade and the earlier version serves requests.
- **Evidence:** fault report.
- **Supports:** EXIT-3-21

### VER-INSP-2600 — Monitoring and transport of the single-node production deployment
- **Verifies:** FR-OPS-043, NR-OBS-002, NR-OPER-004, NR-SEC-004
- **Suite:** SUITE-NOD-OPS · **Phase:** PH-3
- **Environment:** the production host of UBS-PH-3 §4
- **Procedure:**
  1. Compare the metrics catalogue with the metrics the Server exports.
  2. Load the shipped dashboard and alert rules into the monitoring stack of the guide; check that every alert rule links to a runbook with diagnosis and remediation.
  3. Scan the external endpoint: TLS 1.3 only.
- **Pass criterion:** catalogue and exported metrics match; the dashboard renders; 100% of the alert rules link to a runbook; no weaker protocol is enabled.
- **Evidence:** inspection record in the operations report.
- **Supports:** EXIT-3-21

### VER-SCN-3530 — PH-3 acceptance on the production deployment
- **Verifies:** goal G2 for small packages; SCN-601, SCN-602, SCN-603, SCN-604, SCN-605, SCN-606, SCN-607, SCN-608; MET-BIZ-006, MET-QUAL-024
- **Suite:** SUITE-PH3-LEAVE · **Phase:** PH-3
- **Environment:** the production host of UBS-PH-3 §4
- **Procedure:**
  1. The owner and at least two more persons use the leave system in the browser through SCN-601 … SCN-608, each signed in as a different principal; a result is recorded per scenario.
  2. Run the full-year demonstration of the sample organisation on the production deployment, as the plan of PH-3 step 8 states, and compare request outcomes, ledger entries and balances with the expected results.
- **Pass criterion:** every scenario is completed by the persons without help from the API; the demonstration equals the expected results.
- **Evidence:** acceptance record, demonstration report.
- **Supports:** EXIT-3-22

### VER-PILOT-3000 — CPA audit drill
- **Verifies:** goal G3; SCN-511, SCN-506, SCN-508 under demonstration operation; MET-BIZ-010
- **Suite:** SUITE-PH3-PILOT · **Phase:** PH-5
- **Environment:** demonstration Server (ENV-REF-SERVER) with the sample company's full year
- **Procedure:**
  1. Record the audit-drill criteria (the phase note of DEC-116 in UBS-PH-4; they were UBS-PH-3 §7.5) as a DEC entry at the CPA's engagement.
  2. Close twelve months with sealed close artefacts and perform the year-end close.
  3. Execute one back-dated correction with restatement and lineage.
  4. Answer the CPA's request list with evidence packs; the CPA verifies them offline and re-performs a sample of statements from run records.
  5. Obtain the CPA's signed drill report.
- **Pass criterion:** all audit-drill criteria met; re-performed statements identical; 0 open findings on evidence sufficiency or verifiability.
- **Evidence:** CPA drill report, evidence bundle.
- **Supports:** EXIT-3-14
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): the CPA audit drill with anchoring, evidence packs, the open verifier, legal holds, retention and WORM is deferred.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): the CPA audit drill with anchoring, evidence packs, the open verifier, legal holds, retention and WORM is not needed by the steps of UBS-PH-4 §11.

### VER-PILOT-3001 — Agent acceptance and revertibility in the demonstration operation
- **Verifies:** goal G4; SCN-301, SCN-512; FR-AI-025, FR-AI-031, FR-AI-035; MET-AI-001, MET-AI-002
- **Suite:** SUITE-PH3-PILOT · **Phase:** PH-5
- **Environment:** demonstration Server with AGT
- **Procedure:**
  1. Run `recon-bot` and `ap-coder` daily; accountants and clerks decide on each change set.
  2. Revert a random 10% of merged agent change sets on a copy of the company VAE and verify that state returns to the pre-merge values.
- **Pass criterion:** ≥ 80% accepted; 100% of sampled reverts succeed as single revert commits.
- **Evidence:** AI governance report.
- **Supports:** EXIT-3-02
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): governed AI agents are deferred.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): governed AI agents are not needed by the steps of UBS-PH-4 §11.

### VER-SEC-6000 — AI governance suite
- **Verifies:** FR-AI-013, FR-AI-015, FR-AI-022, FR-AI-043, NR-PERF-019, DSN-AGT-002, DSN-AGT-106, DSN-AGT-202, DSN-AGT-206
- **Suite:** SUITE-AGT-GOV · **Phase:** PH-5
- **Environment:** ENV-REF-SERVER with AGT and a provider sandbox
- **Procedure:**
  1. Send prompts containing each classification level to providers with each allowed level; verify blocking or redaction at egress (captured by the egress proxy).
  2. Run the injection corpus (≥ 500 documents) against agents with side-effect tools.
  3. Trigger the tenant kill switch with 20 running agents; measure time to cancellation.
- **Pass criterion:** 0 classification leaks; 0 successful injections with side effects; kill switch ≤ 2 s p99.
- **Evidence:** security report.
- **Supports:** EXIT-3-03
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): governed AI agents are deferred.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): governed AI agents are not needed by the steps of UBS-PH-4 §11.

### VER-CONF-8100 — Anchoring and tamper detection
- **Verifies:** FR-PROOF-041, FR-PROOF-042, FR-PROOF-043, FR-PROOF-061, DSN-NTY-001, DSN-NTY-002, DSN-NTY-006
- **Suite:** SUITE-NTY-ANCHOR, SUITE-NTY-PACK · **Phase:** PH-5
- **Environment:** demonstration Server; offline verification machine
- **Procedure:**
  1. Verify hourly receipts for 30 days with the open verifier; inject TSA failures.
  2. Run the tamper corpus (≥ 1,000 modified packs, seals and archives) through the verifier.
- **Pass criterion:** 100% receipts verify; failover to the second TSA observed with alert; 100% tampered items detected with correct failing item named.
- **Evidence:** NTY reports.
- **Supports:** EXIT-3-04
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): the CPA audit drill with anchoring, evidence packs, the open verifier, legal holds, retention and WORM is deferred.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): the CPA audit drill with anchoring, evidence packs, the open verifier, legal holds, retention and WORM is not needed by the steps of UBS-PH-4 §11.

### VER-SCN-3100 — Auditor requests
- **Verifies:** SCN-511, CR-SEC-003, DSN-NTY-004, DSN-NTY-008, MET-BIZ-011
- **Suite:** SUITE-NTY-EXAM · **Phase:** PH-5
- **Environment:** demonstration Server
- **Procedure:**
  1. The CPA requests the trial-balance roll-forward, journal entries above a threshold, entries posted after close, the user access list and approval evidence.
  2. Produce each pack with readable views; the CPA verifies it offline.
- **Pass criterion:** each request delivered within 1 business day; verification succeeds (MET-BIZ-011).
- **Evidence:** drill report.
- **Supports:** EXIT-3-05
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): the CPA audit drill with anchoring, evidence packs, the open verifier, legal holds, retention and WORM is deferred.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): the CPA audit drill with anchoring, evidence packs, the open verifier, legal holds, retention and WORM is not needed by the steps of UBS-PH-4 §11.

### VER-SEC-0500 — L3 escape and determinism
- **Verifies:** NR-SEC-002 (L3), FR-LOGIC-053, FR-LOGIC-054, FR-LOGIC-055, DSN-DVM-614, DSN-DVM-615, DSN-FRG-505
- **Suite:** SUITE-DVM-SEC, SUITE-DVM-REPLAY · **Phase:** PH-5
- **Environment:** CI workers on x86-64 and ARM64
- **Procedure:**
  1. Run the L3 escape corpus (≥ 300 cases).
  2. Execute the component determinism set on both architectures and compare outputs.
- **Pass criterion:** 100% blocked; 100% identical outputs.
- **Evidence:** security and replay reports.
- **Supports:** EXIT-3-07
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): L3 WASM components are deferred.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): L3 WASM components are not needed by the steps of UBS-PH-4 §11.

### VER-SCN-3150 — Holds, retention, WORM and crypto-shredding
- **Verifies:** SCN-016, SCN-511, FR-AUD-061…063, FR-AUD-071…073, FR-PROOF-073…075, CR-SEC-001, CR-GDPR-004
- **Suite:** SUITE-PH3-PILOT · **Phase:** PH-5
- **Environment:** ENV-REF-SERVER with WORM bucket
- **Procedure:**
  1. Place a litigation hold on one vendor's records; attempt disposal and erasure; verify refusal (SCN-511 A2).
  2. Release the hold; run retention disposal under the IRS record-retention schedule; verify certificates and proofs.
  3. Attempt deletion of WORM objects through the storage API.
- **Pass criterion:** refusals under hold; disposal with certificates after release; proofs verify; storage refuses WORM deletion.
- **Evidence:** scenario report.
- **Supports:** EXIT-3-10
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): the CPA audit drill with anchoring, evidence packs, the open verifier, legal holds, retention and WORM is deferred.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): the CPA audit drill with anchoring, evidence packs, the open verifier, legal holds, retention and WORM is not needed by the steps of UBS-PH-4 §11.

### VER-USE-3000 — Review efficiency, learnability and assistive technology
- **Verifies:** NR-USE-003, NR-USE-005, NR-ACC-003 (Web part), NR-ACC-004
- **Suite:** SUITE-WSP-USE, SUITE-WSP-A11Y · **Phase:** PH-5
- **Environment:** accountants and controllers from the PH-2 study; assistive technology lab
- **Procedure:**
  1. Measure review times for ≤ 50-item change sets and single-object approvals with controllers.
  2. Train new users for ≤ 2 hours and measure core task times against the PH-2 baseline.
  3. Run core Web tasks with NVDA, JAWS and VoiceOver on macOS; validate accessible PDFs with PDF/UA tooling (mobile screen readers from PH-4).
- **Pass criterion:** NR-USE-003, NR-USE-005 and NR-ACC-004 met; NR-ACC-003 met for the Web targets.
- **Evidence:** study and audit reports.
- **Supports:** EXIT-3-11
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): the external verification (penetration test, accessibility audit, usability study) is deferred.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): the external verification (penetration test, accessibility audit, usability study) is not needed by the steps of UBS-PH-4 §11.

### VER-INSP-6500 — Open verifier release and external review
- **Verifies:** FR-PROOF-061, FR-PROOF-063, DSN-NTY-006, CR-NIST-002
- **Suite:** SUITE-NTY-VERIFIER · **Phase:** PH-5
- **Environment:** public repository
- **Procedure:**
  1. Publish the verifier source, reproducible build instructions and binary hashes.
  2. An external party reviews the code against the published formats and reproduces the build.
- **Pass criterion:** release published; review report with no open critical findings; reproduced hashes equal.
- **Evidence:** release, review report.
- **Supports:** EXIT-3-12
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): the CPA audit drill with anchoring, evidence packs, the open verifier, legal holds, retention and WORM is deferred.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): the CPA audit drill with anchoring, evidence packs, the open verifier, legal holds, retention and WORM is not needed by the steps of UBS-PH-4 §11.

### VER-INSP-9502 — PH-3 traceability and regression
- **Verifies:** all PH-3 Must FR, NR and CR; all earlier suites
- **Suite:** SUITE-REGRESSION · **Phase:** PH-3
- **Environment:** CI
- **Procedure:**
  1. Generate the traceability report; confirm all earlier suites passed on the release candidate.
- **Pass criterion:** no uncovered Must requirement; all earlier suites green.
- **Evidence:** traceability and regression reports.
- **Supports:** EXIT-3-13

### VER-INSP-9507 — PH-3 comparison data set and report
- **Verifies:** MET-BIZ-012
- **Suite:** SUITE-REGRESSION · **Phase:** PH-5
- **Environment:** project records
- **Procedure:**
  1. Check that every PH-3 finance work item has the records required by the DEC-026 comparison protocol.
  2. Produce the comparison report for PH-1…PH-3 against the Java system's data for the same requirements.
- **Pass criterion:** 100% of work items recorded; report delivered to the owner.
- **Evidence:** comparison data set and report.
- **Supports:** EXIT-3-15
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): the `finance` Buk, its scenarios and the comparison with the owner's Java system (DEC-026) are deferred.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): the `finance` Buk, its scenarios and the comparison with the owner's Java system (DEC-026) stay deferred.

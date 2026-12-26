---
id: UBS-PH-3
title: PH-3 — Usable Small Packages: Policy Security, Kernel Expressiveness, a Generated Web UI and Single-Node Production
status: draft
phase: PH-3
depends_on: [UBS-PH-00, UBS-PH-2]
---

# PH-3 — Usable Small Packages: Policy Security, Kernel Expressiveness, a Generated Web UI and Single-Node Production

**Phase note:** Re-baselined by DEC-116 (2026-12-22). PH-3 was "CPA Audit Drill, Evidence and
Governed AI" (DEC-022, DEC-023): a year of the sample company's books with anchored evidence,
an external CPA audit drill, governed finance agents and L3 WASM components. DEC-108
(2026-12-22) re-planned PH-2 around a small leave-request Buk and gave PH-3 what PH-2 no
longer built: steps 8–20 of UBS-PH-2 §11 (protection, the `finance` Buk with SCN-501…510 and
the migration of the sample company, the HA Server and disaster recovery, the integration and
identity edge, notifications, files and search, the Web Workspace with Smart Grid, the lean
Studio and Forge 1.0, Bridge, the benchmarks at scale, the external verification and BPA 1.0
final), the parts trimmed from step 7 and the deferred exit criteria EXIT-2-01, -05…-11 and
-14 — 169 FR, 54 NR, 16 CR, 167 DSN, 17 scenarios and 14 verification items; DEC-114 added 9
FR. That made PH-3 a large programme (RSK-029). The owner decided on 2026-12-22 to take a
short path to something usable instead: PH-3 now makes small business packages such as the
`leave` Buk really usable, and nothing else. Every requirement, design, scenario and
verification item of PH-3 that this goal does not need moved to PH-4 with a phase note naming
DEC-116: 279 FR, 58 NR, 32 CR, 234 DSN, 26 scenarios and 23 verification items. The exit
criteria EXIT-3-02, -03, -04, -05, -07, -10, -11, -12, -14 and -15 are deferred to PH-4 with
their IDs; EXIT-3-16 … EXIT-3-22 are new. Finance stays deferred; the finance requirements
stay frozen at version 1.0 (DEC-029). IDs are unchanged.

## 1. Goal and business value

PH-3 makes small business packages such as the `leave` Buk usable: people sign in with a
browser, work through generated forms, lists and an inbox, and their data lives on a
production deployment that is secured by policies, backed up and upgradable. PH-2 proved that
a package can be built, installed and upgraded without kernel code of its own (EXIT-2-21), but
only through the API, on the unrestricted `dev` preset, and with four stated limits (DEC-112,
DEC-115): the Buk's approvals were its own port logic, no policy restricted a principal, the
Buk kept balance objects beside the ledger, and lists were not read through lenses. PH-3
removes the four limits in the standard and in the kernel, adds the smallest Web interface
that a business user needs, and puts one Server with PostgreSQL into production form. It
completes business goal **G2** for small packages: the `leave` Buk 2.0 is used by people in a
browser with zero kernel code and zero user-interface code specific to it. BPA 1.0 is released
as final in this phase.

Measurable outcomes:
1. BPA 1.0-rc12 carries every clause finding that DEC-109 and DEC-112 targeted to the next
   release candidate; BPA 1.0 is released, and 100% of the vectors in its scope pass on
   PostgreSQL (MET-QUAL-020, MET-QUAL-022).
2. In the production preset a principal can do only what the policy set grants; 0 actions
   beyond the policies succeed in the security test (MET-SEC-021).
3. The `leave` Buk 2.0 uses the kernel's approvals and reads its balances from the ledger,
   with 0 workarounds for kernel gaps and 0 lines of leave-specific kernel code (MET-BIZ-007,
   MET-BIZ-005); the balances of the sample year equal the expected results (MET-BIZ-006).
4. The leave scenarios SCN-601 … SCN-608 pass through a browser on the generated Web UI
   (MET-QUAL-024), with 0 lines of leave-specific code in the Web UI.
5. One Server with PostgreSQL is installed by the guide in at most 30 minutes (NR-OPER-001),
   restored from its backup with verified head roots (MET-OPS-022) and upgraded in place with
   its data and its Buk intact.
6. Every PH-3 Must requirement is covered by passing verification items, and all PH-1 and
   PH-2 suites still pass.

## 2. Systems and components in scope

| System | Components | Depth |
|---|---|---|
| BPA | 1.0-rc12 with the clause findings of PH-2 steps 7, 22 and 23; BPA 1.0 final | hardened |
| DVM | approvers derived from object data, reassignment of a pending change and `ctx.principal` in guards; a ledger balance read from logic; workflow targets as expressions, starting a workflow from logic, calls within an asset, typed parameters; schedules as a Buk item with parameters over the slot, `close_period` callable from logic or a schedule; authority-relative URIs; shipped scenarios on an isolated sandbox; lenses on `query`, `history` and the other reads; the port of a write in the policy context; the protected-line check of verified Buks with a verification record naming the previous version and the dependencies; view resolution and view payloads | extended |
| NOD | grants computed from the policy set for every principal and for the package operations; the `production` preset (no test clock, authenticated requests only, TLS); sessions and sign-in for the Web UI; the routes the Web UI needs (view payloads, inbox, history); backup with a restore drill; the in-place upgrade of a single node; the metrics catalogue, a dashboard and alert rules with runbooks; the installation guide | extended |
| FRG | the Buk commands on 1.0-rc12 (verification record with previous version and dependencies, scenarios with a clock and a principal per step, the test fixture built by installing the archive) | extended |
| WSP | a minimal Web UI generated from the model: sign-in, navigation, forms with validation, lists, detail pages, the inbox of tasks and approvals, the history of an object | new (minimal) |
| SDK | the TypeScript SDK of PH-1 as the client library of the Web UI | used |
| Buks | `leave` 2.0 on the kernel's approvals and ledger reads; the demonstration updated | extended |

Not in scope (moved to PH-4 by DEC-116): Studio (STU), the agent hub (AGT), the notary (NTY),
Bridge (BRG), the HA Server and the integration and identity edge of NOD, the Web Workspace
beyond the minimal Web UI, and the `finance` Buk. CTL, EXC and FED stay in PH-4 and PH-5.

## 3. Feature list

The generated list is UBS-PHF-3: 18 FR, 4 NR, 0 CR and 0 scenarios. 16 FR and the 4 NR came
from PH-2 by DEC-108 and DEC-114 and stay (the server-driven Web UI with forms, lists, details,
navigation and the timeline; the inbox FR-FLOW-054; install permissions FR-PKG-032 and
verified installs on production lines FR-PKG-062; session policies FR-IAM-101; restore drills
FR-OPS-023 and standard dashboards and alerts FR-OPS-043; NR-OPER-001, NR-OPER-004,
NR-OBS-002, NR-SEC-004); two are new by DEC-116: FR-OPS-014 (the production preset) and
FR-OPS-034 (the in-place upgrade of a single-node Server). Where a kept requirement is wider
than the minimal scope, its phase note says which part PH-3 builds and which part follows in
PH-4. Design coverage: the DSN items with **Phase** PH-3 (the renderer, the widget catalogue,
navigation, forms, lists, detail pages, the timeline, the inbox, the metrics catalogue and
restore drills) and the PH-1 and PH-2 design items the kept requirements name.

PH-3 has no scenario of its own: its acceptance re-runs the leave scenarios SCN-601 … SCN-608
of PH-2 (UBS-REQ-04-07) through the browser on the production deployment. The kernel
expressiveness of steps 1 and 2 changes clauses that satisfy PH-2 requirements already in the
catalogue; the plan of step 1 names them per finding. The requirements of the `leave` Buk 2.0
beyond FR-LEAVE-011 … FR-LEAVE-052 (who may do what under the policy set) are written in the
plan of step 4.

## 4. Dependencies

| Dependency | Kind | Needed by |
|---|---|---|
| the exit criteria of PH-2 after DEC-108 (EXIT-2-02, EXIT-2-15, EXIT-2-20, EXIT-2-21), met and accepted (DEC-115) | prior exit | start |
| the owner's signed tags `bpa-v1.0.0-rc9`, `-rc10` and `-rc11` | internal | step 1, before 1.0-rc12 is released |
| a design decision on objects whose timeline is empty (finding CL-1 of PH-2 step 23d) — decided by DEC-117 item 3 (STD-OBJ-013) | internal | step 1 |
| a host for the production deployment: one Linux machine or virtual machine, PostgreSQL 16, a DNS name and a TLS certificate | external | step 6 |
| people who use the leave system for the acceptance (the owner and at least two more persons, so that requester, approver and HR approver are different people) | external | step 8 |

No accounting reviewer, CPA, model provider, time-stamping authority, HA reference
environment, usability participant, accessibility auditor or penetration-test vendor is needed
for PH-3; these dependencies move to PH-4 with their steps (DEC-116).

## 5. Out of scope for this phase

Moved to PH-4 by DEC-116:

- The `finance` Buk, its scenarios SCN-501…512, the migration of the sample company and the
  comparison with the owner's Java system (DEC-026). The finance requirements stay frozen at
  version 1.0 (DEC-029).
- Migration and Bridge: imports, mappings, reconciliation, bank file formats, analytics export.
- High availability and disaster recovery: replication, failover, split-brain protection,
  rolling upgrades, the VAE hierarchy, tenant lifecycle and portability.
- The integration and identity edge beyond local sign-in: the REST facade as a product
  surface, webhooks, connectors, API credentials, OIDC, SAML, SCIM, step-up, KMS adapters.
- Protection: relationship authorization, masking, encrypted fields and crypto-shredding,
  access logging; the privacy scenario SCN-016.
- Notifications, files and search; saved queries, aggregation and reports.
- The Web Workspace beyond the minimal Web UI: Smart Grid, the office surfaces, dashboards,
  review screens, as-of browsing and comparison, the external portal, theming, localisation;
  Studio; the Forge language server, editor extension, debugger and documentation tools.
- The CPA audit drill, anchoring, evidence packs, the open verifier, legal holds, retention
  and WORM; governed AI agents and `ask.model`; L3 WASM components.
- The external verification (penetration test, accessibility audit, usability study) and the
  benchmarks at scale.
- The step-7 trims of PH-2 that the new scope does not need: dialogues (STD-ISA-101),
  replayed deliveries (STD-TXN-052), the base ontology as a Buk, OpenAPI export, required
  configuration, genesis upgrades and deprecation notices of Buks (STD-PKG-024, -032, -041).

Unchanged: SQLite, Box, desktop and mobile apps, offline sync, multi-tenant Cells, the Control
Plane, the public Exchange, certification and workers (PH-4, DEC-024); federation, the browser
kernel and the contract-only capabilities (PH-5, DEC-022); the fund-operations and
contract-management packages (deferred, DEC-022).

## 6. Deliverables

| Deliverable | Form |
|---|---|
| BPA 1.0-rc12 and BPA 1.0 | signed tags `bpa-v1.0.0-rc12` and `bpa-v1.0.0` with conformance packages |
| Kernel, Server and Forge | the workspace crates on `main` with the modules of steps 2 and 3; the Server with the `production` preset |
| Web UI | a browser application served by the Server, generated from the model, with no code specific to a Buk |
| `leave` Buk 2.0 | signed, verified Buk archive with shipped scenarios; the demonstration script updated |
| Production deployment kit | installation guide, configuration of the `production` preset, backup and restore procedure, upgrade command, metrics catalogue, dashboard and alert rules with runbooks |
| Evidence | step reports `verify/reports/ph3-*/`, signed runner reports of both backends, the browser scenario report, the security report, the restore-drill and upgrade reports, traceability and regression reports |

## 7. Verification plan

### 7.1 Methods used and why

| Method | Why in PH-3 |
|---|---|
| CONF | the kernel changes are clauses of 1.0-rc12; BPA 1.0 final needs 100% of the vectors in its scope on PostgreSQL |
| SEC | the phase replaces the unrestricted `dev` preset by grants computed from the policy set |
| SCN | the phase goal is that people use the leave system: the scenarios run through a browser (Playwright) on the production deployment |
| FAULT | backup with a restore drill and an upgrade with a failing step |
| INSP | release coverage, the `leave` Buk without workarounds, purity of the kernel and of the Web UI, the metrics catalogue and runbooks, traceability |

### 7.2 Suites and verification ranges

| Scope | Suite | VER range |
|---|---|---|
| standard vectors of the claimed clauses of 1.0-rc12 and of BPA 1.0 on both backends | SUITE-DVM-CONF | VER-CONF-0001…6999, VER-CONF-8405, VER-CONF-8440 |
| coverage of 1.0-rc12 and the release of BPA 1.0 | SUITE-BPA-COVERAGE | VER-INSP-9010, VER-INSP-9011 |
| security by policy: grants, the production preset, the protected-line check | SUITE-NOD-AUTH | VER-SEC-2950 |
| the `leave` Buk 2.0 without workarounds, the leave scenarios and the demonstration | SUITE-PH3-LEAVE | VER-SCN-3500 |
| the leave scenarios through the browser on the generated Web UI | SUITE-WSP-E2E | VER-SCN-3510 |
| the single-node production deployment: installation, restore drill, upgrade, monitoring | SUITE-NOD-OPS | VER-SCN-3520, VER-FAULT-2110, VER-INSP-2600 |
| acceptance on the production deployment | SUITE-PH3-LEAVE | VER-SCN-3530 |
| traceability and the PH-1 and PH-2 regression | SUITE-REGRESSION | VER-INSP-9502 |

VER numbering follows the allocation of the verification volume (UBS-VER-00 §3). The ranges
of the suites that moved to PH-4 (agents, anchoring and evidence packs, L3, CDC export, the
audit drill, HA, the edge, files, the penetration test, usability, migration, finance,
benchmarks) keep their numbers.

### 7.3 Environments and datasets

| Use | Environment |
|---|---|
| conformance, kernel suites, the `leave` Buk and the browser scenarios during development | CI and the development workstation, in memory and on PostgreSQL 16, single node; Playwright with Chromium |
| the production deployment, the restore drill, the upgrade and the acceptance | one Server with PostgreSQL 16 in the `production` preset on the host of §4 |

Datasets: the conformance fixture models and the leave sample organisation Harbor Lane Studio
with its expected results (`buks/leave/sample/`, UBS-VER-03). No reference environment is
rented for PH-3.

### 7.4 Pass thresholds

| Check | Threshold |
|---|---|
| claimed vectors of 1.0-rc12 | 100% pass in memory and on PostgreSQL with identical outcomes; 0 regressions against 1.0-rc11 |
| BPA 1.0 final | 100% of the vectors in its scope pass on PostgreSQL |
| security by policy | 0 requests succeed beyond the grants of the policy set; an unverified Buk and an upgrade whose record does not name the installed version are refused on a protected line |
| `leave` Buk 2.0 | no approval logic in its ports, no balance objects beside the ledger, lists read through the lens; 100% of SCN-601 … SCN-608 pass; every balance of the sample year equals the expected result on both backends |
| purity | 0 lines of leave-specific code in `crates/` and in the Web UI |
| browser scenarios | 100% of SCN-601 … SCN-608 pass through the browser, driven by Playwright, on the production deployment |
| production deployment | installation by the guide in at most 30 minutes; the restore drill gives head roots equal to the recorded ones; after the in-place upgrade the head roots verify and the leave scenarios pass; every shipped alert links to a runbook |
| traceability | 0 PH-3 Must requirements without passing verification items; all PH-1 and PH-2 suites pass |

### 7.5 Acceptance

The product owner accepts PH-3 on the evidence of step 8: people use the leave system in the
browser on the production deployment through SCN-601 … SCN-608, each person signed in as a
different principal; the full-year demonstration of 2027 runs on the production deployment
and equals the expected results; the traceability report and the regression of PH-1 and PH-2
are complete. Because the `production` preset has no test clock, the demonstration and the
scenarios that need dates (grant, escalation, year-end close) run on a deployment whose data
carry the dates of the sample year; the plan of step 8 states how. Records are DEC entries
with evidence hashes.

### 7.6 Regression policy

All PH-1 and PH-2 suites and scenarios re-run on the PH-3 release candidate of step 8; the
`leave` Buk 1.0 and 1.1 of PH-2 stay installable on the PH-3 kernel, and the upgrade from 1.1
to 2.0 is part of the demonstration. A later kernel change must pass the leave scenarios
before release.

## 8. Metrics

| Metric | Name | Target |
|---|---|---|
| MET-BIZ-007 | workarounds for kernel gaps in the `leave` Buk 2.0 (approval logic in ports, balance objects beside the ledger, unshipped scenarios) | 0 |
| MET-QUAL-024 | leave scenarios passing through the browser on the production deployment | 100% |
| MET-SEC-021 | requests that succeed beyond the grants of the policy set in the security test | 0 |
| MET-OPS-022 | VAE head roots after the restore drill and after the in-place upgrade equal to the recorded ones | 100% |
| MET-OPS-023 | installation of the single-node production deployment by the guide (NR-OPER-001) | ≤ 30 min |
| MET-BIZ-010 | CPA audit-drill findings on evidence sufficiency or verifiability — deferred to PH-5 (DEC-137; to PH-4 by DEC-116) | 0 open |
| MET-BIZ-011 | auditor request to verified pack — deferred to PH-5 (DEC-137; to PH-4 by DEC-116) | ≤ 1 business day |
| MET-BIZ-012 | comparison-protocol records captured for the finance work items (DEC-026) — deferred to PH-5 (DEC-137; to PH-4 by DEC-116) | 100% |
| MET-AI-001 | agent change sets accepted after review — deferred to PH-5 (DEC-137; to PH-4 by DEC-116) | ≥ 80% |
| MET-AI-002 | merged agent change sets revertible as a unit — deferred to PH-5 (DEC-137; to PH-4 by DEC-116) | 100% |
| MET-AI-003 | kill switch latency p99 (NR-PERF-019) — deferred to PH-5 (DEC-137; to PH-4 by DEC-116) | ≤ 2 s |
| MET-AI-004 | successful injections with side effects — deferred to PH-5 (DEC-137; to PH-4 by DEC-116) | 0 |
| MET-SEC-030 | L3 escape cases blocked — deferred to PH-5 (DEC-137; to PH-4 by DEC-116) | 100% |
| MET-USE-010 | median review time for ≤ 50-item change sets (NR-USE-003) — deferred to PH-5 (DEC-137; to PH-4 by DEC-116) | ≤ 3 min |

PH-3 also uses metrics defined in UBS-PH-2 §8 with their targets: MET-BIZ-005 (leave-specific
kernel code, 0 lines), MET-BIZ-006 (leave balances differing from the expected results, 0),
MET-QUAL-022 (claimed vectors of the latest release candidate passing on both backends, 100%)
and MET-QUAL-020 (BPA 1.0 vectors passing on PostgreSQL, 100%).

## 9. Exit criteria

Status after DEC-116: EXIT-3-13 and EXIT-3-16 … EXIT-3-22 are the exit criteria of PH-3. A
deferred criterion keeps its ID and is due in PH-4; a withdrawn criterion is not reused.
EXIT-3-17 takes over EXIT-2-01, which DEC-108 deferred to PH-3; the other exit criteria of
PH-2 that DEC-108 deferred to PH-3 (EXIT-2-05 … EXIT-2-11, EXIT-2-14) are deferred to PH-4,
each with its reason in UBS-PH-2 §9.

**Phase note:** DEC-137 (2026-12-26) — PH-4 is re-baselined as a small phase. The exit criteria,
metrics and risks of this plan that DEC-116 deferred to PH-4 are deferred to PH-5 with their
IDs, and so is the scope this plan describes as moved to PH-4 (§2, §4, §5, §7.2, §11): PH-4
builds only what UBS-PH-4 §11 names — the erratum BPA 1.0.1, the remainder of this phase
(DEC-129, DEC-134, DEC-135, DEC-136, FR-PKG-073), the `rooms` Buk beside `leave` and its
acceptance. The exit criteria of this phase are unchanged. The acceptance of step 8 runs on
the build `75c814d` (DEC-137 item 6).

**Phase note:** DEC-131 (2026-12-24) — the `production` preset has no test clock, so the full-year
demonstration of EXIT-3-22 and SCN-607 (annual grant and year-end carry-over) run on an acceptance
instance on the same production host: the same Server binary and the same PostgreSQL server, a
separate database, the `dev` preset for its test clock. The other seven scenarios run on the
production instance in real time (SCN-605 waits two real business days; SCN-608 upgrades the
production instance from `leave` 1.1 to 2.0 during the acceptance).

| Exit | Criterion | Evidence |
|---|---|---|
| EXIT-3-01 | **Withdrawn** (DEC-023): no design-partner pilot; replaced by EXIT-3-14 | — |
| EXIT-3-02 | **Deferred to PH-5** (DEC-137; to PH-4 by DEC-116): MET-AI-001 and MET-AI-002 met in the demonstration operation with `recon-bot` and `ap-coder` (SCN-301, SCN-512) | AI governance report |
| EXIT-3-03 | **Deferred to PH-5** (DEC-137; to PH-4 by DEC-116): AGT security suites pass: 0 leaks, 0 successful injections, kill switch within bound | security report |
| EXIT-3-04 | **Deferred to PH-5** (DEC-137; to PH-4 by DEC-116): Anchoring active on the demonstration Server with receipts verifiable by the open verifier; tamper corpus 100% detected | NTY reports |
| EXIT-3-05 | **Deferred to PH-5** (DEC-137; to PH-4 by DEC-116): Auditor requests of the drill answered within 1 business day with verified packs (MET-BIZ-011) | drill report |
| EXIT-3-06 | **Withdrawn** (DEC-024): device sync moves to PH-4 (EXIT-4-12) | — |
| EXIT-3-07 | **Deferred to PH-5** (DEC-137; to PH-4 by DEC-116): L3 escape suite 100% blocked; cross-architecture determinism 100% | security and replay reports |
| EXIT-3-08 | **Withdrawn** (DEC-024): desktop and mobile apps move to PH-4 (EXIT-4-13) | — |
| EXIT-3-09 | **Withdrawn** (DEC-024): BPA 1.1 Sync profile moves to PH-4 (EXIT-4-14) | — |
| EXIT-3-10 | **Deferred to PH-5** (DEC-137; to PH-4 by DEC-116): Crypto-shredding with proofs, legal holds, retention and WORM pass their scenarios (SCN-016 re-run, SCN-511 A2) | scenario report |
| EXIT-3-11 | **Deferred to PH-5** (DEC-137; to PH-4 by DEC-116): NR-USE-003, NR-USE-005 and NR-ACC-004 met | study and audit reports |
| EXIT-3-12 | **Deferred to PH-5** (DEC-137; to PH-4 by DEC-116): Open verifier released and independently reviewed by an external party | release, review report |
| EXIT-3-13 | Traceability shows every PH-3 Must requirement covered by passing verification items; all earlier suites pass (the PH-1 and PH-2 regression) | traceability and regression reports |
| EXIT-3-14 | **Deferred to PH-5** (DEC-137; to PH-4 by DEC-116): The external CPA signs the audit-drill report with all criteria of the drill met (MET-BIZ-010) | signed drill report, evidence bundle |
| EXIT-3-15 | **Deferred to PH-5** (DEC-137; to PH-4 by DEC-116): The comparison data set is complete under the DEC-026 protocol (MET-BIZ-012), and a comparison report is published to the owner | comparison data set and report |
| EXIT-3-16 | BPA 1.0-rc12 is released with every clause finding that DEC-109 and DEC-112 targeted to the next release candidate, DM-1 and the decision on CL-1 in its clauses or dispositioned by a decision; every vector the kernel claims of it passes in memory and on PostgreSQL with identical outcomes (MET-QUAL-022) | release manifest and coverage, disposition table, signed runner reports of both backends |
| EXIT-3-17 | BPA 1.0 is released; 100% of the vectors in its scope pass on PostgreSQL (DEC-024, MET-QUAL-020). It takes over EXIT-2-01 | release manifest, signed runner reports. Part 7d (DEC-129 item 5): `standard/release/1.0/` (1.0-rc13 released: 255 clauses, 2,626 vectors, MUST coverage 217 of 217), runner reports of both backends in `verify/reports/ph3-7d/runs/` (2,626 of the 2,626 vectors in scope pass, 0 fail, identical per vector; the 7 of STD-CLS-023 run since DEC-130). **Met** for the vectors; the owner's signed tag `bpa-v1.0.0` completes the release |
| EXIT-3-18 | Security by policy: the Server computes the grants of every principal and of the package operations from the policy set (FR-PKG-032); in the `production` preset a principal without grants is allowed nothing and no test clock exists (FR-OPS-014); a protected line refuses an unverified Buk and an upgrade whose verification record does not name the installed version and the dependencies (FR-PKG-062, STD-PKG-051, DM-1); 0 requests succeed beyond the policy set (MET-SEC-021) | security report |
| EXIT-3-19 | Kernel expressiveness: the `leave` Buk 2.0 uses the kernel's approvals with approvers derived from object data and reads its balances from the ledger, ships its scenarios, and its lists are read through the lens — the workarounds for LV-5 and LV-10 are removed (MET-BIZ-007); SCN-601 … SCN-608 pass and the balances of the sample year equal the expected results in memory and on PostgreSQL (MET-BIZ-006); 0 lines of leave-specific kernel code (MET-BIZ-005) | Buk verification record, scenario report with the balance comparison, inspection record |
| EXIT-3-20 | The Web UI generated from the model — sign-in, forms, lists, details, the inbox of tasks and approvals, the history of an object — passes SCN-601 … SCN-608 through a browser (MET-QUAL-024), with 0 lines of code specific to the `leave` Buk | browser scenario report (Playwright), code scan |
| EXIT-3-21 | The single-node production deployment (one Server and PostgreSQL in the `production` preset, TLS) is installed by the guide within NR-OPER-001; a backup is restored in a drill with head roots equal to the recorded ones (FR-OPS-023, MET-OPS-022); the Server is upgraded in place with the data and the Buk intact (FR-OPS-034); the metrics catalogue, the dashboard and the alert rules with runbooks exist (NR-OBS-002, FR-OPS-043, NR-OPER-004) | operations report with the restore-drill and upgrade records |
| EXIT-3-22 | Acceptance on the production deployment: people use the leave system in the browser through SCN-601 … SCN-608, each signed in as a different principal, and the full-year demonstration of the sample organisation equals the expected results there | acceptance record, demonstration report |

## 10. Risks and mitigations

| Risk | Description | L | I | Mitigation | Early warning | Owner |
|---|---|---|---|---|---|---|
| RSK-030 | **Deferred to PH-5** (DEC-137; to PH-4 by DEC-116), with the audit drill: The CPA finds evidence gaps that need design changes late in the phase | M | M | walk-through of the request list and a trial pack at month 3; request list agreed at engagement | open drill comments at the trial pack | audit-drill lead |
| RSK-031 | **Deferred to PH-5** (DEC-137; to PH-4 by DEC-116), with the agents: Model provider terms or availability change (ASM-004) | M | M | provider-neutral gateway; self-hosted fallback route evaluated | provider notice | AGT lead |
| RSK-032 | **Deferred to PH-5** (DEC-137; to PH-4 by DEC-116), with the agents: Prompt injection through bills, statements or e-mails triggers side effects | M | H | data marking, scope limits, human confirmation for high-risk actions, injection corpus in CI | any corpus failure | security lead |
| RSK-033 | **Withdrawn** (DEC-024): mobile embedding moves to PH-4 | — | — | — | — | — |
| RSK-034 | **Withdrawn** (DEC-024): offline conflicts move to PH-4 | — | — | — | — | — |
| RSK-035 | **Deferred to PH-5** (DEC-137; to PH-4 by DEC-116), with anchoring: TSA acceptance by auditors uncertain (ASM-005) | L | M | two TSAs; consultation with the CPA during the drill | CPA feedback | compliance lead |
| RSK-036 | The clause changes of 1.0-rc12 (approvers from data, ledger reads, workflow and schedule expressiveness, lenses on every read) are larger than one release candidate and delay everything after step 1 | M | H | the plan of step 1 splits rc12 by clause area as rc8 was split; a finding the `leave` Buk 2.0 does not need may be dispositioned to a later release by decision | a clause area without vectors two parts after its start | product owner |
| RSK-037 | **Closed (DEC-117):** BPA 1.0-rc12 makes the clauses whose requirements are all in PH-4 optional parts outside BPA 1.0 (STD-CONF-006; 19 clauses in 12 parts). Was: The scope of BPA 1.0 final is unclear: 1.0-rc11 holds clauses whose only requirements are now in PH-4 (masking, relationship authorization, crypto-shredding, dialogues, replayed deliveries, STD-PKG-024, -032, -041) | H | M | the plan of step 1 proposes the scope rule of 1.0: such clauses leave the 1.0 scope for a later minor release, or stay as profiles the kernel does not claim; decided before rc12 is released | no scope decision when rc12 opens | product owner |
| RSK-038 | The generated Web UI grows into the full Workspace (theming, Smart Grid, review screens) | M | M | the feature list is closed (§3); a need of the leave scenarios that the generated UI cannot meet is raised as a finding, not built ad hoc | UI work items that no leave scenario needs | product owner |
| RSK-039 | Scenarios with dates (grant, escalation, year-end close) cannot be shown on a production preset without a test clock | M | M | shipped scenarios run on an isolated sandbox with their own clock (LV-1); the acceptance plan of step 8 states how the sample year is loaded on the production deployment | step 6 without a way to run the demonstration | product owner |

RSK-029 of UBS-PH-2 (the work deferred to PH-3 makes PH-3 too large for one phase) is closed
by DEC-116.

## 11. Reference duration and team assumption

Non-normative. The earlier figures (6–9 months, a team of 13–15 with AI engineers, a notary
engineer and an audit-drill lead) described the scope before DEC-116 and move with it to PH-4.
The re-baselined phase is eight steps at the pace of the PH-2 steps; no calendar duration is
planned.

**Execution:** as in PH-1 and PH-2 (DEC-085), the phase is executed by the product owner with
AI sessions, one pull request per step part, merged by the owner. Standard before code
(AR-033): steps 2 to 5 build only what 1.0-rc12 defines. Each step starts with its plan,
confirmed by the owner and recorded as a decision; status is tracked in
`docs/reports/ph3-plan-zh.md`. Steps:

| Step | Content | Exits |
|---|---|---|
| 1 | **BPA 1.0-rc12**, opened on 1.0-rc11 (DEC-109 item 9), with every clause finding that DEC-109 and DEC-112 targeted to the next release candidate, and DM-1. Lenses and classes: LN-1 with PK-7 and FG-8 (class declarations are VAE-wide), LN-2, the clause of LN-3 with DM-5 (lenses on `query`, `history` and the other reads), LN-4, LN-5, LN-6, LN-7, LN-9, LN-10, LV-9, DM-9. Packages: LV-1 (shipped scenarios run on an isolated sandbox with their own clock, a principal per step and references between steps), DM-1 (the verification record names the previous version and the dependencies), PK-2, PK-9, the clause text of PK-11 (what a clean VAE contains), FG-4, LV-13 with DM-2 and DM-3 (schedules as a Buk item, parameters over the slot, `close_period` callable from logic or a schedule), SV-6 (the protocol binding of the package operations), the open points of 7a (logic of an earlier version after a revert, ledger opening entries as seed data). Logic, approvals and work: LV-5 (approvers derived from object data, reassignment of a pending change, `ctx.principal` in guards), LV-10 (logic reads a ledger balance), LV-6, LV-7, LV-8 (workflow target as an expression, starting a workflow from logic, calls within an asset, typed parameters and `date(text)`), LV-4 with DM-8, LV-11 with DM-6, LV-14, LV-15, DM-4. Addressing and context: LV-2 (authority-relative URIs), the context member naming the port of a write (LV-12). Durable work and ABI: K11-1, K11-3, K11-5 (a business time zone), K11-7, K11-8, K11-9, K11-12. CL-1 (an upgrade that was reverted cannot be staged again) needs a design decision on objects whose timeline is empty before its clause is written. The protocol binding of `needs_input` follows dialogues to PH-4. The plan of the step proposes the scope rule of BPA 1.0 (RSK-037). **Done 2026-12-22 (DEC-117):** 255 clauses, 80 schemas, 2,555 vectors, 217 of 217 MUST clauses covered; CL-1 decided (STD-OBJ-013); the scope rule of BPA 1.0 decided (optional parts, STD-CONF-006); release notes `standard/release/1.0-rc12/notes.md`; the owner signs `bpa-v1.0.0-rc12` on the merge | EXIT-3-16 (release) |
| 2 | **Kernel expressiveness:** the kernel and Forge on 1.0-rc12 — the LV items of step 1, lenses on `query`, `history` and the other reads (LN-3, DEC-109), CL-1 as decided and CL-2 (the events-suite case `crash_recovery` in a debug build). The findings of PH-2 steps 7 and 22 with the target PH-3 (LN-8, PK-3, PK-4, PK-6, PK-8, PK-10, FG-2 with LV-3 and FG-7, FG-5, FG-6, FG-9, FG-10, FG-11, K11-2, K11-4, K11-10, K11-11, SV-8) are dispositioned in the plan of the step: built where the scope of DEC-116 needs them, otherwise re-targeted to PH-4. **Kernel part done 2026-12-23 (DEC-118):** parts 2a–2c merged; the kernel claims 1.0-rc12; `forge conform` over all vectors gives 2,547 pass, 205 not applicable (optional parts), 1 fail (VER-CONF-6578, STD-PKG-051, step 3), identical in memory and on PostgreSQL; 300 workspace tests pass on both backends; the leave demonstration passes 55 of 55; the dispositions of the remaining findings go to the owner | EXIT-3-16 (claim), EXIT-3-19 (kernel) |
| 3 | **Security by policy:** grants computed from the policy set for every principal and for the package operations (PK-12, DM-7, LV-12; FR-PKG-032 returns); the protected-line check of verified Buks (PK-5, STD-PKG-051, FR-PKG-062) with the verification record naming the previous version and the dependencies (DM-1); the `dev` preset is no longer the only way to run a Server. Done 2026-12-23 (DEC-119) except PK-3, the one-transaction upgrade merge, which goes to step 6 with the other leftovers listed in PH3-3 of the progress log: setting `authz.policy_access`, named permissions as Cedar actions, the origin keys in the decision context, Buk policies effective at the install merge; STD-PKG-051 claimed (`PKG.NOT_VERIFIED`, VER-CONF-6578); access mode `policy` by default on the `server` preset with the bootstrap policy `administrators`; the leave demonstration under policy grants, 73 of 73 checks with 16 refusals; `forge conform` 2,548 pass, 205 not applicable, 0 fail and 300 workspace tests on both backends | EXIT-3-18 |
| 4 | **The `leave` Buk 2.0** on the kernel's approvals and ledger reads: the workarounds for LV-5 and LV-10 removed, the scenarios shipped with the Buk, lists read through the lens; its policies; the upgrade from 1.1; the demonstration updated. Planned by DEC-120 with FG-2, LV-3, FG-7, K11-4, K11-10, K11-11. **Done 2026-12-23:** parts 4a (installed fixture of `forge test`, trial installation in `forge check`, K11-4, -10, -11), 4b (`buks/leave/v2.0/`: kernel approvals with approvers from object data and reassignment, balances by `read.balance`, five shipped scenarios, lists through the lens, the upgrade from 1.1 during the demonstration year) and 4c (tests of the generic kernel changes K-1…K-4); 311 workspace tests on both backends; the demonstration passes 92 of 92 checks with requests 45 of 45, ledger 90 of 90 and balances 24 of 24 equal to the expected results in memory and on PostgreSQL; 0 lines of leave-specific kernel code; findings LV-16…LV-23 with the owner (`docs/reports/ph3-step4-report-zh.md`) | EXIT-3-19 |
| 5 | **A minimal generated Web UI:** sign-in; forms, lists and details generated from the model; the inbox of "my tasks and approvals" (FR-FLOW-054 returns); the history of an object. No Smart Grid, no Studio, no dashboards. Planned by DEC-122 (parts 5a–5c, `clients/web/`); **Done 2026-12-23:** parts 5a (Server routes IF-NOD-071…078), 5b (web client `clients/web/`) and 5c (DEC-123: the 5b findings fixed generically, IF-NOD-079; VER-SCN-3510 passes SCN-601…608 through the browser, 82 checks with 0 failed in memory and on PostgreSQL; 0 lines of leave-specific code in the Web UI); 328 workspace tests and the demonstration (92 of 92) on both backends; report `docs/reports/ph3-step5-report-zh.md` | EXIT-3-20 |
| 6 | **Single-node production deployment:** one Server plus PostgreSQL; the `production` preset (no test clock, real authentication, TLS); backup and restore with a drill; the in-place Server upgrade; the installation guide; basic monitoring (metrics catalogue, dashboard, alert rules with runbooks). No HA or DR (PH-4). Planned by DEC-124 (parts 6a–6c with the leftovers of steps 2, 3 and 5). **Parts 6a–6c done 2026-12-23:** the `production` preset with TLS 1.3, the installation guide, the restore drill, the in-place upgrade, monitoring with runbooks, and the leftovers; VER-SCN-3520, VER-FAULT-2110 and VER-INSP-2600 pass on a simulated fresh host (65 of 65 checks); 371 workspace tests, the demonstration and the browser scenarios on both backends; report `docs/reports/ph3-step6-report-zh.md`; the owner's decisions are DEC-125; **part 6d done 2026-12-23**, step 6 done on the simulated host (66 of 66 checks with the browser suite, 372 workspace tests on both backends); the real host follows in step 8 | EXIT-3-21 |
| 7 | **BPA 1.0 final:** the release of BPA 1.0 with the errata of steps 2 to 6; 100% of the vectors in its scope pass on PostgreSQL (the former EXIT-2-01). Planned by DEC-126 (7a rc13, 7b claim, 7c benchmark, 7d final) and DEC-127 (7e, the cost of policy decisions in queries); 7a and 7c done 2026-12-23, 7b done 2026-12-24 (the kernel claims 1.0-rc13, 0 failures on both backends; DEC-128), 7e done 2026-12-24 (MET-PERF-016 and MET-PERF-017 met under policy access; DEC-129), 7d done 2026-12-24 (`standard/release/1.0/` is 1.0-rc13 released; the kernel claims BPA 1.0 and passes 2,626 of 2,626 vectors in scope on both backends, DEC-130). **Done 2026-12-24**; the owner signs `bpa-v1.0.0` | EXIT-3-17 |
| 8 | **PH-3 acceptance** (planned by DEC-131: 8a acceptance kit, 8b the real host, 8c people, 8d the full-year demonstration, 8e close): people use the leave system in the browser through SCN-601 … SCN-608 on the production deployment; the full-year demonstration on the production deployment; traceability; the PH-1 and PH-2 regression; the acceptance decision | EXIT-3-13, EXIT-3-22, all |

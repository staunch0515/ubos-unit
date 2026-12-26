---
id: UBS-PH-00
title: Phase Plan — Index and Common Rules
status: draft
phase: ALL
depends_on: [UBS-REQ-00, UBS-ARC-00, UBS-SYS-00]
---

# Phase Plan — Index and Common Rules

This volume turns the requirements (UBS-REQ-*), the standard (UBS-STD-*) and the system
designs (UBS-SYS-*) into six phases. Each phase has one purpose, a closed scope, a
verification plan and binary exit criteria. A phase is finished only when every exit
criterion has recorded evidence.

Document IDs: this index is `UBS-PH-00`; the plan of phase N is `UBS-PH-N`; its generated
feature list is `UBS-PHF-N`.

## 1. The six phases

| Phase | Name | Purpose (one sentence) | Business goal (UBS-REQ-01 §7) | Reference duration |
|---|---|---|---|---|
| PH-0 | Foundations and de-risking | Prove the riskiest technical choices and fix the standard's core before building the product. | — (enables G1) | 3 months |
| PH-1 | Kernel and single-node server | Build the reference kernel and a single-node server that pass the standard's core profiles; gates PH-1a (engine core) and PH-1b (governance and services). | G1 prove the mechanism | 9 months (1a: 5, 1b: 4) |
| PH-2 | Governance kernel and a first small business package (leave requests) | Complete the governance kernel on PostgreSQL under BPA 1.0 release candidates and validate it end to end with a very small leave-request Buk built without kernel changes (re-planned by DEC-108; it was the Basic Finance Buk and the production server). | G2 prove an application (first evidence) | 9 months before DEC-108 |
| PH-3 | Usable small packages: policy security, kernel expressiveness, a generated Web UI and single-node production | Make small business packages such as the `leave` Buk usable by people: grants from policies, approvals and ledger reads in the kernel, a minimal generated Web UI and a single-node production deployment; release BPA 1.0 (re-baselined by DEC-116; it was the CPA audit drill, evidence and governed AI, with the scope received from PH-2 by DEC-108). | G2 for small packages | eight steps (UBS-PH-3 §11) |
| PH-4 | A second small package and the PH-3 remainder | Show that UBOS is not made for one package: release the erratum BPA 1.0.1, close what PH-3 left, and put a second small Buk, `rooms` (meeting-room booking), into use beside `leave` on one production Server, with no code for it in the kernel, the node or the Web client (re-baselined by DEC-137; it was devices, platform scale and ecosystem, with the scope received from PH-3 by DEC-116). | G2 for small packages (second evidence) | six steps (UBS-PH-4 §11) |
| PH-5 | Federation and the open network (not scheduled) | Receives by DEC-137 everything PH-4 no longer builds — the Basic Finance Buk, migration, HA and DR, the edge, the full Workspace and Studio, the CPA audit drill, governed agents and L3; SQLite, Box, desktop and mobile apps with sync; multi-tenant Cells, Control Plane, Exchange, certification, workers. Connect organisations: federation registry, cross-node VAE trees, shared BPUs, browser kernel; add the contract-only capabilities. | G2 (finance), G3, G4, G5 prove the platform; G6 prove federation | 9–12 months before DEC-137 |

Durations are reference values for a core team of 8–12 engineers in PH-0 to PH-2, growing
per the team assumption stated in each plan. They are non-normative; exit criteria are
normative.

The product is built for demonstration and for comparison with the owner's Java system, not
for sale (DEC-023). PH-0…PH-4 are scheduled (PH-4 by DEC-137); PH-5 is specified but not
scheduled until the owner decides. The first business package was planned to be Basic Finance (DEC-022); it is the `leave` Buk (DEC-108), the second is the `rooms` Buk (DEC-137), and Basic Finance follows in PH-5 (DEC-116, DEC-137);
fund operations and contract management are deferred with their IDs kept. PostgreSQL is the
only storage backend until SQLite is built (PH-5; DEC-024, DEC-137), and PH-2 is Web-only (DEC-025).

**Phase note (DEC-108, 2026-12-22):** PH-2 no longer builds the Basic Finance Buk, the HA
Server, the production edge or the clients. It validates the kernel with a small
leave-request Buk (`leave`); the comparison with the Java system starts with the finance Buk
in PH-3. Steps 8–20 of UBS-PH-2 §11 and the items that depend on them moved to PH-3. The
tables below describe the systems by phase after this decision.

**Phase note (DEC-116, 2026-12-22):** PH-3 is re-baselined around usable small packages: the
owner wants a short path to something usable. PH-3 keeps 18 FR and 4 NR and re-runs the leave
scenarios through a browser on a production deployment; 279 FR, 58 NR, 32 CR, 234 DSN, 26
scenarios and 23 verification items moved from PH-3 to PH-4, among them everything PH-3 had
received from PH-2 except the minimal Web UI, policy security and the single-node operations.
PH-4 stays unscheduled and is re-baselined by a decision before it starts. The comparison
with the Java system starts with the finance Buk in PH-4. The PH-3 and PH-4 columns of the
table below show the systems after this decision.

**Phase note (DEC-137, 2026-12-26):** PH-4 is re-baselined as a small phase, as PH-3 was: the
erratum BPA 1.0.1, the PH-3 remainder, a second small Buk `rooms` (meeting-room booking)
beside `leave` on one production Server, and an acceptance on the real host. PH-4 keeps
FR-PKG-073 and gains FR-FLOW-047, 11 FR-ROOMS items and the scenarios SCN-701 … SCN-707; 347
FR, 71 NR, 42 CR, 310 DSN, 32 scenarios and 39 verification items moved from PH-4 to PH-5 —
what PH-4 had received by DEC-116 and what it held before. PH-5 stays unscheduled and is
re-baselined by a decision before it starts; the comparison with the Java system starts with
the finance Buk there. Where a phase note of DEC-108 or DEC-116 above says PH-4, the item is
now in PH-5. The PH-4 and PH-5 columns of the table below show the systems after this
decision.

## 2. Systems by phase

Depth: **P** prototype, **N** new, **E** extended, **H** hardened, **—** not in scope.

| System | PH-0 | PH-1a | PH-1b | PH-2 | PH-3 | PH-4 | PH-5 |
|---|---|---|---|---|---|---|---|
| BPA standard | N | E | E | E (1.0 release candidates) | H (1.0-rc12, 1.0) | H (erratum 1.0.1) | E (Sync, certification, federation) |
| DVM kernel | P | N (PostgreSQL) | E | E | E (expressiveness, grants from policies) | H (1.0.1, the PH-3 remainder) | E (SQLite; protection, L3; browser) |
| NOD node | P | N (in-process host, host services) | N (Server single) | E (kernel routes, Buk lifecycle) | H (single-node production, sessions) | H (genesis upgrade, two Buks on one Server) | E (HA, REST, SSO, bank files, evidence, retention; Box, sync, Cell, worker; QUIC, federation hooks) |
| FRG forge | P (runner) | N | E | E (Buks, simulator) | E (1.0-rc12 Buk commands) | used (a second Buk) | E (LSP, WASM, publish) |
| SDK | — | — | N (Rust, TS) | — | — | — | E (Python), H |
| WSP workspace | — | — | P (engineering UI) | — | N (minimal generated Web UI) | H (a second Buk without code of its own) | E (Workspace, Smart Grid, Copilot, dashboards, apps, Books; local kernel, portal, contract office) |
| STU studio | — | — | — | — | — | — | N (lean, AI panel) |
| AGT agent hub | — | — | — | — | — | — | N, E |
| NTY notary | — | P (verifier library) | — | — | — | — | N |
| BRG bridge | — | — | — | — | — | — | N |
| CTL control plane | — | — | — | — | — | — | N, E |
| EXC exchange | — | — | — | — | — | — | N, E (mirrors) |
| FED federation | — | — | — | — | — | — | N |

## 3. Common rules for every phase

### 3.1 Entry
A phase starts when the previous phase's exit criteria are all met, or when the product
owner records a decision (DEC-*) that accepts named open criteria as carried over, each with
an owner and a due gate.

### 3.2 Scope control
The feature list (UBS-PHF-N) is generated from the requirement catalogue. A requirement
moves between phases only by changing its **Phase** field through a recorded decision.
Anything not in the list is out of scope for the phase.

### 3.3 Verification layers
Every phase uses the same layers; later phases add, never remove:
1. **Standard conformance** — BPA vectors through the FRG runner (CONF).
2. **Properties and models** — property tests (PROP), deterministic simulation (SIM),
   formal models (FORM).
3. **Faults** — injected crashes, partitions, storage faults (FAULT).
4. **Scenarios** — end-to-end reference scenarios (SCN) on real deployments.
5. **Non-functional** — benchmarks on reference environments (BENCH), security (SEC),
   usability (USE), inspections (INSP).
6. **Acceptance** — acceptance drills (PILOT), such as the CPA audit drill (PH-5 by DEC-137; it was PH-4 by DEC-116), where the phase goal requires it.

### 3.4 Pass thresholds that apply to every phase
- 100% of conformance vectors of the claimed profiles pass on every supported backend.
- 0 failures in property, simulation and formal-model suites (a failing seed is a blocker).
- 100% of Must requirements of the phase are covered by at least one passing verification
  item (traceability report from 60-verification).
- NR targets of the phase are met on the reference environment named in the NR.
- 0 open critical or high security findings (NR-SEC-001, from PH-5 by DEC-137; it was PH-4 by DEC-116 and PH-3 by DEC-108).
- All scenarios of the phase pass on the phase's reference deployment.

### 3.5 Acceptance and records
Exit is decided by the **Phase Acceptance Board**: product owner (chair), engineering lead,
quality lead, security lead and, from PH-5 (DEC-137; it was PH-4 by DEC-116, PH-3 by DEC-108 and PH-2 before), the accounting reviewer (DEC-023 replaces the
design-partner representative). Each exit
criterion is accepted with a link to its evidence (report, signed runner report, benchmark
report, study report or pilot acceptance). The board's decision is recorded as a DEC entry
naming the phase, the release tag and the evidence bundle hash.

### 3.6 Regression policy
From PH-1 onwards, every release candidate re-runs:
- all conformance vectors of all earlier phases;
- the scenario suites of all earlier phases;
- the NR benchmarks of earlier phases, with a regression budget of 10% (a larger regression
  blocks the release unless a decision accepts it).

### 3.7 Carry-over rule
A Should or Could requirement not finished in its phase MAY be carried over by decision. A
Must requirement MUST NOT be carried over; if it cannot be met, the phase does not exit, or
the requirement is re-phased by decision with its reason.

## 4. Conventions for metrics, exits and risks

| Item | Pattern | Rule |
|---|---|---|
| Exit criterion | `EXIT-<N>-<NN>` | binary; names its evidence; PH-1 items state gate 1a or 1b |
| Metric | `MET-<AREA>-<NNN>` | measured value with target; areas PERF, QUAL, SEC, OPS, USE, AI, BIZ, DEL |
| Risk | `RSK-<NNN>` | likelihood and impact (L/M/H), mitigation, early-warning trigger, owner role |

Metric and risk numbers are global across phases; a later phase may reuse an earlier metric
with a new target.

## 5. Files

| Folder | Plan | Feature list |
|---|---|---|
| `PH-0/` | UBS-PH-0 | UBS-PHF-0 |
| `PH-1/` | UBS-PH-1 | UBS-PHF-1 |
| `PH-2/` | UBS-PH-2 | UBS-PHF-2 |
| `PH-3/` | UBS-PH-3 | UBS-PHF-3 |
| `PH-4/` | UBS-PH-4 | UBS-PHF-4 |
| `PH-5/` | UBS-PH-5 | UBS-PHF-5 |

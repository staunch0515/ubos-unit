---
id: UBS-DEC-000
title: Decision Log
status: complete
phase: ALL
depends_on: [UBS-META-00, UBS-META-06]
---

# Decision Log

Decisions are never deleted. A replaced decision is marked
`Superseded by DEC-<NNN>`.

| ID | Title | Status |
|---|---|---|
| DEC-090 | PH-2 step 1b: money and periods in BPA 1.0-rc8 — period transitions (open ↔ closing by update, `close_period`/`reopen_period` for closed), close artefacts with a signed tag (STD-KIND-026), deterministic matching and match records (STD-KIND-027, -028), restatement on a correction branch with re-evaluation modes (STD-TIME-041, -042); VER-CONF-1528 superseded | Accepted |
| DEC-091 | PH-2 step 1c: approvals and rules in BPA 1.0-rc8 — deferred commits with `defer` (STD-TXN-060), decision tables with hit policies and an authoring check (STD-LGS-040, STD-ISA-053), approval requirements, separation of duties and approval evidence (STD-LGS-041…043), simulation of rule changes (STD-LGS-044) | Accepted |
| DEC-092 | PH-2 step 1d: workflows, sagas, quarantine, lenses and upstream changes in BPA 1.0-rc8 — workflow definitions, instances, events, timers, tasks and migration (STD-TXN-090…092), sagas (STD-TXN-080), quarantine (STD-CTX-031), computed change classification, lenses and their application and totality check (STD-CLS-050, -060…062), upstream change detection (STD-VER-082) | Accepted |
| DEC-093 | PH-2 step 1e: protection in BPA 1.0-rc8 — encrypted fields under subject keys and erasure (STD-OBJ-010, -011), authorization relations (STD-LGS-050), relation-based access rules (STD-LGS-051), field masking (STD-LGS-052) | Accepted |
| DEC-094 | PH-2 step 1f: integration and addressing in BPA 1.0-rc8 — connectors and `call.connector` (STD-ISA-090), compensation of pre-commit calls (STD-TXN-051), `emit.notify` (STD-ISA-071), short forms and VFS paths (STD-ADDR-003, -004), REST facade (STD-PROTO-021) | Accepted |
| DEC-095 | PH-2 step 1g: search and views in BPA 1.0-rc8 — `search.aggregate` (STD-ISA-081), `search.traverse` (STD-ISA-082), `search.text` (STD-ISA-083) with declared parameters, view resolution (STD-CLS-023) | Accepted |
| DEC-096 | PH-2 step 1h: release of BPA 1.0-rc8 — notes finalised, VER-INSP-9006, the owner's signed tag `bpa-v1.0.0-rc8`, freeze; the candidate part of EXIT-2-01 | Accepted |
| DEC-097 | PH-2 step 2: extended formal models — approvals and deferred commits (`approval.tla`, VER-FORM-0100) and sagas (`saga.tla`, VER-FORM-0101) checked with 0 violations; liveness in separate modules; findings A-1…A-8 and S-1…S-6 taken up by the clause and design changes of steps 4 and 6; EXIT-2-02 met | Accepted |
| DEC-098 | PH-2 step 3: money and periods in the kernel in parts 3a–3f — crate `ubos-ledger` (pure library, no finance vocabulary), FX and calendars (new DSN-DVM-447), posting groups, periods and restatement, matching, balance projections; the conformance test claims the 1.0-rc8 clauses as each part implements them; rates entered as data until the connectors of step 12 | Accepted |
| DEC-099 | Dispositions after PH-2 step 3a–3d: findings L-1…L-12 and design items D-1…D-5 go into the next release candidate (1.0-rc9) with the A-* and S-* findings of DEC-097; `FxRate` is a genesis class and the scenario documents no longer list it as a Buk class; the currency table is checked against ISO 4217 before step 9; development paused after 3a–3d | Accepted |
| DEC-100 | PH-2 step 3 complete: balance projections (3e), Server routes IF-NOD-025 and the principal-context fix R-2 (3f), all 1,747 claimed vectors pass on PostgreSQL; findings P-1…P-7 and R-1, R-3…R-6 go into 1.0-rc9 or the named steps | Accepted |
| DEC-101 | PH-2 step 4 (approvals and work) in parts 4a–4e: BPA 1.0-rc9 opened on 1.0-rc8 with the fixes of findings A-1…A-8, L-1…L-12, P-1…P-7 and R-1, R-4…R-6 as proposed (4a); deferred commits and pending changes (4b); approval requirements, separation of duties re-checked when applied, evidence (4c); tasks, work queues, SLAs, escalation, delegation (4d); claims, PostgreSQL run, report (4e) | Accepted |
| DEC-102 | PH-2 step 4 complete: pending changes and delegations are kernel records (B-1, W-1); dispositions of findings B-6, C-1…C-4, C-8, C-11; UBTP permission names and the rewording of FR-LEDG-052 accepted | Accepted |
| DEC-103 | PH-2 step 5 (decision tables and rule operations) in parts 5a–5e on the frozen BPA 1.0-rc9: decision tables (5a), attachments with effective periods (5b), simulation and `forge simulate` (5c), rule tests and coverage with one approval mechanism for change sets (5d, C-8), claims and records (5e); DSN-DVM-724 (DMN) moved to PH-3 | Accepted |
| DEC-104 | PH-2 step 5 complete (1,912 claimed vectors pass in memory and on PostgreSQL); dispositions T-3, T-11, M-2, M-3, G-1, G-10: DSN-DVM-722 reworded, tables usable from sheets and guards and a non-maker default approval of change sets in the next release candidate, attached mode by existence and date periods kept, universal sheet blocks apply to change sets | Accepted |
| DEC-105 | PH-2 step 6 (durable work) in parts 6a–6f: BPA 1.0-rc10 opened on 1.0-rc9 with the clause findings of steps 2, 4 and 5 (6a); post-commit effects, pre-commit calls and bulk (6b); sagas (6c); workflows, timers in the flush with leases (6d); replay and backfill (6e); claims and records (6f) | Accepted |
| DEC-106 | PH-2 step 6 complete (2,123 claimed vectors of 1.0-rc10 pass in memory and on PostgreSQL); dispositions WF-1, WF-2, WF-5, RP-3, RP-9, `ask.model` in replays, rc10 permission names, G-1 without opt-out, simulation at the recorded `now`, AL-8 | Accepted |
| DEC-107 | PH-2 step 7 (models and packages) in parts 7a–7f: BPA 1.0-rc11 opened on 1.0-rc10 with the pending clause findings and the Buk package clauses (7a); schema evolution and lenses (7b); Buk lifecycle (7c); forge new, pack, sign, verify, ontology as a Buk, OpenAPI export (7d); kernel items of rc11 (7e); claims and records (7f); FR-MODEL-104 moved to PH-3 | Accepted |
| DEC-108 | PH-2 re-planned: the Basic Finance Buk, the PH-2 comparison and steps 8–20 leave PH-2; a small leave-request Buk (`leave`, steps 21–23) validates the kernel; step 7 trimmed; EXIT-2-20 and -21 added, EXIT-2-01, -05…-11, -14 deferred to PH-3, EXIT-2-04, -16…-19 withdrawn; 169 FR, 54 NR, 16 CR, 167 DSN, 17 scenarios and 14 verification items moved to PH-3 | Accepted |
| DEC-109 | PH-2 step 7 complete (2,349 claimed vectors of 1.0-rc11 pass in memory and on PostgreSQL); dispositions of LN-1, LN-3, PK-5, PK-12, FG-3, K11-1, K11-3, K11-5, K11-13 and the timing of the next release candidate | Accepted |
| DEC-110 | PH-2 step 21 (leave requirements): the application domain `LEAVE` with CAP-LEAVE-01…05 and FR-LEAVE-011…052, scenarios SCN-601…608, the sample organisation Harbor Lane Studio with 45 requests of 2027 and independently computed expected results in `buks/leave/sample/`; the business rules and the choices made in writing them | Accepted (plan); requirements await the owner's confirmation |
| DEC-111 | PH-2 step 22 in parts 22a–22d: the `leave` Buk 1.0 and 1.1 (22a); generic kernel and Server items — explicit signer of `buk_verify`, the stored trigger on PostgreSQL, Server package routes, the test clock for the demonstration (22b); the demonstration script over 2027 compared with the expected results on both backends (22c); report and records (22d) | Accepted |
| DEC-112 | PH-2 step 22 complete (the `leave` Buk runs 2027 through the Server and equals the expected results on both backends); its 33 findings go to 1.0-rc12 or PH-3, nothing is fixed before the PH-2 acceptance | Accepted |
| DEC-113 | PH-2 step 23 (acceptance) in parts 23a–23c: signed reruns with the release build on both backends, the purity inspection, the scenario table and the traceability report, the acceptance report for the owner's decision | Accepted |
| DEC-114 | PH-2 closing round 23d before the acceptance: seven requirements state the verification method used in PH-2 (VER-CONF-8437, -8438), FR-ANL-023, FR-FLOW-054, FR-PKG-032 and six Should requirements move to PH-3, three small tests and the fixes of AC-1, AC-2 and AC-4 are built, CI runs on the working branches | Accepted |
| DEC-115 | PH-2 accepted: EXIT-2-02, -15, -20 and -21 met; the limits of the demonstration and the open findings CL-1, CL-2 go to PH-3; PH-3 is re-baselined before it starts | Accepted |
| DEC-116 | PH-3 re-baselined around usable small packages (owner decision): policy security, kernel expressiveness, a minimal generated Web UI and a single-node production deployment, shown with the `leave` Buk 2.0, and BPA 1.0 final; eight steps; EXIT-3-16…22 added, EXIT-3-02, -03, -04, -05, -07, -10, -11, -12, -14, -15 and EXIT-2-05…-11, -14 deferred to PH-4; 279 FR, 58 NR, 32 CR, 234 DSN, 26 scenarios and 23 verification items move from PH-3 to PH-4; FR-OPS-014 and FR-OPS-034 added; finance stays deferred | Accepted |
| DEC-117 | BPA 1.0-rc12 opened on 1.0-rc11 (PH-3 step 1, owner decision): every clause finding DEC-109 and DEC-112 targeted to the next release candidate, DM-1 and the open points of 1.0-rc11; CL-1 decided — an object whose timeline a revert emptied is created again under the same identifier (STD-OBJ-013); the scope of BPA 1.0 — 19 clauses whose requirements are all in PH-4 become 12 optional parts outside 1.0 (STD-CONF-006); new clauses STD-TXN-095 (schedules), STD-ISA-037 (`read.balance`), STD-ISA-056 (`run.workflow`); kernel conformance stays on 1.0-rc11 until step 2; the owner signs `bpa-v1.0.0-rc12` on the merge | Accepted |
| DEC-118 | PH-3 step 2 plan: the kernel implements BPA 1.0-rc12 (the 30-item work list of DEC-117) in three parallel parts; the remaining PH-3-target findings are dispositioned; STD-TXN-052 and STD-ISA-081 stay optional parts | Accepted |
| DEC-119 | PH-3 step 2 dispositions and step 3 plan: the remaining PH-3-target findings are placed in steps 3, 4 and 6 or moved to PH-4; the node's platform class is renamed `PlatformSchedule`; step 3 builds security by policy and the protected-line check | Accepted |
| DEC-120 | PH-3 step 3 closed without PK-3, which moves to step 6 with the other leftovers of step 3; step 4 plan: the `leave` Buk 2.0 on the kernel's approvals and ledger reads, its upgrade from 1.1, `forge test` on an installed package (FG-2, LV-3, FG-7) and K11-4, K11-10, K11-11 | Accepted |
| DEC-121 | PH-3 step 4 dispositions: part 4d fixes LV-23 (balance reads in the commit conflict check), LV-21, LV-22 and explains the timer count before step 5; LV-16, LV-18 and ten clause findings go to 1.0-rc13 with step 7; LV-17, LV-19, LV-20 move to PH-4 | Accepted |
| DEC-122 | PH-3 part 4d closed and the step 5 plan: a minimal Web UI generated from the model in TypeScript and React (DEC-081) in `clients/web/`, served by the Server; parts 5a (Server views, inbox, history, sessions), 5b (web client), 5c (browser scenarios SCN-601…608 on both backends) | Accepted |
| DEC-123 | PH-3 parts 5a and 5b closed and the plan of part 5c: the browser scenarios SCN-601…608 on both backends (VER-SCN-3510) and the four main 5b findings — read policies shipped with the `leave` Buk, a generic internal marker on ports, the approval evidence on the approved object, kernel refusals attached to fields | Accepted |
| DEC-124 | PH-3 step 5 closed with four owner decisions, and the step 6 plan: single-node production deployment (6a) and the step 6 leftovers (6b), then the verification on a fresh host in the container (6c) | Accepted |
| DEC-125 | PH-3 parts 6a–6c closed with thirteen owner decisions; part 6d (runbook link prefix, ownership after `upgrade`, `tls.certificate`, Phase note of FR-OPS-034) closes step 6; items for step 7 and step 8 fixed | Accepted |
| DEC-126 | PH-3 step 6 closed on the simulated host; the step 7 plan: 7a BPA 1.0-rc13 with every accumulated clause need, 7b the kernel claims rc13 (standard schedules in the `leave` Buk, branch policy rule), 7c the full-scale edge benchmark, 7d BPA 1.0 final from rc13 when 7b finds no new clause issue | Accepted |
| DEC-127 | PH-3 parts 7a and 7c closed; part 7e added to step 7 after 7b: the cost of policy decisions in queries (one decision per page where the policy set allows it, entities built once per request) so that MET-PERF-016 is met under policy access | Accepted |
| DEC-128 | PH-3 part 7b closed: the kernel claims BPA 1.0-rc13; service principals registered under a DID of a VAE authority of the tenant; the operations hold of a standard `Schedule` is a node setting, not a commit; `PlatformSchedule` stays declared in genesis until FR-PKG-073 | Accepted |

---

The table rows and records of DEC-001 … DEC-029 are in `01-records-dec-001-029.md`
(UBS-DEC-01); those of DEC-030 … DEC-059 in `02-records-dec-030-059.md` (UBS-DEC-02);
those of DEC-060 … DEC-089 in `03-records-dec-060-089.md` (UBS-DEC-03); the records from
DEC-090 on follow.

### DEC-090 — Money and periods in BPA 1.0-rc8 (PH-2 step 1, part 1b)
- **Date:** 2026-10-19 · **Status:** Accepted
- **Context:** Part 1b of PH-2 step 1 (DEC-089) writes the clauses and vectors of money and periods for the PH-2 kernel. FR-LEDG-061, -062, -071, -073, FR-TIME-043, -064, DSN-DVM-322, -443 and -445 had either no clause (close artefacts, matching, match records, restatement) or a clause without the detail an implementation needs (STD-KIND-025, STD-TIME-041). The owner confirmed the semantic choices with the default suggestions on 2026-10-19.
- **Decision:**
  1. **Period transitions (STD-KIND-025).**
     - A period object may be created in any state.
     - An update moves its `state` only between `open` and `closing` (otherwise `MODEL.CONSTRAINT_VIOLATED`). `closing` is a soft close: appends commit, and governance sheets may restrict them.
     - `closed` is entered only by `close_period` and left only by `reopen_period`, which requires a reason recorded with the process and returns the period to `open`.
     - Corrections post in an open period with the valid time of the original.
  2. **Close artefacts (STD-KIND-026, new).** `close_period` closes a period in `closing` in one commit:
     - the period becomes `closed`;
     - a System object of the genesis class `CloseArtefact` holds the period, the close sequence, the tag, `as_of` (`cseq`, `commit_id` and `root` of the commit the close extends) and the balances per ledger key of the scoped classes for the entries posted before the period's end;
     - a signed tag `close-<period slug>-<n>` names the closing commit.

     A reopened period closed again gets a new artefact, and earlier artefacts stay. The seal of STD-PROOF-055 follows with that clause (PH-5).
  3. **Matching (STD-KIND-027, new).** Rules (`DAT-MatchingRule`) are applied in priority order to the candidates of each side in `(valid_at, entry_id)` order:
     - `one_to_one` matches first fit;
     - `one_to_many` and `many_to_one` group all candidates with equal `equal` fields within the date window and match when the sum is within the tolerance;
     - amounts of different currencies never match, and `negate` compares with the opposite sign.

     No subset-sum search is made. The result is the matches with `rule_ref` (the content ID of the rule) and the breaks; the same inputs give the same result.
  4. **Match records (STD-KIND-028, new).**
     - **Writing.** A committed run appends one entry of the genesis ledger class `MatchRecord` per match (key `{match_set}`, with the entries, the rule, `rule_ref` and the actor), with an `entry_id` derived from its content. Commits cannot append match records.
     - **Undoing.** An unmatch appends a record that names the record it undoes (`unmatches`, with an optional reason); both records stay, and the lines become candidates again.
  5. **Restatement (STD-TIME-042, new) and re-evaluation modes (STD-TIME-041).** A restatement takes a correcting commit:
     - it computes its impact set and creates a `correction` branch;
     - it re-runs the producing processes there with their recorded invocation and `asof`, under the chosen mode (default `as_effective`);
     - it reports the processes, those it cannot re-run, and the old and new body of every changed object, flagged `material` by an optional L1 expression over `this` and `old`.

     For logic assets, `as_effective` takes the version covering the original `asof`, `as_originally` the version the original process ran, and `current` the head. The mode is recorded in the derivation records.
  6. **Adapter operations.** `close_period`, `reopen_period`, `match`, `unmatch` and `restate` (STD-CONF-005). The reference model is in `standard/tools/bpa/periods.py`, the cases in `standard/tools/cases/periods.py`.
  7. **Superseded vector.** VER-CONF-1528 closed a period by an update; under item 1 that update fails. It is superseded (DEC-067) and replaced by a vector that closes the period with `close_period` before the merge.
- **Consequences:**
  - 1.0-rc8 has 228 clauses and 1,747 vectors. The new and clarified clauses are covered by 45 new vectors:
    - Ledger: 37;
    - Bitemporal: 8.
  - MUST coverage is 173/190.
  - `crates/` is unchanged. The kernel takes up these clauses in PH-2 step 3, and VER-CONF-1528 drops out of its conformance run as superseded.
- **Alternatives considered:**
  - Allowing an update to close a period was rejected: the close artefact and its tag would be optional, and FR-LEDG-062 requires them.
  - A subset-sum search for many-to-one matches was rejected: its cost is exponential, and the result depends on search order.
  - Seals of close artefacts in 1.0-rc8 were rejected: STD-PROOF-055 is a PH-5 clause.
- **Affects:** STD-KIND-025, STD-KIND-026, STD-KIND-027, STD-KIND-028, STD-TIME-041, STD-TIME-042, STD-CONF-005, FR-LEDG-061, FR-LEDG-062, FR-LEDG-071, FR-LEDG-073, FR-TIME-043, FR-TIME-064, DSN-DVM-322, DSN-DVM-443, DSN-DVM-445, DEC-067, DEC-089

### DEC-091 — Approvals and rules in BPA 1.0-rc8 (PH-2 step 1, part 1c)
- **Date:** 2026-10-19 · **Status:** Accepted
- **Context:** Part 1c of PH-2 step 1 (DEC-089) writes the clauses and vectors of approvals and rules.
  - STD-TXN-060 (deferred commits), STD-LGS-040 (decision tables) and STD-ISA-053 (`run.decision`) existed without the detail an implementation needs.
  - FR-FLOW-041, -043, -045, -046, FR-RULE-071…073 and DSN-DVM-740, -742, -760…762 had no clause.
  - BPA 1.0-rc2 left the pending change of a `require` outcome to PH-2 (STD-LGS-031 notes).

  The owner confirmed the semantic choices with the default suggestions on 2026-10-19.
- **Decision:**
  1. **Deferred commits (STD-TXN-060).** A port call with `defer` whose decisions require steps stores its changes as a pending change instead of failing; without `defer` it still fails with `RULE.DECISION_REQUIRES` (released behaviour).
     - **Record.** The pending change is identified by the requesting process. It holds the changes with their bases, the preview (content ID of `{branch, changes}`), the requirements and the approvals.
     - **Expiry and invalidation.** At each read or approval it expires at `expires_at`. It is invalidated when a base is no longer the head, and the voided approvals and the changed bodies stay visible.
     - **Application.** The final approval commits the changes in a new process with the requester as initiator. A failure of that commit invalidates the pending change, and a rejection ends it.
  2. **Approval requirements (STD-LGS-041, new).** The kernel property `approvals` gains `principals`, `incompatible` and `expires_in` beside `count`, `roles` and `order`.
     - **Eligibility.** Eligibility and sequence are checked per approval (`IAM.DENIED` with details).
     - **Steps.** `approval` needs `count` approvals, `second_person` one, and `signature` one signed approval.
  3. **Separation of duties (STD-LGS-042, new).** The approver and the delegator are each checked against three rules:
     - maker–checker;
     - one decision per principal and pending change;
     - the incompatible duties of the requirement: a committed call of a listed port on the same object.

     A breach is denied with `IAM.DENIED` and `details.sod`; no new error code.
  4. **Approval evidence (STD-LGS-043, new).** One `DAT-Approval` item serves pending changes and change sets: approver, `on_behalf_of`, decision, preview, time, authentication level, comment and signature. Change-set approvals record `auth_level` and `comment` when given, so their released results are unchanged. The applying commit references the pending change, its preview and the approvers.
  5. **Decision tables (STD-LGS-040, STD-ISA-053).** Tables are objects of the genesis class `DecisionTable` with typed inputs and outputs and rows of L1 conditions over `params` (`-` for any).
     - **Hit policies.** `unique` (`RULE.NO_MATCH`, `RULE.MULTIPLE_MATCH`), `first`, `priority` (the highest `priority`, first of ties) and `collect` (a list, or `sum`, `min`, `max`, `count`).
     - **Version.** A table is evaluated in its version valid at `asof`. `run.decision` records the table versions in the rule binding (`tables`).
     - **Authoring check.** It enumerates the representative values of the boolean, enum, integer, decimal and date inputs: domains, compared literals, one unit around them and midpoints. It reports gaps and the overlaps the policy forbids, and lists other inputs as unchecked.
  6. **Simulation (STD-LGS-044, new).** The historical port calls of a target branch, selected by a window and an optional port, are re-run in commit order up to a budget of processes.
     - **Re-run.** Each runs in the `simulation` profile on a sandbox branch created as of just before its commit, with the candidate sheets, property declarations and decision tables of the source branch.
     - **Effects.** No effects are released.
     - **Comparison.** The outcome (`committed` with the result hash, or `failed` with the error code) is compared with the actual one.
     - **Coverage.** It states the calls covered and selected, completeness and the dates covered.
     - **Record.** The run is stored as an object of the genesis System class `SimulationRun` and linked from the change set given.
  7. **Adapter operations.** `decide_table`, `check_table`, `pending_change`, `approve` and `simulate`, and `execute` with `defer` (STD-CONF-005). The reference model is in `standard/tools/bpa/approvals.py` and `tables.py`, the cases in `standard/tools/cases/approvals.py`.
- **Consequences:**
  - 1.0-rc8 has 232 clauses and 1,800 vectors.
  - Part 1c adds 53 vectors:
    - Governance: 50;
    - Core (STD-ISA-053): 3.
  - MUST coverage is 179/194.
  - No released vector changed. `crates/` is unchanged; the kernel takes up these clauses in PH-2 steps 4 and 5.
- **Alternatives considered:**
  - Making `require` defer by default was rejected: released vectors and clients expect `RULE.DECISION_REQUIRES`.
  - A new SoD error code was rejected: `IAM.DENIED` with details gives the explanation FR-FLOW-043 asks for.
  - Analysing arbitrary conditions symbolically was rejected: sampling at the compared literals finds the gaps and overlaps of range and enumerable inputs, and other inputs are reported as unchecked rather than guessed.
  - Simulating by replaying journals with substituted rules was rejected for 1.0-rc8: the journal pins the original reads and rule bindings, so the candidate rules would not be evaluated. Re-running on a sandbox as of the original snapshot evaluates them.
- **Affects:** STD-TXN-060, STD-LGS-011, STD-LGS-031, STD-LGS-040, STD-LGS-041, STD-LGS-042, STD-LGS-043, STD-LGS-044, STD-ISA-053, STD-VER-021, STD-TIME-040, STD-CONF-005, FR-FLOW-041, FR-FLOW-042, FR-FLOW-043, FR-FLOW-044, FR-FLOW-045, FR-FLOW-046, FR-RULE-041, FR-RULE-042, FR-RULE-071, FR-RULE-072, FR-RULE-073, DSN-DVM-740, DSN-DVM-742, DSN-DVM-760, DSN-DVM-761, DSN-DVM-762, DEC-089

### DEC-092 — Workflows, sagas, quarantine, lenses and upstream changes in BPA 1.0-rc8 (PH-2 step 1, part 1d)
- **Date:** 2026-10-24 · **Status:** Accepted
- **Context:** Part 1d of PH-2 step 1 (DEC-089) writes the clauses and vectors of long-running processes and schema evolution.
  - STD-TXN-080 (sagas), STD-CTX-031 (quarantine), STD-CLS-050, -060…062 (change classification and lenses) and STD-VER-082 (upstream changes) existed without vectors or the detail an implementation needs.
  - FR-FLOW-061, -062, -064 and DSN-DVM-750…753 (workflows) had no clause.
  - STD-TXN-051 (pre-commit external calls) moves to part 1f with `call.connector`.

  The owner confirmed the semantic choices with the default suggestions on 2026-10-24.
- **Decision:**
  1. **Workflows (STD-TXN-090…092, new).**
     - **Definitions.** A definition is a versioned object of the genesis class `WorkflowDefinition` with typed variables, a start step and steps of the eight types of FR-FLOW-061. Conditions, parameters and keys are L1 expressions over the variables.
     - **Instances.** An instance is an object of the genesis System class `WorkflowInstance`, pinned to the definition version current at its start and advanced only by the workflow operations. Each step is one committed state change.
     - **Idempotency.** An action's port call is idempotent by `(instance, step, visit, attempt)`; the visit counts entries into a step, so loops keep distinct identities. A join fires once, when the last branch of its parallel step arrives.
     - **Events.** An event wakes at most one step waiting for its type and correlation key, the one waiting longest; an unmatched event is buffered and delivered to a step that starts waiting within its declared `buffer` window (FR-FLOW-064). A repeated event ID returns the first result.
     - **Timers and tasks.** Timers fire when the clock reaches their due time. A human task is completed by its assignee; completing the same `(instance, step, visit)` again returns the first result.
     - **Migration.** A running instance continues on its pinned version. Moving it to another version maps every waiting step and every join not yet fired to a step of the same type; a missing mapping fails with `MODEL.MIGRATION_REQUIRED`.
  2. **Sagas (STD-TXN-080).** A saga is an object of the genesis class `Saga`; its state members are written by its execution only (`FLOW.STATE_DIRECT_WRITE`).
     - **Steps.** Each step is a port call run as its own process and commit, linked by `saga`. A limit termination is a timeout.
     - **Recovery.** Backward recovery compensates the completed steps in reverse order; forward recovery retries a step up to `max_attempts` and then ends the saga `failed`.
     - **Durability.** Every state transition is committed; a resumed saga does not run again a step whose process committed. Crashes are simulated by `interrupt_after`.
  3. **Quarantine (STD-CTX-031).** A per-VAE policy `{threshold, window, releasers}` counts the failures and limit terminations of a process's entry asset version in the trailing window. Reaching the threshold creates a `Quarantine` System object and releases an `AssetQuarantined` effect; calls of the version then fail fast with `LOGIC.ASSET_QUARANTINED`. A listed principal releases it with a reason (`QuarantineRelease`).
  4. **Change classification (STD-CLS-050).** The kernel computes the classification of a class change made by `change_class` from the effective fields, the ports and the stored current versions. A lens-required change needs a total lens (`MODEL.LENS_REQUIRED`), and a breaking change is refused (`MODEL.MIGRATION_REQUIRED`). Loading genesis declarations is not a class change.
  5. **Lenses (STD-CLS-060…062).**
     - **Operations.** The nine operations are defined in both directions; expressions are L1 over the body. `drop_with_archive` keeps values in `_archived`. L2 residual functions are not available in 1.0-rc8.
     - **Reads.** Reads return the current schema version by default and lens along the chain of schema versions; the result is not stored.
     - **Writes.** A change in an older schema version is lensed forward; an update's patch applies to its base seen in that version. Merges align base, source and target to the current version.
     - **Totality check.** Round trips and target conformance are checked over generated values of the touched fields and the stored current versions (at most 10,000), with up to ten failures reported.
  6. **Upstream changes (STD-VER-082).** The first own version of an inherited object records the parent version it was based on. An override whose parent-line head differs is reported with the versions before and after. A resolution by acknowledgement or by a three-way merge (STD-VER-050) records the parent head as the new base.
  7. **Adapter operations.** `start_workflow`, `deliver_event`, `complete_task`, `migrate_workflow`, `run_saga`, `quarantine_policy`, `release_quarantine`, `change_class`, `classify_change`, `apply_lens`, `check_lens`, `upstream_changes` and `resolve_upstream`. `read` and `commit` take `schema_version` (STD-CONF-005).
     - **Reference model.** `standard/tools/bpa/workflows.py` and `lenses.py`.
     - **Cases.** `standard/tools/cases/workflows.py` and `evolution.py`.
- **Consequences:**
  - 1.0-rc8 has 235 clauses and 1,922 vectors.
  - Part 1d adds 122 Core vectors.
  - MUST coverage is 189/197.
  - No released vector changed. `crates/` is unchanged; the kernel takes up these clauses in PH-2 steps 4 and 5.
- **Alternatives considered:**
  - New error codes for a task that does not wait and an incomplete migration were rejected: `FLOW.TRANSITION_NOT_ALLOWED` and `MODEL.MIGRATION_REQUIRED` state the conditions, and the error registry and the SDKs stay unchanged.
  - Classifying changes as declared by the author was rejected: STD-CLS-050 requires a computed classification.
  - Treating `load_genesis` as a class change was rejected: released vectors reload declarations freely.
  - Lensing reads only on request was rejected: a body in an older schema version does not conform to the current class.
- **Affects:** STD-TXN-080, STD-TXN-090, STD-TXN-091, STD-TXN-092, STD-CTX-031, STD-CLS-050, STD-CLS-060, STD-CLS-061, STD-CLS-062, STD-VER-082, STD-CONF-005, FR-FLOW-061, FR-FLOW-062, FR-FLOW-064, FR-TXN-061, FR-TXN-062, FR-TXN-063, FR-LOGIC-064, FR-MODEL-081, FR-MODEL-082, FR-MODEL-083, FR-MODEL-084, FR-MODEL-085, FR-MODEL-086, FR-VER-086, DSN-DVM-750, DSN-DVM-751, DSN-DVM-752, DSN-DVM-753, DEC-089

### DEC-093 — Protection in BPA 1.0-rc8 (PH-2 step 1, part 1e)
- **Date:** 2026-10-24 · **Status:** Accepted
- **Context:** Part 1e of PH-2 step 1 (DEC-089) writes the clauses and vectors of protection.
  - STD-OBJ-010 (encrypted fields) and STD-OBJ-011 (erased fields) entered 1.0-rc8 without vectors.
  - FR-IAM-051…053, -061…063 and DSN-DVM-810…812, -821, -822 had no clause.

  The owner confirmed the semantic choices with the default suggestions on 2026-10-24.
- **Decision:**
  1. **Encrypted fields (STD-OBJ-010).**
     - **Scope.** A class that declares `subject_key` stores its `personal` and `sensitive_personal` fields as `DAT-EncryptedField` items under AES-256-GCM. `subject_key` is `self` or an unprotected text or reference field; a referenced subject is the object ID. A class without `subject_key` stores its fields as they are, so released declarations keep their behaviour.
     - **Hashes.** Version hashes, trees and archives cover the stored form; reads, rules and logic see the plaintext.
     - **Keys.** Subject keys belong to the key service, outside business data and archives. They are created on first use and rotated by `subject_key`; earlier versions stay readable.
     - **Evidence.** `disclose` returns the value and salt of a field commitment, and `verify_disclosure` checks them.
     - **Naming.** The commitment member is renamed from `commit` to `commitment`, which no implementation used: `commit` is a member of released results. `nonce`, `ct`, `salt` and `commitment` become implementation-dependent members (STD-CONF-005, rule 6).
  2. **Erasure (STD-OBJ-011).** `erase_subject` destroys a subject key. Every version encrypted under it reads with erased markers, and hashes and proofs are unchanged. A disclosure or a new protected value for the subject fails with `PROOF.VALUE_ERASED`; other fields stay writable. An unavailable key fails reads with `IAM.KEY_UNAVAILABLE` (DSN-DVM-834). Checking legal holds before erasure stays in PH-3 (DSN-DVM-831).
  3. **Authorization relations (STD-LGS-050, new).** Reference fields declare `authz_relation`, and classes declare `principal_field`. Relations are derived from the versions at the snapshot of the request, with no separate tuple store.
  4. **Access rules (STD-LGS-051, new).**
     - **Rules.** The kernel property `access` (union) holds rules `{action, allow_if}` with paths `principal in this(.relation)*` of at most four relations; other paths fail with `RULE.PARSE_ERROR` at commit.
     - **Enforcement.** Where rules apply to an action, one must reach the principal. Reads made as a viewer fail with `IAM.NOT_FOUND` and port calls with `IAM.DENIED`. A query made as a viewer leaves out the objects the viewer may not read, inside its execution.
     - **Unrestricted actions.** Actions without rules are not restricted, so released vectors are unchanged.
  5. **Masking (STD-LGS-052, new).** A viewer `{principal, clearances, ctx}` given as `as` to `read`, `query` and `outbox` sees:
     - declared masks in their modes: `hide`; `partial`, the last four characters; `hash`, keyed by the tenant lookup key;
     - fields above its clearances hidden.

     Filters and sorts on masked fields fail with `QRY.INVALID_QUERY`. A read without a viewer is the system read.
  6. **Adapter operations.** `subject_key`, `key_availability`, `erase_subject`, `stored_form`, `disclose`, `verify_disclosure`, `lookup_key`, `relations` and `check_access`; `as` on `read`, `query` and `outbox` (STD-CONF-005). The reference model is in `standard/tools/bpa/protection.py`, the cases in `standard/tools/cases/protection.py`.
- **Consequences:**
  - 1.0-rc8 has 238 clauses and 1,965 vectors.
  - Part 1e adds 43 vectors:
    - Core: 15;
    - Governance: 28.
  - MUST coverage is 194/200.
  - No released vector changed. `crates/` is unchanged; the kernel takes up these clauses in PH-2 steps 4 and 5.
- **Alternatives considered:**
  - Encrypting the personal fields of every class was rejected for 1.0-rc8: released declarations have no subject and their vectors would change. A class change can add `subject_key`.
  - A separate relation tuple store was rejected (DSN-DVM-810): derived tuples cannot drift from the data.
  - Masking every adapter read was rejected: the adapter's reads are system reads, and a viewer must be named for its clearances and context.
  - Reporting a node without the subject keys as erased was rejected: only key destruction erases, so a missing key reads as unavailable.
- **Affects:** STD-OBJ-010, STD-OBJ-011, STD-OBJ-012, STD-LGS-011, STD-LGS-050, STD-LGS-051, STD-LGS-052, STD-CONF-005, FR-IAM-051, FR-IAM-052, FR-IAM-053, FR-IAM-061, FR-IAM-062, FR-IAM-063, FR-PROOF-071, FR-PROOF-072, FR-PROOF-073, DSN-DVM-810, DSN-DVM-811, DSN-DVM-812, DSN-DVM-821, DSN-DVM-822, DSN-DVM-830, DSN-DVM-834, DEC-089

### DEC-094 — Integration and addressing in BPA 1.0-rc8 (PH-2 step 1, part 1f)
- **Date:** 2026-10-24 · **Status:** Accepted
- **Context:** Part 1f of PH-2 step 1 (DEC-089) writes the clauses and vectors of integration and addressing. STD-ISA-071, -090, STD-TXN-051 (moved from part 1d by DEC-092), STD-ADDR-003, -004 and STD-PROTO-021 entered 1.0-rc8 without vectors. The owner confirmed the semantic choices with the default suggestions on 2026-10-24.
- **Decision:**
  1. **Connectors (STD-ISA-090).**
     - **Objects.** A connector is an object of the genesis class `Connector`: endpoint, a credential handle, operations with request and response schemas, `now`, compensation and redactions, retry, breaker, rate limit and the classifications allowed out.
     - **Egress.** Hosts outside the VAE's allow-list are refused at commit and at call.
     - **Callers.** Assets name the connectors they may call among their capabilities as `connector:<uri>`. A new field of `Logic` was rejected because it changes the class declaration and with it released verification records.
     - **Calls.** A call checks the asset, `invoke`, the schema, classifications and egress. `now` calls retry unavailable endpoints, respect the breaker and the rate limit, and are recorded with redactions and journaled for replay. `after_commit` calls release an effect.
     - **Outside world.** It is scripted with `connector_stub`; the reference model makes no network call.
  2. **Compensation (STD-TXN-051).** A failed process compensates its successful `now` calls in reverse order, each under the key `comp:<process>:<seq>`. Each compensation is recorded in the process record and the exchanges. One that cannot be made is queued in the outbox as `connector.compensation`, so it runs at least once.
  3. **Notifications (STD-ISA-071).** Templates are objects of the genesis class `NotificationTemplate`. Recipients are DIDs, roles from the adapter's directory (`principal`) or relations. After commit, one `notification` effect per recipient and channel is rendered with the recipient's masking.
  4. **Addressing (STD-ADDR-003, -004).** `resolve` and `resolve_path` accept short forms and VFS paths. Asset paths match `name` = `<namespace>.<name>`. Reference values in changes stay canonical-only, because VER-CONF-0849 requires it.
  5. **REST facade (STD-PROTO-021).** The `rest` operation maps GET, query and POST onto the caller's UBTP session, carries `Idempotency-Key`, and returns RFC 9457 problems with the registry's HTTP status.
  6. **Adapter operations.** `egress_allow`, `connector_stub`, `exchanges`, `principal`, `resolve_path` and `rest`, and the instructions `call.connector` and `emit.notify` in `execute` (STD-CONF-005).
     - **Reference model.** `standard/tools/bpa/integration.py`.
     - **Cases.** `standard/tools/cases/integration.py`.
- **Consequences:**
  - 1.0-rc8 keeps 238 clauses and has 2,016 vectors.
  - Part 1f adds 51 vectors:
    - Core: 41;
    - Protocol: 10.
  - MUST coverage is 198/200; STD-CLS-023 and STD-ISA-083 follow in part 1g.
  - No released vector changed. `crates/` is unchanged; the kernel takes up these clauses in PH-2 steps 6 and 7.
- **Alternatives considered:**
  - Accepting short forms in reference values was rejected: VER-CONF-0849 requires them to be refused, and storage needs canonical URIs.
  - New error codes for an open breaker and a rate limit were rejected: `LOGIC.CONNECTOR_UNAVAILABLE` is the retryable code FR-LOGIC-105 names, with the reason in `details`.
  - Real network calls in the reference model were rejected: vectors must be deterministic and offline.
- **Affects:** STD-ISA-071, STD-ISA-090, STD-TXN-051, STD-ADDR-003, STD-ADDR-004, STD-PROTO-021, STD-CONF-005, FR-LOGIC-101, FR-LOGIC-102, FR-LOGIC-103, FR-LOGIC-104, FR-LOGIC-105, FR-TXN-053, FR-NTF-011, FR-NTF-012, FR-FILE-041, FR-INT-021, FR-INT-023, DEC-089, DEC-092

### DEC-095 — Search and views in BPA 1.0-rc8 (PH-2 step 1, part 1g)
- **Date:** 2026-10-24 · **Status:** Accepted
- **Context:** Part 1g of PH-2 step 1 (DEC-089) writes the clauses and vectors of search and views. STD-ISA-081…083 and STD-CLS-023 entered 1.0-rc8 without vectors, and the three instructions had no parameters in their descriptors. The owner confirmed the semantic choices with the default suggestions on 2026-10-24.
- **Decision:**
  1. **Descriptors.** `search.aggregate`, `search.traverse` and `search.text` declare their parameters (and the last two their results and errors). This changes the catalogue of ABI 1.0: VER-CONF-3002 is superseded by VER-CONF-3003, and the kernel's `isa.json` is regenerated from the clauses.
  2. **Aggregates (STD-ISA-081).**
     - **Functions.** `count`, `sum`, `avg`, `min`, `max` and `percentile` (nearest rank).
     - **Rows.** Only the rows the principal may read count; masked fields are refused.
     - **Money.** It is grouped by currency unless `convert` gives rates; a missing rate fails with `MODEL.CURRENCY_MISMATCH`.
     - **Rounding.** Fixed scales, half-even.
  3. **Traversal (STD-ISA-082).** Breadth-first over references, out, in or both, to depth 8, with field and class filters and a limit. Each node is authorised, and nodes that may not be read are neither returned nor expanded.
  4. **Text search (STD-ISA-083).**
     - **Index.** Fields are declared `text_index`; analysis is English with plural stemming.
     - **Results.** Ranked by matched words and frequency, with `<em>` snippets; masked fields are not searched.
     - **Watermark.** It is reported with `lagging`, and `index_lag` freezes the reference index.
     - **Journal.** The result is journaled for replay.
  5. **Views (STD-CLS-023).** Views are declared per mode with context variants and resolved along the linearization, extensions included; the best-matching variant wins. Otherwise the view is generated from the effective definition, field visibility and the lifecycle state. Views are objects of the genesis class `View`.
  6. **Principals.** The search instructions evaluate as the process principal, with its clearances from the adapter's directory (default `internal`).
  7. **Adapter operations.** `resolve_view` and `index_lag` (STD-CONF-005).
     - **Reference model.** `standard/tools/bpa/search.py`.
     - **Cases.** `standard/tools/cases/search.py`.
- **Consequences:**
  - 1.0-rc8 keeps 238 clauses and has 2,053 vectors, with VER-CONF-3002 superseded.
  - Part 1g adds 38 Core vectors (VER-CONF-3003 among them) and supersedes one.
  - MUST coverage is 200/200.
  - `crates/` changes only in the regenerated `isa.json`; the kernel takes up these clauses in PH-2 steps 9 and 10.
- **Alternatives considered:**
  - Passing the arguments inside a query object, as `search.query` does with `limit` and `cursor`, was rejected: traversal and text search have no query object, and undeclared parameters cannot be validated.
  - Ranking by BM25 was rejected for the standard: exact integer scores keep results identical across implementations; implementations may rank better inside equal scores only when the standard allows it in a later release.
- **Affects:** STD-ISA-001, STD-ISA-081, STD-ISA-082, STD-ISA-083, STD-CLS-023, STD-CONF-005, STD-CONF-030, FR-QRY-021, FR-QRY-022, FR-QRY-023, FR-QRY-041, FR-QRY-042, FR-MODEL-036, FR-MODEL-065, FR-UX-012, FR-UX-015, DEC-089

### DEC-096 — Release of BPA 1.0-rc8 (PH-2 step 1, part 1h)
- **Date:** 2026-10-24 · **Status:** Accepted
- **Context:** Part 1h of PH-2 step 1 (DEC-089) releases BPA 1.0-rc8. After parts 1a–1g (DEC-089…095) the release holds 238 clauses and 2,053 vectors, and all 200 MUST clauses with a vector range are covered (`standard/release/1.0-rc8/coverage.md`). The owner confirmed the plan of part 1h with the default suggestions on 2026-10-24.
- **Decision:**
  1. **Release notes.** `standard/release/1.0-rc8/notes.md` is finalised by hand as DEC-045 item 1 prescribes: content, changes since 1.0-rc7 by part, the two superseded vectors and the known limits. The builder lists it in the manifest.
  2. **Pull request and tag.** The commits of PH-2 steps 0b-4 and 1a–1h are merged through one pull request. After merge the owner creates the signed tag `bpa-v1.0.0-rc8` on the merge commit, with the manifest `content_id` in the tag message (DSN-BPA-001, DEC-030).
  3. **Freeze.** Once tagged, BPA 1.0-rc8 is frozen like the earlier candidates (DEC-045 item 3): its clauses and vectors are not changed, and the output of `regen_all.sh` must stay identical until a decision opens the next release. Defects are recorded in `standard/errata/`.
  4. **Verification item.** VER-INSP-9006 records the coverage inspection of 1.0-rc8.
- **Consequences:**
  - The candidate part of EXIT-2-01 is met when the tag exists; its kernel part (100% of the vectors on PostgreSQL, VER-CONF-8405) follows the later PH-2 steps.
  - PH-2 step 1 is complete; step 2 (extended formal models: approvals and sagas, EXIT-2-02) is next.
- **Alternatives considered:**
  - Tagging BPA 1.0.0 now was rejected: the kernel has not run the 1.0-rc8 vectors, so defects may still be found and corrected in a further candidate.
  - Waiting for the kernel before tagging was rejected: the standard precedes the code (AR-033), and the kernel steps implement a frozen text.
- **Affects:** DSN-BPA-001, EXIT-2-01, VER-INSP-9006, DEC-045, DEC-089

### DEC-097 — Extended formal models: approvals and sagas (PH-2 step 2)
- **Date:** 2026-11-14 · **Status:** Accepted
- **Context:** PH-2 step 2 (UBS-PH-2 §11) checks the approval and saga protocols formally before the kernel implements them (AR-033, DSN-DVM-746, DSN-DVM-566), with the bounds of VER-FORM-0100 and VER-FORM-0101 and the rule of DEC-031. The owner confirmed the plan with the default suggestions on 2026-11-14.
- **Decision:**
  1. **Parts.** 2a: model `verify/models/approval.tla` of deferred commits, approvals, separation of duties, invalidation, re-run and expiry (STD-TXN-060, STD-VER-021, STD-LGS-041…043, DSN-DVM-550…552). 2b: model `verify/models/saga.tla` of a three-step saga with crashing coordinators, idempotent step and compensation processes, lost and repeated invocations, timeouts with the declared action (STD-TXN-080, DSN-DVM-564…566, DSN-DVM-750). 2c: report `verify/models/reports/README.md` §6 and §7, `check.sh` and CI.
  2. **Liveness in separate modules.** TLC's symmetry reduction is not sound for liveness and `check.sh` takes one configuration per model, so the temporal properties are checked by `approval_live.tla` and `saga_live.tla`, which only extend the safety models. All four run in CI at reduced bounds.
  3. **Bounds.** The approval model completed exhaustively at the stated bound (2 approvers × 3 editors × 3 objects; 50,992,122 distinct states); its liveness property is checked exhaustively at one pending change. The saga invariants completed exhaustively at the stated bound (16,730,520 distinct states); its liveness properties did not complete there in 60 minutes and are checked by rule 2 of DEC-031 (exhaustive at two reduced bounds, 1,000,000 simulated behaviours at the stated bound).
  4. **Mutation checks.** Every property is the target of a deliberately wrong variant selected by the constant `Mutation`; 11 of 11 (approvals) and 9 of 9 (sagas) were detected.
  5. **Findings.** The models found no violation of a checked property, but fourteen places where clauses and design items disagree, leave a case open or are unsafe as worded: A-1…A-8 (approvals: re-run after moved bases, preview named in the approval, default expiry, separation of duties at commit, delegation, several requirements, wording) and S-1…S-6 (sagas: timeouts fenced on the step's branch, durable failed outcomes, terminal states, timeout members of `DAT-Saga`, compare-and-set transitions, compensations). BPA 1.0-rc8 is frozen (DEC-096), so the clause changes go into the next release candidate opened at the start of step 4 (A-*) and step 6 (S-*), each by its own decision with the owner's confirmation; the design items change with them. The models follow the reading recorded in the report until then.
- **Consequences:**
  - EXIT-2-02 is met: VER-FORM-0100 and VER-FORM-0101 pass with 0 violations.
  - CI's formal-model job runs six models; it grows by about seven minutes.
  - Steps 4 and 6 start from the findings; the kernel implements the corrected clauses, not the frozen wording.
- **Alternatives considered:**
  - Correcting the clauses now in 1.0-rc8 was rejected: the candidate is frozen once tagged, and the corrections belong to the steps that implement them.
  - Waiting about two hours for an exhaustive liveness run of the saga model at the stated bound was rejected for this step: DEC-031 accepts simulation where TLC does not complete, and the invariants, which carry the at-most-once and ordering guarantees, completed exhaustively. The longer run can follow on the reference hardware.
- **Affects:** EXIT-2-02, VER-FORM-0100, VER-FORM-0101, DSN-DVM-550, DSN-DVM-551, DSN-DVM-552, DSN-DVM-564, DSN-DVM-565, DSN-DVM-566, DSN-DVM-746, STD-TXN-060, STD-TXN-080, STD-LGS-041, STD-LGS-042, STD-LGS-043, DEC-031, DEC-096

### DEC-098 — Money and periods in the kernel (PH-2 step 3)
- **Date:** 2026-11-14 · **Status:** Accepted
- **Context:** PH-2 step 3 (UBS-PH-2 §11) implements money and periods in the kernel: currencies and rates, business calendars, double entry, period close, retroactive correction and restatement, reconciliation and matching, and the balance projections carried over by DEC-087. BPA 1.0-rc8 holds the clauses (DEC-090: STD-KIND-025…028, STD-TIME-041, -042; 50 vectors), which the kernel does not implement yet. The owner confirmed the plan with the default suggestions on 2026-11-14.
- **Decision:**
  1. **Parts.** 3a: currency reference data, bitemporal FX rates, currency-safe aggregation, business calendars and cut-offs (DSN-DVM-409, -410, -447). 3b: balanced posting groups and account hierarchies (DSN-DVM-440, -441). 3c: periods and locks, close artefacts, governed reopen, restatement with re-evaluation modes and compensation proposals (STD-KIND-025, -026, STD-TIME-041, -042; DSN-DVM-322, -323, -442…-444). 3d: matching, match records and idempotent statement ingestion (STD-KIND-027, -028; DSN-DVM-445, -446). 3e: declared balance projections, freshness and rebuild with a benchmark (FR-LEDG-031, -033, FR-ANL-021; DSN-DVM-420, -423). 3f: the PostgreSQL run of the claimed clauses, report `verify/reports/ph2-3/`, records.
  2. **Crate.** The crate `ubos-ledger` of UBS-ARC-07 §2 is created as a pure library (no storage, no commits); `ubos-dvm` integrates it. It holds general mechanisms only: account hierarchies, posting groups and periods are declared by Buks, and no finance identifier enters the kernel (EXIT-2-04, VER-INSP-0002).
  3. **Calendars.** DSN-DVM-447 (new) makes business calendars and cut-offs effective-dated objects whose value is the L1 calendar of STD-EXPR-005; the kernel ships no market calendars.
  4. **Rates.** FX rates are Definition objects entered as data (DSN-DVM-410); the sample company's rates come from its dataset. Fetching rates from external sources waits for the connectors of step 12.
  5. **Claims.** The conformance test takes BPA 1.0-rc8 as the release in implementation and claims each clause when its part implements it; every claimed vector must pass in memory and on PostgreSQL.
  6. **Execution.** Parts run as AI sessions coordinated by one session: 3a and 3d in parallel in separate worktrees, then 3b, 3c and 3e; each part is committed after `regen_all.sh`, `cargo fmt`, `clippy` and `check_deps.py` pass.
- **Consequences:**
  - The money, period and matching mechanisms that the `finance` Buk of steps 9 and 10 needs exist in the kernel; the Buk adds the accounting content.
  - FR-LEDG-031, -033 and FR-ANL-021, carried over from PH-1 (DEC-087), are built in 3e.
- **Alternatives considered:**
  - Putting the ledger mechanisms directly in `ubos-dvm` was rejected: UBS-ARC-07 already names `ubos-ledger`, and a pure library can be property-tested without storage.
  - Shipping US market calendars in the kernel was rejected: calendars are business data and belong to Buks.
- **Affects:** DSN-DVM-322, DSN-DVM-323, DSN-DVM-409, DSN-DVM-410, DSN-DVM-420, DSN-DVM-423, DSN-DVM-440, DSN-DVM-441, DSN-DVM-442, DSN-DVM-443, DSN-DVM-444, DSN-DVM-445, DSN-DVM-446, DSN-DVM-447, FR-LEDG-031, FR-LEDG-033, FR-ANL-021, FR-LOC-021, FR-LOC-022, FR-LOC-041, FR-LOC-042, DEC-087, DEC-090

### DEC-099 — Dispositions after PH-2 step 3, parts 3a–3d
- **Date:** 2026-11-14 · **Status:** Accepted
- **Context:** Parts 3a–3d of DEC-098 are merged; the owner paused development before part 3e and confirmed the default suggestions of the report `docs/reports/ph2-step2-3-report-zh.md` §4 on 2026-11-14. The report `verify/reports/ph2-3/` lists findings L-1…L-12 on clauses of BPA 1.0-rc8 and D-1…D-5 on design items.
- **Decision:**
  1. **Findings.** L-1…L-12 go into the next release candidate (1.0-rc9) together with A-1…A-8 and S-1…S-6 of DEC-097; D-1…D-5 are revised with the clauses they depend on. Until then the kernel follows the vectors, as built.
  2. **`FxRate`.** FX rates are objects of the genesis class `FxRate` (3a); the scenario documents of SCN-501… and SCN-101… no longer list `FxRate` (or `Currency`) as a Buk class.
  3. **Currency table.** The ISO 4217 table of `ubos-types::currency` is checked against the official list before PH-2 step 9 (the `finance` Buk).
  4. **Pause.** Step 3 resumes with part 3e (balance projections), then 3f; no pull request to `main` until the owner asks.
- **Consequences:**
  - The open owner actions are the signed tags `bpa-v1.0.0-rc1`…`rc8` and, when development resumes, the confirmation of the 1.0-rc9 opening.
- **Alternatives considered:**
  - Revising the design items D-1…D-5 now was rejected: they depend on the clause wording of 1.0-rc9.
- **Affects:** DEC-097, DEC-098, DSN-DVM-410, DSN-DVM-440, DSN-DVM-441, DSN-DVM-442, DSN-DVM-444, DSN-DVM-445, DSN-DVM-446, SCN-501, SCN-101

### DEC-100 — Completion of PH-2 step 3 (parts 3e and 3f)
- **Date:** 2026-12-12 · **Status:** Accepted
- **Context:** The owner resumed development with part 3e on 2026-12-12 (DEC-099 item 4). Parts 3e and 3f of DEC-098 ran as two AI sessions in parallel worktrees, merged and checked by the coordinating session.
- **Decision:**
  1. **Projections (3e).** Declared balance projections are kernel host API (`declare_projection`, `drop_projection`, `projections`, `balance`, `checkpoint_projections`, `rebuild_projection`, `verify_projections`), maintained as deltas in the flush of the entries per branch, with freshness reported on every read and a verifier against the entries (migration 0017). `ledger_totals`, `ledger_rollup` and the close balances use a projection grouped by the ledger key when one is current; results are unchanged.
  2. **Routes (3f).** IF-NOD-025 (new) defines the Server's `/api/v1/ledger/{vae}/…` routes for the host operations of parts 3a–3d. They run as the session's principal through the request pipeline, with idempotency keys and RFC 9457 problems. The Protocol has no request kinds for them until 1.0-rc9 (R-1).
  3. **Principal context (R-2).** Kernel operations that commit on the caller's behalf (matching, ingestion, close, reopen) forward the whole principal context to their commit, so the commit's policy enforcement applies.
  4. **Findings.** P-1…P-7 (projections) and R-1, R-4…R-6 go into 1.0-rc9 with those of DEC-097 and DEC-099; R-3 (policy enforcement of the ledger reads in the kernel) is taken up by step 8 (protection).
- **Consequences:**
  - Step 3 is complete: FR-LEDG-031, -033 and FR-ANL-021 carried over by DEC-087 are built; every claimed vector passes in memory and on PostgreSQL (`verify/reports/ph2-3/`).
  - The benchmark (`verify/reports/ph2-3e/`) shows reads over all keys 4.5–20 times faster with projections and no gain for a single indexed key; the reference run waits for P-6 (appends read their whole ledger key).
  - Next is step 4 (approvals and work), which opens 1.0-rc9 with the findings; its plan goes to the owner first.
- **Alternatives considered:**
  - Adding UBTP request kinds now was rejected: 1.0-rc8 is frozen (DEC-096).
  - Leaving R-2 to step 8 was rejected: without it the kernel denies these commits under role-based policies.
- **Affects:** FR-LEDG-031, FR-LEDG-033, FR-ANL-021, DSN-DVM-420, DSN-DVM-421, DSN-DVM-423, IF-NOD-025, DEC-087, DEC-098, DEC-099

### DEC-101 — Approvals and work (PH-2 step 4) and BPA 1.0-rc9
- **Date:** 2026-12-12 · **Status:** Accepted
- **Context:** PH-2 step 4 (UBS-PH-2 §11) builds approvals and work in the kernel: deferred commits for `require` decisions, approvals and segregation of duties, tasks and work queues, SLAs and escalation, delegation (CAP-FLOW-04, -05, -08, -09). The formal model of step 2 (DEC-097) and parts 3a–3f (DEC-099, DEC-100) found clauses of the frozen BPA 1.0-rc8 that are ambiguous, inconsistent or unsafe as worded. The owner confirmed the plan with the default suggestions on 2026-12-12, which take the proposed fixes of the reports as the semantic choices.
- **Decision:**
  1. **Parts.** 4a: BPA 1.0-rc9 opened on 1.0-rc8 by the scope rule of DEC-089 (`{base: 1.0-rc8, phase: PH-2}`), with the clause changes, reference model and vectors for findings A-1…A-8 (`verify/models/reports/README.md` §6), L-1…L-12 (`verify/reports/ph2-3/` §3), P-1…P-7 (`verify/reports/ph2-3e/` §4) and R-1, R-4…R-6 (`verify/reports/ph2-3/` §3), each as its report proposes; the design items D-1…D-5, P-5 and those named by A-* are revised with them; superseded vectors are listed (STD-CONF-030). 4b: deferred commits and pending changes in the kernel (STD-TXN-060, DSN-DVM-550…552). 4c: approval requirements, separation of duties re-checked when a pending change is applied, approval evidence (STD-LGS-041…043, DSN-DVM-740…746). 4d: tasks, work queues, SLAs and escalation, delegation (CAP-FLOW-04, -05, -08, -09). 4e: the conformance test claims the clauses, the PostgreSQL run, report `verify/reports/ph2-4/` and records.
  2. **Saga findings.** S-1…S-6 (DEC-097) go into the release candidate of step 6, not into 1.0-rc9.
  3. **Release.** 1.0-rc9 is released at the end of part 4a with notes; the owner signs the tag `bpa-v1.0.0-rc9` on its merge, and the kernel parts 4b–4e implement the frozen text. Defects found in 4b–4e are errata or go into the next candidate.
  4. **Execution.** One AI session writes 4a; then 4b and 4c in sequence and 4d in parallel with them, merged by the coordinating session; each part is committed after `regen_all.sh`, `cargo fmt`, `clippy` and `check_deps.py` pass.
- **Consequences:**
  - The kernel of steps 4–8 implements the corrected clauses; the conformance test takes 1.0-rc9 as the release in implementation.
  - R-3 (policy enforcement of ledger reads) stays with step 8 (DEC-100).
- **Alternatives considered:**
  - Implementing step 4 on the frozen 1.0-rc8 wording and correcting later was rejected: A-1, A-4 and A-5 change the behaviour of deferred commits.
  - One candidate per finding area was rejected: each candidate needs notes and a signed tag.
- **Affects:** STD-TXN-060, STD-VER-021, STD-LGS-041, STD-LGS-042, STD-LGS-043, DSN-DVM-550, DSN-DVM-551, DSN-DVM-552, DSN-DVM-746, DSN-DVM-421, DSN-DVM-423, DSN-DVM-440, FR-LEDG-052, STD-KIND-029, STD-KIND-030, STD-KIND-031, STD-KIND-032, STD-KIND-033, STD-ERR-002, EXIT-2-01, DEC-089, DEC-096, DEC-097, DEC-099, DEC-100

### DEC-102 — PH-2 step 4 complete and dispositions of its findings
- **Date:** 2026-12-18 · **Status:** Accepted
- **Context:** Step 4 (DEC-101) is complete: BPA 1.0-rc9 is released, the kernel implements it, and 1,881 claimed vectors pass in memory and on PostgreSQL with identical outcomes (`verify/reports/ph2-4/`). The step recorded findings B-1…B-10, W-1…W-11, C-1…C-11 and E-1…E-8 with proposed dispositions. The owner confirmed the default suggestions of the step report (`docs/reports/ph2-step4-report-zh.md` §4) on 2026-12-18.
- **Decision:**
  1. **Records, not objects (B-1, W-1).** A pending change is a durable record of the VAE (table `pending_change`), and a delegation is a directory record of the VAE with its revisions (table `delegation`); neither is an object on a branch. DSN-DVM-550 and DSN-DVM-745 are reworded accordingly.
  2. **UBTP deferral (B-6).** A UBTP `mutate` whose decision requires approval stores the pending change and answers with it; the wording of the Protocol clause is corrected in the next release candidate (step 6).
  3. **Duty index (C-1).** The incompatible-duty check gets an index with a migration in step 8 (protection); until then it scans the journals.
  4. **Approval evidence (C-2, C-3).** In the next release candidate the evidence becomes part of the committed content covered by the commit identity and is shown by `commit_record` and `log`.
  5. **Principal directory (C-4).** The Server's identity registry is the single source; it writes the kernel directory of each VAE. Built in step 12 (identity edge) with listing, security-log entries and a route.
  6. **One approval mechanism (C-8).** Change-set approvals are moved onto the approval path of step 4c in step 5 (DSN-DVM-740, FR-FLOW-046).
  7. **Delegation at the commit (C-11).** A delegation is checked again when a pending change is applied, like the incompatible-duty check; clause and vectors in the next release candidate.
  8. **Accepted as built.** The UBTP permission names `period.close`, `ledger.match`, `ledger.ingest`, `restate` and `projection.rebuild` (4a), and the reworded FR-LEDG-052 (D-2).
  9. **Other findings.** The remaining findings keep the target steps of `verify/reports/ph2-4/README.md` §3; the ISO 4217 table is still checked before step 9 (DEC-099).
- **Consequences:**
  - Step 5 (decision tables and rule operations) includes C-8. The next release candidate (step 6) carries B-6, C-2, C-3, C-11 with the saga findings S-1…S-6.
  - The phase notes of DSN-DVM-550 and DSN-DVM-745 that were pending the owner's confirmation are settled.
- **Alternatives considered:**
  - Pending changes as System-kind objects on a branch of their own were rejected: they add commits to an internal branch for every request and give no property the record lacks.
  - Changing the kernel to match the rc9 wording of B-6 was rejected: a UBTP client could then not start an approval.
- **Affects:** DSN-DVM-550, DSN-DVM-745, DSN-DVM-740, DSN-DVM-741, FR-FLOW-046, FR-LEDG-052, STD-TXN-060, STD-LGS-041, STD-LGS-043, STD-PROTO-014, DEC-099, DEC-101

### DEC-103 — Decision tables and rule operations (PH-2 step 5)
- **Date:** 2026-12-18 · **Status:** Accepted
- **Context:** PH-2 step 5 (UBS-PH-2 §11) builds CAP-RULE-04, -06, -07, -08 and CAP-DEV-04. The kernel's rule crate `ubos-rules` evaluates sheets only; there is no decision table, attachment with effective periods, simulation or rule-test code, and `forge simulate` is not implemented. BPA 1.0-rc9 has STD-LGS-040 (decision tables) and STD-LGS-044 (simulation) unclaimed. DEC-102 assigned finding C-8 (change-set approvals on a separate path) to this step. The owner confirmed the plan with the default suggestions on 2026-12-18.
- **Decision:**
  1. **Parts.** 5a: decision tables — compiler, hit policies, no-match and multiple-match outcomes, gap and overlap checks, versions recorded in the rule binding (STD-LGS-040, DSN-DVM-722, DSN-DVM-723, FR-RULE-041…043). 5b: attach and detach with effective periods, time-boxed and scoped attachments (FR-RULE-061…063). 5c: simulation branches, historical simulation, budgets, runs as evidence, live impact, `forge simulate` (STD-LGS-044, DSN-DVM-760…763, FR-RULE-071…074, FR-DEV-041, FR-DEV-042). 5d: rule tests and coverage gating merges (DSN-DVM-764, FR-RULE-081…083), and change-set approvals moved onto the approval path of step 4c (C-8, DSN-DVM-740, FR-FLOW-046). 5e: the conformance test claims STD-LGS-040 and STD-LGS-044, the PostgreSQL run, report `verify/reports/ph2-5/` and records.
  2. **Release.** No new release candidate: the step implements the frozen 1.0-rc9; clause defects found go into the candidate of step 6.
  3. **Scope.** DSN-DVM-724 (DMN interchange) moves to PH-3 with its requirement FR-RULE-044. STD-LGS-050…052 stay with step 8 (protection).
  4. **Execution.** 5a first; then 5b and 5c in parallel AI sessions, 5d after 5b; merged and checked by the coordinating session.
- **Consequences:** The kernel gains the rule operations PH-2 needs for the finance Buks of step 9 (approval thresholds and posting rules as tables).
- **Alternatives considered:** Keeping DMN in PH-2 was rejected: its requirement is a PH-3 Could, and no PH-2 scenario needs it.
- **Affects:** DSN-DVM-722, DSN-DVM-723, DSN-DVM-724, DSN-DVM-740, DSN-DVM-760, DSN-DVM-761, DSN-DVM-762, DSN-DVM-763, DSN-DVM-764, FR-RULE-044, FR-FLOW-046, STD-LGS-040, STD-LGS-044, DEC-102

### DEC-104 — PH-2 step 5 complete and dispositions of its findings
- **Date:** 2026-12-18 · **Status:** Accepted
- **Context:** Step 5 (DEC-103) is complete: decision tables, rule attachments with effective periods, simulation with `forge simulate`, rule tests gating merges, and change-set approvals on the approval path of step 4c. STD-LGS-040, STD-ISA-053 and STD-LGS-044 are claimed; 1,912 claimed vectors pass in memory and on PostgreSQL with identical outcomes (`verify/reports/ph2-5/`). The owner confirmed the default suggestions of the step report (`docs/reports/ph2-step5-report-zh.md` §4) on 2026-12-18.
- **Decision:**
  1. **T-3.** DSN-DVM-722 reads "compiled once per version and evaluated over their rows"; a decision tree remains an optimisation for a measured need.
  2. **T-11.** Sheets and guards may consult a decision table; clause and vectors in the next release candidate (step 6), so the finance Buks of step 9 declare thresholds as tables.
  3. **M-2.** A rule is in attached mode when any attachment names it; no flag on the rule.
  4. **M-3.** Attachment periods stay in dates, like every rule validity of BPA 1.0.
  5. **G-1.** In the next release candidate a change set merged into a protected branch needs by default one approval by a principal who is not a maker; sheets may declare more. The vectors of STD-VER-021 whose outcome changes are superseded there.
  6. **G-10.** Universal sheet blocks (`*`) apply to change sets like to any class; the next release candidate states it in the clause and the notes.
  7. **Other findings.** The remaining findings keep the target steps of `verify/reports/ph2-5/README.md` §3, including the process-identifier defect after a reopen (S5-10) in step 6.
- **Consequences:** Step 6 (durable work) opens the next release candidate with the saga findings S-1…S-6 (DEC-097), B-6, C-2, C-3, C-11 (DEC-102), T-11, G-1, G-10 and the clause items of step 5.
- **Alternatives considered:** An explicit `attached` flag on sheets (M-2) was rejected: it duplicates what the attachments already record and needs a change to `DAT-Sheet`.
- **Affects:** DSN-DVM-722, DSN-DVM-710, DSN-DVM-740, FR-FLOW-046, STD-LGS-020, STD-LGS-040, STD-VER-021, DEC-097, DEC-102, DEC-103

### DEC-105 — Durable work (PH-2 step 6) and BPA 1.0-rc10
- **Date:** 2026-12-18 · **Status:** Accepted
- **Context:** PH-2 step 6 (UBS-PH-2 §11) builds CAP-FLOW-06, -07, CAP-TXN-05, -06 and CAP-EVT-07. The kernel has the outbox and effects after commit, and the partial timers of step 4d; sagas, compensation, workflow instances, event correlation, workflow migration, replay to subscriptions and backfill exist only in the reference model. The clauses STD-TXN-050, -051, -070, -080, -090…092 of 1.0-rc9 are unclaimed. Clause findings are pending from the saga model (S-1…S-6, DEC-097), step 4 (B-6, C-2, C-3, C-11, DEC-102) and step 5 (T-11, G-1, G-10 and the clause items of `verify/reports/ph2-5/` §3, DEC-104). The owner confirmed the plan with the default suggestions on 2026-12-18.
- **Decision:**
  1. **Parts.** 6a: BPA 1.0-rc10 opened on 1.0-rc9 by the scope rule of DEC-089, with the clause changes, reference model and vectors for the pending clause findings, each as its report proposes and as DEC-102 and DEC-104 decided; vectors whose outcome changes are superseded (STD-CONF-030); the saga model is re-checked against the new text. 6b: effects after commit, pre-commit calls recorded and compensable, bulk operations (STD-TXN-050, -051, -070, DSN-DVM-534…536). 6c: sagas with timeouts, compensation and monitoring (STD-TXN-080, DSN-DVM-564…566, DSN-NOD-230). 6d: workflow definitions, instances, event correlation, timers, human tasks, migration and dialogues (STD-TXN-090…092, DSN-DVM-750…753, FR-FLOW-071), with timers written in the flush and claimed under leases (W-2, W-3), due times recomputed on a calendar change (W-4) and the process-identifier defect after a reopen fixed (S5-10). 6e: replay to a subscription, projection backfill and replay safety for external effects (FR-EVT-071…073, IF-DVM-035). 6f: the conformance test moves to 1.0-rc10 and claims the clauses; the PostgreSQL run; report `verify/reports/ph2-6/` and records.
  2. **Release.** 1.0-rc10 is released at the end of part 6a with notes; the owner signs the tag `bpa-v1.0.0-rc10` on its merge; parts 6b–6f implement the frozen text.
  3. **Execution.** 6a first; then 6b and 6d in parallel AI sessions; 6c after 6b, with 6e in parallel; merged and checked by the coordinating session.
- **Consequences:** The kernel of steps 7–9 implements 1.0-rc10; the conformance test takes it as the release in implementation.
- **Alternatives considered:** Deferring the clause findings to the 1.0 release was rejected: sagas (S-1…S-6) and change-set approval (G-1) change kernel behaviour built in this step.
- **Affects:** STD-TXN-050, STD-TXN-051, STD-TXN-070, STD-TXN-080, STD-TXN-090, STD-TXN-091, STD-TXN-092, STD-VER-021, STD-LGS-020, STD-PROTO-014, DSN-DVM-534, DSN-DVM-535, DSN-DVM-536, DSN-DVM-564, DSN-DVM-565, DSN-DVM-566, DSN-DVM-750, DSN-DVM-751, DSN-DVM-752, DSN-DVM-753, DSN-NOD-230, IF-DVM-035, DEC-089, DEC-097, DEC-102, DEC-104

### DEC-106 — PH-2 step 6 complete and dispositions of its findings
- **Date:** 2026-12-21 · **Status:** Accepted
- **Context:** Step 6 (DEC-105) is complete: BPA 1.0-rc10 is released with erratum F-1, and the kernel implements it — calls before commit with compensation, sagas, workflows and timers with leases, replay and backfill, and the rc10 alignment of steps 4 and 5. The conformance test runs on 1.0-rc10; 2,123 claimed vectors pass in memory and on PostgreSQL with identical outcomes (`verify/reports/ph2-6/`). The owner confirmed the default suggestions of the step report (`docs/reports/ph2-step6-report-zh.md` §4) on 2026-12-21.
- **Decision:**
  1. **WF-1.** Timer steps gain a `due` expression (business calendars, recomputed when a calendar changes) in the next release candidate.
  2. **WF-2.** Dialogues (FR-FLOW-071): a clause for a port answering "input required" with a typed form in the next release candidate, then the kernel, before the forms of step 14.
  3. **WF-5.** A workflow step failing three times with the same error suspends its instance and creates an operations task, as jobs do (DEC-076); clause in the next release candidate.
  4. **RP-3.** The journal records the whole trigger, and every journal replay restores it; clause and vectors in the next release candidate.
  5. **RP-9.** The kernel outbox is the authority for replay; the node's event log is a copy, and replay beyond its retention falls back to the outbox (step 12).
  6. **`ask.model` in replays.** Model calls in replayed deliveries are suppressed by default, like connector calls, unless the subscription allows effects (step 12).
  7. **Accepted as built.** The permission names of 1.0-rc10 (`change.approve`, `delegation.give`, `workflow.start`, `event.deliver`, `task.complete`, `rule.test`); G-1 without an opt-out (a single-principal VAE uses unprotected branches or a second principal); simulation re-runs at the recorded `now` (the window-start option stays with step 16, G-8); the applying process takes the next sequential identifier, kept as `applying_process` (AL-8), added to `DAT-PendingChange` in the next release candidate.
  8. **Other findings.** The remaining findings keep the target steps of `verify/reports/ph2-6/README.md` §3.
- **Consequences:** The next release candidate carries WF-1, WF-2, WF-5, RP-3, AL-8 with the clause findings of step 6. The owner signs `bpa-v1.0.0-rc10`, which freezes it.
- **Alternatives considered:** An opt-out of G-1 for single-principal VAEs was rejected: it removes what a protected branch guarantees.
- **Affects:** STD-TXN-060, STD-TXN-091, STD-CTX-012, FR-FLOW-063, FR-FLOW-071, FR-EVT-073, DSN-DVM-551, DSN-DVM-735, DSN-DVM-751, DSN-NOD-206, DEC-076, DEC-104, DEC-105

### DEC-107 — Models and packages (PH-2 step 7) and BPA 1.0-rc11
- **Date:** 2026-12-22 · **Status:** Accepted (parts 7c, 7d and 7e trimmed by DEC-108)
- **Context:** PH-2 step 7 (UBS-PH-2 §11) builds schema evolution and lenses, the base ontology, model export and the Buk package lifecycle (CAP-MODEL-08, -09, -10, CAP-PKG-01…07), and `forge new` and `forge pack` (FR-DEV-011, DEC-087). BPA 1.0-rc10 has STD-CLS-050, -060, -061, -062 (lenses) unclaimed and almost no clauses for Buk packages; the kernel has only the PH-1 genesis Buk. Clause findings decided for the next release candidate by DEC-106 (WF-1, WF-2, WF-5, RP-3, AL-8) and the clause findings of step 6 have no step yet. The owner confirmed the plan with the default suggestions on 2026-12-22.
- **Decision:**
  1. **Parts.** 7a: BPA 1.0-rc11 opened on 1.0-rc10 by the scope rule of DEC-089, with the clause findings of DEC-106 and of `verify/reports/ph2-6/` §3, and new clauses for Buk packages — format and manifest, dependencies and lock, installation, upgrade with migrations and rollback, removal, verification and signing; reference model and vectors; superseded vectors listed (STD-CONF-030). 7b: schema evolution and lenses in the kernel (STD-CLS-050, -060…062, DSN-DVM-108, -120…124, FR-MODEL-081…087). 7c: the Buk lifecycle in the kernel and the Server (FR-PKG-011…063, -073, DSN-FRG-301…308), including genesis upgrades. 7d: `forge new`, `pack`, `sign`, `verify` (FR-DEV-011), the base ontology as a Buk that evolves (FR-MODEL-091…094), OpenAPI export (FR-MODEL-103). 7e: the kernel items of the rc11 findings — `due` timers, the poison policy, the whole trigger in the journal with every replay restoring it, dialogues. 7f: the conformance test moves to 1.0-rc11 and claims the clauses; the PostgreSQL run; report `verify/reports/ph2-7/` and records.
  2. **Release.** 1.0-rc11 is released at the end of part 7a with notes; the owner signs `bpa-v1.0.0-rc11` on its merge; parts 7b–7f implement the frozen text.
  3. **Scope.** FR-MODEL-104 (graph export, Could) moves to PH-3. CAP-MODEL-10 keeps PH-1 in the capability map: the map gives the phase in which a capability starts (reflection was built in PH-1), and its PH-2 requirements are built here.
  4. **Execution.** 7a first; then 7b and 7c in parallel AI sessions; 7d after 7c, with 7e in parallel; merged and checked by the coordinating session.
- **Consequences:** The finance Buks of step 9 are installed, upgraded and verified as packages on the lifecycle of this step.
- **Alternatives considered:** Leaving the clause findings of DEC-106 to the 1.0 release was rejected: dialogues are needed before the forms of step 14, and the poison policy and the journal trigger change kernel behaviour.
- **Affects:** STD-CLS-050, STD-CLS-060, STD-CLS-061, STD-CLS-062, FR-MODEL-081, FR-MODEL-091, FR-MODEL-094, FR-MODEL-103, FR-MODEL-104, FR-PKG-011, FR-PKG-073, FR-DEV-011, DSN-DVM-120, DSN-FRG-301, DEC-087, DEC-089, DEC-106

### DEC-108 — PH-2 re-planned around a leave-request system; finance and steps 8–20 move to PH-3
- **Date:** 2026-12-22 · **Status:** Accepted
- **Context:** PH-2 (UBS-PH-2, DEC-085) was to deliver the Basic Finance Buk on an HA Server with a Web Workspace, Studio and Bridge in steps 0–20. Steps 0–6 are done and step 7 is open with BPA 1.0-rc11 released as a candidate (part 7a, DEC-107). The development has taken too long. The owner decided on 2026-12-22 that PH-2 no longer builds the Basic Finance system: a very small leave-request system is enough to validate the kernel end to end. An expense-claim system was considered first and found still too large.
- **Decision:**
  1. **The leave-request system.** PH-2 builds the `leave` Buk. Classes (4): Employee (name, department, manager), LeaveType (annual, sick), the leave balance kept by double entry in days (the ledger in units, not money), LeaveRequest (from, to, days, type, status). Behaviour: a request is rejected when the balance is insufficient; a decision table picks the approvers — up to 3 days the manager, more than 3 days also the department head — and segregation of duties applies (no self-approval); an unapproved request escalates after 2 business days (business calendar, `due` timer); approval posts the deduction and cancelling reverses it (compensation); the annual entitlement is granted at the start of each year with a year-end carry-over (periods, scheduled job); a later Buk version adds a field to LeaveRequest and old data stays readable (lens, package upgrade). Delivery is through the API and the Forge commands with a demonstration script; a page generated from the model is optional, decided in the step 22 plan, and defaults to none. The leave system does not exercise currencies, attachments or external payment; the conformance vectors cover those kernel features.
  2. **Finance.** The `finance` Buk and the PH-2 part of the comparison with the owner's Java system (DEC-026) are dropped from PH-2 and follow in PH-3. `docs/finance-requirements/` stays frozen at `fin-req-v1.0`, unchanged (DEC-029).
  3. **Step 7 is trimmed** (amends DEC-107). 7b (lenses) is unchanged. 7c builds the archive, the resolver, the installation record, install, upgrade, rollback and removal with their gates and verification (STD-PKG-001…023, -030, -031, -040, -050); STD-PKG-024 (required configuration), STD-PKG-032 (genesis upgrades), STD-PKG-041 (deprecation) and STD-PKG-051 (verified Buks on protected lines) are deferred to PH-3. 7d builds `forge new`, `pack`, `sign` and `verify` only; the base ontology as a Buk (FR-MODEL-094, with FR-MODEL-091…093) and OpenAPI export (FR-MODEL-103) go to PH-3. 7e builds `due` timers, the poison policy (STD-TXN-093) and every 1.0-rc11 change to a clause the kernel already claims, so that 7f can claim 1.0-rc11 without regressions; dialogues (STD-ISA-101, FR-FLOW-071) and replayed deliveries (STD-TXN-052) go to PH-3. 7f (claims and records) is unchanged.
  4. **Steps 8–20 are deferred to PH-3.** Their rows in UBS-PH-2 §11 are kept with their numbers and marked; step 20 is replaced by step 23. A finding that an earlier report or decision routed to one of these steps (for example "step 8", "step 12", "step 13", "step 16" in `verify/reports/ph2-*/`, DEC-102, DEC-104, DEC-106) is due in PH-3; the reports are not edited.
  5. **New steps.** 21 — leave requirements: requirement items of a new functional domain `LEAVE` (prefix FR-LEAVE, with its capabilities, registered in the capability map and in the checker when the items are written), a leave scenario family in the free range SCN-6xx (numbers from 601), a sample organisation of about 12 employees with one year of activity, and expected results (balances); the requirements live in the system volume and the plan is confirmed by the owner. 22 — the `leave` Buk and the demonstration script. 23 — acceptance: the scenarios in memory and on PostgreSQL, traceability, the PH-1 regression and the PH-2 acceptance decision.
  6. **Exit criteria.** Kept: EXIT-2-02 (met), EXIT-2-15. Deferred to PH-3 with their IDs: EXIT-2-01 (BPA 1.0 final also moves to PH-3), EXIT-2-05, -06, -07, -08, -09, -10, -11, -14. Withdrawn: EXIT-2-04 (finance-specific; replaced by EXIT-2-21), EXIT-2-16, -17, -18 (the `finance` Buk is not built in PH-2), EXIT-2-19 (no PH-2 comparison). New: EXIT-2-20 — every vector the kernel claims of the latest release candidate passes in memory and on PostgreSQL with identical outcomes; EXIT-2-21 — the `leave` Buk is installed, upgraded with a lens and verified by Forge, the leave scenarios pass on PostgreSQL, the balances equal the expected results, and the kernel holds 0 lines of leave-specific code.
  7. **Phase moves.** Every PH-2 requirement, design, scenario and verification item that was neither built or verified in steps 0–6 nor needed by the trimmed step 7 or by steps 21–23 moves to PH-3 with a phase note naming this decision: 169 FR, 54 NR (all PH-2 NR items: their benchmarks, HA, security, usability and accessibility checks belong to the deferred exits), 16 CR (all PH-2 CR items: their evidence follows the production edge and the finance package), 167 DSN, 17 scenarios (SCN-012…016, SCN-405, SCN-406, SCN-501…510) and 14 verification items (VER-CONF-8405, VER-SCN-2000, -2200, -2700, -2701, VER-BENCH-0200, -2100, VER-FAULT-2100, -2101, VER-SEC-2900, VER-USE-2000, -2001, VER-INSP-5000, -9506). 101 FR, 64 DSN and 20 verification items stay in PH-2. An unclear item stays in PH-2 only where a built module or a claimed clause covers it. 49 capabilities whose PH-2 Must requirements all moved carry PH-3 in the capability map. Interfaces and standard clauses have no phase field and are unchanged.
  8. **Verification.** The suite SUITE-PH2-LEAVE and the items VER-CONF-8421 (EXIT-2-20) and VER-SCN-2300 (EXIT-2-21) are added; VER-INSP-0002 (purity of the kernel) supports EXIT-2-21; SUITE-PH2-FINANCE keeps its name and moves to PH-3. New metrics MET-BIZ-005, MET-BIZ-006, MET-QUAL-022, MET-QUAL-023; new risks RSK-028 and RSK-029; RSK-020, -021, -024, -026 and -027 are deferred to PH-3 with their subjects.
- **Owner confirmation (2026-12-22):** the owner accepted the default suggestions on the points the re-planning added: the scope rule of 1.0-rc11 counts requirements in their phase before DEC-108 (`standard/tools/bpa/scope.py`, released files unchanged); FR-MODEL-091…093, every NR and CR item, SCN-012 and SCN-014 move to PH-3 with the rest; PH-3 is re-baselined by a decision before it starts.
- **Consequences:**
  - UBS-PH-2 is rewritten (title, goal and outcomes, systems, verification plan, metrics, exit criteria, risks, steps); `docs/reports/ph2-plan-zh.md` follows it. Goal G2 keeps its wording with a phase note: PH-2 gives its first evidence with the `leave` Buk, the finance measure is met in PH-3.
  - PH-3 receives the scope of steps 8–20 and the deferred exits; UBS-PH-3 carries a phase note, and a decision re-baselines it before PH-3 starts (RSK-029). The withdrawn finance exits are not reused, so PH-3 writes its own exit criteria for the `finance` Buk, its migration and its workbench.
  - The PH-2 scenario list is empty until step 21 defines the leave scenarios; no PH-2 item refers to a scenario of another phase as its acceptance.
  - STD-VER-082 (upstream change detection) is not claimed in PH-2: its requirement FR-VER-086 and design item DSN-DVM-263 move to PH-3. SCN-014 (schema evolution with a lens) moves to PH-3; in PH-2 the lens clauses are verified by their vectors and by the upgrade of the `leave` Buk.
  - BPA 1.0-rc11 keeps the scope it was released with (DEC-107): five of its clauses (STD-ISA-101, STD-PKG-024, -032, -041, -051) now satisfy only PH-3 requirements, stay in the candidate and are not claimed by the kernel in PH-2. The scope rule of the release build (`standard/tools/bpa/scope.py`, DEC-089) reads the phase a requirement had before this decision for 1.0-rc11; no released file changes.
  - No external party is needed for PH-2 (accounting reviewer, HA environment, usability participants, auditors and the penetration-test vendor move to PH-3).
- **Alternatives considered:**
  - Continuing with the Basic Finance Buk was rejected by the owner: too long before anything usable exists.
  - An expense-claim system was rejected as still too large (currencies, attachments, external payment).
  - Validating the kernel by vectors alone, without any Buk, was rejected: goal G2 needs an application that is installed, upgraded and run as a package.
  - Renumbering the remaining steps was rejected: decisions, reports and findings cite the step numbers.
- **Affects:** UBS-PH-2, UBS-PH-3, UBS-PH-00, UBS-REQ-01, UBS-REQ-03, UBS-VER-04, UBS-VER-12, EXIT-2-01, EXIT-2-04, EXIT-2-05, EXIT-2-14, EXIT-2-15, EXIT-2-16, EXIT-2-19, EXIT-2-20, EXIT-2-21, SCN-012, SCN-014, SCN-501, SCN-510, FR-MODEL-094, FR-MODEL-103, FR-FLOW-071, FR-PKG-034, FR-PKG-073, STD-PKG-024, STD-PKG-032, STD-PKG-041, STD-PKG-051, STD-ISA-101, STD-TXN-052, STD-TXN-093, VER-CONF-8421, VER-SCN-2300, VER-INSP-0002, MET-BIZ-005, MET-BIZ-006, MET-QUAL-022, MET-QUAL-023, RSK-020, RSK-028, RSK-029, DEC-022, DEC-026, DEC-029, DEC-085, DEC-107

### DEC-109 — PH-2 step 7 complete and dispositions of its findings
- **Date:** 2026-12-22 · **Status:** Accepted
- **Context:** Step 7 (DEC-107, trimmed by DEC-108) is complete: BPA 1.0-rc11 is released; the kernel builds schema evolution and lenses, the Buk lifecycle, `due` timers, the poison policy and the rc11 alignment; Forge builds `new`, `pack`, `sign` and `verify`. The conformance test claims 1.0-rc11; 2,349 claimed vectors pass in memory and on PostgreSQL (`verify/reports/ph2-7/`). The owner confirmed the default suggestions of the step report (`docs/reports/ph2-step7-report-zh.md` §4) on 2026-12-22.
- **Decision:**
  1. **LN-1, PK-7, FG-8.** Class declarations stay VAE-wide; the next release candidate states it in the clause.
  2. **LN-3.** Lenses on `query`, `history` and the other reads: clause in the next release candidate, kernel in PH-3; the leave upgrade is shown through `read`.
  3. **PK-5.** The merge check of verified Buks on protected lines (STD-PKG-051) is built in PH-3, as a precondition of any production `main`.
  4. **PK-12.** The Server computes the grants of a package operation in PH-3, with its package routes.
  5. **FG-3, PK-11.** `buk_verify` takes an explicit signer in step 22.
  6. **K11-3.** The ABI catalogue is a vocabulary, not a claim of support; stated in the next release candidate.
  7. **K11-5.** A business time zone in the next release candidate; the leave sample organisation uses UTC, stated in step 21.
  8. **K11-1.** `<seq>` of a compensation key is the number of the call; stated in the next release candidate.
  9. **Next release candidate.** 1.0-rc12 is not opened before step 22; it opens with PH-3 unless step 22 meets a gap it cannot work around (RSK-028).
  10. **K11-13.** The whole trigger of a process is stored on PostgreSQL in step 22, so that the rerun of step 23 is identical for every vector file.
  11. **Other findings** keep the targets of `verify/reports/ph2-7/README.md`.
- **Consequences:** Step 21 (leave requirements) starts. The owner signs `bpa-v1.0.0-rc11`, which freezes it.
- **Alternatives considered:** Opening rc12 now was rejected: none of the findings blocks the leave system.
- **Affects:** STD-CLS-050, STD-PKG-051, STD-TXN-051, STD-TXN-052, STD-ISA-101, FR-PKG-061, DSN-FRG-305, EXIT-2-20, EXIT-2-21, DEC-107, DEC-108

### DEC-110 — Leave requirements (PH-2 step 21): rules, scenarios, sample organisation and expected results
- **Date:** 2026-12-22 · **Status:** Accepted (plan, and on 2026-12-22 the drafted requirements and the choices of item 3 with the default suggestions)
- **Context:** DEC-108 re-planned PH-2 around a small leave-request system and left its requirements, scenarios (SCN-6xx), sample organisation and expected results to step 21; DEC-109 started the step and fixed UTC for the sample organisation (K11-5). The owner confirmed the plan of step 21 with the default suggestions on 2026-12-22.
- **Decision:**
  1. **Requirements.** `LEAVE` is an application domain: its capabilities CAP-LEAVE-01…05 and its 16 requirements FR-LEAVE-011…052 (UBS-REQ-05-20, all PH-2, 15 Must and 1 Should, Origin NEW) are business requirements of the `leave` Buk, written implementation-neutral; only FR-LEAVE-051 names a platform mechanism (the upgrade with a lens). The numbers follow the capability rule of UBS-REQ-03 §0 (FR-LEAVE-011, not -001). Their **Systems** field names the systems that run them; no system chapter gains a design item (MET-BIZ-005). An informative field **Relies on** names the platform requirements each one is built from. The domain is registered in the checker, the writing rules, the capability map and the allocation.
  2. **Business rules confirmed by the owner.** Annual leave 15 days a year with at most 5 carried over; sick leave 10 days with none carried over. Requests in whole days, counted in business days: Monday to Friday except the holiday table; time zone UTC. A request is refused when the balance is insufficient at submission. Up to 3 days the manager approves; more than 3 days the manager and then the department head; a manager's request goes to the department head, a department head's request to the designated HR approver; nobody approves their own request. A step not decided within 2 business days escalates to the next approver. Approval deducts the days in a ledger in days; cancelling an approved request whose first day is in the future reverses the deduction; rejection and cancellation before approval deduct nothing. The grant is posted on 1 January and the carry-over at the year end. Version 1.1 of the package adds `reason_code` (default `none`) to the request, and requests written before stay readable.
  3. **Choices made in writing the rules** (recommended defaults, listed for the owner in `docs/reports/ph2-step21-leave-requirements-zh.md` §5):
     - the available balance is the balance minus the days of the employee's pending requests of the same leave type, so that two pending requests cannot overdraw it (FR-LEAVE-033);
     - a request lies within the calendar year of its submission (`invalid_period` otherwise); the year-end close first rejects the requests still pending (`year_end`), then posts the lapse (FR-LEAVE-032, -023);
     - the carry-over limit applies to the whole balance at the year end; days carried over do not expire separately;
     - the deduction is dated on the day of the final approval, the reversal on the day of the cancellation; a cancellation returns all days; only the requester cancels; "in the future" means the first day is after the date of cancellation (FR-LEAVE-034, -043);
     - the approver ladder of a requester is manager, department head, HR approver, without the requester and without repetition; it gives both the approval steps and the escalation path; a manager's request of more than 3 days needs the department head only; the HR approver is not a department head, and the HR approver's own request goes to the head of his department (FR-LEAVE-011, -041);
     - a step is due at the end of the second business day after its assignment and escalates at the start of the next calendar day; the step is reassigned, the earlier approver can no longer decide; an approver higher on the ladder decides once for the earlier steps; with nobody left on the ladder the step stays (FR-LEAVE-044);
     - every posting has two sides (the employee's balance and an account of the leave type) and no balance becomes negative (FR-LEAVE-021);
     - not in the system: half days, entitlements pro rata for joiners and leavers, a check of overlapping requests, a limit on requests for past days.
  4. **Scenarios.** SCN-601…608 (UBS-REQ-04-07): approval by the manager, insufficient balance, two approvals above 3 days, self-approval refused, escalation after 2 business days, cancellation with reversal, annual grant and carry-over, package upgrade with old requests read. Each names requests of the sample organisation.
  5. **Sample organisation and expected results.** `buks/leave/sample/` (the first content of the top-level folder `buks/`): Harbor Lane Studio with 3 departments (Engineering, Sales, People) and 12 employees — a head, a manager and two staff per department — the HR approver Jonas Berg (E10, the manager of People); a holiday table of 8 days for 2027; opening balances of 1 January 2027; 45 requests of 2027 (32 approved, 4 rejected, 6 refused at submission, 3 cancelled; 5 escalations; version 1.1 from 2027-07-01). The independent script `tools/expected.py` (Python standard library, no code shared with an implementation) writes `expected-balances.csv` (24 balances at 12 month ends, days lapsed, days carried over), `expected-requests.csv` and `expected-ledger.csv`; these are generated files. `docs/tools/regen_all.sh` runs its `--check`, which fails on a stale output, on an outcome that differs from the `expect` value of the source data, or on a balance that does not tie out. Events of the sample carry dates, not times; the order within a day is fixed in the folder's `README.md`.
  6. **Verification.** VER-SCN-2300 verifies FR-LEAVE-011…052 and compares balances, request outcomes and ledger entries with the expected results; the placeholders "SCN-6xx" and "FR-LEAVE" of DEC-108 are replaced in UBS-PH-2, UBS-REQ-04, UBS-VER-03, UBS-VER-04 and UBS-VER-12.
- **Consequences:**
  - The volume holds 225 capabilities in 31 domains, 816 FR and 75 scenarios; PH-2 holds 117 FR and 8 scenarios with 0 Must gaps.
  - Step 22 builds the `leave` Buk in `buks/leave/` against these requirements and replays the sample year with a controlled clock; a rule it cannot build from kernel features is raised as a finding (RSK-028), not changed silently.
  - A change of a rule after the owner's confirmation changes the source data or the script and regenerates the expected results in the same commit.
  - The generated files of `buks/leave/sample/` join the list of files never edited by hand; `CLAUDE.md` rule 6 is extended when the owner confirms.
- **Alternatives considered:**
  - Checking the balance again at approval instead of reserving pending days was rejected: the approver would meet a refusal caused by another request.
  - Keeping the leave requirements outside the system volume, as the finance requirements are, was rejected by DEC-108: they are small and are traced by the same tools.
  - Escalating by notification only, leaving the step with the late approver, was rejected: the owner's rule moves the request to the next approver.
  - Timestamps in the sample data were rejected: whole days in UTC keep the expected results free of time-zone and clock questions (DEC-109, K11-5).
- **Affects:** UBS-REQ-03, UBS-REQ-04, UBS-REQ-04-07, UBS-REQ-05, UBS-REQ-05-20, UBS-ARC-08, UBS-META-01, UBS-PH-2, UBS-VER-03, UBS-VER-04, UBS-VER-12, CAP-LEAVE-01, CAP-LEAVE-05, FR-LEAVE-011, FR-LEAVE-052, SCN-601, SCN-608, VER-SCN-2300, EXIT-2-21, MET-BIZ-005, MET-BIZ-006, RSK-028, DEC-108, DEC-109

### DEC-111 — The leave Buk and its demonstration (PH-2 step 22)
- **Date:** 2026-12-22 · **Status:** Accepted
- **Context:** Step 21 (DEC-110) defined the leave requirements FR-LEAVE-011…052, the scenarios SCN-601…608 and the sample organisation with expected results in `buks/leave/sample/`. Step 22 builds the `leave` Buk and shows it working end to end (EXIT-2-21). The owner confirmed the plan with the default suggestions on 2026-12-22.
- **Decision:**
  1. **22a — the Buk.** `buks/leave/` is a Forge project: employees, leave types and policy, the leave request, the leave ledger in days, the approver ladder as a decision table, segregation of duties, the workflow with `due` timers for escalation after 2 business days, the annual grant and the year-end close as scheduled work, and the reversal on cancellation. Version 1.1 adds `reason_code` through a lens. Both versions pass `forge check`, `test`, `pack`, `sign` and `verify`.
  2. **22b — generic kernel and Server items**, in parallel with 22a: the explicit signer of `buk_verify` (DEC-109 item 5); the whole trigger of a process stored on PostgreSQL (DEC-109 item 10); Server routes to verify, install and upgrade a Buk; the test clock of the node (DEC-079) usable by the demonstration. A kernel gap met by 22a is closed only by a generic feature and recorded as a finding; the kernel holds no leave-specific code (EXIT-2-21).
  3. **22c — the demonstration.** `buks/leave/demo/` runs with one command: start a Server, verify and install 1.0, load the organisation and the calendar, advance the clock through 2027 and submit, decide and cancel the 45 requests, upgrade to 1.1 on 2027-07-01, close the year, and compare request outcomes, ledger entries and balances with `buks/leave/sample/expected-*.csv`; in memory and on PostgreSQL.
  4. **22d — report and records**; findings go to the owner.
  5. **Not built:** a page for the Buk (DEC-108 default); the protected-line check and Server-computed grants (PH-3, DEC-109).
- **Consequences:** Step 23 (acceptance) reruns the demonstration and the conformance runs.
- **Alternatives considered:** Driving the demonstration in-process without the Server was rejected: EXIT-2-21 requires the API.
- **Affects:** FR-LEAVE-011, FR-LEAVE-051, SCN-601, SCN-608, EXIT-2-21, VER-SCN-2300, DEC-079, DEC-108, DEC-109, DEC-110

### DEC-112 — PH-2 step 22 complete and dispositions of its findings
- **Date:** 2026-12-22 · **Status:** Accepted
- **Context:** Step 22 (DEC-111) is complete: the `leave` Buk 1.0 and 1.1 build, test, pack, sign and verify; the Server has package routes and runs due work on the test clock; the demonstration `buks/leave/demo/run.py` replays 2027 through the API and equals the expected results on both backends (45 requests, 90 ledger entries, 24 balance rows; `verify/reports/ph2-22/`). No leave-specific code is in the kernel. The owner confirmed the default suggestions of the step report (`docs/reports/ph2-step22-report-zh.md` §4) on 2026-12-22.
- **Decision:**
  1. **Nothing is fixed before the PH-2 acceptance.** No finding changes a result of the demonstration, and the Buk works around each.
  2. **Next release candidate (1.0-rc12, opened with PH-3 by DEC-109), then the kernel in PH-3:** LV-1 (shipped scenarios run on an isolated sandbox with their own clock, a principal per step and references between steps); DM-1 (the verification record names the previous version and the dependencies, checked on protected lines; a precondition of production use with PK-5); LV-5 (approvers derived from object data, reassignment of a pending change, `ctx.principal` in guards); LV-10 (logic reads a ledger balance); LV-6, LV-7, LV-8 (workflow target as an expression, starting a workflow from logic, calls within an asset, typed parameters and `date(text)`); DM-2, DM-3, LV-13 (schedule parameters, `close_period` callable from logic or a schedule, schedules as a Buk item kind); LV-2 (authority-relative URIs); the context member naming the port of a write (LV-12).
  3. **PH-3:** grants computed from the policy set (DM-7, PK-12, LV-12, with DEC-109 item 4); the `dev` preset stays unrestricted in PH-2. The step-7 items FG-6, FG-11, K11-3 (message) and K11-4, proposed for step 22 but outside DEC-111, also go to PH-3.
  4. **Step 23** renames the two non-functional mentions of `leave` in `crates/` (a doc-comment example in `crates/ubos-forge/src/pack.rs`, the fixture Buk of `crates/ubos-forge/tests/buk.rs`) before the purity inspection VER-INSP-0002.
  5. **Other findings** keep the targets of `verify/reports/ph2-22/README.md`.
- **Consequences:** The acceptance record of step 23 states the four limits of the demonstration: the Buk's approvals are its own port logic (LV-5), the `dev` preset is unrestricted (DM-7), the Buk keeps balance objects beside the ledger (LV-10), lists are not lensed (DM-5).
- **Alternatives considered:** Fixing DM-1 and LV-1 before the acceptance was rejected: both change rc11 schemas, which DEC-109 keeps for the next release candidate.
- **Affects:** EXIT-2-21, VER-INSP-0002, VER-SCN-2300, STD-PKG-050, STD-PKG-051, DEC-109, DEC-111

### DEC-113 — PH-2 acceptance (step 23)
- **Date:** 2026-12-22 · **Status:** Accepted
- **Context:** Steps 0–7, 21 and 22 of the re-planned PH-2 (DEC-108) are complete. Step 23 shows the exit criteria EXIT-2-02, -15, -20 and -21 with signed evidence and prepares the owner's acceptance decision. The owner confirmed the plan with the default suggestions on 2026-12-22.
- **Decision:**
  1. **23a — reruns** with the release build, signed and kept in `verify/reports/ph2-23/`: the two non-functional mentions of `leave` in `crates/` renamed first (DEC-112 item 4); the leave demonstration in memory and on PostgreSQL; the full conformance runs of 1.0-rc11 on both backends; the workspace tests and the ledger suite on both backends; the PH-1 regression (Server scenarios, operations suite, node suites); the CI-bound checks of the formal models.
  2. **23b — inspection records:** VER-INSP-0002 (no leave-specific code in `crates/`); the result per scenario SCN-601…608; the traceability report of every PH-2 Must requirement with a passing verification item, listing items whose evidence is incomplete.
  3. **23c — acceptance report:** the exit criteria with evidence, the four limits of the demonstration (DEC-112), the content deferred to PH-3, and a Chinese report for the owner's acceptance decision.
  4. **After the decision:** a decision record closes PH-2; PH-3 is re-baselined by a decision before it starts (DEC-108).
- **Consequences:** The acceptance decision is the owner's; the coordinating session prepares it.
- **Alternatives considered:** —
- **Affects:** EXIT-2-02, EXIT-2-15, EXIT-2-20, EXIT-2-21, VER-INSP-0002, VER-SCN-2300, VER-CONF-8421, DEC-108, DEC-112

### DEC-114 — PH-2 closing round 23d
- **Date:** 2026-12-22 · **Status:** Accepted
- **Context:** Step 23 (DEC-113) is done in parts 23a–23c. EXIT-2-02, -20 and -21 are met. EXIT-2-15 is not met: the traceability report `verify/reports/ph2-23/traceability.md` lists 13 Must and 6 Should requirements of PH-2 with incomplete evidence (finding AC-5), and the PH-1 scenario SCN-004 fails over UBTP (AC-2). The acceptance report (`docs/reports/ph2-acceptance-report-zh.md` §4) proposed a short closing round for the findings AC-1 … AC-5 before the acceptance decision. The owner confirmed its default suggestions on 2026-12-22.
- **Decision:**
  1. **AC-5, group 2a — the verification method.** Seven Must requirements have passing kernel evidence, but state a finance or fund scenario that is deferred (DEC-022, DEC-108), or have a record gap: FR-LEDG-062, FR-LEDG-072, FR-TIME-042, FR-TIME-043, FR-TIME-044, FR-FILE-011, FR-FLOW-046. Their **Verification** field states the method used in PH-2, CONF (FR-FILE-011 already stated it), and a phase note names what stays open: the scenario part stays with the finance scenarios in PH-3 (VER-SCN-2000); for FR-LEDG-072 also breaks as tasks with age, owner and resolution code; for FR-TIME-042 the property test; for FR-TIME-044 the read of the original result with `time=` after the merge of the correction branch; for FR-FLOW-046 the comparison with agent change-set reviews. A verification item names each of them with passing evidence: the new VER-CONF-8437 (close artefacts, breaks of a matching run, impact sets, restatement: the claimed vectors of STD-KIND-026, -027, -028, STD-TIME-031, -042 and three cases of the ledger suite) and VER-CONF-8438 (FR-FILE-011, the case `file_versions` of step 0b-2), and the existing VER-CONF-8416 (FR-FLOW-046). The evidence is that of the signed reruns of step 23a; nothing is re-run for it.
  2. **AC-5, group 2c — moved to PH-3.** Three Must requirements need content of PH-3 and move with a phase note: FR-ANL-023 (the benchmark and fault environment), FR-FLOW-054 (the Web Workspace), FR-PKG-032 (grants computed from policies, PK-12; one of the four limits of DEC-112).
  3. **Should requirements — moved to PH-3.** FR-EVT-053, FR-FLOW-083, FR-LEDG-063, FR-MODEL-087, FR-TIME-045 and FR-TXN-064 move with a phase note, each for the reason the traceability report gave.
  4. **AC-5, group 2b — small tests.** FR-PKG-044 (a scenario that rolls an upgrade back), FR-TXN-061 (a fault test of sagas) and FR-FLOW-062 (a workflow instance that recovers after a crash) get their tests in 23d, with the existing fault harness. The requirements are unchanged.
  5. **AC-1, AC-2, AC-4 — fixed in 23d.** The demonstration asserts that old data is unchanged after the upgrade (SCN-608, AC-1). The scenario runner takes a principal per step, so that SCN-004 passes over UBTP and the PH-1 regression is whole again (AC-2; the direction of LV-1). The storage errors `outbox_effect` in the logs of the events and jobs suites are explained and removed: the tests are isolated from each other when the cause is a tenant left in the shared test database, and a defect is fixed when it is one (AC-4).
  6. **AC-3 — CI.** The workflow `ci.yml` also runs on pushes to the working branches `claude/**`; `main` and pull requests are kept.
  7. **Scope of released standards.** A move by this decision does not change the scope of a released candidate: for 1.0-rc11 the scope rule counts a requirement in the phase it had before DEC-108 and every later decision (`standard/tools/bpa/scope.py`, `SCOPED_BEFORE`), so the phase notes "Moved from PH-2 to PH-3 by DEC-114" are read like those of DEC-108 and the release build is byte-identical.
  8. **After 23d** the affected reruns are repeated, the traceability report is regenerated and the owner decides the acceptance of PH-2 (DEC-113 item 4).
- **Consequences:**
  - PH-2 holds 108 FR (92 kernel, 16 FR-LEAVE): 103 Must and 5 Should. With the records of this decision 100 Must requirements have passing evidence; FR-PKG-044, FR-TXN-061 and FR-FLOW-062 stay incomplete until their tests pass. No Should requirement of PH-2 has incomplete evidence.
  - The nine moved requirements keep their IDs, design items, interfaces and clauses. The design items and the verification items that name them (VER-CONF-8411, -8418, -8423, -8427) are unchanged: the kernel parts built in PH-2 stay verified there, and the moved requirements are verified by their stated methods in PH-3. The re-baseline of PH-3 (DEC-108) includes them.
  - VER-INSP-9501 is repeated after 23d; its pass criterion is met when the list of the traceability report is empty and the PH-1 regression passes.
  - The acceptance record states the changed methods beside the four limits of DEC-112: the seven requirements of item 1 are verified in PH-2 by conformance tests, not by a business scenario.
- **Alternatives considered:**
  - Building the fund and finance scenarios in PH-2 was rejected: DEC-108 moved the finance package to PH-3.
  - Accepting PH-2 with the 13 requirements listed as exceptions was rejected: EXIT-2-15 asks for an empty list, and each item has a disposition that closes it.
  - Moving the seven requirements of item 1 to PH-3 was rejected: their kernel parts are built in PH-2 and pass there.
- **Affects:** EXIT-2-15, FR-LEDG-062, FR-LEDG-072, FR-TIME-042, FR-TIME-043, FR-TIME-044, FR-FILE-011, FR-FLOW-046, FR-ANL-023, FR-FLOW-054, FR-PKG-032, FR-EVT-053, FR-FLOW-083, FR-LEDG-063, FR-MODEL-087, FR-TIME-045, FR-TXN-064, FR-PKG-044, FR-TXN-061, FR-FLOW-062, VER-CONF-8416, VER-CONF-8437, VER-CONF-8438, VER-SCN-2000, VER-INSP-9501, SCN-004, SCN-608, UBS-PH-2, UBS-VER-12, DEC-108, DEC-112, DEC-113

### DEC-115 — PH-2 accepted
- **Date:** 2026-12-22 · **Status:** Accepted
- **Context:** Step 23 (DEC-113) and its closing round 23d (DEC-114) are complete (`verify/reports/ph2-23/`, `docs/reports/ph2-acceptance-report-zh.md`). EXIT-2-02: the formal models of approvals and sagas checked with 0 violations (step 2; CI-bound re-check 8 of 8). EXIT-2-15: 103 of 103 PH-2 Must requirements have passing evidence by their stated method; the PH-1 regression passes (scenarios 40 of 40 in process and on both UBTP bindings, Server, operations, node, SDK and store suites). EXIT-2-20: the 2,349 claimed vectors of BPA 1.0-rc11 pass in memory and on PostgreSQL, and all 2,564 vector files give identical outcomes on the two backends. EXIT-2-21: the `leave` Buk is installed, upgraded with a lens and verified by Forge; SCN-601…608 pass on both backends; the balances equal the expected results; VER-INSP-0002 finds no leave-specific code in the kernel. 299 workspace tests pass on both backends. The owner accepted PH-2 with the default suggestion on 2026-12-22.
- **Decision:**
  1. **PH-2 is accepted.** UBS-PH-2 has the status `complete`.
  2. **Limits stated with the acceptance** (DEC-112): the approvals of the `leave` Buk are its own port logic, not the kernel's approval rules (LV-5); the `dev` preset does not restrict by policy (DM-7); the Buk keeps balance objects beside the ledger (LV-10); lists are not read through lenses (DM-5).
  3. **Open findings to PH-3:** CL-1 (an upgrade that was reverted cannot be staged again; needs a design decision on objects whose timeline is empty) and CL-2 (the events-suite case `crash_recovery` fails in a debug build only; pre-existing). Every finding of steps 7 and 22 keeps the target of DEC-109 and DEC-112.
  4. **Not done in PH-2:** BPA 1.0 final and the deferred exit criteria (EXIT-2-01, -05…-11, -14) move with PH-3 (DEC-108); the tags `bpa-v1.0.0-rc9`, `-rc10` and `-rc11` remain to be signed by the owner.
  5. **Next.** PH-3 is re-baselined by a decision before it starts (DEC-108): its scope, exits and steps are proposed to the owner, including 1.0-rc12 (DEC-109 item 9).
- **Consequences:** No further PH-2 work; fixes found later land as PH-3 work with a decision.
- **Alternatives considered:** Accepting before the closing round was rejected (DEC-114).
- **Affects:** UBS-PH-2, EXIT-2-02, EXIT-2-15, EXIT-2-20, EXIT-2-21, VER-INSP-9501, DEC-108, DEC-112, DEC-113, DEC-114

### DEC-116 — PH-3 re-baselined around usable small packages
- **Date:** 2026-12-22 · **Status:** Accepted
- **Context:** PH-2 is accepted (DEC-115) with four stated limits of its demonstration: the approvals of the `leave` Buk are its own port logic (LV-5), the `dev` preset does not restrict by policy (DM-7), the Buk keeps balance objects beside the ledger (LV-10), lists are not read through lenses (DM-5). The package is reachable only through the API of a development Server. DEC-108 had left PH-3 with its own scope (the CPA audit drill, evidence and governed AI; DEC-022, DEC-023) plus steps 8–20 of PH-2: 295 FR, 62 NR, 32 CR, 26 scenarios — too large for one phase (RSK-029), and far from anything a person can use. DEC-108 and DEC-115 required a re-baseline of PH-3 before it starts. The owner decided on 2026-12-22: take a short path to something usable; finance stays deferred.
- **Decision:**
  1. **Goal.** PH-3 makes small business packages such as the `leave` Buk really usable: people use them in a browser, on a production deployment secured by policies. UBS-PH-3 is retitled "PH-3 — Usable Small Packages: Policy Security, Kernel Expressiveness, a Generated Web UI and Single-Node Production" and its sections 1–11 are rewritten. It completes goal G2 for small packages; the finance measure of G2 and the goals G3 and G4 are met in PH-4 (phase notes in UBS-REQ-01 §7; the goal statements are unchanged).
  2. **Steps** (UBS-PH-3 §11): 1 BPA 1.0-rc12 with every clause finding that DEC-109 and DEC-112 targeted to the next release candidate, DM-1 and the design decision on CL-1; 2 kernel expressiveness (the LV items, lenses on every read, CL-1, CL-2); 3 security by policy (grants from the policy set, the protected-line check, the verification record naming the previous version and the dependencies); 4 the `leave` Buk 2.0 on the kernel's approvals and ledger reads; 5 a minimal generated Web UI (sign-in, forms, lists, details, the inbox, the history of an object); 6 the single-node production deployment (the `production` preset, backup and restore, in-place upgrade, installation guide, basic monitoring); 7 BPA 1.0 final; 8 the PH-3 acceptance. Each step starts with its plan, confirmed by the owner and recorded as a decision (DEC-085).
  3. **Exit criteria.** New: EXIT-3-16 (1.0-rc12 released, claimed vectors pass on both backends), EXIT-3-17 (BPA 1.0 released, 100% of the vectors in its scope pass on PostgreSQL; it takes over EXIT-2-01), EXIT-3-18 (security by policy), EXIT-3-19 (kernel expressiveness shown by the `leave` Buk 2.0 without workarounds), EXIT-3-20 (SCN-601…608 through a browser on the generated Web UI), EXIT-3-21 (the single-node production deployment with a restore drill and an in-place upgrade), EXIT-3-22 (acceptance by people on the production deployment and the full-year demonstration there). EXIT-3-13 (traceability and regression) stays. **Deferred to PH-4** with their IDs: EXIT-3-02, -03, -04, -05, -07, -10, -11, -12, -14, -15. Of the exit criteria that DEC-108 deferred from PH-2 to PH-3, EXIT-2-01 stays in PH-3 (covered by EXIT-3-17), and EXIT-2-05 (benchmarks), -06 (scale), -07 (HA and DR), -08 (penetration test and supply chain), -09 (privacy scenario), -10 (usability study), -11 (accessibility audit) and -14 (rolling upgrade; its installation and runbook parts are covered by EXIT-3-21) are deferred to PH-4, each with its reason in UBS-PH-2 §9.
  4. **Moved from PH-3 to PH-4**, each item with a phase note naming this decision and its reason: 279 FR (194 Must, 78 Should, 7 Could), 58 NR (41 Must, 17 Should), 32 CR (25 Must, 7 Should), 234 DSN, 26 scenarios (SCN-012…016, SCN-301, -302, -304…307, SCN-405, -406, -412, SCN-501…512) and 23 verification items; 70 capabilities follow their Must requirements. By area: the `finance` Buk with its scenarios, the migration of the sample company and the comparison with the Java system (DEC-026); Bridge; the HA Server, disaster recovery, the VAE hierarchy and tenant lifecycle; the integration and identity edge (REST facade as a product surface, webhooks, connectors, API credentials, OIDC, SAML, SCIM, step-up); protection (relationship authorization, masking, encrypted fields, crypto-shredding); notifications, files and search; saved queries and reports; the Web Workspace beyond the minimal Web UI, Smart Grid, theming and localisation; Studio; the Forge language server, debugger and documentation tools; the CPA audit drill, anchoring, evidence packs, the open verifier, legal holds and retention; governed AI agents; L3 WASM; the external verification and the benchmarks at scale; all compliance requirements; the step-7 trims of PH-2 that the scope does not need (dialogues, replayed deliveries, the base ontology as a Buk, OpenAPI export, STD-PKG-024, -032, -041). The suites SUITE-PH2-FINANCE and SUITE-PH3-PILOT move to PH-4 and keep their names. The deferred scenarios SCN-109, SCN-203, SCN-207 and SCN-303 are untouched (DEC-022).
  5. **Stays in PH-3:** 18 FR (16 Must, 2 Should), 4 NR, 10 DSN and 12 verification items; no CR and no scenario of its own. Kept from the scope received by DEC-108 and DEC-114: FR-PKG-032 and FR-PKG-062 (security by policy); FR-FLOW-054 (the inbox); FR-UX-011, -012, -013, -014, -021, -031, -032, -033, -051 and FR-MODEL-036 (the generated Web UI); FR-IAM-101 (session policies); FR-OPS-023 and FR-OPS-043 (restore drills, dashboards and alerts); NR-OPER-001, NR-OPER-004, NR-OBS-002, NR-SEC-004; DSN-WSP-001, -002, -101, -104, -106, -107, -108, -112, DSN-NOD-612, DSN-NOD-622. Where a kept item is wider than the minimal scope, its phase note says which part PH-3 builds. **New:** FR-OPS-014 (the production preset: no test clock, authenticated requests only, grants from the policy set, TLS) and FR-OPS-034 (the in-place upgrade of a single-node Server). The kernel expressiveness of steps 1 and 2 changes clauses that satisfy PH-2 requirements; no requirement is added for it.
  6. **Verification.** New items VER-INSP-9010, VER-CONF-8440, VER-INSP-9011, VER-SEC-2950, VER-SCN-3500, VER-SCN-3510, VER-SCN-3520, VER-FAULT-2110, VER-INSP-2600 and VER-SCN-3530; VER-CONF-8405 also supports EXIT-3-17; the new suite SUITE-PH3-LEAVE. New metrics MET-BIZ-007, MET-QUAL-024, MET-SEC-021, MET-OPS-022, MET-OPS-023; new risks RSK-036 … RSK-039; RSK-029 is closed. The metrics and risks of the earlier scope stay defined in UBS-PH-3, marked deferred to PH-4.
  7. **PH-2 stays closed.** PH-2 was accepted with the phases its verification items had at DEC-115. `verify/tools/trace_ph2.py` therefore reads the phase of a verification item before any move decided after DEC-115, as the scope rule of the standard does for requirements; its report `verify/reports/ph2-23/traceability.md` is unchanged.
  8. **The standard is not changed.** The scope rule of BPA 1.0-rc11 (`standard/tools/bpa/scope.py`, `SCOPED_BEFORE`) reads the phase of a requirement before DEC-108 and every later decision, so the moves of this decision leave the scope, the build and the released files of 1.0-rc11 byte-identical. The scope of 1.0-rc12 and of BPA 1.0 final — in particular the clauses whose only requirements are now in PH-4 (masking, relationship authorization, crypto-shredding, dialogues, replayed deliveries, STD-PKG-024, -032, -041) — is decided with the plan of step 1 (RSK-037).
  9. **PH-4** receives the moved items and exit criteria with a phase note in UBS-PH-4; its sections are not rewritten. It stays unscheduled (DEC-023) and is re-baselined by a decision before it starts.
  10. **Finance stays deferred.** `docs/finance-requirements/` stays frozen at version 1.0 (DEC-029) and is not touched.
- **Consequences:** After PH-3 a small package can be used by people on a single server. The proof of an accounting-grade application, the comparison with the Java system, audit-grade evidence and governed AI are later than planned; the PH-4 volume (348 FR, 71 NR, 42 CR, 32 scenarios) is larger than one phase and will be split when it is re-baselined. The `leave` Buk 2.0 needs requirements for roles and policies, written with the plan of step 4. The acceptance on a production preset without a test clock needs a stated way to run the sample year (RSK-039).
- **Alternatives considered:** Keeping PH-3 as left by DEC-108 (finance, HA, the full Workspace, then the audit drill and agents) was rejected: nothing usable for a long time, RSK-029. Building the `finance` Buk next on the PH-2 kernel was rejected: the four limits of the demonstration would be built into a much larger package. A hand-written leave application UI was rejected: the Web UI must be generated from the model so that the next small package needs no UI code. Including HA in the production deployment was rejected: a small package in use needs backup, restore and upgrade first.
- **Affects:** UBS-PH-3, UBS-PH-2 §9, UBS-PH-4, UBS-PH-00, UBS-REQ-01 §7, UBS-REQ-03, UBS-ARC-08, UBS-VER-04, UBS-VER-12, UBS-VER-13, EXIT-3-02 … EXIT-3-22, EXIT-2-01, EXIT-2-05 … EXIT-2-11, EXIT-2-14, FR-OPS-014, FR-OPS-034, FR-PKG-032, FR-FLOW-054, DSN-NOD-004, DSN-NOD-633, RSK-029, RSK-036 … RSK-039, DEC-022, DEC-023, DEC-026, DEC-108, DEC-109, DEC-112, DEC-114, DEC-115

### DEC-117 — BPA 1.0-rc12 and the scope of BPA 1.0
- **Date:** 2026-12-22 · **Status:** Accepted
- **Context:** PH-3 step 1 (DEC-116 item 2, UBS-PH-3 §11) is the release candidate that carries the clause findings of PH-2 steps 7 and 22, which DEC-109 and DEC-112 targeted to "the next release candidate", finding DM-1, and the open points the notes of 1.0-rc11 left (the logic of an earlier version after a revert, ledger opening entries as seed data). Two matters needed a decision before the text could be written. Finding CL-1 of the closing round 23d: an upgrade that was reverted cannot be staged again, because the objects the upgrade created have an empty timeline and their identifiers can neither be created nor updated. And RSK-037: after DEC-116, 1.0-rc11 holds clauses whose only requirements are planned for PH-4, so a kernel that implements what PH-3 plans could not pass every vector of "BPA 1.0".
- **Decision:**
  1. **1.0-rc12 is opened on 1.0-rc11** with `scope.json` `{base: 1.0-rc11, phase: PH-3}` (DEC-109 item 9). 1.0-rc11 and the earlier releases stay byte-identical; a released vector whose expectation the candidate changes is superseded, not edited (STD-CONF-030).
  2. **Content.** Every finding with the target "next release candidate" and DM-1 is closed in the candidate — by a clause change with schema, reference-model support and vectors, or, where the clause needs no change, by a statement in the release notes: LN-1 with PK-7 and FG-8, LN-2, LN-3 with DM-5, LN-4, LN-5, LN-6, LN-7, LN-9, LN-10, LV-9, DM-9 (lenses and classes: STD-CLS-050, -061, -062, STD-LGS-030, STD-PROOF-070, STD-PROTO-011); LV-1, DM-1, PK-2, PK-9, PK-11, FG-4 and ledger opening entries (packages: STD-PKG-003, -011, -020, -040, -050, -051); LV-13 with DM-2 and DM-3 (the new clause STD-TXN-095, schedules as objects a Buk ships, with expressions over the slot and the target kinds `port`, `logic`, `workflow`, `close_period`); SV-6 with PK-12 (package requests of the protocol, STD-PROTO-014, -015, STD-PKG-022); LV-5 (approvers from object data, reassignment, `ctx.principal`: STD-LGS-041, -031, STD-TXN-060, STD-ISA-050); LV-10 (the new instruction `read.balance`, STD-ISA-037); LV-6 (`target_expr` of an action step, STD-TXN-090, and the new instruction `run.workflow`, STD-ISA-056); LV-7 and LV-8 (calls within an asset, typed parameters, `date(text)`, `decimal(x)`, `text(x)`: STD-CTX-024, STD-CONF-005, STD-EXPR-005); LV-4 with DM-8 (STD-ISA-010, -030); LV-11 with DM-6 (STD-ISA-006); LV-14 (STD-EXPR-001, -002, -005); LV-15 (STD-CTX-020); DM-4 (STD-KIND-020, STD-EXPR-011); LV-2 (the authority-relative URI `ubos:///Class/slug`, STD-ADDR-001); LV-12 (the origin of a write as context keys of the cascade, STD-CTX-001, STD-LGS-020); K11-1 (STD-TXN-051, STD-CTX-011), K11-3 (STD-CONF-004), K11-5 (a time zone of the business calendar, STD-KIND-030, STD-TXN-091), K11-7 and K11-8 (STD-TXN-093), K11-9 and K11-12 (STD-TXN-081). The open point "logic of an earlier version after a revert" is closed in STD-CLS-061: logic reads and writes the classes of its Buk in the schema versions the installation record states.
  3. **CL-1.** An object whose timeline on a branch was emptied by the revert of the commit that created it may be created again under the same identifier (the new clause STD-OBJ-013): the `create` names the class the object has, the new timeline holds nothing of the earlier one, its first version names the tombstone of the revert as predecessor, and the earlier history stays readable. A reverted installation or upgrade of a Buk can therefore be staged again (STD-PKG-031).
  4. **The scope of BPA 1.0.** A clause whose requirements are all planned after PH-3 is not part of BPA 1.0: it becomes a clause of a named *optional part* (the new clause STD-CONF-006, a **Part** line on the clause, `rule.parts` in `scope.json`). An implementation conforms to a profile of BPA 1.0 without the optional parts; their vectors are reported `not_applicable` unless the part is claimed. The rule keeps every clause of the releases of PH-1 (the scope of 1.0-rc7) in 1.0. The parts of 1.0-rc12 are `Erasure` (STD-OBJ-010, -011), `Relations` (STD-LGS-050, -051), `Masking` (STD-LGS-052), `Dialogues` (STD-ISA-101), `Replay` (STD-TXN-052), `Quarantine` (STD-CTX-031), `Overlays` (STD-VER-082), `Notifications` (STD-ISA-071), `Search` (STD-ISA-081, -082, -083), `Paths` (STD-ADDR-003, -004), `Rest` (STD-PROTO-021) and `PackageAdministration` (STD-PKG-024, -032, -041): 19 clauses with 177 vectors. STD-TXN-052 and STD-ISA-081 are placed by this decision, not by the rule. BPA 1.0 of 1.0-rc12 has 255 clauses, 80 schemas, 2,555 vectors and 217 of 217 MUST clauses covered. RSK-037 is closed.
  5. **Kernel conformance stays on 1.0-rc11** (`NEXT_RELEASE` in `crates/ubos-forge/tests/conformance.rs`) until PH-3 step 2 implements the candidate; the generated instruction catalogue of the kernel lists the two new instructions, and the kernel answers them with `LOGIC.NOT_AVAILABLE` until then (STD-CONF-004).
  6. **Tag.** The owner sets and signs `bpa-v1.0.0-rc12` on the merge of step 1 (DSN-BPA-001); the candidate is frozen once tagged, and defects found by step 2 are errata of the candidate (DEC-101 item 3).
- **Consequences:** BPA 1.0 final (EXIT-3-17) is the text a kernel of PH-3 can pass in full; the optional parts stay drafts with their vectors and are decided part by part in a later minor release. Four vectors of 1.0-rc11 are superseded (VER-CONF-2835, -3004, -6396, -6574). The kernel work of step 2 is the list of changes in the release notes of the candidate; three clauses of BPA 1.0 the kernel of PH-2 does not claim (STD-CLS-023, STD-PKG-051, STD-ISA-070) remain work before 1.0 final. The block VER-CONF-6600…6999 holds the further vector ranges of clauses whose first range is full.
- **Alternatives considered:** Removing the PH-4 clauses from the standard was rejected: their text and vectors are reviewed work and would have to be written again. Keeping them in 1.0 as profiles the kernel does not claim was rejected: the six profiles are the unit of a claim, and a profile that no implementation passes makes "BPA 1.0 conformant" unreachable in PH-3. For CL-1, giving the re-created object a new identifier was rejected (references to it and the provenance of a Buk's objects would break), and reviving the reverted version by an `update` was rejected (an update has a base version, and an empty timeline has none). Splitting 1.0-rc12 into several candidates by clause area (the mitigation of RSK-036) was not needed for the text: the candidate was built area by area in one release; the risk stays open for the kernel work of step 2.
- **Affects:** UBS-STD-02, UBS-STD-03, UBS-STD-00, UBS-STD-04, UBS-STD-07, UBS-STD-08, UBS-STD-10, UBS-STD-11, UBS-STD-12, UBS-STD-13, UBS-STD-14, UBS-STD-15, UBS-STD-18, UBS-STD-19, UBS-PH-3 §11, UBS-VER-05, UBS-VER-13, STD-OBJ-013, STD-TXN-095, STD-ISA-037, STD-ISA-056, STD-CONF-006, VER-INSP-9010, EXIT-3-16, EXIT-3-17, RSK-036, RSK-037, DEC-101, DEC-107, DEC-109, DEC-112, DEC-114, DEC-116

### DEC-118 — PH-3 step 2: kernel expressiveness on BPA 1.0-rc12
- **Date:** 2026-12-22 · **Status:** Accepted
- **Context:** BPA 1.0-rc12 is open (DEC-117); its report lists 30 kernel work items. The owner confirmed the step 2 plan and the placement of STD-TXN-052 and STD-ISA-081 in optional parts with the default suggestion.
- **Decision:**
  1. **Parts, run in parallel:** 2a lenses and class changes (work items 1–5, 7); 2b packages, CL-1 and schedules (items 6, 8–12, 22); 2c logic, approvals, origin, addressing, ledger reads and durable work (items 13–21, 23–28, CL-2). Part 2d merges, moves the conformance runner to 1.0-rc12 (item 29) and reruns both backends.
  2. **Exit of the step:** the kernel claims 1.0-rc12; every claimed vector passes in memory and on PostgreSQL with identical outcomes (EXIT-3-16, claim part); the workspace tests pass on both backends.
  3. **Remaining PH-3-target findings** (LN-8, PK-3, -4, -6, -8, -10, FG-2/LV-3/FG-7, FG-5, -6, -9, -10, -11, K11-2, -4, -10, -11, SV-8) are dispositioned in the step report: built in this step or re-targeted to PH-4.
  4. **Optional parts:** STD-TXN-052 (Replay) and STD-ISA-081 (`search.aggregate`) stay in optional parts as decided in DEC-117 item 4.
  5. Verification is limited to what the exit requires (CLAUDE.md rule 4).
- **Consequences:** Step 3 (security by policy) builds on the origin keys of 2c and the DM-1 record of 2b.
- **Affects:** UBS-PH-3, EXIT-3-16, EXIT-3-19, DEC-117

### DEC-119 — PH-3 step 2 dispositions and the step 3 plan
- **Date:** 2026-12-23 · **Status:** Accepted
- **Context:** The kernel part of step 2 is done (DEC-118): the kernel claims BPA 1.0-rc12; `forge conform` over all vectors gives 2,547 pass, 205 not applicable (optional parts), 1 fail (VER-CONF-6578, STD-PKG-051), identical in memory and on PostgreSQL; 300 workspace tests pass on both backends; the leave demonstration passes 55 of 55. The owner confirmed the dispositions and the step 3 plan with the default suggestion.
- **Decision:**
  1. **Dispositions of the remaining PH-3-target findings:** step 3 — PK-3 (an upgrade merge on a protected line applies whole or not at all); step 4 — FG-2, LV-3, FG-7 (`forge test` installs the package as an installation does), K11-4, K11-10, K11-11; step 6 — PK-10 (the PostgreSQL store keeps a change-set record as given), SV-8 (RFC 3339 instants for the test clock), the `job_dead` task of K11-8, the node driving the standard `Schedule` (STD-TXN-095), a node working only the tenants it serves, K11-2; **moved to PH-4** — LN-8, PK-4, PK-6, PK-8, FG-5, FG-9, FG-10; **closed** — FG-6, FG-11 (done in step 22).
  2. **Node class rename.** The node's platform class `Schedule` is renamed `PlatformSchedule` (system genesis 0.3.0), because the genesis class `Schedule` of STD-TXN-095 takes the name; DEC-076, DSN-NOD-224 and FR-EVT-041 read `PlatformSchedule` for the node's class until step 6 replaces it with the standard class.
  3. **Release-notes erratum.** The rc12 notes say stored relative references keep the form written; STD-ADDR-001 and VER-CONF-5218 require the canonical form with the VAE authority. The clause governs; the next candidate corrects the notes.
  4. **Step 3 — security by policy:** (a) grants computed from the policy set for every request, not from the `dev` preset (PK-12, DM-7, LV-12, FR-PKG-032), using the origin keys of a write; (b) the protected-line check: a Buk that is not verified, or whose record does not name the installed version and dependency roots, is refused on a protected line (PK-5, STD-PKG-051, DM-1), and the upgrade merge applies whole or not at all (PK-3); (c) a Server runs without the `dev` preset and refuses every request without a grant (the full production preset is step 6); (d) the kernel claims STD-PKG-051 and every claimed vector passes on both backends; the leave demonstration passes under policy grants.
- **Consequences:** EXIT-3-18 (kernel and Server part) is the exit of step 3.
- **Affects:** UBS-PH-3, EXIT-3-18, DEC-076, DEC-117, DEC-118, DSN-NOD-224, FR-EVT-041

### DEC-120 — PH-3 step 3 closed and the step 4 plan
- **Date:** 2026-12-23 · **Status:** Accepted
- **Context:** Step 3 (DEC-119 item 4) is built: grants are computed from the policy set, the kernel claims STD-PKG-051, the `server` preset runs with access mode `policy`, and the leave demonstration runs under policy grants (73 of 73 checks, 16 of them refusals); `forge conform` gives 2,548 pass, 205 not applicable, 0 fail, and 300 workspace tests pass, in memory and on PostgreSQL. PK-3 is not built: the store has no transaction primitive. The owner confirmed the step 4 plan with the default suggestion.
- **Decision:**
  1. **Step 3 closed.** PK-3 (the upgrade merge in one store transaction) moves to step 6, with the other leftovers of step 3 recorded in PH3-3 of the progress log (branch-local policies and a migration path for existing VAEs, the bootstrap policy in production, one role per principal, open introspection reads, the edge benchmark under policy access). The clause findings of step 3 (STD-PKG-003, STD-PKG-022 with STD-ISA-005, STD-LGS-020, STD-TXN-090, STD-PKG-051) go to the next release candidate.
  2. **Step 4 — the `leave` Buk 2.0** (`buks/leave/v2.0/`), with the same requirements FR-LEAVE-011…052, sample organisation and expected results as 1.x: (a) approvals by the kernel's approval rules with approvers derived from object data and reassignment of a pending change (LV-5 workaround removed: no approver ladder or segregation checks in port logic beyond what the rules cannot state); (b) balances read from the ledger with `read.balance` (LV-10 workaround removed: no `LeaveBalance` objects holding the balance); (c) the scenarios shipped with the Buk, run at installation; (d) lists read through the lens; (e) the policies of step 3; (f) the upgrade 1.1 → 2.0 on a VAE with data, data and balances intact; (g) the demonstration installs 1.0, upgrades to 1.1 and to 2.0 during the year, and its results equal the expected results in memory and on PostgreSQL.
  3. **Kernel and Forge in step 4:** `forge test` runs a `kind: buk` test on a fixture made by installing the packed archive, and `forge check` checks `views/` and `sheets/` by that trial (FG-2, LV-3, FG-7); the due rules of tasks read the calendars of the task's branch (K11-4); no resume timer while a saga waits for a pending change (K11-10); an action step that writes a business calendar no longer meets its own `due` recomputation (K11-11). No leave-specific kernel code (MET-BIZ-005).
- **Consequences:** EXIT-3-19 is the exit of step 4. Findings of the step go to the owner with its report.
- **Affects:** UBS-PH-3, EXIT-3-18, EXIT-3-19, DEC-119, FR-LEAVE-011…052

### DEC-121 — PH-3 step 4 dispositions and part 4d
- **Date:** 2026-12-23 · **Status:** Accepted
- **Context:** Step 4 is done (DEC-120, EXIT-3-19): the `leave` Buk 2.0 runs on the kernel's approvals and ledger reads; the demonstration equals the expected results in memory and on PostgreSQL (92 of 92 checks); 311 workspace tests pass on both backends. The step reported findings LV-16…LV-23 (`buks/leave/README.md`) and clause findings for the next release candidate (`docs/reports/ph3-step4-report-zh.md`). The owner confirmed the dispositions with the default suggestion.
- **Decision:**
  1. **Part 4d, before step 5:** (a) LV-23 — reproduce by a test that two concurrent submissions of one employee can both pass a balance check made with `read.balance` and a query; if reproduced, fix generically so that such reads take part in the commit conflict check; (b) LV-21 — a decision on an ended pending change is refused with an error naming its state; (c) LV-22 — the branch of a clocked scenario does not expire during the scenario; (d) explain the difference of the demonstration's fired-timer count between memory (46) and PostgreSQL (40), and fix it if it is a defect.
  2. **To 1.0-rc13 with BPA 1.0 final (step 7):** LV-16 (compatible port changes in an upgrade), LV-18 (a scenario step that decides a pending change); the clause findings of step 3 (STD-PKG-003, STD-PKG-022 with STD-ISA-005, STD-LGS-020, STD-TXN-090, STD-PKG-051) and of part 4c (`defer` in `DAT-WorkflowStep` with STD-TXN-090, the deferred case of STD-ISA-056, the role of a `run.workflow` instance, the branch of a clocked scenario in STD-PKG-003, a UBTP `reassign` request kind); LV-21 is written into rc13 as built in 4d.
  3. **Moved to PH-4:** LV-17 (port selector in sheets), LV-19 (pending changes with values at decision time), LV-20 (reading and reassigning a pending change from logic); the Buk keeps its workarounds until then.
- **Consequences:** Step 5 (the generated Web UI) starts after part 4d.
- **Affects:** UBS-PH-3, EXIT-3-19, DEC-120

### DEC-122 — PH-3 part 4d closed and the step 5 plan
- **Date:** 2026-12-23 · **Status:** Accepted
- **Context:** Part 4d is done (DEC-121 item 1): LV-23 reproduced and fixed (balance and query reads in the read set of a serializable process), LV-21, LV-22, the fired-timer count; 319 workspace tests and the leave demonstration (92 of 92, results equal to the expected results) pass in memory and on PostgreSQL. The owner confirmed the step 5 plan with the default suggestion.
- **Decision:**
  1. **Part 4d closed.** Its clause needs (the read set of STD-TXN-022, `serializable` on a function, reads of STD-ISA-037 and queries in the read set, a refused decision on an ended pending change in STD-TXN-060 superseding two rc10 vectors, the branch of a clocked scenario in STD-PKG-003) join the 1.0-rc13 list of DEC-121 item 2.
  2. **Step 5 — a minimal generated Web UI** (EXIT-3-20; DSN-WSP-001, -002, -101, -104, -106, -107, -108, -112; FR-FLOW-054): sign-in; forms, lists and details rendered only from the view payloads of the kernel (IF-DVM-014); the inbox of my tasks and approvals; the history of an object. Technology as DSN-WSP §5 and DEC-081: TypeScript, React 19, React Aria, TanStack Table, built with Vite in `clients/web/` and served by the Server. Widget catalogue 1.0 with the widgets of small packages (text, number, decimal, date, instant, enum, reference picker, status badge, timeline, action bar); an unknown widget renders read-only. No Smart Grid, Studio or dashboards.
  3. **Parts:** 5a — the Server's routes for view payloads, the inbox, the history and sign-in sessions; 5b — the web client and its CI build; 5c — Playwright scenarios SCN-601…SCN-608 in the browser, each actor signed in as its own principal, in memory and on PostgreSQL, and the scan for code specific to the `leave` Buk. 5a and 5b are built by one session so that the client and the routes share one contract; 5c follows.
- **Consequences:** EXIT-3-20 is the exit of step 5.
- **Affects:** UBS-PH-3, EXIT-3-20, DEC-081, DEC-116, DEC-121

### DEC-123 — PH-3 parts 5a and 5b closed and the plan of part 5c
- **Date:** 2026-12-23 · **Status:** Accepted
- **Context:** Parts 5a and 5b are done (DEC-122): the Server routes IF-NOD-071…078 and the web client `clients/web/`, with no code specific to the `leave` Buk; a browser walk-through passed on both backends; 323 workspace tests and the leave demonstration (92 of 92) pass in memory and on PostgreSQL. The walk-through left twelve findings (PH3-5a of the progress log). The owner confirmed part 5c with the default suggestion.
- **Decision:**
  1. **Part 5c — VER-SCN-3510.** SCN-601…SCN-608 are driven through the browser with Playwright in memory and on PostgreSQL, each actor signed in as a principal of its own, including a rejection, a reassignment, and the creation and edit of an object through its generated form; every check of step 2 of VER-SCN-3510; the scan of `clients/web/` and the Server's UI code for names of the `leave` Buk. The scenarios are kept in `verify/scenarios/web/` and the report in `verify/reports/ph3-5/`.
  2. **Findings fixed in 5c:** (a) the `leave` Buk ships the read policies its users need (owner, approver and HR reads), and the approver keeps read access to a request they decided; (b) a generic marker that keeps a port out of the generated UI (internal ports such as escalation and overdue handling); (c) the approval evidence of a pending change reaches the audit trail of the object it changes, so the history of a request names the approver; (d) a refusal of the kernel that names a field is shown at that field.
  3. **Other findings** (free-text leave type, reassignment by principal id, widgets outside catalogue 1.0, the bundle size, the package dependencies of UBS-ARC-07 §3) are fixed in 5c where small, otherwise recorded for step 6 or step 7. The clause needs of (b), (c) and (d) join the 1.0-rc13 list of DEC-121 item 2.
- **Consequences:** EXIT-3-20 is met when VER-SCN-3510 passes on both backends.
- **Affects:** UBS-PH-3, EXIT-3-20, VER-SCN-3510, DEC-121, DEC-122

### DEC-124 — PH-3 step 5 closed and the step 6 plan
- **Date:** 2026-12-23 · **Status:** Accepted
- **Context:** Step 5 is done (DEC-122, DEC-123; EXIT-3-20): VER-SCN-3510 passes SCN-601…SCN-608 through the browser, 82 checks with 0 failed in memory and on PostgreSQL; 0 lines of leave-specific code in the Web UI; 328 workspace tests and the leave demonstration (92 of 92) pass on both backends. The step report `docs/reports/ph3-step5-report-zh.md` asked four decisions and proposed the step 6 plan; the owner confirmed both with the default suggestion.
- **Decision:**
  1. **Step 5 decisions.** (a) A change of `ui` alone on a port is an annotation, not a breaking change; the kernel's deviation from 1.0-rc12 is accepted until rc13 writes the clause. (b) Leave requests that ended under 1.x keep no `readers`; history is not rewritten, HR reads them. (c) Reassignment candidates follow the policy set, administrators included; no special case in the UI. (d) The demonstration's upgrade plan names 9 new configuration objects.
  2. **The six clause needs of part 5c** (`ui.hidden` and `ui.label` on a port, `ui` as an annotation, approval evidence carried to the commits of started workflow instances, refusals naming fields, lists of texts as policy sets, `on_rejected` and a key-reference parameter type) join the 1.0-rc13 list of DEC-121 item 2 (step 7).
  3. **Step 6 — single-node production deployment** (EXIT-3-21; VER-SCN-3520, VER-FAULT-2110, VER-INSP-2600):
     - **6a, production deployment:** the `production` preset (no test clock, real authentication, TLS 1.3 on the external endpoint, policy access), whether it writes the bootstrap policy, the installation guide, backup and restore with a restore drill comparing head roots, the in-place Server upgrade command with a backup before it and its failure path, the metrics catalogue, a dashboard and alert rules each linked to a runbook.
     - **6b, the leftovers targeted to step 6:** PK-3 (an upgrade merge on a protected line applies whole or not at all), PK-10, SV-8, the `job_dead` task of K11-8, the node driving the standard `Schedule` (STD-TXN-095), a node working only the tenants it serves, K11-2; the step 3 leftovers of PH3-3 (branch-local policies and a migration path for existing VAEs, one role per principal, `class` and `dispatch` introspection, the edge benchmark under policy access); the three UI items of part 5c (the slug of an object created in a form, refusal details on the page, a default policy for `task.work`).
     - **6c, verification:** VER-SCN-3520, VER-FAULT-2110 and VER-INSP-2600 on a fresh host simulated in the container (a clean PostgreSQL cluster and a clean installation directory), recorded in an operations report. The real production host of UBS-PH-3 §4 is provided by the owner for the acceptance (step 8).
     6a and 6b are built by two sessions in parallel; 6c follows.
- **Consequences:** EXIT-3-21 is the exit of step 6; it is met on the simulated host in step 6 and confirmed on the real host in step 8.
- **Affects:** UBS-PH-3, EXIT-3-21, VER-SCN-3520, VER-FAULT-2110, VER-INSP-2600, DEC-121, DEC-123

### DEC-125 — PH-3 parts 6a–6c closed and the decisions of the step 6 report
- **Date:** 2026-12-23 · **Status:** Accepted
- **Context:** Parts 6a–6c are done (DEC-124): `verify/ops/ph3-6/run.py` passes VER-SCN-3520, VER-FAULT-2110 and VER-INSP-2600 on a simulated fresh host (65 of 65 checks); 371 workspace tests, the leave demonstration (92 of 92) and the browser scenarios (82 of 82) pass in memory and on PostgreSQL. The step report `docs/reports/ph3-step6-report-zh.md` §4 asked thirteen decisions; the owner confirmed every recommendation with the default suggestion.
- **Decision:**
  1. **Accepted as built:** (a) in the `production` preset the sample year is shown with the requests moved to the current year; the full year with the test clock stays on the presets that have one; (b) the in-place upgrade verifies the heads before it starts the new version — FR-OPS-034 gets a Phase note; (c) no production container image in PH-3 (PH-4); (d) one role per principal; (e) the default policy `task-workers` stays; (f) claim, release and completion of a task are decided by the kernel's eligibility without a policy check — a clause need for 1.0-rc13.
  2. **Part 6d** closes step 6: the runbook link of an alert rule takes a configurable `https` prefix; `ubos-server upgrade` returns the ownership of what it writes to the service account; the configuration key is `tls.certificate` everywhere (the row `tls.cert` of the configuration table is aligned); the Phase note of FR-OPS-034.
  3. **To step 7:** the `leave` Buk ships its schedules as standard `Schedule` objects and `PlatformSchedule` is retired; a branch that is not protected is governed by the policy set of the line it merges into (with the clause); the edge benchmark at full scale under policy access compared with the PH-1 baseline; the clause needs of 6b (standard schedules fired by the node, `job_dead`, task work by assignment, `class`/`dispatch` as `read`, the role of a principal acted for, the atomic Buk merge, the compensation key) join the 1.0-rc13 list.
  4. **To step 8** on the real production host: systemd running, the timed installation trial of NR-OPER-001 with operators, the monitoring stack loaded with an alert fired, a third-party TLS scan.
- **Consequences:** EXIT-3-21 is met on the simulated host when 6d is done and is confirmed on the real host in step 8.
- **Affects:** UBS-PH-3, EXIT-3-21, FR-OPS-034, DEC-124

### DEC-126 — PH-3 step 6 closed and the step 7 plan
- **Date:** 2026-12-23 · **Status:** Accepted
- **Context:** Step 6 is done on a simulated fresh host (DEC-124, DEC-125; EXIT-3-21): `verify/ops/ph3-6/run.py --browser-suite` passes 66 of 66 checks; 372 workspace tests pass in memory and on PostgreSQL. The owner confirmed the step 7 plan with the default suggestion.
- **Decision:**
  1. **7a — BPA 1.0-rc13**, opened on 1.0-rc12: every clause need targeted to rc13 — DEC-119 (step 3: STD-PKG-003 scenario steps naming a role, STD-PKG-022 and STD-ISA-005 permissions as policy actions, STD-LGS-020 origin keys, STD-TXN-090 the role of a workflow instance, STD-PKG-051 the installation recognised by its change set), DEC-121 item 2 (LV-16, LV-18, the part 4c needs, LV-21 as built), DEC-122 item 1 (part 4d), DEC-124 item 2 (part 5c), DEC-125 items 1f and 3 (part 6b, task work by eligibility) and the branch policy rule of DEC-125 item 3 (a branch that is not protected is governed by the policy set of the line it merges into). Vectors as cases, superseded vectors marked, release notes; no clause outside the scope rule of STD-CONF-006.
  2. **7b — the kernel claims 1.0-rc13** after 7a: the rc12 deviations removed (UBTP and the conformance adapter follow LV-21), the branch policy rule, the `leave` Buk ships its schedules as standard `Schedule` objects and `PlatformSchedule` is retired; `forge conform` over the vectors in scope passes 100% on PostgreSQL with results identical in memory; the demonstration, the browser scenarios and the operations harness still pass.
  3. **7c — the edge benchmark at full scale** under policy access compared with the PH-1 baseline; in parallel with 7a.
  4. **7d — BPA 1.0 final:** when 7b finds no new clause issue, BPA 1.0 is released with the content of rc13 (no rc14); the owner signs `bpa-v1.0.0`.
- **Consequences:** EXIT-3-17 is the exit of step 7; step 8 (acceptance on the real host) follows.
- **Affects:** UBS-PH-3, EXIT-3-17, DEC-117, DEC-119, DEC-121, DEC-122, DEC-124, DEC-125

### DEC-127 — PH-3 parts 7a and 7c closed; part 7e
- **Date:** 2026-12-23 · **Status:** Accepted
- **Context:** Part 7a opened BPA 1.0-rc13 on rc12 (255 clauses, 26 changed in place, 79 new and 8 superseded vectors, 217 of 217 MUST clauses covered; `standard/release/1.0-rc13/notes.md`); the current kernel passes 2,589 and fails 30 of its vectors in memory, the work list of 7b, which has started. Part 7a added the rule that a shipped scenario with a deferring call or a decision step states a `clock`. Part 7c ran the edge benchmark at full scale (`verify/reports/ph3-7c/README.md`): under policy access the first page of 100 rows has p95 108 ms and the second 182 ms, missing MET-PERF-016 (≤ 100 ms), capacity falls by about 32 %, MET-PERF-017 is met at 468 ms with little margin; the cause is one full Cedar decision per candidate row. The owner confirmed part 7e with the default suggestion.
- **Decision:**
  1. **Part 7a closed** with the `clock` rule of shipped scenarios accepted; the eight superseded vectors (VER-CONF-2193, -2194, -2195, -2198, -2200, -2208, -2210, -2838) replace the two DEC-122 expected.
  2. **Part 7c closed;** MET-PERF-016 reads as not met under policy access until 7e.
  3. **Part 7e, after 7b:** (a) where the policy set permits `read` on a class for the principal without looking at the resource, a query page is decided once (partial evaluation with the resource unknown, the option DEC-074 item 1 left open); otherwise row by row as today; (b) the principal entities, context and action of a decision are built once per request and only the resource per row. No change of semantics: the same rows are returned and the same refusals are logged. The benchmark is run again at full scale under policy access; the target is MET-PERF-016 met for `eq`, `range` and `page2` on the workstation and MET-PERF-017 with margin.
- **Consequences:** Step 7 ends with 7d (BPA 1.0 final) after 7b and 7e.
- **Affects:** UBS-PH-3, MET-PERF-016, MET-PERF-017, DEC-074, DEC-126

### DEC-128 — PH-3 part 7b closed
- **Date:** 2026-12-24 · **Status:** Accepted
- **Context:** Part 7b (DEC-126 item 2) is done. The kernel claims BPA 1.0-rc13: `forge conform --profiles Core,Bitemporal,Ledger,Proof,Governance,Protocol` gives 2,619 pass, 213 not applicable and 0 fail in memory and on PostgreSQL 16, with identical results. The `leave` Buk 2.0 ships `leave-grant` and `leave-close` as standard `Schedule` objects, and the node's platform schedules are removed. Results on both backends: 372 workspace tests; the demonstration 97 of 97; the browser scenarios 82 of 82. The operations harness passes 66 of 66. 7b found no clause issue that changes a MUST or a vector of rc13. The owner confirmed the open points with the default suggestion.
- **Decision:**
  1. **Service principals under a VAE authority.** `POST /api/v1/identity/principals` accepts a given DID for a service or agent principal when the DID's authority is the authority of a VAE of the tenant; the Server checks that the VAE exists. A Buk that ships a `Schedule` names its `run_as` by such a DID, and the organisation registers the principal; the `leave` Buk names `did:ubos:acme:1eafe000-0000-4000-8000-0000000000f1`. Without that principal, each slot ends as a dead job with a `job_dead` task (the README of the Buk says so).
  2. **The operations hold of a schedule is a node setting.** `pause` and `resume` of `/api/v1/admin/schedules/{id}` write the setting `node:schedule:hold:<id>` of the VAE rather than a commit. When the hold is released, the missed slots fire by the misfire policy of the schedule. The `paused` member of the `Schedule` object changes only through a change set (DSN-NOD-225 Phase note).
  3. **`PlatformSchedule` stays declared** in the genesis Buk `system` 0.3.0 until the genesis upgrade of FR-PKG-073 (PH-4): no code evaluates it, the operations list counts leftover objects as `retired`, and leftover jobs end with `LOGIC.NOT_AVAILABLE`; the two tables of migration 0012 are no longer read or written and are not dropped.
  4. **The release notes of BPA 1.0 final (7d)** add an informative sentence to STD-TXN-095: within BPA 1.0 a Buk can ship a usable `Schedule` only when it knows the principal DID of the target VAE, because the configuration item of STD-PKG-024 belongs to the optional part `PackageAdministration`. No clause or vector changes.
  5. **One intermittent stop** of the PostgreSQL demonstration at the clock step of 1 January 2028 (1 of 6 runs; five later runs passed) is watched; step 8 repeats the demonstration on the real host.
- **Consequences:** Step 7 continues with 7e (DEC-127 item 3) and ends with 7d.
- **Affects:** UBS-PH-3, EXIT-3-17, DSN-NOD-224, DSN-NOD-225, DSN-NOD-226, STD-TXN-095, FR-PKG-073, DEC-126, DEC-127

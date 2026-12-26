---
id: UBS-VER-12
title: Verification Items — PH-2
status: draft
phase: PH-2
depends_on: [UBS-VER-01, UBS-PH-2]
---

# Verification Items — PH-2

### VER-CONF-8405 — BPA 1.0 conformance on PostgreSQL
- **Verifies:** all STD clauses of BPA 1.0 claimed profiles; FR-STD-011, FR-STD-041
- **Suite:** SUITE-DVM-CONF · **Phase:** PH-3
- **Environment:** ENV-REF-SERVER
- **Procedure:**
  1. Run VER-CONF-0001…6299 (claimed profiles) on PostgreSQL, including all PH-1 vectors (SQLite from PH-4, DEC-024).
  2. Run the previous release's vectors to confirm compatibility (DSN-BPA-006).
- **Pass criterion:** 100% pass; 0 regressions of rc vectors.
- **Evidence:** signed runner reports, release manifest. Interim (PH-2 step 4e, DEC-101, workstation with PostgreSQL 16, release build): with BPA 1.0-rc9 as the release in implementation, 1,881 claimed vectors, 0 failures among them in memory and on PostgreSQL with identical outcomes for all 2,174 vectors (1,883 pass, 150 fail, 141 not applicable; the failures are vectors of clauses of PH-2 steps 5–13); signed reports `verify/reports/ph2-4/runs/`. Interim (PH-2 step 5e, DEC-103, same environment): 1,912 claimed vectors, 0 failures among them in memory and on PostgreSQL with identical outcomes for all 2,174 vectors (1,914 pass, 131 fail, 129 not applicable; the failures are vectors of clauses of PH-2 steps 6–13); signed reports `verify/reports/ph2-5/runs/`. Interim (PH-2 step 6f, DEC-105, same environment): with BPA 1.0-rc10 as the release in implementation, 2,123 claimed vectors, 0 failures among them in memory and on PostgreSQL with identical outcomes for all 2,321 vector files (2,126 pass, 78 fail, 117 not applicable; the failures are vectors of clauses of PH-2 steps 7–13); signed reports `verify/reports/ph2-6/runs/`.
- **Supports:** EXIT-2-01, EXIT-3-17
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): BPA 1.0 final moves to PH-3 with EXIT-2-01; the claimed vectors of the latest release candidate are verified in PH-2 by VER-CONF-8421.
- **Phase note:** Kept in PH-3 by DEC-116 (PH-3 re-baselined around usable small packages): BPA 1.0 final is step 7 of UBS-PH-3 §11; EXIT-3-17 takes over EXIT-2-01. The environment is the single-node Server on PostgreSQL 16, not ENV-REF-SERVER.
- **Phase note:** PH-3 part 7d (DEC-126 item 4, DEC-129 item 5, DEC-130): run on BPA 1.0 (`standard/release/1.0/`) on the workstation with PostgreSQL 16: `forge conform --standard 1.0.0` (the six profiles of BPA 1.0, its default since DEC-130) over the 2,832 vector files gives 2,626 pass, 0 fail and 206 not applicable in memory and on PostgreSQL, identical per vector. The 206 are the 177 vectors of the optional parts and the 29 superseded ones, so 2,626 of the 2,626 vectors in scope pass and the pass criterion is met. The 7 vectors of STD-CLS-023 (VER-CONF-0770…0776, view resolution) run since DEC-130: the conformance adapter performs `resolve_view` with the view resolution of the kernel; the vectors are those of 1.0-rc13 and of every earlier candidate that is not superseded, so step 2 is the same run. Signed runner reports: `verify/reports/ph3-7d/runs/`.

### VER-INSP-9006 — BPA 1.0-rc8 coverage
- **Verifies:** FR-STD-022, DSN-BPA-003
- **Suite:** SUITE-BPA-COVERAGE · **Phase:** PH-2
- **Environment:** release pipeline
- **Procedure:**
  1. Compute MUST-clause coverage per profile for the rc8 profiles (Core, Bitemporal, Ledger, Proof, Governance, Protocol), excluding the superseded vectors (STD-CONF-030).
- **Pass criterion:** 100% coverage.
- **Evidence:** coverage report and release manifest `standard/release/1.0-rc8/` (PH-2 step 1h, DEC-096: 200 of 200 MUST clauses, 2,053 vectors); tag `bpa-v1.0.0-rc8`.
- **Supports:** EXIT-2-01

### VER-INSP-9007 — BPA 1.0-rc9 coverage
- **Verifies:** FR-STD-022, DSN-BPA-003
- **Suite:** SUITE-BPA-COVERAGE · **Phase:** PH-2
- **Environment:** release pipeline
- **Procedure:**
  1. Compute MUST-clause coverage per profile for the rc9 profiles (Core, Bitemporal, Ledger, Proof, Governance, Protocol), excluding the superseded vectors (STD-CONF-030).
- **Pass criterion:** 100% coverage.
- **Evidence:** coverage report and release manifest `standard/release/1.0-rc9/` (PH-2 step 4a, DEC-101: 205 of 205 MUST clauses, 2,168 vectors); tag `bpa-v1.0.0-rc9`. The kernel's run of the candidate is recorded under VER-CONF-8405 (`verify/reports/ph2-4/`).
- **Supports:** EXIT-2-01

### VER-INSP-9008 — BPA 1.0-rc10 coverage
- **Verifies:** FR-STD-022, DSN-BPA-003
- **Suite:** SUITE-BPA-COVERAGE · **Phase:** PH-2
- **Environment:** release pipeline
- **Procedure:**
  1. Compute MUST-clause coverage per profile for the rc10 profiles (Core, Bitemporal, Ledger, Proof, Governance, Protocol), excluding the superseded vectors (STD-CONF-030).
- **Pass criterion:** 100% coverage.
- **Evidence:** coverage report and release manifest `standard/release/1.0-rc10/` (PH-2 step 6a, DEC-105: 209 of 209 MUST clauses, 2,305 vectors, 59 schemas); erratum F-1 of part 6b corrected in the open candidate (VER-CONF-2205, notes §Errata; counts unchanged). The kernel passes its claimed vectors of the candidate since PH-2 step 6f (VER-CONF-8405, `verify/reports/ph2-6/`); the owner sets the tag `bpa-v1.0.0-rc10` on the merge commit of step 6, which freezes the candidate.
- **Supports:** EXIT-2-01


### VER-INSP-9009 — BPA 1.0-rc11 coverage
- **Verifies:** FR-STD-022, DSN-BPA-003
- **Suite:** SUITE-BPA-COVERAGE · **Phase:** PH-2
- **Environment:** release pipeline
- **Procedure:**
  1. Compute MUST-clause coverage per profile for the rc11 profiles (Core, Bitemporal, Ledger, Proof, Governance, Protocol), excluding the superseded vectors (STD-CONF-030).
- **Pass criterion:** 100% coverage.
- **Evidence:** coverage report and release manifest `standard/release/1.0-rc11/` (PH-2 step 7a, DEC-107: 231 of 231 MUST clauses, 2,547 vectors, 81 schemas; the area PKG with 19 clauses and 177 vectors). The kernel implements the candidate in parts 7b–7f; the owner sets the tag `bpa-v1.0.0-rc11` on the merge of part 7a (DEC-107 item 2).
- **Supports:** EXIT-2-01

### VER-FORM-0100 — Approvals and deferred commits model
- **Verifies:** STD-TXN-060, STD-VER-021, DSN-DVM-550, DSN-DVM-551, DSN-DVM-746, FR-FLOW-043, FR-FLOW-045
- **Suite:** SUITE-DVM-FORM · **Phase:** PH-2
- **Environment:** model-checking workstation
- **Procedure:**
  1. Model pending changes, approvals with preview hashes, concurrent edits, SoD constraints.
  2. Check: no commit without valid approvals; stale approvals never count; SoD always holds.
- **Pass criterion:** 0 violations at 2 approvers × 3 editors × 3 objects.
- **Evidence:** model `verify/models/approval.tla` with `approval_live.tla` and the checker output in `verify/models/reports/` (PH-2 step 2a, DEC-097: the stated bound exhaustive, 50,992,122 distinct states, 0 violations; liveness exhaustive at one pending change; 11 of 11 mutations detected; findings A-1…A-8 in `reports/README.md` §6). PH-2 step 6a (DEC-105): the final state `withdrawn` of BPA 1.0-rc10 was added and checked at the CI bounds (1,390,832 distinct states, 0 violations; §6.7).
- **Supports:** EXIT-2-02

### VER-FORM-0101 — Saga model
- **Verifies:** STD-TXN-080, STD-TXN-081, DSN-DVM-564, DSN-DVM-566, FR-TXN-061, FR-TXN-063
- **Suite:** SUITE-DVM-FORM · **Phase:** PH-2
- **Environment:** model-checking workstation
- **Procedure:**
  1. Model a 3-step saga with timeouts and coordinator crashes.
  2. Check: every started saga ends (`completed`, `compensated`, `failed` or `escalated`), each end other than `completed` justified by the declaration and recorded outcomes; under backward recovery without escalation it ends `completed` or `compensated` unless a compensation fails or times out in every attempt; compensations run at most once per step.
- **Pass criterion:** 0 violations.
- **Evidence:** model `verify/models/saga.tla` with `saga_live.tla` and the checker output in `verify/models/reports/` (PH-2 step 2b, DEC-097: invariants exhaustive at the stated bound, 16,730,520 distinct states; liveness exhaustive at two reduced bounds and 1,000,000 simulated behaviours at the stated bound (DEC-031); 0 violations; 9 of 9 mutations detected; findings S-1…S-6 in `reports/README.md` §7). PH-2 step 6a (DEC-105): the model was aligned with STD-TXN-081 of BPA 1.0-rc10 and checked at the CI bounds (safety 4,703,256 distinct states, liveness 866,680, 0 violations; retries of compensations at 2 attempts, 837,700 distinct states; mutation `comp_no_retry` detected; `reports/README.md` §7.6); the exhaustive runs at the stated bound with the updated model are open.
- **Supports:** EXIT-2-02

### VER-CONF-8409 — Deferred commits and pending changes in the kernel
- **Verifies:** STD-TXN-060, DSN-DVM-550, DSN-DVM-551, DSN-DVM-552, FR-FLOW-042, FR-FLOW-045
- **Suite:** SUITE-DVM-CONF · **Phase:** PH-2
- **Environment:** CI, in memory and on PostgreSQL 16
- **Procedure:**
  1. Run the vectors of STD-TXN-060 of the release in implementation (16 in BPA 1.0-rc9) on both backends.
  2. Run `cargo test -p ubos-dvm --test pending` on both backends: a deferred call stores a pending change and commits nothing; the final approval applies it with its effects; a moved base invalidates for good and a re-run is a new pending change; every pending change expires (requirement `expires_in`, else `txn.pending_change_expiry_days`, default 30 days) with its event; rejection and withdrawal are final; validation at the request and at the application; an incompatible duty since a decision invalidates at the commit; a repeated deferred request answers with its pending change; writes are compare-and-set; an interrupted application is resumed once; pending changes survive a reopened VAE.
- **Pass criterion:** 100% pass on both backends with identical outcomes.
- **Evidence:** PH-2 step 4b (DEC-101): STD-TXN-060 16 of 16 vectors in memory and on PostgreSQL (`verify/reports/ph2-4/runs/`); `crates/ubos-dvm/tests/pending.rs` 11 of 11 on both backends; report `verify/reports/ph2-4/` §2.
- **Supports:** EXIT-2-01, EXIT-2-15

### VER-CONF-8410 — Approval requirements, separation of duties and approval evidence in the kernel
- **Verifies:** STD-LGS-041, STD-LGS-042, STD-LGS-043, DSN-DVM-740, DSN-DVM-741, DSN-DVM-742, FR-FLOW-041, FR-FLOW-043, FR-FLOW-044
- **Suite:** SUITE-DVM-CONF · **Phase:** PH-2
- **Environment:** CI, in memory and on PostgreSQL 16
- **Procedure:**
  1. Run the vectors of STD-LGS-041, -042 and -043 of the release in implementation on both backends.
  2. Run `cargo test -p ubos-dvm --test approvals` on both backends: roles from the request or the directory of principals; named principals in their sequence; separation of duties over the approver and the principal acted for; the principal a requester acted for is a maker; an approval on behalf of a principal needs a delegation in force that covers it; the applying commit carries the approval evidence; a pending change has one task per requirement.
- **Pass criterion:** 100% pass on both backends with identical outcomes.
- **Evidence:** PH-2 step 4c (DEC-101): STD-LGS-041 13 of 13, STD-LGS-042 7 of 7, STD-LGS-043 8 of 8 vectors in memory and on PostgreSQL (`verify/reports/ph2-4/runs/`); `crates/ubos-dvm/tests/approvals.rs` 7 of 7 on both backends; report `verify/reports/ph2-4/` §2. Open against DSN-DVM-740 at step 4: change-set approvals took their own path (finding C-8); since PH-2 step 5d they are on this path where the target declares requirements, and FR-FLOW-046 is verified by VER-CONF-8416.
- **Supports:** EXIT-2-01, EXIT-2-15

### VER-CONF-8411 — Tasks, work queues, due dates and escalation in the kernel
- **Verifies:** FR-FLOW-051…054, FR-FLOW-081…083, DSN-DVM-743, DSN-DVM-744
- **Suite:** SUITE-DVM-CONF · **Phase:** PH-2
- **Environment:** CI, in memory and on PostgreSQL 16
- **Procedure:**
  1. Run `cargo test -p ubos-dvm --test tasks` on both backends: a task is an object with a subject and a due time; queues assign by their rule (manual, round robin, least loaded, match); claim, release and reassignment are recorded and decided on the version read (`TXN.HEAD_MOVED` for the loser of two claims); the inbox combines the principal's own tasks and those of its queues; due dates follow the business calendar; the steps of an escalation chain apply in order and once; the service-level report gives the attainment per queue.
- **Pass criterion:** 100% pass on both backends.
- **Evidence:** PH-2 step 4d (DEC-101): `crates/ubos-dvm/tests/tasks.rs` 8 of 8 in memory and on PostgreSQL (seven cases of this item and the delegation case of VER-CONF-8412); report `verify/reports/ph2-4/` §2. BPA 1.0-rc9 has no clause for tasks outside workflows, so there are no vectors; the usability part of FR-FLOW-054 stays with VER-USE-2000.
- **Supports:** EXIT-2-15

### VER-CONF-8412 — Delegation in the kernel
- **Verifies:** FR-FLOW-091…093, DSN-DVM-745
- **Suite:** SUITE-DVM-CONF · **Phase:** PH-2
- **Environment:** CI, in memory and on PostgreSQL 16
- **Procedure:**
  1. Run the `delegation` steps of the released vectors (`cargo test -p ubos-forge --test delegation`) on both backends.
  2. Run the delegation cases of `cargo test -p ubos-dvm --test tasks` and `--test approvals`: a delegate acts on behalf of the delegator within the period and scope of the delegation; an ended delegation is `IAM.DELEGATION_EXPIRED`; an approval on behalf counts once, for the delegator, who must be eligible; revisions and revocations are listed with their history.
- **Pass criterion:** 100% pass on both backends.
- **Evidence:** PH-2 steps 4c and 4d (DEC-101): `crates/ubos-forge/tests/delegation.rs`, `crates/ubos-dvm/tests/tasks.rs` and `crates/ubos-dvm/tests/approvals.rs` pass in memory and on PostgreSQL; VER-CONF-5172 (approval on behalf needs a delegation in force) passes; report `verify/reports/ph2-4/` §2. Open: the amount limit of a scope and the re-check at the commit (findings C-6, C-11).
- **Supports:** EXIT-2-15

### VER-CONF-8413 — Decision tables in the kernel
- **Verifies:** STD-LGS-040, STD-ISA-053, DSN-DVM-722, DSN-DVM-723, FR-RULE-041, FR-RULE-042, FR-RULE-043
- **Suite:** SUITE-DVM-CONF · **Phase:** PH-2
- **Environment:** CI, in memory and on PostgreSQL 16
- **Procedure:**
  1. Run the vectors of STD-LGS-040 and STD-ISA-053 of the release in implementation on both backends.
  2. Run the unit tests of `ubos-rules` for `table`: compilation, the hit policies unique, first, priority and collect, input validation, and the representative points of the gap and overlap check.
  3. Run `cargo test -p ubos-dvm --test decision_tables` on both backends: a table decides under its hit policy, with `RULE.NO_MATCH` and `RULE.MULTIPLE_MATCH` carrying the input values; a table is evaluated in its version valid at `asof`; a commit refuses a malformed table and reports gaps and overlaps with example input tuples; a process binds the table versions it evaluated in `rule_binding.tables`, also through a deferred commit; a failed decision commits nothing.
- **Pass criterion:** 100% pass on both backends with identical outcomes.
- **Evidence:** PH-2 step 5a (DEC-103): STD-LGS-040 22 of 22 and STD-ISA-053 3 of 3 vectors in memory and on PostgreSQL (`verify/reports/ph2-5/runs/`); `ubos-rules` table tests 16 of 16; `crates/ubos-dvm/tests/decision_tables.rs` 6 of 6 on both backends; report `verify/reports/ph2-5/` §2. Open: the property test of DSN-DVM-722 (PROP) and the table check in `forge check` (FR-RULE-042 for FRG).
- **Supports:** EXIT-2-01, EXIT-2-15

### VER-CONF-8414 — Rule attachments with effective periods in the kernel
- **Verifies:** FR-RULE-061…063, DSN-DVM-710
- **Suite:** SUITE-DVM-CONF · **Phase:** PH-2
- **Environment:** CI, in memory and on PostgreSQL 16
- **Procedure:**
  1. Run `cargo test -p ubos-dvm --test attachments` on both backends: a sheet without attachment applies as the standard says; an attached sheet is effective in the period of its attachment only and from the transaction time of the commit that attached it; a time-boxed attachment ends by itself and emits `RuleAttachmentEnded`; detaching ends the period and keeps the history; an attachment is scoped to VAEs, branch kinds and classes, and `rule_scope` answers the effective scope; a commit binds the attachments in force; an attached table is evaluated through its attachment, in the version it pins; attachments are checked at the commit and reach a protected branch through a change set.
- **Pass criterion:** 100% pass on both backends.
- **Evidence:** PH-2 step 5b (DEC-103): `crates/ubos-dvm/tests/attachments.rs` 9 of 9 in memory and on PostgreSQL; report `verify/reports/ph2-5/` §2. BPA 1.0-rc9 has no clause for attachments, so there are no vectors (finding M-1). Open against DSN-DVM-710: scope to a named branch (M-4).
- **Supports:** EXIT-2-15

### VER-CONF-8415 — Simulation of rule changes and the simulator
- **Verifies:** STD-LGS-044, DSN-DVM-760, DSN-DVM-761, DSN-DVM-762, DSN-DVM-763, DSN-FRG-205, FR-RULE-071…074, FR-DEV-041, FR-DEV-042
- **Suite:** SUITE-DVM-CONF · **Phase:** PH-2
- **Environment:** CI, in memory and on PostgreSQL 16
- **Procedure:**
  1. Run the vectors of STD-LGS-044 of the release in implementation on both backends.
  2. Run `cargo test -p ubos-dvm --test simulation` on both backends: a rule change is simulated over the recorded port calls of a window and the changed outcomes are listed with their differences; a budget gives partial results with coverage; a simulation releases no effect, observes nothing and calls no connector; the run is stored as evidence and linked to its change set; the impact of a rule change is counted by class; candidates keep their valid time on the sandbox.
  3. Run `cargo test -p ubos-forge --test simulate`: changed fee logic is replayed and every changed fee is listed with old and new values; the command `forge simulate` states its usage and simulates a VAE of a PostgreSQL database.
- **Pass criterion:** 100% pass on both backends with identical outcomes.
- **Evidence:** PH-2 step 5c (DEC-103): STD-LGS-044 6 of 6 vectors in memory and on PostgreSQL (`verify/reports/ph2-5/runs/`); `crates/ubos-dvm/tests/simulation.rs` 7 of 7 on both backends; `crates/ubos-forge/tests/simulate.rs` 4 of 4; report `verify/reports/ph2-5/` §2. Open: the benchmark of NR-PERF-017 (VER-BENCH-2100), scenario mode (FR-DEV-041), validation outcomes in the impact count and its property test (DSN-DVM-763, FR-RULE-074), `forge simulate` over UBTP (DSN-FRG-205); the finance scenarios of the simulator stay with VER-SCN-2000.
- **Supports:** EXIT-2-01, EXIT-2-15

### VER-CONF-8416 — Rule tests, coverage and change-set approvals in the kernel
- **Verifies:** DSN-DVM-764, FR-RULE-081…083, DSN-DVM-740, FR-FLOW-046
- **Suite:** SUITE-DVM-CONF · **Phase:** PH-2
- **Environment:** CI, in memory and on PostgreSQL 16
- **Procedure:**
  1. Run `cargo test -p ubos-dvm --test rule_tests` on both backends: a test fails when a rule changes the expected declaration; tests of the kinds `declarations`, `decision`, `validation`, `table` and `call` run without releasing an effect; the coverage lists the sheet blocks, table rows, attachments and validations no test exercises; a failing test blocks the merge of rule changes into a protected branch with `RULE.TESTS_FAILED` and the list of failed tests; a merge checks the attachments it brings and writes the timers of their ends.
  2. Run `cargo test -p ubos-dvm --test change_set_approvals` on both backends: without a declaration one approval is final (BPA 1.0-rc9); declared requirements use the approval path of VER-CONF-8410 — eligibility, makers, the preview, the sequence, rejections; a changed declaration voids earlier approvals; a change set has approval tasks; the merge commit carries the approval evidence.
  3. Compare the approval evidence of a merge commit with that of a commit applying a pending change: one schema (FR-FLOW-046).
- **Pass criterion:** 100% pass on both backends.
- **Evidence:** PH-2 step 5d (DEC-103; finding C-8 of DEC-102): `crates/ubos-dvm/tests/rule_tests.rs` 5 of 5 and `crates/ubos-dvm/tests/change_set_approvals.rs` 5 of 5 in memory and on PostgreSQL; report `verify/reports/ph2-5/` §2. BPA 1.0-rc9 has no clause for rule tests, so there are no vectors (finding G-5). Open: where the target declares no requirements, change sets keep the approval of STD-VER-021 (finding G-1), and agent change-set reviews are not built, so FR-FLOW-046 is verified for declared requirements only; the Forge part of DSN-DVM-764 (G-9).
- **Supports:** EXIT-2-15

### VER-CONF-8417 — Effects after commit, connectors and calls before commit in the kernel
- **Verifies:** STD-TXN-050, STD-TXN-051, STD-TXN-070, STD-ISA-090, DSN-DVM-536, FR-TXN-053
- **Suite:** SUITE-DVM-CONF · **Phase:** PH-2
- **Environment:** CI, in memory and on PostgreSQL 16
- **Procedure:**
  1. Run the vectors of STD-TXN-050, -051, -070 and STD-ISA-090 of the release in implementation on both backends.
  2. Run `cargo test -p ubos-dvm --test effects` on both backends: effects are released by the commit under stable identifiers; a call after commit is an effect delivered under its identifier; a failed process compensates its calls last call first; a compensation that cannot be made is queued and delivered; a process that commits settles its calls; an attempt that is retried compensates its calls under its own keys; the sweep decides the calls of processes that did not end; a bulk process commits in children and resumes after the last; an all-or-nothing bulk process changes the target once.
- **Pass criterion:** 100% pass on both backends with identical outcomes.
- **Evidence:** PH-2 step 6b (DEC-105): STD-TXN-050 7 of 7, STD-TXN-051 5 of 5, STD-TXN-070 6 of 6 and STD-ISA-090 18 of 18 vectors in memory and on PostgreSQL (`verify/reports/ph2-6/runs/`); `crates/ubos-dvm/tests/effects.rs` (9 tests) on both backends in the workspace runs; report `verify/reports/ph2-6/` §2. Open: the fault test of DSN-DVM-536 with a killed node (FAULT), the node's delivery of connector effects and its sweep job (PH-2 step 12), findings F-2, F-6, F-8.
- **Supports:** EXIT-2-01, EXIT-2-15

### VER-CONF-8418 — Sagas in the kernel
- **Verifies:** STD-TXN-080, STD-TXN-081, DSN-DVM-564, DSN-DVM-565, DSN-DVM-566, DSN-NOD-230, FR-TXN-061, FR-TXN-062, FR-TXN-063, FR-TXN-064
- **Suite:** SUITE-DVM-CONF · **Phase:** PH-2
- **Environment:** CI, in memory and on PostgreSQL 16
- **Procedure:**
  1. Run the vectors of STD-TXN-080 and -081 of the release in implementation on both backends.
  2. Run `cargo test -p ubos-dvm --test sagas` on both backends: a saga runs each step as its own commit and resumes after a crash; a failed step compensates the completed steps in reverse order; the state of a saga is written by its execution only; a step without a compensation followed by another step is a warning; a timeout is recorded first and fences the late step process; a timeout after the step committed is void; a step that declares escalation ends the saga `escalated` and is resolved; a failed saga is skipped or cancelled by a resolution; a compensation is retried and its last failure ends the saga `failed`; the timer job resumes a saga whose execution stopped; two coordinators of one saga make every transition once; a timeout races the commit of the late step process; on PostgreSQL a saga survives the node that ran it.
  3. Compare the cases of two coordinators and of the timeout race with the properties of VER-FORM-0101.
- **Pass criterion:** 100% pass on both backends with identical outcomes.
- **Evidence:** PH-2 step 6c (DEC-105): STD-TXN-080 13 of 13 and STD-TXN-081 17 of 17 vectors in memory and on PostgreSQL (`verify/reports/ph2-6/runs/`); `crates/ubos-dvm/tests/sagas.rs` (14 tests) on both backends in the workspace runs; report `verify/reports/ph2-6/` §2. Open: the fault test with a killed coordinator node (FAULT of DSN-DVM-564, -565, DSN-NOD-230); the surfaces of the saga list (FR-TXN-064 is verified through the kernel operations only); findings SG-1…SG-10.
- **Supports:** EXIT-2-01, EXIT-2-15

### VER-CONF-8419 — Workflows and work timers in the kernel
- **Verifies:** STD-TXN-090, STD-TXN-091, STD-TXN-092, DSN-DVM-750, DSN-DVM-751, DSN-DVM-752, DSN-DVM-753, DSN-NOD-227, FR-FLOW-061, FR-FLOW-062, FR-FLOW-063, FR-FLOW-064
- **Suite:** SUITE-DVM-CONF · **Phase:** PH-2
- **Environment:** CI, in memory and on PostgreSQL 16
- **Procedure:**
  1. Run the vectors of STD-TXN-090, -091 and -092 of the release in implementation on both backends, and the vectors of the UBTP kinds `start_workflow`, `deliver_event` and `complete_task` (STD-PROTO-014).
  2. Run `cargo test -p ubos-dvm --test workflows` on both backends: a join fires once and every step is committed; a buffered event completes a later wait; a timer is claimed under a lease and fires once; a timer follows the business calendar; an interrupted instance resumes and its action runs once; a human-task step has a task; generated process identifiers do not repeat after a reopen; a timer survives a reopen.
- **Pass criterion:** 100% pass on both backends with identical outcomes.
- **Evidence:** PH-2 step 6d (DEC-105): STD-TXN-090 18 of 18, STD-TXN-091 14 of 14 and STD-TXN-092 6 of 6 vectors in memory and on PostgreSQL (`verify/reports/ph2-6/runs/`); `crates/ubos-dvm/tests/workflows.rs` (8 tests) on both backends in the workspace runs; report `verify/reports/ph2-6/` §2. Open: the fault test of DSN-DVM-750 with a killed node (FAULT); the benchmarks of DSN-DVM-752 (10,000 waiting instances) and DSN-NOD-227 (10,000 timers); FR-FLOW-071 (dialogues, DSN-DVM-735) is not built and not verified (finding WF-2); findings WF-1…WF-12.
- **Supports:** EXIT-2-01, EXIT-2-15

### VER-CONF-8420 — Replay to a subscription, replay safety and projection backfill
- **Verifies:** FR-EVT-071, FR-EVT-072, FR-EVT-073, DSN-NOD-206, DSN-NOD-207
- **Suite:** SUITE-DVM-CONF · **Phase:** PH-2
- **Environment:** CI, in memory and on PostgreSQL 16
- **Procedure:**
  1. Run `cargo test -p ubos-dvm --test replay` on both backends: the events of a range are read in release order; a replay delivers each event once with the flag and without external effects; a backfill beside live writes equals a rebuild at the switch; an interrupted chunk is repeated without a trace; an async projection is brought forward and read at its watermark; every branch is backfilled from its fork point; the class projections of a deferred VAE wait for their backfill; any interleaving of chunks and commits gives the rows of a rebuild.
  2. Run the unit tests of `ubos-dvm::replay` and `ubos-node::replay` (what the trigger of a replayed delivery suppresses and how progress is counted; on the node, a replay delivers each event once to the subscription without external effects, a subscription may allow the effects of its replays, and the range and the request are checked).
- **Pass criterion:** 100% pass on both backends.
- **Evidence:** PH-2 step 6e (DEC-105): `crates/ubos-dvm/tests/replay.rs` (8 tests) on both backends and the unit tests of the two modules in the workspace runs; report `verify/reports/ph2-6/` §2. BPA 1.0-rc10 has no clause for the replay of events, the replay flag or backfill, so there are no vectors (finding RP-1). Open: a case of SUITE-NOD-EVENTS over the operator routes (IF-NOD-065); the acceptance of DSN-NOD-207 at 10 M objects and for search indexes; `emit.notify` and `ask.model` in a replayed delivery (findings RP-5, RP-9 and the owner decision of `verify/reports/ph2-6/` §4).
- **Supports:** EXIT-2-15

### VER-CONF-8421 — Claimed vectors of the latest release candidate in memory and on PostgreSQL
- **Verifies:** all STD clauses the kernel claims of the latest BPA 1.0 release candidate; FR-STD-011, MET-QUAL-022
- **Suite:** SUITE-DVM-CONF · **Phase:** PH-2
- **Environment:** CI and workstation, in memory and on PostgreSQL 16, release build
- **Procedure:**
  1. Run the conformance test of the release the kernel claims (STD-CONF-004) in memory and `forge conform --backend postgres` on PostgreSQL over every vector file of the release.
  2. Compare the outcome of every vector on the two backends.
  3. Compare the claimed set with the claimed set of the previous release candidate: no clause claimed before is dropped (0 regressions).
- **Pass criterion:** 100% of the claimed vectors pass on both backends; the outcomes of all vectors are identical on the two backends; 0 regressions.
- **Evidence:** PH-2 step 7f (DEC-107, DEC-108), BPA 1.0-rc11: the conformance test (`crates/ubos-forge/tests/conformance.rs`, release in implementation 1.0-rc11) runs 2,349 claimed vectors and all pass (2,123 on 1.0-rc10 at the end of step 6); signed runner reports of every vector file, release build, `verify/reports/ph2-7/runs/7f-memory.json` (2,382 pass, 80 fail, 102 not applicable of 2,564 files) and `7f-postgres.json` (2,381 / 81 / 102); the 2,349 claimed vectors pass on both backends with identical outcomes (EXIT-2-20). Claimed in addition to the set of 1.0-rc10: STD-CLS-050, -060, -061, -062 (step 7b), STD-TXN-093 and STD-PKG-001…004, -010…012, -020…023, -030, -031, -040, -050; no clause claimed before is dropped, and the only vector of the earlier claim that is not run is VER-CONF-3003, which 1.0-rc11 supersedes by -3004. Outside the claim because they name an unclaimed clause: VER-CONF-6506 (STD-VER-082, `upstream_changes`, not applicable) and the vectors of STD-PKG-024, -032, -041, -051, STD-ISA-101 and STD-TXN-052 (PH-3, DEC-108). At step 7 the outcomes of all files were identical on the two backends except one unclaimed vector, VER-CONF-2841 (STD-TXN-052), which passed in memory and failed on PostgreSQL because the stored process record did not keep the whole trigger (finding K11-13); step 22b closed it (VER-CONF-8426). Report `verify/reports/ph2-7/README.md` §2. **Step 23 rerun (DEC-113, release build of `c3376c2`):** signed runner reports `verify/reports/ph2-23/runs/conformance-memory.json` and `conformance-postgres.json` — 2,564 files, 2,382 pass, 80 fail, 102 not applicable on each backend; the 2,349 claimed vectors pass on both backends (0 fail, 0 not applicable); the outcome of every file is identical on the two backends; both signatures verify; no outcome differs from the runs of step 22b. The conformance test runs 2,349 vectors and passes in memory and with `UBOS_TEST_DATABASE`. Comparison `verify/reports/ph2-23/conformance.md` by `verify/tools/conf_compare.py`. The pass criterion is met in full.
- **Supports:** EXIT-2-20

### VER-SCN-2300 — Leave-request scenario family and leave balances
- **Verifies:** MET-BIZ-006, MET-QUAL-023; FR-LEAVE-011…013, FR-LEAVE-021…023, FR-LEAVE-031…034, FR-LEAVE-041…044, FR-LEAVE-051, FR-LEAVE-052; FR-LEDG-051, FR-LEDG-061, FR-LOC-041, FR-FLOW-041, FR-FLOW-042, FR-FLOW-043, FR-FLOW-081, FR-FLOW-082, FR-RULE-041, FR-TXN-053, FR-MODEL-082, FR-MODEL-083, FR-PKG-031, FR-PKG-041, FR-PKG-061
- **Suite:** SUITE-PH2-LEAVE · **Phase:** PH-2
- **Environment:** CI and workstation, in memory and on PostgreSQL 16; single node
- **Procedure:**
  1. Pack, sign and verify the `leave` Buk with Forge and install it through its install plan.
  2. Load the leave sample organisation (`buks/leave/sample/`) and run every scenario of the leave-request family, SCN-601 … SCN-608, with the 45 requests of the sample year through the API and the Forge commands, against the requirements FR-LEAVE-011 … FR-LEAVE-052: requests refused for an insufficient balance, approvers chosen by the decision table, no self-approval, escalation after two business days, deduction posted on approval and reversed on cancellation, the annual grant and the year-end carry-over.
  3. At 2027-07-01 of the sample year, upgrade the Buk to version 1.1, which adds `reason_code` to the leave request, and read the requests written before the upgrade through the lens (SCN-608).
  4. Compare every leave balance of the sample organisation (24 balances at 12 month ends, the days lapsed and the days carried over), the outcome of every request and every ledger entry with the expected results (`expected-balances.csv`, `expected-requests.csv`, `expected-ledger.csv`).
- **Pass criterion:** all scenarios pass on both backends with identical outcomes; 0 balances, 0 request outcomes and 0 ledger entries differ from the expected results (MET-BIZ-006).
- **Evidence:** PH-2 step 22c (DEC-111): the demonstration `buks/leave/demo/run.py` starts a `dev`-preset Server, installs `leave` 1.0.0 through its install plan and a change set approved by a second administrator, loads the sample organisation, goes through 2027 day by day on the test clock of the node (IF-NOD-069) with the 45 requests and their 53 actions as the 12 employees, upgrades to 1.1.0 on 2027-07-01 and closes the year with the two scheduled jobs. Reports `verify/reports/ph2-22/runs/22c-memory.json` and `22c-postgres.json`: 53 checks pass on each backend; 45 of 45 request outcomes (32 approved, 4 rejected, 6 refused, 3 cancelled; approval steps, deciders, 5 escalations and the 10 refusals with their registered codes), 90 of 90 ledger entries and 24 of 24 balance rows (12 month ends, days lapsed, days carried over) equal the expected results on both backends; the requests R001 … R020 written under 1.0 read `reason_code: none` after the upgrade. The archive roots and the verification records are in the reports; notes and the findings DM-1 … DM-9 in `verify/reports/ph2-22/22c-demo.md`. CI runs the demonstration on both backends. **Step 23 rerun (DEC-113, release build of `c3376c2`):** `verify/reports/ph2-23/runs/leave-demo-memory.json` and `leave-demo-postgres.json` — 53 of 53 checks, 45 of 45 requests, 90 of 90 ledger entries and 24 of 24 balance rows equal the expected results on each backend, with identical outcomes; `build.sh` builds and verifies both versions and the upgrade with the archive roots of step 22 (`verify/reports/ph2-23/runs/leave-build.txt`). Result per scenario `verify/reports/ph2-23/scenarios.md` by `verify/tools/scn_leave.py`: SCN-601 … SCN-608 pass in memory and on PostgreSQL. Not asserted by a check of the demonstration: postcondition 1 of SCN-608 (the stored content of R001 … R020 byte-identical before and after the upgrade); alternate flow A2 of SCN-608 runs in `forge test` in memory only (finding AC-1 of `verify/reports/ph2-23/README.md`). **Step 23d (DEC-114):** the demonstration asserts both: before and after the merge of the upgrade it reads the stored versions of the requests and of the 24 balance objects (a list is not lensed) and the entries of the 26 ledger accounts — the 19 requests of R001 … R020 that were stored (one was refused at submission) have the same stored body and version hash and no `reason_code` (postcondition 1), and the balance objects and the ledger entries are equal (postcondition 2). Reports `verify/reports/ph2-23/runs/23d-demo-memory.json` and `23d-demo-postgres.json`: 55 of 55 checks on each backend, 45 of 45 requests, 90 of 90 ledger entries and 24 of 24 balance rows.
- **Supports:** EXIT-2-21

### VER-CONF-8422 — Schema evolution and lenses in the kernel
- **Verifies:** STD-CLS-050, STD-CLS-060, STD-CLS-061, STD-CLS-062, DSN-DVM-120, DSN-DVM-121, DSN-DVM-122, DSN-DVM-124, FR-MODEL-081, FR-MODEL-082, FR-MODEL-083, FR-MODEL-084, FR-MODEL-085, FR-MODEL-086
- **Suite:** SUITE-DVM-CONF · **Phase:** PH-2
- **Environment:** CI, in memory and on PostgreSQL 16
- **Procedure:**
  1. Run the vectors of STD-CLS-050, -060, -061 and -062 of the release in implementation on both backends: the classification of class changes and its outcomes (`MODEL.LENS_REQUIRED`, `MODEL.MIGRATION_REQUIRED`), the nine lens operations forward and backward, reads in the current and in a named schema version, writes made in an older schema version, the alignment of a merge, and the totality report.
  2. Run `cargo test -p ubos-dvm --test lenses` on both backends: a lens stays in force after its `Lens` object ends; the schema version of a class is not lowered when an earlier declaration is loaded, and versions are then written in the later version and read in the earlier one; a one-way lens makes its step irreversible; the steps persist with the VAE and a reopened VAE reads through them with unchanged version hashes; a `dry_run` classifies without effect; a validation that reads an absent field is not violated (STD-EXPR-003).
- **Pass criterion:** 100% pass on both backends with identical outcomes.
- **Evidence:** PH-2 step 7b (DEC-107): the vectors that reach the clauses without the Buk operations pass in memory and on PostgreSQL — STD-CLS-050 13 of 13, STD-CLS-060 21 of 21, STD-CLS-061 11 of 11, STD-CLS-062 6 of 6 (`verify/reports/ph2-7/runs/7b-lens-memory.json`, `7b-lens-postgres.json`); `crates/ubos-dvm/tests/lenses.rs` (6 tests) on both backends in the workspace runs; notes `verify/reports/ph2-7/7b-lenses.md`. Open: the six vectors of BPA 1.0-rc11 that reach the clauses through a Buk upgrade (VER-CONF-6500…6503, -6521, -6525) waited for the Buk lifecycle of step 7c and pass on both backends since it (VER-CONF-8423); DSN-DVM-108 (the impact report beyond the classification) and DSN-DVM-123 with FR-MODEL-087 (the migration process of a breaking change) are not built; findings LN-1…LN-10. PH-2 step 7f: in the runs of every vector file (`runs/7f-memory.json`, `7f-postgres.json`) all vectors that name the clauses pass on both backends — STD-CLS-050 15 of 15, -060 21 of 21, -061 14 of 14, -062 7 of 7.
- **Supports:** EXIT-2-20

### VER-CONF-8423 — Buk packages in the kernel
- **Verifies:** STD-PKG-001, STD-PKG-002, STD-PKG-003, STD-PKG-004, STD-PKG-010, STD-PKG-011, STD-PKG-012, STD-PKG-020, STD-PKG-021, STD-PKG-022, STD-PKG-023, STD-PKG-030, STD-PKG-031, STD-PKG-040, STD-PKG-050, DSN-FRG-301, DSN-FRG-303, DSN-FRG-304, DSN-FRG-305, DSN-FRG-306, DSN-FRG-307, DSN-DVM-134, DSN-NOD-420, FR-PKG-011, FR-PKG-012, FR-PKG-013, FR-PKG-014, FR-PKG-021, FR-PKG-022, FR-PKG-023, FR-PKG-031, FR-PKG-032, FR-PKG-033, FR-PKG-042, FR-PKG-044, FR-PKG-051, FR-PKG-053, FR-PKG-061, FR-PKG-063, FR-PKG-071, FR-PKG-072
- **Suite:** SUITE-DVM-CONF · **Phase:** PH-2
- **Environment:** CI, in memory and on PostgreSQL 16
- **Procedure:**
  1. Run the vectors of the STD-PKG clauses of the release in implementation (VER-CONF-6300…6585) on both backends: the manifest and the archive, signatures, version ranges, the resolution with its lock and its conflicts, staging through a loader branch with the plan, the permissions and the namespaces, the merge of the change set, upgrade with class changes and lenses, the revert of an installation, an upgrade and a removal, removal with dependency protection, and the verification record.
  2. Run `cargo test -p ubos-dvm --test packages` on both backends: trust, class ownership, archives and what a change set stages persist with the VAE and gate a reopened VAE; an upgrade after the reopen is compared with the stored archive and one revert returns the earlier version; a staging that fails takes back the classes its trial declared, also for a host that reopens the VAE; a Buk is removed after its dependents and its data is read-only; the record of a genesis Buk is written once and its classes are not gated.
  3. Bootstrap a Server and read the genesis Buks `system` and `ontology` as `BukInstallation` objects (SCN-001 of `verify/scenarios/server/scn_server.py`, the bootstrap check of `crates/ubos-node/ops/ops_suite.py`).
- **Pass criterion:** 100% of the vectors of the claimed clauses pass on both backends with identical outcomes; the vectors of the clauses deferred to PH-3 (STD-PKG-024, -032, -041, -051; DEC-108) are not counted.
- **Evidence:** PH-2 step 7c (DEC-107, DEC-108): `verify/reports/ph2-7/runs/7c-pkg-memory.json`, `7c-pkg-postgres.json` (the 176 vectors VER-CONF-6300…6585) — every vector of STD-PKG-001…004, -010…012, -020…023, -031, -040 and -050 passes on both backends; STD-PKG-030 7 of 8, the eighth (VER-CONF-6506) not applicable because it uses `upstream_changes` of STD-VER-082; the six vectors that reach the lens clauses through a Buk upgrade (VER-CONF-6500…6503, -6521, -6525) pass; `crates/ubos-dvm/tests/packages.rs` (4 tests) on both backends in the workspace runs; notes and findings PK-1…PK-12 in `verify/reports/ph2-7/7c-packages.md`. PH-2 step 7f: the 15 clauses are claimed by the conformance test on BPA 1.0-rc11 (139 vectors that name STD-PKG clauses in the claimed set, all pass on both backends; `runs/7f-memory.json`, `7f-postgres.json`); VER-CONF-6506 stays outside the claim (STD-VER-082).
- **Supports:** EXIT-2-20

### VER-CONF-8424 — A Forge project as a Buk: new, pack, sign, verify, install, upgrade
- **Verifies:** FR-DEV-011, DSN-FRG-001, DSN-FRG-002, DSN-FRG-301, DSN-FRG-302, DSN-FRG-304, DSN-FRG-305, DSN-FRG-307, FR-PKG-012, FR-PKG-042, FR-PKG-061
- **Suite:** SUITE-FRG-CLI · **Phase:** PH-2
- **Environment:** CI, in memory
- **Procedure:**
  1. Run `cargo test -p ubos-forge --test buk`. The `forge` binary scaffolds `acme.leave` with `forge new`; `forge check` and `forge test` pass on the project as written; `forge pack` runs twice and the two files are compared byte by byte, the index being ordered by path.
  2. `forge verify` of the unsigned archive ends with exit status 1 and the failed check `signature`; `forge sign` signs with the publisher key; `forge verify` with the DID document of the publisher gives the ten checks in the order of STD-PKG-050 and the status `verified`.
  3. An in-memory VAE that trusts the publisher refuses the archive on `main` without the record (`PKG.NOT_VERIFIED`) and installs it with the record through a change set; the class, its validation and the seed are in force.
  4. The project is changed to version 0.2.0: a required field with a lens that gives stored objects a default, and a view. After check, test, pack, sign and `forge verify --previous`, the VAE upgrades; an object written under version 1 is read through the lens and, with `schema_version: 1`, as it was written.
  5. A project of `forge init` (no `[buk]` table) checks and tests as before and is refused by `forge pack` with `PKG.MANIFEST_INVALID`; a signer that is not the publisher is refused.
- **Pass criterion:** both tests pass; the two packed files are identical; the exit statuses are as stated.
- **Evidence:** PH-2 step 7d (DEC-107, DEC-108): `crates/ubos-forge/tests/buk.rs` (2 tests) in the workspace run; notes and findings FG-1… in `verify/reports/ph2-7/7d-forge.md`. Step 23 (DEC-112 item 4): the fixture Buk of the test is named `acme.stock`; the test passes (`verify/reports/ph2-23/runs/workspace-tests-memory.txt`).
- **Supports:** EXIT-2-21

### VER-CONF-8425 — The signer of a Buk verification record
- **Verifies:** STD-PKG-050, FR-PKG-061, FR-PKG-062, DSN-FRG-305
- **Suite:** SUITE-DVM-CONF · **Phase:** PH-2
- **Environment:** CI, in memory and on PostgreSQL 16
- **Procedure:**
  1. Run `cargo test -p ubos-dvm --test packages` on both backends, case `a_verification_record_is_signed_by_the_signer_the_caller_names`: a signer without a key, with a DID that is none or with a key identifier of another DID is refused; `buk_verify` with a signer gives a record whose `verified_by` and signature name that signer, the same for the same inputs; `main` does not admit the record before the VAE trusts the verifier (`buk_trust`, role `verifier`) and admits it afterwards; an engine of a host (`convention_verifier` off) does not admit a record signed by a node that keeps the public key of the conformance convention.
  2. Run the vectors of STD-PKG-050 and STD-PKG-051 on both backends: they give no signer and pass as before (the conformance adapter trusts its node).
  3. `forge verify --key --did --verifier` writes a record of that verifier and its DID document; `--key` without `--did` ends with exit status 2 (`verify/scenarios/server/scn_packages.py`).
- **Pass criterion:** the test passes on both backends; no vector of the package clauses that passed before fails.
- **Evidence:** PH-2 step 22b (DEC-111): `crates/ubos-dvm/tests/packages.rs` (5 tests) on both backends; the conformance runs of `verify/reports/ph2-22/runs/`; notes in `verify/reports/ph2-22/22b-kernel-server.md` §1.
- **Supports:** EXIT-2-21

### VER-CONF-8426 — The process record on PostgreSQL
- **Verifies:** STD-TXN-031, STD-CTX-012, DSN-DVM-501
- **Suite:** SUITE-DVM-CONF · **Phase:** PH-2
- **Environment:** CI, in memory and on PostgreSQL 16
- **Procedure:**
  1. Run every vector file of the release candidate in implementation with `forge conform` on both backends, every profile, and compare the outcome of each file.
  2. Check VER-CONF-2841 (STD-TXN-052 with STD-ISA-090): `process_info` of a replayed delivery has `trigger.replay` and `replay_id` on PostgreSQL as in memory.
  3. Run `cargo test --workspace` on PostgreSQL: the store migration 0030 is applied to a database of the earlier schema, and a process record written before it is read as before.
- **Pass criterion:** the outcomes of all vector files are identical on both backends (the difference of VER-CONF-2841 reported by PH-2 step 7 is gone); no workspace test fails.
- **Evidence:** PH-2 step 22b (DEC-111): `verify/reports/ph2-22/runs/22b-memory.json` and `22b-postgres.json` — 2,564 files, 2,382 pass, 80 fail, 102 not applicable on each backend with identical outcomes per file; notes in `verify/reports/ph2-22/22b-kernel-server.md` §2. Step 23 rerun: `verify/reports/ph2-23/conformance.md` — again identical outcomes per file.
- **Supports:** EXIT-2-20

### VER-CONF-8427 — Package routes of the Server
- **Verifies:** FR-PKG-014, FR-PKG-031, FR-PKG-032, FR-PKG-033, FR-PKG-042, FR-PKG-051, FR-PKG-061, FR-PKG-062, STD-PKG-020, STD-PKG-021, STD-PKG-022, STD-PKG-050, STD-CLS-061
- **Suite:** SUITE-NOD-PROTO · **Phase:** PH-2
- **Environment:** workstation or CI, a `dev`-preset Server in memory and on PostgreSQL 16
- **Procedure:**
  1. Run `verify/scenarios/server/scn_packages.py --binary <ubos-server> --forge <forge>` and again with `--database`: a Buk is scaffolded, packed and signed with Forge and taken through the Server over HTTP.
  2. The routes admit an administrator only; a request that names a signer, a principal or grants is refused; the node verifies the archive with its own key; `main` admits neither an archive without a record, nor a record signed with the key of the conformance convention, nor a record of a verifier the VAE does not trust, and admits the record of a verifier after `POST buks/trust`.
  3. The staging answers with the plan and the change set; the maker submits, a second principal approves and the merge installs the Buk over UBTP; the Buk is listed with its record, items and class origin; an object of its class is committed, its validation is in force, and the object is read over the REST facade.
  4. Version 0.2.0 with a lens is verified by the node against the installed version, staged as an upgrade and merged; the object written under version 1 is read through the lens over the REST facade; a removal is staged; the security log has the package operations.
- **Pass criterion:** every check of the part `packages` passes on both backends.
- **Evidence:** PH-2 step 22b (DEC-111): `verify/reports/ph2-22/runs/22b-scn-packages-memory.json` and `22b-scn-packages-postgres.json` (46 checks each, 0 failed); notes in `verify/reports/ph2-22/22b-kernel-server.md` §3.
- **Supports:** EXIT-2-21

### VER-CONF-8428 — Test clock and due work on request
- **Verifies:** FR-EVT-041, FR-EVT-043, FR-EVT-044, FR-FLOW-081, FR-FLOW-082, DSN-NOD-224, DSN-NOD-227, DSN-NOD-231
- **Suite:** SUITE-NOD-JOBS · **Phase:** PH-2
- **Environment:** workstation or CI, a `dev`-preset Server in memory and on PostgreSQL 16
- **Procedure:**
  1. Run `verify/scenarios/server/scn_packages.py` (part `clock`) on both backends: the test clock is set to a canonical instant; an instant in another form and a negative advance are refused.
  2. A task with a due time and an escalation step and a daily schedule are created. The clock is set to the slot of the schedule with `run: true`: the slot has fired and its job has run when the request returns, and the answer says that the failed attempt waits (`quiescent: false`). Three hours later nothing is due.
  3. The clock is set to the due time of the task: the task is overdue when the request returns, and the slot the clock passed has fired by the misfire policy. A day later the escalation step is applied, once; `POST clock/run` then applies nothing.
- **Pass criterion:** every check of the part `clock` passes on both backends.
- **Evidence:** PH-2 step 22b (DEC-111): the reports of VER-CONF-8427; notes and the way a script drives a year of time in `verify/reports/ph2-22/22b-kernel-server.md` §4.
- **Supports:** EXIT-2-21
- **Phase note:** PH-3 part 7b (DEC-126 item 2): two changes of the procedure. The test clock takes any RFC 3339 instant and answers it in canonical form since PH-3 step 6b (IF-NOD-069, DEC-124, finding SV-8), so step 1 checks that such an instant is taken and that what is no instant is refused; the script still expected the refusal of step 22b. The daily schedule of step 2 is an object of the genesis class `Schedule` (STD-TXN-095): a direct commit of it on `main` is refused with `VER.CHANGE_SET_REQUIRED`, and it reaches `main` by a change set a second administrator approves (DSN-NOD-224).

### VER-CONF-8429 — One became-effective event per segment start; an effect released once per identifier
- **Verifies:** STD-TIME-050, STD-TXN-050, DSN-DVM-534, FR-TIME-052, FR-TXN-051, FR-TXN-052
- **Suite:** SUITE-DVM-CONF · **Phase:** PH-2
- **Environment:** CI, in memory and on PostgreSQL 16
- **Procedure:**
  1. Run `cargo test -p ubos-dvm --test became_effective` on both backends. An object of a class that emits `BecameEffective` gets two future-dated versions by two commits, so that the second commit leaves the future segment of the first in place and names its timer again; the clock passes both starts and the outbox is read twice.
  2. An effect is put into the outbox under the identifier a tick would give it, as a tick leaves it that stopped before it removed its timer; the clock passes the start and the outbox is read; the effect is acknowledged and released again under the same identifier.
  3. Run the events and the jobs suite of the node (`ubos-events-suite --suite events`, `--suite jobs`) on a database that holds the tenants of a run of `forge test verify/scenarios --backend ubtp`, and read their output.
- **Pass criterion:** one `BecameEffective` event per segment start on both backends, no timer left, the second read equal to the first; an effect released twice under one identifier is one effect, and none after its acknowledgement; the output of the two suites has no line with `NOD.STORAGE_UNAVAILABLE`.
- **Evidence:** PH-2 step 23d (DEC-114), finding AC-4 of step 23: `crates/ubos-dvm/tests/became_effective.rs` (2 tests) on both backends in the workspace runs `verify/reports/ph2-23/runs/23d-workspace-tests-memory.txt` and `-postgres.txt`; the suites `23d-events-suite.txt` and `23d-jobs-suite.txt` (release build as in CI; 15 of 15 and 13 of 13 cases, no storage error line) on the database that holds the tenants of the two UBTP scenario runs. The cause was a defect of the PostgreSQL store, not test isolation: notes in `verify/reports/ph2-23/23d-closing.md` §2.
- **Supports:** EXIT-2-15

### VER-CONF-8430 — BPA 1.0-rc11 changes to durable work in the kernel
- **Verifies:** STD-TXN-051, STD-TXN-060, STD-TXN-080, STD-TXN-081, STD-TXN-090, STD-TXN-091, STD-TXN-093, STD-CTX-012, FR-FLOW-063, FR-FLOW-064, FR-TXN-053, FR-TXN-061
- **Suite:** SUITE-DVM-CONF · **Phase:** PH-2
- **Environment:** CI, in memory and on PostgreSQL 16
- **Procedure:**
  1. Run every vector file of BPA 1.0-rc11 with `forge conform` on both backends and select the vectors of the clauses the kernel claims, with STD-TXN-093.
  2. Check the vectors of the changes of the release: timers with `due` and their recomputation at a calendar commit (STD-TXN-090, -091); the poison policy with `resume_workflow` (STD-TXN-093); the compensation keys of later attempts and the compensation of the calls of a pending change that is not applied (STD-TXN-051, -060); `applying_process`; deferred step processes of a saga, the branch in the outcome key, `cseq` and `commit_id` of an outcome, classes below `Saga` (STD-TXN-080, -081); the trigger and the parent in every replay (STD-CTX-012).
  3. Run `cargo test -p ubos-dvm --test workflows` on both backends: a poisoned step suspends its instance, the suspension is a task for the role `operations` and an event, and a resumption with a principal completes the task; a timer follows the business calendar of its branch.
- **Pass criterion:** 100% of the selected vectors pass on both backends with identical outcomes; no vector that passed before the step fails.
- **Evidence:** PH-2 step 7e (DEC-107, DEC-108): runner reports `verify/reports/ph2-7/runs/7e-before-memory.json`, `7e-after-memory.json` and `7e-after-postgres.json`; notes `verify/reports/ph2-7/7e-rc11-kernel.md` with the findings K11-1…. The conformance test itself moved to BPA 1.0-rc11 in step 7f (VER-CONF-8421): the vectors selected here are in its claimed set and pass on both backends (`runs/7f-memory.json`, `7f-postgres.json`); STD-TXN-093 12 of 12.
- **Supports:** EXIT-2-20

### VER-CONF-8437 — Close artefacts, matching breaks, impact sets and restatement in the kernel
- **Verifies:** STD-KIND-026, STD-KIND-027, STD-KIND-028, STD-TIME-031, STD-TIME-042, FR-LEDG-062, FR-LEDG-072, FR-TIME-042, FR-TIME-043, FR-TIME-044
- **Suite:** SUITE-DVM-CONF · **Phase:** PH-2
- **Environment:** CI, in memory and on PostgreSQL 16
- **Procedure:**
  1. Run every vector file of the latest release candidate with `forge conform` on both backends and select the claimed vectors of STD-KIND-026, STD-KIND-027, STD-KIND-028, STD-TIME-031 and STD-TIME-042.
  2. Check in these vectors: closing a period creates the close artefact with the frozen balances and the signed tag, and a later correction does not change it (FR-LEDG-062); a matching run returns the unmatched entries of each side as breaks, and an unmatch makes its entries candidates again (FR-LEDG-072); the impact set of a retroactive change is the transitive closure over the derivation records (FR-TIME-042); a restatement re-runs the impacted processes on a branch of kind `correction` and reports the old and the new body of each change with the materiality flag (FR-TIME-043); the restated result keeps its valid time, and the original stays readable on the source branch (FR-TIME-044; VER-CONF-1910, VER-CONF-1911).
  3. Run the cases `periods`, `matching` and `restatement` of `ubos-ledger-suite` against a Server on both backends: the same operations through the ledger routes.
- **Pass criterion:** 100% of the selected vectors pass on both backends with identical outcomes; the three cases pass on both backends.
- **Evidence:** PH-2 step 23d (DEC-114), from the signed reruns of step 23a (DEC-113; release build of `c3376c2`): `verify/reports/ph2-23/runs/conformance-memory.json` and `verify/reports/ph2-23/runs/conformance-postgres.json` — STD-KIND-026 10 of 10, STD-KIND-027 15 of 15, STD-KIND-028 11 of 11, STD-TIME-031 5 of 5, STD-TIME-042 8 of 8 claimed vectors pass on both backends; `verify/reports/ph2-23/runs/ledger-suite-memory.json` and `verify/reports/ph2-23/runs/ledger-suite-postgres.json` — the cases `periods`, `matching` and `restatement` pass (7 of 7 cases on each backend). Open: breaks as tasks with age, owner, category and resolution code (FR-LEDG-072); a read of the original result with `time=` after the correction branch is merged (FR-TIME-044); the property test of FR-TIME-042; the scenarios SCN-104 and SCN-107 — all with the finance scenarios in PH-3 (VER-SCN-2000).
- **Supports:** EXIT-2-15

### VER-CONF-8438 — File versions of a linking object on the Server
- **Verifies:** FR-FILE-011
- **Suite:** SUITE-NOD-FILES · **Phase:** PH-2
- **Environment:** workstation or CI, a Server on PostgreSQL 16
- **Procedure:**
  1. Run the case `file_versions` of `ubos-events-suite`: a file is attached to an object, the attachment is replaced by another file in a later commit, and the object is read at its head and at the earlier commit.
  2. Check that each read names the file of its version, that the two versions of the linking object differ, and that both files are downloaded with their content addresses.
- **Pass criterion:** the case passes.
- **Evidence:** PH-2 step 23d (DEC-114): the acceptance test of step 0b-2 (DEC-087, report `verify/reports/ph2-0b2/README.md`) had no verification item — a record gap. From the signed reruns of step 23a (DEC-113): `verify/reports/ph2-23/runs/ph1/events-suite-events.json` — the case `file_versions` passes on PostgreSQL (15 of 15 cases of the suite run). The program is the one of SUITE-NOD-EVENTS; the case is a conformance check of the file service.

### VER-CONF-8431 — Rollback of an upgrade: the kernel and the package routes of the Server
- **Verifies:** STD-PKG-031, STD-CLS-061, FR-PKG-044
- **Suite:** SUITE-DVM-CONF · **Phase:** PH-2
- **Environment:** workstation or CI, the kernel and a `dev`-preset Server, each in memory and on PostgreSQL 16
- **Procedure:**
  1. Run `verify/scenarios/server/scn_packages.py` (part `rollback`) on both backends. A neutral Buk `acme.widgets` is scaffolded, packed and signed with Forge at 0.1.0 and at 0.2.0, which adds a required field with a lens and changes the seed. 0.1.0 is installed through its change set and a record is written; the upgrade to 0.2.0 is merged and ten records are written under the new schema; the upgrade change set is reverted over UBTP (`mutate {revert: {change_set}}`).
  2. Check after the revert: the Buk record names 0.1.0, its archive root and its schema versions again; its content is that of 0.1.0 (the lens and the migration are gone); the seed and the record written under 0.1.0 have the stored versions they had before the upgrade (the same version hash and stored body); the schema version of the class is not lowered, so a read gives the current shape through the lens (STD-PKG-031); the ten records remain readable and are stored as written; a write in schema version 1 is accepted.
  3. A third Buk `acme.gizmos` is installed at 0.1.0 and upgraded to 0.2.0 with a lens declared one-way: the plan states `reversible: false`; the revert of the upgrade change set is refused.
  4. Run `cargo test -p ubos-dvm --test packages an_upgrade_with_a_lens_is_rolled_back_and_its_data_stays_readable` on both backends: the same through the kernel operations, with the reads in schema version 1 (`read {schema_version: 1}`) that the Protocol does not carry.
- **Pass criterion:** every check of the part `rollback` passes on both backends; the revert is one commit; the ten records written after the upgrade are readable after the rollback (FR-PKG-044 acceptance 1); the revert of the upgrade with the one-way lens answers `MODEL.LENS_REQUIRED` and changes nothing; the kernel test passes on both backends.
- **Evidence:** PH-2 step 23d (DEC-114), finding AC-5 of step 23: `verify/reports/ph2-23/runs/23d-scn-packages-memory.json` and `23d-scn-packages-postgres.json` (65 checks each, 19 of the part `rollback`); `crates/ubos-dvm/tests/packages.rs` (6 tests) in the workspace runs `23d-workspace-tests-memory.txt` and `-postgres.txt`. The scenario found a defect, fixed in the step: the revert of an upgrade that adds a required field and changes an object of the class failed with `MODEL.CONSTRAINT_VIOLATED`, because the restored versions were checked against the current declaration without their lens. Open (finding CL-1 of `verify/reports/ph2-23/23d-closing.md`): after the revert of an upgrade, a later upgrade that ships the same lens object is refused at staging (`QRY.NOT_FOUND_AT_TIME`), and the same version is refused for its loader branch (`TXN.ALREADY_EXISTS`).
- **Supports:** EXIT-2-15

### VER-FAULT-2102 — A crash of the coordinator at every commit of a saga
- **Verifies:** FR-TXN-061, FR-TXN-062, DSN-DVM-564, DSN-DVM-565, DSN-NOD-230
- **Suite:** SUITE-DVM-FAULT · **Phase:** PH-2
- **Environment:** CI, in memory and on PostgreSQL 16
- **Procedure:**
  1. Run `cargo test -p ubos-dvm --test sagas fault_` on both backends. A saga of three steps on two counters runs without a crash: its outcomes, the counters, the head of its branch and the number of commits N are the reference.
  2. For every k from 1 to N − 1 the same saga runs on a fresh VAE and its coordinator is killed after commit k — between two steps, and between the commit of a step process and the commit that records its outcome. On PostgreSQL the engine and its connections are dropped and another engine opens the VAE; in memory, where the store lives in the engine, the run is interrupted. The engine that continues is past the lease; the timer job (`timers_run`) takes the saga over through its resume timer. Each k is run a second time with a second crash one commit after the first.
  3. The same with a saga whose third step fails, so that the crash points cover the forward steps and each compensation.
- **Pass criterion:** at every crash point, on both backends: the saga ends `completed`, or `compensated` for the failing saga, with the outcomes of the run without a crash, one process per recorded outcome, the same counters (each step and each compensation applied once), the same head of the branch (no commit more), no timer left, and a further run of the timer job and of the saga changes nothing.
- **Evidence:** PH-2 step 23d (DEC-114), finding AC-5 of step 23: `crates/ubos-dvm/tests/sagas.rs`, tests `fault_a_crash_at_any_commit_of_a_saga_runs_every_step_once` (19 crash points of 11 commits) and `fault_a_crash_at_any_commit_of_a_compensation_compensates_once`, on both backends in `verify/reports/ph2-23/runs/23d-workspace-tests-memory.txt` and `-postgres.txt`. The crash is a dropped engine, not a killed operating-system process; a saga on a killed Server process is covered by the node's leader and timer loops of SUITE-NOD-JOBS, not by this item. The simulation that FR-TXN-061 also states (SIM) is not built.
- **Supports:** EXIT-2-15

### VER-FAULT-2103 — A crash with workflow instances waiting on timers and between steps
- **Verifies:** FR-FLOW-062, DSN-DVM-750, DSN-DVM-751, DSN-NOD-227
- **Suite:** SUITE-DVM-FAULT · **Phase:** PH-2
- **Environment:** CI, in memory and on PostgreSQL 16
- **Procedure:**
  1. Run `cargo test -p ubos-dvm --test workflows fault_` on both backends. Four instances are in flight on one counter, each adding a different power of ten: one waits on a timer; one waits on a timer started later; one stands between two steps, with the commit of its action made and the commit of the instance not; one waits for an event.
  2. The node is killed (on PostgreSQL the engine is dropped and another opens the VAE) and the due work is run: the instance between two steps continues. At the due time of both timers the node claims them under a lease, fires one and is killed; the due work is run within the lease and after it; the claim of the killed node is fired late. After a third crash the event is delivered, twice. After a fourth crash the due work is run again.
- **Pass criterion:** on both backends every instance ends `completed` with its action applied once (the counter is the sum of the four amounts); the action that had committed before the crash is not run again and its result is taken; nothing fires while the lease of the killed node holds, the other node fires the timer after it and the late claim is refused; the timers fire with their original due times; the repeated event and the last run change nothing.
- **Evidence:** PH-2 step 23d (DEC-114), finding AC-5 of step 23: `crates/ubos-dvm/tests/workflows.rs`, test `fault_instances_in_flight_continue_once_after_a_crash`, on both backends in `verify/reports/ph2-23/runs/23d-workspace-tests-memory.txt` and `-postgres.txt`. The crash is a dropped engine, not a killed operating-system process. The simulation that FR-FLOW-062 also states (SIM) is not built.
- **Supports:** EXIT-2-15

### VER-SCN-2000 — Basic Finance scenario family and accounting correctness
- **Verifies:** SCN-501, SCN-502, SCN-503, SCN-504, SCN-505, SCN-506, SCN-507, SCN-508, SCN-509, SCN-510, SCN-012, MET-BIZ-003; FR-LEDG-011, FR-LEDG-013, FR-LEDG-021, FR-LEDG-031, FR-LEDG-041, FR-LEDG-051, FR-LEDG-052, FR-LEDG-053, FR-LEDG-061, FR-LEDG-062, FR-LEDG-063, FR-LEDG-071, FR-LEDG-072, FR-LEDG-073, FR-LEDG-074, FR-TIME-021, FR-TIME-031, FR-TIME-034, FR-TIME-041, FR-TIME-042, FR-RULE-071, FR-RULE-072, FR-RULE-073, FR-FLOW-043, FR-FLOW-044, FR-FLOW-045, FR-ANL-031, FR-ANL-032
- **Suite:** SUITE-PH2-FINANCE · **Phase:** PH-5
- **Environment:** ENV-REF-SERVER (HA) with the Northwind sample company and WL-FIN-M
- **Procedure:**
  1. Install the Forge-verified `finance` Buk through a change set.
  2. Run each scenario's main and alternate flows via SDK scripts and Playwright through the Web Workspace.
  3. After SCN-506 export the trial balance, balance sheet, income statement, cash-flow statement, statement of equity, AR and AP agings and the 1099 summary, and compare them line by line with the expected results signed by the accounting reviewer.
  4. For SCN-508 and SCN-509 compare the "as known on" and simulated statements with the independently computed values.
  5. For SCN-510 compare revaluation gains and losses with the reference workbook.
  6. Assert in every period that total debits equal total credits.
- **Pass criterion:** all steps pass; every statement line equals the expected result to the cent (MET-BIZ-003 = 0).
- **Evidence:** scenario report with trace IDs; accounting-correctness report; reference workbook hash; Buk verification record.
- **Supports:** EXIT-2-16
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): the `finance` Buk is no longer built in PH-2.
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): the `finance` Buk, its scenarios and the comparison with the owner's Java system (DEC-026) are deferred.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): the `finance` Buk, its scenarios and the comparison with the owner's Java system (DEC-026) stay deferred.

### VER-SCN-2100 — Contract scenario family
- **Status:** Deferred (DEC-022). Kept with its number for the contract package; it verifies nothing until a decision schedules that package.
- **Suite:** SUITE-PH2-CONTRACTS · **Phase:** deferred
- **Procedure:**
  1. Install the verified `contracts` Buk; run SCN-201…208; verify executed PDFs with the independent verifier offline.
- **Pass criterion:** all steps pass; independent verification succeeds.
- **Evidence:** scenario report; verifier report.

### VER-INSP-0002 — Buk purity of the kernel
- **Verifies:** CST-005, MET-BIZ-001, MET-BIZ-005
- **Suite:** SUITE-PH2-LEAVE · **Phase:** PH-2
- **Environment:** repository
- **Procedure:**
  1. Scan kernel crates for finance identifiers (account, journal, invoice, bill, vendor, customer, 1099, depreciation, revaluation, sales tax) outside tests, fixtures and generic ledger primitives defined by the standard.
  2. Review every kernel change of PH-2 tagged "kernel gap" and confirm it is generic and standardised.
- **Pass criterion:** 0 findings.
- **Evidence:** inspection record `verify/reports/ph2-23/purity.md` (PH-2 step 23b, DEC-113; commit `c3376c2`): the scan `verify/tools/purity_scan.py` over every tracked file under `crates/`, tests and fixtures included, for leave, employee, department, manager, entitlement, carry-over, holiday, approver ladder and the names the `leave` Buk declares — 176 hits, each classified (the English verb, leaves of a hierarchy, the business calendar of STD-EXPR-005, test data), **0 findings**; 170 of the hits are on lines older than the re-planning of DEC-108. Step 2: no change is tagged "kernel gap" (RSK-028 did not occur); the 12 files changed under `crates/` for step 22b are generic and specified by interface items (IF-DVM-073, IF-FRG-010, IF-NOD-067 … 069). The two non-functional mentions of step 22 were renamed first (DEC-112 item 4). Result: pass for the `leave` Buk (MET-BIZ-005); the scan for finance identifiers (MET-BIZ-001) is due in PH-3.
- **Supports:** EXIT-2-21
- **Phase note:** DEC-108: PH-2 builds the `leave` Buk instead of the `finance` Buk. In PH-2 the scan of step 1 covers the identifiers of the `leave` Buk (employee, department, manager, leave type, leave request, entitlement, carry-over) and the item supports EXIT-2-21 (MET-BIZ-005) in place of the withdrawn EXIT-2-04; the scan for finance identifiers (MET-BIZ-001) is repeated in PH-3 when the `finance` Buk is built. The suite was SUITE-PH2-FINANCE.

### VER-BENCH-2100 — Throughput, freshness and experience latency
- **Verifies:** NR-PERF-003, NR-PERF-013, NR-PERF-014, NR-PERF-015, NR-PERF-016, NR-PERF-017
- **Suite:** SUITE-NOD-BENCH · **Phase:** PH-5
- **Environment:** ENV-REF-SERVER, ENV-REF-WAN, developer workstation (developer loop)
- **Procedure:**
  1. Sustain 2,000 commits/s and 5,000 ledger entries/s for 30 minutes.
  2. Measure commit-to-searchable, detail-view server time, commit-to-client update over WAN, the developer loop for the reference Buk, and simulation throughput on WL-FIN-M.
- **Pass criterion:** all six NR targets met (MET-PERF-020…023).
- **Evidence:** benchmark report.
- **Supports:** EXIT-2-05
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): the external verification and the benchmarks (steps 18 and 19 of UBS-PH-2 §11) are deferred.
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): the benchmarks at scale are deferred.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): the benchmarks at scale are not needed by the steps of UBS-PH-4 §11.

### VER-BENCH-0200 — Scale
- **Verifies:** NR-SCAL-001 (PH-2), NR-SCAL-003, NR-SCAL-004, NR-SCAL-005
- **Suite:** SUITE-DVM-BENCH · **Phase:** PH-5
- **Environment:** ENV-REF-SERVER (1 to 8 application nodes)
- **Procedure:**
  1. Load 50,000,000 current objects and 500,000,000 versions; re-run NR-PERF-001 and -002.
  2. Run 5,000 concurrent sessions with subscriptions.
  3. Scale application nodes 1→8 and measure read and commit scaling efficiency.
  4. Load a model of 5,000 classes and 10,000 sheet blocks; measure NR-PERF-009.
- **Pass criterion:** targets met; read efficiency ≥ 0.8, commit efficiency ≥ 0.6.
- **Evidence:** scale report.
- **Supports:** EXIT-2-06
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): the external verification and the benchmarks (steps 18 and 19 of UBS-PH-2 §11) are deferred.
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): the benchmarks at scale are deferred.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): the benchmarks at scale are not needed by the steps of UBS-PH-4 §11.

### VER-FAULT-2100 — HA fault matrix, split brain and rolling upgrade
- **Verifies:** NR-AVAIL-002, NR-AVAIL-003, NR-AVAIL-006, FR-OPS-031, FR-OPS-061, FR-OPS-062, DSN-NOD-624, DSN-NOD-625, DSN-NOD-630, DSN-NOD-632
- **Suite:** SUITE-NOD-OPS · **Phase:** PH-5
- **Environment:** ENV-REF-SERVER (HA)
- **Procedure:**
  1. Under WL-MIXED-OLTP kill application nodes, the database primary, and partition the primary from its standby.
  2. Perform a rolling minor upgrade and a faulty release that must roll back automatically.
- **Pass criterion:** no failed requests beyond client retries on node loss; ≤ 60 s write unavailability on primary loss; only the legitimate primary accepts writes; 0 minutes of planned downtime; automatic rollback succeeds.
- **Evidence:** fault report.
- **Supports:** EXIT-2-07
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): the HA Server, disaster recovery and tenant lifecycle (step 11 of UBS-PH-2 §11) are deferred.
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): high availability, disaster recovery and rolling upgrades are not needed by the single-node production deployment.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): high availability, disaster recovery and rolling upgrades are not needed by two packages on one single-node production Server.

### VER-FAULT-2101 — Disaster recovery drill
- **Verifies:** NR-DUR-002, NR-DUR-003, FR-OPS-063, DSN-NOD-626, SCN-406
- **Suite:** SUITE-NOD-OPS · **Phase:** PH-5
- **Environment:** ENV-REF-SERVER with standby site
- **Procedure:**
  1. Simulate loss of the primary site during load.
  2. Execute the DR runbook; measure RPO from the acknowledgement log and RTO from failure to service.
- **Pass criterion:** RPO and RTO within targets (MET-OPS-021).
- **Evidence:** DR drill report.
- **Supports:** EXIT-2-07
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): the HA Server, disaster recovery and tenant lifecycle (step 11 of UBS-PH-2 §11) are deferred.
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): high availability, disaster recovery and rolling upgrades are not needed by the single-node production deployment.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): high availability, disaster recovery and rolling upgrades are not needed by two packages on one single-node production Server.

### VER-SEC-2900 — Penetration test and supply chain
- **Verifies:** NR-SEC-001, NR-SEC-007 (SLSA L2), NR-SEC-011, CR-SOC2-004
- **Suite:** SUITE-NOD-PEN · **Phase:** PH-5
- **Environment:** ENV-REF-SERVER staging with production configuration
- **Procedure:**
  1. External pen test of UBTP, REST, Workspace, SSO and SCIM endpoints, file upload and webhooks.
  2. Verify SBOMs and signatures for all release artifacts and SLSA L2 provenance.
- **Pass criterion:** 0 open critical or high findings; 100% artifacts signed with SBOM and provenance.
- **Evidence:** pen-test report, supply-chain report.
- **Supports:** EXIT-2-08
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): the external verification and the benchmarks (steps 18 and 19 of UBS-PH-2 §11) are deferred.
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): the external verification (penetration test, accessibility audit, usability study) is deferred.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): the external verification (penetration test, accessibility audit, usability study) is not needed by the steps of UBS-PH-4 §11.

### VER-SCN-2200 — Privacy erasure and subject access
- **Verifies:** SCN-016, NR-PRIV-001, NR-PRIV-002, NR-PRIV-005, CR-GDPR-002, CR-GDPR-004, CR-CCPA-002, DSN-DVM-830, DSN-DVM-831
- **Suite:** SUITE-PH2-FINANCE · **Phase:** PH-5
- **Environment:** ENV-REF-SERVER
- **Procedure:**
  1. Create a sole-proprietor customer and a 1099 vendor with personal data (name, address, TIN) across versions, documents and ledger references.
  2. Produce a subject export; measure time.
  3. Approve erasure; verify values erased in all versions and exports, proofs still verify, ledger amounts and balances are unchanged, records under the IRS retention schedule are refused with the reason, and read logging recorded all personal reads.
- **Pass criterion:** export ≤ 1 h; technical erasure ≤ 24 h; 100% proofs verify; 100% personal reads logged.
- **Evidence:** privacy report.
- **Supports:** EXIT-2-09
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): protection (step 8 of UBS-PH-2 §11) is deferred.
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): protection (relationship authorization, masking, encrypted fields and crypto-shredding, access logging) and the privacy scenarios are not needed by small packages.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): protection (relationship authorization, masking, encrypted fields and crypto-shredding, access logging) and the privacy scenarios are not needed by the steps of UBS-PH-4 §11.

### VER-USE-2000 — Accountant and builder usability study
- **Verifies:** NR-USE-001, NR-USE-002, NR-USE-004, NR-USE-006, NR-USE-007
- **Suite:** SUITE-WSP-USE · **Phase:** PH-5
- **Environment:** ENV-REF-WAN with the HA Server
- **Procedure:**
  1. Run moderated sessions: ≥ 8 accountants and clerks, ≥ 8 approvers (controllers), ≥ 6 business architects (ASM-013).
  2. Core tasks: enter an invoice, enter and submit a journal, approve with diff, find a transaction, view a report as of a date, correct an error; builders: new class with lifecycle, 3 rules and views.
- **Pass criterion:** MET-USE-001…003 met; ≥ 85% can state next action after an error; 0 forbidden terms found by the vocabulary scan.
- **Evidence:** study report.
- **Supports:** EXIT-2-10
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): the external verification and the benchmarks (steps 18 and 19 of UBS-PH-2 §11) are deferred.
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): the external verification (penetration test, accessibility audit, usability study) is deferred.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): the external verification (penetration test, accessibility audit, usability study) is not needed by the steps of UBS-PH-4 §11.

### VER-INSP-5000 — Accessibility audit
- **Verifies:** NR-ACC-001, NR-ACC-002, CR-WCAG-001, CR-WCAG-002
- **Suite:** SUITE-WSP-A11Y · **Phase:** PH-5
- **Environment:** ENV-REF-BROWSER plus screen readers
- **Procedure:**
  1. Automated axe scans of all catalogue widgets and core screens.
  2. Manual audit of core tasks by keyboard only and with NVDA and VoiceOver by an external auditor.
  3. Publish the Accessibility Conformance Report (VPAT).
- **Pass criterion:** 0 AA violations; 100% of core tasks keyboard-completable; ACR published.
- **Evidence:** audit report, ACR.
- **Supports:** EXIT-2-11
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): the external verification and the benchmarks (steps 18 and 19 of UBS-PH-2 §11) are deferred.
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): the external verification (penetration test, accessibility audit, usability study) is deferred.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): the external verification (penetration test, accessibility audit, usability study) is not needed by the steps of UBS-PH-4 §11.

### VER-INSP-5001 — E-SIGN and UETA legal review
- **Status:** Deferred (DEC-022). Moved with the e-signature ceremony to PH-5; see VER-SCN-5100.
- **Suite:** SUITE-PH2-CONTRACTS · **Phase:** deferred
- **Procedure:**
  1. Counsel reviews ceremony flows, consent texts, audit trail, retention and copies against E-SIGN and UETA.
- **Pass criterion:** signed legal memo with no open blocking comments.
- **Evidence:** legal memo.

### VER-SCN-2700 — Sample-company migration reconciliation
- **Verifies:** FR-MIG-011, FR-MIG-031, FR-MIG-033, FR-MIG-051, FR-MIG-052, FR-MIG-053, SCN-015, SCN-501, MET-BIZ-002
- **Suite:** SUITE-BRG-MIG · **Phase:** PH-5
- **Environment:** ENV-REF-SERVER with the migration corpus
- **Procedure:**
  1. Import the sample company's chart of accounts, customers, vendors, open invoices and bills, fixed-asset register, opening balances and one year of journal history from the spreadsheet and CSV extracts.
  2. Resolve the deliberate data-quality defects through the import wizard with recorded decisions.
  3. Produce control totals (trial balance per month, open AR and AP, asset net book value) and record-level reconciliation; seal the migration report.
- **Pass criterion:** 0 unexplained differences against the source extracts; every resolved defect has a recorded decision.
- **Evidence:** sealed reconciliation report.
- **Supports:** EXIT-2-17
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): Bridge (step 17 of UBS-PH-2 §11) is deferred.
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): Bridge (imports, migration, analytics export) is not needed by small packages.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): Bridge (imports, migration, analytics export) is not needed by the steps of UBS-PH-4 §11.

### VER-SCN-2701 — Installation and upgrade operability
- **Verifies:** NR-OPER-001, NR-OPER-002, NR-OPER-004
- **Suite:** SUITE-NOD-OPS · **Phase:** PH-5
- **Environment:** ENV-REF-SMALL, ENV-REF-SERVER
- **Procedure:**
  1. A trained operator unfamiliar with the build installs a production-configured Server from the guide.
  2. The operator performs a rolling minor upgrade.
  3. Check that every shipped alert links to a runbook.
- **Pass criterion:** install ≤ 30 min; upgrade ≤ 60 min operator time without downtime; 100% alerts linked.
- **Evidence:** operations report.
- **Supports:** EXIT-2-14
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): the HA Server, disaster recovery and tenant lifecycle (step 11 of UBS-PH-2 §11) are deferred.
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): high availability, disaster recovery and rolling upgrades are not needed by the single-node production deployment.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): high availability, disaster recovery and rolling upgrades are not needed by two packages on one single-node production Server.

### VER-INSP-9501 — PH-2 traceability and regression
- **Verifies:** all PH-2 Must FR, NR and CR; all PH-1 suites
- **Suite:** SUITE-REGRESSION · **Phase:** PH-2
- **Environment:** CI
- **Procedure:**
  1. Generate the traceability report; list uncovered Must requirements.
  2. Confirm all PH-1 suites passed on the release candidate.
- **Pass criterion:** empty list; all PH-1 suites green.
- **Evidence:** traceability and regression reports. PH-2 step 23b (DEC-113): `verify/reports/ph2-23/traceability.md` by `verify/tools/trace_ph2.py` — of the 106 PH-2 Must requirements, 93 have passing evidence at step 23 by a verification method they state (a PH-2 verification item, a claimed clause whose vectors all pass on both backends, or a test or suite program that names the requirement); 13 have incomplete evidence: FR-ANL-023, FR-FILE-011, FR-FLOW-046, FR-FLOW-054, FR-FLOW-062, FR-LEDG-062, FR-LEDG-072, FR-PKG-032, FR-PKG-044, FR-TIME-042, FR-TIME-043, FR-TIME-044, FR-TXN-061 (each assessed in §3 of the report). The structural traceability (UBS-VER-23) has 0 Must gaps. PH-1 regression (§7 of the report, `verify/reports/ph2-23/runs/ph1/`): every PH-1 suite that runs on the workstation passes, except the scenario SCN-004 main over UBTP, which fails on both bindings (39 of 40; finding AC-2 of `verify/reports/ph2-23/README.md`). **The pass criterion is not met as written; the disposition is the owner's at the PH-2 acceptance.** PH-2 closing round 23d (DEC-114), records part: seven requirements state the method used in PH-2 (FR-LEDG-062, FR-LEDG-072, FR-TIME-042, FR-TIME-043, FR-TIME-044, FR-FLOW-046; FR-FILE-011 by VER-CONF-8438) and three Must requirements moved to PH-3 (FR-ANL-023, FR-FLOW-054, FR-PKG-032) — of the 103 PH-2 Must requirements, 100 have passing evidence and 3 are incomplete until the tests of 23d pass: FR-FLOW-062, FR-PKG-044, FR-TXN-061.
- **Supports:** EXIT-2-15

### VER-USE-2001 — Finance workbench acceptance
- **Verifies:** FR-OFFICE-041…046, DSN-WSP-116, DSN-WSP-117, DSN-WSP-118, DSN-WSP-119, DSN-WSP-120, DSN-WSP-401, MET-USE-004
- **Suite:** SUITE-WSP-USE · **Phase:** PH-5
- **Environment:** ENV-REF-WAN with the HA Server and the sample company
- **Procedure:**
  1. With the participants of VER-USE-2000, run keyboard-only journal entry of a 50-line journal in the Smart Grid, including paste from a spreadsheet and correction of validation errors.
  2. Run register, report drill-down (statement line → account → entry → source document) and close-cockpit tasks for one month-end.
  3. Record task time, errors and severity-rated usability findings.
- **Pass criterion:** MET-USE-004 met; ≥ 90% success on workbench tasks; 0 open severity-1 findings.
- **Evidence:** study report.
- **Supports:** EXIT-2-10, EXIT-2-18
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): the `finance` Buk is no longer built in PH-2.
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): the `finance` Buk, its scenarios and the comparison with the owner's Java system (DEC-026) are deferred.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): the `finance` Buk, its scenarios and the comparison with the owner's Java system (DEC-026) stay deferred.

### VER-INSP-9506 — PH-2 comparison data set
- **Verifies:** MET-BIZ-004
- **Suite:** SUITE-REGRESSION · **Phase:** PH-5
- **Environment:** project records
- **Procedure:**
  1. Check that every PH-2 finance work item has the records required by the DEC-026 comparison protocol (effort, size, defects, change lead time, requirement coverage).
  2. Check that scope differences against the finance requirements document are logged per requirement.
- **Pass criterion:** 100% of work items recorded; data set signed by the owner.
- **Evidence:** comparison data set.
- **Supports:** EXIT-2-19
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): the PH-2 part of the comparison (DEC-026) is dropped; the comparison data are recorded when the `finance` Buk is built.
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): the `finance` Buk, its scenarios and the comparison with the owner's Java system (DEC-026) are deferred.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): the `finance` Buk, its scenarios and the comparison with the owner's Java system (DEC-026) stay deferred.

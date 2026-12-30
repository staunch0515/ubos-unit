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
| DEC-120 | PH-3 step 3 closed without PK-3, which moves to step 6 with the other leftovers of step 3; step 4 plan: the `leave` Buk 2.0 on the kernel's approvals and ledger reads, its upgrade from 1.1, `forge test` on an installed package (FG-2, LV-3, FG-7) and K11-4, K11-10, K11-11 | Accepted |
| DEC-121 | PH-3 step 4 dispositions: part 4d fixes LV-23 (balance reads in the commit conflict check), LV-21, LV-22 and explains the timer count before step 5; LV-16, LV-18 and ten clause findings go to 1.0-rc13 with step 7; LV-17, LV-19, LV-20 move to PH-4 | Accepted |
| DEC-122 | PH-3 part 4d closed and the step 5 plan: a minimal Web UI generated from the model in TypeScript and React (DEC-081) in `clients/web/`, served by the Server; parts 5a (Server views, inbox, history, sessions), 5b (web client), 5c (browser scenarios SCN-601…608 on both backends) | Accepted |
| DEC-123 | PH-3 parts 5a and 5b closed and the plan of part 5c: the browser scenarios SCN-601…608 on both backends (VER-SCN-3510) and the four main 5b findings — read policies shipped with the `leave` Buk, a generic internal marker on ports, the approval evidence on the approved object, kernel refusals attached to fields | Accepted |
| DEC-124 | PH-3 step 5 closed with four owner decisions, and the step 6 plan: single-node production deployment (6a) and the step 6 leftovers (6b), then the verification on a fresh host in the container (6c) | Accepted |
| DEC-125 | PH-3 parts 6a–6c closed with thirteen owner decisions; part 6d (runbook link prefix, ownership after `upgrade`, `tls.certificate`, Phase note of FR-OPS-034) closes step 6; items for step 7 and step 8 fixed | Accepted |
| DEC-126 | PH-3 step 6 closed on the simulated host; the step 7 plan: 7a BPA 1.0-rc13 with every accumulated clause need, 7b the kernel claims rc13 (standard schedules in the `leave` Buk, branch policy rule), 7c the full-scale edge benchmark, 7d BPA 1.0 final from rc13 when 7b finds no new clause issue | Accepted |
| DEC-127 | PH-3 parts 7a and 7c closed; part 7e added to step 7 after 7b: the cost of policy decisions in queries (one decision per page where the policy set allows it, entities built once per request) so that MET-PERF-016 is met under policy access | Accepted |
| DEC-128 | PH-3 part 7b closed: the kernel claims BPA 1.0-rc13; service principals registered under a DID of a VAE authority of the tenant; the operations hold of a standard `Schedule` is a node setting, not a commit; `PlatformSchedule` stays declared in genesis until FR-PKG-073 | Accepted |
| DEC-129 | PH-3 part 7e closed: the open option of DEC-074 item 1 taken as a static analysis of the compiled policy set; a page wholly refused by a row policy (`eq_denied`) deferred to PH-4; `ubos-bench query` and the row-by-row switch fixed in 7d; 7d started | Accepted |
| DEC-130 | PH-3 part 7d: the 7 in-scope vectors of STD-CLS-023 are run before the tag — the conformance adapter resolves views with the kernel; `forge conform` checks the six profiles of BPA 1.0 by default; the informative sentence on STD-TXN-095 stays in the clause source and the notes | Accepted |
| DEC-131 | PH-3 step 8 plan: acceptance on the real production host in parts 8a–8e; the full-year demonstration and SCN-607 on a clocked acceptance instance on the same host; SCN-605 in real time; SCN-608 upgrades production from 1.1 to 2.0; at least three people | Accepted |
| DEC-132 | PH-3 part 8a dispositions: job execution a duty of the VAE leader, the lease renewed on its own, development starts serve their own tenant; queued deliveries of one subscription and one object wait for an earlier unfinished one; VER-SEC-2950 run as a whole on the real host in 8b; the PH-2 traceability pinned to its accepted vector set; acceptance arrangements | Accepted |
| DEC-133 | SEC-2950-1 fixed before the acceptance: the permission and visibility check of a port call comes before its lifecycle check, so an unauthorised caller learns nothing of an object's existence or state | Accepted |
| DEC-134 | The UBTP texts of a missing and of an invisible object, which differ for reads and are fixed by BPA 1.0 vectors, are made one in a BPA 1.0.1 erratum in PH-4 | Accepted |
| DEC-135 | Defects of the checklist rehearsal: D-1 (Reject in the Inbox), D-2 (Withdraw in the Inbox) and K-1 (pending changes left by the VER-SEC-2950 runner) fixed before the acceptance; D-3 … D-6 deferred to PH-4 | Accepted |
| DEC-136 | Left after DEC-135, deferred to PH-4: a pending change ended over REST or UBTP does not reach the request (a kernel notice to the Buk, with BPA 1.0.1); a request at the last level of the ladder after its change expires; the recorded approver after Reassign | Accepted |
| DEC-137 | PH-4 re-baselined as a small phase: BPA 1.0.1 erratum, the PH-3 remainder, a second small Buk `rooms` (meeting-room booking) beside `leave` on one production Server, acceptance on the real host; everything else in PH-4 moves to PH-5; the PH-3 acceptance build is `75c814d` | Accepted |
| DEC-138 | Detailed plans of PH-4 steps 2 and 3 (`docs/reports/ph4-step2-3-plan-zh.md`) confirmed with the eleven decisions: `leave` 2.1 released once, an expired last level declines the request, the notice names the decider and covers reassignment, a bounded push-down for `eq_denied`, standard view-mode names, `PlatformSchedule` removed by a genesis change set, the overlap rule by serializable ports, principals as people in `rooms`, slots as two instants, a public calendar, booking history from the kernel's object history | Accepted |
| DEC-139 | Findings of PH-4 parts 2a–2d and 3a: a `ui.defaults` hint now and the parameter-annotation clause in BPA 1.0.1; LV-24 fixed before 2e; port-scoped approval rules to BPA 1.1; parameter type checks and the same-run approval exception into BPA 1.0.1; the decider and time from the step-1 notice; 3b and 3c start; FR-PKG-073 and the general row-policy push-down to PH-5; the visible effects of 2d accepted; the lost denial records of a continued scan fixed in 2f | Accepted |
| DEC-140 | `rooms` findings RB-5, RB-7, RB-9: the requester is the caller by construction (the `requester` parameter goes); a slot must start later than its submission; a principal may hold several roles, built in step 4 | Accepted |
| DEC-141 | PH-4 step 4 findings: `workflow.start` authorised per workflow (X-1, generic, no change to `standard/`; clause finding for BPA 1.0.1); an unreadable class answers as invisible in `ui/view` (X-2); reinstall after a revert (X-3); two Web UI details | Accepted |
| DEC-142 | `run.workflow` from a Buk's logic may start another package's workflow; left as is in PH-4 and taken to BPA 1.0.1 as a clause finding with the per-workflow start of DEC-141; existence of a workflow definition is observable by the refusal code (recorded only) | Accepted |
| DEC-143 | BPA 1.0.1 holds findings 1 and 3–7 of the draft `verify/drafts/bpa-1.0.1/`; the FR-FLOW-047 notice (finding 2) is BPA 1.1, released together; draft questions Q2–Q9 as suggested; SCN-605 on the morning of day 4 of the PH-4 window | Accepted |
| DEC-144 | A Forge developer kit 0.1.0 preview (forge, a dev server, the web client, the `rooms` example, a quickstart), handed out privately before the legal review of DEC-019, with a CI workflow that drafts a release for Linux, macOS and Windows; a OneDesk connector becomes a PH-5 candidate | Accepted |
| DEC-145 | The UBOS source code is not public: the repository is public only for the time being; the open-edition licence model (AGPL) is withdrawn pending the legal review; the developer kit ships binaries under an evaluation notice | Accepted |
| DEC-146 | Business model: UBOS is sold like a digital chip — one simple, reliable runtime, one low price per server bound to its hardware, perpetual, no counting of users or companies; revenue comes from volume and services; the BPA standard is published while the implementation stays closed; the target market is high-reliability financial systems built with AI | Accepted |
| DEC-147 | A Buk developer reference `docs/buk-reference/` (English, with a Chinese introduction): every file kind, keyword and capability Forge accepts, runnable examples checked by Forge in CI, a coverage check against Forge's keywords, a working agreement for AI; shipped in developer kit 0.2.0; validated by an AI building an expense Buk from the requirement alone | Accepted |
| DEC-148 | Forge catches what fails at run time (FR-DEV-014, -015) and installed tests enforce policies and honour the principal of a step (FR-DEV-054, -055); misspelt class members are errors; access control in shipped `kind: buk` tests is deferred until the standard is checked; developer kit 0.3.0 | Accepted |

---

The table rows and records of DEC-001 … DEC-029 are in `01-records-dec-001-029.md`
(UBS-DEC-01); those of DEC-030 … DEC-059 in `02-records-dec-030-059.md` (UBS-DEC-02);
those of DEC-060 … DEC-089 in `03-records-dec-060-089.md` (UBS-DEC-03); those of
DEC-090 … DEC-119 in `04-records-dec-090-119.md` (UBS-DEC-04); the records from DEC-120 on
follow.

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

### DEC-129 — PH-3 part 7e closed; part 7d started
- **Date:** 2026-12-24 · **Status:** Accepted
- **Context:** Part 7e (DEC-127 item 3) is done (`verify/reports/ph3-7e/README.md`). At full scale under policy access, the p95 latencies are: `eq` 30–42 ms, `range` 33–45 ms, `page2` 41–50 ms, so MET-PERF-016 is met. Commit to handler start p95 is 358–403 ms, so MET-PERF-017 is met with margin. Mixed-workload capacity equals open access within run-to-run variation. A page wholly refused by a row policy (`eq_denied`) takes 0.3–0.5 s. All gates pass on both backends: 373 workspace tests, `forge conform` 2,619 pass and 0 fail, the demonstration 97 of 97, the browser scenarios 82 of 82, the operations harness 66 of 66. A leftover development server of the coordinator held half a core during the benchmark, so the figures are conservative. The owner confirmed the dispositions with the default suggestion.
- **Decision:**
  1. **The open option of DEC-074 item 1 is taken** in the form of a static analysis of the compiled policy set (DSN-DVM-820 Phase note), not Cedar partial evaluation (experimental in cedar-policy 4.13). A page is decided once when no applicable policy can touch the row; in case of doubt, rows are decided one by one.
  2. **`eq_denied` is deferred to PH-4:** pushing the residual predicate of a row policy into the index scan is the remaining half of DEC-074 item 1. The exit of PH-3 does not depend on it.
  3. **The executor's `permit` stays as it is:** port calls under policy access cost 9–14 ms more than under open access, and no further work is planned.
  4. **In part 7d:**
     - `ubos-bench query` commits its row policy to a protected line, because a working branch's `Policy` no longer applies since rc13 (STD-ISA-005);
     - the engine setting `Cache::row_by_row` becomes visible to tests only.
  5. **Part 7d starts** (DEC-126 item 4):
     - BPA 1.0 is released with the content of rc13, with no rc14;
     - the release notes carry the informative sentence on STD-TXN-095 of DEC-128 item 4;
     - the kernel claims 1.0;
     - the owner signs `bpa-v1.0.0`.
- **Consequences:** Step 7 ends with 7d; step 8 (acceptance on the real host) follows.
- **Affects:** UBS-PH-3, EXIT-3-17, MET-PERF-016, MET-PERF-017, DSN-DVM-806, DSN-DVM-820, DEC-074, DEC-126, DEC-127, DEC-128

### DEC-130 — PH-3 part 7d: STD-CLS-023 before the tag
- **Date:** 2026-12-24 · **Status:** Accepted
- **Context:** Part 7d built `standard/release/1.0/`, which is 1.0-rc13 released as 1.0. Every vector and schema is byte-identical to rc13. The kernel claims 1.0: `forge conform --standard 1.0.0` gives 2,619 pass, 213 not applicable and 0 fail on both backends. Of the 213 vectors not applicable, 177 belong to the optional parts and 29 are superseded. The other 7 (VER-CONF-0770…0776, STD-CLS-023 view resolution) are in the scope of BPA 1.0, but they are not run, because the kernel's conformance adapter has no `resolve_view` operation. DEC-117 made STD-CLS-023 PH-3 work before 1.0 final, so EXIT-3-17 ("100% of the vectors in its scope pass") is not met yet. The owner confirmed the default suggestion.
- **Decision:**
  1. **Before the tag** `bpa-v1.0.0`, the conformance adapter performs `resolve_view` with the kernel's view resolution (`crates/ubos-dvm/src/views.rs`). The 7 vectors then run and pass in memory and on PostgreSQL with identical results. The release notes' section on the conformance of the reference implementation and the manifest are rebuilt accordingly. If a vector fails because of the kernel, the kernel is fixed; if it fails because of the clause, it is reported to the owner before any change.
  2. **`forge conform` checks the six profiles** of BPA 1.0 by default (Core, Bitemporal, Ledger, Proof, Governance, Protocol).
  3. **The informative sentence on STD-TXN-095** (DEC-128 item 4) stays in both the clause source and the release notes.
- **Consequences:** Step 7 (EXIT-3-17) closes when the 7 vectors pass. The owner then signs `bpa-v1.0.0`.
- **Affects:** UBS-PH-3, EXIT-3-17, STD-CLS-023, VER-CONF-0770, VER-CONF-0776, DEC-117, DEC-126, DEC-128, DEC-129

### DEC-131 — PH-3 step 8 plan
- **Date:** 2026-12-24 · **Status:** Accepted
- **Context:** Step 7 is done (DEC-130, EXIT-3-17). Step 8 must meet the remaining exit criteria of PH-3:
  - EXIT-3-22: people use the leave system in the browser through SCN-601 … SCN-608 on the production deployment, and the full-year demonstration equals the expected results there;
  - EXIT-3-21, confirmed on the real host;
  - EXIT-3-13: traceability and the PH-1 and PH-2 regression.

  The coordinating session runs in a cloud container and cannot reach the owner's host. The `production` preset has no test clock. The owner confirmed the plan with the default suggestion.
- **Decision:**
  1. **8a — acceptance kit** (in the container), in `verify/acceptance/ph3/`:
     - a host check;
     - runners that execute the demonstration and the regression on the host and write signed reports;
     - a checklist per person for SCN-601 … SCN-608, in Chinese, and the acceptance record template.

     Also in 8a:
     - the cause of the intermittent stop of the PostgreSQL demonstration at the clock step of 1 January 2028 (DEC-128 item 5) is found and fixed;
     - the PH-1 and PH-2 regression becomes one command, run in the container;
     - the traceability report for EXIT-3-13 is written.
  2. **8b — the real host:**
     - the owner or an operator installs by `crates/ubos-node/packaging/INSTALL.md` under systemd, timed (NR-OPER-001);
     - a real TLS certificate, scanned by a third-party tool (SSL Labs when the host is public, otherwise testssl.sh from another machine);
     - the monitoring stack loaded, with one alert fired;
     - a restore drill and an in-place upgrade on the real host.

     The owner runs the kit's commands, and the signed reports come back to the repository. Remote Control on the host is an alternative, not the plan.
  3. **8c — people:**
     - at least three people, as employee, manager and HR, plus the owner as administrator, run SCN-601 … SCN-608 in the browser, each signed in as a different principal;
     - if fewer people are available, the owner uses separate browsers and accounts, and the acceptance record says so;
     - SCN-605 waits two real business days, so the acceptance spans at least three business days;
     - SCN-608: the production instance starts on `leave` 1.1, requests are made under it, and it is upgraded to 2.0 during the acceptance.
  4. **8d — the full-year demonstration and SCN-607** run on an acceptance instance on the same host: the same binary and the same PostgreSQL server, a separate database, the `dev` preset for its test clock. The demonstration must pass 97 of 97 (EXIT-3-22 Phase note).
  5. **8e — close:**
     - the reports are checked;
     - the acceptance record and the PH-3 acceptance decision are written;
     - the PH-3 closing report is written in Chinese.
  6. **The owner provides:**
     - a host: Linux x86_64, Ubuntu 24.04 LTS recommended, at least 4 cores, 8 GB of memory and 50 GB of disk, with PostgreSQL 16;
     - a domain name with a TLS certificate, or the statement that the host is internal;
     - the people and the time window.
- **Consequences:** 8a starts now and does not need the host. 8b follows when the host is ready, then 8c and 8d (in parallel), then 8e. PH-3 closes with 8e.
- **Affects:** UBS-PH-3, EXIT-3-13, EXIT-3-21, EXIT-3-22, NR-OPER-001, SCN-601, SCN-605, SCN-607, SCN-608, DEC-125, DEC-128, DEC-130

### DEC-132 — PH-3 part 8a dispositions
- **Date:** 2026-12-24 · **Status:** Accepted
- **Context:** Part 8a (DEC-131 item 1) is done: the acceptance kit (`verify/acceptance/ph3/`, dry run 37 of 37), the cause and fix of the intermittent stop of the demonstration (`verify/reports/ph3-8a/flake.md`), the PH-0 … PH-3 regression as one command (`verify/regression/run.py`, 50 of 50 runs) and the PH-3 traceability (`verify/reports/ph3-8a/traceability.md`). It left items for the owner. The owner confirmed the default suggestion.
- **Decision:**
  1. **Node behaviour.** These changes, made in 8a and so far recorded only by Phase notes on DSN-NOD-008 and DSN-NOD-228, are confirmed:
     - running the jobs of a VAE is a duty of the node that holds the VAE's lease, like the tick, the timers and the schedules;
     - the lease is renewed by its own loop and never waits for a VAE;
     - a development start (`ubos-server` with flags, `forge dev`, `forge test --backend ubtp`) serves only its own tenant.
  2. **Delivery order after a crash.** A queued delivery of one subscription for one object waits until every earlier unfinished delivery of that subscription and object is done or dead, including one whose lease is held by a node that died. This closes the failure of `crash_recovery` (SUITE-NOD-EVENTS) seen once under load, a defect present since PH-1. It is implemented in a supplement to 8a.
  3. **VER-SEC-2950 (EXIT-3-18)** is run as a whole, by its procedure, on the production deployment of 8b. The kit gets a runner for it, and its security report (MET-SEC-021) is evidence for EXIT-3-18. Until then FR-IAM-101, FR-OPS-014, FR-PKG-032, FR-PKG-062 and FR-UX-013 keep their gap in the traceability.
  4. **The PH-2 traceability** stays as accepted. `verify/tools/trace_ph2.py` is changed to count against the vector set of the accepted PH-2 release, so a vector added later does not change an accepted report.
  5. **Acceptance arrangements:**
     - under `leave` 1.1 ordinary users have no Web pages, so their 1.1 requests in SCN-608 are made through the API by `leave_1x.py`;
     - the fourth role, department head, is held by the administrator in another browser, and the acceptance record says so;
     - SCN-605 takes four business days; the time window reserves them;
     - the acceptance window must not cross a year end; it starts in the first full work week of January 2027.
- **Consequences:** a supplement to 8a implements items 2, 3 and 4 in the container. 8b … 8d follow when the owner provides the host and the people (DEC-131 item 6).
- **Affects:** UBS-PH-3, DSN-NOD-008, DSN-NOD-228, SUITE-NOD-EVENTS, VER-SEC-2950, EXIT-3-13, EXIT-3-18, EXIT-3-22, MET-SEC-021, SCN-605, SCN-608, DEC-118, DEC-131

### DEC-133 — SEC-2950-1 fixed before the acceptance
- **Date:** 2026-12-25 · **Status:** Accepted
- **Context:** The container dry run of the VER-SEC-2950 runner (DEC-132 item 3) found SEC-2950-1 (low). A principal with no grant that calls a port on an ended object it cannot read gets `FLOW.PORT_UNAVAILABLE` over UBTP and REST, with the object's lifecycle state, because the lifecycle check runs before the port permission check. The Web route answers `IAM.NOT_FOUND`. No action runs, but the object's existence and state leak. The owner decided to fix it now.
- **Decision:**
  1. On every entry (UBTP, REST, the Web route), the permission and read-visibility check of a port call comes before the lifecycle and port-availability check. An unauthorised caller gets the same answer as for an object it cannot see. An authorised caller still gets `FLOW.PORT_UNAVAILABLE` with the state.
  2. BPA 1.0 (`standard/`) is not changed. If a clause fixes the order, the conflict is reported to the owner.
  3. The VER-SEC-2950 runner checks the absence of this leak as a pass criterion.
- **Consequences:** the fix is implemented and validated in the container before 8b. The security report on the real host (DEC-132 item 3) covers it.
- **Affects:** VER-SEC-2950, EXIT-3-18, MET-SEC-021, DEC-132

### DEC-134 — One text for a missing and an invisible object, in BPA 1.0.1
- **Date:** 2026-12-25 · **Status:** Accepted
- **Context:** After the fix of SEC-2950-1 (DEC-133), a port call by a caller that may not see the object gets the answer for a missing object, word for word. For reads over UBTP, the kernel's text for a missing object (`unknown object`, `no object at …`) still differs from its text for an invisible one (`not visible`). DSN-DVM-804 wants the two cases indistinguishable. The BPA 1.0 vectors compare that text (VER-CONF-5412, -5471, -5621, -5625, -5633, -5662, -5664, -5672, -5673), so it cannot change while BPA 1.0 is final and awaiting signature. The leave acceptance is not affected. The owner confirmed the default suggestion.
- **Decision:**
  1. BPA 1.0 and the kernel stay as they are for the PH-3 acceptance.
  2. In PH-4, an erratum BPA 1.0.1 gives a missing and an invisible object one text in UBTP error frames, the vector cases in `standard/tools/cases/` are restated, and the kernel follows.
- **Consequences:** an open item for PH-4 in `docs/HANDOFF.md`. VER-SEC-2950 on the real host reports the difference as a known item, not as a failure.
- **Affects:** DSN-DVM-804, VER-SEC-2950, UBS-PH-4, DEC-130, DEC-133

### DEC-135 — Defects of the checklist rehearsal
- **Date:** 2026-12-26 · **Status:** Accepted
- **Context:** The browser rehearsal of the people's checklists (`verify/reports/ph3-8/rehearsal/README.md`) found these defects:
  - D-1: Reject on an Inbox item leaves the leave request pending with its days reserved, and the item disappears from every Inbox;
  - D-2: Withdraw on one's own Inbox item has the same effect, in one click and without a confirmation;
  - D-3 … D-6: minor defects;
  - K-1: the VER-SEC-2950 runner leaves two pending changes behind.

  People in the acceptance are likely to use the Inbox buttons. The owner confirmed the default suggestion.
- **Decision:**
  1. D-1 and D-2 are fixed before the acceptance. A refusal or withdrawal made from the Inbox has the same effect on the request as Decline or Withdraw on the request itself, or the Inbox does not offer it. A request never stays pending without an open item in some Inbox.
  2. K-1 is fixed in the kit: the runner withdraws the changes it created and compares the number of pending changes before and after the run.
  3. D-3 (a balance without ledger entries shows no 0), D-4 (two fields both labelled Reason), D-5 (short references that cannot be told apart, raw references in the department list, two empty choices) and D-6 (`ubos-server --help` gives no output) are deferred to PH-4.
  4. The checklists and the acceptance record follow the fixed behaviour.
- **Consequences:** the fix is validated in the container, including a rerun of the affected rehearsal steps, before 8b.
- **Affects:** SCN-601, SCN-602, SCN-605, VER-SEC-2950, VER-SCN-3530, EXIT-3-22, UBS-PH-4, DEC-132

### DEC-136 — What is left after DEC-135, deferred to PH-4
- **Date:** 2026-12-26 · **Status:** Accepted
- **Context:** The fix of D-1 and D-2 (DEC-135) makes the Inbox run the request's own `decline` and `withdraw` ports, as the leave Buk 2.0 declares with `ui.approval`. Three items remain. None of them is reached by the acceptance steps. The owner confirmed the default suggestion.
- **Decision:** deferred to PH-4:
  1. When a pending change is rejected or withdrawn over REST or UBTP (not through the Web client), the request stays pending until its deadline. Under BPA 1.0 the kernel ends only the change (STD-TXN-060) and tells the Buk nothing. A notice to the Buk when a pending change ends goes with the erratum BPA 1.0.1 (DEC-134).
  2. A request at the last level of the escalation ladder can stay pending, in no Inbox, once its pending change expires (30 days by default). This was found by reading the code and has not been reproduced.
  3. After Reassign, the leave Buk records the original approver as the actor of its `LeaveAction`, while the kernel history records the real approver. The person the step was passed on to is not offered Reject.
- **Consequences:** open items for PH-4 in `docs/HANDOFF.md`. The acceptance steps do not use the REST or UBTP routes of pending changes, an expired last level, or Reassign.
- **Affects:** SCN-601, SCN-602, SCN-605, IF-NOD-073, UBS-PH-4, DEC-134, DEC-135

### DEC-137 — PH-4 re-baselined as a small phase
- **Date:** 2026-12-26 · **Status:** Accepted
- **Context:** PH-3 has steps 0 … 8. Everything its container can do is done (DEC-131 … DEC-136), and 8b … 8e wait for the real host and the people. PH-4 is not scheduled (DEC-023). Since DEC-116 it holds everything PH-3 no longer builds: 279 FR, 58 NR, 32 CR, 234 DSN and 26 scenarios beside its own content. The owner wants small, usable systems that show the functions work (DEC-116). The proposal `docs/reports/ph4-proposal-zh.md` was confirmed with the default suggestion.
- **Decision:**
  1. **Goal.** PH-4 shows that UBOS is not made for one package. A second small Buk runs beside `leave` on one production Server, with no code for it in the kernel, the node or the Web client. PH-4 also closes what PH-3 left.
  2. **Steps** (UBS-PH-4 is rewritten with them):
     - 0: this re-baseline;
     - 1: BPA 1.0.1 erratum: one UBTP text for a missing and an invisible object (DEC-134); a notice to the Buk when a pending change ends (DEC-136 item 1). Step 1 starts only after the owner has signed `bpa-v1.0.0`;
     - 2: the PH-3 remainder: DEC-136 items 2 and 3; D-3 … D-6 (DEC-135); a page wholly refused by a row policy (`eq_denied`, DEC-129); the Web UI view-mode names and field order (DEC-130 report); the genesis removal of `PlatformSchedule` (FR-PKG-073);
     - 3: the Buk `rooms`, meeting-room booking: rooms as resources; bookings with a check for overlapping time slots; approval only for rooms that require it; cancellation; a calendar list. Its scenarios ship with the package. It uses the notice of step 1;
     - 4: `leave` and `rooms` installed together on one production Server, each with its own policies, neither disturbing the other; no package-specific code in the Web client;
     - 5: the PH-4 acceptance on the real host of PH-3 step 8: people run the scenarios of both Buks in a browser; the PH-1 … PH-3 regression.
  3. **Moved from PH-4 to PH-5**, each item with a phase note naming this decision: every requirement, design item, scenario, verification item, metric, risk and exit criterion that PH-4 holds now and that the steps above do not need. That includes finance, Bridge, HA and disaster recovery, the integration and identity edge, protection, notifications, files and search beyond what `rooms` needs, the full Workspace, Smart Grid, Studio, the language server and debugger, the audit drill, governed AI agents, L3 WASM, Cells, the Exchange, certification, SQLite, Box, desktop and mobile apps, sync and BPA 1.1. PH-5 is not scheduled (DEC-023) and is re-baselined by a decision before it starts.
  4. **New items** for `rooms` and the new exit criteria get new IDs. No ID is renumbered or reused.
  5. **The standard is not changed by this decision.** The released files of BPA 1.0 and its candidates stay byte-identical, so the tag `bpa-v1.0.0` can be signed on any later commit.
  6. **The PH-3 acceptance build is `75c814d`.** The acceptance kit checks it out on the host, and the acceptance record names it. PH-4 work continues on the same branch. A fix found in the acceptance is made on the acceptance build and merged back.
- **Consequences:** step 0 rewrites UBS-PH-4, moves the items and regenerates the feature lists and the traceability. Done 2026-12-26: moved to PH-5 347 FR (247 Must, 92 Should, 8 Could), 71 NR, 42 CR, 310 DSN, 32 scenarios, 39 verification items and 91 capabilities, with the exit criteria, metrics and risks PH-4 held; kept FR-PKG-073, DSN-NOD-421, VER-INSP-9504 and EXIT-4-11; new FR-FLOW-047 (the notice when a pending change ends), FR-ROOMS-011 … -042, SCN-701 … -707, VER-INSP-9012, VER-CONF-8441, VER-SCN-4500 … -4540, EXIT-4-16 … -20; PH-4 now holds 13 FR (11 Must) and 7 scenarios. `verify/tools/trace_ph3.py` reads the phases of the acceptance build, so the PH-3 report does not change. The detailed plans of steps 2 and 3 go to the owner before work on them starts.
- **Affects:** UBS-PH-4, UBS-PH-5, DEC-023, DEC-116, DEC-129, DEC-130, DEC-131, DEC-134, DEC-135, DEC-136, FR-PKG-073

### DEC-138 — Detailed plans of PH-4 steps 2 and 3
- **Date:** 2026-12-26 · **Status:** Accepted
- **Context:** DEC-137 asked for the detailed plans of steps 2 and 3 before work on them starts. They are in `docs/reports/ph4-step2-3-plan-zh.md`. The owner confirmed them and the eleven decisions with the default suggestion.
- **Decision:**
  1. **`leave` 2.1.** The fixes to the `leave` Buk are released as 2.1, once, in two parts: 2a now, and 2e after step 1. `leave` 2.0 and the PH-3 acceptance build `75c814d` are not changed.
  2. **An expired last level.** A request whose pending change expires at the last level of the ladder is declined, with the reason `approval_expired`, and its reserved days are released (DEC-136 item 2).
  3. **The notice of step 1** names the principal who actually decided, and a reassignment is also a notice. FR-FLOW-047 gets this sentence and acceptance criterion 5 (DEC-136 item 3).
  4. **`eq_denied`.** The fix is a bounded push-down of the row policy into the query. Rows the push-down removes give one summary denial record per page. If it exceeds its size L, the rest moves to PH-5 by a decision.
  5. **View modes** take the standard names, with no aliases.
  6. **`PlatformSchedule`** (FR-PKG-073) is removed by a genesis upgrade change set that the node proposes and a tenant administrator approves. Remaining `PlatformSchedule` objects end in the same change set. If the kernel does not allow a class to be removed, the owner is told first.
  7. **The overlap rule** of `rooms` uses serializable, retryable ports. It does not change the standard and never locks objects. Part 3a first tries it on the current kernel. A failure becomes a clause finding for BPA 1.0.1.
  8. **People in `rooms`** are principals. A generic principal picker goes into part 3d.
  9. **A slot** is stored as two instants, `start` and `end`. No new function is added to BPA 1.0.1 for it, however clumsy the L1 checks are; any need is a finding for BPA 1.1.
  10. **The calendar** is open to every `rooms.user`, titles included. There is no grid view and no generic server-side filter.
  11. **The history of a booking** is the kernel's object history. There is no history class.
  12. **Parts.**
      - Step 2: 2a, 2b, 2c and 2d start now, in parallel; 2e waits for step 1; 2f closes the step.
      - Step 3: 3a (the trial) starts now and its findings RM-1 … go to the owner before 3b; 3c may run beside 3b; 3d follows 3b and 2b; 3e waits for step 1.
- **Consequences:** FR-FLOW-047 is amended. Step 1 still waits for the signature of `bpa-v1.0.0`.
- **Affects:** UBS-PH-4, FR-FLOW-047, FR-PKG-073, FR-ROOMS-023, FR-ROOMS-033, SCN-701 … SCN-706, RSK-055, RSK-056, DEC-129, DEC-130, DEC-135, DEC-136, DEC-137

### DEC-139 — Findings of PH-4 parts 2a–2d and 3a
- **Date:** 2026-12-26 · **Status:** Accepted
- **Context:** Parts 2a (`leave` 2.1 first batch), 2b (Web UI), 2c (node) and 2d (`eq_denied`) are merged, and the full validation of the four together passes. Part 3a tried `rooms` on the current kernel (`verify/reports/ph4-3a/README.md`, RM-1 … RM-12). Their findings were put to the owner, who confirmed the default suggestion.
- **Decision:**
  1. **Defaults of existing parameters** (LV-25, RM-8). Under BPA 1.0, a `default` on an existing port parameter is breaking. A Buk therefore declares the default in the port's `ui` annotation, `ui: {defaults: {<parameter>: <value>}}`, and the Web client reads it. `leave` 2.1 uses it for `reason_code`. A clause that makes the `label`, `description` and `default` of an existing optional parameter annotations is a finding for BPA 1.0.1 (step 1).
  2. **LV-24** (the kernel takes the lens of the last migration entry of a class, whatever its step) is fixed in the kernel before part 2e. The identity lens 3 → 4 of `leave` 2.1 is then removed.
  3. **Approval rules limited to one port** (RM-2) are a finding for BPA 1.1. `rooms` uses a step object, as `leave` 2.0 does.
  4. **Port parameters reach logic without a check of their declared type and presence** (RM-3). The kernel rejecting them is a clause finding for BPA 1.0.1. Until then, `rooms` checks them itself.
  5. **A governed port called by `run.port` on an object created in the same run skips its approval rule** (RM-4). The standard does not state this exception. Stating or removing it is a clause finding for BPA 1.0.1. `rooms` does not rely on it.
  6. **The decider and the time of a decision** (RM-9) come from the notice of step 1 (FR-FLOW-047). Until then, `rooms` writes neither field on approval and reads both from the object history (FR-ROOMS-042).
  7. **Parts 3b and 3c start**, with the shape that 3a found.
  8. **FR-PKG-073 and DSN-NOD-421 move to PH-5.** The kernel can neither remove a class nor upgrade the genesis Buk through a change set (part 2c), and neither Buk of PH-4 depends on it.
  9. **The general row-policy push-down moves to PH-5.** Pages whose equalities do not fix every attribute the applicable policies read are still filtered row by row, so criterion 1 of DSN-DVM-820 in its general form is not met. The bounded push-down of 2d stays.
  10. **The visible effects of 2d are accepted:** a page refused before its scan is logged as one summary denial record, and it is not counted against the scan budget.
  11. **Denial records of a continued sorted scan** are lost from every segment but the last. This is fixed in part 2f.
- **Consequences:** the clause findings of items 1, 4 and 5 join step 1 with DEC-134 and FR-FLOW-047. VER-SCN-4500 counts FR-PKG-073 as dispositioned by this decision.
- **Affects:** UBS-PH-4, UBS-PH-5, FR-PKG-073, DSN-NOD-421, DSN-DVM-820, FR-ROOMS-042, FR-FLOW-047, VER-SCN-4500, DEC-129, DEC-138

### DEC-140 — `rooms` findings RB-5, RB-7 and RB-9
- **Date:** 2026-12-26 · **Status:** Accepted
- **Context:** Part 3b built the `rooms` Buk 1.0 and recorded RB-1 … RB-12 (`verify/reports/ph4-3b/README.md`). Its demonstration passes 107 of 107 on both backends (`verify/reports/ph4-3c/README.md`). Three findings needed the owner, who confirmed the default suggestion.
- **Decision:**
  1. **RB-5.** The optional parameter `requester` of `book` existed only to make acceptance criterion 3 of FR-ROOMS-021 observable, so it counted as a workaround. It is removed. The requester is the caller by construction. FR-ROOMS-021 is restated: no interface lets a person submit a booking in another's name, and criterion 3 is checked by inspection.
  2. **RB-7.** A slot must start later than its submission; a start at or before it is refused with `slot_in_past`. FR-ROOMS-022 is restated. Under the old wording, a slot starting at the time of submission in a room requiring approval expired before anyone could decide it.
  3. **RB-9.** A principal on a Server holds one role today, so one person cannot use both `leave` and `rooms` (SCN-707 step 3). In step 4 the node lets a principal hold several roles, generically and with no package names. An organisation does not have to write its own policies to get there.
- **Consequences:** the Buk, the sample, `expected.py` and the demonstration follow items 1 and 2 before step 3 closes. Item 3 is part of step 4.
- **Affects:** FR-ROOMS-021, FR-ROOMS-022, SCN-707, VER-SCN-4510, VER-SCN-4530, DEC-138, DEC-139

### DEC-141 — PH-4 step 4 findings X-1, X-2, X-3 and the Web UI details
- **Date:** 2026-12-27 · **Status:** Accepted
- **Context:** The step 4 harness `verify/ops/ph4-4/` passes 138 of 138 on a simulated production host. It recorded findings X-1 … X-3 and two Web UI details (`verify/reports/ph4-4/README.md`). No finding read or changed data across the Buks. The owner confirmed the default suggestion.
- **Decision:**
  1. **X-1, `workflow.start`.** The permission is decided per branch today, so a grant to start a Buk's own workflow lets a principal start any workflow in the VAE. The kernel now authorises `workflow.start` per workflow, generically, and a start across packages is refused. `standard/` is not changed. The one-role-per-branch wording becomes a clause finding for BPA 1.0.1 (step 1).
  2. **X-2.** `ui/view` answers for a class the caller can read nothing of as it does for an invisible class. It no longer returns column definitions or an empty read-only form.
  3. **X-3.** The same archive can be installed again after a revert of its installation. A revert is still refused with `VER.MERGE_CONFLICT` once the package's own objects have changed; this is documented, not changed.
  4. **Web UI details.**
     - A port form whose label equals the leave button gets a distinct leave button.
     - A port button that policy already refuses for the caller is not offered; a refusal by business logic stays a refusal.
     - The browser harness accepts 409 as an expected refusal.
- **Consequences:** the step 4 harness counts cross-Buk starts as a pass condition, and the full validation is rerun after the fix.
- **Affects:** EXIT-4-19, SCN-707, VER-SCN-4530, MET-BIZ-008, DEC-140

### DEC-142 — `run.workflow` from logic and the observable existence of a workflow definition
- **Date:** 2026-12-27 · **Status:** Accepted
- **Context:** The fix of DEC-141 item 1 left two points open (`verify/reports/ph4-4/README.md`, "After DEC-141"). Each package's logic policy permits every action of its own logic, and `run.workflow` is authorised by `execute` (STD-ISA-056), so a Buk's logic could start another package's workflow. Separately, a principal holding its own Buk's start grant gets `IAM.NOT_FOUND` for an unknown definition and `IAM.DENIED` for another Buk's. The owner confirmed the default suggestion.
- **Decision:**
  1. `run.workflow` from logic stays as it is in PH-4: the logic is code verified at installation. It goes to BPA 1.0.1 (PH-4 step 1) as a clause finding, together with the per-workflow start of DEC-141, so that one clause covers both paths.
  2. That a workflow definition's existence can be observed is recorded only. No data is visible through it.
- **Affects:** DEC-141, PH-4 step 1, STD-ISA-005, STD-ISA-056

### DEC-143 — The scope of BPA 1.0.1 and 1.1, the draft's questions, and SCN-605 in the PH-4 window
- **Date:** 2026-12-28 · **Status:** Accepted
- **Context:** The erratum draft `verify/drafts/bpa-1.0.1/` (README §6) collects seven findings. Under STD-CONF-030, finding 2 (the notice to the package when a pending change ends, FR-FLOW-047) adds a feature and is a minor change, although DEC-136 and EXIT-4-16 placed it in 1.0.1. The PH-4 acceptance kit `verify/acceptance/ph4/` asks how to fit SCN-605 into the window. The owner confirmed the default suggestions.
- **Decision:**
  1. **Scope.** BPA 1.0.1 holds findings 1 and 3–7. Finding 2 becomes BPA 1.1, built in the same step 1 and released together with 1.0.1, with its own review period (DSN-BPA-005). EXIT-4-16 and step 1 of the PH-4 plan are restated, with a Phase note. The `roles` member of a credential (finding 6) and the per-port approval rules (RM-2) also belong to 1.1.
  2. **Finding 4 (Q2, Q2b).** A missing required parameter is refused, which supersedes VER-CONF-5460 with VER-CONF-5464. A `decimal` parameter accepts a JSON integer.
  3. **Finding 2 (Q3, Q4, Q9).**
     - A `reassigned` notice that writes an object the pending change touches makes the change invalid.
     - When the notice of an expiry or an invalidation fails, the change stays `pending` with `end_failed` and is retried.
     - Acceptance criterion 1 of FR-FLOW-047 reads "in the same step" instead of "in the same commit".
  4. **Finding 7 (Q5).** The vectors use the grant form `workflow.start:<slug>`. The untestable MUST is accepted. `run.workflow` from logic gets the same scope check in the kernel.
  5. **Q6–Q8.** The default of an optional parameter is an annotation. `build_release.py` gains an `erratum` mode: a patch release has no candidate. The same-run `run.port` approval-skip exception is written down, not removed.
  6. **SCN-605.** In the PH-4 acceptance, SCN-605 is done on the production deployment on the morning of day 4 of the window, by one person, in real time; the acceptance instance with a test clock is not used for it.
- **Affects:** EXIT-4-16, FR-FLOW-047, DEC-134, DEC-136, DEC-138 … DEC-142, PH-4 step 1, VER-CONF-5460

### DEC-144 — The Forge developer kit and a OneDesk connector
- **Date:** 2026-12-28 · **Status:** Accepted
- **Context:** The owner asked for Forge to be released so that peers can write Buks. `LICENSING.md` requires a legal review before any public release (DEC-019); the repository is public on GitHub at the time of this record. The owner also asked whether UBOS and the owner's separate desktop system OneDesk can support each other. OneDesk is a desktop workbench with plugins whose connectors generate their pages from an external system's metadata and gather its to-dos (its connector to a business platform is the model). The owner confirmed the suggestions.
- **Decision:**
  1. **Developer kit.** The kit is version 0.1.0, a preview based on BPA 1.0 whose interfaces may change. It holds `forge`, the server in the `dev` preset, the web client, the `rooms` Buk as an example, a licence notice, and a quickstart in English and Chinese. By DEC-145 it is binaries only, for evaluation and not for redistribution.
     - Linux builds are made and checked in the build environment.
     - A CI workflow builds Linux, macOS and Windows on a tag `devkit-v*` and attaches them to a **draft** release. The owner publishes it.
     - Until the legal review, the kit is handed to peers privately.
  2. **OneDesk.** OneDesk as the desktop front end of UBOS is a PH-5 candidate, in three stages: read only (navigation, lists, the inbox as OneDesk to-dos), then approvals, then forms.
     - The connector belongs to the OneDesk repository.
     - UBOS may add a stable metadata route that describes port parameters as JSON Schema, and an `Idempotency-Key` on submissions.
     - It is not built in PH-4.
- **Repository:** corrected by DEC-145: the repository is public only for the time being, and the source code is not to be public.
- **Affects:** DEC-019, DEC-028, PH-5 planning

### DEC-145 — The source code is not public
- **Date:** 2026-12-28 · **Status:** Accepted
- **Context:** DEC-144 recorded the public repository as intended. The owner corrected this: the source code is not to be public, and the repository is public only for the time being. `LICENSING.md` (DEC-019, DEC-028) names an AGPL-3.0 open edition for the kernel, the node and Forge.
- **Decision:**
  1. The UBOS source code is closed. The owner makes the repository private; only the owner can.
  2. The open-edition model (AGPL-3.0) of DEC-028 is withdrawn, pending the legal review of DEC-019. The legal review settles the licence of every folder before any release. `crates/LICENSE` and the per-folder files stay as they are until then.
  3. The developer kit of DEC-144 ships binaries and the example Buk sources only, under a notice: evaluation use, no redistribution, terms to follow.
- **Consequences:**
  - Commercial control rests on licence files signed by the owner, on counting active users, and on contracts, with closed binaries.
  - Copies made while the repository was public may have been taken under the AGPL terms in force then. The legal review assesses this.
- **Affects:** DEC-019, DEC-028, DEC-144, `LICENSING.md`

### DEC-146 — Business model: UBOS as a digital chip
- **Date:** 2026-12-28 · **Status:** Accepted
- **Context:** The owner set the commercial direction in a series of discussions, for the US market first:
  - UBOS is positioned as a digital chip.
  - Building a business system with AI alone must cost the customer more than building it with AI on UBOS.
  - The owner does not want to count users or company size.
  - The chip itself is simple and reliable, and the price shows in services.
  - Large enterprises need many chips and pay the same price; the aim is volume and market share.
  - UBOS is the base chip for high-reliability financial systems built with AI.
  
  This record follows DEC-145 (the source code is not public).
- **Decision:**
  1. **The chip.**
     - One product, one price per production server, with no editions by users or size.
     - The licence is perpetual and bound to the server: the server prints a fingerprint, and the owner issues a licence file signed for that fingerprint and checked offline at every start.
     - The fingerprint matching is tolerant, so that cloud migration and hardware changes do not invalidate it.
     - A move to another server is allowed a limited number of times a year.
     - A mismatch opens a grace period with warnings. It never stops a running system abruptly.
  2. **Price.**
     - The price is low enough that building the same system with AI alone does not pay.
     - Indicative figures, not a price list: about USD 1,000 per production server; a standby server at half price; development and test servers free; optional yearly maintenance (updates and patches) at about USD 200 per server.
     - Without maintenance, a server keeps working on the version it has.
     - Large enterprises buy many servers at the same price.
     - Use by individuals and non-commercial use may be free under the licence terms.
  3. **Services carry the price.** The services are:
     - maintenance;
     - support in tiers of response time;
     - review of Buks written with AI (logic, permissions, defects);
     - deployment and high availability;
     - custom Buks and data migration;
     - training and certification of developers;
     - ready-made industry Buks.
     
     Certified partners may later provide services.
  4. **The product principle.**
     - Reliability and stability come before features.
     - The kernel stays small, and new capabilities go into Buks where possible.
     - The BPA standard stays stable, so that Buks written for 1.x keep running.
     - Every release passes the full conformance suite.
     - Defects are corrected by errata releases, as BPA 1.0.1 does.
  5. **The standard is published; the implementation is closed.**
     - The BPA standard text, its schemas and its conformance vectors may be published, so that anyone can write Buks against it.
     - The kernel, the node and Forge stay closed and ship as binaries.
     - A conformance certification for developers and Buks marks reliability.
  6. **The target market.** Financial and other high-reliability business systems built with AI. AI writes the business part; the kernel provides permissions, approvals, concurrency, exact decimals and the full bitemporal history.
- **Consequences, not scheduled by this record:**
  - **PH-5 candidates:** the server fingerprint, the signed licence file, the grace period and moves; a download and payment site; the external edition of the standard and its certification.
  - **A measured comparison** of one system built with AI alone and with AI on UBOS, preferably a financial case: cost, time and defects.
  - **A small financial reference Buk**, drawn from the frozen requirements `fin-req-v1.0`, as evidence for the target market, after the PH-3 and PH-4 acceptance. The finance requirements stay frozen; the Buk only implements them.
  - **Evidence for financial customers:** published conformance results, a third-party security audit (for example SOC 2) and reference customers.
  - **The legal review (DEC-019)** settles the licence terms, including non-commercial free use and the licence of the published standard.
- **Not features:** nothing in this record introduces tokens, cryptocurrencies or other topics excluded by CST-008.
- **Affects:** DEC-019, DEC-028, DEC-144, DEC-145, PH-5 planning

### DEC-147 — The Buk developer reference
- **Date:** 2026-12-30 · **Status:** Accepted
- **Context:** The standard (`standard/spec/`), the interfaces of the node, Forge and the SDK, and the installation guide exist. How to write a Buk does not exist as a document: the model, logic, sheets, seed and test formats are known only from Forge's source, decisions and the two sample Buks. People can learn from the samples; AI writes wrong Buks. DEC-146 makes AI-built systems the target market. The owner confirmed the plan with the suggested defaults.
- **Decision:**
  1. **Location and language.** A new folder `docs/buk-reference/` holds the reference in English, with a Chinese introduction. It is a guide, not a specification volume: it carries no requirement IDs and cites the standard and the interfaces where they apply.
  2. **Contents.** The reference has these chapters:
     - an overview;
     - `forge.toml`; the model (classes, fields, keys, validations, relations, ports, `ui` annotations);
     - lifecycles; access policies; governance sheets, workflows and schedules;
     - the logic language and every capability (`commit.*`, `read.*`, `search.*`, `run.*`, `ledger.*`);
     - seed; shipped tests; upgrades and lenses; the external interfaces; error codes; pitfalls and limits;
     - recipes.
     
     Appendices: a working agreement for AI (a `CLAUDE.md` template for a Buk project) and a keyword index.
     
     The reference covers only what is implemented and checked by Forge under BPA 1.0; changes of BPA 1.0.1 and 1.1 are marked.
  3. **Accuracy.** Every example is a runnable Buk under `docs/buk-reference/examples/`. A checker run by `regen_all.sh` and CI does two things:
     - it runs `forge check` and `forge test` on every example;
     - it fails when a keyword or capability that Forge accepts is not covered by the reference.
  4. **Developer kit 0.2.0.** The kit ships the reference and the AI working agreement, and is rebuilt for Linux, macOS and Windows.
  5. **Validation.** A fresh AI session builds the expense Buk from the requirement text alone, with only the kit and the reference. It must pass:
     - `forge test` passes, and every rule of the requirement has a scenario;
     - on a development server, submission, two-level approval and payment work in a browser;
     - nobody edits its code.
     
     Time, iterations and the places it got stuck are recorded, and the reference is revised from them.
- **Not changed:** `standard/`, Forge and kernel behaviour, the finance requirements. Missing features found on the way (for example `forge install`, clearer errors) are recorded for a later decision.
- **Found while writing the reference** (2026-12-30; stated in the reference, chapter 12 is canonical; nothing fixed; for a later decision):
  1. **`forge check` misses errors that fail only at run time.** It does not report:
     - syntax errors in validation `rule`s and port `guards`;
     - a class `lifecycle` URI that names nothing;
     - port `states` and `transition`s that the lifecycle does not have;
     - unknown fields in `field_rules`, `set` effects, keys and logic expressions;
     - unknown members of a class (a misspelt key is ignored);
     - expressions in `do` and `call` arguments and in `fail` details;
     - `capabilities` narrower than the logic uses (only `forge verify` finds it).
     
     `type_error` names no position. Suggested first, because an AI fixes only what it is told.
  2. **Shipped `kind: buk` tests do not enforce access control.** Access rules need `kind: scenario` with `fixture: installed`, which does not ship. Those tests also cannot assert states, pending changes or schedules.
  3. **A failure inside a workflow step is invisible to the caller.** For example `commit.transition` from a port that does not declare the transition: the object stays in its state.
  4. **Port parameters are not validated in BPA 1.0** (finding 4 of BPA 1.0.1). Field and parameter `default`s are not filled. Read policies do not govern port results.
  5. **Upgrades:**
     - **Suspected kernel defect:** an upgrade fails with `MODEL.INVALID_VALUE` when a lens renames or drops a field and the class's seed changes in the same upgrade.
     - Lens findings often carry no message.
     - A breaking port change is refused even at a major version.
     - One schema step per class per upgrade.
     - A fresh install of a later version records no schema steps.
     - `forge verify --previous` accepts a downgrade.
  6. **Logic:**
     - `search.query` with `group_by`/`aggregates` returns no items.
     - `try` does not undo staged changes.
     - Several instruction arguments are accepted and ignored.
     - `run.logic` needs a version hash Forge cannot give.
     - `emit.event` depends on a class member `events` that the standard's class declaration lacks.
  7. **Server and Forge:**
     - The REST facade differs from IF-NOD-020…022: the route shape, no OpenAPI, no REST create/update or history.
     - The `dev` preset accepts requests without credentials.
     - Projects with `[[buk.dependencies]]` fail `forge check` and `forge test`.
     - There is no `forge install`.
  8. **From the AI trial** (2026-12-30, `verify/reports/buk-trial-expense/`; the reference was revised, code not changed):
     - **The web client shows a server refusal only briefly.** Live validation, debounced by 300 ms, overwrites the refusal, and it ignores displayed defaults, so it can say "… is required" wrongly. The defect is in `clients/web/src/screens/FieldsForm.tsx`.
     - **The inbox lists approvals whose rule names only roles by the `approve` policy.** The decision is still refused, so this is a display defect, not an escalation.
     - **The `installed` test fixture does not enforce named permissions.** A missing `workflow.start` policy shows only on a server running with `--access policy`.
     - **Refusals say too little.** `IAM.NOT_FOUND` names no action, resource or policy, and a branch-level refusal looks like a missing object.
     - **A row rule has no single place.** It is written for reads, for each object port and for each list port, and no tool reports a port that was missed.
     - **In `execute`, a top-level `principal` or `as:` is silently ignored.**
     - **Workflow ports answer an unrelated person with a guard or decision error**, which reveals that the object exists.
- **Affects:** DEC-144, DEC-146, `CLAUDE.md` (path table)

### DEC-148 — Forge catches what fails at run time
- **Date:** 2026-12-30 · **Status:** Accepted
- **Context:**
  - DEC-147 listed defects that `forge check` and `forge test` let through (its findings 1, 2 and 8).
  - In the AI trial, `forge check` gave 0 findings in all 32 runs. An access leak would have shipped green but for a negative test the AI happened to write.
  - The owner confirmed the plan with the suggested defaults.
- **Decision:**
  1. **`forge check`** reports what fails at run time (FR-DEV-014), using the kernel's own parsers:
     - rules, guards, keys, field rules, `set` effects and logic expressions;
     - lifecycles, states and transitions;
     - misspelt class members, as **errors**;
     - capabilities the logic uses and the manifest lacks.
     
     Every error finding names its place (FR-DEV-015).
  2. **Tests.** Tests with the fixture `installed` enforce policies as a Server with `--access policy` does (FR-DEV-054). The principal named by a test step is honoured or is an error (FR-DEV-055).
  3. **Not now.** Access control in shipped `kind: buk` tests changes what the kernel runs at installation. It is deferred until the packages chapter of the frozen standard is checked.
  4. **Consequences.**
     - Sample Buks and examples that fail the new checks are corrected in their data, and each correction is recorded.
     - Chapter 11 of the Buk reference gains the new findings.
     - The pitfalls they remove are marked fixed in chapter 12, keeping their numbers.
     - Developer kit 0.3.0 is built for Linux, macOS and Windows.
  5. **Measurement.** About 15 typical AI mistakes are seeded into the trial's expense Buk, and the number `forge check` and `forge test` catch is counted before and after.
- **Not changed:** kernel behaviour at run time (port parameters are BPA 1.0.1), the web client, the inbox, `standard/`, the finance requirements.
- **Affects:** DEC-147, FR-DEV-014, FR-DEV-015, FR-DEV-054, FR-DEV-055, `docs/buk-reference/`

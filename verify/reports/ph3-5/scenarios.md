# VER-SCN-3510 — the leave scenarios through the browser on the generated Web UI

PH-3 step 5, part 5c (DEC-123). The scenarios SCN-601 … SCN-608 of the leave system
(`docs/50-system/10-requirements/04-scenarios/07-leave.md`) are driven through the Web UI
the Server generates for the `leave` Buk 2.0, in Chromium with Playwright, on a memory VAE
and on PostgreSQL 16. Every person signs in as their own principal; nobody acts through
the API except the administrator, who moves the test clock, gives one task and — for
SCN-608 — prepares the upgraded VAE.

```
(cd clients/web && npm ci && npm run build)
python3 verify/scenarios/web/run.py --backend memory
PGPASSWORD=… python3 verify/scenarios/web/run.py --backend postgres --database "host=127.0.0.1 user=U dbname=D"
```

`run.py` starts two Servers per backend (`dev` preset for the test clock, `--access
policy`, the built client) and prints PASS or FAIL per scenario:

- **A** — `setup.py --no-grant`: `leave` 2.0 and the sample organisation Harbor Lane
  Studio (12 employees, each with a principal and the role the policies of the Buk name).
  `scn_601_607.mjs` goes through 2027 from 1 January to 31 December: the annual grant, the
  requests of SCN-601 … SCN-606 on the days the scenarios name, the year-end close.
- **B** — `leave` 1.0, the sample requests written under 1.0 and 1.1 through the API and
  the upgrades 1.0 → 1.1 → 2.0 with `migrate`, done by the functions of
  `buks/leave/demo/run.py` up to 2027-08-24 (50 checks of the demonstration, 0 failed);
  `scn_608.mjs` then reads and uses the upgraded VAE in the browser.

The scripts find everything by the roles and the labels the pages show (`lib.mjs`); the
names of the Buk are in `leave.mjs` and the two scenario scripts. The organisation adds no
policy: what people read comes from the policies the Buk ships (finding 1 below).

## Result

Run of 2026-12-23 on this branch: **82 checks, 0 failed on each backend** (memory 287 s,
PostgreSQL 16 397 s). JSON reports: `scenarios-memory.json`, `scenarios-postgres.json`.

| Scenario | Checks | Memory | PostgreSQL 16 |
|---|---|---|---|
| SCN-601 | 14 | PASS | PASS |
| SCN-602 | 7 | PASS | PASS |
| SCN-603 | 6 | PASS | PASS |
| SCN-604 | 5 | PASS | PASS |
| SCN-605 | 6 | PASS | PASS |
| SCN-606 | 8 | PASS | PASS |
| SCN-607 | 6 | PASS | PASS |
| SCN-608 | 13 | PASS | PASS |
| VER-SCN-3510 step 2 | 17 | PASS | PASS |
| **all** | **82** | **82 passed, 0 failed** | **82 passed, 0 failed** |

Every view payload the pages received in both runs says `view.source: generated`
(0 payloads from a declared view), and no page logged a console error or an uncaught
exception beside the refusals the scenarios ask for (403, 404, 422).

## The checks of VER-SCN-3510 step 2

| Requirement of the step | Where it is checked |
|---|---|
| views generated from the model with no declared view | every list, detail, form and card payload of both runs: `source` is `generated` (last check of each script); the form of a leave type is created and edited without any declared view |
| navigation and actions follow permissions | Chen Wei is shown 5 classes, HR 8; his record offers Approvers, Balance, Request — none of the 14 ports marked `ui: {hidden: true}`, no port of HR; Dana Okafor's list of requests is empty and the address of another person's request answers 404; an employee is offered neither New nor Edit on leave types; a request offers Decline to its current approver and Withdraw to its requester only |
| a form shows the validation preview at the field | the form of a new leave type shows "Name is required" below the field while it is typed, and nothing at a field not yet touched; the refusals of a submission (`invalid_period`, `no_business_days`, `insufficient_balance`, `unknown_leave_type`) are shown below the fields they name (finding 4) |
| the inbox lists tasks and approvals with counts | Bruno Costa: "Waiting for your approval (2)", "Tasks (1)", the navigation shows 3; after an approval 1 is left; a requester sees "Your requests that wait for a decision (1)" |
| the timeline shows every version and transition with actor and time | SCN-601 (created; pending → approved, approved by Bruno Costa), SCN-603 (two approvals in order with their dates), SCN-605 (the escalation of 2027-03-09 with both persons), SCN-606 (approved → cancelled by the requester), the edited leave type (created, changed with the field before and after), SCN-608 (the versions written under 1.0) |

Also asked for by the task: a rejection (SCN-601 A2, the port Decline), a reassignment
(SCN-601, by picking a person), and the creation and the change of an object through its
generated form (the leave type Study leave).

## Checks per scenario

### SCN-601

| # | Check | Memory | PostgreSQL |
|---|---|---|---|
| 1 | step 1: on 2027-01-04 Chen Wei submits annual leave 2027-01-11 … 01-12 through the form of his record → pending, 2 days, assigned to his manager Bruno Costa | pass | pass |
| 2 | his request offers Withdraw; Decline is shown as not available to him; no internal port is offered | pass | pass |
| 3 | his inbox lists the request as one of his that wait for a decision, and nothing to approve | pass | pass |
| 4 | A2 (as R009): Dana Okafor submits 2 days → pending with Bruno Costa | pass | pass |
| 5 | step 2: on 2027-01-05 Bruno Costa approves from his inbox → the approval is applied; one approval is left | pass | pass |
| 6 | A2: the request of Dana Okafor offers Bruno Costa the action Decline (and not Withdraw) | pass | pass |
| 7 | A2: he declines → the request is rejected | pass | pass |
| 8 | the request is approved, a deduction is posted and the balance is 13 | pass | pass |
| 9 | postcondition 1: the request shows who approved it and when — its timeline holds every version with its actor and time, the transition pending → approved on 2027-01-05, and names Bruno Costa as the approver | pass | pass |
| 10 | A2: Dana Okafor reads her request as rejected; nothing is deducted (the balance is the one before the request, nothing is reserved) | pass | pass |
| 11 | A4 (as R026): Hugo Martin submits exactly 3 days → one step, with his manager Farid Haddad | pass | pass |
| 12 | reassignment: Farid Haddad passes the approval of Hugo Martin's request on by picking a person — the list offers the people the policies let read and decide it (the approvers of the ladder Elena Petrova and Jonas Berg, and the two administrators), not the requester, not himself and no other employee; after it his inbox no longer lists the approval | pass | pass |
| 13 | the person it was passed on to, Elena Petrova, finds it in her inbox and approves | pass | pass |
| 14 | the request is approved and its timeline names Elena Petrova as the approver | pass | pass |

### SCN-602

| # | Check | Memory | PostgreSQL |
|---|---|---|---|
| 1 | precondition: Keiko Tanaka has 17 days of annual leave | pass | pass |
| 2 | step 1: on 2027-01-11 she submits 2027-02-01 … 02-26 (19 business days) → refused at once with insufficient_balance, shown at the fields of the period; the refusal states 19 days requested and 17 available | pass | pass |
| 3 | A4: a Saturday and a Sunday → refused with no_business_days at the fields of the period | pass | pass |
| 4 | A5: a period that ends in the next year → refused with invalid_period at the fields of the period | pass | pass |
| 5 | postcondition 1: the refused submissions left no request and reserved nothing | pass | pass |
| 6 | step 2: on 2027-01-12 she submits 2027-02-01 … 02-19 (14 business days) → accepted as pending; 14 days are reserved | pass | pass |
| 7 | A3: days reserved by the pending request count — 4 more days against 3 available are refused | pass | pass |

### SCN-603

| # | Check | Memory | PostgreSQL |
|---|---|---|---|
| 1 | step 1: on 2027-01-05 Grace Kim submits 2027-01-18 … 01-22 → pending, 5 days, assigned to her manager Farid Haddad, two steps | pass | pass |
| 2 | step 2: on 2027-01-06 Farid Haddad approves from his inbox | pass | pass |
| 3 | the request stays pending, now assigned to the department head Elena Petrova; the balance is still 19 | pass | pass |
| 4 | step 3: on 2027-01-07 Elena Petrova approves from her inbox | pass | pass |
| 5 | the request is approved; a deduction of 5 days is posted; the balance is 14 | pass | pass |
| 6 | postcondition 1: both approvals are in the timeline in order with their dates — Farid Haddad on 2027-01-06, Elena Petrova on 2027-01-07 | pass | pass |

### SCN-604

| # | Check | Memory | PostgreSQL |
|---|---|---|---|
| 1 | step 1: on 2027-02-08 Bruno Costa, the manager, submits 2027-03-01 … 03-03 (3 days) → pending, assigned to the department head Alice Zhang, not to himself | pass | pass |
| 2 | step 2: on 2027-02-09 Bruno Costa cannot approve his own request — his inbox lists it among his own requests without an Approve button, the request shows Decline as not available, and the call a page would send is refused (403); the request is unchanged | pass | pass |
| 3 | A2: Jonas Berg, who is not the current approver, is offered no decision — nothing in his inbox, Decline not available — and the call is refused (403) | pass | pass |
| 4 | step 3: on 2027-02-10 Alice Zhang approves from her inbox | pass | pass |
| 5 | the request is approved, 3 days are deducted, and the timeline names Alice Zhang — not the requester — as the approver | pass | pass |

### SCN-605

| # | Check | Memory | PostgreSQL |
|---|---|---|---|
| 1 | step 1: on Thursday 2027-03-04 Chen Wei (13 days) submits 2027-03-15 … 03-19 (5 days) → pending with Bruno Costa; the step is due on Monday 2027-03-08 | pass | pass |
| 2 | on the due day the approval still waits for Bruno Costa, who does not act | pass | pass |
| 3 | step 2: at the start of Tuesday 2027-03-09 the step has escalated — Bruno Costa's inbox no longer offers the approval | pass | pass |
| 4 | the request is assigned to the department head Alice Zhang; the timeline records the escalation on 2027-03-09 with both persons (Bruno Costa → Alice Zhang) | pass | pass |
| 5 | step 3: on 2027-03-10 Alice Zhang approves from her inbox — one decision | pass | pass |
| 6 | the request is approved; 5 days are deducted (balance 8) | pass | pass |

### SCN-606

| # | Check | Memory | PostgreSQL |
|---|---|---|---|
| 1 | step 1: on 2027-04-01 Grace Kim (14 days) submits 2027-04-26 … 04-30 (5 days) → pending with Farid Haddad | pass | pass |
| 2 | her manager approves on 2027-04-02 | pass | pass |
| 3 | the department head approves on 2027-04-05 | pass | pass |
| 4 | the request is approved; the balance is 9 | pass | pass |
| 5 | the approved request offers its requester the action Withdraw | pass | pass |
| 6 | step 2: on 2027-04-12 Grace Kim cancels the request → cancelled; the 5 days return (balance 14 again) | pass | pass |
| 7 | the timeline shows every transition with its actor and time: pending → approved on 2027-04-05 (approved by Farid Haddad, then Elena Petrova), approved → cancelled on 2027-04-12 by Grace Kim | pass | pass |
| 8 | a cancelled request offers no action that can be used | pass | pass |

### SCN-607

| # | Check | Memory | PostgreSQL |
|---|---|---|---|
| 1 | HR posts the annual grant of 2027 from the page of the leave year: 24 grants (12 employees, 2 leave types) | pass | pass |
| 2 | after the grant Alice Zhang has 20 days of annual leave (5 carried in) and 10 of sick leave; Chen Wei has 15 | pass | pass |
| 3 | A2: a second grant of the same year posts nothing (refused or 0 grants; the balance stays 20) | pass | pass |
| 4 | step 3: at the end of 2027-12-31 HR closes the year from the page of the leave year → annual balances above 5 days lapse (Alice Zhang 20 → 5, Chen Wei 8 → 5), every sick balance lapses in full (10 → 0) | pass | pass |
| 5 | A1: the request of Keiko Tanaka that was still pending at the year end is rejected before the lapse; its reserved days are free (17 → 5 carried over) | pass | pass |
| 6 | A2: the close runs once — a second close is not offered or posts nothing; the balance stays 5 | pass | pass |

### SCN-608

| # | Check | Memory | PostgreSQL |
|---|---|---|---|
| 1 | precondition: the requests of the sample up to 2027-08-24 were written under 1.0 and 1.1 through the API, the Buk was upgraded 1.0 → 1.1 → 2.0 by the administrator, and the port migrate took the requests in flight over | pass | pass |
| 2 | step 2: R012, written under 1.0, is read on its generated page — Reason shows None (the default the lens gives), its state cancelled and its period 2027-04-26 … 04-30 with 5 days are unchanged | pass | pass |
| 3 | its timeline holds the versions written under 1.0, each with its actor and time | pass | pass |
| 4 | step 3: R021, submitted under 1.1 with a reason, reads Vacation | pass | pass |
| 5 | A1: R030, pending at the upgrade to 2.0, keeps its approver (Bruno Costa) and its due date (2027-08-24) | pass | pass |
| 6 | A1: Bruno Costa finds it in the inbox and approves it under 2.0 | pass | pass |
| 7 | the approval took effect — the request moved on (approved, or assigned to the next approver) — and the timeline names the approver | pass | pass |
| 8 | the generated form offers the reason as a choice among the listed values only: none, vacation, family, medical, other | pass | pass |
| 9 | step 3: Hugo Martin submits a request with the reason vacation → stored with it | pass | pass |
| 10 | A2: a value outside the list as reason → the submission is refused (422) with the error at the field reason_code | pass | pass |
| 11 | step 4: Keiko Tanaka submits a request without a reason → it reads None | pass | pass |
| 12 | every view payload of these pages was generated (no declared view) | pass | pass |
| 13 | no page reported an error of its own | pass | pass |

### VER-SCN-3510 step 2

| # | Check | Memory | PostgreSQL |
|---|---|---|---|
| 1 | validation preview at the field: while the form of a new leave type is typed, the Server's error of the emptied required field is shown below that field, and no error at a field not yet touched | pass | pass |
| 2 | create through the generated form: HR adds the leave type Study leave (3 days), and its page opens | pass | pass |
| 3 | edit through the generated form: the entitlement is changed to 5 and the page shows it | pass | pass |
| 4 | timeline of the edited object: two versions (created, changed), each with the actor Jonas Berg and its time, the change naming the field with its value before and after | pass | pass |
| 5 | the list of leave types shows the new one | pass | pass |
| 6 | actions follow permissions: an employee reads the leave types and is offered neither New nor Edit | pass | pass |
| 7 | the administrator gives Bruno Costa a task (work route) | pass | pass |
| 8 | navigation follows permissions: Chen Wei is shown Department, Employee, Leave request, Leave approval step and Leave type — not Leave year, Leave policy, Leave action or the ledger | pass | pass |
| 9 | the list of employees shows Chen Wei his own record only | pass | pass |
| 10 | actions follow permissions: his record offers Approvers, Balance and Request — no port of 1.x, no internal port, no port of HR (Bind, Open balance) | pass | pass |
| 11 | a refusal at the field: first day after last day is refused (422) and the reason invalid_period is shown below First day and Last day, not above the form | pass | pass |
| 12 | a leave type the organisation does not keep is refused at the field Leave type | pass | pass |
| 13 | an employee does not see the requests of others: Dana Okafor's list of leave requests is empty and the address of Chen Wei's request shows no record (404) | pass | pass |
| 14 | the inbox lists approvals and tasks with their counts: Bruno Costa has 2 approvals and 1 task, the navigation shows 3 waiting | pass | pass |
| 15 | the approver keeps reading what he decided: both requests stay in Bruno Costa's list after the decisions (policy leave-request-readers of the Buk; no policy of the organisation) | pass | pass |
| 16 | views are generated with no declared view: every view payload the pages received (lists, details, forms) says source generated | pass | pass |
| 17 | no page reported an error of its own (console errors, uncaught exceptions) beside the refusals the scenarios ask for | pass | pass |

## Screenshots

Chromium, 1280 × 800, device scale factor 1, PostgreSQL run (`scenarios/`):

| File | What it shows |
|---|---|
| `02-form-preview.png` | the generated form of a new leave type: the Server's error below the field while typing |
| `03-employee-actions.png` | the record of an employee: three actions, no internal port |
| `04-refusal-at-fields.png` | `invalid_period`, refused by the logic of the port, shown below First day and Last day |
| `05-inbox-approvals-tasks.png` | the inbox of an approver: two approvals and a task, with their counts |
| `07-timeline-two-approvals.png` | the history of a request approved on two levels: both approvers named |
| `08-reassign-pick.png` | passing an approval on: the people who may decide it, offered as a list |
| `10-timeline-escalation.png` | the escalation in the history: the approver and the due day before and after |
| `12-old-request-reason-none.png` | a request written under 1.0, read after the upgrades: Reason shows None |

## The four findings of part 5b, fixed for every Buk

1. **What people read ships with the Buk.** `buks/leave/v2.0/sheets/access.yaml` holds five
   more policies (own record, requests of the requester and of the approvers of the ladder
   with their steps and history, the lists and the reference data, HR, the leave types HR
   keeps); `setup.py` no longer adds any. An approver keeps reading a request after the
   decision by the list `readers` of the request and of its steps; for that, a policy now
   reads a list of texts as a set (DSN-DVM-802, Phase note).
2. **Ports kept out of the generated UI.** `ui: {hidden: true}` on a port declaration:
   no action of a view, no port of the navigation, no form and no execution through the UI
   routes (IF-DVM-014, IF-NOD-071, -072, -075, -076). 14 ports of the Buk are marked. A
   change of `ui` alone is an annotation of a port, so the ports of 1.x could be marked.
3. **Who approved, in the history of what the approval changed.** The approval evidence of
   a pending change follows the workflow instances its application starts into the audit
   records of their commits (DSN-DVM-551, IF-NOD-074): the history of a leave request
   names its approvers.
4. **A refusal at its field.** A refusal that names fields — the details of a `fail`
   (`field`, `fields`), a violated validation by the fields its rule reads — is one error
   per field in `errors[].field` (IF-NOD-072, -076, -077), and the client shows it there.

Smaller findings done: reassignment by picking a person (`GET candidates`, IF-NOD-079);
the result of a port is shown whatever its shape; the client is built in several files
(the largest 285 kB, was one of 557 kB); the label of a port can be declared (`ui.label`).

## Observations of this run (not fixed here)

| # | Observation | Proposed for |
|---|---|---|
| O-1 | The kernel's "Reject" of an approval in the inbox rejects the pending change and leaves the leave request pending (LV-19: no `on_rejected`); a rejection that ends the request is the port Decline. The same holds for "Withdraw" on an own pending change. | step 7 (clause for a rejection hook, 1.0-rc13) |
| O-2 | The leave type of a request is typed as its code: leave types are data of the organisation (FR-LEAVE-012), and a port parameter cannot be a reference by key. Typing an unknown code is refused at the field. | step 7 (a reference or key-lookup parameter) |
| O-3 | An object created through its generated form gets its identifier as slug; the Buk finds a leave type by the slug of its code, so a leave type added in the UI cannot be requested until its slug is set through the API. | step 6 (a slug rule of the class, or the key as slug) |
| O-4 | The inbox item of an approval shows the approval step, not the request it belongs to (its period and days are one click away). | step 7 (the subject of a pending change in the payload) |
| O-5 | The history names the initiator of a workflow instance as the actor of its steps: the escalation of 2027-03-09 reads "Changed by Chen Wei". | step 7 (the audit record of a workflow step names the workflow) |
| O-6 | `insufficient_balance` states the days requested and available in the details of the refusal (`explanation`); the page shows the message only. | step 6 (show the details of a refusal) |
| O-7 | The people an approval can be passed on to include the administrators, whom the policy `administrators` permits everything. | none — it is what the policies say |
| O-8 | A request that ended under 1.x has no `requester` after `migrate` (it is not rewritten), so in the Web UI only HR reads it. | owner's decision: rewrite ended requests in `migrate`, or keep |
| O-9 | A task is listed in the inbox of its assignee; claiming it needs the permission `task.work`, which is the organisation's to grant — the Buk does not. | step 6 (default policies of the work classes) |
| O-10 | The approval evidence reaches the audit records of workflow commits only where the processes of workflow steps are recorded — under a Server; a bare kernel records none. | step 7 (with the clause for STD-LGS-043) |

## Code scan (VER-SCN-3510 step 3)

```
grep -rnE "Leave[A-Z][A-Za-z]+|leave[._-][a-z]+|request_leave|reason_code|approver_principal|hr_approver|open_balance|first_day|last_day|leave_type|\bEmployee\b|\bDepartment\b|\breaders\b" \
  clients/web/src clients/web/index.html crates/ubos-node/src/ui.rs crates/ubos-dvm/src/views.rs crates/ubos-node/src/server.rs
grep -rnwiE "leave|employee|department" clients/web/src clients/web/index.html crates/ubos-node/src/ui.rs crates/ubos-dvm/src/views.rs
```

Both print **0 lines**: no class, port, field, role or policy of the `leave` Buk in the
web client, in the UI routes of the Server or in the view code of the kernel. (The word
"leave" occurs once in `server.rs` as an English verb, "Enter or leave a degraded mode",
and three times in the built bundle as names of DOM events of React.)
Without its last three alternatives (the words Employee, Department and readers) the first
pattern also prints 0 lines for all of `crates/*/src`.

---
id: UBS-REQ-04-07
title: Scenarios — Leave Requests (First Small Business Package)
status: draft
phase: PH-2
depends_on: [UBS-REQ-04, UBS-REQ-05-20]
---

# Scenarios — Leave Requests (SCN-601 … SCN-608)

These scenarios are the acceptance backbone of the leave-request system, the `leave` Buk
that validates the kernel in PH-2 (DEC-108, DEC-110). The business rules are the
requirements FR-LEAVE-011 … FR-LEAVE-052 (UBS-REQ-05-20). The persons, dates and figures
come from the sample organisation **Harbor Lane Studio** in `buks/leave/sample/`: the
request numbers (`R001` …) are those of `requests-2027.json`, and every outcome and balance
named here is in the generated expected results (`expected-requests.csv`,
`expected-balances.csv`, `expected-ledger.csv`). All dates are days in UTC (DEC-109).

There is no page: the scenarios run through the API and the Forge commands (DEC-108).

## Domain context (informative)

| Item | Notes |
|---|---|
| Departments | Engineering (head Alice Zhang E01, manager Bruno Costa E02, staff Chen Wei E03 and Dana Okafor E04); Sales (head Elena Petrova E05, manager Farid Haddad E06, staff Grace Kim E07 and Hugo Martin E08); People (head Ines Moreau E09, manager Jonas Berg E10, staff Keiko Tanaka E11 and Liam Novak E12) |
| HR approver | Jonas Berg (E10), the manager of People |
| Leave types | annual leave: 15 days a year, at most 5 carried over; sick leave: 10 days a year, none carried over |
| Calendar 2027 | business days are Monday to Friday except 8 holidays: 01-01, 02-15, 05-31, 07-05, 09-06, 11-25, 11-26, 12-24 |
| Approval | up to 3 days: the manager; more than 3 days: the manager, then the department head; a manager's request: the department head; a department head's request: the HR approver; nobody decides their own request |
| Escalation | a step not decided within 2 business days moves to the next approver (manager → department head → HR approver) |
| Activity of 2027 | 45 requests: 32 approved, 4 rejected, 6 refused at submission, 3 cancelled; 5 escalations; package version 1.1 from 2027-07-01 |

### SCN-601 — A short leave request is approved by the manager
- **Goal:** An employee asks for a few days of leave, the manager approves, and the days leave the balance.
- **Personas:** PER-BusinessUser, PER-Approver
- **Systems:** DVM, NOD
- **Phase:** PH-2
- **Preconditions:** 1. The `leave` Buk is installed and the sample organisation is loaded. 2. The grant of 2027 is posted: Chen Wei (E03) has 15 days of annual leave.
- **Main flow:**
  1. On 2027-01-04 Chen Wei submits annual leave from 2027-01-11 to 2027-01-12 (R001) → the request is `pending` with 2 days, assigned to his manager Bruno Costa.
  2. On 2027-01-05 Bruno Costa approves → the request is `approved`; a deduction of 2 days is posted; the balance is 13.
- **Alternate and failure flows:**
  - A1. The period spans a weekend and a holiday (R006: 2027-02-12 to 2027-02-16) → only the 2 business days are counted and deducted.
  - A2. The manager rejects (R009) → the request is `rejected`; nothing is deducted.
  - A3. Sick leave is requested on its first day and approved the same day (R014) → the deduction is posted to the sick balance only.
  - A4. A request of exactly 3 days (R026) → the manager alone decides.
- **Postconditions (observable):** 1. The request shows who approved it and when. 2. The balance equals the sum of the ledger entries of the employee and leave type.
- **Business rules exercised:** FR-LEAVE-011, FR-LEAVE-013, FR-LEAVE-021, FR-LEAVE-031, FR-LEAVE-032, FR-LEAVE-041, FR-LEAVE-043, FR-LOC-041, FR-FLOW-041
- **Verification:** SCN

### SCN-602 — A request beyond the balance is refused
- **Goal:** A submission that the balance does not cover is refused at once with the reason, and nothing is stored.
- **Personas:** PER-BusinessUser
- **Systems:** DVM, NOD
- **Phase:** PH-2
- **Preconditions:** 1. Keiko Tanaka (E11) has 17 days of annual leave (2 carried in, 15 granted).
- **Main flow:**
  1. On 2027-01-11 Keiko Tanaka submits annual leave from 2027-02-01 to 2027-02-26 (R003), 19 business days → refused with `insufficient_balance`; the refusal states 19 days requested and 17 available.
  2. On 2027-01-12 she submits 2027-02-01 to 2027-02-19 (R004), 14 business days → accepted as `pending`.
- **Alternate and failure flows:**
  - A1. The days equal the balance exactly (R031: 3 days against 3) → accepted.
  - A2. The balance is 0 (R033) → refused.
  - A3. Days are reserved by a pending request (R037: 8 days against a balance of 10 of which 5 are reserved by R036) → refused.
  - A4. The period holds no business day (R035, a Saturday and a Sunday) → refused with `no_business_days`.
  - A5. The period ends in the next year (R044) → refused with `invalid_period`.
- **Postconditions (observable):** 1. A refused submission leaves no request and no ledger entry. 2. No balance of the sample year is ever negative.
- **Business rules exercised:** FR-LEAVE-032, FR-LEAVE-033, FR-LEAVE-021, FR-RULE-011
- **Verification:** SCN

### SCN-603 — A request of more than three days needs two approvals
- **Goal:** Longer leave is approved by the manager and then by the department head; the days are deducted only after the last approval.
- **Personas:** PER-BusinessUser, PER-Approver
- **Systems:** DVM, NOD
- **Phase:** PH-2
- **Preconditions:** 1. Grace Kim (E07) has 19 days of annual leave.
- **Main flow:**
  1. On 2027-01-05 Grace Kim submits annual leave from 2027-01-18 to 2027-01-22 (R002), 5 days → `pending`, assigned to her manager Farid Haddad; two steps are needed.
  2. On 2027-01-06 Farid Haddad approves → the request stays `pending`, now assigned to the department head Elena Petrova; the balance is still 19.
  3. On 2027-01-07 Elena Petrova approves → `approved`; a deduction of 5 days is posted; the balance is 14.
- **Alternate and failure flows:**
  - A1. 4 business days across a weekend (R027) → two steps, as the threshold is passed.
  - A2. The department head rejects after the manager approved (R021) → `rejected`; nothing is deducted.
  - A3. A manager's own request of 5 days (R010) → one step, the department head.
  - A4. A department head's own request (R011, R017) → one step, the HR approver.
- **Postconditions (observable):** 1. Both approvals are recorded in order with their dates. 2. Exactly one deduction refers to the request.
- **Business rules exercised:** FR-LEAVE-041, FR-LEAVE-043, FR-RULE-041, FR-FLOW-041, FR-FLOW-042, FR-FLOW-044
- **Verification:** SCN

### SCN-604 — Self-approval is refused
- **Goal:** Nobody decides their own request, even a person who normally approves for the department.
- **Personas:** PER-Approver, PER-InternalAuditor
- **Systems:** DVM, NOD
- **Phase:** PH-2
- **Preconditions:** 1. Bruno Costa (E02) is the manager of Engineering; Alice Zhang (E01) is its head.
- **Main flow:**
  1. On 2027-02-08 Bruno Costa submits annual leave from 2027-03-01 to 2027-03-03 (R007), 3 days → `pending`, assigned to Alice Zhang, not to himself.
  2. On 2027-02-09 Bruno Costa tries to approve it → refused with `self_approval`; the request is unchanged.
  3. On 2027-02-10 Alice Zhang approves → `approved`; 3 days are deducted.
- **Alternate and failure flows:**
  - A1. A department head tries to approve her own request (R015) → refused; the HR approver approves.
  - A2. A person who is not the current approver tries to approve (R042, the department head while the step is with the manager) → refused with `not_current_approver`.
- **Postconditions (observable):** 1. The refused attempts are recorded. 2. In the whole sample year no request was decided by its requester.
- **Business rules exercised:** FR-LEAVE-042, FR-LEAVE-041, FR-FLOW-043
- **Verification:** SCN, SEC

### SCN-605 — An undecided request escalates after two business days
- **Goal:** When an approver does not decide in time, the request moves to the next approver by itself.
- **Personas:** PER-BusinessUser, PER-Approver
- **Systems:** DVM, NOD
- **Phase:** PH-2
- **Preconditions:** 1. Chen Wei (E03) has 13 days of annual leave. 2. His manager Bruno Costa does not act.
- **Main flow:**
  1. On Thursday 2027-03-04 Chen Wei submits annual leave from 2027-03-15 to 2027-03-19 (R008), 5 days → `pending` with Bruno Costa; the step is due at the end of Monday 2027-03-08 (the weekend is not counted).
  2. At the start of Tuesday 2027-03-09 the step escalates → the request is assigned to the department head Alice Zhang; the escalation is recorded.
  3. On 2027-03-10 Alice Zhang approves → her one decision completes the manager's step and her own; the request is `approved`; 5 days are deducted.
- **Alternate and failure flows:**
  - A1. The second step escalates (R020: the manager approves, the department head does not act) → on 2027-06-29 the request moves to the HR approver, who approves.
  - A2. Two escalations in a row (R030) → manager to department head on 2027-08-25, department head to HR approver on 2027-08-28; the HR approver approves once.
  - A3. Nobody to escalate to (R018, the HR approver's own request with his department head) → the request stays with the department head, who decides late.
  - A4. The escalated approver rejects (R043) → `rejected`; nothing is deducted.
- **Postconditions (observable):** 1. Each escalation shows its date and both persons. 2. A decision made on the due day is in time (R007).
- **Business rules exercised:** FR-LEAVE-044, FR-LEAVE-013, FR-LEAVE-043, FR-FLOW-081, FR-FLOW-082, FR-LOC-041
- **Verification:** SCN

### SCN-606 — An approved request is cancelled and the days return
- **Goal:** An employee cancels approved leave before it starts and gets the days back.
- **Personas:** PER-BusinessUser
- **Systems:** DVM, NOD
- **Phase:** PH-2
- **Preconditions:** 1. Grace Kim (E07) has 14 days of annual leave after R002.
- **Main flow:**
  1. On 2027-04-01 Grace Kim submits annual leave from 2027-04-26 to 2027-04-30 (R012), 5 days; her manager approves on 2027-04-02 and the department head on 2027-04-05 → `approved`; the balance is 9.
  2. On 2027-04-12 Grace Kim cancels the request → `cancelled`; a reversal of +5 days referring to R012 is posted; the balance is 14 again.
- **Alternate and failure flows:**
  - A1. Cancelled before any decision (R013) → `cancelled`; no ledger entry.
  - A2. Cancelled on the first day of the leave (R034, on 2027-10-18) → refused with `leave_started`; the request stays `approved`.
  - A3. A manager cancels his own approved request (R039) → the reversal is posted in the same way.
- **Postconditions (observable):** 1. The deduction and the reversal both remain in the ledger and sum to zero. 2. The month-end balances of April equal the expected results.
- **Business rules exercised:** FR-LEAVE-034, FR-LEAVE-021, FR-LEDG-021
- **Verification:** SCN

### SCN-607 — Annual grant and year-end carry-over
- **Goal:** The entitlement arrives on 1 January, and at the end of the year unused leave carries over only up to the limit.
- **Personas:** PER-BusinessUser, PER-TenantAdministrator
- **Systems:** DVM, NOD
- **Phase:** PH-2
- **Preconditions:** 1. The opening balances of 2027-01-01 are loaded (the carry-over of 2026: for example 5 days for Alice Zhang, 0 for Chen Wei).
- **Main flow:**
  1. On 2027-01-01 the annual grant is posted → every employee receives 15 days of annual leave and 10 days of sick leave; Alice Zhang has 20 and 10.
  2. The requests of the year are processed (SCN-601 … SCN-606).
  3. At the end of 2027-12-31 the year is closed → annual balances above 5 days lapse: Alice Zhang 15 → 5 carried over (10 lapse), Liam Novak 6 → 5 (1 lapses), Chen Wei 3 → 3, Keiko Tanaka 0 → 0; every sick balance lapses in full.
- **Alternate and failure flows:**
  - A1. A request is still pending at the year end (R045) → rejected with `year_end` before the lapse is posted.
  - A2. The grant or the close runs twice for the same year → the second run posts nothing.
- **Postconditions (observable):** 1. All 24 balances at each of the 12 month ends, the days lapsed and the days carried over equal `expected-balances.csv` (0 differences, MET-BIZ-006). 2. For every balance: carry-in + grant − deductions + reversals = lapsed + carried over.
- **Business rules exercised:** FR-LEAVE-022, FR-LEAVE-023, FR-LEAVE-012, FR-LEAVE-021, FR-LEDG-061, FR-EVT-041
- **Verification:** SCN

### SCN-608 — The package is upgraded and old requests stay readable
- **Goal:** A new version of the leave package adds a field to the request; requests written before are read in the new shape without being rewritten.
- **Personas:** PER-TenantAdministrator, PER-IsvDeveloper
- **Systems:** FRG, NOD, DVM
- **Phase:** PH-2
- **Preconditions:** 1. Version 1.0 of the `leave` Buk is installed; the 20 requests R001 … R020 were written under it. 2. Version 1.1, which adds `reason_code` with the default `none`, is packed, signed and verified by Forge.
- **Main flow:**
  1. On 2027-07-01 the administrator upgrades the Buk to version 1.1 → the upgrade plan shows one added field and its lens; the upgrade is applied.
  2. A request written before the upgrade is read (R012) → it shows `reason_code` `none`; its other fields, its state `cancelled` and its two ledger entries are unchanged.
  3. On 2027-07-06 Hugo Martin submits a request with `reason_code` `vacation` (R021) → stored with it.
  4. On 2027-09-13 Keiko Tanaka submits a request without a reason (R031) → it reads `none`.
- **Alternate and failure flows:**
  - A1. A request is pending at the upgrade (R020, written under 1.0 and escalated to the HR approver on 2027-06-29) → it keeps its approver and its due date and is approved on 2027-07-01 under version 1.1.
  - A2. A value outside the list is given as `reason_code` → the submission is refused.
- **Postconditions (observable):** 1. The stored content of R001 … R020 is byte-identical before and after the upgrade. 2. All balances are equal before and after the upgrade. 3. The request pending at the upgrade keeps its approver and its due date.
- **Business rules exercised:** FR-LEAVE-051, FR-LEAVE-052, FR-MODEL-082, FR-MODEL-083, FR-PKG-041, FR-PKG-061
- **Verification:** SCN

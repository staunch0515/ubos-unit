---
id: UBS-REQ-05-20
title: Functional Requirements — LEAVE (Leave-Request System)
status: draft
phase: PH-2
depends_on: [UBS-REQ-05, UBS-REQ-05-07]
---

# Functional Requirements — LEAVE

The requirements of the small leave-request system that validates the kernel in PH-2
(DEC-108, DEC-110). They are **business requirements of an application**, delivered by the
`leave` Buk, not abilities of the platform:

1. The statements are implementation-neutral. They describe what employees, approvers and
   the organisation observe. Only FR-LEAVE-051 names a platform mechanism, because the
   upgrade of the package is itself under test.
2. **Systems** names the systems that run the behaviour. No system chapter gains a design
   item for these requirements: the kernel holds no leave-specific code (MET-BIZ-005).
3. **Relies on** names the platform requirements the behaviour is built from (informative).
4. A **refusal** is an explained error that changes nothing. The reason names in this file
   (for example `insufficient_balance`) are business names; an implementation maps each to
   one error code and keeps the name in the explanation.
5. All dates are calendar days in UTC (DEC-109). Durations and balances are whole days.
6. The policy values are data of the organisation, not constants of the system: the
   entitlement and the carry-over limit of a leave type, the two-level threshold (3 days),
   the escalation delay (2 business days), the weekend days and the holidays.

The sample organisation and its expected results are in `buks/leave/sample/` (see its
`README.md`). The scenarios are SCN-601 … SCN-608 (UBS-REQ-04-07). VER-SCN-2300 verifies
every requirement of this file.

## CAP-LEAVE-01 — Organisation and leave calendar

### FR-LEAVE-011 — Employees, departments and the HR approver
- **Statement:** The system MUST keep employees and departments. An employee has a name and belongs to one department. A department names one **department head** and one **manager**, both employees of it. The manager of an employee is: nobody for the department head, the department head for the department's manager, and the department's manager for everyone else. The organisation names exactly one **HR approver**, an employee who is not a department head.
- **Rationale:** Approvers are derived from the organisation, never chosen by the requester.
- **Priority:** Must · **Phase:** PH-2 · **Systems:** DVM
- **Personas:** PER-TenantAdministrator
- **Acceptance:**
  1. Given the sample organisation, when it is loaded, then it holds 3 departments and 12 employees, and the manager of every employee equals the rule above.
  2. Given an organisation, when a department head is named as the HR approver, then the change is refused with `hr_approver_is_head`.
- **Verification:** SCN
- **Origin:** NEW
- **Relies on:** FR-MODEL-011, FR-RULE-011

### FR-LEAVE-012 — Leave types and entitlements
- **Statement:** The system MUST keep leave types. A leave type has a name, an **annual entitlement** in days and a **carry-over limit** in days. The initial leave types are annual leave (15 days a year, at most 5 days carried over) and sick leave (10 days a year, nothing carried over).
- **Rationale:** The entitlements are policy values that an organisation changes without a new version of the system.
- **Priority:** Must · **Phase:** PH-2 · **Systems:** DVM
- **Personas:** PER-TenantAdministrator
- **Acceptance:**
  1. Given the sample organisation, when the leave types are read, then annual leave shows 15 and 5 and sick leave shows 10 and 0.
- **Verification:** SCN
- **Origin:** NEW
- **Relies on:** FR-MODEL-011

### FR-LEAVE-013 — Business days
- **Statement:** A **business day** MUST be a day from Monday to Friday that is not in the organisation's holiday table. The holiday table lists dates per year. Days are calendar days in UTC.
- **Rationale:** Leave is counted, and approvers are given time, in working days only.
- **Priority:** Must · **Phase:** PH-2 · **Systems:** DVM
- **Personas:** PER-BusinessUser, PER-Approver
- **Acceptance:**
  1. Given the holiday table of 2027 (8 holidays), when the business days from 2027-02-12 to 2027-02-16 are counted, then the result is 2 (a weekend and the holiday of 2027-02-15 are skipped).
  2. Given the same table, when the business days from 2027-11-22 to 2027-11-30 are counted, then the result is 5.
- **Verification:** SCN
- **Origin:** NEW
- **Relies on:** FR-LOC-041

## CAP-LEAVE-02 — Leave balances

### FR-LEAVE-021 — Balance ledger in days
- **Statement:** The leave balance of an employee for a leave type MUST be the sum of the entries of a ledger in whole days. An entry has a date, a kind (`carry_in`, `grant`, `deduction`, `reversal`, `lapse`), a signed number of days and, for a deduction or a reversal, the request it belongs to. Entries MUST NOT be changed or deleted; a correction is a new entry. Every posting MUST balance: the opposite number of days is posted to an account of the leave type, so that the total over all accounts is zero. A balance MUST NOT become negative.
- **Rationale:** A balance that is a sum of immutable entries can be explained and reproduced at any date.
- **Priority:** Must · **Phase:** PH-2 · **Systems:** DVM
- **Personas:** PER-BusinessUser, PER-InternalAuditor
- **Acceptance:**
  1. Given the sample organisation at the end of 2027, when the entries of an employee and leave type are summed, then the sum equals the balance shown, for all 24 balances.
  2. Given any posting of the sample year, when its two sides are added, then the result is 0 days.
  3. Given a posted entry, when a change to its days is attempted, then it is refused.
- **Verification:** SCN
- **Origin:** NEW
- **Relies on:** FR-LEDG-011, FR-LEDG-012, FR-LEDG-051

### FR-LEAVE-022 — Annual grant
- **Statement:** On 1 January of each year the system MUST post to every employee, for every leave type, a `grant` entry of the annual entitlement of that leave type. The grant of a year MUST be posted exactly once.
- **Rationale:** The entitlement becomes available at the start of the leave year without manual work.
- **Priority:** Must · **Phase:** PH-2 · **Systems:** DVM
- **Personas:** PER-BusinessUser
- **Acceptance:**
  1. Given an employee who carries 5 days of annual leave into 2027, when 2027-01-01 has passed, then the annual balance is 20 and the sick balance is 10.
  2. Given the grant of 2027 was posted, when the grant job runs again for 2027, then no entry is added.
- **Verification:** SCN
- **Origin:** NEW
- **Relies on:** FR-EVT-041, FR-EVT-043, FR-LEDG-012

### FR-LEAVE-023 — Year-end close: carry-over and lapse
- **Statement:** At the end of 31 December the system MUST close the leave year in this order: (1) every request of the year that is still pending is rejected with the reason `year_end`; (2) for every employee and leave type, the part of the balance above the carry-over limit of the leave type is removed by a `lapse` entry dated 31 December. The remaining balance is the carry-over into the next year. The close of a year MUST be posted exactly once, before the grant of the next year.
- **Rationale:** Unused leave carries over only up to the limit of the policy.
- **Priority:** Must · **Phase:** PH-2 · **Systems:** DVM
- **Personas:** PER-BusinessUser, PER-TenantAdministrator
- **Acceptance:**
  1. Given annual balances of 15, 6, 3 and 0 days at the end of 2027, when the year is closed, then 10, 1, 0 and 0 days lapse and 5, 5, 3 and 0 days are carried over.
  2. Given a sick balance of 8 days, when the year is closed, then 8 days lapse and 0 are carried over.
  3. Given a request still pending on 2027-12-31, when the year is closed, then it is rejected with `year_end`, and nothing is deducted.
- **Verification:** SCN
- **Origin:** NEW
- **Relies on:** FR-EVT-041, FR-LEDG-061, FR-LEDG-012

## CAP-LEAVE-03 — Leave requests

### FR-LEAVE-031 — Leave request and its states
- **Statement:** A leave request MUST hold the employee, the leave type, the first and the last day of leave (both included), the number of days, the date of submission and a state. The states are `pending`, `approved`, `rejected` and `cancelled`; `pending` is the initial state, and `rejected` and `cancelled` are final. The state MUST change only by the actions of FR-LEAVE-034, -043 and -044 and by the year-end close. An employee submits requests for themselves only.
- **Rationale:** One record carries the request from submission to its end.
- **Priority:** Must · **Phase:** PH-2 · **Systems:** DVM
- **Personas:** PER-BusinessUser
- **Acceptance:**
  1. Given an accepted submission, when the request is read, then its state is `pending`, and its days equal the business days of its period.
  2. Given a rejected request, when an approval is attempted, then it is refused with `not_pending`.
  3. Given a request, when a direct change of its state or days is attempted, then it is refused.
- **Verification:** SCN
- **Origin:** NEW
- **Relies on:** FR-MODEL-011, FR-FLOW-011, FR-FLOW-012

### FR-LEAVE-032 — Period and day count
- **Statement:** A request covers whole days. Its number of days MUST be the number of business days (FR-LEAVE-013) from its first to its last day. A submission MUST be refused with `invalid_period` when the first day is after the last day, or when either day lies outside the calendar year of the submission date. It MUST be refused with `no_business_days` when the period holds no business day.
- **Rationale:** Weekends and holidays do not consume leave; the leave year is the year the balance belongs to.
- **Priority:** Must · **Phase:** PH-2 · **Systems:** DVM
- **Personas:** PER-BusinessUser
- **Acceptance:**
  1. Given a request from Friday 2027-07-02 to Friday 2027-07-09, when it is submitted, then its days are 5 (a weekend and the holiday of 2027-07-05).
  2. Given a request for Saturday 2027-10-02 and Sunday 2027-10-03, when it is submitted, then it is refused with `no_business_days`.
  3. Given a request from 2027-12-27 to 2028-01-04, when it is submitted on 2027-12-06, then it is refused with `invalid_period`.
- **Verification:** SCN
- **Origin:** NEW
- **Relies on:** FR-LOC-041, FR-RULE-011

### FR-LEAVE-033 — Sufficient balance at submission
- **Statement:** A submission MUST be refused with `insufficient_balance` when its days exceed the **available balance** of the employee for the leave type. The available balance is the balance minus the days of the employee's pending requests of the same leave type. The refusal states the days requested and the available balance. A refused submission stores no request.
- **Rationale:** Nobody is granted leave they do not have, and two pending requests cannot together overdraw the balance.
- **Priority:** Must · **Phase:** PH-2 · **Systems:** DVM
- **Personas:** PER-BusinessUser
- **Acceptance:**
  1. Given an annual balance of 17 days, when a request of 19 days is submitted, then it is refused with `insufficient_balance`, and a request of 14 days is accepted.
  2. Given an annual balance of 3 days, when a request of 3 days is submitted, then it is accepted.
  3. Given an annual balance of 10 days and a pending request of 5 days, when a request of 8 days is submitted, then it is refused with `insufficient_balance`.
- **Verification:** SCN
- **Origin:** NEW
- **Relies on:** FR-RULE-011, FR-LEDG-031

### FR-LEAVE-034 — Cancellation and reversal
- **Statement:** Only the requesting employee can cancel a request; another person's attempt MUST be refused with `not_requester`. A pending request is cancelled without any ledger entry. An approved request whose first day is after the date of cancellation is cancelled, and the system MUST post, in the same step, a `reversal` entry that returns all its days and refers to the request. An approved request whose first day is on or before the date of cancellation MUST be refused with `leave_started`. A rejected or cancelled request MUST be refused with `not_cancellable`.
- **Rationale:** Plans change; the balance must return exactly, and leave already begun is not undone.
- **Priority:** Must · **Phase:** PH-2 · **Systems:** DVM
- **Personas:** PER-BusinessUser
- **Acceptance:**
  1. Given an approved request of 5 days that starts on 2027-04-26, when the employee cancels it on 2027-04-12, then its state is `cancelled`, a reversal of +5 days is posted, and the balance equals the balance before the approval.
  2. Given a pending request, when the employee cancels it, then its state is `cancelled`, and the ledger is unchanged.
  3. Given an approved request that starts on 2027-10-18, when the employee cancels it on 2027-10-18, then it is refused with `leave_started`, and the request stays `approved`.
- **Verification:** SCN
- **Origin:** NEW
- **Relies on:** FR-LEDG-021, FR-TXN-011, FR-FLOW-021

## CAP-LEAVE-04 — Approval

### FR-LEAVE-041 — Approval steps
- **Statement:** The approvers of a request MUST be derived from the organisation by one table. The **approver ladder** of a requester is the manager, the department head and the HR approver, in this order, without the requester and without repetition. A request needs the first person of the ladder. A request of more than 3 days needs the department head as well, after the first person, when the department head is on the ladder and is not its first person. Steps are taken in order: the second step is assigned when the first is approved.
- **Rationale:** Short leave is decided by the manager; longer leave also needs the department head.
- **Priority:** Must · **Phase:** PH-2 · **Systems:** DVM
- **Personas:** PER-BusinessUser, PER-Approver
- **Acceptance:**
  1. Given a staff member, when a request of 3 days is submitted, then the manager alone is needed; when it has 4 days, then the manager and afterwards the department head are needed.
  2. Given a department's manager, when a request of 5 days is submitted, then the department head alone is needed.
  3. Given a department head, when a request of any length is submitted, then the HR approver alone is needed.
  4. Given the HR approver, when a request is submitted, then the head of the HR approver's department alone is needed.
- **Verification:** SCN
- **Origin:** NEW
- **Relies on:** FR-RULE-041, FR-FLOW-041

### FR-LEAVE-042 — No self-approval
- **Statement:** Nobody decides their own request. The requester MUST NOT be assigned to any step or escalation of their own request, and an approval or rejection attempted by the requester MUST be refused with `self_approval`. A decision attempted by a person who is not the current approver MUST be refused with `not_current_approver`. The request is unchanged by a refused attempt.
- **Rationale:** Segregation of duties.
- **Priority:** Must · **Phase:** PH-2 · **Systems:** DVM
- **Personas:** PER-Approver, PER-InternalAuditor
- **Acceptance:**
  1. Given a manager's own pending request, when the manager approves it, then the attempt is refused with `self_approval`, and the request stays pending with the department head.
  2. Given a request pending with the manager, when the department head approves it, then the attempt is refused with `not_current_approver`.
  3. Given every request of the sample year, when the deciders are compared with the requesters, then no request was decided by its requester.
- **Verification:** SCN, SEC
- **Origin:** NEW
- **Relies on:** FR-FLOW-043

### FR-LEAVE-043 — Decisions and deduction on approval
- **Statement:** The current approver approves or rejects. A rejection at any step MUST make the request `rejected` with no ledger entry. An approval MUST complete the approver's own step and every earlier step; an approver decides a request once. When the last step is approved, the request becomes `approved`, and the system MUST post, in the same step, a `deduction` entry of the request's days dated on the day of the approval. Each decision MUST record who decided and when.
- **Rationale:** The balance changes exactly when the leave is granted, and never without it.
- **Priority:** Must · **Phase:** PH-2 · **Systems:** DVM
- **Personas:** PER-Approver, PER-BusinessUser
- **Acceptance:**
  1. Given a request of 5 days pending with the manager, when the manager approves, then the request stays pending with the department head, and the balance is unchanged; when the department head approves, then the request is `approved`, and the balance is 5 days lower.
  2. Given a request approved by the manager, when the department head rejects it, then the request is `rejected`, and the balance is unchanged.
  3. Given an approval and its deduction, when the deduction cannot be posted, then the request stays pending.
- **Verification:** SCN
- **Origin:** NEW
- **Relies on:** FR-FLOW-042, FR-FLOW-044, FR-TXN-011, FR-LEDG-012

### FR-LEAVE-044 — Escalation after two business days
- **Statement:** A step is **due** at the end of the second business day after the day it was assigned. A step not decided when it is due MUST be reassigned, at the start of the next calendar day, to the next person of the requester's approver ladder (FR-LEAVE-041): from the manager to the department head, from the department head to the HR approver. The reassigned step is due two business days after the day of the reassignment and escalates again in the same way. When the ladder has no next person, the step stays with its approver. After an escalation the earlier approver is no longer the current approver. Each escalation MUST be recorded with its date and both persons.
- **Rationale:** A request does not wait for an absent approver.
- **Priority:** Must · **Phase:** PH-2 · **Systems:** DVM
- **Personas:** PER-BusinessUser, PER-Approver
- **Acceptance:**
  1. Given a request submitted on Thursday 2027-03-04 and not decided, when Tuesday 2027-03-09 begins, then it is assigned to the department head (due at the end of Monday 2027-03-08).
  2. Given a request of 5 days escalated from the manager to the department head, when the department head approves, then the request is `approved` by one decision.
  3. Given a request submitted on Friday 2027-08-20 and never decided by the manager or the department head, when Saturday 2027-08-28 begins, then it is assigned to the HR approver.
  4. Given the HR approver's own request pending with the department head, when it is overdue, then it stays with the department head.
- **Verification:** SCN
- **Origin:** NEW
- **Relies on:** FR-FLOW-081, FR-FLOW-082, FR-LOC-041

## CAP-LEAVE-05 — Evolution and history

### FR-LEAVE-051 — Upgrade that adds a field
- **Statement:** Version 1.1 of the `leave` Buk MUST add the field `reason_code` to the leave request, with the values `none`, `vacation`, `family`, `medical` and `other` and the default `none`. The upgrade MUST NOT rewrite stored requests: a request written under version 1.0 is read under version 1.1 through a lens with `reason_code` equal to `none`, and every other field unchanged. Balances, pending steps and their due dates MUST be the same after the upgrade as before it.
- **Rationale:** A business package evolves while its data stays readable; this is the upgrade the phase validates.
- **Priority:** Must · **Phase:** PH-2 · **Systems:** DVM, NOD, FRG
- **Personas:** PER-TenantAdministrator, PER-IsvDeveloper
- **Acceptance:**
  1. Given the 20 requests written before the upgrade of 2027-07-01, when each is read after the upgrade, then `reason_code` is `none`, and its other fields equal the values read before the upgrade.
  2. Given the upgraded system, when a request is submitted with `reason_code` `vacation`, then it is stored with it; when it is submitted without one, then it reads `none`.
  3. Given the ledger before and after the upgrade, when the balances are compared, then all 24 are equal.
- **Verification:** SCN
- **Origin:** NEW
- **Relies on:** FR-MODEL-082, FR-MODEL-083, FR-PKG-031, FR-PKG-041, FR-PKG-061

### FR-LEAVE-052 — History of a request
- **Statement:** For every request the system MUST show its history in order: the submission, each assignment of a step, each escalation, each decision with the person and the date, the cancellation, and the ledger entries that refer to it.
- **Rationale:** An employee and an auditor can see why a balance changed and who decided.
- **Priority:** Should · **Phase:** PH-2 · **Systems:** DVM
- **Personas:** PER-BusinessUser, PER-InternalAuditor
- **Acceptance:**
  1. Given the request that escalated twice in the sample year, when its history is read, then it shows the submission, two escalations with their dates, the approval by the HR approver and one deduction of 5 days.
- **Verification:** SCN
- **Origin:** NEW
- **Relies on:** FR-VER-011, FR-FLOW-044

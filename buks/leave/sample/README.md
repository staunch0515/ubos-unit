# Leave sample organisation and expected results

The sample organisation of the leave-request system and the results every implementation
must reproduce. The business rules are the leave requirements FR-LEAVE-011 … FR-LEAVE-052
(`docs/50-system/10-requirements/05-functional/20-leave.md`); the scenarios are SCN-601 …
SCN-608 (`docs/50-system/10-requirements/04-scenarios/07-leave.md`); the decision is DEC-110.

## Source data (written by hand)

| File | Content |
|---|---|
| `organisation.json` | Harbor Lane Studio: 3 departments (Engineering, Sales, People), 12 employees — per department a head, a manager and two staff — the HR approver (E10, the manager of People), the two leave types with entitlement and carry-over cap, the policy values (two levels above 3 days, escalation after 2 business days) and the opening balances of 1 January 2027, which are the carry-over of 2026 |
| `calendar-2027.json` | business days: Monday to Friday except the 8 holidays of 2027; time zone UTC (DEC-109) |
| `requests-2027.json` | the 45 requests of 2027 with the actions taken on them (approve, reject, cancel), the scenario each one belongs to and the outcome its author expects; the package version in force (1.0, and 1.1 from 1 July 2027, which adds `reason_code`) |

## Generated files (never edit by hand)

| File | Content |
|---|---|
| `expected-balances.csv` | per employee and leave type: carry-in, grant, days deducted and reversed, the balance at each month end of 2027 (the December column is the balance before the year-end close), the days lapsed at the year end and the days carried over to 2028 |
| `expected-requests.csv` | per request: business days, the package version it was written in, `reason_code` as read in version 1.1, status (`approved`, `rejected`, `refused`, `cancelled`), the refusal reason, the required approval steps, who decided and when, escalations (`date from>to`), refused actions (`date actor action reason`), days deducted and reversed |
| `expected-ledger.csv` | every balance entry in posting order (`carry_in`, `grant`, `deduction`, `reversal`, `lapse`) with the balance after it; the employee side of each posting |

`python3 buks/leave/sample/tools/expected.py` writes them; `--check` fails when one is stale.
`bash docs/tools/regen_all.sh` runs the check. The script uses the Python standard library
only and shares no code with any implementation. It also fails when an outcome differs from
the `expect` value written in `requests-2027.json`, or when a balance does not tie out
(carry-in + grant − deducted + reversed = lapsed + carried over).

## Order of events

Every event has a date (UTC), not a time. Within one day the order is:

1. on 1 January, the annual grant;
2. escalations that fall due (a step assigned on day A is due at the end of the second
   business day after A and escalates at the start of the next calendar day);
3. submissions, in the order of the request numbers;
4. actions, in the order of the request numbers, then in the order written.

After 31 December the year-end close rejects the requests still pending, posts the lapse
and leaves the carry-over. The grant of 1 January 2028 is outside the sample.

A refused submission stores no request; its number only identifies the row of the sample.

## Edge cases the data exercises

| Case | Requests |
|---|---|
| a request spanning a weekend and a holiday | R006, R016, R020, R029, R038, R041 |
| the 3-day boundary of the two-level approval | R026 (3 days, one level), R027 (4 days, two levels) |
| a manager's own request; a department head's own request | R007, R010, R039, R041; R011, R015, R017 |
| a refused self-approval; a decision by somebody who is not the current approver | R007, R015; R042 |
| an escalation that crosses a weekend; at the second level; twice; with nobody to escalate to | R008; R020; R030; R018 |
| an insufficient balance; exactly sufficient; days reserved by a pending request | R003, R025, R033; R031; R037 |
| a cancellation after approval with reversal; before a decision; refused on the first day of leave | R012, R039; R013; R034 |
| no business day; a period outside the leave year; pending at the year end | R035; R044; R045 |
| carry-over capped at 5; below the cap; nothing left | E01 (15 → 5), E12 (6 → 5); E03 (3 → 3); E11 (0) |
| requests written before the upgrade and read after it | R001 … R020 (`reason_code` reads `none`) |

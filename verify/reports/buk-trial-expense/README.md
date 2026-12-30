# AI trial: the expense Buk from developer kit 0.2.0 alone (DEC-147 item 5)

A fresh AI session that had never used UBOS got only the Linux developer kit 0.2.0 (unpacked; no repository, no internet for UBOS) and the requirement text (in `TRIAL-LOG.md` §1). It followed the kit's working agreement and wrote the questions it would ask, with the answers it assumed, because no one could answer them.

- **Time:** 23 min 29 s from the first reading to the browser walk-through. The check/test cycle ran 32 times: 13 iterations and 19 diagnostic runs for one access problem. `forge check` gave 0 findings every time; all defects were found by tests or the browser.
- **Result:** the `expense` Buk passes `forge check` (0 findings) and `forge test` (9 of 9). Every rule has a test, the access rules included, and `expense/REQUIREMENTS.md` maps each rule to its tests. The Buk was packed, signed and verified with the demo keys, installed on the kit's development server and walked in headless Chromium, recorded in 27 screenshots in `shots/` (`walk.js`, `walk.out`):
  - submission;
  - two-level approval;
  - payment and the lock after payment;
  - the duplicate invoice refused;
  - the monthly summary.
- **Not done:** the month-end summary is a query, not generated automatically; managers are taken from the claim, so a change of manager does not move old claims; PostgreSQL and concurrency were not run.
- **Gaps found**, ranked by time lost (`TRIAL-LOG.md` §5):
  1. Port permissions with a row condition. Policies must also admit `resource is UBOS::Branch`; the reference did not say so; `authorize` and `execute` disagree.
  2. The web client shows a server refusal for about 0.2 s.
  3. The generated UI is not documented.
  4. The inbox lists approvals by the `approve` policy, not by the governance sheet.
  5. Inbox cards show only the step object's fields.
  6. No recipe for departments and managers.
  7. `sum` of an empty list is null.

The password in the log is the kit's development preset password, not a secret.

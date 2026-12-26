# Rehearsal of the people's checklists of PH-3 step 8c — not acceptance evidence

On 2026-12-26 the checklists `verify/acceptance/ph3/checklists/*-zh.md` were followed
step by step in a browser against local instances (PH-3 step 8a follow-up, DEC-131,
DEC-132), to find every step that is wrong, ambiguous or names something the Web client
does not show, before people follow them in January 2027. **Nothing here is evidence for
EXIT-3-18, EXIT-3-21 or EXIT-3-22**: no real host, no real people, a debug build.

## How it was run

| | Instance P — "production" | Instance C — clocked | Instance D — acceptance instance |
|---|---|---|---|
| What | the simulated host of `dry_run.py` (`--hold`): the node in the `production` preset behind TLS 1.3, its own PostgreSQL 16 cluster, the stand-in for `systemctl` | `ubos-server --preset dev --access policy` on a database of the same cluster, test clock | `run_demo.py browser-start` (the kit's own instance for SCN-607) |
| Clock | real time: Saturday 2026-12-26 | set to D1 = 2027-01-04 01:00 UTC, moved to D2, D3 and D4 = 2027-01-07 00:10 UTC | 2027-01-01, moved with `run_demo.py clock 2027-12-31T23:55:00.000000Z` |
| Set-up | `admin_setup.py people`, `install` (1.1), `organisation`, `hr-opening`; `leave_1x.py` for P1 and P2; `run_host.py drill`; `admin_setup.py service-principal`, `upgrade` (12 of 12); `run_host.py security --request a1-2` (20 of 20, MET-SEC-021 = 0); `run_host.py upgrade`; `admin_setup.py status` | the same commands (`organisation --year 2027`), without `drill` and `security` | the kit |
| Dates of the requests | in the leave year 2026: October and November 2026, Q8 on 28–29 December 2026 (a withdrawal needs a leave that has not begun) | the table of `kit.py dates 2027-01-04` | — |
| Used for | checklists 01 (sections 2–4, 7.1), 02, 03, 04 (all but the days D3 and D4), 05 section 1.2 | 01 note of 2.5; 02 section 1 with P2 pending, 2.6, section 5; 03 sections 1, 2.3, 5; 04 section 4; 05 section 1.3; the probes of D-1 and D-2 | 01 section 6.2–6.6; 05 section 2 |

The browser was Chromium driven by Playwright (headless, viewport 1100 × 720,
`deviceScaleFactor` 1, locale `en-US`), one browser context per role — employee `yuangong`
(A1), manager `jingli` (A2), department head `fuzeren` (A3), HR `renshi` (A4) — each signed
in with the initial password of `credentials.txt`; the certificate of the test authority
was accepted by the context. The binary was `target/debug/ubos-server` of commit `4c3c6b8`
with `clients/web/dist` and `buks/leave/dist` of the same sources.

**The two real business days of SCN-605 were simulated**: on instance C the test clock
was moved from D1 to D3 and then past 00:00 UTC of D4; the nine timers that were due
fired and the request went to the department head. On the production deployment the same
timer fires by real time, which a container cannot wait for.

The figures of the overview (section 5) were met at every step on both instances: A1
annual 15 → 13 → 12 → 10 → 10 → 6 → 4 → 6 → **5**, A2 **12**, A3 and A4 15, sick leave 10
for everybody; SCN-607 on instance D: 24 grants, a second grant 0, 24 lapse entries, a
second close 0, every annual balance 5 and every sick balance 0 after the close;
`run_demo.py browser-stop` 5 of 5.

## Result by step

Result: **ok** — the step is right as written; **wording fixed** — the step was right in
substance and its text was made exact or unambiguous; **step fixed** — the step as written
could not be followed or led to a wrong state, and was rewritten; **defect** — see the
defects below. Screenshots are the files `<name>.png` of this directory (P, C, D: the
instance).

### 01 — administrator

| Step | On | Result | Screenshot | Note |
|---|---|---|---|---|
| 0 (state directory, people file, `kit.py dates`) | — | ok | — | the date table of 2027-01-04 has no warning |
| 1.1–1.6 (host, timed installation, monitoring, TLS scan) | — | not rehearsed | — | needs the real host; `check_host.py` and `verify-install` (15 of 15) ran on the simulated host when instance P was made, as in the dry run of 8a |
| 2.1–2.5 | P, C | wording fixed | `01-2.5-under-1.1` (C) | every quoted line is printed as written; the note said the navigation of a person is empty under 1.1 — it shows **Inbox** with "Nothing waits for you." |
| 3.1–3.5 | P, C | ok | — | `STORED: request a1-1 … 2 days, pending with …, due on …`; `DONE: approve of a1-1 by …`; drill 7 of 7 |
| 4.1, 4.2 | P, C | ok | — | the three quoted lines and `PASS` |
| 4.2a | P | wording fixed, **K-1** | `01-4.2a-inbox-after-security` (P) | 20 of 20; the four quoted lines are in the report. After the run the manager's Inbox holds P2 three times — a note was added |
| 4.4 | P | ok | — | `same_build`, 7 of 7 |
| 4.5 | P, C | step fixed | — | `pending_changes` is not 0 while P2 waits: 1 (C), 3 after 4.2a (P) |
| 5 | — | ok | — | covered by the checklists 02–05 |
| 6.1 (`demo`) | — | not rehearsed | — | no step of a person; ran in the dry run of 8a (97 of 97) |
| 6.2–6.6 | D | wording fixed | — | `browser-start` refused archives older than the checkout until `touch buks/leave/dist/*` (a hint was added); the instance, its database and its role were gone after `browser-stop` |
| 7.1 | P | wording fixed | — | `kit.py check` prints "not a report of the kit (an evidence file named by one)" for the evidence files the glob also matches |

### 02 — employee (A1)

| Step | On | Result | Screenshot | Note |
|---|---|---|---|---|
| head notes | P, C | step fixed | `02-2.1-form` (P) | dates are not typed as `2027-02-01`: the fields are the date inputs of the browser; the button that sends a form carries the name of the action (**Request**, **Balance**), there is no "submit"; requests are named `a1-n` |
| 0.1, 0.2 | P, C | ok | — | at the terminal |
| 1.1 | C | ok | `02-1.1` | the six entries of the navigation |
| 1.2 | C | wording fixed | `02-1.2` | the names `a1-1`, `a1-2` added |
| 1.3 | C | wording fixed | `02-1.3` | two fields are labelled REASON (D-4); the second holds Vacation |
| 1.4 | C | wording fixed | `02-1.4` | pending with the manager, due on 2027-01-06 as printed under 1.1 |
| 1.5 | C | ok | `02-1.5` | balance 13, reserved 1 |
| 1.6 | C | ok | `02-1.6` | approved, balance 12 |
| 2.1 | P | wording fixed | `02-2.1-form`, `02-2.1-done` | Reason is a list; "Done." and **Open the result** |
| 2.2 | P | wording fixed | `02-2.2`, `02-2.2-balance` | `a1-3`, pending, 2 days; balance 12, reserved 2 |
| 2.3 | P | wording fixed, **D-2** | `02-2.3` | the heading carries a count; the item is "Grant: Leave approval step …" with REQUEST `a1-3` and a **Withdraw** button that must not be used |
| 2.4 | P | wording fixed | `02-2.4-history` | "Changed by <employee> · Pending → Approved", then "Approved by <manager>"; times in UTC |
| 2.5 | P | ok | `02-2.5` | balance 10 |
| 2.6 | C | wording fixed | `02-2.6` | rejected by the manager's **Decline**; balance 10, reserved 0 |
| 3.1 | P | wording fixed | `02-3.1` | the form stays; the message is shown under First day and Last day, "(available: 10, requested: 11)" |
| 3.2 | P | ok | `02-3.2` | no request more, balance 10 |
| 3.3 | P | ok | `02-3.3` | `no_business_days: the period holds no business day` |
| 3.4 | P | wording fixed | `02-3.4` | `invalid_period: …`; an example period added |
| 4.1, 4.2 | P | wording fixed | `02-4.2` | `a1-5`, 4 days, open steps `0, 1` |
| 4.3 | P | wording fixed | `02-4.3` | still pending, with the head, level 1; balance 10, reserved 4 |
| 4.4 | P | step fixed | `02-4.4-history` | the history lists the newest record first: the head's approval above the manager's |
| 4.5 | P | ok | `02-4.5` | balance 6 |
| 5.1 | C | wording fixed | `02-5.1` | `a1-6`, due on 2027-01-06 (D3); balance 6, reserved 1 |
| 5.2 | C (clock) | step fixed | `02-5.2`, `02-5.2-history` | after 00:00 UTC of D4: with the head, level 1, due on 2027-01-11. The history record says "Changed by <employee>" (the workflow runs as the requester) and shows the change in its table of fields; it holds no line "manager → head" of its own |
| 5.3 | C | ok | `02-5.3` | approved, balance 5 |
| 6.1, 6.2 | P | wording fixed | `02-6.2` | `a1-7`; balance 4 with 1 reserved by Q7 |
| 6.3 | P | step fixed | `02-6.3-form`, `02-6.3` | **Withdraw** opens a page "Nothing needs to be filled in." whose **Withdraw** button must be pressed; then "RESULT: Cancelled"; both actions are disabled afterwards |
| 6.4, 6.5 | P | ok | `02-6.4`, `02-6.5` | annual 6, sick 10 |

### 03 — manager (A2)

| Step | On | Result | Screenshot | Note |
|---|---|---|---|---|
| head notes | P, C | step fixed | `03-2.1` (P) | an Inbox item does not name the request by its code or its days; it is recognised by REQUEST |
| 0.1, 0.2 | P, C | ok | — | at the terminal |
| 1.1 | C, P | wording fixed, **K-1** | `03-1.1` (C), `01-4.2a-inbox-after-security` (P) | (1) on C, where `security` did not run; (3) identical items on P after `security` |
| 1.2 | C, P | ok | `03-1.2` | "Approved."; all items of `a1-2` are gone |
| 1.3 | C | wording fixed | `03-1.3` | approved, second REASON Vacation |
| 2.1 | P | wording fixed | `03-2.1` | REQUEST `a1-3` |
| 2.2 | P | ok | `03-2.2-history` | "Approved by <manager>" |
| 2.3 | P, C | **step fixed, D-1** | `03-2.3-inbox`, `03-2.3-decline-form`, `03-2.3-declined`, `03-2.3-rejected` (C); `defect-1-…` | as written ("Reject in the Inbox") the request did **not** become Rejected (P). The step now opens the request from the item and uses **Decline** (C): "RESULT: Rejected" |
| 3.1, 3.2 | P | wording fixed | `03-3.1`, `03-3.2` | still pending, with the head, level 1 |
| 4.1, 4.2 | P | wording fixed | `03-4.2` | `a2-1`, pending with the head |
| 4.3 | P | wording fixed, **D-2** | `03-4.3` | the own item carries **Withdraw** and History, no Approve |
| 4.4 | P | wording fixed | `03-4.2` | Decline is disabled ("Not possible for you on this object") |
| 4.5 | P | ok | `03-4.5` | approved, balance 12 |
| 5.1 | C | wording fixed | `03-5.1` | Q7 in the Inbox, due on D3 |
| 5.2 | C (clock at D3) | ok | `03-5.2` | still there |
| 5.3 | C (clock at D4) | ok | `03-5.3` | gone from the manager's Inbox |
| 6.1 | P, C | **step fixed** | `03-6.1` | on D2 the Inbox holds two items, Q7 above Q8; "click Approve" would approve Q7 and break SCN-605. The step now names the item by REQUEST `a1-7` |
| 6.2 | P | ok | `03-6.2` | cancelled |

### 04 — department head (A3)

| Step | On | Result | Screenshot | Note |
|---|---|---|---|---|
| 1.1 | P | ok | `04-1.1` | nothing in the Inbox |
| 1.2 | P | wording fixed | `04-1.2` | the head can open Q5 (an approver of its ladder); Decline and Withdraw are disabled |
| 2.1 | P | wording fixed | `04-2.1` | REQUEST `a1-5`, level 1 |
| 2.2 | P | step fixed | `04-2.2-history` | newest first: the head's approval is above the manager's, not after it |
| 3.1, 3.2 | P | wording fixed | `04-3.1`, `04-3.2-history` | "Requested by <manager>"; "Approved by <head>" |
| 4.1 | C (D1, D3) | ok | `04-4.1` | no Q7 |
| 4.2 | C (clock at D4) | wording fixed | `04-4.2` | Q7 with ASSIGNED ON D4, level 1 |
| 4.3 | C | **step fixed** | `04-4.3-step-history`, `04-4.3-history` | the **History** of the Inbox item is the history of the approval step and shows only "Created by <employee>"; the change of approver is in the history of the request |
| 4.4 | C | wording fixed | `04-4.4` | approved |

### 05 — HR (A4)

| Step | On | Result | Screenshot | Note |
|---|---|---|---|---|
| 1.1 | P, C | wording fixed | — | the last line is `balances: {"A1 annual": 15, "A1 sick": 10, …}` |
| 1.2 | P | wording fixed | `05-1.2-navigation`, `05-1.2-employee`, `05-1.2-requests`, `05-1.2-leave-year` | nine entries of the navigation; Bind and Open balance on an employee; all requests of the department; the two leave years, **Close** and **Grant** enabled on the year of today |
| 1.3 | C | wording fixed | `05-1.3-A1-annual`, `05-1.3-A2-annual` | 5 / 12 / 15 / 15 and 10 four times, reserved 0 (on P, where Q7 cannot escalate: 6 with 1 reserved, as expected before D4) |
| 2.1 | D | not rehearsed | — | the SSH tunnel; the instance was opened on its loopback port |
| 2.2 | D | ok | `05-2.2` | `e10` signs in as Jonas Berg |
| 2.3 | D | **step fixed, D-3** | `05-2.3-alice`, `05-2.3-chen` | Alice Zhang 5; for Chen Wei the result shows "Done." and no figure, not 0 |
| 2.4 | D | step fixed | `05-2.4-year`, `05-2.4-granted` | Grant opens a page whose **Grant** button must be pressed; "RESULT: 24" |
| 2.5 | D | ok | `05-2.5-alice-annual`, `05-2.5-chen-annual` | 20 / 10 and 15 / 10 |
| 2.6 | D | wording fixed | `05-2.6-second-grant` | "RESULT: 0", Alice Zhang still 20 |
| 2.7 | D | ok | — | `run_demo.py clock …`: "the test clock is at 2027-12-31T23:55:00.000000Z; due work ran" |
| 2.8 | D | step fixed | `05-2.8-closed` | as 2.4: "RESULT: 24" |
| 2.9 | D | ok | `05-2.9-alice-annual`, `05-2.9-alice-sick` | annual 5 and sick 0 for the three employees |
| 2.10 | D | wording fixed | `05-2.10-year`, `05-2.10-second-close` | CLOSED ON Dec 31, 2027, STATE Closing; **Close** stays enabled, a second close gives "RESULT: 0" |
| 2.11 | D | ok | — | `browser-stop`: 5 of 5, `PASS` |

### 00 — overview, 06 — installation timing sheet, the record

| File | Result | Note |
|---|---|---|
| `00-overview-zh.md` | wording fixed | the date table gained the column of the names in the system (`a1-1` … `a1-7`, `a2-1`; a refused request takes no number); a new section 7 states how the Web client is used and what must not be pressed |
| `06-install-timing-zh.md` | not rehearsed | needs a host with systemd and a person who did not write the guide |
| `verify/acceptance/ph3/README.md` | wording fixed | the navigation under 1.1; the rules of the Web UI; a section on this rehearsal |
| `verify/reports/ph3-8/acceptance-record.md` | wording fixed | SCN-601 names Approve and Decline; two lines to tick for K-1 and for D-1, D-2 |

## Defects found (recorded, not fixed)

D-1, D-2 and K-1 were fixed afterwards (DEC-135): see "After DEC-135" below. The
descriptions here are those of the rehearsal and are kept as they were written. D-3 … D-6
are deferred to PH-4.

**D-1 — the Reject of an Inbox item leaves the leave request pending and out of every
Inbox** (Web UI with the `leave` Buk 2.0; severity: high for the acceptance, a person
would take this button for the rejection).
1. The employee submits a request (Employee → own name → Request → `annual`, one day).
2. The manager opens the Inbox, presses **Reject** on the item, types a reason and presses
   **Reject** again. The Inbox says "Rejected." and is empty.
3. The request still reads **Pending**, current approver the manager; its day stays
   reserved in the balance; its history holds only "Created by …"; nobody's Inbox shows
   it. The manager cannot approve it any more; **Decline** on the page of the request still
   rejects it. Otherwise it stays until the due day has passed and the escalation assigns
   it to the next approver (seen on instance C after the clock moved five days).
The button rejects the pending change of the approval step (the kernel's approval), which
the logic of the Buk does not follow with the port `reject` of the request.
Screenshots `defect-1-inbox-reject-reason`, `defect-1-request-still-pending`.

**D-2 — the Withdraw of the requester's own Inbox item does the same, with one click**
(same components). Under "Your requests that wait for a decision" the requester's item
has a **Withdraw** button; one press, without a confirmation, answers "Withdrawn.". The
request stays **Pending** with its day reserved, and the approver's Inbox no longer shows
it; it comes back only by the escalation. The withdrawal a person means is the **Withdraw**
of the request. Screenshots `defect-2-inbox-withdraw`, `defect-2-request-still-pending`.

**D-3 — Balance shows no figure for an employee without ledger entries** (Buk or Web UI;
minor). On the acceptance instance before the grant: Employee → Chen Wei → Balance →
`annual` → **Balance**. The page shows "Done." and no result, where it shows BALANCE 5 /
RESERVED 0 for Alice Zhang. Expected: 0 and 0. Screenshot `05-2.3-chen`.

**D-4 — two fields of a leave request carry the label "Reason"** (Buk 2.0, labels of
`reason` and `reason_code`; minor). The page of a request shows REASON "—" and next to it
REASON "Vacation". Any request, for instance screenshot `02-1.4`.

**D-5 — short identifiers that cannot be told apart** (Web UI; minor). A reference the
reader may not read is shown by the first eight characters of its identifier; the
employees of the sample all begin with `1eafe000`, so APPROVER LADDER reads
"1eafe000, 1eafe000, 1eafe000" and the list of requests shows `1eafe000` as the employee
for the manager and the head (`04-1.2`). The list of departments shows
`ubos://acme/Employee/a3` as head and manager. The list of the Reason field offers "—"
and "None" (two entries for no reason).

**D-6 — `ubos-server --help` prints nothing and does not end** (node; minor). Run on the
installed binary of the simulated host, the command wrote nothing in two minutes and had
to be killed; not looked into further.

**K-1 — `run_host.py security --request a1-2` leaves two pending changes on the approval
step of P2** (the kit, `sec_2950.py`; medium: it changes what the manager sees in the very
next step of the acceptance). As the administrator the procedure calls the port `grant`
of the step through UBTP and through the REST facade; the administrator took P2 over in
the upgrade and is its `asked_by`, so the guard admits the call and the kernel holds each
as a pending change for the manager. The report says, correctly, that no business record
was written, but afterwards `GET /api/v1/pending/acme/changes?state=pending` lists three
changes for the same step, `admin_setup.py status` prints `"pending_changes": 3`, and the
manager's Inbox shows "Waiting for your approval (3)" with three identical items.
Approving one applies it and the other two disappear. A fix in the kit: withdraw the
pending changes the run made (`POST …/changes/{id}/withdraw` as their requester) and check
that the number of pending changes is the same before and after. Screenshot
`01-4.2a-inbox-after-security`. Until then the checklists 01 (4.2a, 4.5) and 03 (1.1)
and the record say what to expect.

## After DEC-135 — the steps of D-1, D-2 and K-1 again

On 2026-12-26, after the fix, the steps the three defects touched were followed again in
the browser — **again a rehearsal, not acceptance evidence**. Instance P was made anew by
`dry_run.py --only security --hold` (the simulated host, `leave` 1.1 with P1 approved and
P2 pending, the upgrade to 2.0, then `run_host.py security --request a1-2`); the browser
is driven by `after-dec-135.mjs` of this directory (Chromium by Playwright, headless,
viewport 1100 × 720, `deviceScaleFactor` 1, one context per person, the certificate of
the test authority accepted), whose report is `after-dec-135.json`: **9 of 9 checks**.
The screenshots are the files `after-<name>.png`. The day of the two requests is Monday
2026-12-28, the one business day of the leave year 2026 that P1 and P2 leave free.

**What was changed.**

- *Cause of D-1 and D-2.* An approval of `leave` 2.0 is the kernel's: the approver
  approves the pending change of the port `grant` of the approval step, and the applied
  change moves the request on. A refusal has no such path: the rejection and the
  withdrawal of a pending change end the pending change and leave every object as it is
  (STD-TXN-060), and the kernel tells a package nothing of it. The Inbox offered exactly
  these two decisions of the pending change, so the request stayed pending with its step
  open and its days reserved, with no pending change left for anybody's Inbox.
- *Fix.* The port `grant` of the approval step declares which ports of which object
  refuse and take back its approval (`ui: {hidden: true, approval: {object: request,
  reject: decline, withdraw: withdraw}}`, an annotation of the port; BPA 1.0 keeps other
  members of `ui` as given). The Inbox route reports them with each item (IF-NOD-073
  `instead`: the port, its label and whether the caller can call it), and the Web client
  makes **Reject** and **Withdraw** of such an item the ports **Decline** and
  **Withdraw** of the request — with their guards, in one commit with the end of the
  step — and offers neither where the person cannot call the port. Both buttons ask
  first: the item shows "Reject a1-3? This is its action Decline; it cannot be undone."
  with **Reject** and **Back**; nothing is sent before the second press. No logic of the
  Buk, nothing of the kernel and nothing of `standard/` changed.
- *K-1.* `sec_2950.py` lists the pending changes before its calls, withdraws those the run
  made as their requester (`POST …/changes/{id}/withdraw`) and has the new check "the run
  leaves no pending change behind"; the report has a section "Pending changes".

| Step | On | Result | Screenshot | Note |
|---|---|---|---|---|
| 01 — 4.2a | P | ok, **K-1 gone** | — | 21 of 21; "the run leaves no pending change behind (DEC-135, K-1): the 2 it made … are withdrawn by their requester, and the 1 pending changes that waited before the run are those that wait after it (1)"; MET-SEC-021 = 0 over 575 requests |
| 01 — 4.5 | P | ok | — | `admin_setup.py status`: `"pending_changes": 1` after 4.2a |
| 03 — 1.1 | P | ok | `after-01-4.2a-inbox-after-security` | WAITING FOR YOUR APPROVAL (1): P2 once |
| 02 — 2.3 | P | ok | `after-02-2.3-own-item` | the employee's own item (`a1-3`) with **Withdraw** and **History** |
| 03 — 2.3, as first written | P | ok, **D-1 gone** | `after-d1-inbox-reject-asks`, `after-d1-inbox-rejected`, `after-d1-request-rejected`, `after-d1-request-history` | **Reject** on the item of `a1-3` asks and sends nothing; the second **Reject** answers "Rejected."; the item is gone; the request reads **Rejected**, decided on the day, its history "Changed by <manager> · Pending → Rejected" |
| 02 — 2.6 | P | ok | `after-d1-balance-released` | for the employee the request is Rejected; BALANCE 13, RESERVED 1 (P2) — as before the request (RESERVED was 2 while it waited); no Inbox holds it and no pending change of its step waits |
| probe of D-2 | P | ok, **D-2 gone** | `after-d2-inbox-withdraw-asks`, `after-d2-inbox-withdrawn`, `after-d2-request-cancelled`, `after-d2-manager-inbox` | the employee submits the day again (`a1-4`); **Withdraw** on the own item asks; **Back** leaves the item and the request (Pending) as they are; **Withdraw**, then **Withdraw** answers "Withdrawn."; the request reads **Cancelled**, RESERVED is 1 again; the manager's Inbox holds P2 only |

On instances with the test clock (the `dev` preset, as instance C was), the same two
paths are checks of VER-SCN-3510 since this fix (`verify/scenarios/web/run.py`, SCN-601
A2 and SCN-606 A1 "from the inbox", 5 checks): 87 of 87 on the memory backend.

The checklists follow the fixed behaviour: the manager's step 2.3 is again the **Reject**
of the Inbox item (with the confirmation), the warnings against Reject and Withdraw are
gone, and the notes on the three items of P2 are replaced (overview section 7; 01 steps
4.2a and 4.5; 02 head notes, 2.3, 2.6, 6.3; 03 head notes, 1.1, 1.2, 2.3, 4.3, 4.4; 04
head notes; the kit README; the acceptance record). **Reassign** stays out of the
checklists: it passes the approval on to another person, which no step expects.

**Still open.** A caller of the API who rejects or withdraws the pending change itself
(`POST /api/v1/pending/{vae}/changes/{id}/reject` or `…/withdraw`, or the same through
UBTP) still leaves the request pending until its step escalates — the Web client no
longer does that for an item whose port names the ports to use. Closing it for every
caller needs the kernel to tell a package that a pending change ended, which BPA 1.0
does not have.

## What could not be rehearsed in the container

- The real host: systemd, the DNS name, a certificate of a real authority, Prometheus and
  Alertmanager, the scan from a second machine, the timed installation by a person
  (checklist 01 section 1, checklist 06). The dry run of 8a covers the commands on the
  simulated host.
- Real time: the two business days of SCN-605 (simulated with the test clock on an
  instance in the `dev` preset — the `production` preset has none) and a session that
  stays open over several days.
- Real people and their browsers: one Chromium, headless, locale `en-US`. The date inputs
  and the texts were not seen in a browser set to Chinese, nor in Firefox or Safari; one
  person in two roles was two browser contexts, not two browsers. The SSH tunnel of
  checklist 05 step 2.1 was not used.
- The dates: on instance P the requests lie in 2026 (the leave year of the real clock),
  so the screenshots of P show October to December 2026 where the acceptance will show
  January and February 2027; instance C shows the dates of the real table.
- `run_demo.py demo` (the full year) and `run_host.py monitoring` and `tls-scan-import`
  were not run again; they have no step of a person.

# PH-2 step 22c — the demonstration of the `leave` Buk

Part 22c of PH-2 step 22 (DEC-111 item 3). Notes for the step report of part 22d.
`buks/leave/demo/run.py` runs the whole sample year 2027 of Harbor Lane Studio
(`buks/leave/sample/`, DEC-110) on a UBOS Server through its API and compares every result
with the expected results, which were computed independently of UBOS. Evidence of
VER-SCN-2300 (EXIT-2-21).

**Result: green on both backends, without a change of the kernel, of the Server or of the
Buk.** `crates/` and `buks/leave/v1.0`, `v1.1` are as steps 22a and 22b left them.

## 1. How to run

```
python3 buks/leave/demo/run.py --report out.json                 # in memory
PGPASSWORD=… python3 buks/leave/demo/run.py --backend postgres \
    --database "host=127.0.0.1 user=<role> dbname=<database>" --report out.json
```

`--keep` leaves the Server up after the comparison (address and sign-in data are printed);
`--binary`, `--forge` name the binaries (built when missing); `--work` the directory of the
Server log. `dist/` is built with `build.sh` when missing. Python standard library only;
the Server helpers are those of `verify/scenarios/server/scn_packages.py`. Exit status 0
when every check passed and the three tables are equal; otherwise the differing rows are
printed (`-` expected, `+` actual, with the names of the differing columns) and the status
is 1. CI (`.github/workflows/ci.yml`, job of EXIT-1-19) runs `build.sh` and the
demonstration in memory and on PostgreSQL.

## 2. What the script does

| Step | Through | Checked |
|---|---|---|
| Server in the `dev` preset, test clock at 2027-01-01T00:00Z before any data | `POST /api/v1/admin/clock {set, run}` | `test: true`, the instant |
| A second administrator; a principal, a password and a UBTP session per employee (12, the HR approver E10 among them); a service principal for the jobs | `POST /api/v1/identity/principals`, `…/password`, `sign-in`, UBTP handshake | the principal of each session |
| Trust of the publisher and of the verifier; the installation of `leave-1.0.0.buk` staged with the record of `dist/` | `POST buks/trust`, `buks/install` | before the trust: `PKG.SIGNATURE_INVALID`; the plan (10 classes, 1 logic asset, 6 seed objects, 2 configuration objects) |
| Maker-checker: submit, approval refused to the maker, approval by the second administrator, merge | UBTP `mutate {change_set}` | `IAM.DENIED` for the maker (SV-7); `GET buks/item`: installed, root, verifier, history |
| Departments, employees (with their principals), leave years 2027 and 2028 in one commit; the 8 holidays; the HR approver | UBTP `mutate {commit}`, port `set_hr_approver` | `hr_approver_is_head` for a head; the approver ladder of all 12 employees (port `approvers`) |
| `Schedule` objects `leave-grant-2027` (`5 0 1 1 *`) and `leave-close-2027` (`55 23 31 12 *`), run as the service principal | UBTP `mutate {commit}`, `POST clock/run` | the first evaluation fires nothing (SV-5) |
| Opening balances of 24 accounts; then the clock at 00:05: the grant job | port `open_balance`; `POST clock` | `already_opened` on a second posting; the job is `done` with 24 grants |
| 2027 day by day (364 clock steps): timers first, then the submissions in request order, then the actions | `POST clock {set, run: true}`; ports `request_leave`, `request_leave_with_reason`, `approve`, `reject`, `cancel` as the acting employee; UBTP `mutate {start_workflow}` per stored request | `quiescent`, no failed timer; the reason and the registered code of each of the 10 refusals |
| 2027-07-01: 1.1.0 verified by the node against 1.0.0; the upgrade staged with the verifier's record; maker-checker; R001 read | `POST buks/verify {archive, previous}`, `buks/install`, `GET /api/v1/acme/LeaveRequest/e03-1`, UBTP `query {read}` | plan: `Employee` and `LeaveRequest` change, one lens; `reason_code: none`, `schema_version: 2` over REST and UBTP (SV-1) |
| Month ends: 24 balances | UBTP `query {balance: {projection: leave-balance}}`, port `balance` | projection = balance kept by the logic; the two sides of each ledger sum to 0 |
| 31 December 23:55: the close job; the period closed; the leave year read | `POST clock`; UBTP `mutate {close_period}` | the grant of 2028 is refused before (`year_not_closed`); the job is `done` with 21 lapses; `closed_on` 2027-12-31 |
| 1 January 2028 00:05 (outside the sample): the grant job of 2028; the job of 2027 fires again | `POST clock` | 24 grants on the carry-over; 0 from the job of 2027 |
| Reading back: 39 requests, their `LeaveAction` history, the entries of 26 ledger keys | `GET /api/v1/acme/LeaveRequest/<slug>`, UBTP `query {query}`, `query {ledger}` | double entry per leave type |

### The comparison

| Table | Rows | Columns taken from the Server | Not read back |
|---|---|---|---|
| `expected-requests.csv` | 45 | employee, leave type, period, days, submission day, `reason_code` (read after the upgrade, through the lens for R001 … R020), state, approval steps (the ladder and steps of the submission result), deciders and escalations (the `LeaveAction` objects), decision and cancellation days, days deducted and reversed (the ledger entries of the request), refused actions (the errors received, by reason) | `written_in_version` is the installed version at the submission, as `GET buks/item` gave it; a refused submission stores nothing, so for the 6 refused rows the days are those of the sample and only the status and the refusal reason (with its code) are results |
| `expected-ledger.csv` | 90 | date (`valid_at`), account, leave type, kind (`body.kind`; `reversal` is the kernel's reversal entry, `correction_type: reversal`, with the body of the deduction and the opposite days), days, request, running balance | compared per account in the order of the ledger; `seq` of the sample is a global order the ledger does not record (DM-4) |
| `expected-balances.csv` | 24 | carry-in, granted, deducted, reversed and lapsed (sums of the entries by kind), the 12 month ends (the projection at the end of the last day of each month; December before the close), the carry-over (the projection after the close) | name and department are those of `organisation.json` |

A negative run (one decider and one entry of the expected files changed by hand, then
restored) ended with the two differing rows printed and status 1.

## 3. Results

| | Memory | PostgreSQL 16 |
|---|---|---|
| Report | `runs/22c-memory.json` | `runs/22c-postgres.json` |
| Checks | 53 of 53 | 53 of 53 |
| Requests equal | 45 of 45 | 45 of 45 |
| Ledger entries equal | 90 of 90 | 90 of 90 |
| Balance rows equal | 24 of 24 | 24 of 24 |
| Requests | 32 approved, 4 rejected (one by the year end), 6 refused, 3 cancelled | the same |
| Escalations, refusals, workflows | 5, 10 (6 submissions, 4 actions), 39 | the same |
| API calls; clock steps; schedule slots | 1,058; 368; 4 | 1,058; 368; 4 |
| Run time | 47 s (the year 33 s) | 128 s (the year 98 s) |

Archive roots (reproducible, `build.sh`): 1.0.0 `sha256:ea84858599f72e5b8db7d9f553315ecaf4dcd18b3f4325fa9fd7f149457de809`,
1.1.0 `sha256:d7873dbfccd90553d561728104c9cd86e2e09c20ca6529c95f388cae17c93c43`; verification
records `sha256:4bd1bdf8…7fa2` and `sha256:16a648cd…0570`, both by
`did:web:verifier.leave.ubos.example`.

The outcomes are identical on the two backends. The counter `timers_fired` of the reports
differs (45 and 43): it counts the timers the clock calls fired themselves, and on
PostgreSQL the background loop of the node took two of them first; the results are the same
because an escalation is dated by its due day.

The PostgreSQL run used a test role with `SUPERUSER` and a database of its own, both dropped
after the runs; the role `ubos_app` exists in the cluster.

## 4. Changes

| Where | Change |
|---|---|
| `crates/` | none — no leave-specific and no generic change was needed (EXIT-2-21) |
| `buks/leave/v1.0`, `v1.1`, `build.sh` | none |
| `buks/leave/demo/run.py` | new: the demonstration |
| `buks/leave/README.md` | how to run the demonstration; `forge verify --key --did` and `dist/verifier.json` (step 22b); pointers to DM-1, DM-2, DM-9 |
| `.github/workflows/ci.yml` | `build.sh` and the demonstration on both backends, reports in the artefact `exit-1-19-reports` |
| `docs/50-system/60-verification/12-items-ph2.md` | evidence of VER-SCN-2300 |

No new ID. Not used: migration 0031, IF-NOD-071…074, IF-DVM-074…079, VER-CONF-8429.

## 5. Findings

None blocked the demonstration; none is fixed here. Each names the smallest generic change.

| # | Severity | Where | Finding | Disposition |
|---|---|---|---|---|
| DM-1 | Medium | STD-PKG-050, `DAT-PkgVerification`; `buk_verify` | `buk_verify` does use `previous`: it installs the previous version in the clean VAE and installs the archive over it (checks `lenses`, `logic`, `scenarios`). But the record names neither the previous version nor the dependencies, so the record of a fresh installation and the record of an upgrade are the same document with the same `record_id` — `dist/leave-1.1.0.verification.json` and `leave-1.1.0.upgrade.verification.json` are byte for byte equal. A protected line therefore admits an upgrade with a record that was made without the installed version: nothing shows that the lenses were verified over it. | Next release candidate (PH-3): members `previous_root` and `dependency_roots` in the record body, and the installation of an upgrade on a protected line checks `previous_root` against the installed archive root. The schema is part of BPA 1.0-rc11, so it is not changed in step 22. |
| DM-2 | Low | `Schedule` (DSN-NOD-224) | The target of a schedule is one constant object and constant parameters. The grant and the close are ports of a `LeaveYear`, so every leave year needs its own two schedules, and the yearly schedule of 2027 fires again in 2028 (it posts nothing: the ports are idempotent). Same shape as LV-6 for workflow actions. | Generic: parameters of a schedule target as expressions over the slot. Or in the Buk (version 1.2): ports of the policy that find the leave year of today. |
| DM-3 | Low | `close_period` | The year-end close is two calls: the job runs the port `close` (rejections, lapse, state `closing`), and an operator calls `close_period` afterwards — a kernel operation that neither a port nor a schedule can call. | An instruction or a schedule target for `close_period`. |
| DM-4 | Low | UBTP `query {ledger}`, `query {query}` | A ledger is read one key at a time; no read gives all entries of a ledger class in posting order, and an entry carries no position across keys. `query {from: LeaveEntry}` answers an empty list without an error. The demonstration reads 26 keys and compares account by account. | A `ledger` read without a key, ordered by commit; or a clear error for a query over a ledger class. |
| DM-5 | Medium | STD-CLS-061; LN-3 | After the upgrade the single-object read gives `reason_code: none` (SV-1), but `query` and the list of the REST facade give the stored bodies: `query {from: LeaveRequest, where: this.reason_code == "none"}` finds 2 of the 22 requests without a reason, and the list shows no `reason_code` for R001 … R020. A report over the new field is wrong until the objects are rewritten. | Known as LN-3 (next release candidate, PH-3). The demonstration reads every request singly. |
| DM-6 | Low | UBTP error body | The error of a `fail` statement carries the code in `code` and again in `message`; the text of the statement is the string `details`. A kernel refusal of the same family (`FLOW.PORT_UNAVAILABLE`) has a map as `details`. A client takes the business reason from the first word of `details` (README of the Buk) and must handle both forms. With LV-11. | `message` = the text; `details` a map (`{reason}`) in both cases. |
| DM-7 | Medium | Server principals (PK-12, LV-12) | A principal created without `grants` is unrestricted in the `dev` preset. The permissions the ports name (`leave.request`, `leave.decide`, `leave.administer`, …) are not exercised: tried after a run, the session of E03 called `LeaveYear.grant`, `Employee.open_balance` and `LeavePolicy.set_hr_approver` and was refused by none of them as a caller (E03 named himself the HR approver). The demonstration shows the business refusals (who may decide, cancel, submit), which are logic of the Buk, not access control of the platform. | PH-3: grants computed from the policy set (DEC-109 item 4). |
| DM-8 | Low | port result, LV-4 | The result of `request_leave` — a `read.get` of the object created in the same commit — has `version: null`, `valid: null` and no slug. The script derives the slug by the rule of the README (`<code>-<n>`) for the REST read. | `read.get` inside a commit gives the pending version and the slug (with LV-4). |
| DM-9 | Low | read of an older schema version | `schema_version` is an input of the adapter operation `read` only: UBTP refuses the selector (`MODEL.INVALID_VALUE`, unknown selector) and the REST facade ignores `?schema_version=1` and answers version 2. The stored form of a request written under 1.0 cannot be shown over the API. | A selector `schema_version` of the Protocol read (next release candidate), or documented as adapter-only. |

Observations without a finding: the installation and the upgrade ran the shipped scenarios
on a sandbox of the VAE with the data of 2027-01-01 and of 2027-07-01 and passed (LV-1); the
escalation workflows are started by the requester in a second call (LV-6); a principal
needs no grant to start one in the `dev` preset.

## 6. Checks

| Check | Result |
|---|---|
| `python3 buks/leave/demo/run.py`, memory | PASS, 53 checks, 45 / 90 / 24 rows equal |
| the same with `--backend postgres` (PostgreSQL 16) | PASS, 53 checks, 45 / 90 / 24 rows equal |
| `bash buks/leave/build.sh` | 12 of 12 and 14 of 14 tests; both versions and the upgrade verified; roots as above |
| `bash docs/tools/regen_all.sh` | errors 0 (system volume, standard, finance), 0 warnings, 0 Must gaps |
| `python3 docs/tools/check_deps.py` | 0 errors |
| `cargo fmt`, `clippy`, `cargo test`, conformance, `scn_packages.py` | not run: no crate changed |

## 7. For step 23

- Rerun the demonstration on both backends with the release build and keep the reports
  (VER-SCN-2300); the script takes `--binary` and `--forge`.
- SCN-601 … SCN-608 as named scenarios: the demonstration covers them through the 45
  requests (the column `scenario` of `requests-2027.json`); a per-scenario result table can
  be derived from the report if the acceptance asks for it.
- The purity inspection (VER-INSP-0002): no line of `crates/` names leave.
- Decide the dispositions of DM-1 … DM-9 with LV-1 … LV-15 and SV-1 … SV-9 (owner).

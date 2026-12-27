# PH-4 step 4 — `leave` 2.0 and `rooms` 1.0 on one production Server (simulated host)

One run of `verify/ops/ph4-4/run.py` (SUITE-NOD-OPS for PH-4: VER-SCN-4530, with step 3 of
VER-SCN-4520; SCN-707; MET-OPS-024, MET-BIZ-008; evidence for EXIT-4-19) on 2026-12-27:
**138 of 138 checks passed** in 938 s; run again after DEC-141 on 2026-12-27, **140 of
140** in 934 s (see "After DEC-141" below — the files of this folder are those of the
second run; the text up to that section describes the first). The host is simulated as in PH-3 step 6
(`verify/ops/ph3-6/run.py`, whose host, installation and leave sample this harness reuses);
the real production host is step 5 (VER-SCN-4540).

```
cargo build --locked -p ubos-node --bin ubos-server -p ubos-forge --bin forge
(cd clients/web && npm ci && npm run build)
python3 verify/ops/ph4-4/run.py --binary target/debug/ubos-server --forge target/debug/forge \
    --report verify/reports/ph4-4/ops-report.json --evidence verify/reports/ph4-4/evidence
```

| File | Content |
|---|---|
| `ops-report.json` | every check with its detail, the installation record of `rooms`, the numbers of each part |
| `run.log` | the output of the run |
| `evidence/leave-before-after.json` | everything `leave` holds, compared before and after the installation of `rooms` (equal: written once) |
| `evidence/security-table.json` | the security table of VER-SCN-4530 step 2: one line per request (after DEC-141: 930 across the Buks, 89 controls, 12 workflow starts across the Buks) |
| `evidence/demos-together.json` | the report of `verify/ops/ph4-4/together.py`: both demonstrations on one Server |
| `evidence/browser-suite-beside-rooms.json` | SCN-601 … SCN-608 in the browser on Servers that have `rooms` installed |
| `evidence/drill-report.json` | the signed report of the restore drill with both Buks installed |
| `evidence/package-scan.json` | the result of `verify/tools/package_scan.py` |

## The harness

| File | What it is |
|---|---|
| `verify/ops/ph4-4/run.py` | the one command: simulated host, `production` preset, both Buks, all parts below |
| `verify/ops/ph4-4/web.mjs` | the scenarios of both Buks in Chromium on the production deployment (Playwright, the steps of `verify/scenarios/web/lib.mjs`) |
| `verify/ops/ph4-4/together.py` | the leave demonstration and the rooms demonstration, unchanged, on ONE Server, interleaved in the order of time; with `--browser-suite` the leave browser scenarios beside `rooms` |
| `verify/tools/package_scan.py` | the scan for names of the packages (MET-BIZ-008); `--check` is the last step of `docs/tools/regen_all.sh`, which CI runs |

## What was run

| Part | Result |
|---|---|
| Installation, `production` preset | by `crates/ubos-node/packaging/INSTALL.md` sections 2–7 on an empty host directory (own PostgreSQL 16.15 cluster with WAL archiving, stand-in for `systemctl`, TLS by a test authority): TLS 1.3 only, no anonymous access, the test clock refused |
| `leave` 2.0.0 with data | installed by a change set of two administrators, 12 employees, the requests R001 … R006 of the sample entered (R003 refused as expected), R001 and R002 decided; **R004, R005, R006 pending** when `rooms` arrives |
| Installation of `rooms` 1.0.0 (SCN-707 step 1) | head roots recorded; the install plan adds 4 classes, the logic, 9 objects, a sheet and a seed, changes and removes nothing; one change set on the protected line (the maker cannot approve it); installed with its verification record and its 5 shipped scenarios |
| **`leave` before and after** | **equal**: the 42 objects of its classes (version hash and state), its 23 shipped policies, sheets, workflows, lifecycles, schedules and logic, its 11 classes as the generated UI serves them, the ledger of 24 accounts, 24 balances, the installation record, the open decisions, the inbox of each of the 12 employees. Among the objects of the platform classes the installation added the 11 of `rooms` and changed none |
| Revert (VER-SCN-4530 step 4) | the revert of the change set takes the installation back in one commit; `leave` equals the state before the installation; `rooms` is installed a second time and `leave` is equal again |
| People (SCN-707 steps 2, 3) | 5 principals with a role of `rooms` only; E01 Alice Zhang and E12 Liam Novak of `leave` are given `rooms.user` as well |
| **Security table** | **930 requests across the Buks, 0 read or change anything of the other Buk**: 3 principals of `rooms` only (`rooms.user`, a room manager, `rooms.admin`) × the 11 classes and 25 ports of `leave`, 3 principals of `leave` only (an employee, a manager, `leave.hr`) × the 4 classes and 17 ports of `rooms`; every port over UBTP, REST, UI `execute` and UI `port` (504 port requests); lists, reads, pages, histories, direct commits, the ledger, navigation, inbox, open decisions. 744 refused (`IAM.DENIED`, `IAM.NOT_FOUND`), 144 lists without a row, 42 empty forms (finding X-2). **85 controls succeed**, 40 of them by the two principals with roles of both, to both Buks. Every object of both Buks has the same version after the table |
| In use at the same time (SCN-707 step 4) | on two threads: the rooms scenarios SCN-701 … -704 and -706 (with 8 simultaneous submissions of one slot: 1 confirmed, 7 `room_occupied`) while R004 … R006 are decided; then Alice Zhang, approver of R007 and room manager of Cedar, has the leave approval and the room decision in ONE inbox and decides both; Liam Novak books a room and has R009 rejected by HR |
| **MET-OPS-024 on the production Server** | **0 differ**: the outcome of the 8 sample requests that ran and 3 comparisons of the 24 balances with `expected-balances.csv` (columns `2027-01`, `2027-02`) |
| **Browser on the production deployment** | `web.mjs`, Chromium over TLS, **37 of 37 checks**, 9 people each signed in as a principal of their own, every view generated (0 declared views): rooms SCN-701, -702, -703 (with A1), -704, -706; a leave request submitted, approved from the inbox, balance and history read (SCN-601/602); Alice Zhang's one navigation and one inbox for both Buks, both decisions approved there; Liam Novak books and requests in one session; a person of one Buk sees no class of the other and gets 404 at the address of its records |
| Restore drill with both Buks | base backup, restore into an instance of its own, 10 branches, every head equal to the recorded one, signed report |
| **Both demonstrations on one Server** | `together.py` on a database of the same cluster with the installed binary (`dev` preset for its clock): the leave year 2027 — **97 of 97 checks, requests 45/45, ledger 90/90, balances 24/24** — with `rooms` installed on 2027-03-01 beside `leave` 1.0, its sample week run between the days of leave — **108 of 108 checks, bookings 21/21, refusals 28/28, calendar 71/71** — `leave` upgraded to 1.1 and 2.0 with `rooms` installed, and a room booked on the first day of each later month (5 approvals of a booking beside `leave` 2.0). 206 s |
| Leave browser suite beside `rooms` | SCN-601 … SCN-608 (`scn_601_607.mjs`, `scn_608.mjs`, unchanged) on two Servers with `rooms` installed and used: **93 of 93 checks**; afterwards `rooms` still works on both (on one the clock of the leave scenarios passed the slot of a pending booking and the schedule of `rooms` expired it) |
| **Scan (MET-BIZ-008)** | 152 names the two Buks declare, searched in `clients/web/src` (24 files, 2457 lines), `crates/ubos-node/src` (33 files, 33706 lines) and the other crates (155 files, 102103 lines): **0 lines name a package**. The rules are checked on planted lines |

## Findings

None of them lets a principal read or change data of the other Buk; none is fixed here.

- **X-1 — a workflow of the other Buk can be started.** `workflow.start` is decided on the
  branch, not on the definition (`crates/ubos-dvm/src/ubtp.rs`, `work_permission`), so the
  policy a Buk ships for its own workflow (`leave-escalation-start`, `rooms-approval-start`)
  grants the start of every workflow of the VAE. All 4 starts across the Buks were accepted
  (3 instances failed at their first step, 1 of `leave.escalation` runs and waits for its
  timer). The steps run as the starter and were refused what the starter may not do; no
  object of either Buk changed. A Buk cannot narrow this grant; it needs a decision on the
  kernel or the standard (a resource for workflow definitions).
- **X-2 — the UI routes answer the definition of any class.** `ui/view` with `mode: list` of
  a class of the other Buk answers 200 with the columns and no row, and `mode: create` a
  form whose fields are all read-only (`permissions.create: false`). Labels and descriptions
  of the fields are visible to every signed-in principal; no data is. The navigation does
  not list these classes.
- **X-3 — a reverted installation is staged again only on another loader line.** After the
  revert, `POST buks/install` of the same archive answers 409 `TXN.ALREADY_EXISTS`
  (`loader/rooms-1-0-0` still exists); with `loader` named differently it works. And a
  revert is possible only until the Buk is used: once a shipped object has changed (the
  rooms policy names its administrator) the revert answers `VER.MERGE_CONFLICT`.
- **Web UI, small.** The form of the action Cancel has two buttons named "Cancel" (the one
  that sends and the one that leaves). The detail page offers Cancel on a booking of
  somebody else to every `rooms.user`; the logic refuses it (`not_allowed`, HTTP 409, which
  `lib.mjs` counts as a console error where 403/404/422 are expected).

## After DEC-141

The owner decided on the findings (DEC-141); the fixes are generic — no package changed,
`standard/` did not — and the harness was run again: **140 of 140 checks** in 934 s.

| Finding | Decision and fix | What the second run shows |
|---|---|---|
| **X-1** | The start of a workflow is decided for the workflow. `workflow.start` stays a permission of the branch (STD-ISA-005); the kernel names the workflow in the decision context (`workflow`, `workflow_package`) and **limits the grant a package ships to the workflows of that package**: a `Policy` object supplied by the installation of a package permits `workflow.start` only for a definition the same package supplied; a policy of the organisation permits what its text says (`Engine::start_permitted`, DSN-DVM-807). The policies `leave-escalation-start` and `rooms-approval-start` are unchanged | **12 starts across the Buks** (3 principals of each Buk × the definitions of the other), **all `IAM.DENIED`**, no instance; now a pass condition of the table. The control: a principal of each Buk is permitted the start of the 4 definitions of its own Buk. `crates/ubos-dvm/tests/workflow_start.rs` shows both, and a policy of the organisation that names a workflow |
| **X-2** | `ui/view` of a class (`list`, `create`) is answered only for a class the caller may use — the rule of the navigation: may read the class or one of its objects, or create one. Otherwise `IAM.NOT_FOUND` (404), the same answer as for a class that does not exist (`Engine::class_visible`, IF-NOD-072) | the **84 requests** for a list or a create form of a class of the other Buk are all `IAM.NOT_FOUND`; none answers columns or a form. Of the 930 requests 828 are refused and 102 answer no row (before: 744, 144 and 42 forms) |
| **X-3** | The Server stages again a request that names no `loader` when the staging before it has ended: on the kernel's loader branch name with `-2`, `-3`, … (`crates/ubos-node/src/buks.rs`, IF-NOD-068). The kernel still refuses a loader branch that exists, as STD-PKG-020 says, and a `loader` the request names | after the revert the same `POST buks/install` answers 200 and stages on `loader/rooms-1-0-0-2`; the installation by the second change set is as before |
| **Web UI** | The button that leaves a form is `Back` when the button that sends it is called `Cancel` (DSN-WSP-104). `lib.mjs` takes 409 as an expected refusal beside 403, 404 and 422 | `web.mjs`: **38 of 38**; the form of the action Cancel has one button of that name and `Back` |

Expected behaviour, not changed:

- **A revert after use** (the second half of X-3). Once an object the installation shipped
  has changed, the revert of the installation answers `VER.MERGE_CONFLICT`: a revert ends
  the objects its commit created *unless they changed since* (STD-VER-070) and never
  discards a later change. An installation that has been used is taken away by the
  removal of the Buk (`POST buks/remove`, STD-PKG-040), not by a revert.
- **Cancel on a booking of somebody else** stays on the detail page of every `rooms.user`.
  The Server already leaves out or disables a port the policy set does not permit the
  caller (the `actions` of a view, DSN-DVM-732); here the policy permits the port
  (`rooms.book`) and the logic of the port refuses the call (`not_allowed`). Knowing that
  beforehand would mean running the logic for every object shown.
- **`run.workflow` in logic** is authorized as `execute` on the definition with the origin
  of the logic (STD-ISA-056): the logic of a Buk — verified at its installation — is not
  limited by the rule of X-1, which is about the requests of principals.

**Clause finding for BPA 1.0.1** (from X-1): STD-ISA-005 decides every work permission "on
the branch", so the standard has no way to say which workflow a grant of `workflow.start`
is for, and STD-PROTO-014 names no resource for `start_workflow`. Proposed: the resource
of `workflow.start` is the workflow definition (or the decision names it), and a grant a
Buk ships is scoped to what the Buk ships (STD-PKG-022). Until then the kernel's rule
above is the implementation's, inside what STD-ISA-005 leaves to the policy language; it
takes effect only where grants are computed from the policy set, so no released vector is
concerned (`forge conform --standard 1.0.0`: 0 failures).

## What the run does not show

- **The host is simulated**, with the limits stated in `verify/reports/ph3-6/README.md`:
  systemd does not run the units, the certificate is of a test authority, no operator read
  the guide. The upgrade of the PH-3 deployment to the PH-4 release, the real certificate,
  the people at their own browsers and the owner's acceptance are step 5 (VER-SCN-4540).
- **No clock on production.** The `production` preset refuses the test clock, so on the
  production Server the leave requests are those of the first two months of the sample,
  re-dated into the year of the run, and the bookings lie on the next days. The whole leave
  year, the escalations, the year end, SCN-705 and the expiry of a booking at the start of
  its slot are shown by the two demonstrations on one Server in the `dev` preset — the same
  binary and the same PostgreSQL cluster, not the production configuration. The rooms
  demonstration runs with `--port-ends` until BPA 1.0.1 (DEC-140).
- **Revert "on a copy".** The revert is done on the simulated host itself, right after the
  installation, not on a copy of a deployment that has been in use (see X-3).
- **Upgrade of `rooms` while leave requests are pending** (VER-SCN-4530 step 4) is not run:
  there is only one version of `rooms`. The other direction is: `leave` is upgraded twice
  with `rooms` installed and in use.
- **The service principal `leave.jobs`** and the administrators are not rows of the table;
  the table takes one principal per human role and per Buk.
- **Names.** The two samples share names (Chen Wei, Jonas Berg): here they are different
  principals — the people of `rooms` sign in as `chen` … `jonas`, the employees as `e01` …
  `e12`.

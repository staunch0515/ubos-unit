# PH-4 acceptance kit — the upgraded production host and the acceptance by people

This directory is the kit of **PH-4 step 5** (DEC-137; UBS-PH-4 §7.5 and §11): what the
owner and the people of the acceptance run on the real host of PH-3 step 8, in which
order, and what each step leaves as evidence. It was built and tried in a container
(`dry_run.py`); the evidence itself can only be produced on the real host by real people.

The kit is built on the PH-3 kit (`verify/acceptance/ph3/`) and imports its code: the
checks, the signed reports and the Server over HTTPS (`kit.py`), the host runner
(`run_host.py`: `Host`, `upgrade`, `drill`) and the administrator's set-up
(`admin_setup.py`: `Setup`, `State`). The comparison of `leave` before and after a step is
the one of PH-4 step 4 (`verify/ops/ph4-4/run.py`: `leave_state`, `differences`).

| Part | What | Exit criterion, item | Who | Tool |
|---|---|---|---|---|
| 5a | the production deployment of PH-3 upgraded to the PH-4 release: the binary, the web client, `leave` 2.0 → 2.1 in place; `leave` unchanged across it; timed | EXIT-4-20; VER-SCN-4540 step 1 | the operator (administrator) | `run_upgrade.py release`, `admin_rooms.py baseline`, `leave-upgrade`, `compare` |
| 5b | `rooms` 1.0 installed beside `leave` (SCN-707 step 1): head roots, install plan, one change set, `leave` equal before and after; the restore drill with both Buks | EXIT-4-20; VER-SCN-4540 step 1; SCN-707 | the operator (administrator) | `run_upgrade.py point`, `admin_rooms.py install`, `run_upgrade.py drill` |
| 5c | the people of `rooms`, the rooms administrator and the rooms; roles of both Buks for the people of `leave` who take part (DEC-140) | EXIT-4-20; SCN-707 step 2 | the administrator, the rooms administrator | `admin_rooms.py people`, `rooms`, `status` |
| 5d | the scenarios of `rooms` by people in the browser: SCN-701 … SCN-706, and SCN-707 steps 2 … 4 | EXIT-4-20; VER-SCN-4540 step 2; MET-QUAL-026 | at least three people besides nobody's help from the API | `checklists/02` … `05`, `decision.py` (SCN-705 step 1 only) |
| 5e | the scenarios of `leave` again on the PH-4 release: SCN-601 … SCN-606 and SCN-608 on production, SCN-607 on the acceptance instance | EXIT-4-20; VER-SCN-4540 step 2; MET-QUAL-026 | the people of the PH-3 acceptance | `checklists/06`, the PH-3 checklists, `verify/acceptance/ph3/run_demo.py` |
| 5f | the regression of PH-1 … PH-3 on the release, and the traceability | EXIT-4-11; VER-SCN-4540 step 3, VER-INSP-9504 | the operator | `verify/regression/run.py`, `docs/tools/regen_all.sh` |
| 5g | the acceptance record | EXIT-4-11, EXIT-4-20 | everybody signs | `verify/reports/ph4-5/acceptance-record.md` |

**MET-QUAL-026** — the scenarios of both Buks (SCN-601 … SCN-608, SCN-701 … SCN-707) passing
through the browser on the production deployment, target 100% — is counted in section 3
of the record: one row per scenario, signed by the people who did it.

The checklists and the record are in Chinese; start with
[`checklists/00-overview-zh.md`](checklists/00-overview-zh.md).

## Files

| File | Content |
|---|---|
| `kit4.py` | shared code on the PH-3 `kit.py`: the report of this kit, `LeaveWatch` (the comparison of `leave`); `kit4.py dates DAY1 [people.json]` prints the date table, `kit4.py check FILE…` verifies the signature of reports |
| `run_upgrade.py` | the operator's runner on the host (root): `release`, `point`, `drill` |
| `admin_rooms.py` | the administrator's set-up over the API: `baseline`, `leave-upgrade`, `install`, `people`, `rooms`, `compare`, `status` |
| `decision.py` | SCN-705 step 1: a person ends an open decision through the programming interface, at the administrator's terminal — **needs BPA 1.0.1** |
| `rooms.example.json` | the rooms file: the people of `rooms` with their roles, the rooms administrator, the rooms |
| `dry_run.py` | the container dry run of the kit (not acceptance evidence) |
| `checklists/` | the Chinese checklists: `00` overview and schedule, `01` administrator, `02` a person who books, `03` the room manager, `04` the rooms administrator, `05` a person with roles of both Buks, `06` the leave scenarios again |

Every runner writes a **signed JSON report** as the PH-3 kit does (Ed25519 over the
canonical JSON; the runner key of PH-3 is used again). A report made with `--simulated`
carries `"acceptance_evidence": false`. Reports: `verify/reports/ph4-5/host/` and
`verify/reports/ph4-5/upgrade/`.

## What the owner prepares

1. **The host of PH-3 step 8, kept as the PH-3 acceptance left it**: the node of the PH-3
   acceptance build in the `production` preset, `leave` 2.0 with the data of the people,
   the certificate, Prometheus and Alertmanager — and the **state directory**
   `~/ubos-acceptance` with `state.json` and the runner key. The kit reads the people, the
   second administrator and their sign-in names from it. PH-3 must be accepted first
   (UBS-PH-4 §4).
2. **The PH-4 release**: the package `ubos-server-<version>-linux-x86_64.tar.gz` (binary
   and `web/`), a **checkout of this repository at the commit of the release** on the
   host, and the archives of both Buks in that checkout, copied with `rsync -a`:
   `buks/leave/dist/` (with `leave-2.0.0.*` **and** `leave-2.1.0.*`: the comparison reads
   the archive of the installed version) and `buks/rooms/dist/`.
3. **People and a time window.** The owner and at least two more persons, so that the
   person who books, the room manager and the rooms administrator are three people
   (UBS-PH-4 §4); the people of the PH-3 acceptance for the leave scenarios. Four roles of
   `rooms` are played (overview section 1): R1 books (a new account, `rooms.user` only), R2
   is the room manager of the Boardroom (the manager A2 of `leave`, given `rooms.user`), R3
   is the rooms administrator (a new account, `rooms.admin`), R4 holds roles of both (the
   employee A1 of `leave`, given `rooms.user`). The window is **three business days** — D1
   upgrade, set-up and the first scenarios, D2 the rest, D3 the day the booked meetings
   lie on — **after** the window of PH-3, in the same calendar year, not touching 31
   December. The end of SCN-605 of `leave` (one approval by the department head) falls on
   the morning of D4.
4. **The rooms file**, beside the people file of PH-3:

   ```
   cp verify/acceptance/ph4/rooms.example.json ~/ubos-acceptance/rooms.json   # then edit it
   ```

   A person whose `username` is registered already (a person of the PH-3 acceptance) keeps
   the account and is **given the roles in addition**; a new `username` needs a `name` and
   becomes a principal with these roles only. The rooms are those of the sample
   organisation (`buks/rooms/sample/organisation.json`): Atlas (4), Birch (8), the
   Boardroom (16, requires approval, its room manager).

In the commands below `K=~/ubos-acceptance/runner.key`, `U=https://<the DNS name>`, and
the working directory is the root of the checkout. The administrator's password is typed
when asked (or `ACCEPT_ADMIN_PASSWORD`, or `--admin-password-file`). With a certificate of
an internal authority add `--cafile <ca.crt>` to every command.

## Part 5a — the upgrade to the PH-4 release (D1, morning)

Before the upgrade the employee A1 submits one leave request in the browser and nobody
decides it (L0 of the date table): it is pending across the whole upgrade and is approved
afterwards — SCN-608 in the form of this release (2.0 → 2.1).

```
R="python3 verify/acceptance/ph4/admin_rooms.py --url $U --key $K"
H="sudo python3 verify/acceptance/ph4/run_upgrade.py --key $K"
$R baseline                    # what leave holds now, kept in the state directory
$H release --binary ./ubos-server-<version>-linux-x86_64/bin/ubos-server --web ./ubos-server-<version>-linux-x86_64/web
$R leave-upgrade               # leave 2.0 → 2.1 through its upgrade plan, a change set of two administrators
```

`release` reads `leave` as the administrator, the HR approver and every person (the
initial passwords of the state directory; `--ask-hr-password` when HR changed it — a
person who changed theirs is left out of the inbox comparison and the report names them),
applies the new binary with the one command of INSTALL.md section 11 (about a minute
without service), puts the web client of the release in the place of `server.web_root`
(the earlier one stays beside it as `web.previous`; the node serves the new files without
a restart) and reads `leave` again. **Pass:** every object of the classes of `leave` with
the hash of its version and its state, the ledger, the balances, the open decisions, the
decisions in every inbox, the objects the Buk shipped and its installation record are
equal before and after. What the new build serves differently by its own code — the
description of a class in the generated user interface, the form of an inbox item — is
named in the report and is not a pass condition. The report holds the **timing**: the
whole step, the upgrade command, the web client.

`leave-upgrade` stages `leave-2.1.0.buk` with its upgrade verification record, has the
change set approved by the second administrator and merged, and compares the data of
`leave` before and after: nothing is rewritten (UBS-PH-4 §6: "upgraded in place"). The
installation record, the shipped objects and the two changed classes differ, as the plan
of the upgrade says; the report names them and the seconds the upgrade took.

## Part 5b — `rooms` beside `leave` (D1, morning; SCN-707 step 1)

```
$H point before-rooms          # the head roots of every branch, at a restore point
$R install                     # rooms 1.0: trust, install plan, one change set, leave compared before and after
$H point after-rooms --against before-rooms
```

`install` is the installation of PH-4 step 4 on the real host: the publisher and the
verifier of the archive are trusted; the install plan adds the 4 classes, the logic and
the shipped objects of `rooms`, changes and removes nothing and names nothing of `leave`;
the change set is submitted by the administrator — who cannot approve it — approved by
the second administrator and merged; `rooms` is installed with its verification record
and its shipped scenarios; **everything** of `leave` is equal before and after (objects,
shipped objects, the classes as the user interface serves them, ledger, balances,
installation record, open decisions, inboxes), and among the objects of the platform
classes only those `rooms` ships were added. The report holds the seconds. The revert of
the installation (SCN-707 A1) is **not** done on production: it is shown on the simulated
host of step 4 (`verify/reports/ph4-4/`).

After the first bookings of D1 exist:

```
$H drill                       # the restore drill with both Buks (SCN-707 postcondition 2)
```

## Part 5c — the people and the rooms (D1, morning; SCN-707 step 2)

```
$R people --people ~/ubos-acceptance/rooms.json   # new accounts in ~/ubos-acceptance/credentials-rooms.txt
$R rooms                       # as the rooms administrator: named, then the rooms added
$R compare                     # leave against the baseline of `baseline`: equal across the whole upgrade
$R status
```

`people` adds roles with `POST /api/v1/identity/principals/<did>/roles` (DEC-140 item 3):
the manager of `leave` then holds `leave.employee` and `rooms.user`. A change of roles
closes the open sessions of that person: they sign in again. `rooms` signs in as the
rooms administrator with the initial password of the state directory — run it before the
sheet is handed out, or with `--ask-password` — because only a holder of `rooms.admin`
names the rooms administrator and adds rooms; the rooms administrator adds one more room
in the browser (checklist `04`).

Before D1 the administrator prints the date table and copies it into the overview:

```
python3 verify/acceptance/ph4/kit4.py dates <D1> ~/ubos-acceptance/people.json
```

It prints D1 … D4, every slot of the rooms checklists — **the pages show and take every
time in UTC**; the table gives Beijing time beside it — and the leave periods of
checklist `06`. All slots lie between 00:00 and 13:00 UTC, so a slot never crosses the end
of a UTC day (rule `same_day`).

## Parts 5d and 5e — the people in the browser (D1 afternoon to D3)

People work at `$U/app/` with the checklists `02` … `06`, tick and sign them; the signed
checklists are scanned into `verify/reports/ph4-5/people/`. What runs where:

| Scenario | Where | Note |
|---|---|---|
| SCN-701, -702, -703, -704, -706 | production, browser | checklists `02`, `03`, `04`, `05` |
| SCN-705 A1 (expiry at the start of the slot) | production, real time | a booking of the Boardroom submitted on D1 for 09:00 Beijing time of D2 and decided by nobody |
| SCN-705 steps 1 … 3 | production | **after BPA 1.0.1** (below); step 1 is by definition not a page: `decision.py`, the room manager types the password |
| SCN-705 A2 | not by people | what a package declares for a rejection cannot be made to fail from a page: the shipped tests of the Buk (`buks/rooms/v1.0/tests/`) and the conformance vectors of BPA 1.0.1 |
| SCN-707 steps 2 … 4 | production, browser | checklist `05`, with `03` |
| SCN-707 step 1, A3 | production; the code scan | parts 5a, 5b; `python3 verify/tools/package_scan.py --check` in `regen_all.sh` |
| SCN-707 A1, A2 | not on production | the revert: step 4, simulated host; an upgrade of `rooms`: no later version exists |
| SCN-601 … -604, -606 | production, browser | checklist `06`: the steps of the PH-3 checklists with new dates, most as sick leave (the annual balance of A1 is 5 after PH-3) |
| SCN-605 | production, real time | submitted on D1, escalates at 08:00 Beijing time of D4 |
| SCN-607, the full year | the acceptance instance | `verify/acceptance/ph3/run_demo.py` with the PH-4 binary (below) |
| SCN-608 | production | the upgrade 2.0 → 2.1 with a request pending across it (part 5a, checklist `06` section 1) |

### What waits for BPA 1.0.1 (PH-4 step 1, parts 2e and 3e)

The checklists mark these steps **【待 BPA 1.0.1】**; they are finalised after step 1:

- **SCN-705 steps 1 and 3** (FR-FLOW-047, FR-ROOMS-033): a decision that is rejected or
  withdrawn on the route of the pending change must reach the booking in the same step.
  Today the pending change ends and the booking stays `pending` without an open decision
  (finding RM-10): `decision.py` prints `NOT FOLLOWED` and ends with status 2 — the dry
  run records exactly this. **Do not run `decision.py reject` on production before the
  release with BPA 1.0.1.** The buttons **Reject** and **Withdraw** of the inbox call the
  ports of the booking until then (`ui.approval`, DEC-135); whether they keep doing so or
  take the route of the pending change is decided in part 3e, and the wording of
  checklist `03` section 4 and `05` section 4 follows it.
- **`leave` 2.1** is released once, after its second batch (part 2e: an expired last
  level, the recorded approver after a reassignment). `leave-upgrade` installs whatever
  `buks/leave/dist/leave-2.1.0.buk` is; when 2e adds something to migrate, the subcommand
  gains that step, and checklist `06` the checks of the new behaviour.
- **`rooms` 1.0** is released after part 3e; its archive root changes until then. Who
  approved a booking and when moves from the history to the fields `decided_by` and
  `decided_at` (DEC-139 item 6): checklist `02` step 3.3 reads the history today.
- **The demonstrations**: `buks/rooms/demo/run.py` runs with `--port-ends` until 3e, and
  the leave demonstration installs 2.1 from part 2e on; the regression suites `rooms-demo`
  and `leave-demo` follow.

## The acceptance instance (SCN-607 and the demonstrations)

The `production` preset has no test clock. As in PH-3 (DEC-131; UBS-PH-4 §7.5) the
scenarios that need another clock run on an acceptance instance on the same host: the
installed binary — now the PH-4 release — on a database and a role of its own. The runner
is the one of the PH-3 kit, with the reports of PH-4 as its output directory; its reports
carry the name of the PH-3 kit:

```
D="python3 verify/acceptance/ph3/run_demo.py --key $K --out verify/reports/ph4-5/demo"
$D demo                                    # the leave year on the PH-4 binary: 97 of 97 checks
$D browser-start                           # HR does SCN-607 by checklists/05-hr-zh.md of PH-3
$D clock 2027-12-31T23:55:00.000000Z
$D browser-stop
```

Both demonstrations on ONE Server — the leave year and the rooms week, interleaved
(MET-OPS-024) — on a database of the host the operator made for it and drops afterwards:

```
PGPASSWORD=… python3 verify/ops/ph4-4/together.py --binary /usr/local/bin/ubos-server --forge <forge> \
    --database "host=127.0.0.1 user=<role> dbname=<database>" --report verify/reports/ph4-5/demo/together.json
```

## Part 5f — the regression and the traceability (EXIT-4-11)

EXIT-4-11: every PH-4 Must requirement is covered by passing verification items, and all
earlier suites pass. Both are run on the commit of the release (the build machine or the
host; hours of machine time):

```
bash docs/tools/regen_all.sh                                     # errors: 0, 0 warnings, 0 Must gaps
python3 verify/regression/run.py --phases 0,1,2,3 --profile release \
    --database "host=127.0.0.1 user=<role> dbname=<database>" --out verify/reports/ph4-5/regression
```

`--phases 0,1,2,3` is the regression of PH-1 … PH-3 the criterion asks for (VER-INSP-9502
of PH-3, run again on the PH-4 release: the vectors of BPA 1.0 stay in the run, UBS-PH-4
§7.6). `verify/regression/run.py` also knows the suites of PH-4 that run on one machine —
`rooms-build`, `rooms-demo`, `several-roles`, `ops-two-buks` (`verify/ops/ph4-4/run.py`) —
under phase 4: `--phases 0,1,2,3,4` runs them in the same report. They are the evidence
of EXIT-4-18 and EXIT-4-19 run again on the release, not part of the regression of
EXIT-4-11; from PH-5 on they belong to it.

## The reports back

1. Check every signature:
   `python3 verify/acceptance/ph4/kit4.py check verify/reports/ph4-5/*/*.json`.
2. Fill and sign `verify/reports/ph4-5/acceptance-record.md`; it lists the evidence file
   of every criterion and counts MET-QUAL-026.
3. Commit `verify/reports/ph4-5/` (reports, scanned checklists, the record). The runner
   key, `~/ubos-acceptance/` and every password stay on the host.

## The dry run

```
git worktree add /tmp/ph3-build 75c814d && (cd /tmp/ph3-build && cargo build --locked -p ubos-node --bin ubos-server)
cargo build --locked -p ubos-forge -p ubos-node && (cd clients/web && npm ci && npm run build)
bash buks/leave/build.sh && bash buks/rooms/build.sh
python3 verify/acceptance/ph4/dry_run.py --old-binary /tmp/ph3-build/target/debug/ubos-server
```

It makes the deployment the PH-3 acceptance leaves behind on a simulated host — the node
of the **PH-3 acceptance build** `75c814d` installed by the guide, the PH-3 kit's own
set-up, `leave` 2.0, a request approved and one pending — and then runs this kit against
it as the owner will: `baseline`, `release` (to the build of the working tree, with its
web client), `leave-upgrade`, `point`, `install`, `point`, `people`, `rooms`, `compare`,
`status`; the steps of the people's checklists through the API (SCN-701 … -704, -706,
-707, and the leave request that was pending across the upgrade approved under 2.1 in
the inbox that also holds a room decision); `decision.py` (recorded, not a pass condition
before BPA 1.0.1); `drill`; the list of the regression runner. Its outputs are in
`verify/reports/ph4-5/dry-run/`; every report there is marked `simulated` and is **not
acceptance evidence**. It takes about four minutes.

Not rehearsed: the people's checklists step by step in a browser (PH-3 did that as a
rehearsal of its own, `verify/reports/ph3-8/rehearsal/`). The wording of the rooms
checklists follows the browser run of step 4 (`verify/ops/ph4-4/web.mjs`, 38 checks) and
the pages of part 3d (`verify/reports/ph4-3d/`); a rehearsal with Playwright is due
before the acceptance, after part 3e.

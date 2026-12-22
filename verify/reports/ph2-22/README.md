# PH-2 step 22 — the `leave` Buk and its demonstration (DEC-111)

| Item | Value |
|---|---|
| Scope | Parts 22a–22d of DEC-111: the `leave` Buk 1.0 and 1.1 as Forge projects (22a); generic kernel and Server items a Buk demonstration needs (22b); the demonstration of the sample year 2027 through the API, in memory and on PostgreSQL (22c); this report and the records (22d). |
| Changed | `buks/leave/` (`v1.0/`, `v1.1/`, `build.sh`, `keys/`, `demo/run.py`, `README.md`); `crates/` in 22b only: `ubos-dvm` (`packages.rs`, `stateful.rs`, `ubtp.rs`, `tests/packages.rs`), `ubos-forge` (`main.rs`, `pack.rs`), `ubos-node` (new module `buks.rs`; `server.rs`, `lib.rs`), `ubos-store` (migration 0030 `process_members`; `kernel.rs`, `pg.rs`); `verify/scenarios/server/scn_packages.py`; CI. |
| Execution | AI sessions in separate worktrees, merged by the coordinating session: 22a and 22b in parallel from `91e69c8`, then 22c, then 22d. Commits `3c41217`…`272882b` (22a), `b2109ca`, `c5dd53c` (22b), merges `772424c` and `cb50e5b`, `7a1ff94` (22c), and the commit of 22d with this report. |
| Environment | development workstation (linux x86_64), PostgreSQL 16; 2026-12-22 |
| Part notes | `buks/leave/README.md` (the Buk, how it uses the kernel, the requirements table, findings LV-1…LV-15); `22b-kernel-server.md` (findings SV-1…SV-9); `22c-demo.md` (findings DM-1…DM-9); run reports in `runs/` |

## 1. What was built

| Part | Items | Built |
|---|---|---|
| 22a | FR-LEAVE-011…052; SCN-601…608 | `buks/leave/v1.0` and `v1.1`, two Forge projects: ten classes (departments, employees, leave types, policy, leave year, request, action log, balance, the ledger `LeaveEntry` in days with double entry, the decision-table subclass), host-tier logic with L1 expressions, the lifecycle `leave-request`, the decision tables `leave-approver-ladder` and `leave-approval-levels`, the business calendar `leave`, the workflow `leave-escalation` with a `due` timer, the projection `leave-balance`, the job targets `LeaveYear.grant` and `LeaveYear.close`, seed data and tests. Version 1.1 adds `reason_code` to `LeaveRequest` with a `default` lens and the port `request_leave_with_reason`. `build.sh` checks, tests, packs, signs and verifies both versions and verifies 1.1 as the upgrade of 1.0; the build is reproducible. No crate was changed. |
| 22b | IF-DVM-073 (new), IF-DVM-070, IF-FRG-010 (changed); IF-NOD-067, -068, -069 (new); VER-CONF-8425…8428 (new); DEC-109 items 5 and 10 | The explicit signer of `buk_verify` and `forge verify --key --did [--verifier] [--l2]` (FG-3, PK-11, FG-12): a record is signed by a verifier with a DID of its own, which a VAE trusts with the role `verifier`; a host no longer admits the public key of the conformance convention. The process record on PostgreSQL keeps every member (`process_record.members`, migration 0030; K11-13, RP-4, B-10, E-5 closed). Package routes of the operator API: trust, verify, install and upgrade, remove, configure, list, item, origin (`crates/ubos-node/src/buks.rs`). `run` on the test clock and `POST clock/run`: the due work of an instant is applied before the request returns. The Protocol read (UBTP and the REST facade) gives a body in the current schema version (SV-1); nine registered error codes got their HTTP status (SV-2); the memory preset makes a node key per VAE (SV-3). The scenario `scn_packages.py` exercises all of it with a neutral Buk `acme.gadgets`. |
| 22c | VER-SCN-2300; EXIT-2-21 | `buks/leave/demo/run.py`: one command starts a `dev`-preset Server, trusts publisher and verifier, installs 1.0.0 through its plan and a change set approved by a second administrator, loads Harbor Lane Studio, goes through 2027 day by day on the test clock with the 45 requests and their 53 actions as the 12 employees, upgrades to 1.1.0 on 2027-07-01, lets the grant and close jobs run at their slots, closes the period, and compares requests, ledger entries and balances with `buks/leave/sample/expected-*.csv`. HTTP only (operator routes and UBTP); Python standard library only. CI runs `build.sh` and the demonstration on both backends. No crate and no file of `v1.0`, `v1.1` was changed. |
| 22d | — | This report, the owner report `docs/reports/ph2-step22-report-zh.md`, the records. No code. |

At the merge of 22a and 22b the coordinating session changed `buks/leave/build.sh` (commit
`cb50e5b`, 8 lines): `forge verify` is called with `--did did:web:verifier.leave.ubos.example
--verifier dist/verifier.json`, because since 22b `--key` and `--did` go together.

## 2. Results

| Check | Result |
|---|---|
| `forge test`, version 1.0 and 1.1 (`build.sh`) | 12 of 12 and 14 of 14 tests pass |
| `forge verify`, both versions | the ten checks of STD-PKG-050 pass; records signed by `did:web:verifier.leave.ubos.example` |
| `forge verify --previous` (1.1 over 1.0) | verified: lens, logic and scenarios after the upgrade |
| Archive roots (reproducible) | 1.0.0 `sha256:ea84858599f72e5b8db7d9f553315ecaf4dcd18b3f4325fa9fd7f149457de809`; 1.1.0 `sha256:d7873dbfccd90553d561728104c9cd86e2e09c20ca6529c95f388cae17c93c43` |
| Workspace tests (`cargo test --workspace`) after 22b | 293 pass in memory and 293 on PostgreSQL 16; 0 failures (292 at the end of step 7) |
| Conformance test, the claim on BPA 1.0-rc11 | 0 failures in the claimed set on both backends |
| Every vector file, every profile (`runs/22b-memory.json`, `22b-postgres.json`) | 2,564 files: 2,382 pass, 80 fail, 102 not applicable on each backend; **the outcome of every file is identical on the two backends** (step 7: one difference, VER-CONF-2841, now passing on both). The 80 failures are outside the claim (PH-3 clauses), as in step 7 |
| `scn_packages.py` (`runs/22b-scn-packages-*.json`) | 46 checks on each backend, 0 failed |
| `scn_server.py`; `ops_suite.py` | 19 of 19; 33 of 33 |
| `cargo fmt --all --check`, `cargo clippy … -D warnings`, `check_deps.py` (after 22b; no crate changed since) | clean; 0 errors |

The demonstration (`runs/22c-memory.json`, `22c-postgres.json`):

| | Memory | PostgreSQL 16 |
|---|---|---|
| Checks | 53 of 53 | 53 of 53 |
| Requests equal to `expected-requests.csv` | 45 of 45 | 45 of 45 |
| Ledger entries equal to `expected-ledger.csv` | 90 of 90 | 90 of 90 |
| Balance rows equal to `expected-balances.csv` | 24 of 24 | 24 of 24 |
| Requests | 32 approved, 4 rejected, 6 refused, 3 cancelled | the same |
| Escalations; refusals checked with their codes; workflows | 5; 10; 39 | the same |
| API calls; clock steps; schedule slots | 1,058; 368; 4 | 1,058; 368; 4 |
| Run time | 47 s | 128 s |

The outcomes are identical on the two backends. A negative run (two expected values changed
by hand, then restored) printed the two differing rows and ended with status 1.

How to run:

```
bash buks/leave/build.sh                                          # both versions and the upgrade
python3 buks/leave/demo/run.py --report out.json                  # in memory
PGPASSWORD=… python3 buks/leave/demo/run.py --backend postgres \
    --database "host=127.0.0.1 user=<role> dbname=<database>" --report out.json
```

`--keep` leaves the Server up with the sign-in data printed. On PostgreSQL the role must be
able to create the role `ubos_app` and the tenant; the connection string holds no password
(SV-9).

## 3. EXIT-2-21

| Part of the criterion | State after step 22 | Evidence |
|---|---|---|
| The `leave` Buk is verified by Forge | met | `build.sh`: both records and the upgrade record; VER-CONF-8425 |
| Installed, and upgraded with a lens | met on both backends, through the Server | demonstration steps "installation" and "2027-07-01"; R001…R020, written under 1.0, read `reason_code: none` over REST and UBTP |
| SCN-601 … SCN-608 pass on PostgreSQL | met through the 45 requests of the sample year, each of which names its scenario (`requests-2027.json`, column `scenario`); SCN-601…607 are also `forge test` tests in memory | `runs/22c-postgres.json`; a table per scenario can be derived from the report at step 23 |
| The leave balances equal the expected results (MET-BIZ-006) | met: 0 of 24 balance rows, 0 of 45 request outcomes and 0 of 90 ledger entries differ | `runs/22c-*.json` |
| 0 lines of leave-specific kernel code (MET-BIZ-005) | met by the evidence of §4; the inspection record is not written yet | §4; VER-INSP-0002 at step 23 |

**EXIT-2-21 is met in substance.** It is formally decided at the acceptance of step 23, which
reruns the demonstration on both backends with the release build, reruns the conformance
runs, and writes the inspection record of VER-INSP-0002.

EXIT-2-20: the wider criterion of VER-CONF-8421 that step 7 missed by one file — identical
outcomes for every vector file — is met since 22b (VER-CONF-8426); it is rerun at step 23.

RSK-028 (a leave requirement that cannot be written with kernel features alone) did not
occur: every requirement is built. Fifteen of them needed a workaround inside the Buk
(LV-1…LV-15), none a kernel change, and none a standard change before the demonstration
(DEC-109 item 9: 1.0-rc12 stays with PH-3).

What the demonstration does **not** show — to be stated in the acceptance record:

- **Kernel approvals.** The approval steps, the current approver, the escalation and the two
  segregation-of-duties refusals are logic of the Buk's ports, not the approval rules of the
  kernel (LV-5). The kernel's maker-checker is shown on the change sets of the installation
  and of the upgrade only.
- **Access control by policy.** Principals of the `dev` preset are unrestricted; the
  permissions the ports name are not exercised (DM-7). The refusals shown are business rules
  of the Buk.
- **The ledger as the only holder of the balance.** Logic cannot read a ledger balance
  (LV-10), so the Buk keeps `LeaveBalance` objects beside the ledger; the demonstration
  compares the two at every month end and they agree.
- **Lensed lists.** After the upgrade a single read is lensed; `query` and the REST list give
  stored bodies (DM-5, the known LN-3).

## 4. Purity: no leave-specific code in `crates/`

Evidence from the repository (`91e69c8` is the commit before step 22; `c5dd53c` the end of
22b; `7a1ff94` the end of 22c):

| Command | Result |
|---|---|
| `git diff --stat 91e69c8 272882b -- crates` (22a) | empty: 27 files changed, all under `buks/leave/` |
| `git diff --stat c5dd53c 7a1ff94 -- crates` (the merges and 22c) | empty |
| `git diff --stat 91e69c8 7a1ff94 -- crates` (the whole step) | 12 files, 776 insertions, 43 deletions — the 12 files of 22b listed in the header |
| the added lines of that diff searched for `leave`, `employee`, `department`, `manager`, `entitlement`, `carry-over`, `holiday` (any case) | 0 lines |
| `crates/` searched for the names of the Buk (`LeaveType`, `LeaveRequest`, `LeaveYear`, `LeaveBalance`, `LeaveEntry`, `LeavePolicy`, `LeaveAction`, `reason_code`, `request_leave`, `Harbor Lane`) | 1 line: a doc comment of `crates/ubos-forge/src/pack.rs` that gives `LeaveRequest` → `leave-request` as an example of a path segment (step 7d, `ab6bf26`) |

The changes of 22b are generic: each is a feature of the kernel, of Forge or of the Server
for any Buk, specified by an interface item and verified without the `leave` Buk.

| Change of 22b | Generic because | Specified and verified by |
|---|---|---|
| `signer` of `buk_verify`; `convention_verifier`; `forge verify --key --did --verifier --l2` | any verifier, any Buk; decided before the Buk existed (DEC-109 item 5, FG-3, PK-11, FG-12) | IF-DVM-073, IF-FRG-010; VER-CONF-8425 |
| `process_record.members`, migration 0030 | every process record; closes findings of steps 4, 6 and 7 (DEC-109 item 10) | UBS-DVM data design; VER-CONF-8426 |
| package routes of the Server (`buks.rs`) | any archive; the scenario uses `acme.gadgets` | IF-NOD-067, -068; VER-CONF-8427 |
| `run` of the test clock, `POST clock/run` | any due work of a VAE: timers, schedules, outbox, jobs | IF-NOD-069; VER-CONF-8428 |
| lens on the Protocol read (`ubtp.rs`) | STD-CLS-061 as written, for every class (SV-1) | DSN-DVM-122 (phase note); VER-CONF-8427 step 4 |
| HTTP status of nine registered codes; node key of the memory preset | the error registry of STD-ERR-002; every memory Server (SV-2, SV-3) | `22b-kernel-server.md` §6 |

Two observations for the inspection: the Forge end-to-end test of step 7d
(`crates/ubos-forge/tests/buk.rs`) names its scaffolded test Buk `acme.leave` — a test
fixture with an `Item` class, written before the `leave` Buk and outside the scope of the
scan (VER-INSP-0002 scans outside tests and fixtures); and the doc comment named above. A
rename of both to a neutral name at step 23 would make the scan return nothing at all.

**The formal inspection (VER-INSP-0002: the identifier scan of the kernel crates and the
review of every PH-2 kernel change) and its record belong to step 23.**

## 5. Findings

33 findings: LV-1…LV-15 (22a), SV-1…SV-9 (22b), DM-1…DM-9 (22c). Their full text is in the
part notes. None blocked the Buk or the demonstration. Severity: **High** — a Buk author
cannot express an ordinary need and the workaround weakens what the platform promises;
**Medium** — a workaround exists and costs duplication or a weaker guarantee; **Low** —
convenience or documentation. SV findings had no severity in their note; it is given here.

Targets: **step 23** (acceptance); **next RC** — BPA 1.0-rc12, which by DEC-109 item 9 opens
with PH-3; **PH-3** (kernel, Server or Forge work without a clause change); "—" nothing
remains. "next RC; PH-3" means the clause first, then the implementation. Overlapping
findings are merged into one row, the earlier findings of step 7 named.

### 5.1 Packages, verification and scenarios

| ID | Severity | Finding | Recommendation | Target |
|---|---|---|---|---|
| LV-1 | High | The scenarios a Buk ships run at every installation and upgrade on a sandbox of the target VAE, with its data and at its date, and a failure refuses the installation. A scenario has one principal, no clock, no reference to an earlier step and no update. A business flow with dates or several actors cannot be shipped; SCN-601…607 are therefore tests that are not shipped. | Run shipped scenarios on an isolated sandbox with a clock of their own (an empty sandbox or a declared fixture); scenario members `clock`, a principal per step, labels with references between steps; resolve URIs in the `read` step of `forge test`. | **owner decision**; next RC (STD-PKG-003, -020, -050); PH-3 |
| DM-1 | Medium | The verification record names neither the previous version nor the dependencies: the record of a fresh installation and the record of an upgrade are the same document (`leave-1.1.0.verification.json` and `…upgrade.verification.json` are equal byte for byte). A protected line admits an upgrade with a record made without the installed version. | Members `previous_root` and `dependency_roots` in `DAT-PkgVerification`; an upgrade on a protected line checks `previous_root` against the installed archive root. A precondition of production use, with PK-5 (STD-PKG-051, PH-3 by DEC-109 item 3). | **owner decision**; next RC; PH-3 |
| LV-2 | Medium | Canonical URIs carry the authority of the VAE (the lifecycle of a class, the calendar in an expression, seed references): a Buk is built for one authority (`acme`). | An authority-relative URI form that a VAE resolves to itself. | **owner decision**; next RC (STD-ADDR); PH-3 |
| LV-3 (FG-2, FG-7) | Medium | The fixture of `forge test` loads the seed on `main` and does not install the archive: `sheets/` objects are missing and a seed of a configuration class is refused; a lifecycle and a workflow definition must be of exactly the classes `Lifecycle` and `WorkflowDefinition`. The Buk declares its lifecycle and its workflow a second time for the tests. | Build the fixture of `forge test` by installing the packed archive — the disposition FG-2 and FG-7 already have (PH-3, DEC-109 item 11); a subclass of a genesis configuration class is found where the class is. | PH-3 |
| LV-9 | Medium | Every change of a class declaration needs the next schema version, and a new optional parameter of a port is classified `breaking`; `forge verify` reports the first without its message. Version 1.1 adds a second port instead. | Classify an added optional parameter as compatible (STD-CLS-050); carry the message of an error into the findings of `forge verify`. | next RC; PH-3 (Forge) |
| LV-13 | Low | `Schedule` and `Subscription` are classes of the node, not of BPA: a Buk cannot ship a schedule; the demonstration creates them. | A schedule as an item kind of a Buk. With DM-2. | next RC (STD-PKG-003); PH-3 |
| LV-15 (FG-12) | Low | L2 has no date or calendar function, so the logic is host tier. The second half — L2 not enabled in `forge verify` — is closed by 22b (`--l2`). | Date and calendar functions in L2. | next RC |
| SV-6 | Low | No UBTP request kind for the package operations; the routes are operator routes of the Server. Open point of 7a. | Define the protocol binding with the grants of a package operation (PK-12). | next RC; PH-3 |
| SV-3 | Medium | The node of a memory Server kept the public convention key. | **Fixed in 22b**: a key per opened VAE. | — |
| SV-7 | Low | The maker of a staging cannot approve its change set: a demonstration needs two administrators. | By design (STD-VER-021); documented. | — |

### 5.2 Logic, workflow and schedule expressiveness

| ID | Severity | Finding | Recommendation | Target |
|---|---|---|---|---|
| LV-5 | Medium | The kernel's approval rules name constant principals or roles: an approver derived from the data of the object (the manager of the requester) cannot be named, a pending change cannot be reassigned, a guard has no `ctx.principal`. The Buk's approvals are logic of its ports. | An approver expression over `this`; reassignment of a pending change; `ctx.principal` in guards. Without it no business package can use the approvals of step 4 for a line-manager rule. | **owner decision**; next RC (STD-LGS-041…043); PH-3 |
| LV-10 | Medium | Logic cannot read a ledger balance. The Buk keeps `LeaveBalance` objects and writes them in the commit of every posting; a second copy of the balance. | An instruction that reads the balance of a ledger key (a projection read). | **owner decision**; next RC (STD-ISA); PH-3 |
| LV-6 | Medium | A workflow action names a constant target, so an instance cannot act on the object it was started for; logic cannot start a workflow (submission and the start of the escalation are two calls); an action runs as the starter. | `target` as an expression over the variables of the instance; an instruction that starts a workflow in the commit of the process. | **owner decision**; next RC (STD-TXN-090, -091); PH-3 |
| DM-2 | Low | The same shape for schedules: the target is one constant object with constant parameters, so every leave year needs its own two schedules, and the schedule of 2027 fires again in 2028 (harmless: the ports are idempotent). | Parameters of a schedule target as expressions over the slot. With LV-6 and LV-13. | **owner decision** (with DM-3); PH-3 |
| DM-3 | Low | The year-end close is two calls: the job runs the port `close`, and an operator calls `close_period`, which neither a port nor a schedule can call. | An instruction or a schedule target for `close_period`. | **owner decision** (with DM-2); next RC; PH-3 |
| LV-7 | Medium | An asset cannot call its own functions (`unbounded_recursion` for any `run.logic` on the own asset; an import needs a pinned version hash Forge does not write). The posting and the action log are repeated in the functions. | A call statement for functions of the same asset; Forge pins the imports between the assets of a project. | **owner decision** (with LV-6); next RC; PH-3 (Forge) |
| LV-8 | Medium | In a host program the parameters of a port and the fields returned by `read.get` are untyped: a date is text and L1 has no conversion. | Type the parameters from the port declaration and the fields from the class; `date(text)`. | next RC; PH-3 |
| LV-4 (DM-8) | Low | `read.get` gives no slug or URI, and inside a commit no pending version: a program cannot write a `reference` to an object it read, and the result of `request_leave` carries no slug. | `uri` and the pending version in the result of `read.get`. | next RC; PH-3 |
| LV-11 (DM-6) | Low | `fail` takes a constant message and no details; the error body carries the code twice and `details` as a string, where a kernel refusal has a map. | `message` as an expression and `details` as a map (`{reason}`) in both cases. | next RC |
| LV-14 | Low | Small gaps: no list concatenation and no map literal in L1; an integer becomes a decimal only through `round(x, 0)`; `ledger_key` is not copied into the body; `advance` of `forge test` fires no workflow timers; the fixture of a test starts at the clock of the previous test; a subset match compares lists in full. | The L1 functions in the next RC; the Forge points with LV-3. | next RC; PH-3 |

### 5.3 Reads, ledger and schema versions

| ID | Severity | Finding | Recommendation | Target |
|---|---|---|---|---|
| DM-5 (LN-3) | Medium | After the upgrade the single read is lensed, but `query` and the REST list give stored bodies: a query on `reason_code == "none"` finds 2 of 22 requests. | Already decided (DEC-109 item 2): the clause in the next RC, the kernel in PH-3. State the limit in the acceptance record. | step 23 (statement); next RC; PH-3 |
| SV-1 | Medium | A `read` over UBTP and over the REST facade gave the stored body; the lens ran in the in-process read only. | **Fixed in 22b** for the Protocol read; the other reads are DM-5. | — |
| DM-4 | Low | A ledger is read one key at a time; no read gives all entries of a ledger class in posting order, and `query {from: LeaveEntry}` answers an empty list without an error. | A `ledger` read without a key, ordered by commit; until then a clear error for a query over a ledger class. | next RC; PH-3 |
| DM-9 | Low | `schema_version` is an input of the adapter operation `read` only; UBTP refuses the selector and the REST facade ignores it. The stored form of an old request cannot be shown over the API. | A selector `schema_version` of the Protocol read. | next RC; PH-3 |

### 5.4 Access control

| ID | Severity | Finding | Recommendation | Target |
|---|---|---|---|---|
| DM-7 (PK-12, LV-12) | Medium | A principal created without `grants` is unrestricted in the `dev` preset: the permissions the ports name are not exercised (an employee could run the grant and name himself HR approver). And the writes of a port's logic are authorised as writes of the caller: a policy cannot allow the writes of a class only through its ports, so whoever may approve can also write the working fields of a request directly. | Grants computed from the policy set, as decided for the package operations (DEC-109 item 4), for every principal of the Server; a context member that names the port and asset a write comes from, usable in policy conditions. State in the acceptance record that access control by policy is not part of the demonstration. | **owner decision**; step 23 (statement); next RC (STD-CTX, the context member); PH-3 |

### 5.5 Server and test clock

| ID | Severity | Finding | Recommendation | Target |
|---|---|---|---|---|
| SV-2 | Low | Nine registered codes had no HTTP status and answered 500. | **Fixed in 22b.** | — |
| SV-4 | Low | The test clock is one per process; the job backoff, sessions and leases keep the system clock, so a failed job attempt is not retried by advancing the clock. | Keep for the `dev` preset; stated in IF-NOD-069. | — |
| SV-5 | Low | The first evaluation of a schedule fires nothing, and a slot more than 60 s old is a misfire: a script sets the clock to the slot. | Keep; documented. | — |
| SV-8 | Low | `clock.set` accepts only the canonical instant with microseconds. | Accept RFC 3339 in general. | PH-3 |
| SV-9 | Low | A connection string with an inline password is refused; a script passes `PGPASSWORD`. | By design; documented. | — |

### 5.6 Summary by target

| Target | Findings |
|---|---|
| Fixed in step 22, or kept by design | SV-1, SV-2, SV-3, SV-4, SV-5, SV-7, SV-9; the half of LV-15 that was FG-12 |
| Step 23 | statements in the acceptance record: DM-5, DM-7, LV-5, LV-10 (§3); the inspection of §4 |
| Next RC (1.0-rc12, opens with PH-3) and then PH-3 | LV-1, LV-2, LV-4 with DM-8, LV-5, LV-6, LV-7, LV-8, LV-9, LV-10, LV-11 with DM-6, LV-13, LV-14, LV-15, DM-1, DM-3, DM-4, DM-5, DM-9, SV-6, the context member of DM-7 |
| PH-3 only | LV-3, DM-2, DM-7 (grants), SV-8 |

Findings of step 7 closed by step 22: FG-3, PK-11, FG-12, K11-13 (with RP-4, B-10, E-5), the
open point "no Server route for the package operations" of 7c. Step 7 proposed four more
small changes for step 22 — FG-6, FG-11, K11-3 (message), K11-4; DEC-111 did not take them
into the step and they stay open for PH-3.

## 6. Open items

- **Owner decisions**, each with the recommendation of §5; the Chinese summary is
  `docs/reports/ph2-step22-report-zh.md` §4.
  1. LV-1 — shipped scenarios run on an isolated sandbox with a clock of their own: next RC, PH-3.
  2. DM-1 — the verification record names the previous version and the dependencies: next RC, PH-3; a precondition of production use.
  3. LV-5 — approvers derived from data, reassignment and `ctx.principal` in the kernel's approvals: next RC, PH-3.
  4. LV-10 — an instruction that reads a ledger balance: next RC, PH-3.
  5. LV-6 with LV-7 and LV-8 — workflow targets as expressions, starting a workflow from logic, calls within an asset, typed parameters: next RC, PH-3.
  6. DM-2 with DM-3 and LV-13 — schedule parameters over the slot, `close_period` callable from logic or a schedule, schedules shipped by a Buk: next RC, PH-3.
  7. LV-2 — authority-relative URIs: next RC, PH-3.
  8. DM-7 with PK-12 and LV-12 — permissions: grants from the policy set and the port as a policy condition in PH-3; the `dev` preset stays unrestricted in PH-2.
  9. Whether any finding must be fixed before the acceptance of PH-2. Recommended: **none**. No finding changes a result of the demonstration; every one has a workaround in the Buk; the exit criteria do not name the features concerned. All go to 1.0-rc12 or PH-3, and the acceptance record states the four limits of §3.
  10. The other findings keep the targets of §5.
- **FG-6, FG-11, K11-3 (message), K11-4** of step 7 were proposed for step 22 and are not
  done; recommended target PH-3 (none is used by the demonstration).
- **Step 23** reruns the demonstration (release build, both backends) and the conformance
  runs, derives the result per scenario SCN-601…608, writes the inspection record of
  VER-INSP-0002, and runs the traceability and PH-1 regression checks (EXIT-2-15, -20, -21).
- **Tag.** `bpa-v1.0.0-rc11` is still to be signed by the owner (DEC-107).
- **Next.** Step 23 (acceptance); its plan goes to the owner first.

**Owner decision (2026-12-22, DEC-112).** The default suggestions of the step report were confirmed.

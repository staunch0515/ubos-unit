# PH-2 step 5 — decision tables and rule operations (DEC-103)

| Item | Value |
|---|---|
| Scope | Parts 5a–5e of DEC-103 on the frozen BPA 1.0-rc9: decision tables (5a); rule attachments with effective periods (5b); simulation of rule changes, impact and `forge simulate` (5c); rule tests and coverage gating merges, and change-set approvals on the approval path of step 4c (5d, finding C-8 of DEC-102); the conformance runs, this report and the records (5e). No release candidate was opened: clause findings go into the candidate of step 6. |
| Crates | `ubos-rules` (`table`), `ubos-model` (genesis class `DecisionTable`), `ubos-flow`, `ubos-runtime` (`run.decision`), `ubos-version` (merge), `ubos-forge` (`simulate`); kernel modules `crates/ubos-dvm/src/{tables,attachments,simulation,rule_tests}.rs` and changes in `approvals.rs`, `versioning.rs`, `pending.rs`. No store migration. No finance vocabulary in non-test kernel code (EXIT-2-04). |
| Execution | AI sessions in separate worktrees, merged by the coordinating session: 5a first; 5b and 5c in parallel; 5d after 5b; one session for 5e. Commits `33d19f2` (5a), `feeacdd` (5c), `7fe4ecd` (5b), `83c8187` (5d), and the closing commit with this report. |
| Environment | development workstation (4 vCPU, linux x86_64), PostgreSQL 16; tests in debug build, the conformance runs in release build; 2026-12-18 |

## 1. What was built

| Part | Items | Built |
|---|---|---|
| 5a | STD-LGS-040, STD-ISA-053; DSN-DVM-722, -723; FR-RULE-041…043; IF-DVM-019 (new) | Decision tables. `ubos-rules::table`: the compiler of `DAT-DecisionTable`, the hit policies unique, first, priority and collect (sum, min, max, count), `RULE.NO_MATCH` and `RULE.MULTIPLE_MATCH` with the input values in the details, the authoring check for gaps and overlaps with example input tuples, a cache of compiled tables by version. Genesis class `DecisionTable` below `ConfigAsset`. Kernel (`tables.rs`): the version of a table at the coordinates of a read, `decide_table`, the declaration check at the commit (a malformed table is refused, gaps and overlaps are warnings), the instruction `run.decision` with the versions evaluated listed in `rule_binding.tables`, also through a deferred commit. Operations `decide_table` and `check_table`. |
| 5b | DSN-DVM-710; FR-RULE-061…063; IF-DVM-048 (new) | Rule attachments (`attachments.rs`). An attachment is a Definition object of the platform class `RuleAttachment` (`ubos.platform`, below `ConfigAsset`, declared in a VAE on first use; no migration) that names a governance sheet or a decision table. Its period is the valid time of the object, in dates; detaching ends the period and keeps the history; its scope is `{vaes, branch_kinds, classes}`. A sheet named by an attachment applies only through an attachment in force at `asof` whose scope includes the context (cascade, commit enforcement, decisions, validation); an attached table is evaluated through its attachment, which may pin a version. A rule without attachments behaves as BPA 1.0-rc9 says. The rule binding of a commit lists `attachments` next to `sheets` and `tables`. The end of a period emits `RuleAttachmentEnded`, with the commit or by a store timer fired on the tick; a future start emits `BecameEffective`. Operations `attach_rule`, `detach_rule`, `attachments`, `rule_scope`. |
| 5c | STD-LGS-044; DSN-DVM-760…763; FR-RULE-071…074; FR-DEV-041, -042; DSN-FRG-205; IF-DVM-036 (revised), IF-DVM-039, IF-FRG-006 (new) | Simulation (`simulation.rs`). `simulate` selects the recorded port calls of a target branch in a window of days, optionally by port, and re-runs them in commit order up to a budget (processes, optionally metered units) in the `simulation` profile, each on a sandbox branch made from the target as of just before the historical commit, with the rules of a source branch (sheets, property declarations, tables, attachments, and further classes named as `candidates`, such as logic). Outcomes are compared with the actual ones; a budget that ends first gives partial results with coverage. No effect leaves a simulation: effects stay in the journal of the re-run, timers of the sandbox branches are removed, observations and connector and model calls are served from the recorded journal. The run is an object of the genesis System class `SimulationRun`, linked from the change set it names; the simulation is a `job` process with the re-runs as children. `simulation_diff` reports what a re-run wrote differently; `rule_impact` counts by class the current objects whose effective declarations change. `forge simulate` runs this for a VAE of a PostgreSQL database. |
| 5d | DSN-DVM-764, -740; FR-RULE-081…083; FR-FLOW-046; IF-DVM-049 (new) | Rule tests (`rule_tests.rs`): platform class `RuleTest` (`ubos.platform`, below `ConfigAsset`) with the kinds `declarations`, `decision`, `validation`, `table` and `call`, attached to sheets, tables or attachments; `rule_tests` runs the tests of a branch, or of the merged state of a source and a target, on sandbox branches in the `simulation` profile and reports coverage of sheet blocks, table rows, attachments and class validations (`ubos_rules::Hits`). A merge into a protected branch that changes a rule object runs every live test of the merged state and fails with `RULE.TESTS_FAILED` listing the failed tests; the merge commit records the run. Change-set approvals (finding C-8): where the sheets of the target declare requirements for the class `ChangeSet`, the approvals follow STD-LGS-041…043 on the path of step 4c, with approval tasks and the evidence `approvals: [{change_set_id, preview, approvers}]` on the merge commit; without a declaration the behaviour of BPA 1.0-rc9 stays. Also: merges check the attachments they write and write the timers of their period ends (M-8); the candidates of a simulation keep their valid-time segments on the sandbox (S5-3). |
| 5e | STD-LGS-040, STD-ISA-053, STD-LGS-044 | The conformance test claims the three clauses; the runs of every vector in memory and on PostgreSQL; the two findings checked in §3.6; specification notes, interface entries, verification items VER-CONF-8413…8416 and the records. |

## 2. Verification

| Check | Result |
|---|---|
| Conformance test (`cargo test -p ubos-forge --test conformance`, release in implementation 1.0-rc9) | 1,912 claimed vectors run, all pass (1,881 at the end of step 4). Clauses added to the claim: STD-LGS-040 (22 vectors), STD-ISA-053 (3), STD-LGS-044 (6) |
| Every vector, every profile, release build (`forge conform --profiles Core,Bitemporal,Ledger,Proof,Governance,Protocol`, memory and PostgreSQL 16) | 2,174 vectors on each backend: 1,914 pass, 131 fail, 129 not applicable; **identical outcomes on both backends, 0 failures among the 1,912 claimed vectors, 0 regressions** against the runs of step 4 (1,883 pass, 150 fail, 141 not applicable). The failures and not-applicable outcomes are vectors of clauses not yet implemented (PH-2 steps 6–13). Signed reports `runs/conformance-memory.json`, `runs/conformance-postgres.json` |
| Clauses of step 5 | STD-LGS-040 22 of 22, STD-ISA-053 3 of 3, STD-LGS-044 6 of 6, in memory and on PostgreSQL |
| `crates/ubos-rules` unit tests of `table` | 16 of 16 |
| `crates/ubos-dvm/tests/decision_tables.rs` (VER-CONF-8413) | 6 of 6 in memory and on PostgreSQL |
| `crates/ubos-dvm/tests/attachments.rs` (VER-CONF-8414) | 9 of 9 in memory and on PostgreSQL |
| `crates/ubos-dvm/tests/simulation.rs` (VER-CONF-8415) | 7 of 7 in memory and on PostgreSQL |
| `crates/ubos-forge/tests/simulate.rs` (VER-CONF-8415) | 4 of 4 (the command case runs on PostgreSQL) |
| `crates/ubos-dvm/tests/rule_tests.rs` (VER-CONF-8416) | 5 of 5 in memory and on PostgreSQL |
| `crates/ubos-dvm/tests/change_set_approvals.rs` (VER-CONF-8416) | 5 of 5 in memory and on PostgreSQL |
| Suites of step 4 after step 5 | `pending.rs` 11 of 11, `approvals.rs` 7 of 7, `tasks.rs` 8 of 8, in memory and on PostgreSQL |
| Workspace tests after 5d | 224 tests in memory (`cargo test --workspace --locked`; 172 at the end of step 4); 131 with `UBOS_TEST_DATABASE` on PostgreSQL 16 (`-p ubos-dvm -p ubos-store -p ubos-node -p ubos-forge`; 95 at the end of step 4); 0 failures |
| `ubos-ledger-suite` | 7 of 7 cases in memory and on PostgreSQL |
| `regen_all.sh` | errors 0, warnings 0, 0 Must gaps |

No clause covers attachments, rule tests or the approval of a change set by declared requirements: these parts are verified by the integration tests only.

Not done in step 5: the property tests of DSN-DVM-722 and DSN-DVM-763 and the benchmark of DSN-DVM-761 (NR-PERF-017); scenario mode of the simulator; `forge simulate` over UBTP; a Forge command, UBTP request kinds and Server routes for attachments and rule tests; the reference runs on ENV-REF-SERVER.

## 3. Findings

BPA 1.0-rc9 is frozen: no clause or vector was changed. "1.0-rc10 (step 6)" means the release candidate that opens with step 6.

### 3.1 Decision tables (5a)

| ID | Items | Finding | Recommended disposition | Target |
|---|---|---|---|---|
| T-1 | STD-LGS-040 | The kernel refuses a malformed table at the commit; the reference model finds it at the evaluation. | State the check at the commit in the clause; correct the reference model; vector. | 1.0-rc10 (step 6) |
| T-2 | STD-LGS-040, FR-RULE-042 | Gaps and overlaps are warnings of the commit, `{code, object_id, name, severity, message, details}`; the clause does not give the shape of a warning. | Specify the warning in the clause and a schema. | 1.0-rc10 (step 6) |
| T-3 | DSN-DVM-722 | The design item says "compiled into a decision tree over input columns"; the kernel compiles a table once per version and evaluates its rows in order, with cells compiled at first use. The results are the same. | Reword the statement to "compiled once per version and evaluated over its rows"; a tree stays an optimisation for a measured need. A phase note describes what was built; the statement is unchanged. | **owner decision** |
| T-4 | DSN-DVM-722 | Cells are compiled when first evaluated; the commit checks every cell once (`check_cells`), so an invalid cell cannot reach an evaluation. | None (reported for the record). | — |
| T-5 | STD-LGS-040, FR-RULE-042 | For a date input the gap check takes every literal and the day before and after it, and no point between two literals; for numbers it also takes the midpoints. The clause and the reference model differ on the points required for dates. | Define the representative points for dates in the clause; align the model and the kernel; vector. | 1.0-rc10 (step 6) |
| T-6 | reference model | The reference model has an unreachable branch for `date("…")` literals. | Remove it. | 1.0-rc10 (step 6) |
| T-7 | STD-LGS-040, STD-TXN-060 | The reference model loses the table versions of a process through a deferred commit; the kernel carries them into the binding of the applying commit. | Correct the reference model; vector. | 1.0-rc10 (step 6) |
| T-8 | STD-LGS-040 | Objects of classes below `DecisionTable` are accepted as tables. | State it in the clause. | 1.0-rc10 (step 6) |
| T-9 | STD-LGS-040, STD-ADDR | A table named by a canonical URI is refused when the URI names another tenant. | State it in the clause. | 1.0-rc10 (step 6) |
| T-10 | vectors | Of the range reserved for decision tables 22 identifiers are used (VER-CONF-5090…5111 of …5129); STD-ISA-053 has 3 vectors in a reserved range of 20. | Add vectors for T-1, T-5, T-7 and for `run.decision` failures. | 1.0-rc10 (step 6) |
| T-11 | STD-LGS-040, STD-LGS-010 | A table can be evaluated by `decide_table` and by `run.decision` only; a sheet property or a guard cannot name a table. Approval thresholds as tables (step 9) therefore go through logic. | Allow a sheet property and a guard to name a table, with a clause in the next candidate, so that thresholds are declared and not coded. | **owner decision**; then 1.0-rc10 |
| T-12 | STD-LGS-040, IF-DVM-019 | `decide_table` is not bound to a permission of its own: read access to the branch is enough. | A permission with relationship authorization. | step 8 (protection) |
| T-13 | FR-RULE-042 | When the authoring check itself fails on a representative value (a division by zero in a cell), the commit goes through with a warning and the table stays unchecked. | Keep; state it in the clause. | 1.0-rc10 (step 6) |

Also open: no property test and no benchmark for tables (DSN-DVM-722: PROP); `forge check` does not run the table check (FR-RULE-042 names FRG) — with the Forge work of step 16.

### 3.2 Attachments (5b)

| ID | Items | Finding | Recommended disposition | Target |
|---|---|---|---|---|
| M-1 | FR-RULE-061…063 | BPA 1.0-rc9 has no clause for attachments: no `DAT-RuleAttachment`, no rule in STD-LGS-020 for an attached sheet, no `attachments` in the rule binding (STD-TIME-040), no event. The kernel's behaviour is an extension. | Clauses, schema and vectors; the class moves to the genesis or is recorded as a platform class (as W-7). | 1.0-rc10 (step 6) |
| M-2 | DSN-DVM-710 | A rule is in attached mode once any attachment names it, also after every attachment was detached: it then applies nowhere. The mode follows from the existence of attachments, not from a flag on the rule. | Keep the rule by existence: it needs no second place to edit, and the history of the attachments explains every state. The alternative is a flag `attached: true` on the sheet, which is a change of `DAT-Sheet`. | **owner decision** |
| M-3 | FR-RULE-061, -062 | Periods are dates, like the valid time of sheets; an attachment cannot start or end at a time of day. | Keep dates: rule validity is in dates throughout BPA 1.0. A time of day would change valid time for every Definition object. | **owner decision** |
| M-4 | DSN-DVM-710 | The scope names VAEs, branch kinds and classes (as FR-RULE-063 states); a single named branch and a tenant are not scopes, though the design item lists them. | Reword DSN-DVM-710 to the scope of FR-RULE-063. | 1.0-rc10 (step 6), with M-1 |
| M-5 | STD-TIME-040 | The bindings of the cascade carry the attachment versions after the sheet versions. | State the order in the clause. | 1.0-rc10 (step 6) |
| M-6 | STD-TIME-040 | The attachment versions of a process are carried in `Flow::tables` with a prefix, so that they survive a deferred commit. | A member of their own in the next candidate. | 1.0-rc10 (step 6) |
| M-7 | FR-RULE-062 | A time-boxed attachment is written as a create and an end in one commit, the end with a placeholder base. | Allow a create with a closed period in the change format. | 1.0-rc10 (step 6) |
| M-8 | FR-RULE-062 | Merges did not check the attachments they bring and wrote no timers for their ends. | **Done in 5d** (see G-6, G-7 for what remains). | — |
| M-9 | kernel | The 5b session noted how the head of a deleted (tombstoned) attachment is read as a point to review; no wrong result is known, and the note gives no more detail. | Review when the class gets its clause (M-1). | 1.0-rc10 (step 6) |
| M-10 | FR-RULE-063 | The attachment of a table has no `classes`: a table is evaluated for a process, not for an object. | Decide with the finance Buk whether tables need a class scope. | step 9 |
| M-11 | STD-LGS-022 | The authoring checks of sheets run over every live sheet and ignore attachments, so two sheets that never apply together can still be reported as in conflict. | Take attachments into the checks. | 1.0-rc10 (step 6) |

### 3.3 Simulation (5c)

| ID | Items | Finding | Recommended disposition | Target |
|---|---|---|---|---|
| S5-1 | STD-LGS-044 | A historical call that failed has no error code in its record, so its re-run always counts as changed. | Record the error code of a failed process; clause. | 1.0-rc10 (step 6) |
| S5-2 | STD-LGS-044, STD-CTX-012 | Re-runs take the current clock of the engine, not the `now` recorded in the journal. | Use the recorded `now`; clause and vector. | step 6 (replay) |
| S5-3 | DSN-DVM-761 | Candidate rules were valid from today on the sandbox. | **Done in 5d**: candidates keep their valid-time segments (see G-8). | — |
| S5-4 | DSN-DVM-760 | The kind and policy of the sandbox branch can change an outcome by themselves. | Add a control re-run without candidates and report only differences against it. | step 6 (replay) |
| S5-5 | DSN-DVM-761 | A rule deleted on the source is not removed on the sandbox. | Apply tombstones of candidates. | step 6 |
| S5-6 | kernel | The sandbox slug uses the full run identifier; references shortened to 8 characters could collide. | None while the full identifier is used; noted. | — |
| S5-7 | STD-LGS-044, STD-VER-021 | Storing the run on the target and linking it from a change set moves the target head, which can void approvals of that change set. | Store the run without moving the reviewed preview (a System object outside the preview), or state it in the clause. | 1.0-rc10 (step 6) |
| S5-8 | STD-LGS-044 | The change set named is validated before anything runs. | State in the clause. | 1.0-rc10 (step 6) |
| S5-9 | store | Claim: the PostgreSQL process record drops the `restatement` member. | **Refuted**, see §3.6. | — |
| S5-10 | kernel | Claim: a reopened engine starts its process counter at 0. | **Refuted as stated; a related defect confirmed**, see §3.6. | step 6 |
| S5-11 | NR-PERF-017 | The selection scans every journal of the VAE; there is no index by branch, port and day. | Index with a migration; then the benchmark. | step 13 (index), step 18 (benchmark) |
| S5-12 | STD-LGS-044 | A simulation on an archived target fails. | State in the clause. | 1.0-rc10 (step 6) |
| S5-13 | STD-LGS-044 | Objects of classes below the rule classes are candidates. | State in the clause. | 1.0-rc10 (step 6) |
| S5-14 | STD-TXN-060 | A historical call that was deferred is re-run without `defer`. | Re-run with the recorded request. | step 6 |

Also open: scenario mode (FR-DEV-041); the benchmark of NR-PERF-017; `rule_impact` does not count changed validation outcomes and uses no selector index (DSN-DVM-763 is realised in part); `forge simulate` reaches a VAE through its database only, not through the Forge service of a node over UBTP (CTR-012, step 16).

### 3.4 Rule tests and change-set approvals (5d)

| ID | Items | Finding | Recommended disposition | Target |
|---|---|---|---|---|
| G-1 | STD-VER-021, FR-FLOW-046 | In BPA 1.0-rc9 the approval of a change set is one final approval by any principal, its maker included. The kernel keeps this where the target declares no requirements for `ChangeSet`, and uses the approval path where it does. "One mechanism" is therefore true only for targets with a declaration. | Change the default in the next candidate: a change set into a protected branch needs one approval by a principal other than its makers unless the sheets say otherwise. Changes the outcome of existing vectors of STD-VER-021. | **owner decision**; then 1.0-rc10 |
| G-2 | STD-LGS-043 | The approvals of a change set now record `auth_level` and `comment`. | State in the clause. | 1.0-rc10 (step 6) |
| G-3 | STD-VER-021 | The requirements of a change set are kept in the settings (`cs_approval:{id}`); `DAT-ChangeSet` has no member for them. | Add the member. | 1.0-rc10 (step 6) |
| G-4 | STD-LGS-041, -042 | For change sets: a declaration changed between the approvals and the merge is not checked again; `expires_in` and `incompatible_duty` have no effect; delegations are not re-checked (C-11). | Build with the clause changes of C-11. | 1.0-rc10 (step 6) |
| G-5 | DSN-DVM-764, FR-RULE-082 | Rule tests have no clause. The gate runs all live tests, not only those affected; the sandbox branches of a run stay; the base hashes of fixtures go stale when their objects change. | Clause, `DAT-RuleTest` and vectors; keep "all tests" (a sheet changes the cascade other rules are tested on) and state it; a retention rule for sandbox branches. | 1.0-rc10 (step 6) |
| G-6 | FR-RULE-062 | A merge writes the timers of attachment ends, but none for `BecameEffective` at a future start. | Write both in the merge. | step 6 (timers, with W-2) |
| G-7 | DSN-DVM-710 | The attachment check at a merge has no negative test. | Add the case. | step 6 |
| G-8 | DSN-DVM-761 | A simulation carries ended rules; a candidate that starts today is not valid for re-runs dated in the past unless it is backdated on the source. | Document it for `forge simulate`; an option to apply candidates from the start of the window. | step 16 (Forge 1.0) |
| G-9 | DSN-DVM-764 | No Forge command, UBTP request kind or Server route for rule tests (the item names FRG). | `forge test` runs rule tests; request kinds with the candidate of step 6; routes with the REST facade. | step 16; 1.0-rc10; step 12 |
| G-10 | STD-LGS-041 | A universal sheet block (`* { approvals: … }`) now also applies to change sets, because `ChangeSet` is a class like any other: a VAE with such a sheet gets approval requirements on its change sets without having asked for them. | Keep (one mechanism, no exception), and state it in the release notes and the clause; the alternative is to require an explicit `ChangeSet` selector. | **owner decision** |

### 3.5 Findings of step 4 closed or moved by step 5

C-8 (one approval mechanism) is done within the limit of G-1. C-6 (amount limit of a delegation for approvals) and C-10 (a task of a pending change can be cancelled or reassigned by hand), which the step 4 report assigned to step 5, were not in the parts of DEC-103 and are not built: they move to step 6.

### 3.6 Two findings checked by reading the code (5e)

**S5-9 — refuted.** `PgStore::put_process_rec` (`crates/ubos-store/src/pg.rs`) writes the `restatement` member of a process as the meta record `process.restatement:{id}` before the row, and `process_rec` reads it back into the record. A restatement made by `restate` is therefore kept on PostgreSQL, as the step 4 report says (finding E-5, which proposes a column in place of the meta record, step 6). What is true of the claim: the row of `process_record` has fixed columns (`ProcessRow`), so a member without a column and without such a meta record is not kept — today the `phases` and `attempts` of a process (finding B-10, step 6).

**S5-10 — refuted as stated; a related defect is confirmed.** `Engine::open_existing` (`crates/ubos-dvm/src/stateful.rs`) creates the engine with `next_process: 0` and then sets it to the number of recorded processes (`e.store.process_ids()?.len()`), so a reopened engine does not start at 0. But that number is not the highest identifier generated: processes the caller did not name advance the counter without being recorded (`versioning::record`), and recorded processes with identifiers of the caller count without having used the counter. After a reopen the counter can therefore be below identifiers already used, and a generated identifier can repeat. Two consequences: the journal of an unrecorded run is kept under `run:{process_id}` and would be replaced by a later process with the same identifier; and a generated identifier that is recorded (a restatement and its children in `periods.rs`, a UBTP process, a simulation) can meet a record of an earlier session. Not reproduced by a test (none was written: no tests beyond the plan). Recommended: persist the counter as a high-water mark with the VAE, or generate identifiers from the entropy of the process — step 6, with the durable processes.

## 4. Open items

- **Owner decisions.** T-3 (wording of DSN-DVM-722), T-11 (tables from sheets and guards), M-2 (attached mode by existence or by a flag), M-3 (date granularity of periods), G-1 (default approval of a change set), G-10 (universal sheet blocks apply to change sets). Recommendations are in §3; the Chinese summary is `docs/reports/ph2-step5-report-zh.md` §4.
- **Specification notes written, statements unchanged.** Phase notes on DSN-DVM-710, -722, -740, -760…764, DSN-FRG-205 and FR-FLOW-046 describe what was built and what is open. No decision record was written; the completion of the step is recorded when the owner has decided.
- **Interfaces.** New: IF-DVM-019 (`decide_table`, `check_table`), IF-DVM-039 (`simulation_diff`, `rule_impact`), IF-DVM-048 (attachments), IF-DVM-049 (rule tests), IF-FRG-006 (`forge simulate`); IF-DVM-036 (`simulate`) revised to the request and answer of STD-LGS-044. The operations are reached through the kernel adapter; the Server has no routes for them and the SDKs no methods.
- **For 1.0-rc10 (step 6).** T-1, T-2, T-5…T-10, T-13; M-1, M-4…M-7, M-11; S5-1, S5-7, S5-8, S5-12, S5-13; G-2…G-5, the request kinds of G-9; with the findings of step 4 already assigned to it and the saga findings S-1…S-6.
- **Not built in step 5.** Scenario mode of the simulator; `forge simulate` over UBTP; the benchmark of NR-PERF-017 and the property tests; validation outcomes in `rule_impact`; named-branch scope of attachments; Forge and Server access to attachments and rule tests; C-6 and C-10 of step 4.
- Open items of step 4 that remain: `verify/reports/ph2-4/` §4.

**Owner decision (2026-12-18, DEC-104).** The default suggestions were confirmed: DSN-DVM-722 reworded (T-3); T-11 and G-1 go into the next release candidate; M-2, M-3 and G-10 are kept as built.

# PH-3 step 6, part 6b — the leftovers targeted to step 6

| Item | Value |
|---|---|
| Scope | DEC-124 item 3, part 6b: PK-3, PK-10, SV-8, the `job_dead` task of K11-8, the node driving the standard `Schedule` (STD-TXN-095), a node working only the tenants it serves, K11-2; the step 3 leftovers (policies of a branch and the path of an existing VAE, one role per principal, `class` and `dispatch` introspection, the edge benchmark under policy access); the three UI items of part 5c (O-3, O-6, O-9 of `verify/reports/ph3-5/scenarios.md`). |
| Environment | development workstation (4 vCPU, linux x86_64), PostgreSQL 16, 2026-12-23 |

## What was built

| Finding | Built | Test |
|---|---|---|
| PK-3 | The store has transactions (`tx_begin`, `tx_commit`, `tx_rollback`): a copy of the state in memory, one pinned connection on PostgreSQL. The merge of a change set that installs or upgrades a Buk runs in one; a failure after the trial leaves the line, the change set and the registry as they were (DSN-DVM-226). | `crates/ubos-dvm/tests/packages.rs` (`an_upgrade_merge_on_a_protected_line_applies_whole_or_not_at_all`), `tests/store_tx.rs`, both backends |
| PK-10 | The PostgreSQL store keeps a change-set record as given (`change_set.members`, migration 0032). | `tests/store_tx.rs` (`a_change_set_record_is_kept_as_given`) |
| SV-8 | The test clock takes RFC 3339 instants and keeps them canonical (IF-NOD-069). | `crates/ubos-node/src/clock.rs` |
| K11-8 | A dead job opens the task `job_dead` for the role `operations`; a retry completes it, a cancellation cancels it (DSN-NOD-209). | `crates/ubos-node/src/platform.rs` |
| STD-TXN-095 | The leader of a VAE evaluates the `Schedule` objects of `main` with `schedule_due` and fires each due slot by a job through `fire_schedule`, as the principal of the schedule with the context its identity gives (DSN-NOD-224). | `crates/ubos-node/tests/standard_schedules.rs` |
| AC-4 | `server.tenants`: a node opens, works and answers for the tenants it serves (DSN-NOD-008). | `crates/ubos-node/tests/web_ui.rs` (`a_node_serves_only_its_tenants`) |
| K11-2 | The key of a compensation names the attempt that made the call (DSN-DVM-564). | `crates/ubos-dvm/tests/effects.rs` |
| Step 3: policies of a branch | A branch without any `Policy` object is governed by the policy set of `main` where grants come from the policy set (DSN-DVM-803). | `crates/ubos-dvm/tests/policy_access.rs` |
| Step 3: introspection | `class` and `dispatch` of a UBTP query are `read` on the class (DSN-DVM-804). | `tests/policy_access.rs` |
| Step 3: one role | One role per principal, stated; the Server writes the role of a principal acted for into the kernel's directory (DSN-NOD-109). | `crates/ubos-node/src/work.rs` |
| O-3 | An object made through a generated form is named by the key of its class (IF-NOD-077). | `crates/ubos-node/tests/web_ui_findings.rs` |
| O-6 | The errors of a form carry what the refusal states (`details`); the web client shows it (IF-NOD-076, -077). | `tests/web_ui_findings.rs` |
| O-9 | The assignee of a task claims, releases and completes it: the kernel's eligibility decides, the default policy `task-workers` opens the routes (DSN-DVM-743). | `tests/web_ui_findings.rs` |

## The edge benchmark under policy access

`ubos-edge-bench` has `--access open|policy`. With `policy` the tenants get the policy
`administrators` when the Server opens them, the branches of the workloads hold no policy
and are governed by it, and the sessions and the service principal of the handler have the
role `admin`. Both runs: `--objects 100000 --rounds 30 --seconds 30`, release build, one
after the other on the same machine; the signed reports are `edge-open.json` and
`edge-policy.json`.

| Measure | open | policy |
|---|---|---|
| WL-MIXED-OLTP capacity, operations per second (8 sessions, closed loop) | 56.1 | 45.8 |
| WL-MIXED-OLTP at 70 % of capacity: p50 / p95 / p99 of all operations, ms | 220 / 295 / 345 | 247 / 373 / 417 |
| Indexed query of a page of 100 rows over HTTP (`eq`), p50 / p95, ms | 34.9 / 42.2 | 91.3 / 138.3 |
| The same query in the kernel, without a principal, p50 / p95, ms | 31.5 / 37.9 | 29.9 / 38.4 |
| Key read over HTTP, p50 / p95, ms | 11.7 / 13.5 | 14.1 / 16.2 |
| Query on the branch with a row policy (`eq_filter`) over HTTP, p50 / p95, ms | 110.9 / 133.0 | 90.2 / 117.8 |
| Port call on the dataset branch, p50 / p95, ms | 66.4 / 74.2 | 75.4 / 83.0 |
| Commit to handler, idle, p50 / p95, ms | 108.5 / 117.7 | 110.5 / 139.6 |
| Errors | 0 | 0 |

Policy access costs about 18 % of the capacity of the mixed workload. A page of 100 rows
costs about 0.55 ms more per row: every row is decided against the policy set, as on the
branch with a row policy in both runs. The numbers are those of a workstation and of a
dataset of 100,000 objects, not of the reference hardware of NR-PERF.

## Checks

| Check | Result |
|---|---|
| `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` | clean |
| `cargo test --workspace --locked` | 341 passed, 0 failed in memory; 341 passed, 0 failed with PostgreSQL |
| `forge conform --profiles Core,Bitemporal,Ledger,Proof,Governance,Protocol` | 2,548 pass, 205 not applicable, 0 fail in memory and on PostgreSQL |
| `buks/leave/demo/run.py` | 92 of 92 checks in memory and on PostgreSQL |
| `verify/scenarios/web/run.py --backend memory` | 82 of 82 checks |
| `clients/web`: `npm ci`, `typecheck`, `lint`, `build` | clean |

## Left open

| Item | State |
|---|---|
| The platform class `PlatformSchedule` | Stays in service beside the standard `Schedule`; the leave demonstration still creates its schedules as `PlatformSchedule` objects. |
| Policies of a branch | A branch with policies of its own is governed by them at once; whether a branch that is not a protected line should be governed by the line it merges into is not decided. |
| Several roles per principal | Not built: the execution context and the in-process credentials of the standard carry one role. |
| A full-size run of the edge benchmark (300,000 objects, 60 s) under policy access | Not run. |
| `fire_schedule` with a host's principal context (`ctx`, `grants`) | Built in the kernel; the clause STD-TXN-095 does not name it. |

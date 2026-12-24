# PH-3 step 7, part 7e — the cost of policy decisions in queries, and the edge benchmark again

| Item | Value |
|---|---|
| Scope | DEC-127 item 3: (a) a query page is decided once where no policy looks at the row, row by row otherwise; (b) the principal, the action and the context of the decisions of a request are built once. `ubos-edge-bench` (SUITE-NOD-BENCH, VER-BENCH-2000) at its full default scale with `--access policy` and `--access open`, compared with part 7c (`verify/reports/ph3-7c/README.md`) and with the targets of MET-PERF-016 (NR-PERF-008) and MET-PERF-017 (NR-PERF-011). |
| Result | **Under policy access MET-PERF-016 is met on this machine for `eq`, `range` and `page2` (p95 30–50 ms through the edge against 100 ms; 107–198 ms in part 7c), and now also for the page under a row policy (`eq_filter`, 47–54 ms; 112–120 ms in 7c). MET-PERF-017 is met with margin: commit to handler start p95 358 ms and 403 ms in the two undisturbed runs, 461 ms with one more core busy elsewhere, against 500 ms (468 ms on the quiet machine in 7c). Policy access no longer costs a measurable part of the capacity of the mixed workload (80–100 operations per second with policy access, 90–99 with open access; 55 against 81 in 7c). The page a row policy denies entirely (`eq_denied`) still misses the target (0.3–0.5 s; 1.2 s in 7c).** |
| Environment | development machine (4 vCPU Intel Xeon 2.30 GHz, 16 GB, linux x86_64), PostgreSQL 16.15 with default settings, rustc 1.94.1, release build, 2026-12-24. **The machine was not quiet:** a Server process of another session ran through every run and took 44–49 % of one core (section 2) |
| Code | commit `5ea9bec` of the part 7e branch (base `5c6c532` of `claude/adoring-tesla-rwv02j`) |
| Reports | `edge-open.json` (run 2), `edge-policy-run1.json`, `edge-policy-run4.json` (signed); `runs/` holds the disturbed run 3, three runs of an intermediate state of the work and the load of the machine during each |

## 1. What changed

**(a) One decision per page where no policy looks at the row** (DSN-DVM-820, phase note of
part 7e). `ubos-authz` analyses the compiled policy set (`Compiled::uniform`): the decision
of an action is the same for every object of a class on a branch when no policy that can
apply to such an object reaches the object — by its scope (`resource ==` or `in` an entity
of the class), by `resource` in its conditions, or by a literal entity of a business class
in its conditions. Then the first row of the class in a page is decided and the decision
stands for the others (`Prepared::decide_row`); a denied page still logs one denial per
row. A policy that reaches the row sends the class back to the decision row by row, unless
its scope cannot match the class at all (another action, another type, a branch or a class
the row is not in). Whatever the analysis does not recognise counts as reaching the row.
The crate's partial evaluation is not used: it is still an experimental feature of
`cedar-policy` 4.13, and with the resource unknown it cannot settle
`resource in UBOS::Class::"…"`, which is how policies are scoped.

**(b) The request is built once** (DSN-DVM-806, phase note of part 7e).
`ubos_authz::prepare` builds and validates the entities of the principal and its roles, the
action and the context once; a decision adds the entity of its resource, built directly
instead of through JSON and validated against the schema as before. The entities around an
object (its branch, the classes of its lineage) are built once per class and branch. Used
for the rows of a query, of the history queries and of `related`, and for the changes of a
commit, where the decision of the action on the branch is also taken once per commit
instead of once per change.

**No change of semantics.** The same rows are returned and the same denials are logged:
`a_page_decided_once_gives_the_rows_and_the_denials_of_the_rows_decided_one_by_one`
(`crates/ubos-dvm/tests/policy_access.rs`) compares both ways of deciding (the engine
setting `row_by_row`) for a permit on a class, a page denied as a whole, a row policy of
another class, a `forbid` that reads the row, a policy that names one row in its scope and
one that names a row by a literal. The determining policies of a decision are now listed in
the order of their names (they came in an unspecified order).

**The benchmark tool** needed one change that is not a change of what it measures. Since
BPA 1.0-rc13 (STD-ISA-005, part 7b) a working branch is governed by the policies of the
protected line it merges into and never by `Policy` objects of its own, so the row policy
that the tool wrote on `feature/policy` decided nothing any more: `eq_filter` and
`eq_denied` would have measured an unfiltered page (a first run showed 5,000 and 1,000 rows
for them). The tool now brings the policy to the line `release/policy` by a change set and
queries that line, and its kernel binding passes the role `admin` (the policy
`administrators` of `main` governs the working branches in every engine now). The rows
returned are those of part 7c again (section 8).

## 2. The runs and the load of the machine

The parameters are those of part 7c and of the PH-1 baseline: 300,000 `Account` objects,
50 query rounds (10 for `eq_denied`), 8 WebSocket sessions, capacity measured unpaced for
20 s, the measurement at 70 % of it for 60 s, fairness phases of 20 s, 5 port calls per
branch.

```
cargo build --release --locked -p ubos-node --bin ubos-edge-bench
./target/release/ubos-edge-bench --database "host=127.0.0.1 user=… dbname=…" --access policy --report edge-policy-run1.json
./target/release/ubos-edge-bench --database "host=127.0.0.1 user=… dbname=…" --access open   --report edge-open.json
```

Every run used a fresh database and a temporary superuser role, dropped afterwards. The
load was sampled every 10 s (`runs/load-*.log`: the load average and the processes above
3 % of a core).

A debug build of `ubos-server` left running by another session (started before this part,
its database already dropped) took 44–49 % of one core during every run. It is not a
process of this part and was left alone. All figures below are therefore measured with
about half a core of four taken away; they are upper bounds for the quiet machine.

| Run | Code | Access | Report | Other load | Use |
|---|---|---|---|---|---|
| A1 | intermediate: (a) and (b) for the rows of a page, not yet for the changes of a commit | policy | `runs/edge-policy-a1.json` | the foreign Server | shows the effect of the last step |
| A2 | intermediate | open | `runs/edge-open-a2.json` | the foreign Server | second open run (the open path did not change afterwards) |
| A3 | intermediate | policy | `runs/edge-policy-a3.json` | the foreign Server | |
| 1 | final | policy | `edge-policy-run1.json` | the foreign Server | **policy run of the tables** |
| 2 | final | open | `edge-open.json` | the foreign Server | **the open run of the tables** |
| 3 | final | policy | `runs/edge-policy-run3.json` | the foreign Server, and a `python3` of another session on one core for three minutes, within the measured parts | disturbed, kept as evidence |
| 4 | final | policy | `edge-policy-run4.json` | the foreign Server | **second policy run of the tables** |

Runs 1 and 4 are the two policy runs of the final code without further load; both are
shown, because they differ (section 6).

## 3. Results: part 7c and part 7e

The 7c columns are runs 4 and 5 of part 7c (the same machine, quiet, before part 7b).

### Indexed queries, first page of 100 rows, 300,000 objects (ms, p50 / p95)

| Page | Binding | 7c open | 7c policy | 7e open (run 2) | 7e policy (run 1) | 7e policy (run 4) | Target p95 ≤ 100 (NR-PERF-008) under policy access: 7c / 7e |
|---|---|---|---|---|---|---|---|
| `eq` | kernel | 33.6 / 45.1 | 36.1 / 44.6 | 31.1 / 39.8 | 30.1 / 42.3 | 28.9 / 46.4 |  |
| `eq` | WebSocket | 39.6 / 46.9 | 94.9 / 122.4 | 34.4 / 44.6 | 34.1 / 41.8 | 32.4 / 42.3 | **not met** / **met** |
| `eq` | HTTP | 29.9 / 35.1 | 91.5 / 108.2 | 25.6 / 30.9 | 25.1 / 30.3 | 24.5 / 33.6 | **not met** / **met** |
| `page2` | kernel | 40.9 / 46.8 | 41.1 / 46.4 | 33.2 / 41.7 | 32.6 / 41.1 | 32.0 / 41.0 |  |
| `page2` | WebSocket | 46.5 / 54.5 | 160.3 / 198.4 | 40.5 / 52.1 | 38.7 / 46.9 | 36.6 / 50.0 | **not met** / **met** |
| `page2` | HTTP | 39.0 / 46.6 | 151.7 / 181.6 | 34.1 / 43.1 | 32.4 / 40.9 | 30.6 / 43.0 | **not met** / **met** |
| `range` | kernel | 36.0 / 42.1 | 38.9 / 45.1 | 32.4 / 41.9 | 32.0 / 39.8 | 30.9 / 47.1 |  |
| `range` | WebSocket | 38.4 / 46.6 | 99.3 / 117.8 | 34.5 / 40.9 | 34.4 / 41.9 | 33.8 / 44.8 | **not met** / **met** |
| `range` | HTTP | 30.5 / 36.8 | 92.2 / 107.1 | 26.6 / 32.4 | 25.6 / 33.1 | 25.2 / 36.3 | **not met** / **met** |
| `key` | kernel | 8.2 / 10.9 | 9.0 / 11.0 | 7.5 / 10.1 | 7.6 / 11.2 | 7.4 / 10.5 |  |
| `key` | WebSocket | 9.4 / 11.9 | 11.8 / 15.0 | 7.3 / 10.0 | 7.9 / 13.0 | 7.6 / 10.6 | met / **met** |
| `key` | HTTP | 8.2 / 10.3 | 10.9 / 12.8 | 6.1 / 8.0 | 6.7 / 8.9 | 6.3 / 8.6 | met / **met** |
| `eq_filter` (line with a row policy) | kernel | 84.8 / 109.7 | 90.7 / 111.5 | 42.7 / 56.1 | 40.2 / 52.5 | 39.2 / 51.6 |  |
| `eq_filter` (line with a row policy) | WebSocket | 96.4 / 122.9 | 96.2 / 119.7 | 47.6 / 58.6 | 45.4 / 54.1 | 43.8 / 53.7 | **not met** / **met** |
| `eq_filter` (line with a row policy) | HTTP | 91.5 / 117.6 | 93.1 / 112.1 | 39.3 / 49.3 | 38.3 / 46.6 | 35.5 / 47.5 | **not met** / **met** |
| `eq_denied` (a page the policy denies entirely, DEC-074) | kernel | 1074.0 / 1258.3 | 1099.8 / 1329.0 | 424.1 / 444.4 | 415.2 / 444.9 | 438.2 / 474.8 |  |
| `eq_denied` (a page the policy denies entirely, DEC-074) | WebSocket | 1013.5 / 1359.9 | 1041.9 / 1249.6 | 403.5 / 435.0 | 394.3 / 459.9 | 404.8 / 432.4 | **not met** / not met |
| `eq_denied` (a page the policy denies entirely, DEC-074) | HTTP | 968.7 / 1260.6 | 1043.6 / 1149.2 | 310.6 / 349.0 | 293.9 / 334.2 | 333.4 / 384.8 | **not met** / not met |

In part 7c the kernel column applied no policy on `feature/bench`. Since 1.0-rc13 it does
under `--access policy` (`administrators` of `main`), so the kernel and the edge now decide
the same page and differ by the cost of the edge alone.

### WL-MIXED-OLTP on one VAE

| Measure | 7c open | 7c policy | 7e open (run 2) | 7e policy (run 1) | 7e policy (run 4) | Target under policy access: 7c / 7e |
|---|---|---|---|---|---|---|
| capacity, operations per second (8 sessions unpaced) | 81.1 | 55.0 | 99.4 | 100.2 | 79.6 |  |
| target at 70 % / achieved, operations per second | 56.8 / 42.3 | 38.5 / 37.4 | 69.6 / 58.3 | 70.1 / 55.2 | 55.7 / 49.1 |  |
| all operations at 70 %, p50 / p95 / p99, ms | 186 / 264 / 299 | 210 / 296 / 342 | 132 / 192 / 228 | 141 / 210 / 247 | 159 / 233 / 267 |  |
| commit to handler start, idle, p50 / p95, ms | 72.8 / 82.6 | 88.9 / 100.7 | 65.6 / 79.2 | 62.9 / 75.0 | 67.8 / 91.6 |  |
| commit to handler start at 70 %, p50 / **p95** / p99, ms (NR-PERF-011: p95 ≤ 500, p99 ≤ 2,000) | 341 / **423** / 470 | 361 / **468** / 592 | 225 / **324** / 357 | 245 / **358** / 370 | 275 / **403** / 444 | met / **met** |
| samples at 70 % (missing) | 82 (0) | 77 (0) | 109 (0) | 102 (0) | 93 (0) |  |
| subscription, commit request to emit, p50 / p95, ms (NR-PERF-015, PH-4, recorded) | 258 / 448 | 305 / 465 | 187 / 318 | 210 / 309 | 235 / 384 |  |
| errors | 0 | 0 | 0 | 0 | 0 |  |

### Fairness (tenant B, all operations, ms p50 / p95) and port calls

| Measure | 7c open | 7c policy | 7e open (run 2) | 7e policy (run 1) | 7e policy (run 4) |
|---|---|---|---|---|---|
| baseline (A idle) | 11.1 / 32.1 | 11.6 / 51.3 | 8.1 / 27.3 | 8.6 / 36.1 | 9.6 / 44.3 |
| A at ten times B, paced | 11.3 / 32.8 (+2 %) | 13.7 / 87.6 (+71 %) | 9.4 / 29.4 (+8 %) | 12.4 / 50.0 (+38 %) | 14.8 / 59.2 (+34 %) |
| A unpaced (16 sessions) | 9.6 / 27.8 (-13 %) | 12.1 / 54.6 (+6 %) | 8.2 / 27.0 (-1 %) | 9.4 / 43.1 (+20 %) | 10.0 / 45.8 (+3 %) |
| A unpaced, limited to 20 requests per second | 11.3 / 30.4 (-5 %) | 14.4 / 55.4 (+8 %) | 9.9 / 30.9 (+13 %) | 12.8 / 55.1 (+53 %) | 12.3 / 43.8 (-1 %) |
| baseline after | 10.8 / 29.6 | 14.0 / 58.6 | 9.2 / 29.9 | 10.8 / 41.2 | 10.4 / 42.6 |
| command port, branch of about 720 objects, p50 / p95 | 55.2 / 62.8 | 66.2 / 67.5 | 49.5 / 52.3 | 59.2 / 65.9 | 62.2 / 74.2 |
| command port, branch of 300,000 objects, p50 / p95 | 44.4 / 50.9 | 60.4 / 67.2 | 42.5 / 44.0 | 51.7 / 55.8 | 56.4 / 62.4 |

Fairness has no PH-3 target (NR-PERF-022: ≤ 30 % on ENV-REF-CELL, PH-4); its phases are
20 s long and its p95 moves by tens of percent between runs, as in part 7c.

## 4. The thresholds

| Metric | Target | 7c policy | 7e policy | 7e open |
|---|---|---|---|---|
| MET-PERF-016 (NR-PERF-008): first 100 rows of an indexed filter, p95 ≤ 100 ms — `eq` through the edge | ≤ 100 ms | not met, 108–122 ms | **met**, 30.3–42.3 ms (run 3, one core busy: 54.6–72.1 ms) | met, 30.9–44.6 ms |
| the same, `range` | ≤ 100 ms | not met, 107–118 ms | **met**, 33.1–44.8 ms (run 3: 52.0–67.9 ms) | met, 32.4–40.9 ms |
| the same, `page2` | ≤ 100 ms | not met, 182–198 ms | **met**, 40.9–50.0 ms (run 3: 75.8–83.8 ms) | met, 43.1–52.1 ms |
| the same, `key` | ≤ 100 ms | met, 12.8–15.0 ms | met, 8.6–13.0 ms | met, 8.0–10.0 ms |
| the same, the page under a row policy (`eq_filter`), decided row by row | ≤ 100 ms | not met, 112–120 ms | **met**, 46.6–54.1 ms (run 3: 75.6–88.4 ms) | met, 49.3–58.6 ms |
| the same, the page denied entirely (`eq_denied`, DEC-074) | ≤ 100 ms | not met, about 1.2 s | not met, 334–460 ms | not met, 349–435 ms |
| MET-PERF-017 (NR-PERF-011): commit to handler start under WL-MIXED-OLTP at 70 %, p95 ≤ 500 ms | ≤ 500 ms | met on the quiet machine, 468 ms; 521 ms with one core busy | **met**, 358 ms (run 1) and 403 ms (run 4); 461 ms with one core busy (run 3) | met, 324 ms (run A2: 311 ms) |
| NR-PERF-011, p99 ≤ 2 s | ≤ 2,000 ms | met, 592 ms | met, 370–483 ms | met, 357 ms |

Both targets are stated for ENV-REF-SERVER and, for NR-PERF-008, for 10,000,000 objects;
these are workstation results at 300,000 objects, as in part 7c and in the PH-1 baseline.

**MET-PERF-016 for `eq`, `range` and `page2` under policy access: met**, in every run,
with at least half of the target to spare in the undisturbed runs. **MET-PERF-017 under
policy access: met**, 97–142 ms under the target in the undisturbed runs (19–28 %) and
39 ms under it with a second foreign load on the machine; in part 7c the margin was 32 ms
on a quiet machine and the target was missed with one core busy.

## 5. The cost of policy access now

| Measure | open | policy | Difference in 7e | Difference in 7c |
|---|---|---|---|---|
| capacity of the mixed workload, operations per second | 99.4 (run A2: 89.5) | 100.2 and 79.6 (run 3: 74.9) | not separable from the variation between runs | −32 % |
| page of 100 rows over HTTP (`eq`), p50 | 25.6 ms | 25.1 and 24.5 ms | none | +61.6 ms |
| second page of 100 rows over HTTP, p50 | 34.1 ms | 32.4 and 30.6 ms | none | +112.7 ms |
| key read over HTTP, p50 | 6.1 ms | 6.7 and 6.3 ms | +0.2 to +0.6 ms | +2.7 ms |
| page on the line with a row policy (`eq_filter`) over HTTP, p50 | 39.3 ms | 38.3 and 35.5 ms | none (decided row by row in both modes) | none |
| the row filter itself: `eq_filter` less `eq` over HTTP, p50 | 13.7 ms | 13.2 and 11.0 ms | the same in both modes | 61.6 ms (open access; with policy access `eq` was decided row by row too) |
| port call on the dataset branch, p50 | 42.5 ms | 51.7 and 56.4 ms | +9 to +14 ms | +16 ms |
| commit to handler start, idle, p50 | 65.6 ms | 62.9 and 67.8 ms | −3 to +2 ms | +16 ms |
| commit to handler start at 70 %, p95 | 324 ms | 358 and 403 ms | +34 to +79 ms | +45 ms |

The intermediate runs show what the changes of a commit were worth: with (a) and (b) for
the rows only, capacity under policy access was 76.9 and 69.4 operations per second
against 89.5 open (−14 % to −22 %) and commit to handler start 430 and 460 ms; sharing the
principal and the context among the changes of a commit brought policy access to the
figures of open access.

## 6. All runs

| Run | Code | Access | Load of the dataset, s | Capacity, operations per second | All operations at 70 %, p50 / p95, ms | Commit to handler at 70 %, p95 / p99, ms | `eq`, `page2`, `range` through the edge, p95, ms | `eq_filter` through the edge, p95, ms |
|---|---|---|---|---|---|---|---|---|
| 7c run 4 | part 7c | open | 536 | 81.1 | 186 / 264 | 423 / 470 | 35.1–54.5 | 117.6–122.9 |
| 7c run 5 | part 7c | policy | 643 | 55.0 | 210 / 296 | 468 / 592 | 107.1–198.4 | 112.1–119.7 |
| A1 | intermediate | policy | 524 | 76.9 | 171 / 250 | 430 / 455 | 33.8–55.4 | 49.8–60.4 |
| A2 | intermediate | open | 452 | 89.5 | 124 / 195 | 311 / 339 | 29.8–44.5 | 46.4–60.2 |
| A3 | intermediate | policy | 450 | 69.4 | 191 / 273 | 460 / 479 | 38.2–63.6 | 57.7–65.6 |
| 1 | final | policy | 498 | 100.2 | 141 / 210 | 358 / 370 | 30.3–46.9 | 46.6–54.1 |
| 2 | final | open | 425 | 99.4 | 132 / 192 | 324 / 357 | 30.9–52.1 | 49.3–58.6 |
| 3 (one core busy) | final | policy | 447 | 74.9 | 188 / 264 | 461 / 483 | 52.0–83.8 | 75.6–88.4 |
| 4 | final | policy | 456 | 79.6 | 159 / 233 | 403 / 444 | 33.6–50.0 | 47.5–53.7 |

The page latencies of the undisturbed runs agree within a few milliseconds. The mixed
workload does not: capacity under policy access was 100.2 in run 1 and 79.6 in run 4 with
the same code and the same visible load, and the open runs gave 99.4 and 89.5. With a
foreign process on the machine throughout, a difference of 10–20 % between two runs is
not a difference between two modes. Commit to handler start follows the capacity of the
run, since it is measured at 70 % of it: 358 ms at 55 operations per second achieved,
403 ms at 49.

## 7. Reading

1. **Pages under policy access (NR-PERF-008 met).** The policy in force on the working
   branches (`administrators`: the role `admin` may do everything) does not look at the
   resource, so a page is decided once: the pages cost what they cost with open access.
   The same holds for every permit of a role on a class, which is how the policies of the
   leave Buk and the default policies are written. The second page lost its double cost
   with the per-row decisions.
2. **Row policies (the residual of DEC-074).** A policy that reads the row keeps the
   decision row by row, but a decision now costs about a fifth: the row filter of a page of
   100 rows went from about 62 ms to 11–14 ms, and `eq_filter` meets the target for the
   first time since PH-1 (47–54 ms against 112–208 ms). The page such a policy denies
   entirely still reads the whole key range and decides every row of it: 0.3–0.5 s
   instead of 1.2 s, and still over the target. Only residual predicates pushed into the
   index scan remove that (DEC-074 item 1, the second half of the option); nothing in the
   PH-3 exit depends on it.
3. **Capacity and commit to handler start.** A commit of 1–10 objects decided two requests
   per change, each built from nothing; it now builds the principal and the context once
   and decides the branch once. With that, the mixed workload under policy access is
   within the run-to-run variation of open access, and NR-PERF-011 has a margin it did not
   have in part 7c.
4. **What stays.** A single read or port call still builds its one decision in full
   (+0.2 to +0.6 ms on a key read, +9 to +14 ms on a port call, whose instructions are
   decided one by one by the executor with a cache per attempt). The executor was not
   changed in this part.

## 8. Checks

| Check | Result |
|---|---|
| Runs 1, 2 and 4 complete, 0 errors in the queries and the mixed workload, 0 missing handler samples, 0 lost subscription emits | yes |
| Rows returned: 5,000 per ordinary page kind and binding (also `eq_filter`), 50 for `key`, 0 for `eq_denied`, in both modes and in every binding, as in part 7c | yes |
| Reports signed by the tool (`signature`, ed25519) | 7 of 7 |
| Databases and the temporary role dropped; the role `ubos_app` kept | yes |
| Same rows and same denials decided once and row by row (`crates/ubos-dvm/tests/policy_access.rs`) | passes |
| `cargo test --workspace --locked`, in memory and on PostgreSQL | 373 passed, 0 failed, each |
| `forge conform` (six profiles), in memory and on PostgreSQL | 2,619 pass, 0 failures, each |
| `buks/leave/demo/run.py`, in memory and on PostgreSQL; `verify/scenarios/web/run.py`, in memory | 97 of 97 each; 82 of 82 |
| `bash docs/tools/regen_all.sh` | errors 0, warnings 0 |

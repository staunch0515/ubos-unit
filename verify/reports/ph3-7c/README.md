# PH-3 step 7, part 7c — the edge benchmark at full scale under policy access

| Item | Value |
|---|---|
| Scope | DEC-125 item 3 and DEC-126 item 3: `ubos-edge-bench` (SUITE-NOD-BENCH, VER-BENCH-2000) at its full default scale with `--access open` and with `--access policy`, compared with the PH-1 baseline (`verify/reports/exit-1-17/edge/`, PH-1 step 19c) and with the targets of MET-PERF-016 (NR-PERF-008) and MET-PERF-017 (NR-PERF-011). |
| Result | **Under policy access, commit to handler start meets NR-PERF-011 on this machine when it is quiet (p95 468 ms against 500 ms, p99 592 ms against 2 s), with little margin: 521 ms with one core busy elsewhere. The ordinary indexed pages of 100 rows do not meet NR-PERF-008 under policy access (p95 107–198 ms against 100 ms; 35–55 ms with open access): every row of a page is decided against the policy set, about 0.6 ms per row. Policy access costs about 30 % of the capacity of the mixed workload (81 to 55 operations per second).** |
| Environment | development machine (4 vCPU Intel Xeon 2.30 GHz, 16 GB, linux x86_64), PostgreSQL 16.15 with default settings, rustc 1.94.1, release build, 2026-12-23 |
| Code | commit `d8b54a0` of `claude/adoring-tesla-rwv02j`; no code was changed for this part |
| Reports | `edge-open.json`, `edge-policy.json` (runs 4 and 5, signed); `runs/` holds the three other runs and the load of the machine during each |

## 1. Parameters

The defaults of the tool, which are the parameters of the PH-1 baseline: 300,000 `Account`
objects on `feature/bench` (loaded in commits of 5,000), 50 query rounds (10 for
`eq_denied`), 8 WebSocket sessions, capacity measured unpaced for 20 s, the measurement at
70 % of it for 60 s, fairness phases of 20 s, 5 port calls per branch; parts
`query,mixed,fairness,ports`.

```
cargo build --release --locked -p ubos-node --bin ubos-edge-bench
./target/release/ubos-edge-bench --database "host=127.0.0.1 user=… dbname=…" --access open   --report edge-open.json
./target/release/ubos-edge-bench --database "host=127.0.0.1 user=… dbname=…" --access policy --report edge-policy.json
```

Every run used a fresh database and a temporary superuser role, dropped afterwards. With
`--access policy` each tenant gets the policy `administrators` on `main` when the Server
opens it; the branches of the workloads hold no policy and are governed by it;
`feature/policy` holds its own policy (it denies one country in ten) in both modes; the
sessions and the service principal of the handler have the role `admin`.

## 2. The runs and the load of the machine

A parallel session (part 7a) worked on the same machine: a vector generator (`python3`, one
core for minutes at a time) and, at times, `cargo` builds, `clippy` and `forge` (up to four
cores). The benchmark was therefore run five times, one after the other; the load was
sampled every 10–30 s (`runs/load-*.log`).

| Run | Access | Report | Other load during queries and the mixed workload | Use |
|---|---|---|---|---|
| 1 | open | `runs/edge-open-run1.json` | none seen (load average 1.1–1.4, the benchmark itself); one core busy during fairness and ports | second open run |
| 2 | policy | `runs/edge-policy-run2.json` | one core busy during the queries; a `cargo` build on all cores during the mixed workload, fairness and ports (load average up to 7.7) | disturbed, kept as evidence only |
| 3 | policy | `runs/edge-policy-run3.json` | one core busy during the queries and the mixed workload; `forge` during fairness | second policy run |
| 4 | open | `edge-open.json` | none during any measured part (a build during the load of the dataset only) | **the open run of the tables** |
| 5 | policy | `edge-policy.json` | none | **the policy run of the tables** |

Runs 4 and 5 were chosen by the load of the machine, not by their results. The numbers of
all runs are in section 6.

## 3. Results: open, policy and the PH-1 baseline

The PH-1 baseline is `verify/reports/exit-1-17/edge/bench-pg-300k.json` (2026-10-18, PH-1
step 19c, open access, the same parameters). The column "after 0b-1" is
`verify/reports/ph2-0b1/bench-pg-300k.json` (2026-10-19, processes read their branch on
demand, DEC-087). Both were measured on another machine of the same size, which was
clearly slower (the dataset loaded in 1,214 s and 847 s there, in 537 s and 643 s here):
the comparison with them shows the direction, not a ratio. The open and the policy column
are comparable with each other.

### Indexed queries, first page of 100 rows, 300,000 objects (ms, p50 / p95)

| Page | Binding | PH-1 19c | after 0b-1 | open | policy | Target p95 ≤ 100 (NR-PERF-008): open / policy |
|---|---|---|---|---|---|---|
| `eq` | kernel | 54.7 / 73.8 | 47.0 / 62.1 | 33.6 / 45.2 | 36.1 / 44.6 | |
| `eq` | WebSocket | 60.7 / 87.6 | 56.9 / 67.8 | 39.6 / 46.9 | 94.9 / 122.4 | met / **not met** |
| `eq` | HTTP | 48.8 / 60.9 | 45.4 / 61.4 | 29.9 / 35.1 | 91.5 / 108.2 | met / **not met** |
| `page2` | kernel | 61.7 / 89.4 | 56.3 / 90.3 | 40.9 / 46.8 | 41.1 / 46.4 | |
| `page2` | WebSocket | 76.6 / 98.4 | 68.8 / 85.3 | 46.5 / 54.5 | 160.3 / 198.4 | met / **not met** |
| `page2` | HTTP | 66.6 / 85.3 | 56.6 / 72.0 | 39.0 / 46.6 | 151.7 / 181.6 | met / **not met** |
| `range` | kernel | 57.3 / 76.6 | 50.7 / 65.5 | 36.1 / 42.1 | 38.9 / 45.1 | |
| `range` | WebSocket | 62.9 / 76.2 | 57.9 / 73.8 | 38.4 / 46.6 | 99.4 / 117.9 | met / **not met** |
| `range` | HTTP | 47.6 / 64.7 | 47.3 / 55.5 | 30.5 / 36.8 | 92.2 / 107.1 | met / **not met** |
| `key` | kernel | 10.8 / 14.1 | 10.0 / 13.4 | 8.2 / 10.9 | 9.0 / 11.0 | |
| `key` | WebSocket | 13.7 / 16.6 | 13.0 / 16.8 | 9.4 / 11.9 | 11.8 / 15.0 | met / met |
| `key` | HTTP | 11.8 / 18.0 | 11.2 / 14.5 | 8.2 / 10.3 | 10.9 / 12.8 | met / met |
| `eq_filter` (branch with a row policy) | kernel | 122.1 / 192.4 | 110.3 / 156.2 | 84.8 / 109.7 | 90.7 / 111.5 | |
| `eq_filter` | WebSocket | 141.2 / 207.8 | 124.3 / 176.1 | 96.4 / 122.9 | 96.2 / 119.7 | not met / not met |
| `eq_filter` | HTTP | 125.7 / 182.3 | 113.4 / 153.2 | 91.5 / 117.6 | 93.1 / 112.1 | not met / not met |
| `eq_denied` (a page the policy denies entirely, DEC-074) | WebSocket | 1,734 / 2,160 | 1,438 / 1,667 | 1,014 / 1,360 | 1,042 / 1,250 | not met / not met |
| `eq_denied` | HTTP | 1,470 / 2,005 | 1,334 / 1,729 | 969 / 1,261 | 1,044 / 1,149 | not met / not met |

The kernel column is a second engine on the same store. It does not take its grants from
the policy set, so it applies a policy only on `feature/policy`; with `--access policy` the
difference between the edge and the kernel on `feature/bench` is the cost of policy access.

### WL-MIXED-OLTP on one VAE

| Measure | PH-1 19c | after 0b-1 | open | policy | Target: open / policy |
|---|---|---|---|---|---|
| capacity, operations per second (8 sessions unpaced) | 37.8 | 57.9 | 81.1 | 55.0 | |
| target at 70 % / achieved, operations per second | 26.5 / 24.6 | 40.6 / 36.9 | 56.8 / 42.3 | 38.5 / 37.4 | |
| all operations at 70 %, p50 / p95 / p99, ms | 307 / 423 / 483 | 204 / 302 / 353 | 186 / 264 / 299 | 210 / 296 / 342 | |
| commit to handler start, idle, p50 / p95, ms | 121 / 152 | 104 / 127 | 72.8 / 82.6 | 88.9 / 100.7 | |
| commit to handler start at 70 %, p50 / **p95** / p99, ms (NR-PERF-011: p95 ≤ 500, p99 ≤ 2,000) | 456 / **578** / 659 | 373 / **555** / 643 | 341 / **423** / 470 | 361 / **468** / 592 | met / met (p95 and p99) |
| samples at 70 % (missing) | 63 (0) | 76 (0) | 82 (0) | 77 (0) | |
| subscription, commit request to emit, p50 / p95, ms (NR-PERF-015, PH-4, recorded) | 389 / 627 | 277 / 427 | 258 / 448 | 305 / 465 | |
| errors | 0 | 0 | 0 | 0 | |

### Fairness (tenant B, all operations, ms p50 / p95) and port calls

| Measure | PH-1 19c (fairness rerun) | open | policy |
|---|---|---|---|
| baseline (A idle) | 21.7 / 36.5 | 11.1 / 32.1 | 11.6 / 51.3 |
| A at ten times B, paced | 55.6 / 98.8 (+171 %) | 11.3 / 32.8 (+2 %) | 13.7 / 87.6 (+71 %) |
| A unpaced (16 sessions) | 21.7 / 36.7 (+1 %) | 9.6 / 27.8 (−13 %) | 12.1 / 54.6 (+7 %) |
| A unpaced, limited to 20 requests per second | 30.1 / 46.1 (+26 %) | 11.3 / 30.4 (−5 %) | 14.4 / 55.4 (+8 %) |
| baseline after | 23.5 / 47.1 | 10.8 / 29.6 | 14.0 / 58.6 |
| command port, branch of about 720 objects, p50 / p95 | 174.7 / 189.8 (after 0b-1: 64.7 / 76.8) | 55.2 / 62.8 | 66.2 / 67.5 |
| command port, branch of 300,000 objects, p50 / p95 | 287,032 / 292,754 (after 0b-1: 60.1 / 69.2) | 44.4 / 50.9 | 60.4 / 67.2 |

Fairness has no PH-3 target (NR-PERF-022: ≤ 30 % on ENV-REF-CELL, PH-4). Its phases are
20 s long with 100–200 operations of B each, so its p95 moves by tens of percent between
runs (run 1, open: +41 % in the paced phase; run 3, policy: +128 %).

## 4. The thresholds

| Metric | Target | PH-1 baseline | open | policy |
|---|---|---|---|---|
| MET-PERF-016 (NR-PERF-008): first 100 rows of an indexed filter, p95 ≤ 100 ms — `eq`, `page2`, `range`, `key` through the edge | ≤ 100 ms | met, 60.9–98.4 ms | **met**, 10.3–54.5 ms | **not met**: `eq` 108–122 ms, `range` 107–118 ms, `page2` 182–198 ms; `key` met (12.8–15.0 ms) |
| the same, the page under a row policy (`eq_filter`) | ≤ 100 ms | not met, 182–208 ms | not met, 118–123 ms | not met, 112–120 ms |
| the same, the page denied entirely (`eq_denied`, DEC-074) | ≤ 100 ms | not met, about 2 s | not met, about 1.3 s | not met, about 1.2 s |
| MET-PERF-017 (NR-PERF-011): commit to handler start under WL-MIXED-OLTP at 70 %, p95 ≤ 500 ms | ≤ 500 ms | not met, 578 ms (555 ms after 0b-1) | **met**, 423 ms (run 1: 382 ms) | **met on the quiet machine**, 468 ms; 521 ms with one core busy (run 3), 601 ms under a build (run 2) |
| NR-PERF-011, p99 ≤ 2 s | ≤ 2,000 ms | met, 659 ms | met, 470 ms | met, 592 ms |

Both targets are stated for ENV-REF-SERVER and, for NR-PERF-008, for 10,000,000 objects;
these are workstation results at 300,000 objects, as the baseline was.

## 5. The cost of policy access

| Measure | open | policy | Difference |
|---|---|---|---|
| capacity of the mixed workload, operations per second | 81.1 (run 1: 76.9) | 55.0 (run 3: 59.4) | −32 % (−23 % to −32 % over runs 1, 3, 4 and 5; −18 % in part 6b at 100,000 objects) |
| mean time of the VAE per mixed operation (1 / capacity) | 12.3 ms | 18.2 ms | +5.9 ms |
| page of 100 rows over HTTP (`eq`), p50 | 29.9 ms | 91.5 ms | +61.6 ms, 0.62 ms per row |
| second page of 100 rows over HTTP, p50 | 39.0 ms | 151.7 ms | +112.7 ms |
| key read over HTTP, p50 | 8.2 ms | 10.9 ms | +2.7 ms |
| port call on the dataset branch, p50 | 44.4 ms | 60.4 ms | +16 ms |
| commit to handler start, idle, p50 | 72.8 ms | 88.9 ms | +16 ms |
| commit to handler start at 70 %, p95 | 423 ms | 468 ms | +45 ms (+11 %) |
| all mixed operations at 70 %, p95 | 264 ms | 296 ms | +12 %, at a rate 32 % lower |
| page on the branch with a row policy (`eq_filter`) over HTTP, p50 | 91.5 ms | 93.1 ms | none: that branch is decided row by row in both modes |

## 6. All runs

| Run | Access | Load of the dataset, s | Capacity, operations per second | All operations at 70 %, p50 / p95, ms | Commit to handler at 70 %, p95 / p99, ms | `eq`, `page2`, `range` through the edge, p95, ms |
|---|---|---|---|---|---|---|
| 1 | open | 562 | 76.9 | 164 / 220 | 382 / 407 | 35.7–55.1 |
| 4 | open | 537 | 81.1 | 186 / 264 | 423 / 470 | 35.1–54.5 |
| 2 (disturbed) | policy | 538 | 53.5 | 227 / 397 | 601 / 704 | 117.3–204.6 |
| 3 (one core busy) | policy | 513 | 59.4 | 187 / 292 | 521 / 552 | 119.5–200.3 |
| 5 | policy | 643 | 55.0 | 210 / 296 | 468 / 592 | 107.1–198.4 |

The page latencies under policy access are the same in every run. Commit to handler start
at 70 % varies by about 40 ms between two runs with the same access and follows the load
of the machine, so the margin of 32 ms under the target in run 5 is within the noise of
this measurement: on this machine policy access is at the threshold, not safely below it.

## 7. Reading

1. **Pages under policy access (NR-PERF-008 missed).** Where the grants come from the
   policy set, the query's row filter (DSN-DVM-820) is in force on every branch, as a
   residual post-filter after the index scan (DEC-074): one decision of the policy engine
   per candidate row. A decision costs about 0.6 ms here; `ubos_authz::authorize` builds
   and validates the entities, the context and the request of every decision from JSON
   before the engine evaluates them. A page of 100 rows therefore costs about 60 ms more,
   which is what `eq_filter` has cost since PH-1 on the branch with a row policy. The
   second page costs about twice that addition (+113 ms), which suggests that it decides
   about twice as many rows; this was not examined in the code. The policy in force here
   (`administrators`: the role `admin` may do everything) does not look at the resource at
   all, so all the per-row decisions of a page give the same answer.
2. **Capacity (−30 %).** One actor per VAE answers one request at a time, so every
   millisecond of decision is taken from the throughput: 5.9 ms more per mixed operation.
   Reads cost about 3 ms more each, the queries of the mix (pages of up to 20 rows) and
   the commits of 1–10 objects (each change decided) more.
3. **Commit to handler start (NR-PERF-011 at the threshold).** The handler's commit waits
   in the same queue as the load (reading 4 of the PH-1 report). Under policy access the
   port call of the handler and its commit are decided too (+16 ms idle), and the
   operations in the queue ahead of it are slower. Open access is clearly below the target
   on this machine (382–423 ms); policy access is at it (468–521 ms).
4. **Against the PH-1 baseline.** With open access every measure is better than in PH-1
   step 19c: capacity 81 against 38 operations per second, commit to handler start p95 423
   against 578 ms, pages p95 35–55 against 61–98 ms, a port call on the large branch 44 ms
   against 287 s. Part of this is the work of PH-2 step 0b (reading on demand), part is the
   faster machine. With policy access the mixed workload is still better than the PH-1
   baseline (55 against 38 operations per second, 468 against 578 ms); the ordinary pages
   are worse than the PH-1 baseline (107–198 against 61–98 ms) and miss the target the
   baseline met.

## 8. Recommendation

No kernel code was changed in this part. In order of effect:

1. **Decide a page once where the policy set allows it.** Before the per-row filter,
   evaluate the policy set for the principal, the action `read` and the class with the
   resource unknown (partial evaluation, the option DEC-074 item 1 left open). When the
   result does not depend on the object — as for `administrators` and for every
   role-on-class permit of the default policies — the page needs one decision instead of
   one per row, and the ordinary pages return to the open figures. Only policies that read
   attributes of the row keep the per-row residual.
2. **Make one decision cheaper.** Build the principal entities, the context and the action
   once per request (they are the same for every row), and only the resource entity per
   row. This helps `eq_filter` and `eq_denied` too, which miss the target in both modes
   since PH-1, and the reads and commits of the mixed workload.
3. **Measure NR-PERF-008 and NR-PERF-011 under policy access on ENV-REF-SERVER** when the
   reference runs are made: policy access is the access of a production
   node, so the reference runs should use `--access policy`. Until items 1 and 2 are done,
   MET-PERF-016 is to be read as not met under policy access on the workstation.

These are performance changes in the kernel's authorization path without a change of
semantics; they need a decision of the owner on the phase (PH-3 step 8 or PH-4).

## 9. Checks

| Check | Result |
|---|---|
| Both headline runs complete, 0 errors in the queries and the mixed workload, 0 missing handler samples, 0 lost subscription emits | yes |
| Rows returned: 5,000 per ordinary page kind and binding, 0 for `eq_denied`, in both modes | yes |
| Reports signed by the tool (`signature`, ed25519) | 5 of 5 |
| Databases and the temporary role dropped; the cluster stopped | yes |
| `bash docs/tools/regen_all.sh` | errors 0, warnings 0 |

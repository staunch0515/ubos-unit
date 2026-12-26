# PH-4 step 2, part 2d — the page a row policy refuses as a whole (`eq_denied`)

| Item | Value |
|---|---|
| Scope | DEC-138 item 4 (the residual of DEC-074 and DEC-129 item 2; VER-SCN-4500 step 3): a bounded push-down of the row policy into the query, so that a page the policy refuses as a whole is not read and decided row by row. |
| Result | **`eq_denied` meets MET-PERF-016 (NR-PERF-008, p95 ≤ 100 ms) on this machine at 300,000 objects: p95 12–19 ms in the kernel and through the edge, against 436–531 ms before the change on the same machine and the same day (p50 10–12 ms against 388–505 ms).** The other pages are unchanged within the variation between runs. The rows returned are the same as before in every measured query and in the comparison tests. |
| Environment | development machine (4 vCPU Intel Xeon 2.30 GHz, 16 GB, linux x86_64), PostgreSQL 16.15 with default settings, rustc 1.94.1, release build, 2026-12-26. Other sessions used the machine during the day; the load during each measured run is recorded (section 3) |
| Code | "after": the commit of this part. "before": its base `4a5bcb1` of `claude/adoring-tesla-rwv02j` with one change, the `eq_denied` query added to `ubos-bench query` (the tool had none) |
| Reports | `edge-policy-before.json`, `edge-policy-after.json` (`ubos-edge-bench`, signed by the tool); `runs/` holds the reports of `ubos-bench query` and the load of the machine |

## 1. What changed

Until now a row policy was applied to the candidate rows after the index scan
(DSN-DVM-820, phase notes of PH-1 step 13d and PH-3 part 7e). A query for a value the
policy denies — `from Account where this.country == "C00" order by this.country limit 100`
under a policy that permits no country ending in `0` — read the whole key range in growing
chunks, fetched every object and its version and decided every row, to return nothing:
3,000 rows of 300,000, 0.3–0.5 s.

**The push-down** (DSN-DVM-820, phase note of PH-4 part 2d) answers one question before
the scan: *is every row this query can return denied?* It is built from two analyses, and
the decision itself is taken by the policy engine as before (`cedar-policy`, DEC-021).

1. **What the policies read of a row** (`ubos_authz::Compiled::reads`, beside
   `Compiled::uniform` of part 7e). A policy that can apply to the rows of a class on a
   branch reads attributes only when every `resource` of its conditions is the left side
   of `resource.a`, of `resource has a` or of `resource is T` (without `in`), its scope
   does not name an entity of the row's type, and its conditions name no entity of a
   business class by a literal. Any other policy, and anything the analysis does not
   recognise, ends the push-down. Two rows of a class on a branch that agree in the
   attributes read are decided alike, with the same determining policies.
2. **What the query fixes** (`ubos_query::fixed`). When the `where` is a conjunction of
   `==` and `!=` between a member of `this` and a literal that is not null, every row it
   accepts has the literal of each `==` in that field, and the `where` raises no error on
   any row.

When, for every class the query reads, each attribute the policies read is `class` or
`branch`, a field the entity model does not show, or a field of the type `text`, `enum` or
`boolean` that the `where` fixes, the request is decided once on a row that carries the
fixed values (`ubos_authz::Prepared::decide_fixed`). If the decision is a denial for every
class, the query reads no index row, fetches no object and decides no row; it returns the
empty page (or the empty groups) and logs one summary record. In every other case — a
permitted decision, an attribute the query does not fix, `slug` or `state`, a field of
another type, another form of `where`, a policy the analysis does not read — the query
runs exactly as before.

The policy of the benchmark is not one of the "simple conditions" the plan listed
(`permit … when { !(resource is UBOS::Model::Account) || (resource has country &&
!(resource.country like "C*0")) }`): the push-down does not translate conditions, it lets
the policy engine evaluate them on the fixed values, so the shape of the condition does
not matter — only which attributes it reads.

**Results for the caller.** The rows, the cursor, the groups and `evaluated_at` are those
of the decisions row by row: each row the `where` accepts is denied, and no other row is
returned. Two things differ, both stated in the phase notes:

- **the denials** of such a page are one summary record instead of one record per row
  (DSN-DVM-805, phase note; DEC-138 item 4):
  `{principal, action: "read", branch, resource: {kind: "rows", class, fields}, summary: true, outcome: "deny", policies, at, query}`
  — field names, never values. It is also written when no row has the value asked for:
  the record says the rows asked for are denied, not that there are any;
- **the scan budget**: a page refused before the scan reads nothing, so a query that
  ended in `QRY.SCAN_LIMIT` only because of rows the policy removes now returns its empty
  page.

**The benchmark tool.** `ubos-bench query` gets the query `eq_denied` (it had `eq_filter`
only, whose country is denied in one round of ten). `ubos-edge-bench` is unchanged.

## 2. Before and after

### `ubos-edge-bench --parts query --access policy`, 300,000 objects, through the edge (ms, p50 / p95)

50 rounds, 10 for `eq_denied` (as in part 7e); a fresh database for each run.

| Page | Binding | 7e (run 1, 2026-12-24) | before | after | Target p95 ≤ 100 (NR-PERF-008): before / after |
|---|---|---|---|---|---|
| `eq_denied` | kernel | 415.2 / 444.9 | 505.3 / 531.2 | **10.0 / 12.5** |  |
| `eq_denied` | WebSocket | 394.3 / 459.9 | 492.7 / 507.7 | **11.9 / 19.3** | not met / **met** |
| `eq_denied` | HTTP | 293.9 / 334.2 | 388.0 / 436.3 | **11.4 / 13.0** | not met / **met** |
| `eq_filter` | kernel | 40.2 / 52.5 | 46.3 / 57.9 | 47.9 / 59.9 |  |
| `eq_filter` | WebSocket | 45.4 / 54.1 | 50.9 / 59.8 | 53.8 / 66.6 | met / met |
| `eq_filter` | HTTP | 38.3 / 46.6 | 44.5 / 53.0 | 48.6 / 61.8 | met / met |
| `eq` | kernel | 30.1 / 42.3 | 33.8 / 45.6 | 37.6 / 45.3 |  |
| `eq` | WebSocket | 34.1 / 41.8 | 37.0 / 52.7 | 41.5 / 47.4 | met / met |
| `eq` | HTTP | 25.1 / 30.3 | 30.6 / 40.4 | 34.8 / 39.9 | met / met |
| `page2` | kernel | 32.6 / 41.1 | 38.3 / 48.4 | 42.5 / 54.4 |  |
| `page2` | WebSocket | 38.7 / 46.9 | 44.9 / 58.7 | 51.0 / 59.6 | met / met |
| `page2` | HTTP | 32.4 / 40.9 | 38.4 / 48.7 | 42.1 / 49.5 | met / met |
| `range` | kernel | 32.0 / 39.8 | 36.9 / 46.3 | 40.5 / 48.7 |  |
| `range` | WebSocket | 34.4 / 41.9 | 39.9 / 48.4 | 43.1 / 50.8 | met / met |
| `range` | HTTP | 25.6 / 33.1 | 31.8 / 39.5 | 35.9 / 42.2 | met / met |
| `key` | kernel | 7.6 / 11.2 | 8.9 / 11.5 | 10.0 / 12.9 |  |
| `key` | WebSocket | 7.9 / 13.0 | 10.4 / 13.5 | 11.8 / 14.1 | met / met |
| `key` | HTTP | 6.7 / 8.9 | 8.7 / 10.2 | 10.1 / 12.2 | met / met |

The pages the push-down does not touch are 1–5 ms slower at p50 in the "after" run than
in the "before" run, on every page and binding alike. What this part adds to a query
that is not refused is at most one decision (about 0.1 ms), and only when its `where` has
the form of section 1; the two runs use two databases loaded one after the other, and the
difference is of the size the runs of part 7e showed among themselves. `ubos-bench query`
below, where both binaries read the same database in turn, shows no such difference.

The field `met` of both reports is `false` because only the part `query` was run (the
tool sets it from the mixed workload too); `met_ordinary_pages` is `true` in both.

### `ubos-bench query --backend postgres`, 300,000 objects, the kernel alone (ms, p50 / p95)

One database, loaded once; the two binaries in turn on it (`--reuse`), 50 rounds each,
`eq_denied` in every round. Here `eq_filter` draws any country, so five rounds of fifty
ask for a denied one: that is its p95 before.

| Page | before, run 1 | after, run 1 | before, run 2 | after, run 2 |
|---|---|---|---|---|
| `eq_denied` | 362.5 / 518.6 | **6.6 / 14.9** | 357.5 / 495.0 | **6.5 / 11.2** |
| `eq_filter` | 33.6 / 344.1 | 32.4 / **42.4** | 31.2 / 355.2 | 31.3 / **36.9** |
| `eq` | 31.5 / 35.6 | 28.8 / 38.8 | 29.3 / 56.2 | 28.5 / 36.5 |
| `page2` | 38.3 / 49.1 | 34.8 / 47.2 | 34.3 / 49.4 | 34.4 / 41.1 |
| `range` | 34.7 / 42.2 | 32.0 / 48.4 | 31.7 / 44.5 | 31.3 / 40.8 |
| `key` | 6.2 / 9.6 | 2.9 / 5.6 | 5.8 / 9.5 | 2.7 / 3.8 |
| all pages p95 ≤ 100 ms (`met`) | no | **yes** | no | **yes** |

The run that loaded the database (`runs/query-pg-after-load.json`, 771 s of load with the
tests of this part running beside it) gave `eq_denied` 8.2 / 16.6 ms.

### `ubos-bench query --backend memory`, 100,000 objects (ms, p50 / p95)

| Page | before | after |
|---|---|---|
| `eq_denied` | 77.6 / 83.9 | **1.0 / 1.2** |
| `eq_filter` | 15.2 / 76.1 | 15.3 / **16.2** |

## 3. The load of the machine

Other sessions built and tested on the machine during the day (a load average of 8–14
around 15:30–16:00 UTC). The measured runs were made later and the load was sampled:

| Run | Time (UTC) | Load average (1 min) during the measured queries | Other processes above 3 % of a core |
|---|---|---|---|
| `ubos-bench query` on PostgreSQL, four runs (`runs/load-query-pg.log`) | 16:44–16:46 | 2.4–3.3 | not sampled per process |
| edge, before (`runs/load-edge.log`) | load 16:46–16:57, queries to 17:05 | 2.1 falling to 1.2 | during the load: `forge conform` of this part and `clippy` of another session; during the queries: a `python3` of another session on one core for about four minutes |
| edge, after | load 17:05–17:16, queries to 17:24 | 0.9–1.2 | during the load: the leave demonstration of this part (ended 17:12:37); during the queries: none |

The "before" edge run was therefore the more disturbed of the two. The difference that
matters here — 0.4–0.5 s against 10–20 ms — is far outside that, and it is the same in
`ubos-bench query`, where the two binaries alternated within two minutes on one database.
The figures of the other pages are not a measurement of this part.

## 4. The thresholds

| Metric | Target | PH-3 part 7e | before (this day) | after |
|---|---|---|---|---|
| MET-PERF-016 (NR-PERF-008): first 100 rows of an indexed filter, p95 — the page denied entirely (`eq_denied`), through the edge | ≤ 100 ms | not met, 334–460 ms | not met, 436–508 ms | **met, 13.0–19.3 ms** |
| the same, in the kernel | ≤ 100 ms | not met, 445–475 ms | not met, 495–531 ms | **met, 11.2–14.9 ms** |
| the same, `eq`, `range`, `page2`, `key`, `eq_filter` through the edge | ≤ 100 ms | met | met, 10.2–59.8 ms | met, 12.2–66.6 ms |

The target is stated for ENV-REF-SERVER and 10,000,000 objects; these are workstation
results at 300,000 objects, as in parts 7c and 7e. The cost of the refused page no longer
depends on the number of rows in the key range (it reads none), so it does not grow with
the dataset.

## 5. What is not done (the bound of DEC-138 item 4)

The push-down removes a page as a whole, and only through the equalities of the query.
It does not turn the conditions of a policy into scan predicates. Still filtered row by
row after the scan, within the scan budget:

- a query that does not fix what the policies read — a list of everything under
  `resource.owner == context.principal`, or under
  `resource.readers.contains(context.principal)` (the leave Buk), with no `where` on that
  field;
- a range or an `or` that only partly falls on denied values;
- a `where` with anything besides `==` and `!=` of a field with a literal (an ordering
  comparison, a function, a reference to another object);
- attributes of the types `integer`, `decimal`, `date`, `reference`, `money`, lists, and
  `slug` and `state`.

Acceptance criterion 1 of DSN-DVM-820 in its general form ("a user who can see 1 % of
1,000,000 objects lists them within NR-PERF-008") therefore stays open; it needs
conditions of policies turned into index bounds, and with it a decision on what the
denial log says about rows that were never read. Neither Buk of PH-4 depends on it.

## 6. Checks

| Check | Result |
|---|---|
| Rows returned, before and after: 5,000 per ordinary page kind and binding (also `eq_filter`; 4,500 for `eq_filter` of `ubos-bench query`), 50 for `key`, 0 for `eq_denied` | the same in every report |
| Errors in the queries | 0 in every report |
| Reports of `ubos-edge-bench` signed by the tool | 2 of 2 |
| The page refused before the scan and the page decided row by row: the whole answer equal, the denials equal or one summary record (`a_page_refused_before_the_scan_is_the_page_of_the_rows_decided_one_by_one`: ten policy sets, eighteen forms of `where`, two roles, with and without indexes, the index path and the view path, plain, ordered with a limit, and grouped — 2,880 comparisons) | passes |
| Which pages are refused before the scan, case by case (`the_push_down_refuses_a_page_only_where_the_query_fixes_what_the_policies_read`) | passes |
| The comparison of part 7e (`a_page_decided_once_gives_the_rows_and_the_denials_of_the_rows_decided_one_by_one`) | passes, unchanged |
| `cargo test --workspace --locked`, in memory and on PostgreSQL 16 | 375 passed, 0 failed, each (373 before, and the two tests of this part) |
| `forge conform --standard 1.0.0` (six profiles), in memory and on PostgreSQL | 2,626 pass, 206 not applicable, 0 failures, each |
| `buks/leave/demo/run.py`, in memory and on PostgreSQL | 97 of 97 each |
| `verify/scenarios/web/run.py`, in memory | 87 of 87 |
| `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `python3 docs/tools/check_deps.py`, `python3 crates/ubos-sdk/tools/gen_registry.py --check` | clean, 0 errors |
| `bash docs/tools/regen_all.sh` | errors 0, warnings 0, 0 Must gaps |
| `standard/` | not changed |
| Databases and the temporary role `p2d` dropped | yes |

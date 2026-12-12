# PH-2 step 3, part 3e — balance projections (DEC-098)

| Item | Value |
|---|---|
| Scope | Part 3e of DEC-098: declared balance projections (FR-LEDG-031), freshness (FR-LEDG-033), rebuild from the authoritative entries with a verifier (FR-ANL-021); DSN-DVM-420 (deltas in the flush, checkpoints), DSN-DVM-421 (backdated entries and checkpoints), DSN-DVM-423 (rebuild, verifier). DSN-DVM-422 (generic projections: `min`, `max`, `last`, folds over Definition versions; Should) is not part of this step; `sum` and the count of entries are built. |
| Crates | `crates/ubos-ledger/src/projection.rs` (pure: declarations, delta rows, balances, checksum and differences of the verifier), `crates/ubos-store/src/projection.rs` and migration `0017_balance_projection.sql` (rows, checkpoints, memory and PostgreSQL), `crates/ubos-version` (the flush carries the rows), `crates/ubos-dvm/src/projections.rs` (kernel integration), host API on `Vae`. No finance vocabulary in non-test kernel code (EXIT-2-04); `ubos-ledger` still depends on `ubos-types` only. |
| Standard | BPA 1.0-rc8 is frozen (DEC-096): no clause, schema or vector was changed. The operations are kernel host API (finding P-1). |
| Environment | development workstation (4 vCPU Intel Xeon 2.1 GHz, 15 GB, linux x86_64), PostgreSQL 16 with default settings (`shared_buffers` 128 MB, `fsync` and `synchronous_commit` on) on the same machine, rustc 1.94.1, 2026-12-12. Tests: debug build. Benchmark: **release** build. |

## 1. What was built

| Items | Built |
|---|---|
| FR-LEDG-031, DSN-DVM-420 — declaration | `declare_projection {name, class, group_by?, amounts?, mode?, build?}` over a ledger class. `group_by` names ledger key fields or body fields (default: the ledger key); `amounts` names decimal or money fields (default: the amount fields of the class); the currency of a money amount is always part of the row, so money is never summed across currencies; the number of entries of a group is kept as well. `mode` is `sync` or `async`. Declarations are stored with the VAE (settings key `projections`) and read when the engine opens. `drop_projection`, `projections` (state, watermark and head per branch). |
| FR-LEDG-031, DSN-DVM-420 — maintenance | A `sync` projection is maintained as delta rows `(projection, group key, field, unit, valid_at, cseq, amount)` written in the same flush as the entries (one row per group, field, currency and valid time per commit). The rows are computed where the flush is built, so ordinary commits, merges (the entries a merge appends to the target), reverts (the reversals), restatements, group commits and archive imports are covered by one path. Rows are local to a branch like ledger entries: a branch reads the rows of its parents up to the fork points. |
| FR-LEDG-031, -032 — reads | `balance {projection, key?, branch?, time?/commit?/tag?/tx_time?, asof?, min_commit?, scan?}`: the balances of one group or of all groups at a commit of the branch (transaction time) and a valid time `asof`; a read in the snapshot of a commit includes that commit (acceptance 1 of FR-LEDG-031). |
| DSN-DVM-420, -421 — checkpoints | `checkpoint_projections {name?, branch?, every?}` writes a checkpoint at the head for every group with at least `every` (default 1,000) delta rows since its last checkpoint; it is the task a host runs in the background. A read uses the latest checkpoint whose commit and valid time are within the read's coordinates and adds the later deltas; a backdated delta never changes a checkpoint: reads at or after its commit add it, reads before do not, and the next checkpoint includes it. |
| FR-LEDG-033 — freshness | Every read returns `evaluated_at` (the commit read), `watermark {branch, cseq, commit_id}` (the commit the projection reflects), `fresh` and `source`. An `async` projection is updated only by `rebuild_projection`; a read of a lagging projection returns the balances at its watermark with `fresh: false`, and `projections` shows the lag (watermark and head). `min_commit` (a commit ordinal or identifier) fails with `ANL.PROJECTION_STALE` when the watermark is behind it. The kernel is synchronous and does not wait; the caller retries (open item 3). |
| FR-ANL-021, DSN-DVM-423 — rebuild and verifier | `rebuild_projection {name, branch?}` recomputes the rows of a branch from its ledger entries and replaces rows and checkpoints in one step (PostgreSQL: one transaction; memory: build and swap), so a read never sees a partial rebuild. A `sync` projection declared with `build: false` over existing entries is `pending` on those branches: reads fail with `ANL.PROJECTION_STALE` (or are answered from the entries with `scan: true`) until the rebuild. `verify_projections {name?, branch?}` recomputes the rows from the entries, compares them by an order-independent checksum, reports each differing row (`balance_delta`), each wrong checkpoint (`balance_checkpoint`) and pending branches (`projection_pending`) in the report format of the store verifier. |
| Use by 3a–3c | `ledger_totals` and `ledger_rollup` read a current `sync` projection grouped by exactly the ledger key of the class (with at least the amount fields of the class) instead of the entries of the key; `close_period` reads the balances of its close artefact from such a projection (all groups at the last commit before the period end). Without such a projection, or for reads through a view (commit, tag and transaction-time selectors of a parent line), the entries are read as before. Signatures and results are unchanged (section 2). |
| Storage | Migration `0017_balance_projection.sql`: tables `balance_delta` and `balance_checkpoint` with row-level security like the other kernel tables; the same rows in `MemStore`. `Store` gained `projector`, `set_projector`, `balance_rows`, `delta_rows`, `checkpoint_rows`, `put_deltas`, `checkpoint_deltas`, `drop_deltas` with defaults; `Flush` gained `deltas`. |
| Host API | `Vae::declare_projection`, `drop_projection`, `projections`, `balance`, `rebuild_projection`, `checkpoint_projections`, `verify_projections` (adapter operations of the same names for tests; not operations of STD-CONF-005). `ubos-node` is untouched: no Server routes yet (open item 1). |

## 2. Verification

| Check | Result |
|---|---|
| `cargo test -p ubos-ledger` | 73 pass (65 before); 8 on projections, among them the property test `property_balances_from_deltas_equal_the_sums_of_the_entries` (acceptance 2 of DSN-DVM-420 at the level of the pure functions) |
| `cargo test -p ubos-store` | the unit test of the memory rows (reads with and without checkpoints) passes |
| `cargo test -p ubos-dvm --test projections`, in memory and on PostgreSQL 16 | 9 of 9 on both: `a_sync_projection_reflects_every_commit_at_both_times`, `declarations_are_checked`, `totals_and_rollups_are_the_same_with_and_without_a_projection`, `branches_merges_and_reverts_keep_the_projection_equal_to_the_entries` (random commits, branches, merges and reverts; every balance equals the sum of the entries at random commit and valid-time coordinates), `a_projection_declared_over_existing_entries_is_built_or_pending`, `an_async_projection_names_the_commit_it_reflects` (acceptance of FR-LEDG-033 without the wait), `a_corrupted_projection_is_found_and_rebuilt` (acceptance of DSN-DVM-423 and FR-ANL-021), `a_group_of_commits_writes_its_deltas`, `declarations_survive_a_reopened_vae` (PostgreSQL only) |
| `cargo test -p ubos-dvm` (all), `tests/money.rs` 10 and `tests/posting.rs` 8 also on PostgreSQL | pass; the unit test `a_close_reads_the_same_balances_from_a_projection` compares whole `close_period` results (balances, artefact, tag, commit identifiers) on `main` and on a branch without a projection, with one declared before the entries and with one built after them: identical |
| `cargo test -p ubos-forge --test conformance` | pass (no vector changed) |
| `cargo test -p ubos-node` on the tree rebased onto `c567882` | pass, with `ubos-ledger-suite` in memory: 7 of 7 cases of the ledger routes (totals, roll-ups and close through `/api/v1/ledger/...`); the suite was not run with `--database` |
| `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `check_deps.py`, `regen_all.sh` | clean; errors 0 (three times), warnings 0, 0 Must gaps |

Not verified: the wait of FR-LEDG-033 (not built), acceptance 1 of DSN-DVM-420 (10,000,000 entries on one key on ENV-REF-SERVER; see section 3 and finding P-6), fault injection during a rebuild on PostgreSQL (the rebuild is one transaction; no crash test was written), a UBTP or Server path.

## 3. Benchmark

`ubos-bench balance [--entries N] [--keys K] [--per-commit C] [--rounds R] [--tail T] [--checkpoint-every E] [--backend memory|postgres] [--database URL]` (`crates/ubos-dvm/src/bin/ubos-bench/balance.rs`). One ledger class keyed by a text field with one decimal amount, entries appended in commits of 1,000 with valid dates over 336 days. The run loads N entries without a projection, appends 10 more commits (`before`), reads by scan, declares the projection (which builds it from the entries), reads from the projection and checks that the results are identical, appends 10 commits with the projection in the flush (`with`), writes checkpoints, verifies, drops the projection and appends 10 commits (`after`). The flush overhead is `with` less the mean of `before` and `after`. 50 rounds per read, 5 for the reads of all keys.

Release build, workstation above, 2026-12-12. Times in ms (p50 / p95) unless stated. The JSON reports are in `runs/`; the columns are the first run of each dataset.

| Measure | memory, 100,000 entries, 1,000 keys | PostgreSQL, 100,000 entries, 1,000 keys | PostgreSQL, 1,000,000 entries, 10,000 keys |
|---|---|---|---|
| `ledger_totals` of one key at the head, no projection (scan) | 4.61 / 5.78 | 6.48 / 8.17 | 9.60 / 11.26 |
| the same from the projection | 0.04 / 0.09 | 5.37 / 7.54 | 11 / 14 |
| `ledger_totals` at a valid date in mid-range, scan | 3.91 / 4.30 | 6.01 / 7.33 | 8.31 / 9.63 |
| the same from the projection | 0.03 / 0.05 | 5.04 / 5.97 | 7.33 / 9.18 |
| `balance` of one key (the projection read itself) | 0.04 / 0.07 | 2.18 / 2.89 | 2.34 / 3.21 |
| the same after `checkpoint_projections` (every 100 rows) | 0.02 / 0.02 | 1.72 / 2.47 | 2.54 / 3.15 |
| `balance` of all keys from the projection | 39 / 40 | 48 / 50 | 2176 / 2783 |
| the same by a scan of all entries (`scan: true`) | 698 / 723 | 977 / 1021 | 9805 / 9912 |
| append without a projection, µs per entry (`before` / `after`) | 3529 / 4148 | 3025 / 3194 | 6146 / 5760 |
| append with the projection in the flush, µs per entry | 3732 | 3185 | 5932 |
| flush overhead per append | -106 µs (-2.8 %) | +75 µs (+2.4 %) | -21 µs (-0.4 %) |
| build of the projection from the entries | 1.0 s | 2.5 s | 34.8 s |
| `checkpoint_projections` (keys written) | 0.05 s (1000) | 0.19 s (1000) | 2.13 s (10000) |
| `verify_projections` | 4.1 s | 4.5 s | 1033.8 s |
| results with and without the projection identical; verifier findings | yes; 0 | yes; 0 | yes; 0 |

Reading the numbers:

- **All keys** (the read behind a close artefact): the projection is 8 to 20 times faster at 100,000 entries (48 ms, and 117 ms in the second PostgreSQL run, against about 1 s) and 4.5 times at 1,000,000 (2.2 s against 9.8 s). The read sums every delta row (2,040,000 rows at 1,000,000 entries, because nearly every entry has its own key, commit and valid date here) and does not use checkpoints (open item 5).
- **One key in memory**: about 100 times faster, because the memory store filters all entries of the branch for a key read.
- **One key on PostgreSQL**: no gain in `ledger_totals` in these datasets (5.4 against 6.5 ms at 100,000 entries, 10.5 against 9.6 ms at 1,000,000 — inside the spread). The scan reads only the entries of the key through the primary key of `ledger_entry`, about 100 per key here, and `ledger_totals` spends most of its time outside the balance read (resolution of the branch and commit over several round trips, growing with the commits of the branch): `balance` on the same key takes 2.3 ms. A gain needs many entries per key, and such a dataset could not be loaded in reasonable time (next point).
- **Appends dominate and grow with the entries per key, with or without a projection**: an append reads the whole queue of its ledger key (`ubos-version`, `Repo::append`), so the cost per entry rose from about 1.5 ms at 20 entries per key to about 3 ms at 110 on PostgreSQL, and to about 6 ms at 1,000,000 entries. The 1,000,000-entry run therefore uses 10,000 keys and took 98 minutes, of which 76 for the load; no memory run at 1,000,000 was made (the memory store has no index on the key: the load is quadratic). This is existing behaviour of parts 3a–3d, recorded as finding P-6.
- **Flush overhead**: not resolved by this method. The difference between `with` and the mean of `before` and `after` was +75 µs per entry (+2.4 %) and, in the second run, −36 µs (−1.1 %) on PostgreSQL at 100,000 entries, −21 µs at 1,000,000 and −106 µs in memory: inside the drift between `before` and `after`. The overhead is a few per cent of an append at most.
- **Verifier**: the 1,033.8 s at 1,000,000 entries came from the checkpoint check, which read all recomputed rows once per checkpoint. It now reads the rows of the checkpoint's group only; a second PostgreSQL run at 100,000 entries with that change (`runs/postgres-100k-rerun.json`) verified in 1.6 s instead of 4.5 s. The 1,000,000-entry run was not repeated.
- One first run of `checkpoint_projections` on PostgreSQL took 281 s on a table without statistics (the planner re-evaluated an inlined sub-query per row); the statement now materialises its two sub-queries and took 0.02 to 2.1 s in every later run.

## 4. Findings

BPA 1.0-rc8 is frozen: nothing below was changed in the standard or in a design document.

| ID | Items | Finding | Proposed fix |
|---|---|---|---|
| P-1 | FR-LEDG-031, STD-CLS (class member `projections`), STD-CONF-005 | The standard has no clause or schema for a projection declaration (the class member `projections` is a list of URIs without a schema) and no adapter operations for declaring, reading, rebuilding or verifying. The declaration is therefore kernel host API stored with the VAE, not part of a class or a Buk, and FR-LEDG-031, -033 and FR-ANL-021 (Verification: CONF) have no vectors. | A clause and DAT schema for projection declarations in a ledger class (group fields, amounts, mode), adapter operations and vectors; then move the declaration from the host API into the class. |
| P-2 | FR-LEDG-033, STD-ERR-002 | `ANL.PROJECTION_STALE` is named by the requirement but is not in the error registry; its details (`projection`, `branches` or `watermark` and `min_commit`, `reason`) are the kernel's choice. | Register the code with its details. |
| P-3 | DSN-DVM-420, `04-data.md` (DAT-BalanceDelta, SQL sketch) | The sketch has no column for the summed field (a projection may sum several amount fields, and the count of entries is kept as the pseudo-field `#`), uses `currency char(3)` (a decimal amount has no currency: the column is `unit`, empty for decimals), `valid_at timestamptz` (stored as text in the canonical instant form compared bytewise, as ledger reads compare it), `numeric(38, 18)` (stored unconstrained so that the scale of the entries is kept), `projection uuid` and `key bytea` (the declared name and the canonical JSON of the group values), and orders the key by `valid_at` before `cseq`. | Update the sketch and DAT-BalanceDelta to the migration. |
| P-4 | DSN-DVM-423 | "Writing into a shadow table and swapping atomically" is implemented as one transaction that deletes and inserts the rows of the branch (memory: build and swap); readers never see a partial state, but a rebuild holds its rows in memory and one transaction. | Accept the wording "replaced atomically", or build a streaming shadow table with the Server's background jobs. |
| P-5 | DSN-DVM-421, -423 | Both say PH-1; they are realised here in PH-2 with DSN-DVM-420 (DEC-087 moved FR-LEDG-031 and DSN-DVM-420 only). | Phase notes on both. |
| P-6 | DSN-DVM-420 acceptance 1, `Repo::append` | An append reads all entries of its ledger key (queue and sequence), so appends cost time proportional to the entries of the key and "10,000,000 entries on one key" cannot be loaded; the memory store additionally filters all entries of the branch. Existing behaviour, independent of projections. | Read the last sequence number of the key instead of the queue (and index the key in `MemStore`) before the reference run of the benchmark. |
| P-7 | task scope, DSN-DVM-420 | Valid-date bucketing is not required by any design item and was not built: delta rows keep the valid time of the entries, aggregated per commit. | None, unless measurements on ENV-REF-SERVER ask for buckets. |

## 5. Open items

1. Server: no routes for `balance`, `projections`, `rebuild_projection` and `verify_projections`, and no background job that calls `checkpoint_projections` or refreshes `async` projections (`ubos-node` was out of scope of this part).
2. Declarations are read when an engine opens. A second engine on the same store (another node) learns a new declaration only when it reopens, as with field indexes; until then its commits write no rows for it. `verify_projections` finds the missing rows and `rebuild_projection` repairs them.
3. FR-LEDG-033 "wait up to a timeout": a read with `min_commit` fails at once; the wait belongs to the Server route.
4. `rebuild_projection` (also the refresh of an `async` projection) recomputes a whole branch from its entries in memory; it is neither incremental nor streamed.
5. Reads of all groups do not use checkpoints; the fast paths of `ledger_totals` and `ledger_rollup` are not used for reads through a view (commit, tag or transaction-time selectors on a parent line).
6. Bulk loads that write store rows directly (`ubos-bench load`) write no delta rows; a store wrapper that does not pass the projector on (the `Shared` store of `ubos-sim`) refuses `sync` declarations (`declare_projection` fails rather than leave a projection behind its entries).
7. An `async` projection on a branch whose parent's watermark is behind the fork point is reported stale until the parent is refreshed.
8. The reference runs (ENV-REF-SERVER, 10,000,000 entries, NR-PERF-001) wait for P-6.

---
id: UBS-STD-06
title: BPA Standard — Bitemporal Semantics (TIME)
status: draft
phase: PH-0
depends_on: [UBS-STD-05]
---

# BPA Standard — Bitemporal Semantics (TIME) `[Profile: Bitemporal]`

## 1. Transaction time

### STD-TIME-001 — Transaction time assignment
- **Clause:** The implementation MUST assign `tx_time` to each commit at flush from a hybrid logical clock (HLC). The value MUST be greater than the `tx_time` of the branch head it extends. When the physical clock is behind the HLC by more than the configured bound (default 1 s), the implementation MUST emit `NOD.CLOCK_SKEW`. Clients and logic MUST NOT supply `tx_time`.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-1700…1714
- **Satisfies:** FR-TIME-011, FR-TIME-012, FR-TIME-013
- **Notes:** The HLC is represented as an RFC 3339 instant with microseconds, using the logical counter to break ties in the last microsecond digits.

## 2. Valid time

### STD-TIME-010 — Valid-time periods
- **Clause:** Each Definition version has a valid period `[from, to)`, with `to = null` meaning open. The granularity is `date` or `instant` per class. Date bounds are interpreted in the VAE business time zone (STD-FND-024).
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-1715…1724
- **Satisfies:** FR-TIME-021, FR-TIME-023
- **Notes:** —

### STD-TIME-011 — The timeline of an object
- **Clause:** For object o on branch X, the timeline `TL(o, X, t)` at transaction time t is a list of non-overlapping segments `(period, version)`, sorted by period start. It MUST be computed by applying, in commit order, the timeline operations of all commits on X's history with `tx_time ≤ t`, starting from an empty timeline:

  | Operation (valid part of an update) | Effect on the timeline |
  |---|---|
  | `create(v, from)` | insert `[from, ∞)` → v; the timeline must be empty |
  | `supersede_from(v, d)` | let `e` = the start of the first segment starting after d, or ∞; replace `[d, e)` with v (splitting any segment that contains d) |
  | `set_period(v, a, b)` | if any existing segment intersects `[a, b)` without lying entirely inside `[a, b)`, reject with `TIME.OVERLAPPING_VALIDITY`; otherwise remove the segments inside `[a, b)` and set `[a, b)` → v. `set_period` therefore fills gaps and replaces whole segments; it never splits a segment (DEC-032, OQ-004) |
  | `replace_future(v, d)` | remove every segment starting at or after d; truncate the segment containing d at d; insert `[d, ∞)` → v |
  | `end(d)` | truncate the segment containing d at d; remove every later segment; the object is ended from d |

  A plain update without valid-time parameters is `supersede_from(v, today)` for date granularity, or `supersede_from(v, tx_time)` for instant granularity.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-1725…1774
- **Satisfies:** FR-TIME-022, FR-TIME-025, FR-TIME-051
- **Notes:** The table is the formal model of the bitemporal update semantics. The implementation's `temporal_index` is a materialisation of it (AR-016).

  Since 1.0-rc10 (DEC-105, finding M-7 of PH-2 step 5): a create MAY give a closed period, `valid: {from, to}`. It is `create(v, from)` followed by `end(to)` in the same change, so the object exists for `[from, to)` only; an empty period fails with `MODEL.INVALID_VALUE`. A time-boxed rule attachment (STD-LGS-046) is written this way.

### STD-TIME-012 — As-of resolution
- **Clause:** Reading o on X with `asof = a` and `time = t` MUST return the version of the segment of `TL(o, X, t)` that contains a. If no segment contains a, o is not found at those coordinates (`QRY.NOT_FOUND_AT_TIME` when o exists at other coordinates). The defaults are `a = now` (as a date in the business time zone for date granularity) and `t = head`.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-1775…1799
- **Satisfies:** FR-TIME-031, FR-TIME-051
- **Notes:** Future-dated versions become effective purely by resolution. No job is needed.

### STD-TIME-013 — Consistent coordinates across references
- **Clause:** When a read or query follows references, targets MUST be resolved at the same `(asof, time)` as the source object, unless the reference pins a version. Stored references carry no version pin (STD-ADDR-001); the exception applies to references given with a `commit` or `tag` selector in a query (STD-ADDR-002). A target without a segment at `asof` is omitted (DEC-041).
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-1800…1809
- **Satisfies:** FR-TIME-032
- **Notes:** —

### STD-TIME-014 — Range queries
- **Clause:** A valid-range query `[a, b)` at time t MUST return the segments of `TL(o, X, t)` that intersect `[a, b)`, clipped to it. A transaction-range query `[c, d)` MUST return the commits on X with `c ≤ tx_time < d` that changed o, with their timeline operations. Valid bounds use the granularity of the class, and an empty valid range is rejected (`MODEL.INVALID_VALUE`). The commits on X are those of its first-parent history; changes made by relationship rules report their operation, and merge and revert commits report `merge` and `revert` (DEC-041).
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-1810…1824
- **Satisfies:** FR-TIME-033, FR-QRY-051
- **Notes:** —

### STD-TIME-015 — Evaluation evidence
- **Clause:** Every bitemporal answer MUST carry `evaluated_at`: the commit ID resolved for each branch consulted. Repeating the request with those commit IDs MUST return identical results. `evaluated_at` maps each branch consulted, including the branches of a parent line (STD-VER-080), to its commit ID; a request that carries `evaluated_at` uses exactly those commits and no other selector (DEC-041).
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-1825…1829
- **Satisfies:** FR-TIME-034
- **Notes:** —

## 3. Ledger time `[Profile: Ledger]`

### STD-TIME-020 — Bitemporal inclusion of entries
- **Clause:** An entry e is included in a ledger read at `(asof = a, time = t)` if and only if `e.valid_at ≤ a` (compared at the class granularity) and e's commit has `tx_time ≤ t`. Balance projections MUST produce results equal to aggregating exactly the included entries.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-1830…1849
- **Satisfies:** FR-TIME-024, FR-LEDG-032
- **Notes:** —

## 4. Retroactivity

### STD-TIME-030 — Retroactive changes
- **Clause:** A timeline operation is retroactive when it affects any part of the timeline before the start of the current business day. The commit MUST record, per retroactive change, the affected valid range.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-1850…1859
- **Satisfies:** FR-TIME-041
- **Notes:** —

### STD-TIME-031 — Impact set
- **Clause:** For a retroactive change of object o over the valid range R, the impact set MUST be the transitive closure, over derivation records (STD-TXN-030), of every object version and entry whose derivation used a version of o for an `asof` inside R that is superseded by the change. A version v is superseded for an `asof` a when v is the version at a before the change and not after it. The closure follows every derivation record on the branch whose inputs name an impacted version or entry, at any `asof` (DEC-041).
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-1860…1874
- **Satisfies:** FR-TIME-042
- **Notes:** —

## 5. Rule-version binding

### STD-TIME-040 — Rule binding record
- **Clause:** Each commit MUST reference a `DAT-RuleBinding` that lists the content IDs of:
  - class versions, extension versions and lifecycle versions;
  - governance sheets and decision tables;
  - policies and logic assets.

  These are the items evaluated to validate, decide or compute any change in the commit. `classes` lists the declared class versions of the linearizations of the classes of the changed objects and entries, and the versions of the extension objects applied to them; `logic` lists the logic of the commit's derivation records (STD-TXN-030). Sheets, tables, policies and guards are bound with the Governance profile (DEC-041).
- **Grammar / Schema:** `DAT-RuleBinding`
- **Conformance vectors:** VER-CONF-1875…1884
- **Satisfies:** FR-TIME-061, FR-FLOW-032
- **Notes:** Since 1.0-rc3 (DEC-071): `guards` lists the guard evaluations of the transitions and ports the commit's process executed, `{guard: "<transition>/<name>" | "<port>/<index>", result: true}` (a failed guard stages nothing, so only passed guards reach a commit); `classes` lists the version of the lifecycle object of a changed object's class as `{class: Lifecycle, object_id, class_version}`. Since 1.0-rc7 (DEC-084): `sheets` lists the versions of the governance sheets that apply to the objects the commit enforcement evaluated (STD-LGS-030); a commit that evaluates none omits it.

  Since 1.0-rc10 (DEC-105; findings T-7, T-11, M-1 of PH-2 step 5, B-4 of step 4): `tables` also lists the table versions consulted by `decide` in guards and in computed declarations (STD-LGS-045) and by decision steps of workflows; `attachments` lists the versions of the rule attachments through which a sheet applied or a table version was chosen (STD-LGS-046). The commit that applies a pending change lists the guards, tables and attachments of the deferring process (STD-TXN-060).

```yaml
DAT-RuleBinding:
  classes: { type: list, required: true, description: "content-ids of class and extension versions" }
  sheets: { type: list, required: false, description: "content-ids of sheet versions" }
  tables: { type: list, required: false, description: "content-ids of decision table versions" }
  attachments: { type: list, required: false, description: "content-ids of rule attachment versions (since 1.0-rc10)" }
  policies: { type: list, required: false, description: "content-ids of policy set versions" }
  logic: { type: list, required: false, description: "content-ids of logic asset versions" }
  guards: { type: list, required: false, description: "guard evaluations {guard, result}" }
```

### STD-TIME-041 — Re-evaluation modes
- **Clause:** Re-evaluating logic or rules for valid date d MUST support three modes, and the chosen mode MUST be recorded:
  - `as_originally`: use the rule binding of the original commit;
  - `as_effective`: use the versions whose timelines at the current transaction time cover d;
  - `current`: use head versions.

  `as_effective` MUST be the default for restatements and valid-dated recomputation.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-1885…1899
- **Satisfies:** FR-TIME-063, FR-TIME-064
- **Notes:** Since 1.0-rc8 (DEC-090):
  - **Version per mode.** For a logic asset the versions are those of the asset object:
    - `as_effective` takes the version whose timeline segment covers d;
    - `as_originally` takes the version the original process ran (its journal's logic versions);
    - `current` takes the head.
  - **Recording.** The mode is recorded in the derivation records of the results (STD-TXN-030).
  - **Valid date.** d is the `asof` of the original process.

### STD-TIME-042 — Restatement on a correction branch
- **Clause:** A restatement takes a correcting commit on a branch. It MUST:
  - compute the impact set of that commit (STD-TIME-031);
  - create a branch of kind `correction` from the branch head;
  - re-run, on the correction branch, each process that produced an impacted result, in the order of the processes' first commits, with its recorded invocation and `asof` and the logic versions of the chosen mode (STD-TIME-041, default `as_effective`).

  The results MUST keep the valid times the logic gives them; the source branch is unchanged. The restatement MUST report:
  - the processes re-run;
  - the processes it cannot re-run (results written by direct input with a derivation);
  - for every object the correction branch changed, its old body on the source branch and its new body.

  When the request gives a materiality expression (an L1 boolean over `this`, the new body, and `old`), each change MUST carry its result as `material`.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-1910…1929
- **Satisfies:** FR-TIME-043, DSN-DVM-322
- **Notes:**
  - The correction branch is merged into the source branch through the ordinary merge (STD-VER-050) once the restatement is accepted.
  - A branch name outside the kind `correction` fails with `MODEL.INVALID_VALUE`.
  - Since 1.0-rc8 (DEC-090).
  - Since 1.0-rc9 (DEC-101, finding L-10): **order and seed.** "The order of the processes' first commits" is the order of their first commits on the source branch's first-parent line; processes are not ordered by identifier. A re-run takes the recorded invocation with a new entropy seed, the SHA-256 of `"ubos.restate.v1"`, one zero byte, the 32 bytes of the recorded seed and the UTF-8 name of the correction branch, so that the identifiers it generates differ from those of the original run and are the same in every implementation. The earlier note that a correction branch is protected is withdrawn: the kinds that are protected are those of STD-VER-012, and a restatement runs the logic versions of its mode whether or not they are verified there.
  - **Process (finding R-6).** A restatement is itself a process of kind `job` whose record carries `restatement: {source, branch, mode}`; the result names it as `process_id`. Every re-run is a child of it (`parent_process`, trigger `job`), so the lineage of a restated result leads to the restatement and to the original process.
  - **Failure (finding L-11).** A restatement is not atomic. When a re-run fails, the restatement fails with that error, its process is recorded as `failed`, and the correction branch keeps the commits of the re-runs before it. The source branch is unchanged; the branch is abandoned or the restatement repeated under another branch name (an existing name fails with `TXN.ALREADY_EXISTS`).

  Since 1.0-rc10 (DEC-105, finding E-4 of PH-2 step 4): a restatement is always a recorded process (STD-TXN-001), whatever the process of the request says, because its re-runs are linked to it; an implementation assigns the process identifier when the caller gives none.

## 6. Became-effective events

### STD-TIME-050 — Emission
- **Clause:** For classes that declare `emit_became_effective`, the implementation MUST emit, at least once, a `BecameEffective` event for each version segment start in the future at commit time, when wall-clock time reaches it. If the segment is removed before then, no event is emitted. A segment start is in the future when it is after the commit date (date granularity) or the commit instant. The event is emitted when the wall clock reaches the start and the segment still starts there with the same version, through the outbox (STD-TXN-050) with effect ID `became-effective/<branch>/<object_id>/<start>` (DEC-041).
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-1900…1909
- **Satisfies:** FR-TIME-052
- **Notes:** Since 1.0-rc6 (DEC-083): the event is released without a commit, so its outbox entry carries no `cseq`; an events subscription of UBTP delivers it after the commits of its branch (STD-PROTO-012).

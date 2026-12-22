---
id: UBS-STD-04
title: BPA Standard — State Kinds (KIND)
status: draft
phase: PH-0
depends_on: [UBS-STD-03]
---

# BPA Standard — State Kinds (KIND)

| Kind | Versioned per branch | Merge | Valid time | Written by | Correction |
|---|---|---|---|---|---|
| Definition | yes | three-way (STD-VER-050) | period per version | commit instructions | new version |
| Ledger `[Profile: Ledger]` | append-only per ledger key | append (STD-VER-054) | instant or date per entry | `commit.append`, `commit.reverse`, `commit.adjust` | reversal or adjustment |
| System | yes (kernel services only) | not merged; branch-local | none | kernel services and dedicated instructions | kernel state transitions |
| RawDocument | yes | whole-value (conflict if both sides changed) | period | commit instructions | new version |

## 1. Definition kind

### STD-KIND-001 — Definition semantics
- **Clause:** Objects of Definition kind MUST follow STD-OBJ-002. Every version carries a valid-time period, and versions participate in diff, three-way merge and revert. Updates MUST name a base version (STD-TXN-020).
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-1000…1009
- **Satisfies:** FR-MODEL-052
- **Notes:** —

## 2. Ledger kind `[Profile: Ledger]`

### STD-KIND-020 — Ledger entry schema
- **Clause:** Each ledger entry MUST conform to `DAT-LedgerEntry`. Its entry hash is computed over the canonical entry with domain tag `ubos.entry.v1`, excluding `seq` and `source_seq`, which are assigned by the branch. Entries are immutable after commit.
- **Grammar / Schema:** `DAT-LedgerEntry`
- **Conformance vectors:** VER-CONF-1020…1039
- **Satisfies:** FR-MODEL-053, FR-LEDG-011, FR-LEDG-012
- **Notes:** Excluding the sequence from the hash lets the same entry be appended on another branch after a merge without changing its identity. Since 1.0-rc12 (DEC-117, finding DM-4): the ledger read (`read_ledger` of the adapter, `ledger` of UBTP) without `ledger_key` gives every entry of the class at the coordinates in posting order — by the ordinal of the commit that appended it, then by the canonical ledger key, then by `seq` — each with its `ledger_key` and `cseq`; `asof` filters as for one key. A class that is not a Ledger class is `MODEL.REFERENCE_INVALID`.

```yaml
DAT-LedgerEntry:
  entry_id: { type: text, required: true, description: "UUID of the entry" }
  class: { type: text, required: true, description: "ledger class URI" }
  class_version: { type: text, required: true, description: "content-id of the class version" }
  ledger_key: { type: map, required: true, description: "values of the declared ledger key fields" }
  seq: { type: integer, required: true, description: "branch-assigned sequence within the ledger key (1-based, gap-free)" }
  source_seq: { type: composite, required: false, description: "{branch, seq} on the branch where first appended, after merges" }
  valid_at: { type: text, required: true, description: "date or instant of business effect" }
  body_ref: { type: text, required: true, description: "content-id of the body (amounts and other fields)" }
  corrects: { type: list, required: false, description: "entry_ids corrected by this entry" }
  provenance_ref: { type: text, required: false, description: "content-id of the derivation record for logic-produced entries (STD-TXN-030, DEC-041)" }
  correction_type: { type: enum, required: false, description: "reversal | adjustment | repost" }
  posting_group: { type: text, required: false, description: "group id for double-entry balancing" }
  source_refs: { type: list, required: false, description: "canonical URIs of originating objects" }
```

### STD-KIND-021 — Append-only enforcement
- **Clause:** The only instructions that create ledger entries MUST be `commit.append`, `commit.reverse` and `commit.adjust`. Any update or end instruction targeting an entry MUST fail with `LEDG.IMMUTABLE_ENTRY`.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-1040…1049
- **Satisfies:** FR-LEDG-012, FR-MODEL-053
- **Notes:** —

### STD-KIND-022 — Gap-free sequences
- **Clause:** On each branch, entries of one `(class, ledger_key)` MUST be numbered 1, 2, 3, … in commit order, without gaps or duplicates, including under concurrent appends and crashes. A sequence number becomes visible only with the commit that assigns it.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-1050…1069
- **Satisfies:** FR-LEDG-041, FR-LEDG-042
- **Notes:** Implementations typically allocate sequences inside the flush transaction from a locked counter (DEC-020).

### STD-KIND-023 — Reversal
- **Clause:** `commit.reverse(entry_id, reason)` MUST append an entry with every amount field negated, `corrects = [entry_id]`, `correction_type = reversal`, and `valid_at` equal to the original's unless specified. An entry that is already reversed MUST NOT be reversed again (`LEDG.ALREADY_REVERSED`). A reversal entry MUST NOT be reversed (`LEDG.REVERSAL_NOT_REVERSIBLE`).
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-1070…1084
- **Satisfies:** FR-LEDG-021, FR-LEDG-023
- **Notes:** —

### STD-KIND-024 — Double entry
- **Clause:** For ledger classes with `double_entry: true`, all entries sharing a `posting_group` within one commit MUST balance (the sum of signed amounts is zero per currency). Otherwise the commit MUST fail with `LEDG.UNBALANCED`.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-1085…1094
- **Satisfies:** FR-LEDG-051, DSN-DVM-440
- **Notes:** Since 1.0-rc9 (DEC-101, finding L-7, L-8): 
  - **Fields.** Each balancing amount field balances on its own: for every such field, the signed amounts of the group sum to zero per currency (a decimal field has one sum). The balancing fields are those named by `ledger.balance` of the class, a subset of its `amounts`; without `balance`, all amount fields. An entry without a value in a field adds nothing to it.
  - **Scope.** A posting group belongs to one ledger class: entries of different classes with the same `posting_group` are different groups. An entry without a `posting_group` is a group of its own.
  - **Reversals.** A reversal entry has the `posting_group` `<group>/reversal` of the entry it reverses, so the reversals of a whole group in one commit balance, and the reversal of a part of a group fails.
  - **Details.** The error carries `details.groups`, a list of `{scope, posting_group, differences}` in the order of class and group; `scope` is the class, and `differences` lists `{field, currency, difference}` for every sum that is not zero, in the order of field and currency (`currency` is null for a decimal field; `difference` is the sum, at the minor units of the currency for money).

### STD-KIND-025 — Periods
- **Clause:** A ledger class MAY declare a `period_scope`. Period objects with states `open`, `closing` and `closed` then govern the entries whose posting date falls in them. Appends with a posting date in a `closed` period MUST fail with `LEDG.PERIOD_CLOSED`. The posting date is the date of the commit's transaction time in the VAE business time zone, unless the class declares a posting-date field.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-1095…1109
- **Satisfies:** FR-LEDG-061
- **Notes:** Since 1.0-rc8 (DEC-090):
  - **Period class.** A period class has the fields `start` and `end` (dates; the period is the half-open interval `[start, end)`) and `state`.
  - **Transitions.** A period object may be created in any state. An update moves its `state` only between `open` and `closing`, otherwise `MODEL.CONSTRAINT_VIOLATED`. `closing` is a soft close: appends still commit, and governance sheets may restrict who appends.
  - **Closing and reopening.** A period enters `closed` only through `close_period` (STD-KIND-026). It leaves `closed` only through `reopen_period`, which states a reason (`MODEL.DECLARATION_INCOMPLETE` without one) recorded with the commit's process, and returns the period to `open`. Its close artefacts stay.
  - **Corrections.** A correction of an entry of a closed period is appended with a posting date in an open period; the correcting entry keeps the `valid_at` of the original (STD-KIND-023).

### STD-KIND-026 — Close artefacts
- **Clause:** Closing a period in `closing` MUST be one commit that:
  - sets the period's state to `closed`;
  - creates a close artefact, an object of the System class `CloseArtefact`.

  The commit's process records the close, and the implementation MUST then create a signed tag `close-<period slug>-<n>` on the closing commit, where `n` counts the closes of the period from 1. The artefact MUST hold:
  - the period (`period`, `period_slug`, `start`, `end`);
  - the sequence `n` and the tag;
  - `as_of` = `{cseq, commit_id, root}` of the commit the close extends;
  - `balances`: for every ledger key of the classes the period scopes, the number of entries and the sum of each amount field over the entries whose posting date is before `end`, as of that commit.

  Close artefacts MUST NOT be created or changed by commits (`LOGIC.FORBIDDEN_TARGET`, STD-KIND-040). A report "as closed" reads the artefact; later corrections do not change it.
- **Grammar / Schema:** `DAT-CloseArtefact`
- **Conformance vectors:** VER-CONF-1110…1119
- **Satisfies:** FR-LEDG-062, DSN-DVM-443
- **Notes:**
  - Balances are ordered by class and canonical ledger key. A decimal amount sums to a decimal. A money amount sums to a list of money values, one per currency in currency order, each at the minor units of its currency.
  - Closing a period not in `closing` fails with `MODEL.CONSTRAINT_VIOLATED`; naming an object of a class that no ledger class scopes fails with `MODEL.INVALID_VALUE`.
  - The seal of STD-PROOF-055 is added when that clause is released (PH-5); until then the signed tag binds the closing commit. Since 1.0-rc8 (DEC-090).
  - Since 1.0-rc9 (DEC-101, finding L-11): **failure.** The tag name is checked before the closing commit: when a tag of that name exists (also a deleted one), the close fails with `VER.TAG_IMMUTABLE` and nothing is committed. The closing commit and the tag are two steps and not one atomic change: when the tag cannot be created after the commit, the period is closed, the artefact names the tag, and creating the missing signed tag (STD-VER-060) completes the close.
  - **Posting dates.** The posting date of an entry is the date of the commit on the branch's first-parent line that brought the entry to the branch. An entry merged from another branch is therefore posted on the date of the merge commit, not on the date of the commit that appended it on the source branch (finding L-11).

```yaml
DAT-CloseArtefact:
  period: { type: text, required: true, description: "object id of the period" }
  period_slug: { type: text, required: true, description: "slug of the period" }
  sequence: { type: integer, required: true, description: "1 for the first close of the period, then 2, 3 …" }
  start: { type: date, required: true, description: "start of the period" }
  end: { type: date, required: true, description: "end of the period (exclusive)" }
  tag: { type: text, required: true, description: "close-<period slug>-<sequence>" }
  as_of: { type: map, required: true, description: "{cseq, commit_id, root} of the commit the close extends" }
  balances: { type: list, required: true, description: "{class, ledger_key, entries, amounts} per ledger key" }
```

### STD-KIND-027 — Matching
- **Clause:** Matching pairs the entries of two ledger sides (`left` and `right`, each a ledger class and optionally one ledger key) under a list of rules evaluated in priority order (`DAT-MatchingRule`). A rule names:
  - its `kind` (`one_to_one`, `one_to_many` or `many_to_one`);
  - `equal`, the field pairs whose values MUST be equal;
  - `amount`, the amount field of each side;
  - `tolerance`, the largest absolute difference of the amounts per currency (default 0);
  - `window_days`, the largest distance of the `valid_at` dates (default 0);
  - `negate`, which compares the left amount with the negated right amount.

  The candidates are the entries of each side that no active match record of the match set references (STD-KIND-028), ordered by `valid_at` and then `entry_id`. The rules MUST be applied as follows:
  - **One-to-one.** For each left entry in order, the first right entry that satisfies the rule is matched.
  - **One-to-many.** For each left entry in order, all unmatched right entries that satisfy `equal` and `window_days` form the group, and it is matched when the sum is within the tolerance.
  - **Many-to-one.** As one-to-many, with the sides exchanged.

  Amounts in different currencies never match. The result MUST list the matches (`rule`, `rule_ref`, `left`, `right`) in the order made and the breaks (the unmatched entries of each side, in candidate order). The same inputs MUST give the same result.
- **Grammar / Schema:** `DAT-MatchingRule`
- **Conformance vectors:** VER-CONF-1165…1184
- **Satisfies:** FR-LEDG-071, DSN-DVM-445
- **Notes:**
  - `rule_ref` is the content ID (`ubos.chunk.v1`) of the rule as given, the rule version of FR-LEDG-073.
  - A group is formed only from entries whose `equal` fields are identical. Matching does not search for a subset of entries that sums to the amount, so its cost grows with the number of entries rather than exponentially.
  - A rule without an `id` or a `kind`, or without `amount`, fails with `MODEL.DECLARATION_INCOMPLETE`; duplicate rule ids, a negative tolerance or window fail with `MODEL.INVALID_VALUE`.
  - Since 1.0-rc8 (DEC-090).
  - Since 1.0-rc9 (DEC-101, finding L-12): an entry without a value in the rule's amount field never matches under that rule and stays a break. The fields named by `equal` and `amount` MUST be fields of the class of their side (body or ledger key), and the amount fields decimal or money; otherwise the run fails with `MODEL.INVALID_VALUE`.

```yaml
DAT-MatchingRule:
  id: { type: text, required: true, description: "rule name, unique in the list" }
  kind: { type: enum, required: true, description: "one_to_one | one_to_many | many_to_one" }
  equal: { type: list, required: false, description: "[left field, right field] pairs that must be equal" }
  amount: { type: list, required: true, description: "[left amount field, right amount field]" }
  tolerance: { type: decimal, required: false, description: "largest absolute difference per currency; default 0" }
  window_days: { type: integer, required: false, description: "largest distance of the valid_at dates in days; default 0" }
  negate: { type: boolean, required: false, description: "compare the left amount with the negated right amount" }
```

### STD-KIND-028 — Match records
- **Clause:** A committed matching run MUST append one entry of the genesis ledger class `MatchRecord` per match. Its ledger key is `{match_set}`, and its body holds:
  - `left` and `right`, the matched entry ids;
  - `rule` and `rule_ref`;
  - `actor`, the initiator of the process.

  Its `entry_id` is derived from the record's content. An unmatch MUST append a new record with the same `left`, `right` and rule, `unmatches` naming the record it undoes and an optional `reason`. The undone record stays, and its entries become candidates again. A record is active when it is not an unmatch and no unmatch names it.
  - Undoing a record that is not active fails with `MODEL.CONSTRAINT_VIOLATED`.
  - An unknown record fails with `IAM.NOT_FOUND`.
  - Match records MUST NOT be appended by commits (`LOGIC.FORBIDDEN_TARGET`).
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-1185…1199
- **Satisfies:** FR-LEDG-073, DSN-DVM-445
- **Notes:**
  - The derived `entry_id` is the UUID (version 8, RFC 9562) whose hexadecimal digits are the first 32 digits of the SHA-256 of the canonical JSON `["ubos.match.v1", body]`, with the version and variant bits set. The same match in the same set therefore has the same identifier.
  - Since 1.0-rc8 (DEC-090).
  - Since 1.0-rc9 (DEC-101, finding L-12): **matching again.** When the derived identifier of a new match record is that of a record already in the set (the same match was recorded and undone), the record carries `supersedes`, the identifier of the unmatch record that freed its entries, and its identifier is derived from the body with that member. A match can therefore be recorded again after every unmatch.
  - **No other writes.** Match records are written only by `match` and `unmatch`: `append`, `reverse` and `adjust` of a match record in a commit fail with `LOGIC.FORBIDDEN_TARGET`, and so does a revert (STD-VER-070) of a commit that appended match records; a match is undone by `unmatch` (finding L-12).

### STD-KIND-029 — Exchange rates and conversion
- **Clause:** Exchange rates are objects of the genesis Definition class `FxRate` (`DAT-FxRate`), or of a class below it. One object holds one series `(source, from, to, rate_type)`; its valid time is the rate date, and a version says that one unit of `from` is `rate` units of `to` from its valid-from date until the next version. On commit, `from` and `to` MUST be different ISO 4217 codes and `rate` MUST be greater than zero (`MODEL.INVALID_VALUE`).

  The rate of a pair at coordinates (a branch, a commit and a valid date, by default today) MUST be the version valid on the date, as known at the commit, of the series that converts `from` to `to` and matches the `source` and `rate_type` asked for.
  - When no series has a version valid on the date, the read MUST fail with `MODEL.CURRENCY_MISMATCH` and the details `{from, to, date}`.
  - When several series qualify, the read MUST fail with `MODEL.INVALID_VALUE`: the caller names the source and the rate type.
  - An inverse or a cross rate is never derived.

  A conversion multiplies the amount by the rate and MUST round the result to the minor unit of the target currency, `half_even` unless another rounding mode is given. Its result MUST carry the rate reference (`DAT-RateReference`): the rate, its series, the object and the version that hold it and the valid period of that version. A conversion given a rate version MUST use that version, whatever was recorded since; a version that is not a version of a rate object fails with `MODEL.REFERENCE_INVALID`, one of another pair with `MODEL.CURRENCY_MISMATCH`. A conversion to the currency of the amount returns the amount with `rate: null`.
- **Grammar / Schema:** `DAT-FxRate`, `DAT-RateReference`
- **Conformance vectors:** VER-CONF-2700…2724
- **Satisfies:** FR-LOC-022, FR-LEDG-053, DSN-DVM-409, DSN-DVM-410
- **Notes:**
  - The class is below `DataObject` with the write policy of data objects; a Buk refines it (for example to `change_set`) by a class below it. The series is the natural key of the class.
  - Adapter operations `fx_rate` and `convert` (STD-CONF-005). The valid period of a rate reference is `{from, to}` of the version's valid-time segment (`to` is null while no later rate is recorded).
  - Since 1.0-rc9 (DEC-101, findings L-2, L-5).

```yaml
DAT-FxRate:
  source: { type: text, required: true, description: "who publishes the series" }
  from: { type: text, required: true, description: "ISO 4217 code of the currency converted from" }
  to: { type: text, required: true, description: "ISO 4217 code of the currency converted to" }
  rate_type: { type: text, required: true, description: "kind of rate, for example spot or month_end" }
  rate: { type: decimal, required: true, description: "units of `to` per unit of `from`; greater than zero" }
  fixing_time: { type: instant, required: false, description: "when the rate was fixed" }
```

```yaml
DAT-RateReference:
  rate: { type: decimal, required: true, description: "the rate used" }
  from: { type: text, required: true, description: "currency converted from" }
  to: { type: text, required: true, description: "currency converted to" }
  source: { type: text, required: true, description: "source of the series" }
  rate_type: { type: text, required: true, description: "rate type of the series" }
  fixing_time: { type: instant, required: false, description: "fixing time of the version, when recorded" }
  object_id: { type: text, required: true, description: "object that holds the series" }
  uri: { type: text, required: false, description: "canonical URI of the object at the coordinates" }
  version: { type: text, required: true, description: "version that holds the rate" }
  valid: { type: map, required: false, description: "{from, to} of the version's valid-time segment" }
```

### STD-KIND-030 — Business calendars
- **Clause:** Business calendars are objects of the genesis Definition class `BusinessCalendar` (`DAT-BusinessCalendar`), or of a class below it. A calendar declares its weekend days (ISO weekdays, Monday = 1), its holidays, the calendars it is the union of, and optionally a cut-off (`cutoff_time` in the zone `cutoff_tz`, declared together, else `MODEL.INVALID_VALUE`).

  The calendar value at coordinates (a branch, a commit and a valid date, by default today) MUST be resolved from the versions valid on the date:
  - its weekend days and holidays are its own together with those of every calendar of `union`, resolved the same way;
  - a calendar that declares no `weekend` has Saturday and Sunday, unless it is a union: then its weekend days come from its members;
  - a member that is not valid at the coordinates fails with `MODEL.REFERENCE_INVALID`, a calendar that includes itself with `MODEL.CONSTRAINT_VIOLATED`.

  A read of a calendar MUST report the versions it was resolved from. A calendar unknown on the branch is `IAM.NOT_FOUND`; one with no version valid on the date is `QRY.NOT_FOUND_AT_TIME`. Business-day arithmetic on a stored calendar MUST give the results of the L1 calendar functions (STD-EXPR-005) on the resolved value. The cut-off instant of a date is the instant of the cut-off time in its zone on the date, or on the next business day when the date is not one. The effective date of an instant is its local date in the cut-off zone when that date is a business day and the instant is not after its cut-off, else the next business day.
- **Grammar / Schema:** `DAT-BusinessCalendar`
- **Conformance vectors:** VER-CONF-2725…2744
- **Satisfies:** FR-LOC-041, FR-LOC-042, DSN-DVM-447
- **Notes:**
  - Adapter operations `calendar` and `business_day` (STD-CONF-005). A cut-off given with the request replaces the declared one; without either, `cutoff` and `effective_date` fail with `MODEL.INVALID_VALUE`.
  - A union resolves at most eight levels deep.
  - Since 1.0-rc9 (DEC-101, findings L-2, L-5).
  - Since 1.0-rc12 (DEC-117, finding K11-5): a calendar MAY state `time_zone`, the IANA zone in which its days begin and end (`UTC` when absent); a union does not take the zone of its members. It is used where a date has to become an instant: the due date of a workflow timer (STD-TXN-091).

```yaml
DAT-BusinessCalendar:
  name: { type: text, required: true, description: "display name" }
  weekend: { type: list, required: false, description: "ISO weekdays 1…7 that are not business days; default [6, 7] unless the calendar is a union" }
  holidays: { type: list, required: false, description: "dates that are not business days" }
  union: { type: list, required: false, description: "references of the calendars whose days are included" }
  cutoff_time: { type: time, required: false, description: "cut-off time of a business day" }
  cutoff_tz: { type: text, required: false, description: "IANA time zone of the cut-off" }
  description: { type: text, required: false, description: "free text" }
  time_zone: { type: text, required: false, description: "IANA time zone in which the days of the calendar begin and end; default UTC (since 1.0-rc12)" }
```

### STD-KIND-031 — Hierarchies of ledger keys, totals and roll-ups
- **Clause:** The total of a ledger key at coordinates (a branch, a commit and optionally a valid time) MUST be, for every amount field of the class, the sum over the entries of the key at the commit whose `valid_at` is not after the valid time. A decimal field has one total. A money field is totalled per currency and never across currencies: its total is the list of money values in currency order, each at the minor units of its currency. A field without a value in any entry totals to an empty list.

  The nodes of a hierarchy of ledger keys are objects of the genesis Definition class `LedgerNode` (`DAT-LedgerNode`), or of a class below it. A node names the node above it (`parent`), may refuse entries (`posting: false`) and may list the currencies it accepts. What a node means is declared by the class below `LedgerNode`. A commit that would put a node below itself MUST fail with `MODEL.CONSTRAINT_VIOLATED`.

  A ledger class posts to a hierarchy when a field of its ledger key is a reference whose target class is `LedgerNode` or below it. An append to such a class MUST fail with `MODEL.CONSTRAINT_VIOLATED` when, at the entry's valid time, the node it names has a node below it, declares `posting: false`, or lists currencies that do not include the currency of a money amount of the entry.

  The hierarchy at coordinates is the forest of the nodes valid on the date, numbered in pre-order with the children of a node in the order of their canonical URIs; the nodes below a node are then the interval `[lo, hi]` of its position. The roll-up of a node MUST be the totals over the entries posted to the node and to every node below it, with the values of the other key fields as given, over the hierarchy valid on the date. The result MUST name the versions of the nodes it was computed over.
- **Grammar / Schema:** `DAT-LedgerNode`
- **Conformance vectors:** VER-CONF-2745…2769
- **Satisfies:** FR-LEDG-052, DSN-DVM-409, DSN-DVM-441
- **Notes:**
  - Adapter operations `ledger_totals`, `ledger_hierarchy` and `ledger_rollup` (STD-CONF-005). An unknown node, or a node whose parent is not valid at the coordinates, is `MODEL.REFERENCE_INVALID`; a class that is not a ledger class, or whose key references no nodes, is `MODEL.INVALID_VALUE`.
  - The hierarchy is checked when a node is written, at the valid-from date of the written version. A node that receives a child after entries were posted to it keeps its entries; they count in its own totals.
  - Since 1.0-rc9 (DEC-101, findings L-2, L-5, D-2).

```yaml
DAT-LedgerNode:
  parent: { type: reference, required: false, description: "the node above; absent for a root" }
  posting: { type: boolean, required: false, description: "false: no entries are posted to the node even while it is a leaf" }
  currencies: { type: list, required: false, description: "ISO 4217 codes the entries of the node may carry; empty or absent: any" }
  name: { type: text, required: false, description: "display name" }
  description: { type: text, required: false, description: "free text" }
```

### STD-KIND-032 — Idempotent ingestion
- **Clause:** Ingestion appends the lines of a delivered statement to one ledger key of a ledger class, each line once however often the statement is delivered. A delivery names its `source`, the `statement` and the lines, each with its number, body and optional `valid_at`. For every line the implementation MUST derive:
  - the ingestion key, the content ID (`ubos.chunk.v1`) of `["ubos.ingest.v1", source, ledger_key, statement, line, h]`, where `h` is the content ID (`ubos.chunk.v1`) of `{class, body, valid_at}` (`valid_at` null when absent);
  - the entry identifier, the derived UUID (STD-KIND-028) of `["ubos.ingest.v1", key]`.

  Each line MUST be appended by a commit of its own whose idempotency key is the ingestion key (STD-TXN-040). A line whose key is known, or whose entry exists on the branch, MUST be reported as a duplicate and append nothing. The result MUST list every line with its entry identifier and whether it was a duplicate, and count the lines ingested and the duplicates. A line that fails stops the delivery with its error; the lines before it stay, and a repeated delivery continues after them.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-2770…2784
- **Satisfies:** FR-LEDG-074, DSN-DVM-446
- **Notes:**
  - Adapter operation `ingest` (STD-CONF-005). A changed line (another body or valid time under the same number) has another key and is appended as a new entry; the correction of the earlier line is a reversal (STD-KIND-023).
  - A delivery without `class`, `source`, `statement`, `ledger_key` or `lines`, or a line without its number or body, fails with `MODEL.DECLARATION_INCOMPLETE`.
  - Since 1.0-rc9 (DEC-101, findings L-5, D-5).

### STD-KIND-033 — Balance projections
- **Clause:** A ledger class MAY declare balance projections (`projections`, a list of `DAT-Projection`). A projection has a name that is unique in the VAE, groups the entries of its class by `group_by` (fields of the ledger key or of the body; by default the ledger key) and sums `amounts` (decimal or money fields; by default the amount fields of the class). A declaration that names an unknown field, an amount field of another type or a mode other than `sync` and `async`, or a second projection of the same name, MUST fail with `MODEL.INVALID_VALUE` when the class is loaded.

  A balance read at coordinates (a branch, a commit and optionally a valid time) MUST return, for one group or for every group in the order of the canonical JSON of the group values, the number of entries and the total of every summed field (STD-KIND-031) over the entries of the class at the commit the projection reflects whose `valid_at` is not after the valid time. The balances of a projection MUST equal the balances summed from the entries at that commit.
  - A `sync` projection reflects every commit with the commit itself.
  - An `async` projection MAY lag: it reflects the commit of its watermark, which never exceeds the commit read.
  - The result MUST name the commit the read was evaluated at, the watermark `{branch, cseq, commit_id}` and `fresh`, which is true when the watermark is the commit read.
  - A read that asks for at least a commit (`min_commit`) MUST fail with `ANL.PROJECTION_STALE` and the details `{projection, min_commit, watermark}` when the watermark is before it.
  - A read with `scan` MUST sum the entries at the commit read, whatever the state of the projection.

  A rebuild MUST recompute the stored state of a projection from the ledger entries and replace it atomically: a concurrent read sees the state before or after the rebuild. After a rebuild the projection reflects the head of the branch.
- **Grammar / Schema:** `DAT-Projection`
- **Conformance vectors:** VER-CONF-2785…2814
- **Satisfies:** FR-LEDG-031, FR-LEDG-033, FR-ANL-021, DSN-DVM-420, DSN-DVM-421, DSN-DVM-423
- **Notes:**
  - Adapter operations `projections`, `balance`, `rebuild_projection` and `verify_projections` (STD-CONF-005). The state of a projection on a branch is `current` or `lagging`; an implementation that has not built a `sync` projection on a branch reports `pending` and answers its reads with `ANL.PROJECTION_STALE` and the details `{projection, branches, reason}` until it is rebuilt.
  - The watermark of an `async` projection on a branch starts at the head when the projection is declared, and at the fork point for a branch created later. How and when an implementation advances it is not standardised; a rebuild advances it to the head.
  - How the projection is stored (delta rows, checkpoints) is not standardised.
  - An unknown projection is `IAM.NOT_FOUND`; a `key` that does not give exactly the group fields is `MODEL.INVALID_VALUE`.
  - Since 1.0-rc9 (DEC-101, findings P-1, P-2, P-4).

  Since 1.0-rc10 (DEC-105, findings E-7, E-8 of PH-2 step 4): the name of a projection is a slug (STD-FND-016); a declaration without a name fails with `MODEL.DECLARATION_INCOMPLETE` and one with another name with `MODEL.INVALID_NAME`. The result of `verify_projections` MAY carry members beyond `findings` (counts of what was checked, say); vectors compare `findings`.

```yaml
DAT-Projection:
  name: { type: text, required: true, description: "name, unique in the VAE" }
  group_by: { type: list, required: false, description: "fields of the ledger key or of the body; default: the ledger key" }
  amounts: { type: list, required: false, description: "decimal or money fields to sum; default: the amount fields of the class" }
  mode: { type: enum, required: false, description: "sync | async; default sync" }
```

## 3. System kind

### STD-KIND-040 — System-kind objects
- **Clause:** Objects of System kind MUST be written only by kernel services and by instructions dedicated to them (for example `emit.event` creates delivery jobs). Generic `commit.*` instructions targeting System-kind objects MUST fail with `LOGIC.FORBIDDEN_TARGET`. System-kind objects are branch-local and never merged.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-1120…1129
- **Satisfies:** FR-MODEL-054
- **Notes:** —

## 4. RawDocument kind

### STD-KIND-060 — RawDocument semantics
- **Clause:** Bodies of RawDocument objects MAY be any canonical JSON within size limits. Only envelope fields and fields declared on the class are validated. L1 expressions, selectors, projections and ports MUST NOT reference undeclared content paths (`RULE.UNTYPED_ACCESS`). A declared parser (L2 or L3) MAY read the content and produce typed objects. On merge, a RawDocument conflicts whenever both sides changed its body.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-1140…1154
- **Satisfies:** FR-MODEL-055
- **Notes:** —

## 5. Kind stability

### STD-KIND-080 — Immutable kind
- **Clause:** A class's kind MUST NOT change once any object of the class, or of any subclass, exists on any branch of the VAE (`MODEL.KIND_IMMUTABLE`).
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-1160…1164
- **Satisfies:** FR-MODEL-056
- **Notes:** —

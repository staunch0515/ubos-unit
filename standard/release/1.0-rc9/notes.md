# BPA 1.0.0-rc9 — Release notes

Release candidate 9 of BPA 1.0 (PH-2 step 4a, DEC-101): BPA 1.0-rc8 corrected by the findings
of the formal model of approvals (PH-2 step 2) and of the kernel parts 3a–3f (PH-2 step 3).
Tag `bpa-v1.0.0-rc9`, signed by the owner (DSN-BPA-001). The manifest
(`release/1.0-rc9/manifest.json`) lists every released file with its SHA-256; its `content_id`
identifies this release. BPA 1.0-rc8 stays frozen as tagged. The kernel parts 4b–4e implement
this frozen text.

## Content

| Item | Value |
|---|---|
| Profiles | Core, Bitemporal, Ledger, Proof, Governance, Protocol |
| Clauses | 243 (scope by phase, `scope.json`, base 1.0-rc8, phase PH-2): the 238 clauses of BPA 1.0-rc8 and 5 new ones (STD-KIND-029…033) |
| MUST clauses with a vector range | 205, 205 covered (`coverage.md`) |
| Vectors | 2,168: those of BPA 1.0-rc8 without VER-CONF-5165 (superseded), 20 for the approval findings and 96 for the ledger, projection and protocol findings |

## Changes since BPA 1.0-rc8

Clauses are changed in place; each change is marked "Since 1.0-rc9 (DEC-101, finding …)". The
findings are those of `verify/models/reports/README.md` §6 (A), `verify/reports/ph2-3/` §3
(L, R, D) and `verify/reports/ph2-3e/` §4 (P).

### Approvals (A-1…A-8)

- **Deferred commits** (STD-TXN-060; VER-CONF-2198…2204):
  - invalidation of a pending change is final, and a re-run is a new pending change that names the old one (`rerun_of`, `supersedes`);
  - every pending change expires (default `P30D`);
  - separation of duties is checked again when the change is committed, within the application window.
- **Approval requirements** (STD-LGS-041; VER-CONF-5135…5142): an approval on behalf of a principal needs a delegation in force (adapter operation `delegation`); one approval may count for several requirements (`counts_for`).
- **Separation of duties** (STD-LGS-042; VER-CONF-5154): incompatible duties are checked over all requirements, at the decision and at the commit.
- **Approval evidence** (STD-LGS-043; VER-CONF-5170…5173): a decision names the preview it was given on.
- **Change sets** (STD-VER-021): note on the same rules for change-set approvals.
- **Formal model:** `verify/models/approval.tla` checks the commit-time duty check (`SoDAtCommit`) as an invariant.

### Ledger (L-1…L-12)

- **New clauses:**
  - **STD-KIND-029 — Exchange rates and conversion** (L-2, L-5; VER-CONF-2700…2712): genesis class `FxRate` with the natural key `(source, from, to, rate_type)`, selection of the rate in force, conversion with a rate reference (`DAT-FxRate`, `DAT-RateReference`).
  - **STD-KIND-030 — Business calendars** (L-2, L-5; VER-CONF-2725…2732): genesis class `BusinessCalendar` with unions of calendars and a cut-off (`DAT-BusinessCalendar`).
  - **STD-KIND-031 — Hierarchies of ledger keys, totals and roll-ups** (L-2, L-5; VER-CONF-2745…2757): genesis class `LedgerNode` (`DAT-LedgerNode`), totals per currency, roll-ups over a subtree, postings on leaves that accept them.
  - **STD-KIND-032 — Idempotent ingestion** (L-5, D-5; VER-CONF-2770…2776): ingestion keys and derived entry identifiers.
- **Names of calendars and rates in L1** (L-1, STD-EXPR-005; VER-CONF-4588…4592): a name is the canonical URI of a stored calendar or rate object, read at the coordinates of the evaluation in queries and programs; an unknown name is `MODEL.REFERENCE_INVALID`.
- **Money** (L-3, STD-FND-023; VER-CONF-0208): the clause names the ISO 4217 list and its date.
- **Aggregates** (L-4, STD-ISA-081; VER-CONF-3653…3655): `convert: {currency, source?, rate_type?}` converts by stored rates and returns the rate references (`rates`). The parameter table and the descriptor are unchanged.
- **Guards** (L-6, STD-ISA-050): the guard context has no `now`; stated, no vector.
- **Double entry** (L-7, L-8, STD-KIND-024; VER-CONF-1090…1094): balance per amount field, optional `ledger.balance`; a group belongs to one class; `LEDG.UNBALANCED` carries `details.groups[].differences[]`.
- **References in ledger keys** (L-9, STD-CLS-041; VER-CONF-0853, -0854).
- **Restatement** (L-10, L-11, R-6, STD-TIME-042; VER-CONF-1914…1917): re-runs in the order of the first commits; the seed of a re-run is derived from the recorded seed and the branch; the restatement is a process (`process_id`); a failed re-run leaves the earlier re-runs on the correction branch. The note on protected correction branches is withdrawn.
- **Close** (L-11, STD-KIND-026; VER-CONF-1118, -1119): the tag name is checked before the closing commit; posting dates follow the branch's first-parent line.
- **Matching** (L-12, STD-KIND-027, -028; VER-CONF-1178, -1179, -1192…1195): entries without an amount never match; rule fields are checked; a match recorded again after its unmatch carries `supersedes`; match records cannot be reversed, adjusted or reverted.
- **Reference model bugs fixed** (L-10, L-11, L-12): the order of re-runs, posting dates over all ancestors, the guard of match records.

### Projections (P-1…P-7)

- **STD-KIND-033 — Balance projections** (P-1, new; VER-CONF-2785…2797): a ledger class declares its projections (`projections`, `DAT-Projection`: name, `group_by`, `amounts`, mode `sync` or `async`); balance reads with watermark, `fresh` and `source`; `min_commit`; rebuild and verification.
- **`ANL.PROJECTION_STALE`** (P-2, STD-ERR-002) is registered with the details `{projection, min_commit, watermark}`.
- **Design items** (P-3…P-7): `DAT-BalanceDelta` and the table sketch follow migration 0017; DSN-DVM-423 says "replaced atomically"; DSN-DVM-421 and -423 are PH-2 (phase notes); DSN-DVM-420 notes the append cost (P-6) and the absence of valid-date buckets (P-7). These change no clause.

### Protocol and transactions (R-1, R-4, R-5, R-6)

- **Request kinds** (R-1):
  - `mutate` (STD-PROTO-010, -014; VER-CONF-5461, -5631…5634): `close_period`, `reopen_period`, `match`, `unmatch`, `restate`, `ingest`, `rebuild_projection`, with the permissions `period.close`, `ledger.match`, `restate`, `ledger.ingest` and `projection.rebuild`;
  - `query` (STD-PROTO-015; VER-CONF-5667…5670): `fx_rate`, `convert`, `calendar`, `business_day`, `ledger_totals`, `ledger_hierarchy`, `ledger_rollup`, `balance`, `projections`.
- **Aggregates over the Protocol** (R-4, STD-PROTO-011; VER-CONF-5485): a query with `aggregates` answers with `groups` and `rates`.
- **Idempotency of composite operations** (R-5, STD-TXN-040; VER-CONF-2156…2159): one record per operation with the result of the operation.
- **Restatement as a process** (R-6): see STD-TIME-042 above.

### Adapter operations (STD-CONF-005)

- New: `delegation`, `fx_rate`, `convert`, `calendar`, `business_day`, `ledger_totals`, `ledger_hierarchy`, `ledger_rollup`, `ingest`, `projections`, `balance`, `rebuild_projection`, `verify_projections`.
- Changed: `restate` takes `process` and returns `process_id`; `match` records `supersedes`; a ledger class declares `ledger.balance` and `projections`.
- Rule 6: the results of the ledger operations are compared without `version` and `rate_version`.

### Design items revised with the findings (no clause change)

DSN-DVM-409, -410, -420, -421, -423, -440, -441, -442, -444, -445, -446, -447, -550…552, -745,
-746 and FR-LEDG-052 (D-1…D-5, P-3…P-6 and the items named by A-*).

## Superseded vectors

One vector of BPA 1.0-rc8 is kept as released and excluded from this release
(`vectors/superseded.txt`, STD-CONF-030):

- VER-CONF-5165 accepted an approval on behalf of a principal without a delegation; such an approval needs a delegation in force (VER-CONF-5172, finding A-6).

Every other vector of BPA 1.0-rc8 is unchanged and passes on the corrected reference model.

## Known limits

- **Kernel.** The vectors added in 1.0-rc9 are not tagged `prototype` and have not run on the kernel. The kernel's conformance test claims them in part 4e (EXIT-2-01).
- **Differences from the kernel's host API of parts 3a–3e**, which part 4e aligns:
  - projections are declared by the class, not by `declare_projection` and `drop_projection`; `checkpoint_projections` is not standardised;
  - `rebuild_projection` returns `{projection, branches}` and `verify_projections` `{findings}`;
  - double entry balances per amount field (the kernel summed all amount fields per currency);
  - a repeated match carries `supersedes`; a re-run of a restatement takes a derived seed; a restatement has a process; composite operations keep their own idempotency record;
  - `ledger_totals` and `ledger_rollup` carry no canonical key text.
- **Currencies.** The reference model holds ten currencies; the full ISO 4217 table of the kernel is to be checked against the published list (L-3).
- **Not in this release:**
  - stored calendars and rates in the expressions evaluated at commit (validations, guards, governance sheets);
  - authorization of the ledger reads beyond the session (R-3, PH-2 protection step);
  - the wait for freshness of a balance read (`min_commit` fails at once);
  - minimum, maximum and last-value projections (DSN-DVM-422);
  - the saga findings S-1…S-6 (release candidate of PH-2 step 6);
  - the limits listed for BPA 1.0-rc8.

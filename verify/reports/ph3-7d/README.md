# PH-3 part 7d — BPA 1.0 final: release and conformance evidence

Evidence of EXIT-3-17, VER-INSP-9011, VER-CONF-8405 and VER-CONF-8440 (DEC-126 item 4, DEC-129
items 4 and 5, DEC-130). Workstation, PostgreSQL 16, debug build, 2026-12-24.

## 1. The release

`standard/release/1.0/` is BPA 1.0-rc13 released (`scope.json`: `final: {candidate: "1.0-rc13",
tag: "bpa-v1.0.0"}`). `python3 standard/tools/build_release.py` prints

    BPA 1.0.0: clauses 255, schemas 80, vectors 2626, MUST coverage 217/217 (100%)
    optional parts: 12 (…), clauses 19, schemas 4, vectors 177
    errors: 0

and checks that the profiles, clauses and optional parts are those of the candidate and that
every schema and vector file has the SHA-256 the manifest of 1.0-rc13 lists. Of the 2,924 files
of the two manifests, the 2,804 files under `vectors/` and the 84 schemas are identical; the 33
generated clause files differ by their version line, and `spec/07-transactions.md` also by the
informative note on STD-TXN-095 (DEC-128 item 4). The tag `bpa-v1.0.0` is set and signed by the
owner.

## 2. Conformance of the kernel (`runs/`)

`forge conform --vectors standard/vectors --standard 1.0.0 --build 50e4004…` — the six profiles Core,
Bitemporal, Ledger, Proof, Governance and Protocol are the default of `forge conform` (DEC-130
item 2) — signed runner reports `runs/conformance-memory.json` and
`runs/conformance-postgres.json`:

| Backend | Files | Pass | Fail | Not applicable |
|---|---|---|---|---|
| memory | 2,832 | 2,626 | 0 | 206 |
| PostgreSQL 16 | 2,832 | 2,626 | 0 | 206 |

The outcome of every vector is the same on the two backends. Not applicable: 177 vectors of the
12 optional parts (not claimed) and 29 superseded vectors. So **2,626 of the 2,626 vectors in
the scope of BPA 1.0 pass** and none fails: the vector part of EXIT-3-17 is met; the owner's
signed tag `bpa-v1.0.0` completes the release.

### STD-CLS-023 (DEC-130 item 1)

The first run of part 7d (build 62d70a5…) passed 2,619 vectors and reported the 7 vectors of
STD-CLS-023 (VER-CONF-0770…0776, view resolution) as not applicable, because the conformance
adapter had no operation `resolve_view`. Since DEC-130 the adapter performs it with the view
resolution of the kernel (`crates/ubos-dvm/src/views.rs`, `Engine::resolve_view`), on which the
view payloads of the Server's Web UI are built. All 7 pass on both backends.

The kernel's resolution was brought in line with the clause (DEC-095 item 5), without a change
of the clause or of a vector:

- **Variants.** The variants of a view are those of its declaration `{mode, view, variants:
  [{device, role, locale, view}]}`; the variant whose keys all match the context and that has
  the most keys wins, the first declared on a tie. Before, the kernel read variants only in the
  body of the view object and took the first match.
- **Extensions.** The views of a class are those of its declaration and those the extensions
  of that class add or override (STD-CLS-030). Before, the views of extensions were checked
  against the overlay policy but not resolved.
- **The view object.** A declared view that does not resolve to an object below `ViewAsset`
  fails with `MODEL.REFERENCE_INVALID`. Before, any object the URI named was taken.
- **The generated view** of the adapter operation lists the fields in the order of their
  declaration (the fold of STD-CLS-012, then the extension fields), marks every field read-only
  in the display modes `view`, `list`, `card` and `print`, and lists the ports available in the
  state and the state.

The view payload of the Web UI keeps its mode names (`detail`, `form`, `list`) and its order of
fields; the Web UI scenarios pass unchanged, 82 of 82 on both backends.

## 3. `ubos-bench query` (DEC-129 item 4)

The row policy of `eq_filter` is merged into the protected line `release/bench-policy` through
an approved change set, and `eq_filter` queries that line. `ubos-bench query --objects 20000
--per-commit 5000 --rounds 50` (memory, debug build): `eq` returns 5,000 rows and `eq_filter`
4,500 — the 5 of the 50 rounds whose country matches `C*0` return none; 0 errors. Latency p95:
`eq` 7.4 ms, `eq_filter` 70.3 ms, `page2` 8.0 ms, `range` 8.1 ms, `key` 1.0 ms.

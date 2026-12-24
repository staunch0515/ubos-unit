# PH-3 part 7d — BPA 1.0 final: release and conformance evidence

Evidence of EXIT-3-17, VER-INSP-9011, VER-CONF-8405 and VER-CONF-8440 (DEC-126 item 4, DEC-129
items 4 and 5). Workstation, PostgreSQL 16, debug build, 2026-12-24.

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

`forge conform --vectors standard/vectors --profiles Core,Bitemporal,Ledger,Proof,Governance,Protocol
--standard 1.0.0 --build 62d70a5…`, signed runner reports `runs/conformance-memory.json` and
`runs/conformance-postgres.json`:

| Backend | Files | Pass | Fail | Not applicable |
|---|---|---|---|---|
| memory | 2,832 | 2,619 | 0 | 213 |
| PostgreSQL 16 | 2,832 | 2,619 | 0 | 213 |

The outcome of every vector is the same on the two backends. Not applicable: 177 vectors of the
12 optional parts (not claimed), 29 superseded vectors, and **7 vectors of BPA 1.0** —
VER-CONF-0770…0776 of STD-CLS-023 (view resolution): the conformance adapter does not implement
the operation `resolve_view`. So 2,619 of the 2,626 vectors in the scope of BPA 1.0 pass and
none fails; the 7 are an open point of EXIT-3-17 for the owner (run them by adding the adapter
operation, or disposition them by a decision).

## 3. `ubos-bench query` (DEC-129 item 4)

The row policy of `eq_filter` is merged into the protected line `release/bench-policy` through
an approved change set, and `eq_filter` queries that line. `ubos-bench query --objects 20000
--per-commit 5000 --rounds 50` (memory, debug build): `eq` returns 5,000 rows and `eq_filter`
4,500 — the 5 of the 50 rounds whose country matches `C*0` return none; 0 errors. Latency p95:
`eq` 7.4 ms, `eq_filter` 70.3 ms, `page2` 8.0 ms, `range` 8.1 ms, `key` 1.0 ms.

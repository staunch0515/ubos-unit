---
id: UBS-STD-00
title: BPA Standard — Index and Conformance Language
status: draft
phase: PH-0
depends_on: [UBS-META-01, UBS-REQ-05-19]
---

# BPA Standard — Index and Conformance Language

This folder is the **normative text of the Business Processing Architecture (BPA)**
standard, version 1.0 (draft). It is language-neutral. The reference implementation (DVM)
is one implementation among possible others (FR-STD-061).

## 1. Conformance language

1. The key words MUST, MUST NOT, SHOULD, SHOULD NOT and MAY have the RFC 2119 / RFC 8174
   meaning.
2. Each normative clause is a `STD-<AREA>-<NNN>` item. Informative text is marked
   **Notes** or `Example:`.
3. An **implementation** conforms to a **profile** when it satisfies every MUST clause of
   that profile and passes every conformance vector of the profile (FR-STD-014).
4. A clause marked `[Profile: X]` belongs to profile X. A clause without a marker belongs
   to profile `Core`.
5. A clause that carries a **Part** line belongs to the optional part the line names and is
   not part of BPA 1.0 (STD-CONF-006, since 1.0-rc12, DEC-117): a profile is conformed to
   without it, and an implementation may claim the part in addition.

## 2. Areas

| Area code | Topic | File |
|---|---|---|
| FND | Foundations: canonical encoding, hashing, identifiers, value types | `01-foundations.md` |
| OBJ | Object model: objects, versions, envelopes | `02-object-model.md` |
| CLS | Class system: declarations, inheritance, polymorphism, extensions, lenses | `03-class-system.md` |
| KIND | State kinds: Definition, Ledger, System, RawDocument | `04-state-kinds.md` |
| VER | Versioning: commits, branches, change sets, diff, merge, inheritance, revert | `05-versioning.md` |
| TIME | Bitemporal semantics | `06-bitemporal.md` |
| TXN | Processes and commit semantics | `07-transactions.md` |
| PROOF | Content addressing, Merkle trees, proofs, formats | `08-proofs.md` |
| BPU | The BPU model | `09-bpu.md` |
| ISA | Instruction set (ABI) | `10-instruction-set/` |
| CTX | Execution context, determinism, metering | `11-execution.md` |
| EXPR | L1 expression language | `12-expressions.md` |
| LGS | Logic Governance Sheets | `13-governance-sheets.md` |
| ADDR | Addressing and URIs | `14-addressing.md` |
| PROTO | UBTP protocol | `15-ubtp.md` |
| SYNC | Sync protocol | `16-sync.md` |
| ERR | Error registry | `17-errors.md` |
| CONF | Profiles, vectors, certification | `18-conformance.md` |
| PKG | Packages: Buk archives, dependencies, installation, upgrade, removal, verification (since 1.0-rc11) | `19-packages.md` |

## 3. Profiles (FR-STD-014)

| Profile | Areas | First phase |
|---|---|---|
| Core | FND, OBJ, CLS, KIND (Definition, System, RawDocument), VER, TXN, ISA, CTX, EXPR, ADDR, ERR, PKG (PH-2) | PH-1a |
| Bitemporal | TIME | PH-1a |
| Ledger | KIND (Ledger), ledger clauses of VER and ISA | PH-1a |
| Governance | LGS, decisions and guards in ISA and CTX | PH-1b |
| Protocol | PROTO | PH-1b |
| Proof | PROOF | PH-1a (roots and signatures), PH-3 (anchors, packs) |
| Sync | SYNC | PH-3 |
| Browser | a declared subset of Core, Bitemporal and Sync | PH-5 |

## 4. Data definitions in the standard

Schemas are given as `DAT-*` YAML blocks. Field types use the BPA value types (STD-FND-020).
JSON Schema renderings are generated from them for the conformance package.

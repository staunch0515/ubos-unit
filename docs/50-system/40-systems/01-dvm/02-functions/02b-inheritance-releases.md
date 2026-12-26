---
id: UBS-SYS-DVM-02-08
title: DVM — Inheritance between Branches, Tags and Releases
status: draft
phase: PH-1
depends_on: [UBS-SYS-DVM-02-02, UBS-STD-05]
---

# DVM — Inheritance between Branches, Tags and Releases (DSN-DVM-26x, DSN-DVM-27x)

This file continues `02-model-versioning.md` (UBS-SYS-DVM-02-02) for the crate `ubos-version`:
inheritance between branches (260–264) and tags and releases (270–272). The items were split
off unchanged when that file reached the size limit of the volume (DEC-137 step 0).

## Inheritance between branches

### DSN-DVM-260 — Inheritance chain record
- **Statement:** Each branch MUST record its read-through parent and fork point. The DVM MUST reject cycles (`VER.INHERITANCE_CYCLE`) and chains deeper than the configured limit (default 8, FR-VER-084).
- **Rationale:** Bounded read amplification.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM
- **Personas:** PER-KernelEngineer
- **Acceptance:**
  1. Given a chain at the limit, when another level is added, then the operation is rejected.
- **Verification:** CONF
- **Origin:** FR-VER-084, STD-VER-080

### DSN-DVM-261 — Read-through resolution
- **Statement:** A read on a branch MUST look up the local head index first, then each ancestor at its fork point (or tracked upstream point), and return the first hit. Hidden objects (tombstone overrides, FR-VER-083) MUST stop the search. Each result MUST carry its provenance: the branch and commit where the effective version was found (STD-VER-081).
- **Rationale:** FR-VER-081, FR-VER-082, FR-VER-085.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM
- **Personas:** PER-ImplementationConsultant
- **Acceptance:**
  1. Given a template VAE and a tenant override of 3 objects, when reading all objects, then 3 come from the tenant and the rest from the template, with correct provenance.
- **Verification:** CONF, PROP
- **Origin:** FR-VER-081, FR-VER-082, FR-VER-083, FR-VER-085, STD-VER-080, STD-VER-081

### DSN-DVM-262 — Queries over inherited state
- **Statement:** Queries on a branch with inheritance MUST merge index scans from each level with local overrides taking precedence, using a k-way merge on the index key. Pagination cursors MUST record a position per level.
- **Rationale:** Correct, paginated queries over layered state.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM
- **Personas:** PER-KernelEngineer
- **Acceptance:**
  1. Given a 3-level chain and a query sorted by name, when paged by 50, then the concatenated pages equal the unpaged result.
- **Verification:** PROP
- **Origin:** FR-VER-081, AR-019

### DSN-DVM-263 — Upstream tracking and change detection
- **Statement:** A tracking branch MUST store the upstream commit it currently reads. Advancing the upstream pointer MUST be an explicit process that produces a report of overridden objects whose upstream versions changed (STD-VER-082).
- **Rationale:** Tenants adopt template updates deliberately (FR-VER-086).
- **Priority:** Must · **Phase:** PH-5 · **Systems:** DVM
- **Personas:** PER-ImplementationConsultant
- **Acceptance:**
  1. Given a tenant override and an upstream change to the same object, when the tenant advances, then the report lists it, and the override stays in effect.
- **Verification:** CONF
- **Origin:** FR-VER-086, STD-VER-082
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): not built in steps 0–6 and not needed by the trimmed step 7 or by the leave-request system (steps 21–23).
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): not needed by the `leave` Buk 2.0, the minimal generated Web UI or the single-node production deployment.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): the BPA 1.0.1 erratum, the PH-3 remainder, the `rooms` Buk and two packages on one production Server do not need it.

### DSN-DVM-264 — Inheritance and proofs
- **Statement:** The state root of a branch with inheritance MUST be computed over the effective state (local overrides plus inherited objects), so proofs verify without knowledge of the chain. The tree MUST share unchanged subtrees with the parent's tree by hash.
- **Rationale:** Proofs are independent of the storage layout (NR-DET-003).
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM
- **Personas:** PER-InternalAuditor
- **Acceptance:**
  1. Given a tenant branch that inherits a template, when an inclusion proof is produced for an inherited object, then it verifies against the tenant commit's root.
- **Verification:** CONF, PROP
- **Origin:** STD-PROOF-001, STD-PROOF-020, NR-DET-003

## Tags and releases

### DSN-DVM-270 — Immutable and signed tags
- **Statement:** Tags MUST point to a commit, MUST be immutable (`VER.TAG_IMMUTABLE`), and MAY be signed by an additional key (STD-VER-060).
- **Rationale:** FR-VER-061, FR-VER-064.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM
- **Personas:** PER-InternalAuditor
- **Acceptance:**
  1. Given a tag, when an update is attempted, then `VER.TAG_IMMUTABLE` is returned.
- **Verification:** CONF
- **Origin:** FR-VER-061, FR-VER-064, STD-VER-060

### DSN-DVM-271 — Releases
- **Statement:** A release MUST be a System-kind object that names a tag, a model hash, a compatibility statement and release notes (STD-VER-061). Consumers MAY pin a VAE or branch to a release (FR-VER-063); pinned branches MUST resolve inherited content at the release commit.
- **Rationale:** Stable templates and Buk content.
- **Priority:** Must · **Phase:** PH-5 · **Systems:** DVM
- **Personas:** PER-IsvDeveloper
- **Acceptance:**
  1. Given a branch pinned to release 1.2, when upstream publishes 1.3, then reads still resolve to 1.2.
- **Verification:** CONF
- **Origin:** FR-VER-062, FR-VER-063, STD-VER-061
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): not built in steps 0–6 and not needed by the trimmed step 7 or by the leave-request system (steps 21–23).
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): not needed by the `leave` Buk 2.0, the minimal generated Web UI or the single-node production deployment.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): the BPA 1.0.1 erratum, the PH-3 remainder, the `rooms` Buk and two packages on one production Server do not need it.

### DSN-DVM-272 — Snapshot selection
- **Statement:** Selectors (commit, tag, release, `time=`, `asof=`) MUST be resolved to `(branch, cseq, valid time)` by one resolver implementing STD-VER-090 and STD-ADDR-002. Conflicting selectors MUST fail with `ADDR.CONFLICTING_SELECTORS`.
- **Rationale:** One resolver avoids divergent semantics.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM
- **Personas:** PER-KernelEngineer
- **Acceptance:**
  1. Given the selector vectors, when resolved, then the results equal the vectors.
- **Verification:** CONF
- **Origin:** FR-VER-101, FR-VER-104, STD-VER-090, STD-ADDR-002

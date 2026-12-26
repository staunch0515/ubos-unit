---
id: UBS-REQ-04
title: Reference Scenarios — Index
status: complete
phase: ALL
depends_on: [UBS-REQ-02, UBS-REQ-03]
---

# Reference Scenarios — Index

Scenarios are **end-to-end, observable business stories**. They serve three purposes:
1. They validate that the requirements are complete. Every step maps to capabilities and
   functional requirements.
2. They are the **acceptance backbone** of the phases. A phase cannot exit unless every
   scenario assigned to it passes as an automated scenario run (method `SCN`) on all
   supported bindings.
3. They give AI implementers concrete behaviour to reason about.

**Business rules exercised** cites the first requirement of each capability involved
(`FR-<DOM>-<NN>1`). The functional catalogue lists that capability's other requirements.

## Files

| File | Range | Theme |
|---|---|---|
| `01-platform-core.md` | SCN-001 … SCN-018 | kernel and platform mechanics, first run in PH-1 and PH-2 |
| `02-fund-operations.md` | SCN-101 … SCN-110 | fund and asset-management back office — **deferred** (DEC-022) |
| `03-contracts.md` | SCN-201 … SCN-208 | contract management — **deferred** (DEC-022) |
| `04-ai-agents.md` | SCN-301 … SCN-307 | governed AI (IMP-10) |
| `05-operations-federation.md` | SCN-401 … SCN-412 | offline, ecosystem, operations, federation |
| `06-finance.md` | SCN-501 … SCN-512 | US basic finance (DEC-022), built in PH-3 (DEC-108) |
| `07-leave.md` | SCN-601 … SCN-608 | the leave-request system, the first small business package (DEC-108, DEC-110) |
| `08-rooms.md` | SCN-701 … SCN-707 | the meeting-room booking system, the second small business package (DEC-137) |

## Scenario-to-phase summary

| Phase | Scenarios that MUST pass at exit |
|---|---|
| PH-1 | SCN-001 … SCN-011, SCN-017, SCN-018 |
| PH-2 | SCN-601 … SCN-608 (the leave-request scenario family, DEC-108, DEC-110) |
| PH-3 | SCN-012 … SCN-016, SCN-405, SCN-406, SCN-501 … SCN-510 (moved from PH-2 by DEC-108), SCN-301, SCN-302, SCN-304 … SCN-307, SCN-412, SCN-511, SCN-512 |
| PH-4 | SCN-401, SCN-402, SCN-403, SCN-404, SCN-407, SCN-410 |
| PH-5 | SCN-408, SCN-409, SCN-411 |

**Phase note (DEC-116):** PH-3 is re-baselined around usable small packages. The scenarios
of the PH-3 row moved to PH-4, which now holds them besides its own row (the `finance` Buk
and SCN-501 … SCN-512 are built in PH-4). PH-3 has no scenario of its own: SCN-601 … SCN-608
MUST pass at its exit through a browser on the production deployment (EXIT-3-20, EXIT-3-22).

**Phase note (DEC-137):** PH-4 is re-baselined as a small phase. The scenarios PH-4 held —
its own row and the scenarios received from PH-3 by DEC-116 — moved to PH-5, which now holds
them besides its own row. PH-4 has the room-booking scenarios SCN-701 … SCN-707: they MUST
pass at its exit, SCN-701 … SCN-706 as scenarios shipped with the `rooms` Buk and through a
browser, SCN-707 on the production deployment (EXIT-4-18 … EXIT-4-20); SCN-601 … SCN-608 MUST
still pass there beside them.

Deferred scenarios (SCN-101…110, SCN-201…208, SCN-303) are not assigned to any phase (DEC-022).

Every scenario that passed in an earlier phase MUST still pass in every later phase
(regression rule).

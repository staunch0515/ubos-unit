---
id: UBS-REQ-00
title: Requirements Volume — Index
status: complete
phase: ALL
depends_on: [UBS-META-00, UBS-META-01]
---

# Requirements Volume — Index

This volume states **what** the UBOS system family must do and how well it must do it. It
does not describe how the requirements are implemented. The architecture, standard and
system chapters (`20-`, `30-`, `40-`) do that and trace back to these IDs.

## Documents

| ID | File | Content |
|---|---|---|
| UBS-REQ-01 | `01-vision-and-scope.md` | problem, vision, principles, value propositions, product layers, editions, goals, scope, competitive frame |
| UBS-REQ-02 | `02-personas.md` | 33 personas across business, assurance, builder, platform, AI and ecosystem layers |
| UBS-REQ-03 | `03-capability-map.md` | 229 capabilities in 32 domains (30 platform domains and the application domains LEAVE and ROOMS), with phases and FR numbering ranges |
| UBS-REQ-04 | `04-scenarios/` | end-to-end reference scenarios (SCN-*) |
| UBS-REQ-05 | `05-functional/` | functional requirements (FR-*) by domain |
| UBS-REQ-06 | `06-nonfunctional/` | non-functional requirements (NR-*) with measurable targets |
| UBS-REQ-07 | `07-constraints-assumptions.md` | constraints (CST-*) and assumptions (ASM-*) |
| UBS-REQ-08 | `08-compliance.md` | compliance requirements (CR-*) |
| UBS-REQ-09 | `09-glossary/` | glossary terms (GL-*) |
| UBS-REQ-10 | `10-finance-mapping.md` | annex: the implementation-neutral finance requirements (`docs/finance-requirements/`) mapped to platform capabilities (DEC-026) |

## How to read a requirement

Every FR, NR and CR item follows the block in `UBS-META-01` §5:
- **Statement** holds the normative obligation.
- **Acceptance** lists observable Given/When/Then checks.
- **Verification** lists method codes. Their meaning is in `UBS-META-01` §4.5.
- **Phase** is the phase that delivers the item.
- **Origin** traces the item to its inputs (`UBS-META-06`).

The FR number encodes the capability: `FR-VER-051` refines `CAP-VER-05`.

## Volume statistics (after DEC-022…026)

| Item kind | Count |
|---|---|
| Personas (PER) | 33 |
| Capabilities (CAP) | 229 in 32 domains (5 in the application domain LEAVE, DEC-110; 4 in the application domain ROOMS, DEC-137) |
| Scenarios (SCN) | 82 (63 active, 19 deferred by DEC-022; 8 leave scenarios added by DEC-110, 7 room-booking scenarios by DEC-137) |
| Functional requirements (FR) | 830 (16 FR-LEAVE items added by DEC-110; FR-OPS-014 and FR-OPS-034 by DEC-116; FR-FLOW-047 and 11 FR-ROOMS items by DEC-137) |
| Non-functional requirements (NR) | 106 |
| Compliance requirements (CR) | 54 |
| Constraints (CST) and assumptions (ASM) | 18 and 14 |
| Glossary terms (GL) | 146 |
| Reference environments (ENV) | 7 |

Requirements by kind, phase and priority, as confirmed on 2026-09-29 (the table does not
include the phase moves of DEC-108 or the 16 FR-LEAVE items of DEC-110: PH-2, 15 Must and
1 Should; the current figures per phase are in UBS-VER-20):

| Kind | PH-0 | PH-1 | PH-2 | PH-3 | PH-4 | PH-5 | Total | Must | Should | Could |
|---|---|---|---|---|---|---|---|---|---|---|
| FR | 8 | 304 | 274 | 152 | 45 | 17 | 800 | 673 | 118 | 9 |
| NR | 0 | 32 | 51 | 12 | 10 | 1 | 106 | 82 | 24 | 0 |
| CR | 0 | 5 | 20 | 19 | 10 | 0 | 54 | 37 | 17 | 0 |
| **All** | 8 | 341 | 345 | 183 | 65 | 18 | 960 | 792 | 159 | 9 |

## Status

All requirement documents were confirmed by the product owner on 2026-09-29 and are
`complete`. Changes from now on follow the maintenance rules (UBS-META-01 §8), and any change
to scope needs a DEC record. PH-1 requirements are split into gates PH-1a and PH-1b by
DEC-014.

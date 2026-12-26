---
id: UBS-SYS-NTY-08
title: Notary — Verification Plan
status: draft
phase: PH-3
depends_on: [UBS-SYS-NTY-02]
---

# Notary — Verification Plan

| Suite | Content | Method |
|---|---|---|
| SUITE-NTY-ANCHOR | anchoring with TSA faults; receipt verification | CONF, FAULT |
| SUITE-NTY-PACK | pack reproducibility, redaction, tamper detection corpus | CONF, SEC |
| SUITE-NTY-VERIFIER | verifier against the conformance vectors for proofs and packs; offline web build | CONF |
| SUITE-NTY-EXAM | mock examination: produce records within 1 business day | SCN |

| Phase | NTY evidence |
|---|---|
| PH-2 | verifier CLI verifies packs produced by the DVM |
| PH-3 | anchoring for the demonstration tenant; CPA audit drill (SCN-511); tamper corpus 100% detected; independent review of the verifier by an external party |

**Phase note:** DEC-108 re-planned PH-2 around the leave-request system: the PH-2 row moved to PH-3 as a whole.

**Phase note:** DEC-116 re-baselined PH-3 around usable small packages: the rows moved to PH-4 as a whole.

**Phase note:** DEC-137 re-baselined PH-4 as a small phase: the rows and notes that name PH-4 are evidence of PH-5; PH-4 has no Notary evidence.

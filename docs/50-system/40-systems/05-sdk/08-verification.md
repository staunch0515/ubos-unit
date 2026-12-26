---
id: UBS-SYS-SDK-08
title: Client SDKs — Verification Plan
status: draft
phase: PH-1
depends_on: [UBS-SYS-SDK-02]
---

# Client SDKs — Verification Plan

| Suite | Content | Method |
|---|---|---|
| SUITE-SDK-PROTO | protocol suite shared by all SDKs against a reference node: every operation, error mapping, retries, idempotency, paging | CONF |
| SUITE-SDK-NET | network faults (drops, latency, partitions) with reconnection and resume | FAULT, SIM |
| SUITE-SDK-SKEW | SDK N against node N−1 and N+1 minor | CONF |
| SUITE-SDK-TYPES | generated types compile and narrow correctly for the fixture models | CONF |
| SUITE-SDK-SIZE | bundle size budget (DSN-SDK-017) | BENCH |

| Phase | SDK evidence |
|---|---|
| PH-1b | Rust and TypeScript SDKs pass SUITE-SDK-PROTO and -NET; WSP uses only the SDK |
| PH-2 | skew suite; optimistic UI support used by WSP |
| PH-3 | Python SDK passes SUITE-SDK-PROTO |

**Phase note:** DEC-108 re-planned PH-2 around the leave-request system: the PH-2 row moved to PH-3 as a whole.

**Phase note:** DEC-116 re-baselined PH-3 around usable small packages: the rows moved from PH-2 and the PH-3 row moved to PH-4; PH-3 uses the TypeScript SDK of PH-1 as the client library of the Web UI.

**Phase note:** DEC-137 re-baselined PH-4 as a small phase: the rows and notes that name PH-4 are evidence of PH-5; PH-4 has no SDK evidence of its own.

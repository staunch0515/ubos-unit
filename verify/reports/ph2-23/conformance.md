# Conformance runs of BPA 1.0-rc11 on both backends — comparison (VER-CONF-8421, EXIT-2-20)

> Written by `verify/tools/conf_compare.py` from `verify/reports/ph2-23/runs/conformance-memory.json` and `verify/reports/ph2-23/runs/conformance-postgres.json`.

Claim of the kernel (`crates/ubos-forge/tests/conformance.rs`): release 1.0-rc1, and of the release in
implementation 1.0-rc11 every vector whose clauses are all among the 97 implemented clauses, without the
17 superseded vectors: **2349 claimed vectors** of 2564 vector files.

| | memory | postgresql |
|---|---|---|
| Build | `c3376c280609` | `c3376c280609` |
| Profiles | Core, Bitemporal, Ledger, Proof, Governance, Protocol | Core, Bitemporal, Ledger, Proof, Governance, Protocol |
| Vector files run | 2564 | 2564 |
| All files: pass | 2382 | 2382 |
| All files: fail | 80 | 80 |
| All files: not applicable | 102 | 102 |
| Claimed vectors run | 2349 | 2349 |
| Claimed vectors: pass | 2349 | 2349 |
| Claimed vectors: fail, not applicable or missing | **0** | **0** |
| Per profile (pass / fail / n.a.) | Bitemporal 73 / 0 / 0; Core 1534 / 64 / 71; Governance 376 / 16 / 17; Ledger 160 / 0 / 0; Proof 73 / 0 / 0; Protocol 166 / 0 / 14 | Bitemporal 73 / 0 / 0; Core 1534 / 64 / 71; Governance 376 / 16 / 17; Ledger 160 / 0 / 0; Proof 73 / 0 / 0; Protocol 166 / 0 / 14 |
| Runner key (Ed25519, in the report) | `7b5ce02a218a8eba…` | `72aca9c739254907…` |
| Signature | verifies | verifies |

**Vector files whose outcome differs between the backends: 0.**


Outside the claim (memory): 215 files — 33 pass, 80 fail, 102 not applicable; 17 of them superseded vectors.

Clauses named by the failing files (memory; a file can name several): STD-ADDR-003 2, STD-ADDR-004 1, STD-CTX-012 1, STD-CTX-031 1, STD-ISA-071 4, STD-ISA-081 16, STD-ISA-082 9, STD-ISA-083 7, STD-ISA-101 22, STD-LGS-050 2, STD-LGS-051 10, STD-LGS-052 3, STD-OBJ-010 2, STD-PKG-051 1, STD-TXN-051 1, STD-TXN-060 1, STD-VER-021 1.

Scanned: 282 tracked text files under `crates/`, 145057 lines, at `041b765`; case insensitive.
Base of the age check: `85903d9` (the commit before the re-planning of DEC-108).

| Term | Pattern | Hits | Files | Lines newer than the base | Classification (hits) | Findings |
|---|---|---|---|---|---|---|
| leave | `leave` | 86 | 40 | 5 | English verb "leave" in a comment (43); English verb "leave" in a message (2); identifier of a scope guard (3); leaves of a hierarchy or tree (nodes without children) (29); lifecycles: the states a transition leaves (`ubos_flow::leaves`) (8); the word "interleave" (1) | **0** |
| employee | `employee` | 1 | 1 | 0 | example in the description of a genesis class (1) | **0** |
| department | `department` | 0 | 0 | 0 | — | **0** |
| manager | `manager` | 4 | 3 | 0 | test data of a generic kernel test (4) | **0** |
| entitlement | `entitlement` | 1 | 1 | 0 | message of the metering limits (1) | **0** |
| carry-over | `carr(?:y\|ied)[-_ ]?over` | 0 | 0 | 0 | — | **0** |
| holiday | `holiday` | 84 | 12 | 1 | business calendar of the standard (STD-EXPR-005) (84) | **0** |
| approver ladder | `approver[-_ ]?ladder` | 0 | 0 | 0 | — | **0** |
| names of the Buk | `the classes, ports, assets and sample names of the Buk` | 0 | 0 | 0 | — | **0** |

**Findings: 0.**


Hits on lines written after the base (6), each reviewed:

| File and line | Term | Text | Classification |
|---|---|---|---|
| `crates/ubos-dvm/src/integration.rs:834` | leave | `/// node that stops here leaves the compensation to the sweep. Returns the` | English verb "leave" in a comment |
| `crates/ubos-dvm/src/packages.rs:15` | leave | `//!   content and the record. It is tried first, so a failure leaves the target as it was.` | English verb "leave" in a comment |
| `crates/ubos-dvm/src/packages.rs:1727` | leave | `/// of the target, so that a failure leaves the target as it was (STD-PKG-020).` | English verb "leave" in a comment |
| `crates/ubos-dvm/src/versioning.rs:1123` | leave | `// what it staged is tried first, so that a failure leaves the target as` | English verb "leave" in a comment |
| `crates/ubos-dvm/tests/workflows.rs:622` | holiday | `"body": {"name": "desk", "weekend": [6, 7], "holidays": []}}]}),` | business calendar of the standard (STD-EXPR-005) |
| `crates/ubos-model/src/lib.rs:1745` | leave | `/// change has no lens: forward it keeps the body, backward it leaves out the fields` | English verb "leave" in a comment |

All hits by file (term: lines):

- `crates/ubos-dvm/src/attachments.rs` — leave, English verb "leave" in a comment: 780
- `crates/ubos-dvm/src/bin/ubos-props.rs` — leave, English verb "leave" in a comment: 1088; leave, English verb "leave" in a message: 1105
- `crates/ubos-dvm/src/bin/ubos-replay.rs` — holiday, business calendar of the standard (STD-EXPR-005): 445
- `crates/ubos-dvm/src/bin/ubos-store-suite.rs` — leave, English verb "leave" in a comment: 8
- `crates/ubos-dvm/src/execution.rs` — leave, lifecycles: the states a transition leaves (`ubos_flow::leaves`): 377
- `crates/ubos-dvm/src/host.rs` — leave, English verb "leave" in a comment: 320
- `crates/ubos-dvm/src/integration.rs` — leave, English verb "leave" in a comment: 33, 723, 834
- `crates/ubos-dvm/src/money.rs` — holiday, business calendar of the standard (STD-EXPR-005): 52
- `crates/ubos-dvm/src/packages.rs` — leave, English verb "leave" in a comment: 15, 1727
- `crates/ubos-dvm/src/pending.rs` — leave, English verb "leave" in a comment: 111, 1153
- `crates/ubos-dvm/src/periods.rs` — leave, English verb "leave" in a comment: 587
- `crates/ubos-dvm/src/posting.rs` — leave, leaves of a hierarchy or tree (nodes without children): 11, 394
- `crates/ubos-dvm/src/projections.rs` — leave, English verb "leave" in a comment: 289, 577
- `crates/ubos-dvm/src/replay.rs` — leave, English verb "leave" in a comment: 40
- `crates/ubos-dvm/src/sagas.rs` — leave, English verb "leave" in a comment: 239, 916, 965
- `crates/ubos-dvm/src/simulation.rs` — leave, English verb "leave" in a comment: 20
- `crates/ubos-dvm/src/versioning.rs` — leave, English verb "leave" in a comment: 1123
- `crates/ubos-dvm/tests/attachments.rs` — leave, English verb "leave" in a comment: 466
- `crates/ubos-dvm/tests/decision_tables.rs` — leave, English verb "leave" in a comment: 366, 431; manager, test data of a generic kernel test: 381
- `crates/ubos-dvm/tests/effects.rs` — leave, English verb "leave" in a comment: 325
- `crates/ubos-dvm/tests/money.rs` — holiday, business calendar of the standard (STD-EXPR-005): 712, 717, 747, 762, 783, 788, 800, 818, 831, 895, 944, 1081, 1085, 1116, 1117
- `crates/ubos-dvm/tests/posting.rs` — leave, leaves of a hierarchy or tree (nodes without children): 462, 487, 495, 497, 505, 515, 616, 617, 950, 951, 971, 979
- `crates/ubos-dvm/tests/replay.rs` — leave, English verb "leave" in a comment: 379; leave, the word "interleave": 1027
- `crates/ubos-dvm/tests/tasks.rs` — holiday, business calendar of the standard (STD-EXPR-005): 569, 627, 633; leave, English verb "leave" in a comment: 524; manager, test data of a generic kernel test: 654, 712
- `crates/ubos-dvm/tests/workflows.rs` — holiday, business calendar of the standard (STD-EXPR-005): 392, 406, 442, 448, 622; leave, English verb "leave" in a comment: 501
- `crates/ubos-expr/src/eval.rs` — holiday, business calendar of the standard (STD-EXPR-005): 99, 1198, 1199, 1206, 1210, 1212
- `crates/ubos-expr/src/reference.rs` — holiday, business calendar of the standard (STD-EXPR-005): 18, 88, 103; leave, identifier of a scope guard: 40, 42, 54
- `crates/ubos-flow/src/lib.rs` — leave, lifecycles: the states a transition leaves (`ubos_flow::leaves`): 53, 54, 116, 215, 331, 340, 476
- `crates/ubos-ledger/src/calendar.rs` — holiday, business calendar of the standard (STD-EXPR-005): 3, 5, 26, 46, 48, 57, 60, 68, 76, 83, 90, 94, 103, 104, 105, 112, 123, 125, 229, 242, 262, 292, 294, 298, 325, 329, 347, 357, 358, 389, 391, 412, 439, 440
- `crates/ubos-ledger/src/posting.rs` — leave, leaves of a hierarchy or tree (nodes without children): 14, 419, 420, 456, 725, 760, 802, 820, 821, 822, 824
- `crates/ubos-model/src/lib.rs` — holiday, business calendar of the standard (STD-EXPR-005): 350, 364; leave, English verb "leave" in a comment: 1745; leave, leaves of a hierarchy or tree (nodes without children): 377
- `crates/ubos-node/genesis/ontology.json` — employee, example in the description of a genesis class: 94
- `crates/ubos-node/src/bin/ubos-events-suite.rs` — holiday, business calendar of the standard (STD-EXPR-005): 2020, 2035; leave, English verb "leave" in a comment: 1090, 2332
- `crates/ubos-node/src/bin/ubos-ledger-suite.rs` — holiday, business calendar of the standard (STD-EXPR-005): 308, 422, 434
- `crates/ubos-node/src/genesis.rs` — leave, English verb "leave" in a comment: 14, 187
- `crates/ubos-node/src/identity.rs` — leave, English verb "leave" in a comment: 265
- `crates/ubos-node/src/pending.rs` — leave, English verb "leave" in a comment: 34
- `crates/ubos-node/src/schedule.rs` — holiday, business calendar of the standard (STD-EXPR-005): 5, 156, 160, 164, 181, 182, 189, 192, 197
- `crates/ubos-node/src/server.rs` — leave, English verb "leave" in a comment: 4880
- `crates/ubos-node/src/work.rs` — leave, English verb "leave" in a comment: 60
- `crates/ubos-proto/src/lib.rs` — leave, English verb "leave" in a comment: 193
- `crates/ubos-rules/src/table.rs` — manager, test data of a generic kernel test: 1118
- `crates/ubos-runtime/src/l2.rs` — leave, English verb "leave" in a comment: 669; leave, English verb "leave" in a message: 727
- `crates/ubos-runtime/src/program.rs` — entitlement, message of the metering limits: 247
- `crates/ubos-store/src/kernel.rs` — leave, English verb "leave" in a comment: 516
- `crates/ubos-store/src/lib.rs` — leave, English verb "leave" in a comment: 834
- `crates/ubos-store/src/node.rs` — leave, English verb "leave" in a comment: 16
- `crates/ubos-tree/src/incremental.rs` — leave, leaves of a hierarchy or tree (nodes without children): 23, 430
- `crates/ubos-types/src/values.rs` — leave, leaves of a hierarchy or tree (nodes without children): 274
- `crates/ubos-version/src/merge.rs` — leave, English verb "leave" in a comment: 251, 950

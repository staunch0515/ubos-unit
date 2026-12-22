# VER-INSP-0002 — Buk purity of the kernel: inspection record (PH-2 step 23b)

| Item | Value |
|---|---|
| Verification item | VER-INSP-0002 (SUITE-PH2-LEAVE); verifies CST-005 and MET-BIZ-005; supports EXIT-2-21 ("0 lines of leave-specific kernel code") |
| Scope in PH-2 | the identifiers of the `leave` Buk (phase note of the item, DEC-108); the scan for finance identifiers (MET-BIZ-001) is repeated in PH-3 |
| Inspected | every tracked file under `crates/` — the kernel, the Server, Forge, the SDK and the independent verifier, with their tests, fixtures and embedded data — at commit `c3376c2` (the release build of the step-23 reruns) |
| Date | 2026-12-22 |
| Result | **Pass: 0 findings.** No line under `crates/` names the `leave` Buk, its classes, ports, assets or sample organisation, and no kernel change made for the Buk is specific to it |

## 1. Before the scan: the two non-functional mentions (DEC-112 item 4)

Step 22 found two places under `crates/` where the word was used as an example
(`verify/reports/ph2-22/README.md` §4). Both were renamed in commit `c3376c2`, before the
release build of the reruns:

| File | Before | After |
|---|---|---|
| `crates/ubos-forge/src/pack.rs`, doc comment of `segment` | `LeaveRequest` → `leave-request`, `acme.leave` → `acme-leave` | `PurchaseOrder` → `purchase-order`, `acme.stock` → `acme-stock` |
| `crates/ubos-forge/tests/buk.rs`, the scaffolded fixture Buk of the Forge end-to-end test (written in step 7d, before the `leave` Buk) | `acme.leave`, class `LeaveItem`, `model/leave.yaml`, `tests/leave.yaml` | `acme.stock`, class `StockItem`, `model/stock.yaml`, `tests/stock.yaml` |

Neither was functional: the first is a comment, the second a name the test passes to
`forge new`. The test passes after the rename (`runs/workspace-tests-memory.txt`,
`tests/buk.rs`: 2 of 2).

## 2. Step 1 of the item — the identifier scan

Tool: `verify/tools/purity_scan.py` (output: `purity-scan.md`, next to this record). It
searches every tracked text file under `crates/`, case insensitive, for the domain terms of
the leave-request system and for the names the `leave` Buk declares, classifies every hit by
a rule, and counts a hit no rule explains as a finding. The scan is wider than the item
asks: it includes tests, fixtures and embedded data, which the item leaves out.

| Term | Hits | Files | Classification | Findings |
|---|---|---|---|---|
| `leave` | 86 | 40 | the English verb in a comment (43) or in a message text (2); the leaves of a hierarchy or tree, that is nodes without children, in the posting hierarchies and the Merkle tree (29); `ubos_flow::leaves`, the states a lifecycle transition leaves (8); `Leave`, a scope guard that pops the reference-data scope of the expression evaluator when it is dropped (`ubos-expr/src/reference.rs`, 3); "interleave" (1) | 0 |
| `employee` | 1 | 1 | `crates/ubos-node/genesis/ontology.json`: the description of the genesis class of party roles, "A role a party can play (customer, supplier, employee, …)" — a PH-1 text | 0 |
| `department` | 0 | 0 | — | 0 |
| `manager` | 4 | 3 | test data of generic tests written in PH-2 steps 4 and 5, before the re-planning: the value `"approver": "manager"` of a decision-table test (`ubos-dvm/tests/decision_tables.rs`, `ubos-rules/src/table.rs`) and the comments of the escalation test of FR-FLOW-082 (`ubos-dvm/tests/tasks.rs`) | 0 |
| `entitlement` | 1 | 1 | `crates/ubos-runtime/src/program.rs`: the message "raising a limit needs an entitlement" of the metering limits | 0 |
| `carry-over` (also `carried over`, `carry_over`) | 0 | 0 | — | 0 |
| `holiday` | 84 | 12 | the business calendar of the standard, the L1 value `{weekend, holidays}` of STD-EXPR-005, in `ubos-ledger`, `ubos-expr`, `ubos-model`, the schedules of the node and their tests | 0 |
| `approver ladder` (any separator) | 0 | 0 | — | 0 |
| names of the Buk: `LeaveType`, `LeaveRequest`, `LeaveYear`, `LeaveBalance`, `LeaveEntry`, `LeavePolicy`, `LeaveAction`, the assets `leave-approver-ladder`, `leave-approval-levels`, `leave-escalation`, the jobs, `reason_code`, `request_leave`, `Harbor Lane`, `HR approver`, `leave.ubos` | 0 | 0 | — | 0 |

176 hits, each classified; **0 findings**.

Age check. For every hit the tool asks `git blame` whether the line existed at `85903d9`, the
commit before PH-2 was re-planned around the leave-request system (DEC-108): a line that
existed then cannot have been written for the `leave` Buk. 170 of the 176 hits are on such
lines. The six newer lines were read one by one: five are the verb in comments of steps 7b, 7c
and 7e ("a failure leaves the target as it was" and the like), one is an empty
`"holidays": []` of a calendar in the workflow test of step 7e. None is from step 22.

Two terms need a word of explanation, because a reader could take them for domain terms:

- **`holiday`** is a standard term. A business calendar with weekend days and holidays is a
  primitive of BPA (STD-EXPR-005, DSN-DVM-447), built in PH-2 step 3 for settlement dates and
  due dates. The `leave` Buk uses it; it did not cause it.
- **`manager`** appears only as a value in test data, where any text would do.

## 3. Step 2 of the item — review of the kernel changes made for the Buk

No change is tagged "kernel gap": RSK-028 did not occur, and no leave requirement needed a
kernel feature outside the standard (`verify/reports/ph2-22/README.md` §3). The review
therefore covers every change under `crates/` since the plan of step 22:

| Range | Changes under `crates/` | Assessment |
|---|---|---|
| step 21 (`9a30caf^` … `91e69c8`): requirements, sample organisation, expected results | none | — |
| step 22a (`91e69c8` … `272882b`): the Buk 1.0 and 1.1 | none; all 27 files are under `buks/leave/` | — |
| step 22b (`b2109ca`, `c5dd53c`): 12 files, 776 insertions, 43 deletions | the explicit signer of `buk_verify` and `forge verify --key --did --verifier --l2`; `process_record.members` with migration 0030; the package routes of the Server (`ubos-node/src/buks.rs`); `run` of the test clock and `POST clock/run`; the lens on the Protocol read; the HTTP status of nine registered error codes; the node key of the memory preset | **generic** — each is a feature for any Buk or any VAE, specified by an interface or design item (IF-DVM-073, IF-DVM-070, IF-FRG-010, IF-NOD-067, -068, -069; DSN-DVM-122) and verified without the `leave` Buk (VER-CONF-8425 … 8428; the scenario `scn_packages.py` uses a neutral Buk `acme.gadgets`). Table in `verify/reports/ph2-22/README.md` §4 |
| step 22c and the merges (`c5dd53c` … `7a1ff94`) | none | — |
| step 23a (`c3376c2`) | the two renames of §1 | no functional change |

The added lines of `git diff 91e69c8 c3376c2 -- crates` contain none of the scan terms
(0 lines).

How the Buk gets its behaviour without kernel code: its classes, lifecycle, decision tables,
calendar, workflow, projection, jobs and seed are data of the archive
(`buks/leave/v1.0`, `v1.1`); its ports are logic of the Buk run by the kernel's L1 and host
tiers. Where the kernel lacks a feature the Buk works around it inside the Buk — findings
LV-1 … LV-15 — which is why four limits of the demonstration are stated in the acceptance
record (DEC-112): they are limits of what the Buk shows, not leave code in the kernel.

## 4. Result

| Pass criterion of VER-INSP-0002 | Result |
|---|---|
| 0 findings of the scan (step 1) | **0 findings** in 176 hits |
| every kernel change for the Buk generic and standardised (step 2) | **confirmed** for the 12 files of step 22b; no other change |
| MET-BIZ-005: 0 lines of leave-specific kernel code | **0 lines** |

To repeat: `python3 verify/tools/purity_scan.py` (exit status 1 on a finding).

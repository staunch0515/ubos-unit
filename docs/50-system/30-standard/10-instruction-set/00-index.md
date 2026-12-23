---
id: UBS-STD-10
title: BPA Standard — Instruction Set (ISA) — General Rules
status: draft
phase: PH-0
depends_on: [UBS-STD-07, UBS-STD-09]
---

# BPA Standard — Instruction Set (ISA) — General Rules

The instruction set is the fixed "hardware" interface through which logic affects
business state. ABI version 1.0 is specified here.

| File | Families |
|---|---|
| `00-index.md` | general rules |
| `01-commit-read.md` | `commit.*`, `read.*` |
| `02-run-emit.md` | `run.*`, `emit.*` |
| `03-search-call-ask.md` | `search.*`, `call.*`, `ask.*` |

## 1. Instruction descriptor

### STD-ISA-001 — Instruction descriptor
- **Clause:** Every instruction MUST be described by a `DAT-InstructionDecl`. The set of descriptors of an ABI version is normative, and implementations MUST NOT expose other instructions to logic, except registered extensions (STD-CONF-*).

  The descriptors are those of the family files; a conformance adapter lists them with the adapter operation `instructions` (DEC-044).
- **Grammar / Schema:** `DAT-InstructionDecl`
- **Conformance vectors:** VER-CONF-3000…3009
- **Satisfies:** FR-LOGIC-011, FR-LOGIC-013
- **Notes:** —

```yaml
DAT-InstructionDecl:
  name: { type: text, required: true, description: "family.operation" }
  since: { type: text, required: true, description: "ABI version introduced" }
  params: { type: list, required: true, description: "parameter declarations (value types)" }
  result: { type: text, required: true, description: "result type" }
  errors: { type: list, required: true, description: "error codes" }
  determinism: { type: enum, required: true, description: "pure | snapshot | journaled | deferred" }
  cost: { type: composite, required: true, description: "{base: units, per_item: units}" }
  authorization: { type: text, required: true, description: "policy action evaluated" }
  profiles: { type: list, required: true, description: "execution profiles where available" }
```

### STD-ISA-002 — ABI versioning
- **Clause:** The ABI version has the form `MAJOR.MINOR`. A minor version MUST only add instructions, optional parameters, result members or error codes. A logic asset declares `abi = M.m`, and implementations supporting `M.n` with `n ≥ m` MUST execute it with the `M.m` semantics. A major version MUST be supported for at least 24 months after its successor's release.

  An implementation of ABI 1.0 rejects assets declaring another major version or a higher minor version (`LOGIC.ABI_UNSUPPORTED`) and malformed versions (`MODEL.INVALID_VALUE`) (DEC-044).
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-3010…3019
- **Satisfies:** FR-LOGIC-012, NR-COMPAT-001
- **Notes:** —

### STD-ISA-003 — Determinism classes
- **Clause:** Each instruction belongs to exactly one determinism class:

  | Class | Meaning | Journal |
  |---|---|---|
  | `pure` | the result depends only on the arguments | none |
  | `snapshot` | the result depends on the arguments and the process snapshot | the snapshot commit IDs (once per branch) |
  | `journaled` | the result depends on the outside world (clock, entropy, connectors, models) | the result is journaled before it is returned |
  | `deferred` | the effect is released after commit (outbox) | effect IDs |
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-3020…3029
- **Satisfies:** FR-LOGIC-071, FR-LOGIC-072
- **Notes:** —

### STD-ISA-004 — Metering units
- **Clause:** Every instruction MUST charge its declared cost in *units* against the execution's operation budget, in addition to the script operations and component fuel of the calling tier. Version 1.0 defines 1 unit ≈ one script operation. The costs in the family files are normative minimums for conformance of budget exhaustion.

  Items are counted as follows: `field`, a member of the map argument; `KiB`, a started KiB of the canonical fields returned; `item`, `segment` and `entry`, an element of the result (DEC-044).
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-3030…3039
- **Satisfies:** FR-LOGIC-061, FR-LOGIC-063
- **Notes:** —

### STD-ISA-005 — Authorization at every instruction
- **Clause:** Before executing, every instruction MUST evaluate its authorization action with the execution context's principal chain against the target resource (STD-CTX-001). Denials MUST raise `IAM.DENIED`, or `IAM.NOT_FOUND` for invisible resources, and are not catchable as success.

  Until the Governance profile defines policies, conformance adapters take the principal's grants as a list of actions or `action:Class` items; a denied read-type action (`read`, `read_history`, `reflect`, `explain`) is reported as `IAM.NOT_FOUND` (DEC-044).
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-3040…3049
- **Satisfies:** FR-LOGIC-014, FR-IAM-041, FR-IAM-043
- **Notes:** Since 1.0-rc13 (DEC-126; DEC-119 item 4, DEC-124 item 2, DEC-125 items 1d and 3; steps 3, 5c and 6b of PH-3):
  - **Permissions are policy actions.** BPA 1.0 defines no policy language (the analysable language of the Governance profile is the implementation's). Where an implementation decides access by a policy set, every authorization action of an instruction and every named permission of the standard — `commit.raw`, `branch.create`, `branch.merge`, `changeset.approve`, `revert`, `buk.install`, `buk.upgrade`, `buk.remove` (STD-PKG-022), `workflow.start`, `change.approve`, `delegation.give`, `event.deliver`, `task.complete`, `rule.test` (STD-PROTO-014) and the ledger permissions — MUST be an action of that language, decided for the principal of the request on the resource acted on: the object or class for an instruction, the branch for a branch, package or work permission. A request is permitted when the policy set permits the action. A `grants` list of a scoped credential only narrows: an action is permitted when the policy set permits it and the list names it. In vectors `grants` stays the stand-in for the policy set, as before.
  - **The context of a decision.** The context a policy condition reads carries, besides the principal, its kind and role, the origin of the access as the cascade sees it (STD-LGS-020): `origin`, `origin_port` and `origin_asset`. They are set for the writes and for the reads of logic, including the rows a `search.query` of logic returns, so a policy can permit the change of a class through its ports only, or the read of a class to the logic of one asset.
  - **Entities.** An object is presented to the policy language with its fields; a field that is a list of texts is presented as a set of texts, so a condition can test membership (the principal is one of the `readers` of the object).
  - **The policy set of a branch.** Where policies are objects on branches, a protected branch (STD-VER-012) is governed by the policy objects at its head, which change through its write policy. A branch that is not protected MUST be governed by the policy set of the protected line it merges into — the line it was made from, directly or through other branches that are not protected — as that line is at the time of the request, and never by policy objects on the branch itself. A change of a policy on a working branch therefore takes effect when it is merged into the protected line, by an approved change set, and not before; a working branch can neither give itself rights nor be left without any. Until 1.0-rc12 the reference implementation read the policies of a branch from the branch and fell back to `main` for a branch that held none.
  - **One role.** A principal acts in one role per request, the one its session or its process states (`ctx.role`); the standard defines no set of roles per principal. For a principal who is acted for (`on_behalf_of`, STD-LGS-041) the role is that of the directory of the implementation.
  - **Introspection is a read.** The reflection of a class and the dispatch of a port over the protocol are decided as `read` on the class (STD-PROTO-015).

### STD-ISA-006 — Errors raised by instructions
- **Clause:** Instructions raise errors using the uniform error object (AR-026):
  - business errors (`catchable: true`) MAY be caught by logic;
  - limit, cancellation and integrity errors (`catchable: false`) MUST terminate the execution.

  The catchability of each code is defined in the error registry (STD-ERR).

  Logic may raise registered codes only (`MODEL.INVALID_VALUE` otherwise) (DEC-044).
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-3050…3059
- **Satisfies:** FR-LOGIC-044, FR-LOGIC-062
- **Notes:** Since 1.0-rc12 (DEC-117, findings LV-11, DM-6): an error raised by logic carries `details` as a map, as an error raised by the kernel does: the map logic gives (its values computed by expressions), with the message of the failure as the member `message`. The error object names its code once. Logic that catches an error reads `code` and `details`. A tier names its form (STD-CONF-005 for host programs; in L2 the argument of `throw` is `#{code, message, details}`).

### STD-ISA-007 — Tier neutrality
- **Clause:** Instruction semantics MUST be identical whether invoked from L2 scripts, L3 components or an in-process host adapter. Host bindings map the descriptors one-to-one: Rhai functions under the `sys` object, WIT interface `ubos:isa/v1` functions, and the Rust host API.

  Host programs of conformance adapters are the in-process binding used by the vectors (DEC-044).
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-3060…3069
- **Satisfies:** FR-LOGIC-015
- **Notes:** —

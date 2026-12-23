---
id: UBS-STD-17
title: BPA Standard — Error Registry (ERR)
status: draft
phase: PH-0
depends_on: [UBS-STD-00]
---

# BPA Standard — Error Registry (ERR)

### STD-ERR-001 — Error object
- **Clause:** Errors MUST conform to `DAT-Error` (AR-026). Codes MUST be registered in this registry or in the extension registry. A code MUST keep its meaning forever.
- **Grammar / Schema:** `DAT-Error`
- **Conformance vectors:** VER-CONF-6000…6009
- **Satisfies:** FR-AUD-031, FR-INT-023
- **Notes:** Since 1.0-rc13 (DEC-126; DEC-124 item 2, finding O-6 of PH-3 step 5): **refusals that name fields.** An error that is about particular fields of the object or of the parameters of the request names them in its details: `field` (one name) or `fields` (a list of names). The `fail` of logic states them in its details (STD-ISA-006); a refusal that lists `violations` is about the fields of each of them, and a violation of a validation is about the fields its rule reads (STD-LGS-030). The members are optional; a refusal without them is about the request as a whole. A client shows a refusal at those of the fields its form holds. The members do not change the meaning of a code, and an error is still compared by its code (STD-CONF-005).

```yaml
DAT-Error:
  code: { type: text, required: true, description: "<AREA>.<UPPER_SNAKE>" }
  message: { type: composite, required: true, description: "{template, params}" }
  explanation: { type: list, required: false, description: "explanation entries {rule, rule_version, subject, path, values, text}" }
  retryable: { type: boolean, required: true, description: "from the registry" }
  catchable: { type: boolean, required: true, description: "from the registry (logic may catch)" }
  correlation: { type: composite, required: true, description: "{trace, process_id}" }
  details: { type: map, required: false, description: "code-specific structured data" }
```

### STD-ERR-002 — Registry (version 1.0)
- **Clause:** Implementations MUST use the codes below for the stated conditions. The columns are `code | condition | retryable | catchable | HTTP status`.

  | Code | Condition | R | C | HTTP |
  |---|---|---|---|---|
  | `MODEL.DECLARATION_INCOMPLETE` | a required declaration member is missing | no | yes | 422 |
  | `MODEL.CONSTRAINT_VIOLATED` | a field constraint failed | no | yes | 422 |
  | `MODEL.NARROWING_VIOLATION` | an inherited member was widened or removed | no | yes | 422 |
  | `MODEL.LINEARIZATION_INCONSISTENT` | C3 merge failed | no | yes | 422 |
  | `MODEL.INHERITANCE_CYCLE` | class cycle | no | yes | 422 |
  | `MODEL.KIND_MISMATCH` | kind differs from the parent | no | yes | 422 |
  | `MODEL.KIND_IMMUTABLE` | kind change with existing instances | no | yes | 409 |
  | `MODEL.ABSTRACT_INSTANTIATION` | instance of an abstract class | no | yes | 422 |
  | `MODEL.KEY_CONFLICT` | natural key not unique | no | yes | 409 |
  | `MODEL.REFERENCE_INVALID` | reference target missing or not valid in period | no | yes | 422 |
  | `MODEL.REFERENCE_RESTRICTED` | end blocked by a restrict rule | no | yes | 409 |
  | `MODEL.CARDINALITY_VIOLATED` | relationship cardinality | no | yes | 422 |
  | `MODEL.PORT_SIGNATURE_INCOMPATIBLE` | invalid override | no | yes | 422 |
  | `MODEL.PORT_NOT_IMPLEMENTED` | no implementation in the linearization | no | yes | 501 |
  | `MODEL.LENS_REQUIRED` | lens-required change without a lens | no | yes | 422 |
  | `MODEL.MIGRATION_REQUIRED` | breaking change without a migration | no | yes | 422 |
  | `MODEL.CURRENCY_MISMATCH` | money arithmetic across currencies | no | yes | 422 |
  | `MODEL.OBJECT_TOO_LARGE` | size limit | no | yes | 413 |
  | `MODEL.INVALID_VALUE` | a value is not in the canonical representation of its type, or is not canonical data (STD-FND-002, STD-FND-020, STD-FND-022) | no | yes | 422 |
  | `MODEL.UNKNOWN_TYPE` | a value type outside STD-FND-020 | no | yes | 422 |
  | `MODEL.INVALID_NAME` | a slug, class, member or namespace name outside the grammar of STD-FND-016 | no | yes | 422 |
  | `VER.CHANGE_SET_REQUIRED` | direct commit to a `change_set` class on a protected branch | no | yes | 409 |
  | `VER.MERGE_CONFLICT` | merge conflicts | no | yes | 409 |
  | `VER.INVALID_BRANCH_NAME` | branch-name grammar | no | yes | 422 |
  | `VER.TAG_IMMUTABLE` | tag move or reuse | no | yes | 409 |
  | `VER.INHERITANCE_CYCLE` | branch parent-line cycle | no | yes | 422 |
  | `VER.SELECTION_NOT_CLOSED` | partial acceptance not closed under references | no | yes | 422 |
  | `VER.MERGE_NOT_ALLOWED` | merge between branch kinds that STD-VER-011 does not allow (since 1.0-rc1) | no | yes | 409 |
  | `VER.BRANCH_ARCHIVED` | commit to or merge into an archived branch (since 1.0-rc1) | no | yes | 409 |
  | `TIME.OVERLAPPING_VALIDITY` | `set_period` overlap | no | yes | 409 |
  | `TIME.RESERVED_FIELD` | client supplied a transaction time | no | yes | 422 |
  | `LEDG.IMMUTABLE_ENTRY` | update of an entry | no | yes | 409 |
  | `LEDG.ALREADY_REVERSED` | second reversal | no | yes | 409 |
  | `LEDG.REVERSAL_NOT_REVERSIBLE` | reversal of a reversal | no | yes | 409 |
  | `LEDG.UNBALANCED` | double-entry imbalance | no | yes | 422 |
  | `LEDG.PERIOD_CLOSED` | posting into a closed period | no | yes | 409 |
  | `LEDG.CORRECTION_TARGET_MISSING` | merge of a correction without its target | no | yes | 409 |
  | `TXN.HEAD_MOVED` | stale base | yes | yes | 409 |
  | `TXN.READ_SET_CHANGED` | serializable conflict | yes | yes | 409 |
  | `TXN.ALREADY_EXISTS` | create of an existing object | no | yes | 409 |
  | `TXN.IDEMPOTENCY_MISMATCH` | same key, different payload | no | yes | 422 |
  | `LOGIC.LIMIT_EXCEEDED` | budget exhausted | no | no | 429 |
  | `LOGIC.CANCELLED` | cancellation | no | no | 499 |
  | `LOGIC.FORBIDDEN_CAPABILITY` | undeclared or disallowed instruction | no | no | 403 |
  | `LOGIC.FORBIDDEN_TARGET` | generic write to a System-kind object | no | no | 403 |
  | `LOGIC.CONTEXT_IMMUTABLE` | attempt to modify the context | no | no | 500 |
  | `LOGIC.PARAMETER_FORBIDDEN` | identity parameter supplied | no | no | 400 |
  | `LOGIC.TYPE_ERROR` | expression or script type error | no | yes | 422 |
  | `LOGIC.UNKNOWN_FIELD` | script accesses an unknown field | no | yes | 422 |
  | `LOGIC.DIVISION_BY_ZERO` | division by zero | no | yes | 422 |
  | `LOGIC.FLOAT_TO_DECIMAL` | float assigned to a decimal | no | yes | 422 |
  | `LOGIC.ABI_UNSUPPORTED` | asset ABI newer than the kernel | no | no | 501 |
  | `LOGIC.UNVERIFIED_ASSET` | unverified asset on a protected branch | no | no | 403 |
  | `LOGIC.ASSET_QUARANTINED` | quarantined asset | yes (after release) | no | 503 |
  | `LOGIC.SCRIPT_TOO_COMPLEX` | size or AST limits | no | yes | 422 |
  | `LOGIC.REPLAY_INPUT_MISSING` | missing journal record in replay | no | no | 500 |
  | `LOGIC.CONNECTOR_UNAVAILABLE` | breaker open or network failure | yes | yes | 503 |
  | `LOGIC.CONNECTOR_ERROR` | external error response | depends | yes | 502 |
  | `LOGIC.CLASSIFICATION_EGRESS_DENIED` | classified data to a connector | no | yes | 403 |
  | `LOGIC.EGRESS_NOT_ALLOWED` | host not on the allow-list | no | yes | 403 |
  | `LOGIC.NOT_AVAILABLE` | instruction not available in this phase or edition | no | yes | 501 |
  | `RULE.PARSE_ERROR` | governance sheet syntax error (since 1.0-rc2) | no | yes | 422 |
  | `RULE.UNKNOWN_PROPERTY` | undeclared property | no | yes | 422 |
  | `RULE.AMBIGUOUS_CASCADE` | equal-rank conflict | no | yes | 422 |
  | `RULE.LOCKED_OVERRIDE` | override of a locked declaration | no | yes | 409 |
  | `RULE.DECLARATION_UNSATISFIED` | a commit-enforced declaration failed | no | yes | 422 |
  | `RULE.INVARIANT_VIOLATED` | invariant failed | no | yes | 422 |
  | `RULE.VALIDATION_FAILED` | error-level validation or invariant violations of a commit, all reported (since 1.0-rc2) | no | yes | 422 |
  | `RULE.DECISION_DENIED` | decision deny | no | yes | 403 |
  | `RULE.DECISION_REQUIRES` | decision requires steps | no | yes | 202 |
  | `RULE.NO_MATCH` | decision table without a match | no | yes | 422 |
  | `RULE.MULTIPLE_MATCH` | unique-policy violation | no | yes | 422 |
  | `RULE.UNTYPED_ACCESS` | selector or expression on RawDocument content | no | yes | 422 |
  | `RULE.TESTS_FAILED` | merge blocked by rule tests | no | yes | 409 |
  | `FLOW.TRANSITION_NOT_ALLOWED` | undeclared transition | no | yes | 409 |
  | `FLOW.GUARD_FAILED` | guard failed | no | yes | 409 |
  | `FLOW.STATE_DIRECT_WRITE` | direct state write | no | yes | 409 |
  | `FLOW.PORT_UNAVAILABLE` | port not available in the lifecycle state (since 1.0-rc3) | no | yes | 409 |
  | `FLOW.EFFECT_FAILED` | an entry or exit effect of a transition failed (since 1.0-rc3) | no | yes | 422 |
  | `FLOW.FIELD_RULE_VIOLATED` | a per-state field rule: a read-only field written or a required field missing (since 1.0-rc3) | no | yes | 422 |
  | `FLOW.STEP_TIMED_OUT` | the timeout of a saga step attempt passed before its process recorded an outcome (since 1.0-rc10) | no | yes | 409 |
  | `FLOW.DIALOGUE_EXPIRED` | a dialogue was continued after the expiry of its request for input (since 1.0-rc11) | no | yes | 409 |
  | `EVT.UNKNOWN_EVENT_TYPE` | undeclared event | no | yes | 422 |
  | `QRY.SCAN_LIMIT` | unindexed scan too large | no | yes | 422 |
  | `QRY.INVALID_QUERY` | malformed query | no | yes | 400 |
  | `QRY.NOT_FOUND_AT_TIME` | object absent at the coordinates | no | yes | 404 |
  | `QRY.CLASSIFICATION_NOT_EMBEDDABLE` | vector index on sensitive data | no | yes | 422 |
  | `ANL.PROJECTION_STALE` | a balance read asks for a commit that the projection does not reflect yet (since 1.0-rc9) | yes | yes | 409 |
  | `IAM.DENIED` | authorization denied (visible resource) | no | yes | 403 |
  | `IAM.NOT_FOUND` | resource invisible or missing | no | yes | 404 |
  | `IAM.DELEGATION_EXPIRED` | delegation expired | no | yes | 401 |
  | `IAM.KEY_UNAVAILABLE` | customer key revoked | no | no | 503 |
  | `TEN.SUSPENDED` | tenant suspended | no | yes | 423 |
  | `TEN.OVERRIDE_LOCKED` | overlay policy violation | no | yes | 409 |
  | `PKG.SIGNATURE_INVALID` | Buk signature invalid | no | yes | 422 |
  | `PKG.MANIFEST_INVALID` | Buk manifest invalid | no | yes | 422 |
  | `PKG.NAMESPACE_VIOLATION` | Buk changes a foreign namespace | no | yes | 409 |
  | `PKG.CONFIGURATION_INCOMPLETE` | required configuration missing | no | yes | 409 |
  | `PKG.ARCHIVE_INVALID` | a Buk archive is not sound: format, index, content or root (since 1.0-rc11) | no | yes | 422 |
  | `PKG.RESOLUTION_FAILED` | the dependencies of a Buk cannot be resolved; the details list every conflict (since 1.0-rc11) | no | yes | 409 |
  | `PKG.VALIDATION_FAILED` | the validation or a scenario of a Buk failed where it was to be installed (since 1.0-rc11) | no | yes | 422 |
  | `PKG.NOT_INSTALLED` | a class of a Buk is used on a branch where the Buk is not installed (since 1.0-rc11) | no | yes | 409 |
  | `PKG.DEPENDENTS_EXIST` | a Buk that installed Buks depend on cannot be removed (since 1.0-rc11) | no | yes | 409 |
  | `PKG.NOT_VERIFIED` | a protected line admits only verified Buks, by their own change sets (since 1.0-rc11) | no | yes | 409 |
  | `PROOF.SIGNATURE_INVALID` | signature verification failed | no | no | 422 |
  | `PROOF.VALUE_ERASED` | value crypto-shredded | no | yes | 410 |
  | `PROOF.VERIFICATION_FAILED` | a proof, an archive or an authenticated ciphertext does not verify (since 1.0-rc1) | no | yes | 422 |
  | `SYNC.INTEGRITY_FAILURE` | received data invalid | no | no | 422 |
  | `SYNC.UPSTREAM_UNAVAILABLE` | parent unreachable | yes | yes | 502 |
  | `AI.CLASSIFICATION_BLOCKED` | disallowed data for the route | no | yes | 403 |
  | `AI.BUDGET_EXHAUSTED` | AI budget exhausted | no | yes | 429 |
  | `AI.OUTPUT_INVALID` | output not conforming to the schema | yes | yes | 502 |
  | `AI.PROVIDER_UNAVAILABLE` | provider failure | yes | yes | 503 |
  | `AUD.LEGAL_HOLD_ACTIVE` | action blocked by a hold | no | yes | 423 |
  | `BILL.LICENCE_INACTIVE` | licence lapsed | no | yes | 402 |
  | `BILL.NOT_ENTITLED` | outside plan | no | yes | 402 |
  | `OPS.QUOTA_EXCEEDED` | quota reached | no | yes | 429 |
  | `INT.PROTOCOL_ERROR` | malformed envelope, message before the handshake, duplicate id, unknown type (since 1.0-rc2) | no | yes | 400 |
  | `INT.VERSION_UNSUPPORTED` | protocol mismatch | no | no | 426 |
  | `INT.CURSOR_EXPIRED` | subscription cursor too old | no | yes | 410 |
  | `ADDR.CONFLICTING_SELECTORS` | incompatible URI selectors | no | yes | 400 |
  | `NOD.STORAGE_UNAVAILABLE` | authoritative store unavailable | yes | no | 503 |
  | `NOD.BLOB_UNAVAILABLE` | chunk or blob unavailable | yes | yes | 503 |
  | `NOD.CLOCK_SKEW` | clock skew alert (event, not a response) | — | — | — |
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-6010…6199
- **Satisfies:** AR-026, NR-USE-006
- **Notes:** System chapters may register additional codes in their own areas (`FUND.*` belongs to the fund-operations Buk). All codes appear in the generated index. Since 1.0-rc9 (DEC-101, finding P-2, L-8): `ANL.PROJECTION_STALE` carries `details` `{projection, min_commit, watermark}` (STD-KIND-033), and `LEDG.UNBALANCED` `details.groups` (STD-KIND-024). Since 1.0-rc10 (DEC-105, finding S-4): `FLOW.STEP_TIMED_OUT` is the code of the recorded outcome `timed_out` of a saga step attempt and of the `error` of a saga it ends (STD-TXN-081).

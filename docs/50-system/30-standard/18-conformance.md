---
id: UBS-STD-18
title: BPA Standard — Conformance, Profiles, Extensions and Certification (CONF)
status: draft
phase: PH-0
depends_on: [UBS-STD-00]
---

# BPA Standard — Conformance (CONF)

### STD-CONF-001 — Conformance vector format
- **Clause:** A conformance vector MUST be a canonical JSON document (`DAT-ConformanceVector`) that is independent of implementation language. Vectors are grouped by clause and profile, and packaged with a signed manifest per standard release.
- **Grammar / Schema:** `DAT-ConformanceVector`
- **Conformance vectors:** —
- **Satisfies:** FR-STD-021, FR-STD-022
- **Notes:** —

```yaml
DAT-ConformanceVector:
  id: { type: text, required: true, description: "VER-CONF-nnnn" }
  clauses: { type: list, required: true, description: "STD clause ids exercised" }
  profile: { type: text, required: true, description: "profile name" }
  polarity: { type: enum, required: true, description: "positive | negative" }
  setup: { type: list, required: true, description: "ordered adapter operations establishing the initial state (genesis, classes, objects)" }
  steps: { type: list, required: true, description: "ordered operations with expected results {op, input, expect: {result | error_code, match: exact|subset|hash}}" }
  tags: { type: list, required: false, description: "labels such as `prototype` (the vector is required of the PH-0 prototype) (DEC-032)" }
  determinism: { type: composite, required: false, description: "fixed now, entropy seed, tzdb version" }
  description: { type: text, required: true, description: "what is checked" }
```

### STD-CONF-002 — Adapter protocol
- **Clause:** Implementations are driven by the runner through an adapter speaking UBTP (STD-PROTO) or an in-process adapter with the same message structures. The adapter MUST additionally support the test-only operations `reset`, `set_now`, `set_entropy_seed`, `load_genesis` and `export_state`. It MUST be disabled in production builds.
- **Grammar / Schema:** —
- **Conformance vectors:** —
- **Satisfies:** FR-STD-021, CTR-014
- **Notes:** —

### STD-CONF-003 — Runner report
- **Clause:** The runner MUST produce `DAT-ConformanceReport`, signed by the runner key, listing every vector with its outcome (`pass`, `fail`, `not_applicable` outside the claimed profiles) and failure details.
- **Grammar / Schema:** `DAT-ConformanceReport`
- **Conformance vectors:** —
- **Satisfies:** FR-STD-023
- **Notes:** —

```yaml
DAT-ConformanceReport:
  standard_version: { type: text, required: true, description: "BPA version" }
  implementation: { type: composite, required: true, description: "{name, vendor, version, build_hash, backends}" }
  profiles_claimed: { type: list, required: true, description: "profile names" }
  results: { type: list, required: true, description: "{vector, outcome, detail}" }
  summary: { type: map, required: true, description: "counts per profile and outcome" }
  environment: { type: map, required: true, description: "OS, CPU, database versions" }
  signature: { type: composite, required: true, description: "DAT-Signature (runner)" }
```

### STD-CONF-004 — Profile conformance
- **Clause:** An implementation conforms to a profile when every vector of the profile passes and every MUST clause of the profile is implemented. Claims MUST name the standard version and profiles, and SHOULD reference a public report.
- **Grammar / Schema:** —
- **Conformance vectors:** —
- **Satisfies:** FR-STD-014, FR-STD-051
- **Notes:** Since 1.0-rc12 (DEC-117): the clauses and vectors of optional parts do not count (STD-CONF-006). The instruction catalogue of the ABI (STD-ISA-001) is the vocabulary of the ABI and not a claim of support (finding K11-3, DEC-109 item 6): it lists every instruction of the ABI version, including those of optional parts and of clauses an implementation does not claim. An instruction whose clause an implementation does not claim MUST be answered with `LOGIC.NOT_AVAILABLE`, the details naming the `instruction` and its `clause`; the catalogue itself is the same in every implementation of the ABI version.

### STD-CONF-006 — Optional parts
- **Clause:** A clause that carries a **Part** line belongs to the optional part the line names and is not part of BPA 1.0. An implementation conforms to a profile of BPA 1.0 (STD-CONF-004) without implementing the clauses of optional parts, and a vector that names a clause of an optional part among its `clauses` is a vector of that part: it MUST NOT be counted for or against the conformance to a profile, and the runner MUST report it as `not_applicable` unless the part is claimed. An implementation MAY claim an optional part in addition to a profile; it MUST then implement every MUST clause of the part and pass every vector of the part, and the claim MUST name the part. A release MUST list its optional parts with their clauses and their vectors in its manifest. Where a clause of BPA 1.0 refers to a clause of an optional part, the requirement applies only to an implementation that claims the part.
- **Grammar / Schema:** —
- **Conformance vectors:** —
- **Satisfies:** FR-STD-014, FR-STD-011
- **Notes:** Since 1.0-rc12 (DEC-117).
  - **Why.** BPA 1.0 contains what the reference kernel implements when 1.0 is released, so that a claim of 1.0 can pass every vector of its profiles. Clauses written for capabilities of a later phase stay in the standard as optional parts; a later minor release may make a part a part of a profile, keep it optional or change it. Until then the text of a part is a draft that an implementation may claim.
  - **The rule of a release** (`scope.json`, member `rule.parts`). A clause of the scope is an optional part when it is not in the scope of the release named by `kept`, it has a **Satisfies** line, and none of the requirements it satisfies is planned up to the phase the rule names; and when `decided` names it with its decision. The builder refuses a release whose **Part** lines, `scope.json` and rule disagree. For 1.0-rc12: `kept` is 1.0-rc7 (the clauses of the releases of PH-1, implemented in full by the accepted kernel), the phase is PH-3, and STD-TXN-052 and STD-ISA-081 are decided (DEC-117).
  - **A vector of two parts** belongs to the first part its `clauses` name. A vector is never moved between the release and a part by editing it: the `clauses` of a released vector are fixed (STD-CONF-030).
  - **Schemas and members.** A `DAT-*` block that only clauses of optional parts name is a schema of the parts. A member of a BPA 1.0 schema that only a part uses (for example `configuration` of `DAT-PkgManifest`, STD-PKG-024) stays in the schema; an implementation that does not claim the part accepts and stores it and gives it no effect, unless the clause of the member says otherwise.
  - **Release files.** The clauses of a part are in `spec/parts/<part>.md`, its schemas in `spec/parts/schemas/`; `coverage.md` and the manifest (`parts: {name: {clauses, vectors}}`) list them apart from the release, whose counts (`clauses`, `vectors`, MUST coverage) are those of BPA 1.0 only.
  - **Parts of 1.0-rc12:**

    | Part | Clauses | Subject |
    |---|---|---|
    | `Erasure` | STD-OBJ-010, STD-OBJ-011 | encrypted fields under subject keys, erasure (crypto-shredding) |
    | `Relations` | STD-LGS-050, STD-LGS-051 | authorization relations and relation-based access rules |
    | `Masking` | STD-LGS-052 | field masking |
    | `Dialogues` | STD-ISA-101 | `ask.input` and dialogues |
    | `Replay` | STD-TXN-052 | replayed deliveries |
    | `Quarantine` | STD-CTX-031 | quarantine of logic assets |
    | `Overlays` | STD-VER-082 | upstream change detection |
    | `Notifications` | STD-ISA-071 | `emit.notify` |
    | `Search` | STD-ISA-081, STD-ISA-082, STD-ISA-083 | `search.aggregate`, `search.traverse`, `search.text` |
    | `Paths` | STD-ADDR-003, STD-ADDR-004 | short forms and VFS alias mapping |
    | `Rest` | STD-PROTO-021 | REST facade mapping |
    | `PackageAdministration` | STD-PKG-024, STD-PKG-032, STD-PKG-041 | required configuration, genesis Buks as archives, deprecation notices |

### STD-CONF-005 — Adapter operations
- **Clause:** Until the Protocol profile defines UBTP messages, vectors MUST use only the adapter operations below; an adapter MUST implement each operation of the profiles it claims. Inputs and results are canonical JSON. An operation fails with a registered error code (STD-ERR-002). `match: exact` compares the whole result, `subset` compares only the members present in the expected result (recursively for objects, element-wise for arrays of equal length).

  | Operation | Input | Result |
  |---|---|---|
  | `canonical_json` | `{value}` | canonical text of the value after NFC normalisation of every string (STD-FND-001…003) |
  | `content_id` | `{domain, value}` | content identifier of `domain 0x00 canonical(value)` (STD-FND-010, STD-FND-011) |
  | `normalize_text` | `{text}` | text in NFC (STD-FND-003) |
  | `check_name` | `{grammar, text}` | `true`; grammars `slug`, `class-name`, `member-name`, `namespace`, `branch-name`, `uuid`, `uuid-v7` |
  | `validate_value` | `{type, constraints, value}` | the canonical value (STD-FND-020…027); since 1.0-rc1 `value_types` (list of `DAT-ValueTypeDecl`) declares custom types (STD-FND-026) |
  | `decimal` | `{op, a, b, scale, rounding}` | decimal string; `op` is `canonical`, `add`, `sub`, `mul`, `div` or `round` (STD-FND-022) |
  | `money` | `{op, a, b}` | money value; `op` is `add` or `sub` (STD-FND-023) |
  | `local_to_instant` | `{date, time, tz, disambiguation}` | instant (STD-FND-024) |
  | `classification_covers` | `{clearances, level}` | boolean (STD-FND-027) |
  | `version_hash` | `{envelope, body}` | `{body_ref, version_hash}` (STD-OBJ-002) |
  | `entry_hash` | `{entry, body}` | `{body_ref, entry_hash}` (STD-KIND-020) |
  | `commit_id` | `{commit}` | commit identifier (STD-VER-001) |
  | `tree_root` | `{entries}` | root of the prolly tree over sorted `[key, hash]` pairs (STD-PROOF-001) |
  | `linearize` | `{classes, class}` | `L(class)` as a list of class names (STD-CLS-011) |
  | `effective_class` | `{classes, class, extensions}` | the effective definition (STD-CLS-001…014); since 1.0-rc1 with `ports` when any are declared, and with the given `DAT-ClassExtension` items applied (STD-CLS-030) |
  | `dispatch` | `{classes, class, port, after, extensions}` | `{class, impl}` of the implementation that runs; `after` continues the search as `run.super` does (STD-CLS-020). Since 1.0-rc1. |
  | `type_selector` | `{classes, class, selector, only}` | `{matches, specificity}` (STD-CLS-022). Since 1.0-rc1. |
  | `blind_index` | `{key, type, constraints, value}` | the blind index of the value under the 32-byte hexadecimal key (STD-OBJ-012). Since 1.0-rc1. |
  | `reset`, `set_now`, `load_genesis` | `{}`, `{now}`, `{classes}` | `true` (STD-CONF-002); since 1.0-rc1 `load_genesis` also takes `value_types` for fields of custom types (STD-FND-026) |
  | `set_limits` | `{max_body_bytes, max_derivation_inputs, max_violations}` | `true`; the configured body limit (STD-OBJ-009), the maximum of derivation inputs and, since 1.0-rc2, the maximum of reported violations (STD-LGS-030) (STD-TXN-030) for the following operations; `reset` restores the defaults of 16 MiB and 10,000. Since BPA 1.0-rc1. |
  | `create_branch` | `{name, from, parent_line}` | `{head}`, the cseq of the fork commit; since 1.0-rc1 `parent_line` `{branch, mode, pin}` (`pin` a cseq of the parent) creates an inheriting branch that starts empty at cseq 0 (STD-VER-080) |
  | `commit` | `{branch, changes, process}` | `{cseq, versions, entries, retroactive}` (`DAT-AdapterChange`); `process` is `{serializable, reads}` with `reads` mapping objects to the version hashes read; `retroactive` lists `{object_id, from, to}` per retroactive change (STD-TIME-030); a supplied `tx_time` fails with `TIME.RESERVED_FIELD`. Since 1.0-rc1 the result also has `commit_id` and `tx_time`, and `process` may give `process_id`, `kind`, `initiator`, `trigger`, `parent_process`, `idempotency_key`, `effects` (list of `{type, object_id, payload}`) and `abort` (the result is then `{state: aborted}`) (STD-TXN-030…050). Since 1.0-rc8 a create or update may give `schema_version`, an older schema version of its body (STD-CLS-061) |
  | `read` | `{branch, object_id, asof, time}` | `{version_hash, body, valid, tombstone}`; since 1.0-rc1 with the snapshot selectors of convention 9, `provenance` (adds `{branch, cseq, commit_id}`, STD-VER-081) and `follow` (a reference field; adds `targets` read at the same coordinates, STD-TIME-013); the result carries `evaluated_at` (STD-TIME-015) and, for derived versions, `provenance_ref`; since 1.0-rc8 `schema_version` selects the schema version of the body, and a body lensed from another version carries `schema_version` (STD-CLS-061); `as: {principal, clearances, ctx}` reads as a viewer, with access rules and masking (STD-LGS-051, -052) |
  | `read_ledger` | `{branch, class, ledger_key, asof, time}` | `{entries}`, each `{entry_id, seq, entry_hash, valid_at, body}`; since 1.0-rc1 with the selectors of convention 9 and `evaluated_at` in the result; since 1.0-rc12 without `ledger_key` every entry of the class in posting order, each with `ledger_key` and `cseq` (STD-KIND-020) |
  | `merge` | `{source, target}` | `{cseq, merged, appended}`; `merged` is false when the source is already contained in the target (no commit); `appended` maps appended entries to `{seq, source_seq}`; on conflict `VER.MERGE_CONFLICT`. Since 1.0-rc1 `resolutions` (list of `{object_id, path, choice, value, resolver, reason}`) resolve conflicts and are returned as `DAT-Resolution` items, and `process` is as for `commit` (STD-VER-011, -055, -058) |
  | `diff` | `{from, to}`, each `{branch, time}` | list of `DAT-DiffEntry` by object, top-level field paths, ledger entries as `appended` (STD-VER-030) |
  | `export_state` | `{branch, time}` | `{root, entries}` of the state tree (STD-PROOF-001) |
  | `list_objects` | `{branch, class, only, time}` | `{objects}`, the sorted identifiers of live objects matching the class filter (STD-CLS-022). Since 1.0-rc1. |
  | `traverse` | `{branch, object_id, relation, time}` | `{objects}`, the sorted identifiers of live objects reached through a relationship field or an inverse name (STD-CLS-040). Since 1.0-rc1. |
  | `class_at` | `{branch, class, time}` | the effective definition with the extensions visible at that coordinate (STD-CLS-030). Since 1.0-rc1. |
  | `check_expr` | `{expr, classes, class, params_types, target}` | `{type}`, the static type of an L1 expression with `this` of the class and `params` of the given field declarations (STD-EXPR-001, -002). Since 1.0-rc1. |
  | `eval_expr` | `{expr, classes, class, this, old, params_types, params, ctx, target, objects, calendars, rates, business_tz, max_units, max_items}` | `{value, type}`; the value is canonical JSON, assigned to `target` (a field declaration) when given; `objects` maps URIs to bodies for `ref` and `exists`; `calendars` and `rates` provide the business calendars and rate objects of the function library (STD-EXPR-001…005). Since 1.0-rc1. |
  | `parse_uri` | `{uri}` | `{tenant, vae, class, slug, selectors, version, canonical}` (STD-ADDR-001, -002). Since 1.0-rc1. |
  | `parse_did`, `key_did` | `{did}`; `{public_key}` | `{form, tenant, vae, uuid}` or `{form, public_key}`; the key-form DID of a public key (STD-ADDR-010). Since 1.0-rc1. |
  | `public_key`, `sign` | `{seed}`; `{seed, content_id, signer, key_id, role}` | the Ed25519 public key of a 32-byte hexadecimal seed in base64url; a `DAT-Signature` (STD-PROOF-010). Since 1.0-rc1. |
  | `verify_signature` | `{signature, content_id, did, at}` | `true`; `did` is a DID document `{id, keys}`, `at` the signed time (STD-PROOF-010, -011). Since 1.0-rc1. |
  | `aead_decrypt` | `{alg, key, nonce, aad, ciphertext}` | the plaintext; hexadecimal inputs and output (STD-CONF-011). Since 1.0-rc1. |
  | `inclusion_proof`, `verify_inclusion` | `{entries, key}`; `{proof, root, dids}` | `DAT-InclusionProof` without `commit` over the given tree entries; `true` (STD-PROOF-020). Since 1.0-rc1. |
  | `verify_consistency` | `{commits, from, to, dids}` | `true` (STD-PROOF-021). Since 1.0-rc1. |
  | `node_did`, `rotate_node_key` | `{}`; `{seed}` | the DID document of the adapter's node key with its history (convention 10) (STD-PROOF-011). Since 1.0-rc1. |
  | `commit_record` | `{branch}` and a selector | the signed commit record with its `commit_id` (STD-VER-001, STD-PROOF-010). Since 1.0-rc1. |
  | `prove` | `{branch, object_id}` or `{branch, entry_id}`, and a selector | `{key, proof}`, a `DAT-InclusionProof` with the signed commit record (STD-PROOF-020). Since 1.0-rc1. |
  | `consistency_proof` | `{branch, from, to}` (cseqs) | `{length, records, from_commit, to_commit}` (STD-PROOF-021). Since 1.0-rc1. |
  | `tenant_root` | `{}` | `{branches, heads, root, signature}` (STD-PROOF-030). Since 1.0-rc1. |
  | `export_archive`, `import_archive` | `{}`; `{archive}` | `{counts, archive}` with counts of version records, entries, commits, refs and tags; `{branches}` mapping each imported branch to its head cseq (STD-PROOF-070). Since 1.0-rc1. |
  | `resolve` | `{uri}` | the version the URI addresses, as `read`, with `object_id`, `branch`, `redirected` and the current `canonical` URI (STD-ADDR-001, -002). Since 1.0-rc1. |
  | `query` | `DAT-Query` members `from`, `only`, `where`, `order_by`, `limit`, `cursor`, with `branch`, `asof` and a selector | `{objects, cursor, evaluated_at}`; `cursor` is present when more rows follow (STD-EXPR-011). Since 1.0-rc1. Since 1.0-rc8 `as` makes the query as a viewer (STD-LGS-051, -052). |
  | `did_document` | `{did}` | the DID document: derived for the key form, the node's own for its registered DID (STD-ADDR-010). Since 1.0-rc1. |
  | `instructions`, `profile_limits` | `{}`; `{profile}` | the `DAT-InstructionDecl` items of ABI 1.0 (STD-ISA-001); the default limits and families of a profile (STD-CTX-004). Since 1.0-rc1. |
  | `execute` | `{branch, asset, function, args}` or `{branch, target, port, params}`, with `ctx`, `process`, `limits`, `grants`, `entropy_seed`, `world`, `serializable`, `max_attempts`, `cancel_after_units`, `interfere` | `{result, attempts, cseq, metering, process_id}`: runs a host program as one process and commits its unit of work (convention 11; STD-CTX-*, STD-ISA-*, STD-TXN-023). `grants` stands in for policies (STD-ISA-005); `world` gives the values of `adapter.observe`; `cancel_after_units` cancels the execution; `interfere` commits changes of another process before the flush of the given attempt. Since 1.0-rc1. |
  | `journal`, `metering`, `metering_total` | `{process_id}`; `{process_id}`; `{}` | `DAT-Journal` with `logic` reported as `logic_versions`; `DAT-MeteringRecord`; `{tenants}` with units and processes per tenant (STD-CTX-006, -011). Since 1.0-rc1. |
  | `replay` | `{process_id, tamper, drop}` | `{outcome, divergence}`; `tamper` `{seq, result}` replaces a journaled result and `drop` removes the records from that sequence number on (STD-CTX-012). Since 1.0-rc1. |
  | `verify_asset` | `{branch, object_id, verifier}` | `{verified, record, record_id}` with the `DAT-VerificationRecord` (STD-CTX-023, -024). Since 1.0-rc1. |
  | `bpu_descriptor`, `bpu_state`, `verify_bpu` | `{branch, class}`; `{branch, object_id}`; `{branch, class}` | `DAT-BpuDescriptor`; `{timeline, entries}`; `{passed, checks}` (STD-BPU-001, -002, -011). Since 1.0-rc1. |
  | `branch_info` | `{branch}` | `{name, kind, state, expires_at, cseq, head, created_from, parent_line}` (STD-VER-010, -011). Since 1.0-rc1. |
  | `set_parent_line` | `{branch, parent_line}` | `true`; replaces the parent line (STD-VER-080). Since 1.0-rc1. |
  | `commit_info` | `{branch}` and a selector | `{branch, cseq, commit_id, tx_time, parents, rule_binding, process_id, change_set, resolutions, reverts}` of the selected commit; `rule_binding.classes` items are `{class, class_version}` or `{class: ClassExtension, object_id, class_version}` (STD-TIME-040). Since 1.0-rc1. |
  | `parse_sheet` | `{source}` | `{ast, source}`, the AST and the canonical text of a governance sheet (STD-LGS-001, -002). Since 1.0-rc2. |
  | `check_sheet` | `{source` or `ast, classes, properties}` | `true`; the selectors are checked against the classes and the declarations against the kernel properties plus the given `DAT-PropertyDecl` items (STD-LGS-010, -011, -020). Since 1.0-rc2. |
  | `specificity` | `{classes, selector}` | `{specificity}`, the tuple `(d, a, s, x)` of one selector given as text (STD-LGS-021). Since 1.0-rc2. |
  | `cascade` | `{branch, object_id, ctx}`, `asof` and a selector | `{properties, bindings, evaluated_at}`: the effective value of every property path and the versions of the sheets evaluated (STD-LGS-020, -022). Since 1.0-rc2. |
  | `explain_cascade` | `{branch, object_id, property, ctx}`, `asof` and a selector | `DAT-CascadeExplanation` (STD-LGS-023). Since 1.0-rc2. |
  | `validate` | `{branch, changes, process}` | `{violations, warnings}` of the commit the changes would make, without committing (STD-LGS-030, FR-RULE-035). Since 1.0-rc2. |
  | `decide` | `{branch, object_id, port, params, ctx}` and a selector | `DAT-DecisionResult` of the port call (STD-LGS-031). Since 1.0-rc2. |
  | `parse_query` | `{text}` | the `DAT-Query` of the textual form (STD-EXPR-010); `query` also takes `text` in place of the JSON members. Since 1.0-rc2. |
  | `ubtp` | `{session, messages}` | `{responses}`: the in-process UBTP binding handles the `DAT-UbtpEnvelope` messages on the named session (default `s1`, kept across calls) and returns the frames produced in order (STD-PROTO-001…020); `process_id` and `pending_change_id` of its frames are implementation-assigned. Since 1.0-rc2. |
  | `actions` | `{branch, object_id, ctx}` and a selector | `{state, actions}` of the object as `read.actions` gives them without a principal (STD-ISA-036). Since 1.0-rc3. |
  | `close_period`, `reopen_period` | `{branch, period, artefact_id, process, signer}`; `{branch, period, reason, process}` | `{cseq, commit_id, artefact_id, tag, sequence, balances}`; `{cseq, commit_id, state, reason}` (STD-KIND-025, -026). Since 1.0-rc8. |
  | `match`, `unmatch` | `{branch, match_set, left, right, rules, commit, process}`; `{branch, match_set, entry_id, reason, process}` | `{matches, breaks, cseq?}`, each match `{rule, rule_ref, left, right, entry_id?}`, breaks `{left, right}`; `{cseq, entry_id, unmatches}` (STD-KIND-027, -028). Since 1.0-rc8. |
  | `restate` | `{branch, time, name, mode, materiality, process}` | `{branch, mode, processes, not_rerun, changes, process_id}` (`process` and `process_id` since 1.0-rc9); `processes` are `{process_id, cseq}` of the original processes and the commits of their re-runs, `changes` `{object_id, class, old, new, material?}` in object order (STD-TIME-042). Since 1.0-rc8. |
  | `decide_table`, `check_table` | `{branch, table, inputs, asof}`; `{table}` (the declaration) | `{outputs, rows}`; `{gaps, overlaps, unchecked, points}` (STD-LGS-040). Since 1.0-rc8. |
  | `pending_change`, `approve` | `{pending_change_id}`; `{pending_change_id, approver, decision, comment, auth_level, on_behalf_of, roles, signature, preview}` | `DAT-PendingChange` members with `pending_change_id`, `requirements`, `approvals`, `state` and, when set, `expires_at`, `voided`, `changed_since`, `invalid_reason`, `cseq` (STD-TXN-060, STD-LGS-041…043). `execute` takes `defer` and returns `pending` when it stores one. Since 1.0-rc8. Since 1.0-rc9 the result also carries `supersedes`, `superseded_by` and `invalid_details` when set, `execute` takes `rerun_of`, and `approve` takes `preview` (default: the current preview). Since 1.0-rc10 the result also carries `withdrawn_by` and `withdraw_reason` when set, and the state may be `withdrawn`. |
  | `withdraw_pending_change` | `{pending_change_id, principal, reason}` | the pending change, `withdrawn` when `principal` is its requester and it was `pending` (STD-TXN-060). Since 1.0-rc10. |
  | `reassign_pending_change` | `{pending_change_id, principal, to, comment}` | the pending change with `reassignments`, after `principal` passed its place among the approvers to `to` (STD-LGS-041). Since 1.0-rc12. |
  | `delegation` | `{delegator, delegate, from, until}` | the directory entry `{delegator, delegate, from?, until?}`: `delegate` may act for `delegator` between the instants `from` and `until` (open when absent); a later entry for the same pair replaces the earlier one (STD-LGS-041). Since 1.0-rc9. Since 1.0-rc10 `revoke: true` ends the delegation of the pair now and returns the entry with `revoked_at`. |
  | `simulate` | `{source, target, from, to, select, budget, run_id, change_set}` | `{source, target, window, budget, coverage, results, changed, run_id}`; each result `{process_id, date, actual, simulated, changed}` (STD-LGS-044). Since 1.0-rc8. Since 1.0-rc10 each result also carries `control`, and `changed` compares `simulated` with it. |
  | `attachments`, `rule_scope` | `{branch, rule, asof, history}`; `{branch, rule, asof, class, vae, branch_kind}`; each with a selector | `{asof, attachments}`; `{rule, rule_class, asof, rule_version, own_scope, attached, attachments, applies}` (STD-LGS-046). Since 1.0-rc10. |
  | `rule_tests` | `{branch, tests, rules}` or `{source, target, resolutions, tests, rules}` | `{branch, source, target, tests, passed, failed}`; each test `{test, name, kind, rules, passed, expected}` with `actual` or `error: {code}` (STD-LGS-047). Since 1.0-rc10. |
  | `start_workflow` | `{branch, definition, instance_id, variables, process, ctx}` (`ctx: {role, principal_kind}` since 1.0-rc13) | `{instance_id, status, definition_version, variables, waiting, error}`; each waiting step `{step, type, visit, since}` with `event_type` and `key`, `due`, `assignee` or `child` (STD-TXN-090). Since 1.0-rc8. |
  | `deliver_event`, `complete_task` | `{branch, event_id, event_type, key, payload}`; `{branch, instance, step, principal, data, visit}` | `{woken}` (`{instance_id, step, visit}` or null, with `buffered`); the instance as `start_workflow`; a repeated delivery or completion adds `duplicate: true` (STD-TXN-091). Since 1.0-rc8. |
  | `migrate_workflow` | `{branch, instance, version, step_map}` | the instance as `start_workflow` (STD-TXN-092). Since 1.0-rc8. |
  | `resume_workflow` | `{branch, instance, principal, reason}` | the instance as `start_workflow`, with `failure` when a step could not be executed (STD-TXN-093). Since 1.0-rc11. |
  | `dialogue` | `{dialogue}` | `{dialogue, state, principal, expires_at, request, rounds, answered}` of a dialogue opened by `ask.input`, the state `open`, `completed` or `expired`; `execute` takes `dialogue` and `answers` to continue one and returns `needs_input` when the logic asks (STD-ISA-101). Since 1.0-rc11. |
  | `buk_manifest`, `buk_pack`, `buk_sign`, `buk_check` | `{manifest}`; `{manifest, items}`; `{archive, seed, key_id}`; `{archive, publishers, at}` | the manifest in canonical form; the unsigned `DAT-PkgArchive`; the archive with the publisher's signature; `{root, name, version, publisher, items, signed_by}` (STD-PKG-001, -002, -003). Pure. Since 1.0-rc11. |
  | `buk_range`, `buk_resolve` | `{range, versions}`; `{requirements, available, installed, abi}` | `{matching, selected}`; the `DAT-PkgLock`, or `PKG.RESOLUTION_FAILED` with every `DAT-PkgConflict` (STD-PKG-010, -011, -012). Pure. Since 1.0-rc11. |
  | `buk_trust` | `{did, role}` | `{did, role, keys}`: the DID document is trusted by the VAE as `publisher` (default) or `verifier` (STD-PKG-002, -051). Since 1.0-rc11. |
  | `buk_verify` | `{archive, previous, dependencies, publishers}` | the `DAT-PkgVerification` of the archive, signed by the node (STD-PKG-050). Since 1.0-rc11. |
  | `buk_install`, `buk_remove` | `{archive, with, target, change_set, loader, principal, grants, verifications}`; `{buk, target, change_set, loader, principal, grants}` | `{buk, version, action, loader, change_set, plan, lock}` (no `lock` for a removal): the operation is staged on the loader branch and the change set is open; it takes effect with `change_set {action: merge}` (STD-PKG-020, -021, -022, -030, -040, -051). Since 1.0-rc11. |
  | `buk_bootstrap` | `{archive}` | `{buk, version, status, cseq}` with the status `installed` or `unchanged` (STD-PKG-032). Since 1.0-rc11. |
  | `buks`, `buk_info`, `buk_origin` | `{branch}`; `{branch, buk}`; `{branch, object_id}` or `{branch, class}`, each with a selector | `{buks}`, each the members of `DAT-PkgInstallation` without `items`, with `uri` and, when they apply, `warnings` and `configuration_missing`; one of them with `items`; `{buk, version, path, kind, status, uri}` (STD-PKG-004, -024, -041). Since 1.0-rc11. |
  | `buk_configure` | `{branch, buk, values, principal}` | the record as `buk_info`, with `cseq` (STD-PKG-024). Since 1.0-rc11. |
  | `buk_deprecate` | `{notice}` | `{name, versions, notices}` (STD-PKG-041). Since 1.0-rc11. |
  | `run_saga` | `{branch, saga, process, interrupt_after}` | `{saga_id, status, completed, compensated, error, commits}`, or `{saga_id, status: interrupted, commits}` (STD-TXN-080). Since 1.0-rc8. Since 1.0-rc10 the result carries `outcomes`, the status may be `escalated`, and `execute` takes `process: {saga, saga_step}` (STD-TXN-081). |
  | `quarantine_policy`, `release_quarantine` | `{threshold, window, releasers}`; `{branch, quarantine, principal, reason, release_id}` | the policy; `{quarantine, asset_version, released, cseq}` (STD-CTX-031). Since 1.0-rc8. |
  | `change_class` | `{branch, class, lens}` | `{class, from, to, classification, changes, totality}` (STD-CLS-050, -062). Since 1.0-rc8. |
  | `classify_change`, `apply_lens`, `check_lens` | `{from, to, stored, lens}`; `{lens, from, to, body, direction}`; `{lens, from, to, stored}` | `{classification, changes, totality}`; `{body}`; `{total, generated, stored, failures, ungenerated}` (STD-CLS-050, -060, -062). Since 1.0-rc8. |
  | `upstream_changes`, `resolve_upstream` | `{branch}`; `{branch, object_id, mode, resolutions, process}` | `{changes}`, each `{object_id, state, before, after}`; `{object_id, mode, before, after, body, cseq}` (STD-VER-082). Since 1.0-rc8. |
  | `fx_rate`, `convert` | `{branch, from, to, source, rate_type, asof}` and a selector; `{branch, amount, to, source, rate_type, asof, rounding, rate_version}` and a selector | the rate reference `{from, to, rate, source, rate_type, uri, object_id, version, valid, asof}`; `{amount, rate, asof}` with `rate` the rate reference used, or null for the same currency (STD-KIND-029). Since 1.0-rc9. |
  | `calendar`, `business_day` | `{branch, calendar, asof}` and a selector; `{branch, calendar, fn, date, n, cutoff_time, cutoff_tz, asof}` and a selector | `{calendar: {weekend, holidays}, cutoff?, asof}`; `{value, asof}`; `fn` is `is_business_day`, `add_business_days`, `next_business_day`, `previous_business_day`, `cutoff` or `effective_date` (STD-KIND-030). Since 1.0-rc9. |
  | `ledger_totals`, `ledger_hierarchy`, `ledger_rollup` | `{branch, class, ledger_key, asof}`; `{branch, node, asof}`; `{branch, class, node, key_field, ledger_key, asof, detail}`; each with a selector | `{entries, totals}`; `{nodes, asof}`, each node `{node, object_id, parent, depth, lo, hi, leaf, posting, currencies}`; `{node, key_field, nodes, leaves, entries, totals, hierarchy, members?, asof}`, `members` `{node, depth, leaf, entries, own, totals}` with `detail` (STD-KIND-031). Since 1.0-rc9. |
  | `ingest` | `{branch, class, ledger_key, source, statement, lines, process}` | `{ingested, duplicates, lines}`, each line `{line, entry_id, duplicate, cseq?}` (STD-KIND-032). Since 1.0-rc9. |
  | `projections`, `balance` | `{name}`; `{branch, projection, key, asof, min_commit, scan}` and a selector | `{projections}`, each `{name, class, group_by, amounts, mode, branches}` with `branches` `{branch, state, watermark}`; `{projection, class, group_by, balances, asof, watermark, fresh, source, evaluated_at}`, each balance `{key, entries, amounts}` (STD-KIND-033). Since 1.0-rc9. |
  | `rebuild_projection`, `verify_projections` | `{name, branch}`; `{name, branch}` | `{projection, branches}`, a map of branch to `{watermark}`; `{findings}`, empty when every projection equals the sums of its entries (STD-KIND-033). Since 1.0-rc9. |
  | `subject_key`, `key_availability`, `erase_subject` | `{subject_id, rotate}`; `{subject_id, available}`; `{subject_id, reason}` | `{subject_id, key_version}`; `{subject_id, available}`; `{subject_id, erased, versions, fields}` (STD-OBJ-010, -011). Since 1.0-rc8. |
  | `stored_form`, `disclose`, `verify_disclosure` | `{branch, object_id}` and a selector; `{branch, object_id, field}`; `{commitment, salt, value}` | `{body}` as stored; `{field, value, salt, commitment}`; `true` or `false` (STD-OBJ-010). Since 1.0-rc8. |
  | `lookup_key` | `{key}` | `true`; sets the tenant lookup key (STD-OBJ-012, STD-LGS-052). Since 1.0-rc8. |
  | `relations`, `check_access` | `{branch, object_id}` and a selector; `{branch, object_id, principal, action, ctx}` and a selector | `{object_id, relations, principal}`; `{allowed, rule}` (STD-LGS-050, -051). Since 1.0-rc8. |
  | `egress_allow`, `connector_stub`, `exchanges` | `{hosts}`; `{branch, connector, operation, responses}`; `{}` | `{hosts}`; `{connector, operation, scripted}`; `{exchanges}`, each `{connector, operation, kind, process_id, request, response, attempts, outcome, idempotency_key, at}` with redactions (STD-ISA-090, STD-TXN-051). Since 1.0-rc8. |
  | `principal` | `{did, clearances, roles}` | the directory entry `{did, clearances, roles}` (STD-ISA-071). Since 1.0-rc8. |
  | `resolve_path` | `{branch, path}` and a selector | `{uri, object_id}` (STD-ADDR-003, -004). Since 1.0-rc8. |
  | `rest` | `{method, path, query, headers, body, principal}` | `{status, headers, body}` (STD-PROTO-021); `process_id` members are stripped like those of `ubtp`. Since 1.0-rc8. |
  | `resolve_view`, `index_lag` | `{branch, object_id or class, mode, ctx}` and a selector; `{branch, cseq}` | the resolved view (STD-CLS-023); `{branch, cseq}` (STD-ISA-083). Since 1.0-rc8. |
  | `read_range` | `{branch, object_id, from, to}` and a selector | `{segments, evaluated_at}`, each segment as `read` clipped to `[from, to)` (STD-TIME-014). Since 1.0-rc1. |
  | `history` | `{branch, object_id, from, to}` | `{commits, evaluated_at}`, each `{cseq, commit_id, tx_time, ops}` for the first-parent commits with `from ≤ tx_time < to` that changed the object; `ops` are `{kind, from, to}` (STD-TIME-014). Since 1.0-rc1. |
  | `tree_diff` | `{from, to}`, each a branch with a selector | `{keys}`, the state-tree keys whose entries differ (STD-VER-031). Since 1.0-rc1. |
  | `merge_preview` | `{source, target}` | `DAT-MergePreview` with its content ID in `preview` (STD-VER-057). Since 1.0-rc1. |
  | `change_set` | `{action, id, …}` | `{state, preview, approvals, merged_commit}`; `action` is `open` (`source`, `target`, `title`, `description`), `get`, `submit`, `approve` or `reject` (`approver`), `merge` (`resolutions`) or `abandon` (STD-VER-020, -021). Since 1.0-rc1. Since 1.0-rc10 `open` and `submit` take `principal` (default: the adapter's default principal), `approve` and `reject` take the members of the adapter operation `approve`, and the result carries `requirements` when the change set has them. |
  | `tag`, `delete_tag`, `tag_info` | `{name, branch, signer}` and a selector; `{name}`; `{name}` | `{name, branch, cseq, commit_id}`; `true`; `{name, branch, cseq, commit_id, signer, signature, deleted}` (STD-VER-060). Since 1.0-rc1. |
  | `release` | `{branch, version, tag, object_id, notes, change_sets}` | `{tag, tagged, cseq, versions}`: the tagged cseq and the commit of the `Release` object (STD-VER-061). Since 1.0-rc1. |
  | `revert` | `{branch}` with `time`, `commit` or `tag`; or `{process_id}`; or `{change_set}`; with `reversal_ids`, `resolutions` (since 1.0-rc6), `dry_run`, `process` | `{reverted, dependents, commits, resolutions?}`; `reversal_ids` maps each entry to revert to the identifier of its reversal; `dry_run` omits `commits` and changes nothing (STD-VER-070, -071). Since 1.0-rc1. |
  | `process_info`, `lineage` | `{process_id}`; `{process_id, direction}` | `DAT-Process` members with `commits` as `{branch, cseq}` and `children` for bulk processes; `{processes}` for `ancestors` (nearest first) or `descendants` (sorted) (STD-TXN-031). Since 1.0-rc1. |
  | `derivation` | `{branch, object_id}` or `{branch, entry_id}`, and a selector | `DAT-Derivation` of the head version or the entry, with `provenance_ref` (STD-TXN-030). Since 1.0-rc1. |
  | `impact` | `{branch, time}` | `{impacted, entries}`: the impact set of the retroactive changes of that commit, versions as `{object_id, version_hash}` (STD-TIME-031). Since 1.0-rc1. |
  | `outbox`, `ack` | `{}`; `{effect_ids}` | `{effects}` released and not acknowledged, in delivery order, each `{effect_id, type, branch, cseq, object_id, payload}`; `true` (STD-TXN-050, STD-TIME-050). Since 1.0-rc1. Since 1.0-rc8 `outbox` takes `as` and masks the payloads for that viewer (STD-LGS-052). |
  | `bulk` | `{process_id, branch, changes, max_changes, mode, staging, resume}` | `{state, children, error, merge}`; `mode` is `independent` or `all_or_nothing`; children are `{n, branch, cseq, changes}`; a failing child gives `state: failed` with its error code (STD-TXN-070). Since 1.0-rc1. |

  Conventions of the adapter operations:
  1. Absent inputs take their defaults. `time` is the `cseq` of a commit on the branch (`main` starts at `cseq` 0, empty), and `asof` is a date or an instant. Object and entry identifiers are chosen by the vector.
  2. A step MAY give its input as `input_text`, a JSON text that the adapter parses (duplicate member names are an error, `MODEL.INVALID_VALUE`); vectors carry non-canonical inputs, such as numbers with a fraction, this way. A step MAY carry a `label`. An input value `{"$ref": "<label>/<pointer>"}` is replaced by the member of that step's result at the JSON pointer (RFC 6901). An expectation `{"same_as": "<label>/<pointer>"}` requires the result to equal that value.
  3. In adapter inputs a class is referenced by its name. A trait is a declaration with `trait: true` and `applies_to`, a list of kinds. A ledger class declares `ledger: {key, amounts, double_entry, period_scope}`, since 1.0-rc9 with the optional `balance` (STD-KIND-024) and, beside it, `projections` (STD-KIND-033); `period_scope` names a class whose objects have the fields `start` and `end` (dates, half-open) and `state` (`open`, `closing`, `closed`).
  4. The business time zone of the adapter is UTC; the posting date of an append is the date of `now` (`set_now`).
  5. An expectation `{error_code, details}` also compares the `details` of the error (`DAT-Error`) with `subset` matching: `TXN.HEAD_MOVED` lists the stale objects in `details.objects`, and `VER.MERGE_CONFLICT` lists `DAT-MergeConflict` items `{object_id, kind, path}` in `details.conflicts`, ordered by object and path.
  6. Version hashes, entry hashes, roots, commit identifiers, transaction times and signatures of stateful operations are compared only through `same_as` or through the pure operations, because they depend on the implementation's clock, keys and class identifiers. Before an `exact` comparison of a stateful result, the members `version_hash`, `entry_hash`, `root`, `head` and `versions` are removed from it; since 1.0-rc1 also `commit_id`, `tx_time`, `parents`, `created_from`, `evaluated_at`, `preview`, `base`, `source_head`, `target_head`, `merged_commit`, `signature`, `provenance_ref`, `inputs_commitment` and `class_version`, and `signatures`, `proof`, `records`, `heads`, `archive`, `from_commit`, `to_commit`, `cursor`, `snapshots`, `logic_versions`, `commit_ids`, `changes_hash`, `cpu_us`, `peak_memory`, `wall_us`, `asset`, `record_id` and `json_schema`; since 1.0-rc8 also `nonce`, `ct`, `salt` and `commitment`, the random members of encrypted fields (STD-OBJ-010). Since 1.0-rc9 the results of the ledger operations (`fx_rate` … `verify_projections`) are compared with `subset` matching without `version` and `rate_version`, and a step of a vector MAY leave further such members out of its expectation.
  7. Reference values are canonical URIs `ubos://acme/<Class>/<slug>`: the adapter's tenant is `acme` (since 1.0-rc1).
  8. The adapter's physical clock reads `now`: a commit's `tx_time` is `now`, or one microsecond after the `tx_time` of the head it extends when that is not earlier (STD-TIME-001). The initial commit of a branch has no `tx_time`. The default initiator is `did:ubos:acme:01900000-0000-7000-8000-000000000002` (since 1.0-rc1).
  9. A snapshot of a branch is selected by at most one of `time` (cseq), `commit` (commit identifier), `tag` and `tx_time` (instant), or by `evaluated_at` (a map from branch to commit identifier, STD-TIME-015); none selects the head (STD-VER-090) (since 1.0-rc1).
  10. The adapter's node is `did:ubos:acme:01900000-0000-7000-8000-000000000001` with key `did:ubos:acme:01900000-0000-7000-8000-000000000001#k1` from the seed of 32 bytes `0x01`; `rotate_node_key` adds `#k2`, `#k3` … Every commit record `{vae, branch, parents, cseq, tx_time, root, signatures}`, the subset of `DAT-Commit` that the adapter keeps, is signed by the current node key (since 1.0-rc1).
  11. Logic runs as host programs, the in-process binding of STD-ISA-007: objects of class `Logic` with tier `host` whose `source` is `{functions: {name: {params, body, retryable, max_depth, serializable}}}` (`serializable` since 1.0-rc13, STD-TXN-022). A statement is one of `{let, value}`, `{do, args, as}` (an instruction; `args` is JSON whose strings are L1 expressions), `{if, then, else}`, `{each, in, body}`, `{repeat, body}`, `{try, catch, as}` (the caught error is `{code}`), `{return}` and `{fail, message}`. Since 1.0-rc12 (DEC-117, findings LV-7, LV-8, LV-11): `{call, args, as}` runs another function of the same asset, exported or not, in the same frame of `this` and with `args` as a list of L1 expressions in the order of its `params` (`MODEL.REFERENCE_INVALID` for a name the asset does not have; a function that reaches itself through `call` statements declares `max_depth`, STD-CTX-024); `{fail, message, details}` takes `details` as a map whose strings are L1 expressions, and the error carries it as its details with `message` as the member `message`; the caught error of `try` is `{code, details}`; the parameters of a port have the types the port declares and the `fields` of a `read.get` result those of the class, so a `date` parameter is a date in an expression. Besides the ABI, programs may call `sys.uuid`, `sys.random_bytes {n}` and the journaled test instruction `adapter.observe {name}` (since 1.0-rc1).
- **Grammar / Schema:** `DAT-AdapterChange`
- **Conformance vectors:** —
- **Satisfies:** FR-STD-021, FR-STD-022
- **Notes:** The operations are test interfaces; STD-CONF-002 applies (disabled in production builds). Release 0.1 defined the operations up to `export_state`; rows marked with a release were added in that release (DEC-039). BPA 1.0-rc2 (gate 1b, DEC-064) adds the operations of the Governance profile (sheets, cascade, decisions) and the message vectors of the Protocol profile over the in-process binding (STD-PROTO-020).

  BPA 1.0-rc10 (DEC-105) adds `withdraw_pending_change`, `attachments`, `rule_scope` and `rule_tests`, and extends `approve`, `delegation`, `change_set`, `simulate`, `run_saga`, `execute`, `commit_info` and `commit_record` as their rows and clauses say (`commit_info` and `commit_record` show `approvals` and `rule_tests`; `decide_table` and `check_table` follow STD-LGS-040 as changed).

  BPA 1.0-rc11 (DEC-107) adds `resume_workflow`, `dialogue` and the operations of the packages area (`buk_*`, `buks`), and extends `execute` (`dialogue`, `answers`, the result `needs_input`; a `process.trigger` with `replay`, `replay_id` and `allow_effects`, STD-TXN-052), `run_saga` (a step with `defer`, the result member `waiting`, STD-TXN-080, -081), `pending_change` (`applying_process`, `compensations`, STD-TXN-060), `start_workflow` and the other workflow operations (`failure`, the status `suspended`, STD-TXN-093) and `change_set` (the merge of a change set that stages a Buk, STD-PKG-020; `revert {change_set}` reverts all its commits, STD-PKG-031).

```yaml
DAT-AdapterChange:
  op: { type: enum, required: true, description: "create | update | end | append | reverse | adjust; since 1.0-rc1 hide | unhide (STD-VER-080)" }
  object_id: { type: text, required: false, description: "Definition or RawDocument object (create, update, end)" }
  class: { type: text, required: false, description: "class name (create, append)" }
  slug: { type: text, required: false, description: "locator slug (create; update when it changes)" }
  base: { type: text, required: false, description: "base version hash (update, end); STD-TXN-020" }
  body: { type: json, required: false, description: "own field values (create, update, append)" }
  valid: { type: map, required: false, description: "timeline operation {kind: create|supersede_from|set_period|replace_future|end, from, to} (STD-TIME-011)" }
  entry_id: { type: text, required: false, description: "entry to append, or entry to reverse or adjust" }
  new_entry_id: { type: text, required: false, description: "identifier of the correcting entry (reverse, adjust)" }
  ledger_key: { type: map, required: false, description: "ledger key values (append)" }
  valid_at: { type: text, required: false, description: "date or instant of business effect (append)" }
  posting_group: { type: text, required: false, description: "double-entry group (append)" }
  source_refs: { type: list, required: false, description: "canonical URIs of originating objects (append); since 1.0-rc1" }
  derivation: { type: map, required: false, description: "{logic, inputs, mode} for values written by logic (create, update, append; STD-TXN-030); inputs are {object, version, asof}; since 1.0-rc1" }
```

### STD-CONF-010 — Extensions
- **Clause:** Vendor extensions (instructions, value types, properties, widgets, error codes) MUST use names prefixed `x-<vendor>.`, MUST be registered in the extension registry with schema and vectors, and MUST NOT change the semantics of standard items. Standard names without the prefix are reserved.
- **Grammar / Schema:** —
- **Conformance vectors:** —
- **Satisfies:** FR-STD-043, FR-STD-071
- **Notes:** —

### STD-CONF-011 — Algorithm registry
- **Clause:** Algorithm identifiers for hashes, signatures and AEAD are registered by the standard. Version 1.0 registers `sha256`, `ed25519`, `aes-256-gcm` and `xchacha20-poly1305`. Adding an algorithm is a minor release. Implementations MUST verify content produced with every registered algorithm of their major version. AEAD content is given as key, nonce (12 bytes for `aes-256-gcm`; 24 bytes for `xchacha20-poly1305`, which applies HChaCha20 to the first 16 bytes and ChaCha20-Poly1305 of RFC 8439 to the rest), associated data and ciphertext with the 16-byte tag appended. A tag that does not verify fails with `PROOF.VERIFICATION_FAILED`; an unregistered algorithm is rejected (`MODEL.INVALID_VALUE`) (DEC-042).
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-6200…6209
- **Satisfies:** FR-PROOF-012, NR-SEC-004
- **Notes:** —

### STD-CONF-020 — Certification procedure
- **Clause:** Certification MUST follow these steps:
  1. the vendor submits the signed report, the claimed profiles, the extension list and the build identity;
  2. the steward reproduces the run on a certification environment with a build from the same source;
  3. a certificate (`DAT-Certificate`) is issued for the passing profiles, signed by the steward, listed publicly and valid for at most 24 months or until the next major version.
- **Grammar / Schema:** `DAT-Certificate`
- **Conformance vectors:** —
- **Satisfies:** FR-STD-051, FR-STD-052, FR-STD-053, SCN-407
- **Notes:** —

```yaml
DAT-Certificate:
  certificate_id: { type: text, required: true, description: "UUID" }
  implementation: { type: composite, required: true, description: "{name, vendor, version, build_hash}" }
  standard_version: { type: text, required: true, description: "BPA version" }
  profiles: { type: list, required: true, description: "certified profiles" }
  issued_at: { type: instant, required: true, description: "time" }
  expires_at: { type: instant, required: true, description: "time" }
  report: { type: text, required: true, description: "content-id of the reproduced report" }
  status: { type: enum, required: true, description: "valid | revoked | expired" }
  signature: { type: composite, required: true, description: "DAT-Signature (standards steward)" }
```

### STD-CONF-030 — Standard change process
- **Clause:** Every change to the standard MUST be proposed with rationale, clause diffs and new or changed vectors. Changes are classified as `patch` (errata, clarifications without behaviour change), `minor` (additive) or `major` (breaking). A change is published only with its vectors, and an erratum MUST reference the clause and vectors affected.
- **Grammar / Schema:** —
- **Conformance vectors:** —
- **Satisfies:** FR-STD-011, FR-STD-012, AR-033
- **Notes:** Since 1.0-rc2 (DEC-067): a released vector that asserts a limit of its release (an instruction or operation not yet available) is superseded by the release that lifts the limit. The superseded vector keeps its identifier and content, stays in the released version's manifest, and is listed with its reason in `standard/vectors/superseded.txt`, which the release in development excludes from its manifest and coverage and which runners skip. A superseded vector is never replaced under its identifier. Since 1.0-rc3 (DEC-071): the same applies to a released vector that asserts the whole instruction catalogue of its release (STD-ISA-001) when a later release adds an instruction or an error code; the generator keeps the released expectation of such a vector.

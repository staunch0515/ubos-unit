---
id: UBS-STD-13
title: BPA Standard — Logic Governance Sheets and Decisions (LGS)
status: draft
phase: PH-0
depends_on: [UBS-STD-12]
---

# BPA Standard — Logic Governance Sheets and Decisions (LGS) `[Profile: Governance]`

## 1. Sheet language

### STD-LGS-001 — Textual grammar
- **Clause:** Governance sheets MUST conform to the grammar below.
- **Grammar / Schema:**
  ```
  sheet        = *( rule-block )
  rule-block   = selector-list "{" 1*declaration "}"
  selector-list= selector *( "," selector )
  selector     = type-sel *( qualifier )
  type-sel     = class-name / "*"
  qualifier    = "[" expr "]"                         ; L1 boolean over `this`
               / ":" state-name                        ; lifecycle state
               / ":tag(" slug ")"
               / ":ctx(" ctx-cond ")"                  ; branch_kind, channel, role, principal_kind, vae, origin…
               / ":rel(" member-name ")" "[" expr "]"  ; one reference hop
  ctx-cond     = ctx-key ( "=" / "!=" ) string / ctx-key "in" "[" string *( "," string ) "]"
  ctx-key      = "branch_kind" / "channel" / "role" / "principal_kind" / "vae"
               / "origin" / "origin_port" / "origin_asset"        ; since 1.0-rc12
  declaration  = property ":" value [ "!locked" ] ";"
  property     = property-name [ "." member-name ]    ; the member names one key of a map property
  property-name= member-name *( "." member-name )     ; kernel properties are plain, Buk properties namespaced
  value        = literal / list-lit / map-lit          ; a constant, typed per property schema
  map-lit      = "{" [ member-name ":" value *( "," member-name ":" value ) ] "}"
  comment      = "//" *( %x20-10FFFF ) LF             ; comments and whitespace are not part of the sheet
  ```
- **Conformance vectors:** VER-CONF-4800…4849
- **Satisfies:** FR-RULE-012, FR-RULE-015
- **Notes:** `DATA_TRANSACTION[amount > 10000] { audit_level: "strict"; }` from EXT-RFC maps to `Transaction[amount > 10000] { audit_level: "strict"; }`. Since 1.0-rc2 (DEC-066): `expr` in a `[…]` qualifier is an L1 boolean expression over `this` (STD-EXPR-001) and is type-checked at authoring against the class of the type selector (`*` gives `Object`, so only `ctx` is usable); `literal` and `list-lit` are those of STD-EXPR-001, and a map literal is added for map and composite values, since L1 has none. A syntax error is `RULE.PARSE_ERROR` with the position. A property path with a trailing member names one key of a map-typed property (`field_visibility.ssn`); the cascade runs per property path, so different keys never conflict. The canonical form of a sheet is one block per paragraph, selectors joined by `, `, one declaration per line indented by two spaces, values printed as literals; `source` holds this form (STD-LGS-002).

### STD-LGS-002 — Sheet object
- **Clause:** A sheet MUST be an object of class `GovernanceSheet` (`DAT-Sheet`), a genesis Definition class below `ConfigAsset`. Its `source` in textual form and its `ast` in JSON form MUST round-trip losslessly: the implementation derives `ast` from `source` at commit, stores `source` in its canonical form, and rejects an `ast` given with the source that differs from the derived one (`MODEL.INVALID_VALUE`). A sheet whose source does not parse (`RULE.PARSE_ERROR`), declares an unknown property (`RULE.UNKNOWN_PROPERTY`) or fails the checks of STD-LGS-020 and STD-LGS-022 MUST be rejected at commit.
- **Grammar / Schema:** `DAT-Sheet`
- **Conformance vectors:** VER-CONF-4850…4864
- **Satisfies:** FR-RULE-011, FR-RULE-061, FR-RULE-063
- **Notes:** Since 1.0-rc2 (DEC-066). The AST is `{blocks: [{selectors: [{type, qualifiers?: [{kind: attr | state | tag | ctx | rel, …}]}], declarations: [{property, value, locked?}]}]}`; qualifiers carry `expr` (text), `state`, `tag`, `key`, `op` and `value`, or `member` and `expr`; expressions stay text. `scope` is `{vaes?, branch_kinds?, classes?}`, each a list, an absent list meaning any (STD-LGS-020). As a `ConfigAsset` class, sheets on protected branches are written through change sets (STD-VER-012).

```yaml
DAT-Sheet:
  name: { type: text, required: true, description: "namespaced name" }
  layer: { type: enum, required: true, description: "platform | industry | vendor | tenant | vae | unit | object" }
  priority: { type: integer, required: false, description: "default 0; higher wins among equals" }
  scope: { type: composite, required: false, description: "{vaes, branch_kinds, classes}" }
  source: { type: text, required: true, description: "textual sheet" }
  ast: { type: json, required: true, description: "parsed form" }
  cascading: { type: boolean, required: false, description: "applies in child VAEs at this layer (FR-TEN-042)" }
  tests: { type: list, required: false, description: "rule test URIs" }
  description: { type: text, required: true, description: "documentation" }
```

## 2. Properties

### STD-LGS-010 — Property registry
- **Clause:** Every declared property MUST be registered (`DAT-PropertyDecl`) with:
  - a value schema and an enforcement point;
  - a combination rule, used when a property is declared by several winning blocks of different selectors at the same rank, or explicitly marked combinable;
  - the owner.

  Declarations of unknown properties MUST be rejected (`RULE.UNKNOWN_PROPERTY`). The registry at a coordinate is the kernel properties (STD-LGS-011) plus the live objects of the genesis class `PropertyDecl` (`DAT-PropertyDecl`, below `ConfigAsset`), which register Buk properties; a Buk property name MUST be namespaced and MUST NOT shadow a kernel property. A declared value MUST validate against the property's schema (`MODEL.INVALID_VALUE`, `MODEL.CONSTRAINT_VIOLATED`).
- **Grammar / Schema:** `DAT-PropertyDecl`
- **Conformance vectors:** VER-CONF-4865…4879
- **Satisfies:** FR-RULE-013, FR-RULE-014
- **Notes:** Since 1.0-rc2 (DEC-066): `schema` is a field declaration `{type, constraints}` (STD-FND-020); a property of type `map` takes keyed declarations (STD-LGS-001). A combination rule other than `override` combines every matching candidate (STD-LGS-022).

```yaml
DAT-PropertyDecl:
  name: { type: text, required: true, description: "property path" }
  schema: { type: json, required: true, description: "field declaration {type, constraints} of the value" }
  enforcement: { type: enum, required: true, description: "commit | action | read | view | retention | notify" }
  combine: { type: enum, required: true, description: "override | max | min | union | all_true | any_true" }
  owner: { type: text, required: true, description: "kernel or Buk namespace" }
  handler: { type: reference, required: false, description: "L1/L2 handler for Buk properties" }
  description: { type: text, required: true, description: "documentation" }
```

### STD-LGS-011 — Kernel properties (ABI 1.0)
- **Clause:** Implementations MUST provide these properties with the stated semantics:

  | Property | Schema | Enforcement | Combine | Semantics |
  |---|---|---|---|---|
  | `audit_level` | enum `basic`, `standard`, `strict` | commit | override | `strict`: read logging on, commit message required, reason code required |
  | `require_signature` | boolean | action | override | command ports require a signature step (`require: signature`) |
  | `approvals` | integer or composite `{count, roles, order}` | action | max (by `count`) | approval requirement (STD-TXN-060) |
  | `maker_checker` | boolean | action | override | the initiator cannot approve |
  | `read_only` | boolean | commit | override | changes to matched objects are rejected |
  | `field_required` | list of fields | commit | union | additional required fields |
  | `field_default` | map | commit | override per key | defaults applied on create |
  | `field_visibility` | map field → `visible`, `hidden`, `read_only` | view | override per key | view payload flags |
  | `mask` | map field → `hide`, `partial`, `hash` | read | override per key | masking (FR-IAM-061) |
  | `retention` | composite `{min, max, trigger}` | retention | override | FR-AUD-071 |
  | `classification` | map field → level (raise only) | commit | max per key (raise only) | FR-MODEL-047 |
  | `notify` | list of notification rules | notify | union | FR-NTF-011 |
  | `write_policy` | `direct` or `change_set` (raise only) | commit | max (`direct` < `change_set`, raise only) | FR-VER-024 |
  | `rate_limit` | composite `{per, count}` | action | override | per principal and port |
  | `validations` | list of `{name, rule, severity, message}` | commit | union | validations of the matched objects (STD-LGS-030); since 1.0-rc2 |
  | `invariants` | list of `{name, scope, rule, severity, message}` | commit | union | invariants over the objects of the scope classes (STD-LGS-030); since 1.0-rc2 |
  | `decisions` | list of `{name, when, outcome, steps, message}` | action | union | decisions before a command port (STD-LGS-031); since 1.0-rc2 |
  | `access` | list of `{action, allow_if}` | action | union | relation-based access rules (STD-LGS-051); since 1.0-rc8 |
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-4880…4939
- **Satisfies:** FR-RULE-013, SCN-009, SCN-012
- **Notes:** Since 1.0-rc2 (DEC-066): `approvals` accepts an integer as the shorthand of `{count}`; `retention` members are ISO 8601 durations and a trigger name; `notify` items are JSON rules. The vectors of this clause cover the value schemas and the combination rules; the enforcement of each property is verified where its enforcement point is implemented: the `commit` properties and the `action` properties `approvals`, `require_signature` and `maker_checker` with STD-LGS-030 and STD-LGS-031 (PH-1 step 10c, DEC-067), `rate_limit` with the Server of step 14 (it counts calls per principal and port), `read` and `view` properties with the queries and views of step 13, `retention` and `notify` in PH-2. Commit enforcement (DEC-067): `read_only` rejects an update or end of a matched object and `field_required` a matched object without the field, both with `RULE.DECLARATION_UNSATISFIED` naming the property; `field_default` fills the absent fields of a created object before validation; `audit_level: strict` requires the commit's process to carry `message` and `reason` (STD-TXN-001); `write_policy: change_set` requires a change set on a protected branch like the class policy (`VER.CHANGE_SET_REQUIRED`); `classification` raises the effective classification of the field. The objects of `ConfigAsset` and `LogicAsset` classes (sheets, extensions, logic) are not subject to the declarations they carry: write policy and change sets govern them.

## 3. Cascade

### STD-LGS-020 — Matching
- **Clause:** A block matches object o in context c if any selector in its list matches:
  - the type selector matches o's linearization (STD-CLS-022);
  - every qualifier evaluates to `true` on o (and on the referenced object for `:rel`);
  - the sheet's scope includes c;
  - the sheet is effective at `(asof, time)` (FR-RULE-061).
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-4940…4969, VER-CONF-6895…6898
- **Satisfies:** FR-RULE-012
- **Notes:** Since 1.0-rc2 (DEC-066). The context is `{vae, branch_kind, channel, role, principal_kind}`; an absent key matches no `=` or `in` condition; `branch_kind` defaults to the kind of the branch evaluated. A sheet's `scope` lists are each optional and mean any when absent; `classes` applies when it intersects the object's linearization. A sheet is effective at a coordinate when the sheet object is live there, as a read of it would be (STD-TIME-013): its valid time covers `asof` and it exists at `time`. `:state` matches the object's `state` member (a field named `state`, or the lifecycle state once the class has a lifecycle); `:tag(x)` matches when the object's `tags` member (a list of texts) contains `x`; `:rel(m)[e]` resolves the reference member `m` at the same coordinate and evaluates `e` on the referenced object, any of them for a list, and does not match an empty or dangling reference. A qualifier whose evaluation fails (a null member, a type error at run time) does not match. At authoring, a qualifier is type-checked against the class of its type selector (`LOGIC.TYPE_ERROR`), `:rel` needs a reference member (`MODEL.INVALID_VALUE`), and an attribute or relation qualifier on a `RawDocument` class is `RULE.UNTYPED_ACCESS`. Since 1.0-rc12 (DEC-117, finding LV-12; DM-7): **the origin of a write.** When the commit properties of an object are evaluated (STD-LGS-011), the context carries three more keys that say where the write of that object comes from:
  - `origin`: `port` when the change was staged by logic that runs as the implementation of a port, `logic` when it was staged by logic run otherwise (`run.logic`, a function executed directly), `commit` for a change given in a commit without logic;
  - `origin_port`: `Class.port`, the class that declares the implementation and the port, for the innermost port whose logic staged the change (absent otherwise); a function called within the asset (STD-CTX-024) has the port of its caller;
  - `origin_asset`: the name of the logic asset whose function staged the change (absent for `commit`).

  The origin is that of the last change of the object in the unit of work, and it is kept with a pending change and used when the change is applied. A block such as `Leave:ctx(origin != "port") { read_only: true; }` lets the objects of a class be changed through its ports only, whatever the grants of the caller. The keys are evaluated at the commit; for an action, read or view property they are absent.

  Since 1.0-rc10 (DEC-105, findings M-1 and T-11 of PH-2 step 5): a sheet that an attachment object names applies only where, besides its own scope and validity, an attachment in force includes the context (STD-LGS-046); a declaration MAY be computed by a decision table (STD-LGS-045).

  Since 1.0-rc13 (DEC-126; DEC-119 item 4, step 3 of PH-3):
  - The keys `origin`, `origin_port` and `origin_asset` of the context of a write are also members of the context an access policy reads when it decides the write, and when it decides a read or filters the rows of a query that logic makes (STD-ISA-005). The cascade and the policies see the same origin.

### STD-LGS-021 — Specificity
- **Clause:** The specificity of a selector MUST be the tuple `(d, a, s, x)`, compared lexicographically:
  - `d` = depth of the type-selector class (0 for `*`);
  - `a` = number of attribute (`[…]`) and `:rel` qualifiers;
  - `s` = number of state and tag qualifiers;
  - `x` = number of `:ctx` qualifiers.

  The specificity of a block for an object MUST be that of its most specific matching selector.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-4970…4984
- **Satisfies:** FR-RULE-021, FR-MODEL-035
- **Notes:** Since 1.0-rc2 (DEC-066): `d` is the depth of STD-CLS-022 (`Object` 0, one more per parent step, a trait 1, `*` 0); the adapter operation `specificity` returns the tuple of one selector.

### STD-LGS-022 — Cascade order and ambiguity
- **Clause:** For each property, the winning declaration MUST be the one with the highest rank, where rank compares in order:
  1. locked flag (a locked declaration from a lower layer beats any unlocked declaration from a higher layer);
  2. layer (`platform` < `industry` < `vendor` < `tenant` < `vae` < `unit` < `object`);
  3. specificity;
  4. sheet priority;
  5. position (later block wins, then later declaration).

  Two candidates of equal rank from different sheets with different values MUST be rejected at authoring (`RULE.AMBIGUOUS_CASCADE`), unless the property's `combine` rule is not `override`, in which case the values of every matching candidate are combined. A higher-layer declaration that tries to override a locked one MUST be rejected at authoring (`RULE.LOCKED_OVERRIDE`).
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-4985…5024
- **Satisfies:** FR-RULE-021, FR-RULE-023, FR-TEN-042
- **Notes:** Authoring-time ambiguity detection covers selectors that can match the same object. Implementations use a conservative overlap analysis. Since 1.0-rc2 (DEC-066): among locked declarations the lowest layer wins and among unlocked declarations the highest layer wins; position compares within one sheet only (a later block, then a later declaration). Equal-rank candidates from different sheets with the same value are not ambiguous. The checks run when a sheet or property declaration is committed, over the live sheets of the branch: two selectors may overlap unless their type selectors are disjoint (two non-trait classes, neither in the other's linearization, with no concrete class carrying both), or their `:state` qualifiers name different states, or a `:ctx` condition on the same key with `=` or `in` admits no common value; attribute, tag and relation qualifiers are assumed to overlap. The commit that creates an overlap of a locked declaration with a declaration of the same property path in a higher layer fails with `RULE.LOCKED_OVERRIDE`, whichever sheet it writes; an ambiguity met at evaluation that the analysis did not detect is `RULE.AMBIGUOUS_CASCADE` at evaluation. Since 1.0-rc7 (DEC-084): the checks also run on the sheets and property declarations a merge or a revert changes in the target, over the live sheets of the merged state, and fail the merge or revert with the same errors; `merge_preview` reports them among its validation results (STD-VER-055, -057).

  Since 1.0-rc10 (DEC-105, findings M-11 and T-11 of PH-2 step 5): the checks leave out a pair of sheets that their attachments keep apart (STD-LGS-046), and compare a computed declaration by its text (STD-LGS-045).

### STD-LGS-023 — Explanation object
- **Clause:** For any object and property, the implementation MUST produce `DAT-CascadeExplanation`: the matching candidates in rank order, each with `won` and a `reason` among `won`, `combined`, `same_value`, `locked_elsewhere`, `lower_layer`, `less_specific`, `lower_priority` and `earlier_position`.
- **Grammar / Schema:** `DAT-CascadeExplanation`
- **Conformance vectors:** VER-CONF-5025…5034
- **Satisfies:** FR-RULE-022
- **Notes:** Since 1.0-rc2 (DEC-066): `object` is the canonical URI and `version_hash` the version explained; `sheet` is the sheet's URI and `sheet_version` its version hash; `effective` is `null` without candidates. The adapter operations are `cascade` (every effective property path with the sheet versions bound) and `explain_cascade` (STD-CONF-005).

```yaml
DAT-CascadeExplanation:
  object: { type: text, required: true, description: "canonical URI of the object" }
  version_hash: { type: text, required: true, description: "version explained" }
  property: { type: text, required: true, description: "property path" }
  effective: { type: json, required: true, description: "effective value" }
  candidates: { type: list, required: true, description: "{sheet, sheet_version, block, selector, layer, specificity, priority, locked, value, won: boolean, reason}" }
```

## 4. Validations and decisions

### STD-LGS-030 — Validations and invariants
- **Clause:** Validations (object-scoped) and invariants (query-scoped with declared scope classes) MUST be evaluated at commit for the objects changed. Invariants MUST be evaluated for every object in their declared scope affected by the commit. Each evaluation yields `ok`, or a violation with severity and explanation. All error-severity violations up to the maximum MUST be reported together (`RULE.VALIDATION_FAILED` with `violations`); warning and info violations are returned with the commit result as `warnings`. Validations are declared by the `validations` property of sheets (STD-LGS-011) and by the `validations` member of class declarations and extensions; invariants by the `invariants` property. A rule is an L1 boolean over `this` and `old`; a rule that cannot be evaluated counts as violated.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-5035…5064, VER-CONF-6615…6624
- **Satisfies:** FR-RULE-031 … FR-RULE-034, FR-LEDG-034
- **Notes:** Since 1.0-rc2 (DEC-067). The validations of an object are those of its effective class (declarations and extensions along the linearization) plus the effective `validations` of its cascade in the commit's context (STD-LGS-020: `branch_kind`, `channel`, `principal_kind`, `role` of the process); `old` is the base version of the object, with every member null on a create. An invariant is evaluated for each object written by the commit whose linearization meets its `scope`, with `this` bound to that object; invariants over ledger balances (FR-LEDG-034) need the balance functions of the synchronous projections and follow with the kernel of PH-1 step 11. The maximum of reported violations is `set_limits.max_violations` (default 100). A violation item is `{code, object_id, name, severity, message}` with `code` `RULE.VALIDATION_FAILED` or `RULE.INVARIANT_VIOLATED`. The preview of FR-RULE-035 is the adapter operation `validate` and the instruction `run.validate` (STD-ISA-054): the same evaluation without a commit. Since 1.0-rc7 (DEC-084): the `sheets` of the commit's rule binding list the versions of the sheets that apply to the objects the commit enforcement evaluated (the sheet versions `cascade` binds), in object-identifier order of the sheets (STD-TIME-040). Since 1.0-rc12 (DEC-117, finding LN-7): a validation or an invariant whose rule evaluates to `null` is not violated (STD-EXPR-003: an optional field that is absent does not fail a comparison on it); the rule "cannot be evaluated" of the clause covers a rule that fails with an error (a type error, an unknown name, a limit). Earlier releases of the reference model counted `null` as a violation, against STD-EXPR-003; no released vector depended on it.

  Since 1.0-rc13 (DEC-126; DEC-124 item 2, finding O-6 of PH-3 step 5):
  - **The fields of a violation.** A violation is about the fields its rule reads: the fields of `this` the expression of the validation names. A client that shows a refused change at the fields of a form uses them; an implementation that previews a validation SHOULD list them with each violation as `fields`. A violation that states its fields itself (`field` or `fields` in its details, STD-ERR-001) is about those.

### STD-LGS-031 — Decision evaluation and combination
- **Clause:** Before a command port executes, the implementation MUST evaluate all applicable decisions (action-enforcement properties and decision objects). Each yields `allow`, `deny(explanations)` or `require(steps)`. Decisions combine as follows:
  - any `deny` gives `deny`;
  - otherwise the union of the steps gives `require`;
  - otherwise `allow`.

  Decisions apply identically to all principal kinds, and MAY condition on `principal_kind`. Decisions are declared by the `decisions` property of sheets (STD-LGS-011): each item has an optional `when` (an L1 boolean over `this`, `params` and `ctx`), an `outcome` and, for `require`, its `steps`; the action properties `approvals`, `require_signature` and `maker_checker` require the steps `approval`, `signature` and `second_person`. A `deny` outcome fails the port call with `RULE.DECISION_DENIED` and a `require` outcome with `RULE.DECISION_REQUIRES`, both carrying the `DAT-DecisionResult`; query ports are not subject to decisions.
- **Grammar / Schema:** `DAT-DecisionResult`
- **Conformance vectors:** VER-CONF-5065…5089
- **Satisfies:** FR-RULE-051, FR-RULE-052, FR-RULE-053
- **Notes:** Since 1.0-rc2 (DEC-067). The context of a decision is `{principal_kind, channel, vae, branch_kind, role?}` (`role` is an optional member of the execution context since 1.0-rc2, STD-CTX-001); `explanations` lists the decisions that fired as `{name, outcome, message, steps}`, with `value` for an action property; `steps` is present for `require` in the order collected. The adapter operation `decide` evaluates the decisions of a port call without running it; `execute` evaluates them before a command port and before `run.port` (DSN-DVM-720). The deferred commit that a `require` outcome leads to, and the approval objects, belong to PH-2 (DSN-DVM-740); decision tables (STD-LGS-040) too. Since 1.0-rc12 (DEC-117, finding LV-5): the context of a decision and of a port guard also carries `principal`, the principal of the process.

```yaml
DAT-DecisionResult:
  outcome: { type: enum, required: true, description: "allow | deny | require" }
  steps: { type: list, required: false, description: "approval | signature | reason | step_up | second_person" }
  explanations: { type: list, required: true, description: "explanation objects" }
  bindings: { type: list, required: true, description: "content-ids of sheets and decision objects evaluated" }
```

### STD-LGS-040 — Decision tables
- **Clause:** Decision tables MUST declare typed inputs, outputs, rows (L1 conditions per input column, or `-` for any) and a hit policy (`unique`, `first`, `priority`, `collect` with an aggregator). Authoring MUST report gaps and hit-policy overlaps for enumerable and range inputs (FR-RULE-042).
- **Grammar / Schema:** `DAT-DecisionTable`, `DAT-TableWarning`
- **Conformance vectors:** VER-CONF-5090…5129
- **Satisfies:** FR-RULE-041, FR-RULE-042
- **Notes:** Since 1.0-rc8 (DEC-091):
  - **Storage.** A decision table is an object of the genesis Definition class `DecisionTable` below `ConfigAsset`; it is evaluated in its version valid at `asof`.
  - **Conditions.** A condition cell is an L1 boolean over `params`, the inputs, which are validated against their declared types (`MODEL.INVALID_VALUE`). A missing cell or `-` matches any value. Every row gives every output.
  - **Hit policies.**
    - `unique`: exactly one row matches; none fails with `RULE.NO_MATCH`, several with `RULE.MULTIPLE_MATCH`.
    - `first`: the first matching row in row order.
    - `priority`: the matching row with the highest `priority`; the first of equal priorities.
    - `collect`: the outputs of every matching row, in row order. The aggregator `sum`, `min` or `max` reduces each numeric output, and `count` gives `{count}`. An aggregator with another policy is `MODEL.INVALID_VALUE`.
  - **Result.** `{outputs, rows}`, where `rows` lists the indexes of the rows that decided.
  - **Authoring check.** It evaluates the rows on the representative values of each input:
    - for `boolean` and `enum` inputs, the domain;
    - for `integer`, `decimal` and `date` inputs, every literal the conditions compare the input with, the values one unit (1, 0.01 or one day) below and above it, and the midpoints between them.

    It reports, for at most 10,000 combinations:
    - `gaps`: combinations no row matches (not for `collect`);
    - `overlaps`: combinations several rows match for `unique`, or several rows of the top priority match for `priority`.

    Other inputs, or more combinations, are reported as `unchecked`.

  Since 1.0-rc10 (DEC-105, findings T-1, T-2, T-5, T-6, T-7, T-8, T-9, T-13 of PH-2 step 5):
  - **Declaration check at the commit (T-1).** A commit that writes a decision table MUST check its declaration and fail otherwise: the members of `DAT-DecisionTable` (`MODEL.DECLARATION_INCOMPLETE`, `MODEL.INVALID_VALUE`), and every condition cell, which is an L1 boolean over the inputs (`LOGIC.TYPE_ERROR` for a cell that does not parse, names something other than an input or is not a boolean). A malformed table is therefore never evaluated.
  - **Warnings (T-2).** The same commit runs the authoring check and returns its findings as warnings of the commit (`DAT-TableWarning`): one with the code `RULE.NO_MATCH` and `details.gaps` when there are gaps, and one with `RULE.MULTIPLE_MATCH` and `details.overlaps` (`{point, rows}` items) when there are overlaps. Warnings do not fail the commit.
  - **A failing check (T-13).** When the authoring check itself fails on a representative value (a division by zero in a cell, say), the commit succeeds with one warning that carries the code and details of the failure, and the table stays unchecked.
  - **Dates (T-5, T-6).** A date literal is `date(y, m, d)` with integer literals. The representative points of a `date` input are every date literal the conditions compare the input with, the day before it and the day after it; there are no midpoints for dates, and without a literal the one point is `2000-01-01`. For `integer` and `decimal` inputs the midpoints stay as stated above.
  - **Deferred commits (T-7).** The table versions a process evaluated stay with its pending change and are listed in the rule binding of the applying commit (STD-TXN-060, STD-TIME-040).
  - **Classes (T-8).** An object of a class below `DecisionTable` is a decision table.
  - **Naming (T-9).** A table is named by its object identifier or by its canonical URI; a URI of another tenant names no table (`IAM.NOT_FOUND`).

```yaml
DAT-DecisionTable:
  name: { type: text, required: true, description: "table name" }
  inputs: { type: list, required: true, description: "{name, type, constraints} items" }
  outputs: { type: list, required: true, description: "{name, type, constraints} items" }
  rows: { type: list, required: true, description: "{when: {input: L1 condition | -}, then: {output: value}, priority?} items" }
  hit_policy: { type: enum, required: true, description: "unique | first | priority | collect" }
  aggregator: { type: enum, required: false, description: "sum | min | max | count (collect only)" }
  description: { type: text, required: true, description: "description" }
DAT-TableWarning:
  code: { type: text, required: true, description: "RULE.NO_MATCH (gaps), RULE.MULTIPLE_MATCH (overlaps), or the code of a failed authoring check" }
  object_id: { type: uuid, required: true, description: "the decision table" }
  name: { type: text, required: true, description: "its name" }
  severity: { type: enum, required: true, description: "warning" }
  message: { type: text, required: true, description: "what was found" }
  details: { type: json, required: false, description: "{gaps} | {overlaps: [{point, rows}]} | the details of the failure" }
```

### STD-LGS-045 — Decision tables in sheets and guards
- **Clause:** The L1 function `decide(table, v1, …, vn)` MUST evaluate the decision table named by the canonical URI `table`, in its version valid at the date of the evaluation, on the inputs `v1…vn` taken in the order the table declares them, and return its outputs as under STD-LGS-040: a map with one member per output, or a list of such maps for `collect` without an aggregator. A number of values other than the number of declared inputs MUST fail with `MODEL.INVALID_VALUE`, and the failures of the table (`RULE.NO_MATCH`, `RULE.MULTIPLE_MATCH`, `IAM.NOT_FOUND`, `QRY.NOT_FOUND_AT_TIME`) are the failures of the expression. The function MUST be available:
  - in the guards of ports and of lifecycle transitions (STD-ISA-050, STD-CLS-004);
  - as the value of a declaration of a governance sheet, written `property: decide(…);` or `property: decide(…).member;`, an expression over `this`, the object the cascade is computed for.

  An expression evaluated without the state of an object MUST fail with `LOGIC.NOT_AVAILABLE`. A computed declaration takes part in the cascade (STD-LGS-021, -022) like a constant one; its value MUST be evaluated when the cascade of an object is computed and MUST then validate against the schema of the property (STD-LGS-010). Every table version consulted for a process MUST be listed in the `tables` of the rule binding of its commit (STD-TIME-040).
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-5385…5399
- **Satisfies:** FR-RULE-041, FR-RULE-043, FR-FLOW-041
- **Notes:** Since 1.0-rc10 (DEC-104 item 2, DEC-105, finding T-11 of PH-2 step 5), so that thresholds — approval counts by amount, say — are declared as tables and not coded in logic.
  - **Sheets.** A computed declaration is checked when its sheet is committed: the expression parses and type-checks against the class of each selector of its block (`LOGIC.TYPE_ERROR`); the table need not exist yet. The static checks of STD-LGS-022 compare a computed declaration by its text, so two blocks of equal rank that may overlap and are not the same text are ambiguous. The canonical text of a sheet (STD-LGS-002) holds the expression with single spaces. A whole-map property takes the output map as its value; `approvals` takes the map or, with `.member`, a count.
  - **Failures.** The evaluation of a computed declaration fails the operation that needs the cascade: a commit, a decision or a `cascade` request. A guard that fails to evaluate with `LOGIC.TYPE_ERROR` or `LOGIC.NULL_ACCESS` is a failed guard as before; the failures of a table are not caught.
  - **Result type.** The static type of `decide(…)` is `any`; the members take the declared types of the outputs.
  - **Cost.** `decide` is charged like a reference read plus one unit per row.
  - **Not available.** Qualifiers of selectors, validations, derived fields and the cells of decision tables do not consult tables in BPA 1.0.

  Since 1.0-rc11 (DEC-107, finding AL-4 of PH-2 step 6): in a computed declaration the first argument of `decide` is a text literal, the canonical URI of the table, because the authoring checks of a sheet (STD-LGS-002) and the tables listed in a rule binding are established from the text of the declaration. An author MUST write it so; an implementation MAY refuse a sheet whose `decide` names its table by another expression (`MODEL.INVALID_VALUE`), and where it accepts one, the checks do not cover that table. In guards the table may be any expression that gives the URI.

### STD-LGS-041 — Approval requirements
- **Clause:** The steps of a `require` outcome (STD-LGS-031) MUST become the requirements of the pending change (STD-TXN-060). The kernel property `approvals` specifies the approval step:
  - `count`, the number of approvals;
  - `roles` or `principals`, the eligible approvers;
  - `order`: `any`, or `sequence`, in which the named principals approve in their listed order;
  - `incompatible` duties (STD-LGS-042);
  - `expires_in`, a duration after which the pending change expires.

  An `approval` step of a decision without the property requires one approval. Eligibility:
  - an approver who is neither a named principal nor holds an eligible role is denied (`IAM.DENIED`, details `{approval: not_eligible}`);
  - an approver out of sequence is denied (details `{approval: out_of_sequence}`).

  The change is applied when every step is met:
  - `approval` by `count` approvals;
  - `second_person` by one approval;
  - `signature` by one approval that carries a signature.

  With `on_behalf_of`, the principal acted for MUST be eligible, and the approver MUST hold a valid delegation from it; the approval counts once, for the principal acted for. An approval counts for every `approval` requirement for which its principal is eligible, and the change is applied when every requirement has its `count`.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-5130…5149, VER-CONF-6899…6906, VER-CONF-6975…6979
- **Satisfies:** FR-FLOW-041, DSN-DVM-740
- **Notes:** Each requirement is `{step, object_id, port}` with `count`, `order`, `roles`, `principals`, `incompatible` and `expires_in` for `approval`. Since 1.0-rc8 (DEC-091). Since 1.0-rc12 (DEC-117, finding LV-5):
  - **Approvers from the object.** The property `approvals` takes `approvers`, an L1 expression over `this` — the object of the port call as the decision reads it, before the port runs — whose value is a principal or a list of principals. When the change is requested the expression is evaluated and its principals are added to `principals` of the requirement, where they stay fixed: a later change of the object does not change who approves (it invalidates the pending change as every change of the subject does, STD-TXN-060). A value that is null, empty or not a principal refuses the request with `RULE.DECISION_REQUIRES`, details `{approval: no_approver}`. A line-manager rule is `approvals: {count: 1, approvers: "this.manager"}`.
  - **Reassignment.** A principal named in `principals` of a requirement who has not decided may pass its place to another principal (adapter operation `reassign_pending_change`). The new principal takes the place in the list (and so in a `sequence`), MUST NOT be a maker of the change (`IAM.DENIED`, `sod: maker_checker`) and MUST NOT have decided (`one_decision_per_principal`); a caller who is not named, or has decided, is denied (`approval: not_eligible`). The pending change records `reassignments` as `{from, to, at, requirements, comment}` and emits `PendingChangeReassigned`. Approvals already given stay, and a pending change that has ended is not reassigned (`FLOW.TRANSITION_NOT_ALLOWED`). A requirement by `roles` alone has no place to pass on; delegation (above) serves there.
  - **The principal in guards.** The context a guard and a decision read (STD-ISA-050, STD-LGS-031) carries `ctx.principal`, the principal of the process, so a guard can compare it with a field of the object (`ctx.principal == this.manager`).
  - `approvers` is evaluated for the pending changes of port calls. The requirements of a change set (STD-VER-021) do not use it.

  Since 1.0-rc9 (DEC-101, findings A-4, A-6, A-7):
  - **Delegation.** The principal an approval counts for is the one named in `on_behalf_of`, else the approver.
    - Eligibility by `principals` and by `roles` is that of this principal; for a principal acted for, the roles are those of the directory.
    - An approver without a delegation from the principal acted for is denied (`IAM.DENIED`, details `{approval: no_delegation}`); a delegation that ended fails with `IAM.DELEGATION_EXPIRED`.
    - In a `sequence`, the principal acted for takes its place in the order.
  - **Several requirements.** A pending change has one requirement per step and object whose decision required it.
    - An approval records the positions of the requirements it counts for (`counts_for`, from 0).
    - A principal eligible for none of the `approval` requirements is denied (`not_eligible`); one out of sequence in a requirement it is eligible for is denied (`out_of_sequence`).
  - **Expiry.** Without `expires_in` the default expiry of STD-TXN-060 applies.

  Since 1.0-rc10 (DEC-104, DEC-105; findings C-11 of PH-2 step 4, G-4 and G-10 of step 5):
  - **Delegations at the commit** (C-11). The delegation of an approval given on behalf MUST hold when the approval is given and again when the change is applied: a delegation that ended or was revoked in between invalidates the pending change with `IAM.DELEGATION_EXPIRED` (STD-TXN-060), and returns a change set to `submitted` with its approvals void (STD-VER-021). The adapter operation `delegation` takes `revoke: true`, which ends the delegation of the pair at once (`IAM.NOT_FOUND` when there is none).
  - **Change sets** (G-4). The requirements of a change set are those the sheets of its target declare for the change set object (STD-VER-021), fixed when it is submitted. `count`, `roles`, `principals`, `order`, `incompatible` and `expires_in` apply to its approvals as to those of a pending change: an approval older than `expires_in` voids the approvals, and requirements that differ from the fixed ones when the change set is next read or acted on do the same.
  - **Universal blocks** (G-10). `ChangeSet` is a class like every other, so a block that selects every class (`* { approvals: … }`) also declares requirements for change sets. There is no exception: a VAE that wants other requirements for change sets declares them for `ChangeSet`.

  Since 1.0-rc13 (DEC-126; DEC-121 item 2, DEC-125 items 1d and 3):
  - **Reassignment over the protocol.** The reassignment is the request kind `reassign` of UBTP (STD-PROTO-014), with the permission `change.approve`. A pending change that has ended refuses it with its state (STD-TXN-060).
  - **The role of a principal acted for.** The roles of a principal acted for are those of the directory. A host that authenticates the principals MUST write the role it knows of a principal into the directory (adapter operation `principal`) before a decision on behalf of that principal is evaluated; a principal has one role there (STD-ISA-005). The role of the approver itself is that of its request.

### STD-LGS-042 — Separation of duties
- **Clause:** An approval MUST be denied (`IAM.DENIED` with `details.sod`) when one of these holds for the approver or the principal named in `on_behalf_of`:
  - it initiated the pending change (`maker_checker`);
  - it already decided on the pending change (`one_decision_per_principal`);
  - it initiated a committed call of a port the requirement lists as `incompatible` on the same object (`incompatible_duty`, with the `duty`).

  These checks apply to every approval of the chain, and through delegations. The `incompatible_duty` check uses the `incompatible` duties of all requirements of the pending change, each on the object of its requirement. It MUST hold when the approval is given and again when the change is applied (STD-TXN-060).
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-5150…5164
- **Satisfies:** FR-FLOW-043
- **Notes:** The incompatible-duty matrix is declared per action through `approvals.incompatible`; organisation-wide matrices are sheets that set it on the classes concerned. Since 1.0-rc8 (DEC-091). Since 1.0-rc9 (DEC-101, findings A-5, A-7): separation of duties is evaluated at each decision and at the commit; a principal who approved, or was acted for, and then makes a committed call of an incompatible port on the object invalidates the pending change when its application is attempted. The `maker_checker` and `one_decision_per_principal` checks cannot change after the decision.

  Since 1.0-rc10 (DEC-105, finding G-4 of PH-2 step 5): for a change set the makers take the place of the requester in `maker_checker` — the principal who opened it, the one who submitted it and the authors of the commits of the source that the target does not have (STD-VER-021) — and `incompatible_duty` is evaluated on the objects its preview changes, when an approval is given and again at the merge.

### STD-LGS-043 — Approval evidence
- **Clause:** Every approval or rejection MUST be recorded as a `DAT-Approval` item with:
  - the approver, `on_behalf_of` when delegated, and the decision;
  - the preview it decided on, the time and the authentication level;
  - the comment and the signature when given.

  An approval request MUST name the preview it decides on; when that is not the current preview of the pending change, the request MUST be denied (`IAM.DENIED`, details `{approval: preview_mismatch}`) and nothing is recorded.

  Change-set approvals (STD-VER-021) and pending-change approvals MUST use the same item. A pending change's approvals become void when it is invalidated (STD-TXN-060), and the voided items stay visible. The commit that applies a pending change, and the merge commit of a change set that had requirements, MUST carry the approval evidence in the commit record that its identifier covers: what was approved, its preview, the approvers and their decisions.
- **Grammar / Schema:** `DAT-Approval`
- **Conformance vectors:** VER-CONF-5165…5179
- **Satisfies:** FR-FLOW-044, FR-FLOW-045, FR-FLOW-046, DSN-DVM-742
- **Notes:** The default authentication level of the adapter is `basic`. A pending-change approval also records its `step`. Change-set approvals record `auth_level` and `comment` when given. Since 1.0-rc8 (DEC-091). Since 1.0-rc9 (DEC-101, findings A-3, A-7): the adapter operation `approve` takes `preview`; a vector that gives none decides on the current preview, which the adapter reads first. A pending-change approval of step `approval` also records `counts_for` (STD-LGS-041). The approvals of an invalidated pending change are listed as `voided` and count neither for it nor for its re-run.

  Since 1.0-rc10 (DEC-102, DEC-105; findings C-2, C-3, C-7 of PH-2 step 4, G-2 of step 5):
  - **Evidence** (C-2, C-7). The member `approvals` of the commit record (`DAT-Commit`) is a list with one item `{pending_change_id | change_set_id, preview, approvers, decisions}`; `decisions` lists the approving items with `approver`, `decision`, `at` and, when set, `on_behalf_of`, `auth_level`, `comment`, `signature` and `step`. The member is part of the content the commit identifier is computed from, so the identifiers of applying commits and of such merge commits differ from those of 1.0-rc9; a commit without evidence has no such member and keeps its identifier.
  - **Views** (C-3). The adapter operations `commit_info` and `commit_record`, and the `commit_info` query of UBTP (STD-PROTO-015), show the member; an implementation's log views SHOULD show it too.
  - **Change sets** (G-2). A rejection of a change set that has requirements is recorded as an item with the decision `reject`; the approvals of a change set record `auth_level`, `comment`, `step` and `counts_for` like those of a pending change.

  Since 1.0-rc13 (DEC-126; DEC-124 item 2, finding O-10 of PH-3 step 5):
  - **Evidence for what an applied change starts.** The commits of a workflow instance that the applying commit of a pending change created (`run.workflow` of a deferred request, STD-ISA-056) are consequences of the approved change. An implementation that keeps audit records of commits MUST carry the evidence item of the pending change, with the member `workflow` naming the instance, in the audit records of the commits of that instance, so that the history of an object the instance changed names who approved it. The commit records (`DAT-Commit`) of those commits are unchanged: the evidence a commit identifier covers stays that of the applying commit alone.

### STD-LGS-044 — Simulation of rule changes
- **Clause:** A simulation MUST:
  - select the historical port calls of a target branch in a window and by an optional port, in commit order;
  - re-run each, up to a budget of processes, in the `simulation` profile on a sandbox branch created from the target as of just before the call's commit, with the candidate rules of the source branch: the objects of `GovernanceSheet`, `PropertyDecl`, `DecisionTable` and `RuleAttachment`, and of the classes below them, on it;
  - re-run each also without the candidate rules, as the control;
  - compare each simulated outcome (`committed` or `pending` with the result hash, or `failed` with the error code) with that of the control;
  - report `changed` per call.

  Effects of the re-runs MUST NOT be released. When the budget ends before the selection, the result MUST state the coverage: the calls covered, those selected, `complete` and the dates covered. Every run MUST be stored as an object of the genesis System class `SimulationRun` with:
  - the source, the target and the window;
  - the budget, the coverage and the results;
  - the versions of the candidate rules.

  A run given a change set MUST be linked from the change set's `simulations`.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-5180…5199
- **Satisfies:** FR-RULE-071, FR-RULE-072, FR-RULE-073, DSN-DVM-760, DSN-DVM-761, DSN-DVM-762
- **Notes:** The budget counts processes; CPU and time budgets are the node's (DSN-DVM-762). The sandbox branches stay as evidence. Since 1.0-rc8 (DEC-091).

  Since 1.0-rc10 (DEC-105; findings S5-1, S5-2, S5-4, S5-5, S5-7, S5-8, S5-12, S5-13, S5-14 of PH-2 step 5, with S5-3 and G-8 as built in step 5):
  - **Control** (S5-4). Each call is re-run twice on sandbox branches of its own, with and without the candidates, so that the kind and the policy of a sandbox branch cannot count as a change. Each result is `{process_id, date, actual, control, simulated, changed}`; `changed` compares `simulated` with `control`, and `actual` is the recorded outcome of the historical call. The budget counts the calls covered, not the re-runs.
  - **Recorded request and clock** (S5-2, S5-14). A re-run takes the recorded invocation of the call — `defer` included, so a call that stored a pending change has the outcome `pending` — and the `now` its journal recorded (STD-CTX-012). Pending changes stored by re-runs are not kept.
  - **Valid time of candidates** (S5-3, G-8). The candidates keep their valid time on the sandbox: a candidate applies to a re-run only where it is valid at the date of the call. A rule that starts on the day it was written is not valid for earlier calls; to simulate it over a past window it is backdated on the source branch.
  - **Ended rules** (S5-5). A rule that is ended or deleted on the source is ended on the sandbox from the same date.
  - **Failed calls** (S5-1). The error code of a failed process is recorded with its journal (`outputs.error`), so the actual outcome of a failed call is `failed` with its code. A call that failed before 1.0-rc10 has no recorded code.
  - **Candidate classes** (S5-13). Objects of classes below the rule classes are candidates; rule tests (STD-LGS-047) are not.
  - **Checks before the run** (S5-8, S5-12). A simulation fails before anything runs when the target is archived (`VER.BRANCH_ARCHIVED`), when the change set named is unknown (`IAM.NOT_FOUND`) or when it is not a change set of the source and the target (`MODEL.INVALID_VALUE`); no run is stored then.
  - **Approvals of the change set** (S5-7). Storing the run and linking it from the change set MUST NOT void the approvals of that change set: the run is a System object and the link a member of the change set object, and neither is part of the preview (STD-VER-021).
  - **Sandbox names.** The sandbox branches of a run are `sandbox/sim-{run}-{n}` and `sandbox/sim-{run}-{n}-control`, `{run}` being the first eight characters of the run identifier in the vectors; an implementation MAY use the whole identifier.

  Since 1.0-rc11 (DEC-107, finding AL-6 of PH-2 step 6): the sandbox branches of a run are not part of its result. An implementation MAY keep them, with the re-runs made on them, as evidence of the run, or remove them when the run is stored; kept sandboxes have the branch kind `sandbox`, are subject to the retention of sandbox branches of the implementation, and MUST NOT be merged. The stored `SimulationRun` is the record of the run in either case.

### STD-LGS-046 — Rule attachments
- **Clause:** A governance sheet or a decision table MAY be attached to a scope for a valid-time period by an object of the genesis Definition class `RuleAttachment` below `ConfigAsset` (`DAT-RuleAttachment`). The period of an attachment is the valid time of the object, in dates; it is *in force* at `(asof, time)` when the object has a segment covering `asof` in the state at `time`, so an attachment takes effect from the transaction time of the commit that wrote it (FR-RULE-061).
  - **Attached mode.** A rule that no attachment object of the state names applies as STD-LGS-020 and STD-LGS-040 say. A rule named by at least one attachment object of the state — whatever its period, ended attachments included — is *attached*: a sheet MUST then apply only where, besides its own scope and validity, an attachment in force at `asof` includes the context; a table MUST then be evaluated only where an attachment in force includes the context, and fail with `QRY.NOT_FOUND_AT_TIME` otherwise.
  - **Scope.** `scope` is `{vaes, branch_kinds, classes}` as for a sheet (STD-LGS-002): each list optional, an absent list meaning any. `classes` includes the context when it meets the linearization of the object evaluated; a table is evaluated for a process and not for an object, so the attachment of a table MUST NOT have `classes`.
  - **Tables.** Of several attachments of a table in force for the context, the one with the highest `priority`, then the latest start of its period, then the largest object identifier decides. It MAY pin a `version` of the table for its period; without a pin the table is evaluated in its version valid at `asof`.
  - **End.** After the end of its period an attachment MUST stop applying without further action, and the event `RuleAttachmentEnded` with the payload `{rule, valid_to}` MUST be emitted once per end: with the commit when the end has been reached, otherwise when the date arrives, if the period still ends there (FR-RULE-062). The class emits `BecameEffective` at a future start (STD-TIME-050).
  - **Binding.** The versions of the attachments through which a sheet applied or a table version was chosen MUST be listed, sorted, in `attachments` of the rule binding of the commit (STD-TIME-040), and stay with a pending change to the applying commit (STD-TXN-060). The `bindings` of a cascade list them, sorted, after the sheet versions (finding M-5).
  - **Query.** The effective scope of a rule MUST be queryable (FR-RULE-063).
- **Grammar / Schema:** `DAT-RuleAttachment`
- **Conformance vectors:** VER-CONF-5885…5914
- **Satisfies:** FR-RULE-061, FR-RULE-062, FR-RULE-063, DSN-DVM-710
- **Notes:** Since 1.0-rc10 (DEC-105, findings M-1, M-4, M-5, M-6, M-7, M-9, M-11 of PH-2 step 5; M-2 and M-3 as DEC-104 decided):
  - **Writing.** An attachment is written like every object: a create, with a closed period for a time-boxed attachment (STD-VER-001: `valid: {from, to}`), and an `end` to detach from a date. Being a `ConfigAsset`, it is written on a protected branch through a change set (STD-VER-012) and merges like every object; the checks below also run on the attachments a merge brings.
  - **Check at the commit.** `rule` is the object identifier of a governance sheet or of a decision table (or of a class below it) of the state (`MODEL.REFERENCE_INVALID`) and never changes (`MODEL.INVALID_VALUE`). `scope` has no other members, each a list of names, and `classes` names declared classes; `version` is a live version of the table named (`MODEL.INVALID_VALUE` each).
  - **Attached by existence (M-2).** There is no flag on the rule: a rule whose every attachment was detached applies nowhere, and the history of the attachments explains every state. Deleting nothing, an author returns a rule to the unattached mode only on a branch where no attachment object names it.
  - **Dates (M-3).** Periods are dates in the VAE business time zone, like every rule validity of BPA 1.0.
  - **Ended attachments (M-9).** The version that ends an attachment carries the body of the version before it, so the rule of an ended attachment is read from its head.
  - **Contexts.** The VAE of the context is the tenant of the store unless the request context says otherwise, and the branch kind is that of the branch evaluated. The scopes of BPA 1.0 are VAEs, branch kinds and classes (FR-RULE-063); a single named branch is not a scope (M-4).
  - **Authoring checks (M-11).** The static checks of STD-LGS-022 leave out a pair of sheets that their attachments keep apart: an attached sheet without any period, or two attached sheets no two periods of which overlap with `vaes` and `branch_kinds` that do not exclude each other. A commit or a merge that writes an attachment runs the checks for the sheet it names.
  - **Operations.** `attachments {branch, rule, asof, history}` returns `{asof, attachments}` with `{attachment, version, rule, scope, rule_version, priority, valid_from, valid_to, in_force}` items sorted by rule, start and identifier: those in force at `asof` (default: today), or every period with `history`. `rule_scope {branch, rule, asof, class, vae, branch_kind}` returns `{rule, rule_class, asof, rule_version, own_scope, attached, attachments, applies}`, where `applies` answers for the context given (without `class` the class lists are left out of the answer). Both take the snapshot selectors; an unknown rule is `IAM.NOT_FOUND`.
  - **Withdrawn periods.** An attachment ended from its start has no period left; the event is then emitted without `valid_to`.

  Since 1.0-rc11 (DEC-107, finding AL-5 of PH-2 step 6): the effect of an end has the identifier `attachment-ended/{branch}/{object}/{to}`, with `withdrawn` for `{to}` when the whole period is taken back. An end counts once while it stays in the timeline: a commit that rewrites the attachment and keeps the end releases nothing. When an end that was released is taken back and written again, the effect of the new end has the identifier with `/{cseq}` appended, the commit sequence number of the commit that wrote it, since an effect identifier is released once (STD-TXN-050).

```yaml
DAT-RuleAttachment:
  rule: { type: text, required: true, description: "object identifier of the governance sheet or decision table attached; never changes" }
  scope: { type: json, required: false, description: "{vaes?, branch_kinds?, classes?}; classes not for a table" }
  version: { type: text, required: false, description: "version hash of the table pinned for the period (tables only)" }
  priority: { type: integer, required: false, description: "rank among the attachments of a table in force, default 0" }
  description: { type: text, required: false, description: "description" }
```

### STD-LGS-047 — Rule tests
- **Clause:** A rule test is an object of the genesis Definition class `RuleTest` below `ConfigAsset` (`DAT-RuleTest`): an input `given`, an expected outcome `expect`, and the rules — governance sheets, decision tables, attachments — it is attached to. Its `kind` says what evaluates it:

  | `kind` | `given` | `expect` | evaluated as |
  |---|---|---|---|
  | `declarations` | `object`, `ctx`, `asof` | `properties: {name: value}` | the cascade of the object (STD-LGS-022) |
  | `decision` | `object`, `port`, `params`, `ctx` | `outcome`, `steps` | the decision of the port call (STD-LGS-031) |
  | `validation` | `changes` | `valid`, `violations`, `warnings` (names) | the validation preview of the changes (STD-LGS-030) |
  | `table` | `table` (default: the first of `rules`), `inputs`, `asof` | `outputs`, `rows` | the decision table (STD-LGS-040) |

  A test passes when every member of `expect` equals what the evaluation gives; with `expect.error` it passes when the evaluation fails with that code, and a test whose evaluation fails otherwise is a failed test with its error. A run MUST evaluate every live test of a branch, or of the merged state of a source and a target, in the order of the object identifiers, and MUST NOT commit to the branch, release an effect or change a pending change. A merge into a protected branch (STD-VER-012) that changes a rule object — a governance sheet, a property declaration, a decision table, an attachment or a rule test — MUST first run every live test of the merged state, not only those attached to the changed rules, and MUST fail with `RULE.TESTS_FAILED` when one fails (FR-RULE-082); the commit record of a gated merge MUST carry `rule_tests: {tests, passed}`.
- **Grammar / Schema:** `DAT-RuleTest`
- **Conformance vectors:** VER-CONF-5915…5939
- **Satisfies:** FR-RULE-081, FR-RULE-082, DSN-DVM-764
- **Notes:** Since 1.0-rc10 (DEC-105, findings G-5 and G-9 of PH-2 step 5):
  - **Check at the commit.** `kind` is one of the four (`MODEL.CONSTRAINT_VIOLATED`); `given` and `expect` are maps and `rules` is a list with at least one item (`MODEL.INVALID_VALUE`), each the object identifier of a governance sheet, a decision table or an attachment of the state (`MODEL.REFERENCE_INVALID`).
  - **Objects.** `object` is an object identifier or a canonical URI of the branch; an unknown object makes the evaluation fail with `IAM.NOT_FOUND`.
  - **Matching.** An expected property that is a number matches a declared map with that `count` (`approvals: 2`). `violations` and `warnings` are compared as sorted lists of names; `valid` is true when there is no violation; `steps`, `outputs` and `rows` are compared when given.
  - **All tests.** The gate runs every live test because a sheet changes the cascade of objects that other rules are tested on. A merge that changes no rule object, or a state without live tests, is not gated and carries no `rule_tests`.
  - **Evidence.** `rule_tests` is content of the commit record like `approvals` (STD-LGS-043), so the commit identifier covers it; `commit_info` shows it.
  - **Operation.** `rule_tests {branch}` or `{source, target, resolutions}`, with `tests` (test identifiers) or `rules` (rule identifiers) to narrow the run, returns `{branch, source, target, tests: [{test, name, kind, rules, passed, expected, actual | error: {code}}], passed, failed}`. The details of `RULE.TESTS_FAILED` are `{tests, passed, failed}` with the failed items. A source that does not merge into the target fails the run with the error of the merge.
  - **Sandboxes.** How an implementation reaches the merged state is its own matter. Sandbox branches it creates for a run are ordinary sandbox branches: they are kept as the evidence of the run and expire by the lifetime of their kind (STD-VER-010).
  - **Not in BPA 1.0.** Tests that call a port (`call`), hypothetical objects, fixtures and the coverage report (FR-RULE-083) are implementation extensions; an implementation that offers further kinds MUST refuse them in a VAE that claims BPA 1.0 only, since `kind` is an enumeration.

  Since 1.0-rc11 (DEC-107, finding AL-3 of PH-2 step 6): the report of a run names the branch whose rules were tested as `branch`; for a run on the merged state of a source and a target that is the target, and the report adds `source` and `target`. An implementation that evaluates the merged state on a sandbox branch MAY name that branch as `base`; the member depends on the implementation and is not compared.

```yaml
DAT-RuleTest:
  name: { type: text, required: true, description: "test name" }
  kind: { type: enum, required: true, description: "declarations | decision | validation | table" }
  rules: { type: list, required: true, description: "object identifiers of the sheets, tables and attachments the test is attached to" }
  given: { type: json, required: true, description: "the input, by kind" }
  expect: { type: json, required: true, description: "the expected outcome, by kind; or {error: code}" }
  description: { type: text, required: false, description: "description" }
```

## 6. Relations, access and masking

### STD-LGS-050 — Authorization relations
- **Clause:** A reference field, or a list of references, MAY declare `authz_relation: <name>`. The authorization relations of an object MUST be derived from its version at the snapshot of the request, with one tuple `(object, relation, target)` per referenced object; they MUST NOT be kept in a separate store, so a commit that changes a reference changes the relation at that commit. A class MAY declare `principal_field`, a text field holding the DID of the principal an object stands for.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-5310…5329
- **Satisfies:** FR-IAM-051, DSN-DVM-810
- **Part:** `Relations` — optional part, not part of BPA 1.0 (STD-CONF-006, DEC-117)
- **Notes:** Since 1.0-rc8 (DEC-093):
  - **Declarations.** `authz_relation` on another type fails with `MODEL.INVALID_VALUE`, and so does a `principal_field` that names no text field.
  - **Operation.** The adapter operation `relations {branch, object_id}` returns `{object_id, relations, principal}`, with the targets of each relation as object IDs in field and list order. It takes the snapshot selectors.

### STD-LGS-051 — Relation-based access rules
- **Clause:** The kernel property `access` MUST hold rules `{action, allow_if}` where `allow_if` is a relation path `principal in this(.relation)*` of at most four relations; a longer or malformed path MUST fail with `RULE.PARSE_ERROR` when the sheet is committed. When rules for an action (or `*`) apply to an object, the action MUST be allowed only if a rule's path, followed from the object at the snapshot of the request, reaches an object whose `principal_field` holds the principal. A refused read MUST fail with `IAM.NOT_FOUND`, and a refused port call with `IAM.DENIED`. Actions without rules are not restricted by relations.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-5330…5354
- **Satisfies:** FR-IAM-052, FR-IAM-053, FR-IAM-062, DSN-DVM-811, DSN-DVM-812
- **Part:** `Relations` — optional part, not part of BPA 1.0 (STD-CONF-006, DEC-117)
- **Notes:** Since 1.0-rc8 (DEC-093):
  - **Actions.** The action of a read is `read`; the action of a port call is the port name.
  - **Combination.** `access` combines by union across the cascade, so a rule of any matching sheet can allow.
  - **Operations.** `check_access {branch, object_id, principal, action, ctx}` returns `{allowed, rule}` with the rule that allowed. A `read` or `query` given `as: {principal, clearances, ctx}` is made as that principal: the read is refused when no rule allows it, and a query leaves out, inside its execution, the objects the principal may not read, so pages and counts agree (FR-IAM-062).
  - **Consistency.** The rules and the relations are evaluated at the snapshot of the request, so a selector of an earlier commit sees the relations of that commit (FR-IAM-053).

### STD-LGS-052 — Field masking
- **Clause:** Reads made as a viewer MUST pass every body through masking after authorization:
  - a field with a declared `mask` (STD-LGS-011) is shown in its mode: `hide` removes it, `partial` keeps the last four characters of a text and replaces the others with `*`, `hash` gives `hmac-sha256:` and the keyed hash of STD-OBJ-012 under the tenant lookup key;
  - a field whose classification the viewer's clearances do not cover (STD-FND-027) is hidden unless a mask declares another mode.

  The same masking MUST apply to query results, to event payloads delivered to the viewer and to every other output that carries bodies. A query made as a viewer that filters or sorts on a field masked for the viewer MUST fail with `QRY.INVALID_QUERY`.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-5355…5384
- **Satisfies:** FR-IAM-061, FR-IAM-063, DSN-DVM-821, DSN-DVM-822
- **Part:** `Masking` — optional part, not part of BPA 1.0 (STD-CONF-006, DEC-117)
- **Notes:** Since 1.0-rc8 (DEC-093):
  - **Viewer.** A viewer is `{principal, clearances, ctx}`; clearances default to `internal`, and `ctx` selects masks with context qualifiers. A read without a viewer is the adapter's system read and is not masked.
  - **Modes.** `partial` on a value that is not a text hides it, and so does `hash` without a tenant lookup key (adapter operation `lookup_key`). An erased marker (STD-OBJ-011) is masked like a value.
  - **Events.** `outbox` given `as` masks each payload by the masks and classifications of the effect's object.

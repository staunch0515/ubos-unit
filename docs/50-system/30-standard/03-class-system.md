---
id: UBS-STD-03
title: BPA Standard — Class System (CLS)
status: draft
phase: PH-0
depends_on: [UBS-STD-02]
---

# BPA Standard — Class System (CLS)

## 1. Class declarations

### STD-CLS-001 — Class declaration schema
- **Clause:** A class MUST be an object of the meta-class `Class` whose body conforms to `DAT-ClassDecl`. Class objects follow all object and versioning rules. The genesis model defines `Class` itself (self-describing).
- **Grammar / Schema:** `DAT-ClassDecl`
- **Conformance vectors:** VER-CONF-0500…0529
- **Satisfies:** FR-MODEL-011, FR-MODEL-012
- **Notes:** —

```yaml
DAT-ClassDecl:
  name: { type: text, required: true, description: "PascalCase class name" }
  namespace: { type: text, required: true, description: "owning namespace (Buk or tenant)" }
  kind: { type: enum, required: true, description: "definition | ledger | system | raw_document | inherit" }
  parent: { type: reference, required: true, description: "parent class URI (absent only for Object)" }
  traits: { type: list, required: false, description: "ordered trait URIs" }
  abstract: { type: boolean, required: false, description: "no direct instances" }
  label: { type: text, required: true, description: "display label (translatable)" }
  description: { type: text, required: true, description: "documentation" }
  schema_version: { type: integer, required: true, description: "incremented on every change" }
  fields: { type: list, required: true, description: "DAT-FieldDecl items (own fields only)" }
  keys: { type: list, required: false, description: "unique keys: lists of field names" }
  ports: { type: list, required: false, description: "DAT-PortDecl items" }
  lifecycle: { type: reference, required: false, description: "lifecycle object URI" }
  views: { type: list, required: false, description: "view object URIs by mode" }
  knowledge: { type: list, required: false, description: "knowledge object URIs" }
  projections: { type: list, required: false, description: "Ledger kind only: DAT-Projection items, the balance projections of the class (STD-KIND-033; since 1.0-rc9)" }
  write_policy: { type: enum, required: false, description: "direct | change_set (default direct for Ledger, change_set for classes in ConfigAsset, else direct)" }
  merge: { type: map, required: false, description: "per-field merge strategies (STD-VER-051)" }
  valid_time: { type: enum, required: false, description: "date | instant (Definition kind; default date)" }
  subject_key: { type: text, required: false, description: "field path that identifies the data subject for personal fields" }
  classification_default: { type: enum, required: false, description: "default classification for fields" }
  overlay_policy: { type: map, required: false, description: "per member: overridable | extend_only | locked" }
  lens: { type: reference, required: false, description: "lens from the previous schema version (STD-CLS-060)" }
  ledger: { type: composite, required: false, description: "Ledger kind only: {key: [field], amounts: [field], double_entry: boolean, period_scope: text, balance: [field]}; balance names the amount fields that balance (STD-KIND-024; since 1.0-rc9)" }
```

### STD-CLS-002 — Field declaration schema
- **Clause:** Each field MUST conform to `DAT-FieldDecl`.
- **Grammar / Schema:** `DAT-FieldDecl`
- **Conformance vectors:** VER-CONF-0530…0559
- **Satisfies:** FR-MODEL-041, FR-MODEL-043, FR-MODEL-047
- **Notes:** —

```yaml
DAT-FieldDecl:
  name: { type: text, required: true, description: "snake_case member name" }
  type: { type: text, required: true, description: "value type name (STD-FND-020) or custom value type URI" }
  required: { type: boolean, required: false, description: "default false" }
  constraints: { type: map, required: false, description: "type-specific constraints" }
  default: { type: json, required: false, description: "literal default or {expr: L1}" }
  computed: { type: text, required: false, description: "L1 expression; computed fields are read-only" }
  materialized: { type: boolean, required: false, description: "store computed value (STD-OBJ-003)" }
  classification: { type: enum, required: false, description: "STD-FND-027 level" }
  lookup: { type: enum, required: false, description: "none | equality (STD-OBJ-012)" }
  label: { type: text, required: true, description: "display label" }
  description: { type: text, required: true, description: "documentation" }
  relationship: { type: composite, required: false, description: "for reference/list-of-reference fields: {target, cardinality, inverse, ownership, on_end, attributes_class}" }
  log_reads: { type: boolean, required: false, description: "access logging (default true for personal levels)" }
```

### STD-CLS-003 — Port declaration schema
- **Clause:** Each port MUST conform to `DAT-PortDecl`. A port's implementation MUST be an L1 expression set, an L2 logic asset or an L3 component.
- **Grammar / Schema:** `DAT-PortDecl`
- **Conformance vectors:** VER-CONF-0560…0579, VER-CONF-6947…6951
- **Satisfies:** FR-FLOW-021
- **Notes:** Since 1.0-rc2 (DEC-067): `name`, `kind`, `permission` and `description` are required (`MODEL.DECLARATION_INCOMPLETE`); `name`, `states` and `transition` follow the member-name grammar; `params` are field declarations; `errors` are registered codes; `impl` is a non-empty reference to a logic asset (`<asset>#<function>` or an asset path); only a command port names a transition; a query port is idempotent and cannot be declared otherwise; `ui` is a map; unknown members are rejected (`MODEL.INVALID_VALUE`). `emits` lists the declared events a port emits.

  Since 1.0-rc13 (DEC-126; DEC-123, DEC-124 item 2, part 5c of PH-3):
  - **`ui` of a port.** `ui` is a map of presentation hints for the clients that offer the port to a person. Two members are defined. `hidden` (boolean, default false): a client that builds its actions from the declarations MUST NOT offer the port as an action; the port stays a port — it is dispatched, authorized and audited as every port, and logic, workflows, schedules and other clients call it. `hidden` is not an access rule. `label` (a non-empty text): the name a client shows for the action in place of the name of the port.
  - A declaration whose `ui.hidden` is not a boolean, or whose `ui.label` is not a non-empty text, MUST be refused with `MODEL.INVALID_VALUE`. Other members of `ui` are kept as given and have no meaning in BPA 1.0.
  - `ui` and `description` are annotations: a change of them alone is not a change of the contract of the port (STD-CLS-050).

```yaml
DAT-PortDecl:
  name: { type: text, required: true, description: "snake_case port name" }
  kind: { type: enum, required: true, description: "query | command" }
  params: { type: list, required: false, description: "DAT-FieldDecl-shaped parameter declarations" }
  result: { type: text, required: false, description: "result type" }
  errors: { type: list, required: false, description: "declared error codes" }
  states: { type: list, required: false, description: "lifecycle states where available (default: all)" }
  transition: { type: text, required: false, description: "lifecycle transition triggered, if any" }
  guards: { type: list, required: false, description: "guard references (L1 or L2)" }
  impl: { type: reference, required: false, description: "logic asset URI; absent for abstract ports" }
  permission: { type: text, required: true, description: "policy action name" }
  idempotent: { type: boolean, required: false, description: "safe to retry without key (query ports are always)" }
  ui: { type: map, required: false, description: "presentation hints: hidden (boolean) and label (text) since 1.0-rc13; other members (icon, confirmation text) are kept as given" }
  description: { type: text, required: true, description: "documentation" }
```

### STD-CLS-004 — Lifecycle declaration
- **Clause:** A class MAY name a lifecycle: `lifecycle` is the canonical URI of an object of the genesis class `Lifecycle` (`DAT-Lifecycle`, a Definition class below `ConfigAsset`). The lifecycle declares its states, one initial state, its final states, its transitions (`DAT-Transition`: name, the states it leaves, the state it enters, its guards), the entry and exit effects of its states and the per-state field rules. The lifecycle state of an object is the `state` member of its versions (STD-OBJ-002): an object of a class with a lifecycle is created in the initial state, and its state changes only by `commit.transition` (STD-ISA-017); a change that names `state`, or that writes a `state` field of a class with a lifecycle, MUST be rejected with `FLOW.STATE_DIRECT_WRITE`. A subclass MAY name its own lifecycle only if it extends every lifecycle named along its linearization: the same initial state, every state and every transition kept (a transition keeps its name and target state and MAY leave more states); anything else is `MODEL.NARROWING_VIOLATION`.
- **Grammar / Schema:** `DAT-Lifecycle`, `DAT-Transition`
- **Conformance vectors:** VER-CONF-0580…0599
- **Satisfies:** FR-FLOW-011, FR-FLOW-012, FR-FLOW-015
- **Notes:** Since 1.0-rc3 (DEC-071). State and transition names follow the member-name grammar; `initial` and the members of `final`, `from` and `to` name declared states; a class with a lifecycle MUST NOT declare or inherit a field named `state` (`MODEL.INVALID_VALUE`); the lifecycle object of a class is resolved on its branch when an object is created, read or transitioned (`MODEL.REFERENCE_INVALID` when absent), and the lifecycle in force for a class is the one named by the nearest class of its linearization that names one. A guard is `{name, rule, message?}` with `rule` an L1 boolean over `this` (the object), `params` (the port's parameters) and `ctx` (the decision context of STD-LGS-031); a guard that cannot be evaluated fails. An effect is `{set: {field: expr}}`, every `expr` an L1 expression over the same roots assigned to the field, or `{logic: "<asset>#<function>"}`, a function of a logic asset run in the same process with the object as `this`. `effects` maps a state to `{entry?: [effect], exit?: [effect]}`; `field_rules` maps a state to `{read_only?: [field], required?: [field], hidden?: [field]}`: in that state the read-only fields MUST NOT be written and the required fields MUST be present when the state is entered (`FLOW.FIELD_RULE_VIOLATED`); hidden fields are a matter of views (step 13). `:state` selectors of governance sheets match the lifecycle state (STD-LGS-020). The checks of the lifecycle object run when it is committed and when a class naming it is loaded; STD-BPU-011 reports unreachable states and dead ends.

```yaml
DAT-Lifecycle:
  name: { type: text, required: true, description: "namespaced name" }
  states: { type: list, required: true, description: "state names, at least one" }
  initial: { type: text, required: true, description: "the state of a created object" }
  final: { type: list, required: false, description: "states without further transitions (default none)" }
  transitions: { type: list, required: true, description: "DAT-Transition items, names unique" }
  effects: { type: map, required: false, description: "state → {entry, exit}: lists of {set: {field: expr}} or {logic: ref}" }
  field_rules: { type: map, required: false, description: "state → {read_only, required, hidden}: lists of field names" }
  description: { type: text, required: true, description: "documentation" }
```

```yaml
DAT-Transition:
  name: { type: text, required: true, description: "transition name (member-name grammar)" }
  from: { type: list, required: true, description: "states the transition leaves, at least one" }
  to: { type: text, required: true, description: "the state the transition enters" }
  guards: { type: list, required: false, description: "{name, rule, message} items; rule is an L1 boolean over this, params and ctx" }
  description: { type: text, required: false, description: "documentation" }
```

## 2. Inheritance

### STD-CLS-010 — Root and base classes
- **Clause:** The genesis model MUST define `Object` (abstract) and, directly below it, the abstract base classes `DataObject`, `LogicAsset`, `ViewAsset`, `ConfigAsset` and `SystemObject`. Every class MUST have exactly one parent, except `Object`. `LogicAsset`, `ViewAsset` and `ConfigAsset` have the kind `definition`, `SystemObject` the kind `system`; `Object` and `DataObject` have no kind (STD-CLS-014) (DEC-032). The genesis model also defines the concrete class `ClassExtension` below `ConfigAsset` (STD-CLS-030, DEC-040).
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-0600…0604
- **Satisfies:** FR-MODEL-021
- **Notes:** —

### STD-CLS-011 — C3 linearization
- **Clause:** The linearization `L(C)` of a class C with parent P and traits T1 … Tn MUST be:

  `L(C) = C + merge(L(T1), …, L(Tn), L(P), [T1, …, Tn, P])`

  `merge` is the standard C3 merge. It repeatedly takes the first head that does not appear in the tail of any list.
  - Traits come before the parent, so trait members override parent members.
  - A class whose merge fails MUST be rejected with `MODEL.LINEARIZATION_INCONSISTENT`.
  - A cycle MUST be rejected with `MODEL.INHERITANCE_CYCLE`.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-0605…0629
- **Satisfies:** FR-MODEL-022
- **Notes:** Traits are classes with `abstract: true` and a `trait: true` marker. They have no parent except `Object`, and they declare `applies_to` kinds.

### STD-CLS-012 — Effective definition
- **Clause:** The effective definition of C MUST be computed by folding over `reverse(L(C))` (most general first), then applying extensions in effect on the branch in extension order. Each later declaration of a member refines the earlier one under the narrowing rules (STD-CLS-013). The result is a pure function of the class versions and extension versions involved.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-0630…0649
- **Satisfies:** FR-MODEL-025, FR-MODEL-101
- **Notes:** Implementations may cache the result keyed by the content IDs of the inputs (AR-028).

### STD-CLS-013 — Narrowing rules
- **Clause:** A refinement of an inherited member MUST satisfy the matrix below. Any other refinement MUST be rejected with `MODEL.NARROWING_VIOLATION`.

  | Aspect | Allowed refinement |
  |---|---|
  | field type | same type; or a custom value type whose base is the inherited type; or a subclass target for references |
  | `required` | `false` → `true` only |
  | `min`, `min_length`, `min_items` | increase only |
  | `max`, `max_length`, `max_items` | decrease only |
  | `pattern` | add a pattern only when none existed (a combined pattern means both must match) |
  | `allowed_values` | subset only |
  | `scale` | equal only |
  | `classification` | raise only |
  | `default` | may be set or changed |
  | `computed` | may not be added to or removed from an inherited stored field |
  | `label`, `description` | may be changed |
  | port parameters | STD-CLS-021 |
  | lifecycle | add states, transitions, guards and effects only (FR-FLOW-015) |
  | `write_policy` | `direct` → `change_set` only |
  | removal of any member | never |
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-0650…0699
- **Satisfies:** FR-MODEL-023, FR-MODEL-072
- **Notes:** Substitutability: every valid instance of a subclass is a valid instance of each ancestor.

### STD-CLS-014 — Kind inheritance
- **Clause:** A class's kind MUST equal its parent's kind, except that direct children of `DataObject` MUST declare a concrete kind. Traits MUST declare `applies_to` kinds, and a class MUST NOT include a trait that does not apply to its kind.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-0700…0709
- **Satisfies:** FR-MODEL-024
- **Notes:** —

### STD-CLS-015 — Minimum depths
- **Clause:** Implementations MUST support a linearization length of at least 48 (inheritance depth 32 plus 16 traits).
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-0710…0714
- **Satisfies:** FR-MODEL-026
- **Notes:** —

## 3. Polymorphism

### STD-CLS-020 — Port dispatch
- **Clause:** Invoking port `p` on object `o` of class C MUST execute the implementation declared by the first class in `L(C)`, after applying extensions, that provides an implementation of `p`. When no class provides one, the invocation MUST fail with `MODEL.PORT_NOT_IMPLEMENTED`. `run.super` MUST continue the search from the class after the current one in `L(C)`. A class provides an implementation of `p` when its declaration of `p` names an `impl`; a port declared without `impl` everywhere, or not declared at all, is not implemented. A port added by an extension is named `<namespace>.<port>` and is provided by the extension's target class (DEC-040).
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-0720…0739
- **Satisfies:** FR-MODEL-031, FR-MODEL-033
- **Notes:** —

### STD-CLS-021 — Port override compatibility
- **Clause:** An override of port `p` MUST:
  - declare the same parameter names;
  - declare each parameter type equal to or more general than the overridden declaration (the reverse of the narrowing matrix);
  - declare a result type equal to or narrower;
  - declare an error-code set that is a subset;
  - declare the same port kind (`query` or `command`).

  Parameters are matched by name; "more general" means that the overridden parameter declaration is a valid narrowing (STD-CLS-013) of the override's. Otherwise the class commit MUST fail with `MODEL.PORT_SIGNATURE_INCOMPATIBLE`.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-0740…0754
- **Satisfies:** FR-MODEL-032
- **Notes:** —

### STD-CLS-022 — Polymorphic queries and selectors
- **Clause:** A class filter in queries and a type selector in governance sheets MUST match every object whose class has the named class in its linearization, unless `only: true` is given. The specificity contribution of a type selector MUST equal the position depth of the named class in the hierarchy (depth of `Object` = 0, one more per parent step; a trait has depth 1). With `only: true` a filter or selector matches instances of the named class itself only. A class filter returns objects whose current version is not a tombstone.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-0755…0769
- **Satisfies:** FR-MODEL-034, FR-MODEL-035
- **Notes:** Because traits appear in linearizations, a selector on a trait matches every class that includes it.

### STD-CLS-023 — View resolution
- **Clause:** For a mode `m`, the view of object `o` MUST be the view declared for `m` by the first class in `L(C)` that declares one, refined by context variants (device class, role, locale) when declared. Otherwise it is the generated view of the effective definition.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-0770…0779
- **Satisfies:** FR-MODEL-036, FR-UX-012, FR-UX-015
- **Notes:** Since 1.0-rc8 (DEC-095):
  - **Declarations.** Views are declared as `views: [{mode, view, variants: [{device, role, locale, view}]}]`; extensions of a class may add or override them (STD-CLS-030, overlay policy). A view is an object below `ViewAsset`, such as the genesis class `View`; a view that does not resolve fails with `MODEL.REFERENCE_INVALID`.
  - **Variants.** The variant whose keys all match the context and that has the most keys wins; the first declared wins ties.
  - **Generated views.** A generated view lists the visible fields with type, label, classification, `required` and `read_only`, taking `field_visibility` (STD-LGS-011) and the field rules of the lifecycle state into account; display modes are read-only. It also lists the ports available in the state and the state.
  - **Operation.** The adapter operation `resolve_view {branch, object_id or class, mode, ctx}` returns `{source: declared, class, mode, view, view_id, variant}` or `{source: generated, class, mode, generated}`. The modes are `view`, `edit`, `create`, `list`, `card` and `print`.

## 4. Extensions

### STD-CLS-030 — Extension objects
- **Clause:** An extension MUST be an object of class `ClassExtension` that names a target class and adds fields, ports, views, constraints and merge strategies under the narrowing rules. Members added by extensions MUST be stored under the key `<namespace>.<member>`. An extension is effective only on branches where it is visible (by commit or inheritance). In detail (DEC-040):
  - an extension applies to its target and to every subclass of it; in the effective definition of C (STD-CLS-012) the extensions of the classes in `L(C)` are applied after the fold, most general target first, then by `order`, then by namespace;
  - `refinements` name existing members (with their full key) and follow the narrowing rules; a refinement of a member that is not yet defined at its turn fails with `MODEL.NARROWING_VIOLATION`, and two extensions adding the same key fail with `MODEL.DECLARATION_INCOMPLETE`;
  - an extension is visible on a branch while its object exists there and its current version is not a tombstone; it takes effect for the commits after the commit that writes it;
  - a commit that writes an extension MUST fail when its target is unknown (`MODEL.REFERENCE_INVALID`) or when the effective definition of the target or of a subclass would violate the class rules.
- **Grammar / Schema:** `DAT-ClassExtension`
- **Conformance vectors:** VER-CONF-0780…0799
- **Satisfies:** FR-MODEL-071 … FR-MODEL-074
- **Notes:** —

```yaml
DAT-ClassExtension:
  target: { type: reference, required: true, description: "class URI" }
  namespace: { type: text, required: true, description: "owner namespace of the added members" }
  order: { type: integer, required: true, description: "application order among extensions of the same target (ties broken by namespace)" }
  fields: { type: list, required: false, description: "added DAT-FieldDecl items" }
  refinements: { type: list, required: false, description: "narrowing refinements of existing members" }
  ports: { type: list, required: false, description: "added DAT-PortDecl items" }
  views: { type: list, required: false, description: "added or overriding views, subject to overlay_policy" }
```

### STD-CLS-031 — Overlay policy enforcement
- **Clause:** A member declared `locked` in the target's `overlay_policy` MUST NOT be refined by extensions or overridden on child branches. A member declared `extend_only` MUST NOT be overridden, but MAY receive additive refinements (for example extra validations). Violations MUST fail with `TEN.OVERRIDE_LOCKED`.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-0800…0809
- **Satisfies:** FR-TEN-033, FR-RULE-023
- **Notes:** Since 1.0-rc2 (DEC-067): `overlay_policy` maps member names (and `views`) to `overridable`, `extend_only` or `locked`, collected along the linearization; a refinement of an `extend_only` member may only narrow `constraints` or add `validations`, every other aspect (`type`, `default`, `required`, `label`, `description`) is an override; an extension's `views` under a locked `views` member are rejected. The check runs in the effective definition, so it applies to extensions on any branch, including the overlays of child branches, at the commit that writes them.

## 5. Relationships

### STD-CLS-040 — Relationship semantics
- **Clause:** A relationship is declared on a reference or list-of-reference field (`DAT-FieldDecl.relationship`). The implementation MUST:
  1. enforce cardinality on commit;
  2. maintain the inverse for queries and traversal;
  3. enforce `on_end` rules;
  4. for composition, end owned objects when the owner ends.

  When `attributes_class` is declared, each link MUST be an object of that class (Definition kind), with its own versions and valid time, referencing both ends.

  The members of `relationship` are (DEC-040): `target` (class); `cardinality`, one of `one_to_one` and `many_to_one` on a reference field, `one_to_many` and `many_to_many` on a list of references; `inverse` (member name used to traverse from the target); `ownership`, `association` (default) or `composition`; `on_end`, `restrict` (default), `cascade` or `detach`; `attributes_class`. The rules apply to live objects (whose current version is not a tombstone) within the commit:
  - for `one_to_one` and `one_to_many`, a target MAY be referred to through the field by at most one live object, otherwise `MODEL.CARDINALITY_VIOLATED`;
  - when a target ends, a live object referring to it fails the commit with `MODEL.REFERENCE_RESTRICTED` under `restrict`, ends at the same date under `cascade`, and under `detach` receives a new version without the reference from that date;
  - when an owner ends, the targets of its `composition` fields end at the same date;
  - with `attributes_class`, the field holds references to link objects, whose `source` field refers to the owner and whose `target` field refers to the other end; traversal passes through the links.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-0810…0839
- **Satisfies:** FR-MODEL-061, FR-MODEL-062
- **Notes:** —

### STD-CLS-041 — Referential integrity at valid time
- **Clause:** On commit, every reference in a Definition version with period `[f, t)` MUST resolve on the same branch to a target that is not ended for the whole period `[f, t)` as known at the commit. Ledger entries' references MUST resolve at the entry's valid time. Violations MUST fail with `MODEL.REFERENCE_INVALID`. A reference resolves to the object whose class and current slug the canonical URI names (STD-ADDR-001) in the branch state after the commit, including objects created in the same commit. "Not ended for the whole period" means that the target's valid-time segments cover `[f, t)` without a gap. A `target_class` constraint requires the target's class to have the named class in its linearization.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-0840…0859
- **Satisfies:** FR-MODEL-063
- **Notes:** A later retroactive ending of a target does not invalidate committed versions. It is reported by impact analysis instead. Since 1.0-rc9 (DEC-101, finding L-9): the references of a ledger entry include those in its ledger key: a ledger-key field of type `reference` MUST resolve at the entry's valid time like a reference in its body (`MODEL.REFERENCE_INVALID`). The further checks of a key that names a node of a hierarchy are those of STD-KIND-031.

## 6. Schema evolution

### STD-CLS-050 — Change classification
- **Clause:** Every class change MUST be classified as follows. The classification MUST be computed by the implementation, not declared by the author.
  - `additive`: new optional fields, new ports, new states, label or description changes, or narrowing of constraints that all stored current versions satisfy;
  - `lens_required`: renames, type conversions, splits, joins, moves, or state renames and removals;
  - `breaking`: any change for which no total lens exists.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-0860…0879, VER-CONF-6600…6614
- **Satisfies:** FR-MODEL-081
- **Notes:** Narrowing a constraint that current data violates is `breaking` until the data is migrated.

  Since 1.0-rc8 (DEC-092):
  - **Changes.** A class change is made by the adapter operation `change_class`, which takes the new declaration with `schema_version` incremented by one and optionally a lens. Loading genesis declarations is not a class change.
  - **Computation.** The classification compares the effective fields and the ports of both versions and reports each change with its own classification:
    - `additive`: a new optional field, or a new required field with a default; a new port; a label or description; a constraint change that all stored current versions satisfy;
    - `lens_required`: a new required field without a default, a removed field, or a changed type; a constraint change that stored current versions violate but satisfy once the lens maps them (renamed enum values, for example);
    - `breaking`: a constraint change that stored current versions violate, mapped by the lens if one is given (with their count); a removed or changed port; a changed kind, parent, namespace or abstractness; another changed member; and any change whose lens fails the totality check (STD-CLS-062).

    The change is classified by its highest item.
  - **Outcome.** An `additive` change takes effect. A `lens_required` change takes effect with a total lens and fails with `MODEL.LENS_REQUIRED` without one. A `breaking` change fails with `MODEL.MIGRATION_REQUIRED`, reporting its items.
  - **Pure form.** `classify_change {from, to, stored, lens}` computes the classification over the classes' own fields.

  Since 1.0-rc11 (DEC-107): when a class changes with the upgrade of a Buk, the change is classified against the installed declaration when the upgrade is staged, on the data of the target, and again when the change set is merged; it takes effect with that merge and not before (STD-PKG-030). The plan of the upgrade carries the classification of each change. A declaration that is the current one of the class is not a class change, and neither is a declaration at a schema version below the current one (an earlier version of the Buk installed after a revert, STD-PKG-031): the class stays at its schema version. A changed declaration states the current schema version plus one.

  Since 1.0-rc12 (DEC-117):
  - **Declarations belong to the VAE** (findings LN-1, PK-7, FG-8; DEC-109 item 1). A class name is unique in a VAE, and the declaration of a class, its schema version and its schema steps are those of the VAE, not of a branch: a class change takes effect on every branch at once, whatever branch the operation names. A class change MUST therefore be classified on the stored current versions of the branch it names and of every `main` and `release` branch, and its totality check (STD-CLS-062) samples the same versions. Which classes are usable on a branch is decided by the installation records of that branch (STD-PKG-020), not by the declarations.
  - **Subclasses** (finding LN-2). A change of the effective fields of a class is a change of every subclass that inherits them. Each such subclass MUST take one schema step in the same class change, with the lens of the change, and its stored current versions MUST take part in the classification and in the totality check; the change is classified by the highest item over the class and these subclasses. The declaration of the subclass is not given: the implementation raises its schema version by one. The result lists the steps as `subclasses` (`{class, from, to, classification, totality?}`). A subclass whose effective fields do not change keeps its schema version.
  - **Loading declarations** (finding LN-9). Loading a declaration with a higher schema version than the current one (`load_genesis` of the adapter, the bootstrap of an implementation) is not a class change: it records no schema step, so versions stored before it are read as they are stored. A load MUST NOT lower the schema version of a class (`MODEL.INVALID_VALUE`).
  - **Ports** (finding LV-9). A port that gains parameters which a call may leave out — optional ones, or required ones with a default — is changed additively (`port_params_added`, with the names); a removed or changed parameter, a new required parameter without a default and any other change of a port stay `breaking`. Every change of a declaration, additive ones included, states the next schema version.

  Since 1.0-rc13 (DEC-126; DEC-124 item 1a and item 2, finding LV-16 of PH-3 step 4):
  - **Annotations of a port.** A change of a port that changes only its `ui` (STD-CLS-003) or its `description` is the change `annotation` of the port and is `additive`: it needs no lens, no migration and no major version, and the callers of the port are not affected. Together with another changed member the port is classified by that member: with added optional parameters `port_params_added` (additive), otherwise `port_changed` (breaking).
  - **What stays breaking.** A removed port, a removed or newly required parameter, and a change of the kind, the permission, the guards or the implementation of a port are breaking as before: an upgrade that carries one is a major version (STD-PKG-030). Retiring a port over a period of notice belongs with the deprecation of packages (STD-PKG-041, an optional part) and is not defined in BPA 1.0; until then a Buk keeps the port and lets it forward.

### STD-CLS-060 — Lens language
- **Clause:** A lens MUST be an object of class `Lens` with a `from` and `to` schema version and an ordered list of operations from the table below, plus an optional L2 residual function for each direction. Each operation defines a forward and a backward mapping. Operations marked one-way make the lens one-way.

  | Operation | Parameters | Forward | Backward |
  |---|---|---|---|
  | `rename` | from, to | move the value | move back |
  | `split` | from, to[], expr | compute parts | join parts (expr) |
  | `join` | from[], to, expr | combine | split (expr) |
  | `convert` | field, from_type, to_type, forward_expr, backward_expr | apply the forward expression | apply the backward expression |
  | `default` | field, value | set when absent | drop if equal to the default |
  | `nest` | fields[], into | move into a composite | flatten |
  | `unnest` | from, fields[] | flatten | nest |
  | `map_enum` | field, mapping | map values | inverse mapping (must be injective, else one-way) |
  | `drop_with_archive` | field | move into `_archived.<field>` | restore from the archive |
- **Grammar / Schema:** `DAT-Lens`
- **Conformance vectors:** VER-CONF-0880…0919
- **Satisfies:** FR-MODEL-082, FR-MODEL-083
- **Notes:** `drop_with_archive` keeps round trips total.

  Since 1.0-rc8 (DEC-092):
  - **Parameters.**
    - `split` has `forward`, one L1 expression per part, and `backward`, one expression that joins them.
    - `join` has `forward`, one expression, and `backward`, one expression per part.
    - Expressions read the body as `params`, typed by the source schema version forward and by the target version backward.
  - **Archive.** `drop_with_archive` keeps the value in the body member `_archived`, which every class accepts.
  - **One-way lenses.** A `map_enum` mapping that is not injective requires `one_way` with `one_way_reason`.
  - **Scope.** L2 residual functions are not available in 1.0-rc8 (`LOGIC.NOT_AVAILABLE`).
  - **Pure form.** `apply_lens {lens, from, to, body, direction}` applies one lens.

  Since 1.0-rc11 (DEC-107): a Buk ships a lens as an `object` item of the class `Lens` and names it in the `migration` item of the step (STD-PKG-003). A one-way lens makes the upgrade that ships it irreversible: its plan states `reversible: false` and its revert is refused with `MODEL.LENS_REQUIRED` (STD-PKG-031).

```yaml
DAT-Lens:
  class: { type: reference, required: true, description: "class URI" }
  from: { type: integer, required: true, description: "source schema version" }
  to: { type: integer, required: true, description: "target schema version (from + 1)" }
  ops: { type: list, required: true, description: "ordered operations" }
  residual_forward: { type: reference, required: false, description: "L2 function for cases not covered" }
  residual_backward: { type: reference, required: false, description: "L2 function" }
  one_way: { type: boolean, required: false, description: "true if backward is not total" }
  one_way_reason: { type: text, required: false, description: "required when one_way" }
```

### STD-CLS-061 — Lens application
- **Clause:** Reading a version stored at schema version `s` in schema version `t` MUST apply the lenses `s→s+1→…→t` forward (or backward for `t < s`). The result MUST NOT be stored. Lens application MUST be deterministic. Every read of a body MUST give it in the current schema version of its class unless the read names another one: single and range reads, the resolution of a URI, lists and queries with their filters, their order and the indexes that serve them, view payloads, the reads of a process, and `this` and `old` of a rule.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-0920…0939, VER-CONF-6911…6914
- **Satisfies:** FR-MODEL-083, FR-MODEL-084, FR-MODEL-085
- **Notes:** Since 1.0-rc8 (DEC-092):
  - **Reads.** A read returns the body in the class's current schema version unless `schema_version` names another. A step of the chain made by an additive change has no lens: forward it keeps the body, backward it drops the fields the older version does not declare. Backward through a one-way lens fails with `MODEL.LENS_REQUIRED`.
  - **Writes.** A change with `schema_version` older than the current one is lensed forward before it is stored. An update's patch applies to its base seen in that version, which needs the backward lenses.
  - **Updates and merges.** An update applies to its base in the current version. A merge aligns base, source and target to the current version before it compares them.

  Since 1.0-rc11 (DEC-107): the schema version of a class is never lowered, also not by the revert of the upgrade that raised it (STD-PKG-031): versions written after the step stay stored in the later schema version and are read in the earlier one through the lens, backward. Backward across a step without a lens (an `additive` step) the fields the step added are left out of the result. A lens stays in force for reading after the `Lens` object that declared it has ended on the branch: the step of a class keeps the lens it was made with.

  Since 1.0-rc12 (DEC-117):
  - **Every read** (findings LN-3, DM-5; DEC-109 item 2). The reads the clause names are, in the adapter and the protocol: `read`, `read_range`, `resolve`, the targets of `follow`, `query` and `search.query` (the criteria, `order_by` and the returned bodies are those of the lensed body, so a query on a field that a step added finds the versions stored before the step with the value the lens gives them), `get`, `list` and `query` of UBTP (STD-PROTO-011), `read.get`, `read.timeline` and `ref()` in a process, the base that `commit.update` and a port guard see, `this` of a cascade (STD-LGS-020), of a decision (STD-LGS-031) and of a query criterion, and `old` of a validation. A field index is an index over the lensed body: a schema step is followed by the re-indexing of the class, and until it is complete a query MUST NOT answer from the index. `history` and `diff` report operations and stored versions and are not lensed.
  - **A version of the schema asked for.** `schema_version` is a selector of `read`, of `read_range` and of the `get` of UBTP (finding DM-9): the body is given in that schema version, the stored one included, and the result names it. A value that is not a schema version the class has had is refused with `MODEL.INVALID_VALUE`.
  - **Changes** (finding LN-5). A change MUST NOT name a `schema_version` above the current one of its class, or below 1: it is refused with `MODEL.INVALID_VALUE`, the details giving `schema_version` and `current`.
  - **Ends** (finding LN-4). An `end` writes a tombstone under the current schema version; the body it keeps is the body of its base in the current schema version, not the stored body of the base.
  - **Logic of an earlier version** (open point of 1.0-rc11, STD-PKG-031). A process that runs a port of a class reads and writes the classes of the Buk that supplied the class in the schema versions the installation record of that Buk states on the branch (`classes`, STD-PKG-020). For an installed version these are the current ones. After the revert of an upgrade the record states the earlier versions, so the logic of the earlier version runs unchanged: its reads are lensed backward and its writes forward, as those of a client of the earlier version.
  - **Archives** (finding LN-6). An exported archive (STD-PROOF-030) carries the schema steps of every class with their lenses beside the declarations, so that an imported archive reads its versions as the exporting VAE does.

### STD-CLS-062 — Lens totality check
- **Clause:** Before a class change with a lens becomes effective on a protected branch, the implementation MUST verify round trips `backward(forward(x)) = x` for generated values of every affected field type, and for a sample of stored current versions (at least the lesser of 10,000 and all). It MUST report failures with sample values.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-0940…0949
- **Satisfies:** FR-MODEL-086
- **Notes:** Since 1.0-rc8 (DEC-092):
  - **Values.** The generated values vary each field the lens touches over values of its type that its constraints allow; the other required fields take their first value. Stored current versions are sampled in object order.
  - **Checks.** Each value must map forward to a body that conforms to the target version and, unless the lens is one-way, map back to itself.
  - **Report.** It has `total`, the numbers of generated and stored values, and up to ten failures with the value, the reason (`forward_invalid`, `round_trip` or `error`) and the mapped bodies. `change_class` runs the check for every change with a lens, whatever the branch, and a failure makes the change `breaking`.
  - **Pure form.** `check_lens {lens, from, to, stored}` runs the check.

  Since 1.0-rc11 (DEC-107): for a class change shipped with a Buk the totality check runs when the upgrade is staged, in the sandbox copy of the target, and a lens that is not total refuses the staging (`PKG.VALIDATION_FAILED` with the finding `MODEL.MIGRATION_REQUIRED`). Verification of the Buk runs the same check in a clean VAE over the previous version (STD-PKG-050), where only the seed data of that version is stored; the check at staging is the one that sees the data of the installation.

  Since 1.0-rc12 (DEC-117, finding LN-10): a check that checked nothing does not pass. When no value could be generated and no stored version was sampled, the report has `total: false` and `unchecked: true`, and the change is `breaking` like any other change whose lens is not shown total. Values are generated for the types `text`, `integer`, `decimal`, `boolean`, `date`, `time`, `instant`, `duration`, `period`, `money`, `enum`, `json`, `reference`, `list` and `map`; a required field of another type (a quantity, a composite, a document, a blob or a custom value type) is listed in `ungenerated` and leaves the check to the stored versions. The stored versions are those of the branch named and of the protected lines (STD-CLS-050), and for a class with subclasses that take the step, each subclass is checked with its own fields.

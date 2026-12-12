---
id: UBS-STD-01
title: BPA Standard — Foundations (FND)
status: draft
phase: PH-0
depends_on: [UBS-STD-00]
---

# BPA Standard — Foundations (FND)

## 1. Canonical encoding

### STD-FND-001 — Canonical JSON
- **Clause:** Every value that is hashed, signed or compared for equality across implementations MUST be serialised with the JSON Canonicalization Scheme (RFC 8785): UTF-8, sorted keys by UTF-16 code units, no insignificant whitespace, and ECMAScript number formatting.
- **Grammar / Schema:** RFC 8785
- **Conformance vectors:** VER-CONF-0001…0020
- **Satisfies:** FR-PROOF-011, CST-012
- **Notes:** Numbers in canonical JSON are used only for integers within ±2^53. Exact decimals are strings (STD-FND-022).

### STD-FND-002 — No floating point in canonical data
- **Clause:** Canonical data MUST NOT contain JSON numbers with a fraction or exponent. Values of types `decimal`, `money` and `quantity` MUST be encoded as strings (STD-FND-022). Integers outside ±(2^53 − 1) MUST be encoded as decimal strings.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-0021…0030
- **Satisfies:** FR-MODEL-042, NR-DET-002
- **Notes:** This removes number-formatting differences between languages.

### STD-FND-003 — Unicode normalisation
- **Clause:** Text values MUST be stored in Unicode Normalization Form C (NFC). Implementations MUST normalise text input to NFC before validation, hashing and comparison.
- **Grammar / Schema:** Unicode Standard Annex #15
- **Conformance vectors:** VER-CONF-0031…0035
- **Satisfies:** NR-DET-002
- **Notes:** Visually identical strings then hash identically.

## 2. Hashing and content identifiers

### STD-FND-010 — Content identifier format
- **Clause:** A content identifier MUST be the string `<alg>:<hex>`:
  - `<alg>` is a registered algorithm identifier. Version 1.0 registers only `sha256`.
  - `<hex>` is the lowercase hexadecimal digest of the canonical bytes of the content.
- **Grammar / Schema:**
  ```
  content-id = alg ":" 1*HEXDIG-LOWER
  alg        = "sha256"            ; extensible by registry (STD-CONF-*)
  ```
- **Conformance vectors:** VER-CONF-0040…0049
- **Satisfies:** FR-PROOF-012
- **Notes:** The algorithm prefix provides agility for future algorithm changes.

### STD-FND-011 — Domain separation
- **Clause:** Hash inputs MUST be prefixed with a domain tag so that different structures can never collide. The tag is an ASCII string followed by a 0x00 byte:
  - `ubos.chunk.v1`, `ubos.version.v1`, `ubos.entry.v1`, `ubos.commit.v1`;
  - `ubos.tree.leaf.v1`, `ubos.tree.node.v1`;
  - `ubos.seal.v1`, `ubos.pack.v1`, `ubos.field-commit.v1`.
- **Grammar / Schema:** `hash_input = domain_tag 0x00 canonical_bytes`
- **Conformance vectors:** VER-CONF-0050…0059
- **Satisfies:** FR-PROOF-012, FR-PROOF-031
- **Notes:** It prevents cross-structure second-preimage attacks on Merkle trees.

## 3. Identifiers

### STD-FND-015 — Object identifiers
- **Clause:** Every object MUST have an `object_id`: a UUID version 7 assigned at creation. Implementations MUST accept any valid UUID on import and MUST NOT reassign an existing `object_id`.
- **Grammar / Schema:** RFC 9562
- **Conformance vectors:** VER-CONF-0060…0064
- **Satisfies:** FR-MODEL-014
- **Notes:** Version 7 gives time-ordered IDs that are friendly to indexes.

### STD-FND-016 — Slugs and names
- **Clause:** Slugs, branch-name segments, tag names, tenant IDs and VAE IDs MUST match the following grammar. Class names MUST be PascalCase ASCII. Field, port and property names MUST be snake_case ASCII.
- **Grammar / Schema:**
  ```
  slug        = lower-alnum *62( lower-alnum / "-" / "_" )     ; 1..63 chars
  lower-alnum = %x61-7A / DIGIT
  class-name  = UPPER *63( ALPHA / DIGIT )
  member-name = lower *63( lower / DIGIT / "_" )
  namespace   = slug *( "." slug )
  ```
- **Conformance vectors:** VER-CONF-0065…0079
- **Satisfies:** FR-MODEL-013, FR-VER-023
- **Notes:** Dots are reserved for namespaces and URI authorities.

## 4. Value types

### STD-FND-020 — The value-type set
- **Clause:** A conforming implementation MUST support exactly the value types in the table below, with the canonical representations given. Unknown types MUST be rejected.

  | Type | Canonical JSON | Constraints available |
  |---|---|---|
  | `text` | string (NFC) | `min_length`, `max_length`, `pattern` |
  | `integer` | number (≤ 2^53−1 in magnitude) or decimal string beyond that | `min`, `max` |
  | `decimal` | string, STD-FND-022 | `scale`, `precision`, `min`, `max`, `rounding` |
  | `money` | object `{"amount": decimal-string, "currency": ISO-4217}` | `scale` (default: the currency's minor unit), `min`, `max`, `currencies` |
  | `quantity` | object `{"value": decimal-string, "unit": unit-code}` | `units`, `min`, `max` |
  | `boolean` | `true` / `false` | — |
  | `date` | string `YYYY-MM-DD` (proleptic Gregorian) | `min`, `max` |
  | `time` | string `hh:mm:ss[.ffffff]` | — |
  | `instant` | string RFC 3339 in UTC with `Z` and microseconds | `min`, `max` |
  | `period` | object `{"from": date-or-instant, "to": date-or-instant or null}` (half-open) | `granularity` |
  | `duration` | string ISO 8601 duration | `min`, `max` |
  | `enum` | string (one of the declared values) | `allowed_values` |
  | `reference` | string canonical URI without selectors (STD-ADDR) | `target_class`, `on_end` |
  | `composite` | object with declared members | per member |
  | `list` | array | `min_items`, `max_items`, `item_type`, `key` (for keyed lists) |
  | `map` | object with string keys | `key_pattern`, `value_type` |
  | `document` | object of the rich-text schema (STD-FND-025) | `max_size` |
  | `blob` | object `{"content_id", "size", "media_type", "name"}` | `media_types`, `max_size` |
  | `json` | any JSON value (canonicalised) | `max_size` |

- **Grammar / Schema:** see the table
- **Conformance vectors:** VER-CONF-0080…0149
- **Satisfies:** FR-MODEL-041, FR-MODEL-043
- **Notes:** Custom value types (STD-FND-026) are compositions of these types.

### STD-FND-021 — Absent versus null
- **Clause:** In any stored object representation, an absent member MUST mean "not set at this layer", and the JSON value `null` MUST mean "explicitly cleared". An implementation MUST preserve the distinction through storage, merge, overlay resolution and export.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-0150…0159
- **Satisfies:** FR-MODEL-044
- **Notes:** The effective value of an absent member is resolved by inheritance, overlays or defaults.

### STD-FND-022 — Decimal strings and arithmetic
- **Clause:** Decimal strings MUST match the grammar below, with no exponent and no leading `+`. Canonical form has no leading zeros except a single `0` before the point and no negative zero; with a declared scale it has exactly that many fraction digits (no point for scale 0), and without one it has no trailing fraction zeros (DEC-032). Arithmetic on decimals MUST be exact, and results MUST be rounded only when assigned to a field with a declared scale, using the field's rounding mode. Division MUST specify a scale and rounding mode, or be rejected at type-check time.
- **Grammar / Schema:**
  ```
  decimal = ["-"] int-part ["." 1*DIGIT]
  int-part = "0" / (%x31-39 *DIGIT)
  rounding = "half_even" / "half_up" / "down" / "up" / "ceiling" / "floor"
  ```
- **Conformance vectors:** VER-CONF-0160…0199
- **Satisfies:** FR-MODEL-042, FR-LOGIC-075
- **Notes:** The default rounding mode is `half_even`.

### STD-FND-023 — Money semantics
- **Clause:** Arithmetic between `money` values of different currencies MUST fail with `MODEL.CURRENCY_MISMATCH`, unless it goes through an explicit conversion function that references an FX-rate object version. The default scale of a currency MUST be its ISO 4217 minor unit.
- **Grammar / Schema:** ISO 4217
- **Conformance vectors:** VER-CONF-0200…0214
- **Satisfies:** FR-QRY-042, FR-LEDG-053, FR-LOC-021
- **Notes:** Since 1.0-rc9 (DEC-101, finding L-3): the currencies and their minor units are those of ISO 4217:2015 as amended by the maintenance agency's list one (current currencies and funds) in force on 2026-01-01; a code outside the list is `MODEL.INVALID_VALUE`. The explicit conversion is `convert` (STD-EXPR-005) or the conversion of STD-KIND-029, and an FX-rate object is an object of the class `FxRate`. The vectors use ten currencies of the list (the reference model holds only these); the full table is checked against the published list before 1.0 is released.

### STD-FND-024 — Time values
- **Clause:** Instants MUST be stored in UTC with microsecond precision. Dates MUST carry no time zone. Conversions between local times and instants MUST use a named IANA time zone and the tz database version recorded in the execution journal. Non-existent local times (spring forward) MUST resolve to the first instant after the gap, that is, the transition instant (DEC-032). Repeated local times (fall back) MUST resolve to the earlier instant, unless a disambiguation is given.
- **Grammar / Schema:** RFC 3339, IANA tz
- **Conformance vectors:** VER-CONF-0215…0239
- **Satisfies:** FR-LOC-031, FR-LOC-032, FR-TIME-023
- **Notes:** Recording the tz version makes schedule replay deterministic.

### STD-FND-025 — Rich-text document schema
- **Clause:** Values of type `document` MUST conform to the BPA rich-text schema, a tree of blocks with inline marks and bindings:
  - block kinds: `paragraph`, `heading`, `list`, `list_item`, `table`, `row`, `cell`, `quote`, `code`, `image`, `section`, `clause_ref`, `binding`, `logic_block`, `page_break`;
  - inline marks: `bold`, `italic`, `underline`, `strike`, `link`, `comment_ref`;
  - text leaves have the kind `text` and no children (DEC-032).

  Unknown node kinds MUST be rejected.
- **Grammar / Schema:** `DAT-DocumentNode` below
- **Conformance vectors:** VER-CONF-0240…0259
- **Satisfies:** FR-OFFICE-011, FR-OFFICE-013
- **Notes:** A closed schema makes deterministic rendering (FR-OFFICE-013) possible.

```yaml
DAT-DocumentNode:
  kind: { type: enum, required: true, description: "block or inline node kind" }
  attrs: { type: map, required: false, description: "kind-specific attributes (level, href, clause URI, binding path, logic URI)" }
  text: { type: text, required: false, description: "text content for text leaves" }
  marks: { type: list, required: false, description: "inline marks applied to the text" }
  children: { type: list, required: false, description: "child nodes (DAT-DocumentNode)" }
```

### STD-FND-026 — Custom value types
- **Clause:** A custom value type MUST declare a base type from STD-FND-020, constraints, an optional L1 validation expression, an optional normaliser (an L1 expression from base to base) and a display format. Stored values MUST be normalised before validation and hashing. The normaliser and the validation expression see the value as the variable `value`. A value is first put in the canonical form of the base type, then normalised, then checked against the constraints and the validation expression (`MODEL.CONSTRAINT_VIOLATED`); a validation that is `null` is not violated (STD-EXPR-003). The base is a scalar type (not `composite`, `list`, `map`, `document`, `blob` or `json`), and the name is a class name not used by another value type (DEC-043).
- **Grammar / Schema:** `DAT-ValueTypeDecl`
- **Conformance vectors:** VER-CONF-0260…0269
- **Satisfies:** FR-MODEL-046
- **Notes:** For example, `ISIN` is text, upper-cased by its normaliser, with a checksum validation.

```yaml
DAT-ValueTypeDecl:
  name: { type: text, required: true, description: "PascalCase name, namespaced" }
  base: { type: enum, required: true, description: "a STD-FND-020 type" }
  constraints: { type: map, required: false, description: "constraints of the base type" }
  validate: { type: text, required: false, description: "L1 expression returning boolean" }
  normalize: { type: text, required: false, description: "L1 expression returning the normalised value" }
  display: { type: text, required: false, description: "format pattern" }
  description: { type: text, required: true, description: "documentation" }
```

### STD-FND-027 — Data classification values
- **Clause:** Every field MUST have an effective classification from the ordered set `public` < `internal` < `confidential` < `personal` < `sensitive_personal`. A clearance for a level covers all lower levels, except that `personal` and `sensitive_personal` clearances MUST be granted explicitly.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-0270…0279
- **Satisfies:** FR-MODEL-047, NR-PRIV-003
- **Notes:** The default is `internal` (NR-PRIV-006).

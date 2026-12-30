# 02 — The model

The model of a Buk is the list of its **classes** in `model/*.yaml`. A class declares the
**fields** of its objects, the **keys** that make them unique, the **validations** every
version must satisfy, the **relations** to other classes and the **ports** — the
operations people, workflows and other systems call. The kernel checks every commit
against the model; no logic has to repeat those checks.

Example: [`examples/a-catalog/model/catalog.yaml`](examples/a-catalog/model/catalog.yaml).

## 1. A class

<!-- quote: examples/a-catalog/model/catalog.yaml -->
```yaml
classes:
  - name: Supplier
    label: Supplier
    description: A company the organisation buys products from
    namespace: ref.catalog
    parent: DataObject
    kind: definition
    schema_version: 1
    keys: [[code]]
    classification_default: internal
    fields:
      - {name: code, label: Code, description: "The supplier code, unique", type: text, required: true, constraints: {pattern: "[A-Z]{3}-[0-9]{3}"}}
      - {name: name, label: Name, description: Name of the company, type: text, required: true, constraints: {min_length: 1, max_length: 80}}
```

<a id="kw-model-class"></a>
### Members of a class declaration

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `name` | text | yes | — | the class name, PascalCase: `[A-Z][A-Za-z0-9]{0,63}`. Unique in the VAE: prefix it when another Buk could use the same word |
| `namespace` | text | yes | — | a namespace of the Buk (`forge.toml`, `namespaces`) or one below it |
| `kind` | text | yes | — | the state kind, see below |
| `parent` | text | yes | — | the class it extends: `DataObject` for business data, or a class of the same Buk or of a Buk it depends on. The fields, ports and validations of the parent are inherited |
| `label` | text | yes | — | the name shown to people |
| `description` | text | yes | — | what an object of the class is |
| `schema_version` | integer | yes | — | starts at 1; raised by one with every change of the declaration ([chapter 09](09-upgrades.md)) |
| `fields` | list | yes | — | the field declarations (section 2); `[]` when the class adds none |
| `keys` | list of lists | no | none | unique keys: each key is a list of field names. `keys: [[code]]` — no two objects of the class (and its subclasses) have the same `code`; `keys: [[employee, leave_type]]` — the pair is unique. A commit that breaks a key fails with `MODEL.KEY_CONFLICT`. Key fields are indexed |
| `validations` | list | no | none | rules every version satisfies (section 4) |
| `ports` | list | no | none | the ports (section 6) |
| `lifecycle` | text | no | none | the canonical URI of a `Lifecycle` object ([chapter 03](03-lifecycles.md)): `ubos://acme/Lifecycle/ref-ticket`. A class with a lifecycle declares no field named `state` |
| `abstract` | boolean | no | false | no object is created of the class itself, only of its subclasses (`MODEL.ABSTRACT_INSTANTIATION`) |
| `write_policy` | text | no | see below | whether objects on a protected branch change by direct commits or by approved change sets |
| `valid_time` | text | no | `date` | the granularity of the valid time of the objects |
| `classification_default` | text | no | `internal` | the classification of the fields that state none (section 2) |
| `ledger` | map | for `kind: ledger` | — | the ledger declaration (section 7) |
| `projections` | list | no | none | balance projections of a ledger class (section 7) |
| `overlay_policy` | map | no | none | what an extension of another namespace may change, per member (section 8) |
| `traits` | list of text | no | none | the traits the class takes, in order (section 8) |
| `trait` | boolean | no | false | the declaration is a trait, not a class (section 8) |
| `applies_to` | list of text | for a trait | — | the classes a trait may be taken by (section 8) |

A declaration is refused when a required member is absent (`MODEL.DECLARATION_INCOMPLETE`),
a name has the wrong form (`MODEL.INVALID_NAME`), a field or a port is declared twice, or a
value is not one of those listed here (`MODEL.INVALID_VALUE`). The kernel keeps an unknown
member of a class and never reads it; `forge check` reports it as the error
`class_member_unknown` — a typing mistake in a key (`validation:` for `validations:`)
would otherwise leave the rules under it without force (DEC-148).

<a id="kw-model-class-kind"></a>
### `kind`

| Value | Meaning |
|---|---|
| `definition` | ordinary business data: objects with versions, a valid time and a full history. The kind of nearly every class of a Buk |
| `ledger` | an append-only ledger: entries are appended, never changed, and corrected by reversal (section 7) |
| `inherit` | the kind of the parent class |
| `system` | objects only the platform writes; not for a Buk |
| `raw_document` | stored documents kept as received; not used by the examples of this reference |

<a id="kw-model-class-valid_time"></a>
### `valid_time`

| Value | Meaning |
|---|---|
| `date` | a version is valid from a day (the default). A seed states `valid: {from: "2026-01-01"}` |
| `instant` | a version is valid from an instant |

<a id="kw-model-class-write_policy"></a>
### `write_policy`

| Value | Meaning |
|---|---|
| `direct` | commits write the objects directly. The default for classes below `DataObject` and for ledgers |
| `change_set` | on `main`, `release` and `overlay` the objects change only by the merge of an approved change set (`VER.CHANGE_SET_REQUIRED` otherwise). The default for classes below `ConfigAsset` — the classes of `sheets/` (STD-VER-012) |

## 2. Fields

<a id="kw-model-field"></a>
### Members of a field declaration

The parameters of a port (section 6) are declared with the same members.

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `name` | text | yes | — | the member name, snake_case: `[a-z][a-z0-9_]{0,63}`, once per class |
| `type` | text | yes | — | a value type (section 3) |
| `label` | text | yes | — | the name shown to people |
| `description` | text | yes | — | what the value means |
| `required` | boolean | no | false | every version has a value; a commit without one fails with `MODEL.CONSTRAINT_VIOLATED` (`required field <name>`) |
| `constraints` | map | no | none | constraints of the value, by type (section 3) |
| `default` | any | no | none | **an annotation.** The kernel does not fill it in: an object created without the field has no value for it. Forge reports it in the generated types, and a generated form starts from it. To have a value, write it in the logic that creates the object |
| `classification` | text | no | `classification_default` of the class | how sensitive the value is, see below |
| `lookup` | text | no | `none` | accepted and checked; it changes no behaviour in BPA 1.0 |
| `relationship` | map | no | none | declares a relation on a reference field (section 5) |

<a id="kw-model-classification"></a>
### `classification`

In rising order: `public`, `internal`, `confidential`, `personal`, `sensitive_personal`.
`forge check` prints how many fields have each level. Two effects in BPA 1.0:

- an access policy ([chapter 04](04-access.md)) can read only fields classified `public` or `internal`;
- a refinement of an inherited field may raise the level, never lower it.

Classify names, addresses, e-mail addresses and the like `personal`.

<a id="kw-model-lookup"></a>
### `lookup`

`none` or `equality`. Any other value is refused with `MODEL.INVALID_VALUE`.

## 3. Value types and constraints

<a id="kw-model-type"></a>
### Value types

A value is written in YAML or JSON in the canonical form of its type (STD-FND-020…025).
A value in another form is refused with `MODEL.INVALID_VALUE`.

| Type | A value | Notes |
|---|---|---|
| `text` | `"Hammer"` | normalised to Unicode NFC |
| `integer` | `40` | a JSON integer; `true` is not an integer |
| `decimal` | `"0.25"` | **a string**, exact. With `scale` it is rounded and stored with that many decimals: `"0.2500"` |
| `money` | `{amount: "12.50", currency: USD}` | the amount is a decimal string, the currency an ISO 4217 code. Stored with the minor unit of the currency: `"30"` EUR becomes `"30.00"`. Amounts of different currencies do not add (`MODEL.CURRENCY_MISMATCH`) |
| `quantity` | `{value: "0.8", unit: kg}` | a decimal string and a unit |
| `boolean` | `true` | |
| `date` | `"2027-03-01"` | |
| `time` | `"09:30:00"` | a time of day |
| `instant` | `"2027-03-01T10:00:00.000000Z"` | UTC, six decimals of the second, `Z`. `"2027-03-01T10:00:00Z"` is **not** the canonical form |
| `period` | `{from: "2027-01-01", to: "2027-04-01"}` | half-open: `to` is the first day after the period; `to: null` is an open period |
| `duration` | `"P2D"`, `"PT1H30M"` | `P[nD][T[nH][nM][nS]]` |
| `enum` | `tool` | one of `allowed_values`, which the field must state |
| `reference` | `"ubos://acme/Supplier/acm-001"` | the canonical URI of an object: `ubos://<vae>/<Class>/<slug>`. It must resolve at commit (`MODEL.REFERENCE_INVALID`) |
| `composite` | `{length: 320, width: 110}` | a record with declared `members` |
| `list` | `[hand, steel]` | items of `item_type` |
| `map` | `{handle: wood}` | text keys, values of `value_type` |
| `document` | a tree of nodes | rich text (STD-FND-025) |
| `blob` | `{content_id, size, media_type, name}` | a stored file, named by its content identifier |
| `json` | anything | kept as given, not checked |

Links that the logic follows are usually stored as `text` holding an object identifier,
because logic addresses objects by identifier; a `reference` is for the pages that show a
link and for relations (see `Booking.room` and `Booking.room_id` in `buks/rooms`).

<a id="kw-model-constraint"></a>
### Constraints

A value that breaks a constraint fails with `MODEL.CONSTRAINT_VIOLATED`.

| Constraint | Applies to | Meaning |
|---|---|---|
| `min`, `max` | `integer`, `decimal`, `money`, `quantity`, `date`, `instant` | inclusive bounds. For `decimal`, `money` and `quantity` write them as strings: `min: "0"` |
| `min_length`, `max_length` | `text` | number of characters (code points) |
| `pattern` | `text` | a regular expression the whole text matches: `"[A-Z]{3}-[0-9]{3}"` |
| `scale` | `decimal`, `money` | number of decimals; the value is rounded to it. The default for `money` is the minor unit of the currency |
| `rounding` | `decimal`, `money` | rounding mode when `scale` rounds; default `half_even` |
| `precision` | `decimal` | the largest number of digits |
| `currencies` | `money` | the currency codes accepted: `[USD, EUR]` |
| `units` | `quantity` | the units accepted: `[kg, g]` |
| `allowed_values` | `enum` | the values: `[tool, part, service]`. Required for an `enum` |
| `granularity` | `period` | `instant` for a period of instants; otherwise the bounds are dates |
| `target_class` | `reference` | the class the target must be (or extend): `target_class: Supplier` |
| `item_type` | `list` | the type of the items, as `{type: …, constraints: …}`: `item_type: {type: text}` |
| `min_items`, `max_items` | `list` | number of items |
| `key` | `list` of composites | the member that is unique among the items |
| `value_type` | `map` | the type of the values, as `{type: …, constraints: …}` |
| `key_pattern` | `map` | a regular expression every key matches |
| `members` | `composite` | the members by name, each `{type, required, constraints}`. An undeclared member is refused |
| `media_types` | `blob` | the media types accepted |
| `max_size` | `blob`, `json` | the largest size in bytes |

<!-- quote: examples/a-catalog/model/catalog.yaml -->
```yaml
      - {name: price, label: Price, description: Sales price, type: money, required: true, constraints: {currencies: [USD, EUR], min: "0"}}
      - {name: margin, label: Margin, description: "Margin as a fraction, four decimals", type: decimal, constraints: {scale: 4, rounding: half_even, min: "0", max: "1"}}
      - {name: stock, label: Stock, description: Pieces in stock, type: integer, required: true, constraints: {min: 0}}
      - {name: weight, label: Weight, description: Shipping weight, type: quantity, constraints: {units: [kg, g]}}
```

<!-- quote: examples/a-catalog/model/catalog.yaml -->
```yaml
      - {name: tags, label: Tags, description: Free tags, type: list, constraints: {item_type: {type: text}, max_items: 5}}
      - {name: attributes, label: Attributes, description: Named technical attributes, type: map, constraints: {key_pattern: "[a-z_]+", value_type: {type: text}}}
      - name: dimensions
        label: Dimensions
        description: Size of the package in millimetres
        type: composite
        constraints:
          members:
            length: {type: integer, required: true, constraints: {min: 1}}
            width: {type: integer, required: true, constraints: {min: 1}}
            height: {type: integer}
```

## 4. Validations and the expression language

<a id="kw-model-validation"></a>
### Validations

A validation is a rule over one object that every commit of the object checks.

<!-- quote: examples/a-catalog/model/catalog.yaml -->
```yaml
    validations:
      - name: service_has_no_stock
        rule: 'this.category != "service" or this.stock == 0'
        severity: error
        message: "service_has_no_stock: a service is not kept in stock"
      - name: margin_stated
        rule: "this.margin is not null"
        severity: warning
        message: "margin_stated: a product should state its margin"
```

| Key | Type | Required | Meaning |
|---|---|---|---|
| `name` | text | yes | name of the rule, reported with a violation |
| `rule` | text | yes | an expression that is true for a valid object. `this` is the object as the commit leaves it, `old` the version it replaces |
| `severity` | text | yes | see below |
| `message` | text | no | the text reported. Start it with a stable business name (`service_has_no_stock: …`) so that tests and clients can tell the reasons apart |

<a id="kw-model-severity"></a>

| `severity` | Effect |
|---|---|
| `error` | the commit fails with `RULE.VALIDATION_FAILED`; `details.violations` lists the rules |
| `warning` | the commit succeeds; the violation is reported with its result |
| `info` | as `warning` |

A rule whose result is `null` — it reads a field that has no value — is **not** violated.
Write `this.margin is not null and this.margin > 0` when the absence must fail.

A validation sees one object. A rule over several objects (no two bookings overlap) is
written in the logic of the port that makes the change, as a query and a `fail`
([chapter 06](06-logic.md)), or as an invariant of a governance sheet ([chapter 05](05-approvals-and-workflows.md)).

### The expression language (L1)

Validations, guards, effects, the `approvers` of an approval rule, the `when` and `due`
of a workflow step, and every value in a logic program are expressions of one language
(STD-EXPR-001…005).

**What `forge check` checks of an expression, and what it does not.** Every expression
of the model, of the lifecycles and of the logic is parsed and type-checked by the parser
and the type checker of the kernel, with the fields of the class as the type of `this`
and the parameters of the port as the type of `params` (DEC-148): the `rule` of a
validation (`rule_invalid`), the guards of a port and of a transition (`guard_invalid`),
the expressions of a `set` effect (`effect_invalid`) and every expression of a logic
function (`type_error`). `this.stok` for `this.stock` is an error that names the class,
the rule and the position ([chapter 11](11-errors.md) §11.2). Not checked: the members
of a value whose type is not known — the result of an instruction or a `call`, a
parameter in logic, a field of type `json` — and the expressions of governance sheets,
workflows and schedules. What a mistake does at run time, where it is not found
before — it does not show as an error of its own:

| Where the mistake is | What happens at run time |
|---|---|
| a validation `rule` that does not parse or names a field the class does not have | every commit of an object of the class fails with `RULE.VALIDATION_FAILED` |
| a guard of a port or of a transition that does not evaluate | the guard fails: `FLOW.GUARD_FAILED` for every call |
| a `set` effect that does not evaluate or names an undeclared field | the transition fails with `FLOW.EFFECT_FAILED` |

So every validation, guard and effect needs a test that passes through it **and
succeeds** at least once ([chapter 08](08-tests.md)).

<a id="kw-expr-root"></a>
**Roots.**

| Root | Is | Available in |
|---|---|---|
| `this` | the object: `this.stock`, `this.price` | validations, guards, effects, approvers, port logic |
| `old` | the version a commit replaces | validations |
| `params` | the parameters of a port: `params.pieces`; the variables of a workflow | guards, effects, logic, workflow steps |
| `ctx` | the context: `ctx.principal` is the DID of the caller | guards, effects, logic ([chapter 06](06-logic.md) lists the members) |

In a guard and in a `set` effect, `ctx` holds only who acts — `ctx.principal`,
`ctx.principal_kind`, `ctx.role`, `ctx.channel`, `ctx.vae`, `ctx.branch_kind` — and **no
clock**: `today()` fails and `now()` is null there. Compare times in the logic of the
port, where both work.

<a id="kw-expr-keyword"></a>
**Operators and keywords.**

| Form | Meaning |
|---|---|
| `==` `!=` `<` `<=` `>` `>=` | comparison of values of one type |
| `+` `-` `*` `/` `%` | arithmetic. `integer` with `decimal` gives `decimal`; `/` needs a scale — use `div(a, b, scale)` |
| `and`, `or`, `not` | logic with three values: a comparison with `null` is `null` |
| `x in [a, b]` | `in`: membership in a list |
| `x is null`, `x is not null` | `is` with `null`: the only reliable test for absence |
| `x matches "[A-Z]+"` | `matches`: the whole text matches the pattern |
| `c ? a : b` | conditional; a `null` condition takes `b` |
| `x?.member` | `null` when `x` is `null` (plain `.` on `null` fails) |
| `true`, `false`, `null` | literals |
| `"text"`, `12`, `0.25`, `d'2027-03-01'`, `t'2027-03-01T10:00:00.000000Z'`, `12.50USD`, `[1, 2]`, `{"k": 1}` | literals: text in double quotes, integer, decimal, date, instant, money, list, map |

In YAML, put an expression in single quotes when it holds double quotes:
`rule: 'this.category != "service"'`.

<a id="kw-expr-function"></a>
**Functions.** A function with a `null` argument gives `null`, except `today`, `now`
and `period`.

| Function | Result |
|---|---|
| `len(s)` | number of characters of a text |
| `lower(s)`, `upper(s)`, `trim(s)` | the text in lower case, upper case, without surrounding spaces |
| `substr(s, start)`, `substr(s, start, length)` | part of a text, zero-based |
| `concat(a, b, …)` | texts joined; with lists, the lists joined |
| `contains(s, part)`, `contains(list, x)`, `contains(period, d)` | whether a text, a list or a period contains the value |
| `starts_with(s, p)`, `ends_with(s, p)` | boolean |
| `replace(s, from, to)` | every occurrence replaced |
| `pad_left(s, width, fill)` | padded on the left with one fill character |
| `format(template, a, …)` | `{0}`, `{1}` replaced by the canonical text of the arguments |
| `text(x)` | the canonical text of a scalar value |
| `abs(x)` | absolute value |
| `round(x, scale)`, `round(x, scale, mode)` | rounded, `half_even` by default; a money value stays money |
| `floor(x)`, `ceil(x)` | integer below, above |
| `div(a, b, scale)`, `div(a, b, scale, mode)` | division with an explicit scale; by zero: `LOGIC.DIVISION_BY_ZERO` |
| `min(a, b, …)`, `max(a, b, …)` | smallest, largest value |
| `clamp(x, lo, hi)` | `x` kept within the bounds |
| `decimal(x)` | the decimal of an integer or of a text in decimal form |
| `amount(m)`, `currency(m)` | the amount (decimal) and the currency code (text) of a money value |
| `money(amount, cur)` | a money value from a number and a currency code |
| `convert(m, cur, rate_ref)` | the money value in another currency by a stored exchange rate |
| `allocate(m, weights)` | a money value split in proportion to the weights without losing a minor unit |
| `today()` | the date of the clock (not in guards and `set` effects, see above) |
| `now()` | the instant of the clock (null in guards and `set` effects) |
| `date(y, m, d)`, `date(text)` | a date |
| `year(d)`, `month(d)`, `day(d)`, `weekday(d)` | parts of a date; `weekday` is ISO, Monday = 1 |
| `add_days(d, n)`, `add_months(d, n)` | a date moved; `add_months` clamps to the end of the month |
| `days_between(a, b)` | whole days from `a` to `b` |
| `start_of_month(d)`, `end_of_month(d)` | first and last day of the month |
| `to_zone(instant, tz)` | the local time in a time zone, as text |
| `is_business_day(d, cal)` | whether the day is a business day of a calendar (the URI of a `BusinessCalendar`) |
| `add_business_days(d, n, cal)` | the date `n` business days later |
| `next_business_day(d, cal)`, `previous_business_day(d, cal)` | the nearest business day after, before |
| `cutoff(d, time, tz, cal)` | the instant of a time of day on `d`, or on the next business day |
| `period(from, to)` | a period |
| `overlaps(p1, p2)` | whether two periods overlap |
| `distinct(list)` | the list without repeated items |
| `any(list, x -> cond)`, `all(list, x -> cond)` | whether some item, every item satisfies the condition |
| `count(list, x -> cond)` | the number of items that satisfy it; `count(list, x -> true)` is the length |
| `sum(list, x -> expr)` | the sum of the expression over the items |
| `filter(list, x -> cond)` | the items that satisfy the condition |
| `map(list, x -> expr)` | the list of the expression over the items |
| `first(list, x -> cond)` | the first item that satisfies the condition, or `null` |
| `sort_by(list, x -> expr)` | the list ordered by the expression |
| `ref(uri)` | the body of the object at a canonical URI (`IAM.NOT_FOUND` when there is none) |
| `exists(uri)` | whether the object exists |
| `decide(table, v1, …)` | the result of a decision table (STD-LGS-045) |
| `luhn_valid(s)`, `iso7064_mod97_10(s)`, `isin_valid(s)`, `lei_valid(s)`, `iban_valid(s)` | check digits of identifiers |

There is no function for the hour or the minute of an instant and none that divides a
duration; where a rule needs them, compare the canonical text of the instant
(`substr(text(params.start), 14, 2)`), as `buks/rooms/v1.0/logic/rooms.yaml` does.

## 5. Relations

A field of the type `reference` (or a list of references) may declare a relation: the
kernel then enforces the cardinality and what happens when the target ends.

<!-- quote: examples/a-catalog/model/catalog.yaml -->
```yaml
      - name: supplier
        label: Supplier
        description: The supplier of the product
        type: reference
        constraints: {target_class: Supplier}
        relationship: {target: Supplier, cardinality: many_to_one, ownership: association, on_end: restrict}
```

<a id="kw-model-relationship"></a>

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `target` | text | yes | — | the class at the other end |
| `cardinality` | text | yes | — | how many objects stand at each end (below) |
| `ownership` | text | no | `association` | whether the targets belong to the object |
| `on_end` | text | no | `restrict` | what happens to the object when a target ends |
| `inverse` | text | no | none | the member name under which the relation is followed from the target |

<a id="kw-model-relationship-value"></a>

| Member | Value | Meaning |
|---|---|---|
| `cardinality` | `many_to_one` | a reference field; many objects may name one target |
| | `one_to_one` | a reference field; a target is named by at most one object (`MODEL.CARDINALITY_VIOLATED`) |
| | `one_to_many` | a list of references; a target is in the list of at most one object |
| | `many_to_many` | a list of references |
| `ownership` | `association` | the two objects live independently |
| | `composition` | the targets are parts: when the owner ends, they end |
| `on_end` | `restrict` | a target that is still referred to cannot end (`MODEL.REFERENCE_RESTRICTED`) |
| | `cascade` | the object that refers to the target ends with it |
| | `detach` | the object gets a new version without the reference |

The cardinality must fit the type of the field: `one_to_one` and `many_to_one` on a
`reference`, `one_to_many` and `many_to_many` on a `list` whose `item_type` is a
reference. Standard: STD-CLS-040, STD-CLS-041.

## 6. Ports

A port is an operation of an object: a **query** reads and returns, a **command**
changes. Ports are what a client, a workflow step, a schedule or another port calls; the
user interface of the Server builds its actions and forms from the port declarations.

<!-- quote: examples/a-catalog/model/catalog.yaml -->
```yaml
      - name: restock
        description: Add pieces to the stock; the result is the new stock
        kind: command
        permission: catalog.stock
        impl: ref.catalog.logic#restock
        guards: ['this.category != "service"']
        params:
          - {name: pieces, label: Pieces, description: Number of pieces received, type: integer, required: true, constraints: {min: 1}}
          - {name: counted_on, label: Counted on, description: Day of the delivery, type: date}
        ui:
          defaults: {counted_on: today}
```

<a id="kw-model-port"></a>
### Members of a port declaration

An unknown member is refused (`MODEL.INVALID_VALUE`, `unknown port member`).

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `name` | text | yes | — | the port name, snake_case, once per class |
| `kind` | text | yes | — | `query` or `command` |
| `permission` | text | yes | — | the action a policy permits to let a principal call the port ([chapter 04](04-access.md)): any name, by convention `<buk>.<verb>` — `catalog.read`, `rooms.book`. Several ports may share one permission. `none` declares no action |
| `description` | text | yes | — | what the port does, for the person who calls it |
| `impl` | text | no | none | the logic that runs: `<asset>#<function>` — a function the logic asset exports ([chapter 06](06-logic.md)). `forge check` reports `port_impl_missing` when no asset of `logic/` exports it. A port without `impl` cannot be called (`MODEL.PORT_NOT_IMPLEMENTED`) |
| `params` | list | no | `[]` | the parameters, declared like fields (section 2). The logic reads them as `params.<name>` |
| `states` | list of text | no | every state | the lifecycle states in which the port is available; elsewhere a call fails with `FLOW.PORT_UNAVAILABLE` ([chapter 03](03-lifecycles.md)) |
| `transition` | text | no | none | the lifecycle transition the logic of the port may make with `commit.transition`. Only a command port names one. The port does not make the transition by itself ([chapter 03](03-lifecycles.md)) |
| `guards` | list of text | no | none | expressions over `this`, `params` and `ctx` that must all be true; otherwise the call fails with `FLOW.GUARD_FAILED`. A guard whose result is `null` fails |
| `result` | text | no | none | the name of the result type; documentation for the caller |
| `errors` | list of text | no | none | the registered error codes the port may answer (`RULE.VALIDATION_FAILED`); documentation for the caller |
| `idempotent` | boolean | no | false for a command | a second call with the same parameters changes nothing more. A query is always idempotent and cannot say otherwise |
| `emits` | list | no | none | the events the port emits |
| `ui` | map | no | none | presentation hints for generated user interfaces (below) |

<a id="kw-model-port-kind"></a>

| `kind` | Meaning |
|---|---|
| `query` | reads and returns a result; it writes nothing |
| `command` | may change objects; its changes are one commit, or nothing when it fails |

**What the kernel checks before the logic runs,** in this order: the object exists and
the caller may see it; the lifecycle state (`states`); the permission; the approval
rules and decisions of governance sheets ([chapter 05](05-approvals-and-workflows.md)); the guards. Then the logic.

**Parameters are not checked in BPA 1.0.** The kernel passes the parameters to the logic
as they were sent: a missing `required` parameter arrives as `null`, a value that breaks
a constraint (`pieces: 0` above) or has another type arrives unchanged, and undeclared
parameters are ignored. The declaration still matters — forms, generated types and the
type check of the logic use it — but the logic must check what it depends on, and what
it writes into a field is checked by the constraints of that field. What to write
instead is [P-3](12-pitfalls-and-limits.md#p-3).

> **Changes with BPA 1.0.1** (erratum finding 4, DEC-143): the kernel checks the
> parameters before guards and logic. A required parameter that is absent or null fails
> with `MODEL.CONSTRAINT_VIOLATED`, a value of another type with `MODEL.INVALID_VALUE`, a
> value that breaks a declared constraint with `MODEL.CONSTRAINT_VIOLATED`; undeclared
> parameters still pass. Write tests so that they hold under both: do not expect a
> particular error for a missing or ill-typed parameter.

> **Changes with BPA 1.0.1** (finding 3): the `label`, the `description` and the
> `default` of a parameter become annotations — changing them is no longer a breaking
> change of the port. Until then such a change is refused as breaking, and defaults are
> declared in `ui.defaults` ([P-27](12-pitfalls-and-limits.md#p-27), [chapter 09](09-upgrades.md)).

### `ui` annotations

`ui` tells a generated user interface how to offer the port. It changes nothing in the
kernel: a hidden port is still called by logic, workflows and clients, and still needs
its permission.

<a id="kw-model-port-ui"></a>

| Key | Type | Meaning |
|---|---|---|
| `hidden` | boolean | the port is not offered to people as an action. For ports only the logic or a workflow calls. Not an access rule |
| `label` | text | the name of the action in place of the port name |
| `defaults` | map | starting values of the form, by parameter name. A parameter that declares its own `default` keeps it |
| `widgets` | map | the input control of a parameter, by parameter name |
| `result` | map | the shape of the records a query returns, so that a list shows columns |
| `approval` | map | for a port that an approval rule governs: which ports stand for "reject" and "withdraw" in the inbox |

`hidden` and `label` are defined by the standard (STD-CLS-003) and checked by the kernel.
The other members are read by the user-interface service of the Server and its Web
client; another client may ignore them.

<a id="kw-model-port-ui-value"></a>
**Values.** In `defaults`, the word `today` for a parameter of the type `date` is the
current date. In `widgets`, the one widget that can be named today is `principal` for a
`text` parameter: the person is picked from the people of the organisation and the DID
is sent. Any other widget name is ignored and the parameter keeps the control of its
type.

<a id="kw-model-port-ui-result"></a>
**`ui.result`.** `fields` lists the members of one record of the result; each entry has
`name`, `label`, `type` and optionally `widget` (`principal` shows a person's name for a
DID) and `required`. A query without `ui.result` still works: its records are shown under
the names of their members.

<!-- quote: examples/a-catalog/model/catalog.yaml -->
```yaml
        ui:
          label: Summary
          result:
            fields:
              - {name: title, label: Title, type: text}
              - {name: price, label: Price, type: money}
              - {name: stock, label: Stock, type: integer}
```

<a id="kw-model-port-ui-approval"></a>
**`ui.approval`.** Used on the port an approval rule governs ([chapter 05](05-approvals-and-workflows.md), the `grant`
port of a decision object). `object` names the field of this object that holds the
identifier of the business object (the visit, the booking); `reject` and `withdraw` name
ports of that business object. The inbox then offers those ports in place of the plain
rejection and withdrawal of the pending change, so that the business object learns of
the outcome.

<!-- quote: examples/a-visits/model/visits.yaml -->
```yaml
        ui: {hidden: true, approval: {object: visit, reject: reject}}
```

## 7. Ledger classes

A class of `kind: ledger` holds entries that are appended and never changed. Use one
for anything that is counted and must add up — balances of days, stock movements, money.
The logic appends with `commit.append` and reads totals with `read.balance`
([chapter 06](06-logic.md)). `buks/leave/v2.1/model/leave.yaml` has a complete one:

```yaml
    kind: ledger
    ledger: {key: [leave_type, account], amounts: [days], double_entry: true, period_scope: LeaveYear}
    projections:
      - {name: leave-balance, mode: sync}
```

<a id="kw-model-ledger"></a>

| Key of `ledger` | Type | Meaning |
|---|---|---|
| `key` | list of field names | the fields that name an account; entries are numbered without gaps per key |
| `amounts` | list of field names | the `decimal` or `money` fields that are summed |
| `double_entry` | boolean | the entries of one posting group must sum to zero (`LEDG.UNBALANCED`) |
| `balance` | list of field names | the amount fields that must balance under `double_entry`; by default all `amounts` |
| `period_scope` | text | the class whose objects are the periods of the ledger; an entry into a closed period fails with `LEDG.PERIOD_CLOSED` |

<a id="kw-model-projection"></a>

| Key of a projection | Type | Default | Meaning |
|---|---|---|---|
| `name` | text | — | a slug, unique in the VAE: `leave-balance` |
| `group_by` | list of field names | the ledger `key` | the fields the balance is grouped by |
| `amounts` | list of field names | the ledger `amounts` | the fields summed |
| `mode` | text | `sync` | `sync`: the balance is current with every commit; `async`: it may lag behind |

Standard: STD-KIND-020…025 (entries, reversal, double entry, periods), STD-KIND-033
(projections).

## 8. Inheritance, traits and extensions

A class inherits the fields, ports, validations and lifecycle of its `parent`. A
subclass may restate an inherited field to narrow it — make it required, tighten its
constraints, raise its classification — never to widen it (`MODEL.NARROWING_VIOLATION`).

A **trait** is a set of fields and ports several classes share: a declaration with
`trait: true` and `applies_to` (the classes that may take it) instead of `parent` and
`kind`; a class takes it with `traits: [Name]`.

<a id="kw-model-overlay"></a>
`overlay_policy` maps a member of the class to what an extension from another namespace
may do with it:

| Value | Meaning |
|---|---|
| `overridable` | the member may be refined |
| `extend_only` | the member may be added to, not changed |
| `locked` | the member may not be touched |

The examples of this reference and the two sample Buks use single inheritance from
`DataObject` only. Standard: STD-CLS-010…014 (inheritance), STD-CLS-030, -031
(extensions and overlay policy).

## 9. Checks and their errors

| What is wrong | Reported as |
|---|---|
| a required member of a class, field, port or validation is absent | `MODEL.DECLARATION_INCOMPLETE` |
| a class, member or state name has the wrong form | `MODEL.INVALID_NAME` |
| a field names a type that is not a value type | `MODEL.UNKNOWN_TYPE` |
| a member has a value that is not allowed; a port has an unknown member | `MODEL.INVALID_VALUE` |
| an expression of a logic program does not parse or does not fit the types that are known | finding `type_error` |
| the `rule` of a validation does not parse, names an unknown field or is not boolean | finding `rule_invalid` |
| a guard of a port does not parse, names an unknown field or parameter or is not boolean | finding `guard_invalid` |
| a key names a field the class does not have | finding `key_field_unknown` |
| the declaration has a member that is not one of section 1 | finding `class_member_unknown` |
| `lifecycle` names no lifecycle of the Buk; `states` or `transition` of a port are not of the lifecycle | findings `lifecycle_unknown`, `port_state_unknown`, `port_transition_unknown` |
| a port names logic that does not exist | finding `port_impl_missing` |
| a class has no label or description (at `forge verify`) | check `documentation` |

Standard: STD-CLS-001 (classes), STD-CLS-002 (fields), STD-CLS-003 (ports),
STD-FND-020…027 (value types and classification), STD-LGS-030 (validations),
STD-EXPR-001…005 (expressions).

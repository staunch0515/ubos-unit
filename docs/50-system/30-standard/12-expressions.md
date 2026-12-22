---
id: UBS-STD-12
title: BPA Standard — L1 Expression Language and Query Form (EXPR)
status: draft
phase: PH-0
depends_on: [UBS-STD-01, UBS-STD-03]
---

# BPA Standard — L1 Expressions and Queries (EXPR)

## 1. Expression language

### STD-EXPR-001 — Grammar
- **Clause:** L1 expressions MUST conform to the grammar below. Whitespace is insignificant between tokens.
- **Grammar / Schema:**
  ```
  expr        = cond
  cond        = or-expr [ "?" expr ":" expr ]
  or-expr     = and-expr *( "or" and-expr )
  and-expr    = not-expr *( "and" not-expr )
  not-expr    = [ "not" ] cmp-expr
  cmp-expr    = add-expr [ cmp-op add-expr / "in" list-lit / "in" path / "is" [ "not" ] "null" / "matches" string ]
  cmp-op      = "==" / "!=" / "<" / "<=" / ">" / ">="
  add-expr    = mul-expr *( ( "+" / "-" ) mul-expr )
  mul-expr    = unary *( ( "*" / "/" / "%" ) unary )
  unary       = [ "-" ] postfix
  postfix     = primary *( "." member / "?." member / "[" expr "]" )
  primary     = literal / path / call / lambda-call / "(" expr ")"
  call        = fname "(" [ expr *( "," expr ) ] ")"
  lambda-call = coll-fn "(" expr "," ident "->" expr ")"
  coll-fn     = "any" / "all" / "count" / "sum" / "min" / "max" / "filter" / "map" / "first" / "sort_by"
  path        = ( "this" / "ctx" / "params" / "old" / ident ) *( "." member )
  literal     = number / string / "true" / "false" / "null" / date-lit / money-lit / list-lit / map-lit
  date-lit    = "d'" date "'" / "t'" instant "'"
  money-lit   = decimal-lit currency-code        ; e.g. 1000.00USD
  list-lit    = "[" [ expr *( "," expr ) ] "]"
  map-lit     = "{" [ string ":" expr *( "," string ":" expr ) ] "}"      ; since 1.0-rc12
  ```

  Lexical rules (DEC-043): a number without a fraction is an `integer`, one with a fraction a `decimal` (exact); a money literal has no space before its ISO 4217 code; strings are double-quoted with the escapes `\"`, `\\`, `\/`, `\n`, `\r`, `\t` and `\uXXXX`, and are normalised to NFC; `and`, `or`, `not`, `in`, `is`, `null`, `true`, `false` and `matches` are keywords. `not` applies once. `matches` tests the whole text against a pattern in the common subset of RE2 and ECMAScript syntax. A lambda variable must not hide a root (`this`, `ctx`, `params`, `old`) or another variable. Syntax errors are reported as `LOGIC.TYPE_ERROR` with their position.
- **Conformance vectors:** VER-CONF-4400…4459
- **Satisfies:** FR-LOGIC-031, FR-LOGIC-034
- **Notes:** `this` is the object, `old` is its base version in commit-time rules, `params` are port parameters, and `ctx` is the execution context (read-only members only). Since 1.0-rc12 (DEC-117, finding LV-14): a map literal `{"key": expr, …}` gives a map (static type `object`) whose members have the types of their expressions; a key is a string literal used once in the literal (`LOGIC.TYPE_ERROR` otherwise); the members are read with `.` like those of a composite. `+` on two lists gives the list of the items of the first followed by those of the second (STD-EXPR-002).

### STD-EXPR-002 — Typing
- **Clause:** Expressions MUST be statically typed against the effective model:
  - arithmetic on `integer` and `decimal` promotes to `decimal`;
  - `money ± money` requires equal currency (checked at run time when currencies are not static);
  - `money × decimal` gives `money`;
  - comparisons require compatible types;
  - `date - date` gives an integer number of days;
  - `instant - instant` gives a `duration`.

  Type errors MUST be reported at authoring with position (`LOGIC.TYPE_ERROR`).

  In detail (DEC-043): `integer` op `integer` stays `integer` for `+`, `-`, `*` and `%` (`%` takes integers only and keeps the sign of the dividend); `/` gives a `decimal` rounded to the scale and rounding mode of the target field and is rejected without one (STD-FND-022); `duration ± duration` is a `duration`. `enum` and `reference` values are `text`. A list literal has the common type of its items, or `list<any>` when they differ; each item keeps its own value. `json` fields and the results of `ref` have the dynamic type `any`, which is checked at run time (`LOGIC.TYPE_ERROR`). Error details carry `position`, the zero-based code-point offset of the offending token.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-4460…4499
- **Satisfies:** FR-LOGIC-033
- **Notes:** Since 1.0-rc12 (DEC-117, finding LV-14): `list + list` is a list; its item type is the common type of the two item types, or `any`. A list and a value that is not a list do not add (`LOGIC.TYPE_ERROR`).

### STD-EXPR-003 — Null semantics
- **Clause:** Evaluation MUST use three-valued logic for comparisons involving `null` (the result is `null`), and `and`/`or` with SQL truth tables. A guard or validation whose result is `null` MUST be treated as `false` for guards and as "not violated" for validations. `?.` returns `null` when the receiver is `null`. Arithmetic with `null` gives `null`. In detail (DEC-043): `.` on a `null` receiver fails with `LOGIC.TYPE_ERROR`; a conditional whose condition is `null` takes the else branch; `in` with a `null` value is `null`; a function with a `null` argument returns `null`, except `today`, `now` and `period`; aggregates skip `null` items and give `null` for no items; `any` and `all` follow the SQL truth tables.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-4500…4519
- **Satisfies:** FR-LOGIC-031
- **Notes:** Authors use `is null` checks for explicit semantics.

### STD-EXPR-004 — Totality and bounds
- **Clause:** Expressions MUST always terminate: there is no recursion and no user-defined functions, and collection functions iterate over finite lists bounded by `max_items`. Evaluation MUST be charged to the operation budget. Division by zero MUST raise `LOGIC.DIVISION_BY_ZERO`. Decimal division MUST use the target field's scale, or the explicit `div(a, b, scale, rounding)` function. Evaluation is charged at least one unit per operator, function call and collection item, and `ref` and `exists` are charged as `read.get` (10 units). Lists are bounded by the `max_items` of the profile (65,536 for `strict`); exceeding a bound raises `LOGIC.LIMIT_EXCEEDED` (DEC-043).
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-4520…4539
- **Satisfies:** FR-LOGIC-031, STD-FND-022
- **Notes:** —

### STD-EXPR-005 — Standard function library (ABI 1.0)
- **Clause:** Implementations MUST provide these functions with the semantics defined by their vectors:

  | Group | Functions |
  |---|---|
  | Text | `len`, `lower`, `upper`, `trim`, `substr`, `concat`, `contains`, `starts_with`, `ends_with`, `replace`, `pad_left`, `format` |
  | Numbers | `abs`, `round(x, scale, mode)`, `floor`, `ceil`, `div`, `min`, `max`, `clamp` |
  | Money | `amount`, `currency`, `money(amount, cur)`, `convert(m, cur, rate_ref)`, `allocate(m, weights)` |
  | Dates | `today()` (business time zone), `now()`, `date(y, m, d)`, `year`, `month`, `day`, `weekday`, `add_days`, `add_months` (end-of-month rule), `days_between`, `start_of_month`, `end_of_month`, `to_zone(instant, tz)` |
  | Calendars | `is_business_day(d, cal)`, `add_business_days(d, n, cal)`, `next_business_day`, `previous_business_day`, `cutoff(d, time, tz, cal)` |
  | Periods | `contains(period, d)`, `overlaps(p1, p2)`, `period(from, to)` |
  | Collections | `any`, `all`, `count`, `sum`, `min`, `max`, `filter`, `map`, `first`, `distinct`, `sort_by` |
  | References | `ref(uri)` (read at the same coordinates, charged as `read.get`), `exists(uri)` |
  | Identifiers | `luhn_valid`, `iso7064_mod97_10`, `isin_valid`, `lei_valid`, `iban_valid` |
  | Rules | `decide(table, v1, …, vn)` (STD-LGS-045; since 1.0-rc10) |
- **Grammar / Schema:** —

  Details fixed by DEC-043:
  - Text: lengths and positions count code points; `substr(s, start[, length])` is zero-based and clamps to the text; `format(template, …)` replaces `{n}` with the canonical text of the n-th argument (money as `amount currency`); `pad_left(s, width, fill)` takes one fill character; `lower` and `upper` use full Unicode case mapping, and the result is in NFC.
  - Numbers: `round` defaults to `half_even` and keeps money a money value; `floor` and `ceil` give integers.
  - Money: `convert(m, cur, rate_ref)` multiplies by the rate of the rate object `{from, to, rate}` named by `rate_ref` and fails with `MODEL.CURRENCY_MISMATCH` when the rate is for other currencies; `allocate` splits the minor units in proportion to the weights, giving the remaining units by largest remainder and then by position.
  - Dates: `weekday` is ISO (Monday = 1); `add_months` keeps the day, clamped to the end of the target month; `to_zone` gives the RFC 3339 local time with its offset as text; durations are `P[nD][T[nH][nM][n[.f]S]]`.
  - Calendars: a calendar is `{weekend, holidays}` (ISO weekdays and dates); business-day steps exclude the start date; `cutoff(d, time, tz, cal)` is the instant of `time` in `tz` on `d`, or on the next business day when `d` is not one.
  - Periods: `contains(period, x)` and `overlaps` use half-open periods; `period(from, to)` needs `from < to` of one granularity or an open `to`.
  - References: `ref(uri)` gives the target's body at the same coordinates and fails with `IAM.NOT_FOUND` when there is none.
  - Identifiers: `isin_valid` converts letters to numbers (A = 10) and checks the Luhn digit; `lei_valid` and `iban_valid` check ISO 7064 MOD 97-10 (the IBAN without spaces and without country-specific lengths).
- **Conformance vectors:** VER-CONF-4540…4699
- **Satisfies:** FR-LOGIC-035, FR-LOC-041, FR-LOC-042, FR-MODEL-046
- **Notes:** Buk-registered pure functions extend the library under namespaced names (FR-LOGIC-035). Since 1.0-rc9 (DEC-101, finding L-1): the `cal` and `rate_ref` arguments name a calendar or a rate object. Where the evaluation is given no calendar or rate under the name, the name MUST be the canonical URI of a stored calendar (STD-KIND-030) or rate object (STD-KIND-029), which is read at the coordinates of the evaluation (its branch, commit and valid date) in queries (STD-EXPR-010) and in the expressions of programs (STD-CTX-022); each name is read once per evaluation and charged like `ref`. A name that resolves to neither fails with `MODEL.REFERENCE_INVALID`. The version read is evidence of the evaluation, as for `ref`. Expressions evaluated at commit (validations, guards, sheets) are given their calendars and rates and do not read stored ones in 1.0-rc9. Since 1.0-rc12 (DEC-117, findings LV-8, LV-14), the library has four more forms:
  - `date(text)` gives the date a text in the form of STD-FND-024 names, and fails with `MODEL.INVALID_VALUE` for any other text; `date(y, m, d)` is unchanged.
  - `decimal(x)` gives the decimal of an integer, of a decimal or of a text in the canonical decimal form (`MODEL.INVALID_VALUE` for any other text). It is the explicit conversion where an integer is to be divided or stored as a decimal.
  - `text(x)` gives the canonical text of a scalar value, as `format("{0}", x)` does.
  - `concat` of lists gives one list, as `+` does; with a list among its arguments every argument is a list.

  As every function, they give null for a null argument.

  Since 1.0-rc10 (DEC-105; findings T-11 of PH-2 step 5, E-3 of step 4): `decide` evaluates a decision table where the state of an object is available (STD-LGS-045). The amount of `money(amount, cur)` is an integer or a decimal; text is a type error (`LOGIC.TYPE_ERROR`), also when it reads as a decimal — a decimal field of an object is a decimal, not text.

  Since 1.0-rc11 (DEC-107, finding AL-9 of PH-2 step 6): the first argument of `money(amount, cur)` is a number. Where the type check knows the argument to be a text, as for a text literal, the expression fails with `LOGIC.TYPE_ERROR` before it is evaluated. Where the type of the argument is not known before the evaluation — a parameter of a program, a member of a `json` value — a text in the canonical form of a decimal (STD-FND-022) is taken as that decimal, because decimals travel as text; any other text, and a value that is neither a number nor such a text, fails with `LOGIC.TYPE_ERROR` at the evaluation.

## 2. Query form

### STD-EXPR-010 — Criteria query object
- **Clause:** Criteria queries MUST be expressed as `DAT-Query`. The textual form is `from <Class> [only] where <expr> order by <path> [asc|desc], … limit n`. Both forms MUST be equivalent.
- **Grammar / Schema:** `DAT-Query`
- **Conformance vectors:** VER-CONF-4700…4749
- **Satisfies:** FR-QRY-011, FR-QRY-072
- **Notes:** Since 1.0-rc2 (DEC-067): the textual form covers `from`, `only`, `where`, `order by` (`asc` by default) and `limit`; `states`, `select`, `group_by`, `aggregates` and `cursor` have the JSON form only. The adapter operation `parse_query` gives the JSON form of a text, and `query` accepts `text`; a malformed text is `QRY.INVALID_QUERY`, and a `where` that does not type-check fails as in the JSON form.

```yaml
DAT-Query:
  from: { type: text, required: true, description: "class URI or name" }
  only: { type: boolean, required: false, description: "exclude subclasses" }
  where: { type: text, required: false, description: "L1 boolean expression over `this`" }
  states: { type: list, required: false, description: "lifecycle states" }
  select: { type: list, required: false, description: "field paths to return (default all visible)" }
  order_by: { type: list, required: false, description: "{path, dir}; the object id is appended as a tie-breaker" }
  group_by: { type: list, required: false, description: "paths (aggregate queries)" }
  aggregates: { type: list, required: false, description: "{fn, path, as}" }
  limit: { type: integer, required: false, description: "page size (default 100, max 1000)" }
  cursor: { type: text, required: false, description: "opaque; binds the snapshot" }
```

### STD-EXPR-011 — Query evaluation rules
- **Clause:**
  - Queries MUST evaluate against one snapshot per branch, which is bound into the cursor.
  - Row visibility and masking are applied during evaluation.
  - A `where` over masked fields MUST evaluate on masked values, so that no inference through filtering is possible.
  - Paths through references resolve at the query's coordinates.

  In detail (DEC-043): an object whose `where` is `null` is excluded; `order_by` puts `null` first in ascending order, and the object ID breaks ties in ascending order; `limit` is 1 to 1,000 (`QRY.INVALID_QUERY`); a cursor is valid only for the same query and branch. Row visibility and masking are applied with the Governance profile (BPA 1.0-rc2).
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-4750…4779
- **Satisfies:** FR-QRY-012, FR-QRY-071, FR-TIME-032
- **Notes:** Since 1.0-rc12 (DEC-117, finding DM-4): a query whose `from` is a Ledger class is refused with `QRY.INVALID_QUERY`, details `{reason, class}`: entries are not objects and are read with the ledger read (STD-KIND-020). It no longer answers an empty list.

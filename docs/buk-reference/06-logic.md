# 6. The logic language

The logic of a Buk is the code behind its ports: the files of `logic/`. This chapter
describes the file format, the statements, the expressions and every instruction the
kernel offers to logic, as the code of this repository executes them under BPA 1.0
(ABI 1.0).

Everything in this chapter is derived from the interpreter
(`crates/ubos-runtime/src/program.rs`), the instruction catalogue
(`crates/ubos-runtime/src/isa.json`), the engine side of the instructions
(`crates/ubos-dvm/src/execution.rs`) and the expression evaluator (`crates/ubos-expr`).
The statements marked "checked by" are run by the tests of two example Buks, which pass
`forge check` and `forge test` on the in-memory store and on PostgreSQL:

| Example | Shows |
|---|---|
| `examples/b-logic/` | every statement, the expressions, the instructions on objects |
| `examples/b-ledger/` | the instructions on ledger entries, `run.decision`, `run.workflow`, `serializable` and `retryable` |

Where the standard defines a rule, its clause is cited (`STD-…`, in `standard/spec/`).

**About the port `probe` of `b-logic`.** The sections of 6.6 say "checked by `b-logic`
(probe `get`)" and the like. `probe` is a port of the example's `Shelf` that takes the
name of a probe and returns the raw result of one instruction. It exists **only to show
and check those raw results for this documentation**; it is not a pattern for a Buk. A
real port does one thing and returns what its caller needs.

## 6.1 The shape of a logic file

A file of `logic/` (`.yaml`, `.yml` or `.json`) holds a list of **assets** under the key
`assets`. An asset is a named set of functions. A Buk usually has one.

```yaml
assets:
  - name: blogic.logic          # the name a port names in `impl`
    abi: "1.0"
    tier: host
    profile: standard
    state: committed
    capabilities: [read, search, commit, run]
    exports: [add_book, lend]
    source:
      functions:
        add_book:
          params: [title, pages]
          body:
            - {do: read.get, args: {target: 'self_id'}, as: shelf}
            - {return: 'this.name'}
```

<a id="kw-logic-asset"></a>
### Members of an asset

| Member | Type | Meaning |
|---|---|---|
| `name` | text | The name of the asset. A port names a function as `impl: <name>#<function>`. Use the namespace of the Buk as prefix (`blogic.logic`). |
| `abi` | text | The ABI the asset is written for. It must be `"1.0"` and equal to `abi` of `[project]` in `forge.toml`; another value is the finding `abi` of `forge check`, and at run time `LOGIC.ABI_UNSUPPORTED`. Write it in quotes: `1.0` without quotes is a number in YAML. |
| `tier` | text | `host` for the language of this chapter; the values are below. |
| `profile` | text | The execution profile the asset needs: `standard` for a Buk; the values are below, and 6.9 says what a profile limits. |
| `state` | text | Write `committed`; the values are below. |
| `capabilities` | list of text | The instruction families the asset may use — `read`, `search`, `commit`, `run`, `emit`, `call`, `ask` — or single instructions by their full name (`commit.create`). See 6.5. |
| `exports` | list of text | The functions a port may name in `impl`. A function that is not exported can only be called with `call` from the same asset. |
| `imports` | list | Pinned versions of other assets, for `run.logic` only (6.6.4). A Buk normally has none. |
| `source` | map | `{functions: {<name>: <function>}}`. |
| `tests` | list | Optional. Tests the verification gate runs on the asset when it is verified: each is `{function, args, expect}` or `{function, args, error}`, run as a simulation without an object (`this` is not available). A failing one fails the check `tests` of the gate, and the asset is not verified. The examples and the sample Buks have none: a Buk tests its logic with the files of `tests/` ([chapter 08](08-tests.md)), which run the ports on objects. |
| `source_ref` | text | Optional, and not for a Buk: a place for a reference to a source kept elsewhere. No code of this implementation reads it; a Buk states its program in `source`. |
| `verification` | text | **Set by the kernel, never written by a Buk**: the identifier of the verification record, stored on the asset when the gate passes. A value written by hand names no record, so the asset counts as unverified. |
| `publisher_signature` | any | Only for an asset of `tier: l3`, whose gate fails without it (`publisher_signature_missing`). An `l3` asset does not run in this implementation, so a Buk does not write it; the publisher signs the archive of the Buk with `forge sign` instead ([chapter 00](00-overview.md)). |

The canonical JSON of `source` is at most 64 KiB (finding `source_size`).

<a id="kw-logic-tier"></a>
**Values of `tier`.**

| Value | Meaning |
|---|---|
| `host` | The language of this chapter, executed by the interpreter of the kernel. The tier of every Buk. |
| `l2` | The script tier: `source` is a script, not a map of functions. It runs only on a host that enables script execution (`LOGIC.NOT_AVAILABLE` "L2 execution is not enabled" otherwise); Forge does not enable it. Not for a Buk. |
| `l3` | Components. An `l3` asset does not run in this implementation: `LOGIC.NOT_AVAILABLE`. |

<a id="kw-logic-profile"></a>
**Values of `profile`.** The profile sets the limits of a run (6.9) and the instruction
families it may use.

| Value | Meaning |
|---|---|
| `standard` | The profile of a Buk: all seven families. |
| `strict` | Smaller limits; no `call` and no `ask`. |
| `agent` | For processes an AI agent starts: more model calls, fewer changes. |
| `batch` | For long batch runs: far larger limits. |
| `simulation` | For simulations and the tests of the verification gate: no connector calls and no model calls. |

A Buk's asset states `standard`. The others are profiles of the catalogue that the host
chooses for its own kinds of run; nothing in a Buk needs them.

<a id="kw-logic-state"></a>
**Values of `state`.**

| Value | Meaning |
|---|---|
| `committed` | What a Buk writes. The installation of the Buk runs the verification gate on the asset (the check `logic` of `forge verify`). |
| `verified` | Set by the kernel when the gate passes, together with `verification`. Only an asset that is `verified` (or `deprecated`) with a valid record runs on `main` and the other protected branches (`LOGIC.UNVERIFIED_ASSET` otherwise, STD-CTX-023). |
| `draft` | An asset still being written. It runs on unprotected branches only, as `committed` does; a Buk gains nothing from it. |
| `deprecated` | A verified asset that should no longer be used: it still runs. Set by whoever maintains the asset on a Server; not by a Buk source. |
| `retired` | The asset no longer runs on any branch (`LOGIC.UNVERIFIED_ASSET` "retired"). Not written by a Buk: an upgrade ships the new asset instead. |

<a id="kw-logic-source"></a>
### Members of `source` and of a function

`source` has one member, `functions`: a map from the name of a function to the function.

| Member | Type | Meaning |
|---|---|---|
| `params` | list of names | The parameters, in order. Inside the function they are read as `params.<name>`. |
| `body` | list of statements | Executed in order. A function that ends without `return` gives `null`. |
| `serializable` | boolean | Only on the function a port names: everything the process read is compared again at its commit (6.8). |
| `retryable` | boolean | Only on the function a port names: on a conflict the whole call runs again, up to 5 attempts (6.8). |
| `max_depth` | integer | Required on a function that can reach itself through `call` (or `run.logic` on its own asset); without it `forge check` reports `unbounded_recursion`. |

`serializable` and `retryable` are read from the function the port's `impl` names (the
entry function of the process). On a function that is only reached through `call` or
`run.port` they have no effect.

### How a function is reached

- **From a port.** A class declares `impl: blogic.logic#lend` on its port `lend`. A call of
  the port runs the function with the object as `this`, its identifier as `self_id`, and
  the parameters of the call as `params`.
- **From `call`.** A statement of the same asset (6.2).
- **From `run.port`.** Logic calls a port of any object; the kernel checks the port as it
  does for a call from outside (6.6.4).
- **From a lifecycle effect** (`{logic: "<asset>#<function>"}` in the `effects` of a
  lifecycle) and from a workflow step of type `action`, which calls a port.

One call from outside is **one process and at most one commit** (STD-TXN-001): every
change of every function it runs is staged in one unit of work and committed together when
the entry function returns. A failure anywhere commits nothing.

<a id="kw-logic-statement"></a>
## 6.2 Statements

A statement is a YAML map with exactly one of the nine keys `let`, `do`, `call`, `if`,
`each`, `repeat`, `try`, `return`, `fail`. A map with two of them, or with none, is the
finding `forbidden_construct` of `forge check` and fails at run time with
`MODEL.INVALID_VALUE`. Statements nest at most 32 levels (finding `nesting_depth`).

Every string in a statement that the tables below call an *expression* is an L1 expression
(6.3). Write it in single quotes in YAML, so that the double quotes of text literals need
no escaping: `'"Book"'` is the text `Book`; `'Book'` would be the variable `Book`.

| Statement | Form | Meaning |
|---|---|---|
| `let` | `{let: <name>, value: <expression>}` | Assign a variable. |
| `do` | `{do: <instruction>, args: {…}, as: <name>}` | Call an instruction of the kernel (6.6). `args` is a template; `as` is optional and names the variable that takes the result. |
| `call` | `{call: <function>, args: [...], as: <name>}` | Call a function of the same asset, exported or not. |
| `if` | `{if: <expression>, then: [...], else: [...]}` | Branch. `else` is optional. |
| `each` | `{each: <name>, in: <expression>, body: [...]}` | Loop over a list. |
| `repeat` | `{repeat: <expression>, body: [...]}` | Loop a number of times. |
| `try` | `{try: [...], catch: [...], as: <name>}` | Catch a catchable error. `as` is optional. |
| `return` | `{return: <expression>}` | End the function with a value. |
| `fail` | `{fail: <CODE>, message: "…", details: {…}}` | End the whole call with an error. |

There is no `while`, no `break` and no `continue`. A `return` inside `each`, `repeat`,
`if` or `try` ends the function.

<a id="kw-logic-statement-member"></a>
The members of each statement — `value`, `args`, `as`, `then`, `else`, `in`, `body`,
`catch`, `message`, `details` — are explained with their statement below.

### `let`

```yaml
- {let: due, value: 'add_days(today(), params.days)'}
```

A variable lives until the function ends; there is no block scope, so a variable assigned
inside a branch or a loop is visible after it. A second `let` of the same name replaces
the value. The names `this`, `ctx`, `params` and `old` cannot be assigned
(`LOGIC.CONTEXT_IMMUTABLE`). A `value` that is not a string is taken as a literal
(`value: 0`).

### `do`, `args` and `as`

```yaml
- do: commit.create
  args:
    class: '"Book"'
    fields: {title: 'trim(params.title)', pages: 'params.pages', loans: 0}
  as: created
- {return: 'created.object_id'}
```

`args` is a **template**: a map or a list is walked, every string in it is evaluated as
an expression, and numbers, booleans and `null` are kept as they are. So `loans: 0` is
the number 0 and `title: 'params.title'` is the value of the parameter. A literal text
needs both quotes: `class: '"Book"'`.

The members of `args` are the parameters of the instruction (6.6). An unknown member is
`MODEL.INVALID_VALUE` ("unknown parameter of …"); a missing required one is
`MODEL.DECLARATION_INCOMPLETE` ("missing parameter … of …"); a member named `tenant`,
`vae`, `principal` or `on_behalf_of` is `LOGIC.PARAMETER_FORBIDDEN`, because identity
comes from the context and never from arguments (STD-CTX-002).

`as` stores the result in a variable. The result of `read.get` is special: its `fields`
have the types of the class (a `date` field is a date, a `decimal` field a decimal); the
results of the other instructions are untyped values.

### `call`

```yaml
- {call: slug_of, args: ['params.title'], as: slug}
```

`args` is a list (the values in the order of the callee's `params`) or a map by parameter
name; each is a template. More values than parameters is `MODEL.INVALID_VALUE`; a
parameter without a value is `null`. The callee sees the same `this` and `self_id` as
the caller, its own `params`, and none of the caller's variables. The arguments arrive
untyped: an instant passed through `call` is the instant it was, but a text stays a text.
A function name the asset does not have is the finding `unknown_function`, and
`MODEL.REFERENCE_INVALID` at run time. Calls nest at most 32 deep in the `standard`
profile (`LOGIC.LIMIT_EXCEEDED`).

### `if`, `then`, `else`

```yaml
- if: 'params.rare is not null and params.rare'
  then: [{let: class, value: '"RareBook"'}]
  else: [{let: class, value: '"Book"'}]
```

`then` runs when the condition is exactly `true`. `false` **and `null`** run `else` (or
nothing). A comparison with a missing value is `null` (6.3), so `if: 'params.rare == true'`
silently takes the `else` branch when `rare` was left out; say what you mean with
`is null` and `is not null`.

### `each` and `in`

```yaml
- each: id
  in: 'found.items'
  body:
    - {do: read.get, args: {target: 'id'}, as: b}
    - {let: rows, value: 'rows + [b.fields.title]'}
```

`in` must give a list (`LOGIC.TYPE_ERROR` "each needs a list" otherwise). The loop
variable keeps its last value after the loop. To build a list, start with
`{let: rows, value: '[]'}` and append with `rows + [x]` or `concat(rows, [x])`.

### `repeat`

```yaml
- repeat: 'count(books, x -> true)'
  body: [{let: stars, value: 'concat(stars, "*")'}]
```

The expression gives a positive integer; anything else (0, a negative number, `null`, a
text) runs the body zero times. There is no loop counter: keep one with `let`.

### `try`, `catch` and `as`

```yaml
- try:
    - {do: run.port, args: {target: 'id', port: '"lend"', params: {member: 'params.member', days: 14}}}
    - {let: lent, value: 'lent + [id]'}
  catch:
    - {let: skipped, value: 'skipped + [{"book": id, "code": e.code}]'}
  as: e
```

When a statement of `try` fails with a **catchable** code, `catch` runs and the function
goes on. With `as`, the variable is a map `{code, details}`: `e.code` is the text of the
code, `e.details` the details of the error as a map (empty when it has none). A code that
is not catchable ends the call as if there were no `try`.

The codes that are **not** catchable (STD-ERR-002): `LOGIC.LIMIT_EXCEEDED`,
`LOGIC.CANCELLED`, `LOGIC.FORBIDDEN_CAPABILITY`, `LOGIC.FORBIDDEN_TARGET`,
`LOGIC.CONTEXT_IMMUTABLE`, `LOGIC.PARAMETER_FORBIDDEN`, `LOGIC.ABI_UNSUPPORTED`,
`LOGIC.UNVERIFIED_ASSET`, `LOGIC.ASSET_QUARANTINED`, `LOGIC.REPLAY_INPUT_MISSING`,
`IAM.KEY_UNAVAILABLE`, `INT.VERSION_UNSUPPORTED`, `NOD.STORAGE_UNAVAILABLE`,
`PROOF.SIGNATURE_INVALID`, `SYNC.INTEGRITY_FAILURE`. Every other registered code is
catchable.

> **`try` does not undo.** Changes that the statements of `try` staged before the failure
> stay in the unit of work and are committed with the rest. A `try` whose body does
> `commit.update` and then fails leaves that update staged. Put the checks that can fail
> before the writes, or let the failure end the call.

### `return`

```yaml
- {return: '{"book": created.object_id, "shelf": this.name}'}
```

The value is the result of the function: for the entry function of a port call, the
`result` the caller receives. Any value can be returned: a scalar, a list, a map literal
(6.3). Decimals are returned in their canonical text without trailing zeros (`"2"`, not
`"2.00"`; [P-5](12-pitfalls-and-limits.md#p-5)), money as `{amount, currency}`, dates and instants as their canonical text.

### `fail`, `message` and `details`

```yaml
- if: 'params.days > 7'
  then:
    - fail: RULE.VALIDATION_FAILED
      message: "rare_book: a rare book is lent for at most 7 days"
      details: {fields: '["days"]', max_days: 7}
```

`fail` ends the whole call (unless a `try` of a caller catches it): nothing is committed.

- The value of `fail` is a **registered error code** of STD-ERR-002 ([chapter 11](11-errors.md)). A Buk
  cannot invent a code: an unregistered one fails with `MODEL.INVALID_VALUE`
  ("unregistered error code").
- `message` is a **constant text**: it is not an expression and cannot carry values.
- `details` is a template (a map of expressions): this is where values go. The kernel adds
  the message to the details as the member `message`, unless `details` has one.

**The convention for a business refusal.** The code says what kind of refusal it is; the
*reason* is a short name in snake_case at the start of the message, followed by a colon
and a sentence: `"room_occupied: a booking that holds its slot is in the way"`. A client
reads the reason as the text before the first colon of `details.message` and compares
that; it never compares the sentence. Name the fields the refusal is about in
`details.fields` (a list of parameter or field names) — a generated form shows the
refusal at those fields (STD-ERR-001) — and put figures in further members
(`details: {fields: '["points"]', requested: 'params.points', available: 'available'}`).

Which code to choose:

| Situation | Code |
|---|---|
| a parameter or a combination of values is not acceptable | `RULE.VALIDATION_FAILED` |
| a value has the wrong form or breaks a constraint of the model | `MODEL.CONSTRAINT_VIOLATED` |
| a rule over several objects would be broken (a balance too low, a slot taken) | `RULE.INVARIANT_VIOLATED` |
| the caller is not the person who may do it, or a precondition of the action is not met | `FLOW.GUARD_FAILED` |
| the action is not possible in this situation of the object | `FLOW.PORT_UNAVAILABLE`, `FLOW.TRANSITION_NOT_ALLOWED` |
| it was already done | `TXN.ALREADY_EXISTS` |
| nobody or nothing matches | `RULE.NO_MATCH` |

Do not use `IAM.DENIED` for a business rule: a client and the kernel read it as an
authorization failure.

## 6.3 Expressions (L1)

Expressions are the L1 language of the standard: grammar STD-EXPR-001, typing
STD-EXPR-002, null semantics STD-EXPR-003, bounds STD-EXPR-004, function library
STD-EXPR-005 (`standard/spec/12-expressions.md`). The same language is used in
validations, guards, sheets and queries; this section is what matters inside logic.

### Roots and names

| Name | In a function reached from a port | Meaning |
|---|---|---|
| `this` | the body of the object | The fields of the object the port was called on, with the types of its class: `this.title`. It is the body **as it was when the function started**; an update the function stages does not change it. Read the object again with `read.get` to see staged values. In a function called without an object (a `kind: unit` test, `run.logic`) `this` is not available. |
| `self_id` | text | The object identifier of that object. Use it as `target`. |
| `params` | map | The parameters of the function. |
| `ctx` | map | The execution context (6.4). |
| a variable | any | Assigned by `let`, `as`, `each` or `catch … as`. |

`old` is a root of commit-time rules (validations) and is not available in logic. A name
that is neither a root nor a variable is `LOGIC.TYPE_ERROR` ("unknown name …").

### Literals and operators

| Kind | Examples |
|---|---|
| integer, decimal | `42`, `0.25` (a number with a fraction is an exact decimal) |
| text | `"available"` (double quotes; escapes `\"`, `\\`, `\n`, `\t`, `\uXXXX`) |
| boolean, null | `true`, `false`, `null` |
| date, instant | `d'2026-03-02'`, `t'2026-03-02T09:00:00.000000Z'` |
| money | `10.00USD` (no space before the currency code) |
| list | `[1, 2, 3]`, `[]` |
| map | `{"book": id, "pages": b.fields.pages}` (keys are text literals) |

| Operators | Notes |
|---|---|
| `+` `-` `*` `%` | Integers stay integers; integer with decimal gives a decimal; `%` takes integers. `+` on two lists appends them. `money ± money` needs one currency (`MODEL.CURRENCY_MISMATCH`), `money * decimal` is money. `date - date` is a number of days, `instant - instant` a duration (`PT1H`). |
| `/` | **Not usable in logic**: division needs the scale of a target field, which a program does not have (`LOGIC.TYPE_ERROR`, reported by `forge check` as `type_error`). Use `div(a, b, scale, rounding)`, e.g. `div(7, 2, 2, "half_even")` gives `3.5`; a divisor of 0 is `LOGIC.DIVISION_BY_ZERO`. |
| `==` `!=` `<` `<=` `>` `>=` | Compare values of compatible types. |
| `and` `or` `not` | Three-valued (see below). `not` applies once. |
| `c ? a : b` | A `null` condition gives `b`. |
| `x in [a, b]`, `x in list` | Membership. |
| `x is null`, `x is not null` | The only tests that never give `null`. |
| `x matches "a.c"` | The whole text against a regular expression. |
| `a.b`, `a?.b`, `a[0]` | Member, null-safe member, index. `.` on `null` is `LOGIC.TYPE_ERROR`; `?.` gives `null`. |

A date or instant literal contains single quotes. Inside a YAML single-quoted string
double them — `'text(d''2026-01-02'')'` — or put the expression in a YAML block (`>-`).

### Null: three-valued logic

STD-EXPR-003: a comparison with `null` is `null`, not `false`; arithmetic with `null` is
`null`; a function with a `null` argument gives `null`; `and` and `or` follow the SQL
truth tables. An `if` whose condition is `null` takes `else`.

A parameter the caller left out, and a field that was never set, are `null`. So:

```yaml
# wrong: null when lent_to is not set, so the else branch runs — by accident
- if: 'this.lent_to != "m-1"'
# right: say what a missing value means
- if: 'this.lent_to is null or this.lent_to != "m-1"'
# a boolean parameter that may be left out
- if: 'params.discard is not null and params.discard'
# a counter that may be unset
- {let: n, value: '(this.loans is null ? 0 : this.loans) + 1'}
```

Aggregates skip `null` items and give `null` when nothing is left: `sum(books, x -> x.price)`
over books without a price is `null`, not 0 — **and so is the `sum`, `min` or `max` of an
empty list.** A total over a month or a department without rows is null unless the
logic says what it is ([P-37](12-pitfalls-and-limits.md#p-37)):

<!-- quote: examples/c-monthly-summary/logic/spend.yaml -->
```yaml
            - {let: total, value: 'sum(items, x -> decimal(x.amount))'}
            - {return: '{"month": substr(text(start_of_month(date(text(params.day)))), 0, 7), "records": count(items, x -> true), "total": total is null ? decimal("0") : total}'}
```

### Types of the values logic handles

| Value | Type in an expression |
|---|---|
| `this.<field>` and the `fields` of a `read.get` result | the declared type of the field |
| a parameter of a port | its declared type, **when the value has the form of that type**; a value of another form stays what the caller sent |
| the arguments of a `call`, the results of other instructions, members of a `json` field | untyped (`any`), checked when used |

BPA 1.0 does not check the parameters of a port call against their declarations: a
missing required parameter is `null`, a text where an integer is declared stays a text,
an extra parameter is passed through. The constraints of the *fields* are checked when
the commit is validated, but a parameter that is only compared or computed with is the
business of the logic: **check in the port function what the logic depends on, before
anything else.** [P-3](12-pitfalls-and-limits.md#p-3) has the pattern (a `try` around the first computation, a
`fail` with a named reason in its `catch`). BPA 1.0.1 changes this: the kernel will check
the parameters before the logic runs (`verify/drafts/bpa-1.0.1/`, finding 4); logic
written with its own checks stays correct.

**Decimals** are exact and travel as text in JSON (`"9.50"`). A decimal field read from
an object is a decimal. `decimal(x)` converts an integer, a decimal or a canonical decimal
text; use it where an integer is to be stored in a decimal field
(`points: 'decimal(params.points)'`). `text(1.50)` is `"1.5"`.

**Instants** are compared and subtracted, and `now()` gives the instant of the process
(`ctx.now`); L1 has no function for the hour or minute of an instant. `text(instant)` is
the canonical form with fixed width, `2026-03-02T09:00:00.000000Z`, so parts can be read
with `substr` and instants of that form compare correctly as text. `today()` is the
business date of the process (`ctx.asof` of a normal call).

### Functions

All of STD-EXPR-005 is implemented. A function with a `null` argument gives `null`,
except `today`, `now` and `period`.

| Group | Functions |
|---|---|
| Text | `len`, `lower`, `upper`, `trim`, `substr(s, start[, length])` (zero-based), `concat` (texts, or lists), `contains`, `starts_with`, `ends_with`, `replace`, `pad_left(s, width, fill)`, `format("{0} of {1}", a, b)`, `text(x)` |
| Numbers | `abs`, `round(x, scale[, mode])` (default `half_even`), `floor`, `ceil`, `div(a, b, scale, rounding)`, `min(a, b)`, `max(a, b)`, `clamp(x, lo, hi)`, `decimal(x)` |
| Money | `amount(m)`, `currency(m)`, `money(amount, cur)`, `convert(m, cur, rate_ref)`, `allocate(m, weights)` |
| Dates | `today()`, `now()`, `date(y, m, d)`, `date(text)`, `year`, `month`, `day`, `weekday` (Monday = 1), `add_days`, `add_months`, `days_between(a, b)`, `start_of_month`, `end_of_month`, `to_zone(instant, tz)` |
| Calendars | `is_business_day(d, cal)`, `add_business_days(d, n, cal)`, `next_business_day`, `previous_business_day`, `cutoff(d, time, tz, cal)`; `cal` is the canonical URI of a stored calendar |
| Periods | `period(from, to)`, `contains(period, d)`, `overlaps(p1, p2)` |
| Collections | `any`, `all`, `count`, `sum`, `min`, `max`, `filter`, `map`, `first`, `sort_by` with a lambda; `distinct(list)` |
| References | `ref(uri)` (the body of the object at that URI; `IAM.NOT_FOUND` when there is none), `exists(uri)` |
| Identifiers | `luhn_valid`, `iso7064_mod97_10`, `isin_valid`, `lei_valid`, `iban_valid` |
| Rules | `decide(table, v1, …)` (a decision table inside an expression; logic normally uses `run.decision`) |

### Collections and lambdas

The ten collection functions take a list and a lambda `name -> expression`:

```yaml
- return: >-
    {"books": count(books, x -> true),
     "long": count(books, x -> x.pages > 300),
     "pages": sum(books, x -> x.pages),
     "longest": max(books, x -> x.pages),
     "any_lent": any(books, x -> x.lent_to is not null),
     "titles": sort_by(map(books, x -> x.title), t -> t),
     "first_long": first(books, x -> x.pages > 300)?.title}
```

- `count(xs, x -> true)` is the length of a list (`len` is for text).
- `first(xs, x -> cond)` is the first item that satisfies the condition, or `null`.
- `sum`, `min`, `max` take the lambda that gives the value of an item. Over an empty
  list — or one whose values are all null — each gives `null`; `count` gives 0.
- A lambda variable **must not have the name of a root or of a variable of the
  function** — including variables assigned by `as` or `each` anywhere in the function.
  `count(books, b -> …)` in a function that also has `as: b` is refused; `forge check`
  reports it as `type_error` with the step and the expression. Use short names that
  nothing else has (`x`, `t`).
- An item of a list is read with an index: `ladder[0]`.

<a id="kw-expr-ctx"></a>
## 6.4 The context: `ctx`

`ctx` is read-only (STD-CTX-001). A member is read as `ctx.<member>`: `ctx.principal`.
It has twenty members; the first seven are those a Buk uses.

| Member | Type | Value |
|---|---|---|
| `principal` | text | The DID of the caller. This, not a parameter, says who acts. |
| `role` | text or null | The role the host states for the principal; `null` when it states none. A principal with several roles is decided on all of them by the kernel, but logic reads this one ([P-23](12-pitfalls-and-limits.md#p-23)). |
| `asof` | date | The valid time of the process: the business date. `today()` gives it. |
| `now` | instant | The instant of the process. `now()` gives it. It does not move during the process. |
| `branch` | text | The branch of the process (`main`). |
| `on_behalf_of` | list of text | The principals acted for; absent in a normal call. |
| `process_id` | text | The identifier of the process: the one a client sees with the answer and an administrator finds in the journal. Useful in the `details` of a refusal or as a correlation value. |
| `principal_kind` | text | `human` unless the host states another kind (a service, an agent). |
| `auth_level` | text | The authentication level of the caller; `aal1` unless the host states another. |
| `locale` | text | The locale of the caller; `en-US` unless the host states another. |
| `time_zone` | text | The time zone of the caller; `UTC` unless the host states another. Dates and instants of the kernel do not depend on it; logic may pass it to `to_zone`. |
| `channel` | text | How the call arrived; `api` for a call over UBTP or the REST facade, and unless the host states another. |
| `profile` | text | The profile of the run (`standard`). |
| `tenant`, `vae` | text | The authority of the VAE (both have the same value). |
| `time` | text | The transaction-time coordinate of the reads: always `head` in this implementation. |
| `trigger` | map | What started the process, as the kernel recorded it: `{type: "user"}` for a call of a person or a client, `{type: "schedule", …}` for a schedule, `{type: "job", …}` for a job of the queue. For the kernel's records; a Buk should not branch on it. |
| `input` | any | A value the host passes with the request; absent in a call of a port over the interfaces of [chapter 10](10-external-interfaces.md). |
| `budget_remaining` | map | `{units, instruction_calls}`: the limits of the process **as it started** (6.9). The value is not counted down while the process runs, so it cannot be used to stop a loop in time. |
| `replay` | boolean | `true` when the process is a replay of a recorded process (an administrator's tool); `false` in every call a Buk serves. |

The host that receives a call — never the arguments of the call — states `principal`,
`principal_kind`, `auth_level`, `asof`, `locale`, `time_zone`, `channel`, `profile`,
`on_behalf_of`, `input` and `role`; the kernel sets the rest, and a request that states
one of the rest is refused with `LOGIC.CONTEXT_IMMUTABLE`. Checked by the probe `ctx` of `examples/b-logic`. The clock of `forge test` is
fixed: a test of `kind: buk` with `clock:` runs at that instant.

<a id="kw-logic-capability"></a>
## 6.5 Capabilities

An instruction is called with `do`. Its name is `<family>.<operation>`. Three things must
allow it:

1. **The asset** lists the family, or the full name, in its `capabilities`. Otherwise
   `forge check` reports `undeclared_instruction`, and at run time the call fails with
   `LOGIC.FORBIDDEN_CAPABILITY` (not catchable).
2. **The manifest of the Buk** (`capabilities` of `[buk]` in `forge.toml`) lists every
   capability its assets list. `forge verify` checks this (`capabilities`), and the plan
   of an installation shows the capabilities to the administrator who approves it.
3. **The profile** of the run allows the family: `standard` allows all seven; `strict`
   has no `call` and no `ask`.

Then the **authorization** of the instruction is decided for the principal of the process
(STD-ISA-005): each instruction names an action (`read`, `create`, `update` …) on a class.
What a principal may do through the logic of a port is the subject of
[chapter 04](04-access.md) (and [P-21](12-pitfalls-and-limits.md#p-21)); this chapter names the action of each
instruction. A denied read answers as if the object
did not exist (`IAM.NOT_FOUND`); a denied write is `IAM.DENIED`.

The seven families a capability can name:

| Family | For | Written in `capabilities` |
|---|---|---|
| `commit` | changes of objects and ledger entries | `commit` |
| `read` | reads of one object, its history, its rules, a balance | `read` |
| `search` | queries | `search` |
| `run` | calls of ports, logic, decision tables, workflows | `run` |
| `emit` | events | `emit` |
| `call` | connectors to systems outside | `call`, and `connector:<uri>` for each connector |
| `ask` | a model | `ask` |

The system instructions (`sys.*`) need no capability.

<a id="kw-logic-instruction"></a>
**The instructions the kernel implements** — each is described in 6.6:

| Family | Instructions |
|---|---|
| `commit` | `commit.create`, `commit.update`, `commit.end`, `commit.move`, `commit.link`, `commit.unlink`, `commit.transition`, `commit.append`, `commit.reverse`, `commit.adjust` |
| `read` | `read.get`, `read.history`, `read.timeline`, `read.diff`, `read.effective`, `read.explain`, `read.actions`, `read.balance` |
| `search` | `search.query` |
| `run` | `run.port`, `run.super`, `run.logic`, `run.decision`, `run.validate`, `run.async`, `run.workflow` |
| `emit` | `emit.event` |

<a id="kw-logic-instruction-catalogue"></a>
**The instructions of the catalogue the kernel does not implement itself:**

| Instruction | What happens when logic calls it |
|---|---|
| `call.connector` | Executed by the host services of a Server (6.6.5); in `forge test`, by the mock a test states in `connectors:`. |
| `ask.model` | Executed only on a host that has a model provider configured; `AI.PROVIDER_UNAVAILABLE` or `LOGIC.NOT_AVAILABLE` otherwise (6.6.5). |
| `ask.input` | Not implemented: `LOGIC.NOT_AVAILABLE`. |
| `emit.notify` | Not implemented: `LOGIC.NOT_AVAILABLE`. |
| `search.aggregate`, `search.traverse`, `search.text`, `search.vector` | Not implemented: `LOGIC.NOT_AVAILABLE`. |

An instruction that is not implemented passes `forge check` and fails when it is called
with `LOGIC.NOT_AVAILABLE` ("… is not claimed by this implementation"; catchable). An
instruction name outside the catalogue is the finding `unknown_instruction`.

There is **no `ledger` family**, no `commit.raw` instruction and no `read.view`: the
ledger is written with `commit.append`, `commit.reverse` and `commit.adjust` and read
with `read.balance`; `commit.raw` is the name of a *permission* of protocol clients
([chapter 10](10-external-interfaces.md)), not an instruction; a view payload is a request of a client, not of logic.

**In memory and on PostgreSQL.** The instructions are implemented once, in the kernel,
above the store. Every instruction marked "checked" below is run by the tests of
`examples/b-logic` and `examples/b-ledger`, which pass with `forge test` (in memory) and
with `forge test --backend postgres`. No instruction is implemented on one store only.

<a id="kw-logic-instruction-arg"></a>
## 6.6 The instructions

For each instruction: its clause, the action that is authorized, the arguments (`?` marks
an optional one), the result as the code returns it, the errors a Buk meets, and an
example. A *target* is an object identifier (a UUID) or a canonical URI
(`ubos://acme/Book/dune`) of the own VAE; anything else is `MODEL.INVALID_VALUE`
("a target is a URI or an object id"), and a target that names no object is
`IAM.NOT_FOUND`.

### 6.6.1 `commit.*` — changes

Changes are **staged**, not written: they are validated and committed together when the
entry function returns. The validations of the classes, the keys, the constraints of the
fields and the field rules of the lifecycle are checked at that commit, so their errors
(`RULE.VALIDATION_FAILED`, `MODEL.KEY_CONFLICT`, `MODEL.CONSTRAINT_VIOLATED`,
`FLOW.FIELD_RULE_VIOLATED` …) end the call *after* the function returned and cannot be
caught by a `try` in it. A later instruction of the same process sees the staged state:
`read.get` gives the staged body, `run.port` the staged lifecycle state.

#### `commit.create`

STD-ISA-010 · action `create` on the class · checked by `b-logic` (`add_book`).

| Argument | Type | Meaning |
|---|---|---|
| `class` | text | The class name (`'"Book"'`) or its URI. |
| `fields` | map | The body of the new object. |
| `slug`? | text | The last part of the URI of the object. Default: the object identifier. |
| `valid`? | map | `{from: <date>}`: the start of the validity. Default: `ctx.asof`. |
| `object_id`? | uuid | Refused in a normal process ("object_id is given by import processes only"). |

Result: `{object_id, version: null, uri}`. The identifier is generated by the kernel; the
version is not known before the commit. `uri` is the canonical URI, for a reference field
of another object.

```yaml
- do: commit.create
  args: {class: '"Book"', slug: 'slug', fields: {title: 'params.title', pages: 'params.pages', shelf: 'self_id', added_at: 'now()', loans: 0}}
  as: created
```

A class with a lifecycle starts in the `initial` state; `fields` never names the state.
Errors at the commit: `MODEL.CONSTRAINT_VIOLATED` (a field constraint; details
`null`, message such as "below min"), `MODEL.KEY_CONFLICT` (a key of the class is taken),
`MODEL.REFERENCE_INVALID`, `MODEL.ABSTRACT_INSTANTIATION`, `RULE.VALIDATION_FAILED`.

#### `commit.update`

STD-ISA-011 · action `update` on the class of the target · checked by `b-logic` (`lend`).

| Argument | Type | Meaning |
|---|---|---|
| `target` | target | The object. |
| `set` | map | The fields to change; `null` clears a field. Fields not named keep their value. |
| `base`? | version | The version the update is based on. Default: the version this process read. |
| `timeline`? | map | `{op, from, to?}`: a change of the valid-time timeline instead of the head. Not exercised by the examples. |

Result: `{version: null}`.

```yaml
- {do: read.get, args: {target: 'self_id'}, as: b}
- {do: commit.update, args: {target: 'self_id', set: {lent_to: 'params.member', due_on: 'due'}}}
```

**Read before you write.** Without `base`, the object must have been read by the process
(`read.get`) or created by it; otherwise the update fails with
`MODEL.DECLARATION_INCOMPLETE` ("the base is required when the object was not read").
This ([P-6](12-pitfalls-and-limits.md#p-6)) is why every port function of the samples starts with
`{do: read.get, args: {target: 'self_id'}, as: …}`. The read also puts the object into
the read set: if another commit changed it meanwhile, this commit fails with
`TXN.HEAD_MOVED` (and runs again when the function is `retryable`).

The lifecycle state is not a field: `set: {state: …}` is `FLOW.STATE_DIRECT_WRITE`; use
`commit.transition`. A second update of the same object in one process is merged into the
first.

#### `commit.end`

STD-ISA-012 · action `end` · checked by `b-logic` (`withdraw` with `discard`).

| Argument | Type | Meaning |
|---|---|---|
| `target` | target | The object. |
| `from`? | date or instant | When the validity ends. Default: `ctx.asof`. |
| `base`? | version | As for `commit.update`. |
| `reason`? | text | Accepted and ignored by this implementation. |

Result: `{version: null}`. The object keeps its history; a read at a time from the end on
answers `QRY.NOT_FOUND_AT_TIME`, and a query no longer lists it. `MODEL.REFERENCE_RESTRICTED`
when another object refers to it through a relationship with `on_end: restrict`.

#### `commit.move`

STD-ISA-013 · action `update` · checked by `b-logic` (`rename`).

| Argument | Type | Meaning |
|---|---|---|
| `target` | target | The object. |
| `slug` | text | The new slug. |
| `base`? | version | As for `commit.update`. |

Result: `{version: null}`. The canonical URI of the object changes; its identifier does
not, which is why links that logic follows hold identifiers.

#### `commit.link` and `commit.unlink`

STD-ISA-016 · action `update` on the class of `from` · checked by `b-logic` (`feature`).

| Argument | Type | Meaning |
|---|---|---|
| `from` | target | The object that holds the relationship field. |
| `relationship` | text | The name of a field declared with `relationship`. |
| `to` | target | The object linked. |
| `attributes`?, `valid`? | map | Accepted and ignored by this implementation. |

Result: `{link: null}`. The field receives the canonical URI of `to`: for a list field
(`one_to_many`, `many_to_many`) the URI is appended (once) or removed; for a single
reference it is set, or cleared by `commit.unlink`. A field that is not a relationship is
`MODEL.REFERENCE_INVALID`.

```yaml
- {do: commit.link, args: {from: 'self_id', relationship: '"featured"', to: 'params.book'}}
```

#### `commit.transition`

STD-ISA-017 · no action of its own (the port was authorized) · checked by `b-logic`
(`lend`, `give_back`, `withdraw`).

| Argument | Type | Meaning |
|---|---|---|
| `target` | target | The object. |
| `transition` | text | A transition of the lifecycle of its class. |

Result: `{from, to}`: the state left and the state reached.

```yaml
- {do: commit.transition, args: {target: 'self_id', transition: '"lend"'}, as: moved}
```

A transition can only be made **by the logic of the port that names it**: the port
declares `transition: lend`, and its function calls `commit.transition` with `"lend"` on
`self_id` ([P-7](12-pitfalls-and-limits.md#p-7)). From any other function it fails with `FLOW.TRANSITION_NOT_ALLOWED`
(details `{transition, message: "the port does not name the transition"}`). To move
another object, call the port of that object with `run.port`.

Errors: `FLOW.TRANSITION_NOT_ALLOWED` (the transition does not leave the current state;
details `{transition, from}`), `FLOW.GUARD_FAILED` (a guard of the transition),
`FLOW.EFFECT_FAILED` (an entry or exit effect failed; details `{state, effect, code}`),
`FLOW.FIELD_RULE_VIOLATED` (a field the target state requires is empty).

#### `commit.append`

STD-ISA-014 · action `append` on the ledger class · checked by `b-ledger` (`earn`).

| Argument | Type | Meaning |
|---|---|---|
| `class` | text | A class of `kind: ledger`. |
| `ledger_key` | map | The fields of the ledger key (`ledger.key` of the class) with their values: the account. |
| `fields` | map | The body of the entry; it repeats the key fields. |
| `valid_at`? | date or instant | The posting date. Default: `ctx.asof`. |
| `posting_group`? | text | Entries of one group in one commit must balance when the class is `double_entry` (`LEDG.UNBALANCED`). |
| `source_refs`? | list of URIs | What the entry was derived from. |

Result: `{entry_id}`.

```yaml
- do: commit.append
  args:
    class: '"PointsEntry"'
    ledger_key: {member: 'this.code'}
    fields: {member: 'this.code', points: 'decimal(params.points)', reason: 'params.reason'}
    valid_at: 'today()'
  as: posted
```

An entry is never updated (`LEDG.IMMUTABLE_ENTRY`). A posting into a closed period is
`LEDG.PERIOD_CLOSED`. Entries are not objects: `search.query` on a ledger class is
refused (`QRY.INVALID_QUERY`); read totals with `read.balance`.

#### `commit.reverse` and `commit.adjust`

STD-ISA-015, STD-KIND-023 · action `correct` on the ledger class · checked by `b-ledger`
(`undo`, `correct`).

| Instruction | Arguments | Effect |
|---|---|---|
| `commit.reverse` | `entry` (entry identifier), `reason` (text), `valid_at`? | Appends an entry with every amount negated; the entry stays. |
| `commit.adjust` | `corrects` (a list of **one** entry identifier), `fields` (map), `reason` (text), `valid_at`? | Appends a further entry with the body `fields` that is marked as a correction of the entry. It does **not** cancel the entry: `fields` holds the difference. |

Result of both: `{entry_id}` of the new entry. `reason` is required by the catalogue and
not stored by this implementation.

```yaml
- {do: commit.reverse, args: {entry: 'params.entry', reason: '"undone"'}, as: r}
```

Errors: `LEDG.ALREADY_REVERSED` (a second reversal of one entry),
`LEDG.REVERSAL_NOT_REVERSIBLE` (a reversal of a reversal), `IAM.NOT_FOUND` ("unknown
entry"), `MODEL.INVALID_VALUE` when `corrects` does not hold exactly one entry.

### 6.6.2 `read.*` — reads

Reads are made at the **snapshot** of the process: the state of the branch when the
process started, plus what the process staged itself. They are authorized as `read` on
the class (or the action named); what the principal may not read answers as absent.

#### `read.get`

STD-ISA-030 · action `read` · checked by `b-logic` (probe `get`).

| Argument | Type | Meaning |
|---|---|---|
| `target` | target | The object. |
| `fields`? | list of text | Return only these fields. |
| `schema_version`? | integer | Accepted and ignored: logic reads in the schema version of its Buk ([chapter 09](09-upgrades.md)). |

Result:

```json
{"object_id": "aabac3b2-…", "class": "Book", "slug": "dune", "uri": "ubos://acme/Book/dune",
 "state": "available", "version": "sha256:4d01…",
 "fields": {"title": "Dune", "pages": 612, "price": "9.5", "loans": 0},
 "valid": {"from": "2026-03-02", "to": null},
 "resolved_from": {"branch": "main", "commit": "sha256:f13e…"}}
```

`state` is present when the class has a lifecycle. For an object the process has created
or updated, the result is the staged body with `version: null`, `valid: null` and
`pending: true` (and no `state`: read the state before changing the object, or keep it in
a variable).

Errors: `IAM.NOT_FOUND` (no such object, or not visible), `QRY.NOT_FOUND_AT_TIME` (the
object has no validity at `ctx.asof`: not yet valid, or ended).

The expression functions `ref(uri)` and `exists(uri)` are reads as well:
`ref("ubos://acme/Shelf/main").name`, `exists("ubos://acme/Shelf/none")` is `false`.

#### `read.history`

STD-ISA-031 · action `read_history` · checked by `b-logic` (probe `history`).

Arguments: `target`; `from_time`?, `to_time`? (instants: the transaction-time window).
Result: `{commits: [{cseq, tx_time, ops: [{kind, from}]}]}`, oldest first — one item per
commit that changed the object, with the kind of each operation (`create`, `update`,
`end` …) and the valid-time start it applies from. The bodies are not part of it.

#### `read.timeline`

STD-ISA-032 · action `read` · checked by `b-logic` (probe `timeline`).

Arguments: `target`; `valid_from`?, `valid_to`? (the valid-time range; default: from the
first segment on); `time`? is accepted and ignored. Result:
`{segments: [{from, to, fields}]}`: the bodies of the object along valid time.

#### `read.diff`

STD-ISA-033 · action `read` · checked by `b-logic` (probe `diff`).

Arguments: `scope` (a target: the object), `a` and `b` (coordinates
`{branch?, time}` where `time` is a commit sequence number, as `read.history` gives it in
`cseq`); `summary_only`? is accepted and ignored. Result:
`{entries: [{object_id, class, op}]}` with `op` `added`, `changed` or `removed`: what
happened to the object between the two commits.

#### `read.effective`

STD-ISA-034 · action `reflect` on the class · checked by `b-logic` (probes `class`,
`cascade`).

| `what` | `target` | Result |
|---|---|---|
| `"class"` | a class name | The effective declaration of the class: `{kind, linearization, fields: {name: decl}, ports: {name: decl}, lifecycle, write_policy, …}`. |
| `"declarations"` | an object | `{properties, bindings}`: the governance-sheet declarations in force for the object. |
| `"descriptor"` | a class name | The BPU descriptor of the class: `{class: {name, class_version}, fields, ports, events, …}`. |

Another `what` is `MODEL.INVALID_VALUE`.

#### `read.explain`

STD-ISA-035 · action `explain` · checked by `b-logic` (probes `validation`, `decision`).

| `kind` | Further arguments | Result |
|---|---|---|
| `"validation"` | `target` | `{violations, warnings}` of the changes this process staged for the object (as `run.validate` with `target`). |
| `"decision"` | `target`, `property` (a port name) | The decision the access and approval rules give for the caller on that port: `{outcome, bindings, explanations}` with `outcome` `allow`, `deny` or `require`. |
| `"cascade"` | `target`, `property` (a sheet property) | The explanation of the cascade for that property. |

Another `kind` is `LOGIC.NOT_AVAILABLE` (lineage explanations are not implemented).
`depth`? is accepted and ignored.

#### `read.actions`

STD-ISA-036 · action `read` · checked by `b-logic` (probe `actions`).

Argument: `target`. Result: the ports of the object and whether the caller can call each
now:

```json
{"state": "available", "actions": [
  {"port": "lend", "kind": "command", "available": false, "reason": "guard",
   "guards": ["params.days <= 28"], "transition": "lend", "to": "lent"},
  {"port": "give_back", "kind": "command", "available": false, "reason": "state", "transition": "give_back", "to": "available"},
  {"port": "rename", "kind": "command", "available": true}]}
```

`reason` is `state` (not available in the lifecycle state), `guard` (a guard fails or
cannot be decided without parameters) or a permission reason.

#### `read.balance`

STD-ISA-037 · action `read` on the ledger class · checked by `b-ledger` (`total`).

| Argument | Type | Meaning |
|---|---|---|
| `class` | text | A class of `kind: ledger` (`MODEL.REFERENCE_INVALID` otherwise). |
| `ledger_key` | map | The account. |
| `asof`? | date | The valid date. Default: `ctx.asof`. |

Result: `{totals: {<amount field>: <total>}, entries: <count>, asof}`. A decimal amount
totals to a decimal text (`"0"` without entries); a money amount to a list per currency.

```yaml
- do: read.balance
  args: {class: '"PointsEntry"', ledger_key: {member: 'params.code'}}
  as: account
- {return: 'floor(decimal(account.totals.points))'}
```

The total is that of the snapshot: an entry this process appended is **not** in it. In a
`serializable` function the total is part of the read set (6.8).

### 6.6.3 `search.*` — queries

#### `search.query`

STD-ISA-080, STD-EXPR-010, -011 · action `read` on the class of `from` · checked by
`b-logic` (`books`, `statistics`, probe `q_page`).

`query` is a query object (`DAT-Query`) or its text; `coordinates` is not implemented
(`LOGIC.NOT_AVAILABLE` when given).

| Member of `query` | Type | Meaning |
|---|---|---|
| `from` | text | The class; its subclasses are included. |
| `only`? | boolean | `true` excludes the subclasses. |
| `where`? | text | An L1 boolean expression over `this` — the object each row is tested on. An object whose `where` is `null` is excluded. |
| `states`? | list of text | Only objects in these lifecycle states. |
| `order_by`? | list | `[{path: "this.title", dir: "asc"}]`; `dir` is `asc` (default) or `desc`. The object identifier breaks ties. |
| `limit`? | integer | Page size, 1 to 1000; default 100 ([P-9](12-pitfalls-and-limits.md#p-9)). |
| `cursor`? | text | The `cursor` of the previous page. |
| `select`?, `group_by`?, `aggregates`? | | Accepted, but of no use through this instruction: see below. |

Result: `{items: [<object id>, …], evaluated_at, cursor?}`. **`items` are object
identifiers**, not bodies: read each with `read.get`. `cursor` is present only when
there are more items.

The members of `query` are templates like every argument, so the **`where` text is itself
the result of an expression**: build it with `concat`, quoting text values.

```yaml
- do: search.query
  args:
    query:
      from: '"Book"'
      where: 'concat("this.shelf == \"", self_id, "\"")'
      order_by: [{path: '"this.title"', dir: '"desc"'}]
      limit: 100
  as: found
- each: id
  in: 'found.items'
  body:
    - {do: read.get, args: {target: 'id'}, as: b}
```

The text form is `from <Class> [only] where <expr> order by <path> [asc|desc] limit n`:
`query: 'concat("from Book where this.shelf == \"", self_id, "\"")'`.

Things to know:

- `this` inside `where` is the *row*, not the object of the port. Values of the port go
  into the text with `concat`. An instant is written as a literal:
  `concat("this.start < t'", text(params.hi), "'")`. Never put a text that a caller
  controls into a `where` without checking its form first: it becomes part of an
  expression.
- A path in `order_by` is written with `this.` (`"this.title"`); `"title"` alone is
  `LOGIC.TYPE_ERROR` ("unknown name title").
- A query sees the committed snapshot: objects this process created are **not** found.
- `group_by` and `aggregates` are computed by the kernel but not returned by this
  instruction: the result has `items: null`. Aggregate in the logic over the bodies read,
  or keep a total in a ledger. `select` does not change the result either.
- Candidates come from a field index when a comparison of the `where` gives a key range
  of an indexed field, otherwise from a scan of the class within the scan budget of the
  profile. Past the budget the query is refused with `QRY.SCAN_LIMIT`; its details name
  the budget, the estimate and a suggested index (`{budget, estimated, class,
  suggested_index}`).
- In a `serializable` function the result of the query is part of the read set (6.8).

#### `search.aggregate`, `search.traverse`, `search.text`, `search.vector`

STD-ISA-081 … -084. In the catalogue, not implemented: a call fails with
`LOGIC.NOT_AVAILABLE` (checked by `b-logic`, probe `aggregate`).

### 6.6.4 `run.*` — calls

#### `run.port`

STD-ISA-050 · the permission the port declares, on the class of the target · checked by
`b-logic` (`lend_many`).

| Argument | Type | Meaning |
|---|---|---|
| `target` | target | The object. |
| `port` | text | A port of its class. |
| `params` | map | The parameters; `{}` for none (the member is required). |

Result: what the function of the port returns.

```yaml
- {do: run.port, args: {target: 'id', port: '"lend"', params: {member: 'params.member', days: 14}}, as: r}
```

The kernel treats the call as a port call, in this order: the port exists
(`MODEL.PORT_NOT_IMPLEMENTED`: "no port …"); it is available in the lifecycle state of the
object (`FLOW.PORT_UNAVAILABLE`, details `{port, state}`); the principal has its
permission; the decisions of the governance sheets (`RULE.DECISION_DENIED`,
`RULE.DECISION_REQUIRES`); the guards of the port (`FLOW.GUARD_FAILED`, details
`{port, failed: [{guard}]}`); then the function runs — in the **same process**: its
changes are part of the same commit, and its failure fails the caller unless caught.

A port called on an object the process has created or changed sees the staged state.
One exception to know: the *decisions* (approval rules) of a port are not evaluated when
the target was created or changed earlier in the same process, so a governed port called
by `run.port` on a fresh object runs without its approval. The rooms Buk therefore lets
a workflow step call the governed port instead ([P-11](12-pitfalls-and-limits.md#p-11)). BPA 1.0.1 states this
exception in the clause (`verify/drafts/bpa-1.0.1/`, finding 5).

#### `run.super`

STD-ISA-051 · checked by `b-logic` (`lend_rare`).

No arguments. Inside the function of a port that a subclass overrides, it runs the
implementation of the next class in the linearization, with the same object and the same
parameters, and gives its result. Outside a port: `MODEL.PORT_NOT_IMPLEMENTED`.

```yaml
lend_rare:
  params: [member, days]
  body:
    - if: 'params.days > 7'
      then: [{fail: RULE.VALIDATION_FAILED, message: "rare_book: a rare book is lent for at most 7 days", details: {fields: '["days"]'}}]
    - {do: run.super, as: r}
    - {return: 'r'}
```

#### `run.logic`

STD-ISA-052 · action `execute`.

Arguments: `asset` (the name of another asset), `function`, `args` (a list). It runs an
exported function of an asset that the calling asset lists in `imports` as
`{name, version}` with the **version hash** of that asset
(`LOGIC.FORBIDDEN_CAPABILITY` "the asset is not among the imports" otherwise). The called
function has no `this` and no `self_id`.

Forge offers no way to learn the version hash of an asset while writing a Buk, so
`run.logic` is of no practical use to a Buk today; it is not exercised by the examples.
Inside one asset use `call`; across objects use `run.port`.

#### `run.decision`

STD-ISA-053 · action `evaluate` on the table · checked by `b-ledger` (`balance`).

| Argument | Type | Meaning |
|---|---|---|
| `table` | target | An object of a decision-table class. |
| `inputs` | map | The inputs the table declares. |
| `asof`? | date | The version of the table valid at this date. Default: `ctx.asof`. |

Result: the outputs. With the hit policy `unique` or `first`, a map of the outputs of the
row (`tier.tier`, `tier.discount`); with `collect`, a list of such maps.

```yaml
- do: run.decision
  args: {table: '"ubos://acme/PointsTable/bledger-tiers"', inputs: {points: 'points'}}
  as: tier
```

Errors: `RULE.NO_MATCH` (no row matches), `RULE.MULTIPLE_MATCH` (several rows match under
`unique`), `IAM.NOT_FOUND` ("unknown decision table").

#### `run.validate`

STD-ISA-054 · action `read` on the objects named · checked by `b-logic` (probe
`validate`, and `validation` through `read.explain`).

Arguments: `changes` (a list of changes `{op, class, object_id, slug, body}` to validate
without staging them) **or** `target` (validate what this process staged for that
object). Result: `{violations, warnings}` — the violations of the validations of the
classes, each an explanation with the rule and the fields. A change that breaks a field
*constraint* is not a violation in the list: it fails the instruction with
`MODEL.CONSTRAINT_VIOLATED`.

#### `run.async`

STD-ISA-055 · checked by `b-logic` (probe `async`: the job identifier only).

| Argument | Type | Meaning |
|---|---|---|
| `target` | target | The object. |
| `port` | text | The port to call later. |
| `params` | map | Its parameters. |
| `not_before`? | instant | The earliest time. |
| `priority`?, `idempotency_key`? | | Accepted and ignored by this implementation. |

Result: `{job_id}`. The call is not made now: an effect of type `Job` is released with
the commit of the process, and the job queue of the Server calls the port in a process of
its own. If this process fails, no job exists. `forge test` records the effect but runs
no job queue.

#### `run.workflow`

STD-ISA-056 · action `execute` on the class `WorkflowDefinition`, and the start of that
workflow · checked by `b-ledger` (`welcome`).

| Argument | Type | Meaning |
|---|---|---|
| `definition` | target | A `WorkflowDefinition` object (the Buk ships it in `sheets/`). |
| `variables`? | map | The variables of the instance. |
| `instance_id`? | uuid | The identifier of the instance. Default: generated. |

Result: `{instance_id, definition_version}`.

```yaml
- do: run.workflow
  args:
    definition: '"ubos://acme/WorkflowDefinition/bledger-welcome"'
    variables: {member: 'self_id', points: 50}
  as: started
```

The instance is created **in the commit of the process** — a process that fails leaves
none — and is advanced after that commit; its steps run in processes of their own, as the
principal who started it. So the port that starts a workflow does not see what the
workflow does, and a refusal inside the workflow does not undo the port.

**Who may start a workflow** (DEC-141, DEC-142). On a Server that computes grants from
policies, a start needs the action `workflow.start`, and the kernel decides it **per
workflow**: a grant of `workflow.start` to the users of a Buk lets them start the
workflows of that Buk, and a start of another package's workflow from outside is refused.
A Buk whose ports start a workflow therefore ships a policy that permits
`workflow.start` to the roles that call those ports (see `rooms-approval-start` in
`buks/rooms/v1.0/sheets/access.yaml`). `run.workflow` from logic is authorized by
`execute`, which the logic policy of a Buk grants to its own logic; logic can therefore
name the workflow of another package, which is left as it is in BPA 1.0 because logic is
code verified at installation. Both points go to BPA 1.0.1 as one clause finding
(`verify/drafts/bpa-1.0.1/`, finding 7). Start only your own workflows.

Errors: `IAM.NOT_FOUND` (no such definition), `MODEL.INVALID_VALUE`,
`MODEL.DECLARATION_INCOMPLETE`.

### 6.6.5 `emit.*`, `call.*`, `ask.*` and `sys.*`

#### `emit.event`

STD-ISA-070 · action `emit` on the class of the subject · capability `emit` · checked by
`b-logic` (probes `event`, `bad_event`).

Arguments: `type` (an event name), `subject` (a target), `payload` (a map; required, `{}`
for none). Result: `{event_id}`. The event is released with the commit of the process and
delivered to subscriptions; a failed process emits nothing.

The type must be declared by the class of the subject or one of its parents, in the
member `events` of the class declaration — `events: [{name: book_seen, description: …}]`
— otherwise `EVT.UNKNOWN_EVENT_TYPE`.

```yaml
- {do: emit.event, args: {type: '"book_seen"', subject: 'params.book', payload: {by: 'ctx.principal'}}}
```

#### `emit.notify`

STD-ISA-071. Not implemented: `LOGIC.NOT_AVAILABLE` (checked by `b-logic`, probe `notify`).

#### `call.connector`

STD-ISA-090 · action `invoke` on the connector · capabilities `call` **and**
`connector:<canonical URI of the connector>`.

Arguments: `connector` (the URI or identifier of a `Connector` object), `operation`,
`request` (a map), `when` (`"now"` or `"after_commit"`), `idempotency_key`?. With
`when: now` the result is the response of the connector, recorded in the journal of the
process; with `after_commit` the call is an effect and the result is `{effect_id}`.
Errors: `LOGIC.CONNECTOR_UNAVAILABLE`, `LOGIC.CONNECTOR_ERROR`,
`LOGIC.EGRESS_NOT_ALLOWED`, `LOGIC.CLASSIFICATION_EGRESS_DENIED`,
`LOGIC.FORBIDDEN_CAPABILITY` ("the asset does not list the connector").

Documented from the code; not exercised by the examples of this chapter. In `forge test`
a test mocks connectors with its `connectors:` member.

#### `ask.model` and `ask.input`

STD-ISA-100, -101. `ask.model` runs only on a host that has a model provider configured
(`AI.PROVIDER_UNAVAILABLE` otherwise; `LOGIC.NOT_AVAILABLE` without host services).
`ask.input` is not implemented for the host tier: `LOGIC.NOT_AVAILABLE`. Neither is
exercised by the examples.

<a id="kw-logic-system"></a>
#### `sys.uuid` and `sys.random_bytes`

System instructions: no capability, no authorization. Checked by `b-logic` (probes
`uuid`, `random`).

| Instruction | Arguments | Result |
|---|---|---|
| `sys.uuid` | none | A UUID as text (36 characters). |
| `sys.random_bytes` | `n` (1 to 1024) | `n` bytes as lowercase hexadecimal text. |

Both come from the recorded seed of the process, so a replay of the process gives the
same values.

`adapter.observe` is a third system instruction. It exists for the conformance tests of
the standard, which use it to observe the adapter of an implementation; it has no use in
a Buk.

## 6.7 One process, one snapshot, one commit

| Fact | Consequence |
|---|---|
| The process reads one snapshot of the branch. | What other callers commit while it runs is not seen. |
| Its own staged changes are seen by `read.get` and `run.port`, not by `search.query` and `read.balance`. | After `commit.create`, find the new object by the `object_id` of the result, not by a query. |
| `this` is the body at the start of the function. | After `commit.update` read again, or keep the new value in a variable. |
| `ctx.now` and `today()` are fixed. | Two calls of `now()` give the same instant. |
| All changes are committed together when the entry function returns. | There is no partial result: a `fail` anywhere commits nothing — including the changes of ports called with `run.port`. |
| Validations and constraints are checked at that commit. | Their errors cannot be caught by `try`. |
| Workflows, jobs and events start after the commit. | They are not part of the transaction and do not undo it. |

## 6.8 `serializable` and `retryable`

By default a commit checks that the **objects the process read** (`read.get`) were not
changed by another commit meanwhile (`TXN.HEAD_MOVED`). That does not protect a rule over
a *set*: "no other booking overlaps", "the balance covers the points". Two calls at the
same moment both read the same set, both pass the check, and both commit.

```yaml
spend:
  params: [points]
  serializable: true
  retryable: true
  body:
    - {do: read.get, args: {target: 'self_id'}, as: m}
    - {call: total, args: ['this.code'], as: available}        # read.balance
    - if: 'params.points > available'
      then: [{fail: RULE.INVARIANT_VIOLATED, message: "insufficient_points: the balance is lower than the points to spend", details: {fields: '["points"]', requested: 'params.points', available: 'available'}}]
    - do: commit.append
      args: {class: '"PointsEntry"', ledger_key: {member: 'this.code'}, fields: {member: 'this.code', points: 'decimal(0 - params.points)', reason: '"spent"'}, valid_at: 'today()'}
```

- `serializable: true` (STD-TXN-022): the totals read with `read.balance` and the results
  of the queries of the process are read again at its commit. If one differs, the commit
  fails with `TXN.READ_SET_CHANGED`.
- `retryable: true` (STD-TXN-023): on `TXN.HEAD_MOVED` or `TXN.READ_SET_CHANGED` the whole
  call runs again on the new state, up to 5 attempts. The second run finds the balance
  the first call left and is accepted or refused on it.

Use both on a port whose check reads a total or a query result and whose write would make
that check false for a second caller. A `retryable` function must be safe to run twice:
it has no effect outside its commit (a connector call with `when: now` would be made
twice). `tests/concurrency.yaml` of `examples/b-ledger` runs four calls at the same
moment on 100 points, 40 each: two commit and two are refused with
`RULE.INVARIANT_VIOLATED`.

<a id="kw-logic-limit"></a>
## 6.9 Limits

A process is metered: every statement costs 1 unit, every instruction its base cost (10
for a read, 20 for a query, 30 to 50 for a change) plus a cost per item, every operator
and function call of an expression at least 1 (STD-CTX-004, STD-EXPR-004). A profile has
six limits (`profile_limits` of the catalogue):

| Limit | What it counts | `standard` | `strict` | `agent` | `batch` | `simulation` |
|---|---|---|---|---|---|---|
| `units` | the metered cost of the whole process | 10,000,000 | 1,000,000 | 20,000,000 | 500,000,000 | 1,000,000,000 |
| `instruction_calls` | the `do` statements executed | 10,000 | 1,000 | 20,000 | 5,000,000 | 50,000,000 |
| `changes` | the changes staged for the commit | 100,000 | 1,000 | 5,000 | 100,000 | 100,000 |
| `depth` | the nesting of calls (`call`, `run.port`, `run.logic`) | 32 | 16 | 16 | 32 | 32 |
| `connector_calls` | the calls of `call.connector` | 50 | 0 | 20 | 10,000 | 0 |
| `model_calls` | the calls of `ask.model` | 5 | 0 | 50 | 1,000 | 0 |

`model_calls` is a limit of the catalogue that this implementation carries and does not
count: no code compares it. The other five are enforced.

A Buk's asset states `standard`, so the first column is what applies to it. A caller may
lower a limit for its call, never raise it.

Past a limit the call fails with `LOGIC.LIMIT_EXCEEDED`, which cannot be caught. The limit
that a Buk meets first is `instruction_calls`: a loop that does `read.get` for every item
of a query of 1000 rows uses 1000 of the 10,000. Keep lists that logic walks small, and
keep totals in a ledger instead of summing objects.

## 6.10 What `forge check` checks in logic, and what it does not

`forge check` runs the static analysis of the verification gate (STD-CTX-024) on every
asset:

| Checked | Finding |
|---|---|
| every statement has one kind | `forbidden_construct` |
| every `do` names an instruction of the catalogue | `unknown_instruction` |
| the asset lists the capability of every `do` | `undeclared_instruction` |
| every `call` names a function of the asset | `unknown_function` |
| recursion declares `max_depth` | `unbounded_recursion` |
| nesting and size | `nesting_depth`, `source_size` |
| every expression parses and type-checks: the `value` of a `let`, `if`, `in`, `repeat`, `return`, every text in the `args` of `do` and `call` and in the `details` of `fail` | `type_error` |
| the manifest grants every capability the asset lists | `capability_not_granted` |
| the `impl` of every port names an exported function | `port_impl_missing` |
| `abi` equals that of the project | `abi` |

An expression is checked as the interpreter checks it when the statement runs
(DEC-148): `this` has the fields of the class whose port names the function, `params`
the parameters of the function and of that port, and a variable is known from the
statement that binds it. `this.titel`, `params.resolutoin`, a parameter written without
`params.`, and a text in `args` that is not an expression (`transition: 'start'` for
`'"start"'`) are findings. A function named by the ports of several classes is checked
against each, and an expression is a finding when it fits none; a function no port
names is checked for its syntax and its variables only.

Not checked before the logic runs:

- the members of a value whose type is not known: the result of an instruction or of a
  `call` (`me.fields.titel`), a parameter (`params.amount` is untyped in logic);
- a parameter the port declares and the function does not list in its `params`: it is
  there only when the caller sends it;
- the criteria of `search.query` (`where` is a text built at run time);
- the arguments of an instruction (unknown or missing members);
- whether an instruction is implemented.

A `type_error` finding names the function, the step, the expression and the position
([chapter 11](11-errors.md) §11.3): `function "resolve", step 2.then.1 (fail
MODEL.CONSTRAINT_VIOLATED), details.title: expression …`. The usual causes: `/` (use
`div`), a lambda variable with the name of another variable, an unbalanced quote, a
single-quoted date literal inside a single-quoted YAML string, a text without its inner
quotes.

Because the rest is found only at run time, **every function needs a test that runs it**
([chapter 08](08-tests.md)): a shipped scenario that calls each port once catches all of the above.

## 6.11 Changes with BPA 1.0.1 and 1.1

This chapter describes BPA 1.0. The erratum is drafted in `verify/drafts/bpa-1.0.1/` and
not applied. Its findings 4, 5 and 7 are BPA 1.0.1; finding 2 adds a feature and is
BPA 1.1 (DEC-143; [chapter 12](12-pitfalls-and-limits.md) states which version changes
what). What they change for logic:

| Finding | Version | Change for logic |
|---|---|---|
| 4 | 1.0.1 | The parameters of a port call are checked against their declarations before the logic runs. Own checks of the form of a parameter become redundant, not wrong. |
| 5 | 1.0.1 | The exception of 6.6.4 — no decision for `run.port` on an object changed in the same process — is stated in STD-ISA-050. |
| 7 | 1.0.1 | `workflow.start` is decided per workflow (already so in the kernel, DEC-141); the rule for `run.workflow` from logic is stated (DEC-142). |
| 2 | 1.1 | A command port may declare `on_end`: a port the kernel calls when a pending change of the call ends (approved, rejected, withdrawn, expired …). Until then a Buk learns the end of an approval only through its own ports and workflows. |

## 6.12 Checklist

- [ ] Every port function starts with `{do: read.get, args: {target: 'self_id'}, as: …}`.
- [ ] Every text literal has both quotes: `'"Book"'`.
- [ ] Every condition on a value that may be missing says `is null` / `is not null`.
- [ ] No `/`; `div(a, b, scale, rounding)` instead.
- [ ] Lambda variables have names no other variable has.
- [ ] `fail` uses a registered code; the message starts with `reason_name:`; values and
      `fields` are in `details`.
- [ ] Checks come before writes; nothing relies on `try` undoing a change.
- [ ] A port whose check reads a query or a balance and then writes is `serializable`
      and `retryable`.
- [ ] `commit.transition` is called only by the function of the port that names the
      transition.
- [ ] The asset and `forge.toml` list every capability used.
- [ ] Every function is run by at least one test.

# 11. Errors: what they mean and how to fix them

A Buk author meets errors in three places:

1. **`forge check`** prints *findings* about the sources (11.1 – 11.3);
2. **`forge test`** and **`forge verify`** print the failing step with the *error code*
   the kernel answered (11.4, 11.6);
3. a **running Server** answers a call with an error code (11.5 – 11.7).

The codes are those of the registry of the standard, STD-ERR-002
(`standard/spec/17-errors.md`): `AREA.NAME`, each with a fixed meaning, an HTTP status,
and the marks *retryable* and *catchable*. A Buk cannot add codes. The findings of
`forge check` are derived from `crates/ubos-forge/src/check.rs`,
`crates/ubos-forge/src/static_checks.rs` and the analyser of the verification gate
(`crates/ubos-dvm/src/verification.rs`); the messages quoted in this chapter were
produced by breaking the example Buks of chapters [06](06-logic.md) and
[09](09-upgrades.md) on purpose, and by the corpus of seeded defects
`crates/ubos-forge/tests/check_corpus/` (one small project per kind of defect).

## 11.1 Reading a finding of `forge check`

```
model/library.yaml: error [MODEL.UNKNOWN_TYPE] number
logic/points.yaml: error [undeclared_instruction] asset bledger.logic: undeclared_instruction function "balance", instruction "run.decision"
model/x.yaml:3: error [parse] did not find expected '-' indicator at line 3 column 4, while parsing a block collection at line 2 column 3
model/tickets.yaml: error [guard_invalid] class Ticket, port "resolve", guard 1: `ctx.principal == this.assigne`: unknown member assigne (position 21)
logic/tickets.yaml: error [type_error] asset ref.tickets.logic, function "resolve", step 2 (do commit.update), args.set.resolution: expression `params.resolutoin`: unknown member resolutoin (position 6)
forge check: 3 classes, 1 assets, 2 seed changes, 2 tests; 7 findings, 7 errors
```

A finding is `<file>[:<line>]: <severity> [<rule>] <message>`. `forge check --json` gives
the same as `{file, line, rule, severity, message, stage}`. The exit status is not 0 when
a finding is an error.

- **`file`** is the source file. Only parse errors have a **line**; every other finding
  names the file and, in its message, the item: the class and its validation, key or
  port; the lifecycle and its transition, effect or field rule; the asset, the function
  and the **step**. A finding about an expression quotes the expression between
  backquotes and gives the **position** in it, counted from 0 — the same position the
  kernel reports at run time.
- **A step** of a function is its number in the list, from 1; a statement inside a block
  is named by the path to it: `step 2.then.1` is the first statement of the `then` block
  of the second statement (`then`, `else`, `body`, `try`, `catch`). After the step come
  the kind of the statement (`let total`, `do commit.update`, `call line`, `fail
  MODEL.CONSTRAINT_VIOLATED`, `if`, `return`) and, for an expression inside `args` or
  `details`, the path of the member (`args.set.resolution`, `args[0]`,
  `details.title`).
- **`rule`** is a rule name of Forge (lower case: `parse`, `type_error`, …) or an error
  code of the kernel (`MODEL.…`, `PKG.…`, `RULE.…`).
- **`stage`** says which part of the pipeline found it:

| Stage | What runs | Findings |
|---|---|---|
| `parse` | every file of `model/`, `logic/`, `seed/`, `tests/` is read as YAML or JSON | `io`, `parse` |
| `model` | the class declarations and value types are loaded by the kernel's class registry; the lenses are checked; the members of every class, its validations, keys and port guards, its lifecycle and the states and transitions of its ports are checked | `MODEL.*`, `class_member_unknown`, `rule_invalid`, `key_field_unknown`, `guard_invalid`, `lifecycle_unknown`, `port_state_unknown`, `port_transition_unknown` |
| `sheets` | the transition guards, `set` effects and field rules of every lifecycle are checked against the classes that name it | `guard_invalid`, `effect_invalid`, `field_rule_field_unknown` |
| `scripts`, `static_analysis` | every expression of every logic function is checked; every logic asset is analysed; the `impl` of every port is looked up | `abi`, `type_error`, the analysis rules, `port_impl_missing` |
| `package` | (a project with `[buk]`) the capabilities of the assets are compared with the manifest; the archive is packed | `capability_not_granted`, `PKG.MANIFEST_INVALID`, `PKG.ARCHIVE_INVALID`, `PKG.NAMESPACE_VIOLATION` |
| `sheets`, `views`, `seed`, `model`, `scripts`, `package` | **the trial of an installation**: the packed archive is installed in a clean in-memory VAE as a Server would install it | "the installation of the Buk fails: `<CODE>`: `<message>`", attributed to the source file of the item |

The stage `package` and the trial of an installation run only when the stages before
them found no error: fix the findings from the top and run `forge check` again. One broken class usually produces follow-up findings
(`MODEL.REFERENCE_INVALID: unknown class Book` for every class that refers to it): fix
the first finding of a file first.

## 11.2 The findings of `forge check`

### Rules of Forge

| Rule | Severity | Meaning | Usual fix |
|---|---|---|---|
| `io` | error | A source file cannot be read. | Permissions, encoding (UTF-8). |
| `parse` | error | A file is not valid YAML or JSON; the line is given. | Indentation; a `:` or `#` inside an unquoted text; an unbalanced quote. An L1 expression belongs in single quotes. |
| `later_gate` | warning | A file of `components/` (or, in a project without `[buk]`, of `sheets/` and `views/`) is not checked. | Add the table `[buk]` to `forge.toml`: only a Buk is packed and tried. L3 components are not an item of a Buk. |
| `abi` | error | An asset states another `abi` than `[project]`. | `abi: "1.0"` **with quotes** in the asset (without quotes YAML reads the number 1.0). |
| `type_error` | error | An expression of a logic function does not parse or type-check: the `value` of a `let`, an `if`, the `in` of an `each`, a `repeat`, a `return`, and every text inside the `args` of a `do` or `call` and inside the `details` of a `fail`. `this` has the fields of the class whose port names the function; `params` has the parameters of the function and of that port. The message names the function, the step, the expression and the position. | See 11.3. |
| `class_member_unknown` | error | A class declaration has a member the kernel does not know (`validation:` for `validations:`). The kernel keeps such a member and never reads it, so the rules under it are not in force. | The message proposes the nearest member; [chapter 02](02-model.md#kw-model-class) has the list. |
| `rule_invalid` | error | The `rule` of a validation does not parse, names a field the class does not have, or is not a boolean expression. At run time the rule counts as violated: a commit of an object of the class fails with `RULE.VALIDATION_FAILED`. | A rule reads `this` and `old`, not `params`; spelling of the field; compare, do not just name a field (`this.note is not null`). |
| `guard_invalid` | error | A guard of a port (file of the class) or of a transition (file of the lifecycle) does not parse, names an unknown field or parameter, or is not a boolean expression. At run time the guard always fails: every call answers `FLOW.GUARD_FAILED`. | A guard reads `this`, `params` (the parameters of the port — for a transition guard, of the port that names the transition) and `ctx`. |
| `key_field_unknown` | error | A key names a field the class does not have. The kernel accepts it and never enforces the key. | Spelling; a key lists field names of the class or of a parent. |
| `lifecycle_unknown` | error | The `lifecycle` of a class is no URI of a `Lifecycle` object of `sheets/` (or `seed/`). At run time the first creation fails with `MODEL.REFERENCE_INVALID`. | `ubos://<vae>/Lifecycle/<slug>` with the `slug` of the object; the message lists the lifecycles the project ships. |
| `port_state_unknown` | error | `states` of a port names a state the lifecycle of the class does not have, or the class has no lifecycle. The port is not available in any such state: `FLOW.PORT_UNAVAILABLE`. | Spelling; the states are those of `states` of the lifecycle. |
| `port_transition_unknown` | error | `transition` of a port names a transition the lifecycle of the class does not have. The port is never available: `FLOW.PORT_UNAVAILABLE`. | Spelling; the transitions are the `name`s under `transitions` of the lifecycle. |
| `effect_invalid` | error | A `set` effect of a lifecycle sets a field the class does not have, or its expression does not parse or type-check. At run time the transition fails with `FLOW.EFFECT_FAILED`. | An effect reads `this`, `params` (of the port that makes the transition) and `ctx`; an `entry` effect that reads a parameter needs it on every port that enters the state. |
| `field_rule_field_unknown` | error | `field_rules` of a lifecycle names a field the class does not have. A `required` rule then refuses every transition into the state (`FLOW.FIELD_RULE_VIOLATED`). | Spelling. |
| `capability_not_granted` | error | A logic asset lists a capability that `capabilities` of `[buk]` in `forge.toml` does not hold. `forge verify` fails the check `capabilities`. | Add the capability to `capabilities` of `[buk]`: the manifest lists every capability an asset lists. |
| `forbidden_construct` | error | A statement has no kind or more than one (`{return: …, let: …}`). | One of `let`, `do`, `call`, `if`, `each`, `repeat`, `try`, `return`, `fail` per statement. A list item that is a text instead of a map also gives this. |
| `unknown_instruction` | error | A `do` names an instruction that is not in the catalogue (`commit.undo`). | [Chapter 06](06-logic.md) §6.6 lists the instructions. |
| `undeclared_instruction` | error | A `do` uses an instruction whose family the asset does not list. | Add the family (`run`) or the full name to `capabilities` of the asset — and to `capabilities` of `[buk]`. |
| `unknown_function` | error | A `call` names a function the asset does not have. | Spelling; the function must be in the same asset. |
| `unbounded_recursion` | error | A function reaches itself through `call` (or `run.logic` on its own asset) without `max_depth`. | Add `max_depth: <n>` to the function, or remove the recursion. |
| `nesting_depth` | error | Statements nest deeper than 32 levels. | Move inner blocks into functions called with `call`. |
| `source_size` | error | The source of an asset is larger than 64 KiB. | Split the asset. |
| `port_impl_missing` | error | The `impl` of a port names an asset or a function that `logic/` does not export. | `impl: <asset name>#<function>`; the function is in `exports` of that asset. |

(The analyser has three more rules for the script tier and for components —
`closure_captures_gateway`, `import_outside_world` and, for `l2` sources,
`forbidden_construct` with a `construct` — which a Buk of the host tier does not meet.)

### Codes of the kernel that appear as findings

| Code | Stage | Typical message | Meaning and fix |
|---|---|---|---|
| `MODEL.DECLARATION_INCOMPLETE` | model | `class member description` | A required member is missing. A class needs `name`, `namespace`, `label`, `description`, `schema_version`, `fields`; a field `name`, `type`, `label`, `description`; a port `name`, `kind`, `permission`, `description`; a lens `class`, `from`, `to`, `ops`. |
| `MODEL.UNKNOWN_TYPE` | model | `number` | A field type that is not a value type of BPA (`text`, `integer`, `decimal`, `money`, `boolean`, `date`, `instant`, `enum`, `reference`, `list`, …) or a declared custom value type. |
| `MODEL.REFERENCE_INVALID` | model | `unknown class Buch` | A `parent`, a relationship target or a reference names a class that does not exist — or one that failed to load (look at the finding above it). |
| `MODEL.INVALID_VALUE` | model, seed, sheets | `cardinality`; `undeclared field nam`; `initial names a state` | A member has a value outside what the declaration allows: an unknown member of a port, a cardinality other than `one_to_one`, `many_to_one`, `one_to_many`, `many_to_many`, a seed body with a field the class does not declare, a lifecycle whose `initial` is not one of its states. |
| `MODEL.INVALID_NAME` | model | | A class name that is not PascalCase, a member or slug outside the name grammar. |
| `MODEL.KIND_MISMATCH`, `MODEL.NARROWING_VIOLATION`, `MODEL.PORT_SIGNATURE_INCOMPATIBLE`, `MODEL.LINEARIZATION_INCONSISTENT`, `MODEL.INHERITANCE_CYCLE` | model | | A subclass that contradicts its parent: another kind, a widened or removed inherited member, an override of a port with another signature, parents that cannot be ordered. |
| `MODEL.CONSTRAINT_VIOLATED`, `RULE.VALIDATION_FAILED`, `MODEL.KEY_CONFLICT` | seed | | A seed object breaks a constraint, a validation or a key of its class. The seed must be valid data. |
| `RULE.PARSE_ERROR` | sheets | | A governance sheet or a policy does not parse. |
| `PKG.MANIFEST_INVALID` | package | `{"reason":"the publisher is a DID","member":"publisher"}` | `[buk]` of `forge.toml` is missing or has a wrong member; the finding names the member. |
| `PKG.NAMESPACE_VIOLATION` | package | `{"path":"classes/shelf","namespace":"blogic","reason":"the namespace of the class is not one of the Buk"}` | A class has a `namespace` that `namespaces` of `[buk]` does not list. |
| `PKG.ARCHIVE_INVALID` | package | `{"path":"classes/shelf","reason":"class declaration","code":"MODEL.INVALID_VALUE"}` | An item cannot be packed or installed; `path` names the item and `code` the underlying error. |
| `LOGIC.NOT_AVAILABLE` | model | `L2 residual functions of lenses are not available` | A lens names `residual_forward` or `residual_backward`. |

A finding of the trial of an installation reads
`seed/shelf.yaml: error [MODEL.INVALID_VALUE] the installation of the Buk fails: MODEL.INVALID_VALUE: undeclared field nam`.
Forge attributes it to the source file whose item or object the error names; when it
cannot tell, the file is `forge.toml`. Then remove half of the files of `sheets/` and
`seed/` and run again to find the one.

### What `forge check` finds since developer kit 0.3.0 (DEC-148)

The rules `class_member_unknown`, `rule_invalid`, `guard_invalid`, `key_field_unknown`,
`lifecycle_unknown`, `port_state_unknown`, `port_transition_unknown`, `effect_invalid`,
`field_rule_field_unknown` and `capability_not_granted` are new, and `type_error` now
covers every expression of a function and names its step (FR-DEV-014, FR-DEV-015). Each
of them was a defect that passed `forge check` and failed at run time. They are decided
by the parsers and the type checker of the kernel, in the environment the kernel
evaluates the expression in, so the message of a finding is the message the kernel
would give.

A finding is reported only where the failure is certain. Three consequences:

- **A function that serves several classes** (the `impl` of ports of two classes, or of
  a class with subclasses) is checked against each of them, and an expression is a
  finding when it fits none. A branch that reads a field of one class and runs for that
  class only is accepted.
- **A function no port names** (an exported helper, the `logic` of an effect) is checked
  for its syntax and its variables; its `this` and `params` are not known.
- **A variable** is known from the statement that binds it (`let`, `as`, `each`) to the
  end of the function, whatever branch binds it; a name no earlier statement binds is
  `unknown name`. A parameter is `params.<name>`, never a bare name.

### What `forge check` still does not find

These pass `forge check` and fail later. Each was observed:

| Mistake | When and how it shows |
|---|---|
| a misspelt member of a result (`me.fields.titel`): the result of an instruction or of a `call` is untyped | when the expression runs |
| a misspelt field in a criterion of `search.query` — `where` is a text the logic builds, evaluated on other objects | when the query runs |
| a parameter that the port declares and the function does not list in its `params`, read as `params.<name>` | when the caller leaves it out: `LOGIC.TYPE_ERROR`, "unknown member" |
| a value of the wrong type in a parameter (parameters are untyped in logic) | when the expression runs: `LOGIC.TYPE_ERROR` |
| `now()` or `today()` in a guard or a `set` effect ([P-1](12-pitfalls-and-limits.md#p-1)) | the guard always fails: `FLOW.GUARD_FAILED` |
| `commit.transition` in a port that does not name the transition ([P-7](12-pitfalls-and-limits.md#p-7)) | when it runs: `FLOW.TRANSITION_NOT_ALLOWED` |
| an expression of a governance sheet, a workflow or a schedule (`approvers`, `when`, `due`, the `params` of a step) that names an unknown field | when it is evaluated |
| an unknown or missing argument of an instruction | when it is called: `MODEL.INVALID_VALUE`, `MODEL.DECLARATION_INCOMPLETE` |
| an instruction of the catalogue that is not implemented | when it is called: `LOGIC.NOT_AVAILABLE` |
| an unregistered code in `fail` | when it is reached: `MODEL.INVALID_VALUE`, "unregistered error code" |

The remedy for all of them is the same: a shipped scenario that calls every port at
least once and takes every refusal the Buk declares ([chapter 08](08-tests.md)).

## 11.3 `type_error`: the usual causes

A `type_error` names the function, the step and the expression, and gives the message
and the position of the type checker:

```
logic/tickets.yaml: error [type_error] asset ref.tickets.logic, function "start", step 3 (do commit.transition), args.transition: expression `start`: unknown name start (position 0)
```

At run time the same error is `LOGIC.TYPE_ERROR` with `details: {position, message}`.
Where the message ends with "the verification gate refuses the asset", the expression
would run, but the gate of the kernel (STD-CTX-024) takes every name the function binds
as a variable — a lambda variable may not have the name of any of them. The causes,
most frequent first:

| Cause | Example | Fix |
|---|---|---|
| division with `/` | `'total / 2'` | `div(total, 2, 2, "half_even")` — a program has no target scale |
| a lambda variable with the name of another variable | `count(books, b -> …)` in a function with `as: b` | another name (`x`) |
| a date or instant literal in single-quoted YAML | `'d'2026-01-02''` | double the inner quotes (`d''2026-01-02''`), or a block scalar |
| a text without its quotes | `'Book'` (a variable) | `'"Book"'` |
| an incomplete expression | `'params.points <= '` | — |
| a text where a number is known to be needed | `money("10", "USD")` | `money(10, "USD")`, `decimal(x)` |
| a text that is not an expression | `transition: 'start'`, `class: 'Book'` in `args` — every text in `args` and `details` is an expression | `'"start"'` |
| an unknown field or parameter | `this.titel`, `params.resolutoin` | spelling |
| a parameter the function does not list (run time only) | `params.note`, where the port declares `note`, the function has `params: [text]` and the caller sends no `note` | list every parameter the function reads in its `params`: a listed parameter that was not sent is null |
| a parameter used as a variable | `resolution` for `params.resolution` | `params.resolution` |
| a variable assigned in a branch that did not run (run time only) | `{let: x, …}` inside `then`, `x` read after the `if` | assign the variable before the branch |
| `.` on `null` (run time only) | `first(xs, x -> …).title` when nothing matches | `?.` |
| a comparison of values of different types (run time only) | a text parameter compared with a number | check or convert the parameter (`decimal`, `date`) |

## 11.4 Reading a failed test

```
FAIL logic-instructions (buk, 197 ms): {"step":7,"actual":{"days":8,"fee":"2"},
  "finding":{"scenario":"logic-instructions","step":7,"reason":"the result is not the expected one"},
  "expected":{"error":null,"result":{"days":8,"fee":"2.00"}}}
```

`step` counts the steps of the scenario from 1. `actual` is what the step gave: the
result of the call, or `{error, message, details}`. `expected` is what the test asked
for. Three patterns:

- **`actual` has `error`** and the test expected a result: the code tells why (11.5); the
  `message` and the `details` are the kernel's and usually name the field, the guard or
  the port.
- **Another error than the expected one** (`"got": "FLOW.PORT_UNAVAILABLE", "expected":
  "FLOW.GUARD_FAILED"`): the kernel checks in a fixed order — the port exists, it is
  available in the lifecycle state, the caller's permission, the approval rules, the
  guards, then the logic, then the validations at the commit. An earlier check refuses
  before a later one is reached.
- **A result that differs**: often a matter of form — a decimal is returned in canonical
  form (`"2"`, not `"2.00"`; `"9.5"`, not `"9.50"`), a missing value is `null`.

`{"step":0,"reason":"the installation of the Buk fails", "actual": {"error": "PKG.ARCHIVE_INVALID", "details": {"path": "classes/shelf", "code": "MODEL.INVALID_VALUE"}}}`
means that the fixture could not be built: run `forge check`, which names the file.

`IAM.NOT_FOUND: no logic asset <name>` in a test means that the file of `logic/` did not
load — usually a YAML error in it; `forge check` shows the `parse` finding.

<a id="kw-error-code"></a>
## 11.5 Run-time codes a Buk author meets

For each code: what the kernel means by it, where a Buk meets it, and the usual fix.
"R" marks a retryable code; the HTTP status is that of the REST facade. Codes that
cannot be caught by `try` are marked "not catchable".

### `MODEL.*` — the data does not fit the model

| Code | HTTP | Meaning for a Buk | Usual fix |
|---|---|---|---|
| `MODEL.CONSTRAINT_VIOLATED` | 422 | A field constraint failed at the commit (`min`, `max`, `min_length`, `allowed_values`, `scale` …); message such as "below min", no details. Also used by Buks with `fail` for a value of the wrong form. | Validate the parameter in the logic with a named refusal before writing; or correct the constraint. |
| `MODEL.INVALID_VALUE` | 422 | A value is not in the form of its type or a member is not allowed: an undeclared field in `fields` or `set`; an unknown argument of an instruction ("unknown parameter of …"); a target that is neither URI nor identifier; `fail` with an unregistered code; a date or decimal text that is not canonical. | Read the message: it names the field or the parameter. |
| `MODEL.DECLARATION_INCOMPLETE` | 422 | Something required is missing: an argument of an instruction ("missing parameter … of …"); the base of an update — "the base is required when the object was not read". | `read.get` the object before `commit.update` / `commit.end`; give every required argument (`params: {}` of `run.port`, `payload: {}` of `emit.event`). |
| `MODEL.KEY_CONFLICT` | 409 | A key of the class (`keys`) is already taken by another object. | A business refusal in its own right ("a room of this name exists"): let it pass to the caller, or query first and `fail` with a named reason. |
| `MODEL.REFERENCE_INVALID` | 422 | A reference names no valid object: a `reference` field whose URI does not resolve at the valid time; a lifecycle URI that is not installed; `commit.link` on a field that is no relationship; `call` of an unknown function; `read.balance` on a class that is no ledger. | Create the target first (same commit is fine); use the `uri` of the `commit.create` result; check the URI's authority (`vae` of `forge.toml`). |
| `MODEL.REFERENCE_RESTRICTED` | 409 | `commit.end` of an object that others refer to with `on_end: restrict`. | End or unlink the referring objects first, or declare `on_end: detach`. |
| `MODEL.CARDINALITY_VIOLATED` | 422 | A relationship has more targets than its cardinality allows. | |
| `MODEL.ABSTRACT_INSTANTIATION` | 422 | `commit.create` of an abstract class. | Create a concrete subclass. |
| `MODEL.PORT_NOT_IMPLEMENTED` | 501 | The class has no such port ("no port …"), or `run.super` outside a port or without a parent implementation. | The port name; the class of the target (a subclass?). |
| `MODEL.CURRENCY_MISMATCH` | 422 | Money of two currencies added or compared; a rate for other currencies. | Convert first (`convert`). |
| `MODEL.LENS_REQUIRED` | 422 | An upgrade changes a class in a way that needs a lens; a read backward through a one-way lens; the revert of an upgrade with a one-way lens. | [Chapter 09](09-upgrades.md). |
| `MODEL.MIGRATION_REQUIRED` | 422 | An upgrade carries a breaking change, or its lens is not total for the stored data. | [Chapter 09](09-upgrades.md): keep the old port, add a new one. |
| `MODEL.OBJECT_TOO_LARGE` | 413 | A body or an upload over the size limit. | |
| `MODEL.UNKNOWN_TYPE`, `MODEL.INVALID_NAME`, `MODEL.KIND_MISMATCH`, `MODEL.NARROWING_VIOLATION`, `MODEL.PORT_SIGNATURE_INCOMPATIBLE`, `MODEL.LINEARIZATION_INCONSISTENT`, `MODEL.INHERITANCE_CYCLE` | 422 | Errors of a class declaration. A Buk meets them as findings of `forge check` (the table of 11.2), not when a port runs: a class that does not load is never installed. | 11.2. |

### `RULE.*` — a rule said no

| Code | HTTP | Meaning for a Buk | Usual fix |
|---|---|---|---|
| `RULE.VALIDATION_FAILED` | 422 | The validations of the classes found error-level violations at the commit; all are listed in `details.violations`, each with the rule, its message and the fields it reads. Also the code Buks use with `fail` for an unacceptable parameter. | The message of the validation is the business reason (write validations with `name: message` texts like `fail`). |
| `RULE.INVARIANT_VIOLATED` | 422 | An invariant failed. Buks use it with `fail` for a rule over several objects (balance too low, slot taken), with figures in the details. | |
| `RULE.DECISION_DENIED` | 403 | An access or approval sheet decided `deny` for this caller on this port. | The policy; or the caller is the wrong person (maker and checker). |
| `RULE.DECISION_REQUIRES` | 202 | A port needs approval and the request that reached it does not defer: a workflow step without `defer: true`, a scheduled job, a test step. A protocol client never sees it: its port call always defers, and the answer carries the pending change. | Let a workflow step call the governed port with `defer: true` (as `buks/rooms` does); in a test, approve the pending change. |
| `RULE.NO_MATCH` | 422 | `run.decision`: no row of the table matches. Buks also use it with `fail` ("no_decider"). | Add a catch-all row (`when: {x: "-"}`) or handle the case. |
| `RULE.MULTIPLE_MATCH` | 422 | `run.decision`: several rows match under the hit policy `unique`. | Make the rows disjoint, or use `first` / `collect`. |
| `RULE.PARSE_ERROR` | 422 | A governance sheet or policy does not parse (at installation). | |
| `RULE.UNKNOWN_PROPERTY`, `RULE.AMBIGUOUS_CASCADE`, `RULE.LOCKED_OVERRIDE`, `RULE.DECLARATION_UNSATISFIED` | 422/409 | Problems of sheet declarations and their cascade. | [Chapter 05](05-approvals-and-workflows.md). |

### `FLOW.*` — lifecycle, ports, guards

| Code | HTTP | Meaning for a Buk | Usual fix |
|---|---|---|---|
| `FLOW.PORT_UNAVAILABLE` | 409 | The port is not available in the lifecycle state of the object; details `{port, state}`. Checked by the kernel before anything else. Buks also `fail` with it ("not_cancellable: the slot has ended"). | For the caller: a business refusal ("already lent"). For the author: `states` of the port; a `transition` the lifecycle does not have makes a port unavailable always. |
| `FLOW.GUARD_FAILED` | 409 | A guard of the port or of the transition is not `true` (a guard that is `null` fails); details `{port, failed: [{guard}]}` with the text of the guard. Buks also `fail` with it. | A guard has no name: a client can only show the code. Where the caller needs a reason, check in the logic and `fail` with a named reason instead of a guard ([P-16](12-pitfalls-and-limits.md#p-16); a guard has no clock, [P-1](12-pitfalls-and-limits.md#p-1)). Guard on `null`: write `is not null and …`. |
| `FLOW.TRANSITION_NOT_ALLOWED` | 409 | `commit.transition` with a transition that does not leave the current state (details `{transition, from}`), or from a function whose port does not name it ("the port does not name the transition"). Also: a decision on a pending change that has ended. | The port declares `transition: <name>` and its own function makes it. |
| `FLOW.STATE_DIRECT_WRITE` | 409 | The lifecycle state was written as a field. | `commit.transition`. |
| `FLOW.FIELD_RULE_VIOLATED` | 422 | A field rule of the state: a `read_only` field was written, or a `required` field is empty on entering the state; details `{state, field, rule}`. | Write the field before the transition, in the same function; do not change read-only fields in that state. |
| `FLOW.EFFECT_FAILED` | 422 | An entry or exit effect of a transition failed; details `{state, effect, code}`. | The effect's expression or logic. |

### `TXN.*` — transactions

| Code | HTTP | Meaning for a Buk | Usual fix |
|---|---|---|---|
| `TXN.HEAD_MOVED` (R) | 409 | An object the process read was changed by another commit before this one. | Mark the entry function `retryable`; the SDKs retry it for a client. |
| `TXN.READ_SET_CHANGED` (R) | 409 | A `serializable` process: a query or a balance it read gives another result at its commit. | `retryable`, so that the call runs again ([chapter 06](06-logic.md) §6.8). |
| `TXN.ALREADY_EXISTS` | 409 | A create of an object that exists; a Buk staged twice. Buks `fail` with it for "already done". | |
| `TXN.IDEMPOTENCY_MISMATCH` | 422 | The same idempotency key with another request. | A new key per distinct request. |

### `LOGIC.*` — the program

| Code | HTTP | Meaning for a Buk | Usual fix |
|---|---|---|---|
| `LOGIC.TYPE_ERROR` | 422 | An expression failed: details `{position, message}` ("unknown name title", "each needs a list", "division needs the scale of a target field; use div(…)"). | 11.3. |
| `LOGIC.DIVISION_BY_ZERO` | 422 | `div` by zero. | Check the divisor. |
| `LOGIC.FLOAT_TO_DECIMAL` | 422 | A JSON number with a fraction where a decimal is expected. | Clients send decimals as text. |
| `LOGIC.FORBIDDEN_CAPABILITY` | 403 | Not catchable. An instruction whose family the asset does not list; a function that is not exported called from outside; `run.logic` of an asset that is not imported; a connector the asset does not list. | `capabilities` and `exports` of the asset. |
| `LOGIC.PARAMETER_FORBIDDEN` | 400 | Not catchable. An argument named `tenant`, `vae`, `principal` or `on_behalf_of`; a member of the execution context in a request. | Identity comes from `ctx`. Rename a parameter of that name. |
| `LOGIC.CONTEXT_IMMUTABLE` | 500 | Not catchable. `let` or `as` on `this`, `ctx`, `params` or `old`. | Another variable name. |
| `LOGIC.LIMIT_EXCEEDED` | 429 | Not catchable. The process used more than its budget: units, instruction calls (10,000 in `standard`), changes, nesting depth. | Fewer reads in loops; smaller pages; keep totals in a ledger ([chapter 06](06-logic.md) §6.9). |
| `LOGIC.NOT_AVAILABLE` | 501 | An instruction of the catalogue that this implementation does not execute (`search.aggregate`, `search.traverse`, `search.text`, `search.vector`, `emit.notify`, `ask.input`); `coordinates` of `search.query`; an `l3` asset; the test clock outside the `dev` preset. | [Chapter 06](06-logic.md) §6.5. |
| `LOGIC.UNVERIFIED_ASSET` | 403 | Not catchable. An asset that is not verified runs on `main`. | Install the Buk as a Buk (its installation verifies the logic); do not commit assets by hand. |
| `LOGIC.ABI_UNSUPPORTED` | 501 | Not catchable. An asset states an ABI other than 1.0. | `abi: "1.0"`. |
| `LOGIC.CONNECTOR_UNAVAILABLE`, `LOGIC.CONNECTOR_ERROR`, `LOGIC.EGRESS_NOT_ALLOWED`, `LOGIC.CLASSIFICATION_EGRESS_DENIED` | 503/502/403 | `call.connector`: no such connector or it does not answer; it answered an error; the host is not allowed; classified data would leave. | |

### `IAM.*` — who may

| Code | HTTP | Meaning for a Buk | Usual fix |
|---|---|---|---|
| `IAM.NOT_FOUND` | 404 | The object does not exist **or the caller may not see it** — one answer for both, on purpose ([P-19](12-pitfalls-and-limits.md#p-19)). With the message `not visible` for every caller of a port, also its owner: the policy of the port's action has a condition on the resource and does not admit the branch ([P-31](12-pitfalls-and-limits.md#p-31)). Also: an unknown entry, decision table, workflow definition or logic asset ("no logic asset …"). | The identifier or URI; the read policies of the Buk; in a test, whether `logic/` loaded. |
| `IAM.DENIED` | 403 | A write, a port or an approval the caller may not make; an invalid token or wrong credentials (`reason`); the approval rules of the kernel (the approver is not the one named, or is the requester). | The access policies of the Buk and the role of the principal ([chapter 04](04-access.md)). Never `fail` with it for a business rule. |
| `IAM.DELEGATION_EXPIRED` | 401 | Acting for somebody with a delegation that has ended. | |

### `QRY.*` and `LEDG.*`

| Code | HTTP | Meaning for a Buk | Usual fix |
|---|---|---|---|
| `QRY.INVALID_QUERY` | 400 | A malformed query: a `limit` outside 1 … 1000; a query on a ledger class; `query` that is neither text nor object. | Entries are read with `read.balance`, not queried. |
| `QRY.NOT_FOUND_AT_TIME` | 404 | The object exists but has no validity at the valid time of the read: created with a later `valid.from`, or ended. | `valid: {from: …}` of the seed or of `commit.create`; an ended object. |
| `QRY.SCAN_LIMIT` | 422 | A query would scan more objects than the profile allows; details `{budget, estimated, class, suggested_index}`. | A `where` on an indexed field. |
| `LEDG.ALREADY_REVERSED` | 409 | A second `commit.reverse` of one entry. | A business refusal ("already undone"). |
| `LEDG.REVERSAL_NOT_REVERSIBLE` | 409 | A reversal of a reversal entry. | Post a new entry. |
| `LEDG.UNBALANCED` | 422 | A `double_entry` ledger: the entries of a posting group in one commit do not sum to zero; the details give the difference. | Append both sides with the same `posting_group`. |
| `LEDG.PERIOD_CLOSED` | 409 | A posting dated into a closed period. | A date in an open period. |
| `LEDG.IMMUTABLE_ENTRY` | 409 | An update of an entry. | `commit.reverse` or `commit.adjust`. |

### `VER.*`, `PKG.*`, `EVT.*`, `TIME.*`

| Code | HTTP | Meaning for a Buk | Usual fix |
|---|---|---|---|
| `VER.CHANGE_SET_REQUIRED` | 409 | A direct commit to an object of a configuration class on `main` — a sheet, a policy, a decision table, a lifecycle, a workflow definition. | Ship such objects in `sheets/`; for a table the Buk's seed or the organisation changes freely, declare a subclass with `write_policy: direct` (as `PointsTable` of `examples/b-ledger`). |
| `VER.MERGE_CONFLICT` | 409 | A merge or a **revert** meets a later change of the same object; details `{conflicts}`. | [Chapter 09](09-upgrades.md) §9.7. |
| `PKG.NOT_VERIFIED` | 409 | An installation on `main` without a record of a trusted verifier, or with a record made over another installed version. | `forge verify` (with `--previous` for an upgrade); trust the verifier. |
| `PKG.VALIDATION_FAILED` | 422 | The Buk does not install on this VAE: an item does not fit, a lens is not total, or **a shipped scenario fails on the data of the target**; `details.findings` lists them. | Scenarios that use their own objects and no fixed past dates. |
| `PKG.SIGNATURE_INVALID`, `PKG.ARCHIVE_INVALID`, `PKG.MANIFEST_INVALID` | 422 | The archive: not signed by a trusted publisher, changed after signing, or not sound. | `forge sign` after the last `forge pack`; trust the publisher. |
| `PKG.NAMESPACE_VIOLATION` | 409 | A class outside the namespaces of the Buk, or a namespace of another Buk. | `namespaces` of `[buk]`; a namespace of your own. |
| `PKG.NOT_INSTALLED` | 409 | A class of a Buk is used on a branch where the Buk is not installed (after a revert of its installation). | |
| `PKG.RESOLUTION_FAILED`, `PKG.DEPENDENTS_EXIST` | 409 | Dependencies cannot be resolved (also: a lower version than the installed one); a Buk others depend on is removed. | |
| `EVT.UNKNOWN_EVENT_TYPE` | 422 | `emit.event` with a type the class of the subject does not declare. | `events: [{name: …}]` in the class. |
| `TIME.OVERLAPPING_VALIDITY` | 409 | A timeline change that overlaps an existing period. | |

### Codes a Buk rarely or never meets

The registry has 123 codes; the tables above explain those the kernel answers to the
ports, the logic, the seed and the tests of a Buk. The rest are here, so that no code of
the registry is a riddle when it shows in a log or in a `catch`. Each row says, from the
code of this repository, who raises the code. A Buk does not `fail` with any of them.

**Raised by this implementation, at the edge of what a Buk does:**

| Code | HTTP | Who raises it, and when | For a Buk author |
|---|---|---|---|
| `LOGIC.FORBIDDEN_TARGET` | 403 | Not catchable. The kernel, for a generic write on an object that is not written that way: `commit.create` with a class of `kind: ledger`, or a create, update or end of an object of a class of kind `system`. | Entries of a ledger are written with `commit.append` ([chapter 06](06-logic.md) §6.6.1). Objects of the platform are not written by a Buk. |
| `MODEL.KIND_IMMUTABLE` | 409 | The class registry, when an upgrade changes the `kind` of a class that has objects. | The `kind` of a class is fixed once objects exist; add a new class instead ([chapter 09](09-upgrades.md)). |
| `PKG.CONFIGURATION_INCOMPLETE` | 409 | The kernel, when a port of a class of a Buk is called and a required entry of `[[buk.configuration]]` has no value on that VAE; details `{buk, missing}`. | The administrator sets the configuration after the installation; state in the README of the Buk what is required ([chapter 01](01-forge-toml.md)). |
| `TEN.OVERRIDE_LOCKED` | 409 | The class registry, when an organisation refines a member of a class that the `overlay_policy` of the class declares `locked`, or changes one that accepts additive refinements only. | Met by the organisation that adapts the Buk, not by its logic; the author decides it with `overlay_policy` ([chapter 02](02-model.md)). |
| `RULE.UNTYPED_ACCESS` | 422 | The sheet checker, for a selector with an attribute qualifier on a class of `kind: raw_document`. | Select raw documents by class only. |
| `RULE.TESTS_FAILED` | 409 | The kernel, when the merge of a change set is blocked by rule tests attached to the sheets it changes; details `{run_id, branch, tests, passed, failed}`. | Met by whoever changes governance sheets on a Server through a change set, not by a call of a port. |
| `PROOF.VERIFICATION_FAILED` | 422 | Forge and the Server, when a verification record does not belong to the archive it is presented with ("the record identifier differs", "the record binds another asset"); also a proof, an archive or an encrypted backup that does not verify. | Run `forge verify` again after the last `forge pack` ([chapter 00](00-overview.md) §3.7). |
| `PROOF.SIGNATURE_INVALID` | 422 | Not catchable. The signature check: a signature that does not verify, or a signer without a DID document. | The signer of the archive or of the record; see `PKG.SIGNATURE_INVALID` for the archive of a Buk. |
| `AI.PROVIDER_UNAVAILABLE` (R) | 503 | The host services, for `ask.model` on a Server without a model provider. | [Chapter 06](06-logic.md) §6.6.5. |
| `FLOW.STEP_TIMED_OUT` | 409 | The saga engine, when the timeout of a step attempt passes before its process recorded an outcome; a pending change that step waits for ends `invalidated` with this code. | Not raised for the workflows of [chapter 05](05-approvals-and-workflows.md) as a Buk writes them; it shows in the record of a saga. |
| `LOGIC.CANCELLED` | 499 | Not catchable. The interpreter, when the host cancels a process at its cancellation point, and the engine, when the calls of a process were compensated after its lease passed. | Nothing to do in the Buk: the process committed nothing. |
| `VER.INVALID_BRANCH_NAME` | 422 | The name grammar: a branch is `main` or `<kind>/<slug>[/<slug>…]` with a branch kind of [chapter 07](07-seed.md). | A `branch` of a seed change or of a test (`feature/…`) that does not have this form. |
| `VER.BRANCH_ARCHIVED` | 409 | The kernel, for a commit to or a merge into an archived branch. | A test or a client that keeps using a branch after it was archived. |

**Raised by this implementation, for clients, administrators and operators** — not by
anything a Buk declares:

| Code | HTTP | Who raises it, and when |
|---|---|---|
| `ADDR.CONFLICTING_SELECTORS` | 400 | The URI parser and the read path: selectors that contradict each other — a commit or a tag that belongs to another branch than the one the request names. |
| `ANL.PROJECTION_STALE` (R) | 409 | A read of a projection (a class with `projections`) that asks for a commit the projection does not reflect yet; details name the projection. A client retries. |
| `INT.PROTOCOL_ERROR` | 400 | The Server: a UBTP frame that is no JSON envelope, a message before the handshake, a duplicate identifier, an unknown message type ([chapter 10](10-external-interfaces.md) §10.4). |
| `INT.VERSION_UNSUPPORTED` | 426 | Not catchable. The handshake: client and Server share no protocol version; details `{supported}`. |
| `INT.CURSOR_EXPIRED` | 410 | `subscribe` with a cursor older than the retention of the branch; details `{retention, head}`. The SDKs reset the subscription. |
| `TIME.RESERVED_FIELD` | 422 | A commit request that carries `tx_time`: the transaction time is assigned by the implementation. |
| `LEDG.CORRECTION_TARGET_MISSING` | 409 | A merge of a branch that holds a correction entry whose corrected entry is not on the target branch. |
| `VER.MERGE_NOT_ALLOWED` | 409 | A merge between branch kinds that STD-VER-011 does not allow, between branches without a common history, or a change set whose source is not protected. |
| `VER.INHERITANCE_CYCLE` | 422 | A branch whose parent line would lead back to itself. |
| `VER.TAG_IMMUTABLE` | 409 | A tag name that was used before: tag names are never reused. |
| `NOD.STORAGE_UNAVAILABLE` (R) | 503 | Not catchable. The store cannot be reached or answered an error (the database is down, a lock is lost). `forge test --backend postgres` shows it when PostgreSQL is not reachable. |
| `NOD.BLOB_UNAVAILABLE` (R) | 503 | The file service: the content of a file is missing, or its bytes do not match its SHA-256 (`details.integrity`). |
| `IAM.KEY_UNAVAILABLE` | 503 | Not catchable. The key service of the Server: a signing or encryption key is not available or was revoked. |
| `LOGIC.REPLAY_INPUT_MISSING` | 500 | Not catchable. The replay of a recorded process: the journal has no record for a call the program makes. |
| `LOGIC.UNKNOWN_FIELD`, `LOGIC.SCRIPT_TOO_COMPLEX` | 422 | The script tier (`tier: l2`) only: a script reads a field that does not exist, or is over the size or syntax-tree limits. A Buk of the host tier gets `LOGIC.TYPE_ERROR` and the findings `source_size` and `nesting_depth` instead. |

**Registered by the standard, not raised by this implementation.** The code base maps
these codes to an HTTP status and to an SDK exception and raises them nowhere: they are
reserved for parts of the system that are not built (billing, quotas, legal holds,
synchronisation between nodes, AI budgets, vector search). A Buk does not meet them and
does not `fail` with them.

| Code | HTTP | Meaning in the registry |
|---|---|---|
| `AI.BUDGET_EXHAUSTED` | 429 | the AI budget is used up |
| `AI.CLASSIFICATION_BLOCKED` | 403 | data of a classification the model route does not allow |
| `AI.OUTPUT_INVALID` (R) | 502 | the output of a model does not conform to the schema asked for |
| `AUD.LEGAL_HOLD_ACTIVE` | 423 | an action is blocked by a legal hold |
| `BILL.LICENCE_INACTIVE` | 402 | the licence has lapsed |
| `BILL.NOT_ENTITLED` | 402 | the plan does not include the function |
| `FLOW.DIALOGUE_EXPIRED` | 409 | a dialogue was continued after its request for input expired (`ask.input` is not implemented) |
| `LOGIC.ASSET_QUARANTINED` (R) | 503 | not catchable; a logic asset is quarantined |
| `OPS.QUOTA_EXCEEDED` | 429 | a quota is reached |
| `PROOF.VALUE_ERASED` | 410 | a value was erased by destroying its key |
| `QRY.CLASSIFICATION_NOT_EMBEDDABLE` | 422 | a vector index over sensitive data |
| `SYNC.INTEGRITY_FAILURE` | 422 | not catchable; data received from another node is invalid |
| `SYNC.UPSTREAM_UNAVAILABLE` (R) | 502 | the parent node cannot be reached |
| `TEN.SUSPENDED` | 423 | the tenant is suspended |
| `VER.SELECTION_NOT_CLOSED` | 422 | a partial acceptance of a change set that is not closed under references |

## 11.6 The refusals of a Buk: one convention

A Buk refuses a call with `fail` ([chapter 06](06-logic.md) §6.2). The convention used by every Buk of this
repository and expected by the generated web client:

1. **A registered code** that says what kind of refusal it is. A client decides on it.
2. **A message that starts with the business reason**: a name in snake_case, a colon, a
   sentence. `insufficient_points: the balance is lower than the points to spend`.
3. **Details**: `fields` names the parameters or fields the refusal is about; further
   members carry the figures.

```yaml
- fail: RULE.INVARIANT_VIOLATED
  message: "insufficient_points: the balance is lower than the points to spend"
  details: {fields: '["points"]', requested: 'params.points', available: 'available'}
```

The caller receives:

```json
{"code": "RULE.INVARIANT_VIOLATED",
 "details": {"message": "insufficient_points: the balance is lower than the points to spend",
             "fields": ["points"], "requested": 200, "available": 150}}
```

(over the REST facade the same map as `explanation`). The reason is
`details.message.split(":")[0]`.

Rules that follow from how the kernel works:

- The **message is a constant**. Values belong in the details.
- The **same reason has one code** throughout the Buk, and a reason is never renamed
  after a release: clients compare it.
- The same convention holds for the `message` of a **validation** of a class
  (`message: "manager_required: a room that requires approval names its room manager"`):
  a violation reaches the caller as `RULE.VALIDATION_FAILED` with the message of the rule.
- Refusals that **the kernel** makes for the Buk have a code but no reason of the Buk:
  `FLOW.PORT_UNAVAILABLE` (the state), `FLOW.GUARD_FAILED` (a guard), `MODEL.KEY_CONFLICT`
  (a key), `MODEL.CONSTRAINT_VIOLATED` (a constraint), `IAM.DENIED` (a policy or an
  approval rule). Document them with the port — the README of a Buk lists, per port, each
  reason with its code and says which come from the kernel (`buks/rooms/v1.0/logic/rooms.yaml`
  has such a table at its head). Where the caller needs a named reason, make the check in
  the logic before the kernel would refuse.
- The **order** of refusals is fixed by the kernel (11.4): state, permission, approval,
  guards, logic, then validations and constraints at the commit. A requirement that names
  another order cannot be met with guards and states alone; move the checks into the
  logic.
- A **test takes every refusal once**: `{do: call, …, error: RULE.INVARIANT_VIOLATED}`
  in a shipped scenario.

## 11.7 What a client sees

| Interface | Shape of an error |
|---|---|
| UBTP | an `error` frame: `{"type": "error", "reply_to": …, "body": {"code", "message", "details"?, "process_id"?}}` |
| REST facade | the HTTP status of the code and `application/problem+json`: `{"type": "urn:ubos:error:<CODE>", "title", "status", "detail", "code", "explanation"}`; `explanation` is the `details` |
| SDK | an exception of the class of the code (`RuleInvariantViolated`), with `code`, `details`, `retryable`, `status` |
| `forge test` | `"actual": {"error": "<CODE>", "message", "details"}` |

A pending change is not an error: a port that needs approval answers with `pending`
(HTTP 202).

## 11.8 Checklist

- [ ] `forge check` ends with `0 findings, 0 errors` (warnings read and understood).
- [ ] Every port and every refusal of the Buk is taken by a test: what `forge check`
      cannot see shows there.
- [ ] Every `fail` has a registered code, a message `reason: sentence`, and `fields`.
- [ ] No business rule uses `IAM.DENIED`.
- [ ] The README of the Buk lists the refusals per port: reason, code, and whether the
      Buk or the kernel refuses.
- [ ] `forge verify` says `verified` — its checks `capabilities`, `namespaces`,
      `documentation`, `lenses`, `logic` and `scenarios` find what `forge check` and
      `forge test` do not.

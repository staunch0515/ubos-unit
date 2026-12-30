# 08 — Tests

Tests are YAML files in `tests/`. `forge test` runs them all. The tests of
`kind: buk` are more than tests: they are **shipped with the Buk** as its scenarios, and
`forge verify` and every installation and upgrade run them again on the target. A Buk
whose scenario fails is not installed.

Examples: [`examples/a-catalog/tests/`](examples/a-catalog/tests/),
[`examples/a-tickets/tests/`](examples/a-tickets/tests/),
[`examples/a-visits/tests/`](examples/a-visits/tests/).

## 1. Kinds of tests

<a id="kw-test-kind"></a>

| `kind` | Tests | Runs on | Shipped |
|---|---|---|---|
| `buk` | the Buk as a whole, step by step: commits, port calls, reads, approvals, the clock | the Buk **installed** in a fresh VAE, as an installation installs it | **yes** |
| `scenario` | anything, by operations of the kernel with exact or partial expectations; the only kind that tests access policies | the model fixture, or the installed Buk with `fixture: installed` | no |
| `port` | one call of a port on a seeded object | the model fixture | no |
| `unit` | one call of a function of a logic asset | the model fixture | no |
| `property` | a function over many generated arguments, against an invariant | the model fixture | no |

A test without `kind` is a `scenario`.

**Write the behaviour of the Buk as `kind: buk` tests.** They run against the real
thing — lifecycles, sheets, workflows, seeds installed — and they travel with the Buk.
Use `scenario` with `fixture: installed` for access policies ([chapter 04](04-access.md)), and `unit` or
`property` for a calculation worth testing on its own.

**The two fixtures.**

| Fixture | Built how | Consequence |
|---|---|---|
| installed | `forge pack`, then the archive installed in a fresh VAE: classes, logic, the objects of `sheets/` and `views/`, the seeds | the Buk behaves as in production. In a `scenario` test the policies decide as on a Server with `--access policy` ([chapter 04](04-access.md) §7); the scenarios of `kind: buk` run without access control |
| model | the classes loaded directly, the seed committed on `main`, the logic on the branch `feature/forge`; **nothing of `sheets/` is applied** | no lifecycle, no approval rule, no workflow, no policy: a class with a lifecycle has no state here. Good for pure logic only |

Every test gets a fresh fixture: tests do not see each other's data.

## 2. Tests of `kind: buk`

<!-- quote: examples/a-visits/tests/visits.yaml -->
```yaml
  - name: visit-approved
    kind: buk
    clock: "2027-03-01T08:00:00.000000Z"
    steps:
      - do: call
        as: "did:example:rita"
        label: a
        target: 5e5e0000-0000-4000-8000-000000000002
        port: announce
        params: {visitor: Ada Lovelace, host: "did:example:hugo", day: "2027-03-03"}
      - {do: call, target: {"$step": "a/result/visit"}, port: status, expect: requested}
      # without `defer`, a call that needs an approval is refused
      - {do: call, as: "did:example:rita", target: {"$step": "a/result/decision"}, port: grant, error: RULE.DECISION_REQUIRES}
      - {do: call, as: "did:example:rita", label: g, defer: true, target: {"$step": "a/result/decision"}, port: grant}
      # the person who asked never approves; nor does a third person
      - {do: approve, as: "did:example:rita", pending_change: {"$step": "g/pending/pending_change_id"}, error: IAM.DENIED}
      - {do: approve, as: "did:example:sam", pending_change: {"$step": "g/pending/pending_change_id"}, error: IAM.DENIED}
      - {do: approve, as: "did:example:hugo", pending_change: {"$step": "g/pending/pending_change_id"}, comment: Welcome, expect: {state: applied}}
      - {do: call, target: {"$step": "a/result/visit"}, port: status, expect: approved}
```

<a id="kw-test-member"></a>
### Members of a test

| Key | Kinds | Required | Default | Meaning |
|---|---|---|---|---|
| `name` | all | yes | — | name of the test. For `kind: buk` it names the shipped scenario: keep it short, lower case with hyphens, unique in the Buk |
| `kind` | all | no | `scenario` | the kind |
| `steps` | `buk`, `scenario` | yes | — | the steps, in order. The first step that does not give what it expects fails the test |
| `clock` | `buk`, `scenario` | no | — | the instant the clock starts at. For `kind: buk` it also makes the test run in an **isolated sandbox** (below). For `scenario` the default is `2026-01-01T00:00:00.000000Z` |
| `configuration` | `buk` | no | none | values of configuration entries for the run ([chapter 01](01-forge-toml.md); not part of BPA 1.0) |
| `fixture` | `scenario` | no | model | `installed`: run on the installed Buk |
| `connectors` | all | no | none | mocked answers of connectors, `{connector: {operation: response}}`; the operation `*` answers every operation |
| `asset` | `unit`, `property` | yes | — | the name of the logic asset |
| `function` | `unit`, `property` | no | `main` | the function to call |
| `args` | `unit` | no | `[]` | the arguments, in the order of the function's `params` |
| `target` | `port` | yes | — | the object: an identifier or a canonical URI |
| `object_id` | `port` | no | — | accepted in place of `target` |
| `port` | `port` | yes | — | the port |
| `params` | `port`; `property` | no | `{}` | `port`: the parameters of the call. `property`: the list of generators, one per argument |
| `expect` | `unit`, `port` | no | — | what the call gives (section 4) |
| `as` | `unit`, `port`, `property` | no | the default principal of the fixture | the DID of the principal the call runs as |
| `principal` | `unit`, `port`, `property` | no | — | the same as `as` |
| `ctx` | `unit`, `port`, `property` | no | none | the context of the call, a map: `{principal: …, role: …}`. `ctx.principal` is a third form of `as`; two forms that differ are a test error |
| `cases` | `property` | no | 25 | how many argument lists are generated |
| `seed` | `property` | no | 1 | the seed of the generator; the same seed gives the same cases |
| `invariant` | `property` | no | — | an expression over `params.result` that must be true for every case |
| `result_type` | `property` | no | `text` | the value type of the result, for the type check of the invariant |

<a id="kw-test-fixture"></a>
`fixture` has one value: `installed`.

### With and without `clock`

| | without `clock` | with `clock` |
|---|---|---|
| runs in | a sandbox branch of the VAE | an isolated sandbox: a VAE of its own holding the Buk and its `main` seeds, nothing else |
| the time | the time of the VAE (in `forge test`: 2026-01-01) | starts at `clock` |
| at a real installation | sees the data of the target | sees no data of the target |
| may use | `commit`, `call`, `read` | also `advance`, `defer`, `approve`, `reject`, `reassign` |

**Give every `kind: buk` test a `clock`.** Without one the test depends on the date
and the data of whatever VAE the Buk is installed in — it can pass in `forge test` and
fail at a customer. A test that uses `defer`, a decision step or `advance` must have
one ([P-25](12-pitfalls-and-limits.md#p-25)).

<a id="kw-test-buk-step"></a>
### Members of a step

| Key | Steps | Meaning |
|---|---|---|
| `do` | all | what the step does (below) |
| `label` | all but `advance` | a name, `[a-z][a-z0-9_]*`, used once in the test. The result of the step is kept under it for later steps |
| `as` | all but `advance` | the DID of the principal the step runs as. Any DID works — a test declares no directory of people: `"did:example:rita"`. Without `as` the step runs as the default principal of the sandbox |
| `role` | with `as` | the role the principal acts in: `ctx.role` for guards and rules, and the role of an approver. Not an access check |
| `expect` | all but `advance` | the step succeeds and its result contains this (section 4) |
| `error` | all but `advance` | the step fails with this error code. A step has `expect` or `error`, or neither (then it must succeed) |
| `changes` | `commit` | the list of changes (below) |
| `target` | `call` | the object: an identifier, a canonical URI, or a `$step` reference |
| `port` | `call` | the port |
| `params` | `call` | the parameters, as a map of values |
| `defer` | `call` | `true`: a deferring request — a port that needs an approval stores a pending change ([chapter 05](05-approvals-and-workflows.md)) |
| `object` | `read` | the object: an identifier, a canonical URI, or a `$step` reference |
| `asof` | `read` | the valid date to read at |
| `pending_change` | `approve`, `reject`, `reassign` | the pending change: `{"$step": "<label>/pending/pending_change_id"}` of the deferring call |
| `comment` | `approve`, `reject`, `reassign` | the comment of the decision |
| `to` | `advance`; `reassign` | `advance`: the instant the clock is set to, later than the current one. `reassign`: the DID of the new approver |

A member that is not in this table fails `forge pack` (`PKG.ARCHIVE_INVALID`, "unknown
member of a scenario step").

<a id="kw-test-buk-do"></a>
### `do`

| `do` | Does | `expect` is compared with | A `label` keeps |
|---|---|---|---|
| `commit` | commits `changes` | the result of the commit | `cseq`, `commit_id`, `tx_time`, `versions` (object identifier → version hash) |
| `call` | calls a port | the **result of the port** | `result` (the result of the port) and, after `defer`, `pending` with `pending_change_id` |
| `read` | reads an object | the **body** of the object | `body`, `state`, `version_hash`, `slug`, `valid` |
| `approve` | approves a pending change as `as` | the pending change: `{state: applied}` when it was the last approval needed | the pending change |
| `reject` | rejects a pending change as `as` | the pending change: `{state: rejected}` | the pending change |
| `reassign` | passes the place of `as` among the approvers to `to` | the pending change | the pending change |
| `advance` | sets the clock to `to`; the timers of workflows that fall due fire | — (no `expect`, `error`, `label` or `as`) | — |

**Changes of a `commit` step.** A change is `{op: create, class, object_id, slug, body}`
as a seed change ([chapter 07](07-seed.md)), `{op: update, object_id, base, body}` or `{op: end,
object_id, base}`. An update sets the fields its `body` gives and leaves the others;
`base` is the version the change was made from — the `version_hash` of a labelled read
or `versions/<object_id>` of a labelled commit. A `base` that is no longer the current
version fails with `TXN.HEAD_MOVED`; an update without `base` with
`MODEL.DECLARATION_INCOMPLETE`:

<!-- quote: examples/a-tickets/tests/tickets.yaml -->
```yaml
      - {do: read, label: closed, object: 7e570000-0000-4000-8000-0000000000a1}
      - do: commit
        changes:
          - {op: update, object_id: 7e570000-0000-4000-8000-0000000000a1, base: {"$step": "closed/version_hash"}, body: {title: Another title}}
        error: FLOW.FIELD_RULE_VIOLATED
```

Prefer `call` over `commit`: a test that writes objects directly tests the model, not
the Buk. Use `commit` to set up data the Buk has no port for and to show that the
model refuses a bad object.

<a id="kw-test-buk-ref"></a>
### References between steps: `$step`

A value `{"$step": "<label>/<pointer>"}` is replaced by a member of the result an
earlier labelled step kept. The pointer is a path of member names (and list positions)
separated by `/`:

| Reference | Is |
|---|---|
| `{"$step": "a/result"}` | the result of the port of the call labelled `a` |
| `{"$step": "a/result/visit"}` | the member `visit` of that result |
| `{"$step": "g/pending/pending_change_id"}` | the pending change the deferring call `g` stored |
| `{"$step": "r/version_hash"}` | the version of the read `r`, for the `base` of an update |
| `{"$step": "c/versions/<object_id>"}` | the version a commit `c` wrote |

References are resolved in `changes`, `target`, `params`, `object`, `expect` and
`pending_change`. An unknown label or member fails the step with `MODEL.INVALID_VALUE`.
In YAML, quote the key: `{"$step": "a/result"}`.

### What a `kind: buk` test cannot do

- **It does not check access.** The steps run without access control; `as` and `role`
  only say who the caller is, for guards, rules and approvals ([P-18](12-pitfalls-and-limits.md#p-18)). Test
  policies as [chapter 04](04-access.md), section 7 shows.
- **It cannot name a pending change a workflow stored** ([P-24](12-pitfalls-and-limits.md#p-24)). A reference reaches the
  results of the test's own steps. When a workflow asks for the approval, the test asks
  again itself — a deferring `call` as the requester — and decides the pending change
  of its own call (the first example above).
- **A `read` cannot expect a state**: the state is not in the body. Call a query port
  that returns it.
- **Schedules do not fire.** `advance` fires the timers of workflows only. Call the
  port of the schedule.
- **It cannot expect the details of an error**, only its code. Where two refusals
  share a code, distinguish them in a `scenario` test (`details`), or by the data
  afterwards.

## 3. Tests of `kind: scenario`

The steps of a `scenario` test are operations of the kernel's adapter — the same
operations the conformance vectors of the standard use (STD-CONF-005) — with
vector-style expectations.

<!-- quote: examples/a-catalog/tests/units.yaml -->
```yaml
  - name: the seed reads back and the clock moves
    kind: scenario
    clock: "2026-06-01T09:00:00.000000Z"
    steps:
      - op: read
        label: hammer
        input: {branch: main, object_id: 5eed0000-0000-4000-8000-000000000002}
        expect: {match: subset, result: {body: {sku: H-100}}}
      - {advance: 30d}
      - op: read
        input: {branch: main, object_id: 5eed0000-0000-4000-8000-000000000002}
        expect: {same_as: hammer}
```

<a id="kw-test-scenario-step"></a>

| Key | Meaning |
|---|---|
| `op` | the operation: `commit`, `read`, `execute` (call a port or a function), `query`, `create_branch`, `authorize`, `policy_schema`, … Default `read`. `released_effects` gives the effects released so far |
| `input` | the input of the operation, a map. Operations that act on a branch take `branch` |
| `as` | the DID of the principal the step runs as (FR-DEV-055). It is the caller of the port of an `execute` (`ctx.principal`), the `principal` of the input of `commit`, `merge`, `read`, `read_ledger`, `query`, `bulk`, `revert`, `change_set`, `authorize`, `start_workflow`, `deliver_event` and `complete_task`, and the `approver` of an `approve`. The same principal may be named in the input instead — `principal`, or `ctx: {principal: …}` for `execute`; all forms are honoured. Two forms that name different principals, and `as` on an operation that takes no principal, are a **test error**: the step fails with `reason: test error` and a message. Without any form, `commit`, `execute`, `merge`, `read`, `read_ledger`, `query`, `bulk` and `revert` run as the default principal of the fixture; `principal: null` in the input says that nobody makes the request (set-up data) |
| `principal` | accepted in place of `as` |
| `label` | keeps the result of the step for `$ref` and `same_as` |
| `expect` | the expectation (below); without it the step must succeed |
| `advance` | in place of `op`: moves the clock by `<n>d`, `<n>h`, `<n>m` or `<n>s` — `{advance: 30d}` |
| `concurrent` | a number: run the operation that many times at once; the result is `{ok, errors: {code: count}, parallel}`. In memory the calls run one after the other; on PostgreSQL (`forge test --backend postgres`) truly in parallel |

<a id="kw-test-scenario-expect"></a>

| Key of `expect` | Meaning |
|---|---|
| `result` | the expected result |
| `match` | how `result` is compared (below) |
| `error_code` | the step fails with this code |
| `details` | with `error_code`: the details of the error contain this |
| `same_as` | a reference `label/pointer`: the result equals an earlier result |

A value `{"$ref": "<label>/<pointer>"}` in `input` or `result` is replaced by a member of
an earlier labelled result — the `$step` of this kind of test, with the same pointer
form.

<a id="kw-test-scenario-match"></a>

| `match` | Meaning |
|---|---|
| `exact` | the result equals `result` (the default) |
| `subset` | every member of `result` is in the result with that value; lists are compared item by item and must have the same length |

Port calls in a `scenario` test: `{op: execute, input: {branch, target, port, params}}`;
the result of the port is the member `result` of the result. The caller is the principal
the step names — `as: <DID>`, or `ctx: {principal: <DID>}` in the input — and the role is
`ctx: {role: <role>}`; without a principal the port runs as the default principal of the
fixture. `{op: pending_changes, input: {state: pending}}` lists
the pending changes in the order of their creation, the oldest first (100 unless `limit`
says otherwise), so `items/0` is the one asked for first. Function calls:
`{op: execute, input: {branch: feature/forge, asset, function, args}}` on the model
fixture. With `fixture: installed`, logic that is not verified does not run on `main`
(`LOGIC.UNVERIFIED_ASSET`): create a feature branch first, as
`examples/a-visits/tests/access.yaml` does.

**With `fixture: installed` the policies decide, as on a Server with `--access policy`**
(FR-DEV-054): a step a principal makes needs the policy that permits it — the port, what
its logic does, and the named permission of a request such as `start_workflow`
(`workflow.start`) or a raw `commit` (`commit.raw`), and `approve` on what a pending change
asks for, for an `approve` step (name the approver's `roles`). A missing policy fails the step with
the refusal of the Server. A Buk that ships no policy permits nothing but to the role
`admin`. A step that nobody makes (`create_branch` without a principal, `principal:
null`) is set-up and is not decided. [Chapter 04](04-access.md) §7 has the table.

## 4. Tests of the kinds `unit`, `port` and `property`

<!-- quote: examples/a-catalog/tests/units.yaml -->
```yaml
  - name: line total of three pieces
    kind: unit
    asset: ref.catalog.logic
    function: line_total
    args: [3, 250]
    expect: {result: 750}

  - name: summary of the seeded hammer
    kind: port
    target: 5eed0000-0000-4000-8000-000000000002
    port: summary
    params: {}
    expect: {result: {title: Hammer, stock: 40}}
```

<a id="kw-test-unit-expect"></a>
`expect` of a `unit` or `port` test is `{result: …}` — the result equals the value, or
contains it when it is a map — or `{error: CODE}`.

<!-- quote: examples/a-catalog/tests/units.yaml -->
```yaml
  - name: a line total is never negative
    kind: property
    asset: ref.catalog.logic
    function: line_total
    cases: 30
    seed: 7
    params: [{type: integer, min: 0, max: 500}, {type: integer, min: 0, max: 100000}]
    result_type: integer
    invariant: "params.result >= 0"
```

<a id="kw-test-property-param"></a>
A generator of a `property` test is `{type, min, max}`: `type` is `integer` (between
`min` and `max`, by default 0 and 1000), `boolean`, `decimal` or `text`; the bounds
apply to integers only. The cases are deterministic.

These three kinds run on the model fixture, where nothing of `sheets/` is applied. A
`port` test of a class with a lifecycle or an approval rule does not show what the
installed Buk does — use `kind: buk`.

## 5. What `expect` means, in one place

| Test | Written as | Compared |
|---|---|---|
| `buk`, step `call` | `expect: requested` or `expect: {state: confirmed}` | with the result of the port, as a subset |
| `buk`, step `read` | `expect: {title: Hammer}` | with the body, as a subset |
| `buk`, step `commit`, `approve`, … | `expect: {state: applied}` | with the result of the step, as a subset |
| `buk`, a refusal | `error: FLOW.GUARD_FAILED` | the error code |
| `scenario` | `expect: {match: subset, result: {…}}` | with the whole result of the operation |
| `scenario`, a refusal | `expect: {error_code: IAM.NOT_FOUND}` | the error code, and `details` when given |
| `unit`, `port` | `expect: {result: …}` or `expect: {error: CODE}` | with the result of the function or port |

"Subset": a map matches when each of its members matches; a list matches a list of
**the same length**, item by item; a scalar must be equal. So `expect: []` says "an
empty list", and a list of three maps says "exactly three rows, each containing these
members". Decimals are strings, compared as text: `"0.2500"` for a field with
`scale: 4`, without trailing zeros otherwise ([P-5](12-pitfalls-and-limits.md#p-5)); money is `{amount, currency}`.

## 6. Running tests

```
forge test [dir]                       every test, in memory
forge test [dir] --json                the report as JSON, with the failure of each test
forge test [dir] --report report.json --junit junit.xml
forge test [dir] --backend postgres --database "host=… user=… dbname=…"
```

One line per test (`ok` or `FAIL` with the failing step, what was expected and what
came), then the count. The exit status is 1 when a test fails. A failure names the
`step` (counted from 1), `expected` and `actual`; `step: 0` with "the installation of
the Buk fails" means the Buk could not be installed at all — run `forge check` and fix
that first. A test file that does not parse is left out without a failure: run
`forge check` first and compare the count ([P-17](12-pitfalls-and-limits.md#p-17)).

**The time.** The clock is deterministic. It starts at `2026-01-01T00:00:00.000000Z`
(the default valid date of seeds is that day) or at `clock`; it moves only by
`advance`. `now()` and `today()` in logic read it.

## 7. The scenarios a Buk ships

`forge pack` writes every test of `kind: buk` into the archive as a `scenario` item:
its `name`, `configuration`, `clock` and `steps`. Nothing else of `tests/` is shipped.

| When | Who runs the scenarios | A failure |
|---|---|---|
| `forge test` | Forge, on the installed fixture | fails the test |
| `forge verify` | the verifier, in a clean VAE; the check `scenarios` of the verification record | the record says `not_verified` |
| installation, upgrade | the kernel of the target, when the installation is staged | the installation is refused (`PKG.VALIDATION_FAILED`) |

So a shipped scenario must pass **everywhere**: do not let it depend on the current
date (state a `clock`), on data of the target (a `clock` isolates it), or on a behaviour
the next erratum changes ([chapter 02](02-model.md): do not expect an error for a missing parameter).
Put slow, numerous or exploratory tests in `scenario` tests, which are not shipped.

**What to cover** in the shipped scenarios: every port at least once with success;
every guard and every validation once passing and once refusing; every transition of
every lifecycle; an approval approved, one rejected and one refused for the requester;
every timer of every workflow passed by `advance`. `forge check` verifies none of this
for you (chapters 02, 03): a guard with a mistyped field name simply always fails, and
only a test that expects the port to *succeed* finds it.

Standard: STD-PKG-003 (scenarios and their steps), STD-PKG-050 (verification),
STD-CONF-005 (adapter operations). Forge: `DSN-FRG-201…204`.

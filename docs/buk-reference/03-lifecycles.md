# 03 — Lifecycles

A lifecycle gives the objects of a class a **state** and says how the state changes:
which transitions exist, what must hold to make one, what happens on entering or leaving
a state, and which fields are fixed or required in a state. The kernel keeps the state,
refuses a call of a port in the wrong state and refuses every change of the state that
is not a declared transition.

Example: [`examples/a-tickets`](examples/a-tickets/).

## 1. Three parts that work together

| Part | Where | What it says |
|---|---|---|
| the lifecycle object | `sheets/*.yaml`, an object of the class `Lifecycle` | the states, the transitions, the effects, the field rules |
| the class | `model/*.yaml`: `lifecycle: "<URI>"` | that its objects follow that lifecycle |
| the ports of the class | `states: […]`, `transition: <name>` | in which states a port is available and which transition its logic may make |
| the logic of the port | `commit.transition` | makes the transition |

**A port does not change the state by declaring `transition`.** The declaration only
*allows* the logic of that port to make that transition; the logic makes it with the
instruction `commit.transition`. A port whose logic never calls `commit.transition`
leaves the state as it is.

## 2. The lifecycle object

<!-- quote: examples/a-tickets/sheets/lifecycle.yaml -->
```yaml
objects:
  - object_id: 71c0e700-0000-4000-8000-000000000001
    class: Lifecycle
    slug: ref-ticket
    body:
      name: ref.ticket
      description: The states of a support ticket
      states: [open, in_progress, resolved, closed]
      initial: open
      final: [closed]
      transitions:
        - {name: start, from: [open], to: in_progress}
        - name: resolve
          from: [in_progress]
          to: resolved
          guards:
            - {name: resolution_given, rule: "this.resolution is not null", message: "resolution_given: a resolved ticket states what was done"}
        - {name: reopen, from: [resolved], to: in_progress}
        - {name: close, from: [resolved], to: closed}
      effects:
        resolved:
          entry:
            - {set: {resolved_by: "ctx.principal"}}
          exit:
            - {set: {resolved_by: "null"}}
      field_rules:
        in_progress: {required: [assignee]}
        resolved: {read_only: [title, reporter], required: [resolution]}
        closed: {read_only: [title, reporter, assignee, resolution, resolved_by]}
```

The object is addressed by its class and slug: the class names it as
`lifecycle: "ubos://acme/Lifecycle/ref-ticket"` — `acme` is `vae` of `forge.toml`,
`ref-ticket` the `slug` above. The members `object_id`, `class`, `slug` and `body` of an
object file are explained in [chapter 07](07-seed.md).

<a id="kw-lifecycle-body"></a>
### Members of the body

| Key | Type | Required | Meaning |
|---|---|---|---|
| `name` | text | yes | name of the lifecycle, by convention `<buk>.<thing>` |
| `description` | text | yes | what the states mean |
| `states` | list of text | yes | the state names: distinct, snake_case, at least one |
| `initial` | text | yes | the state of a new object; one of `states` |
| `final` | list of text | no | the states an object does not leave. Informative: what stops a change is that no transition leaves the state |
| `transitions` | list | yes | the transitions (below); `[]` is allowed |
| `effects` | map | no | what happens on entering and leaving a state (below) |
| `field_rules` | map | no | which fields are fixed, required or hidden in a state (below) |

<a id="kw-lifecycle-transition"></a>
### Transitions

| Key | Type | Required | Meaning |
|---|---|---|---|
| `name` | text | yes | the name a port and `commit.transition` use; snake_case, once per lifecycle |
| `from` | list of text | yes | the states the transition leaves; at least one |
| `to` | text | yes | the state it enters |
| `guards` | list | no | conditions that must hold (below) |

<a id="kw-lifecycle-guard"></a>
### Guards of a transition

| Key | Type | Required | Meaning |
|---|---|---|---|
| `name` | text | yes | name of the guard, reported when it fails |
| `rule` | text | yes | an expression over `this`, `params` (the parameters of the port that makes the transition) and `ctx` ([chapter 02](02-model.md), the expression language). It is evaluated on the object **as the logic has left it** when it calls `commit.transition` — so a rule can require a field the same port has just set |
| `message` | text | no | the text reported |

A transition whose guard is false or `null` fails with `FLOW.GUARD_FAILED`; the details
name the transition and every failed guard:

```json
{"transition": "resolve", "failed": [{"name": "resolution_given", "message": "resolution_given: a resolved ticket states what was done"}]}
```

A guard has no clock: `today()` fails and `now()` is null in it. Check times in the
logic ([P-1](12-pitfalls-and-limits.md#p-1)).

<a id="kw-lifecycle-effect"></a>
### Effects

`effects` maps a state to the lists `entry` and `exit`. A transition runs the `exit`
effects of the state it leaves, then the `entry` effects of the state it enters, in the
commit of the transition.

| Key | Meaning |
|---|---|
| `entry` | the effects run when a transition enters the state |
| `exit` | the effects run when a transition leaves the state |
| `set` | an effect `{set: {field: expression, …}}`: the fields get the values of the expressions over `this`, `params` and `ctx`. `"null"` clears a field. No clock, as in a guard |
| `logic` | an effect `{logic: "<asset>#<function>"}`: the function of a logic asset runs on the object ([chapter 06](06-logic.md)) |

An effect is exactly one of `set` and `logic`. An effect that fails stops the transition
with `FLOW.EFFECT_FAILED`; the details name the state, `entry` or `exit`, and the code of
the cause. The `entry` effects of the `initial` state do not run when an object is
created: creation is not a transition.

<a id="kw-lifecycle-field_rule"></a>
### Field rules

`field_rules` maps a state to lists of field names:

| Key | Meaning |
|---|---|
| `read_only` | a commit that writes one of these fields of an object in the state fails with `FLOW.FIELD_RULE_VIOLATED` (`rule: read_only`). The rule looks at the state before the commit; a field that an effect of the same transition sets is exempt |
| `required` | a transition into the state fails with `FLOW.FIELD_RULE_VIOLATED` (`rule: required`) when one of these fields has no value. Checked after the effects |
| `hidden` | the generated views of the Server leave these fields out for an object in the state. Not an access rule: the field is still read by `read` |

## 3. The class and its ports

<!-- quote: examples/a-tickets/model/tickets.yaml -->
```yaml
    # the lifecycle is an object of sheets/lifecycle.yaml, named by its canonical URI;
    # a class with a lifecycle declares no field `state`
    lifecycle: "ubos://acme/Lifecycle/ref-ticket"
```

<!-- quote: examples/a-tickets/model/tickets.yaml -->
```yaml
      - name: resolve
        description: Resolve the ticket with a resolution
        kind: command
        permission: tickets.work
        impl: ref.tickets.logic#resolve
        states: [in_progress]
        transition: resolve
        guards: ["ctx.principal == this.assignee"]
        params:
          - {name: resolution, label: Resolution, description: What was done, type: text, required: true}
```

- `states` — the port is available in these states; in another state a call fails with
  `FLOW.PORT_UNAVAILABLE` before any guard or logic runs. A port without `states` is
  available in every state. This is how "a closed ticket takes no change" is written:
  no command port lists the state `closed`.
- `transition` — the one transition the logic of the port may make. `commit.transition`
  with another name, or from a port that names none, fails with
  `FLOW.TRANSITION_NOT_ALLOWED`; so does a transition whose `from` does not list the
  current state.
- `guards` of the port are checked before the logic, on the object as it is; the
  `guards` of the transition are checked when the logic makes the transition.

The logic of the port ([chapter 06](06-logic.md) explains the language):

<!-- quote: examples/a-tickets/logic/tickets.yaml -->
```yaml
        resolve:
          params: [resolution]
          body:
            - {do: read.get, args: {target: 'self_id'}, as: me}
            - {do: commit.update, args: {target: 'self_id', set: {resolution: 'params.resolution'}}}
            - {do: commit.transition, args: {target: 'self_id', transition: '"resolve"'}}
            - {return: '"resolved"'}
```

## 4. The state

- A new object is in the `initial` state.
- The state is **not a field**. It is not in the body, a class with a lifecycle declares
  no field `state`, and a commit that writes `state` fails with
  `FLOW.STATE_DIRECT_WRITE`. The state changes by transitions only.
- Logic reads it from the result of `read.get`: `{do: read.get, args: {target:
  'self_id'}, as: me}` then `me.state`. Expressions over `this` do not see it.
- An access policy sees it as the attribute `resource.state` ([chapter 04](04-access.md)).
- A governance sheet selects by it: `Ticket:closed { … }` ([chapter 05](05-approvals-and-workflows.md)).
- In a test of `kind: buk`, a `read` step compares the body, so it cannot expect a state;
  expose the state through a query port (the port `status` of `examples/a-visits` returns
  it) and expect its result.

<!-- quote: examples/a-tickets/tests/tickets.yaml -->
```yaml
      # a port is available in the states it names
      - {do: call, as: "did:example:sam", target: 7e570000-0000-4000-8000-0000000000a1, port: resolve, params: {resolution: Restarted}, error: FLOW.PORT_UNAVAILABLE}
      - {do: call, as: "did:example:sam", target: 7e570000-0000-4000-8000-0000000000a1, port: start, expect: in_progress}
      # the guard of the port: only the assignee resolves
      - {do: call, as: "did:example:rita", target: 7e570000-0000-4000-8000-0000000000a1, port: resolve, params: {resolution: Restarted}, error: FLOW.GUARD_FAILED}
      - {do: call, as: "did:example:sam", target: 7e570000-0000-4000-8000-0000000000a1, port: resolve, params: {resolution: Restarted}, expect: resolved}
```

## 5. Errors

| Code | When |
|---|---|
| `FLOW.PORT_UNAVAILABLE` | the port is not available in the current state |
| `FLOW.GUARD_FAILED` | a guard of the port or of the transition is false or `null` |
| `FLOW.TRANSITION_NOT_ALLOWED` | the port does not name the transition, the class has no lifecycle, or the transition does not leave the current state |
| `FLOW.EFFECT_FAILED` | an `entry` or `exit` effect failed |
| `FLOW.FIELD_RULE_VIOLATED` | a `read_only` field is written, or a `required` field is empty on entering a state |
| `FLOW.STATE_DIRECT_WRITE` | a commit writes `state` |
| `MODEL.INVALID_VALUE`, `MODEL.DECLARATION_INCOMPLETE`, `MODEL.INVALID_NAME` | the lifecycle object is malformed: an unknown state in `initial`, `final`, `from`, `to`, `effects` or `field_rules`; a transition without `name`, `from` or `to`; two transitions of one name |

## 6. What is checked, and what is not

`forge check` checks the form of the lifecycle object and, since DEC-148, what used to
fail only at run time ([chapter 11](11-errors.md) §11.2 explains each finding):

| Defect | Finding |
|---|---|
| a class whose `lifecycle` URI names no `Lifecycle` object of the Buk | `lifecycle_unknown` |
| a port whose `states` name a state the lifecycle does not have, or `states` on a class without a lifecycle | `port_state_unknown` |
| a port whose `transition` names a transition the lifecycle does not have | `port_transition_unknown` |
| a `field_rules` entry that names a field the class does not have | `field_rule_field_unknown` |
| a `set` effect that sets a field the class does not have, or whose expression does not parse or names an unknown field or parameter | `effect_invalid` |
| a guard of a transition that does not parse, names an unknown field or parameter, or is not boolean | `guard_invalid` |

The guards, effects and field rules are checked for every class that follows the
lifecycle, with the parameters of each port that names the transition — an `entry`
effect that reads `params.reason` is an error when one of the ports that enter the
state has no parameter `reason`.

It does **not** report:

- a state no transition reaches, or a state that is not `final` and has no way out;
- `now()` or `today()` in a guard or an effect ([P-1](12-pitfalls-and-limits.md#p-1));
- logic that calls `commit.transition` with a transition its port does not name
  ([P-7](12-pitfalls-and-limits.md#p-7)).

Draw the states and transitions before you write the ports, and write a test that
walks every transition and passes every guard at least once.

A lifecycle belongs to one class and its subclasses. The lifecycle of a subclass must
keep the initial state, every state and every transition of the parent's lifecycle; it
may add states and transitions.

Standard: STD-CLS-004 (lifecycle declaration), STD-ISA-017 (`commit.transition`),
STD-ISA-050 (availability of a port).

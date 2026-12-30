# 05 — Approvals, workflows and schedules

Three kinds of objects in `sheets/` make a Buk act over time and with several people:

| Object | Class | Does |
|---|---|---|
| a governance sheet | `GovernanceSheet` | declares rules for classes: above all, that a port call needs an **approval** |
| a workflow | `WorkflowDefinition` | a sequence of steps the kernel runs durably: call a port, wait for a time, decide, end |
| a schedule | `Schedule` | calls a port (or starts a workflow) at fixed times |

Example: [`examples/a-visits`](examples/a-visits/) — a visit is announced, the host
approves it, and a visit nobody decided expires when its day is over.

## 1. How an approval works

The kernel has approvals built in. A Buk does not store "approved by", does not check
who approves and does not keep an inbox: it declares the requirement, and the kernel
does the rest.

1. A governance sheet says: a command port call on objects of class `C` needs an
   approval, by these approvers.
2. Someone calls such a port **with `defer`**. The kernel runs the logic, but instead of
   committing its changes it stores them as a **pending change** for the approvers, and
   the call returns. Without `defer` the call fails with `RULE.DECISION_REQUIRES`.
3. An approver approves the pending change. The kernel checks that the approver is
   eligible and is not the person who asked (**the maker never approves**), then
   commits the stored changes — as the person who asked.
4. Or the approver rejects it, the requester withdraws it, it expires, or it becomes
   invalid because an object it would change was changed meanwhile.

**The rule selects objects, not a port** ([P-10](12-pitfalls-and-limits.md#p-10)). An approval rule on class `C` governs every
command port of `C`. A business class has several commands (`reject`, `cancel`, …) that
must not all wait for an approval. So the approval is asked for on an object of its own
small class with **one** command port — `VisitDecision.grant` here, `BookingDecision` in
`buks/rooms`, `LeaveStep` in `buks/leave`. Its logic marks the decision granted and
calls the port of the business object that makes the real change:

<!-- quote: examples/a-visits/logic/visits.yaml -->
```yaml
        grant:
          params: []
          body:
            - {do: read.get, args: {target: 'self_id'}, as: d}
            - {do: commit.update, args: {target: 'self_id', set: {outcome: '"granted"'}}}
            - {do: run.port, args: {target: 'this.visit', port: '"confirm"', params: {}}}
            - {return: '"granted"'}
```

All of it is the pending change; the approval applies it in one commit.

> **Changes with BPA 1.1** (DEC-139 item 3, DEC-143): an approval rule can name one
> port, so the separate decision class is no longer needed. BPA 1.1 also lets a port
> declare `on_end`, so that the business object is told when a pending change is
> applied, rejected, withdrawn, expires, becomes invalid or is reassigned. Under BPA
> 1.0 the package learns nothing of a rejection of the pending change itself: offer a
> `reject` port on the business object (and name it in `ui.approval`, [chapter 02](02-model.md)), and
> read who approved and when from the history of the object ([P-12](12-pitfalls-and-limits.md#p-12), [P-13](12-pitfalls-and-limits.md#p-13), [P-14](12-pitfalls-and-limits.md#p-14)).

## 2. Governance sheets

<!-- quote: examples/a-visits/sheets/approval.yaml -->
```yaml
  - object_id: 5e5e0000-0000-4000-8000-000000000051
    class: GovernanceSheet
    slug: ref-visits-approvals
    body:
      name: ref.visits.approvals
      layer: vendor
      description: One approval for the port grant of a visit decision, by the host it names
      source: 'VisitDecision { approvals: {count: 1, approvers: "this.host"}; }'
```

<a id="kw-sheet-body"></a>
### Members of the body

| Key | Type | Required | Meaning |
|---|---|---|---|
| `name` | text | yes | name of the sheet |
| `description` | text | yes | what the sheet declares |
| `layer` | text | yes | the layer of the cascade the sheet belongs to (below). A Buk uses `vendor` |
| `source` | text | yes | the sheet, in the grammar below. A source that does not parse is `RULE.PARSE_ERROR` with the position |
| `priority` | integer | no | orders sheets of one layer; a higher priority wins |
| `scope` | map | no | limits where the sheet applies: `vaes`, `branch_kinds`, `classes` (lists) |
| `cascading` | boolean | no | kept as given; not used by the examples |
| `tests` | list | no | rule tests of the sheet |
| `ast` | — | never written | the parsed form; the kernel derives it from `source` at commit |

<a id="kw-sheet-layer"></a>
### `layer`

From general to specific: `platform`, `industry`, `vendor`, `tenant`, `vae`, `unit`,
`object`. When two sheets declare the same property for an object, the more specific
layer wins. A Buk ships its sheets in the layer `vendor`; an organisation overrides
them in `tenant` or `vae` without touching the Buk.

### The grammar of `source`

```
Selector, Selector { property: value; property: value; }
```

<a id="kw-sheet-syntax"></a>

| Form | Meaning |
|---|---|
| `Visit { … }` | the objects of the class and its subclasses |
| `* { … }` | every object of every class. Careful: it includes the classes of other Buks and the kernel's own |
| `Visit:requested { … }` | the objects in a lifecycle state |
| `Visit[this.day >= d'2027-01-01'] { … }` | the objects for which an expression over `this` is true |
| `Visit:tag(vip) { … }` | `:tag(` slug `)` — the objects that carry a tag |
| `Visit:ctx(role = "ref.visits.user") { … }` | `:ctx(` key, `=` or `!=` or `in`, a text or a list of texts `)` — the requests whose context has the value |
| `Visit:rel(host)[…] { … }` | `:rel(` member `)` followed by `[expression]` — the objects whose related object satisfies the expression |
| `property: value;` | a declaration. Every declaration ends with `;` |
| `property: value !locked;` | `!locked`: no sheet of a more specific layer may override the declaration (`RULE.LOCKED_OVERRIDE`) |
| `property: decide(table, …);` | `decide(` … `)`: the value is computed by a decision table (STD-LGS-045) |
| `// …` | a comment to the end of the line |

Values are written as in the expression language: `true`, `1`, `"text"`, `[a, b]` lists
and `{key: value}` maps with unquoted keys. An expression that is a *value* — the
`approvers` of an approval, the `rule` of an invariant — is written as a text:
`approvers: "this.host"`.

<a id="kw-sheet-ctx"></a>
The keys of a `:ctx(…)` qualifier: `branch_kind`, `channel`, `role`, `principal_kind`,
`vae`, and — where a write is decided — `origin`, `origin_port` and `origin_asset`
(the meanings are those of [chapter 04](04-access.md), the context).

<a id="kw-sheet-property"></a>
### Properties

A property that is not in this list is `RULE.UNKNOWN_PROPERTY`. The first five are what
the examples and the sample Buks use; for the others this reference gives the value form
and the clause, not more — check their effect with a test before you rely on one.

| Property | Value | Effect |
|---|---|---|
| `approvals` | an integer, or a map (below) | a command port call on a matched object needs approvals |
| `maker_checker` | boolean | the initiator cannot approve. For a pending change the kernel applies this rule in any case |
| `validations` | list of `{name, rule, severity, message}` | further validations of the matched objects, as those of a class ([chapter 02](02-model.md)) |
| `invariants` | list (below) | rules checked for every written object of the scope classes |
| `read_only` | boolean | a commit that changes a matched object fails with `RULE.DECLARATION_UNSATISFIED`. With a state selector: `Visit:approved { read_only: true; }` |
| `field_required` | list of field names | further required fields (`RULE.DECLARATION_UNSATISFIED`) |
| `field_default` | map field → value | fills the absent fields of a created object. This — not `default` of a field declaration — is how a default value is declared |
| `write_policy` | `direct` or `change_set` | raises the write policy of the matched classes ([chapter 02](02-model.md)) |
| `classification` | map field → level | raises the classification of a field |
| `audit_level` | `basic`, `standard`, `strict` | `strict` requires a message and a reason on every commit |
| `require_signature` | boolean | command ports need a signature step |
| `decisions` | list of `{name, when, outcome, steps, message}` | decisions before a command port: `outcome` is `allow`, `deny` or `require` (STD-LGS-031) |
| `field_visibility` | map field → `visible`, `hidden`, `read_only` | flags for generated views |
| `mask` | map field → `hide`, `partial`, `hash` | masking of a field in reads |
| `rate_limit` | `{per, count}` | calls per principal and port; `per` is `second`, `minute`, `hour` or `day` |
| `retention` | `{min, max, trigger}` | retention periods (durations) |
| `notify` | list of rules | notifications |

<a id="kw-sheet-approvals"></a>
### `approvals`

`approvals: 1;` is short for `approvals: {count: 1};`.

| Key | Type | Required | Meaning |
|---|---|---|---|
| `count` | integer ≥ 1 | yes | how many approvals are needed |
| `approvers` | text | no | an expression over `this` — the object of the port call — that gives a principal (a DID) or a list of principals: `"this.host"`. Evaluated once, when the call is made; the approvers then stay fixed. A result that is null or empty refuses the call with `RULE.DECISION_REQUIRES` (`approval: no_approver`) |
| `principals` | list of text | no | fixed approvers, by DID |
| `roles` | list of text | no | everyone who holds one of the roles may approve |
| `order` | text | no | see below |
| `incompatible` | list of text | no | ports of the same object: a principal who made a committed call of one of them cannot approve (`incompatible_duty`) |
| `expires_in` | duration | no | the pending change expires this long after the call: `"P2D"` |

Who may approve: a principal named by `approvers` or `principals`, or holding one of
`roles`. **When none of the three is given, everyone except the maker may approve.**
Always name the approvers.

<a id="kw-sheet-approvals-order"></a>

| `order` | Meaning |
|---|---|
| `any` | the approvals come in any order (the default) |
| `sequence` | the named principals approve in the order they are listed |

An approval is refused with `IAM.DENIED` when the approver

- is the maker of the pending change, or the principal the maker acted for
  (`sod: maker_checker`) — **nobody approves their own request**, whatever the sheet
  says. So when the natural approver is the requester (a manager booking their own
  room), the logic must name someone else, as `decider_of` in `buks/rooms` does;
- has already decided on it (`one_decision_per_principal`);
- is not eligible (`approval: not_eligible`) or is out of sequence.

<a id="inbox"></a>
### Approvals in the inbox

The inbox of the web client ([chapter 14](14-generated-ui.md) §7) shows a person the
pending changes that wait for that person. Two things about it are decided by the Buk,
and neither by the governance sheet alone.

**Who sees an approval.** A pending change is listed for a person — who did not ask
for it and has not decided it — when

- a requirement **names that person** (`approvers: "this.approver"`, `principals`), or
- a requirement names **no person** (`roles: […]`, or nothing) **and the policies
  permit that person `approve` on the object of the requirement**.

In the second case the roles of the requirement are not compared: the list follows the
`approve` policy, not the sheet. The kernel compares them when the decision is made, so
a person the rule does not admit gets `IAM.DENIED` on pressing Approve — but the card
was there. The usual policy "everybody with a role of the Buk may `approve` step
objects; the rule says who" therefore puts the approval of finance into the inbox of
every employee ([P-35](12-pitfalls-and-limits.md#p-35)).

**Narrow the `approve` policy to the designated approver.** For a rule on a role,
permit the role for the objects that rule selects; for a rule on a person, permit where
the object names the person:

<!-- quote: examples/c-two-level/sheets/access.yaml -->
```yaml
      source: >-
        permit(principal, action == UBOS::Action::"approve", resource is UBOS::Model::ClaimStep)
        when { (principal in UBOS::Role::"claims.finance" && resource has level && resource.level == 2)
        || (resource has approver && resource.approver == context.principal
        && (principal in UBOS::Role::"claims.employee" || principal in UBOS::Role::"claims.finance")) };
```

(`approve` is decided on the object only, so this policy needs no
`resource is UBOS::Branch` — unlike the permission of a port,
[chapter 04](04-access.md#port-twice).) `forge test` does not run the inbox. What a test
can prove is the policy: an `authorize` for `approve` on the step object, `allow: false`
for everybody who must not see the card.

<!-- quote: examples/c-two-level/tests/access.yaml -->
```yaml
      - {op: authorize, input: {branch: feature/t, principal: "did:example:ines", role: claims.employee, action: approve, resource: {object_id: {"$ref": "l2/body/step"}}}, expect: {match: subset, result: {allow: false}}}
      - {op: authorize, input: {branch: feature/t, principal: "did:example:chen", role: claims.employee, action: approve, resource: {object_id: {"$ref": "l2/body/step"}}}, expect: {match: subset, result: {allow: false}}}
      - {op: authorize, input: {branch: feature/t, principal: "did:example:fay", role: claims.finance, action: approve, resource: {object_id: {"$ref": "l2/body/step"}}}, expect: {match: subset, result: {allow: true}}}
```

The people offered under **Reassign** are chosen the same way: those the policies
permit `read` and `approve` on the object.

**What the card shows.** A card shows **the object the governed port belongs to** — the
step or decision object — with its fields, in the order of their declaration, as far
as the approver may read them ([P-36](12-pitfalls-and-limits.md#p-36)). It does not
show the business object: `ui.approval: {object: …}` makes the business object known
to the inbox for its reject and withdraw ports, nothing more. An approver who sees
"level 1, requested by Chen, outcome open" cannot decide. **Copy the fields the
approver decides on onto the step object** when the logic creates it — the amount, a
one-line summary:

<!-- quote: examples/c-two-level/model/claims.yaml -->
```yaml
      - {name: amount, label: Amount, description: "Amount of the claim in USD, copied from the claim for the approver", type: decimal, required: true}
      - {name: summary, label: Summary, description: "What the money was spent on, copied from the claim for the approver", type: text, required: true}
```

The copy is taken when the step is made; if the business object may change while the
approval is open, either forbid the change of those fields (`field_rules`,
[chapter 03](03-lifecycles.md)) or update the step in the same port. The approver must
be permitted `read` on the step object, or the card has a heading and no fields.

The order of the list, in the inbox and in the operation `pending_changes` of a test, is
the order of creation, the oldest first. A pending change without `expires_in` is open
for 30 days ("open until" on the card).

<a id="kw-sheet-invariant"></a>
### `invariants`

An invariant is a rule the kernel checks for every object a commit writes whose class is
in the scope.

```
Visit { invariants: [{name: "visitor_named", scope: ["Visit"], rule: "len(this.visitor) > 1", severity: "error", message: "visitor_named: a visit names its visitor"}]; }
```

| Key | Type | Required | Meaning |
|---|---|---|---|
| `name` | text | yes | name of the invariant |
| `scope` | list of text | yes | the classes whose written objects are checked; at least one |
| `rule` | text | yes | an expression over `this`, true for a valid object; a `null` result is not a violation |
| `severity` | text | yes | `error` fails the commit with `RULE.VALIDATION_FAILED`, whose `details.violations` list the invariant with the code `RULE.INVARIANT_VIOLATED`; `warning` and `info` report |
| `message` | text | no | the text reported |

The rule sees one object. A rule over several objects — no two bookings overlap — is
written in the logic of the port, which queries and fails with `RULE.INVARIANT_VIOLATED`
([chapter 06](06-logic.md)); mark that port `serializable` and `retryable` so that two calls at the
same moment cannot both pass.

Standard: STD-LGS-001, -002 (grammar and sheet object), STD-LGS-011 (properties),
STD-LGS-020…022 (matching and cascade), STD-LGS-030 (validations and invariants),
STD-LGS-041, -042 (approval requirements, separation of duties), STD-TXN-060 (pending
changes).

## 3. Workflows

A workflow is a small durable program. The kernel stores its position with every step,
so it survives restarts, waits for days without cost and is never run twice.

<!-- quote: examples/a-visits/sheets/approval.yaml -->
```yaml
      variables:
        - {name: visit, type: text}
        - {name: decision, type: text}
        - {name: day, type: date}
        - {name: state, type: text}
      start: ask
      steps:
        ask:
          type: action
          target_expr: params.decision
          port: grant
          defer: true
          next: wait
        wait:
          type: timer
          due: params.day
          next: check
        check:
          type: action
          target_expr: params.visit
          port: status
          result: state
          next: route
        route:
          type: decision
          cases:
            - {when: 'params.state == "requested"', next: expire}
          default: done
        expire:
          type: action
          target_expr: params.visit
          port: expire
          next: done
        done: {type: end}
```

It is started by logic with `run.workflow`, one instance per visit:

<!-- quote: examples/a-visits/logic/visits.yaml -->
```yaml
            - do: run.workflow
              args:
                definition: '"5e5e0000-0000-4000-8000-000000000042"'
                variables: {visit: 'v.object_id', decision: 'd.object_id', day: 'params.day'}
```

<a id="kw-workflow-body"></a>
### Members of the body

| Key | Type | Required | Meaning |
|---|---|---|---|
| `name` | text | yes | name of the workflow |
| `description` | text | yes | what it does |
| `variables` | list | no | the variables of an instance |
| `start` | text | yes | the name of the first step |
| `steps` | map | yes | the steps by name |

<a id="kw-workflow-variable"></a>
A variable has a `name`, a `type` (a value type of [chapter 02](02-model.md)) and optionally a
`default`, the value when the start gives none. A start that names an undeclared
variable is refused. **In every expression of a step the variables are read as
`params.<name>`** — `params.day`, not `day`.

<a id="kw-workflow-step-type"></a>
### Step types

| `type` | Does | Then |
|---|---|---|
| `action` | calls a port of an object | `next`; after a failure `on_error` |
| `timer` | waits for a duration or until a due time | `next` |
| `decision` | chooses the next step by conditions or a decision table | the `next` of the first true case, else `default` |
| `wait_event` | waits for an event with a correlation key | `next` |
| `human_task` | waits until a person completes a task | `next` |
| `parallel` | starts several branches at once | each branch; they meet at the `join` step |
| `join` | waits for every branch of its `parallel` step | `next` |
| `sub_workflow` | starts another workflow and waits for its end | `next` |
| `end` | ends the instance | — |

<a id="kw-workflow-step"></a>
### Members of a step

| Key | Step type | Required | Meaning |
|---|---|---|---|
| `type` | all | yes | the step type |
| `next` | all but `decision`, `parallel`, `end` | yes | the following step. Also the member of a case of a decision |
| `result` | `action`, `wait_event`, `human_task` | no | the variable that receives the result of the port, the payload of the event or the data of the task. It must be a declared variable |
| `target` | `action` | one of the two | the object, as a constant identifier or URI |
| `target_expr` | `action` | one of the two | the object, as an expression over the variables: `params.visit` |
| `port` | `action` | yes | the port to call |
| `params` | `action` | no | the parameters, a map of **expressions**: `{chain: params.chain}`. A constant text is written as an expression: `{reason: '"expired"'}` |
| `defer` | `action` | no | `true`: the call is a deferring request — when the port needs an approval, a pending change is stored and the workflow goes on (section 1). Without it a port that needs an approval fails the step with `RULE.DECISION_REQUIRES` |
| `retries` | `action` | no | how often a failed call is tried again; default 0 |
| `on_error` | `action` | no | the step after the last failed attempt; without it the failure is recorded with the instance (below) |
| `after` | `timer` | one of the two | a duration from entering the step: `"P2D"`, `"PT30M"` |
| `due` | `timer` | one of the two | an expression that gives an instant or a date: `params.day`, `add_business_days(today(), 2, "ubos://acme/BusinessCalendar/office")`. **A date is due when the day is over** — at the first instant of the following day |
| `calendar` | `timer` with `due` | no | the URI of a business calendar whose `time_zone` decides when a due date ends; UTC without it |
| `cases` | `decision` | unless `table` | a list of `{when, next}` |
| `when` | a case | yes | the condition of a case, an expression over the variables |
| `default` | `decision` | yes | the step when no case is true |
| `table` | `decision` | no | a decision table (identifier or URI) in place of `cases` |
| `inputs` | `decision` with `table`, `sub_workflow` | with `table` | name → expression: the inputs of the table or of the child |
| `output` | `decision` with `table` | with `table` | the output of the table that selects the branch |
| `branches` | `parallel`; `decision` with `table` | yes | `parallel`: a list of two or more first steps; table decision: a map from output value to step |
| `join` | `parallel` | yes | the name of its `join` step |
| `event_type` | `wait_event` | yes | the type of the event waited for |
| `correlation` | `wait_event` | yes | an expression that gives the correlation key |
| `buffer` | `wait_event` | no | a duration: an event that arrived this long before the step started waiting still counts |
| `assignee` | `human_task` | no | the principal who completes the task |
| `task` | `human_task` | no | the task shown to the assignee, kept as given |
| `definition` | `sub_workflow` | yes | the child workflow (identifier or URI) |
| `outputs` | `sub_workflow` | no | parent variable → child variable, copied when the child ends |
| `outcome` | `end` | no | how the instance ends (below) |

<a id="kw-workflow-outcome"></a>
`outcome` is `completed` (the default) or `failed`.

### What to know

- **Who the steps run as.** Every action step runs as the principal who started the
  instance, in the role that principal had — not as whoever advanced the clock or
  approved. The ports a workflow calls need a permission that role holds, and their
  guards see that principal as `ctx.principal`.
- **A workflow does not wait for an approval.** An action with `defer` goes on at once.
  The pattern of the example is: ask, then wait for the latest time a decision is
  useful, then look at the business object and clean up if nothing was decided.
- **Ask before you act.** A step whose port is not available in the current state
  fails. The example therefore reads the state first (`check`) and expires only a visit
  that still waits.
- **A step that fails** is tried again `retries` times, then goes to `on_error`.
  Without `on_error` the failure is recorded with the instance; after three failures in
  a row with the same error the instance is suspended and waits for an operator
  (STD-TXN-093).
- **An instance is pinned to the version of its definition.** Changing a workflow in a
  new version of the Buk does not change running instances ([chapter 09](09-upgrades.md)).
- `forge check` checks the form: step types, that `start`, `next`, `default`,
  `on_error`, `join` and the branches name steps, that `result` names a variable. It
  does not check that the ports and the variables used in expressions exist; a test
  that advances the clock past every timer does ([chapter 08](08-tests.md)).

Standard: STD-TXN-090 (definitions and instances), STD-TXN-091 (events, timers, tasks),
STD-TXN-093 (failures), STD-ISA-056 (`run.workflow`).

## 4. Schedules

<!-- quote: examples/a-visits/sheets/approval.yaml -->
```yaml
  - object_id: 5e5e0000-0000-4000-8000-000000000061
    class: Schedule
    slug: ref-visits-morning
    body:
      name: ref-visits-morning
      description: The morning check of the reception, at 07:00 on every working day
      rule: {cron: "0 7 * * 1-5"}
      time_zone: UTC
      misfire: skip
      run_as: "did:ubos:acme:5e5e0000-0000-4000-8000-0000000000f1"
      target:
        kind: port
        target: 5e5e0000-0000-4000-8000-000000000002
        port: morning_check
        params: {}
```

<a id="kw-schedule-body"></a>
### Members of the body

An unknown member is refused (`MODEL.INVALID_VALUE`).

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `name` | text | yes | — | name of the schedule |
| `description` | text | no | — | what it does and when |
| `rule` | map | yes | — | when it fires (below) |
| `time_zone` | text | no | `UTC` | the IANA time zone the rule is read in: `America/New_York`. The local time is kept across daylight saving changes |
| `window` | map | no | always | the dates between which it fires |
| `misfire` | text | no | `fire_once` | what happens to slots missed while the node was down |
| `target` | map | yes | — | what a firing does (below) |
| `run_as` | text | yes | — | the DID of the principal a firing runs as. The organisation must register that principal and give it the role the Buk's policies permit ([chapter 04](04-access.md)); until then no slot fires |
| `enabled` | boolean | no | true | `false`: the schedule does not fire |
| `paused` | boolean | no | false | `true`: the schedule does not fire |
| `branch` | text | no | the line of the schedule object | the branch the target runs on |

<a id="kw-schedule-rule"></a>
### `rule` and `window`

| Form | Meaning |
|---|---|
| `rule: {cron: "5 0 1 1 *"}` | `cron`: five fields `minute hour day month weekday` with numbers, `*`, lists (`1,15`), ranges (`1-5`) and steps (`*/15`). Weekday 0 is Sunday. When day and weekday are both restricted, a date matches when either does |
| `rule: {calendar: "ubos://acme/BusinessCalendar/office", at: "07:00"}` | one slot at the local time `at` on every business day of the `calendar` |
| `window: {from: "2027-01-01", to: "2028-01-01"}` | slots on dates from `from` up to, not including, `to`; either may be left out |

<a id="kw-schedule-misfire"></a>

| `misfire` | After an outage |
|---|---|
| `fire_once` | the latest missed slot is fired once (the default) |
| `fire_all` | every missed slot is fired, in order |
| `skip` | no missed slot is fired |

<a id="kw-schedule-target"></a>
### `target`

| `kind` | Members | Does |
|---|---|---|
| `port` | `target` (object identifier or URI), `port`, optional `params` | calls the port |
| `logic` | `asset`, `function`, optional `args` | runs a function of a logic asset |
| `workflow` | `definition`, optional `variables` | starts a workflow instance |
| `close_period` | `period` | closes a period of a ledger |

A value of the target may be computed for the slot: write the map `{expr: "<expression>"}`
in place of the value. The expression reads `params.slot` (the instant of the slot),
`params.date` (its local date), `params.year`, `params.month` and `params.day`:

```yaml
        target: {expr: 'concat("ubos://acme/LeaveYear/", text(params.year))'}
```

Make the port of a schedule safe to call twice and at any time: a firing whose process
fails is fired again.

A slot is fired at most once. Schedules are fired by the Server; a test of `kind: buk`
does not fire them — test the port the schedule calls, and let `forge check` validate
the form of the schedule.

> **A limit of BPA 1.0** (STD-TXN-095, note): `run_as` is a constant, so a Buk can ship
> a usable schedule only when it knows the DID of the service principal in the target
> VAE. The examples and `buks/leave` use a DID of the authority the Buk is built for
> (`did:ubos:acme:…`) and document that the organisation registers it.

Standard: STD-TXN-095.

# 04 — Access

Who may do what is written as **policies**: objects of the class `Policy` in `sheets/`,
each holding one policy in the Cedar policy language. The kernel asks the policy set for
every port call, every read and every write, and denies what no policy permits.

Example: [`examples/a-visits/sheets/access.yaml`](examples/a-visits/sheets/access.yaml),
tested by [`examples/a-visits/tests/access.yaml`](examples/a-visits/tests/access.yaml).

## 1. The rule: with policies, everything is denied that is not permitted

| Where | What decides |
|---|---|
| a Server that restricts its principals (the production preset) | the policy set of the branch, for every request. A branch without an enabled policy permits **nothing** |
| `forge dev` and other open presets | no policy is asked: every principal may do everything |
| a test of `kind: buk` ([chapter 08](08-tests.md)) | no policy is asked: the steps run without access control ([P-18](12-pitfalls-and-limits.md#p-18)) |
| a test of `kind: scenario` with `fixture: installed` | the policy set, as on a Server with `--access policy`: ports, reads and writes, the named permissions of section 4 (`workflow.start`, `commit.raw`, `branch.create`, …) for a step that a principal makes, and a Buk without any policy permits nothing but to the role `admin` (section 7; FR-DEV-054) |

So a Buk whose shipped tests pass can still be unusable on a real Server, where nobody
holds a permission. **A Buk ships the policies that make it usable**, and tests them
(section 7).

The policy set that governs a branch is the set of enabled `Policy` objects of its
protected line (`main`): the policies your Buk installs, those of every other Buk and
those the organisation writes. Policies only **permit** in the examples of this
reference; a `forbid` policy overrides every `permit`, also those of other Buks, so a
Buk should not ship one.

## 2. A policy object

<!-- quote: examples/a-visits/sheets/access.yaml -->
```yaml
  - object_id: 5e5e0000-0000-4000-8000-0000000000a1
    class: Policy
    slug: ref-visits-ports
    body:
      name: ref-visits-ports
      description: People announce visits, read them and reject them (the guard of reject names the host); the workflow acts as the person who announced
      source: >-
        permit(principal in UBOS::Role::"ref.visits.user",
        action in [UBOS::Action::"visits.read", UBOS::Action::"visits.announce", UBOS::Action::"visits.flow"], resource);
```

<a id="kw-access-policy"></a>

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `name` | text | yes | — | name of the policy; reported in decisions and in the errors of a policy that does not validate |
| `description` | text | yes | — | what the policy permits, in words |
| `source` | text | yes | — | **one** Cedar policy: `permit(principal…, action…, resource…) when { … };` |
| `enabled` | boolean | no | true | `false` keeps the object and takes the policy out of the set |

The source is validated when the object is committed — at `forge check` — against the
entity model generated from the classes of the VAE: an unknown action, an unknown class
or a field that policies cannot see is `MODEL.INVALID_VALUE` with the message of the
validator.

## 3. The entity model

<a id="kw-access-entity"></a>

| Entity type | Is | Use in a policy |
|---|---|---|
| `UBOS::User` | the principal, identified by its DID | `principal` (always a user) |
| `UBOS::Role` | a role; a user is *in* its roles | `principal in UBOS::Role::"ref.visits.user"` |
| `UBOS::Action` | an action | `action == UBOS::Action::"visits.read"`, `action in [UBOS::Action::"read", UBOS::Action::"read_history"]` |
| `UBOS::Class` | a class; an object is *in* its class and in every class it extends | `resource in UBOS::Class::"VisitDesk"` |
| `UBOS::Model` | the namespace of the object types: one type per class | `resource is UBOS::Model::Visit`, then its fields: `resource.host` |
| `UBOS::Branch` | a branch, with `name` and `kind`; an object is in its branch | the resource of the named permissions (section 5) |
| `UBOS::VAE` | the VAE; branches and classes are in it | rarely needed |

**Roles** are plain names. A Buk invents its role names (by convention
`<buk>.<role>`: `ref.visits.user`, `rooms.admin`) and uses them in its policies; who
holds which role is set by the organisation in its identity directory, not by the Buk. A
principal may hold several roles, of several Buks. Document the roles of your Buk at the
top of `sheets/access.yaml` and in its README.

Use `in UBOS::Class::"X"` when only the class matters and `is UBOS::Model::X` when the
condition reads fields of the object — only after `is` does the validator know the
fields.

<a id="kw-access-attribute"></a>
### What a policy sees of an object

Every object has the attributes `class`, `slug`, `branch` and — for a class with a
lifecycle — `state`. Besides them, its **fields**, with these limits:

- only fields classified `public` or `internal` ([chapter 02](02-model.md)); a `personal` field is
  invisible to policies;
- only scalar fields. `integer` is a Cedar `Long`, `boolean` a `Bool`; `text`, `enum`,
  `reference`, `date`, `instant`, `time` and `decimal` are `String`; `money` is a record
  `{amount, currency}` of strings; a list of texts is a set of strings;
- **every field is optional in the model, also a `required` one.** A policy that reads
  `resource.host` without `resource has host` does not validate ("unable to guarantee
  safety of access to optional attribute"). Always write the `has` first:

<!-- quote: examples/a-visits/sheets/access.yaml -->
```yaml
        || (resource is UBOS::Model::Visit && resource has host && resource has requester
        && (resource.host == context.principal || resource.requester == context.principal))
```

The operation `policy_schema` of the kernel returns the whole model as a Cedar schema —
every entity type with its attributes and every action. A one-step test prints it:

```yaml
  - name: schema
    kind: scenario
    fixture: installed
    steps:
      - {op: policy_schema, input: {}, expect: {match: subset, result: {schema: show-me}}}
```

The test fails, and its failure shows the schema as `actual`.

## 4. Actions

An action is one of three things.

**The `permission` of a port.** Every port names a permission ([chapter 02](02-model.md)); that name
is an action. Calling the port needs a policy that permits the action **on the object
and on the branch of the call** — the kernel decides it twice, and both decisions must
permit (section 6, "A port permission is decided twice"). A policy without a condition
on the resource (`permit(principal in …, action == …, resource);`) passes both. This is
the main tool: give ports that belong together one permission and permit it to a role.

<a id="kw-access-action"></a>
**The actions of the kernel** — what an instruction or a host operation does to an
object:

| Action | Needed for (instruction of logic or host operation) |
|---|---|
| `read` | reading an object, also as a row of a query: `read.get`, `read.timeline`, `read.diff`, `read.actions`, `read.balance`, `search.query`, `run.validate` |
| `read_history` | `read.history`: the history of an object |
| `create` | `commit.create` |
| `update` | `commit.update`, `commit.move`, `commit.link`, `commit.unlink` |
| `end` | `commit.end` |
| `append` | `commit.append`: a ledger entry |
| `correct` | `commit.reverse`, `commit.adjust`: the correction of a ledger entry |
| `execute` | `run.logic`, `run.workflow` |
| `evaluate` | `run.decision` |
| `reflect` | `read.effective`: the effective definition of a class |
| `explain` | `read.explain` |
| `emit` | `emit.event` |
| `notify` | `emit.notify` |
| `invoke` | `call.connector` |
| `ask` | `ask.model` |
| `permission` | the catalogue's word for "the permission the port names": `run.port` needs the `permission` of the port it calls, not an action of this name |
| `query` | a query of a host or a client |
| `merge` | the merge of a branch |
| `approve` | the decision on a pending change of the object ([chapter 05](05-approvals-and-workflows.md)) |
| `export` | an export of data |

`commit.transition` needs no action of its own: the port that names the transition was
permitted.

A denied `read`, `read_history`, `reflect` or `explain` answers as if the object did not
exist (`IAM.NOT_FOUND`). Every other denied action answers `IAM.DENIED` when the
principal may `read` the resource the decision was about, and `IAM.NOT_FOUND` with the
message `not visible` when not — the refusal must not tell that the object exists.
`IAM.DENIED` names the action in its details; `IAM.NOT_FOUND` names nothing — not the
action, not the resource, not a policy. Section 6 says how to find out which decision
refused.

<a id="kw-access-permission"></a>
**The named permissions of the kernel's operations.** They are decided on the branch
the operation acts on (`resource` is the branch, so write `resource` without a
condition):

| Permission | Operation |
|---|---|
| `workflow.start` | start a workflow — needed by whoever calls a port whose logic uses `run.workflow` |
| `commit.raw` | commit changes without a port |
| `branch.create`, `branch.merge`, `revert` | branches |
| `changeset.approve`, `change.approve` | approve a change set; administrative approval of pending changes |
| `buk.install`, `buk.upgrade`, `buk.remove` | package administration |
| `delegation.give`, `delegation.read`, `delegation.write`, `delegation.admin` | delegations |
| `task.create`, `task.work`, `task.complete`, `task.reassign`, `task.read`, `queue.define` | tasks and work queues |
| `event.deliver` | deliver an event to a waiting workflow |
| `rule.test` | run rule tests |
| `period.close`, `restate` | close a period of a ledger, restate |
| `ledger.match`, `ledger.ingest`, `projection.rebuild` | ledger operations |

A business Buk normally permits `workflow.start` (for its own workflow) and nothing
else of this list; the rest belongs to the organisation's administrators.

## 5. The context

<a id="kw-access-context"></a>

| Key | Present | Value |
|---|---|---|
| `principal` | always | the DID of the principal, as text — compare it with a field: `resource.host == context.principal` |
| `principal_kind` | always | `human`, `service`, … |
| `channel` | always | how the request came: `api`, … |
| `vae` | always | the authority of the VAE |
| `branch_kind` | always | `main`, `feature`, `sandbox`, … |
| `role` | when the request names one | the role the principal acts in |
| `auth_level` | when known | the authentication level |
| `origin` | for an instruction of logic and for a commit | `port` or `logic` when logic runs the instruction, `commit` for a change given directly |
| `origin_port` | with `origin` of logic | the port whose logic runs: `Visit.reject` |
| `origin_asset` | with `origin` of logic | the name of the logic asset: `ref.visits.logic` |
| `workflow` | for `workflow.start` | the slug of the workflow definition |
| `workflow_package` | for `workflow.start` | the Buk that shipped the definition |

Optional keys need `context has <key>` before they are read.

## 6. The policies a Buk ships

Nearly every Buk needs the same five kinds. They are those of
`examples/a-visits/sheets/access.yaml`, `buks/rooms` and `buks/leave`.

**1. Ports for roles.** One policy per group of permissions and roles (section 2).

**2. The logic policy.** What the logic of a port reads, writes and calls is decided
too — with the origin keys in the context. One policy permits everything the logic of
*this* Buk does, to whoever was permitted the port:

<!-- quote: examples/a-visits/sheets/access.yaml -->
```yaml
      source: >-
        permit(principal, action, resource)
        when { context has origin_port && context has origin_asset && context.origin_asset == "ref.visits.logic" };
```

With it, **no role needs a permission to write the classes of the Buk**: a person
changes a visit through its ports and in no other way. Do not permit `create`, `update`
or `end` on your classes to a role unless people are meant to edit the objects freely.
Without this policy every port fails at its first instruction.

**3. The start of the Buk's workflow,** when logic uses `run.workflow`. Name the
workflow, so that the grant does not cover others:

<!-- quote: examples/a-visits/sheets/access.yaml -->
```yaml
        permit(principal in UBOS::Role::"ref.visits.user", action == UBOS::Action::"workflow.start", resource)
        when { context has workflow && context.workflow == "ref-visits-approval" };
```

The kernel limits a `workflow.start` grant that a Buk ships to the workflows of that
Buk in any case (DEC-141).

**4. Approvals,** when a governance sheet asks for one ([chapter 05](05-approvals-and-workflows.md)): the action
`approve` on the class whose port is governed. The policy says who may decide at all;
the approval rule says who is the approver of one object. Where the rule names a
**role**, write the policy as narrow as the rule: the inbox of the web client lists such
an approval for everybody the policy permits
([chapter 05](05-approvals-and-workflows.md#inbox), [P-35](12-pitfalls-and-limits.md#p-35)).
The example's rule names a person (`approvers: "this.host"`), so its policy may stay on
the role:

<!-- quote: examples/a-visits/sheets/access.yaml -->
```yaml
        permit(principal in UBOS::Role::"ref.visits.user", action == UBOS::Action::"approve",
        resource is UBOS::Model::VisitDecision);
```

**5. Reads.** `read` and `read_history` on the classes people may look at — all objects
of a class, or the rows a condition selects.

### Things that surprise

- **A row rule on `read` does not reach what a port returns.** The logic of a port
  reads under the logic policy, not under the caller's `read` permission. In
  `examples/a-visits`, a person who may not read a visit still gets its state from the
  port `status`, because the role holds `visits.read` (the last step of
  `tests/access.yaml` shows it). Every port of an object whose rows are restricted
  needs the restriction again — see the next section.
- **A guard is not a policy, and both are needed.** "Only the host rejects" is a guard
  (`ctx.principal == this.host`): data decides it. "People with the role may call
  reject" is a policy. A port without a guard is open to everyone the policy permits.
- **A permission no role holds.** A port that only the logic of the Buk calls
  (`run.port`) gets a permission that no policy permits to a role (`visits.internal`,
  `rooms.internal`); the logic policy covers the call from logic. Where no policy is
  asked the port is open, so it also checks itself ([P-22](12-pitfalls-and-limits.md#p-22)).
- **The principal of a workflow step and of a schedule.** The steps of a workflow run
  as the principal who started the instance, so that person's role must hold the
  permissions of the ports the workflow calls (`visits.flow`). A schedule runs as the
  principal `run_as` names; give it a role of its own (`ref.visits.jobs`).
- **`ui: {hidden: true}` is not an access rule** ([chapter 02](02-model.md)).

<a id="port-twice"></a>
### A port permission is decided twice: on the object and on the branch

When a port is called, the kernel asks the policy set for the permission of the port
**two times**: with the object as the resource, then with the branch of the call as the
resource (`UBOS::Branch`). The call is admitted only when both decisions permit. The
same holds for every instruction of logic and for every change of a direct commit; for
those the logic policy and a plain `permit(…, resource)` pass both without anybody
noticing. (The code: `EngineHost::permit` in `crates/ubos-dvm/src/execution.rs`; the
design names it "on the resource and on the branch", `DSN-DVM-807`: it is how a
permission can be given or withheld per branch, FR-VER-026.)

It matters as soon as the policy of a port action has **a condition on the resource** —
a class, or a field of the object. The branch is not an object of the class and has no
field, so the second decision finds no policy:

| Policy of the port action `absence.view` | On the object | On the branch | The call |
|---|---|---|---|
| `permit(principal in …, action == …, resource);` | permit | permit | admitted |
| `… resource in UBOS::Class::"AbsenceRecord");` | permit | **no policy** | refused for everybody |
| `… resource) when { resource has employee && resource.employee == context.principal };` | permit for the employee | **no policy** | refused for everybody |
| `… resource) when { resource is UBOS::Branch \|\| (resource is UBOS::Model::AbsenceRecord && resource has employee && resource.employee == context.principal) };` | permit for the employee | permit | admitted for the employee, refused for the others |

**The rule: a policy that puts a condition on the resource of a port action must also
admit the branch — write `resource is UBOS::Branch || (<the condition on the
object>)`.** Put the role outside the `||`, so that the branch member opens nothing to
people without the role:

<!-- quote: examples/c-own-rows/sheets/access.yaml -->
```yaml
      source: >-
        permit(principal, action in [UBOS::Action::"absence.view", UBOS::Action::"absence.amend"], resource)
        when { (principal in UBOS::Role::"absence.employee" || principal in UBOS::Role::"absence.hr")
        && (resource is UBOS::Branch
        || (resource is UBOS::Model::AbsenceRecord && (principal in UBOS::Role::"absence.hr"
        || (resource has employee && resource.employee == context.principal)
        || (resource has manager && resource.manager == context.principal)))) };
```

The branch member permits the action "on the branch" to the role, which admits nothing
by itself: a call is always on an object, and the decision on the object still has to
permit. `if resource is UBOS::Model::AbsenceRecord then <condition> else true` works
too: it admits the branch — and every other resource that is not a record.

**What the refusal looks like.** A refused port call answers

- `IAM.NOT_FOUND`, message `not visible`, when the caller may not `read` the resource
  of the decision that refused. A read policy that lists classes does not permit `read`
  on the branch, so a missing branch member shows as `IAM.NOT_FOUND "not visible"` **for
  every caller, also the owner of the object** — the sign of this mistake;
- `IAM.DENIED` when the caller may read that resource.

On a Server the answer to such an `IAM.NOT_FOUND` is, word for word, the answer for an
identifier that names no object (404, `no object at ubos://…`). It names neither the
action nor the policy; `IAM.DENIED` (403) names the action.

**Why `authorize` says allow and `execute` refuses.** `authorize` takes **one** decision,
on the resource its input names; a port call takes two. Ask both, and the one that
answers `allow: false` is the cause:

<!-- quote: examples/c-own-rows/tests/access.yaml -->
```yaml
      # the two decisions of a port call, asked one by one: on the object and on the branch
      - {op: authorize, input: {branch: feature/t, principal: "did:example:chen", role: absence.employee, action: absence.view, resource: {object_id: {"$ref": "c/result/record"}}}, expect: {match: subset, result: {allow: true}}}
      - {op: authorize, input: {branch: feature/t, principal: "did:example:chen", role: absence.employee, action: absence.view}, expect: {match: subset, result: {allow: true}}}
```

An `authorize` without `resource` decides on the branch. `authorize` proves that a
policy permits or refuses one request; only `execute` proves that a port can be called.
Test every port permission that has a condition with an `execute` — as the person who
may, and as a person who may not.

### Rows: who sees which objects

"Employees see their own records, managers those of their department, a role sees all"
is four rules, not one, because an object is reached in four ways:

| Way | What decides | Write |
|---|---|---|
| reading the object, its history, the list of its class in the user interface, a query of a client | the `read` policy, row by row | the condition on `read` and `read_history` (kind 5 above) |
| a port **of the object** (a query that tells something, a command) | the permission of the port — not `read` | the same condition on the port's action, with `resource is UBOS::Branch \|\|` (above) |
| a list port of another object (a "desk") whose logic runs `search.query` | nothing: the logic reads under the logic policy | select for the caller in the logic (`where` with `ctx.principal`), and give the list of everything a permission only that role holds |
| an inbox card of an approval | the `approve` and the `read` policy of the step object | [chapter 05](05-approvals-and-workflows.md#inbox) |

A policy compares fields of the object with the principal and with constants. It
**cannot look anything up** — not "the department this person manages", not another
object. What a rule needs must be a field of the object: the owner, and the manager
copied onto it when it is made ([chapter 13](13-recipes.md), recipes 8 and 9, the
complete example `examples/c-own-rows`).

> **Changes with BPA 1.0.1** (erratum findings 1, 6 and 7; DEC-134, DEC-140, DEC-142):
> a missing object and one the caller may not see get one answer, word for word (today
> the details differ: `not visible`); the standard states that a principal may hold
> several roles (the kernel and the Server already allow it); `workflow.start` is
> decided per workflow in the standard as it already is in the kernel, and
> `run.workflow` from logic gets the same check.

## 7. Testing policies

A test of `kind: buk` cannot show that a policy is right — it runs without access
control ([P-18](12-pitfalls-and-limits.md#p-18)). Policies are tested by a test of `kind: scenario` on the installed
fixture ([chapter 08](08-tests.md) §3), in two ways:

- the operation `authorize` decides one request — a principal, a role, an action and a
  resource — and answers `{allow, policies}`;
- the operation `execute` calls a port as a principal with a role; the kernel enforces
  the policies as a Server would — the permission of the port on the object and on the
  branch, then everything its logic does.

**The installed fixture decides as a Server with `--access policy` does** (FR-DEV-054,
DEC-148). What that means for a test:

| A step | Is decided by |
|---|---|
| `execute`, `read`, `query`, `commit` as a principal | the policy set of the branch — as before |
| a request that needs a named permission (section 4), made by a principal: `start_workflow` (`workflow.start`, decided for the workflow), `commit` and `bulk` (`commit.raw`), `merge` (`branch.merge`), `revert`, `create_branch` (`branch.create`), `change_set` approve and merge, `deliver_event`, `complete_task`, the ledger requests | the policy set; without a policy that permits it the step fails with `IAM.DENIED` and the message of the Server, for example `start_workflow needs the workflow.start permission` |
| a step that nobody makes: no principal named for an operation that has no default one (`create_branch`, `pending_changes`, …), or `principal: null` in the input | nothing — it is data the test sets up as the platform |
| any step of a Buk that ships **no policy at all** | the administrators policy a Server writes for such a VAE: only the role `admin` is permitted. Call as `ctx: {principal: …, role: admin}` |
| `approve` (also a rejection), `reassign_pending_change` | as the routes of pending changes on a Server: the decider must read the change (its requester, or `read` on the objects its requirements name; else `IAM.NOT_FOUND`) and hold `approve` on them (else `IAM.DENIED`), then the approval rule of the kernel decides. The step names the decider's roles as a session has them: `approver: "did:example:ines", roles: [request.user]` — without them no role-based policy permits the step |
| `delegation` | the kernel only: the step's principal is the delegator, as on a Server, where a principal manages its own delegations |

`start_workflow` and `deliver_event` without a principal run as the default principal of
the fixture, who holds no role: name the person. A workflow that the **logic** of a port
starts (`run.workflow`) is authorized by `execute` on BPA 1.0, on a Server and here
alike ([chapter 06](06-logic.md)); the `workflow.start` policy is what a direct start
needs, and what BPA 1.0.1 asks of the logic too — test it with a `start_workflow` step:

```yaml
- op: start_workflow
  as: "did:example:rita"
  input: {branch: feature/access, ctx: {role: ref.visits.user}, instance_id: 5e5e0000-0000-4000-8000-0000000000e1, definition: 5e5e0000-0000-4000-8000-000000000042, variables: {…}}
```

<!-- quote: examples/a-visits/tests/access.yaml -->
```yaml
      # the port announce needs its permission on the desk
      - op: authorize
        input: {branch: main, principal: "did:example:rita", role: ref.visits.user, action: visits.announce, resource: {object_id: 5e5e0000-0000-4000-8000-000000000002}}
        expect: {match: subset, result: {allow: true}}
      # a principal without the role is permitted nothing
      - op: authorize
        input: {branch: main, principal: "did:example:eve", role: other.role, action: visits.announce, resource: {object_id: 5e5e0000-0000-4000-8000-000000000002}}
        expect: {match: subset, result: {allow: false}}
```

<!-- quote: examples/a-visits/tests/access.yaml -->
```yaml
      - {op: create_branch, input: {name: feature/access, from: main}}
      # a port call as a person with the role passes: the port by its permission, what
      # its logic does by the policy ref-visits-logic, the start of the workflow by
      # ref-visits-start. The caller is `ctx.principal`; `ctx.role` is the role
      - op: execute
        label: a
        input: {branch: feature/access, ctx: {principal: "did:example:rita", role: ref.visits.user}, target: 5e5e0000-0000-4000-8000-000000000002, port: announce, params: {visitor: Ada Lovelace, host: "did:example:hugo", day: "2027-03-03"}}
```

**Who the caller is.** A step names its principal in one of three forms, and each of
them makes the step run as that principal (FR-DEV-055): `as: <DID>` on the step,
`principal: <DID>` in the input (or on the step), or — for `execute` —
`ctx: {principal: <DID>}`. The role is named where the operation reads it:

| Operation | The principal | The role |
|---|---|---|
| `authorize`, `read`, `query`, `commit`, `change_set`, `start_workflow` | `as`, or `principal` of the input | `role` (or `roles`, a list) of the input; for `start_workflow` `ctx: {role: …}` |
| `execute` | `as`, `principal` of the input, or `ctx: {principal: …}` | `ctx: {role: …}` |
| `approve` | `as`, or `approver` | `roles`, a list |

A step that names two different principals — `as` and `ctx.principal`, say — is a
**test error** ("two principals are named"), and so is a principal on a step whose
operation would ignore it (`as:` on `pending_changes`): the test fails at that step with
`reason: test error` and says what to change. The same principal in two forms is fine.
Without any form, `execute`, `commit`, `read`, `query`, `merge`, `bulk`, `revert` and
`read_ledger` run as the default principal of the fixture, who holds no role.

In `authorize` the resource is `{object_id: …}`, `{class: …}` or absent (the branch).
Port calls are made on a feature branch because logic that is not verified yet does not
run on `main` (`LOGIC.UNVERIFIED_ASSET`); the policies of `main` govern the feature
branch.

**What to write.** For every role one permitted call. And **for every access rule the
negative test that would catch a leak**:

- "X may not do this": an `execute` as X that expects `IAM.DENIED` (X reads the object)
  or `IAM.NOT_FOUND` (X does not);
- "X does not see this object": a `read` as X that expects `IAM.NOT_FOUND`, **and an
  `execute` of every port of the object as X** — the port is the way a row rule is
  forgotten;
- "a list shows X only …": an `execute` of the list port as X whose expected result is
  the whole list (a list is compared item by item and by its length);
- nobody writes directly: one `authorize` with `allow: false` for `update` and `create`
  of each class.

`examples/c-own-rows/tests/access.yaml` has each of them. Check a negative test once by
breaking the rule on purpose — remove the condition from the policy and see the test
fail; a negative test that passes for the wrong reason (the wrong caller, above) proves
nothing.

Standard: STD-ISA-005 (authorization at every instruction), STD-LGS-020 (the origin of
an instruction). Design: `DSN-DVM-801…807` (policy engine, entity model, policy set).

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
| a test of `kind: scenario` with `fixture: installed` | the policies the Buk ships are enforced for every operation that names a principal |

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
is an action. Calling the port needs a policy that permits the action on the object.
This is the main tool: give ports that belong together one permission and permit it to a
role.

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
exist (`IAM.NOT_FOUND`), every other denied action with `IAM.DENIED`. A port call on an
object by a principal who is permitted nothing on it also answers `IAM.NOT_FOUND`.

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
the approval rule says who is the approver of one object.

<!-- quote: examples/a-visits/sheets/access.yaml -->
```yaml
        permit(principal in UBOS::Role::"ref.visits.user", action == UBOS::Action::"approve",
        resource is UBOS::Model::VisitDecision);
```

**5. Reads.** `read` and `read_history` on the classes people may look at — all objects
of a class, or the rows a condition selects.

### Things that surprise

- **A row rule on `read` does not reach what a port returns.** The logic of a query
  port reads under the logic policy, not under the caller's `read` permission. In the
  example, a person who may not read a visit still gets its state from the port
  `status`, because the role holds `visits.read`. To restrict what a port tells, put the
  condition on the port's action (`action == UBOS::Action::"visits.read" … when {
  resource has host && resource.host == context.principal }`), in a guard of the port,
  or in its logic.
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
  the policies as a Server would.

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
      # ref-visits-start
      - op: execute
        label: a
        input: {branch: feature/access, principal: "did:example:rita", ctx: {role: ref.visits.user}, target: 5e5e0000-0000-4000-8000-000000000002, port: announce, params: {visitor: Ada Lovelace, host: "did:example:hugo", day: "2027-03-03"}}
```

In `authorize` the role is the member `role` (or `roles`, a list) of the input and the
resource is `{object_id: …}`, `{class: …}` or absent (the branch). In `execute` the role
is `ctx: {role: …}`. Port calls are made on a feature branch because logic that is not
verified yet does not run on `main` (`LOGIC.UNVERIFIED_ASSET`); the policies of `main`
govern the feature branch.

Write at least: one permitted call per role, one refused call without the role, and one
`authorize` with `allow: false` for a direct write of each class.

Standard: STD-ISA-005 (authorization at every instruction), STD-LGS-020 (the origin of
an instruction). Design: `DSN-DVM-801…807` (policy engine, entity model, policy set).

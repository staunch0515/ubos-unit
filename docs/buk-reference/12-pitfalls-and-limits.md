# 12. Pitfalls and limits

What does not work the way one would expect on BPA 1.0, found while the `rooms` and
`leave` Buks, the developer kit and the recipes of [chapter 13](13-recipes.md) were built.
Each pitfall has a **symptom** (what you see), a **cause** (what the kernel or Forge
does) and **what to write instead**. Section 6 lists the current limits.

The sources are named in brackets: `RB-n` is `verify/reports/ph4-3b/README.md`, `RM-n`
`verify/reports/ph4-3a/README.md`, `W-n` `verify/reports/ph4-3d/README.md`, `X-n`
`verify/reports/ph4-4/README.md`, `kit-n` `verify/reports/devkit-0.1.0/README.md` (the
findings of the first kit; `verify/reports/devkit-0.2.0/README.md` is the kit that ships
this reference);
"recipe n" means the behaviour is shown by a test of that recipe. Where a later version of
the standard is to change a behaviour, the entry says so (DEC-139); nothing of BPA 1.0.1
or 1.1 is described as working. `trial-n` is gap n of `verify/reports/buk-trial-expense/`
(`TRIAL-LOG.md` §7): an AI built an expense Buk from developer kit 0.2.0 alone, and
P-31 to P-39 are what it could not find in this reference.

Most of these are not reported by `forge check`. A test per rule finds them.

**Fixed in Forge (DEC-148).** Since developer kit 0.3.0 `forge check` reports, as
errors with their place, the defects of the sources that used to pass it and fail at
run time (FR-DEV-014, FR-DEV-015; [chapter 11](11-errors.md) §11.2 has the findings):

- a `rule` of a validation, a guard, a key, a field rule or a `set` effect that does not
  parse or names an unknown field;
- an expression of logic that does not parse or names an unknown field or parameter —
  also inside the `args` of `do` and `call` and the `details` of `fail`;
- a `lifecycle` that names no lifecycle of the Buk, and `states` or a `transition` of a
  port that the lifecycle does not have;
- a misspelt member of a class (`validation:`), which is now an error;
- a capability the logic lists and `forge.toml` does not grant;
- a `type_error` without the step and the expression.

No pitfall of this chapter had one of these as its subject, so none is marked fixed;
the numbers P-1 to P-39 and L-1 to L-16 stand as they are. Two entries name a part
that `forge check` still does not report: `now()` and `today()` in a guard (P-1) and
`commit.transition` in a port that does not name the transition (P-7).

This chapter is the one place where each gap is stated in full. The other chapters name
a gap where it matters and link here (`#p-<n>` for a pitfall, `#l-<n>` for a limit).

**Which version changes what** (DEC-143). BPA 1.0.1 is an erratum: it holds the findings
1 and 3 to 7 of its draft (`verify/drafts/bpa-1.0.1/`) — one answer for a missing and an
invisible object, the label, description and default of a parameter as annotations, the
check of port parameters, the `run.port` exception stated, several roles of a principal,
`workflow.start` per workflow. BPA 1.1 holds the features: the notice to the package
when a pending change ends (`on_end`, FR-FLOW-047; finding 2 of the draft) and an
approval rule for one port. Neither is released; this reference describes BPA 1.0.

## 1. Logic and expressions

<a id="p-1"></a>
### P-1 A guard of a port has no clock [RB-1]

- **Symptom.** A port whose guard uses `now()` or `today()` always answers
  `FLOW.GUARD_FAILED`. `forge check` reports nothing.
- **Cause.** A guard is evaluated without a clock: `today()` fails and `now()` gives
  null, and a guard that fails or is null counts as not passed. The same holds for the
  `set` effect of a lifecycle state.
- **Instead.** Compare times in the logic of the port and refuse with `fail`:

  ```yaml
  - if: 'text(now()) < text(this.start)'
    then: [{fail: FLOW.GUARD_FAILED, message: "not_due: a booking expires at the start of its slot"}]
  ```

  A guard may read `this`, `params` and `ctx` (`ctx.principal`).

<a id="p-2"></a>
### P-2 A comparison with an absent value is null, and an `if` over null is not taken [RB-2]

- **Symptom.** A check lets through what it should refuse. Example: with the optional
  parameter `reason` absent, `params.reason == ""` is null, `not (null or false)` is null,
  and the `then` branch of an `if` over null is silently skipped.
- **Cause.** The expression language has three values: true, false and null. An absent
  optional parameter and an empty optional field are null.
- **Instead.** Test for null first, in every condition that reads something optional:

  ```yaml
  - if: 'params.reason is null or params.reason == ""'
  - if: 'room.fields.manager is not null and ctx.principal == room.fields.manager'
  - {let: asks, value: 'params.requires_approval is not null and params.requires_approval == true'}
  ```

  Write a test that calls the port without each optional parameter.

<a id="p-3"></a>
### P-3 Port parameters reach the logic as they were sent [RM-3, RB-3; recipes 2 and 4]

- **Symptom.** A call without a parameter declared `required: true` runs; a parameter
  declared `type: instant` arrives as the text `"tomorrow"`; `constraints` of a parameter
  are not applied. The logic fails later with an unrelated error, or stores a null.
  `params.end - params.start` with an absent instant is null, not an error.
- **Cause.** On BPA 1.0 the kernel does not check the parameters of a port call against
  their declaration. The declaration describes the form a user interface draws. (The
  kernel rejecting them is a clause finding for BPA 1.0.1, DEC-139 item 4.) What the
  kernel does check is every object the logic writes: a wrong value in a field is
  refused there (`MODEL.CONSTRAINT_VIOLATED`, `MODEL.INVALID_VALUE`,
  `RULE.VALIDATION_FAILED`).
- **Instead.** Check in the port function what the logic computes with, before anything
  else. For two instants:

  ```yaml
  - try:
      - {let: span, value: 'params.end - params.start'}
      - if: 'span is null'
        then: [{fail: MODEL.CONSTRAINT_VIOLATED, message: "invalid_slot"}]
    catch:
      - {fail: MODEL.CONSTRAINT_VIOLATED, message: "invalid_slot: the start and the end are instants in the canonical form", details: {fields: '["start", "end"]'}}
  ```

  Convert what is written to a field (`decimal(params.amount)`,
  `date(text(params.spent_on))`) and let the constraints and validations of the class
  refuse the rest. The check stands in the port function: the arguments of a `call` are
  untyped.

<a id="p-4"></a>
### P-4 There is no minute, hour or day of an instant [RM-3]

- **Symptom.** "A multiple of 15 minutes" or "start and end on the same day" cannot be
  written on an `instant` value: there is no function for its parts and no division of a
  duration.
- **Cause.** The expression language compares and subtracts instants and has `now()`,
  `text()` and `to_zone()`, no more. Dates have `year()`, `month()`, `day()`,
  `weekday()`, `add_days()`, `start_of_month()` and others.
- **Instead.** Use the canonical text of an instant, which has a fixed width of 27
  characters (`2027-03-01T10:00:00.000000Z`), after the check of P-3:

  ```yaml
  - {let: s, value: 'text(params.start)'}
  - if: 'not (substr(s, 14, 2) in ["00", "15", "30", "45"] and substr(s, 16) == ":00.000000Z")'
  ```

  The day is `date(substr(s, 0, 10))`. An instant without microseconds
  (`2027-03-01T10:00:00Z`) or with an offset is not in the canonical form; refuse it.

<a id="p-5"></a>
### P-5 A decimal has one canonical text [recipes 3, 4 and 5]

- **Symptom.** A test expects `amount: "500.00"` and fails: the stored value is `"500"`.
  `"0.10" + "0.20"` is `"0.3"`.
- **Cause.** Decimals are exact and are stored and returned as text without trailing
  zeros — unless the field declares `scale: n`, which stores exactly `n` decimals
  (`"0.2500"`, [chapter 02](02-model.md)). The recipes declare no scale. An expectation
  compares texts.
- **Instead.** Write expectations in the form the field stores (`"500"`, `"125.5"`,
  `"0.3"` without a scale).
  Compare amounts in logic as decimals (`decimal(params.amount) > this.limit`), never as
  texts. Formatting with two places is a matter of the user interface.

  What a `call` returns, and what it is given, is untyped as well: a decimal built in one
  function arrives in the caller as its text, and `sum` or `+` over it answers
  `LOGIC.TYPE_ERROR`. Convert again where the value is used (`decimal(x.amount)`).

<a id="p-6"></a>
### P-6 An object is read before it is updated [recipe 3]

- **Symptom.** `commit.update` answers `MODEL.DECLARATION_INCOMPLETE`, "the base is
  required when the object was not read".
- **Cause.** An update names the version it changes. The logic gets it from the
  `read.get` of the same run; an object created in the run needs none.
- **Instead.** Read first, also when the result is not used:

  ```yaml
  - {do: read.get, args: {target: 'this.decision'}, as: d}
  - {do: commit.update, args: {target: 'this.decision', set: {outcome: '"ended"'}}}
  ```

  The examples start every port function with `read.get` of `self_id` for this reason.
  In a test, a direct `update` names its base itself (`base: {"$step": "v/version_hash"}`
  after a labelled `read` step).

<a id="p-7"></a>
### P-7 A state changes only through a port of the object that names the transition [recipes 3 and 7]

- **Symptom.** `commit.transition` answers `FLOW.TRANSITION_NOT_ALLOWED` with the detail
  "the port does not name the transition". When the port is called by a workflow step,
  nobody sees the error: the object just stays in its state.
- **Cause.** A transition is made by the logic of a port of that object whose declaration
  names it (`transition: approve`). The logic of another object's port cannot make it,
  and neither can a port that names no transition. `forge check` does not report it.
- **Instead.** Declare the transition on the port — also when the logic makes it only in
  some cases (the port `advance` of recipe 3). To change the state of another object,
  give that object a port of its own and call it with `run.port` (the port `remove` of an
  order line in recipe 7). Test the last step of every chain with a `read` of the state.

<a id="p-8"></a>
### P-8 The members of a result arrive in alphabetical order [W-4]

- **Symptom.** A table of a query result shows its columns in alphabetical order, not in
  the order the logic wrote them.
- **Cause.** Results are canonical JSON: the members of a map are ordered by name.
- **Instead.** Declare the shape on the port: `ui: {result: {fields: [{name, label,
  type, widget}]}}` gives the columns, their order and their labels.

<a id="p-9"></a>
### P-9 A query returns at most 1000 objects [RB-11]

- **Symptom.** A list or a summary is cut without an error.
- **Cause.** `search.query` returns one page: `limit` is 1 to 1000, and 100 when it is
  left out.
- **Instead.** State `limit: 1000`, narrow the query with `where` (a range of days, one
  owner) so that a page is enough, and say in the description of the port what it covers.
  The recipes do not page.

<a id="p-37"></a>
### P-37 `sum`, `min` and `max` of an empty list are null, not 0 [trial-7; recipe 5]

- **Symptom.** A total of a month, a department or a state without rows is `null`; a
  test expects `"0"`, a table shows an empty cell, and `total + 1` is null.
- **Cause.** The aggregates skip null items and give null when nothing is left — also
  for a list that was empty from the start. `count` gives 0.
- **Instead.** Say what an empty total is:

  ```yaml
  - {let: total, value: 'sum(items, x -> decimal(x.amount))'}
  - {return: '{"total": total is null ? decimal("0") : total}'}
  ```

  Test every total with a case that has no rows (`spend-summary` of recipe 5, S4).

## 2. Approvals and workflows

<a id="p-10"></a>
### P-10 An approval rule selects objects, not one port [RM-2]

- **Symptom.** With `Booking { approvals: 1; }` every command port of a booking needs
  the approval — cancelling too.
- **Cause.** On BPA 1.0 a rule of a governance sheet is a property of objects. Its
  selector can name a class, a condition on fields (`Class[this.level == 2]`) and a
  state, not a port. (A rule for one port is a finding for BPA 1.1, DEC-139 item 3.)
- **Instead.** The step object: a class of its own (`RequestDecision`, `ClaimStep`) with
  one command port `grant`, the rule on that class, one object per decision. `grant`
  writes the outcome and calls a port of the business object (recipes 1 and 3).

<a id="p-11"></a>
### P-11 Only a workflow step asks for an approval from inside the Buk [RM-4]

- **Symptom.** The logic calls the governed port with `run.port`, and the change is
  applied at once, without an approval.
- **Cause.** `run.port` cannot defer, and a governed port called by `run.port` on an
  object created in the same run skips its rule (a clause finding for BPA 1.0.1, DEC-139
  item 5).
- **Instead.** Start a workflow with `run.workflow`; its `action` step with `defer: true`
  calls `grant`, and the kernel stores a pending change. The step runs as the principal
  who started the instance — the requester.

<a id="p-12"></a>
### P-12 The changes of a pending change are computed when the approval is asked for [RM-9]

- **Symptom.** `grant` writes `decided_by: ctx.principal` and `decided_at: now()`; after
  the approval the object names the requester and the time of the request.
- **Cause.** The logic of a deferring call runs when it is asked for. The kernel stores
  its changes and applies them unchanged when the approvers have approved.
- **Instead.** Do not write who approved and when: both are in the approval evidence of
  the commit and in the history of the object. What has to happen at the time of the
  approval — the next level, a deduction — is done by a workflow that `grant` starts with
  `run.workflow`: it starts when the changes are applied (the workflow `claims.decided`
  of recipe 3). (The notice that hands the decider and the time to the package is
  FR-FLOW-047, BPA 1.1.)

<a id="p-13"></a>
### P-13 A rejection or withdrawal of the pending change itself does not reach the object [RM-10]

- **Symptom.** An approver rejects the pending change through the kernel; the business
  object stays in its waiting state.
- **Cause.** The kernel records the rejection on the pending change. On BPA 1.0 the
  package is not told (FR-FLOW-047, `on_end`, BPA 1.1).
- **Instead.** Give the business object its own `reject` (and, where needed, `cancel`)
  port and name it in the annotation of the governed port, so that the inbox of the
  generated user interface offers that port in place of the kernel's rejection:

  ```yaml
  ui: {hidden: true, approval: {object: request, reject: reject}}
  ```

  `object` is the field of the step object that holds the business object; `withdraw:
  <port>` names the port offered to the requester. The logic of `reject` ends the open
  step object (P-14).

<a id="p-14"></a>
### P-14 Ending the step object is what invalidates an open approval [RM-11, RB-12]

- **Symptom.** A request is rejected or changed, and its old pending change can still be
  approved — or approving it answers `FLOW.TRANSITION_NOT_ALLOWED`.
- **Cause.** A pending change is invalid as soon as an object it changes has changed
  since it was asked for. Approving an invalid one answers
  `FLOW.TRANSITION_NOT_ALLOWED`; the reason on the pending change is `TXN.HEAD_MOVED`.
- **Instead.** Whenever the decision is no longer wanted — a rejection, a cancellation,
  a move — update the step object (`outcome: "ended"`). That invalidates its pending
  change. Guard `grant` with `this.outcome == "open"`, and create a new step object for
  a decision that is asked for again. Test that the old pending change is refused.

<a id="p-15"></a>
### P-15 The requester never approves, and the rule names who does

- **Symptom.** An approval answers `IAM.DENIED`.
- **Cause.** The kernel admits the principals the requirement names — the value of
  `approvers` (an expression over the object, such as `"this.approver"`) or the holders
  of `roles` — and never the principal who asked. A submission whose `approvers`
  expression names nobody is refused (`RULE.DECISION_REQUIRES`).
- **Instead.** This is the wanted behaviour; do not rebuild it in logic. Make sure the
  person asking is the requester (the workflow does that), and refuse a submission that
  could name nobody or the requester in the logic, with a business name (`no_approver`,
  `own_manager`).

<a id="p-35"></a>
### P-35 The inbox lists an approval by the `approve` policy when the rule names a role [trial-4; recipe 3]

- **Symptom.** In the web client, a person sees "Waiting for your approval" for a
  pending change that this person cannot approve — a manager sees the approval that
  belongs to finance; pressing Approve answers `IAM.DENIED`.
- **Cause.** The inbox lists a pending change for a person when a requirement **names
  that person** (`approvers: "this.approver"`), or when a requirement names **no
  person** (`roles: […]`) and the policies permit the person `approve` on the object of
  the requirement. The roles of the requirement are not compared
  (`waits` in `crates/ubos-node/src/ui.rs`). The kernel compares them when the decision
  is made, so nothing wrong can be approved — the list is too long, not the permission
  too wide.
- **Instead.** Write the `approve` policy as narrow as the rule: the role of a role
  rule only for the objects that rule selects, a person only where the object names
  that person ([chapter 05](05-approvals-and-workflows.md#inbox)):

  ```
  permit(principal, action == UBOS::Action::"approve", resource is UBOS::Model::ClaimStep)
  when { (principal in UBOS::Role::"claims.finance" && resource has level && resource.level == 2)
  || (resource has approver && resource.approver == context.principal && …) };
  ```

  Test it with `authorize` for `approve` on the step object of every level — `allow:
  false` for everybody who must not see the card (`claims-access` of recipe 3, T7).
  `forge test` does not run the inbox; this is the one check it has.

<a id="p-36"></a>
### P-36 An inbox card shows the step object, not the business object [trial-5; recipe 3]

- **Symptom.** The approver sees level, requester and outcome in the inbox — not the
  amount, not what is asked for — and has to open the business object to decide.
- **Cause.** A card shows the object the governed port belongs to (the step or decision
  object), with the fields of that object. `ui.approval.object` only tells the
  inbox on which object the reject and withdraw ports are; the link to the business
  object on the card is the field of the step that holds its identifier.
- **Instead.** Copy what the approver decides on onto the step object when it is made:
  the amount, a one-line summary. They are fields like any other; declare them in the
  order the card should show them (`ClaimStep.amount` and `summary` of recipe 3).

## 3. Access

<a id="p-16"></a>
### P-16 A failed guard of a port has no business name [RB-6]

- **Symptom.** The refusal is `FLOW.GUARD_FAILED` with the text of the guard in its
  details; a user reads an expression.
- **Cause.** Guards of a port have no name and no message on BPA 1.0.
- **Instead.** Where the user has to understand the reason, check in the logic and
  refuse with `fail` and a message that starts with the business name
  (`"not_allowed: a booking is cancelled by its requester …"`). Keep guards for the
  simple cases (`ctx.principal == this.requester`).

<a id="p-18"></a>
### P-18 A shipped scenario runs without access control [recipes 1, 3 and 4]

- **Symptom.** A test of `kind: buk` expects `IAM.DENIED` for a person without the role,
  and the call succeeds.
- **Cause.** The steps of a scenario of the Buk run without access control: a scenario
  declares no directory of principals, so the policies are not asked. The `role` of a
  step is what an approval rule on `roles` sees. Guards, approval rules, lifecycles and
  validations are in force.
- **Instead.** Test who may call what in a test of `kind: scenario` with `fixture:
  installed` ([chapter 08](08-tests.md) §3); it is not shipped. Two operations ask the
  policies, as a Server would:

  - `authorize` decides one request — `{principal, role, action, resource}` — and
    answers `{allow, policies}`: use it for "this role may (not) do this", and for a
    direct write of each class (`allow: false`);
  - `execute` calls a port as a principal with a role (`ctx: {principal: …, role: …}`,
    or `as:` with `ctx: {role: …}`), on a **feature branch** made with `create_branch` — logic that is not verified does
    not run on `main` (`LOGIC.UNVERIFIED_ASSET`), and the policies of `main` govern the
    feature branch.

  `tests/access.yaml` of `examples/a-visits` and of every recipe shows the form;
  [chapter 04](04-access.md) §7 explains it. Write at least one permitted call per role,
  one refused call without the role, and expect `IAM.NOT_FOUND` where the caller may
  not read the object (P-19).

<a id="p-19"></a>
### P-19 A refused port answers `IAM.NOT_FOUND` when the caller may not read the object, else `IAM.DENIED` [recipes 1, 3 and 8]

- **Symptom.** A call of a port by a person without any role of the Buk answers
  `IAM.NOT_FOUND` — message `not visible` in a test, the wording of an unknown object on
  a Server — and not `IAM.DENIED`.
- **Cause.** When the permission of a port is refused, the kernel asks whether the
  caller may `read` what the decision was about: if so the answer is `IAM.DENIED` (its
  details name the action), if not `IAM.NOT_FOUND`, so that a refusal does not tell that
  the object exists.
- **Instead.** Expect `IAM.NOT_FOUND` for people who do not read the object and
  `IAM.DENIED` for people who do. **It does not work the other way round**: a port does
  not need the right to read its object. Whoever holds the permission of the port is
  admitted, readable or not — a row rule on `read` closes no port (P-31).

<a id="p-20"></a>
### P-20 Once a Buk ships policies, `admin` sees nothing [kit-3]

- **Symptom.** After the installation on a development Server the navigation of `admin`
  is empty — also for Buks installed before.
- **Cause.** Without any policy a Server grants everything. With the first `Policy`
  object it grants what the policies grant and nothing else, and `admin` holds no role
  of the Buk.
- **Instead.** Create a person with a role of the Buk and sign in as that person
  ([chapter 00](00-overview.md) §3.9). Use a fresh development Server per Buk.

<a id="p-21"></a>
### P-21 What the logic reads and writes must be permitted too

- **Symptom.** Where policies are asked — on a Server, and in a test of `kind: scenario`
  on the installed fixture — a port answers `IAM.DENIED` or `IAM.NOT_FOUND` although the
  caller holds its permission; the shipped scenarios pass (P-18).
- **Cause.** The reads, writes and nested calls of the logic are decided by the policy
  set as well.
- **Instead.** Ship one policy that permits what the logic of the Buk does, by its
  origin, and permit nobody to write the objects directly:

  ```
  permit(principal, action, resource)
  when { context has origin_port && context has origin_asset && context.origin_asset == "request.logic" };
  ```

  A role needs `workflow.start` where it starts a workflow itself (`start_workflow`). A
  start by `run.workflow` from logic is authorized by `execute` on BPA 1.0, which the
  policy above grants ([chapter 06](06-logic.md)); ship the `workflow.start` policy for
  the roles that submit all the same, because BPA 1.0.1 is to decide that start per
  workflow as well (DEC-142). A policy a Buk ships permits the start of the workflows of
  that Buk only [X-1].

<a id="p-22"></a>
### P-22 Ports only the logic calls need a permission no role holds [RB-8]

- **Symptom.** A person calls an internal port (`confirm`, `approve`) directly.
- **Cause.** Every port is callable by whoever holds its permission.
- **Instead.** Give such a port a permission no policy grants (`request.internal`); the
  policy of P-21 permits the nested call. Add `ui: {hidden: true}`. Because a shipped
  scenario and a Server without policies do not ask the policies, close the port by its
  own check as well (`not_granted` in recipe 1).

<a id="p-23"></a>
### P-23 `ctx.role` is one role

- **Symptom.** A guard or a condition on `ctx.role` refuses a person who holds the role.
- **Cause.** A principal may hold several roles on a Server. `ctx.role` is the role of
  the execution context — the first one. Policies and approval rules on `roles` see all
  of them.
- **Instead.** Decide by role in a `Policy` (the `permission` of a port) or in an
  approval rule (`roles: ["claims.finance"]`). Where two roles do different things to
  one object, declare two ports with two permissions (`reject` and `reject_as_finance`
  of recipe 3). Compare persons, not roles, in guards.

<a id="p-31"></a>
### P-31 A row rule on `read` closes no port, and a condition on a port permission must also admit the branch [trial-1; recipe 8]

- **Symptom.** (a) A person who may not read an object (`read` answers `IAM.NOT_FOUND`)
  still gets its data from a query port of the object, or changes it through a command
  port. (b) After the row condition was put on the port's action, **every** call of the
  port answers `IAM.NOT_FOUND "not visible"` — also for the owner — while `authorize`
  for the same person, action and object answers `allow: true`.
- **Cause.** (a) The logic of a port reads under the logic policy (P-21); the caller
  needs the permission of the port and nothing else. (b) The kernel decides the
  permission of a port twice, on the object and on the branch of the call, and both
  must permit. A policy with a condition on the resource — a class, a field — permits
  nothing on the branch. (`resource in UBOS::Class::"Desk"` on a port action is enough to
  close the port to everybody.)
- **Instead.** Repeat the row condition on the action of every port of the object, and
  admit the branch beside it, with the role outside:

  ```
  permit(principal, action in [UBOS::Action::"absence.view", UBOS::Action::"absence.amend"], resource)
  when { (principal in UBOS::Role::"absence.employee" || principal in UBOS::Role::"absence.hr")
  && (resource is UBOS::Branch
  || (resource is UBOS::Model::AbsenceRecord && (principal in UBOS::Role::"absence.hr"
  || (resource has employee && resource.employee == context.principal)
  || (resource has manager && resource.manager == context.principal)))) };
  ```

  A list port of another object (`my_records` of a desk) selects for the caller in its
  logic. Write the negative test for each: the port and the list called by a person who
  may not see the row. [Chapter 04](04-access.md#port-twice) §6 explains the two
  decisions; `examples/c-own-rows` is the complete Buk.

<a id="p-32"></a>
### P-32 `authorize` takes one decision; the caller of `execute` is `ctx.principal` [trial-1]

- **Fixed in Forge (DEC-148), the caller.** `as:` on the step, `principal` in the input
  and `ctx: {principal: …}` all make an `execute` step run as that principal, and two
  forms that differ are a test error (FR-DEV-055; [chapter 04](04-access.md) §7). What
  follows about `authorize` stays true; the caller part describes developer kit 0.2.0.
- **Symptom.** A test with `authorize` is green and the port cannot be called; or an
  `execute` step "as" a person behaves as if somebody else had called.
- **Cause.** `authorize` decides one request on the resource it names; a port call is
  decided on the object and on the branch (P-31). In `execute`, the caller is
  `ctx: {principal: …}`; a `principal` beside `ctx`, or `as:` on the step, leaves the
  default principal of the fixture as the caller, with the role of `ctx`.
- **Instead.** Write `ctx: {principal: …, role: …}` in every `execute` step. Prove a
  port permission with `execute`, not with `authorize` alone. To find which of the two
  decisions refuses, ask `authorize` twice — with `resource: {object_id: …}` and
  without `resource` (the branch); the one that answers `allow: false` is the cause.

<a id="p-33"></a>
### P-33 `access: open` does not mean that policies are off [trial-8]

- **Fixed in Forge (DEC-148), for `forge test`.** The installed fixture of a `scenario`
  test now decides as a Server with `--access policy`: the named permissions are asked
  for every step a principal makes, and a Buk without policies permits nothing but to
  the role `admin` (FR-DEV-054; [chapter 04](04-access.md) §7). A removed
  `workflow.start` policy fails a `start_workflow` step; a start by `run.workflow` from
  logic is authorized by `execute` on BPA 1.0, on every Server and in the fixture alike
  ([chapter 06](06-logic.md)). The development Server is unchanged: what follows still
  describes `"access":"open"` there, and the column of `forge test` describes developer
  kit 0.2.0.
- **Symptom.** `/readyz` of the development Server answers `"access":"open"` — and the
  policies of the installed Buk are in force all the same. Or: the Buk works on the
  development Server and in `forge test`, and on a Server of the `server` or
  `production` preset a step that needs a named permission is refused — for instance a
  `start_workflow` request without a `workflow.start` policy. (A start by `run.workflow`
  from logic is not refused on BPA 1.0: it is authorized by `execute`.)
- **Cause.** `access` says where the grants come from when nothing restricts:

  | | `open` (preset `dev`; the installed fixture of `forge test` up to developer kit 0.2.0) | `policy` (presets `server`, `production`; `--access policy`) |
  |---|---|---|
  | a branch without any enabled policy | everything is permitted | nothing is permitted |
  | ports, reads, writes, once a policy exists | decided by the policy set | decided by the policy set |
  | the named permissions of kernel operations (`workflow.start`, `commit.raw`, `branch.create`, … — [chapter 04](04-access.md) §4) | **not asked** | decided by the policy set |

  So with `open` a missing `workflow.start` policy is not noticed by the development
  Server (nor, up to developer kit 0.2.0, by `forge test`).
- **Instead.** Before a Buk is called done, run it once on
  `ubos-server --memory --preset dev --access policy` (`/readyz` then answers
  `"access":"policy"`) and walk the main path; ship the `workflow.start` policy for the
  roles whose ports start a workflow, whether by `start_workflow` or by `run.workflow`
  from logic, so the Buk keeps working under BPA 1.0.1 (P-21).

<a id="p-34"></a>
### P-34 A policy cannot look anything up: a new manager does not see the old records [trial-6; recipe 9]

- **Symptom.** "The manager sees the records of the department" is written as
  `resource.manager == context.principal`; after the department got another manager,
  the new one sees only the records made since, and the former one still sees the old
  ones.
- **Cause.** A policy sees the principal, the roles, the context and the fields of the
  one object it decides on. It reads no other object: there is no "the manager of the
  department of this record", no membership of a group, no join.
- **Instead.** Decide what the organisation wants and build it as data:
  - **hand the records over** — a port of the administrator writes the manager of today
    onto the records of the department (`Department.hand_over` of recipe 9; at most
    1000 records per call, P-9);
  - **keep them where they are** — the manager at the time is the one who decided; say
    so in the description of the field;
  - **a role that sees all** (HR, finance) for whoever must not depend on the directory;
  - a list on the object (`readers`, a list of texts: `resource.readers.contains(
    context.principal)`) when several people read one record.

## 4. Tests

<a id="p-17"></a>
### P-17 `forge test` leaves out a test file that does not parse [RB-4]

- **Symptom.** `forge test` ends with "n of n tests passed" and exit status 0, but a
  test file was not run.
- **Cause.** A file with a YAML error is skipped by `forge test`; only `forge check`
  reports it.
- **Instead.** Run `forge check` before `forge test`, every time, and compare the number
  of tests with the number you wrote.

<a id="p-24"></a>
### P-24 A scenario cannot name the pending change a workflow stored [RM-12]

- **Symptom.** A test of `kind: buk` has no way to approve the approval the workflow of
  the Buk asked for.
- **Cause.** A step refers to results of earlier steps (`{"$step": "label/…"}`); the
  pending change of a workflow is the result of none.
- **Instead.** The scenario asks again itself — a deferring call of `grant` as the
  requester — and decides the pending change of its own call:

  ```yaml
  - {do: call, as: "did:example:chen", label: g, defer: true, target: {"$step": "s/result/decision"}, port: grant}
  - {do: approve, as: "did:example:ines", pending_change: {"$step": "g/pending/pending_change_id"}, expect: {state: applied}}
  ```

  A test of `kind: scenario` lists the pending changes (`op: pending_changes`) and
  approves the one of the workflow. The list is **in the order of creation, the oldest
  first** — `items/0` is the pending change that was asked for first — and holds 100
  items unless `limit` (at most 1000) says otherwise; `{state: pending}` leaves out
  those already decided.

<a id="p-25"></a>
### P-25 A scenario that defers, decides or advances states a `clock`

- **Symptom.** `forge check` or the kernel refuses the scenario: "a scenario that defers
  or decides a pending change states a clock", "an advance step names a later instant".
- **Cause.** With a `clock` a scenario runs in an isolated sandbox at that instant;
  without one, on a sandbox branch of the target. A pending change would outlive that
  branch. `advance` moves the clock forward only.
- **Instead.** Give every such test `clock: "2027-03-01T08:00:00.000000Z"` (an instant in
  the canonical form). `now()` in the logic is then that instant, and results are
  reproducible.

<a id="p-26"></a>
### P-26 How `expect` compares

- **Symptom.** A test passes although a list has a wrong row, or fails on an extra row.
- **Cause.** In a test of `kind: buk`, a map in `expect` is compared as a subset — the
  members named must be equal, others are ignored — and a list in full: the same number
  of items, each compared as a subset. A `call` is compared with the result of the port,
  a `read` with the body of the object, a decision with the pending change.
- **Instead.** Name in each row the members the rule is about, and list every row.

## 5. Model, upgrades and the user interface

<a id="p-27"></a>
### P-27 A `default`, a changed `label` or `description` of an existing parameter is a breaking change [RM-8]

- **Symptom.** `forge verify --previous` reports `port_changed`
  (`MODEL.MIGRATION_REQUIRED`) for a new version that only added a default.
- **Cause.** On BPA 1.0 every member of a parameter belongs to the declaration of the
  port. (Making them annotations is a finding for BPA 1.0.1, DEC-139 item 1.)
- **Instead.** Declare defaults in the annotation of the port: `ui: {defaults:
  {<parameter>: <value>}}`; `today` is the date of the Server's clock. Choose labels with
  care in the first version.

<a id="p-28"></a>
### P-28 Creation goes through a port of an object the Buk ships [RB-10]

- **Symptom.** People create objects with the **New** form of a class, and a rule that
  needs other objects (a duplicate check with a message, a limit read from a policy
  object) does not run.
- **Cause.** A class validation sees its own object only. A direct write runs the
  validations, keys and field rules, not the logic of any port.
- **Instead.** Ship one object (`seed/`) with command ports that create the others
  (`RequestDesk.submit`, `RoomsPolicy.add_room`), and permit direct writes to nobody
  (P-21). The requester is then the caller (`ctx.principal`) by construction: no port
  takes a requester as a parameter.

<a id="p-29"></a>
### P-29 Hints of the user interface are for port parameters, not for fields [W-2]

- **Symptom.** A field that holds a principal is shown by name but edited as text; a date
  field of an object form has no `today`.
- **Cause.** `ui` is a member of a port. A field of a class has no annotation on BPA 1.0.
- **Instead.** Let people enter such values through ports: `ui: {widgets: {<parameter>:
  principal}}`, `ui: {defaults: {<parameter>: today}}`.

<a id="p-30"></a>
### P-30 A reference is for people, an identifier for queries

- **Symptom.** Logic needs the lines of an order or the bookings of a room.
- **Cause.** A field of `type: reference` holds the URI of the object, which a generated
  user interface shows as a link.
- **Instead.** The examples keep the link twice: `order` as a reference and `order_id` as
  text, and the logic queries the identifier (`this.order_id == "…"`), as `rooms` does
  with `room_id` (recipe 7).

<a id="p-38"></a>
### P-38 The web client shows a refusal of the Server for a moment only [trial-2]

- **Symptom.** A port form is sent, the Server refuses (a `fail` of the logic, 422 with
  the message and `fields`), and the form is shown again **without any message** — the
  message was under its field for about 0.2 seconds. A date field that held its default
  (`today`) then says "… is required". For the user nothing happened.
- **Cause.** A defect of the web client of developer kit 0.2.0, not of the Buk. The
  form checks its values with the Server 0.3 seconds after the last key stroke; when the
  form is sent within that time — Enter in the last field, a quick click, an automated
  test — the answer of that check arrives after the refusal and replaces it. The check
  also sends only the values that were typed, without the defaults the form shows
  (`clients/web/src/screens/FieldsForm.tsx`).
- **Instead.** Nothing in the Buk changes it. Know it when you walk the Buk in a
  browser: wait a second after the last key stroke before you send a form you expect to
  be refused, and check the refusal itself with a test (`error:` and the message in the
  REST answer, [chapter 10](10-external-interfaces.md)). In a recorded walk, take the
  picture when the message is there. [Chapter 14](14-generated-ui.md) §8 lists how each
  kind of refusal is shown.

<a id="p-39"></a>
### P-39 `forge new` leaves a sample class, seed and test [trial-8]

- **Symptom.** The Buk ships a class `<Name>Item`, one seed object and a test nobody
  asked for; or `forge test` fails after the first edit of the model, in a test that is
  not yours.
- **Cause.** `forge new` writes a project that passes: `model/<name>.yaml` with a
  sample class without a port, `seed/sample.yaml`, `tests/<name>.yaml`, and a manifest
  with `version = "0.1.0"`, `capabilities = []` and `licence = "Apache-2.0"` (L-13).
- **Instead.** Replace them before the first rule ([chapter 00](00-overview.md) §3.1
  has the list).

## 6. Current limits

| # | Limit | Source |
|---|---|---|
| <a id="l-1"></a>L-1 | **Times are shown in UTC**, in the 12-hour form; `today` is the UTC date of the Server's clock. An organisation or a person has no time zone or locale in the generated user interface. Store instants in UTC and say "UTC" in labels | W-6 |
| <a id="l-2"></a>L-2 | **1000 rows per query** (P-9). A result table shows all rows of the result on one page and is neither sorted nor filtered by the Server; the list of a class sorts and filters the rows it has loaded | RB-11, W-1, W-9 |
| <a id="l-3"></a>L-3 | **No `forge install`.** Installing needs about twelve HTTP calls; the kit has the helper `ubos-dev-install` for a `dev`-preset Server only | kit-2 |
| <a id="l-4"></a>L-4 | **The Windows kit holds `forge.exe`, the example and the reference only**: check, test, pack, sign and verify work there; the Server needs the Linux kit (WSL works) or the macOS kit | `QUICKSTART.md` |
| <a id="l-5"></a>L-5 | **The development Server keeps everything in memory**, accepts a fixed password and forgets everything when it stops | `QUICKSTART.md` |
| <a id="l-6"></a>L-6 | **The picker of people** offers everybody who may read the object of the port, at most 200, filtered by typing; a port cannot narrow it to a role or department, and the Server does not check that the value sent was one of the list — the logic decides what it accepts | W-5 |
| <a id="l-7"></a>L-7 | **One approval annotation per port**: `ui.approval` names one `reject` and one `withdraw` port. Where two roles reject through different ports, the inbox offers one of them and the other is an action of the object (recipe 3) | recipe 3 |
| <a id="l-8"></a>L-8 | **A failure inside a workflow step is not returned to the person whose action started the workflow.** Test the port a step calls directly as well (P-7) | recipe 3 |
| <a id="l-9"></a>L-9 | **A revert after use.** A merged installation is reverted by its change set; once objects it shipped have been changed, the revert is refused with `VER.MERGE_CONFLICT` | X-3 |
| <a id="l-10"></a>L-10 | **A class cannot be removed by an upgrade** | DEC-139 item 8 |
| <a id="l-11"></a>L-11 | **Not on BPA 1.0:** an approval rule for one port (BPA 1.1); the notice of the end of a pending change to the package (`on_end`, BPA 1.1); the check of port parameters by the kernel, defaults as annotations (BPA 1.0.1) | DEC-139 |
| <a id="l-12"></a>L-12 | **Policies need stack.** In a static (musl) build of `forge`, tests with policies failed with `MODEL.INVALID_VALUE … recursion limit reached`, because the policy engine refuses to evaluate when it sees too little stack left. `forge` therefore runs every command on a thread with a 64 MiB stack. Whether every path of the static `ubos-server` is free of this was not looked into | kit-1 |
| <a id="l-14"></a>L-14 | **The refusal of a port names little.** `IAM.NOT_FOUND` names neither the action nor the policy; a refused decision on the branch looks like a missing object (P-31, P-32). On a Server the denials are in the security log, which a Buk author does not see in `forge test` | trial-1 |
| <a id="l-15"></a>L-15 | **`forge test` cannot see the user interface**: not the inbox and its cards (P-35, P-36), not a disabled action, not how a refusal is shown (P-38). Walk the main path in a browser before a Buk is called done ([chapter 14](14-generated-ui.md) §10) | trial-2…5 |
| <a id="l-16"></a>L-16 | **A row rule has no single place.** `read`, each port of the object and each list port carry it separately (P-31); nothing reports a port that was forgotten | trial-1 |
| <a id="l-13"></a>L-13 | **`forge new` scaffolds one class without a port** and writes `licence = "Apache-2.0"` into the manifest; set the licence of your own Buk | kit-4 |

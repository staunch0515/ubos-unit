# BPA 1.0.0-rc13 — Release notes

Release candidate 13 of BPA 1.0 (PH-3 step 7, part 7a; DEC-126 item 1): BPA 1.0-rc12 with every
clause need that the steps 3 to 6 of PH-3 targeted to this candidate — DEC-119 (step 3, security
by policy), DEC-121 item 2 (step 4, the `leave` Buk 2.0: findings LV-16, LV-18, LV-21 and the
needs of part 4c), DEC-122 item 1 (part 4d), DEC-124 item 2 (part 5c, the generated Web UI) and
DEC-125 items 1f and 3 (part 6b) — and the erratum of the 1.0-rc12 notes (DEC-119 item 3). The
scope is that of 1.0-rc12: no clause is added, none moves between BPA 1.0 and the optional
parts. The kernel implements this text in part 7b; its conformance test stays on 1.0-rc12 until
then. The candidate is frozen once tagged `bpa-v1.0.0-rc13` by the owner (DSN-BPA-001). The
manifest (`release/1.0-rc13/manifest.json`) lists every file with its SHA-256. BPA 1.0-rc12 and
the earlier releases stay as released.

## Content

| Item | Value |
|---|---|
| Profiles | Core, Bitemporal, Ledger, Proof, Governance, Protocol |
| Clauses | 255 in BPA 1.0 (scope by phase, `scope.json`, base 1.0-rc12, phase PH-3): the clauses of BPA 1.0-rc12, 26 of them changed in place; no new clause. 19 further clauses are in the 12 optional parts, as in 1.0-rc12 |
| Schemas | 80 in BPA 1.0 and 4 in the parts, as in 1.0-rc12; `DAT-WorkflowStep` gains `defer`, `DAT-PkgScenarioStep` gains `role`, `defer`, `pending_change`, `comment` and three kinds of steps, `DAT-PortDecl.ui` is described |
| MUST clauses with a vector range | 217, 217 covered (`coverage.md`) |
| Vectors | 2,626 in BPA 1.0 and 177 in the optional parts: those of BPA 1.0-rc12 without the 8 superseded, and 79 new ones |
| Error codes | no new code |
| Instruction catalogue | ABI 1.0 as in 1.0-rc12; no instruction is added or changed in its signature |

## Changes since BPA 1.0-rc12

Clauses are changed in place; each change is marked "Since 1.0-rc13 (DEC-126; …)" with the
decision and the finding it comes from. The standard defines no policy language (the grants of a
vector stand in for the policy set, STD-ISA-005), so the needs that concern access policies are
normative text without vectors; each such row says so.

### Pending changes (LV-21) — DEC-121 item 2, DEC-122 item 1

| Need | Clause | Change | Vectors |
|---|---|---|---|
| LV-21 | STD-TXN-060 | a decision, a withdrawal or a reassignment of a pending change that has ended is refused with `FLOW.TRANSITION_NOT_ALLOWED`, details `{pending_change_id, state}`; the state is established first (expiry, change of the subject) and stays; the final approval whose applying commit fails still answers `invalidated`; nothing is recorded and no event is emitted by a refused request | VER-CONF-6927…6939 |
| LV-21 | STD-TXN-081 | the same for the pending change of a deferred saga step whose attempt timed out | VER-CONF-6962 |
| LV-21 | STD-PROTO-014 | `approve`, `withdraw` and `reassign` over the protocol answer an ended pending change with the error frame | VER-CONF-6967 |
| 4c: UBTP `reassign` | STD-PROTO-014, STD-LGS-041 | new work request `reassign {pending_change_id, to, comment?}`, permission `change.approve`, as the principal of the session | VER-CONF-6925, 6926, 6965, 6966 |

### Workflows and deferred requests — DEC-119, DEC-121 item 2 (part 4c)

| Need | Clause | Change | Vectors |
|---|---|---|---|
| `defer` in `DAT-WorkflowStep` | STD-TXN-090 | an `action` step may state `defer: true`: a decision that requires steps stores a pending change and the step is done; without it the action fails with `RULE.DECISION_REQUIRES` | VER-CONF-6910, 6952…6954 |
| the role a workflow instance was started with (step 3) | STD-TXN-090 | an instance keeps the role and the kind of the principal it was started with; its action steps run in them, whoever advances the instance; `start_workflow` takes `ctx: {role, principal_kind}` | VER-CONF-6955…6960 |
| the role of a `run.workflow` instance | STD-ISA-056 | the instance runs in the role and kind of the process that started it | VER-CONF-6892, 6893 |
| the deferred case of `run.workflow` | STD-ISA-056 | no instance at the request; the commit that applies the pending change creates it, with the requester as initiator and in the role of the deferring process; a pending change that is not applied creates none | VER-CONF-6894, 6980, 6981 |

### Serializable processes (LV-23) — DEC-122 item 1 (part 4d)

| Need | Clause | Change | Vectors |
|---|---|---|---|
| the read set | STD-TXN-022, STD-ISA-037 | the read set holds the results of `read.balance` and of `search.query`; each is made again at the head at flush; `TXN.READ_SET_CHANGED` names the changed reads in `details.reads` | VER-CONF-2093…2096, 2099, 6985 |
| `serializable` on a function | STD-TXN-022, STD-CONF-005 | a function of a logic asset may state `serializable: true`; with `retryable` it is executed again | VER-CONF-2097, 2098 |

### Packages — DEC-119, DEC-121 item 2, DEC-122 item 1, DEC-125 item 3

| Need | Clause | Change | Vectors |
|---|---|---|---|
| scenario steps naming a role (step 3) | STD-PKG-003 | a step that names `as` may name the `role` the principal acts in | VER-CONF-6640, 6641, 6645, 6652, 6653 |
| LV-18: a scenario step that decides a pending change | STD-PKG-003 | a `call` step may `defer`; the steps `approve`, `reject` and `reassign` decide the pending change a labelled step stored (`{$step: "<label>/pending/pending_change_id"}`) | VER-CONF-6642…6648, 6654, 6990…6995 |
| LV-22: the branch of a scenario with a clock | STD-PKG-003 | the steps run on a `feature` branch of the isolated sandbox, which does not expire while the scenario runs; what the scenario makes expires by its clock | VER-CONF-6649…6651 |
| LV-16: compatible port changes in an upgrade | STD-CLS-050, STD-PKG-030 | a change of `ui` or `description` of a port alone is an annotation (additive); the additive port changes an upgrade may carry are listed | VER-CONF-6604…6608 |
| how a merge recognises an installation by its own change set (step 3) | STD-PKG-051 | by the record the loader branch staged (status `staged`, or the member `staged`), not by the identifier of the change set or the name of a branch | text; VER-CONF-6578 of 1.0-rc11 covers the refusal |
| the atomic install and upgrade merge on a protected line (PK-3) | STD-PKG-020 | the merge of a Buk change set applies whole or not at all; a failure leaves the line, the change set and the records as they were | text; a mid-merge failure cannot be provoked through the adapter operations (VER-CONF of PK-2 cover the refused staging) |
| permissions are policy actions | STD-PKG-022 | `buk.install`, `buk.upgrade`, `buk.remove` are actions of the policy language on the target branch; the `Policy` objects of a Buk take effect with its merge | text |

### Classes and the generated UI — DEC-123, DEC-124 item 2 (part 5c)

| Need | Clause | Change | Vectors |
|---|---|---|---|
| `ui.hidden`, `ui.label` on a port | STD-CLS-003 | defined members of `ui`: `hidden` (a boolean; not an access rule) and `label` (a non-empty text); other members are kept as given | VER-CONF-6947…6950 |
| a change of `ui` alone is an annotation | STD-CLS-050 | see LV-16 above | VER-CONF-6604…6608 |
| approval evidence for the commits of started workflow instances | STD-LGS-043, STD-ISA-056 | an implementation that keeps audit records carries the evidence item of the pending change, with `workflow`, to the commits of an instance the applying commit created; commit records are unchanged | text (audit records are not an adapter operation) |
| refusals naming fields | STD-ERR-001, STD-LGS-030 | `field` or `fields` in the details of an error; a violation is about the fields its rule reads | text; the details of VER-CONF-6867 carry `field` |
| lists of texts as sets in the policy entity model | STD-ISA-005 | a field that is a list of texts is a set of texts for a policy condition | text |

### Access policies — DEC-119 item 4, DEC-125 items 1d, 1f and 3

| Need | Clause | Change | Vectors |
|---|---|---|---|
| permissions are policy actions | STD-ISA-005, STD-PKG-022, STD-PROTO-014 | every authorization action and named permission is an action of the policy language of the implementation, on the object, the class or the branch acted on; a `grants` list only narrows | text |
| origin keys in the authorization context | STD-LGS-020, STD-ISA-005 | `origin`, `origin_port`, `origin_asset` are members of the context a policy reads, for the writes, reads and query rows of logic | text |
| a branch without policy, and the new rule | STD-ISA-005 | **new rule:** a branch that is not protected is governed by the policy set of the protected line it merges into, never by policy objects of its own; a protected branch by those at its head | text |
| one role per principal | STD-ISA-005, STD-LGS-041 | a principal acts in one role per request; the standard defines no set of roles | text |
| the role of a principal acted for | STD-LGS-041 | a host writes the role of a principal into the directory before a decision on behalf of it | text |
| `class` and `dispatch` are `read` on the class | STD-PROTO-015 | refused with `IAM.DENIED` (permission `read`) for a principal who may read no object of the class | text |
| task claim, release and completion by eligibility | STD-TXN-091 | who works a task is decided by its assignment, not by a policy check of the recording commit; the permission of the route (`task.complete`; `task.work` for work lists) opens it | text |

### Schedules and durable work — DEC-125 item 3 (part 6b)

| Need | Clause | Change | Vectors |
|---|---|---|---|
| `fire_schedule` takes the host's `run_as` context | STD-TXN-095 | `fire_schedule {…, ctx?, grants?}`: the kind, the role and the grants the host's directory gives the principal of the schedule; a `ctx` that names another principal is refused; a refused firing has not fired its slot | VER-CONF-6865…6871 |
| when a node evaluates; the cursor | STD-TXN-095 | described for the reference implementation: evaluation by the leader every second, one job per slot, the cursor moved after the jobs are enqueued, a schedule seen for the first time fires nothing for the past | text (left to the implementation) |
| the `job_dead` task | STD-TXN-093 | one task per dead job for the role `operations`; a retry completes it, a cancellation cancels it | text (outside conformance) |
| the compensation key | STD-TXN-051 | `<n>` of `comp:<process>:<seq>:<n>` is the attempt of the process counted over every attempt, also those without a connector call | text; the range of the clause and the block of further ranges are full; the kernel test of K11-2 covers it |

### Adapter operations and host programs (STD-CONF-005)

`start_workflow` takes `ctx`; `fire_schedule` takes `ctx` and `grants` (STD-TXN-095); a function
of a host program may state `serializable`; the scenario steps of `buk_pack` and `buk_install`
follow STD-PKG-003. No operation is added.

## Not written into this candidate

| Need | Decision | Reason |
|---|---|---|
| `on_rejected`: a declared reaction of the subject when its pending change is rejected (LV-19; part 5c, O-1) | deferred, not an optional part | DEC-121 item 3 moved LV-19 to PH-4 together with the values of a pending change at decision time; no requirement of PH-3 asks for it, and a clause without a kernel would be an unclaimed MUST in BPA 1.0 final (RSK-037). STD-TXN-060 states that a rejection which has to end a business object is a port of that object. An optional part (STD-CONF-006) would need a new clause and a design that PH-4 has not made |
| a key-reference type for the parameters of a port (part 5c) | deferred, not an optional part | a parameter that names an object is a `reference` parameter today, and a client can offer a picker from the `target_class` constraint; a type that resolves a business key belongs with the key and relation work of PH-4 (the part `Relations`), and no PH-3 requirement asks for it |
| retiring a port, or adding guards to one, over a period of notice (the rest of LV-16) | deferred | belongs with deprecation, STD-PKG-041 in the optional part `PackageAdministration` (PH-4); a Buk keeps the port and lets it forward |

## Choices made

- **LV-21, the order of the checks.** The state is established first and stays (an expiry or an invalidation found by the request is recorded although the request is refused), then the request is refused. A withdrawal by a principal who is not the requester is denied before the state is judged, as in 1.0-rc12. An approval that is the last one and whose applying commit fails is not a refused request: it was recorded.
- **More vectors superseded than DEC-122 names.** DEC-122 item 1 expected two vectors of 1.0-rc10 to be superseded. Eight are: every released vector whose last decision came after the pending change had ended (below). None of them tested the old answer on purpose; each replacement keeps the scenario and expects the refusal.
- **Scenario decisions (LV-18).** Three kinds of steps (`approve`, `reject`, `reassign`) rather than one step with a `decision` member, so that `do` alone says what a step does; the pending change is named through the label of the step that stored it. A scenario that defers or decides has to state a `clock`: a pending change is not an object of a branch, so on a sandbox branch of the target it would outlive the scenario and emit its events into the target VAE.
- **The branch of an isolated scenario (LV-22).** 1.0-rc12 ran the steps on `main` of the sandbox ("Choices made" of its notes); the kernel of step 4 runs them on a `feature` branch, where the write policy of protected branches does not refuse the classes of the Buk and a rule on `branch_kind` sees what a working branch sees. The clause follows the kernel.
- **The role of an instance.** Kept with the instance from its start, not taken from whoever advances it: the principal who completes a task is not the principal the actions run as.
- **A deferred `run.workflow`.** The instance belongs to the applying commit. The alternative — an instance at the request that waits for the approval — would let a rejected request leave a workflow behind.
- **`ui.hidden` is presentation.** It hides an action from generated clients and grants or denies nothing; access stays with guards, rules and policies.
- **Annotations.** `ui` and `description` of a port; the kernel of step 5 treats `ui` so (DEC-124 item 1a), `description` is added for the same reason.
- **Policies without a policy language.** BPA 1.0 says what an action is, what the context carries and which policy set governs a branch, and leaves the language to the implementation; the vectors keep `grants`.
- **The policy set of a working branch.** The line the branch merges into governs it, as the line is at the time of the request. The fallback of step 6b (a branch without any policy object is governed by `main`) becomes the rule for every branch that is not protected: a policy change takes effect only through the write policy of the protected line.
- **The firing context.** The host states role, kind and grants; it never states the principal, which is the schedule's. The oracle refuses only a `ctx` that names another principal; other members of `ctx` are those of a request.
- **Read set.** Compared by result (totals and entry count; object identifiers in order), not by the versions of every object a query looked at: a commit that does not change what the process saw does not fail it.

## Superseded vectors

Eight vectors of BPA 1.0-rc12 are kept as released and excluded from this release
(`vectors/superseded.txt`, STD-CONF-030). Each expected a decision on a pending change that had
ended to return the pending change without an error (LV-21):

| Superseded | Released in | Vector | Replacement |
|---|---|---|---|
| VER-CONF-2193 | 1.0-rc8 | a rejection discards the pending change | VER-CONF-6927 |
| VER-CONF-2194 | 1.0-rc8 | an expired pending change is not applied | VER-CONF-6928 |
| VER-CONF-2195 | 1.0-rc8 | a change of the subject invalidates the pending change and voids its approvals | VER-CONF-6929 |
| VER-CONF-2198 | 1.0-rc9 | a pending change without `expires_in` expires after the default of 30 days | VER-CONF-6930 |
| VER-CONF-2200 | 1.0-rc9 | a re-run does not extend the expiry of the request it re-runs | VER-CONF-6931 |
| VER-CONF-2208 | 1.0-rc10 | the requester withdraws a pending change; later decisions find it withdrawn | VER-CONF-6932 |
| VER-CONF-2210 | 1.0-rc10 | a pending change that is no longer pending is not withdrawn | VER-CONF-6933 |
| VER-CONF-2838 | 1.0-rc12 | the timeout of a deferred step ends its pending change when it is recorded | VER-CONF-6962 |

Every other vector of BPA 1.0-rc12 is unchanged and passes on the reference model of this
release; 98 vectors of earlier releases are kept as released where the model now returns more
than they expect (subset matching).

## Errata

**Erratum of the BPA 1.0-rc12 release notes (DEC-119 item 3).** The notes of 1.0-rc12 say under
"Choices made", `ubos:///` (LV-2), that the authority-relative form of a URI "is not rewritten
when stored". That sentence is wrong. STD-ADDR-001 and VER-CONF-5218 govern: a reference written
in the authority-relative form is stored in the canonical form with the authority of the VAE
that stores it, and it resolves in the VAE that reads it. What stays the same in every VAE is
the content of a Buk archive, which is hashed as packed, before anything is stored. The notes of
a released candidate are not edited; this entry corrects them.

Defects found by the kernel step while the candidate is open (DEC-101 item 3) are listed here;
vectors that 1.0-rc13 added are then corrected in place, and vectors released in BPA 1.0-rc12
are untouched.

| Date | Finding | Erratum |
|---|---|---|
| — | — | none |

## Known limits

- **Kernel.** The kernel implements BPA 1.0-rc12; its conformance test moves to this candidate in part 7b. At the opening, `forge conform` with the kernel of step 6 on the six profiles, in memory, passes 2,589 vectors, fails 30 and reports 213 as not applicable (the optional parts and the superseded vectors). The 30 are new vectors of this candidate: the refusal of an ended pending change without the kernel's `refuse_ended` (14, with the saga and protocol vectors), the request kind `reassign` (4), the role, `defer` and the decision steps of a scenario (8), `description` and `ui` with added parameters as annotations (2), the type of `ui.label` (1) and the form of `ctx` of `start_workflow` (1).
- **Policies.** The rules of STD-ISA-005 on policy sets have no vector; they are verified by the security suite of the implementation.
- **L2.** As in 1.0-rc12, the reference model executes host programs only.
- **Vector identifiers.** The block VER-CONF-6600…6999 of further ranges is allocated in full; a later release needs a new block in the numbering registry.

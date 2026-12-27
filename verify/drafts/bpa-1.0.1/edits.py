"""DRAFT — the clause edits of the erratum BPA 1.0.1, as data.

Every edit names a clause of `docs/50-system/30-standard/` and is one of

  note     append `text` to the **Notes** of the clause (a new paragraph "Since 1.0.1 (...)");
  replace  replace `find`, which occurs exactly once in the clause, by `with`.

`apply.py` applies them to a scratch copy and renders them to `PROPOSED-TEXT.md`; nothing
here is applied to the repository before the owner has signed `bpa-v1.0.0` (DEC-137 item 5).
`finding` is the number of the finding in `README.md`; `part` is A (proposed for 1.0.1) or
B (proposed for 1.0.1 by an earlier decision, but `minor` by STD-CONF-030 — see the README).
"""

EDITS = []


def note(finding, part, clause, text):
    EDITS.append({'finding': finding, 'part': part, 'clause': clause, 'op': 'note', 'text': text.strip('\n')})


def replace(finding, part, clause, find, with_):
    EDITS.append({'finding': finding, 'part': part, 'clause': clause, 'op': 'replace', 'find': find, 'with': with_})


# ---------------------------------------------------------------------------------------------
# Finding 1 — one answer for an object that is missing and one that is not visible (DEC-134)
# ---------------------------------------------------------------------------------------------

note(1, 'A', 'STD-ISA-005', """
  Since 1.0.1 (DEC-134; finding SEC-2950-1 of PH-3 step 8):
  - **One answer for an object that is missing and one that is not visible.** A request that addresses an object the principal may not see MUST be answered as the same request is answered when no object is at that address: the same code `IAM.NOT_FOUND`, the same `message` and the same `details`. The details MAY repeat the address as the request gave it. They MUST NOT state that an object exists, its class, its state or the rule that hides it.
  - **Reference texts.** The details are `no object at <canonical URI>` for an address given as a URI and `unknown object` for an address given as an identifier. Until 1.0 the reference implementation answered an object that is not visible with `not visible`. An implementation MAY use other texts when it uses the same text in both cases.
  - **Where it holds.** The rule holds wherever the error object is carried (STD-ERR-001): in the result of an instruction, in an `error` frame of the protocol (STD-PROTO-001) and, where the part `Rest` is claimed, in a problem document (STD-PROTO-021). A caught error shows logic the same `code` and `details`. The time an answer takes is outside this rule.
  - **Classes and permissions.** The rule is about objects. A denied action that is not a read stays `IAM.DENIED` and names the permission, as before.
""")

note(1, 'A', 'STD-PROTO-001', """
  Since 1.0.1 (DEC-134): the body of the `error` frame for an object the principal of the session may not see is the body the same request gets for an object that does not exist — `code`, `message` and `details` (STD-ISA-005).
""")

# ---------------------------------------------------------------------------------------------
# Finding 2 — the end of a pending change reaches the package (FR-FLOW-047; DEC-136 item 1,
#             DEC-138 item 3, DEC-139 item 6)
# ---------------------------------------------------------------------------------------------

replace(2, 'B', 'STD-TXN-060',
        "A declared reaction of the subject to a rejection (`on_rejected`) is not part of BPA 1.0 (finding LV-19, DEC-121 item 3): a rejection that has to end a business object is a port of that object.",
        "A declared reaction of the subject to a rejection (`on_rejected`) is not part of BPA 1.0 (finding LV-19, DEC-121 item 3): a rejection that has to end a business object is a port of that object. Since 1.0.1 the port that asked for the approval declares the ports that are told its ends (`on_end`, below); a port that declares none behaves as this item says.")

replace(2, 'B', 'STD-TXN-060',
        "- **Conformance vectors:** VER-CONF-2190…2214, VER-CONF-6927…6946",
        "- **Conformance vectors:** VER-CONF-2190…2214, VER-CONF-6927…6946, VER-CONF-6655…6674")

replace(2, 'B', 'STD-TXN-060',
        "- **Grammar / Schema:** `DAT-PendingChange`",
        "- **Grammar / Schema:** `DAT-PendingChange`, `DAT-PendingChangeNotice`")

note(2, 'B', 'STD-TXN-060', """
  Since 1.0.1 (DEC-136 item 1, DEC-138 item 3, DEC-139 item 6; FR-FLOW-047; findings LV-19, RM-9 and RM-10):
  - **The end reaches the package.** A command port MAY declare `on_end` (STD-CLS-003): a map from an end of its pending changes — `applied`, `rejected`, `withdrawn`, `expired`, `invalidated` or `reassigned` — to a command port of the same class. When a pending change that a call of the port asked for takes one of these ends, the implementation MUST call the port named for that end on the object the call was made on, through whichever interface the end comes: the protocol, the REST facade, a user interface, a timer or the implementation itself. The declaration in force when the end is taken counts.
  - **Which call.** The call that asked for the approval is the port call the deferring process was started with. A pending change of a process that was not started with a port call, and one whose object no longer exists, is told to nobody.
  - **The notice.** The port is called with the one parameter `notice`, a `DAT-PendingChangeNotice`:
    - `pending_change_id`, `end`, `port` (the port that asked) and `at` (the time of the end) are always set;
    - `by` is the principal whose request brought the end: the approver of the rejection or of the final approval, the requester of a withdrawal, the approver who passed its place on. It is the principal who actually decided, after any reassignment. An expiry and an invalidation have no `by`;
    - `on_behalf_of` and `comment` are those of the decision, `reason` that of a withdrawal, `invalid_reason` that of an invalidation;
    - `approvers` lists `{approver, on_behalf_of?, at}` of every approval that counted, for `applied`;
    - `from` and `to` are the principals of a reassignment.
  - **Who calls.** The implementation calls the port; the principal who decided does not. The call is a process of kind `action` with the requester of the pending change as initiator, as the applying process is. The permission of the port is not checked and its own decisions (STD-LGS-031) are not evaluated: a notice is never deferred. Its availability in the lifecycle state, its parameters and its guards are checked as for every port call (STD-ISA-050). The ports it calls with `run.port` are checked as in every process, and one that requires an approval fails the notice with `RULE.DECISION_REQUIRES`.
  - **With the application.** The port told of `applied` runs in the applying process, after the stored changes are staged and before the commit. It reads them as the changes of its own process and its writes are part of the applying commit, so the object shows who approved and when in the commit that applies the change. A notice that fails is a failure of the applying commit: the pending change becomes `invalidated` with the code of the error as `invalid_reason`, as above.
  - **With the other ends, or not at all.** The port told of `rejected`, `withdrawn`, `expired`, `invalidated` or `reassigned` runs in one process that commits before the transition, and no other request sees the pending change between that commit and the transition. When the process fails, the transition MUST NOT happen:
    - a rejection, a withdrawal or a reassignment is refused with the error of the notice; nothing is recorded and no event is emitted, and the pending change stays `pending`;
    - an expiry or an invalidation, which no request asks for, leaves the pending change `pending` with `end_failed: {end, code, at}`. The implementation tries the end again whenever it establishes the state. Until it succeeds, a decision, a withdrawal or a reassignment is refused with that code, the details naming `pending_change_id`, `end` and `end_failed: true`; such a pending change is never applied.
  - **Events.** The event of the transition (`PendingChangeRejected`, …) is emitted after the notice succeeded, with the payload it had.
  - **A reassignment is not an end.** The pending change stays `pending`. The commit of its notice is a commit like every other: when it writes an object the pending change writes, the pending change is invalidated as by every change of its subject. A package notes the new approver on another object, or reads `reassignments` of the pending change.
  - **Nothing declared.** A port without `on_end`, and an end its `on_end` does not name, is told to nobody: the behaviour is that of BPA 1.0, and every vector of BPA 1.0 stays as released.
  - **Adapter.** `pending_change` and the operations that return a pending change add `end_failed` when it is set (STD-CONF-005).
""")

replace(2, 'B', 'STD-TXN-060',
        """  compensations: { type: list, required: false, description: "compensations of the calls the deferring process made, when the pending change ended without being applied (since 1.0-rc11)" }
""",
        """  compensations: { type: list, required: false, description: "compensations of the calls the deferring process made, when the pending change ended without being applied (since 1.0-rc11)" }
  end_failed: { type: composite, required: false, description: "{end, code, at} of an expiry or invalidation whose notice failed; the pending change stays pending until the end succeeds (since 1.0.1)" }
DAT-PendingChangeNotice:
  pending_change_id: { type: text, required: true, description: "the pending change" }
  end: { type: enum, required: true, description: "applied | rejected | withdrawn | expired | invalidated | reassigned" }
  port: { type: text, required: true, description: "the port whose call asked for the approval" }
  at: { type: instant, required: true, description: "time of the end" }
  by: { type: text, required: false, description: "principal DID whose request brought the end; absent for expired and invalidated" }
  on_behalf_of: { type: text, required: false, description: "delegator DID of the decision" }
  comment: { type: text, required: false, description: "comment of the decision or of the reassignment" }
  reason: { type: text, required: false, description: "reason given with a withdrawal" }
  invalid_reason: { type: text, required: false, description: "error code of an invalidation" }
  approvers: { type: list, required: false, description: "{approver, on_behalf_of, at} of the approvals that counted, for applied" }
  from: { type: text, required: false, description: "principal DID who passed its place on, for reassigned" }
  to: { type: text, required: false, description: "principal DID who took the place, for reassigned" }
""")

replace(2, 'B', 'STD-CLS-003',
        """  idempotent: { type: boolean, required: false, description: "safe to retry without key (query ports are always)" }
""",
        """  idempotent: { type: boolean, required: false, description: "safe to retry without key (query ports are always)" }
  on_end: { type: map, required: false, description: "end of a pending change of the port -> command port of the class that is told (since 1.0.1)" }
""")

note(2, 'B', 'STD-CLS-003', """
  Since 1.0.1 (FR-FLOW-047, DEC-136 item 1): **`on_end` of a port.** A command port MAY declare `on_end`, a non-empty map whose keys are ends of a pending change — `applied`, `rejected`, `withdrawn`, `expired`, `invalidated`, `reassigned` — and whose values are names of command ports of the same class (STD-TXN-060). A query port that declares it, another key, and a value that is not a port name MUST be refused (`MODEL.INVALID_VALUE`; `MODEL.INVALID_NAME` for the name). A name that is no command port of the class when the end is told fails the notice (`MODEL.PORT_NOT_IMPLEMENTED`, `MODEL.INVALID_VALUE` for a query port). The port told declares the parameter `notice` of type `map`.
""")

# ---------------------------------------------------------------------------------------------
# Finding 3 — the label, the description and the default of a parameter are annotations
#             (DEC-139 item 1; findings LV-25, RM-8)
# ---------------------------------------------------------------------------------------------

note(3, 'A', 'STD-CLS-050', """
  Since 1.0.1 (DEC-139 item 1; findings LV-25 and RM-8 of PH-4):
  - **Annotations of a parameter.** The `label` and the `description` of a parameter of a port, and the `default` of a parameter that is not required, are annotations, as they are for a field: a change of them alone is the change `annotation` of the port (`additive`), which names the parameters as `params`. The clause counts label and description changes as additive; the sentence of 1.0-rc12 that a changed parameter is `breaking` holds for every other member of a parameter — its name, type, constraints and `required`.
  - **The default of an optional parameter is a hint.** A client that offers the port to a person preselects it. The implementation does not put it in for a parameter a call leaves out: the logic receives null, as before.
  - **The default of a required parameter** is what lets a call leave the parameter out (1.0-rc12): it is part of the contract of the port. Removing or changing it stays `breaking`, and so does giving one to a required parameter that had none.
  - **Together with other changes.** Parameters that differ only in their annotations count as unchanged when the rest of the port is classified: with added optional parameters the change is `port_params_added`, with another changed member `port_changed`.
""")

note(2, 'B', 'STD-CLS-050', """
  Since 1.0.1 (FR-FLOW-047): **`on_end` of a port** (STD-CLS-003). A change of `on_end` alone changes nothing for a caller of the port; it is the change `annotation` of the port and `additive`, as a change of `ui` or `description` is.
""")

# ---------------------------------------------------------------------------------------------
# Finding 4 — the parameters of a port call are checked (DEC-139 item 4; findings RM-3, RB-3)
# ---------------------------------------------------------------------------------------------

note(4, 'A', 'STD-ISA-050', """
  Since 1.0.1 (DEC-139 item 4; findings RM-3 and RB-3 of PH-4):
  - **The parameters are checked.** The note of 1.0-rc12 says that the implementation receives parameters of the declared types; it did not say what happens to a value that is not of the type, and such a value reached the logic as it was sent. Before the decisions, the guards and the implementation run, and after the lifecycle state and the permission are checked, the implementation MUST check the parameters of the call against the declaration of the port (STD-CLS-003), for a call from logic and for one from a request alike:
    - a parameter declared `required` without a `default` that is absent or null fails with `MODEL.CONSTRAINT_VIOLATED`;
    - a value given for a declared parameter that is not a value of the declared type in its canonical form (STD-FND-020) fails with `MODEL.INVALID_VALUE`, and one that violates a constraint of the declaration with `MODEL.CONSTRAINT_VIOLATED`.

    The details are `{port, field, reason}` with `field` the name of the parameter (STD-ERR-001) and `reason` one of `required`, `type` and `constraint`. Nothing is evaluated or written, and the process ends `failed`.
  - **What is not checked.** An argument the port does not declare is passed on as before. For a `decimal` parameter a JSON integer is accepted and passed on as given, as the vectors of BPA 1.0 give it; every other type takes its canonical form only. A parameter that a call may leave out and does leave out is null for the logic; a `default` is not put in for it.
  - **Superseded vector.** VER-CONF-5460 (STD-PROTO-010) called a port without its required parameter and expected the error of the commit, with the metering of the logic that ran. The call is now refused before the logic. It is superseded by VER-CONF-5464 (STD-CONF-030).
""")

note(4, 'A', 'STD-PROTO-010', """
  Since 1.0.1 (DEC-139 item 4): a port call whose parameters do not meet the declaration of the port is refused before its logic runs (STD-ISA-050); the process is recorded as `failed`, as for every failed port call. VER-CONF-5460 is superseded by VER-CONF-5464.
""")

# ---------------------------------------------------------------------------------------------
# Finding 5 — a port called on an object the process has already written (DEC-139 item 5; RM-4)
# ---------------------------------------------------------------------------------------------

note(5, 'A', 'STD-LGS-031', """
  Since 1.0.1 (DEC-139 item 5; finding RM-4 of PH-4): **an object the process has already written.** The decisions of a command port are evaluated on the object as the snapshot of the process holds it. A `run.port` on an object for which the process has already staged a change — an object it created, or one it changed — is part of that change: its decisions are not evaluated, and a `require` or a `deny` they would give does not arise. BPA 1.0 did not state this, and the reference implementation has always behaved so. The lifecycle state, the permission, the parameters and the guards of such a call are checked as for every port call (STD-ISA-050), on the staged body. The decisions of the port the process was started with, and of every port called on an object before the process writes it, are evaluated as before. Logic that has to ask for an approval of an object it creates asks in a process of its own — a workflow step that defers, for example (STD-TXN-090).
""")

note(5, 'A', 'STD-ISA-050', """
  Since 1.0.1 (DEC-139 item 5): the decisions of a port called on an object for which the process has already staged a change are not evaluated (STD-LGS-031).
""")

# ---------------------------------------------------------------------------------------------
# Finding 6 — the roles of a principal (DEC-140 item 3; finding RB-9)
# ---------------------------------------------------------------------------------------------

replace(6, 'A', 'STD-LGS-041',
        "A host that authenticates the principals MUST write the role it knows of a principal into the directory (adapter operation `principal`) before a decision on behalf of that principal is evaluated; a principal has one role there (STD-ISA-005).",
        "A host that authenticates the principals MUST write the roles it knows of a principal into the directory (adapter operation `principal`, which takes the list `roles`) before a decision on behalf of that principal is evaluated. Since 1.0.1 (DEC-140 item 3, finding RB-9): the directory holds every role of the principal, and a principal acted for is eligible by a role when the list holds it. Until 1.0 this sentence said that a principal has one role there; that described a host with one role per principal and was never a limit of the directory.")

replace(6, 'A', 'STD-ISA-005',
        "A principal acts in one role per request, the one its session or its process states (`ctx.role`); the standard defines no set of roles per principal.",
        "A principal acts in one role per request, the one its session or its process states (`ctx.role`); the standard defines no set of roles per principal. Since 1.0.1 (DEC-140 item 3, finding RB-9): this does not forbid a host to let a principal hold several roles. Such a set is an extension of the host, outside BPA 1.0: `ctx.role`, and with it every condition, guard and logic that reads the role, stays one role, the one the host states for the request; what the standard decides by a list of roles — the eligibility of an approver (`roles` of the adapter operation `approve`, STD-LGS-041) and of a principal acted for (the directory) — takes the roles the host gives. How a policy set decides about a principal with several roles is the access model of the implementation.")

# ---------------------------------------------------------------------------------------------
# Finding 7 — the start of a workflow is decided for the workflow (DEC-141 item 1, DEC-142)
# ---------------------------------------------------------------------------------------------

note(7, 'A', 'STD-ISA-005', """
  Since 1.0.1 (DEC-141 item 1, DEC-142; finding X-1 of PH-4 step 4):
  - **The start of a workflow is decided for the workflow.** The note of 1.0-rc13 decides every work permission on the branch, which left no way to say which workflow a grant of `workflow.start` is for: a principal permitted to start one workflow could start every workflow of the VAE. The resource of a start is the workflow definition, on its branch, on both paths:
    - `start_workflow` over the protocol (STD-PROTO-014) is decided as `workflow.start` for the principal of the session on the definition the request names;
    - `run.workflow` (STD-ISA-056) is decided as `execute` on the definition, for the principal of the process with the origin of the logic.

    Where an implementation decides access by a policy set, the decision names the definition, so that a policy can permit the start of one workflow.
  - **In vectors.** The grant `workflow.start` permits the start of every definition, as before; `workflow.start:<slug>` permits the start of the definition with that slug only. The item has the form of `action:Class`.
  - **A grant a Buk ships.** A policy that the installation of a Buk supplied (STD-PKG-022) permits the start only of a definition the same Buk supplied, on both paths; a policy the organisation wrote permits what its text says. A start that only policies of other Buks permit MUST be refused with `IAM.DENIED`, and no instance is created.
  - **Existence.** A principal who may start some workflow can tell an unknown definition (`IAM.NOT_FOUND`) from one it may not start (`IAM.DENIED`). The definition of a workflow is not hidden by this permission; who may read it is decided as `read`.
""")

note(7, 'A', 'STD-PROTO-014', """
  Since 1.0.1 (DEC-141 item 1): `start_workflow` is decided as `workflow.start` on the definition the request names, and a session's grants may list `workflow.start:<slug>` for one definition (STD-ISA-005). The other work permissions stay permissions of the branch.
""")

note(7, 'A', 'STD-ISA-056', """
  Since 1.0.1 (DEC-142): `execute` on the definition is decided for the definition named, with the origin of the logic; a grant a Buk ships covers the definitions of that Buk (STD-ISA-005, STD-PKG-022). Logic of one Buk starts a workflow of another only where a policy of the organisation permits it.
""")

note(7, 'A', 'STD-PKG-022', """
  Since 1.0.1 (DEC-141 item 1, DEC-142): **what a shipped policy covers.** A `Policy` object a Buk ships that permits the start of a workflow — `workflow.start` over the protocol, `execute` on a definition for `run.workflow` — permits it for the workflow definitions the same Buk ships, and for no other (STD-ISA-005). The other actions of a shipped policy are permitted as its text says.
""")

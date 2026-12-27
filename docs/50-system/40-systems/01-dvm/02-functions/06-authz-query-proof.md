---
id: UBS-SYS-DVM-02-06
title: DVM — Authorization, Query and Proof Design
status: draft
phase: PH-1
depends_on: [UBS-SYS-DVM-02-05, UBS-STD-08, UBS-STD-12, UBS-STD-16]
---

# DVM — Authorization, Query and Proof Design (DSN-DVM-8xx, DSN-DVM-9xx)

This file designs the crates `ubos-authz`, `ubos-query` and `ubos-proof`. Reading order:
1. policy engine and decisions (801–808);
2. relations (ReBAC) (810–813);
3. row filters and masking (820–824);
4. field encryption and crypto-shredding (830–835);
5. access analysis (840–842);
6. query planner and execution (901–910);
7. view resolution (920–923);
8. proofs (930–938);
9. evidence packs, redaction and seals (940–944);
10. export, import and sync structures (950–956).

## Policy engine and decisions

### DSN-DVM-801 — One policy engine
- **Statement:** `ubos-authz` MUST embed a Cedar-class policy engine (DEC-021) and MUST be the only component that decides access (AR-024). Every enforcement point (instructions, reads, queries, diffs, exports, reflection, sync scopes) MUST call `authorize(principal, action, resource, context) → Decision` or its partial-evaluation form. Default MUST be deny (FR-IAM-041).
- **Rationale:** Consistent, analysable authorization.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM
- **Personas:** PER-SecurityOfficer
- **Acceptance:**
  1. Given the permission matrix suite, when run against every enforcement point, then 100% of outcomes match the expected matrix.
  2. Given no applicable policy, when any action is attempted, then it is denied.
- **Verification:** SEC, CONF
- **Origin:** FR-IAM-041, FR-IAM-042, AR-024, DEC-021, CR-SOX-001

### DSN-DVM-802 — Entity model for policies
- **Statement:** The policy entity model MUST be generated from the business model: principals (users, groups, roles, service principals, agents), resources (VAE, branch, class, object, field), actions (the instruction catalogue plus read, query, export, merge, approve). Object attributes available to policies MUST be limited to fields declared policy-visible, so policy evaluation never reads masked data.
- **Rationale:** Policies speak the business vocabulary (FR-IAM-051).
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM
- **Personas:** PER-SecurityOfficer
- **Acceptance:**
  1. Given a new class, when committed, then the entity schema includes it, and existing policies still validate.
- **Verification:** CONF
- **Origin:** FR-IAM-051, FR-IAM-042, FR-IAM-031
- **Phase note:** PH-3 part 5c (DEC-123): a field that is a list of texts (`type: list` with the item type `text`, `enum`, `reference` or `date`) is policy-visible as a set of strings, so a policy can ask whether a record lists the caller — `resource.readers.contains(context.principal)`. The `leave` Buk 2.0 uses it to let the approvers of a request read it after they decided (`LeaveRequest.readers`). Lists of other items, maps and JSON stay invisible to policies. BPA 1.0-rc12 names scalar attributes only: a clause for 1.0-rc13.
- **Phase note:** PH-4 step 4 (DEC-140 item 3): a principal is a member of every role the host states of it. A host input carries the one role of the execution context as `role` and, for a principal that holds several, the whole set as `roles` beside it (`roles` is no member of `ctx`: logic reads the one `ctx.role`, STD-CTX-001); the entity of the principal has each role once as a parent, so `principal in UBOS::Role::"…"` holds for any of them, while `context.role` stays the one role. The instructions of a process are decided with the same set (`roles` of the `execute` input), and the queries logic makes filter rows with it. The credentials of the in-process binding take `roles` beside `role` (outside STD-PROTO-020, as `auth_level` is). An input without `roles` is decided as before.
- **Phase note:** PH-4 step 4 (DEC-141 item 1): the decision context of `workflow.start` has two more optional keys, `workflow` (the slug of the workflow definition asked for) and `workflow_package` (the package that supplied it, if one did); see DSN-DVM-807.

### DSN-DVM-803 — Policies as governed objects
- **Statement:** Policies MUST be Definition objects, versioned and changed through change sets on protected branches (FR-IAM-044). The compiled policy set MUST be cached by `(policy set hash, entity schema hash)`. Policy validation against the entity schema MUST run at commit time.
- **Rationale:** FR-IAM-044.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM
- **Personas:** PER-SecurityOfficer
- **Acceptance:**
  1. Given a policy referencing an unknown attribute, when committed, then it is rejected.
- **Verification:** CONF
- **Origin:** FR-IAM-044
- **Phase note:** PH-3 step 6b (DEC-124; leftover of step 3): the policies of a branch are its own `Policy` objects — a branch takes those of the line it is made from and changes them like other configuration; on a protected line they change through a change set. Where grants are computed from the policy set, a branch that holds no `Policy` object at all is governed by the policy set of `main` as it is now: this is the path of a VAE that existed before policy access, whose earlier branches would otherwise permit nothing to anybody. A branch whose policies are disabled or ended holds policies and permits nothing. An existing VAE also receives the default policy of the work classes once (`task-workers`, DSN-DVM-743). Whether a branch that is not a protected line should always be governed by the line it will merge into, so that a change of policies takes effect only through an approved change set, is open.
- **Phase note:** PH-3 part 7b (DEC-126 item 2; DEC-125 item 3): the question the note above left open is decided by BPA 1.0-rc13 (STD-ISA-005, the branch policy rule), and the rule of step 6b — own policies, else those of `main` — is replaced by it. A protected line (`main`, a release or an overlay branch) is governed by the `Policy` objects of its own head. Every other branch is governed by the policies of the protected line it descends from: the kernel follows the branches it was made from to the first protected line (`main` when it finds none) and takes the enabled policies of that line's head, as they are now. The branch a branch is made from is recorded by name with the settings of the VAE (`branch-source:<name>`): the parent of a branch names the branch of the commit it was made at, which is `main` for a branch made from a release line that has no commit of its own yet. A branch with a parent line (STD-VER-080) follows the branch of that line, and a branch made before the record existed the branch of its parent commit. A `Policy` object written, changed, disabled or ended on a working branch is content of that branch and decides nothing until an approved change set has merged it into its line, so nobody grants himself a permission by a commit on a branch of his own. The rule holds wherever requests are authorized, whether or not the Server computes grants from the policy set. Verified by `a_working_branch_is_governed_by_the_policies_of_its_protected_line` in `crates/ubos-dvm/tests/policy_access.rs`; the tests of the generated user interface bring their policies to `main` by a change set (`crates/ubos-node/tests/web_ui.rs`, `web_ui_findings.rs`).

### DSN-DVM-804 — Not visible means not found
- **Statement:** When a principal cannot read a resource, point reads MUST return `IAM.NOT_FOUND`, identical in shape and timing class to a missing resource. `IAM.DENIED` MUST be returned only for actions on resources the principal can see.
- **Rationale:** FR-IAM-043.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM
- **Personas:** PER-SecurityOfficer
- **Acceptance:**
  1. Given an existing invisible object and a non-existent ID, when read, then responses are indistinguishable.
- **Verification:** SEC
- **Origin:** FR-IAM-043
- **Phase note:** PH-3 step 6b (DEC-124; leftover of step 3): the reflection of a class (`class {name}`) and the dispatch of a port (`dispatch {class, port}`) of a UBTP `query` are decided as `read` on the class they name where grants are computed from the policy set, like the other reads outside the object reads; a principal who may read no object of a class is refused (`IAM.DENIED`, permission `read`) and does not learn its fields, its ports or where its logic is. With open access the model stays open.
- **Phase note:** PH-3 (DEC-133; finding SEC-2950-1 of VER-SEC-2950): the rule holds for a port call that comes from outside as for a point read. A caller that holds neither the permission of the port nor `read` on the target is answered `IAM.NOT_FOUND`, word for word as for a target that names no object, before the lifecycle of the object is looked at; a port the class does not have is asked for as a read. Before, `run.port` checked the availability of the port in the lifecycle state first (the order of STD-ISA-050), so such a caller was answered `FLOW.PORT_UNAVAILABLE` with the state of an object it may not see. The check is the admission of the request, made by the kernel when the binding of a protocol asks for it (`admit` of the execution input, set by the UBTP binding and so by every entrance of the Server, DSN-NOD-012); it is the decision of the instruction itself, made once. The instruction `run.port` is unchanged: a caller that can read the object, or holds the permission, is answered in the order of STD-ISA-050 — `FLOW.PORT_UNAVAILABLE` with `{port, state}` first, then `IAM.DENIED` — which tells a reader nothing it may not read; a port called from logic, and the adapter operation `execute`, are not admitted this way. BPA 1.0 is not changed. A port whose `permission` is `none` is open to every caller by its declaration, and so is what its refusal tells. The problems of the REST facade and of the routes of the user interface carry one text for `IAM.NOT_FOUND` (`not found`), whether the resource does not exist or the caller may not see it; the error frame of UBTP keeps the text of the kernel, which the vectors of BPA 1.0 compare, and for a port call the admission gives the text of a target that names no object.

### DSN-DVM-805 — Decision logging
- **Statement:** Every deny, and every allow for actions flagged sensitive, MUST produce a decision log record (principal, action, resource, policy IDs, outcome) delivered to the host for the security audit log (FR-IAM-045, FR-AUD-012). Log records MUST NOT contain field values.
- **Rationale:** FR-IAM-045, NR-SEC-009.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM, NOD
- **Personas:** PER-SecurityOfficer
- **Acceptance:**
  1. Given a denied export, when the audit log is read, then the record names the determining policy.
- **Verification:** SEC, CONF
- **Origin:** FR-IAM-045, FR-AUD-012, NR-SEC-009, NR-SEC-010
- **Phase note:** PH-4 part 2d (DEC-138 item 4): a query page that the bounded push-down of DSN-DVM-820 refuses before the scan gives **one summary record for the page** instead of one record per denied row, because the rows are not read: `{principal, action: "read", branch, resource: {kind: "rows", class, fields}, summary: true, outcome: "deny", policies, at, query}`. `class` is the class the query reads, `fields` the names of the fields whose values, fixed by the query, the decision rests on, `policies` the determining policies (of every class of the query, when it reads subclasses too) and `query` the hash of the query. The record names fields and never their values, as the statement requires. It says that every row the query could return is denied to the principal; it does not say how many such rows there are, nor that there is one — a query for a value no row has is recorded alike. Rows denied without the push-down are recorded one by one as before.

### DSN-DVM-806 — Decision cache
- **Statement:** Decisions MAY be cached per process by `(principal, action, resource version, policy set hash)`. No decision cache MUST outlive a process unless keyed by all inputs including relation state `cseq`.
- **Rationale:** Speed without stale permissions (AR-028, NR-SEC-005).
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM
- **Personas:** PER-KernelEngineer
- **Acceptance:**
  1. Given a revoked role, when the next process starts, then the revocation is effective.
- **Verification:** SEC, CONF
- **Origin:** AR-028, NR-SEC-005, FR-IAM-102
- **Phase note:** PH-3 part 7e (DEC-127 item 3): within one request the parts of a decision that do not depend on the resource are built and validated once (`ubos_authz::prepare`) — the entities of the principal and its roles, the action and the context — and a decision adds only the entity of its resource; the entities around an object (its branch, the classes of its lineage) are built once per class and branch. This is construction shared inside a request, not a cache of decisions: nothing outlives the request, and every decision is still taken on the policy set and the version of the resource of that request. It applies to the rows of a query (DSN-DVM-820), of the history queries (`read_history`) and of `related`, and to the changes of a commit (DSN-DVM-807), where the decision of an action on the branch is also taken once for the commit instead of once per change. A single decision (`authorize`) is the same construction used once.

### DSN-DVM-807 — Branch-level permissions
- **Statement:** Actions MUST be authorized against the branch as a resource as well as the object (FR-VER-026). Principals MAY have broader rights on work branches they own than on `main`.
- **Rationale:** Safe experimentation.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM
- **Personas:** PER-BusinessAnalyst
- **Acceptance:**
  1. Given a user with write on their work branch only, when writing to `main`, then it is denied.
- **Verification:** SEC
- **Origin:** FR-VER-026
- **Phase note:** PH-4 step 4 (DEC-141 item 1; finding X-1 of `verify/reports/ph4-4/README.md`): the start of a workflow is decided for the workflow. `workflow.start` stays a permission of the branch (STD-ISA-005), and the policy a package ships for it names no workflow, so it granted the start of every workflow of the VAE. Where the grants are computed from the policy set, the kernel now decides a `start_workflow` request with the workflow named, in two ways. (1) The decision context carries `workflow`, the slug of the definition, and `workflow_package`, the package whose installation supplied the definition (absent for a definition the organisation wrote): a policy can permit the start of one workflow (DSN-DVM-802). (2) **The grant a package ships covers the workflows of that package**: a `Policy` object that an installation record of the protected line lists as supplied by a package permits `workflow.start` only for a definition the same package supplied; a policy no package supplied permits what its text says. A start that only policies of other packages permit is `IAM.DENIED`, no instance is created, and the denial record names those policies and the reason. No package changes its policies for this. A `grants` list narrows as before; without policy access (the conformance adapter, the `dev` preset with open access) nothing changes. `run.workflow` in logic is not concerned: it is authorized as `execute` on the definition (STD-ISA-056) with the origin of the logic. Shown by `crates/ubos-dvm/tests/workflow_start.rs` and the security table of `verify/ops/ph4-4/run.py`. That the standard decides a work permission on the branch alone is a clause finding for BPA 1.0.1.

### DSN-DVM-808 — Break-glass
- **Statement:** Break-glass access (AR-025) MUST be an explicit context flag granted by the host after step-up authentication, bounded in time, and it MUST force logging of every read and write in the session.
- **Rationale:** AR-025.
- **Priority:** Must · **Phase:** PH-5 · **Systems:** DVM, NOD
- **Personas:** PER-SecurityOfficer
- **Acceptance:**
  1. Given a break-glass session, when it reads 10 objects, then 10 read-log records exist.
- **Verification:** SEC
- **Origin:** AR-025, FR-IAM-024
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): the integration and identity edge (step 12 of UBS-PH-2 §11) is deferred.
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): the integration and identity edge beyond local sign-in is not needed by small packages.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): the integration and identity edge beyond local sign-in is not needed by the steps of UBS-PH-4 §11.

## Relations

### DSN-DVM-810 — Relation tuples from the model
- **Statement:** Authorization relations (FR-IAM-051) MUST be derived from declared relationships marked authorization-relevant (for example `fund.manager`, `contract.party`) and stored as tuples in `relationship_index`. No separate tuple store MUST exist.
- **Rationale:** One source of truth for relations.
- **Priority:** Must · **Phase:** PH-5 · **Systems:** DVM
- **Personas:** PER-SecurityOfficer
- **Acceptance:**
  1. Given a new manager assignment, when committed, then relation checks see it in the next process.
- **Verification:** CONF
- **Origin:** FR-IAM-051, FR-IAM-053
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): protection (step 8 of UBS-PH-2 §11) is deferred.
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): protection (relationship authorization, masking, encrypted fields and crypto-shredding, access logging) and the privacy scenarios are not needed by small packages.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): protection (relationship authorization, masking, encrypted fields and crypto-shredding, access logging) and the privacy scenarios are not needed by the steps of UBS-PH-4 §11.

### DSN-DVM-811 — Relation-based rules
- **Statement:** Policies MUST be able to use relation paths of bounded depth (default 4), for example `principal in resource.fund.team.members`. The engine MUST evaluate paths by index lookups at the process snapshot.
- **Rationale:** FR-IAM-052.
- **Priority:** Must · **Phase:** PH-5 · **Systems:** DVM
- **Personas:** PER-SecurityOfficer
- **Acceptance:**
  1. Given a 3-hop path, when evaluated for 10,000 objects in a list query, then latency meets NR-PERF-008.
- **Verification:** BENCH, CONF
- **Origin:** FR-IAM-052, NR-PERF-008
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): protection (step 8 of UBS-PH-2 §11) is deferred.
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): protection (relationship authorization, masking, encrypted fields and crypto-shredding, access logging) and the privacy scenarios are not needed by small packages.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): protection (relationship authorization, masking, encrypted fields and crypto-shredding, access logging) and the privacy scenarios are not needed by the steps of UBS-PH-4 §11.

### DSN-DVM-812 — Consistent relation checks
- **Statement:** Relation checks MUST use the same snapshot as the data being read (FR-IAM-053), so there is no "new enemy" window within one process.
- **Rationale:** FR-IAM-053.
- **Priority:** Must · **Phase:** PH-5 · **Systems:** DVM
- **Personas:** PER-SecurityOfficer
- **Acceptance:**
  1. Given a removal of a user from a team and a document added afterwards, when the user reads at the later snapshot, then access is denied.
- **Verification:** SIM, SEC
- **Origin:** FR-IAM-053
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): protection (step 8 of UBS-PH-2 §11) is deferred.
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): protection (relationship authorization, masking, encrypted fields and crypto-shredding, access logging) and the privacy scenarios are not needed by small packages.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): protection (relationship authorization, masking, encrypted fields and crypto-shredding, access logging) and the privacy scenarios are not needed by the steps of UBS-PH-4 §11.

### DSN-DVM-813 — Group expansion cache
- **Statement:** Group and role membership closures MUST be precomputed as a projection maintained in the flush, keyed by `(principal, cseq)`.
- **Rationale:** Fast checks for nested groups.
- **Priority:** Should · **Phase:** PH-5 · **Systems:** DVM
- **Personas:** PER-KernelEngineer
- **Acceptance:**
  1. Given 5-level nested groups, when checked, then membership is resolved with one lookup.
- **Verification:** BENCH, PROP
- **Origin:** FR-IAM-073, AR-016
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): the integration and identity edge (step 12 of UBS-PH-2 §11) is deferred.
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): protection (relationship authorization, masking, encrypted fields and crypto-shredding, access logging) and the privacy scenarios are not needed by small packages.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): protection (relationship authorization, masking, encrypted fields and crypto-shredding, access logging) and the privacy scenarios are not needed by the steps of UBS-PH-4 §11.

## Row filters and masking

### DSN-DVM-820 — Row filters by partial evaluation
- **Statement:** For list queries, the engine MUST partially evaluate the policy set with the resource unknown, producing a residual predicate over resource attributes and relations. The query planner MUST push the residual into index scans (FR-IAM-062, FR-QRY-012). Residuals it cannot push MUST be applied as a post-filter, with scan limits enforced.
- **Rationale:** Authorization inside queries, not after them.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM
- **Personas:** PER-SecurityOfficer
- **Acceptance:**
  1. Given a user who can see 1% of 1,000,000 objects, when listing, then the result contains only visible objects, and latency meets NR-PERF-008.
  2. Given random policies and data, when comparing the filtered list with per-object checks, then they are equal.
- **Verification:** PROP, BENCH, SEC
- **Origin:** FR-IAM-062, FR-QRY-012, NR-PERF-008
- **Phase note:** PH-1 step 13d (DEC-074): in PH-1 the policy set is applied to the candidate rows as a residual post-filter after the index scan, its cost bounded by the order-by pushdown; partial evaluation and residual predicates pushed into the scan are revisited when `cedar-policy`'s partial evaluation stabilises or the ENV-REF-SERVER run of VER-BENCH-2000 fails MET-PERF-016.
- **Phase note:** PH-3 part 7e (DEC-127 item 3): the option DEC-074 item 1 left open is taken in its smallest sound form, after the full-scale benchmark of part 7c missed MET-PERF-016 under policy access (`verify/reports/ph3-7c/README.md`). The rows of one class on one branch are decided **once per page** where no policy that can apply to them looks at the row, and **row by row** as before otherwise; the rows returned and the denials logged (one record per denied row, DSN-DVM-805) are the same in both cases. The crate's partial evaluation stays unused (still an experimental feature of `cedar-policy` 4.13, and with the resource unknown it leaves `resource in UBOS::Class::"…"`, the scope policies are written with, as a residual); instead `ubos-authz` analyses the compiled policy set (`Compiled::uniform`), which is partial evaluation with the resource unknown reduced to the one question it has to answer here. The argument: the entities of two rows of the same class on the same branch differ in their identifier and their attributes only — the type and the ancestors (the branch, the classes of the lineage, the VAE) are the same, as are the principal, the action, the context and every other entity of the decision. A policy reaches the identifier or the attributes of a row in three ways only: its scope compares `resource` with an entity of the row's type (`==`, `in`), its conditions name `resource`, or its conditions name an entity of a business class by a literal. A policy that does none of these evaluates alike for every row — satisfied, not satisfied or in error — so the decision and its determining policies are those of the first row. A policy that does one of them makes the class row-dependent unless its scope cannot match any row of the class on the branch (another action; `resource is` another type; `==` an entity of another type; `in` a class outside the lineage, another branch, or an object of another class), since a policy whose scope does not match is neither satisfied nor in error. Whatever the analysis does not recognise in a policy counts as looking at the row: when in doubt, row by row. A permit or a forbid alike can make a class row-dependent, and a page that is denied as a whole is decided once too, with a denial logged for every row. Residual predicates pushed into the index scan (the page a row policy denies entirely, `eq_denied`) remain open as in DEC-074. Verified by `a_page_decided_once_gives_the_rows_and_the_denials_of_the_rows_decided_one_by_one` in `crates/ubos-dvm/tests/policy_access.rs` (the engine setting `row_by_row` decides every row on its own for the comparison) and measured in `verify/reports/ph3-7e/README.md`.
- **Phase note:** PH-4 part 2d (DEC-138 item 4; the residual of DEC-074 and DEC-129 item 2): a **bounded push-down** of the row policy into the query, for the page a row policy refuses as a whole (`eq_denied`), which until now read the whole key range and decided every row of it. The analysis of part 7e is extended by one question: which attributes of the row the policies read (`Compiled::reads`). A policy that can apply to the rows of a class on a branch is taken to read attributes only when every `resource` of its conditions is the left side of `resource.a`, of `resource has a` or of `resource is T` (without `in`), its scope does not name an entity of the row's type and its conditions name no entity of a business class by a literal; any other policy, and whatever the analysis does not recognise, ends the push-down for the class. Two rows of a class on a branch that agree in the attributes read are decided alike, with the same determining policies (the argument of part 7e). The query is analysed too (`ubos_query::fixed`): when its `where` is a conjunction of `==` and `!=` between a member of `this` and a literal that is not null, every row it accepts has the literal of each `==` in that field, and the `where` raises no error on any row. **The rule:** when, for every class the query reads, each attribute the policies read is `class` or `branch`, or a field the entity model does not show (DSN-DVM-802; it is an attribute of no row), or a field of the type `text`, `enum` or `boolean` that the `where` fixes, the request is decided once on a row that carries the fixed values (`Prepared::decide_fixed`, the policy engine itself, DEC-021); if that decision is a denial for every class, the query reads no index row, fetches no object and decides no row, returns the empty page (or the empty groups) and logs one summary record (DSN-DVM-805). In every other case — a permitted decision, an attribute that is not fixed, `slug` or `state`, a field of another type, another form of `where`, a policy the analysis does not read — the query runs as before, row by row or once per page. **Results:** the rows, the cursor, the groups and `evaluated_at` are those of the decisions row by row, since each row the `where` accepts is denied and no other row is returned. Two things differ, both by this decision: the denials of the page are one summary record instead of one per row, and a page refused before the scan is not subject to the scan budget, so a query that ended in `QRY.SCAN_LIMIT` only because of rows the policy removes now returns its empty page. **Bound (what is not done):** the push-down removes a page as a whole and only through equalities of the query. It does not turn conditions of a policy into scan predicates: a query that does not fix what the policies read — a list of everything under `resource.owner == context.principal`, a membership `resource.readers.contains(context.principal)`, a range that only partly falls on denied values — is still filtered row by row after the scan, within the scan budget; acceptance criterion 1 in that general form stays open and moves to PH-5 by a decision if it is wanted. Verified by `a_page_refused_before_the_scan_is_the_page_of_the_rows_decided_one_by_one` and `the_push_down_refuses_a_page_only_where_the_query_fixes_what_the_policies_read` in `crates/ubos-dvm/tests/policy_access.rs` (ten policy shapes, eighteen forms of `where`, both scan paths, compared with the engine setting `row_by_row`) and measured in `verify/reports/ph4-2d/README.md`.
- **Phase note:** PH-4 part 2f (DEC-139 item 11): a sorted scan that is continued — the order-by pushdown of step 13d reads the index again from the last key when the rows read so far do not fill the page — logged the denials of its last segment only. The denial records of the rows read so far are now carried from one segment to the next with the rows that passed, so the log holds one record for every denied row the query read, as the same query without an order does; a row read at the key where a segment ends is decided once. Verified by `a_continued_sorted_scan_keeps_the_denial_records_of_every_segment` in `crates/ubos-dvm/tests/policy_access.rs`.

### DSN-DVM-821 — Field masking
- **Statement:** After authorization, results MUST be passed through a masking step driven by field classification and policy (FR-IAM-061): full, partial (declared pattern), hashed or removed. Masking MUST apply to reads, query results, diffs, explanations, events (FR-IAM-063) and exports.
- **Rationale:** FR-IAM-061, FR-IAM-063, FR-AUD-033.
- **Priority:** Must · **Phase:** PH-5 · **Systems:** DVM
- **Personas:** PER-SecurityOfficer
- **Acceptance:**
  1. Given a masked tax ID, when read through every output path, then the value never appears unmasked.
- **Verification:** SEC, CONF
- **Origin:** FR-IAM-061, FR-IAM-063, FR-AUD-033, AR-022
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): protection (step 8 of UBS-PH-2 §11) is deferred.
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): protection (relationship authorization, masking, encrypted fields and crypto-shredding, access logging) and the privacy scenarios are not needed by small packages.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): protection (relationship authorization, masking, encrypted fields and crypto-shredding, access logging) and the privacy scenarios are not needed by the steps of UBS-PH-4 §11.

### DSN-DVM-822 — Masked fields in expressions
- **Statement:** Filters and sorts on fields the caller cannot see MUST be rejected (`QRY.INVALID_QUERY`) rather than allowing inference by probing.
- **Rationale:** No side channels through queries.
- **Priority:** Must · **Phase:** PH-5 · **Systems:** DVM
- **Personas:** PER-SecurityOfficer
- **Acceptance:**
  1. Given a filter on a masked salary field, when submitted, then it is rejected.
- **Verification:** SEC
- **Origin:** FR-IAM-061
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): protection (step 8 of UBS-PH-2 §11) is deferred.
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): protection (relationship authorization, masking, encrypted fields and crypto-shredding, access logging) and the privacy scenarios are not needed by small packages.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): protection (relationship authorization, masking, encrypted fields and crypto-shredding, access logging) and the privacy scenarios are not needed by the steps of UBS-PH-4 §11.

### DSN-DVM-823 — Personal-data read logging
- **Statement:** Reads of fields classified as personal or sensitive by principals other than the subject MUST emit read-log records (FR-AUD-051, NR-PRIV-005), batched per process.
- **Rationale:** FR-AUD-051.
- **Priority:** Must · **Phase:** PH-5 · **Systems:** DVM, NOD
- **Personas:** PER-ComplianceOfficer
- **Acceptance:**
  1. Given a list query returning 50 personal records, when completed, then one batched read-log record lists 50 IDs.
- **Verification:** CONF
- **Origin:** FR-AUD-051, NR-PRIV-005
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): protection (step 8 of UBS-PH-2 §11) is deferred.
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): protection (relationship authorization, masking, encrypted fields and crypto-shredding, access logging) and the privacy scenarios are not needed by small packages.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): protection (relationship authorization, masking, encrypted fields and crypto-shredding, access logging) and the privacy scenarios are not needed by the steps of UBS-PH-4 §11.

### DSN-DVM-824 — Privacy by default
- **Statement:** New fields without an explicit classification MUST be classified `internal` by default; personal-data field types (name, email, tax ID) MUST default to `personal`.
- **Rationale:** NR-PRIV-006.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM
- **Personas:** PER-ComplianceOfficer
- **Acceptance:**
  1. Given a new email field without classification, when committed, then it is `personal`.
- **Verification:** CONF
- **Origin:** NR-PRIV-006, NR-PRIV-003, STD-FND-027
- **Phase note:** PH-1 step 19b (DEC-086): in PH-1 a field is classified by its declaration, else by the class `classification_default`, else `internal`; there are no personal-data field types in PH-1. Classifying the ontology `Person` name and email as `personal` comes with the PH-2 genesis upgrade.

## Field encryption and crypto-shredding

### DSN-DVM-830 — Per-subject field encryption
- **Statement:** Fields classified personal MUST be encrypted before hashing (STD-OBJ-010) with a per-subject data key (AES-256-GCM, key ID in the ciphertext envelope). Subject keys MUST be wrapped by the tenant key through the host key service (FR-IAM-092). The version stores ciphertext and a salted field commitment.
- **Rationale:** FR-PROOF-071, FR-PROOF-072.
- **Priority:** Must · **Phase:** PH-5 · **Systems:** DVM, NOD
- **Personas:** PER-ComplianceOfficer
- **Acceptance:**
  1. Given a personal field, when the stored version is inspected, then only ciphertext and a commitment are present.
- **Verification:** SEC, CONF
- **Origin:** FR-PROOF-071, FR-PROOF-072, FR-IAM-092, STD-OBJ-010, AR-020
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): protection (step 8 of UBS-PH-2 §11) is deferred.
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): protection (relationship authorization, masking, encrypted fields and crypto-shredding, access logging) and the privacy scenarios are not needed by small packages.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): protection (relationship authorization, masking, encrypted fields and crypto-shredding, access logging) and the privacy scenarios are not needed by the steps of UBS-PH-4 §11.

### DSN-DVM-831 — Erasure by key destruction
- **Statement:** Erasure of a subject MUST destroy the subject key through the host key service, after checking holds and retention (FR-PROOF-075, `AUD.LEGAL_HOLD_ACTIVE`). Afterwards, reads MUST return the erased marker (`PROOF.VALUE_ERASED`, STD-OBJ-011), and proofs MUST still verify.
- **Rationale:** FR-PROOF-073, NR-PRIV-001.
- **Priority:** Must · **Phase:** PH-5 · **Systems:** DVM, NOD
- **Personas:** PER-ComplianceOfficer
- **Acceptance:**
  1. Given an erased subject, when historical versions are read, then values are erased, and inclusion proofs of those versions verify.
  2. Given an active legal hold, when erasure is requested, then it is refused.
- **Verification:** SEC, CONF
- **Origin:** FR-PROOF-073, FR-PROOF-075, STD-OBJ-011, NR-PRIV-001
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): protection (relationship authorization, masking, encrypted fields and crypto-shredding, access logging) and the privacy scenarios are not needed by small packages.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): protection (relationship authorization, masking, encrypted fields and crypto-shredding, access logging) and the privacy scenarios are not needed by the steps of UBS-PH-4 §11.

### DSN-DVM-832 — Backups honour erasure
- **Statement:** Subject keys MUST NOT be stored in business backups; they MUST live in the key service, whose own backups apply a tombstone list on restore (FR-PROOF-074).
- **Rationale:** Erasure survives restores.
- **Priority:** Must · **Phase:** PH-5 · **Systems:** DVM, NOD
- **Personas:** PER-ComplianceOfficer
- **Acceptance:**
  1. Given a restore from a backup older than an erasure, when reading, then the subject's values are still erased.
- **Verification:** FAULT, SEC
- **Origin:** FR-PROOF-074
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): protection (relationship authorization, masking, encrypted fields and crypto-shredding, access logging) and the privacy scenarios are not needed by small packages.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): protection (relationship authorization, masking, encrypted fields and crypto-shredding, access logging) and the privacy scenarios are not needed by the steps of UBS-PH-4 §11.

### DSN-DVM-833 — Equality lookups on encrypted keys
- **Statement:** Fields used as keys MAY carry a deterministic HMAC lookup token (STD-OBJ-012, AR-021) with a per-tenant key. Tokens MUST be dropped on erasure.
- **Rationale:** Lookups without exposing values.
- **Priority:** Must · **Phase:** PH-5 · **Systems:** DVM
- **Personas:** PER-KernelEngineer
- **Acceptance:**
  1. Given an encrypted email key, when looked up by value, then the object is found; after erasure it is not.
- **Verification:** CONF, SEC
- **Origin:** STD-OBJ-012, AR-021
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): not built in steps 0–6 and not needed by the trimmed step 7 or by the leave-request system (steps 21–23).
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): protection (relationship authorization, masking, encrypted fields and crypto-shredding, access logging) and the privacy scenarios are not needed by small packages.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): protection (relationship authorization, masking, encrypted fields and crypto-shredding, access logging) and the privacy scenarios are not needed by the steps of UBS-PH-4 §11.

### DSN-DVM-834 — Key unavailability
- **Statement:** When a key is temporarily unavailable, reads MUST fail with `IAM.KEY_UNAVAILABLE` (retryable), distinct from erased values.
- **Rationale:** Distinguish outage from erasure.
- **Priority:** Must · **Phase:** PH-5 · **Systems:** DVM
- **Personas:** PER-PlatformOperator
- **Acceptance:**
  1. Given the key service down, when reading an encrypted field, then `IAM.KEY_UNAVAILABLE` is returned.
- **Verification:** FAULT
- **Origin:** FR-IAM-093
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): the integration and identity edge (step 12 of UBS-PH-2 §11) is deferred.
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): protection (relationship authorization, masking, encrypted fields and crypto-shredding, access logging) and the privacy scenarios are not needed by small packages.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): protection (relationship authorization, masking, encrypted fields and crypto-shredding, access logging) and the privacy scenarios are not needed by the steps of UBS-PH-4 §11.

### DSN-DVM-835 — Content disposal
- **Statement:** Disposal of RawDocument content under retention (STD-PROOF-060) MUST delete chunks while keeping their IDs and a disposal certificate, so proofs over the IDs still verify.
- **Rationale:** FR-AUD-072.
- **Priority:** Must · **Phase:** PH-5 · **Systems:** DVM, NOD
- **Personas:** PER-ComplianceOfficer
- **Acceptance:**
  1. Given a disposed document, when its commit is verified, then verification succeeds, and the content read returns the disposal certificate.
- **Verification:** CONF
- **Origin:** FR-AUD-071, FR-AUD-072, STD-PROOF-060
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): protection (relationship authorization, masking, encrypted fields and crypto-shredding, access logging) and the privacy scenarios are not needed by small packages.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): protection (relationship authorization, masking, encrypted fields and crypto-shredding, access logging) and the privacy scenarios are not needed by the steps of UBS-PH-4 §11.

### DSN-DVM-836 — Rectification of personal data
- **Statement:** Rectifying personal data MUST create a new version with a reason code `rectification`; earlier versions stay in history encrypted with the subject key, marked "rectified" so that business reads, exports and model calls use the rectified value, while audit reads with the audit right can see the history (CR-GDPR-003).
- **Rationale:** Rectification without destroying the audit trail.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM
- **Personas:** PER-ComplianceOfficer
- **Acceptance:**
  1. Given a rectified address, when exported for the subject, then only the rectified value appears; an auditor with the audit right sees both versions.
- **Verification:** CONF, SEC
- **Origin:** CR-GDPR-003, FR-PROOF-071
- **Phase note:** PH-1 step 19b (DEC-086): in PH-1 a rectification is a new version whose commit carries the reason `rectification`; reads use the rectified value and the audit trail keeps both values. Encrypting the earlier versions with the subject key follows DSN-DVM-830 in PH-2.

### DSN-DVM-837 — Subject access export
- **Statement:** The DVM MUST produce a subject export: all objects, versions and ledger entries linked to a subject through declared subject relations, in JSON with a manifest, within NR-PRIV-002 after approval (CR-CCPA-001, CR-GDPR-002). The export MUST exclude other subjects' personal data by masking.
- **Rationale:** CR-CCPA-001, CR-GDPR-002, NR-PRIV-002.
- **Priority:** Must · **Phase:** PH-5 · **Systems:** DVM, NOD
- **Personas:** PER-ComplianceOfficer
- **Acceptance:**
  1. Given an investor linked to 3 funds and 200 transactions, when exported, then all linked records are present, and co-investors' personal fields are masked.
- **Verification:** CONF, SEC
- **Origin:** CR-CCPA-001, CR-GDPR-002, NR-PRIV-002
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): not built in steps 0–6 and not needed by the trimmed step 7 or by the leave-request system (steps 21–23).
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): protection (relationship authorization, masking, encrypted fields and crypto-shredding, access logging) and the privacy scenarios are not needed by small packages.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): protection (relationship authorization, masking, encrypted fields and crypto-shredding, access logging) and the privacy scenarios are not needed by the steps of UBS-PH-4 §11.

## Access analysis

### DSN-DVM-840 — Who-can and what-can
- **Statement:** The engine MUST answer "who can do action A on resource R" and "what can principal P do" (FR-IAM-081) by combining policy analysis with the relation and membership projections.
- **Rationale:** FR-IAM-081.
- **Priority:** Must · **Phase:** PH-5 · **Systems:** DVM
- **Personas:** PER-SecurityOfficer
- **Acceptance:**
  1. Given a fixture tenant, when who-can is asked for approving payments, then the answer equals the brute-force evaluation.
- **Verification:** PROP
- **Origin:** FR-IAM-081
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): the integration and identity edge (step 12 of UBS-PH-2 §11) is deferred.
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): the integration and identity edge beyond local sign-in is not needed by small packages.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): the integration and identity edge beyond local sign-in is not needed by the steps of UBS-PH-4 §11.

### DSN-DVM-841 — Policy change impact
- **Statement:** Before a policy change is merged, the engine MUST report principals gaining or losing access per action class, computed by differential analysis of old and new policy sets.
- **Rationale:** Safe policy change.
- **Priority:** Should · **Phase:** PH-5 · **Systems:** DVM
- **Personas:** PER-SecurityOfficer
- **Acceptance:**
  1. Given a policy that widens export rights, when previewed, then the new exporters are listed.
- **Verification:** CONF
- **Origin:** FR-IAM-044, FR-IAM-082
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): the integration and identity edge (step 12 of UBS-PH-2 §11) is deferred.
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): the integration and identity edge beyond local sign-in is not needed by small packages.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): the integration and identity edge beyond local sign-in is not needed by the steps of UBS-PH-4 §11.

### DSN-DVM-842 — Unused permission detection
- **Statement:** The DVM MUST maintain per-principal, per-action last-use counters from decision logs to support unused-permission reports (FR-IAM-083).
- **Rationale:** Least privilege over time.
- **Priority:** Should · **Phase:** PH-5 · **Systems:** DVM, NOD
- **Personas:** PER-SecurityOfficer
- **Acceptance:**
  1. Given a role unused for 90 days, when reported, then it appears.
- **Verification:** CONF
- **Origin:** FR-IAM-083
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): the integration and identity edge beyond local sign-in is not needed by small packages.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): the integration and identity edge beyond local sign-in is not needed by the steps of UBS-PH-4 §11.

## Query planner and execution

### DSN-DVM-901 — Query pipeline
- **Statement:** `ubos-query` MUST process a query (STD-EXPR-010) in these steps:
  1. parse and type-check against the effective definitions;
  2. resolve the snapshot and valid time;
  3. add the authorization residual (DSN-DVM-820);
  4. plan: choose indexes (kernel indexes, declared projections, subtree index), join order for traversals, and sort strategy;
  5. execute with scan limits (`QRY.SCAN_LIMIT`);
  6. mask;
  7. page with a snapshot cursor.
- **Rationale:** FR-QRY-011, FR-QRY-013, FR-QRY-014.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM
- **Personas:** PER-KernelEngineer
- **Acceptance:**
  1. Given the query vectors, when executed, then results equal the vectors.
- **Verification:** CONF
- **Origin:** FR-QRY-011, FR-QRY-013, FR-QRY-014, STD-EXPR-010, STD-EXPR-011, FR-VER-102

### DSN-DVM-902 — Declared indexes
- **Statement:** Classes MAY declare field indexes (FR-ANL-014). The DVM MUST maintain them in a generic `field_index` table `(tenant, branch, class_ord, field id, value key, object, cseq_from, cseq_to)` in the flush, with value keys encoded order-preserving per type. Business classes MUST NOT create DDL (AR-018).
- **Rationale:** Indexed queries without per-class tables.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM
- **Personas:** PER-BusinessArchitect
- **Acceptance:**
  1. Given an indexed field and 1,000,000 objects, when querying by equality and range, then latency meets NR-PERF-008.
- **Verification:** BENCH
- **Origin:** FR-ANL-014, AR-018, NR-PERF-008

### DSN-DVM-903 — Scan limits
- **Statement:** Every query MUST have a scan budget from its profile. Queries without a usable index whose estimated scan exceeds the budget MUST fail at planning with `QRY.SCAN_LIMIT` and a suggested index.
- **Rationale:** FR-QRY-014, NR-PERF-022.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM
- **Personas:** PER-LogicDeveloper
- **Acceptance:**
  1. Given an unindexed filter over 1,000,000 objects, when planned, then it fails with a suggestion.
- **Verification:** CONF
- **Origin:** FR-QRY-014, NR-PERF-022

### DSN-DVM-904 — Same semantics in logic
- **Statement:** `search.query` from logic and queries from the host API MUST use the same planner and executor (FR-QRY-015).
- **Rationale:** One semantics.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM
- **Personas:** PER-LogicDeveloper
- **Acceptance:**
  1. Given a query run from a script and from the API, when compared, then results are identical.
- **Verification:** CONF
- **Origin:** FR-QRY-015, STD-ISA-080

### DSN-DVM-905 — Aggregates
- **Statement:** `search.aggregate` MUST support count, sum, min, max, avg (decimal) and group-by. It MUST use projections when a matching one exists. Money sums MUST group by currency (FR-QRY-042).
- **Rationale:** FR-QRY-041, FR-QRY-042.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM
- **Personas:** PER-DataAnalyst
- **Acceptance:**
  1. Given mixed-currency amounts, when summed, then one sum per currency is returned.
- **Verification:** CONF
- **Origin:** FR-QRY-041, FR-QRY-042, STD-ISA-081

### DSN-DVM-906 — Traversals
- **Statement:** `search.traverse` MUST walk relationships with a declared maximum depth and fan-out limit, at consistent temporal coordinates, with authorization per hop.
- **Rationale:** FR-MODEL-065.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM
- **Personas:** PER-DataAnalyst
- **Acceptance:**
  1. Given an ownership graph with cycles, when traversed to depth 5, then each node appears once, and invisible nodes are omitted.
- **Verification:** CONF, SEC
- **Origin:** FR-MODEL-065, STD-ISA-082

### DSN-DVM-907 — Change and transition queries
- **Statement:** The DVM MUST answer change queries ("objects of class C changed between commits X and Y") from the diff engine and transition queries ("objects that entered state S between t1 and t2") from lifecycle history (FR-QRY-051, FR-QRY-052).
- **Rationale:** Incremental consumers and operations reporting.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM
- **Personas:** PER-IsvDeveloper
- **Acceptance:**
  1. Given 100 transitions in a period, when queried, then all are returned with times.
- **Verification:** CONF
- **Origin:** FR-QRY-051, FR-QRY-052

### DSN-DVM-908 — Snapshot cursors
- **Statement:** Cursors MUST encode `(query hash, snapshot map, asof, last sort key, per-level positions)` and be HMAC-signed with a tenant key. Pages MUST be stable across concurrent commits (FR-QRY-071), with a total order that breaks ties by object ID (FR-QRY-072). Expired cursors MUST fail with `INT.CURSOR_EXPIRED`.
- **Rationale:** Consistent paging.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM
- **Personas:** PER-IsvDeveloper
- **Acceptance:**
  1. Given commits during paging, when all pages are read, then no item is duplicated or missing relative to the snapshot.
  2. Given a tampered cursor, when used, then it is rejected.
- **Verification:** PROP, SEC
- **Origin:** FR-QRY-071, FR-QRY-072

### DSN-DVM-909 — Saved queries
- **Statement:** Saved queries (FR-QRY-061) MUST be Definition objects with parameters, reusable by lists, reports, inboxes, agents and exports (FR-QRY-062).
- **Rationale:** One definition, many surfaces.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM
- **Personas:** PER-BusinessAnalyst
- **Acceptance:**
  1. Given a saved query, when used in a list and in an export, then both return the same rows.
- **Verification:** CONF
- **Origin:** FR-QRY-061, FR-QRY-062

### DSN-DVM-910 — Text and vector search hooks
- **Statement:** `search.text` and `search.vector` MUST be implemented by calling host index services (NOD or BRG adapters) with the authorization residual and classification constraints, and MUST re-check every returned hit against the snapshot and authorization before returning it (FR-QRY-022, FR-QRY-033).
- **Rationale:** External indexes never widen access.
- **Priority:** Must · **Phase:** PH-5 · **Systems:** DVM, NOD
- **Personas:** PER-SecurityOfficer
- **Acceptance:**
  1. Given a stale text index containing a revoked document, when searched, then the hit is dropped.
- **Verification:** SEC, CONF
- **Origin:** FR-QRY-021, FR-QRY-022, FR-QRY-031, FR-QRY-032, FR-QRY-033, STD-ISA-083, STD-ISA-084
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): notifications, files, search and reports (step 13 of UBS-PH-2 §11) are deferred.
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): notifications, files and search (with saved queries, aggregation and reports) are not needed by small packages.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): notifications, files and search (with saved queries, aggregation and reports) are not needed by the `rooms` Buk or the other steps of UBS-PH-4 §11.

## View resolution

### DSN-DVM-920 — View payloads
- **Statement:** View resolution (STD-CLS-023) MUST select the most specific view for the class and context (FR-UX-015), generate a default view when none exists (FR-UX-012), and return a payload with the data, field states (hidden, read-only, required from sheets and permissions) and available actions (DSN-DVM-732).
- **Phase note:** PH-3 part 7d (DEC-130): the resolution follows STD-CLS-023 as BPA 1.0 states it (DEC-095 item 5). The variants of a view are those of its declaration `{mode, view, variants: [{device, role, locale, view}]}`: the variant whose keys all match the context and that has the most keys wins, the first declared on a tie. The views of a class are those of its declaration and those the extensions of that class add or override, in extension order. A declared view that does not resolve to an object below `ViewAsset` fails with `MODEL.REFERENCE_INVALID`. The view payload is built on this resolution, and the adapter operation `resolve_view {branch, object_id or class, mode, ctx}` (STD-CONF-005) answers with it alone — the declared view with its object and variant, or the generated view with the fields in the order of their declaration, the ports available in the state and the state — so VER-CONF-0770…0776 run in memory and on PostgreSQL. The payload keeps its own mode names (`detail`, `form`, `list`); the adapter operation takes the six modes of the clause.
- **Phase note:** PH-4 part 2b (DEC-138 item 5): the view payload takes the six modes of the clause and no other name, which replaces the last sentence of the note of part 7d: a declared view of a class for the mode `view`, `edit`, `create`, `list`, `card` or `print` is now the view of the payload of that mode. The fields of the payload come in the order of their declaration, the same order as the generated view of `resolve_view`, and are read-only in the display modes; whether the principal may write is stated by `permissions` and by the field states of the modes `edit` and `create`.
- **Rationale:** FR-UX-011, FR-UX-013.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM, WSP
- **Personas:** PER-BusinessUser
- **Acceptance:**
  1. Given a user without edit rights, when resolving a form, then all fields are read-only in the payload.
  2. Given a detail view, when resolved, then latency meets NR-PERF-014.
- **Verification:** CONF, BENCH
- **Origin:** FR-UX-011, FR-UX-012, FR-UX-013, FR-UX-015, FR-MODEL-036, STD-CLS-023, NR-PERF-014

### DSN-DVM-921 — Live validation payloads
- **Statement:** Form payloads MUST support incremental validation: given staged edits, the DVM returns violations and recomputed field states without a flush (FR-UX-031, DSN-DVM-709).
- **Rationale:** FR-UX-031.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM, WSP
- **Personas:** PER-BusinessUser
- **Acceptance:**
  1. Given an edit that makes a field required, when validated, then the payload marks it required.
- **Verification:** CONF
- **Origin:** FR-UX-031, FR-RULE-035

### DSN-DVM-922 — View determinism
- **Statement:** For a snapshot, principal and view version, the payload MUST be deterministic, so renderings are reproducible (NR-DET-004).
- **Rationale:** Evidence of what a user saw.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM
- **Personas:** PER-InternalAuditor
- **Acceptance:**
  1. Given the same inputs twice, when resolved, then payloads are byte-identical.
- **Verification:** CONF
- **Origin:** NR-DET-004

### DSN-DVM-923 — Subscriptions support
- **Statement:** The DVM MUST expose, per commit, the set of changed objects and affected saved-query predicates, so the host can push updates to subscribed views (NR-PERF-015).
- **Rationale:** Live UIs without polling.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM, NOD
- **Personas:** PER-BusinessUser
- **Acceptance:**
  1. Given a subscribed list, when a matching object changes, then the host is notified within NR-PERF-015.
- **Verification:** BENCH
- **Origin:** NR-PERF-015, FR-UX-032

## Proofs

### DSN-DVM-930 — State root per commit
- **Statement:** Each commit MUST carry the state root of its effective branch state (STD-PROOF-003), computed by DSN-DVM-007. Roots MUST be history-independent (STD-PROOF-002): the same state yields the same root regardless of the operation order.
- **Rationale:** FR-PROOF-031, NR-DET-003.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM
- **Personas:** PER-InternalAuditor
- **Acceptance:**
  1. Given 1,000 random permutations of the same set of inserts, when roots are computed, then they are equal.
- **Verification:** PROP, CONF
- **Origin:** FR-PROOF-031, STD-PROOF-001, STD-PROOF-002, STD-PROOF-003, NR-DET-003

### DSN-DVM-931 — Inclusion proofs
- **Statement:** `prove_inclusion(commit, key)` MUST return an `InclusionProof` (STD-PROOF-020) with the path of tree nodes; `verify_inclusion` MUST be a standalone function in `ubos-proof` with no storage dependency, compilable to WASM.
- **Rationale:** FR-PROOF-032, FR-PROOF-061.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM
- **Personas:** PER-RegulatorExaminer
- **Acceptance:**
  1. Given proofs for 10,000 random keys, when verified by the standalone verifier, then all verify, and any single-bit change fails.
- **Verification:** CONF, PROP
- **Origin:** FR-PROOF-032, FR-PROOF-061, STD-PROOF-020
- **Phase note:** PH-1 step 6a (DEC-059) implements `inclusion_proof` and `verify_inclusion` in `ubos-proof` (dependencies `ubos-tree`, `ubos-crypto` only, no store); the store-reading `prove` of the adapter follows in part 6b.

### DSN-DVM-932 — Non-inclusion proofs
- **Statement:** For absent keys the DVM MUST return a proof of the two neighbouring keys, showing absence at the commit.
- **Rationale:** Prove that something did not exist.
- **Priority:** Should · **Phase:** PH-5 · **Systems:** DVM
- **Personas:** PER-RegulatorExaminer
- **Acceptance:**
  1. Given an absent key, when proven, then the verifier confirms absence.
- **Verification:** CONF
- **Origin:** STD-PROOF-020
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): not built in steps 0–6 and not needed by the trimmed step 7 or by the leave-request system (steps 21–23).
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): the CPA audit drill with anchoring, evidence packs, the open verifier, legal holds, retention and WORM is deferred.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): the CPA audit drill with anchoring, evidence packs, the open verifier, legal holds, retention and WORM is not needed by the steps of UBS-PH-4 §11.

### DSN-DVM-933 — Consistency proofs
- **Statement:** `prove_consistency(commit A, commit B)` MUST show that A is an ancestor of B on the first-parent chain by providing the chain of commit headers (STD-PROOF-021), compressed by skip links stored every 2^k commits.
- **Rationale:** FR-PROOF-033.
- **Priority:** Must · **Phase:** PH-5 · **Systems:** DVM
- **Personas:** PER-RegulatorExaminer
- **Acceptance:**
  1. Given commits 1,000,000 apart, when proven, then the proof has O(log n) headers and verifies.
- **Verification:** CONF, BENCH
- **Origin:** FR-PROOF-033, STD-PROOF-021
- **Phase note:** BPA 1.0-rc1 (STD-PROOF-021) carries the plain first-parent chain; PH-1 step 6a (DEC-059) implements its verification (`verify_consistency` in `ubos-proof`) and part 6b the proof from the store. The skip links of this item stay in PH-2.
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): protection (step 8 of UBS-PH-2 §11) is deferred.
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): the CPA audit drill with anchoring, evidence packs, the open verifier, legal holds, retention and WORM is deferred.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): the CPA audit drill with anchoring, evidence packs, the open verifier, legal holds, retention and WORM is not needed by the steps of UBS-PH-4 §11.

### DSN-DVM-934 — Tenant root
- **Statement:** The DVM MUST compute a tenant root (STD-PROOF-030) over the heads of all VAEs and protected branches of a tenant, on request and at the anchoring cadence, for NTY to anchor.
- **Rationale:** FR-PROOF-034.
- **Priority:** Must · **Phase:** PH-5 · **Systems:** DVM, NTY
- **Personas:** PER-InternalAuditor
- **Acceptance:**
  1. Given a tenant root and a commit on a protected branch, when proven, then a path from the commit to the tenant root verifies.
- **Verification:** CONF
- **Origin:** FR-PROOF-034, STD-PROOF-030
- **Phase note:** The tenant root of BPA 1.0-rc1 (STD-PROOF-030) over the heads of the active main, release and overlay branches of one VAE is implemented in PH-1 step 6b (DEC-059, `tenant_root`, node-signed); the roots over all VAEs of a tenant, the anchoring cadence and NTY stay in PH-3.
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): the CPA audit drill with anchoring, evidence packs, the open verifier, legal holds, retention and WORM is deferred.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): the CPA audit drill with anchoring, evidence packs, the open verifier, legal holds, retention and WORM is not needed by the steps of UBS-PH-4 §11.

### DSN-DVM-935 — Anchor receipts
- **Statement:** The DVM MUST store anchor receipts (STD-PROOF-040) delivered by NTY and link them to the tenant roots they cover, so proofs can include the receipt.
- **Rationale:** FR-PROOF-041, FR-PROOF-042.
- **Priority:** Must · **Phase:** PH-5 · **Systems:** DVM, NTY
- **Personas:** PER-RegulatorExaminer
- **Acceptance:**
  1. Given an anchored commit, when a proof is exported, then it includes the receipt, and the verifier checks it.
- **Verification:** CONF
- **Origin:** FR-PROOF-041, FR-PROOF-042, STD-PROOF-040
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): the CPA audit drill with anchoring, evidence packs, the open verifier, legal holds, retention and WORM is deferred.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): the CPA audit drill with anchoring, evidence packs, the open verifier, legal holds, retention and WORM is not needed by the steps of UBS-PH-4 §11.

### DSN-DVM-936 — Verification on receipt
- **Statement:** Every commit received from another node or device (sync, import, federation) MUST be verified before acceptance: IDs, signatures, state root recomputation over transferred nodes (FR-PROOF-023). Failures MUST reject the transfer with `SYNC.INTEGRITY_FAILURE`.
- **Rationale:** FR-PROOF-023.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM
- **Personas:** PER-SecurityOfficer
- **Acceptance:**
  1. Given a transfer with one tampered node, when received, then it is rejected, and nothing is applied.
- **Verification:** SEC, CONF
- **Origin:** FR-PROOF-023, STD-SYNC-003

### DSN-DVM-937 — Node co-signature
- **Statement:** The host MAY add a node co-signature to commits (FR-PROOF-022) through DSN-DVM-522.
- **Rationale:** Evidence of which node accepted a commit.
- **Priority:** Should · **Phase:** PH-2 · **Systems:** DVM, NOD
- **Personas:** PER-SecurityOfficer
- **Acceptance:**
  1. Given co-signing enabled, when a commit is verified, then both author and node signatures verify.
- **Verification:** CONF
- **Origin:** FR-PROOF-022
- **Phase note:** Brought forward to PH-1 by DEC-059 (step 6a) as the signature every commit record of the conformance adapter carries: the version layer signs the commit ID with the node key of the store's node record at flush (STD-PROOF-011). Author signatures and the separate signature table of DSN-DVM-522 keep their phases.

### DSN-DVM-938 — Verification reports
- **Statement:** The verifier MUST produce a structured report (FR-PROOF-062): each check, pass or fail, and for failures the exact object and reason in plain language.
- **Rationale:** Auditors understand the result.
- **Priority:** Must · **Phase:** PH-5 · **Systems:** DVM
- **Personas:** PER-RegulatorExaminer
- **Acceptance:**
  1. Given an evidence pack with an invalid signature, when verified, then the report names the commit and signer.
- **Verification:** CONF, USE
- **Origin:** FR-PROOF-062
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): protection (step 8 of UBS-PH-2 §11) is deferred.
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): the CPA audit drill with anchoring, evidence packs, the open verifier, legal holds, retention and WORM is deferred.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): the CPA audit drill with anchoring, evidence packs, the open verifier, legal holds, retention and WORM is not needed by the steps of UBS-PH-4 §11.

## Evidence packs, redaction and seals

### DSN-DVM-940 — Evidence pack builder
- **Statement:** The DVM MUST build evidence packs (STD-PROOF-050) scoped by a query and temporal coordinates (FR-PROOF-052), including objects, versions, commits, signatures, inclusion and consistency proofs, rule bindings, journals (optional) and anchor receipts, with an `EvidenceManifest`.
- **Rationale:** FR-PROOF-051, FR-PROOF-052.
- **Priority:** Must · **Phase:** PH-5 · **Systems:** DVM
- **Personas:** PER-InternalAuditor
- **Acceptance:**
  1. Given a pack for "all NAVs of fund F in Q1", when verified offline, then every item verifies.
- **Verification:** CONF
- **Origin:** FR-PROOF-051, FR-PROOF-052, STD-PROOF-050
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): protection (step 8 of UBS-PH-2 §11) is deferred.
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): the CPA audit drill with anchoring, evidence packs, the open verifier, legal holds, retention and WORM is deferred.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): the CPA audit drill with anchoring, evidence packs, the open verifier, legal holds, retention and WORM is not needed by the steps of UBS-PH-4 §11.

### DSN-DVM-941 — Reproducible packs
- **Statement:** Building the same pack twice from the same inputs MUST produce byte-identical archives (sorted entries, fixed timestamps from the snapshot).
- **Rationale:** FR-PROOF-054.
- **Priority:** Must · **Phase:** PH-5 · **Systems:** DVM
- **Personas:** PER-RegulatorExaminer
- **Acceptance:**
  1. Given two builds, when hashed, then the hashes are equal.
- **Verification:** CONF
- **Origin:** FR-PROOF-054
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): protection (step 8 of UBS-PH-2 §11) is deferred.
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): the CPA audit drill with anchoring, evidence packs, the open verifier, legal holds, retention and WORM is deferred.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): the CPA audit drill with anchoring, evidence packs, the open verifier, legal holds, retention and WORM is not needed by the steps of UBS-PH-4 §11.

### DSN-DVM-942 — Provable redaction
- **Statement:** Redaction (STD-PROOF-051) MUST replace field values with their commitments so that the version ID still verifies, and MUST record the redaction reason in the manifest.
- **Rationale:** FR-PROOF-053.
- **Priority:** Must · **Phase:** PH-5 · **Systems:** DVM
- **Personas:** PER-ComplianceOfficer
- **Acceptance:**
  1. Given a pack with redacted personal fields, when verified, then verification succeeds, and redacted values are absent.
- **Verification:** CONF, SEC
- **Origin:** FR-PROOF-053, STD-PROOF-051
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): protection (step 8 of UBS-PH-2 §11) is deferred.
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): the CPA audit drill with anchoring, evidence packs, the open verifier, legal holds, retention and WORM is deferred.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): the CPA audit drill with anchoring, evidence packs, the open verifier, legal holds, retention and WORM is not needed by the steps of UBS-PH-4 §11.

### DSN-DVM-943 — Document seals
- **Statement:** A seal (STD-PROOF-055) MUST bind a rendered document's hash to the source commit, the view version and the signer, stored as a `Seal` object.
- **Rationale:** Rendered outputs are provable.
- **Priority:** Must · **Phase:** PH-5 · **Systems:** DVM
- **Personas:** PER-ContractManager
- **Acceptance:**
  1. Given a sealed PDF, when verified, then the seal links it to the commit, and a modified PDF fails.
- **Verification:** CONF
- **Origin:** STD-PROOF-055
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): not built in steps 0–6 and not needed by the trimmed step 7 or by the leave-request system (steps 21–23).
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): the CPA audit drill with anchoring, evidence packs, the open verifier, legal holds, retention and WORM is deferred.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): the CPA audit drill with anchoring, evidence packs, the open verifier, legal holds, retention and WORM is not needed by the steps of UBS-PH-4 §11.

### DSN-DVM-944 — Export logging
- **Statement:** Every evidence pack or export MUST be logged with the requester, scope and manifest hash (FR-AUD-052).
- **Rationale:** FR-AUD-052.
- **Priority:** Must · **Phase:** PH-5 · **Systems:** DVM, NOD
- **Personas:** PER-ComplianceOfficer
- **Acceptance:**
  1. Given an export, when the audit log is read, then the record includes the manifest hash.
- **Verification:** CONF
- **Origin:** FR-AUD-052
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): protection (step 8 of UBS-PH-2 §11) is deferred.
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): protection (relationship authorization, masking, encrypted fields and crypto-shredding, access logging) and the privacy scenarios are not needed by small packages.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): protection (relationship authorization, masking, encrypted fields and crypto-shredding, access logging) and the privacy scenarios are not needed by the steps of UBS-PH-4 §11.

## Export, import and sync structures

### DSN-DVM-950 — Portable archive export
- **Statement:** The DVM MUST export a VAE, branch or history range in the portable archive format (STD-PROOF-070): content-addressed chunks, tree nodes, commits and signatures, in a streaming form that needs memory independent of the archive size.
- **Rationale:** NR-PORT-003, NR-PORT-004, NR-COMPAT-003.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM
- **Personas:** PER-TenantAdministrator
- **Acceptance:**
  1. Given a 100 GB VAE, when exported, then memory stays under 512 MB, and the archive verifies.
- **Verification:** BENCH, CONF
- **Origin:** NR-PORT-003, NR-PORT-004, NR-COMPAT-003, STD-PROOF-070
- **Phase note:** PH-1 step 6b (DEC-059) exports a whole VAE as one JSON document of format `ubos.archive.v1` from `ubos-version` (every commit with its state, versions, entries, chunks, branches, tags, DID documents, signed manifest); the streaming form and the branch and history-range selections follow with the host of step 7 and the benchmark of acceptance 1 on ENV-REF-SERVER.

### DSN-DVM-951 — Import with verification
- **Statement:** Import MUST verify every item (DSN-DVM-936), rebuild kernel indexes and projections, and produce the same roots. Re-import of the same archive MUST be idempotent.
- **Rationale:** Any conformant kernel can hold the data (NR-DET-002).
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM
- **Personas:** PER-ThirdPartyImplementer
- **Acceptance:**
  1. Given an archive exported from one PostgreSQL VAE, when imported into another PostgreSQL VAE, then all roots are equal, and queries give identical results.
  2. Given the SQLite adapter (PH-4, DEC-024), when the same archive is imported into SQLite, then roots and query results are equal.
- **Verification:** CONF
- **Origin:** NR-PORT-003, NR-DET-002, FR-MIG-013
- **Phase note:** PH-1 step 6b (DEC-059): the import verifies the archive with the storage-free checks of `ubos-proof`, loads the commits in parent order through the kernel flush (indexes rebuilt from the write sets, DEC-053) and recomputes every state root and head root; it imports into an empty store, so re-import is rejected rather than idempotent until the sync structures of PH-4 (acceptance 1 is the round trip of part 6c, EXIT-1-12).

### DSN-DVM-952 — Sync data structures
- **Statement:** The DVM MUST provide the data structures of the sync protocol (STD-SYNC-001…004): scope evaluation to a set of keys, have/want computation by tree comparison, packing of missing nodes and commits, and integration of device branches by merge.
- **Rationale:** FR-SYNC-011, FR-SYNC-021, FR-SYNC-022.
- **Priority:** Must · **Phase:** PH-5 · **Systems:** DVM
- **Personas:** PER-FieldWorker
- **Acceptance:**
  1. Given a device offline for a week with 100 local changes and 10,000 server changes, when synced, then transferred bytes meet NR-PERF-018, and both sides converge.
- **Verification:** SIM, BENCH
- **Origin:** FR-SYNC-011, FR-SYNC-021, FR-SYNC-022, STD-SYNC-001, STD-SYNC-002, STD-SYNC-003, STD-SYNC-004, NR-PERF-018
- **Phase note:** moved to PH-4 by DEC-024 (SQLite, Box, devices and sync).
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): SQLite, Box, the desktop and mobile apps and device sync are not needed by the steps of UBS-PH-4 §11.

### DSN-DVM-953 — Sync conflict handling
- **Statement:** Integrating device branches MUST use the merge engine; ledger entries MUST be appended with their original valid time (FR-SYNC-032); rejected changes MUST be returned to the device as rejection records (FR-SYNC-033) with attributed resolutions (FR-SYNC-034).
- **Rationale:** Offline work is merged, not overwritten.
- **Priority:** Must · **Phase:** PH-5 · **Systems:** DVM
- **Personas:** PER-FieldWorker
- **Acceptance:**
  1. Given a device change that violates a new server rule, when synced, then the device receives a rejection record with the reason.
- **Verification:** SIM, CONF
- **Origin:** FR-SYNC-031, FR-SYNC-032, FR-SYNC-033, FR-SYNC-034
- **Phase note:** moved to PH-4 by DEC-024 (SQLite, Box, devices and sync).
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): SQLite, Box, the desktop and mobile apps and device sync are not needed by the steps of UBS-PH-4 §11.

### DSN-DVM-954 — Scope reduction and wipe
- **Statement:** When a device's scope shrinks (STD-SYNC-005), the DVM on the device MUST delete data outside the new scope, including chunks and index rows, and report completion.
- **Rationale:** FR-SYNC-042.
- **Priority:** Must · **Phase:** PH-5 · **Systems:** DVM
- **Personas:** PER-SecurityOfficer
- **Acceptance:**
  1. Given a scope reduction, when applied, then no out-of-scope record remains in the device store.
- **Verification:** SEC
- **Origin:** FR-SYNC-042, STD-SYNC-005
- **Phase note:** moved to PH-4 by DEC-024 (SQLite, Box, devices and sync).
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): SQLite, Box, the desktop and mobile apps and device sync are not needed by the steps of UBS-PH-4 §11.

### DSN-DVM-955 — Shared BPU structures
- **Statement:** The DVM MUST support shared objects replicated between VAEs (STD-SYNC-011): proposals, multi-party signatures and party-appended ledger entries, verified by the rules of the share.
- **Rationale:** FR-SYNC-071…075.
- **Priority:** Must · **Phase:** PH-5 · **Systems:** DVM, FED
- **Personas:** PER-ExternalParty
- **Acceptance:**
  1. Given a shared contract with two parties, when one proposes a change, then it takes effect only with both signatures.
- **Verification:** SIM, CONF
- **Origin:** FR-SYNC-071, FR-SYNC-072, FR-SYNC-073, FR-SYNC-074, FR-SYNC-075, STD-SYNC-011, STD-SYNC-012

### DSN-DVM-956 — Browser build
- **Statement:** The DVM MUST compile to `wasm32` with the SQLite adapter on OPFS, and pass the same conformance suite (FR-SYNC-082). It MUST handle storage eviction by detecting missing data and re-syncing (FR-SYNC-083).
- **Rationale:** FR-SYNC-081…084.
- **Priority:** Must · **Phase:** PH-5 · **Systems:** DVM
- **Personas:** PER-PersonalUser
- **Acceptance:**
  1. Given the conformance suite, when run in the browser build, then 100% pass.
  2. Given local reads in the browser, when benchmarked, then they meet NR-PERF-024.
- **Verification:** CONF, BENCH
- **Origin:** FR-SYNC-081, FR-SYNC-082, FR-SYNC-083, FR-SYNC-084, NR-PERF-024

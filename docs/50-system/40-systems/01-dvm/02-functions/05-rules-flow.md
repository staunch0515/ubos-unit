---
id: UBS-SYS-DVM-02-05
title: DVM — Rules and Flow Design
status: draft
phase: PH-1
depends_on: [UBS-SYS-DVM-02-04, UBS-STD-13]
---

# DVM — Rules and Flow Design (DSN-DVM-7xx)

This file designs the crates `ubos-rules` and `ubos-flow`. Reading order:
1. governance sheets (701–710);
2. decisions and decision tables (720–726);
3. lifecycles, ports and guards (730–735);
4. approvals, tasks and delegation (740–746);
5. workflows and timers (750–754);
6. simulation and rule tests (760–764).

## Governance sheets

### DSN-DVM-701 — Sheet parser and compiler
- **Statement:** `ubos-rules` MUST parse the textual grammar (STD-LGS-001) into the sheet object (STD-LGS-002) and compile each rule into `(selector matcher, specificity, declarations)`. Unknown properties MUST fail with `RULE.UNKNOWN_PROPERTY`. Compiled sheets MUST be cached by sheet version hash.
- **Rationale:** FR-RULE-011, FR-RULE-015.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM
- **Personas:** PER-BusinessAnalyst
- **Acceptance:**
  1. Given the sheet grammar vectors, when parsed and printed, then the round trip is byte-identical.
- **Verification:** CONF
- **Origin:** FR-RULE-011, FR-RULE-012, FR-RULE-015, STD-LGS-001, STD-LGS-002

### DSN-DVM-702 — Property registry
- **Statement:** The property registry (STD-LGS-010) MUST combine kernel properties (STD-LGS-011) with Buk-defined properties, each with type, inheritance behaviour, default and allowed combination. Buk properties MUST be namespaced.
- **Rationale:** FR-RULE-013, FR-RULE-014.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM
- **Personas:** PER-IsvDeveloper
- **Acceptance:**
  1. Given a Buk property with the same name as a kernel property, when installed, then it is namespaced and does not shadow the kernel property.
- **Verification:** CONF
- **Origin:** FR-RULE-013, FR-RULE-014, STD-LGS-010, STD-LGS-011

### DSN-DVM-703 — Selector index
- **Statement:** For each `(model hash, sheet set hash)` the engine MUST build a selector index: rules bucketed by the most specific class in the selector, then by attribute predicates. Evaluating the effective declarations of an object MUST visit only buckets for its class linearization.
- **Rationale:** FR-RULE-024, NR-PERF-009.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM
- **Personas:** PER-KernelEngineer
- **Acceptance:**
  1. Given 5,000 rules and a 5-level class, when evaluating, then latency meets NR-PERF-009.
- **Verification:** BENCH
- **Origin:** FR-RULE-024, NR-PERF-009, STD-LGS-020

### DSN-DVM-704 — Cascade
- **Statement:** The cascade MUST sort matching declarations per property by the key `(locked, layer, specificity (d, a, s, x), priority, position)` (STD-LGS-021, STD-LGS-022). Ties at every level MUST raise `RULE.AMBIGUOUS_CASCADE` at sheet commit time where statically detectable, else at evaluation.
- **Rationale:** FR-RULE-021.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM
- **Personas:** PER-BusinessAnalyst
- **Acceptance:**
  1. Given the cascade vectors, when evaluated, then winners equal the vectors.
- **Verification:** CONF, PROP
- **Origin:** FR-RULE-021, STD-LGS-021, STD-LGS-022

### DSN-DVM-705 — Locked declarations
- **Statement:** A declaration marked locked in a higher layer MUST win over any lower layer. A lower-layer attempt to override it MUST be rejected at sheet commit time with `RULE.LOCKED_OVERRIDE` (or `TEN.OVERRIDE_LOCKED` for tenant layers).
- **Rationale:** FR-RULE-023.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM
- **Personas:** PER-ComplianceOfficer
- **Acceptance:**
  1. Given a platform-locked retention rule, when a tenant sheet sets a shorter retention, then the commit fails.
- **Verification:** CONF, SEC
- **Origin:** FR-RULE-023

### DSN-DVM-706 — Explanation
- **Statement:** `read.explain` MUST return a `CascadeExplanation` (STD-LGS-023): for each property, the winning declaration with sheet, rule, layer and specificity, and the losing candidates with the reason they lost.
- **Rationale:** FR-RULE-022.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM
- **Personas:** PER-BusinessAnalyst
- **Acceptance:**
  1. Given a property set in three sheets, when explained, then all three appear with reasons.
- **Verification:** CONF
- **Origin:** FR-RULE-022, STD-LGS-023, STD-ISA-035

### DSN-DVM-707 — Validations and invariants
- **Statement:** Validations (per object) and invariants (cross-object) declared in sheets (STD-LGS-030) MUST be evaluated in the flush with severities error, warning and info. Errors abort; warnings and info are attached to the result. All violations MUST be reported at once (FR-RULE-034).
- **Rationale:** FR-RULE-031, FR-RULE-032, FR-RULE-033.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM
- **Personas:** PER-BusinessUser
- **Acceptance:**
  1. Given an object with two errors and one warning, when staged, then the failure lists two errors and one warning.
- **Verification:** CONF
- **Origin:** FR-RULE-031, FR-RULE-032, FR-RULE-033, FR-RULE-034, STD-LGS-030

### DSN-DVM-708 — Invariant dependency tracking
- **Statement:** Cross-object invariants MUST declare or have inferred the classes and fields they read. The flush MUST evaluate an invariant only when the batch touched one of them.
- **Rationale:** Invariants scale with change size, not model size.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM
- **Personas:** PER-KernelEngineer
- **Acceptance:**
  1. Given 200 invariants and a commit touching one class, when flushed, then only invariants reading that class are evaluated.
- **Verification:** BENCH, CONF
- **Origin:** FR-RULE-032, NR-PERF-009

### DSN-DVM-709 — Validation preview
- **Statement:** The host API MUST allow validating staged changes without flushing (dry run), returning the same violations the flush would.
- **Rationale:** FR-RULE-035.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM
- **Personas:** PER-BusinessUser
- **Acceptance:**
  1. Given a form with errors, when previewed, then violations match those of a real submit.
- **Verification:** CONF
- **Origin:** FR-RULE-035

### DSN-DVM-710 — Sheet validity and attachment
- **Statement:** Sheets MUST have valid-time periods (FR-RULE-061); attachments MAY be time-boxed (FR-RULE-062) and scoped to tenant, VAE, branch or class (FR-RULE-063). Evaluation MUST select sheets effective at the process's `asof`.
- **Rationale:** Rules change on dates, not on deployment.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM
- **Personas:** PER-ComplianceOfficer
- **Acceptance:**
  1. Given a new fee rule effective 1 July, when a June-dated process evaluates, then the old rule applies.
- **Verification:** CONF
- **Origin:** FR-RULE-061, FR-RULE-062, FR-RULE-063
- **Phase note:** PH-2 step 5b (DEC-103): the valid-time periods of sheets and the selection at `asof` are PH-1 work and give this item its phase; the attachments (FR-RULE-061…063, PH-2) were built in PH-2 step 5b. An attachment is a Definition object of the platform class `RuleAttachment` (namespace `ubos.platform`, below `ConfigAsset`, no migration) that names a governance sheet or a decision table; its period is the valid time of the object at date granularity, detaching ends it and keeps the history; its scope is `{vaes, branch_kinds, classes}`. A sheet named by an attachment applies only through an attachment in force at `asof` whose scope includes the context; an attached table is evaluated through its attachment, which may pin a version; a rule without attachments behaves as BPA 1.0-rc9 says. The commit lists the attachment versions in `rule_binding.attachments`. The end of a period emits `RuleAttachmentEnded` with the commit or by a store timer. Host operations `attach_rule`, `detach_rule`, `attachments`, `rule_scope` (IF-DVM-048). Not as stated: the scope names branch kinds, not a single branch, and a tenant is not a scope of its own (finding M-4); BPA 1.0-rc9 has no clause for attachments (M-1, next release candidate). Open for the owner: a rule is in attached mode once any attachment names it, also after all were detached (M-2), and periods are dates (M-3). Report `verify/reports/ph2-5/`.

## Decisions and decision tables
- **Phase note:** PH-2 step 6a (DEC-105, findings M-1, M-4…M-7, M-9, M-11): BPA 1.0-rc10 has the clause STD-LGS-046 and `DAT-RuleAttachment`; `RuleAttachment` is a genesis Definition class of the standard (the platform class of step 5b is replaced by it in step 6). The scopes are VAEs, branch kinds and classes; "tenant" and "branch" of the statement read as the VAE of the tenant and the kind of the branch (M-4). An attachment is written as an object (a create with a closed period for a time-boxed one, an `end` to detach); the operations `attach_rule` and `detach_rule` are conveniences of the host over these writes.

### DSN-DVM-720 — Action decisions
- **Statement:** Before every mutating instruction and port call, the runtime MUST evaluate the applicable action decisions (STD-LGS-031) with outcomes allow, deny (`RULE.DECISION_DENIED`) or requires (`RULE.DECISION_REQUIRES`, leading to a deferred commit). Deny from any applicable decision MUST veto (FR-RULE-052).
- **Rationale:** FR-RULE-051, FR-RULE-052, FR-RULE-053.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM
- **Personas:** PER-ComplianceOfficer
- **Acceptance:**
  1. Given two decisions, one allow and one deny, when an action is attempted, then it is denied.
  2. Given an agent principal, when the action is attempted, then the same decisions apply.
- **Verification:** CONF, SEC
- **Origin:** FR-RULE-051, FR-RULE-052, FR-RULE-053, STD-LGS-031

### DSN-DVM-721 — Decision results
- **Statement:** Every decision evaluation MUST produce a `DecisionResult` with outcome, reasons, inputs hash and the rule binding, recorded in the journal.
- **Rationale:** Explainable decisions.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM
- **Personas:** PER-InternalAuditor
- **Acceptance:**
  1. Given a denied action, when the journal is read, then the result lists the denying rule.
- **Verification:** CONF
- **Origin:** STD-LGS-031, FR-FLOW-032

### DSN-DVM-722 — Decision table compiler
- **Statement:** Decision tables (STD-LGS-040) MUST be compiled once per version and evaluated over their rows with hit policies unique, first, priority, collect. At commit time the compiler MUST check completeness and overlap (FR-RULE-042) and report gaps as counter-example input tuples.
- **Rationale:** FR-RULE-041, FR-RULE-042.
- **Priority:** Must · **Phase:** PH-2 · **Systems:** DVM
- **Personas:** PER-BusinessAnalyst
- **Acceptance:**
  1. Given a table missing a range, when committed, then a gap with a concrete input tuple is reported.
- **Verification:** CONF, PROP
- **Origin:** FR-RULE-041, FR-RULE-042, STD-LGS-040
- **Phase note:** PH-2 step 5a (DEC-103, finding T-3): built in `ubos-rules` (`table`) and `ubos-dvm` (`tables`). A table is compiled once per version and cached by the version hash; its cells are compiled when first evaluated, and an evaluation tests the rows in their order under the hit policy. No decision tree is built: the results are those STD-LGS-040 requires, and a tree is an optimisation left for a measured need. The commit refuses a malformed table and reports gaps and overlaps as warnings with example input tuples; the pure operation `check_table` gives the same check to authoring tools (IF-DVM-019). The statement was reworded from "compiled into a decision tree over input columns" (DEC-104). Not built: the property test and a benchmark (the PROP part of the verification), the table check in `forge check` (FR-RULE-042 for FRG), and the use of tables from sheets and guards (T-11: clause in the next release candidate, DEC-104).

### DSN-DVM-723 — No-match and multiple-match
- **Statement:** Evaluation MUST raise `RULE.NO_MATCH` when no row matches and no default exists, and `RULE.MULTIPLE_MATCH` for a unique table with several matches.
- **Rationale:** Explicit failure instead of silent defaults.
- **Priority:** Must · **Phase:** PH-2 · **Systems:** DVM
- **Personas:** PER-BusinessAnalyst
- **Acceptance:**
  1. Given an unmatched input, when evaluated, then `RULE.NO_MATCH` includes the input values.
- **Verification:** CONF
- **Origin:** STD-LGS-040

### DSN-DVM-724 — DMN interchange
- **Statement:** Decision tables MUST be importable from and exportable to DMN 1.4 decision tables for the supported subset; unsupported constructs MUST be reported, not dropped.
- **Rationale:** FR-RULE-044.
- **Priority:** Should · **Phase:** PH-5 · **Systems:** DVM, BRG
- **Personas:** PER-BusinessAnalyst
- **Acceptance:**
  1. Given a DMN table in the subset, when imported and exported, then it is semantically equivalent.
- **Verification:** CONF
- **Origin:** FR-RULE-044
- **Phase note:** Moved from PH-2 to PH-3 by DEC-103 (PH-2 step 5): its requirement FR-RULE-044 is PH-3 (Could).
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): not needed by the `leave` Buk 2.0, the minimal generated Web UI or the single-node production deployment.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): the BPA 1.0.1 erratum, the PH-3 remainder, the `rooms` Buk and two packages on one production Server do not need it.

### DSN-DVM-725 — Declaration requirements
- **Statement:** Required declarations (for example "every fund must have a valuation policy") MUST be checked at commit time and raise `RULE.DECLARATION_UNSATISFIED`.
- **Rationale:** Configuration completeness.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM
- **Personas:** PER-ImplementationConsultant
- **Acceptance:**
  1. Given a fund without a valuation policy, when activated, then the commit fails naming the property.
- **Verification:** CONF
- **Origin:** FR-RULE-013

### DSN-DVM-726 — Typed property access
- **Statement:** Logic MUST access effective declarations through typed accessors; untyped access MUST fail with `RULE.UNTYPED_ACCESS`.
- **Rationale:** Type safety across sheets and logic.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM
- **Personas:** PER-LogicDeveloper
- **Acceptance:**
  1. Given a script reading a property by dynamic name, when analysed, then it is reported.
- **Verification:** CONF
- **Origin:** FR-RULE-013

## Lifecycles, ports and guards

### DSN-DVM-730 — Lifecycle engine
- **Statement:** Lifecycles (FR-FLOW-011) MUST be compiled into a transition table per class, inherited and narrowed through the linearization (FR-FLOW-015). The lifecycle state field MUST be writable only by `commit.transition` (`FLOW.STATE_DIRECT_WRITE`).
- **Rationale:** FR-FLOW-011, FR-FLOW-012.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM
- **Personas:** PER-BusinessArchitect
- **Acceptance:**
  1. Given an update setting the state field directly, when staged, then it fails.
- **Verification:** CONF
- **Origin:** FR-FLOW-011, FR-FLOW-012, FR-FLOW-015, STD-ISA-017

### DSN-DVM-731 — Transitions and guards
- **Statement:** `commit.transition` MUST check that the transition exists (`FLOW.TRANSITION_NOT_ALLOWED`), evaluate guards (`FLOW.GUARD_FAILED` with explanations), run exit effects, change the state, and run entry effects, all in the same process. A guard failure MUST leave no partial effect (FR-FLOW-033).
- **Rationale:** FR-FLOW-013, FR-FLOW-031, FR-FLOW-033.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM
- **Personas:** PER-BusinessUser
- **Acceptance:**
  1. Given a guard that fails, when the transition is attempted, then the error explains the failing condition, and no effect is staged.
- **Verification:** CONF
- **Origin:** FR-FLOW-013, FR-FLOW-031, FR-FLOW-032, FR-FLOW-033

### DSN-DVM-732 — Available actions
- **Statement:** The DVM MUST compute, for an object and principal, the list of available ports and transitions with, for unavailable ones, the reasons (guard, decision, permission).
- **Rationale:** FR-FLOW-024.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM, WSP
- **Personas:** PER-BusinessUser
- **Acceptance:**
  1. Given an order in draft, when asked, then "submit" is available and "ship" is unavailable with the reason.
- **Verification:** CONF
- **Origin:** FR-FLOW-024

### DSN-DVM-733 — Uniform and batch invocation
- **Statement:** Ports MUST be invocable with the same semantics from UI, API, SDK, flows and agents (FR-FLOW-022), singly or in batch (FR-FLOW-023). A batch MUST report per-item outcomes and MAY be atomic or independent as requested.
- **Rationale:** One behaviour for every channel.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** DVM
- **Personas:** PER-IsvDeveloper
- **Acceptance:**
  1. Given a batch of 100 with 3 invalid items in independent mode, when invoked, then 97 succeed, and 3 errors are reported.
- **Verification:** CONF
- **Origin:** FR-FLOW-021, FR-FLOW-022, FR-FLOW-023

### DSN-DVM-734 — Lifecycle evolution
- **Statement:** A lifecycle change that removes a state MUST declare a mapping for objects in that state; it MUST be applied by a migration process.
- **Rationale:** FR-FLOW-014.
- **Priority:** Must · **Phase:** PH-5 · **Systems:** DVM
- **Personas:** PER-BusinessArchitect
- **Acceptance:**
  1. Given a removed state with 50 objects in it and no mapping, when committed, then it fails.
- **Verification:** CONF
- **Origin:** FR-FLOW-014
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): not built in steps 0–6 and not needed by the trimmed step 7 or by the leave-request system (steps 21–23).
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): not needed by the `leave` Buk 2.0, the minimal generated Web UI or the single-node production deployment.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): the BPA 1.0.1 erratum, the PH-3 remainder, the `rooms` Buk and two packages on one production Server do not need it.

### DSN-DVM-735 — Actions that ask for input
- **Statement:** A port MAY return a "needs input" result with a typed form request (FR-FLOW-071); the caller resubmits with the answers. For agents, the same request MUST be exposed as a structured dialogue (FR-FLOW-072).
- **Rationale:** Interactive actions without UI-specific logic.
- **Priority:** Should · **Phase:** PH-5 · **Systems:** DVM
- **Personas:** PER-BusinessUser, PER-AiAgent
- **Acceptance:**
  1. Given a port requiring a reason, when invoked without it, then a typed request for the reason is returned, and nothing is staged.
- **Verification:** CONF
- **Origin:** FR-FLOW-071, FR-FLOW-072
- **Phase note:** PH-2 step 6d (DEC-105): not built. BPA 1.0-rc10 has no form in which a port states that it needs input: an L1 program returns a value of an expression and has no statement that returns a typed request, and no clause says that a result of that form discards the unit of work. The item needs such a clause (a statement of the logic profile and the result of `execute`) before the kernel can realise it; it stays open for the next release candidate.
- **Phase note:** PH-2 step 7a (DEC-107): BPA 1.0-rc11 adds the instruction `ask.input` (STD-ISA-101, finding WF-2 of step 6, DEC-106): a call that asks returns `needs_input` with a typed request and a dialogue identifier, nothing is staged, and the caller calls again with the dialogue and the answers; a dialogue expires (`FLOW.DIALOGUE_EXPIRED`). The binding of `needs_input` to the protocol (FR-FLOW-072) is not yet defined.
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): trimmed from step 7 of UBS-PH-2 §11.
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): trimmed from step 7 of UBS-PH-2 §11 (DEC-108) and not needed by the new scope.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): this part of the Buk lifecycle, trimmed from step 7 of UBS-PH-2 §11 (DEC-108), is not needed by the steps of UBS-PH-4 §11.

## Approvals, tasks and delegation

### DSN-DVM-740 — Approval requirements
- **Statement:** Approval requirements (FR-FLOW-041) MUST be expressed as decisions returning "requires" with an approval spec (roles, count, order, segregation-of-duties constraints). One approval mechanism MUST serve change sets, pending changes and workflow steps (FR-FLOW-046).
- **Rationale:** FR-FLOW-041, FR-FLOW-046.
- **Priority:** Must · **Phase:** PH-2 · **Systems:** DVM
- **Personas:** PER-Approver
- **Acceptance:**
  1. Given a two-approver rule, when one approval is given, then the change remains pending.
- **Verification:** CONF
- **Origin:** FR-FLOW-041, FR-FLOW-042, FR-FLOW-046
- **Phase note:** PH-2 step 5d (DEC-102 item 6, DEC-103, finding C-8): change sets are on the approval path of step 4c. Where the sheets of the target branch declare requirements for the class `ChangeSet` (`approvals`, `require_signature`, `maker_checker`), the approvals of a change set are checked by the rules of STD-LGS-041…043 — eligibility, sequence, one decision per principal, makers (who opened and who submitted the change set and the authors of its commits), the preview a decision names — the change set has one approval task per requirement, and the merge commit carries the evidence `approvals: [{change_set_id, preview, approvers}]`. Limit (finding G-1): where the target declares nothing, one approval by any principal, the maker included, is final, as the reference model of BPA 1.0-rc9 fixes it for STD-VER-021; a stricter default needs a clause change and the owner's decision. Workflow steps follow in PH-2 step 6. Not yet built for change sets: expiry, incompatible duties, the re-check of a declaration changed before the merge, and the re-check of delegations (G-4, C-11).
- **Phase note:** PH-3 step 1 (DEC-117): BPA 1.0-rc12 (STD-LGS-041, finding LV-5): `approvals` takes `approvers`, an L1 expression over the object evaluated when the change is requested and fixed in the requirement; a named approver may pass its place to another principal (`reassign_pending_change`, `reassignments`, event `PendingChangeReassigned`); guards and decisions read `ctx.principal`. The cascade reads the origin of a write (`origin`, `origin_port`, `origin_asset`; STD-LGS-020, finding LV-12).

### DSN-DVM-741 — Maker–checker and SoD
- **Statement:** The approval engine MUST reject approvals by the maker or by principals violating the SoD matrix (FR-FLOW-043), including through delegation chains and agents acting for the maker.
- **Rationale:** FR-FLOW-043, FR-AI-025.
- **Priority:** Must · **Phase:** PH-2 · **Systems:** DVM
- **Personas:** PER-ComplianceOfficer
- **Acceptance:**
  1. Given an agent acting for the maker, when it approves, then the approval is rejected.
- **Verification:** SEC, CONF
- **Origin:** FR-FLOW-043, FR-AI-025, CR-SOX-002

### DSN-DVM-742 — Approval evidence
- **Statement:** Approvals MUST be stored as `Approval` objects with approver, time, preview hash, comment and optional signature (FR-FLOW-044), and MUST become stale when the preview hash changes (FR-FLOW-045).
- **Rationale:** FR-FLOW-044, FR-FLOW-045.
- **Priority:** Must · **Phase:** PH-2 · **Systems:** DVM
- **Personas:** PER-InternalAuditor
- **Acceptance:**
  1. Given an approval followed by a change, when merge is attempted, then it is refused as stale.
- **Verification:** CONF
- **Origin:** FR-FLOW-044, FR-FLOW-045

### DSN-DVM-743 — Tasks
- **Statement:** Tasks (FR-FLOW-051) MUST be System-kind objects with assignee rules (FR-FLOW-052), and claim, release and reassign operations with optimistic concurrency (FR-FLOW-053). The inbox (FR-FLOW-054) MUST be a saved query over tasks filtered by the principal.
- **Rationale:** Human work as data.
- **Priority:** Must · **Phase:** PH-2 · **Systems:** DVM
- **Personas:** PER-Approver
- **Acceptance:**
  1. Given two users claiming one task concurrently, when committed, then exactly one owns it.
- **Verification:** SIM, CONF
- **Origin:** FR-FLOW-051, FR-FLOW-052, FR-FLOW-053, FR-FLOW-054
- **Phase note:** PH-3 step 6b (DEC-124; finding O-9 of PH-3 step 5): the assignment of a task is the grant to work it. Where grants are computed from the policy set, the claim, the release and the completion of a task are decided by the kernel's eligibility alone — the assignee, a member or supervisor of the queue, the owner; `not_eligible` and `not_owner` otherwise — and the one commit that records them is not put to the policies, which cannot say per task who its assignee is. The work routes of a Server ask for the permission `task.work` and no longer for `read` on the class `Task` on these three routes; a VAE receives once the default policy `task-workers` (`permit(principal, action == UBOS::Action::"task.work", resource);`), an ordinary `Policy` object that a change set narrows or ends and that is not written again. Reading tasks (`task.read`, `read` on `Task`), creating, reassigning and cancelling them stay the organisation's to grant.

### DSN-DVM-744 — Due dates and escalation
- **Statement:** Tasks MUST get due dates from due-date rules evaluated on a business calendar (FR-FLOW-081). Escalation chains (FR-FLOW-082) MUST be driven by timers (DSN-DVM-751).
- **Rationale:** FR-FLOW-081, FR-FLOW-082, FR-FLOW-083.
- **Priority:** Must · **Phase:** PH-2 · **Systems:** DVM, NOD
- **Personas:** PER-FundOperationsManager
- **Acceptance:**
  1. Given a 2-business-day rule on Friday, when computed, then the due date is Tuesday.
- **Verification:** CONF
- **Origin:** FR-FLOW-081, FR-FLOW-082, FR-FLOW-083
- **Phase note:** PH-3 step 4 (DEC-120, finding K11-4): the due rule of a task reads the business calendars of the branch of the task — the branch its subject names, `main` without one — as the due rule of a workflow timer reads those of the branch of its instance (STD-TXN-090). The commit of a calendar on a branch evaluates again the rules of the tasks of that branch; `due_date` takes a `branch`.

### DSN-DVM-745 — Delegation
- **Statement:** Delegation records of the VAE (FR-FLOW-091), kept with their revisions, MUST have scope, validity and a delegate; the context MUST carry the delegation chain; expired delegations MUST fail with `IAM.DELEGATION_EXPIRED`. Delegation MUST NOT exceed the delegator's rights (FR-FLOW-092): for an approval made on behalf of a delegator, the delegator MUST be eligible and the approval counts once, for the delegator (STD-LGS-041).
- **Rationale:** FR-FLOW-091, FR-FLOW-092, FR-FLOW-093.
- **Priority:** Must · **Phase:** PH-2 · **Systems:** DVM
- **Personas:** PER-Approver
- **Acceptance:**
  1. Given a delegation that ended yesterday, when used, then `IAM.DELEGATION_EXPIRED` is returned.
- **Verification:** CONF, SEC
- **Origin:** FR-FLOW-091, FR-FLOW-092, FR-FLOW-093
- **Phase note:** PH-2 step 4d (DEC-101, finding W-1; confirmed by DEC-102): the kernel keeps delegations as directory records of the VAE with their revisions (table `delegation`, migration 0020; adapter operation `delegation` of BPA 1.0-rc9, STD-LGS-041), not as objects on a branch: a delegation is a fact about principals, in force on every branch, and its history is kept for the access review (FR-FLOW-093). The statement was reworded accordingly (DEC-102). Not yet built (findings C-6, C-11): the amount limit of a delegation's scope for approvals, and the check of the delegation again at the commit (C-11: next release candidate, DEC-102).

### DSN-DVM-746 — Approval formal model
- **Statement:** The approval and deferred-commit protocol MUST be modelled formally with properties: no commit without valid approvals; stale approvals never count; SoD always holds, at each decision and at the commit. The model MUST show that every pending change ends in one of the final states `applied`, `rejected`, `expired`, `invalidated` or `withdrawn`.
- **Rationale:** Governance guarantees are proven.
- **Priority:** Should · **Phase:** PH-2 · **Systems:** DVM
- **Personas:** PER-KernelEngineer
- **Acceptance:**
  1. Given the model with 2 approvers and concurrent edits, when checked, then no property is violated.
- **Verification:** FORM
- **Origin:** FR-FLOW-043, FR-FLOW-045
- **Phase note:** PH-2 step 4a (DEC-101, findings A-5, A-8): the four final states are listed, and separation of duties at the commit (`SoDAtCommit` of `approval.tla`) is a property of the design since BPA 1.0-rc9.
- **Phase note:** PH-2 step 6a (DEC-105, findings B-7, C-11): BPA 1.0-rc10 adds the fifth final state `withdrawn` (the requester takes a pending change back) and checks the delegations of the approvals again at the commit. `approval.tla` models the withdrawal (`Withdraw`, checked at the CI bounds, `reports/README.md` §6.7); a delegation that ends between the approval and the commit is not modelled.

## Workflows and timers

### DSN-DVM-750 — Durable workflow instances
- **Statement:** Workflow definitions (FR-FLOW-061) MUST compile into a state graph; instances (FR-FLOW-062) MUST be System-kind objects whose state advances only through processes. Each step MUST be idempotent by `(instance, step, attempt)`.
- **Rationale:** Workflows survive restarts and are auditable.
- **Priority:** Must · **Phase:** PH-2 · **Systems:** DVM, NOD
- **Personas:** PER-FundOperationsManager
- **Acceptance:**
  1. Given a node crash mid-workflow, when restarted, then the instance continues from its last committed step.
- **Verification:** FAULT
- **Origin:** FR-FLOW-061, FR-FLOW-062
- **Phase note:** PH-2 step 6d (DEC-105): realised in `crates/ubos-dvm/src/workflows.rs` to BPA 1.0-rc10 (STD-TXN-090, -091). A definition is not compiled into a separate graph: an instance is pinned to a version of its definition and the steps are read from that version, which is immutable. An instance is a System-kind `WorkflowInstance` written by the platform only; every step is one commit on the version read. An action runs as a recorded process of kind `job` whose `workflow` member names instance, step, visit and attempt; it carries an idempotency key of the same coordinates, and the stored outcome of an execution now includes the result of the port, so an action that committed before a crash is not run again and its result is taken when the instance resumes. An action whose port commits nothing has no idempotency record and is run again after such a crash. An instance with a token that waits for nothing has a resume timer, so the timer job continues an instance whose driver stopped (acceptance 1; the fault test with a killed node belongs to the fault suite of the phase). With `workflow_tasks` set by the host, a waiting human-task step has a task (DSN-DVM-743) whose subject is `{kind: workflow_step, id: <instance>, branch}`; completing the task completes the step.
- **Phase note:** PH-2 step 6f (DEC-105): open after the step — the idempotency record an action relies on expires with the retention of DSN-DVM-531 (WF-4); a step that fails deterministically is retried at every resumption, there is no poison policy (WF-5, owner decision); a merge or revert that brings a waiting instance writes no runtime rows and there is no rebuild of them (WF-6); `verify/reports/ph2-6/` §3.3.
- **Phase note:** PH-2 step 7a (DEC-107): BPA 1.0-rc11 adds STD-TXN-093 (finding WF-5 of step 6, DEC-106 item 3): a step that cannot be executed is recorded as a failure, the third failure in succession suspends the instance (`status: suspended`, event `WorkflowInstanceSuspended`), and `resume_workflow` returns it to `running`. Waiting tokens are ordered by their number (WF-9).
- **Phase note:** PH-3 step 1 (DEC-117): BPA 1.0-rc12: an `action` step names its target as a constant or as `target_expr` (STD-TXN-090, finding LV-6); logic starts an instance with the new instruction `run.workflow` (STD-ISA-056) in the commit of its process; a sub-workflow that cannot be started is a failure of its step (STD-TXN-093, finding K11-7); the tasks `workflow_suspended` and `job_dead` go to the role `operations` (K11-8).
- **Phase note:** PH-3 step 4 (DEC-120): two additions of the kernel that BPA 1.0-rc12 does not state yet. An `action` step may carry `defer: true` (a boolean; another value is refused with `MODEL.INVALID_VALUE`): its port call then runs as a deferring request, as a step process of a saga may (STD-TXN-080), so a decision that requires an approval stores a pending change (STD-TXN-060) and the step is done with the result of the port; without `defer` such a decision is the failure `RULE.DECISION_REQUIRES` of the step. The instance does not wait for the pending change and is not told how it ends. An instance created by `run.workflow` (STD-ISA-056) runs its action steps in the role and the principal kind of the process that created it, as an instance of `start_workflow` does; they are kept beside the instance. Verified by `an_action_that_defers_stores_a_pending_change` and `an_instance_of_run_workflow_runs_in_the_role_of_its_creator` in `crates/ubos-dvm/tests/workflows.rs`.
- **Phase note:** PH-3 part 7b (DEC-126 item 2): BPA 1.0-rc13 states both additions of the note of step 4 (STD-TXN-090; STD-ISA-056), so they are no longer the kernel's own. `ctx` of `start_workflow` is a map; another value is refused with `MODEL.INVALID_VALUE` before an instance is created.
- **Phase note:** PH-4 step 4 (DEC-140 item 3): beside the role and the kind of the principal who started it (STD-TXN-090), an instance keeps the roles a host stated of that principal when it holds several (`roles` of `start_workflow`, of the process that called `run.workflow`, of the deferring process whose pending change starts the instance, and of a firing). Its action steps run with `ctx.role` as before and are decided for the whole set, so a step is permitted what its initiator was permitted. An instance started without `roles` keeps what it kept before.

### DSN-DVM-751 — Timers
- **Statement:** Timers MUST be stored as rows `(due_at, instance, step)` written in the flush; the host scheduler claims due timers and starts processes. Business-calendar timers (FR-FLOW-063) MUST be resolved to instants at creation and recomputed if the calendar changes.
- **Rationale:** FR-FLOW-063.
- **Priority:** Must · **Phase:** PH-2 · **Systems:** DVM, NOD
- **Personas:** PER-FundOperationsManager
- **Acceptance:**
  1. Given a holiday added after timer creation, when the calendar commits, then affected timers move.
- **Verification:** CONF
- **Origin:** FR-FLOW-063
- **Phase note:** PH-2 step 4d (DEC-101, findings W-2, W-3, W-4): built in part for the timers of tasks (due dates and escalation steps, DSN-DVM-744). Work timers are stored as rows (table `work_timer`, migration 0020) and applied by the leader's tick (DSN-NOD-231), each once. Not yet as stated: the rows are written after the commit of the task, not in its flush (W-2); due timers are applied by the tick without leases of a host scheduler (W-3); a change of the calendar does not recompute the due times of existing timers (W-4). These and the timers of workflow instances are built with workflows in PH-2 step 6.
- **Phase note:** PH-2 step 6d (DEC-105; findings W-2, W-3, W-4 closed): the rows of a work item are written in the flush of the commit that writes the item (`crates/ubos-dvm/src/timers.rs`, `Flush.work`; migration 0024 adds the branch and the lease to `work_timer`): a row is `(branch, target, step, due_at)` with the lease `(holder, lease_until, token)`. The host scheduler claims due rows with `timers_claim` (IF-DVM-034) and applies each with `timer_fire`; `timers_run` does both. A timer is applied once whatever the number of claims: applying it is a commit on the version of the item read, which replaces the rows of the item. The commit of a business calendar on `main` evaluates again the due rules of active tasks and of waiting timer steps (acceptance 1); a calendar changed by a port or by a merge is followed by `recompute_due` and `recompute_workflow_due`. A timer step of BPA 1.0-rc10 names a duration (`after`); the kernel also accepts `due`, an L1 expression that gives an instant or a date and may read business calendars — FR-FLOW-063 needs it and the standard has no member for it (finding WF-1 of the step).
- **Phase note:** PH-2 step 7a (DEC-107): BPA 1.0-rc11 (STD-TXN-090, -091; finding WF-1 of step 6, DEC-106 item 1): a timer step names either `after` or `due`, an L1 expression evaluated in the commit in which the token enters the step, with calendars read on the branch of the instance; a commit that writes a business calendar is followed by the evaluation of the waiting rules again, and a changed due time is one committed change of the instance (`due_changed`).
- **Phase note:** PH-3 step 4 (DEC-120, finding K11-11): a calendar written while a workflow step runs — by the port of an action step — is followed after the commit of the step. The recomputation of a `due` timer is a commit of its instance, so inside the step it moved the instance the step was about to write (`TXN.HEAD_MOVED`, counted as a failure of the step); now the step commits first and the timer of its own instance moves after it (STD-TXN-091).

### DSN-DVM-752 — Event correlation
- **Statement:** Waiting workflow steps MUST register correlation keys; incoming events MUST be matched by `(event type, correlation key)` through an index and deliver to at most one waiting step per key.
- **Rationale:** FR-FLOW-064.
- **Priority:** Must · **Phase:** PH-2 · **Systems:** DVM
- **Personas:** PER-IsvDeveloper
- **Acceptance:**
  1. Given 10,000 waiting instances, when one matching event arrives, then exactly one resumes.
- **Verification:** CONF, BENCH
- **Origin:** FR-FLOW-064
- **Phase note:** PH-2 step 6d (DEC-105): realised. The correlation keys of the waiting steps of an instance are rows of the table `workflow_wait` (migration 0024), written in the flush of the commit of the instance and indexed by `(branch, event type, key, since)`; an event is matched through this index and every candidate is checked against its instance. Delivered events are kept in `workflow_event` by identifier with the hash of the event and its result (the repeated delivery of STD-TXN-091), written by the commit the event wakes or that consumes it from the buffer; `sweep_workflow_events` removes old records. The benchmark of acceptance 1 is not run in this step.

### DSN-DVM-753 — Workflow versioning
- **Statement:** Instances MUST stay pinned to the definition version they started with, unless an explicit migration maps them to a new version.
- **Rationale:** Running work is not broken by changes.
- **Priority:** Must · **Phase:** PH-2 · **Systems:** DVM
- **Personas:** PER-BusinessArchitect
- **Acceptance:**
  1. Given an instance on v1, when v2 is published, then it completes on v1.
- **Verification:** CONF
- **Origin:** FR-FLOW-061, STD-CTX-030
- **Phase note:** PH-2 step 6d (DEC-105): realised to STD-TXN-090 and -092 (`migrate_workflow`): an instance records every migration with the versions and the step map.

### DSN-DVM-754 — SLA reporting
- **Statement:** The DVM MUST derive SLA metrics (time in state, overdue counts) from lifecycle and task history through projections.
- **Rationale:** FR-FLOW-083.
- **Priority:** Should · **Phase:** PH-2 · **Systems:** DVM
- **Personas:** PER-FundOperationsManager
- **Acceptance:**
  1. Given 1,000 completed tasks, when the SLA projection is read, then it equals a recomputation from history.
- **Verification:** PROP
- **Origin:** FR-FLOW-083

## Simulation and rule tests

### DSN-DVM-760 — Simulation branches
- **Statement:** Simulations MUST run on simulation branches in the simulation profile: effects to the outbox are captured but never released, connectors are mocked (DSN-DVM-653), and the branch is discarded or kept as evidence.
- **Rationale:** What-if without risk.
- **Priority:** Must · **Phase:** PH-2 · **Systems:** DVM
- **Personas:** PER-BusinessAnalyst
- **Acceptance:**
  1. Given a simulation that emits notifications, when completed, then no notification is delivered.
- **Verification:** CONF
- **Origin:** FR-RULE-071, STD-CTX-004
- **Phase note:** PH-2 step 5c (DEC-103): realised in `crates/ubos-dvm/src/simulation.rs`. Every re-run executes in the `simulation` profile on a sandbox branch of its own, made from the target as of just before the historical commit; its effects stay in its journal and are not written to the outbox, the timers of the sandbox branches are removed, and observations, connector calls and model calls are served from the recorded journal. The sandbox branches are kept as evidence; there is no discard operation yet. STD-LGS-044 is claimed (6 of 6 vectors).

### DSN-DVM-761 — Historical rule simulation
- **Statement:** Rule-change simulation (FR-RULE-071) MUST replay a set of historical processes (selected by query and period) from their journals with the candidate sheets substituted, and report changed outcomes per process with diffs.
- **Rationale:** See the effect of a rule change on real history.
- **Priority:** Must · **Phase:** PH-2 · **Systems:** DVM
- **Personas:** PER-ComplianceOfficer
- **Acceptance:**
  1. Given a threshold change and 10,000 historical approvals, when simulated, then the processes whose outcome changes are listed.
- **Verification:** CONF, BENCH
- **Origin:** FR-RULE-071, FR-RULE-072, NR-PERF-017
- **Phase note:** PH-2 step 5c (DEC-103): realised for recorded port calls. `simulate` selects the port calls of a target branch by a window of days and an optional port (not by a query), re-runs them in commit order with the rules of a source branch — sheets, property declarations, decision tables, attachments and, as `candidates`, further classes such as logic — and compares each outcome; `simulation_diff` reports what a re-run wrote differently (IF-DVM-036, IF-DVM-039). Not built: scenario mode (running scenarios instead of recorded processes, FR-DEV-041) and the benchmark of NR-PERF-017 (the BENCH part of the verification; the selection scans the journals without an index, finding S5-11).

### DSN-DVM-762 — Simulation budgets and evidence
- **Statement:** Simulations MUST run within a budget (processes, CPU, time) (FR-RULE-072) and produce a stored run record with inputs, budget used and results (FR-RULE-073).
- **Rationale:** FR-RULE-072, FR-RULE-073.
- **Priority:** Must · **Phase:** PH-2 · **Systems:** DVM
- **Personas:** PER-ComplianceOfficer
- **Acceptance:**
  1. Given a budget exceeded mid-run, when stopped, then a partial record states coverage.
- **Verification:** CONF
- **Origin:** FR-RULE-072, FR-RULE-073
- **Phase note:** PH-2 step 5c (DEC-103): realised. The budget counts processes and, optionally, metered units (not CPU or wall-clock time); a run the budget ends states its coverage `{processes, selected, complete}`. The run is stored as an object of the genesis System class `SimulationRun` on the target branch and linked from the `simulations` of the change set it names; the simulation is a process of kind `job` with the re-runs as its children.

### DSN-DVM-763 — Live impact count
- **Statement:** While editing a rule, the DVM MUST return the number of current objects whose effective declaration would change, computed from the selector index over the current head.
- **Rationale:** FR-RULE-074.
- **Priority:** Should · **Phase:** PH-2 · **Systems:** DVM, STU
- **Personas:** PER-BusinessAnalyst
- **Acceptance:**
  1. Given a selector change, when counted, then the count equals a full evaluation.
- **Verification:** PROP
- **Origin:** FR-RULE-074
- **Phase note:** PH-2 step 5c (DEC-103): realised in part. `rule_impact` counts, by class, the current objects whose effective declarations differ under the rules of a source branch, within a budget of objects (IF-DVM-039). Not as stated: the count evaluates the objects of the classes the changed selectors name and does not use a selector index; changed validation outcomes (FR-RULE-074) are not counted; the property test against a full evaluation (PROP) is not written; the Studio part follows with the Studio.

### DSN-DVM-764 — Rule tests and coverage
- **Statement:** Sheets and decision tables MAY carry test cases (FR-RULE-081). Merging rule changes to protected branches MUST require all tests to pass (`RULE.TESTS_FAILED`). The engine MUST report rule coverage (rules and table rows hit by tests, FR-RULE-083).
- **Rationale:** FR-RULE-081, FR-RULE-082, FR-RULE-083.
- **Priority:** Must · **Phase:** PH-2 · **Systems:** DVM, FRG
- **Personas:** PER-BusinessAnalyst
- **Acceptance:**
  1. Given a failing rule test, when merge is attempted, then it is refused listing the test.
- **Verification:** CONF
- **Origin:** FR-RULE-081, FR-RULE-082, FR-RULE-083
- **Phase note:** PH-2 step 5d (DEC-103): realised in `crates/ubos-dvm/src/rule_tests.rs`. A rule test is a Definition object of the platform class `RuleTest` (namespace `ubos.platform`, below `ConfigAsset`) attached to sheets, tables or attachments, of the kinds `declarations`, `decision`, `validation`, `table` and `call`; `rule_tests` runs the tests of a branch or of the merged state of a source and a target on sandbox branches in the `simulation` profile and reports coverage of sheet blocks, table rows, attachments and class validations (IF-DVM-049). A merge into a protected branch that changes a rule object runs every live test of the merged state and fails with `RULE.TESTS_FAILED` listing the failed tests; the merge commit records the run. Not as stated or not built: the gate runs all tests, not only those affected (finding G-5); BPA 1.0-rc9 has no clause for rule tests; the Forge command and the Protocol and Server routes for rule tests (the FRG part, finding G-9).

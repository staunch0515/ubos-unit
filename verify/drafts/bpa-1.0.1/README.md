# BPA 1.0.1 — draft of the erratum

> **Status: draft, outside `standard/`.** BPA 1.0 final awaits the owner's signature of
> `bpa-v1.0.0`; until then nothing under `standard/` and no clause source under
> `docs/50-system/30-standard/` changes (DEC-137 item 5, RSK-048). This folder holds the
> erratum ready to apply: PH-4 step 1 (EXIT-4-16) is then mostly the procedure of section 4.
> Nothing here is a decision. Where the draft had to choose, section 6 lists the choice as a
> question for the owner.

## 1. What is here

| File | Content |
|---|---|
| `README.md` | this file: the findings, their classification, the kernel impact, the apply procedure, the open questions |
| `edits.py` | the clause edits as data: 21 edits of 12 clauses, each a note appended to a clause or a text replaced |
| `PROPOSED-TEXT.md` | generated from `edits.py` (`apply.py --render`): per finding the current text and the proposed text, ready to paste into the clause source |
| `cases/errata101.py` | the vector cases, a draft of `standard/tools/cases/errata101.py`: 45 new vectors |
| `tools.patch` | the changes of `standard/tools/`: the reference implementation (`bpa/exec.py`, `approvals.py`, `classes.py`, `lenses.py`, `ubtp.py`), the generator (`genvectors.py`) and the builder (`build_release.py`) |
| `release/1.0.1/scope.json` | the scope of the release: that of BPA 1.0, with `erratum: {of: "1.0", tag: "bpa-v1.0.1"}` |
| `release/1.0.1/notes.md` | the draft release notes |
| `apply.py` | applies all of it to a scratch copy of `standard/` and `docs/50-system/` in a temporary directory, runs the generators there and checks the result; it never writes into the repository |

Result of the scratch build (`python3 verify/drafts/bpa-1.0.1/apply.py`, about five minutes):

| | BPA 1.0 | BPA 1.0.1, all seven findings | BPA 1.0.1 without finding 2 (`--part A`) |
|---|---|---|---|
| Clauses | 255 | 255 | 255 |
| Schemas | 80 | 81 | 80 |
| Vectors | 2,626 | 2,670 (45 new, 1 superseded) | 2,657 (32 new, 1 superseded) |
| MUST coverage | 217/217 | 217/217 | 217/217 |
| Optional parts | 12 (19 clauses, 4 schemas, 177 vectors) | the same | the same |
| Errors | 0 | 0 | 0 |

The build checks, beyond the builder's own checks: every vector file of BPA 1.0 is on disk with
the SHA-256 its manifest lists; the only vector that leaves the release is listed in
`vectors/superseded.txt`, which loses no line; every file under `standard/release/` of the
earlier releases is unchanged; the clause scope and the parts are those of BPA 1.0; the
repository shows no change under `standard/` and `docs/50-system/30-standard/`. These are the
checks VER-INSP-9012 and VER-CONF-8441 ask for.

## 2. The rules the classification follows

- **STD-CONF-030:** "Changes are classified as `patch` (errata, clarifications without
  behaviour change), `minor` (additive) or `major` (breaking)"; "an erratum MUST reference the
  clause and vectors affected"; a released vector is never edited, a vector that no longer
  holds is superseded and stays on disk.
- **FR-STD-012:** ambiguities and defects are handled through the errata process and reflected
  in PATCH releases.
- **DSN-BPA-005:** a minor release has a comment period of 14 days, a major one of 60.

Read strictly, a patch release may **state** what was unclear and **correct** a text that
contradicts itself or the vectors; it may not add a declaration, a schema or an observable
behaviour that a model can rely on. Each finding below is measured against that, and the
classification says so where an item does not fit.

| # | Finding | Source | Classification by STD-CONF-030 | Proposed for |
|---|---|---|---|---|
| 1 | one answer for a missing and an invisible object | DEC-134 | patch: correction of a defect; the text of `details` changes where it differed | 1.0.1 |
| 2 | the end of a pending change reaches the package (`on_end`) | FR-FLOW-047, DEC-136 item 1, DEC-138 item 3 | **minor**: a new declaration, a new schema, new behaviour | decided for 1.0.1 (DEC-136, EXIT-4-16); by the rule it is 1.1 — question Q1 |
| 3 | label, description and default of a parameter are annotations | DEC-139 item 1 | patch for label and description (the clause contradicts itself); the default of an optional parameter is a relaxation, borderline | 1.0.1 |
| 4 | the parameters of a port call are checked | DEC-139 item 4 | patch with a behaviour change: a defect of an undefined case; one vector superseded | 1.0.1 — question Q2 |
| 5 | the same-process `run.port` exception | DEC-139 item 5 | patch: a statement of what every conforming implementation does | 1.0.1 |
| 6 | the roles of a principal | DEC-140 item 3 | patch for the two sentences; `roles` as a member of credentials is minor | 1.0.1; the member in 1.1 |
| 7 | `workflow.start` per workflow, `run.workflow` from logic | DEC-141 item 1, DEC-142 | patch for the resource of the decision (a defect: wider than granted); the rule for a grant a Buk ships is a new MUST | 1.0.1 — question Q5 |

No other clause finding is targeted at BPA 1.0.1. The mentions found in the decisions, the
PH-4 plan and the reports `verify/reports/ph4-3a`, `ph4-3b` and `ph4-4` reduce to these seven:
RB-3 and RM-3 are finding 4; RM-9 (the decider and the time of an approval) and RM-10 (the
reassignment) are finding 2; LV-25 and RM-8 are finding 3; RM-4 is finding 5; RB-9 is
finding 6; X-1 is finding 7. RM-2 (an approval rule that names a port) is decided for 1.1
(DEC-139 item 3) and is not drafted here.

## 3. The findings

The exact current and proposed text of every edit is in `PROPOSED-TEXT.md`; this section says
what each finding is, what was verified against the clause text and the reference
implementation, and what the kernel has to change. "The oracle" is the reference
implementation in `standard/tools/bpa/`; "the kernel" is `crates/`.

### Finding 1 — one answer for an object that is missing and one that is not visible

- **Clauses:** STD-ISA-005 (note), STD-PROTO-001 (note).
- **Verified.** STD-ISA-005 says "`IAM.NOT_FOUND` for invisible resources", and the error
  registry describes the code as "resource invisible or missing". No MUST says that the two
  answers are the same beyond the code. The released vectors compare `details` only for a
  missing object (`no object at <uri>` in VER-CONF-5412 and 5471, `unknown object` in 5511);
  none compares the details of an invisible one. The oracle answers an object the grants hide
  with the details `not visible` (`bpa/exec.py`, `authorize`), and so does the kernel: the two
  cases can be told apart by the text, which is what DEC-134 found.
- **Proposed.** The same request gets the same code, message and details in both cases; the
  reference texts are those the vectors already compare for a missing object. An
  implementation may use other texts when it uses one text for both.
- **Classification:** patch. It corrects a defect; no model changes its meaning; no released
  vector changes (checked: the oracle change alters none of the 2,832 vector files).
- **Vectors:** VER-CONF-3046…3049 (STD-ISA-005: `read.get` by URI and by identifier and
  `read.history` on an object the grants hide, each compared with the same call on an object
  that does not exist; with the read permission the same request reads the object) and
  VER-CONF-5415…5417 (STD-PROTO-001: the `error` frames of both cases over UBTP, by URI and by
  identifier, and the session that may read). STD-ISA-005 has no free identifier after them.
- **Kernel impact:** small. The text `not visible` is produced at
  `crates/ubos-dvm/src/execution.rs:413,425`, `crates/ubos-dvm/src/authz.rs:651,656`,
  `crates/ubos-runtime/src/program.rs:502` and `crates/ubos-node/src/ledger.rs:344,398,538`;
  each has to produce the text of the missing case for the same address. The kernel does not
  behave so today.
- **Not covered:** the oracle's UBTP `query read` does not decide read grants at all, so the
  protocol vectors show the case through a port. Timing is outside the rule, and said so.

### Finding 2 — the end of a pending change reaches the package

- **Clauses:** STD-TXN-060 (two replacements, a further vector range, a note, schema members),
  STD-CLS-003 (schema member `on_end`, a note), STD-CLS-050 (a note).
- **Verified.** STD-TXN-060 says since 1.0-rc13: "A declared reaction of the subject to a
  rejection (`on_rejected`) is not part of BPA 1.0 (finding LV-19, DEC-121 item 3)". BPA 1.0
  therefore has no way for a package to learn that its pending change ended; FR-FLOW-047 asks
  for one, with five acceptance criteria.
- **Proposed.** A command port may declare `on_end`, a map from an end (`applied`, `rejected`,
  `withdrawn`, `expired`, `invalidated`, `reassigned`) to a command port of the same class.
  The implementation calls that port on the object the asking call was made on, with the one
  parameter `notice` (`DAT-PendingChangeNotice`: who decided, when, on whose behalf, the
  comment or reason, the approvals that counted, the old and the new approver).
  - `applied` is told in the applying process: the writes of the port join the applying
    commit, so the object shows decider and time in the commit that applies the change (RM-9).
  - The other ends are told in a process that commits before the transition. When it fails,
    the transition does not happen: a rejection, withdrawal or reassignment is refused with
    the port's error; an expiry or invalidation, which no request asks for, leaves the pending
    change `pending` with `end_failed` and is tried again. Such a pending change takes no
    decision and is never applied.
  - The port is called by the implementation: no permission and no decisions of its own; the
    lifecycle state, the parameters and the guards are checked.
  - A port without `on_end`, or an end it does not name, is told to nobody — the behaviour of
    BPA 1.0 (FR-FLOW-047 criterion 4). No released vector changes.
- **Classification: minor by STD-CONF-030.** It adds a member of a declaration, a schema and
  behaviour. DEC-136 item 1, DEC-138 item 3 and EXIT-4-16 place it in BPA 1.0.1; the draft
  follows them and marks every edit of this finding as part B, so that the release builds with
  and without it (`apply.py --part A`). See question Q1.
- **Vectors:** 12 under STD-TXN-060 — VER-CONF-6940…6946 (applied, rejected, withdrawn,
  expired, invalidated, reassigned with the later decider named, a rejection whose port fails)
  and VER-CONF-6655…6659 (a failing withdrawal, a failing expiry with `end_failed`, no
  `on_end`, an end not named, the decider needs no permission) — and VER-CONF-6951 under
  STD-CLS-003 (an unknown end is refused). STD-TXN-060 had seven free identifiers; the clause
  gets the further range VER-CONF-6655…6674, of which 15 stay free.
- **Kernel impact: a new feature.** `on_end` in the port declaration and its validation
  (`ubos-model`), the notice in the pending-change engine for all six ends and the `end_failed`
  state (`ubos-dvm`), the check in `forge check`, the member in the views. The kernel does none
  of it today. `buks/leave` 2.1 and `buks/rooms` are the first users (PH-4 parts 2e and 3e).
- **Choices made in the draft** (questions Q3, Q4): the port told is the one the *asking* port
  declares, not a hook of the class; a `reassigned` notice that writes an object the pending
  change writes invalidates it, as every commit on its subject does; a notice may not ask for
  an approval.
- **Against the acceptance criteria of FR-FLOW-047.** Criteria 2 to 4 are met as written and
  have vectors. Criterion 1 says the object shows the outcome "in the same commit as the end of
  the change". A rejection, a withdrawal and an expiry write no commit of the branch in BPA
  1.0: the pending change is a record beside the branch. The draft therefore commits the
  notice and makes the transition in one step that no other request can observe half done;
  only for `applied` is there one commit that holds both. If the criterion is meant literally,
  the end of a pending change has to become a commit of the branch, which is a larger change
  than this draft (question Q9).

### Finding 3 — the label, the description and the default of a parameter are annotations

- **Clause:** STD-CLS-050 (note).
- **Verified.** The body of the clause lists "label or description changes" as additive. The
  note of 1.0-rc12 says "a removed or changed parameter … stay `breaking`". The oracle
  (`lenses.py`) and the kernel (`crates/ubos-model/src/lens.rs`, `optional_params_added` and
  `PORT_ANNOTATIONS`) follow the note: a changed label of a parameter is `port_changed`,
  breaking, and forces a major version of the Buk (LV-25, RM-8). Neither the oracle nor the
  kernel puts a `default` in for a parameter a call leaves out; the default is a hint for a
  client.
- **Proposed.** The label and the description of a parameter, and the default of a parameter
  that is not required, are annotations: the change is `annotation` of the port, `additive`,
  with the names as `params`. The default of a required parameter stays part of the contract,
  because it is what lets a call leave the parameter out.
- **Classification:** patch. For label and description it resolves a contradiction in favour
  of the clause body. For the default of an optional parameter it relaxes a classification
  (breaking → additive); this is the borderline part, kept because DEC-139 item 1 names it and
  because no run-time behaviour depends on that default. No released vector changes.
- **Vectors:** VER-CONF-6609…6614 (label, description, default of an optional parameter, the
  default of a required one stays breaking, a changed type stays breaking, a label change
  together with an added optional parameter is `port_params_added`). STD-CLS-050 has no free
  identifier after them.
- **Kernel impact:** `crates/ubos-model/src/lens.rs`, the comparison of ports, about the size
  of the oracle change (30 lines). The kernel does not behave so today. After it, the
  `ui.defaults` workaround of leave 2.1 and of the Web client can go.

### Finding 4 — the parameters of a port call are checked

- **Clauses:** STD-ISA-050 (note), STD-PROTO-010 (note).
- **Verified.** The note of 1.0-rc12 says "the parameters the implementation receives have the
  types the port declares". It does not say what happens to a value of another type; the oracle
  passed it to the logic as it was sent, and so does the kernel (RM-3, RB-3: an ill-formed
  instant reached a guard and was compared as text).
- **Proposed.** After the lifecycle state and the permission, before decisions, guards and
  logic: a required parameter without a default that is absent or null fails
  (`MODEL.CONSTRAINT_VIOLATED`); a value that is not of the declared type in canonical form
  fails (`MODEL.INVALID_VALUE`), one that violates a declared constraint fails
  (`MODEL.CONSTRAINT_VIOLATED`); details `{port, field, reason}`. Undeclared arguments pass on.
- **What the released vectors forced.** A strict check changes 31 released vectors and more:
  255 port calls in the vectors of BPA 1.0 give a JSON integer for a `decimal` parameter. The
  draft therefore accepts a JSON integer for a `decimal` parameter and says so in the clause.
  With that, exactly **one** released vector changes: VER-CONF-5460 (STD-PROTO-010), whose call
  leaves out the required parameter of the port and expects the error of the commit with the
  metering of the logic. It is superseded and replaced by VER-CONF-5464, which fails in the
  logic of a port.
- **Classification:** patch, with a behaviour change that the release notes state. A call that
  BPA 1.0 let through to the logic is refused. It is an erratum because the released text
  already promises typed parameters and the case was undefined, not because nothing changes.
  A check without the `decimal` exception would be breaking and belongs in no 1.x release.
  See question Q2 for the alternative that supersedes no vector.
- **Vectors:** VER-CONF-3415…3423 (STD-ISA-050: a text for an instant, a number for an instant,
  a non-canonical instant, a required parameter left out, one given as null, a constraint, a
  call from logic, the accepted case, a JSON integer for a decimal with an undeclared argument)
  and VER-CONF-5464 (STD-PROTO-010, the replacement). Each refused case reads the object back:
  the logic did not run.
- **Kernel impact:** a new check in the port call path (`crates/ubos-dvm/src/execution.rs`,
  `run_port`, and the entry of a port call from a request). The kernel does not behave so
  today. After it, the typed guard of `buks/rooms` (RB-3) can go.

### Finding 5 — a port called on an object the process has already written

- **Clauses:** STD-LGS-031 (note), STD-ISA-050 (a cross-reference).
- **Verified.** The oracle skips the decisions of `run.port` on an object the process has
  already staged a change for — created or changed (`exec.py`, `i_run_port`:
  `if oid not in self.pending`). The kernel does the same
  (`crates/ubos-dvm/src/execution.rs:2008`). BPA 1.0 does not say so (RM-4: a booking created
  and confirmed in one process asked for no approval).
- **Experiment.** With the exception removed from the oracle, no released vector changes: BPA
  1.0 has no vector on the case. Stating the exception and removing it are both compatible
  with the released vectors; removing it changes the behaviour of every implementation.
- **Proposed.** State the exception in STD-LGS-031, with what is still checked (state,
  permission, parameters, guards) and the way to ask for an approval of a new object (a
  process of its own).
- **Classification:** patch, a clarification without behaviour change.
- **Vectors:** VER-CONF-5085…5087 (a port on an object the process created; on a stored object
  the process has not written — the rule applies; on a stored object after the process changed
  it).
- **Kernel impact:** none; the kernel behaves so. The lint in `forge check` is 1.1.

### Finding 6 — the roles of a principal

- **Clauses:** STD-LGS-041 (one sentence replaced), STD-ISA-005 (one sentence extended).
- **Verified.** The standard already works with lists: the adapter operation `principal`
  takes `roles`, `approve` takes `roles`, and the oracle decides the eligibility of a
  principal acted for by the list in the directory. Only two sentences say otherwise:
  STD-LGS-041 "a principal has one role there (STD-ISA-005)" and the bullet "One role" of
  STD-ISA-005.
- **Proposed.** The directory holds every role of a principal. `ctx.role` stays one role per
  request. A host may let a principal hold several roles; that set is an extension of the
  host.
- **Classification:** patch for the two sentences: they contradicted the operations of the
  same clauses. A member `roles` in the credentials of a session (STD-PROTO-002) would be a
  new member of a schema: minor, 1.1, and not drafted.
- **Vectors:** VER-CONF-6975…6977 (a principal acted for with two roles is eligible by the
  second; one with no eligible role is denied; an approver who states two roles). They pass on
  the unchanged oracle.
- **Kernel impact:** none; the kernel behaves so since DEC-140 item 3
  (`crates/ubos-node/tests/several_roles.rs`). Its `roles` member of the in-process
  credentials stays a host extension under 1.0.1.

### Finding 7 — the start of a workflow is decided for the workflow

- **Clauses:** STD-ISA-005, STD-PROTO-014, STD-ISA-056, STD-PKG-022 (a note each).
- **Verified.** The note of 1.0-rc13 in STD-ISA-005 decides a work permission "on the branch".
  For `start_workflow` that leaves no resource to say which workflow a grant is for: a
  principal permitted to start one workflow may start all (X-1). STD-ISA-056 already says
  "`execute` on the definition" for `run.workflow`, without saying how far a shipped grant
  reaches (DEC-142).
- **Proposed.** The resource of a start is the definition, on both paths. In vectors, where
  `grants` stand for a policy set, `workflow.start:<slug>` permits one definition and
  `workflow.start` every definition, as before. A policy a Buk ships permits the start of that
  Buk's definitions only. That an unknown definition (`IAM.NOT_FOUND`) can be told from one
  the principal may not start (`IAM.DENIED`) is recorded, not changed.
- **Classification:** patch for the resource of the decision: a defect that made a grant wider
  than its text. Two parts go beyond a correction and are flagged in Q5: the grant item
  `workflow.start:<slug>` is a new form in the vector adapter, and the rule for a shipped
  policy is a new MUST that no vector can test, because BPA defines no policy language.
- **Vectors:** VER-CONF-6968…6970 (STD-PROTO-014: a grant for one definition starts it and no
  other; an unknown definition is not found and another one denied; the plain grant starts
  every definition). The path from logic has no vector: a grant in a vector names an action or
  `action:Class`, and `execute` has no form per definition.
- **Kernel impact:** over the protocol none — the kernel decides `workflow.start` per workflow
  since DEC-141 (`Engine::start_permitted` in `crates/ubos-dvm/src/authz.rs`,
  `crates/ubos-dvm/tests/workflow_start.rs`), with the scoping of a shipped policy. From logic
  a change: `run.workflow` is not limited to the definitions of the granting Buk today, so the
  scoping check has to be added on that path.

## 4. Apply procedure (PH-4 step 1, after the signature of `bpa-v1.0.0`)

1. **Confirm the state.** `bpa-v1.0.0` is signed and pushed; `git status` is clean; the owner
   has answered section 6 (the answers may remove or change edits).
2. **Prove it once more:** `python3 verify/drafts/bpa-1.0.1/apply.py` ends with
   `scratch build of BPA 1.0.1 (AB): passed`.
3. **Clause sources.** Apply `edits.py` to `docs/50-system/30-standard/` — by pasting from
   `PROPOSED-TEXT.md`, or by calling `apply.apply_edits('docs/50-system/30-standard', 'AB')`.
   Files touched: `03-class-system.md`, `07-transactions.md`, `13-governance-sheets.md`,
   `15-ubtp.md`, `19-packages.md`, `10-instruction-set/00-index.md`,
   `10-instruction-set/02-run-emit.md`. Replace the placeholder decision references where the
   step's own DEC records exist.
4. **Tools.** `git apply verify/drafts/bpa-1.0.1/tools.patch`; copy `cases/errata101.py` to
   `standard/tools/cases/`. The patch
   - changes the oracle for findings 1, 2, 3, 4 and 7 (5 and 6 need no change);
   - adds `errata101` to `AREAS`, sets `BASE_RELEASE = '1.0'` and adds the entry for
     VER-CONF-5460 to `SUPERSEDED` in `genvectors.py`;
   - lets the generator take the further ranges of a clause in the order the clause lists them
     (the free identifiers 6655…6674 lie below the ranges of 1.0-rc13);
   - adds the `erratum` mode to `build_release.py`: the scope of the corrected release, its
     vector files unchanged on disk, every vector that left listed as superseded.
5. **Release folder.** Copy `release/1.0.1/` to `standard/release/1.0.1/` and take the word
   "draft" out of `notes.md`.
6. **Generate.** `python3 standard/tools/genvectors.py` (about 2.5 minutes), then
   `python3 standard/tools/build_release.py 1.0.1` (about one minute), then
   `bash docs/tools/regen_all.sh`. Expected:
   `BPA 1.0.1: clauses 255, schemas 81, vectors 2670, MUST coverage 217/217 (100%)`,
   `optional parts: 12 (…), clauses 19, schemas 4, vectors 177`,
   `erratum of BPA 1.0.0: vectors added 45, superseded 1 (VER-CONF-5460)`, `errors: 0`;
   2,877 vector files on disk (2,832 + 45); `vectors/superseded.txt` gains one line.
7. **Inspect** (VER-INSP-9012, VER-CONF-8441): `git diff --stat bpa-v1.0.0 -- standard/vectors
   standard/release/1.0` shows only added vector files and the one line of `superseded.txt`.
   `standard/spec/` is regenerated as BPA 1.0.1; BPA 1.0 is the tag.
8. **Kernel and Buks**, in the order of the PH-4 plan: findings 1, 3 and 4 and the logic path
   of finding 7 in the kernel, finding 2 as the feature of FR-FLOW-047, then the conformance
   run of the kernel on the 45 new vectors; the Buks drop their workarounds.
9. **Remove this folder** in the commit that applies it, or leave a one-line note that it was
   applied; the drafts are not a second source.

Not part of this draft, to be written in step 1: the DEC records, the progress and handoff
entries, the verification items of the 45 vectors in the trace files, and the report to the
owner.

## 5. What the draft does not prove

- The scratch build proves that the erratum **builds** and that the reference implementation
  produces the 45 vectors. It does not prove that the kernel passes them: the kernel is not
  changed and was not run.
- The oracle code for finding 2 is new, the larger part of the 300 added lines of `tools.patch`. Its 13 vectors
  cover each end once and the failure of three of them; a failing invalidation, a failing
  reassignment, a notice in a workflow step and a notice that itself calls a governed port
  have no vector.
- Finding 7 has vectors for the protocol path only, and none for the rule about shipped
  policies.
- The edits were applied only to a copy. `bash docs/tools/regen_all.sh` was run on the
  repository with this folder present and nothing else changed.

## 6. Questions for the owner

- **Q1 — finding 2 in 1.0.1 or in 1.1.** By STD-CONF-030 the notice is `minor`. Recommended:
  release it as **BPA 1.1** in the same step — 1.0.1 with findings 1 and 3 to 7 (`--part A`:
  2,657 vectors), then 1.1 with finding 2, `roles` in credentials and the port-scoped approval
  rule already decided for 1.1 — and change the wording of EXIT-4-16 by a DEC. The cost is one
  more release build and the 14-day comment period of a minor release (DSN-BPA-005). The
  alternative is to keep it in 1.0.1 and record the deviation from STD-CONF-030 in the DEC of
  the release; the technical content is the same either way.
- **Q2 — finding 4, the presence check.** With it, VER-CONF-5460 is superseded. Without it
  (type and constraint only) no released vector changes, and a required parameter left out
  reaches the logic as null as before. Recommended: keep it; a required parameter that may be
  absent is the same defect as a wrong type.
- **Q2b — a JSON integer for a `decimal` parameter** stays accepted, because 255 calls in the
  released vectors give one. Recommended: accept, and tighten in a major release if ever.
- **Q3 — finding 2, a reassignment notice that writes the subject** invalidates the pending
  change (the simple rule: a commit on the subject is a commit on the subject). The alternative
  is to carry the pending change over that commit, which needs a rule for rebasing its stored
  changes. Recommended: the simple rule; a package notes the approver on another object.
- **Q4 — finding 2, a failing notice of an expiry or invalidation** keeps the pending change
  `pending` with `end_failed` until the notice succeeds. The alternative is to let the
  transition happen and report the failed notice as an event. Recommended: as drafted;
  FR-FLOW-047 says "what it declares runs with the end or the end does not happen".
- **Q9 — finding 2, "the same commit".** For the ends other than `applied` the draft gives one
  atomic step (the commit of the notice, then the transition), not one commit. Recommended:
  accept, and word acceptance criterion 1 of FR-FLOW-047 as "in the same step".
- **Q5 — finding 7.** (a) The grant item `workflow.start:<slug>` in vectors is new; without it
  the erratum has no vector. (b) The rule that a shipped policy covers the Buk's own
  definitions is a MUST without a vector. (c) Applying it to `run.workflow` changes the
  kernel. Recommended: accept all three in 1.0.1 as the correction of one defect.
- **Q6 — finding 3, the default of an optional parameter** as an annotation. Recommended:
  accept; neither implementation applies that default at run time.
- **Q7 — the builder's `erratum` mode** and the name of the release (`1.0.1`, no candidate).
  A patch release has no comment period in DSN-BPA-005. Recommended: no release candidate; the
  scratch build and the kernel's conformance run stand in for it.
- **Q8 — finding 5: state the exception or remove it.** Recommended: state it (as drafted).
  Removing it is compatible with the released vectors but changes every implementation and
  both Buks.

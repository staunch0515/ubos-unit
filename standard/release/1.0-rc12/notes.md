# BPA 1.0.0-rc12 — Release notes

Release candidate 12 of BPA 1.0 (PH-3 step 1, DEC-117): BPA 1.0-rc11 with every clause finding
that DEC-109 and DEC-112 targeted to the next release candidate
(`verify/reports/ph2-7/README.md` §3, `verify/reports/ph2-22/README.md` §5), finding DM-1, the
open points of 1.0-rc11, the design decision on finding CL-1 of PH-2 step 23d, and the scope
rule of BPA 1.0 (RSK-037): the clauses whose requirements are all planned after PH-3 become
*optional parts* outside BPA 1.0. The kernel implements this text in PH-3 step 2; its
conformance test stays on 1.0-rc11 until then (DEC-117 item 5). The tag `bpa-v1.0.0-rc12` is
set and signed by the owner (DSN-BPA-001) on the merge of this step (DEC-117 item 6), and the
candidate is frozen once tagged. The manifest (`release/1.0-rc12/manifest.json`) lists every
file with its SHA-256. BPA 1.0-rc11 and the earlier releases stay as released.

## Content

| Item | Value |
|---|---|
| Profiles | Core, Bitemporal, Ledger, Proof, Governance, Protocol |
| Clauses | 255 in BPA 1.0 (scope by phase, `scope.json`, base 1.0-rc11, phase PH-3): 250 clauses of BPA 1.0-rc11 and 5 new ones (STD-OBJ-013, STD-TXN-095, STD-ISA-037, STD-ISA-056, STD-CONF-006). 19 further clauses of 1.0-rc11 are in 12 optional parts and not part of BPA 1.0 (below) |
| Schemas | 80 in BPA 1.0: those of BPA 1.0-rc11 without the 4 of the optional parts, and `DAT-Schedule`, `DAT-PkgScenarioStep`, `DAT-PkgOpeningEntry`; 4 in the parts (`DAT-EncryptedField`, `DAT-InputRequest`, `DAT-FormField`, `DAT-PkgNotice`) |
| MUST clauses with a vector range | 217, 217 covered (`coverage.md`) |
| Vectors | 2,555 in BPA 1.0 and 177 in the optional parts: those of BPA 1.0-rc11 without the 4 superseded, and 189 new ones |
| Error codes | no new code |
| Instruction catalogue | ABI 1.0 with two more instructions: `read.balance` (STD-ISA-037) and `run.workflow` (STD-ISA-056) |

## The scope of BPA 1.0: optional parts (RSK-037, DEC-117 item 4)

**STD-CONF-006 — Optional parts** (new). A clause that carries a **Part** line belongs to the
optional part the line names and is not part of BPA 1.0. An implementation conforms to a
profile without the clauses of optional parts; a vector that names a clause of a part among its
`clauses` is a vector of the part, reported `not_applicable` unless the part is claimed. An
implementation may claim a part and must then pass every vector of it.

The rule of the release (`scope.json`, `rule.parts`): a clause of the scope is an optional part
when it is not in the scope of 1.0-rc7 (the releases of PH-1, implemented in full by the
accepted kernel), it has a **Satisfies** line and none of the requirements it satisfies is
planned up to PH-3; STD-TXN-052 and STD-ISA-081 are named by the decision. The builder
(`tools/build_release.py`, `tools/bpa/scope.py`) refuses a release whose **Part** lines,
`scope.json` and rule disagree. The clauses of a part are released in `spec/parts/<part>.md`,
its schemas in `spec/parts/schemas/`; `coverage.md` and the manifest (`parts`) list them apart.

| Part | Clauses | Subject | Vectors |
|---|---|---|---|
| `Erasure` | STD-OBJ-010, STD-OBJ-011 | encrypted fields under subject keys, erasure (crypto-shredding) | 15 |
| `Relations` | STD-LGS-050, STD-LGS-051 | authorization relations and relation-based access rules | 17 |
| `Masking` | STD-LGS-052 | field masking | 11 |
| `Dialogues` | STD-ISA-101 | `ask.input` and dialogues | 23 |
| `Replay` | STD-TXN-052 | replayed deliveries | 6 |
| `Quarantine` | STD-CTX-031 | quarantine of logic assets | 10 |
| `Overlays` | STD-VER-082 | upstream change detection | 11 |
| `Notifications` | STD-ISA-071 | `emit.notify` | 4 |
| `Search` | STD-ISA-081, STD-ISA-082, STD-ISA-083 | `search.aggregate`, `search.traverse`, `search.text` | 33 |
| `Paths` | STD-ADDR-003, STD-ADDR-004 | short forms and VFS alias mapping | 14 |
| `Rest` | STD-PROTO-021 | REST facade mapping | 10 |
| `PackageAdministration` | STD-PKG-024, STD-PKG-032, STD-PKG-041 | required configuration, genesis Buks, deprecation notices | 23 |

The instruction catalogue (STD-ISA-001) stays the vocabulary of the ABI and lists the
instructions of optional parts too (STD-CONF-004, finding K11-3).

## Changes since BPA 1.0-rc11

Clauses are changed in place; each change is marked "Since 1.0-rc12 (DEC-117, finding …)". The
findings are those of `verify/reports/ph2-7/README.md` §3 (LN, PK, FG, K11, SV), of
`verify/reports/ph2-22/README.md` §5 (LV, DM) and CL-1 of `verify/reports/ph2-23/23d-closing.md`.
A finding with no clause change is listed with its reason.

### Lenses and classes

| Finding | Clause | Change | Vectors |
|---|---|---|---|
| LN-1, PK-7, FG-8 | STD-CLS-050 | class declarations, schema versions and schema steps belong to the VAE: a class change takes effect on every branch and is classified on the stored versions of the named branch and of every `main` and `release` branch | VER-CONF-0873…0879, 6600…6603 |
| LN-2 | STD-CLS-050 | a change of inherited fields is a schema step of every subclass that inherits them, classified and checked with it; the result lists `subclasses` | same range |
| LN-9 | STD-CLS-050 | loading a declaration with a higher schema version is not a class change; a load never lowers a version | same range |
| LV-9 | STD-CLS-050 | a port that gains parameters a call may leave out is changed additively (`port_params_added`) | same range |
| LN-3, DM-5 | STD-CLS-061 | lenses apply on every read: `query`, `search.query`, `resolve`, `follow`, the protocol reads, `read.get`, `read.timeline`, `ref()`, the base of an update and of a guard, `this` of cascades, decisions and criteria, `old` of validations; indexes are indexes over the lensed body | VER-CONF-0931…0939, 6911 |
| DM-9 | STD-CLS-061, STD-PROTO-011 | `schema_version` is a selector of `read`, `read_range` and the UBTP `read`; an unknown version is refused (`MODEL.INVALID_VALUE`) | VER-CONF-5486, 5487 and the range above |
| LN-5 | STD-CLS-061 | a change that names a `schema_version` above the current one, or below 1, is refused | range above |
| LN-4 | STD-CLS-061 | an `end` writes its tombstone under the current schema version | range above |
| open point of 1.0-rc11 | STD-CLS-061, STD-PKG-031 | logic of an earlier version after a revert: a process reads and writes the classes of its Buk in the schema versions the installation record states | range above |
| LN-6 | STD-CLS-061, STD-PROOF-070 | an archive carries the schema steps with their lenses (`schema_steps` in the manifest of the archive) | range above |
| LN-10 | STD-CLS-062 | a totality check that checked nothing does not pass (`total: false`, `unchecked`) | VER-CONF-0946…0948 |
| LN-7 | STD-LGS-030 | a validation or invariant whose rule is `null` is not violated | VER-CONF-5064, 6615 |

### Objects: creating again after a revert (CL-1, DEC-117 item 3)

**STD-OBJ-013 — Creating an object again after a revert** (new; VER-CONF-0410…0418). When the
timeline of an object is empty on a branch — every version was taken back by reverts — a
`create` under the same identifier is accepted when it names the class the object has
(`TXN.ALREADY_EXISTS` for another class): the new timeline holds nothing of the earlier one, its
first version names the tombstone the revert left as its `predecessor`, the slug may differ, and
the earlier history stays readable at its coordinates. An `update` of an empty timeline still
answers `QRY.NOT_FOUND_AT_TIME`; a `create` over an object that has a timeline, ended or not, is
refused as before. STD-PKG-031 follows: after the revert of an installation or an upgrade
the same or a later version is installable again (VER-CONF-6527…6529).

### Packages

| Finding | Clause | Change | Vectors |
|---|---|---|---|
| LV-1 | STD-PKG-003 (`DAT-PkgScenarioStep`) | a scenario may state `clock`: it then runs in an isolated sandbox with its own clock; steps have `label`, `as` (the principal of the step) and `do: advance`; a value `{"$step": "label/path"}` refers to the result of an earlier step | VER-CONF-6353…6359, 6625…6639 |
| FG-4 | STD-PKG-003 | content item `value_type`: an archive ships custom value types, declared with the installation | same range |
| open point of 1.0-rc11 | STD-PKG-003 (`DAT-PkgOpeningEntry`), STD-PKG-040 | content item `opening_entry`: one ledger entry appended once per target; it stays on removal | same range, VER-CONF-6538 |
| PK-2 | STD-PKG-020 | the trial of a staging leaves no change when the staging is refused | VER-CONF-6442, 6443 |
| PK-9 | STD-PKG-011 | no clause change: VER-CONF-6396 compared the text of an error and is superseded | VER-CONF-6399 |
| DM-1 | STD-PKG-050, STD-PKG-051 (`DAT-PkgVerification`) | the verification record states `previous_root` and `dependency_roots`; on a protected line they must equal what the installation finds | VER-CONF-6563, 6564, 6579, 6805…6808 |
| PK-11 | STD-PKG-050 | the content of the clean VAE of a verification is stated | text only |
| SV-6, PK-12 | STD-PROTO-014, STD-PROTO-015, STD-PKG-022 | the package operations are requests of the protocol: `mutate` with `buk_install` or `buk_remove`, `query` with `buks` or `buk_info`; the principal and the grants are those of the session | VER-CONF-6919…6924, 5673 |

### Schedules (LV-13, DM-2, DM-3)

**STD-TXN-095 — Schedules** (new; VER-CONF-6835…6864; `DAT-Schedule`). A schedule is a
Definition object of the genesis class `Schedule`, so a Buk ships it as an object item. The
clause defines the slots of a rule (`{cron}` or `{calendar, at}`) in a time zone, the window,
exactly-once firing per schedule, line and slot, the misfire policies (`skip`, `fire_once`,
`fire_all`), pause and resume, and four target kinds — `port`, `logic`, `workflow` and
`close_period`. A value `{expr}` in a target is an L1 expression over the slot (`slot`, `date`,
`year`, `month`, `day`), so a monthly accrual names its period. Pausing is a commit that sets
`paused`. Adapter operations: `schedule_slots`, `schedule_due`, `fire_schedule`.

### Logic, approvals and work

| Finding | Clause | Change | Vectors |
|---|---|---|---|
| LV-5 | STD-LGS-041 | `approvals` takes `approvers`, an L1 expression over `this`, evaluated at the request and fixed; a pending change can be reassigned by a named approver (`reassign_pending_change`, `reassignments`, event `PendingChangeReassigned`) | VER-CONF-5148, 5149, 6899…6906 |
| LV-5 | STD-LGS-031, STD-ISA-050, STD-TXN-060 | the context of a guard and of a decision carries `ctx.principal` | VER-CONF-3413, 3414 |
| LV-10 | STD-ISA-037 (new) | `read.balance`: the totals of a ledger key at the coordinates of the process, per amount field | VER-CONF-6875…6882 |
| LV-6 | STD-TXN-090 (`DAT-WorkflowStep.target_expr`) | an `action` step names its target as a constant or as `target_expr`, an expression over the variables | VER-CONF-2264, 6907…6909 |
| LV-6 | STD-ISA-056 (new) | `run.workflow`: logic starts a workflow instance in the commit of its process | VER-CONF-6885…6891 |
| LV-7 | STD-CTX-024, STD-CONF-005 | calls between functions of one asset (`call` of host programs); recursion without a bound and an unknown function are refused by the static analysis | VER-CONF-4313…4315, 3062, 3063 |
| LV-8 | STD-ISA-050, STD-EXPR-005 | port parameters arrive in their declared types; `date(text)`, `decimal(x)`, `text(x)` | VER-CONF-3413 and the range of STD-EXPR-005, VER-CONF-4594…4604 |
| LV-4, DM-8 | STD-ISA-010, STD-ISA-030 | `commit.create` answers `uri`; `read.get` answers `slug` and `uri` and reads an object the process staged (`pending: true`) | VER-CONF-3106, 3304, 3305 |
| LV-11, DM-6 | STD-ISA-006, STD-CONF-005 | an error raised by logic carries `details` as a map; a caught error gives `{code, details}` | VER-CONF-3055, 3056 |
| LV-14 | STD-EXPR-001, -002, -005 | map literals `{"key": expr}`, `list + list`, `concat` of lists | VER-CONF-4423…4427, 4481, 4482 and the range above |
| LV-15 | STD-CTX-020 | the L2 profile provides the L1 library under the L1 names | text only (the reference model does not execute L2) |
| DM-4 | STD-KIND-020, STD-EXPR-011 | a ledger read without `ledger_key` gives the entries of the class in posting order; a query over a Ledger class is refused with `QRY.INVALID_QUERY`, details `{reason, class}` | VER-CONF-1033…1035, 4761 |

### Addressing and context

| Finding | Clause | Change | Vectors |
|---|---|---|---|
| LV-2 | STD-ADDR-001 | the authority-relative form `ubos:///Class/slug` names an object in the VAE that reads it; stored references keep the form written | VER-CONF-5216…5221 |
| LV-12 (with DM-7) | STD-CTX-001, STD-LGS-020, STD-LGS-001 | the cascade reads where a write comes from: the context keys `origin` (`port` or `commit`), `origin_port` and `origin_asset`, usable in a sheet selector | VER-CONF-4968, 4969, 6895 |

### Durable work and ABI

| Finding | Clause | Change | Vectors |
|---|---|---|---|
| K11-1 | STD-TXN-051, STD-CTX-011 | `<seq>` of a compensation key is the number of the connector call in the attempt, not a journal position; a journal may hold records of further kinds | text only: the vectors of 1.0-rc11 already state the numbers |
| K11-3 | STD-CONF-004 | the catalogue is the vocabulary of the ABI, not a claim of support; an unclaimed instruction answers `LOGIC.NOT_AVAILABLE` | text only |
| K11-5 | STD-TXN-091, STD-KIND-030 (`DAT-BusinessCalendar.time_zone`, `DAT-WorkflowStep.calendar`) | the business time zone of a due date is that of the calendar the timer names, `UTC` otherwise | VER-CONF-6915…6917 |
| K11-7 | STD-TXN-093 | a sub-workflow that cannot be started is a failure of its step, counted and suspended as any other | VER-CONF-2862 |
| K11-8 | STD-TXN-093 | the task names `workflow_suspended` and `job_dead` and the role `operations` | text only: tasks of operators are outside conformance |
| K11-9 | STD-TXN-081, STD-TXN-060 | the pending change of a deferred saga step ends `invalidated` when the timeout of its attempt is recorded | VER-CONF-2838 |
| K11-12 | STD-TXN-081 | a pending change whose saga key holds the `ok` of another process ends `invalidated` with `LOGIC.CANCELLED` | VER-CONF-2839 |

The protocol binding of `needs_input` follows dialogues (part `Dialogues`) to PH-4.

### Adapter operations and host programs (STD-CONF-005)

- New operations: `reassign_pending_change`, `schedule_slots`, `schedule_due`, `fire_schedule`.
- `read_ledger` takes no `ledger_key` (DM-4); `read` and `read_range` take `schema_version` (DM-9).
- Host programs: the statement `call`, `fail` with `details`, typed port parameters, the instructions `read.balance` and `run.workflow`.
- **Reference model:** `tools/bpa/` — `lenses.py`, `packages.py`, `schedules.py`, `exec.py`, `expr.py`, `approvals.py`, `workflows.py`, `store.py`, `addr.py`, `ubtp.py`, `scope.py`.

## Choices made

- **Optional parts, not removal.** The clauses outside BPA 1.0 stay in the standard with their vectors, as drafts an implementation may claim; a later minor release decides on each part. STD-TXN-052 (replayed deliveries) and STD-ISA-081 (`search.aggregate`) are placed in parts by the decision rather than by the rule: the kernel of PH-2 claims neither, STD-TXN-052 serves the replay and backfill work of PH-4, and STD-ISA-081 belongs with the other search instructions.
- **CL-1.** The identifier is reused and the history is kept; the alternative — a new identifier for the re-created object — would break every reference to it and the provenance of a Buk's objects.
- **Class registry (LN-1).** Declarations are VAE-wide, as the kernel and the reference model already held them; the clause now says so and extends the classification to the protected lines.
- **Scenarios (LV-1).** References between steps are written `{"$step": "label/path"}` (the `$ref` of vectors is a different mechanism). A scenario with a clock runs alone on the line `main` of its isolated sandbox; a scenario without a clock runs as in 1.0-rc11.
- **`ubos:///` (LV-2).** The relative form is a form of the canonical URI with an empty authority, resolved by the reading VAE; it is not rewritten when stored, so the content of a Buk has the same hashes in every VAE.
- **Approvers (LV-5).** `approvers` is evaluated once, at the request, for the pending changes of port calls; change sets do not use it. Reassignment passes a named place; requirements by role use delegation.
- **Origin of a write (LV-12).** The keys `origin`, `origin_port` and `origin_asset` exist only when the commit properties of an object are evaluated; a rule that restricts a class to its ports is `Leave:ctx(origin != "port") { read_only: true; }`. This is the mechanism step 3 uses for DM-7.
- **Logic in the recorded schema version.** Per class, from the installation record of the Buk that supplies the class on the branch; a class without an installation record is read in its current version.
- **Package requests (SV-6).** Only `buk_install` and `buk_remove` as `mutate`, `buks` and `buk_info` as `query`; trust, verification, packing and resolution stay administration outside the protocol. A request does not name its principal, grants or target.
- **`read.balance` (LV-10).** A decimal field totals to a decimal (`"0"` without entries), a money field to a list per currency; the snapshot is that of the process.
- **`run.workflow` (LV-6).** The instance is created in the commit of the process and advanced after it; a process that fails starts nothing.
- **Business time zone (K11-5).** A member of the business calendar, named by the timer step; no VAE-wide setting is introduced.
- **Schedules.** The firing of a slot is an operation the implementation's scheduler calls; the clause fixes what a firing is, not how slots are watched.

## Superseded vectors

Four vectors of BPA 1.0-rc11 are kept as released and excluded from this release
(`vectors/superseded.txt`, STD-CONF-030):

| Superseded | Reason | Replacement |
|---|---|---|
| VER-CONF-3004 | the catalogue of ABI 1.0 gains `read.balance` and `run.workflow` (LV-10, LV-6) | VER-CONF-3005 |
| VER-CONF-2835 | the pending change of a deferred step ends when the timeout is recorded, not at a later approval (K11-9) | VER-CONF-2838 |
| VER-CONF-6396 | the vector compared the text of an error (PK-9) | VER-CONF-6399 |
| VER-CONF-6574 | a verification record without `previous_root` and `dependency_roots` does not admit a Buk on a protected line (DM-1) | VER-CONF-6579 |

Every other vector of BPA 1.0-rc11 is unchanged and passes on the reference model of this
release; 101 vectors of earlier releases are kept as released where the model now returns more
than they expect (subset matching).

## Errata

Defects found by the kernel step while the candidate is open (DEC-101 item 3, DEC-117) are
listed here; vectors that 1.0-rc12 added are then corrected in place, and vectors released in
BPA 1.0-rc11 are untouched.

| Date | Finding | Erratum |
|---|---|---|
| — | — | none |

## Known limits

- **Kernel.** The kernel implements BPA 1.0-rc11; its conformance test moves to this candidate in PH-3 step 2.
- **L2.** The reference model executes host programs only: the L2 functions of STD-CTX-020 (LV-15) have no vector.
- **Nested references.** A reference inside a composite value or a list is validated as a URI; its target is not resolved at commit, in either URI form.
- **One schema step** per class and Buk version, as in 1.0-rc11.
- **Unclaimed clauses of BPA 1.0.** STD-CLS-023, STD-PKG-051 and STD-ISA-070 are in BPA 1.0 and not claimed by the kernel of PH-2; they are work of PH-3 (steps 2 and 3) before 1.0 final.
- **Vector identifiers.** The block VER-CONF-6600…6999 of further ranges is allocated up to 6926.

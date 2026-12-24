# BPA 1.0.0 — Release notes

BPA 1.0, the first final release of the standard (PH-3 step 7, part 7d; DEC-126 item 4, DEC-129
item 5). **BPA 1.0 is BPA 1.0-rc13 released:** the same 255 clauses, the same 80 schemas and the
same 2,626 vectors, file by file. There is no 1.0-rc14, because the kernel step that implemented
1.0-rc13 (part 7b, DEC-128) found no clause issue that changes a MUST or a vector. The release
is frozen once tagged `bpa-v1.0.0` by the owner (DSN-BPA-001). The manifest
(`release/1.0/manifest.json`) lists every file with its SHA-256 and states `status: final`, the
candidate and the tag. BPA 1.0-rc13 and the earlier releases stay as released.

## Content

| Item | Value |
|---|---|
| Profiles | Core, Bitemporal, Ledger, Proof, Governance, Protocol |
| Clauses | 255 in BPA 1.0 (`scope.json`: the scope of 1.0-rc13, which is the scope of 1.0-rc12). 19 further clauses are in the 12 optional parts, outside BPA 1.0 (STD-CONF-006) |
| Schemas | 80 in BPA 1.0 and 4 in the parts: the files of 1.0-rc13 |
| MUST clauses with a vector range | 217, 217 covered (`coverage.md`) |
| Vectors | 2,626 in BPA 1.0 and 177 in the optional parts: the files of 1.0-rc13 |
| Superseded vectors | 29 released vectors of earlier candidates are kept as released and excluded (`vectors/superseded.txt`, STD-CONF-030), as in 1.0-rc13 |
| Error codes | those of 1.0-rc13 |
| Instruction catalogue | ABI 1.0, as in 1.0-rc13 |

## What differs from BPA 1.0-rc13

Nothing that an implementation or a vector can observe. The builder checks it
(`standard/tools/build_release.py`, the member `final` of `scope.json`): the profiles, clauses
and optional parts are those of the candidate, and every schema and every vector file has the
SHA-256 the manifest of 1.0-rc13 lists — none added, none left out, none changed.

| Difference | Where |
|---|---|
| the version line `BPA 1.0.0` in place of `BPA 1.0.0-rc13` | the version line at the head of each of the 33 generated clause files in `spec/` (21 of BPA 1.0, 12 of the optional parts), and the title of `coverage.md` |
| one informative note on STD-TXN-095 (below) | `spec/07-transactions.md` |
| `final: {candidate: "1.0-rc13", tag: "bpa-v1.0.0"}`, and `1.0-rc13` as the base of the scope rule | `release/1.0/scope.json` |
| `status: final`, `candidate`, `tag` | `release/1.0/manifest.json` |
| these notes | `release/1.0/notes.md` |

The clause texts keep their marks "Since 1.0-rc*n*": they say in which candidate a rule first
appeared and are part of the released text.

### The informative note on STD-TXN-095 (DEC-128 item 4)

> **Within BPA 1.0.** The configuration item of a Buk is defined by STD-PKG-024, which belongs
> to the optional part `PackageAdministration` and is not part of BPA 1.0 (STD-CONF-006). Within
> BPA 1.0 a Buk can therefore ship a usable `Schedule` only when it knows the principal DID of
> the target VAE that `run_as` names.

The note is informative: it states a consequence of the scope of BPA 1.0 and changes no
requirement and no vector. The older sentence of the same clause — a Buk that cannot know the
principal declares a configuration entry and its installer writes the schedule — describes an
implementation that also claims the part `PackageAdministration`.

## Changes since BPA 1.0-rc12

These are the changes of 1.0-rc13; its notes (`release/1.0-rc13/notes.md`) give each need with
its decision, its finding and its vectors. 26 clauses were changed in place, no clause was
added, and none moved between BPA 1.0 and the optional parts; 79 vectors were added and 8
superseded.

| Area | Clauses | Change |
|---|---|---|
| Pending changes (LV-21) | STD-TXN-060, STD-TXN-081, STD-PROTO-014 | a decision, a withdrawal or a reassignment of a pending change that has ended is refused with `FLOW.TRANSITION_NOT_ALLOWED` and the details `{pending_change_id, state}`; the state is established first and stays |
| UBTP `reassign` | STD-PROTO-014, STD-LGS-041 | the work request `reassign {pending_change_id, to, comment?}` with the permission `change.approve` |
| Workflows and deferred requests | STD-TXN-090, STD-ISA-056 | `defer: true` on an `action` step; an instance keeps the role and the principal kind it was started with; a deferred `run.workflow` creates its instance in the commit that applies the pending change |
| Serializable processes (LV-23) | STD-TXN-022, STD-ISA-037, STD-CONF-005 | the read set holds the results of `read.balance` and `search.query`; a function of a logic asset may state `serializable: true` |
| Packages | STD-PKG-003, STD-PKG-020, STD-PKG-022, STD-PKG-030, STD-PKG-051, STD-CLS-050 | scenario steps with a `role`, a deferring `call` and the decision steps `approve`, `reject`, `reassign`; a scenario with a clock runs on a `feature` branch of its sandbox, and a scenario that defers or decides states a `clock`; a change of `ui` or `description` of a port alone is an annotation; the merge of a Buk change set applies whole or not at all; an installation is recognised by the record its loader branch staged; the Buk permissions are policy actions |
| Classes and the generated UI | STD-CLS-003, STD-LGS-043, STD-ERR-001, STD-LGS-030 | `ui.hidden` and `ui.label` of a port; approval evidence on the commits of started workflow instances; `field` or `fields` in the details of an error |
| Access policies | STD-ISA-005, STD-LGS-020, STD-LGS-041, STD-PROTO-015, STD-TXN-091 | every authorization action and named permission is an action of the policy language of the implementation; origin keys in the authorization context; **a branch that is not protected is governed by the policy set of the protected line it merges into**, a protected branch by the policy objects at its head; one role per principal and request; `class` and `dispatch` are `read` on the class; who works a task is decided by its assignment |
| Schedules and durable work | STD-TXN-095, STD-TXN-093, STD-TXN-051 | `fire_schedule` takes the host's context and grants of `run_as`; one `job_dead` task per dead job; the attempt number of the compensation key |

The standard defines no policy language, so the rules on access policies are normative text
without vectors (the grants of a vector stand in for the policy set, STD-ISA-005).

## Not part of BPA 1.0

- **The optional parts** (STD-CONF-006, DEC-117): 19 clauses in 12 parts — Dialogues, Erasure,
  Masking, Notifications, Overlays, PackageAdministration, Paths, Quarantine, Relations, Replay,
  Rest, Search — with 177 vectors. They are published with the release under `spec/parts/` and
  counted apart in `coverage.md` and the manifest; an implementation may claim a part in
  addition to a profile.
- **Deferred needs**, as 1.0-rc13 left them (its notes, "Not written into this candidate"): a
  declared reaction of the subject when its pending change is rejected (`on_rejected`, LV-19), a
  key-reference type for the parameters of a port, and retiring a port or adding guards to one
  over a period of notice (the rest of LV-16). A later version of the standard takes them up.

## Superseded vectors

No vector is superseded by this release. The 29 entries of `vectors/superseded.txt` are those of
1.0-rc13: 21 superseded by the candidates up to 1.0-rc12 and the 8 that 1.0-rc13 superseded for
finding LV-21 (VER-CONF-2193, -2194, -2195, -2198, -2200, -2208, -2210, -2838; replaced by
VER-CONF-6927…6933 and VER-CONF-6962).

## Errata

The erratum of the 1.0-rc12 release notes that the notes of 1.0-rc13 record (DEC-119 item 3,
the authority-relative form of a URI) stands: STD-ADDR-001 and VER-CONF-5218 govern. No erratum
was raised against 1.0-rc13 while it was open, and none is open against this release.

| Date | Finding | Erratum |
|---|---|---|
| — | — | none |

## Conformance of the reference implementation

The kernel claims BPA 1.0 in the profiles Core, Bitemporal, Ledger, Proof, Governance and
Protocol and claims no optional part. `forge conform --standard 1.0.0` — the six profiles are
its default (DEC-130) — over the 2,832 vector files passes 2,626 vectors, fails 0 and reports
206 as not applicable, in memory and on PostgreSQL 16 with identical results per vector. The
206 are the 177 vectors of the optional parts and the 29 superseded vectors. So 2,626 of the
2,626 vectors of BPA 1.0 pass: the claim of the reference implementation covers every clause
of BPA 1.0 that has a vector. The 7 vectors of STD-CLS-023 (VER-CONF-0770…0776, view
resolution) are among them: the conformance adapter performs the operation `resolve_view` with
the view resolution of the kernel (DEC-130).

## Known limits

- **Policies.** The rules of STD-ISA-005 on policy sets have no vector; they are verified by the
  security suite of an implementation.
- **L2.** The reference model executes host programs only.
- **Vector identifiers.** The block VER-CONF-6600…6999 of further ranges is allocated in full; a
  later release needs a new block in the numbering registry.
- **Schedules in Buks.** See the informative note on STD-TXN-095 above.
- **Reference implementation.** The view payloads the Server builds for its generated user
  interface name their modes `detail`, `form` and `list`; the modes of STD-CLS-023 are those of
  the adapter operation `resolve_view`.

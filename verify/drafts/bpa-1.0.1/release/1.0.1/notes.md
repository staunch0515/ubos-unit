# BPA 1.0.1 — Release notes (DRAFT)

> **Draft.** Written before the owner signed `bpa-v1.0.0`; nothing of it is released. The
> decision numbers `DEC-nnn` of the release itself are left open. The figures are those of the
> scratch build of the draft (`verify/drafts/bpa-1.0.1/apply.py`).

BPA 1.0.1 is an erratum of BPA 1.0 (STD-CONF-030, FR-STD-012; PH-4 step 1, EXIT-4-16). It
corrects seven findings that building on BPA 1.0 produced: two from the security review of
PH-3 and the cross-package review of PH-4, five from the two Buks of PH-4. **No clause is added
or removed, and no vector of BPA 1.0 is edited:** the 2,626 vector files of BPA 1.0 are on disk
as released, 2,625 of them are vectors of BPA 1.0.1, and one is superseded. BPA 1.0 stays as
released and tagged.

## Content

| Item | Value |
|---|---|
| Profiles | Core, Bitemporal, Ledger, Proof, Governance, Protocol |
| Clauses | 255, the scope of BPA 1.0 (`scope.json`); the 12 optional parts and their 19 clauses as in BPA 1.0 |
| Clauses whose text changed | 12: STD-ISA-005, STD-ISA-050, STD-ISA-056, STD-PROTO-001, STD-PROTO-010, STD-PROTO-014, STD-TXN-060, STD-CLS-003, STD-CLS-050, STD-LGS-031, STD-LGS-041, STD-PKG-022 |
| Schemas | 81: one new (`DAT-PendingChangeNotice`), two with one new optional member each (`DAT-PortDecl.on_end`, `DAT-PendingChange.end_failed`), 78 unchanged |
| MUST clauses with a vector range | 217, 217 covered (`coverage.md`) |
| Vectors | 2,670 in BPA 1.0.1 (2,625 of BPA 1.0 and 45 new) and 177 in the optional parts |
| Superseded vectors | 1 of BPA 1.0 (below), 30 in all (`vectors/superseded.txt`) |
| Error codes | those of BPA 1.0; no code is added |
| Instruction catalogue | ABI 1.0, unchanged |

## Superseded vector

| Vector | Clause | Why | Replaced by |
|---|---|---|---|
| VER-CONF-5460 | STD-PROTO-010 | its port call leaves out a required parameter; the call is refused before its logic runs (erratum 4), so the error details and the metering it expected no longer arise | VER-CONF-5464 |

## Errata

| # | Erratum | Clauses | Vectors | What an implementation of BPA 1.0 has to change |
|---|---|---|---|---|
| 1 | An object the principal may not see is answered exactly as an object that does not exist: the same code, message and details (DEC-134) | STD-ISA-005, STD-PROTO-001 | new VER-CONF-3046…3049, 5415…5417 | the text of the details where it differed |
| 2 | The end of a pending change — applied, rejected, withdrawn, expired, invalidated — and a reassignment are told to a port the asking port declares (`on_end`); the notice names who decided and when (FR-FLOW-047) | STD-TXN-060, STD-CLS-003, STD-CLS-050 | new VER-CONF-6940…6946, 6655…6659, 6951 | new behaviour; a model that declares no `on_end` behaves as under BPA 1.0 |
| 3 | The label and the description of a parameter, and the default of a parameter that is not required, are annotations: a change of them is `additive` (DEC-139 item 1) | STD-CLS-050 | new VER-CONF-6609…6614 | the classification of such a change |
| 4 | The parameters of a port call are checked against the declaration before decisions, guards and logic (DEC-139 item 4) | STD-ISA-050, STD-PROTO-010 | new VER-CONF-3415…3423, 5464; superseded VER-CONF-5460 | the check |
| 5 | Stated: the decisions of a port called on an object the process has already written are not evaluated (DEC-139 item 5) | STD-LGS-031, STD-ISA-050 | new VER-CONF-5085…5087 | nothing: BPA 1.0 implementations that pass its vectors behave so |
| 6 | The directory holds every role of a principal; one role per request stays (DEC-140 item 3) | STD-LGS-041, STD-ISA-005 | new VER-CONF-6975…6977 | nothing |
| 7 | The start of a workflow is decided for the workflow definition, over the protocol and from logic; a grant a Buk ships covers that Buk's definitions (DEC-141 item 1, DEC-142) | STD-ISA-005, STD-PROTO-014, STD-ISA-056, STD-PKG-022 | new VER-CONF-6968…6970 | the resource of the decision, where it was the branch |

## Compatibility

- **Models and packages.** Every model and every package that is valid under BPA 1.0 is valid
  under BPA 1.0.1 and means the same, with one exception: a port call that gives a value of
  another type than the port declares, or leaves out a required parameter without a default,
  is refused (erratum 4). Under BPA 1.0 such a call reached the logic.
- **Vectors.** An implementation that passes BPA 1.0 passes 2,625 of the 2,670 vectors without
  a change. The 45 new vectors need errata 1, 2, 3, 4 and 7; those of errata 5 and 6 pass on an
  implementation of BPA 1.0.
- **Claims.** A claim of BPA 1.0 stays a claim of BPA 1.0. A claim of BPA 1.0.1 passes the
  vectors of this release (STD-CONF-002).

## Deferred to BPA 1.1

- an approval rule that names a port (finding RM-2, DEC-139 item 3);
- `roles` as a member of the credentials of a session (DEC-140 item 3): in BPA 1.0.1 a set of
  roles per principal is an extension of the host;
- a check of `forge check` for a governed port called on an object the same process creates
  (finding RM-4).

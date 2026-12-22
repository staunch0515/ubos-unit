# PH-2 step 7b — schema evolution and lenses in the kernel

Part 7b of PH-2 step 7 (DEC-107). Notes for the step report of part 7f; the clauses are
those of BPA 1.0-rc11, whose text is frozen.

## 1. What was built

| Item | Where |
|---|---|
| Change classification, the nine lens operations, lens application, the totality check (pure) | `crates/ubos-model/src/lens.rs` |
| Steps of a class in the registry; `lens_body`, `current_body`; genesis class `Lens`; the body member `_archived` | `crates/ubos-model/src/lib.rs` |
| `change_class`, `schema_steps`, the check of committed lenses, reads and writes in a schema version, the evaluator of lens expressions | `crates/ubos-dvm/src/lenses.rs` |
| The base of an update and the sides of a merge in the current schema version | `crates/ubos-dvm/src/stateful.rs`, `crates/ubos-version/src/merge.rs` |
| Adapter operations `change_class` (stateful), `classify_change`, `apply_lens`, `check_lens`; `schema_steps` (kernel host API) | `crates/ubos-dvm/src/adapter.rs` |
| Persistence of the steps: settings key in memory, table `schema_step` on PostgreSQL | `crates/ubos-store/src/lib.rs`, `pg.rs`, migration `0028_schema_step.sql` |
| A validation whose result is `null` is not violated (finding F-9 of step 6, decided by STD-EXPR-003) | `crates/ubos-dvm/src/rules.rs` |

Rules of 1.0-rc11:

- **Never lowered.** `load_genesis` keeps the current declaration of a class when one at a
  lower schema version is loaded; `change_class` accepts the current version plus one only.
- **Additive step backward.** A step without a lens leaves out, backward, the fields the
  earlier version does not declare.
- **Lens in force after its object ends.** A step stores the body of its lens.
- **One-way lens.** A read or a write backward through it fails with `MODEL.LENS_REQUIRED`;
  `Engine::schema_reversible(class, from, to)` tells the Buk lifecycle (step 7c) whether the
  steps of an upgrade can be taken back.

`change_class` takes `dry_run: true`: the classification on the data of the branch without
effect, with `effective` and `error` (DSN-DVM-108 as far as the classification goes).

## 2. Results

| Check | Memory | PostgreSQL 16 |
|---|---|---|
| STD-CLS-050, vectors in 1.0-rc10 and 1.0-rc11 | 13 of 13 | 13 of 13 |
| STD-CLS-060 | 21 of 21 | 21 of 21 |
| STD-CLS-061 | 11 of 11 | 11 of 11 |
| STD-CLS-062 | 6 of 6 | 6 of 6 |
| Vectors of 1.0-rc11 only, through a Buk upgrade (VER-CONF-6500…6503, -6521, -6525) | not applicable: `buk_trust` is an operation of step 7c | same |
| `crates/ubos-dvm/tests/lenses.rs` | 6 of 6 | 6 of 6 |
| `cargo test --workspace` | 283 pass, 0 fail | 283 pass, 0 fail |

Runner reports: `runs/7b-lens-memory.json`, `runs/7b-lens-postgres.json` (the 57 vectors
that name one of the four clauses). The conformance test of `ubos-forge` claims the four
clauses on 1.0-rc10; its 51 vectors of them are the same files in 1.0-rc11.

## 3. Findings

| ID | Clause | Finding | Recommendation |
|---|---|---|---|
| LN-1 | STD-CLS-050, -061 | Class declarations and their steps belong to the VAE, not to a branch. The `branch` of `change_class` selects the lens object and the versions the change is classified on; the change is then in force on every branch, and the current versions of other branches are not sampled. FR-MODEL-084, -085 and DSN-DVM-124 speak of the schema of the target branch and of merging the model first. | Say in the clause that a class change is VAE-wide and classify on the protected branches as well as on the branch named; or version the model per branch (a larger change). Owner decision. |
| LN-2 | STD-CLS-050, -062 | Only the versions of the changed class itself are sampled, and a version carries the schema version of its own class. A change of a parent's fields changes the effective fields of its subclasses without a step of theirs: their versions are neither checked nor lensed. | A clause: a class change steps every subclass that inherits the changed fields, or is refused while such subclasses have instances. |
| LN-3 | STD-CLS-061 | The lenses apply to `read`, to the base of an update and to a merge. `query`, `list_objects`, `history`, `read_range`, views, the reads of a process, `old` of a validation and the field indexes give or use the stored body. The reference model does the same. | Name the reads in the clause; then lens them in the kernel and re-index on a step. |
| LN-4 | STD-CLS-061 | An `end` of an object whose head is stored in an older schema version: the reference model writes the end with the stored body under the current schema version; the kernel writes the body in the current schema version. No vector sees the difference. | Fix the model. |
| LN-5 | STD-CLS-061 | A change that names a `schema_version` above the current one is accepted unchanged by the reference model; the kernel refuses it with `MODEL.INVALID_VALUE`. | State the refusal in the clause, with a vector. |
| LN-6 | STD-PROOF (archive) | An exported archive carries the class declarations but not the steps: an imported VAE reads older versions as they are stored. | Add the steps to the archive manifest. |
| LN-7 | STD-EXPR-003, STD-LGS-030 (F-9 of step 6) | STD-EXPR-003 says a validation whose result is `null` is not violated; the reference model and, until now, the kernel counted it as violated. The kernel now follows STD-EXPR-003 for validations (a rule that is false or cannot be evaluated is violated, STD-LGS-030); no vector depends on it. Invariants are unchanged: the clause names validations only. | Align the model, add a vector, and decide the same question for invariants. |
| LN-8 | DSN-DVM-121, -122 | The design composes a chain into one cached operation list and marks a read with the source schema version; the kernel applies the steps one after the other and, as the clause says, returns the schema version the body is given in. | Phase notes on the two items; compose and cache when a benchmark asks for it. |
| LN-9 | STD-CLS-050 | Loading a declaration with a higher schema version is not a class change and leaves no step: versions stored before are read as stored, whatever the declarations differ in. The reference model's `load_genesis` also lowers a schema version; the kernel does not. | State both in the clause: genesis loading never lowers, and raising a schema version outside `change_class` is refused or defined. |
| LN-10 | STD-CLS-062 | Values are generated for scalar types only. When a required field has a type without generated values (reference, list, a custom value type), no body is generated at all and the check rests on the stored versions; with none stored a lens passes with `generated: 0`. | Generate values for the remaining types, or report `total: false` when nothing was checked. |

## 4. Open

- The six vectors of 1.0-rc11 that reach the clauses through a Buk upgrade (step 7c).
- DSN-DVM-108 beyond the classification: affected descendants, extensions, sheets, views,
  logic assets and instance counts per branch.
- DSN-DVM-123 and FR-MODEL-087: the migration process of a breaking change; the kernel
  refuses the change with `MODEL.MIGRATION_REQUIRED`.
- L2 residual functions of lenses (`LOGIC.NOT_AVAILABLE`, as the clause says).
- The table `schema_step` is not yet in the data design (`40-systems/01-dvm/04-data.md`),
  and DSN-DVM-120…124 have no phase note for this step.

# PH-2 step 7d — `forge new`, `pack`, `sign` and `verify`

Part 7d of PH-2 step 7 (DEC-107, trimmed by DEC-108). Notes for the step report of part
7f. The commands are built on the package functions of the kernel (part 7c,
`7c-packages.md` §5); the clauses are those of BPA 1.0-rc11.

Out of scope by DEC-108 (PH-3): the base ontology as a Buk (FR-MODEL-094), OpenAPI export
(FR-MODEL-103), the Forge service of the node, `forge install` and publishing.

## 1. What was built

| Item | Where |
|---|---|
| The mapping of a project to the manifest and the items of a Buk; `pack`, `sign`, `verify`; the scaffold of `forge new` | `crates/ubos-forge/src/pack.rs` |
| The commands `new`, `pack`, `sign`, `verify` with `--json` and exit status 0, 1, 2 | `crates/ubos-forge/src/main.rs` |
| The table `[buk]` of `forge.toml`; `lenses` in `model/` | `crates/ubos-forge/src/project.rs` |
| `forge check`: the lenses (STD-CLS-060) and, with `[buk]`, the manifest and the items (stage `package`); a seed change may carry `branch_kinds` | `crates/ubos-forge/src/check.rs` |
| `forge test`: tests of `kind: buk`, the scenarios of the Buk | `crates/ubos-forge/src/test.rs` |
| The end-to-end test | `crates/ubos-forge/tests/buk.rs` |

### The project layout

The layout of DSN-FRG-002 is kept; no second layout exists. `forge init` still writes the
PH-1 skeleton (no Buk manifest); `forge new` writes a Buk project in the same folders.

| Source | Item of the archive | Path |
|---|---|---|
| `forge.toml`: `[buk]` (`publisher`, `namespaces`, `dependencies`, `capabilities`, `configuration`, `licence`, `description`, `genesis`), with `name` and `version` of `[project]` and the ABI range `^<abi>` where `[buk]` does not state them | the manifest (`DAT-PkgManifest`) | — |
| `model/`, `classes` | `class` | `classes/<class>` |
| `model/`, `lenses: [{class, from, to, ops}]` | `object` of the class `Lens` and the `migration` that names it | `lenses/<class>-<to>`, `migrations/<class>-<to>` |
| `logic/`, `assets` | `object` of the class `Logic` | `logic/<name>` |
| `views/`, `sheets/`: `objects: [{object_id, class, slug, body}]` | `object` | `<folder>/<slug>` |
| `seed/`, `changes` with `op: create`, optional `valid` and `branch_kinds` | `seed` | `seed/<slug>` |
| `tests/`, tests of `kind: buk` | `scenario` | `scenarios/<name>` |

`DAT-BukManifest` and `DAT-BukVerificationRecord` of the Forge data design are superseded
by `DAT-PkgManifest` and `DAT-PkgVerification`. The old form that existing projects use
is `forge.toml` with `[project]` only: it loads, checks and tests as before, and
`forge pack` refuses it with `PKG.MANIFEST_INVALID` and names the table.

### The commands

```
forge new <name> [--dir <dir>] [--publisher <did>] [--json]
forge pack [<project dir>] [--out <archive file>] [--json]
forge sign <archive file> --key <file with 64 hex chars> [--did <did or key id>]
           [--out <archive file>] [--publisher <DID document file>] [--json]
forge verify <archive file> [--previous <archive file>] [--deps <archive file>,...]
           [--publishers <DID documents file>] [--out <record file>]
           [--key <file with 64 hex chars>] [--at <instant>] [--json]
```

- **`new`** writes five files: `forge.toml`, `model/<last label>.yaml` (a class
  `<Last>Item` with the fields `title` and `quantity` and the validation
  `quantity_positive`), `seed/sample.yaml`, `tests/<last label>.yaml` (one scenario of
  `kind: buk`: it reads the seed, creates an object, and expects `RULE.VALIDATION_FAILED`
  for one that breaks the rule) and `docs/README.md`. The manifest is checked before a
  file is written.
- **`pack`** runs `forge check` first and packs nothing when it reports an error. The
  file (`dist/<name>-<version>.buk` by default) is the canonical JSON of the archive
  `{format, manifest, items, content, root, signatures}`; nothing of the time or the
  machine enters it.
- **`sign`** takes the key file format Forge already has (`--key` of `forge test` and
  `forge conform`: the 32-byte Ed25519 seed as 64 hexadecimal characters). The key
  identifier is `<publisher>#k1` unless `--did` gives a key identifier or a DID; a DID
  other than the publisher of the manifest is refused. `--publisher` writes the DID
  document for `buk_trust` and for `forge verify --publishers`.
- **`verify`** runs `buk_verify` on an in-memory adapter, prints the ten checks (`ok` or
  `FAIL` with the findings), writes the record (`<archive>.verification.json` by default)
  and ends with exit status 1 when the status is `not_verified`. The record is what
  `buk_install` takes in `verifications`.

## 2. Results

`crates/ubos-forge/tests/buk.rs` (VER-CONF-8424), in memory:

| Test | Result |
|---|---|
| `a_scaffolded_buk_is_packed_signed_verified_installed_and_upgraded` | pass |
| `a_project_without_a_buk_table_is_not_packed` | pass |

The first test drives the `forge` binary: `new acme.leave` → `check` → `test` → `pack`
twice (the two files are equal byte by byte, the index ordered by path) → `verify` of the
unsigned archive (exit status 1, `FAIL signature`) → `sign` → `verify` (ten checks in the
order of STD-PKG-050, `verified`). An in-memory VAE trusts the publisher, refuses the
archive on `main` without the record (`PKG.NOT_VERIFIED`) and installs it with the record
through a change set; the class, its validation and the seed are in force. Version 0.2.0
adds a required field `priority` with the lens `{op: default, field: priority, value:
normal}` and a view; after `check`, `test`, `pack`, `sign` and `verify --previous` the VAE
upgrades; the object written under version 1 reads as `{title, quantity, priority:
normal}` and, with `schema_version: 1`, as it was written; a new object without
`priority` is refused; the view is installed.

A project of `forge init` with a `[buk]` table added (a class with a port, a `Logic`
asset with the capability `read`, a seed) was packed, signed and verified by hand: ten
checks pass, including `logic`. It is not part of the automated test.

| Check | Result |
|---|---|
| `cargo fmt --all --check` | clean |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | clean |
| `python3 docs/tools/check_deps.py` | 0 errors |
| `python3 crates/ubos-sdk/tools/gen_registry.py --check` | up to date |
| `cargo test --workspace`, in memory | 292 pass, 0 fail |
| `cargo test -p ubos-forge` with `UBOS_TEST_DATABASE` (PostgreSQL 16) | 10 pass, 0 fail. The new commands do not touch a database (the clean VAE and the VAE of the test are in memory); the run covers the changed fixture of `forge test` (`scenarios_postgres.rs`) |
| `bash docs/tools/regen_all.sh` | errors 0 ×3, 0 warnings, 0 Must gaps |

## 3. Findings

| ID | Item | Finding | Recommendation |
|---|---|---|---|
| FG-1 | DSN-FRG-201, STD-PKG-003 | Forge has two scenario forms: the PH-1 test `kind: scenario` (adapter operations with vector-style expectations) and the scenario of a Buk (`do: commit | call | read`). Only tests of the new `kind: buk` are shipped in the archive; the others stay developer tests. | Keep both; the `leave` Buk writes what an installer must see as `kind: buk`. |
| FG-2 | DSN-FRG-203, STD-PKG-020 | `forge test` runs a `kind: buk` test on its PH-1 fixture: the classes are loaded as genesis classes, every seed change is committed on `main` whatever its `branch_kinds`, nothing is gated by an installation record, configuration values cannot be given (such a test fails with a reason), and `object` of a read step is taken as an object identifier (the kernel also resolves a `ubos://` reference). The faithful run is `forge verify`, which installs the archive in a clean VAE. | Build the fixture of `forge test` by installing the packed archive, once the trial of an installation is cheap (PK-2). |
| FG-3 | STD-PKG-050, STD-CONF-005 | `forge verify` signs the record with the node key of the conformance convention (seed `01` × 32, public by definition) unless `--key` is given. A VAE whose node keeps that key — every in-memory adapter and a development Server — admits such a record on `main`; anyone can produce one. With `--key` the key changes but the signer is still the convention DID `did:ubos:acme:01900000-0000-7000-8000-000000000001`, because the node DID of a store is a constant; two verifiers cannot be told apart by DID. | Give `buk_verify` a signer (DID and key) instead of the node of the calling engine; until then a production VAE trusts a verifier key explicitly (`buk_trust`, role `verifier`) and CI passes `--key`. Extends PK-11. |
| FG-4 | STD-PKG-003 | An archive has no item for a custom value type. A project that declares `value_types` in `model/` is refused by `forge pack`. | A kind `value_type` in a later release, or the statement that a Buk declares classes only. |
| FG-5 | DSN-FRG-304 | The signatures are a member of the archive file. `forge pack` replaces the file, so packing again after signing drops the signatures (the root is unchanged). The statement of DSN-FRG-304 (detached signatures in an archive trailer, `did:ubos`, Sigstore) is not what the standard defines. | CI signs after the last pack; reword DSN-FRG-304 with the next revision of the Forge design. |
| FG-6 | DSN-FRG-302 | A seed change without `valid` is packed with `valid.from` = 2026-01-01, the date of the fixed clock of `forge test`, so that the archive does not depend on the day it is packed; without `branch_kinds` it is installed on `main`, `release`, `draft`, `feature` and `sandbox`. The scaffold writes both members out. The check of overlapping periods at pack time (acceptance 1) is not built; the kernel checks the seed when the installation is tried. | Decide whether a seed must state `valid`; then make the default an error. |
| FG-7 | DSN-FRG-101 | `forge check` still does not check the files of `views/` and `sheets/` (warning `later_gate`), while `forge pack` ships their `objects`. They are checked when `forge verify` or an installation applies them. | Check them in `forge check` by the trial of an installation (as FG-2). |
| FG-8 | STD-CLS (LN-1, PK-7) | Class names are VAE-wide. The scaffold names its class `<Last label>Item`; two Buks with the same last label collide at installation (`PKG.NAMESPACE_VIOLATION`). | Covered by the decision on LN-1; a developer renames the class. |
| FG-9 | DSN-FRG-301 | Reproducibility is shown on one machine (two packs, equal bytes). The comparison across operating systems and CPUs (SUITE-FRG-REPRO) is not run; the bytes depend on the YAML parser and on the canonical JSON of the kernel, not on the file system order (items are sorted by path). | Run the test on a second platform in CI when one is added. |
| FG-10 | DSN-FRG-303 | Forge writes no `forge.lock` and resolves nothing itself: `forge verify --deps` passes the given archives to the kernel, whose resolution is in the check `dependencies`. | Build `forge.lock` with `forge install` (PH-3). |
| FG-11 | IF-FRG-001 | The option parser of the project commands accepts any `--name value` pair and ignores names it does not know (as `check`, `types` and `test` did before): `--publisher` in place of `--publishers` at `forge verify` is not an error, the signature check then fails with `unknown publisher`. Exit status 3 (environment error) of IF-FRG-001 is used by no command; a file that cannot be read is exit status 2. | Refuse unknown options in one place for all project commands. |
| FG-12 | STD-PKG-050 | The clean VAE of `forge verify` does not enable the L2 host; an archive with `l2` logic was not tried. | Try it with the `leave` Buk if it ships `l2` logic; add `--l2` as `forge conform` has. |

## 4. Open points

- The Server has no HTTP or UBTP route for the package operations (open since part 7c);
  `forge install` is not built. An archive and its record are installed with
  `buk_install` of the kernel, as the test does.
- `docs/HANDOFF.md`, the status tables and the phase plan are left to the step that
  merges the parts.
- The project layout block of `40-systems/04-frg/04-data.md` §1 still describes
  `forge.toml` in the words of PH-1; the phase notes on DSN-FRG-002 and
  `DAT-BukManifest` state the present form.
- The `leave` Buk follows the path of the test: `forge new`, sources, `check`, `test`,
  `pack`, `sign`, `verify`, `buk_install`; its second version ships a lens.

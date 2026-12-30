# 01 — `forge.toml` and the layout of a project

A Buk is developed as a **Forge project**: a directory with the file `forge.toml` and a
fixed set of source folders. `forge check`, `forge test` and `forge pack` read the same
files; nothing else is configured anywhere.

```
my-buk/
  forge.toml        the project and the manifest of the Buk
  model/            classes (chapter 02), lenses (chapter 09)
  sheets/           lifecycles, policies, governance sheets, workflows, schedules (03, 04, 05)
  logic/            logic assets (chapter 06)
  seed/             objects installed with the Buk (chapter 07)
  tests/            tests and the scenarios the Buk ships (chapter 08)
  views/            view objects
  docs/             free documentation; not read by Forge
```

`forge new <name>` writes a project that passes `forge check`, `forge test` and
`forge pack` as written; start from it or from an example of this reference.

## 1. The file

<!-- quote: examples/a-catalog/forge.toml -->
```toml
[project]
name = "ref.catalog"
version = "1.0.0"
vae = "acme"
abi = "1.0"
branch = "main"

[buk]
publisher = "did:web:reference.ubos.example"
abi = "^1.0"
namespaces = ["ref.catalog"]
capabilities = ["read", "commit"]
licence = "Apache-2.0"
description = "A product catalogue: suppliers and products, with every field type the reference explains"
```

<a id="kw-forge-tables"></a>
### Tables

| Table | Required | Meaning |
|---|---|---|
| `project` | yes | the project: its name, version and the settings of Forge. A file without `[project]` is not a project |
| `buk` | for a Buk | the manifest of the Buk (`DAT-PkgManifest`, STD-PKG-001). Without `[buk]` the project still loads and its tests of the kinds `unit`, `port`, `property` and `scenario` run, but nothing is packed, the files of `sheets/` and `views/` are not checked (warning `later_gate`) and tests of `kind: buk` cannot run. A Buk always has `[buk]` |

<a id="kw-forge-project"></a>
### `[project]`

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `name` | text | yes | — | name of the project and, unless `[buk]` states another, of the Buk: lowercase labels joined by dots (`ref.catalog`, `leave`). Each label matches `[a-z][a-z0-9-]{0,62}`; at most eight labels |
| `version` | text | no | `0.1.0` | semantic version `MAJOR.MINOR.PATCH` of the Buk |
| `vae` | text | no | `acme` | the authority of the VAE the Buk is built for. It is the middle part of every canonical URI in the sources: `ubos://acme/Supplier/acm-001`. Use one value in `forge.toml`, the model, the seed and the logic |
| `abi` | text | no | `1.0` | the ABI version of the logic assets. Every asset of `logic/` must state the same `abi`, or `forge check` reports the finding `abi` |
| `branch` | text | no | `main` | the branch the generated types of `forge types` are versioned for |

<a id="kw-forge-buk"></a>
### `[buk]` — the manifest

Unknown members are refused (`PKG.MANIFEST_INVALID`, `unknown member`).

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `name` | text | no | `project.name` | name of the Buk, in the form above |
| `version` | text | no | `project.version` | semantic version of the Buk |
| `publisher` | text | yes | — | the DID of the publisher (`did:web:example.com`). `forge sign` signs the archive with a key of this DID |
| `abi` | text | no | `^` + `project.abi` | the range of ABI versions the Buk runs on (ranges: STD-PKG-010). `^1.0` admits 1.0 and every later 1.x |
| `namespaces` | list of text | yes | — | the namespaces the Buk owns. Every class of the Buk has a `namespace` that is one of them or lies below one (`ref.catalog`, `ref.catalog.stock`); otherwise `PKG.NAMESPACE_VIOLATION` |
| `capabilities` | list of text | no | `[]` | the instruction families the logic of the Buk may use: `read`, `search`, `commit`, `run`, `emit`, `call`, `ask`. Every capability a logic asset lists in its own `capabilities` must be listed here; `forge verify` fails the check `capabilities` otherwise |
| `dependencies` | list | no | `[]` | the Buks this one needs, as `[[buk.dependencies]]` tables |
| `configuration` | list | no | `[]` | configuration entries, as `[[buk.configuration]]` tables |
| `licence` | text | yes | — | licence of the Buk, an SPDX identifier or `LicenseRef-…` |
| `description` | text | yes | — | one paragraph that says what the Buk does |
| `genesis` | boolean | no | `false` | marks a Buk that is part of the kernel's own model. A business Buk never sets it |

<a id="kw-forge-buk-dependency"></a>
### `[[buk.dependencies]]`

```toml
[[buk.dependencies]]
name = "leave"
range = "^2.0"
```

| Key | Type | Required | Meaning |
|---|---|---|---|
| `name` | text | yes | name of the Buk depended on; not the Buk itself, each name once |
| `range` | text | yes | the versions accepted: comparators separated by spaces that all hold — `=V`, `>V`, `>=V`, `<V`, `<=V`, `^V`, `~V`, `*` (STD-PKG-010) |

An entry has exactly these two members.

**A limit of Forge today:** `forge check` and `forge test` install the archive of the
project alone, without the Buks it depends on. A project that declares a dependency
therefore fails both at the trial installation; only `forge verify --deps <archives>`
checks it. The examples of this reference and the two sample Buks declare no
dependency (`buks/rooms` reads nothing of `buks/leave`).

<a id="kw-forge-buk-configuration"></a>
### `[[buk.configuration]]`

| Key | Type | Required | Meaning |
|---|---|---|---|
| `name` | text | yes | name of the entry, once per manifest |
| `type` | text | yes | value type of the entry ([chapter 02](02-model.md), value types) |
| `description` | text | yes | what the value means |
| `required` | boolean | no | an installation needs a value (`PKG.CONFIGURATION_INCOMPLETE`) |
| `constraints` | map | no | constraints of the value, as for a field |
| `classes` | list of text | no | the classes the entry applies to |

The manifest accepts the entries, and a test of `kind: buk` can set values with
`configuration` ([chapter 08](08-tests.md)). The configuration of an installed Buk is defined by
STD-PKG-024, which belongs to the optional part `PackageAdministration` and **is not part
of BPA 1.0**: do not build a Buk that depends on a configuration value. Keep settings in
an object of the Buk instead (a "policy" object with ports that change it, as the one
`RoomsPolicy` object of `buks/rooms`).

## 2. The source folders

<a id="kw-forge-folders"></a>

| Folder | Holds | Packed as |
|---|---|---|
| `model` | class declarations and lenses | `class` items; a lens as an object of the class `Lens` with its `migration` |
| `sheets` | objects of the configuration classes: `Lifecycle`, `Policy`, `GovernanceSheet`, `WorkflowDefinition`, `Schedule`, … | `object` items |
| `logic` | logic assets | objects of the class `Logic` |
| `views` | view objects | `object` items |
| `seed` | seed changes | `seed` items |
| `tests` | tests; those of `kind: buk` are shipped | `scenario` items |
| `components` | L3 components; not an item of a Buk in BPA 1.0 — `forge check` warns `later_gate` and does not check the files | — |
| `docs` | free documentation | — |

Forge reads every file with the extension `.yaml`, `.yml` or `.json` in a folder and its
subfolders, in the order of the file names. A file that does not parse is the finding
`parse` with its line. Other files (a `README.md`) are ignored.

<a id="kw-forge-file-keys"></a>
### The shape of a source file

Each file holds one map with a list under the key of its folder:

| Key | Folder | Items |
|---|---|---|
| `classes` | `model/` | class declarations ([chapter 02](02-model.md)) |
| `lenses` | `model/`, next to `classes` | lenses ([chapter 09](09-upgrades.md)) |
| `value_types` | `model/`, next to `classes` | custom value types. **Not for a Buk:** a custom value type is not an item of the archive `ubos.buk.v1`, and `forge pack` refuses a project that declares one |
| `assets` | `logic/` | logic assets ([chapter 06](06-logic.md)) |
| `changes` | `seed/` | seed changes ([chapter 07](07-seed.md)) |
| `tests` | `tests/` | tests ([chapter 08](08-tests.md)) |
| `objects` | `sheets/`, `views/` | objects `{object_id, class, slug, body}` ([chapter 07](07-seed.md)) |

A file of `model/`, `logic/`, `seed/` or `tests/` may also be the bare list, or one item.
Several files may feed one folder; split them as you like (`sheets/lifecycle.yaml`,
`sheets/access.yaml`).

## 3. The commands

| Command | What it does |
|---|---|
| `forge new <name>` | writes a new Buk project |
| `forge check [dir]` | every static check in one run: parse, model, logic (type checks and static analysis), port implementations, lenses, then — for a project with `[buk]` — packs the archive and installs it in a clean in-memory VAE as an installation would. A finding names its file, rule and stage. Exit status 1 when a finding is an error |
| `forge test [dir]` | runs every test of `tests/` ([chapter 08](08-tests.md)) |
| `forge types [dir]` | writes typed client code for the classes and ports |
| `forge pack [dir] --out <file>` | writes the unsigned archive; the same sources give the same bytes |
| `forge sign <archive> --key <file>` | signs the archive as the publisher |
| `forge verify <archive>` | makes the signed verification record: archive, signature, ABI, capabilities, documentation, namespaces, dependencies, lenses, logic, scenarios |

The check `documentation` of `forge verify` fails when a class or a field has no `label`
or no `description`: write both for every class and every field from the start.

Standard: STD-PKG-001 (manifest), STD-PKG-002 and -003 (archive and items), STD-PKG-010
(ranges), STD-PKG-050 (verification). Forge: `DSN-FRG-002` (project), `DSN-FRG-101`
(check), `DSN-FRG-301` (pack).

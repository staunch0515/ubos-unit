---
id: UBS-SYS-FRG-02
title: Logic Forge — Design Requirements
status: draft
phase: PH-1
depends_on: [UBS-SYS-FRG-01]
---

# Logic Forge — Design Requirements (DSN-FRG-*)

| Range | Sub-area |
|---|---|
| DSN-FRG-0xx | CLI, project model and build |
| DSN-FRG-1xx | checks, types and verification records |
| DSN-FRG-2xx | tests, simulator and debugging |
| DSN-FRG-3xx | Buk packaging, dependencies, signing and verification |
| DSN-FRG-4xx | conformance runner |
| DSN-FRG-5xx | developer experience: dev environment, language server, docs, WASM toolchain |

## CLI, project model and build

### DSN-FRG-001 — The `forge` CLI
- **Statement:** The `forge` CLI MUST provide the commands `init`, `check`, `types`, `test`, `dev`, `simulate`, `replay`, `pack`, `sign`, `verify`, `install`, `publish`, `conform`, `docs`, `lsp` (FR-DEV-011). Every command MUST support `--json` output with a stable schema and meaningful exit codes (FR-DEV-012).
- **Rationale:** FR-DEV-011, FR-DEV-012.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** FRG
- **Personas:** PER-LogicDeveloper
- **Acceptance:**
  1. Given every command with `--json`, when output is validated against its schema, then it conforms.
- **Verification:** CONF
- **Origin:** FR-DEV-011, FR-DEV-012
- **Phase note:** PH-1 step 7b (DEC-060): `init`, `check`, `types`, `test` and `conform` exist, each with `--json` and exit status 0, 1 or 2; `dev` follows at gate 1b, the others with their phases. PH-2 step 7d (DEC-107, DEC-108): `new`, `pack`, `sign` and `verify` exist, each with `--json` and exit status 0, 1 or 2 (IF-FRG-007…010); `init` stays as the scaffold of a project without a Buk manifest. `replay`, `install`, `docs` and `lsp` follow in PH-3, `publish` in PH-4.

### DSN-FRG-002 — Project model
- **Statement:** A Forge project MUST be a directory with `forge.toml` and source folders `model/`, `sheets/`, `logic/`, `components/`, `views/`, `seed/`, `tests/`, `docs/`. Sources MUST be text formats (YAML or the textual grammars) so that they diff and merge in Git.
- **Rationale:** Git-friendly development next to branch-based governance.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** FRG
- **Personas:** PER-LogicDeveloper
- **Acceptance:**
  1. Given `forge init`, when run, then the skeleton passes `forge check`.
- **Verification:** CONF
- **Origin:** FR-DEV-011, FR-PKG-011
- **Phase note:** PH-1 step 7b (DEC-060): `forge.toml` and YAML (or JSON) sources under `model/`, `logic/`, `seed/`, `tests/`; `sheets/`, `components/`, `views/` and `docs/` are created by `forge init` and compiled from gate 1b. The skeleton passes `forge check` and `forge test`. PH-2 step 7d (DEC-107): the project is the source of a Buk in the same folders. The table `[buk]` of `forge.toml` holds the manifest in the form of `DAT-PkgManifest` (`publisher`, `namespaces`, `dependencies`, `capabilities`, `configuration`, `licence`, `description`; `name` and `version` are those of `[project]` and the ABI range is `^<abi>` where `[buk]` does not state them); a file of `model/` may state `lenses` beside `classes`; a seed change may carry `valid` and `branch_kinds`; a test of `kind: buk` is a scenario of the Buk (steps `do: commit | call | read`), run by `forge test` on a sandbox branch of its fixture; a file of `views/` or `sheets/` with `objects: [{object_id, class, slug, body}]` is packed as written and is still not checked by `forge check`. A project without `[buk]` (the PH-1 form of `forge init`) loads, checks and tests as before and is not packed. `forge check` checks the lenses (STD-CLS-060) and, with `[buk]`, the manifest and the items of the archive (stage `package`).

### DSN-FRG-003 — Incremental build graph
- **Statement:** The build MUST compute a content-addressed dependency graph over sources and cache compiled outputs by input hash, so that a one-file change rebuilds only its dependants (FR-DEV-013).
- **Rationale:** NR-PERF-016 developer loop.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** FRG
- **Personas:** PER-LogicDeveloper
- **Acceptance:**
  1. Given a 500-class project, when one script changes, then `forge check` completes within NR-PERF-016.
- **Verification:** BENCH
- **Origin:** FR-DEV-013, NR-PERF-016
- **Phase note:** Not needed at gate 1a (DEC-060): one pass checks a project in milliseconds; the content-addressed cache follows with `forge dev` at gate 1b, where the developer loop of NR-PERF-016 is measured. Since DEC-080: the developer loop measured at gate 1b (`forge check` of 500 classes in 0.3 s, step 17e) meets the acceptance with full passes; the content-addressed output cache follows after PH-1.

### DSN-FRG-004 — Same engine everywhere
- **Statement:** The CLI, the NOD-linked service (CTR-012) and the EXC verification service MUST use the same `ubos-forge` library version pinned to the kernel ABI, and produce identical findings for identical inputs.
- **Rationale:** CTR-012 guarantees.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** FRG
- **Personas:** PER-LogicDeveloper
- **Acceptance:**
  1. Given the same project, when checked by CLI and by the Forge service, then findings are identical.
- **Verification:** CONF
- **Origin:** CTR-012, NR-DET-002
- **Phase note:** PH-1 step 7b (DEC-060): `forge check` uses the class registry of `ubos-model` and the analyser of the verification gate of `ubos-dvm`, so its findings are the engine's; the NOD-linked service follows with gate 1b.

## Checks, types and verification records

### DSN-FRG-101 — Check pipeline
- **Statement:** `forge check` MUST run, in order: parse → model checks (linearization, narrowing, kinds; DSN-DVM-103, DSN-DVM-104) → sheet compilation and cascade ambiguity → decision table completeness → script type checks → static analysis (DSN-DVM-642) → lens totality → view resolution checks → seed data validation. All findings MUST be reported with file, line, rule and severity.
- **Rationale:** Earliest possible feedback.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** FRG
- **Personas:** PER-LogicDeveloper
- **Acceptance:**
  1. Given a project with one error per stage, when checked, then every error is reported in one run.
- **Verification:** CONF
- **Origin:** FR-LOGIC-042, FR-LOGIC-091, FR-RULE-042, FR-MODEL-086
- **Phase note:** PH-1 step 7b (DEC-060): parse → model → sheets and tables (warning: gate 1b) → scripts and static analysis → port implementations → seed data, every stage in one run; a project with one error per stage reports all of them (`verify/reports/forge-7b/`). Lens totality and view resolution follow with their gates.
- **Phase note:** PH-3 step 4 (DEC-120, findings FG-2, FG-7, LV-3): a project with the table `[buk]` is checked as the Buk it packs. After the stages that need no VAE, the archive is packed and installed in a clean in-memory VAE (the trial of an installation), so the objects of `sheets/` and `views/` and the seed are checked by the kernel that will apply them, and a finding names the source file. The warning `later_gate` remains for the files of `components/`, which are no item of an archive, and for a project without `[buk]`.

### DSN-FRG-102 — Type generation
- **Statement:** `forge types` MUST generate TypeScript and Rust types (and Python from PH-3) for classes, value types, ports, events and queries from a snapshot (FR-DEV-031), versioned per branch and model hash (FR-DEV-032).
- **Rationale:** FR-DEV-031, FR-DEV-032.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** FRG, SDK
- **Personas:** PER-IsvDeveloper
- **Acceptance:**
  1. Given generated TypeScript types, when an application uses a removed field, then the TypeScript compiler fails.
- **Verification:** CONF
- **Origin:** FR-DEV-031, FR-DEV-032
- **Phase note:** PH-1 step 7b (DEC-060): `types.ts` and `types.rs` for classes, value types and ports, with the branch and model hash in the header; Python follows in PH-3. PH-1 step 17d (DEC-078): the generated code is the typed API of DSN-SDK-012 over the SDKs' typed layers (typed reads, unions of a class and its subclasses, query builders, typed port calls). PH-1 step 17f: `forge types` also writes `model.json` (classes, fields with types and constraints, ports with parameters) for generic clients such as the engineering UI.

### DSN-FRG-103 — Verification records
- **Statement:** For each logic asset, Forge MUST produce a signed verification record (STD-CTX-023) binding the asset hash, ABI, passed checks, test results, coverage and inferred capabilities. Records MUST be signed with the verifier key (developer, CI or EXC service key).
- **Rationale:** FR-LOGIC-083, DSN-DVM-641.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** FRG
- **Personas:** PER-LogicDeveloper
- **Acceptance:**
  1. Given a verified asset, when the DVM activates it on `main`, then the record is accepted; with one byte changed, it is rejected.
- **Verification:** CONF, SEC
- **Origin:** FR-LOGIC-083, STD-CTX-023
- **Phase note:** PH-1 step 7b (DEC-060): `forge test` signs one record per asset with the verifier key (asset hash, ABI, static analysis, type check, capability and test checks, coverage in permille, inferred and declared capabilities); the DVM accepts Forge-signed records at activation with the install path of gate 1b.

### DSN-FRG-104 — Coverage gates
- **Statement:** Verification MUST enforce configurable coverage thresholds for scripts (branch coverage) and rules (rule and table-row coverage, FR-RULE-083), defaulting to 80% and 100% of decision-table rows for protected-branch activation.
- **Rationale:** FR-RULE-083, FR-LOGIC-083.
- **Priority:** Must · **Phase:** PH-5 · **Systems:** FRG
- **Personas:** PER-LogicDeveloper
- **Acceptance:**
  1. Given coverage at 70% with an 80% gate, when verifying, then no record is produced, and uncovered lines are listed.
- **Verification:** CONF
- **Origin:** FR-RULE-083, FR-LOGIC-083
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): not built in steps 0–6 and not needed by the trimmed step 7 or by the leave-request system (steps 21–23).
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): Studio and the developer tools beyond the Buk commands of Forge are not needed by small packages.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): Studio, the Forge language server, the debugger and the other developer tools beyond the Buk commands of Forge are not needed by the steps of UBS-PH-4 §11.

### DSN-FRG-105 — Lens verification
- **Statement:** Forge MUST verify lenses by totality analysis and by property tests that apply the lens to generated instances of the source schema and validate results against the target schema (FR-MODEL-086).
- **Rationale:** FR-MODEL-086.
- **Priority:** Must · **Phase:** PH-2 · **Systems:** FRG
- **Personas:** PER-BusinessArchitect
- **Acceptance:**
  1. Given a lens that produces an invalid value for 1 in 1,000 inputs, when verified, then a counter-example is reported.
- **Verification:** PROP
- **Origin:** FR-MODEL-086

## Tests, simulator and debugging

### DSN-FRG-201 — Test kinds
- **Statement:** The test framework MUST support unit tests of scripts and ports, rule tests for sheets and decision tables, scenario tests over multi-step processes, property tests, and conformance tests (FR-DEV-051). Tests MUST be written in YAML (declarative) or in the script language.
- **Rationale:** FR-DEV-051.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** FRG
- **Personas:** PER-LogicDeveloper
- **Acceptance:**
  1. Given one test of each kind, when `forge test` runs, then all execute against an in-process DVM.
- **Verification:** CONF
- **Origin:** FR-DEV-051, FR-RULE-081
- **Phase note:** PH-1 step 7b (DEC-060): `scenario`, `unit`, `port` and `property` tests in YAML against the in-memory VAE of the project; rule tests follow with the rules of gate 1b, conformance tests are `forge conform`.

### DSN-FRG-202 — Controlled time and randomness
- **Statement:** Tests MUST run with a controlled clock (settable, advanceable) and seeded entropy through the host-service traits (FR-DEV-052), and with mocked connectors and models.
- **Rationale:** FR-DEV-052.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** FRG
- **Personas:** PER-LogicDeveloper
- **Acceptance:**
  1. Given a test that advances time by 30 days, when a schedule is due, then it fires deterministically.
- **Verification:** CONF
- **Origin:** FR-DEV-052
- **Phase note:** PH-1 step 7b (DEC-060): the deterministic services of `ubos-dvm::host` (fixed clock set by the test and advanced by `advance` steps, seeded entropy, no connectors or models); mocked connectors follow with the connector runtime of gate 1b.

### DSN-FRG-203 — Reproducible test VAEs
- **Statement:** Test fixtures MUST be built from seed data into in-memory VAEs whose genesis and seed roots are reproducible (FR-DEV-022).
- **Rationale:** FR-DEV-022.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** FRG
- **Personas:** PER-LogicDeveloper
- **Acceptance:**
  1. Given the same seed, when built twice, then roots are equal.
- **Verification:** CONF
- **Origin:** FR-DEV-022
- **Phase note:** PH-1 step 7b (DEC-060): the fixture is built from the model and seed into an in-memory VAE; the report carries the genesis and seed roots, which repeat run after run.
- **Phase note:** PH-3 step 4 (DEC-120, findings FG-2, LV-3): a test of `kind: buk` runs on an installed fixture — a fresh VAE in which the packed archive is installed as an installation installs it (installation record, objects of `sheets/` and `views/`, seed by `branch_kinds`, a seed of a configuration class without a change set of its own) — and the kernel runs the scenario as `forge verify` and every installation run it (configuration values, labels and principals, a clock in an isolated sandbox). A test of `kind: scenario` asks for the same fixture with `fixture: installed`. The other tests keep the fixture of PH-1. A project whose tests all run on the installed fixture reports the roots of that fixture.

### DSN-FRG-204 — Test reports
- **Statement:** Test runs MUST produce JUnit XML and a JSON report with timings, coverage and failure diffs (FR-DEV-053).
- **Rationale:** FR-DEV-053.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** FRG
- **Personas:** PER-LogicDeveloper
- **Acceptance:**
  1. Given a CI run, when the report is uploaded, then standard CI systems display it.
- **Verification:** CONF
- **Origin:** FR-DEV-053
- **Phase note:** PH-1 step 7b (DEC-060): JSON (timings, roots, coverage per asset, failure diffs) and JUnit XML.

### DSN-FRG-205 — Simulator
- **Statement:** `forge simulate` MUST pull a history range from a VAE (with the user's permissions), replay its processes with changed logic or rules (FR-DEV-041), with external effects disabled (FR-DEV-042), and report changed outcomes (DSN-DVM-761).
- **Rationale:** FR-DEV-041, FR-DEV-042.
- **Priority:** Must · **Phase:** PH-2 · **Systems:** FRG
- **Personas:** PER-BusinessAnalyst
- **Acceptance:**
  1. Given a changed fee script and one month of history, when simulated, then every changed fee is listed with old and new values.
- **Verification:** CONF, SCN
- **Origin:** FR-DEV-041, FR-DEV-042, NR-PERF-017
- **Phase note:** PH-2 step 5c (DEC-103): `forge simulate --database … --source <branch> [--target <branch>] [--from] [--to] [--port] [--budget] [--logic]` is realised through the database: the command opens a VAE of a PostgreSQL database with the rights of the database user and has the kernel run `simulate` and `simulation_diff`; with `--logic` the logic assets of the source are candidates too. The report lists every call with its actual and simulated outcome and, for a changed call, the fields written differently with old and new values; exit status 0 when the selection was covered and nothing changed, 1 otherwise (IF-FRG-006). Not as stated: a VAE behind a Server is not reached over UBTP with the user's permissions — that path is the Forge service of the node (CTR-012, IF-FRG-002), not built yet; scenario mode and the benchmark of NR-PERF-017 are not built.

### DSN-FRG-206 — Execution traces and replay debugging
- **Statement:** Forge MUST display instruction traces (DSN-DVM-634) and support step-through replay with breakpoints on instructions and script lines (FR-DEV-091, FR-DEV-092).
- **Rationale:** FR-DEV-091, FR-DEV-092.
- **Priority:** Must · **Phase:** PH-5 · **Systems:** FRG
- **Personas:** PER-LogicDeveloper
- **Acceptance:**
  1. Given a failed production process journal, when replayed in the debugger, then the developer can step to the failing line.
- **Verification:** SCN
- **Origin:** FR-DEV-091, FR-DEV-092
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): Studio and Forge 1.0 (step 16 of UBS-PH-2 §11) are deferred.
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): Studio and the developer tools beyond the Buk commands of Forge are not needed by small packages.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): Studio, the Forge language server, the debugger and the other developer tools beyond the Buk commands of Forge are not needed by the steps of UBS-PH-4 §11.

## Buk packaging, dependencies, signing and verification

### DSN-FRG-301 — Buk archive
- **Statement:** `forge pack` MUST produce a canonical, content-addressed Buk archive (FR-PKG-012): a manifest (name, namespace, version, ABI range, dependencies, capabilities requested, licence terms, seed data), content organised as chunks addressed by hash, and a root hash over the manifest and content tree.
- **Rationale:** FR-PKG-011, FR-PKG-012.
- **Priority:** Must · **Phase:** PH-2 · **Systems:** FRG
- **Personas:** PER-IsvDeveloper
- **Acceptance:**
  1. Given the same sources, when packed twice on different machines, then root hashes are equal.
- **Verification:** CONF
- **Origin:** FR-PKG-011, FR-PKG-012, NR-MAINT-004
- **Phase note:** PH-2 step 7a (DEC-107): BPA 1.0-rc11 defines the archive as the canonical document `ubos.buk.v1` (STD-PKG-001…003, `DAT-PkgManifest`, `DAT-PkgArchive`): the manifest, the index of items sorted by path with the content identifier of each, the content and the root, the content identifier of `{"buk": {format, manifest, items}}` under the tag `ubos.chunk.v1` — the form of the PH-1 genesis Buk. The manifest of the standard has `publisher`, `namespaces` (a list), `configuration` and `documentation` and no `content_root` or `migrations` members (the root is a member of the archive; a migration is an item); `licence` is carried as an opaque member. `DAT-BukManifest` of this system is superseded by `DAT-PkgManifest` when `forge pack` is built (step 7c). PH-2 step 7d (DEC-107): `forge pack` is built on the archive functions of the kernel (IF-FRG-008). The items of a project: `classes/<class>` (class), `lenses/<class>-<to>` (object of the class `Lens`) and `migrations/<class>-<to>` (migration), `logic/<name>` (object of the class `Logic`), `views/<slug>` and `sheets/<slug>` (object), `seed/<slug>` (seed) and `scenarios/<name>` (scenario). The file is the canonical JSON of the archive, without a time or a machine name, so that the same sources give the same bytes and the same root (VER-CONF-8424; the comparison across operating systems of SUITE-FRG-REPRO is not run). A project with check errors is not packed; a custom value type is refused, because the archive has no item for it. `DAT-BukManifest` is superseded by `DAT-PkgManifest`.

### DSN-FRG-302 — Seed data with temporal attributes
- **Statement:** Seed data MUST support valid-time periods and ledger opening entries (FR-PKG-013), validated against the model at pack time.
- **Rationale:** FR-PKG-013.
- **Priority:** Must · **Phase:** PH-2 · **Systems:** FRG
- **Personas:** PER-IsvDeveloper
- **Acceptance:**
  1. Given seed data with overlapping periods, when packed, then packing fails.
- **Verification:** CONF
- **Origin:** FR-PKG-013
- **Phase note:** PH-2 step 7a (DEC-107): seed items of BPA 1.0-rc11 carry `valid` (STD-PKG-003) and are checked against the model when the installation is validated in its sandbox (STD-PKG-020). Ledger opening entries as seed data are not covered by the candidate; a Buk states them in a scenario or its installer posts them after the merge. PH-2 step 7d (DEC-107): a change `op: create` of `seed/` is packed as a seed item with its `valid` (from the date of the deterministic clock of `forge test` when the change states none) and its `branch_kinds` (`main`, `release`, `draft`, `feature`, `sandbox` when it states none); another operation in `seed/` refuses the packing. The seed is validated against the model when `forge check` and `forge test` load it and when `forge verify` installs the archive in its clean VAE; a check of overlapping periods at pack time (acceptance 1) is not built.

### DSN-FRG-303 — Dependency resolution and lock
- **Statement:** Dependencies MUST use semantic version ranges (FR-PKG-021), resolved deterministically by a PubGrub-style solver into `forge.lock` with exact versions and root hashes (FR-PKG-022). Conflicts MUST be explained with the derivation (FR-PKG-023).
- **Rationale:** FR-PKG-021, FR-PKG-022, FR-PKG-023.
- **Priority:** Must · **Phase:** PH-2 · **Systems:** FRG
- **Personas:** PER-IsvDeveloper
- **Acceptance:**
  1. Given two dependencies requiring incompatible versions of a third, when resolved, then the explanation names both paths.
- **Verification:** CONF, PROP
- **Origin:** FR-PKG-021, FR-PKG-022, FR-PKG-023
- **Phase note:** PH-2 step 7a (DEC-107): BPA 1.0-rc11 defines ranges, the resolution rule and the lock (STD-PKG-010…012, `DAT-PkgLock`, `DAT-PkgConflict`): the result is the defined one — the highest versions in the order of the names — whatever solver finds it, so that two implementations write the same lock; a failure lists every conflict with the requirement that caused it (`PKG.RESOLUTION_FAILED`). `forge.lock` is the `DAT-PkgLock` of the installation.

### DSN-FRG-304 — Signing
- **Statement:** `forge sign` MUST sign the archive root with the publisher key (Ed25519, `did:ubos`) and optionally with Sigstore keyless signing for open-source Buks; signatures MUST be detached and listed in the archive trailer.
- **Rationale:** NR-SEC-007.
- **Priority:** Must · **Phase:** PH-2 · **Systems:** FRG
- **Personas:** PER-IsvDeveloper
- **Acceptance:**
  1. Given a signed Buk, when verified offline, then the publisher identity is shown.
- **Verification:** SEC
- **Origin:** NR-SEC-007, FR-PKG-061, CR-NIST-003
- **Phase note:** PH-2 step 7a (DEC-107): BPA 1.0-rc11 defines the publisher signature as an Ed25519 signature with the role `signer` over the archive root, listed in the member `signatures` of the archive and not part of the root (STD-PKG-002). Keyless (Sigstore) signing is outside the candidate. PH-2 step 7d (DEC-107): `forge sign <archive> --key <file> [--did <did or key id>]` (IF-FRG-009) adds the signature to the member `signatures` of the archive file. The key file holds the 32-byte Ed25519 seed as 64 hexadecimal characters, the format of the verifier key of `forge test` and `forge conform`; the key identifier is `<publisher>#k1` unless `--did` names one, and a signer other than the publisher of the manifest is refused. `--publisher <file>` writes the DID document `{id, keys}` a VAE trusts with `buk_trust` and `forge verify` takes with `--publishers`. The publisher DID is whatever the manifest states (`did:web` in the scaffold), not only `did:ubos`.

### DSN-FRG-305 — Buk verification
- **Statement:** `forge verify` MUST check signatures, manifest schema, namespace ownership, ABI compatibility, full checks, tests, coverage gates, capability requests versus inferred use, and migration presence for breaking changes, and produce a signed Buk verification record (FR-PKG-061), reproducible for the same inputs (FR-PKG-063).
- **Rationale:** FR-PKG-061, FR-PKG-062, FR-PKG-063.
- **Priority:** Must · **Phase:** PH-2 · **Systems:** FRG
- **Personas:** PER-ExchangeOperator
- **Acceptance:**
  1. Given a Buk requesting fewer capabilities than it uses, when verified, then verification fails, listing the missing capability.
- **Verification:** CONF, SEC
- **Origin:** FR-PKG-061, FR-PKG-062, FR-PKG-063
- **Phase note:** PH-2 step 7a (DEC-107): BPA 1.0-rc11 defines the verification record (STD-PKG-050, `DAT-PkgVerification`): ten checks in a fixed order (archive, signature, abi, capabilities, documentation, namespaces, dependencies, lenses, logic, scenarios), the scenarios of the Buk run in a clean VAE, and the record signed with the role `notary`; the record is the same for the same inputs apart from its signature and time. Coverage gates are a matter of Forge; FR-PKG-063 (independent rebuild) stays PH-4. PH-2 step 7d (DEC-107): `forge verify <archive> [--previous] [--deps] [--publishers] [--out]` (IF-FRG-010) runs `buk_verify` of the kernel in a clean in-memory VAE, prints the ten checks, writes the signed record and ends with exit status 1 when the archive is not verified. The record is signed with the node key of the conformance convention (STD-CONF-005) unless `--key` names the seed of a verifier key; a VAE whose node has another key admits the record after `buk_trust` with the role `verifier`. Coverage gates are not built; the check `capabilities` compares the capabilities the logic assets declare with those of the manifest. PH-2 step 22b (DEC-111; DEC-109 item 5; findings FG-3, PK-11 and FG-12): `--key` and `--did` together name the verifier that signs the record (IF-DVM-073) and `--verifier` writes its DID document; `--l2` lets the clean VAE run `l2` logic. A host admits a record signed with the key of the conformance convention no longer: a VAE admits the record of a verifier it trusts with the role `verifier`, or of its own node. The record names neither the previous version nor the dependencies it was made with (finding DM-1 of `verify/reports/ph2-22/`; the next release candidate).
- **Phase note:** PH-3 step 1 (DEC-117): BPA 1.0-rc12 (STD-PKG-003, -050, -051): a scenario may state `clock` and then runs in an isolated sandbox with its own clock, a principal per step, labelled steps and references `{"$step": …}` (finding LV-1); the verification record states `previous_root` and `dependency_roots`, which a protected line compares with what the installation finds (DM-1); the content of the clean VAE is stated (PK-11); an archive ships `value_type` and `opening_entry` items (FG-4, the open point of 1.0-rc11); the trial of a refused staging leaves no change (STD-PKG-020, PK-2). The package operations are requests of the protocol with the grants of the session (STD-PROTO-014, -015, findings SV-6, PK-12).
- **Phase note:** PH-3 part 4d (DEC-121, finding LV-22): the branch a scenario with a clock runs on in its isolated sandbox (a feature branch of that sandbox since PH-3 step 4) has no expiry — the lifetimes of STD-VER-011 are defaults, and the sandbox is discarded with the scenario — so the clock of a scenario may move by any time: a scenario may span a year. The branch metadata states `lifetime: permanent`; no other branch is created that way.

### DSN-FRG-306 — Install plan
- **Statement:** `forge install` MUST compute an install plan (classes, sheets, assets, seed data, required configuration, permissions requested) (FR-PKG-033) and install through a loader branch and change set (FR-PKG-031).
- **Rationale:** FR-PKG-031, FR-PKG-033.
- **Priority:** Must · **Phase:** PH-2 · **Systems:** FRG, NOD
- **Personas:** PER-ImplementationConsultant
- **Acceptance:**
  1. Given an install, when previewed, then the plan lists all objects and permissions before any commit.
- **Verification:** CONF
- **Origin:** FR-PKG-031, FR-PKG-033, FR-PKG-032
- **Phase note:** PH-2 step 7a (DEC-107): BPA 1.0-rc11 defines the plan (STD-PKG-021, `DAT-PkgPlan`) and the installation through a loader branch and a change set (STD-PKG-020, -022): nothing of the target changes before the merge of the change set, and the merge makes the installation in one revertible unit.

### DSN-FRG-307 — Migrations shipped with Buks
- **Statement:** Breaking changes between Buk versions MUST ship migration definitions (lenses or migration processes) (FR-PKG-042); Forge MUST test them against the previous version's seed and test fixtures.
- **Rationale:** FR-PKG-042.
- **Priority:** Must · **Phase:** PH-2 · **Systems:** FRG
- **Personas:** PER-IsvDeveloper
- **Acceptance:**
  1. Given v1 fixtures, when migrated to v2, then v2 tests pass on migrated data.
- **Verification:** CONF
- **Origin:** FR-PKG-042, FR-PKG-044
- **Phase note:** PH-2 step 7a (DEC-107): BPA 1.0-rc11 ships a migration as an item `{class, from, to, lens}` that names a `Lens` object of the archive (STD-PKG-003, -030); the upgrade is refused at staging when a changed class has no total lens. Migration processes other than lenses are not in the candidate. A Buk version carries at most one schema step per class. PH-2 step 7d (DEC-107): a lens stated under `lenses` in `model/` is packed as a `Lens` object and the migration item that names it; `forge verify --previous <archive>` installs the previous version in the clean VAE, upgrades it and runs the scenarios of the new version on the migrated data, and VER-CONF-8424 reads an object written under the first version through the lens after the upgrade. `forge test` runs on a fixture of the new version only: the fixtures of the previous version are not migrated by it.
- **Phase note:** PH-4 part 2f (DEC-139 item 2; finding LV-24 of the leave Buk): an archive holds the migration items of every step of a class that has a lens, also those of earlier versions of the Buk. An installation gives a class change the lens of the migration item whose `from` is the current schema version of the class, and no lens when the archive holds no item for that step; until now it took the last item of the class, whatever its step, so a class with earlier lenses could take no later step without one. A step without a lens is classified as before (STD-CLS-050): an additive step, an annotation among them, needs none, and a step that needs one is refused at staging. Verified by `a_class_change_takes_the_lens_of_its_own_step` in `crates/ubos-dvm/tests/packages.rs`; `leave` 2.1 takes `LeaveRequest` 3 → 4 without a lens.

### DSN-FRG-308 — Publish
- **Statement:** `forge publish` MUST upload the archive to EXC (CTR-015), request verification, and publish the version on success; deprecations MUST be publishable with notices (FR-PKG-052).
- **Rationale:** CTR-015, FR-PKG-052.
- **Priority:** Must · **Phase:** PH-5 · **Systems:** FRG, EXC
- **Personas:** PER-IsvDeveloper
- **Acceptance:**
  1. Given a failing verification on EXC, when publishing, then the findings are shown locally.
- **Verification:** SCN
- **Origin:** CTR-015, FR-PKG-052
- **Phase note:** PH-2 step 7a (DEC-107): BPA 1.0-rc11 defines the deprecation notice and its effect on an installation (STD-PKG-041, `DAT-PkgNotice`): a notice signed by the publisher, shown as a warning in the plan and on the installed Buk; a withdrawn version is not installed. The upload to EXC is PH-4.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): the Buk Exchange with licences, invoicing and payouts is not needed by the steps of UBS-PH-4 §11.

## Conformance runner

### DSN-FRG-401 — Vector runner
- **Statement:** `forge conform` MUST load a conformance package (CTR-014), select vectors by claimed profiles, run them through an adapter (the in-process DVM or an external implementation through the adapter protocol) and produce a report (DAT-ConformanceReport) (FR-STD-021).
- **Phase note:** PH-3 part 7d (DEC-130): without `--profiles`, `forge conform` checks the six profiles of BPA 1.0 — Core, Bitemporal, Ledger, Proof, Governance, Protocol — which the kernel claims; before, the default was the four profiles of gate 1a. The optional parts stay outside unless `--parts` names them (STD-CONF-006).
- **Rationale:** FR-STD-021.
- **Priority:** Must · **Phase:** PH-0 · **Systems:** FRG, BPA
- **Personas:** PER-ThirdPartyImplementer
- **Acceptance:**
  1. Given the reference DVM, when run on all profiles, then 100% pass.
- **Verification:** CONF
- **Origin:** FR-STD-021, CTR-014

### DSN-FRG-402 — Adapter protocol
- **Statement:** External implementations MUST be driven through the adapter of STD-CONF-002: UBTP messages (or the same message structures in-process), plus the test-only operations `reset`, `set_now`, `set_entropy_seed`, `load_genesis` and `export_state`. For convenience, Forge MUST also offer the same messages as JSON lines over stdin/stdout. The protocol MUST be versioned within the standard's major version.
- **Rationale:** Language-neutral conformance.
- **Priority:** Must · **Phase:** PH-0 · **Systems:** FRG, BPA
- **Personas:** PER-ThirdPartyImplementer
- **Acceptance:**
  1. Given a sample adapter in Python wrapping the reference DVM's C ABI, when run, then results equal the in-process run.
- **Verification:** CONF
- **Origin:** FR-STD-021, STD-CONF-002, NR-DET-002

### DSN-FRG-403 — Signed reports
- **Statement:** Conformance reports MUST be signed by the runner key and include runner version, package version, profiles, per-vector outcomes and environment (FR-STD-023).
- **Rationale:** FR-STD-023, FR-STD-051.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** FRG
- **Personas:** PER-StandardsSteward
- **Acceptance:**
  1. Given a modified report, when verified, then the signature fails.
- **Verification:** SEC
- **Origin:** FR-STD-023, FR-STD-051

### DSN-FRG-404 — Vector authoring tools
- **Statement:** Forge MUST provide tools to record vectors from reference runs, minimise them, and check coverage of Must clauses (FR-STD-022) and alignment with formal models (FR-STD-032).
- **Rationale:** FR-STD-022, FR-STD-032.
- **Priority:** Should · **Phase:** PH-1 · **Systems:** FRG, BPA
- **Personas:** PER-StandardsSteward
- **Acceptance:**
  1. Given the standard's Must clauses, when coverage is computed, then uncovered clauses are listed.
- **Verification:** INSP
- **Origin:** FR-STD-022, FR-STD-032

## Developer experience

### DSN-FRG-501 — Local dev environment
- **Statement:** `forge dev` MUST start a local development node — the in-process host on a local PostgreSQL until PH-4, the headless Box afterwards (FR-DEV-021, DEC-024) — with the project installed, watch sources, re-install changes on a dev branch within NR-PERF-016, and expose UBTP for local clients.
- **Rationale:** FR-DEV-021, NR-PERF-016.
- **Priority:** Must · **Phase:** PH-1 · **Systems:** FRG, NOD
- **Personas:** PER-LogicDeveloper
- **Acceptance:**
  1. Given a saved script, when changed, then the running dev VAE uses it within NR-PERF-016.
- **Verification:** BENCH
- **Origin:** FR-DEV-021, NR-PERF-016
- **Phase note:** PH-1 step 17e (DEC-078): the development node is `ubos-server` in the `dev` preset, started by `forge dev`, which installs the project over UBTP with the Rust SDK on the branch `feature/dev` (Forge depends on `ubos-dvm` and `ubos-sdk` only). A changed script is installed again at once; since classes are declared at genesis in PH-1, a changed model or seed rebuilds the development VAE on a fresh tenant.

### DSN-FRG-502 — Language server
- **Statement:** `forge lsp` MUST implement the Language Server Protocol for model YAML, sheets, scripts and tests: diagnostics from the check pipeline, completion from the model, hover with effective definitions and cascade explanations, go-to-definition across files (FR-DEV-071).
- **Rationale:** FR-DEV-071.
- **Priority:** Must · **Phase:** PH-5 · **Systems:** FRG
- **Personas:** PER-LogicDeveloper
- **Acceptance:**
  1. Given a typo in a field name in a script, when edited, then a diagnostic appears within 500 ms.
- **Verification:** BENCH, USE
- **Origin:** FR-DEV-071
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): Studio and Forge 1.0 (step 16 of UBS-PH-2 §11) are deferred.
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): Studio and the developer tools beyond the Buk commands of Forge are not needed by small packages.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): Studio, the Forge language server, the debugger and the other developer tools beyond the Buk commands of Forge are not needed by the steps of UBS-PH-4 §11.

### DSN-FRG-503 — Editor extension
- **Statement:** A VS Code extension MUST bundle the language server, test explorer integration, debugger adapter (DAP) for replay debugging, and commands for check, test, simulate and install (FR-DEV-072).
- **Rationale:** FR-DEV-072.
- **Priority:** Must · **Phase:** PH-5 · **Systems:** FRG
- **Personas:** PER-LogicDeveloper
- **Acceptance:**
  1. Given the extension, when a test fails, then the developer can start a replay debug session from the test explorer.
- **Verification:** USE
- **Origin:** FR-DEV-072
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): Studio and Forge 1.0 (step 16 of UBS-PH-2 §11) are deferred.
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): Studio and the developer tools beyond the Buk commands of Forge are not needed by small packages.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): Studio, the Forge language server, the debugger and the other developer tools beyond the Buk commands of Forge are not needed by the steps of UBS-PH-4 §11.

### DSN-FRG-504 — Documentation and change logs
- **Statement:** `forge docs` MUST generate a Buk reference (classes, fields, ports, events, sheets, decision tables, examples) (FR-DEV-081) and a change log between versions from semantic diffs (FR-DEV-082).
- **Rationale:** FR-DEV-081, FR-DEV-082.
- **Priority:** Should · **Phase:** PH-5 · **Systems:** FRG
- **Personas:** PER-IsvDeveloper
- **Acceptance:**
  1. Given two versions, when the change log is generated, then every breaking change is listed first.
- **Verification:** CONF
- **Origin:** FR-DEV-081, FR-DEV-082
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): Studio and Forge 1.0 (step 16 of UBS-PH-2 §11) are deferred.
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): Studio and the developer tools beyond the Buk commands of Forge are not needed by small packages.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): Studio, the Forge language server, the debugger and the other developer tools beyond the Buk commands of Forge are not needed by the steps of UBS-PH-4 §11.

### DSN-FRG-505 — WASM component toolchain
- **Statement:** Forge MUST build L3 components from Rust (`cargo component`), TypeScript (componentize-js) and Go (TinyGo) against the UBOS WIT world, check the deterministic subset (FR-LOGIC-055) by inspecting imports, and produce verification records.
- **Rationale:** FR-LOGIC-051, FR-LOGIC-052, FR-LOGIC-055.
- **Priority:** Must · **Phase:** PH-5 · **Systems:** FRG
- **Personas:** PER-IsvDeveloper
- **Acceptance:**
  1. Given a component importing a WASI clock, when built, then verification fails naming the import.
- **Verification:** SEC, CONF
- **Origin:** FR-LOGIC-051, FR-LOGIC-052, FR-LOGIC-055
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): L3 WASM components are deferred.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): L3 WASM components are not needed by the steps of UBS-PH-4 §11.

### DSN-FRG-506 — Machine interface for AI iteration
- **Statement:** Forge findings MUST be available as structured data with stable rule IDs, locations and suggested fixes, so that AGT can iterate on drafts (FR-AI-072).
- **Rationale:** FR-AI-072.
- **Priority:** Must · **Phase:** PH-5 · **Systems:** FRG, AGT
- **Personas:** PER-AiAgent
- **Acceptance:**
  1. Given a generated draft with errors, when checked through the Forge service, then each finding has a rule ID and location.
- **Verification:** CONF
- **Origin:** FR-AI-072, FR-DEV-012
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): governed AI agents are deferred.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): governed AI agents are not needed by the steps of UBS-PH-4 §11.

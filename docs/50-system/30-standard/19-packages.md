---
id: UBS-STD-19
title: BPA Standard — Packages (PKG)
status: draft
phase: PH-2
depends_on: [UBS-STD-03, UBS-STD-05, UBS-STD-08, UBS-STD-11]
---

# BPA Standard — Packages (PKG)

A **Buk** is the unit in which classes, rules, logic, views, seed data and the migrations
between its versions are distributed and installed. This chapter defines the archive of a
Buk, how its dependencies are resolved, and how a Buk is installed, upgraded, rolled back,
removed and verified. The whole area is part of BPA since 1.0-rc11 (PH-2 step 7a, DEC-107).
It describes what an implementation does with an archive; how archives are built, published
and distributed is outside the standard.

## 1. Archive

### STD-PKG-001 — Manifest
- **Clause:** A Buk MUST have a manifest (`DAT-PkgManifest`) that states its name, the DID of its publisher, its version, the range of ABI versions it runs on, the namespaces it owns, its dependencies, the capabilities it requests, the configuration it requires, a licence reference and a description. A manifest with a missing or malformed member or with a member that is not defined MUST be refused with `PKG.MANIFEST_INVALID`, the details naming the `member`.
- **Grammar / Schema:** `DAT-PkgManifest`, `DAT-PkgDependency`, `DAT-PkgConfigEntry`
- **Conformance vectors:** VER-CONF-6300…6319
- **Satisfies:** FR-PKG-011, FR-PKG-021
- **Notes:** Since 1.0-rc11 (DEC-107).
  - **Name.** One to eight labels joined by `.`, each a lowercase letter followed by lowercase letters, digits and `-` (at most 63 characters). The name identifies the Buk in a VAE: two archives with the same name are versions of one Buk.
  - **Version, ABI.** `version` is a version of Semantic Versioning 2.0.0; `abi` is a range (STD-PKG-010) over the ABI versions `MAJOR.MINOR` of STD-ISA-001.
  - **Canonical form.** The manifest in an archive is in canonical form: `namespaces` and `capabilities` sorted and without duplicates, `dependencies` and `configuration` sorted by `name`, absent optional members left out. The adapter operation `buk_manifest {manifest}` returns the canonical form.
  - **Capabilities.** The capabilities a Buk requests are the union of the capabilities its logic assets declare (STD-CTX-022); verification checks it (STD-PKG-050). An installer sees them in the plan (STD-PKG-021).
  - `genesis: true` marks a Buk that an implementation embeds and installs at bootstrap (STD-PKG-032).

```yaml
DAT-PkgManifest:
  name: { type: text, required: true, description: "name of the Buk: labels joined by dots" }
  publisher: { type: text, required: true, description: "DID of the publisher" }
  version: { type: text, required: true, description: "semantic version MAJOR.MINOR.PATCH with optional pre-release and build" }
  abi: { type: text, required: true, description: "range of ABI versions the Buk runs on" }
  namespaces: { type: list, required: true, description: "namespaces the Buk owns; each covers its sub-namespaces" }
  dependencies: { type: list, required: false, description: "DAT-PkgDependency items" }
  capabilities: { type: list, required: false, description: "capabilities the logic of the Buk requests" }
  configuration: { type: list, required: false, description: "DAT-PkgConfigEntry items" }
  licence: { type: text, required: true, description: "licence reference (an SPDX expression or a URI)" }
  description: { type: text, required: true, description: "what the Buk provides" }
  genesis: { type: boolean, required: false, description: "true for a Buk installed at bootstrap" }

DAT-PkgDependency:
  name: { type: text, required: true, description: "name of the Buk depended on" }
  range: { type: text, required: true, description: "version range (STD-PKG-010)" }

DAT-PkgConfigEntry:
  name: { type: text, required: true, description: "name of the configuration entry" }
  type: { type: text, required: true, description: "value type of the entry (STD-FND-020)" }
  constraints: { type: map, required: false, description: "constraints of the value type" }
  description: { type: text, required: true, description: "what the administrator has to provide" }
  required: { type: boolean, required: false, description: "true when features stay disabled until a value is set" }
  classes: { type: list, required: false, description: "classes of the Buk whose ports wait for the entry; absent: all" }
```

### STD-PKG-002 — Canonical, content-addressed archive
- **Clause:** A Buk archive MUST consist of the format identifier `ubos.buk.v1`, the manifest, an index that lists every content item with its path, kind and content identifier, the content of the items, and the root. The index MUST be ordered by path, each path naming one item. The root MUST be the content identifier of `{"buk": {format, manifest, items}}` in the domain `ubos.chunk.v1`, so that the same manifest and content give the same root wherever the archive is built. The publisher MUST sign the root (`DAT-Signature`, role `signer`); signatures are detached from the signed content and listed with the archive. An archive whose format, index, content or root does not agree MUST be refused with `PKG.ARCHIVE_INVALID`; an archive without a valid signature of its publisher MUST NOT be installed (`PKG.SIGNATURE_INVALID`).
- **Grammar / Schema:** `DAT-PkgArchive`, `DAT-PkgIndexEntry`
- **Conformance vectors:** VER-CONF-6320…6339
- **Satisfies:** FR-PKG-011, FR-PKG-012
- **Notes:** Since 1.0-rc11 (DEC-107).
  - **Content identifiers.** The content identifier of an item is `content_id("ubos.chunk.v1", content)` (STD-FND-010). The root covers the manifest and the index, and through the index every item; it does not cover the signatures.
  - **Paths.** One to eight segments joined by `/`; a segment starts with a letter or digit and continues with letters, digits, `.`, `_` and `-` (at most 64 characters); the first segment starts with a lowercase letter or digit.
  - **Signature.** The signer is the `publisher` of the manifest and the signature verifies against a DID document the installing VAE trusts for that publisher (STD-PROOF-010, -011), at the time of the installation. An archive may carry several signatures of its publisher, one per key; each of them must verify. The details of `PKG.SIGNATURE_INVALID` give the `reason`: `unsigned`, `unknown publisher` or `invalid signature`.
  - **Adapter operations.** `buk_pack {manifest, items}` (items `{path, kind, content}`) returns the unsigned archive; `buk_sign {archive, seed, key_id}` adds the publisher's signature; `buk_check {archive, publishers, at}` returns `{root, name, version, publisher, items, signed_by}` for a sound archive (`signed_by` when DID documents are given); `buk_trust {did, role}` makes a DID document trusted by the VAE under test as `publisher` or `verifier`.
  - How an archive is serialised into a file and transported is not part of BPA 1.0; the canonical JSON of `DAT-PkgArchive` is one serialisation.

```yaml
DAT-PkgArchive:
  format: { type: text, required: true, description: "ubos.buk.v1" }
  manifest: { type: composite, required: true, description: "DAT-PkgManifest in canonical form" }
  items: { type: list, required: true, description: "DAT-PkgIndexEntry items ordered by path" }
  content: { type: map, required: true, description: "content of each item by path" }
  root: { type: text, required: true, description: "content identifier over format, manifest and items" }
  signatures: { type: list, required: true, description: "DAT-Signature items of the publisher over the root" }

DAT-PkgIndexEntry:
  path: { type: text, required: true, description: "path of the item in the archive" }
  kind: { type: enum, required: true, description: "class | object | seed | migration | scenario" }
  content_id: { type: text, required: true, description: "content identifier of the item's content" }
```

### STD-PKG-003 — Content items
- **Clause:** The content of a Buk MUST be items of these kinds: `class` (a class declaration), `object` (an asset: an object of a class below `LogicAsset`, `ViewAsset` or `ConfigAsset`), `seed` (a data object), `migration` (the step of one class from one schema version to the next, with its lens) and `scenario` (a test the Buk passes where it is installed). Since 1.0-rc12 (DEC-117) an item is also a `value_type` (the declaration of a custom value type) or an `opening_entry` (one entry of a ledger, appended once). A seed MUST declare its valid time and the branch kinds it is installed on. A class of a Buk MUST be declared in one of the namespaces of its manifest (`PKG.NAMESPACE_VIOLATION`). An item that does not have the form of its kind MUST be refused with `PKG.ARCHIVE_INVALID`, the details naming the `path`.
- **Grammar / Schema:** `DAT-PkgObjectItem`, `DAT-PkgMigration`, `DAT-PkgScenario`, `DAT-PkgScenarioStep`, `DAT-PkgOpeningEntry`
- **Conformance vectors:** VER-CONF-6340…6359, VER-CONF-6625…6654, VER-CONF-6990…6999
- **Satisfies:** FR-PKG-011, FR-PKG-013, FR-PKG-042
- **Notes:** Since 1.0-rc11 (DEC-107).
  - **Classes.** The content of a `class` item is a class declaration (STD-CLS-001) with its ports, lifecycle and events. Extensions of classes of other Buks are `object` items of the class `ClassExtension`.
  - **Assets.** Governance sheets, decision tables, rule attachments, rule tests, logic assets, views, connectors, lenses, workflow definitions and every other object below the three asset roots are `object` items `{object_id, class, slug, body}`. A data object shipped as an `object` item is refused: data is seed.
  - **Seeds.** `{object_id, class, slug, body, valid: {from, to?}, branch_kinds}`. A seed is created with that valid time on a target whose branch kind is listed and skipped on any other (the installation record marks it `skipped`). Object identifiers are those of the archive, so that a seed is the same object in every VAE.
  - **Migrations.** `{class, from, to, lens?}` with `to = from + 1`; `lens` is the path of an `object` item of the class `Lens` (STD-CLS-060) in the same archive. A version of a Buk raises the schema version of a class by at most one step; a change that STD-CLS-050 classifies `additive` needs no lens.
  - **Scenarios.** `{name, configuration?, steps}`; a step is `{do: commit, changes}`, `{do: call, target, port, params}` or `{do: read, object}` with an optional `expect` (compared as a subset of the result: the commit result, the result of the port, the body read) or `error` (the code the step must fail with). A scenario runs on its own sandbox branch of the staged installation (STD-PKG-020) and leaves nothing behind; `configuration` gives the values of configuration entries for the run. A scenario is written in the schema versions its Buk declares: where a class stands at a later schema version on the target (an earlier version installed after a revert), the commits and reads of the scenario are made in the declared schema version (STD-CLS-061).
  - Object identifiers are unique in an archive. Ledger opening entries as seed are not part of BPA 1.0-rc11.
  - **Scenarios since 1.0-rc12 (DEC-117, finding LV-1).** A scenario MAY have the member `clock`, an instant. A scenario with a clock runs in an *isolated sandbox*: a VAE that holds the genesis classes, the Buks the installation leaves installed (the Buk and every Buk of its lock, installed as at bootstrap, with the seeds of the branch kind `main`) and nothing else — no data, no configuration values and no date of the target; its clock stands at `clock` and its steps run on the line `main` of that VAE, which is discarded after the run. A scenario without a clock runs as in 1.0-rc11, on a sandbox branch of the target with its data and at its date. Further members of a step: `label` (a name `[a-z][a-z0-9_]*` used once in the scenario) keeps the result of the step — the commit result, the full result of the call `{result, …}` or of the read `{version_hash, body, slug, valid, …}`; a value `{"$step": "<label>/<pointer>"}` anywhere in `changes`, `target`, `params`, `object` or `expect` of a later step is replaced by the member of that result the pointer names (an unknown label or member fails the step with `MODEL.INVALID_VALUE`), so that a step can update what an earlier step created (`base: {"$step": "made/versions/<object_id>"}`); `as` (a DID) names the principal the step runs as, otherwise the default principal of the sandbox; a read step MAY name `asof`. The step `{do: advance, to}` sets the clock of an isolated sandbox to a later instant (timers of workflows that fall due fire, STD-TXN-091); it is allowed with `clock` only and has no `label`, `as`, `expect` or `error`. An unknown member of a scenario with a clock, or of a step that has a `label` or `as`, makes the archive invalid.
  - **Value types since 1.0-rc12 (DEC-117, finding FG-4).** An item of the kind `value_type` holds a declaration of a custom value type (`DAT-ValueTypeDecl`, STD-FND-026). The types an archive ships are known to the class declarations of the same archive; a class that names a type that is neither a base type nor shipped in the archive makes the archive invalid (a type of a dependency cannot be named in 1.0-rc12). A value type is declared for the VAE like a class: installing a type that another Buk declared is refused with `PKG.NAMESPACE_VIOLATION` (details `value_type`, `held_by`), and a later version MUST ship a declaration unchanged — a changed declaration is refused with `PKG.VALIDATION_FAILED` (finding `{path, value_type, reason}`); a changed type is a new type under a new name. The plan counts a value type in the category `classes` (item `{path, op, value_type}`), and the item of the installation record names it (`value_type`). Removal and revert do not withdraw a value type, as they do not withdraw a class.
  - **Opening entries since 1.0-rc12 (DEC-117; FR-PKG-013, open point of 1.0-rc11).** An item of the kind `opening_entry` is `{entry_id, class, ledger_key, body, valid_at, branch_kinds}`: one entry of a Ledger class. On a target whose branch kind is listed the installation appends the entry in the installation commit (STD-KIND-020: the rules of the ledger hold, so the opening entries of a double-entry ledger balance within the archive); on another branch kind the item is recorded as `skipped`. An entry is appended once: an upgrade appends the entries it adds, leaves an entry that exists alone, and is refused with `PKG.VALIDATION_FAILED` when it ships another content under the `entry_id` of an entry that exists. Opening entries stay when the Buk is removed; the revert of the installation reverses them like any entry (STD-VER-070, with `reversal_ids`). Entry identifiers share the uniqueness rule of object identifiers in an archive. The plan counts an opening entry in the category `seeds` (item `{path, op, entry_id}`).

  Since 1.0-rc13 (DEC-126; DEC-119, DEC-121 item 2 finding LV-18, DEC-122 item 1 finding LV-22):
  - **The role of a step.** A step that names its principal (`as`) MAY name the `role` that principal acts in: the step runs with `ctx.role` set to it, a commit as a process in that role, a decision as an approver who holds it. A step without `role` runs in no role. `role` without `as`, and a `role` that is not a non-empty text, are refused when the archive is packed (`PKG.ARCHIVE_INVALID`). The role is that of the step alone; a scenario declares no directory.
  - **A call that defers.** A `call` step MAY state `defer: true` (a boolean): its port runs as a deferring request (STD-TXN-060). The result a later step refers to under the label of the step is the result of the request, with `pending.pending_change_id` when a pending change was stored. Without `defer` a port that needs an approval ends the step with `RULE.DECISION_REQUIRES`.
  - **Steps that decide.** `approve` and `reject` decide the pending change `pending_change` as the principal `as` (in its `role`, with `comment`); `reassign` passes the place of `as` among the named approvers to `to` (STD-LGS-041). `pending_change` is an identifier or a reference `{$step: "<label>/pending/pending_change_id"}`. The result of the step is the pending change (`expect: {state: applied}`); `error` names the code the decision ends with — `IAM.DENIED` for the requester or a principal who is not eligible, `FLOW.TRANSITION_NOT_ALLOWED` for a pending change that has ended. A decision step without `pending_change` or without `as`, and a `reassign` without a principal `to`, are `PKG.ARCHIVE_INVALID`. **Isolation.** A scenario that defers a call or holds a decision step MUST state a `clock` and so run isolated (`PKG.ARCHIVE_INVALID` otherwise): a pending change is not an object of a branch and would outlive a sandbox branch of the target, with its events. A scenario that only names roles runs as a scenario of 1.0-rc12 does: isolated when it states a `clock`, on a sandbox of the target otherwise.
  - **The branch of a scenario with a clock.** The steps of an isolated scenario run on a `feature` branch of its sandbox VAE, made from the `main` of that VAE after the Buk and its seeds are in place: rules and guards that read the kind of the branch see `feature`, and the write policy of protected branches does not stand between the steps and the classes of the Buk. That branch does not expire while the scenario runs, however far `advance` moves the clock; what the scenario itself makes — a pending change, a timer, a task — expires and falls due by the clock as it would in production. The sandbox VAE is discarded with the scenario.

```yaml
DAT-PkgObjectItem:
  object_id: { type: uuid, required: true, description: "identifier of the object in every VAE" }
  class: { type: text, required: true, description: "class of the object" }
  slug: { type: text, required: true, description: "slug of the object" }
  body: { type: map, required: true, description: "body of the object" }
  valid: { type: composite, required: false, description: "{from, to}: valid time; required for a seed" }
  branch_kinds: { type: list, required: false, description: "branch kinds a seed is installed on; required for a seed" }

DAT-PkgMigration:
  class: { type: text, required: true, description: "class whose schema version the Buk version raises" }
  from: { type: integer, required: true, description: "schema version before" }
  to: { type: integer, required: true, description: "schema version after: from + 1" }
  lens: { type: text, required: false, description: "path of the Lens item that maps the step" }

DAT-PkgScenario:
  name: { type: text, required: true, description: "name of the scenario" }
  configuration: { type: map, required: false, description: "configuration values for the run" }
  clock: { type: instant, required: false, description: "since 1.0-rc12: start of the clock of an isolated sandbox; with it the scenario runs isolated" }
  steps: { type: list, required: true, description: "DAT-PkgScenarioStep items" }

DAT-PkgScenarioStep:
  do: { type: enum, required: true, description: "commit | call | read | advance (since 1.0-rc12, with a clock) | approve | reject | reassign (since 1.0-rc13)" }
  label: { type: text, required: false, description: "since 1.0-rc12: name under which later steps refer to the result" }
  as: { type: text, required: false, description: "since 1.0-rc12: DID of the principal the step runs as" }
  role: { type: text, required: false, description: "since 1.0-rc13: the role the principal of the step acts in; needs as" }
  changes: { type: list, required: false, description: "commit: the changes" }
  target: { type: text, required: false, description: "call: the object" }
  port: { type: text, required: false, description: "call: the port" }
  params: { type: map, required: false, description: "call: the parameters" }
  defer: { type: boolean, required: false, description: "since 1.0-rc13, call: run the port as a deferring request" }
  pending_change: { type: json, required: false, description: "since 1.0-rc13, approve, reject, reassign: the pending change, an identifier or a {$step} reference" }
  comment: { type: text, required: false, description: "since 1.0-rc13, approve, reject, reassign: the comment of the decision" }
  object: { type: text, required: false, description: "read: object identifier or URI" }
  asof: { type: date, required: false, description: "read: valid time" }
  to: { type: text, required: false, description: "advance: the instant the clock is set to; reassign (since 1.0-rc13): the DID of the new approver" }
  expect: { type: json, required: false, description: "compared as a subset of the result" }
  error: { type: text, required: false, description: "error code the step ends with" }

DAT-PkgOpeningEntry:
  entry_id: { type: uuid, required: true, description: "identifier of the entry in every VAE" }
  class: { type: text, required: true, description: "Ledger class of the entry" }
  ledger_key: { type: map, required: true, description: "ledger key of the entry" }
  body: { type: map, required: true, description: "body of the entry" }
  valid_at: { type: date, required: true, description: "valid date of the entry" }
  branch_kinds: { type: list, required: true, description: "branch kinds the entry is appended on" }
```

### STD-PKG-004 — Provenance and addressing
- **Clause:** An installed Buk MUST be an addressable object: its installation record (STD-PKG-020) has the URI `ubos://{vae}/BukInstallation/buk-{name}`, the dots of the name written as `-`, and states the name, the version and, for each item, the path, the kind, the content identifier and the object or class the item supplied. For an object or a class that a Buk of the branch supplied, an implementation MUST be able to name the Buk, its version and the item.
- **Grammar / Schema:** `DAT-PkgItem`
- **Conformance vectors:** VER-CONF-6360…6369
- **Satisfies:** FR-PKG-014
- **Notes:** Since 1.0-rc11 (DEC-107). The objects a Buk installs keep their own URIs (STD-ADDR-001); the Buk is not part of them, so an upgrade does not change an address. Adapter operations: `buks {branch}` lists the records of a branch, `buk_info {branch, buk}` returns one with its `items`, `buk_origin {branch, object_id | class}` returns `{buk, version, path, kind, status, uri}` or fails with `IAM.NOT_FOUND`. The object identifier of a record is derived from the name of the Buk: the first 32 hexadecimal digits of SHA-256 over `ubos.buk:` followed by the name, written as a UUID with the version digit `8` and the variant digit `8`.

```yaml
DAT-PkgItem:
  path: { type: text, required: true, description: "path of the item in the archive" }
  kind: { type: enum, required: true, description: "class | object | seed | migration | scenario | value_type | opening_entry" }
  content_id: { type: text, required: true, description: "content identifier of the item" }
  class: { type: text, required: false, description: "class declared, or class of the object supplied" }
  object_id: { type: uuid, required: false, description: "object supplied by an object or seed item" }
  skipped: { type: boolean, required: false, description: "true for a seed or opening entry not installed on this branch kind" }
  value_type: { type: text, required: false, description: "since 1.0-rc12: value type declared" }
  entry_id: { type: uuid, required: false, description: "since 1.0-rc12: entry supplied by an opening entry" }
```

## 2. Versions and dependencies

### STD-PKG-010 — Version ranges and ABI compatibility
- **Clause:** A dependency MUST be declared as the name of a Buk and a range of versions, and a manifest MUST declare the range of ABI versions the Buk runs on. Versions MUST be ordered by the precedence of Semantic Versioning 2.0.0. A range is one or more comparators separated by spaces that all hold: `=V`, `>V`, `>=V`, `<V`, `<=V`, a caret range `^V`, a tilde range `~V`, or `*`. A pre-release version satisfies a range only when a comparator of the range names a pre-release of the same `MAJOR.MINOR.PATCH`. A Buk whose ABI range does not contain the ABI of the implementation MUST NOT be installed.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-6370…6389
- **Satisfies:** FR-PKG-021
- **Notes:** Since 1.0-rc11 (DEC-107).
  - `^1.2.3` is `>=1.2.3 <2.0.0`; `^0.2.3` is `>=0.2.3 <0.3.0`; `^0.0.3` is `>=0.0.3 <0.0.4`; `~1.2.3` and `~1.2` are `>=1.2.3 <1.3.0` and `>=1.2.0 <1.3.0`; `~1` is `>=1.0.0 <2.0.0`. In caret and tilde ranges a missing `MINOR` or `PATCH` counts as 0 (`^1.2` is `>=1.2.0 <2.0.0`); the other comparators take a full version. A comparator without an operator is `=`. `*` is every version without a pre-release. Build metadata does not take part in precedence.
  - The upper bound of a caret or tilde range excludes the pre-releases of the bound (`^1.2.3` does not admit `2.0.0-rc.1`).
  - An ABI range is a range over `MAJOR.MINOR.0`: `^1.0` admits the ABI `1.0` and every later `1.x`.
  - Adapter operation `buk_range {range, versions}` returns `{matching, selected}`: the versions of the list the range admits in descending precedence, and the highest of them (or null).

### STD-PKG-011 — Deterministic resolution and lock
- **Clause:** The versions installed together MUST be chosen by a deterministic resolution: the same requirements, the same available versions and the same installed versions MUST give the same selection in every implementation. The result MUST be recorded as a lock (`DAT-PkgLock`) that names each selected Buk with its exact version, the root of its archive and the versions selected for its dependencies, and the lock MUST be stored with the installation.
- **Grammar / Schema:** `DAT-PkgLock`, `DAT-PkgLockEntry`
- **Conformance vectors:** VER-CONF-6390…6409
- **Satisfies:** FR-PKG-022
- **Notes:** Since 1.0-rc11 (DEC-107).
  - **The selection.** The requirements are those of the operation and the dependencies of every selected version. Names are decided in ascending order of name. For a name the candidates are the available versions that satisfy every requirement on it and whose ABI range contains the ABI; the installed version, when it is a candidate, is tried first, then the others in descending precedence. The first candidate with which the rest can be selected is taken (backtracking in that order). The selection is therefore the first, in this order, that satisfies every requirement; a solver of another construction conforms when it returns it.
  - **The lock.** `packages` is ordered by name. `lock_id` is the content identifier of `{"buk_lock": {abi, packages}}` in the domain `ubos.chunk.v1`.
  - **Installation.** The installed Buks stay selected at their versions when a Buk is installed or upgraded: each is a requirement `=version` of the resolution, except the Buk being upgraded. A version that is lower than the installed one is refused (kind `downgrade`, STD-PKG-012).
  - Adapter operation `buk_resolve {requirements, available, installed, abi}` (`requirements` `{name, range}`, `available` `{manifest, root}`, `installed` `{name, version}`) returns the lock.
  - Since 1.0-rc12 (DEC-117, finding PK-9): no change of the clause; VER-CONF-6396 compared the text of an error and is superseded by a vector that compares the code (STD-CONF-005: the details of an error are compared only where the clause defines them).

```yaml
DAT-PkgLock:
  abi: { type: text, required: true, description: "ABI version the resolution was made for" }
  packages: { type: list, required: true, description: "DAT-PkgLockEntry items ordered by name" }
  lock_id: { type: text, required: true, description: "content identifier of the lock" }

DAT-PkgLockEntry:
  name: { type: text, required: true, description: "name of the Buk" }
  version: { type: text, required: true, description: "exact version selected" }
  archive_root: { type: text, required: true, description: "root of the archive of that version" }
  dependencies: { type: map, required: true, description: "name of each dependency to the version selected for it" }
```

### STD-PKG-012 — Conflicts
- **Clause:** A resolution that cannot select MUST fail with `PKG.RESOLUTION_FAILED` before anything is changed, and the details MUST list every conflict found, not only the first: a Buk that is not available (`missing`), requirements on a Buk that no version satisfies together (`version`), versions excluded by their ABI range (`abi`), a namespace owned by two Buks (`namespace`), a cycle of dependencies (`cycle`) and a version below the installed one (`downgrade`). A `version` conflict MUST name every requirement on the Buk with the Buk that makes it.
- **Grammar / Schema:** `DAT-PkgConflict`
- **Conformance vectors:** VER-CONF-6410…6429
- **Satisfies:** FR-PKG-023
- **Notes:** Since 1.0-rc11 (DEC-107).
  - **Namespaces.** Two Buks conflict when one owns a namespace that is the same as, or lies below, a namespace of the other. The Buks installed on the target count, selected or not.
  - **The report.** To report all conflicts the resolution follows the highest candidate of every name it can still choose and collects each name it cannot choose and each chosen version that violates a requirement; namespace conflicts and cycles are those of that selection. Conflicts are ordered by kind, then by the Buk, namespace or path. `required_by` is `(root)` for a requirement of the operation, `(installed)` for an installed Buk kept at its version, otherwise `name version` of the Buk that depends.
  - A selection without a conflict of requirements is still refused when it has a namespace conflict or a cycle.

```yaml
DAT-PkgConflict:
  kind: { type: enum, required: true, description: "missing | version | abi | namespace | cycle | downgrade" }
  buk: { type: text, required: false, description: "Buk the conflict is about" }
  requirements: { type: list, required: false, description: "{range, required_by} for each requirement on the Buk" }
  available: { type: list, required: false, description: "available versions, in the order tried" }
  selected: { type: text, required: false, description: "version the report selected and a requirement excludes" }
  declared: { type: map, required: false, description: "ABI range of each version excluded by its ABI" }
  abi: { type: text, required: false, description: "ABI of the implementation" }
  namespace: { type: text, required: false, description: "namespace owned twice" }
  buks: { type: list, required: false, description: "the two Buks that own the namespace" }
  path: { type: list, required: false, description: "names along a dependency cycle" }
  installed: { type: text, required: false, description: "installed version (downgrade)" }
  requested: { type: text, required: false, description: "requested version (downgrade)" }
```

## 3. Installation

### STD-PKG-020 — Installation through a loader branch
- **Clause:** A Buk MUST be installed on a branch in these steps: (1) the archive, its signature and the resolution are checked; (2) the installation is made on a copy of the target in a sandbox, where it is validated and every scenario of the Buk runs; (3) an install plan is produced (STD-PKG-021); (4) the Buk is staged on a `loader` branch and a change set from that branch to the target is opened; (5) the merge of the approved change set installs the Buk. Until the merge nothing of the target changes: no class of the Buk is declared, no object exists and no behaviour runs. The merge MUST be one atomic step that declares and changes the classes, writes the content and records the installation; when any part of it fails, the target is as before. A failure of the validation or of a scenario MUST refuse the staging with `PKG.VALIDATION_FAILED` and its findings.
- **Grammar / Schema:** `DAT-PkgInstallation`, `DAT-PkgHistoryEntry`
- **Conformance vectors:** VER-CONF-6430…6459
- **Satisfies:** FR-PKG-031, FR-PKG-022, FR-PKG-013
- **Notes:** Since 1.0-rc11 (DEC-107).
  - **The record.** An installation is an object of the genesis class `BukInstallation` (a Definition class below `ConfigAsset`), one per Buk and branch, with the status `staged`, `installed` or `removed`. It is written only by the operations of this chapter; another commit that writes one fails with `IAM.DENIED`. Branches made from the target see it as any other object, and an inheriting branch (STD-VER-080) inherits it.
  - **In force by the record.** A class of a Buk is usable on a branch where the record of the Buk is `installed` and lists the class. Writing an object of such a class or of a subclass on another branch, or calling one of its ports there, fails with `PKG.NOT_INSTALLED`.
  - **Staging.** The loader branch is made from the target and carries one commit: the record with `staged: {version, archive_root, action, plan, lock_id, by, at}` (a new record has the status `staged`). The change set is an ordinary change set (STD-VER-020, -021): its approvals are those the sheets of the target require for change sets, and on a protected target at least one. The adapter names the loader branch `loader/{name}-{version}`, every run of characters other than lowercase letters and digits written as `-`, unless the input gives `loader`; a loader branch that exists is refused with `TXN.ALREADY_EXISTS`.
  - **The merge.** The commits of the merge are, in order: the merge commit of the change set; for each Buk of the lock that is not yet installed at its version, dependencies first: the lenses of its class changes (when it has any), then one commit with its objects, its seeds and its record. The class declarations and class changes (STD-CLS-050) take effect between them. On `main` and `release` the logic assets of the Buk are then verified (STD-CTX-023), each by its own commit. All of them belong to the change set: a revert of the change set reverts them together (STD-PKG-031).
  - **Dependencies.** Archives of dependencies given with the operation (`with`) are installed by the same change set, before the Buk that needs them; a dependency that is neither installed nor given is a `missing` conflict.
  - **Validation.** The sandbox makes the installation exactly as the merge would and reports the first error of a rule of this standard as a finding `{buk, code, details}`; the findings of scenarios are `{buk, scenario, step, expected, got}` or `{…, reason}`. An item whose object exists on the target without having come from the Buk is a finding `{path, object_id, reason}`: a Buk does not take over an object. The merge makes the same checks again, so a target that changed after the staging fails the merge with `PKG.VALIDATION_FAILED` and stays as it was; the change set stays approved.
  - **Ended objects.** An item whose object exists but has ended — after a removal or a revert — is made valid again from the date of the merge with the body of the item.
  - **Adapter operation.** `buk_install {archive, with, target, change_set, loader, principal, grants, verifications}` stages and returns `{buk, version, action, loader, change_set, plan, lock}`; `change_set` is the identifier of the change set to open. The change set is then submitted, approved and merged with `change_set`. Installing the version that is installed fails with `TXN.ALREADY_EXISTS`.
  - **Since 1.0-rc12 (DEC-117, finding PK-2).** The trial of a staging — the installation on a sandbox and the run of the scenarios — MUST leave no change: when a staging is refused, the target, the other branches, the change sets, the class and value type declarations, the schema versions, the stored archives and the trusted publishers are as before the call, and no loader or sandbox branch of the trial exists. Only an accepted staging leaves the loader branch with the record of what is staged, the change set and the archives. How an implementation achieves this (a copy, an overlay that is discarded, compensation) is its own; a trial branch that an implementation creates is removed before the call returns. With findings LN-1 and PK-7 (STD-CLS-050): the declarations of a trial are not visible to any other caller. An item whose object has an empty timeline (STD-OBJ-013, finding CL-1) is written as a `create`.

  Since 1.0-rc13 (DEC-126; DEC-125 item 3, finding PK-3 of PH-2 step 7):
  - **The merge is atomic.** The merge of a change set that installs, upgrades or removes a Buk applies whole or not at all, on a protected line as on any branch: its commits, the installation record, the registrations of classes and the state of the change set become visible together. A failure at any point of the merge — a migration, a validation, a scenario of the target, the store — leaves the line, the change set (still `approved`) and the installation records as they were before the merge, and the merge can be asked again. No reader sees a line that holds a part of an installation.

```yaml
DAT-PkgInstallation:
  name: { type: text, required: true, description: "name of the Buk" }
  version: { type: text, required: true, description: "installed (or, for status staged, staged) version" }
  publisher: { type: text, required: true, description: "DID of the publisher" }
  archive_root: { type: text, required: true, description: "root of the archive of the version" }
  status: { type: enum, required: true, description: "staged | installed | removed" }
  namespaces: { type: list, required: false, description: "namespaces the Buk owns" }
  dependencies: { type: list, required: false, description: "DAT-PkgDependency items of the manifest" }
  lock: { type: composite, required: false, description: "DAT-PkgLock of the resolution that installed the version" }
  classes: { type: map, required: false, description: "class name to the schema version the installed version declares" }
  items: { type: list, required: false, description: "DAT-PkgItem items" }
  configuration: { type: map, required: false, description: "configuration entry to its value (null: not set)" }
  history: { type: list, required: false, description: "DAT-PkgHistoryEntry items, oldest first" }
  genesis: { type: boolean, required: false, description: "true for a Buk installed at bootstrap" }
  description: { type: text, required: false, description: "description of the manifest" }
  staged: { type: composite, required: false, description: "what a loader branch stages: {version, archive_root, action, plan, lock_id, by, at}" }
  verification: { type: composite, required: false, description: "{status, verified_by} of the verification record the installation was admitted with" }

DAT-PkgHistoryEntry:
  action: { type: enum, required: true, description: "install | upgrade | remove" }
  version: { type: text, required: true, description: "version installed, or removed" }
  from_version: { type: text, required: false, description: "version before an upgrade" }
  by: { type: text, required: true, description: "principal who staged the operation" }
  at: { type: instant, required: true, description: "time of the merge" }
  change_set: { type: uuid, required: false, description: "change set of the operation; absent at bootstrap" }
```

### STD-PKG-021 — Install plan
- **Clause:** Before anything is committed to the target, an installation, upgrade or removal MUST present a plan (`DAT-PkgPlan`) that lists, with counts, the classes, extensions, sheets, logic, views, seed data, subscriptions, schedules, connectors, other assets and required configuration that are added, changed or removed, the capabilities the Buk requests, the Buks installed with it and its class changes. The objects of the plan MUST be exactly the objects the merge adds, changes or ends on the target, apart from the installation records and the change set itself.
- **Grammar / Schema:** `DAT-PkgPlan`, `DAT-PkgPlanCategory`
- **Conformance vectors:** VER-CONF-6460…6469
- **Satisfies:** FR-PKG-033, FR-PKG-031
- **Notes:** Since 1.0-rc11 (DEC-107).
  - **Categories.** An item is counted in the first that fits: `classes` (class items), `seeds` (seed items), `extensions` (`ClassExtension`), `sheets` (`GovernanceSheet`, `PropertyDecl`, `DecisionTable`, `RuleAttachment`, `RuleTest` and their subclasses), `connectors`, `subscriptions`, `schedules`, `views` (below `ViewAsset`), `logic` (below `LogicAsset`), `other`; `configuration` lists the entries of the manifest. Each category has `add`, `change`, `remove`, their sum `count` and the `items` `{path, op, object_id | class}`.
  - **Objects.** `objects` lists `{object_id, class, op}` with `op` `added`, `changed` or `ended`, ordered by object identifier, for the Buk and the dependencies installed with it. It equals the entries of the diff (STD-VER-030) between the target before and after the merge without the records and the change set; a vector compares both.
  - **Class changes.** `class_changes` lists `{class, from, to, classification, lens?, one_way?}`; `reversible` is false when a lens of the upgrade is one-way (STD-PKG-031).
  - `also` lists the Buks installed with the one asked for (`{buk, version, action}`), `packages` the selection of the lock, `warnings` the deprecation notices that apply (STD-PKG-041), `read_only` (removal) the classes whose data stays.

```yaml
DAT-PkgPlan:
  buk: { type: text, required: true, description: "name of the Buk" }
  version: { type: text, required: true, description: "version installed, upgraded to, or removed" }
  from_version: { type: text, required: false, description: "installed version before an upgrade" }
  action: { type: enum, required: true, description: "install | upgrade | remove" }
  archive_root: { type: text, required: true, description: "root of the archive" }
  categories: { type: map, required: true, description: "category name to DAT-PkgPlanCategory" }
  objects: { type: list, required: true, description: "{object_id, class, op} for every object the merge adds, changes or ends" }
  capabilities: { type: list, required: false, description: "capabilities the Buk requests" }
  packages: { type: list, required: false, description: "{name, version} of the selection" }
  also: { type: list, required: false, description: "{buk, version, action} of the Buks installed with it" }
  class_changes: { type: list, required: false, description: "{class, from, to, classification, lens, one_way}" }
  reversible: { type: boolean, required: true, description: "false when the operation cannot be reverted" }
  read_only: { type: list, required: false, description: "classes whose data stays read-only after a removal" }
  warnings: { type: list, required: true, description: "deprecation warnings" }

DAT-PkgPlanCategory:
  add: { type: integer, required: true, description: "items added" }
  change: { type: integer, required: true, description: "items changed" }
  remove: { type: integer, required: true, description: "items removed" }
  count: { type: integer, required: true, description: "add + change + remove" }
  items: { type: list, required: true, description: "{path, op, object_id | class}; for configuration {name, type, required}" }
```

### STD-PKG-022 — Permissions and audit
- **Clause:** Installing, upgrading and removing a Buk MUST each require its own permission — `buk.install`, `buk.upgrade`, `buk.remove` — of the principal who stages the operation; without it the operation MUST fail with `IAM.DENIED` and change nothing. Each operation MUST be audited: the merge commit carries the change set with its approvals, and the installation record keeps a history entry with the action, the versions, the principal, the time and the change set.
- **Grammar / Schema:** `DAT-PkgHistoryEntry`
- **Conformance vectors:** VER-CONF-6470…6479
- **Satisfies:** FR-PKG-032
- **Notes:** Since 1.0-rc11 (DEC-107). How permissions are granted is the access model of the implementation. In vectors the input member `grants` lists the permissions of the principal, as it does for `execute` (STD-CONF-005, STD-ISA-005); when it is absent the adapter does not check. The details of the refusal name the `permission`. The merge itself is authorised as a change-set merge (STD-VER-021, STD-LGS-041). Since 1.0-rc12 (DEC-117, findings SV-6, PK-12): over the protocol the permissions are checked against the grants of the session (STD-PROTO-014).

  Since 1.0-rc13 (DEC-126; DEC-119 item 4, step 3 of PH-3):
  - **Permissions are policy actions.** Where the implementation decides access by policies, `buk.install`, `buk.upgrade` and `buk.remove` are actions of its policy language, decided for the principal who stages the operation on the target branch; a `grants` list only narrows them (STD-ISA-005). `Policy` objects a Buk ships are objects of the installation like its other configuration: they take effect with the merge of its change set, and not on the loader branch.

### STD-PKG-023 — Namespace ownership
- **Clause:** A Buk MUST declare classes only in its own namespaces, and a class MUST be declared by one Buk: an archive that declares a class which exists in the VAE outside the Buk, or outside the namespaces of its manifest, MUST be refused with `PKG.NAMESPACE_VIOLATION`. The namespaces of the Buks installed on a branch MUST NOT overlap (STD-PKG-012).
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-6480…6489
- **Satisfies:** FR-PKG-023, FR-PKG-031
- **Notes:** Since 1.0-rc11 (DEC-107). The details name the `path` of the item and the `class` or `namespace`. A Buk extends a class of another Buk by a `ClassExtension` object (STD-CLS-030) or a subclass in its own namespace, not by declaring it again. Classes declared in a VAE without a Buk (for example by `load_genesis` of the adapter) belong to no Buk and are not gated by STD-PKG-020.

### STD-PKG-024 — Required configuration
- **Clause:** A Buk MAY declare configuration entries its administrator has to provide. The values MUST be kept with the installation record, validated against the declared type. While a required entry has no value, calling a port of the classes that wait for it MUST fail with `PKG.CONFIGURATION_INCOMPLETE`, the details naming the missing entries; reading and writing data is not affected.
- **Grammar / Schema:** `DAT-PkgConfigEntry`
- **Conformance vectors:** VER-CONF-6490…6499
- **Satisfies:** FR-PKG-034
- **Part:** `PackageAdministration` — optional part, not part of BPA 1.0 (STD-CONF-006, DEC-117)
- **Notes:** Since 1.0-rc11 (DEC-107). An entry without `classes` gates the ports of every class of the Buk. `buk_configure {branch, buk, values, principal}` sets values in one commit (null clears one); an entry the manifest does not declare is refused with `MODEL.INVALID_VALUE`. The record is a configuration asset, so on a protected branch the values arrive by a change set from a working branch (STD-VER-012). `buks` and `buk_info` show `configuration_missing` while required entries have no value. Secrets are not configuration values: a connector references its credentials as STD-ISA-090 says. An upgrade keeps the values of entries that the new version still declares.

## 4. Upgrade and rollback

### STD-PKG-030 — Upgrade
- **Clause:** Installing a higher version of an installed Buk MUST follow STD-PKG-020 and present the difference from the installed version: items added, changed (another content identifier at the same path) and removed. Each class change MUST be classified against the installed declaration (STD-CLS-050) when the upgrade is staged; a change that needs a lens MUST be shipped with one as a migration (STD-PKG-003), and the totality of the lens (STD-CLS-062) MUST be checked against the data of the target. The merge MUST apply the class changes and lenses. Branches that inherit from the target MUST keep their overrides: a changed object that an overlay overrides is reported there as an upstream change (STD-VER-082), one conflict list per overlay.
- **Grammar / Schema:** `DAT-PkgPlan`
- **Conformance vectors:** VER-CONF-6500…6519
- **Satisfies:** FR-PKG-041, FR-PKG-042
- **Notes:** Since 1.0-rc11 (DEC-107).
  - **Objects.** A changed `object` or seed item updates its object with the fields that differ between the two versions of the item, so a field the administrator changed and the publisher did not stays. An `object` item the new version no longer ships is ended at the date of the merge; seed data it no longer ships stays.
  - **Classes.** A class whose declaration is unchanged is not touched. A changed declaration has the schema version of the installed one plus one. A class change without the lens it needs fails the staging with `PKG.VALIDATION_FAILED` and a finding with the code `MODEL.LENS_REQUIRED`; a lens that is not total for the stored data gives `MODEL.MIGRATION_REQUIRED`.
  - **Overlays.** Nothing is merged into an overlay: it inherits the upgraded parent line, its overrides stay in force, and `upstream_changes` of each overlay lists the overridden objects the upgrade changed, to be merged or acknowledged with `resolve_upstream`.
  - **Dependents.** The dependencies of the installed Buks are requirements of the resolution of the upgrade (STD-PKG-011): a version that an installed Buk does not accept is refused with `PKG.RESOLUTION_FAILED`, naming that Buk.
  - A downgrade is not an upgrade: it is refused (STD-PKG-011); going back is a revert (STD-PKG-031).

  Since 1.0-rc13 (DEC-126; finding LV-16 of PH-3 step 4, DEC-124 item 1a):
  - **Port changes of an upgrade.** An upgrade that is not a major version carries the port changes STD-CLS-050 classifies as additive: a new port, parameters added to a port that a call may leave out (1.0-rc12), and a change of the `ui` or the `description` of a port alone (1.0-rc13). Every other change of a port needs a major version.

### STD-PKG-031 — Rollback
- **Clause:** An installation, upgrade or removal MUST be revertible by reverting its change set (STD-VER-070): one revert commit undoes the objects, the seeds and the record of all commits of the merge. The schema versions of classes MUST NOT be lowered by a revert: data written under the new schema is retained and is read in the earlier schema version through the lenses (STD-CLS-061). An upgrade that ships a one-way lens MUST state `reversible: false` in its plan, and its revert MUST be refused with `MODEL.LENS_REQUIRED`.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-6520…6529
- **Satisfies:** FR-PKG-044
- **Notes:** Since 1.0-rc11 (DEC-107). After the revert of an upgrade the record names the earlier version again and `classes` its schema versions; the classes stay at their current schema versions, and clients of the earlier version read and write in its schema version through the lenses (STD-CLS-061). A version of the Buk that declares a class at a schema version below the current one can be installed; it does not change the class. Whether the logic assets of an earlier version run unchanged against the later schema is not defined by BPA 1.0-rc11; they run on the current schema version. After the revert of an installation the record is gone from the branch, so the classes of the Buk are not usable there (`PKG.NOT_INSTALLED`) and the data written meanwhile stays readable. The same version can be installed again; the class declarations then need no change. Since 1.0-rc12 (DEC-117, finding CL-1): after the revert of an installation or of an upgrade, the same or a later version MUST be installable again; the objects the reverted change set had created have an empty timeline and are created again under their identifiers (STD-OBJ-013). A version staged again names another loader branch (`loader`) while the loader branch of the reverted staging exists. The revert of an installation reverses its opening entries (STD-PKG-003) and needs their `reversal_ids`. Logic of an earlier version after a revert: STD-CLS-061.

### STD-PKG-032 — Genesis Buks
- **Clause:** The Buks an implementation embeds and installs when a VAE is bootstrapped MUST be Buks of this chapter, with archives, signatures of the platform publisher and installation records on `main`. Bootstrap MUST be idempotent: installing an embedded Buk that is installed with the same root changes nothing. A later version of a genesis Buk MUST be installed by the upgrade of STD-PKG-030, with a loader branch, a plan and a change set, as for any other Buk.
- **Grammar / Schema:** `DAT-PkgInstallation`
- **Conformance vectors:** VER-CONF-6580…6589
- **Satisfies:** FR-PKG-073
- **Part:** `PackageAdministration` — optional part, not part of BPA 1.0 (STD-CONF-006, DEC-117)
- **Notes:** Since 1.0-rc11 (DEC-107). The record of a genesis Buk has `genesis: true` and a history entry without a change set, staged by the node. Adapter operation `buk_bootstrap {archive}` installs an embedded Buk on `main` and returns `{buk, version, status}` with the status `installed` or `unchanged`; another version of an installed Buk is refused with `TXN.ALREADY_EXISTS`. Which Buks an implementation embeds, and what they contain, is its own matter.

## 5. Removal and deprecation

### STD-PKG-040 — Removal
- **Clause:** Removing a Buk MUST follow the steps of STD-PKG-020 with a plan and a change set. The merge MUST end the assets the Buk installed — its sheets, logic, views, connectors and other `object` items — and set the record to `removed`. The classes of the Buk and their data MUST be kept and stay readable; writing an object of these classes or calling one of their ports MUST fail with `PKG.NOT_INSTALLED`. A Buk that an installed Buk depends on MUST NOT be removed: the operation fails with `PKG.DEPENDENTS_EXIST`, naming the dependents, until they are removed or upgraded to versions that do not depend on it.
- **Grammar / Schema:** `DAT-PkgPlan`
- **Conformance vectors:** VER-CONF-6530…6539
- **Satisfies:** FR-PKG-051, FR-PKG-053
- **Notes:** Since 1.0-rc11 (DEC-107). Seed data is data and stays. The plan lists the ended objects and, as `read_only`, the classes. Disposal of the retained data follows the retention rules of the VAE and is not part of this chapter. Installing the Buk again makes its classes usable again and its ended assets valid again from the date of that merge (STD-PKG-020); an asset that was ended on the day it began has no valid time left to continue, so a removal merged on the day of the installation is undone by a revert (STD-PKG-031) and not by a new installation. Adapter operation `buk_remove {buk, target, change_set, loader, principal, grants}`. Since 1.0-rc12 (DEC-117): opening entries (STD-PKG-003) are ledger entries and stay; value types stay declared.

### STD-PKG-041 — Deprecation notices
- **Clause:** A publisher MAY deprecate versions of a Buk with a notice (`DAT-PkgNotice`) that gives a range of versions, a message and an end-of-support date, signed by the publisher. A VAE that holds a notice MUST show it as a warning wherever an installed or staged version in its range is shown: in the plan and in the listing of the installed Buks. A notice MUST NOT block an operation.
- **Grammar / Schema:** `DAT-PkgNotice`
- **Conformance vectors:** VER-CONF-6540…6549
- **Satisfies:** FR-PKG-052
- **Part:** `PackageAdministration` — optional part, not part of BPA 1.0 (STD-CONF-006, DEC-117)
- **Notes:** Since 1.0-rc11 (DEC-107). The signature is over the content identifier of `{"buk_notice": {name, versions, message, end_of_support, publisher}}` in the domain `ubos.chunk.v1`; a notice with an unknown publisher, an invalid signature or a publisher other than that of the installed Buk is refused with `PKG.SIGNATURE_INVALID`. A later notice for the same name and range replaces the earlier one. A warning is `{kind: deprecated, buk, version, message, end_of_support}`. How notices reach a VAE is not part of BPA 1.0. Adapter operation `buk_deprecate {notice}`.

```yaml
DAT-PkgNotice:
  name: { type: text, required: true, description: "name of the Buk" }
  versions: { type: text, required: true, description: "range of the deprecated versions" }
  message: { type: text, required: true, description: "what the publisher recommends" }
  end_of_support: { type: date, required: true, description: "date after which the versions are not supported" }
  publisher: { type: text, required: true, description: "DID of the publisher" }
  signature: { type: composite, required: true, description: "DAT-Signature of the publisher over the notice" }
```

## 6. Verification

### STD-PKG-050 — Verification record
- **Clause:** Verification of an archive MUST run these checks and record the result of each: `archive` (integrity, STD-PKG-002, -003), `signature`, `abi` (STD-PKG-010), `capabilities` (the manifest requests every capability its logic assets declare), `documentation` (every class and field has a label and a description), `namespaces` (STD-PKG-023), `dependencies` (the resolution with the given dependencies), `lenses` (the installation in a clean VAE, over the previous version when one is given: class changes, lenses and their totality), `logic` (the verification of each logic asset, STD-CTX-023) and `scenarios` (every scenario, in the clean VAE). The status is `verified` when all checks pass, otherwise `not_verified`, with the findings of each failed check. The record MUST be signed by the verifier, and verifying the same archive with the same inputs MUST give the same record body.
- **Grammar / Schema:** `DAT-PkgVerification`, `DAT-PkgCheck`
- **Conformance vectors:** VER-CONF-6550…6569
- **Satisfies:** FR-PKG-061, FR-PKG-042
- **Notes:** Since 1.0-rc11 (DEC-107).
  - **Clean VAE.** A VAE with the genesis classes only, in which the given `dependencies` and the `previous` version are installed as at bootstrap, and a sandbox branch on which the archive is installed. Nothing of the verifying VAE is read, so the record does not depend on where it is made.
  - **Order.** The checks are recorded in the order of the clause. When the archive is not sound only `archive` is recorded. When `dependencies`, `lenses` or `logic` fails, the later checks are recorded as failed with the finding `{reason: "not run"}`.
  - **The record.** `record_id` is the content identifier of `{"buk_verification": body}` in the domain `ubos.chunk.v1`, the body being the record without `record_id` and `signature`; the signature (role `notary`) is over `record_id`. The body carries no time, so that it is reproducible (FR-PKG-063 asks the same of anyone who verifies again).
  - Tests of coverage and an ontology lint beyond the documentation check are checks of the publishing tools and not of BPA 1.0-rc11.
  - Adapter operation `buk_verify {archive, previous, dependencies, publishers}` returns the record, signed by the node; `publishers` gives the DID documents to check the signature with, otherwise those the VAE trusts.
  - **Since 1.0-rc12 (DEC-117).** Finding DM-1: the record states what the archive was verified over — `previous_root`, the root of the `previous` archive or null, and `dependency_roots`, the roots of the given `dependencies` in ascending order; both are part of the signed body, so the record of a first installation and the record of an upgrade differ. Finding PK-11, the content of the clean VAE: the genesis classes of the BPA release of the verifier (STD-CLS-010 and the classes the clauses declare), no Buk but the given `dependencies` and `previous`, no object, entry, policy, sheet or configuration value besides theirs, the trusted publishers given by `publishers` (or those of the verifying VAE), and the clock of the verifying VAE; a scenario with a clock (STD-PKG-003) runs in its own isolated sandbox at that clock, so its result does not depend on the date of the verification. The clean VAE need not be durable. The record is signed by the node that verifies (role `notary`); what an implementation adds to its own model beyond the genesis classes is not part of the clean VAE.

```yaml
DAT-PkgVerification:
  archive_root: { type: text, required: true, description: "root of the verified archive" }
  name: { type: text, required: true, description: "name of the Buk" }
  version: { type: text, required: true, description: "version of the Buk" }
  verifier_version: { type: text, required: true, description: "version of the verifier" }
  abi: { type: text, required: true, description: "ABI the archive was verified against" }
  checks: { type: list, required: true, description: "DAT-PkgCheck items in the order of STD-PKG-050" }
  previous_root: { type: text, required: false, description: "since 1.0-rc12: root of the previous version the archive was verified over, or null" }
  dependency_roots: { type: list, required: false, description: "since 1.0-rc12: roots of the dependencies the archive was verified with, ascending" }
  status: { type: enum, required: true, description: "verified | not_verified" }
  verified_by: { type: text, required: true, description: "DID of the verifier" }
  record_id: { type: text, required: true, description: "content identifier of the record body" }
  signature: { type: composite, required: true, description: "DAT-Signature of the verifier over record_id" }

DAT-PkgCheck:
  name: { type: text, required: true, description: "name of the check" }
  result: { type: enum, required: true, description: "pass | fail" }
  findings: { type: list, required: true, description: "findings of a failed check" }
```

### STD-PKG-051 — Verified Buks on protected lines
- **Clause:** Installing or upgrading a Buk on a `main` or `release` branch MUST require, for the Buk and for every dependency installed with it, a verification record with the status `verified` for the root of the archive, signed by the node or by a verifier the VAE trusts; otherwise the operation MUST fail with `PKG.NOT_VERIFIED`. On other branch kinds a signed Buk MAY be installed without a record. An installation MUST reach `main` or `release` only by its own change set or by bootstrap: a merge that would add an installed Buk or change the version, the status, the items, the classes or the lock of an installation MUST be refused with `PKG.NOT_VERIFIED`.
- **Grammar / Schema:** `DAT-PkgVerification`
- **Conformance vectors:** VER-CONF-6570…6579, VER-CONF-6805…6834
- **Satisfies:** FR-PKG-062
- **Notes:** Since 1.0-rc11 (DEC-107). The details give the `reason`: `no verification record`, `the record is not signed by a trusted verifier`, `not verified` (with the `failed` checks) or `an installation reaches a protected line by its own change set`. The records are given with the operation (`verifications`); the record of the installation keeps `{status, verified_by}`. The merge preview of a change set reports the refusal of the last sentence as a validation finding, so such a change set cannot be submitted. Configuration values are not part of the comparison (STD-PKG-024). A VAE whose purpose is `sandbox` may admit unverified Buks on every branch; VAE purposes are outside the conformance vectors. Since 1.0-rc12 (DEC-117, finding DM-1): on a protected line the record of each archive MUST have been made over what the installation finds: `previous_root` equals the archive root of the installed version of the Buk (null for a first installation), and `dependency_roots` equals the archive roots of the Buks the Buk depends on, directly or not, in the lock of the installation. Otherwise the installation is refused with `PKG.NOT_VERIFIED` and the reason `the record was made over another installed version` (details `previous_root`, `installed`) or `the record was made over another set of dependencies` (details `dependency_roots`, `locked`); a record without the two members (a record of 1.0-rc11) is refused with the reason `the record does not state previous_root`. VER-CONF-6574 carried such a record and is superseded.

  Since 1.0-rc13 (DEC-126; DEC-119 item 4, finding PK-5 of PH-2 step 7):
  - **How the own change set is recognised.** What the own change set of a Buk brings to a protected line is the record its loader branch staged: a new installation record with the status `staged`, or the member `staged` of the record of the installed version. The merge compares the installation records of the result with those of the target: a new record with another status, and a record that differs in `version`, `archive_root`, `status`, `items`, `classes` or `lock` without being staged, are an installation that did not come by its own change set, whatever branch or change set carries them, and are refused with `PKG.NOT_VERIFIED`. The identifier of the change set and the name of the branch are not what is checked. The merge of the own change set then turns what was staged into the installed record (STD-PKG-020).

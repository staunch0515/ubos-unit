# 9. Upgrades: versions, schema versions and lenses

A Buk that is in use changes: a field is added, a value is renamed, a port gets a
parameter. This chapter describes how a new version of a Buk is written so that a VAE
with data can take it, what happens to stored data, how an upgrade is taken back, and
what cannot be taken back.

The rules are those of the standard — STD-CLS-050 (change classification), STD-CLS-060 …
-062 (lenses) in `standard/spec/03-class-system.md`, and STD-PKG-030 (upgrade), STD-PKG-031
(rollback) in `standard/spec/19-packages.md`. Every statement of this chapter about
behaviour was observed with the three versions of one example Buk:

| Example | Version | What it changes |
|---|---|---|
| `examples/b-upgrade-v1/` | 1.0.0 | the start: `Ticket` at schema version 1 |
| `examples/b-upgrade-v2/` | 1.1.0 | `Ticket` at schema version 2 with a **two-way** lens; changed seed |
| `examples/b-upgrade-v3/` | 2.0.0 | `Ticket` at schema version 3 with a **one-way** lens |

`examples/b-build.sh` builds the three archives and verifies each as the upgrade of the
one before; `examples/b-upgrade.py` installs them one after the other on a development
Server and checks every statement of sections 9.5 to 9.8 (29 checks; it passes on the
in-memory Server and on PostgreSQL). The larger real case is `buks/leave/`:
1.0 → 1.1 → 2.0 → 2.1 (`buks/leave/README.md`).

## 9.1 Three kinds of version

| Version | Where | Who raises it | Rule |
|---|---|---|---|
| **Buk version** | `version` of `[project]` in `forge.toml` (`1.1.0`) | the author, for every release | Semantic version. A VAE installs a higher version over the installed one as an **upgrade**; a lower one is refused (`PKG.RESOLUTION_FAILED`, conflict kind `downgrade`). |
| **Schema version** of a class | `schema_version` of the class declaration (an integer) | the author, whenever the declaration of that class changes in any way | The installed number plus one — exactly one step per upgrade. A class that did not change keeps its number. |
| **ABI** | `abi` of `[project]` and of every asset (`"1.0"`) | the platform | BPA 1.0 has the one ABI 1.0. |

A VAE holds one declaration per class, for all its branches. The schema version of a
class in a VAE only ever goes up — also when an upgrade is reverted (9.7).

Each version of a Buk is a complete project. The convention of this repository is one
directory per version (`buks/leave/v1.0`, `v1.1` …), the later one a copy of the earlier
one with the changes; `diff -ru` of two directories is the whole upgrade.

<a id="kw-lens-change"></a>
## 9.2 What changed? The classification

When an upgrade is staged, the kernel compares each class declaration of the new version
with the installed one and **computes** the classification of the change (STD-CLS-050).
The author does not declare it.

| Classification | Changes | What the upgrade needs |
|---|---|---|
| `additive` | a new optional field; a new required field **with a default**; a new port; parameters added to a port that a call may leave out; a changed `label` or `description`; a changed `ui` or `description` of a port; a constraint change that all stored objects satisfy | the next `schema_version`, nothing else |
| `lens_required` | a removed field; a renamed field (a removal and an addition); a changed type; a new required field without a default; a constraint change that stored objects violate but satisfy once a lens maps them (renamed enum values) | the next `schema_version` **and a lens** for the step |
| `breaking` | a removed port; a removed or newly required parameter; a changed kind, permission, guard or implementation of a port; a changed `kind`, `parent`, `namespace` or abstractness of the class; a constraint change that stored objects violate also after the lens; a lens that fails the totality check | **refused** (`MODEL.MIGRATION_REQUIRED`) |

The change of a class is classified by its highest item. A change of the effective fields
of a class is also a change of every subclass that inherits them; the kernel raises their
schema versions itself.

What this means in practice, each observed with `forge verify --previous`:

- **Every change needs the next schema version**, also a changed label. A changed
  declaration with the old number fails the check `lenses` with `MODEL.INVALID_VALUE`
  and no message.
- **A missing lens** is reported with the change:
  `{"code": "MODEL.LENS_REQUIRED", "changes": [{"change": "field_removed", "classification": "lens_required", "field": "note"}]}`.
- **A breaking change is refused whatever the Buk version is** — also in a major version:
  `{"code": "MODEL.MIGRATION_REQUIRED", "classification": "breaking", "changes": [{"change": "port_changed", "port": "escalate"}]}`.
  BPA 1.0 has no way to retire a port, and a changed `default`, `label` or `description`
  of an existing parameter counts as a changed port ([P-27](12-pitfalls-and-limits.md#p-27)). A Buk keeps the old port word for word and adds a
  new one; the old function forwards to the new one (`run.port`), as `buks/leave/v2.0`
  does for the ports of 1.x.
- **One schema step per class per upgrade.** 2.0.0 of the example (schema version 3) is
  not accepted over 1.0.0 (schema version 1): the check `lenses` fails with
  `MODEL.INVALID_VALUE`. A VAE at 1.0.0 installs 1.1.0 first, then 2.0.0. A release that
  must be installable over several older releases changes each class by at most one step
  relative to each of them — in practice: publish every step, and upgrade through them.

Not a class change: the logic (an asset is replaced as a whole), the objects of `sheets/`
and `views/`, the seed, the tests. They are items of the archive and are compared by
content (9.6).

## 9.3 Lenses

A **lens** maps the body of an object between two consecutive schema versions of its
class: *forward* (from `from` to `to`) and *backward*. The kernel applies it **when a body
is read**; nothing stored is rewritten (STD-CLS-061). A ticket stored under schema
version 1 keeps its stored version for ever and is read as a version-2 ticket from the
upgrade on.

Lenses are written in the file of `model/` that declares the class, under the key
`lenses`, next to `classes`:

```yaml
classes:
  - name: Ticket
    schema_version: 2
    fields:
      - {name: subject, label: Subject, description: What the ticket is about, type: text, required: true}
      - {name: priority, label: Priority, description: How urgent, type: enum, required: true, constraints: {allowed_values: [normal, urgent]}}
      - {name: note, label: Note, description: Internal note, type: text}
      - {name: channel, label: Channel, description: How the request came in, type: enum, required: true, constraints: {allowed_values: [email, phone, chat]}}

lenses:
  - class: Ticket
    from: 1
    to: 2
    ops:
      - {op: rename, from: prio, to: priority}
      - {op: map_enum, field: priority, mapping: {low: normal, high: urgent}}
      - {op: default, field: channel, value: email}
```

(`examples/b-upgrade-v2/model/tickets.yaml`.) `forge pack` ships each lens as an object
of the class `Lens` (`lenses/<class>-<to>`) and a `migration` item that names it
(`migrations/<class>-<to>`).

<a id="kw-lens-body"></a>
### Members of a lens

| Member | Type | Meaning |
|---|---|---|
| `class` | text | The class. |
| `from` | integer | The source schema version (at least 1). |
| `to` | integer | The target schema version: `from` + 1, nothing else. |
| `ops` | list | The operations, applied in order forward and in reverse order backward. At least one. |
| `one_way` | boolean | `true` when the lens has no backward direction (9.4). |
| `one_way_reason` | text | Required with `one_way`. |
| `residual_forward`, `residual_backward` | | Not available: `LOGIC.NOT_AVAILABLE`. |

A malformed lens is a finding of `forge check` in the stage `model`
(`MODEL.DECLARATION_INCOMPLETE` for a missing member or parameter, `MODEL.INVALID_VALUE`
for a wrong step or an unknown operation).

<a id="kw-lens-op"></a>
### The nine operations

STD-CLS-060; the parameters are those the code requires
(`crates/ubos-model/src/lens.rs`).

| `op` | Parameters | Forward | Backward |
|---|---|---|---|
| `rename` | `from`, `to` | move the value of `from` to `to` | move it back |
| `default` | `field`, `value` | set `value` when the field is absent | drop the field when it equals `value` |
| `map_enum` | `field`, `mapping` (a map old → new) | map the value | the inverse mapping; a mapping that is not injective makes the lens one-way |
| `convert` | `field`, `from_type`, `to_type`, `forward_expr`, `backward_expr` | apply `forward_expr` | apply `backward_expr` |
| `split` | `from`, `to` (a list of fields), `forward` (one expression per part), `backward` (one expression) | compute the parts from `from` | join the parts |
| `join` | `from` (a list of fields), `to`, `forward` (one expression), `backward` (one expression per part) | combine the parts into `to` | split `to` |
| `nest` | `fields` (a list), `into` | move the fields into the composite `into` | flatten |
| `unnest` | `from`, `fields` (a list) | flatten the composite `from` | nest |
| `drop_with_archive` | `field` | move the value into the body member `_archived.<field>` | restore it |

<a id="kw-lens-op-member"></a>
The parameters, one by one:

| Parameter | Of | Meaning |
|---|---|---|
| `op` | every operation | The name of the operation. |
| `from` | `rename`, `split`, `join`, `unnest` | The field (for `join`: the list of fields) the operation reads in the earlier version. |
| `to` | `rename`, `split`, `join` | The field (for `split`: the list of fields) it writes in the later version. |
| `field` | `default`, `map_enum`, `convert`, `drop_with_archive` | The one field the operation works on. |
| `value` | `default` | The value an absent field receives. |
| `mapping` | `map_enum` | A map from each old value to its new value. |
| `from_type`, `to_type` | `convert` | The value type of the field before and after. |
| `forward_expr`, `backward_expr` | `convert` | The expression that computes the new value from the old one, and the one for the way back. |
| `forward`, `backward` | `split`, `join` | The expressions of the two directions: a list with one expression per part where parts are computed, one expression where they are combined. |
| `fields` | `nest`, `unnest` | The list of fields moved into, or out of, the composite. |
| `into` | `nest` | The composite field that receives them. |

The expressions of `convert`, `split` and `join` are L1 expressions ([chapter 06](06-logic.md) §6.3) that read
the body as `params`: `forward_expr: 'decimal(params.amount)'`.

The example uses `rename`, `map_enum` and `default`; the other six are documented from
the code and the standard and are not exercised by an example of this chapter.

Hints:

- A **rename** is `rename`, not "remove and add": the classification sees a removed and a
  new field, and the lens is what tells the kernel they are one.
- A **new required field** needs `default` (or a default in the field declaration, which
  makes the change `additive` and needs no lens).
- To **remove a field**, use `drop_with_archive`: the value stays readable for a reader
  of the old version, and the round trip stays exact.
- Operations run in order: in the example `map_enum` names the field by its *new* name
  `priority`, because `rename` ran before it.
- A fresh installation of 1.1.0 records no step 1 → 2: the class is simply declared at
  schema version 2 and the lens is never applied there. Lenses matter only where the
  earlier version held data.

### The totality check

Before a class change with a lens takes effect, the kernel checks the lens
(STD-CLS-062): for generated values of every field the lens touches, and for a sample of
the stored objects of the class (up to 10,000), the body mapped forward must conform to
the new declaration, and — unless the lens is one-way — mapped back it must equal the
original. A lens that fails makes the change `breaking`.

The check runs twice: in `forge verify --previous`, in a clean VAE that holds only the
seed of the previous version; and at the staging of the upgrade, on the data of the
target VAE. The second is the one that sees real data, so a lens that passes verification
can still refuse an upgrade (`PKG.VALIDATION_FAILED` with the finding
`MODEL.MIGRATION_REQUIRED`) — for example a `map_enum` that does not name a value which
only the customer's data holds.

## 9.4 Two-way and one-way lenses

A lens is **two-way** when every operation can be taken backward exactly. Then

- a client or a logic of the earlier version keeps reading and writing in the earlier
  schema version;
- the upgrade can be reverted.

A lens is **one-way** when information is lost forward. The only declarative case is a
`map_enum` whose mapping maps two values to one:

```yaml
lenses:
  - class: Ticket
    from: 2
    to: 3
    one_way: true
    one_way_reason: email and chat are both written; the channel of a ticket of version 3 does not say which it was
    ops:
      - {op: map_enum, field: channel, mapping: {email: written, chat: written, phone: spoken}}
```

(`examples/b-upgrade-v3/model/tickets.yaml`.) A mapping that is not injective without
`one_way: true` is refused (`MODEL.INVALID_VALUE`: "a mapping that is not injective makes
the lens one-way"), and `one_way` without `one_way_reason` as well
(`MODEL.DECLARATION_INCOMPLETE`).

Consequences of a one-way lens, all observed:

- the plan of the upgrade states `reversible: false` and marks the class change
  `one_way: true`;
- a body written under the new schema version cannot be read in the earlier one
  (`MODEL.LENS_REQUIRED`); a version *stored* in the earlier schema version is still read
  in it;
- **the revert of the upgrade is refused** with `MODEL.LENS_REQUIRED` (9.7).

Avoid a one-way lens when a two-way form exists: keep the old value with
`drop_with_archive`, or add the coarser value as a new field next to the old one.

## 9.5 The upgrade, step by step

### Author

1. Copy the project directory of the installed version.
2. Raise `version` in `forge.toml`.
3. Change the model. For every class whose declaration changed: `schema_version` + 1, and
   a lens when the change is `lens_required` (9.2).
4. Change the logic, the sheets, the seed, the tests. The shipped scenarios (`kind: buk`)
   are those of the new version: they run at the upgrade on the data of the target.
5. `forge check`, `forge test`: these see a fresh installation of the new version only.
6. `forge pack`, `forge sign`.
7. **`forge verify <new archive> --previous <installed archive> …`**: this is the test of
   the upgrade. In a clean VAE it installs the previous archive, stages the new one over
   it, classifies the class changes, runs the totality check of the lenses, verifies the
   logic and runs the shipped scenarios after the upgrade. Its ten checks are `archive`,
   `signature`, `abi`, `capabilities`, `documentation`, `namespaces`, `dependencies`,
   `lenses`, `logic`, `scenarios`; the record it writes is what the Server asks for.

```
forge verify dist/b-upgrade-1.1.0.buk --previous dist/b-upgrade-1.0.0.buk \
    --publishers dist/publisher.json --key verifier.key --did did:web:verifier.example \
    --verifier dist/verifier.json --out dist/b-upgrade-1.1.0.verification.json
```

A failed check is printed with its finding; for the check `lenses` the finding often
holds only a code (`MODEL.INVALID_VALUE`) without the message. The usual causes are in
9.2 and 9.9.

### Server

An upgrade is installed exactly like a first installation ([chapter 10](10-external-interfaces.md) §10.7, "Installing a
Buk"): `POST /api/v1/admin/buks/install` with the archive and its verification record
stages it; the answer has `action: "upgrade"`, the open change set and the **plan**;
the change set is then submitted, approved by a second administrator and merged.

- **The record must be the upgrade record.** A record made without `--previous`, or over
  another version than the installed one, is refused on `main`:
  `PKG.NOT_VERIFIED`, "the record was made over another installed version".
- **Nothing changes before the merge.** Staging validates on a sandbox copy; the class
  changes, the lenses, the logic, the objects and the seed take effect with the merge of
  the change set.
- **The shipped scenarios of the new version run** at the staging, on a sandbox of the
  target with its data. A failing scenario refuses the upgrade (`PKG.VALIDATION_FAILED`).
  This is why a shipped scenario uses objects of its own and no fixed dates of a past
  year.

The plan of the example's upgrade to 1.1.0 (shortened):

```json
{"buk": "b-upgrade", "version": "1.1.0", "from_version": "1.0.0", "action": "upgrade",
 "class_changes": [{"class": "Ticket", "from": 1, "to": 2, "classification": "lens_required", "lens": "lenses/ticket-2"}],
 "reversible": true, "capabilities": ["commit", "read"], "warnings": []}
```

`categories` of the plan lists every item added, changed and removed (classes, logic,
seeds, sheets, views, …).

### After the merge

Observed with the example (two tickets written under 1.0.0 before the upgrade):

| Read | Result |
|---|---|
| a ticket stored under version 1, read normally | `{subject, priority: normal, note, channel: email}` — renamed, mapped, defaulted |
| its stored version | unchanged (the same `version_hash` as before the upgrade) |
| the same ticket read with `schema_version: 1` | `{subject, prio: high}` as it was written |
| a ticket written under 1.1.0 with `channel: phone`, read with `schema_version: 1` | `{subject, prio: high, channel: phone}` — backward: `priority` renamed and mapped back; `channel` is dropped only when it equals the default |

`schema_version` is a selector of a read over the protocol (`query {read: <uri>,
schema_version: 1}`); queries, lists, views and the reads of logic use the current schema
version (logic: that of its Buk, 9.7). Queries filter and order on the lensed body, so a
query on `this.priority` finds the tickets stored with `prio`.

## 9.6 Seed, sheets and logic on an upgrade

Every item of the archive (a class, an asset, an object of `sheets/` or `views/`, a seed
item, a lens) has a path and a content identifier. The upgrade compares the two archives
(STD-PKG-030):

| Item | In both versions, same content | Changed | Only in the new version | Only in the old version |
|---|---|---|---|---|
| class | untouched | class change (9.2) | declared | not exercised (the removal of a class was not tried) |
| logic asset | untouched | replaced | added | ended |
| object of `sheets/`, `views/` | untouched | updated with the fields that differ | created | **ended** at the date of the merge |
| seed item | untouched | updated with the fields that differ | created (where its `branch_kinds` name the branch) | **stays** |
| lens | untouched | — | added | ended as an object; the step of the class keeps the lens it was made with |

"Updated with the fields that differ" protects what the organisation changed. In the
example the seed item of the desk `main` changes its `hours` from `9-17` to `8-18`
between 1.0.0 and 1.1.0, and the organisation had changed its `phone` in between: after
the upgrade the desk has the new hours **and** the organisation's phone. A field the
publisher and the organisation both changed takes the publisher's value.

The seed is therefore not a reset: it states what the publisher ships, and an upgrade
applies only what the publisher changed. Data the Buk no longer ships is left for the
organisation to end.

Three things to know:

- **An object must stay in its item.** An item whose object exists but was not shipped by
  the installed version refuses the staging (`PKG.VALIDATION_FAILED`, "the object exists
  outside the Buk"); an item keeps the class of its object.
- **A seed object of a class whose lens removes or renames a field cannot be changed in
  the same upgrade.** The update the kernel builds clears the fields the old item had and
  the new one has not, by their *old* names, which the new declaration does not have: the
  upgrade fails with `MODEL.INVALID_VALUE` (in `forge verify`: check `lenses`, no
  message). Observed with a seeded `Ticket` in the first draft of the example. Until this
  is fixed in the kernel, do not ship seed objects of a class in the upgrade that renames
  or removes one of its fields with a lens — or keep those fields out of the seed body.
- **Data migrations are logic.** A lens maps bodies when they are read; it cannot write
  other objects, post ledger entries or start workflows. Where an upgrade needs that, the
  new version ships a port that an administrator calls once after the upgrade, written to
  be safe to call twice — `LeavePolicy.migrate` of `buks/leave/v2.0` takes over the open
  requests of 1.x that way.

## 9.7 Reverting an upgrade

An upgrade is one merged change set, and it is taken back by reverting that change set
(STD-PKG-031, STD-VER-070): over the protocol

```json
{"type": "mutate", "body": {"branch": "main", "revert": {"change_set": "<id of the upgrade's change set>"}}}
```

One revert commit undoes the objects, the seed and the installation record. Observed
with the example (1.1.0 reverted to 1.0.0):

| After the revert | |
|---|---|
| the installed version | 1.0.0 again; the record states the classes at the schema versions of 1.0.0 (`{"Ticket": 1}`) |
| the logic | that of 1.0.0 |
| the seed and the sheets | as 1.0.0 shipped them (the desk has its hours `9-17` again) |
| **the schema version of `Ticket` in the VAE** | **still 2**: it is never lowered |
| a ticket written under 1.1.0 | still there, still stored in schema version 2 |
| the logic of 1.0.0 on such a ticket | works: its reads are lensed backward, its writes forward. The port `escalate` of 1.0.0 writes `prio: high`; the stored body has `priority: urgent`. |

So a revert takes the *Buk* back and keeps the *data*. The same version, or a later one,
can be staged and merged again afterwards (observed: 1.1.0 again, then 2.0.0).

### What blocks a revert

| Situation | Answer | What to do |
|---|---|---|
| The upgrade shipped a **one-way lens** | `MODEL.LENS_REQUIRED` | Nothing: the plan said `reversible: false` before the merge. Go forward with a further version. |
| An object the upgrade **created or changed** was changed again since (an administrator edited a shipped sheet or seed object) | `VER.MERGE_CONFLICT`, details `{conflicts: [{object_id, kind}]}` (observed: `ended_vs_changed` for a desk the upgrade created and the organisation then edited) | A revert never discards a later change. Go forward with a further version, or remove the Buk (`POST /api/v1/admin/buks/remove`, STD-PKG-040). |

A revert of a **first installation** removes the installation record: the classes stay
declared, their objects stay readable, and the classes are no longer usable on the branch
(`PKG.NOT_INSTALLED`) until the Buk is installed again (STD-PKG-031; not exercised by the
example).

## 9.8 Clients and logic of an earlier version

With two-way lenses, two generations work side by side (STD-CLS-061):

- a **read** names `schema_version` to get the body in an earlier version;
- a **write** that states `schema_version` older than the current one is lensed forward
  before it is stored; a change must not name a version above the current one
  (`MODEL.INVALID_VALUE`). (From the standard; the example exercises the reads and the
  writes of earlier logic, not a raw write with `schema_version`.);
- **logic** reads and writes its classes in the schema versions the installation record
  of its Buk states. For an installed version these are the current ones; after a revert
  they are the earlier ones, so the earlier logic runs unchanged.

Across a step without a lens (an `additive` step) a backward read leaves out the fields
the step added. Across a one-way lens there is no backward read of a body written after
the step.

## 9.9 When `forge verify --previous` fails

| Finding of the check `lenses` | Usual cause |
|---|---|
| `MODEL.INVALID_VALUE` (no message) | a declaration changed without `schema_version` + 1; or the new version is more than one schema step ahead of the previous one; or a changed seed item of a class whose lens removes or renames a field (9.6) |
| `MODEL.LENS_REQUIRED` with `changes` | a `lens_required` change without a lens; the finding names the change (`field_removed`, …) and the field |
| `MODEL.MIGRATION_REQUIRED` with `changes` | a breaking change (`port_changed`, …), or a lens that is not total |
| `PKG.VALIDATION_FAILED` | an item that does not fit the installed one (9.6) |

A failed check `scenarios` names the scenario and the step: a shipped scenario of the new
version that does not hold after the upgrade. `logic` and `scenarios` report "not run"
when `lenses` failed.

To find which change is refused, verify a copy of the previous version with one change at
a time.

## 9.10 Checklist

- [ ] `version` in `forge.toml` is higher than the installed one.
- [ ] Every class whose declaration changed has `schema_version` + 1 — exactly one step.
- [ ] Every removed, renamed or retyped field, and every new required field without a
      default, is covered by a lens `from` the installed version `to` the next.
- [ ] No port was removed or changed in its permission, guards, kind or implementation
      name; no parameter was removed or made required.
- [ ] A one-way lens is a decision, stated with `one_way` and its reason; everybody
      knows that the upgrade cannot be reverted.
- [ ] Shipped scenarios use their own objects and hold on a VAE with data.
- [ ] `forge verify --previous <installed archive>` says `verified`; its record is the
      one given to the Server.
- [ ] Work on stored data beyond a lens is a port that can be called twice.

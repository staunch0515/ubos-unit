# 07 — Seed data and the objects a Buk installs

A Buk installs two kinds of objects besides its classes and logic:

| Kind | Folder | What | Class of the objects |
|---|---|---|---|
| **seed** | `seed/` | business data every installation starts with: the one policy object, the leave types, a default calendar | the classes of the Buk, below `DataObject` |
| **objects** (assets) | `sheets/`, `views/` | configuration that belongs to the Buk: lifecycles, policies, governance sheets, workflows, schedules, views | the configuration classes of the kernel, below `ConfigAsset` or `ViewAsset` |

The difference matters. A data object shipped in `sheets/` is refused ("data is seed"),
and a lifecycle in `seed/` would be data the organisation edits. Rule of thumb: what
the *organisation* will change belongs in `seed/` (or is created later through ports);
what only a *new version of the Buk* changes belongs in `sheets/`.

Keep seed small. Rooms, employees, customers are the organisation's data: it enters
them through the ports of the Buk, without a new version of it. `buks/rooms` seeds one
object, the rooms policy.

## 1. Seed changes

<!-- quote: examples/a-catalog/seed/catalog.yaml -->
```yaml
changes:
  - op: create
    class: Supplier
    object_id: 5eed0000-0000-4000-8000-000000000001
    slug: acm-001
    valid: {from: "2026-01-01"}
    branch_kinds: [main, release, draft, feature, sandbox]
    body: {code: ACM-001, name: Acme Tools, rating: 4}
```

<a id="kw-seed-change"></a>

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `op` | text | yes | — | `create`; nothing else is a seed |
| `class` | text | yes | — | the class of the object |
| `object_id` | text | yes | — | the identifier of the object, a UUID you choose. It is the same object in every VAE the Buk is installed in, so logic, workflows and tests may name it as a constant |
| `slug` | text | yes | — | the name of the object in its canonical URI: `ubos://acme/Supplier/acm-001`. `[a-z0-9][a-z0-9_-]{0,62}`, unique within the class |
| `body` | map | yes | — | the field values; they must satisfy the class as any commit does |
| `valid` | map | no | `{from: "2026-01-01"}` | the valid time of the object |
| `branch_kinds` | list of text | no | `[main, release, draft, feature, sandbox]` | the kinds of branches the seed is installed on; on another kind it is skipped |

<a id="kw-seed-op"></a>
`op: create` is the only operation of a seed. A change with another `op`, or without a
`slug`, makes `forge pack` (and so `forge check`) fail with `PKG.ARCHIVE_INVALID`: "a
seed change of a Buk is {op: create, object_id, class, slug, body}".

<a id="kw-seed-valid"></a>
`valid` is `{from, to}`: the first day (or instant, for a class with
`valid_time: instant`) the object is valid, and optionally the first day it no longer
is. **Set `from` early enough.** A reference to an object resolves only within the
valid time of its target, and a read at a date before `from` does not find it: objects
that everything else refers to — a policy object, a calendar — are seeded with
`valid: {from: "2000-01-01"}`, as in `buks/rooms/v1.0/seed/policy.yaml`. The default is
the date of Forge's test clock.

<a id="kw-seed-branch_kind"></a>
The branch kinds: `main`, `release`, `draft`, `feature`, `agent`, `overlay`, `loader`,
`evolution`, `correction`, `sandbox`, `device`. Leave `branch_kinds` out unless a seed
is demonstration data that must not reach `main` (then name `sandbox` only).

### Order and references

The seeds of a Buk are created in one commit, so a seed may refer to another seed of
the same Buk whatever their order (`supplier: "ubos://acme/Supplier/acm-001"` in the
example). A seed that breaks a constraint, a key or a validation fails the
installation; `forge check` reports it with the code and the seed file.

Choosing identifiers: any UUID of the form `xxxxxxxx-xxxx-4xxx-8xxx-xxxxxxxxxxxx`
(hexadecimal, lower case) works. Use a recognisable prefix per Buk and number the
objects (`5eed0000-0000-4000-8000-000000000001`, `…002`), so that tests read well and
identifiers never collide with another Buk's. An identifier must be unique in the
archive across seeds, `sheets/` and `views/`.

## 2. Objects of `sheets/` and `views/`

<!-- quote: examples/a-tickets/sheets/lifecycle.yaml -->
```yaml
objects:
  - object_id: 71c0e700-0000-4000-8000-000000000001
    class: Lifecycle
    slug: ref-ticket
    body:
      name: ref.ticket
      description: The states of a support ticket
```

<a id="kw-object-item"></a>

| Key | Type | Required | Meaning |
|---|---|---|---|
| `object_id` | text | yes | a UUID you choose, as for a seed |
| `class` | text | yes | a configuration class: `Lifecycle`, `Policy`, `GovernanceSheet`, `WorkflowDefinition`, `Schedule`, `DecisionTable`, `View`, … |
| `slug` | text | yes | the name of the object; a class names its lifecycle by it (`ubos://acme/Lifecycle/ref-ticket`) |
| `body` | map | yes | the body, as the chapter of its class describes: 03 lifecycles, 04 policies, 05 sheets, workflows and schedules |
| `valid` | map | no | the valid time `{from, to}`; rarely needed |

A member other than these five is refused (`PKG.ARCHIVE_INVALID`, "unknown member of an
object item") — `branch_kinds` belongs to seeds only.

The objects take effect with the installation: the lifecycles apply to the classes
that name them, the policies join the policy set, the sheets the cascade. On a
production VAE an organisation changes these classes only through approved change
sets; an installation or upgrade of the Buk is such a change.

## 3. What a new version does with them

[Chapter 09](09-upgrades.md) explains upgrades. In short (STD-PKG-030): an item of `sheets/`, `views/` or
`seed/` that the new version changes updates its object with the fields that differ
between the two versions of the item — a field the organisation changed and the
publisher did not stays as the organisation left it. An object of `sheets/` or `views/`
the new version no longer ships is ended; seed data it no longer ships stays. Object
identifiers are how the items are matched: never change the `object_id` of a shipped
object.

## 4. Seed in tests

| Test | Sees |
|---|---|
| `kind: buk` without `clock` | the Buk installed on a sandbox branch: its seeds, and — at a real installation — the data of the target |
| `kind: buk` with `clock` | an isolated sandbox: the Buk with its seeds of the branch kind `main`, and nothing else |
| `kind: unit`, `port`, `property`, `scenario` | the model fixture: the classes and the seed committed on `main`; the objects of `sheets/` are **not** applied ([chapter 08](08-tests.md)) |

Standard: STD-PKG-003 (content items), STD-ADDR-001 (canonical URIs), STD-FND-015, -016
(identifiers and slugs).

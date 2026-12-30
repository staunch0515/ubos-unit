# 0. Overview

A **Buk** (business package) is the business part of a system on UBOS: its data model, its
rules, its approvals, its roles and its tests, written as YAML files in a Forge project. The
**kernel** runs it. This chapter says who does what, which files a Buk has, and how a Buk
goes from an empty folder to a screen people use.

The commands below are those of `forge` (`forge` without arguments prints all of them) and
of the developer kit (`QUICKSTART.md` of the kit). A complete build is
`buks/rooms/build.sh` of the repository, `examples/rooms/` in the kit.

## 1. What the kernel does and what a Buk does

The rule of thumb: **a Buk declares, the kernel enforces.** A Buk never implements what
the left column lists. Writing it again in logic is the most common mistake (see
[appendix A](appendix-a-ai-working-agreement.md)).

| The kernel does | The Buk declares or writes | Chapter |
|---|---|---|
| stores every object with its full history (who, when, what changed), on branches | the classes, their fields, keys and validations | [02](02-model.md) |
| keeps the business key of a class unique, also under writes at the same moment | `keys` of a class | [02](02-model.md), [recipe 6](13-recipes.md) |
| refuses a write that breaks a type, a constraint or a validation | `type`, `constraints`, `validations` | [02](02-model.md) |
| keeps the state of an object, admits only the declared transitions, makes fields read-only per state | a `Lifecycle` object; `states` and `transition` of a port | [03](03-lifecycles.md), [recipe 4](13-recipes.md) |
| decides who may read, write and call what, from the policy set | `Policy` objects (Cedar), the `permission` of a port | [04](04-access.md) |
| holds a change back until the required people approved it; never lets the requester approve; records the approval as evidence | a `GovernanceSheet` with `approvals`, a `WorkflowDefinition` that asks | [05](05-approvals-and-workflows.md), [recipes 1 and 3](13-recipes.md) |
| runs timers and schedules | timer steps of a workflow, schedules | [05](05-approvals-and-workflows.md) |
| runs each port call as one commit: all of its writes or none | the logic of the port | [06](06-logic.md) |
| detects that what a call read has changed, and runs the call again | `serializable: true` and `retryable: true` on the function | [06](06-logic.md), [recipe 2](13-recipes.md) |
| computes with exact decimals and dates | `type: decimal`, `type: date`, `type: instant` | [02](02-model.md), [recipe 5](13-recipes.md) |
| draws the user interface from the installed model: navigation, lists, forms, the actions of an object, the inbox of approvals | labels, descriptions and `ui` annotations | [02](02-model.md) |
| serves the same ports to programs (UBTP, REST) | nothing | [10](10-external-interfaces.md) |
| installs a Buk only when it is signed and verified, as a change set a second person approves, and runs the tests the Buk ships again | tests of `kind: buk` | [08](08-tests.md) |

What is left for the Buk is the business itself: which things exist, which states they
have, who may do what, what a port checks and writes, and the tests that prove each rule.

## 2. The files of a Buk

A Buk is a Forge project: a folder with `forge.toml` and these folders. Every file in a
folder is read; the file names are free.

| Path | Top-level key | Content | Chapter |
|---|---|---|---|
| `forge.toml` | `[project]`, `[buk]` | name, version, the authority of the VAE, the manifest: publisher, namespaces, capabilities | [01](01-forge-toml.md) |
| `model/*.yaml` | `classes` (also `lenses`) | classes with fields, keys, validations and ports | [02](02-model.md), [09](09-upgrades.md) |
| `logic/*.yaml` | `assets` | logic assets: the functions behind the ports | [06](06-logic.md) |
| `sheets/*.yaml` | `objects` | configuration objects the Buk ships: `Lifecycle`, `Policy`, `GovernanceSheet`, `WorkflowDefinition`, schedules | [03](03-lifecycles.md), [04](04-access.md), [05](05-approvals-and-workflows.md) |
| `views/*.yaml` | `objects` | view objects the Buk ships | [02](02-model.md) |
| `seed/*.yaml` | `changes` | objects the Buk ships as data | [07](07-seed.md) |
| `tests/*.yaml` | `tests` | tests; those of `kind: buk` are shipped with the Buk | [08](08-tests.md) |
| `docs/` | — | documentation of the project | — |
| `dist/` | — | written by `forge pack`, `forge sign` and `forge verify`; not a source | — |

`forge pack` maps the sources to the items of the archive: a class becomes
`classes/<class>`, a logic asset `logic/<name>`, an object of `sheets/` or `views/`
`<folder>/<slug>`, a seed change `seed/<slug>`, a test of `kind: buk`
`scenarios/<name>`.

## 3. The life of a Buk

```
forge new → edit → forge check → forge test → forge pack → forge sign → forge verify
          → install on a Server → people use the generated UI → upgrade or revert
```

### 3.1 Create: `forge new`

```
forge new acme.notes
cd acme.notes
```

`forge new <name> [--dir <dir>] [--publisher <did>]` writes five files: `forge.toml`, one
class in `model/`, one object in `seed/`, one test of `kind: buk` in `tests/` and
`docs/README.md`. The scaffold has no port, no logic and no sheet; the recipes of
[chapter 13](13-recipes.md) are complete starting points with them.

The scaffold is a sample that passes `forge check` and `forge test`, not a part of your
Buk. Before the first rule, replace it:

| File of the scaffold | Do |
|---|---|
| `model/<name>.yaml` | **replace**: it holds one sample class `<Name>Item` (`title`, `quantity`, one validation). Delete the class and write yours |
| `seed/sample.yaml` | **delete**, or replace by the seed of your Buk (the "desk" object of the recipes). It creates one `<Name>Item` |
| `tests/<name>.yaml` | **delete**, and write `tests/shipped.yaml` (`kind: buk`) and `tests/access.yaml`. The sample test reads and creates `<Name>Item` objects, so it fails as soon as the class is gone |
| `forge.toml` | **edit**: `version` (the scaffold says `0.1.0`), `publisher`, `description`, `licence` (the scaffold says `Apache-2.0`; set your own), and `capabilities` — the scaffold says `[]`, and logic needs what it uses (`["read", "search", "commit", "run"]` in most recipes; `forge verify` reports a list that is too narrow) |
| `docs/README.md` | **replace** by what the Buk is, its roles and its ports |

`logic/` and `sheets/` do not exist yet: create them. Copying the files of the nearest
recipe over the scaffold does all of this at once.

### 3.2 Edit

Write the model first, then the lifecycles and the access policies, then the logic, and a
test for every rule as you go. [Appendix A](appendix-a-ai-working-agreement.md) is the
order of work an AI follows.

### 3.3 Check: `forge check`

```
forge check [<project dir>]
```

It reads every file, checks the declarations against each other and against BPA 1.0, and
ends with a line such as `forge check: 3 classes, 1 assets, 1 seed changes, 3 tests; 0
findings, 0 errors`. Every finding names its file, a rule and a message. Run it after
every change and before `forge test`: a test file that does not parse is reported here,
and `forge test` leaves it out without failing ([P-17](12-pitfalls-and-limits.md#p-17)).

### 3.4 Test: `forge test`

```
forge test [<project dir>]
forge test [<project dir>] --backend postgres --database "host=127.0.0.1 user=u dbname=d"
```

Without options the tests run in memory and the last line is `forge test: n of n tests
passed on memory`. With `--backend postgres` the same tests run on a fresh VAE of a
PostgreSQL database (the password in `PGPASSWORD`); there the submissions of a
`concurrent` step really run at once. `--report <file>` writes a JSON report, `--junit
<file>` JUnit XML.

A test of `kind: buk` is a scenario the Buk ships: it runs on a VAE in which the packed
archive is installed, the way an installation installs it. The other kinds are for the
developer only ([chapter 08](08-tests.md)).

### 3.5 Pack: `forge pack`

```
forge pack [<project dir>] [--out <archive file>]
```

It writes the archive, by default `dist/<name>-<version>.buk`, and prints the number of
items and the root (a hash of the content). A project with check errors is not packed. The
archive is reproducible: the same sources give the same bytes and the same root.

### 3.6 Sign: `forge sign`

```
forge sign dist/acme.notes-0.1.0.buk --key <publisher key file> --publisher dist/publisher.json
```

It adds the publisher's signature over the root to the archive (`--out` writes another
file) and, with `--publisher`, writes the DID document of the publisher, which a Server
needs to trust the publisher. A key file holds an Ed25519 seed as 64 hexadecimal
characters. The kit ships two demonstration keys (`examples/rooms/keys/`): they are
published, so use them for development only.

### 3.7 Verify: `forge verify`

```
forge verify dist/acme.notes-0.1.0.buk --publishers dist/publisher.json \
    --key <verifier key file> --did did:web:verifier.acme.example --verifier dist/verifier.json
```

It installs the archive in a clean in-memory VAE and runs ten checks: `archive`,
`signature`, `abi`, `capabilities`, `documentation`, `namespaces`, `dependencies`,
`lenses`, `logic` and `scenarios` — the last one runs every shipped test again. It writes
the signed verification record, by default beside the archive with the ending
`.verification.json`, and with `--verifier` the DID document of the verifier. `--key` and
`--did` go together. `--previous <archive>` verifies the archive as an upgrade of an
earlier version ([chapter 09](09-upgrades.md)); `--deps <archive>,…` names the archives of
the Buks it depends on; `--at <instant>` fixes the time of the record.

### 3.8 Install on a Server

A Server installs a Buk only as a signed archive with a verification record of a verifier
it trusts. The installation is a **change set**: one administrator stages it, another one
approves it (maker–checker: the approver is not the maker), and it is merged. When the
installation is staged, the kernel tries it on a trial branch of the target and runs the
shipped scenarios there again; when one fails, the answer is `PKG.VALIDATION_FAILED` with
the findings, and nothing is staged.

`forge` has no command for this ([chapter 12](12-pitfalls-and-limits.md), L-3). On a
development Server the kit's helper does the HTTP calls:

```
ubos-server --memory --preset dev --admin admin:dev-password --web "$KIT/web"    # terminal 2
ubos-dev-install dist/acme.notes-0.1.0.buk
```

`ubos-dev-install` signs in as `admin`, creates a second administrator `checker`, trusts
the publisher and the verifier (`POST /api/v1/admin/buks/trust`), stages the archive with
its record (`POST /api/v1/admin/buks/install`), then submits, approves and merges the
change set over UBTP. It is a short shell script; on a production Server an operator does
the same steps with real people ([chapter 10](10-external-interfaces.md)).

The development Server keeps everything in memory, accepts a fixed password and forgets
everything when it stops. Never expose it.

### 3.9 People use the generated user interface

The Server serves the web client at `/app`. Nothing of it is written for a Buk: the
navigation lists the classes a person may read, a list shows the objects the person may
read, the screen of an object offers its ports as actions, a form is drawn from the
parameters of a port, and the inbox shows the approvals waiting for the person.
[Chapter 14](14-generated-ui.md) describes every screen, its address and what a
declaration of the Buk changes in it.

What a person sees depends on the roles of that person. Once a Buk that ships `Policy`
objects is installed, the Server grants what the policies grant and nothing else — the
administrator `admin`, who holds no role of the Buk, then sees no class at all
([chapter 12](12-pitfalls-and-limits.md), P-20). Create a person with a role of the Buk
and sign in as that person:

```
TOKEN=$(curl -s -X POST http://127.0.0.1:8080/api/v1/identity/sign-in \
    -H 'content-type: application/json' \
    -d '{"username":"admin","password":"dev-password"}' | sed 's/.*"token":"\([^"]*\)".*/\1/')
DID=$(curl -s -X POST http://127.0.0.1:8080/api/v1/identity/principals \
    -H "Authorization: Bearer $TOKEN" -H 'content-type: application/json' \
    -d '{"kind":"human","name":"Rooms Admin","role":"rooms.admin"}' | sed 's/.*"did":"\([^"]*\)".*/\1/')
curl -s -X POST "http://127.0.0.1:8080/api/v1/identity/principals/$DID/password" \
    -H "Authorization: Bearer $TOKEN" -H 'content-type: application/json' \
    -d '{"username":"rooms-admin","password":"dev-password"}'
```

### 3.10 Upgrade and revert

A changed Buk is a new version: raise `version` in `forge.toml`, then pack, sign, verify
(with `--previous` to have the upgrade checked) and install as before. The Server stages
an archive of an installed Buk as an upgrade. A change that old data or old callers
cannot follow — a removed field, a changed port parameter — is a breaking change and
needs a new `schema_version` with a lens ([chapter 09](09-upgrades.md)).

A merged installation is taken back by reverting its change set (`mutate {revert:
{change_set}}` over UBTP). The same archive can be installed again after a revert. Once
objects the installation shipped have been changed, the revert is refused with
`VER.MERGE_CONFLICT` ([chapter 12](12-pitfalls-and-limits.md), L-9).

## 4. Other commands

| Command | Use |
|---|---|
| `forge init <dir> [--name <name>]` | the skeleton of a project with one example per folder; a Buk starts with `forge new` |
| `forge types [<project dir>] [--out <dir>] [--sdk <module>]` | typed client code for the classes and ports of the project |
| `forge dev [<project dir>] [--database <connection string>] [--listen <host:port>] [--server <ubos-server>] [--test] [--types] [--once]` | a local development node with the project installed on the branch `feature/dev`, watching the sources |
| `forge simulate --database <connection string> --source <branch> …` | re-runs the port calls of a branch of a VAE in a PostgreSQL database with the rules of another branch, and reports what would have differed |
| `forge conform --vectors <dir> …` | runs the conformance vectors of the BPA standard against the kernel; not needed to build a Buk |

Every command takes `--json` and answers with exit status 0 on success, 1 on findings or
failures and 2 on a usage error.

## 5. Where to go next

| If you want to … | Read |
|---|---|
| build a first Buk by hand | `QUICKSTART.md` of the kit, then [chapter 13](13-recipes.md) |
| have an AI build a Buk | [appendix A](appendix-a-ai-working-agreement.md) and `templates/CLAUDE.md` |
| look up a keyword | [appendix B](appendix-b-keyword-index.md), the keyword index: every keyword with a link to the section that explains it |
| understand an error code | [chapter 11](11-errors.md) |
| know what does not work the way one would expect | [chapter 12](12-pitfalls-and-limits.md) |
| know what people will see in the browser | [chapter 14](14-generated-ui.md) |
| restrict who sees which rows | [chapter 04](04-access.md) §6 and recipe 8 of [chapter 13](13-recipes.md) |

# Buk developer reference

How to write a **Buk** — a business package that runs on UBOS: the files of a Forge
project, every keyword Forge and the kernel accept in them, what each one does, and a
runnable example for each chapter (DEC-147).

This is a guide, not a specification. It states what the code does today under
**BPA 1.0** and cites the clause of the standard (`standard/spec/`) or the interface where
one applies. It carries no requirement identifiers. Where BPA 1.0.1 or 1.1 will change a
behaviour, a paragraph marked **Changes with BPA 1.0.1** (or **1.1**) says so.

## Who reads it

- **People** who build a business system on UBOS, with or without an AI assistant. Read
  chapter 00, then follow one example from `forge.toml` to its tests.
- **AI assistants** that write a Buk from a requirement. Read appendix A first: it is the
  working agreement (what to read, in which order, what never to guess). Then use the
  chapters as a lookup: every keyword is in appendix B with a link to the section that
  explains it. A keyword that is not in appendix B is not accepted — do not invent one.

## How to read it

1. Every chapter describes one kind of source file. A section lists its keywords in a
   table — meaning, type, whether it is required, the default — then shows an example and
   names the clause of the standard.
2. The examples are real projects under [`examples/`](examples/). A block that follows a
   line `quote: examples/…` in the source of a chapter is copied from that example, and
   the checker fails when the two differ. Run an example yourself:

   ```
   forge check docs/buk-reference/examples/a-catalog
   forge test  docs/buk-reference/examples/a-catalog
   ```
3. Words used throughout: a **class** declares the fields and ports of its **objects**; a
   **port** is an operation of an object (a query or a command); a **principal** is who
   acts, named by a DID; a **VAE** is one organisation's data space; a **branch** is a
   line of its history (`main` is the one in force).

## Contents

| Chapter | Content |
|---|---|
| [00 Overview](00-overview.md) | what a Buk is, the parts of a project, the way from a requirement to an installed Buk |
| [01 `forge.toml`](01-forge-toml.md) | the project file, the manifest of the Buk, the source folders and the shape of their files |
| [02 The model](02-model.md) | classes, fields, value types, constraints, keys, validations and the expression language, relations, ports, `ui` annotations |
| [03 Lifecycles](03-lifecycles.md) | states, transitions, guards, effects, field rules; how a port changes the state |
| [04 Access](04-access.md) | Cedar policies as UBOS uses them: roles, actions, resources, context; what is visible when policies exist |
| [05 Approvals and workflows](05-approvals-and-workflows.md) | governance sheets and the approval rule, workflow definitions, timers, schedules |
| [06 Logic](06-logic.md) | the logic language and every capability (`commit.*`, `read.*`, `search.*`, `run.*`, …) |
| [07 Seed](07-seed.md) | the objects a Buk installs: seed changes and the objects of `sheets/` |
| [08 Tests](08-tests.md) | the test formats, the scenarios a Buk ships, how Forge and an installation run them |
| [09 Upgrades](09-upgrades.md) | versions, schema changes and lenses |
| [10 External interfaces](10-external-interfaces.md) | how a client or another system reaches an installed Buk |
| [11 Errors](11-errors.md) | the error codes and what causes them |
| [12 Pitfalls and limits](12-pitfalls-and-limits.md) | what goes wrong most often, and what BPA 1.0 cannot do |
| [13 Recipes](13-recipes.md) | complete answers to common tasks |
| [14 The generated user interface](14-generated-ui.md) | what people see in the web client: addresses, navigation, lists, object pages, port forms and results, the inbox, how refusals are shown; walking a Buk in a browser |
| [Appendix A](appendix-a-ai-working-agreement.md) | a working agreement for AI: a `CLAUDE.md` template for a Buk project |
| [Appendix B](appendix-b-keyword-index.md) | the keyword index, generated from the source code |
| [中文导读](zh/README.zh.md) | an introduction in Chinese |

## Examples

| Example | Shows | Chapters |
|---|---|---|
| [`examples/a-catalog`](examples/a-catalog/) | a model with every common field type, constraints, keys, validations, a relation, a query and a command port, seed data, a shipped test | 01, 02, 07, 08 |
| [`examples/a-tickets`](examples/a-tickets/) | a lifecycle: transitions, a transition guard, effects, field rules, ports bound to states | 03 |
| [`examples/a-visits`](examples/a-visits/) | access policies, an approval rule, a workflow with a timer, a schedule, tests that defer and approve and move the clock; `tests/access.yaml` is the form of a test of access rules | 04, 05, 08 |
| [`examples/b-logic`](examples/b-logic/) | every statement, the expressions, the instructions on objects (its port `probe` exists only to show raw results for the documentation) | 06, 10, 11 |
| [`examples/b-ledger`](examples/b-ledger/) | the instructions on ledger entries, a decision table, a workflow started by logic, `serializable` and `retryable` | 06 |
| [`examples/b-upgrade-v1`](examples/b-upgrade-v1/), [`-v2`](examples/b-upgrade-v2/), [`-v3`](examples/b-upgrade-v3/) | one Buk in the versions 1.0.0, 1.1.0 and 2.0.0: a two-way lens, then a one-way lens | 09 |
| [`examples/c-request`](examples/c-request/) … [`c-header-and-lines`](examples/c-header-and-lines/) | the recipes 1 to 7, each a complete Buk | 13 |
| [`examples/c-own-rows`](examples/c-own-rows/) | recipes 8 and 9: employees see their own records, managers their department's, a role all — on reads, on the ports of the object and in list ports, with the negative tests; a directory of departments and managers | 04, 13 |

Four files at the top of `examples/` are not Buks and are not checked as examples:
`b-build.sh` (builds, signs and verifies the archives of the `b-` examples),
`b-upgrade.py` (installs, upgrades and reverts on a development Server), `b-client.py`
(a client with the Python standard library; works with the developer kit) and
`b-client.ts` (a client with the TypeScript SDK; needs this repository, because the kit
does not ship the SDK — chapter 10.6).

## How the reference is kept true

| Tool | What it does |
|---|---|
| `tools/inventory.py` | reads the source of Forge and the kernel and writes `tools/keywords.json` and appendix B: every keyword a Buk source may use, by place. What it cannot extract mechanically is in `tools/supplement.json`, with the reason |
| `tools/check_reference.py` | fails when a keyword of `keywords.json` is not explained in the section of its chapter (the section starts at the anchor `kw-<group>` that appendix B links to), when a quoted block differs from its example, when a link names no file, or — given a Forge binary — when an example (a folder of `examples/` with a `forge.toml`) does not pass `forge check` and `forge test` |

Both run in `docs/tools/regen_all.sh` and in CI. `keywords.json` and appendix B are
generated: change the tools, never the files.

The developer kit (0.2.0 and later) ships this folder as `reference/` — the chapters,
`zh/`, `templates/` (with the working agreement also as `AGENTS.md`), `examples/` and
`img/` (the pictures of chapter 14; kits made before chapter 14 existed have neither);
the tools stay in the repository. Read in the kit, paths that begin with `crates/`,
`standard/`, `verify/`, `buks/`, `packages/` or `docs/` name files of the UBOS
repository, which the kit does not hold: they say where a statement comes from, and
nothing in the reference requires opening them. `buks/rooms/v1.0` is
`examples/rooms/v1.0` of the kit, and `docs/buk-reference/` is `reference/`.

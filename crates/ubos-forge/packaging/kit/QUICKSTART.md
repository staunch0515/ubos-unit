# UBOS developer kit 0.3.0 (preview) — quickstart

From nothing to your own business package (a *Buk*) running on a local UBOS Server with a
generated user interface, in about five minutes.

> **Preview — evaluation use only, not for redistribution.** All rights reserved; licence
> terms will follow (`LICENSE.txt`). The kit holds binaries, one example Buk and the Buk
> developer reference; the source of UBOS is not part of it. It is based on BPA 1.0, and interfaces — the commands of
> `forge`, the options of the Server, the routes — may change. The development Server
> below keeps everything in memory and accepts a fixed password: never expose it.

## What is in the kit

| Path | Content |
|---|---|
| `bin/forge` | Forge: scaffold, check, test, pack, sign and verify a Buk |
| `bin/ubos-server` | the UBOS Server (static binary on Linux); used here as a development node |
| `bin/ubos-dev-install` | a helper: installs a signed and verified Buk on a development Server (needs `curl`) |
| `web/` | the web client the Server serves at `/app`: it draws every screen from the installed Buks |
| `examples/rooms/` | a complete Buk (meeting-room booking 1.0): model, logic, lifecycles, approval, roles, tests; and two demonstration keys |
| `reference/` | the Buk developer reference: every file kind, keyword and capability Forge accepts, with runnable example Buks (`reference/examples/`), recipes, pitfalls, and a working agreement for AI (`reference/templates/CLAUDE.md`, the same text as `AGENTS.md`). Start at `reference/README.md`; 中文导读: `reference/zh/README.zh.md` |
| `LICENSE.txt` | evaluation use only, not for redistribution; all rights reserved; licence terms will follow |
| `VERSION`, `SHA256SUMS` | the build the kit comes from; the checksum of every file |

The Windows kit holds `forge.exe`, the example and the reference only: steps 1 to 4 work there (in Git
Bash or PowerShell); for steps 5 to 7 use the Linux kit (WSL works) or the macOS kit.

## 0. Unpack

(The Windows kit is a `.zip`: unpack it with Explorer or `tar -xf`, then set `KIT` and
`PATH` the same way in Git Bash.)

```
tar -xzf ubos-devkit-0.3.0-*.tar.gz
cd ubos-devkit-0.3.0-*/
export KIT="$PWD"
export PATH="$KIT/bin:$PATH"
```

## 1. Create a Buk

```
mkdir -p "$HOME/ubos-quickstart"
cd "$HOME/ubos-quickstart"
forge new acme.notes
cd acme.notes
```

`forge new` writes five files:

| File | Content |
|---|---|
| `forge.toml` | the project and the manifest of the Buk: name, version, publisher, namespaces |
| `model/notes.yaml` | one class, `NotesItem`, with the fields `title` and `quantity` and a validation |
| `seed/sample.yaml` | one object the Buk ships |
| `tests/notes.yaml` | a scenario of the Buk (`kind: buk`): `forge test` runs it, `forge pack` ships it |
| `docs/README.md` | the commands of the project |

## 2. Edit the model

Open `model/notes.yaml` and add a third field below `quantity` (same indentation):

```
      - {name: note, label: Note, description: A free remark, type: text}
```

and give the shipped object a value for it: in `seed/sample.yaml` change the line `body:` to

```
    body: {title: Sample, quantity: 1, note: Hello from my first Buk}
```

## 3. Check and test

```
forge check
forge test
```

`forge check` ends with `0 findings, 0 errors`; `forge test` runs the scenario in an
in-memory UBOS and ends with `1 of 1 tests passed on memory`. Try breaking something — a
`quantity: 0` in the seed is refused by the validation of the class — and run them again.

## 4. Pack, sign and verify

A Server installs a Buk only as a signed archive with a verification record. The kit
ships two demonstration keys for this (`examples/rooms/keys/` — published, **not secrets**):

```
forge pack
forge sign dist/acme.notes-0.1.0.buk --key "$KIT/examples/rooms/keys/demo-publisher.key" \
    --publisher dist/publisher.json
forge verify dist/acme.notes-0.1.0.buk --publishers dist/publisher.json \
    --key "$KIT/examples/rooms/keys/demo-verifier.key" --did did:web:verifier.acme.example \
    --verifier dist/verifier.json
```

`forge verify` installs the archive in a clean in-memory UBOS, runs its ten checks
(signature, ABI, capabilities, namespaces, lenses, logic, the shipped scenarios …) and
writes the signed record `dist/acme.notes-0.1.0.verification.json`. `dist/` now holds the
archive, the record and the DID documents of the publisher and the verifier.

A key file holds an Ed25519 seed as 64 hexadecimal characters. For anything real, make
your own and keep it out of the project:
`head -c 32 /dev/urandom | od -An -v -tx1 | tr -d ' \n' > my-publisher.key`.

## 5. Start a development Server

In a second terminal (with `KIT` set as in step 0), or in the background with a trailing `&`:

```
"$KIT/bin/ubos-server" --memory --preset dev --admin admin:dev-password --web "$KIT/web"
```

It listens on `http://127.0.0.1:8080` (`--listen 127.0.0.1:9000` for another port), keeps
all data in memory, creates the administrator `admin` with the password `dev-password`
and serves the web client at `/app`. `curl http://127.0.0.1:8080/readyz` answers
`"status":"ready"` with `"preset":"dev"`.

A program signs in the same way the web client does and gets a bearer token:

```
curl -s -X POST http://127.0.0.1:8080/api/v1/identity/sign-in \
    -H 'content-type: application/json' \
    -d '{"username":"admin","password":"dev-password"}'
```

The answer holds `"token":"…"`; send it as `Authorization: Bearer <token>`.

## 6. Install the Buk

```
ubos-dev-install dist/acme.notes-0.1.0.buk
```

The helper does over HTTP what an operator does: it signs in as `admin`, creates a second
administrator `checker` (a change is approved by somebody other than its author), trusts
the publisher and the verifier, stages the installation as a change set, then submits,
approves and merges it. It is a short shell script — read it for the routes. It prints
`acme.notes 0.1.0 is installed`.

Read the shipped object back over the REST facade (`<token>` from step 5):

```
curl -s http://127.0.0.1:8080/api/v1/acme/NotesItem/sample -H "Authorization: Bearer <token>"
```

## 7. See the generated user interface

Open <http://127.0.0.1:8080/app/> and sign in as `admin` with `dev-password`. The
navigation lists the classes of the Server; choose **NotesItem**. The list shows the
shipped object with your `Note` column; **New** opens a form generated from the model —
try a quantity of 0 to see the validation of the class refuse it. Nothing of this user
interface was written for the Buk: the web client draws it from the installed model.

## Working with AI

A Buk is small, declarative and fully checked by `forge`, which suits an AI coding
assistant — provided it reads the reference instead of guessing. To let an AI build a
Buk from a requirement written in plain words:

```
cd "$HOME/ubos-quickstart"
forge new acme.expense
cd acme.expense
cp "$KIT/reference/templates/CLAUDE.md" .        # for tools that read AGENTS.md: templates/AGENTS.md
mkdir -p docs
$EDITOR docs/requirement.md                      # the requirement, one rule per line
```

Fill in the three values at the top of the copied file (the name of the Buk, the path of
the kit, the requirement file). `forge new` wrote a sample class (`model/`), a sample
object (`seed/sample.yaml`) and a sample test (`tests/`): the assistant replaces them
and sets `version`, `licence` and `capabilities` in `forge.toml`
(`reference/00-overview.md`, section 3.1, lists what to delete and what to replace). Then start the AI tool in this folder and tell it:

> Read `$KIT/reference/README.md` and follow `CLAUDE.md`: build this Buk from
> `docs/requirement.md`.

The agreement makes the assistant read the reference first, restate the requirement and
ask about its gaps, propose a design and wait, run `forge check` and `forge test` after
every change, and prove every rule with a shipped test. `reference/README.md` is the
entry: chapters 00 to 14, appendix A (the agreement explained) and appendix B (every
keyword, with a link to its section). The assistant needs to read `reference/` and to run
`forge`; it needs no network.

中文说明（怎样描述需求、AI 会怎样工作、最后得到什么）：`reference/zh/README.zh.md`。

## Next

- `reference/13-recipes.md` has nine recipes in eight complete Buks for common tasks (a
  request with an approval, a booking with a conflict check, two-level approval, who
  sees which rows, departments and managers, …) under `reference/examples/`;
  `reference/12-pitfalls-and-limits.md` says what does not work the way one would
  expect; `reference/14-generated-ui.md` describes the generated user interface and how
  to walk a Buk in a browser before it is handed over.

- `examples/rooms/` is a complete Buk: ports with logic, lifecycles, an approval workflow,
  roles and tests. Its `README.md` has the commands. It ships access policies: once it is
  installed, the Server no longer grants everything to `admin`, who then sees no class in
  the web client — use a fresh Server for it and sign in with a role of the Buk.
- `forge` without arguments prints every command; every command takes `--json`.
- A changed Buk is installed again as a new version: raise `version` in `forge.toml`,
  then pack, sign, verify and install as above (the Server calls it an upgrade). The
  memory Server forgets everything when it stops.
- Stop the Server with Ctrl-C (or `kill` its process).

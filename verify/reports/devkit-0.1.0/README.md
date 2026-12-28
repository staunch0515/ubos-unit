# Forge developer kit 0.1.0 (preview) — quickstart smoke test

The kit `ubos-devkit-0.1.0-x86_64-unknown-linux-musl.tar.gz` was built with
`crates/ubos-forge/packaging/make_devkit.sh` from commit
`2b1c7bb1fe04d7d7c7a601661cdbc62e61376e3a` (no uncommitted changes) and taken through its
own `QUICKSTART.md` by `crates/ubos-forge/packaging/devkit_smoke.sh`: unpacked into a fresh
temporary directory and followed step by step in a clean environment (`env -i`; a `HOME`
of its own; on the `PATH` only `bin/` of the kit and `/usr/local/bin:/usr/bin:/bin` — no
repository, no cargo).

The kit is a preview for private hand-out: evaluation use only, not for redistribution.
It holds binaries and the example Buk `rooms` — no source of the kernel, the Server or
Forge — and a placeholder `LICENSE.txt` (all rights reserved; licence terms will follow).

```
crates/ubos-forge/packaging/make_devkit.sh                       # after: cd clients/web && npm ci && npm run build
PLAYWRIGHT=<path of the playwright module> crates/ubos-forge/packaging/devkit_smoke.sh \
    target/devkit/ubos-devkit-0.1.0-x86_64-unknown-linux-musl.tar.gz \
    --out verify/reports/devkit-0.1.0 --screenshot
```

**Result: 27 steps, 0 failed, 23 seconds** (the machine's time for the commands; reading
and typing are the person's). Date of the run: 2026-12-28.

| File | Content |
|---|---|
| `result.txt` | the summary: one line per step |
| `transcript.txt` | every command of the quickstart as it was run, with its output and exit status (the bearer token of the development Server is left out) |
| `generated-ui-list.png` | the web client after sign-in: the list of `NotesItem`, the class of the new Buk, with the shipped object and the added `Note` column (headless Chromium, 1280 × 800, deviceScaleFactor 2) |
| `generated-ui-form.png` | the form **New**, generated from the model: Title (required), Quantity, Note |

## The kits

| Archive | Size (bytes) | SHA-256 | Tested here |
|---|---|---|---|
| `ubos-devkit-0.1.0-x86_64-unknown-linux-musl.tar.gz` | 29 739 008 | `e2ad27748f984712202485ce5100ca75e4b5f73a64468e09085e64603d6be3f3` | yes: this report |
| `ubos-devkit-0.1.0-aarch64-unknown-linux-musl.tar.gz` | 26 712 381 | `76ac7ac86c69142b4c43c3227aa7df3bf0fe7c995bbefc58f52e5637364f3732` | built only (cross-compiled; no ARM64 machine or emulator here): **not run** |

Both are under `target/devkit/` (not committed). Packing each a second time from the
same binaries gave the same archive, byte for byte. The x86-64 binaries were built with
`musl-gcc`; for ARM64 the C parts of the dependencies were compiled with `zig cc -target
aarch64-linux-musl` and the binaries linked with `rust-lld` — the workflow builds that
kit natively on an ARM64 runner instead.

Content of a kit: `bin/forge`, `bin/ubos-server`, `bin/ubos-dev-install`, `web/` (the
built web client), `examples/rooms/` (`v1.0/` sources and tests, `keys/` with the two
demonstration keys and their note, `README.md`), `QUICKSTART.md`, `QUICKSTART.zh.md`,
`LICENSE.txt`, `VERSION`, `SHA256SUMS`.

## Steps

| # | Step of QUICKSTART.md | Result |
|---|---|---|
| 0 | unpack; `SHA256SUMS` of the kit hold; documents, placeholder licence and example present; no `*.rs`, `Cargo.toml` or other licence file, no open-licence wording in the documents; `forge` and `ubos-server` are static binaries | ok |
| 1 | `forge new acme.notes` writes the five files the quickstart names | ok |
| 2 | the field `note` added to `model/notes.yaml` and to the object of `seed/sample.yaml` (the two edits of the quickstart, applied by the script) | ok |
| 3 | `forge check`: 0 findings, 0 errors; `forge test`: 1 of 1 tests passed on memory; a `quantity: 0` in the seed is refused by both | ok |
| 4 | `forge pack`; `forge sign` with the demonstration publisher key; `forge verify` with the demonstration verifier key: verified, ten checks; `dist/` holds the archive, the record and the two DID documents; the command for a key of one's own writes 64 hexadecimal characters | ok |
| 5 | `ubos-server --memory --preset dev --admin admin:dev-password --web "$KIT/web"` listens on `127.0.0.1:8080`; `/readyz`: ready, preset dev; the sign-in call answers a bearer token | ok |
| 6 | `ubos-dev-install dist/acme.notes-0.1.0.buk`: "acme.notes 0.1.0 is installed"; the shipped object read over the REST facade with the new field | ok |
| 7 | the web client at `/app/`; in the browser: sign-in as `admin`, `NotesItem` in the navigation, the list with the shipped object and the `Note` column, the form **New** with Title, Quantity and Note | ok |
| — | `examples/rooms`: `forge check`, `forge test` (11 of 11), pack, sign, verify, installed on the same Server; a person with the role `rooms.admin`, created with the commands of the example's README, signs in and is shown the classes of the Buk | ok |
| — | the Server stops | ok |

## Found on the way

1. **The static `forge` failed tests with policies.** In the musl build 6 of the 11 tests
   of `rooms` failed with `MODEL.INVALID_VALUE … recursion limit reached`; the debug
   (glibc) build passed all. The policy engine (Cedar) refuses to evaluate when it sees
   less than its required stack left, and on musl the main thread reports only the part
   of its stack that is mapped so far. `forge` now runs its commands on a thread with a
   64 MiB stack (`crates/ubos-forge/src/main.rs`). The Server answers requests on worker
   threads and was not seen to fail; whether any path of the static `ubos-server`
   evaluates policies on its main thread was not looked into.
2. **Installing a Buk needs about twelve HTTP calls** (sign-in, a second administrator,
   trust of publisher and verifier, staging, two UBTP sessions, submit, approve, merge).
   Forge has no command for it, so the kit carries a shell helper, `bin/ubos-dev-install`
   (POSIX shell and `curl`), for a `dev`-preset Server only.
3. **A Buk with policies changes what `admin` sees.** After `rooms` is installed on the
   open development Server, the navigation of `admin` is empty — also for `acme.notes`.
   That is how grants work ("unrestricted where no policy exists"), but it surprises in a
   quickstart; the documents of the kit say so and name the role to sign in with.
4. `forge new` scaffolds one class without a port; the quickstart therefore edits a
   field, and points to `examples/rooms` for ports and logic. The scaffold writes
   `licence = "Apache-2.0"` into the manifest of the developer's own Buk.
5. For a Windows build, `forge` no longer reads `/dev/urandom` (it uses `getrandom`) and
   handles SIGTERM in `forge dev` on Unix only.

## Not tested

- `.github/workflows/devkit.yml` has not run: checked with `actionlint` 1.7.12 and
  `yamllint` (no findings; the shell of its steps was not linted, `shellcheck` is not
  installed here). The macOS kit (`aarch64-apple-darwin`, with the Server) and the Windows
  kit (`x86_64-pc-windows-msvc`, `forge.exe` only, a `.zip`) have never been built: that
  `forge` and the Server compile and pass the smoke test there is expected, not shown.
- The ARM64 Linux kit was built and not run.
- The steps a person does in the browser beyond the two screens (saving a new object, the
  validation message) and the screens of the `rooms` example.

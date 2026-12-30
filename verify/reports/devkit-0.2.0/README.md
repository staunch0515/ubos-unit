# Forge developer kit 0.2.0 (preview) — quickstart smoke test

Kit 0.2.0 is kit 0.1.0 plus the **Buk developer reference** (`docs/buk-reference/`,
DEC-147) as `reference/`, with the working agreement for AI. The report of 0.1.0
(`verify/reports/devkit-0.1.0/README.md`) is kept as history; its findings kit-1 … kit-5
still describe the kit.

The kit `ubos-devkit-0.2.0-x86_64-unknown-linux-musl.tar.gz` was built with
`crates/ubos-forge/packaging/make_devkit.sh --web` from commit
`6856b6f5961d803b87414111e41575a720b6f1e3` (no uncommitted changes) and taken through its
own `QUICKSTART.md` by `crates/ubos-forge/packaging/devkit_smoke.sh`: unpacked into a
fresh temporary directory and followed step by step in a clean environment (`env -i`; a
`HOME` of its own; on the `PATH` only `bin/` of the kit and
`/usr/local/bin:/usr/bin:/bin` — no repository, no cargo).

```
crates/ubos-forge/packaging/make_devkit.sh --web
PLAYWRIGHT=<path of the playwright module> crates/ubos-forge/packaging/devkit_smoke.sh \
    target/devkit/ubos-devkit-0.2.0-x86_64-unknown-linux-musl.tar.gz \
    --out verify/reports/devkit-0.2.0 --screenshot
```

**Result: 28 steps, 0 failed, 25 seconds.** Date of the run: 2026-12-30.

| File | Content |
|---|---|
| `result.txt` | the summary: one line per step |
| `transcript.txt` | every command as it was run, with its output and exit status (the bearer token of the development Server is left out) |
| `generated-ui-list.png` | the web client after sign-in: the list of `NotesItem` with the shipped object and the added `Note` column (headless Chromium, 1280 × 800, deviceScaleFactor 2) |
| `generated-ui-form.png` | the form **New**, generated from the model |

## The kit

| Archive | Size (bytes) | SHA-256 | Tested here |
|---|---|---|---|
| `ubos-devkit-0.2.0-x86_64-unknown-linux-musl.tar.gz` | 29 959 373 | `de1b30baf3ec4b1ba692eb621a4007a0b0dd381f2689a70ca1aa5625230faa98` | yes: this report |

It is under `target/devkit/` (not committed). 156 files; `reference/` is 1.4 MiB
unpacked and adds about 0.2 MiB to the archive of 0.1.0.

Content: as 0.1.0 (`bin/forge`, `bin/ubos-server`, `bin/ubos-dev-install`, `web/`,
`examples/rooms/`, `QUICKSTART.md`, `QUICKSTART.zh.md`, `LICENSE.txt`, `VERSION`,
`SHA256SUMS`), and new:

| Path | Content |
|---|---|
| `reference/README.md`, `00-overview.md` … `13-recipes.md`, `appendix-a-…`, `appendix-b-keyword-index.md` | the reference: 14 chapters and two appendices |
| `reference/zh/README.zh.md` | the introduction in Chinese |
| `reference/templates/CLAUDE.md`, `AGENTS.md` | the working agreement for AI, the same text under both names |
| `reference/examples/` | the 15 example Buks (`a-…`, `b-…`, `c-…`) and four scripts (`b-build.sh`, `b-upgrade.py`, `b-client.py`, `b-client.ts`) |

Not shipped: `docs/buk-reference/tools/` (the inventory and the checker read the source
of Forge and the kernel, which the kit does not hold).

## What changed in the smoke test

| Step | Change |
|---|---|
| 0 | also checks `reference/README.md`, `reference/templates/CLAUDE.md` and `AGENTS.md` (present, and the same text), `reference/zh/README.zh.md`, `reference/appendix-b-keyword-index.md`, `reference/examples/c-request/forge.toml`; that `reference/tools` is absent; and the licence-wording check covers `reference/` |
| new: "the reference" | `forge check && forge test` in `reference/examples/c-request` (recipe 1: access policies, an approval, a workflow) with the static `forge` of the kit: `0 findings, 0 errors`, `3 of 3 tests passed on memory` — one of the three is the access test of `kind: scenario` on the installed fixture |

All other steps are those of 0.1.0 and passed: `forge new`, the edit, check and test,
pack, sign, verify (ten checks), the development Server, `ubos-dev-install`, the REST
read, the web client with the two screenshots, `examples/rooms` checked, tested (11 of
11), installed, and a person with the role `rooms.admin` shown the classes of the Buk.

## Not tested, and open

- **Only the Linux x86-64 kit was built and run.** DEC-147 item 4 asks for Linux, macOS
  and Windows: the ARM64 Linux, the macOS and the Windows kit of 0.2.0 were not built
  here. `.github/workflows/devkit.yml` builds them; it was not changed and has not run
  for 0.2.0. Its `paths` filter names the packaging folder only, so a change of
  `docs/buk-reference/` alone does not start it.
- **Reproducibility** was checked in part: packing a second time from the same binaries
  gave an archive that differs in one line of `VERSION` only (`uncommitted_changes`,
  because this report folder existed by then); every other file was identical.
- **The quickstart section "Working with AI" was not exercised** — no AI session was run
  against the kit. That is the validation of DEC-147 item 5.
- **The scripts of `reference/examples/` were not run from the kit.** `b-build.sh`,
  `b-upgrade.py` and `b-client.py` need only the kit, `python3` and `curl`;
  `b-client.ts` cannot run from the kit, because the kit does not ship the TypeScript SDK
  and `@ubos/sdk` is not published (said in its header and in chapter 10.6).
- The reference names files of the repository (`crates/…`, `standard/spec/…`,
  `verify/…`) as the origin of its statements; the kit does not hold them. Its README
  says so.
- As for 0.1.0: the steps a person does in the browser beyond the two screens.

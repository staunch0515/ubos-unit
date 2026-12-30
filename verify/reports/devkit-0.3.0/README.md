# Forge developer kit 0.3.0 (preview) — quickstart smoke test

Kit 0.3.0 is kit 0.2.0 with the Forge of DEC-148 (item 4): `forge check` finds defects
that until 0.2.0 showed only at run time, and names their place (FR-DEV-014, FR-DEV-015);
`forge test` on the installed fixture enforces the access policies and honours the
principal of a test step (FR-DEV-054, FR-DEV-055). The effect on twenty seeded AI
mistakes is in `verify/reports/forge-catch-rate/`. The reports of 0.1.0 and 0.2.0 are
kept as history.

The kit `ubos-devkit-0.3.0-x86_64-unknown-linux-musl.tar.gz` was built with
`crates/ubos-forge/packaging/make_devkit.sh --web` from commit
`2b98f82b923260ed6e52beb0ca5e6155a3c35283` (no uncommitted changes) and taken through its
own `QUICKSTART.md` by `crates/ubos-forge/packaging/devkit_smoke.sh` in a clean
environment, as for 0.2.0.

```
crates/ubos-forge/packaging/make_devkit.sh --web
PLAYWRIGHT=<path of the playwright module> crates/ubos-forge/packaging/devkit_smoke.sh \
    target/devkit/ubos-devkit-0.3.0-x86_64-unknown-linux-musl.tar.gz \
    --out verify/reports/devkit-0.3.0 --screenshot
```

**Result: 28 steps, 0 failed, 25 seconds.** Date of the run: 2026-12-30.

| File | Content |
|---|---|
| `result.txt` | the summary: one line per step |
| `transcript.txt` | every command as it was run, with its output and exit status (the bearer token of the development Server is left out) |
| `generated-ui-list.png` | the web client after sign-in: the list of `NotesItem` |
| `generated-ui-form.png` | the form **New**, generated from the model |

## The kit

| Archive | Size (bytes) | SHA-256 | Tested here |
|---|---|---|---|
| `ubos-devkit-0.3.0-x86_64-unknown-linux-musl.tar.gz` | 30 548 706 | `cda599f37714511a0dd9423fbb609dec553e169b747e3caa5fad5d4c82167db2` | yes: this report |

It is under `target/devkit/` (not committed). 169 files. Content as 0.2.0; `reference/`
now holds 16 example Buks (`c-own-rows` added) and chapter 14 (the generated web client).

## The new checks in the shipped binary

The static `bin/forge` of the kit, run on projects of the corpus
`crates/ubos-forge/tests/check_corpus/`:

| Project | `forge check` |
|---|---|
| `class-member-unknown` | `error [class_member_unknown] class CorpusTicket: unknown member "validation"; the kernel ignores it; did you mean "validations"?` |
| `key-unknown-field` | `error [key_field_unknown] class CorpusTicket, key ["titel"]: "titel" is not a field of the class; did you mean "title"?; the key is never enforced` |
| `capability-not-granted` | `error [capability_not_granted] asset corpus.tickets.logic: the asset lists the capabilities ["commit"], which capabilities of [buk] in forge.toml (["read"]) does not grant; a verification of the Buk fails` |
| `valid` | `0 findings, 0 errors` |

## Before the kit was built

The full regression of the repository passed on memory and on PostgreSQL (21 suites,
0 failed): the workspace tests, the leave and rooms demonstrations, the operations suite
(SUITE-NOD-OPS, 66 of 66), several roles on a Server, rooms in the browser and the web
client build.

## Other platforms

The workflow `.github/workflows/devkit.yml` builds the kit for Linux ARM64, macOS and
Windows on the push of this report; its run is recorded in `03-progress.md`.

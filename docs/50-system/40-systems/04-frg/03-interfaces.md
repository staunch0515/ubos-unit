---
id: UBS-SYS-FRG-03
title: Logic Forge — Interfaces
status: draft
phase: PH-1
depends_on: [UBS-SYS-FRG-02]
---

# Logic Forge — Interfaces (IF-FRG-*)

### IF-FRG-001 — CLI command set
- **Kind:** CLI command
- **Caller → Callee:** developer, CI → FRG
- **Request:** `forge <command> [options] [--json]` for the commands of DSN-FRG-001
- **Response:** human output or JSON per command schema; exit codes 0 success, 1 findings, 2 usage error, 3 environment error
- **Errors:** as exit codes plus JSON error objects
- **Idempotency:** all commands except `publish` and `install` are side-effect free outside the project's `.forge/` cache.
- **Authorization:** local; `install`, `publish`, `simulate` use UBTP or EXC credentials.
- **Satisfies:** FR-DEV-011, FR-DEV-012

### IF-FRG-002 — Library API (Forge service)
- **Kind:** library API
- **Caller → Callee:** NOD → FRG
- **Request:** `check(source | branch)`, `types(branch, lang)`, `verify_lens(lens)`, `simulate(spec, budget)`, `verify_buk(archive)`, `docs(branch)`
- **Response:** findings, generated sources, simulation results, verification records
- **Errors:** budget exhaustion returns partial results with a flag
- **Idempotency:** pure for identical inputs.
- **Authorization:** caller's context (enforced by NOD and DVM).
- **Satisfies:** CTR-012

### IF-FRG-003 — Conformance adapter protocol
- **Kind:** library API
- **Caller → Callee:** FRG → implementation under test
- **Request:** UBTP messages per STD-CONF-002 plus test-only operations (`reset`, `set_now`, `set_entropy_seed`, `load_genesis`, `export_state`); also accepted as JSON lines over stdin/stdout
- **Response:** `{ ok, result | error }`
- **Errors:** `not_applicable` for vectors outside claimed profiles
- **Idempotency:** per vector.
- **Authorization:** —
- **Satisfies:** FR-STD-021, CTR-014

### IF-FRG-004 — Language server
- **Kind:** library API
- **Caller → Callee:** editor → FRG
- **Request:** LSP 3.17 requests
- **Response:** LSP responses
- **Errors:** LSP errors
- **Idempotency:** —
- **Authorization:** —
- **Satisfies:** FR-DEV-071

### IF-FRG-005 — Debug adapter
- **Kind:** library API
- **Caller → Callee:** editor → FRG
- **Request:** DAP requests over a journal replay session
- **Response:** DAP events (stopped, variables, stack)
- **Errors:** `LOGIC.REPLAY_INPUT_MISSING`
- **Idempotency:** —
- **Authorization:** replay rights on the source VAE when pulling journals.
- **Satisfies:** FR-DEV-092

### IF-FRG-006 — `forge simulate`
- **Kind:** CLI command
- **Caller → Callee:** developer, CI → FRG → DVM
- **Request:** `forge simulate --database <connection string> --source <branch> [--target <branch>] [--from <date>] [--to <date>] [--port <port>] [--budget <processes>] [--units <units>] [--logic] [--change-set <id>] [--run-id <uuid>] [--tenant <uuid> --vae <uuid>] [--authority <name>] [--report <json file>] [--json]`
- **Response:** the report of the run: every selected call with its actual and simulated outcome and, for a changed call, the fields written differently with old and new values; the coverage of the selection; the identifier of the stored `SimulationRun`. Exit status 0 when the selection was covered and no outcome changed, 1 when an outcome changed or the budget ended first, 2 on a usage error or when the simulation could not run
- **Errors:** as exit status plus a JSON error object with `--json`
- **Idempotency:** a run is stored once under its run identifier; no external effect is performed (FR-DEV-042).
- **Authorization:** the rights of the database user (PH-2 step 5c, DEC-103); through a Server the caller's context applies (IF-FRG-002, not built yet).
- **Satisfies:** FR-DEV-041, FR-DEV-042, FR-RULE-071…073

### IF-FRG-007 — `forge new`
- **Kind:** CLI command
- **Caller → Callee:** developer → FRG
- **Request:** `forge new <name> [--dir <dir>] [--publisher <did>] [--json]`; `<name>` is the name of the Buk (STD-PKG-001), also its namespace; the directory is `<name>` unless `--dir` names one
- **Response:** the files written: `forge.toml` with the tables `[project]` and `[buk]`, a class with a validation in `model/`, a seed in `seed/`, a scenario in `tests/` and `docs/README.md`. The project passes `forge check`, `forge test` and `forge pack` unchanged. Exit status 0
- **Errors:** exit status 2 when the name or the publisher does not form a manifest (`PKG.MANIFEST_INVALID`) or the directory already holds a project; nothing is written
- **Idempotency:** a second run in the same directory is refused.
- **Authorization:** local.
- **Satisfies:** FR-DEV-011

### IF-FRG-008 — `forge pack`
- **Kind:** CLI command
- **Caller → Callee:** developer, CI → FRG → DVM
- **Request:** `forge pack [<project dir>] [--out <archive file>] [--json]`; the file is `<project dir>/dist/<name>-<version>.buk` unless `--out` names one
- **Response:** the unsigned canonical archive `ubos.buk.v1` (`DAT-PkgArchive`) written as canonical JSON; the output states the name, the version, the root and, with `--json`, the index of items ordered by path. Exit status 0
- **Errors:** exit status 1 with the findings when `forge check` reports an error, nothing packed; exit status 2 with `PKG.MANIFEST_INVALID` (no `[buk]` table, a missing or undefined member) or `PKG.ARCHIVE_INVALID` (an item)
- **Idempotency:** the same sources give the same bytes and the same root; the file is replaced, so that an archive signed in place loses its signatures.
- **Authorization:** local.
- **Satisfies:** FR-DEV-011, FR-PKG-011, FR-PKG-012

### IF-FRG-009 — `forge sign`
- **Kind:** CLI command
- **Caller → Callee:** developer, CI → FRG → DVM
- **Request:** `forge sign <archive file> --key <file with 64 hex chars> [--did <did or key id>] [--out <archive file>] [--publisher <DID document file>] [--json]`
- **Response:** the archive with the Ed25519 signature of the publisher over its root (`DAT-Signature`, role `signer`), written in place or to `--out`; the key identifier (`<publisher>#k1` unless `--did` names one) and the public key; with `--publisher` the DID document `{id, keys}` of the key. Exit status 0
- **Errors:** exit status 2: no key, an archive that is not sound (`PKG.ARCHIVE_INVALID`), a signer that is not the publisher of the manifest (`PKG.SIGNATURE_INVALID`)
- **Idempotency:** a signature of the same key is replaced; Ed25519 signatures are deterministic.
- **Authorization:** possession of the key file.
- **Satisfies:** FR-DEV-011, NR-SEC-007

### IF-FRG-010 — `forge verify`
- **Kind:** CLI command
- **Caller → Callee:** developer, CI → FRG → DVM
- **Request:** `forge verify <archive file> [--previous <archive file>] [--deps <archive file>,...] [--publishers <DID documents file>] [--out <record file>] [--key <file with 64 hex chars> --did <DID or key identifier>] [--verifier <DID document file>] [--l2] [--at <instant>] [--json]`; `--publishers` is one DID document or a list; `--at` is the instant the signatures are checked at (the system time when absent); `--key` and `--did` name the verifier that signs the record and go together (since PH-2 step 22b, IF-DVM-073); `--l2` lets the clean VAE run `l2` logic
- **Response:** the ten checks of STD-PKG-050 in their order (`archive`, `signature`, `abi`, `capabilities`, `documentation`, `namespaces`, `dependencies`, `lenses`, `logic`, `scenarios`) with their findings, made by `buk_verify` in a clean in-memory VAE in which the dependencies and the previous version are installed first; the signed record (`DAT-PkgVerification`) written to `--out` or beside the archive as `<archive>.verification.json`; with `--key` and `--did` the DID document of the verifier, written to `--verifier` when given; without them the record is signed by the node of the clean VAE, which keeps the key of the conformance convention and is admitted by no Server. Exit status 0 when the status is `verified`, 1 when it is `not_verified`
- **Errors:** exit status 2 when a file cannot be read, and for `--key` without `--did` or the reverse
- **Idempotency:** the same inputs and the same key give the same record.
- **Authorization:** local; the record is admitted by a VAE that trusts its signer (the node, or a DID trusted with the role `verifier`).
- **Satisfies:** FR-DEV-011, FR-PKG-061

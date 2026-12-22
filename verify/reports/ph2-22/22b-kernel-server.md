# PH-2 step 22b — generic kernel and Server items for a Buk demonstration

Part 22b of PH-2 step 22 (DEC-111 item 2). Notes for the step report of part 22d. Nothing
here names a Buk: the items are features of the kernel, of Forge and of the Server, and the
scenario that exercises them builds its own small Buk (`acme.gadgets`).

## 1. The signer of a verification record (FG-3, PK-11; DEC-109 item 5)

Before this step `buk_verify` always signed as the node of the calling engine. In every
in-memory adapter and in `forge verify` that node is the one of the conformance convention
(STD-CONF-005, convention 10): its key is public, and every verifier had the same DID.

| Item | Where |
|---|---|
| `buk_verify { …, signer: { did, key, key_id? } }`; without a signer the node of the VAE signs (IF-DVM-073) | `crates/ubos-dvm/src/packages.rs` |
| `Engine::convention_verifier`: whether a node that keeps the convention key is a trusted verifier — `true` in the conformance adapter, `false` in a host | `crates/ubos-dvm/src/stateful.rs`, `crates/ubos-node/src/lib.rs` |
| `forge verify --key <file> --did <did or key id> [--verifier <file>] [--l2]`; `--key` and `--did` go together (exit status 2 otherwise); without them the record is unsigned by a named verifier, as before | `crates/ubos-forge/src/pack.rs`, `main.rs` |
| The memory preset of the Server makes a node key when a VAE is opened; it no longer keeps the convention key | `crates/ubos-node/src/server.rs` |

A protected line (`main`, `release`) admits a record from a verifier the VAE trusts: a DID
document of `buk_trust` with the role `verifier`, or the node of the VAE. The vectors of
STD-PKG-050 and -051 give no signer and pass unchanged.

## 2. The process record on PostgreSQL (K11-13, RP-4, B-10, E-5; DEC-109 item 10)

One cause: `process_record` had columns for part of the record, and the members without a
column were lost on PostgreSQL (the trigger kept only `type` and `ref`). Migration
`0030_process_members.sql` adds `members jsonb`, which holds every member without a column,
the trigger whole. A row written before the migration is read as before.

| Finding | What was lost | State |
|---|---|---|
| K11-13 (step 7e) | `trigger.replay`, `replay_id` of a replayed delivery — VER-CONF-2841 failed on PostgreSQL only | closed: passes on both backends |
| RP-4 (step 6) | the members of a schedule or subscription trigger in `process_info` | closed by the same column |
| B-10 (step 4) | phases and attempts of a process after a reopen | closed by the same column |
| E-5 (step 4) | `restatement` was kept in a meta record beside the row | closed: in `members`; the meta record is read for old rows only |

## 3. Package routes of the Server (IF-NOD-067, IF-NOD-068)

BPA 1.0-rc11 has no UBTP request kind for the package operations, so they are routes of the
operator API. All are under `/api/v1/admin`, take `?vae=` (default VAE without it) and need
the bearer token of an administrator (`POST /api/v1/identity/sign-in`). Module:
`crates/ubos-node/src/buks.rs`.

| Method and path | Request | Response |
|---|---|---|
| `GET buks/trust` | query `role?` | `{items: [{role, did}]}` |
| `POST buks/trust` | `{did: {id, keys}, role?}` — `publisher` (default) or `verifier` | `{did, role, keys}` |
| `POST buks/verify` | `{archive, previous?, dependencies?, publishers?}` | `{record, verifier}` — the record signed with the node key, and the node's DID document |
| `POST buks/install` | `{archive, with?, target?, change_set?, verifications?, loader?}` | `{buk, version, action: install or upgrade, loader, change_set, plan, lock?}` |
| `POST buks/remove` | `{buk, target?, change_set?, loader?}` | `{buk, version, action: remove, loader, change_set, plan}` |
| `POST buks/configure` | `{buk, values, branch?}` | the kernel's result (IF-DVM-071) |
| `GET buks` | query `branch?`, `time?`, `commit?`, `tag?` | `{buks: [...]}` |
| `GET buks/item` | query `buk`, `branch?` | the installation record with its `items` |
| `GET buks/origin` | query `class` or `object_id`, `branch?` | the Buk that owns the class or the object |

`archive` is the JSON document `forge pack` writes. A staging changes nothing on the target.
The change set it opens goes through the existing path of UBTP over `POST /ubtp/v1`:

```
mutate {branch: "main", change_set: {action: "submit",  id}}    by the administrator who staged (the maker)
mutate {branch: "main", change_set: {action: "approve", id}}    by another principal (maker-checker)
mutate {branch: "main", change_set: {action: "merge",   id}}
mutate {branch: "main", revert: {change_set: id}}               takes a merged installation back
```

Rules of the routes:

- A body that names `signer`, `principal`, `grants` or another member of the context is
  refused with `LOGIC.PARAMETER_FORBIDDEN`; an unknown member with `MODEL.INVALID_VALUE`.
- The administrator is the principal of the staging. The kernel's permissions
  (`buk.install`, `buk.upgrade`, `buk.remove`) are passed as held by an administrator;
  grants computed from the policy set are PH-3 (PK-12, DEC-109 item 4).
- `main` without a record, or with a record of a signer the VAE does not trust: 409
  `PKG.NOT_VERIFIED`.
- Mutations and verifications are written to the security log as `admin.buk_*`, without the
  archive. Mutations are refused while the node is read-only.

## 4. The test clock and due work (IF-NOD-069)

The clock routes exist since PH-1 step 18b (DEC-079), in the `dev` preset only. The clock is
the clock of the node (every VAE); sessions, leases and the backoff of the job queue keep
the system clock. New in this step: `run` and `POST clock/run`.

| Method and path under `/api/v1/admin` | Request | Response |
|---|---|---|
| `GET clock` | — | `{now, test}` |
| `POST clock` | `{set? , advance?, run?, rounds?}` | `{now, test, pending, schedules_fired, run?}` |
| `POST clock/run` | `{rounds?}` | `{now, test, run}` |

`set` is a canonical instant with microseconds (`2027-01-04T09:00:00.000000Z`; another form
is 422) or `null` for the system clock; `advance` is `<n>d|h|m|s`. The clock only advances.

`run: {rounds, quiescent, timers: {applied, fired, failed}, schedules_fired, released,
jobs_run, jobs_waiting}`. One round: became-effective timers, the work timers due at the
clock (task due times, escalation steps, `due` timers and resumptions of workflow instances),
the schedules, the outbox with the deliveries of subscriptions, and every ready job (port,
bulk, schedule and delivery jobs), waiting up to 60 s for a job the background worker took.
Rounds repeat while one did something (at most 50). Without `run` the same work is done by
the background loops within about a second; `run` makes it synchronous, so the next request
of a script sees the result.

### How a script drives a year

1. Start the Server with the `dev` preset and set the clock before any business data is
   written: `POST clock {"set": "2027-01-01T00:00:00.000000Z"}` (or `dev.test_clock` in the
   configuration).
2. Install the Buk and its schedules, then call `POST clock/run` once: the first evaluation
   of a schedule sets its cursor to the clock and fires nothing.
3. Sort every event of the year by its instant — the requests of the sample, the due times
   to observe, the slots of the schedules — and for each one
   `POST clock {"set": <instant>, "run": true}`, then send the business requests of that
   instant. Check `run.quiescent` and `run.timers.failed`.
4. Set the clock to the slot of a schedule itself. A slot within 60 s of the clock is on
   time; an older one follows the misfire policy of the schedule (`fire_once`, the default,
   fires only the latest missed slot; `fire_all`; `skip`). Jumping a month over a monthly
   schedule is fine; jumping a year over it with `fire_once` fires one slot.
5. `quiescent: false` with `jobs_waiting > 0` means a job attempt failed and waits for its
   backoff on the system clock; read `GET jobs?state=queued` for its `error`.

## 5. Object operations over the API — what a demonstration calls

No gap needed a new route. A session is a bearer token of `POST /api/v1/identity/sign-in
{username, password}` (header `ubtp-tenant`); UBTP over HTTP is `POST /ubtp/v1` with a
`handshake` message first, whose answer carries the header `Ubtp-Session`.

| Need | Route |
|---|---|
| Principals and passwords | `POST /api/v1/identity/principals {kind, name, role?}`, `POST /api/v1/identity/principals/{did}/password {username, password}` |
| Create and update objects | UBTP `mutate {branch, commit: {changes: [{op: create or update, class, object_id, slug?, body or patch, valid_from?}], message?}}`. The REST facade has no create route |
| Read an object | `GET /api/v1/{vae}/{class}/{slug}` → `{items: [{body, version_hash, schema_version?, …}], evaluated_at}`; UBTP `query {read: <uri>}` |
| List and query | `GET /api/v1/{vae}/{class}`; UBTP `query {query: …}`, `history`, `timeline` |
| Call an action or a port | `POST /api/v1/{vae}/{class}/{slug}/{port}` with the parameters as body; UBTP `mutate {port: …}` |
| A change that needs approval | the answer carries `pending.pending_change_id`; `GET /api/v1/pending/{vae}/changes[/{id}]`; `POST /api/v1/pending/{vae}/changes/{id}/approve`, `reject` or `withdraw`; UBTP `mutate {approve}`, `{withdraw}` |
| Tasks | `GET /api/v1/work/{vae}/inbox`, `tasks`, `tasks/item?task_id=`, `tasks/history`; `POST tasks`, `tasks/claim`, `tasks/complete {task_id, outcome, data?}`, `tasks/reassign`, `tasks/cancel`; queues, delegations, `sla` (table in `crates/ubos-node/src/work.rs`) |
| Workflows | UBTP `mutate {start_workflow}`, `{deliver_event}`, `{complete_task}`; `query {process}` |
| Ledgers and balances | `POST /api/v1/ledger/{vae}/totals`, `rollup`, `aggregates`; `GET hierarchy`; UBTP `query {ledger}`, `{ledger_totals}`, `{balance}`, `{projections}` |
| Calendars | `GET /api/v1/ledger/{vae}/calendars`, `POST calendars/business-day`; `POST /api/v1/work/{vae}/due-date {due}` |
| Schedules and jobs (operator) | `GET /api/v1/admin/schedules`, `schedules/{id}/slots`, `POST schedules/{id}/pause` or `resume`; `GET /api/v1/admin/jobs?kind=&state=` |
| Change sets | UBTP `mutate {create_branch}`, `{change_set: {action, id}}`, `{merge}`, `{revert}` |

## 6. Findings

| # | Where | Finding | Disposition |
|---|---|---|---|
| SV-1 | STD-CLS-061, UBTP `read` | A `read` over UBTP and over the REST facade gave the stored body: the lens ran only in the in-process `read`. After an upgrade an object written under the earlier version was returned without the new field. | **Fixed**: the Protocol read gives the body in the current schema version, as the clause says. `query`, `history` and the other reads stay as LN-3 (next RC, PH-3). |
| SV-2 | STD-ERR-002, Server | Nine registered codes had no entry in the Server's status table and answered 500: `PKG.ARCHIVE_INVALID`, `PKG.RESOLUTION_FAILED`, `PKG.VALIDATION_FAILED`, `PKG.NOT_INSTALLED`, `PKG.DEPENDENTS_EXIST`, `PKG.NOT_VERIFIED`, `FLOW.STEP_TIMED_OUT`, `FLOW.DIALOGUE_EXPIRED`, `ANL.PROJECTION_STALE`. | **Fixed** with the statuses of `standard/spec/17-errors.md`. |
| SV-3 | memory preset | The node of a memory Server kept the public convention key, so anyone could forge a record of "the node". | **Fixed**: a key per opened VAE; the DID is unchanged. |
| SV-4 | DEC-079 | The test clock is one per process, not per tenant or VAE, and the job backoff, sessions and leases keep the system clock. A failed job attempt is therefore not retried by advancing the clock. | Stated in IF-NOD-069; acceptable for the `dev` preset. |
| SV-5 | DSN-NOD-224…226 | A schedule's first evaluation fires nothing, and a slot more than 60 s old is a misfire. A script must set the clock to the slot. | Documented in §4; no change. |
| SV-6 | STD-PROTO-014 | No UBTP request kind for the package operations; the routes are operator routes of the Server only. | Next RC (with PK-12). |
| SV-7 | STD-VER-021 | The maker of a staging cannot approve its change set: a demonstration needs two administrators. | By design; documented in §3. |
| SV-8 | `clock` route | `set` accepts only the canonical form with microseconds; `2027-01-01T00:00:00Z` is 422. | Documented; accepting RFC 3339 in general is a small PH-3 improvement. |
| SV-9 | Server `--database` | A connection string with an inline password is refused; a script passes `PGPASSWORD`. | Documented; by design (secret hygiene). |

## 7. Checks

| Check | Result |
|---|---|
| `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --locked -- -D warnings` | clean |
| `python3 docs/tools/check_deps.py`; `gen_registry.py --check` | 0 errors; 121 codes, current |
| `cargo test --workspace`, in memory | 293 passed, 0 failed |
| `cargo test --workspace`, with `UBOS_TEST_DATABASE` (PostgreSQL 16) | 293 passed, 0 failed |
| `cargo test -p ubos-forge --test conformance` (the claim on BPA 1.0-rc11) | passes, 0 failures in the claimed set (in both workspace runs) |
| `forge conform`, every profile, memory and PostgreSQL (`runs/22b-memory.json`, `22b-postgres.json`) | 2,564 files: 2,382 pass, 80 fail, 102 not applicable on each backend; outcomes identical per file; VER-CONF-2841 passes on both; no change against step 7 except VER-CONF-2841 on PostgreSQL |
| `verify/scenarios/server/scn_packages.py`, memory and PostgreSQL (`runs/22b-scn-packages-*.json`) | 46 checks each, 0 failed |
| `verify/scenarios/server/scn_server.py` (SCN-001, SCN-017) | 19 of 19 checks |
| `crates/ubos-node/ops/ops_suite.py` | 33 of 33 checks |
| `bash docs/tools/regen_all.sh` | errors 0 (system volume, standard, finance), 0 warnings, 0 Must gaps |

The 80 failing files are outside the claim (clauses deferred to PH-3 and later), as in
step 7.

New IDs: IF-DVM-073; IF-NOD-067, -068, -069; VER-CONF-8425…8428; store migration 0030.
Changed: IF-DVM-070 and IF-FRG-010 (the signer), `01-dvm/04-data.md` (`process_record.members`).
Not used: IF-NOD-071…074, IF-DVM-074…079, VER-CONF-8429, migration 0032.

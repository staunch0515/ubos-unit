# Regression of the completed phases (VER-INSP-9502, EXIT-3-13)

> Written by `verify/regression/run.py`. Do not edit by hand; run the command again.

- Commit `4915dfa65d53`; build profile `debug`; phases PH-0, PH-1, PH-2, PH-3; Linux x86_64, 4 cores; PostgreSQL: yes.
- Generated 2026-12-26T07:20:47Z; 5073 s.
- **40 suites, 50 runs: 50 passed, 0 failed, 0 not run.**

## Suites that ran

| Suite | Phase | Suites of UBS-VER-04 | Exit criteria and verification items | Run | Result | Counts | Seconds | Output |
|---|---|---|---|---|---|---|---|---|
| `gates` — Format, lint, dependency graph, generated SDK registries | PH-0 | — | EXIT-1-11 (dependency graph), AR-031 | — | pass | 4 of 4 commands exit 0 | 2.6 | `logs/gates-all.txt` |
| `spec` — Specification volume, BPA releases with coverage, finance requirements, leave sample | PH-0 | SUITE-BPA-COVERAGE | EXIT-0-01, EXIT-1-01, EXIT-1-14 (release part), VER-INSP-9006…9011 | — | pass | errors: 0; errors: 0; errors: 0; leave sample: errors: 0 (outputs are current); PH-2 traceability: 108 requirements (103 Must); Must with passing evidence 103, incomplete 0; errors: 0; PH-3 traceability: 22 requirements (20 Must); Must evid | 163.3 | `logs/spec-all.txt` |
| `workspace-tests` — Workspace tests (kernel, Server, Forge, SDK, verifier) | PH-1 | SUITE-DVM-CONF, SUITE-NOD-PROTO, SUITE-NOD-AUTH (test targets) | VER-CONF-84xx, VER-FAULT-2102, -2103, VER-CONF-7000; EXIT-1-15 (part) | memory | pass | 373 passed, 0 failed in 91 test targets | 150.5 | `logs/workspace-tests-memory.txt` |
| `workspace-tests` — Workspace tests (kernel, Server, Forge, SDK, verifier) | PH-1 | SUITE-DVM-CONF, SUITE-NOD-PROTO, SUITE-NOD-AUTH (test targets) | VER-CONF-84xx, VER-FAULT-2102, -2103, VER-CONF-7000; EXIT-1-15 (part) | postgres | pass | 373 passed, 0 failed in 91 test targets | 308.2 | `logs/workspace-tests-postgres.txt` |
| `conformance` — BPA 1.0 conformance: every vector in scope (the claim holds the PH-1 and PH-2 release candidates) | PH-1 | SUITE-DVM-CONF, SUITE-BPA-COMPAT | EXIT-1-02, EXIT-1-14, EXIT-2-20, EXIT-3-17; VER-CONF-8401, -8405, -8440 | memory | pass | 2,626 pass, 0 fail, 206 not applicable | 77.3 | `logs/conformance-memory.txt`, `runs/conformance-memory.json` |
| `conformance` — BPA 1.0 conformance: every vector in scope (the claim holds the PH-1 and PH-2 release candidates) | PH-1 | SUITE-DVM-CONF, SUITE-BPA-COMPAT | EXIT-1-02, EXIT-1-14, EXIT-2-20, EXIT-3-17; VER-CONF-8401, -8405, -8440 | postgres | pass | 2,626 pass, 0 fail, 206 not applicable | 381.3 | `logs/conformance-postgres.txt`, `runs/conformance-postgres.json` |
| `prototype-vectors` — BPA 0.1 vectors tagged prototype | PH-0 | SUITE-DVM-CONF | EXIT-0-03 | memory | pass | 453 pass, 0 fail (453 of 2,832 vectors carry the tag) | 6.0 | `logs/prototype-vectors-memory.txt` |
| `prototype-vectors` — BPA 0.1 vectors tagged prototype | PH-0 | SUITE-DVM-CONF | EXIT-0-03 | postgres | pass | 453 pass, 0 fail (453 of 2,832 vectors carry the tag) | 23.6 | `logs/prototype-vectors-postgres.txt` |
| `store` — Storage suite | PH-1 | SUITE-DVM-STORE | EXIT-1-03, VER-CONF-8402 | postgres | pass | 20 of 20 cases | 8.3 | `logs/store-postgres.txt`, `runs/store-suite-postgres.json` |
| `properties` — Property checks, 10,000 cases each (CI size) | PH-1 | SUITE-DVM-PROP | EXIT-1-04 (reduced size) | memory | pass | 10 of 10 properties without a failure (10,000 cases each) | 263.6 | `logs/properties-memory.txt`, `runs/props-memory.json` |
| `simulation` — Concurrency and crash simulation, 2,000 seeds (CI size) | PH-1 | SUITE-DVM-SIM | EXIT-1-05 (reduced size), VER-SIM-0001 | memory | pass | 0 violations in the seeds 1…2000 | 162.9 | `logs/simulation-memory.txt`, `runs/sim-memory.json` |
| `fault` — Durability under SIGKILL, 40 events (CI size) | PH-1 | SUITE-DVM-FAULT | EXIT-1-06 (reduced size), VER-FAULT-0001 | postgres | pass | fault suite: 40 events (40 node crashes by SIGKILL, 0 power losses), 164 acknowledged commits, 10 without acknowledgement, 0 findings: pass | 7.4 | `logs/fault-postgres.txt`, `runs/fault-postgres.json` |
| `models` — Formal models at the CI bounds: commit_cas, merge, timeline, group_commit, approval, saga (with liveness) | PH-1 | SUITE-DVM-FORM, SUITE-BPA-MODELS | EXIT-0-02, EXIT-1-07, EXIT-2-02; VER-FORM-0001…0004, -0100, -0101 | — | pass | 8 of 8 models, no error | 495.1 | `logs/models-all.txt` |
| `replay` — Replay corpus on this platform | PH-1 | SUITE-DVM-REPLAY | EXIT-1-08 (one platform of three), VER-CONF-8500 | memory | pass | 10000 of 10000 outcomes identical, 1000 of 1000 replays identical: pass | 215.8 | `logs/replay-memory.txt`, `runs/replay-memory.json` |
| `l2-escape` — L2 escape suite | PH-1 | SUITE-DVM-SEC | EXIT-1-10, VER-SEC-0100 | memory | pass | 382 of 382 cases blocked | 42.2 | `logs/l2-escape-memory.txt`, `runs/l2-suite-memory.json` |
| `roundtrip` — Export and import round trip with the independent verifier | PH-1 | SUITE-DVM-XIMPL | EXIT-1-12, VER-CONF-8403 | postgres | pass | roundtrip: pass (2 VAEs, 10.7 s) | 10.7 | `logs/roundtrip-postgres.txt`, `runs/roundtrip-postgres.json` |
| `bench-drivers` — Benchmark drivers on a small data set (no target is measured) | PH-1 | SUITE-DVM-BENCH (drivers) | VER-BENCH-0001, -0100 (drivers only) | postgres | pass | 8 of 8 driver runs exit 0 | 39.7 | `logs/bench-drivers-postgres.txt` |
| `forge-skeleton` — forge init, check, types and test on the skeleton; forge check of the scenario and SDK fixtures | PH-1 | SUITE-FRG-CLI, SUITE-FRG-CHECK | DSN-FRG-002, -101, -102, -201…204 | memory | pass | forge check: 5 classes, 1 assets, 0 seed changes, 0 tests; 0 findings, 0 errors | 0.7 | `logs/forge-skeleton-memory.txt`, `runs/forge-skeleton-memory.json` |
| `scenarios` — Gate-1a scenarios and the privacy tests in process | PH-1 | SUITE-PH1-SCN | EXIT-1-13, VER-SCN-1000 | memory | pass | forge test: 40 of 40 tests passed on memory | 8.4 | `logs/scenarios-memory.txt`, `runs/scenarios-memory.json` |
| `scenarios` — Gate-1a scenarios and the privacy tests in process | PH-1 | SUITE-PH1-SCN | EXIT-1-13, VER-SCN-1000 | postgres | pass | forge test: 40 of 40 tests passed on postgres | 43.4 | `logs/scenarios-postgres.txt`, `runs/scenarios-postgres.json` |
| `scenarios-ubtp` — The PH-1 scenarios over UBTP on a dev-preset Server, WebSocket and HTTP | PH-1 | SUITE-PH1-SCN | EXIT-1-19, VER-SCN-1100 | postgres, ws | pass | forge test: 40 of 40 tests passed over UBTP (ws); 2 verified in process only | 105.5 | `logs/scenarios-ubtp-postgres-ws.txt`, `runs/scenarios-ubtp-ws-postgres-ws.json` |
| `scenarios-ubtp` — The PH-1 scenarios over UBTP on a dev-preset Server, WebSocket and HTTP | PH-1 | SUITE-PH1-SCN | EXIT-1-19, VER-SCN-1100 | postgres, http | pass | forge test: 40 of 40 tests passed over UBTP (http); 2 verified in process only | 98.2 | `logs/scenarios-ubtp-postgres-http.txt`, `runs/scenarios-ubtp-http-postgres-http.json` |
| `scn-server` — Operator scenarios SCN-001 and SCN-017 on an installed Server | PH-1 | SUITE-PH1-SCN, SUITE-NOD-OPS | EXIT-1-19 | postgres (own cluster) | pass | 19 of 19 checks | 36.6 | `logs/scn-server-postgres-own-cluster.txt`, `runs/scn-server-postgres-own-cluster.json` |
| `scn-packages` — Package routes and the test clock of a dev-preset Server | PH-2 | SUITE-NOD-PROTO (package routes) | VER-CONF-8427, -8428, -8431 | memory | pass | 67 of 67 checks | 4.5 | `logs/scn-packages-memory.txt`, `runs/scn-packages-memory.json` |
| `scn-packages` — Package routes and the test clock of a dev-preset Server | PH-2 | SUITE-NOD-PROTO (package routes) | VER-CONF-8427, -8428, -8431 | postgres | pass | 67 of 67 checks | 13.3 | `logs/scn-packages-postgres.txt`, `runs/scn-packages-postgres.json` |
| `node-host` — Host services of the node | PH-1 | SUITE-NOD-HOST | DEC-060 | postgres | pass | 12 of 12 cases | 3.5 | `logs/node-host-postgres.txt`, `runs/node-suite-postgres.json` |
| `genesis` — Embedded genesis Buks verify | PH-1 | SUITE-NOD-HOST | DSN-NOD-420 | memory | pass | 2 of 2 genesis Buks verify | — | `logs/genesis-memory.txt` |
| `events` — Events: outbox release, deliveries, replay, crash recovery | PH-1 | SUITE-NOD-EVENTS | DEC-076 | postgres | pass | 15 of 15 cases | 120.0 | `logs/events-postgres.txt`, `runs/events-suite-postgres.json` |
| `jobs` — Jobs: leases with fencing, schedules, timers, dead letters | PH-1 | SUITE-NOD-JOBS | DEC-076 | postgres | pass | 10 of 10 cases | 67.6 | `logs/jobs-postgres.txt`, `runs/jobs-suite-postgres.json` |
| `auth` — Authentication, sessions, revocation | PH-1 | SUITE-NOD-AUTH | EXIT-1-15 (identity), VER-CONF-7000 | memory | pass | 14 of 14 cases | 6.8 | `logs/auth-memory.txt`, `runs/auth-suite-memory.json` |
| `auth` — Authentication, sessions, revocation | PH-1 | SUITE-NOD-AUTH | EXIT-1-15 (identity), VER-CONF-7000 | postgres | pass | 14 of 14 cases | 9.5 | `logs/auth-postgres.txt`, `runs/auth-suite-postgres.json` |
| `proto` — UBTP conformance on every binding, version skew, REST equivalence | PH-1 | SUITE-NOD-PROTO | EXIT-1-15, VER-CONF-7000 | memory | pass | 136 of 137 (1 binding-specific); version skew http 8/8, in_process 8/8, websocket 8/8; REST equivalence 4 of 4 (14.6 s) | 14.7 | `logs/proto-memory.txt`, `runs/proto-suite-memory.json` |
| `isolation` — Tenant isolation through every interface | PH-1 | SUITE-NOD-ISO | EXIT-1-16, VER-SEC-2000 | postgres | pass | 544 of 544 cases | 10.9 | `logs/isolation-postgres.txt`, `runs/iso-suite-postgres.json` |
| `hygiene` — Secret hygiene and security-event coverage on an installed Server | PH-1 | SUITE-NOD-ISO (hygiene) | EXIT-1-16, VER-SEC-2001 | postgres (own cluster) | pass | 16 of 16 checks | 17.7 | `logs/hygiene-postgres-own-cluster.txt`, `runs/hygiene-suite-postgres-own-cluster.json` |
| `ops` — Operations: install, invalid configurations, bootstrap, backups, 10 PITR points, bundle, upgrade (from the binary) | PH-1 | SUITE-NOD-OPS | EXIT-1-18 (workstation), VER-FAULT-2000 | postgres (own cluster) | pass | 35 of 35 checks | 564.3 | `logs/ops-postgres-own-cluster.txt`, `runs/ops-suite-postgres-own-cluster.json` |
| `edge-bench` — Edge benchmark driver, quick mode (no target is measured) | PH-1 | SUITE-NOD-BENCH (driver) | VER-BENCH-2000 (driver only) | postgres | pass | driver ran | 73.4 | `logs/edge-bench-postgres.txt`, `runs/edge-bench-postgres.json` |
| `ledger` — Ledger routes of the Server | PH-2 | SUITE-NOD-PROTO (ledger routes) | PH-2 step 3e, DEC-098 | memory | pass | 7 of 7 cases | 2.6 | `logs/ledger-memory.txt`, `runs/ledger-suite-memory.json` |
| `ledger` — Ledger routes of the Server | PH-2 | SUITE-NOD-PROTO (ledger routes) | PH-2 step 3e, DEC-098 | postgres | pass | 7 of 7 cases | 6.4 | `logs/ledger-postgres.txt`, `runs/ledger-suite-postgres.json` |
| `sdk-ts` — TypeScript SDK: type check, lint, build, browser core size | PH-1 | SUITE-SDK-TYPES, SUITE-SDK-SIZE | DSN-SDK-017 | — | pass | ok   every export (src/index.ts): 41.7 KB minified, 13.8 KB gzipped (limit 60 KB) | 8.0 | `logs/sdk-ts-all.txt` |
| `sdk` — SDK suites, Rust and TypeScript, over HTTP and WebSocket | PH-1 | SUITE-SDK-PROTO, SUITE-SDK-NET, SUITE-SDK-TYPES | EXIT-1-15 | postgres | pass | SUITE-SDK-PROTO 19 of 19; SUITE-SDK-NET 8 of 8; failed: 0 | 103.7 | `logs/sdk-postgres.txt`, `runs/sdk-suite-postgres.json` |
| `eng-ui` — Engineering UI: checks and the walk-through in Chromium over both bindings | PH-1 | SUITE-WSP-E2E (engineering UI) | PH-1b acceptance UI | memory | pass | 12 ok, 0 failed and 12 ok, 0 failed | 10.7 | `logs/eng-ui-memory.txt` |
| `dev-loop` — forge dev loop on PostgreSQL: install, two script edits, a model change | PH-1 | SUITE-FRG-DX (driver) | DSN-FRG-501 | postgres | pass | model_change_rebuild_s: 11.55; met: true | 45.6 | `logs/dev-loop-postgres.txt` |
| `leave-build` — The leave Buk built, tested, packed, signed and verified by Forge: 1.0, 1.1, 2.0 and the upgrades | PH-2 | SUITE-PH2-LEAVE, SUITE-PH3-LEAVE | EXIT-2-21, EXIT-3-19; VER-SCN-2300, VER-SCN-3500 step 1 | memory | pass | 6 of 6 tests passed on memory | 73.0 | `logs/leave-build-memory.txt` |
| `leave-demo` — The demonstration of the leave Buk: the year 2027 through the Server API against the expected results (1.0 → 1.1 → 2.0) | PH-2 | SUITE-PH2-LEAVE, SUITE-PH3-LEAVE | EXIT-2-21, EXIT-3-19; VER-SCN-2300, VER-SCN-3500 step 2; SCN-601…608 | memory | pass | 97 checks, 0 failed; requests 45/45, ledger 90/90, balances 24/24; 105.7 s on memory | 105.8 | `logs/leave-demo-memory.txt`, `runs/leave-demo-memory.json` |
| `leave-demo` — The demonstration of the leave Buk: the year 2027 through the Server API against the expected results (1.0 → 1.1 → 2.0) | PH-2 | SUITE-PH2-LEAVE, SUITE-PH3-LEAVE | EXIT-2-21, EXIT-3-19; VER-SCN-2300, VER-SCN-3500 step 2; SCN-601…608 | postgres | pass | 97 checks, 0 failed; requests 45/45, ledger 90/90, balances 24/24; 194.0 s on PostgreSQL | 194.2 | `logs/leave-demo-postgres.txt`, `runs/leave-demo-postgres.json` |
| `purity` — Scan of crates/ for names of the leave Buk | PH-2 | SUITE-PH2-LEAVE (inspection) | MET-BIZ-005, VER-INSP-0002, VER-SCN-3500 step 4 | — | pass | purity scan: 239 hits, 0 findings | 7.9 | `logs/purity-all.txt` |
| `web-client` — Web client: type check, lint, build | PH-3 | SUITE-WSP-E2E (build) | EXIT-3-20 (build) | — | pass | type check, lint and build exit 0 | 13.6 | `logs/web-client-all.txt` |
| `web-scenarios` — The leave scenarios SCN-601 … SCN-608 through the generated Web UI in a browser | PH-3 | SUITE-WSP-E2E | EXIT-3-20, VER-SCN-3510 | memory | pass | 82 of 82 checks | 301.8 | `logs/web-scenarios-memory.txt`, `runs/web-scenarios-memory.json` |
| `web-scenarios` — The leave scenarios SCN-601 … SCN-608 through the generated Web UI in a browser | PH-3 | SUITE-WSP-E2E | EXIT-3-20, VER-SCN-3510 | postgres | pass | 82 of 82 checks | 438.8 | `logs/web-scenarios-postgres.txt`, `runs/web-scenarios-postgres.json` |
| `ops-production` — Single-node production deployment: installation by the guide, TLS, restore drill, in-place upgrade, a failing upgrade step, monitoring | PH-3 | SUITE-NOD-OPS | EXIT-3-21 (container), VER-SCN-3520, VER-FAULT-2110, VER-INSP-2600 | postgres (own cluster) | pass | 65 of 65 checks | 192.4 | `logs/ops-production-postgres-own-cluster.txt`, `runs/ops-production-postgres-own-cluster.json` |

## What this command does not run

| Suite or size | Exit criteria | Reason | Detail |
|---|---|---|---|
| SUITE-DVM-BENCH, SUITE-NOD-BENCH: the benchmark targets | EXIT-1-09, EXIT-1-17; MET-PERF-010…017 | reference hardware | the targets are stated for ENV-REF-SERVER and ENV-REF-SMALL; the drivers run here on a small data set, no target is measured. Results of record: `verify/reports/exit-1-09/`, `exit-1-17/`, `ph3-7c/`, `ph3-7e/` |
| SUITE-DVM-PROP, SUITE-DVM-SIM, SUITE-DVM-FAULT at the size of the criteria | EXIT-1-04, EXIT-1-05, EXIT-1-06 | hours of machine time | 1,000,000 cases, 1,000,000 seeds with 30 clean nights and 10,000 crashes; the CI sizes run here. Results of record: `verify/reports/exit-1-04/` … `exit-1-06/` and the nightly workflow |
| SUITE-DVM-FORM at the bounds of the verification items (`check.sh full`) | EXIT-0-02, EXIT-1-07, EXIT-2-02 | hours of machine time | the CI bounds run here; the outputs of the full bounds are in `verify/models/reports/` |
| SUITE-DVM-REPLAY on the two other platforms | EXIT-1-08 | other platforms | Linux ARM64 and macOS runners (nightly workflow); this machine checks its own platform |
| Coverage and mutation score of the kernel crates | EXIT-1-11 | hours of machine time and tools | `cargo-llvm-cov` and `cargo-mutants` with 32 weekly shards (`verify/tools/coverage.sh`, `mutants.sh`, nightly workflow). Result of record: `verify/reports/exit-1-11/` |
| SUITE-NOD-OPS from the packaged archive, the container image, the Compose file and the Helm chart | EXIT-1-18 | packaging toolchain | the musl target, Docker and Helm (workflow `package.yml`); the same checks run here from the binary |
| SUITE-NOD-OPS on ENV-REF-SMALL and on the real production host | EXIT-1-18, EXIT-3-21 | external hardware | the installation on a fresh host, a real certificate with a third-party scan and the loaded monitoring stack are PH-3 parts 8b … 8d on the owner's host (DEC-131) |
| SUITE-PH3-LEAVE: the acceptance by people in the browser | EXIT-3-22, VER-SCN-3530 | people and the real host | PH-3 part 8c (DEC-131) |
| SUITE-NOD-PEN, external review, usability studies, accessibility audit | EXIT-2-08, -10, -11 | external party, PH-4 scope | deferred to PH-4 by DEC-116 |
| SUITE-PH2-FINANCE, SUITE-PH3-PILOT, SUITE-DVM-SEC L3, SUITE-NOD-FILES (scan, WORM), SUITE-NOD-SYNC, SUITE-SDK-SKEW, SUITE-FRG-REPRO across platforms, SUITE-FRG-RESOLVE, the suites of CTL, WSP (full Workspace), STU, AGT, EXC, FED, NTY, BRG | PH-4 and PH-5 exit criteria | PH-4 or PH-5 scope | not built in PH-1 … PH-3 (DEC-108, DEC-116); SUITE-PH2-FUND and SUITE-PH2-CONTRACTS are deferred (DEC-022) |

## Commands

- `gates` (—): `cargo fmt --all --check`
- `gates` (—): `cargo clippy --workspace --all-targets --locked -- -D warnings`
- `gates` (—): `python3 docs/tools/check_deps.py`
- `gates` (—): `python3 crates/ubos-sdk/tools/gen_registry.py --check`
- `spec` (—): `bash docs/tools/regen_all.sh`
- `workspace-tests` (memory): `cargo test --workspace --locked`
- `workspace-tests` (postgres): `cargo test --workspace --locked`
- `conformance` (memory): `target/debug/forge conform --vectors standard/vectors --standard 1.0.0 --report <report>`
- `conformance` (postgres): `target/debug/forge conform --vectors standard/vectors --standard 1.0.0 --backend postgres --database <database> --report <report>`
- `prototype-vectors` (memory): `target/debug/forge conform --vectors standard/vectors --tag prototype`
- `prototype-vectors` (postgres): `target/debug/forge conform --vectors standard/vectors --tag prototype --backend postgres --database <database>`
- `store` (postgres): `target/debug/ubos-store-suite --appends 1000 --database <database> --report <report>`
- `properties` (memory): `target/release/ubos-props --cases 10000 --report <report>`
- `simulation` (memory): `target/release/ubos-sim --seeds 2000 --threads 2 --report <report>`
- `fault` (postgres): `target/release/ubos-fault --database <database> --events 40 --workers 3 --verify-every 10 --report <report>`
- `models` (—): `sh verify/models/check.sh ci`
- `replay` (memory): `target/debug/ubos-replay check --expected verify/replay/expected.json --report <report>`
- `l2-escape` (memory): `target/release/ubos-l2-suite --cases verify/sandbox/l2-escape-cases.json --report <report>`
- `roundtrip` (postgres): `target/debug/ubos-roundtrip --database <database> --vaes 2 --objects 60 --entries 60 --months 2 --verifier target/debug/ubos-verify --report <report>`
- `bench-drivers` (postgres): `target/release/ubos-bench check --objects 300 --months 4 --database <database>`
- `bench-drivers` (postgres): `target/release/ubos-bench run --objects 300 --months 4 --seconds 3 --database <database> --what read --rate 50 --workers 2`
- `bench-drivers` (postgres): `target/release/ubos-bench run --objects 300 --months 4 --seconds 3 --database <database> --what commit --rate 50 --workers 2`
- `bench-drivers` (postgres): `target/release/ubos-bench run --objects 300 --months 4 --seconds 3 --database <database> --what diff --rate 50 --workers 2`
- `bench-drivers` (postgres): `target/release/ubos-bench run --objects 300 --months 4 --seconds 3 --database <database> --what branch --rate 50 --workers 2`
- `bench-drivers` (postgres): `target/release/ubos-bench run --objects 300 --months 4 --seconds 3 --database <database> --what asof --rate 50 --workers 2`
- `bench-drivers` (postgres): `target/release/ubos-bench run --objects 300 --months 4 --seconds 3 --database <database> --what merge --rate 2`
- `bench-drivers` (postgres): `target/release/ubos-bench run --objects 300 --months 4 --seconds 3 --database <database> --what read --rate 50 --workers 2 --background 10`
- `forge-skeleton` (memory): `target/debug/forge init <tmp>/skeleton --name skeleton`
- `forge-skeleton` (memory): `target/debug/forge check <tmp>/skeleton --json`
- `forge-skeleton` (memory): `target/debug/forge types <tmp>/skeleton --json`
- `forge-skeleton` (memory): `target/debug/forge test <tmp>/skeleton --report <report>`
- `forge-skeleton` (memory): `target/debug/forge check verify/scenarios`
- `forge-skeleton` (memory): `target/debug/forge check verify/sdk/fixture`
- `scenarios` (memory): `target/debug/forge test verify/scenarios --report <report>`
- `scenarios` (postgres): `target/debug/forge test verify/scenarios --backend postgres --database <database> --report <report>`
- `scenarios-ubtp` (postgres, ws): `target/debug/forge test verify/scenarios --backend ubtp --server target/debug/ubos-server --database <database> --binding ws --report <report>`
- `scenarios-ubtp` (postgres, http): `target/debug/forge test verify/scenarios --backend ubtp --server target/debug/ubos-server --database <database> --binding http --report <report>`
- `scn-server` (postgres (own cluster)): `python3 verify/scenarios/server/scn_server.py --binary target/debug/ubos-server --pg-bin /usr/lib/postgresql/16/bin --report <report>`
- `scn-packages` (memory): `python3 verify/scenarios/server/scn_packages.py --binary target/debug/ubos-server --forge target/debug/forge --report <report>`
- `scn-packages` (postgres): `python3 verify/scenarios/server/scn_packages.py --binary target/debug/ubos-server --forge target/debug/forge --database <database> --report <report>`
- `node-host` (postgres): `target/debug/ubos-node-suite --database <database> --report <report>`
- `genesis` (memory): `target/debug/ubos-server genesis-verify`
- `events` (postgres): `target/debug/ubos-events-suite --suite events --database <database> --report <report>`
- `jobs` (postgres): `target/debug/ubos-events-suite --suite jobs --database <database> --report <report>`
- `auth` (memory): `target/debug/ubos-auth-suite --report <report>`
- `auth` (postgres): `target/debug/ubos-auth-suite --database <database> --report <report>`
- `proto` (memory): `target/debug/ubos-proto-suite --report <report>`
- `isolation` (postgres): `target/debug/ubos-iso-suite --database <database> --report <report>`
- `hygiene` (postgres (own cluster)): `python3 crates/ubos-node/ops/hygiene_suite.py --binary target/debug/ubos-server --pg-bin /usr/lib/postgresql/16/bin --report <report>`
- `ops` (postgres (own cluster)): `python3 crates/ubos-node/ops/ops_suite.py --binary target/debug/ubos-server --pg-bin /usr/lib/postgresql/16/bin --report <report>`
- `edge-bench` (postgres): `target/debug/ubos-edge-bench --database <database of the edge benchmark> --quick --report <report>`
- `ledger` (memory): `target/debug/ubos-ledger-suite --report <report>`
- `ledger` (postgres): `target/debug/ubos-ledger-suite --database <database> --report <report>`
- `sdk-ts` (—): `npm ci --no-audit --no-fund`
- `sdk-ts` (—): `npm run check`
- `sdk` (postgres): `npm ci --no-audit --no-fund`
- `sdk` (postgres): `npm run examples`
- `sdk` (postgres): `python3 verify/sdk/sdk_suite.py --server target/debug/ubos-server --forge target/debug/forge --rust target/debug/examples/suite --ts packages/sdk-ts/build/suite/suite.js --database <database> --report <report>`
- `eng-ui` (memory): `npm ci --no-audit --no-fund`
- `eng-ui` (memory): `npm ci --no-audit --no-fund`
- `eng-ui` (memory): `npm run check`
- `eng-ui` (memory): `node test/e2e.mjs --forge target/debug/forge --server target/debug/ubos-server --binding ws --chromium /usr/bin/google-chrome`
- `eng-ui` (memory): `node test/e2e.mjs --forge target/debug/forge --server target/debug/ubos-server --binding http --chromium /usr/bin/google-chrome`
- `dev-loop` (postgres): `python3 verify/tools/dev_loop.py --forge target/debug/forge --server target/debug/ubos-server --database <database> --edits 2 --target-ms 60000`
- `leave-build` (memory): `bash buks/leave/build.sh`
- `leave-demo` (memory): `python3 buks/leave/demo/run.py --binary target/debug/ubos-server --forge target/debug/forge --report <report>`
- `leave-demo` (postgres): `python3 buks/leave/demo/run.py --binary target/debug/ubos-server --forge target/debug/forge --backend postgres --database <database> --report <report>`
- `purity` (—): `python3 verify/tools/purity_scan.py --out <out>/runs/purity-scan.md`
- `web-client` (—): `npm ci --no-audit --no-fund`
- `web-client` (—): `npm run check`
- `web-scenarios` (memory): `python3 verify/scenarios/web/run.py --binary target/debug/ubos-server --forge target/debug/forge --report <report>`
- `web-scenarios` (postgres): `python3 verify/scenarios/web/run.py --binary target/debug/ubos-server --forge target/debug/forge --backend postgres --database <database> --report <report>`
- `ops-production` (postgres (own cluster)): `python3 verify/ops/ph3-6/run.py --pg-bin /usr/lib/postgresql/16/bin --report <report>`

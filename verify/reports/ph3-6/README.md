# PH-3 step 6 — the single-node production deployment (part 6a, DEC-124)

One run of `verify/ops/ph3-6/run.py` (SUITE-NOD-OPS for PH-3: VER-SCN-3520, VER-FAULT-2110,
VER-INSP-2600) on 2026-12-23: **66 of 66 checks passed** in 617 s (183 s without the browser
suite). These are the results of the harness of part 6a, for the acceptance of part 6c; the
operations report to the owner is not this page.

```
cargo build --locked -p ubos-node --bin ubos-server -p ubos-forge --bin forge
cp target/debug/ubos-server /tmp/v1
UBOS_BUILD_VERSION=0.0.1 cargo build --locked -p ubos-node --bin ubos-server && cp target/debug/ubos-server /tmp/v2
(cd clients/web && npm ci && npm run build)
python3 verify/ops/ph3-6/run.py --binary /tmp/v1 --next-binary /tmp/v2 --browser-suite \
    --report verify/reports/ph3-6/ops-report.json --evidence verify/reports/ph3-6/evidence
```

| File | Content |
|---|---|
| `ops-report.json` | every check with its detail, the timings, the heads before and after each fault |
| `run.log` | the output of the run |
| `evidence/drill-report.json` | the signed report of the restore drill (FR-OPS-023) |
| `evidence/upgrade-report.json` | the report of the in-place upgrade 0.0.0 → 0.0.1 (FR-OPS-034) |
| `evidence/fault-1-upgrade-report.json` | the report of the upgrade whose migration failed |
| `evidence/monitoring-check.json` | the result of `crates/ubos-node/ops/monitoring_check.py` against the running node |
| `evidence/browser-suite.json` | the report of `verify/scenarios/web/run.py` with the upgraded binary |

## What was run

| Part | Result |
|---|---|
| Installation by `crates/ubos-node/packaging/INSTALL.md`, sections 2–7, timed | 7.0 s scripted, from the empty host directory to a ready node with a signed-in administrator and the first base backup (bootstrap 3.2 s, service and backup 2.9 s); limit of NR-OPER-001: 30 minutes |
| `production` preset (FR-OPS-014) | no answer to plain HTTP; a request without a credential is refused; the test clock is refused with `LOGIC.NOT_AVAILABLE`; a principal without grants is denied; the dev switches and an insecure configuration stop the node with exit status 2; the bootstrap policy exists only after `bootstrap` |
| The leave Buk 2.0.0 | installed through a change set of two administrators (20 s with the organisation of 12 employees); R001 … R006 of the sample entered — R003 refused (`insufficient_balance`), the others submitted with the business days and approval steps of `expected-requests.csv` — R001 and R002 approved before the backup |
| Restore drill | 16 s: the restore into an instance of its own on the loopback interface, 1 VAE, 4 branches, every head equal to the recorded one; the report is signed (Ed25519) and verifies against the public key of the deployment; a changed report does not verify |
| In-place upgrade to the next version | one command, 12.1 s, nine steps (new version, configuration, base backup, node stopped, restore point, migrations, install, verification, start); the heads of every VAE equal those of the restore point; version 0.0.1 serves; the Buk and the stored requests are unchanged |
| After the upgrade | R004 … R007 and R009 decided as in the sample, the 24 balances equal the columns `2027-01` and `2027-02` of `expected-balances.csv`; one walk through the browser over TLS on the upgraded deployment (17 screens, no console error); `verify/scenarios/web/run.py` with the upgraded binary: 82 of 82 checks (SCN-601 … SCN-608) |
| Monitoring (VER-INSP-2600) | 24 metrics in the catalogue of the binary, in the catalogue document and in the scrape (109 samples, none without); 24 on the dashboard; 19 of 19 alert rules link to a runbook with diagnosis and remediation |
| Transport (NR-SEC-004) | TLS 1.3 established with a verified certificate (`TLS_AES_256_GCM_SHA384`); TLS 1.2 refused; plain HTTP gets no HTTP answer |
| Fault 1: a storage migration fails after it changed the schema | the upgrade stops at the step `migrations` with the cause and the way back named; the node refuses to start (exit status 3) naming the restore point; after the way back of runbook RB-12 the heads of the 4 branches equal those before the upgrade, the schema change is gone and the earlier version serves a sign-in, a read and a port call |
| Fault 2: the command is killed between the migration and the start | the marker stays at the step `verification`; the node refuses to start (exit status 3); the same way back gives equal heads and a serving earlier version |

## What the run does not show

- **The host is simulated.** A directory tree stands for the file system of a fresh host, a
  PostgreSQL 16 cluster of its own (created with `initdb` in the run) for the database
  server, and a small stand-in for `systemctl` starts and stops the node. The unit files are
  installed and their content is checked, but systemd does not run them. The run is by root
  with the database processes under the account `postgres`; the service account `ubos` of
  the guide is not created.
- **The installation time is that of a script.** It excludes the installation of the
  PostgreSQL packages and the issue of a certificate, and no person read the guide. The
  timed trial with operators of NR-OPER-001 is not done by this run.
- **The certificate** is issued in the run by a test authority; the self-check `certificate`
  therefore reports a warning (it expires within 30 days), and `backup age` reports a warning
  until the first base backup is a few minutes old.
- **The sample year is not played.** The `production` preset has no test clock (FR-OPS-014)
  and a request must lie in the calendar year of its submission, so the requests of the
  sample are entered with their days moved into the year of the run (2026), keeping the
  number of business days, and the annual grant is posted for that year. R003 is refused for
  its balance as in the sample; R008 (escalation after a deadline) and everything after R009
  need the clock and are not run on the production deployment. Decisions are taken on the day of the run, so due dates
  and escalations are not exercised. The full scenarios run in the `dev` preset
  (`--browser-suite`, and `buks/leave/demo/run.py`).
- **TLS 1.0 and 1.1** cannot be offered by the OpenSSL of this machine; their refusal
  follows from the configuration of the Server (TLS 1.3 only), not from a handshake. No
  third-party scanner was run.
- **Prometheus and Grafana are not installed here.** The rule file and the dashboard are
  checked statically against the catalogue and the scrape; they were not loaded, and no
  alert was made to fire.
- **The next version** is the same sources built with another version number; its storage
  migrations are those already applied. A migration that changes the schema exists only in
  the fault cases, where it is injected by a wrapper around the new binary.
- **One run.** The numbers are of one run on a machine with 4 cores; they are not a
  benchmark.

## Part 6d (DEC-125)

After part 6d — the configurable prefix `${RUNBOOK_BASE}` of the runbook links, the
ownership returned by `ubos-server upgrade`, the key `tls.certificate` in the configuration
table and the Phase note of FR-OPS-034 — the harness was run again on 2026-12-23 without
the browser suite: **65 of 65 checks passed** in 202 s. Its results are under `6d/`
(`ops-report.json`, `run.log`, `evidence/`); the files above are those of the run of parts
6a–6c and are not changed.

```
python3 verify/ops/ph3-6/run.py --web clients/web/dist \
    --report verify/reports/ph3-6/6d/ops-report.json --evidence verify/reports/ph3-6/6d/evidence
```

`6d/evidence/monitoring-check.json` holds the 17 checks of
`crates/ubos-node/ops/monitoring_check.py` against the running node, with the two added by
part 6d: every `runbook_url` is `${RUNBOOK_BASE}/runbooks.md#<anchor>` and, with the prefix
set to an `https` address, an `https` URL that ends in an existing runbook anchor; the link
of the dashboard takes the same prefix. The run is by root with every process of the host
under one account, which also owns the backup directory, so the upgrade of the run had no
ownership to return; that path is covered by the unit test
`upgrade::tests::what_the_command_wrote_goes_back_to_the_owner_of_the_backup_directory`,
which changes real owners when it runs as root.

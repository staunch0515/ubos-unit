# Installing the UBOS Server (single node, production)

This guide installs one UBOS Server and PostgreSQL 16 on a fresh Linux host in the
`production` preset (FR-OPS-014, DSN-NOD-607; PH-3 step 6, DEC-124): TLS 1.3 on the
endpoint, real authentication, grants computed from the policy set, no test clock. It
bootstraps the first tenant and its administrator, installs the `leave` Buk 2.0, serves
the web client, and sets up monitoring, backups with a restore drill and the in-place
upgrade. A practised operator finishes sections 2 to 7 in well under 30 minutes
(NR-OPER-001).

The suite SUITE-NOD-OPS runs these steps as written: `verify/ops/ph3-6/run.py` for the
production deployment of this guide (VER-SCN-3520, VER-FAULT-2110, VER-INSP-2600) and
`crates/ubos-node/ops/ops_suite.py` for the package, the invalid configurations and
point-in-time restores under load (VER-FAULT-2000). High availability and disaster
recovery are not part of a single node (PH-4). The container image, the Compose file and
the Helm chart are described in section 14; they run the `server` preset.

Commands that start with `#` run as root; `postgres$` and `ubos$` mean the PostgreSQL and
the `ubos` service users; `$` is any user. `$URL` is the address of the Server
(`server.public_url`, for example `https://ubos.example.com`).

## 1. Requirements

- Linux on x86-64 or ARM64 (the binary is static: no system libraries are needed), with
  systemd. At least 4 vCPU, 8 GB RAM and an SSD with 50 GB free (DEC-131 item 6); 16 GB RAM is recommended for growth (UBS-SYS-NOD-07 §1).
- PostgreSQL 16 or later with the `btree_gist` extension (part of the PostgreSQL
  distribution), its server and client tools (`pg_basebackup`, `pg_ctl`), `tar` and
  `openssl`. On Debian or Ubuntu: `# apt-get install postgresql-16 openssl`.
- A DNS name for the Server and a certificate for it with its private key, from the
  certificate authority of the organisation or a public one (ACME). The Server
  terminates TLS itself (DSN-NOD-608); no reverse proxy is needed.
- A directory for backups mounted from another failure domain (another disk, a network
  share): base backups and the WAL archive must survive the loss of the database host.
- Synchronised time (`timedatectl` reports `System clock synchronized: yes`).

Blobs live in PostgreSQL on a single node (DEC-077).

## 2. Install the binary

**Getting the package.** The package is not in the repository. It is built on a build
machine (Linux, the Rust toolchain of `rust-toolchain.toml` with the target
`x86_64-unknown-linux-musl`, `musl-tools`, Node.js 22 for the web client) from a checkout
at the commit of the release:

```
$ rustup target add x86_64-unknown-linux-musl          # once; # apt-get install musl-tools
$ crates/ubos-node/packaging/build.sh --web --buks --out target/release-package
```

It writes `ubos-server-<version>-<arch>-linux.tar.gz` and `SHA256SUMS`. The binary is
static: it runs on any Linux of that architecture, whatever its C library. `--web` builds
and packs the web client (`web/`); `--buks` packs the archives of the `leave` Buk (1.0,
1.1, 2.0) and of the `rooms` Buk (1.0) with their verification records under `buks/`.
The file `VERSION` of the package names the commit it was built from, and the package
carries a `SHA256SUMS` of its own files. Bring both files to the host in one of two ways:

- copy them from the build machine:
  `$ scp target/release-package/ubos-server-*.tar.gz target/release-package/SHA256SUMS <user>@<host>:`
- or publish them as assets of a GitHub release and download them on the host:

  ```
  $ gh release create v<version> --target <commit> --title "UBOS Server <version>" \
        target/release-package/ubos-server-<version>-x86_64-linux.tar.gz target/release-package/SHA256SUMS
  $ gh release download v<version> --repo <owner>/<repository> --pattern 'ubos-server-*' --pattern SHA256SUMS   # on the host
  ```

The scripts of the acceptance kit read the Buk archives from the checkout on the host
(`verify/acceptance/ph3/README.md`). Copy them there from the unpacked package, when the
checkout is at the commit named in `VERSION`; `touch` makes them newer than the files of
the checkout, which the kit asks for:

```
$ cp -r ubos-server-<version>-<arch>-linux/buks/. <checkout>/buks/
$ touch <checkout>/buks/leave/dist/* <checkout>/buks/rooms/dist/*
```

Then, on the host:

```
# sha256sum -c SHA256SUMS --ignore-missing
# tar -xzf ubos-server-<version>-<arch>-linux.tar.gz
# cd ubos-server-<version>-<arch>-linux
# install -m 0755 bin/ubos-server /usr/local/bin/ubos-server
# install -d /usr/local/share/doc/ubos-server/monitoring
# install -m 0644 INSTALL.md ubos.toml.example ubos.production.toml.example /usr/local/share/doc/ubos-server/
# install -m 0644 monitoring/* /usr/local/share/doc/ubos-server/monitoring/
# ubos-server version
```

The web client is the directory `web/` of the package when the package was built with
it; otherwise build it from the repository (`cd clients/web && npm ci && npm run build`,
the result is `clients/web/dist`). Install it where `server.web_root` points:

```
# install -d /usr/local/share/ubos
# cp -r web /usr/local/share/ubos/web
```

Create the service user and its directories; the PostgreSQL user joins the `ubos` group so
that its `archive_command` can read the configuration and write the WAL archive:

```
# useradd --system --home-dir /var/lib/ubos --shell /usr/sbin/nologin ubos
# install -d -o ubos -g ubos -m 0750 /var/lib/ubos
# install -d -o root -g ubos -m 0750 /etc/ubos /etc/ubos/tls
# install -d -o ubos -g ubos -m 2770 /var/backups/ubos
# usermod -a -G ubos postgres
```

## 3. Prepare PostgreSQL

The `ubos` role owns the UBOS tables and is not a superuser. The application role
`ubos_app`, which the node switches to for tenant work under row-level security, is created
beforehand and granted to `ubos`. Base backups need `REPLICATION`; restore points need
`pg_create_restore_point`, and the drill and the upgrade push the WAL segment of their
restore point to the archive with `pg_switch_wal`; both are granted in the `ubos` database
(function privileges are per database):

```
postgres$ psql <<'SQL'
CREATE ROLE ubos_app NOLOGIN;
CREATE ROLE ubos LOGIN REPLICATION PASSWORD '<a long random password>';
GRANT ubos_app TO ubos;
CREATE DATABASE ubos OWNER ubos;
\c ubos
GRANT EXECUTE ON FUNCTION pg_create_restore_point(text) TO ubos;
GRANT EXECUTE ON FUNCTION pg_switch_wal() TO ubos;
SQL
```

In `pg_hba.conf`, allow `ubos` to connect to the database and for replication, from this
host only:

```
host  ubos         ubos  127.0.0.1/32  scram-sha-256
host  replication  ubos  127.0.0.1/32  scram-sha-256
```

Keep `listen_addresses = 'localhost'` and turn on continuous WAL archiving in
`postgresql.conf` (a restart is needed):

```
wal_level = replica
archive_mode = on
archive_command = '/usr/local/bin/ubos-server backup wal-push %p %f --config /etc/ubos/ubos.toml'
archive_timeout = 60
```

`archive_timeout` bounds how much recent work a restore can lose when the database host is
lost (NR-DUR-002). Restart PostgreSQL after the configuration of section 4 exists:
`# systemctl restart postgresql`.

## 4. Keys, certificate and configuration

The root key wraps the tenant keys; the backup key seals the backups and must differ from
it (DSN-NOD-623). Keep a copy of both keys offline: without the backup key no backup can be
read, and without the root key no tenant data can be decrypted.

```
# umask 027
# openssl rand -hex 32 > /etc/ubos/root.key
# openssl rand -hex 32 > /etc/ubos/backup.key
# echo 'host=127.0.0.1 user=ubos dbname=ubos password=<the password>' > /etc/ubos/database.url
```

Install the certificate chain (the certificate of the Server first, then the
intermediates) and its private key, both in PEM:

```
# install -m 0644 fullchain.pem /etc/ubos/tls/fullchain.pem
# install -m 0640 privkey.pem  /etc/ubos/tls/privkey.pem
```

Write the configuration from the production example and give the files to the group of
the service user. No secret file may be accessible to other users: the node refuses to
start otherwise.

```
# cp /usr/local/share/doc/ubos-server/ubos.production.toml.example /etc/ubos/ubos.toml
# chgrp ubos /etc/ubos/*.key /etc/ubos/database.url /etc/ubos/ubos.toml /etc/ubos/tls/*.pem
# chmod 0640 /etc/ubos/*.key /etc/ubos/database.url /etc/ubos/ubos.toml /etc/ubos/tls/privkey.pem
```

Edit `/etc/ubos/ubos.toml`: `server.public_url` (the address people use),
`server.listen`, the tenant and its VAE. The comments of the example name each key;
`ubos-server config-schema` lists them all. Then check it:

```
# ubos-server check-config /etc/ubos/ubos.toml
```

An invalid file is rejected with every error named, and nothing is applied. In the
`production` preset the check also reads the files: the certificate and its key must
belong together, the keys must be 64 hexadecimal digits, the root key must not be the
development key, and the backup key must differ from the root key.

**What the production preset refuses** (exit status 2, every finding named): a missing
`database.url`, `keys.root_kek`, `tls.certificate`, `tls.key`, `backup.dir` or
`backup.key`; `server.access = "open"`; any `[dev]` key (the test clock, connector
fixtures); `server.public_url` or `server.cors_origins` that are not `https`; a metrics
listener or an OTLP endpoint over plain HTTP outside the loopback interface; secret files
accessible to other users; the options `--admin`, `--genesis`, `--memory`, `--access`
and `--preset`; and the development variables `UBOS_ADMIN`, `UBOS_FAULT_AFTER_STEP` and
`UBOS_FAULT_BUK_SIGNATURE` in the environment.

## 5. Bootstrap the first tenant and its administrator

`bootstrap` checks the prerequisites (PostgreSQL version, extensions, clock, root key),
applies the migrations, creates the tenant and its VAE, installs the signed genesis Buks
`system` and `ontology`, writes the bootstrap policy `administrators` — the role `admin`
may do everything; without it nobody could write the first policy — and prints a one-time
administrator invitation, valid for 24 hours. It can run again: an interrupted bootstrap
completes where it stopped. In the `production` preset this command is the only place
where a policy is written without a change set (DSN-NOD-607).

```
ubos$ ubos-server bootstrap --config /etc/ubos/ubos.toml
```

The administrator sets a password through the link it prints, once the service runs
(section 6):

```
$ curl -X POST <link> -H 'content-type: application/json' -d '{"password": "…"}'
```

`ubos-server bootstrap --new-invitation` prints a new link when the first one expired.

## 6. Start the service and the backups

```
# cp systemd/*.service systemd/*.timer /etc/systemd/system/
# systemctl daemon-reload
# systemctl enable --now ubos-server ubos-backup.timer ubos-drill.timer
ubos$ ubos-server backup base --config /etc/ubos/ubos.toml
```

The unit runs the node as `ubos` and lets it listen on port 443. The first base backup
starts the point-in-time window; `ubos-backup.timer` takes one every day and removes what
`backup.retention_days` no longer needs; `ubos-drill.timer` runs a restore drill every
month (section 10). The node creates a named restore point every
`backup.restore_point_minutes`, recording the branch heads of every VAE.

## 7. Check the installation

```
$ curl -s $URL/readyz
$ curl -s -X POST $URL/api/v1/identity/sign-in -H 'content-type: application/json' \
       -H 'ubtp-tenant: acme' -d '{"username": "admin", "password": "…"}'
$ curl -s -H "authorization: Bearer <token>" $URL/api/v1/admin/health
ubos$ ubos-server backup list --config /etc/ubos/ubos.toml
```

`/readyz` answers `ready` with `"preset": "production"` and `"access": "policy"`; `health`
lists the self-checks (clock, certificate, keys, disk, backup age, WAL archive, DVM
verifier, isolation, telemetry). The endpoint speaks TLS 1.3 and nothing weaker
(NR-SEC-004): the second command must fail, the third succeed.

```
$ openssl s_client -connect ubos.example.com:443 -tls1_2 </dev/null
$ openssl s_client -connect ubos.example.com:443 -tls1_3 </dev/null
```

The web client answers at `$URL/app/`.

## 8. Install the `leave` Buk 2.0

A Buk is installed through a change set that a second administrator approves
(maker-checker): the administrator who stages it cannot approve it. The archive
`leave-2.0.0.buk`, the publisher document, the verifier document and the verification
record `leave-2.0.0.verification.json` come from the publisher of the Buk
(`buks/leave/build.sh` writes them to `buks/leave/dist/`).

1. Create the second administrator (as the first, with its token as `$T`):

   ```
   $ curl -s -X POST $URL/api/v1/identity/principals -H "authorization: Bearer $T" \
          -H 'content-type: application/json' -d '{"kind": "human", "name": "Second administrator", "role": "admin"}'
   $ curl -s -X POST $URL/api/v1/identity/principals/<did>/password -H "authorization: Bearer $T" \
          -H 'content-type: application/json' -d '{"username": "checker", "password": "…"}'
   ```

2. Trust the publisher and the verifier of the Buk:

   ```
   $ jq -n --slurpfile d publisher.json '{did: $d[0]}' | curl -s -X POST $URL/api/v1/admin/buks/trust \
          -H "authorization: Bearer $T" -H 'content-type: application/json' -d @-
   $ jq -n --slurpfile d verifier.json '{did: $d[0], role: "verifier"}' | curl -s -X POST $URL/api/v1/admin/buks/trust \
          -H "authorization: Bearer $T" -H 'content-type: application/json' -d @-
   ```

3. Stage the installation; the answer names the change set and the plan (what the
   installation adds):

   ```
   $ jq -n --slurpfile a leave-2.0.0.buk --slurpfile v leave-2.0.0.verification.json \
          '{archive: $a[0], verifications: [$v[0]]}' | curl -s -X POST $URL/api/v1/admin/buks/install \
          -H "authorization: Bearer $T" -H 'content-type: application/json' -d @-
   ```

4. Submit, approve and merge the change set over UBTP: the first administrator submits,
   the second approves (token `$T2`), the first merges. Each call is a handshake and one
   message:

   ```
   $ msg() { jq -n --arg t "$1" --arg a "$2" --arg cs "$3" '[
       {v: "1.0", id: "h", type: "handshake", body: {vae: "acme", versions: ["1.0"], credentials: {kind: "bearer", token: $t}}},
       {v: "1.0", id: "m", type: "mutate", body: {vae: "acme", branch: "main", change_set: {action: $a, id: $cs}}}]'; }
   $ msg $T  submit  <change set> | curl -s -X POST $URL/ubtp/v1 -H 'content-type: application/json' -d @-
   $ msg $T2 approve <change set> | curl -s -X POST $URL/ubtp/v1 -H 'content-type: application/json' -d @-
   $ msg $T  merge   <change set> | curl -s -X POST $URL/ubtp/v1 -H 'content-type: application/json' -d @-
   ```

5. Check: `curl -s -H "authorization: Bearer $T" "$URL/api/v1/admin/buks/item?buk=leave"`
   answers `"status": "installed"`, `"version": "2.0.0"` and who verified the archive.

The people of the organisation are principals with the roles the policies of the Buk
name (`leave.employee`, `leave.hr`), created like the second administrator with that
role; departments, employees, leave years and holidays are data of the VAE, entered in
the web client or over the API (`buks/leave/README.md`;
`verify/scenarios/web/setup.py` loads the sample organisation this way). People then
sign in at `$URL/app/`.

A person who uses several Buks holds a role of each. An administrator gives a principal
several roles when it is created (`"roles": ["leave.employee", "rooms.user"]` in place of
`"role"`) or later, and takes a role away again:

   $ curl -s -X POST $URL/api/v1/identity/principals/<did>/roles -H "authorization: Bearer $T" \
          -H 'content-type: application/json' -d '{"add": ["rooms.user"]}'
   $ curl -s -X POST $URL/api/v1/identity/principals/<did>/roles -H "authorization: Bearer $T" \
          -H 'content-type: application/json' -d '{"remove": ["rooms.user"]}'
   $ curl -s -H "authorization: Bearer $T" $URL/api/v1/identity/principals/<did>/roles

The change is written to the security log and holds from the next request of the
person, who stays signed in. A principal with one role is what it always was.

## 9. Monitoring

The node exports its metrics in the Prometheus text format on the listener
`telemetry.metrics_listen` (`http://127.0.0.1:9464/metrics`; plain HTTP, loopback only).
The package carries, under `monitoring/`:

| File | What it is |
|---|---|
| `metrics-catalogue.md` | every metric with its type, unit, labels and meaning (NR-OBS-002); `ubos-server metrics-catalogue` prints the same catalogue |
| `prometheus.yml` | a Prometheus configuration that scrapes the node and loads the rules |
| `ubos-alerts.yml` | the alert rules; each links to its runbook under the prefix `${RUNBOOK_BASE}` |
| `runbooks.md` | one runbook per alert with diagnosis and remediation (NR-OPER-004) |
| `ubos-dashboard.json` | a Grafana dashboard: state, requests (rate, errors, duration), jobs, database and disk, backups and certificate (FR-OPS-043) |

The monitoring stack of this guide is Prometheus with Alertmanager and Grafana on the
same host:

**The address of the runbooks.** An alert carries a link to its runbook (the annotation
`runbook_url`), and the dashboard a link to the runbooks. Both are written as
`${RUNBOOK_BASE}/runbooks.md` in the package: `RUNBOOK_BASE` is the address under which
you publish `monitoring/runbooks.md` — an `https` prefix without a trailing slash, for
example the documentation site or the repository browser of your operations team, where
the people who receive the alerts can open it. Prometheus does not expand variables in a
rule file, so the prefix is put in when the files are installed:

```
# apt-get install prometheus prometheus-alertmanager grafana
# RUNBOOK_BASE=https://ops.example.com/ubos
# install -d /etc/prometheus/rules
# sed "s|\${RUNBOOK_BASE}|$RUNBOOK_BASE|g" monitoring/ubos-alerts.yml > /etc/prometheus/rules/ubos-alerts.yml
# sed "s|\${RUNBOOK_BASE}|$RUNBOOK_BASE|g" monitoring/ubos-dashboard.json > ubos-dashboard.installed.json
# install -m 0644 monitoring/prometheus.yml /etc/prometheus/prometheus.yml
# promtool check config /etc/prometheus/prometheus.yml
# systemctl restart prometheus
```

The link of the alert `UbosNodeDown` then reads
`https://ops.example.com/ubos/runbooks.md#rb-13`. Without a published copy, the default
is the documentation of the package on the host,
`RUNBOOK_BASE=file:///usr/local/share/doc/ubos-server/monitoring` (section 2 installed it
there); such a link opens on the host only. Repeat the two `sed` commands after an
upgrade that brings new monitoring files, and publish the new `runbooks.md`.

In Grafana, add the Prometheus data source (`http://127.0.0.1:9090`) and import
`ubos-dashboard.installed.json` (Dashboards → New → Import). Traces and logs go to an
OpenTelemetry collector on the host when `telemetry.export = "otlp"`.

`crates/ubos-node/ops/monitoring_check.py --metrics-url http://127.0.0.1:9464/metrics`
compares the catalogue with what the node exports, and checks that every alert rule links
to a runbook and that the dashboard and the rules use catalogue metrics only. With
`--installed-rules /etc/prometheus/rules/ubos-alerts.yml` it also checks the installed
rule file: no `${RUNBOOK_BASE}` is left and every `runbook_url` is an `https` URL that
ends in an anchor of `runbooks.md`.

## 10. Backups and the restore drill

Backups are physical: sealed base backups (`ubos-server backup base`, daily by the timer)
and the continuous WAL archive under `backup.dir`, with named restore points that record
the head of every branch of every VAE (DSN-NOD-620, -623).

A **restore drill** proves that they restore (FR-OPS-023, DSN-NOD-622). One command
creates a restore point, restores the newest base backup and the WAL up to that point
into a new data directory under `backup.dir`, starts a PostgreSQL instance of its own on
it — on the loopback interface and a free port; the serving database is not touched —
compares the head of every branch of every VAE with the recorded one, runs the DVM root
verifier and the index check over the last 1,000 commits, stops the instance and removes
the directory:

```
ubos$ ubos-server drill --config /etc/ubos/ubos.toml
```

It prints `"ok": true` and `"heads_equal": true` and writes a signed report to
`/var/backups/ubos/reports/drill-<time>.json`. The report is signed with an Ed25519 key
derived from the backup key; note the public key once and verify a report against it:

```
ubos$ ubos-server drill --config /etc/ubos/ubos.toml --public-key
ubos$ ubos-server drill --config /etc/ubos/ubos.toml --check /var/backups/ubos/reports/drill-<time>.json --key <public key>
```

`--point NAME` drills an existing restore point, `--work DIR` puts the instance elsewhere
(it needs the space of the database), `--keep` leaves it running to look at it. The
timer `ubos-drill.timer` runs the drill on the first day of every month; a drill that
fails leaves `ubos-drill.service` failed in `systemctl --failed`. Keep the reports for a
year.

**Restore to a point** (the real thing, section 11 uses it): restore into a new data
directory and a new port, verify, then move the service over. As the PostgreSQL user:

```
postgres$ ubos-server backup list --config /etc/ubos/ubos.toml
postgres$ ubos-server restore --config /etc/ubos/ubos.toml --into /var/lib/postgresql/restore \
            --point <name> --port 5433 --hba-from /etc/postgresql/16/main/pg_hba.conf
postgres$ pg_ctl -D /var/lib/postgresql/restore -w start
ubos$ ubos-server verify --config /etc/ubos/ubos.toml --point <name> \
        --database 'host=127.0.0.1 port=5433 user=ubos dbname=ubos password=…'
```

`--time 2026-10-17T09:30:00Z` restores to a time, `--latest` to the end of the archive.
`verify` compares the restored branch heads with those recorded at the point and runs the
DVM root verifier and the index check over the last 1,000 commits of every VAE; its
report is written under `/var/backups/ubos/reports/`. When the WAL archive has a gap, the
restore refuses and names the last consistent point.

## 11. Upgrade, and the return to the earlier version

**Upgrade in place** (FR-OPS-034, DSN-NOD-633). One command, run from the installed
binary:

```
# ubos-server upgrade --config /etc/ubos/ubos.toml --binary ./ubos-server-<new>/bin/ubos-server --service ubos-server
```

Its steps, each written to the report under `/var/backups/ubos/reports/`:

1. the new binary answers `version` and accepts the configuration;
2. a base backup;
3. the service is stopped; a restore point `pre-upgrade-<time>` records the heads of
   every VAE and its WAL segment is pushed to the archive;
4. the storage migrations are applied by the new binary;
5. the new binary is installed (the earlier one is kept beside it as
   `ubos-server.previous`);
6. the heads of every VAE are compared with those of the restore point and the DVM roots
   verified;
7. the service is started and must answer.

The exit status is 0 and the report says `"ok": true` when all seven passed. Section 8
needs no repetition: the Buks and the data are in the database.

**Ownership.** The command runs as root: it stops and starts the service and replaces
the binary. What it writes under `backup.dir` — the base backup, the restore point, the
marker and the report — it gives back to the account that owns `backup.dir` itself
(`ubos:ubos` by section 2), so that the node and the backup timer, which run as `ubos`,
can read, add to and prune the backups afterwards. It does so before the service is
started and again when it ends, also when a step failed; files of other accounts (the
WAL archive, which PostgreSQL writes) are not touched. The output of the command names
the owner and the number of entries changed under `"ownership"`. The installed binary and
`ubos-server.previous` take the owner of the binary they replace (`root`). Run as `ubos`
(without `--service`, on a stopped node) the command changes no ownership. Only when the
command was killed can entries of root be left behind; `--status` and `--clear` work all
the same, and

```
# chown -R --reference=/var/backups/ubos /var/backups/ubos
```

returns them.

**When a step fails** the command stops, prints the failed step and its error, puts the
earlier binary back when the new one was installed, and leaves the marker
`/var/backups/ubos/upgrade.pending.json` (DSN-NOD-635). A node that finds the marker
refuses to start (exit status 3) and names the restore point: a half-upgraded deployment
is never served by mistake. The same holds when the command was killed or the host lost
power between the steps. A failure in step 1 or 2 changed nothing: there is no marker and
the service still runs.

**Return to the earlier version (runbook RB-12).**

1. Read the marker — the versions, the step, the restore point:

   ```
   ubos$ ubos-server upgrade --config /etc/ubos/ubos.toml --status
   ```

   When `ubos-server version` prints the new version (the command was killed after the
   installation), put the earlier binary back:

   ```
   # cp /usr/local/bin/ubos-server.previous /usr/local/bin/ubos-server
   ```

2. Restore the database to the restore point of the marker, in the place of the
   database the failed migration touched (keep that one until the end):

   ```
   # systemctl stop postgresql
   # mv /var/lib/postgresql/16/main /var/lib/postgresql/16/main.failed
   postgres$ ubos-server restore --config /etc/ubos/ubos.toml --into /var/lib/postgresql/16/main \
               --point <pre-upgrade point> --port 5432
   # systemctl start postgresql
   ```

   PostgreSQL replays the archive up to the point and opens for writes
   (`SELECT pg_is_in_recovery();` answers `f`).

3. Verify the restored database against the heads recorded at the point:

   ```
   ubos$ ubos-server verify --config /etc/ubos/ubos.toml --point <pre-upgrade point>
   ```

   It must print `"ok": true` and `"heads_equal": true`.

4. Remove the recovery settings the restore wrote — they end the file — and start
   PostgreSQL again, with WAL archiving on:

   ```
   # systemctl stop postgresql
   # sed -i '/^# restore prepared by ubos-server/,$d' /var/lib/postgresql/16/main/postgresql.auto.conf
   # rm -rf /var/lib/postgresql/16/main.wal
   # systemctl start postgresql
   ```

5. Clear the marker, start the earlier version, and take a base backup (the restored
   database is on a new timeline):

   ```
   ubos$ ubos-server upgrade --config /etc/ubos/ubos.toml --clear
   # systemctl start ubos-server
   ubos$ ubos-server backup base --config /etc/ubos/ubos.toml
   ```

6. Check as in section 7, then remove `/var/lib/postgresql/16/main.failed`.

No commit is lost: the node was stopped before the restore point was taken, so the point
holds everything the earlier version had committed.

## 12. Operations

**Configuration.** Edit `/etc/ubos/ubos.toml`, check it, then `systemctl reload ubos-server`
(SIGHUP). Reloadable keys apply at once; the others report "restart required". Every
applied version is recorded with its hash, author and diff
(`GET /api/v1/admin/config/versions`).

**Certificate renewal.** Install the new chain and key under `/etc/ubos/tls/` and
`systemctl reload ubos-server`: the node reads them again and serves them from the next
connection on. When the files are not a certificate and its key, the certificate in use
stays. The self-check `certificate` warns 30 days before the expiry, the alert
`UbosCertificateExpiry` 14 days before (runbook RB-18).

**Diagnostics.** `POST /api/v1/admin/diagnostics` returns a bundle of versions, configuration
(references only), health, metrics, recent spans and logs and database metadata, without
business data. When the node does not start: `ubos-server diagnostics --config
/etc/ubos/ubos.toml --out bundle.json`.

**Command line.** `ubos-server --help` prints the commands and their options and ends;
`ubos-server --version` prints the version. A command or an option the Server does not
know, and an option without its value, end with status 2 and start nothing.

**Runbooks.** `monitoring/runbooks.md` holds the runbook of every alert.

## 13. Firewall and network

| Port | Listener | Who may reach it |
|---|---|---|
| 443/tcp (`server.listen`) | the endpoint: UBTP, REST, the web client; TLS 1.3 | the people and clients of the organisation |
| 9464/tcp (`telemetry.metrics_listen`) | metrics, plain HTTP | this host only (the listener binds to 127.0.0.1) |
| 5432/tcp | PostgreSQL | this host only (`listen_addresses = 'localhost'`) |
| 9090, 9093, 3000/tcp | Prometheus, Alertmanager, Grafana | operators, through the management network or an SSH tunnel |

Open only 443 to the network of the users, for example with `ufw`:

```
# ufw default deny incoming
# ufw allow 22/tcp
# ufw allow 443/tcp
# ufw enable
```

The node makes no outbound connection of its own except to the endpoints the installed
Buks name (connectors) and, when configured, to the OTLP collector. HTTP on port 80 is
not served; when people type the name without `https://`, redirect at the DNS or load
balancer of the organisation, not on this host.

## 14. Containers and Kubernetes

These run the `server` preset behind a TLS-terminating ingress; the `production` preset
of this guide is for the host installation.

**OCI image.** From the repository root:
`docker build -f crates/ubos-node/packaging/Dockerfile -t ubos-server .` The image is based on
PostgreSQL 16's, so it carries `pg_basebackup` and `tar`, and the same image can run the
database with the UBOS `archive_command`.

**Docker Compose.** `crates/ubos-node/packaging/compose.yaml` runs PostgreSQL with WAL
archiving, the bootstrap, the Server and a daily base backup. Its header lists the secrets
to create. The invitation link is in `docker compose logs bootstrap`.

**Helm.** `crates/ubos-node/packaging/helm/ubos-server` deploys one replica against an
existing PostgreSQL prepared as in section 3, with a Secret `ubos-keys` holding `root.key`,
`backup.key` and `database.url`, a volume for backups and a daily backup CronJob. The WAL
archiving runs on the PostgreSQL side, which needs the `ubos-server` binary and the backup
volume.

## 15. Troubleshooting

| Symptom | Cause and fix |
|---|---|
| the node exits with status 2 and "does not start with an insecure configuration" | every finding is listed below the message: fix each (section 4), check with `ubos-server check-config` |
| the node exits with status 3 and "an upgrade … did not complete" | section 11, "Return to the earlier version" |
| `tls: …/fullchain.pem and …/privkey.pem: …` (the two files are named together, e.g. `KeyMismatch`) | `fullchain.pem` and `privkey.pem` are from different requests; the certificate of the Server must be the first in the chain |
| a browser reports a protocol error | the client offers TLS 1.2 or older only; the endpoint speaks TLS 1.3 |
| `bootstrap` stops at `extensions` | `btree_gist` is missing: install the PostgreSQL contrib package |
| `permission denied to set role "ubos_app"` | `GRANT ubos_app TO ubos;` (section 3) |
| a signed-in administrator is refused everything (`IAM.DENIED`) | the VAE has no policy: run `ubos-server bootstrap` (section 5), which writes `administrators` |
| self-check `wal archive` is `error` | PostgreSQL cannot run `archive_command`: check that `postgres` is in the `ubos` group and see the PostgreSQL log (runbook RB-17) |
| `backup point` fails with `permission denied for function pg_create_restore_point` | in the `ubos` database: `GRANT EXECUTE ON FUNCTION pg_create_restore_point(text) TO ubos;` |
| `drill` stops with "did not reach the archive" | the WAL archive does not work, or `pg_switch_wal` is not granted (section 3) |
| `drill` stops with "pg_ctl … not found" | the PostgreSQL server binaries are not on this host: pass `--pg-bin DIR` |
| `restore` refuses with `wal_chain_broken` | a WAL segment is missing from the archive: restore to the named `last_consistent` point |
| `/readyz` reports `degraded` with `read_only` | the database refuses writes (read-only or in recovery); reads keep working and writes return when it recovers (runbook RB-14) |

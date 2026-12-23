# Runbooks of the UBOS Server (single node)

One runbook per alert of `ubos-alerts.yml` (FR-OPS-043, NR-OPER-004; PH-3 step 6, DEC-124),
each with the diagnosis and the remediation. The numbers are those of the operations
chapter of the specification (UBS-SYS-NOD-07 §3). Commands that start with `#` run as
root, `ubos$` as the service user; `<token>` is the token of an administrator
(`POST /api/v1/identity/sign-in`), `$URL` the address of the Server
(`server.public_url`).

The alert rules link here as `${RUNBOOK_BASE}/runbooks.md#rb-NN`, and the dashboard as
`${RUNBOOK_BASE}/runbooks.md`: publish this file where the people who receive the alerts
can open it, and put its `https` address in when the rule file and the dashboard are
installed (installation guide, section 9; DEC-125). The anchors `rb-NN` below are what the
links end in; keep them when the file is converted to another format.

Three commands answer most first questions:

```
# systemctl status ubos-server; journalctl -u ubos-server -n 100
$ curl -s $URL/readyz
$ curl -s -H "authorization: Bearer <token>" $URL/api/v1/admin/health
```

When the node does not start, `ubos-server diagnostics --config /etc/ubos/ubos.toml --out
bundle.json` writes a bundle without business data to attach to a support request.

<a id="rb-04"></a>
## RB-04 — Outbox backlog

Alerts: `UbosOutboxBacklog`, `UbosEffectsPaused`.

**Diagnosis**

1. `curl -s $URL/readyz`: `modes` shows whether the release of effects is paused and why
   (`effects_paused_reason`). The node enters this mode by itself when it cannot release
   effects, and leaves it by itself.
2. `ubos_release_failures` above 0 means the releaser reaches the database but its rounds
   fail: read the errors in the journal (`journalctl -u ubos-server | grep -i outbox`).
3. `ubos_outbox_unreleased` growing with `ubos_release_failures` at 0 means effects are
   produced faster than released: look at the request rate on the dashboard.

**Remediation**

1. When a job queue was paused by an operator, resume it
   (`GET /api/v1/admin/queues`, `POST /api/v1/admin/queues/{name}/resume`).
2. When an endpoint an effect is sent to fails, fix the endpoint or its connector
   configuration; the releaser retries by itself.
3. When the rounds fail for the database, follow RB-14.

<a id="rb-05"></a>
## RB-05 — Job poison

Alert: `UbosJobPoison`.

**Diagnosis**

1. List the jobs set aside: `GET /api/v1/admin/jobs?state=poison` names each with its
   kind, its target and the error of its last attempt.
2. The same error on every job of a kind points at the logic or the configuration of
   that kind; one job alone points at its data.

**Remediation**

1. Correct the cause (the data of the target, the configuration, or a fixed version of
   the Buk the job belongs to).
2. Queue the job again: `POST /api/v1/admin/jobs/{id}/retry`. A job that must not run any
   more is left in the state `poison`; it is not retried by itself.

<a id="rb-06"></a>
## RB-06 — Clock skew

Alert: `UbosClockSkew`.

**Diagnosis**

1. The self-check `clock` in `GET /api/v1/admin/health` names the difference between the
   clock of the node and the clock of the database.
2. `timedatectl status` on the host of the Server and on the host of PostgreSQL: is the
   clock synchronised?

**Remediation**

1. Restore time synchronisation (`systemctl restart systemd-timesyncd` or the NTP service
   in use) on the host that drifted.
2. The self-check returns to `ok` at its next run (`selfcheck.interval_secs`); commits
   refused with `NOD.CLOCK_SKEW` succeed again.

<a id="rb-07"></a>
## RB-07 — Key service outage

Alert: `UbosKeyService`.

**Diagnosis**

1. The self-check `keys` names the reference that does not resolve (`keys.root_kek`).
2. For a `file:` reference: does the file exist and can the service user read it
   (`ls -l /etc/ubos/root.key`)? For a `kms:` reference: is the key service reachable?

**Remediation**

1. Restore the file from the offline copy of the root key, owner `root:ubos`, mode 0640;
   or restore the key service.
2. Never replace the root key by a new one: the tenant keys are wrapped with it, and
   without it no tenant data can be decrypted.
3. `systemctl restart ubos-server` when the node had stopped.

<a id="rb-11"></a>
## RB-11 — Verifier finding

Alert: `UbosVerifierFinding`.

**Diagnosis**

1. The self-check `dvm verifier` names the VAE, the branch and the commit whose root does
   not verify.
2. `ubos$ ubos-server verify --config /etc/ubos/ubos.toml --last 1000` repeats the check
   over the last 1,000 commits of every VAE and the index check, and writes a report under
   `backup.dir/reports/`.

**Remediation**

1. A finding means stored data differ from what was committed: stop writes
   (`systemctl stop ubos-server`) and keep the database as it is for the analysis.
2. Restore to the newest restore point before the finding (section 11 of the
   installation guide, from its step 2) and verify the restored instance before it
   serves.
3. Report the finding to the maintainers with the report of `verify` and a diagnostic
   bundle.

<a id="rb-12"></a>
## RB-12 — Upgrade rollback

No alert: the upgrade command reports the failure, and a node that finds the marker of an
upgrade that did not complete refuses to start (exit status 3).

**Diagnosis**

1. `ubos$ ubos-server upgrade --config /etc/ubos/ubos.toml --status` prints the marker:
   the versions, the step the upgrade was in, its error and the restore point taken
   after the node was stopped.
2. The report of the upgrade is under `backup.dir/reports/`.

**Remediation**

The steps are in section 11 of the installation guide ("Return to the earlier version"):
put the earlier binary back, restore the database to the restore point of the marker,
verify the heads, clear the marker, start the earlier version.

<a id="rb-13"></a>
## RB-13 — The node is down or not ready

Alerts: `UbosNodeDown`, `UbosNotReady`, `UbosRestartLoop`.

**Diagnosis**

1. `systemctl status ubos-server` and `journalctl -u ubos-server -n 100`: the node names
   why it stopped. Exit status 2 is a configuration it refuses (every finding is listed);
   exit status 3 is an upgrade that did not complete (RB-12).
2. `curl -s $URL/readyz`: `checks` shows which of the database and the key service does
   not answer.
3. `systemctl status postgresql`: is the database up, and does it accept connections
   (`pg_isready`)?

**Remediation**

1. A refused configuration: correct `/etc/ubos/ubos.toml`, check it with
   `ubos-server check-config /etc/ubos/ubos.toml`, then `systemctl start ubos-server`.
2. The database is down: start it; the node reconnects by itself and `ubos_ready`
   returns to 1.
3. The key service does not answer: RB-07.
4. A restart loop without a clear message: write a diagnostic bundle (above) before
   changing anything.

<a id="rb-14"></a>
## RB-14 — The database refuses writes

Alert: `UbosReadOnly`.

**Diagnosis**

1. `curl -s $URL/readyz`: `modes.read_only_reason` names what the database answered.
2. In PostgreSQL: `SELECT pg_is_in_recovery();` (a restored instance that was not
   promoted), `SHOW default_transaction_read_only;`, and the PostgreSQL log for a full
   disk (`No space left on device`).

**Remediation**

1. A full disk: RB-19, then restart PostgreSQL if it stopped.
2. An instance in recovery: finish the restore (installation guide, section 11) or point
   `database.url` at the serving instance.
3. Reads keep working in the meantime; the node leaves the read-only mode by itself when
   a write succeeds again.

<a id="rb-15"></a>
## RB-15 — Error rate

Alert: `UbosErrorRate`.

**Diagnosis**

1. On the dashboard, "Errors at the edge" shows which message types fail.
2. The journal carries one line per failed request with its error code and trace id
   (`journalctl -u ubos-server | grep '"level":"error"'`); `IAM.*` codes are refused
   requests of clients, `NOD.*` codes are the node's own.
3. `GET /api/v1/admin/health` for a failing self-check.

**Remediation**

1. `NOD.STORAGE_UNAVAILABLE`: the database — RB-13 or RB-14.
2. `IAM.DENIED` in bulk from one client: a client with an expired credential or a policy
   change; check the last change set that touched the policies.
3. Errors that began with an upgrade: read the upgrade report; return to the earlier
   version by RB-12 when the new one does not serve.

<a id="rb-16"></a>
## RB-16 — Slow requests and saturation

Alerts: `UbosSlowRequests`, `UbosDatabaseConnections`.

**Diagnosis**

1. On the dashboard: which span names are slow, at the edge and in the kernel; the
   request rate; the database connections against their limit.
2. In PostgreSQL: `SELECT state, count(*) FROM pg_stat_activity GROUP BY 1;` and the
   longest running statements (`ORDER BY query_start`).
3. On the host: CPU, memory and disk latency (`vmstat 5`, `iostat -x 5`).

**Remediation**

1. A burst of one client: lower `limits.requests_per_second` (reloadable with
   `systemctl reload ubos-server`).
2. Connections at the limit: raise `max_connections` in PostgreSQL (a restart) when the
   host has the memory for it, or find the client that holds them.
3. A host below the minimum of the installation guide (4 vCPU, 16 GB RAM, SSD): give it
   the resources; a single node scales vertically (HA is PH-4).

<a id="rb-17"></a>
## RB-17 — Backup overdue or WAL archive lagging

Alerts: `UbosBackupOverdue`, `UbosWalArchiveLag`.

**Diagnosis**

1. `ubos$ ubos-server backup list --config /etc/ubos/ubos.toml`: the base backups, the
   restore points and the newest archived WAL segment.
2. `systemctl status ubos-backup.timer ubos-backup.service` and `journalctl -u
   ubos-backup`: did the daily backup run, and with what error?
3. In PostgreSQL: `SELECT last_archived_wal, last_failed_wal, last_failed_time FROM
   pg_stat_archiver;` and the PostgreSQL log for the output of `archive_command`.
4. Free space on the backup file system (`df -h /var/backups/ubos`).

**Remediation**

1. The archive command fails for permissions: the `postgres` user must be in the group
   `ubos` and able to read `/etc/ubos/ubos.toml` and write `/var/backups/ubos`.
2. The backup file system is full or not mounted: RB-19; PostgreSQL keeps the WAL it
   could not archive and pushes it when the archive works again.
3. Take a base backup now: `ubos$ ubos-server backup base --config /etc/ubos/ubos.toml`.
4. Run a restore drill afterwards (`ubos-server drill`) to confirm the backups restore.

<a id="rb-18"></a>
## RB-18 — Certificate expiry

Alert: `UbosCertificateExpiry`.

**Diagnosis**

1. `openssl x509 -in /etc/ubos/tls/fullchain.pem -noout -enddate -subject`.
2. Did the renewal of the certificate authority client (ACME) run, and did its hook copy
   the new files to `/etc/ubos/tls/`?

**Remediation**

1. Renew the certificate; install the chain as `tls.certificate` and the key as
   `tls.key` (owner `root:ubos`, the key with mode 0640).
2. `systemctl reload ubos-server`: the node reads the certificate and the key again and
   serves them from the next connection on. When the files are not a certificate and its
   key, the certificate in use stays and the journal says why.
3. Check: `openssl s_client -connect <host>:443 -tls1_3 </dev/null | openssl x509 -noout
   -enddate`.

<a id="rb-19"></a>
## RB-19 — Disk space

Alert: `UbosDiskSpace`.

**Diagnosis**

1. `df -h` for the file systems of the PostgreSQL data directory and of `backup.dir`
   (`ubos_disk_free_bytes{path=…}`).
2. `du -sh /var/backups/ubos/*`: base backups, WAL archive, reports; leftovers of a
   restore or a drill (`drill-*`, `restore*`) that were kept.
3. In the data directory, a growing `pg_wal` means the archive does not work (RB-17).

**Remediation**

1. Remove kept restore directories that are no longer needed.
2. Lower `backup.retention_days` only with the owner of the data: it bounds how far back
   a restore can go (NR-DUR-004). The daily backup removes what the retention no longer
   needs.
3. Enlarge the file system. Never delete files of `pg_wal` or of the WAL archive by
   hand: a gap makes every later point unrestorable.

<a id="rb-20"></a>
## RB-20 — Tenant-isolation defect

Alert: `UbosIsolationDefect`.

**Diagnosis**

1. The self-check `isolation` and the journal name the statement the storage guard
   refused and the tenants involved; the request was not served.
2. Note the version of the Server and the time: a defect is a fault of the Server, not
   of its configuration.

**Remediation**

1. Treat it as a security incident: write a diagnostic bundle, keep the journal, and
   report it to the maintainers with the bundle.
2. When the defect began with an upgrade, return to the earlier version by RB-12.
3. Review the security log for the tenants named
   (`GET /api/v1/identity/security-log`).

<a id="rb-21"></a>
## RB-21 — Telemetry loss

Alert: `UbosTelemetryLoss`.

**Diagnosis**

1. The self-check `telemetry export` names the last export error.
2. Is the collector of `telemetry.otlp_endpoint` up and reachable from the host?

**Remediation**

1. Restore the collector; the exporter retries by itself. Spans dropped in the meantime
   are lost; requests were served without them.
2. When no collector is wanted, set `telemetry.export = "stderr"` or `"none"` and reload.

# Metrics catalogue of the UBOS Server (single node)

The metrics a UBOS Server exports in the Prometheus text format at `GET /metrics` of the
listener `telemetry.metrics_listen` (NR-OBS-002, DSN-NOD-617; PH-3 step 6, DEC-124). The
listener speaks plain HTTP and belongs on the loopback interface, where the Prometheus of
the host scrapes it (`prometheus.yml`); the `production` preset refuses another address.

The catalogue is part of the binary: `ubos-server metrics-catalogue` prints it as JSON, and
`crates/ubos-node/ops/monitoring_check.py` compares this table, the binary, the metrics a
running node exports, the dashboard (`ubos-dashboard.json`) and the alert rules
(`ubos-alerts.yml`). A metric is added to the binary and to this table together. The
check also substitutes the prefix `${RUNBOOK_BASE}` of the runbook links with an `https`
address and requires that every link then ends in an existing anchor of `runbooks.md`
(DEC-125).

The names carry no tenant and no business value: labels are span names, job states, check
names and paths of the configuration. The request metrics follow the RED method (rate,
errors, duration) per span name; the resource metrics follow the USE method (utilisation,
saturation, errors). A counter starts at 0 when the process starts.

| Metric | Type | Unit | Labels | Signal | Meaning |
|---|---|---|---|---|---|
| `ubos_build_info` | gauge | 1 | `version`, `preset`, `access` | state | Always 1; the labels carry the version of the Server, its preset and where grants come from |
| `ubos_process_start_time_seconds` | gauge | seconds | — | state | Unix time at which the process started |
| `ubos_ready` | gauge | 1 | — | state | 1 when the node is ready (database and keys answer), 0 otherwise |
| `ubos_read_only` | gauge | 1 | — | state | 1 while the node is in read-only mode (the database refuses writes) |
| `ubos_effects_paused` | gauge | 1 | — | state | 1 while the release of effects is paused |
| `ubos_requests_total` | counter | 1 | `span` | RED rate | Requests and operations finished, by span name: ubtp.<message type> and rest.<message type> at the edge, dvm.<operation> in the kernel, job.<kind> for jobs (rate) |
| `ubos_request_errors_total` | counter | 1 | `span` | RED errors | Requests and operations that ended with an error, by span name (errors) |
| `ubos_request_duration_seconds_total` | counter | seconds | `span` | RED duration | Summed duration of the requests and operations, by span name (duration: divide its rate by the rate of ubos_requests_total) |
| `ubos_sessions` | gauge | 1 | — | USE utilisation | Open UBTP sessions |
| `ubos_vaes_open` | gauge | 1 | — | USE utilisation | VAEs the node has open |
| `ubos_jobs` | gauge | 1 | `state` | USE saturation | Jobs in the queue of the database by state: queued, running, done, failed, poison |
| `ubos_outbox_unreleased` | gauge | 1 | — | USE saturation | Effects committed and not yet released from the outbox |
| `ubos_release_failures` | gauge | 1 | — | USE errors | Consecutive failed rounds of the outbox releaser (0 when it works) |
| `ubos_database_size_bytes` | gauge | bytes | — | USE utilisation | Size of the node's database |
| `ubos_database_connections` | gauge | 1 | — | USE utilisation | Connections to the node's database |
| `ubos_database_connections_max` | gauge | 1 | — | USE utilisation | The connection limit of the database server (max_connections) |
| `ubos_disk_free_bytes` | gauge | bytes | `path` | USE utilisation | Free space of the file system of the working directory (.) and of backup.dir |
| `ubos_selfcheck_status` | gauge | 1 | `check` | state | Result of the last run of a self-check: 0 ok, 1 warning, 2 error (clock, certificate, keys, disk, backup age, wal archive, dvm verifier, isolation, telemetry export) |
| `ubos_backup_base_age_seconds` | gauge | seconds | — | state | Age of the newest base backup; absent until the first one exists |
| `ubos_backup_wal_age_seconds` | gauge | seconds | — | state | Age of the newest archived WAL segment; absent until the first one exists |
| `ubos_tls_certificate_not_after_seconds` | gauge | seconds | — | state | Unix time at which the certificate of the endpoint expires; absent without a certificate |
| `ubos_isolation_defects_total` | counter | 1 | — | state | Tenant-isolation defects detected by the storage guard (must stay 0) |
| `ubos_telemetry_spans_dropped_total` | counter | 1 | — | state | Spans dropped because the export queue was full |
| `ubos_telemetry_export_errors_total` | counter | 1 | — | state | Failed exports to the OTLP collector |

## Span names

`ubos_requests_total`, `ubos_request_errors_total` and `ubos_request_duration_seconds_total`
are counted from the spans of DSN-NOD-610; the label `span` is the span name:

| Prefix | What it counts |
|---|---|
| `ubtp.<message type>` | a UBTP message at the edge (`ubtp.handshake`, `ubtp.query`, `ubtp.mutate`, …) |
| `rest.<message type>` | a request of the REST facade and of the routes of the Web UI |
| `dvm.<operation>` | an operation of the kernel (`dvm.commit`, `dvm.query`, `dvm.port`, …) |
| `job.<kind>` | a run of a job |

The mean duration of a span name over a window is
`rate(ubos_request_duration_seconds_total[5m]) / rate(ubos_requests_total[5m])`.

## Metrics that can be absent

`ubos_backup_base_age_seconds` and `ubos_backup_wal_age_seconds` have no sample until the
first base backup and the first archived WAL segment exist, and
`ubos_tls_certificate_not_after_seconds` has none without a certificate; the alert rule
`UbosBackupOverdue` treats an absent base backup as overdue. The metrics read from the
database (`ubos_jobs`, `ubos_outbox_unreleased`, `ubos_database_*`) have no sample while the
database does not answer; `ubos_ready` is 0 then.

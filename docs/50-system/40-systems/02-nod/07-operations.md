---
id: UBS-SYS-NOD-07
title: UBOS Node — Operations
status: draft
phase: PH-1
depends_on: [UBS-SYS-NOD-04, UBS-SYS-NOD-06, UBS-ARC-03]
---

# UBOS Node — Operations

## 1. Deployment

| Topology (UBS-ARC-03) | Node layout | Minimum resources |
|---|---|---|
| Server single | 1 node process; PostgreSQL 16+ on same or separate host | 4 vCPU, 16 GB RAM, SSD with ≥ 3,000 IOPS (ENV-REF-SMALL) |
| Server HA | ≥ 3 nodes behind a load balancer across 2+ zones; PostgreSQL primary + synchronous standby + async DR replica; runtime store cluster; object store with versioning | per node 8 vCPU, 32 GB (ENV-REF-SERVER) |
| Cell | ≥ 6 nodes; clustered PostgreSQL; OpenSearch; tiered object store; CTL agent | per ENV-REF-CELL |
| Box | desktop or mobile app; headless for development | 2 cores, 4 GB RAM |
| Worker | stateless containers in the customer's network | per job profile |

Network zones follow UBS-ARC-03 §1: the admin endpoint listens only in the management zone,
and all egress passes the allow-list proxy.

## 2. Scaling

| Dimension | Mechanism | Limit indicator |
|---|---|---|
| requests | add application nodes (stateless) | CPU > 70%, p95 latency |
| commits on one branch | group commit, leader lease for hot branches | sequencer queue depth |
| total commits | database vertical scaling; tenant sharding across Cells | WAL rate, IOPS |
| subscriptions | node count; pub/sub fan-out | send queue saturation |
| search | OpenSearch shards | indexing lag |
| jobs | job workers per node; worker role | queue age |

## 3. Runbooks (NR-OPER-004)

| Runbook | Trigger | Steps (summary) |
|---|---|---|
| RB-01 database failover | primary lost | confirm standby promotion; check nodes reconnected; verify last commits; check outbox resumed |
| RB-02 runtime store loss | store unavailable | confirm degraded mode; sweeper active; restore store; verify caches reset |
| RB-03 object store degradation | blob errors | switch to read-only for uploads; confirm reads of inline content; restore; run `verify chunks` |
| RB-04 outbox backlog | backlog age alert | check dead letters and failing endpoints; scale releasers; pause offending subscriptions |
| RB-05 job poison | poison alert | inspect error signature; fix handler or data; retry dead jobs |
| RB-06 clock skew | `NOD.CLOCK_SKEW` alerts | fix NTP; confirm commits resume |
| RB-07 key service outage | `IAM.KEY_UNAVAILABLE` | restore key service; monitor cache expiry window |
| RB-08 security incident: credential leak | leaked credential reported | revoke credential; review security log; rotate related secrets |
| RB-09 tenant restore to point in time | customer request with approval | restore into a staging VAE; verify; swap or export selected data |
| RB-10 DR region failover | region loss | promote DR replica; restore object store replica; repoint DNS; verify |
| RB-11 index corruption | verifier alert | `ubos-node rebuild index` for affected tenant |
| RB-12 upgrade rollback | failed health after upgrade | automatic rollback; if schema contracted, restore procedure |
| RB-13 node down or not ready | scrape fails, `ubos_ready` 0, restart loop | read the exit status and the journal (2: refused configuration, 3: incomplete upgrade); check database and key service |
| RB-14 database refuses writes | `ubos_read_only` 1 | read `read_only_reason`; free disk, finish a restore or repoint the database; reads keep working |
| RB-15 error rate | more than 5% errors at the edge | find the failing message types and error codes; storage, policy change or a faulty upgrade |
| RB-16 slow requests and saturation | mean duration above 1 s, connections above 80% | find the slow spans; rate limit, connection limit, host resources |
| RB-17 backup overdue or WAL archive lagging | base backup older than 26 h, no WAL archived for 5 min | check the backup timer and `archive_command`; take a base backup; run a drill |
| RB-18 certificate expiry | less than 14 days left | renew, install, reload (DSN-NOD-608) |
| RB-19 disk space | less than 5 GB free on data or backup file system | remove kept restore directories; enlarge; never delete WAL by hand |
| RB-20 tenant-isolation defect | storage guard reported a defect | security incident: bundle, report, return to the earlier version when it began with an upgrade |
| RB-21 telemetry loss | spans dropped or export failing | restore the collector or turn the export off |

- **Phase note:** PH-3 step 6, part 6a (DEC-124): for the single-node production deployment the runbooks RB-04 … RB-07, RB-11 and RB-13 … RB-21 are written out with diagnosis and remediation in `crates/ubos-node/packaging/monitoring/runbooks.md`, one per alert rule of `ubos-alerts.yml`; RB-12 for the single node is the return to the earlier version of DSN-NOD-635, written out in the installation guide (`crates/ubos-node/packaging/INSTALL.md`, section 11). RB-13 … RB-21 are added by this step.
- **Phase note:** DEC-125 (PH-3 step 6, part 6d): the link of an alert rule to its runbook (`runbook_url`) and the link of the dashboard are `${RUNBOOK_BASE}/runbooks.md#rb-NN`; `RUNBOOK_BASE` is the `https` address under which the operator publishes the runbooks, substituted when the rule file and the dashboard are installed (installation guide, section 9), with the documentation of the package on the host as the default. `crates/ubos-node/ops/monitoring_check.py` checks that every link, with an `https` prefix substituted, ends in an existing runbook anchor.

## 4. Monitoring

Standard dashboards: edge (connections, rates, errors), DVM (commit latency by step,
conflicts), outbox and jobs (backlog age, dead letters), storage (database, object store),
security (auth failures, revocations), sync (device lag), capacity per tenant.

Key alerts:

| Alert | Condition |
|---|---|
| commit latency SLO burn | NR-PERF-002 burn rate over 2× for 1 h |
| outbox backlog | oldest ready row older than 5 min |
| dead letters | any new dead letter for a critical subscription |
| verifier finding | any |
| backup age | last successful base backup older than 26 h or WAL lag over 5 min |
| certificate expiry | under 14 days |
| security log chain break | any |

**Single-node Server (PH-3 step 6, part 6a, DEC-124).** The metrics are those of the
catalogue compiled into the binary (DSN-NOD-617; `metrics-catalogue.md`), scraped by a
Prometheus on the host from the loopback listener. One dashboard (`ubos-dashboard.json`)
shows state, requests (rate, errors, duration), jobs and effects, database and disk,
backups, certificate and integrity. The alert rules (`ubos-alerts.yml`) are:

| Alert | Condition | Runbook |
|---|---|---|
| UbosNodeDown, UbosNotReady, UbosRestartLoop | scrape fails 2 min; `ubos_ready` 0 for 2 min; more than 2 restarts in 15 min | RB-13 |
| UbosReadOnly | read-only mode for 2 min | RB-14 |
| UbosErrorRate | more than 5% of the requests at the edge fail over 10 min | RB-15 |
| UbosSlowRequests, UbosDatabaseConnections | mean duration at the edge above 1 s over 10 min; connections above 80% of the limit | RB-16 |
| UbosOutboxBacklog, UbosEffectsPaused | unreleased effects with a failing releaser; effects paused for 30 min | RB-04 |
| UbosJobPoison | a job in the state poison | RB-05 |
| UbosClockSkew | self-check `clock` in error | RB-06 |
| UbosKeyService | self-check `keys` in error | RB-07 |
| UbosVerifierFinding | self-check `dvm verifier` in error | RB-11 |
| UbosBackupOverdue, UbosWalArchiveLag | base backup older than 26 h or none; no WAL archived for 5 min | RB-17 |
| UbosCertificateExpiry | under 14 days | RB-18 |
| UbosDiskSpace | under 5 GB free | RB-19 |
| UbosIsolationDefect | any | RB-20 |
| UbosTelemetryLoss | spans dropped or export errors over 15 min | RB-21 |

The SLO burn alert of the table above (NR-OBS-004) follows in PH-4.

## 5. Backup schedule (defaults)

| Item | Frequency | Retention |
|---|---|---|
| PostgreSQL base backup | daily | 35 days (NR-DUR-004) |
| WAL archive | continuous | 35 days |
| object store versions | continuous (bucket versioning) | 35 days for non-WORM; WORM per retention |
| key service backup | daily with tombstones | per key-service policy |
| configuration versions | every change | permanent |
| restore drill | monthly (single node: `ubos-drill.timer`, DSN-NOD-622; HA) | signed report retained 1 year |

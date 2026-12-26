# Container dry run of the PH-3 acceptance kit — not acceptance evidence

These files were written by `verify/acceptance/ph3/dry_run.py` in a cloud container on
2026-12-24T17:32:00Z (PH-3 step 8a, DEC-131 item 1). They show that the kit works. **They are not
evidence for EXIT-3-21 or EXIT-3-22**: the host is simulated (a directory tree, a
PostgreSQL 16 cluster of its own, a certificate of a test authority, a stand-in for
`systemctl`, Prometheus and Alertmanager started for the run, a TLS scan from the same
machine), the build is a debug build, and no person took part — the steps of people were
made through the API. Every report carries `"simulated"` and `"acceptance_evidence": false`,
and is signed with a key made for the run.

Result of the run: pass (37 of 37 checks of `summary.json`).

| Report | Checks | Result |
|---|---|---|
| `demo/full-year-demo-20261224T172632Z.json` | 9 of 9 | pass |
| `demo/scn-607-instance-20261224T173156Z.json` | 5 of 5 | pass |
| `host/check-host-after-install-20261224T172212Z.json` | 29 of 29 | pass |
| `host/drill-20261224T172235Z.json` | 7 of 7 | pass |
| `host/monitoring-20261224T172355Z.json` | 9 of 9 | pass |
| `host/tls-scan-import-20261224T172631Z.json` | 4 of 4 | pass |
| `host/upgrade-20261224T172331Z.json` | 7 of 7 | pass |
| `host/verify-install-20261224T172212Z.json` | 15 of 15 | pass |
| `people/scn-608-upgrade-20261224T172301Z.json` | 12 of 12 | pass |

The other files are the evidence files those reports name (the node's own restore-drill and
upgrade reports, the report and the output of the demonstration, the monitoring check).
The evidence of the acceptance itself goes to `../host/`, `../people/` and `../demo/`.

## The security procedure VER-SEC-2950 (run of its own)

Written by `dry_run.py --only security` on 2026-12-26T07:23:21Z (DEC-132 item 3; run again after the fix
of finding SEC-2950-1, DEC-133, whose absence the report checks, and after the fix of
finding K-1 of the checklist rehearsal, DEC-135: the run withdraws the pending changes it
made and checks that those that wait after it are those that waited before): a simulated
host of its own, the administrator's set-up, two requests under 1.1, the upgrade to `leave` 2.0,
then `sec_2950.py`. Like everything here it is a rehearsal and **not acceptance
evidence**; the files above are those of the last whole run and were not made again.

Result: pass (25 of 25 checks of `summary-security.json`).

| Report | Checks | Result |
|---|---|---|
| `security/sec-2950-20261226T072318Z.json` | 21 of 21 | pass |

`security/*.md` is the same report for reading.

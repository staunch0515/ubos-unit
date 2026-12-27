# Container dry run of the PH-4 acceptance kit — not acceptance evidence

These files were written by `verify/acceptance/ph4/dry_run.py` in a cloud container on
2026-12-27T22:30:17Z (PH-4 step 5, DEC-137). They show that the kit works. **They are not evidence for
EXIT-4-11 or EXIT-4-20**: the host is simulated (a directory tree, a PostgreSQL 16 cluster
of its own, a certificate of a test authority, a stand-in for `systemctl`), the builds are
debug builds, the deployment "of PH-3" was made minutes before by the PH-3 kit, and no
person took part — the steps of the people's checklists were made through the API. Every
report carries `"simulated"` and `"acceptance_evidence": false` and is signed with a key
made for the run.

Result of the run: pass (43 of 43 checks of `summary.json`, 1 not run).
The node was upgraded from ubos-server 0.0.0 to ubos-server 0.0.0; `leave` 2.1.0 and `rooms` 1.0.0 are installed.

| Report | Checks | Result |
|---|---|---|
| `host/drill-20261227T223014Z.json` | 8 of 8 | pass |
| `host/point-after-rooms-20261227T222927Z.json` | 4 of 4 | pass |
| `host/point-before-rooms-20261227T222905Z.json` | 2 of 2 | pass |
| `host/release-20261227T222849Z.json` | 14 of 14 | pass |
| `upgrade/leave-baseline-20261227T222833Z.json` | 1 of 1 | pass |
| `upgrade/leave-compare-20261227T222933Z.json` | 2 of 2 | pass |
| `upgrade/leave-upgrade-20261227T222905Z.json` | 8 of 8 | pass |
| `upgrade/rooms-install-20261227T222926Z.json` | 9 of 9 | pass |

Timing on this machine (a container, debug builds — not the figures of the host):

| Step | Seconds |
|---|---|
| release: the whole step | 16.26 |
| release: the command `ubos-server upgrade` | 8.31963346 |
| release: the web client | 0.0 |
| leave 2.0 → 2.1 (staged, approved, merged) | 8.17 |
| rooms 1.0 (trusted, staged, approved, merged) | 12.16 |

The other files are the evidence files those reports name (the node's own upgrade and
restore-drill reports). The evidence of the acceptance itself goes to `../host/`,
`../upgrade/` and `../people/`.

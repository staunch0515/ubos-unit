# PH-3 acceptance kit — the real production host and the acceptance by people

This directory is the kit of **PH-3 step 8** (DEC-131): what the owner and the people of
the acceptance run on the real host, in which order, and what each step leaves as
evidence. It was built and rehearsed in a container (step 8a); the evidence itself can
only be produced on the real host by real people.

| Step | What | Exit criterion | Who | Tool |
|---|---|---|---|---|
| 8b | the production deployment on the real host | EXIT-3-21 | the operator (administrator) | `check_host.py`, INSTALL.md, `run_host.py` |
| 8b | security by policy on the production deployment: VER-SEC-2950 as one procedure, with the security report and MET-SEC-021 (DEC-132 item 3) | EXIT-3-18 | the operator (administrator) | `run_host.py security` (`sec_2950.py`) |
| 8c | the daily flows SCN-601 … SCN-606 and SCN-608 on the production deployment | EXIT-3-22 | at least three people, in their browsers | `admin_setup.py`, `leave_1x.py`, `checklists/` |
| 8d | the full-year demonstration and SCN-607 on the acceptance instance | EXIT-3-22 | the operator; HR for SCN-607 | `run_demo.py` |
| 8e | the acceptance record, with the traceability and the regression of EXIT-3-13 | EXIT-3-13, EXIT-3-18, EXIT-3-21, EXIT-3-22 | everybody signs | `verify/reports/ph3-8/acceptance-record.md` |

The checklists and the record are in Chinese; start with
[`checklists/00-overview-zh.md`](checklists/00-overview-zh.md).

## Files

| File | Content |
|---|---|
| `check_host.py` | the host check: operating system, architecture, CPU, memory, disk, PostgreSQL 16, systemd, ports, clock synchronisation, binary, web client and Buk archives; says what is missing and how to fix it |
| `run_host.py` | the 8b runner: `verify-install`, `drill`, `upgrade`, `monitoring`, `tls-scan-import`, `security` |
| `sec_2950.py` | VER-SEC-2950 on the production deployment: every port, direct write and package operation for every role and for a principal without grants, compared with the policy set; writes the security report (signed JSON and `.md`) with MET-SEC-021 — see "Security by policy" below |
| `admin_setup.py` | the administrator's set-up of production (the operator routes have no page): `people`, `install`, `organisation`, `hr-opening`, `service-principal`, `upgrade` (SCN-608), `status` |
| `leave_1x.py` | a person's request under `leave` 1.1, as that person, at the administrator's terminal — see "Requests under 1.1" below |
| `run_demo.py` | the 8d runner: `demo`, `browser-start`, `clock`, `browser-status`, `browser-stop`, `teardown` |
| `kit.py` | shared code: checks, signed reports; `kit.py check FILE…` verifies the signature of reports, `kit.py dates DAY1` prints the date table of the acceptance by people |
| `dry_run.py` | the container dry run of the whole kit (not acceptance evidence) |
| `people.example.json` | the people file: who plays which role |
| `checklists/` | the Chinese checklists: overview and schedule, administrator, employee, manager, department head, HR, installation timing sheet |

Every runner writes a **signed JSON report**: Ed25519 over the canonical JSON of the
report without its `signature`, the same convention as the runner reports of
`forge conform --key`. The key file holds 64 hexadecimal digits and stays outside the
repository; without `--key` a one-time key is used and the report says so. A report made
with `--simulated` carries `"acceptance_evidence": false`.

## What the owner prepares

1. **The host** of DEC-131 item 6: Linux x86-64, Ubuntu 24.04 LTS recommended, at least 4
   cores, 8 GB of memory and 50 GB of free disk, PostgreSQL 16, systemd, time synchronised by NTP, reachable by the
   people of the acceptance. A backup directory on another device is recommended.
2. **A DNS name and a TLS certificate** for it from a certificate authority (for example
   Let's Encrypt). With an internal authority, the record states it and every browser of
   the acceptance trusts that authority.
3. **The release package** `ubos-server-<version>-x86_64-linux.tar.gz` with its
   `SHA256SUMS` (the static binary, `web/`, the systemd units, the example configurations,
   `monitoring/`, the Buk archives under `buks/`, `VERSION`; built with
   `crates/ubos-node/packaging/build.sh --web --buks`, brought to the host as INSTALL.md
   section 2 says), a **checkout of this repository** at the commit named in `VERSION` on
   the host (Python 3.11 or later, package `python3-cryptography` or `openssl`), and the
   **archives of the Buk** in `buks/leave/dist/` of that checkout: copy `buks/` of the
   unpacked package into the checkout and `touch` the archives (INSTALL.md section 2) —
   archives older than the files of the checkout make the demonstration ask for `forge`.
   Without the package's `buks/`: `bash buks/leave/build.sh` on the build machine, then
   copy the directory after the checkout.
4. **The VAE named `acme`** in `/etc/ubos/ubos.toml`: the `leave` Buk is built for that
   authority (finding LV-2).
5. **Prometheus and Alertmanager** on the host (`apt-get install prometheus
   prometheus-alertmanager`), loaded with the files of INSTALL.md section 9.
6. **A second machine** for the TLS scan (SSL Labs for a public name, otherwise
   `testssl.sh`).
7. **People and a time window**: at least three people as employee, manager and HR, and the
   owner as administrator; the Buk also needs a department head (four accounts: the owner
   may play the head in a browser of its own, stated in the record). The window covers **four business
   days** (SCN-605) inside one calendar year and does not touch 31 December or 1 January:
   the first full work week of January 2027, Monday 4 to Thursday 7 January (DEC-132
   item 5).
8. **The runner key** and the state directory, on the host, outside the repository:

   ```
   install -d -m 700 ~/ubos-acceptance
   (umask 077; openssl rand -hex 32 > ~/ubos-acceptance/runner.key)
   cp verify/acceptance/ph3/people.example.json ~/ubos-acceptance/people.json   # then edit it
   ```

In the commands below `K=~/ubos-acceptance/runner.key`, `U=https://<the DNS name>`, and
the working directory is the root of the checkout. The administrator's password is typed
when asked (or `ACCEPT_ADMIN_PASSWORD`, or `--admin-password-file`); it is never written to
a report. Commands that read `/etc/ubos` or use `systemctl` run with `sudo`.

## Step 8b — the production deployment (EXIT-3-21)

1. **Host check before the installation**

   ```
   python3 verify/acceptance/ph3/check_host.py --stage before-install --key $K \
       --binary ./ubos-server-<version>-x86_64-linux/bin/ubos-server --web ./ubos-server-<version>-x86_64-linux/web
   ```

2. **The installation — by hand, timed** (NR-OPER-001: within 30 minutes by the guide).
   A person who did not write the guide follows
   `crates/ubos-node/packaging/INSTALL.md` sections 2 to 7 and fills
   [`checklists/06-install-timing-zh.md`](checklists/06-install-timing-zh.md). The kit does
   not install anything. Section 8 of the guide (install `leave` 2.0) is **not** done here:
   the acceptance installs 1.1 first and upgrades to 2.0 (SCN-608, step 8c).

3. **Host check after the installation**, then the checks of the deployment:

   ```
   sudo python3 verify/acceptance/ph3/check_host.py --stage after-install --key $K
   sudo python3 verify/acceptance/ph3/run_host.py --key $K verify-install
   ```

   `verify-install` checks the `production` preset from the outside (TLS 1.3 only, a
   certificate that verifies, no anonymous access, no test clock, no development switch),
   the systemd unit, the timers, and that the node comes back by itself after its process
   is killed (about 10 seconds without service: do it before people work, or pass
   `--no-kill` and say so in the record).

4. **Monitoring** (INSTALL.md section 9 done):

   ```
   sudo python3 verify/acceptance/ph3/run_host.py --key $K monitoring --alertmanager http://127.0.0.1:9093
   ```

   It checks that Prometheus scrapes the node and loaded the shipped rules, then stops the
   service until `UbosNodeDown` fires (about 3 minutes without service), checks that the
   alert reached Alertmanager, starts the service and waits until the alert is resolved.

5. **The external TLS scan**, from the second machine, then the import on the host:

   ```
   testssl.sh --jsonfile scan.json https://<the DNS name>          # on the second machine
   python3 verify/acceptance/ph3/run_host.py --key $K tls-scan-import scan.json \
       --host <the DNS name> --scanned-from <the second machine>   # --private-ca with an internal authority
   ```

   An SSL Labs report saved through its API (`…/api/v3/analyze?host=<name>&all=done`) is
   accepted in the same way.

6. **The restore drill and the in-place upgrade — after the first requests exist**
   (step 8c day 1, between the requests under 1.1 and the upgrade of the Buk), so that
   both run on a deployment that holds people's data:

   ```
   sudo python3 verify/acceptance/ph3/run_host.py --key $K drill
   sudo python3 verify/acceptance/ph3/run_host.py --key $K upgrade [--binary <newer build>]
   ```

   `drill` restores the backups into an instance of its own, compares the heads and keeps
   the signed report of the node. `upgrade` applies a newer build with the one command of
   INSTALL.md section 12; without `--binary` it applies the installed build again and the
   report says `same_build` (about a minute without service).

Reports: `verify/reports/ph3-8/host/`.

### Security by policy (EXIT-3-18, VER-SEC-2950)

Run once on day 1, **after the upgrade of the Buk to 2.0 and before the manager approves
P2** — the ports of a request are called on a pending request, and P2 (`a1-2`) is one:

```
sudo python3 verify/acceptance/ph3/run_host.py --key $K security --request a1-2
```

`sec_2950.py` checks that the Server is in the `production` preset and holds exactly the
policy set the expectations are derived from (the 12 policies of `leave` 2.0 and
`administrators`). It registers four probe principals (no role, `leave.employee`,
`leave.hr`, a service principal `leave.jobs`), and as each of them and as the
administrator it calls every port of the Buk through UBTP, the REST facade and the Web UI
route, the direct write of every class (a commit that is validated and not written, and
the form of the Web UI), and every package operation; it calls the test clock and the
development entrances, tries to start the node with a development switch, tries to stage
an archive without a verification record, and compares the actions and creations the Web
UI offers each principal with the policy set. At the end the probes are deprovisioned.
The run writes **no business record** — every permitted call is a read, changes nothing or
is refused by the Buk after the policy admitted it — and checks that itself by comparing
the stored requests and the ledger before and after. It takes about two minutes and no
downtime.

The report is `verify/reports/ph3-8/security/sec-2950-<time>.json` (signed) with the same
content as `.md`: **MET-SEC-021**, the number of requests that succeeded beyond the grants
of the policy set (target 0), the outcome of every request, what of the procedure of the
item was not run and which suite shows it (the two upgrades with a wrong verification
record, the idle timeout of a session), what a refusal tells a caller that may not read
the object (DEC-133: the answer for an object that does not exist, a pass criterion), and
findings outside the pass criterion.

When no request is pending, `--probe-request` instead of `--request`: the employee of the
people file submits a one-day request for the run (the person types the password) and
withdraws it at the end.

## Step 8c — the daily flows by people (EXIT-3-22)

The schedule, the figures each person must see and the rules for one person in several
roles are in [`checklists/00-overview-zh.md`](checklists/00-overview-zh.md). Before day 1
the administrator prints the date table — the four business days and the leave period of
every step — and copies it into the overview:

```
python3 verify/acceptance/ph3/kit.py dates <day 1: 2027-01-04> ~/ubos-acceptance/people.json
```

SCN-605 needs **four** business days: a request submitted on day 1 is due at the end of
day 3 (two business days later) and escalates at 00:00 UTC of day 4, which is 08:00 in
Beijing. The administrator's commands, in order (day 1):

```
A="python3 verify/acceptance/ph3/admin_setup.py --url $U --key $K"
$A people --people ~/ubos-acceptance/people.json    # accounts; hand out ~/ubos-acceptance/credentials.txt line by line
$A install                                          # leave 1.1 through a change set of two administrators
$A organisation                                     # the department, the employee records, the leave years
$A hr-opening                                       # as HR: HR approver, opening balances, the grant of the year
# … the requests under 1.1 (below), then `run_host.py drill` …
$A service-principal                                # DEC-128 item 1, before the upgrade
$A upgrade                                          # SCN-608: 1.1 → 2.0, signed report in verify/reports/ph3-8/people/
# … `run_host.py security --request a1-2` (VER-SEC-2950), before P2 is approved …
$A status
```

A change of the installed Buk needs two administrators (maker-checker). `people` registers
a **second administrator** (`checker`) whose password is kept in the state directory, and
`install` and `upgrade` approve the change set as that account. When a second person is to
approve, give that person the line of `credentials.txt` and say so in the record. With a
certificate of an internal authority, add `--cafile <ca.crt>` to `admin_setup.py`,
`leave_1x.py` and `run_host.py`.

From then on people work in the browser at `$U/app/` with the checklists
`02-employee-zh.md`, `03-manager-zh.md`, `04-head-zh.md` and `05-hr-zh.md`, and tick and
sign them. The signed checklists are scanned into `verify/reports/ph3-8/people/`.

What the checklists rely on in the Web UI, as the rehearsal found it (overview section 7):
a request is named `<code of the employee>-<n>` (`a1-3`); an item of the Inbox is titled
"Grant: Leave approval step …" and is recognised by its field REQUEST; an approval is the
**Approve** of the Inbox item; a rejection is the **Reject** of the Inbox item or the
**Decline** of the request, and a cancellation the **Withdraw** of the requester's own
Inbox item or of the request — the same two ports of the request either way, and the
Inbox asks before it acts (DEC-135: the defects D-1 and D-2 of the rehearsal are fixed;
the buttons used to reject and withdraw the pending change of the approval and left the
request pending). **Reassign** of an Inbox item passes the approval on to another
person; no step of the checklists uses it. `run_host.py security --request a1-2`
withdraws the pending changes it makes and checks that those that wait after the run are
those that waited before it (DEC-135, K-1): the manager's Inbox shows P2 once.

### Requests under 1.1

SCN-608 on production starts with requests written under `leave` 1.1. Under 1.1 the Buk
has no read policies for people — they come with 2.0 (DEC-123) — so with access computed
from the policy set a person's navigation holds the Inbox only ("Nothing waits for you.")
and the pages of the Buk are not visible to them. The requests under 1.1 are therefore made through the API **by the
person**, at the administrator's terminal: the person types their own password and the
call is that principal's.

```
L="python3 verify/acceptance/ph3/leave_1x.py --url $U"
$L request --username <employee> --type annual --first <day> --last <day> --reason vacation   # P1
$L approve --username <manager> --request a1-1
$L request --username <employee> --type annual --first <day> --last <day> --reason family     # P2, stays pending
$L list
```

After the upgrade the same people read these requests in the browser: P1 approved with
its reason, P2 pending with its approver and its due date kept, then approved under 2.0.

## Step 8d — the acceptance instance (EXIT-3-22)

The `production` preset has no test clock. The demonstration of the sample year and
SCN-607 run on an acceptance instance on the same host: the installed binary, the same
PostgreSQL server, a database and a role of its own (`ubos_accept`, a member of
`ubos_app`), the `dev` preset, a port of the loopback interface, not under the production
unit. Run it as an operator account that may `sudo -u postgres psql`, not as root.

```
D="python3 verify/acceptance/ph3/run_demo.py --key $K"
$D demo                                    # the full year: 97 of 97 checks; the database is dropped at the end
$D browser-start                           # the instance for people, 1 January 2027, no grant yet
#   people reach it through an SSH tunnel (printed); HR does SCN-607 by checklists/05-hr-zh.md
$D clock 2027-12-31T23:55:00.000000Z       # the administrator moves the test clock when the checklist says so
$D browser-stop                            # reads the evidence, signed report, stops and drops the instance
$D teardown                                # only when something was kept or left behind
```

`--keep` on `demo` or `browser-stop` leaves the database for inspection. Reports:
`verify/reports/ph3-8/demo/`.

## The reports back

1. Check every signature: `python3 verify/acceptance/ph3/kit.py check verify/reports/ph3-8/*/*.json`.
2. Fill and sign `verify/reports/ph3-8/acceptance-record.md`; it lists the evidence file
   of every criterion.
3. Commit `verify/reports/ph3-8/` (reports, scanned checklists, the record). The runner
   key, `~/ubos-acceptance/` and every password stay on the host.

## The rehearsal of the people's checklists

Before the acceptance by people the checklists were followed step by step in a browser
(Playwright, one browser context per role) against a local instance: the node in the
`production` preset on the simulated host of the dry run, `leave` 1.1 installed and
upgraded to 2.0 by the commands of the administrator's checklist, and — for the two
business days of SCN-605 and for the January dates — an instance in the `dev` preset with
the test clock, set up by the same commands. The result, the screenshots of every step,
the wording that was corrected and the defects found are in
[`verify/reports/ph3-8/rehearsal/README.md`](../../reports/ph3-8/rehearsal/README.md). It
is a rehearsal, **not acceptance evidence**.

## The dry run (step 8a)

```
python3 verify/acceptance/ph3/dry_run.py --binary target/debug/ubos-server --web clients/web/dist \
    [--prometheus-bin <prometheus> --alertmanager-bin <alertmanager> --testssl <testssl.sh>]
python3 verify/acceptance/ph3/dry_run.py --binary target/debug/ubos-server --web clients/web/dist --only security
```

The second form rehearses the security procedure alone (the simulated host, the set-up,
the requests under 1.1, the upgrade to 2.0, `sec_2950.py`) and writes
`dry-run/security/` and `dry-run/summary-security.json` beside the files of the last
whole run.

It simulates the host as `verify/ops/ph3-6/run.py` does (whose `Host` and `install` it
uses), with a stand-in for `systemctl`, and runs the kit against it. Its outputs are in
`verify/reports/ph3-8/dry-run/`; every report there is marked `simulated` and is **not
acceptance evidence**.

# The intermittent stop of the leave demonstration on PostgreSQL — cause and fix

PH-3 part 8a (DEC-131 item 1; the stop DEC-128 item 5 put under watch). Development machine
(4 vCPU, linux x86_64), PostgreSQL 16, debug build, 2026-12-24.

## 1. What was seen

`python3 buks/leave/demo/run.py --backend postgres …` sometimes stopped with one failed check,
`the clock is set to <instant> and its due work has run`, and compared nothing. The answer of the
clock route (IF-NOD-069), captured from a failing run at the step of 1 January 2028:

    200 {"now": "2028-01-01T00:05:00.000000Z", "test": true, "pending": 0, "schedules_fired": 2,
         "run": {"rounds": 1, "quiescent": false, "timers": {"applied": 0, "fired": 0, "failed": []},
                 "schedules_fired": 0, "released": 0, "jobs_run": 0, "jobs_waiting": 1}}

The job table of that tenant held the job of one of the two schedules of the Buk for that slot in
the state `dead` after three attempts within 2.5 s, each with

    MODEL.INVALID_VALUE: {"reason": "the slot is in the future", "slot": "2028-01-01T00:05:00.000000Z"}

while the job of the other schedule for the same slot was done. The same was seen at other clock
steps (31 December 2027 23:55; 25 August 2027, the first slots of the schedules of `leave` 2.0).
Where the worker of the refused job was read (the run of row 2 of §4), it was the other node; in
the first runs the log of the other Server names the job.

## 2. Cause

Not a race inside one node. **A second `ubos-server` process on the same database ran the job, at
its own clock.** Three properties of the node together:

1. **A node opened the VAEs of every tenant of its database.** Without `server.tenants` a node
   serves every tenant (DSN-NOD-008), and its work scan opens, every 30 s, each VAE that has an
   unreleased event, a timer, a job or a schedule (DSN-NOD-224). Every development start —
   `ubos-server` with flags, which is how the demonstration and the Python suites start their
   node — was such a node. So any other Server on the same database opened the VAE of the
   demonstration as soon as it had its schedules.
2. **The job worker was not a duty of the leader.** The tick, the timers and the evaluation of
   schedules run on the node that holds the VAE's lease (DSN-NOD-228); the job worker claimed the
   jobs of every VAE the node had open. The job table is shared, so the second node claimed the
   schedule job the node of the demonstration had just enqueued.
3. **The clock is a clock of one process.** The slot was due at the test clock of the node of the
   demonstration (2028); the second node fired it at its own clock — the system clock, or the
   test clock of another run — where the slot lay in the future, and the kernel refused it as
   STD-TXN-095 requires. Three equal refusals are a poison job: `dead`. The clock route of the
   first node then reported a job that had not run (`quiescent: false`).

A fourth property made the same happen even when the second node kept its hands off the jobs:

4. **A live node could lose the lease of a busy VAE.** The lease (15 s) was renewed in the
   leader's loop, after the tick of each VAE; a VAE busy with one long call — the steps that install and upgrade the Buk
   take 7 to 30 s in a debug build — held the loop, the lease ran out, and
   the second node took the VAE over, with its clock. Seen directly: the lease of the tenant of a
   failing run was held, with fencing token 2, by the second node while the first was alive.

Which second Server was there in the runs of part 7b is not recorded. Here the stop was reproduced
with (a) two or three demonstrations at once on one database and (b) one Server started with a
configuration file that serves every tenant, at the system clock, beside one demonstration.
Runs of other suites on the same database at the same time, or a Server left running, are
the same case. The memory backend cannot show it: every process has its own store.

A side effect of the same property 1, seen while reproducing: every node opened a pool of 16
connections per tenant left in the database, so three demonstrations on a database with eight
tenants exhausted the 100 connections of the cluster (`sorry, too many clients already`). This is
finding AC-4 of PH-2 step 23 again, which `server.tenants` (DEC-124) made avoidable but which the
development starts did not use.

## 3. Fix (in the node; the demonstration does not retry)

| Change | Where | Design item |
|---|---|---|
| The job worker runs the jobs of a VAE only while its node leads the VAE: it holds the lease and renewed it within the lease time. Another node takes the jobs over with the lease | `crates/ubos-node/src/server.rs` (`delivery_loop`, `leads`) | DSN-NOD-228, Phase note |
| The leases are renewed by a loop of their own that waits for no VAE; the leader's loop asks whether the node leads. A VAE busy with a long call keeps its leader | `crates/ubos-node/src/server.rs` (`lease_loop`, `renew`, `leader_loop`) | DSN-NOD-228, Phase note |
| A development start serves its own tenant only (`server.tenants`): `ubos-server` with flags, and the nodes `forge dev` and `forge test --backend ubtp` start. A node with a test clock no longer opens the VAEs other runs keep in the database | `crates/ubos-node/src/bin/ubos-server.rs`, `crates/ubos-forge/src/dev.rs`, `crates/ubos-forge/src/ubtp_test.rs` | DSN-NOD-008, Phase note |
| The failing check of the demonstration now lists the jobs that are not done, with state, attempts, error and worker | `buks/leave/demo/run.py` (`Demo.clock`) | — |

Unchanged: job leases, heartbeats and fencing tokens (DSN-NOD-221); the outbox releaser, which
every node runs (DSN-NOD-201); the work a request asks for in the `dev` preset (IF-NOD-069),
which the node that receives the request runs; a node started with a configuration file serves
what the file lists.

**What remains by design.** Nodes that work one VAE need one clock. A Server that is told to
serve every tenant (a configuration file without `server.tenants`) and runs at another clock than
a development node on the same database can still take the lease of that node's VAE in the
moment before the node has it (the VAE is opened less than a second after its tenant is
created; the scan of the other node runs every 30 s). Such a Server beside a test run is a
configuration error, not a state the node defends against; `server.tenants` is the setting for it.
While it does not lead, the second node still tries to release the events of the VAE and logs
`release: MODEL.REFERENCE_INVALID: unknown class …` for classes installed after it opened the VAE
(about 500 lines per run); the leader releases them, and the demonstration passes. The stale model
of a node that does not lead a VAE is noted for the multi-node work of PH-4, not examined here.

## 4. Evidence

All on PostgreSQL 16, debug build, the demonstration 97 of 97 checks in every passing run.

| Runs | Before the fix | After the fix |
|---|---|---|
| Two and three demonstrations at once on one database | the first run stopped with the answer of §1; later runs also with exhausted connections | 6 of 6 pass (two loops of three runs at once on one database, a third loop beside them) |
| One demonstration beside a Server that serves every tenant at the system clock | with the first and third change only: 1 of 2 — the second stopped at the step of 25 August 2027 with two schedule jobs refused as "in the future" by the worker of the other node, which held the lease with token 2 | 3 of 3 pass; the lease of the tenant stayed with the node of the demonstration (token 1) in every one of 87 samples, taken every 5 s |
| Demonstrations one after the other on one database, tenants of earlier runs left in it | — | **10 of 10 consecutive runs pass**, each 97 of 97 checks with requests 45 of 45, ledger entries 90 of 90 and balances 24 of 24 (the regression command ran on the same machine at the same time) |
| Memory | — | **3 of 3 consecutive runs pass**, each 97 of 97 checks (140 to 146 s) |

The logs of these runs are not kept in the repository; the runs of the regression command
(`regression/`) repeat the demonstration on both backends.

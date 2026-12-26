# PH-4 part 3b — the `rooms` Buk 1.0

The body of the `rooms` Buk (`buks/rooms/v1.0/`, DEC-137, DEC-138, DEC-139 item 7): model,
logic, lifecycles, seed, approval rule and workflow, access policies, tests and the shipped
scenarios SCN-701 … SCN-704 and SCN-706, in the shape the trial of part 3a found
(`verify/reports/ph4-3a/README.md`, RM-1 … RM-12). Nothing of the kernel, the node, the Web
client, `standard/` or the `leave` Buk was changed. SCN-705 and FR-ROOMS-033 wait for
BPA 1.0.1 (part 3e); the sample week and the demonstration are part 3c.

This is the record of a build and of checks, not the VER-SCN-4510 evidence: that is taken
with the final build of part 3e.

## 1. How to run it again

```
# check, test (memory), pack, sign, verify; with DATABASE also the tests on PostgreSQL 16
FORGE=$PWD/target/debug/forge bash buks/rooms/build.sh
FORGE=… DATABASE="host=127.0.0.1 user=<role> dbname=<database>" PGPASSWORD=… bash buks/rooms/build.sh

# the Buk on a Server over HTTP; with --database on PostgreSQL, with --with-leave beside leave 2.0
python3 buks/rooms/server_check.py [--database "…"] [--with-leave] [--report out.json]
```

| Part | Result of the last run |
|---|---|
| `forge check buks/rooms/v1.0` | 4 classes, 1 asset, 1 seed change, 11 tests; 0 findings, 0 errors |
| `forge test`, memory | 11 of 11 pass |
| `forge test`, PostgreSQL 16 | 11 of 11 pass; the `concurrent` steps run in parallel, every writer on a connection of its own |
| `forge pack`, `sign`, `verify` | `rooms` 1.0.0, 21 items, root `sha256:1b343b34…12b441`; verified, 10 of 10 checks, the 5 shipped scenarios pass in the sandbox |
| `server_check.py`, memory | 62 of 62 checks |
| `server_check.py`, PostgreSQL 16 | 62 of 62 checks |
| `server_check.py --with-leave`, memory | 75 of 75 checks |
| `server_check.py --with-leave`, PostgreSQL 16 | 75 of 75 checks |

The archive root changes with every change of the sources until the release in part 3e.

`server_check.py` starts `ubos-server` (`dev` preset, `--access policy`), installs the
archive by a change set of two administrators and acts as five people — each a principal
with the role `rooms.user`, Jonas Berg with `rooms.admin` — over UBTP, the REST routes of
pending changes and the routes of the generated user interface.

Numbers of the last runs, the same on all four:

- **Submissions at the same moment** (SCN-702 A2, FR-ROOMS-023 (4)): 5 rounds of 24
  submissions of one slot, each on a session and a thread of its own — in every round 1
  confirmed and 23 refused with `room_occupied`. Then 24 submissions of four slots that
  overlap each other and 2 moves into them in a room that requires approval: 1 or 2
  accepted (2 only for the two slots that touch), no two bookings that hold a slot
  overlap, and every pending booking has exactly one open pending change.
- **Beside `leave` 2.0** (a preview of SCN-707, not its verification): `leave` is
  installed first with an organisation of three and a pending request; after the
  installation of `rooms` its 13 objects and the ledger account have the versions they
  had, both Buks are listed, a person with a role of one Buk is refused the ports of the
  other (`IAM.NOT_FOUND`: its objects are unknown to that person), the lists of the other
  are empty and the navigation shows the classes of the own Buk only; after every `rooms`
  scenario the leave request is approved from the inbox of its manager and the balance is
  8 of 10 days.

## 2. What the Buk is

| Class | Purpose | Ports |
|---|---|---|
| `Room` | a room: name (key), capacity, `requires_approval`, `manager`; lifecycle active → retired | `book`, `calendar`, `set_approval`, `retire` |
| `RoomsPolicy` | the one object of the organisation: `administrator` | `add_room`, `set_administrator`, `calendar`, `my_bookings` |
| `Booking` | a booking; lifecycle pending, confirmed, rejected, cancelled, expired | `reject`, `cancel`, `move`; hidden: `status`, `open`, `expire`, `confirm`, `reopen` |
| `BookingDecision` | the step object of one decision (RM-2) | `grant` (hidden, one approval by `this.decider`) |

`buks/rooms/README.md` lists the ports with their permissions; the head of
`v1.0/logic/rooms.yaml` lists every refusal with its error code.

How the findings of the trial are used:

| Finding | In the Buk |
|---|---|
| RM-1 | `book` and `move` are `serializable` and `retryable`; the overlap is the query of the helper `held` |
| RM-2, RM-4, RM-5 | `BookingDecision.grant` under the rule `rooms.approvals`; the workflow `rooms.approval` asks with `defer`, waits for the start of the slot and expires through `open` → `expire` |
| RM-3, DEC-139 item 4 | the typed guard in the port functions `book` and `move`, the rules on the canonical text in `check_slot` |
| RM-4, DEC-139 item 5 | `grant` is called by the workflow only; `run.port` calls `confirm` and `reopen`, which no rule governs |
| RM-6 | `room_occupied` with `details.slots` in the order of start |
| RM-7, DEC-135 | `ui: {approval: {object: booking, reject: reject, withdraw: cancel}}` on `grant` |
| RM-9, DEC-139 item 6 | an approval writes neither `decided_by` nor `decided_at`; the Server check reads the approver and the time from the history |
| RM-11 | `move` in a room that requires approval: `reopen` or the old decision ended, a new decision and a new workflow instance |
| RM-12 | the shipped scenarios approve a deferring `grant` call of their own |
| FR-ROOMS-041 | `Room.calendar`, `RoomsPolicy.calendar` and the overlap rule call the one helper `held` |

## 3. Findings

Dispositions as in part 3a: **idiom** (a way of writing inside the Buk), **1.0.1**, **1.1**
(BPA or Forge, not needed by the Buk), **owner** (a decision).

| ID | Subject | Disposition |
|---|---|---|
| RB-1 | A guard of a port has no clock: `now()` in a guard fails, the guard counts as failed for good, and `forge check` does not report it. The time check of `expire` is in its logic (`not_due`) | idiom; 1.1 (Forge: report it) |
| RB-2 | L1 is three-valued and an absent optional parameter is null: `params.x == true` is null, an `if` over null is silently not taken, and `not (null or false)` is null. A check written without `is not null` let a third person pass `not_allowed` until a test caught it. The Buk writes `x is not null and …` | idiom; 1.1 (a lint of `forge check` for a condition that can be null) |
| RB-3 | With an absent instant, `params.end - params.start` is null and not an error: the typed guard of RM-3 also checks for null | idiom; covered by DEC-139 item 4 in 1.0.1 |
| RB-4 | `forge test` leaves out a test file that does not parse and still ends with exit status 0 and "n of n passed"; only `forge check` reports it. `build.sh` runs the check first | 1.1 (Forge) |
| RB-5 | `not_requester` of a submission (FR-ROOMS-021 (3)): the plan's `book {title, start, end}` cannot be called in the name of another person, so the refusal could not be observed. `book` has the optional parameter `requester`; naming another person is refused | owner: keep the parameter, or drop it and count the acceptance as met by construction |
| RB-6 | A failed guard of a port is `FLOW.GUARD_FAILED` with the text of the guard and no business name (`not_approver` of `reject`, `not_requester` of `move`), as in `leave`; guards of a lifecycle transition have a name and a message, guards of a port do not | 1.1 (named port guards) |
| RB-7 | A slot that starts at the instant of its submission is accepted (FR-ROOMS-022: "not before") and, in a room that requires approval, expires at the next run of the timers (FR-ROOMS-033: "still open at the start"): nobody had time to decide | owner: accept, or word FR-ROOMS-022 so that a slot of a room that requires approval starts after the submission |
| RB-8 | Ports only the logic calls (`confirm`, `reopen`) have the permission `rooms.internal`, which no role holds; the policy of the logic's origin permits the nested call. On a Server with `--access policy` a direct call is `IAM.DENIED`. Where no policy set is in force they are closed by their own checks (`not_granted`; the guard of `reopen` admits the requester only) | idiom |
| RB-9 | A principal of the Server has one role. `rooms.admin` therefore includes what `rooms.user` may do. A person with roles of both Buks (SCN-707 step 3) needs more than one role per principal or a policy of the organisation | owner, for step 4 |
| RB-10 | The plan named a `room` parameter for the calendar of all rooms and the creation of rooms by a direct write. The Buk has `Room.calendar` for one room, and the port `add_room`, so that every write runs the checks (`manager_is_administrator` needs the policy object and cannot be a class validation) | idiom |
| RB-11 | The calendar and `my_bookings` read at most 1000 bookings per call (one page of the query); a range of days with more is cut. Enough for PH-4; paging in the logic is not written | 1.1 or a later version of the Buk |
| RB-12 | Approving a pending change that was invalidated answers `FLOW.TRANSITION_NOT_ALLOWED`; `TXN.HEAD_MOVED` is the `invalid_reason` of the pending change | information |

### After DEC-140

The rows RB-5, RB-7 and RB-9 above are the findings as they were reported. The owner
decided them with DEC-140, and the Buk follows items 1 and 2 (1.0 is not released):

- **RB-5.** `book` is `book {title, start, end}`: the parameter `requester` and the refusal
  `not_requester` of a submission are gone. The requester is the caller; FR-ROOMS-021
  criterion 3 is checked by inspection — `server_check.py` and the demonstration read the
  form of the port, and the stored requester is the person who submitted.
- **RB-7.** A slot starts later than its submission: `check_slot` refuses a start at or
  before `now()` with `slot_in_past`, for `book` and `move`. The tests that booked a slot
  at the instant of the clock (the freed slot of an expired booking) take a slot inside
  it that starts a quarter of an hour later.
- **RB-9** is part of step 4; nothing of it changed here.

Runs after the change: `forge check` 0 findings; `forge test` 11 of 11 on memory; `rooms`
1.0.0 with 21 items, root `sha256:ef77af17…c887bb`, verified 10 of 10; `server_check.py`
62 of 62 on memory, `--with-leave` 75 of 75 on memory. One check of `server_check.py`
changed its subject (the form of `book` instead of the refusal `not_requester`), one now
also takes a slot that starts at the time of submission.

## 4. Open for part 3e and step 4

- FR-ROOMS-033, SCN-705, the shipped scenario `rooms-decision-ends`, the decider and the
  time from the notice, the release build and the inspection (0 workarounds, 0 lines of
  package-specific code) — part 3e, after step 1.
- The step object `BookingDecision`, the query port `open`, the port `reopen` and the
  checks of parameter types exist because of RM-2, RM-5 and RM-3; MET-BIZ-009 has to judge
  them in part 3e against BPA 1.0.1 (DEC-139 items 3 … 5).
- `server_check.py` is the check of this part; the demonstration against the sample week
  (part 3c) may take its place in CI.

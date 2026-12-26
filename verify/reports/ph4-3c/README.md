# PH-4 part 3c — the demonstration of the `rooms` Buk against the sample week

The demonstration `buks/rooms/demo/run.py` was written with the sample
(`buks/rooms/sample/`, DEC-138) before the Buk existed. This part connects it to the real
`rooms` Buk 1.0 (`buks/rooms/v1.0/`, `verify/reports/ph4-3b/README.md`) and runs it in
memory and on PostgreSQL 16. Nothing of the Buk, the sample data, `expected.py`, the
kernel, the node, the Web client, `standard/` or the `leave` Buk was changed: every
difference found was a name or a call of the demonstration.

This is the record of runs, not the VER-SCN-4510 evidence: that is taken with the final
build of part 3e.

## 1. How to run it again

```
FORGE=$PWD/target/debug/forge bash buks/rooms/build.sh
python3 buks/rooms/demo/run.py --port-ends [--report out.json]
PGPASSWORD=… python3 buks/rooms/demo/run.py --port-ends --backend postgres \
    --database "host=127.0.0.1 user=<role> dbname=<database>" [--report out.json]
```

| Run | Result |
|---|---|
| memory, `--port-ends` | 107 of 107 checks; bookings 21 of 21 rows, refusals 28 of 28, listings 71 of 71; 522 API calls, about 35 s |
| PostgreSQL 16, `--port-ends` | 107 of 107 checks; bookings 21 of 21, refusals 28 of 28, listings 71 of 71; 522 API calls, about 56 s |
| memory, without `--port-ends` | 93 of 107: fails from action A044 on, as expected until BPA 1.0.1 (section 4) |
| `server_check.py`, memory | 62 of 62 checks, unchanged |

The archive of the runs: `rooms` 1.0.0, root `sha256:1b343b34…12b441` — the root of part
3b, since the Buk was not changed.

The 107 checks: 2 on the principals, 5 on the installation, 7 on the organisation, 85 on
the actions of the week (one each), 1 on the expiry of B12 at the start of its slot, 3 on
the three tables, 1 on the end of the week (21 bookings stored, none pending, no decision
open), 2 on the submissions at the same moment (3 rounds of 12 submissions of one slot:
1 accepted and 11 refused with `room_occupied` each time) and 1 on a slot that starts at
the instant of its submission.

## 2. What was aligned in the demonstration

| Subject | Before (names of the plan) | Now (the Buk 1.0) |
|---|---|---|
| Rooms | created by a direct write of the Server administrator, the mark and the manager by `set_approval` or a direct change | `RoomsPolicy.set_administrator`, then `RoomsPolicy.add_room {name, capacity, requires_approval, manager}` as the rooms administrator; the object identifiers are the random ones of the results (`object_id`). No direct write is left in the demonstration (RB-10). A new check: a person with the role `rooms.user` does not add a room |
| A booking in another person's name (A017) | a direct write of a `Booking`, any error counted as `not_requester` | the optional parameter `requester` of `book`; the refusal is recognised by its name (RB-5, section 3) |
| The name of a refusal | the first word of the message, or any business name found anywhere in the error, or a table by code | the first word of `details.message` only; where the kernel refuses by itself the registered code tells, per kind of action: `book` + `FLOW.PORT_UNAVAILABLE` = `room_retired`, `cancel` + `FLOW.PORT_UNAVAILABLE` = `not_cancellable` (a final state), an approval + `IAM.DENIED` = `not_approver`, `reject` + `FLOW.GUARD_FAILED` = `not_approver`, `move` + `FLOW.GUARD_FAILED` = `not_requester` — a failed guard of a port has no name (RB-6) |
| The room of a booking | the member `room` | `room` is a reference (`ubos://acme/Room/…`); the demonstration reads `room_id`. Rows of a listing name the room by `room_name`, as before |
| A withdrawal in the history | the expected step `withdrawn` was rewritten to `cancelled` before the comparison | the expected rows are compared as they are: the history of the kernel holds states, so the demonstration names the change to `cancelled` it made by the action `withdraw` a withdrawal |
| The three open decisions | — | one table `OPEN` at the top of the script; the checks they touch carry the mark in their name (section 3) |

`NAMES` holds every name as before; `--names FILE.json` still overrides them.

The results of `book` and `move` (a row as the calendar lists it: `booking`, `room`,
`start`, `end`, `title`, `requester`, `state`, and `decider`), the rows of the listings,
the pending change of a `BookingDecision` found through the member `decision` of the
booking, the inbox and the history route needed no change.

## 3. The sample against the Buk

No outcome of the sample differs from the behaviour of the Buk: all 85 expectations, the
21 bookings with their histories, the 28 refusals with their reason, rule and slots in the
way, and the 71 rows of the 16 listings are equal on both backends. Neither the logic of
the Buk nor the sample or `expected.py` needed a change, and no expected file was
regenerated.

What the comparison rests on, where the two sides are not the same thing:

- **Who decided and when** (`decided_by`, `decided_at`): the Buk writes both for a
  rejection only (DEC-139 item 6). For an approval the demonstration reads the approver
  and the time from the history of the booking; both sources agree with the sample.
- **`withdrawn`**: with `--port-ends` a withdrawal is the port `cancel` called by the
  requester; the booking shows `cancelled` and `cancelled_by`, the sample's step name is
  the demonstration's (section 2). FR-ROOMS-033 asks for the state only.
- **Rows of a listing with the same start and room** have no order in FR-ROOMS-041; the
  demonstration orders them by label, the sample by submission. They agree in the sample.

The open decisions of the owner, with the behaviour the demonstration checks today:

| Finding | `OPEN` | Check | To flip |
|---|---|---|---|
| RB-5 | `"parameter"` | `A017 … refused not_requester [RB-5: parameter]`: `book` is called with `requester` = Chen Wei by Dana Okafor and answers `FLOW.GUARD_FAILED`, `not_requester` | `"by_construction"`: A017 is not sent and its row counts as met because the port names no requester |
| RB-7 | `"accepted"` | `FR-ROOMS-022: at 2027-03-05T18:00Z a slot of Atlas that starts at that instant is accepted [RB-7: accepted]` — a check of the demonstration, not of the sample: no action of the week starts at its own instant | `"refused"`: the check expects `slot_in_past` |
| RB-9 | `"one_role"` | `a principal and a session per person … [RB-9: one_role]`: Jonas Berg has the role `rooms.admin` only, which includes what `rooms.user` may do | a comment at the creation of the principals; nothing else depends on it |

### After DEC-140

The table above is the state before the owner's decision. With DEC-140 items 1 and 2 the
Buk, the sample and the demonstration changed, and `OPEN` holds the decided values:

| Finding | `OPEN` | Sample | Check |
|---|---|---|---|
| RB-5 | `"by_construction"` | A017 is no longer an action (its identifier is not reused); `expected.py` fails on an action that names a requester, and `not_requester` is no reason of the sample | a new check after the comparison: the form of `book` (`POST …/ui/acme/port`) has the parameters `title`, `start`, `end` and no requester, and the stored requester of each of the 21 bookings is the person who submitted it |
| RB-7 | `"refused"` | the new action A086: at 12:00 on Monday a slot from 12:00 to 12:15 is refused with `slot_in_past` (FR-ROOMS-022 criterion 3); the rule of `expected.py` is "the start is later than the time of submission" | `A086 … refused slot_in_past`, and the check at the end of the week now expects the refusal |
| RB-9 | `"one_role"` | — | unchanged; step 4 |

The sample still has 85 actions, 21 bookings, 28 refusals and 16 listings with 71 rows.
The demonstration has 108 checks (the 107 of section 1 and the inspection of RB-5):

| Run | Result |
|---|---|
| memory, `--port-ends` | 108 of 108 checks; bookings 21 of 21, refusals 28 of 28, listings 71 of 71; 523 API calls, about 30 s |
| PostgreSQL 16, `--port-ends` | 108 of 108 checks; bookings 21 of 21, refusals 28 of 28, listings 71 of 71; about 57 s |

The archive of these runs: `rooms` 1.0.0, root `sha256:ef77af17…c887bb`. The row "A booking
in another person's name (A017)" of section 2 describes the demonstration before this
change. The run without `--port-ends` was not repeated; section 4 stands.

## 4. SCN-705 and `--port-ends`

Actions A044 (a rejection) and A046 (a withdrawal) are marked `"via": "decision"`: the
open decision ends through the programming interface. Until the notice of FR-FLOW-047
exists (BPA 1.0.1, DEC-136 item 1, finding RM-10) an end on the kernel routes of the
pending change does not reach the booking. With `--port-ends` the demonstration ends both
by the ports of the booking (`reject`, `cancel`), which is what the generated user
interface offers (DEC-135); the expiry of B12 (SCN-705 A1) needs no option and runs as
the sample says.

Without the option, on the kernel routes: the rejection of A044 is recorded on the pending
change, B10 stays `pending` and holds its slot until it expires at 14:00 on Wednesday, so
A045 and A047 are refused with `room_occupied`, B11 and B12 do not exist, and 14 checks
fail. That run is the measure for part 3e: after step 1 the demonstration has to pass
without `--port-ends`, and CI then drops the option.

## 5. CI

`.github/workflows/ci.yml` runs the demonstration after the `server_check.py` step, in
memory and on PostgreSQL, with `--port-ends`; the reports are
`scenarios-rooms-demo-memory.json` and `scenarios-rooms-demo-postgres.json`.

The `server_check.py` step stays: the demonstration does not cover it. Only the Server
check has the Buk beside `leave` 2.0 (`--with-leave`, the preview of SCN-707), the routes
of the generated user interface (the lists, the refusal of a form, `ui.approval` in the
inbox, DEC-135), the refusals the sample does not hold (`reason_required`, the rule
`instants`, a direct commit, the hidden ports `confirm` and `expire`), and the race of
overlapping slots with moves in a room that requires approval. The demonstration covers
what the Server check does of SCN-701 … SCN-704 and SCN-706 on their main paths; when
part 3e is done, the plain memory run of the Server check may go and the `--with-leave`
run stay.

## 6. Open

- RB-5, RB-7, RB-9: the owner's decisions (section 3). Decided with DEC-140: RB-5 and RB-7 are
  built ("After DEC-140" in section 3), RB-9 is part of step 4.
- SCN-705 steps 1 and 3 over the kernel routes, and the run without `--port-ends`: part
  3e, after step 1.
- The step `withdrawn` of a history is known to the demonstration, not to the Buk. If the
  history of a booking has to tell a withdrawal from a cancellation by the requester, the
  notice of BPA 1.0.1 is where the Buk would learn it.

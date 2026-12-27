# The `rooms` Buk — meeting-room booking

The second small business package of UBOS (DEC-137): the meeting-room booking system of
FR-ROOMS-011 … FR-ROOMS-042 (UBS-REQ-05-21) and the scenarios SCN-701 … SCN-707
(UBS-REQ-04-08). It runs beside the `leave` Buk on one Server and depends on nothing of it.

| Path | Content |
|---|---|
| `v1.0/` | the Forge project of version 1.0 (PH-4 part 3b); released once, after part 3e |
| `build.sh` | `forge check`, `test`, `pack`, `sign` and `verify`; with `DATABASE=…` the tests also on PostgreSQL |
| `server_check.py` | the Buk on a Server over HTTP: SCN-701 … -704 and -706, submissions at the same moment, and with `--with-leave` beside `leave` 2.0 |
| `sample/` | the sample organisation, the 85 actions of the week 2027-03-01 … 2027-03-05 and the expected outcomes, computed without UBOS (`sample/README.md`) |
| `demo/run.py` | the demonstration (part 3c): one command installs the Buk on a Server, replays the sample week through the API and compares every outcome with `sample/expected-*.csv`; `--port-ends` until BPA 1.0.1 (`verify/reports/ph4-3c/README.md`) |
| `keys/` | demonstration keys of `build.sh` — not secrets |
| `trial/` | the trial of part 3a (`verify/reports/ph4-3a/README.md`); kept as it was, not the Buk |

## Version 1.0

| File | Content |
|---|---|
| `forge.toml` | the project and the manifest: namespace `rooms`, capabilities `read`, `search`, `commit`, `run`, built for the authority `acme` |
| `model/rooms.yaml` | the classes `Room`, `RoomsPolicy`, `Booking`, `BookingDecision` and their 17 ports |
| `logic/rooms.yaml` | the logic asset `rooms.logic`: 17 exported host-tier functions with L1 expressions and 6 helpers; its head lists every refusal with its error code |
| `seed/policy.yaml` | the one `RoomsPolicy` object; rooms and people are data of the organisation |
| `sheets/lifecycle.yaml` | the lifecycles `rooms-room` (active, retired) and `rooms-booking` (pending, confirmed, rejected, cancelled, expired) |
| `sheets/approval.yaml` | the governance sheet `rooms.approvals` and the workflow `rooms.approval` (ask, wait for the start of the slot, expire) |
| `sheets/access.yaml` | six `Policy` objects: the roles `rooms.user` and `rooms.admin` |
| `tests/shipped.yaml` | the five shipped scenarios (`kind: buk`): `rooms-booking` (SCN-701), `rooms-overlap` (SCN-702), `rooms-approval` (SCN-703), `rooms-cancel-move` (SCN-704), `rooms-calendar` (SCN-706) |
| `tests/rooms.yaml`, `tests/concurrency.yaml` | tests on the installed fixture, not shipped: the details of refusals, the pending change of the workflow, a move decided again, the expiry; submissions at the same moment (SCN-702 A2) |

### Ports

| Class | Port | Kind | Permission | Who |
|---|---|---|---|---|
| `Room` | `book {title, start, end}` | command, serializable, retryable | `rooms.book` | anyone who books; state `active`. The requester is the caller: the port takes no requester (DEC-140 item 1) |
| | `calendar {from_day, to_day, include_final?}` | query | `rooms.read` | |
| | `set_approval {requires_approval, manager?}` | command | `rooms.administer` | `rooms.admin` |
| | `retire` | command | `rooms.administer` | `rooms.admin` |
| `RoomsPolicy` | `add_room {name, capacity, requires_approval?, manager?}` | command | `rooms.administer` | `rooms.admin` |
| | `set_administrator {principal}` | command | `rooms.administer` | `rooms.admin` |
| | `calendar {from_day, to_day, include_final?}` | query | `rooms.read` | all rooms |
| | `my_bookings` | query | `rooms.read` | the signed-in person, every state |
| `Booking` | `reject {reason}` | command | `rooms.book` | guard: the person it is assigned to |
| | `cancel {reason?}` | command | `rooms.book` | the requester; with a reason the room manager or the rooms administrator |
| | `move {start, end}` | command, serializable, retryable | `rooms.book` | guard: the requester |
| | `status` | query (hidden) | `rooms.read` | |
| | `open {decision}` | query (hidden) | `rooms.read` | the approval workflow |
| | `expire` | command (hidden) | `rooms.flow` | the approval workflow; refused before the start of the slot |
| | `confirm`, `reopen` | command (hidden) | `rooms.internal` | the logic only: no role holds the permission |
| `BookingDecision` | `grant` | command (hidden), needs one approval by `this.decider` | `rooms.flow` | the approval workflow as the requester |

### Presentation hints (PH-4 part 3d)

Annotations of ports only (`ui`, STD-CLS-003; no port, parameter, field or rule changed):

- `Room.calendar` and `RoomsPolicy.calendar`: `ui.defaults` names `today` for `from_day`
  and `to_day`, and `ui.result.fields` declares the columns of the listed bookings — start,
  end, room, booking (a link), requester (a person), status.
- `Room.set_approval`, `RoomsPolicy.add_room` (`manager`) and
  `RoomsPolicy.set_administrator` (`principal`): `ui.widgets` names the widget `principal`,
  so the person is picked by name.
- `RoomsPolicy.my_bookings` declares no shape: its records are shown under the names of
  their members.

What a generated user interface does with them is IF-NOD-075 and DSN-WSP-002, -104, -107;
`verify/reports/ph4-3d/README.md` has the browser walk.

### After DEC-140

- **RB-5.** `book` has no parameter `requester` and no refusal `not_requester`: the stored
  requester is the caller (FR-ROOMS-021 criterion 3, checked by inspection of the port and
  of the stored bookings). `not_requester` remains the name of a move by somebody else.
- **RB-7.** A slot starts later than its submission: a start at or before it is refused
  with `slot_in_past` (FR-ROOMS-022), for `book` and for `move`.
- RB-9 (several roles per principal) is part of step 4; `rooms.admin` still includes what
  `rooms.user` may do.

### What waits for BPA 1.0.1 (part 3e)

- FR-ROOMS-033 and SCN-705: a pending change that is rejected or withdrawn on the kernel
  route, not through the ports of the booking, does not reach the booking until the notice
  of FR-FLOW-047 exists (DEC-136 item 1, finding RM-10). Until then the generated user
  interface offers the ports of the booking (`ui.approval`, DEC-135), and the workflow
  expires a booking nobody decided at the start of its slot.
- `decided_by` and `decided_at` are written by a rejection only; who approved and when is
  in the history of the booking (DEC-139 item 6).
- The checks of the type and the presence of port parameters in the logic (DEC-139 item 4).

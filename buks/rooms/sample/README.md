# Rooms sample organisation and expected outcomes

The sample organisation of the meeting-room booking system and the outcomes every
implementation must reproduce. The business rules are the requirements FR-ROOMS-011 …
FR-ROOMS-042 (`docs/50-system/10-requirements/05-functional/21-rooms.md`); the scenarios are
SCN-701 … SCN-706 (`docs/50-system/10-requirements/04-scenarios/08-rooms.md`), whose rooms,
persons and slots are binding for this folder; the decisions are DEC-137, DEC-138 and DEC-140. The
folder is implementation-neutral: it names no class, port or error code of any system.

## Source data (written by hand)

| File | Content |
|---|---|
| `organisation.json` | Harbor Lane Studio: five people (Chen Wei, Dana Okafor, Grace Kim, Ines Moreau, Jonas Berg), three rooms — Atlas (4 seats) and Birch (8 seats) without approval, the Boardroom (16 seats), which requires approval and names Ines Moreau as its room manager — and the rooms administrator Jonas Berg; slots in quarters of an hour; time zone UTC |
| `actions-2027-w09.json` | the 85 actions of the week Monday 2027-03-01 … Friday 2027-03-05 in the order they happen: who acts, when, what (`book`, `move`, `cancel`, `approve`, `reject`, `withdraw`, `set_approval`, `set_administrator`, `retire`, and the listings `calendar` and `my_bookings`), the scenario each one belongs to and the outcome its author expects |

An accepted submission carries a label (`B01` … `B21`) by which later actions name the
booking; a refused submission stores nothing and carries none. A submission names no
requester: the requester is the person who acts (`by`), and the script fails on an action
that names one. The identifiers of the actions are permanent: A017 — a booking in another
person's name, which no interface offers since DEC-140 — is not reused, and A086 — a slot
that starts at the time of its submission — follows A040 in time. Instants are written to the
minute in UTC (`2027-03-01T10:00Z`); the end of a slot does not belong to it, and 24:00 is
written as the first instant of the next day.

## Generated files (never edit by hand)

| File | Content |
|---|---|
| `expected-bookings.csv` | per booking: the action that submitted it, room, requester, title, the slot it has at the end of the week, the time of submission, its first and its last state, who decided last and when, the reason of a rejection or a cancellation, who cancelled, when it reached a final state, the number of moves, and its history — every step as `time person step state [slot]`, steps `submitted`, `approved`, `rejected`, `moved`, `cancelled`, `withdrawn`, `expired` (an expiry has no person: `-`) |
| `expected-refusals.csv` | per refused action: who, when, what, the room or the booking, the reason (`invalid_slot`, `slot_in_past`, `room_occupied`, `room_retired`, `not_allowed`, `not_cancellable`, `not_approver`, `manager_required`, `manager_is_administrator`), for `invalid_slot` the rule (`start_before_end`, `same_day`, `quarter_hours`), for `room_occupied` every slot in the way in the order of start |
| `expected-calendar.csv` | the rows of each of the 16 listings of the week, in their order: the calendar of one room or of all rooms for a range of days — with or without the final states — and a person's own bookings. An empty listing keeps one line with the row number 0. The last six listings are the calendar of each sample day and of the whole week at its end |

`python3 buks/rooms/sample/tools/expected.py` writes them; `--check` fails when one is stale.
`bash docs/tools/regen_all.sh` runs the check. The script uses the Python standard library
only and shares no code with any implementation. It also fails when

- an outcome differs from the `expect` value written in `actions-2027-w09.json`;
- an action breaks more than one rule — the requirements give the reasons of a refusal no
  order, so every refusal of the sample has exactly one reason;
- two bookings that hold their slots overlap, a pending booking has no decider or is its
  requester's own to decide, or a booking is pending at or after the start of its slot;
- a state, a refusal reason, a rule of a valid slot or a scenario SCN-701 … SCN-706 is not
  exercised, the sample day 2027-03-01 does not end with five bookings that hold a slot in
  three rooms, one cancelled and one rejected (SCN-706), or no booking has the five steps
  of SCN-706 A2.

## Order of events

Every action has an instant. Actions are applied in the order written, which is the order
of time. Before an action, every booking still `pending` at the start of its slot is
`expired` at that start (FR-ROOMS-033); the same at the end of the week (Friday 18:00).
The two submissions of group `S1` (SCN-702 A2) carry the same instant: the sample answers
the one written first; an implementation sent both at the same moment accepts exactly one,
either one. A rejection or a withdrawal marked `"via": "decision"` ends the open decision
through the programming interface, not through the application (SCN-705); its outcome is
the same as that of the application's own action.

A listing shows the bookings whose slot starts on one of the days asked for, ordered by
start, then by room name; rows equal in both are written in the order of submission.

## What the data exercises

| Case | Actions and bookings |
|---|---|
| a room without approval: confirmed at once, the calendar before and after (SCN-701) | A001, A006 … A008 (B01) |
| an invalid slot: not a quarter of an hour, empty, the end before the start, into the next day; 23:00 to 24:00 is valid | A002 … A005; A053 (B15) |
| a slot in the past, and one that starts at the time of submission; a retired room keeps its bookings and takes none | A040, A086; A072 … A074 |
| the requester of every booking is the person who submitted it (FR-ROOMS-021 acceptance 3) | the column `requester` of `expected-bookings.csv`, B01 … B21 |
| overlap refused with the slot in the way; inside, covering two, ending inside; touching slots and another room accepted (SCN-702) | A009, A012 … A014, A067; A010, A011, A068 |
| two submissions at the same time; the slot of a cancelled booking is taken | A015, A016; A024, A026 and A069, A070 |
| a pending booking holds its slot; approved; rejected with a reason, the slot is free (SCN-703) | A018, A019, A031, A032; A023, A035; A020, A021 |
| nobody but the assigned person decides; the room manager's own booking goes to the rooms administrator | A033, A034, A037; A036, A039 (B09) |
| cancelled by the requester, by the room manager and by the rooms administrator with a reason (SCN-704) | A024, A069; A042, A054; A071 |
| cancellation refused: another person, a final state, a slot that has ended | A027; A022, A025, A059; A041 |
| a move refused and accepted — the booking is not in its own way; a confirmed and a pending booking of the Boardroom moved and decided again | A028, A029 (B02); A050, A051 (B13), A038 (B09) |
| the decision ended through the programming interface: rejected, withdrawn; not decided until the start of the slot: expired (SCN-705) | A044 (B10), A046 (B11); A047, A055 … A059 (B12) |
| the mark of a room: without a manager, the administrator as manager, a manager as administrator; set for Birch — earlier bookings stay, new ones wait | A060 … A062; A063 … A065 (B14, B17) |
| the calendar of the sample day, of one room for the week, with the final states; a person's bookings in every state (SCN-706) | A075 … A079, A080 … A085 |
| the history with the five steps: submitted, approved, moved, approved again, cancelled by the room manager | B13 (A048 … A051, A054) |

Not in the sample: SCN-705 A2 (what the package declares for a rejection fails) and
SCN-707 (two packages on one Server), which need more than data; a move by somebody else,
a move of a booking in a final state and a decision on a booking that is not pending, for
which the requirements name no reason.

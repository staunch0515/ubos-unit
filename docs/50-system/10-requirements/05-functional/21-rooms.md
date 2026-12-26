---
id: UBS-REQ-05-21
title: Functional Requirements — ROOMS (Meeting-Room Booking)
status: draft
phase: PH-4
depends_on: [UBS-REQ-05, UBS-REQ-05-07]
---

# Functional Requirements — ROOMS

The requirements of the small meeting-room booking system, the second business package of
UBOS (DEC-137). It runs beside the leave-request system on one production Server in PH-4 and
shows that the platform is not made for one package. They are **business requirements of an
application**, delivered by the `rooms` Buk, not abilities of the platform:

1. The statements are implementation-neutral. They describe what the people who book rooms,
   the room managers and the organisation observe.
2. **Systems** names the systems that run the behaviour. No system chapter gains a design
   item for these requirements: the kernel, the node and the Web client hold no code specific
   to the package (MET-BIZ-008).
3. **Relies on** names the platform requirements the behaviour is built from (informative).
4. A **refusal** is an explained error that changes nothing. The reason names in this file
   (for example `room_occupied`) are business names; an implementation maps each to one
   error code and keeps the name in the explanation.
5. A **slot** is the half-open interval from a start instant to an end instant: the start
   belongs to it, the end does not. Instants are in UTC, as the dates of the leave-request
   system are (DEC-109).
6. The policy values are data of the organisation, not constants of the system: the rooms,
   their capacity, whether a room requires approval, the room managers and the rooms
   administrator.
7. The package does not depend on the `leave` Buk, and the `leave` Buk does not depend on it.

The sample data and the expected outcomes are written with the package in step 3 of
UBS-PH-4 §11 (`buks/rooms/sample/`); the rooms, persons and slots of the scenarios
SCN-701 … SCN-707 (UBS-REQ-04-08) are binding for them. VER-SCN-4510 verifies every
requirement of this file.

## CAP-ROOMS-01 — Rooms

### FR-ROOMS-011 — Rooms as resources
- **Statement:** The system MUST keep meeting rooms. A room has a unique name, a capacity in seats (at least 1), a mark **requires approval** and a state `active` or `retired`. A room that requires approval MUST name one **room manager**, a person; setting the mark without a room manager MUST be refused with `manager_required`. The organisation names exactly one **rooms administrator**, who maintains the rooms and is not the room manager of any room; naming the rooms administrator as a room manager MUST be refused with `manager_is_administrator`. A retired room keeps its bookings and takes no new one: a booking of a retired room MUST be refused with `room_retired`.
- **Rationale:** A room is a shared resource with its own rules; who decides about it is data of the organisation, never chosen by the requester.
- **Priority:** Must · **Phase:** PH-4 · **Systems:** DVM
- **Personas:** PER-TenantAdministrator
- **Acceptance:**
  1. Given the sample organisation, when the rooms are read, then it holds three active rooms: Atlas (4 seats) and Birch (8 seats) without approval, and the Boardroom (16 seats), which requires approval and names its room manager.
  2. Given a room without a room manager, when it is marked as requiring approval, then the change is refused with `manager_required`.
  3. Given a retired room, when a booking of it is submitted, then it is refused with `room_retired`, and its earlier bookings are still read.
- **Verification:** SCN
- **Origin:** NEW
- **Relies on:** FR-MODEL-011, FR-RULE-011

## CAP-ROOMS-02 — Bookings

### FR-ROOMS-021 — Booking and its states
- **Statement:** A booking MUST name one room, the person who asks for it (the requester), a title and one slot. Its states are `pending` (it waits for a decision), `confirmed`, `rejected`, `cancelled` and `expired`. A booking in the state `pending` or `confirmed` **holds** its slot. The states `rejected`, `cancelled` and `expired` are final: such a booking MUST NOT change its state again. A booking MUST NOT be deleted. The requester is the signed-in person: no interface MAY let a person submit a booking in the name of another.
- **Rationale:** One record per request for a room, kept for good, tells everyone what happened to it.
- **Priority:** Must · **Phase:** PH-4 · **Systems:** DVM, NOD
- **Personas:** PER-BusinessUser
- **Acceptance:**
  1. Given a booking in every state, when the bookings are counted before and after any allowed action, then no booking has disappeared.
  2. Given a rejected booking, when its requester cancels it, then it is refused with `not_cancellable` and stays `rejected`.
  3. Given a signed-in person, when the submission port of the Buk is inspected and a booking is submitted, then the port takes no requester and the stored requester is the signed-in person.
- **Verification:** SCN, INSP
- **Origin:** NEW
- **Relies on:** FR-MODEL-011, FR-FLOW-011, FR-IAM-041
- **Phase note:** Statement and acceptance criterion 3 changed by DEC-140 (RB-5): the requester is the caller by construction, so a booking in another person's name cannot be submitted rather than being refused.

### FR-ROOMS-022 — Valid slot
- **Statement:** The slot of a booking MUST satisfy all of these: the start is before the end; the start and the last instant of the slot are on the same calendar day; the start and the end are multiples of 15 minutes; the start is later than the time of submission. A slot that breaks one of the first three rules MUST be refused with `invalid_slot`, naming the rule; a start at or before the time of submission MUST be refused with `slot_in_past`.
- **Rationale:** Rooms are booked in quarters of an hour within a day; a booking for a time already gone has no use.
- **Priority:** Must · **Phase:** PH-4 · **Systems:** DVM
- **Personas:** PER-BusinessUser
- **Acceptance:**
  1. Given a submission from 10:00 to 10:00, from 10:00 to 09:30 or from 10:05 to 11:00, when it is made, then it is refused with `invalid_slot` and nothing is stored.
  2. Given a submission from 23:00 to 01:00 of the next day, when it is made, then it is refused with `invalid_slot`; a slot from 23:00 to 24:00 (the first instant of the next day as its end) is accepted.
  3. Given the time 2027-03-01 12:00, when a slot of the same day from 11:00 to 12:00 or from 12:00 to 12:15 is submitted, then it is refused with `slot_in_past`.
- **Verification:** SCN
- **Origin:** NEW
- **Relies on:** FR-RULE-011
- **Phase note:** "Not before" changed to "later than" by DEC-140 (RB-7): a slot that starts at the time of submission would expire in a room requiring approval before anyone could decide it.

### FR-ROOMS-023 — No overlapping bookings
- **Statement:** Two bookings of the same room that hold their slots MUST NOT overlap. Two slots overlap when each starts before the other ends; a slot that starts at the instant another ends does not overlap it. A submission whose slot overlaps a booking that holds its slot MUST be refused with `room_occupied`; the refusal states the start and the end of every slot in the way. Bookings that are `rejected`, `cancelled` or `expired` and bookings of other rooms are never in the way. The rule MUST hold whatever the order and the timing of the submissions: of two submissions for overlapping slots of one room made at the same time, exactly one is accepted.
- **Rationale:** A room can hold one meeting at a time. This is the rule the leave-request system has no like of: a check of a new record against the other records of the same resource.
- **Priority:** Must · **Phase:** PH-4 · **Systems:** DVM
- **Personas:** PER-BusinessUser
- **Acceptance:**
  1. Given a confirmed booking of Atlas from 10:00 to 11:00, when slots from 10:30 to 11:30, from 09:00 to 10:15 and from 10:15 to 10:45 of the same day are submitted for Atlas, then each is refused with `room_occupied` stating 10:00 to 11:00.
  2. Given the same booking, when slots from 09:00 to 10:00 and from 11:00 to 12:00 are submitted for Atlas and a slot from 10:00 to 11:00 for Birch, then all three are accepted.
  3. Given a pending booking of the Boardroom, when an overlapping slot of the Boardroom is submitted, then it is refused with `room_occupied`; after the pending booking is rejected, the same submission is accepted.
  4. Given two submissions for the same free slot of one room sent at the same time, when both are answered, then one is accepted and the other is refused with `room_occupied`.
- **Verification:** SCN
- **Origin:** NEW
- **Relies on:** FR-RULE-011, FR-QRY-011, FR-TXN-011

### FR-ROOMS-024 — Cancellation
- **Statement:** The requester MUST be able to cancel their own booking while it holds its slot and its slot has not ended; the booking becomes `cancelled` and the slot is free in the same step. The room manager of the room and the rooms administrator MUST be able to cancel any such booking of the room, stating a reason that is kept with the booking. Any other person's attempt MUST be refused with `not_allowed`. Cancelling a booking in a final state, or one whose slot has ended, MUST be refused with `not_cancellable`.
- **Rationale:** Plans change, and a room held by a meeting that will not take place is wasted.
- **Priority:** Must · **Phase:** PH-4 · **Systems:** DVM, NOD
- **Personas:** PER-BusinessUser, PER-Approver
- **Acceptance:**
  1. Given a confirmed booking of Atlas from 10:00 to 11:00, when its requester cancels it, then it is `cancelled`, and a submission by another person for the same slot is accepted.
  2. Given a confirmed booking of the Boardroom, when its room manager cancels it with a reason, then it is `cancelled` and shows the reason and who cancelled it.
  3. Given a booking of another person, when a person who is neither its room manager nor the rooms administrator cancels it, then it is refused with `not_allowed`.
  4. Given a confirmed booking whose slot ended an hour ago, when its requester cancels it, then it is refused with `not_cancellable`.
- **Verification:** SCN
- **Origin:** NEW
- **Relies on:** FR-FLOW-021, FR-IAM-041

### FR-ROOMS-025 — Move to another slot
- **Statement:** The requester SHOULD be able to move their own booking that holds its slot to another slot of the same room. The rules of FR-ROOMS-022 and FR-ROOMS-023 apply to the new slot, and the booking itself is not in its own way. A confirmed booking of a room that requires approval returns to `pending` and is decided again. A move that is refused leaves the booking as it was.
- **Rationale:** Moving a meeting by half an hour should not need a cancellation and a new booking that someone else can take in between.
- **Priority:** Should · **Phase:** PH-4 · **Systems:** DVM
- **Personas:** PER-BusinessUser
- **Acceptance:**
  1. Given a confirmed booking of Atlas from 10:00 to 11:00 and no other booking, when it is moved to 10:30 to 11:30, then it is accepted, and the slot from 10:00 to 10:30 is free.
  2. Given a second booking of Atlas from 11:00 to 12:00, when the first is moved to 10:30 to 11:30, then the move is refused with `room_occupied`, and the first booking still holds 10:00 to 11:00.
- **Verification:** SCN
- **Origin:** NEW
- **Relies on:** FR-FLOW-021, FR-FLOW-045

## CAP-ROOMS-03 — Booking approval

### FR-ROOMS-031 — Approval only where the room requires it
- **Statement:** An accepted booking of a room that does not require approval MUST be `confirmed` at submission, and nobody is asked. An accepted booking of a room that requires approval MUST be `pending` and MUST be assigned for a decision to the room manager of the room; when the requester is the room manager, it is assigned to the rooms administrator instead. Changing the mark of a room changes nothing for the bookings already submitted.
- **Rationale:** Most rooms need no gatekeeper; a few do. The same package must serve both without two kinds of booking.
- **Priority:** Must · **Phase:** PH-4 · **Systems:** DVM, NOD
- **Personas:** PER-BusinessUser, PER-Approver
- **Acceptance:**
  1. Given Atlas, when a valid free slot is submitted, then the booking is `confirmed` at once and no task or approval appears in any inbox.
  2. Given the Boardroom, when a valid free slot is submitted by a member of staff, then the booking is `pending` and appears in the inbox of the room manager only.
  3. Given the Boardroom, when its room manager submits a booking, then it is `pending` and appears in the inbox of the rooms administrator only.
- **Verification:** SCN
- **Origin:** NEW
- **Relies on:** FR-FLOW-041, FR-FLOW-042, FR-FLOW-054, FR-RULE-041

### FR-ROOMS-032 — Decision without self-approval
- **Statement:** The person a pending booking is assigned to MUST be able to approve it, which makes it `confirmed`, or to reject it with a reason, which makes it `rejected` and frees the slot in the same step. Nobody decides their own booking, and nobody else decides: an attempt by any other person MUST be refused with `not_approver`. The booking shows who decided, when, and the reason of a rejection.
- **Rationale:** The decision belongs to the person the organisation named for the room.
- **Priority:** Must · **Phase:** PH-4 · **Systems:** DVM, NOD
- **Personas:** PER-Approver
- **Acceptance:**
  1. Given a pending booking of the Boardroom, when its room manager approves it, then it is `confirmed` and shows the room manager and the time of the decision.
  2. Given a pending booking, when its room manager rejects it with a reason, then it is `rejected` with the reason, and another person's submission for the same slot is accepted.
  3. Given a pending booking, when its requester or a third person approves it, then the attempt is refused with `not_approver`, and the booking stays `pending`.
- **Verification:** SCN
- **Origin:** NEW
- **Relies on:** FR-FLOW-041, FR-FLOW-043, FR-FLOW-044

### FR-ROOMS-033 — Every end of a decision reaches the booking
- **Statement:** A booking MUST leave the state `pending` in the same step in which its open decision ends, however it ends and through whichever interface it is ended: approved, the booking is `confirmed`; rejected, it is `rejected`; withdrawn by the requester, it is `cancelled`; still open at the start of its slot, it is `expired` at that instant. A booking MUST NOT be `pending` without an open decision assigned to a person, and a slot MUST NOT stay held by a booking that nobody can decide any more.
- **Rationale:** The leave-request system showed the gap: a decision ended outside the application's own pages left the request pending (DEC-135, DEC-136 items 1 and 2). A package must learn of every end of a decision it asked for.
- **Priority:** Must · **Phase:** PH-4 · **Systems:** DVM, NOD
- **Personas:** PER-BusinessUser, PER-Approver
- **Acceptance:**
  1. Given a pending booking, when its open decision is rejected through the programming interface of the Server, not through a page of the application, then the booking is `rejected` and the slot is free.
  2. Given a pending booking, when its requester withdraws the open decision from their own inbox, then the booking is `cancelled` and the slot is free.
  3. Given a pending booking of a slot that starts at 14:00, when 14:00 passes without a decision, then the booking is `expired`, it is in nobody's inbox, and the list of pending bookings does not hold it.
  4. Given any sequence of the actions of this file, when the bookings are inspected, then every `pending` booking has exactly one open decision assigned to a person.
- **Verification:** SCN
- **Origin:** NEW — DEC-136 items 1 and 2.
- **Relies on:** FR-FLOW-047, FR-FLOW-042, FR-FLOW-081

## CAP-ROOMS-04 — Calendar

### FR-ROOMS-041 — Calendar list
- **Statement:** The system MUST list the bookings that hold a slot for one room or for all rooms, for one day or a range of days, ordered by start, then by room name. A row shows the room, the start, the end, the title, the requester and the state. The list MUST be the same data the overlap rule uses: a slot the list shows as free for a room is accepted when submitted, unless another person took it meanwhile. Bookings in a final state are listed only when asked for. A person MUST be able to list their own bookings in every state.
- **Rationale:** People look for a free room before they ask for one, and the answer must agree with what the system then does.
- **Priority:** Must · **Phase:** PH-4 · **Systems:** DVM, NOD
- **Personas:** PER-BusinessUser
- **Acceptance:**
  1. Given the bookings of the sample day 2027-03-01, when the calendar of that day is listed for all rooms, then it shows every booking that holds a slot, in the order of start and room name, and no cancelled, rejected or expired booking.
  2. Given the calendar of Atlas for a day, when a slot between two listed bookings is submitted, then it is accepted.
  3. Given a person with a confirmed, a cancelled and a rejected booking, when they list their own bookings, then all three are shown with their states.
- **Verification:** SCN
- **Origin:** NEW
- **Relies on:** FR-QRY-011, FR-QRY-071, FR-UX-032

### FR-ROOMS-042 — History of a booking
- **Statement:** The system SHOULD show the history of a booking: every change of its state and of its slot, with the person and the time, including the decision, a cancellation with its reason and an expiry.
- **Rationale:** When a room was lost or a meeting moved, people ask who did what.
- **Priority:** Should · **Phase:** PH-4 · **Systems:** DVM, NOD
- **Personas:** PER-BusinessUser, PER-Approver
- **Acceptance:**
  1. Given a booking of the Boardroom that was submitted, approved, moved, approved again and cancelled by the room manager, when its history is read, then it shows the five steps in order with the person and the time of each.
- **Verification:** SCN
- **Origin:** NEW
- **Relies on:** FR-AUD-011, FR-UX-051

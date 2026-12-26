---
id: UBS-REQ-04-08
title: Scenarios — Meeting-Room Booking (Second Small Business Package)
status: draft
phase: PH-4
depends_on: [UBS-REQ-04, UBS-REQ-05-21]
---

# Scenarios — Meeting-Room Booking (SCN-701 … SCN-707)

These scenarios are the acceptance backbone of the meeting-room booking system, the `rooms`
Buk that runs beside the `leave` Buk in PH-4 (DEC-137). The business rules are the
requirements FR-ROOMS-011 … FR-ROOMS-042 (UBS-REQ-05-21). The rooms, persons and slots below
are binding for the sample data and the expected outcomes written with the package in step 3
of UBS-PH-4 §11 (`buks/rooms/sample/`). All instants are in UTC; a slot is written as its
start and its end, and the end does not belong to it.

SCN-701 … SCN-706 ship with the package and run at its installation on an isolated sandbox
with their own clock (STD-PKG-040); they also run through the browser on the generated Web UI
(EXIT-4-19, EXIT-4-20). SCN-707 is a scenario of the deployment: it runs on one production
Server and is not shipped with a package.

## Domain context (informative)

| Item | Notes |
|---|---|
| Rooms | Atlas (4 seats) and Birch (8 seats): no approval; the Boardroom (16 seats): requires approval |
| Room manager | Ines Moreau, for the Boardroom |
| Rooms administrator | Jonas Berg; he is the room manager of no room |
| People who book | Chen Wei, Dana Okafor and Grace Kim; Ines Moreau books as well |
| Sample day | Monday 2027-03-01; the clock of a scenario starts at 08:00 of that day unless it says otherwise |
| Slots | quarters of an hour within one day; two bookings of a room overlap when each starts before the other ends |
| Relation to `leave` | none: the persons have the names of the leave sample organisation Harbor Lane Studio, but the package reads nothing of the `leave` Buk |

### SCN-701 — A room without approval is booked and confirmed at once
- **Goal:** A person finds a free room, books it, and the booking is confirmed without anybody's decision.
- **Personas:** PER-BusinessUser
- **Systems:** DVM, NOD, WSP
- **Phase:** PH-4
- **Preconditions:** 1. The `rooms` Buk is installed and the sample rooms are loaded. 2. No booking exists for 2027-03-01.
- **Main flow:**
  1. Chen Wei lists the calendar of 2027-03-01 for all rooms → it is empty.
  2. He books Atlas from 10:00 to 11:00 with the title "Design review" → the booking is `confirmed`; nobody's inbox shows anything.
  3. He lists the calendar again → it shows Atlas, 10:00 to 11:00, "Design review", Chen Wei, `confirmed`.
- **Alternate and failure flows:**
  - A1. A slot from 10:05 to 11:00, from 10:00 to 10:00 or from 23:00 to 01:00 of the next day → refused with `invalid_slot`; nothing is stored.
  - A2. At 12:00 a slot of the same day from 11:00 to 12:00 is submitted → refused with `slot_in_past`.
  - A3. The rooms administrator retires Birch; a booking of Birch is submitted → refused with `room_retired`.
- **Postconditions (observable):** 1. The booking shows its requester and the time of submission. 2. The calendar and the list of Chen Wei's own bookings agree.
- **Business rules exercised:** FR-ROOMS-011, FR-ROOMS-021, FR-ROOMS-022, FR-ROOMS-031, FR-ROOMS-041, FR-MODEL-011, FR-RULE-011
- **Verification:** SCN

### SCN-702 — An overlapping booking is refused
- **Goal:** A room holds one meeting at a time: a booking that overlaps another is refused with the slot in its way, and a slot next to it is accepted.
- **Personas:** PER-BusinessUser
- **Systems:** DVM, NOD, WSP
- **Phase:** PH-4
- **Preconditions:** 1. Chen Wei holds Atlas from 10:00 to 11:00 on 2027-03-01 (SCN-701).
- **Main flow:**
  1. Dana Okafor books Atlas from 10:30 to 11:30 → refused with `room_occupied`; the refusal states 10:00 to 11:00.
  2. She books Atlas from 11:00 to 12:00 → `confirmed`: the slot starts when the other ends.
  3. Grace Kim books Birch from 10:00 to 11:00 → `confirmed`: another room is never in the way.
- **Alternate and failure flows:**
  - A1. A slot that lies inside the held one (10:15 to 10:45) or covers it (09:00 to 12:00) → refused with `room_occupied`; the second refusal states both slots in its way after step 2.
  - A2. Dana Okafor and Grace Kim submit Atlas from 14:00 to 15:00 at the same time → exactly one booking is `confirmed`; the other is refused with `room_occupied`.
  - A3. Chen Wei's booking is cancelled (SCN-704) → the submission of step 1 is now accepted.
- **Postconditions (observable):** 1. No two bookings of one room that hold their slots overlap. 2. A refused submission left no booking behind.
- **Business rules exercised:** FR-ROOMS-023, FR-ROOMS-021, FR-RULE-011, FR-QRY-011, FR-TXN-011
- **Verification:** SCN

### SCN-703 — A room that requires approval is decided by its room manager
- **Goal:** A booking of the Boardroom waits for the room manager, who approves or rejects it; nobody else decides.
- **Personas:** PER-BusinessUser, PER-Approver
- **Systems:** DVM, NOD, WSP
- **Phase:** PH-4
- **Preconditions:** 1. The Boardroom requires approval; its room manager is Ines Moreau.
- **Main flow:**
  1. Grace Kim books the Boardroom from 13:00 to 15:00 on 2027-03-02 → the booking is `pending` and appears in the inbox of Ines Moreau only; the slot is held.
  2. Dana Okafor books the Boardroom from 14:00 to 16:00 of that day → refused with `room_occupied`.
  3. Ines Moreau approves → the booking is `confirmed` and shows who decided and when.
- **Alternate and failure flows:**
  - A1. Ines Moreau rejects with the reason "Board meeting" → the booking is `rejected` with the reason; the submission of step 2 is now accepted as `pending`.
  - A2. Grace Kim or Chen Wei tries to approve the booking → refused with `not_approver`; the booking stays `pending`.
  - A3. Ines Moreau books the Boardroom herself → the booking is `pending` in the inbox of the rooms administrator Jonas Berg, who decides it.
- **Postconditions (observable):** 1. A booking of Atlas or Birch never appears in an inbox. 2. Every pending booking is in exactly one inbox.
- **Business rules exercised:** FR-ROOMS-031, FR-ROOMS-032, FR-ROOMS-023, FR-FLOW-041, FR-FLOW-054
- **Verification:** SCN

### SCN-704 — A booking is cancelled or moved, and the slot is free again
- **Goal:** The requester gives a room back or moves the meeting; the room manager can cancel a booking of the room with a reason.
- **Personas:** PER-BusinessUser, PER-Approver
- **Systems:** DVM, NOD, WSP
- **Phase:** PH-4
- **Preconditions:** 1. Chen Wei holds Atlas from 10:00 to 11:00 and Dana Okafor holds Atlas from 11:00 to 12:00 on 2027-03-01. 2. Grace Kim holds the Boardroom from 13:00 to 15:00 on 2027-03-02, confirmed.
- **Main flow:**
  1. Chen Wei cancels his booking → it is `cancelled`; the calendar no longer shows it.
  2. Grace Kim books Atlas from 10:00 to 11:00 → `confirmed`.
  3. Ines Moreau cancels Grace Kim's booking of the Boardroom with the reason "Room closed for repair" → it is `cancelled` and shows the reason and Ines Moreau.
- **Alternate and failure flows:**
  - A1. Dana Okafor tries to cancel Grace Kim's booking of Atlas → refused with `not_allowed`.
  - A2. Chen Wei cancels his cancelled booking again → refused with `not_cancellable`.
  - A3. A booking whose slot has ended is cancelled → refused with `not_cancellable`.
  - A4. Dana Okafor moves her booking of Atlas from 11:00–12:00 to 10:30–11:30 while Grace Kim holds 10:00–11:00 → refused with `room_occupied`; her booking still holds 11:00–12:00. She moves it to 12:00–13:00 → accepted, and 11:00–12:00 is free.
  - A5. A confirmed booking of the Boardroom is moved by its requester → it is `pending` again and is decided again.
- **Postconditions (observable):** 1. A cancelled booking is still read with its history. 2. No booking was deleted.
- **Business rules exercised:** FR-ROOMS-024, FR-ROOMS-025, FR-ROOMS-021, FR-ROOMS-042, FR-FLOW-021
- **Verification:** SCN

### SCN-705 — A decision that ends without approval frees the slot
- **Goal:** However the decision about a booking ends, and through whichever interface, the booking leaves `pending` in the same step and never holds a slot nobody can decide.
- **Personas:** PER-BusinessUser, PER-Approver, PER-IsvDeveloper
- **Systems:** DVM, NOD, WSP
- **Phase:** PH-4
- **Preconditions:** 1. BPA 1.0.1 is implemented by the kernel (step 1 of UBS-PH-4 §11). 2. Grace Kim holds a `pending` booking of the Boardroom from 14:00 to 15:00 on 2027-03-03.
- **Main flow:**
  1. Ines Moreau rejects the open decision through the programming interface of the Server, not through a page of the application → the booking is `rejected` in the same step; the slot is free.
  2. Dana Okafor books the same slot → accepted as `pending`.
  3. Dana Okafor withdraws the open decision from her own inbox → her booking is `cancelled`; the slot is free.
- **Alternate and failure flows:**
  - A1. Chen Wei books the Boardroom from 14:00 to 15:00 on 2027-03-03 and nobody decides; the clock passes 14:00 of that day → the booking is `expired`, in nobody's inbox, and the slot is no longer held.
  - A2. What the package declares for a rejection fails → the rejection is refused with the explained error; the booking stays `pending` with its open decision.
- **Postconditions (observable):** 1. Every `pending` booking has exactly one open decision assigned to a person. 2. No booking is `pending` after the start of its slot.
- **Business rules exercised:** FR-ROOMS-033, FR-ROOMS-032, FR-FLOW-047, FR-FLOW-042, FR-FLOW-081
- **Verification:** SCN

### SCN-706 — The calendar of a day and the history of a booking
- **Goal:** People see which room is free when, in the order of time, and can read what happened to a booking.
- **Personas:** PER-BusinessUser, PER-Approver
- **Systems:** DVM, NOD, WSP
- **Phase:** PH-4
- **Preconditions:** 1. The bookings of the sample week are loaded: 2027-03-01 holds five bookings that hold a slot in three rooms, one cancelled and one rejected booking.
- **Main flow:**
  1. Dana Okafor lists the calendar of 2027-03-01 for all rooms → five rows in the order of start, then room name; the cancelled and the rejected booking are not shown.
  2. She lists the calendar of Atlas from 2027-03-01 to 2027-03-05 → only the bookings of Atlas, in the order of start.
  3. She books a slot of Atlas that the list shows as free → `confirmed`.
  4. She lists her own bookings → every booking of hers in every state.
- **Alternate and failure flows:**
  - A1. The list is asked for with the final states included → the cancelled and the rejected booking appear with their states.
  - A2. The history of a booking of the Boardroom that was submitted, approved, moved, approved again and cancelled by the room manager is read → five steps in order, each with its person and time.
- **Postconditions (observable):** 1. The calendar and the overlap rule agree: a listed free slot is accepted, an occupied one is refused.
- **Business rules exercised:** FR-ROOMS-041, FR-ROOMS-042, FR-ROOMS-023, FR-QRY-011, FR-UX-032, FR-UX-051
- **Verification:** SCN

### SCN-707 — `rooms` is installed beside `leave` on one production Server
- **Goal:** A second package is put into use on the Server that runs the first, each under its own policies, and neither disturbs the other.
- **Personas:** PER-TenantAdministrator, PER-PlatformOperator, PER-BusinessUser
- **Systems:** NOD, DVM, FRG, WSP
- **Phase:** PH-4
- **Preconditions:** 1. One Server in the `production` preset runs the `leave` Buk 2.0 with data (the deployment of EXIT-3-21). 2. The `rooms` Buk is packed, signed and verified.
- **Main flow:**
  1. The operator records the head roots and installs the `rooms` Buk through its install plan on the protected line → the installation is one change set; the shipped scenarios SCN-701 … SCN-706 pass on the sandbox; the classes, the data and the policies of `leave` are unchanged.
  2. The administrator grants the roles of `rooms` to people → a person who holds only roles of `rooms` sees no page, list or object of `leave`, and the reverse.
  3. A person who holds roles of both signs in → the navigation shows both packages, and the inbox shows the leave approvals and the room decisions of that person together.
  4. People run a leave scenario and a rooms scenario at the same time → both pass; the leave balances equal those of the same steps without `rooms`.
- **Alternate and failure flows:**
  - A1. The installation of `rooms` is reverted → the classes and pages of `rooms` are gone; `leave` and its data are as before the installation.
  - A2. `rooms` is upgraded to a later version while `leave` requests are pending → the pending requests are still decided, and nothing of `leave` changed.
  - A3. The source of the kernel, the node and the Web client is scanned → 0 lines name `rooms` or `leave`.
- **Postconditions (observable):** 1. Both packages are listed as installed with their versions and verification records. 2. A backup taken after the installation restores both.
- **Business rules exercised:** FR-PKG-031, FR-PKG-032, FR-PKG-041, FR-PKG-062, FR-IAM-041, FR-UX-021, FR-FLOW-054, FR-OPS-014
- **Verification:** SCN, INSP

# PH-4 part 3a — the trial before the `rooms` Buk

The trial that the plan of PH-4 steps 2 and 3 asks for before the `rooms` Buk is written
(part 3a): what the meeting-room booking system (FR-ROOMS-*, SCN-701 … SCN-707, DEC-137)
needs from the platform and has not been used by the `leave` Buk, tried on the **current
kernel** with a minimal model. Nothing of the kernel, the node, the Web client or
`standard/` was changed.

- **The trial project:** `buks/rooms/trial/` — a throw-away Forge project (`roomstrial`
  0.1.0): 7 classes, one logic asset, the lifecycle, governance sheets and one workflow,
  seed data, 11 tests. It is not the `rooms` Buk and is not installed anywhere.
- **Result:** every finding below is reproduced by a test that passes on memory and on
  PostgreSQL 16. Part 3b can start **without a change of the kernel**, in the shape of
  §3. Two findings (RM-8, RM-9) change what the plan assumed and are for the owner.

## 1. How to run it again

```
# everything in memory (forge check, forge test, the upgrade check, the Server run)
bash buks/rooms/trial/run.sh

# also on PostgreSQL 16 (the role is a member of ubos_app)
DATABASE="host=127.0.0.1 user=<role> dbname=<database>" PGPASSWORD=… bash buks/rooms/trial/run.sh
```

| Part | Command | Result of the last run |
|---|---|---|
| Model and tests are sound | `forge check buks/rooms/trial` | 7 classes, 1 asset, 8 seed changes, 11 tests; 0 findings, 0 errors |
| The tests, memory | `forge test buks/rooms/trial` | 11 of 11 pass |
| The tests, PostgreSQL | `forge test buks/rooms/trial --backend postgres --database "…"` | 11 of 11 pass; the `concurrent` steps run in parallel, every writer on a connection of its own |
| The control of RM-1 | the project with `control/unguarded.yaml` as its only test file (`run.sh` builds it) | fails **as expected**: without the serializable mode 11 of 12 (in an earlier run 12 of 12) submissions of one slot are committed |
| The upgrade check of RM-8 | `python3 buks/rooms/trial/upgrade.py <forge> <workdir>` | exit 0: the five variants give the results of RM-8 |
| On a Server | `python3 buks/rooms/trial/server.py [--database "…"]` | 24 of 24 checks pass on memory and on PostgreSQL |

`server.py` packs, signs and verifies the project, starts `ubos-server` (`dev` preset,
`--access policy`), installs the archive by a change set of two administrators and acts as
three people over HTTP (UBTP and the routes of the generated user interface). It reuses the
helpers of `verify/scenarios/server/scn_packages.py`.

The tests of the project (`tests/*.yaml`) are named after the findings: `rm1-…`, `rm2-…`
and so on; the comments in them say what each step shows.

## 2. Findings

Dispositions: **works** (as is), **idiom** (a way of writing inside the Buk, no kernel
gap), **1.0.1** (a clause finding for step 1 of PH-4, BPA 1.0.1), **1.1** (a finding for
BPA 1.1 or Forge, not needed by the `rooms` Buk).

| ID | Subject | Result | Disposition |
|---|---|---|---|
| RM-1 | Overlap under concurrent submissions | never two overlapping bookings, memory and PostgreSQL | works |
| RM-2 | An approval rule for one port only | not possible; the step object of `leave` works | idiom now; owner decides 1.0.1 or 1.1 |
| RM-3 | L1 on instants; parameters as received | compare and subtract work; quarter hours, same day and 24:00 only on the text; parameters are not checked against their declared type | idiom; 1.1 |
| RM-4 | A deferring port call from logic | `run.port` cannot defer and skips the rule for an object of the same process; a workflow step with `defer: true` works | idiom; 1.0.1 (the skipped rule) |
| RM-5 | A timer that fires at an instant | fires at exactly the start of the slot | works; idiom for the conditional expiry |
| RM-6 | `fail` details with a list of slots | arrive unchanged, in order, through UBTP and the UI route | works |
| RM-7 | `ui.approval` whose `object` is the object itself | omitting `object` means the target itself; `object: <field>` works as in `leave` | works |
| RM-8 | A `default` added to an existing port parameter | **breaking** in the upgrade check (`port_changed`, `MODEL.MIGRATION_REQUIRED`); so is a changed parameter label | 1.0.1; affects part 2a |
| RM-9 | Who decided and when, written by the approved change | the booking gets the requester and the time of the request, not the approver and the time of the approval | 1.0.1 (FR-FLOW-047); contradicts plan §2.3 |
| RM-10 | Every end of the decision reaches the booking | the ports of the booking do; a kernel-level rejection or withdrawal of the pending change does not | 1.0.1 (DEC-136 item 1); bounded by the expiry |
| RM-11 | Moving a booking in a room that requires approval | decided again; the old pending change and workflow are neutralised | idiom |
| RM-12 | A shipped (`kind: buk`) scenario and a workflow's pending change | the scenario cannot name the pending change a workflow step stored | idiom; 1.1 (Forge) |

### RM-1 — Overlap and concurrency

- **Tried.** `Room.book` is declared `serializable: true, retryable: true`. Its logic reads
  the bookings of the room that hold a slot (`search.query`, states `pending` and
  `confirmed`, `start < end'` and `end > start'`), fails `room_occupied` when there are any
  and creates the booking otherwise. No lock object, no counter on the room.
  Tests `rm1-overlap-rule` (touching slots are allowed, every kind of overlap is refused, a
  cancelled booking frees its slot), `rm1-concurrent-same-slot` (12 at once),
  `rm1-concurrent-overlapping-slots` (16 at once on four slots that overlap each other);
  `server.py` sends 24 submissions from 24 sessions and threads through a barrier.
- **Result.** Memory and PostgreSQL: exactly one booking per set of overlapping slots, the
  others refused with `RULE.INVARIANT_VIOLATED` (`room_occupied`), the port `overlapping`
  counts 0 pairs. On the Server 1 or 2 of 24 are accepted (2 only when they are the two
  slots that touch, 10:15–10:45 and 10:45–11:15), 22 or 23 refused, on both backends. The
  losers are retried by the kernel (`TXN.READ_SET_CHANGED` is not seen by the caller) and
  then see the winner.
- **Control.** `Room.book_unguarded` is the same logic without the two declarations. On
  PostgreSQL 11 or 12 of 12 submissions of one slot are committed (110 or 132 overlapping
  pairs). So the serializable mode, with the query in its read set, is what protects, and
  the test can see the anomaly when it is missing.
- **Disposition: works as is.** The `rooms` Buk declares every port that takes a slot
  (`book`, `move`) serializable and retryable.

### RM-2 — An approval rule that applies to one port

- **Tried** (`rm2-approval-rule-variants`, four probe classes with the ports `confirm` and
  `other`):
  - A — `ProbeClass { approvals: … }`: both ports require the approval (finding LV-17 of
    `leave` confirmed).
  - B — `ProbeOrigin:ctx(origin_port = "ProbeOrigin.confirm") { approvals: … }`: the sheet
    is accepted, the rule never applies to a port call (`origin_port` is a key of the
    cascade for staged changes, STD-CTX note of 1.0-rc12, not of the decision before a
    port).
  - C — `decisions: [{when: "params.ask == true", outcome: require, steps: [approval]}]`:
    a decision can select by parameter, not by port (its context has no port name), and
    the requirement names **no approver**: any principal other than the initiator approved
    it.
  - D — `ProbeState[this.note == "ask"] { approvals: … }`: selects objects, and again
    every command port of them.
  The selector grammar (`crates/ubos-rules/src/parse.rs`) has the qualifiers `[expr]`,
  `:tag()`, `:ctx()`, `:rel()` and `:state`; none names a port.
- **Result.** On BPA 1.0 an approval rule is a property of objects, not of a port. The
  fallback of the plan works end to end: a step object `BookingDecision` of its own class
  with one command port `grant`, the rule on that class with `approvers: "this.decider"`;
  `grant` writes the outcome and calls `Booking.confirm` (`rm4-approval-by-workflow`,
  `server.py`: the inbox of the room manager holds exactly one approval, a third person
  and the requester are refused with `IAM.DENIED`).
- **Disposition: idiom for 3b** — the step object, one per decision, as in `leave` 2.0.
  A port-scoped approval rule (for example a qualifier `:port(confirm)` or a member `ports`
  of the `approvals` property) would remove a class, a reference and two helper functions
  per approving package, which matters for MET-BIZ-009. Whether it is a clause finding of
  **1.0.1** (the declaration of FR-FLOW-047 has to name the action in any case) or of
  **1.1** is the owner's decision; the trial recommends raising it with step 1 and keeping
  the step object if it is not taken, since the Buk does not depend on it.

### RM-3 — Instants in L1, and parameters as they are received

- **Tried** (`rm3-slot-rules`, port `Room.slot_rules`; `server.py`).
- **Result.**
  - Typed instants compare and subtract (`end - start` gives `PT45M`); `now()`, `text()`,
    `to_zone()` and the literal `t'…'` work. There is no function for the minute or the day
    of an instant and no division of durations, so "a multiple of 15 minutes", "start and
    end on one day" and "24:00 as an end" cannot be written on the typed value.
  - They can be written on the canonical text (27 characters,
    `YYYY-MM-DDTHH:MM:SS.ffffffZ`): `substr(s, 14, 2) in ["00","15","30","45"]` and
    `substr(s, 16) == ":00.000000Z"`; the same day by the first 10 characters; an end at
    24:00 is the next day `T00:00:00.000000Z`, compared with
    `add_days(date(substr(start, 0, 10)), 1)`. Month ends and 29 February pass.
  - **Parameters are not checked against the declared type or `required`** before the
    logic runs: `"tomorrow"`, the number `5`, `2027-03-03T10:00:00Z` (no microseconds) and
    an offset form reach the logic as sent, through `execute`, UBTP and `POST ui/execute`
    alike, and a comparison of texts is then silently wrong. The note of STD-ISA-050
    (1.0-rc12, "the parameters the implementation receives have the types the port
    declares") holds for a well-formed value only.
  - The guard that works: the exported port function evaluates
    `try { params.end - params.start } catch → fail invalid_slot {rule: instants}` first.
    It must be in the port function: the arguments of a `call`ed helper are untyped, there
    the subtraction fails for every value.
  - A logic asset can write a `reference` field and read it back (`read.get` returns the
    `uri`); finding LV-4 of `leave` no longer applies.
- **Disposition: idiom** for the Buk (the text rules and the typed guard, in one helper).
  **1.1:** instant functions (`minute_of`, `date_of`, duration division — decision 9 of the
  plan) and the validation of port parameters against their declaration (type, canonical
  form, `required`) before guards and logic; the second is a candidate for 1.0.1 if the
  owner wants the refusal to be the kernel's, since every Buk otherwise repeats the guard.

### RM-4 — Asking for the approval from logic

- **Tried** (`rm4-deferring-from-logic`, port `Room.book_inline` with three modes;
  `rm4-approval-by-workflow`).
- **Result.**
  - `run.port` has no `defer`: `MODEL.INVALID_VALUE` "unknown parameter of run.port" at run
    time (`forge check` does not report it).
  - `run.port` on an object **created in the same process skips the approval rule**: the
    booking is confirmed at once and no pending change exists, also when the outer request
    defers. The kernel evaluates the decisions of a port only for an object the process has
    not staged (`crates/ubos-dvm/src/execution.rs`, `run_port`). STD-ISA-050 and
    STD-LGS-031 do not state this exception. A Buk that creates the step object and calls
    its guarded port in one port would bypass its own approval without an error.
  - `run.async` queues a job of the host; it was not taken further (the answer would come
    after the request, with no pending change in the result).
  - A **workflow** whose first step is an `action` with `defer: true` works: `book` creates
    the booking and the step object and starts the workflow; its step calls `grant`, the
    kernel stores the pending change for the decider, and the request of the person who
    books is answered with the pending booking.
- **Disposition: idiom** — the approval is asked by a workflow step (the same workflow
  holds the expiry timer, RM-5). **1.0.1:** the exception for objects of the same process
  is either written into STD-LGS-031 or removed; until then the Buk never calls a governed
  port on an object it created in the same process.

### RM-5 — A timer that fires at an instant

- **Tried** (`rm5-expiry-at-the-start-of-the-slot`, the shipped scenario, `server.py`):
  the workflow step `wait` is a `timer` with `due: params.start`.
- **Result.** One microsecond before the start the booking is pending, at the start it is
  expired, the slot is free in the same step and the approval is gone from the inbox;
  with the test clock of forge (`advance`, `timers_run`), with `advance` of a shipped
  scenario and with `POST /api/v1/admin/clock` on a Server, on both backends.
  A port may call `commit.transition` only for the transition its declaration names
  (`FLOW.TRANSITION_NOT_ALLOWED` otherwise), so "expire if still pending" is not one port:
  the workflow asks a query port (`open{decision}`), a `decision` step routes, and the
  hidden port `expire` (`states: [pending]`, `transition: expire`) runs only then. A
  booking decided or moved in the meantime is left alone.
- **Disposition: works**; the check-then-route steps are an **idiom**.

### RM-6 — `fail` details with a list of slots

- **Tried** (`rm1-overlap-rule`, `server.py`): `fail room_occupied` with
  `details: {slots: [{start, end}, …], fields: [start, end], message}`.
- **Result.** The list arrives unchanged and in the order of start in `details` (UBTP) and
  in `explanation` (REST and the UI route, which also turns `fields` into one error per
  field).
- **Disposition: works as is.**

### RM-7 — `ui.approval` and the object itself

- **Tried** (`server.py`, the inbox of the generated user interface, `GET ui/inbox`).
- **Result.** `ProbeClass.confirm` declares `ui: {approval: {reject: other, withdraw:
  other}}` without `object`: the item of its pending change carries `instead` with the
  port `other` of **the target itself**. `BookingDecision.grant` declares `object: booking`:
  the item offers `reject` and `cancel` of the booking, with whether each is available to
  the reader. `object` therefore names a reference field or is left out; there is no need
  to name the object itself.
- **Disposition: works as is** (DEC-135). With the step object of RM-2 the `rooms` Buk
  uses `object: booking`.

### RM-8 — A `default` added to an existing port parameter is a breaking change

- **Tried** (`upgrade.py`: the base archive and five variants, each signed and checked with
  `forge verify --previous`).

  | Variant against the base | Upgrade check |
  |---|---|
  | `default` added to the existing optional parameter `reason` of `Booking.cancel` | **not verified**: `port_changed` breaking, `MODEL.MIGRATION_REQUIRED` |
  | label of the existing parameter `reason` of `Booking.reject` changed | **not verified**: the same |
  | a new optional parameter with a default added to `Booking.cancel` | verified |
  | description of the port changed | verified |
  | label of a field changed and a `default` added to the field | verified |

- **Result.** `crates/ubos-model/src/lens.rs` classifies a port as unchanged only when its
  parameters are equal or optional ones were added; any other difference of a parameter is
  breaking, although a label and a default change no call that was valid before.
- **Consequence for part 2a.** A `default: none` on `reason_code` of the port `request` of
  `leave` would make 2.1 fail the upgrade check against 2.0. Part 2a must not add it on the
  current kernel (the Web client can preselect from a `ui` annotation or the form can stay
  as it is).
- **Disposition: 1.0.1** — STD-CLS-050: the label, description and default of an existing
  parameter are annotations (compatible), as they already are for fields.

### RM-9 — Who decided, and when

- **Tried** (`rm4-approval-by-workflow`, `server.py`): `grant` writes
  `decided_by: ctx.principal` and `decided_at: now()` to the booking; requested by Chen at
  08:00, approved by Ines at 08:30.
- **Result.** The changes of a pending change are computed when it is asked for and applied
  as computed. After the approval the booking is confirmed in one commit at 08:30, but its
  fields say `decided_by` Chen and `decided_at` 08:00. The approver and the time are in the
  kernel's evidence: the history of the booking shows the commit at 08:30 with
  `approvals: [{approver: Ines, at: 08:30}]` (and Chen as the principal of the commit).
  A rejection through the port `reject` of the booking records the decider and the time
  correctly, since it is an ordinary call.
- **This contradicts §2.3 of the plan**, which assumes that the approved change writes who
  approved and when in the same commit.
- **Disposition: 1.0.1** — the notice of FR-FLOW-047 (step 1) has to hand the approver and
  the time to the package, or the approved change is evaluated at approval. Until then 3b
  either leaves `decided_by` and `decided_at` unset for approvals and reads them from the
  history (FR-ROOMS-042 is met by the history), or writes them in part 3e. The trial
  recommends the first: no wrong value is stored.

### RM-10 — The ends of a decision

- **Tried** (`rm10-ends-of-the-decision`).
- **Result.**
  - Rejected or cancelled through the ports of the booking: the booking ends, the slot is
    free at once, and the pending change ends `invalidated` when it is next looked at
    (`TXN.HEAD_MOVED`), so nobody can approve a booking that has ended.
  - Rejected by the room manager on the pending change itself (the kernel route), or
    withdrawn by the requester there: the pending change ends, **the booking stays pending
    and holds its slot** — DEC-136 item 1, the gap FR-FLOW-047 closes. The damage is
    bounded: the workflow timer expires the booking at the start of its slot.
- **Disposition: 1.0.1** (already planned in step 1); 3b relies on `ui.approval` (RM-7) so
  that the generated user interface offers the ports of the booking, and on the expiry.

### RM-11 — Moving a booking in a room that requires approval

- **Tried** (`rm11-move-is-decided-again`).
- **Result.** A confirmed booking that is moved returns to pending (hidden port `reopen`,
  RM-5 idiom) and is asked again; a pending one keeps its state, but the move invalidates
  the pending change of the old step, so the logic closes the old step object and asks
  anew with a new one and a new workflow. The workflow of the old decision finds the
  decision closed at its timer and ends without touching the booking. The overlap rule of
  the move excludes the booking itself.
- **Disposition: idiom.**

### RM-12 — Shipped scenarios and a workflow's pending change

- **Tried** (`tests/shipped.yaml`, `roomstrial-approval-and-expiry`, run by `forge test` and
  by `forge verify`).
- **Result.** A deferred workflow action keeps only the result of its port, and a
  `kind: buk` scenario has no step that lists pending changes, so its `approve` step cannot
  name the pending change the workflow stored. The scenario makes a deferring `grant` call
  of its own (`defer: true`) and approves that one (`{"$step": "g/pending/pending_change_id"}`).
- **Disposition: idiom** for the shipped scenarios of the Buk; **1.1 / Forge:** a scenario
  step that reads the pending changes waiting for a principal.

## 3. What part 3b can build on

Part 3b can start on the current kernel. The shape the trial supports:

1. `Room.book` and `Booking.move` serializable and retryable, the overlap as a query in
   the port (RM-1); refusals with the list of slots in the way (RM-6).
2. The slot rules as one helper on the canonical text, behind a typed guard in each port
   function (RM-3).
3. The approval as a step object of its own class with one governed port, asked by a
   workflow step, with the expiry timer in the same workflow (RM-2, RM-4, RM-5);
   `ui.approval` with `object: booking` (RM-7); a move asks again (RM-11).
4. Never a governed port on an object created in the same process (RM-4).
5. Ports of the booking for reject and cancel; `decided_by` and `decided_at` of an approval
   are not written until step 1 delivers the notice (RM-9, RM-10).
6. Shipped scenarios approve a deferring call of their own (RM-12).

Open for the owner: RM-2 (a port-scoped approval rule in 1.0.1 or 1.1), RM-8 (parameter
annotations in 1.0.1; part 2a must not add the default before that), RM-9 (plan §2.3 does
not hold on the current kernel).

## 4. Limits of the trial

- A trial, not a verification: the tests show that each behaviour exists or is absent;
  they are not the VER-SCN-4510 evidence of the `rooms` Buk.
- `run.async` was only seen to queue a job. Time zones other than UTC were not tried
  (FR-ROOMS uses UTC). The Web client was not run; RM-7 was read from the payload of
  `GET ui/inbox` that the client renders.
- The numbers of the concurrent runs vary by which writer wins; the invariants do not.

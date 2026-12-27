# PH-4 part 3d — generic improvements of the generated Web UI

Part 3d of the plan of PH-4 step 3 (`docs/reports/ph4-step2-3-plan-zh.md` §2.4 and §3 item
8; DEC-138 items 8 and 10): what the `rooms` Buk needs of the generated Web UI, built as
properties of the Web client and of the node that hold for every package. Neither names a
class, a field, a port or a package (MET-BIZ-008): what a page shows comes from the
declarations of the ports. `standard/`, the kernel and the `leave` Buk were not changed.

This is the record of a build and of checks, not the VER-SCN-4520 evidence: that is taken
with the final build of part 3e.

## 1. What was built

| # | Improvement | Where it comes from | Design item |
|---|---|---|---|
| 1 | A result that is a list of records of one shape is a table; the column heads are the labels the port declares for its result, else the names of the members | `ui: {result: {fields: [{name, label?, type?, widget?}]}}` of the port → `result_fields` of `POST port` | DSN-WSP-107, IF-NOD-075 |
| 2 | Instants, objects and principals in results are shown as the catalogue shows them: a time with hours and minutes, an object as a link with its title, a principal by the name of the person | the form of the value, and `related` and `principals` in the answer of `POST execute` | DSN-WSP-002, IF-NOD-076 |
| 3 | A `date` parameter is prefilled with today | `ui: {defaults: {<parameter>: today}}` of the port; the Server gives the date of its clock (UTC) as the `default` of the field | DSN-WSP-104, IF-NOD-075 |
| 4 | A parameter that holds a principal is a picker of people | `ui: {widgets: {<parameter>: principal}}` of the port; the people come from `GET candidates?object=…&port=…&parameter=…` | DSN-WSP-002, -104, IF-NOD-079 |
| 5 | A yes-or-no value can be edited (the widget `checkbox`) | the widget name the Server always gave a `boolean`; the client had no such widget (finding W-3) | DSN-WSP-002 |

All three hints are members of `ui` of a port, which BPA 1.0 keeps as given (STD-CLS-003)
and counts as annotations (STD-CLS-050): no clause, schema or vector is touched.

Design choices:

- **The shape of a result is declared by the port, and a table needs no declaration.**
  The client decides "table" from the result alone (every item a map with the same
  members, each a plain value). The declaration adds the labels, the order, the widgets and
  the choice of columns. Without it the columns are the members under their names, each
  value shown by its form. The Server does not compare a result with the declared shape.
- **`today` is resolved by the Server.** The client receives a date as the default of the
  field and treats it like every default (it is shown and sent). The date is that of the
  clock of the VAE, so a Server on a test clock prefills its day.
- **The picker reuses the route of the inbox reassignment** (IF-NOD-079) with another
  query. It is answered only to a principal who may fill in the form of the port, and it
  lists the active people of the directory whom the policy set permits to read the object
  of the port, by name, at most 200.
- **The widget is named by the port, taken by the Server.** `ui.widgets` is honoured only
  for a widget the catalogue has for the type of the parameter (`principal` for `text`);
  any other name is ignored, so a wrong hint cannot make a field uneditable.

The `rooms` Buk got annotations only (`buks/rooms/v1.0/model/rooms.yaml`): `ui.defaults`
and `ui.result` on the two `calendar` ports, `ui.widgets` on `add_room`, `set_approval` and
`set_administrator`. `my_bookings` declares no shape on purpose, so the walk also shows a
table without one. No port, parameter, field, rule or test of the Buk changed; its archive
root is now `sha256:44db7f62…e8ce49b6` (it changes with the sources until the release in
part 3e).

## 2. How to run it again

```
(cd clients/web && npm ci && npm run build)
python3 verify/scenarios/web/rooms.py [--shots DIR] [--report out.json]
PGPASSWORD=… python3 verify/scenarios/web/rooms.py --database "host=127.0.0.1 user=<role> dbname=<database>"
```

`rooms.py` packs, signs and verifies the Buk, starts `ubos-server` (`dev` preset, test
clock at 2027-03-01 08:00 UTC, `--access policy`, the built client), installs the Buk by a
change set of two administrators, registers five people, two rooms and four bookings
through the API, checks the routes, and runs `rooms.mjs` in Chromium (Playwright), every
person signed in as their own principal.

## 3. Results

| Run | Result |
|---|---|
| `verify/scenarios/web/rooms.py`, memory | 28 of 28 checks (`rooms-web-memory.json`) |
| `verify/scenarios/web/rooms.py`, PostgreSQL 16 | 28 of 28 checks (`rooms-web-postgres.json`) |
| `verify/scenarios/web/run.py` (SCN-601 … -608, VER-SCN-3510), memory | 93 of 93 checks |
| `verify/scenarios/web/run.py`, PostgreSQL 16 | 93 of 93 checks |
| `verify/scenarios/server/several_roles.py --browser`, memory | 50 of 50 checks |
| `buks/rooms/demo/run.py --port-ends`, memory | 108 of 108 checks; bookings 21 of 21, refusals 28 of 28, calendar 71 of 71 |
| `buks/rooms/server_check.py`, memory | 62 of 62 checks |
| `buks/rooms/build.sh` | `forge check` 0 findings; `forge test` 11 of 11 on memory; verified, 10 of 10 checks |
| `cargo test --workspace --locked`, memory | 381 passed, 0 failed |
| `npm run check` in `clients/web` | type check, lint and build pass |
| `bash docs/tools/regen_all.sh` | errors 0, warnings 0 |

The 28 checks of `rooms.py`: 3 of the preparation, 6 of the routes, 18 in the browser and
1 that no page reported a script error.

| Check of the routes | Result |
|---|---|
| IF-NOD-079 for a parameter: the people, in the order of their names | pass |
| a person who is not permitted the port is refused the list (`IAM.NOT_FOUND`) | pass |
| a parameter that picks no person has no list (`IAM.NOT_FOUND`) | pass |
| a value of a picking parameter that is no principal is an error of that field | pass |
| the days of the calendar start from the date of the clock; `result_fields` with a widget each | pass |
| the answer of `POST execute` carries `related` and `principals` for what its result names | pass |

Screenshots (memory run; the PostgreSQL run gives the same pages):

| File | Shows |
|---|---|
| `memory-3d-01-principal-picker.png` | the form of "Add room" of a rooms administrator: the room manager is picked among the people, by name |
| `memory-3d-02-principal-picked.png` | "Ine" typed, Ines Moreau picked; "Requires approval" chosen as Yes |
| `memory-3d-03-room-with-manager.png` | the new room: its room manager by name |
| `memory-3d-04-room-list.png` | the list of rooms: the room manager by name |
| `memory-3d-05-booking-result.png` | the result of a booking, one record: times with hours and minutes, the booking as a link, the requester and the decider by name |
| `memory-3d-06-calendar-form-today.png` | the form of the calendar: both days prefilled with 2027-03-01, the day of the clock |
| `memory-3d-07-calendar-table.png` | the calendar as a table: Start, End, Room, Booking (link with the title), Requester (name), Status |
| `memory-3d-08-records-without-shape.png` | "My bookings", no declared shape: a table under the names of the members |

Package names in the generic code: the lines this part added to `clients/web/src/` and
`crates/` were searched for the names of the classes, fields, ports and packages of
`rooms` and `leave` — 0 hits.

## 4. Findings

| ID | Subject | Disposition |
|---|---|---|
| W-1 | Lists that the Server sorts and filters (the rest of DSN-WSP-106) are not built, as planned (plan §2.4; RSK-057). The table of a result is shown in the order of the result and is neither sorted nor filtered; the list of a class still sorts and filters the rows it has loaded | PH-5 |
| W-2 | The hints are for parameters of ports. A field of a class has no annotation member in BPA 1.0 (STD-CLS-002), so a principal in a field of an object form is shown by name but edited as a text, and a date field has no `today`. `rooms` is not affected: its rooms are made and changed by ports | BPA 1.1: a hint member of a field, or a value type for a principal |
| W-3 | The Server names the widget `checkbox` for every `boolean`, and the client catalogue had none: a yes-or-no parameter was read-only in every form, so a port with a required one (`set_approval`) could not be sent from the Web UI. Fixed here for every package: the widget `checkbox` is a choice of Yes and No | fixed |
| W-4 | The members of a result arrive in the canonical order of JSON (by name), not in the order the logic wrote them. Without a declared shape the columns of a table are therefore in alphabetical order; a port that cares declares the shape | information |
| W-5 | The picker offers everybody who may read the object of the port — the administrators of the tenant among them — up to 200 people, filtered by typing in the client. There is no search on the Server and no way for a port to narrow the people (a role, a department). The Server does not check that a principal sent for the parameter was one of the list: the logic of the port decides what it accepts | PH-5 (search); 1.1 (a hint that narrows) |
| W-6 | `today` is the date of the clock of the Server in UTC; times are shown in UTC in the 12-hour form of the existing `instant` widget. An organisation or a person has no time zone or locale in the generated Web UI (DSN-WSP-003, PH-5) | PH-5 |
| W-7 | The page of an executed query says "Done." above its result; "No result." is said only of an empty one (PH-4 part 2b). Kept: a wording, and the browser scenarios of `leave` read it | information |
| W-8 | The reference picker (PH-3) opens no list when its field is focused before its options have arrived; the principal picker opens at once and says that it is loading. The reference picker was left as it is | PH-5, with the pickers |
| W-9 | RB-11 stands: the calendar and `my_bookings` read at most 1000 bookings, and the table shows every row of the result on one page | with RB-11 |

## 5. Open

- VER-SCN-4520 (SCN-701 … -706 in the browser, the list of changes of the Web client since
  the acceptance build and the scan for package names) is part 3e, after BPA 1.0.1.
- The walk is not in CI: no browser scenario is (they need Chromium).

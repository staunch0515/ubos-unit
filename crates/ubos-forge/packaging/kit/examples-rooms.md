# Example: the `rooms` Buk 1.0 — meeting-room booking

A complete business package: people book meeting rooms, a room may require the approval
of its manager, bookings can be moved, cancelled and expire. It is the Forge project of
version 1.0, as it was released, with the tests it ships and the tests of its fixture.

| Path | Content |
|---|---|
| `v1.0/forge.toml` | the project and the manifest: namespace `rooms`, capabilities `read`, `search`, `commit`, `run` |
| `v1.0/model/rooms.yaml` | the classes `Room`, `RoomsPolicy`, `Booking`, `BookingDecision` and their 17 ports |
| `v1.0/logic/rooms.yaml` | the logic asset `rooms.logic`: the functions behind the ports, with every refusal and its error code |
| `v1.0/seed/policy.yaml` | the one `RoomsPolicy` object the Buk ships |
| `v1.0/sheets/` | the lifecycles of a room and of a booking, the approval sheet and workflow, and the roles `rooms.user` and `rooms.admin` |
| `v1.0/tests/shipped.yaml` | the five scenarios the Buk ships (`kind: buk`) |
| `v1.0/tests/rooms.yaml`, `v1.0/tests/concurrency.yaml` | tests on the installed fixture, not shipped |
| `keys/` | two demonstration keys — published on purpose, **not secrets** (`keys/README.md`) |

## Check, test, pack, sign, verify

From this directory, with `bin/` of the kit on the `PATH` (QUICKSTART.md, step 0):

```
forge check v1.0
forge test v1.0
forge pack v1.0 --out dist/rooms-1.0.0.buk
forge sign dist/rooms-1.0.0.buk --key keys/demo-publisher.key --publisher dist/publisher.json
forge verify dist/rooms-1.0.0.buk --publishers dist/publisher.json \
    --key keys/demo-verifier.key --did did:web:verifier.rooms.ubos.example \
    --verifier dist/verifier.json
```

`forge test` ends with `11 of 11 tests passed on memory`.

## Install on the development Server

With the Server of QUICKSTART.md step 5 running:

```
ubos-dev-install dist/rooms-1.0.0.buk
```

In the web client (`/app`), **RoomsPolicy** then offers the actions of the Buk — add a
room, name the rooms administrator, the calendar — and a **Room** offers `book`. The
development Server of the quickstart grants everything to everybody (`grants: open`); to
see the roles of the Buk at work, start it with `--access policy` and give each principal
a role (`rooms.user`, `rooms.admin`).

The model and the logic are the place to look for how ports, guards, lifecycles and an
approval are declared.

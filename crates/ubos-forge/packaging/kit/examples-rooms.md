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

With the Server of QUICKSTART.md step 5 running (a fresh one is best, see the note below):

```
ubos-dev-install dist/rooms-1.0.0.buk
```

The Buk ships access policies (`v1.0/sheets/access.yaml`): from its installation on, the
Server grants what the policies grant, and no longer everything to everybody. The
administrator `admin` has neither role of the Buk, so the web client shows him no class
any more — also none of another Buk installed before. Create a person with the role
`rooms.admin` (or `rooms.user`) and sign in as that person:

```
TOKEN=$(curl -s -X POST http://127.0.0.1:8080/api/v1/identity/sign-in \
    -H 'content-type: application/json' \
    -d '{"username":"admin","password":"dev-password"}' | sed 's/.*"token":"\([^"]*\)".*/\1/')
DID=$(curl -s -X POST http://127.0.0.1:8080/api/v1/identity/principals \
    -H "Authorization: Bearer $TOKEN" -H 'content-type: application/json' \
    -d '{"kind":"human","name":"Rooms Admin","role":"rooms.admin"}' | sed 's/.*"did":"\([^"]*\)".*/\1/')
curl -s -X POST "http://127.0.0.1:8080/api/v1/identity/principals/$DID/password" \
    -H "Authorization: Bearer $TOKEN" -H 'content-type: application/json' \
    -d '{"username":"rooms-admin","password":"dev-password"}'
```

Open `http://127.0.0.1:8080/app/` and sign in as `rooms-admin` with `dev-password`: the
navigation lists **Booking**, **Booking decision**, **Room** and **Rooms policy**. The
ports of the Buk — add a room, name the rooms administrator, book, move, cancel, the
calendar — are declared in `v1.0/model/rooms.yaml`; the screen of an object offers them
as its actions.

The model and the logic are the place to look for how ports, guards, lifecycles, an
approval and roles are declared.

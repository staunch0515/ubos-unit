# Screenshot walkthrough of the running system

`walkthrough.py` starts a Server with `leave` 2.0 and `rooms` 1.0 installed together, lets
people of the sample organisation Harbor Lane Studio use both in the generated Web UI
(Chromium, Playwright) and photographs every step. The result is in `shots/`:

| File | Content |
|---|---|
| `shots/NN-name.png` | the pictures in the order of the story, 1280×800 at a device scale factor of 2 (2560 pixels wide), reduced to a palette |
| `shots/captions.json` | one entry per picture, in order: `file`, `section` (登录, 请假, 会议室, 两个系统一起用, 管理员), `who`, `title_zh`, `caption_zh` — Chinese, for the owner |

It is a demonstration, not a check: it stops when a step does not do what the story needs,
and asserts nothing else. The checks of the same pages are `verify/scenarios/web/` and
`verify/ops/ph4-4/`.

## Run it again

```
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked -p ubos-forge -p ubos-node
(cd clients/web && npm ci && npm run build)
FORGE=$PWD/target/debug/forge bash buks/leave/build.sh
FORGE=$PWD/target/debug/forge bash buks/rooms/build.sh
python3 verify/demo/walkthrough.py
```

Needs Node.js with Playwright and its Chromium (`NODE_PATH`, default
`/opt/node-tools/node_modules`). The run takes about a minute, replaces `shots/*.png` and
`shots/captions.json`, and stops the Server it started. Options: `--shots DIR`, `--web DIR`,
`--binary`, `--forge`, `--work DIR` (keeps the Server log and the description of the run).
The pictures are reduced with `pngquant` when it is installed, else with Pillow, else they
stay as Chromium wrote them.

## What is prepared, and what is done in the browser

Prepared through the API, with the code of the existing harnesses:

- `verify/scenarios/web/setup.py` (`start`): the Server (`dev` preset for its test clock,
  in memory, `--access policy`, the built web client), `leave` 2.0 installed by a change
  set of two administrators, the organisation of `buks/leave/sample/` with a principal per
  employee, the balances and the annual grant, the clock at 2027-03-01 09:00 UTC;
- `rooms` 1.0 installed beside it the way `verify/ops/ph4-4/together.py` (`Beside`) does;
- the organisation of `buks/rooms/sample/organisation.json`: its five people are employees
  of the leave sample under the same names, so each gets the role of rooms added to the
  principal he or she has (`rooms.admin` for Jonas Berg, `rooms.user` for Chen Wei, Dana
  Okafor, Grace Kim and Ines Moreau; DEC-140 item 3); the rooms administrator and the
  rooms Atlas, Birch and Boardroom through the ports;
- two bookings of the day (Design review in Birch, Customer call in Atlas), made by their
  requesters, so that the calendar is not empty.

Everything a picture shows being done is done in the browser by the person named in its
caption (`walkthrough.mjs`, on the steps of `verify/scenarios/web/lib.mjs` and `leave.mjs`).
Two steps are taken in the browser without a picture: the leave request of Jonas Berg and
the booking of the Boardroom by Chen Wei that Ines Moreau finds together in her inbox.

## Changing the story

A picture is one call of `snap(person, name, section, who, title, caption)` in
`walkthrough.mjs`; the number of the file is its position. The captions name what the
picture shows — people, slots, balances — and the run is the same every time (the clock,
the people and the slots are fixed), so look at a picture again when its step changes.
Captions do not rely on the order of the rows of a list, which is not fixed.

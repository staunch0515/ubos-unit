// The scenarios of BOTH Buks through the generated Web UI, on one production Server that
// has `leave` 2.0 and `rooms` 1.0 installed (PH-4 step 4; SCN-707, VER-SCN-4530 step 3;
// EXIT-4-19). Chromium over TLS; every person is signed in as a principal of their own.
//
//   NODE_PATH=… node verify/ops/ph4-4/web.mjs INFO.json OUT.json [SHOTS]
//
// `verify/ops/ph4-4/run.py` writes INFO.json: the people of both Buks with their sign-in
// names, the rooms, the days of the run (a production Server has no test clock: the slots
// lie on the next days, and what needs the passing of time — the expiry of a booking at
// its start, SCN-705 — is shown by the demonstrations, not here).
//
// The steps are those a person takes on the pages (`verify/scenarios/web/lib.mjs`), by the
// labels the pages show. The names of the two Buks live here and in the scenario scripts —
// never in the client (MET-BIZ-008).

import { Person, check, finish, info, person, steps } from "../../scenarios/web/lib.mjs";
import * as leave from "../../scenarios/web/leave.mjs";

const [d1, d2, d3, d4] = info.days;
const who = (id) => info.rooms.people.find((p) => p.id === id);
const ROOMS = ["Room", "Booking", "Rooms policy", "Booking decision"];
const LEAVE = ["Employee", "Leave request", "Leave type", "Leave approval step", "Department", "Leave policy", "Leave year", "Leave balance"];
const signedIn = new Set();

async function signIn(w, options) {
  signedIn.add(w.username);
  return Person.signIn(w, options);
}

async function as(w, fn) {
  const p = await signIn(w);
  try {
    return await fn(p);
  } finally {
    await p.close();
  }
}

/** Book a room through the form of its action Book. */
async function book(p, room, day, from, to, title) {
  await p.openClass("Room");
  await p.openRow(room);
  await p.action("Book");
  await p.fill("Title", title);
  await p.fill("Start", `${day}T${from}`);
  await p.fill("End", `${day}T${to}`);
  await p.checked();
  const r = await p.send("Book");
  if (r.status !== 200) {
    const shown = (await p.page.getByRole("main").locator(".error").allInnerTexts()).join(" | ");
    return { status: r.status, shown, body: r.body };
  }
  const o = await p.outcome();
  return { status: 200, id: r.body?.result?.booking, state: r.body?.result?.state, text: o.text };
}

/** Send the form of a port by its submit button, whatever the action is called. */
async function submit(p) {
  const done = p.page.waitForResponse((r) => r.request().method() === "POST" && /\/execute$/.test(new URL(r.url()).pathname));
  await p.page.locator("form button[type=submit]").click();
  const r = await done;
  await p.settle();
  const shown = r.ok() ? "" : (await p.page.getByRole("main").locator(".error").allInnerTexts()).join(" | ");
  return { status: r.status(), body: await r.json().catch(() => null), shown };
}

/** The page of a booking: its state, fields and actions. */
async function booking(p, id) {
  await p.openObject(id);
  return { state: await p.status(), fields: await p.fields(), actions: await p.actions() };
}

/** The page of a booking once the workflow of its approval has acted on the decision. */
async function decided(p, id) {
  let b = await booking(p, id);
  for (let i = 0; i < 40 && b.state === "pending"; i += 1) {
    await p.page.waitForTimeout(500);
    await p.page.reload();
    b = await booking(p, id);
  }
  return b;
}

/** Request leave from the own record, opened by name (a manager's list shows the team). */
async function requestLeave(p, w, what) {
  await leave.employee(p, w.name);
  await p.action("Request");
  return leave.request(p, what);
}

/** The calendar of all rooms for a day, through the form of the action Calendar. */
async function calendar(p, day) {
  await p.openClass("Rooms policy");
  await p.openRow();
  await p.action("Calendar");
  await p.fill("From", day);
  await p.fill("To", day);
  const r = await p.send("Calendar");
  const o = await p.outcome();
  const rows = (r.body?.result ?? []).map((b) => `${b.start.slice(11, 16)} ${b.room} ${b.title} ${b.state}`);
  return { status: r.status, rows, text: o.text.replace(/\s+/g, " ") };
}

const names = (list, among) => among.filter((c) => list.includes(c));
const made = {};

// ---- rooms ---------------------------------------------------------------------------------
await steps("rooms SCN-701", async () => {
  await as(who("chen"), async (chen) => {
    const nav = await chen.classes();
    check("Chen Wei (rooms.user) signs in: the navigation lists the classes of rooms and none of leave",
      nav.includes("Room") && nav.includes("Booking") && names(nav, LEAVE).length === 0, nav);
    await chen.openClass("Room");
    const rooms = (await chen.rows()).map((r) => r[0]);
    check("the list of rooms shows Atlas, Birch, the Boardroom and Cedar", ["Atlas", "Birch", "Boardroom", "Cedar"].every((n) => rooms.some((r) => r.includes(n))), rooms);
    const before = await calendar(chen, d1);
    const b = await book(chen, "Atlas", d1, "10:00", "11:00", "Design review");
    made.b701 = b.id;
    check(`Chen Wei books Atlas on ${d1} 10:00-11:00 through the form of the action Book: confirmed at once`,
      before.rows.length === 0 && b.status === 200 && b.state === "confirmed", { before, b });
    await chen.shot("rooms-book-done");
    const page = await booking(chen, b.id);
    check("the page of the booking shows it confirmed with its title and room, and offers Cancel and Move",
      page.state === "confirmed" && page.fields.title === "Design review" && page.actions.Cancel === true && page.actions.Move === true, page);
    await chen.shot("rooms-booking");
    const inbox = await chen.inbox();
    check("nothing waits in anybody's inbox for it (Chen Wei's is empty)", inbox.items.length === 0, inbox);
    const wrong = await book(chen, "Atlas", d1, "10:05", "11:00", "X");
    check("A1: 10:05-11:00 is refused; the form says invalid_slot", wrong.status === 422 && /invalid_slot/.test(wrong.shown + JSON.stringify(wrong.body)), wrong);
  });
});

await steps("rooms SCN-702", async () => {
  await as(who("dana"), async (dana) => {
    const taken = await book(dana, "Atlas", d1, "10:30", "11:30", "Planning");
    check("Dana Okafor's 10:30-11:30 of Atlas is refused: the form says room_occupied",
      taken.status === 422 && /room_occupied/.test(taken.shown + JSON.stringify(taken.body)), taken);
    await dana.shot("rooms-occupied");
    const b = await book(dana, "Atlas", d1, "11:00", "12:00", "Planning");
    made.b702 = b.id;
    check("11:00-12:00 is confirmed", b.status === 200 && b.state === "confirmed", b);
  });
});

await steps("rooms SCN-703", async () => {
  const grace = await signIn(who("grace"));
  const ines = await signIn(who("ines"));
  const dana = await signIn(who("dana"));
  try {
    const b = await book(grace, "Boardroom", d2, "13:00", "15:00", "Offsite");
    made.b703 = b.id;
    const mine = await grace.inbox();
    check("Grace Kim books the Boardroom 13:00-15:00: pending; her inbox lists it among her requests that wait for a decision, without Approve",
      b.status === 200 && b.state === "pending" && mine.items.some((t) => t.includes("Offsite") && !t.includes("Approve")), { b, mine });
    const other = await dana.inbox();
    const box = await ines.inbox();
    check("the inbox of Ines Moreau, the room manager, shows the decision with Approve and Reject; Dana Okafor's inbox shows nothing",
      box.items.some((t) => t.includes("Offsite") && t.includes("Approve") && t.includes("Reject")) && box.badge === 1 && other.items.length === 0, { box, other });
    await ines.shot("rooms-manager-inbox");
    const taken = await book(dana, "Boardroom", d2, "14:00", "16:00", "Workshop");
    check("a pending booking holds its slot: Dana Okafor's 14:00-16:00 is refused (room_occupied)",
      taken.status === 422 && /room_occupied/.test(taken.shown + JSON.stringify(taken.body)), taken);
    const page = await booking(grace, b.id);
    check("the requester is offered no action that decides her own booking (no Confirm; Reject cannot be pressed), and may cancel it",
      !("Confirm" in page.actions) && page.actions.Reject !== true && page.actions.Cancel === true, page.actions);
    const r = await ines.decide("Offsite", "Approve");
    const after = await decided(grace, b.id);
    check("Ines Moreau approves from the inbox: the booking is confirmed", r.status === 200 && after.state === "confirmed", { r: r.status, state: r.body?.state, after });
    // A1: a rejection with a reason — Reject of the inbox opens the form of the action Reject of the booking
    const w = await book(dana, "Boardroom", d3, "10:00", "11:00", "Workshop");
    made.rejected = w.id;
    await ines.inbox();
    await ines.item("Workshop").getByRole("link", { name: "Reject", exact: true }).click();
    await ines.page.locator("#port-title").waitFor();
    await ines.settle();
    await ines.fill("Reason", "Board meeting");
    await ines.shot("rooms-reject-form");
    const x = await ines.send("Reject");
    const rejected = await booking(dana, w.id);
    check("A1: Ines Moreau rejects Dana Okafor's booking with the reason Board meeting: rejected, the reason is on its page",
      w.state === "pending" && x.status === 200 && rejected.state === "rejected" && rejected.fields.reason === "Board meeting", { w, x, rejected });
    const h = await grace.openObject(b.id).then(() => grace.history());
    check("the history of the booking of the Boardroom names who did what: submitted by Grace Kim, confirmed by the approval of Ines Moreau",
      h.length >= 2 && leave.attributed(h) && h.some((e) => e.what.includes("Grace Kim")) && JSON.stringify(h).includes("Ines Moreau"), h);
    await grace.shot("rooms-booking-history");
  } finally {
    await grace.close();
    await ines.close();
    await dana.close();
  }
});

await steps("rooms SCN-704", async () => {
  const chen = await signIn(who("chen"));
  const dana = await signIn(who("dana"));
  try {
    await dana.openObject(made.b701);
    await dana.action("Cancel");
    const buttons = (await dana.page.locator("form button").allInnerTexts()).map((t) => t.trim());
    check("the form of the action Cancel has one button of that name — the one that sends it — and Back to leave it",
      buttons.filter((b) => b === "Cancel").length === 1 && buttons.includes("Back"), buttons);
    const no = await submit(dana);
    const still = await booking(chen, made.b701);
    check("Dana Okafor cancelling the booking of Chen Wei is refused: the form says not_allowed, the booking stays confirmed",
      [409, 422].includes(no.status) && /not_allowed/.test(no.shown + JSON.stringify(no.body)) && still.state === "confirmed", { no, still: still.state });
    await chen.action("Cancel");
    const c = await submit(chen);
    const after = await booking(chen, made.b701);
    check("Chen Wei cancels his booking: cancelled", c.status === 200 && after.state === "cancelled", { c, after });
    const again = await book(dana, "Atlas", d1, "10:00", "11:00", "Interviews");
    check("the slot is free again: Dana Okafor books it", again.status === 200 && again.state === "confirmed", again);
    await dana.openObject(made.b702);
    await dana.action("Move");
    await dana.fill("Start", `${d1}T12:00`);
    await dana.fill("End", `${d1}T13:00`);
    const m = await dana.send("Move");
    const moved = await booking(dana, made.b702);
    check("Dana Okafor moves her booking of 11:00 to 12:00-13:00", m.status === 200 && /12:00/.test(moved.fields.start) && moved.state === "confirmed", { m, moved });
  } finally {
    await chen.close();
    await dana.close();
  }
});

await steps("rooms SCN-706", async () => {
  await as(who("dana"), async (dana) => {
    const cal = await calendar(dana, d1);
    check(`the calendar of ${d1} for all rooms lists the bookings that hold a slot in the order of start`,
      cal.status === 200 && JSON.stringify(cal.rows) === JSON.stringify(["10:00 Atlas Interviews confirmed", "12:00 Atlas Planning confirmed"])
      && cal.text.includes("Interviews") && cal.text.includes("Planning"), cal);
    await dana.shot("rooms-calendar");
    await dana.openClass("Booking");
    const rows = (await dana.rows()).map((r) => r.join(" "));
    check("the list of bookings shows Dana Okafor every state of her own: confirmed and rejected",
      rows.some((r) => /Workshop/.test(r) && /rejected/i.test(r)) && rows.some((r) => /Planning/.test(r) && /confirmed/i.test(r)), rows);
  });
  await as(who("jonas"), async (jonas) => {
    await jonas.openClass("Rooms policy");
    await jonas.openRow();
    const actions = await jonas.actions();
    await jonas.action("Add room");
    await jonas.fill("Name", "Dune");
    await jonas.fill("Capacity", 10);
    const r = await jonas.send("Add room");
    await jonas.openClass("Room");
    const rooms = (await jonas.rows()).map((x) => x[0]);
    check("Jonas Berg (rooms.admin) adds the room Dune through the form of the rooms policy; the list of rooms shows it",
      actions["Add room"] === true && r.status === 200 && rooms.some((x) => x.includes("Dune")), { actions, r, rooms });
  });
  await as(who("chen"), async (chen) => {
    await chen.openClass("Rooms policy");
    await chen.openRow();
    const actions = await chen.actions();
    check("a person with rooms.user is not offered Add room", actions["Add room"] !== true && actions.Calendar === true, actions);
  });
});

// ---- leave, beside rooms -------------------------------------------------------------------
const head = person(info.both[0].id);           // approver of leave, room manager of Cedar
const twoRoles = person(info.both[1].id);
const hr = info.hr_approver;
const plain = (e) => !info.both.some((b) => b.id === e.id) && e.id !== hr;
const reports = info.employees.filter((e) => plain(e) && e.approvers[0] === head.id);
const requester = info.employees.find((e) => plain(e) && e.approvers.length && plain(person(e.approvers[0])) && !info.employees.some((x) => x.approvers[0] === e.id));
const days = info.leave_days;

await steps("leave SCN-601/602 beside rooms", async () => {
  const approver = person(requester.approvers[0]);
  const emp = await signIn(requester);
  const mgr = await signIn(approver);
  try {
    const nav = await emp.classes();
    check(`${requester.name} (leave.employee) signs in: the navigation lists the classes of leave and none of rooms`,
      nav.includes("Employee") && nav.includes("Leave request") && names(nav, ROOMS).length === 0, nav);
    const before = await leave.balance(emp, "annual", requester.name);
    const r = await requestLeave(emp, requester, { type: "annual", from: days.first, to: days.last });
    made.request = r;
    check(`${requester.name} requests annual leave ${days.first} … ${days.last} through the generated form: pending, 2 days`,
      r.status === 200 && r.state === "pending" && Number(r.fields.days) === 2, r);
    await emp.shot("leave-request");
    const a = await leave.approve(mgr, r.slug);
    check(`${approver.name}, the manager, approves it from the inbox`, a.waits && a.status === 200, a);
    const after = await leave.openRequest(emp, r.slug);
    const balance = await leave.balance(emp, "annual", requester.name);
    check("the request is approved and the balance is 2 days lower", after.state === "approved" && before.balance - balance.balance === 2, { after: after.state, before, balance });
    const h = await emp.page.goto(`${info.url}#/o/${r.id}`).then(() => emp.page.locator("#detail-title").waitFor()).then(() => emp.history());
    check("the history of the request names who did what and when", leave.attributed(h) && h.length >= 2, h);
  } finally {
    await emp.close();
    await mgr.close();
  }
});

await steps("SCN-707 roles of both", async () => {
  const report = reports[0];
  const emp = await signIn(report);
  const chen = await signIn(who("chen"));
  const both = await signIn(head);
  try {
    const nav = await both.classes();
    check(`${head.name} holds leave.employee and rooms.user: ONE navigation lists the classes of both packages`,
      ["Employee", "Leave request", "Room", "Booking"].every((c) => nav.includes(c)), nav);
    await both.shot("both-navigation");
    const r = await requestLeave(emp, report, { type: "annual", from: days.first, to: days.last });
    const b = await book(chen, "Cedar", d4, "09:00", "10:00", "Quarter review");
    const box = await both.inbox();
    const step = box.items.find((t) => t.includes(r.slug));
    const decision = box.items.find((t) => t.includes("Quarter review"));
    check(`her ONE inbox shows the leave approval of ${report.name} and the decision on the booking of Cedar by Chen Wei together`,
      r.status === 200 && b.state === "pending" && step && decision && Object.entries(box.sections).some(([k, n]) => /^waiting for your approval$/i.test(k) && n === 2) && box.badge === 2, { r: r.status, b, box });
    await both.shot("both-inbox");
    const x = await both.decide("Quarter review", "Approve");
    const y = await both.decide(r.slug, "Approve");
    const end = await both.inbox();
    const booked = await decided(chen, b.id);
    const granted = await leave.openRequest(emp, r.slug);
    check("she approves both from the inbox: the booking is confirmed, the leave request approved, her inbox empty",
      x.status === 200 && y.status === 200 && booked.state === "confirmed" && granted.state === "approved" && end.items.length === 0, { x, y, booked: booked.state, granted: granted.state, end });
    const own = await book(both, "Atlas", d4, "14:00", "15:00", "Team sync");
    const bal = await leave.balance(both, "annual", head.name);
    check("in the same session she books a room and reads her own leave balance", own.state === "confirmed" && bal.status === 200 && Number.isFinite(bal.balance), { own, bal });
  } finally {
    await emp.close();
    await chen.close();
    await both.close();
  }
  await as(twoRoles, async (p) => {
    const nav = await p.classes();
    const b = await book(p, "Birch", d4, "11:00", "12:00", "Onboarding");
    const r = await requestLeave(p, twoRoles, { type: "annual", from: days.first, to: days.last });
    const inbox = await p.inbox();
    check(`${twoRoles.name} (leave.employee and rooms.user) books Birch and requests leave in one session; the request waits among his own`,
      ["Employee", "Room"].every((c) => nav.includes(c)) && b.state === "confirmed" && r.status === 200 && r.state === "pending"
      && inbox.items.some((t) => t.includes(r.slug)), { nav, b, r: { status: r.status, state: r.state, body: r.body }, inbox });
  });
});

await steps("SCN-707 across the packages", async () => {
  const report = reports[0];
  await as(who("chen"), async (chen) => {
    await chen.page.goto(`${info.url}#/o/${requester.object_id}`);
    await chen.settle();
    await chen.page.waitForTimeout(400);
    const a = chen.answer("/view");
    const shownName = await chen.page.getByRole("main").innerText();
    check("Chen Wei (rooms only) opens the address of the record of an employee: the Server answers 404 and the page shows nothing of it",
      a?.status === 404 && !shownName.includes(requester.name), { status: a?.status, shownName: shownName.slice(0, 200) });
    await chen.shot("across-not-found");
    await chen.page.goto(`${info.url}#/o/${made.request.id}`);
    await chen.settle();
    await chen.page.waitForTimeout(400);
    const q = chen.answer("/view");
    check("… and that of a leave request: 404", q?.status === 404, q?.status);
  });
  await as(report, async (emp) => {
    const nav = await emp.classes();
    await emp.page.goto(`${info.url}#/o/${info.rooms.rooms.Atlas}`);
    await emp.settle();
    await emp.page.waitForTimeout(400);
    const a = emp.answer("/view");
    await emp.page.goto(`${info.url}#/o/${made.b703}`);
    await emp.settle();
    await emp.page.waitForTimeout(400);
    const q = emp.answer("/view");
    const text = await emp.page.getByRole("main").innerText();
    check(`${report.name} (leave only): the navigation lists no class of rooms; the addresses of a room and of a booking answer 404 and show nothing`,
      names(nav, ROOMS).length === 0 && a?.status === 404 && q?.status === 404 && !text.includes("Offsite"), { nav, a: a?.status, q: q?.status });
  });
});

check(`every person signed in as a principal of their own (${signedIn.size} principals)`, signedIn.size >= 9, [...signedIn]);
await finish({ people: [...signedIn].sort() });

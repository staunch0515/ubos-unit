// The browser part of `rooms.py` (PH-4 part 3d, DEC-138 items 8 and 10): the generic
// improvements of the generated Web UI, walked with the `rooms` Buk.
//
//   node rooms.mjs info.json out.json [shots-dir]
//
// The pages are used by the roles and the labels they show; the client learns everything
// it shows from the Server. `rooms.py` starts the Server, runs this script and prints the
// checks.

import { Person, check, finish, info, steps } from "./lib.mjs";

const who = (id) => info.people[id];
const names = Object.values(info.people).map((p) => p.name);
const TIME = (hhmm) => new RegExp(`^Mar 1, 2027, ${hhmm} (AM|PM) UTC$`);

/** The table of the result on the page: the column heads and the rows as texts. */
async function records(p) {
  const table = p.page.getByRole("main").locator(".records table");
  await table.waitFor();
  const heads = (await table.locator("thead th").allInnerTexts()).map((t) => t.trim().toLowerCase());
  const rows = [];
  const trs = table.locator("tbody tr");
  for (let i = 0; i < (await trs.count()); i += 1) {
    const cells = (await trs.nth(i).locator("td").allInnerTexts()).map((t) => t.trim());
    rows.push(Object.fromEntries(heads.map((h, j) => [h, cells[j]])));
  }
  const links = await table.locator("tbody a").evaluateAll((l) => l.map((a) => ({ text: a.textContent, href: a.getAttribute("href") })));
  const times = await table.locator("tbody time").evaluateAll((l) => l.map((t) => t.getAttribute("datetime")));
  return { heads, rows, links, times, text: (await table.innerText()).replace(/\s+/g, " ") };
}

/** No identifier is shown to a person: no DID and no object identifier. */
const readable = (text) => !/did:|[0-9a-f]{8}-[0-9a-f]{4}-/.test(text);

async function policy(p) {
  await p.openClass("Rooms policy");
  await p.openRow();
}

await steps("principal picker", async () => {
  const jonas = await Person.signIn(who("jonas"));
  await policy(jonas);
  await jonas.action("Add room");
  await jonas.fill("Name", "Boardroom");
  await jonas.fill("Capacity", 16);
  const offered = await jonas.choose("Requires approval", "Yes");
  check("a yes-or-no parameter is chosen in the form (Yes, No; an optional one also nothing)",
    JSON.stringify(offered) === JSON.stringify(["—", "Yes", "No"]), offered);

  const field = jonas.field("Room manager");
  const input = field.locator("input").first();
  await input.click();
  const list = jonas.page.getByRole("listbox");
  // the list opens at once and says that it is loading; then the people arrive
  await list.getByRole("option", { name: names[0], exact: true }).waitFor();
  const people = (await list.getByRole("option").allInnerTexts()).map((t) => t.trim());
  check("the parameter of the room manager is a picker of people: it offers the people of the organisation by name, in the order of their names",
    names.every((n) => people.includes(n)) && JSON.stringify(people) === JSON.stringify([...people].sort()) && people.every(readable), people);
  await jonas.shot("3d-01-principal-picker");
  await input.fill("Ine");
  const narrowed = (await list.getByRole("option").allInnerTexts()).map((t) => t.trim());
  await list.getByRole("option", { name: "Ines Moreau", exact: true }).click();
  await list.waitFor({ state: "detached" });
  check("typing a part of a name narrows the people offered, and the person picked is shown by name",
    JSON.stringify(narrowed) === JSON.stringify(["Ines Moreau"]) && (await input.inputValue()) === "Ines Moreau", { narrowed, value: await input.inputValue() });
  await jonas.checked();
  await jonas.shot("3d-02-principal-picked");

  const asked = jonas.page.waitForRequest((q) => q.method() === "POST" && new URL(q.url()).pathname.endsWith("/execute"));
  const sent = await jonas.send("Add room");
  const params = (await asked).postDataJSON()?.params ?? {};
  check("the form sends the principal of the person picked, and the room is added",
    sent.status === 200 && params.manager === who("ines").principal && params.requires_approval === true, { sent, params });
  await jonas.page.getByRole("link", { name: "Open the result" }).click();
  await jonas.page.locator("#detail-title").waitFor();
  await jonas.settle();
  const room = await jonas.fields();
  check("the page of the room names its room manager by name", room["room manager"] === "Ines Moreau" && room["requires approval"] === "Yes", room);
  await jonas.shot("3d-03-room-with-manager");

  await jonas.openClass("Room");
  const rows = await jonas.rows();
  const board = rows.find((r) => r.includes("Boardroom")) ?? [];
  check("the list of rooms names the room manager by name", board.includes("Ines Moreau") && rows.flat().every(readable), rows);
  await jonas.shot("3d-04-room-list");

  // the same picker on a room that has no manager yet
  await jonas.openRow("Atlas");
  await jonas.action("Set approval");
  const again = jonas.field("Room manager").locator("input").first();
  await again.click();
  await jonas.page.getByRole("listbox").getByRole("option", { name: names[0], exact: true }).waitFor();
  const offeredAgain = await jonas.page.getByRole("listbox").getByRole("option").count();
  check("the picker is the widget of every parameter that names it: the port that sets the approval of a room offers the people as well",
    offeredAgain === people.length, { offeredAgain, people: people.length });
  await jonas.page.keyboard.press("Escape");
  await jonas.close();
});

await steps("a result that is one record", async () => {
  const grace = await Person.signIn(who("grace"));
  await grace.openClass("Room");
  await grace.openRow("Boardroom");
  await grace.action("Book");
  await grace.fill("Title", "Board preparation");
  await grace.fill("Start", `${info.day}T13:00`);
  await grace.fill("End", `${info.day}T14:00`);
  const sent = await grace.send("Book");
  const o = await grace.outcome();
  check("the result of a booking shows its times with hours and minutes, the requester and the person it is assigned to by name",
    sent.status === 200 && TIME("01:00").test(o.fields.start ?? "") && TIME("02:00").test(o.fields.end ?? "")
    && o.fields.requester === "Grace Kim" && o.fields.decider === "Ines Moreau" && o.fields.booking === "Board preparation"
    && Object.values(o.fields).every(readable), { sent, o });
  await grace.shot("3d-05-booking-result");
  await grace.close();
});

await steps("calendar", async () => {
  const chen = await Person.signIn(who("chen"));
  await policy(chen);
  await chen.action("Calendar");
  const from = await chen.field("From").locator("input").first().inputValue();
  const to = await chen.field("To").locator("input").first().inputValue();
  check(`the days of the calendar are prefilled with today, the date of the clock of the Server (${info.day})`,
    from === info.day && to === info.day, { from, to });
  await chen.shot("3d-06-calendar-form-today");

  const asked = chen.page.waitForRequest((q) => q.method() === "POST" && new URL(q.url()).pathname.endsWith("/execute"));
  const sent = await chen.send("Calendar");
  const params = (await asked).postDataJSON()?.params ?? {};
  check("the form sends the prefilled days as they are shown", sent.status === 200 && params.from_day === info.day && params.to_day === info.day, { sent, params });
  const t = await records(chen);
  check("the calendar is a table whose column heads are the labels the port declares for its result",
    JSON.stringify(t.heads) === JSON.stringify(["start", "end", "room", "booking", "requester", "status"]), t.heads);
  check("the table has a row for each booking of the day, in the order of the result",
    t.rows.length === 4 && JSON.stringify(t.rows.map((r) => r.room)) === JSON.stringify(["Atlas", "Birch", "Boardroom", "Birch"]), t.rows);
  check("the times are shown with hours and minutes",
    TIME("09:00").test(t.rows[0]?.start ?? "") && TIME("10:00").test(t.rows[0]?.end ?? "") && TIME("11:30").test(t.rows[1]?.end ?? "")
    && TIME("02:15").test(t.rows[3]?.start ?? "") && t.times.length === 8 && t.times.every((x) => /T\d\d:\d\d:00\.000000Z$/.test(x ?? "")), t);
  check("a booking is a link with its title that opens the booking",
    JSON.stringify(t.links.map((l) => l.text)) === JSON.stringify(["Stand-up", "Design review", "Board preparation", "Supplier call"])
    && t.links.every((l) => /^#\/o\/[0-9a-f-]{36}$/.test(l.href ?? "")), t.links);
  check("the requester is shown by the display name of the person, the state in words, and no identifier is shown",
    JSON.stringify(t.rows.map((r) => r.requester)) === JSON.stringify(["Chen Wei", "Dana Okafor", "Grace Kim", "Chen Wei"])
    && JSON.stringify(t.rows.map((r) => r.status)) === JSON.stringify(["Confirmed", "Confirmed", "Pending", "Confirmed"]) && readable(t.text), t);
  await chen.shot("3d-07-calendar-table");

  await chen.page.getByRole("main").locator(".records").getByRole("link", { name: "Design review" }).click();
  await chen.page.locator("#detail-title").waitFor();
  await chen.settle();
  const b = await chen.fields();
  check("the link of a row opens the booking, whose page shows the same times and names",
    TIME("10:00").test(b.start ?? "") && b.requester === "Dana Okafor" && b.room === "Birch", b);
  await chen.close();
});

await steps("a result without a declared shape", async () => {
  const chen = await Person.signIn(who("chen"));
  await policy(chen);
  await chen.action("My bookings");
  const sent = await chen.send("My bookings");
  const t = await records(chen);
  check("a list of records whose port declares no shape is a table too: the column heads are the names of the members, in the order of the answer",
    sent.status === 200 && JSON.stringify(t.heads) === JSON.stringify(["booking", "end", "requester", "room", "start", "state", "title"]), t.heads);
  check("its values are shown by their form: instants with hours and minutes, the booking as a link with its title, the requester by name",
    t.rows.length === 2 && TIME("09:00").test(t.rows[0]?.start ?? "") && TIME("03:00").test(t.rows[1]?.end ?? "")
    && t.rows.every((r) => r.requester === "Chen Wei") && JSON.stringify(t.links.map((l) => l.text)) === JSON.stringify(["Stand-up", "Supplier call"])
    && readable(t.text), t);
  await chen.shot("3d-08-records-without-shape");
  await chen.close();
});

await finish();

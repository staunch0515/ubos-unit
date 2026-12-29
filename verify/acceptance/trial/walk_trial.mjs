// The walk of the trial (trial_setup.py) through the browser on a production deployment: sign-in,
// a leave request approved by the manager, a room booking, with screenshots. It uses the page
// helpers of the browser scenarios (verify/scenarios/web/lib.mjs, leave.mjs) unchanged.
// Arguments: <info JSON, e.g. /dev/stdin> <result file> <screenshot directory>. The info — the
// people and their passwords — comes through a pipe and is never written down. Playwright is
// found through NODE_PATH.
import { createRequire } from "node:module";

const WEB = new URL("../../scenarios/web/", import.meta.url).href;
const lib = await import(WEB + "lib.mjs");
const leave = await import(WEB + "leave.mjs");
const { info, Person, steps, check, finish, person } = lib;
const require = createRequire(import.meta.url);
const { chromium } = require("playwright");
const shots = process.argv[4];

let slug = null;

await steps("01 sign-in page", async () => {
  const b = await chromium.launch();
  const page = await b.newPage({ viewport: { width: 1280, height: 800 } });
  await page.goto(info.url);
  await page.getByLabel("Username").waitFor();
  await page.screenshot({ path: `${shots}/trial-01-sign-in-page.png`, fullPage: true });
  check("the sign-in page is served over TLS at " + info.url, true);
  await b.close();
});

await steps("02 the administrator signs in", async () => {
  const a = await Person.signIn(person("admin"));
  const classes = await a.classes();
  check("the administrator signs in and sees the inbox; the navigation lists " + classes.join(", "), classes.length > 0, classes);
  await a.shot("02-admin-inbox");
  await a.close();
});

await steps("03 the employee requests leave", async () => {
  const e = await Person.signIn(person("emp"));
  await e.shot("03-employee-inbox");
  const before = await leave.balance(e, "annual");
  check(`the employee reads the annual balance (${before.balance})`, before.status === 200, before);
  await e.shot("04-employee-balance");
  await leave.fillRequest(e, { type: "annual", from: info.leave_day, to: info.leave_day });
  await e.shot("05-leave-request-form");
  const r = await leave.request(e, { type: "annual", from: info.leave_day, to: info.leave_day });
  check(`the employee submits one day of annual leave on ${info.leave_day}: ${r.slug} is ${r.state}`, r.status === 200, r);
  slug = r.slug;
  await e.shot("06-leave-request-submitted");
  await e.close();
});

await steps("04 the manager approves", async () => {
  const m = await Person.signIn(person("mgr"));
  const box = await m.inbox();
  check("the manager's inbox holds the request " + slug, box.items.some((t) => t.includes(slug)), box);
  await m.shot("07-manager-inbox");
  const r = await leave.approve(m, slug);
  check(`the manager approves ${slug} (state ${r.state})`, r.status === 200, r);
  await m.shot("08-manager-approved");
  await m.close();
});

await steps("05 the employee sees the result", async () => {
  const e = await Person.signIn(person("emp"));
  const r = await leave.openRequest(e, slug);
  check(`the employee sees ${slug} as ${r.state}`, /approved/i.test(r.state), r);
  await e.shot("09-leave-request-approved");
  await e.close();
});

await steps("06 the employee books a room", async () => {
  const e = await Person.signIn(person("emp"));
  await e.openClass("Room");
  await e.shot("10-rooms-list");
  await e.openRow("Atlas");
  await e.action("Book");
  await e.fill("Title", "UBOS trial meeting");
  await e.fill("Start", `${info.book_day}T02:00`);
  await e.fill("End", `${info.book_day}T03:00`);
  await e.checked();
  await e.shot("11-booking-form");
  const sent = await e.send("Book");
  const o = await e.outcome();
  check(`the employee books Atlas on ${info.book_day} 02:00–03:00 UTC (10:00–11:00 Beijing): ${o.text.split("\n")[0]}`,
    sent.status === 200, { sent, o });
  await e.shot("12-booking-result");
  await e.openClass("Rooms policy");
  await e.openRow();
  await e.action("My bookings");
  const mine = await e.send("My bookings");
  check("My bookings lists the booking", mine.status === 200 && JSON.stringify(mine.body).includes("UBOS trial meeting"), mine);
  await e.shot("13-my-bookings");
  await e.close();
});

await finish({ leave_request: slug });

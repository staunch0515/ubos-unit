// The browser part of `several_roles.py --browser` (PH-4 step 4, DEC-140 item 3): people
// sign in to the generated Web UI in Chromium; a person who holds a role of each of two
// Buks sees the roles beside the name, the classes of both in the navigation and their
// lists, a person with one role those of the own Buk only.
//
//   NODE_PATH=/opt/node-tools/node_modules node several_roles.mjs info.json
//
// The description names the address, the people with what each is expected to see, and
// nothing of it is known to the client. It prints one JSON line: `{checks: [{check, ok, detail}]}`.

import { createRequire } from "node:module";
import { readFileSync } from "node:fs";

const require = createRequire(import.meta.url);
const { chromium } = require("playwright");

const info = JSON.parse(readFileSync(process.argv[2], "utf8"));
const browser = await chromium.launch();
const checks = [];
const check = (what, ok, detail) => checks.push({ check: what, ok: Boolean(ok), detail: ok ? null : JSON.stringify(detail).slice(0, 900) });

for (const who of info.people) {
  const context = await browser.newContext({ viewport: { width: 1280, height: 800 } });
  const page = await context.newPage();
  const problems = [];
  page.on("pageerror", (e) => problems.push(e.message));
  try {
    await page.goto(info.url);
    await page.getByLabel("Username").fill(who.username);
    await page.getByLabel("Password").fill(who.password);
    await page.getByRole("button", { name: "Sign in" }).click();
    await page.getByRole("heading", { name: "Inbox" }).waitFor();
    const roles = (await page.locator("header .who .hint").first().textContent()) ?? "";
    check(`browser: ${who.name} is signed in and the page names ${who.roles.length > 1 ? "the roles" : "the role"} ${who.roles.join(", ")}`,
      roles.trim() === who.roles.join(", "), roles);
    const nav = page.getByRole("navigation", { name: "Navigation" });
    await nav.locator(`a[href="#/c/${who.sees[0]}"]`).waitFor();
    const links = await nav.locator("a").evaluateAll((l) => l.map((a) => a.getAttribute("href")));
    const has = (c) => links.includes(`#/c/${c}`);
    check(`browser: the navigation of ${who.name} offers ${who.sees.join(", ")}${who.hidden.length ? " and not " + who.hidden.join(", ") : ""}`,
      who.sees.every(has) && !who.hidden.some(has), links);
    for (const [cls, least] of Object.entries(who.lists)) {
      await nav.locator(`a[href="#/c/${cls}"]`).click();
      await page.locator("main table tbody tr").first().waitFor();
      const rows = await page.locator("main table tbody tr").count();
      check(`browser: ${who.name} opens the list of ${cls} and sees its rows`, rows >= least, { rows, least });
    }
    check(`browser: no script error on the pages of ${who.name}`, problems.length === 0, problems);
  } catch (e) {
    check(`browser: the pages of ${who.name} are walked`, false, String(e));
  }
  await context.close();
}
await browser.close();
console.log(JSON.stringify({ checks }));

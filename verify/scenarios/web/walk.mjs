// The browser check of PH-3 step 5 (DEC-122), by hand with Playwright: an employee signs
// in and submits a request through the generated form, the approver approves it from the
// inbox, and the history of the request is read. Screenshots go to the output directory.
//
//   python3 verify/scenarios/web/setup.py --keep --info /tmp/web.json &
//   NODE_PATH=/opt/node-tools/node_modules node verify/scenarios/web/walk.mjs /tmp/web.json verify/reports/ph3-5
//
// The script reads the organisation from the description setup.py writes; what it types
// into the form is data of the sample (a leave type, two days), not of the client.

import { createRequire } from "node:module";
import { readFileSync } from "node:fs";

const require = createRequire(import.meta.url);
const { chromium } = require("playwright");

const info = JSON.parse(readFileSync(process.argv[2], "utf8"));
const out = process.argv[3] ?? ".";
const employee = info.employees.find((e) => e.id === "E03");
const approver = info.employees.find((e) => e.id === employee.approvers[0]);
// two days of leave and a later day: those of the sample, or the ones the description
// names (a deployment without a test clock takes days of the year of the run)
const days = info.walk ?? { first: "2027-03-10", last: "2027-03-11", later: "2027-03-12" };

const browser = await chromium.launch();
// a deployment with TLS whose certificate authority the browser does not know (the test
// authority of verify/ops/ph3-6/run.py) says so in its description
const tls = info.ignore_https_errors === true ? { ignoreHTTPSErrors: true } : {};
const problems = [];
let shot = 0;

async function open(width = 1280, height = 800) {
  const context = await browser.newContext({ viewport: { width, height }, deviceScaleFactor: 1, ...tls });
  const page = await context.newPage();
  // the form is sent once with a wrong period: that refusal (422) is expected
  page.on("console", (m) => m.type() === "error" && !m.text().includes("422") && problems.push(`console: ${m.text()}`));
  page.on("pageerror", (e) => problems.push(`page: ${e.message}`));
  return page;
}

async function snap(page, name) {
  shot += 1;
  await page.waitForTimeout(250);
  await page.screenshot({ path: `${out}/${String(shot).padStart(2, "0")}-${name}.png`, fullPage: true });
}

async function signIn(page, who) {
  await page.goto(info.url);
  await page.getByLabel("Username").fill(who.username);
  await page.getByLabel("Password").fill(who.password);
}

// 1. the employee signs in
let page = await open();
await signIn(page, employee);
await snap(page, "sign-in");
await page.getByRole("button", { name: "Sign in" }).click();
await page.getByRole("heading", { name: "Inbox" }).waitFor();
await snap(page, "employee-inbox-empty");

// 2. the list of the class of the own record, its detail with the action bar
await page.getByRole("navigation").getByRole("link", { name: "Employee", exact: true }).click();
await page.getByRole("table").waitFor();
await snap(page, "employee-list");
await page.getByRole("table").getByRole("link").first().click();
await page.getByRole("toolbar", { name: "Actions" }).waitFor();
await snap(page, "employee-detail-actions");

// 3. the form of the port: errors per field from the Server, then valid values
await page.getByRole("button", { name: "Request", exact: true }).click();
await page.getByRole("heading", { name: "Request" }).waitFor();
await page.getByLabel(/^Leave type/).fill("annual");
await page.getByLabel(/^First day/).fill(days.later);
await page.getByLabel(/^Last day/).fill(days.first);
await page.getByLabel(/^Last day/).blur();
await page.waitForTimeout(700);
await page.getByRole("button", { name: "Request", exact: true }).click();
// the refusal names the two days: its reason is shown below each of them (part 5c, DEC-123)
await page.locator("form .field .error").first().waitFor();
await snap(page, "request-form-errors");
await page.getByLabel(/^First day/).fill(days.first);
await page.getByLabel(/^Last day/).fill(days.last);
await page.waitForTimeout(700);
await snap(page, "request-form-valid");
await page.getByRole("button", { name: "Request", exact: true }).click();
await page.getByText("Done.").waitFor();
await snap(page, "request-sent");
await page.getByRole("link", { name: "Open the result" }).click();
await page.getByRole("link", { name: "History" }).waitFor();
const request = page.url().split("/o/")[1];
await snap(page, "request-detail-submitted");
await page.getByRole("navigation").getByRole("link", { name: /^Inbox/ }).click();
await page.getByRole("heading", { name: "Inbox" }).waitFor();
await snap(page, "employee-inbox-requested");
await page.getByRole("button", { name: "Sign out" }).click();
await page.getByRole("heading", { name: "Sign in" }).waitFor();

// 4. the approver signs in and approves from the inbox
page = await open();
await signIn(page, approver);
await page.getByRole("button", { name: "Sign in" }).click();
await page.getByRole("heading", { name: /Waiting for your approval/ }).waitFor();
await page.getByRole("navigation").getByRole("link", { name: "Employee", exact: true }).waitFor();
await snap(page, "approver-inbox");
await page.getByRole("button", { name: "Reject" }).click();
// Reject of a leave step is the request's own Decline: it asks first (DEC-135)
await page.getByRole("alert").getByText(/^Reject /).waitFor();
await snap(page, "approver-reject-confirm");
await page.getByRole("button", { name: "Back" }).click();
await page.getByRole("button", { name: "Approve" }).click();
await page.getByText("Approved.").waitFor();
await snap(page, "approver-approved");
// the step the approver decided, with who approved it
await page.getByRole("navigation").getByRole("link", { name: /step/i }).click();
await page.getByRole("table").getByRole("link").first().click();
await page.getByRole("link", { name: "History" }).click();
await page.getByText(/Approved by/).waitFor();
await snap(page, "approver-step-history");

await page.getByRole("button", { name: "Sign out" }).click();

// 5. the requester reads the request and its history
page = await open();
await signIn(page, employee);
await page.getByRole("button", { name: "Sign in" }).click();
await page.getByRole("heading", { name: "Inbox" }).waitFor();
await page.goto(`${info.url}#/o/${request}`);
await page.getByRole("link", { name: "History" }).waitFor();
await snap(page, "request-detail-approved");
await page.getByRole("link", { name: "History" }).click();
await page.getByRole("heading", { name: "History" }).waitFor();
await snap(page, "request-history");
await page.getByRole("navigation").getByRole("link", { name: /request/i }).first().click();
await page.getByRole("table").waitFor();
await snap(page, "request-list");

// 6. the same screens on a narrow screen and in the dark theme
const narrow = await browser.newContext({ viewport: { width: 390, height: 800 }, deviceScaleFactor: 1, colorScheme: "dark", ...tls });
page = await narrow.newPage();
await signIn(page, employee);
await page.getByRole("button", { name: "Sign in" }).click();
await page.getByRole("heading", { name: "Inbox" }).waitFor();
await page.goto(`${info.url}#/o/${request}/history`);
await page.getByRole("heading", { name: "History" }).waitFor();
await snap(page, "narrow-dark-history");

await browser.close();
console.log(JSON.stringify({ request, screenshots: shot, problems }, null, 1));
process.exit(problems.length ? 1 : 0);

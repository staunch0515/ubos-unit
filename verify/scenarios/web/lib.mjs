// What the browser scenarios share: a browser, a page per signed-in person, the steps a
// person takes in the generated Web UI — by the roles and the labels on the screen — and
// the record of the checks. Nothing here names a class, a field or a port: the scenario
// scripts pass the labels the pages show.

import { createRequire } from "node:module";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";

const require = createRequire(import.meta.url);
const { chromium } = require("playwright");

export const info = JSON.parse(readFileSync(process.argv[2], "utf8"));
const outFile = process.argv[3];
const shots = process.argv[4];
if (shots) mkdirSync(shots, { recursive: true });

const browser = await chromium.launch();
const results = [];          // {scenario, check, ok, detail}
const problems = [];         // console errors and page errors nobody expected
const sources = new Set();   // the `view.source` of every view payload the pages received
let declared = 0;            // view payloads that came from a declared view
let current = "";

export const person = (id) => info.employees.find((e) => e.id === id);

export function scenario(id) {
  current = id;
  console.log(`-- ${id}`);
}

export function check(what, ok, detail) {
  results.push({ scenario: current, check: what, ok: !!ok, detail: ok ? undefined : detail });
  console.log(`   ${ok ? "ok  " : "FAIL"} ${what}${ok ? "" : ` :: ${JSON.stringify(detail ?? null).slice(0, 600)}`}`);
  return !!ok;
}

/** Run the steps of a scenario; a step that breaks is a failed check, not the end of the run. */
export async function steps(id, fn) {
  scenario(id);
  try {
    await fn();
  } catch (e) {
    check(`the steps of ${id} complete`, false, String(e?.message ?? e).slice(0, 800));
  }
}

// ---- the Server beside the browser: the administrator and the test clock ------------------
let adminToken;

export async function api(method, path, body, token) {
  const r = await fetch(info.base + path, {
    method,
    headers: { "content-type": "application/json", "ubtp-tenant": info.tenant, ...(token ? { authorization: `Bearer ${token}` } : {}) },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  return { status: r.status, body: await r.json().catch(() => null) };
}

export async function admin(method, path, body) {
  if (!adminToken) {
    const r = await api("POST", "/api/v1/identity/sign-in", info.admin);
    adminToken = r.body.token;
  }
  return api(method, path, body, adminToken);
}

/** Set the test clock to a day (09:00 UTC, or the instant given) and run the work due. */
export async function day(date) {
  const at = date.includes("T") ? date : `${date}T09:00:00.000000Z`;
  const r = await admin("POST", "/api/v1/admin/clock", { set: at, run: true });
  if (r.status !== 200) throw new Error(`the clock at ${date}: ${r.status} ${JSON.stringify(r.body)}`);
  console.log(`   [clock ${at.slice(0, 16)}]`);
}

// ---- a person at the browser ------------------------------------------------------------
export class Person {
  constructor(who, page, context) {
    this.who = who;
    this.page = page;
    this.context = context;
    this.answers = [];   // the answers of the UI routes: {path, status, body}
  }

  static async signIn(who, { width = 1280, height = 800 } = {}) {
    // `ignore_https_errors`: a Server behind the certificate of a test authority (the
    // rehearsal of the acceptance checklists on a simulated host)
    const context = await browser.newContext({
      viewport: { width, height }, deviceScaleFactor: 1, ignoreHTTPSErrors: info.ignore_https_errors === true,
    });
    const page = await context.newPage();
    const p = new Person(who, page, context);
    page.on("console", (m) => {
      // a refusal the scenario asks for is answered 403, 404, 409 (a guard or the logic
      // of a port refuses the call) or 422
      if (m.type() === "error" && !/\b(403|404|409|422)\b/.test(m.text())) problems.push(`${who.username}: console: ${m.text()}`);
    });
    page.on("pageerror", (e) => problems.push(`${who.username}: page: ${e.message}`));
    page.on("response", async (r) => {
      const url = new URL(r.url());
      if (!url.pathname.startsWith("/api/v1/")) return;
      const body = await r.json().catch(() => null);
      p.answers.push({ path: url.pathname + url.search, status: r.status(), body });
      const source = body?.view?.source;
      if (source) {
        sources.add(source);
        if (source !== "generated") declared += 1;
      }
    });
    await page.goto(info.url);
    await page.getByLabel("Username").fill(who.username);
    await page.getByLabel("Password").fill(who.password);
    await page.getByRole("button", { name: "Sign in" }).click();
    await page.getByRole("heading", { name: "Inbox", level: 1 }).waitFor();
    await page.getByRole("navigation").getByRole("link", { name: /^Inbox/ }).waitFor();
    await p.settle();
    return p;
  }

  async close() {
    await this.context.close();
  }

  /** Wait until the page has what it asked for. */
  async settle() {
    await this.page.waitForLoadState("networkidle");
    await this.page.getByText("Loading…").first().waitFor({ state: "detached" }).catch(() => undefined);
  }

  async shot(name) {
    if (!shots) return;
    await this.page.waitForTimeout(200);
    await this.page.screenshot({ path: `${shots}/${info.backend}-${name}.png`, fullPage: true });
  }

  /** The last answer of a UI route whose path ends with `tail`. */
  answer(tail) {
    return [...this.answers].reverse().find((a) => a.path.split("?")[0].endsWith(tail));
  }

  /** The token of the session of this tab: for the calls a page offers no button for. */
  async token() {
    return this.page.evaluate(() => {
      for (let i = 0; i < sessionStorage.length; i += 1) {
        try {
          const v = JSON.parse(sessionStorage.getItem(sessionStorage.key(i)));
          if (v?.token) return v.token;
        } catch { /* not the session */ }
      }
      return null;
    });
  }

  // -- the navigation
  /** The labels of the classes the navigation lists. */
  async classes() {
    const nav = this.page.getByRole("navigation");
    const all = await nav.getByRole("link").allInnerTexts();
    return all.map((t) => t.trim()).filter((t) => !/^Inbox/.test(t));
  }

  async openClass(label) {
    await this.page.getByRole("navigation").getByRole("link", { name: label, exact: true }).click();
    await this.page.getByRole("heading", { name: label, level: 1 }).waitFor();
    await this.page.getByRole("status").filter({ hasText: /shown/ }).waitFor();
    await this.settle();
  }

  /** The rows of the list on the page, as the texts of their cells. */
  async rows() {
    const rows = this.page.locator("table.grid tbody tr");
    const out = [];
    for (let i = 0; i < (await rows.count()); i += 1) {
      out.push((await rows.nth(i).locator("th, td").allInnerTexts()).map((t) => t.trim()));
    }
    return out;
  }

  /** Open the row of the list that holds a text (the first row without one). */
  async openRow(text) {
    const rows = this.page.locator("table.grid tbody tr");
    const row = text === undefined ? rows.first() : rows.filter({ hasText: text }).first();
    await row.getByRole("link").first().click();
    await this.page.locator("#detail-title").waitFor();
    await this.settle();
  }

  async openObject(id) {
    await this.page.goto(`${info.url}#/o/${id}`);
    await this.page.locator("#detail-title").waitFor();
    await this.settle();
  }

  // -- a record
  /** The fields of the record on the page: label → text. The page lists the fields in the
   *  order of their declaration; of two fields with one label the first is given. */
  async fields(scope) {
    const root = scope ?? this.page.getByRole("main");
    const out = {};
    const items = root.locator("dl.fields > div");
    for (let i = 0; i < (await items.count()); i += 1) {
      const label = (await items.nth(i).locator("dt").innerText()).trim().toLowerCase();
      if (!(label in out)) out[label] = (await items.nth(i).locator("dd").innerText()).trim();
    }
    return out;
  }

  /** The labels of the fields of the record on the page, in the order the page shows
   *  them, in lower case like the keys of `fields`. */
  async labels() {
    return (await this.page.getByRole("main").locator("dl.fields > div > dt").allInnerTexts()).map((t) => t.trim().toLowerCase());
  }

  /** The headers of the columns of the list on the page, in lower case. */
  async columns() {
    return (await this.page.locator("table.grid thead th").allInnerTexts()).map((t) => t.replace(/[▲▼]/g, "").trim().toLowerCase());
  }

  /** The status badge beside the title of the record. */
  async status() {
    const badge = this.page.locator(".page-head h1 .badge");
    return (await badge.count()) ? (await badge.first().innerText()).trim().toLowerCase() : "";
  }

  /** The actions of the record: label → whether it can be used. */
  async actions() {
    const out = {};
    const bar = this.page.getByRole("toolbar", { name: "Actions" });
    if (!(await bar.count())) return out;
    const buttons = bar.getByRole("button");
    for (let i = 0; i < (await buttons.count()); i += 1) {
      const b = buttons.nth(i);
      out[(await b.innerText()).trim()] = await b.isEnabled();
    }
    return out;
  }

  /** Press an action of the record: the form of the port opens. */
  async action(label) {
    await this.page.getByRole("toolbar", { name: "Actions" }).getByRole("button", { name: label, exact: true }).click();
    await this.page.locator("#port-title").waitFor();
    await this.settle();
  }

  // -- a form
  /** The field of the form with a label. */
  field(label) {
    // the caption of a field is its first element: a label, or the label of a select
    return this.page.locator("form .field").filter({ has: this.page.locator("css=:first-child", { hasText: new RegExp(`^${label}`) }) }).first();
  }

  async fill(label, value) {
    const field = this.field(label).locator("input").first();
    await field.fill(String(value));
    await field.blur();
  }

  /** Choose a value of a select; gives the options it offered. */
  async choose(label, value) {
    await this.field(label).getByRole("button").click();
    const list = this.page.getByRole("listbox");
    await list.waitFor();
    const options = (await list.getByRole("option").allInnerTexts()).map((t) => t.trim());
    await list.getByRole("option", { name: value, exact: true }).click();
    await list.waitFor({ state: "detached" });
    return options;
  }

  /** The error shown at a field (below its input), or "". */
  async errorAt(label) {
    const e = this.field(label).locator(".error");
    return (await e.count()) ? (await e.first().innerText()).trim() : "";
  }

  /** The errors shown above the form, of no field. */
  async formErrors() {
    return (await this.page.locator("form .error.banner").allInnerTexts()).map((t) => t.trim());
  }

  /** Wait for the answer of the live check of the form. */
  async checked() {
    await this.page.waitForTimeout(450);
    await this.settle();
  }

  /** Send the form by its button; waits for the answer of the Server. */
  async send(label) {
    const done = this.page.waitForResponse((r) => r.request().method() === "POST" && /\/(execute|save)$/.test(new URL(r.url()).pathname));
    await this.page.locator("form").getByRole("button", { name: label }).click();
    const r = await done;
    await this.settle();
    return { status: r.status(), body: await r.json().catch(() => null) };
  }

  /** What the page of a port says after it ran: the text and the result as fields. */
  async outcome() {
    const box = this.page.getByRole("main").getByRole("status").first();
    await box.waitFor();
    return { text: (await box.innerText()).trim(), fields: await this.fields(box) };
  }

  // -- the inbox
  async inbox() {
    // a page that is not the inbox opens it, which loads it; the inbox itself is loaded again
    if (await this.page.locator("#inbox-title").count()) await this.page.reload();
    else await this.page.getByRole("navigation").getByRole("link", { name: /^Inbox/ }).click();
    await this.page.getByRole("heading", { name: "Inbox", level: 1 }).waitFor();
    await this.page.locator("main h2.label, main p.empty").first().waitFor();
    await this.settle();
    const sections = {};
    for (const h of await this.page.getByRole("main").locator("h2.label").allInnerTexts()) {
      const m = /^(.*?)\s*\((\d+)\)$/.exec(h.trim());
      if (m) sections[m[1]] = Number(m[2]);
    }
    const badge = this.page.getByRole("navigation").locator(".count");
    return {
      sections,
      badge: (await badge.count()) ? Number((await badge.innerText()).trim()) : 0,
      items: (await this.page.getByRole("main").locator("li.item").allInnerTexts()).map((t) => t.replace(/\s+/g, " ").trim()),
    };
  }

  /** The item of the inbox that holds a text. */
  item(text) {
    return this.page.getByRole("main").locator("li.item").filter({ hasText: text }).first();
  }

  /** Decide the item of the inbox that holds a text by a button of it. */
  async decide(text, button) {
    const done = this.page.waitForResponse((r) => /\/api\/v1\/pending\//.test(r.url()) && r.request().method() === "POST");
    await this.item(text).getByRole("button", { name: button, exact: true }).click();
    const r = await done;
    // the page says what was done and loads the inbox again
    if (r.ok()) await this.page.getByRole("main").locator("p.done").waitFor();
    await this.settle();
    return { status: r.status(), body: await r.json().catch(() => null) };
  }

  /**
   * Reject or withdraw the item of the inbox that holds a text (DEC-135): the button asks
   * first and sends nothing; the same button of the question acts. Gives the question,
   * the number of decisions sent before the answer, the route the answer went to and its
   * status.
   */
  async confirmed(text, button, shot) {
    const decision = (url) => /\/api\/v1\/pending\/|\/execute$/.test(new URL(url).pathname);
    const sent = [];
    const listen = (q) => { if (q.method() === "POST" && decision(q.url())) sent.push(q.url()); };
    this.page.on("request", listen);
    const item = this.item(text);
    await item.getByRole("button", { name: button, exact: true }).click();
    const panel = item.locator(".decide");
    await panel.locator(".confirm").waitFor();
    await this.settle();
    const question = (await panel.locator(".confirm").innerText()).replace(/\s+/g, " ").trim();
    const inputs = await panel.locator("input").count();
    const early = sent.length;
    if (shot) await this.shot(shot);
    const done = this.page.waitForResponse((r) => r.request().method() === "POST" && decision(r.url()));
    await panel.getByRole("button", { name: button, exact: true }).click();
    const r = await done;
    if (r.ok()) await this.page.getByRole("main").locator("p.done").waitFor();
    await this.settle();
    this.page.off("request", listen);
    return {
      question, inputs, early, route: new URL(r.url()).pathname, status: r.status(),
      said: r.ok() ? (await this.page.getByRole("main").locator("p.done").innerText()).trim() : "",
      body: await r.json().catch(() => null),
    };
  }

  // -- the history
  /** The timeline of the record on the page, oldest change first. */
  async history() {
    await this.page.getByRole("main").getByRole("link", { name: "History", exact: true }).first().click();
    await this.page.locator("ol.timeline, p.empty").first().waitFor();
    await this.settle();
    const out = [];
    const items = this.page.locator("ol.timeline > li");
    for (let i = 0; i < (await items.count()); i += 1) {
      const li = items.nth(i);
      out.push({
        when: (await li.locator("time").first().getAttribute("dateTime")) ?? "",
        what: (await li.locator(".what > p").first().innerText()).replace(/\s+/g, " ").trim(),
        approvals: (await li.locator("p.approval").allInnerTexts()).map((t) => t.trim()),
        changes: (await li.locator("table.changes tbody tr").allInnerTexts()).map((t) => t.replace(/\s+/g, " ").trim()),
      });
    }
    // the page shows the newest change first; the scenarios read it in the order of time
    return out.sort((a, b) => (a.when < b.when ? -1 : a.when > b.when ? 1 : 0));
  }
}

/** Do something as a person, signed in for it alone. */
export async function as(id, fn) {
  const p = await Person.signIn(person(id));
  try {
    return await fn(p);
  } finally {
    await p.close();
  }
}

/** Write the results and leave: the exit code says whether every check passed. */
export async function finish(extra = {}) {
  await browser.close();
  const failed = results.filter((r) => !r.ok);
  const out = {
    backend: info.backend, checks: results, passed: results.length - failed.length, failed: failed.length,
    views: { sources: [...sources].sort(), declared }, problems, ...extra,
  };
  if (outFile) writeFileSync(outFile, `${JSON.stringify(out, null, 1)}\n`);
  process.exit(failed.length === 0 ? 0 : 1);
}

export function viewSources() {
  return { sources: [...sources].sort(), declared };
}

export function unexpected() {
  return [...problems];
}

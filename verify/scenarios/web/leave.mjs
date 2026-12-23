// What the scenarios of the leave system share on top of lib.mjs: the steps of a person
// in the pages the Web UI generates for the `leave` Buk, by the labels those pages show.
// The names of the Buk live here and in the scenario scripts — never in the client.

import { api, check, info } from "./lib.mjs";

/** The detail of an employee: the own record, or the one HR picks by name. */
export async function employee(p, name) {
  await p.openClass("Employee");
  await p.openRow(name);
}

/** The balance of a leave type, read through the form of the port Balance. */
export async function balance(p, type, name) {
  await employee(p, name);
  await p.action("Balance");
  await p.fill("Leave type", type);
  const r = await p.send("Balance");
  const o = await p.outcome();
  if (r.status !== 200) return { status: r.status };
  return { status: 200, balance: Number(o.fields.balance), reserved: Number(o.fields.reserved) };
}

/** Fill the form of the port Request of the own record. */
export async function fillRequest(p, { type, from, to, reason }) {
  const title = p.page.locator("#port-title");
  const open = (await title.count()) && (await title.innerText()).trim() === "Request" && (await p.page.locator("form").count());
  if (!open) {
    await employee(p);
    await p.action("Request");
  }
  await p.fill("Leave type", type);
  await p.fill("First day", from);
  await p.fill("Last day", to);
  if (reason) await p.choose("Reason", reason);
  await p.checked();
}

/** Submit a request; a stored request is opened and described. */
export async function request(p, what) {
  await fillRequest(p, what);
  const r = await p.send("Request");
  if (r.status !== 200) return { status: r.status, body: r.body };
  await p.page.getByRole("link", { name: "Open the result" }).click();
  await p.page.locator("#detail-title").waitFor();
  await p.settle();
  return {
    status: 200,
    id: new URL(p.page.url()).hash.split("/")[2],
    slug: (await p.page.locator("#detail-title").innerText()).trim(),
    state: await p.status(),
    fields: await p.fields(),
  };
}

/** Open a request from the list of requests the person may read. */
export async function openRequest(p, slug) {
  await p.openClass("Leave request");
  await p.openRow(slug);
  return { state: await p.status(), fields: await p.fields(), actions: await p.actions() };
}

/** The slugs of the requests the person's list shows. */
export async function listed(p) {
  await p.openClass("Leave request");
  return (await p.rows()).map((r) => r[0]);
}

/** Approve the step of a request from the inbox; gives the inbox before and after. */
export async function approve(p, slug) {
  const before = await p.inbox();
  const waits = before.items.some((t) => t.includes(slug) && t.includes("Approve"));
  if (!waits) return { before, waits, status: 0 };
  const r = await p.decide(slug, "Approve");
  const after = await p.inbox();
  return { before, after, waits, status: r.status, state: r.body?.state };
}

/** The pending change of the approval step of a request, from an inbox answer. */
export function pendingOf(p, requestId) {
  const inbox = p.answer("/inbox")?.body ?? {};
  const all = [...(inbox.approvals ?? []), ...(inbox.requested ?? [])];
  return all.find((i) => JSON.stringify(i).includes(requestId))?.pending_change_id;
}

/** Try to approve a pending change with the session of the page, where no button offers it. */
export async function approveByCall(p, pendingChange) {
  return api("POST", `/api/v1/pending/${info.vae}/changes/${pendingChange}/approve`, {}, await p.token());
}

/** Whether every entry of a timeline names who did it and when. */
export function attributed(history) {
  return history.length > 0 && history.every((h) => /^\d{4}-\d\d-\d\dT/.test(h.when) && / by \S/.test(h.what));
}

export function sameDay(history, n, date) {
  return (history[n]?.when ?? "").startsWith(date);
}

export { check };

// The rehearsal steps that the defects D-1, D-2 and K-1 touched, run again after their fix
// (DEC-135) — not acceptance evidence. It drives Chromium against the simulated host that
// `verify/acceptance/ph3/dry_run.py --only security --hold FILE` holds (the node in the
// `production` preset behind TLS, `leave` 2.0 after the upgrade, `sec_2950.py` already
// run on the pending request a1-2), with the steps of verify/scenarios/web/lib.mjs:
//
//   NODE_PATH=/opt/node-tools/node_modules NODE_EXTRA_CA_CERTS=<cafile> \
//     node after-dec-135.mjs INFO.json OUT.json SHOTS
//
// INFO.json: {url, base, tenant, vae, backend: "after", ignore_https_errors: true,
// day: "<a free business day of the leave year>", pending_changes: <n of `admin_setup.py
// status`>, employees: [{id: "A1" | "A2", username, password, name}]}.

import { api, check, finish, info, Person, person, steps } from "../../../scenarios/web/lib.mjs";
import { balance, openRequest, request } from "../../../scenarios/web/leave.mjs";

const VIEW = { width: 1100, height: 720 };
const on = async (id, fn) => {
  const p = await Person.signIn(person(id), VIEW);
  try {
    return await fn(p);
  } finally {
    await p.close();
  }
};
const pendingOf = async (p, ids) => {
  const r = await api("GET", `/api/v1/pending/${info.vae}/changes?state=pending`, undefined, await p.token());
  return (r.body?.items ?? []).filter((c) => ids.some((id) => JSON.stringify(c).includes(id)));
};
const X = {};

await steps("K-1", async () => {
  await on("A2", async (manager) => {
    const inbox = await manager.inbox();
    await manager.shot("01-4.2a-inbox-after-security");
    check("checklist 01 step 4.2a, 03 step 1.1: after `run_host.py security --request a1-2` the manager's Inbox holds P2 "
      + "once — WAITING FOR YOUR APPROVAL (1) — and `admin_setup.py status` gave pending_changes 1",
      inbox.sections["WAITING FOR YOUR APPROVAL"] === 1 && inbox.items.filter((t) => t.includes("a1-2")).length === 1
      && info.pending_changes === 1, { inbox, status: info.pending_changes });
  });
});

await steps("D-1", async () => {
  await on("A1", async (employee) => {
    X.before = await balance(employee, "annual");
    X.one = await request(employee, { type: "annual", from: info.day, to: info.day });
    X.reserved = await balance(employee, "annual");
    check("checklist 02 step 2.6: the employee submits a request of one day → pending with the manager, one more day reserved",
      X.one.status === 200 && X.one.state === "pending" && X.reserved.reserved === X.before.reserved + 1
      && X.reserved.balance === X.before.balance, X);
    const inbox = await employee.inbox();
    await employee.shot("02-2.3-own-item");
    check("checklist 02 step 2.3: the employee's Inbox lists the request among the own ones, with Withdraw and History",
      inbox.items.some((t) => t.includes(X.one.slug) && t.includes("Withdraw") && !t.includes("Approve")), inbox);
  });
  await on("A2", async (manager) => {
    const inbox = await manager.inbox();
    const item = inbox.items.find((t) => t.includes(X.one.slug)) ?? "";
    const r = await manager.confirmed(X.one.slug, "Reject", "d1-inbox-reject-asks");
    await manager.shot("d1-inbox-rejected");
    const after = await manager.inbox();
    const q = await openRequest(manager, X.one.slug);
    await manager.shot("d1-request-rejected");
    check("checklist 03 step 2.3 as first written (Reject in the Inbox): the item offers Approve, Reject, Reassign and "
      + "History; Reject asks first and sends nothing; the confirmed Reject says \"Rejected.\", the request is Rejected "
      + "and the item is gone",
      ["Approve", "Reject", "Reassign", "History"].every((b) => item.includes(b)) && /^Reject /.test(r.question)
      && r.question.includes("Decline") && r.inputs === 0 && r.early === 0 && r.status === 200 && r.said === "Rejected."
      && q.state === "rejected" && !after.items.some((t) => t.includes(X.one.slug)), { item, r, state: q.state, after });
    await manager.history();
    await manager.shot("d1-request-history");
    X.left = await pendingOf(manager, [X.one.id]);
  });
  await on("A1", async (employee) => {
    const q = await openRequest(employee, X.one.slug);
    const b = await balance(employee, "annual");
    await employee.shot("d1-balance-released");
    const inbox = await employee.inbox();
    check("D-1 is gone: the request is Rejected for the employee too, its day is released (the balance and the days "
      + "reserved are those before the request), nobody's Inbox holds it and no pending change of its step waits",
      q.state === "rejected" && b.balance === X.before.balance && b.reserved === X.before.reserved
      && !inbox.items.some((t) => t.includes(X.one.slug)) && X.left.length === 0, { state: q.state, b, before: X.before, inbox, left: X.left });
  });
});

await steps("D-2", async () => {
  await on("A1", async (employee) => {
    X.two = await request(employee, { type: "annual", from: info.day, to: info.day });
    const reserved = await balance(employee, "annual");
    check("the employee submits the day again → pending, the day reserved",
      X.two.status === 200 && X.two.state === "pending" && reserved.reserved === X.before.reserved + 1, { two: X.two, reserved });
    // the question can be left: nothing happens
    await employee.inbox();
    const item = employee.item(X.two.slug);
    await item.getByRole("button", { name: "Withdraw", exact: true }).click();
    await item.locator(".decide .confirm").waitFor();
    await item.getByRole("button", { name: "Back", exact: true }).click();
    const kept = await employee.inbox();
    const still = await openRequest(employee, X.two.slug);
    check("Withdraw of the own Inbox item asks first; Back leaves the item and the request as they are (Pending)",
      kept.items.some((t) => t.includes(X.two.slug) && t.includes("Withdraw")) && still.state === "pending", { kept, state: still.state });
    await employee.inbox();
    const r = await employee.confirmed(X.two.slug, "Withdraw", "d2-inbox-withdraw-asks");
    await employee.shot("d2-inbox-withdrawn");
    const after = await employee.inbox();
    const q = await openRequest(employee, X.two.slug);
    await employee.shot("d2-request-cancelled");
    const b = await balance(employee, "annual");
    check("D-2 is gone: the confirmed Withdraw says \"Withdrawn.\", the request is Cancelled, its day is released and the "
      + "employee's Inbox no longer lists it",
      /^Withdraw /.test(r.question) && r.inputs === 0 && r.early === 0 && r.status === 200 && r.said === "Withdrawn."
      && q.state === "cancelled" && b.balance === X.before.balance && b.reserved === X.before.reserved
      && !after.items.some((t) => t.includes(X.two.slug)), { r, state: q.state, b, after });
  });
  await on("A2", async (manager) => {
    const inbox = await manager.inbox();
    await manager.shot("d2-manager-inbox");
    const left = await pendingOf(manager, [X.one.id, X.two.id]);
    check("the manager's Inbox holds neither request — only P2, once — and no pending change of their steps waits",
      inbox.sections["WAITING FOR YOUR APPROVAL"] === 1 && inbox.items.filter((t) => t.includes("a1-2")).length === 1
      && !inbox.items.some((t) => t.includes(X.one.slug) || t.includes(X.two.slug)) && left.length === 0, { inbox, left });
  });
});

await finish({ requests: { rejected: X.one, cancelled: X.two }, balance_before: X.before });

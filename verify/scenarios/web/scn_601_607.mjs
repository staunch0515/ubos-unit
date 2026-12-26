// VER-SCN-3510 — the scenarios SCN-601 … SCN-607 of the leave system through the generated
// Web UI (PH-3 part 5c, DEC-123): every person signs in as their own principal in a
// browser and uses the pages the Server generates; the test clock is moved by the
// administrator between the days. The persons and the dates are those of the scenarios
// (docs/50-system/10-requirements/04-scenarios/07-leave.md); the request numbers of the
// sample are named where a step follows one.
//
//   NODE_PATH=/opt/node-tools/node_modules node scn_601_607.mjs INFO.json OUT.json [SHOTS]
//
// INFO.json is the description `setup.py --no-grant --date 2027-01-01` writes. run.py
// starts the Server, runs this script and prints the result per scenario.

import { admin, api, as, check, day, finish, info, person, scenario, steps, viewSources, unexpected } from "./lib.mjs";
import {
  approve, approveByCall, attributed, balance, employee, fillRequest, listed, openRequest, pendingOf, request, sameDay,
} from "./leave.mjs";

const UI = "VER-SCN-3510 step 2";
const INTERNAL = ["Submit", "Approve", "Reject", "Cancel", "Escalate", "Close year", "Ask", "Overdue", "Status",
  "Request leave", "Request leave with reason", "Setup"];
const said = (r) => JSON.stringify(r.body?.errors ?? r.body ?? null);
const R = {};   // what the run remembers of a request: {id, slug}

// ---- 2027-01-01 · SCN-607 step 1: the annual grant, posted by HR in the browser -----------
await steps("SCN-607", async () => {
  await as("E10", async (hr) => {
    // D-3 (DEC-135): before the grant Chen Wei has no entry in the ledger of sick leave
    await employee(hr, "Chen Wei");
    await hr.action("Balance");
    await hr.fill("Leave type", "sick");
    const none = await hr.send("Balance");
    const empty = await hr.outcome();
    scenario(UI);
    check("a query that answers nothing says so: the balance of Chen Wei before the grant reads 0 and 0, or the page "
      + "says \"No result.\" — never \"Done.\" without a figure",
      none.status === 200 && ((empty.fields.balance === "0" && empty.fields.reserved === "0")
        || (/^No result\./.test(empty.text) && !/Done\./.test(empty.text))), { none: said(none), empty });
    await hr.shot("00-balance-no-entries");
    scenario("SCN-607");
    await hr.openClass("Leave year");
    await hr.openRow("2027");
    await hr.action("Grant");
    const r = await hr.send("Grant");
    const o = await hr.outcome();
    check("HR posts the annual grant of 2027 from the page of the leave year: 24 grants (12 employees, 2 leave types)",
      r.status === 200 && r.body?.result === 24 && /24/.test(o.text), { r, o });
    const alice = await balance(hr, "annual", "Alice Zhang");
    const aliceSick = await balance(hr, "sick", "Alice Zhang");
    const chen = await balance(hr, "annual", "Chen Wei");
    check("after the grant Alice Zhang has 20 days of annual leave (5 carried in) and 10 of sick leave; Chen Wei has 15",
      alice.balance === 20 && aliceSick.balance === 10 && chen.balance === 15, { alice, aliceSick, chen });
    await hr.shot("01-balance-result");
    // A2: the grant runs once
    await hr.openClass("Leave year");
    await hr.openRow("2027");
    await hr.action("Grant");
    const again = await hr.send("Grant");
    const after = await balance(hr, "annual", "Alice Zhang");
    check("A2: a second grant of the same year posts nothing (refused or 0 grants; the balance stays 20)",
      (again.status !== 200 || again.body?.result === 0) && after.balance === 20, { again, after });
  });
});

// ---- the generated UI: an object is created and edited through its form -------------------
await steps(UI, async () => {
  await as("E10", async (hr) => {
    await hr.openClass("Leave type");
    const before = await hr.rows();
    await hr.page.getByRole("button", { name: "New", exact: true }).click();
    await hr.page.locator("#form-title").waitFor();
    await hr.settle();
    await hr.fill("Code", "study");
    await hr.fill("Name", "x");
    await hr.fill("Name", "");
    await hr.fill("Annual entitlement", "3");
    await hr.checked();
    const preview = await hr.errorAt("Name");
    const quiet = await hr.errorAt("Carry-over limit");
    check("validation preview at the field: while the form of a new leave type is typed, the Server's error of the "
      + "emptied required field is shown below that field, and no error at a field not yet touched",
      /required/i.test(preview) && quiet === "" && (hr.answer("/view")?.body?.errors ?? []).some((e) => e.field === "name"),
      { preview, quiet });
    await hr.shot("02-form-preview");
    await hr.fill("Name", "Study leave");
    await hr.fill("Carry-over limit", "0");
    await hr.checked();
    const saved = await hr.send("Save");
    await hr.page.locator("#detail-title").waitFor();
    await hr.settle();
    const made = await hr.fields();
    check("create through the generated form: HR adds the leave type Study leave (3 days), and its page opens",
      saved.status === 200 && made.name === "Study leave" && made["annual entitlement"] === "3", { saved, made });
    await hr.page.getByRole("link", { name: "Edit", exact: true }).click();
    await hr.page.locator("#form-title").waitFor();
    await hr.settle();
    await hr.fill("Annual entitlement", "5");
    await hr.checked();
    const changed = await hr.send("Save");
    await hr.page.locator("#detail-title").waitFor();
    await hr.settle();
    const now = await hr.fields();
    check("edit through the generated form: the entitlement is changed to 5 and the page shows it",
      changed.status === 200 && now["annual entitlement"] === "5" && now.name === "Study leave", { changed, now });
    const h = await hr.history();
    check("timeline of the edited object: two versions (created, changed), each with the actor Jonas Berg and its "
      + "time, the change naming the field with its value before and after",
      h.length === 2 && attributed(h) && h.every((x) => x.what.includes("Jonas Berg"))
      && h[1].changes.some((c) => /Annual entitlement 3 5/.test(c)), h);
    await hr.openClass("Leave type");
    const rows = await hr.rows();
    check("the list of leave types shows the new one", rows.length === before.length + 1, rows);
  });
  // an employee may read the leave types and has no form for them
  await as("E03", async (p) => {
    await p.openClass("Leave type");
    const noNew = (await p.page.getByRole("button", { name: "New", exact: true }).count()) === 0;
    await p.openRow("Annual leave");
    const noEdit = (await p.page.getByRole("link", { name: "Edit", exact: true }).count()) === 0;
    check("actions follow permissions: an employee reads the leave types and is offered neither New nor Edit", noNew && noEdit);
  });
  // a task of the organisation for Bruno Costa, beside the approvals of the next days
  const t = await admin("POST", `/api/v1/work/${info.vae}/tasks`, {
    task_type: "review", title: "Confirm the on-call plan of January", assignee: { principals: [person("E02").principal] },
  });
  check("the administrator gives Bruno Costa a task (work route)", t.status === 200, t);
});

// ---- 2027-01-04 · SCN-601 step 1 ------------------------------------------------------------
await day("2027-01-04");
await steps("SCN-601", async () => {
  await as("E03", async (chen) => {
    const classes = await chen.classes();
    scenario(UI);
    check("navigation follows permissions: Chen Wei is shown Department, Employee, Leave request, Leave approval "
      + "step and Leave type — not Leave year, Leave policy, Leave action or the ledger",
      JSON.stringify(classes) === JSON.stringify(["Department", "Employee", "Leave request", "Leave approval step", "Leave type"]),
      classes);
    await chen.openClass("Employee");
    const own = await chen.rows();
    check("the list of employees shows Chen Wei his own record only", own.length === 1 && own[0].includes("Chen Wei"), own);
    // D-5 (DEC-135): a reference the reader may not follow is never shown as its address
    await chen.openClass("Department");
    const departments = await chen.rows();
    const cells = departments.flat();
    check("the list of departments shows no address: a head or a manager Chen Wei may not read is shown as "
      + "not visible with the end of the reference, and no two different people read alike",
      departments.length === 3 && !cells.some((c) => c.includes("ubos://"))
      && cells.some((c) => /^\(not visible\) \S+$/.test(c))
      && new Set(cells.filter((c) => c.startsWith("(not visible)"))).size === cells.filter((c) => c.startsWith("(not visible)")).length,
      departments);
    await chen.shot("03a-department-list");
    await chen.openClass("Employee");
    await chen.openRow();
    const actions = Object.keys(await chen.actions());
    check("actions follow permissions: his record offers Approvers, Balance and Request — no port of 1.x, no internal "
      + "port, no port of HR (Bind, Open balance)",
      JSON.stringify(actions) === JSON.stringify(["Approvers", "Balance", "Request"])
      && !actions.some((a) => INTERNAL.includes(a)), actions);
    await chen.shot("03-employee-actions");
    // a refusal of the logic is shown at the fields it names
    await chen.action("Request");
    await fillRequest(chen, { type: "annual", from: "2027-01-12", to: "2027-01-11" });
    const refused = await chen.send("Request");
    const [first, last, form] = [await chen.errorAt("First day"), await chen.errorAt("Last day"), await chen.formErrors()];
    check("a refusal at the field: first day after last day is refused (422) and the reason invalid_period is shown "
      + "below First day and Last day, not above the form",
      refused.status === 422 && /invalid_period/.test(first) && /invalid_period/.test(last) && form.length === 0,
      { status: refused.status, first, last, form });
    await chen.shot("04-refusal-at-fields");
    await fillRequest(chen, { type: "holiday", from: "2027-01-11", to: "2027-01-12" });
    const unknown = await chen.send("Request");
    const at = await chen.errorAt("Leave type");
    check("a leave type the organisation does not keep is refused at the field Leave type",
      unknown.status === 422 && /unknown_leave_type/.test(at) && (await chen.errorAt("First day")) === "", { unknown: said(unknown), at });

    scenario("SCN-601");
    const r = await request(chen, { type: "annual", from: "2027-01-11", to: "2027-01-12" });
    R.r001 = r;
    check("step 1: on 2027-01-04 Chen Wei submits annual leave 2027-01-11 … 01-12 through the form of his record → "
      + "pending, 2 days, assigned to his manager Bruno Costa",
      r.status === 200 && r.state === "pending" && r.fields.days === "2"
      && r.fields["principal of the current approver"] === "Bruno Costa", r);
    // the page of a record and the list of its class show the fields in the order of their declaration
    scenario(UI);
    const labels = await chen.labels();
    const view = chen.answer("/view")?.body ?? {};
    const declared = (view.fields ?? []).map((f) => f.label.toLowerCase());
    const ladder = (r.fields["approver ladder"] ?? "").split(", ");
    check("the view payload names its mode as the standard does (view) and lists the fields in the order of their "
      + "declaration — Employee, Leave type, Balance, First day … — and the page shows them in that order",
      view.mode === "view" && JSON.stringify(labels) === JSON.stringify(declared)
      && JSON.stringify(labels.slice(0, 4)) === JSON.stringify(["employee", "leave type", "balance", "first day"]),
      { mode: view.mode, labels });
    check("identifiers the reader cannot resolve are told apart: the three approvers of the ladder read differently",
      ladder.length === 3 && new Set(ladder).size === 3 && !ladder.some((x) => /^[0-9a-f]{8}$/.test(x)), ladder);
    await chen.openClass("Leave request");
    const columns = await chen.columns();
    const list = chen.answer("/view")?.body ?? {};
    const order = (list.fields ?? []).map((f) => f.label.toLowerCase());
    const shown = columns.slice(1).filter((c) => c !== "status");
    check("the list of a class takes its columns from the fields in the order of their declaration, at most seven",
      shown.length > 0 && shown.length <= 7 && shown.every((c) => order.includes(c))
      && shown.every((c, i) => i === 0 || order.indexOf(shown[i - 1]) < order.indexOf(c)), { columns, order });
    await chen.openRow(r.slug);
    scenario("SCN-601");
    const acts = await chen.actions();
    check("his request offers Withdraw; Decline is shown as not available to him; no internal port is offered",
      acts.Withdraw === true && acts.Decline === false && Object.keys(acts).length === 2, acts);
    const mine = await chen.inbox();
    check("his inbox lists the request as one of his that wait for a decision, and nothing to approve",
      mine.sections["YOUR REQUESTS THAT WAIT FOR A DECISION"] === 1 && mine.sections["WAITING FOR YOUR APPROVAL"] === undefined
      && mine.badge === 0, mine);
  });
  // another employee of the same department sees nothing of it
  await as("E04", async (dana) => {
    scenario(UI);
    const hers = await listed(dana);
    await dana.page.goto(`${info.url}#/o/${R.r001.id}`);
    await dana.page.getByRole("alert").first().waitFor();
    const answer = dana.answer("/view");
    check("an employee does not see the requests of others: Dana Okafor's list of leave requests is empty and the "
      + "address of Chen Wei's request shows no record (404)",
      hers.length === 0 && answer?.status === 404 && (await dana.page.locator("#detail-title").count()) === 0,
      { hers, status: answer?.status });
    scenario("SCN-601");
    R.danaBefore = await balance(dana, "annual");
    const r = await request(dana, { type: "annual", from: "2027-01-18", to: "2027-01-19", reason: "Family" });
    R.dana = r;
    check("A2 (as R009): Dana Okafor submits 2 days → pending with Bruno Costa", r.status === 200 && r.state === "pending"
      && r.fields["principal of the current approver"] === "Bruno Costa", r);
  });
});

// ---- 2027-01-05 · SCN-601 step 2, SCN-603 step 1 --------------------------------------------
await day("2027-01-05");
await steps("SCN-601", async () => {
  await as("E02", async (bruno) => {
    const inbox = await bruno.inbox();
    scenario(UI);
    check("the inbox lists approvals and tasks with their counts: Bruno Costa has 2 approvals and 1 task, the "
      + "navigation shows 3 waiting",
      inbox.sections["WAITING FOR YOUR APPROVAL"] === 2 && inbox.sections.TASKS === 1 && inbox.badge === 3
      && inbox.items.some((t) => t.includes("Confirm the on-call plan of January"))
      && inbox.items.some((t) => t.includes(R.r001.slug)) && inbox.items.some((t) => t.includes(R.dana.slug)), inbox);
    await bruno.shot("05-inbox-approvals-tasks");
    scenario("SCN-601");
    const a = await approve(bruno, R.r001.slug);
    check("step 2: on 2027-01-05 Bruno Costa approves from his inbox → the approval is applied; one approval is left",
      a.status === 200 && a.state === "applied" && a.after.sections["WAITING FOR YOUR APPROVAL"] === 1, a);
    // A2: the manager rejects — the port Decline of the request, opened from the inbox item
    const d = await openRequest(bruno, R.dana.slug);
    check("A2: the request of Dana Okafor offers Bruno Costa the action Decline (and not Withdraw)",
      d.actions.Decline === true && d.actions.Withdraw === false, d.actions);
    await bruno.action("Decline");
    const declined = await bruno.send("Decline");
    const after = await openRequest(bruno, R.dana.slug);
    check("A2: he declines → the request is rejected", declined.status === 200 && after.state === "rejected", { declined: said(declined), state: after.state });
    const both = await listed(bruno);
    scenario(UI);
    check("the approver keeps reading what he decided: both requests stay in Bruno Costa's list after the decisions "
      + "(policy leave-request-readers of the Buk; no policy of the organisation)",
      both.includes(R.r001.slug) && both.includes(R.dana.slug) && both.length === 2, both);
  });
  scenario("SCN-601");
  await as("E03", async (chen) => {
    const r = await openRequest(chen, R.r001.slug);
    const b = await balance(chen, "annual");
    check("the request is approved, a deduction is posted and the balance is 13",
      r.state === "approved" && r.fields.deduction !== "—" && b.balance === 13 && b.reserved === 0, { state: r.state, fields: r.fields, b });
    await openRequest(chen, R.r001.slug);
    const h = await chen.history();
    check("postcondition 1: the request shows who approved it and when — its timeline holds every version with its "
      + "actor and time, the transition pending → approved on 2027-01-05, and names Bruno Costa as the approver",
      attributed(h) && h.length >= 2 && sameDay(h, 0, "2027-01-04") && sameDay(h, h.length - 1, "2027-01-05")
      && /Pending → Approved/i.test(h[h.length - 1].what) && h[h.length - 1].approvals.some((x) => /Approved by Bruno Costa/.test(x)), h);
    await chen.shot("06-timeline-approved");
  });
  await as("E04", async (dana) => {
    const r = await openRequest(dana, R.dana.slug);
    const b = await balance(dana, "annual");
    check("A2: Dana Okafor reads her request as rejected; nothing is deducted (the balance is the one before the "
      + "request, nothing is reserved)",
      r.state === "rejected" && r.fields.deduction === "—" && b.balance === R.danaBefore.balance && b.reserved === 0,
      { state: r.state, b, before: R.danaBefore });
  });
});

// DEC-135 (defects D-1 and D-2 of the checklist rehearsal): the Reject and the Withdraw of
// an item of the inbox are the ports Decline and Withdraw of the request — the request
// ends, its days are free again — and each asks before it acts.
await steps("SCN-601", async () => {
  const X = {};
  await as("E04", async (dana) => {
    X.one = await request(dana, { type: "annual", from: "2027-01-25", to: "2027-01-25" });
    X.two = await request(dana, { type: "annual", from: "2027-01-26", to: "2027-01-26" });
    const b = await balance(dana, "annual");
    check("A2 from the inbox: Dana Okafor submits two requests of one day → both pending with Bruno Costa, 2 days reserved",
      X.one.state === "pending" && X.two.state === "pending" && b.balance === R.danaBefore.balance && b.reserved === 2, { X, b });
  });
  await as("E02", async (bruno) => {
    const inbox = await bruno.inbox();
    const item = inbox.items.find((t) => t.includes(X.one.slug)) ?? "";
    const r = await bruno.confirmed(X.one.slug, "Reject", "05a-inbox-reject-asks");
    const after = await bruno.inbox();
    const q = await openRequest(bruno, X.one.slug);
    check("A2 from the inbox: Bruno Costa presses Reject on the item → the inbox asks first and sends nothing; the "
      + "confirmed Reject is the port Decline of the request (no rejection of the pending change), the request is "
      + "rejected and the item is gone",
      item.includes("Reject") && /^Reject /.test(r.question) && r.question.includes("Decline") && r.inputs === 0 && r.early === 0
      && /\/execute$/.test(r.route) && r.status === 200 && r.said === "Rejected." && q.state === "rejected"
      && !after.items.some((t) => t.includes(X.one.slug)) && after.items.some((t) => t.includes(X.two.slug)),
      { r, state: q.state, after });
  });
  await as("E04", async (dana) => {
    const q = await openRequest(dana, X.one.slug);
    const b = await balance(dana, "annual");
    const inbox = await dana.inbox();
    check("A2 from the inbox: Dana Okafor reads the request as rejected, its day is free again (1 day reserved, by "
      + "the other request), and her inbox lists only the other request",
      q.state === "rejected" && b.balance === R.danaBefore.balance && b.reserved === 1
      && inbox.sections["YOUR REQUESTS THAT WAIT FOR A DECISION"] === 1 && inbox.items.some((t) => t.includes(X.two.slug)), { q, b, inbox });
    scenario("SCN-606");
    const own = inbox.items.find((t) => t.includes(X.two.slug)) ?? "";
    const r = await dana.confirmed(X.two.slug, "Withdraw", "05b-inbox-withdraw-asks");
    const after = await dana.inbox();
    const w = await openRequest(dana, X.two.slug);
    const free = await balance(dana, "annual");
    check("A1 from the inbox: Dana Okafor presses Withdraw on her own item → the inbox asks first and sends nothing; "
      + "the confirmed Withdraw is the port Withdraw of the request, the request is cancelled, nothing is reserved "
      + "and the ledger is unchanged",
      own.includes("Withdraw") && /^Withdraw /.test(r.question) && r.inputs === 0 && r.early === 0 && /\/execute$/.test(r.route)
      && r.status === 200 && r.said === "Withdrawn." && w.state === "cancelled" && free.balance === R.danaBefore.balance
      && free.reserved === 0 && after.sections["YOUR REQUESTS THAT WAIT FOR A DECISION"] === undefined, { r, state: w.state, free, after });
  });
  await as("E02", async (bruno) => {
    const inbox = await bruno.inbox();
    const pending = await api("GET", `/api/v1/pending/${info.vae}/changes?state=pending`, undefined, await bruno.token());
    const left = (pending.body?.items ?? []).filter((c) => JSON.stringify(c).includes(X.one.id) || JSON.stringify(c).includes(X.two.id));
    check("neither request is left in an inbox: Bruno Costa's inbox lists none of them, and no pending change of "
      + "their approval steps waits",
      !inbox.items.some((t) => t.includes(X.one.slug) || t.includes(X.two.slug)) && left.length === 0, { inbox, left });
  });
});

await steps("SCN-603", async () => {
  await as("E07", async (grace) => {
    const r = await request(grace, { type: "annual", from: "2027-01-18", to: "2027-01-22" });
    R.r002 = r;
    check("step 1: on 2027-01-05 Grace Kim submits 2027-01-18 … 01-22 → pending, 5 days, assigned to her manager "
      + "Farid Haddad, two steps",
      r.status === 200 && r.state === "pending" && r.fields.days === "5" && r.fields["open steps"] === "0, 1"
      && r.fields["principal of the current approver"] === "Farid Haddad", r);
  });
});

// ---- 2027-01-06 -------------------------------------------------------------------------------
await day("2027-01-06");
await steps("SCN-603", async () => {
  await as("E06", async (farid) => {
    const a = await approve(farid, R.r002.slug);
    check("step 2: on 2027-01-06 Farid Haddad approves from his inbox", a.status === 200 && a.state === "applied", a);
  });
  await as("E07", async (grace) => {
    const r = await openRequest(grace, R.r002.slug);
    const b = await balance(grace, "annual");
    check("the request stays pending, now assigned to the department head Elena Petrova; the balance is still 19",
      r.state === "pending" && r.fields["principal of the current approver"] === "Elena Petrova" && b.balance === 19, { r, b });
  });
});
await steps("SCN-601", async () => {
  await as("E08", async (hugo) => {
    const r = await request(hugo, { type: "annual", from: "2027-01-25", to: "2027-01-27" });
    R.hugo = r;
    check("A4 (as R026): Hugo Martin submits exactly 3 days → one step, with his manager Farid Haddad",
      r.status === 200 && r.state === "pending" && r.fields.days === "3" && r.fields["open steps"] === "0"
      && r.fields["principal of the current approver"] === "Farid Haddad", r);
  });
});

// ---- 2027-01-07 -------------------------------------------------------------------------------
await day("2027-01-07");
await steps("SCN-603", async () => {
  await as("E05", async (elena) => {
    const a = await approve(elena, R.r002.slug);
    check("step 3: on 2027-01-07 Elena Petrova approves from her inbox", a.status === 200 && a.state === "applied", a);
  });
  await as("E07", async (grace) => {
    const r = await openRequest(grace, R.r002.slug);
    const b = await balance(grace, "annual");
    check("the request is approved; a deduction of 5 days is posted; the balance is 14",
      r.state === "approved" && r.fields.deduction !== "—" && b.balance === 14, { state: r.state, b });
    await openRequest(grace, R.r002.slug);
    const h = await grace.history();
    const who = h.flatMap((x) => x.approvals.map((t) => `${x.when.slice(0, 10)} ${t}`));
    check("postcondition 1: both approvals are in the timeline in order with their dates — Farid Haddad on "
      + "2027-01-06, Elena Petrova on 2027-01-07",
      attributed(h) && who.length >= 2 && who.some((t) => t === "2027-01-06 Approved by Farid Haddad")
      && who[who.length - 1] === "2027-01-07 Approved by Elena Petrova"
      && who.findIndex((t) => t.includes("Farid")) < who.findIndex((t) => t.includes("Elena")), { who, h });
    await grace.shot("07-timeline-two-approvals");
  });
});

// a reassignment: the approver passes the approval on to a person picked from a list
await steps("SCN-601", async () => {
  await as("E06", async (farid) => {
    const inbox = await farid.inbox();
    const item = farid.item(R.hugo.slug);
    await item.getByRole("button", { name: "Reassign", exact: true }).click();
    await item.getByRole("button", { name: /Pass on to|Choose a person/ }).click();
    const list = farid.page.getByRole("listbox");
    await list.waitFor();
    const offered = (await list.getByRole("option").allInnerTexts()).map((t) => t.trim());
    await farid.shot("08-reassign-pick");
    await list.getByRole("option", { name: "Elena Petrova", exact: true }).click();
    await list.waitFor({ state: "detached" });
    const done = farid.page.waitForResponse((r) => /\/reassign$/.test(new URL(r.url()).pathname));
    await item.getByRole("button", { name: "Reassign", exact: true }).click();
    const answer = await done;
    await farid.page.getByRole("main").locator("p.done").waitFor();
    await farid.settle();
    const after = await farid.inbox();
    const others = offered.filter((n) => !["Elena Petrova", "Jonas Berg"].includes(n));
    check("reassignment: Farid Haddad passes the approval of Hugo Martin's request on by picking a person — the "
      + "list offers the people the policies let read and decide it (the approvers of the ladder Elena Petrova and "
      + "Jonas Berg, and the two administrators), not the requester, not himself and no other employee; after it "
      + "his inbox no longer lists the approval",
      inbox.sections["WAITING FOR YOUR APPROVAL"] === 1 && offered.includes("Elena Petrova") && offered.includes("Jonas Berg")
      && others.every((n) => ["admin", "Checker"].includes(n)) && answer.status() === 200 && after.sections["WAITING FOR YOUR APPROVAL"] === undefined, { offered, status: answer.status(), after });
  });
  await as("E05", async (elena) => {
    const a = await approve(elena, R.hugo.slug);
    check("the person it was passed on to, Elena Petrova, finds it in her inbox and approves", a.status === 200 && a.state === "applied", a);
  });
  await as("E08", async (hugo) => {
    const r = await openRequest(hugo, R.hugo.slug);
    const h = await hugo.history();
    check("the request is approved and its timeline names Elena Petrova as the approver",
      r.state === "approved" && h.some((x) => x.approvals.some((t) => /Approved by Elena Petrova/.test(t))), { state: r.state, h });
  });
});

// ---- 2027-01-11, 01-12 · SCN-602 ---------------------------------------------------------------
await day("2027-01-11");
await steps("SCN-602", async () => {
  await as("E11", async (keiko) => {
    const before = await balance(keiko, "annual");
    check("precondition: Keiko Tanaka has 17 days of annual leave", before.balance === 17, before);
    await fillRequest(keiko, { type: "annual", from: "2027-02-01", to: "2027-02-26" });
    const r = await keiko.send("Request");
    const [first, last] = [await keiko.errorAt("First day"), await keiko.errorAt("Last day")];
    check("step 1: on 2027-01-11 she submits 2027-02-01 … 02-26 (19 business days) → refused at once with "
      + "insufficient_balance, shown at the fields of the period; the refusal states 19 days requested and 17 available",
      r.status === 422 && /insufficient_balance/.test(first) && /insufficient_balance/.test(last)
      && r.body?.explanation?.requested === 19 && r.body?.explanation?.available === 17, { status: r.status, first, body: r.body });
    await keiko.shot("09-insufficient-balance");
    await fillRequest(keiko, { type: "annual", from: "2027-02-06", to: "2027-02-07" });
    const none = await keiko.send("Request");
    check("A4: a Saturday and a Sunday → refused with no_business_days at the fields of the period",
      none.status === 422 && /no_business_days/.test(await keiko.errorAt("First day")), said(none));
    await fillRequest(keiko, { type: "annual", from: "2027-12-30", to: "2028-01-04" });
    const next = await keiko.send("Request");
    check("A5: a period that ends in the next year → refused with invalid_period at the fields of the period",
      next.status === 422 && /invalid_period/.test(await keiko.errorAt("Last day")), said(next));
    const stored = await listed(keiko);
    const after = await balance(keiko, "annual");
    check("postcondition 1: the refused submissions left no request and reserved nothing",
      stored.length === 0 && after.balance === 17 && after.reserved === 0, { stored, after });
  });
});
await day("2027-01-12");
await steps("SCN-602", async () => {
  await as("E11", async (keiko) => {
    const r = await request(keiko, { type: "annual", from: "2027-02-01", to: "2027-02-19" });
    R.r004 = r;
    const b = await balance(keiko, "annual");
    check("step 2: on 2027-01-12 she submits 2027-02-01 … 02-19 (14 business days) → accepted as pending; 14 days are reserved",
      r.status === 200 && r.state === "pending" && r.fields.days === "14" && b.balance === 17 && b.reserved === 14, { r, b });
    await fillRequest(keiko, { type: "annual", from: "2027-03-01", to: "2027-03-04" });
    const over = await keiko.send("Request");
    check("A3: days reserved by the pending request count — 4 more days against 3 available are refused",
      over.status === 422 && over.body?.explanation?.requested === 4 && over.body?.explanation?.available === 3, said(over));
  });
});

// ---- 2027-02-08 … 02-10 · SCN-604 ---------------------------------------------------------------
await day("2027-02-08");
await steps("SCN-604", async () => {
  await as("E02", async (bruno) => {
    R.brunoBefore = await balance(bruno, "annual");
    const r = await request(bruno, { type: "annual", from: "2027-03-01", to: "2027-03-03" });
    R.r007 = r;
    check("step 1: on 2027-02-08 Bruno Costa, the manager, submits 2027-03-01 … 03-03 (3 days) → pending, assigned "
      + "to the department head Alice Zhang, not to himself",
      r.status === 200 && r.state === "pending" && r.fields.days === "3"
      && r.fields["principal of the current approver"] === "Alice Zhang", r);
  });
});
await day("2027-02-09");
await steps("SCN-604", async () => {
  await as("E02", async (bruno) => {
    const inbox = await bruno.inbox();
    const own = inbox.items.find((t) => t.includes(R.r007.slug)) ?? "";
    const r = await openRequest(bruno, R.r007.slug);
    await bruno.inbox();
    const pc = pendingOf(bruno, R.r007.id) ?? bruno.answer("/inbox")?.body?.requested?.[0]?.pending_change_id;
    R.r007.pending = pc;
    const tried = pc ? await approveByCall(bruno, pc) : { status: 0 };
    const still = await openRequest(bruno, R.r007.slug);
    check("step 2: on 2027-02-09 Bruno Costa cannot approve his own request — his inbox lists it among his own "
      + "requests without an Approve button, the request shows Decline as not available, and the call a page "
      + "would send is refused (403); the request is unchanged",
      own !== "" && !own.includes("Approve") && inbox.sections["WAITING FOR YOUR APPROVAL"] === undefined
      && r.actions.Decline === false && tried.status === 403 && still.state === "pending"
      && still.fields["principal of the current approver"] === "Alice Zhang", { own, tried, actions: r.actions });
  });
  await as("E10", async (jonas) => {
    // A2: a person of the ladder who is not the current approver
    const r = await openRequest(jonas, R.r007.slug);
    const inbox = await jonas.inbox();
    const tried = R.r007.pending ? await approveByCall(jonas, R.r007.pending) : { status: 0 };
    check("A2: Jonas Berg, who is not the current approver, is offered no decision — nothing in his inbox, Decline "
      + "not available — and the call is refused (403)",
      r.actions.Decline === false && !inbox.items.some((t) => t.includes(R.r007.slug)) && tried.status === 403, { tried, inbox });
  });
});
await day("2027-02-10");
await steps("SCN-604", async () => {
  await as("E01", async (alice) => {
    const a = await approve(alice, R.r007.slug);
    check("step 3: on 2027-02-10 Alice Zhang approves from her inbox", a.status === 200 && a.state === "applied", a);
  });
  await as("E02", async (bruno) => {
    const r = await openRequest(bruno, R.r007.slug);
    const b = await balance(bruno, "annual");
    await openRequest(bruno, R.r007.slug);
    const h = await bruno.history();
    check("the request is approved, 3 days are deducted, and the timeline names Alice Zhang — not the requester — as the approver",
      r.state === "approved" && b.balance === R.brunoBefore.balance - 3
      && h.some((x) => x.approvals.some((t) => /Approved by Alice Zhang/.test(t)))
      && !h.some((x) => x.approvals.some((t) => /Bruno Costa/.test(t))), { state: r.state, b, before: R.brunoBefore, h });
  });
});

// ---- 2027-03-04 … 03-10 · SCN-605 ---------------------------------------------------------------
await day("2027-03-04");
await steps("SCN-605", async () => {
  await as("E03", async (chen) => {
    const b = await balance(chen, "annual");
    const r = await request(chen, { type: "annual", from: "2027-03-15", to: "2027-03-19" });
    R.r008 = r;
    check("step 1: on Thursday 2027-03-04 Chen Wei (13 days) submits 2027-03-15 … 03-19 (5 days) → pending with "
      + "Bruno Costa; the step is due on Monday 2027-03-08",
      b.balance === 13 && r.status === 200 && r.state === "pending" && r.fields.days === "5"
      && r.fields["principal of the current approver"] === "Bruno Costa" && r.fields["due on"] === "Mar 8, 2027", { b, r });
  });
});
await day("2027-03-08");
await steps("SCN-605", async () => {
  await as("E02", async (bruno) => {
    const inbox = await bruno.inbox();
    check("on the due day the approval still waits for Bruno Costa, who does not act",
      inbox.items.some((t) => t.includes(R.r008.slug) && t.includes("Approve")), inbox);
  });
});
await day("2027-03-09");
await steps("SCN-605", async () => {
  await as("E02", async (bruno) => {
    const inbox = await bruno.inbox();
    check("step 2: at the start of Tuesday 2027-03-09 the step has escalated — Bruno Costa's inbox no longer offers the approval",
      !inbox.items.some((t) => t.includes(R.r008.slug) && t.includes("Approve")), inbox);
  });
  await as("E03", async (chen) => {
    const r = await openRequest(chen, R.r008.slug);
    const h = await chen.history();
    const moved = h.find((x) => x.when.startsWith("2027-03-09"));
    check("the request is assigned to the department head Alice Zhang; the timeline records the escalation on "
      + "2027-03-09 with both persons (Bruno Costa → Alice Zhang)",
      r.state === "pending" && r.fields["principal of the current approver"] === "Alice Zhang" && attributed(h)
      && !!moved && moved.changes.some((c) => /Bruno Costa.*Alice Zhang/.test(c)), { fields: r.fields, h });
    await chen.shot("10-timeline-escalation");
  });
});
await day("2027-03-10");
await steps("SCN-605", async () => {
  await as("E01", async (alice) => {
    const a = await approve(alice, R.r008.slug);
    check("step 3: on 2027-03-10 Alice Zhang approves from her inbox — one decision", a.status === 200 && a.state === "applied", a);
  });
  await as("E03", async (chen) => {
    const r = await openRequest(chen, R.r008.slug);
    const b = await balance(chen, "annual");
    check("the request is approved; 5 days are deducted (balance 8)", r.state === "approved" && b.balance === 8 && b.reserved === 0, { state: r.state, b });
  });
});

// ---- 2027-04-01 … 04-12 · SCN-606 ---------------------------------------------------------------
await day("2027-04-01");
await steps("SCN-606", async () => {
  await as("E07", async (grace) => {
    const b = await balance(grace, "annual");
    const r = await request(grace, { type: "annual", from: "2027-04-26", to: "2027-04-30" });
    R.r012 = r;
    check("step 1: on 2027-04-01 Grace Kim (14 days) submits 2027-04-26 … 04-30 (5 days) → pending with Farid Haddad",
      b.balance === 14 && r.status === 200 && r.state === "pending" && r.fields["principal of the current approver"] === "Farid Haddad", { b, r });
  });
});
await day("2027-04-02");
await steps("SCN-606", async () => {
  await as("E06", async (farid) => {
    const a = await approve(farid, R.r012.slug);
    check("her manager approves on 2027-04-02", a.status === 200 && a.state === "applied", a);
  });
});
await day("2027-04-05");
await steps("SCN-606", async () => {
  await as("E05", async (elena) => {
    const a = await approve(elena, R.r012.slug);
    check("the department head approves on 2027-04-05", a.status === 200 && a.state === "applied", a);
  });
  await as("E07", async (grace) => {
    const r = await openRequest(grace, R.r012.slug);
    const b = await balance(grace, "annual");
    check("the request is approved; the balance is 9", r.state === "approved" && b.balance === 9, { state: r.state, b });
  });
});
await day("2027-04-12");
await steps("SCN-606", async () => {
  await as("E07", async (grace) => {
    const r = await openRequest(grace, R.r012.slug);
    check("the approved request offers its requester the action Withdraw", r.actions.Withdraw === true, r.actions);
    await grace.action("Withdraw");
    const w = await grace.send("Withdraw");
    const after = await openRequest(grace, R.r012.slug);
    const h = await grace.history();
    const b = await balance(grace, "annual");
    check("step 2: on 2027-04-12 Grace Kim cancels the request → cancelled; the 5 days return (balance 14 again)",
      w.status === 200 && after.state === "cancelled" && after.fields["cancelled on"] === "Apr 12, 2027" && b.balance === 14, { w: said(w), after, b });
    const states = h.map((x) => (/· (.*)$/.exec(x.what) ?? [])[1]).filter(Boolean);
    check("the timeline shows every transition with its actor and time: pending → approved on 2027-04-05 (approved "
      + "by Farid Haddad, then Elena Petrova), approved → cancelled on 2027-04-12 by Grace Kim",
      attributed(h) && states.some((s) => /Pending → Approved/i.test(s)) && /Approved → Cancelled/i.test(states[states.length - 1] ?? "")
      && h[h.length - 1].what.includes("Grace Kim") && sameDay(h, h.length - 1, "2027-04-12"), { states, h });
    await grace.shot("11-timeline-cancelled");
    const acts = (await openRequest(grace, R.r012.slug)).actions;
    check("a cancelled request offers no action that can be used", Object.values(acts).every((x) => x === false), acts);
  });
});

// ---- 2027-12-31 · SCN-607 step 3: the year-end close, by HR in the browser --------------------
await day("2027-12-31T23:55:00.000000Z");
await steps("SCN-607", async () => {
  await as("E10", async (hr) => {
    const before = {
      alice: await balance(hr, "annual", "Alice Zhang"), chen: await balance(hr, "annual", "Chen Wei"),
      sick: await balance(hr, "sick", "Alice Zhang"), keiko: await balance(hr, "annual", "Keiko Tanaka"),
    };
    await hr.openClass("Leave year");
    await hr.openRow("2027");
    await hr.action("Close");
    const r = await hr.send("Close");
    const o = await hr.outcome();
    await hr.openClass("Leave year");
    await hr.openRow("2027");
    const year = { state: await hr.status(), fields: await hr.fields() };
    const after = {
      alice: await balance(hr, "annual", "Alice Zhang"), chen: await balance(hr, "annual", "Chen Wei"),
      sick: await balance(hr, "sick", "Alice Zhang"), keiko: await balance(hr, "annual", "Keiko Tanaka"),
    };
    check("step 3: at the end of 2027-12-31 HR closes the year from the page of the leave year → annual balances "
      + "above 5 days lapse (Alice Zhang 20 → 5, Chen Wei 8 → 5), every sick balance lapses in full (10 → 0)",
      r.status === 200 && r.body?.result === 24 && year.fields["closed on"] === "Dec 31, 2027" && before.alice.balance === 20 && after.alice.balance === 5
      && before.chen.balance === 8 && after.chen.balance === 5 && before.sick.balance === 10 && after.sick.balance === 0,
      { r: said(r), o, before, after, year });
    const k = await openRequest(hr, R.r004.slug);
    check("A1: the request of Keiko Tanaka that was still pending at the year end is rejected before the lapse; "
      + "its reserved days are free (17 → 5 carried over)",
      k.state === "rejected" && before.keiko.reserved === 14 && after.keiko.reserved === 0 && after.keiko.balance === 5, { k, before, after });
    await hr.openClass("Leave year");
    await hr.openRow("2027");
    const acts = await hr.actions();
    let again = { status: 0 };
    if (acts.Close) {
      await hr.action("Close");
      again = await hr.send("Close");
    }
    const last = await balance(hr, "annual", "Alice Zhang");
    check("A2: the close runs once — a second close is not offered or posts nothing; the balance stays 5",
      (acts.Close === false || again.status !== 200 || again.body?.result === 0) && last.balance === 5, { acts, again: said(again), last });
  });
});

// ---- every view was generated ------------------------------------------------------------------
scenario(UI);
const views = viewSources();
check("views are generated with no declared view: every view payload the pages received (lists, details, forms) "
  + "says source generated", views.sources.length === 1 && views.sources[0] === "generated" && views.declared === 0, views);
check("no page reported an error of its own (console errors, uncaught exceptions) beside the refusals the scenarios ask for",
  unexpected().length === 0, unexpected());
await finish();

// VER-SCN-3510 — SCN-608 through the generated Web UI (PH-3 part 5c, DEC-123): a VAE whose
// requests were written under the versions 1.0 and 1.1 of the `leave` Buk and that was
// upgraded to 2.0 (run.py replays the sample year through the API up to the day of the
// upgrade, as buks/leave/demo/run.py does) is read and used in a browser.
//
//   NODE_PATH=/opt/node-tools/node_modules node scn_608.mjs INFO.json OUT.json [SHOTS]

import { api, as, check, finish, info, steps, viewSources, unexpected } from "./lib.mjs";
import { approve, attributed, employee, fillRequest, openRequest, request } from "./leave.mjs";

const old = info.requests;          // request of the sample → {slug, object_id, version, …}
const flight = info.in_flight;      // the request pending at the upgrade, read before it
const nameOf = (objectId) => info.employees.find((e) => e.object_id === objectId)?.name;

await steps("SCN-608", async () => {
  check(`precondition: the requests of the sample up to ${info.date} were written under 1.0 and 1.1 through the API, `
    + "the Buk was upgraded 1.0 → 1.1 → 2.0 by the administrator, and the port migrate took the requests in flight over",
    info.buk === "2.0" && Object.keys(old).length >= 20 && info.prepared.failed === 0, info.prepared);

  // step 2: a request written before the upgrades is read in the new shape
  await as("E10", async (hr) => {
    const r = await openRequest(hr, old.R012.slug);
    const data = hr.answer("/view")?.body?.data ?? {};
    check("step 2: R012, written under 1.0, is read on its generated page — Reason shows None (the default the lens "
      + "gives), its state cancelled and its period 2027-04-26 … 04-30 with 5 days are unchanged",
      r.state === "cancelled" && r.fields.reason === "None" && data.reason_code === "none"
      && r.fields["first day"] === "Apr 26, 2027" && r.fields["last day"] === "Apr 30, 2027" && r.fields.days === "5", r);
    await hr.shot("12-old-request-reason-none");
    const h = await hr.history();
    check("its timeline holds the versions written under 1.0, each with its actor and time", attributed(h) && h.length >= 3, h);
    const v11 = await openRequest(hr, old.R021.slug);
    check("step 3: R021, submitted under 1.1 with a reason, reads Vacation", v11.fields.reason === "Vacation", v11.fields);
  });

  // A1: the request that was pending at the upgrade keeps its approver and its due date
  const approver = nameOf(flight.approver);
  const who = info.employees.find((e) => e.object_id === flight.approver);
  await as(who.id, async (p) => {
    const r = await openRequest(p, flight.slug);
    const due = new Intl.DateTimeFormat("en-US", { year: "numeric", month: "short", day: "numeric", timeZone: "UTC" })
      .format(new Date(`${flight.due_on}T00:00:00Z`));
    check(`A1: ${flight.id}, pending at the upgrade to 2.0, keeps its approver (${approver}) and its due date (${flight.due_on})`,
      r.state === "pending" && r.fields["principal of the current approver"] === approver && r.fields["due on"] === due, { r, flight });
    const a = await approve(p, flight.slug);
    check(`A1: ${approver} finds it in the inbox and approves it under 2.0`, a.status === 200 && a.state === "applied", a);
    const after = await openRequest(p, flight.slug);
    const h = await p.history();
    check("the approval took effect — the request moved on (approved, or assigned to the next approver) — and the "
      + "timeline names the approver",
      (after.state === "approved" || after.fields["principal of the current approver"] !== approver)
      && h.some((x) => x.approvals.some((t) => t.includes(approver))), { state: after.state, fields: after.fields, h });
  });

  // step 3 in the browser: a request with a reason; the field offers the listed values only
  await as("E08", async (hugo) => {
    await fillRequest(hugo, { type: "annual", from: "2027-10-04", to: "2027-10-04" });
    const offered = await hugo.choose("Reason", "Vacation");
    // an optional choice has the empty entry "—", unless its declaration gives a default (D-5, DEC-135)
    const declares = (hugo.answer("/port")?.body?.fields ?? []).some((f) => f.name === "reason_code" && f.default != null);
    const values = ["None", "Vacation", "Family", "Medical", "Other"];
    check("the generated form offers the reason as a choice among the listed values only: none, vacation, family, medical, other",
      JSON.stringify(offered) === JSON.stringify(declares ? values : ["—", ...values]), offered);
    await hugo.shot("13-reason-choice");
    const r = await request(hugo, { type: "annual", from: "2027-10-04", to: "2027-10-04" });
    check("step 3: Hugo Martin submits a request with the reason vacation → stored with it",
      r.status === 200 && r.state === "pending" && r.fields.reason === "Vacation", r);
    // A2: a value outside the list cannot be chosen; the call a page would send is refused at the field
    const bad = await api("POST", `/api/v1/ui/${info.vae}/execute`, {
      object: hugo.who.object_id, port: "request",
      params: { leave_type: "annual", first_day: "2027-10-05", last_day: "2027-10-05", reason_code: "holiday" },
    }, await hugo.token());
    check("A2: a value outside the list as reason → the submission is refused (422) with the error at the field reason_code",
      bad.status === 422 && (bad.body?.errors ?? []).some((e) => e.field === "reason_code"), bad);
    // D-5 (DEC-135): a choice whose declaration gives a default. The parameter of the Buk
    // that declares none is given one on the way to the page, so the check does not
    // depend on the version of the Buk.
    const form = /\/api\/v1\/ui\/[^/]+\/port$/;
    await hugo.page.route(form, async (route) => {
      const answer = await route.fetch();
      const body = await answer.json().catch(() => null);
      for (const f of body?.fields ?? []) if (f.name === "reason_code" && f.default == null) f.default = "none";
      await route.fulfill({ response: answer, json: body });
    });
    await employee(hugo);
    await hugo.action("Request");
    await fillRequest(hugo, { type: "annual", from: "2027-10-07", to: "2027-10-07" });
    const preselected = (await hugo.field("Reason").getByRole("button").innerText()).replace("▾", "").trim();
    const posted = hugo.page.waitForRequest((q) => q.method() === "POST" && /\/execute$/.test(new URL(q.url()).pathname));
    // the list is read and left as it is: the form sends the value it started from
    await hugo.field("Reason").getByRole("button").click();
    const list = hugo.page.getByRole("listbox");
    await list.waitFor();
    const offeredWithDefault = (await list.getByRole("option").allInnerTexts()).map((x) => x.trim());
    await hugo.page.keyboard.press("Escape");
    await list.waitFor({ state: "detached" });
    await hugo.shot("13a-reason-default");
    const sent = await hugo.send("Request");
    const params = (await posted).postDataJSON()?.params ?? {};
    await hugo.page.unroute(form);
    check("a choice that declares a default offers one entry for no reason, not two: the list has no \"—\", the form "
      + "starts from the default (None) and sends it",
      JSON.stringify(offeredWithDefault) === JSON.stringify(values) && preselected === "None"
      && sent.status === 200 && params.reason_code === "none", { offeredWithDefault, preselected, params, sent: sent.status });
  });
  await as("E11", async (keiko) => {
    const r = await request(keiko, { type: "annual", from: "2027-10-06", to: "2027-10-06" });
    check("step 4: Keiko Tanaka submits a request without a reason → it reads None",
      r.status === 200 && r.fields.reason === "None", r);
  });
});

const views = viewSources();
check("every view payload of these pages was generated (no declared view)",
  views.sources.length === 1 && views.sources[0] === "generated" && views.declared === 0, views);
check("no page reported an error of its own", unexpected().length === 0, unexpected());
await finish();

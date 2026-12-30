// The trial walk in headless Chromium: every step is done in the generated web client.
// Screenshots go to shots/ (deviceScaleFactor 1); what each page says is printed.
const { open, fillForm, main } = require('./lib.js');
const APP = 'http://127.0.0.1:18080/app/';
const DESK = APP + '#/o/e0000001-0000-4000-8000-000000000002';
const short = t => t.split('\n').filter(l => l.trim() && !/^(Skip to|UBOS$|RECORDS|Sign out|Inbox$|审批步骤 Claim step$|部门 Department$|报销单 Expense claim$|报销台 Expense desk$|员工 Staff member$)/.test(l)).join('\n');
let n = 0;
async function shot(p, name) { n += 1; const f = `shots/${String(n).padStart(2, '0')}-${name}.png`; await p.screenshot({ path: f, fullPage: true }); console.log(`\n##### ${f}\n` + short(await main(p))); }
async function claimsList(p) { await p.goto(APP + '#/c/ExpenseClaim'); await p.getByText(/\d+ shown|Nothing|No /).first().waitFor(); await p.waitForTimeout(500); }
async function openClaim(p, invoice) { await claimsList(p); await p.locator('tr', { hasText: invoice }).locator('a').first().click(); await p.getByText('History').first().waitFor(); await p.waitForTimeout(500); }
async function submit(p, values) { await p.goto(DESK); await p.getByRole('button', { name: /提交报销单/ }).click(); await p.locator('form').waitFor(); await fillForm(p, values); }
async function send(p) { await p.locator('form button[type=submit]').click(); await p.waitForTimeout(1500); }
(async () => {
  // 1. the employee submits a claim of USD 300 and one of USD 900
  let { b, p } = await open('chen');
  await submit(p, { spent_on: '2026-12-28', amount: '300', category: 'Travel', description: 'Taxi to the airport', invoice_number: 'INV-2026-001' });
  await shot(p, 'chen-submit-300-form'); await send(p); await shot(p, 'chen-submit-300-done');
  await submit(p, { spent_on: '2026-12-29', amount: '900', category: 'Office', description: 'Conference registration', invoice_number: 'INV-2026-002' });
  await shot(p, 'chen-submit-900-form'); await send(p); await shot(p, 'chen-submit-900-done');
  await claimsList(p); await shot(p, 'chen-sees-own-claims');
  await b.close();
  // a colleague of the same department sees none of them
  ({ b, p } = await open('dana'));
  await claimsList(p); await shot(p, 'dana-colleague-sees-no-claim');
  await b.close();
  // 2. the manager approves both
  ({ b, p } = await open('ines'));
  await p.getByRole('button', { name: 'Approve' }).first().waitFor(); await shot(p, 'ines-manager-inbox-two-approvals');
  await p.getByRole('button', { name: 'Approve' }).first().click(); await p.getByText('Approved.').waitFor(); await p.waitForTimeout(800);
  await shot(p, 'ines-approved-first');
  await p.getByRole('button', { name: 'Approve' }).first().click(); await p.getByText('Approved.').waitFor(); await p.waitForTimeout(800);
  await shot(p, 'ines-approved-second');
  await claimsList(p); await shot(p, 'ines-sees-department-claims-300-approved-900-waits-for-finance');
  await b.close();
  // 3. finance approves the claim of USD 900
  ({ b, p } = await open('fay'));
  await p.getByRole('button', { name: 'Approve' }).first().waitFor(); await shot(p, 'fay-finance-inbox-900-level-2');
  await p.getByRole('button', { name: 'Approve' }).first().click(); await p.getByText('Approved.').waitFor(); await p.waitForTimeout(800);
  await claimsList(p); await shot(p, 'fay-sees-all-claims-both-approved');
  // 4. finance marks both paid
  for (const inv of ['INV-2026-002', 'INV-2026-001']) {
    await openClaim(p, inv);
    if (inv === 'INV-2026-002') await shot(p, 'fay-claim-900-approved');
    await p.getByRole('button', { name: /标记已付款/ }).click(); await p.waitForTimeout(1000);
    if (inv === 'INV-2026-002') await shot(p, 'fay-mark-paid-form');
    if (await p.locator('form button[type=submit]').count()) await send(p);
    if (inv === 'INV-2026-002') await shot(p, 'fay-mark-paid-done');
  }
  await openClaim(p, 'INV-2026-002'); await shot(p, 'fay-claim-900-paid');
  await b.close();
  // 5. an edit after the payment is refused
  ({ b, p } = await open('chen'));
  await openClaim(p, 'INV-2026-002'); await shot(p, 'chen-claim-900-paid');
  // the web client offers the action no longer (the button is disabled) ...
  console.log('amend button disabled:', await p.getByRole('button', { name: /修改/ }).isDisabled());
  // ... and the Server refuses the call when the form is opened by its address
  const claimUrl = p.url(); const claimId = claimUrl.split('/o/')[1];
  await p.goto(claimUrl + '/do/amend'); await p.locator('form').waitFor(); await p.waitForTimeout(500);
  await fillForm(p, { description: 'Changed after payment', category: 'Meals' });
  console.log('amend submit disabled:', await p.locator('form button[type=submit]').isDisabled());
  await shot(p, 'chen-amend-after-paid-not-possible');
  // ... and past the web client: the same call sent to the REST facade from this page, as chen
  const answer = await p.evaluate(async (id) => {
    const t = await (await fetch('/api/v1/identity/sign-in', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ username: 'chen', password: 'dev-password' }) })).json();
    const r = await fetch(`/api/v1/acme/ExpenseClaim/${id}/amend`, { method: 'POST', headers: { 'content-type': 'application/json', authorization: 'Bearer ' + t.token }, body: JSON.stringify({ description: 'Changed after payment', category: 'meals' }) });
    return 'POST /api/v1/acme/ExpenseClaim/' + id + '/amend  (as chen, after the payment)\n\nHTTP ' + r.status + '\n' + JSON.stringify(await r.json(), null, 2);
  }, claimId);
  await p.evaluate((t) => { const m = document.querySelector('main') || document.body; m.innerHTML = '<h1>REST: edit after paid</h1><pre style="white-space:pre-wrap;font-size:14px"></pre>'; m.querySelector('pre').textContent = t; }, answer);
  await shot(p, 'chen-amend-after-paid-refused-by-server');
  await p.goto('about:blank'); await p.goto(APP); await p.getByText('Sign out').waitFor();
  await openClaim(p, 'INV-2026-002'); await shot(p, 'chen-claim-900-unchanged');
  // 6. a second claim with the same invoice is refused
  await submit(p, { spent_on: '2026-12-30', amount: '120', category: 'Meals', description: 'Dinner with a customer', invoice_number: ' inv-2026-001' });
  await shot(p, 'chen-duplicate-invoice-form');
  // the web client shows the refusal of the Server under the field for a moment only, then
  // draws the form again without it (a defect of the web client of the kit): the
  // screenshot is taken at the moment the message is in the page, the next one after it
  await p.evaluate(() => { window.__t = []; new MutationObserver(() => { const has = /duplicate_invoice/.test(document.querySelector('main').innerText); const l = window.__t[window.__t.length - 1]; if (!l || l[0] !== has) window.__t.push([has, Date.now()]); }).observe(document.body, { subtree: true, childList: true, characterData: true }); });
  await p.locator('form button[type=submit]').click();
  await p.getByText(/duplicate_invoice/).waitFor({ timeout: 5000 });
  n += 1; await p.screenshot({ path: `shots/${String(n).padStart(2, '0')}-chen-duplicate-invoice-refused-message.png` });
  console.log(`\n##### shots/${String(n).padStart(2, '0')}-chen-duplicate-invoice-refused-message.png (taken while the message was shown)`);
  await p.waitForTimeout(2000);
  console.log('refusal message shown/hidden at (ms):', JSON.stringify(await p.evaluate(() => window.__t)));
  await shot(p, 'chen-duplicate-invoice-form-after-the-message-vanished');
  await claimsList(p); await shot(p, 'chen-claims-still-two');
  await b.close();
  // 7. the monthly summary per department
  ({ b, p } = await open('fay'));
  await p.goto(DESK); await p.getByRole('button', { name: /月度汇总表/ }).waitFor(); await shot(p, 'fay-desk-actions');
  await p.getByRole('button', { name: /月度汇总表/ }).click(); await p.locator('form').waitFor(); await p.waitForTimeout(500);
  await shot(p, 'fay-monthly-summary-form'); await send(p); await shot(p, 'fay-monthly-summary-december');
  await b.close();
})().catch(e => { console.log('WALK FAILED', e); process.exit(1); });

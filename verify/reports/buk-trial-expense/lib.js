const { chromium } = require('playwright');
const BASE = 'http://127.0.0.1:18080/app/';
async function open(user) {
  const b = await chromium.launch();
  const ctx = await b.newContext({ viewport: { width: 1280, height: 900 }, deviceScaleFactor: 1 });
  const p = await ctx.newPage();
  p.on('console', m => { if (m.type() === 'error') console.log('CONSOLE', m.text()); });
  await p.goto(BASE);
  await p.locator('input[name=username]').fill(user);
  await p.locator('input[name=password]').fill('dev-password');
  await p.locator('button[type=submit]').click();
  await p.getByText('Sign out').waitFor();
  return { b, p };
}
async function dump(p, label) {
  console.log('=== ' + label + ' ' + p.url());
  console.log(await p.locator('#main, main, body').first().innerText());
  console.log(await p.locator('main input, main button, main select, main textarea, main a').evaluateAll(els => els.map(e => '  [' + e.tagName + ' name=' + (e.name||'') + ' type=' + (e.type||'') + ' "' + (e.innerText||'').slice(0,50).replace(/\n/g,' ') + '" ' + (e.getAttribute('href')||'') + ']').join('\n')));
}
module.exports = { open, dump, BASE };
async function fillForm(p, values) {
  for (const [k, v] of Object.entries(values)) {
    if (k === 'category') {
      await p.locator('form button.select').click();
      await p.getByRole('option', { name: new RegExp(v, 'i') }).click();
    } else {
      await p.locator(`form [name=${k}]`).fill(v);
    }
  }
}
async function main(p) { return (await p.locator('main, #main').first().innerText()); }
module.exports.fillForm = fillForm; module.exports.main = main;

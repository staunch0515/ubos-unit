// Screenshots of the generated user interface for devkit_smoke.sh: sign in to the web
// client of a development Server, open the list of a class and the form of a new object.
//
//   node devkit_shot.mjs <base url> <username> <password> <class label> <out dir>
//
// Playwright is taken from the module named by PLAYWRIGHT (a path or a module name;
// default "playwright"); CHROME names a browser binary to use instead of Playwright's.
// Prints one JSON line: the texts the checks of the smoke test look for.
import { createRequire } from "node:module";
import { join } from "node:path";

const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT || "playwright");
const [base, user, password, label, out] = process.argv.slice(2);

const browser = await chromium.launch(process.env.CHROME ? { executablePath: process.env.CHROME } : {});
try {
  const context = await browser.newContext({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2 });
  const page = await context.newPage();
  await page.goto(`${base}/app/`);
  await page.locator('input[name="username"]').fill(user);
  await page.locator('input[name="password"]').fill(password);
  await page.getByRole("button", { name: "Sign in" }).click();
  const link = page.getByRole("link", { name: label, exact: true }).first();
  await link.click();
  await page.getByRole("heading", { name: label }).waitFor();
  await page.getByRole("table").waitFor();
  await page.waitForLoadState("networkidle");
  await link.scrollIntoViewIfNeeded();
  const list = await page.locator("main").innerText();
  await page.screenshot({ path: join(out, "generated-ui-list.png") });
  await page.getByRole("link", { name: "New" }).or(page.getByRole("button", { name: "New" })).first().click();
  await page.getByRole("button", { name: /save|create/i }).first().waitFor();
  await page.waitForLoadState("networkidle");
  const form = await page.locator("main").innerText();
  await page.screenshot({ path: join(out, "generated-ui-form.png") });
  console.log(JSON.stringify({ list, form }));
} finally {
  await browser.close();
}

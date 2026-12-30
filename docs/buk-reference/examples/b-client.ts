// Call the example Buk b-logic with the TypeScript SDK (docs/buk-reference/10-external-interfaces.md).
//
// The Buk must be installed (b-build.sh builds the archive, `ubos-dev-install` installs
// it) and the SDK built once:
//
//     (cd packages/sdk-ts && npm ci && npm run build)
//     node docs/buk-reference/examples/b-client.ts [http://127.0.0.1:8080]
//
// Node.js 22.18 or later runs a .ts file as it is. The import below is the path of the
// SDK in this repository.
//
// NOT RUNNABLE FROM THE DEVELOPER KIT: the kit does not ship the TypeScript SDK, and
// `@ubos/sdk` is not published to a package registry yet. Once it is, an application
// runs `npm install @ubos/sdk` and imports "@ubos/sdk" instead of the path below. With
// the kit alone, use b-client.py (standard library only), which makes the same calls.

import { connect, FlowPortUnavailable, UbosError } from "../../../packages/sdk-ts/dist/index.js";

const url = process.argv[2] ?? "http://127.0.0.1:8080";
let failed = false;
function expect(what: string, ok: boolean, got?: unknown): void {
  console.log((ok ? "ok   " : "FAIL ") + what + (ok ? "" : "  got " + JSON.stringify(got)));
  if (!ok) failed = true;
}

// connect: signs in with the password, then makes the UBTP handshake. `transport` is
// "ws" (WebSocket, the default) or "http".
const c = await connect({
  url,
  vae: "acme",
  auth: { kind: "password", username: "admin", password: "dev-password" },
  transport: "http",
});

const tag = Math.random().toString(16).slice(2, 8);
const title = `Sdk ${tag}`;

// get: one object by its canonical URI
const shelf = await c.get<{ name: string }>("ubos://acme/Shelf/main");
expect("get reads the shelf", shelf.body.name === "Main shelf", shelf.raw);

// invoke: a port call. The SDK sends an idempotency key of its own and reuses it when
// it retries, so a call is made once.
const added = await c.invoke("ubos://acme/Shelf/main", "add_book", { title, pages: 320, price: "12.00" });
const book = (added.result as { book: string }).book;
expect("invoke add_book is committed and gives the result of the logic", added.outcome === "committed" && added.commits.length === 1 && !!book, added.raw);

// decimals are exact text, never floating-point numbers: 12.5 is refused before it is sent
try {
  await c.invoke("ubos://acme/Shelf/main", "add_book", { title: "Float", pages: 1, price: 12.5 });
  expect("a floating-point number is refused", false);
} catch (e) {
  expect("a floating-point number is refused (LOGIC.FLOAT_TO_DECIMAL)", e instanceof UbosError && e.code === "LOGIC.FLOAT_TO_DECIMAL", e);
}

const lent = await c.invoke(book, "lend", { member: "m-1", days: 10 });
expect("invoke lend", (lent.result as { to: string }).to === "lent", lent.raw);

// an error is an instance of the class of its code
try {
  await c.invoke(book, "lend", { member: "m-2", days: 10 });
  expect("a refusal of the kernel is thrown", false);
} catch (e) {
  expect("a refusal of the kernel: FlowPortUnavailable", e instanceof FlowPortUnavailable, e);
}

// a refusal of the logic: the code, and the business reason at the start of the message
try {
  await c.invoke("ubos://acme/Shelf/main", "add_book", { title: " ", pages: 3 });
  expect("a refusal of the logic is thrown", false);
} catch (e) {
  const details = (e as UbosError).details as { message?: string; fields?: string[] } | null;
  const reason = (details?.message ?? "").split(":")[0];
  expect("a refusal of the logic: RULE.VALIDATION_FAILED, reason title_required, field title",
    e instanceof UbosError && e.code === "RULE.VALIDATION_FAILED" && reason === "title_required" && details?.fields?.[0] === "title", details);
}

// query: every item of a criteria query, page by page in one snapshot
const found: string[] = [];
for await (const x of c.query<{ title: string }>(`from Book where this.title == "${title}"`, { pageSize: 50 })) found.push(x.objectId);
expect("query finds the book", found.length === 1 && found[0] === book, found);

// history: the commits of the object
const h = await c.history(book);
expect("history lists the commits of the book", JSON.stringify(h).includes("create"), h);

await c.invoke(book, "give_back");
await c.close();
process.exit(failed ? 1 : 0);

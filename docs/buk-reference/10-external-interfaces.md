# 10. External interfaces: how programs call a Buk

A Buk has no API of its own. Its classes and ports are reached through the interfaces of
the UBOS Server, which are the same for every Buk: once a Buk is installed, each of its
ports can be called, each of its objects read and queried — by a program, by the
generated web client, by another system.

This chapter describes those interfaces from the point of view of a program that uses a
Buk, and how a Buk gets onto a Server. Everything shown was run against `ubos-server` of
this repository in the `dev` preset, in memory and on PostgreSQL, with the example Buk
`examples/b-logic/` and the two client programs:

| File | What it is |
|---|---|
| `examples/b-build.sh` | checks, tests, packs, signs and verifies the example Buks |
| `examples/b-client.py` | a Python client, standard library only: sign-in, the REST facade, UBTP over HTTP |
| `examples/b-client.ts` | a TypeScript client with the SDK `packages/sdk-ts` |

The normative texts are STD-PROTO-001 … -020 (`standard/spec/15-ubtp.md`) for the
protocol and the interface items IF-NOD-001 … -007 (UBTP), IF-NOD-020 … -027 (REST
facade), IF-NOD-067 … -069 (packages, test clock) of
`docs/50-system/40-systems/02-nod/03-interfaces.md`. Where the Server differs from an
interface item, this chapter says what the Server does.

## 10.1 The map

| Interface | Address | For |
|---|---|---|
| **UBTP** (the protocol) | `POST /ubtp/v1` (HTTP), `GET /ubtp/v1` (WebSocket, subprotocol `ubtp.v1`), `GET /ubtp/v1/stream` (server-sent events) | everything: port calls, reads, queries, history, subscriptions, change sets |
| **REST facade** | `/api/v1/{vae}/{class}…` | reading an object, a simple query, calling a port — with nothing but an HTTP client |
| **Identity** | `/api/v1/identity/…` | sign-in, principals, roles, API keys |
| **Pending changes, work** | `/api/v1/pending/{vae}/…`, `/api/v1/work/{vae}/…` | approving and rejecting pending changes; tasks and inboxes |
| **Generated UI** | `/api/v1/ui/{vae}/…`, `/app/` | what the web client uses: navigation, forms, inbox, history |
| **Operator** | `/api/v1/admin/…` | installing Buks, the test clock, jobs, schedules |
| **Health** | `/livez`, `/readyz`, `/startupz` | probes; `/readyz` names the preset and the access mode |
| **SDKs** | `crates/ubos-sdk` (Rust), `packages/sdk-ts` (TypeScript) | UBTP with sessions, retries, paging and typed errors |

`{vae}` is the authority of the VAE (`acme` in the examples: `vae` of `forge.toml` and
`--vae` of the Server). A Server that serves several tenants takes the tenant from the
token or from the header `ubtp-tenant`.

The REST facade is a thin translation into UBTP: a request is turned into one UBTP
message on a session of the caller, and the answer is the body of the UBTP result. What
is true of UBTP — authorization, idempotency, refusals — is true of the facade.

## 10.2 Signing in: tokens and keys

Every request is made by a **principal** (a DID such as
`did:ubos:acme:1e517d74-…`), with a role. The Server knows three credentials:

| Credential | How to get it | How to send it |
|---|---|---|
| session token `<tenant>.<secret>` | `POST /api/v1/identity/sign-in` | `Authorization: Bearer <token>`; in a UBTP handshake `credentials: {kind: "bearer", token}` |
| API key `<tenant>.ak.<secret>` | `POST /api/v1/identity/principals/{did}/api-keys` | the same header; in a handshake `credentials: {kind: "api_key", key}` |
| none (`dev`) | — | only in the `dev` preset |

### Sign-in

```
curl -s -X POST http://127.0.0.1:8080/api/v1/identity/sign-in \
    -H 'content-type: application/json' \
    -d '{"username":"admin","password":"dev-password"}'
```

```json
{"token": "acme.YcRyPbCnvi6Y…", "session_id": "b72bd80c-…",
 "principal": "did:ubos:acme:9cf34080-…", "level": "password",
 "expires_at": "2026-12-30T16:56:20.000000Z"}
```

Members of the request: `username`, `password`, optionally `totp` (the second factor) and
`device`. A wrong password answers 403 `IAM.DENIED` with
`explanation: {reason: "invalid_credentials"}`; repeated failures are delayed and finally
locked. `POST /api/v1/identity/sign-out` ends the session; `GET /api/v1/identity/me`
answers who the token is.

A request with a token the Server does not know answers 403 `IAM.DENIED`,
`explanation: {reason: "invalid_token"}`.

### Principals, roles and API keys

An administrator creates the principals a program or a person acts as:

| Request | Body | Answer |
|---|---|---|
| `POST /api/v1/identity/principals` | `{kind: "human" \| "service" \| "agent", name, role}` | `{did, kind, name, state: "invited", role}` |
| `POST /api/v1/identity/principals/{did}/password` | `{username, password}` | the principal can sign in |
| `POST /api/v1/identity/principals/{did}/roles` | `{roles: [...]}` (the whole set) or `{add: [...], remove: [...]}` | the principal with its roles; its open sessions are closed |
| `POST /api/v1/identity/principals/{did}/api-keys` | `{name, scopes: [...], ip_ranges?, ttl_secs?}` | `{key, key_id, expires_at, scopes}` — the key is shown once |
| `DELETE /api/v1/identity/api-keys/{key_id}` | | the key is revoked |

The `role` is what the access policies of a Buk name (`rooms.user`, `rooms.admin`): the
role decides which ports the principal may call. The scopes of an API key (`read`,
`write`, `admin`, `read:<Class>`, `write:<Class>`, `vae:<authority>`) narrow what the key
may do; a key never exceeds its principal.

For an integration, create a principal of kind `service` with the role it needs and give
it an API key with the scopes it needs.

### The presets

| | `dev` | `server` | `production` |
|---|---|---|---|
| Start | `ubos-server --memory --preset dev --admin admin:dev-password` | `--preset server`, or a configuration file | a configuration file only (`server.preset = "production"`) |
| First administrator | `--admin USERNAME:PASSWORD` on the command line | the same option, or `ubos-server bootstrap` | `ubos-server bootstrap --config ubos.toml` prints an invitation; `POST /api/v1/identity/invitations/{token}` with `{password}` accepts it |
| A request without a credential | accepted, as the default principal of the VAE | refused: 403 `IAM.DENIED` | refused |
| Access (`--access`) | `open`: without policies a principal may do everything | `policy`: a principal may do what the policies of the branch grant, nothing else | `policy` |
| Test clock (`/api/v1/admin/clock`) | yes | no (`LOGIC.NOT_AVAILABLE`) | no |
| Requirements | none | none | TLS, a database, the root key and backups must be configured, or the Server does not start |

Two consequences for a Buk author:

- **Test with `--access policy`.** In the `dev` preset everything is permitted, so a Buk
  without access policies seems to work. Start the development Server with
  `--preset dev --access policy` to see what a real installation permits
  (`/readyz` answers `"access":"policy"`); `ubos-dev-install` works there as well.
- **`"access":"open"` in `/readyz` does not mean that the policies of a Buk are off.**
  It says what holds where nothing restricts: with `open`, a branch **without any
  policy** permits everything. As soon as one enabled `Policy` object exists — the first
  Buk that ships policies — ports, reads and writes are decided by the policy set, with
  `open` exactly as with `policy`. What stays different with `open`: the named
  permissions of kernel operations (`workflow.start`, `commit.raw`, `branch.create`, …)
  are not asked, so a missing `workflow.start` policy shows only with `policy` and in
  the installed tests of `forge test`, which decide as `policy` does
  ([P-33](12-pitfalls-and-limits.md#p-33)). The session of the web client reports the
  same word (`access` of `GET /api/v1/ui/{vae}/session`).
- The sign-in, the token and every request are the same in all presets; only the first
  administrator and the defaults differ. A client written against `dev` runs against
  `production` unchanged — over HTTPS.

## 10.3 The REST facade

Three routes (IF-NOD-020, -021). All take the credential of 10.2 and the optional query
parameter `branch` (default `main`).

| Request | Meaning | UBTP equivalent |
|---|---|---|
| `GET /api/v1/{vae}/{class}/{slug}` | read the object `ubos://{vae}/{class}/{slug}` | `query {read}` |
| `GET /api/v1/{vae}/{class}?q=<criterion>` | query the class; `q` is an L1 expression over `this`, or a whole query text starting with `from ` | `query {query}` |
| `POST /api/v1/{vae}/{class}/{slug}/{port}` | call a port; the body is the JSON map of its parameters | `mutate {port}` |

The address of an object is its class and its **slug**. An object that logic created
without a slug has its object identifier as slug.

### Read

```
curl -s http://127.0.0.1:8080/api/v1/acme/Shelf/main -H "Authorization: Bearer $TOKEN"
```

```json
{"items": [{"object_id": "b1061c00-0000-4000-8000-000000000001", "class": "Shelf", "slug": "main",
            "canonical": "ubos://acme/Shelf/main", "branch": "main",
            "body": {"name": "Main shelf"}, "valid": {"from": "2026-01-01", "to": null},
            "version_hash": "sha256:377c…", "redirected": false}],
 "evaluated_at": {"main": "sha256:308e…"}}
```

The object is `items[0]`: `body` holds its fields, `state` its lifecycle state when the
class has one, `version_hash` the version read, `evaluated_at` the commit the read was
made at.

### Query

```
curl -s -G http://127.0.0.1:8080/api/v1/acme/Book -H "Authorization: Bearer $TOKEN" \
    --data-urlencode 'q=this.pages > 100'
```

The answer has the same shape with one item per object. Without `q` every object of the
class is listed (the first page). For ordering, paging and the other members of a query
use UBTP.

### Port call

```
curl -s -X POST http://127.0.0.1:8080/api/v1/acme/Shelf/main/add_book \
    -H "Authorization: Bearer $TOKEN" -H 'content-type: application/json' \
    -H 'Idempotency-Key: add-0001' \
    -d '{"title":"Dune","pages":612,"price":"9.50"}'
```

```json
{"process_id": "00000000-0000-4000-8000-00000000000d",
 "commits": ["sha256:a15c…"],
 "versions": {"5422cf2a-…": "sha256:307b…"},
 "warnings": [],
 "result": {"book": "5422cf2a-…", "class": "Book", "shelf": "Main shelf", "uri": "ubos://acme/Book/dune"}}
```

| Member | Meaning |
|---|---|
| `result` | what the function of the port returned ([chapter 06](06-logic.md), `return`) |
| `commits` | the commit the call made; empty for a call that changed nothing (a query port) |
| `versions` | the new version of every object the call wrote |
| `process_id` | the process: its record, journal and history are found under it |
| `pending` | present instead of a commit when an approval rule requires approval — see below |

The answer is the UBTP result, not the `{result, commit_id, cseq}` that the interface
item IF-NOD-021 sketches; the route is `/api/v1/{vae}/{class}/{slug}/{port}`, not
`/v1/{vae}/{class}/{id}/ports/{port}`.

**Numbers.** Decimals and money amounts are sent and received as **text**
(`"price": "9.50"`); integers as JSON numbers. A JSON number with a fraction is refused
(`LOGIC.FLOAT_TO_DECIMAL`). Dates are `"2026-03-02"`, instants
`"2026-03-02T09:00:00.000000Z"` (UTC, six fraction digits).

**Idempotency.** With the header `Idempotency-Key`, a repeated request of the same
principal with the same body returns the first answer and does nothing; the same key with
another body is `TXN.IDEMPOTENCY_MISMATCH`. Send a key with every call that must not
happen twice (a retry after a timeout).

**Pending changes.** When an approval rule of the Buk requires approval for the port, the
call is not committed: the answer is **HTTP 202** with `commits: []`, `result: null` and
`pending`, the stored pending change with its `pending_change_id` and its `steps` (who
must approve). The approver decides with
`POST /api/v1/pending/{vae}/changes/{id}/approve` (or `/reject`, `/withdraw`,
`/reassign`; `GET …/changes` lists them; IF-NOD-026). The final approval applies the
change in a new process.

### Refusals

A refusal is an RFC 9457 problem document with the HTTP status of the code
(STD-ERR-002; [chapter 11](11-errors.md)):

```
HTTP/1.1 422 Unprocessable Entity
content-type: application/problem+json

{"type": "urn:ubos:error:RULE.VALIDATION_FAILED", "title": "RULE.VALIDATION_FAILED",
 "status": 422, "detail": "", "code": "RULE.VALIDATION_FAILED",
 "explanation": {"fields": ["title"], "message": "title_required: a book has a title"}}
```

A client decides on `code`. For a refusal of the logic of a Buk, the **business reason**
is the text before the first colon of `explanation.message` (`title_required`), and
`explanation.fields` names the parameters it is about ([chapter 06](06-logic.md), `fail`). `detail` is
usually empty: do not parse it.

### Not there

- **No OpenAPI document.** IF-NOD-022 (`GET /v1/{vae}/openapi.json`) is not implemented
  by the Server. The machine-readable description of a Buk is its model: `forge types`
  generates TypeScript types from a project, and the effective class with its ports is
  read over UBTP (`query {class: {name}}`).
- **No create, update or delete of objects by REST** (`POST`/`PATCH` on a class, the
  `history` and `timeline` sub-resources and the `asof`, `time`, `filter`, `sort`,
  `cursor` parameters of IF-NOD-020 are not routes of the Server). Objects of a Buk are
  changed through its ports; history and time travel are UBTP requests.

## 10.4 UBTP

UBTP is a message protocol (STD-PROTO-001). Every message is an envelope

```json
{"v": "1.0", "id": "m1", "type": "mutate", "body": {…}}
```

with `type` one of `handshake`, `mutate`, `query`, `subscribe`, `unsubscribe`, … and the
answer a `result` or an `error` frame that names the request in `reply_to`.

### Over HTTP

`POST /ubtp/v1` takes one message and answers `{"responses": [<frame>, …]}`.

1. **Handshake** (IF-NOD-001, STD-PROTO-002). Its answer names the session in the header
   `Ubtp-Session`:

```json
{"v": "1.0", "id": "h", "type": "handshake",
 "body": {"vae": "acme", "versions": ["1.0"], "credentials": {"kind": "bearer", "token": "acme.YcRy…"}}}
```

```
HTTP/1.1 200 OK
ubtp-session: sess-f88bb46f…

{"responses": [{"v": "1.0", "id": "s1", "type": "result", "reply_to": "h",
  "body": {"version": "1.0", "abi": "1.0", "session_id": "sess-f88bb46f…", "encoding": "json",
           "principal": {"did": "did:ubos:acme:1e517d74-…", "kind": "human", "authority": "acme"},
           "limits": {"frame_bytes": 16777216, "window": 8, "retention": 100}, "features": []}}]}
```

2. **Every later message** carries the header `Ubtp-Session: <session>`.

Over WebSocket the same messages travel as frames on one connection, and `emit` frames
of subscriptions arrive on it; over HTTP they arrive on `GET /ubtp/v1/stream`.

### `mutate` (IF-NOD-002, STD-PROTO-010)

The body carries `branch` (default `main`), optionally `idempotency_key`, `base`,
`message`, `reason`, and exactly one request:

| Request | Body member | For |
|---|---|---|
| a port call | `port: {target, name, params}` | **what a client of a Buk uses** |
| a raw commit | `commit: {changes: [...]}` | principals with the permission `commit.raw` only (import, Forge, administrators in `dev`); `validate_only: true` validates without committing |
| a change set action | `change_set: {action: "submit" \| "approve" \| "merge", id}` | installing a Buk (10.6) |
| a revert | `revert: {change_set}` (or `{process_id}`, `{commit}`) | taking an installation or upgrade back ([chapter 09](09-upgrades.md)) |
| branches, merges, bulk, work, ledger and package requests | `create_branch`, `merge`, `bulk`, … | STD-PROTO-014 |

```json
{"v": "1.0", "id": "m1", "type": "mutate",
 "body": {"branch": "main", "idempotency_key": "lend-0001",
          "port": {"target": "ubos://acme/Book/dune", "name": "lend", "params": {"member": "m-1", "days": 10}}}}
```

`target` is the canonical URI or the object identifier. The result body is
`{process_id, commits, versions, warnings, result}` (or `pending`), as in 10.3. A **query
port** is called with `mutate` as well; it makes no commit.

An error frame:

```json
{"v": "1.0", "id": "s9", "type": "error", "reply_to": "m3",
 "body": {"code": "FLOW.PORT_UNAVAILABLE", "message": "FLOW.PORT_UNAVAILABLE",
          "details": {"port": "lend", "state": "lent"}, "process_id": "…"}}
```

`body.details` is what the REST facade shows as `explanation`.

### `query` (IF-NOD-003, STD-PROTO-011)

The body carries the coordinates — `branch`, and optionally `asof` (valid time), `time`
(transaction time) or `commit` — and exactly one request:

| Request | Body member | Answer (`body`) |
|---|---|---|
| read one object | `read: "<uri>"`; with `schema_version: n` the body in an earlier schema version ([chapter 09](09-upgrades.md)) | `{items: [item], evaluated_at}` |
| criteria query | `query: "<text>"` or `query: {from, where, order_by, limit, …}` (DAT-Query, [chapter 06](06-logic.md)); `cursor` for the next page | `{items, cursor?, evaluated_at}` — items are whole objects here |
| history | `history: {target}` | the commits of the object |
| timeline | `timeline: {target}` | its valid-time segments |
| difference | `diff: {from: {branch, time}, to: {branch, time}}` | the changed objects |
| view payload | `view: {…}` | what a generated form shows |
| explanation | `explain: {target, kind, …}` | a decision, a validation, a cascade |
| introspection | `class: {name}`, `dispatch: {class, port}`, `buks: {}`, `pending_change: {pending_change_id}`, ledger reads, … (STD-PROTO-015) | one item each |

```json
{"v": "1.0", "id": "m2", "type": "query",
 "body": {"branch": "main", "query": "from Book where this.pages > 100 order by this.title limit 50"}}
```

An item is `{object_id, class, slug, body, state?, valid, version_hash, …}`.

Reads are filtered by the access policies of the branch: an object the principal may not
read is absent from a query, and a read of it answers `IAM.NOT_FOUND` — the same answer
as for an object that does not exist.

### `subscribe` (IF-NOD-004, -005, STD-PROTO-012)

`subscribe` with `target: "<uri>"`, `query: {…}` or `events: {types: [...]}` follows an
object, the objects of a query, or released events; the Server then sends `emit` frames
with a cursor, and a subscription resumes from its last cursor after a reconnection
(`from_cursor`). The SDKs do this; a client written by hand should use the WebSocket
binding for it.

## 10.5 The SDKs

Both SDKs speak UBTP and have the same layers: transport (HTTP and WebSocket), session
(handshake, sign-in, reconnection), operations, and a typed layer for generated types.

Both live in this repository and neither is part of the developer kit (10.6 says what a
kit user does today).

| Operation | TypeScript (`packages/sdk-ts`, `@ubos/sdk`) | Rust (`crates/ubos-sdk`) |
|---|---|---|
| connect | `connect({url, vae, auth, transport?})` | `Client::connect(Config::new(url, vae, auth))` |
| read | `c.get(uri, selectors?)` → `Item` (`body`, `version`, `class`, `slug`, `objectId`) | `c.read(uri, &selectors)` |
| query | `for await (const x of c.query(text \| object, {pageSize}))` | `c.query(…)`, `c.query_page(…)` |
| call a port | `c.invoke(target, port, params, options?)` → `MutateResult` (`result`, `commits`, `versions`, `outcome`, `pendingChangeId`) | `c.invoke(…)` |
| history, timeline, diff, explain | `c.history(target)`, `c.timeline(target)`, `c.diff(a, b)`, `c.explain(…)` | the same names |
| subscribe | `c.subscribe(target, handler)` | `c.subscribe(…)` |
| change sets, revert | `c.mutate({change_set: …})`, `c.revert({change_set})` | `c.change_set(…)`, `c.revert(…)` |

`auth` is `{kind: "password", username, password}`, `{kind: "api_key", key}`,
`{kind: "token", token}` or `{kind: "dev"}` (in Rust `Auth::Password`, `Auth::ApiKey`,
`Auth::Token`, `Auth::Dev`).

What the SDKs do for the caller:

- **Idempotency keys.** Every mutation gets a key (UUIDv7) that is reused when the SDK
  retries, so a call is made once. Pass `idempotencyKey` to choose it.
- **Retries.** Only codes the registry marks retryable (`TXN.HEAD_MOVED`,
  `TXN.READ_SET_CHANGED`, …) and transport failures are retried, with back-off, within the
  deadline of the call.
- **Typed errors.** An error is an instance of the class of its code
  (`FlowPortUnavailable`, `RuleValidationFailed`, …) with `code`, `details`, `retryable`,
  `status`. `details` is the `details` of the error frame.
- **Exact numbers.** A floating-point number anywhere in the parameters is refused before
  it is sent (`LOGIC.FLOAT_TO_DECIMAL`): pass decimals as text.
- **Paging** within one snapshot, and subscriptions that resume.

`forge types <project> --out <dir>` generates `types.ts` for a project: typed bodies,
query builders, and one typed function per port (`Book.ports.lend(c, uri, {member, days})`).

## 10.6 Examples

Both examples call the Buk `b-logic` (a shelf of books: the ports `add_book`, `books`,
`lend`, `give_back` …). To run them:

```
# 1. build the archives (forge on the PATH, or FORGE=<path>)
bash docs/buk-reference/examples/b-build.sh /tmp/b-dist

# 2. a development Server
ubos-server --memory --preset dev --admin admin:dev-password &

# 3. install the Buk (10.7)
ubos-dev-install /tmp/b-dist/b-logic-1.0.0.buk

# 4. the clients
python3 docs/buk-reference/examples/b-client.py
(cd packages/sdk-ts && npm ci && npm run build)
node docs/buk-reference/examples/b-client.ts
```

In the developer kit the examples are under `reference/examples/`: steps 1 to 3 and the
Python client run there as they are (`bash reference/examples/b-build.sh`,
`python3 reference/examples/b-client.py`). The last two lines need this repository,
because the kit has no TypeScript SDK (see below).

Each prints one line per check (`ok   …`) and exits with 1 when a check fails.

### Python (no SDK)

The core of `examples/b-client.py`: sign in, then a session of UBTP over HTTP.

```python
def http(base, method, path, body=None, headers=None):
    h = {"content-type": "application/json"}
    h.update(headers or {})
    data = None if body is None else json.dumps(body).encode()
    req = urllib.request.Request(base + path, method=method, headers=h, data=data)
    try:
        with urllib.request.urlopen(req, timeout=60) as r:
            return r.status, json.loads(r.read() or b"null"), r.headers
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"null"), e.headers


class Ubtp:
    def __init__(self, base, token):
        self.base, self.n = base, 0
        handshake = {"v": "1.0", "id": "h", "type": "handshake",
                     "body": {"vae": "acme", "versions": ["1.0"],
                              "credentials": {"kind": "bearer", "token": token}}}
        _, r, headers = http(base, "POST", "/ubtp/v1", handshake)
        self.session = headers.get("Ubtp-Session")

    def send(self, type_, body):
        self.n += 1
        msg = {"v": "1.0", "id": "m%d" % self.n, "type": type_, "body": body}
        _, r, _ = http(self.base, "POST", "/ubtp/v1", msg, {"Ubtp-Session": self.session})
        return r["responses"][0]

    def call(self, target, port, params=None, key=None):
        body = {"branch": "main", "port": {"target": target, "name": port, "params": params or {}}}
        if key:
            body["idempotency_key"] = key
        r = self.send("mutate", body)
        if r["type"] != "result":
            raise Refused(r["body"])          # code, details
        return r["body"]


st, r, _ = http(base, "POST", "/api/v1/identity/sign-in", {"username": "admin", "password": "dev-password"})
u = Ubtp(base, r["token"])
added = u.call("ubos://acme/Shelf/main", "add_book", {"title": "Dune", "pages": 612, "price": "9.50"})
book = added["result"]["book"]
u.call(book, "lend", {"member": "m-1", "days": 10})
try:
    u.call(book, "lend", {"member": "m-2", "days": 10})
except Refused as e:
    assert e.code == "FLOW.PORT_UNAVAILABLE"       # a refusal of the kernel: the book is lent
try:
    u.call("ubos://acme/Shelf/main", "add_book", {"title": "", "pages": 1})
except Refused as e:
    assert e.details["message"].split(":")[0] == "title_required"    # a refusal of the logic
```

The script does the same over the REST facade (read, port call with `Idempotency-Key`,
refusal, query) — 13 checks.

### TypeScript (SDK)

From `examples/b-client.ts`:

```ts
import { connect, FlowPortUnavailable, UbosError } from "@ubos/sdk";

const c = await connect({
  url: "http://127.0.0.1:8080",
  vae: "acme",
  auth: { kind: "password", username: "admin", password: "dev-password" },
  transport: "http",
});

const shelf = await c.get<{ name: string }>("ubos://acme/Shelf/main");

const added = await c.invoke("ubos://acme/Shelf/main", "add_book", { title: "Dune", pages: 612, price: "9.50" });
const book = (added.result as { book: string }).book;

await c.invoke(book, "lend", { member: "m-1", days: 10 });
try {
  await c.invoke(book, "lend", { member: "m-2", days: 10 });
} catch (e) {
  if (e instanceof FlowPortUnavailable) console.log("the book is lent");
}

try {
  await c.invoke("ubos://acme/Shelf/main", "add_book", { title: " ", pages: 3 });
} catch (e) {
  const details = (e as UbosError).details as { message?: string; fields?: string[] };
  const reason = (details.message ?? "").split(":")[0];        // "title_required"
}

for await (const x of c.query<{ title: string }>('from Book where this.pages > 100', { pageSize: 50 }))
  console.log(x.objectId, x.body.title);

await c.close();
```

**Where the SDK comes from.** In this repository the example imports the built SDK by
its path, `../../../packages/sdk-ts/dist/index.js`. The developer kit does **not** ship
the TypeScript SDK, and `@ubos/sdk` is not published to a package registry yet: with the
kit alone, the TypeScript example does not run, and the Python example above — standard
library only — is the one that works. Once the SDK is published, an application installs
it with `npm install @ubos/sdk` and imports `"@ubos/sdk"` as the listing shows.

## 10.7 Installing a Buk

A Server installs a Buk only as a **signed archive with a verification record**, through
a **change set that a second administrator approves**. The author's part:

```
forge check && forge test
forge pack                                  # dist/<name>-<version>.buk
forge sign dist/<name>-<version>.buk --key publisher.key --publisher dist/publisher.json
forge verify dist/<name>-<version>.buk --publishers dist/publisher.json \
    --key verifier.key --did did:web:verifier.example --verifier dist/verifier.json
                                            # dist/<name>-<version>.verification.json
```

A key file holds an Ed25519 seed as 64 hexadecimal characters. `forge sign --publisher`
and `forge verify --verifier` write the DID documents of the publisher and of the
verifier; `--key` and `--did` of `forge verify` go together. For an **upgrade**,
`forge verify` takes `--previous <installed archive>` ([chapter 09](09-upgrades.md)).

### With the helper

`forge` has no `install` command ([L-3](12-pitfalls-and-limits.md#l-3)); the kit has a
helper for development.

On a development Server:

```
ubos-dev-install dist/<name>-<version>.buk [--server http://127.0.0.1:8080] [--admin admin:dev-password]
```

(`crates/ubos-forge/packaging/kit/bin/ubos-dev-install`, a POSIX shell script that needs
`curl`.) It takes `publisher.json`, `verifier.json` and
`<name>-<version>.verification.json` from the directory of the archive, and installs or
upgrades. It is for development: it creates the second administrator with a fixed
password.

### The route sequence

What the helper does, and what an operator or a deployment script does on any Server
(IF-NOD-067, -068; all operator routes take an administrator's bearer token):

| # | Request | Purpose |
|---|---|---|
| 1 | `POST /api/v1/identity/sign-in` `{username, password}` | the administrator's token |
| 2 | `POST /api/v1/identity/principals` `{kind: "human", name, role: "admin"}`, then `POST /api/v1/identity/principals/{did}/password` `{username, password}` | once per Server: a **second administrator**, because a change set is approved by somebody other than its author |
| 3 | `POST /api/v1/admin/buks/trust` `{did: <publisher.json>, role: "publisher"}` | trust the publisher's key |
| 4 | `POST /api/v1/admin/buks/trust` `{did: <verifier.json>, role: "verifier"}` | trust the verifier's key |
| 5 | `POST /api/v1/admin/buks/install` `{archive: <the .buk file as JSON>, verifications: [<the record>]}` | **stage**: the answer is `{buk, version, action: "install" \| "upgrade", change_set, loader, plan}`. Nothing of `main` has changed. |
| 6 | UBTP `mutate {change_set: {action: "submit", id}}` as the administrator | submit the change set |
| 7 | UBTP `mutate {change_set: {action: "approve", id}}` as the **second** administrator | approve |
| 8 | UBTP `mutate {change_set: {action: "merge", id}}` as the administrator | merge: the Buk is installed |

Then `GET /api/v1/admin/buks` lists the installed Buks and
`GET /api/v1/admin/buks/item?buk=<name>` one of them with its items.
`POST /api/v1/admin/buks/remove {buk}` stages a removal the same way, and
`mutate {revert: {change_set}}` takes a merged installation or upgrade back ([chapter 09](09-upgrades.md)).

The **plan** of step 5 is what the administrator approves: the items added, changed and
removed by category (classes, logic, sheets, seeds, views, …), the capabilities the logic
asks for, the class changes of an upgrade with their classification, and `reversible`.

What the staging checks, and how it refuses (HTTP status and `code` of a problem
document):

| Refusal | Cause |
|---|---|
| 409 `PKG.NOT_VERIFIED` | no record of a trusted verifier; or the record was made over another installed version (an upgrade needs `forge verify --previous`) |
| 422 `PKG.SIGNATURE_INVALID` | the archive is not signed by a trusted publisher, or was changed after signing |
| 422 `PKG.ARCHIVE_INVALID`, `PKG.MANIFEST_INVALID` | the file is not a sound archive |
| 422 `PKG.VALIDATION_FAILED` | an item does not install on this VAE, or a shipped scenario fails on its data; the findings say which |
| 409 `PKG.NAMESPACE_VIOLATION` | a class of the Buk is outside its namespaces, or the namespace belongs to another Buk |
| 409 `PKG.RESOLUTION_FAILED` | a dependency is missing, or the version is lower than the installed one |
| 409 `TXN.ALREADY_EXISTS` | the same version is staged and its change set still waits |
| 403 `IAM.DENIED` | the caller is not an administrator |

After the merge the classes of the Buk appear in the navigation of the web client
(`/app/`), and its ports can be called over every interface of this chapter.

### The test clock

In the `dev` preset the clock of the Server can be set, so that a script replays business
time (IF-NOD-069): `POST /api/v1/admin/clock {"set": "2027-03-01T08:00:00.000000Z", "run":
true}` sets it and runs the work that is due — timers of workflows, schedules, jobs —
before it answers; `{"advance": "2d"}` moves it forward. The clock only goes forward.
`buks/rooms/demo/run.py` replays a week that way.

## 10.8 Checklist for a client

- [ ] It signs in (or holds an API key) as a principal with the role the Buk's policies
      name; it never relies on the `dev` preset's open access.
- [ ] It changes data only through ports.
- [ ] It sends decimals and money as text, instants in the canonical form.
- [ ] It sends an idempotency key with every call that must not happen twice.
- [ ] It decides on the `code` of a refusal and reads the business reason from the start
      of `details.message` (`explanation.message` over REST); it never compares sentences.
- [ ] It handles `pending` (HTTP 202): the call was accepted and waits for an approval.
- [ ] It treats `IAM.NOT_FOUND` as "not there or not visible".

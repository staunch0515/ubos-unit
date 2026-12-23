# UBOS web client (`@ubos/workspace`)

The generated Web UI of UBOS (PH-3 step 5, DEC-122): a server-driven renderer
(DSN-WSP-001). Every screen is drawn from a payload of the Server's route group
`/api/v1/ui/{vae}` (IF-NOD-071 … IF-NOD-077): the classes and ports a principal may use,
the fields with their states, the actions, the inbox and the history. The client holds no
class, field, port or role of any business package — installing a Buk is all it takes for
its screens to appear.

TypeScript, React 19, React Aria components, TanStack Table, Vite.

## Use

```
npm ci
npm run build        # type check, then the static build in dist/
npm run typecheck
npm run lint
```

The Server serves the build at `/app` from the directory `server.web_root` of its
configuration (IF-NOD-078); in the dev mode:

```
ubos-server --preset dev --access policy --web clients/web/dist …
```

`npm run dev` serves the client with hot reload and proxies `/api` to the Server named by
`UBOS_SERVER` (default `http://127.0.0.1:8080`). `verify/scenarios/web/setup.py` starts a
Server with a sample Buk, a sample organisation and this client.

## Sign-in

`POST /api/v1/identity/sign-in` with a username and a password (and the code of an
authenticator, when the Server asks for one). The answer is a bearer token; the client
keeps it in `sessionStorage` for the tab and sends it as `Authorization: Bearer` with every
request. No cookie is set (DEC-078). `GET /api/v1/ui` then names the VAEs of the
principal's tenant; the client works in the first (the default VAE) or in the one the
address names (`?vae=<name>`). A Server of several tenants is told which tenant signs in
by `?tenant=<name>`.

## Structure

| Path | Content |
|---|---|
| `src/api.ts`, `src/types.ts` | the calls and the shapes of the payloads |
| `src/theme.ts`, `src/styles.css` | the design tokens of `docs/50-system/40-systems/06-wsp/design/tokens.json` as CSS custom properties (light and dark), and the layout; no colour or size is written in the client |
| `src/App.tsx` | sign-in, shell, navigation, routes (`#/inbox`, `#/c/<class>`, `#/c/<class>/new`, `#/o/<object>`, `…/edit`, `…/do/<port>`, `…/history`) |
| `src/widgets/` | the widget catalogue 1.0 (DSN-WSP-002) |
| `src/screens/` | sign-in, list, detail, form of an object, form of a port, inbox, history |

## Widget catalogue 1.0

| Widget | Shows | Edits |
|---|---|---|
| `text` | text; a value that names an object or a principal as its name | text field |
| `number` | integer, tabular figures | number field with steps |
| `decimal` | exact decimal as written | text field with the decimal keyboard |
| `date` | calendar date | date field |
| `instant` | instant with its time zone | date-and-time field (UTC) |
| `enum` | the value in words | select |
| `reference` | the title of the object, as a link | picker over the objects of the target class the principal may read |
| status badge | the lifecycle state as a text badge (DSN-WSP-214) | — |
| timeline | the changes of an object: who, when, what, why, approvals (DSN-WSP-108) | — |
| action bar | the ports of an object; unavailable ones disabled with the reason (DSN-WSP-107) | — |

A widget name the catalogue does not hold is rendered read-only by the generic widget and
reported once on the console (DSN-WSP-002).

## Validation

The Server validates. A form sends its values while they are typed (`POST view` with
`staged`, `POST port` with `params`) and shows the errors the Server returns per field;
sending the form shows the errors of the refusal the same way (DSN-WSP-104).

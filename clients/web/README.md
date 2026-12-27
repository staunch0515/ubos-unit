# UBOS web client (`@ubos/workspace`)

The generated Web UI of UBOS (PH-3 step 5, DEC-122): a server-driven renderer
(DSN-WSP-001). Every screen is drawn from a payload of the Server's route group
`/api/v1/ui/{vae}` (IF-NOD-071 … IF-NOD-077, IF-NOD-079): the classes and ports a principal may use,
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
| `principal` | the display name of the person | picker over the people the Server reports for the field (`GET candidates`, IF-NOD-079); in a form without such a source, a text field |
| `checkbox` | Yes or No | a choice of Yes and No (and nothing, for an optional value without a default) |
| status badge | the lifecycle state as a text badge (DSN-WSP-214) | — |
| timeline | the changes of an object: who, when, what, why, approvals (DSN-WSP-108) | — |
| action bar | the ports of an object; unavailable ones disabled with the reason (DSN-WSP-107) | — |

A widget name the catalogue does not hold is rendered read-only by the generic widget and
reported once on the console (DSN-WSP-002).

## Validation

The Server validates. A form sends its values while they are typed (`POST view` with
`staged`, `POST port` with `params`) and shows the errors the Server returns per field;
sending the form shows the errors of the refusal the same way (DSN-WSP-104). The Server
names the fields a refusal is about — a rule over several fields, a refusal of the logic of
a port — and the message is shown below each of them; only an error that names no field
of the form is shown above it (part 5c, DEC-123).

## Ports, results and the inbox (part 5c, DEC-123)

The actions and the navigation hold the ports the Server reports; a port its declaration
keeps out of user interfaces (`ui: {hidden: true}`) is never among them, and a port is
named by its `ui.label` where it has one. The result of a port is shown whatever its
shape: a value, the members of a map as names and values, the items of a list. In the
inbox an approval is passed on by picking a person from the list the Server reports
(`GET candidates`, IF-NOD-079); the action is offered where the approval names the user.

Reject and Withdraw of an inbox item ask before they act (DEC-135): the item shows what
will end, and nothing is sent until the same button is pressed again; Back leaves the
item as it is. Where the Server names the ports that refuse and take back the approval
of an item (`instead` of the subject, IF-NOD-073), Reject and Withdraw execute those
ports (`POST execute`) — a port with parameters is opened as its form — and an action
whose port the user cannot call is not offered; the pending change itself is rejected
or withdrawn only where the Server names none.

## Tables of results, today and people (PH-4 part 3d, DEC-138)

A result that is a list of records of one shape is a table (`src/screens/Port.tsx`): the
columns are the fields the port declares for its result (`result_fields` of `POST port`),
each under its label and shown by its widget, else the members of the records under their
names. A value without a declaration is shown by its form: an instant with hours and
minutes, a date, a principal by name, an object as a link with its title — the Server
adds `related` and `principals` to the answer of `POST execute`. A `date` parameter the
port wants prefilled with today arrives with the date as its `default`; a parameter that
picks a person arrives with the widget `principal`. The client names no class, field,
port or package for any of this.

## Modes, order and references (PH-4 part 2b, DEC-138)

The client asks for view payloads in the modes of the standard (STD-CLS-023): `view` for
the page of an object, `edit` for its form, `create` for the form of a new object and
`list` for the list of a class. A page shows the fields in the order of the payload, which
is the order of their declaration; the columns of a list are the first seven of them that
hold a value in a loaded row.

A value that names an object for which the payload gives no name — an address, an object
identifier, the value of a reference field — is shown as "(not visible)" with the end of
the reference, never as its `ubos://` address. An identifier is shortened to its end,
where identifiers made one after the other differ. A field without a value starts from
the default its declaration gives, and the form sends it; the select of an optional field
offers the empty choice "—" only when the field declares no default. A query port that
answers nothing says "No result."; "Done." is said of a command.

The screens behind the sign-in are loaded when one is first shown (`React.lazy`), so the
build is several files, the largest about 285 kB (90 kB compressed).

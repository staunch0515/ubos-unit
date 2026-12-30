# 14. The generated user interface

The Server serves a web client at `/app`. Nothing of it is written for a Buk: every
screen is drawn from what the Server reports about the installed model for the person who
is signed in. This chapter says what each screen shows, at which address, and which
declaration of the Buk changes it — so that a Buk author knows what people will see
before a browser is opened, and can walk the Buk in a browser at the end (section 10).

It describes the web client of developer kit 0.2.0 (`web/` of the kit; the source is
`clients/web/src`, the payloads come from `crates/ubos-node/src/ui.rs`). The pictures are
from the expense Buk of `verify/reports/buk-trial-expense/`, whose labels are bilingual.

`forge test` sees none of this. A Buk whose tests are green can still have an inbox
that shows the wrong people an approval, a card without the amount, or a button nobody
can press ([chapter 12](12-pitfalls-and-limits.md), L-15).

## 1. Sign-in, and the people of a development Server

`http://127.0.0.1:8080/app/` asks for a username and a password. On a development
Server (`ubos-server --memory --preset dev --admin admin:dev-password`) the one account
that exists is `admin`.

**`admin` is the administrator of the Server, not a user of your Buk.** As soon as a Buk
that ships policies is installed, `admin` sees no class at all
([P-20](12-pitfalls-and-limits.md#p-20)). Make one person per role of the Buk and sign
in as that person — `ubos-dev-install` says so when it ends:

```
S=http://127.0.0.1:8080
TOKEN=$(curl -s -X POST "$S/api/v1/identity/sign-in" -H 'content-type: application/json' \
    -d '{"username":"admin","password":"dev-password"}' | sed 's/.*"token":"\([^"]*\)".*/\1/')
person() {   # person <username> <display name> <role>
  DID=$(curl -s -X POST "$S/api/v1/identity/principals" -H "Authorization: Bearer $TOKEN" \
      -H 'content-type: application/json' \
      -d "{\"kind\":\"human\",\"name\":\"$2\",\"role\":\"$3\"}" | sed 's/.*"did":"\([^"]*\)".*/\1/')
  curl -s -o /dev/null -X POST "$S/api/v1/identity/principals/$DID/password" \
      -H "Authorization: Bearer $TOKEN" -H 'content-type: application/json' \
      -d "{\"username\":\"$1\",\"password\":\"dev-password\"}"
  echo "$1 $DID"
}
person chen "Chen Employee" absence.employee
person hana "Hana HR"       absence.hr
```

The DID that is printed is what a field or a parameter holding a person contains. Where
the Buk has a directory (recipe 9 of [chapter 13](13-recipes.md)), fill it as the
administrator of the Buk before anybody else can work.

The session belongs to the browser tab: a second tab signs in again, so two people can
be open side by side. The header shows the name of the person, the roles and **Sign
out**. `?vae=<authority>` in the address chooses the VAE when the person has several.

`/readyz` of a development Server says `"access":"open"`. The policies of an installed
Buk are in force all the same; what `open` means is in
[P-33](12-pitfalls-and-limits.md#p-33).

## 2. Addresses

The client is one page; the part of the address after `#` names the screen. An address
can be opened directly, kept as a bookmark or sent to a colleague.

| Address | Screen |
|---|---|
| `/app/#/inbox`, `/app/#/`, `/app/` | the inbox (section 7) |
| `/app/#/c/<Class>` | the list of a class (section 4) |
| `/app/#/c/<Class>/new` | the form of a new object — only where the person may create objects directly, which the recipes permit to nobody ([P-28](12-pitfalls-and-limits.md#p-28)) |
| `/app/#/o/<object id>` | the page of an object (section 5) |
| `/app/#/o/<object id>/do/<port>` | the form of a port, then its result (section 6) |
| `/app/#/o/<object id>/history` | the history of an object: who changed what and when, with the approvals |
| `/app/#/o/<object id>/edit` | the form that changes an object directly — only with the permission `update` |

`<Class>` is the name of the class as declared (`AbsenceRecord`), `<object id>` the
identifier of the object, `<port>` the name of the port. An address of something the
person may not read answers as for something that does not exist.

## 3. Navigation

The left column has **Inbox** — with the number of approvals and tasks that wait — and,
under **Records**, the classes the person may use.

- A class is listed when the person may `read` the class or at least one of its objects,
  or may create an object of it. A person without a role of the Buk sees nothing of it.
- The entry is the `label` of the class; its `description` is the tooltip and the line
  under the title of the list. The order is by class name.
- There is no menu of actions. An action is a port of an object: people reach "submit a
  claim" by opening the desk object and pressing its button. **The one object a Buk
  ships (the "desk") is the entry point of the Buk**; name its class and the object so
  that a person recognises it ("Expense desk").
- Every class a person may read is in the list, also step and decision objects. Do not
  permit `read` on a class to people who have no use for it.

## 4. The list of a class

![The list of a class](img/ui-list.png)

- The rows are the objects **the person may read** — the row rule of the `read` policy
  ([chapter 04](04-access.md) §6). A colleague without that right sees "Nothing to show."
- The first column, **Name**, opens the object. It shows the field `name`, `title`,
  `label` or `code` of the object — the first that exists — and else the end of its
  identifier (`…d59763d9`). Give a class one of these fields when its objects should be
  recognised in lists and links.
- The other columns are the first **seven** fields, in the order of their declaration,
  that hold a value in a loaded row. Declare the fields people look for first.
- **Status** is the last column of a class with a lifecycle: the state, with its first
  letter in upper case (`submitted` → "Submitted").
- A principal (a DID) is shown as the name of the person; a `date` as "Dec 28, 2026"; an
  `instant` in UTC ([L-1](12-pitfalls-and-limits.md#l-1)); an `enum` value with its
  first letter in upper case; a field that holds the identifier of an object the person
  may read as a link.
- **Filter** and the sorting by a column head work on the rows that are loaded; **Load
  more** asks for the next page. **New** appears only for a person who may create
  objects of the class directly.

## 5. The page of an object

![The page of an object: actions above, fields below](img/ui-object-page.png)

- The head: the label of the class (a link to its list), the name of the object, the
  state as a badge, **History**, and **Edit** for a person with the permission `update`.
- **The actions** are the ports of the object, in the order of their names:

  | A port is … | when |
  |---|---|
  | a button | the person holds its permission, the state admits it (`states` of the port) and its guards hold |
  | a **disabled** button, with the reason as tooltip | the person holds the permission, and the state forbids it ("Not possible in the current state"), a guard fails ("Not possible for you on this object") or a rule blocks it |
  | not shown | the person does not hold the permission, or the port is `ui: {hidden: true}` |

  A query port is drawn as a plain link, a command port as a button. A port whose call
  will wait for an approval says "needs approval".

  So a port that is not allowed "now" stays visible and grey: in the picture the claim
  is paid and all four command ports are disabled. A page with many grey buttons is the
  sign of ports that one role should not have been permitted at all — give them a
  permission of their own.
- **The text of a button** is `ui.label` of the port, else the port name. The client
  writes it in lower case with the first letter in upper case, and turns `_`, `.` and
  `-` into blanks: `mark_paid` → "Mark paid", `label: Mark Paid` → "Mark paid",
  `label: Approve PO` → "Approve po". A label in another script is shown as written.
  Do not rely on capitals inside a label.
- **The fields** follow in the order of their declaration, each with its `label` (drawn
  in capitals) and its `description` as tooltip; an empty field shows "—". Field labels
  are shown as written.

## 6. The form of a port and its result

Pressing an action opens `#/o/<id>/do/<port>`: the title is the label of the port, the
line under it its `description`, the fields its parameters.

- A parameter is drawn by its type: text, number, decimal, a date picker, a date and
  time, a choice (`enum`, with the allowed values), a checkbox. `label` is the caption,
  `description` the hint under the field, `required` the star.
- `ui: {defaults: {<parameter>: <value>}}` fills a field at the start; `today` is the
  date of the Server ([P-27](12-pitfalls-and-limits.md#p-27)).
  `ui: {widgets: {<parameter>: principal}}` makes a text parameter a picker of people,
  which sends the DID ([L-6](12-pitfalls-and-limits.md#l-6)).
- While a person types, the Server checks the values and the errors appear under their
  fields. The kernel does not check port parameters on BPA 1.0
  ([P-3](12-pitfalls-and-limits.md#p-3)), so what is refused in the end is what the
  logic refuses.
- A port without parameters shows "Nothing needs to be filled in." and the button.
- The button that sends the form carries the label of the port; **Cancel** goes back to
  the object.

**When the state or a guard forbids the port**, the form opened by its address says
**"This is not possible now."** in a banner, and its button is disabled:

![The form of a port the state forbids](img/ui-port-form-not-possible.png)

The Server refuses the call in any case (`FLOW.PORT_UNAVAILABLE` with the state,
`FLOW.GUARD_FAILED` with the guard); the disabled button only spares the person the
attempt. A rule such as "a paid claim is not changed" is therefore proved by a test of
the port (`error: FLOW.PORT_UNAVAILABLE`), and seen in the browser as a grey button.

**The result page.** After a successful call the same address shows:

| Outcome | The page says |
|---|---|
| a command | "Done." and the result |
| a query with a result | "Done." and the result |
| a query without a result (null, or an empty list) | "No result." |
| a call that an approval rule holds | "Sent. It waits for approval." |

and the links **Back to** the object and **Inbox**. The result is drawn by its shape:

| The port returns | Shown as |
|---|---|
| a text, a number, a boolean | "Result: Paid" — a lower-case word such as `paid` gets its first letter in upper case |
| a map (`{"claim": …, "levels": 2}`) | a list of names and values. **The names are the keys of the map**, with `_` as a blank, in alphabetical order ([P-8](12-pitfalls-and-limits.md#p-8)); an identifier of an object the person may read is a link, a DID the name of the person |
| a map with `object_id` | a button **Open the result** in place of the list |
| a list of maps of one shape | **a table**, all rows on one page ([L-2](12-pitfalls-and-limits.md#l-2)) |
| any other list | its items one below the other |

![A list result drawn as a table](img/ui-result-table.png)

**`ui.result` gives a table its columns.** Without it the columns are the keys of the
records, in alphabetical order, under their names. With
`ui: {result: {fields: [{name, label, type, widget?}, …]}}` ([chapter 02](02-model.md))
the columns are those fields, in that order, under their labels, each shown by its type —
a `date` as a date, `widget: principal` as the name of a person. A column no row has a
value for is left out; a key of the records that `ui.result` does not name is not shown.
Return every row with the same keys, or the list is not a table.

## 7. The inbox

![The inbox of an approver: one card per approval](img/ui-inbox.png)

The inbox has up to three groups: **Waiting for your approval**, **Tasks**, and **Your
requests that wait for a decision**. With nothing in them it says "Nothing waits for
you."

**Which approvals a person sees** is decided by the approval rule *and* by the `approve`
policy: a pending change whose rule names a role is listed for everybody the policies
let `approve` its object. Narrow the `approve` policy to the designated approver
([chapter 05](05-approvals-and-workflows.md#inbox),
[P-35](12-pitfalls-and-limits.md#p-35)).

**A card** of an approval shows

- the heading "`<port label>`: `<class label>` `<name>`" — the port and the object the
  approval is asked on. That is **the step or decision object**, not the business
  object; with the usual port name the heading reads "Grant: Claim step …ca73f6a4";
- who asked, when, and until when the approval is open (30 days unless the rule says
  `expires_in`);
- **the fields of the step object**, as on its page. The amount and the summary in the
  picture are there because the Buk copied them onto the step
  ([P-36](12-pitfalls-and-limits.md#p-36)). The field that holds the identifier of the
  business object is the link to it;
- the buttons:

  | Button | Does |
  |---|---|
  | **Approve** | approves the pending change; the inbox says "Approved." |
  | **Reject** | with `ui: {approval: {reject: <port>}}` on the governed port: the port of the business object that stands for the rejection — a link to its form when it has parameters (a reason), else a question and the call. Not shown when the person cannot call that port (for example an approver of another level, [L-7](12-pitfalls-and-limits.md#l-7)). Without the annotation: the rejection of the pending change itself, with a reason, which the business object does not learn of ([P-13](12-pitfalls-and-limits.md#p-13)) |
  | **Reassign** | for an approver the rule names as a person: passes the approval on to somebody the policies let `read` and `approve` the object |
  | **History** | the history of the step object |

  Under "Your requests", the one button is **Withdraw** (the port of
  `ui.approval.withdraw` where there is one).

A refusal of a decision is shown in the card and stays there.

## 8. How a refusal is shown

| The refusal | Where a person sees it |
|---|---|
| the state or a guard forbids the port | before the call: a disabled button on the page, "This is not possible now." in the form (section 6) |
| the person lacks the permission | the action is not shown; a call by another way is refused by the Server (`IAM.DENIED`, or `IAM.NOT_FOUND` when the person may not read the object) |
| a value fails the live check of the form | under its field, while typing |
| the logic fails with `details: {fields: '["amount"]'}` | under each field named, with the `message` of the `fail` — so always name the fields ([chapter 06](06-logic.md)) |
| the logic fails without `fields`, a validation of a class, an invariant | in a banner above the fields, with the message |
| an object the person may not read | "Not found, or you are not permitted to see it.", or the wording of the Server for an unknown object |

The text is the `message` of the refusal: write messages a user understands, starting
with the business name of the reason (`"duplicate_invoice: this invoice is claimed
already"`). A failed guard shows the expression of the guard
([P-16](12-pitfalls-and-limits.md#p-16)).

> **Known defect of the web client of kit 0.2.0.** A refusal of a sent form can vanish
> after about 0.2 seconds: the form is drawn again without the message, and a field that
> held its default may say "… is required". It happens when the form is sent within
> 0.3 seconds of the last key stroke, as an automated walk does. The Server did refuse
> and nothing was written. Cause and what to do: [P-38](12-pitfalls-and-limits.md#p-38).

## 9. What a declaration changes, in one table

| Declaration | Effect in the user interface |
|---|---|
| `label`, `description` of a class | the entry of the navigation, the title and the line under it |
| a field `name`, `title`, `label` or `code` | the name of the object in lists, links and headings |
| the order of the fields | the columns of the list (the first seven with values), the order on the page and on an inbox card |
| `label`, `description` of a field | its caption and tooltip |
| `classification` of a field; `field_rules` of a lifecycle (`hidden`, `read_only`) | whether the field is shown, masked or editable in a state ([chapter 03](03-lifecycles.md)) |
| the `read` policy | which classes are in the navigation, which rows in a list, which links are links |
| `permission` of a port and its policy | whether the action is shown at all |
| `states`, `guards` of a port | whether the action is a button or a disabled button |
| `kind` of a port | a button (command) or a link (query); "Done." or "No result." |
| `ui.label` | the text of the action — first letter in upper case, the rest in lower case |
| `ui.hidden` | the action is not shown (not an access rule) |
| `label`, `description`, `required`, `type` of a parameter; `ui.defaults`, `ui.widgets` | the form |
| what the port returns; `ui.result` | the result page |
| an approval rule; the `approve` policy; the fields of the step object; `ui.approval` | the inbox |

What a Buk cannot change on BPA 1.0: the layout, the colours, a menu of actions, a
dashboard, a page of its own, the language of the client's own words ("Done.",
"Approve") and the time zone ([L-1](12-pitfalls-and-limits.md#l-1)). Labels and
messages are the Buk's and may be in any language.

## 10. Walk the Buk in a browser before it is called done

`forge test` proves the rules; it does not show what a person meets. Before a Buk is
handed over, install it on a fresh development Server
([chapter 00](00-overview.md) §3.8), make one person per role (section 1) and walk the
main path of the requirement — every step as the person who does it:

1. Sign in as each role once: is the navigation what that role needs, and no more?
2. Open the desk: are the actions there, with readable labels?
3. Send every form of the main path once with good values and once with a value the
   rules refuse: is the message under the right field, and does a user understand it?
4. For each approval: sign in as the approver. Is the card in the inbox of the right
   person **and of nobody else** (sign in as a colleague and as the approver of another
   level)? Does the card show what the approver decides on?
5. After the last step: is the object in its final state, are the actions that must no
   longer be possible grey, and does the list show a colleague without the right
   "Nothing to show."?
6. Open the address of an object as a person who may not read it.

Stop the Server afterwards; a development Server forgets everything when it stops. An
automated walk (Playwright or the like) works against the addresses of section 2 —
`verify/reports/buk-trial-expense/walk.js` is one. Wait for the result page or the
message before the next step, and mind the defect of section 8.

Standard and design: STD-CLS-003 (`ui.hidden`, `ui.label`), STD-CLS-023 (view modes);
`DSN-WSP-001` (no package code in the client), `DSN-WSP-104…112` (forms, lists, action
bar, history, inbox), IF-NOD-073 (`ui.approval`).

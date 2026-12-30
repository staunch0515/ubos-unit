# Appendix A. A working agreement for AI

A Buk is small, declarative and fully checked by `forge`, which suits an AI coding
assistant well — and an assistant that does not know UBOS writes a wrong one: it invents
keywords, and it rebuilds in logic what the kernel already does. This appendix is the
agreement an AI follows in a Buk project so that this does not happen. The agreement
itself is the file [`templates/CLAUDE.md`](templates/CLAUDE.md).

## 1. How to use the template

1. Create the project (`forge new <name>`), and copy `templates/CLAUDE.md` into its root
   folder. In the developer kit the template is `reference/templates/CLAUDE.md`.
2. Fill in the three values at its top: the name of the Buk, the path of the kit and the
   file that holds the requirement.
3. Write the requirement in plain words into `docs/requirement.md`
   ([the Chinese introduction](zh/README.zh.md) has an example).
4. Start the AI tool in the project folder and ask it to build the Buk from the
   requirement.

The file is plain Markdown without tool-specific syntax. Tools that read `CLAUDE.md` use
it as it is; for tools that read `AGENTS.md`, copy it unchanged under that name (or keep
both) — the kit ships the same text as `reference/templates/AGENTS.md`. Other tools take it as the first message or as a rules file.

The AI needs to be able to read the kit's `reference/` folder and to run `forge`. It
needs no network and no access to anything else.

## 2. What the agreement says, and why

| Section of the template | Rule | Why |
|---|---|---|
| 1 Read before you write | read the overview, all pitfalls, the nearest recipes and the chapter of what is being written; use only keywords the reference shows — [appendix B](appendix-b-keyword-index.md) lists them all | the formats are specific to UBOS; a keyword that looks plausible is usually wrong, and `forge check` does not catch every wrong one ([chapter 12](12-pitfalls-and-limits.md)) |
| 2 Restate and ask | write the requirement back as numbered rules and ask about the gaps, with a suggested default each | a requirement in plain words always leaves gaps; the rule numbers become the test names |
| 3 Propose and wait | classes, ports, states, roles, policies, approvals and a test per rule, confirmed before files are written | the model is the expensive thing to change later: a changed field or port is an upgrade ([chapter 09](09-upgrades.md)) |
| 4 Never implement what the kernel does | approvals, history, permission checks, concurrency, locks, the user interface | this is the most common mistake, and it produces a Buk that is larger, slower and less safe than one that declares ([chapter 00](00-overview.md) §1) |
| 4 … and the one thing it does not do | every port function checks the parameters its logic depends on | BPA 1.0 does not validate port parameters against their declaration: a required one may be absent, a value may have another type ([P-3](12-pitfalls-and-limits.md#p-3)); BPA 1.0.1 adds the check |
| 5 Check, test, fix | `forge check` and `forge test` after every change, until both are green | both run in seconds; the errors name the file and the step |
| 6 A shipped test per rule | every rule a scenario of `kind: buk`, a table of rule and test | the shipped tests run again at `forge verify` and at every installation: they are the proof the owner and the operator get |
| 6 … access rules apart | who may call or read what is tested in `tests/access.yaml`: `kind: scenario`, `fixture: installed`, with `authorize` and with `execute` on a feature branch | shipped `kind: buk` tests do not enforce access control ([P-18](12-pitfalls-and-limits.md#p-18)); the form is that of `examples/c-own-rows/tests/access.yaml` and [chapter 04](04-access.md) §7 |
| 6 … the negative test of every access rule | for every access rule write the negative test that would catch a leak through a port or a query: as a person who must not see an object, call every port of it, every list port and a query — and break the rule once to see the test fail | a row rule on `read` closes no port and no list ([P-31](12-pitfalls-and-limits.md#p-31)). In the trial of this reference the first policies let every employee read the state of every claim through a query port, with all other tests green; only the negative test found it. `authorize` alone proves nothing about a port ([P-32](12-pitfalls-and-limits.md#p-32)) |
| 7 Keys | demonstration keys for development only; never a real key | a signature is the publisher's word; it is the owner's step |
| 8 Show the result | pack, sign, verify, start a development Server, install, create a person per role | the owner judges screens, not YAML |
| 8 … walk it first | walk the main path in a browser before declaring done — every step as the person who does it, each approval also as a person who must not see it ([chapter 14](14-generated-ui.md) §10); an AI that cannot drive a browser says so and hands over the steps | `forge test` cannot see problems of the user interface: the inbox lists by the `approve` policy ([P-35](12-pitfalls-and-limits.md#p-35)), a card shows the step object only ([P-36](12-pitfalls-and-limits.md#p-36)), a refusal may vanish ([P-38](12-pitfalls-and-limits.md#p-38)). In the trial all three were found in the browser, none by a test |
| 9 Boundaries | only this project; no other tools; say what UBOS does not do | keeps the result a plain Buk |

## 3. Good questions

The second step decides the quality of the result. Good questions are specific, come all
at once, and carry a default the owner can accept with one word. For the expense
requirement of [the Chinese introduction](zh/README.zh.md):

| Gap | A good question |
|---|---|
| the threshold | "Is exactly USD 500.00 approved by the manager alone? Suggested: yes — above 500.00 means 500.01 and more." |
| who the manager is | "How do I know the manager of an employee? Suggested: an administrator keeps the departments, their managers and their people; the employee does not choose (recipe 9). Simpler alternative: the employee picks the manager when submitting, and nobody may pick themselves." |
| the department | "Managers see their department. When a department gets another manager, does the new one see the claims made before? Suggested: yes for claims that are still open, after the administrator hands them over; decided claims stay with the manager who decided." |
| the duplicate | "Is 'the same invoice' the same invoice number of the same vendor, ignoring upper and lower case and blanks? Does a rejected expense block its invoice number? Suggested: yes, and yes." |
| payment | "Who marks an expense paid — anybody of finance? Is a payment reference required? Suggested: finance, required." |
| the lock | "After payment nothing changes. Before payment, may the employee still correct an approved expense? Suggested: no — only until the first approval." |
| the summary | "The monthly summary per department: by which date — spent, submitted or paid? Which states count? Suggested: by the date spent; approved and paid expenses." |
| finance's own expenses | "A person of finance submits an expense above USD 500: who gives the second approval? The kernel never lets the requester approve. Suggested: another person of finance." |
| rejection | "May the manager and finance reject, with a required reason? May a rejected expense be submitted again? Suggested: yes; no, a new one is submitted." |

Poor questions are general ("any other requirements?"), one at a time, or about things
the kernel decides ("should I add an audit log?" — it exists).

## 4. What the owner checks at the end

- `forge check`: `0 findings, 0 errors`. `forge test`: `n of n tests passed`.
- `docs/rules.md`: every rule of the requirement has a row and a passing test; read the
  steps of two or three tests against the rule they claim to prove.
- No class or field that rebuilds the kernel: search the model for "history", "log",
  "approved_by", "locked", "version".
- `tests/access.yaml`: every "does not see" and "may not" has a step that expects the
  refusal — for a read, for every port of the object and for every list. Ask the AI
  which test fails when the row condition is removed from a policy.
- On the development Server, as a person of each role: the rule works, and the refusal
  reads well. As an approver: the inbox shows the own approvals, with what is needed to
  decide; as a colleague: it does not show them ([chapter 14](14-generated-ui.md) §10).

## 5. Limits of this agreement

The agreement is instructions, not enforcement. What is enforced is what `forge` checks
and what the shipped tests prove — which is why the agreement puts every rule into a
test. Two things no test of `forge` enforces: that a negative access test exists for
every way an object is reached, and that the user interface shows the right thing to
the right person. The agreement asks for both; the owner checks both (section 4). A rule nobody wrote down is not tested; the restatement of step 2 is where the
owner sees whether the AI understood.

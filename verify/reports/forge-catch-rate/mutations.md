# Seeded defects of the catch-rate measurement (DEC-148 item 5)

Twenty typical AI mistakes, each seeded alone into a copy of the expense Buk of the AI
trial (`verify/reports/buk-trial-expense/expense/`) by `mutations.py`. Each one is a
defect at run time: the Buk installs or packs, and then a person gets a wrong result, a
refusal or an error. `python3 mutations.py diff ../buk-trial-expense/expense <ID>` shows
the exact edit.

The last column names the item of DEC-148 that is meant to catch the mistake:

- **1** — `forge check` reports what fails at run time (rules, guards, keys, logic
  expressions; lifecycles, states and transitions; misspelt class members as errors;
  capabilities the logic uses and the manifest lacks);
- **2** — tests on the installed fixture enforce policies as a Server with
  `--access policy` does (FR-DEV-054), and the principal of a test step is honoured or
  is an error (FR-DEV-055);
- **not targeted** — a mistake in values at run time that no static check sees; only a
  test finds it;
- **already caught** — the Forge of DEC-147 already reports it.

| ID | Mistake | Run-time effect | DEC-148 |
|---|---|---|---|
| M01 | Typo in the field of a validation rule: `this.amout > 0` | the rule is null for every claim, so every submission is refused with `RULE.VALIDATION_FAILED` | 1 (rules; needs the field name resolved against the class, not only parsed) |
| M02 | Guard written with `&&` of the policy language in one string: `"this.level == 1 && ctx.principal == this.manager"` | the guard does not parse in the expression language; every finance rejection of a level-1 claim fails with `FLOW.GUARD_FAILED` | 1 (guards) |
| M03 | Misspelt class key `validation:` for `validations:` | the class has no validation rules; a claim of amount 0 written by any path is accepted (shown by the probe) | 1 (misspelt class members as errors) |
| M04 | Port `states: [submitted, accepted]`; the lifecycle has `approved`, not `accepted` | `amend` is unavailable in a state that exists (`FLOW.PORT_UNAVAILABLE`); the state list names a state that never occurs | 1 (states) |
| M05 | Port `transition: reject_finance`; the lifecycle has `reject` | finance cannot reject: the port answers `FLOW.PORT_UNAVAILABLE` | 1 (transitions) |
| M06 | Lifecycle URI with the name instead of the slug: `ubos://acme/Lifecycle/expense.claim` | no claim can be created: `MODEL.REFERENCE_INVALID` on every submission | 1 (lifecycles) |
| M07 | `this.amout` in the logic (the argument of the second-level step) | the second approval level of a large claim is never asked; the claim stays at level 1 | 1 (logic expressions; needs the field name resolved) |
| M08 | `params.new_manager` where the port declares `manager` | the change of a department's manager fails with `LOGIC.TYPE_ERROR` (`unknown member new_manager`) | 1 (logic expressions; needs the parameters of the port resolved) |
| M09 | Missing `)` in an expression in the args of a `do` | every finance rejection fails with `LOGIC.TYPE_ERROR` (`expected )`) | 1 (logic expressions) |
| M10 | Unclosed string in an expression in the `details` of a `fail` | the refusal of an unknown department becomes `LOGIC.TYPE_ERROR` instead of `RULE.VALIDATION_FAILED` naming the field | 1 (logic expressions) |
| M11 | Capability `run` missing from `forge.toml` while the logic does `run.workflow` | the packed Buk fails the check `capabilities` of `forge verify` and does not install (shown by the probe) | 1 (capabilities) |
| M12 | The policy that permits `workflow.start` removed | on a Server with `--access policy` every submission is refused, because the logic starts a workflow (Buk reference P-21) | 2 (installed tests enforce policies) |
| M13 | Port policy without the row condition (the leak of the trial) | any employee reads and calls the claims of others | already caught (the negative test of the trial) |
| M14 | Row condition on a port policy without `resource is UBOS::Branch` (the denial of the trial) | a manager cannot approve the claim of their own department: `IAM.NOT_FOUND` | already caught (the access test of the trial) |
| M15 | A test step names its person with `as:`, which `execute` ignores | the test meant for another person runs with no principal and passes for the wrong reason; a step `as:` the claimant is refused (shown by the probe) | 2 (the principal of a step is honoured or an error) |
| M16 | `sum` of a filtered list that may be empty, used as a number | the monthly summary shows `null` instead of `0` for a department with nothing paid (P-37) | not targeted |
| M17 | No null check on an optional parameter: `trim(text(params.reason)) == ""` | a rejection without a reason is accepted, because the comparison with an absent value is null (P-2) | not targeted |
| M18 | Class key over a field the class does not have: `keys: [[invoice_no]]` | the same invoice can be claimed twice | 1 (keys) |
| M19 | Misspelt port member `guard:` for `guards:` | the port would have no guard: the self-approval check is lost | already caught (`MODEL.INVALID_VALUE`) |
| M20 | Field typo inside a query string built at run time: `"this.invoice_no == …"` | every submission fails with `LOGIC.TYPE_ERROR` | not targeted (the text is built at run time) |

**Probes.** Four mutations pass the Buk's own tests with the Forge of DEC-147 (M03, M11,
M12, M15). For three of them `mutations.py` carries a probe that states the right
behaviour and fails on the mutated Buk while it passes on the original (M15: the probe is
itself written with `as:` and is run on the mutated Buk only). A probe is never part of
the measurement. M12 has no probe: no test of the Forge of DEC-147 asks the policy for
`workflow.start`, which is the defect DEC-148 item 2 removes; its effect is the one
the Buk reference states in P-21.

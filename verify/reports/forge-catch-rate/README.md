# Forge catch rate on seeded AI mistakes (DEC-148 item 5, VER-SCN-4550 step 4)

How many typical AI mistakes do `forge check` and `forge test` catch in a real Buk? The
Buk is the expense Buk of the AI trial (`verify/reports/buk-trial-expense/expense/`, DEC-147
item 5). Twenty mistakes are seeded into it one at a time; `mutations.md` describes each,
with its effect at run time and the item of DEC-148 meant to catch it.

This report holds the **before** count: the Forge of DEC-147, built from the crates of
commit 40ddab3 (unchanged since 8c2735f, DEC-147). The after count, with the Forge of
DEC-148, is added to this folder as `results-after.json` when that Forge is built.

## Files

| File | Content |
|---|---|
| `mutations.py` | the twenty mutations and their probes; `list`, `apply`, `diff` |
| `mutations.md` | each mutation: the mistake, its run-time effect, the DEC-148 item that targets it |
| `run.py` | runs the unmutated Buk and every mutation through `forge check` and `forge test` |
| `results-before.json` | the run with the Forge of DEC-147 |

## Method

For the unmutated Buk and then for each mutation, `run.py` copies the Buk to a temporary
directory, applies the mutation and runs `forge check --json`; if check ends with exit
status 0 it runs `forge test --report`. A mutation is

- **caught by check** — `forge check` ends with a non-zero status (error findings);
- **caught by test** — check passes and a test of the Buk fails;
- **not caught** — both pass.

The unmutated Buk must pass first: `forge check` 0 findings, `forge test` 9 of 9. With
`--probes`, a mutation with a probe is also run with a test (or a check of `forge
verify`) of the right behaviour, to show that a defect the Buk's tests let through is real;
probes are recorded apart and are not counted.

```
python3 run.py --forge <path to forge> --out results-before.json --label before --probes
```

Forge used: `forge` of 40ddab3, debug build, SHA-256
`545692607eef467fa8f30025666dc21a8dc2bc42fa51f9c8f271a9f91a2d3e7b`. A second build of the
same sources (another directory, SHA-256 `21cfed17…`) gave the same outcome for every
mutation.

## Results with the Forge of DEC-147

| ID | Mistake | Caught by | Finding or failed tests | DEC-148 |
|---|---|---|---|---|
| M01 | typo in the field of a validation rule | test | all 9 tests (`RULE.VALIDATION_FAILED` on submission) | 1 |
| M02 | `&&` guard syntax | test | expense-rejected, expense-duplicate, expense-summary | 1 |
| M03 | misspelt class key `validation:` | **not caught** | — (probe fails: amount 0 accepted) | 1 |
| M04 | port `states` names a non-existent state | test | expense-paid-lock | 1 |
| M05 | port `transition` not in the lifecycle | test | expense-access, expense-rejected | 1 |
| M06 | lifecycle URI typo | test | all 9 tests (`MODEL.REFERENCE_INVALID`) | 1 |
| M07 | `this.amout` in the logic | test | expense-access, expense-two-levels, expense-rejected | 1 |
| M08 | undeclared `params.new_manager` | test | expense-directory | 1 |
| M09 | expression error in the args of a `do` | test | expense-rejected, expense-duplicate, expense-summary | 1 |
| M10 | expression error in the details of a `fail` | test | expense-directory | 1 |
| M11 | capability `run` missing from `forge.toml` | **not caught** | — (probe: `forge verify` fails `capabilities`) | 1 |
| M12 | policy for `workflow.start` removed | **not caught** | — | 2 |
| M13 | port policy without the row condition | test | expense-access | already caught |
| M14 | row condition without the branch alternative | test | expense-access | already caught |
| M15 | `as:` in an `execute` test step | **not caught** | — (probe fails: `as:` ignored) | 2 |
| M16 | `sum` of an empty list used as a number | test | expense-access, expense-summary | not targeted |
| M17 | no null check on an optional parameter | test | expense-rejected | not targeted |
| M18 | class key over a field the class lacks | test | expense-duplicate | 1 |
| M19 | misspelt port member `guard:` | check | `MODEL.INVALID_VALUE` "unknown port member guard", `model/expense.yaml` | already caught |
| M20 | field typo in a query string built at run time | test | all 9 tests (`LOGIC.TYPE_ERROR`) | not targeted |

### Totals

| | Count |
|---|---|
| Mutations | 20 |
| Caught by `forge check` | 1 (M19) |
| Caught by `forge test` | 15 |
| Not caught | 4 (M03, M11, M12, M15) |
| Caught in all | 16 of 20 |

## Reading

- **`forge check` catches 1 of 20.** As in the trial, where it gave 0 findings in 32 runs,
  check finds only a misspelt port member. Twelve of the twenty mistakes (M01–M11, M18)
  are what DEC-148 item 1 asks check to report; two (M12, M15) are for item 2.
- **The tests of this Buk catch 15.** The Buk of the trial has a test for every rule,
  the access rules included, so most mistakes break a test. A Buk with fewer tests would
  let more through: a test catches a mistake only on a path it walks, and the place of
  the defect has to be found from a failed expectation (for M01, M06 and M20 all nine tests
  fail with one cause).
- **Four ship green.** M03 and M11 are structural: no test sees a missing validation
  block or a missing capability; M11 is found only at `forge verify` after packing. M12
  and M15 are in the tests themselves: the installed tests do not ask the policy for
  `workflow.start`, and a step's `as:` is silently ignored. These four are the ones
  DEC-148 items 1 and 2 must turn into findings or failed tests.
- **Not targeted:** M16, M17 and M20 are values at run time (P-37, P-2, a query text built
  at run time); only tests find them, before and after DEC-148.

## After DEC-148 (2026-12-30)

`run.py --forge target/debug/forge --out results-after.json --label after`, with the Forge of DEC-148 (FR-DEV-014, -015, -054, -055):

| | before (DEC-147) | after (DEC-148) |
|---|---|---|
| caught by `forge check` | 1 | **13** |
| caught by `forge test` only | 15 | 5 |
| not caught | 4 | 2 |

- **Newly caught by `forge check`:** M01–M11 and M18. Each finding names its file and item; a logic finding also names its function, step and expression (FR-DEV-015). M19 was already caught.
- **Still found by tests only:** M13, M14, M16, M17, M20. M13 and M14 are the access rules of the trial; M16, M17 and M20 are faults of business logic, not targeted.
- **M15 is no longer a defect.** The Forge of DEC-148 honours `as:` in an `execute` step (FR-DEV-055), so the mutated step runs as the person it names and passes for the right reason. Its probe, a step `as:` the claimant that expects the claim's state, now passes on the mutated Buk.
- **M12 is not a run-time defect under BPA 1.0**, as far as the code shows. The expense Buk starts its workflow from logic with `run.workflow`, and BPA 1.0 authorises that as the port's `execute`, both on a Server and in the installed fixture. Only a direct `start_workflow` request needs `workflow.start`, and FR-DEV-054 makes an installed test catch a missing policy there (`crates/ubos-forge/tests/access.rs`). The symptom that pitfall P-21 of the Buk reference states for this case ("every submission is refused") was corrected (P-21, P-33). DEC-142 moves `run.workflow` from logic to the per-workflow grant in BPA 1.0.1, and from then on M12 becomes a defect that installed tests catch.

So, of the 17 mutations that are defects under BPA 1.0 and are targeted or already caught, all are caught: 13 at `forge check` and 4 by tests.

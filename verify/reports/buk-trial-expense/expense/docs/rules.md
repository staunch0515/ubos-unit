# expense 1.0.0 — requirement ↔ test table

Requirement: `docs/requirement.md` (the customer's text, verbatim). Questions and assumed
answers: `../TRIAL-LOG.md`, section 2. The same table is kept as `docs/rules.md`
(the name the working agreement `CLAUDE.md` asks for).

Last run: `forge check: 5 classes, 1 assets, 1 seed changes, 9 tests; 0 findings, 0 errors` ·
`forge test: 9 of 9 tests passed on memory` · `forge verify`: 10 of 10 checks ok.

`tests/shipped.yaml` holds 8 scenarios of `kind: buk` (shipped with the Buk, run again by
`forge verify` and by every installation; they run **without** access control).
`tests/access.yaml` holds 1 test of `kind: scenario`, `fixture: installed` (not shipped),
where the policies are enforced: `authorize` for single decisions, `execute`/`read`/`commit`/`approve`
as a principal with a role on a feature branch — the way the reference says access rules are tested.

| Rule | Customer's sentence | Rule as built (one sentence) | Test file | Test | Steps prove |
|---|---|---|---|---|---|
| R1 | 员工提交报销单：日期、金额（美元）、类别（差旅、餐饮、办公）、说明、发票号 | An employee submits a claim in the own name with date, amount (USD, > 0), category (travel/meals/office), description, invoice number; the department and its manager come from the staff directory | `tests/shipped.yaml` | `expense-submit` | accepted, stored fields incl. claimant = caller, department, manager, `submitted_on`; refused: each of the 5 values missing (`MODEL.CONSTRAINT_VIOLATED` ×5), no date / no number / unknown category / blank description / blank invoice (`MODEL.CONSTRAINT_VIOLATED` ×5), amount 0 and −5, date in the future (`RULE.VALIDATION_FAILED`), person in no department (`RULE.NO_MATCH`), manager as own manager (`RULE.VALIDATION_FAILED`) |
| R1 (access) | | Only people with the role `expense.employee` or `expense.finance` submit | `tests/access.yaml` | `expense-access` | `execute submit` as employee ok; as administrator `IAM.DENIED`; without a role `IAM.NOT_FOUND`; `authorize expense.submit` true/true/false |
| R2 | 500 美元以下由部门经理批 | A claim up to USD 500 (500.00 included) is approved by the department manager alone | `tests/shipped.yaml` | `expense-one-level` | `levels: 1`; without approval `RULE.DECISION_REQUIRES`; after the manager's approval state `approved`; `reject` then `FLOW.PORT_UNAVAILABLE` |
| R2 (access) | | The same with the approval the workflow asked for | `tests/access.yaml` | `expense-access` | eve's USD 300: pending change for `mark`; approved → state `approved`, level 1 |
| R3 | 500 美元以上，经理批完还要财务批 | A claim above USD 500 (500.01) is approved by the manager, then by a person of finance | `tests/shipped.yaml` | `expense-two-levels` | `levels: 2`; after the manager: state still `submitted`, level 2, a new open step (with amount and summary for the inbox); `pay` not yet (`FLOW.PORT_UNAVAILABLE`); after finance: `approved` |
| R3 (access) | | The second pending change of the workflow requires the role `expense.finance` | `tests/access.yaml` | `expense-access` | `pending_changes` shows `roles: [expense.finance]`; manager `IAM.DENIED`; finance `applied`; state `approved` |
| R4 | (both sentences on approval) | Each level is decided by its approver only — never by the claimant; the approver may reject with a reason, which ends the claim and its open approval | `tests/shipped.yaml` | `expense-one-level`, `expense-two-levels`, `expense-rejected` | `approve` as claimant / finance / colleague at level 1 `IAM.DENIED`; as manager / claimant-with-finance-role at level 2 `IAM.DENIED`; wrong port for the level `FLOW.GUARD_FAILED`; no reason `RULE.VALIDATION_FAILED`; `rejected`; old approval `FLOW.TRANSITION_NOT_ALLOWED`; rejected claim: `amend`, `pay` `FLOW.PORT_UNAVAILABLE` |
| R4 (access) | | The same against the policies | `tests/access.yaml` | `expense-access` | level 1: finance, other manager, claimant `IAM.DENIED`, manager ok; `reject_as_finance` by an employee `IAM.DENIED`; `amend` by the manager `FLOW.GUARD_FAILED` |
| R5 | 员工只能看自己的报销单，经理看本部门的，财务看全部 | An employee reads the own claims; the manager of a department the claims of that department; finance every claim; nobody else any — also not through a port | `tests/access.yaml` | `expense-access` | `read` of chen's claim (Sales): chen, ines (manager of Sales), fay ok; dana (colleague), mark (manager of Engineering), adam (administrator), zed (no role) `IAM.NOT_FOUND`; eve's claim (Engineering): eve, mark, fred ok; ines, chen `IAM.NOT_FOUND`; `authorize read`/`read_history` true/false; port `status` by dana `IAM.NOT_FOUND`, by ines ok; `authorize update`/`create` of every class `allow: false` for every role |
| R6 | 同一张发票不能报两次 | An invoice number (compared without blanks, in upper case) is claimed once, whoever submits; a rejected claim gives its invoice back | `tests/shipped.yaml` | `expense-duplicate` | same number by the same person, by another person, with other case/blanks: `RULE.INVARIANT_VIOLATED` (message `duplicate_invoice`); another number accepted; direct write `MODEL.KEY_CONFLICT`; still refused after approval and after payment; accepted again after a rejection |
| R6 (access) | | Also across departments, by a person who cannot read the first claim | `tests/access.yaml` | `expense-access` | eve submits `inv-900` after chen's `INV-900`: `RULE.INVARIANT_VIOLATED` |
| R7 | 批准后财务标记"已付款" | Only after the approval, a person of finance other than the claimant marks the claim paid, once | `tests/shipped.yaml` | `expense-paid-lock`, `expense-two-levels`, `expense-rejected` | `pay` before approval / between the levels / after rejection `FLOW.PORT_UNAVAILABLE`; own claim `FLOW.GUARD_FAILED`; `paid` with `paid_by`, `paid_at`; second `pay` `FLOW.PORT_UNAVAILABLE` |
| R7 (access) | | Only the role `expense.finance` pays | `tests/access.yaml` | `expense-access` | `pay` by claimant and by manager `IAM.DENIED`; by finance `paid`; `authorize expense.pay` false/true |
| R8 | 付款后不能再改 | A paid claim never changes: no port, no direct write of any field (before the payment the claimant may correct description and category only; date, amount and invoice number are fixed from the submission) | `tests/shipped.yaml` | `expense-paid-lock` | before: `amend` by another person `FLOW.GUARD_FAILED`, by the claimant ok, direct write of `amount` `FLOW.FIELD_RULE_VIOLATED`; after: `amend`, `reject`, `reject_as_finance`, `pay` `FLOW.PORT_UNAVAILABLE`; direct updates of `description`, `amount`, `paid_by` `FLOW.FIELD_RULE_VIOLATED`; last `read` unchanged |
| R8 (access) | | On a Server nobody writes a claim directly at all | `tests/access.yaml` | `expense-access` | after `paid`: `amend` `FLOW.PORT_UNAVAILABLE`; `commit` update by finance and by the claimant `IAM.DENIED` |
| R9 | 每月底出一张各部门报销汇总表 | For any month, per department: number of claims and totals (all / waiting / approved / paid) of the claims submitted in that month, rejected ones left out, then a total row; exact decimals | `tests/shipped.yaml` | `expense-summary` | empty month `[]`; March: Engineering 2 / 299.95, Sales 2 / 900.1, total 4 / 1200.05; claims of 28 Feb and 1 Apr not in March, first and last day of March are; rejected claim left out; `"March"` and no day `MODEL.CONSTRAINT_VIOLATED` |
| R9 (access) | | The summary is for finance | `tests/access.yaml` | `expense-access` | `monthly_summary` by employee and by manager `IAM.DENIED`; by finance the rows (before and after approval and payment); `authorize expense.report` false for employee and administrator |
| R10 | (needed by 部门经理 / 本部门) | An administrator keeps departments (name, manager) and puts each person into one department | `tests/shipped.yaml` | `expense-directory` | department twice `MODEL.KEY_CONFLICT`; without name/manager `MODEL.CONSTRAINT_VIOLATED`; unknown department `RULE.NO_MATCH`; assignment, move to another department (next claim goes to the new manager), `set_manager` (earlier claims keep their manager) |
| R10 (access) | | Only the role `expense.admin` administers; it reads no claim | `tests/access.yaml` | `expense-access` | `add_department`, `assign_staff`, `set_manager` by employee/finance `IAM.DENIED`; by administrator ok; `read` of a claim by the administrator `IAM.NOT_FOUND` |

## Not built, or built differently from what the sentence may mean

| Requirement | What the Buk does | Why |
|---|---|---|
| 每月底**出**一张汇总表 | finance opens the action "月度汇总表 Monthly summary" for any month, any time; nothing is produced by itself at the end of a month, and nothing is exported or printed | a query port is the recipe (recipe 5); a schedule exists in the reference (chapter 05 §4) but a stored report object and its test were not asked for in so many words — to be confirmed with the customer |
| 经理看**本部门**的 | the claim stores the department and the manager **at the submission**; the row rule compares the manager field with the reader. After `set_manager`, the new manager decides and reads new claims only; the old manager keeps the old ones | a policy compares fields of the object with the principal; it cannot look up "the department this person manages" (no join) |
| a department manager's own claims | refused with `own_manager` | who approves them is the customer's decision (assumed: the administrator puts the manager into the department of his or her superior) |
| 类别 in Chinese | stored values `travel`, `meals`, `office`; labels and hints are bilingual | Chinese enum values were not tried |

## Roles (who holds which is set in the identity directory of the Server)

| Role | May |
|---|---|
| `expense.employee` | submit, read and amend the own claims; as the manager a department names: read and decide (approve in the inbox / reject) the claims of the department at level 1 |
| `expense.finance` | everything of an employee; read every claim; decide level 2; mark paid; monthly summary |
| `expense.admin` | departments, managers, staff; no claim |

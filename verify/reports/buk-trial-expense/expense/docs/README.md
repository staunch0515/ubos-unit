# expense

Expense claims (报销) on UBOS: submission, approval by the department manager and above
USD 500 by finance, duplicate-invoice guard, payment lock, monthly summary per department.

- Requirement: `docs/requirement.md`; rules and tests: `../REQUIREMENTS.md` (= `docs/rules.md`).
- Roles: `expense.employee`, `expense.finance`, `expense.admin` (see `sheets/access.yaml`).
- After installation an administrator (`expense.admin`) adds the departments with their
  managers and assigns the staff (ports `add_department`, `assign_staff` of the desk).

      forge check
      forge test
      forge pack
      forge sign dist/expense-1.0.0.buk --key <key file> --publisher dist/publisher.json
      forge verify dist/expense-1.0.0.buk --publishers dist/publisher.json --key <verifier key> --did <did> --verifier dist/verifier.json

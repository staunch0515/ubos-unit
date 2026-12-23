# PH-3 step 5 — browser check of the generated Web UI (parts 5a and 5b, DEC-122)

A check by hand with Playwright (Chromium, 1280 × 800, device scale factor 1) against a
Server in the access mode `policy` with the leave Buk 2.0 and the sample organisation,
started by `verify/scenarios/web/setup.py`; the steps are those of
`verify/scenarios/web/walk.mjs`. It is not the acceptance scenario of the step: that is
VER-SCN-3510, run by `verify/scenarios/web/run.py` and reported in `scenarios.md` (part 5c,
DEC-123). Since part 5c the organisation's read policies are those the Buk ships, and the
refusal of screenshot `05` is shown at the two fields it names (that screenshot is of 5c).

```
(cd clients/web && npm ci && npm run build)
python3 verify/scenarios/web/setup.py --keep --info /tmp/web.json &
NODE_PATH=/opt/node-tools/node_modules node verify/scenarios/web/walk.mjs /tmp/web.json verify/reports/ph3-5
```

| Screenshot | What it shows |
|---|---|
| `01-sign-in` | sign-in as the employee Chen Wei (E03) |
| `02-employee-inbox-empty` | the inbox and the navigation the Server reports for the role |
| `03-employee-list` | the list of the class Employee: the one record the policies let the employee read |
| `04-employee-detail-actions` | the detail with the action bar of the ports the employee is permitted |
| `05-request-form-errors` | the form of the port `request`, sent with a last day before the first: the refusal of the Buk |
| `06-request-form-valid` | the corrected form |
| `07-request-sent`, `08-request-detail-submitted` | the answer and the new leave request in the state `pending` |
| `09-employee-inbox-requested` | the employee's inbox: the open step that waits for the approver |
| `10-approver-inbox` | sign-in as the approver Bruno Costa (E02): the approval that waits |
| `11-approver-reject-reason` | the reason field of a rejection (cancelled) |
| `12-approver-approved` | approved from the inbox |
| `13-approver-step-history` | the history of the approval step: "Approved by Bruno Costa" |
| `14-request-detail-approved` | the request, `approved`, as its requester sees it |
| `15-request-history` | the history of the request: created, then `pending` → `approved` with the changed fields |
| `16-request-list` | the list of leave requests of the requester |
| `17-narrow-dark-history` | the history at 390 px in the dark theme |

Result: every step passed; no console error and no page error beside the expected `422`
of the form sent with a wrong period.

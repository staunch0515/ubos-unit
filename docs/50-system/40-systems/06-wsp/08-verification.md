---
id: UBS-SYS-WSP-08
title: Workspace — Verification Plan
status: draft
phase: PH-2
depends_on: [UBS-SYS-WSP-02]
---

# Workspace — Verification Plan

| Suite | Content | Method |
|---|---|---|
| SUITE-WSP-E2E | Playwright end-to-end suites for the reference scenarios (Basic Finance SCN-501…512) on the Web; desktop and mobile from PH-4 | SCN |
| SUITE-WSP-A11Y | automated axe checks per widget and screen; manual audit per release | INSP, USE |
| SUITE-WSP-RENDER | deterministic rendering (byte-equal PDFs), PDF/A and PDF/UA validation | CONF |
| SUITE-WSP-PERF | lab and field performance budgets | BENCH |
| SUITE-WSP-USE | usability studies with business users, approvers and auditors (NR-USE-001…003, NR-USE-007) | USE |
| SUITE-WSP-SEC | portal scoping, widget sandbox, XSS and CSP tests | SEC |

| Phase | WSP evidence |
|---|---|
| PH-1b | engineering UI supports acceptance scenarios of PH-1b |
| PH-2 | finance E2E suite green on the Web; professional workbench items DSN-WSP-116…120 accepted; WCAG 2.2 AA audit passed; NR-USE-001 and NR-USE-002 met in studies with accountants; Smart Grid with 100,000 rows |
| PH-3 | portal, War Room, Action Messages and Copilot panel suites; NR-USE-003 |
| PH-4 | desktop, mobile and offline suites (DEC-024, DEC-025); Books reader sandbox tests |

**Phase note:** DEC-108 re-planned PH-2 around the leave-request system: the PH-2 row moved to PH-3 as a whole.

**Phase note:** DEC-116 re-baselined PH-3 around usable small packages: the rows moved from PH-2 and the PH-3 row moved to PH-4; PH-3 evidence is the leave scenarios through the browser on the generated Web UI (VER-SCN-3510, SUITE-WSP-E2E).

**Phase note:** DEC-137 re-baselined PH-4 as a small phase: the rows and notes that name PH-4 are evidence of PH-5; PH-4 evidence is the scenarios of both Buks through the browser on the generated Web UI (VER-SCN-4520, SUITE-WSP-E2E).

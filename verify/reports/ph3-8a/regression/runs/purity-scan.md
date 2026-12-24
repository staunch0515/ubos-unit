Scanned: 310 tracked text files under `crates/`, 164840 lines, at `ee297f7`; case insensitive.
Base of the age check: `85903d9` (the commit before the re-planning of DEC-108).

| Term | Pattern | Hits | Files | Lines newer than the base | Classification (hits) | Findings |
|---|---|---|---|---|---|---|
| leave | `leave` | 135 | 54 | 54 | English verb "leave" in a comment (74); English verb "leave" in a message (3); English verb "leave" in the name of a test (3); English verb "leave" in the prose of a guide or runbook (5); identifier of a scope guard (3); installation guide: the Buk it installs as its example (documentation, no code) (9); leaves of a hierarchy or tree (nodes without children) (29); lifecycles: the states a transition leaves (`ubos_flow::leaves`) (8); the word "interleave" (1) | **0** |
| employee | `employee` | 3 | 2 | 2 | example in the description of a genesis class (1); installation guide: the Buk it installs as its example (documentation, no code) (2) | **0** |
| department | `department` | 1 | 1 | 1 | installation guide: the Buk it installs as its example (documentation, no code) (1) | **0** |
| manager | `manager` | 12 | 5 | 8 | test data of a generic kernel test (4); the monitoring product Alertmanager (3); the type `TransactionManager` of the database library (5) | **0** |
| entitlement | `entitlement` | 1 | 1 | 0 | message of the metering limits (1) | **0** |
| carry-over | `carr(?:y\|ied)[-_ ]?over` | 0 | 0 | 0 | — | **0** |
| holiday | `holiday` | 86 | 11 | 14 | business calendar of the standard (STD-EXPR-005) (86) | **0** |
| approver ladder | `approver[-_ ]?ladder` | 0 | 0 | 0 | — | **0** |
| names of the Buk | `the classes, ports, assets and sample names of the Buk` | 1 | 1 | 1 | installation guide: the Buk it installs as its example (documentation, no code) (1) | **0** |

**Findings: 0.**


Hits on lines written after the base (80), each reviewed:

| File and line | Term | Text | Classification |
|---|---|---|---|
| `crates/ubos-dvm/src/execution.rs:2156` | leave | `/// leaves none; it is advanced when the commit has been made.` | English verb "leave" in a comment |
| `crates/ubos-dvm/src/integration.rs:850` | leave | `/// node that stops here leaves the compensation to the sweep. Returns the` | English verb "leave" in a comment |
| `crates/ubos-dvm/src/packages.rs:19` | leave | `//!   leaves the target as it was too, in memory and on PostgreSQL.` | English verb "leave" in a comment |
| `crates/ubos-dvm/src/packages.rs:32` | leave | `//! A trial leaves no change (1.0-rc12, finding PK-2): what it declares is taken back, the` | English verb "leave" in a comment |
| `crates/ubos-dvm/src/packages.rs:252` | leave | `/// refused staging leaves no archive (STD-PKG-020 since 1.0-rc12, finding PK-2).` | English verb "leave" in a comment |
| `crates/ubos-dvm/src/packages.rs:1780` | leave | `/// Run 'f' on a sandbox branch made from 'from'. The trial leaves no change (STD-PKG-020` | English verb "leave" in a comment |
| `crates/ubos-dvm/src/packages.rs:2193` | leave | `/// of the target, so that a failure leaves the target as it was (STD-PKG-020).` | English verb "leave" in a comment |
| `crates/ubos-dvm/src/schedules.rs:444` | leave | `/// policy, and the missed slots the policy leaves out.` | English verb "leave" in a comment |
| `crates/ubos-dvm/src/versioning.rs:1136` | leave | `// what it staged is tried first, so that a failure leaves the target as` | English verb "leave" in a comment |
| `crates/ubos-dvm/src/versioning.rs:1177` | leave | `// passed as well, leaves the target and the change set as they were.` | English verb "leave" in a comment |
| `crates/ubos-dvm/src/workflows.rs:926` | leave | `/// leaves the recomputation to the outermost one.` | English verb "leave" in a comment |
| `crates/ubos-dvm/tests/became_effective.rs:5` | leave | `//! commit to the same object leaves an earlier future segment in place, so the same` | English verb "leave" in a comment |
| `crates/ubos-dvm/tests/became_effective.rs:50` | leave | `/// future-dated commit leaves the October segment as the first wrote it.` | English verb "leave" in a comment |
| `crates/ubos-dvm/tests/lenses.rs:206` | leave | `// revert leaves the class at its schema version (STD-PKG-031)` | English verb "leave" in a comment |
| `crates/ubos-dvm/tests/lenses.rs:420` | leave | `// 'ui' with an added parameter a call may leave out is additive` | English verb "leave" in a comment |
| `crates/ubos-dvm/tests/sagas.rs:883` | leave | `// leaves none` | English verb "leave" in a comment |
| `crates/ubos-dvm/tests/tasks.rs:667` | holiday | `"slug": "exchange", "body": {"name": "exchange", "weekend": [6, 7], "holidays": []}}]}),` | business calendar of the standard (STD-EXPR-005) |
| `crates/ubos-dvm/tests/tasks.rs:669` | holiday | `// on the sandbox Monday 16 March is a holiday; on 'main' it is not` | business calendar of the standard (STD-EXPR-005) |
| `crates/ubos-dvm/tests/tasks.rs:680` | holiday | `"body": {"holidays": ["2026-03-16"]}}]}),` | business calendar of the standard (STD-EXPR-005) |
| `crates/ubos-dvm/tests/tasks.rs:707` | holiday | `// a holiday on 'main' moves the task of 'main', not the task of the sandbox` | business calendar of the standard (STD-EXPR-005) |
| `crates/ubos-dvm/tests/tasks.rs:713` | holiday | `"body": {"holidays": ["2026-03-17"]}}]}),` | business calendar of the standard (STD-EXPR-005) |
| `crates/ubos-dvm/tests/tasks.rs:725` | holiday | `// a second holiday on the sandbox moves the task of the sandbox only` | business calendar of the standard (STD-EXPR-005) |
| `crates/ubos-dvm/tests/tasks.rs:731` | holiday | `"body": {"holidays": ["2026-03-16", "2026-03-17"]}}]}),` | business calendar of the standard (STD-EXPR-005) |
| `crates/ubos-dvm/tests/workflows.rs:122` | holiday | `// Tuesday 17 March becomes a holiday of the calendar` | business calendar of the standard (STD-EXPR-005) |
| `crates/ubos-dvm/tests/workflows.rs:126` | holiday | `"set": {"holidays": "[date(\"2026-03-16\"), date(\"2026-03-17\")]"}}},` | business calendar of the standard (STD-EXPR-005) |
| `crates/ubos-dvm/tests/workflows.rs:510` | holiday | `"body": {"name": "desk", "weekend": [6, 7], "holidays": ["2026-03-16"]}}]}),` | business calendar of the standard (STD-EXPR-005) |
| `crates/ubos-dvm/tests/workflows.rs:547` | holiday | `// Friday 13 March plus two business days, Monday being a holiday: Wednesday` | business calendar of the standard (STD-EXPR-005) |
| `crates/ubos-dvm/tests/workflows.rs:553` | holiday | `// the event wakes the action step, whose port makes Tuesday a holiday` | business calendar of the standard (STD-EXPR-005) |
| `crates/ubos-dvm/tests/workflows.rs:758` | holiday | `"body": {"name": "desk", "weekend": [6, 7], "holidays": []}}]}),` | business calendar of the standard (STD-EXPR-005) |
| `crates/ubos-dvm/tests/workflows.rs:1167` | leave | `// a rejected change leaves no instance` | English verb "leave" in a comment |
| `crates/ubos-dvm/tests/workflows.rs:1358` | leave | `// instance 3 as a crash leaves it after the commit of its action and before the` | English verb "leave" in a comment |
| `crates/ubos-forge/tests/conformance.rs:210` | leave | `/// of the protocol) leave none of their own here.` | English verb "leave" in a comment |
| `crates/ubos-model/src/lens.rs:832` | leave | `// 1.0-rc12 (finding LV-9): parameters added to a port that a call may leave` | English verb "leave" in a comment |
| `crates/ubos-model/src/lib.rs:1785` | leave | `/// change has no lens: forward it keeps the body, backward it leaves out the fields` | English verb "leave" in a comment |
| `crates/ubos-node/packaging/INSTALL.md:6` | leave | `bootstraps the first tenant and its administrator, installs the 'leave' Buk 2.0, serves` | installation guide: the Buk it installs as its example (documentation, no code) |
| `crates/ubos-node/packaging/INSTALL.md:227` | leave | `## 8. Install the 'leave' Buk 2.0` | installation guide: the Buk it installs as its example (documentation, no code) |
| `crates/ubos-node/packaging/INSTALL.md:231` | leave | `'leave-2.0.0.buk', the publisher document, the verifier document and the verification` | installation guide: the Buk it installs as its example (documentation, no code) |
| `crates/ubos-node/packaging/INSTALL.md:232` | leave | `record 'leave-2.0.0.verification.json' come from the publisher of the Buk` | installation guide: the Buk it installs as its example (documentation, no code) |
| `crates/ubos-node/packaging/INSTALL.md:233` | leave | `('buks/leave/build.sh' writes them to 'buks/leave/dist/').` | installation guide: the Buk it installs as its example (documentation, no code) |
| `crates/ubos-node/packaging/INSTALL.md:257` | leave | `$ jq -n --slurpfile a leave-2.0.0.buk --slurpfile v leave-2.0.0.verification.json \` | installation guide: the Buk it installs as its example (documentation, no code) |
| `crates/ubos-node/packaging/INSTALL.md:275` | leave | `5. Check: 'curl -s -H "authorization: Bearer $T" "$URL/api/v1/admin/buks/item?buk=leave"'` | English verb "leave" in a message |
| `crates/ubos-node/packaging/INSTALL.md:279` | leave | `name ('leave.employee', 'leave.hr'), created like the second administrator with that` | installation guide: the Buk it installs as its example (documentation, no code) |
| `crates/ubos-node/packaging/INSTALL.md:279` | employee | `name ('leave.employee', 'leave.hr'), created like the second administrator with that` | installation guide: the Buk it installs as its example (documentation, no code) |
| `crates/ubos-node/packaging/INSTALL.md:280` | leave | `role; departments, employees, leave years and holidays are data of the VAE, entered in` | installation guide: the Buk it installs as its example (documentation, no code) |
| `crates/ubos-node/packaging/INSTALL.md:280` | holiday | `role; departments, employees, leave years and holidays are data of the VAE, entered in` | business calendar of the standard (STD-EXPR-005) |
| `crates/ubos-node/packaging/INSTALL.md:280` | employee | `role; departments, employees, leave years and holidays are data of the VAE, entered in` | installation guide: the Buk it installs as its example (documentation, no code) |
| `crates/ubos-node/packaging/INSTALL.md:280` | department | `role; departments, employees, leave years and holidays are data of the VAE, entered in` | installation guide: the Buk it installs as its example (documentation, no code) |
| `crates/ubos-node/packaging/INSTALL.md:280` | names of the Buk | `role; departments, employees, leave years and holidays are data of the VAE, entered in` | installation guide: the Buk it installs as its example (documentation, no code) |
| `crates/ubos-node/packaging/INSTALL.md:281` | leave | `the web client or over the API ('buks/leave/README.md';` | installation guide: the Buk it installs as its example (documentation, no code) |
| `crates/ubos-node/packaging/INSTALL.md:299` | manager | `The monitoring stack of this guide is Prometheus with Alertmanager and Grafana on the` | the monitoring product Alertmanager |
| `crates/ubos-node/packaging/INSTALL.md:311` | manager | `# apt-get install prometheus prometheus-alertmanager grafana` | the monitoring product Alertmanager |
| `crates/ubos-node/packaging/INSTALL.md:367` | leave | `(it needs the space of the database), '--keep' leaves it running to look at it. The` | English verb "leave" in the prose of a guide or runbook |
| `crates/ubos-node/packaging/INSTALL.md:369` | leave | `fails leaves 'ubos-drill.service' failed in 'systemctl --failed'. Keep the reports for a` | English verb "leave" in the prose of a guide or runbook |
| `crates/ubos-node/packaging/INSTALL.md:435` | leave | `earlier binary back when the new one was installed, and leaves the marker` | English verb "leave" in the prose of a guide or runbook |
| `crates/ubos-node/packaging/INSTALL.md:530` | manager | `\| 9090, 9093, 3000/tcp \| Prometheus, Alertmanager, Grafana \| operators, through the management network or an S` | the monitoring product Alertmanager |
| `crates/ubos-node/packaging/monitoring/runbooks.md:36` | leave | `effects, and leaves it by itself.` | English verb "leave" in the prose of a guide or runbook |
| `crates/ubos-node/packaging/monitoring/runbooks.md:191` | leave | `3. Reads keep working in the meantime; the node leaves the read-only mode by itself when` | English verb "leave" in the prose of a guide or runbook |
| `crates/ubos-node/src/bin/ubos-events-suite.rs:472` | leave | `/// subject of the leave demonstration and of the server tests.` | English verb "leave" in a comment |
| `crates/ubos-node/src/genesis.rs:14` | leave | `//!   — and leaves with the next version of 'system'.` | English verb "leave" in a comment |
| `crates/ubos-node/src/server.rs:418` | leave | `// the production preset leaves the first policy to the operator's` | English verb "leave" in a comment |
| `crates/ubos-node/src/server.rs:1766` | leave | `/// merely has the VAE open — the work scan opens every VAE with a schedule — leaves` | English verb "leave" in a comment |
| `crates/ubos-node/src/server.rs:4180` | leave | `/// that leaves the directory, a hidden file and a missing file are not found. Files under` | English verb "leave" in a comment |
| `crates/ubos-node/src/ui.rs:1168` | leave | `/// leaves no slug; the object is then named by its identifier.` | English verb "leave" in a comment |
| `crates/ubos-node/src/upgrade.rs:19` | leave | `//! every step; it removes it when step 7 has passed. A step that fails leaves the marker` | English verb "leave" in a comment |
| `crates/ubos-node/src/upgrade.rs:20` | leave | `//! with 'state: "failed"'; a command that is killed leaves it at the step it was in. A` | English verb "leave" in a comment |
| `crates/ubos-node/src/upgrade.rs:25` | leave | `//! **Return to the earlier version.** A failed step never leaves the deployment` | English verb "leave" in a comment |
| `crates/ubos-node/src/upgrade.rs:450` | leave | `fn an_upgrade_runs_its_steps_in_order_and_leaves_no_marker() {` | English verb "leave" in the name of a test |
| `crates/ubos-node/src/upgrade.rs:556` | leave | `fn a_failure_before_the_node_is_touched_leaves_no_marker() {` | English verb "leave" in the name of a test |
| `crates/ubos-node/src/upgrade.rs:568` | leave | `fn a_killed_upgrade_leaves_the_marker_of_its_step() {` | English verb "leave" in the name of a test |
| `crates/ubos-node/tests/production.rs:458` | leave | `// backup, with a clear error, and leaves no marker` | English verb "leave" in a comment |
| `crates/ubos-node/tests/web_ui.rs:778` | leave | `// what is not there, hidden files and paths that leave the directory` | English verb "leave" in a comment |
| `crates/ubos-store/src/lib.rs:204` | leave | `/// becomes durable with it, and ['Store::tx_rollback'] leaves the store as it was at` | English verb "leave" in a comment |
| `crates/ubos-store/src/lib.rs:271` | leave | `/// leaves it (the default).` | English verb "leave" in a comment |
| `crates/ubos-store/src/lib.rs:990` | leave | `/// Set one timer of a work item on a branch and leave its other timers as they are:` | English verb "leave" in a comment |
| `crates/ubos-store/src/pg.rs:248` | manager | `use sqlx::TransactionManager;` | the type `TransactionManager` of the database library |
| `crates/ubos-store/src/pg.rs:256` | manager | `sqlx::postgres::PgTransactionManager::begin(&mut conn, None)` | the type `TransactionManager` of the database library |
| `crates/ubos-store/src/pg.rs:265` | manager | `use sqlx::TransactionManager;` | the type `TransactionManager` of the database library |
| `crates/ubos-store/src/pg.rs:268` | manager | `sqlx::postgres::PgTransactionManager::commit(&mut conn).await` | the type `TransactionManager` of the database library |
| `crates/ubos-store/src/pg.rs:270` | manager | `sqlx::postgres::PgTransactionManager::rollback(&mut conn).await` | the type `TransactionManager` of the database library |
| `crates/ubos-store/src/pg.rs:3112` | leave | `// later commit that leaves a future segment in place names it again` | English verb "leave" in a comment |

All hits by file (term: lines):

- `crates/ubos-dvm/src/attachments.rs` — leave, English verb "leave" in a comment: 780
- `crates/ubos-dvm/src/bin/ubos-props.rs` — leave, English verb "leave" in a comment: 1088; leave, English verb "leave" in a message: 1105
- `crates/ubos-dvm/src/bin/ubos-replay.rs` — holiday, business calendar of the standard (STD-EXPR-005): 445
- `crates/ubos-dvm/src/bin/ubos-store-suite.rs` — leave, English verb "leave" in a comment: 8
- `crates/ubos-dvm/src/execution.rs` — leave, English verb "leave" in a comment: 2156; leave, lifecycles: the states a transition leaves (`ubos_flow::leaves`): 496
- `crates/ubos-dvm/src/host.rs` — leave, English verb "leave" in a comment: 320
- `crates/ubos-dvm/src/integration.rs` — leave, English verb "leave" in a comment: 33, 739, 850
- `crates/ubos-dvm/src/money.rs` — holiday, business calendar of the standard (STD-EXPR-005): 52
- `crates/ubos-dvm/src/packages.rs` — leave, English verb "leave" in a comment: 19, 32, 252, 1780, 2193
- `crates/ubos-dvm/src/pending.rs` — leave, English verb "leave" in a comment: 112, 1336
- `crates/ubos-dvm/src/periods.rs` — leave, English verb "leave" in a comment: 587
- `crates/ubos-dvm/src/posting.rs` — leave, leaves of a hierarchy or tree (nodes without children): 11, 394
- `crates/ubos-dvm/src/projections.rs` — leave, English verb "leave" in a comment: 289, 577
- `crates/ubos-dvm/src/replay.rs` — leave, English verb "leave" in a comment: 40
- `crates/ubos-dvm/src/sagas.rs` — leave, English verb "leave" in a comment: 244, 982, 1031
- `crates/ubos-dvm/src/schedules.rs` — leave, English verb "leave" in a comment: 444
- `crates/ubos-dvm/src/simulation.rs` — leave, English verb "leave" in a comment: 20
- `crates/ubos-dvm/src/versioning.rs` — leave, English verb "leave" in a comment: 1136, 1177
- `crates/ubos-dvm/src/workflows.rs` — leave, English verb "leave" in a comment: 926
- `crates/ubos-dvm/tests/attachments.rs` — leave, English verb "leave" in a comment: 466
- `crates/ubos-dvm/tests/became_effective.rs` — leave, English verb "leave" in a comment: 5, 50
- `crates/ubos-dvm/tests/decision_tables.rs` — leave, English verb "leave" in a comment: 366, 431; manager, test data of a generic kernel test: 381
- `crates/ubos-dvm/tests/effects.rs` — leave, English verb "leave" in a comment: 334
- `crates/ubos-dvm/tests/lenses.rs` — leave, English verb "leave" in a comment: 206, 420
- `crates/ubos-dvm/tests/money.rs` — holiday, business calendar of the standard (STD-EXPR-005): 712, 717, 747, 762, 783, 788, 800, 818, 831, 895, 944, 1081, 1085, 1116, 1117
- `crates/ubos-dvm/tests/posting.rs` — leave, leaves of a hierarchy or tree (nodes without children): 462, 487, 495, 497, 505, 515, 616, 617, 950, 951, 971, 979
- `crates/ubos-dvm/tests/replay.rs` — leave, English verb "leave" in a comment: 379; leave, the word "interleave": 1027
- `crates/ubos-dvm/tests/sagas.rs` — leave, English verb "leave" in a comment: 883
- `crates/ubos-dvm/tests/tasks.rs` — holiday, business calendar of the standard (STD-EXPR-005): 569, 627, 633, 667, 669, 680, 707, 713, 725, 731; leave, English verb "leave" in a comment: 524; manager, test data of a generic kernel test: 757, 815
- `crates/ubos-dvm/tests/workflows.rs` — holiday, business calendar of the standard (STD-EXPR-005): 122, 126, 414, 428, 464, 470, 510, 547, 553, 758; leave, English verb "leave" in a comment: 637, 1167, 1358
- `crates/ubos-expr/src/eval.rs` — holiday, business calendar of the standard (STD-EXPR-005): 99, 1233, 1234, 1241, 1245, 1247
- `crates/ubos-expr/src/reference.rs` — holiday, business calendar of the standard (STD-EXPR-005): 18, 88, 103; leave, identifier of a scope guard: 40, 42, 54
- `crates/ubos-flow/src/lib.rs` — leave, lifecycles: the states a transition leaves (`ubos_flow::leaves`): 53, 54, 116, 215, 331, 340, 476
- `crates/ubos-forge/tests/conformance.rs` — leave, English verb "leave" in a comment: 210
- `crates/ubos-ledger/src/calendar.rs` — holiday, business calendar of the standard (STD-EXPR-005): 3, 5, 26, 46, 48, 57, 60, 68, 76, 83, 90, 94, 103, 104, 105, 112, 123, 125, 229, 242, 262, 292, 294, 298, 325, 329, 347, 357, 358, 389, 391, 412, 439, 440
- `crates/ubos-ledger/src/posting.rs` — leave, leaves of a hierarchy or tree (nodes without children): 14, 419, 420, 456, 725, 760, 802, 820, 821, 822, 824
- `crates/ubos-model/src/lens.rs` — leave, English verb "leave" in a comment: 832
- `crates/ubos-model/src/lib.rs` — holiday, business calendar of the standard (STD-EXPR-005): 350, 364; leave, English verb "leave" in a comment: 1785; leave, leaves of a hierarchy or tree (nodes without children): 379
- `crates/ubos-node/genesis/ontology.json` — employee, example in the description of a genesis class: 94
- `crates/ubos-node/packaging/INSTALL.md` — department, installation guide: the Buk it installs as its example (documentation, no code): 280; employee, installation guide: the Buk it installs as its example (documentation, no code): 279, 280; holiday, business calendar of the standard (STD-EXPR-005): 280; leave, English verb "leave" in a message: 275; leave, English verb "leave" in the prose of a guide or runbook: 367, 369, 435; leave, installation guide: the Buk it installs as its example (documentation, no code): 6, 227, 231, 232, 233, 257, 279, 280, 281; manager, the monitoring product Alertmanager: 299, 311, 530; names of the Buk, installation guide: the Buk it installs as its example (documentation, no code): 280
- `crates/ubos-node/packaging/monitoring/runbooks.md` — leave, English verb "leave" in the prose of a guide or runbook: 36, 191
- `crates/ubos-node/src/bin/ubos-events-suite.rs` — leave, English verb "leave" in a comment: 472, 1110, 2123
- `crates/ubos-node/src/bin/ubos-ledger-suite.rs` — holiday, business calendar of the standard (STD-EXPR-005): 308, 422, 434
- `crates/ubos-node/src/genesis.rs` — leave, English verb "leave" in a comment: 14, 19, 192
- `crates/ubos-node/src/identity.rs` — leave, English verb "leave" in a comment: 265
- `crates/ubos-node/src/pending.rs` — leave, English verb "leave" in a comment: 41
- `crates/ubos-node/src/server.rs` — leave, English verb "leave" in a comment: 418, 1766, 4180, 5687
- `crates/ubos-node/src/ui.rs` — leave, English verb "leave" in a comment: 1168
- `crates/ubos-node/src/upgrade.rs` — leave, English verb "leave" in a comment: 19, 20, 25; leave, English verb "leave" in the name of a test: 450, 556, 568
- `crates/ubos-node/src/work.rs` — leave, English verb "leave" in a comment: 63
- `crates/ubos-node/tests/production.rs` — leave, English verb "leave" in a comment: 458
- `crates/ubos-node/tests/web_ui.rs` — leave, English verb "leave" in a comment: 778
- `crates/ubos-proto/src/lib.rs` — leave, English verb "leave" in a comment: 193
- `crates/ubos-rules/src/table.rs` — manager, test data of a generic kernel test: 1119
- `crates/ubos-runtime/src/l2.rs` — leave, English verb "leave" in a comment: 881; leave, English verb "leave" in a message: 939
- `crates/ubos-runtime/src/program.rs` — entitlement, message of the metering limits: 266
- `crates/ubos-store/src/kernel.rs` — leave, English verb "leave" in a comment: 519
- `crates/ubos-store/src/lib.rs` — leave, English verb "leave" in a comment: 204, 271, 895, 990
- `crates/ubos-store/src/node.rs` — leave, English verb "leave" in a comment: 16
- `crates/ubos-store/src/pg.rs` — leave, English verb "leave" in a comment: 3112; manager, the type `TransactionManager` of the database library: 248, 256, 265, 268, 270
- `crates/ubos-tree/src/incremental.rs` — leave, leaves of a hierarchy or tree (nodes without children): 23, 430
- `crates/ubos-types/src/values.rs` — leave, leaves of a hierarchy or tree (nodes without children): 274
- `crates/ubos-version/src/merge.rs` — leave, English verb "leave" in a comment: 251, 954

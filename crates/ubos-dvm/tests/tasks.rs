//! Tasks, work queues, due dates, escalation and delegation (PH-2 step 4d, DEC-101): the
//! acceptance criteria of FR-FLOW-051…054 (task objects, assignment rules, claim, release
//! and reassign, the inbox), FR-FLOW-081…083 (due-date rules on business calendars,
//! escalation chains, attainment report), FR-FLOW-091…093 (delegation with a scope, within
//! the delegator's rights, with both principals recorded) and of DSN-DVM-743…745 and
//! DSN-NOD-231 (optimistic concurrency, due dates from a calendar, each escalation step
//! applied once, an ended delegation).
//!
//! The classes of the tests are neutral: `Item` is a plain definition class whose objects
//! are the subjects of tasks.
//!
//! Every test runs on the in-memory store and, when `UBOS_TEST_DATABASE` names a
//! PostgreSQL connection string, on PostgreSQL as well (each test in its own VAE scope).
//! Time is the adapter clock (`set_now`).

use serde_json::{Value, json};
use ubos_dvm::Adapter;
use ubos_dvm::delegation::Usage;
use ubos_types::BpaError;

const NOW: &str = "2026-03-13T09:00:00.000000Z"; // a Friday

const ANN: &str = "did:ubos:acme:01900000-0000-7000-8000-000000000021";
const BOB: &str = "did:ubos:acme:01900000-0000-7000-8000-000000000022";
const CID: &str = "did:ubos:acme:01900000-0000-7000-8000-000000000023";
const MGR: &str = "did:ubos:acme:01900000-0000-7000-8000-000000000029";

fn scope(test: &str) -> (String, String) {
    let n = test
        .bytes()
        .fold(11u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b)));
    (
        format!("01890a5d-4d00-7000-8000-{:012x}", n),
        format!("01890a5d-4d00-7001-8000-{:012x}", n),
    )
}

/// The adapters a test runs on: `(backend, adapter)`.
fn adapters(test: &str) -> Vec<(&'static str, Adapter)> {
    let mut out = vec![("memory", Adapter::new().expect("memory adapter"))];
    match std::env::var("UBOS_TEST_DATABASE") {
        Ok(url) => {
            let (tenant, vae) = scope(test);
            out.push((
                "postgres",
                Adapter::postgres_scope(&url, &tenant, &vae).expect("postgres adapter"),
            ));
        }
        Err(_) => eprintln!("UBOS_TEST_DATABASE not set: {test} runs in memory only"),
    }
    out
}

fn ok(a: &mut Adapter, op: &str, input: Value) -> Value {
    a.execute(op, &input)
        .unwrap_or_else(|e| panic!("{op} {input}: {e} {:?}", e.details))
}

fn fails(a: &mut Adapter, op: &str, input: Value) -> BpaError {
    match a.execute(op, &input) {
        Ok(v) => panic!("{op} {input} gave {v}"),
        Err(e) => e,
    }
}

fn detail(e: &BpaError, k: &str) -> String {
    e.details
        .as_ref()
        .and_then(|d| d[k].as_str())
        .unwrap_or_default()
        .to_string()
}

fn uuid(n: u32) -> String {
    format!("01890a5d-ac9f-7{:03x}-8000-{:012x}", n & 0xfff, n)
}

fn now(a: &mut Adapter, t: &str) {
    ok(a, "set_now", json!({"now": t}));
}

/// A started adapter with the class `Item` and one item; returns the item's identifier.
fn start(a: &mut Adapter) -> String {
    ok(a, "reset", json!({}));
    now(a, NOW);
    let f = |n: &str, t: &str| json!({"name": n, "type": t, "label": n, "description": n});
    ok(
        a,
        "load_genesis",
        json!({"classes": [{"name": "Item", "label": "Item", "description": "Item",
            "namespace": "t.work", "parent": "DataObject", "kind": "definition",
            "schema_version": 1, "fields": [f("name", "text"), f("amount", "decimal")]}]}),
    );
    let id = uuid(1);
    ok(
        a,
        "commit",
        json!({"changes": [{"op": "create", "class": "Item", "object_id": id, "slug": "item-1",
            "body": {"name": "one", "amount": "80000"}}]}),
    );
    id
}

fn as_(principal: &str, mut input: Value) -> Value {
    input["principal"] = json!(principal);
    input
}

fn events(a: &mut Adapter) -> Vec<Value> {
    let r = ok(a, "outbox", json!({}));
    let list = r["effects"].as_array().cloned().unwrap_or_default();
    let ids: Vec<Value> = list.iter().map(|e| e["effect_id"].clone()).collect();
    ok(a, "ack", json!({"effect_ids": ids}));
    list
}

fn types(events: &[Value]) -> Vec<&str> {
    events.iter().filter_map(|e| e["type"].as_str()).collect()
}

/// FR-FLOW-051: a task is an object with type, subject, assignee, due time, priority,
/// state and outcome; acceptance 1: a task for a requirement has the subject and due time.
#[test]
fn a_task_is_an_object_with_subject_and_due_time() {
    for (backend, mut a) in adapters("a_task_is_an_object") {
        let item = start(&mut a);
        let t = ok(
            &mut a,
            "task_create",
            as_(
                MGR,
                json!({"task_type": "review", "title": "Review item one",
                "subject": {"kind": "object", "id": item},
                "assignee": {"principal": ANN}, "priority": 2,
                "due_at": "2026-03-16T17:00:00.000000Z"}),
            ),
        );
        let id = t["task_id"].as_str().expect("id").to_string();
        assert_eq!(t["state"], "open", "{backend}");
        assert_eq!(
            t["subject"],
            json!({"kind": "object", "id": item, "class": "Item"})
        );
        assert_eq!(t["due_at"], "2026-03-16T17:00:00.000000Z");
        assert_eq!(t["priority"], 2);
        assert_eq!(t["created_by"], MGR);
        assert_eq!(t["created_at"], NOW);
        // a System-kind object of the platform class, which ordinary commits cannot write
        let r = ok(&mut a, "read", json!({"object_id": id}));
        assert_eq!(r["body"]["task_type"], "review", "{backend}");
        let e = fails(
            &mut a,
            "commit",
            json!({"changes": [{"op": "update", "object_id": id, "base": t["version"],
                "body": {"state": "completed"}}]}),
        );
        assert_eq!(e.code, "LOGIC.FORBIDDEN_TARGET", "{backend}");
        assert_eq!(types(&events(&mut a)), ["TaskCreated"], "{backend}");

        // a neutral subject: a pending change named by its identifier
        let p = ok(
            &mut a,
            "task_create",
            json!({"task_type": "approval", "task_id": uuid(40),
                "subject": {"kind": "pending_change", "id": "01890a5d-ac96-71f5-8000-0000000001f5"},
                "assignee": {"roles": ["controller"], "principals": [BOB]}}),
        );
        assert_eq!(p["task_id"], uuid(40));
        let of = a
            .engine_mut()
            .tasks_of("pending_change", "01890a5d-ac96-71f5-8000-0000000001f5")
            .expect("tasks of the subject");
        assert_eq!(of.len(), 1, "{backend}");
        // the layer that owns the subject ends its tasks
        let done = a
            .engine_mut()
            .task_close(
                &json!({"task_id": uuid(40), "principal": BOB}),
                "completed",
                Some("applied"),
            )
            .expect("close");
        assert_eq!(
            (done["state"].as_str(), done["outcome"].as_str()),
            (Some("completed"), Some("applied"))
        );

        // complete with an outcome
        ok(&mut a, "task_claim", as_(ANN, json!({"task_id": id})));
        let c = ok(
            &mut a,
            "task_complete",
            as_(
                ANN,
                json!({"task_id": id, "outcome": "accepted", "data": {"note": "fine"}}),
            ),
        );
        assert_eq!(c["state"], "completed", "{backend}");
        assert_eq!(c["outcome"], "accepted");
        assert_eq!(c["on_time"], true);
        assert_eq!(c["data"]["note"], "fine");
        let e = fails(&mut a, "task_claim", as_(BOB, json!({"task_id": id})));
        assert_eq!(e.code, "FLOW.TRANSITION_NOT_ALLOWED", "{backend}");

        // incomplete declarations
        for bad in [
            json!({"assignee": {"principal": ANN}}),
            json!({"task_type": "x"}),
            json!({"task_type": "x", "assignee": {}}),
            json!({"task_type": "x", "assignee": {"principal": ANN}, "subject": {"kind": "object"}}),
        ] {
            assert_eq!(
                fails(&mut a, "task_create", bad).code,
                "MODEL.DECLARATION_INCOMPLETE"
            );
        }
        let e = fails(
            &mut a,
            "task_create",
            json!({"task_type": "x", "task_id": uuid(40), "assignee": {"principal": ANN}}),
        );
        assert_eq!(e.code, "TXN.ALREADY_EXISTS", "{backend}");
    }
}

/// FR-FLOW-052 acceptance 1: round robin over 3 users gives each 3 of 9 tasks; least
/// loaded and attribute match.
#[test]
fn queues_assign_by_their_rule() {
    for (backend, mut a) in adapters("queues_assign_by_their_rule") {
        start(&mut a);
        ok(
            &mut a,
            "queue_define",
            json!({"name": "ops", "members": [ANN, BOB, CID], "assignment": "round_robin"}),
        );
        let mut got = std::collections::BTreeMap::new();
        for _ in 0..9 {
            let t = ok(
                &mut a,
                "task_create",
                json!({"task_type": "check", "assignee": {"queue": "ops"}}),
            );
            assert_eq!(t["queue"], "ops");
            *got.entry(
                t["assignee"]["principal"]
                    .as_str()
                    .expect("assigned")
                    .to_string(),
            )
            .or_insert(0) += 1;
        }
        assert_eq!(got.len(), 3, "{backend}");
        assert!(got.values().all(|n| *n == 3), "{backend}: {got:?}");
        assert_eq!(ok(&mut a, "queue", json!({"name": "ops"}))["active"], 9);

        // least loaded: Bob completes two of his three, so the next two go to him
        ok(
            &mut a,
            "queue_define",
            json!({"name": "ops", "members": [ANN, BOB, CID],
            "assignment": "least_loaded"}),
        );
        let mine = ok(&mut a, "inbox", as_(BOB, json!({})));
        for t in mine["items"].as_array().expect("items").iter().take(2) {
            ok(
                &mut a,
                "task_complete",
                as_(BOB, json!({"task_id": t["task_id"], "outcome": "done"})),
            );
        }
        for _ in 0..2 {
            let t = ok(
                &mut a,
                "task_create",
                json!({"task_type": "check", "assignee": {"queue": "ops"}}),
            );
            assert_eq!(t["assignee"]["principal"], BOB, "{backend}");
        }

        // attribute match: the member whose skills hold the task's attribute
        ok(
            &mut a,
            "queue_define",
            json!({"name": "desk", "members": [ANN, BOB], "assignment": "match",
                "attribute": "language", "skills": {ANN: ["de", "en"], BOB: ["fr"]}}),
        );
        let t = ok(
            &mut a,
            "task_create",
            json!({"task_type": "call", "assignee": {"queue": "desk"},
            "attributes": {"language": "fr"}}),
        );
        assert_eq!(t["assignee"]["principal"], BOB, "{backend}");
        // nobody has the skill: the task waits in the queue for a manual claim
        let t = ok(
            &mut a,
            "task_create",
            json!({"task_type": "call", "assignee": {"queue": "desk"},
            "attributes": {"language": "ja"}}),
        );
        assert!(t["assignee"].get("principal").is_none(), "{backend}");
        let c = ok(
            &mut a,
            "task_claim",
            as_(ANN, json!({"task_id": t["task_id"]})),
        );
        assert_eq!(c["owner"], ANN);

        // declarations
        let e = fails(
            &mut a,
            "queue_define",
            json!({"name": "x", "assignment": "round_robin"}),
        );
        assert_eq!(e.code, "MODEL.DECLARATION_INCOMPLETE");
        let e = fails(
            &mut a,
            "queue_define",
            json!({"name": "x", "assignment": "random", "members": [ANN]}),
        );
        assert_eq!(e.code, "MODEL.INVALID_VALUE");
        let e = fails(
            &mut a,
            "task_create",
            json!({"task_type": "x", "assignee": {"queue": "nowhere"}}),
        );
        assert_eq!(e.code, "IAM.NOT_FOUND", "{backend}");
        assert_eq!(
            ok(&mut a, "queues", json!({}))["queues"]
                .as_array()
                .map(Vec::len),
            Some(2)
        );
    }
}

/// FR-FLOW-053 acceptance 1: a released task returns to the queue and the history shows
/// both events; reassignment needs a supervisor. DSN-DVM-743 acceptance 1: of two claims
/// of one task exactly one owns it.
#[test]
fn claim_release_and_reassign_are_recorded() {
    for (backend, mut a) in adapters("claim_release_and_reassign") {
        start(&mut a);
        ok(
            &mut a,
            "queue_define",
            json!({"name": "ops", "members": [ANN, BOB], "roles": ["clerk"], "supervisors": ["lead", MGR]}),
        );
        let t = ok(
            &mut a,
            "task_create",
            as_(
                CID,
                json!({"task_type": "check", "assignee": {"queue": "ops"}}),
            ),
        );
        let id = t["task_id"].clone();
        events(&mut a);

        // two principals read the open task and both claim on the version they saw
        let seen = t["version"].clone();
        let first = ok(
            &mut a,
            "task_claim",
            as_(ANN, json!({"task_id": id, "base": seen})),
        );
        assert_eq!(
            (first["state"].as_str(), first["owner"].as_str()),
            (Some("claimed"), Some(ANN))
        );
        let e = fails(
            &mut a,
            "task_claim",
            as_(BOB, json!({"task_id": id, "base": seen})),
        );
        assert_eq!(e.code, "TXN.HEAD_MOVED", "{backend}");
        // and without the version, the state refuses the second claim
        let e = fails(&mut a, "task_claim", as_(BOB, json!({"task_id": id})));
        assert_eq!(e.code, "FLOW.TRANSITION_NOT_ALLOWED", "{backend}");
        assert_eq!(detail(&e, "owner"), ANN);
        assert_eq!(ok(&mut a, "task", json!({"task_id": id}))["owner"], ANN);

        // only the owner (or a supervisor) releases; the task returns to the queue
        let e = fails(&mut a, "task_release", as_(BOB, json!({"task_id": id})));
        assert_eq!(
            (e.code, detail(&e, "task")),
            ("IAM.DENIED", "not_owner".to_string())
        );
        now(&mut a, "2026-03-13T10:00:00.000000Z");
        let r = ok(&mut a, "task_release", as_(ANN, json!({"task_id": id})));
        assert_eq!(r["state"], "open", "{backend}");
        assert!(r.get("owner").is_none());
        assert_eq!(r["assignee"], json!({"queue": "ops"}));
        assert_eq!(
            types(&events(&mut a)),
            ["TaskClaimed", "TaskReleased"],
            "{backend}"
        );
        let h = ok(&mut a, "task_history", json!({"task_id": id}));
        let n = h["items"].as_array().map(Vec::len).unwrap_or_default();
        assert_eq!(n, 3, "{backend}: created, claimed, released: {h}");

        // eligibility: a member, a holder of a queue role, nobody else
        let e = fails(&mut a, "task_claim", as_(CID, json!({"task_id": id})));
        assert_eq!(
            (e.code, detail(&e, "task")),
            ("IAM.DENIED", "not_eligible".to_string())
        );
        ok(
            &mut a,
            "task_claim",
            as_(CID, json!({"task_id": id, "roles": ["clerk"]})),
        );

        // reassign: a supervisor by role or by name, or the creator; nobody else
        let to = json!({"principal": BOB});
        let e = fails(
            &mut a,
            "task_reassign",
            as_(ANN, json!({"task_id": id, "assignee": to})),
        );
        assert_eq!(
            (e.code, detail(&e, "task")),
            ("IAM.DENIED", "not_supervisor".to_string())
        );
        let r = ok(
            &mut a,
            "task_reassign",
            as_(
                ANN,
                json!({"task_id": id, "assignee": to, "role": "lead", "reason": "absence"}),
            ),
        );
        assert_eq!(r["state"], "open");
        assert_eq!(r["assignee"], json!({"principal": BOB}));
        // the task stays under the supervision of its queue
        assert!(r.get("owner").is_none(), "{backend}");
        assert_eq!(r["queue"], "ops", "{backend}");
        let ev = events(&mut a);
        let last = ev.last().expect("event");
        assert_eq!(last["type"], "TaskReassigned");
        assert_eq!(last["payload"]["by"], ANN);
        assert_eq!(last["payload"]["reason"], "absence");
        // assigned to one principal: nobody else claims
        let e = fails(&mut a, "task_claim", as_(ANN, json!({"task_id": id})));
        assert_eq!(e.code, "IAM.DENIED", "{backend}");
        ok(&mut a, "task_claim", as_(BOB, json!({"task_id": id})));
        // a supervisor releases for the owner and cancels
        ok(&mut a, "task_release", as_(MGR, json!({"task_id": id})));
        let c = ok(
            &mut a,
            "task_cancel",
            as_(MGR, json!({"task_id": id, "reason": "obsolete"})),
        );
        assert_eq!(
            (c["state"].as_str(), c["outcome"].as_str()),
            (Some("cancelled"), Some("obsolete"))
        );
        let e = fails(
            &mut a,
            "task_reassign",
            as_(MGR, json!({"task_id": id, "assignee": to})),
        );
        assert_eq!(e.code, "FLOW.TRANSITION_NOT_ALLOWED", "{backend}");
        assert_eq!(
            fails(&mut a, "task", json!({"task_id": uuid(99)})).code,
            "IAM.NOT_FOUND"
        );
    }
}

/// FR-FLOW-054 acceptance 1: 5 own tasks and 3 queue tasks are 8 items with sources,
/// sorted by due time and priority, with counts.
#[test]
fn the_inbox_combines_own_and_queue_tasks() {
    for (backend, mut a) in adapters("the_inbox_combines") {
        start(&mut a);
        ok(
            &mut a,
            "queue_define",
            json!({"name": "ops", "members": [ANN, BOB]}),
        );
        for n in 0..5 {
            ok(
                &mut a,
                "task_create",
                json!({"task_type": "own", "assignee": {"principal": ANN},
                "priority": n % 2, "due_at": format!("2026-03-{:02}T12:00:00.000000Z", 20 - n)}),
            );
        }
        for n in 0..3 {
            ok(
                &mut a,
                "task_create",
                json!({"task_type": "pool", "assignee": {"queue": "ops"},
                "due_at": format!("2026-03-{:02}T12:00:00.000000Z", 14 + n)}),
            );
        }
        // tasks of others, and a task without a due time
        ok(
            &mut a,
            "task_create",
            json!({"task_type": "other", "assignee": {"principal": CID}}),
        );
        ok(
            &mut a,
            "task_create",
            json!({"task_type": "role", "assignee": {"role": "controller"}}),
        );
        let inbox = ok(&mut a, "inbox", as_(ANN, json!({})));
        let items = inbox["items"].as_array().expect("items");
        assert_eq!(items.len(), 8, "{backend}");
        assert_eq!(
            inbox["counts"],
            json!({"total": 8, "assigned": 5, "queue": 3, "overdue": 0})
        );
        let dues: Vec<&str> = items.iter().filter_map(|t| t["due_at"].as_str()).collect();
        let mut sorted = dues.clone();
        sorted.sort();
        assert_eq!(dues, sorted, "{backend}: by due time");
        assert_eq!(items[0]["source"], "queue");
        assert_eq!(items[7]["source"], "assigned");
        // a task Bob claimed leaves Ann's inbox; a role holder sees the role's task last
        ok(
            &mut a,
            "task_claim",
            as_(BOB, json!({"task_id": items[0]["task_id"]})),
        );
        assert_eq!(
            ok(&mut a, "inbox", as_(ANN, json!({})))["counts"]["total"],
            7,
            "{backend}"
        );
        let c = ok(&mut a, "inbox", as_(BOB, json!({"roles": ["controller"]})));
        assert_eq!(
            c["counts"],
            json!({"total": 4, "assigned": 1, "queue": 3, "overdue": 0})
        );
        assert_eq!(
            c["items"][3]["task_type"], "role",
            "{backend}: no due time sorts last"
        );
        // filters of the task list
        let l = ok(
            &mut a,
            "tasks",
            json!({"queue": "ops", "state": "open", "limit": 1}),
        );
        assert_eq!(
            (l["total"].as_u64(), l["tasks"].as_array().map(Vec::len)),
            (Some(2), Some(1))
        );
    }
}

/// FR-FLOW-081 acceptance 1 and DSN-DVM-744 acceptance 1: due dates by L1 rules on a
/// business calendar; DSN-DVM-751: a calendar change moves the due time.
#[test]
fn due_dates_follow_the_business_calendar() {
    for (backend, mut a) in adapters("due_dates_follow") {
        start(&mut a);
        let authority = a.engine_mut().store.authority();
        let cal = format!("ubos://{authority}/BusinessCalendar/exchange");
        let created = ok(
            &mut a,
            "commit",
            json!({"changes": [{"op": "create", "class": "BusinessCalendar", "object_id": uuid(7),
                "slug": "exchange", "body": {"name": "exchange", "weekend": [6, 7], "holidays": ["2026-12-25"]}}]}),
        );
        assert!(created["cseq"].is_u64());
        // a 2-business-day rule on Friday 13 March is due on Tuesday 17 March
        let rule = json!({"expr": format!("add_business_days(params.created, 2, \"{cal}\")")});
        let d = ok(&mut a, "due_date", json!({"due": rule}));
        assert_eq!(d["due"]["value"], "2026-03-17", "{backend}");
        assert_eq!(d["due_at"], "2026-03-18T00:00:00.000000Z");
        assert_eq!(
            d["due"]["versions"].as_array().map(Vec::len),
            Some(1),
            "{backend}"
        );
        // 90 days before the renewal date, previous business day
        let renewal = json!({"expr": format!("previous_business_day(add_days(params.renewal, -90), \"{cal}\")"),
            "params": {"renewal": "2026-09-27"}});
        // 29 June 2026 is a Monday: the business day before it is Friday 26 June
        assert_eq!(
            ok(&mut a, "due_date", json!({"due": renewal}))["due"]["value"],
            "2026-06-26"
        );
        // an instant rule, and rules that are not dates
        let hours = json!({"expr": "params.deadline", "params": {"deadline": "2026-03-13T17:00:00.000000Z"}});
        assert_eq!(
            ok(&mut a, "due_date", json!({"due": hours}))["due_at"],
            "2026-03-13T17:00:00.000000Z",
            "{backend}"
        );
        assert_eq!(
            fails(&mut a, "due_date", json!({"due": {"expr": "1 + 1"}})).code,
            "MODEL.INVALID_VALUE"
        );
        assert!(
            a.execute("due_date", &json!({"due": {"expr": "add_days("}}))
                .is_err()
        );

        // the queue gives its rule to its tasks; the task keeps the evidence
        ok(
            &mut a,
            "queue_define",
            json!({"name": "ops", "members": [ANN], "due": rule}),
        );
        let t = ok(
            &mut a,
            "task_create",
            json!({"task_type": "check", "assignee": {"queue": "ops"}}),
        );
        assert_eq!(t["due_at"], "2026-03-18T00:00:00.000000Z", "{backend}");
        assert_eq!(t["due"]["value"], "2026-03-17");
        let timers = a
            .engine_mut()
            .store
            .work_timers(t["task_id"].as_str().expect("id"))
            .expect("timers");
        assert_eq!(timers.len(), 1, "{backend}");
        assert_eq!(timers[0]["due_at"], "2026-03-18T00:00:00.000000Z");

        // a holiday added later moves the due time
        let head = ok(&mut a, "read", json!({"object_id": uuid(7)}))["version_hash"].clone();
        ok(
            &mut a,
            "commit",
            json!({"changes": [{"op": "update", "object_id": uuid(7), "base": head,
                "body": {"holidays": ["2026-03-16", "2026-12-25"]}}]}),
        );
        // since PH-2 step 6d (finding W-4) the commit of the calendar evaluates the rules
        // again itself; `recompute_due` then finds nothing left to move
        let moved = ok(&mut a, "task", json!({"task_id": t["task_id"]}));
        assert_eq!(moved["due_at"], "2026-03-19T00:00:00.000000Z", "{backend}");
        let m = ok(&mut a, "recompute_due", json!({}));
        assert_eq!(m["moved"], json!([]), "{backend}: {m}");
        let timers = a
            .engine_mut()
            .store
            .work_timers(t["task_id"].as_str().expect("id"))
            .expect("timers");
        assert_eq!(
            timers[0]["due_at"], "2026-03-19T00:00:00.000000Z",
            "{backend}"
        );
        assert_eq!(ok(&mut a, "recompute_due", json!({}))["moved"], json!([]));
    }
}

/// STD-TXN-090, DSN-DVM-744 (finding K11-4 of PH-2 step 7): the due rule of a task reads
/// the business calendars of the branch of the task — the branch its subject names — and
/// the commit of a calendar on a branch moves the tasks of that branch only.
#[test]
fn a_due_rule_reads_the_calendars_of_the_branch_of_its_task() {
    for (backend, mut a) in adapters("due_rule_branch") {
        start(&mut a);
        let authority = a.engine_mut().store.authority();
        let cal = format!("ubos://{authority}/BusinessCalendar/exchange");
        ok(
            &mut a,
            "commit",
            json!({"changes": [{"op": "create", "class": "BusinessCalendar", "object_id": uuid(7),
                "slug": "exchange", "body": {"name": "exchange", "weekend": [6, 7], "holidays": []}}]}),
        );
        // on the sandbox Monday 16 March is a holiday; on `main` it is not
        let sb = "sandbox/trial";
        ok(&mut a, "create_branch", json!({"name": sb, "from": "main"}));
        let head = |a: &mut Adapter, branch: &str| {
            ok(a, "read", json!({"branch": branch, "object_id": uuid(7)}))["version_hash"].clone()
        };
        let base = head(&mut a, sb);
        ok(
            &mut a,
            "commit",
            json!({"branch": sb, "changes": [{"op": "update", "object_id": uuid(7), "base": base,
                "body": {"holidays": ["2026-03-16"]}}]}),
        );
        let rule = json!({"expr": format!("add_business_days(params.created, 2, \"{cal}\")")});
        // Friday 13 March plus two business days: Tuesday on `main`, Wednesday on the sandbox
        let on_main = ok(&mut a, "due_date", json!({"due": rule}));
        assert_eq!(on_main["due"]["value"], "2026-03-17", "{backend}");
        let on_sb = ok(&mut a, "due_date", json!({"due": rule, "branch": sb}));
        assert_eq!(on_sb["due"]["value"], "2026-03-18", "{backend}");
        let task = |a: &mut Adapter, subject: Value| {
            ok(
                a,
                "task_create",
                json!({"task_type": "check", "assignee": {"principal": ANN},
                    "subject": subject, "due": rule}),
            )
        };
        let t_main = task(&mut a, json!({"kind": "review", "id": "r-1"}));
        let t_sb = task(&mut a, json!({"kind": "review", "id": "r-2", "branch": sb}));
        assert_eq!(t_main["due_at"], "2026-03-18T00:00:00.000000Z", "{backend}");
        assert_eq!(t_sb["due_at"], "2026-03-19T00:00:00.000000Z", "{backend}");
        assert_ne!(
            t_main["due"]["versions"], t_sb["due"]["versions"],
            "{backend}: each task keeps the calendar version of its branch"
        );
        let due = |a: &mut Adapter, t: &Value| {
            ok(a, "task", json!({"task_id": t["task_id"]}))["due_at"].clone()
        };
        // a holiday on `main` moves the task of `main`, not the task of the sandbox
        let base = head(&mut a, "main");
        ok(
            &mut a,
            "commit",
            json!({"changes": [{"op": "update", "object_id": uuid(7), "base": base,
                "body": {"holidays": ["2026-03-17"]}}]}),
        );
        assert_eq!(
            due(&mut a, &t_main),
            "2026-03-19T00:00:00.000000Z",
            "{backend}"
        );
        assert_eq!(
            due(&mut a, &t_sb),
            "2026-03-19T00:00:00.000000Z",
            "{backend}"
        );
        // a second holiday on the sandbox moves the task of the sandbox only
        let base = head(&mut a, sb);
        ok(
            &mut a,
            "commit",
            json!({"branch": sb, "changes": [{"op": "update", "object_id": uuid(7), "base": base,
                "body": {"holidays": ["2026-03-16", "2026-03-17"]}}]}),
        );
        assert_eq!(
            due(&mut a, &t_main),
            "2026-03-19T00:00:00.000000Z",
            "{backend}"
        );
        assert_eq!(
            due(&mut a, &t_sb),
            "2026-03-20T00:00:00.000000Z",
            "{backend}"
        );
        let timers = a
            .engine_mut()
            .store
            .work_timers(t_sb["task_id"].as_str().expect("id"))
            .expect("timers");
        assert_eq!(
            timers[0]["due_at"], "2026-03-20T00:00:00.000000Z",
            "{backend}: the timer follows the task"
        );
        // every rule was evaluated on its branch: nothing is left to move
        assert_eq!(ok(&mut a, "recompute_due", json!({}))["moved"], json!([]));
    }
}

/// FR-FLOW-082 acceptance 1: 1 day overdue the manager is notified, after 3 days the item
/// is reassigned; DSN-NOD-231 acceptance 1: a step is applied once.
#[test]
fn escalation_steps_apply_in_order_and_once() {
    for (backend, mut a) in adapters("escalation_steps_apply") {
        start(&mut a);
        ok(
            &mut a,
            "queue_define",
            json!({"name": "leads", "members": [CID], "assignment": "round_robin"}),
        );
        let t = ok(
            &mut a,
            "task_create",
            json!({"task_type": "obligation", "assignee": {"principal": ANN}, "priority": 1,
                "due_at": "2026-03-14T09:00:00.000000Z",
                "escalation": [
                    {"after": "P1D", "action": "notify", "to": MGR},
                    {"after": "P2D", "action": "raise_priority", "by": 4},
                    {"after": "P3D", "action": "reassign", "to": {"queue": "leads"}}]}),
        );
        let id = t["task_id"].as_str().expect("id").to_string();
        ok(&mut a, "task_claim", as_(ANN, json!({"task_id": id})));
        events(&mut a);
        assert_eq!(
            a.engine_mut().store.work_timers(&id).expect("timers").len(),
            4,
            "{backend}"
        );

        // before the due time nothing happens
        assert_eq!(
            ok(&mut a, "escalate", json!({}))["applied"],
            json!([]),
            "{backend}"
        );
        // at the due time the task is overdue
        now(&mut a, "2026-03-14T09:00:00.000000Z");
        let r = ok(&mut a, "escalate", json!({}));
        assert_eq!(
            r["applied"],
            json!([{"task_id": id, "step": 0, "action": "overdue",
            "due_at": "2026-03-14T09:00:00.000000Z"}]),
            "{backend}"
        );
        assert_eq!(ok(&mut a, "task", json!({"task_id": id}))["overdue"], true);
        assert_eq!(
            ok(&mut a, "inbox", as_(ANN, json!({})))["counts"]["overdue"],
            1
        );
        assert_eq!(types(&events(&mut a)), ["TaskOverdue"], "{backend}");
        // the same instant again: applied once
        assert_eq!(
            ok(&mut a, "escalate", json!({}))["applied"],
            json!([]),
            "{backend}"
        );

        // one day overdue: the manager is notified
        now(&mut a, "2026-03-15T09:00:00.000000Z");
        let r = ok(&mut a, "escalate", json!({}));
        assert_eq!(r["applied"][0]["action"], "notify", "{backend}");
        let ev = events(&mut a);
        assert_eq!(types(&ev), ["TaskEscalated"]);
        assert_eq!(ev[0]["payload"]["to"], MGR, "{backend}");
        assert_eq!(ev[0]["payload"]["step"], 1);
        assert_eq!(ev[0]["payload"]["owner"], ANN);
        // a timer row that comes back (a crash before its removal) is dropped, not applied
        a.engine_mut()
            .store
            .put_work_timers(
                &id,
                &[
                    (1, "2026-03-15T09:00:00.000000Z".into()),
                    (2, "2026-03-16T09:00:00.000000Z".into()),
                    (3, "2026-03-17T09:00:00.000000Z".into()),
                ],
            )
            .expect("timers");
        assert_eq!(
            ok(&mut a, "escalate", json!({}))["applied"],
            json!([]),
            "{backend}"
        );
        assert!(events(&mut a).is_empty(), "{backend}");

        // the clock jumps past the two remaining steps: both apply, in order
        now(&mut a, "2026-03-18T00:00:00.000000Z");
        let r = ok(&mut a, "escalate", json!({"limit": 1}));
        assert_eq!(
            (r["applied"][0]["action"].as_str(), r["more"].as_bool()),
            (Some("raise_priority"), Some(true))
        );
        let r = ok(&mut a, "escalate", json!({}));
        assert_eq!(
            (r["applied"][0]["action"].as_str(), r["more"].as_bool()),
            (Some("reassign"), Some(false))
        );
        let t = ok(&mut a, "task", json!({"task_id": id}));
        assert_eq!(t["priority"], 5, "{backend}");
        assert_eq!(t["state"], "open");
        assert_eq!(t["assignee"], json!({"queue": "leads", "principal": CID}));
        assert_eq!(t["escalated"], 3);
        assert!(t.get("owner").is_none(), "{backend}");
        assert!(
            a.engine_mut()
                .store
                .work_timers(&id)
                .expect("timers")
                .is_empty(),
            "{backend}"
        );
        // the steps are commits of the platform in the task's history
        let h = ok(&mut a, "task_history", json!({"task_id": id}));
        assert_eq!(h["items"].as_array().map(Vec::len), Some(6), "{backend}");

        // a completed task has no timers; lost rows are rebuilt from the tasks
        let u = ok(
            &mut a,
            "task_create",
            json!({"task_type": "obligation", "assignee": {"principal": BOB},
            "due_at": "2026-03-20T09:00:00.000000Z", "escalation": [{"after": "PT4H", "action": "notify", "to": "lead"}]}),
        );
        let uid = u["task_id"].as_str().expect("id").to_string();
        a.engine_mut()
            .store
            .put_work_timers(&uid, &[])
            .expect("lose the rows");
        assert_eq!(
            ok(&mut a, "rebuild_work_timers", json!({}))["tasks"],
            2,
            "{backend}"
        );
        let rows = a.engine_mut().store.work_timers(&uid).expect("timers");
        assert_eq!(rows.len(), 2, "{backend}");
        assert_eq!(rows[1]["due_at"], "2026-03-20T13:00:00.000000Z");
        ok(
            &mut a,
            "task_complete",
            as_(BOB, json!({"task_id": uid, "outcome": "done"})),
        );
        assert!(
            a.engine_mut()
                .store
                .work_timers(&uid)
                .expect("timers")
                .is_empty(),
            "{backend}"
        );

        // declarations
        let chain = |c: Value| {
            json!({"task_type": "x", "assignee": {"principal": ANN},
            "due_at": "2026-03-20T09:00:00.000000Z", "escalation": c})
        };
        for bad in [
            json!([{"after": "P2D", "action": "notify", "to": MGR}, {"after": "P1D", "action": "notify", "to": MGR}]),
            json!([{"after": "P1D", "action": "page"}]),
            json!([{"after": "P1M", "action": "notify", "to": MGR}]),
        ] {
            assert_eq!(
                fails(&mut a, "task_create", chain(bad)).code,
                "MODEL.INVALID_VALUE",
                "{backend}"
            );
        }
        let e = fails(
            &mut a,
            "task_create",
            json!({"task_type": "x", "assignee": {"principal": ANN},
            "escalation": [{"after": "P1D", "action": "notify", "to": MGR}]}),
        );
        assert_eq!(e.code, "MODEL.DECLARATION_INCOMPLETE", "{backend}");
    }
}

/// FR-FLOW-083 acceptance 1: on-time percentages per queue for a month of tasks.
#[test]
fn the_sla_report_gives_attainment_per_queue() {
    for (backend, mut a) in adapters("the_sla_report") {
        start(&mut a);
        ok(
            &mut a,
            "queue_define",
            json!({"name": "ops", "members": [ANN]}),
        );
        ok(
            &mut a,
            "queue_define",
            json!({"name": "desk", "members": [BOB]}),
        );
        let mut ids = Vec::new();
        for (queue, due) in [
            ("ops", "14"),
            ("ops", "15"),
            ("ops", "16"),
            ("desk", "14"),
            ("desk", "30"),
        ] {
            let t = ok(
                &mut a,
                "task_create",
                json!({"task_type": "check", "assignee": {"queue": queue},
                "due_at": format!("2026-03-{due}T09:00:00.000000Z")}),
            );
            ids.push(t["task_id"].clone());
        }
        ok(
            &mut a,
            "task_create",
            json!({"task_type": "check", "assignee": {"queue": "ops"}}),
        );
        // ops: one on time, one late, one still open and overdue; desk: one on time, one open
        ok(
            &mut a,
            "task_complete",
            as_(ANN, json!({"task_id": ids[0], "outcome": "done"})),
        );
        ok(
            &mut a,
            "task_complete",
            as_(BOB, json!({"task_id": ids[3], "outcome": "done"})),
        );
        now(&mut a, "2026-03-17T09:00:00.000000Z");
        ok(&mut a, "escalate", json!({}));
        ok(
            &mut a,
            "task_complete",
            as_(ANN, json!({"task_id": ids[1], "outcome": "done"})),
        );
        let r = ok(
            &mut a,
            "sla_report",
            json!({"from": "2026-03-01T00:00:00.000000Z",
            "to": "2026-04-01T00:00:00.000000Z"}),
        );
        let rows = r["rows"].as_array().expect("rows");
        assert_eq!(rows.len(), 2, "{backend}: {r}");
        assert_eq!(
            rows[0],
            json!({"task_type": "check", "queue": "desk", "period": "2026-03", "due": 2,
            "completed": 1, "on_time": 1, "late": 0, "cancelled": 0, "open": 1, "overdue": 0,
            "on_time_percent": "100.00"}),
            "{backend}"
        );
        assert_eq!(
            rows[1],
            json!({"task_type": "check", "queue": "ops", "period": "2026-03", "due": 3,
            "completed": 2, "on_time": 1, "late": 1, "cancelled": 0, "open": 1, "overdue": 1,
            "on_time_percent": "33.33"}),
            "{backend}"
        );
        let none = ok(
            &mut a,
            "sla_report",
            json!({"from": "2026-05-01T00:00:00.000000Z"}),
        );
        assert_eq!(none["rows"], json!([]));
    }
}

/// FR-FLOW-091 acceptance 1, FR-FLOW-092, FR-FLOW-093 acceptance 1 and DSN-DVM-745
/// acceptance 1: delegation with a period and a scope, never more than the delegator's
/// rights, both principals recorded, an ended delegation refused.
#[test]
fn a_delegate_acts_on_behalf_of_the_delegator() {
    for (backend, mut a) in adapters("a_delegate_acts") {
        let item = start(&mut a);
        let t = ok(
            &mut a,
            "task_create",
            as_(
                MGR,
                json!({"task_type": "review",
            "subject": {"kind": "object", "id": item}, "assignee": {"principal": ANN}}),
            ),
        );
        let id = t["task_id"].clone();
        // without a delegation Bob cannot act for Ann
        let claim = as_(BOB, json!({"task_id": id, "on_behalf_of": ANN}));
        let e = fails(&mut a, "task_claim", claim.clone());
        assert_eq!(
            (e.code, detail(&e, "task")),
            ("IAM.DENIED", "no_delegation".to_string()),
            "{backend}"
        );
        // a delegation for other task types does not cover this task
        ok(
            &mut a,
            "delegation",
            json!({"delegator": ANN, "delegate": BOB,
            "scope": {"uses": ["task"], "task_types": ["filing"]}}),
        );
        let e = fails(&mut a, "task_claim", claim.clone());
        assert_eq!(
            (detail(&e, "task"), detail(&e, "scope")),
            ("delegation_scope".to_string(), "task_types".to_string())
        );
        // a later entry replaces it: tasks of this type about items, until Monday
        let d = ok(
            &mut a,
            "delegation",
            as_(
                ANN,
                json!({"delegator": ANN, "delegate": BOB,
            "until": "2026-03-16T00:00:00.000000Z",
            "scope": {"uses": ["task"], "task_types": ["review"], "classes": ["Item"]}}),
            ),
        );
        assert_eq!(d["scope"]["classes"], json!(["Item"]), "{backend}");
        // the delegate acts within the delegator's rights only: Ann is not eligible for
        // Cid's task, so neither is Bob for her
        let other = ok(
            &mut a,
            "task_create",
            json!({"task_type": "review",
            "subject": {"kind": "object", "id": item}, "assignee": {"principal": CID}}),
        );
        let e = fails(
            &mut a,
            "task_claim",
            as_(
                BOB,
                json!({"task_id": other["task_id"], "on_behalf_of": ANN}),
            ),
        );
        assert_eq!(
            (e.code, detail(&e, "task"), detail(&e, "principal")),
            ("IAM.DENIED", "not_eligible".to_string(), ANN.to_string()),
            "{backend}"
        );
        // and the delegation runs one way
        ok(
            &mut a,
            "task_create",
            json!({"task_type": "review", "task_id": uuid(50),
            "subject": {"kind": "object", "id": item}, "assignee": {"principal": BOB}}),
        );
        let e = fails(
            &mut a,
            "task_claim",
            as_(ANN, json!({"task_id": uuid(50), "on_behalf_of": BOB})),
        );
        assert_eq!(detail(&e, "task"), "no_delegation", "{backend}");

        // Bob claims and completes for Ann: both principals are recorded
        events(&mut a);
        let c = ok(&mut a, "task_claim", claim.clone());
        assert_eq!(
            (c["owner"].as_str(), c["on_behalf_of"].as_str()),
            (Some(BOB), Some(ANN)),
            "{backend}"
        );
        let done = ok(
            &mut a,
            "task_complete",
            as_(BOB, json!({"task_id": id, "outcome": "accepted"})),
        );
        assert_eq!(
            (done["ended_by"].as_str(), done["on_behalf_of"].as_str()),
            (Some(BOB), Some(ANN))
        );
        let ev = events(&mut a);
        assert_eq!(types(&ev), ["TaskClaimed", "TaskCompleted"]);
        assert_eq!(
            ev[0]["payload"],
            json!({"owner": BOB, "on_behalf_of": ANN, "task_type": "review",
            "state": "claimed", "subject": {"kind": "object", "id": item, "class": "Item"}}),
            "{backend}"
        );
        assert_eq!(ev[1]["payload"]["on_behalf_of"], ANN);

        // the delegation ended yesterday: IAM.DELEGATION_EXPIRED
        let late = ok(
            &mut a,
            "task_create",
            json!({"task_type": "review",
            "subject": {"kind": "object", "id": item}, "assignee": {"principal": ANN}}),
        );
        now(&mut a, "2026-03-17T09:00:00.000000Z");
        let e = fails(
            &mut a,
            "task_claim",
            as_(
                BOB,
                json!({"task_id": late["task_id"], "on_behalf_of": ANN}),
            ),
        );
        assert_eq!(e.code, "IAM.DELEGATION_EXPIRED", "{backend}");
        assert_eq!(detail(&e, "until"), "2026-03-16T00:00:00.000000Z");

        // approvals: an amount limit (FR-FLOW-091 acceptance 1), checked by the single
        // delegation check the approval engine calls
        ok(
            &mut a,
            "delegation",
            json!({"delegator": ANN, "delegate": CID,
            "scope": {"uses": ["approval"], "limit": {"amount": "100000", "currency": "USD"}}}),
        );
        let mut u = Usage::of("approval");
        u.amount = Some(json!({"amount": "80000", "currency": "USD"}));
        a.engine_mut()
            .delegated(ANN, CID, &u)
            .expect("80,000 is within the limit");
        u.amount = Some(json!({"amount": "120000", "currency": "USD"}));
        let e = a
            .engine_mut()
            .delegated(ANN, CID, &u)
            .expect_err("120,000 is above the limit");
        assert_eq!(
            (e.code, detail(&e, "approval"), detail(&e, "scope")),
            (
                "IAM.DENIED",
                "delegation_scope".to_string(),
                "limit".to_string()
            ),
            "{backend}"
        );

        // the access review lists the delegations with their state and their history
        let l = ok(&mut a, "delegations", json!({"delegator": ANN}));
        let states: Vec<(&str, &str)> = l["delegations"]
            .as_array()
            .expect("list")
            .iter()
            .map(|r| {
                (
                    r["delegate"].as_str().expect("delegate"),
                    r["state"].as_str().expect("state"),
                )
            })
            .collect();
        assert_eq!(states, [(BOB, "ended"), (CID, "in_force")], "{backend}");
        let h = ok(
            &mut a,
            "delegations",
            json!({"delegator": ANN, "delegate": BOB, "history": true}),
        );
        let revisions: Vec<u64> = h["delegations"]
            .as_array()
            .expect("list")
            .iter()
            .filter_map(|r| r["revision"].as_u64())
            .collect();
        assert_eq!(revisions, [1, 2], "{backend}");
        assert_eq!(h["delegations"][1]["recorded_by"], ANN);
        let r = ok(
            &mut a,
            "revoke_delegation",
            as_(ANN, json!({"delegator": ANN, "delegate": CID})),
        );
        assert_eq!(r["revoked_at"], "2026-03-17T09:00:00.000000Z", "{backend}");
        let e = a
            .engine_mut()
            .delegated(ANN, CID, &Usage::of("approval"))
            .expect_err("revoked");
        assert_eq!(e.code, "IAM.DELEGATION_EXPIRED", "{backend}");
        assert_eq!(
            fails(
                &mut a,
                "revoke_delegation",
                json!({"delegator": CID, "delegate": ANN})
            )
            .code,
            "IAM.NOT_FOUND"
        );
    }
}

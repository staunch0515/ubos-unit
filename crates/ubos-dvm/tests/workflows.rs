//! Workflows and work timers in the kernel (PH-2 step 6d, DEC-105): the acceptance
//! criteria of FR-FLOW-061…064 (step types with a join that fires once, durable instances
//! that resume, business-calendar timers, event correlation with a buffer window) and of
//! DSN-DVM-750…753, IF-DVM-034 and DSN-NOD-227 (the rows of a commit, leases with fencing
//! tokens, an action that runs once, tasks of human-task steps), with the fix of finding
//! S5-10 (generated process identifiers across a reopen). The conformance vectors of
//! STD-TXN-090, -091 and -092 cover the clauses themselves.
//!
//! PH-3 step 4 (DEC-120): an action step that defers, the instances a deferred process
//! creates with `run.workflow`, and the role and kind such an instance runs in.
//!
//! The classes of the tests are neutral: `Counter` is a plain definition class with the
//! ports `add`, `fail`, `close` and `spawn`.
//!
//! Every test runs on the in-memory store and, when `UBOS_TEST_DATABASE` names a
//! PostgreSQL connection string, on PostgreSQL as well (each test in its own VAE scope).

use serde_json::{Value, json};
use ubos_dvm::Adapter;
use ubos_types::BpaError;

const NOW: &str = "2026-03-13T09:00:00.000000Z"; // a Friday

const ANN: &str = "did:ubos:acme:01900000-0000-7000-8000-000000000021";
const BOB: &str = "did:ubos:acme:01900000-0000-7000-8000-000000000022";

fn scope(test: &str) -> (String, String) {
    let n = test
        .bytes()
        .fold(17u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b)));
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

fn uuid(n: u32) -> String {
    format!("01890a5d-ac9f-7{:03x}-8000-{:012x}", n & 0xfff, n)
}

const COUNTER: u32 = 1;
/// The branch the workflows of the tests run on: a development branch, where logic runs
/// without the verification gate of a protected branch.
const WORK: &str = "feature/work";

/// A started adapter with the class `Counter`, its logic and one counter at 0.
fn start(a: &mut Adapter) {
    ok(a, "reset", json!({}));
    ok(a, "set_now", json!({"now": NOW}));
    let f = |n: &str, t: &str| json!({"name": n, "type": t, "label": n, "description": n});
    let port = |n: &str, params: Value| {
        json!({"name": n, "description": n, "impl": format!("t.wf#{n}"), "kind": "command",
            "params": params, "permission": n})
    };
    let text = |n: &str| json!({"name": n, "label": n, "description": n, "type": "text", "required": true});
    ok(
        a,
        "load_genesis",
        json!({"classes": [{"name": "Counter", "label": "Counter", "description": "Counter",
            "namespace": "t.work", "parent": "DataObject", "kind": "definition",
            "schema_version": 1, "fields": [f("name", "text"), f("count", "decimal")],
            "ports": [port("add", json!([{"name": "amount", "label": "amount",
                "description": "amount", "type": "decimal", "required": true}])),
                port("fail", json!([])),
                port("spawn", json!([text("definition"), text("instance")])),
                port("close", json!([{"name": "calendar", "label": "calendar",
                    "description": "calendar", "type": "text", "required": true}]))]}]}),
    );
    ok(a, "create_branch", json!({"name": WORK, "from": "main"}));
    ok(
        a,
        "commit",
        json!({"branch": WORK, "changes": [
            {"op": "create", "class": "Logic", "object_id": uuid(50), "slug": "t-wf",
             "body": {"abi": "1.0", "capabilities": ["commit", "read", "run", "emit"],
                "exports": ["add", "fail", "close", "spawn"], "name": "t.wf", "profile": "standard",
                "state": "committed", "tier": "host",
                "source": {"functions": {
                    "add": {"params": ["amount"], "body": [
                        {"do": "read.get", "args": {"target": "self_id"}},
                        {"do": "commit.update", "args": {"target": "self_id",
                            "set": {"count": "this.count + params.amount"}}},
                        {"return": "this.count + params.amount"}]},
                    "fail": {"params": [], "body": [{"fail": "RULE.INVARIANT_VIOLATED"}]},
                    // counts once and starts an instance of a definition (STD-ISA-056)
                    "spawn": {"params": ["definition", "instance"], "body": [
                        {"do": "read.get", "args": {"target": "self_id"}},
                        {"do": "commit.update", "args": {"target": "self_id",
                            "set": {"count": "this.count + 1"}}},
                        {"do": "run.workflow", "args": {"definition": "params.definition",
                            "instance_id": "params.instance", "variables": {"amount": "3"}},
                            "as": "wf"},
                        {"return": "wf.instance_id"}]},
                    // Tuesday 17 March becomes a holiday of the calendar
                    "close": {"params": ["calendar"], "body": [
                        {"do": "read.get", "args": {"target": "params.calendar"}},
                        {"do": "commit.update", "args": {"target": "params.calendar",
                            "set": {"holidays": "[date(\"2026-03-16\"), date(\"2026-03-17\")]"}}},
                        {"return": "1"}]}}}}},
            {"op": "create", "class": "Counter", "object_id": uuid(COUNTER), "slug": "c-1",
             "body": {"name": "one", "count": "0"}}]}),
    );
}

fn define(
    a: &mut Adapter,
    n: u32,
    name: &str,
    variables: Value,
    start: &str,
    steps: Value,
) -> String {
    let id = uuid(n);
    ok(
        a,
        "commit",
        json!({"branch": WORK, "changes": [{"op": "create", "class": "WorkflowDefinition",
            "object_id": id, "slug": name, "body": {"name": name, "description": name,
                "variables": variables, "start": start, "steps": steps}}]}),
    );
    id
}

/// An operation on the branch of the tests.
fn on(a: &mut Adapter, op: &str, mut input: Value) -> Value {
    input["branch"] = json!(WORK);
    ok(a, op, input)
}

fn var(name: &str, ty: &str) -> Value {
    json!({"name": name, "type": ty})
}

fn count(a: &mut Adapter) -> Value {
    on(a, "read", json!({"object_id": uuid(COUNTER)}))["body"]["count"].clone()
}

fn instance(a: &mut Adapter, id: &str) -> Value {
    on(a, "read", json!({"object_id": id}))["body"].clone()
}

fn timers(a: &mut Adapter, id: &str) -> Vec<Value> {
    a.engine_mut().store.work_timers(id).expect("timers")
}

fn add_step(next: &str) -> Value {
    json!({"type": "action", "target": uuid(COUNTER), "port": "add",
        "params": {"amount": "params.amount"}, "result": "total", "next": next})
}

/// FR-FLOW-061 (acceptance 1), FR-FLOW-062: a parallel step with a join fires its join
/// once when both branches completed; every step is a commit of the instance.
#[test]
fn a_join_fires_once_and_every_step_is_committed() {
    for (backend, mut a) in adapters("a_join_fires_once") {
        start(&mut a);
        let def = define(
            &mut a,
            60,
            "fan",
            json!([
                var("amount", "integer"),
                var("total", "decimal"),
                var("left", "json"),
                var("right", "json")
            ]),
            "fork",
            json!({
                "fork": {"type": "parallel", "branches": ["left", "right"], "join": "meet"},
                "left": {"type": "wait_event", "event_type": "Left", "correlation": "\"k\"",
                    "result": "left", "next": "meet"},
                "right": {"type": "wait_event", "event_type": "Right", "correlation": "\"k\"",
                    "result": "right", "next": "meet"},
                "meet": {"type": "join", "next": "add"},
                "add": add_step("done"),
                "done": {"type": "end"}}),
        );
        let iid = uuid(100);
        let v = on(
            &mut a,
            "start_workflow",
            json!({"definition": def, "instance_id": iid, "variables": {"amount": 5}}),
        );
        assert_eq!(v["status"], "running", "{backend}");
        assert_eq!(v["waiting"].as_array().map(Vec::len), Some(2), "{backend}");
        let woken = on(
            &mut a,
            "deliver_event",
            json!({"event_id": "e-left", "event_type": "Left", "key": "k", "payload": {"n": 1}}),
        );
        assert_eq!(woken["woken"]["step"], "left", "{backend}");
        assert_eq!(
            count(&mut a),
            "0",
            "{backend}: the join waits for the other branch"
        );
        on(
            &mut a,
            "deliver_event",
            json!({"event_id": "e-right", "event_type": "Right", "key": "k"}),
        );
        let body = instance(&mut a, &iid);
        assert_eq!(body["status"], "completed", "{backend}");
        assert_eq!(body["variables"]["total"], "5", "{backend}");
        assert_eq!(
            count(&mut a),
            "5",
            "{backend}: the action after the join ran once"
        );
        let arrived = body["log"]
            .as_array()
            .expect("log")
            .iter()
            .filter(|e| e["outcome"] == "arrived")
            .count();
        assert_eq!(arrived, 2, "{backend}");
        assert_eq!(body["visits"]["add"], 1, "{backend}");
        // every step is a version of the instance
        let h = on(&mut a, "history", json!({"object_id": iid}));
        let versions = h["commits"].as_array().map(Vec::len).unwrap_or_default();
        assert!(versions >= 6, "{backend}: {versions} versions");
        // nothing is left of the runtime rows of an ended instance
        assert!(timers(&mut a, &iid).is_empty(), "{backend}");
        assert!(
            a.engine_mut()
                .store
                .work_waits(WORK, "Left", "\"k\"", 10)
                .expect("waits")
                .is_empty(),
            "{backend}"
        );
    }
}

/// FR-FLOW-064 (acceptance 1): an event that arrives before the wait is buffered and
/// completes the wait within the window; a repeated event returns the first result.
#[test]
fn a_buffered_event_completes_a_later_wait() {
    for (backend, mut a) in adapters("a_buffered_event") {
        start(&mut a);
        let def = define(
            &mut a,
            61,
            "settle",
            json!([var("ref", "text"), var("message", "json")]),
            "wait",
            json!({
                "wait": {"type": "wait_event", "event_type": "Settled",
                    "correlation": "params.ref", "buffer": "PT5S", "result": "message",
                    "next": "done"},
                "done": {"type": "end"}}),
        );
        let event = json!({"event_id": "s-1", "event_type": "Settled", "key": "r-1",
            "payload": {"amount": "7"}});
        let first = on(&mut a, "deliver_event", event.clone());
        assert_eq!(first, json!({"woken": null, "buffered": true}), "{backend}");
        // the wait starts one second later
        ok(
            &mut a,
            "set_now",
            json!({"now": "2026-03-13T09:00:01.000000Z"}),
        );
        let v = on(
            &mut a,
            "start_workflow",
            json!({"definition": def, "instance_id": uuid(101), "variables": {"ref": "r-1"}}),
        );
        assert_eq!(v["status"], "completed", "{backend}");
        assert_eq!(v["variables"]["message"]["amount"], "7", "{backend}");
        // the repeated event answers with the result recorded for it
        let again = on(&mut a, "deliver_event", event);
        assert_eq!(again["duplicate"], true, "{backend}");
        assert_eq!(again["consumed"], true, "{backend}");
        let mut other =
            json!({"branch": WORK, "event_id": "s-1", "event_type": "Settled", "key": "r-2"});
        assert_eq!(
            fails(&mut a, "deliver_event", other.clone()).code,
            "TXN.IDEMPOTENCY_MISMATCH",
            "{backend}"
        );
        // outside the window the buffered event is not taken
        other["event_id"] = json!("s-2");
        on(&mut a, "deliver_event", other);
        ok(
            &mut a,
            "set_now",
            json!({"now": "2026-03-13T09:00:10.000000Z"}),
        );
        let late = on(
            &mut a,
            "start_workflow",
            json!({"definition": def, "instance_id": uuid(102), "variables": {"ref": "r-2"}}),
        );
        assert_eq!(late["status"], "running", "{backend}");
        // the records of settled events are swept, the buffered one on request
        let swept = ok(
            &mut a,
            "sweep_workflow_events",
            json!({"before": "2026-03-13T09:00:05.000000Z"}),
        );
        assert_eq!(swept["removed"], 1, "{backend}");
        let swept = ok(
            &mut a,
            "sweep_workflow_events",
            json!({"before": "2026-03-13T09:00:05.000000Z", "buffered": true}),
        );
        assert_eq!(swept["removed"], 1, "{backend}");
    }
}

/// DSN-DVM-751, IF-DVM-034, DSN-NOD-227 (findings W-2, W-3): the timer of a step is
/// written by the commit of the instance, claimed under a lease with a fencing token and
/// fired once.
#[test]
fn a_timer_is_claimed_under_a_lease_and_fires_once() {
    for (backend, mut a) in adapters("a_timer_is_claimed") {
        start(&mut a);
        let def = define(
            &mut a,
            62,
            "later",
            json!([var("amount", "integer"), var("total", "decimal")]),
            "sleep",
            json!({
                "sleep": {"type": "timer", "after": "PT1H", "next": "add"},
                "add": add_step("done"),
                "done": {"type": "end"}}),
        );
        let iid = uuid(103);
        on(
            &mut a,
            "start_workflow",
            json!({"definition": def, "instance_id": iid, "variables": {"amount": 3}}),
        );
        let rows = timers(&mut a, &iid);
        assert_eq!(rows.len(), 1, "{backend}: {rows:?}");
        assert_eq!(
            rows[0]["due_at"], "2026-03-13T10:00:00.000000Z",
            "{backend}"
        );
        assert_eq!(rows[0]["step"], 1, "{backend}: the number of the token");
        // not due: nothing to claim
        let none = ok(&mut a, "timers_claim", json!({"holder": "n1"}));
        assert_eq!(none["timers"], json!([]), "{backend}");
        // the host clock passes the due time (no `set_now`, which fires the timers itself)
        a.engine_mut().now = "2026-03-13T10:00:00.000000Z".into();
        let c1 = ok(
            &mut a,
            "timers_claim",
            json!({"holder": "n1", "lease_ms": 30000}),
        );
        assert_eq!(c1["timers"].as_array().map(Vec::len), Some(1), "{backend}");
        let t1 = c1["timers"][0].clone();
        assert_eq!(t1["token"], 1, "{backend}");
        assert_eq!(t1["target"], json!(iid), "{backend}");
        // a second scheduler gets nothing while the lease holds
        let c2 = ok(&mut a, "timers_claim", json!({"holder": "n2"}));
        assert_eq!(c2["timers"], json!([]), "{backend}");
        // the first holder stalls; after the lease the second claims with a higher token
        a.engine_mut().now = "2026-03-13T10:00:31.000000Z".into();
        let c3 = ok(&mut a, "timers_claim", json!({"holder": "n2"}));
        let t2 = c3["timers"][0].clone();
        assert_eq!(t2["token"], 2, "{backend}");
        // the stalled holder is fenced
        let stale = ok(&mut a, "timer_fire", t1);
        assert_eq!(stale["fired"], false, "{backend}");
        assert_eq!(count(&mut a), "0", "{backend}");
        let fired = ok(&mut a, "timer_fire", t2.clone());
        assert_eq!(fired["fired"], true, "{backend}");
        assert_eq!(count(&mut a), "3", "{backend}");
        let body = instance(&mut a, &iid);
        assert_eq!(body["status"], "completed", "{backend}");
        assert_eq!(
            body["log"][0]["due"], "2026-03-13T10:00:00.000000Z",
            "{backend}"
        );
        // fired once: the row went with the commit that fired it
        assert!(timers(&mut a, &iid).is_empty(), "{backend}");
        let again = ok(&mut a, "timer_fire", t2);
        assert_eq!(again["fired"], false, "{backend}");
        assert_eq!(count(&mut a), "3", "{backend}");
    }
}

/// FR-FLOW-063 (acceptance 1), finding W-4: "2 business days" from a Friday before a
/// Monday holiday is due on Wednesday; a change of the calendar moves the timer.
#[test]
fn a_timer_follows_the_business_calendar() {
    for (backend, mut a) in adapters("a_timer_follows_the_calendar") {
        start(&mut a);
        let authority = a.engine_mut().store.authority();
        let cal = format!("ubos://{authority}/BusinessCalendar/desk");
        // STD-TXN-091 since 1.0-rc11 (finding WF-1): a due rule reads the calendars of the
        // branch of its instance
        on(
            &mut a,
            "commit",
            json!({"changes": [{"op": "create", "class": "BusinessCalendar",
                "object_id": uuid(7), "slug": "desk",
                "body": {"name": "desk", "weekend": [6, 7], "holidays": ["2026-03-16"]}}]}),
        );
        let calendar = on(&mut a, "read", json!({"object_id": uuid(7)}))["version_hash"].clone();
        let def = define(
            &mut a,
            63,
            "deadline",
            json!([var("day", "date")]),
            "sleep",
            json!({
                "sleep": {"type": "timer", "next": "done",
                    "due": format!("add_business_days(params.day, 2, \"{cal}\")")},
                "done": {"type": "end"}}),
        );
        let iid = uuid(104);
        let v = on(
            &mut a,
            "start_workflow",
            json!({"definition": def, "instance_id": iid, "variables": {"day": "2026-03-13"}}),
        );
        // Wednesday 18 March, due at the end of that day
        assert_eq!(
            v["waiting"][0]["due"], "2026-03-19T00:00:00.000000Z",
            "{backend}"
        );
        let wait = instance(&mut a, &iid)["tokens"][0]["wait"].clone();
        assert_eq!(wait["rule"]["value"], "2026-03-18", "{backend}");
        assert_eq!(
            wait["rule"]["versions"].as_array().map(Vec::len),
            Some(1),
            "{backend}: the calendar version read is kept"
        );
        assert_eq!(
            timers(&mut a, &iid)[0]["due_at"],
            "2026-03-19T00:00:00.000000Z"
        );
        // Tuesday becomes a holiday: the due day moves to Thursday with the calendar commit
        on(
            &mut a,
            "commit",
            json!({"changes": [{"op": "update", "object_id": uuid(7),
                "base": calendar,
                "body": {"holidays": ["2026-03-16", "2026-03-17"]}}]}),
        );
        let moved = instance(&mut a, &iid)["tokens"][0]["wait"]["due"].clone();
        assert_eq!(moved, "2026-03-20T00:00:00.000000Z", "{backend}");
        assert_eq!(
            timers(&mut a, &iid)[0]["due_at"],
            "2026-03-20T00:00:00.000000Z",
            "{backend}: the timer row follows the instance"
        );
        // nothing fires at the old due time; the timer fires at the new one
        ok(
            &mut a,
            "set_now",
            json!({"now": "2026-03-19T00:00:00.000000Z"}),
        );
        assert_eq!(instance(&mut a, &iid)["status"], "running", "{backend}");
        ok(
            &mut a,
            "set_now",
            json!({"now": "2026-03-20T00:00:00.000000Z"}),
        );
        assert_eq!(instance(&mut a, &iid)["status"], "completed", "{backend}");
    }
}

/// STD-TXN-091 (finding K11-11 of PH-2 step 7): an action step that writes a business
/// calendar while a `due` timer of its own instance waits does not meet the recomputation
/// of that timer — the timer follows the calendar after the commit of the step, and the
/// step is no failure of the instance.
#[test]
fn an_action_that_writes_a_calendar_moves_the_timer_of_its_own_instance() {
    for (backend, mut a) in adapters("an_action_writes_a_calendar") {
        start(&mut a);
        let authority = a.engine_mut().store.authority();
        let cal = format!("ubos://{authority}/BusinessCalendar/desk");
        on(
            &mut a,
            "commit",
            json!({"changes": [{"op": "create", "class": "BusinessCalendar",
                "object_id": uuid(7), "slug": "desk",
                "body": {"name": "desk", "weekend": [6, 7], "holidays": ["2026-03-16"]}}]}),
        );
        let def = define(
            &mut a,
            66,
            "close-day",
            json!([
                var("day", "date"),
                var("go", "json"),
                var("closed", "integer")
            ]),
            "fork",
            json!({
                "fork": {"type": "parallel", "branches": ["sleep", "wait"], "join": "meet"},
                "sleep": {"type": "timer", "next": "meet",
                    "due": format!("add_business_days(params.day, 2, \"{cal}\")")},
                "wait": {"type": "wait_event", "event_type": "Go", "correlation": "\"k\"",
                    "result": "go", "next": "close"},
                "close": {"type": "action", "target": uuid(COUNTER), "port": "close",
                    "params": {"calendar": format!("\"{}\"", uuid(7))}, "result": "closed",
                    "next": "meet"},
                "meet": {"type": "join", "next": "done"},
                "done": {"type": "end"}}),
        );
        let iid = uuid(107);
        on(
            &mut a,
            "start_workflow",
            json!({"definition": def, "instance_id": iid, "variables": {"day": "2026-03-13"}}),
        );
        let due = |a: &mut Adapter| {
            instance(a, &iid)["tokens"]
                .as_array()
                .into_iter()
                .flatten()
                .find_map(|t| t["wait"]["due"].as_str().map(str::to_string))
        };
        // Friday 13 March plus two business days, Monday being a holiday: Wednesday
        assert_eq!(
            due(&mut a).as_deref(),
            Some("2026-03-19T00:00:00.000000Z"),
            "{backend}"
        );
        // the event wakes the action step, whose port makes Tuesday a holiday
        on(
            &mut a,
            "deliver_event",
            json!({"event_id": "e-go", "event_type": "Go", "key": "k", "payload": {}}),
        );
        let body = instance(&mut a, &iid);
        assert_eq!(body["status"], "running", "{backend}: {body}");
        assert!(
            body["failure"].is_null(),
            "{backend}: the step did not fail: {}",
            body["failure"]
        );
        assert_eq!(body["variables"]["closed"], 1, "{backend}: {body}");
        let outcomes: Vec<(&str, &str)> = body["log"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|e| Some((e["step"].as_str()?, e["outcome"].as_str()?)))
            .collect();
        assert!(
            outcomes.contains(&("close", "ok")) && !outcomes.iter().any(|o| o.1 == "error"),
            "{backend}: {outcomes:?}"
        );
        // the timer of the instance followed the calendar, after the step: Thursday
        assert!(
            outcomes.contains(&("sleep", "due_changed")),
            "{backend}: {outcomes:?}"
        );
        assert_eq!(
            due(&mut a).as_deref(),
            Some("2026-03-20T00:00:00.000000Z"),
            "{backend}"
        );
        let rows = timers(&mut a, &iid);
        assert_eq!(rows.len(), 1, "{backend}: {rows:?}");
        assert_eq!(
            rows[0]["due_at"], "2026-03-20T00:00:00.000000Z",
            "{backend}"
        );
        // the instance ends at the new due time
        ok(
            &mut a,
            "set_now",
            json!({"now": "2026-03-19T00:00:00.000000Z"}),
        );
        assert_eq!(instance(&mut a, &iid)["status"], "running", "{backend}");
        ok(
            &mut a,
            "set_now",
            json!({"now": "2026-03-20T00:00:00.000000Z"}),
        );
        assert_eq!(instance(&mut a, &iid)["status"], "completed", "{backend}");
    }
}

/// FR-FLOW-062, DSN-DVM-750: an instance whose driver stopped is resumed by the timer
/// job, and an action that committed before the stop is not run again.
#[test]
fn an_interrupted_instance_resumes_and_its_action_runs_once() {
    for (backend, mut a) in adapters("an_interrupted_instance") {
        start(&mut a);
        let def = define(
            &mut a,
            64,
            "resume",
            json!([
                var("amount", "integer"),
                var("total", "decimal"),
                var("go", "json")
            ]),
            "wait",
            json!({
                "wait": {"type": "wait_event", "event_type": "Go", "correlation": "\"k\"",
                    "result": "go", "next": "add"},
                "add": add_step("done"),
                "done": {"type": "end"}}),
        );
        let iid = uuid(105);
        on(
            &mut a,
            "start_workflow",
            json!({"definition": def, "instance_id": iid, "variables": {"amount": 4}}),
        );
        // the state a crash leaves after the commit that woke the step: the token stands
        // at the action and waits for nothing
        let mut body = instance(&mut a, &iid);
        body["tokens"][0] = json!({"id": "t1", "step": "add", "visit": 1, "attempt": 1,
            "forks": [], "seq": 2});
        body["visits"]["add"] = json!(1);
        body["seq"] = json!(2);
        a.engine_mut()
            .system_commit(&json!({"branch": WORK,
                "changes": [{"op": "update", "object_id": iid, "body": body}]}))
            .expect("the interrupted state");
        // … and the action itself committed before the crash, under the key of the attempt
        let initiator = body["initiator"].clone();
        let done = on(
            &mut a,
            "execute",
            json!({"target": uuid(COUNTER), "port": "add", "params": {"amount": 4},
                "process": {"kind": "job", "initiator": initiator,
                    "idempotency_key": format!("workflow:{WORK}:{iid}:t1:add:1:1"),
                    "workflow": {"instance": iid, "step": "add", "visit": 1, "attempt": 1}}}),
        );
        assert_eq!(done["result"], "4", "{backend}");
        assert_eq!(count(&mut a), "4", "{backend}");
        // the commit of the interrupted state wrote a resume timer, due at once
        let rows = timers(&mut a, &iid);
        assert_eq!(rows.len(), 1, "{backend}: {rows:?}");
        assert_eq!(rows[0]["step"], 0, "{backend}");
        let run = ok(&mut a, "timers_run", json!({"holder": "n1"}));
        assert_eq!(
            run["fired"].as_array().map(Vec::len),
            Some(1),
            "{backend}: {run}"
        );
        assert_eq!(run["failed"], json!([]), "{backend}");
        let body = instance(&mut a, &iid);
        assert_eq!(body["status"], "completed", "{backend}");
        assert_eq!(
            count(&mut a),
            "4",
            "{backend}: the action was not run again"
        );
        assert_eq!(
            body["variables"]["total"], "4",
            "{backend}: its result was taken"
        );
        assert!(timers(&mut a, &iid).is_empty(), "{backend}");
        // nothing more to do
        let idle = ok(&mut a, "timers_run", json!({}));
        assert_eq!(idle["fired"], json!([]), "{backend}");
    }
}

/// DSN-DVM-750 with the tasks of PH-2 step 4d: a waiting human-task step has a task whose
/// subject names the instance; completing the task completes the step.
/// STD-TXN-093 (1.0-rc11, finding WF-5): a step that fails three times with the same error
/// suspends its instance; the suspension is an operations task (DEC-076), and a resumption
/// with a principal ends the task and tries the step again.
#[test]
fn a_poisoned_step_suspends_and_is_resumed() {
    for (backend, mut a) in adapters("a_poisoned_step") {
        start(&mut a);
        a.engine_mut().workflow_tasks = true;
        let authority = a.engine_mut().store.authority();
        let cal = format!("ubos://{authority}/BusinessCalendar/desk");
        let def = define(
            &mut a,
            67,
            "poisoned",
            json!([var("day", "date")]),
            "sleep",
            json!({
                "sleep": {"type": "timer", "next": "done",
                    "due": format!("add_business_days(params.day, 1, \"{cal}\")")},
                "done": {"type": "end"}}),
        );
        let iid = uuid(108);
        // the calendar of the rule does not exist: the step cannot be executed
        let v = on(
            &mut a,
            "start_workflow",
            json!({"definition": def, "instance_id": iid, "variables": {"day": "2026-03-13"}}),
        );
        assert_eq!(v["status"], "running", "{backend}: {v}");
        assert_eq!(
            v["failure"],
            json!({"step": "sleep", "visit": 1, "token": "t1",
                "code": "MODEL.REFERENCE_INVALID", "count": 1}),
            "{backend}"
        );
        on(&mut a, "resume_workflow", json!({"instance": iid}));
        let v = on(&mut a, "resume_workflow", json!({"instance": iid}));
        assert_eq!(v["status"], "suspended", "{backend}: {v}");
        assert_eq!(v["error"]["failures"], 3, "{backend}");
        assert!(timers(&mut a, &iid).is_empty(), "{backend}: no timer rows");
        let open = ok(&mut a, "tasks", json!({"task_type": "workflow_suspended"}));
        let list: Vec<&Value> = open["tasks"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|t| t["task_type"] == "workflow_suspended" && t["subject"]["id"] == iid)
            .collect();
        assert_eq!(list.len(), 1, "{backend}: {open}");
        assert_eq!(
            list[0]["assignee"],
            json!({"role": "operations"}),
            "{backend}"
        );
        let task = list[0]["task_id"].clone();
        // a suspended instance is resumed by a principal
        let e = fails(
            &mut a,
            "resume_workflow",
            json!({"branch": WORK, "instance": iid}),
        );
        assert_eq!(e.code, "MODEL.DECLARATION_INCOMPLETE", "{backend}");
        // with the calendar on the branch the step can be executed
        on(
            &mut a,
            "commit",
            json!({"changes": [{"op": "create", "class": "BusinessCalendar",
                "object_id": uuid(8), "slug": "desk",
                "body": {"name": "desk", "weekend": [6, 7], "holidays": []}}]}),
        );
        let v = on(
            &mut a,
            "resume_workflow",
            json!({"instance": iid, "principal": ANN, "reason": "calendar added"}),
        );
        assert_eq!(v["status"], "running", "{backend}: {v}");
        assert_eq!(
            v["waiting"][0]["due"], "2026-03-17T00:00:00.000000Z",
            "{backend}"
        );
        assert!(
            v.get("failure").is_none_or(Value::is_null),
            "{backend}: {v}"
        );
        let closed = ok(&mut a, "task", json!({"task_id": task}));
        assert_eq!(closed["state"], "completed", "{backend}: {closed}");
        let events = ok(&mut a, "outbox", json!({}));
        assert!(
            events.to_string().contains("WorkflowInstanceSuspended"),
            "{backend}: the suspension is an event"
        );
    }
}

#[test]
fn a_human_task_step_has_a_task() {
    for (backend, mut a) in adapters("a_human_task_step") {
        start(&mut a);
        a.engine_mut().workflow_tasks = true;
        let def = define(
            &mut a,
            65,
            "review",
            json!([var("approved", "boolean")]),
            "ask",
            json!({
                "ask": {"type": "human_task", "assignee": ANN, "result": "approved",
                    "next": "again", "task": {"title": "Review the request", "priority": 2}},
                "again": {"type": "human_task", "result": "approved", "next": "done",
                    "task": {"assignee": {"principals": [ANN, BOB]}}},
                "done": {"type": "end"}}),
        );
        let iid = uuid(106);
        on(
            &mut a,
            "start_workflow",
            json!({"definition": def, "instance_id": iid, "principal": BOB}),
        );
        let inbox = ok(&mut a, "inbox", json!({"principal": ANN}));
        let items = inbox["items"].as_array().expect("items");
        assert_eq!(items.len(), 1, "{backend}: {inbox}");
        let task = items[0].clone();
        assert_eq!(task["task_type"], "workflow_step", "{backend}");
        assert_eq!(task["title"], "Review the request", "{backend}");
        assert_eq!(
            task["subject"],
            json!({"kind": "workflow_step", "id": iid, "branch": WORK}),
            "{backend}"
        );
        assert_eq!(
            task["attributes"],
            json!({"step": "ask", "visit": 1}),
            "{backend}"
        );
        // another principal may not complete the task of the step
        let denied = fails(
            &mut a,
            "task_complete",
            json!({"task_id": task["task_id"], "outcome": "approved", "data": true,
                "principal": BOB}),
        );
        assert_eq!(denied.code, "IAM.DENIED", "{backend}");
        ok(
            &mut a,
            "task_complete",
            json!({"task_id": task["task_id"], "outcome": "approved", "data": true,
                "principal": ANN}),
        );
        let body = instance(&mut a, &iid);
        assert_eq!(body["variables"]["approved"], true, "{backend}");
        assert_eq!(body["tokens"][0]["step"], "again", "{backend}");
        assert_eq!(body["done"]["ask/1"]["principal"], ANN, "{backend}");
        // the next step has its own task, for either candidate
        let next = ok(&mut a, "inbox", json!({"principal": BOB}));
        assert_eq!(
            next["items"].as_array().map(Vec::len),
            Some(1),
            "{backend}: {next}"
        );
        let second = next["items"][0]["task_id"].clone();
        // the step is completed directly: its task ends with it
        on(
            &mut a,
            "complete_task",
            json!({"instance": iid, "step": "again", "principal": BOB, "data": false}),
        );
        assert_eq!(instance(&mut a, &iid)["status"], "completed", "{backend}");
        let t = ok(&mut a, "task", json!({"task_id": second}));
        assert_eq!(t["state"], "completed", "{backend}");
        let all = ok(
            &mut a,
            "tasks",
            json!({"subject": {"kind": "workflow_step", "id": iid}}),
        );
        assert_eq!(all["tasks"].as_array().map(Vec::len), Some(2), "{backend}");
    }
}

/// Finding S5-10: the identifiers generated for processes in a session of a reopened VAE
/// never repeat those of another session. PostgreSQL only: the memory store is not
/// reopened.
#[test]
fn generated_process_ids_do_not_repeat_after_a_reopen() {
    let Ok(url) = std::env::var("UBOS_TEST_DATABASE") else {
        eprintln!("UBOS_TEST_DATABASE not set: the reopen test needs PostgreSQL");
        return;
    };
    let (tenant, vae) = scope("generated_process_ids");
    let mut first = Adapter::postgres_scope(&url, &tenant, &vae).expect("postgres adapter");
    start(&mut first);
    let sc = first.engine_mut().store.scope().expect("scope");
    let (tenant, vae, authority) = (sc.tenant, sc.vae, sc.authority);
    let pid = |a: &mut Adapter| {
        // the next identifier the engine generates
        ubos_dvm::versioning::process_id(a.engine_mut().next_process + 1)
    };
    // unnamed processes advance the counter without a record
    let used = first.engine_mut().next_process;
    assert!(used > 0);
    let last_of_first = ubos_dvm::versioning::process_id(used);
    assert!(last_of_first.starts_with("00000000-0000-4000-8000-"));
    drop(first);
    let mut second = Adapter::postgres_existing(&url, &tenant, &vae, &authority).expect("reopen");
    let mut third = Adapter::postgres_existing(&url, &tenant, &vae, &authority).expect("reopen");
    let (p2, p3) = (pid(&mut second), pid(&mut third));
    assert_ne!(p2, p3, "two sessions of a VAE have different epochs");
    for p in [&p2, &p3] {
        assert!(ubos_types::names::matches("uuid", p), "{p}");
        assert!(
            !p.starts_with("00000000-"),
            "{p} is above the first session"
        );
    }
    // a session keeps generating in its epoch: a commit and an execution advance it
    ok(&mut second, "set_now", json!({"now": NOW}));
    ok(&mut third, "set_now", json!({"now": NOW}));
    on(
        &mut second,
        "execute",
        json!({"target": uuid(COUNTER), "port": "add", "params": {"amount": 1}}),
    );
    let p2b = pid(&mut second);
    assert_ne!(p2, p2b);
    assert_eq!(p2[..8], p2b[..8], "the same epoch");
    // the work of both sessions is on the one VAE
    assert_eq!(count(&mut third), "1");
    // and the epoch grows with every reopen
    drop(second);
    drop(third);
    let mut fourth = Adapter::postgres_existing(&url, &tenant, &vae, &authority).expect("reopen");
    let p4 = pid(&mut fourth);
    assert!(p4[..8] > p3[..8] && p4[..8] > p2[..8], "{p4}");
}

/// FR-FLOW-062 (acceptance 1): a timer survives the restart of the node and fires at its
/// original due time. PostgreSQL only.
#[test]
fn a_timer_survives_a_reopen() {
    let Ok(url) = std::env::var("UBOS_TEST_DATABASE") else {
        eprintln!("UBOS_TEST_DATABASE not set: the reopen test needs PostgreSQL");
        return;
    };
    let (tenant, vae) = scope("a_timer_survives");
    let mut a = Adapter::postgres_scope(&url, &tenant, &vae).expect("postgres adapter");
    start(&mut a);
    let sc = a.engine_mut().store.scope().expect("scope");
    let (tenant, vae, authority) = (sc.tenant, sc.vae, sc.authority);
    let def = define(
        &mut a,
        66,
        "later",
        json!([var("amount", "integer"), var("total", "decimal")]),
        "sleep",
        json!({
            "sleep": {"type": "timer", "after": "PT1H", "next": "add"},
            "add": add_step("done"),
            "done": {"type": "end"}}),
    );
    let iid = uuid(107);
    on(
        &mut a,
        "start_workflow",
        json!({"definition": def, "instance_id": iid, "variables": {"amount": 2}}),
    );
    drop(a);
    let mut b = Adapter::postgres_existing(&url, &tenant, &vae, &authority).expect("reopen");
    b.engine_mut().now = "2026-03-13T09:59:59.999999Z".into();
    let early = ok(&mut b, "timers_run", json!({}));
    assert_eq!(early["fired"], json!([]));
    b.engine_mut().now = "2026-03-13T10:00:00.000000Z".into();
    let run = ok(&mut b, "timers_run", json!({}));
    assert_eq!(run["fired"].as_array().map(Vec::len), Some(1), "{run}");
    let body = instance(&mut b, &iid);
    assert_eq!(body["status"], "completed");
    assert_eq!(body["log"][0]["due"], "2026-03-13T10:00:00.000000Z");
    assert_eq!(count(&mut b), "2");
}

// ---- PH-3 step 4 (DEC-120): deferring actions and the instances of a deferred process ----

const GATE: u32 = 2;
const FREE: u32 = 3;

/// Two more counters and a governance sheet: every port of the counter `gate` needs one
/// approval, and so does every port of the counter `one` unless the process runs in the
/// role `operator`. The counter `free` needs none.
fn gated(a: &mut Adapter) {
    on(
        a,
        "commit",
        json!({"changes": [
            {"op": "create", "class": "Counter", "object_id": uuid(GATE), "slug": "c-2",
             "body": {"name": "gate", "count": "0"}},
            {"op": "create", "class": "Counter", "object_id": uuid(FREE), "slug": "c-3",
             "body": {"name": "free", "count": "0"}},
            {"op": "create", "class": "GovernanceSheet", "object_id": uuid(55),
             "slug": "sheet-55", "body": {"name": "t.s55", "description": "rules",
                "layer": "tenant", "source": concat!(
                    "Counter[this.name == \"gate\"] { approvals: 1; } ",
                    "Counter[this.name == \"one\"]:ctx(role != \"operator\") { approvals: 1; }")}}]}),
    );
}

fn count_of(a: &mut Adapter, n: u32) -> Value {
    on(a, "read", json!({"object_id": uuid(n)}))["body"]["count"].clone()
}

/// The pending changes of the branch that wait for a decision.
fn awaiting(a: &mut Adapter) -> Vec<Value> {
    ok(a, "pending_changes", json!({"state": "pending"}))["items"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

/// An action step with `defer: true` runs as a deferring request (as a step process of a
/// saga may, STD-TXN-080): a decision that requires an approval stores a pending change
/// (STD-TXN-060) and the step is done; the change is applied by the approval. Without
/// `defer` the same decision is the failure of the step. `defer` is a boolean.
#[test]
fn an_action_that_defers_stores_a_pending_change() {
    for (backend, mut a) in adapters("an_action_that_defers") {
        start(&mut a);
        gated(&mut a);
        let steps = |defer: Option<Value>| {
            let mut add = json!({"type": "action", "target": uuid(GATE), "port": "add",
                "params": {"amount": "params.amount"}, "result": "total", "next": "done"});
            if let Some(d) = defer {
                add["defer"] = d;
            }
            json!({"add": add, "done": {"type": "end"}})
        };
        let vars = json!([var("amount", "integer"), var("total", "decimal")]);
        let deferring = define(
            &mut a,
            80,
            "deferring",
            vars.clone(),
            "add",
            steps(Some(json!(true))),
        );
        let direct = define(&mut a, 81, "direct", vars.clone(), "add", steps(None));
        let unset = define(
            &mut a,
            82,
            "unset",
            vars.clone(),
            "add",
            steps(Some(json!(false))),
        );
        // the deferring action: the step is done, nothing is committed to its target, the
        // change waits for its approval
        let iid = uuid(180);
        let v = on(
            &mut a,
            "start_workflow",
            json!({"definition": deferring, "instance_id": iid, "variables": {"amount": 5},
                "process": {"initiator": ANN}}),
        );
        assert_eq!(v["status"], "completed", "{backend}: {v}");
        assert_eq!(v["variables"]["total"], "5", "{backend}: {v}");
        assert_eq!(
            count_of(&mut a, GATE),
            "0",
            "{backend}: nothing is committed"
        );
        let waiting = awaiting(&mut a);
        assert_eq!(waiting.len(), 1, "{backend}: {waiting:?}");
        let pc = waiting[0]["pending_change_id"].clone();
        assert_eq!(waiting[0]["initiator"], ANN, "{backend}: {waiting:?}");
        assert_eq!(waiting[0]["target_branch"], WORK, "{backend}");
        // the requester is not an approver of the own change; another principal is
        let e = fails(
            &mut a,
            "approve",
            json!({"pending_change_id": pc, "approver": ANN}),
        );
        assert_eq!(e.code, "IAM.DENIED", "{backend}: {e}");
        let done = ok(
            &mut a,
            "approve",
            json!({"pending_change_id": pc, "approver": BOB}),
        );
        assert_eq!(done["state"], "applied", "{backend}: {done}");
        assert_eq!(count_of(&mut a, GATE), "5", "{backend}");
        assert_eq!(instance(&mut a, &iid)["visits"]["add"], 1, "{backend}");
        // without `defer`, and with `defer: false`, the decision is the failure of the step
        for (n, def) in [(181, &direct), (182, &unset)] {
            let v = on(
                &mut a,
                "start_workflow",
                json!({"definition": def, "instance_id": uuid(n), "variables": {"amount": 5},
                    "process": {"initiator": ANN}}),
            );
            assert_eq!(
                v["error"]["code"], "RULE.DECISION_REQUIRES",
                "{backend}: {v}"
            );
            assert_eq!(v["status"], "failed", "{backend}: {v}");
        }
        assert!(awaiting(&mut a).is_empty(), "{backend}");
        assert_eq!(count_of(&mut a, GATE), "5", "{backend}");
        // `defer` is a boolean
        let e = fails(
            &mut a,
            "commit",
            json!({"branch": WORK, "changes": [{"op": "create", "class": "WorkflowDefinition",
                "object_id": uuid(83), "slug": "wrong", "body": {"name": "wrong",
                    "description": "wrong", "variables": vars, "start": "add",
                    "steps": steps(Some(json!("yes")))}}]}),
        );
        assert_eq!(e.code, "MODEL.INVALID_VALUE", "{backend}: {e}");
    }
}

/// STD-ISA-056: the instances a deferred process creates with `run.workflow` are created
/// by the commit that applies its pending change and run after it — not before, and not
/// when the change is rejected.
#[test]
fn the_instances_of_a_deferred_process_run_after_the_applying_commit() {
    for (backend, mut a) in adapters("the_instances_of_a_deferred") {
        start(&mut a);
        gated(&mut a);
        // the instance adds to the counter `free`
        let bump = define(
            &mut a,
            84,
            "bump",
            json!([var("amount", "integer"), var("total", "decimal")]),
            "add",
            json!({"add": {"type": "action", "target": uuid(FREE), "port": "add",
                    "params": {"amount": "params.amount"}, "result": "total", "next": "done"},
                "done": {"type": "end"}}),
        );
        let spawn = |a: &mut Adapter, n: u32| {
            ok(
                a,
                "execute",
                json!({"branch": WORK, "target": uuid(GATE), "port": "spawn", "defer": true,
                    "params": {"definition": bump, "instance": uuid(n)},
                    "process": {"initiator": ANN}}),
            )
        };
        let absent = |a: &mut Adapter, n: u32| {
            let e = fails(a, "read", json!({"branch": WORK, "object_id": uuid(n)}));
            assert_eq!(e.code, "IAM.NOT_FOUND", "{backend}: {e}");
        };
        let out = spawn(&mut a, 190);
        assert!(out.get("cseq").is_none(), "{backend}: {out}");
        let pc = out["pending"]["pending_change_id"].clone();
        assert!(pc.is_string(), "{backend}: {out}");
        // while the change waits there is no instance and nothing ran
        absent(&mut a, 190);
        assert_eq!(count_of(&mut a, GATE), "0", "{backend}");
        assert_eq!(count_of(&mut a, FREE), "0", "{backend}");
        let done = ok(
            &mut a,
            "approve",
            json!({"pending_change_id": pc, "approver": BOB}),
        );
        assert_eq!(done["state"], "applied", "{backend}: {done}");
        // the applying commit created the instance, and it ran to its end
        assert_eq!(count_of(&mut a, GATE), "1", "{backend}");
        let body = instance(&mut a, &uuid(190));
        assert_eq!(body["status"], "completed", "{backend}: {body}");
        assert_eq!(body["initiator"], ANN, "{backend}: {body}");
        assert_eq!(body["variables"]["total"], "3", "{backend}: {body}");
        assert_eq!(body["visits"]["add"], 1, "{backend}: {body}");
        assert_eq!(
            count_of(&mut a, FREE),
            "3",
            "{backend}: the action ran once"
        );
        assert!(timers(&mut a, &uuid(190)).is_empty(), "{backend}");
        // reading the applied change again runs nothing again
        ok(&mut a, "pending_change", json!({"pending_change_id": pc}));
        assert_eq!(count_of(&mut a, FREE), "3", "{backend}");
        // a rejected change leaves no instance
        let out = spawn(&mut a, 191);
        let pc = out["pending"]["pending_change_id"].clone();
        let no = ok(
            &mut a,
            "approve",
            json!({"pending_change_id": pc, "approver": BOB, "decision": "reject"}),
        );
        assert_eq!(no["state"], "rejected", "{backend}: {no}");
        absent(&mut a, 191);
        assert_eq!(count_of(&mut a, GATE), "1", "{backend}");
        assert_eq!(count_of(&mut a, FREE), "3", "{backend}");
    }
}

/// An instance created by `run.workflow` runs in the role and the kind of the principal
/// of the process that created it, as an instance of `start_workflow` does — whether the
/// process committed at once or its changes were applied from a pending change.
#[test]
fn an_instance_of_run_workflow_runs_in_the_role_of_its_creator() {
    for (backend, mut a) in adapters("an_instance_of_run_workflow") {
        start(&mut a);
        gated(&mut a);
        // the instance adds to the counter `one`: an approval is required of every role
        // but `operator`
        let bump = define(
            &mut a,
            85,
            "bump-one",
            json!([var("amount", "integer"), var("total", "decimal")]),
            "add",
            json!({"add": add_step("done"), "done": {"type": "end"}}),
        );
        let spawn = |a: &mut Adapter, target: u32, n: u32, role: Option<&str>| {
            let mut i = json!({"branch": WORK, "target": uuid(target), "port": "spawn",
                "params": {"definition": bump, "instance": uuid(n)},
                "process": {"initiator": ANN}, "ctx": {"principal_kind": "human"}});
            if let Some(r) = role {
                i["ctx"]["role"] = json!(r);
            }
            if target == GATE {
                i["defer"] = json!(true);
            }
            ok(a, "execute", i)
        };
        // a process that commits at once
        let out = spawn(&mut a, FREE, 195, Some("operator"));
        assert!(out["cseq"].is_u64(), "{backend}: {out}");
        let body = instance(&mut a, &uuid(195));
        assert_eq!(body["status"], "completed", "{backend}: {body}");
        assert_eq!(count(&mut a), "3", "{backend}");
        // in another role, and in none, the action of the instance needs the approval
        for (n, role) in [(196, Some("clerk")), (197, None)] {
            spawn(&mut a, FREE, n, role);
            let body = instance(&mut a, &uuid(n));
            assert_eq!(body["status"], "failed", "{backend}: {body}");
            assert_eq!(
                body["error"]["code"], "RULE.DECISION_REQUIRES",
                "{backend}: {body}"
            );
        }
        assert_eq!(count(&mut a), "3", "{backend}");
        // a deferred process: the role of the requester, not that of the approver
        for (n, role, status, total) in [
            (198, Some("operator"), "completed", "6"),
            (199, Some("clerk"), "failed", "6"),
        ] {
            let out = spawn(&mut a, GATE, n, role);
            let pc = out["pending"]["pending_change_id"].clone();
            let done = ok(
                &mut a,
                "approve",
                json!({"pending_change_id": pc, "approver": BOB, "roles": ["auditor"]}),
            );
            assert_eq!(done["state"], "applied", "{backend}: {done}");
            let body = instance(&mut a, &uuid(n));
            assert_eq!(body["status"], status, "{backend}: {n} {body}");
            assert_eq!(count(&mut a), total, "{backend}: {n}");
        }
    }
}

// ---- VER-FAULT-2103 (FR-FLOW-062): a crash with instances waiting and between steps ----

fn backends() -> Vec<&'static str> {
    if std::env::var("UBOS_TEST_DATABASE").is_ok() {
        vec!["memory", "postgres"]
    } else {
        eprintln!("UBOS_TEST_DATABASE not set: the fault test runs in memory only");
        vec!["memory"]
    }
}

/// The crash of the node: on PostgreSQL the engine and its connections are dropped and
/// another engine opens the VAE; in memory, where the store lives in the engine, the work
/// the node left undone is all there is to a crash. The engine that continues has the
/// clock `now`.
fn crash(backend: &str, mut a: Adapter, now: &str) -> Adapter {
    if backend == "postgres" {
        let url = std::env::var("UBOS_TEST_DATABASE").expect("UBOS_TEST_DATABASE");
        let sc = a.engine_mut().store.scope().expect("scope");
        drop(a);
        a = Adapter::postgres_existing(&url, &sc.tenant, &sc.vae, &sc.authority)
            .expect("another node");
    }
    a.engine_mut().now = now.into();
    a
}

/// Run the due work until nothing is due; the instances whose timers fired, in order.
fn run_due(a: &mut Adapter, holder: &str) -> Vec<String> {
    let mut fired = Vec::new();
    for _ in 0..20 {
        let r = ok(a, "timers_run", json!({"holder": holder}));
        assert_eq!(r["failed"], json!([]), "{r}");
        let now: Vec<String> = r["fired"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|f| f["instance"].as_str().map(str::to_string))
            .collect();
        if now.is_empty() {
            return fired;
        }
        fired.extend(now);
    }
    panic!("the due work did not end: {fired:?}");
}

/// VER-FAULT-2103 (FR-FLOW-062 acceptance 1): the node is killed while four instances are
/// in flight — one waits on a timer, one waits on a timer that the killed node had claimed
/// and not fired, one stands between two steps with the commit of its action made and the
/// commit of the instance not, and one waits for an event. After the reopen and a run of
/// the due work every instance continues from its state exactly once: each action added
/// its amount once, the claim of the killed node is fenced, the timers fire at their
/// original due time, and a second crash and run find nothing to do.
#[test]
fn fault_instances_in_flight_continue_once_after_a_crash() {
    for backend in backends() {
        let mut a = if backend == "postgres" {
            let url = std::env::var("UBOS_TEST_DATABASE").expect("UBOS_TEST_DATABASE");
            let (tenant, vae) = scope("fault_instances_in_flight");
            Adapter::postgres_scope(&url, &tenant, &vae).expect("postgres adapter")
        } else {
            Adapter::new().expect("memory adapter")
        };
        start(&mut a);
        let vars = json!([
            var("amount", "integer"),
            var("total", "decimal"),
            var("ref", "text"),
            var("go", "json")
        ]);
        let later = define(
            &mut a,
            70,
            "later",
            vars.clone(),
            "sleep",
            json!({
                "sleep": {"type": "timer", "after": "PT1H", "next": "add"},
                "add": add_step("done"),
                "done": {"type": "end"}}),
        );
        let wait = define(
            &mut a,
            71,
            "wait",
            vars,
            "wait",
            json!({
                "wait": {"type": "wait_event", "event_type": "Go",
                    "correlation": "params.ref", "result": "go", "next": "add"},
                "add": add_step("done"),
                "done": {"type": "end"}}),
        );
        let begin = |a: &mut Adapter, def: &str, n: u32, amount: u32| {
            let iid = uuid(n);
            on(
                a,
                "start_workflow",
                json!({"definition": def, "instance_id": iid,
                    "variables": {"amount": amount, "ref": format!("k-{n}")}}),
            );
            iid
        };
        // 1: waits on its timer. 2: waits on its timer, which the node claims at the due
        // time and does not fire. 3: between two steps. 4: waits for its event.
        let i1 = begin(&mut a, &later, 201, 1);
        let i3 = begin(&mut a, &wait, 203, 100);
        let i4 = begin(&mut a, &wait, 204, 1000);
        // instance 3 as a crash leaves it after the commit of its action and before the
        // commit of the instance: the token stands at the action and waits for nothing
        let mut body = instance(&mut a, &i3);
        body["tokens"][0] = json!({"id": "t1", "step": "add", "visit": 1, "attempt": 1,
            "forks": [], "seq": 2});
        body["visits"]["add"] = json!(1);
        body["seq"] = json!(2);
        a.engine_mut()
            .system_commit(&json!({"branch": WORK,
                "changes": [{"op": "update", "object_id": i3, "body": body}]}))
            .expect("the interrupted state");
        let initiator = body["initiator"].clone();
        on(
            &mut a,
            "execute",
            json!({"target": uuid(COUNTER), "port": "add", "params": {"amount": 100},
                "process": {"kind": "job", "initiator": initiator,
                    "idempotency_key": format!("workflow:{WORK}:{i3}:t1:add:1:1"),
                    "workflow": {"instance": i3, "step": "add", "visit": 1, "attempt": 1}}}),
        );
        assert_eq!(count(&mut a), "100", "{backend}");
        // instance 2 starts half an hour later; its timer is due at 10:30
        a.engine_mut().now = "2026-03-13T09:30:00.000000Z".into();
        let i2 = begin(&mut a, &later, 202, 10);
        assert_eq!(
            timers(&mut a, &i2)[0]["due_at"],
            "2026-03-13T10:30:00.000000Z",
            "{backend}"
        );

        // the first crash, before anything is due but the resumption of instance 3
        a = crash(backend, a, "2026-03-13T09:59:59.999999Z");
        assert_eq!(
            run_due(&mut a, "n2"),
            std::slice::from_ref(&i3),
            "{backend}"
        );
        assert_eq!(
            count(&mut a),
            "100",
            "{backend}: the action of instance 3 is not run again"
        );
        let b3 = instance(&mut a, &i3);
        assert_eq!(
            (&b3["status"], &b3["variables"]["total"]),
            (&json!("completed"), &json!("100")),
            "{backend}"
        );
        for (i, status) in [(&i1, "running"), (&i2, "running"), (&i4, "running")] {
            assert_eq!(instance(&mut a, i)["status"], status, "{backend}: {i}");
        }

        // at 10:30 the node claims both due timers under a lease and is killed after it
        // fired the timer of instance 1
        a.engine_mut().now = "2026-03-13T10:30:00.000000Z".into();
        let claimed = ok(
            &mut a,
            "timers_claim",
            json!({"holder": "n2", "lease_ms": 30000}),
        );
        let claimed = claimed["timers"].as_array().cloned().unwrap_or_default();
        assert_eq!(claimed.len(), 2, "{backend}: {claimed:?}");
        let of = |iid: &str| {
            claimed
                .iter()
                .find(|t| t["target"] == json!(iid))
                .cloned()
                .expect("a claimed timer")
        };
        let fired = ok(&mut a, "timer_fire", of(&i1));
        assert_eq!(fired["fired"], true, "{backend}: {fired}");
        assert_eq!(count(&mut a), "101", "{backend}");
        let stale = of(&i2);

        // the second crash: the lease of the killed node holds for 30 s
        a = crash(backend, a, "2026-03-13T10:30:10.000000Z");
        assert!(
            run_due(&mut a, "n3").is_empty(),
            "{backend}: the lease holds"
        );
        a.engine_mut().now = "2026-03-13T10:30:31.000000Z".into();
        assert_eq!(
            run_due(&mut a, "n3"),
            std::slice::from_ref(&i2),
            "{backend}"
        );
        assert_eq!(count(&mut a), "111", "{backend}: each action once");
        // the claim of the killed node is fenced
        let late = ok(&mut a, "timer_fire", stale);
        assert_eq!(late["fired"], false, "{backend}: {late}");
        assert_eq!(count(&mut a), "111", "{backend}");
        for (i, due, total) in [
            (&i1, "2026-03-13T10:00:00.000000Z", "101"),
            (&i2, "2026-03-13T10:30:00.000000Z", "111"),
        ] {
            let b = instance(&mut a, i);
            assert_eq!(b["status"], "completed", "{backend}: {b}");
            assert_eq!(b["log"][0]["due"], due, "{backend}: the original due time");
            assert_eq!(b["variables"]["total"], total, "{backend}");
            assert!(timers(&mut a, i).is_empty(), "{backend}");
        }

        // the third crash: the event of instance 4 arrives at the node that continues,
        // and arrives a second time
        a = crash(backend, a, "2026-03-13T11:00:00.000000Z");
        assert!(run_due(&mut a, "n4").is_empty(), "{backend}");
        assert_eq!(instance(&mut a, &i4)["status"], "running", "{backend}");
        let event = json!({"event_id": "go-1", "event_type": "Go", "key": "k-204",
            "payload": {"ok": true}});
        on(&mut a, "deliver_event", event.clone());
        run_due(&mut a, "n4");
        on(&mut a, "deliver_event", event);
        run_due(&mut a, "n4");
        let b4 = instance(&mut a, &i4);
        assert_eq!(b4["status"], "completed", "{backend}: {b4}");
        assert_eq!(count(&mut a), "1111", "{backend}: each action once");

        // a last crash finds nothing to do
        a = crash(backend, a, "2026-03-13T12:00:00.000000Z");
        assert!(run_due(&mut a, "n5").is_empty(), "{backend}");
        assert_eq!(count(&mut a), "1111", "{backend}");
    }
}

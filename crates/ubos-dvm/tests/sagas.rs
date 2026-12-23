//! Sagas in the kernel (PH-2 step 6c, DEC-105): the acceptance criteria of FR-TXN-061…064
//! and of DSN-DVM-564, -565 and DSN-NOD-230, and the findings S-1…S-6 of the saga model
//! as STD-TXN-081 states them — an outcome recorded once per `(saga, step, attempt,
//! phase)`, a timeout that fences its attempt, transitions on the head of the saga,
//! compensations that are retried. The conformance vectors of STD-TXN-080 and -081 cover
//! the clauses themselves.
//!
//! The classes of the tests are neutral: `Counter` is a plain definition class with the
//! ports `add`, `fail`, `noop` and `slow`.
//!
//! Every test runs on the in-memory store and, when `UBOS_TEST_DATABASE` names a
//! PostgreSQL connection string, on PostgreSQL as well (each test in its own VAE scope).
//! The tests with two engines over one VAE need PostgreSQL.

use serde_json::{Value, json};
use ubos_dvm::Adapter;
use ubos_types::BpaError;

const NOW: &str = "2026-03-13T09:00:00.000000Z";
const AFTER_5M: &str = "2026-03-13T09:05:00.000000Z";
const AFTER_1M: &str = "2026-03-13T09:01:00.000000Z";
const TIMED_OUT: &str = "FLOW.STEP_TIMED_OUT";
const FAILED: &str = "RULE.INVARIANT_VIOLATED";

const ANN: &str = "did:ubos:acme:01900000-0000-7000-8000-000000000021";

fn scope(test: &str) -> (String, String) {
    let n = test
        .bytes()
        .fold(23u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b)));
    (
        format!("01890a5d-5a00-7000-8000-{:012x}", n),
        format!("01890a5d-5a00-7001-8000-{:012x}", n),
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
    format!("01890a5d-ac9e-7{:03x}-8000-{:012x}", n & 0xfff, n)
}

const C1: u32 = 1;
const C2: u32 = 2;
/// The branch the sagas of the tests run on: a development branch, where logic runs
/// without the verification gate of a protected branch.
const WORK: &str = "feature/work";

/// A started adapter with the class `Counter`, its logic and two counters at 0.
fn start(a: &mut Adapter) {
    ok(a, "reset", json!({}));
    ok(a, "set_now", json!({"now": NOW}));
    let f = |n: &str, t: &str| json!({"name": n, "type": t, "label": n, "description": n});
    let port = |n: &str, params: Value| {
        json!({"name": n, "description": n, "impl": format!("t.sg#{n}"), "kind": "command",
            "params": params, "permission": n})
    };
    let amount = json!([{"name": "amount", "label": "amount", "description": "amount",
        "type": "decimal", "required": true}]);
    ok(
        a,
        "load_genesis",
        json!({"classes": [{"name": "Counter", "label": "Counter", "description": "Counter",
            "namespace": "t.work", "parent": "DataObject", "kind": "definition",
            "schema_version": 1, "fields": [f("name", "text"), f("count", "decimal")],
            "ports": [port("add", amount.clone()), port("slow", amount),
                port("fail", json!([])), port("noop", json!([]))]}]}),
    );
    ok(a, "create_branch", json!({"name": WORK, "from": "main"}));
    let add = json!([
        {"do": "read.get", "args": {"target": "self_id"}},
        {"do": "commit.update", "args": {"target": "self_id",
            "set": {"count": "this.count + params.amount"}}},
        {"return": "this.count + params.amount"}]);
    // `slow` reads before it writes, so that its process is in flight for a while
    let mut slow = vec![json!({"repeat": "300", "body": [
        {"do": "read.get", "args": {"target": "self_id"}}]})];
    slow.extend(add.as_array().cloned().unwrap_or_default());
    ok(
        a,
        "commit",
        json!({"branch": WORK, "changes": [
            {"op": "create", "class": "Logic", "object_id": uuid(50), "slug": "t-sg",
             "body": {"abi": "1.0", "capabilities": ["commit", "read", "run", "emit"],
                "exports": ["add", "slow", "fail", "noop"], "name": "t.sg",
                "profile": "standard", "state": "committed", "tier": "host",
                "source": {"functions": {
                    "add": {"params": ["amount"], "body": add},
                    "slow": {"params": ["amount"], "body": slow},
                    "fail": {"params": [], "body": [{"fail": FAILED}]},
                    "noop": {"params": [], "body": [{"return": "1"}]}}}}},
            {"op": "create", "class": "Counter", "object_id": uuid(C1), "slug": "c-1",
             "body": {"name": "one", "count": "0"}},
            {"op": "create", "class": "Counter", "object_id": uuid(C2), "slug": "c-2",
             "body": {"name": "two", "count": "0"}}]}),
    );
}

fn target(a: &mut Adapter, n: u32) -> String {
    format!("ubos://{}/Counter/c-{n}", a.engine_mut().store.authority())
}

/// A call of a port of counter `n`.
fn call(a: &mut Adapter, n: u32, port: &str, amount: Option<i64>) -> Value {
    let params = match amount {
        Some(x) => json!({"amount": x}),
        None => json!({}),
    };
    json!({"target": target(a, n), "port": port, "params": params})
}

/// A step that adds `amount` to counter `n` and takes it back as its compensation.
fn add_step(a: &mut Adapter, name: &str, n: u32, amount: i64) -> Value {
    json!({"name": name, "process": call(a, n, "add", Some(amount)),
        "compensation": call(a, n, "add", Some(-amount))})
}

fn fail_step(a: &mut Adapter, name: &str) -> Value {
    json!({"name": name, "process": call(a, C1, "fail", None)})
}

/// Commit a saga; returns its identifier and the result of the commit.
fn saga_with(a: &mut Adapter, n: u32, steps: Value, extra: Value) -> (String, Value) {
    let id = uuid(n);
    let mut body = json!({"name": format!("saga-{n}"), "steps": steps});
    for (k, v) in extra.as_object().into_iter().flatten() {
        body[k] = v.clone();
    }
    let r = ok(
        a,
        "commit",
        json!({"branch": WORK, "changes": [{"op": "create", "class": "Saga",
            "object_id": id, "slug": format!("saga-{n}"), "body": body}]}),
    );
    (id, r)
}

fn saga(a: &mut Adapter, n: u32, steps: Value, extra: Value) -> String {
    saga_with(a, n, steps, extra).0
}

/// An operation on the branch of the tests.
fn on(a: &mut Adapter, op: &str, mut input: Value) -> Value {
    input["branch"] = json!(WORK);
    ok(a, op, input)
}

fn run(a: &mut Adapter, sid: &str) -> Value {
    on(a, "run_saga", json!({"saga": sid}))
}

fn run_until(a: &mut Adapter, sid: &str, commits: u64) -> Value {
    let r = on(
        a,
        "run_saga",
        json!({"saga": sid, "interrupt_after": commits}),
    );
    assert_eq!(r["status"], "interrupted", "{r}");
    r
}

fn count(a: &mut Adapter, n: u32) -> Value {
    on(a, "read", json!({"object_id": uuid(n)}))["body"]["count"].clone()
}

fn body(a: &mut Adapter, sid: &str) -> Value {
    on(a, "read", json!({"object_id": sid}))["body"].clone()
}

/// The recorded outcomes of a saga as `step/attempt/phase/outcome[/code]`.
fn outcomes(r: &Value) -> Vec<String> {
    r["outcomes"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|o| {
            let mut t = format!(
                "{}/{}/{}/{}",
                o["step"].as_str().unwrap_or_default(),
                o["attempt"],
                o["phase"].as_str().unwrap_or_default(),
                o["outcome"].as_str().unwrap_or_default()
            );
            if let Some(c) = o["code"].as_str() {
                t.push('/');
                t.push_str(c);
            }
            t
        })
        .collect()
}

fn timers(a: &mut Adapter, sid: &str) -> Vec<Value> {
    a.engine_mut().store.work_timers(sid).expect("timers")
}

/// A late or repeated invocation of a step process under its key.
fn invoke(a: &mut Adapter, sid: &str, step: &str, attempt: u64, phase: &str, c: Value) -> Value {
    let mut i = c;
    i["process"] = json!({"kind": "job", "saga": sid,
        "saga_step": {"step": step, "attempt": attempt, "phase": phase}});
    on(a, "execute", i)
}

// ---- FR-TXN-061, -062; DSN-DVM-564 ----

#[test]
fn a_saga_runs_each_step_as_its_own_commit_and_resumes_after_a_crash() {
    for (backend, mut a) in adapters("a_saga_runs_each_step") {
        start(&mut a);
        let steps = json!([
            add_step(&mut a, "s1", C1, 1),
            add_step(&mut a, "s2", C1, 10),
            add_step(&mut a, "s3", C1, 100),
            add_step(&mut a, "s4", C1, 1000)
        ]);
        let sid = saga(&mut a, 100, steps, json!({}));
        assert!(timers(&mut a, &sid).is_empty(), "{backend}: not started");
        // pending → running, then per step: current, the process, completed. A crash
        // after the process of step 2 committed, before the saga recorded it
        run_until(&mut a, &sid, 1 + 3 + 2);
        assert_eq!(count(&mut a, C1), "11", "{backend}");
        let b = body(&mut a, &sid);
        assert_eq!(b["status"], "running", "{backend}");
        assert_eq!(b["completed"], json!(["s1"]), "{backend}");
        assert_eq!(
            b["current"],
            json!({"step": "s2", "attempt": 1, "phase": "forward"}),
            "{backend}"
        );
        // FR-TXN-061: on restart step 3 runs next; nothing is repeated, nothing skipped
        let r = run(&mut a, &sid);
        assert_eq!(r["status"], "completed", "{backend}: {r}");
        assert_eq!(r["completed"], json!(["s1", "s2", "s3", "s4"]), "{backend}");
        assert_eq!(count(&mut a, C1), "1111", "{backend}");
        assert_eq!(
            outcomes(&r),
            [
                "s1/1/forward/ok",
                "s2/1/forward/ok",
                "s3/1/forward/ok",
                "s4/1/forward/ok"
            ],
            "{backend}"
        );
        // 1 + 4 × 3 + 1 commits in all; 6 were made before the crash
        assert_eq!(r["commits"], 8, "{backend}");
        assert!(timers(&mut a, &sid).is_empty(), "{backend}: ended");
        // FR-TXN-062: every outcome names its process and, when it committed, its commit
        let info = on(&mut a, "saga", json!({"saga": sid}));
        let records = info["records"].as_array().cloned().unwrap_or_default();
        assert_eq!(records.len(), 4, "{backend}");
        let mut last = 0;
        for rec in &records {
            assert!(rec["process_id"].is_string(), "{backend}: {rec}");
            // the commits of the steps are three apart on the branch
            let cseq = rec["cseq"].as_u64().unwrap_or(0);
            assert!(last == 0 || cseq == last + 3, "{backend}: {rec}");
            last = cseq;
        }
        // an ended saga is returned as it is
        let again = run(&mut a, &sid);
        assert_eq!(
            (&again["status"], &again["commits"]),
            (&json!("completed"), &json!(0))
        );
    }
}

#[test]
fn a_failed_step_compensates_the_completed_steps_in_reverse_order() {
    for (backend, mut a) in adapters("a_failed_step_compensates") {
        start(&mut a);
        let steps = json!([
            add_step(&mut a, "s1", C1, 1),
            add_step(&mut a, "s2", C2, 10),
            fail_step(&mut a, "s3")
        ]);
        let sid = saga(&mut a, 101, steps, json!({}));
        let r = run(&mut a, &sid);
        assert_eq!(r["status"], "compensated", "{backend}: {r}");
        assert_eq!(r["compensated"], json!(["s2", "s1"]), "{backend}");
        assert_eq!(
            r["error"],
            json!({"step": "s3", "code": FAILED}),
            "{backend}"
        );
        assert_eq!(
            outcomes(&r),
            [
                "s1/1/forward/ok",
                "s2/1/forward/ok",
                format!("s3/1/forward/error/{FAILED}").as_str(),
                "s2/1/compensate/ok",
                "s1/1/compensate/ok"
            ],
            "{backend}"
        );
        assert_eq!(
            (count(&mut a, C1), count(&mut a, C2)),
            (json!("0"), json!("0"))
        );
        // the failed attempt is final: its key answers, the process is not run again
        let c = call(&mut a, C1, "add", Some(5));
        let late = invoke(&mut a, &sid, "s3", 1, "forward", c);
        assert_eq!(
            late,
            json!({"result": null, "attempts": 0,
                "saga_outcome": {"outcome": "error", "code": FAILED}}),
            "{backend}"
        );
        assert_eq!(count(&mut a, C1), "0", "{backend}");
    }
}

#[test]
fn the_state_of_a_saga_is_written_by_its_execution_only() {
    for (backend, mut a) in adapters("the_state_of_a_saga") {
        start(&mut a);
        let steps = json!([add_step(&mut a, "s1", C1, 1)]);
        let e = fails(
            &mut a,
            "commit",
            json!({"branch": WORK, "changes": [{"op": "create", "class": "Saga",
                "object_id": uuid(109), "slug": "direct",
                "body": {"name": "direct", "steps": steps, "status": "completed"}}]}),
        );
        assert_eq!(e.code, "FLOW.STATE_DIRECT_WRITE", "{backend}");
        let (sid, r) = saga_with(&mut a, 110, steps, json!({}));
        let head = r["versions"][&sid].clone();
        let e = fails(
            &mut a,
            "commit",
            json!({"branch": WORK, "changes": [{"op": "update", "object_id": sid,
                "base": head, "body": {"completed": ["s1"]}}]}),
        );
        assert_eq!(e.code, "FLOW.STATE_DIRECT_WRITE", "{backend}");
        // a caller cannot state the outcome a commit records
        let e = on(
            &mut a,
            "commit",
            json!({"process": {"saga": sid, "saga_step": {"step": "s1", "attempt": 1,
                    "phase": "forward"},
                "saga_outcome": {"branch": WORK, "saga": sid, "step": "s1", "attempt": 1,
                    "phase": "forward", "outcome": "ok"}},
                "changes": [{"op": "update", "object_id": sid, "base": head,
                    "body": {"name": "renamed"}}]}),
        );
        assert!(e["cseq"].is_u64(), "{backend}");
        let r = run(&mut a, &sid);
        assert_eq!(outcomes(&r), ["s1/1/forward/ok"], "{backend}");
        assert_eq!(count(&mut a, C1), "1", "{backend}: the step ran");
    }
}

#[test]
fn a_step_without_a_compensation_followed_by_another_step_is_a_warning() {
    for (backend, mut a) in adapters("a_step_without_a_compensation") {
        start(&mut a);
        let bare = json!({"name": "mark", "process": call(&mut a, C1, "add", Some(1))});
        let steps = json!([bare, add_step(&mut a, "s2", C1, 1)]);
        let (_, r) = saga_with(&mut a, 111, steps.clone(), json!({}));
        assert_eq!(
            r["warnings"][0]["code"], "MODEL.DECLARATION_INCOMPLETE",
            "{backend}: {r}"
        );
        assert_eq!(r["warnings"][0]["name"], "mark", "{backend}");
        assert_eq!(r["warnings"][0]["severity"], "warning", "{backend}");
        // under forward recovery nothing is compensated, and nothing is reported
        let (_, r) = saga_with(&mut a, 112, steps, json!({"recovery": "forward"}));
        assert!(r.get("warnings").is_none(), "{backend}: {r}");
    }
}

// ---- STD-TXN-081: outcomes, timeouts, fences ----

#[test]
fn a_process_without_a_change_records_its_outcome_alone() {
    for (backend, mut a) in adapters("a_process_without_a_change") {
        start(&mut a);
        let steps = json!([
            {"name": "look", "process": call(&mut a, C1, "noop", None)},
            add_step(&mut a, "s2", C1, 2)
        ]);
        let sid = saga(&mut a, 120, steps, json!({"recovery": "forward"}));
        let r = run(&mut a, &sid);
        assert_eq!(r["status"], "completed", "{backend}: {r}");
        assert_eq!(outcomes(&r), ["look/1/forward/ok", "s2/1/forward/ok"]);
        // the process of `look` made no commit: 1 + 2 + 3 + 1
        assert_eq!(r["commits"], 7, "{backend}");
        let info = on(&mut a, "saga", json!({"saga": sid}));
        assert!(info["records"][0].get("cseq").is_none(), "{backend}");
        assert!(info["records"][1]["cseq"].is_u64(), "{backend}");
    }
}

#[test]
fn a_timeout_is_recorded_first_and_fences_the_late_step_process() {
    for (backend, mut a) in adapters("a_timeout_is_recorded_first") {
        start(&mut a);
        let mut slow = add_step(&mut a, "s2", C2, 10);
        slow["timeout"] = json!("PT5M");
        let steps = json!([add_step(&mut a, "s1", C1, 1), slow]);
        let sid = saga(&mut a, 130, steps, json!({}));
        // crash when attempt 1 of s2 is the current one: its process never answers
        run_until(&mut a, &sid, 5);
        let rows = timers(&mut a, &sid);
        let due: Vec<(u64, String)> = rows
            .iter()
            .map(|t| {
                (
                    t["step"].as_u64().unwrap_or(9),
                    t["due_at"].as_str().unwrap_or_default().to_string(),
                )
            })
            .collect();
        assert!(
            due.contains(&(1, AFTER_5M.to_string())),
            "{backend}: the timeout runs from the commit that made the attempt current: {due:?}"
        );
        assert!(
            due.contains(&(0, "2026-03-13T09:00:30.000000Z".to_string())),
            "{backend}: the resume timer: {due:?}"
        );
        // before the timeout the listing shows a running saga that is not stuck
        let listed = on(&mut a, "sagas", json!({"status": "running"}));
        assert_eq!(listed["sagas"][0]["saga_id"], json!(sid), "{backend}");
        assert_eq!(listed["sagas"][0]["stuck"], false, "{backend}");
        ok(&mut a, "set_now", json!({"now": AFTER_5M}));
        let stuck = on(&mut a, "sagas", json!({"stuck": true}));
        assert_eq!(
            stuck["sagas"][0]["current"]["step"], "s2",
            "{backend}: {stuck}"
        );
        // the timer job fires the timeout: `timed_out` is recorded under the key, then
        // the saga acts — backward recovery compensates s1
        let fired = ok(&mut a, "timers_run", json!({"holder": "n1"}));
        assert_eq!(fired["fired"][0]["kind"], "saga", "{backend}: {fired}");
        let r = run(&mut a, &sid);
        assert_eq!(
            r["commits"], 0,
            "{backend}: the timer job finished the saga"
        );
        assert_eq!(r["status"], "compensated", "{backend}: {r}");
        assert_eq!(
            r["error"],
            json!({"step": "s2", "code": TIMED_OUT}),
            "{backend}"
        );
        assert_eq!(
            outcomes(&r),
            [
                "s1/1/forward/ok",
                format!("s2/1/forward/timed_out/{TIMED_OUT}").as_str(),
                "s1/1/compensate/ok"
            ],
            "{backend}"
        );
        // S-1: the step process answers after all — its key is taken, it does nothing
        let c = call(&mut a, C2, "add", Some(10));
        let late = invoke(&mut a, &sid, "s2", 1, "forward", c);
        assert_eq!(
            late["saga_outcome"],
            json!({"outcome": "timed_out", "code": TIMED_OUT}),
            "{backend}"
        );
        assert_eq!(late["attempts"], 0, "{backend}");
        assert_eq!(
            (count(&mut a, C1), count(&mut a, C2)),
            (json!("0"), json!("0"))
        );
        assert!(timers(&mut a, &sid).is_empty(), "{backend}");
        assert_eq!(
            on(&mut a, "sagas", json!({"stuck": true}))["sagas"],
            json!([]),
            "{backend}"
        );
    }
}

#[test]
fn a_timeout_after_the_step_committed_is_void() {
    for (backend, mut a) in adapters("a_timeout_after_the_step") {
        start(&mut a);
        let mut s2 = add_step(&mut a, "s2", C2, 10);
        s2["timeout"] = json!("PT5M");
        let steps = json!([add_step(&mut a, "s1", C1, 1), s2]);
        let sid = saga(&mut a, 131, steps, json!({}));
        // crash after the process of s2 committed with its outcome
        run_until(&mut a, &sid, 6);
        assert_eq!(count(&mut a, C2), "10", "{backend}");
        ok(&mut a, "set_now", json!({"now": AFTER_5M}));
        let fired = ok(&mut a, "timers_run", json!({}));
        assert_eq!(fired["fired"][0]["kind"], "saga", "{backend}: {fired}");
        let r = run(&mut a, &sid);
        assert_eq!(r["status"], "completed", "{backend}: {r}");
        assert_eq!(
            outcomes(&r),
            ["s1/1/forward/ok", "s2/1/forward/ok"],
            "{backend}"
        );
        assert_eq!(count(&mut a, C2), "10", "{backend}: once");
    }
}

#[test]
fn a_step_that_declares_escalation_ends_the_saga_escalated_and_is_resolved() {
    for (backend, mut a) in adapters("a_step_that_declares_escalation") {
        start(&mut a);
        let mut s2 = add_step(&mut a, "s2", C2, 10);
        s2["timeout"] = json!("PT1M");
        s2["on_timeout"] = json!("escalate");
        let steps = json!([
            add_step(&mut a, "s1", C1, 1),
            s2,
            add_step(&mut a, "s3", C1, 100)
        ]);
        let sid = saga(&mut a, 132, steps, json!({}));
        run_until(&mut a, &sid, 5);
        ok(&mut a, "set_now", json!({"now": AFTER_1M}));
        let r = run(&mut a, &sid);
        assert_eq!(r["status"], "escalated", "{backend}: {r}");
        assert_eq!(
            r["compensated"],
            json!([]),
            "{backend}: nothing is compensated"
        );
        assert_eq!(count(&mut a, C1), "1", "{backend}");
        // FR-TXN-064: the saga is listed as stuck, by state and by failing step
        let listed = on(
            &mut a,
            "sagas",
            json!({"status": "escalated", "step": "s2"}),
        );
        assert_eq!(
            listed["sagas"][0]["saga_id"],
            json!(sid),
            "{backend}: {listed}"
        );
        assert_eq!(listed["sagas"][0]["stuck"], true, "{backend}");
        assert_eq!(listed["sagas"][0]["error"]["code"], TIMED_OUT, "{backend}");
        assert_eq!(
            on(&mut a, "sagas", json!({"step": "s1"}))["sagas"],
            json!([]),
            "{backend}"
        );
        // a resolution states its reason
        let e = fails(
            &mut a,
            "saga_resolve",
            json!({"branch": WORK, "saga": sid, "action": "retry"}),
        );
        assert_eq!(e.code, "MODEL.DECLARATION_INCOMPLETE", "{backend}");
        // an authorised user retries the step: a new attempt linked to the saga
        let res = on(
            &mut a,
            "saga_resolve",
            json!({"saga": sid, "action": "retry", "reason": "the bank answered",
                "principal": ANN}),
        );
        assert_eq!(res["status"], "running", "{backend}: {res}");
        let b = body(&mut a, &sid);
        assert_eq!(
            b["current"],
            json!({"step": "s2", "attempt": 2, "phase": "forward"}),
            "{backend}"
        );
        let entry = b["log"]
            .as_array()
            .and_then(|l| l.last())
            .cloned()
            .unwrap_or_default();
        assert_eq!(
            (&entry["action"], &entry["principal"], &entry["reason"]),
            (&json!("retry"), &json!(ANN), &json!("the bank answered")),
            "{backend}"
        );
        let r = run(&mut a, &sid);
        assert_eq!(r["status"], "completed", "{backend}: {r}");
        assert_eq!(
            outcomes(&r),
            [
                "s1/1/forward/ok",
                format!("s2/1/forward/timed_out/{TIMED_OUT}").as_str(),
                "s2/2/forward/ok",
                "s3/1/forward/ok"
            ],
            "{backend}"
        );
        assert_eq!(
            (count(&mut a, C1), count(&mut a, C2)),
            (json!("101"), json!("10"))
        );
        // a saga that ended well is not resolved
        let e = fails(
            &mut a,
            "saga_resolve",
            json!({"branch": WORK, "saga": sid, "action": "skip", "reason": "x"}),
        );
        assert_eq!(e.code, "FLOW.TRANSITION_NOT_ALLOWED", "{backend}");
    }
}

#[test]
fn a_failed_saga_is_skipped_or_cancelled_by_a_resolution() {
    for (backend, mut a) in adapters("a_failed_saga_is_skipped") {
        start(&mut a);
        // forward recovery: the step fails for the last time, the saga ends failed
        let steps = json!([
            add_step(&mut a, "s1", C1, 1),
            fail_step(&mut a, "s2"),
            add_step(&mut a, "s3", C1, 100)
        ]);
        let sid = saga(
            &mut a,
            133,
            steps.clone(),
            json!({"recovery": "forward", "max_attempts": 2}),
        );
        let r = run(&mut a, &sid);
        assert_eq!(r["status"], "failed", "{backend}: {r}");
        assert_eq!(
            r["error"],
            json!({"step": "s2", "code": FAILED, "attempts": 2})
        );
        let res = on(
            &mut a,
            "saga_resolve",
            json!({"saga": sid, "action": "skip", "reason": "done by hand"}),
        );
        assert_eq!(res["completed"], json!(["s1", "s2"]), "{backend}: {res}");
        let r = run(&mut a, &sid);
        assert_eq!(r["status"], "completed", "{backend}: {r}");
        assert_eq!(count(&mut a, C1), "101", "{backend}");
        // cancel: the step is given up and the completed steps are compensated
        let sid = saga(&mut a, 134, steps, json!({"recovery": "forward"}));
        assert_eq!(run(&mut a, &sid)["status"], "failed", "{backend}");
        on(
            &mut a,
            "saga_resolve",
            json!({"saga": sid, "action": "cancel", "reason": "not wanted"}),
        );
        let r = run(&mut a, &sid);
        assert_eq!(r["status"], "compensated", "{backend}: {r}");
        assert_eq!(r["compensated"], json!(["s1"]), "{backend}");
        assert_eq!(
            count(&mut a, C1),
            "101",
            "{backend}: s1 of the second saga taken back"
        );
    }
}

#[test]
fn a_compensation_is_retried_and_its_last_failure_ends_the_saga_failed() {
    for (backend, mut a) in adapters("a_compensation_is_retried") {
        start(&mut a);
        // the compensation of s1 fails every time
        let s1 = json!({"name": "s1", "process": call(&mut a, C1, "add", Some(1)),
            "compensation": call(&mut a, C1, "fail", None), "timeout": "PT5M"});
        let steps = json!([s1, fail_step(&mut a, "s2")]);
        let sid = saga(&mut a, 140, steps, json!({"max_attempts": 3}));
        let r = run(&mut a, &sid);
        assert_eq!(r["status"], "failed", "{backend}: {r}");
        assert_eq!(
            r["error"],
            json!({"step": "s2", "code": FAILED,
                "compensation": {"step": "s1", "code": FAILED, "attempts": 3}}),
            "{backend}"
        );
        assert_eq!(
            outcomes(&r)[2..],
            [
                format!("s1/1/compensate/error/{FAILED}"),
                format!("s1/2/compensate/error/{FAILED}"),
                format!("s1/3/compensate/error/{FAILED}")
            ],
            "{backend}"
        );
        // S-6: the timeout of the step holds for each attempt of its compensation
        let s1 = json!({"name": "s1", "process": call(&mut a, C2, "add", Some(1)),
            "compensation": call(&mut a, C2, "add", Some(-1)), "timeout": "PT5M"});
        let steps = json!([s1, fail_step(&mut a, "s2")]);
        let sid = saga(&mut a, 141, steps, json!({"max_attempts": 2}));
        // … compensating, attempt 1 of the compensation of s1 is the current one
        run_until(&mut a, &sid, 7);
        assert_eq!(
            body(&mut a, &sid)["current"],
            json!({"step": "s1", "attempt": 1, "phase": "compensate"}),
            "{backend}"
        );
        ok(&mut a, "set_now", json!({"now": AFTER_5M}));
        let r = run(&mut a, &sid);
        assert_eq!(r["status"], "compensated", "{backend}: {r}");
        assert_eq!(
            outcomes(&r)[2..],
            [
                format!("s1/1/compensate/timed_out/{TIMED_OUT}"),
                "s1/2/compensate/ok".to_string()
            ],
            "{backend}"
        );
        // the compensation that timed out is fenced: it takes nothing back a second time
        let c = call(&mut a, C2, "add", Some(-1));
        let late = invoke(&mut a, &sid, "s1", 1, "compensate", c);
        assert_eq!(late["saga_outcome"]["outcome"], "timed_out", "{backend}");
        assert_eq!(count(&mut a, C2), "0", "{backend}");
        // a failed compensation is retried by a resolution as a new attempt
        let res = on(
            &mut a,
            "saga_resolve",
            json!({"saga": uuid(140), "action": "skip", "reason": "refunded by hand"}),
        );
        assert_eq!(res["status"], "compensating", "{backend}: {res}");
        let r = run(&mut a, &uuid(140));
        assert_eq!(r["status"], "compensated", "{backend}: {r}");
        assert_eq!(
            r["error"],
            json!({"step": "s2", "code": FAILED}),
            "{backend}"
        );
    }
}

// ---- DSN-NOD-230: resumption by the timer job ----

#[test]
fn the_timer_job_resumes_a_saga_whose_execution_stopped() {
    for (backend, mut a) in adapters("the_timer_job_resumes") {
        start(&mut a);
        let steps = json!([
            add_step(&mut a, "s1", C1, 1),
            add_step(&mut a, "s2", C1, 10)
        ]);
        let sid = saga(&mut a, 150, steps, json!({}));
        run_until(&mut a, &sid, 3);
        // within the resume interval nothing is due
        let none = ok(&mut a, "timers_claim", json!({"holder": "n2"}));
        assert_eq!(none["timers"], json!([]), "{backend}");
        a.engine_mut().now = "2026-03-13T09:00:30.000000Z".into();
        // a scheduler claims the resume timer under a lease; a second one gets nothing
        let c1 = ok(
            &mut a,
            "timers_claim",
            json!({"holder": "n2", "lease_ms": 30000}),
        );
        assert_eq!(c1["timers"][0]["target"], json!(sid), "{backend}: {c1}");
        assert_eq!(c1["timers"][0]["step"], 0, "{backend}");
        let c2 = ok(&mut a, "timers_claim", json!({"holder": "n3"}));
        assert_eq!(c2["timers"], json!([]), "{backend}");
        let fired = ok(&mut a, "timer_fire", c1["timers"][0].clone());
        assert_eq!(
            (&fired["fired"], &fired["kind"]),
            (&json!(true), &json!("saga"))
        );
        let r = run(&mut a, &sid);
        assert_eq!(
            (&r["status"], &r["commits"]),
            (&json!("completed"), &json!(0))
        );
        assert_eq!(count(&mut a, C1), "11", "{backend}: each step once");
        assert!(timers(&mut a, &sid).is_empty(), "{backend}");
    }
}

/// DSN-NOD-230 (finding K11-10 of PH-2 step 7): a saga that waits for the pending change
/// of its current attempt keeps no resume timer that is due; the end of the pending
/// change makes the timer due, and the timer job continues the saga.
#[test]
fn a_waiting_saga_has_no_due_resume_timer_and_is_woken_by_its_pending_change() {
    const ALICE: &str = "did:ubos:acme:01900000-0000-7000-8000-000000000020";
    const BOB: &str = "did:ubos:acme:01900000-0000-7000-8000-000000000021";
    for (backend, mut a) in adapters("a_waiting_saga_has_no_due") {
        start(&mut a);
        // every port of a counter needs one approval
        on(
            &mut a,
            "commit",
            json!({"changes": [{"op": "create", "object_id": uuid(60),
                "class": "GovernanceSheet", "slug": "sheet-60",
                "body": {"name": "t.s60", "description": "rules", "layer": "tenant",
                    "source": "Counter { approvals: 1; }"}}]}),
        );
        let deferred = |a: &mut Adapter, amount: i64| {
            let mut c = call(a, C1, "add", Some(amount));
            c["defer"] = json!(true);
            json!([{"name": "s1", "process": c}])
        };
        let resume = |a: &mut Adapter, sid: &str| {
            timers(a, sid)
                .into_iter()
                .find(|t| t["step"] == 0)
                .map(|t| t["due_at"].clone())
        };
        let claimed = |a: &mut Adapter, sid: &str| {
            ok(a, "timers_claim", json!({"holder": "n2", "lease_ms": 1}))["timers"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|t| t["target"] == json!(sid))
                .count()
        };
        for (n, approved) in [(160, true), (161, false)] {
            a.engine_mut().now = NOW.into();
            let steps = deferred(&mut a, 5);
            let sid = saga(&mut a, n, steps, json!({}));
            let r = on(
                &mut a,
                "run_saga",
                json!({"saga": sid, "process": {"initiator": ALICE}}),
            );
            assert_eq!(r["status"], "running", "{backend}: {r}");
            let pc = r["waiting"]["pending_change_id"].clone();
            assert!(pc.is_string(), "{backend}: {r}");
            let expires =
                ok(&mut a, "pending_change", json!({"pending_change_id": pc}))["expires_at"]
                    .clone();
            // the resume timer stands at the expiry of the pending change
            assert_eq!(resume(&mut a, &sid), Some(expires), "{backend}");
            // long after the resume interval the timer job finds nothing to claim, run
            // after run
            a.engine_mut().now = "2026-03-13T10:00:00.000000Z".into();
            for _ in 0..3 {
                assert_eq!(claimed(&mut a, &sid), 0, "{backend}");
                let run = ok(&mut a, "timers_run", json!({}));
                assert_eq!(run["fired"], json!([]), "{backend}: {run}");
            }
            assert_eq!(body(&mut a, &sid)["status"], "running", "{backend}");
            // the end of the pending change makes the resume timer due at once
            let decision = if approved { "approve" } else { "reject" };
            ok(
                &mut a,
                "approve",
                json!({"pending_change_id": pc, "approver": BOB, "decision": decision}),
            );
            assert_eq!(
                resume(&mut a, &sid),
                Some(json!("2026-03-13T10:00:00.000000Z")),
                "{backend}"
            );
            let run = ok(&mut a, "timers_run", json!({}));
            assert_eq!(
                run["fired"].as_array().map(Vec::len),
                Some(1),
                "{backend}: {run}"
            );
            let b = body(&mut a, &sid);
            if approved {
                assert_eq!(b["status"], "completed", "{backend}: {b}");
                assert_eq!(count(&mut a, C1), "5", "{backend}");
            } else {
                assert_eq!(b["status"], "compensated", "{backend}: {b}");
                assert_eq!(b["error"]["code"], "RULE.DECISION_DENIED", "{backend}");
                assert_eq!(count(&mut a, C1), "5", "{backend}: nothing was added");
            }
            // a saga that ended has no timer, and reading its pending change again
            // leaves none
            assert!(timers(&mut a, &sid).is_empty(), "{backend}");
            ok(&mut a, "pending_change", json!({"pending_change_id": pc}));
            assert!(timers(&mut a, &sid).is_empty(), "{backend}");
        }
    }
}

// ---- two engines over one VAE (PostgreSQL) ----

/// The connection of a second engine to the VAE of a test: `(url, tenant, vae, authority)`.
type Conn = (String, String, String, String);

/// A started adapter on PostgreSQL and the connection of further engines over its VAE
/// (an adapter stays on the thread that made it).
fn pair(test: &str) -> Option<(Adapter, Conn)> {
    let Ok(url) = std::env::var("UBOS_TEST_DATABASE") else {
        eprintln!("UBOS_TEST_DATABASE not set: {test} needs PostgreSQL");
        return None;
    };
    let (tenant, vae) = scope(test);
    let mut a = Adapter::postgres_scope(&url, &tenant, &vae).expect("postgres adapter");
    start(&mut a);
    let sc = a.engine_mut().store.scope().expect("scope");
    Some((a, (url, sc.tenant, sc.vae, sc.authority)))
}

/// Another engine over the VAE, its clock at `now`.
fn second(c: &Conn, now: &str) -> Adapter {
    let mut b = Adapter::postgres_existing(&c.0, &c.1, &c.2, &c.3).expect("second engine");
    b.engine_mut().now = now.into();
    b
}

/// Run a saga until it ends, whatever the other engine does meanwhile.
fn drive(a: &mut Adapter, sid: &str) -> Value {
    for _ in 0..200 {
        match a.execute("run_saga", &json!({"branch": WORK, "saga": sid})) {
            Ok(r) => return r,
            // the other engine moved the branch between a read and a write of this one
            Err(e) if e.code == "TXN.HEAD_MOVED" || e.code == "TXN.READ_SET_CHANGED" => continue,
            Err(e) => panic!("run_saga: {e} {:?}", e.details),
        }
    }
    panic!("the saga did not end");
}

#[test]
fn two_coordinators_of_one_saga_make_every_transition_once() {
    let Some((mut a, conn)) = pair("two_coordinators") else {
        return;
    };
    const SAGAS: u32 = 12;
    let mut ids = Vec::new();
    for n in 0..SAGAS {
        let steps = json!([
            add_step(&mut a, "s1", C1, 1),
            add_step(&mut a, "s2", C2, 1),
            add_step(&mut a, "s3", C1, 1),
            // every third saga fails at the end and is compensated
            if n % 3 == 2 {
                fail_step(&mut a, "s4")
            } else {
                add_step(&mut a, "s4", C2, 1)
            }
        ]);
        ids.push(saga(&mut a, 200 + n, steps, json!({})));
    }
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
    let (ids_b, bar_b, conn_b) = (ids.clone(), barrier.clone(), conn.clone());
    // a restarted node and a slow one execute the same sagas at the same time (S-5)
    let other = std::thread::spawn(move || {
        let mut b = second(&conn_b, NOW);
        bar_b.wait();
        ids_b
            .iter()
            .map(|sid| drive(&mut b, sid))
            .collect::<Vec<Value>>()
    });
    barrier.wait();
    let mine: Vec<Value> = ids.iter().map(|sid| drive(&mut a, sid)).collect();
    let theirs = other.join().expect("second coordinator");
    let mut b = second(&conn, NOW);
    let mut made = 0;
    for (n, sid) in ids.iter().enumerate() {
        let fails_at_end = n % 3 == 2;
        let r = run(&mut a, sid);
        assert_eq!(r["commits"], 0, "ended: {r}");
        made +=
            mine[n]["commits"].as_u64().unwrap_or(0) + theirs[n]["commits"].as_u64().unwrap_or(0);
        let want = if fails_at_end {
            "compensated"
        } else {
            "completed"
        };
        assert_eq!(r["status"], want, "saga {n}: {r}");
        assert_eq!(mine[n]["status"], want, "saga {n}");
        assert_eq!(theirs[n]["status"], want, "saga {n}");
        // one outcome per key, in the order of the steps
        let got = outcomes(&r);
        let expect: Vec<String> = if fails_at_end {
            vec![
                "s1/1/forward/ok".into(),
                "s2/1/forward/ok".into(),
                "s3/1/forward/ok".into(),
                format!("s4/1/forward/error/{FAILED}"),
                "s3/1/compensate/ok".into(),
                "s2/1/compensate/ok".into(),
                "s1/1/compensate/ok".into(),
            ]
        } else {
            (1..=4).map(|k| format!("s{k}/1/forward/ok")).collect()
        };
        assert_eq!(got, expect, "saga {n}");
        // the log of the saga has every transition once
        let log = body(&mut b, sid)["log"].as_array().map(Vec::len);
        assert_eq!(log, Some(expect.len()), "saga {n}");
    }
    // every step took effect exactly once: 8 completed sagas of 12, two steps per counter
    let done = u64::from(SAGAS - SAGAS / 3);
    assert_eq!(count(&mut a, C1), json!((done * 2).to_string()));
    assert_eq!(count(&mut a, C2), json!((done * 2).to_string()));
    // and every transition was committed once, by one of the two
    let per_completed = 1 + 4 * 3 + 1;
    // … three steps, the current attempt of s4 and the turn to compensating, three
    // compensations, the end
    let per_compensated = 1 + 3 * 3 + 2 + 3 * 3 + 1;
    assert_eq!(
        made,
        done * per_completed + u64::from(SAGAS / 3) * per_compensated,
        "commits of both coordinators"
    );
}

#[test]
fn a_timeout_races_the_commit_of_the_late_step_process() {
    let Some((mut a, conn)) = pair("a_timeout_races") else {
        return;
    };
    const ROUNDS: u32 = 16;
    let (mut timed_out, mut committed) = (0, 0);
    for n in 0..ROUNDS {
        let mut s2 = json!({"name": "s2", "process": call(&mut a, C2, "slow", Some(1)),
            "compensation": call(&mut a, C2, "add", Some(-1))});
        s2["timeout"] = json!("PT5M");
        let steps = json!([add_step(&mut a, "s1", C1, 1), s2]);
        let sid = saga(&mut a, 300 + n, steps, json!({}));
        // attempt 1 of s2 is the current one
        run_until(&mut a, &sid, 5);
        let before = (count(&mut a, C1), count(&mut a, C2));
        let before = (
            before
                .0
                .as_str()
                .and_then(|x| x.parse::<i64>().ok())
                .unwrap_or(0),
            before
                .1
                .as_str()
                .and_then(|x| x.parse::<i64>().ok())
                .unwrap_or(0),
        );
        // the slow node invokes the step process at 09:00; the other node, whose clock
        // shows that the timeout has passed, records the timeout while the process is
        // in flight (S-1)
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
        let (sid_b, bar_b, conn_b) = (sid.clone(), barrier.clone(), conn.clone());
        let delay = std::time::Duration::from_millis(u64::from(n % 8) * 3);
        let other = std::thread::spawn(move || {
            let mut b = second(&conn_b, AFTER_5M);
            bar_b.wait();
            std::thread::sleep(delay);
            drive(&mut b, &sid_b)
        });
        barrier.wait();
        let slow_target = target(&mut a, C2);
        let late = a.execute(
            "execute",
            &json!({"branch": WORK, "target": slow_target, "port": "slow",
                "params": {"amount": 1},
                "process": {"kind": "job", "saga": sid,
                    "saga_step": {"step": "s2", "attempt": 1, "phase": "forward"}}}),
        );
        let theirs = other.join().expect("second coordinator");
        let r = drive(&mut a, &sid);
        assert_eq!(r["status"], theirs["status"], "round {n}");
        let got = outcomes(&r);
        let after = (count(&mut a, C1), count(&mut a, C2));
        let after = (
            after
                .0
                .as_str()
                .and_then(|x| x.parse::<i64>().ok())
                .unwrap_or(0),
            after
                .1
                .as_str()
                .and_then(|x| x.parse::<i64>().ok())
                .unwrap_or(0),
        );
        // exactly one outcome stands under the key of the attempt
        assert_eq!(
            got.iter()
                .filter(|o| o.starts_with("s2/1/forward/"))
                .count(),
            1,
            "round {n}: {got:?}"
        );
        if got.contains(&format!("s2/1/forward/timed_out/{TIMED_OUT}")) {
            // the timeout won: the late process did nothing, and s1 was compensated
            timed_out += 1;
            assert_eq!(r["status"], "compensated", "round {n}: {r}");
            assert_eq!(
                after,
                (before.0 - 1, before.1),
                "round {n}: no effect of s2"
            );
            let late = late.unwrap_or_else(|e| panic!("round {n}: {e}"));
            assert_eq!(late["attempts"], 0, "round {n}: {late}");
            assert_eq!(late["saga_outcome"]["outcome"], "timed_out", "round {n}");
            assert!(late.get("cseq").is_none(), "round {n}: nothing committed");
        } else {
            // the process recorded its outcome first: the timeout is void
            committed += 1;
            assert_eq!(r["status"], "completed", "round {n}: {r}");
            assert_eq!(after, (before.0, before.1 + 1), "round {n}: s2 once");
        }
    }
    eprintln!("timeout race: {timed_out} rounds the timeout won, {committed} the commit");
    assert_eq!(timed_out + committed, ROUNDS);
}

#[test]
fn a_saga_survives_the_node_that_ran_it() {
    let Ok(url) = std::env::var("UBOS_TEST_DATABASE") else {
        eprintln!("UBOS_TEST_DATABASE not set: the takeover test needs PostgreSQL");
        return;
    };
    let (tenant, vae) = scope("a_saga_survives");
    let mut a = Adapter::postgres_scope(&url, &tenant, &vae).expect("postgres adapter");
    start(&mut a);
    let steps = json!([
        add_step(&mut a, "s1", C1, 1),
        add_step(&mut a, "s2", C1, 10),
        add_step(&mut a, "s3", C1, 100)
    ]);
    let sid = saga(&mut a, 400, steps, json!({}));
    run_until(&mut a, &sid, 6);
    let sc = a.engine_mut().store.scope().expect("scope");
    // the node is killed mid-saga
    drop(a);
    let mut b =
        Adapter::postgres_existing(&url, &sc.tenant, &sc.vae, &sc.authority).expect("another node");
    b.engine_mut().now = "2026-03-13T09:00:10.000000Z".into();
    let early = ok(&mut b, "timers_run", json!({"holder": "n2"}));
    assert_eq!(
        early["fired"],
        json!([]),
        "the lease of the first node holds: {early}"
    );
    // DSN-NOD-230: when the lease expires, another node continues the saga
    b.engine_mut().now = "2026-03-13T09:00:31.000000Z".into();
    let fired = ok(&mut b, "timers_run", json!({"holder": "n2"}));
    assert_eq!(fired["fired"][0]["kind"], "saga", "{fired}");
    let r = run(&mut b, &sid);
    assert_eq!(
        (&r["status"], &r["commits"]),
        (&json!("completed"), &json!(0))
    );
    assert_eq!(
        outcomes(&r),
        ["s1/1/forward/ok", "s2/1/forward/ok", "s3/1/forward/ok"]
    );
    assert_eq!(count(&mut b, C1), "111", "each step once");
}

// ---- VER-FAULT-2102 (FR-TXN-061): a crash at every commit of a saga ----

/// A fresh VAE with the fixture of the tests on a backend.
fn fresh(backend: &str, test: &str) -> Adapter {
    let mut a = if backend == "postgres" {
        let url = std::env::var("UBOS_TEST_DATABASE").expect("UBOS_TEST_DATABASE");
        let (tenant, vae) = scope(test);
        Adapter::postgres_scope(&url, &tenant, &vae).expect("postgres adapter")
    } else {
        Adapter::new().expect("memory adapter")
    };
    start(&mut a);
    a
}

fn backends() -> Vec<&'static str> {
    if std::env::var("UBOS_TEST_DATABASE").is_ok() {
        vec!["memory", "postgres"]
    } else {
        eprintln!("UBOS_TEST_DATABASE not set: the fault tests run in memory only");
        vec!["memory"]
    }
}

/// The crash of the node that runs a saga, number `n` of the test: on PostgreSQL the
/// engine and its connections are dropped and another engine opens the VAE; in memory,
/// where the store lives in the engine, the interrupted run is all there is to a crash.
/// The clock of the engine that continues is past the lease of the one that stopped.
fn crash(backend: &str, mut a: Adapter, n: u32) -> Adapter {
    // 31 s after the engine that stopped
    let now = format!(
        "2026-03-13T09:{:02}:{:02}.000000Z",
        n / 2,
        31 * (n % 2) + 3 * (n / 2)
    );
    if backend == "postgres" {
        let url = std::env::var("UBOS_TEST_DATABASE").expect("UBOS_TEST_DATABASE");
        let sc = a.engine_mut().store.scope().expect("scope");
        drop(a);
        a = Adapter::postgres_existing(&url, &sc.tenant, &sc.vae, &sc.authority)
            .expect("another node");
    }
    a.engine_mut().now = now;
    a
}

fn head(a: &mut Adapter) -> u64 {
    on(a, "commit_info", json!({}))["cseq"]
        .as_u64()
        .unwrap_or_default()
}

/// What a saga left: its status, outcomes, the two counters and the head of the branch.
fn left(a: &mut Adapter, sid: &str) -> Value {
    let r = run(a, sid);
    assert_eq!(r["commits"], 0, "an ended saga is returned as it is: {r}");
    let info = on(a, "saga", json!({"saga": sid}));
    let records = info["records"].as_array().cloned().unwrap_or_default();
    let mut pids: Vec<String> = records
        .iter()
        .filter_map(|x| x["process_id"].as_str().map(str::to_string))
        .collect();
    let n = pids.len();
    pids.sort();
    pids.dedup();
    assert_eq!(pids.len(), n, "one process per recorded outcome: {info}");
    json!({"status": r["status"], "outcomes": outcomes(&r), "records": n,
        "completed": r["completed"], "compensated": r["compensated"], "error": r["error"],
        "c1": count(a, C1), "c2": count(a, C2), "head": head(a),
        "timers": timers(a, sid).len()})
}

/// Run the saga `steps` builds with a crash after `k` commits and, with `twice`, a second
/// crash one commit later; the continuing engine takes the saga over through its resume
/// timer. Returns what the saga left.
fn with_crashes(
    backend: &str,
    test: &str,
    steps: &dyn Fn(&mut Adapter) -> Value,
    k: u64,
    twice: bool,
) -> Value {
    let mut a = fresh(backend, test);
    let st = steps(&mut a);
    let sid = saga(&mut a, 500, st, json!({}));
    run_until(&mut a, &sid, k);
    a = crash(backend, a, 1);
    if twice {
        // the engine that continues stops one commit later as well
        let r = on(
            &mut a,
            "run_saga",
            json!({"saga": sid, "interrupt_after": 1}),
        );
        assert_eq!(r["status"], "interrupted", "{backend} k={k}: {r}");
        a = crash(backend, a, 2);
    }
    // DSN-NOD-230: the resume timer of the saga is due; the timer job continues it
    let fired = ok(&mut a, "timers_run", json!({"holder": "after-crash"}));
    assert_eq!(
        fired["fired"][0]["kind"], "saga",
        "{backend} k={k} twice={twice}: {fired}"
    );
    assert_eq!(fired["failed"], json!([]), "{backend} k={k}: {fired}");
    let l = left(&mut a, &sid);
    // nothing is left to do: the job fires nothing more
    let idle = ok(&mut a, "timers_run", json!({"holder": "after-crash"}));
    assert_eq!(idle["fired"], json!([]), "{backend} k={k}: {idle}");
    assert_eq!(left(&mut a, &sid), l, "{backend} k={k}");
    l
}

/// The result without a crash and the number of commits of the run.
fn without_crash(backend: &str, test: &str, steps: &dyn Fn(&mut Adapter) -> Value) -> (Value, u64) {
    let mut a = fresh(backend, test);
    let st = steps(&mut a);
    let sid = saga(&mut a, 500, st, json!({}));
    let r = run(&mut a, &sid);
    let n = r["commits"].as_u64().expect("commits");
    (left(&mut a, &sid), n)
}

/// VER-FAULT-2102 (FR-TXN-061 acceptance 1): the coordinator is killed after each commit
/// of a saga in turn — between its steps, and between the commit of a step process and
/// the commit that records it — and once more one commit later. Whatever the point, the
/// saga completes with every step run once: the same outcomes, the same counter and the
/// same number of commits as without a crash.
#[test]
fn fault_a_crash_at_any_commit_of_a_saga_runs_every_step_once() {
    let steps = |a: &mut Adapter| {
        json!([
            add_step(a, "s1", C1, 1),
            add_step(a, "s2", C1, 10),
            add_step(a, "s3", C2, 100)
        ])
    };
    for backend in backends() {
        let test = "fault_a_crash_at_any_commit_forward";
        let (want, n) = without_crash(backend, test, &steps);
        assert_eq!(want["status"], "completed", "{backend}: {want}");
        assert_eq!(
            (&want["c1"], &want["c2"], &want["records"]),
            (&json!("11"), &json!("100"), &json!(3)),
            "{backend}"
        );
        assert_eq!(n, 11, "{backend}: 1 + 3 × 3 + 1 commits");
        let mut points = 0;
        for k in 1..n {
            for twice in [false, true] {
                if twice && n - k < 2 {
                    continue;
                }
                let got = with_crashes(backend, test, &steps, k, twice);
                assert_eq!(
                    got, want,
                    "{backend}: crash after commit {k}, twice={twice}"
                );
                points += 1;
            }
        }
        assert_eq!(points, 19, "{backend}");
    }
}

/// VER-FAULT-2102 (FR-TXN-061, FR-TXN-062): the same during compensation. The third step
/// fails; the coordinator is killed after each commit of the forward steps and of the
/// compensations in turn. The saga ends compensated with each compensation run once:
/// both counters are back at 0, and the outcomes are those of the run without a crash.
#[test]
fn fault_a_crash_at_any_commit_of_a_compensation_compensates_once() {
    let steps = |a: &mut Adapter| {
        json!([
            add_step(a, "s1", C1, 1),
            add_step(a, "s2", C2, 10),
            fail_step(a, "s3")
        ])
    };
    for backend in backends() {
        let test = "fault_a_crash_at_any_commit_compensation";
        let (want, n) = without_crash(backend, test, &steps);
        assert_eq!(want["status"], "compensated", "{backend}: {want}");
        assert_eq!(want["compensated"], json!(["s2", "s1"]), "{backend}");
        assert_eq!(
            (&want["c1"], &want["c2"], &want["records"]),
            (&json!("0"), &json!("0"), &json!(5)),
            "{backend}"
        );
        let mut points = 0;
        for k in 1..n {
            for twice in [false, true] {
                if twice && n - k < 2 {
                    continue;
                }
                let got = with_crashes(backend, test, &steps, k, twice);
                assert_eq!(
                    got, want,
                    "{backend}: crash after commit {k}, twice={twice}"
                );
                points += 1;
            }
        }
        assert!(
            points >= 2 * (n - 2),
            "{backend}: {points} crash points of {n} commits"
        );
    }
}

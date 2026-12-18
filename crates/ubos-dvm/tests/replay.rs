//! Replay and backfill in the kernel (PH-2 step 6e, DEC-105): the acceptance criteria of
//! FR-EVT-071 (the events of a range are replayed to a subscription, each delivered once
//! with the replay flag), FR-EVT-072 (a projection is backfilled from the entries beside
//! live writes and equals a full rebuild at the switch) and FR-EVT-073 (a replayed
//! handler receives the flag and its connector calls are suppressed unless they are
//! allowed), with the kernel side of DSN-NOD-206 and -207 and the response of IF-DVM-035.
//! BPA 1.0-rc10 has no clause on them: the operations are kernel host API.
//!
//! The fixtures are neutral: a class `Thing` that emits `ThingNoted`, a connector `desk`
//! with the operations `tell` (before commit) and `ship` (after commit), a logic asset
//! with the handler `on_noted`, and a ledger class `Slip` keyed by an item.
//!
//! Every test runs on the in-memory store and, when `UBOS_TEST_DATABASE` names a
//! PostgreSQL connection string, on PostgreSQL as well (each test in its own VAE scope).

use serde_json::{Value, json};
use ubos_dvm::Adapter;
use ubos_types::BpaError;

const T0: &str = "2026-11-02T09:00:00.000000Z";
const T1: &str = "2026-11-02T10:00:00.000000Z";
const T2: &str = "2026-11-02T11:00:00.000000Z";
const T3: &str = "2026-11-02T12:00:00.000000Z";
const T4: &str = "2026-11-02T13:00:00.000000Z";
const BRANCH: &str = "feature/work";
const DESK: &str = "ubos://acme/Connector/desk";
const THING: &str = "ubos://acme/Thing/t-1";
const SEED: &str = "2222222222222222222222222222222222222222222222222222222222222222";

fn scope(test: &str) -> (String, String) {
    let n = test
        .bytes()
        .fold(29u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b)));
    (
        format!("01890a5d-6e00-7000-8000-{:012x}", n),
        format!("01890a5d-6e00-7001-8000-{:012x}", n),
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
    format!("01890a5d-ac6e-7{:03x}-8000-{:012x}", n & 0xfff, n)
}

fn field(name: &str, type_: &str) -> Value {
    json!({"name": name, "type": type_, "label": name, "description": name})
}

fn param(name: &str, type_: &str, required: bool) -> Value {
    json!({"name": name, "type": type_, "required": required})
}

fn head(a: &mut Adapter, branch: &str) -> u64 {
    a.engine_mut()
        .store
        .branch(branch)
        .expect("branch")
        .expect("known branch")
        .head_cseq
}

// ---- events and replayed deliveries (FR-EVT-071, FR-EVT-073) ----

fn call(operation: &str, when: &str, bind: &str) -> Value {
    json!({"do": "call.connector", "as": bind, "args": {"connector": format!("\"{DESK}\""),
        "operation": format!("\"{operation}\""), "request": {"slot": "\"s-1\""},
        "when": format!("\"{when}\"")}})
}

/// A VAE with one `Thing`, the connector `desk` and the logic asset on a working branch.
fn start_events(a: &mut Adapter) {
    ok(a, "reset", json!({}));
    ok(a, "set_now", json!({"now": T0}));
    let classes = json!([{
        "name": "Thing", "namespace": "acme.work", "kind": "definition", "parent": "DataObject",
        "label": "Thing", "description": "A thing", "schema_version": 1,
        "fields": [field("name", "text"), field("note", "text"), field("seen", "text")],
        "events": [{"name": "ThingNoted", "description": "a thing was noted"},
            {"name": "ThingSeen", "description": "a note was seen"}],
    }]);
    ok(a, "load_genesis", json!({"classes": classes}));
    ok(a, "create_branch", json!({"name": BRANCH, "from": "main"}));
    ok(a, "egress_allow", json!({"hosts": ["desk.example"]}));
    let connector = json!({
        "name": "desk", "description": "desk",
        "endpoint": {"protocol": "https", "host": "desk.example", "path": "/api"},
        "auth": {"method": "oauth2", "credential": "secret://desk/api"},
        "allowed_classifications": ["public", "internal"],
        "retry": {"max_attempts": 1},
        "operations": {
            "tell": {"now": true, "compensation": "none",
                "compensation_reason": "a message is not taken back",
                "request": [param("slot", "text", true)],
                "response": [param("state", "text", true)]},
            "ship": {"request": [param("slot", "text", true)],
                "response": [param("shipment", "text", false)]},
        },
    });
    let target = format!("\"{THING}\"");
    let logic = json!({"name": "acme.desk", "abi": "1.0", "profile": "standard",
    "capabilities": ["commit", "read", "run", "emit", "call", format!("connector:{DESK}")],
    "exports": ["note", "on_noted", "ship_only", "flag"],
    "state": "committed", "tier": "host",
    "source": {"functions": {
        "note": {"params": ["text"], "body": [
            {"do": "read.get", "args": {"target": target}},
            {"do": "commit.update", "args": {"target": target, "set": {"note": "params.text"}}},
            {"do": "emit.event", "args": {"type": "\"ThingNoted\"", "subject": target,
                "payload": {"note": "params.text"}}}]},
        // the handler: tells the desk now, ships after the commit, records and emits
        "on_noted": {"params": ["text"], "body": [
            call("tell", "now", "r"),
            call("ship", "after_commit", "e"),
            {"do": "read.get", "args": {"target": target}},
            {"do": "commit.update", "args": {"target": target, "set": {"seen": "params.text"}}},
            {"do": "emit.event", "args": {"type": "\"ThingSeen\"", "subject": target,
                "payload": {"note": "params.text"}}},
            {"return": "r"}]},
        "ship_only": {"params": [], "body": [
            call("ship", "after_commit", "e"), {"return": "e"}]},
        "flag": {"params": [], "body": [{"return": "ctx.trigger.replay"}]},
    }}});
    ok(
        a,
        "commit",
        json!({"branch": BRANCH, "changes": [
            {"op": "create", "object_id": uuid(40), "class": "Connector", "slug": "desk",
                "body": connector},
            {"op": "create", "object_id": uuid(50), "class": "Logic", "slug": "acme-desk",
                "body": logic},
            {"op": "create", "object_id": uuid(1), "class": "Thing", "slug": "t-1",
                "body": {"name": "First", "note": "none", "seen": "none"}},
        ]}),
    );
}

fn run(function: &str, args: Value, process: Value) -> Value {
    json!({"branch": BRANCH, "asset": "acme.desk", "function": function, "args": args,
        "entropy_seed": SEED, "process": process})
}

/// Note the thing three times, an hour apart; the events `ThingNoted` of the branch.
fn note_three(a: &mut Adapter) -> Vec<Value> {
    for (n, (at, text)) in [(T1, "a"), (T2, "b"), (T3, "c")].into_iter().enumerate() {
        ok(a, "set_now", json!({"now": at}));
        ok(
            a,
            "execute",
            run(
                "note",
                json!([text]),
                json!({"process_id": uuid(100 + n as u32)}),
            ),
        );
    }
    ok(a, "set_now", json!({"now": T4}));
    events(a, json!({"types": ["ThingNoted"]}))
}

fn events(a: &mut Adapter, mut filter: Value) -> Vec<Value> {
    filter["branch"] = json!(BRANCH);
    ok(a, "released_events", filter)["events"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

fn stub_tell(a: &mut Adapter, n: usize) {
    let responses: Vec<Value> = (0..n)
        .map(|k| json!({"status": 200, "body": {"state": format!("told-{k}")}}))
        .collect();
    ok(
        a,
        "connector_stub",
        json!({"branch": BRANCH, "connector": DESK, "operation": "tell", "responses": responses}),
    );
}

fn outbox(a: &mut Adapter) -> Vec<Value> {
    ok(a, "outbox", json!({}))["effects"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

fn ack_all(a: &mut Adapter) {
    let ids: Vec<Value> = outbox(a).iter().map(|e| e["effect_id"].clone()).collect();
    if !ids.is_empty() {
        ok(a, "ack", json!({"effect_ids": ids}));
    }
}

fn exchanges(a: &mut Adapter) -> usize {
    ok(a, "exchanges", json!({}))["exchanges"]
        .as_array()
        .map_or(0, Vec::len)
}

/// The process of the delivery of an event to the subscription `sub-1`: live, or as a
/// part of the replay `replay`.
fn delivery(event: &Value, process: u32, replay: Option<&str>, allow: bool) -> Value {
    let id = event["effect_id"].as_str().expect("effect_id");
    let mut trigger = json!({"type": "event", "source": "subscription", "subscription": "sub-1",
        "event_id": id, "event_type": event["type"]});
    // the process that released the event is the parent of its deliveries
    let parent = id.split('/').next().expect("process");
    let mut p = json!({"process_id": uuid(process), "parent_process": parent});
    if let Some(r) = replay {
        trigger["replay"] = json!(true);
        trigger["replay_id"] = json!(r);
        if allow {
            trigger["allow_effects"] = json!(true);
        }
        p["idempotency_key"] = json!(format!("replay:{r}:sub-1:{id}"));
    }
    p["trigger"] = trigger;
    run("on_noted", json!([event["payload"]["note"]]), p)
}

#[test]
fn the_events_of_a_range_are_read_in_release_order() {
    for (backend, mut a) in adapters("range") {
        let a = &mut a;
        start_events(a);
        let all = note_three(a);
        assert_eq!(all.len(), 3, "{backend}");
        let notes: Vec<&str> = all
            .iter()
            .map(|e| e["payload"]["note"].as_str().unwrap_or_default())
            .collect();
        assert_eq!(notes, ["a", "b", "c"], "{backend}");
        let times: Vec<&str> = all.iter().map(|e| e["at"].as_str().unwrap_or("")).collect();
        assert_eq!(times, [T1, T2, T3], "{backend}");
        for e in &all {
            assert_eq!(e["type"], json!("ThingNoted"), "{backend}");
            assert_eq!(e["branch"], json!(BRANCH), "{backend}");
            assert_eq!(e["object_id"], json!(uuid(1)), "{backend}");
            assert!(e.get("replay").is_none(), "{backend}");
        }
        // acknowledged effects stay readable: the range is read from history
        ack_all(a);
        assert_eq!(
            events(a, json!({"types": ["ThingNoted"]})),
            all,
            "{backend}"
        );
        // a time range is half-open over the commit times
        let ids =
            |l: &[Value]| -> Vec<Value> { l.iter().map(|e| e["effect_id"].clone()).collect() };
        let part = events(a, json!({"from": T2, "to": T3}));
        assert_eq!(ids(&part), ids(&all[1..2]), "{backend}");
        assert_eq!(
            ids(&events(a, json!({"from": T2}))),
            ids(&all[1..]),
            "{backend}"
        );
        assert_eq!(
            ids(&events(a, json!({"to": T2}))),
            ids(&all[..1]),
            "{backend}"
        );
        assert!(events(a, json!({"from": T4})).is_empty(), "{backend}");
        // a range of commits, the types and the object
        let (c1, c3) = (
            all[0]["cseq"].as_u64().expect("cseq"),
            all[2]["cseq"].as_u64().expect("cseq"),
        );
        assert!(c1 < c3, "{backend}");
        assert_eq!(
            ids(&events(a, json!({"from_cseq": c1 + 1, "to_cseq": c3 - 1}))),
            ids(&all[1..2]),
            "{backend}"
        );
        assert!(
            events(a, json!({"types": ["ThingSeen"]})).is_empty(),
            "{backend}"
        );
        assert_eq!(events(a, json!({"types": ["*"]})).len(), 3, "{backend}");
        assert_eq!(
            events(a, json!({"object_id": uuid(1)})).len(),
            3,
            "{backend}"
        );
        assert!(
            events(a, json!({"object_id": uuid(2)})).is_empty(),
            "{backend}"
        );
        // pages: `next` continues after the last effect read
        let mut seen = Vec::new();
        let mut after = Value::Null;
        for _ in 0..5 {
            let page = ok(
                a,
                "released_events",
                json!({"branch": BRANCH, "limit": 1, "after": after}),
            );
            seen.extend(ids(page["events"].as_array().expect("events")));
            match page.get("next") {
                Some(n) => after = n.clone(),
                None => break,
            }
        }
        assert_eq!(seen, ids(&all), "{backend}");
        // refusals
        for bad in [
            json!({"from": "yesterday"}),
            json!({"types": "ThingNoted"}),
            json!({"from_cseq": "one"}),
            json!({"after": {"skip": 1}}),
        ] {
            let mut i = bad.clone();
            i["branch"] = json!(BRANCH);
            assert_eq!(
                fails(a, "released_events", i).code,
                "MODEL.INVALID_VALUE",
                "{backend} {bad}"
            );
        }
        assert_eq!(
            fails(a, "released_events", json!({"branch": "nowhere"})).code,
            "IAM.NOT_FOUND",
            "{backend}"
        );
    }
}

#[test]
fn a_replay_delivers_each_event_once_with_the_flag_and_without_external_effects() {
    for (backend, mut a) in adapters("replayed") {
        let a = &mut a;
        start_events(a);
        let all = note_three(a);
        ack_all(a);
        stub_tell(a, 4);
        // the live delivery of the first event: the desk is told and a shipment is queued
        let live = ok(a, "execute", delivery(&all[0], 200, None, false));
        assert_eq!(live["result"], json!({"state": "told-0"}), "{backend}");
        assert_eq!(exchanges(a), 1, "{backend}");
        let released = outbox(a);
        let types: Vec<&str> = released
            .iter()
            .map(|e| e["type"].as_str().unwrap_or(""))
            .collect();
        assert_eq!(types, ["connector.call", "ThingSeen"], "{backend}");
        assert!(
            released.iter().all(|e| e.get("replay").is_none()),
            "{backend}"
        );
        ack_all(a);

        // FR-EVT-071 acceptance 1, FR-EVT-073 acceptance 1: the replay of the range to the
        // subscription runs the handler once per event with the flag; nothing leaves
        let before = head(a, BRANCH);
        for (n, e) in all.iter().enumerate() {
            let out = ok(
                a,
                "execute",
                delivery(e, 300 + n as u32, Some("r-1"), false),
            );
            assert_eq!(
                out["result"],
                json!({"suppressed": true, "reason": "replay"}),
                "{backend}"
            );
        }
        assert_eq!(head(a, BRANCH), before + 3, "{backend}");
        assert_eq!(exchanges(a), 1, "{backend}: no exchange in a replay");
        let released = outbox(a);
        assert_eq!(released.len(), 3, "{backend}: {released:?}");
        for (e, note) in released.iter().zip(["a", "b", "c"]) {
            // the events of a replayed handler are marked, so their deliveries are replays
            assert_eq!(e["type"], json!("ThingSeen"), "{backend}");
            assert_eq!(e["replay"], json!(true), "{backend}");
            assert_eq!(e["payload"]["note"], json!(note), "{backend}");
        }
        let marked = events(a, json!({"types": ["ThingSeen"], "from_cseq": before + 1}));
        assert_eq!(marked.len(), 3, "{backend}");
        assert!(
            marked.iter().all(|e| e["replay"] == json!(true)),
            "{backend}"
        );
        // no call was recorded for compensation: none was made
        for n in 0..3 {
            let info = ok(a, "process_info", json!({"process_id": uuid(300 + n)}));
            assert_eq!(info["state"], json!("committed"), "{backend}");
            // the journal keeps the trigger with the flag and the replay it belongs to
            let j = ok(a, "journal", json!({"process_id": uuid(300 + n)}));
            assert_eq!(j["context"]["trigger"]["replay"], json!(true), "{backend}");
            assert_eq!(
                j["context"]["trigger"]["replay_id"],
                json!("r-1"),
                "{backend}"
            );
            assert!(
                info.get("compensations").is_none_or(Value::is_null),
                "{backend} {info}"
            );
        }
        // each event is delivered once: the same delivery again commits nothing
        ack_all(a);
        for (n, e) in all.iter().enumerate() {
            let again = ok(
                a,
                "execute",
                delivery(e, 300 + n as u32, Some("r-1"), false),
            );
            assert_eq!(
                again["result"],
                json!({"suppressed": true, "reason": "replay"}),
                "{backend}"
            );
        }
        assert_eq!(head(a, BRANCH), before + 3, "{backend}");
        assert!(outbox(a).is_empty(), "{backend}");
        assert_eq!(exchanges(a), 1, "{backend}");

        // the handler receives the flag
        let flag = ok(
            a,
            "execute",
            run(
                "flag",
                json!([]),
                json!({"process_id": uuid(400), "trigger": {"type": "external", "replay": true}}),
            ),
        );
        assert_eq!(flag["result"], json!(true), "{backend}");
        // a call after commit alone: no effect, and the handler is told
        let ship = ok(
            a,
            "execute",
            run(
                "ship_only",
                json!([]),
                json!({"process_id": uuid(401), "trigger": {"type": "external", "replay": true}}),
            ),
        );
        assert_eq!(
            ship["result"],
            json!({"suppressed": true, "reason": "replay", "effect_id": null}),
            "{backend}"
        );
        assert!(outbox(a).is_empty(), "{backend}");

        // a subscription that allows the effects of its replays: the calls are made
        let allowed = ok(a, "execute", delivery(&all[1], 500, Some("r-2"), true));
        assert_eq!(allowed["result"], json!({"state": "told-1"}), "{backend}");
        assert_eq!(exchanges(a), 2, "{backend}");
        let released = outbox(a);
        let types: Vec<&str> = released
            .iter()
            .map(|e| e["type"].as_str().unwrap_or(""))
            .collect();
        assert_eq!(types, ["connector.call", "ThingSeen"], "{backend}");
        assert!(
            released.iter().all(|e| e["replay"] == json!(true)),
            "{backend}"
        );

        // STD-CTX-012, IF-DVM-035: a replayed delivery reproduces from its journal
        for pid in [300, 401, 500] {
            let r = ok(a, "replay", json!({"process_id": uuid(pid)}));
            assert_eq!(r["outcome"], json!("identical"), "{backend} {pid} {r}");
        }
        let r = ok(
            a,
            "process_replay",
            json!({"process_id": uuid(300), "debug": true}),
        );
        assert_eq!(r["reproduced"], json!(true), "{backend}");
        assert!(
            r["outcome_hash"]
                .as_str()
                .is_some_and(|h| h.starts_with("sha256:")),
            "{backend}"
        );
        assert!(r.get("divergence").is_none(), "{backend}");
        let trace = r["trace"].as_array().expect("trace");
        assert!(
            trace
                .iter()
                .any(|t| t["instruction"] == json!("call.connector")),
            "{backend} {trace:?}"
        );
        assert!(
            trace
                .iter()
                .all(|t| t["args_hash"].is_string() && t["result_hash"].is_string()),
            "{backend}"
        );
        assert_eq!(exchanges(a), 2, "{backend}: a journal replay calls nothing");
        assert_eq!(
            fails(a, "process_replay", json!({"process_id": uuid(999)})).code,
            "IAM.NOT_FOUND",
            "{backend}"
        );
    }
}

// ---- projection backfill (FR-EVT-072) ----

fn start_slips(a: &mut Adapter, projections: Option<Value>) {
    ok(a, "reset", json!({}));
    ok(a, "set_now", json!({"now": T0}));
    ok(
        a,
        "load_genesis",
        json!({"classes": [slip_class(projections)]}),
    );
}

fn slip_class(projections: Option<Value>) -> Value {
    let mut c = json!({"name": "Slip", "label": "Slip", "description": "Slip",
        "namespace": "t.replay", "parent": "DataObject", "kind": "ledger", "schema_version": 1,
        "fields": [field("item", "text"), field("quantity", "decimal")],
        "ledger": {"key": ["item"], "amounts": ["quantity"], "double_entry": false}});
    if let Some(p) = projections {
        c["projections"] = p;
    }
    c
}

/// Append the slips `from..to`, one commit each (every third commit two entries); the
/// item, the quantity and the valid date follow from the number.
fn slips(a: &mut Adapter, branch: &str, from: u32, to: u32) {
    for n in from..to {
        let slip = |k: u32| {
            json!({"op": "append", "class": "Slip", "entry_id": uuid(10_000 + 2 * n + k),
                "ledger_key": {"item": format!("i{}", (n + k) % 3)},
                "body": {"quantity": format!("{}.{}", n + 1, k + 5)},
                "valid_at": format!("2026-{:02}-{:02}", 1 + n % 12, 1 + n % 28)})
        };
        let mut changes = vec![slip(0)];
        if n % 3 == 0 {
            changes.push(slip(1));
        }
        ok(a, "commit", json!({"branch": branch, "changes": changes}));
    }
}

/// Sorted delta rows of a projection on a branch.
fn rows(a: &mut Adapter, branch: &str, name: &str) -> Vec<String> {
    let mut r: Vec<String> = a
        .engine_mut()
        .store
        .delta_rows(branch, name)
        .expect("rows")
        .iter()
        .map(|(c, d)| {
            format!(
                "{c}|{}|{}|{}|{}|{}",
                d.key, d.field, d.unit, d.valid_at, d.amount
            )
        })
        .collect();
    r.sort();
    r
}

fn state(a: &mut Adapter, name: &str, branch: &str) -> Value {
    ok(a, "backfill_status", json!({"name": name}))["backfills"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|r| r["branch"] == json!(branch))
        .cloned()
        .unwrap_or(Value::Null)
}

/// The balances from the projection equal those from the entries at the coordinates.
fn same_as_entries(a: &mut Adapter, backend: &str, name: &str, input: Value) {
    let mut i = input;
    i["projection"] = json!(name);
    let got = ok(a, "balance", i.clone());
    assert_eq!(got["source"], json!("projection"), "{backend} {i}");
    i["scan"] = json!(true);
    let want = ok(a, "balance", i.clone());
    assert_eq!(want["source"], json!("entries"), "{backend}");
    assert_eq!(got["balances"], want["balances"], "{backend} {i}");
}

fn verified(a: &mut Adapter, backend: &str, name: &str) {
    let v = ok(a, "verify_projections", json!({"name": name}));
    assert_eq!(v["findings"], json!([]), "{backend} {v}");
}

#[test]
fn a_backfill_beside_live_writes_equals_a_rebuild_at_the_switch() {
    for (backend, mut a) in adapters("backfill") {
        let a = &mut a;
        start_slips(a, None);
        slips(a, "main", 0, 40);
        let declared = head(a, "main");
        ok(
            a,
            "declare_projection",
            json!({"name": "by_item", "class": "Slip", "build": false}),
        );
        // pending: reads wait for the backfill, the entries answer
        assert_eq!(
            fails(a, "balance", json!({"projection": "by_item"})).code,
            "ANL.PROJECTION_STALE",
            "{backend}"
        );
        let st = state(a, "by_item", "main");
        assert_eq!(st["state"], json!("pending"), "{backend} {st}");
        assert_eq!(st["progress"]["percent"], json!(0), "{backend}");
        assert_eq!(
            st["progress"]["commits_total"],
            json!(declared),
            "{backend}"
        );
        // no checkpoint is written over a part of the rows
        assert_eq!(
            ok(a, "checkpoint_projections", json!({"every": 1}))["keys"],
            json!(0),
            "{backend}"
        );

        // two chunks of seven commits, then live writes
        let r = ok(
            a,
            "backfill_projection",
            json!({"name": "by_item", "chunk": 7, "steps": 2}),
        );
        assert_eq!(r["done"], json!(false), "{backend}");
        let b = &r["branches"]["main"];
        assert_eq!(b["state"], json!("running"), "{backend}");
        assert_eq!(b["cursor"], json!(14), "{backend}");
        assert_eq!(b["progress"]["commits_done"], json!(14), "{backend}");
        assert_eq!(b["progress"]["chunks"], json!(2), "{backend}");
        assert_eq!(
            b["progress"]["percent"],
            json!(14 * 100 / declared),
            "{backend}"
        );
        assert!(
            b["progress"]["entries"].as_u64().is_some_and(|n| n >= 14),
            "{backend}"
        );
        slips(a, "main", 40, 46);
        let st = state(a, "by_item", "main");
        assert_eq!(st["state"], json!("running"), "{backend}");
        assert_eq!(
            st["target"],
            json!(declared + 6),
            "{backend}: the target follows the head"
        );
        assert_eq!(
            fails(a, "balance", json!({"projection": "by_item"})).code,
            "ANL.PROJECTION_STALE",
            "{backend}"
        );
        // one chunk at a time with a live commit between the chunks, to the switch
        let mut n = 46;
        let mut calls = 0;
        loop {
            let r = ok(
                a,
                "backfill_projection",
                json!({"name": "by_item", "chunk": 7, "steps": 1}),
            );
            calls += 1;
            assert!(calls < 40, "{backend}: the backfill ends");
            if r["done"] == json!(true) {
                assert_eq!(
                    r["branches"]["main"]["state"],
                    json!("current"),
                    "{backend}"
                );
                assert_eq!(
                    r["branches"]["main"]["progress"]["percent"],
                    json!(100),
                    "{backend}"
                );
                break;
            }
            slips(a, "main", n, n + 1);
            n += 1;
        }
        assert!(calls > 4, "{backend}: {calls} calls");
        // FR-EVT-072 acceptance 1: the result equals a full rebuild at the switch point
        let switch = head(a, "main");
        let built = rows(a, "main", "by_item");
        assert!(!built.is_empty(), "{backend}");
        verified(a, backend, "by_item");
        same_as_entries(a, backend, "by_item", json!({}));
        same_as_entries(a, backend, "by_item", json!({"time": declared}));
        same_as_entries(
            a,
            backend,
            "by_item",
            json!({"time": 20, "asof": "2026-06-15"}),
        );
        same_as_entries(a, backend, "by_item", json!({"key": {"item": "i1"}}));
        ok(a, "rebuild_projection", json!({"name": "by_item"}));
        assert_eq!(rows(a, "main", "by_item"), built, "{backend}");
        let info = ok(a, "projections", json!({"name": "by_item"}));
        assert_eq!(
            info["projections"][0]["branches"][0]["state"],
            json!("current"),
            "{backend}"
        );
        // live maintenance from the switch on, without a gap
        slips(a, "main", n, n + 5);
        assert_eq!(head(a, "main"), switch + 5, "{backend}");
        verified(a, backend, "by_item");
        same_as_entries(a, backend, "by_item", json!({}));
        // a backfill of a current projection changes nothing
        let before = rows(a, "main", "by_item");
        let r = ok(a, "backfill_projection", json!({"name": "by_item"}));
        assert_eq!(r["done"], json!(true), "{backend}");
        assert_eq!(rows(a, "main", "by_item"), before, "{backend}");
        // checkpoints are written again, and reads agree with them
        assert!(
            ok(a, "checkpoint_projections", json!({"every": 1}))["keys"]
                .as_u64()
                .is_some_and(|k| k >= 3),
            "{backend}"
        );
        same_as_entries(a, backend, "by_item", json!({}));
        // a restart builds the rows anew, chunk by chunk
        let r = ok(
            a,
            "backfill_projection",
            json!({"name": "by_item", "chunk": 10, "steps": 1, "restart": true}),
        );
        assert_eq!(r["done"], json!(false), "{backend}");
        assert_eq!(r["branches"]["main"]["cursor"], json!(10), "{backend}");
        assert_eq!(
            fails(a, "balance", json!({"projection": "by_item"})).code,
            "ANL.PROJECTION_STALE",
            "{backend}"
        );
        let r = ok(
            a,
            "backfill_projection",
            json!({"name": "by_item", "chunk": 10}),
        );
        assert_eq!(r["done"], json!(true), "{backend}");
        assert_eq!(rows(a, "main", "by_item"), before, "{backend}");
        verified(a, backend, "by_item");
        // refusals
        for bad in [
            json!({"chunk": 0}),
            json!({"steps": 0}),
            json!({"chunk": "all"}),
        ] {
            let mut i = bad.clone();
            i["name"] = json!("by_item");
            assert_eq!(
                fails(a, "backfill_projection", i).code,
                "MODEL.INVALID_VALUE",
                "{backend} {bad}"
            );
        }
        assert_eq!(
            fails(a, "backfill_projection", json!({"name": "nothing"})).code,
            "IAM.NOT_FOUND",
            "{backend}"
        );
        assert_eq!(
            fails(
                a,
                "backfill_projection",
                json!({"name": "by_item", "branch": "nowhere"})
            )
            .code,
            "IAM.NOT_FOUND",
            "{backend}"
        );
    }
}

#[test]
fn an_interrupted_chunk_is_repeated_without_a_trace() {
    for (backend, mut a) in adapters("repeat") {
        let a = &mut a;
        start_slips(a, None);
        slips(a, "main", 0, 25);
        ok(
            a,
            "declare_projection",
            json!({"name": "by_item", "class": "Slip", "build": false}),
        );
        slips(a, "main", 25, 30);
        ok(
            a,
            "backfill_projection",
            json!({"name": "by_item", "chunk": 10, "steps": 2}),
        );
        // a host stopped after the chunk was written and before its progress: the record
        // falls back one chunk, and so does the next call
        let store = &mut a.engine_mut().store;
        let mut all = store
            .meta("projection_backfill")
            .expect("meta")
            .expect("backfills");
        assert_eq!(all["by_item"]["main"]["cursor"], json!(20), "{backend}");
        all["by_item"]["main"]["cursor"] = json!(10);
        store.put_meta("projection_backfill", &all).expect("put");
        let r = ok(
            a,
            "backfill_projection",
            json!({"name": "by_item", "chunk": 10}),
        );
        assert_eq!(r["done"], json!(true), "{backend}");
        verified(a, backend, "by_item");
        same_as_entries(a, backend, "by_item", json!({}));
        let built = rows(a, "main", "by_item");
        ok(a, "rebuild_projection", json!({"name": "by_item"}));
        assert_eq!(rows(a, "main", "by_item"), built, "{backend}");
    }
}

#[test]
fn an_async_projection_is_brought_forward_and_read_at_its_watermark() {
    for (backend, mut a) in adapters("async") {
        let a = &mut a;
        start_slips(a, None);
        slips(a, "main", 0, 12);
        ok(
            a,
            "declare_projection",
            json!({"name": "later", "class": "Slip", "mode": "async", "build": false}),
        );
        let st = state(a, "later", "main");
        assert_eq!(st["state"], json!("pending"), "{backend} {st}");
        let r = ok(
            a,
            "backfill_projection",
            json!({"name": "later", "chunk": 5, "steps": 1}),
        );
        assert_eq!(r["done"], json!(false), "{backend}");
        // a read during the backfill is answered at the commit the projection reflects
        let got = ok(a, "balance", json!({"projection": "later"}));
        assert_eq!(got["watermark"]["cseq"], json!(5), "{backend} {got}");
        assert_eq!(got["fresh"], json!(false), "{backend}");
        let at = ok(
            a,
            "balance",
            json!({"projection": "later", "time": 5, "scan": true}),
        );
        assert_eq!(got["balances"], at["balances"], "{backend}");
        slips(a, "main", 12, 15);
        let r = ok(
            a,
            "backfill_projection",
            json!({"name": "later", "chunk": 5}),
        );
        assert_eq!(r["done"], json!(true), "{backend}");
        assert_eq!(r["branches"]["main"]["cursor"], json!(15), "{backend}");
        let got = ok(a, "balance", json!({"projection": "later"}));
        assert_eq!(got["fresh"], json!(true), "{backend} {got}");
        same_as_entries(a, backend, "later", json!({}));
        verified(a, backend, "later");
        // behind again after a commit, forward again by the next backfill
        slips(a, "main", 15, 17);
        let st = state(a, "later", "main");
        assert_eq!(st["state"], json!("pending"), "{backend} {st}");
        assert_eq!(st["cursor"], json!(15), "{backend}");
        ok(a, "backfill_projection", json!({"name": "later"}));
        same_as_entries(a, backend, "later", json!({}));
        verified(a, backend, "later");
    }
}

#[test]
fn every_branch_is_backfilled_from_its_fork_point() {
    for (backend, mut a) in adapters("branches") {
        let a = &mut a;
        start_slips(a, None);
        slips(a, "main", 0, 10);
        ok(
            a,
            "create_branch",
            json!({"name": "feature/side", "from": "main"}),
        );
        slips(a, "feature/side", 10, 16);
        slips(a, "main", 16, 20);
        ok(
            a,
            "declare_projection",
            json!({"name": "by_item", "class": "Slip", "build": false}),
        );
        slips(a, "feature/side", 20, 22);
        let r = ok(
            a,
            "backfill_projection",
            json!({"name": "by_item", "branch": "feature/side", "chunk": 3}),
        );
        assert_eq!(r["done"], json!(true), "{backend}");
        let side = &r["branches"]["feature/side"];
        assert_eq!(side["from"], json!(10), "{backend}: the fork point");
        // the branch reads the rows of its parent up to the fork: the parent is pending
        assert_eq!(
            fails(
                a,
                "balance",
                json!({"projection": "by_item", "branch": "feature/side"})
            )
            .code,
            "ANL.PROJECTION_STALE",
            "{backend}"
        );
        let r = ok(
            a,
            "backfill_projection",
            json!({"name": "by_item", "chunk": 4}),
        );
        assert_eq!(r["done"], json!(true), "{backend}");
        for b in ["main", "feature/side"] {
            same_as_entries(a, backend, "by_item", json!({"branch": b}));
        }
        verified(a, backend, "by_item");
        let all = ok(a, "backfill_status", json!({}));
        assert!(
            all["backfills"]
                .as_array()
                .is_some_and(|l| l.len() == 2 && l.iter().all(|r| r["state"] == json!("current"))),
            "{backend} {all}"
        );
    }
}

#[test]
fn class_projections_of_a_deferred_vae_wait_for_their_backfill() {
    for (backend, mut a) in adapters("deferred") {
        let a = &mut a;
        start_slips(a, None);
        slips(a, "main", 0, 9);
        assert_eq!(
            ok(a, "projection_build", json!({}))["mode"],
            json!("at_once"),
            "{backend}"
        );
        assert_eq!(
            fails(a, "projection_build", json!({"mode": "never"})).code,
            "MODEL.INVALID_VALUE",
            "{backend}"
        );
        assert_eq!(
            ok(a, "projection_build", json!({"mode": "deferred"}))["mode"],
            json!("deferred"),
            "{backend}"
        );
        // a new projection declared by the class (STD-KIND-033): not built at the load
        let decl = json!([{"name": "slip-by-item"}]);
        ok(
            a,
            "load_genesis",
            json!({"classes": [slip_class(Some(decl))]}),
        );
        assert_eq!(
            state(a, "slip-by-item", "main")["state"],
            json!("pending"),
            "{backend}"
        );
        slips(a, "main", 9, 12);
        let r = ok(
            a,
            "backfill_projection",
            json!({"name": "slip-by-item", "chunk": 4}),
        );
        assert_eq!(r["done"], json!(true), "{backend}");
        same_as_entries(a, backend, "slip-by-item", json!({}));
        verified(a, backend, "slip-by-item");
        // a changed projection is backfilled again
        let changed = json!([{"name": "slip-by-item", "group_by": []}]);
        ok(
            a,
            "load_genesis",
            json!({"classes": [slip_class(Some(changed))]}),
        );
        assert_eq!(
            state(a, "slip-by-item", "main")["state"],
            json!("pending"),
            "{backend}"
        );
        ok(a, "backfill_projection", json!({"name": "slip-by-item"}));
        same_as_entries(a, backend, "slip-by-item", json!({}));
        verified(a, backend, "slip-by-item");
        // back to the default: the next projection is built when its class is loaded
        ok(a, "projection_build", json!({"mode": "at_once"}));
        let two = json!([{"name": "slip-by-item", "group_by": []}, {"name": "slip-again"}]);
        ok(
            a,
            "load_genesis",
            json!({"classes": [slip_class(Some(two))]}),
        );
        same_as_entries(a, backend, "slip-again", json!({}));
    }
}

/// FR-EVT-072 (PROP): whatever the chunk size and the interleaving of live commits, the
/// rows after the switch are those of a rebuild. A fixed linear congruential sequence
/// makes the cases reproducible.
#[test]
fn any_interleaving_of_chunks_and_commits_gives_the_rows_of_a_rebuild() {
    for (backend, mut a) in adapters("interleave") {
        let a = &mut a;
        let cases = if backend == "memory" { 12 } else { 3 };
        let mut x: u64 = 0x9e37_79b9_7f4a_7c15;
        let mut next = |m: u64| {
            x = x
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (x >> 33) % m
        };
        for case in 0..cases {
            start_slips(a, None);
            let before = 5 + next(25) as u32;
            slips(a, "main", 0, before);
            let mode = if next(2) == 0 { "sync" } else { "async" };
            ok(
                a,
                "declare_projection",
                json!({"name": "p", "class": "Slip", "mode": mode, "build": false}),
            );
            let chunk = 1 + next(9);
            let mut n = before;
            let mut rounds = 0;
            loop {
                let live = next(3) as u32;
                slips(a, "main", n, n + live);
                n += live;
                let r = ok(
                    a,
                    "backfill_projection",
                    json!({"name": "p", "chunk": chunk, "steps": 1 + next(2)}),
                );
                rounds += 1;
                assert!(rounds < 200, "{backend} case {case}");
                if r["done"] == json!(true) {
                    break;
                }
            }
            let built = rows(a, "main", "p");
            verified(a, backend, "p");
            same_as_entries(a, backend, "p", json!({}));
            ok(a, "rebuild_projection", json!({"name": "p"}));
            assert_eq!(
                rows(a, "main", "p"),
                built,
                "{backend} case {case} {mode} chunk {chunk}"
            );
        }
    }
}

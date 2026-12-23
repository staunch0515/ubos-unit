//! Effects after commit, calls before commit and bulk operations (PH-2 step 6b, DEC-105):
//! STD-TXN-050, STD-TXN-051 and STD-TXN-070 of BPA 1.0-rc10 with DSN-DVM-534 (outbox),
//! DSN-DVM-535 (bulk processes) and DSN-DVM-536 (the durable record of the calls a
//! process made before its commit, their compensation and the sweep of processes that
//! did not end), through the adapter operations `commit`, `execute`, `outbox`, `ack`,
//! `bulk`, `egress_allow`, `connector_stub`, `exchanges` and `process_info` and the
//! kernel operations `connector_calls`, `sweep_connector_calls` and
//! `deliver_connector_effect`.
//!
//! The fixture is neutral: a class `Thing`, a connector `depot` with the operations
//! `hold` (before commit, compensated by `free`), `free`, `peek` (before commit, no
//! compensation) and `ship` (after commit), and a logic asset that calls them.
//!
//! Every test runs on the in-memory store and, when `UBOS_TEST_DATABASE` names a
//! PostgreSQL connection string, on PostgreSQL as well (each test in its own VAE scope).

use serde_json::{Value, json};
use ubos_dvm::Adapter;
use ubos_types::BpaError;

const NOW: &str = "2026-11-02T09:00:00.000000Z";
const SOON: &str = "2026-11-02T09:01:00.000000Z";
const LATER: &str = "2026-11-02T09:10:00.000000Z";
const BRANCH: &str = "feature/work";
const DEPOT: &str = "ubos://acme/Connector/depot";
const SEED: &str = "1111111111111111111111111111111111111111111111111111111111111111";

fn scope(test: &str) -> (String, String) {
    let n = test
        .bytes()
        .fold(13u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b)));
    (
        format!("01890a5d-4b00-7002-8000-{:012x}", n),
        format!("01890a5d-4b00-7003-8000-{:012x}", n),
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

fn thing() -> String {
    uuid(1)
}

fn depot() -> String {
    uuid(40)
}

fn field(name: &str, type_: &str) -> Value {
    json!({"name": name, "type": type_, "label": name, "description": name})
}

fn param(name: &str, type_: &str, required: bool) -> Value {
    json!({"name": name, "type": type_, "required": required})
}

fn hold(slot: &str) -> Value {
    json!({"do": "call.connector", "as": "r", "args": {"connector": format!("\"{DEPOT}\""),
        "operation": "\"hold\"", "request": {"slot": format!("\"{slot}\""), "count": "\"2\""},
        "when": "\"now\""}})
}

fn note() -> Vec<Value> {
    let target = "\"ubos://acme/Thing/t-1\"";
    vec![
        json!({"do": "read.get", "args": {"target": target}}),
        json!({"do": "commit.update", "args": {"target": target, "set": {"note": "\"held\""}}}),
    ]
}

/// A VAE with one `Thing`, the connector and the logic asset on a working branch.
fn start(a: &mut Adapter) {
    ok(a, "reset", json!({}));
    ok(a, "set_now", json!({"now": NOW}));
    let classes = json!([{
        "name": "Thing", "namespace": "acme.work", "kind": "definition", "parent": "DataObject",
        "label": "Thing", "description": "A thing", "schema_version": 1,
        "fields": [field("name", "text"), field("note", "text")],
        "validations": [{"name": "not_its_note", "message": "the name of a thing is not its note",
            "rule": "this.note != this.name", "severity": "error"}],
    }]);
    ok(a, "load_genesis", json!({"classes": classes}));
    ok(a, "create_branch", json!({"name": BRANCH, "from": "main"}));
    ok(a, "egress_allow", json!({"hosts": ["depot.example"]}));
    let connector = json!({
        "name": "depot", "description": "depot",
        "endpoint": {"protocol": "https", "host": "depot.example", "path": "/api"},
        "auth": {"method": "oauth2", "credential": "secret://depot/api"},
        "allowed_classifications": ["public", "internal"],
        "retry": {"max_attempts": 1},
        "operations": {
            "hold": {"now": true, "compensation": "free",
                "request": [param("slot", "text", true), param("count", "decimal", true)],
                "response": [param("held", "text", true)]},
            "free": {"request": [param("slot", "text", false), param("count", "decimal", false)],
                "response": []},
            "peek": {"now": true, "compensation": "none",
                "compensation_reason": "a read changes nothing",
                "request": [param("slot", "text", true)],
                "response": [param("state", "text", true)]},
            "ship": {"request": [param("slot", "text", true)],
                "response": [param("shipment", "text", false)]},
        },
    });
    let fail = json!({"fail": "RULE.INVARIANT_VIOLATED"});
    let mut hold_note = vec![hold("s-1")];
    hold_note.extend(note());
    hold_note.push(json!({"return": "r.held"}));
    let logic = json!({"name": "acme.depot", "abi": "1.0", "profile": "standard",
    "capabilities": ["commit", "read", "run", "emit", "call", format!("connector:{DEPOT}")],
    "exports": ["hold", "hold_note", "hold_fail", "hold_twice_fail", "peek_fail", "ship_later",
        "hold_renamed"],
    "state": "committed", "tier": "host",
    "source": {"functions": {
        "hold": {"params": [], "body": [hold("s-1"), {"return": "r.held"}]},
        "hold_note": {"params": [], "retryable": true, "body": hold_note},
        "hold_fail": {"params": [], "body": [hold("s-1"), fail]},
        // holds only once the thing was renamed: an attempt that finds it under its first
        // name makes no call
        "hold_renamed": {"params": [], "retryable": true, "body": [
            {"do": "read.get", "as": "t", "args": {"target": "\"ubos://acme/Thing/t-1\""}},
            {"if": "t.fields.name == \"First\"", "then": [], "else": [hold("s-1")]},
            {"do": "commit.update", "args": {"target": "\"ubos://acme/Thing/t-1\"",
                "set": {"note": "\"held\""}}},
            {"return": "t.fields.name"}]},
        "hold_twice_fail": {"params": [], "body": [hold("s-1"), hold("s-2"), fail]},
        "peek_fail": {"params": [], "body": [
            {"do": "call.connector", "args": {"connector": format!("\"{DEPOT}\""),
                "operation": "\"peek\"", "request": {"slot": "\"s-1\""}, "when": "\"now\""}},
            fail]},
        "ship_later": {"params": [], "body": [
            {"do": "call.connector", "as": "e", "args": {"connector": format!("\"{DEPOT}\""),
                "operation": "\"ship\"", "request": {"slot": "\"s-1\""},
                "when": "\"after_commit\""}},
            {"return": "e.effect_id"}]},
    }}});
    ok(
        a,
        "commit",
        json!({"branch": BRANCH, "changes": [
            {"op": "create", "object_id": depot(), "class": "Connector", "slug": "depot",
                "body": connector},
            {"op": "create", "object_id": uuid(50), "class": "Logic", "slug": "acme-depot",
                "body": logic},
            {"op": "create", "object_id": thing(), "class": "Thing", "slug": "t-1",
                "body": {"name": "First", "note": "none"}},
        ]}),
    );
}

fn stub(a: &mut Adapter, operation: &str, responses: Value) {
    ok(
        a,
        "connector_stub",
        json!({"branch": BRANCH, "connector": DEPOT, "operation": operation,
            "responses": responses}),
    );
}

fn held(n: u32) -> Value {
    json!({"status": 200, "body": {"held": format!("H-{n}")}})
}

fn freed() -> Value {
    json!({"status": 200, "body": {}})
}

fn run(function: &str, process: u32) -> Value {
    json!({"branch": BRANCH, "asset": "acme.depot", "function": function, "args": [],
        "entropy_seed": SEED, "process": {"process_id": uuid(process)}})
}

fn info(a: &mut Adapter, process: u32) -> Value {
    ok(a, "process_info", json!({"process_id": uuid(process)}))
}

fn calls(a: &mut Adapter, process: u32) -> Value {
    ok(a, "connector_calls", json!({"process_id": uuid(process)}))
}

fn outbox(a: &mut Adapter) -> Vec<Value> {
    ok(a, "outbox", json!({}))["effects"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

fn exchanges(a: &mut Adapter) -> Vec<Value> {
    ok(a, "exchanges", json!({}))["exchanges"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

fn kinds(a: &mut Adapter) -> Vec<(String, String)> {
    exchanges(a)
        .iter()
        .map(|x| {
            (
                x["kind"].as_str().unwrap_or_default().to_string(),
                x["operation"].as_str().unwrap_or_default().to_string(),
            )
        })
        .collect()
}

fn pair(kind: &str, operation: &str) -> (String, String) {
    (kind.to_string(), operation.to_string())
}

fn create(n: u32, slug: &str) -> Value {
    json!({"op": "create", "object_id": uuid(n), "class": "Thing", "slug": slug,
        "body": {"name": slug, "note": "none"}})
}

// ---- STD-TXN-050 ----

#[test]
fn effects_are_released_by_the_commit_under_stable_identifiers() {
    for (backend, mut a) in adapters("released") {
        let a = &mut a;
        start(a);
        let effects = json!([{"type": "ThingMade", "object_id": uuid(2)},
            {"type": "Tell", "payload": {"to": "desk"}}]);
        // an aborted process and a failed commit release nothing
        let out = ok(
            a,
            "commit",
            json!({"branch": BRANCH, "changes": [create(2, "t-2")],
                "process": {"process_id": uuid(100), "abort": true, "effects": effects}}),
        );
        assert_eq!(out["state"], json!("aborted"), "{backend}");
        let e = fails(
            a,
            "commit",
            json!({"branch": BRANCH, "changes": [create(1, "t-1")],
                "process": {"process_id": uuid(101), "effects": effects}}),
        );
        assert_eq!(e.code, "TXN.ALREADY_EXISTS", "{backend}");
        assert!(outbox(a).is_empty(), "{backend}");
        // a commit releases its effects in order under `<process>/<n>`
        let done = ok(
            a,
            "commit",
            json!({"branch": BRANCH, "changes": [create(2, "t-2")],
                "process": {"process_id": uuid(102), "effects": effects}}),
        );
        let later = ok(
            a,
            "commit",
            json!({"branch": BRANCH, "changes": [create(3, "t-3")],
                "process": {"process_id": uuid(103),
                    "effects": [{"type": "ThingMade", "object_id": uuid(3)}]}}),
        );
        let out = outbox(a);
        let ids: Vec<&str> = out.iter().filter_map(|e| e["effect_id"].as_str()).collect();
        assert_eq!(
            ids,
            [
                format!("{}/1", uuid(102)),
                format!("{}/2", uuid(102)),
                format!("{}/1", uuid(103))
            ],
            "{backend}"
        );
        assert_eq!(out[0]["cseq"], done["cseq"], "{backend}");
        assert_eq!(out[0]["branch"], json!(BRANCH), "{backend}");
        assert_eq!(out[1]["payload"], json!({"to": "desk"}), "{backend}");
        assert_eq!(out[2]["cseq"], later["cseq"], "{backend}");
        // delivery is at least once: an effect stays until it is acknowledged
        assert_eq!(outbox(a), out, "{backend}");
        ok(a, "ack", json!({"effect_ids": [ids[0]]}));
        let left = outbox(a);
        assert_eq!(left.len(), 2, "{backend}");
        assert_eq!(left[0]["effect_id"], json!(ids[1]), "{backend}");
        let e = fails(a, "ack", json!({"effect_ids": ["x/1"]}));
        assert_eq!(e.code, "IAM.NOT_FOUND", "{backend}");
    }
}

#[test]
fn a_call_after_commit_is_an_effect_delivered_under_its_identifier() {
    for (backend, mut a) in adapters("after") {
        let a = &mut a;
        start(a);
        let out = ok(a, "execute", run("ship_later", 110));
        let id = format!("{}/1", uuid(110));
        assert_eq!(out["result"], json!(id), "{backend}: {out}");
        // nothing was exchanged by the process, and it has no call to compensate
        assert!(exchanges(a).is_empty(), "{backend}");
        let e = fails(a, "connector_calls", json!({"process_id": uuid(110)}));
        assert_eq!(e.code, "IAM.NOT_FOUND", "{backend}");
        let effect = outbox(a)
            .into_iter()
            .find(|e| e["effect_id"] == json!(id))
            .unwrap_or_else(|| panic!("{backend}: the effect is released"));
        assert_eq!(effect["type"], json!("connector.call"), "{backend}");
        assert_eq!(effect["object_id"], json!(depot()), "{backend}");
        assert_eq!(effect["payload"]["operation"], json!("ship"), "{backend}");
        assert_eq!(
            effect["payload"]["request"],
            json!({"slot": "s-1"}),
            "{backend}"
        );
        // a delivery that fails leaves the effect in the outbox
        let no = ok(a, "deliver_connector_effect", json!({"effect_id": id}));
        assert_ne!(no["outcome"], json!("ok"), "{backend}: {no}");
        assert!(
            outbox(a).iter().any(|e| e["effect_id"] == json!(id)),
            "{backend}"
        );
        stub(
            a,
            "ship",
            json!([{"status": 200, "body": {"shipment": "S-1"}}]),
        );
        let yes = ok(a, "deliver_connector_effect", json!({"effect_id": id}));
        assert_eq!(yes["outcome"], json!("ok"), "{backend}: {yes}");
        assert_eq!(yes["response"], json!({"shipment": "S-1"}), "{backend}");
        assert!(
            !outbox(a).iter().any(|e| e["effect_id"] == json!(id)),
            "{backend}: a delivered effect is acknowledged"
        );
        let last = exchanges(a).pop().expect("exchange");
        assert_eq!(last["kind"], json!("effect"), "{backend}: {last}");
        assert_eq!(last["outcome"], json!("ok"), "{backend}");
        let e = fails(a, "deliver_connector_effect", json!({"effect_id": id}));
        assert_eq!(e.code, "IAM.NOT_FOUND", "{backend}");
    }
}

// ---- STD-TXN-051 ----

#[test]
fn a_failed_process_compensates_its_calls_last_first() {
    for (backend, mut a) in adapters("reverse") {
        let a = &mut a;
        start(a);
        stub(a, "hold", json!([held(1), held(2)]));
        stub(a, "free", json!([freed(), freed()]));
        let e = fails(a, "execute", run("hold_twice_fail", 120));
        assert_eq!(e.code, "RULE.INVARIANT_VIOLATED", "{backend}");
        let p = info(a, 120);
        assert_eq!(p["state"], json!("failed"), "{backend}: {p}");
        assert_eq!(
            p["compensations"],
            json!([
                {"connector": depot(), "operation": "hold", "seq": 2, "compensation": "free",
                    "idempotency_key": format!("comp:{}:2", uuid(120)), "outcome": "ok"},
                {"connector": depot(), "operation": "hold", "seq": 1, "compensation": "free",
                    "idempotency_key": format!("comp:{}:1", uuid(120)), "outcome": "ok"},
            ]),
            "{backend}"
        );
        assert_eq!(
            kinds(a),
            [
                pair("call", "hold"),
                pair("call", "hold"),
                pair("compensation", "free"),
                pair("compensation", "free")
            ],
            "{backend}"
        );
        let x = exchanges(a);
        // each compensation carries the request of its call
        assert_eq!(
            x[2]["request"],
            json!({"slot": "s-2", "count": "2"}),
            "{backend}"
        );
        assert_eq!(
            x[3]["request"],
            json!({"slot": "s-1", "count": "2"}),
            "{backend}"
        );
        let rec = calls(a, 120);
        assert_eq!(rec["state"], json!("compensated"), "{backend}: {rec}");
        assert_eq!(rec["calls"], json!([]), "{backend}");
        assert!(outbox(a).is_empty(), "{backend}");
        // an operation declared without compensation is recorded as such
        stub(
            a,
            "peek",
            json!([{"status": 200, "body": {"state": "free"}}]),
        );
        fails(a, "execute", run("peek_fail", 121));
        assert_eq!(
            info(a, 121)["compensations"],
            json!([{"connector": depot(), "operation": "peek", "seq": 1, "compensation": "none"}]),
            "{backend}"
        );
        assert_eq!(kinds(a).len(), 5, "{backend}");
    }
}

#[test]
fn a_compensation_that_cannot_be_made_is_queued_and_delivered() {
    for (backend, mut a) in adapters("queued") {
        let a = &mut a;
        start(a);
        stub(a, "hold", json!([held(1)]));
        fails(a, "execute", run("hold_fail", 130));
        let key = format!("comp:{}:1", uuid(130));
        let id = format!("{}/c1", uuid(130));
        let p = info(a, 130);
        assert_eq!(
            p["compensations"][0]["outcome"],
            json!("queued"),
            "{backend}: {p}"
        );
        let out = outbox(a);
        assert_eq!(out.len(), 1, "{backend}: {out:?}");
        assert_eq!(out[0]["effect_id"], json!(id), "{backend}");
        assert_eq!(out[0]["type"], json!("connector.compensation"), "{backend}");
        assert_eq!(out[0]["object_id"], json!(depot()), "{backend}");
        assert_eq!(
            out[0]["payload"],
            json!({"operation": "free", "request": {"slot": "s-1", "count": "2"},
                "idempotency_key": key}),
            "{backend}"
        );
        // the delivery makes the compensation under the same key, at least once
        let no = ok(a, "deliver_connector_effect", json!({"effect_id": id}));
        assert_ne!(no["outcome"], json!("ok"), "{backend}");
        assert_eq!(
            info(a, 130)["compensations"][0]["outcome"],
            json!("queued"),
            "{backend}"
        );
        stub(a, "free", json!([freed()]));
        let yes = ok(a, "deliver_connector_effect", json!({"effect_id": id}));
        assert_eq!(yes["outcome"], json!("ok"), "{backend}: {yes}");
        assert!(outbox(a).is_empty(), "{backend}");
        let last = exchanges(a).pop().expect("exchange");
        assert_eq!(last["kind"], json!("compensation"), "{backend}");
        assert_eq!(last["idempotency_key"], json!(key), "{backend}");
        assert_eq!(last["outcome"], json!("ok"), "{backend}");
        let c = info(a, 130)["compensations"][0].clone();
        assert_eq!(c["outcome"], json!("ok"), "{backend}: {c}");
        assert_eq!(c["delivered_at"], json!(NOW), "{backend}");
    }
}

#[test]
fn a_process_that_commits_settles_its_calls() {
    for (backend, mut a) in adapters("settled") {
        let a = &mut a;
        start(a);
        stub(a, "hold", json!([held(1)]));
        stub(a, "free", json!([freed()]));
        let out = ok(a, "execute", run("hold_note", 140));
        assert_eq!(out["result"], json!("H-1"), "{backend}: {out}");
        assert_eq!(out["attempts"], json!(1), "{backend}");
        let p = info(a, 140);
        assert_eq!(p["state"], json!("committed"), "{backend}: {p}");
        assert!(p.get("compensations").is_none(), "{backend}: {p}");
        let rec = calls(a, 140);
        assert_eq!(rec["state"], json!("settled"), "{backend}: {rec}");
        assert_eq!(kinds(a), [pair("call", "hold")], "{backend}");
        // nothing is left to the sweep
        ok(a, "set_now", json!({"now": LATER}));
        assert_eq!(
            ok(a, "sweep_connector_calls", json!({})),
            json!({"settled": [], "compensated": []}),
            "{backend}"
        );
        assert_eq!(kinds(a).len(), 1, "{backend}");
        let t = ok(a, "read", json!({"branch": BRANCH, "object_id": thing()}));
        assert_eq!(t["body"]["note"], json!("held"), "{backend}");
    }
}

#[test]
fn an_attempt_that_is_retried_compensates_its_calls_under_its_own_keys() {
    for (backend, mut a) in adapters("retried") {
        let a = &mut a;
        start(a);
        stub(a, "hold", json!([held(1), held(2)]));
        stub(a, "free", json!([freed()]));
        let head = ok(a, "read", json!({"branch": BRANCH, "object_id": thing()}));
        let mut i = run("hold_note", 150);
        // another commit changes the thing before the first attempt commits
        i["interfere"] = json!([{"attempt": 1, "changes": [{"op": "update",
            "object_id": thing(), "base": head["version_hash"],
            "body": {"name": "Renamed", "note": "none"}}]}]);
        let out = ok(a, "execute", i);
        assert_eq!(out["attempts"], json!(2), "{backend}: {out}");
        assert_eq!(
            out["result"],
            json!("H-2"),
            "{backend}: the second attempt calls again"
        );
        assert_eq!(
            kinds(a),
            [
                pair("call", "hold"),
                pair("compensation", "free"),
                pair("call", "hold")
            ],
            "{backend}"
        );
        let p = info(a, 150);
        assert_eq!(p["state"], json!("committed"), "{backend}: {p}");
        assert_eq!(
            p["compensations"],
            json!([{"connector": depot(), "operation": "hold", "seq": 1, "compensation": "free",
                "idempotency_key": format!("comp:{}:1", uuid(150)), "outcome": "ok"}]),
            "{backend}"
        );
        assert_eq!(calls(a, 150)["state"], json!("settled"), "{backend}");
        // a process whose last attempt fails as well compensates each attempt under a
        // key of its own
        stub(a, "hold", json!([held(3), held(4)]));
        stub(a, "free", json!([freed(), freed()]));
        let head = ok(a, "read", json!({"branch": BRANCH, "object_id": thing()}));
        let mut i = run("hold_note", 151);
        // the first attempt meets another commit, the second a rule of the class
        i["interfere"] = json!([{"attempt": 1, "changes": [{"op": "update",
            "object_id": thing(), "base": head["version_hash"], "body": {"name": "held", "note": "none"}}]}]);
        let e = fails(a, "execute", i);
        assert_eq!(e.code, "RULE.VALIDATION_FAILED", "{backend}: {e}");
        let p = info(a, 151);
        assert_eq!(p["state"], json!("failed"), "{backend}: {p}");
        let keys: Vec<Value> = p["compensations"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|c| c["idempotency_key"].clone())
            .collect();
        assert_eq!(
            keys,
            [
                json!(format!("comp:{}:1", uuid(151))),
                json!(format!("comp:{}:1:2", uuid(151)))
            ],
            "{backend}"
        );
        assert_eq!(calls(a, 151)["state"], json!("compensated"), "{backend}");
        assert!(outbox(a).is_empty(), "{backend}");
    }
}

/// Finding K11-2 (STD-TXN-051 since 1.0-rc11): the key of a compensation names the
/// attempt of the process, also when the earlier attempts made no call.
#[test]
fn the_key_of_a_compensation_names_the_attempt_that_made_the_call() {
    for (backend, mut a) in adapters("attempt_key") {
        let a = &mut a;
        start(a);
        stub(a, "hold", json!([held(1)]));
        stub(a, "free", json!([freed()]));
        let head = ok(a, "read", json!({"branch": BRANCH, "object_id": thing()}));
        let mut i = run("hold_renamed", 155);
        // the first attempt makes no call and meets another commit, which renames the
        // thing; the second attempt holds and then meets the rule of the class
        i["interfere"] = json!([{"attempt": 1, "changes": [{"op": "update",
            "object_id": thing(), "base": head["version_hash"],
            "body": {"name": "held", "note": "none"}}]}]);
        let e = fails(a, "execute", i);
        assert_eq!(e.code, "RULE.VALIDATION_FAILED", "{backend}: {e}");
        assert_eq!(
            kinds(a),
            [pair("call", "hold"), pair("compensation", "free")],
            "{backend}"
        );
        let p = info(a, 155);
        assert_eq!(p["state"], json!("failed"), "{backend}: {p}");
        // the call was the first of the second attempt
        assert_eq!(
            p["compensations"],
            json!([{"connector": depot(), "operation": "hold", "seq": 1, "compensation": "free",
                "idempotency_key": format!("comp:{}:1:2", uuid(155)), "outcome": "ok"}]),
            "{backend}"
        );
        let last = exchanges(a).pop().expect("exchange");
        assert_eq!(
            last["idempotency_key"],
            json!(format!("comp:{}:1:2", uuid(155))),
            "{backend}"
        );
        assert_eq!(calls(a, 155)["state"], json!("compensated"), "{backend}");
    }
}

#[test]
fn the_sweep_decides_the_calls_of_processes_that_did_not_end() {
    for (backend, mut a) in adapters("sweep") {
        let a = &mut a;
        start(a);
        stub(a, "hold", json!([held(1)]));
        let committed = ok(a, "execute", run("hold_note", 160));
        let connector = ok(a, "read", json!({"branch": BRANCH, "object_id": depot()}));
        let call = json!({"seq": 1, "round": 0, "state": "called", "connector": depot(),
            "version": connector["version_hash"], "uri": DEPOT, "operation": "hold",
            "request": {"slot": "s-9", "count": "1"}, "compensation": "free"});
        let cseq = committed["cseq"].as_u64().expect("cseq");
        {
            let store = &mut a.engine_mut().store;
            // a node that stopped after its commit and before it settled the record
            let mut rec = store
                .connector_calls_rec(&uuid(160))
                .expect("read")
                .expect("record");
            let revision = rec["revision"].as_u64();
            rec["state"] = json!("committing");
            rec["base_cseq"] = json!(cseq - 1);
            rec["calls"] = json!([call]);
            rec["revision"] = json!(revision.unwrap_or_default() + 1);
            assert!(
                store
                    .put_connector_calls_rec(&uuid(160), &rec, revision)
                    .expect("write"),
                "{backend}"
            );
            // one that stopped at its fence, before the commit
            let lost = json!({"process_id": uuid(161), "branch": BRANCH, "state": "committing",
                "base_cseq": cseq, "lease_until": SOON, "revision": 1, "round": 0,
                "calls": [call], "compensations": []});
            assert!(
                store
                    .put_connector_calls_rec(&uuid(161), &lost, None)
                    .expect("write")
            );
            // one that stopped between a call and its end
            let mut open = lost.clone();
            open["process_id"] = json!(uuid(162));
            open["state"] = json!("open");
            open.as_object_mut().expect("record").remove("base_cseq");
            open["calls"][0]["state"] = json!("calling");
            assert!(
                store
                    .put_connector_calls_rec(&uuid(162), &open, None)
                    .expect("write")
            );
        }
        // nothing is decided while the leases run
        assert_eq!(
            ok(a, "sweep_connector_calls", json!({})),
            json!({"settled": [], "compensated": []}),
            "{backend}"
        );
        ok(a, "set_now", json!({"now": LATER}));
        stub(a, "free", json!([freed()]));
        let swept = ok(a, "sweep_connector_calls", json!({}));
        assert_eq!(swept["settled"], json!([uuid(160)]), "{backend}: {swept}");
        let mut compensated: Vec<String> = swept["compensated"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|p| p.as_str().map(str::to_string))
            .collect();
        compensated.sort();
        assert_eq!(compensated, [uuid(161), uuid(162)], "{backend}: {swept}");
        assert_eq!(calls(a, 160)["state"], json!("settled"), "{backend}");
        // one compensation was made now, the other is queued in the outbox
        let mut outcomes = Vec::new();
        for n in [161, 162] {
            let rec = calls(a, n);
            assert_eq!(rec["state"], json!("compensated"), "{backend}: {rec}");
            assert_eq!(
                rec["compensations"][0]["idempotency_key"],
                json!(format!("comp:{}:1", uuid(n))),
                "{backend}"
            );
            outcomes.push(rec["compensations"][0]["outcome"].clone());
        }
        outcomes.sort_by_key(|o| o.to_string());
        assert_eq!(outcomes, [json!("ok"), json!("queued")], "{backend}");
        let out = outbox(a);
        let queued: Vec<&Value> = out
            .iter()
            .filter(|e| e["type"] == json!("connector.compensation"))
            .collect();
        assert_eq!(queued.len(), 1, "{backend}");
        // a second sweep finds nothing
        assert_eq!(
            ok(a, "sweep_connector_calls", json!({})),
            json!({"settled": [], "compensated": []}),
            "{backend}"
        );
    }
}

// ---- STD-TXN-070 ----

#[test]
fn a_bulk_process_commits_in_children_and_resumes_after_the_last() {
    for (backend, mut a) in adapters("bulk") {
        let a = &mut a;
        start(a);
        let base = ok(a, "branch_info", json!({"branch": BRANCH}))["cseq"]
            .as_u64()
            .expect("cseq");
        let good: Vec<Value> = (0..5).map(|n| create(200 + n, &format!("b-{n}"))).collect();
        let mut bad = good.clone();
        bad[3] = create(200, "b-dup");
        let failed = ok(
            a,
            "bulk",
            json!({"branch": BRANCH, "changes": bad, "max_changes": 2, "process_id": uuid(170)}),
        );
        assert_eq!(failed["state"], json!("failed"), "{backend}: {failed}");
        assert_eq!(failed["error"], json!("TXN.ALREADY_EXISTS"), "{backend}");
        assert_eq!(
            failed["children"],
            json!([{"n": 1, "branch": BRANCH, "cseq": base + 1, "changes": 2}]),
            "{backend}"
        );
        // the committed child stays; the resumption continues after it
        ok(a, "read", json!({"branch": BRANCH, "object_id": uuid(201)}));
        let done = ok(
            a,
            "bulk",
            json!({"branch": BRANCH, "changes": good, "max_changes": 2,
                "process_id": uuid(170), "resume": true}),
        );
        assert_eq!(done["state"], json!("committed"), "{backend}: {done}");
        let children = done["children"].as_array().cloned().unwrap_or_default();
        assert_eq!(children.len(), 3, "{backend}");
        assert_eq!(children[2]["cseq"], json!(base + 3), "{backend}");
        assert_eq!(children[2]["changes"], json!(1), "{backend}");
        let p = info(a, 170);
        assert_eq!(p["kind"], json!("job"), "{backend}: {p}");
        assert_eq!(p["state"], json!("committed"), "{backend}");
        let e = fails(
            a,
            "bulk",
            json!({"branch": BRANCH, "changes": good, "max_changes": 2,
                "process_id": uuid(170), "resume": true}),
        );
        assert_eq!(e.code, "FLOW.TRANSITION_NOT_ALLOWED", "{backend}");
    }
}

#[test]
fn an_all_or_nothing_bulk_process_changes_the_target_once() {
    for (backend, mut a) in adapters("staged") {
        let a = &mut a;
        start(a);
        let before = ok(a, "branch_info", json!({"branch": "main"}));
        let good: Vec<Value> = (0..5).map(|n| create(200 + n, &format!("b-{n}"))).collect();
        let mut bad = good.clone();
        bad[3] = create(200, "b-dup");
        let failed = ok(
            a,
            "bulk",
            json!({"branch": "main", "changes": bad, "max_changes": 2, "process_id": uuid(180),
                "mode": "all_or_nothing", "staging": "loader/bulk-1"}),
        );
        assert_eq!(failed["state"], json!("failed"), "{backend}: {failed}");
        // the target is unchanged
        assert_eq!(
            ok(a, "branch_info", json!({"branch": "main"})),
            before,
            "{backend}"
        );
        let e = fails(a, "read", json!({"branch": "main", "object_id": uuid(201)}));
        assert_eq!(e.code, "IAM.NOT_FOUND", "{backend}");
        let done = ok(
            a,
            "bulk",
            json!({"branch": "main", "changes": good, "max_changes": 2, "process_id": uuid(180),
                "mode": "all_or_nothing", "staging": "loader/bulk-1", "resume": true}),
        );
        assert_eq!(done["state"], json!("committed"), "{backend}: {done}");
        let after = ok(a, "branch_info", json!({"branch": "main"}));
        assert_eq!(done["merge"]["cseq"], after["cseq"], "{backend}");
        assert_eq!(
            after["cseq"].as_u64(),
            before["cseq"].as_u64().map(|c| c + 1),
            "{backend}: one merge"
        );
        ok(a, "read", json!({"branch": "main", "object_id": uuid(204)}));
    }
}

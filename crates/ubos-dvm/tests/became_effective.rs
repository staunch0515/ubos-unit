//! Became-effective timers across several commits and repeated ticks (STD-TIME-050,
//! STD-TXN-050; PH-2 step 23d, finding AC-4 of step 23).
//!
//! A commit writes a timer for every future segment start of the objects it wrote. A later
//! commit to the same object leaves an earlier future segment in place, so the same
//! `(branch, object, start, version)` is written again. When the clock reaches the start,
//! exactly one `BecameEffective` event is released for it, and the tick keeps working —
//! also when an earlier tick wrote the event and stopped before it removed the timer.
//!
//! Every test runs on the in-memory store and, when `UBOS_TEST_DATABASE` names a
//! PostgreSQL connection string, on PostgreSQL as well (each test in its own VAE scope).

use serde_json::{Value, json};
use ubos_dvm::Adapter;

const NOW: &str = "2026-09-15T10:00:00.000000Z";
const OID: &str = "01890a5d-ac9f-7001-8000-000000000001";

fn scope(test: &str) -> (String, String) {
    let n = test
        .bytes()
        .fold(29u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b)));
    (
        format!("01890a5d-4b00-7002-8000-{:012x}", n),
        format!("01890a5d-4b00-7003-8000-{:012x}", n),
    )
}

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

/// A price list at 100 from January, 120 from October and 130 from November: the second
/// future-dated commit leaves the October segment as the first wrote it.
fn start(a: &mut Adapter) {
    ok(a, "reset", json!({}));
    ok(a, "set_now", json!({"now": NOW}));
    let classes = json!([{
        "name": "PriceList", "namespace": "acme.price", "kind": "definition",
        "parent": "DataObject", "label": "Price list", "description": "A price list",
        "schema_version": 1, "emit_became_effective": true,
        "fields": [{"name": "price", "type": "decimal", "required": true, "label": "price",
            "description": "price"}],
    }]);
    ok(a, "load_genesis", json!({"classes": classes}));
    let c0 = ok(
        a,
        "commit",
        json!({"branch": "main", "changes": [{"op": "create", "object_id": OID,
            "class": "PriceList", "slug": "pl-1", "body": {"price": "100"},
            "valid": {"from": "2026-01-01"}}]}),
    );
    let c1 = ok(
        a,
        "commit",
        json!({"branch": "main", "changes": [{"op": "update", "object_id": OID,
            "base": c0["versions"][OID], "body": {"price": "120"},
            "valid": {"from": "2026-10-01", "kind": "supersede_from"}}]}),
    );
    ok(
        a,
        "commit",
        json!({"branch": "main", "changes": [{"op": "update", "object_id": OID,
            "base": c1["versions"][OID], "body": {"price": "130"},
            "valid": {"from": "2026-11-01", "kind": "supersede_from"}}]}),
    );
}

fn starts(outbox: &Value) -> Vec<String> {
    outbox["effects"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|e| e["type"] == "BecameEffective")
        .map(|e| {
            e["payload"]["valid_from"]
                .as_str()
                .unwrap_or("")
                .to_string()
        })
        .collect()
}

/// VER-CONF-8429: a future segment that two commits left in place fires once.
#[test]
fn a_future_segment_kept_by_a_later_commit_becomes_effective_once() {
    for (backend, mut a) in adapters("a_future_segment_kept_by_a_later_commit") {
        start(&mut a);
        assert!(
            starts(&ok(&mut a, "outbox", json!({}))).is_empty(),
            "{backend}"
        );
        ok(
            &mut a,
            "set_now",
            json!({"now": "2026-12-01T00:00:00.000000Z"}),
        );
        let first = ok(&mut a, "outbox", json!({}));
        assert_eq!(
            starts(&first),
            ["2026-10-01", "2026-11-01"],
            "{backend}: one event per start"
        );
        // the tick keeps working afterwards
        let again = ok(&mut a, "outbox", json!({}));
        assert_eq!(starts(&again), starts(&first), "{backend}");
        let due = ok(
            &mut a,
            "due_effective",
            json!({"from": "2026-01-01", "to": "2027-01-01"}),
        );
        assert_eq!(due["segments"], json!([]), "{backend}: no timer is left");
    }
}

/// VER-CONF-8429: an effect released again under its identifier is one effect (a tick
/// that wrote its events and stopped before it removed the timers runs again).
#[test]
fn an_effect_released_twice_under_one_identifier_is_one_effect() {
    for (backend, mut a) in adapters("an_effect_released_twice") {
        start(&mut a);
        let e = json!({"effect_id": format!("became-effective/main/{OID}/2026-10-01"),
            "type": "BecameEffective", "branch": "main", "object_id": OID,
            "payload": {"valid_from": "2026-10-01"}});
        // what the interrupted tick left: the event in the outbox, the timer in place
        a.engine_mut()
            .store
            .outbox_push(std::slice::from_ref(&e))
            .unwrap_or_else(|x| panic!("{backend}: {x}"));
        ok(
            &mut a,
            "set_now",
            json!({"now": "2026-10-02T00:00:00.000000Z"}),
        );
        let out = ok(&mut a, "outbox", json!({}));
        assert_eq!(starts(&out), ["2026-10-01"], "{backend}: {out}");
        // acknowledged, it is not released again by a second push
        let id = e["effect_id"].clone();
        ok(&mut a, "ack", json!({"effect_ids": [id]}));
        a.engine_mut()
            .store
            .outbox_push(std::slice::from_ref(&e))
            .unwrap_or_else(|x| panic!("{backend}: {x}"));
        let out = ok(&mut a, "outbox", json!({}));
        assert!(starts(&out).is_empty(), "{backend}: {out}");
    }
}

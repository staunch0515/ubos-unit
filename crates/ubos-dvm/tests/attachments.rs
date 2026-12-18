//! Rule attachments with effective periods (PH-2 step 5b, DEC-103): FR-RULE-061 (effective
//! periods), FR-RULE-062 (time-boxed attachments and the event at their end) and
//! FR-RULE-063 (scoped attachment, queryable scope) with DSN-DVM-710, through the kernel
//! operations `attach_rule`, `detach_rule`, `attachments` and `rule_scope` and their effect
//! on `cascade`, `commit`, `decide_table` and `execute`. BPA 1.0-rc9 has no clause for
//! attachments as records: the tests are the specification of the kernel extension
//! (`ubos_dvm::attachments`).
//!
//! The classes are neutral: `Parcel` and `Carton` are plain definition classes, `Parcel`
//! with a command port `rate` whose logic evaluates the decision table `tiers`. The clock
//! stands at 2026-11-02.
//!
//! Every test runs on the in-memory store and, when `UBOS_TEST_DATABASE` names a
//! PostgreSQL connection string, on PostgreSQL as well (each test in its own VAE scope).

use serde_json::{Value, json};
use ubos_dvm::Adapter;
use ubos_types::BpaError;

const NOW: &str = "2026-11-02T09:00:00.000000Z";
const TODAY: &str = "2026-11-02";
const TOMORROW: &str = "2026-11-03";
const BRANCH: &str = "feature/rules";
const ALICE: &str = "did:ubos:acme:01900000-0000-7000-8000-000000000020";
const TIERS_URI: &str = "ubos://acme/DecisionTable/tiers";
const PARCEL_URI: &str = "ubos://acme/Parcel/p-1";
const SHEET_URI: &str = "ubos://acme/GovernanceSheet/audited";

const SHEET: u32 = 5;
const TIERS: u32 = 10;
const PARCEL: u32 = 20;
const CARTON: u32 = 21;

/// The adapters a test runs on: `(backend, adapter)`.
fn adapters(test: &str) -> Vec<(&'static str, Adapter)> {
    let mut out = vec![("memory", Adapter::new().expect("memory adapter"))];
    match std::env::var("UBOS_TEST_DATABASE") {
        Ok(url) => {
            let n = test
                .bytes()
                .fold(23u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b)));
            let tenant = format!("01890a5d-5b00-7000-8000-{:012x}", n);
            let vae = format!("01890a5d-5b00-7001-8000-{:012x}", n);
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
    format!("01890a5d-ac9b-7{:03x}-8000-{:012x}", n & 0xfff, n)
}

fn field(name: &str, type_: &str) -> Value {
    json!({"name": name, "type": type_, "label": name, "description": name})
}

fn create(n: u32, class: &str, slug: &str, body: Value) -> Value {
    json!({"op": "create", "object_id": uuid(n), "class": class, "slug": slug, "body": body,
        "valid": {"from": "2026-01-01"}})
}

fn commit(a: &mut Adapter, changes: Value) -> Value {
    ok(a, "commit", json!({"branch": BRANCH, "changes": changes}))
}

fn tiers(medium_fee: &str) -> Value {
    json!({
        "name": "tiers", "description": "tiers by amount", "hit_policy": "first",
        "inputs": [{"name": "amount", "type": "decimal"}],
        "outputs": [{"name": "tier", "type": "text"}, {"name": "fee", "type": "decimal"}],
        "rows": [
            {"when": {"amount": "params.amount < 1000"}, "then": {"tier": "small", "fee": "5.00"}},
            {"when": {"amount": "params.amount < 10000"}, "then": {"tier": "medium", "fee": medium_fee}},
            {"when": {"amount": "-"}, "then": {"tier": "large", "fee": "50.00"}},
        ],
    })
}

/// A started adapter: the classes, the branch, a parcel and a carton, the sheet `audited`
/// (every object has the audit level `standard`) valid from 2026-01-01, the table `tiers` in two
/// versions (fee 20.00 from 2026-01-01, 25.00 from 2026-07-01) and the logic of the port.
fn start(a: &mut Adapter) {
    ok(a, "reset", json!({}));
    ok(a, "set_now", json!({"now": NOW}));
    let classes = json!([
        {
            "name": "Parcel", "namespace": "acme.work", "kind": "definition", "parent": "DataObject",
            "label": "Parcel", "description": "A parcel", "schema_version": 1,
            "fields": [field("amount", "decimal"), field("tier", "text"), field("fee", "decimal")],
            "ports": [{"name": "rate", "kind": "command", "description": "rate", "params": [],
                "impl": "acme.rating#rate", "permission": "rate"}],
        },
        {
            "name": "Carton", "namespace": "acme.work", "kind": "definition", "parent": "DataObject",
            "label": "Carton", "description": "A carton", "schema_version": 1,
            "fields": [field("amount", "decimal"), field("tier", "text")],
        },
    ]);
    ok(a, "load_genesis", json!({"classes": classes}));
    ok(a, "create_branch", json!({"name": BRANCH, "from": "main"}));
    let logic = json!({"name": "acme.rating", "abi": "1.0", "profile": "standard",
    "capabilities": ["commit", "read", "run"], "exports": ["rate"],
    "state": "committed", "tier": "host",
    "source": {"functions": {
        "rate": {"params": [], "body": [
            {"do": "read.get", "args": {"target": "self_id"}, "as": "o"},
            {"do": "run.decision", "args": {"table": format!("\"{TIERS_URI}\""),
                "inputs": {"amount": "o.fields.amount"}}, "as": "d"},
            {"do": "commit.update", "args": {"target": "self_id",
                "set": {"tier": "d.tier", "fee": "d.fee"}}},
            {"return": "d"}]},
    }}});
    commit(
        a,
        json!([
            create(50, "Logic", "acme-rating", logic),
            create(PARCEL, "Parcel", "p-1", json!({"amount": "2500"})),
            create(CARTON, "Carton", "c-1", json!({"amount": "10"})),
        ]),
    );
    commit(
        a,
        json!([create(TIERS, "DecisionTable", "tiers", tiers("20.00"))]),
    );
    let v1 = version_of(a, TIERS, None);
    commit(
        a,
        json!([{"op": "update", "object_id": uuid(TIERS), "base": v1,
            "body": {"rows": tiers("25.00")["rows"]},
            "valid": {"from": "2026-07-01", "kind": "supersede_from"}}]),
    );
    sheet(a, SHEET, "audited", "* {\n  audit_level: \"standard\";\n}");
}

fn sheet(a: &mut Adapter, n: u32, slug: &str, source: &str) {
    commit(
        a,
        json!([create(
            n,
            "GovernanceSheet",
            slug,
            json!({
            "name": format!("acme.{slug}"), "description": "rules", "layer": "tenant",
            "source": source})
        )]),
    );
}

fn version_of(a: &mut Adapter, n: u32, asof: Option<&str>) -> Value {
    let mut i = json!({"branch": BRANCH, "object_id": uuid(n)});
    if let Some(d) = asof {
        i["asof"] = json!(d);
    }
    ok(a, "read", i)["version_hash"].clone()
}

/// The cascade of an object: `{properties, bindings}`.
fn cascade(a: &mut Adapter, n: u32, extra: Value) -> Value {
    let mut i = json!({"branch": BRANCH, "object_id": uuid(n)});
    for (k, v) in extra.as_object().expect("object") {
        i[k] = v.clone();
    }
    ok(a, "cascade", i)
}

/// True when the sheet `audited` applies to the object.
fn audited(a: &mut Adapter, n: u32, extra: Value) -> bool {
    cascade(a, n, extra)["properties"]["audit_level"] == json!("standard")
}

fn attach(a: &mut Adapter, input: Value) -> Value {
    let mut i = input;
    i["branch"] = json!(BRANCH);
    ok(a, "attach_rule", i)
}

fn attach_fails(a: &mut Adapter, input: Value) -> BpaError {
    let mut i = input;
    i["branch"] = json!(BRANCH);
    fails(a, "attach_rule", i)
}

fn detach(a: &mut Adapter, attachment: &Value, at: Option<&str>) -> Value {
    let mut i = json!({"branch": BRANCH, "attachment": attachment});
    if let Some(d) = at {
        i["at"] = json!(d);
    }
    ok(a, "detach_rule", i)
}

fn scope_of(a: &mut Adapter, rule: &str, extra: Value) -> Value {
    let mut i = json!({"branch": BRANCH, "rule": rule});
    for (k, v) in extra.as_object().expect("object") {
        i[k] = v.clone();
    }
    ok(a, "rule_scope", i)
}

fn binding(a: &mut Adapter) -> Value {
    ok(a, "commit_info", json!({"branch": BRANCH}))["rule_binding"].clone()
}

/// The `RuleAttachmentEnded` events released and not yet acknowledged, acknowledged here.
fn ended_events(a: &mut Adapter) -> Vec<Value> {
    let all = ok(a, "outbox", json!({}))["effects"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let mine: Vec<Value> = all
        .into_iter()
        .filter(|e| e["type"] == json!("RuleAttachmentEnded"))
        .collect();
    let ids: Vec<Value> = mine.iter().map(|e| e["effect_id"].clone()).collect();
    if !ids.is_empty() {
        ok(a, "ack", json!({"effect_ids": ids}));
    }
    mine
}

fn decide(a: &mut Adapter, extra: Value) -> Result<Value, BpaError> {
    let mut i = json!({"branch": BRANCH, "table": TIERS_URI, "inputs": {"amount": "2500"}});
    for (k, v) in extra.as_object().expect("object") {
        i[k] = v.clone();
    }
    a.execute("decide_table", &i)
}

fn fee(a: &mut Adapter, extra: Value) -> Value {
    decide(a, extra).expect("decision")["outputs"]["fee"].clone()
}

#[test]
fn a_sheet_without_attachment_applies_as_the_standard_says() {
    for (backend, mut a) in adapters("unattached") {
        let a = &mut a;
        start(a);
        let sv = version_of(a, SHEET, None);
        let c = cascade(a, PARCEL, json!({}));
        assert_eq!(
            c["properties"]["audit_level"],
            json!("standard"),
            "{backend}"
        );
        assert_eq!(c["bindings"], json!([sv]), "{backend}");
        let sc = scope_of(a, SHEET_URI, json!({}));
        assert_eq!(sc["attached"], json!(false), "{backend}: {sc}");
        assert_eq!(sc["applies"], json!(true), "{backend}: {sc}");
        assert_eq!(sc["rule_class"], json!("GovernanceSheet"), "{backend}");
        assert_eq!(sc["rule_version"], sv, "{backend}");
        assert_eq!(sc["attachments"], json!([]), "{backend}");
        // before the sheet is valid it does not apply, attached or not
        let sc = scope_of(a, SHEET_URI, json!({"asof": "2025-12-31"}));
        assert_eq!(sc["applies"], json!(false), "{backend}: {sc}");
        let list = ok(a, "attachments", json!({"branch": BRANCH}));
        assert_eq!(list["attachments"], json!([]), "{backend}");
    }
}

#[test]
fn an_attached_sheet_is_effective_in_its_period_only() {
    for (backend, mut a) in adapters("period") {
        let a = &mut a;
        start(a);
        let sv = version_of(a, SHEET, None);
        let before = ok(a, "branch_info", json!({"branch": BRANCH}))["cseq"].clone();
        // FR-RULE-061 acceptance 1: attached from the next quarter, the sheet does not
        // apply today and applies at `asof` next quarter
        let att = attach(a, json!({"rule": SHEET_URI, "from": "2027-01-01"}));
        assert_eq!(att["rule"], json!(uuid(SHEET)), "{backend}");
        assert_eq!(att["valid_from"], json!("2027-01-01"), "{backend}");
        assert_eq!(att["valid_to"], Value::Null, "{backend}");
        assert!(!audited(a, PARCEL, json!({})), "{backend}");
        assert!(
            !audited(a, PARCEL, json!({"asof": "2026-12-31"})),
            "{backend}"
        );
        let c = cascade(a, PARCEL, json!({"asof": "2027-01-01"}));
        assert_eq!(
            c["properties"]["audit_level"],
            json!("standard"),
            "{backend}"
        );
        // the bindings name the sheet version and the attachment it applied through
        assert_eq!(
            c["bindings"],
            json!([sv, att["version"].clone()]),
            "{backend}"
        );
        // the class emits `BecameEffective` at the future start (STD-TIME-050)
        let due = ok(
            a,
            "due_effective",
            json!({"branch": BRANCH, "from": "2026-12-01", "to": "2027-12-31"}),
        );
        assert_eq!(
            due["segments"],
            json!([{"branch": BRANCH, "object_id": att["attachment"],
                "version_id": att["version"], "valid_from": "2027-01-01"}]),
            "{backend}"
        );
        // ... and from the transaction time of the commit that attached it: before that
        // commit the sheet was not attached and applied by its own validity
        assert!(audited(a, PARCEL, json!({"time": before})), "{backend}");
        // the query of the scope
        let sc = scope_of(a, &uuid(SHEET), json!({}));
        assert_eq!(sc["attached"], json!(true), "{backend}: {sc}");
        assert_eq!(sc["applies"], json!(false), "{backend}: {sc}");
        assert_eq!(sc["attachments"], json!([]), "{backend}: {sc}");
        let sc = scope_of(a, &uuid(SHEET), json!({"asof": "2027-02-01"}));
        assert_eq!(sc["applies"], json!(true), "{backend}: {sc}");
        assert_eq!(
            sc["attachments"][0]["attachment"], att["attachment"],
            "{backend}: {sc}"
        );
        assert_eq!(
            sc["attachments"][0]["valid_from"],
            json!("2027-01-01"),
            "{backend}"
        );
        // the list of attachments: none in force today, one in the history
        let list = ok(a, "attachments", json!({"branch": BRANCH}));
        assert_eq!(list["attachments"], json!([]), "{backend}");
        let list = ok(
            a,
            "attachments",
            json!({"branch": BRANCH, "rule": SHEET_URI, "history": true}),
        );
        let items = list["attachments"].as_array().expect("items");
        assert_eq!(items.len(), 1, "{backend}: {list}");
        assert_eq!(items[0]["in_force"], json!(false), "{backend}");
        assert_eq!(items[0]["version"], att["version"], "{backend}");
        // an attachment is an object of the branch: the other branch is not touched
        let main = ok(a, "attachments", json!({"branch": "main", "history": true}));
        assert_eq!(main["attachments"], json!([]), "{backend}");
    }
}

#[test]
fn a_time_boxed_attachment_ends_by_itself_and_emits_an_event() {
    for (backend, mut a) in adapters("timebox") {
        let a = &mut a;
        start(a);
        // FR-RULE-062 acceptance 1: an attachment for one day
        let att = attach(a, json!({"rule": SHEET_URI, "from": TODAY, "to": TOMORROW}));
        assert_eq!(att["valid_to"], json!(TOMORROW), "{backend}");
        assert!(audited(a, PARCEL, json!({})), "{backend}");
        assert!(!audited(a, PARCEL, json!({"asof": TOMORROW})), "{backend}");
        assert!(ended_events(a).is_empty(), "{backend}");
        // the timer of the end is not a segment start
        let due = ok(
            a,
            "due_effective",
            json!({"from": TODAY, "to": "2026-12-31"}),
        );
        assert_eq!(due["segments"], json!([]), "{backend}");
        let list = ok(a, "attachments", json!({"branch": BRANCH}));
        assert_eq!(
            list["attachments"][0]["valid_to"],
            json!(TOMORROW),
            "{backend}: {list}"
        );
        // the period ends: evaluation no longer includes the sheet, without further action
        ok(a, "set_now", json!({"now": "2026-11-03T00:00:01.000000Z"}));
        assert!(!audited(a, PARCEL, json!({})), "{backend}");
        let events = ended_events(a);
        assert_eq!(events.len(), 1, "{backend}: {events:?}");
        assert_eq!(events[0]["object_id"], att["attachment"], "{backend}");
        assert_eq!(events[0]["branch"], json!(BRANCH), "{backend}");
        assert_eq!(
            events[0]["payload"],
            json!({"rule": uuid(SHEET), "valid_to": TOMORROW}),
            "{backend}"
        );
        // the event is emitted once
        ok(a, "set_now", json!({"now": "2026-11-04T00:00:00.000000Z"}));
        assert!(ended_events(a).is_empty(), "{backend}");
        // the period stays in the history
        let list = ok(a, "attachments", json!({"branch": BRANCH, "history": true}));
        assert_eq!(
            list["attachments"][0]["valid_from"],
            json!(TODAY),
            "{backend}"
        );
        assert_eq!(
            list["attachments"][0]["in_force"],
            json!(false),
            "{backend}"
        );
        // a period must end after it starts
        let e = attach_fails(a, json!({"rule": SHEET_URI, "from": TODAY, "to": TODAY}));
        assert_eq!(e.code, "MODEL.INVALID_VALUE", "{backend}");
    }
}

#[test]
fn detaching_ends_the_period_and_keeps_the_history() {
    for (backend, mut a) in adapters("detach") {
        let a = &mut a;
        start(a);
        let att = attach(a, json!({"rule": SHEET_URI, "from": "2026-06-01"}));
        assert!(audited(a, PARCEL, json!({})), "{backend}");
        // detached from a future date: in force until then, a timer announces the end
        let d = detach(a, &att["attachment"], Some("2026-12-01"));
        assert_eq!(d["valid_to"], json!("2026-12-01"), "{backend}");
        assert_eq!(d["rule"], json!(uuid(SHEET)), "{backend}");
        assert!(audited(a, PARCEL, json!({})), "{backend}");
        assert!(
            audited(a, PARCEL, json!({"asof": "2026-11-30"})),
            "{backend}"
        );
        assert!(
            !audited(a, PARCEL, json!({"asof": "2026-12-01"})),
            "{backend}"
        );
        assert!(ended_events(a).is_empty(), "{backend}");
        // detached again from today: the end is reached, the event comes with the commit
        // and the timer of the later end finds nothing to announce
        let d = detach(a, &att["attachment"], None);
        assert_eq!(d["valid_to"], json!(TODAY), "{backend}");
        assert!(!audited(a, PARCEL, json!({})), "{backend}");
        assert!(
            audited(a, PARCEL, json!({"asof": "2026-11-01"})),
            "{backend}"
        );
        let events = ended_events(a);
        assert_eq!(events.len(), 1, "{backend}: {events:?}");
        assert_eq!(events[0]["payload"]["valid_to"], json!(TODAY), "{backend}");
        ok(a, "set_now", json!({"now": "2026-12-02T00:00:00.000000Z"}));
        assert!(ended_events(a).is_empty(), "{backend}");
        ok(a, "set_now", json!({"now": NOW}));
        let list = ok(a, "attachments", json!({"branch": BRANCH, "history": true}));
        let items = list["attachments"].as_array().expect("items");
        assert_eq!(items.len(), 1, "{backend}: {list}");
        assert_eq!(items[0]["valid_from"], json!("2026-06-01"), "{backend}");
        assert_eq!(items[0]["valid_to"], json!(TODAY), "{backend}");
        // nothing of the period is left at or after the date
        let e = fails(
            a,
            "detach_rule",
            json!({"branch": BRANCH, "attachment": att["attachment"], "at": "2026-11-20"}),
        );
        assert_eq!(e.code, "QRY.NOT_FOUND_AT_TIME", "{backend}");
        let e = fails(
            a,
            "detach_rule",
            json!({"branch": BRANCH, "attachment": uuid(PARCEL)}),
        );
        assert_eq!(e.code, "IAM.NOT_FOUND", "{backend}");
        // a period taken back from its start leaves the sheet attached and not applying
        let d = detach(a, &att["attachment"], Some("2026-06-01"));
        assert_eq!(d["valid_to"], json!("2026-06-01"), "{backend}");
        assert!(
            !audited(a, PARCEL, json!({"asof": "2026-08-01"})),
            "{backend}"
        );
        let sc = scope_of(a, SHEET_URI, json!({}));
        assert_eq!(sc["attached"], json!(true), "{backend}: {sc}");
        assert_eq!(sc["applies"], json!(false), "{backend}: {sc}");
        let events = ended_events(a);
        assert_eq!(events.len(), 1, "{backend}: {events:?}");
        assert_eq!(events[0]["payload"]["valid_to"], Value::Null, "{backend}");
        // a new attachment brings the sheet back
        attach(a, json!({"rule": SHEET_URI}));
        assert!(audited(a, PARCEL, json!({})), "{backend}");
    }
}

#[test]
fn an_attachment_is_scoped_to_vaes_branch_kinds_and_classes() {
    for (backend, mut a) in adapters("scope") {
        let a = &mut a;
        start(a);
        // FR-RULE-063 acceptance 1: scoped to the VAE `tokyo`, not applied in `hq`
        let tokyo = attach(
            a,
            json!({"rule": SHEET_URI, "from": "2026-01-01", "scope": {"vaes": ["tokyo"]}}),
        );
        assert!(
            audited(a, PARCEL, json!({"ctx": {"vae": "tokyo"}})),
            "{backend}"
        );
        assert!(
            !audited(a, PARCEL, json!({"ctx": {"vae": "hq"}})),
            "{backend}"
        );
        let sc = scope_of(a, SHEET_URI, json!({"vae": "tokyo"}));
        assert_eq!(sc["applies"], json!(true), "{backend}: {sc}");
        assert_eq!(
            sc["attachments"][0]["scope"],
            json!({"vaes": ["tokyo"]}),
            "{backend}: {sc}"
        );
        let sc = scope_of(a, SHEET_URI, json!({"vae": "hq"}));
        assert_eq!(sc["applies"], json!(false), "{backend}: {sc}");
        // the VAE of the engine is the default of the query
        let sc = scope_of(a, SHEET_URI, json!({}));
        assert_eq!(sc["applies"], json!(false), "{backend}: {sc}");
        // a second attachment to a set of classes on feature branches: the scopes of the
        // attachments in force add up
        let cartons = attach(
            a,
            json!({"rule": SHEET_URI, "from": "2026-01-01",
                "scope": {"classes": ["Carton"], "branch_kinds": ["feature"]}}),
        );
        assert!(
            audited(a, CARTON, json!({"ctx": {"vae": "hq"}})),
            "{backend}"
        );
        assert!(
            !audited(a, PARCEL, json!({"ctx": {"vae": "hq"}})),
            "{backend}"
        );
        assert!(
            !audited(
                a,
                CARTON,
                json!({"ctx": {"vae": "hq", "branch_kind": "release"}})
            ),
            "{backend}"
        );
        let c = cascade(a, CARTON, json!({"ctx": {"vae": "tokyo"}}));
        let mut both = [tokyo["version"].clone(), cartons["version"].clone()];
        both.sort_by_key(|v| v.as_str().map(str::to_string));
        assert_eq!(
            c["bindings"].as_array().expect("bindings")[1..],
            both[..],
            "{backend}: {c}"
        );
        let sc = scope_of(a, SHEET_URI, json!({"class": "Carton"}));
        assert_eq!(sc["applies"], json!(true), "{backend}: {sc}");
        assert_eq!(
            sc["attachments"].as_array().map(Vec::len),
            Some(2),
            "{backend}: {sc}"
        );
        let sc = scope_of(a, SHEET_URI, json!({"class": "Parcel"}));
        assert_eq!(sc["applies"], json!(false), "{backend}: {sc}");
        let sc = scope_of(
            a,
            SHEET_URI,
            json!({"class": "Carton", "branch_kind": "main"}),
        );
        assert_eq!(sc["applies"], json!(false), "{backend}: {sc}");
        // the scope of an attachment narrows the scope of the sheet, never widens it
        sheet(
            a,
            6,
            "parcels",
            "Parcel {\n  field_required: [\"tier\"];\n}",
        );
        attach(
            a,
            json!({"rule": uuid(6), "scope": {"classes": ["Carton", "Parcel"]}}),
        );
        let c = cascade(a, CARTON, json!({}));
        assert!(
            c["properties"].get("field_required").is_none(),
            "{backend}: {c}"
        );
        let c = cascade(a, PARCEL, json!({}));
        assert_eq!(
            c["properties"]["field_required"],
            json!(["tier"]),
            "{backend}"
        );
    }
}

#[test]
fn a_commit_binds_the_attachments_in_force() {
    for (backend, mut a) in adapters("binding") {
        let a = &mut a;
        start(a);
        sheet(
            a,
            6,
            "parcels",
            "Parcel {\n  field_required: [\"tier\"];\n}",
        );
        let audited_v = version_of(a, SHEET, None);
        let parcels_v = version_of(a, 6, None);
        // unattached sheets: the binding of the standard, without `attachments`
        commit(
            a,
            json!([create(
                30,
                "Parcel",
                "p-30",
                json!({"amount": "1", "tier": "small"})
            )]),
        );
        let b = binding(a);
        let mut sheets = vec![audited_v.clone(), parcels_v.clone()];
        sheets.sort_by_key(|v| v.as_str().map(str::to_string));
        let mut bound: Vec<Value> = b["sheets"].as_array().cloned().expect("sheets");
        bound.sort_by_key(|v| v.as_str().map(str::to_string));
        assert_eq!(bound, sheets, "{backend}: {b}");
        assert!(b.get("attachments").is_none(), "{backend}: {b}");
        // `parcels` attached from tomorrow: today's commits are not held to it
        let att = attach(a, json!({"rule": uuid(6), "from": TOMORROW}));
        commit(
            a,
            json!([create(31, "Parcel", "p-31", json!({"amount": "1"}))]),
        );
        let b = binding(a);
        assert_eq!(b["sheets"], json!([audited_v]), "{backend}: {b}");
        assert!(b.get("attachments").is_none(), "{backend}: {b}");
        // tomorrow the attachment is in force: the declaration is enforced, and the commit
        // records the sheet versions and the attachment version it applied through
        ok(a, "set_now", json!({"now": "2026-11-03T08:00:00.000000Z"}));
        let e = fails(
            a,
            "commit",
            json!({"branch": BRANCH, "changes": [
                create(32, "Parcel", "p-32", json!({"amount": "1"}))]}),
        );
        assert_eq!(e.code, "RULE.DECLARATION_UNSATISFIED", "{backend}");
        commit(
            a,
            json!([create(
                32,
                "Parcel",
                "p-32",
                json!({"amount": "1", "tier": "small"})
            )]),
        );
        let b = binding(a);
        let mut bound: Vec<Value> = b["sheets"].as_array().cloned().expect("sheets");
        bound.sort_by_key(|v| v.as_str().map(str::to_string));
        assert_eq!(bound, sheets, "{backend}: {b}");
        assert_eq!(
            b["attachments"],
            json!([att["version"].clone()]),
            "{backend}: {b}"
        );
        // a carton is outside the selector of the sheet, not outside the attachment: the
        // attachment is bound with the sheet, as the sheet is
        commit(
            a,
            json!([create(33, "Carton", "c-33", json!({"amount": "1"}))]),
        );
        let b = binding(a);
        assert_eq!(
            b["attachments"],
            json!([att["version"].clone()]),
            "{backend}: {b}"
        );
        // the validation preview evaluates the same attachments
        let e = fails(
            a,
            "validate",
            json!({"branch": BRANCH, "changes": [
                create(34, "Parcel", "p-34", json!({"amount": "1"}))]}),
        );
        assert_eq!(e.code, "RULE.DECLARATION_UNSATISFIED", "{backend}");
        // detached today: the next commit is free of the declaration and binds no attachment
        detach(a, &att["attachment"], None);
        commit(
            a,
            json!([create(35, "Parcel", "p-35", json!({"amount": "1"}))]),
        );
        let b = binding(a);
        assert_eq!(b["sheets"], json!([audited_v]), "{backend}: {b}");
        assert!(b.get("attachments").is_none(), "{backend}: {b}");
    }
}

/// The port call `rate` of the parcel as a named process.
fn rate(process: u32) -> Value {
    json!({"branch": BRANCH, "target": PARCEL_URI, "port": "rate", "params": {},
        "process": {"process_id": uuid(process), "initiator": ALICE}})
}

#[test]
fn an_attached_table_is_evaluated_through_its_attachment() {
    for (backend, mut a) in adapters("table") {
        let a = &mut a;
        start(a);
        let v1 = version_of(a, TIERS, Some("2026-03-01"));
        let v2 = version_of(a, TIERS, None);
        assert_ne!(v1, v2, "{backend}");
        // unattached: the version valid at asof (STD-LGS-040)
        assert_eq!(fee(a, json!({})), json!("25.00"), "{backend}");
        assert_eq!(
            fee(a, json!({"asof": "2026-03-01"})),
            json!("20.00"),
            "{backend}"
        );
        // attached from 2026-10-01 without a version: the table follows its own valid time
        // inside the period, and is not in force before it
        let plain = attach(a, json!({"rule": TIERS_URI, "from": "2026-10-01"}));
        assert_eq!(fee(a, json!({})), json!("25.00"), "{backend}");
        let e = decide(a, json!({"asof": "2026-09-30"})).expect_err("not in force");
        assert_eq!(e.code, "QRY.NOT_FOUND_AT_TIME", "{backend}");
        let sc = scope_of(a, TIERS_URI, json!({}));
        assert_eq!(sc["rule_class"], json!("DecisionTable"), "{backend}");
        assert_eq!(sc["applies"], json!(true), "{backend}: {sc}");
        let sc = scope_of(a, TIERS_URI, json!({"asof": "2026-09-30"}));
        assert_eq!(sc["applies"], json!(false), "{backend}: {sc}");
        // a time-boxed attachment of higher priority pins the earlier version for a month
        let pinned = attach(
            a,
            json!({"rule": TIERS_URI, "from": "2026-11-01", "to": "2026-12-01",
                "version": v1, "priority": 10, "scope": {"branch_kinds": ["feature"]}}),
        );
        assert_eq!(fee(a, json!({})), json!("20.00"), "{backend}");
        assert_eq!(
            fee(a, json!({"asof": "2026-10-15"})),
            json!("25.00"),
            "{backend}"
        );
        assert_eq!(
            fee(a, json!({"asof": "2026-12-01"})),
            json!("25.00"),
            "{backend}"
        );
        // outside the scope of the pinning attachment the other one decides
        assert_eq!(
            fee(a, json!({"ctx": {"branch_kind": "release"}})),
            json!("25.00"),
            "{backend}"
        );
        // a process evaluates through the attachment in force at its asof, and its commit
        // binds the table version and the attachment version
        let out = ok(a, "execute", rate(201));
        assert_eq!(out["result"]["fee"], json!("20.00"), "{backend}");
        let b = binding(a);
        assert_eq!(b["tables"], json!([v1]), "{backend}: {b}");
        assert_eq!(
            b["attachments"],
            json!([pinned["version"].clone()]),
            "{backend}: {b}"
        );
        let mut later = rate(202);
        later["ctx"] = json!({"asof": "2026-12-15"});
        let out = ok(a, "execute", later);
        assert_eq!(out["result"]["fee"], json!("25.00"), "{backend}");
        let b = binding(a);
        assert_eq!(b["tables"], json!([v2]), "{backend}: {b}");
        assert_eq!(
            b["attachments"],
            json!([plain["version"].clone()]),
            "{backend}: {b}"
        );
        let mut early = rate(203);
        early["ctx"] = json!({"asof": "2026-09-01"});
        let e = fails(a, "execute", early);
        assert_eq!(e.code, "QRY.NOT_FOUND_AT_TIME", "{backend}");
        // both detached today: the table stays attached and has no attachment in force
        detach(a, &pinned["attachment"], None);
        detach(a, &plain["attachment"], None);
        let e = decide(a, json!({})).expect_err("detached");
        assert_eq!(e.code, "QRY.NOT_FOUND_AT_TIME", "{backend}");
        assert_eq!(
            fee(a, json!({"asof": "2026-11-01"})),
            json!("20.00"),
            "{backend}"
        );
    }
}

#[test]
fn attachments_are_checked_at_the_commit() {
    for (backend, mut a) in adapters("checks") {
        let a = &mut a;
        start(a);
        let v1 = version_of(a, TIERS, Some("2026-03-01"));
        let sheet_v = version_of(a, SHEET, None);
        // the rule is a governance sheet or a decision table of the branch
        let e = attach_fails(a, json!({"rule": uuid(999)}));
        assert_eq!(e.code, "IAM.NOT_FOUND", "{backend}");
        let e = attach_fails(a, json!({"rule": PARCEL_URI}));
        assert_eq!(e.code, "IAM.NOT_FOUND", "{backend}");
        let att = attach(
            a,
            json!({"rule": SHEET_URI, "object_id": uuid(60), "slug": "att-60"}),
        );
        assert_eq!(att["attachment"], json!(uuid(60)), "{backend}");
        let raw = |n: u32, body: Value| {
            json!({"branch": BRANCH, "changes": [{"op": "create", "object_id": uuid(n),
                "class": "RuleAttachment", "slug": format!("att-{n}"), "body": body}]})
        };
        let e = fails(a, "commit", raw(61, json!({"rule": uuid(PARCEL)})));
        assert_eq!(e.code, "MODEL.REFERENCE_INVALID", "{backend}");
        // the rule of an attachment does not change
        let e = fails(
            a,
            "commit",
            json!({"branch": BRANCH, "changes": [{"op": "update", "object_id": uuid(60),
                "base": att["version"], "body": {"rule": uuid(TIERS)}}]}),
        );
        assert_eq!(e.code, "MODEL.INVALID_VALUE", "{backend}");
        // its scope may change from a date, as a new version of the attachment
        commit(
            a,
            json!([{"op": "update", "object_id": uuid(60), "base": att["version"],
                "body": {"scope": {"classes": ["Carton"]}},
                "valid": {"from": "2026-12-01", "kind": "supersede_from"}}]),
        );
        assert!(audited(a, PARCEL, json!({})), "{backend}");
        assert!(
            !audited(a, PARCEL, json!({"asof": "2026-12-01"})),
            "{backend}"
        );
        assert!(
            audited(a, CARTON, json!({"asof": "2026-12-01"})),
            "{backend}"
        );
        // scopes
        for scope in [
            json!({"branches": ["main"]}),
            json!({"vaes": []}),
            json!({"classes": ["Nowhere"]}),
            json!("tokyo"),
        ] {
            let e = attach_fails(a, json!({"rule": SHEET_URI, "scope": scope}));
            assert_eq!(e.code, "MODEL.INVALID_VALUE", "{backend}: {scope}");
        }
        let e = attach_fails(
            a,
            json!({"rule": TIERS_URI, "scope": {"classes": ["Parcel"]}}),
        );
        assert_eq!(e.code, "MODEL.INVALID_VALUE", "{backend}");
        // versions: a sheet follows its valid time; a table version belongs to the table
        let e = attach_fails(a, json!({"rule": SHEET_URI, "version": sheet_v}));
        assert_eq!(e.code, "MODEL.INVALID_VALUE", "{backend}");
        let e = attach_fails(a, json!({"rule": TIERS_URI, "version": sheet_v}));
        assert_eq!(e.code, "MODEL.INVALID_VALUE", "{backend}");
        attach(a, json!({"rule": TIERS_URI, "version": v1}));
        // dates
        let e = attach_fails(a, json!({"rule": SHEET_URI, "from": "next quarter"}));
        assert_eq!(e.code, "MODEL.INVALID_VALUE", "{backend}");
    }
}

#[test]
fn attachments_reach_a_protected_branch_through_a_change_set() {
    for (backend, mut a) in adapters("promote") {
        let a = &mut a;
        start(a);
        let att = attach(
            a,
            json!({"rule": SHEET_URI, "from": "2026-01-01", "scope": {"classes": ["Carton"]}}),
        );
        // the branch is merged into `main` through a change set (STD-VER-012): the
        // attachment arrives with the sheet it names
        let cs = uuid(70);
        ok(
            a,
            "change_set",
            json!({"action": "open", "id": cs, "source": BRANCH, "target": "main",
                "title": "promote"}),
        );
        ok(a, "change_set", json!({"action": "submit", "id": cs}));
        ok(
            a,
            "change_set",
            json!({"action": "approve", "id": cs, "approver": ALICE}),
        );
        ok(a, "change_set", json!({"action": "merge", "id": cs}));
        let on_main = |a: &mut Adapter, n: u32| {
            ok(
                a,
                "cascade",
                json!({"branch": "main", "object_id": uuid(n)}),
            )["properties"]["audit_level"]
                == json!("standard")
        };
        assert!(on_main(a, CARTON), "{backend}");
        assert!(!on_main(a, PARCEL), "{backend}");
        let list = ok(a, "attachments", json!({"branch": "main"}));
        assert_eq!(
            list["attachments"][0]["attachment"], att["attachment"],
            "{backend}: {list}"
        );
        // an attachment is a configuration asset: on a protected branch it is attached
        // and detached through a change set only
        let e = fails(
            a,
            "attach_rule",
            json!({"branch": "main", "rule": uuid(SHEET)}),
        );
        assert_eq!(e.code, "VER.CHANGE_SET_REQUIRED", "{backend}");
        let e = fails(
            a,
            "detach_rule",
            json!({"branch": "main", "attachment": att["attachment"]}),
        );
        assert_eq!(e.code, "VER.CHANGE_SET_REQUIRED", "{backend}");
        assert!(on_main(a, CARTON), "{backend}");
    }
}

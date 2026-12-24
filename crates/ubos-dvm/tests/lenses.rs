//! Schema evolution and lenses (PH-2 step 7b, DEC-107): STD-CLS-050, -060, -061 and -062
//! of BPA 1.0-rc11 beyond what the conformance vectors of the lens clauses run — the
//! rules of 1.0-rc11 that the vectors reach only through the Buk operations (a schema
//! version is never lowered; a lens stays in force when its `Lens` object ends; a one-way
//! lens makes its step irreversible), the persistence of the steps with the VAE, and the
//! classification without effect (`dry_run`).
//!
//! The fixture is neutral: a class `Customer` with one object and a working branch that
//! holds the lenses.
//!
//! Since BPA 1.0-rc12 (PH-3 step 2a, DEC-117): a field index is an index over the lensed
//! body, so a schema step with a lens is followed by the re-indexing of the class
//! (STD-CLS-061, findings LN-3 and DM-5) — the vectors declare no index.
//!
//! Every test runs on the in-memory store and, when `UBOS_TEST_DATABASE` names a
//! PostgreSQL connection string, on PostgreSQL as well (each test in its own VAE scope).

use serde_json::{Value, json};
use ubos_dvm::{Adapter, Engine};
use ubos_types::BpaError;

const NOW: &str = "2026-12-01T09:00:00.000000Z";
const BRANCH: &str = "feature/model";

fn scope(test: &str) -> (String, String) {
    let n = test
        .bytes()
        .fold(17u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b)));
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

fn field(name: &str, type_: &str) -> Value {
    json!({"name": name, "type": type_, "label": name, "description": name})
}

fn tier(values: &[&str]) -> Value {
    let mut f = field("tier", "enum");
    f["constraints"] = json!({"allowed_values": values});
    f
}

/// The class `Customer` at a schema version with the given fields.
fn customer(version: u32, fields: Vec<Value>) -> Value {
    json!({"name": "Customer", "namespace": "acme.crm", "kind": "definition",
           "parent": "DataObject", "label": "Customer", "description": "A customer",
           "schema_version": version, "fields": fields})
}

fn v1() -> Value {
    customer(
        1,
        vec![
            field("name", "text"),
            field("email", "text"),
            tier(&["gold", "silver", "bronze"]),
        ],
    )
}

fn v2_renamed() -> Value {
    customer(
        2,
        vec![
            field("name", "text"),
            field("email_address", "text"),
            tier(&["gold", "silver", "bronze"]),
        ],
    )
}

fn v2_tiers() -> Value {
    customer(
        2,
        vec![
            field("name", "text"),
            field("email", "text"),
            tier(&["premium", "bronze"]),
        ],
    )
}

fn rename() -> Value {
    json!({"class": "Customer", "from": 1, "to": 2,
           "ops": [{"op": "rename", "from": "email", "to": "email_address"}]})
}

fn merge_tiers() -> Value {
    json!({"class": "Customer", "from": 1, "to": 2, "one_way": true,
           "one_way_reason": "gold and silver both become premium",
           "ops": [{"op": "map_enum", "field": "tier",
                    "mapping": {"gold": "premium", "silver": "premium", "bronze": "bronze"}}]})
}

/// A VAE with the class at schema version 1, one customer on `main` and a branch.
fn start(a: &mut Adapter) {
    ok(a, "reset", json!({}));
    ok(a, "set_now", json!({"now": NOW}));
    ok(a, "load_genesis", json!({"classes": [v1()]}));
    ok(
        a,
        "commit",
        json!({"changes": [{"op": "create", "object_id": uuid(1), "class": "Customer",
            "slug": "acme", "body": {"name": "Acme", "email": "ap@acme.example", "tier": "gold"}}]}),
    );
    ok(a, "create_branch", json!({"name": BRANCH, "from": "main"}));
}

/// Commit a lens on the working branch and change the class with it.
fn change(a: &mut Adapter, lens: Value, decl: Value) -> Value {
    ok(
        a,
        "commit",
        json!({"branch": BRANCH, "changes": [{"op": "create", "object_id": uuid(50),
            "class": "Lens", "slug": "customer-lens", "body": lens}]}),
    );
    ok(
        a,
        "change_class",
        json!({"class": decl, "branch": BRANCH, "lens": uuid(50)}),
    )
}

fn read(a: &mut Adapter, n: u32, schema_version: Option<u32>) -> Value {
    let mut i = json!({"branch": "main", "object_id": uuid(n)});
    if let Some(v) = schema_version {
        i["schema_version"] = json!(v);
    }
    ok(a, "read", i)
}

#[test]
fn a_lens_stays_in_force_after_its_object_ends() {
    for (backend, mut a) in adapters("a_lens_stays_in_force_after_its_object_ends") {
        let a = &mut a;
        start(a);
        let r = change(a, rename(), v2_renamed());
        assert_eq!(r["classification"], "lens_required", "{backend}");
        assert_eq!(r["totality"]["total"], true, "{backend}");
        let lens = ok(a, "read", json!({"branch": BRANCH, "object_id": uuid(50)}));
        ok(
            a,
            "commit",
            json!({"branch": BRANCH, "changes": [{"op": "end", "object_id": uuid(50),
                "base": lens["version_hash"]}]}),
        );
        // the step keeps the lens it was made with: forward for the stored version …
        let now = read(a, 1, None);
        assert_eq!(now["body"]["email_address"], "ap@acme.example", "{backend}");
        assert_eq!(now["schema_version"], 2, "{backend}");
        // … and backward for a version written after the step
        ok(
            a,
            "commit",
            json!({"changes": [{"op": "create", "object_id": uuid(2), "class": "Customer",
                "slug": "globex", "body": {"name": "Globex", "email_address": "ap@globex.example"}}]}),
        );
        let old = read(a, 2, Some(1));
        assert_eq!(old["body"]["email"], "ap@globex.example", "{backend}");
        assert!(old["body"].get("email_address").is_none(), "{backend}");
    }
}

#[test]
fn the_schema_version_of_a_class_is_never_lowered() {
    for (backend, mut a) in adapters("the_schema_version_of_a_class_is_never_lowered") {
        let a = &mut a;
        start(a);
        change(a, rename(), v2_renamed());
        // loading the earlier declaration is refused and changes nothing (STD-CLS-050
        // since 1.0-rc12, finding LN-9); an earlier version of a Buk installed after a
        // revert leaves the class at its schema version (STD-PKG-031)
        let e = fails(a, "load_genesis", json!({"classes": [v1()]}));
        assert_eq!(e.code, "MODEL.INVALID_VALUE", "{backend}");
        assert_eq!(
            e.details.as_ref().expect("details")["current"],
            2,
            "{backend}"
        );
        let class = ok(
            a,
            "class_at",
            json!({"branch": "main", "class": "Customer"}),
        );
        assert!(
            class["fields"]["email_address"].is_object(),
            "{backend}: {class}"
        );
        assert!(class["fields"].get("email").is_none(), "{backend}");
        // versions are written in the later schema version and read in the earlier one
        ok(
            a,
            "commit",
            json!({"changes": [{"op": "create", "object_id": uuid(2), "class": "Customer",
                "slug": "globex", "body": {"name": "Globex", "email": "ap@globex.example"},
                "schema_version": 1}]}),
        );
        assert_eq!(
            read(a, 2, None)["body"]["email_address"],
            "ap@globex.example",
            "{backend}"
        );
        assert_eq!(
            read(a, 2, Some(1))["body"]["email"],
            "ap@globex.example",
            "{backend}"
        );
        // a changed declaration states the current schema version plus one
        let e = fails(
            a,
            "change_class",
            json!({"class": v2_renamed(), "branch": BRANCH}),
        );
        assert_eq!(e.code, "MODEL.INVALID_VALUE", "{backend}");
    }
}

#[test]
fn a_one_way_lens_makes_its_step_irreversible() {
    for (backend, mut a) in adapters("a_one_way_lens_makes_its_step_irreversible") {
        let a = &mut a;
        start(a);
        assert!(
            a.engine_mut()
                .schema_reversible("Customer", 1, None)
                .expect("reversible"),
            "{backend}"
        );
        change(a, merge_tiers(), v2_tiers());
        assert!(
            !a.engine_mut()
                .schema_reversible("Customer", 1, None)
                .expect("reversible"),
            "{backend}"
        );
        let steps = ok(a, "schema_steps", json!({"class": "Customer"}));
        assert_eq!(steps["steps"][0]["one_way"], true, "{backend}: {steps}");
        assert_eq!(steps["steps"][0]["schema_version"], 2, "{backend}");
        // forward the stored version reads in the new values; nothing reads backward
        assert_eq!(read(a, 1, None)["body"]["tier"], "premium", "{backend}");
        ok(
            a,
            "commit",
            json!({"changes": [{"op": "create", "object_id": uuid(2), "class": "Customer",
                "slug": "globex", "body": {"name": "Globex", "tier": "premium"}}]}),
        );
        let e = fails(
            a,
            "read",
            json!({"branch": "main", "object_id": uuid(2), "schema_version": 1}),
        );
        assert_eq!(e.code, "MODEL.LENS_REQUIRED", "{backend}");
    }
}

#[test]
fn the_steps_persist_with_the_vae() {
    for (backend, mut a) in adapters("the_steps_persist_with_the_vae") {
        start(&mut a);
        change(&mut a, rename(), v2_renamed());
        // a host reopens the VAE: declarations and steps come from the store
        let store = a.into_engine().store;
        let mut a = Adapter::from_engine(Engine::open_existing(store).expect("reopen"));
        ok(&mut a, "set_now", json!({"now": NOW}));
        let r = read(&mut a, 1, None);
        assert_eq!(r["body"]["email_address"], "ap@acme.example", "{backend}");
        assert_eq!(r["schema_version"], 2, "{backend}");
        // the stored version is as it was written: read in its own schema version
        let old = read(&mut a, 1, Some(1));
        assert_eq!(old["body"]["email"], "ap@acme.example", "{backend}");
        assert_eq!(old["version_hash"], r["version_hash"], "{backend}");
    }
}

#[test]
fn a_change_is_classified_without_effect() {
    for (backend, mut a) in adapters("a_change_is_classified_without_effect") {
        let a = &mut a;
        start(a);
        let r = ok(
            a,
            "change_class",
            json!({"class": v2_renamed(), "branch": BRANCH, "dry_run": true}),
        );
        assert_eq!(r["classification"], "lens_required", "{backend}");
        assert_eq!(r["effective"], false, "{backend}");
        assert_eq!(r["error"], "MODEL.LENS_REQUIRED", "{backend}");
        let class = ok(
            a,
            "class_at",
            json!({"branch": "main", "class": "Customer"}),
        );
        assert!(class["fields"]["email"].is_object(), "{backend}");
        assert_eq!(
            ok(a, "schema_steps", json!({}))["steps"],
            json!([]),
            "{backend}"
        );
        // the result of a change that takes effect has the members of the clause
        let r = change(a, rename(), v2_renamed());
        assert_eq!(r["from"], 1, "{backend}");
        assert_eq!(r["to"], 2, "{backend}");
        assert!(r.get("effective").is_none(), "{backend}");
        // an object that ends after the step: its end is written in the current schema
        // version, and the segment before it reads as before
        let head = read(a, 1, None);
        ok(
            a,
            "commit",
            json!({"changes": [{"op": "end", "object_id": uuid(1), "base": head["version_hash"],
                "valid": {"from": "2027-01-01"}}]}),
        );
        let before = read(a, 1, None);
        assert_eq!(
            before["body"]["email_address"], "ap@acme.example",
            "{backend}"
        );
    }
}

/// PH-3 part 5c (DEC-123): the member `ui` of a port says how a user interface presents
/// it — `hidden` keeps it out of generated user interfaces. A change of `ui` alone is an
/// annotation of the port, not a breaking change of the class; any other change of a
/// declared port stays breaking, and `ui.hidden` is a boolean.
#[test]
fn a_change_of_the_ui_member_of_a_port_is_an_annotation() {
    let with_port = |version: u32, port: Value| {
        let mut c = customer(
            version,
            vec![
                field("name", "text"),
                field("email", "text"),
                tier(&["gold", "silver", "bronze"]),
            ],
        );
        c["ports"] = json!([port]);
        c
    };
    let port = |ui: Option<Value>, description: &str| {
        let mut p = json!({"name": "remind", "kind": "command", "permission": "remind",
            "description": description, "params": []});
        if let Some(u) = ui {
            p["ui"] = u;
        }
        p
    };
    for (backend, mut a) in adapters("a_change_of_the_ui_member") {
        let a = &mut a;
        ok(a, "reset", json!({}));
        ok(a, "set_now", json!({"now": NOW}));
        ok(
            a,
            "load_genesis",
            json!({"classes": [with_port(1, port(None, "Send a reminder"))]}),
        );
        ok(a, "create_branch", json!({"name": BRANCH, "from": "main"}));
        let hidden = port(Some(json!({"hidden": true})), "Send a reminder");
        let r = ok(
            a,
            "change_class",
            json!({"class": with_port(2, hidden.clone()), "branch": BRANCH, "dry_run": true}),
        );
        assert_eq!(r["classification"], "additive", "{backend}: {r}");
        assert_eq!(
            r["changes"],
            json!([{"change": "annotation", "classification": "additive", "port": "remind"}]),
            "{backend}: {r}"
        );
        // `description` documents the port: with `ui` or alone it is an annotation too
        // (STD-CLS-050 since 1.0-rc13, finding LV-16)
        for changed in [
            port(Some(json!({"hidden": true})), "Remind"),
            port(None, "Remind"),
        ] {
            let r = ok(
                a,
                "change_class",
                json!({"class": with_port(2, changed), "branch": BRANCH, "dry_run": true}),
            );
            assert_eq!(
                r["changes"],
                json!([{"change": "annotation", "classification": "additive", "port": "remind"}]),
                "{backend}: {r}"
            );
        }
        // `ui` with an added parameter a call may leave out is additive
        let mut more = port(Some(json!({"label": "Remind"})), "Send a reminder");
        more["params"] = json!([{"name": "note", "type": "text", "label": "Note",
            "description": "Note", "required": false}]);
        let r = ok(
            a,
            "change_class",
            json!({"class": with_port(2, more), "branch": BRANCH, "dry_run": true}),
        );
        assert_eq!(
            r["changes"],
            json!([{"change": "port_params_added", "classification": "additive",
                "port": "remind", "params": ["note"]}]),
            "{backend}: {r}"
        );
        // another change of the port beside its annotations is breaking, as before
        let mut other = port(Some(json!({"hidden": true})), "Send a reminder");
        other["permission"] = json!("remind.all");
        let r = ok(
            a,
            "change_class",
            json!({"class": with_port(2, other), "branch": BRANCH, "dry_run": true}),
        );
        assert_eq!(r["classification"], "breaking", "{backend}: {r}");
        assert_eq!(r["changes"][0]["change"], "port_changed", "{backend}: {r}");
        // the change takes effect without a lens
        let r = ok(
            a,
            "change_class",
            json!({"class": with_port(2, hidden), "branch": BRANCH}),
        );
        assert_eq!((r["from"].as_u64(), r["to"].as_u64()), (Some(1), Some(2)));
        // `hidden` is a boolean
        let e = fails(
            a,
            "change_class",
            json!({"class": with_port(3, port(Some(json!({"hidden": "yes"})), "Send a reminder")),
                "branch": BRANCH, "dry_run": true}),
        );
        assert_eq!(e.code, "MODEL.INVALID_VALUE", "{backend}: {e}");
        // `label` is a non-empty text (STD-CLS-003 since 1.0-rc13)
        for label in [json!(7), json!("")] {
            let e = fails(
                a,
                "change_class",
                json!({"class": with_port(3, port(Some(json!({"label": label})), "Send a reminder")),
                    "branch": BRANCH, "dry_run": true}),
            );
            assert_eq!(e.code, "MODEL.INVALID_VALUE", "{backend}: {e}");
        }
    }
}

/// Finding F-9 of PH-2 step 6, decided by STD-EXPR-003: a validation whose result is
/// `null` — a rule that reads an absent field, as every rule over a field that a class
/// change added does on the versions stored before it — is not violated; a rule that is
/// false, or that cannot be evaluated, is (STD-LGS-030).
#[test]
fn a_validation_that_reads_an_absent_field_is_not_violated() {
    for (backend, mut a) in adapters("a_validation_that_reads_an_absent_field_is_not_violated") {
        let a = &mut a;
        ok(a, "reset", json!({}));
        ok(a, "set_now", json!({"now": NOW}));
        let mut class = v1();
        class["validations"] = json!([
            {"name": "not_its_email", "message": "the name of a customer is not its email",
             "rule": "this.email != this.name", "severity": "error"}]);
        ok(a, "load_genesis", json!({"classes": [class]}));
        let create = |n: u32, body: Value| {
            json!({"changes": [{"op": "create", "object_id": uuid(n), "class": "Customer",
                "slug": format!("c-{n}"), "body": body}]})
        };
        // `null != "Acme"` is `null`: not violated
        ok(a, "commit", create(1, json!({"name": "Acme"})));
        // a rule that is false is violated
        let e = fails(a, "commit", create(2, json!({"name": "x", "email": "x"})));
        assert_eq!(e.code, "RULE.VALIDATION_FAILED", "{backend}");
    }
}

#[test]
fn a_field_index_is_an_index_over_the_lensed_body() {
    for (backend, mut a) in adapters("a_field_index_is_an_index_over_the_lensed_body") {
        let a = &mut a;
        ok(a, "reset", json!({}));
        ok(a, "set_now", json!({"now": NOW}));
        ok(a, "load_genesis", json!({"classes": [v1()]}));
        ok(
            a,
            "declare_index",
            json!({"class": "Customer", "field": "tier"}),
        );
        for (n, tier) in [(1, "gold"), (2, "silver"), (3, "gold"), (4, "bronze")] {
            ok(
                a,
                "commit",
                json!({"changes": [{"op": "create", "object_id": uuid(n), "class": "Customer",
                    "slug": format!("c{n}"), "body": {"name": format!("C{n}"), "tier": tier}}]}),
            );
        }
        ok(a, "create_branch", json!({"name": BRANCH, "from": "main"}));
        // a scan of the class is over the budget: the queries below answer from the index
        ok(a, "set_limits", json!({"max_scan": 2}));
        let by_tier = |a: &mut Adapter, branch: &str, tier: &str| -> Vec<String> {
            let r = ok(
                a,
                "query",
                json!({"branch": branch, "from": "Customer",
                       "where": format!("this.tier == \"{tier}\"")}),
            );
            r["objects"]
                .as_array()
                .expect("objects")
                .iter()
                .map(|o| o.as_str().unwrap_or_default().to_string())
                .collect()
        };
        assert_eq!(by_tier(a, "main", "gold"), [uuid(1), uuid(3)], "{backend}");
        // the step maps gold to premium: the stored versions keep `gold`
        let lens = json!({"class": "Customer", "from": 1, "to": 2,
            "ops": [{"op": "map_enum", "field": "tier",
                     "mapping": {"gold": "premium", "silver": "silver", "bronze": "bronze"}}]});
        let decl = customer(
            2,
            vec![
                field("name", "text"),
                field("email", "text"),
                tier(&["premium", "silver", "bronze"]),
            ],
        );
        let r = change(a, lens, decl);
        assert_eq!(r["classification"], "lens_required", "{backend}: {r}");
        // the index is one over the lensed body, on every branch
        for branch in ["main", BRANCH] {
            assert_eq!(
                by_tier(a, branch, "premium"),
                [uuid(1), uuid(3)],
                "{backend} {branch}"
            );
            assert!(by_tier(a, branch, "gold").is_empty(), "{backend} {branch}");
            assert_eq!(
                by_tier(a, branch, "silver"),
                [uuid(2)],
                "{backend} {branch}"
            );
        }
        // a version written after the step is indexed as it is stored
        ok(
            a,
            "commit",
            json!({"changes": [{"op": "create", "object_id": uuid(5), "class": "Customer",
                "slug": "c5", "body": {"name": "C5", "tier": "premium"}}]}),
        );
        let first = ok(a, "read", json!({"branch": "main", "object_id": uuid(1)}));
        ok(
            a,
            "commit",
            json!({"changes": [{"op": "update", "object_id": uuid(1),
                "base": first["version_hash"], "body": {"tier": "bronze"}}]}),
        );
        assert_eq!(
            by_tier(a, "main", "premium"),
            [uuid(3), uuid(5)],
            "{backend}"
        );
        assert_eq!(
            by_tier(a, "main", "bronze"),
            [uuid(1), uuid(4)],
            "{backend}"
        );
        // a host reopens the VAE: the rebuilt index still serves
        let store = std::mem::replace(a, Adapter::new().expect("adapter"))
            .into_engine()
            .store;
        *a = Adapter::from_engine(Engine::open_existing(store).expect("reopen"));
        ok(a, "set_now", json!({"now": NOW}));
        ok(a, "set_limits", json!({"max_scan": 2}));
        assert_eq!(
            by_tier(a, "main", "premium"),
            [uuid(3), uuid(5)],
            "{backend}"
        );
    }
}

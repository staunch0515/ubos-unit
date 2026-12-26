//! Buk packages (PH-2 step 7c, DEC-107, DEC-108): STD-PKG-004, -020, -023, -030, -031 and
//! -040 of BPA 1.0-rc11 beyond what the conformance vectors run — what the kernel keeps
//! of its Buks with the VAE (trust, the Buk that declared a class, archives and what a
//! change set stages) when a host reopens it, that a staging which fails takes back what
//! its trial declared, and the record of a genesis Buk the node embeds.
//!
//! The fixture is neutral: a Buk `acme.gadgets` with one class, one view and one scenario,
//! and a Buk `acme.widgets` that depends on it, installed on a working branch.
//!
//! Every test runs on the in-memory store and, when `UBOS_TEST_DATABASE` names a
//! PostgreSQL connection string, on PostgreSQL as well (each test in its own VAE scope).

use serde_json::{Value, json};
use ubos_dvm::{Adapter, Engine};
use ubos_types::BpaError;

const NOW: &str = "2026-12-01T09:00:00.000000Z";
const BRANCH: &str = "feature/app";
const SEED: &str = "1111111111111111111111111111111111111111111111111111111111111111";
const PUBLISHER: &str = "did:web:gadgets.example";
const PUBLIC_KEY: &str = "0EqyMnQrtKs6E2i9RhXk5tAiSrcaAWuvhSCjMsl3hzc";
const MAKER: &str = "did:ubos:acme:01900000-0000-7000-8000-000000000020";
const CHECKER: &str = "did:ubos:acme:01900000-0000-7000-8000-000000000021";

fn scope(test: &str) -> (String, String) {
    let n = test
        .bytes()
        .fold(23u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b)));
    (
        format!("01890a5d-4c00-7002-8000-{:012x}", n),
        format!("01890a5d-4c00-7003-8000-{:012x}", n),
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
        .unwrap_or_else(|e| panic!("{op}: {e} {:?}", e.details))
}

fn fails(a: &mut Adapter, op: &str, input: Value) -> BpaError {
    match a.execute(op, &input) {
        Ok(v) => panic!("{op} gave {v}"),
        Err(e) => e,
    }
}

fn uuid(n: u32) -> String {
    format!("00000000-0000-4000-8000-{:012x}", n)
}

fn field(name: &str, required: bool) -> Value {
    let mut f = json!({"name": name, "type": "text", "label": name, "description": name});
    if required {
        f["required"] = json!(true);
    }
    f
}

fn class(name: &str, namespace: &str, schema_version: u32, fields: Vec<Value>) -> Value {
    json!({"name": name, "label": name, "namespace": namespace, "description": name,
           "parent": "DataObject", "kind": "definition", "schema_version": schema_version,
           "fields": fields})
}

fn manifest(name: &str, version: &str, dependencies: Value) -> Value {
    json!({"name": name, "publisher": PUBLISHER, "version": version, "abi": "^1.0",
           "namespaces": [name], "dependencies": dependencies, "licence": "Apache-2.0",
           "description": name})
}

fn archive(a: &mut Adapter, manifest: Value, items: Value) -> Value {
    let packed = ok(a, "buk_pack", json!({"manifest": manifest, "items": items}));
    ok(
        a,
        "buk_sign",
        json!({"archive": packed, "seed": SEED, "key_id": format!("{PUBLISHER}#k1")}),
    )
}

fn view() -> Value {
    json!({"path": "views/gadgets", "kind": "object", "content": {"object_id": uuid(0x900),
        "class": "View", "slug": "gadgets",
        "body": {"name": "acme.gadgets", "description": "All gadgets"}}})
}

fn scenario(body: Value) -> Value {
    json!({"path": "scenarios/create", "kind": "scenario", "content": {"name": "create",
        "steps": [{"do": "commit", "changes": [{"op": "create", "object_id": uuid(0x950),
            "class": "Gadget", "slug": "g-test", "body": body}]}]}})
}

/// `acme.gadgets` 1.0.0: the class `Gadget`, a view and a scenario that passes.
fn gadgets(a: &mut Adapter) -> Value {
    let items = json!([
        {"path": "classes/gadget", "kind": "class",
         "content": class("Gadget", "acme.gadgets", 1, vec![field("name", true)])},
        view(),
        scenario(json!({"name": "T"})),
    ]);
    archive(a, manifest("acme.gadgets", "1.0.0", json!([])), items)
}

fn setup(a: &mut Adapter) {
    ok(a, "set_now", json!({"now": NOW}));
    ok(a, "load_genesis", json!({"classes": []}));
    ok(
        a,
        "buk_trust",
        json!({"did": {"id": PUBLISHER,
            "keys": [{"key_id": format!("{PUBLISHER}#k1"), "public_key": PUBLIC_KEY}]}}),
    );
    ok(a, "create_branch", json!({"name": BRANCH, "from": "main"}));
}

fn merge(a: &mut Adapter, cs: &str) -> Value {
    ok(
        a,
        "change_set",
        json!({"action": "submit", "id": cs, "principal": MAKER}),
    );
    ok(
        a,
        "change_set",
        json!({"action": "approve", "id": cs, "approver": CHECKER}),
    );
    ok(a, "change_set", json!({"action": "merge", "id": cs}))
}

fn install(a: &mut Adapter, arch: &Value, with: Value, cs: u32) -> Value {
    let staged = ok(
        a,
        "buk_install",
        json!({"archive": arch, "with": with, "target": BRANCH, "change_set": uuid(cs),
               "principal": MAKER}),
    );
    merge(a, &uuid(cs));
    staged
}

fn gadget(n: u32, branch: &str) -> Value {
    json!({"branch": branch, "changes": [{"op": "create", "object_id": uuid(n),
        "class": "Gadget", "slug": format!("g-{n}"), "body": {"name": "x"}}]})
}

fn names(a: &mut Adapter, branch: &str) -> Vec<(String, String, String)> {
    ok(a, "buks", json!({"branch": branch}))["buks"]
        .as_array()
        .expect("buks")
        .iter()
        .map(|b| {
            let t = |k: &str| b[k].as_str().unwrap_or_default().to_string();
            (t("name"), t("version"), t("status"))
        })
        .collect()
}

#[test]
fn what_the_kernel_keeps_of_a_buk_survives_a_reopen() {
    for (backend, mut a) in adapters("what_the_kernel_keeps_of_a_buk_survives_a_reopen") {
        setup(&mut a);
        let arch = gadgets(&mut a);
        let staged = install(&mut a, &arch, json!([]), 1);
        assert_eq!(staged["loader"], "loader/acme-gadgets-1-0-0", "{backend}");
        assert_eq!(
            staged["plan"]["categories"]["classes"]["add"], 1,
            "{backend}"
        );
        ok(&mut a, "commit", gadget(0x800, BRANCH));
        // the class is in force where the record is (STD-PKG-020)
        let e = fails(&mut a, "commit", gadget(0x801, "main"));
        assert_eq!(e.code, "PKG.NOT_INSTALLED", "{backend}");
        // a host reopens the VAE: trust, class ownership and archives come from the store
        let store = a.into_engine().store;
        let mut a = Adapter::from_engine(Engine::open_existing(store).expect("reopen"));
        ok(&mut a, "set_now", json!({"now": NOW}));
        let e = fails(&mut a, "commit", gadget(0x801, "main"));
        assert_eq!(e.code, "PKG.NOT_INSTALLED", "{backend}");
        assert_eq!(
            e.details.expect("details")["buk"],
            "acme.gadgets",
            "{backend}"
        );
        ok(&mut a, "commit", gadget(0x802, BRANCH));
        assert_eq!(
            names(&mut a, BRANCH),
            vec![("acme.gadgets".into(), "1.0.0".into(), "installed".into())],
            "{backend}"
        );
        let origin = ok(
            &mut a,
            "buk_origin",
            json!({"branch": BRANCH, "class": "Gadget"}),
        );
        assert_eq!(origin["path"], "classes/gadget", "{backend}");
        // the record is written by the package operations only
        let rid = ubos_dvm::buk::record_id("acme.gadgets");
        let rec = ok(&mut a, "read", json!({"branch": BRANCH, "object_id": rid}));
        let e = fails(
            &mut a,
            "commit",
            json!({"branch": BRANCH, "changes": [{"op": "update", "object_id": rid,
                "base": rec["version_hash"], "body": {"status": "removed"}}]}),
        );
        assert_eq!(e.code, "IAM.DENIED", "{backend}");
        // an upgrade after the reopen: the stored archive is what it is compared with
        let items = json!([
            {"path": "classes/gadget", "kind": "class", "content": class("Gadget",
                "acme.gadgets", 2, vec![field("name", true), field("colour", false)])},
            scenario(json!({"name": "T", "colour": "red"})),
        ]);
        let v2 = archive(&mut a, manifest("acme.gadgets", "2.0.0", json!([])), items);
        let staged = install(&mut a, &v2, json!([]), 2);
        assert_eq!(staged["action"], "upgrade", "{backend}");
        assert_eq!(staged["plan"]["from_version"], "1.0.0", "{backend}");
        // the view the new version no longer ships is ended
        assert_eq!(
            staged["plan"]["categories"]["views"]["remove"], 1,
            "{backend}"
        );
        assert_eq!(names(&mut a, BRANCH)[0].1, "2.0.0", "{backend}");
        // one revert of the change set returns the earlier version (STD-PKG-031)
        ok(&mut a, "revert", json!({"change_set": uuid(2)}));
        assert_eq!(names(&mut a, BRANCH)[0].1, "1.0.0", "{backend}");
    }
}

#[test]
fn a_staging_that_fails_takes_back_what_its_trial_declared() {
    for (backend, mut a) in adapters("a_staging_that_fails_takes_back_what_its_trial_declared") {
        setup(&mut a);
        // the scenario writes a gadget without its required name
        let items = json!([
            {"path": "classes/gadget", "kind": "class",
             "content": class("Gadget", "acme.gadgets", 1, vec![field("name", true)])},
            view(),
            scenario(json!({})),
        ]);
        let arch = archive(&mut a, manifest("acme.gadgets", "1.0.0", json!([])), items);
        let e = fails(
            &mut a,
            "buk_install",
            json!({"archive": arch, "target": BRANCH, "change_set": uuid(1), "principal": MAKER}),
        );
        assert_eq!(e.code, "PKG.VALIDATION_FAILED", "{backend}");
        let findings = e.details.expect("details")["findings"].clone();
        assert_eq!(findings[0]["scenario"], "create", "{backend}");
        assert_eq!(findings[0]["buk"], "acme.gadgets", "{backend}");
        // nothing is staged, and the class of the trial is not declared
        assert!(names(&mut a, BRANCH).is_empty(), "{backend}");
        assert!(
            a.execute(
                "branch_info",
                &json!({"branch": "loader/acme-gadgets-1-0-0"})
            )
            .is_err(),
            "{backend}"
        );
        assert!(a.engine_mut().registry.decl("Gadget").is_err(), "{backend}");
        let e = fails(&mut a, "commit", gadget(0x800, BRANCH));
        assert!(!e.code.starts_with("PKG."), "{backend}: {}", e.code);
        // the declarations a host reads at the next start are those before the trial
        let store = a.into_engine().store;
        let mut a = Adapter::from_engine(Engine::open_existing(store).expect("reopen"));
        assert!(a.engine_mut().registry.decl("Gadget").is_err(), "{backend}");
        // the corrected archive is installed
        ok(&mut a, "set_now", json!({"now": NOW}));
        let arch = gadgets(&mut a);
        install(&mut a, &arch, json!([]), 2);
        ok(&mut a, "commit", gadget(0x800, BRANCH));
    }
}

#[test]
fn a_buk_is_removed_after_its_dependents() {
    for (backend, mut a) in adapters("a_buk_is_removed_after_its_dependents") {
        setup(&mut a);
        let base = gadgets(&mut a);
        let items = json!([{"path": "classes/widget", "kind": "class",
            "content": class("Widget", "acme.widgets", 1, vec![field("name", true)])}]);
        let deps = json!([{"name": "acme.gadgets", "range": "^1.0.0"}]);
        let widgets = archive(&mut a, manifest("acme.widgets", "1.0.0", deps), items);
        // the dependency given with the Buk is installed by the same change set, before it
        let staged = install(&mut a, &widgets, json!([base]), 1);
        assert_eq!(
            staged["plan"]["also"][0]["buk"], "acme.gadgets",
            "{backend}"
        );
        assert_eq!(names(&mut a, BRANCH).len(), 2, "{backend}");
        let e = fails(
            &mut a,
            "buk_remove",
            json!({"buk": "acme.gadgets", "target": BRANCH, "change_set": uuid(2)}),
        );
        assert_eq!(e.code, "PKG.DEPENDENTS_EXIST", "{backend}");
        assert_eq!(
            e.details.expect("details")["dependents"][0]["buk"],
            "acme.widgets",
            "{backend}"
        );
        let widget = json!({"branch": BRANCH, "changes": [{"op": "create",
            "object_id": uuid(0x810), "class": "Widget", "slug": "w", "body": {"name": "w"}}]});
        ok(&mut a, "commit", widget);
        ok(
            &mut a,
            "buk_remove",
            json!({"buk": "acme.widgets", "target": BRANCH, "change_set": uuid(3),
                   "principal": MAKER}),
        );
        merge(&mut a, &uuid(3));
        // the data of the removed Buk stays readable and is read-only
        ok(
            &mut a,
            "read",
            json!({"branch": BRANCH, "object_id": uuid(0x810)}),
        );
        let more = json!({"branch": BRANCH, "changes": [{"op": "create",
            "object_id": uuid(0x811), "class": "Widget", "slug": "w2", "body": {"name": "w"}}]});
        let e = fails(&mut a, "commit", more);
        assert_eq!(e.code, "PKG.NOT_INSTALLED", "{backend}");
        assert_eq!(
            e.details.expect("details")["status"],
            "removed",
            "{backend}"
        );
        // the Buk it depended on is removed after it
        ok(
            &mut a,
            "buk_remove",
            json!({"buk": "acme.gadgets", "target": BRANCH, "change_set": uuid(4)}),
        );
        merge(&mut a, &uuid(4));
        assert!(
            names(&mut a, BRANCH).iter().all(|b| b.2 == "removed"),
            "{backend}"
        );
    }
}

#[test]
fn the_node_records_its_genesis_buks_as_installation_records() {
    for (backend, mut a) in adapters("the_node_records_its_genesis_buks_as_installation_records") {
        ok(&mut a, "set_now", json!({"now": NOW}));
        let party = class("Party", "ubos.ontology", 1, vec![field("name", true)]);
        ok(&mut a, "load_genesis", json!({"classes": [party]}));
        let input = json!({"name": "ontology", "version": "0.1.0", "publisher": "ubos",
            "archive_root": format!("sha256:{}", "ab".repeat(32)),
            "description": "The party core", "classes": [party]});
        let r = ok(&mut a, "buk_genesis", input.clone());
        assert_eq!(r["status"], "installed", "{backend}");
        // the second installation changes nothing (FR-PKG-072)
        let r = ok(&mut a, "buk_genesis", input.clone());
        assert_eq!(r["status"], "present", "{backend}");
        let info = ok(&mut a, "buk_info", json!({"buk": "ontology"}));
        assert_eq!(info["genesis"], true, "{backend}");
        assert_eq!(info["classes"]["Party"], 1, "{backend}");
        assert_eq!(
            info["uri"], "ubos://acme/BukInstallation/buk-ontology",
            "{backend}"
        );
        let origin = ok(&mut a, "buk_origin", json!({"class": "Party"}));
        assert_eq!(origin["buk"], "ontology", "{backend}");
        // the classes of a genesis Buk are not gated: they are in force on every branch
        ok(
            &mut a,
            "create_branch",
            json!({"name": BRANCH, "from": "main"}),
        );
        let person = json!({"branch": BRANCH, "changes": [{"op": "create",
            "object_id": uuid(0x820), "class": "Party", "slug": "p", "body": {"name": "p"}}]});
        ok(&mut a, "commit", person);
        // another content under the same name is not installed over it (STD-PKG-032, PH-3)
        let mut other = input;
        other["archive_root"] = json!(format!("sha256:{}", "cd".repeat(32)));
        let e = fails(&mut a, "buk_genesis", other);
        assert_eq!(e.code, "TXN.ALREADY_EXISTS", "{backend}");
    }
}

/// The signer of a verification record (PH-2 step 22b; IF-DVM-073; FG-3, PK-11): the
/// caller names it, a VAE admits the record only from a verifier it trusts, and a host
/// does not trust a node that keeps the public key of the conformance convention.
#[test]
fn a_verification_record_is_signed_by_the_signer_the_caller_names() {
    const VERIFIER: &str = "did:web:ci.gadgets.example";
    const VERIFIER_SEED: &str = "2222222222222222222222222222222222222222222222222222222222222222";
    for (backend, mut a) in adapters("a_verification_record_is_signed_by_the_signer") {
        setup(&mut a);
        let arch = gadgets(&mut a);
        let stage = |a: &mut Adapter, rec: &Value, cs: u32| {
            a.execute(
                "buk_install",
                &json!({"archive": arch, "target": "main", "change_set": uuid(cs),
                    "principal": MAKER, "verifications": [rec]}),
            )
        };
        // a signer is a DID and a key; the key identifier is one of the DID
        for signer in [
            json!({"did": VERIFIER}),
            json!({"did": "ci", "key": VERIFIER_SEED}),
            json!({"did": VERIFIER, "key": VERIFIER_SEED, "key_id": "did:web:other#k1"}),
        ] {
            let e = fails(
                &mut a,
                "buk_verify",
                json!({"archive": arch, "signer": signer}),
            );
            assert_eq!(e.code, "MODEL.INVALID_VALUE", "{backend}");
        }
        let signer = json!({"did": VERIFIER, "key": VERIFIER_SEED});
        let rec = ok(
            &mut a,
            "buk_verify",
            json!({"archive": arch, "signer": signer}),
        );
        assert_eq!(rec["status"], "verified", "{backend} {rec}");
        assert_eq!(rec["verified_by"], VERIFIER, "{backend}");
        assert_eq!(rec["signature"]["signer"], VERIFIER, "{backend}");
        assert_eq!(
            rec["signature"]["key_id"],
            format!("{VERIFIER}#k1"),
            "{backend}"
        );
        // the same inputs give the same record
        let again = ok(
            &mut a,
            "buk_verify",
            json!({"archive": arch, "signer": signer}),
        );
        assert_eq!(again, rec, "{backend}");
        // not admitted while the VAE does not trust the verifier
        let e = stage(&mut a, &rec, 1).expect_err("an untrusted verifier");
        assert_eq!(e.code, "PKG.NOT_VERIFIED", "{backend}");
        let public = ubos_types::addr::b64u(&ubos_crypto::ed25519_public(
            &ubos_crypto::unhex32(&json!(VERIFIER_SEED), "seed").expect("seed"),
        ));
        ok(
            &mut a,
            "buk_trust",
            json!({"role": "verifier", "did": {"id": VERIFIER,
                "keys": [{"key_id": format!("{VERIFIER}#k1"), "public_key": public}]}}),
        );
        // a record of the node with the key of the convention: admitted by the
        // conformance adapter, not by a host
        let own = ok(&mut a, "buk_verify", json!({"archive": arch}));
        a.engine_mut().convention_verifier = false;
        let e = stage(&mut a, &own, 2).expect_err("the public key of the convention");
        assert_eq!(e.code, "PKG.NOT_VERIFIED", "{backend}");
        // the record of the trusted verifier is admitted
        let staged = stage(&mut a, &rec, 3).unwrap_or_else(|e| panic!("{backend}: {e}"));
        assert_eq!(staged["plan"]["action"], "install", "{backend} {staged}");
    }
}

// ---- VER-CONF-8431 (FR-PKG-044, STD-PKG-031): the rollback of an upgrade with a lens ----

fn seed_item(body: Value) -> Value {
    json!({"path": "seeds/one", "kind": "seed", "content": {"object_id": uuid(0x910),
        "class": "Gadget", "slug": "g-one", "body": body, "valid": {"from": "2026-01-01"},
        "branch_kinds": ["main", "feature"]}})
}

/// A lens of `Gadget` and the migration that names it.
fn lens_items(to: u32, lens: Value) -> Vec<Value> {
    let path = format!("lenses/gadget-{to}");
    vec![
        json!({"path": path, "kind": "object", "content": {"object_id": uuid(0x920 + to),
            "class": "Lens", "slug": format!("gadget-{to}"), "body": lens}}),
        json!({"path": format!("migrations/gadget-{to}"), "kind": "migration",
            "content": {"class": "Gadget", "from": to - 1, "to": to, "lens": path}}),
    ]
}

/// `acme.gadgets` with the class at schema version 1 (`name`) or 2, which adds the
/// required `grade`; a lens fills it with `b` and is declared one-way or not.
fn gadgets_at(a: &mut Adapter, version: &str, schema: u32, one_way: bool) -> Value {
    let mut fields = vec![field("name", true)];
    let mut body = json!({"name": "One"});
    let mut items = Vec::new();
    if schema >= 2 {
        fields.push(field("grade", true));
        body["grade"] = json!("a");
        let mut lens = json!({"class": "Gadget", "from": 1, "to": 2,
            "ops": [{"op": "default", "field": "grade", "value": "b"}]});
        if one_way {
            lens["one_way"] = json!(true);
            lens["one_way_reason"] = json!("grades are given by hand after the upgrade");
        }
        items.extend(lens_items(2, lens));
    }
    let mut test = body.clone();
    test["name"] = json!("T");
    items.push(json!({"path": "classes/gadget", "kind": "class",
        "content": class("Gadget", "acme.gadgets", schema, fields)}));
    items.push(seed_item(body));
    items.push(scenario(test));
    archive(
        a,
        manifest("acme.gadgets", version, json!([])),
        json!(items),
    )
}

fn read_on(a: &mut Adapter, n: u32, schema: Option<u32>) -> Value {
    let mut i = json!({"branch": BRANCH, "object_id": uuid(n)});
    if let Some(v) = schema {
        i["schema_version"] = json!(v);
    }
    ok(a, "read", i)
}

/// FR-PKG-044 (acceptance 1), STD-PKG-031: an upgrade that adds a required field with a
/// lens and changes a seed is reverted by one revert of its change set. The record names
/// the earlier version and its schema versions again; the seed and the record written
/// under the earlier version are the stored versions they were; the schema version of the
/// class is not lowered, so the ten records written under the new schema stay readable,
/// in the new schema version as stored and in the earlier one through the lens. An
/// upgrade that ships a one-way lens states `reversible: false` and its revert is refused.
#[test]
fn an_upgrade_with_a_lens_is_rolled_back_and_its_data_stays_readable() {
    for (backend, mut a) in adapters("an_upgrade_with_a_lens_is_rolled_back") {
        setup(&mut a);
        let v1 = gadgets_at(&mut a, "1.0.0", 1, false);
        install(&mut a, &v1, json!([]), 1);
        ok(&mut a, "commit", gadget(0x800, BRANCH));
        let rid = ubos_dvm::buk::record_id("acme.gadgets");
        let before = (
            read_on(&mut a, 0x800, None),
            read_on(&mut a, 0x910, None),
            ok(&mut a, "read", json!({"branch": BRANCH, "object_id": rid}))["body"].clone(),
        );
        assert_eq!(before.2["classes"], json!({"Gadget": 1}), "{backend}");

        let v2 = gadgets_at(&mut a, "2.0.0", 2, false);
        let staged = install(&mut a, &v2, json!([]), 2);
        assert_eq!(staged["action"], "upgrade", "{backend}");
        assert_ne!(staged["plan"]["reversible"], false, "{backend}");
        assert_eq!(
            read_on(&mut a, 0x800, None)["body"],
            json!({"name": "x", "grade": "b"}),
            "{backend}: read through the lens"
        );
        assert_eq!(
            read_on(&mut a, 0x910, None)["body"],
            json!({"name": "One", "grade": "a"}),
            "{backend}: the seed of 2.0.0"
        );
        for n in 1..=10u32 {
            ok(
                &mut a,
                "commit",
                json!({"branch": BRANCH, "changes": [{"op": "create", "object_id": uuid(0x810 + n),
                    "class": "Gadget", "slug": format!("new-{n}"),
                    "body": {"name": format!("new {n}"), "grade": "c"}}]}),
            );
        }

        // the rollback: one revert commit
        let r = ok(&mut a, "revert", json!({"change_set": uuid(2)}));
        assert_eq!(
            r["commits"].as_array().map(Vec::len),
            Some(1),
            "{backend}: {r}"
        );
        assert_eq!(names(&mut a, BRANCH)[0].1, "1.0.0", "{backend}");
        let rec = ok(&mut a, "read", json!({"branch": BRANCH, "object_id": rid}))["body"].clone();
        assert_eq!(rec["classes"], json!({"Gadget": 1}), "{backend}");
        assert_eq!(rec["archive_root"], before.2["archive_root"], "{backend}");
        let info = ok(
            &mut a,
            "buk_info",
            json!({"branch": BRANCH, "buk": "acme.gadgets"}),
        );
        let mut paths: Vec<&str> = info["items"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|x| x["path"].as_str())
            .collect();
        paths.sort_unstable();
        assert_eq!(
            paths,
            ["classes/gadget", "scenarios/create", "seeds/one"],
            "{backend}: the content of 1.0.0"
        );
        // the versions stored before the upgrade are the heads again
        for (n, was) in [(0x800, &before.0), (0x910, &before.1)] {
            let now = read_on(&mut a, n, Some(1));
            assert_eq!(now["version_hash"], was["version_hash"], "{backend}");
            assert_eq!(now["body"], was["body"], "{backend}: as it was written");
        }
        // the schema version of the class is not lowered (STD-PKG-031)
        assert_eq!(
            a.engine_mut().registry.schema_version("Gadget").ok(),
            Some(2),
            "{backend}"
        );
        assert_eq!(
            read_on(&mut a, 0x910, None)["body"],
            json!({"name": "One", "grade": "b"}),
            "{backend}: the seed of 1.0.0 through the lens"
        );
        // FR-PKG-044 acceptance 1: the ten records remain readable
        for n in 1..=10u32 {
            let name = format!("new {n}");
            assert_eq!(
                read_on(&mut a, 0x810 + n, None)["body"],
                json!({"name": name, "grade": "c"}),
                "{backend}"
            );
            // … and in the schema version of 1.0.0 through the lens, backward: a value
            // other than the default of the lens is kept (STD-CLS-060)
            let old = read_on(&mut a, 0x810 + n, Some(1));
            assert_eq!(old["schema_version"], 1, "{backend}");
            assert_eq!(old["body"]["name"], json!(name), "{backend}");
        }
        // a client of 1.0.0 writes in its schema version
        ok(
            &mut a,
            "commit",
            json!({"branch": BRANCH, "changes": [{"op": "create", "object_id": uuid(0x801),
                "class": "Gadget", "slug": "g-2049", "schema_version": 1,
                "body": {"name": "y"}}]}),
        );
        assert_eq!(
            read_on(&mut a, 0x801, None)["body"],
            json!({"name": "y", "grade": "b"}),
            "{backend}"
        );
        assert_eq!(
            read_on(&mut a, 0x801, Some(1))["body"],
            json!({"name": "y"}),
            "{backend}: read back in its schema version"
        );
    }
    // an upgrade that ships a one-way lens is not reverted
    for (backend, mut a) in adapters("an_upgrade_with_a_one_way_lens_is_not_rolled_back") {
        setup(&mut a);
        let v1 = gadgets_at(&mut a, "1.0.0", 1, false);
        install(&mut a, &v1, json!([]), 1);
        ok(&mut a, "commit", gadget(0x800, BRANCH));
        let v2 = gadgets_at(&mut a, "2.0.0", 2, true);
        let staged = install(&mut a, &v2, json!([]), 2);
        assert_eq!(staged["plan"]["reversible"], false, "{backend}");
        assert_eq!(names(&mut a, BRANCH)[0].1, "2.0.0", "{backend}");
        let e = fails(&mut a, "revert", json!({"change_set": uuid(2)}));
        assert_eq!(e.code, "MODEL.LENS_REQUIRED", "{backend}");
        assert_eq!(names(&mut a, BRANCH)[0].1, "2.0.0", "{backend}");
        assert_eq!(
            read_on(&mut a, 0x800, None)["body"],
            json!({"name": "x", "grade": "b"}),
            "{backend}: the data stays readable"
        );
    }
}

// ---- PH-3 step 6b (DEC-124; finding PK-3, STD-PKG-020): the merge of a Buk change set on
// a protected line is one step of the store ----

/// What a line shows of a Buk: its head, its Buks, whether the class is declared and how
/// the object of the earlier version reads.
fn line(a: &mut Adapter, branch: &str, cs: &str) -> Value {
    let head = ok(a, "branch_info", json!({"branch": branch}))["head"].clone();
    // the version of the class in force: 2 once it has the field of 2.0.0
    let class = a
        .execute("class_at", &json!({"branch": branch, "class": "Gadget"}))
        .map(|c| {
            json!(if c.to_string().contains("colour") {
                2
            } else {
                1
            })
        })
        .unwrap_or(Value::Null);
    let state = ok(a, "change_set", json!({"action": "get", "id": cs}))["state"].clone();
    json!({"head": head, "buks": names(a, branch), "class": class, "change_set": state})
}

#[test]
fn an_upgrade_merge_on_a_protected_line_applies_whole_or_not_at_all() {
    for (backend, mut a) in adapters("an_upgrade_merge_applies_whole_or_not_at_all") {
        setup(&mut a);
        // 1.0.0 verified and installed on `main`, with one gadget
        let v1 = gadgets(&mut a);
        let rec = ok(&mut a, "buk_verify", json!({"archive": v1}));
        ok(
            &mut a,
            "buk_install",
            json!({"archive": v1, "target": "main", "change_set": uuid(1),
                "principal": MAKER, "verifications": [rec]}),
        );
        merge(&mut a, &uuid(1));
        ok(&mut a, "commit", gadget(0x800, "main"));
        // 2.0.0 adds a field to the class and drops the view
        let items = json!([
            {"path": "classes/gadget", "kind": "class", "content": class("Gadget",
                "acme.gadgets", 2, vec![field("name", true), field("colour", false)])},
            scenario(json!({"name": "T", "colour": "red"})),
        ]);
        let v2 = archive(&mut a, manifest("acme.gadgets", "2.0.0", json!([])), items);
        let rec = ok(&mut a, "buk_verify", json!({"archive": v2, "previous": v1}));
        let staged = ok(
            &mut a,
            "buk_install",
            json!({"archive": v2, "target": "main", "change_set": uuid(2),
                "principal": MAKER, "verifications": [rec]}),
        );
        assert_eq!(staged["action"], "upgrade", "{backend} {staged}");
        let cs = uuid(2);
        ok(
            &mut a,
            "change_set",
            json!({"action": "submit", "id": cs, "principal": MAKER}),
        );
        ok(
            &mut a,
            "change_set",
            json!({"action": "approve", "id": cs, "approver": CHECKER}),
        );
        let before = line(&mut a, "main", &cs);
        assert_eq!(before["class"], 1, "{backend} {before}");
        assert_eq!(before["change_set"], "approved", "{backend} {before}");
        // the store stops answering after the trial passed and the merge commit, the
        // class change and the applying commit were written
        a.engine_mut().fail_at = Some("buk.merge.applied".into());
        let e = fails(&mut a, "change_set", json!({"action": "merge", "id": cs}));
        assert_eq!(e.code, "NOD.STORAGE_UNAVAILABLE", "{backend} {e}");
        // nothing of the upgrade is there: the head, the installation record, the class
        // and the change set are as they were
        assert_eq!(line(&mut a, "main", &cs), before, "{backend}");
        let e = fails(
            &mut a,
            "commit",
            json!({"branch": "main", "changes": [{"op": "create", "object_id": uuid(0x810),
                "class": "Gadget", "slug": "g-colour", "body": {"name": "x", "colour": "red"}}]}),
        );
        assert_eq!(e.code, "MODEL.INVALID_VALUE", "{backend} {e}");
        // and a host that reopens the VAE finds the same
        let store = a.into_engine().store;
        let mut a = Adapter::from_engine(Engine::open_existing(store).expect("reopen"));
        ok(&mut a, "set_now", json!({"now": NOW}));
        assert_eq!(
            line(&mut a, "main", &cs),
            before,
            "{backend} after a reopen"
        );
        // the same merge again applies the whole upgrade
        ok(&mut a, "change_set", json!({"action": "merge", "id": cs}));
        let after = line(&mut a, "main", &cs);
        assert_eq!(after["class"], 2, "{backend} {after}");
        assert_eq!(after["change_set"], "merged", "{backend} {after}");
        assert_eq!(
            names(&mut a, "main"),
            vec![("acme.gadgets".into(), "2.0.0".into(), "installed".into())],
            "{backend}"
        );
        ok(
            &mut a,
            "commit",
            json!({"branch": "main", "changes": [{"op": "create", "object_id": uuid(0x810),
                "class": "Gadget", "slug": "g-colour", "body": {"name": "x", "colour": "red"}}]}),
        );
        // one revert of the change set still takes all of it back (STD-PKG-031)
        ok(&mut a, "revert", json!({"change_set": cs}));
        assert_eq!(names(&mut a, "main")[0].1, "1.0.0", "{backend}");
    }
}

/// DEC-139 item 2 (finding LV-24 of the leave Buk): a class change takes the lens of the
/// migration that starts at the current schema version of the class, and none when the
/// archive holds none for that step. The archive of 3.0.0 still holds the lens 1 → 2;
/// its step 2 → 3 changes a label and is installed without a lens.
#[test]
fn a_class_change_takes_the_lens_of_its_own_step() {
    for (backend, mut a) in adapters("a_class_change_takes_the_lens_of_its_own_step") {
        setup(&mut a);
        let v1 = gadgets_at(&mut a, "1.0.0", 1, false);
        install(&mut a, &v1, json!([]), 1);
        ok(&mut a, "commit", gadget(0x800, BRANCH));
        let v2 = gadgets_at(&mut a, "2.0.0", 2, false);
        install(&mut a, &v2, json!([]), 2);

        let mut grade = field("grade", true);
        grade["label"] = json!("Quality grade");
        let lens = json!({"class": "Gadget", "from": 1, "to": 2,
            "ops": [{"op": "default", "field": "grade", "value": "b"}]});
        let mut items = lens_items(2, lens);
        items.push(json!({"path": "classes/gadget", "kind": "class",
            "content": class("Gadget", "acme.gadgets", 3, vec![field("name", true), grade])}));
        items.push(seed_item(json!({"name": "One", "grade": "a"})));
        items.push(scenario(json!({"name": "T", "grade": "a"})));
        let v3 = archive(
            &mut a,
            manifest("acme.gadgets", "3.0.0", json!([])),
            json!(items),
        );
        let staged = install(&mut a, &v3, json!([]), 3);
        assert_eq!(staged["action"], "upgrade", "{backend}");
        let changes = staged["plan"]["class_changes"].as_array().expect("steps");
        assert_eq!(changes.len(), 1, "{backend}: {staged}");
        assert_eq!(changes[0]["from"], 2, "{backend}");
        assert_eq!(changes[0]["to"], 3, "{backend}");
        assert!(changes[0].get("lens").is_none(), "{backend}: {staged}");
        let rid = ubos_dvm::buk::record_id("acme.gadgets");
        let rec = ok(&mut a, "read", json!({"branch": BRANCH, "object_id": rid}))["body"].clone();
        assert_eq!(rec["classes"], json!({"Gadget": 3}), "{backend}");
        // the record written under schema version 1 is still read through the lens 1 → 2
        assert_eq!(
            read_on(&mut a, 0x800, None)["body"],
            json!({"name": "x", "grade": "b"}),
            "{backend}"
        );
    }
}

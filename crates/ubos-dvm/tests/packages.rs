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

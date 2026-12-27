//! The start of a workflow is decided for the workflow (PH-4 step 4, DEC-141 item 1;
//! finding X-1 of `verify/reports/ph4-4/README.md`). `workflow.start` is a permission of
//! the branch (STD-ISA-005), so a policy that grants it without naming a workflow would
//! grant the start of every workflow of the VAE. Where grants are computed from the policy
//! set, the kernel limits the grant a package ships to the workflows of that package, and
//! the decision context names the workflow (`workflow`, `workflow_package`).
//!
//! The fixture is neutral: two packages, `acme.gadgets` and `acme.widgets`, each with one
//! workflow definition and one policy that lets a role of its own start workflows —
//! written, as a package writes it, without naming a workflow —, installed on `main`.

use serde_json::{Value, json};
use ubos_dvm::Adapter;

const NOW: &str = "2026-12-01T09:00:00.000000Z";
const SEED: &str = "1111111111111111111111111111111111111111111111111111111111111111";
const PUBLISHER: &str = "did:web:gadgets.example";
const PUBLIC_KEY: &str = "0EqyMnQrtKs6E2i9RhXk5tAiSrcaAWuvhSCjMsl3hzc";
const MAKER: &str = "did:ubos:acme:01900000-0000-7000-8000-000000000020";
const CHECKER: &str = "did:ubos:acme:01900000-0000-7000-8000-000000000021";
const RITA: &str = "did:ubos:acme:01900000-0000-7000-8000-000000000031";

fn ok(a: &mut Adapter, op: &str, input: Value) -> Value {
    a.execute(op, &input)
        .unwrap_or_else(|e| panic!("{op}: {e} {:?}", e.details))
}

fn uuid(n: u32) -> String {
    format!("00000000-0000-4000-8000-{:012x}", n)
}

fn policy(n: u32, name: &str, source: &str) -> Value {
    json!({"object_id": uuid(n), "class": "Policy", "slug": name,
        "body": {"name": name, "description": name, "source": source}})
}

fn definition(n: u32, name: &str) -> Value {
    json!({"object_id": uuid(n), "class": "WorkflowDefinition", "slug": name,
        "body": {"name": name, "description": name, "variables": [], "start": "done",
            "steps": {"done": {"type": "end"}}}})
}

/// A package with one workflow definition and the policy that lets its role start
/// workflows, installed on `main` by an approved change set.
fn install(a: &mut Adapter, name: &str, n: u32, role: &str) {
    let short = name.rsplit('.').next().expect("a name");
    let grant = format!(
        "permit(principal, action == UBOS::Action::\"workflow.start\", resource) \
         when {{ principal in UBOS::Role::\"{role}\" }};"
    );
    let items = json!([
        {"path": "flows/review", "kind": "object",
         "content": definition(n, &format!("{short}-review"))},
        {"path": "policies/start", "kind": "object",
         "content": policy(n + 1, &format!("{short}-start"), &grant)},
    ]);
    let manifest = json!({"name": name, "publisher": PUBLISHER, "version": "1.0.0", "abi": "^1.0",
        "namespaces": [name], "dependencies": [], "licence": "Apache-2.0", "description": name});
    let packed = ok(a, "buk_pack", json!({"manifest": manifest, "items": items}));
    let arch = ok(
        a,
        "buk_sign",
        json!({"archive": packed, "seed": SEED, "key_id": format!("{PUBLISHER}#k1")}),
    );
    let rec = ok(a, "buk_verify", json!({"archive": arch}));
    let cs = uuid(n + 2);
    ok(
        a,
        "buk_install",
        json!({"archive": arch, "target": "main", "change_set": cs, "principal": MAKER,
            "verifications": [rec]}),
    );
    merge(a, &cs);
}

fn merge(a: &mut Adapter, cs: &str) {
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
    ok(a, "change_set", json!({"action": "merge", "id": cs}));
}

fn setup() -> Adapter {
    let mut a = Adapter::new().expect("adapter");
    ok(&mut a, "set_now", json!({"now": NOW}));
    ok(&mut a, "load_genesis", json!({"classes": []}));
    ok(
        &mut a,
        "buk_trust",
        json!({"did": {"id": PUBLISHER,
            "keys": [{"key_id": format!("{PUBLISHER}#k1"), "public_key": PUBLIC_KEY}]}}),
    );
    install(&mut a, "acme.gadgets", 0x100, "gadgets.user");
    install(&mut a, "acme.widgets", 0x200, "widgets.user");
    a.engine_mut().authz.policy_access = true;
    a
}

fn env(id: &str, type_: &str, body: Value) -> Value {
    json!({"v": "1.0", "id": id, "type": type_, "body": body})
}

/// `start_workflow` of a definition over UBTP by a session of `RITA` in a role: the body
/// of the response frame.
fn start(a: &mut Adapter, n: u32, role: &str, definition: &str) -> Value {
    let hs = env(
        "h",
        "handshake",
        json!({"versions": ["1.0"], "abi": {"min": "1.0", "max": "1.0"}, "encodings": ["json"],
            "features": [], "credentials": {"kind": "in_process", "principal": RITA, "role": role}}),
    );
    let body = json!({"vae": "acme", "branch": "main",
        "start_workflow": {"definition": definition, "instance_id": uuid(0x9000 + n)}});
    let r = ok(
        a,
        "ubtp",
        json!({"session": format!("s{n}"), "messages": [hs, env("1", "mutate", body)]}),
    );
    let frames = r["responses"].as_array().expect("frames");
    frames.last().expect("a frame")["body"].clone()
}

#[test]
fn the_grant_of_a_package_starts_the_workflows_of_that_package_only() {
    let mut a = setup();
    let a = &mut a;
    let (gadgets, widgets) = (uuid(0x100), uuid(0x200));
    // the own workflow starts, by its identifier and by its URI
    let r = start(a, 1, "gadgets.user", &gadgets);
    assert!(r.get("code").is_none(), "own start: {r}");
    let r = start(
        a,
        2,
        "widgets.user",
        "ubos://acme/WorkflowDefinition/widgets-review",
    );
    assert!(r.get("code").is_none(), "own start by URI: {r}");
    // the workflow of the other package does not, either way round
    a.engine_mut().decision_log.clear();
    let r = start(a, 3, "gadgets.user", &widgets);
    assert_eq!(r["code"], json!("IAM.DENIED"), "{r}");
    let r = start(a, 4, "widgets.user", &gadgets);
    assert_eq!(r["code"], json!("IAM.DENIED"), "{r}");
    // the denial is logged with the policy that would have permitted it
    let log = a.engine_mut().decision_log.clone();
    assert_eq!(log.len(), 2, "{log:?}");
    assert_eq!(log[0]["action"], json!("workflow.start"), "{log:?}");
    assert_eq!(log[0]["policies"], json!(["gadgets-start"]), "{log:?}");
    assert!(
        log[0]["errors"][0]
            .as_str()
            .is_some_and(|e| e.contains("widgets-review is of acme.widgets")),
        "{log:?}"
    );
    // no instance of a refused start exists
    let e = a
        .execute(
            "workflow",
            &json!({"branch": "main", "instance": uuid(0x9003)}),
        )
        .expect_err("no instance");
    assert_eq!(e.code, "IAM.NOT_FOUND", "{e}");
    // a role of neither package starts nothing
    let r = start(a, 5, "guest", &gadgets);
    assert_eq!(r["code"], json!("IAM.DENIED"), "{r}");
}

#[test]
fn a_policy_of_the_organisation_names_the_workflow_it_lets_start() {
    let mut a = setup();
    let a = &mut a;
    // the organisation writes its own definition and two policies: one names a workflow
    // of a package for the auditors, one the organisation's workflow for the gadget users
    a.engine_mut().authz.policy_access = false;
    ok(
        a,
        "create_branch",
        json!({"name": "feature/conf", "from": "main"}),
    );
    let mut own = definition(0x300, "house-review");
    own["op"] = json!("create");
    let mut named = policy(
        0x301,
        "auditors-start",
        "permit(principal in UBOS::Role::\"auditor\", action == UBOS::Action::\"workflow.start\", resource) \
         when { context has workflow && context.workflow == \"widgets-review\" };",
    );
    named["op"] = json!("create");
    let mut by_package = policy(
        0x302,
        "house-start",
        "permit(principal in UBOS::Role::\"gadgets.user\", action == UBOS::Action::\"workflow.start\", resource) \
         when { !(context has workflow_package) };",
    );
    by_package["op"] = json!("create");
    ok(
        a,
        "commit",
        json!({"branch": "feature/conf", "changes": [own, named, by_package]}),
    );
    let cs = uuid(0x3ff);
    ok(
        a,
        "change_set",
        json!({"action": "open", "id": cs, "source": "feature/conf", "target": "main",
            "title": "policies", "principal": MAKER}),
    );
    merge(a, &cs);
    a.engine_mut().authz.policy_access = true;
    // the auditor starts the workflow the policy names, and no other
    let r = start(a, 1, "auditor", &uuid(0x200));
    assert!(r.get("code").is_none(), "named by the organisation: {r}");
    let r = start(a, 2, "auditor", &uuid(0x100));
    assert_eq!(r["code"], json!("IAM.DENIED"), "{r}");
    let r = start(a, 3, "auditor", &uuid(0x300));
    assert_eq!(r["code"], json!("IAM.DENIED"), "{r}");
    // the grant of a package does not cover a workflow of the organisation; the policy of
    // the organisation does
    let r = start(a, 4, "widgets.user", &uuid(0x300));
    assert_eq!(r["code"], json!("IAM.DENIED"), "{r}");
    let r = start(a, 5, "gadgets.user", &uuid(0x300));
    assert!(r.get("code").is_none(), "the organisation's workflow: {r}");
    // open access and a definition that does not exist are what they were
    let r = start(a, 6, "gadgets.user", &uuid(0x999));
    assert_eq!(r["code"], json!("IAM.NOT_FOUND"), "{r}");
    a.engine_mut().authz.policy_access = false;
    let r = start(a, 7, "guest", &uuid(0x200));
    assert!(r.get("code").is_none(), "open access: {r}");
}

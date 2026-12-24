//! Grants computed from the policy set (PH-3 step 3) — the leftovers closed in PH-3 step
//! 6b (DEC-124): the reflection of a class and the dispatch of a port are reads of the
//! class; and the policy set of a branch (STD-ISA-005 since 1.0-rc13, PH-3 part 7b): a
//! branch that is not protected is governed by the policy set of the protected line it
//! merges into.

use serde_json::{Value, json};
use ubos_dvm::Adapter;

const ALICE: &str = "did:ubos:acme:01900000-0000-7000-8000-000000000021";
const RITA: &str = "did:ubos:acme:01900000-0000-7000-8000-000000000031";

fn ok(a: &mut Adapter, op: &str, input: Value) -> Value {
    a.execute(op, &input)
        .unwrap_or_else(|e| panic!("{op}: {e} {:?}", e.details))
}

fn uuid(n: u32) -> String {
    format!("00000000-0000-4000-8000-{:012x}", n)
}

fn class(name: &str) -> Value {
    json!({"name": name, "label": name, "namespace": "acme.notes", "description": name,
        "parent": "DataObject", "kind": "definition", "schema_version": 1,
        "fields": [{"name": "text", "type": "text", "label": "Text", "description": "Text"}]})
}

fn policy(n: u32, name: &str, source: &str) -> Value {
    json!({"op": "create", "object_id": uuid(n), "class": "Policy", "slug": name,
        "body": {"name": name, "description": name, "source": source}})
}

/// A VAE with the classes `Note` and `Secret`, an object of each on `main`, a branch
/// `old` made before any policy, and on `main` (through a change set) the policy that
/// lets the role `reader` read notes. Grants then come from the policy set.
fn setup() -> Adapter {
    let mut a = Adapter::new().expect("adapter");
    let a_ = &mut a;
    ok(a_, "set_now", json!({"now": "2026-12-01T09:00:00.000000Z"}));
    ok(
        a_,
        "load_genesis",
        json!({"classes": [class("Note"), class("Secret")]}),
    );
    ok(
        a_,
        "commit",
        json!({"branch": "main", "changes": [
            {"op": "create", "object_id": uuid(1), "class": "Note", "slug": "n-1", "body": {"text": "a note"}},
            {"op": "create", "object_id": uuid(2), "class": "Secret", "slug": "s-1", "body": {"text": "a secret"}}]}),
    );
    ok(
        a_,
        "create_branch",
        json!({"name": "feature/old", "from": "main"}),
    );
    ok(
        a_,
        "create_branch",
        json!({"name": "feature/conf", "from": "main"}),
    );
    ok(
        a_,
        "commit",
        json!({"branch": "feature/conf", "changes": [policy(10, "readers",
            "permit(principal in UBOS::Role::\"reader\", action == UBOS::Action::\"read\", resource in UBOS::Class::\"Note\");")]}),
    );
    merge_into_main(a_, 70, "feature/conf");
    a.engine_mut().authz.policy_access = true;
    a
}

fn read(a: &mut Adapter, branch: &str, n: u32, role: &str) -> Result<Value, &'static str> {
    a.execute(
        "read",
        &json!({"branch": branch, "object_id": uuid(n), "principal": RITA, "role": role}),
    )
    .map_err(|e| e.code)
}

/// Take the branch `source` into `main` by an approved change set.
fn merge_into_main(a: &mut Adapter, n: u32, source: &str) {
    let cs = uuid(n);
    ok(
        a,
        "change_set",
        json!({"action": "open", "id": cs, "source": source, "target": "main", "title": "policies"}),
    );
    ok(a, "change_set", json!({"action": "submit", "id": cs}));
    ok(
        a,
        "change_set",
        json!({"action": "approve", "id": cs, "approver": ALICE}),
    );
    ok(a, "change_set", json!({"action": "merge", "id": cs}));
}

/// STD-ISA-005 since 1.0-rc13 (DEC-125 item 3): a branch that is not protected is governed
/// by the policy set of the protected line it merges into, as that line is now, and never
/// by `Policy` objects of its own; a protected branch by those at its head.
#[test]
fn a_working_branch_is_governed_by_the_policies_of_its_protected_line() {
    let mut a = setup();
    let a = &mut a;
    // `main`: the policy decides
    assert!(read(a, "main", 1, "reader").is_ok());
    assert_eq!(read(a, "main", 2, "reader"), Err("IAM.NOT_FOUND"));
    assert_eq!(read(a, "main", 1, "guest"), Err("IAM.NOT_FOUND"));
    // `old` was made before the policies and holds none: those of `main` govern it
    assert!(read(a, "feature/old", 1, "reader").is_ok());
    assert_eq!(read(a, "feature/old", 2, "reader"), Err("IAM.NOT_FOUND"));
    assert_eq!(read(a, "feature/old", 1, "guest"), Err("IAM.NOT_FOUND"));
    // a release line made now is protected: the policies at its own head govern it
    ok(
        a,
        "create_branch",
        json!({"name": "release/r1", "from": "main"}),
    );
    // a policy written on a working branch gives nothing there, nor anywhere else
    ok(
        a,
        "create_branch",
        json!({"name": "feature/own", "from": "main"}),
    );
    ok(
        a,
        "commit",
        json!({"branch": "feature/own", "changes": [policy(11, "guests",
            "permit(principal in UBOS::Role::\"guest\", action == UBOS::Action::\"read\", resource in UBOS::Class::\"Note\");")]}),
    );
    assert_eq!(read(a, "feature/own", 1, "guest"), Err("IAM.NOT_FOUND"));
    assert!(read(a, "feature/own", 1, "reader").is_ok());
    assert_eq!(read(a, "main", 1, "guest"), Err("IAM.NOT_FOUND"));
    // nor does a working branch take rights away from itself: with the policy of the
    // line disabled on the branch, the line still governs
    let base = ok(
        a,
        "read",
        json!({"branch": "feature/own", "object_id": uuid(10)}),
    )["version_hash"]
        .clone();
    ok(
        a,
        "commit",
        json!({"branch": "feature/own", "changes": [{"op": "update", "object_id": uuid(10),
            "base": base, "body": {"enabled": false}}]}),
    );
    assert!(read(a, "feature/own", 1, "reader").is_ok());
    // a branch of a working branch is governed by the same line
    ok(
        a,
        "create_branch",
        json!({"name": "feature/sub", "from": "feature/own"}),
    );
    assert!(read(a, "feature/sub", 1, "reader").is_ok());
    assert_eq!(read(a, "feature/sub", 1, "guest"), Err("IAM.NOT_FOUND"));
    // the policy takes effect when an approved change set merges it into the line: then
    // on the line and on every working branch of it, at once
    ok(
        a,
        "create_branch",
        json!({"name": "feature/guests", "from": "main"}),
    );
    ok(
        a,
        "commit",
        json!({"branch": "feature/guests", "changes": [policy(12, "visitors",
            "permit(principal in UBOS::Role::\"guest\", action == UBOS::Action::\"read\", resource in UBOS::Class::\"Note\");")]}),
    );
    assert_eq!(read(a, "feature/guests", 1, "guest"), Err("IAM.NOT_FOUND"));
    merge_into_main(a, 71, "feature/guests");
    for branch in ["main", "feature/old", "feature/own", "feature/sub"] {
        assert!(read(a, branch, 1, "guest").is_ok(), "{branch}");
        assert_eq!(
            read(a, branch, 2, "guest"),
            Err("IAM.NOT_FOUND"),
            "{branch}"
        );
    }
    // the release line keeps the policies of its head, and so does a branch made from it
    assert!(read(a, "release/r1", 1, "reader").is_ok());
    assert_eq!(read(a, "release/r1", 1, "guest"), Err("IAM.NOT_FOUND"));
    ok(
        a,
        "create_branch",
        json!({"name": "feature/fix", "from": "release/r1"}),
    );
    assert!(read(a, "feature/fix", 1, "reader").is_ok());
    assert_eq!(read(a, "feature/fix", 1, "guest"), Err("IAM.NOT_FOUND"));
}

fn env(id: &str, type_: &str, body: Value) -> Value {
    json!({"v": "1.0", "id": id, "type": type_, "body": body})
}

/// One query of a session of `RITA` with a role; the body of the response frame.
fn query(a: &mut Adapter, session: &str, role: &str, request: Value) -> Value {
    let hs = env(
        "h",
        "handshake",
        json!({"versions": ["1.0"], "abi": {"min": "1.0", "max": "1.0"}, "encodings": ["json"],
            "features": [], "credentials": {"kind": "in_process", "principal": RITA, "role": role}}),
    );
    let mut body = json!({"vae": "acme", "branch": "main"});
    for (k, v) in request.as_object().expect("request") {
        body[k] = v.clone();
    }
    let r = ok(
        a,
        "ubtp",
        json!({"session": session, "messages": [hs, env("1", "query", body)]}),
    );
    let frames = r["responses"].as_array().expect("frames");
    frames.last().expect("a frame")["body"].clone()
}

#[test]
fn the_reflection_of_a_class_is_a_read_of_the_class() {
    let mut a = setup();
    let a = &mut a;
    // who may read notes sees the class and the dispatch of its ports
    let r = query(a, "s1", "reader", json!({"class": {"name": "Note"}}));
    assert_eq!(r["items"][0]["linearization"][0], json!("Note"), "{r}");
    let r = query(
        a,
        "s2",
        "reader",
        json!({"dispatch": {"class": "Note", "port": "nothing"}}),
    );
    assert_ne!(r["code"], json!("IAM.DENIED"), "{r}");
    // who may read no object of a class does not learn its model
    for (n, request) in [
        json!({"class": {"name": "Secret"}}),
        json!({"dispatch": {"class": "Secret", "port": "nothing"}}),
    ]
    .into_iter()
    .enumerate()
    {
        let r = query(a, &format!("s3{n}"), "reader", request.clone());
        assert_eq!(r["code"], json!("IAM.DENIED"), "{request}: {r}");
        assert_eq!(r["details"]["permission"], json!("read"), "{r}");
        let r = query(a, &format!("s4{n}"), "guest", request.clone());
        assert_eq!(r["code"], json!("IAM.DENIED"), "{request}: {r}");
    }
    let r = query(a, "s5", "guest", json!({"class": {"name": "Note"}}));
    assert_eq!(r["code"], json!("IAM.DENIED"), "{r}");
    // open access: the model is open, as before
    a.engine_mut().authz.policy_access = false;
    let r = query(a, "s6", "guest", json!({"class": {"name": "Secret"}}));
    assert_eq!(r["items"][0]["linearization"][0], json!("Secret"), "{r}");
}

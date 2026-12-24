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

/// The rows of a query of `RITA` with a role, and the denials it logged.
fn page(a: &mut Adapter, class: &str, role: &str) -> (Vec<String>, Vec<Value>) {
    ok(a, "decision_log", json!({}));
    let r = ok(
        a,
        "query",
        json!({"branch": "main", "from": class, "principal": RITA, "role": role, "limit": 100}),
    );
    let rows = r["objects"]
        .as_array()
        .expect("objects")
        .iter()
        .map(|o| o.as_str().expect("object id").to_string())
        .collect();
    let log = ok(a, "decision_log", json!({}));
    (rows, log.as_array().expect("log").clone())
}

/// The page decided once per class where no policy looks at the row, and row by row: the
/// same rows and the same denials. Returns them.
fn both_ways(a: &mut Adapter, class: &str, role: &str) -> (Vec<String>, Vec<Value>) {
    a.engine_mut().authz.test_row_by_row(false);
    let once = page(a, class, role);
    a.engine_mut().authz.test_row_by_row(true);
    let rows = page(a, class, role);
    a.engine_mut().authz.test_row_by_row(false);
    assert_eq!(once.0, rows.0, "{class} as {role}: rows");
    assert_eq!(once.1, rows.1, "{class} as {role}: denials");
    once
}

/// PH-3 part 7e (DEC-127 item 3; DSN-DVM-820): a query page is decided once for a class
/// where no policy that applies looks at the row, and row by row otherwise; either way the
/// rows returned and the denials logged are those of the decisions row by row.
#[test]
fn a_page_decided_once_gives_the_rows_and_the_denials_of_the_rows_decided_one_by_one() {
    let mut a = setup();
    let a = &mut a;
    let notes: Vec<Value> = (100..140)
        .map(|n| {
            json!({"op": "create", "object_id": uuid(n), "class": "Note",
                "slug": format!("n-{n}"), "body": {"text": format!("note {n}")}})
        })
        .chain((200..210).map(|n| {
            json!({"op": "create", "object_id": uuid(n), "class": "Secret",
                "slug": format!("s-{n}"), "body": {"text": format!("secret {n}")}})
        }))
        .collect();
    ok(a, "commit", json!({"branch": "main", "changes": notes}));

    // 1. only `readers` (a permit on the class, which does not look at the row): one
    // decision stands for the page, the permitted one and the denied one
    let (rows, log) = both_ways(a, "Note", "reader");
    assert_eq!(rows.len(), 41);
    assert!(log.is_empty(), "{log:?}");
    let (rows, log) = both_ways(a, "Note", "guest");
    assert!(rows.is_empty());
    assert_eq!(log.len(), 41, "a denial per row");
    assert!(
        log.iter()
            .all(|d| d["resource"]["class"] == json!("Note") && d["outcome"] == json!("deny"))
    );
    let (rows, log) = both_ways(a, "Secret", "reader");
    assert!(rows.is_empty());
    assert_eq!(log.len(), 11);

    // 2. a policy that looks at the rows of another class: the notes are still decided
    // once, the secrets row by row (those whose text ends in 3 or 7 are permitted)
    ok(
        a,
        "create_branch",
        json!({"name": "feature/p2", "from": "main"}),
    );
    ok(
        a,
        "commit",
        json!({"branch": "feature/p2", "changes": [policy(11, "some-secrets",
            "permit(principal in UBOS::Role::\"reader\", action == UBOS::Action::\"read\", resource is UBOS::Model::Secret) when { resource has text && (resource.text like \"*3\" || resource.text like \"*7\") };")]}),
    );
    merge_into_main(a, 71, "feature/p2");
    let (rows, log) = both_ways(a, "Note", "reader");
    assert_eq!(rows.len(), 41);
    assert!(log.is_empty());
    let (rows, log) = both_ways(a, "Secret", "reader");
    assert_eq!(rows, vec![uuid(203), uuid(207)]);
    assert_eq!(log.len(), 9);
    assert!(log.iter().all(|d| d["policies"] == json!([])));

    // 3. a forbid that looks at the notes: they fall back to the decision row by row,
    // and the denials name the policy
    ok(
        a,
        "create_branch",
        json!({"name": "feature/p3", "from": "main"}),
    );
    ok(
        a,
        "commit",
        json!({"branch": "feature/p3", "changes": [policy(12, "no-fives",
            "forbid(principal, action, resource in UBOS::Class::\"Note\") when { resource has text && resource.text like \"*5\" };")]}),
    );
    merge_into_main(a, 72, "feature/p3");
    let (rows, log) = both_ways(a, "Note", "reader");
    assert_eq!(rows.len(), 37);
    assert_eq!(log.len(), 4);
    assert!(log.iter().all(|d| d["policies"] == json!(["no-fives"])));
    let (rows, log) = both_ways(a, "Note", "guest");
    assert!(rows.is_empty());
    assert_eq!(log.len(), 41);
    // the secrets are not notes: the forbid cannot apply to them
    let (rows, log) = both_ways(a, "Secret", "reader");
    assert_eq!(rows.len(), 2);
    assert_eq!(log.len(), 9);

    // 4. a policy that names one row in its scope, and one that names a row by a
    // literal in its condition: both make the decision depend on the row
    ok(
        a,
        "create_branch",
        json!({"name": "feature/p4", "from": "main"}),
    );
    let one = format!(
        "forbid(principal, action == UBOS::Action::\"read\", resource == UBOS::Model::Note::\"{}\");",
        uuid(110)
    );
    let literal = format!(
        "permit(principal in UBOS::Role::\"guest\", action == UBOS::Action::\"read\", resource in UBOS::Class::\"Secret\") when {{ UBOS::Model::Secret::\"{}\" has text }};",
        uuid(204)
    );
    ok(
        a,
        "commit",
        json!({"branch": "feature/p4", "changes": [policy(13, "not-110", &one), policy(14, "literal", &literal)]}),
    );
    merge_into_main(a, 73, "feature/p4");
    let (rows, log) = both_ways(a, "Note", "reader");
    assert_eq!(rows.len(), 36);
    assert!(!rows.contains(&uuid(110)));
    assert_eq!(log.len(), 5);
    let (rows, log) = both_ways(a, "Secret", "guest");
    assert_eq!(rows, vec![uuid(204)]);
    assert_eq!(log.len(), 10);
}

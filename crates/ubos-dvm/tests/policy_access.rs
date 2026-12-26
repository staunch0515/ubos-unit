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

/// A class with fields of the kinds a row policy reads: texts, a boolean, an integer and
/// a list of texts.
fn doc_class() -> Value {
    let f = |n: &str, t: &str| json!({"name": n, "type": t, "label": n, "description": n});
    let mut readers = f("readers", "list");
    readers["constraints"] = json!({"item_type": {"type": "text"}});
    json!({"name": "Doc", "label": "Doc", "namespace": "acme.docs", "description": "Doc",
        "parent": "DataObject", "kind": "definition", "schema_version": 1,
        "fields": [f("owner", "text"), f("kind", "text"), f("open", "boolean"),
            f("level", "integer"), readers]})
}

/// A VAE with 36 `Doc` objects on `main` and the given policies in force there, the
/// grants computed from the policy set; `indexed` declares indexes on `kind` and `owner`.
/// The working branch `feature/w` is governed by `main` and is queried on the view path.
fn docs(policies: &[(&str, String)], indexed: bool) -> Adapter {
    let mut a = Adapter::new().expect("adapter");
    let a_ = &mut a;
    ok(a_, "set_now", json!({"now": "2026-12-01T09:00:00.000000Z"}));
    ok(a_, "load_genesis", json!({"classes": [doc_class()]}));
    if indexed {
        for f in ["kind", "owner"] {
            a_.engine_mut().declare_index("Doc", f).expect("index");
        }
    }
    let kinds = ["a", "b", "c", "ab"];
    let owners = [RITA, ALICE, "x"];
    let rows: Vec<Value> = (0..36u32)
        .map(|n| {
            let mut body = json!({"owner": owners[(n % 3) as usize], "kind": kinds[(n % 4) as usize],
                "open": n % 5 != 0, "level": n % 4,
                "readers": if n % 7 == 0 { json!([RITA, "y"]) } else { json!(["y"]) }});
            // some rows lack a field the policies read
            if n % 11 == 0 {
                body.as_object_mut().expect("body").remove("kind");
            }
            json!({"op": "create", "object_id": uuid(1000 + n), "class": "Doc",
                "slug": format!("d-{n}"), "body": body})
        })
        .collect();
    ok(a_, "commit", json!({"branch": "main", "changes": rows}));
    ok(
        a_,
        "create_branch",
        json!({"name": "feature/pol", "from": "main"}),
    );
    let changes: Vec<Value> = policies
        .iter()
        .enumerate()
        .map(|(n, (name, source))| policy(20 + n as u32, name, source))
        .collect();
    ok(
        a_,
        "commit",
        json!({"branch": "feature/pol", "changes": changes}),
    );
    merge_into_main(a_, 80, "feature/pol");
    ok(
        a_,
        "create_branch",
        json!({"name": "feature/w", "from": "main"}),
    );
    a.engine_mut().authz.policy_access = true;
    a
}

/// A query of `RITA` with a role, with the push-down of the row policy (`false`) or
/// with every row decided on its own (`true`): the answer or the error code, and the
/// denials logged.
fn asked(a: &mut Adapter, row_by_row: bool, role: &str, q: &Value) -> (Value, Vec<Value>) {
    a.engine_mut().authz.test_row_by_row(row_by_row);
    ok(a, "decision_log", json!({}));
    let mut input = q.clone();
    input["principal"] = json!(RITA);
    input["role"] = json!(role);
    let r = match a.execute("query", &input) {
        Ok(v) => v,
        Err(e) => json!({"error": e.code}),
    };
    let log = ok(a, "decision_log", json!({}));
    a.engine_mut().authz.test_row_by_row(false);
    (r, log.as_array().expect("log").clone())
}

/// PH-4 part 2d (DEC-138 item 4; DSN-DVM-820): where the `where` of a query fixes every
/// attribute the row policies read and the decision for such rows is a denial, the page
/// is refused before the scan. For a set of policy shapes, queries, roles, branches and
/// both scan paths the answer is, member for member, that of the decisions row by row;
/// the denials are the same records, or one summary record where the page was refused
/// before the scan — and then the decisions row by row return no row either.
#[test]
fn a_page_refused_before_the_scan_is_the_page_of_the_rows_decided_one_by_one() {
    let doc = "resource in UBOS::Class::\"Doc\"";
    let reader = "principal in UBOS::Role::\"reader\", action == UBOS::Action::\"read\"";
    let sets: Vec<(&str, Vec<(&str, String)>)> = vec![
        ("kind-not-b", vec![("p", format!(
            "permit({reader}, {doc}) when {{ resource has kind && resource.kind != \"b\" }};"))]),
        ("own", vec![("p", format!(
            "permit({reader}, {doc}) when {{ resource has owner && resource.owner == context.principal }};"))]),
        ("forbid-closed", vec![
            ("p", format!("permit({reader}, {doc});")),
            ("f", "forbid(principal, action, resource is UBOS::Model::Doc) when { resource has open && !resource.open };".to_string())]),
        ("listed", vec![("p", format!(
            "permit({reader}, {doc}) when {{ resource has readers && resource.readers.contains(context.principal) }};"))]),
        ("like-unless-level", vec![("p", format!(
            "permit({reader}, {doc}) when {{ resource has kind && resource.kind like \"a*\" }} unless {{ resource has level && resource.level > 1 }};"))]),
        ("bench", vec![("p",
            "permit(principal, action, resource) when { !(resource is UBOS::Model::Doc) || (resource has kind && !(resource.kind like \"*b\")) };".to_string())]),
        ("one-row", vec![
            ("p", format!("permit({reader}, {doc});")),
            ("f", format!("forbid(principal, action, resource == UBOS::Model::Doc::\"{}\");", uuid(1001)))]),
        ("slug", vec![("p",
            "permit(principal, action, resource is UBOS::Model::Doc) when { resource.slug like \"d-1*\" };".to_string())]),
        ("unless-kind", vec![
            ("p", format!("permit({reader}, {doc}) unless {{ resource has kind && resource.kind == \"c\" }};")),
            ("f", "forbid(principal in UBOS::Role::\"guest\", action, resource);".to_string())]),
        ("two-fields", vec![
            ("p", format!("permit({reader}, {doc}) when {{ resource has kind && resource.kind == \"a\" }};")),
            ("q", format!("permit({reader}, {doc}) when {{ resource has open && resource.open }};"))]),
    ];
    let wheres: Vec<Option<String>> = vec![
        None,
        Some("this.kind == \"b\"".into()),
        Some("this.kind == \"a\"".into()),
        Some("this.kind == \"ab\"".into()),
        Some("\"b\" == this.kind".into()),
        Some("this.kind == \"zzz\"".into()),
        Some(format!("this.owner == \"{RITA}\"")),
        Some("this.owner == \"x\"".into()),
        Some("this.open == false".into()),
        Some("this.open == true".into()),
        Some("this.kind == \"b\" and this.open == false".into()),
        Some("this.open == false and this.kind == \"c\" and this.owner != \"x\"".into()),
        Some("this.kind == \"b\" and this.level > 1".into()),
        Some("this.kind == \"b\" or this.kind == \"a\"".into()),
        Some("this.kind != \"a\"".into()),
        Some("this.level == 2".into()),
        Some("this.kind == \"b\" and this.kind == \"a\"".into()),
        Some("this.kind == \"b\" and 10 / this.level > 3".into()),
    ];
    let mut refused = 0;
    let mut compared = 0;
    for (set, policies) in &sets {
        for indexed in [false, true] {
            let mut a = docs(policies, indexed);
            let a = &mut a;
            for w in &wheres {
                for branch in ["main", "feature/w"] {
                    let base = match w {
                        Some(w) => json!({"branch": branch, "from": "Doc", "where": w}),
                        None => json!({"branch": branch, "from": "Doc"}),
                    };
                    let mut ordered = base.clone();
                    ordered["order_by"] = json!([{"path": "this.kind"}]);
                    ordered["limit"] = json!(3);
                    let mut counted = base.clone();
                    counted["aggregates"] = json!([{"fn": "count", "as": "n"}]);
                    counted["group_by"] = json!(["this.owner"]);
                    // the working branch (the view path) with the plain query only
                    let queries = if branch == "main" {
                        vec![base, ordered, counted]
                    } else {
                        vec![base]
                    };
                    for q in queries {
                        for role in ["reader", "guest"] {
                            let at = format!("{set} indexed={indexed} {role}: {q}");
                            let (fast, fast_log) = asked(a, false, role, &q);
                            let (slow, slow_log) = asked(a, true, role, &q);
                            assert_eq!(fast, slow, "{at}");
                            compared += 1;
                            let summaries: Vec<&Value> = fast_log
                                .iter()
                                .filter(|d| d["summary"] == json!(true))
                                .collect();
                            if summaries.is_empty() {
                                assert_eq!(fast_log, slow_log, "{at}");
                                continue;
                            }
                            refused += 1;
                            assert_eq!(fast_log.len(), 1, "{at}: one summary record a page");
                            let d = summaries[0];
                            assert_eq!(d["outcome"], json!("deny"), "{at}");
                            assert_eq!(d["principal"], json!(RITA), "{at}");
                            assert_eq!(d["action"], json!("read"), "{at}");
                            assert_eq!(d["branch"], json!(branch), "{at}");
                            assert_eq!(d["resource"]["kind"], json!("rows"), "{at}");
                            assert_eq!(d["resource"]["class"], json!("Doc"), "{at}");
                            // no row is returned row by row either, and every row the
                            // `where` accepts was denied there by the same policies
                            let empty = slow.get("objects").is_none_or(|o| o == &json!([]))
                                && slow.get("groups").is_none_or(|g| g == &json!([]));
                            assert!(empty, "{at}: {slow}");
                            assert!(
                                slow_log.iter().all(|x| x["outcome"] == json!("deny")),
                                "{at}"
                            );
                            // the record names fields, never their values (DSN-DVM-805)
                            let text = d.to_string();
                            for v in ["\"b\"", "\"zzz\"", "\"x\"", "false"] {
                                assert!(!text.contains(v), "{at}: {text}");
                            }
                        }
                    }
                }
            }
        }
    }
    assert_eq!(compared, sets.len() * 2 * wheres.len() * 4 * 2);
    // the cases the push-down is for are among them
    assert!(refused > 100, "{refused} pages refused before the scan");
}

/// PH-4 part 2d: which pages the push-down refuses before the scan, case by case.
#[test]
fn the_push_down_refuses_a_page_only_where_the_query_fixes_what_the_policies_read() {
    let doc = "resource in UBOS::Class::\"Doc\"";
    let reader = "principal in UBOS::Role::\"reader\", action == UBOS::Action::\"read\"";
    let summary = |a: &mut Adapter, role: &str, w: &str| -> Option<Value> {
        let q = json!({"branch": "main", "from": "Doc", "where": w});
        let (r, log) = asked(a, false, role, &q);
        let s: Vec<&Value> = log.iter().filter(|d| d["summary"] == json!(true)).collect();
        match s.len() {
            0 => None,
            1 => {
                assert_eq!(r["objects"], json!([]), "{w}");
                assert_eq!(log.len(), 1, "{w}");
                Some(s[0].clone())
            }
            n => panic!("{n} summary records for {w}"),
        }
    };
    // the policy of the benchmark: a `like` on one field
    let mut a = docs(
        &[
            ("readable", "permit(principal, action, resource) when { !(resource is UBOS::Model::Doc) || (resource has kind && !(resource.kind like \"*b\")) };".to_string()),
            ("never-x", "forbid(principal, action, resource is UBOS::Model::Doc) when { resource has owner && resource.owner == \"x\" };".to_string()),
        ],
        true,
    );
    let a = &mut a;
    // only `kind` fixed: `never-x` reads `owner`, so the rows are decided one by one
    assert!(summary(a, "reader", "this.kind == \"b\"").is_none());
    // both fixed, both ways of denying: the determining policy is the forbid
    let d = summary(a, "reader", "this.kind == \"b\" and this.owner == \"x\"").expect("refused");
    assert_eq!(d["policies"], json!(["never-x"]));
    assert_eq!(d["resource"]["fields"], json!(["kind", "owner"]));
    // no permit satisfied, no forbid: denied by default
    let d = summary(a, "reader", "this.kind == \"ab\" and this.owner == \"y\"").expect("refused");
    assert_eq!(d["policies"], json!([]));
    // permitted rows: nothing is refused
    assert!(summary(a, "reader", "this.kind == \"a\" and this.owner == \"y\"").is_none());
    // a `where` that is not a conjunction of equalities with literals is left alone
    for w in [
        "this.kind == \"b\" and this.owner == \"x\" and this.level > 0",
        "(this.kind == \"b\" and this.owner == \"x\") or this.level == 9",
        "not (this.kind == \"a\") and this.owner == \"x\" and this.kind == \"b\"",
    ] {
        assert!(summary(a, "reader", w).is_none(), "{w}");
    }

    // a permit of a role on the class reads no attribute: a principal without the role
    // is refused whatever the `where` fixes
    let mut a = docs(&[("p", format!("permit({reader}, {doc});"))], false);
    let a = &mut a;
    let d = summary(a, "guest", "this.kind == \"a\"").expect("refused");
    assert_eq!(d["resource"]["fields"], json!([]));
    assert!(summary(a, "reader", "this.kind == \"a\"").is_none());
}

/// PH-4 part 2f (DEC-139 item 11; DSN-DVM-820): a sorted scan that is continued — the
/// first index rows it read did not fill the page — logs the denial of every row it
/// read, not only those of its last segment. 400 `Doc` objects, of which the principal
/// may read the three with the highest `kind`: the ordered page of three reads the index
/// in more than one scan, and its denial records are those of the same query without an
/// order, one per denied row.
#[test]
fn a_continued_sorted_scan_keeps_the_denial_records_of_every_segment() {
    let mut a = Adapter::new().expect("adapter");
    let a = &mut a;
    ok(a, "set_now", json!({"now": "2026-12-01T09:00:00.000000Z"}));
    ok(a, "load_genesis", json!({"classes": [doc_class()]}));
    a.engine_mut().declare_index("Doc", "kind").expect("index");
    let rows: Vec<Value> = (0..400u32)
        .map(|n| {
            let (owner, kind) = if n >= 397 {
                (RITA, format!("z{n:03}"))
            } else {
                ("x", format!("k{n:03}"))
            };
            json!({"op": "create", "object_id": uuid(1000 + n), "class": "Doc",
                "slug": format!("d-{n}"),
                "body": {"owner": owner, "kind": kind, "open": true, "level": 1, "readers": []}})
        })
        .collect();
    ok(a, "commit", json!({"branch": "main", "changes": rows}));
    ok(
        a,
        "create_branch",
        json!({"name": "feature/pol", "from": "main"}),
    );
    let own = "permit(principal in UBOS::Role::\"reader\", action == UBOS::Action::\"read\", resource in UBOS::Class::\"Doc\") when { resource has owner && resource.owner == context.principal };";
    ok(
        a,
        "commit",
        json!({"branch": "feature/pol", "changes": [policy(20, "own", own)]}),
    );
    merge_into_main(a, 80, "feature/pol");
    a.engine_mut().authz.policy_access = true;

    let plain = json!({"branch": "main", "from": "Doc", "where": "this.kind >= \"a\""});
    let mut ordered = plain.clone();
    ordered["order_by"] = json!([{"path": "this.kind"}]);
    ordered["limit"] = json!(3);
    let denied = |log: &[Value]| {
        let mut ids: Vec<String> = log
            .iter()
            .filter(|d| d["outcome"] == json!("deny"))
            .map(|d| d["resource"]["object_id"].as_str().expect("id").to_string())
            .collect();
        ids.sort();
        ids
    };
    for row_by_row in [false, true] {
        let (page, log) = asked(a, row_by_row, "reader", &ordered);
        assert_eq!(
            page["objects"],
            json!([uuid(1397), uuid(1398), uuid(1399)]),
            "row_by_row={row_by_row}"
        );
        let (all, all_log) = asked(a, row_by_row, "reader", &plain);
        assert_eq!(all["objects"], page["objects"], "row_by_row={row_by_row}");
        let ids = denied(&log);
        assert_eq!(ids.len(), 397, "row_by_row={row_by_row}");
        assert_eq!(ids, denied(&all_log), "row_by_row={row_by_row}");
        let expected: Vec<String> = (0..397u32).map(|n| uuid(1000 + n)).collect();
        assert_eq!(ids, expected, "row_by_row={row_by_row}: one record a row");
    }
}

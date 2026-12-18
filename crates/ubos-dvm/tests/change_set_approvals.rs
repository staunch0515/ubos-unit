//! Change-set approvals on the approval path of pending changes (PH-2 step 5d, DEC-103;
//! finding C-8 of DEC-102): FR-FLOW-046 and DSN-DVM-740 (one approval mechanism) over
//! STD-VER-020, STD-VER-021 and STD-LGS-041…043 of BPA 1.0-rc9 — requirements declared by
//! sheets for the class `ChangeSet`, eligibility by roles and principals, sequence,
//! separation of duties, delegation, the same approval item, approval tasks and the
//! evidence on the merge commit.
//!
//! The class is neutral: `Note` is a class written by change sets.
//!
//! Every test runs on the in-memory store and, when `UBOS_TEST_DATABASE` names a
//! PostgreSQL connection string, on PostgreSQL as well (each test in its own VAE scope).

use serde_json::{Value, json};
use ubos_dvm::Adapter;
use ubos_types::BpaError;

const NOW: &str = "2026-11-02T09:00:00.000000Z";
const ALICE: &str = "did:ubos:acme:01900000-0000-7000-8000-000000000020";
const BOB: &str = "did:ubos:acme:01900000-0000-7000-8000-000000000021";
const CAROL: &str = "did:ubos:acme:01900000-0000-7000-8000-000000000022";
const DAVE: &str = "did:ubos:acme:01900000-0000-7000-8000-000000000023";
const ERIN: &str = "did:ubos:acme:01900000-0000-7000-8000-000000000024";

/// The adapters a test runs on: `(backend, adapter)`.
fn adapters(test: &str) -> Vec<(&'static str, Adapter)> {
    let mut out = vec![("memory", Adapter::new().expect("memory adapter"))];
    match std::env::var("UBOS_TEST_DATABASE") {
        Ok(url) => {
            let n = test
                .bytes()
                .fold(31u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b)));
            let tenant = format!("01890a5d-5e00-7000-8000-{:012x}", n);
            let vae = format!("01890a5d-5e00-7001-8000-{:012x}", n);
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

fn uuid(n: u32) -> String {
    format!("01890a5d-ac9e-7{:03x}-8000-{:012x}", n & 0xfff, n)
}

fn field(name: &str, type_: &str) -> Value {
    json!({"name": name, "type": type_, "label": name, "description": name})
}

/// A change-set action with further members.
fn cs(a: &mut Adapter, n: u32, action: &str, more: Value) -> Result<Value, BpaError> {
    let mut i = json!({"action": action, "id": uuid(n)});
    for (k, v) in more.as_object().into_iter().flatten() {
        i[k] = v.clone();
    }
    a.execute("change_set", &i)
}

fn must(a: &mut Adapter, n: u32, action: &str, more: Value) -> Value {
    cs(a, n, action, more.clone())
        .unwrap_or_else(|e| panic!("{action} {more}: {e} {:?}", e.details))
}

fn approve(a: &mut Adapter, n: u32, who: &str, more: Value) -> Result<Value, BpaError> {
    let mut m = more;
    m["approver"] = json!(who);
    cs(a, n, "approve", m)
}

/// The details of a denied approval.
fn denied(a: &mut Adapter, n: u32, who: &str, more: Value) -> Value {
    match approve(a, n, who, more.clone()) {
        Ok(v) => panic!("approve by {who} {more} gave {v}"),
        Err(e) => {
            assert_eq!(e.code, "IAM.DENIED", "{who} {more}: {e}");
            e.details.unwrap_or(Value::Null)
        }
    }
}

/// A branch from `main` with a note written by `author`, opened and submitted as change
/// set `n` by `author`.
fn propose(a: &mut Adapter, n: u32, author: &str) -> Value {
    let branch = format!("feature/c{n}");
    ok(a, "create_branch", json!({"name": branch, "from": "main"}));
    ok(
        a,
        "commit",
        json!({"branch": branch, "process": {"initiator": author},
            "changes": [{"op": "create", "object_id": uuid(1000 + n), "class": "Note",
                "slug": format!("n-{n}"), "body": {"text": format!("note {n}")}}]}),
    );
    must(
        a,
        n,
        "open",
        json!({"source": branch, "target": "main", "title": "a note", "principal": author}),
    );
    must(a, n, "submit", json!({"principal": author}))
}

/// A VAE whose `main` has the class `Note` (written by change sets) and, when given, a
/// sheet with declarations for the class `ChangeSet`, brought in by a first change set.
fn start(a: &mut Adapter, declarations: Option<&str>) {
    ok(a, "reset", json!({}));
    ok(a, "set_now", json!({"now": NOW}));
    ok(
        a,
        "load_genesis",
        json!({"classes": [{
            "name": "Note", "namespace": "acme.work", "kind": "definition", "parent": "DataObject",
            "label": "Note", "description": "A note", "schema_version": 1,
            "write_policy": "change_set", "fields": [field("text", "text")],
        }]}),
    );
    if let Some(d) = declarations {
        sheet(a, 1, 60, &format!("ChangeSet {{ {d} }}"));
    }
}

/// Bring a sheet into `main` by change set `n`, approved by Erin as BPA 1.0-rc9 has it
/// without a declaration.
fn sheet(a: &mut Adapter, n: u32, object: u32, source: &str) {
    let branch = format!("feature/s{n}");
    ok(a, "create_branch", json!({"name": branch, "from": "main"}));
    ok(
        a,
        "commit",
        json!({"branch": branch, "changes": [{"op": "create", "object_id": uuid(object),
            "class": "GovernanceSheet", "slug": format!("sheet-{object}"),
            "body": {"name": format!("acme.s{object}"), "description": "rules", "layer": "tenant",
                "source": source}}]}),
    );
    must(
        a,
        n,
        "open",
        json!({"source": branch, "target": "main", "title": "rules"}),
    );
    must(a, n, "submit", json!({}));
    approve(a, n, ERIN, json!({})).expect("approve");
    must(a, n, "merge", json!({}));
}

/// The approval evidence of the commit that last wrote an object of `main`.
fn evidence(a: &mut Adapter, object: u32) -> Value {
    let trail = ok(
        a,
        "audit",
        json!({"branch": "main", "object_id": uuid(object)}),
    );
    let items = trail["items"]
        .as_array()
        .or_else(|| trail.as_array())
        .cloned()
        .unwrap_or_else(|| panic!("no trail in {trail}"));
    let mut e = items
        .last()
        .map(|x| x["why"]["approvals"].clone())
        .unwrap_or(Value::Null);
    // BPA 1.0-rc10 (STD-LGS-043): an item carries the decisions that counted
    for item in e.as_array_mut().into_iter().flatten() {
        let decisions = item["decisions"].as_array().cloned().unwrap_or_default();
        assert_eq!(
            decisions.len(),
            item["approvers"].as_array().map_or(0, Vec::len)
        );
        item.as_object_mut().expect("item").remove("decisions");
    }
    e
}

/// The default requirement of a change set into `main` (STD-VER-020 since 1.0-rc10): one
/// approval by a principal that made none of its changes.
fn default_requirement(submitted: &Value) {
    let r = submitted["requirements"].as_array().expect("requirements");
    assert_eq!(r.len(), 1, "{submitted}");
    assert_eq!(r[0]["step"], json!("approval"));
    assert_eq!(r[0]["count"], json!(1));
}

/// Without a declaration a change set into `main` needs one approval by a principal that
/// made none of its changes (STD-VER-020 since BPA 1.0-rc10). The item takes the members of STD-LGS-043, and the
/// merge commit carries the evidence.
#[test]
fn without_a_declaration_one_approval_is_final() {
    for (backend, mut a) in adapters("default") {
        let a = &mut a;
        start(a, None);
        let submitted = propose(a, 10, ALICE);
        assert_eq!(submitted["state"], json!("submitted"), "{backend}");
        default_requirement(&submitted);
        let r = approve(
            a,
            10,
            BOB,
            json!({"auth_level": "strong", "comment": "looks right"}),
        )
        .expect("approve");
        assert_eq!(r["state"], json!("approved"), "{backend}");
        assert_eq!(
            r["approvals"],
            json!([{"approver": BOB, "decision": "approve", "preview": submitted["preview"],
                "at": NOW, "auth_level": "strong", "comment": "looks right",
                "step": "approval", "counts_for": [0]}]),
            "{backend}"
        );
        let merged = must(a, 10, "merge", json!({}));
        assert_eq!(merged["state"], json!("merged"), "{backend}");
        // STD-LGS-043, FR-FLOW-046: the merge commit references the change set, its
        // preview and the approvers, as the commit of a pending change does
        assert_eq!(
            evidence(a, 1010),
            json!([{"change_set_id": uuid(10), "preview": submitted["preview"],
                "approvers": [BOB]}]),
            "{backend}"
        );
    }
}

/// DSN-DVM-740, FR-FLOW-046: the requirements of a change set come from the declarations
/// of the sheets in force on its target, and its approvals go through the checks of
/// STD-LGS-041 and STD-LGS-042.
#[test]
fn declared_requirements_use_the_approval_path() {
    for (backend, mut a) in adapters("declared") {
        let a = &mut a;
        start(a, Some("approvals: {count: 2, roles: [\"reviewer\"]};"));
        for who in [ALICE, BOB, CAROL] {
            ok(a, "principal", json!({"did": who, "roles": ["reviewer"]}));
        }
        let submitted = propose(a, 10, ALICE);
        assert_eq!(
            submitted["requirements"],
            json!([{"step": "approval", "object_id": uuid(10), "port": "merge", "count": 2,
                "order": "any", "roles": ["reviewer"]}]),
            "{backend}"
        );
        // DSN-DVM-741: the author and submitter is a maker, whatever role it holds
        assert_eq!(
            denied(a, 10, ALICE, json!({})),
            json!({"sod": "maker_checker", "principal": ALICE}),
            "{backend}"
        );
        // STD-LGS-041: an approver without the role is not eligible
        assert_eq!(
            denied(a, 10, DAVE, json!({})),
            json!({"approval": "not_eligible", "principal": DAVE}),
            "{backend}"
        );
        // STD-LGS-043: the request names the preview it decides on
        assert_eq!(
            denied(a, 10, BOB, json!({"preview": "sha256:other"})),
            json!({"approval": "preview_mismatch", "principal": BOB}),
            "{backend}"
        );
        // the first approval is not final: the change set stays submitted (DSN-DVM-740
        // acceptance) and cannot be merged
        let one = approve(
            a,
            10,
            BOB,
            json!({"comment": "fine", "preview": submitted["preview"]}),
        )
        .expect("first");
        assert_eq!(one["state"], json!("submitted"), "{backend}");
        assert_eq!(
            one["approvals"],
            json!([{"approver": BOB, "decision": "approve", "preview": submitted["preview"],
                "at": NOW, "auth_level": "basic", "step": "approval", "counts_for": [0],
                "comment": "fine"}]),
            "{backend}"
        );
        let e = cs(a, 10, "merge", json!({})).expect_err("not approved");
        assert_eq!(e.code, "FLOW.TRANSITION_NOT_ALLOWED", "{backend}");
        // STD-LGS-042: one decision per principal
        assert_eq!(
            denied(a, 10, BOB, json!({})),
            json!({"sod": "one_decision_per_principal", "principal": BOB}),
            "{backend}"
        );
        // delegation (STD-LGS-041 since 1.0-rc9): Dave decides for Carol only with a
        // delegation from her; the approval counts for Carol
        assert_eq!(
            denied(a, 10, DAVE, json!({"on_behalf_of": CAROL})),
            json!({"approval": "no_delegation", "principal": DAVE, "on_behalf_of": CAROL}),
            "{backend}"
        );
        ok(
            a,
            "delegation",
            json!({"delegator": CAROL, "delegate": DAVE}),
        );
        let two = approve(a, 10, DAVE, json!({"on_behalf_of": CAROL})).expect("second");
        assert_eq!(two["state"], json!("approved"), "{backend}");
        assert_eq!(
            two["approvals"][1]["on_behalf_of"],
            json!(CAROL),
            "{backend}"
        );
        assert_eq!(two["approvals"][1]["counts_for"], json!([0]), "{backend}");
        let merged = must(a, 10, "merge", json!({}));
        assert_eq!(merged["state"], json!("merged"), "{backend}");
        assert_eq!(
            evidence(a, 1010),
            json!([{"change_set_id": uuid(10), "preview": submitted["preview"],
                "approvers": [BOB, DAVE]}]),
            "{backend}"
        );
    }
}

/// STD-VER-021: a changed preview voids the approvals, on the shared path as before; a
/// rejection is recorded as an item; named principals approve in their order.
#[test]
fn approvals_follow_the_preview_the_sequence_and_rejections() {
    for (backend, mut a) in adapters("sequence") {
        let a = &mut a;
        start(
            a,
            Some(&format!(
                "approvals: {{count: 2, principals: [\"{BOB}\", \"{CAROL}\"], order: \"sequence\"}};"
            )),
        );
        let submitted = propose(a, 10, ALICE);
        assert_eq!(
            denied(a, 10, CAROL, json!({})),
            json!({"approval": "out_of_sequence", "principal": CAROL}),
            "{backend}"
        );
        let one = approve(a, 10, BOB, json!({})).expect("first");
        assert_eq!(one["state"], json!("submitted"), "{backend}");
        // the source changes: the preview changes, the approval is void and the
        // requirements are fixed again; the author of the new commit is a maker too
        ok(
            a,
            "commit",
            json!({"branch": "feature/c10", "process": {"initiator": BOB},
                "changes": [{"op": "create", "object_id": uuid(2000), "class": "Note",
                    "slug": "n-2000", "body": {"text": "more"}}]}),
        );
        let again = must(a, 10, "get", json!({}));
        assert_eq!(again["state"], json!("submitted"), "{backend}");
        assert_eq!(again["approvals"], json!([]), "{backend}");
        assert_ne!(again["preview"], submitted["preview"], "{backend}");
        assert_eq!(again["requirements"][0]["count"], json!(2), "{backend}");
        assert_eq!(
            denied(a, 10, BOB, json!({})),
            json!({"sod": "maker_checker", "principal": BOB}),
            "{backend}"
        );

        // a rejection is an item of the same schema and ends the change set
        propose(a, 11, ALICE);
        approve(a, 11, BOB, json!({})).expect("first");
        let r = cs(a, 11, "reject", json!({"approver": CAROL, "comment": "no"})).expect("reject");
        assert_eq!(r["state"], json!("rejected"), "{backend}");
        assert_eq!(r["approvals"][1]["decision"], json!("reject"), "{backend}");
        assert_eq!(r["approvals"][1]["comment"], json!("no"), "{backend}");
        let e = cs(a, 11, "merge", json!({})).expect_err("rejected");
        assert_eq!(e.code, "FLOW.TRANSITION_NOT_ALLOWED", "{backend}");

        // in sequence both approve, and the change set merges
        propose(a, 12, ALICE);
        approve(a, 12, BOB, json!({})).expect("first");
        let two = approve(a, 12, CAROL, json!({})).expect("second");
        assert_eq!(two["state"], json!("approved"), "{backend}");
        assert_eq!(
            must(a, 12, "merge", json!({}))["state"],
            json!("merged"),
            "{backend}"
        );
    }
}

/// A declaration that changes on the target after the submission voids the approvals
/// given under the earlier one.
#[test]
fn a_changed_declaration_voids_earlier_approvals() {
    for (backend, mut a) in adapters("redeclared") {
        let a = &mut a;
        start(a, None);
        ok(a, "principal", json!({"did": BOB, "roles": ["reviewer"]}));
        ok(a, "principal", json!({"did": CAROL, "roles": ["auditor"]}));
        let submitted = propose(a, 10, ALICE);
        default_requirement(&submitted);
        // a sheet reaches the target before the change set is decided
        sheet(
            a,
            2,
            61,
            "ChangeSet { approvals: {count: 1, roles: [\"auditor\"]}; }",
        );
        assert_eq!(
            denied(a, 10, BOB, json!({})),
            json!({"approval": "not_eligible", "principal": BOB}),
            "{backend}"
        );
        let now = must(a, 10, "get", json!({}));
        assert_eq!(
            now["requirements"][0]["roles"],
            json!(["auditor"]),
            "{backend}"
        );
        let r = approve(a, 10, CAROL, json!({})).expect("auditor");
        assert_eq!(r["state"], json!("approved"), "{backend}");
        assert_eq!(r["approvals"][0]["step"], json!("approval"), "{backend}");
    }
}

/// DSN-DVM-743 on the shared path: with approval tasks on, a change set with declared
/// requirements has a task per requirement, completed by the approvals.
#[test]
fn a_change_set_has_approval_tasks() {
    for (backend, mut a) in adapters("tasks") {
        let a = &mut a;
        start(a, Some("approvals: {count: 1, roles: [\"reviewer\"]};"));
        ok(a, "principal", json!({"did": BOB, "roles": ["reviewer"]}));
        a.engine_mut().approval_tasks = true;
        propose(a, 10, ALICE);
        let tasks = a
            .engine_mut()
            .tasks_of("change_set", &uuid(10))
            .expect("tasks");
        assert_eq!(tasks.len(), 1, "{backend} {tasks:?}");
        assert_eq!(tasks[0]["task_type"], json!("approval"), "{backend}");
        assert_eq!(tasks[0]["state"], json!("open"), "{backend}");
        assert_eq!(
            tasks[0]["assignee"],
            json!({"roles": ["reviewer"]}),
            "{backend}"
        );
        assert_eq!(
            tasks[0]["subject"],
            json!({"kind": "change_set", "id": uuid(10)}),
            "{backend}"
        );
        approve(a, 10, BOB, json!({})).expect("approve");
        let tasks = a
            .engine_mut()
            .tasks_of("change_set", &uuid(10))
            .expect("tasks");
        assert_eq!(tasks[0]["state"], json!("completed"), "{backend} {tasks:?}");
        assert_eq!(tasks[0]["outcome"], json!("approved"), "{backend}");
    }
}

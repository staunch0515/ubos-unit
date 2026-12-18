//! Approval requirements, separation of duties and approval evidence (PH-2 step 4c,
//! DEC-101): STD-LGS-041…043 of BPA 1.0-rc9 with the commit-time check of STD-TXN-060,
//! DSN-DVM-740…742 and -745, the directory of principals (adapter operation `principal`)
//! and the tasks of a pending change (DSN-DVM-743).
//!
//! The classes are those of the pending-change tests: `Item` with the command ports
//! `settle` and `spoil` and the query port `look`; a governance sheet requires approvals.
//!
//! Every test runs on the in-memory store and, when `UBOS_TEST_DATABASE` names a
//! PostgreSQL connection string, on PostgreSQL as well (each test in its own VAE scope).

use serde_json::{Value, json};
use ubos_dvm::Adapter;
use ubos_types::BpaError;

const NOW: &str = "2026-11-02T09:00:00.000000Z";
const BRANCH: &str = "feature/work";
const ALICE: &str = "did:ubos:acme:01900000-0000-7000-8000-000000000020";
const BOB: &str = "did:ubos:acme:01900000-0000-7000-8000-000000000021";
const CAROL: &str = "did:ubos:acme:01900000-0000-7000-8000-000000000022";
const ITEM_URI: &str = "ubos://acme/Item/i-1";

fn scope(test: &str) -> (String, String) {
    let n = test
        .bytes()
        .fold(13u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b)));
    (
        format!("01890a5d-4c00-7000-8000-{:012x}", n),
        format!("01890a5d-4c00-7001-8000-{:012x}", n),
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

fn item() -> String {
    uuid(1)
}

fn field(name: &str, type_: &str) -> Value {
    json!({"name": name, "type": type_, "label": name, "description": name})
}

fn port(name: &str, kind: &str) -> Value {
    json!({"name": name, "kind": kind, "description": name, "params": [],
        "permission": name, "impl": format!("acme.items#{name}")})
}

/// A VAE with one `Item` on a working branch and a sheet with the given declarations for
/// the class `Item`.
fn start(a: &mut Adapter, sheet: &str) {
    ok(a, "reset", json!({}));
    ok(a, "set_now", json!({"now": NOW}));
    let mut settle = port("settle", "command");
    settle["emits"] = json!(["ItemSettled"]);
    let classes = json!([{
        "name": "Item", "namespace": "acme.work", "kind": "definition", "parent": "DataObject",
        "label": "Item", "description": "An item of work", "schema_version": 1,
        "fields": [field("name", "text"), field("status", "text"), field("note", "text")],
        "events": [{"name": "ItemSettled", "description": "an item was settled"}],
        "validations": [{"name": "not_spoiled", "message": "an item is not spoiled",
            "rule": "this.status != \"spoiled\"", "severity": "error"}],
        "ports": [settle, port("spoil", "command"), port("look", "query")],
    }]);
    ok(a, "load_genesis", json!({"classes": classes}));
    ok(a, "create_branch", json!({"name": BRANCH, "from": "main"}));
    let get = json!({"do": "read.get", "args": {"target": "self_id"}});
    let logic = json!({"name": "acme.items", "abi": "1.0", "profile": "standard",
    "capabilities": ["commit", "read", "run", "emit"], "exports": ["settle", "spoil", "look"],
    "state": "committed", "tier": "host",
    "source": {"functions": {
        "settle": {"params": [], "body": [get,
            {"do": "commit.update", "args": {"target": "self_id", "set": {"status": "\"settled\""}}},
            {"do": "emit.event", "args": {"type": "\"ItemSettled\"", "subject": "self_id", "payload": {}}},
            {"return": "\"settled\""}]},
        "spoil": {"params": [], "body": [get,
            {"do": "commit.update", "args": {"target": "self_id", "set": {"status": "\"spoiled\""}}},
            {"return": "\"spoiled\""}]},
        "look": {"params": [], "body": [
            {"do": "read.get", "args": {"target": "self_id"}, "as": "o"},
            {"return": "o.fields.status"}]},
    }}});
    ok(
        a,
        "commit",
        json!({"branch": BRANCH, "changes": [
            {"op": "create", "object_id": uuid(50), "class": "Logic", "slug": "acme-items", "body": logic},
            {"op": "create", "object_id": item(), "class": "Item", "slug": "i-1",
                "body": {"name": "First", "status": "open"}},
        ]}),
    );
    add_sheet(a, 60, &format!("Item {{ {sheet} }}"));
}

fn add_sheet(a: &mut Adapter, n: u32, source: &str) {
    ok(
        a,
        "commit",
        json!({"branch": BRANCH, "changes": [{"op": "create", "object_id": uuid(n),
            "class": "GovernanceSheet", "slug": format!("sheet-{n}"),
            "body": {"name": format!("acme.s{n}"), "description": "rules", "layer": "tenant",
                "source": source}}]}),
    );
}

/// A port call of a principal as a named process.
fn call(port: &str, who: &str, process: u32, defer: bool) -> Value {
    let mut i = json!({"branch": BRANCH, "target": ITEM_URI, "port": port, "params": {},
        "process": {"process_id": uuid(process), "initiator": who}});
    if defer {
        i["defer"] = json!(true);
    }
    i
}

/// Request the settlement of the item as Alice; the pending change.
fn request(a: &mut Adapter, process: u32) -> Value {
    let out = ok(a, "execute", call("settle", ALICE, process, true));
    assert_eq!(out["result"], json!("settled"));
    assert!(
        out.get("cseq").is_none(),
        "a deferred process commits nothing: {out}"
    );
    out["pending"].clone()
}

fn pending(a: &mut Adapter, process: u32) -> Value {
    ok(
        a,
        "pending_change",
        json!({"pending_change_id": uuid(process)}),
    )
}

fn status(a: &mut Adapter) -> Value {
    ok(a, "read", json!({"branch": BRANCH, "object_id": item()}))["body"]["status"].clone()
}

const DAVE: &str = "did:ubos:acme:01900000-0000-7000-8000-000000000023";

fn decide(a: &mut Adapter, process: u32, who: &str, more: Value) -> Result<Value, BpaError> {
    let mut i = json!({"pending_change_id": uuid(process), "approver": who});
    for (k, v) in more.as_object().into_iter().flatten() {
        i[k] = v.clone();
    }
    a.execute("approve", &i)
}

/// The details of a denied decision.
fn denied(a: &mut Adapter, process: u32, who: &str, more: Value) -> Value {
    match decide(a, process, who, more.clone()) {
        Ok(v) => panic!("approve by {who} {more} gave {v}"),
        Err(e) => {
            assert_eq!(e.code, "IAM.DENIED", "{who} {more}: {e}");
            e.details.unwrap_or(Value::Null)
        }
    }
}

fn tasks_of(a: &mut Adapter, process: u32) -> Vec<Value> {
    a.engine_mut()
        .tasks_of("pending_change", &uuid(process))
        .expect("tasks")
}

#[test]
fn roles_come_from_the_request_or_the_directory() {
    for (backend, mut a) in adapters("roles") {
        let a = &mut a;
        start(a, "approvals: {count: 1, roles: [\"controller\"]};");
        request(a, 101);
        // no role stated, no directory entry
        assert_eq!(
            denied(a, 101, BOB, json!({})),
            json!({"approval": "not_eligible", "principal": BOB}),
            "{backend}"
        );
        assert_eq!(
            denied(a, 101, BOB, json!({"roles": ["clerk"]})),
            json!({"approval": "not_eligible", "principal": BOB})
        );
        // nothing was recorded by the denied decisions
        assert_eq!(pending(a, 101)["approvals"], json!([]), "{backend}");
        // the directory gives the role; roles stated by the request take precedence
        let entry = ok(a, "principal", json!({"did": BOB, "roles": ["controller"]}));
        assert_eq!(
            entry,
            json!({"did": BOB, "clearances": ["internal"], "roles": ["controller"]})
        );
        assert_eq!(
            denied(a, 101, BOB, json!({"roles": ["clerk"]})),
            json!({"approval": "not_eligible", "principal": BOB})
        );
        let done = decide(a, 101, BOB, json!({})).expect("approve");
        assert_eq!(done["state"], json!("applied"), "{backend}: {done}");
        assert_eq!(done["approvals"][0]["counts_for"], json!([0]));
        assert_eq!(status(a), json!("settled"), "{backend}");
        // a role stated by the request is enough without an entry
        request(a, 102);
        let done = decide(a, 102, CAROL, json!({"roles": ["controller"]})).expect("approve");
        assert_eq!(done["approvals"][0]["approver"], json!(CAROL), "{backend}");
    }
}

#[test]
fn named_principals_approve_in_their_sequence() {
    for (backend, mut a) in adapters("sequence") {
        let a = &mut a;
        start(
            a,
            &format!(
                "approvals: {{count: 2, principals: [\"{BOB}\", \"{CAROL}\"], order: \"sequence\"}};"
            ),
        );
        request(a, 101);
        assert_eq!(
            denied(a, 101, DAVE, json!({"roles": ["controller"]})),
            json!({"approval": "not_eligible", "principal": DAVE}),
            "{backend}"
        );
        assert_eq!(
            denied(a, 101, CAROL, json!({})),
            json!({"approval": "out_of_sequence", "principal": CAROL}),
            "{backend}"
        );
        let one = decide(a, 101, BOB, json!({})).expect("first");
        assert_eq!(one["state"], json!("pending"), "{backend}");
        let two = decide(a, 101, CAROL, json!({})).expect("second");
        assert_eq!(two["state"], json!("applied"), "{backend}: {two}");
    }
}

#[test]
fn separation_of_duties_covers_the_approver_and_the_principal_acted_for() {
    for (backend, mut a) in adapters("sod") {
        let a = &mut a;
        start(a, "approvals: {count: 2, incompatible: [\"look\"]};");
        request(a, 101);
        // the maker, in its own name or acted for (DSN-DVM-741)
        assert_eq!(
            denied(a, 101, ALICE, json!({})),
            json!({"sod": "maker_checker", "principal": ALICE}),
            "{backend}"
        );
        ok(
            a,
            "delegation",
            json!({"delegator": ALICE, "delegate": BOB}),
        );
        assert_eq!(
            denied(a, 101, BOB, json!({"on_behalf_of": ALICE})),
            json!({"sod": "maker_checker", "principal": ALICE}),
            "{backend}"
        );
        // an incompatible duty of the delegate denies an approval on behalf (FR-FLOW-092)
        ok(a, "delegation", json!({"delegator": BOB, "delegate": DAVE}));
        ok(a, "execute", call("look", DAVE, 102, false));
        assert_eq!(
            denied(a, 101, DAVE, json!({"on_behalf_of": BOB})),
            json!({"sod": "incompatible_duty", "duty": "look", "principal": DAVE}),
            "{backend}"
        );
        // one decision per principal, whether it decided itself or was acted for
        ok(
            a,
            "delegation",
            json!({"delegator": BOB, "delegate": CAROL}),
        );
        let one = decide(a, 101, CAROL, json!({"on_behalf_of": BOB})).expect("on behalf");
        assert_eq!(one["state"], json!("pending"), "{backend}");
        assert_eq!(one["approvals"][0]["on_behalf_of"], json!(BOB));
        for (who, more, principal) in [
            (BOB, json!({}), BOB),
            (CAROL, json!({}), CAROL),
            (CAROL, json!({"decision": "reject"}), CAROL),
        ] {
            assert_eq!(
                denied(a, 101, who, more),
                json!({"sod": "one_decision_per_principal", "principal": principal}),
                "{backend}"
            );
        }
        assert_eq!(
            pending(a, 101)["approvals"].as_array().map(Vec::len),
            Some(1)
        );
    }
}

#[test]
fn the_principal_a_requester_acted_for_is_a_maker() {
    for (backend, mut a) in adapters("maker") {
        let a = &mut a;
        start(a, "approvals: 1;");
        let mut i = call("settle", ALICE, 101, true);
        i["process"]["on_behalf_of"] = json!(DAVE);
        ok(a, "execute", i);
        assert_eq!(
            denied(a, 101, DAVE, json!({})),
            json!({"sod": "maker_checker", "principal": DAVE}),
            "{backend}"
        );
        let done = decide(a, 101, BOB, json!({})).expect("approve");
        assert_eq!(done["state"], json!("applied"), "{backend}");
    }
}

#[test]
fn an_approval_on_behalf_needs_a_delegation_in_force_that_covers_it() {
    for (backend, mut a) in adapters("delegation") {
        let a = &mut a;
        start(a, "approvals: {count: 1, roles: [\"controller\"]};");
        ok(a, "principal", json!({"did": BOB, "roles": ["controller"]}));
        request(a, 101);
        assert_eq!(
            denied(a, 101, CAROL, json!({"on_behalf_of": BOB})),
            json!({"approval": "no_delegation", "principal": CAROL, "on_behalf_of": BOB}),
            "{backend}"
        );
        // a delegation that ended
        ok(
            a,
            "delegation",
            json!({"delegator": BOB, "delegate": CAROL, "until": "2026-11-01T00:00:00.000000Z"}),
        );
        let e = decide(a, 101, CAROL, json!({"on_behalf_of": BOB})).expect_err("expired");
        assert_eq!(e.code, "IAM.DELEGATION_EXPIRED", "{backend}");
        assert_eq!(
            e.details,
            Some(json!({"principal": CAROL, "on_behalf_of": BOB,
                "until": "2026-11-01T00:00:00.000000Z"}))
        );
        // a delegation for the tasks only, then for another class
        ok(
            a,
            "delegation",
            json!({"delegator": BOB, "delegate": CAROL, "scope": {"uses": ["task"]}}),
        );
        assert_eq!(
            denied(a, 101, CAROL, json!({"on_behalf_of": BOB}))["approval"],
            json!("delegation_scope"),
            "{backend}"
        );
        ok(
            a,
            "delegation",
            json!({"delegator": BOB, "delegate": CAROL, "scope": {"classes": ["Logic"]}}),
        );
        assert_eq!(
            denied(a, 101, CAROL, json!({"on_behalf_of": BOB})),
            json!({"approval": "delegation_scope", "scope": "classes", "principal": CAROL,
                "on_behalf_of": BOB}),
            "{backend}"
        );
        // the roles of the delegate do not count: the principal acted for must be eligible
        ok(
            a,
            "delegation",
            json!({"delegator": DAVE, "delegate": CAROL}),
        );
        assert_eq!(
            denied(
                a,
                101,
                CAROL,
                json!({"on_behalf_of": DAVE, "roles": ["controller"]})
            ),
            json!({"approval": "not_eligible", "principal": DAVE}),
            "{backend}"
        );
        // in force and covering the class of the object: counts once, for the delegator
        ok(
            a,
            "delegation",
            json!({"delegator": BOB, "delegate": CAROL, "scope": {"classes": ["Item"]}}),
        );
        let done = decide(a, 101, CAROL, json!({"on_behalf_of": BOB})).expect("approve");
        assert_eq!(done["state"], json!("applied"), "{backend}: {done}");
        let ap = &done["approvals"][0];
        assert_eq!(ap["approver"], json!(CAROL));
        assert_eq!(ap["on_behalf_of"], json!(BOB));
        assert_eq!(ap["counts_for"], json!([0]));
    }
}

#[test]
fn the_applying_commit_carries_the_approval_evidence() {
    for (backend, mut a) in adapters("evidence") {
        let a = &mut a;
        start(a, "approvals: 2;");
        let p = request(a, 101);
        // a decision names its preview; another one is denied and nothing is recorded
        assert_eq!(
            denied(a, 101, BOB, json!({"preview": "sha256:00"})),
            json!({"approval": "preview_mismatch", "principal": BOB}),
            "{backend}"
        );
        decide(
            a,
            101,
            BOB,
            json!({"preview": p["preview"], "comment": "ok"}),
        )
        .expect("first");
        let done = decide(a, 101, CAROL, json!({"auth_level": "strong"})).expect("second");
        assert_eq!(done["state"], json!("applied"), "{backend}: {done}");
        assert_eq!(done["approvals"][0]["comment"], json!("ok"));
        assert_eq!(done["approvals"][1]["auth_level"], json!("strong"));
        let evidence = json!([{"pending_change_id": uuid(101), "preview": p["preview"],
            "approvers": [BOB, CAROL]}]);
        // the audit trail of the object shows the evidence of the applying commit
        let whys = |a: &mut Adapter| -> Vec<Value> {
            let trail = ok(a, "audit", json!({"branch": BRANCH, "object_id": item()}));
            let list = trail.as_array().cloned().unwrap_or_else(|| {
                trail
                    .as_object()
                    .into_iter()
                    .flat_map(|m| m.values())
                    .find_map(|v| v.as_array().cloned())
                    .unwrap_or_default()
            });
            list.iter()
                .filter(|r| r["when"]["cseq"].is_number())
                .map(|r| {
                    // BPA 1.0-rc10 (STD-LGS-043): an item carries the decisions that counted
                    let mut e = r["why"]["approvals"].clone();
                    for item in e.as_array_mut().into_iter().flatten() {
                        assert_eq!(item["decisions"].as_array().map_or(0, Vec::len), 2);
                        item.as_object_mut().expect("item").remove("decisions");
                    }
                    json!([r["when"]["cseq"], e])
                })
                .collect()
        };
        let applied = whys(a);
        assert!(
            applied.contains(&json!([done["cseq"], evidence])),
            "{backend}: {applied:?}"
        );
        assert_eq!(
            applied.iter().filter(|w| !w[1].is_null()).count(),
            1,
            "{backend}: {applied:?}"
        );
        // a caller cannot state the evidence of a commit
        let head = ok(a, "read", json!({"branch": BRANCH, "object_id": item()}));
        let mut body = head["body"].clone();
        body["note"] = json!("plain");
        ok(
            a,
            "commit",
            json!({"branch": BRANCH, "process": {"process_id": uuid(103), "approvals": evidence},
                "changes": [{"op": "update", "object_id": item(), "base": head["version_hash"],
                    "body": body}]}),
        );
        let after = whys(a);
        assert_eq!(after.len(), applied.len() + 1, "{backend}: {after:?}");
        assert_eq!(
            after.iter().filter(|w| !w[1].is_null()).count(),
            1,
            "{backend}: {after:?}"
        );
    }
}

#[test]
fn a_pending_change_has_one_task_per_requirement() {
    for (backend, mut a) in adapters("tasks") {
        let a = &mut a;
        start(a, "approvals: {count: 2, roles: [\"controller\"]};");
        let roles = json!({"roles": ["controller"]});
        // off unless the host sets it: no task, no commit on main
        request(a, 100);
        assert!(a.engine_mut().registry.decl("Task").is_err(), "{backend}");
        a.engine_mut().approval_tasks = true;
        request(a, 101);
        let tasks = tasks_of(a, 101);
        assert_eq!(tasks.len(), 1, "{backend}: {tasks:?}");
        let t = &tasks[0];
        assert_eq!(t["task_type"], json!("approval"));
        assert_eq!(t["state"], json!("open"));
        assert_eq!(t["assignee"], roles);
        assert_eq!(
            t["subject"],
            json!({"kind": "pending_change", "id": uuid(101)})
        );
        assert_eq!(t["attributes"]["requirement"], json!(0));
        assert_eq!(t["created_by"], json!(ALICE));
        // the task shows in the inbox of a holder of the role
        let inbox = ok(
            a,
            "inbox",
            json!({"principal": BOB, "roles": ["controller"]}),
        );
        assert!(inbox.to_string().contains(&uuid(101)), "{backend}: {inbox}");
        // the task is decided by the approval, not completed by hand
        let e = fails(
            a,
            "task_complete",
            json!({"task_id": t["task_id"], "outcome": "approved", "principal": BOB,
                "roles": ["controller"]}),
        );
        assert_eq!(e.code, "IAM.DENIED", "{backend}");
        assert_eq!(
            e.details.expect("details")["task"],
            json!("decided_by_approval")
        );
        // one approval of two: the requirement is not met, the task stays
        decide(a, 101, BOB, roles.clone()).expect("first");
        assert_eq!(tasks_of(a, 101)[0]["state"], json!("open"), "{backend}");
        let done = decide(a, 101, CAROL, roles.clone()).expect("second");
        assert_eq!(done["state"], json!("applied"), "{backend}: {done}");
        let t = &tasks_of(a, 101)[0];
        assert_eq!(t["state"], json!("completed"), "{backend}: {t}");
        assert_eq!(t["outcome"], json!("approved"));
        assert_eq!(t["ended_by"], json!(CAROL));
        assert_eq!(status(a), json!("settled"), "{backend}");
    }
    // a rejection completes the task; a withdrawal, an invalidation and an expiry cancel it
    for (backend, mut a) in adapters("tasks-end") {
        let a = &mut a;
        start(
            a,
            "approvals: {count: 1, roles: [\"controller\"], expires_in: \"P2D\"};",
        );
        a.engine_mut().approval_tasks = true;
        let roles = json!({"roles": ["controller"]});
        request(a, 201);
        let mut reject = roles.clone();
        reject["decision"] = json!("reject");
        let r = decide(a, 201, BOB, reject).expect("reject");
        assert_eq!(r["state"], json!("rejected"), "{backend}");
        let t = &tasks_of(a, 201)[0];
        assert_eq!(
            (&t["state"], &t["outcome"], &t["ended_by"]),
            (&json!("completed"), &json!("rejected"), &json!(BOB)),
            "{backend}"
        );
        request(a, 202);
        ok(
            a,
            "withdraw_pending_change",
            json!({"pending_change_id": uuid(202), "principal": ALICE}),
        );
        let t = &tasks_of(a, 202)[0];
        assert_eq!(
            (&t["state"], &t["outcome"], &t["ended_by"]),
            (&json!("cancelled"), &json!("withdrawn"), &json!(ALICE)),
            "{backend}"
        );
        request(a, 203);
        request(a, 204);
        // the item moves: the next read invalidates the pending change 203
        let head = ok(a, "read", json!({"branch": BRANCH, "object_id": item()}));
        let mut body = head["body"].clone();
        body["name"] = json!("Moved");
        ok(
            a,
            "commit",
            json!({"branch": BRANCH, "changes": [{"op": "update", "object_id": item(),
                "base": head["version_hash"], "body": body}]}),
        );
        assert_eq!(pending(a, 203)["state"], json!("invalidated"), "{backend}");
        let t = &tasks_of(a, 203)[0];
        assert_eq!(
            (&t["state"], &t["outcome"]),
            (&json!("cancelled"), &json!("invalidated")),
            "{backend}"
        );
        // the expiry passes: the sweep expires 204 and cancels its task
        ok(a, "set_now", json!({"now": "2026-11-05T09:00:00.000000Z"}));
        ok(a, "sweep_pending_changes", json!({}));
        let t = &tasks_of(a, 204)[0];
        assert_eq!(
            (&t["state"], &t["outcome"]),
            (&json!("cancelled"), &json!("expired")),
            "{backend}"
        );
    }
}

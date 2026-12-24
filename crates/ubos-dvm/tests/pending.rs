//! Deferred commits and pending changes (PH-2 step 4b, DEC-101): STD-TXN-060 of BPA
//! 1.0-rc9 with DSN-DVM-550 (deferred commits), DSN-DVM-551 (application with full
//! re-validation, invalidation is final, re-runs) and DSN-DVM-552 (expiry), through the
//! adapter operations `execute` with `defer`, `pending_change` and `approve` and the
//! kernel operations `withdraw_pending_change`, `pending_changes` and
//! `sweep_pending_changes`.
//!
//! The classes are neutral: `Item` has a command port `settle` that sets its status and
//! emits `ItemSettled`, a command port `spoil` that writes a value its validation
//! rejects, and a query port `look`. A governance sheet requires approvals for the
//! command ports.
//!
//! Every test runs on the in-memory store and, when `UBOS_TEST_DATABASE` names a
//! PostgreSQL connection string, on PostgreSQL as well (each test in its own VAE scope).

use serde_json::{Value, json};
use ubos_dvm::Adapter;
use ubos_dvm::store::PendingFilter;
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
        .fold(11u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b)));
    (
        format!("01890a5d-4b00-7000-8000-{:012x}", n),
        format!("01890a5d-4b00-7001-8000-{:012x}", n),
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

fn approve(a: &mut Adapter, process: u32, who: &str) -> Value {
    ok(
        a,
        "approve",
        json!({"pending_change_id": uuid(process), "approver": who}),
    )
}

/// A decision on a pending change that has ended is refused with its state (STD-TXN-060
/// since 1.0-rc13, finding LV-21).
fn refused(a: &mut Adapter, op: &str, mut input: Value, process: u32, state: &str) {
    input["pending_change_id"] = json!(uuid(process));
    let e = fails(a, op, input);
    assert_eq!(e.code, "FLOW.TRANSITION_NOT_ALLOWED", "{op}: {e}");
    assert_eq!(
        e.details,
        Some(json!({"pending_change_id": uuid(process), "state": state})),
        "{op}"
    );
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

/// Change the item outside the pending change, so that its base moves.
fn touch(a: &mut Adapter, name: &str) {
    let head = ok(a, "read", json!({"branch": BRANCH, "object_id": item()}));
    let mut body = head["body"].clone();
    body["name"] = json!(name);
    ok(
        a,
        "commit",
        json!({"branch": BRANCH, "changes": [{"op": "update", "object_id": item(),
            "base": head["version_hash"], "body": body}]}),
    );
}

fn effects(a: &mut Adapter, type_: &str) -> Vec<Value> {
    ok(a, "outbox", json!({}))["effects"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|e| e["type"] == json!(type_))
        .collect()
}

#[test]
fn a_deferred_call_stores_a_pending_change_and_commits_nothing() {
    for (backend, mut a) in adapters("deferred") {
        let a = &mut a;
        start(a, "approvals: 1;");
        // without `defer` a required approval stops the call
        let e = fails(a, "execute", call("settle", ALICE, 100, false));
        assert_eq!(e.code, "RULE.DECISION_REQUIRES", "{backend}");
        let head = ok(a, "branch_info", json!({"branch": BRANCH}));
        let pc = request(a, 101);
        assert_eq!(pc["state"], json!("pending"), "{backend}: {pc}");
        assert_eq!(pc["pending_change_id"], json!(uuid(101)));
        assert_eq!(pc["target_branch"], json!(BRANCH));
        assert_eq!(pc["initiator"], json!(ALICE));
        assert_eq!(pc["approvals"], json!([]));
        assert_eq!(
            pc["requirements"],
            json!([{"step": "approval", "object_id": item(), "port": "settle", "count": 1, "order": "any"}])
        );
        // every pending change expires: 30 days after the request by default
        assert_eq!(pc["expires_at"], json!("2026-12-02T09:00:00.000000Z"));
        assert!(
            pc["preview"]
                .as_str()
                .is_some_and(|p| p.starts_with("sha256:"))
        );
        // the target is unchanged and the branch has no new commit
        assert_eq!(status(a), json!("open"), "{backend}");
        assert_eq!(ok(a, "branch_info", json!({"branch": BRANCH})), head);
        // the process ended committed without a commit, in the kernel phase `deferred`
        let p = ok(a, "process_info", json!({"process_id": uuid(101)}));
        assert_eq!(p["state"], json!("committed"), "{backend}: {p}");
        assert_eq!(p["commits"], json!([]));
        // the phases of a process are kept by the in-memory store only
        if let Some(phases) = p["phases"].as_array() {
            assert_eq!(phases.last(), Some(&json!("deferred")), "{backend}");
        }
        // the effects of the process are held; the request itself is announced
        assert!(effects(a, "ItemSettled").is_empty(), "{backend}");
        assert_eq!(effects(a, "PendingChangeRequested").len(), 1, "{backend}");
        assert_eq!(pending(a, 101), pc);
        let listed = ok(
            a,
            "pending_changes",
            json!({"state": "pending", "branch": BRANCH}),
        );
        assert_eq!(listed["items"], json!([pc]));
        let none = ok(a, "pending_changes", json!({"initiator": BOB}));
        assert_eq!(none["items"], json!([]));
        // the process of a pending change stores one pending change
        let e = fails(a, "execute", call("settle", ALICE, 101, true));
        assert_eq!(e.code, "MODEL.CONSTRAINT_VIOLATED", "{backend}");
        let e = fails(a, "pending_change", json!({"pending_change_id": uuid(999)}));
        assert_eq!(e.code, "IAM.NOT_FOUND", "{backend}");
        // a query port has no decision and a call that needs no approval commits at once
        let looked = ok(a, "execute", call("look", BOB, 102, true));
        assert_eq!(looked["result"], json!("open"));
        assert!(looked.get("pending").is_none(), "{backend}");
    }
}

#[test]
fn the_final_approval_applies_the_change_with_its_effects() {
    for (backend, mut a) in adapters("applied") {
        let a = &mut a;
        start(a, "approvals: 2;");
        let pc = request(a, 101);
        let before = ok(a, "branch_info", json!({"branch": BRANCH}));
        let one = approve(a, 101, BOB);
        assert_eq!(one["state"], json!("pending"), "{backend}: {one}");
        assert_eq!(one["approvals"].as_array().map(Vec::len), Some(1));
        assert_eq!(one["approvals"][0]["approver"], json!(BOB));
        assert_eq!(one["approvals"][0]["preview"], pc["preview"]);
        assert_eq!(one["approvals"][0]["counts_for"], json!([0]));
        assert_eq!(status(a), json!("open"), "{backend}");
        // an approval names the preview it was given on
        let e = fails(
            a,
            "approve",
            json!({"pending_change_id": uuid(101), "approver": CAROL, "preview": "sha256:00"}),
        );
        assert_eq!(e.code, "IAM.DENIED", "{backend}");
        let done = ok(
            a,
            "approve",
            json!({"pending_change_id": uuid(101), "approver": CAROL, "preview": pc["preview"],
                "comment": "fine"}),
        );
        assert_eq!(done["state"], json!("applied"), "{backend}: {done}");
        assert_eq!(done["approvals"].as_array().map(Vec::len), Some(2));
        let after = ok(a, "branch_info", json!({"branch": BRANCH}));
        assert_ne!(after, before, "{backend}: the application is one commit");
        assert_eq!(done["cseq"], after["cseq"], "{backend}: {after}");
        assert_eq!(status(a), json!("settled"), "{backend}");
        // the effects of the deferred process are released by the applying commit
        // under the effect identifiers of the deferring process (STD-TXN-060)
        let settled = effects(a, "ItemSettled");
        assert_eq!(settled.len(), 1, "{backend}");
        assert_eq!(
            settled[0]["effect_id"],
            json!(format!("{}/1", uuid(101))),
            "{backend}"
        );
        assert_eq!(settled[0]["cseq"], after["cseq"], "{backend}");
        let told = effects(a, "PendingChangeApplied");
        assert_eq!(told.len(), 1, "{backend}");
        assert_eq!(
            told[0]["effect_id"],
            json!(format!("pending-change/{}/PendingChangeApplied", uuid(101))),
            "{backend}"
        );
        // an applied pending change never changes again
        refused(
            a,
            "approve",
            json!({"approver": BOB, "decision": "reject"}),
            101,
            "applied",
        );
        assert_eq!(pending(a, 101), done, "{backend}");
        let e = fails(
            a,
            "execute",
            json!({"branch": BRANCH, "target": ITEM_URI, "port": "settle", "params": {}, "defer": true,
                "rerun_of": uuid(101), "process": {"process_id": uuid(102), "initiator": ALICE}}),
        );
        assert_eq!(e.code, "MODEL.CONSTRAINT_VIOLATED", "{backend}");
        assert_eq!(pending(a, 101), done, "{backend}");
    }
}

#[test]
fn a_moved_base_invalidates_for_good_and_a_rerun_is_a_new_pending_change() {
    for (backend, mut a) in adapters("invalidated") {
        let a = &mut a;
        start(a, "approvals: {count: 2, expires_in: \"P3D\"};");
        let first = request(a, 101);
        assert_eq!(first["expires_at"], json!("2026-11-05T09:00:00.000000Z"));
        approve(a, 101, BOB);
        touch(a, "Renamed");
        // the next decision finds the base moved: invalidated, the approvals void; the
        // state it established stays and the decision is refused
        refused(a, "approve", json!({"approver": CAROL}), 101, "invalidated");
        let void = pending(a, 101);
        assert_eq!(void["state"], json!("invalidated"), "{backend}: {void}");
        assert_eq!(void["invalid_reason"], json!("TXN.HEAD_MOVED"));
        assert_eq!(void["approvals"], json!([]));
        assert_eq!(void["voided"].as_array().map(Vec::len), Some(1));
        assert_eq!(void["voided"][0]["approver"], json!(BOB));
        assert_eq!(void["changed_since"][0]["object_id"], json!(item()));
        assert_eq!(void["changed_since"][0]["approved"]["name"], json!("First"));
        assert_eq!(
            void["changed_since"][0]["current"]["name"],
            json!("Renamed")
        );
        assert_eq!(status(a), json!("open"), "{backend}");
        assert_eq!(effects(a, "PendingChangeInvalidated").len(), 1, "{backend}");
        // invalidation is final: no decision brings it back, even when the base returns
        touch(a, "First");
        refused(a, "approve", json!({"approver": CAROL}), 101, "invalidated");
        assert_eq!(pending(a, 101), void, "{backend}");
        // a re-run is asked by the requester on the same branch
        let rerun = |process: u32, who: &str| {
            json!({"branch": BRANCH, "target": ITEM_URI, "port": "settle", "params": {}, "defer": true,
                "rerun_of": uuid(101), "process": {"process_id": uuid(process), "initiator": who}})
        };
        assert_eq!(
            fails(a, "execute", rerun(102, BOB)).code,
            "IAM.DENIED",
            "{backend}"
        );
        let mut plain = rerun(103, ALICE);
        plain.as_object_mut().expect("map").remove("defer");
        assert_eq!(
            fails(a, "execute", plain).code,
            "MODEL.CONSTRAINT_VIOLATED",
            "{backend}"
        );
        // a day later the process is run again: a new pending change with a new preview,
        // no approvals and the expiry of the request it re-runs
        ok(a, "set_now", json!({"now": "2026-11-03T09:00:00.000000Z"}));
        let second = ok(a, "execute", rerun(104, ALICE))["pending"].clone();
        assert_eq!(second["state"], json!("pending"), "{backend}: {second}");
        assert_eq!(second["supersedes"], json!(uuid(101)));
        assert_eq!(second["approvals"], json!([]));
        assert_ne!(second["preview"], first["preview"]);
        assert_eq!(second["expires_at"], first["expires_at"], "{backend}");
        let old = pending(a, 101);
        assert_eq!(old["state"], json!("invalidated"));
        assert_eq!(old["superseded_by"], json!(uuid(104)));
        // an invalidated pending change is re-run once
        assert_eq!(
            fails(a, "execute", rerun(105, ALICE)).code,
            "MODEL.CONSTRAINT_VIOLATED",
            "{backend}"
        );
        let unknown = json!({"branch": BRANCH, "target": ITEM_URI, "port": "settle", "params": {},
            "defer": true, "rerun_of": uuid(999), "process": {"process_id": uuid(106), "initiator": ALICE}});
        assert_eq!(
            fails(a, "execute", unknown).code,
            "IAM.NOT_FOUND",
            "{backend}"
        );
        // the approval of the invalidated pending change does not count for the new one
        let one = approve(a, 104, BOB);
        assert_eq!(one["state"], json!("pending"), "{backend}");
        let done = approve(a, 104, CAROL);
        assert_eq!(done["state"], json!("applied"), "{backend}: {done}");
        assert_eq!(status(a), json!("settled"), "{backend}");
        assert_eq!(pending(a, 101)["state"], json!("invalidated"), "{backend}");
    }
}

#[test]
fn every_pending_change_expires() {
    for (backend, mut a) in adapters("expiry") {
        let a = &mut a;
        start(a, "approvals: 1;");
        // the default expiry is configurable between 1 and 365 days
        let e = fails(a, "set_limits", json!({"pending_change_expiry_days": 0}));
        assert_eq!(e.code, "MODEL.INVALID_VALUE", "{backend}");
        ok(a, "set_limits", json!({"pending_change_expiry_days": 7}));
        let pc = request(a, 101);
        assert_eq!(
            pc["expires_at"],
            json!("2026-11-09T09:00:00.000000Z"),
            "{backend}"
        );
        ok(a, "set_now", json!({"now": "2026-11-09T08:59:59.000000Z"}));
        assert_eq!(pending(a, 101)["state"], json!("pending"), "{backend}");
        let swept = ok(a, "sweep_pending_changes", json!({}));
        assert_eq!(swept, json!({"expired": [], "resumed": []}), "{backend}");
        // the sweep expires it and announces it; the stored state is `expired`
        a.engine_mut().now = "2026-11-09T09:00:00.000000Z".into();
        let swept = ok(a, "sweep_pending_changes", json!({}));
        assert_eq!(swept["expired"], json!([uuid(101)]), "{backend}");
        assert_eq!(effects(a, "PendingChangeExpired").len(), 1, "{backend}");
        let stored = a
            .engine_mut()
            .store
            .pending_change_ids(&PendingFilter {
                state: Some("expired".into()),
                ..PendingFilter::default()
            })
            .expect("ids");
        assert_eq!(stored, vec![uuid(101)], "{backend}");
        refused(a, "approve", json!({"approver": BOB}), 101, "expired");
        let late = pending(a, 101);
        assert_eq!(late["state"], json!("expired"), "{backend}: {late}");
        assert_eq!(late["approvals"], json!([]));
        assert_eq!(status(a), json!("open"), "{backend}");
        // an expired pending change is not re-run: the request is made anew
        let rerun = json!({"branch": BRANCH, "target": ITEM_URI, "port": "settle", "params": {},
            "defer": true, "rerun_of": uuid(101), "process": {"process_id": uuid(102), "initiator": ALICE}});
        assert_eq!(
            fails(a, "execute", rerun).code,
            "MODEL.CONSTRAINT_VIOLATED",
            "{backend}"
        );
        // a read applies the expiry as well
        request(a, 103);
        a.engine_mut().now = "2026-11-16T09:00:00.000000Z".into();
        assert_eq!(pending(a, 103)["state"], json!("expired"), "{backend}");
        // and so does the tick of the engine
        request(a, 104);
        ok(a, "set_now", json!({"now": "2026-11-24T09:00:00.000000Z"}));
        let expired = PendingFilter {
            state: Some("expired".into()),
            ..PendingFilter::default()
        };
        let stored = a
            .engine_mut()
            .store
            .pending_change_ids(&expired)
            .expect("ids");
        assert_eq!(stored.len(), 3, "{backend}");
        assert_eq!(effects(a, "PendingChangeExpired").len(), 3, "{backend}");
    }
}

/// Finding LV-21 (STD-TXN-060 since 1.0-rc13): a decision on a pending change that ended
/// is refused with its state, as a reassignment is; nothing of the record changes. The
/// request needs no member to ask for the refusal.
#[test]
fn a_decision_on_an_ended_pending_change_is_refused_with_its_state() {
    for (backend, mut a) in adapters("refused_ended") {
        let a = &mut a;
        start(a, "approvals: 1;");
        let refused = |a: &mut Adapter, op: &str, mut input: Value, n: u32, state: &str| {
            input["pending_change_id"] = json!(uuid(n));
            let before = pending(a, n);
            let e = fails(a, op, input);
            assert_eq!(e.code, "FLOW.TRANSITION_NOT_ALLOWED", "{backend} {op}: {e}");
            assert_eq!(
                e.details,
                Some(json!({"pending_change_id": uuid(n), "state": state})),
                "{backend} {op}"
            );
            assert_eq!(pending(a, n), before, "{backend} {op}: nothing changed");
        };
        let decisions = |a: &mut Adapter, n: u32, state: &str| {
            refused(a, "approve", json!({"approver": CAROL}), n, state);
            refused(
                a,
                "approve",
                json!({"approver": CAROL, "decision": "reject"}),
                n,
                state,
            );
            refused(
                a,
                "withdraw_pending_change",
                json!({"principal": ALICE}),
                n,
                state,
            );
            let e = fails(
                a,
                "reassign_pending_change",
                json!({"pending_change_id": uuid(n), "principal": BOB, "to": CAROL}),
            );
            assert_eq!(e.code, "FLOW.TRANSITION_NOT_ALLOWED", "{backend}: {e}");
            assert_eq!(
                e.details.unwrap_or_default()["state"],
                json!(state),
                "{backend}"
            );
        };
        // applied
        request(a, 101);
        assert_eq!(approve(a, 101, BOB)["state"], json!("applied"), "{backend}");
        decisions(a, 101, "applied");
        assert_eq!(status(a), json!("settled"), "{backend}");
        // a pending change that still awaits its decision is decided
        let head = ok(a, "read", json!({"branch": BRANCH, "object_id": item()}));
        let mut body = head["body"].clone();
        body["status"] = json!("open");
        ok(
            a,
            "commit",
            json!({"branch": BRANCH, "changes": [{"op": "update", "object_id": item(),
                "base": head["version_hash"], "body": body}]}),
        );
        request(a, 102);
        let no = ok(
            a,
            "approve",
            json!({"pending_change_id": uuid(102), "approver": BOB, "decision": "reject"}),
        );
        assert_eq!(no["state"], json!("rejected"), "{backend}: {no}");
        decisions(a, 102, "rejected");
        // withdrawn
        request(a, 103);
        let gone = ok(
            a,
            "withdraw_pending_change",
            json!({"pending_change_id": uuid(103), "principal": ALICE}),
        );
        assert_eq!(gone["state"], json!("withdrawn"), "{backend}: {gone}");
        decisions(a, 103, "withdrawn");
        // invalidated: the item moved under the pending change
        request(a, 104);
        touch(a, "Renamed");
        decisions(a, 104, "invalidated");
    }
}

#[test]
fn a_rejection_and_a_withdrawal_are_final() {
    for (backend, mut a) in adapters("ended") {
        let a = &mut a;
        start(a, "approvals: 2;");
        request(a, 101);
        approve(a, 101, BOB);
        let no = ok(
            a,
            "approve",
            json!({"pending_change_id": uuid(101), "approver": CAROL, "decision": "reject",
                "comment": "not now"}),
        );
        assert_eq!(no["state"], json!("rejected"), "{backend}: {no}");
        assert_eq!(no["approvals"][1]["decision"], json!("reject"));
        assert_eq!(no["approvals"][1]["comment"], json!("not now"));
        refused(a, "approve", json!({"approver": CAROL}), 101, "rejected");
        assert_eq!(pending(a, 101), no, "{backend}");
        assert_eq!(status(a), json!("open"), "{backend}");
        // only the requester withdraws, and only while the change is pending
        request(a, 102);
        let e = fails(
            a,
            "withdraw_pending_change",
            json!({"pending_change_id": uuid(102), "principal": BOB}),
        );
        assert_eq!(e.code, "IAM.DENIED", "{backend}");
        let gone = ok(
            a,
            "withdraw_pending_change",
            json!({"pending_change_id": uuid(102), "principal": ALICE, "reason": "wrong item"}),
        );
        assert_eq!(gone["state"], json!("withdrawn"), "{backend}: {gone}");
        assert_eq!(gone["withdrawn_by"], json!(ALICE), "{backend}");
        assert_eq!(gone["withdraw_reason"], json!("wrong item"), "{backend}");
        refused(a, "approve", json!({"approver": BOB}), 102, "withdrawn");
        assert_eq!(pending(a, 102), gone, "{backend}");
        refused(
            a,
            "withdraw_pending_change",
            json!({"principal": ALICE}),
            101,
            "rejected",
        );
        // a decision is `approve` or `reject`
        request(a, 103);
        let e = fails(
            a,
            "approve",
            json!({"pending_change_id": uuid(103), "approver": BOB, "decision": "maybe"}),
        );
        assert_eq!(e.code, "MODEL.INVALID_VALUE", "{backend}");
        let listed = ok(a, "pending_changes", json!({"state": "withdrawn"}));
        assert_eq!(
            listed["items"].as_array().map(Vec::len),
            Some(1),
            "{backend}"
        );
        assert_eq!(effects(a, "PendingChangeRejected").len(), 1, "{backend}");
        assert_eq!(effects(a, "PendingChangeWithdrawn").len(), 1, "{backend}");
    }
}

#[test]
fn the_change_is_validated_at_the_request_and_again_at_the_application() {
    for (backend, mut a) in adapters("validated") {
        let a = &mut a;
        start(a, "approvals: 1;");
        // a change that cannot be committed is not stored for approval
        let e = fails(a, "execute", call("spoil", ALICE, 101, true));
        assert_eq!(
            e.code, "RULE.VALIDATION_FAILED",
            "{backend}: {e} {:?}",
            e.details
        );
        let e = fails(a, "pending_change", json!({"pending_change_id": uuid(101)}));
        assert_eq!(e.code, "IAM.NOT_FOUND", "{backend}");
        let p = ok(a, "process_info", json!({"process_id": uuid(101)}));
        assert_eq!(p["state"], json!("failed"), "{backend}: {p}");
        // the rules change between the request and the approval; the base does not
        request(a, 102);
        add_sheet(a, 61, "Item { field_required: [\"note\"]; }");
        let void = approve(a, 102, BOB);
        assert_eq!(void["state"], json!("invalidated"), "{backend}: {void}");
        let reason = void["invalid_reason"].as_str().unwrap_or_default();
        assert!(reason.starts_with("RULE."), "{backend}: {void}");
        assert!(void.get("changed_since").is_none(), "{backend}: {void}");
        assert_eq!(void["voided"][0]["approver"], json!(BOB));
        assert_eq!(status(a), json!("open"), "{backend}");
        assert!(effects(a, "ItemSettled").is_empty(), "{backend}");
    }
}

#[test]
fn an_incompatible_duty_since_a_decision_invalidates_at_the_commit() {
    for (backend, mut a) in adapters("duty") {
        let a = &mut a;
        start(a, "approvals: {count: 2, incompatible: [\"look\"]};");
        request(a, 101);
        let one = approve(a, 101, BOB);
        assert_eq!(one["state"], json!("pending"), "{backend}");
        // the first approver performs an incompatible duty on the object after deciding
        ok(a, "execute", call("look", BOB, 102, false));
        let void = approve(a, 101, CAROL);
        assert_eq!(void["state"], json!("invalidated"), "{backend}: {void}");
        assert_eq!(void["invalid_reason"], json!("IAM.DENIED"));
        assert_eq!(
            void["invalid_details"],
            json!({"sod": "incompatible_duty", "duty": "look", "principal": BOB})
        );
        assert_eq!(void["voided"].as_array().map(Vec::len), Some(2));
        assert_eq!(status(a), json!("open"), "{backend}");
    }
}

#[test]
fn a_repeated_deferred_request_answers_with_its_pending_change() {
    for (backend, mut a) in adapters("repeated") {
        let a = &mut a;
        start(a, "approvals: 1;");
        let keyed = |process: u32, port: &str| {
            json!({"branch": BRANCH, "target": ITEM_URI, "port": port, "params": {}, "defer": true,
                "process": {"process_id": uuid(process), "initiator": ALICE, "idempotency_key": "k-1"}})
        };
        let first = ok(a, "execute", keyed(101, "settle"));
        let again = ok(a, "execute", keyed(102, "settle"));
        assert_eq!(again["pending"], first["pending"], "{backend}");
        assert_eq!(again["result"], first["result"], "{backend}");
        assert_eq!(again["process_id"], json!(uuid(101)), "{backend}");
        let all = ok(a, "pending_changes", json!({}));
        assert_eq!(all["items"].as_array().map(Vec::len), Some(1), "{backend}");
        let e = fails(a, "execute", keyed(103, "spoil"));
        assert_eq!(e.code, "TXN.IDEMPOTENCY_MISMATCH", "{backend}");
        // the answer follows the pending change
        approve(a, 101, BOB);
        let later = ok(a, "execute", keyed(104, "settle"));
        assert_eq!(later["pending"]["state"], json!("applied"), "{backend}");
    }
}

#[test]
fn a_write_of_a_pending_change_is_a_compare_and_set() {
    for (backend, mut a) in adapters("cas") {
        let a = &mut a;
        start(a, "approvals: 2;");
        request(a, 101);
        let store = &mut a.engine_mut().store;
        let rec = store
            .pending_change_rec(&uuid(101))
            .expect("read")
            .expect("stored");
        assert_eq!(rec["revision"], json!(1), "{backend}");
        let mut next = rec.clone();
        next["revision"] = json!(2);
        // a second insert and a write under a stale revision store nothing
        assert!(
            !store
                .put_pending_change_rec(&uuid(101), &next, None)
                .expect("insert")
        );
        assert!(
            !store
                .put_pending_change_rec(&uuid(101), &next, Some(5))
                .expect("stale")
        );
        assert_eq!(
            store.pending_change_rec(&uuid(101)).expect("read"),
            Some(rec.clone())
        );
        assert!(
            store
                .put_pending_change_rec(&uuid(101), &next, Some(1))
                .expect("write")
        );
        assert!(
            !store
                .put_pending_change_rec(&uuid(101), &next, Some(1))
                .expect("again")
        );
        assert_eq!(
            store.pending_change_rec(&uuid(101)).expect("read"),
            Some(next)
        );
        // the decision reads the stored revision and still applies
        approve(a, 101, BOB);
        assert_eq!(
            approve(a, 101, CAROL)["state"],
            json!("applied"),
            "{backend}"
        );
    }
}

#[test]
fn an_interrupted_application_is_resumed_once() {
    for (backend, mut a) in adapters("resumed") {
        let a = &mut a;
        start(a, "approvals: 1;");
        request(a, 101);
        // the final approval was recorded and the application window opened, then the
        // node stopped: the record is `applying` with a lease
        let store = &mut a.engine_mut().store;
        let mut rec = store
            .pending_change_rec(&uuid(101))
            .expect("read")
            .expect("stored");
        rec["approvals"] = json!([{"approver": BOB, "decision": "approve", "preview": rec["preview"],
            "at": NOW, "auth_level": "basic", "step": "approval", "counts_for": [0]}]);
        rec["state"] = json!("applying");
        rec["applying_until"] = json!("2026-11-02T09:01:00.000000Z");
        rec["revision"] = json!(2);
        assert!(
            store
                .put_pending_change_rec(&uuid(101), &rec, Some(1))
                .expect("write")
        );
        // within the window the pending change accepts no decision and does not expire
        let busy = approve(a, 101, CAROL);
        assert_eq!(busy["state"], json!("pending"), "{backend}: {busy}");
        assert_eq!(busy["applying"], json!(true));
        assert_eq!(busy["approvals"].as_array().map(Vec::len), Some(1));
        let e = ok(
            a,
            "withdraw_pending_change",
            json!({"pending_change_id": uuid(101), "principal": ALICE}),
        );
        assert_eq!(e["applying"], json!(true), "{backend}");
        assert_eq!(status(a), json!("open"), "{backend}");
        // after the lease the sweep resumes the application
        a.engine_mut().now = "2026-11-02T09:02:00.000000Z".into();
        let swept = ok(a, "sweep_pending_changes", json!({}));
        assert_eq!(swept["resumed"], json!([uuid(101)]), "{backend}");
        let done = pending(a, 101);
        assert_eq!(done["state"], json!("applied"), "{backend}: {done}");
        assert_eq!(status(a), json!("settled"), "{backend}");
        assert_eq!(effects(a, "ItemSettled").len(), 1, "{backend}");
    }
}

#[test]
fn pending_changes_survive_a_reopened_vae() {
    let Ok(url) = std::env::var("UBOS_TEST_DATABASE") else {
        eprintln!("UBOS_TEST_DATABASE not set: the reopen test needs PostgreSQL");
        return;
    };
    let (tenant, vae) = scope("reopen");
    let mut a = Adapter::postgres_scope(&url, &tenant, &vae).expect("postgres adapter");
    start(&mut a, "approvals: 2;");
    let pc = request(&mut a, 101);
    let one = approve(&mut a, 101, BOB);
    let scope = a.engine_mut().store.scope().expect("scope");
    drop(a);
    // a second engine over the same VAE reads the pending change and applies it
    let mut b = Adapter::postgres_existing(&url, &scope.tenant, &scope.vae, &scope.authority)
        .expect("reopened");
    ok(&mut b, "set_now", json!({"now": NOW}));
    assert_eq!(pending(&mut b, 101), one);
    assert_eq!(one["preview"], pc["preview"]);
    let done = approve(&mut b, 101, CAROL);
    assert_eq!(done["state"], json!("applied"), "{done}");
    assert_eq!(status(&mut b), json!("settled"));
}

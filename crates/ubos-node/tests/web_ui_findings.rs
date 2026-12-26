//! The findings of the browser check of the generated Web UI, fixed generically (PH-3 part
//! 5c, DEC-123), over HTTP as a browser sees them — a Server in the `server` preset over a
//! memory VAE with two neutral classes (`Case`, `Permit`), four principals and policies:
//!
//! - a port whose declaration says `ui: {hidden: true}` is no entry of the navigation, no
//!   action of a view and no port of the UI group, and stays a port a workflow calls;
//!   `ui.label` is the label of a port (IF-DVM-014, IF-NOD-071, -072, -075, -076);
//! - the approvals of a pending change reach the history of an object that a workflow
//!   instance changed which the application of the pending change started (IF-NOD-074);
//! - a refusal that names fields is an error at each of them: the details of a `fail` of
//!   a port's logic, a violated validation whose rule reads them (IF-NOD-072, -075 … -077);
//! - a policy reads a list of texts as a set, so the people a record lists read it
//!   (DSN-DVM-802);
//! - the people a pending change can be passed on to (IF-NOD-079).
//!
//! And the three items of PH-3 step 6b (DEC-124; findings O-3, O-6, O-9 of the scenarios):
//! an object made through the form of a class with a key is named by the key, an error
//! carries what the refusal states, and the assignee of a task claims it without a policy
//! of the organisation.

use serde_json::{Value, json};
use std::io::{Read, Write};
use std::sync::Arc;
use std::time::Duration;
use ubos_node::identity::Identity;
use ubos_node::server::{Preset, Server, VaeHandle, memory_vae};

const PW: &str = "Correct-horse-battery-1";
const BRANCH: &str = "feature/work";
const CASE: &str = "01890a5d-ac9f-7011-8000-000000000001";
const SHARED: &str = "01890a5d-ac9f-7011-8000-000000000002";
const RELEASE: &str = "01890a5d-ac9f-7011-8000-000000000003";
const LOGIC: &str = "01890a5d-ac9f-7012-8000-000000000001";
const SHEET: &str = "01890a5d-ac9f-7013-8000-000000000001";
const FLOW: &str = "01890a5d-ac9f-7014-8000-000000000001";
const TASK: &str = "01890a5d-ac9f-7016-8000-000000000001";

fn field(name: &str, type_: &str, label: &str) -> Value {
    json!({"name": name, "type": type_, "label": label, "description": label})
}

fn required(mut f: Value) -> Value {
    f["required"] = json!(true);
    f
}

/// `Case`: a validation over two fields, a list of readers, a port people call (with a
/// label), a port kept out of user interfaces and one a workflow calls. `Permit`: a port
/// that needs the approval of the approver it names and starts a workflow.
fn classes() -> Value {
    let mut status = field("status", "enum", "Status");
    status["constraints"] = json!({"allowed_values": ["open", "closed"]});
    let mut readers = field("readers", "list", "Readers");
    readers["constraints"] = json!({"item_type": {"type": "text"}});
    // two optional parameters of the port `close`: one declares a default, one does not
    let mut outcome = field("outcome", "enum", "Outcome");
    outcome["constraints"] = json!({"allowed_values": ["solved", "kept"]});
    outcome["default"] = json!("solved");
    let mut tone = field("tone", "enum", "Tone");
    tone["constraints"] = json!({"allowed_values": ["calm", "loud"]});
    let port = |name: &str, params: Value, ui: Option<Value>| {
        let mut p = json!({"name": name, "kind": "command", "description": name,
            "params": params, "permission": "case.work", "impl": format!("acme.desk#{name}")});
        if let Some(u) = ui {
            p["ui"] = u;
        }
        p
    };
    json!([{
        "name": "Case", "namespace": "acme.desk", "kind": "definition", "parent": "DataObject",
        "label": "Case", "description": "A case of the desk", "schema_version": 1,
        "fields": [required(field("name", "text", "Name")), status,
            field("opened", "date", "Opened"), field("closed", "date", "Closed"), readers],
        "validations": [{"name": "closed_after_opened", "severity": "error",
            "rule": "this.closed is null or this.opened is null or this.closed >= this.opened",
            "message": "a case is closed on or after the day it was opened"}],
        "ports": [
            // `ui.defaults` (DEC-139 item 1): the starting values of the form of the port
            port("close", json!([required(field("note", "text", "Note")), field("closed", "date", "Closed"),
                    outcome, tone]),
                Some(json!({"label": "Close the case",
                    "defaults": {"note": "nothing to add", "outcome": "kept", "tone": "calm", "other": 1}}))),
            port("sweep", json!([]), Some(json!({"hidden": true}))),
            port("stamp", json!([]), Some(json!({"hidden": true})))],
    }, {
        "name": "Permit", "namespace": "acme.desk", "kind": "definition", "parent": "DataObject",
        "label": "Permit", "description": "The permit of a case", "schema_version": 1,
        "fields": [required(field("name", "text", "Name")), field("case", "text", "Case"),
            field("approver", "text", "Approver"), field("granted", "boolean", "Granted")],
        "ports": [{"name": "grant", "kind": "command", "description": "Grant the release",
            "params": [], "permission": "release.grant", "impl": "acme.desk#grant"}],
    }, {
        // a class with a key: an object made through its form is named by the key
        "name": "Topic", "namespace": "acme.desk", "kind": "definition", "parent": "DataObject",
        "label": "Topic", "description": "A topic of cases", "schema_version": 1,
        "keys": [["code"]],
        "fields": [required(field("code", "text", "Code")), required(field("name", "text", "Name"))],
    }])
}

struct Node {
    addr: String,
    ann: String,
    bob: String,
    cy: String,
    eve: String,
    dids: Vec<String>,
    _rt: tokio::runtime::Runtime,
}

/// One HTTP exchange: status, headers (lower case) and body.
fn exchange(
    addr: &str,
    method: &str,
    path: &str,
    token: Option<&str>,
    body: Option<&Value>,
) -> (u16, String, Vec<u8>) {
    let mut s = std::net::TcpStream::connect(addr).expect("connect");
    s.set_read_timeout(Some(Duration::from_secs(30)))
        .expect("timeout");
    let b = body.map(Value::to_string).unwrap_or_default();
    let auth = token
        .map(|t| format!("Authorization: Bearer {t}\r\n"))
        .unwrap_or_default();
    write!(s, "{method} {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\nUbtp-Tenant: acme\r\nContent-Type: application/json\r\n{auth}Content-Length: {}\r\n\r\n{b}", b.len()).expect("write");
    let mut raw = Vec::new();
    s.read_to_end(&mut raw).expect("read");
    let split = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("a response head");
    let head = String::from_utf8_lossy(&raw[..split]).to_ascii_lowercase();
    let status = head
        .split_whitespace()
        .nth(1)
        .and_then(|c| c.parse().ok())
        .unwrap_or(0);
    let mut payload = raw[split + 4..].to_vec();
    if head.contains("transfer-encoding: chunked") {
        // chunks: size line, data, CRLF
        let mut out = Vec::new();
        let mut rest = &payload[..];
        while let Some(n) = rest.windows(2).position(|w| w == b"\r\n") {
            let size =
                usize::from_str_radix(String::from_utf8_lossy(&rest[..n]).trim(), 16).unwrap_or(0);
            if size == 0 {
                break;
            }
            out.extend_from_slice(&rest[n + 2..n + 2 + size]);
            rest = &rest[n + 2 + size + 2..];
        }
        payload = out;
    }
    (status, head, payload)
}

impl Node {
    fn http(&self, method: &str, path: &str, token: Option<&str>, body: Value) -> (u16, Value) {
        let body = (!body.is_null()).then_some(body);
        let (status, _, payload) = exchange(&self.addr, method, path, token, body.as_ref());
        (
            status,
            serde_json::from_slice(&payload).unwrap_or(Value::Null),
        )
    }

    /// A request of the UI group on the working branch.
    fn ui(&self, who: &str, method: &str, path: &str, mut body: Value) -> (u16, Value) {
        let mut path = format!("/api/v1/ui/acme/{path}");
        if method == "GET" {
            path += if path.contains('?') { "&" } else { "?" };
            path += &format!("branch={}", BRANCH.replace('/', "%2F"));
        } else {
            body["branch"] = json!(BRANCH);
        }
        self.http(method, &path, Some(who), body)
    }
}

fn node() -> Node {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("runtime");
    let id = Arc::new(Identity::memory("acme", "acme").expect("identity"));
    let mut tokens = Vec::new();
    let mut dids = Vec::new();
    for (user, role) in [
        ("ann", Some("desk.agent")),
        ("bob", Some("desk.agent")),
        ("cy", Some("desk.agent")),
        ("eve", None),
    ] {
        let p = id
            .create_principal("human", &format!("{user} of the desk"), role, None)
            .expect("principal");
        let did = p["did"].as_str().expect("did").to_string();
        id.set_password(user, &did, PW).expect("password");
        tokens.push(
            id.sign_in(user, PW, None, "test", None)
                .expect("sign-in")
                .token,
        );
        dids.push(did);
    }
    let (bob, eve) = (dids[1].clone(), dids[3].clone());
    let handle = VaeHandle::spawn(move || {
        let mut vae = memory_vae(Some(&classes()))?;
        vae.call("create_branch", &json!({"name": BRANCH, "from": "main"}))?;
        let logic = json!({"name": "acme.desk", "abi": "1.0", "profile": "standard",
            "capabilities": ["commit", "read", "run"],
            "exports": ["close", "sweep", "stamp", "grant"],
            "state": "committed", "tier": "host",
            "source": {"functions": {
                // a refusal of the logic that names the field it is about, then a change
                // the validation of the class may refuse
                "close": {"params": ["note", "closed"], "body": [
                    {"do": "read.get", "args": {"target": "self_id"}},
                    {"if": "params.note == \"late\"", "then": [{"fail": "RULE.VALIDATION_FAILED",
                        "message": "late: a case is closed within three days",
                        "details": {"fields": "[\"closed\"]", "limit": "3"}}]},
                    {"do": "commit.update", "args": {"target": "self_id",
                        "set": {"status": "\"closed\"", "closed": "params.closed"}}},
                    {"return": "\"closed\""}]},
                "sweep": {"params": [], "body": [{"return": "\"swept\""}]},
                "stamp": {"params": [], "body": [
                    {"do": "read.get", "args": {"target": "self_id"}},
                    {"do": "commit.update", "args": {"target": "self_id",
                        "set": {"status": "\"closed\""}}},
                    {"return": "\"stamped\""}]},
                // granted once approved: the applying commit starts the workflow that
                // stamps the case
                "grant": {"params": [], "body": [
                    {"do": "read.get", "args": {"target": "self_id"}},
                    {"do": "commit.update", "args": {"target": "self_id", "set": {"granted": "true"}}},
                    {"do": "run.workflow", "args": {"definition": format!("\"{FLOW}\""),
                        "variables": {"case": "this.case"}}},
                    {"return": "\"granted\""}]}}}});
        let policy = |n: u8, name: &str, source: &str| {
            json!({"op": "create", "object_id": format!("01890a5d-ac9f-7015-8000-00000000000{n}"),
                "class": "Policy", "slug": name, "body": {"name": name, "description": name, "source": source}})
        };
        let changes = json!([
            {"op": "create", "object_id": LOGIC, "class": "Logic", "slug": "acme-desk", "body": logic},
            {"op": "create", "object_id": CASE, "class": "Case", "slug": "c-1",
                "body": {"name": "First", "status": "open", "opened": "2027-03-05"}},
            {"op": "create", "object_id": SHARED, "class": "Case", "slug": "c-2",
                "body": {"name": "Shared", "status": "open", "readers": [eve]}},
            {"op": "create", "object_id": RELEASE, "class": "Permit", "slug": "r-1",
                "body": {"name": "Permit of the first", "case": CASE, "approver": bob}},
            {"op": "create", "object_id": FLOW, "class": "WorkflowDefinition", "slug": "stamp-case",
                "body": {"name": "acme.stamp", "description": "stamp the case of a release",
                    "variables": [{"name": "case", "type": "text"}], "start": "stamp",
                    "steps": {"stamp": {"type": "action", "target_expr": "params.case",
                        "port": "stamp", "next": "done"}, "done": {"type": "end"}}}},
        ]);
        vae.call("commit", &json!({"branch": BRANCH, "changes": changes}))?;
        // the policies govern the VAE from `main`, which they reach through an approved
        // change set: a working branch is governed by the policy set of the protected
        // line it merges into, never by policies of its own (STD-ISA-005 since 1.0-rc13)
        let policies = json!([
            policy(1, "desk-agents", "permit(principal in UBOS::Role::\"desk.agent\", action in [UBOS::Action::\"read\", UBOS::Action::\"create\", UBOS::Action::\"update\", UBOS::Action::\"read_history\", UBOS::Action::\"case.work\", UBOS::Action::\"release.grant\", UBOS::Action::\"approve\", UBOS::Action::\"workflow.start\"], resource);"),
            policy(2, "desk-logic", "permit(principal, action, resource) when { context has origin_port && context has origin_asset && context.origin_asset == \"acme.desk\" };"),
            // a list of texts is a set for a policy: the people a case lists read it
            policy(3, "desk-readers", "permit(principal, action in [UBOS::Action::\"read\", UBOS::Action::\"read_history\"], resource is UBOS::Model::Case) when { resource has readers && resource.readers.contains(context.principal) };"),
        ]);
        vae.call("create_branch", &json!({"name": "feature/policies", "from": "main"}))?;
        vae.call("commit", &json!({"branch": "feature/policies", "changes": policies}))?;
        let cs = "01890a5d-ac9f-7015-8000-0000000000c5";
        vae.call("change_set", &json!({"action": "open", "id": cs, "source": "feature/policies",
            "target": "main", "title": "the policies of the desk"}))?;
        vae.call("change_set", &json!({"action": "submit", "id": cs}))?;
        vae.call("change_set", &json!({"action": "approve", "id": cs,
            "approver": "did:ubos:acme:01900000-0000-7000-8000-000000000021"}))?;
        vae.call("change_set", &json!({"action": "merge", "id": cs}))?;
        let sheet = json!({"name": "acme.releases", "description": "approvals", "layer": "tenant",
            "source": "Permit { approvals: {count: 1, approvers: \"this.approver\"}; }"});
        vae.call("commit", &json!({"branch": BRANCH, "changes": [{"op": "create", "object_id": SHEET,
            "class": "GovernanceSheet", "slug": "releases", "body": sheet}]}))?;
        // a task of one person (O-9)
        vae.engine_mut().ensure_work_classes()?;
        vae.engine_mut().task_create(&json!({"task_id": TASK, "task_type": "review",
            "assignee": {"principal": bob}, "title": "Review the first case",
            "process": {"kind": "kernel"}}))?;
        Ok(vae)
    })
    .expect("VAE");
    let server = Server::single(handle, id, Preset::Server, "acme", "acme");
    let listener = rt
        .block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))
        .expect("listener");
    let addr = listener.local_addr().expect("address").to_string();
    rt.spawn(server.serve_with(listener));
    Node {
        addr,
        ann: tokens[0].clone(),
        bob: tokens[1].clone(),
        cy: tokens[2].clone(),
        eve: tokens[3].clone(),
        dids,
        _rt: rt,
    }
}

fn names(v: &Value, member: &str) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| x[member].as_str().map(str::to_string))
        .collect()
}

/// The errors of an answer as `(field, code)`.
fn errors(v: &Value) -> Vec<(String, String)> {
    v["errors"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|e| {
            (
                e["field"].as_str().unwrap_or("-").to_string(),
                e["code"].as_str().unwrap_or_default().to_string(),
            )
        })
        .collect()
}

#[test]
fn a_hidden_port_is_kept_out_of_the_navigation_the_actions_and_the_ui_routes() {
    let n = node();
    let (st, r) = n.ui(&n.ann, "GET", "navigation", Value::Null);
    assert_eq!(st, 200, "{r}");
    let case = r["classes"]
        .as_array()
        .and_then(|c| c.iter().find(|c| c["class"] == "Case"))
        .unwrap_or_else(|| panic!("the class is listed: {r}"));
    assert_eq!(names(&case["ports"], "name"), ["close"], "{r}");
    assert_eq!(case["ports"][0]["label"], json!("Close the case"), "{r}");
    let (st, d) = n.ui(&n.ann, "POST", "view", json!({"object": CASE}));
    assert_eq!(st, 200, "{d}");
    assert_eq!(names(&d["actions"], "port"), ["close"], "{d}");
    // the form of the port carries its label; a hidden port has no form and is not
    // executed through the UI group
    let (st, f) = n.ui(
        &n.ann,
        "POST",
        "port",
        json!({"object": CASE, "port": "close"}),
    );
    assert_eq!(
        (st, f["port_label"].as_str()),
        (200, Some("Close the case")),
        "{f}"
    );
    // DEC-139 item 1: a parameter starts from the value the port names in `ui.defaults`,
    // unless it declares a default itself; a name that is no parameter gives nothing
    let default_of = |f: &Value, name: &str| {
        f["fields"]
            .as_array()
            .and_then(|l| l.iter().find(|x| x["name"] == name))
            .unwrap_or_else(|| panic!("the field {name}: {f}"))
            .get("default")
            .cloned()
    };
    assert_eq!(default_of(&f, "tone"), Some(json!("calm")), "{f}");
    assert_eq!(default_of(&f, "outcome"), Some(json!("solved")), "{f}");
    assert_eq!(default_of(&f, "note"), Some(json!("nothing to add")), "{f}");
    assert_eq!(default_of(&f, "closed"), None, "{f}");
    assert_eq!(f["fields"].as_array().map(Vec::len), Some(4), "{f}");
    // a starting value is a hint to the form and stands for nothing that was not sent:
    // a required parameter that is missing is still an error
    let (st, f) = n.ui(
        &n.ann,
        "POST",
        "port",
        json!({"object": CASE, "port": "close", "params": {"tone": "loud"}}),
    );
    assert_eq!(st, 200, "{f}");
    assert_eq!(
        errors(&f),
        [("note".to_string(), "MODEL.CONSTRAINT_VIOLATED".to_string())],
        "{f}"
    );
    assert_eq!(default_of(&f, "note"), Some(json!("nothing to add")), "{f}");
    for route in ["port", "execute"] {
        let (st, r) = n.ui(
            &n.ann,
            "POST",
            route,
            json!({"object": CASE, "port": "sweep"}),
        );
        assert_eq!(
            (st, r["code"].as_str()),
            (404, Some("IAM.NOT_FOUND")),
            "{route}: {r}"
        );
    }
    // it stays a port of the facade: its permission decides
    let (st, r) = n.http(
        "POST",
        &format!(
            "/api/v1/acme/Case/c-1/sweep?branch={}",
            BRANCH.replace('/', "%2F")
        ),
        Some(&n.ann),
        json!({}),
    );
    assert_eq!((st, r["result"].as_str()), (200, Some("swept")), "{r}");
}

#[test]
fn a_refusal_is_reported_at_the_fields_it_names() {
    let n = node();
    // the form of an object: the violated validation at the fields its rule reads
    let staged =
        json!({"name": "Third", "status": "open", "opened": "2027-03-05", "closed": "2027-03-01"});
    let (st, f) = n.ui(
        &n.ann,
        "POST",
        "view",
        json!({"class": "Case", "mode": "create", "staged": staged}),
    );
    assert_eq!(st, 200, "{f}");
    assert_eq!(
        errors(&f),
        [
            ("closed".to_string(), "RULE.VALIDATION_FAILED".to_string()),
            ("opened".to_string(), "RULE.VALIDATION_FAILED".to_string())
        ],
        "{f}"
    );
    assert_eq!(
        f["errors"][0]["message"],
        json!("a case is closed on or after the day it was opened"),
        "{f}"
    );
    assert_eq!(
        f["violations"][0]["fields"],
        json!(["closed", "opened"]),
        "the view payload names the fields of a violation: {f}"
    );
    let (st, r) = n.ui(
        &n.ann,
        "POST",
        "save",
        json!({"class": "Case", "staged": staged}),
    );
    assert_eq!(st, 422, "{r}");
    assert_eq!(names(&r["errors"], "field"), ["closed", "opened"], "{r}");
    // valid values are saved, and the change of one is refused at the same fields
    let (st, r) = n.ui(
        &n.ann,
        "POST",
        "save",
        json!({"class": "Case", "slug": "c-3",
            "staged": {"name": "Third", "status": "open", "opened": "2027-03-05"}}),
    );
    assert_eq!((st, r["saved"].as_bool()), (200, Some(true)), "{r}");
    let third = r["object_id"].as_str().expect("the new object").to_string();
    let (st, r) = n.ui(
        &n.ann,
        "POST",
        "save",
        json!({"object": third, "staged": {"closed": "2027-03-04"}}),
    );
    assert_eq!(st, 422, "{r}");
    assert_eq!(names(&r["errors"], "field"), ["closed", "opened"], "{r}");
    let (st, r) = n.ui(
        &n.ann,
        "POST",
        "save",
        json!({"object": third, "staged": {"closed": "2027-03-06"}}),
    );
    assert_eq!((st, r["saved"].as_bool()), (200, Some(true)), "{r}");

    // a port: the refusal of its logic names the field in its details
    let (st, r) = n.ui(
        &n.ann,
        "POST",
        "execute",
        json!({"object": CASE, "port": "close", "params": {"note": "late", "closed": "2027-03-20"}}),
    );
    assert_eq!(
        (st, r["code"].as_str()),
        (422, Some("RULE.VALIDATION_FAILED")),
        "{r}"
    );
    assert_eq!(
        errors(&r),
        [("closed".to_string(), "RULE.VALIDATION_FAILED".to_string())],
        "{r}"
    );
    assert_eq!(
        r["errors"][0]["message"],
        json!("late: a case is closed within three days"),
        "{r}"
    );
    assert_eq!(r["explanation"]["limit"], json!(3), "the details stay: {r}");
    // what the refusal states besides its fields and its message is with the error, for
    // the page to show (O-6)
    assert_eq!(
        r["errors"][0]["details"],
        json!({"limit": 3}),
        "the error carries what the refusal states: {r}"
    );
    // the validation of the class refuses the commit of the port: its rule reads two
    // fields, the form of the port holds one of them
    let (st, r) = n.ui(
        &n.ann,
        "POST",
        "execute",
        json!({"object": CASE, "port": "close", "params": {"note": "done", "closed": "2027-03-01"}}),
    );
    assert_eq!(
        (st, r["code"].as_str()),
        (422, Some("RULE.VALIDATION_FAILED")),
        "{r}"
    );
    assert_eq!(
        errors(&r),
        [("closed".to_string(), "RULE.VALIDATION_FAILED".to_string())],
        "{r}"
    );
    assert_eq!(
        r["errors"][0]["message"],
        json!("a case is closed on or after the day it was opened"),
        "{r}"
    );
    // the declaration of the port is still checked first, per field
    let (st, r) = n.ui(
        &n.ann,
        "POST",
        "execute",
        json!({"object": CASE, "port": "close", "params": {"closed": "soon"}}),
    );
    assert_eq!(st, 422, "{r}");
    assert_eq!(names(&r["errors"], "field"), ["note", "closed"], "{r}");
    let (st, r) = n.ui(
        &n.ann,
        "POST",
        "execute",
        json!({"object": CASE, "port": "close", "params": {"note": "done", "closed": "2027-03-06"}}),
    );
    assert_eq!((st, r["result"].as_str()), (200, Some("closed")), "{r}");
}

#[test]
fn the_people_a_record_lists_read_it() {
    let n = node();
    // eve has no role: the one case that lists her among its readers is hers to read
    let (st, r) = n.ui(&n.eve, "POST", "view", json!({"class": "Case"}));
    assert_eq!(st, 200, "{r}");
    assert_eq!(names(&r["rows"], "object_id"), [SHARED], "{r}");
    let (st, d) = n.ui(&n.eve, "POST", "view", json!({"object": SHARED}));
    assert_eq!((st, d["title"].as_str()), (200, Some("Shared")), "{d}");
    let (st, h) = n.ui(
        &n.eve,
        "GET",
        &format!("history?object={SHARED}"),
        Value::Null,
    );
    assert_eq!(st, 200, "{h}");
    let (st, r) = n.ui(&n.eve, "POST", "view", json!({"object": CASE}));
    assert_eq!(
        (st, r["code"].as_str()),
        (404, Some("IAM.NOT_FOUND")),
        "{r}"
    );
    let (st, r) = n.ui(&n.eve, "GET", "navigation", Value::Null);
    assert_eq!(st, 200, "{r}");
    assert_eq!(names(&r["classes"], "class"), ["Case"], "{r}");
    assert_eq!(r["classes"][0]["ports"], json!([]), "{r}");
}

#[test]
fn the_approvals_of_a_pending_change_reach_the_history_of_what_its_workflow_changed() {
    let n = node();
    let (ann, cy) = (&n.dids[0], &n.dids[2]);
    let (st, r) = n.ui(
        &n.ann,
        "POST",
        "execute",
        json!({"object": RELEASE, "port": "grant"}),
    );
    assert_eq!(st, 202, "{r}");
    let pc = r["pending"]["pending_change_id"]
        .as_str()
        .expect("a pending change")
        .to_string();

    // the people the approver it names can pass it on to: who may read and approve it,
    // without the caller and the initiator
    let (st, c) = n.ui(
        &n.bob,
        "GET",
        &format!("candidates?pending_change={pc}"),
        Value::Null,
    );
    assert_eq!(st, 200, "{c}");
    assert_eq!(names(&c["items"], "principal"), [cy.as_str()], "{c}");
    assert_eq!(c["items"][0]["name"], json!("cy of the desk"), "{c}");
    for who in [&n.ann, &n.cy, &n.eve] {
        let (st, r) = n.ui(
            who,
            "GET",
            &format!("candidates?pending_change={pc}"),
            Value::Null,
        );
        assert_eq!(
            (st, r["code"].as_str()),
            (404, Some("IAM.NOT_FOUND")),
            "it waits for the approver it names only: {r}"
        );
    }
    // bob passes it on to cy, who approves
    let (st, r) = n.http(
        "POST",
        &format!("/api/v1/pending/acme/changes/{pc}/reassign"),
        Some(&n.bob),
        json!({"to": cy}),
    );
    assert_eq!(st, 200, "{r}");
    let (_, his) = n.ui(&n.bob, "GET", "inbox", Value::Null);
    assert_eq!(his["counts"]["approvals"], json!(0), "{his}");
    let (_, hers) = n.ui(&n.cy, "GET", "inbox", Value::Null);
    assert_eq!(
        names(&hers["approvals"], "pending_change_id"),
        [pc.as_str()],
        "{hers}"
    );
    let (st, r) = n.http(
        "POST",
        &format!("/api/v1/pending/acme/changes/{pc}/approve"),
        Some(&n.cy),
        json!({}),
    );
    assert_eq!((st, r["state"].as_str()), (200, Some("applied")), "{r}");

    // the applying commit granted the release; the workflow it started stamped the case
    // through a port that is kept out of user interfaces
    let (_, d) = n.ui(&n.ann, "POST", "view", json!({"object": CASE}));
    assert_eq!(d["data"]["status"], json!("closed"), "{d}");
    let (st, h) = n.ui(
        &n.ann,
        "GET",
        &format!("history?object={RELEASE}"),
        Value::Null,
    );
    assert_eq!(st, 200, "{h}");
    let last = h["items"].as_array().and_then(|i| i.last()).expect("items");
    assert_eq!(names(&last["approvals"], "approver"), [cy.as_str()], "{h}");
    // the history of the case: the change of the workflow step is the initiator's, and
    // it names who approved the pending change that started the workflow
    let (st, h) = n.ui(
        &n.ann,
        "GET",
        &format!("history?object={CASE}"),
        Value::Null,
    );
    assert_eq!(st, 200, "{h}");
    let items = h["items"].as_array().expect("items");
    assert_eq!(items.len(), 2, "{h}");
    let last = &items[1];
    assert_eq!(last["changes"][0]["field"], json!("status"), "{h}");
    assert_eq!(last["by"], json!(ann), "{h}");
    assert_eq!(names(&last["approvals"], "approver"), [cy.as_str()], "{h}");
    assert_eq!(last["approvals"][0]["decision"], json!("approve"), "{h}");
    assert!(last["approvals"][0]["at"].is_string(), "{h}");
    assert_eq!(h["principals"][cy], json!("cy of the desk"), "{h}");
    assert!(
        items[0].get("approvals").is_none(),
        "the creation of the case was approved by nobody: {h}"
    );
}

#[test]
fn an_object_made_through_a_form_is_named_by_the_key_of_its_class() {
    let n = node();
    let (st, r) = n.ui(
        &n.ann,
        "POST",
        "save",
        json!({"class": "Topic", "staged": {"code": "Water Damage / 2027", "name": "Water damage"}}),
    );
    assert_eq!((st, r["saved"].as_bool()), (200, Some(true)), "{r}");
    let id = r["object_id"].as_str().expect("the new object").to_string();
    // the URI of the object names it by its code, as a slug
    let (st, d) = n.ui(
        &n.ann,
        "POST",
        "view",
        json!({"object": "ubos://acme/Topic/water-damage-2027"}),
    );
    assert_eq!(
        (st, d["object_id"].as_str()),
        (200, Some(id.as_str())),
        "{d}"
    );
    // a slug the request gives is kept; a class without a key names by the identifier
    let (st, r) = n.ui(
        &n.ann,
        "POST",
        "save",
        json!({"class": "Topic", "slug": "t-2", "staged": {"code": "fire", "name": "Fire"}}),
    );
    assert_eq!((st, r["saved"].as_bool()), (200, Some(true)), "{r}");
    let (st, d) = n.ui(
        &n.ann,
        "POST",
        "view",
        json!({"object": "ubos://acme/Topic/t-2"}),
    );
    assert_eq!(st, 200, "{d}");
    let (st, r) = n.ui(
        &n.ann,
        "POST",
        "save",
        json!({"class": "Case", "staged": {"name": "Fourth", "status": "open"}}),
    );
    assert_eq!((st, r["saved"].as_bool()), (200, Some(true)), "{r}");
    let fourth = r["object_id"].as_str().expect("the new object").to_string();
    let (st, d) = n.ui(
        &n.ann,
        "POST",
        "view",
        json!({"object": format!("ubos://acme/Case/{fourth}")}),
    );
    assert_eq!(
        (st, d["object_id"].as_str()),
        (200, Some(fourth.as_str())),
        "{d}"
    );
    // the key is unique: a second object of the code is refused at the field
    let (st, r) = n.ui(
        &n.ann,
        "POST",
        "save",
        json!({"class": "Topic", "staged": {"code": "fire", "name": "Fire again"}}),
    );
    assert_eq!(st, 422, "{r}");
    assert_eq!(
        errors(&r),
        [("code".to_string(), "MODEL.KEY_CONFLICT".to_string())],
        "{r}"
    );
}

#[test]
fn the_assignee_of_a_task_claims_it_without_a_policy_of_the_organisation() {
    let n = node();
    let claim = |who: &str| {
        n.http(
            "POST",
            "/api/v1/work/acme/tasks/claim",
            Some(who),
            json!({"task_id": TASK}),
        )
    };
    // the policy opens the route to everybody; the kernel admits the assignee only
    let (st, r) = claim(&n.cy);
    assert_eq!((st, r["code"].as_str()), (403, Some("IAM.DENIED")), "{r}");
    assert_eq!(r["explanation"]["task"], json!("not_eligible"), "{r}");
    let (st, r) = claim(&n.bob);
    assert_eq!(
        (st, r["owner"].as_str()),
        (200, Some(n.dids[1].as_str())),
        "{r}"
    );
    // and completes it
    let (st, r) = n.http(
        "POST",
        "/api/v1/work/acme/tasks/complete",
        Some(&n.bob),
        json!({"task_id": TASK, "outcome": "done"}),
    );
    assert_eq!((st, r["state"].as_str()), (200, Some("completed")), "{r}");
    // reading the tasks of others and the other permissions of the work routes stay the
    // organisation's to grant
    let (st, r) = n.http(
        "GET",
        &format!("/api/v1/work/acme/tasks/item?task_id={TASK}"),
        Some(&n.cy),
        Value::Null,
    );
    assert_eq!(st, 403, "{r}");
    let (st, r) = n.http(
        "POST",
        "/api/v1/work/acme/tasks",
        Some(&n.bob),
        json!({"task_type": "review", "assignee": {"principal": n.dids[0]}}),
    );
    assert_eq!((st, r["code"].as_str()), (403, Some("IAM.DENIED")), "{r}");
    assert_eq!(r["explanation"]["permission"], json!("task.create"), "{r}");
}

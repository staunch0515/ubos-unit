//! The routes of the generated Web UI over HTTP (PH-3 step 5, part 5a, DEC-122; IF-NOD-071
//! … IF-NOD-078): a Server in the `server` preset — grants computed from the policy set —
//! over a memory VAE with a neutral class `Item`, three principals and two policies. Every
//! case goes through the route group `/api/v1/ui/{vae}` as a browser would, with the bearer
//! token of a sign-in.

use serde_json::{Value, json};
use std::io::{Read, Write};
use std::sync::Arc;
use std::time::Duration;
use ubos_node::identity::Identity;
use ubos_node::server::{Preset, Server, VaeHandle, memory_vae};

const PW: &str = "Correct-horse-battery-1";
const BRANCH: &str = "feature/work";
const ITEM: &str = "01890a5d-ac9f-7001-8000-000000000001";
const OTHER: &str = "01890a5d-ac9f-7001-8000-000000000002";
const LOGIC: &str = "01890a5d-ac9f-7002-8000-000000000002";
const SHEET: &str = "01890a5d-ac9f-7003-8000-000000000003";

fn field(name: &str, type_: &str, label: &str) -> Value {
    json!({"name": name, "type": type_, "label": label, "description": label})
}

/// A class with a field of every type the widget catalogue 1.0 names, one it does not
/// name (`boolean`), a port with parameters that needs one approval and a query port.
fn classes() -> Value {
    let mut name = field("name", "text", "Name");
    name["required"] = json!(true);
    let mut status = field("status", "enum", "Status");
    status["constraints"] = json!({"allowed_values": ["open", "settled"]});
    let mut note = field("note", "text", "Note");
    note["required"] = json!(true);
    let mut hours = field("hours", "integer", "Hours");
    hours["constraints"] = json!({"min": 0});
    json!([{
        "name": "Item", "namespace": "acme.work", "kind": "definition", "parent": "DataObject",
        "label": "Work item", "description": "An item of work", "schema_version": 1,
        "fields": [name, status, field("due", "date", "Due"), field("amount", "decimal", "Amount"),
            field("count", "integer", "Count"), field("seen_at", "instant", "Seen at"),
            field("urgent", "boolean", "Urgent"), field("part_of", "text", "Part of")],
        "ports": [
            {"name": "settle", "kind": "command", "description": "Settle the item",
                "params": [note, hours, field("on", "date", "On")], "permission": "settle",
                "impl": "acme.items#settle"},
            {"name": "peek", "kind": "query", "description": "The status of the item",
                "params": [], "permission": "peek", "impl": "acme.items#peek"}],
    }])
}

struct Node {
    addr: String,
    ann: String,
    bob: String,
    eve: String,
    ann_did: String,
    bob_did: String,
    _rt: tokio::runtime::Runtime,
    server: Arc<Server>,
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
    let handle = VaeHandle::spawn(move || {
        let mut vae = memory_vae(Some(&classes()))?;
        vae.call("create_branch", &json!({"name": BRANCH, "from": "main"}))?;
        let logic = json!({"name": "acme.items", "abi": "1.0", "profile": "standard",
            "capabilities": ["commit", "read", "run"], "exports": ["settle", "peek"],
            "state": "committed", "tier": "host",
            "source": {"functions": {
                "settle": {"params": ["note", "hours", "on"], "body": [
                    {"do": "read.get", "args": {"target": "self_id"}},
                    {"do": "commit.update", "args": {"target": "self_id", "set": {"status": "\"settled\""}}},
                    {"return": "\"settled\""}]},
                "peek": {"params": [], "body": [{"return": "\"seen\""}]}}}});
        let policy = |n: u8, name: &str, source: &str| {
            json!({"op": "create", "object_id": format!("01890a5d-ac9f-7004-8000-00000000000{n}"),
                "class": "Policy", "slug": name, "body": {"name": name, "description": name, "source": source}})
        };
        let changes = json!([
            {"op": "create", "object_id": LOGIC, "class": "Logic", "slug": "acme-items", "body": logic},
            {"op": "create", "object_id": ITEM, "class": "Item", "slug": "i-1",
                "body": {"name": "First", "status": "open", "due": "2027-03-05", "amount": "12.50",
                    "count": 3, "urgent": true, "part_of": OTHER}},
            {"op": "create", "object_id": OTHER, "class": "Item", "slug": "i-2",
                "body": {"name": "Second", "status": "open"}},
        ]);
        vae.call("commit", &json!({"branch": BRANCH, "changes": changes}))?;
        // the policies govern the VAE from `main`, which they reach through an approved
        // change set: a working branch is governed by the policy set of the protected
        // line it merges into, never by policies of its own (STD-ISA-005 since 1.0-rc13)
        let policies = json!([
            policy(1, "desk-agents", "permit(principal in UBOS::Role::\"desk.agent\", action in [UBOS::Action::\"read\", UBOS::Action::\"create\", UBOS::Action::\"read_history\", UBOS::Action::\"settle\", UBOS::Action::\"peek\", UBOS::Action::\"approve\"], resource);"),
            // what the logic of a port writes is permitted to whoever was permitted the port
            policy(2, "desk-logic", "permit(principal, action, resource) when { context has origin_port && context has origin_asset && context.origin_asset == \"acme.items\" };"),
        ]);
        vae.call("create_branch", &json!({"name": "feature/policies", "from": "main"}))?;
        vae.call("commit", &json!({"branch": "feature/policies", "changes": policies}))?;
        let cs = "01890a5d-ac9f-7004-8000-0000000000c5";
        vae.call("change_set", &json!({"action": "open", "id": cs, "source": "feature/policies",
            "target": "main", "title": "the policies of the desk"}))?;
        vae.call("change_set", &json!({"action": "submit", "id": cs}))?;
        vae.call("change_set", &json!({"action": "approve", "id": cs,
            "approver": "did:ubos:acme:01900000-0000-7000-8000-000000000021"}))?;
        vae.call("change_set", &json!({"action": "merge", "id": cs}))?;
        let sheet = json!({"name": "acme.approvals", "description": "approvals", "layer": "tenant",
            "source": "Item { approvals: 1; }"});
        vae.call("commit", &json!({"branch": BRANCH, "changes": [{"op": "create", "object_id": SHEET,
            "class": "GovernanceSheet", "slug": "approvals", "body": sheet}]}))?;
        Ok(vae)
    })
    .expect("VAE");
    let server = Server::single(handle, id, Preset::Server, "acme", "acme");
    let listener = rt
        .block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))
        .expect("listener");
    let addr = listener.local_addr().expect("address").to_string();
    rt.spawn(server.clone().serve_with(listener));
    Node {
        addr,
        ann: tokens[0].clone(),
        bob: tokens[1].clone(),
        eve: tokens[2].clone(),
        ann_did: dids[0].clone(),
        bob_did: dids[1].clone(),
        _rt: rt,
        server,
    }
}

fn names(v: &Value, member: &str) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| x[member].as_str().map(str::to_string))
        .collect()
}

#[test]
fn session_and_navigation_are_those_of_the_principal() {
    let n = node();
    let (st, r) = n.ui(&n.ann, "GET", "session", Value::Null);
    assert_eq!(st, 200, "{r}");
    assert_eq!(r["principal"], json!(n.ann_did));
    assert_eq!(r["role"], json!("desk.agent"));
    assert_eq!(r["access"], json!("policy"));
    assert_eq!(r["catalogue_version"], json!("1.0"));
    assert_eq!(r["principals"][&n.ann_did], json!("ann of the desk"));
    // where a signed-in client works: the VAEs of the tenant of its token
    let (st, r) = n.http("GET", "/api/v1/ui", Some(&n.ann), Value::Null);
    assert_eq!(st, 200, "{r}");
    assert_eq!(
        (r["tenant"].as_str(), r["vaes"].clone()),
        (Some("acme"), json!(["acme"]))
    );
    assert_eq!(r["principal"], json!(n.ann_did));
    let (st, r) = n.http("GET", "/api/v1/ui", None, Value::Null);
    assert_eq!((st, r["code"].as_str()), (403, Some("IAM.DENIED")), "{r}");
    // no credential: no session in the server preset
    let (st, r) = n.http("GET", "/api/v1/ui/acme/session", None, Value::Null);
    assert_eq!((st, r["code"].as_str()), (403, Some("IAM.DENIED")), "{r}");
    // identity never comes from the request
    let (st, r) = n.ui(
        &n.ann,
        "POST",
        "view",
        json!({"class": "Item", "principal": n.bob_did}),
    );
    assert_eq!(
        (st, r["code"].as_str()),
        (400, Some("LOGIC.PARAMETER_FORBIDDEN")),
        "{r}"
    );
    let (st, r) = n.ui(&n.ann, "GET", "nothing", Value::Null);
    assert_eq!(
        (st, r["code"].as_str()),
        (404, Some("IAM.NOT_FOUND")),
        "{r}"
    );

    let (st, r) = n.ui(&n.ann, "GET", "navigation", Value::Null);
    assert_eq!(st, 200, "{r}");
    let item = r["classes"]
        .as_array()
        .and_then(|c| c.iter().find(|c| c["class"] == "Item"))
        .unwrap_or_else(|| panic!("the class is listed: {r}"));
    assert_eq!(item["label"], json!("Work item"));
    assert_eq!(item["read"], json!(true));
    assert_eq!(item["create"], json!(true));
    assert_eq!(names(&item["ports"], "name"), ["peek", "settle"]);
    // a port has no label of its own in BPA 1.0: a client shows its name
    assert_eq!(item["ports"][1]["label"], json!("settle"));
    assert_eq!(
        names(&item["ports"][1]["params"], "name"),
        ["note", "hours", "on"]
    );
    // a principal without a grant is shown nothing
    let (st, r) = n.ui(&n.eve, "GET", "navigation", Value::Null);
    assert_eq!(st, 200, "{r}");
    assert_eq!(r["classes"], json!([]));
}

#[test]
fn views_carry_fields_states_actions_and_only_readable_rows() {
    let n = node();
    let (st, r) = n.ui(
        &n.ann,
        "POST",
        "view",
        json!({"class": "Item", "order_by": [{"path": "this.name", "dir": "asc"}]}),
    );
    assert_eq!(st, 200, "{r}");
    assert_eq!(
        (r["mode"].as_str(), r["label"].as_str()),
        (Some("list"), Some("Work item"))
    );
    let widgets: Vec<(String, String)> = r["fields"]
        .as_array()
        .expect("fields")
        .iter()
        .map(|f| {
            (
                f["name"].as_str().unwrap_or_default().to_string(),
                f["widget"].as_str().unwrap_or_default().to_string(),
            )
        })
        .collect();
    let widget = |name: &str| {
        widgets
            .iter()
            .find(|(f, _)| f == name)
            .map(|(_, w)| w.as_str())
    };
    assert_eq!(widget("name"), Some("text"));
    assert_eq!(widget("status"), Some("enum"));
    assert_eq!(widget("due"), Some("date"));
    assert_eq!(widget("amount"), Some("decimal"));
    assert_eq!(widget("count"), Some("number"));
    assert_eq!(widget("seen_at"), Some("instant"));
    // not a widget of catalogue 1.0: a client renders it read-only
    assert_eq!(widget("urgent"), Some("checkbox"));
    assert_eq!(names(&r["rows"], "title"), ["First", "Second"]);
    assert_eq!(r["rows"][0]["data"]["amount"], json!("12.5"));
    assert_eq!(r["permissions"]["create"], json!(true));
    // a page and its cursor
    let (st, page) = n.ui(
        &n.ann,
        "POST",
        "view",
        json!({"class": "Item", "limit": 1,
        "order_by": [{"path": "this.name", "dir": "asc"}]}),
    );
    assert_eq!(st, 200, "{page}");
    assert_eq!(names(&page["rows"], "title"), ["First"]);
    let (st, next) = n.ui(
        &n.ann,
        "POST",
        "view",
        json!({"class": "Item", "limit": 1,
        "order_by": [{"path": "this.name", "dir": "asc"}], "cursor": page["cursor"]}),
    );
    assert_eq!(st, 200, "{next}");
    assert_eq!(names(&next["rows"], "title"), ["Second"]);
    // a filter of the list
    let (st, some) = n.ui(
        &n.ann,
        "POST",
        "view",
        json!({"class": "Item", "where": "this.name == \"Second\""}),
    );
    assert_eq!(st, 200, "{some}");
    assert_eq!(names(&some["rows"], "object_id"), [OTHER]);

    // the detail of an object: data, read-only fields, actions, the object a value names
    let (st, d) = n.ui(&n.ann, "POST", "view", json!({"object": ITEM}));
    assert_eq!(st, 200, "{d}");
    assert_eq!(
        (d["mode"].as_str(), d["title"].as_str()),
        (Some("view"), Some("First"))
    );
    assert_eq!(d["data"]["due"], json!("2027-03-05"));
    assert!(
        d["fields"]
            .as_array()
            .expect("fields")
            .iter()
            .all(|f| f["read_only"] == json!(true)),
        "{d}"
    );
    assert_eq!(d["permissions"], json!({"read": true, "update": false}));
    let actions = d["actions"].as_array().expect("actions");
    assert_eq!(names(&d["actions"], "port"), ["peek", "settle"]);
    assert!(actions.iter().all(|a| a["callable"] == json!(true)), "{d}");
    // the approval rule of the class: the call is stored as a pending change
    assert_eq!(
        (
            actions[1]["requires_approval"].as_bool(),
            actions[1]["params"].as_u64()
        ),
        (Some(true), Some(3)),
        "{d}"
    );
    assert_eq!(d["related"][OTHER]["title"], json!("Second"));
    assert_eq!(d["related"][OTHER]["class"], json!("Item"));
    // by its address, and as a card
    let (st, c) = n.ui(
        &n.ann,
        "POST",
        "view",
        json!({"object": "ubos://acme/Item/i-1", "mode": "card"}),
    );
    assert_eq!(
        (st, c["object_id"].as_str(), c["mode"].as_str()),
        (200, Some(ITEM), Some("card")),
        "{c}"
    );

    // the form of a new object with staged edits: the errors per field
    let (st, f) = n.ui(
        &n.ann,
        "POST",
        "view",
        json!({"class": "Item", "mode": "create",
        "staged": {"status": "lost", "count": "many"}}),
    );
    assert_eq!(st, 200, "{f}");
    let errors = f["errors"].as_array().expect("errors");
    let of = |field: &str| {
        errors
            .iter()
            .find(|e| e["field"] == field)
            .map(|e| e["code"].as_str().unwrap_or_default().to_string())
    };
    assert_eq!(
        of("name").as_deref(),
        Some("MODEL.CONSTRAINT_VIOLATED"),
        "a required field: {f}"
    );
    assert_eq!(
        of("status").as_deref(),
        Some("MODEL.CONSTRAINT_VIOLATED"),
        "an allowed value: {f}"
    );
    assert_eq!(
        of("count").as_deref(),
        Some("MODEL.INVALID_VALUE"),
        "a type: {f}"
    );
    assert!(of("due").is_none(), "{f}");
    assert_eq!(
        f["data"]["status"],
        json!("lost"),
        "the payload shows the staged values: {f}"
    );
    let (st, f) = n.ui(
        &n.ann,
        "POST",
        "view",
        json!({"class": "Item", "mode": "create",
        "staged": {"name": "Third", "status": "open", "count": 2}}),
    );
    assert_eq!((st, f["errors"].clone()), (200, json!([])), "{f}");

    // the form is saved as one commit of the caller; a form with errors writes nothing
    let (st, r) = n.ui(
        &n.ann,
        "POST",
        "save",
        json!({"class": "Item", "staged": {"status": "lost"}}),
    );
    assert_eq!(
        (st, r["code"].as_str()),
        (422, Some("MODEL.CONSTRAINT_VIOLATED")),
        "{r}"
    );
    assert_eq!(names(&r["errors"], "field"), ["name", "status"]);
    let (st, r) = n.ui(
        &n.ann,
        "POST",
        "save",
        json!({"class": "Item", "slug": "i-3",
        "staged": {"name": "Third", "status": "open", "count": 2}}),
    );
    assert_eq!((st, r["saved"].as_bool()), (200, Some(true)), "{r}");
    let third = r["object_id"].as_str().expect("the new object").to_string();
    let (st, d) = n.ui(&n.ann, "POST", "view", json!({"object": third}));
    assert_eq!(
        (st, d["data"].clone(), d["slug"].as_str()),
        (
            200,
            json!({"name": "Third", "status": "open", "count": 2}),
            Some("i-3")
        ),
        "{d}"
    );
    // the policies grant no update: the fields of the form are read-only and a change is refused
    let (st, r) = n.ui(
        &n.ann,
        "POST",
        "save",
        json!({"object": third, "staged": {"name": "Other"}}),
    );
    assert_eq!(
        (st, names(&r["errors"], "field")),
        (422, vec!["name".to_string()]),
        "{r}"
    );
    let (st, r) = n.ui(
        &n.eve,
        "POST",
        "save",
        json!({"class": "Item", "staged": {"name": "Mine"}}),
    );
    assert_eq!(st, 422, "who may not create has a read-only form: {r}");

    // who may not read: nothing
    // — of a class of which the caller may read nothing and create nothing, not the
    // fields either: its list and its form are answered like those of a class that does
    // not exist, as the navigation leaves the class out (DEC-141 item 2, finding X-2)
    let (_, nav) = n.ui(&n.eve, "GET", "navigation", json!(null));
    assert!(
        nav["classes"]
            .as_array()
            .is_some_and(|c| c.iter().all(|c| c["class"] != json!("Item"))),
        "{nav}"
    );
    let (_, missing) = n.ui(&n.eve, "POST", "view", json!({"class": "NoSuchClass"}));
    for mode in ["list", "create"] {
        let (st, r) = n.ui(
            &n.eve,
            "POST",
            "view",
            json!({"class": "Item", "mode": mode}),
        );
        assert_eq!(
            (st, r["code"].as_str()),
            (404, Some("IAM.NOT_FOUND")),
            "{mode}: {r}"
        );
        assert_eq!(r, missing, "{mode}: as a class that does not exist");
        assert!(r.get("fields").is_none(), "{mode}: {r}");
    }
    let (st, r) = n.ui(&n.eve, "POST", "view", json!({"object": ITEM}));
    assert_eq!(
        (st, r["code"].as_str()),
        (404, Some("IAM.NOT_FOUND")),
        "{r}"
    );
    let (st, r) = n.ui(
        &n.ann,
        "POST",
        "view",
        json!({"object": ITEM, "mode": "grid"}),
    );
    assert_eq!(
        (st, r["code"].as_str()),
        (422, Some("MODEL.INVALID_VALUE")),
        "{r}"
    );
}

#[test]
fn a_port_is_executed_with_errors_per_field_and_approved_from_the_inbox() {
    let n = node();
    // the form of the port
    let (st, f) = n.ui(
        &n.ann,
        "POST",
        "port",
        json!({"object": ITEM, "port": "settle"}),
    );
    assert_eq!(st, 200, "{f}");
    assert_eq!(
        (
            f["port_label"].as_str(),
            f["available"].as_bool(),
            f["title"].as_str()
        ),
        (Some("settle"), Some(true), Some("First")),
        "{f}"
    );
    assert_eq!(names(&f["fields"], "widget"), ["text", "number", "date"]);
    assert!(f.get("errors").is_none(), "{f}");
    // live validation: the errors of the parameters, per field
    let (st, f) = n.ui(
        &n.ann,
        "POST",
        "port",
        json!({"object": ITEM, "port": "settle",
        "params": {"hours": -1, "on": "tomorrow"}}),
    );
    assert_eq!(st, 200, "{f}");
    let errors: Vec<(String, String)> = f["errors"]
        .as_array()
        .expect("errors")
        .iter()
        .map(|e| {
            (
                e["field"].as_str().unwrap_or_default().to_string(),
                e["code"].as_str().unwrap_or_default().to_string(),
            )
        })
        .collect();
    assert_eq!(
        errors,
        [
            ("note".to_string(), "MODEL.CONSTRAINT_VIOLATED".to_string()),
            ("hours".to_string(), "MODEL.CONSTRAINT_VIOLATED".to_string()),
            ("on".to_string(), "MODEL.INVALID_VALUE".to_string())
        ],
        "{f}"
    );
    assert_eq!(f["errors"][0]["message"], json!("Note is required"));
    // the execution refuses the same parameters, and nothing is stored
    let (st, r) = n.ui(
        &n.ann,
        "POST",
        "execute",
        json!({"object": ITEM, "port": "settle", "params": {"hours": -1}}),
    );
    assert_eq!(
        (st, r["code"].as_str()),
        (422, Some("MODEL.CONSTRAINT_VIOLATED")),
        "{r}"
    );
    assert_eq!(names(&r["errors"], "field"), ["note", "hours"]);
    let (st, r) = n.ui(
        &n.ann,
        "POST",
        "execute",
        json!({"object": ITEM, "port": "nothing"}),
    );
    assert_eq!(
        (st, r["code"].as_str()),
        (404, Some("IAM.NOT_FOUND")),
        "{r}"
    );
    let (st, r) = n.ui(
        &n.eve,
        "POST",
        "execute",
        json!({"object": ITEM, "port": "settle", "params": {"note": "x"}}),
    );
    assert_eq!(
        (st, r["code"].as_str()),
        (404, Some("IAM.NOT_FOUND")),
        "{r}"
    );
    // a query port answers at once
    let (st, r) = n.ui(
        &n.ann,
        "POST",
        "execute",
        json!({"object": ITEM, "port": "peek"}),
    );
    assert_eq!((st, r["result"].as_str()), (200, Some("seen")), "{r}");

    // valid parameters: the approval rule stores a pending change (202)
    let (st, r) = n.ui(
        &n.ann,
        "POST",
        "execute",
        json!({"object": ITEM, "port": "settle",
        "params": {"note": "done", "hours": 2, "on": "2027-03-04"}}),
    );
    assert_eq!(st, 202, "{r}");
    let pc = r["pending"]["pending_change_id"]
        .as_str()
        .expect("a pending change")
        .to_string();

    // the inbox: the requester sees what she asked for, the colleague what waits for him
    let (st, mine) = n.ui(&n.ann, "GET", "inbox", Value::Null);
    assert_eq!(st, 200, "{mine}");
    assert_eq!(
        mine["counts"]["approvals"],
        json!(0),
        "the requester never approves: {mine}"
    );
    assert_eq!(
        names(&mine["requested"], "pending_change_id"),
        [pc.as_str()]
    );
    let (st, his) = n.ui(&n.bob, "GET", "inbox", Value::Null);
    assert_eq!(st, 200, "{his}");
    assert_eq!(names(&his["approvals"], "pending_change_id"), [pc.as_str()]);
    let a = &his["approvals"][0];
    assert_eq!(a["initiator"], json!(n.ann_did));
    let subject = &a["subjects"][0];
    assert_eq!(
        (subject["port"].as_str(), subject["port_label"].as_str()),
        (Some("settle"), Some("settle")),
        "{his}"
    );
    assert_eq!(
        (
            subject["card"]["title"].as_str(),
            subject["card"]["label"].as_str()
        ),
        (Some("First"), Some("Work item")),
        "{his}"
    );
    assert_eq!(his["principals"][&n.ann_did], json!("ann of the desk"));
    let (st, none) = n.ui(&n.eve, "GET", "inbox", Value::Null);
    assert_eq!(st, 200, "{none}");
    assert_eq!(
        (none["approvals"].clone(), none["requested"].clone()),
        (json!([]), json!([]))
    );

    // the colleague approves by the route of pending changes; the change is applied
    let (st, r) = n.http(
        "POST",
        &format!("/api/v1/pending/acme/changes/{pc}/approve"),
        Some(&n.bob),
        json!({}),
    );
    assert_eq!((st, r["state"].as_str()), (200, Some("applied")), "{r}");
    let (_, his) = n.ui(&n.bob, "GET", "inbox", Value::Null);
    assert_eq!(his["counts"]["approvals"], json!(0), "{his}");
    let (_, d) = n.ui(&n.ann, "POST", "view", json!({"object": ITEM}));
    assert_eq!(d["data"]["status"], json!("settled"), "{d}");

    // the history: who created the object, who asked for the change, who approved it
    let (st, h) = n.ui(
        &n.ann,
        "GET",
        &format!("history?object={ITEM}"),
        Value::Null,
    );
    assert_eq!(st, 200, "{h}");
    let items = h["items"].as_array().expect("items");
    assert_eq!(items.len(), 2, "{h}");
    assert_eq!(
        (h["title"].as_str(), h["class"].as_str()),
        (Some("First"), Some("Item"))
    );
    assert_eq!(items[0]["op"], json!("added"));
    let last = &items[1];
    assert_eq!(
        last["changes"],
        json!([{"field": "status", "label": "Status", "path": "/status",
        "type": "enum", "widget": "enum", "old": "open", "new": "settled"}]),
        "{h}"
    );
    assert_eq!(
        last["by"],
        json!(n.ann_did),
        "the change is the requester's: {h}"
    );
    assert_eq!(
        names(&last["approvals"], "approver"),
        [n.bob_did.as_str()],
        "{h}"
    );
    assert_eq!(h["principals"][&n.bob_did], json!("bob of the desk"));
    assert!(
        h["segments"].as_array().is_some_and(|s| !s.is_empty()),
        "{h}"
    );
    let (st, r) = n.ui(
        &n.eve,
        "GET",
        &format!("history?object={ITEM}"),
        Value::Null,
    );
    assert_eq!(
        (st, r["code"].as_str()),
        (404, Some("IAM.NOT_FOUND")),
        "{r}"
    );
}

#[test]
fn the_built_client_is_served_from_the_configured_directory() {
    let n = node();
    let get = |path: &str| exchange(&n.addr, "GET", path, None, None);
    // no directory configured: nothing is served
    assert_eq!(get("/app/").0, 404);
    assert_eq!(get("/").0, 404);
    let dir = std::env::temp_dir().join(format!("ubos-web-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("assets")).expect("directory");
    std::fs::write(
        dir.join("index.html"),
        "<!doctype html><title>client</title>",
    )
    .expect("index");
    std::fs::write(dir.join("assets/app-1a2b.js"), "export {};").expect("script");
    std::fs::write(dir.join(".secret"), "no").expect("hidden");
    let cfg = ubos_node::config::Config::parse(&format!(
        "version = 1\n[server]\nweb_root = {}\n",
        json!(dir.to_string_lossy())
    ))
    .expect("configuration");
    n.server.configure(cfg, None, "test").expect("configure");

    let (st, head, body) = get("/app/");
    assert_eq!(st, 200);
    assert!(head.contains("content-type: text/html"), "{head}");
    assert!(head.contains("cache-control: no-cache"), "{head}");
    assert!(head.contains("x-content-type-options: nosniff"), "{head}");
    assert!(String::from_utf8_lossy(&body).contains("<title>client</title>"));
    let (st, head, body) = get("/app/assets/app-1a2b.js");
    assert_eq!((st, body.as_slice()), (200, b"export {};".as_slice()));
    assert!(head.contains("content-type: text/javascript"), "{head}");
    assert!(head.contains("immutable"), "{head}");
    // a path of the client's own router answers the page
    assert!(String::from_utf8_lossy(&get("/app/inbox").2).contains("<title>client</title>"));
    // what is not there, hidden files and paths that leave the directory
    assert_eq!(get("/app/assets/missing.js").0, 404);
    assert_eq!(get("/app/.secret").0, 404);
    assert_eq!(get("/app/../Cargo.toml").0, 404);
    assert_eq!(get("/app/%2e%2e/%2e%2e/etc/passwd").0, 404);
    let (st, head, _) = get("/");
    assert_eq!(st, 303);
    assert!(head.contains("location: /app/"), "{head}");
    // the API is still the API
    let (st, r) = n.ui(&n.ann, "GET", "session", Value::Null);
    assert_eq!((st, r["access"].as_str()), (200, Some("policy")), "{r}");
    std::fs::remove_dir_all(dir).ok();
}

/// PH-3 step 6b (DEC-124): a node answers for the tenants of `server.tenants` only; an
/// empty list is every tenant.
#[test]
fn a_node_serves_only_its_tenants() {
    // the list is read when the node starts (the key is not reloadable)
    let started = |tenants: Value| {
        let n = node();
        let cfg = ubos_node::config::Config::parse(&format!(
            "version = 1\n[server]\ntenants = {tenants}\n"
        ))
        .expect("configuration");
        n.server.configure(cfg, None, "test").expect("configure");
        n
    };
    // the tenant of the request is not one of this node's: unknown here
    let n = started(json!(["other", "third"]));
    let (st, r) = n.ui(&n.ann, "GET", "session", Value::Null);
    assert_eq!(
        (st, r["code"].as_str()),
        (404, Some("IAM.NOT_FOUND")),
        "{r}"
    );
    let n = started(json!(["other", "acme"]));
    let (st, r) = n.ui(&n.ann, "GET", "session", Value::Null);
    assert_eq!(st, 200, "{r}");
    let n = started(json!([]));
    let (st, r) = n.ui(&n.ann, "GET", "session", Value::Null);
    assert_eq!(st, 200, "{r}");
    // a slug is a name
    for bad in [
        "tenants = [\"Acme\"]",
        "tenants = \"acme\"",
        "tenants = [1]",
    ] {
        let e = ubos_node::config::Config::parse(&format!("version = 1\n[server]\n{bad}\n"))
            .expect_err("refused");
        assert_eq!(e.code, "MODEL.INVALID_VALUE", "{bad}: {e:?}");
    }
}

//! A principal with several roles (PH-4 step 4, DEC-140 item 3; finding RB-9), over HTTP
//! as a browser and an administrator see it — a Server in the `server` preset over a
//! memory VAE with the classes of two neutral packages, each with policies that name a
//! role of its own: `acme.desk` (`Ticket`, the role `desk.agent`) and `acme.site`
//! (`Locker`, `Pass`, the role `site.user`). Nothing here names a business package.
//!
//! - a principal with one role is what it was: its session, what it may do and what it is
//!   refused;
//! - a principal who holds the roles of both packages uses both, whichever role is the
//!   first: ports, the navigation and the lists of the generated user interface;
//! - the `role` of the execution context stays one role — the first (STD-CTX-001,
//!   STD-ISA-005) —, and the roles are decided as a set by the policies;
//! - a workflow instance acts as its initiator in every role the initiator held, an
//!   approval and a task that name a role admit a holder of it;
//! - an administrator adds and removes roles (`POST principals/{did}/roles`), which takes
//!   effect at the next request of the principal; nobody else does, and an administrator
//!   does not take `admin` from its own principal.

use serde_json::{Value, json};
use std::io::{Read, Write};
use std::sync::Arc;
use std::time::Duration;
use ubos_node::identity::{Identity, roles_of};
use ubos_node::server::{Preset, Server, VaeHandle, memory_vae};

const PW: &str = "Correct-horse-battery-1";
const BRANCH: &str = "feature/work";
const TICKET: &str = "01890a5d-ac9f-7021-8000-000000000001";
const LOCKER: &str = "01890a5d-ac9f-7021-8000-000000000002";
const PASS: &str = "01890a5d-ac9f-7021-8000-000000000003";
const DESK_LOGIC: &str = "01890a5d-ac9f-7022-8000-000000000001";
const SITE_LOGIC: &str = "01890a5d-ac9f-7022-8000-000000000002";
const SHEET: &str = "01890a5d-ac9f-7023-8000-000000000001";
const FLOW: &str = "01890a5d-ac9f-7024-8000-000000000001";
const TASK: &str = "01890a5d-ac9f-7026-8000-000000000001";

fn field(name: &str, type_: &str) -> Value {
    json!({"name": name, "type": type_, "label": name, "description": name})
}

fn class(name: &str, namespace: &str, fields: Value, ports: Value) -> Value {
    json!({"name": name, "namespace": namespace, "kind": "definition", "parent": "DataObject",
        "label": name, "description": name, "schema_version": 1, "fields": fields, "ports": ports})
}

fn port(name: &str, permission: &str, asset: &str, hidden: bool) -> Value {
    let mut p = json!({"name": name, "kind": "command", "description": name, "params": [],
        "permission": permission, "impl": format!("{asset}#{name}")});
    if hidden {
        p["ui"] = json!({"hidden": true});
    }
    p
}

/// `Ticket` of the desk; `Locker` and `Pass` of the site. Taking a locker starts a
/// workflow whose step stamps it through a port only the workflow calls; issuing a pass
/// needs the approval of a holder of the role `site.user`.
fn classes() -> Value {
    let mut name = field("name", "text");
    name["required"] = json!(true);
    json!([
        class(
            "Ticket",
            "acme.desk",
            json!([name, field("status", "text")]),
            json!([port("close", "desk.work", "acme.desk", false)])
        ),
        class(
            "Locker",
            "acme.site",
            json!([
                name,
                field("holder", "text"),
                field("role", "text"),
                field("stamped", "boolean")
            ]),
            json!([
                port("take", "site.use", "acme.site", false),
                port("stamp", "site.use", "acme.site", true)
            ])
        ),
        class(
            "Pass",
            "acme.site",
            json!([name, field("issued", "boolean")]),
            json!([port("issue", "site.use", "acme.site", false)])
        ),
    ])
}

struct Node {
    addr: String,
    id: Arc<Identity>,
    /// Tokens and DIDs by user name.
    people: Vec<(String, String, String)>,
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

    fn token(&self, user: &str) -> &str {
        &self
            .people
            .iter()
            .find(|p| p.0 == user)
            .expect("a person")
            .1
    }

    fn did(&self, user: &str) -> &str {
        &self
            .people
            .iter()
            .find(|p| p.0 == user)
            .expect("a person")
            .2
    }

    /// A request of the UI group on the working branch.
    fn ui(&self, user: &str, method: &str, path: &str, mut body: Value) -> (u16, Value) {
        let mut path = format!("/api/v1/ui/acme/{path}");
        if method == "GET" {
            path += if path.contains('?') { "&" } else { "?" };
            path += &format!("branch={}", BRANCH.replace('/', "%2F"));
        } else {
            body["branch"] = json!(BRANCH);
        }
        self.http(method, &path, Some(self.token(user)), body)
    }

    /// Execute a port through the UI group: the status and the answer.
    fn run(&self, user: &str, object: &str, port: &str) -> (u16, Value) {
        self.ui(
            user,
            "POST",
            "execute",
            json!({"object": object, "port": port}),
        )
    }

    /// The identity API as a user.
    fn identity(&self, user: &str, method: &str, path: &str, body: Value) -> (u16, Value) {
        self.http(
            method,
            &format!("/api/v1/identity/{path}"),
            Some(self.token(user)),
            body,
        )
    }

    fn roles(&self, user: &str, change: Value) -> (u16, Value) {
        self.identity(
            "root",
            "POST",
            &format!("principals/{}/roles", self.did(user)),
            change,
        )
    }

    fn data(&self, user: &str, object: &str) -> Value {
        let (st, d) = self.ui(user, "POST", "view", json!({"object": object}));
        assert_eq!(st, 200, "{d}");
        d["data"].clone()
    }
}

/// The people: `ann` of the desk, `bob` of the site, `cy` of the desk first and of the
/// site, `dee` of the site first and of the desk, `eve` of the desk (given the site's role
/// later), the administrator `root`.
fn node() -> Node {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("runtime");
    let id = Arc::new(Identity::memory("acme", "acme").expect("identity"));
    let mut people = Vec::new();
    for (user, roles) in [
        ("ann", vec!["desk.agent"]),
        ("bob", vec!["site.user"]),
        ("cy", vec!["desk.agent", "site.user"]),
        ("dee", vec!["site.user", "desk.agent"]),
        ("eve", vec!["desk.agent"]),
        ("root", vec!["admin"]),
    ] {
        let roles: Vec<String> = roles.into_iter().map(str::to_string).collect();
        // a principal with one role is created as it always was
        let p = match roles.as_slice() {
            [one] => id.create_principal("human", user, Some(one), None),
            _ => id.create_principal_with(None, None, "human", user, &roles, None),
        }
        .expect("principal");
        let did = p["did"].as_str().expect("did").to_string();
        id.set_password(user, &did, PW).expect("password");
        let token = id
            .sign_in(user, PW, None, "test", None)
            .expect("sign-in")
            .token;
        people.push((user.to_string(), token, did));
    }
    let handle = VaeHandle::spawn(move || {
        let mut vae = memory_vae(Some(&classes()))?;
        vae.call("create_branch", &json!({"name": BRANCH, "from": "main"}))?;
        let logic = |name: &str, functions: Value| {
            json!({"name": name, "abi": "1.0", "profile": "standard",
                "capabilities": ["commit", "read", "run"],
                "exports": functions.as_object().map(|f| f.keys().cloned().collect::<Vec<_>>()),
                "state": "committed", "tier": "host", "source": {"functions": functions}})
        };
        let set = |fields: Value, result: &str| {
            json!({"params": [], "body": [
                {"do": "read.get", "args": {"target": "self_id"}},
                {"do": "commit.update", "args": {"target": "self_id", "set": fields}},
                {"return": format!("\"{result}\"")}]})
        };
        let desk = logic("acme.desk", json!({"close": set(json!({"status": "\"closed\""}), "closed")}));
        let site = logic("acme.site", json!({
            // the holder and the one role of the execution context are recorded; the
            // workflow then stamps the locker as the person who took it
            "take": {"params": [], "body": [
                {"do": "read.get", "args": {"target": "self_id"}},
                {"do": "commit.update", "args": {"target": "self_id",
                    "set": {"holder": "ctx.principal", "role": "ctx.role"}}},
                {"do": "run.workflow", "args": {"definition": format!("\"{FLOW}\""),
                    "variables": {"locker": "self_id"}}},
                {"return": "\"taken\""}]},
            "stamp": set(json!({"stamped": "true"}), "stamped"),
            "issue": set(json!({"issued": "true"}), "issued")}));
        let changes = json!([
            {"op": "create", "object_id": DESK_LOGIC, "class": "Logic", "slug": "acme-desk", "body": desk},
            {"op": "create", "object_id": SITE_LOGIC, "class": "Logic", "slug": "acme-site", "body": site},
            {"op": "create", "object_id": TICKET, "class": "Ticket", "slug": "t-1",
                "body": {"name": "First ticket", "status": "open"}},
            {"op": "create", "object_id": LOCKER, "class": "Locker", "slug": "l-1",
                "body": {"name": "Locker 1"}},
            {"op": "create", "object_id": PASS, "class": "Pass", "slug": "p-1",
                "body": {"name": "Pass 1"}},
            {"op": "create", "object_id": FLOW, "class": "WorkflowDefinition", "slug": "stamp-locker",
                "body": {"name": "acme.stamp", "description": "stamp the locker that was taken",
                    "variables": [{"name": "locker", "type": "text"}], "start": "stamp",
                    "steps": {"stamp": {"type": "action", "target_expr": "params.locker",
                        "port": "stamp", "next": "done"}, "done": {"type": "end"}}}},
        ]);
        vae.call("commit", &json!({"branch": BRANCH, "changes": changes}))?;
        let policy = |n: u8, name: &str, source: &str| {
            json!({"op": "create", "object_id": format!("01890a5d-ac9f-7025-8000-00000000000{n}"),
                "class": "Policy", "slug": name, "body": {"name": name, "description": name, "source": source}})
        };
        // each package permits its own role its own classes and actions, and nothing else
        let policies = json!([
            policy(1, "desk-agents", "permit(principal in UBOS::Role::\"desk.agent\", action in [UBOS::Action::\"read\", UBOS::Action::\"desk.work\"], resource);"),
            policy(2, "desk-logic", "permit(principal, action, resource) when { context has origin_port && context has origin_asset && context.origin_asset == \"acme.desk\" };"),
            policy(3, "site-users", "permit(principal in UBOS::Role::\"site.user\", action in [UBOS::Action::\"read\", UBOS::Action::\"site.use\", UBOS::Action::\"approve\"], resource);"),
            policy(4, "site-flow", "permit(principal in UBOS::Role::\"site.user\", action == UBOS::Action::\"workflow.start\", resource);"),
            policy(5, "site-logic", "permit(principal, action, resource) when { context has origin_port && context has origin_asset && context.origin_asset == \"acme.site\" };"),
            // working tasks is open to everybody: the assignment of a task decides
            policy(6, "tasks", "permit(principal, action in [UBOS::Action::\"task.read\", UBOS::Action::\"task.work\"], resource);"),
        ]);
        vae.call("create_branch", &json!({"name": "feature/policies", "from": "main"}))?;
        vae.call("commit", &json!({"branch": "feature/policies", "changes": policies}))?;
        let cs = "01890a5d-ac9f-7025-8000-0000000000c5";
        vae.call("change_set", &json!({"action": "open", "id": cs, "source": "feature/policies",
            "target": "main", "title": "the policies of the desk and of the site"}))?;
        vae.call("change_set", &json!({"action": "submit", "id": cs}))?;
        vae.call("change_set", &json!({"action": "approve", "id": cs,
            "approver": "did:ubos:acme:01900000-0000-7000-8000-000000000021"}))?;
        vae.call("change_set", &json!({"action": "merge", "id": cs}))?;
        let sheet = json!({"name": "acme.passes", "description": "approvals", "layer": "tenant",
            "source": "Pass { approvals: {count: 1, roles: [\"site.user\"]}; }"});
        vae.call("commit", &json!({"branch": BRANCH, "changes": [{"op": "create", "object_id": SHEET,
            "class": "GovernanceSheet", "slug": "passes", "body": sheet}]}))?;
        // a task for whoever holds the role of the site
        vae.engine_mut().ensure_work_classes()?;
        vae.engine_mut().task_create(&json!({"task_id": TASK, "task_type": "review",
            "assignee": {"role": "site.user"}, "title": "Check the lockers",
            "process": {"kind": "kernel"}}))?;
        Ok(vae)
    })
    .expect("VAE");
    let server = Server::single(handle, id.clone(), Preset::Server, "acme", "acme");
    let listener = rt
        .block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))
        .expect("listener");
    let addr = listener.local_addr().expect("address").to_string();
    rt.spawn(server.serve_with(listener));
    Node {
        addr,
        id,
        people,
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

/// The ports the navigation offers of a class.
fn ports(nav: &Value, class: &str) -> Vec<String> {
    nav["classes"]
        .as_array()
        .and_then(|c| c.iter().find(|c| c["class"] == class))
        .map(|c| names(&c["ports"], "name"))
        .unwrap_or_default()
}

/// The ports of `Ticket`, `Locker` and `Pass` the navigation offers a user.
fn offered(n: &Node, user: &str) -> [Vec<String>; 3] {
    let (st, nav) = n.ui(user, "GET", "navigation", Value::Null);
    assert_eq!(st, 200, "{nav}");
    ["Ticket", "Locker", "Pass"].map(|c| ports(&nav, c))
}

fn refused(answer: &(u16, Value)) -> bool {
    matches!(answer.0, 403 | 404)
        && matches!(
            answer.1["code"].as_str(),
            Some("IAM.DENIED" | "IAM.NOT_FOUND")
        )
}

#[test]
fn a_principal_with_one_role_is_what_it_was() {
    let n = node();
    // the record, the session and the credentials name the one role and no set
    let ann = n.id.principal(n.did("ann")).expect("ann");
    assert_eq!(ann["role"], json!("desk.agent"), "{ann}");
    assert!(ann.get("roles").is_none(), "{ann}");
    assert_eq!(roles_of(&ann), ["desk.agent"]);
    let (st, s) = n.ui("ann", "GET", "session", Value::Null);
    assert_eq!((st, s["role"].as_str()), (200, Some("desk.agent")), "{s}");
    assert!(s.get("roles").is_none(), "{s}");
    let (st, r) = n.identity(
        "ann",
        "GET",
        &format!("principals/{}/roles", n.did("ann")),
        Value::Null,
    );
    assert_eq!((st, &r["roles"]), (200, &json!(["desk.agent"])), "{r}");
    // each uses its own package and is refused the other
    let r = n.run("ann", TICKET, "close");
    assert_eq!(
        (r.0, r.1["result"].as_str()),
        (200, Some("closed")),
        "{}",
        r.1
    );
    assert!(
        refused(&n.run("ann", LOCKER, "take")),
        "ann takes no locker"
    );
    assert!(
        refused(&n.run("bob", TICKET, "close")),
        "bob closes no ticket"
    );
    let none: Vec<String> = Vec::new();
    assert_eq!(
        offered(&n, "ann"),
        [vec!["close".to_string()], none.clone(), none.clone()]
    );
    assert_eq!(
        offered(&n, "bob"),
        [none, vec!["take".to_string()], vec!["issue".to_string()]]
    );
}

#[test]
fn a_principal_with_the_roles_of_two_packages_uses_both() {
    let n = node();
    for (user, first) in [("cy", "desk.agent"), ("dee", "site.user")] {
        // the first role is the role of the session; the set is beside it
        let (st, s) = n.ui(user, "GET", "session", Value::Null);
        assert_eq!((st, s["role"].as_str()), (200, Some(first)), "{s}");
        let mut held = names(
            &json!(
                s["roles"]
                    .as_array()
                    .map(|r| r.iter().map(|x| json!({"r": x})).collect::<Vec<_>>())
            ),
            "r",
        );
        held.sort();
        assert_eq!(held, ["desk.agent", "site.user"], "{s}");
        assert_eq!(
            offered(&n, user),
            [
                vec!["close".to_string()],
                vec!["take".to_string()],
                vec!["issue".to_string()]
            ],
            "{user}"
        );
        for class in ["Ticket", "Locker"] {
            let (st, l) = n.ui(user, "POST", "view", json!({"class": class}));
            assert_eq!(
                (st, l["rows"].as_array().map(Vec::len)),
                (200, Some(1)),
                "{user} {class}: {l}"
            );
        }
    }
    // cy, whose first role is the desk's, takes a locker: the port is permitted by the
    // other role, the context of its logic holds the one first role, and the workflow
    // the port started stamps the locker as cy — in every role cy held
    let r = n.run("cy", LOCKER, "take");
    assert_eq!(
        (r.0, r.1["result"].as_str()),
        (200, Some("taken")),
        "{}",
        r.1
    );
    let d = n.data("cy", LOCKER);
    assert_eq!(d["holder"], json!(n.did("cy")), "{d}");
    assert_eq!(
        d["role"],
        json!("desk.agent"),
        "the role of the context is one role: {d}"
    );
    assert_eq!(
        d["stamped"],
        json!(true),
        "the step of the workflow ran: {d}"
    );
    // and closes a ticket, as dee does not need to
    let r = n.run("cy", TICKET, "close");
    assert_eq!(
        (r.0, r.1["result"].as_str()),
        (200, Some("closed")),
        "{}",
        r.1
    );
}

#[test]
fn an_approval_and_a_task_that_name_a_role_admit_a_holder_of_it() {
    let n = node();
    // bob asks for a pass: it waits for a holder of the role of the site
    let (st, r) = n.run("bob", PASS, "issue");
    assert_eq!(st, 202, "{r}");
    let pc = r["pending"]["pending_change_id"]
        .as_str()
        .expect("a pending change")
        .to_string();
    let approve = |user: &str| {
        n.http(
            "POST",
            &format!("/api/v1/pending/acme/changes/{pc}/approve"),
            Some(n.token(user)),
            json!({}),
        )
    };
    assert!(
        refused(&approve("ann")),
        "a holder of the desk's role only does not decide it"
    );
    // cy holds it as the second role
    let (_, inbox) = n.ui("cy", "GET", "inbox", Value::Null);
    assert_eq!(
        names(&inbox["approvals"], "pending_change_id"),
        [pc.as_str()],
        "{inbox}"
    );
    let (st, r) = approve("cy");
    assert_eq!((st, r["state"].as_str()), (200, Some("applied")), "{r}");
    assert_eq!(n.data("bob", PASS)["issued"], json!(true));
    // the task of the role: not ann's, cy's to claim
    let claim = |user: &str| {
        n.http(
            "POST",
            "/api/v1/work/acme/tasks/claim",
            Some(n.token(user)),
            json!({"task_id": TASK}),
        )
    };
    assert!(refused(&claim("ann")), "the task is not the desk's");
    let (st, r) = claim("cy");
    assert_eq!((st, r["owner"].as_str()), (200, Some(n.did("cy"))), "{r}");
}

#[test]
fn an_administrator_adds_and_removes_roles() {
    let n = node();
    // eve is of the desk; the site refuses her
    assert!(
        refused(&n.run("eve", LOCKER, "take")),
        "eve takes no locker yet"
    );
    // only an administrator changes roles
    let (st, r) = n.identity(
        "eve",
        "POST",
        &format!("principals/{}/roles", n.did("eve")),
        json!({"add": ["site.user"]}),
    );
    assert_eq!(
        (st, r["explanation"]["reason"].as_str()),
        (403, Some("admin_required")),
        "{r}"
    );
    let (st, r) = n.roles("eve", json!({"add": ["site.user"]}));
    assert_eq!(st, 200, "{r}");
    assert_eq!(
        r["principal"]["role"],
        json!("desk.agent"),
        "the first role stays: {r}"
    );
    assert_eq!(
        r["principal"]["roles"],
        json!(["desk.agent", "site.user"]),
        "{r}"
    );
    // the same sign-in acts in both roles at its next request
    let r = n.run("eve", LOCKER, "take");
    assert_eq!(
        (r.0, r.1["result"].as_str()),
        (200, Some("taken")),
        "{}",
        r.1
    );
    assert_eq!(n.data("eve", LOCKER)["stamped"], json!(true));
    let (_, s) = n.ui("eve", "GET", "session", Value::Null);
    assert_eq!(s["roles"], json!(["desk.agent", "site.user"]), "{s}");
    // adding a role she holds changes nothing; the change is in the security log once
    let (st, r) = n.roles("eve", json!({"add": ["site.user"]}));
    assert_eq!(
        (st, &r["principal"]["roles"]),
        (200, &json!(["desk.agent", "site.user"])),
        "{r}"
    );
    let (st, log) = n.identity("root", "GET", "security-log?limit=200", Value::Null);
    assert_eq!(st, 200, "{log}");
    let changes: Vec<&Value> = log["entries"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|e| e["kind"] == "principal.roles")
        .collect();
    assert_eq!(changes.len(), 1, "{log}");
    assert_eq!(
        changes[0]["record"]["to"],
        json!(["desk.agent", "site.user"]),
        "{log}"
    );
    // removing the first role makes the next one the first; the desk refuses her now
    let (st, r) = n.roles("eve", json!({"remove": ["desk.agent"]}));
    assert_eq!(st, 200, "{r}");
    assert_eq!(r["principal"]["role"], json!("site.user"), "{r}");
    assert!(
        r["principal"].get("roles").is_none(),
        "one role is stored as one role: {r}"
    );
    assert!(
        refused(&n.run("eve", TICKET, "close")),
        "eve closes no ticket any more"
    );
    assert_eq!(offered(&n, "eve")[0], Vec::<String>::new());
    assert_eq!(offered(&n, "eve")[1], ["take"]);
    // the whole set at once, in the order given; then none
    let (st, r) = n.roles(
        "eve",
        json!({"roles": ["desk.agent", "site.user", "desk.agent"]}),
    );
    assert_eq!(
        (st, &r["principal"]["roles"]),
        (200, &json!(["desk.agent", "site.user"])),
        "{r}"
    );
    let (st, r) = n.roles("eve", json!({"roles": []}));
    assert_eq!(st, 200, "{r}");
    assert!(r["principal"].get("role").is_none(), "{r}");
    assert!(
        refused(&n.run("eve", LOCKER, "take")),
        "without a role eve takes no locker"
    );
    // what is refused
    for (body, why) in [
        (json!({}), "nothing to change"),
        (json!({"add": "site.user"}), "a list"),
        (json!({"add": [""]}), "an empty role"),
        (json!({"roles": ["a"], "add": ["b"]}), "both forms"),
    ] {
        let (st, r) = n.roles("eve", body);
        assert_eq!(
            (st, r["code"].as_str()),
            (422, Some("MODEL.INVALID_VALUE")),
            "{why}: {r}"
        );
    }
    // an administrator keeps its own role `admin`, and may hold further roles
    for body in [
        json!({"remove": ["admin"]}),
        json!({"roles": ["site.user"]}),
    ] {
        let (st, r) = n.roles("root", body);
        assert_eq!(
            (st, r["explanation"]["reason"].as_str()),
            (403, Some("own_admin_role")),
            "{r}"
        );
    }
    let (st, r) = n.roles("root", json!({"roles": ["site.user", "admin"]}));
    assert_eq!(st, 200, "{r}");
    let (st, r) = n.roles("eve", json!({"add": ["site.user"]}));
    assert_eq!(
        st, 200,
        "an administrator whose first role is another one administers: {r}"
    );
    // a principal created over the API with a set of roles
    let (st, p) = n.identity("root", "POST", "principals",
        json!({"kind": "human", "name": "fay", "role": "site.user", "roles": ["desk.agent", "site.user"]}));
    assert_eq!(st, 200, "{p}");
    assert_eq!(
        (&p["role"], &p["roles"]),
        (&json!("site.user"), &json!(["site.user", "desk.agent"])),
        "{p}"
    );
}

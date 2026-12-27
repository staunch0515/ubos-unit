//! The routes of the generated Web UI (PH-3 step 5, part 5a, DEC-122; DSN-WSP-001, -002,
//! -101, -104, -106, -107, -108, -112; FR-FLOW-054; IF-DVM-014).
//!
//! A web client that renders screens only from what the Server tells it (DSN-WSP-001)
//! needs the model, the data, the field states and the actions of a principal in one
//! answer per screen. BPA 1.0 has no UBTP request kind for view payloads, so the Server
//! exposes them as a route group of its REST facade, like the work group (`crate::work`):
//!
//! | Method and path under `/api/v1/ui/{vae}` | Answer | Input |
//! |---|---|---|
//! | `GET session` | who the caller is: `{principal, principal_kind, role?, roles?, auth_level?, vae, access, catalogue_version}` (`roles`: every role of a principal who holds several, `role` first; DEC-140 item 3) | — |
//! | `GET navigation` | the classes the caller may use, each with the ports it is permitted (`Engine::navigation`) | query `branch?` |
//! | `POST view` | a view payload (IF-DVM-014) in a mode of STD-CLS-023: of an object in the mode `view`, `edit`, `card` or `print`; of a class in the mode `create` (the form of a new object) or `list` (the fields and one page of rows) | `{class?, object?, mode?, staged?, where?, order_by?, limit?, cursor?, branch?, device?, locale?}` |
//! | `GET inbox` | the caller's tasks and the pending changes that wait for the caller's approval, with those the caller asked for (FR-FLOW-054); a subject whose port names the ports that refuse and take back its approval carries them as `instead` (DEC-135) | query `limit?` |
//! | `GET history` | the timeline of an object: its changes in commit order with who, when, what and why, and its valid-time segments (DSN-WSP-108) | query `object`, `branch?` |
//! | `POST port` | the form of a port of an object — its parameters as fields, whether it is available and why not — and, with `params`, their errors per field (DSN-WSP-104); a parameter the port names in `ui: {defaults: {…}}` starts from that value (DEC-139 item 1); the hints of PH-4 part 3d below | `{object, port, params?, branch?}` |
//! | `POST save` | creates an object of a class or updates an object from the values of its form, as one commit of the caller; a refusal names its errors per field | `{class?, object?, staged, slug?, message?, branch?}` |
//! | `POST execute` | executes a port (the `mutate` of the facade); a refusal names its errors per field; the answer carries `related`, the objects its result names that the caller may read | `{object, port, params?, branch?}` |
//! | `GET candidates` | the people a pending change that waits for the caller can be passed on to: the active human principals of the tenant whom the policy set permits `read` and `approve` on what the change asks for (PH-3 part 5c, DEC-123); or the people a parameter of a port that picks a person can name (PH-4 part 3d) | query `pending_change`, or `object`, `port` and `parameter` |
//!
//! PH-4 part 3d (DEC-138 items 8 and 10): three more presentation hints of a port, all
//! members of its `ui` that BPA 1.0 keeps as given (STD-CLS-003), read by `POST port`:
//!
//! - `ui: {defaults: {<parameter>: today}}` — a parameter of the type `date` starts from
//!   the date of the clock of the VAE (UTC);
//! - `ui: {widgets: {<parameter>: principal}}` — a parameter of the type `text` that holds
//!   a principal is edited by the widget `principal` of the catalogue: the person is
//!   picked from `GET candidates`, and a value that is not a DID is an error of the field;
//! - `ui: {result: {fields: [{name, label?, type?, widget?}]}}` — the shape of the records
//!   of the result; the form carries them as `result_fields`, with the widget of each, and
//!   a client shows a list of such records as a table with these columns.
//!
//! PH-3 part 5c (DEC-123): a port whose declaration keeps it out of generated user
//! interfaces (`ui: {hidden: true}`) is no action of a view, no entry of the navigation and
//! not a port of `POST port` and `POST execute` (`IAM.NOT_FOUND`); it stays a port of the
//! facade and of UBTP. A refusal that names fields — the details of a `fail` of a port's
//! logic (`field`, `fields`), a violated validation, whose rule reads them — is reported as
//! one error at each of those fields that the form holds ([`errors_of`]).
//!
//! Every answer carries `catalogue_version` (the widget catalogue the payloads name their
//! widgets from, DSN-WSP-002) and, added by the Server, `principals`: the names of the
//! principals the answer mentions.
//!
//! Every request runs on the VAE's actor as the principal of the caller's session, through
//! the request pipeline of the ledger group. Identity never comes from the request: a
//! body that names `principal`, `role` or another member of the context is refused
//! (STD-CTX-002).
//!
//! Authorization: every route is decided by the kernel for the principal, by the policy
//! set of the branch where grants are computed from it (`server.access = "policy"`). A view
//! needs `read` on its object, and its field states and actions reflect what the principal
//! may write and call; the rows of a list are those the principal may read; the history
//! needs `read_history`; an object the caller may not read is `IAM.NOT_FOUND`, and so is
//! the view of a class — its list, the form of a new object — of which the caller may read
//! nothing and create nothing (`Engine::class_visible`, the rule of the navigation; PH-4
//! step 4, DEC-141 item 2). The inbox
//! shows the tasks of `inbox` (none for a principal who may not read tasks) and the pending
//! changes the caller may read. A scoped credential (an API key) needs the scope `read`
//! for the group, and the scope of the port for `execute` (the facade's rule). The group
//! holds no rule of a business package: what a class, a field, a port or a role is called
//! comes from the model and the policies.

use crate::ledger::{Caller, Kind, Resource, Route};
use serde_json::{Map, Value, json};
use std::collections::{BTreeSet, HashMap};
use ubos_dvm::host::Vae;
use ubos_dvm::types::BpaError;

/// The version of the widget catalogue the payloads name their widgets from (DSN-WSP-002).
pub const CATALOGUE: &str = "1.0";

const fn route(method: &'static str, path: &'static str, op: &'static str) -> Route {
    Route {
        method,
        path,
        op,
        kind: if matches!(op.as_bytes(), b"ui.save") {
            Kind::Mutation
        } else {
            Kind::Read
        },
    }
}

/// Not a route: the operation by which `POST execute` has the refusal of a port mapped to
/// the fields of its form on the VAE's actor, where the model is ([`Ui::refusal`]).
pub const REFUSAL: Route = route("POST", "\u{0}refusal", "ui.refusal");

/// `GET candidates` on the VAE's actor: the Server gives the people of the tenant's
/// directory, the actor answers those of them who may decide ([`Ui::candidates`]).
pub const CANDIDATES: Route = route("GET", "candidates", "ui.candidates");

/// People of the directory offered at most for one reassignment or one pick.
const CANDIDATES_MAX: usize = 200;

/// Not a route: the operation by which `POST execute` has the objects the result of a
/// port names looked up on the VAE's actor, as the caller ([`Ui::named`]).
pub const RELATED: Route = route("POST", "\u{0}related", "ui.related");

/// Objects of one result that are looked up at most.
const RELATED_MAX: usize = 500;

/// The routes of the group that the actor answers; `POST execute` is the facade's `mutate`
/// after the check of the parameters (`ui.port`).
pub const ROUTES: &[Route] = &[
    route("GET", "session", "ui.session"),
    route("GET", "navigation", "ui.navigation"),
    route("POST", "view", "ui.view"),
    route("GET", "inbox", "ui.inbox"),
    route("GET", "history", "ui.history"),
    route("POST", "port", "ui.port"),
    route("POST", "save", "ui.save"),
];

/// The modes of a view payload (IF-DVM-014) are those of STD-CLS-023, with no other name
/// for any of them (PH-4 part 2b, DEC-138 item 5): of an object …
const OBJECT_MODES: &[&str] = &["view", "edit", "card", "print"];
/// … and of a class.
const CLASS_MODES: &[&str] = &["create", "list"];

/// Rows of a list page: the default and the most.
const PAGE: u64 = 50;
const PAGE_MAX: u64 = 200;

fn invalid(m: impl Into<String>) -> BpaError {
    BpaError::new("MODEL.INVALID_VALUE", m)
}

fn s<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

/// The route of a method and a path under the group, if any.
pub fn find(method: &str, path: &str) -> Option<&'static Route> {
    let path = path.trim_matches('/');
    ROUTES.iter().find(|r| r.method == method && r.path == path)
}

/// Whether an operation belongs to the group.
pub fn handles(op: &str) -> bool {
    op == REFUSAL.op || op == CANDIDATES.op || op == RELATED.op || ROUTES.iter().any(|r| r.op == op)
}

/// The input of a request: the JSON map of the body of a `POST`, completed by the query
/// parameters it does not name (`limit` is a number). A member of the execution context
/// is refused.
pub fn input_of(
    method: &str,
    query: &HashMap<String, String>,
    body: &[u8],
) -> Result<Value, BpaError> {
    let mut input = if method == "GET" || body.is_empty() {
        Map::new()
    } else {
        match serde_json::from_slice::<Value>(body) {
            Ok(Value::Object(m)) => m,
            _ => return Err(invalid("the body is the JSON map of the request")),
        }
    };
    for (k, v) in query {
        if input.contains_key(k) {
            continue;
        }
        let value = match k.as_str() {
            "limit" => v.parse::<u64>().map(Value::from).unwrap_or(json!(v)),
            _ => json!(v),
        };
        input.insert(k.clone(), value);
    }
    if let Some(k) = crate::ledger::CONTEXT_MEMBERS
        .iter()
        .find(|k| input.contains_key(**k))
    {
        return Err(BpaError::with_details(
            "LOGIC.PARAMETER_FORBIDDEN",
            json!({"parameter": k,
                "message": "the execution context comes from the session, not from the request"}),
        ));
    }
    Ok(Value::Object(input))
}

/// Run one request of the group on the VAE's actor: `{op, input, who, access}`. Returns
/// `{answer, replayed: false}` like the ledger group.
pub(crate) fn call(vae: &mut Vae, request: &Value) -> Result<Value, BpaError> {
    let op = s(request, "op").unwrap_or_default();
    if !handles(op) {
        return Err(BpaError::new("IAM.NOT_FOUND", "unknown operation"));
    }
    let input = match request.get("input") {
        Some(Value::Object(m)) => Value::Object(m.clone()),
        _ => json!({}),
    };
    let caller = Caller::of(vae, &request["who"]);
    if let Some(g) = &caller.grants
        && !g.iter().any(|x| x == "read")
    {
        return Err(BpaError::with_details(
            "IAM.DENIED",
            json!({"permission": "read", "reason": "not_granted"}),
        ));
    }
    let branch = s(&input, "branch").unwrap_or("main").to_string();
    // the clock is read by the first kernel call
    vae.call("branch_info", &json!({"branch": branch}))?;
    let ui = Ui {
        caller: &caller,
        branch: &branch,
    };
    let mut answer = match op {
        "ui.session" => ui.session(vae),
        "ui.navigation" => ui.navigation(vae),
        "ui.view" => ui.view(vae, &input),
        "ui.inbox" => ui.inbox(vae, &input),
        "ui.history" => ui.history(vae, &input),
        "ui.save" => ui.save(vae, &input),
        "ui.refusal" => Ok(ui.refusal(vae, &input)),
        "ui.candidates" => ui.candidates(vae, &input),
        "ui.related" => ui.named(vae, &input),
        _ => ui.port(vae, &input),
    }?;
    answer["catalogue_version"] = json!(CATALOGUE);
    Ok(json!({"answer": answer, "replayed": false}))
}

/// A request of the group: who asks, on which branch.
struct Ui<'a> {
    caller: &'a Caller,
    branch: &'a str,
}

impl Ui<'_> {
    /// A kernel input on the branch as the caller.
    fn as_caller(&self, mut input: Value) -> Value {
        input["branch"] = json!(self.branch);
        self.caller.onto(&mut input);
        input
    }

    fn session(&self, vae: &mut Vae) -> Result<Value, BpaError> {
        let mut out = json!({"vae": vae.engine_mut().store.authority()});
        self.caller.onto(&mut out);
        out["access"] = json!(if vae.engine_mut().authz.policy_access {
            "policy"
        } else {
            "open"
        });
        Ok(out)
    }

    fn navigation(&self, vae: &mut Vae) -> Result<Value, BpaError> {
        let i = self.as_caller(json!({}));
        vae.engine_mut().navigation(&i)
    }

    /// The object a request names: its identifier, or a URI resolved on the branch.
    fn object(&self, vae: &mut Vae, input: &Value) -> Result<Option<String>, BpaError> {
        let Some(name) = s(input, "object").filter(|o| !o.is_empty()) else {
            return Ok(None);
        };
        if !name.starts_with("ubos://") {
            return Ok(Some(name.to_string()));
        }
        let r = vae
            .engine_mut()
            .related(&self.as_caller(json!({"objects": [name]})))?;
        match s(&r["items"][name], "object_id") {
            Some(o) => Ok(Some(o.to_string())),
            None => Err(BpaError::new("IAM.NOT_FOUND", "unknown object")),
        }
    }

    /// The kernel's view payload (IF-DVM-014) with what a renderer shows beside the
    /// fields: the label of the class, the title of the object, the objects its values
    /// name, and the errors of staged edits per field.
    fn payload(
        &self,
        vae: &mut Vae,
        input: &Value,
        object: Option<&str>,
        mode: &str,
    ) -> Result<Value, BpaError> {
        let mut i = self.as_caller(json!({ "mode": mode }));
        match object {
            Some(o) => i["object_id"] = json!(o),
            None => i["class"] = input["class"].clone(),
        }
        for k in ["staged", "device", "locale"] {
            if let Some(v) = input.get(k).filter(|v| !v.is_null()) {
                i[k] = v.clone();
            }
        }
        let mut p = vae.call("view", &i)?;
        let class = s(&p, "class").unwrap_or_default().to_string();
        let (label, description) = class_text(vae, &class);
        p["label"] = json!(label);
        if let Some(d) = description {
            p["description"] = json!(d);
        }
        if let Some(o) = object {
            let r = vae
                .engine_mut()
                .related(&self.as_caller(json!({"objects": [o]})))?;
            for k in ["title", "slug"] {
                if let Some(v) = r["items"][o].get(k) {
                    p[k] = v.clone();
                }
            }
        }
        // what an action bar shows of each port (DSN-WSP-107): its description, whether
        // its form has parameters, and whether it can be called — a port whose decision
        // requires an approval can: the call is stored as a pending change
        if let Some(actions) = p["actions"].as_array().cloned() {
            let ports = vae.engine_mut().registry.class(&class)?.ports.clone();
            let actions: Vec<Value> = actions
                .into_iter()
                .map(|mut a| {
                    let decl = s(&a, "port").and_then(|n| ports.get(n)).map(|x| &x.decl);
                    let approval = a["decision"] == json!("require");
                    a["callable"] = json!(a["available"] == json!(true) || approval);
                    if approval {
                        a["requires_approval"] = json!(true);
                    }
                    a["params"] = json!(
                        decl.and_then(|d| d["params"].as_array())
                            .map_or(0, Vec::len)
                    );
                    if let Some(d) = decl
                        .and_then(|d| d.get("description"))
                        .filter(|d| !d.is_null())
                    {
                        a["description"] = d.clone();
                    }
                    a
                })
                .collect();
            p["actions"] = json!(actions);
        }
        let named = named_objects(&p["fields"], &p["data"]);
        if !named.is_empty() {
            let r = vae
                .engine_mut()
                .related(&self.as_caller(json!({ "objects": named })))?;
            p["related"] = r["items"].clone();
        }
        if input.get("staged").is_some_and(|v| !v.is_null()) {
            let mut errors = check_values(&p["fields"], &p["data"], true);
            // the kernel reports one model error at a time; the checks above name every
            // field, so a kernel violation is added when it says something else
            let engine = vae.engine_mut();
            for v in p["violations"].as_array().into_iter().flatten() {
                for e in errors_of(v, &p["fields"], &|x| engine.refusal_fields(&class, x)) {
                    let known = errors.iter().any(|x| {
                        x["field"] == e["field"]
                            && !e["field"].is_null()
                            && (x["code"] == e["code"] || x["message"] == e["message"])
                    });
                    if !known {
                        errors.push(e);
                    }
                }
            }
            p["errors"] = json!(errors);
        }
        Ok(p)
    }

    fn view(&self, vae: &mut Vae, input: &Value) -> Result<Value, BpaError> {
        let object = self.object(vae, input)?;
        let mode = s(input, "mode").unwrap_or(if object.is_some() { "view" } else { "list" });
        let modes = if object.is_some() {
            OBJECT_MODES
        } else {
            CLASS_MODES
        };
        if !modes.contains(&mode) {
            return Err(invalid(if object.is_some() {
                "the mode of an object is view, edit, card or print"
            } else {
                "the mode of a class is create or list"
            }));
        }
        // the model of a class is answered to who may use the class (DEC-141 item 2,
        // finding X-2): a class of which the caller may read nothing and create nothing
        // is answered like a class that does not exist — as the navigation leaves it out
        if object.is_none()
            && let Some(class) = s(input, "class")
            && !vae
                .engine_mut()
                .class_visible(&self.as_caller(json!({})), class)?
        {
            return Err(BpaError::new("IAM.NOT_FOUND", "unknown class"));
        }
        if object.is_some() || mode != "list" {
            if object.is_none() && s(input, "class").is_none() {
                return Err(invalid("a view names an object or a class"));
            }
            return self.payload(vae, input, object.as_deref(), mode);
        }
        // the list of a class: the fields of its list view and one page of the rows the
        // caller may read, each row through the view of its object (field visibility,
        // masks and lenses apply to a row as to a detail page)
        let class = s(input, "class")
            .ok_or_else(|| invalid("a list names a class"))?
            .to_string();
        let mut out = self.payload(vae, &json!({ "class": class }), None, "list")?;
        let limit = input
            .get("limit")
            .and_then(Value::as_u64)
            .unwrap_or(PAGE)
            .clamp(1, PAGE_MAX);
        let mut q = self.as_caller(json!({"from": class, "limit": limit}));
        for k in ["where", "order_by", "cursor"] {
            if let Some(v) = input.get(k).filter(|v| !v.is_null()) {
                q[k] = v.clone();
            }
        }
        let r = vae.call("query", &q)?;
        let mut rows = Vec::new();
        let mut named = BTreeSet::new();
        for oid in r["objects"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            let i = self.as_caller(json!({"object_id": oid, "mode": "list"}));
            let p = match vae.call("view", &i) {
                Ok(p) => p,
                // not visible any more: the row is left out
                Err(e) if e.code == "IAM.NOT_FOUND" => continue,
                Err(e) => return Err(e),
            };
            named.extend(named_objects(&p["fields"], &p["data"]));
            named.insert(oid.to_string());
            let mut row = json!({"object_id": oid, "class": p["class"], "data": p["data"],
                "version_hash": p["version_hash"]});
            if let Some(st) = p.get("state") {
                row["state"] = st.clone();
            }
            rows.push(row);
        }
        let related = vae
            .engine_mut()
            .related(&self.as_caller(json!({ "objects": named })))?;
        for row in &mut rows {
            let oid = row["object_id"].as_str().unwrap_or_default().to_string();
            for k in ["title", "slug"] {
                if let Some(v) = related["items"][&oid].get(k) {
                    row[k] = v.clone();
                }
            }
        }
        out["rows"] = json!(rows);
        out["related"] = related["items"].clone();
        if let Some(c) = r.get("cursor").filter(|c| !c.is_null()) {
            out["cursor"] = c.clone();
        }
        // the payload hash of the class view does not cover the rows
        if let Some(m) = out.as_object_mut() {
            m.remove("payload_hash");
            m.remove("data");
            m.remove("actions");
        }
        Ok(out)
    }

    /// The card of an object for a list of work: its view in the mode `card`, or nothing
    /// when the caller may not read it.
    fn card(&self, vae: &mut Vae, oid: &str) -> Option<Value> {
        let p = self.payload(vae, &json!({}), Some(oid), "card").ok()?;
        let mut card = json!({});
        for k in [
            "object_id",
            "class",
            "label",
            "title",
            "slug",
            "state",
            "fields",
            "data",
            "related",
        ] {
            if let Some(v) = p.get(k) {
                card[k] = v.clone();
            }
        }
        Some(card)
    }

    fn inbox(&self, vae: &mut Vae, input: &Value) -> Result<Value, BpaError> {
        let me = self.caller.principal.as_str();
        // the tasks (FR-FLOW-054): none for a principal who may not read tasks
        let mut i = json!({});
        self.caller.onto(&mut i);
        if let Some(n) = input.get("limit").filter(|v| v.is_u64()) {
            i["limit"] = n.clone();
        }
        let tasks = match vae.engine_mut().ensure_work_classes() {
            Ok(()) => match vae.call("inbox", &i) {
                Ok(r) => r,
                Err(e) if e.code.starts_with("IAM.") => json!({"items": [], "counts": {}}),
                Err(e) => return Err(e),
            },
            Err(_) => json!({"items": [], "counts": {}}),
        };
        // the pending changes (STD-TXN-060): those that wait for the caller's approval and
        // those the caller asked for
        let listed = vae.call("pending_changes", &json!({"state": "pending"}))?;
        let mut approvals = Vec::new();
        let mut requested = Vec::new();
        for view in listed["items"].as_array().into_iter().flatten() {
            let mine = s(view, "initiator") == Some(me);
            let waits = self.waits(vae, view);
            if !waits && !mine {
                continue;
            }
            let requirements: Vec<&Value> = view["requirements"]
                .as_array()
                .into_iter()
                .flatten()
                .collect();
            let mut item = json!({});
            for k in [
                "pending_change_id",
                "state",
                "target_branch",
                "initiator",
                "requested_at",
                "expires_at",
                "approvals",
                "reassignments",
            ] {
                if let Some(v) = view.get(k).filter(|v| !v.is_null()) {
                    item[k] = v.clone();
                }
            }
            let mut subjects = Vec::new();
            for q in &requirements {
                let mut subject = json!({});
                for k in ["step", "port", "count", "principals", "roles"] {
                    if let Some(v) = q.get(k).filter(|v| !v.is_null()) {
                        subject[k] = v.clone();
                    }
                }
                if let Some(oid) = s(q, "object_id") {
                    subject["object_id"] = json!(oid);
                    if let Some(card) = self.card(vae, oid) {
                        if let (Some(class), Some(port)) = (s(&card, "class"), s(q, "port")) {
                            subject["port_label"] = json!(port_text(vae, class, port).0);
                            // DEC-135: the refusal and the withdrawal of this approval
                            // are ports of an object, where the declaration says so
                            if let Some(instead) = self.instead(vae, class, port, oid) {
                                subject["instead"] = instead;
                            }
                        }
                        subject["card"] = card;
                    }
                }
                subjects.push(subject);
            }
            item["subjects"] = json!(subjects);
            // the approver a requirement names may pass the place on (IF-NOD-079)
            if waits && names(view, me) {
                item["reassignable"] = json!(true);
            }
            if waits {
                approvals.push(item);
            } else {
                requested.push(item);
            }
        }
        let counts = json!({"tasks": tasks["items"].as_array().map_or(0, Vec::len),
            "approvals": approvals.len(), "requested": requested.len(),
            "overdue": tasks["counts"]["overdue"].as_u64().unwrap_or(0)});
        Ok(
            json!({"principal": me, "tasks": tasks["items"], "approvals": approvals,
            "requested": requested, "counts": counts}),
        )
    }

    /// What a person uses in place of the rejection and the withdrawal of a pending change
    /// of a port (DEC-135, IF-NOD-073). The declaration of the port may carry the hint
    /// `ui: {approval: {object?, reject?, withdraw?}}`: the approval the port asks for is
    /// refused by the port `reject` and taken back by the port `withdraw` of the object
    /// the field `object` of the target names (of the target itself without `object`).
    /// The rejection and the withdrawal of the pending change leave the objects as they
    /// are (STD-TXN-060), so a package whose objects follow the decision names the ports
    /// that end them. The answer is `{reject?, withdraw?}`, each `{object_id, port, label,
    /// title?, available, params}` as `POST port` reports the port to the caller; a port
    /// the caller cannot see is left out. `None` without the hint.
    fn instead(&self, vae: &mut Vae, class: &str, port: &str, oid: &str) -> Option<Value> {
        let decl = vae
            .engine_mut()
            .registry
            .class(class)
            .ok()?
            .ports
            .get(port)
            .map(|p| p.decl.clone())?;
        let hint = decl["ui"]["approval"].as_object()?.clone();
        let target = match hint.get("object").and_then(Value::as_str) {
            Some(field) => self
                .payload(vae, &json!({}), Some(oid), "view")
                .ok()
                .and_then(|p| s(&p["data"], field).map(str::to_string)),
            None => Some(oid.to_string()),
        };
        let mut out = json!({});
        for action in ["reject", "withdraw"] {
            let (Some(name), Some(target)) = (hint.get(action).and_then(Value::as_str), &target)
            else {
                continue;
            };
            let Ok(form) = self.port(vae, &json!({"object": target, "port": name})) else {
                continue;
            };
            let mut item = json!({"object_id": form["object_id"], "port": name,
                "label": form["port_label"], "available": form["available"],
                "params": form["fields"].as_array().map_or(0, Vec::len)});
            if let Some(t) = form.get("title") {
                item["title"] = t.clone();
            }
            out[action] = item;
        }
        Some(out)
    }

    /// Whether a pending change waits for the caller's approval: the caller did not ask
    /// for it and has not decided it, and a requirement names the caller — or names no
    /// principal, which admits whoever the policies let approve.
    fn waits(&self, vae: &mut Vae, view: &Value) -> bool {
        let me = self.caller.principal.as_str();
        if s(view, "initiator") == Some(me) {
            return false;
        }
        let decided = view["approvals"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|a| s(a, "approver") == Some(me));
        if decided {
            return false;
        }
        let requirements: Vec<&Value> = view["requirements"]
            .as_array()
            .into_iter()
            .flatten()
            .collect();
        let named = requirements.iter().any(|q| {
            q["principals"]
                .as_array()
                .is_some_and(|p| p.iter().any(|x| x.as_str() == Some(me)))
        });
        named
            || (requirements
                .iter()
                .any(|q| q["principals"].as_array().is_none_or(Vec::is_empty))
                && self.may(vae, view, "approve"))
    }

    /// Whether the caller may act on a pending change: on every object its requirements
    /// name, else on its target branch.
    fn may(&self, vae: &mut Vae, view: &Value, action: &str) -> bool {
        let branch = s(view, "target_branch").unwrap_or("main").to_string();
        let objects: Vec<String> = view["requirements"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|q| s(q, "object_id").map(str::to_string))
            .collect();
        if objects.is_empty() {
            return self
                .caller
                .permit(vae, &branch, action, &Resource::Branch)
                .is_ok();
        }
        objects.into_iter().all(|o| {
            self.caller
                .permit(vae, &branch, action, &Resource::Object(o))
                .is_ok()
        })
    }

    fn history(&self, vae: &mut Vae, input: &Value) -> Result<Value, BpaError> {
        let oid = self
            .object(vae, input)?
            .ok_or_else(|| invalid("history names an object"))?;
        let trail = vae.call("audit", &self.as_caller(json!({ "object_id": oid })))?;
        // the fields the caller sees in the object today: a change of a hidden field is
        // not shown, and of a masked field only that it changed
        let view = vae.call(
            "view",
            &self.as_caller(json!({"object_id": oid, "mode": "view"})),
        )?;
        let visible: HashMap<&str, &Value> = view["fields"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|f| s(f, "name").map(|n| (n, f)))
            .collect();
        let mut items = Vec::new();
        for r in trail["items"].as_array().into_iter().flatten() {
            let mut item = json!({"at": r["when"]["tx_time"], "commit_id": r["when"]["commit_id"],
                "by": r["who"]["principal"], "op": r["what"]["op"]});
            let mut changes = Vec::new();
            for ch in r["what"]["fields"].as_array().into_iter().flatten() {
                let path = s(ch, "path").unwrap_or_default();
                let name = path
                    .trim_start_matches('/')
                    .split('/')
                    .next()
                    .unwrap_or_default();
                let Some(f) = visible.get(name) else { continue };
                let mut c = json!({"field": name, "label": f["label"], "path": path,
                    "type": f["type"], "widget": f["widget"]});
                if f.get("masked").is_none() {
                    for k in ["old", "new"] {
                        if let Some(v) = ch.get(k) {
                            c[k] = v.clone();
                        }
                    }
                }
                changes.push(c);
            }
            if !changes.is_empty() {
                item["changes"] = json!(changes);
            }
            // who approved the pending change the commit applied (STD-LGS-043)
            let decisions: Vec<Value> = r["why"]["approvals"]
                .as_array()
                .into_iter()
                .flatten()
                .flat_map(|a| a["decisions"].as_array().cloned().unwrap_or_default())
                .map(|d| json!({"approver": d["approver"], "decision": d["decision"], "at": d["at"]}))
                .collect();
            if !decisions.is_empty() {
                item["approvals"] = json!(decisions);
            }
            let pairs: [(&str, &Value); 6] = [
                ("on_behalf_of", &r["who"]["on_behalf_of"]),
                ("state", &r["what"]["state"]),
                ("valid", &r["when"]["valid"]),
                ("message", &r["why"]["message"]),
                ("reason", &r["why"]["reason"]),
                ("channel", &r["how"]["channel"]),
            ];
            for (k, v) in pairs {
                if !v.is_null() {
                    item[k] = v.clone();
                }
            }
            items.push(item);
        }
        let related = vae
            .engine_mut()
            .related(&self.as_caller(json!({"objects": [oid]})))?;
        let mut out = json!({"object_id": oid, "items": items});
        for k in ["class", "label", "title", "slug", "state"] {
            if let Some(v) = related["items"][&oid].get(k) {
                out[k] = v.clone();
            }
        }
        // the valid-time segments of the object (FR-UX-051)
        let range = self.as_caller(json!({"object_id": oid, "from": "0001-01-01"}));
        if let Ok(r) = vae.call("read_range", &range) {
            let segments: Vec<Value> = r["segments"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|x| {
                    let mut seg = json!({});
                    for k in ["from", "to", "valid", "version_hash", "state"] {
                        if let Some(v) = x.get(k).filter(|v| !v.is_null()) {
                            seg[k] = v.clone();
                        }
                    }
                    seg
                })
                .collect();
            out["segments"] = json!(segments);
        }
        if let Some(c) = trail.get("cursor").filter(|c| !c.is_null()) {
            out["cursor"] = c.clone();
        }
        Ok(out)
    }

    /// `POST save`: the staged values of a form as one commit of the caller — a new object
    /// of a class, or the update of an object on the version the form was read at. The
    /// values are checked as the form checks them (`errors`); a value for a field the
    /// caller does not see or may not write is refused. The update keeps the stored
    /// values of the fields the form does not show. Returns `{saved, object_id, class}`,
    /// or `{saved: false, errors}` and nothing is written.
    fn save(&self, vae: &mut Vae, input: &Value) -> Result<Value, BpaError> {
        let object = self.object(vae, input)?;
        let Some(staged) = input.get("staged").and_then(Value::as_object) else {
            return Err(invalid("staged is the JSON map of the values of the form"));
        };
        if object.is_none() && s(input, "class").is_none() {
            return Err(invalid("a form names an object or a class"));
        }
        let mode = if object.is_some() { "edit" } else { "create" };
        let p = self.payload(vae, input, object.as_deref(), mode)?;
        let class = s(&p, "class").unwrap_or_default().to_string();
        let mut errors = p["errors"].as_array().cloned().unwrap_or_default();
        for k in staged.keys() {
            let field = p["fields"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|f| s(f, "name") == Some(k.as_str()));
            let message = match field {
                None => format!("{k} is not a field of the form"),
                Some(f) if f["read_only"] == json!(true) => {
                    format!("{} cannot be changed", s(f, "label").unwrap_or(k))
                }
                Some(_) => continue,
            };
            errors.push(json!({"field": k, "code": "MODEL.CONSTRAINT_VIOLATED",
                "severity": "error", "message": message}));
        }
        if errors.iter().any(|e| e["severity"] != json!("warning")) {
            return Ok(json!({"saved": false, "class": class, "errors": errors}));
        }
        let (oid, change) = match &object {
            Some(oid) => {
                let stored = vae.call("read", &self.as_caller(json!({ "object_id": oid })))?;
                let mut body = stored["body"].as_object().cloned().unwrap_or_default();
                for (k, v) in staged {
                    if v.is_null() {
                        body.remove(k);
                    } else {
                        body.insert(k.clone(), v.clone());
                    }
                }
                let base = input
                    .get("base")
                    .filter(|b| b.is_string())
                    .unwrap_or(&stored["version_hash"]);
                (
                    oid.clone(),
                    json!({"op": "update", "object_id": oid, "class": class, "base": base, "body": body}),
                )
            }
            None => {
                let oid = crate::uuid()?;
                let body: Map<String, Value> = staged
                    .iter()
                    .filter(|(_, v)| !v.is_null())
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();
                // the name of the object in its URI: the one the request gives, else the
                // value of the key of its class, else its identifier
                let keyed = key_slug(&vae.engine_mut().registry, &class, &body);
                let slug = s(input, "slug")
                    .filter(|x| !x.is_empty())
                    .or(keyed.as_deref())
                    .unwrap_or(&oid);
                (
                    oid.clone(),
                    json!({"op": "create", "object_id": oid, "class": class, "slug": slug, "body": body}),
                )
            }
        };
        let mut commit = self.as_caller(json!({"changes": [change]}));
        commit["process"] = self.caller.process(vae, input, "save");
        let done = match vae.call("commit", &commit) {
            Ok(d) => d,
            // the refusal of the commit, at the fields it names
            Err(e) if !e.code.starts_with("NOD.") => {
                let refused = json!({"code": e.code, "message": e.message, "details": e.details});
                let engine = vae.engine_mut();
                let errors = errors_of(&refused, &p["fields"], &|x| {
                    engine.refusal_fields(&class, x)
                });
                return Ok(
                    json!({"saved": false, "class": class, "refused": refused, "errors": errors}),
                );
            }
            Err(e) => return Err(e),
        };
        Ok(json!({"saved": true, "object_id": oid, "class": class, "commits": done["commits"]}))
    }

    fn port(&self, vae: &mut Vae, input: &Value) -> Result<Value, BpaError> {
        let oid = self
            .object(vae, input)?
            .ok_or_else(|| invalid("a port is called on an object"))?;
        let name = s(input, "port")
            .ok_or_else(|| invalid("the request names a port"))?
            .to_string();
        // the view decides whether the caller may read the object and what is available
        let view = self.payload(vae, &json!({}), Some(&oid), "view")?;
        let class = s(&view, "class").unwrap_or_default().to_string();
        let decl = vae
            .engine_mut()
            .registry
            .class(&class)?
            .ports
            .get(&name)
            .map(|p| p.decl.clone())
            // a port kept out of generated user interfaces is not a port of this group
            .filter(|d| !ubos_dvm::views::port_hidden(d))
            .ok_or_else(|| BpaError::new("IAM.NOT_FOUND", "unknown port"))?;
        let action = view["actions"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|a| s(a, "name") == Some(name.as_str()) || s(a, "port") == Some(name.as_str()))
            .cloned();
        // the widget the port names for a parameter (`ui.widgets`), where the catalogue
        // has it for the type of the parameter
        let hints = &decl["ui"];
        let fields: Vec<Value> = decl["params"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|d| {
                let mut f = param_field(d);
                let named = s(&f, "name").and_then(|n| s(&hints["widgets"], n));
                if let Some(w) = named.and_then(|w| hinted(s(&f, "type").unwrap_or("json"), w)) {
                    f["widget"] = json!(w);
                }
                f
            })
            .collect();
        // the shape of the records of the result (`ui.result.fields`)
        let result_fields: Vec<Value> = hints["result"]["fields"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|d| s(d, "name").is_some())
            .map(|d| {
                let mut f = param_field(d);
                f["read_only"] = json!(true);
                if let Some(w) = s(d, "widget") {
                    f["widget"] = json!(w);
                }
                f
            })
            .collect();
        let (label, description) = port_text(vae, &class, &name);
        let (class_label, _) = class_text(vae, &class);
        let related = vae
            .engine_mut()
            .related(&self.as_caller(json!({"objects": [oid]})))?;
        let mut out = json!({"object_id": oid, "class": class, "label": class_label,
            "port": name, "port_label": label,
            "kind": decl.get("kind").cloned().unwrap_or_else(|| json!("command")),
            "fields": fields,
            "available": action.as_ref().is_some_and(|a| a["callable"] == json!(true))});
        if let Some(d) = description {
            out["description"] = json!(d);
        }
        if !result_fields.is_empty() {
            out["result_fields"] = json!(result_fields);
        }
        if let Some(t) = related["items"][&oid].get("title") {
            out["title"] = t.clone();
        }
        if let Some(a) = &action {
            for k in ["reason", "guards", "decision", "requires_approval"] {
                if let Some(v) = a.get(k).filter(|v| !v.is_null()) {
                    out[k] = v.clone();
                }
            }
        }
        if let Some(params) = input.get("params").filter(|v| !v.is_null()) {
            if !params.is_object() {
                return Err(invalid("params is the JSON map of the port's parameters"));
            }
            out["errors"] = json!(check_values(&out["fields"], params, false));
        }
        // the starting values the port names for its form (`ui.defaults`, DEC-139 item
        // 1): a parameter that declares no default starts from the value named there.
        // They are given after the check above: only a declared default stands for a
        // value that was not sent
        // PH-4 part 3d: the word `today` named for a parameter of the type `date` is the
        // date of the clock of the VAE (UTC) — no date is written `today`
        if let Some(defaults) = decl["ui"]["defaults"].as_object() {
            let today = vae.engine_mut().now.get(..10).map(str::to_string);
            for f in out["fields"].as_array_mut().into_iter().flatten() {
                let named = s(f, "name").and_then(|n| defaults.get(n));
                if let Some(v) = named.filter(|v| !v.is_null())
                    && f.get("default").is_none()
                {
                    f["default"] = match (s(f, "type"), v.as_str(), &today) {
                        (Some("date"), Some("today"), Some(day)) => json!(day),
                        _ => v.clone(),
                    };
                }
            }
        }
        Ok(out)
    }

    /// `GET candidates` (IF-NOD-079): the people a pending change that waits for the
    /// caller can be passed on to — those of `people` (the active human principals of the
    /// tenant's directory, `{principal, principal_kind, role?, name}`, given by the Server)
    /// whom the policy set permits `read` and `approve` on what the pending change asks for, without
    /// the caller and the initiator of the change. A pending change that does not wait
    /// for the caller is `IAM.NOT_FOUND`.
    fn candidates(&self, vae: &mut Vae, input: &Value) -> Result<Value, BpaError> {
        if s(input, "pending_change").is_none() && s(input, "parameter").is_some() {
            return self.pickable(vae, input);
        }
        let id = s(input, "pending_change").ok_or_else(|| {
            invalid("candidates names a pending change, or an object, a port and a parameter")
        })?;
        let view = vae.call("pending_change", &json!({"pending_change_id": id}))?;
        let me = self.caller.principal.as_str();
        // the kernel lets a named approver who has not decided pass the place on, to a
        // principal who is neither a maker nor has decided
        if s(&view, "state") != Some("pending") || !self.waits(vae, &view) || !names(&view, me) {
            return Err(BpaError::new("IAM.NOT_FOUND", "unknown pending change"));
        }
        let out = |did: &str| {
            let listed = |member: &str, key: Option<&str>| {
                view[member].as_array().into_iter().flatten().any(|x| {
                    key.map_or(x.as_str(), |k| s(x, k)) == Some(did)
                        || key.is_some() && s(x, "on_behalf_of") == Some(did)
                })
            };
            s(&view, "initiator") == Some(did)
                || listed("makers", None)
                || listed("approvals", Some("approver"))
        };
        let mut items = Vec::new();
        for p in input["people"].as_array().into_iter().flatten() {
            let Some(did) = s(p, "principal") else {
                continue;
            };
            if did == me || out(did) {
                continue;
            }
            let other = Caller::of(vae, p);
            let as_other = Ui {
                caller: &other,
                branch: self.branch,
            };
            // who decides must see what is decided
            if as_other.may(vae, &view, "read") && as_other.may(vae, &view, "approve") {
                items.push(json!({"principal": did, "name": p["name"]}));
            }
            if items.len() == CANDIDATES_MAX {
                break;
            }
        }
        Ok(json!({"pending_change_id": id, "items": items}))
    }

    /// `GET candidates` for a parameter (PH-4 part 3d, DEC-138 item 8): the people a
    /// parameter that picks a person can name — those of `people` (the active human
    /// principals of the tenant's directory in the order of their names) whom the policy
    /// set permits to `read` the object of the port, at most [`CANDIDATES_MAX`].
    /// Only who may fill in the form learns the names: the port is one the caller sees on
    /// the object and is permitted, and the parameter is one its form edits by the widget
    /// `principal`; everything else is `IAM.NOT_FOUND`.
    fn pickable(&self, vae: &mut Vae, input: &Value) -> Result<Value, BpaError> {
        let parameter = s(input, "parameter").unwrap_or_default();
        let form = self.port(
            vae,
            &json!({"object": input["object"], "port": input["port"]}),
        )?;
        let picks = form["fields"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|f| s(f, "name") == Some(parameter) && s(f, "widget") == Some("principal"));
        let permitted = form["available"] == json!(true)
            || form
                .get("reason")
                .is_some_and(|r| *r != json!("permission"));
        if !picks || !permitted {
            return Err(BpaError::new("IAM.NOT_FOUND", "unknown parameter"));
        }
        // who is named on an object must see it
        let oid = s(&form, "object_id").unwrap_or_default().to_string();
        let mut items = Vec::new();
        for p in input["people"].as_array().into_iter().flatten() {
            if s(p, "principal").is_none() {
                continue;
            }
            let other = Caller::of(vae, p);
            if other
                .permit(vae, self.branch, "read", &Resource::Object(oid.clone()))
                .is_ok()
            {
                items.push(json!({"principal": p["principal"], "name": p["name"]}));
            }
            if items.len() == CANDIDATES_MAX {
                break;
            }
        }
        Ok(json!({"object_id": form["object_id"], "port": form["port"],
            "parameter": parameter, "items": items}))
    }

    /// `{values}` → `{items}`: the objects the values name — a text that is an object
    /// identifier or an address, anywhere in them — as far as the caller may read them
    /// (`related` of the kernel); at most [`RELATED_MAX`] are looked up.
    fn named(&self, vae: &mut Vae, input: &Value) -> Result<Value, BpaError> {
        fn collect(v: &Value, out: &mut BTreeSet<String>) {
            match v {
                Value::String(t)
                    if (t.starts_with("ubos://") || is_uuid(t)) && out.len() < RELATED_MAX =>
                {
                    out.insert(t.clone());
                }
                Value::Array(a) => a.iter().for_each(|x| collect(x, out)),
                Value::Object(m) => m.values().for_each(|x| collect(x, out)),
                _ => {}
            }
        }
        let mut objects = BTreeSet::new();
        collect(&input["values"], &mut objects);
        if objects.is_empty() {
            return Ok(json!({"items": {}}));
        }
        let r = vae
            .engine_mut()
            .related(&self.as_caller(json!({ "objects": objects })))?;
        Ok(json!({"items": r["items"]}))
    }

    /// `{class, refusal, fields}` → `{errors}`: the refusal of a port — the body of its
    /// error — as the errors of the form with those `fields` ([`errors_of`]).
    fn refusal(&self, vae: &mut Vae, input: &Value) -> Value {
        let class = s(input, "class").unwrap_or_default();
        let engine = vae.engine_mut();
        let errors = errors_of(&input["refusal"], &input["fields"], &|x| {
            engine.refusal_fields(class, x)
        });
        json!({ "errors": errors })
    }
}

/// Whether a requirement of a pending change names the principal.
fn names(view: &Value, principal: &str) -> bool {
    view["requirements"].as_array().is_some_and(|r| {
        r.iter().any(|q| {
            q["principals"]
                .as_array()
                .is_some_and(|p| p.iter().any(|x| x.as_str() == Some(principal)))
        })
    })
}

/// The label and the description of a class, from its declaration.
fn class_text(vae: &mut Vae, class: &str) -> (String, Option<String>) {
    let reg = &vae.engine_mut().registry;
    let decl = reg.decl(class).ok();
    (
        decl.and_then(|d| s(d, "label"))
            .unwrap_or(class)
            .to_string(),
        decl.and_then(|d| s(d, "description")).map(str::to_string),
    )
}

/// The label and the description of a port, from its declaration.
fn port_text(vae: &mut Vae, class: &str, port: &str) -> (String, Option<String>) {
    let reg = &vae.engine_mut().registry;
    let decl = reg
        .class(class)
        .ok()
        .and_then(|c| c.ports.get(port))
        .map(|p| &p.decl);
    (
        decl.map_or_else(
            || port.to_string(),
            |d| ubos_dvm::views::port_label(d, port),
        ),
        decl.and_then(|d| s(d, "description")).map(str::to_string),
    )
}

/// The widget of a parameter or field type in the catalogue (the kernel's rule for the
/// fields of a generated view, FR-UX-012).
fn widget(t: &str) -> &'static str {
    match t {
        "text" => "text",
        "integer" => "number",
        "decimal" => "decimal",
        "money" => "money",
        "boolean" => "checkbox",
        "enum" => "enum",
        "date" => "date",
        "instant" => "instant",
        "reference" => "reference",
        "list" => "list",
        _ => "json",
    }
}

/// The widget a port may name for a parameter of a type (`ui.widgets`, PH-4 part 3d): one
/// of the catalogue that edits values of that type. A name that is none is not taken, and
/// the parameter keeps the widget of its type.
fn hinted(t: &str, name: &str) -> Option<&'static str> {
    match (t, name) {
        ("text", "principal") => Some("principal"),
        _ => None,
    }
}

/// A parameter of a port as a field of its form.
fn param_field(decl: &Value) -> Value {
    let name = s(decl, "name").unwrap_or_default();
    let t = s(decl, "type").unwrap_or("json");
    let mut f = json!({"name": name, "type": t,
        "label": decl.get("label").cloned().unwrap_or_else(|| json!(name)),
        "required": decl.get("required") == Some(&json!(true)), "read_only": false,
        "widget": widget(t)});
    for k in ["description", "constraints", "default", "relationship"] {
        if let Some(v) = decl.get(k).filter(|v| !v.is_null()) {
            f[k] = v.clone();
        }
    }
    f
}

/// The values of a payload that name objects: references, and texts that hold an object
/// identifier.
fn named_objects(fields: &Value, data: &Value) -> Vec<String> {
    let mut out = BTreeSet::new();
    let mut add = |v: &Value| {
        if let Some(t) = v.as_str()
            && (t.starts_with("ubos://") || is_uuid(t))
        {
            out.insert(t.to_string());
        }
    };
    for f in fields.as_array().into_iter().flatten() {
        let Some(v) = s(f, "name").and_then(|n| data.get(n)) else {
            continue;
        };
        match (s(f, "type"), v) {
            (Some("reference" | "text"), Value::String(_)) => add(v),
            (Some("list"), Value::Array(items)) => items.iter().for_each(&mut add),
            _ => {}
        }
    }
    out.into_iter().collect()
}

fn is_uuid(t: &str) -> bool {
    t.len() == 36
        && t.char_indices().all(|(i, c)| match i {
            8 | 13 | 18 | 23 => c == '-',
            _ => c.is_ascii_hexdigit(),
        })
}

fn is_date(t: &str) -> bool {
    let b = t.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, c)| matches!(i, 4 | 7) || c.is_ascii_digit())
        && (1..=12).contains(&t[5..7].parse::<u8>().unwrap_or(0))
        && (1..=31).contains(&t[8..10].parse::<u8>().unwrap_or(0))
}

fn is_decimal(t: &str) -> bool {
    let t = t.strip_prefix('-').unwrap_or(t);
    let (whole, fraction) = t.split_once('.').unwrap_or((t, "0"));
    !whole.is_empty()
        && !fraction.is_empty()
        && whole
            .bytes()
            .chain(fraction.bytes())
            .all(|c| c.is_ascii_digit())
}

/// The errors of the values of a form against the declarations of its fields, one per
/// field (DSN-WSP-104): a required value that is missing, a value that is not of the
/// declared type (of a field that picks a person: that is not a principal), a value outside the declared constraints (`allowed_values`, `min`,
/// `max`, `max_length`). With `known_only` (an object form) values that name no field are
/// not reported: the kernel does. A read-only field is not checked.
fn check_values(fields: &Value, values: &Value, known_only: bool) -> Vec<Value> {
    let error = |field: &str, code: &str, message: String| json!({"field": field, "code": code, "severity": "error", "message": message});
    let mut out = Vec::new();
    let empty = Map::new();
    let values = values.as_object().unwrap_or(&empty);
    let mut names = BTreeSet::new();
    for f in fields.as_array().into_iter().flatten() {
        let Some(name) = s(f, "name") else { continue };
        names.insert(name);
        if f["read_only"] == json!(true) {
            continue;
        }
        let label = s(f, "label").unwrap_or(name);
        let v = values.get(name).filter(|v| !v.is_null());
        let Some(v) = v.filter(|v| v.as_str() != Some("")) else {
            if f["required"] == json!(true) && f.get("default").is_none() {
                out.push(error(
                    name,
                    "MODEL.CONSTRAINT_VIOLATED",
                    format!("{label} is required"),
                ));
            }
            continue;
        };
        let t = s(f, "type").unwrap_or("json");
        // a field that picks a person holds a principal
        if s(f, "widget") == Some("principal") && !v.as_str().is_some_and(|x| x.starts_with("did:"))
        {
            out.push(error(
                name,
                "MODEL.INVALID_VALUE",
                format!("{label} is a person of the organisation"),
            ));
            continue;
        }
        let typed = match t {
            "text" | "enum" | "reference" => v.is_string(),
            "integer" => v.is_i64() || v.is_u64(),
            "decimal" => v.is_i64() || v.is_u64() || v.as_str().is_some_and(is_decimal),
            "boolean" => v.is_boolean(),
            "date" => v.as_str().is_some_and(is_date),
            "instant" => v.as_str().is_some_and(|x| {
                x.len() >= 20 && is_date(&x[..10]) && x.as_bytes()[10] == b'T' && x.ends_with('Z')
            }),
            "list" => v.is_array(),
            _ => true,
        };
        if !typed {
            let what = match t {
                "integer" => "a whole number",
                "decimal" => "a number",
                "boolean" => "true or false",
                "date" => "a date (YYYY-MM-DD)",
                "instant" => "a date and time (UTC)",
                "list" => "a list",
                _ => "a text",
            };
            out.push(error(
                name,
                "MODEL.INVALID_VALUE",
                format!("{label} is {what}"),
            ));
            continue;
        }
        let c = &f["constraints"];
        if let Some(allowed) = c["allowed_values"].as_array()
            && !allowed.contains(v)
        {
            let list: Vec<String> = allowed
                .iter()
                .map(|a| {
                    a.as_str()
                        .map(str::to_string)
                        .unwrap_or_else(|| a.to_string())
                })
                .collect();
            out.push(error(
                name,
                "MODEL.CONSTRAINT_VIOLATED",
                format!("{label} is one of: {}", list.join(", ")),
            ));
            continue;
        }
        let number = v
            .as_f64()
            .or_else(|| v.as_str().and_then(|x| x.parse::<f64>().ok()));
        if let (Some(n), Some(min)) = (number, c["min"].as_f64())
            && n < min
        {
            out.push(error(
                name,
                "MODEL.CONSTRAINT_VIOLATED",
                format!("{label} is at least {}", c["min"]),
            ));
        } else if let (Some(n), Some(max)) = (number, c["max"].as_f64())
            && n > max
        {
            out.push(error(
                name,
                "MODEL.CONSTRAINT_VIOLATED",
                format!("{label} is at most {}", c["max"]),
            ));
        } else if let (Some(text), Some(max)) = (v.as_str(), c["max_length"].as_u64())
            && text.chars().count() as u64 > max
        {
            out.push(error(
                name,
                "MODEL.CONSTRAINT_VIOLATED",
                format!("{label} has at most {max} characters"),
            ));
        }
    }
    if !known_only {
        for k in values.keys().filter(|k| !names.contains(k.as_str())) {
            out.push(error(
                k,
                "MODEL.INVALID_VALUE",
                format!("{k} is not a parameter of the port"),
            ));
        }
    }
    out
}

/// The slug of a new object from the key of its class (finding O-3 of PH-3 step 5; PH-3
/// step 6b, DEC-124): the value of the first key of the class (STD-CLS-001 `keys`, along
/// the linearization) that is one field with a text or whole-number value, as a slug —
/// lower case, every run of other characters one `-`, at most 63 characters. An object
/// whose class declares `keys: [[code]]` is then `ubos://<vae>/<Class>/<code>`, the name
/// logic and people address it by. None when the class has no such key or the value
/// leaves no slug; the object is then named by its identifier.
pub(crate) fn key_slug(
    registry: &ubos_dvm::model::Registry,
    class: &str,
    body: &Map<String, Value>,
) -> Option<String> {
    registry
        .unique_keys(class)
        .into_iter()
        .filter_map(|(_, fields)| match fields.as_slice() {
            [one] => body.get(one),
            _ => None,
        })
        .find_map(|v| {
            let text = match v {
                Value::String(t) => t.clone(),
                Value::Number(n) if n.is_i64() || n.is_u64() => n.to_string(),
                _ => return None,
            };
            let mut out = String::new();
            for c in text.trim().chars().flat_map(char::to_lowercase) {
                if c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' {
                    out.push(c);
                } else if !out.is_empty() && !out.ends_with('-') {
                    out.push('-');
                }
            }
            let out: String = out
                .trim_start_matches('_')
                .chars()
                .take(63)
                .collect::<String>()
                .trim_end_matches('-')
                .to_string();
            (!out.is_empty()).then_some(out)
        })
}

/// A violation or a refusal of the kernel as the errors of a form: `{field, code, severity,
/// message}` each. A refusal that lists violations (`details.violations`) gives the errors
/// of each of them. The fields of one refusal are those `named` gives for it — the kernel's
/// [`ubos_dvm::stateful::Engine::refusal_fields`]: the fields the refusal states (`field`,
/// `fields`, `parameter`, `path`, in itself or in its details), else the fields the rule of
/// the validation it names reads — as far as the form holds them: one error at each. A
/// refusal that names no field of the form is the error of the one field whose name its
/// rule or its message holds as a word, else an error of the whole form (`field: null`).
/// An error carries as `details` what the refusal states besides — the members of its
/// details with a text, number or boolean value that are not one of [`STRUCTURAL`] — so
/// that a page shows them with the message (finding O-6 of PH-3 step 5; DEC-124).
/// The members of the details of a refusal that say where it applies or repeat what an
/// error of a form already carries; the other members with a plain value are what the
/// refusal states, the `details` of the error.
const STRUCTURAL: &[&str] = &[
    "class",
    "field",
    "fields",
    "parameter",
    "path",
    "message",
    "violations",
    "rule",
    "name",
    "code",
    "severity",
];

pub(crate) fn errors_of(
    v: &Value,
    fields: &Value,
    named: &dyn Fn(&Value) -> Vec<String>,
) -> Vec<Value> {
    let details = v.get("details").or_else(|| v.get("explanation"));
    if let Some(list) = details
        .and_then(|d| d.get("violations"))
        .and_then(Value::as_array)
        .filter(|l| !l.is_empty())
    {
        return list
            .iter()
            .flat_map(|x| errors_of(x, fields, named))
            .collect();
    }
    let text = |x: &Value| -> Option<String> {
        match x {
            Value::String(t) if !t.is_empty() => Some(t.clone()),
            _ => None,
        }
    };
    // the message of the details (the text of a `fail`, of a validation) says more than
    // the message of the error itself, which may only repeat its code
    let message = details
        .and_then(|d| d.get("message"))
        .and_then(text)
        .or_else(|| details.and_then(text))
        .or_else(|| v.get("message").and_then(text))
        .or_else(|| v.get("detail").and_then(text))
        .unwrap_or_else(|| s(v, "code").unwrap_or("refused").to_string());
    let names: Vec<&str> = fields
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|f| s(f, "name"))
        .collect();
    // what the refusal states besides its fields and its message (the days requested
    // and the days available of a refused request): shown with the message
    let stated: Map<String, Value> = details
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter(|(k, x)| {
            !STRUCTURAL.contains(&k.as_str()) && (x.is_string() || x.is_number() || x.is_boolean())
        })
        .map(|(k, x)| (k.clone(), x.clone()))
        .collect();
    let error = |field: Option<&str>| {
        let mut e = json!({"field": field, "code": s(v, "code").unwrap_or("RULE.VALIDATION_FAILED"),
            "severity": s(v, "severity").unwrap_or("error"), "message": message});
        if !stated.is_empty() {
            e["details"] = json!(stated);
        }
        e
    };
    let at: Vec<String> = named(v)
        .into_iter()
        .filter(|f| names.contains(&f.as_str()))
        .collect();
    if !at.is_empty() {
        return at.iter().map(|f| error(Some(f))).collect();
    }
    // the rule of a validation or the message names its fields as `this.<name>` or by
    // name; one field named means the error is that field's
    let rule = [s(v, "rule"), details.and_then(|d| s(d, "rule"))]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ");
    let words = |t: &str| -> BTreeSet<String> {
        t.split(|c: char| !(c.is_alphanumeric() || c == '_'))
            .map(str::to_string)
            .collect()
    };
    let in_rule = words(&rule);
    let in_message = words(&message);
    let hits = |set: &BTreeSet<String>| -> Vec<&str> {
        names.iter().copied().filter(|n| set.contains(*n)).collect()
    };
    let field = match hits(&in_rule).as_slice() {
        [one] => Some(*one),
        _ => match hits(&in_message).as_slice() {
            [one] => Some(*one),
            _ => None,
        },
    };
    vec![error(field)]
}

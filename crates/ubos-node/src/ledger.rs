//! The REST routes of the kernel's ledger host operations (PH-2 step 3, part 3f; DEC-098):
//! reference data (currencies, rates, calendars), totals, roll-ups and hierarchies of
//! ledger keys, periods (close, reopen, restatement), matching and statement ingestion.
//!
//! BPA 1.0-rc8 has no UBTP request kind for these operations (STD-PROTO-010, -011, -014,
//! -015 are frozen), so the Server exposes them as a route group of its REST facade:
//!
//! | Method and path under `/api/v1/ledger/{vae}` | Host operation | Kind | Input |
//! |---|---|---|---|
//! | `GET currencies` | `currencies` | read | query `code?`, `date?` |
//! | `GET rates` | `fx_rate` | read | query `from`, `to`, `source?`, `rate_type?` and coordinates |
//! | `POST rates/convert` | `convert` | read | `{amount, to, source?, rate_type?, rounding?, rate_version?}` and coordinates |
//! | `GET calendars` | `calendar` | read | query `calendar` (URI) and coordinates |
//! | `POST calendars/business-day` | `business_day` | read | `{calendar, fn, date?, days?, at?, cutoff_time?, cutoff_tz?}` and coordinates |
//! | `POST totals` | `ledger_totals` | read | `{class, ledger_key}` and coordinates |
//! | `POST rollup` | `ledger_rollup` | read | `{class, node, key_field?, ledger_key?, detail?}` and coordinates |
//! | `GET hierarchy` | `ledger_hierarchy` | read | query `node?` and coordinates |
//! | `POST aggregates` | `query` | read | an aggregate query `{from, where?, group_by?, aggregates, convert?}` and coordinates |
//! | `POST periods/close` | `close_period` | mutation | `{period, artefact_id?, message?}` |
//! | `POST periods/reopen` | `reopen_period` | mutation | `{period, reason}` |
//! | `POST restatements` | `restate` | mutation | `{time, name, mode?, materiality?, compensation?}` |
//! | `POST matching/run` | `match` | mutation with `commit`, else read | `{match_set, left, right, rules, commit?}` |
//! | `POST matching/undo` | `unmatch` | mutation | `{match_set, entry_id, reason?}` |
//! | `POST ingestion` | `ingest` | mutation | `{class, ledger_key, source, statement, lines}` |
//!
//! The coordinates are `branch`, `time`, `asof` and the other selectors of the operation,
//! in the query string of a `GET` and in the body of a `POST` (`?branch=` is accepted on
//! both). Answers are the operation's result as JSON; errors are RFC 9457 problems with
//! the `code` and `explanation` extensions, as on the rest of the facade.
//!
//! Every request runs on the VAE's actor as the principal of the caller's session (the
//! `Ubtp-Session` header, a bearer token or an API key; the default principal in the `dev`
//! preset). Identity never comes from the request: a body that names `principal`, `role`,
//! `process` or another member of the context is refused (STD-CTX-002).
//!
//! Authorization ([`call`]): the permissions of the credential (the scopes of an API key
//! intersected with the principal's, STD-ISA-005) and then the policy set of the branch,
//! decided by the kernel (`authorize`, default deny once the branch holds policies; a
//! denial is written to the security log). A read is decided on the class it reads
//! (`read` on `UBOS::Class`), a mutation on what its commit writes, like the commit of a
//! host input (DSN-DVM-807): `append` on the class and the branch, `update` on the period
//! and the branch, `create` on the class of the close artefact. A restatement needs the
//! `branch.create` permission and `execute` on the branch it corrects.
//!
//! Mutations are recorded like the commits of a UBTP `mutate`: a recorded process whose
//! initiator is the principal, with the channel `api`, the principal kind, role and
//! authentication level. An `Idempotency-Key` header makes a mutation repeatable: the
//! same key with the same request returns the first answer, with another request it is
//! `TXN.IDEMPOTENCY_MISMATCH`. The answers are kept by the VAE's actor; the key is also
//! the key of the kernel's composite operation, which keeps an idempotency record of its
//! own with the result (STD-TXN-040 since 1.0-rc9), so a retry after a restart of the
//! node returns the first answer instead of running again.

use serde_json::{Map, Value, json};
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use ubos_dvm::host::Vae;
use ubos_dvm::types::{BpaError, canonical, content_id};

/// What a route does to the VAE.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Reads only.
    Read,
    /// Commits.
    Mutation,
    /// Commits when the request asks for it (`commit`), reads otherwise.
    MutationOnCommit,
}

/// One route of the group.
#[derive(Debug, Clone, Copy)]
pub struct Route {
    /// HTTP method.
    pub method: &'static str,
    /// Path under `/api/v1/ledger/{vae}/`.
    pub path: &'static str,
    /// The kernel's host operation.
    pub op: &'static str,
    /// Read or mutation.
    pub kind: Kind,
}

const fn route(method: &'static str, path: &'static str, op: &'static str, kind: Kind) -> Route {
    Route {
        method,
        path,
        op,
        kind,
    }
}

/// The routes of the group.
pub const ROUTES: &[Route] = &[
    route("GET", "currencies", "currencies", Kind::Read),
    route("GET", "rates", "fx_rate", Kind::Read),
    route("POST", "rates/convert", "convert", Kind::Read),
    route("GET", "calendars", "calendar", Kind::Read),
    route("POST", "calendars/business-day", "business_day", Kind::Read),
    route("POST", "totals", "ledger_totals", Kind::Read),
    route("POST", "rollup", "ledger_rollup", Kind::Read),
    route("GET", "hierarchy", "ledger_hierarchy", Kind::Read),
    route("POST", "aggregates", "query", Kind::Read),
    route("POST", "periods/close", "close_period", Kind::Mutation),
    route("POST", "periods/reopen", "reopen_period", Kind::Mutation),
    route("POST", "restatements", "restate", Kind::Mutation),
    route("POST", "matching/run", "match", Kind::MutationOnCommit),
    route("POST", "matching/undo", "unmatch", Kind::Mutation),
    route("POST", "ingestion", "ingest", Kind::Mutation),
];

/// The members of the execution context, which never come from a request (STD-CTX-002).
pub(crate) const CONTEXT_MEMBERS: &[&str] = &[
    "principal",
    "principal_kind",
    "role",
    "roles",
    "auth_level",
    "on_behalf_of",
    "grants",
    "channel",
    "signer",
    "process",
    "ctx",
    "__platform",
];

/// Actions whose denial hides the resource (DSN-DVM-804).
const READ_ACTIONS: &[&str] = &["read", "read_history", "reflect", "explain"];

/// The genesis classes of match records and close artefacts (STD-KIND-026, -028).
const RECORD_CLASS: &str = "MatchRecord";
const ARTEFACT_CLASS: &str = "CloseArtefact";

/// How many answers of idempotent mutations an actor keeps.
const REPLIES: usize = 4096;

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

/// The operation's input of a request: the JSON map of the body (a `POST`), completed by
/// the query parameters it does not name (`time` is a commit sequence, `detail` a flag,
/// the others are text). A member of the execution context is refused.
pub fn input_of(
    route: &Route,
    query: &HashMap<String, String>,
    body: &[u8],
) -> Result<Value, BpaError> {
    let mut input = if route.method == "GET" || body.is_empty() {
        Map::new()
    } else {
        match serde_json::from_slice::<Value>(body) {
            Ok(Value::Object(m)) => m,
            _ => return Err(invalid("the body is the JSON map of the operation's input")),
        }
    };
    for (k, v) in query {
        if input.contains_key(k) {
            continue;
        }
        let value = match k.as_str() {
            "time" => v.parse::<u64>().map(Value::from).unwrap_or(json!(v)),
            "detail" => json!(v == "true" || v == "1"),
            _ => json!(v),
        };
        input.insert(k.clone(), value);
    }
    if let Some(k) = CONTEXT_MEMBERS.iter().find(|k| input.contains_key(**k)) {
        return Err(BpaError::with_details(
            "LOGIC.PARAMETER_FORBIDDEN",
            json!({"parameter": k,
                "message": "the execution context comes from the session, not from the request"}),
        ));
    }
    if route.op == "query"
        && input
            .get("aggregates")
            .and_then(Value::as_array)
            .is_none_or(Vec::is_empty)
    {
        return Err(invalid(
            "an aggregate query names its aggregates; other queries go through the facade or UBTP",
        ));
    }
    Ok(Value::Object(input))
}

/// Whether a request of a route commits.
pub fn mutates(route: &Route, input: &Value) -> bool {
    match route.kind {
        Kind::Read => false,
        Kind::Mutation => true,
        Kind::MutationOnCommit => input.get("commit").is_some_and(truthy),
    }
}

/// The truth of an optional input member, as the kernel reads it.
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

// ---- the actor's side ----

/// What a request is authorized on.
pub(crate) enum Resource {
    Branch,
    Class(String),
    Object(String),
}

/// The answers of the idempotent mutations of one VAE: `(principal, key)` → `(request
/// hash, answer)`, oldest first out.
#[derive(Default)]
struct Replies {
    known: HashMap<(String, String), (String, Value)>,
    order: VecDeque<(String, String)>,
}

thread_local! {
    /// Each VAE runs on its own actor thread, so the answers are kept per VAE.
    static ANSWERS: RefCell<Replies> = RefCell::new(Replies::default());
}

/// The caller of a request: the session's principal with its kind, role, authentication
/// level and permissions; the engine's default principal when the session names none.
pub(crate) struct Caller {
    pub(crate) principal: String,
    pub(crate) kind: String,
    pub(crate) role: Option<String>,
    /// Every role of a principal that holds several (DEC-140 item 3), `role` first; empty
    /// for a principal with at most one role.
    pub(crate) roles: Vec<String>,
    pub(crate) auth_level: Option<String>,
    pub(crate) grants: Option<Vec<String>>,
}

/// The principal a request acts for, as the Server knows it (`acted_for: {did, roles}`
/// of a request with `on_behalf_of`; PH-3 step 6b, DEC-124): its roles are written to the
/// kernel's directory of principals (STD-ISA-071), from which the kernel takes the roles
/// of a principal acted for (STD-LGS-041). The identity of the tenant is where a
/// principal has its roles — those a session of it would carry; one, or several since
/// DEC-140 item 3 —, and without this entry a delegate could not work a task assigned to
/// a role of the delegator.
/// The clearances of an entry stay as they are.
pub(crate) fn acted_for(vae: &mut Vae, request: &Value) -> Result<(), BpaError> {
    let Some(did) = s(&request["acted_for"], "did").filter(|d| !d.is_empty()) else {
        return Ok(());
    };
    let mut roles: Vec<String> = request["acted_for"]["roles"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect();
    roles.sort();
    let entry = vae.engine_mut().directory_entry(did)?;
    if entry.as_ref().map(|e| &e["roles"]) == Some(&json!(roles)) {
        return Ok(());
    }
    let mut i = json!({"did": did, "roles": roles});
    if let Some(c) = entry.as_ref().and_then(|e| e.get("clearances")) {
        i["clearances"] = c.clone();
    }
    vae.call("principal", &i).map(|_| ())
}

impl Caller {
    pub(crate) fn of(vae: &mut Vae, who: &Value) -> Caller {
        Caller {
            principal: s(who, "principal")
                .map(str::to_string)
                .unwrap_or_else(|| vae.engine_mut().principal.clone()),
            kind: s(who, "principal_kind").unwrap_or("human").to_string(),
            role: s(who, "role").map(str::to_string),
            roles: {
                let all = ubos_proto::role_set(s(who, "role"), who.get("roles"));
                if all.len() > 1 { all } else { Vec::new() }
            },
            auth_level: s(who, "auth_level").map(str::to_string),
            grants: who.get("grants").and_then(Value::as_array).map(|g| {
                g.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            }),
        }
    }

    /// The principal on a host input, as the UBTP binding names it (DSN-DVM-804, -807).
    pub(crate) fn onto(&self, input: &mut Value) {
        input["principal"] = json!(self.principal);
        input["principal_kind"] = json!(self.kind);
        if let Some(r) = &self.role {
            input["role"] = json!(r);
        }
        if !self.roles.is_empty() {
            input["roles"] = json!(self.roles);
        }
        if let Some(a) = &self.auth_level {
            input["auth_level"] = json!(a);
        }
    }

    /// The recorded process of a mutation, as the UBTP binding records a `mutate`.
    pub(crate) fn process(&self, vae: &mut Vae, input: &Value, op: &str) -> Value {
        let e = vae.engine_mut();
        e.next_process += 1;
        let mut p = json!({"process_id": ubos_dvm::versioning::process_id(e.next_process),
            "initiator": self.principal, "channel": "api", "principal_kind": self.kind,
            "message": s(input, "message").filter(|m| !m.is_empty()).unwrap_or(op)});
        if let Some(r) = &self.role {
            p["role"] = json!(r);
        }
        if let Some(a) = &self.auth_level {
            p["auth_level"] = json!(a);
        }
        if let Some(r) = s(input, "reason").filter(|r| !r.is_empty()) {
            p["reason"] = json!(r);
        }
        p
    }

    fn denied(action: &str, details: Value) -> BpaError {
        if READ_ACTIONS.contains(&action) {
            BpaError::new("IAM.NOT_FOUND", "not visible")
        } else {
            BpaError::with_details("IAM.DENIED", details)
        }
    }

    /// Authorize one action on a resource of a branch: the credential's permissions, then
    /// the policy set of the branch (`IAM.NOT_FOUND` when the caller may not read the
    /// resource, `IAM.DENIED` otherwise; DSN-DVM-804).
    pub(crate) fn permit(
        &self,
        vae: &mut Vae,
        branch: &str,
        action: &str,
        resource: &Resource,
    ) -> Result<(), BpaError> {
        if let Some(g) = &self.grants {
            let class = match resource {
                Resource::Branch => None,
                Resource::Class(c) => Some(c.clone()),
                Resource::Object(oid) => Some(
                    vae.engine_mut()
                        .object_view(branch, &json!({"branch": branch}), oid)?
                        .0
                        .class,
                ),
            };
            let held = g.iter().any(|x| {
                x == action
                    || class
                        .as_ref()
                        .is_some_and(|c| *x == format!("{action}:{c}"))
            });
            if !held {
                return Err(Caller::denied(
                    action,
                    json!({"action": action, "class": class, "reason": "not_granted"}),
                ));
            }
        }
        let decide = |vae: &mut Vae, action: &str| -> Result<Value, BpaError> {
            let mut i = json!({"branch": branch, "action": action, "resource": match resource {
                Resource::Branch => json!({}),
                Resource::Class(c) => json!({"class": c}),
                Resource::Object(oid) => json!({"object_id": oid}),
            }});
            self.onto(&mut i);
            vae.call("authorize", &i)
        };
        let d = decide(vae, action)?;
        if d["allow"] == json!(true) {
            return Ok(());
        }
        if !READ_ACTIONS.contains(&action) && decide(vae, "read")?["allow"] != json!(true) {
            return Err(BpaError::new("IAM.NOT_FOUND", "not visible"));
        }
        Err(Caller::denied(
            action,
            json!({"action": action, "policies": d["policies"]}),
        ))
    }

    /// A named permission of the caller on a branch (STD-PROTO-014): held by the
    /// credential's permissions and, where grants are computed from the policy set, by
    /// the policies of the branch (PH-3 step 3).
    pub(crate) fn holds(
        &self,
        vae: &mut Vae,
        branch: &str,
        permission: &str,
    ) -> Result<(), BpaError> {
        let mut who = json!({});
        self.onto(&mut who);
        if let Some(g) = &self.grants {
            who["grants"] = json!(g);
        }
        if vae
            .engine_mut()
            .holds_permission(&who, branch, permission)?
        {
            return Ok(());
        }
        Err(BpaError::with_details(
            "IAM.DENIED",
            json!({"permission": permission, "reason": "not_granted"}),
        ))
    }
}

fn class_of(input: &Value, member: &str) -> Option<Resource> {
    s(input, member)
        .filter(|c| !c.is_empty())
        .map(|c| Resource::Class(c.to_string()))
}

/// What an operation is authorized on before it runs: `(action, resource)` in order.
fn checks(op: &str, input: &Value, commits: bool) -> Vec<(&'static str, Resource)> {
    let class = |c: &str| Resource::Class(c.to_string());
    let mut out: Vec<(&'static str, Resource)> = Vec::new();
    match op {
        "fx_rate" | "convert" => out.push(("read", class(ubos_dvm::money::RATE_CLASS))),
        "calendar" | "business_day" => {
            out.push(("read", class(ubos_dvm::money::CALENDAR_CLASS)));
        }
        "ledger_totals" => out.extend(class_of(input, "class").map(|c| ("read", c))),
        "ledger_rollup" => {
            out.extend(class_of(input, "class").map(|c| ("read", c)));
            out.push(("read", class(ubos_dvm::posting::NODE_CLASS)));
        }
        "ledger_hierarchy" => out.push(("read", class(ubos_dvm::posting::NODE_CLASS))),
        // the rows of a query are filtered by the kernel (DSN-DVM-820)
        "query" => {}
        "match" => {
            for side in ["left", "right"] {
                out.extend(class_of(&input[side], "class").map(|c| ("read", c)));
            }
            if commits {
                out.push(("append", class(RECORD_CLASS)));
                out.push(("append", Resource::Branch));
            }
        }
        "unmatch" => {
            out.push(("append", class(RECORD_CLASS)));
            out.push(("append", Resource::Branch));
        }
        "ingest" => {
            out.extend(class_of(input, "class").map(|c| ("append", c)));
            out.push(("append", Resource::Branch));
        }
        "close_period" | "reopen_period" => {
            if let Some(p) = s(input, "period") {
                out.push(("update", Resource::Object(p.to_string())));
            }
            out.push(("update", Resource::Branch));
            if op == "close_period" {
                out.push(("create", class(ARTEFACT_CLASS)));
                out.push(("create", Resource::Branch));
            }
        }
        "restate" => out.push(("execute", Resource::Branch)),
        _ => {}
    }
    out
}

/// The answer to a mutation the kernel already recorded under the request's idempotency
/// key (a retry the actor no longer remembers): the result of the first attempt, from the
/// idempotency record of the composite operation (STD-TXN-040).
fn recorded(vae: &mut Vae, principal: &str, key: &Value) -> Result<Option<Value>, BpaError> {
    let e = vae.engine_mut();
    let Some(known) = e.store.idempotency_rec(principal, &canonical(key)?)? else {
        return Ok(None);
    };
    if ubos_dvm::store::expired(&known, &e.now) {
        return Ok(None);
    }
    Ok(Some(known["result"].clone()))
}

/// Run one request of the group on the VAE's actor: `{op, input, who, mutating,
/// idempotency_key?}` (the operation of a route, the input of [`input_of`], the session's
/// principal). Returns `{answer, replayed}`: the operation's result and whether it is the
/// answer of an earlier attempt under the same idempotency key. See the module
/// documentation for the authorization, the recorded process and the idempotency of a
/// mutation.
pub(crate) fn call(vae: &mut Vae, request: &Value) -> Result<Value, BpaError> {
    let (answer, replayed) = run(vae, request)?;
    Ok(json!({"answer": answer, "replayed": replayed}))
}

fn run(vae: &mut Vae, request: &Value) -> Result<(Value, bool), BpaError> {
    let op = s(request, "op").unwrap_or_default();
    if !ROUTES.iter().any(|r| r.op == op) {
        return Err(BpaError::new("IAM.NOT_FOUND", "unknown operation"));
    }
    let mut input = match request.get("input") {
        Some(Value::Object(m)) => Value::Object(m.clone()),
        _ => json!({}),
    };
    let commits = request["mutating"] == json!(true);
    let caller = Caller::of(vae, &request["who"]);
    let branch = s(&input, "branch").unwrap_or("main").to_string();
    // the clock is read by the first kernel call; the branch must exist either way
    vae.call("branch_info", &json!({"branch": branch}))?;
    if op == "restate" {
        caller.holds(vae, &branch, "branch.create")?;
    }
    // a query: the credential's permissions here, the policies filter its rows in the
    // kernel (DSN-DVM-820)
    if op == "query"
        && let Some(g) = &caller.grants
        && let Some(c) = s(&input, "from")
        && !g.iter().any(|x| x == "read" || *x == format!("read:{c}"))
    {
        return Err(BpaError::new("IAM.NOT_FOUND", "not visible"));
    }
    for (action, resource) in checks(op, &input, commits) {
        caller.permit(vae, &branch, action, &resource)?;
    }
    if !commits {
        caller.onto(&mut input);
        return Ok((vae.call(op, &input)?, false));
    }
    // a mutation: the answer of an earlier attempt under the same key
    let key = s(request, "idempotency_key").filter(|k| !k.is_empty());
    let hash = content_id("ubos.chunk.v1", &json!({"op": op, "input": input}))?;
    let slot = key.map(|k| (caller.principal.clone(), k.to_string()));
    let kernel_key = key.map(|k| json!({"ledger": op, "key": k, "request": hash}));
    if let Some(slot) = &slot {
        let known = ANSWERS.with(|a| a.borrow().known.get(slot).cloned());
        if let Some((h, answer)) = known {
            if h != hash {
                return Err(BpaError::new(
                    "TXN.IDEMPOTENCY_MISMATCH",
                    "another request under the same key",
                ));
            }
            return Ok((answer, true));
        }
        if let Some(k) = &kernel_key
            && let Some(answer) = recorded(vae, &caller.principal, k)?
        {
            return Ok((answer, true));
        }
    }
    // the policies are decided above with the whole principal; the kernel's period,
    // matching and ingestion operations forward the same principal context to their
    // commit (finding R-2), so the commit's own enforcement is a second line
    let mut process = caller.process(vae, &input, op);
    if op != "restate" {
        caller.onto(&mut input);
    }
    if let Some(k) = &kernel_key {
        process["idempotency_key"] = k.clone();
    }
    match op {
        "close_period" => {
            input["process"] = process;
            input["signer"] = json!(caller.principal);
            if input.get("artefact_id").is_none_or(Value::is_null) {
                input["artefact_id"] = json!(crate::uuid()?);
            }
        }
        _ => input["process"] = process,
    }
    if let Some(m) = input.as_object_mut() {
        m.remove("message");
    }
    let answer = vae.call(op, &input)?;
    if let Some(slot) = slot {
        ANSWERS.with(|a| {
            let mut a = a.borrow_mut();
            if a.order.len() >= REPLIES
                && let Some(old) = a.order.pop_front()
            {
                a.known.remove(&old);
            }
            a.order.push_back(slot.clone());
            a.known.insert(slot, (hash, answer.clone()));
        });
    }
    Ok((answer, false))
}

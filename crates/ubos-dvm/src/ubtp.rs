//! The in-process UBTP binding (STD-PROTO-001, -002, -010…-013, -020; PH-1 step 14a,
//! DEC-075): the adapter operation `ubtp {session, messages}` feeds a sequence of
//! `DAT-UbtpEnvelope` messages to a session and returns the frames the binding produced in
//! order (`result`, `error`, `emit`, `pong`). Sessions persist across calls, so a caller
//! may commit through other operations between two calls and receive the emits on the
//! next one. The message types and codecs are `ubos-proto`; this module gives them their
//! semantics over the engine, and the Server hands its transport frames to the same code
//! (FR-INT-015). Since BPA 1.0-rc4 (PH-1 step 18b, DEC-079) `mutate` carries the
//! versioning requests of STD-PROTO-014 and `query` the introspection requests of
//! STD-PROTO-015; since BPA 1.0-rc5 (step 18d, DEC-082) the error of a `mutate` whose
//! process was recorded carries its `process_id`.

use crate::stateful::Engine;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use ubos_proto::{InProcess, Limits, Request};
use ubos_types::{BpaError, canonical, content_id};
use ubos_version::Repo;

fn s<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

/// An error with a text detail, as the reference binding reports its own (`details`).
fn err(code: &'static str, detail: &str) -> BpaError {
    let mut e = BpaError::with_details(code, json!(detail));
    e.message = detail.to_string();
    e
}

fn protocol(detail: &str) -> BpaError {
    err("INT.PROTOCOL_ERROR", detail)
}

fn invalid(detail: &str) -> BpaError {
    err("MODEL.INVALID_VALUE", detail)
}

/// A subscription of a session (STD-PROTO-012).
#[derive(Debug, Clone)]
struct Subscription {
    /// `target`, `query` or `events`.
    kind: String,
    spec: Value,
    branch: String,
    /// The last commit delivered or queued.
    cseq: u64,
    /// The effects released on the branch without a commit, delivered or queued (events
    /// subscriptions, 1.0-rc6).
    n: u64,
    /// The object of a `target` subscription.
    object_id: Option<String>,
    /// Emits delivered and not yet acknowledged: `((cseq, n), body)`.
    unacked: Vec<((u64, u64), Value)>,
    /// Emits computed and not yet delivered (the window is full).
    queued: Vec<((u64, u64), Value)>,
}

/// A UBTP session of the in-process binding.
#[derive(Debug, Clone, Default)]
pub struct Session {
    key: String,
    open: bool,
    principal: String,
    kind: String,
    role: Option<String>,
    /// The further roles of a principal that holds several (DEC-140 item 3): every role
    /// of it, `role` first; empty for a principal with at most one role.
    roles: Vec<String>,
    grants: Option<Vec<String>>,
    /// The authentication level the host established (the `auth_level` of the decision
    /// context, DSN-NOD-105), if any.
    auth_level: Option<String>,
    window: u64,
    ids: BTreeSet<String>,
    next_id: u64,
    next_sub: u64,
    subs: BTreeMap<u64, Subscription>,
    /// Idempotency keys of `mutate`: key → (payload hash, result body).
    idem: BTreeMap<String, (String, Value)>,
}

impl Session {
    fn new(key: &str) -> Session {
        Session {
            key: key.to_string(),
            window: Limits::default().window,
            ..Default::default()
        }
    }

    fn sid(&mut self) -> String {
        self.next_id += 1;
        format!("s{}", self.next_id)
    }

    fn frame(
        &mut self,
        type_: &str,
        body: Value,
        reply_to: Option<&str>,
        trace: Option<&str>,
    ) -> Value {
        let id = self.sid();
        ubos_proto::frame(&id, type_, body, reply_to, trace)
    }

    fn error(&mut self, e: &BpaError, reply_to: Option<&str>, trace: Option<&str>) -> Value {
        let id = self.sid();
        ubos_proto::error_frame(&id, e, reply_to, trace)
    }

    /// The process a session's mutate runs as.
    fn process(&self, extra: Map<String, Value>) -> Value {
        let mut p =
            json!({"initiator": self.principal, "channel": "api", "principal_kind": self.kind});
        if let Some(r) = &self.role {
            p["role"] = json!(r);
        }
        if let Some(a) = &self.auth_level {
            p["auth_level"] = json!(a);
        }
        for (k, v) in extra {
            p[k] = v;
        }
        p
    }

    /// The session's principal on a host input: `principal`, `principal_kind`, `role` and
    /// `auth_level`, which the kernel authorizes against the branch's policies (DSN-DVM-804,
    /// -807; PH-1 step 19a).
    fn who(&self, mut input: Value) -> Value {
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
        input
    }

    /// The decision context of a session's requests.
    fn ctx(&self) -> Value {
        let mut c =
            json!({"principal": self.principal, "principal_kind": self.kind, "channel": "api"});
        if let Some(r) = &self.role {
            c["role"] = json!(r);
        }
        if let Some(a) = &self.auth_level {
            c["auth_level"] = json!(a);
        }
        c
    }
}

/// The versioning requests of `mutate` (STD-PROTO-014, since 1.0-rc4).
const VERSIONING: [&str; 5] = ["create_branch", "change_set", "merge", "revert", "bulk"];

/// The package requests of `mutate` (STD-PROTO-014, since 1.0-rc12; findings SV-6, PK-12).
const PACKAGE_MUTATIONS: [&str; 2] = ["buk_install", "buk_remove"];

/// The package requests of `query` (STD-PROTO-015, since 1.0-rc12).
const PACKAGE_QUERIES: [&str; 2] = ["buks", "buk_info"];

/// The introspection requests of `query` (STD-PROTO-015, since 1.0-rc4).
const INTROSPECTION: [&str; 7] = [
    "class",
    "dispatch",
    "commit_info",
    "merge_preview",
    "ledger",
    "process",
    "replay",
];

/// The ledger operations as request kinds of `mutate` (STD-PROTO-014, since 1.0-rc9).
const LEDGER_MUTATIONS: [&str; 7] = [
    "close_period",
    "reopen_period",
    "match",
    "unmatch",
    "restate",
    "ingest",
    "rebuild_projection",
];

/// The approvals, delegations, workflow operations and rule tests as request kinds of
/// `mutate` (STD-PROTO-014, since 1.0-rc10, DEC-105); `reassign` since 1.0-rc13
/// (STD-LGS-041, DEC-126).
const WORKFLOW_MUTATIONS: [&str; 8] = [
    "approve",
    "withdraw",
    "reassign",
    "delegation",
    "start_workflow",
    "deliver_event",
    "complete_task",
    "rule_tests",
];

/// The permission a request kind of [`WORKFLOW_MUTATIONS`] needs under grants, if any.
fn work_permission(kind: &str) -> Option<&'static str> {
    match kind {
        "approve" | "reassign" => Some("change.approve"),
        "delegation" => Some("delegation.give"),
        "start_workflow" => Some("workflow.start"),
        "deliver_event" => Some("event.deliver"),
        "complete_task" => Some("task.complete"),
        "rule_tests" => Some("rule.test"),
        _ => None,
    }
}

/// The reads of pending changes as request kinds of `query` (STD-PROTO-015, since
/// 1.0-rc10).
const WORK_QUERIES: [&str; 1] = ["pending_change"];

/// The reads of the ledger mechanisms as request kinds of `query` (STD-PROTO-015, since
/// 1.0-rc9).
const LEDGER_QUERIES: [&str; 9] = [
    "fx_rate",
    "convert",
    "calendar",
    "business_day",
    "ledger_totals",
    "ledger_hierarchy",
    "ledger_rollup",
    "balance",
    "projections",
];

/// The permission a ledger request of `mutate` needs (STD-PROTO-014).
fn ledger_permission(kind: &str) -> &'static str {
    match kind {
        "close_period" | "reopen_period" => "period.close",
        "match" | "unmatch" => "ledger.match",
        "restate" => "restate",
        "ingest" => "ledger.ingest",
        _ => "projection.rebuild",
    }
}

/// The permission a versioning request needs, if any (STD-PROTO-014).
fn permission(kind: &str, v: &Map<String, Value>) -> Option<&'static str> {
    match kind {
        "create_branch" => Some("branch.create"),
        "merge" => Some("branch.merge"),
        "revert" => Some("revert"),
        "bulk" => Some("commit.raw"),
        _ => match v.get("action").and_then(Value::as_str) {
            Some("approve" | "reject") => Some("changeset.approve"),
            Some("merge") => Some("branch.merge"),
            _ => None,
        },
    }
}

/// The members of `v` named in `keys` that are present and not null.
fn pick(v: &Map<String, Value>, keys: &[&str]) -> Value {
    let mut out = Map::new();
    for k in keys {
        if let Some(x) = v.get(*k).filter(|x| !x.is_null()) {
            out.insert((*k).to_string(), x.clone());
        }
    }
    Value::Object(out)
}

/// The kinds of a request body, exactly one of which must be present.
fn one_of<'a>(
    body: &Map<String, Value>,
    kinds: &[&'a str],
    what: &str,
) -> Result<&'a str, BpaError> {
    let found: Vec<&str> = kinds
        .iter()
        .copied()
        .filter(|k| body.contains_key(*k))
        .collect();
    if found.len() != 1 {
        return Err(invalid(what));
    }
    Ok(found[0])
}

impl Engine {
    /// `ubtp {session, messages}` (STD-CONF-005, STD-PROTO-020): the frames produced.
    pub fn ubtp(&mut self, input: &Value) -> Result<Value, BpaError> {
        let Some(messages) = input.get("messages").and_then(Value::as_array).cloned() else {
            return Err(BpaError::new("MODEL.INVALID_VALUE", "messages is a list"));
        };
        let key = s(input, "session").unwrap_or("s1").to_string();
        let mut session = self
            .ubtp_sessions
            .remove(&key)
            .unwrap_or_else(|| Session::new(&key));
        let mut out = Vec::new();
        let r = (|| -> Result<(), BpaError> {
            if session.open {
                out.extend(self.catch_up(&mut session)?);
            }
            for m in &messages {
                let frames = self.message(&mut session, m)?;
                out.extend(frames);
            }
            Ok(())
        })();
        self.ubtp_sessions.insert(key, session);
        r?;
        Ok(json!({"responses": out}))
    }

    /// One message: the envelope checks, the handling, the frames.
    fn message(&mut self, session: &mut Session, m: &Value) -> Result<Vec<Value>, BpaError> {
        let req = match self.envelope(session, m) {
            Ok(r) => r,
            Err(e) => {
                let rid = ubos_proto::id_of(m);
                return Ok(vec![session.error(&e, rid.as_deref(), None)]);
            }
        };
        let rid = req.id.clone();
        let trace = req.trace.clone();
        let t = req.type_.as_str();
        if t == "ping" {
            return Ok(vec![session.frame(
                "pong",
                json!({}),
                Some(&rid),
                trace.as_deref(),
            )]);
        }
        self.ubtp_pid = None;
        let body = match t {
            "handshake" => self.handshake(session, &req.body),
            "cancel" => Ok(json!({"cancelled": false})),
            "mutate" => self.mutate(session, &req.body),
            "query" => self.query_message(session, &req.body),
            "subscribe" => self.subscribe(session, &req.body),
            "unsubscribe" => Self::unsubscribe(session, &req.body),
            "ack" => Self::ack_emits(session, &req.body),
            _ => Err(err("LOGIC.NOT_AVAILABLE", "sync comes with PH-3")),
        };
        let body = match body {
            Ok(b) => b,
            Err(e) => {
                let mut f = session.error(&e, Some(&rid), trace.as_deref());
                // STD-PROTO-010 (1.0-rc5): a mutate whose process was recorded names it
                if t == "mutate"
                    && let Some(pid) = self.ubtp_pid.take()
                    && self.store.process_rec(&pid)?.is_some()
                {
                    f["body"]["process_id"] = json!(pid);
                }
                return Ok(vec![f]);
            }
        };
        let mut frames = vec![session.frame("result", body, Some(&rid), trace.as_deref())];
        if t == "mutate" || t == "ack" {
            frames.extend(self.catch_up(session)?);
        }
        Ok(frames)
    }

    /// The envelope checks of STD-PROTO-001 plus the session's: a duplicate id, a request
    /// before the handshake, a second handshake.
    fn envelope(&mut self, session: &mut Session, m: &Value) -> Result<Request, BpaError> {
        let req = ubos_proto::request(m)?;
        if !session.ids.insert(req.id.clone()) {
            return Err(protocol(&format!("duplicate id {}", req.id)));
        }
        if req.type_ != "handshake" && !session.open {
            return Err(protocol("the first message is the handshake"));
        }
        if req.type_ == "handshake" && session.open {
            return Err(protocol("the session is already open"));
        }
        Ok(req)
    }

    // ---- handshake (STD-PROTO-002) ----

    fn handshake(
        &mut self,
        session: &mut Session,
        body: &Map<String, Value>,
    ) -> Result<Value, BpaError> {
        let InProcess {
            principal,
            kind,
            role,
            roles,
            grants,
            auth_level,
        } = ubos_proto::negotiate(body)?;
        session.principal = principal.unwrap_or_else(|| self.principal.clone());
        session.kind = kind;
        session.role = role;
        // a principal with one role is what it was: `roles` is stated for several only
        session.roles = if roles.len() > 1 { roles } else { Vec::new() };
        session.grants = grants;
        session.auth_level = auth_level;
        session.open = true;
        let limits = Limits {
            window: session.window,
            ..Limits::default()
        };
        Ok(ubos_proto::handshake_result(
            &session.key,
            &session.principal,
            &session.kind,
            &self.store.authority(),
            &limits,
        ))
    }

    /// Whether the session holds a named permission on a branch: by its grants, and by
    /// the policy set of the branch where the grants are computed from it (PH-3 step 3,
    /// findings PK-12 and DM-7; STD-PROTO-014).
    fn session_permitted(
        &mut self,
        session: &Session,
        branch: &str,
        permission: &str,
    ) -> Result<bool, BpaError> {
        let mut who = session.who(json!({}));
        if let Some(g) = &session.grants {
            who["grants"] = json!(g);
        }
        self.permitted(&who, branch, permission)
    }

    /// What the Protocol decides before it runs a request of `mutate` that needs a named
    /// permission (STD-PROTO-014), for a host that runs the same operation of the adapter
    /// as a principal and not over a session — the installed fixture of `forge test`
    /// (FR-DEV-054, DEC-148). `kind` is the request kind (`commit`, the versioning, ledger
    /// and workflow requests), `input` its body as the adapter takes it (`branch`, else
    /// `main`; the source of a `create_branch`), and `who` the principal as a session
    /// states it (`principal`, `principal_kind`, `role`, `roles`, `auth_level`, `grants`).
    /// The answer is the refusal of the Protocol, word for word, or `Ok` for a permitted
    /// request and for a kind that needs no permission. No Server calls it: a Server
    /// decides in the request itself.
    pub fn request_admitted(
        &mut self,
        kind: &str,
        who: &Value,
        input: &Value,
    ) -> Result<(), BpaError> {
        let empty = Map::new();
        let v = input.as_object().unwrap_or(&empty);
        let branch = match kind {
            "create_branch" => s(input, "branch").or(s(input, "from")),
            _ => s(input, "branch"),
        }
        .unwrap_or("main")
        .to_string();
        if kind == "commit" {
            return match self.permitted(who, &branch, "commit.raw")? {
                true => Ok(()),
                false => Err(err(
                    "IAM.DENIED",
                    "raw commits need the commit.raw permission",
                )),
            };
        }
        let (perm, permitted) = if VERSIONING.contains(&kind) {
            let Some(p) = permission(kind, v) else {
                return Ok(());
            };
            let on = self.permission_branch(kind, v, &branch)?;
            (p, self.permitted(who, &on, p)?)
        } else if WORKFLOW_MUTATIONS.contains(&kind) {
            let Some(p) = work_permission(kind) else {
                return Ok(());
            };
            // the start of a workflow is decided for the workflow (DEC-141 item 1)
            let definition = match kind {
                "start_workflow" => self
                    .wf_ref(
                        &branch,
                        v.get("definition"),
                        crate::workflows::DEFINITION_CLASS,
                    )
                    .ok(),
                _ => None,
            };
            let ok = match &definition {
                Some((oid, o)) => self.start_permitted(who, &branch, (oid, &o.slug))?,
                None => self.permitted(who, &branch, p)?,
            };
            (p, ok)
        } else if LEDGER_MUTATIONS.contains(&kind) {
            let p = ledger_permission(kind);
            (p, self.permitted(who, &branch, p)?)
        } else {
            return Ok(());
        };
        match permitted {
            true => Ok(()),
            false => Err(err(
                "IAM.DENIED",
                &format!("{kind} needs the {perm} permission"),
            )),
        }
    }

    /// The branch a versioning request acts on, for its permission: the target the change
    /// set was opened with (never the branch the message names, whose policies could be
    /// another line's), the target of an `open`, else the body's branch.
    fn permission_branch(
        &mut self,
        kind: &str,
        v: &Map<String, Value>,
        branch: &str,
    ) -> Result<String, BpaError> {
        if kind != "change_set" {
            return Ok(branch.to_string());
        }
        let id = v.get("id").and_then(Value::as_str).unwrap_or_default();
        let opened = self
            .store
            .change_set_rec(id)?
            .and_then(|r| r.get("target").and_then(Value::as_str).map(str::to_string));
        Ok(opened
            .or_else(|| v.get("target").and_then(Value::as_str).map(str::to_string))
            .unwrap_or_else(|| branch.to_string()))
    }

    /// The next process identifier of the binding: the reference scheme over the engine's
    /// process counter, which the implicit processes of other operations advance too.
    fn next_pid(&mut self) -> String {
        self.next_process += 1;
        let pid = crate::versioning::process_id(self.next_process);
        self.ubtp_pid = Some(pid.clone());
        pid
    }

    fn head_cseq(&mut self, branch: &str) -> Result<u64, BpaError> {
        let mut repo = Repo::new(self.store.as_mut(), &self.registry);
        let head = repo.head(branch)?;
        Ok(repo.meta(head)?.cseq)
    }

    // ---- mutate (STD-PROTO-010) ----

    /// A package request (STD-PROTO-014 since 1.0-rc12): the staging of an installation,
    /// an upgrade or a removal on the body's branch as the principal of the session, with
    /// the grants of the session (STD-PKG-022).
    fn package_mutation(
        &mut self,
        session: &Session,
        b: &Map<String, Value>,
        kind: &str,
        branch: &str,
    ) -> Result<Value, BpaError> {
        let Some(v) = b.get(kind).and_then(Value::as_object) else {
            return Err(invalid(&format!("{kind} is a map")));
        };
        if b.get("validate_only") == Some(&json!(true)) {
            return Err(invalid("validate_only applies to port and commit"));
        }
        if ["process", "principal", "target", "branch", "grants"]
            .iter()
            .any(|k| v.contains_key(*k))
        {
            return Err(invalid(
                "the principal, the grants and the target come from the session and the message",
            ));
        }
        let mut i = v.clone();
        i.insert("target".into(), json!(branch));
        i.insert("principal".into(), json!(session.principal));
        if let Some(g) = &session.grants {
            i.insert("grants".into(), json!(g));
        }
        let i = session.who(Value::Object(i));
        let r = if kind == "buk_install" {
            self.buk_install(&i)?
        } else {
            self.buk_remove(&i)?
        };
        Ok(json!({"commits": [], "versions": {}, "warnings": [], "result": r}))
    }

    fn mutate(&mut self, session: &mut Session, b: &Map<String, Value>) -> Result<Value, BpaError> {
        let branch = b
            .get("branch")
            .and_then(Value::as_str)
            .unwrap_or("main")
            .to_string();
        let versioning = VERSIONING
            .iter()
            .chain(LEDGER_MUTATIONS.iter())
            .chain(WORKFLOW_MUTATIONS.iter())
            .chain(PACKAGE_MUTATIONS.iter())
            .copied()
            .find(|k| b.contains_key(*k));
        if versioning.is_some() {
            let mut all = vec!["port", "commit"];
            all.extend(VERSIONING);
            all.extend(LEDGER_MUTATIONS);
            all.extend(WORKFLOW_MUTATIONS);
            all.extend(PACKAGE_MUTATIONS);
            one_of(
                b,
                &all,
                "mutate carries exactly one of port, commit, create_branch, change_set, merge, revert, bulk",
            )?;
        } else if b.contains_key("port") == b.contains_key("commit") {
            return Err(invalid("mutate carries port or commit"));
        }
        let key = b
            .get("idempotency_key")
            .and_then(Value::as_str)
            .map(str::to_string);
        let payload: Map<String, Value> = b
            .iter()
            .filter(|(k, _)| k.as_str() != "idempotency_key")
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let hash = content_id("ubos.chunk.v1", &Value::Object(payload))?;
        if let Some(k) = &key
            && let Some((h, body)) = session.idem.get(k)
        {
            if *h != hash {
                return Err(BpaError::new("TXN.IDEMPOTENCY_MISMATCH", ""));
            }
            let mut body = body.clone();
            // STD-TXN-060 since 1.0-rc10 (finding B-5): a deferred request repeated under
            // its key answers with its pending change as it is now
            if let Some(id) = body["pending"]["pending_change_id"]
                .as_str()
                .map(str::to_string)
            {
                body["pending"] = self.ubtp_pending(&id)?;
            }
            return Ok(body);
        }
        // STD-TXN-040: a key is scoped by the principal, not by the session. A key the
        // kernel already recorded (in an earlier session: a client retrying after a lost
        // reply) returns the first result before the base is checked, since the first
        // attempt moved the head; new requests carry the key into their process, so the
        // record is written with the commit.
        let validate_only = b.get("validate_only") == Some(&json!(true));
        let mut replayed = None;
        if let Some(k) = key
            .as_ref()
            .filter(|_| !validate_only && versioning.is_none())
        {
            let request = match (b.get("commit"), b.get("port").unwrap_or(&Value::Null)) {
                (Some(c), _) => {
                    json!({"branch": branch, "changes": c.get("changes").cloned().unwrap_or(json!([]))})
                }
                (None, p) => json!({"branch": branch, "target": p["target"], "port": p["name"],
                    "params": p.get("params").cloned().filter(|v| !v.is_null()).unwrap_or_else(|| json!({}))}),
            };
            let kernel_hash = content_id("ubos.chunk.v1", &request)?;
            replayed = self.replay(&session.principal, &canonical(&json!(k))?, &kernel_hash)?;
        }
        if let Some(r) = replayed {
            let body = self.replayed_response(&branch, b.contains_key("commit"), &r)?;
            if let Some(k) = key {
                session.idem.insert(k, (hash, body.clone()));
            }
            return Ok(body);
        }
        if let Some(base) = b.get("base").filter(|v| !v.is_null()) {
            let head = self.head_cseq(&branch)?;
            if *base != json!(head) {
                return Err(BpaError::with_details(
                    "TXN.HEAD_MOVED",
                    json!({"head": head}),
                ));
            }
        }
        let mut extra = Map::new();
        for k in ["message", "reason"] {
            if let Some(v) = b.get(k).and_then(Value::as_str).filter(|t| !t.is_empty()) {
                extra.insert(k.into(), json!(v));
            }
        }
        if let Some(k) = key
            .as_ref()
            .filter(|_| !validate_only && versioning.is_none())
        {
            extra.insert("idempotency_key".into(), json!(k));
        }
        let body = if let Some(kind) = versioning.filter(|k| PACKAGE_MUTATIONS.contains(k)) {
            self.package_mutation(session, b, kind, &branch)?
        } else if let Some(kind) = versioning.filter(|k| WORKFLOW_MUTATIONS.contains(k)) {
            self.workflow_mutation(session, b, kind, &branch, extra)?
        } else if let Some(kind) = versioning.filter(|k| LEDGER_MUTATIONS.contains(k)) {
            self.ledger_mutation(session, b, kind, &branch, extra)?
        } else if let Some(kind) = versioning {
            self.versioning(session, b, kind, &branch, extra)?
        } else if let Some(c) = b.get("commit") {
            let changes = match c
                .as_object()
                .and_then(|o| o.get("changes"))
                .and_then(Value::as_array)
            {
                Some(ch) => ch.clone(),
                None => return Err(invalid("commit is {changes}")),
            };
            if !self.session_permitted(session, &branch, "commit.raw")? {
                return Err(err(
                    "IAM.DENIED",
                    "raw commits need the commit.raw permission",
                ));
            }
            if b.get("validate_only") == Some(&json!(true)) {
                let r = self.validate(&session.who(json!({"branch": branch, "changes": changes, "process": session.process(extra)})))?;
                json!({"validated": true, "violations": r["violations"], "warnings": r["warnings"]})
            } else {
                let pid = self.next_pid();
                extra.insert("process_id".into(), json!(pid));
                let r = self.commit(&session.who(json!({"branch": branch, "changes": changes, "process": session.process(extra)})))?;
                json!({"process_id": pid, "commits": [r["commit_id"]], "versions": r["versions"],
                    "warnings": r.get("warnings").cloned().unwrap_or_else(|| json!([])),
                    "result": {"cseq": r["cseq"], "entries": r["entries"], "retroactive": r["retroactive"]}})
            }
        } else {
            let p = &b["port"];
            let (Some(target), Some(name)) = (s(p, "target"), s(p, "name")) else {
                return Err(invalid("port is {target, name, params}"));
            };
            if b.get("validate_only") == Some(&json!(true)) {
                return Err(err(
                    "LOGIC.NOT_AVAILABLE",
                    "the preview of a port call comes with the simulation of PH-2",
                ));
            }
            let pid = self.next_pid();
            extra.insert("process_id".into(), json!(pid));
            // STD-TXN-060 (PH-2 step 4b): a `require` decision stores the changes of the
            // process as a pending change; the response names it with its steps
            let mut i = json!({"branch": branch, "target": target, "port": name,
                "params": p.get("params").cloned().filter(|v| !v.is_null()).unwrap_or_else(|| json!({})),
                "process": session.process(extra), "ctx": session.ctx(), "defer": true,
                // DEC-133 (finding SEC-2950-1): a caller that may neither call the port
                // nor read the target is answered as for an unknown object, before the
                // lifecycle of the object is looked at
                "admit": true});
            if let Some(g) = &session.grants {
                i["grants"] = json!(g);
            }
            if !session.roles.is_empty() {
                i["roles"] = json!(session.roles);
            }
            match self.execute(&i) {
                Ok(r) if r.get("pending").is_some_and(|p| !p.is_null()) => {
                    let id = r["pending"]["pending_change_id"]
                        .as_str()
                        .unwrap_or_default()
                        .to_string();
                    json!({"process_id": pid, "pending": self.ubtp_pending(&id)?,
                        "commits": [], "versions": {}, "warnings": [], "result": null})
                }
                Ok(r) => {
                    let (mut commits, mut versions) = (Vec::new(), Map::new());
                    if let Some(cseq) = r.get("cseq").and_then(Value::as_u64).filter(|c| *c > 0) {
                        let mut repo = Repo::new(self.store.as_mut(), &self.registry);
                        let cid = repo.commit_at(&branch, Some(cseq))?;
                        let c = repo.commit(cid)?;
                        commits.push(json!(c.commit_id));
                        let ids: Vec<String> = c.ops.keys().cloned().collect();
                        for (oid, o) in repo.objects_in_ids(&branch, cseq, &ids)? {
                            versions.insert(oid, json!(o.head));
                        }
                    }
                    json!({"process_id": pid, "commits": commits, "versions": versions, "warnings": [],
                        "result": r.get("result").cloned().unwrap_or(Value::Null)})
                }
                Err(e) => return Err(e),
            }
        };
        if let Some(k) = key {
            session.idem.insert(k, (hash, body.clone()));
        }
        Ok(body)
    }

    /// The pending change of a deferred port call as a response carries it (STD-PROTO-010
    /// since 1.0-rc10): the stored pending change as it is now, with the `steps` its
    /// requirements name.
    fn ubtp_pending(&mut self, id: &str) -> Result<Value, BpaError> {
        let mut view = self.pending_change(&json!({"pending_change_id": id}))?;
        let mut steps: Vec<Value> = Vec::new();
        for req in view["requirements"].as_array().into_iter().flatten() {
            if !steps.contains(&req["step"]) {
                steps.push(req["step"].clone());
            }
        }
        view["steps"] = Value::Array(steps);
        Ok(view)
    }

    // ---- versioning requests (STD-PROTO-014, since 1.0-rc4) ----

    /// The head of every branch.
    fn branch_heads(&mut self) -> Result<BTreeMap<String, u64>, BpaError> {
        let mut out = BTreeMap::new();
        for name in self.store.branch_names()? {
            if let Some(b) = self.store.branch(&name)? {
                out.insert(name, b.head);
            }
        }
        Ok(out)
    }

    /// A versioning request of `mutate`: the operation it names, with the commits it made
    /// and the versions they wrote.
    fn versioning(
        &mut self,
        session: &Session,
        b: &Map<String, Value>,
        kind: &str,
        branch: &str,
        extra: Map<String, Value>,
    ) -> Result<Value, BpaError> {
        let Some(v) = b.get(kind).and_then(Value::as_object).cloned() else {
            return Err(invalid(&format!("{kind} is a map")));
        };
        if b.get("validate_only") == Some(&json!(true)) {
            return Err(invalid("validate_only applies to port and commit"));
        }
        if let Some(p) = permission(kind, &v) {
            let on = self.permission_branch(kind, &v, branch)?;
            if !self.session_permitted(session, &on, p)? {
                return Err(err(
                    "IAM.DENIED",
                    &format!("{kind} needs the {p} permission"),
                ));
            }
        }
        let before = self.branch_heads()?;
        let mut pid = None;
        let process = |pid: &mut Option<String>, this: &mut Self| {
            let id = this.next_pid();
            let mut x = extra.clone();
            x.insert("process_id".into(), json!(id));
            *pid = Some(id);
            session.process(x)
        };
        let r = match kind {
            "create_branch" => {
                let name = v.get("name").cloned().unwrap_or(Value::Null);
                let mut i = pick(&v, &["name", "time"]);
                i["from"] = v.get("from").cloned().unwrap_or_else(|| json!(branch));
                let r = self.other("create_branch", &session.who(i))?;
                json!({"branch": name, "head": r["head"]})
            }
            "change_set" => {
                let mut i = pick(
                    &v,
                    &[
                        "action",
                        "id",
                        "source",
                        "target",
                        "title",
                        "description",
                        "resolutions",
                        // the members of an approval (STD-LGS-043; C-8 of DEC-102)
                        "on_behalf_of",
                        "comment",
                        "preview",
                        "signature",
                    ],
                );
                let action = s(&i, "action").unwrap_or_default().to_string();
                if action == "open" && i.get("target").is_none() {
                    i["target"] = json!(branch);
                }
                if action == "approve" || action == "reject" {
                    i["approver"] = json!(session.principal);
                }
                self.change_set(&session.who(i))?
            }
            "merge" => {
                let mut i = pick(&v, &["source", "resolutions"]);
                i["target"] = json!(branch);
                i["process"] = process(&mut pid, self);
                self.merge(&session.who(i))?
            }
            "revert" => {
                let mut i = pick(
                    &v,
                    &[
                        "process_id",
                        "change_set",
                        "time",
                        "commit",
                        "reversal_ids",
                        "resolutions",
                        "dry_run",
                    ],
                );
                i["branch"] = json!(branch);
                if v.get("dry_run") != Some(&json!(true)) {
                    i["process"] = process(&mut pid, self);
                }
                self.revert(&session.who(i))?
            }
            _ => {
                let mut i = pick(&v, &["changes", "max_changes", "mode", "staging"]);
                let id = match v.get("resume").filter(|x| !x.is_null()) {
                    Some(r) => {
                        i["resume"] = json!(true);
                        let id = r.as_str().unwrap_or_default().to_string();
                        self.ubtp_pid = Some(id.clone());
                        id
                    }
                    None => self.next_pid(),
                };
                i["process_id"] = json!(id);
                i["branch"] = json!(branch);
                i["process"] = session.process(extra.clone());
                pid = Some(id);
                self.bulk(&session.who(i))?
            }
        };
        let (commits, versions) = self.made_since(&before)?;
        let mut body =
            json!({"commits": commits, "versions": versions, "warnings": [], "result": r});
        if let Some(p) = pid {
            body["process_id"] = json!(p);
        }
        Ok(body)
    }

    /// The commits made since the branch heads `before` and the versions they wrote: on
    /// each branch whose head moved, back along the first parents to the head before or to
    /// the commit the branch was created from.
    fn made_since(
        &mut self,
        before: &BTreeMap<String, u64>,
    ) -> Result<(Vec<Value>, Map<String, Value>), BpaError> {
        let after = self.branch_heads()?;
        let mut made = BTreeSet::new();
        let mut repo = Repo::new(self.store.as_mut(), &self.registry);
        for (name, head) in &after {
            let stop = before.get(name).copied();
            let mut id = *head;
            while Some(id) != stop {
                let c = repo.commit(id)?;
                if c.branch != *name || !made.insert(id) {
                    break;
                }
                match c.parents.first() {
                    Some(p) => id = *p,
                    None => break,
                }
            }
        }
        let (mut commits, mut versions) = (Vec::new(), Map::new());
        for id in made {
            let c = repo.commit(id)?;
            commits.push(json!(c.commit_id));
            let ids: Vec<String> = c.ops.keys().cloned().collect();
            for (oid, o) in repo.objects_in_ids(&c.branch, c.cseq, &ids)? {
                versions.insert(oid, json!(o.head));
            }
        }
        Ok((commits, versions))
    }

    // ---- workflow requests (STD-PROTO-014, since 1.0-rc10; PH-2 step 6d) ----

    /// `start_workflow`, `deliver_event` and `complete_task` as request kinds of `mutate`
    /// with the permissions `workflow.start`, `event.deliver` and `task.complete`: the
    /// principal and the branch come from the session and the message, and the response
    /// lists the commits the operation made on the branch.
    fn workflow_mutation(
        &mut self,
        session: &mut Session,
        b: &Map<String, Value>,
        kind: &str,
        branch: &str,
        extra: Map<String, Value>,
    ) -> Result<Value, BpaError> {
        let Some(v) = b.get(kind).and_then(Value::as_object) else {
            return Err(invalid(&format!("{kind} is a map")));
        };
        if b.get("validate_only")
            .is_some_and(|x| *x != json!(false) && !x.is_null())
        {
            return Err(invalid("validate_only applies to port and commit"));
        }
        if [
            "process",
            "principal",
            "approver",
            "delegator",
            "branch",
            "roles",
        ]
        .iter()
        .any(|k| v.contains_key(*k))
        {
            return Err(invalid(
                "the principal and the branch come from the session and the message",
            ));
        }
        // the start of a workflow is decided for the workflow, not for the branch alone
        // (PH-4 step 4, DEC-141 item 1): a definition that does not resolve is decided
        // as the permission of the branch, and answered by the operation
        let definition = match kind {
            "start_workflow" => self
                .wf_ref(
                    branch,
                    v.get("definition"),
                    crate::workflows::DEFINITION_CLASS,
                )
                .ok(),
            _ => None,
        };
        let permitted = match (work_permission(kind), &definition) {
            (Some(_), Some((oid, o))) => {
                let mut who = session.who(json!({}));
                if let Some(g) = &session.grants {
                    who["grants"] = json!(g);
                }
                self.start_permitted(&who, branch, (oid, &o.slug))?
            }
            (Some(perm), None) => self.session_permitted(session, branch, perm)?,
            (None, _) => true,
        };
        if let Some(perm) = work_permission(kind)
            && !permitted
        {
            return Err(err(
                "IAM.DENIED",
                &format!("{kind} needs the {perm} permission"),
            ));
        }
        let before = self.branch_heads()?;
        let mut i = v.clone();
        let who = json!(session.principal);
        let r = match kind {
            // the principal of a decision is the session's, never the body's
            "approve" => {
                i.insert("approver".into(), who);
                if !session.roles.is_empty() {
                    i.insert("roles".into(), json!(session.roles));
                } else if let Some(role) = &session.role {
                    i.insert("roles".into(), json!([role]));
                }
                self.approve(&Value::Object(i))?
            }
            "withdraw" => {
                i.insert("principal".into(), who);
                self.withdraw_pending_change(&Value::Object(i))?
            }
            // the approver who passes the place on is the session's principal
            "reassign" => {
                i.insert("principal".into(), who);
                self.reassign_pending_change(&Value::Object(i))?
            }
            "delegation" => {
                i.insert("delegator".into(), who);
                self.delegation(&Value::Object(i))?
            }
            "complete_task" => {
                i.insert("branch".into(), json!(branch));
                i.insert("principal".into(), who);
                self.complete_task(&Value::Object(i))?
            }
            "rule_tests" => {
                i.insert("branch".into(), json!(branch));
                self.rule_tests(&Value::Object(i))?
            }
            _ => {
                i.insert("branch".into(), json!(branch));
                i.insert("process".into(), session.process(extra));
                if kind == "start_workflow" && !session.roles.is_empty() {
                    i.insert("roles".into(), json!(session.roles));
                }
                match kind {
                    "start_workflow" => self.start_workflow(&Value::Object(i))?,
                    _ => self.deliver_event(&Value::Object(i))?,
                }
            }
        };
        // the commits on the branch of the message only
        let mut since = self.branch_heads()?;
        match before.get(branch) {
            Some(h) => since.insert(branch.to_string(), *h),
            None => since.remove(branch),
        };
        let (commits, versions) = self.made_since(&since)?;
        Ok(json!({"commits": commits, "versions": versions, "warnings": [], "result": r}))
    }

    // ---- ledger requests (STD-PROTO-014, since 1.0-rc9) ----

    /// A ledger operation as a request kind of `mutate`: the process and the branch come
    /// from the session and the message, the message's idempotency key is the key of the
    /// composite operation (STD-TXN-040), and the response lists every commit it made.
    fn ledger_mutation(
        &mut self,
        session: &mut Session,
        b: &Map<String, Value>,
        kind: &str,
        branch: &str,
        mut extra: Map<String, Value>,
    ) -> Result<Value, BpaError> {
        let Some(v) = b.get(kind).and_then(Value::as_object) else {
            return Err(invalid(&format!("{kind} is a map")));
        };
        if b.get("validate_only") == Some(&json!(true)) {
            return Err(invalid("validate_only applies to port and commit"));
        }
        if ["process", "principal", "branch"]
            .iter()
            .any(|k| v.contains_key(*k))
        {
            return Err(invalid(
                "the process and the branch come from the session and the message",
            ));
        }
        let perm = ledger_permission(kind);
        if !self.session_permitted(session, branch, perm)? {
            return Err(err(
                "IAM.DENIED",
                &format!("{kind} needs the {perm} permission"),
            ));
        }
        let before = self.branch_heads()?;
        let mut i = v.clone();
        let mut pid = None;
        let r = if kind == "rebuild_projection" {
            if i.remove("all_branches").is_none() {
                i.insert("branch".into(), json!(branch));
            }
            self.rebuild_projection(&Value::Object(i))?
        } else {
            i.insert("branch".into(), json!(branch));
            if kind != "match"
                || v.get("commit")
                    .is_some_and(|c| *c != json!(false) && !c.is_null())
            {
                let id = self.next_pid();
                if kind != "ingest" {
                    extra.insert("process_id".into(), json!(id));
                    pid = Some(id);
                }
            }
            if let Some(k) = b.get("idempotency_key").and_then(Value::as_str) {
                extra.insert("idempotency_key".into(), json!(k));
            }
            i.insert("process".into(), session.process(extra));
            let i = session.who(Value::Object(i));
            match kind {
                "close_period" => self.close_period(&i)?,
                "reopen_period" => self.reopen_period(&i)?,
                "match" => self.match_entries(&i)?,
                "unmatch" => self.unmatch(&i)?,
                "restate" => self.restate(&i)?,
                _ => self.ingest(&i)?,
            }
        };
        let (commits, versions) = self.made_since(&before)?;
        let mut body =
            json!({"commits": commits, "versions": versions, "warnings": [], "result": r});
        if let Some(p) = pid {
            body["process_id"] = json!(p);
        }
        Ok(body)
    }

    // ---- introspection requests (STD-PROTO-015, since 1.0-rc4) ----

    fn introspect(&mut self, b: &Map<String, Value>, kind: &str) -> Result<Value, BpaError> {
        let (branch, sel) = Self::coords(b);
        let Some(v) = b.get(kind).filter(|v| v.is_object()).cloned() else {
            return Err(invalid(&format!("{kind} is a map")));
        };
        if kind == "process" || kind == "replay" {
            let pid = s(&v, "process_id").unwrap_or_default().to_string();
            let item = if kind == "replay" {
                self.replay_process(&pid, None, None)?
            } else {
                let mut item = self.process_info(&pid)?;
                if v.get("journal") == Some(&json!(true)) {
                    item["journal"] = self.journal(&pid)?;
                }
                if v.get("metering") == Some(&json!(true)) {
                    item["metering"] = self.metering_record(&pid)?;
                }
                item
            };
            return Ok(json!({"items": [item], "evaluated_at": {}}));
        }
        let mut i = json!({"branch": branch});
        for (k, x) in &sel {
            if k != "asof" {
                i[k] = x.clone();
            }
        }
        let (view, _) = Repo::new(self.store.as_mut(), &self.registry).view(&branch, &i)?;
        let items = match kind {
            "class" => {
                let mut c = i.clone();
                c["class"] = v.get("name").cloned().unwrap_or(Value::Null);
                vec![self.other("class_at", &c)?]
            }
            "dispatch" => {
                let exts = {
                    let mut repo = Repo::new(self.store.as_mut(), &self.registry);
                    crate::relations::extensions_of(&mut repo, &view.state)?
                };
                let reg = self.registry.with_extensions(&exts)?;
                vec![reg.dispatch(
                    s(&v, "class").unwrap_or_default(),
                    s(&v, "port").unwrap_or_default(),
                    s(&v, "after"),
                )?]
            }
            "commit_info" => {
                let mut item = self.commit_info(&i)?;
                item["root"] = self.commit_record(&i)?["root"].clone();
                vec![item]
            }
            "merge_preview" => {
                vec![self.merge_preview(s(&v, "source").unwrap_or_default(), &branch)?]
            }
            _ => {
                let mut l = i.clone();
                l["class"] = v.get("class").cloned().unwrap_or(Value::Null);
                l["ledger_key"] = v.get("ledger_key").cloned().unwrap_or(Value::Null);
                if let Some(a) = sel.get("asof") {
                    l["asof"] = a.clone();
                }
                self.read_ledger(&l)?["entries"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default()
            }
        };
        Ok(json!({"items": items, "evaluated_at": view.evaluated_at}))
    }

    /// The response to a mutation the kernel replayed from its idempotency record: the
    /// commit, its versions and its process as the first attempt answered them.
    fn replayed_response(&mut self, branch: &str, raw: bool, r: &Value) -> Result<Value, BpaError> {
        let (mut commits, mut versions, mut pid) = (Vec::new(), Map::new(), Value::Null);
        if let Some(cseq) = r.get("cseq").and_then(Value::as_u64).filter(|c| *c > 0) {
            let mut repo = Repo::new(self.store.as_mut(), &self.registry);
            let cid = repo.commit_at(branch, Some(cseq))?;
            let c = repo.commit(cid)?;
            commits.push(json!(c.commit_id));
            pid = c.extra.get("process_id").cloned().unwrap_or(Value::Null);
            let ids: Vec<String> = c.ops.keys().cloned().collect();
            for (oid, o) in repo.objects_in_ids(branch, cseq, &ids)? {
                versions.insert(oid, json!(o.head));
            }
        }
        Ok(if raw {
            json!({"process_id": pid, "commits": commits, "versions": r.get("versions").cloned().unwrap_or(json!(versions)),
                "warnings": r.get("warnings").cloned().unwrap_or_else(|| json!([])),
                "result": {"cseq": r["cseq"], "entries": r["entries"], "retroactive": r["retroactive"]}})
        } else {
            json!({"process_id": pid, "commits": commits, "versions": versions, "warnings": [],
                "result": r.get("result").cloned().unwrap_or(Value::Null)})
        })
    }

    // ---- query (STD-PROTO-011) ----

    /// An aggregate query (STD-PROTO-011, since 1.0-rc9): the groups of STD-ISA-081 as
    /// `{key, rows, values}`, computed by the query host API of the kernel (DSN-DVM-905),
    /// which names the aggregated value `path` and answers flat groups.
    fn aggregate_message(
        &mut self,
        session: &mut Session,
        mut q: Map<String, Value>,
    ) -> Result<Value, BpaError> {
        const ROWS: &str = "\u{0}rows";
        let converted = q.get("convert").is_some_and(|c| !c.is_null());
        let stored = converted && q["convert"].get("rates").is_none_or(Value::is_null);
        let group_by: Vec<String> = q
            .get("group_by")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|g| g.as_str().map(str::to_string))
            .collect();
        let mut names = Vec::new();
        if let Some(Value::Array(aggs)) = q.get_mut("aggregates") {
            for a in aggs.iter_mut().filter_map(Value::as_object_mut) {
                if !a.contains_key("path")
                    && let Some(f) = a.remove("field")
                {
                    a.insert("path".into(), f);
                }
                if let Some(n) = a.get("as").and_then(Value::as_str) {
                    names.push(n.to_string());
                }
            }
            aggs.push(json!({"fn": "count", "as": ROWS}));
        }
        let r = self.query(&session.who(Value::Object(q)))?;
        let mut groups = Vec::new();
        for g in r["groups"].as_array().into_iter().flatten() {
            let mut key = Map::new();
            for k in &group_by {
                key.insert(k.clone(), g.get(k).cloned().unwrap_or(Value::Null));
            }
            if !converted && let Some(c) = g.get("currency") {
                key.insert("currency".into(), c.clone());
            }
            let values: Map<String, Value> = names
                .iter()
                .map(|n| (n.clone(), g.get(n).cloned().unwrap_or(Value::Null)))
                .collect();
            groups.push(json!({"key": key, "rows": g[ROWS], "values": values}));
        }
        let mut out = json!({"items": [], "groups": groups, "evaluated_at": r["evaluated_at"]});
        if stored && let Some(x) = r.get("rates") {
            out["rates"] = x.clone();
        }
        Ok(out)
    }

    /// The branch and the selectors of a query or subscribe body.
    fn coords(b: &Map<String, Value>) -> (String, Map<String, Value>) {
        let branch = b
            .get("branch")
            .and_then(Value::as_str)
            .unwrap_or("main")
            .to_string();
        let mut sel = Map::new();
        for k in ["time", "commit", "asof"] {
            if let Some(v) = b.get(k).filter(|v| !v.is_null()) {
                sel.insert(k.into(), v.clone());
            }
        }
        (branch, sel)
    }

    /// A read item of a query result: the read at the selectors with `object_id` and
    /// `class`.
    /// The sequence number of a commit of `branch`, from its metadata.
    fn cseq_of(&mut self, branch: &str, commit: &Value) -> Result<Value, BpaError> {
        let mut repo = Repo::new(self.store.as_mut(), &self.registry);
        let snap = repo.select(branch, &json!({"commit": commit}))?;
        Ok(json!(repo.meta(snap.commit)?.cseq))
    }

    /// A row of a query result. The query's row filter has authorized it for the session's
    /// principal at the same commit (DSN-DVM-820), so the row is read without a second
    /// policy evaluation (PH-1 step 19c).
    fn item(
        &mut self,
        branch: &str,
        oid: &str,
        sel: &Map<String, Value>,
    ) -> Result<Value, BpaError> {
        let mut i = json!({"branch": branch, "object_id": oid});
        for (k, v) in sel {
            i[k] = v.clone();
        }
        let (mut r, class) = self.read_classed(&i)?;
        r["object_id"] = json!(oid);
        r["class"] = json!(class);
        Ok(r)
    }

    /// The object a target names: a URI resolved in the state at the selectors, or an
    /// object identifier.
    fn object_of(
        &mut self,
        branch: &str,
        target: &Value,
        sel: &Map<String, Value>,
    ) -> Result<String, BpaError> {
        let Some(t) = target.as_str() else {
            return Err(invalid("a target is a URI or an object identifier"));
        };
        if !t.starts_with("ubos://") {
            return Ok(t.to_string());
        }
        let mut i = json!({"branch": branch});
        for (k, v) in sel {
            if k != "asof" {
                i[k] = v.clone();
            }
        }
        let (view, _) = Repo::new(self.store.as_mut(), &self.registry).view(branch, &i)?;
        crate::relations::resolve(&view.state, t, &self.store.authority())
            .ok_or_else(|| err("IAM.NOT_FOUND", "unknown object"))
    }

    fn query_message(
        &mut self,
        session: &mut Session,
        b: &Map<String, Value>,
    ) -> Result<Value, BpaError> {
        let kinds = [
            "read", "query", "view", "explain", "history", "timeline", "diff",
        ];
        if INTROSPECTION
            .iter()
            .chain(LEDGER_QUERIES.iter())
            .chain(WORK_QUERIES.iter())
            .chain(PACKAGE_QUERIES.iter())
            .any(|k| b.contains_key(*k))
        {
            let mut all = kinds.to_vec();
            all.extend(INTROSPECTION);
            all.extend(LEDGER_QUERIES);
            all.extend(WORK_QUERIES);
            all.extend(PACKAGE_QUERIES);
            let k = one_of(b, &all, "query carries exactly one request kind")?;
            // PH-3 step 3: where grants come from the policy set, these reads are decided
            // as `read` on the class they name, or on the branch. The reflection of a
            // class (`class {name}`) and the dispatch of a port (`dispatch {class, port}`)
            // show the model of that class, and are decided as `read` on it too (PH-3
            // step 6b, DEC-124): who may read no object of a class does not learn its
            // fields, its ports and where its logic is.
            {
                let (branch, _) = Self::coords(b);
                let class = b[k]
                    .get(if k == "class" { "name" } else { "class" })
                    .and_then(Value::as_str)
                    .map(str::to_string);
                if !self.read_permitted(&session.who(json!({})), &branch, class.as_deref())? {
                    return Err(BpaError::with_details(
                        "IAM.DENIED",
                        json!({"permission": "read", "request": k}),
                    ));
                }
            }
            if PACKAGE_QUERIES.contains(&k) {
                // STD-PROTO-015 (1.0-rc12, finding SV-6): the Buks of the branch and one
                // of them
                let v = b.get(k).and_then(Value::as_object).filter(|v| {
                    !["branch", "principal", "grants"]
                        .iter()
                        .any(|m| v.contains_key(*m))
                });
                let Some(v) = v else {
                    return Err(invalid(&format!(
                        "{k} is a map without branch and principal"
                    )));
                };
                let (branch, sel) = Self::coords(b);
                let mut i = v.clone();
                i.insert("branch".into(), json!(branch));
                i.extend(sel.into_iter().filter(|(m, _)| m != "asof"));
                let i = Value::Object(i);
                let items = if k == "buks" {
                    self.buks(&i)?["buks"].clone()
                } else {
                    json!([self.buk_info(&i)?])
                };
                return Ok(json!({"items": items, "evaluated_at": {}}));
            }
            if k == "pending_change" {
                // STD-PROTO-015 (1.0-rc10): the item is the stored pending change, with
                // the steps its requirements name
                let Some(v) = b.get(k).and_then(Value::as_object) else {
                    return Err(invalid("pending_change is a map"));
                };
                let id = v
                    .get("pending_change_id")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                return Ok(json!({"items": [self.ubtp_pending(id)?], "evaluated_at": {}}));
            }
            if LEDGER_QUERIES.contains(&k) {
                // STD-PROTO-015 (1.0-rc9): the reads of the ledger mechanisms, one item each
                let Some(v) = b.get(k).and_then(Value::as_object) else {
                    return Err(invalid(&format!("{k} is a map")));
                };
                let (branch, sel) = Self::coords(b);
                let mut i = v.clone();
                i.insert("branch".into(), json!(branch));
                i.extend(sel);
                let i = Value::Object(i);
                let mut r = match k {
                    "fx_rate" => self.fx_rate(&i)?,
                    "convert" => self.convert(&i)?,
                    "calendar" => self.calendar(&i)?,
                    "business_day" => self.business_day(&i)?,
                    "ledger_totals" => self.ledger_totals(&i)?,
                    "ledger_hierarchy" => self.ledger_hierarchy(&i)?,
                    "ledger_rollup" => self.ledger_rollup(&i)?,
                    "balance" => self.balance(&i)?,
                    _ => self.projections_info(&i)?,
                };
                let ev = r
                    .as_object_mut()
                    .and_then(|m| m.remove("evaluated_at"))
                    .unwrap_or(json!({}));
                return Ok(json!({"items": [r], "evaluated_at": ev}));
            }
            return self.introspect(b, k);
        }
        let k = one_of(
            b,
            &kinds,
            "query carries exactly one of read, query, view, explain, history, timeline, diff",
        )?;
        let (branch, sel) = Self::coords(b);
        let without_asof = |sel: &Map<String, Value>| -> Map<String, Value> {
            sel.iter()
                .filter(|(k, _)| k.as_str() != "asof")
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect()
        };
        match k {
            "read" => {
                let mut uri = s(&Value::Object(b.clone()), "read")
                    .unwrap_or_default()
                    .to_string();
                // the message's coordinates complete the selectors the URI lacks; a commit
                // implies its branch (STD-ADDR-002), so the default branch is not added to it
                let mut add = Vec::new();
                if b.contains_key("branch") || !sel.contains_key("commit") {
                    add.push(("branch".to_string(), json!(branch)));
                }
                for n in ["asof", "time", "commit"] {
                    if let Some(v) = sel.get(n) {
                        add.push((n.to_string(), v.clone()));
                    }
                }
                for (name, value) in add {
                    let text = match &value {
                        Value::String(t) => t.clone(),
                        other => other.to_string(),
                    };
                    if !uri.contains(&format!("?{name}=")) && !uri.contains(&format!("&{name}=")) {
                        uri.push(if uri.contains('?') { '&' } else { '?' });
                        uri.push_str(&format!("{name}={text}"));
                    }
                }
                let mut item = self.resolve(&json!(uri))?;
                let asked = b.get("schema_version").filter(|v| !v.is_null()).cloned();
                // the read is authorized on the object it resolved to, at the same commit
                // (DSN-DVM-804: not readable is not found)
                {
                    let b = s(&item, "branch").unwrap_or(&branch).to_string();
                    let oid = s(&item, "object_id").unwrap_or_default().to_string();
                    let mut i = session.who(json!({"branch": b, "object_id": oid}));
                    // the commit named by its sequence: a `commit` selector takes the view
                    // path, which materialises the branch state (PH-1 step 19c)
                    if let Some(c) = item["evaluated_at"].get(&b).filter(|c| !c.is_null()) {
                        i["time"] = self.cseq_of(&b, c)?;
                    }
                    if let Some(a) = sel.get("asof") {
                        i["asof"] = a.clone();
                    }
                    // STD-PROTO-011 (1.0-rc12, finding DM-9): the schema version the
                    // read asks for; one the class has not had is refused
                    if let Some(v) = &asked {
                        i["schema_version"] = v.clone();
                    }
                    match self.read(&i) {
                        Err(e) if e.code.starts_with("IAM.") => return Err(e),
                        Err(e) if asked.is_some() && e.code.starts_with("MODEL.") => {
                            return Err(e);
                        }
                        // STD-CLS-061: a read gives the body in the current schema
                        // version of the class; a version stored in another one is seen
                        // through its lenses, over the Protocol as in process (PH-2 step
                        // 22b, finding SV-1)
                        Ok(r)
                            if r.get("schema_version").is_some()
                                && r.get("version_hash") == item.get("version_hash") =>
                        {
                            item["body"] = r["body"].clone();
                            item["schema_version"] = r["schema_version"].clone();
                        }
                        _ => {}
                    }
                }
                let class = {
                    let vh = s(&item, "version_hash").unwrap_or_default().to_string();
                    Repo::new(self.store.as_mut(), &self.registry).version(&vh)?["class"].clone()
                };
                item["class"] = class;
                let ev = item
                    .as_object_mut()
                    .and_then(|m| m.remove("evaluated_at"))
                    .unwrap_or(json!({}));
                Ok(json!({"items": [item], "evaluated_at": ev}))
            }
            "query" => {
                let mut q = match &b["query"] {
                    Value::Object(q) => q.clone(),
                    other => {
                        let mut m = Map::new();
                        m.insert("text".into(), other.clone());
                        m
                    }
                };
                q.insert("branch".into(), json!(branch));
                for (k, v) in &sel {
                    q.insert(k.clone(), v.clone());
                }
                if q.get("aggregates").is_some_and(|a| !a.is_null()) {
                    return self.aggregate_message(session, q);
                }
                let r = self.query(&session.who(Value::Object(q)))?;
                let mut isel = without_asof(&sel);
                if let Some(a) = sel.get("asof") {
                    isel.insert("asof".into(), a.clone());
                }
                let ids: Vec<String> = r["objects"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|x| x.as_str().map(str::to_string))
                    .collect();
                let at = r["evaluated_at"][&branch].clone();
                let pinned = ["time", "commit", "tag", "tx_time"]
                    .iter()
                    .any(|k| sel.contains_key(*k));
                // without commit coordinates in the message, the rows are read at the commit
                // the query evaluated in one bulk read, or named by its sequence: a `commit`
                // selector takes the view path, which materialises the branch state for every
                // row (PH-1 step 19c, SUITE-NOD-BENCH)
                let bulk = if pinned {
                    isel.insert("commit".into(), at.clone());
                    None
                } else {
                    let cseq = self.cseq_of(&branch, &at)?;
                    isel.insert("time".into(), cseq.clone());
                    let asof = sel.get("asof").and_then(Value::as_str);
                    self.read_rows(&branch, cseq.as_u64().unwrap_or(0), &at, asof, &ids)?
                };
                let items = match bulk {
                    Some(rows) => rows,
                    None => {
                        let mut items = Vec::new();
                        for oid in &ids {
                            items.push(self.item(&branch, oid, &isel)?);
                        }
                        items
                    }
                };
                let mut out = json!({"items": items, "evaluated_at": r["evaluated_at"]});
                if let Some(c) = r.get("cursor").filter(|v| !v.is_null()) {
                    out["cursor"] = c.clone();
                }
                Ok(out)
            }
            "view" => Err(err(
                "LOGIC.NOT_AVAILABLE",
                "view payloads come with the views of PH-1 step 13",
            )),
            "explain" => {
                let e = &b["explain"];
                let oid = self.object_of(&branch, &e["target"], &sel)?;
                let mut ctx = json!({"principal_kind": session.kind, "channel": "api"});
                if let Some(r) = &session.role {
                    ctx["role"] = json!(r);
                }
                if let Some(a) = &session.auth_level {
                    ctx["auth_level"] = json!(a);
                }
                let mut i = json!({"branch": branch, "object_id": oid, "ctx": ctx});
                for (k, v) in &sel {
                    i[k] = v.clone();
                }
                let kind = s(e, "kind").unwrap_or("cascade");
                let mut r = match kind {
                    "cascade" => {
                        i["property"] = e["property"].clone();
                        self.explain_cascade(&i)?
                    }
                    "decision" => {
                        i["port"] = e["port"].clone();
                        if let Some(p) = e.get("params").filter(|v| !v.is_null()) {
                            i["params"] = p.clone();
                        }
                        let mut r = self.decide(&i)?;
                        let (_, _, ev, _) = self.object_view(&branch, &i, &oid)?;
                        r["evaluated_at"] = json!(ev);
                        r
                    }
                    _ => return Err(invalid("explain kind is cascade or decision")),
                };
                let ev = r
                    .as_object_mut()
                    .and_then(|m| m.remove("evaluated_at"))
                    .unwrap_or(json!({}));
                Ok(json!({"items": [r], "evaluated_at": ev}))
            }
            "history" => {
                let h = &b["history"];
                let oid = self.object_of(&branch, &h["target"], &sel)?;
                let mut i = json!({"branch": branch, "object_id": oid});
                for k in ["from", "to"] {
                    if let Some(v) = h.get(k).filter(|v| !v.is_null()) {
                        i[k] = v.clone();
                    }
                }
                let r = self.history(&session.who(i))?;
                Ok(json!({"items": r["commits"], "evaluated_at": r["evaluated_at"]}))
            }
            "timeline" => {
                let t = &b["timeline"];
                let oid = self.object_of(&branch, &t["target"], &sel)?;
                let mut i = json!({"branch": branch, "object_id": oid,
                    "from": t.get("from").cloned().filter(|v| !v.is_null()).unwrap_or_else(|| json!("0001-01-01"))});
                if let Some(v) = t.get("to").filter(|v| !v.is_null()) {
                    i["to"] = v.clone();
                }
                for (k, v) in &sel {
                    i[k] = v.clone();
                }
                let r = self.read_range(&session.who(i))?;
                Ok(json!({"items": r["segments"], "evaluated_at": r["evaluated_at"]}))
            }
            _ => {
                let d = &b["diff"];
                let items =
                    Repo::new(self.store.as_mut(), &self.registry).diff(&d["from"], &d["to"])?;
                Ok(json!({"items": items, "evaluated_at": {}}))
            }
        }
    }

    // ---- subscriptions (STD-PROTO-012, -013) ----

    fn subscribe(
        &mut self,
        session: &mut Session,
        b: &Map<String, Value>,
    ) -> Result<Value, BpaError> {
        let kind = one_of(
            b,
            &["target", "query", "events"],
            "subscribe carries exactly one of target, query, events",
        )?;
        let branch = b
            .get("branch")
            .and_then(Value::as_str)
            .unwrap_or("main")
            .to_string();
        let head = self.head_cseq(&branch)?;
        let retention = Limits::default().retention;
        let events = kind == "events";
        let released = if events {
            self.timer_effects(&branch)?.len() as u64
        } else {
            0
        };
        let (cseq, n) = match b.get("from_cursor").filter(|v| !v.is_null()) {
            Some(c) => {
                let (cb, cseq, n) = ubos_proto::parse_cursor(c)?;
                if cb != branch {
                    return Err(invalid("the cursor names another branch"));
                }
                if cseq > head || (events && n > released) {
                    return Err(invalid("the cursor is ahead of the branch"));
                }
                if head - cseq > retention {
                    return Err(BpaError::with_details(
                        "INT.CURSOR_EXPIRED",
                        json!({"retention": retention, "head": ubos_proto::cursor(&branch, head, 0)}),
                    ));
                }
                (cseq, if events { n } else { 0 })
            }
            None => (head, released),
        };
        let spec = b[kind].clone();
        let mut sub = Subscription {
            kind: kind.to_string(),
            spec: spec.clone(),
            branch: branch.clone(),
            cseq,
            n,
            object_id: None,
            unacked: Vec::new(),
            queued: Vec::new(),
        };
        match kind {
            "target" => {
                let oid = match spec.as_str() {
                    Some(t) => {
                        let (view, _) = Repo::new(self.store.as_mut(), &self.registry)
                            .view(&branch, &json!({}))?;
                        crate::relations::resolve(&view.state, t, &self.store.authority())
                    }
                    None => None,
                };
                sub.object_id = Some(oid.ok_or_else(|| err("IAM.NOT_FOUND", "unknown object"))?);
            }
            "query" => {
                let Some(q) = spec
                    .as_object()
                    .filter(|q| q.get("from").is_some_and(Value::is_string))
                else {
                    return Err(err(
                        "QRY.INVALID_QUERY",
                        "a subscription query is a DAT-Query",
                    ));
                };
                let mut q = q.clone();
                q.insert("branch".into(), json!(branch));
                q.insert("limit".into(), json!(1));
                self.query(&Value::Object(q))?;
            }
            _ => {}
        }
        session.next_sub += 1;
        let n = session.next_sub;
        session.subs.insert(n, sub);
        Ok(
            json!({"subscription_id": format!("sub-{n}"), "cursor": ubos_proto::cursor(&branch, cseq, n)}),
        )
    }

    fn sub_number(session: &Session, b: &Map<String, Value>) -> Result<u64, BpaError> {
        let sid = b
            .get("subscription_id")
            .and_then(Value::as_str)
            .unwrap_or_default();
        sid.strip_prefix("sub-")
            .and_then(|n| n.parse::<u64>().ok())
            .filter(|n| session.subs.contains_key(n))
            .ok_or_else(|| err("IAM.NOT_FOUND", "unknown subscription"))
    }

    fn unsubscribe(session: &mut Session, b: &Map<String, Value>) -> Result<Value, BpaError> {
        let n = Self::sub_number(session, b)?;
        session.subs.remove(&n);
        Ok(json!({"subscription_id": format!("sub-{n}")}))
    }

    fn ack_emits(session: &mut Session, b: &Map<String, Value>) -> Result<Value, BpaError> {
        let n = Self::sub_number(session, b)?;
        let cursor = b.get("cursor").cloned().unwrap_or(Value::Null);
        let (_, cseq, k) = ubos_proto::parse_cursor(&cursor)?;
        if let Some(sub) = session.subs.get_mut(&n) {
            sub.unacked.retain(|(pos, _)| *pos > (cseq, k));
        }
        Ok(json!({"subscription_id": format!("sub-{n}"), "cursor": cursor}))
    }

    /// The effects released on a branch without a commit, in outbox order (STD-TIME-050);
    /// the store keeps them under commit sequence 0.
    fn timer_effects(&mut self, branch: &str) -> Result<Vec<Value>, BpaError> {
        self.store.outbox_released(branch, 0)
    }

    /// An event of an emit body.
    fn event(e: &Value) -> Value {
        json!({"event_id": e["effect_id"], "type": e["type"], "object_id": e.get("object_id").cloned().unwrap_or(Value::Null),
            "payload": e.get("payload").cloned().unwrap_or_else(|| json!({}))})
    }

    /// The changes (or events) of a commit for a subscription; `None` when it has none.
    fn changes_of(
        &mut self,
        sub: &Subscription,
        cseq: u64,
    ) -> Result<Option<Vec<Value>>, BpaError> {
        let branch = sub.branch.clone();
        if sub.kind == "events" {
            let types: Vec<String> = sub
                .spec
                .get("types")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect();
            // released effects, acknowledged or not: a host acknowledges the outbox
            // after every operation
            let evs: Vec<Value> = self
                .store
                .outbox_released(&branch, cseq)?
                .into_iter()
                .filter(|e| {
                    types.is_empty() || s(e, "type").is_some_and(|t| types.iter().any(|x| x == t))
                })
                .map(|e| Self::event(&e))
                .collect();
            return Ok(if evs.is_empty() { None } else { Some(evs) });
        }
        let (commit_id, ops) = {
            let mut repo = Repo::new(self.store.as_mut(), &self.registry);
            let cid = repo.commit_at(&branch, Some(cseq))?;
            let c = repo.commit(cid)?;
            (c.commit_id, c.ops)
        };
        let mut changed: Vec<String> = ops.keys().cloned().collect();
        let objects = Repo::new(self.store.as_mut(), &self.registry)
            .objects_in_ids(&branch, cseq, &changed)?;
        if sub.kind == "target" {
            changed.retain(|o| Some(o) == sub.object_id.as_ref());
        } else {
            let mut q = sub.spec.as_object().cloned().unwrap_or_default();
            q.insert("branch".into(), json!(branch));
            q.insert("commit".into(), json!(commit_id));
            q.insert("limit".into(), json!(1000));
            let matching: BTreeSet<String> = self.query(&Value::Object(q))?["objects"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect();
            let cls = s(&sub.spec, "from").unwrap_or_default().to_string();
            changed.retain(|o| {
                matching.contains(o)
                    || objects.get(o).is_some_and(|ob| {
                        self.registry
                            .class(&ob.class)
                            .map(|c| c.linearization.contains(&cls))
                            .unwrap_or(false)
                    })
            });
        }
        let mut items = Vec::new();
        for oid in changed {
            let Some(o) = objects.get(&oid) else {
                continue;
            };
            let kind = ops[&oid]
                .last()
                .and_then(|op| s(op, "kind"))
                .unwrap_or("update");
            let op = match kind {
                "create" => "added",
                "end" => "ended",
                _ => "changed",
            };
            items.push(json!({"object_id": oid, "class": o.class, "op": op, "version_hash": o.head, "cseq": cseq}));
        }
        Ok(if items.is_empty() { None } else { Some(items) })
    }

    /// Deliver the emits of the commits since each subscription's cursor, within the
    /// window of unacknowledged emits.
    fn catch_up(&mut self, session: &mut Session) -> Result<Vec<Value>, BpaError> {
        let mut out = Vec::new();
        let numbers: Vec<u64> = session.subs.keys().copied().collect();
        for n in numbers {
            let mut sub = session.subs[&n].clone();
            let head = self.head_cseq(&sub.branch)?;
            while sub.cseq < head {
                sub.cseq += 1;
                let Some(items) = self.changes_of(&sub, sub.cseq)? else {
                    continue;
                };
                let mut body = json!({"subscription_id": format!("sub-{n}"), "cursor": ubos_proto::cursor(&sub.branch, sub.cseq, sub.n)});
                body[if sub.kind == "events" {
                    "events"
                } else {
                    "changes"
                }] = json!(items);
                sub.queued.push(((sub.cseq, sub.n), body));
            }
            if sub.kind == "events" {
                // effects released without a commit follow the commits, one frame each (1.0-rc6)
                let types: Vec<String> = sub
                    .spec
                    .get("types")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect();
                let timers = self.timer_effects(&sub.branch)?;
                for e in timers.iter().skip(sub.n as usize) {
                    sub.n += 1;
                    if !types.is_empty()
                        && !s(e, "type").is_some_and(|t| types.iter().any(|x| x == t))
                    {
                        continue;
                    }
                    let body = json!({"subscription_id": format!("sub-{n}"),
                        "cursor": ubos_proto::cursor(&sub.branch, sub.cseq, sub.n), "events": [Self::event(e)]});
                    sub.queued.push(((sub.cseq, sub.n), body));
                }
            }
            while !sub.queued.is_empty() && (sub.unacked.len() as u64) < session.window {
                let e = sub.queued.remove(0);
                out.push(ubos_proto::frame(
                    &session.sid(),
                    "emit",
                    e.1.clone(),
                    None,
                    None,
                ));
                sub.unacked.push(e);
            }
            session.subs.insert(n, sub);
        }
        Ok(out)
    }
}

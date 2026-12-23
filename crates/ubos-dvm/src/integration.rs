//! Connectors and the calls made before a commit (PH-2 step 6b, DEC-105): STD-ISA-090 as
//! far as the kernel decides it, STD-TXN-051 and DSN-DVM-536.
//!
//! A connector is an object of the genesis class `Connector` (`DAT-Connector`). The
//! kernel checks its declaration at the commit and every call of it; the outside world
//! is the host's (`connector.call` of CTR-002), or the scripted responses of the
//! conformance adapter (`connector_stub`).
//!
//! **Calls after commit.** `call.connector` with `when: after_commit` requests an effect
//! `connector.call`, written to the outbox by the flush like every other effect
//! (STD-TXN-050, DSN-DVM-534).
//!
//! **Calls before commit.** `when: now` makes the exchange while the process runs. The
//! response is journaled (STD-CTX-011). Before the exchange the call is written to the
//! record of the process in `connector_call` — outside the commit of the process, so it
//! is there whatever happens to the process (DSN-DVM-536):
//!
//! | State | Meaning |
//! |---|---|
//! | `open` | the process runs; its calls are listed |
//! | `committing` | the fence: the process is about to commit and can no longer be compensated by a sweep unless its commit is absent |
//! | `settled` | the process ended and nothing was compensated |
//! | `compensated` | the calls were compensated: made, queued in the outbox or declared `none` |
//!
//! When the process fails — including an attempt that is retried — the compensation
//! operation of each call is invoked with the call's request, last call first, under the
//! idempotency key `comp:<process>:<seq>` (`comp:<process>:<seq>:<n>` in attempt `n` from
//! the second on, 1.0-rc11). A compensation that cannot be made now is
//! released as an effect `connector.compensation` (`<process>/c<seq>`, `…r<n>`), which the host
//! delivers until it is acknowledged ([`Engine::deliver_connector_effect`]). The
//! compensations are recorded with the calls and shown by `process_info`.
//!
//! A process that never ends (its node stopped) leaves its record `open` or `committing`
//! with a lease. [`Engine::sweep_connector_calls`] decides such records after the lease:
//! a `committing` record whose commit exists is settled, every other one is compensated.
//! The process itself commits only through the fence, so a swept process does not commit.
//!
//! | Operation | Input | Result |
//! |---|---|---|
//! | `egress_allow` | `{hosts}` | `{hosts}`: the egress allow-list of the VAE |
//! | `connector_stub` | `{branch?, connector, operation, responses}` | `{connector, operation, scripted}` (STD-CONF-005) |
//! | `exchanges` | `{}` | `{exchanges}`: the recorded exchanges, redacted |
//! | `connector_calls` | `{process_id}` | the record of the calls of a process before its commit; kernel operation |
//! | `sweep_connector_calls` | `{limit?}` | `{settled, compensated}`; kernel operation |
//! | `deliver_connector_effect` | `{effect_id}` | `{effect_id, outcome, response?}`; kernel operation |

use crate::stateful::Engine;
use serde_json::{Map, Value, json};
use ubos_model::Registry;
use ubos_types::values::{LEVELS, validate_value};
use ubos_types::{BpaError, names};
use ubos_version::{ObjectState, Repo, Tx};

/// The genesis class of connectors.
pub const CONNECTOR: &str = "Connector";
/// The genesis class of notification templates.
pub const TEMPLATE: &str = "NotificationTemplate";
/// The effect of a call after commit.
pub const CALL_EFFECT: &str = "connector.call";
/// The effect of a compensation that could not be made at once.
pub const COMPENSATION_EFFECT: &str = "connector.compensation";

const PROTOCOLS: &[&str] = &["https", "sftp", "smtp", "amqp", "kafka"];
const REDACTED: &str = "[redacted]";
const DEFAULT_ALLOWED: &[&str] = &["public", "internal"];
/// The lease of the record of a running process, renewed by every call.
const CALL_LEASE_SECONDS: i64 = 300;
const CAS_ATTEMPTS: usize = 4;
const UNAVAILABLE: &str = "LOGIC.CONNECTOR_UNAVAILABLE";
const FAILED: &str = "LOGIC.CONNECTOR_ERROR";

fn s<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

fn invalid(m: impl Into<String>) -> BpaError {
    BpaError::new("MODEL.INVALID_VALUE", m)
}

fn incomplete(m: impl Into<String>) -> BpaError {
    BpaError::new("MODEL.DECLARATION_INCOMPLETE", m)
}

fn not_found(class: &str) -> BpaError {
    BpaError::new("IAM.NOT_FOUND", format!("unknown {class}"))
}

/// True for `class` or a class below it.
fn is_class(reg: &Registry, class: &str, base: &str) -> bool {
    class == base
        || reg
            .class(class)
            .is_ok_and(|c| c.linearization.iter().any(|l| l == base))
}

/// True for the connector class and the classes below it.
pub fn is_connector_class(reg: &Registry, class: &str) -> bool {
    is_class(reg, class, CONNECTOR)
}

fn positive(v: &Value) -> bool {
    v.as_i64().is_some_and(|n| n >= 1)
}

fn check_schema(fields: Option<&Value>, what: &str) -> Result<(), BpaError> {
    let Some(fields) = fields.filter(|f| !f.is_null()) else {
        return Ok(());
    };
    let ok = fields.as_array().is_some_and(|l| {
        l.iter()
            .all(|f| f.is_object() && f["name"].is_string() && f["type"].is_string())
    });
    if !ok {
        return Err(incomplete(format!(
            "{what} is a list of {{name, type}} fields"
        )));
    }
    for f in fields.as_array().into_iter().flatten() {
        if let Some(c) = f.get("classification").filter(|c| !c.is_null())
            && !c.as_str().is_some_and(|c| LEVELS.contains(&c))
        {
            return Err(invalid(format!(
                "classification of {}",
                s(f, "name").unwrap_or_default()
            )));
        }
    }
    Ok(())
}

/// The declaration check of a connector (`DAT-Connector`, FR-LOGIC-101): endpoint,
/// authentication by a credential handle, operations with schemas and compensations,
/// resilience and the classifications allowed out.
pub fn check_connector(c: &Value) -> Result<(), BpaError> {
    let ep = &c["endpoint"];
    if !ep.is_object()
        || !s(ep, "protocol").is_some_and(|p| PROTOCOLS.contains(&p))
        || !ep["host"].is_string()
    {
        return Err(incomplete("endpoint is {protocol, host, path}"));
    }
    if let Some(cred) = c["auth"].get("credential").filter(|v| !v.is_null())
        && !cred.as_str().is_some_and(|x| x.starts_with("secret://"))
    {
        return Err(invalid(
            "a credential is a secret handle secret://..., never the secret",
        ));
    }
    let Some(ops) = c["operations"].as_object().filter(|o| !o.is_empty()) else {
        return Err(incomplete("a connector declares its operations"));
    };
    for (name, op) in ops {
        if !op.is_object() {
            return Err(incomplete(format!("operation {name}")));
        }
        check_schema(op.get("request"), &format!("the request of {name}"))?;
        check_schema(op.get("response"), &format!("the response of {name}"))?;
        let comp = op.get("compensation").filter(|v| !v.is_null());
        if op.get("now").is_some_and(crate::pending::truthy) {
            match comp.and_then(Value::as_str) {
                None => {
                    return Err(incomplete(format!(
                        "operation {name} is called before commit and declares its compensation"
                    )));
                }
                Some("none")
                    if !op
                        .get("compensation_reason")
                        .is_some_and(crate::pending::truthy) =>
                {
                    return Err(incomplete("compensation none states compensation_reason"));
                }
                _ => {}
            }
        }
        if let Some(comp) = comp
            && !comp
                .as_str()
                .is_some_and(|x| x == "none" || ops.contains_key(x))
        {
            return Err(invalid(format!(
                "the compensation of {name} names an operation"
            )));
        }
        if !op.get("redact").is_none_or(|r| r.is_null() || r.is_array()) {
            return Err(invalid("redact lists fields"));
        }
    }
    if let Some(allowed) = c.get("allowed_classifications").filter(|v| !v.is_null())
        && !allowed.as_array().is_some_and(|l| {
            l.iter()
                .all(|a| a.as_str().is_some_and(|a| LEVELS.contains(&a)))
        })
    {
        return Err(invalid("allowed_classifications are classification levels"));
    }
    for (k, member) in [
        ("retry", "max_attempts"),
        ("breaker", "failures"),
        ("rate_limit", "count"),
    ] {
        if let Some(v) = c.get(k).filter(|v| !v.is_null())
            && !(v.is_object() && positive(&v[member]))
        {
            return Err(invalid(format!("{k} members are positive integers")));
        }
    }
    Ok(())
}

/// The declaration check of a notification template (STD-ISA-071).
pub fn check_template(t: &Value) -> Result<(), BpaError> {
    for k in ["title", "body"] {
        if !t[k].is_string() {
            return Err(incomplete(format!("a template has {k}")));
        }
    }
    Ok(())
}

fn egress_of(store: &mut dyn ubos_store::Store) -> Result<Vec<String>, BpaError> {
    Ok(store
        .meta("egress")?
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|h| h.as_str().map(str::to_string))
        .collect())
}

fn check_egress(store: &mut dyn ubos_store::Store, c: &Value) -> Result<(), BpaError> {
    let host = s(&c["endpoint"], "host").unwrap_or_default();
    if egress_of(store)?.iter().any(|h| h == host) {
        return Ok(());
    }
    Err(BpaError::with_details(
        "LOGIC.EGRESS_NOT_ALLOWED",
        json!({"host": host}),
    ))
}

/// The declaration check of the connectors and notification templates a commit writes
/// (STD-ISA-090, -071): a connector whose declaration is incomplete, or whose host is not
/// on the egress allow-list of the VAE, fails the commit.
pub(crate) fn check_written(
    repo: &mut Repo<'_>,
    tx: &Tx,
    written: &[(String, String)],
) -> Result<(), BpaError> {
    for (oid, vh) in written {
        let Some(class) = tx.state.objects.get(oid).map(|o| o.class.clone()) else {
            continue;
        };
        let connector = is_class(repo.reg, &class, CONNECTOR);
        if !connector && !is_class(repo.reg, &class, TEMPLATE) {
            continue;
        }
        let v = repo.version_in(tx, vh)?;
        if v["tombstone"] == json!(true) {
            continue;
        }
        if connector {
            check_connector(&v["body"])?;
            check_egress(repo.store, &v["body"])?;
        } else {
            check_template(&v["body"])?;
        }
    }
    Ok(())
}

fn redact(value: &Value, fields: &Value) -> Value {
    let Some(m) = value.as_object() else {
        return value.clone();
    };
    let hidden: Vec<&str> = fields
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    Value::Object(
        m.iter()
            .map(|(k, v)| {
                let v = if hidden.contains(&k.as_str()) {
                    json!(REDACTED)
                } else {
                    v.clone()
                };
                (k.clone(), v)
            })
            .collect(),
    )
}

/// A request or a response against the schema of its operation.
pub(crate) fn conforms(schema: &Value, value: &Value, what: &str) -> Result<(), BpaError> {
    let Some(m) = value.as_object() else {
        return Err(invalid(format!("{what} is a map")));
    };
    let fields: Vec<&Value> = schema.as_array().into_iter().flatten().collect();
    let field = |k: &str| fields.iter().find(|f| s(f, "name") == Some(k));
    for (k, v) in m {
        let Some(f) = field(k) else {
            return Err(invalid(format!("{what} has no member {k}")));
        };
        validate_value(
            s(f, "type").unwrap_or_default(),
            f.get("constraints").filter(|c| !c.is_null()),
            v,
        )?;
    }
    for f in &fields {
        let name = s(f, "name").unwrap_or_default();
        if f.get("required").is_some_and(crate::pending::truthy)
            && m.get(name).is_none_or(Value::is_null)
        {
            return Err(invalid(format!("{what} misses {name}")));
        }
    }
    Ok(())
}

/// The request fields whose classification the connector does not allow out, in order.
pub(crate) fn classified(c: &Value, schema: &Value, request: &Value) -> Vec<String> {
    let allowed: Vec<&str> = match c.get("allowed_classifications").and_then(Value::as_array) {
        Some(l) => l.iter().filter_map(Value::as_str).collect(),
        None => DEFAULT_ALLOWED.to_vec(),
    };
    let mut out: Vec<String> = request
        .as_object()
        .into_iter()
        .flat_map(|m| m.keys())
        .filter(|k| {
            let level = schema
                .as_array()
                .into_iter()
                .flatten()
                .find(|f| s(f, "name") == Some(k.as_str()))
                .and_then(|f| s(f, "classification"))
                .unwrap_or("internal");
            !allowed.contains(&level)
        })
        .cloned()
        .collect();
    out.sort();
    out
}

fn shift(now: &str, seconds: i64) -> Result<String, BpaError> {
    let t = ubos_types::time::parse_instant(now)?
        .checked_add_signed(chrono::Duration::seconds(seconds))
        .ok_or_else(|| invalid("the instant is out of range"))?;
    Ok(ubos_types::time::format_instant(&t))
}

fn plus(now: &str, duration: &str) -> Result<String, BpaError> {
    let us = i64::try_from(ubos_expr::value::parse_duration(duration)?)
        .map_err(|_| invalid("the duration is too long"))?;
    let t = ubos_types::time::parse_instant(now)?
        .checked_add_signed(chrono::Duration::microseconds(us))
        .ok_or_else(|| invalid("the instant is out of range"))?;
    Ok(ubos_types::time::format_instant(&t))
}

/// The idempotency key of the compensation of call `seq` of a process (STD-TXN-051). The
/// calls of a retried attempt are numbered again from the journal of that attempt, so
/// from the second attempt on the key also names the attempt: two calls of one process
/// never share a key. Since 1.0-rc11 (finding F-2) the standard fixes the form: the first
/// attempt keeps `comp:<process>:<seq>`, attempt `n` uses `comp:<process>:<seq>:<n>`.
/// `round` is the attempt of the process counted from 0, so round `r` is attempt `r + 1`:
/// the executor passes the attempt to the call record ([`Engine::call_begin`]; finding
/// K11-2 of PH-2 step 7, PH-3 step 6b), so that an attempt that made no call still
/// counts.
pub fn compensation_key(process: &str, seq: u64, round: u64) -> String {
    match round {
        0 => format!("comp:{process}:{seq}"),
        r => format!("comp:{process}:{seq}:{}", r + 1),
    }
}

/// The effect identifier of a queued compensation: `<process>/c<seq>`, and
/// `<process>/c<seq>r<n>` for attempt `n` from the second on (1.0-rc11, finding F-2).
pub fn compensation_effect(process: &str, seq: u64, round: u64) -> String {
    match round {
        0 => format!("{process}/c{seq}"),
        r => format!("{process}/c{seq}r{}", r + 1),
    }
}

/// What the commit of a process that called connectors before it must do first.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Fence {
    /// The process made no call that is recorded.
    None,
    /// The record is `committing`: the process may commit.
    Held,
    /// The record was decided by a sweep: the calls are compensated and the process must
    /// not commit.
    Lost,
}

impl Engine {
    // ---- the egress allow-list and the simulated outside world ----

    /// `egress_allow {hosts}` (STD-CONF-005, FR-LOGIC-104): set the egress allow-list of
    /// the VAE.
    pub fn egress_allow(&mut self, i: &Value) -> Result<Value, BpaError> {
        let hosts = i["hosts"]
            .as_array()
            .filter(|l| l.iter().all(|h| h.as_str().is_some_and(|h| !h.is_empty())))
            .ok_or_else(|| invalid("hosts is a list of host names"))?;
        let mut hosts: Vec<String> = hosts
            .iter()
            .filter_map(|h| h.as_str().map(str::to_string))
            .collect();
        hosts.sort();
        hosts.dedup();
        self.store.put_meta("egress", &json!(hosts))?;
        Ok(json!({ "hosts": hosts }))
    }

    /// The connector a reference (URI or object identifier) names at the head of a
    /// branch: `(object, state, head version)`.
    pub(crate) fn connector_at(
        &mut self,
        branch: &str,
        reference: &Value,
    ) -> Result<(String, ObjectState, Value), BpaError> {
        let unknown = || not_found(CONNECTOR);
        let text = reference.as_str().ok_or_else(unknown)?;
        let authority = self.store.authority();
        let mut repo = Repo::new(self.store.as_mut(), &self.registry);
        let head = repo.head(branch)?;
        let cseq = repo.meta(head)?.cseq;
        let found = if text.starts_with("ubos://") {
            let p = ubos_types::addr::parse_uri(reference)?;
            if s(&p, "tenant") != Some(authority.as_str()) || p.get("vae").is_some() {
                return Err(unknown());
            }
            repo.object_by_slug(
                branch,
                cseq,
                s(&p, "class").unwrap_or_default(),
                s(&p, "slug").unwrap_or_default(),
            )?
        } else if names::matches("uuid", text) {
            repo.objects_in_ids(branch, cseq, &[text.to_string()])?
                .into_iter()
                .next()
        } else {
            None
        };
        let (oid, o) = found
            .filter(|(_, o)| is_connector_class(&self.registry, &o.class))
            .ok_or_else(unknown)?;
        let v = Repo::new(self.store.as_mut(), &self.registry).version(&o.head)?;
        if v["tombstone"] == json!(true) {
            return Err(unknown());
        }
        Ok((oid, o, v))
    }

    /// `connector_stub {branch?, connector, operation, responses}` (STD-CONF-005): script
    /// the responses of a connector operation, `{status, body}` or `{unavailable: true}`
    /// each. A scripted operation never reaches the host.
    pub fn connector_stub(&mut self, i: &Value) -> Result<Value, BpaError> {
        let branch = s(i, "branch").unwrap_or("main").to_string();
        let (oid, ..) = self.connector_at(&branch, &i["connector"])?;
        let responses = i["responses"]
            .as_array()
            .filter(|l| l.iter().all(Value::is_object))
            .ok_or_else(|| {
                invalid("responses is a list of {status, body} or {unavailable: true}")
            })?;
        let op = s(i, "operation").unwrap_or_default();
        let key = stub_key(&oid, op);
        let mut all = self
            .store
            .meta(&key)?
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        all.extend(responses.iter().cloned());
        let n = all.len();
        self.store.put_meta(&key, &Value::Array(all))?;
        Ok(json!({"connector": oid, "operation": i["operation"], "scripted": n}))
    }

    /// `exchanges` (STD-CONF-005, FR-LOGIC-103): the recorded exchanges with their
    /// redactions, in order.
    pub fn exchange_log(&mut self, _i: &Value) -> Result<Value, BpaError> {
        Ok(json!({"exchanges": self.store.exchanges()?}))
    }

    /// One response of the outside world: a scripted one, else the host's.
    fn transport(
        &mut self,
        oid: &str,
        uri: &str,
        op: &str,
        request: &Value,
        key: Option<&str>,
    ) -> Result<Value, BpaError> {
        let stub = stub_key(oid, op);
        if let Some(mut q) = self.store.meta(&stub)?.and_then(|v| v.as_array().cloned()) {
            if q.is_empty() {
                return Ok(json!({"unavailable": true}));
            }
            let r = q.remove(0);
            self.store.put_meta(&stub, &Value::Array(q))?;
            return Ok(r);
        }
        let Some(sv) = self.services.clone() else {
            return Ok(json!({"unavailable": true}));
        };
        Ok(match sv.connectors.call_keyed(uri, op, request, key) {
            Ok(body) => json!({"status": 200, "body": body}),
            Err(e) if e.code == UNAVAILABLE => json!({"unavailable": true}),
            Err(e) => {
                let status = e
                    .details
                    .as_ref()
                    .and_then(|d| d["status"].as_i64())
                    .unwrap_or(502);
                json!({"status": status.max(400)})
            }
        })
    }

    /// One exchange with the outside world (STD-ISA-090 "Resilience", "Records"): the
    /// breaker and the rate limit of the connector, the retries of an unavailable
    /// endpoint, the response against the schema of the operation, and the record of the
    /// exchange with the declared fields redacted. Compensations are not rate-limited.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn exchange(
        &mut self,
        oid: &str,
        uri: &str,
        c: &Value,
        op: &str,
        request: &Value,
        kind: &str,
        process: &str,
        key: Option<&str>,
    ) -> Result<Value, BpaError> {
        let now = self.now.clone();
        let decl = &c["operations"][op];
        let state_key = format!("connector_state:{oid}");
        let mut st = self
            .store
            .meta(&state_key)?
            .filter(Value::is_object)
            .unwrap_or_else(|| json!({"failures": 0, "open_until": null, "calls": []}));
        let mut rec = json!({"connector": oid, "operation": op, "kind": kind, "process_id": process,
            "request": redact(request, &decl["redact"]), "at": now});
        if let Some(k) = key {
            rec["idempotency_key"] = json!(k);
        }
        if s(&st, "open_until").is_some_and(|t| now.as_str() < t) {
            rec["outcome"] = json!("breaker_open");
            self.store.push_exchange(&rec)?;
            return Err(BpaError::with_details(
                UNAVAILABLE,
                json!({"breaker": "open"}),
            ));
        }
        if kind != "compensation"
            && let Some(rl) = c.get("rate_limit").filter(|v| v.is_object())
        {
            let window = match s(rl, "per").unwrap_or("minute") {
                "second" => 1,
                "hour" => 3600,
                "day" => 86_400,
                _ => 60,
            };
            let since = shift(&now, -window)?;
            let mut recent: Vec<Value> = st["calls"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|t| t.as_str().is_some_and(|t| t > since.as_str()))
                .cloned()
                .collect();
            if recent.len() as u64 >= rl["count"].as_u64().unwrap_or(u64::MAX) {
                rec["outcome"] = json!("rate_limited");
                self.store.push_exchange(&rec)?;
                return Err(BpaError::with_details(
                    UNAVAILABLE,
                    json!({"rate_limited": true}),
                ));
            }
            recent.push(json!(now));
            st["calls"] = Value::Array(recent);
        }
        let attempts = c["retry"]["max_attempts"].as_u64().unwrap_or(1).max(1);
        let mut out: Result<Value, BpaError> = Err(BpaError::new(UNAVAILABLE, "no attempt"));
        for n in 1..=attempts {
            let r = self.transport(oid, uri, op, request, key)?;
            rec["attempts"] = json!(n);
            if r.get("unavailable").is_some_and(crate::pending::truthy) {
                out = Err(BpaError::with_details(UNAVAILABLE, json!({"attempts": n})));
                continue;
            }
            let status = r["status"].as_i64().unwrap_or(200);
            if status >= 400 {
                out = Err(BpaError::with_details(FAILED, json!({"status": status})));
                break;
            }
            let body = match r.get("body") {
                Some(b) if !b.is_null() => b.clone(),
                _ => json!({}),
            };
            out = match conforms(&decl["response"], &body, "the response") {
                Ok(()) => Ok(body),
                Err(_) => Err(BpaError::with_details(
                    FAILED,
                    json!({"status": status, "invalid_response": true}),
                )),
            };
            break;
        }
        match &out {
            Ok(body) => {
                st["failures"] = json!(0);
                rec["outcome"] = json!("ok");
                rec["response"] = redact(body, &decl["redact"]);
            }
            Err(e) => {
                let failures = st["failures"].as_u64().unwrap_or(0) + 1;
                st["failures"] = json!(failures);
                rec["outcome"] = json!(e.code);
                if let Some(br) = c.get("breaker").filter(|v| v.is_object())
                    && failures >= br["failures"].as_u64().unwrap_or(u64::MAX)
                {
                    st["open_until"] = json!(plus(&now, s(br, "open_for").unwrap_or("PT1M"))?);
                    st["failures"] = json!(0);
                }
            }
        }
        self.store.put_meta(&state_key, &st)?;
        self.store.push_exchange(&rec)?;
        out
    }

    // ---- the record of the calls a process made before its commit (DSN-DVM-536) ----

    fn call_lease(&self) -> Result<String, BpaError> {
        shift(&self.now, CALL_LEASE_SECONDS)
    }

    /// Write a record back under the revision it was read at; false when another writer
    /// came first.
    fn put_calls(&mut self, rec: &mut Value) -> Result<bool, BpaError> {
        let pid = s(rec, "process_id").unwrap_or_default().to_string();
        let revision = rec["revision"].as_u64().unwrap_or_default();
        rec["revision"] = json!(revision + 1);
        let stored = self
            .store
            .put_connector_calls_rec(&pid, rec, Some(revision))?;
        if !stored {
            rec["revision"] = json!(revision);
        }
        Ok(stored)
    }

    /// Record a call before it is made: `call` is `{seq, connector, version, uri,
    /// operation, request, compensation}`. The record of the process is created with its
    /// first call. A record left by an earlier process of the same identifier is decided
    /// first and then replaced. Returns the attempt (`round`) the call belongs to.
    ///
    /// `attempt` is the attempt of the process that makes the call, from 1 (STD-TXN-023).
    /// The round of the call is that attempt counted from 0 (STD-TXN-051 since
    /// 1.0-rc11: attempt `n` compensates under `comp:<process>:<seq>:<n>`), also when
    /// the earlier attempts made no call (finding K11-2). It is never lower than the
    /// record's own count, which goes on over an earlier process of the same identifier,
    /// so that no key repeats.
    pub(crate) fn call_begin(
        &mut self,
        process: &str,
        branch: &str,
        mut call: Value,
        attempt: u64,
    ) -> Result<u64, BpaError> {
        let of_attempt = attempt.saturating_sub(1);
        for _ in 0..CAS_ATTEMPTS {
            let lease = self.call_lease()?;
            match self.store.connector_calls_rec(process)? {
                None => {
                    call["round"] = json!(of_attempt);
                    call["state"] = json!("calling");
                    let rec = json!({"process_id": process, "branch": branch, "state": "open",
                        "lease_until": lease, "revision": 1, "round": of_attempt,
                        "calls": [call.clone()], "compensations": []});
                    if self.store.put_connector_calls_rec(process, &rec, None)? {
                        return Ok(of_attempt);
                    }
                }
                Some(mut rec) => {
                    let state = s(&rec, "state").unwrap_or_default().to_string();
                    if state == "committing" {
                        // an earlier process of this identifier stopped at its fence
                        self.decide_calls(process)?;
                        continue;
                    }
                    if state != "open" {
                        // the record of an ended process of the same identifier: a new
                        // record takes its place, the compensations made stay recorded
                        rec["state"] = json!("open");
                        rec["branch"] = json!(branch);
                        rec["round"] = json!(rec["round"].as_u64().unwrap_or(0) + 1);
                        rec["calls"] = json!([]);
                    }
                    let mut round = rec["round"].as_u64().unwrap_or(0);
                    // the first call of a later attempt: the round is the attempt
                    if of_attempt > round && rec["calls"].as_array().is_none_or(Vec::is_empty) {
                        round = of_attempt;
                        rec["round"] = json!(round);
                    }
                    call["round"] = json!(round);
                    call["state"] = json!("calling");
                    rec["lease_until"] = json!(lease);
                    rec["calls"]
                        .as_array_mut()
                        .ok_or_else(|| invalid("calls"))?
                        .push(call.clone());
                    if self.put_calls(&mut rec)? {
                        return Ok(round);
                    }
                }
            }
        }
        Err(BpaError::new(
            "TXN.HEAD_MOVED",
            "the calls of the process are being changed by other requests",
        ))
    }

    /// Record the end of the exchange of call `seq`: made (`called`), or failed, in
    /// which case nothing is to compensate and the call leaves the record.
    pub(crate) fn call_end(&mut self, process: &str, seq: u64, made: bool) -> Result<(), BpaError> {
        for _ in 0..CAS_ATTEMPTS {
            let Some(mut rec) = self.store.connector_calls_rec(process)? else {
                return Ok(());
            };
            let round = rec["round"].clone();
            let Some(calls) = rec["calls"].as_array_mut() else {
                return Ok(());
            };
            if made {
                for c in calls.iter_mut() {
                    if c["seq"].as_u64() == Some(seq) && c["round"] == round {
                        c["state"] = json!("called");
                    }
                }
            } else {
                calls.retain(|c| !(c["seq"].as_u64() == Some(seq) && c["round"] == round));
            }
            if self.put_calls(&mut rec)? {
                return Ok(());
            }
        }
        Err(BpaError::new(
            "TXN.HEAD_MOVED",
            "the calls of the process are being changed by other requests",
        ))
    }

    /// The fence before the commit of a process (or before its end without a commit): an
    /// `open` record becomes `committing` and names the head the commit will extend.
    pub(crate) fn calls_fence(&mut self, process: &str) -> Result<Fence, BpaError> {
        for _ in 0..CAS_ATTEMPTS {
            let Some(mut rec) = self.store.connector_calls_rec(process)? else {
                return Ok(Fence::None);
            };
            match s(&rec, "state").unwrap_or_default() {
                "open" => {}
                "committing" => return Ok(Fence::Held),
                "settled" => return Ok(Fence::None),
                _ => return Ok(Fence::Lost),
            }
            let branch = s(&rec, "branch").unwrap_or("main").to_string();
            let base = {
                let mut repo = Repo::new(self.store.as_mut(), &self.registry);
                let h = repo.head(&branch)?;
                repo.meta(h)?.cseq
            };
            rec["state"] = json!("committing");
            rec["base_cseq"] = json!(base);
            rec["lease_until"] = json!(self.call_lease()?);
            if self.put_calls(&mut rec)? {
                return Ok(Fence::Held);
            }
        }
        Err(BpaError::new(
            "TXN.HEAD_MOVED",
            "the calls of the process are being changed by other requests",
        ))
    }

    /// The process ended without compensation: its record is `settled`.
    pub(crate) fn calls_settle(&mut self, process: &str) -> Result<(), BpaError> {
        for _ in 0..CAS_ATTEMPTS {
            let Some(mut rec) = self.store.connector_calls_rec(process)? else {
                return Ok(());
            };
            if !ubos_store::calls::unsettled(s(&rec, "state").unwrap_or_default()) {
                return Ok(());
            }
            rec["state"] = json!("settled");
            rec["calls"] = json!([]);
            if let Some(m) = rec.as_object_mut() {
                m.remove("base_cseq");
            }
            if self.put_calls(&mut rec)? {
                return Ok(());
            }
        }
        Ok(())
    }

    /// The process ended with a pending change (STD-TXN-060): its calls are kept with the
    /// record, which is `settled` and marked `held`, until the pending change ends
    /// (STD-TXN-051 since 1.0-rc11, finding F-6). A held record is not swept.
    pub(crate) fn calls_hold(&mut self, process: &str) -> Result<(), BpaError> {
        for _ in 0..CAS_ATTEMPTS {
            let Some(mut rec) = self.store.connector_calls_rec(process)? else {
                return Ok(());
            };
            if !ubos_store::calls::unsettled(s(&rec, "state").unwrap_or_default()) {
                return Ok(());
            }
            rec["state"] = json!("settled");
            rec["held"] = json!(true);
            if let Some(m) = rec.as_object_mut() {
                m.remove("base_cseq");
            }
            if self.put_calls(&mut rec)? {
                return Ok(());
            }
        }
        Err(BpaError::new(
            "TXN.HEAD_MOVED",
            "the calls of the process are being changed by other requests",
        ))
    }

    /// The pending change of a process ended: when it was applied, the calls held for it
    /// are final; otherwise they are compensated, last call first (STD-TXN-051 since
    /// 1.0-rc11, finding F-6). The record is opened again under a lease first, so that a
    /// node that stops here leaves the compensation to the sweep. Returns the
    /// compensations of the process as `process_info` shows them.
    pub(crate) fn calls_release(
        &mut self,
        process: &str,
        applied: bool,
    ) -> Result<Option<Value>, BpaError> {
        for _ in 0..CAS_ATTEMPTS {
            let Some(mut rec) = self.store.connector_calls_rec(process)? else {
                return Ok(None);
            };
            if rec["held"] != json!(true) {
                break;
            }
            if let Some(m) = rec.as_object_mut() {
                m.remove("held");
            }
            if applied {
                rec["calls"] = json!([]);
            } else {
                rec["state"] = json!("open");
                rec["lease_until"] = json!(self.call_lease()?);
            }
            if self.put_calls(&mut rec)? {
                break;
            }
        }
        if !applied {
            self.compensate_calls(process, true)?;
        }
        self.compensations_of(process)
    }

    /// Compensate the calls a process made before its commit (STD-TXN-051): the
    /// compensation operation of each call with the call's request, last call first,
    /// under [`compensation_key`]; a compensation that cannot be made now is queued in
    /// the outbox as `connector.compensation`. `ended` says whether the process ended
    /// (the record becomes `compensated`) or runs another attempt (it stays `open`).
    /// Returns the compensations of this round as recorded; nothing when the process
    /// made no call or another node compensates them.
    ///
    /// This is the hook of saga steps (STD-TXN-080): a step process that fails is
    /// compensated here before the saga compensates the steps completed earlier.
    pub fn compensate_calls(&mut self, process: &str, ended: bool) -> Result<Vec<Value>, BpaError> {
        let Some(mut rec) = self.store.connector_calls_rec(process)? else {
            return Ok(Vec::new());
        };
        if !ubos_store::calls::unsettled(s(&rec, "state").unwrap_or_default()) {
            return Ok(Vec::new());
        }
        // the claim: this node compensates until the lease passes
        rec["lease_until"] = json!(self.call_lease()?);
        if !self.put_calls(&mut rec)? {
            return Ok(Vec::new());
        }
        let branch = s(&rec, "branch").unwrap_or("main").to_string();
        let calls: Vec<Value> = rec["calls"].as_array().cloned().unwrap_or_default();
        let mut made = Vec::new();
        for call in calls.iter().rev() {
            let seq = call["seq"].as_u64().unwrap_or_default();
            let round = call["round"].as_u64().unwrap_or_default();
            let mut item =
                json!({"connector": call["connector"], "operation": call["operation"], "seq": seq});
            let comp = s(call, "compensation").unwrap_or("none").to_string();
            item["compensation"] = json!(comp);
            if comp == "none" {
                made.push(item);
                continue;
            }
            let key = compensation_key(process, seq, round);
            item["idempotency_key"] = json!(key);
            let oid = s(call, "connector").unwrap_or_default().to_string();
            let body = Repo::new(self.store.as_mut(), &self.registry)
                .version(s(call, "version").unwrap_or_default())?["body"]
                .clone();
            let done = self.exchange(
                &oid,
                s(call, "uri").unwrap_or_default(),
                &body,
                &comp,
                &call["request"],
                "compensation",
                process,
                Some(&key),
            );
            match done {
                Ok(_) => item["outcome"] = json!("ok"),
                Err(e) if e.code.starts_with("NOD.") => return Err(e),
                Err(_) => {
                    let effect = compensation_effect(process, seq, round);
                    let cseq = {
                        let mut repo = Repo::new(self.store.as_mut(), &self.registry);
                        let h = repo.head(&branch)?;
                        repo.meta(h)?.cseq
                    };
                    let known = self
                        .store
                        .outbox_released(&branch, cseq)?
                        .iter()
                        .any(|e| s(e, "effect_id") == Some(effect.as_str()));
                    if !known {
                        self.store.outbox_push(&[json!({
                            "effect_id": effect, "type": COMPENSATION_EFFECT, "branch": branch,
                            "cseq": cseq, "object_id": oid,
                            "payload": {"operation": comp, "request": call["request"], "idempotency_key": key}})])?;
                    }
                    item["outcome"] = json!("queued");
                    item["effect_id"] = json!(effect);
                }
            }
            made.push(item);
        }
        rec["calls"] = json!([]);
        if let Some(list) = rec["compensations"].as_array_mut() {
            list.extend(made.iter().cloned());
        } else {
            rec["compensations"] = json!(made);
        }
        rec["round"] = json!(rec["round"].as_u64().unwrap_or(0) + 1);
        rec["state"] = json!(if ended { "compensated" } else { "open" });
        if let Some(m) = rec.as_object_mut() {
            m.remove("base_cseq");
        }
        self.put_calls(&mut rec)?;
        Ok(made)
    }

    /// The compensations made for a process so far as `process_info` shows them
    /// (STD-TXN-051 "Records": `compensations`, with `outcome`); none for a process that
    /// compensated nothing.
    pub(crate) fn compensations_of(&mut self, process: &str) -> Result<Option<Value>, BpaError> {
        let Some(rec) = self.store.connector_calls_rec(process)? else {
            return Ok(None);
        };
        let list: Vec<Value> = rec["compensations"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|c| {
                let mut c = c.clone();
                if let Some(m) = c.as_object_mut() {
                    m.remove("effect_id");
                }
                c
            })
            .collect();
        Ok((!list.is_empty()).then_some(Value::Array(list)))
    }

    /// Decide the record of a process that did not end: a `committing` record whose
    /// commit exists is settled, every other one is compensated. Returns `settled`,
    /// `compensated` or nothing when there was nothing to decide.
    fn decide_calls(&mut self, process: &str) -> Result<Option<&'static str>, BpaError> {
        let Some(rec) = self.store.connector_calls_rec(process)? else {
            return Ok(None);
        };
        let state = s(&rec, "state").unwrap_or_default();
        if !ubos_store::calls::unsettled(state) {
            return Ok(None);
        }
        if state == "committing" {
            let branch = s(&rec, "branch").unwrap_or("main").to_string();
            let base = rec["base_cseq"].as_u64().unwrap_or_default();
            let mut repo = Repo::new(self.store.as_mut(), &self.registry);
            let mut committed = false;
            if let Ok(head) = repo.head(&branch) {
                let mut at = Some(head);
                while let Some(id) = at {
                    let meta = repo.meta(id)?;
                    if meta.cseq <= base {
                        break;
                    }
                    if repo.commit(id)?.extra.get("precommit") == Some(&json!(process)) {
                        committed = true;
                        break;
                    }
                    at = meta.parents.first().copied();
                }
            }
            if committed {
                self.calls_settle(process)?;
                return Ok(Some("settled"));
            }
        }
        self.compensate_calls(process, true)?;
        Ok(Some("compensated"))
    }

    /// `sweep_connector_calls {limit?}`: decide the records of processes that did not end
    /// and whose lease passed (their node stopped between a call and the end of the
    /// process). Returns `{settled, compensated}`, the process identifiers of each.
    pub fn sweep_connector_calls(&mut self, i: &Value) -> Result<Value, BpaError> {
        let limit = i["limit"].as_u64().unwrap_or(100).clamp(1, 1000) as usize;
        let now = self.now.clone();
        let (mut settled, mut compensated) = (Vec::new(), Vec::new());
        for pid in self.store.due_connector_calls(&now, limit)? {
            match self.decide_calls(&pid)? {
                Some("settled") => settled.push(pid),
                Some(_) => compensated.push(pid),
                None => {}
            }
        }
        Ok(json!({"settled": settled, "compensated": compensated}))
    }

    /// `connector_calls {process_id}`: the record of the calls a process made before its
    /// commit — `{process_id, branch, state, calls, compensations}` — or `IAM.NOT_FOUND`.
    pub fn connector_calls(&mut self, i: &Value) -> Result<Value, BpaError> {
        let pid = s(i, "process_id")
            .filter(|p| names::matches("uuid", p))
            .ok_or_else(|| not_found("process"))?;
        let rec = self
            .store
            .connector_calls_rec(pid)?
            .ok_or_else(|| not_found("process"))?;
        let mut out = Map::new();
        for k in ["process_id", "branch", "state", "calls", "compensations"] {
            out.insert(k.into(), rec[k].clone());
        }
        Ok(Value::Object(out))
    }

    /// `deliver_connector_effect {effect_id}`: deliver a released effect `connector.call`
    /// or `connector.compensation` (STD-TXN-050 "delivered at least once"; STD-TXN-051 "at
    /// least once"): the exchange is made under the idempotency key of the effect, and a
    /// delivered effect is acknowledged. Returns `{effect_id, outcome, response?}`;
    /// `outcome` is `ok`, or the error code of an exchange that failed — the effect then
    /// stays in the outbox for the next delivery.
    pub fn deliver_connector_effect(&mut self, i: &Value) -> Result<Value, BpaError> {
        let id = s(i, "effect_id").unwrap_or_default().to_string();
        let effect = self
            .store
            .outbox_pending()?
            .into_iter()
            .find(|e| s(e, "effect_id") == Some(id.as_str()))
            .ok_or_else(|| BpaError::new("IAM.NOT_FOUND", "unknown effect"))?;
        let kind = match s(&effect, "type") {
            Some(CALL_EFFECT) => "effect",
            Some(COMPENSATION_EFFECT) => "compensation",
            _ => return Err(invalid("not an effect of a connector")),
        };
        let branch = s(&effect, "branch").unwrap_or("main").to_string();
        let (oid, o, v) = self.connector_at(&branch, &effect["object_id"])?;
        let uri = format!("ubos://{}/{CONNECTOR}/{}", self.store.authority(), o.slug);
        let payload = &effect["payload"];
        let process = id.split('/').next().unwrap_or_default().to_string();
        let done = self.exchange(
            &oid,
            &uri,
            &v["body"],
            s(payload, "operation").unwrap_or_default(),
            &payload["request"],
            kind,
            &process,
            s(payload, "idempotency_key"),
        );
        match done {
            Ok(response) => {
                self.store.outbox_ack(std::slice::from_ref(&id))?;
                if kind == "compensation" {
                    self.compensation_delivered(&process, &id)?;
                }
                Ok(json!({"effect_id": id, "outcome": "ok", "response": response}))
            }
            Err(e) if e.code.starts_with("NOD.") => Err(e),
            Err(e) => Ok(json!({"effect_id": id, "outcome": e.code, "details": e.details})),
        }
    }

    /// A queued compensation was delivered: its outcome is `ok` in the record of the
    /// calls, which `process_info` shows.
    fn compensation_delivered(&mut self, process: &str, effect: &str) -> Result<(), BpaError> {
        for _ in 0..CAS_ATTEMPTS {
            let Some(mut rec) = self.store.connector_calls_rec(process)? else {
                return Ok(());
            };
            let now = self.now.clone();
            for c in rec["compensations"].as_array_mut().into_iter().flatten() {
                if s(c, "effect_id") == Some(effect) {
                    c["outcome"] = json!("ok");
                    c["delivered_at"] = json!(now);
                }
            }
            if self.put_calls(&mut rec)? {
                return Ok(());
            }
        }
        Ok(())
    }
}

fn stub_key(oid: &str, op: &str) -> String {
    format!("connector_stub:{oid}:{op}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn connector() -> Value {
        json!({"name": "bank", "description": "bank",
            "endpoint": {"protocol": "https", "host": "bank.example", "path": "/api"},
            "auth": {"method": "oauth2", "credential": "secret://bank/api"},
            "operations": {
                "reserve": {"now": true, "compensation": "release",
                    "request": [{"name": "account", "type": "text", "required": true},
                        {"name": "tax_id", "type": "text", "classification": "personal"}],
                    "response": [{"name": "reservation", "type": "text", "required": true}]},
                "release": {"request": [{"name": "account", "type": "text"}], "response": []}}})
    }

    #[test]
    fn a_complete_connector_passes() {
        check_connector(&connector()).expect("complete");
    }

    #[test]
    fn an_operation_before_commit_declares_its_compensation() {
        let mut c = connector();
        c["operations"]["reserve"]
            .as_object_mut()
            .expect("op")
            .remove("compensation");
        assert_eq!(
            check_connector(&c).expect_err("incomplete").code,
            "MODEL.DECLARATION_INCOMPLETE"
        );
        c["operations"]["reserve"]["compensation"] = json!("none");
        assert_eq!(
            check_connector(&c).expect_err("no reason").code,
            "MODEL.DECLARATION_INCOMPLETE"
        );
        c["operations"]["reserve"]["compensation_reason"] = json!("a read");
        check_connector(&c).expect("none with a reason");
        c["operations"]["reserve"]["compensation"] = json!("refund");
        assert_eq!(
            check_connector(&c).expect_err("unknown operation").code,
            "MODEL.INVALID_VALUE"
        );
    }

    #[test]
    fn a_credential_is_a_handle() {
        let mut c = connector();
        c["auth"]["credential"] = json!("hunter2");
        assert_eq!(
            check_connector(&c).expect_err("secret").code,
            "MODEL.INVALID_VALUE"
        );
    }

    #[test]
    fn requests_follow_the_schema_and_the_allowed_classifications() {
        let c = connector();
        let schema = &c["operations"]["reserve"]["request"];
        conforms(schema, &json!({"account": "a-1"}), "the request").expect("conforms");
        assert!(conforms(schema, &json!({}), "the request").is_err());
        assert!(conforms(schema, &json!({"account": "a-1", "x": 1}), "the request").is_err());
        assert_eq!(
            classified(&c, schema, &json!({"account": "a-1", "tax_id": "1"})),
            vec!["tax_id".to_string()]
        );
    }

    #[test]
    fn keys_of_later_attempts_name_the_attempt() {
        assert_eq!(compensation_key("p", 2, 0), "comp:p:2");
        assert_eq!(compensation_key("p", 2, 1), "comp:p:2:2");
        assert_eq!(compensation_effect("p", 2, 0), "p/c2");
        assert_eq!(compensation_effect("p", 2, 3), "p/c2r4");
    }
}

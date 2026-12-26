//! Workflow definitions and instances in the kernel (BPA 1.0-rc10 STD-TXN-090, -091, -092;
//! PH-2 step 6d, DEC-105; CAP-FLOW-06; FR-FLOW-061…064; DSN-DVM-750…753).
//!
//! - **Objects.** A definition is an object of the genesis class `WorkflowDefinition`
//!   (`DAT-WorkflowDefinition`): typed variables, a start step and named steps of the types
//!   `action`, `wait_event`, `timer`, `human_task`, `decision`, `parallel`, `join`,
//!   `sub_workflow` and `end`. Its declaration is checked by every commit that writes it
//!   ([`check_definition`]). An instance is a System-kind object of the genesis class
//!   `WorkflowInstance`, written by the platform only: it is pinned to the version of its
//!   definition (`definition_version`) and holds the variables, the tokens (one per active
//!   path, with what it waits for), the forks of its parallel steps, the visit counters,
//!   the completions of its human tasks and its log.
//! - **Durability (DSN-DVM-750, FR-FLOW-062).** Every step is one commit of the platform
//!   (process kind `kernel`) that replaces the instance on the version it was read from;
//!   an action runs as a recorded process of kind `job` whose `workflow` member names the
//!   instance, the step, the visit and the attempt. That process carries an idempotency
//!   key derived from the same coordinates, so an action that committed is not run again
//!   when the instance is resumed after a crash between the action and the step commit:
//!   the stored outcome is taken instead.
//! - **Runtime rows (DSN-DVM-751, -752).** The commit that writes an instance writes its
//!   timers and the correlation keys its steps wait for in the same flush
//!   (`crate::timers`); an event is recorded under its identifier by the commit it settles.
//!   An instance with a token that waits for nothing has a resume timer (step 0), so a
//!   host scheduler continues an instance whose driver stopped.
//! - **Events (STD-TXN-091, FR-FLOW-064).** `deliver_event` wakes at most one step: the one
//!   that waits longest for the type and the correlation key. An event nobody waits for
//!   is buffered; a later wait whose `buffer` window covers its arrival consumes it. A
//!   repeated event identifier returns the first result.
//! - **Timers (FR-FLOW-063; STD-TXN-090, -091 since 1.0-rc11, finding WF-1).** A timer
//!   step names either a duration (`after`) or a due rule (`due`): an L1 expression over
//!   the variables that gives an instant or a date and may read the business calendars
//!   stored on the branch of the instance (`add_business_days(…)`). It is evaluated when
//!   the token enters the step; a date is due at the first instant of the following day.
//!   The wait keeps the rule `{expr, params, at}` (with the value and the calendar
//!   versions read, as evidence), and a commit that writes a business calendar on the
//!   branch evaluates the waiting rules again ([`Engine::recompute_workflow_due`]): a
//!   changed due time is one commit of the instance, logged as `due_changed`.
//! - **Failures (STD-TXN-093, 1.0-rc11, finding WF-5).** A step that cannot be executed
//!   is recorded with the instance (`failure`, one commit) and the operation that
//!   advanced the instance succeeds; the third failure in succession of the same token,
//!   step, visit and code suspends the instance and releases the event
//!   `WorkflowInstanceSuspended`. With [`Engine::workflow_tasks`] set, a suspended
//!   instance has a task for the role `operations`. `resume_workflow` returns it to
//!   `running`.
//! - **Human tasks.** A `human_task` step waits for `complete_task`; with
//!   [`Engine::workflow_tasks`] set, every waiting step has a task of the platform class
//!   `Task` whose subject is `{kind: "workflow_step", id: <instance>, branch}`
//!   (`crate::tasks`), and completing the task completes the step.
//! - **Migration (STD-TXN-092, DSN-DVM-753).** `migrate_workflow` moves a running instance
//!   to another version of its definition under an explicit map of every active step.

use crate::stateful::Engine;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use ubos_types::time::{format_instant, parse_instant};
use ubos_types::values::validate_value;
use ubos_types::{BpaError, canonical, content_id};
use ubos_version::{ObjectState, Repo};

/// The genesis class of workflow definitions.
pub const DEFINITION_CLASS: &str = "WorkflowDefinition";
/// The genesis class of workflow instances.
pub const INSTANCE_CLASS: &str = "WorkflowInstance";
/// The genesis class of business calendars (a timer step names one, STD-TXN-091).
const CALENDAR_CLASS: &str = "BusinessCalendar";
/// The task type and subject kind of the tasks of human-task steps.
pub const TASK_KIND: &str = "workflow_step";
/// The task type and subject kind of the task of a suspended instance (STD-TXN-093).
pub const SUSPENDED_TASK_KIND: &str = "workflow_suspended";
/// The role the task of a suspended instance is assigned to.
pub const OPERATIONS_ROLE: &str = "operations";
/// The event a suspended instance releases (STD-TXN-093).
pub const SUSPENDED_EVENT: &str = "WorkflowInstanceSuspended";
/// The failures in succession with the same error that suspend an instance (STD-TXN-093:
/// fixed in BPA 1.0-rc11).
pub const POISON_FAILURES: u64 = 3;

const STEP_TYPES: [&str; 9] = [
    "action",
    "wait_event",
    "timer",
    "human_task",
    "decision",
    "parallel",
    "join",
    "sub_workflow",
    "end",
];
const OUTCOMES: [&str; 2] = ["completed", "failed"];
/// The largest number of steps one run of an instance takes.
pub const MAX_STEPS: usize = 1000;
/// The largest number of waiting steps examined for one event.
const MAX_WAITERS: usize = 1024;

fn s<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

fn incomplete(m: impl Into<String>) -> BpaError {
    BpaError::new("MODEL.DECLARATION_INCOMPLETE", m)
}

fn invalid(m: impl Into<String>) -> BpaError {
    BpaError::new("MODEL.INVALID_VALUE", m)
}

fn not_found(what: &str) -> BpaError {
    BpaError::new("IAM.NOT_FOUND", format!("unknown {what}"))
}

fn present(v: &Value, k: &str) -> bool {
    v.get(k).is_some_and(|x| !x.is_null())
}

/// A member that counts as absent: null, false, zero, or an empty text, list or map.
fn empty(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) | Some(Value::Bool(false)) => true,
        Some(Value::String(t)) => t.is_empty(),
        Some(Value::Array(a)) => a.is_empty(),
        Some(Value::Object(m)) => m.is_empty(),
        Some(Value::Number(n)) => n.as_f64() == Some(0.0),
        Some(Value::Bool(true)) => false,
    }
}

/// `now` moved by a duration (`sign` −1: back).
pub(crate) fn shift(now: &str, duration: &str, sign: i64) -> Result<String, BpaError> {
    let us = ubos_expr::value::parse_duration(duration)?;
    let us = i64::try_from(us).map_err(|_| invalid("the duration is too long"))?;
    let t = parse_instant(now)?
        .checked_add_signed(chrono::Duration::microseconds(sign * us))
        .ok_or_else(|| invalid("the duration is too long"))?;
    Ok(format_instant(&t))
}

/// A UUID (version 8) derived from the canonical JSON of `parts` (STD-KIND-028).
pub(crate) fn derived_uuid(parts: &Value) -> Result<String, BpaError> {
    let text = canonical(parts)?;
    let h: String = Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let variant = 8 | (u8::from_str_radix(&h[16..17], 16).unwrap_or_default() & 3);
    Ok(format!(
        "{}-{}-8{}-{variant:x}{}-{}",
        &h[..8],
        &h[8..12],
        &h[13..16],
        &h[17..20],
        &h[20..32]
    ))
}

/// The number of a token (`t7` → 7): the step of its runtime rows.
pub(crate) fn token_number(id: &str) -> Option<u32> {
    id.strip_prefix('t')?.parse().ok()
}

/// `DAT-WorkflowDefinition` (STD-TXN-090): typed variables, a start step and steps whose
/// successors exist. A timer step names `after` or `due`, never both (1.0-rc11, WF-1).
pub fn check_definition(d: &Value) -> Result<(), BpaError> {
    let none = Vec::new();
    let vs = match d.get("variables") {
        Some(Value::Array(a)) => a,
        v if empty(v) => &none,
        _ => return Err(incomplete("variables are {name, type} items")),
    };
    if !vs
        .iter()
        .all(|v| v.is_object() && v["name"].is_string() && v["type"].is_string())
    {
        return Err(incomplete("variables are {name, type} items"));
    }
    let names: BTreeSet<&str> = vs.iter().filter_map(|v| s(v, "name")).collect();
    let steps = match d.get("steps") {
        Some(Value::Object(m)) if !m.is_empty() => m,
        _ => return Err(incomplete("steps")),
    };
    let is_step = |v: Option<&Value>| {
        v.and_then(Value::as_str)
            .is_some_and(|n| steps.contains_key(n))
    };
    if !is_step(d.get("start")) {
        return Err(invalid("start names a step"));
    }
    let succ = |st: &Value, k: &str, required: bool| -> Result<(), BpaError> {
        if !present(st, k) && !required {
            return Ok(());
        }
        if !is_step(st.get(k)) {
            return Err(invalid(format!("{k} names a step")));
        }
        Ok(())
    };
    let map_or_absent = |v: Option<&Value>| empty(v) || v.is_some_and(Value::is_object);
    for (name, st) in steps {
        let t = match s(st, "type") {
            Some(t) if st.is_object() && STEP_TYPES.contains(&t) => t,
            _ => {
                return Err(invalid(format!(
                    "step {name}: the type is one of {}",
                    STEP_TYPES.join(", ")
                )));
            }
        };
        if present(st, "result") && !s(st, "result").is_some_and(|r| names.contains(r)) {
            return Err(invalid(format!("step {name}: result names a variable")));
        }
        if matches!(
            t,
            "action" | "wait_event" | "timer" | "human_task" | "join" | "sub_workflow"
        ) {
            succ(st, "next", true)?;
        }
        match t {
            "action" => {
                // 1.0-rc12 (finding LV-6): the target is a constant or an expression over
                // the variables
                let target = match (st.get("target"), st.get("target_expr")) {
                    (Some(t), None) | (None, Some(t)) => t.is_string(),
                    _ => false,
                };
                if !target || !st["port"].is_string() {
                    return Err(incomplete(format!(
                        "step {name}: an action names target or target_expr, and port"
                    )));
                }
                if !map_or_absent(st.get("params")) {
                    return Err(invalid(format!(
                        "step {name}: params are a map of expressions"
                    )));
                }
                if st.get("retries").is_some_and(|r| {
                    !(r.is_u64() || r.is_i64()) || r.as_i64().is_some_and(|n| n < 0)
                }) {
                    return Err(invalid(format!(
                        "step {name}: retries is a non-negative integer"
                    )));
                }
                if st.get("defer").is_some_and(|d| !d.is_boolean()) {
                    return Err(invalid(format!("step {name}: defer is a boolean")));
                }
                succ(st, "on_error", false)?;
            }
            "wait_event" => {
                if !st["event_type"].is_string() || !st["correlation"].is_string() {
                    return Err(incomplete(format!(
                        "step {name}: a wait names event_type and correlation"
                    )));
                }
                if present(st, "buffer") {
                    let b = s(st, "buffer")
                        .ok_or_else(|| invalid(format!("step {name}: buffer is a duration")))?;
                    ubos_expr::value::parse_duration(b)?;
                }
            }
            "timer" => match (present(st, "after"), present(st, "due")) {
                (true, true) => {
                    return Err(invalid(format!(
                        "step {name}: a timer names after or due, not both"
                    )));
                }
                (_, true) => {
                    if s(st, "due").is_none_or(|e| e.trim().is_empty()) {
                        return Err(invalid(format!("step {name}: due is an L1 expression")));
                    }
                    // 1.0-rc12 (finding K11-5)
                    if present(st, "calendar") && !st["calendar"].is_string() {
                        return Err(invalid(format!(
                            "step {name}: calendar is the URI of a business calendar"
                        )));
                    }
                }
                _ => {
                    let a = s(st, "after").ok_or_else(|| {
                        incomplete(format!("step {name}: a timer names after or due"))
                    })?;
                    ubos_expr::value::parse_duration(a)?;
                }
            },
            "human_task" => {
                if present(st, "assignee") && !st["assignee"].is_string() {
                    return Err(invalid(format!("step {name}: assignee is a principal")));
                }
            }
            "decision" => {
                succ(st, "default", true)?;
                if present(st, "table") {
                    let Some(branches) = st
                        .get("branches")
                        .and_then(Value::as_object)
                        .filter(|_| st["inputs"].is_object() && st["output"].is_string())
                    else {
                        return Err(incomplete(format!(
                            "step {name}: a table decision names inputs, output and branches"
                        )));
                    };
                    if !branches.values().all(|n| is_step(Some(n))) {
                        return Err(invalid(format!("step {name}: a branch names a step")));
                    }
                } else {
                    let cases = st
                        .get("cases")
                        .and_then(Value::as_array)
                        .filter(|cs| {
                            !cs.is_empty()
                                && cs.iter().all(|c| c.is_object() && c["when"].is_string())
                        })
                        .ok_or_else(|| {
                            incomplete(format!(
                                "step {name}: a decision has cases {{when, next}} or a table"
                            ))
                        })?;
                    for c in cases {
                        succ(c, "next", true)?;
                    }
                }
            }
            "parallel" => {
                if !st
                    .get("branches")
                    .and_then(Value::as_array)
                    .is_some_and(|b| b.len() >= 2 && b.iter().all(|n| is_step(Some(n))))
                {
                    return Err(invalid(format!(
                        "step {name}: a parallel step names two or more branch steps"
                    )));
                }
                let joins = s(st, "join")
                    .and_then(|j| steps.get(j))
                    .is_some_and(|js| s(js, "type") == Some("join"));
                if !joins {
                    return Err(invalid(format!(
                        "step {name}: a parallel step names its join step"
                    )));
                }
            }
            "sub_workflow" => {
                if !st["definition"].is_string() {
                    return Err(incomplete(format!(
                        "step {name}: a sub-workflow names its definition"
                    )));
                }
                for k in ["inputs", "outputs"] {
                    if !map_or_absent(st.get(k)) {
                        return Err(invalid(format!("step {name}: {k} are a map")));
                    }
                }
            }
            "end" => {
                if st
                    .get("outcome")
                    .is_some_and(|o| !o.as_str().is_some_and(|x| OUTCOMES.contains(&x)))
                {
                    return Err(invalid(format!(
                        "step {name}: the outcome is completed or failed"
                    )));
                }
            }
            _ => {}
        }
    }
    Ok(())
}

// ---- the state of an instance ----

fn tokens(body: &Value) -> &[Value] {
    body["tokens"].as_array().map(Vec::as_slice).unwrap_or(&[])
}

fn token_at(body: &Value, id: &str) -> Option<usize> {
    tokens(body).iter().position(|t| s(t, "id") == Some(id))
}

/// Move a token to a step: the next visit of the step, nothing waited for.
fn visit(body: &mut Value, at: usize, step: &str) {
    let n = body["visits"][step].as_u64().unwrap_or_default() + 1;
    body["visits"][step] = json!(n);
    let seq = body["seq"].as_u64().unwrap_or_default() + 1;
    body["seq"] = json!(seq);
    let tok = &mut body["tokens"][at];
    tok["step"] = json!(step);
    tok["visit"] = json!(n);
    tok["attempt"] = json!(1);
    tok["seq"] = json!(seq);
    if let Some(m) = tok.as_object_mut() {
        m.remove("wait");
    }
}

/// A new token at a step.
fn token(body: &mut Value, step: &str, forks: Vec<Value>) {
    let n = body["next_token"].as_u64().unwrap_or(1);
    body["next_token"] = json!(n + 1);
    let tok = json!({"id": format!("t{n}"), "step": step, "attempt": 1, "forks": forks});
    let list = body["tokens"].as_array_mut();
    let at = match list {
        Some(l) => {
            l.push(tok);
            l.len() - 1
        }
        None => {
            body["tokens"] = json!([tok]);
            0
        }
    };
    visit(body, at, step);
}

fn log(body: &mut Value, at: usize, outcome: &str, extra: Value) {
    let tok = &body["tokens"][at];
    let mut e = json!({"step": tok["step"], "visit": tok["visit"], "token": tok["id"],
        "outcome": outcome});
    for (k, v) in extra.as_object().into_iter().flatten() {
        e[k] = v.clone();
    }
    match body["log"].as_array_mut() {
        Some(l) => l.push(e),
        None => body["log"] = json!([e]),
    }
}

fn end(body: &mut Value, status: &str, error: Option<Value>) {
    body["status"] = json!(status);
    body["tokens"] = json!([]);
    if let Some(e) = error {
        body["error"] = e;
    }
}

fn remove_token(body: &mut Value, at: usize) {
    if let Some(l) = body["tokens"].as_array_mut() {
        l.remove(at);
    }
}

fn declared<'a>(d: &'a Value, name: &str) -> Option<&'a Value> {
    d["variables"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|v| s(v, "name") == Some(name))
}

/// Set a variable to a value of its declared type.
fn set_var(d: &Value, vars: &mut Value, name: &str, value: &Value) -> Result<(), BpaError> {
    let f = declared(d, name).ok_or_else(|| invalid(format!("unknown variable {name}")))?;
    vars[name] = if value.is_null() {
        Value::Null
    } else {
        validate_value(
            s(f, "type").unwrap_or_default(),
            f.get("constraints"),
            value,
        )?
    };
    Ok(())
}

/// The variables of a new instance: the given values, else the declared defaults.
fn start_vars(d: &Value, given: &Value) -> Result<Value, BpaError> {
    let given = given
        .as_object()
        .ok_or_else(|| invalid("variables are a map"))?;
    if given.keys().any(|k| declared(d, k).is_none()) {
        return Err(invalid("unknown variable"));
    }
    let mut out = json!({});
    for v in d["variables"].as_array().into_iter().flatten() {
        let name = s(v, "name").unwrap_or_default();
        let value = given
            .get(name)
            .or_else(|| v.get("default"))
            .unwrap_or(&Value::Null);
        set_var(d, &mut out, name, value)?;
    }
    Ok(out)
}

/// An L1 expression of a workflow over its variables (`params`).
fn wx(d: &Value, text: &str, vars: &Value) -> Result<Value, BpaError> {
    let mut types = Map::new();
    let mut params = Map::new();
    for v in d["variables"].as_array().into_iter().flatten() {
        let name = s(v, "name").unwrap_or_default();
        types.insert(name.into(), v.clone());
        if let Some(x) = vars.get(name).filter(|x| !x.is_null()) {
            params.insert(name.into(), x.clone());
        }
    }
    let r = ubos_expr::eval_expr(
        &json!({"expr": text, "params_types": types, "params": params}),
        None,
    )?;
    Ok(r["value"].clone())
}

/// The expressions of a map, evaluated in the order of their names.
fn wx_map(d: &Value, exprs: Option<&Value>, vars: &Value) -> Result<Value, BpaError> {
    let mut out = Map::new();
    for (k, e) in exprs.and_then(Value::as_object).into_iter().flatten() {
        out.insert(k.clone(), wx(d, e.as_str().unwrap_or_default(), vars)?);
    }
    Ok(Value::Object(out))
}

/// The view of an instance an operation returns.
fn view(iid: &str, body: &Value, d: &Value) -> Value {
    let waiting: Vec<Value> = tokens(body)
        .iter()
        .map(|t| {
            let mut w = t
                .get("wait")
                .cloned()
                .filter(Value::is_object)
                .unwrap_or(json!({}));
            if let Some(m) = w.as_object_mut() {
                m.remove("task");
            }
            let step = s(t, "step").unwrap_or_default();
            w["step"] = json!(step);
            w["type"] = d["steps"][step]["type"].clone();
            w["visit"] = t["visit"].clone();
            w
        })
        .collect();
    let mut out = json!({"instance_id": iid, "status": body["status"],
        "definition_version": body["definition_version"], "variables": body["variables"],
        "waiting": waiting});
    if !empty(body.get("error")) {
        out["error"] = body["error"].clone();
    }
    if !empty(body.get("failure")) {
        out["failure"] = body["failure"].clone();
    }
    out
}

impl Engine {
    fn wf_branch(i: &Value) -> String {
        s(i, "branch").unwrap_or("main").to_string()
    }

    fn wf_active(&mut self, branch: &str) -> Result<(), BpaError> {
        let now = self.now.clone();
        Repo::new(self.store.as_mut(), &self.registry).check_active(branch, &now)
    }

    fn wf_head_cseq(&mut self, branch: &str) -> Result<u64, BpaError> {
        let mut repo = Repo::new(self.store.as_mut(), &self.registry);
        let h = repo.head(branch)?;
        Ok(repo.meta(h)?.cseq)
    }

    pub(crate) fn version_body(&mut self, vh: &str) -> Result<Value, BpaError> {
        Ok(Repo::new(self.store.as_mut(), &self.registry).version(vh)?["body"].clone())
    }

    /// The object of `class` a reference names (an identifier or a canonical URI) at the
    /// head of a branch.
    pub(crate) fn wf_ref(
        &mut self,
        branch: &str,
        reference: Option<&Value>,
        class: &str,
    ) -> Result<(String, ObjectState), BpaError> {
        let text = reference
            .and_then(Value::as_str)
            .ok_or_else(|| not_found(class))?;
        let found = if text.starts_with("ubos://") {
            let parts: Vec<&str> = text.split('/').collect();
            // a class below `Saga` is a saga (STD-TXN-080 since 1.0-rc11, finding SG-4)
            let below = class == crate::sagas::SAGA_CLASS
                && parts.len() >= 5
                && crate::sagas::is_saga(&self.registry, parts[3]);
            if parts.len() < 5 || (parts[3] != class && !below) {
                return Err(not_found(class));
            }
            let class = parts[3];
            let slug = parts[4];
            let view = self.needs_view(branch, &json!({}))?;
            let mut repo = Repo::new(self.store.as_mut(), &self.registry);
            if view {
                let (v, _) = repo.view(branch, &json!({}))?;
                v.state
                    .objects
                    .into_iter()
                    .find(|(_, o)| o.class == class && o.slug == slug)
            } else {
                let h = repo.head(branch)?;
                let cseq = repo.meta(h)?.cseq;
                repo.object_by_slug(branch, cseq, class, slug)?
            }
        } else {
            match self.object_view(branch, &json!({}), text) {
                Ok((o, ..)) => Some((text.to_string(), o)),
                Err(e) if e.code == "IAM.NOT_FOUND" => None,
                Err(e) => return Err(e),
            }
        };
        let (oid, o) = found
            .filter(|(_, o)| {
                o.class == class
                    || (class == crate::sagas::SAGA_CLASS
                        && crate::sagas::is_saga(&self.registry, &o.class))
            })
            .ok_or_else(|| not_found(class))?;
        let v = Repo::new(self.store.as_mut(), &self.registry).version(&o.head)?;
        if v["tombstone"] == json!(true) {
            return Err(not_found(class));
        }
        Ok((oid, o))
    }

    /// The head version and the body of an instance on a branch.
    pub(crate) fn wf_body(&mut self, branch: &str, iid: &str) -> Result<(String, Value), BpaError> {
        let o = match self.object_view(branch, &json!({}), iid) {
            Ok((o, ..)) if o.class == INSTANCE_CLASS => o,
            Ok(_) => return Err(not_found("workflow instance")),
            Err(e) if e.code == "IAM.NOT_FOUND" => return Err(not_found("workflow instance")),
            Err(e) => return Err(e),
        };
        let body = self.version_body(&o.head)?;
        Ok((o.head, body))
    }

    /// Commit the next state of an instance on the version it was read from, with the
    /// event records the step settles.
    fn wf_save(
        &mut self,
        branch: &str,
        iid: &str,
        head: &str,
        body: &Value,
        process: Option<Value>,
        events: Vec<Value>,
    ) -> Result<(), BpaError> {
        let mut p = process.unwrap_or_else(|| json!({}));
        p["kind"] = json!("kernel");
        // STD-TXN-093: a step that advanced ends the count of failures
        let cleared;
        let mut body = body;
        if !empty(body.get("failure"))
            && body["status"] != "suspended"
            && body["log"]
                .as_array()
                .and_then(|l| l.last())
                .is_none_or(|e| empty(e.get("failures")))
        {
            let mut b = body.clone();
            b["failure"] = Value::Null;
            cleared = b;
            body = &cleared;
        }
        let mut input = json!({"branch": branch, "process": p, "changes": [
            {"op": "update", "object_id": iid, "base": head, "body": body}]});
        if !events.is_empty() {
            input[crate::timers::EVENTS_MEMBER] = Value::Array(events);
        }
        self.system_commit(&input).map(|_| ())
    }

    /// `start_workflow {branch?, definition, instance_id, variables?, process?}`
    /// (STD-TXN-090): start an instance pinned to the current version of its definition
    /// and run it until every token waits or it ends.
    pub fn start_workflow(&mut self, i: &Value) -> Result<Value, BpaError> {
        let branch = Self::wf_branch(i);
        self.wf_active(&branch)?;
        // STD-TXN-090 since 1.0-rc13: the context of a start is `{role?, principal_kind?}`
        if i.get("ctx").is_some_and(|c| !c.is_null() && !c.is_object()) {
            return Err(BpaError::new("MODEL.INVALID_VALUE", "ctx is a map"));
        }
        let initiator = s(&i["process"], "initiator")
            .or_else(|| s(i, "principal"))
            .map(str::to_string);
        let variables = match i.get("variables") {
            v if empty(v) => json!({}),
            Some(v) => v.clone(),
            None => json!({}),
        };
        let iid = self.wf_create(
            &branch,
            i.get("definition"),
            i.get("instance_id"),
            &variables,
            initiator,
            None,
        )?;
        // PH-3 step 3: an action step runs as the principal who started the instance
        // (finding LV-6), in the role and the kind that principal started it with; they
        // are kept beside the instance, whose class is that of STD-TXN-090
        let mut who = Map::new();
        for k in ["principal_kind", "role"] {
            if let Some(v) = s(&i["process"], k).or_else(|| s(&i["ctx"], k)) {
                who.insert(k.to_string(), json!(v));
            }
        }
        // the roles a host states of a principal that holds several (DEC-140 item 3)
        if let Some(r) = i.get("roles").filter(|r| r.is_array()) {
            who.insert("roles".into(), r.clone());
        }
        self.wf_started_by(&branch, &iid, &Value::Object(who))?;
        self.wf_run(&branch, &iid)?;
        self.workflow(&json!({"branch": branch, "instance": iid}))
    }

    /// Keep the role and the kind of the principal who started an instance beside it
    /// (`{principal_kind?, role?, roles?}`; nothing when all are absent): its action steps
    /// run in them. `roles` are the roles a host states of a principal that holds several
    /// (DEC-140 item 3): the steps are decided for all of them, and `role` stays the role
    /// of their context. Used by `start_workflow` and for the instances `run.workflow`
    /// creates.
    pub(crate) fn wf_started_by(
        &mut self,
        branch: &str,
        iid: &str,
        who: &Value,
    ) -> Result<(), BpaError> {
        let mut kept = Map::new();
        for k in ["principal_kind", "role"] {
            if let Some(v) = s(who, k) {
                kept.insert(k.to_string(), json!(v));
            }
        }
        let roles = ubos_proto::role_set(s(who, "role"), who.get("roles"));
        if roles.len() > usize::from(s(who, "role").is_some()) {
            kept.insert("roles".into(), json!(roles));
        }
        if kept.is_empty() {
            return Ok(());
        }
        self.store
            .put_meta(&Self::wf_who_key(branch, iid), &Value::Object(kept))
    }

    /// Keep the approval evidence of the pending change whose application created an
    /// instance beside it (PH-3 part 5c, DEC-123; STD-LGS-043, STD-ISA-056): the commits of
    /// the steps of the instance are made because of those approvals, and the audit trail
    /// of the objects they change names them ([`Engine::wf_approvals`]). The commit
    /// records of the steps are not changed.
    pub(crate) fn wf_approved_by(
        &mut self,
        branch: &str,
        iid: &str,
        evidence: &Value,
    ) -> Result<(), BpaError> {
        if evidence.as_array().is_none_or(Vec::is_empty) {
            return Ok(());
        }
        self.store
            .put_meta(&Self::wf_approvals_key(branch, iid), evidence)
    }

    /// The approval evidence an instance was started on, each item with the member
    /// `workflow`: the instance through which the approvals reached the commit.
    pub(crate) fn wf_approvals(
        &mut self,
        branch: &str,
        iid: &str,
    ) -> Result<Option<Value>, BpaError> {
        let Some(Value::Array(items)) = self.store.meta(&Self::wf_approvals_key(branch, iid))?
        else {
            return Ok(None);
        };
        let items: Vec<Value> = items
            .into_iter()
            .map(|mut item| {
                item["workflow"] = json!(iid);
                item
            })
            .collect();
        Ok((!items.is_empty()).then_some(Value::Array(items)))
    }

    /// The key of the approval evidence an instance was started on.
    fn wf_approvals_key(branch: &str, iid: &str) -> String {
        format!("workflow:approvals:{branch}:{iid}")
    }

    /// The key of the principal context an instance was started with.
    fn wf_who_key(branch: &str, iid: &str) -> String {
        format!("workflow:who:{branch}:{iid}")
    }

    /// The body of a new instance of the definition version `version`.
    pub(crate) fn wf_new(
        &mut self,
        doid: &str,
        version: &str,
        variables: &Value,
        initiator: Option<String>,
        parent: Option<Value>,
    ) -> Result<Value, BpaError> {
        let d = self.version_body(version)?;
        check_definition(&d)?;
        let mut body = json!({"definition": doid, "definition_version": version,
            "status": "running", "variables": start_vars(&d, variables)?, "tokens": [],
            "forks": {}, "visits": {}, "done": {}, "log": [], "next_token": 1,
            "initiator": initiator.unwrap_or_else(|| crate::versioning::PRINCIPAL.into()),
            "migrations": []});
        if let Some(p) = parent {
            body["parent"] = p;
        }
        token(&mut body, s(&d, "start").unwrap_or_default(), Vec::new());
        Ok(body)
    }

    fn wf_create(
        &mut self,
        branch: &str,
        definition: Option<&Value>,
        iid: Option<&Value>,
        variables: &Value,
        initiator: Option<String>,
        parent: Option<Value>,
    ) -> Result<String, BpaError> {
        let (doid, o) = self.wf_ref(branch, definition, DEFINITION_CLASS)?;
        let iid = iid
            .and_then(Value::as_str)
            .ok_or_else(|| incomplete("instance_id"))?
            .to_string();
        let body = self.wf_new(&doid, &o.head, variables, initiator, parent)?;
        self.system_commit(&json!({"branch": branch, "process": {"kind": "kernel"},
            "changes": [{"op": "create", "object_id": iid, "class": INSTANCE_CLASS,
                "slug": format!("wf-{iid}"), "body": body}]}))?;
        Ok(iid)
    }

    /// Advance an instance until each of its tokens waits or it ends; every step is one
    /// committed state change.
    pub(crate) fn wf_run(&mut self, branch: &str, iid: &str) -> Result<(), BpaError> {
        let mut ended = None;
        for _ in 0..MAX_STEPS {
            let (head, body) = self.wf_body(branch, iid)?;
            if body["status"] != "running" {
                ended = Some(body);
                break;
            }
            let Some(tid) = tokens(&body)
                .iter()
                .find(|t| t.get("wait").is_none())
                .and_then(|t| s(t, "id"))
                .map(str::to_string)
            else {
                return self.workflow_tasks_sync(branch, iid, &body);
            };
            match self.wf_step_held(branch, iid, &head, body, &tid) {
                Ok(()) => {}
                // a failure of the node is not a failure of the step
                Err(e) if e.code.starts_with("NOD.") => return Err(e),
                // STD-TXN-093 (1.0-rc11, finding WF-5): a step that cannot be executed is
                // counted with the instance; the operation that advanced it succeeds
                Err(e) => {
                    self.wf_failed(branch, iid, &tid, e.code)?;
                    let (_, body) = self.wf_body(branch, iid)?;
                    return self.workflow_tasks_sync(branch, iid, &body);
                }
            }
        }
        let Some(body) = ended else {
            return Err(BpaError::new("LOGIC.LIMIT_EXCEEDED", "workflow steps"));
        };
        self.workflow_tasks_sync(branch, iid, &body)?;
        // a suspended sub-workflow has not ended: its parent keeps waiting
        if !empty(body.get("parent")) && body["status"] != "suspended" {
            self.wf_child_done(branch, iid, &body)?;
        }
        Ok(())
    }

    /// The outcome of an action step: the result of its port, or the code of its error.
    /// The process is idempotent under the coordinates of the attempt, so an action that
    /// committed before a crash is not run again.
    fn wf_action(
        &mut self,
        branch: &str,
        iid: &str,
        body: &Value,
        tok: &Value,
        d: &Value,
        st: &Value,
    ) -> Result<Result<Value, &'static str>, BpaError> {
        let params = wx_map(d, st.get("params"), &body["variables"])?;
        let key = format!(
            "workflow:{branch}:{iid}:{}:{}:{}:{}",
            s(tok, "id").unwrap_or_default(),
            s(tok, "step").unwrap_or_default(),
            tok["visit"],
            tok["attempt"]
        );
        let mut process = json!({"kind": "job", "initiator": body["initiator"],
            "idempotency_key": key,
            "workflow": {"instance": iid, "step": tok["step"], "visit": tok["visit"],
                "attempt": tok["attempt"]}});
        if self.services.is_some() {
            // under a host the process is recorded, linked to its instance (DSN-DVM-750)
            process["process_id"] = json!(derived_uuid(&json!(["ubos.workflow.action", key]))?);
        }
        // 1.0-rc12 (finding LV-6): the target as an expression over the variables; an
        // expression that fails is the failure of the action
        let target = match s(st, "target_expr") {
            Some(x) if st.get("target").is_none() => match wx(d, x, &body["variables"]) {
                Ok(t) => t,
                Err(e) => return Ok(Err(e.code)),
            },
            _ => st["target"].clone(),
        };
        let mut input = json!({"branch": branch, "target": target,
            "port": st["port"], "params": params, "process": process});
        if let Some(mut who) = self.store.meta(&Self::wf_who_key(branch, iid))? {
            // the roles of the initiator beside the role of the context
            if let Some(r) = who.as_object_mut().and_then(|w| w.remove("roles")) {
                input["roles"] = r;
            }
            if who.as_object().is_some_and(|w| !w.is_empty()) {
                input["ctx"] = who;
            }
        }
        if st["defer"] == json!(true) {
            // PH-3 step 4: an action step may run as a deferring request, as a step
            // process of a saga may (STD-TXN-080 since 1.0-rc11) — a decision that requires
            // steps then stores a pending change (STD-TXN-060) and the step is done; without
            // `defer` such a decision is the failure RULE.DECISION_REQUIRES of the step
            input["defer"] = json!(true);
        }
        match self.execute(&input) {
            Ok(out) => Ok(Ok(out["result"].clone())),
            // a failure of the node is not an outcome of the step
            Err(e) if e.code.starts_with("NOD.") => Err(e),
            Err(e) => Ok(Err(e.code)),
        }
    }

    /// One step of an instance with its commit, then the due rules of the calendars the
    /// step wrote (STD-TXN-091; finding K11-11 of PH-2 step 7). The port of an action step
    /// may write a business calendar while a `due` timer of its own instance waits: the
    /// recomputation of that timer is a commit of the instance, so it runs after the
    /// commit of the step and not inside it, where the step would find its instance
    /// moved (`TXN.HEAD_MOVED`). A step inside a step — an instance the action started —
    /// leaves the recomputation to the outermost one.
    fn wf_step_held(
        &mut self,
        branch: &str,
        iid: &str,
        head: &str,
        body: Value,
        tid: &str,
    ) -> Result<(), BpaError> {
        let outer = self.calendar_hold.replace(BTreeSet::new());
        let r = self.wf_step(branch, iid, head, body, tid);
        let held = std::mem::replace(&mut self.calendar_hold, outer).unwrap_or_default();
        if let Some(o) = self.calendar_hold.as_mut() {
            o.extend(held);
            return r;
        }
        for b in held {
            match self.calendar_changed(&b) {
                Ok(()) => {}
                // the failure of the step is the one to report
                Err(e) if r.is_err() && !e.code.starts_with("NOD.") => {}
                Err(e) => return Err(e),
            }
        }
        r
    }

    fn wf_step(
        &mut self,
        branch: &str,
        iid: &str,
        head: &str,
        mut body: Value,
        tid: &str,
    ) -> Result<(), BpaError> {
        let d = self.version_body(s(&body, "definition_version").unwrap_or_default())?;
        let since = self.wf_head_cseq(branch)? + 1;
        let at = token_at(&body, tid).ok_or_else(|| invalid("unknown token"))?;
        let tok = body["tokens"][at].clone();
        let step = s(&tok, "step").unwrap_or_default().to_string();
        let st = d["steps"][&step].clone();
        let next = s(&st, "next").unwrap_or_default().to_string();
        let mut events = Vec::new();
        match s(&st, "type").unwrap_or_default() {
            "action" => match self.wf_action(branch, iid, &body, &tok, &d, &st)? {
                Ok(result) => {
                    if let Some(r) = s(&st, "result").filter(|r| !r.is_empty()) {
                        set_var(&d, &mut body["variables"], r, &result)?;
                    }
                    log(&mut body, at, "ok", json!({"attempt": tok["attempt"]}));
                    visit(&mut body, at, &next);
                }
                Err(code) => {
                    log(
                        &mut body,
                        at,
                        "error",
                        json!({"attempt": tok["attempt"], "code": code}),
                    );
                    let attempt = tok["attempt"].as_u64().unwrap_or(1);
                    if attempt <= st["retries"].as_u64().unwrap_or_default() {
                        body["tokens"][at]["attempt"] = json!(attempt + 1);
                    } else if let Some(n) = s(&st, "on_error").filter(|n| !n.is_empty()) {
                        visit(&mut body, at, n);
                    } else {
                        end(
                            &mut body,
                            "failed",
                            Some(json!({"step": step, "code": code})),
                        );
                    }
                }
            },
            "decision" => {
                let default = s(&st, "default").unwrap_or_default();
                let nxt = if present(&st, "table") {
                    let tv = self.table_version(branch, &json!({}), &st["table"], None)?;
                    let inputs = wx_map(&d, st.get("inputs"), &body["variables"])?;
                    let out = tv.table.evaluate(&inputs)?.to_json()["outputs"].clone();
                    let value = out
                        .get(s(&st, "output").unwrap_or_default())
                        .cloned()
                        .unwrap_or(Value::Null);
                    let key = match &value {
                        Value::String(t) => t.clone(),
                        v => canonical(v)?,
                    };
                    s(&st["branches"], &key).unwrap_or(default).to_string()
                } else {
                    let mut found = None;
                    for c in st["cases"].as_array().into_iter().flatten() {
                        let when = s(c, "when").unwrap_or_default();
                        if wx(&d, when, &body["variables"])? == json!(true) {
                            found = s(c, "next");
                            break;
                        }
                    }
                    found.unwrap_or(default).to_string()
                };
                log(&mut body, at, "ok", json!({"next": nxt}));
                visit(&mut body, at, &nxt);
            }
            "parallel" => {
                let fid = format!("{tid}/{}", tok["visit"]);
                let branches = st["branches"].as_array().cloned().unwrap_or_default();
                body["forks"][&fid] = json!({"join": st["join"], "n": branches.len(),
                    "arrived": [], "fired": false});
                log(&mut body, at, "ok", json!({"fork": fid}));
                remove_token(&mut body, at);
                let mut forks = tok["forks"].as_array().cloned().unwrap_or_default();
                forks.push(json!(fid));
                for b in &branches {
                    token(&mut body, b.as_str().unwrap_or_default(), forks.clone());
                }
            }
            "join" => {
                let mut forks = tok["forks"].as_array().cloned().unwrap_or_default();
                let fid = forks.pop().and_then(|f| f.as_str().map(str::to_string));
                let known = fid
                    .as_ref()
                    .is_some_and(|f| s(&body["forks"][f], "join") == Some(step.as_str()));
                match fid {
                    Some(fid) if known => {
                        if let Some(a) = body["forks"][&fid]["arrived"].as_array_mut() {
                            a.push(json!(tid));
                        }
                        log(&mut body, at, "arrived", json!({"fork": fid}));
                        remove_token(&mut body, at);
                        let fork = &body["forks"][&fid];
                        let all = fork["arrived"].as_array().map(Vec::len).unwrap_or_default()
                            as u64
                            == fork["n"].as_u64().unwrap_or_default();
                        if all && fork["fired"] != json!(true) {
                            body["forks"][&fid]["fired"] = json!(true);
                            token(&mut body, &next, forks);
                        }
                    }
                    _ => {
                        remove_token(&mut body, at);
                        end(
                            &mut body,
                            "failed",
                            Some(json!({"step": step, "code": "MODEL.INVALID_VALUE"})),
                        );
                    }
                }
            }
            "end" => {
                let outcome = s(&st, "outcome").unwrap_or("completed").to_string();
                log(&mut body, at, &outcome, json!({}));
                end(&mut body, &outcome, None);
            }
            "wait_event" => {
                let key = wx(
                    &d,
                    s(&st, "correlation").unwrap_or_default(),
                    &body["variables"],
                )?;
                match self.wf_buffered(branch, &st, &key)? {
                    None => {
                        body["tokens"][at]["wait"] =
                            json!({"event_type": st["event_type"], "key": key, "since": since});
                    }
                    Some(mut ev) => {
                        if let Some(r) = s(&st, "result").filter(|r| !r.is_empty()) {
                            set_var(&d, &mut body["variables"], r, &ev["payload"])?;
                        }
                        log(
                            &mut body,
                            at,
                            "event",
                            json!({"event_id": ev["event_id"], "buffered": true}),
                        );
                        visit(&mut body, at, &next);
                        ev["state"] = json!("consumed");
                        ev["result"] = json!({"woken": null, "buffered": true, "consumed": true});
                        events.push(ev);
                    }
                }
            }
            "timer" => {
                let mut wait = json!({"since": since});
                if present(&st, "due") {
                    // 1.0-rc11 (finding WF-1): the rule is evaluated at the entry into
                    // the step, over the variables that have a value
                    let params: Map<String, Value> = body["variables"]
                        .as_object()
                        .into_iter()
                        .flatten()
                        .filter(|(_, v)| !v.is_null())
                        .map(|(k, v)| (k.clone(), v.clone()))
                        .collect();
                    let mut rule = json!({"expr": st["due"], "at": self.now, "params": params});
                    if present(&st, "calendar") {
                        // 1.0-rc12 (finding K11-5)
                        rule["calendar"] = st["calendar"].clone();
                    }
                    let (due, rule) = self.wf_due(branch, &d, &rule)?;
                    wait["due"] = json!(due);
                    wait["rule"] = rule;
                } else {
                    wait["due"] = json!(shift(&self.now, s(&st, "after").unwrap_or_default(), 1)?);
                }
                body["tokens"][at]["wait"] = wait;
            }
            "human_task" => {
                let mut wait = json!({"task": true, "since": since});
                if !empty(st.get("assignee")) {
                    wait["assignee"] = st["assignee"].clone();
                }
                body["tokens"][at]["wait"] = wait;
            }
            "sub_workflow" => {
                let child = derived_uuid(&json!([
                    "ubos.workflow.child",
                    iid,
                    tid,
                    step,
                    tok["visit"]
                ]))?;
                // the definition and the inputs are resolved before the token waits, so a
                // sub-workflow that cannot be started is a failure of the step that is
                // attempted again (STD-TXN-093)
                let (_, dref) = self.wf_ref(branch, st.get("definition"), DEFINITION_CLASS)?;
                let child_def = self.version_body(&dref.head)?;
                check_definition(&child_def)?;
                let inputs = wx_map(&d, st.get("inputs"), &body["variables"])?;
                start_vars(&child_def, &inputs)?;
                body["tokens"][at]["wait"] = json!({"child": child, "since": since});
                self.wf_save(branch, iid, head, &body, None, Vec::new())?;
                self.wf_create(
                    branch,
                    st.get("definition"),
                    Some(&json!(child)),
                    &inputs,
                    s(&body, "initiator").map(str::to_string),
                    Some(json!({"instance": iid, "token": tid})),
                )?;
                return self.wf_run(branch, &child);
            }
            _ => return Err(invalid("unknown step type")),
        }
        self.wf_save(branch, iid, head, &body, None, events)
    }

    /// The due time of a due rule `{expr, params, at}` of a timer step (STD-TXN-091 since
    /// 1.0-rc11, finding WF-1): the expression over the variables as `params`, with the
    /// clock of the entry into the step (`at`) and the calendars and rates stored on the
    /// branch of the instance as they are now, at the valid date of the entry. An instant
    /// is the due time; a date is due at the first instant of the following day. Returns
    /// the due time and the rule with its evidence (`value`, `versions`).
    fn wf_due(
        &mut self,
        branch: &str,
        d: &Value,
        rule: &Value,
    ) -> Result<(String, Value), BpaError> {
        let expr = s(rule, "expr").unwrap_or_default();
        let at = s(rule, "at").unwrap_or(&self.now).to_string();
        let mut types = Map::new();
        let mut params = Map::new();
        for v in d["variables"].as_array().into_iter().flatten() {
            let name = s(v, "name").unwrap_or_default();
            types.insert(name.into(), v.clone());
            if let Some(x) = rule["params"].get(name).filter(|x| !x.is_null()) {
                params.insert(name.into(), x.clone());
            }
        }
        let input = json!({"expr": expr, "params_types": types, "params": params,
            "ctx": {"now": at, "branch": branch}});
        let reference = if ubos_expr::mentions_reference(expr) {
            Some(std::rc::Rc::new(
                self.reference_snapshot(branch, &json!({}), Some(&at))?.0,
            ))
        } else {
            None
        };
        let r = crate::money::scoped(&reference, || ubos_expr::eval_expr(&input, None))?;
        let wrong = || BpaError::new("LOGIC.TYPE_ERROR", "a due rule gives an instant or a date");
        let value = r["value"].as_str().ok_or_else(wrong)?.to_string();
        let kind = match s(&r, "type") {
            Some("any") if value.len() == 10 => "date",
            Some("any") => "instant",
            Some(k) => k,
            None => "",
        };
        let due = match kind {
            "date" => {
                let day = ubos_types::time::parse_date(&value)?
                    .succ_opt()
                    .ok_or_else(|| invalid("the due date is out of range"))?;
                let day = day.format("%Y-%m-%d").to_string();
                match rule.get("calendar").filter(|c| !c.is_null()) {
                    // 1.0-rc12 (finding K11-5): the day ends in the time zone of the
                    // calendar the step names (UTC when the calendar has none)
                    Some(c) => {
                        let (_, o) = self.wf_ref(branch, Some(c), CALENDAR_CLASS)?;
                        let cal = self.version_body(&o.head)?;
                        let tz = s(&cal, "time_zone").filter(|z| !z.is_empty());
                        ubos_types::time::local_to_instant(
                            &day,
                            "00:00:00",
                            tz.unwrap_or("UTC"),
                            None,
                        )?
                    }
                    None => format!("{day}T00:00:00.000000Z"),
                }
            }
            "instant" => value.clone(),
            _ => return Err(wrong()),
        };
        parse_instant(&due)?;
        let versions: Vec<Value> = reference
            .map(|d| d.take_used())
            .unwrap_or_default()
            .into_iter()
            .map(|(o, v)| json!({"object_id": o, "version": v}))
            .collect();
        let mut out = json!({"expr": expr, "at": at, "params": rule["params"]});
        if let Some(c) = rule.get("calendar").filter(|c| !c.is_null()) {
            out["calendar"] = c.clone();
        }
        if !out["params"].is_object() {
            out["params"] = json!({});
        }
        out["value"] = json!(value);
        out["versions"] = json!(versions);
        Ok((due, out))
    }

    /// STD-TXN-093 (1.0-rc11, finding WF-5): record that the step of a token could not be
    /// executed, in one commit of the instance. The count is that of the failures in
    /// succession of the same token at the same step and visit with the same code; the
    /// third one suspends the instance and releases `WorkflowInstanceSuspended`.
    fn wf_failed(
        &mut self,
        branch: &str,
        iid: &str,
        tid: &str,
        code: &str,
    ) -> Result<(), BpaError> {
        let (head, mut body) = self.wf_body(branch, iid)?;
        let Some(at) = token_at(&body, tid).filter(|_| body["status"] == "running") else {
            return Ok(());
        };
        let tok = body["tokens"][at].clone();
        let f = &body["failure"];
        let same = f["step"] == tok["step"]
            && f["visit"] == tok["visit"]
            && f["token"] == tok["id"]
            && s(f, "code") == Some(code);
        let count = if same {
            f["count"].as_u64().unwrap_or_default() + 1
        } else {
            1
        };
        body["failure"] = json!({"step": tok["step"], "visit": tok["visit"],
            "token": tok["id"], "code": code, "count": count});
        log(
            &mut body,
            at,
            "error",
            json!({"code": code, "failures": count}),
        );
        let mut process = None;
        if count >= POISON_FAILURES {
            body["status"] = json!("suspended");
            body["error"] = json!({"step": tok["step"], "visit": tok["visit"], "code": code,
                "failures": count});
            process = Some(
                json!({"effects": [{"type": SUSPENDED_EVENT, "object_id": iid,
                "payload": {"instance_id": iid, "step": tok["step"], "visit": tok["visit"],
                    "code": code, "failures": count}}]}),
            );
        }
        self.wf_save(branch, iid, &head, &body, process, Vec::new())
    }

    /// `resume_workflow {branch?, instance, principal?, reason?}` (STD-TXN-093): advance
    /// an instance again. A suspended instance returns to `running` in one commit that
    /// clears `failure` and `error` and logs `resumed` with the principal and the reason;
    /// the failed step is then attempted again and the timers that came due meanwhile
    /// fire. An instance that has ended fails with `FLOW.TRANSITION_NOT_ALLOWED`.
    pub fn resume_workflow(&mut self, i: &Value) -> Result<Value, BpaError> {
        let branch = Self::wf_branch(i);
        self.wf_active(&branch)?;
        let iid = s(i, "instance").unwrap_or_default().to_string();
        let (head, mut body) = self.wf_body(&branch, &iid)?;
        if body["status"] == "suspended" {
            let principal = s(i, "principal").ok_or_else(|| incomplete("principal"))?;
            let f = body["failure"].clone();
            body["failure"] = Value::Null;
            body["error"] = Value::Null;
            body["status"] = json!("running");
            let mut e = json!({"step": f["step"], "visit": f["visit"], "token": f["token"],
                "outcome": "resumed", "principal": principal});
            if let Some(r) = s(i, "reason").filter(|r| !r.is_empty()) {
                e["reason"] = json!(r);
            }
            match body["log"].as_array_mut() {
                Some(l) => l.push(e),
                None => body["log"] = json!([e]),
            }
            self.wf_save(
                &branch,
                &iid,
                &head,
                &body,
                Some(json!({"initiator": principal})),
                Vec::new(),
            )?;
        } else if body["status"] != "running" {
            return Err(BpaError::with_details(
                "FLOW.TRANSITION_NOT_ALLOWED",
                json!({"instance": iid, "status": body["status"]}),
            ));
        }
        self.wf_run(&branch, &iid)?;
        self.wf_fire_due(&branch, &iid)?;
        self.workflow(&json!({"branch": branch, "instance": iid}))
    }

    /// Fire the timers of an instance whose due time has come, in the order of their due
    /// times: those that came due while it was suspended or that a calendar moved.
    fn wf_fire_due(&mut self, branch: &str, iid: &str) -> Result<(), BpaError> {
        let (_, body) = self.wf_body(branch, iid)?;
        if body["status"] != "running" {
            return Ok(());
        }
        let now = self.now.clone();
        let mut due: Vec<(String, u32)> = tokens(&body)
            .iter()
            .filter_map(|t| {
                let d = s(&t["wait"], "due").filter(|d| *d <= now.as_str())?;
                Some((d.to_string(), s(t, "id").and_then(token_number)?))
            })
            .collect();
        due.sort();
        for (_, n) in due {
            self.wf_fire(branch, iid, &format!("t{n}"))?;
        }
        Ok(())
    }

    /// STD-TXN-091: the oldest buffered event of the step's type and key that arrived
    /// within the step's buffer window.
    fn wf_buffered(
        &mut self,
        branch: &str,
        st: &Value,
        key: &Value,
    ) -> Result<Option<Value>, BpaError> {
        let Some(buffer) = s(st, "buffer") else {
            return Ok(None);
        };
        let since = shift(&self.now, buffer, -1)?;
        let events = self.store.buffered_work_events(
            branch,
            s(st, "event_type").unwrap_or_default(),
            &canonical(key)?,
        )?;
        Ok(events
            .into_iter()
            .find(|e| s(e, "arrived_at").is_some_and(|a| a >= since.as_str())))
    }

    /// A sub-workflow that ended moves the waiting token of its parent.
    fn wf_child_done(&mut self, branch: &str, cid: &str, child: &Value) -> Result<(), BpaError> {
        let pid = s(&child["parent"], "instance")
            .unwrap_or_default()
            .to_string();
        let (head, mut body) = self.wf_body(branch, &pid)?;
        let Some(at) = tokens(&body)
            .iter()
            .position(|t| s(&t["wait"], "child") == Some(cid))
            .filter(|_| body["status"] == "running")
        else {
            return Ok(());
        };
        let d = self.version_body(s(&body, "definition_version").unwrap_or_default())?;
        let step = s(&body["tokens"][at], "step")
            .unwrap_or_default()
            .to_string();
        let st = &d["steps"][&step];
        if child["status"] == "completed" {
            for (pv, cv) in st["outputs"].as_object().into_iter().flatten() {
                let value = child["variables"]
                    .get(cv.as_str().unwrap_or_default())
                    .cloned()
                    .unwrap_or(Value::Null);
                set_var(&d, &mut body["variables"], pv, &value)?;
            }
            log(&mut body, at, "ok", json!({"child": cid}));
            visit(&mut body, at, s(st, "next").unwrap_or_default());
        } else {
            log(&mut body, at, "error", json!({"child": cid}));
            end(
                &mut body,
                "failed",
                Some(json!({"step": step, "child": cid})),
            );
        }
        self.wf_save(branch, &pid, &head, &body, None, Vec::new())?;
        self.wf_run(branch, &pid)
    }

    /// `workflow {branch?, instance}`: the view of an instance: `{instance_id, status,
    /// definition_version, variables, waiting, error?}`.
    pub fn workflow(&mut self, i: &Value) -> Result<Value, BpaError> {
        let branch = Self::wf_branch(i);
        let iid = s(i, "instance").unwrap_or_default().to_string();
        let (_, body) = self.wf_body(&branch, &iid)?;
        let d = self.version_body(s(&body, "definition_version").unwrap_or_default())?;
        Ok(view(&iid, &body, &d))
    }

    /// `deliver_event {branch?, event_id, event_type, key, payload?}` (STD-TXN-091): an
    /// event wakes at most one step waiting for its type and correlation key, the one
    /// waiting longest; a repeated event identifier returns the first result.
    pub fn deliver_event(&mut self, i: &Value) -> Result<Value, BpaError> {
        let branch = Self::wf_branch(i);
        let (Some(eid), Some(etype), Some(key)) =
            (s(i, "event_id"), s(i, "event_type"), i.get("key"))
        else {
            return Err(incomplete("an event has event_id, event_type and key"));
        };
        let payload = i.get("payload").cloned().unwrap_or(Value::Null);
        let hash = content_id(
            "ubos.chunk.v1",
            &json!({"branch": i.get("branch"), "event_type": etype, "key": key,
                "payload": payload}),
        )?;
        if let Some(known) = self.store.work_event(eid)? {
            if s(&known, "hash") != Some(hash.as_str()) {
                return Err(BpaError::new(
                    "TXN.IDEMPOTENCY_MISMATCH",
                    "another event under the same identifier",
                ));
            }
            let mut r = known["result"].clone();
            r["duplicate"] = json!(true);
            return Ok(r);
        }
        self.wf_active(&branch)?;
        let ckey = canonical(key)?;
        // the candidates of the wait index, each checked against its instance
        // 1.0-rc11 (finding WF-9): tokens in the order of their numbers, not as text
        let mut best: Option<(u64, String, u32, String)> = None;
        for w in self.store.work_waits(&branch, etype, &ckey, MAX_WAITERS)? {
            let iid = s(&w, "target").unwrap_or_default().to_string();
            let body = match self.wf_body(&branch, &iid) {
                Ok((_, b)) => b,
                Err(e) if e.code == "IAM.NOT_FOUND" => continue,
                Err(e) => return Err(e),
            };
            if body["status"] != "running" {
                continue;
            }
            for t in tokens(&body) {
                let wait = &t["wait"];
                if s(wait, "event_type") == Some(etype)
                    && canonical(wait.get("key").unwrap_or(&Value::Null))? == ckey
                {
                    let tid = s(t, "id").unwrap_or_default();
                    let order = (
                        wait["since"].as_u64().unwrap_or_default(),
                        iid.clone(),
                        token_number(tid).unwrap_or(u32::MAX),
                        tid.to_string(),
                    );
                    if best.as_ref().is_none_or(|b| order < *b) {
                        best = Some(order);
                    }
                }
            }
        }
        let mut record = json!({"event_id": eid, "branch": branch, "event_type": etype,
            "key": ckey, "payload": payload, "hash": hash, "arrived_at": self.now});
        let Some((_, iid, _, tid)) = best else {
            let result = json!({"woken": null, "buffered": true});
            record["state"] = json!("buffered");
            record["result"] = result.clone();
            self.store.put_work(
                &branch,
                &ubos_store::WorkWrite {
                    rows: Vec::new(),
                    events: vec![record],
                    outcomes: Vec::new(),
                },
            )?;
            return Ok(result);
        };
        let (head, mut body) = self.wf_body(&branch, &iid)?;
        let d = self.version_body(s(&body, "definition_version").unwrap_or_default())?;
        let at = token_at(&body, &tid).ok_or_else(|| invalid("unknown token"))?;
        let step = s(&body["tokens"][at], "step")
            .unwrap_or_default()
            .to_string();
        let st = &d["steps"][&step];
        if let Some(r) = s(st, "result").filter(|r| !r.is_empty()) {
            set_var(&d, &mut body["variables"], r, &payload)?;
        }
        let result = json!({"woken": {"instance_id": iid, "step": step,
            "visit": body["tokens"][at]["visit"]}});
        log(&mut body, at, "event", json!({"event_id": eid}));
        visit(&mut body, at, s(st, "next").unwrap_or_default());
        record["state"] = json!("delivered");
        record["result"] = result.clone();
        // the record of the event is written by the commit that wakes the step
        self.wf_save(&branch, &iid, &head, &body, None, vec![record])?;
        self.wf_run(&branch, &iid)?;
        Ok(result)
    }

    /// `complete_task {branch?, instance, step, visit?, principal, data?}` (STD-TXN-091):
    /// complete a human task; the completion of (instance, step, visit) is idempotent.
    pub fn complete_task(&mut self, i: &Value) -> Result<Value, BpaError> {
        let branch = Self::wf_branch(i);
        let principal = s(i, "principal")
            .ok_or_else(|| incomplete("principal"))?
            .to_string();
        let iid = s(i, "instance").unwrap_or_default().to_string();
        let step = i.get("step").cloned().unwrap_or(Value::Null);
        let (head, mut body) = self.wf_body(&branch, &iid)?;
        let data = i.get("data").cloned().unwrap_or(Value::Null);
        let hash = content_id(
            "ubos.chunk.v1",
            &json!({"principal": principal, "data": data}),
        )?;
        let at = tokens(&body).iter().position(|t| {
            t["step"] == step
                && !empty(t["wait"].get("task"))
                && i.get("visit").is_none_or(|v| *v == t["visit"])
        });
        let visit_of = match at {
            Some(a) => body["tokens"][a]["visit"].clone(),
            None => i
                .get("visit")
                .cloned()
                .unwrap_or_else(|| body["visits"][step.as_str().unwrap_or_default()].clone()),
        };
        let text = |v: &Value| match v {
            Value::Null => "None".to_string(),
            Value::String(t) => t.clone(),
            v => v.to_string(),
        };
        let key = format!("{}/{}", text(&step), text(&visit_of));
        if let Some(done) = body["done"].get(&key).filter(|d| !d.is_null()) {
            if s(done, "hash") != Some(hash.as_str()) {
                return Err(BpaError::new(
                    "TXN.IDEMPOTENCY_MISMATCH",
                    "another completion of the task",
                ));
            }
            let mut out = self.workflow(&json!({"branch": branch, "instance": iid}))?;
            out["duplicate"] = json!(true);
            return Ok(out);
        }
        let Some(at) = at.filter(|_| body["status"] == "running") else {
            return Err(BpaError::with_details(
                "FLOW.TRANSITION_NOT_ALLOWED",
                json!({"step": step, "waiting": false}),
            ));
        };
        let assignee = &body["tokens"][at]["wait"]["assignee"];
        if !empty(Some(assignee)) && *assignee != json!(principal) {
            return Err(BpaError::new(
                "IAM.DENIED",
                "the task is assigned to another principal",
            ));
        }
        let d = self.version_body(s(&body, "definition_version").unwrap_or_default())?;
        let st = &d["steps"][step.as_str().unwrap_or_default()];
        if let Some(r) = s(st, "result").filter(|r| !r.is_empty()) {
            set_var(&d, &mut body["variables"], r, &data)?;
        }
        body["done"][&key] = json!({"principal": principal, "hash": hash});
        log(&mut body, at, "completed", json!({"principal": principal}));
        visit(&mut body, at, s(st, "next").unwrap_or_default());
        self.wf_save(
            &branch,
            &iid,
            &head,
            &body,
            Some(json!({"initiator": principal})),
            Vec::new(),
        )?;
        self.wf_run(&branch, &iid)?;
        self.workflow(&json!({"branch": branch, "instance": iid}))
    }

    /// Fire the timer of a token when its due time has come: `Ok(false)` for a timer that
    /// is not waiting any more.
    pub(crate) fn wf_fire(&mut self, branch: &str, iid: &str, tid: &str) -> Result<bool, BpaError> {
        let (head, mut body) = match self.wf_body(branch, iid) {
            Ok(x) => x,
            Err(e) if e.code == "IAM.NOT_FOUND" => return Ok(false),
            Err(e) => return Err(e),
        };
        let now = self.now.clone();
        let Some(at) = token_at(&body, tid).filter(|a| {
            body["status"] == "running"
                && s(&body["tokens"][*a]["wait"], "due").is_some_and(|d| d <= now.as_str())
        }) else {
            return Ok(false);
        };
        let d = self.version_body(s(&body, "definition_version").unwrap_or_default())?;
        let due = body["tokens"][at]["wait"]["due"].clone();
        let step = s(&body["tokens"][at], "step")
            .unwrap_or_default()
            .to_string();
        log(&mut body, at, "fired", json!({"due": due}));
        visit(
            &mut body,
            at,
            s(&d["steps"][&step], "next").unwrap_or_default(),
        );
        self.wf_save(branch, iid, &head, &body, None, Vec::new())?;
        self.wf_run(branch, iid)?;
        Ok(true)
    }

    /// STD-TXN-091: the timers of workflow instances whose due time has come fire when the
    /// clock advances, in the order of their due time (the adapter's `set_now`). The
    /// timers due are taken once: a timer that becomes due by a step fired here waits for
    /// the next advance of the clock.
    pub fn workflow_timers(&mut self) -> Result<(), BpaError> {
        let now = self.now.clone();
        let due = self.store.due_work_timers(&now, usize::MAX)?;
        for t in due {
            let step = t["step"].as_u64().unwrap_or_default();
            let (branch, iid) = (
                s(&t, "branch").unwrap_or("main").to_string(),
                s(&t, "target").unwrap_or_default().to_string(),
            );
            // step 0 is the resume timer of an instance, served by the host scheduler
            if step == 0 || self.wf_active(&branch).is_err() {
                continue;
            }
            self.wf_fire(&branch, &iid, &format!("t{step}"))?;
        }
        Ok(())
    }

    /// `recompute_workflow_due {branch?}` (STD-TXN-091 since 1.0-rc11, finding WF-1;
    /// finding W-4 of step 4): evaluate again the `due` rules of the waiting timer steps
    /// — of one branch, or of every branch — with the `params` and the clock of their
    /// first evaluation and the calendars as they are now. A due time that changed is
    /// one commit of the instance, logged as `due_changed` with `from` and `to`, and its
    /// timer follows; a rule that cannot be evaluated any more keeps its due time; a due
    /// time that has come fires. Returns the timers moved.
    pub fn recompute_workflow_due(&mut self, i: &Value) -> Result<Value, BpaError> {
        let only = s(i, "branch").map(str::to_string);
        let mut moved = Vec::new();
        let mut seen = BTreeSet::new();
        let mut changed_instances = Vec::new();
        for t in self
            .store
            .due_work_timers("9999-12-31T23:59:59.999999Z", usize::MAX)?
        {
            let (branch, iid) = (
                s(&t, "branch").unwrap_or("main").to_string(),
                s(&t, "target").unwrap_or_default().to_string(),
            );
            if only.as_ref().is_some_and(|b| *b != branch)
                || !seen.insert((branch.clone(), iid.clone()))
                || self.wf_active(&branch).is_err()
            {
                continue;
            }
            let (head, mut body) = match self.wf_body(&branch, &iid) {
                Ok(x) => x,
                Err(e) if e.code == "IAM.NOT_FOUND" => continue,
                Err(e) => return Err(e),
            };
            if body["status"] != "running" {
                continue;
            }
            let d = self.version_body(s(&body, "definition_version").unwrap_or_default())?;
            let mut entries = Vec::new();
            for at in 0..tokens(&body).len() {
                let wait = body["tokens"][at]["wait"].clone();
                if !wait["rule"].is_object() {
                    continue;
                }
                let (due, rule) = match self.wf_due(&branch, &d, &wait["rule"]) {
                    Ok(x) => x,
                    Err(e) if e.code.starts_with("NOD.") => return Err(e),
                    // the due time stays while the rule cannot be evaluated
                    Err(_) => continue,
                };
                if s(&wait, "due") != Some(due.as_str()) {
                    let tok = &body["tokens"][at];
                    moved.push(json!({"branch": branch, "instance": iid,
                        "token": tok["id"], "from": wait["due"], "to": due}));
                    entries.push(json!({"step": tok["step"], "visit": tok["visit"],
                        "token": tok["id"], "outcome": "due_changed", "from": wait["due"],
                        "to": due}));
                    body["tokens"][at]["wait"]["due"] = json!(due);
                    body["tokens"][at]["wait"]["rule"] = rule;
                }
            }
            if !entries.is_empty() {
                match body["log"].as_array_mut() {
                    Some(l) => l.extend(entries),
                    None => body["log"] = Value::Array(entries),
                }
                self.wf_save(&branch, &iid, &head, &body, None, Vec::new())?;
                changed_instances.push((branch, iid));
            }
        }
        for (branch, iid) in changed_instances {
            self.wf_fire_due(&branch, &iid)?;
        }
        Ok(json!({"moved": moved}))
    }

    /// `migrate_workflow {branch?, instance, version?, step_map}` (STD-TXN-092): move a
    /// running instance to another version of its definition; every active step is mapped
    /// explicitly to a step of the same type.
    pub fn migrate_workflow(&mut self, i: &Value) -> Result<Value, BpaError> {
        let branch = Self::wf_branch(i);
        let iid = s(i, "instance").unwrap_or_default().to_string();
        let (head, mut body) = self.wf_body(&branch, &iid)?;
        if body["status"] != "running" {
            return Err(BpaError::new(
                "MODEL.CONSTRAINT_VIOLATED",
                "the instance has ended",
            ));
        }
        let definition = s(&body, "definition").unwrap_or_default().to_string();
        let (o, ..) = self.object_view(&branch, &json!({}), &definition)?;
        let bad_version = || invalid("version is a version of the instance definition");
        let vh = match i.get("version") {
            v if empty(v) => o.head.clone(),
            Some(Value::String(v)) => v.clone(),
            _ => return Err(bad_version()),
        };
        let v = Repo::new(self.store.as_mut(), &self.registry)
            .version(&vh)
            .map_err(|_| bad_version())?;
        if s(&v, "object_id") != Some(definition.as_str()) || v["tombstone"] == json!(true) {
            return Err(bad_version());
        }
        let old = self.version_body(s(&body, "definition_version").unwrap_or_default())?;
        let new = v["body"].clone();
        check_definition(&new)?;
        let none = Map::new();
        let smap = match i.get("step_map") {
            Some(Value::Object(m)) => m,
            v if empty(v) => &none,
            _ => return Err(invalid("step_map is a map")),
        };
        let mut active: BTreeSet<String> = tokens(&body)
            .iter()
            .filter_map(|t| s(t, "step").map(str::to_string))
            .collect();
        for f in body["forks"].as_object().into_iter().flatten().map(|x| x.1) {
            if f["fired"] != json!(true)
                && let Some(j) = s(f, "join")
            {
                active.insert(j.to_string());
            }
        }
        let unmapped: Vec<&String> = active.iter().filter(|a| !smap.contains_key(*a)).collect();
        if !unmapped.is_empty() {
            return Err(BpaError::with_details(
                "MODEL.MIGRATION_REQUIRED",
                json!({"unmapped": unmapped}),
            ));
        }
        let target = |a: &str| smap[a].as_str().unwrap_or_default().to_string();
        for a in &active {
            let to = &new["steps"][target(a)];
            if !smap[a].is_string() || !to.is_object() || to["type"] != old["steps"][a]["type"] {
                return Err(invalid(format!("step {a} maps to a step of the same type")));
            }
        }
        for at in 0..tokens(&body).len() {
            let to = target(s(&body["tokens"][at], "step").unwrap_or_default());
            let n = body["visits"][&to]
                .as_u64()
                .unwrap_or_default()
                .max(body["tokens"][at]["visit"].as_u64().unwrap_or_default());
            body["tokens"][at]["step"] = json!(to);
            body["visits"][&to] = json!(n);
        }
        if let Some(forks) = body["forks"].as_object_mut() {
            for f in forks.values_mut() {
                if f["fired"] != json!(true) {
                    f["join"] = json!(target(s(f, "join").unwrap_or_default()));
                }
            }
        }
        let step_map: Map<String, Value> = active
            .iter()
            .map(|a| (a.clone(), smap[a].clone()))
            .collect();
        let entry = json!({"from": body["definition_version"], "to": vh, "step_map": step_map});
        match body["migrations"].as_array_mut() {
            Some(l) => l.push(entry),
            None => body["migrations"] = json!([entry]),
        }
        body["definition_version"] = json!(vh);
        self.wf_save(&branch, &iid, &head, &body, None, Vec::new())?;
        self.wf_run(&branch, &iid)?;
        self.workflow(&json!({"branch": branch, "instance": iid}))
    }

    /// `sweep_workflow_events {before, buffered?}`: remove the records of the events that
    /// arrived before an instant: those delivered or consumed, and with `buffered` also
    /// those still buffered. An event whose record is gone is new when it is delivered
    /// again. Returns `{removed}`.
    pub fn sweep_workflow_events(&mut self, i: &Value) -> Result<Value, BpaError> {
        let before = s(i, "before").ok_or_else(|| incomplete("before"))?;
        parse_instant(before)?;
        let n = self
            .store
            .sweep_work_events(before, i["buffered"] == json!(true))?;
        Ok(json!({"removed": n}))
    }

    /// The tasks of the waiting human-task steps of an instance follow its state
    /// ([`Engine::workflow_tasks`]): a waiting step without a task gets one, an active
    /// task whose step waits no more is ended. The task of a step is identified by the
    /// instance, the step and the visit, so it is created once. A step may describe its
    /// task in a member `task`: `{assignee?, title?, priority?, due?, due_at?,
    /// escalation?}` as `task_create` takes them; without it the task is assigned to the
    /// step's `assignee`, or to the initiator of the instance.
    fn workflow_tasks_sync(
        &mut self,
        branch: &str,
        iid: &str,
        body: &Value,
    ) -> Result<(), BpaError> {
        if !self.workflow_tasks || self.ensure_work_classes().is_err() {
            return Ok(());
        }
        let ctx = json!({"process": {"kind": "kernel"}});
        // STD-TXN-093: a suspended instance is presented to the operators by a task for
        // the role `operations`; the task ends when the instance is resumed
        let suspended = body["status"] == "suspended";
        let mut presented = false;
        for t in self.tasks_of(SUSPENDED_TASK_KIND, iid)? {
            if s(&t["subject"], "branch").unwrap_or("main") != branch
                || !matches!(s(&t, "state"), Some("open" | "claimed"))
            {
                continue;
            }
            if suspended {
                presented = true;
            } else {
                let mut i = ctx.clone();
                i["task_id"] = t["task_id"].clone();
                self.task_close(&i, crate::tasks::COMPLETED, Some("resumed"))?;
            }
        }
        if suspended && !presented {
            let n = body["log"].as_array().map(Vec::len).unwrap_or_default();
            let e = &body["error"];
            let i = json!({"task_id": derived_uuid(&json!(["ubos.workflow.suspended", branch, iid, n]))?,
                "task_type": SUSPENDED_TASK_KIND, "assignee": {"role": OPERATIONS_ROLE},
                "title": format!("workflow instance suspended at step {}: {}",
                    s(e, "step").unwrap_or_default(), s(e, "code").unwrap_or_default()),
                "subject": {"kind": SUSPENDED_TASK_KIND, "id": iid, "branch": branch},
                "attributes": {"step": e["step"], "visit": e["visit"], "code": e["code"],
                    "failures": e["failures"]},
                "process": ctx["process"]});
            match self.task_create(&i) {
                Ok(_) => {}
                Err(e) if e.code == "TXN.ALREADY_EXISTS" => {}
                Err(e) => return Err(e),
            }
        }
        let d = self.version_body(s(body, "definition_version").unwrap_or_default())?;
        let coordinates = |t: &Value| (t["step"].clone(), t["visit"].clone());
        // the tasks of a suspended instance stay: they cannot be completed until it is
        // resumed (`FLOW.TRANSITION_NOT_ALLOWED`)
        let wanted: Vec<(Value, Value)> = tokens(body)
            .iter()
            .filter(|t| {
                matches!(s(body, "status"), Some("running" | "suspended"))
                    && !empty(t["wait"].get("task"))
            })
            .map(coordinates)
            .collect();
        let existing: Vec<Value> = self
            .tasks_of(TASK_KIND, iid)?
            .into_iter()
            .filter(|t| s(&t["subject"], "branch").unwrap_or("main") == branch)
            .collect();
        for t in &existing {
            let at = coordinates(&t["attributes"]);
            if !matches!(s(t, "state"), Some("open" | "claimed")) || wanted.contains(&at) {
                continue;
            }
            let key = format!("{}/{}", at.0.as_str().unwrap_or_default(), at.1);
            let (state, outcome) = match body["done"].get(&key) {
                Some(d) if !d.is_null() => (crate::tasks::COMPLETED, "completed"),
                _ => (crate::tasks::CANCELLED, "the step waits no more"),
            };
            let mut i = ctx.clone();
            i["task_id"] = t["task_id"].clone();
            self.task_close(&i, state, Some(outcome))?;
        }
        for (step, visit) in wanted {
            if existing
                .iter()
                .any(|t| coordinates(&t["attributes"]) == (step.clone(), visit.clone()))
            {
                continue;
            }
            let name = step.as_str().unwrap_or_default();
            let st = &d["steps"][name];
            let mut i = match st.get("task") {
                Some(Value::Object(m)) => Value::Object(m.clone()),
                _ => json!({}),
            };
            if !present(&i, "assignee") {
                let who = s(st, "assignee")
                    .filter(|a| !a.is_empty())
                    .or_else(|| s(body, "initiator"))
                    .unwrap_or_default();
                i["assignee"] = json!({"principal": who});
            }
            if !present(&i, "title") {
                i["title"] = json!(name);
            }
            i["task_id"] = json!(derived_uuid(&json!([
                "ubos.workflow.task",
                branch,
                iid,
                step,
                visit
            ]))?);
            i["task_type"] = json!(TASK_KIND);
            i["subject"] = json!({"kind": TASK_KIND, "id": iid, "branch": branch});
            i["attributes"] = json!({"step": step, "visit": visit});
            i["process"] = ctx["process"].clone();
            match self.task_create(&i) {
                Ok(_) => {}
                // created by an earlier run of the same step
                Err(e) if e.code == "TXN.ALREADY_EXISTS" => {}
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    /// The task of a waiting workflow step is being completed by `principal`
    /// (`task_complete`): check that the step can be completed, before the task changes.
    /// Returns the input of `complete_task` for a task of a workflow step.
    pub(crate) fn workflow_task_step(
        &mut self,
        task: &Value,
        principal: &str,
        data: Option<&Value>,
    ) -> Result<Option<Value>, BpaError> {
        if s(task, "task_type") != Some(TASK_KIND) || s(&task["subject"], "kind") != Some(TASK_KIND)
        {
            return Ok(None);
        }
        let branch = s(&task["subject"], "branch").unwrap_or("main").to_string();
        let iid = s(&task["subject"], "id").unwrap_or_default().to_string();
        let (step, visit) = (&task["attributes"]["step"], &task["attributes"]["visit"]);
        let (_, body) = self.wf_body(&branch, &iid)?;
        let tok = tokens(&body)
            .iter()
            .find(|t| {
                body["status"] == "running"
                    && t["step"] == *step
                    && t["visit"] == *visit
                    && !empty(t["wait"].get("task"))
            })
            .ok_or_else(|| {
                BpaError::with_details(
                    "FLOW.TRANSITION_NOT_ALLOWED",
                    json!({"step": step, "waiting": false}),
                )
            })?;
        let assignee = &tok["wait"]["assignee"];
        if !empty(Some(assignee)) && *assignee != json!(principal) {
            return Err(BpaError::new(
                "IAM.DENIED",
                "the task is assigned to another principal",
            ));
        }
        Ok(Some(
            json!({"branch": branch, "instance": iid, "step": step, "visit": visit,
            "principal": principal, "data": data}),
        ))
    }
}

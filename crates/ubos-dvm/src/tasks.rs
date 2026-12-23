//! Tasks, work queues, due dates and escalation in the kernel (PH-2 step 4d, DEC-101;
//! CAP-FLOW-05, -08; FR-FLOW-051…054, -081…083; DSN-DVM-743, -744, -751; DSN-NOD-227,
//! -231). BPA 1.0-rc9 has no clause for these operations: they are host operations of the
//! kernel, built to the design items.
//!
//! - **Objects.** A task is a System-kind object of the platform class `Task`, a work
//!   queue one of `WorkQueue` (namespace `ubos.platform`, outside BPA 1.0, like the
//!   platform classes of the node). The kernel declares the two classes in a VAE the first
//!   time a task operation runs ([`Engine::ensure_work_classes`]). The objects live on
//!   `main` and are written by the platform only (`system_commit`), so every change of a
//!   task is a commit with its author, process and time: the history of a task is the
//!   change history of its object (`task_history`, FR-FLOW-053).
//! - **Subject.** A task names what it is about by a neutral reference
//!   `{kind, id, branch?, class?}`: `kind` is `object` for an object of the VAE or any
//!   other lower-case name (`pending_change`, `change_set`, `workflow_step`, …) whose `id`
//!   the layer that created the task understands. The approval engine links a pending
//!   change to its tasks this way ([`Engine::tasks_of`], [`Engine::task_close`]).
//! - **Assignee.** `{principal}`, `{role}` or `{queue}`; the lists `principals` and
//!   `roles` name several candidates. A queue assigns by its rule (FR-FLOW-052): `manual`
//!   (the members claim), `round_robin`, `least_loaded` or `match` (the members whose
//!   skills contain the task's attribute, the least loaded of them).
//! - **States.** `open` → `claimed` → `completed`; `open` or `claimed` → `cancelled`;
//!   `claimed` → `open` by a release or a reassignment. A transition from another state
//!   fails with `FLOW.TRANSITION_NOT_ALLOWED`; a principal who may not make it with
//!   `IAM.DENIED` and the details `{task: <reason>}`.
//! - **Optimistic concurrency (DSN-DVM-743).** Every operation updates the task on the
//!   version it read; a caller may name the version it saw (`base`). A task that moved
//!   fails with `TXN.HEAD_MOVED`, so of two concurrent claims exactly one commits.
//! - **Delegation (FR-FLOW-091…093).** With `on_behalf_of`, the principal acted for must
//!   be eligible and the caller must hold a delegation from it that is in force and covers
//!   the task ([`Engine::delegated`]); the task and the commit record both principals.
//! - **Due dates (FR-FLOW-081, DSN-DVM-744).** `due_at` is an instant, given or computed by
//!   a due rule: an L1 expression over `params` (always `params.created`, the date of the
//!   clock, and `params.created_at`, its instant) that may name stored business calendars.
//!   A rule that gives a date is due at the end of that date (the start of the next day,
//!   UTC). The task keeps the rule, its value and the versions of the calendars read.
//!   The calendars are those of the branch of the task — the branch its subject names,
//!   `main` without one (STD-TXN-090; finding K11-4 of PH-2 step 7): the task of a
//!   workflow step on a sandbox branch follows the calendars of that sandbox.
//! - **Escalation (FR-FLOW-082).** A chain is a list of steps `{after, action, …}` in
//!   order: `after` is a duration after the due time, `action` is `notify` (`to`),
//!   `reassign` (`to`, an assignee) or `raise_priority` (`by`). The due time and every
//!   step are work timers of the store (DSN-DVM-751); [`Engine::escalate`] applies the
//!   timers due at the clock, each exactly once: the step number applied is part of the
//!   task, so a timer met again after a crash is dropped.
//! - **Time.** Every instant is read from the engine's clock (`Engine::now`), which a
//!   host sets from its clock service before each operation.

use crate::delegation::Usage;
use crate::stateful::Engine;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use ubos_types::time::{format_instant, parse_date, parse_instant};
use ubos_types::{BpaError, names};
use ubos_version::Repo;

/// The platform class of tasks.
pub const TASK_CLASS: &str = "Task";
/// The platform class of work queues.
pub const QUEUE_CLASS: &str = "WorkQueue";
/// The namespace of the two classes.
pub const NAMESPACE: &str = "ubos.platform";
/// The branch that holds tasks and queues.
pub const BRANCH: &str = "main";

/// The states of a task.
pub const OPEN: &str = "open";
/// Claimed by its owner.
pub const CLAIMED: &str = "claimed";
/// Completed with an outcome.
pub const COMPLETED: &str = "completed";
/// Cancelled.
pub const CANCELLED: &str = "cancelled";

const RULES: &[&str] = &["manual", "round_robin", "least_loaded", "match"];
const ACTIONS: &[&str] = &["notify", "reassign", "raise_priority"];

fn s<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

fn invalid(m: impl Into<String>) -> BpaError {
    BpaError::new("MODEL.INVALID_VALUE", m)
}

fn incomplete(m: impl Into<String>) -> BpaError {
    BpaError::new("MODEL.DECLARATION_INCOMPLETE", m)
}

fn denied(reason: &str, principal: &str) -> BpaError {
    BpaError::with_details(
        "IAM.DENIED",
        json!({"task": reason, "principal": principal}),
    )
}

fn present(v: &Value, k: &str) -> bool {
    v.get(k).is_some_and(|x| !x.is_null())
}

fn texts(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|x| x.as_str().map(str::to_string))
        .collect()
}

fn text_list(v: Option<&Value>, what: &str) -> Result<Vec<String>, BpaError> {
    match v {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(a)) => a
            .iter()
            .map(|x| {
                x.as_str()
                    .filter(|t| !t.is_empty())
                    .map(str::to_string)
                    .ok_or_else(|| invalid(format!("{what} is a list of texts")))
            })
            .collect(),
        Some(_) => Err(invalid(format!("{what} is a list of texts"))),
    }
}

fn field(name: &str, ty: &str, required: bool) -> Value {
    json!({"name": name, "label": name.replace('_', " "), "description": name.replace('_', " "),
        "type": ty, "required": required})
}

/// The declarations of the platform classes `Task` and `WorkQueue`.
pub fn classes() -> Value {
    let class = |name: &str, description: &str, fields: Vec<Value>| {
        json!({"name": name, "label": name, "namespace": NAMESPACE, "description": description,
            "parent": "SystemObject", "kind": "system", "schema_version": 1, "fields": fields})
    };
    json!([
        class(
            TASK_CLASS,
            "A human work item: type, subject, assignee, due time, priority, state and outcome (FR-FLOW-051)",
            vec![
                field("task_type", "text", true),
                field("title", "text", false),
                field("subject", "json", false),
                field("assignee", "json", true),
                field("queue", "text", false),
                field("owner", "text", false),
                field("on_behalf_of", "text", false),
                field("state", "text", true),
                field("priority", "integer", true),
                field("due_at", "instant", false),
                field("due", "json", false),
                field("overdue", "boolean", false),
                field("escalation", "json", false),
                field("escalated", "integer", false),
                field("attributes", "json", false),
                field("outcome", "text", false),
                field("data", "json", false),
                field("on_time", "boolean", false),
                field("created_at", "instant", true),
                field("created_by", "text", true),
                field("claimed_at", "instant", false),
                field("ended_at", "instant", false),
                field("ended_by", "text", false),
            ],
        ),
        class(
            QUEUE_CLASS,
            "A work queue: members, eligible roles, supervisors, assignment rule, default due rule and escalation chain (FR-FLOW-052)",
            vec![
                field("name", "text", true),
                field("members", "json", false),
                field("roles", "json", false),
                field("supervisors", "json", false),
                field("assignment", "text", true),
                field("attribute", "text", false),
                field("skills", "json", false),
                field("cursor", "integer", false),
                field("due", "json", false),
                field("escalation", "json", false),
            ],
        ),
    ])
}

/// A UUID derived from a domain and a name (version 8, RFC 9562): the identifiers of
/// queues (by name) and of tasks the caller did not name (by a counter of the VAE).
pub(crate) fn derived_id(domain: &str, name: &str) -> String {
    let h = Sha256::digest(format!("ubos.work.{domain}:{name}").as_bytes());
    let x: String = h.iter().take(16).map(|b| format!("{b:02x}")).collect();
    format!(
        "{}-{}-8{}-8{}-{}",
        &x[0..8],
        &x[8..12],
        &x[13..16],
        &x[17..20],
        &x[20..32]
    )
}

/// The object identifier of the queue of a name.
pub fn queue_id(name: &str) -> String {
    derived_id("queue", name)
}

/// `due_at` plus a duration (`P1D`, `PT4H`, …).
fn after(due_at: &str, duration: &str) -> Result<String, BpaError> {
    let us = ubos_expr::value::parse_duration(duration)?;
    let us = i64::try_from(us).map_err(|_| invalid("the duration is too long"))?;
    let t = parse_instant(due_at)?
        .checked_add_signed(chrono::Duration::microseconds(us))
        .ok_or_else(|| invalid("the duration is too long"))?;
    Ok(format_instant(&t))
}

/// The timers of a task from its state: none once it ended or without a due time; else
/// step 0 at the due time until it is overdue, and every escalation step not yet applied
/// at the due time plus its delay.
pub(crate) fn timers_of(task: &Value) -> Result<Vec<(u32, String)>, BpaError> {
    let mut timers = Vec::new();
    let active = matches!(s(task, "state"), Some(OPEN | CLAIMED));
    if let (true, Some(due)) = (active, s(task, "due_at")) {
        if task["overdue"] != json!(true) {
            timers.push((0u32, due.to_string()));
        }
        let done = task["escalated"].as_u64().unwrap_or_default();
        for (n, st) in task["escalation"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
        {
            let n = n as u64 + 1;
            if n > done {
                let at = after(due, s(st, "after").unwrap_or("PT0S"))?;
                timers.push((u32::try_from(n).unwrap_or(u32::MAX), at));
            }
        }
    }
    Ok(timers)
}

/// Check an escalation chain and return it in normal form.
fn chain_of(v: Option<&Value>) -> Result<Vec<Value>, BpaError> {
    let list = match v {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(Value::Array(a)) => a,
        Some(_) => return Err(invalid("an escalation chain is a list of steps")),
    };
    let mut out = Vec::new();
    let mut last = 0i128;
    for st in list {
        let delay =
            s(st, "after").ok_or_else(|| incomplete("an escalation step has a delay `after`"))?;
        let us = ubos_expr::value::parse_duration(delay)?;
        if us < last {
            return Err(invalid("escalation steps are in the order of their delays"));
        }
        last = us;
        let action = s(st, "action").unwrap_or_default();
        if !ACTIONS.contains(&action) {
            return Err(invalid(
                "an escalation step notifies, reassigns or raises the priority",
            ));
        }
        let mut step = json!({"after": delay, "action": action});
        match action {
            "notify" => {
                let to = s(st, "to").filter(|t| !t.is_empty()).ok_or_else(|| {
                    incomplete("a notification names the principal or role notified (`to`)")
                })?;
                step["to"] = json!(to);
            }
            "reassign" => step["to"] = assignee_of(st.get("to"))?,
            _ => {
                let by = match st.get("by") {
                    None | Some(Value::Null) => 1,
                    Some(n) => n
                        .as_i64()
                        .filter(|n| *n > 0)
                        .ok_or_else(|| invalid("a priority is raised by a positive integer"))?,
                };
                step["by"] = json!(by);
            }
        }
        out.push(step);
    }
    Ok(out)
}

/// Check an assignee and return it in normal form: `{principal?, principals?, role?,
/// roles?, queue?}` with at least one member.
fn assignee_of(v: Option<&Value>) -> Result<Value, BpaError> {
    let m = v
        .and_then(Value::as_object)
        .ok_or_else(|| incomplete("an assignee is a principal, a role or a queue"))?;
    let mut out = Map::new();
    for (k, x) in m {
        match k.as_str() {
            "principal" | "role" | "queue" => match x {
                Value::Null => {}
                Value::String(t) if !t.is_empty() => {
                    out.insert(k.clone(), x.clone());
                }
                _ => return Err(invalid(format!("{k} is a text"))),
            },
            "principals" | "roles" => {
                let l = text_list(Some(x), k)?;
                if !l.is_empty() {
                    out.insert(k.clone(), json!(l));
                }
            }
            _ => return Err(invalid(format!("unknown assignee member {k}"))),
        }
    }
    if out.is_empty() {
        return Err(incomplete("an assignee is a principal, a role or a queue"));
    }
    Ok(Value::Object(out))
}

/// Check a subject reference and return it in normal form.
fn subject_of(v: &Value) -> Result<Value, BpaError> {
    let kind = s(v, "kind").unwrap_or_default();
    let id = s(v, "id").unwrap_or_default();
    if !names::matches("member-name", kind) || id.is_empty() {
        return Err(incomplete("a subject is {kind, id}"));
    }
    let mut out = json!({"kind": kind, "id": id});
    for k in ["branch", "class"] {
        if let Some(t) = s(v, k).filter(|t| !t.is_empty()) {
            out[k] = json!(t);
        }
    }
    Ok(out)
}

/// The branch of a task: the branch its subject names, `main` without one. The due rule
/// of the task reads the business calendars of this branch (STD-TXN-090, DSN-DVM-744).
fn branch_of(subject: &Value) -> &str {
    s(subject, "branch").unwrap_or(BRANCH)
}

/// The roles of a caller: `roles` and `role` of the principal context.
fn roles_of(input: &Value) -> Vec<String> {
    let mut r = texts(input.get("roles"));
    if let Some(x) = s(input, "role").filter(|x| !x.is_empty())
        && !r.iter().any(|y| y == x)
    {
        r.push(x.to_string());
    }
    r
}

/// How a principal is concerned by a task: `assigned` (named, or its owner), `queue`
/// (a member of its queue or a holder of one of its roles), or not at all. A task
/// assigned to one principal concerns no other.
fn source_of(
    task: &Value,
    queue: Option<&Value>,
    principal: &str,
    roles: &[String],
) -> Option<&'static str> {
    if s(task, "owner") == Some(principal) {
        return Some("assigned");
    }
    let a = &task["assignee"];
    if let Some(p) = s(a, "principal") {
        return (p == principal).then_some("assigned");
    }
    if texts(a.get("principals")).iter().any(|p| p == principal) {
        return Some("assigned");
    }
    let mut eligible = texts(a.get("roles"));
    eligible.extend(s(a, "role").map(str::to_string));
    if let Some(q) = queue {
        if texts(q.get("members")).iter().any(|p| p == principal) {
            return Some("queue");
        }
        eligible.extend(texts(q.get("roles")));
    }
    roles
        .iter()
        .any(|r| eligible.contains(r))
        .then_some("queue")
}

/// Whether a principal supervises a queue: named, or a holder of a named role.
fn supervises(queue: Option<&Value>, principal: &str, roles: &[String]) -> bool {
    let sup = texts(queue.and_then(|q| q.get("supervisors")));
    sup.iter().any(|x| x == principal || roles.contains(x))
}

/// A task as the operations return it: its body with `task_id` and `version`.
fn view(id: &str, head: &str, body: &Value) -> Value {
    let mut out = Map::new();
    out.insert("task_id".into(), json!(id));
    out.insert("version".into(), json!(head));
    for (k, v) in body.as_object().into_iter().flatten() {
        if !v.is_null() {
            out.insert(k.clone(), v.clone());
        }
    }
    Value::Object(out)
}

/// The order of an inbox: due time (tasks without one last), priority (highest first),
/// identifier.
fn inbox_key(t: &Value) -> (bool, String, i64, String) {
    (
        !present(t, "due_at"),
        s(t, "due_at").unwrap_or_default().to_string(),
        -t["priority"].as_i64().unwrap_or_default(),
        s(t, "task_id").unwrap_or_default().to_string(),
    )
}

/// The context of the caller of a task operation.
struct Caller {
    principal: String,
    roles: Vec<String>,
}

impl Engine {
    /// Declare the platform classes `Task` and `WorkQueue` in a VAE that lacks them. A
    /// class of the same name in another namespace is left alone and the task operations
    /// are refused in this VAE.
    pub fn ensure_work_classes(&mut self) -> Result<(), BpaError> {
        let mut missing = Vec::new();
        for decl in classes().as_array().cloned().unwrap_or_default() {
            let name = s(&decl, "name").unwrap_or_default().to_string();
            match self.registry.decl(&name) {
                Ok(c) if c["namespace"] == json!(NAMESPACE) => {}
                Ok(_) => {
                    return Err(incomplete(format!(
                        "a class {name} of another namespace exists; tasks are off in this VAE"
                    )));
                }
                Err(_) => missing.push(decl),
            }
        }
        if missing.is_empty() {
            return Ok(());
        }
        self.load_genesis(&Value::Array(missing), None).map(|_| ())
    }

    fn caller(&self, input: &Value) -> Caller {
        Caller {
            principal: s(input, "principal")
                .filter(|p| !p.is_empty())
                .unwrap_or(&self.principal)
                .to_string(),
            roles: roles_of(input),
        }
    }

    /// The head version and the body of an object of a class on `main`.
    pub(crate) fn work_object(
        &mut self,
        class: &str,
        id: &str,
    ) -> Result<Option<(String, Value)>, BpaError> {
        let o = match self.object_view(BRANCH, &json!({}), id) {
            Ok(o) => o.0,
            Err(e) if e.code == "IAM.NOT_FOUND" => return Ok(None),
            Err(e) => return Err(e),
        };
        if o.class != class {
            return Ok(None);
        }
        let v = Repo::new(self.store.as_mut(), &self.registry).version(&o.head)?;
        if v["tombstone"] == json!(true) {
            return Ok(None);
        }
        Ok(Some((o.head, v["body"].clone())))
    }

    /// The objects of a class on `main`: `(object, head version, body)` by identifier.
    fn work_objects(&mut self, class: &str) -> Result<Vec<(String, String, Value)>, BpaError> {
        let mut repo = Repo::new(self.store.as_mut(), &self.registry);
        let head = repo.ordinal(BRANCH, None)?;
        let mut out = Vec::new();
        for (id, o) in repo.objects_in(BRANCH, head, Some(class))? {
            if o.class != class {
                continue;
            }
            let v = repo.version(&o.head)?;
            if v["tombstone"] != json!(true) {
                out.push((id, o.head, v["body"].clone()));
            }
        }
        Ok(out)
    }

    fn task_of(&mut self, input: &Value) -> Result<(String, String, Value), BpaError> {
        self.ensure_work_classes()?;
        let id = s(input, "task_id").ok_or_else(|| incomplete("task_id"))?;
        let (head, body) = self
            .work_object(TASK_CLASS, id)?
            .ok_or_else(|| BpaError::new("IAM.NOT_FOUND", "unknown task"))?;
        // the version the caller saw (DSN-DVM-743)
        if let Some(base) = s(input, "base")
            && base != head
        {
            return Err(BpaError::with_details(
                "TXN.HEAD_MOVED",
                json!({"objects": [id]}),
            ));
        }
        Ok((id.to_string(), head, body))
    }

    fn queue_of(&mut self, task: &Value) -> Result<Option<Value>, BpaError> {
        match s(task, "queue") {
            Some(q) => Ok(self.work_object(QUEUE_CLASS, &queue_id(q))?.map(|x| x.1)),
            None => Ok(None),
        }
    }

    /// Commit changes of tasks and queues as the platform, under the caller's principal
    /// context, with the events of the operation as effects of its process.
    fn work_commit(
        &mut self,
        input: &Value,
        changes: Vec<Value>,
        message: &str,
        events: Vec<Value>,
    ) -> Result<Value, BpaError> {
        let mut process = match input.get("process") {
            Some(Value::Object(p)) => Value::Object(p.clone()),
            _ => json!({}),
        };
        if process.get("message").is_none() {
            process["message"] = json!(message);
        }
        let mut effects = process["effects"].as_array().cloned().unwrap_or_default();
        effects.extend(events);
        process["effects"] = Value::Array(effects);
        let mut commit = json!({"branch": BRANCH, "changes": changes, "process": process});
        for k in Self::PRINCIPAL_CONTEXT {
            if let Some(v) = input.get(k).filter(|v| !v.is_null()) {
                commit[k] = v.clone();
            }
        }
        self.system_commit(&commit)
    }

    /// The update of a task by the principal the kernel found eligible for it — the
    /// assignee who claims, the owner who releases or completes (finding O-9; PH-3 step
    /// 6b, DEC-124). The assignment is the grant: where the grants come from the policy
    /// set, the policies are not asked whether this principal may read and update the
    /// record of the task, which no policy could say per task. Only this one commit.
    #[allow(clippy::too_many_arguments)]
    fn task_worked(
        &mut self,
        input: &Value,
        id: &str,
        head: &str,
        body: &Value,
        set: Value,
        extra: Vec<Value>,
        event: (&str, Value),
    ) -> Result<Value, BpaError> {
        self.work_decided = true;
        let r = self.task_update(input, id, head, body, set, extra, event);
        self.work_decided = false;
        r
    }

    /// Commit an update of one task and set its timers; the task as returned.
    #[allow(clippy::too_many_arguments)]
    fn task_update(
        &mut self,
        input: &Value,
        id: &str,
        head: &str,
        body: &Value,
        set: Value,
        extra: Vec<Value>,
        event: (&str, Value),
    ) -> Result<Value, BpaError> {
        // a member cleared that the task does not have is no change
        let set: Value = set
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(k, v)| !v.is_null() || present(body, k))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect::<Map<String, Value>>()
            .into();
        let mut next = body.clone();
        for (k, v) in set.as_object().into_iter().flatten() {
            next[k] = v.clone();
        }
        let mut changes = vec![json!({"op": "update", "object_id": id, "base": head, "body": set})];
        changes.extend(extra);
        let mut payload = event.1;
        payload["task_type"] = next["task_type"].clone();
        payload["state"] = next["state"].clone();
        if present(&next, "subject") {
            payload["subject"] = next["subject"].clone();
        }
        let ev = json!({"type": event.0, "object_id": id, "payload": payload});
        let r = self.work_commit(input, changes, event.0, vec![ev])?;
        let (head, body) = self
            .work_object(TASK_CLASS, id)?
            .ok_or_else(|| BpaError::new("IAM.NOT_FOUND", "unknown task"))?;
        let mut out = view(id, &head, &body);
        out["cseq"] = r["cseq"].clone();
        Ok(out)
    }

    /// Write the timers of a task from its state outside a commit (the rebuild of the
    /// rows; a commit that writes a task writes them in its flush, `crate::timers`).
    fn set_timers(&mut self, id: &str, task: &Value) -> Result<(), BpaError> {
        self.store.put_work_timers(id, &timers_of(task)?)
    }

    /// Evaluate a due rule (FR-FLOW-081): `{expr, params?, params_types?}` or the
    /// expression itself. Returns the due instant and the rule with its evidence
    /// `{expr, params, value, versions}`. The calendars and the other reference data the
    /// rule names are read on `branch`: the branch of the task (STD-TXN-090, DSN-DVM-744;
    /// finding K11-4 of PH-2 step 7).
    pub(crate) fn due_of(
        &mut self,
        branch: &str,
        rule: &Value,
    ) -> Result<(String, Value), BpaError> {
        let expr = match rule {
            Value::String(e) => e.as_str(),
            _ => {
                s(rule, "expr").ok_or_else(|| incomplete("a due rule has an expression `expr`"))?
            }
        };
        let mut params = rule
            .get("params")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        let mut types = rule
            .get("params_types")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        for (k, v) in &params {
            if types.contains_key(k) {
                continue;
            }
            let t = match v {
                Value::String(t) if parse_date(t).is_ok() && t.len() == 10 => "date",
                Value::String(t) if parse_instant(t).is_ok() => "instant",
                Value::String(_) => "text",
                Value::Bool(_) => "boolean",
                Value::Number(n) if n.is_i64() || n.is_u64() => "integer",
                _ => {
                    return Err(invalid(format!(
                        "the type of the parameter {k} is not given"
                    )));
                }
            };
            types.insert(k.clone(), json!(t));
        }
        // the creation coordinates stay those of the first evaluation when the rule is
        // evaluated again
        if !params.contains_key("created") {
            params.insert("created".into(), json!(self.now[..10]));
        }
        if !params.contains_key("created_at") {
            params.insert("created_at".into(), json!(self.now));
        }
        types.insert("created".into(), json!("date"));
        types.insert("created_at".into(), json!("instant"));
        let input = json!({"expr": expr, "params": params, "params_types": types,
            "ctx": {"now": self.now, "branch": branch}});
        let reference = if ubos_expr::mentions_reference(expr) {
            Some(std::rc::Rc::new(
                self.reference_snapshot(branch, &json!({}), None)?.0,
            ))
        } else {
            None
        };
        let r = crate::money::scoped(&reference, || ubos_expr::eval_expr(&input, None))?;
        let value = r["value"].as_str().unwrap_or_default().to_string();
        let due_at = match s(&r, "type") {
            Some("date") => {
                let d = parse_date(&value)?
                    .succ_opt()
                    .ok_or_else(|| invalid("the due date is out of range"))?;
                format!("{}T00:00:00.000000Z", d.format("%Y-%m-%d"))
            }
            Some("instant") => value.clone(),
            _ => return Err(invalid("a due rule gives a date or an instant")),
        };
        parse_instant(&due_at)?;
        let versions: Vec<Value> = reference
            .map(|d| d.take_used())
            .unwrap_or_default()
            .into_iter()
            .map(|(o, v)| json!({"object_id": o, "version": v}))
            .collect();
        let mut evidence =
            json!({"expr": expr, "params": params, "value": value, "versions": versions});
        if let Some(t) = rule.get("params_types").filter(|t| t.is_object()) {
            evidence["params_types"] = t.clone();
        }
        Ok((due_at, evidence))
    }

    /// The number of active tasks per principal (assigned or owned), for the load rules.
    fn loads(&mut self) -> Result<BTreeMap<String, u64>, BpaError> {
        let mut out = BTreeMap::new();
        for (_, _, t) in self.work_objects(TASK_CLASS)? {
            if !matches!(s(&t, "state"), Some(OPEN | CLAIMED)) {
                continue;
            }
            if let Some(p) = s(&t, "owner").or_else(|| s(&t["assignee"], "principal")) {
                *out.entry(p.to_string()).or_default() += 1;
            }
        }
        Ok(out)
    }

    /// Apply the assignment rule of the queue an assignee names (FR-FLOW-052): the
    /// assignee with the member chosen, and the update of the queue's cursor, if any.
    fn assign(
        &mut self,
        mut assignee: Value,
        attributes: &Value,
        loads: Option<&BTreeMap<String, u64>>,
    ) -> Result<(Value, Option<Value>), BpaError> {
        let Some(name) = s(&assignee, "queue").map(str::to_string) else {
            return Ok((assignee, None));
        };
        let (head, q) = self
            .work_object(QUEUE_CLASS, &queue_id(&name))?
            .ok_or_else(|| BpaError::with_details("IAM.NOT_FOUND", json!({"queue": name})))?;
        if present(&assignee, "principal") {
            return Ok((assignee, None));
        }
        let members = texts(q.get("members"));
        let rule = s(&q, "assignment").unwrap_or("manual");
        if rule == "manual" || members.is_empty() {
            return Ok((assignee, None));
        }
        let least = |among: &[String], loads: &BTreeMap<String, u64>| {
            among
                .iter()
                .min_by_key(|m| loads.get(*m).copied().unwrap_or_default())
                .cloned()
        };
        let own;
        let loads = match loads {
            Some(l) => l,
            None if rule == "round_robin" => {
                own = BTreeMap::new();
                &own
            }
            None => {
                own = self.loads()?;
                &own
            }
        };
        let mut update = None;
        let chosen = match rule {
            "round_robin" => {
                let cursor = q["cursor"].as_u64().unwrap_or_default();
                update = Some(
                    json!({"op": "update", "object_id": queue_id(&name), "base": head,
                    "body": {"cursor": cursor + 1}}),
                );
                members
                    .get((cursor % members.len() as u64) as usize)
                    .cloned()
            }
            "least_loaded" => least(&members, loads),
            _ => {
                let attribute = s(&q, "attribute").unwrap_or("skill");
                let wanted = &attributes[attribute];
                let skilled: Vec<String> = members
                    .into_iter()
                    .filter(|m| {
                        !wanted.is_null()
                            && q["skills"][m.as_str()]
                                .as_array()
                                .is_some_and(|l| l.contains(wanted))
                    })
                    .collect();
                least(&skilled, loads)
            }
        };
        if let Some(p) = chosen {
            assignee["principal"] = json!(p);
        }
        Ok((assignee, update))
    }

    // ---- queues ----

    /// `queue_define {name, members?, roles?, supervisors?, assignment?, attribute?,
    /// skills?, due?, escalation?}` (FR-FLOW-052): create a work queue or replace its
    /// definition. `assignment` is `manual` (default), `round_robin`, `least_loaded` or
    /// `match`; `skills` maps a member to the attribute values it handles; `due` is the
    /// default due rule and `escalation` the default chain of the queue's tasks.
    pub fn queue_define(&mut self, i: &Value) -> Result<Value, BpaError> {
        self.ensure_work_classes()?;
        let name = s(i, "name").unwrap_or_default();
        if !names::matches("slug", name) {
            return Err(BpaError::new(
                "MODEL.INVALID_NAME",
                "a queue name is a slug",
            ));
        }
        let rule = s(i, "assignment").unwrap_or("manual");
        if !RULES.contains(&rule) {
            return Err(invalid("unknown assignment rule"));
        }
        let members = text_list(i.get("members"), "members")?;
        if rule != "manual" && members.is_empty() {
            return Err(incomplete(
                "an assignment rule assigns to the members of the queue",
            ));
        }
        let skills = match i.get("skills") {
            None | Some(Value::Null) => json!({}),
            Some(Value::Object(m)) => {
                for (k, v) in m {
                    if !members.contains(k) || !v.is_array() {
                        return Err(invalid("skills map a member to a list of values"));
                    }
                }
                Value::Object(m.clone())
            }
            Some(_) => return Err(invalid("skills map a member to a list of values")),
        };
        let due = match i.get("due").filter(|d| !d.is_null()) {
            Some(d) => {
                // the rule is checked by an evaluation now
                self.due_of(BRANCH, d)?;
                d.clone()
            }
            None => Value::Null,
        };
        let id = queue_id(name);
        let existing = self.work_object(QUEUE_CLASS, &id)?;
        let mut body = json!({"name": name, "members": members,
            "roles": text_list(i.get("roles"), "roles")?,
            "supervisors": text_list(i.get("supervisors"), "supervisors")?,
            "assignment": rule, "attribute": s(i, "attribute").unwrap_or("skill"),
            "skills": skills, "due": due, "escalation": chain_of(i.get("escalation"))?});
        let change = match &existing {
            Some((head, old)) => {
                body["cursor"] = json!(old["cursor"].as_u64().unwrap_or_default());
                json!({"op": "update", "object_id": id, "base": head, "body": body})
            }
            None => {
                body["cursor"] = json!(0);
                json!({"op": "create", "class": QUEUE_CLASS, "object_id": id,
                    "slug": format!("queue-{name}"), "body": body})
            }
        };
        let ev = json!({"type": "QueueDefined", "object_id": id, "payload": {"queue": name}});
        let r = self.work_commit(i, vec![change], "queue defined", vec![ev])?;
        let mut out = self.queue(&json!({"name": name}))?;
        out["cseq"] = r["cseq"].clone();
        Ok(out)
    }

    /// `queue {name}`: a work queue with the number of its active tasks.
    pub fn queue(&mut self, i: &Value) -> Result<Value, BpaError> {
        self.ensure_work_classes()?;
        let name = s(i, "name").unwrap_or_default();
        let id = queue_id(name);
        let (head, body) = self
            .work_object(QUEUE_CLASS, &id)?
            .ok_or_else(|| BpaError::with_details("IAM.NOT_FOUND", json!({"queue": name})))?;
        let active = self
            .work_objects(TASK_CLASS)?
            .iter()
            .filter(|(_, _, t)| {
                s(t, "queue") == Some(name) && matches!(s(t, "state"), Some(OPEN | CLAIMED))
            })
            .count();
        let mut out = body;
        out["queue_id"] = json!(id);
        out["version"] = json!(head);
        out["active"] = json!(active);
        Ok(out)
    }

    /// `queues {}`: the work queues by name.
    pub fn queues(&mut self, _i: &Value) -> Result<Value, BpaError> {
        self.ensure_work_classes()?;
        let mut list: Vec<Value> = self
            .work_objects(QUEUE_CLASS)?
            .into_iter()
            .map(|(id, head, mut b)| {
                b["queue_id"] = json!(id);
                b["version"] = json!(head);
                b
            })
            .collect();
        list.sort_by_key(|q| s(q, "name").unwrap_or_default().to_string());
        Ok(json!({"queues": list}))
    }

    // ---- tasks ----

    /// `task_create {task_type, assignee, subject?, title?, priority?, due_at? | due?,
    /// escalation?, attributes?, task_id?}` (FR-FLOW-051, -052, -081, -082): create a
    /// task. The assignee is a principal, a role or a queue; a queue assigns by its rule
    /// and gives its default due rule and escalation chain to a task that names none. The
    /// result is the task with `task_id` and `version`.
    pub fn task_create(&mut self, i: &Value) -> Result<Value, BpaError> {
        self.ensure_work_classes()?;
        let who = self.caller(i);
        let task_type = s(i, "task_type")
            .filter(|t| !t.is_empty())
            .ok_or_else(|| incomplete("a task has a type"))?;
        let id = match s(i, "task_id") {
            Some(id) if names::matches("uuid", id) => id.to_string(),
            Some(_) => return Err(invalid("task_id is a UUID")),
            None => {
                let n = self
                    .store
                    .meta("work_seq")?
                    .and_then(|v| v.as_u64())
                    .unwrap_or_default()
                    + 1;
                self.store.put_meta("work_seq", &json!(n))?;
                derived_id("task", &format!("{}:{n}", self.store.authority()))
            }
        };
        if self.object_view(BRANCH, &json!({}), &id).is_ok() {
            return Err(BpaError::with_details(
                "TXN.ALREADY_EXISTS",
                json!({"object_id": id}),
            ));
        }
        let attributes = match i.get("attributes") {
            None | Some(Value::Null) => json!({}),
            Some(a) if a.is_object() => a.clone(),
            Some(_) => return Err(invalid("attributes are a map")),
        };
        let (assignee, cursor) = self.assign(assignee_of(i.get("assignee"))?, &attributes, None)?;
        let queue = match s(&assignee, "queue") {
            Some(q) => self.work_object(QUEUE_CLASS, &queue_id(q))?.map(|x| x.1),
            None => None,
        };
        let mut body = json!({"task_type": task_type, "assignee": assignee, "state": OPEN,
            "priority": 0, "escalated": 0, "attributes": attributes,
            "created_at": self.now, "created_by": who.principal});
        if let Some(q) = s(&assignee, "queue") {
            body["queue"] = json!(q);
        }
        match i.get("priority") {
            None | Some(Value::Null) => {}
            Some(p) => {
                body["priority"] = json!(
                    p.as_i64()
                        .ok_or_else(|| invalid("priority is an integer"))?
                );
            }
        }
        if let Some(t) = s(i, "title") {
            body["title"] = json!(t);
        }
        let mut branch = BRANCH.to_string();
        if let Some(sub) = i.get("subject").filter(|v| !v.is_null()) {
            let mut sub = subject_of(sub)?;
            branch = branch_of(&sub).to_string();
            // an object of the VAE is read, so that the task carries its class
            if sub["kind"] == "object" {
                let o = self
                    .object_view(&branch, &json!({}), s(&sub, "id").unwrap_or_default())?
                    .0;
                sub["class"] = json!(o.class);
            }
            body["subject"] = sub;
        }
        // the due time: given, by the task's rule, or by the queue's
        let rule = i
            .get("due")
            .filter(|d| !d.is_null())
            .or_else(|| {
                queue
                    .as_ref()
                    .and_then(|q| q.get("due"))
                    .filter(|d| !d.is_null())
            })
            .cloned();
        match (s(i, "due_at"), rule) {
            (Some(at), _) => {
                parse_instant(at)?;
                body["due_at"] = json!(at);
            }
            (None, Some(rule)) => {
                let (at, evidence) = self.due_of(&branch, &rule)?;
                body["due_at"] = json!(at);
                body["due"] = evidence;
            }
            (None, None) => {}
        }
        let chain = match i.get("escalation").filter(|c| !c.is_null()) {
            Some(c) => chain_of(Some(c))?,
            None => queue
                .as_ref()
                .and_then(|q| q["escalation"].as_array().cloned())
                .unwrap_or_default(),
        };
        if !chain.is_empty() {
            if !present(&body, "due_at") {
                return Err(incomplete("an escalation chain needs a due time"));
            }
            body["escalation"] = json!(chain);
        }
        let mut changes = vec![json!({"op": "create", "class": TASK_CLASS, "object_id": id,
            "slug": format!("task-{id}"), "body": body})];
        changes.extend(cursor);
        let mut payload =
            json!({"task_type": task_type, "assignee": body["assignee"], "state": OPEN});
        for k in ["subject", "due_at", "queue"] {
            if present(&body, k) {
                payload[k] = body[k].clone();
            }
        }
        let ev = json!({"type": "TaskCreated", "object_id": id, "payload": payload});
        let r = self.work_commit(i, changes, "task created", vec![ev])?;
        let mut out = self.task(&json!({"task_id": id}))?;
        out["cseq"] = r["cseq"].clone();
        Ok(out)
    }

    /// `task {task_id}`: a task with `task_id` and `version`.
    pub fn task(&mut self, i: &Value) -> Result<Value, BpaError> {
        let (id, head, body) = self.task_of(&json!({"task_id": i["task_id"]}))?;
        Ok(view(&id, &head, &body))
    }

    /// The principal a task operation counts for: the caller, or with `on_behalf_of` the
    /// principal acted for, from whom the caller holds a delegation that covers the task
    /// (FR-FLOW-091); its roles are those of the directory.
    fn acting(&mut self, i: &Value, task: &Value) -> Result<(Caller, Option<String>), BpaError> {
        let who = self.caller(i);
        let Some(obo) = s(i, "on_behalf_of").filter(|o| !o.is_empty()) else {
            return Ok((who, None));
        };
        let usage = Usage {
            kind: "task".into(),
            task_type: s(task, "task_type").map(str::to_string),
            class: s(&task["subject"], "class").map(str::to_string),
            amount: None,
        };
        self.delegated(obo, &who.principal, &usage)?;
        let roles = self.directory_roles(obo)?;
        Ok((
            Caller {
                principal: obo.to_string(),
                roles,
            },
            Some(obo.to_string()),
        ))
    }

    /// `task_claim {task_id, base?, on_behalf_of?}` (FR-FLOW-053): the caller takes an
    /// open task it is eligible for and becomes its owner.
    pub fn task_claim(&mut self, i: &Value) -> Result<Value, BpaError> {
        let (id, head, task) = self.task_of(i)?;
        let actor = self.caller(i).principal;
        if s(&task, "state") != Some(OPEN) {
            return Err(BpaError::with_details(
                "FLOW.TRANSITION_NOT_ALLOWED",
                json!({"task_id": id, "state": task["state"], "transition": "claim", "owner": task.get("owner")}),
            ));
        }
        let (counted, obo) = self.acting(i, &task)?;
        let queue = self.queue_of(&task)?;
        if source_of(&task, queue.as_ref(), &counted.principal, &counted.roles).is_none() {
            return Err(denied("not_eligible", &counted.principal));
        }
        let set =
            json!({"state": CLAIMED, "owner": actor, "on_behalf_of": obo, "claimed_at": self.now});
        let payload = json!({"owner": actor, "on_behalf_of": obo});
        self.task_worked(i, &id, &head, &task, set, vec![], ("TaskClaimed", payload))
    }

    /// `task_release {task_id, base?}` (FR-FLOW-053): the owner, or a supervisor of the
    /// queue, gives a claimed task back; a task of a queue returns to the queue.
    pub fn task_release(&mut self, i: &Value) -> Result<Value, BpaError> {
        let (id, head, task) = self.task_of(i)?;
        let who = self.caller(i);
        if s(&task, "state") != Some(CLAIMED) {
            return Err(BpaError::with_details(
                "FLOW.TRANSITION_NOT_ALLOWED",
                json!({"task_id": id, "state": task["state"], "transition": "release"}),
            ));
        }
        let queue = self.queue_of(&task)?;
        if s(&task, "owner") != Some(who.principal.as_str())
            && !supervises(queue.as_ref(), &who.principal, &who.roles)
        {
            return Err(denied("not_owner", &who.principal));
        }
        let mut assignee = task["assignee"].clone();
        if present(&assignee, "queue")
            && let Some(m) = assignee.as_object_mut()
        {
            m.remove("principal");
        }
        let set = json!({"state": OPEN, "owner": null, "on_behalf_of": null, "claimed_at": null,
            "assignee": assignee});
        let payload = json!({"released_by": who.principal, "owner": task["owner"]});
        self.task_worked(i, &id, &head, &task, set, vec![], ("TaskReleased", payload))
    }

    /// `task_reassign {task_id, assignee, reason?, base?}` (FR-FLOW-053): a supervisor of
    /// the task's queue, or the principal who created the task, gives an active task to
    /// another assignee; a queue assigns by its rule, and a task given to a principal or a
    /// role stays under the supervision of its queue. A host asks for the permission
    /// `task.reassign` before it calls the operation.
    pub fn task_reassign(&mut self, i: &Value) -> Result<Value, BpaError> {
        let (id, head, task) = self.task_of(i)?;
        let who = self.caller(i);
        if !matches!(s(&task, "state"), Some(OPEN | CLAIMED)) {
            return Err(BpaError::with_details(
                "FLOW.TRANSITION_NOT_ALLOWED",
                json!({"task_id": id, "state": task["state"], "transition": "reassign"}),
            ));
        }
        let queue = self.queue_of(&task)?;
        if s(&task, "created_by") != Some(who.principal.as_str())
            && !supervises(queue.as_ref(), &who.principal, &who.roles)
        {
            return Err(denied("not_supervisor", &who.principal));
        }
        let (assignee, cursor) =
            self.assign(assignee_of(i.get("assignee"))?, &task["attributes"], None)?;
        let set = json!({"state": OPEN, "owner": null, "on_behalf_of": null, "claimed_at": null,
            "queue": assignee.get("queue").or(task.get("queue")), "assignee": assignee});
        let payload = json!({"from": task["assignee"], "to": assignee, "owner": task["owner"],
            "by": who.principal, "reason": s(i, "reason")});
        self.task_update(
            i,
            &id,
            &head,
            &task,
            set,
            cursor.into_iter().collect(),
            ("TaskReassigned", payload),
        )
    }

    /// `task_complete {task_id, outcome, data?, on_behalf_of?, base?}` (FR-FLOW-051): the
    /// owner completes a claimed task with an outcome; a principal eligible for an open
    /// task completes it without a claim. The task records whether it met its due time.
    pub fn task_complete(&mut self, i: &Value) -> Result<Value, BpaError> {
        let (id, head, task) = self.task_of(i)?;
        let actor = self.caller(i).principal;
        // the task of a pending change ends with the decision on the pending change
        // (`approve`), which checks eligibility and separation of duties (STD-LGS-041, -042)
        if s(&task, "task_type") == Some(crate::approvals::TASK_TYPE)
            && s(&task["subject"], "kind") == Some(crate::approvals::SUBJECT_KIND)
        {
            return Err(denied("decided_by_approval", &actor));
        }
        let outcome = s(i, "outcome")
            .filter(|o| !o.is_empty())
            .ok_or_else(|| incomplete("a completed task has an outcome"))?;
        let (counted, obo) = self.acting(i, &task)?;
        match s(&task, "state") {
            Some(CLAIMED) => {
                // the owner, or a delegate of the owner or of the principal it acted for
                let owners = [s(&task, "owner"), s(&task, "on_behalf_of")];
                if !owners.contains(&Some(counted.principal.as_str())) {
                    return Err(denied("not_owner", &counted.principal));
                }
            }
            Some(OPEN) => {
                let queue = self.queue_of(&task)?;
                if source_of(&task, queue.as_ref(), &counted.principal, &counted.roles).is_none() {
                    return Err(denied("not_eligible", &counted.principal));
                }
            }
            _ => {
                return Err(BpaError::with_details(
                    "FLOW.TRANSITION_NOT_ALLOWED",
                    json!({"task_id": id, "state": task["state"], "transition": "complete"}),
                ));
            }
        }
        let mut set = json!({"state": COMPLETED, "outcome": outcome, "ended_at": self.now,
            "ended_by": actor, "owner": actor});
        if let Some(o) = obo.as_deref().or_else(|| {
            // a task claimed for a principal stays recorded for it
            s(&task, "on_behalf_of").filter(|_| s(&task, "owner") == Some(actor.as_str()))
        }) {
            set["on_behalf_of"] = json!(o);
        }
        if let Some(d) = i.get("data").filter(|d| !d.is_null()) {
            set["data"] = d.clone();
        }
        if let Some(due) = s(&task, "due_at") {
            set["on_time"] = json!(self.now.as_str() <= due);
        }
        let payload = json!({"outcome": outcome, "by": actor, "on_behalf_of": set.get("on_behalf_of"),
            "on_time": set.get("on_time")});
        // the task of a waiting workflow step (PH-2 step 6d): the step is checked before
        // the task changes and completed after it, as the principal who is counted
        let step = self.workflow_task_step(&task, &counted.principal, i.get("data"))?;
        let done = self.task_worked(
            i,
            &id,
            &head,
            &task,
            set,
            vec![],
            ("TaskCompleted", payload),
        )?;
        if let Some(step) = step {
            self.complete_task(&step)?;
        }
        Ok(done)
    }

    /// `task_cancel {task_id, reason?, base?}`: the principal who created an active task,
    /// or a supervisor of its queue, cancels it.
    pub fn task_cancel(&mut self, i: &Value) -> Result<Value, BpaError> {
        let (_, _, task) = self.task_of(i)?;
        let who = self.caller(i);
        let queue = self.queue_of(&task)?;
        if s(&task, "created_by") != Some(who.principal.as_str())
            && !supervises(queue.as_ref(), &who.principal, &who.roles)
        {
            return Err(denied("not_supervisor", &who.principal));
        }
        self.task_close(i, CANCELLED, s(i, "reason"))
    }

    /// End an active task as the platform: `completed` or `cancelled` with an outcome.
    /// The layer that created a task for its subject ends it this way when the subject is
    /// decided (the approval engine for the tasks of a pending change); the input carries
    /// `task_id` and the principal context of the operation that decided.
    pub fn task_close(
        &mut self,
        i: &Value,
        state: &str,
        outcome: Option<&str>,
    ) -> Result<Value, BpaError> {
        let (id, head, task) = self.task_of(i)?;
        if !matches!(state, COMPLETED | CANCELLED) {
            return Err(invalid("a task ends completed or cancelled"));
        }
        if !matches!(s(&task, "state"), Some(OPEN | CLAIMED)) {
            return Err(BpaError::with_details(
                "FLOW.TRANSITION_NOT_ALLOWED",
                json!({"task_id": id, "state": task["state"],
                    "transition": if state == COMPLETED { "complete" } else { "cancel" }}),
            ));
        }
        let who = self.caller(i).principal;
        let mut set =
            json!({"state": state, "outcome": outcome, "ended_at": self.now, "ended_by": who});
        if let (COMPLETED, Some(due)) = (state, s(&task, "due_at")) {
            set["on_time"] = json!(self.now.as_str() <= due);
        }
        let event = if state == COMPLETED {
            "TaskCompleted"
        } else {
            "TaskCancelled"
        };
        let payload = json!({"outcome": outcome, "by": who});
        self.task_update(i, &id, &head, &task, set, vec![], (event, payload))
    }

    /// The tasks of a subject `(kind, id)`, in the order of an inbox.
    pub fn tasks_of(&mut self, kind: &str, id: &str) -> Result<Vec<Value>, BpaError> {
        let r = self.tasks(&json!({"subject": {"kind": kind, "id": id}}))?;
        Ok(r["tasks"].as_array().cloned().unwrap_or_default())
    }

    /// `tasks {state?, queue?, task_type?, subject?, owner?, overdue?, limit?}`: the tasks
    /// that match every filter given, in the order of an inbox (due time, priority), with
    /// `total`, the number before the limit.
    pub fn tasks(&mut self, i: &Value) -> Result<Value, BpaError> {
        self.ensure_work_classes()?;
        let subject = i.get("subject").filter(|v| !v.is_null());
        let mut list: Vec<Value> = self
            .work_objects(TASK_CLASS)?
            .into_iter()
            .filter(|(_, _, t)| {
                ["state", "queue", "task_type", "owner"]
                    .iter()
                    .all(|k| s(i, k).is_none_or(|x| s(t, k) == Some(x)))
                    && subject.is_none_or(|x| {
                        t["subject"]["kind"] == x["kind"] && t["subject"]["id"] == x["id"]
                    })
                    && i.get("overdue")
                        .and_then(Value::as_bool)
                        .is_none_or(|o| (t["overdue"] == json!(true)) == o)
            })
            .map(|(id, head, t)| view(&id, &head, &t))
            .collect();
        list.sort_by_key(inbox_key);
        let total = list.len();
        if let Some(n) = i.get("limit").and_then(Value::as_u64) {
            list.truncate(n as usize);
        }
        Ok(json!({"tasks": list, "total": total}))
    }

    /// `inbox {limit?}` (FR-FLOW-054, DSN-DVM-743): the active tasks that concern the
    /// caller, each with its `source` (`assigned`: named or owned; `queue`: through a
    /// queue or a role), ordered by due time and priority, with the counts per source and
    /// of the overdue ones.
    pub fn inbox(&mut self, i: &Value) -> Result<Value, BpaError> {
        self.ensure_work_classes()?;
        let who = self.caller(i);
        let queues: BTreeMap<String, Value> = self
            .work_objects(QUEUE_CLASS)?
            .into_iter()
            .map(|(_, _, q)| (s(&q, "name").unwrap_or_default().to_string(), q))
            .collect();
        let mut items = Vec::new();
        for (id, head, t) in self.work_objects(TASK_CLASS)? {
            if !matches!(s(&t, "state"), Some(OPEN | CLAIMED)) {
                continue;
            }
            // a claimed task concerns its owner only
            if s(&t, "state") == Some(CLAIMED) && s(&t, "owner") != Some(who.principal.as_str()) {
                continue;
            }
            let queue = s(&t, "queue").and_then(|q| queues.get(q));
            if let Some(source) = source_of(&t, queue, &who.principal, &who.roles) {
                let mut v = view(&id, &head, &t);
                v["source"] = json!(source);
                items.push(v);
            }
        }
        items.sort_by_key(inbox_key);
        let count = |f: &dyn Fn(&Value) -> bool| items.iter().filter(|t| f(t)).count();
        let counts = json!({"total": items.len(),
            "assigned": count(&|t| t["source"] == "assigned"),
            "queue": count(&|t| t["source"] == "queue"),
            "overdue": count(&|t| t["overdue"] == json!(true))});
        if let Some(n) = i.get("limit").and_then(Value::as_u64) {
            items.truncate(n as usize);
        }
        Ok(json!({"principal": who.principal, "items": items, "counts": counts}))
    }

    /// `task_history {task_id}` (FR-FLOW-053): the changes of a task in commit order, as
    /// the change history of its object gives them.
    pub fn task_history(&mut self, i: &Value) -> Result<Value, BpaError> {
        let (id, _, _) = self.task_of(&json!({"task_id": i["task_id"]}))?;
        self.changes(&json!({"branch": BRANCH, "object_id": id}))
    }

    // ---- due dates, escalation and reporting ----

    /// `due_date {due, branch?}` (FR-FLOW-081): evaluate a due rule at the clock without
    /// creating a task: `{due_at, due}` with the evidence of the evaluation. The rule
    /// reads the calendars of `branch` (`main` when absent).
    pub fn due_date(&mut self, i: &Value) -> Result<Value, BpaError> {
        let rule = i
            .get("due")
            .filter(|d| !d.is_null())
            .ok_or_else(|| incomplete("a due rule"))?;
        let (due_at, evidence) = self.due_of(s(i, "branch").unwrap_or(BRANCH), rule)?;
        Ok(json!({"due_at": due_at, "due": evidence}))
    }

    /// `recompute_due {task_id?}` (DSN-DVM-751): evaluate again the due rules of the
    /// active tasks (of one task) that are not overdue, for example after a calendar
    /// changed; a task whose due time moved is updated and its timers follow. Returns the
    /// tasks moved: `{task_id, from, to}` each. Every rule reads the calendars of the
    /// branch of its task (finding K11-4).
    pub fn recompute_due(&mut self, i: &Value) -> Result<Value, BpaError> {
        self.recompute_due_on(i, None)
    }

    /// [`Engine::recompute_due`] for the tasks of one branch (of every branch when
    /// `None`): the commit of a calendar on a branch moves the tasks of that branch.
    pub(crate) fn recompute_due_on(
        &mut self,
        i: &Value,
        only: Option<&str>,
    ) -> Result<Value, BpaError> {
        self.ensure_work_classes()?;
        let mut moved = Vec::new();
        for (id, head, t) in self.work_objects(TASK_CLASS)? {
            let branch = branch_of(&t["subject"]).to_string();
            if only.is_some_and(|b| b != branch) {
                continue;
            }
            if s(i, "task_id").is_some_and(|x| x != id)
                || !matches!(s(&t, "state"), Some(OPEN | CLAIMED))
                || t["overdue"] == json!(true)
                || !present(&t, "due")
            {
                continue;
            }
            let (at, evidence) = match self.due_of(&branch, &t["due"]) {
                Ok(x) => x,
                // the branch of the task is gone, or is no longer active: its due time
                // stays (a task on `main` reports the failure of its rule as before)
                Err(e) if branch != BRANCH && !e.code.starts_with("NOD.") => continue,
                Err(e) => return Err(e),
            };
            if s(&t, "due_at") == Some(at.as_str()) {
                continue;
            }
            let set = json!({"due_at": at, "due": evidence});
            let payload = json!({"from": t["due_at"], "to": at});
            self.task_update(i, &id, &head, &t, set, vec![], ("TaskDueChanged", payload))?;
            moved.push(json!({"task_id": id, "from": t["due_at"], "to": at}));
        }
        Ok(json!({"moved": moved}))
    }

    /// `escalate {limit?}` (FR-FLOW-082; DSN-DVM-744; DSN-NOD-227, -231): apply the work
    /// timers due at the clock, earliest first. Step 0 marks the task overdue; step `n`
    /// applies the `n`-th step of its escalation chain: a notification (the event
    /// `TaskEscalated` names who is notified), a reassignment or a higher priority. Each
    /// step is one commit of the platform and is applied once: the number of the last
    /// step applied is part of the task. Returns `{applied: [{task_id, step, action,
    /// due_at}], more}`; `more` says that timers are still due.
    pub fn escalate(&mut self, i: &Value) -> Result<Value, BpaError> {
        self.ensure_work_classes()?;
        let limit = i.get("limit").and_then(Value::as_u64).unwrap_or(1000) as usize;
        let now = self.now.clone();
        let due = self.store.due_work_timers(&now, limit + 1)?;
        let more = due.len() > limit;
        // the platform acts under the engine's principal, in a scheduled process
        let ctx = json!({"process": {"kind": "schedule", "trigger": {"type": "schedule"}}});
        let mut applied = Vec::new();
        for timer in due.into_iter().take(limit) {
            if let Some(a) = self.escalate_timer(&ctx, &timer)? {
                applied.push(a);
            }
        }
        Ok(json!({"applied": applied, "more": more}))
    }

    /// Apply one work timer of a task that is due (a step of [`Engine::escalate`]): the
    /// step applied, or nothing for a timer the task has left behind (it is dropped). A
    /// timer of another work item (a workflow instance) is left alone.
    pub(crate) fn escalate_timer(
        &mut self,
        ctx: &Value,
        timer: &Value,
    ) -> Result<Option<Value>, BpaError> {
        if s(timer, "branch").is_some_and(|b| b != BRANCH) {
            return Ok(None);
        }
        let id = s(timer, "target").unwrap_or_default().to_string();
        let step = timer["step"].as_u64().unwrap_or_default();
        let drop_timer = |e: &mut Engine| {
            e.store
                .remove_work_timer(&id, u32::try_from(step).unwrap_or(u32::MAX))
        };
        let Some((head, task)) = self.work_object(TASK_CLASS, &id)? else {
            if self
                .work_object(crate::workflows::INSTANCE_CLASS, &id)?
                .is_none()
                && !self
                    .object_view(BRANCH, &json!({}), &id)
                    .is_ok_and(|(o, ..)| crate::sagas::is_saga(&self.registry, &o.class))
            {
                drop_timer(self)?;
            }
            return Ok(None);
        };
        let done = task["escalated"].as_u64().unwrap_or_default();
        let stale = !matches!(s(&task, "state"), Some(OPEN | CLAIMED))
            || (step == 0 && task["overdue"] == json!(true))
            || (step > 0 && step <= done);
        if stale {
            drop_timer(self)?;
            return Ok(None);
        }
        let at = timer["due_at"].clone();
        if step == 0 {
            let payload = json!({"due_at": task["due_at"], "assignee": task["assignee"],
                "owner": task.get("owner")});
            let set = json!({"overdue": true});
            self.task_update(
                ctx,
                &id,
                &head,
                &task,
                set,
                vec![],
                ("TaskOverdue", payload),
            )?;
            return Ok(Some(
                json!({"task_id": id, "step": 0, "action": "overdue", "due_at": at}),
            ));
        }
        let Some(st) = task["escalation"].get(step as usize - 1).cloned() else {
            drop_timer(self)?;
            return Ok(None);
        };
        let action = s(&st, "action").unwrap_or_default().to_string();
        let mut set = json!({"escalated": step, "overdue": true});
        let mut payload = json!({"step": step, "action": action, "after": st["after"],
            "due_at": task["due_at"]});
        let mut extra = Vec::new();
        match action.as_str() {
            "reassign" => {
                let (assignee, cursor) =
                    self.assign(st["to"].clone(), &task["attributes"], None)?;
                payload["from"] = task["assignee"].clone();
                payload["to"] = assignee.clone();
                set["state"] = json!(OPEN);
                set["owner"] = Value::Null;
                set["on_behalf_of"] = Value::Null;
                set["claimed_at"] = Value::Null;
                if let Some(q) = assignee.get("queue") {
                    set["queue"] = q.clone();
                }
                set["assignee"] = assignee;
                extra.extend(cursor);
            }
            "raise_priority" => {
                let p =
                    task["priority"].as_i64().unwrap_or_default() + st["by"].as_i64().unwrap_or(1);
                set["priority"] = json!(p);
                payload["priority"] = json!(p);
            }
            _ => {
                payload["to"] = st["to"].clone();
                payload["assignee"] = task["assignee"].clone();
                payload["owner"] = task.get("owner").cloned().unwrap_or(Value::Null);
            }
        }
        self.task_update(
            ctx,
            &id,
            &head,
            &task,
            set,
            extra,
            ("TaskEscalated", payload),
        )?;
        Ok(Some(
            json!({"task_id": id, "step": step, "action": action, "due_at": at}),
        ))
    }

    /// `rebuild_work_timers {}`: set the timers of every task from its state (the rows are
    /// a hint beside the objects; a store that lost them is repaired here). Returns the
    /// number of active tasks with a due time.
    pub fn rebuild_work_timers(&mut self, _i: &Value) -> Result<Value, BpaError> {
        self.ensure_work_classes()?;
        let mut n = 0;
        for (id, _, t) in self.work_objects(TASK_CLASS)? {
            self.set_timers(&id, &t)?;
            if matches!(s(&t, "state"), Some(OPEN | CLAIMED)) && present(&t, "due_at") {
                n += 1;
            }
        }
        Ok(json!({"tasks": n}))
    }

    /// `sla_report {from?, to?}` (FR-FLOW-083): the attainment of due times per task type,
    /// queue and period (the month of the due time), over the tasks with a due time in
    /// `[from, to)`. A row counts the tasks `due`, those `completed` and of them
    /// `on_time` and `late`, the `cancelled`, the `open` ones and of them `overdue`;
    /// `on_time_percent` is the share of the decided tasks (completed, or open and
    /// overdue) that met their due time, with two decimals, or null without one.
    pub fn sla_report(&mut self, i: &Value) -> Result<Value, BpaError> {
        self.ensure_work_classes()?;
        for k in ["from", "to"] {
            if let Some(t) = s(i, k) {
                parse_instant(t)?;
            }
        }
        let mut rows: BTreeMap<(String, String, String), [u64; 6]> = BTreeMap::new();
        let now = self.now.clone();
        for (_, _, t) in self.work_objects(TASK_CLASS)? {
            let Some(due) = s(&t, "due_at") else { continue };
            if s(i, "from").is_some_and(|f| due < f) || s(i, "to").is_some_and(|x| due >= x) {
                continue;
            }
            let key = (
                s(&t, "task_type").unwrap_or_default().to_string(),
                s(&t, "queue").unwrap_or_default().to_string(),
                due[..7].to_string(),
            );
            let r = rows.entry(key).or_default();
            r[0] += 1;
            match s(&t, "state") {
                Some(COMPLETED) => {
                    r[1] += 1;
                    if t["on_time"] == json!(true) {
                        r[2] += 1;
                    } else {
                        r[3] += 1;
                    }
                }
                Some(CANCELLED) => r[4] += 1,
                _ => {
                    if t["overdue"] == json!(true) || now.as_str() > due {
                        r[5] += 1;
                    }
                }
            }
        }
        let list: Vec<Value> = rows
            .into_iter()
            .map(|((task_type, queue, period), r)| {
                let decided = r[1] + r[5];
                let percent = (decided > 0).then(|| {
                    let bp = (r[2] * 20_000 + decided) / (2 * decided);
                    format!("{}.{:02}", bp / 100, bp % 100)
                });
                json!({"task_type": task_type, "queue": if queue.is_empty() { Value::Null } else { json!(queue) },
                    "period": period, "due": r[0], "completed": r[1], "on_time": r[2], "late": r[3],
                    "cancelled": r[4], "open": r[0] - r[1] - r[4], "overdue": r[5],
                    "on_time_percent": percent})
            })
            .collect();
        Ok(json!({"rows": list, "at": now}))
    }
}

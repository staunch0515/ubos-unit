//! The event platform of a VAE (PH-1 step 15b, DEC-076; DSN-NOD-203, -204, -209;
//! FR-EVT-021…-024, -051, -052).
//!
//! * The platform class `Subscription` (namespace `ubos.platform`, outside BPA 1.0), which
//!   the node declares in every VAE it opens: a Definition object with a name, the event
//!   types it listens to (`["*"]` for all), an optional selector (a JSON pattern that the
//!   event `{type, object_id, branch, payload}` must contain), the branch scope (`["main"]`
//!   by default; `prefix/*` patterns), the handler (`{kind: "port", port, target?, params?}`
//!   or `{kind: "logic", asset, function, args?}`; PH-1), the service principal it runs as,
//!   the retry policy (FR-EVT-051) and an owner.
//! * The listener registry: the subscriptions an event on a branch reaches are the enabled
//!   `Subscription` objects of that branch's state whose scope includes the branch, so a
//!   subscription committed on a draft does not fire for `main` events (FR-EVT-023), and one
//!   scoped to `main` does not fire on a work branch (DSN-NOD-203 acceptance 1).
//! * Dispatch: the releaser enqueues one delivery job per subscription and event (dedupe key
//!   `<subscription>:<event>`) before it acknowledges the outbox, so a crash between them
//!   repeats the enqueue, never loses it.
//! * Delivery: the handler runs as one process of the subscription's service principal with
//!   the process identifier derived from `(subscription, event)` (DSN-NOD-204); a delivery
//!   whose process already committed is done without running again, so a handler that
//!   crashed after its commit and before the acknowledgement commits once.
//!
//! Parameters of a handler may refer to the event: a string `$event.<path>` is replaced by
//! that member of the event (`$event.object_id`, `$event.payload.amount`, …).

use serde_json::{Map, Value, json};
use ubos_dvm::host::Vae;
use ubos_dvm::types::{BpaError, content_id};
use ubos_dvm::vectors::subset;

/// The namespace of the platform classes.
pub const NAMESPACE: &str = "ubos.platform";

fn system_class(name: &str) -> Value {
    crate::genesis::system()
        .class(name)
        .unwrap_or_else(|| json!({"name": name}))
}

/// The declaration of `Subscription` (from the embedded `system` Buk).
pub fn subscription_class() -> Value {
    system_class("Subscription")
}

/// The declaration of `Job` (FR-EVT-031): a System-kind object per job, written by the
/// platform only (`system_commit`); the lease and its fencing token live in the `job`
/// table (DEC-076).
pub fn job_class() -> Value {
    system_class("Job")
}

/// The schedule class of the platform scheduler of PH-1 (FR-EVT-041, DSN-NOD-224), retired
/// in PH-3 part 7b (DEC-126 item 2): the node drives the schedules of the standard — the
/// genesis class `Schedule` (STD-TXN-095) — and nothing else. The class stays declared by
/// the genesis Buk `system` as released, so that a VAE made before reads its objects; they
/// are not evaluated, and [`schedule_list`] counts them as `retired`.
pub const RETIRED_SCHEDULE_CLASS: &str = "PlatformSchedule";

/// Declare the platform classes of the `system` Buk in a VAE that lacks them, without
/// recording the Buk (VAEs not provisioned by the node: the memory preset, suites); an
/// existing class of the same name in another namespace is left alone and reported. A
/// provisioned VAE installs the Buk itself (`genesis::install`).
pub fn ensure(vae: &mut Vae) -> Result<(), BpaError> {
    let mut missing = Vec::new();
    let system = crate::genesis::system();
    for decl in system.manifest["classes"]
        .as_array()
        .cloned()
        .unwrap_or_default()
    {
        let name = decl["name"].as_str().unwrap_or_default().to_string();
        match vae.engine_mut().registry.decl(&name) {
            Ok(c) if c["namespace"] == json!(NAMESPACE) => {}
            Ok(_) => {
                return Err(BpaError::new(
                    "MODEL.DECLARATION_INCOMPLETE",
                    format!(
                        "a class {name} of another namespace exists; the event platform is off in this VAE"
                    ),
                ));
            }
            Err(_) => missing.push(decl),
        }
    }
    if missing.is_empty() {
        return Ok(());
    }
    vae.call("load_genesis", &json!({"classes": missing}))
        .map(|_| ())
}

/// Whether a branch is in a scope (`name` or `prefix/*`; `["main"]` when absent).
pub fn in_scope(scope: &Value, branch: &str) -> bool {
    let list: Vec<&str> = match scope.as_array() {
        Some(a) => a.iter().filter_map(Value::as_str).collect(),
        None => vec!["main"],
    };
    list.iter().any(|p| match p.strip_suffix('*') {
        Some(prefix) => branch.starts_with(prefix),
        None => *p == branch,
    })
}

/// The event as a handler and a selector see it.
///
/// An event released by a replayed delivery carries `replay: true` (FR-EVT-073; PH-2 step
/// 6e): its deliveries are replayed deliveries too.
pub fn event_view(e: &Value) -> Value {
    let mut v = json!({"event_id": e["effect_id"], "type": e["type"], "branch": e["branch"], "cseq": e.get("cseq").cloned().unwrap_or(Value::Null),
        "object_id": e.get("object_id").cloned().unwrap_or(Value::Null), "payload": e.get("payload").cloned().unwrap_or_else(|| json!({}))});
    if e.get("replay") == Some(&json!(true)) {
        v["replay"] = json!(true);
    }
    v
}

/// The subscriptions of a branch's state: `{object_id, body}` each.
pub fn subscriptions(vae: &mut Vae, branch: &str) -> Result<Vec<Value>, BpaError> {
    let ids = match vae.call(
        "list_objects",
        &json!({"class": "Subscription", "branch": branch}),
    ) {
        Ok(v) => v["objects"].as_array().cloned().unwrap_or_default(),
        Err(e)
            if e.code == "MODEL.UNKNOWN_TYPE"
                || e.code == "VER.INVALID_BRANCH_NAME"
                || e.code == "IAM.NOT_FOUND" =>
        {
            return Ok(Vec::new());
        }
        Err(e) => return Err(e),
    };
    let mut out = Vec::new();
    for id in ids {
        let oid = id.as_str().unwrap_or_default();
        let r = vae.call("read", &json!({"branch": branch, "object_id": oid}))?;
        out.push(json!({"object_id": oid, "slug": r["slug"], "body": r["body"]}));
    }
    Ok(out)
}

/// Whether a subscription listens to an event on `branch` (FR-EVT-021, -023).
pub fn listens(sub: &Value, event: &Value, branch: &str) -> bool {
    let b = &sub["body"];
    if b["enabled"] == json!(false) || !in_scope(&b["branches"], branch) {
        return false;
    }
    let ty = event["type"].as_str().unwrap_or_default();
    let typed = b["event_types"]
        .as_array()
        .is_some_and(|a| a.iter().any(|t| t == "*" || t == ty));
    typed
        && b.get("selector")
            .filter(|x| !x.is_null())
            .is_none_or(|sel| subset(sel, &event_view(event)))
}

/// The listener registry's answers (FR-EVT-022): the subscriptions of a branch that listen
/// to `type_` (all when `None`), or whose handler or name contains `handler`.
pub fn listeners(
    vae: &mut Vae,
    branch: &str,
    type_: Option<&str>,
    handler: Option<&str>,
) -> Result<Vec<Value>, BpaError> {
    let mut out = Vec::new();
    for s in subscriptions(vae, branch)? {
        let b = &s["body"];
        if let Some(t) = type_ {
            let ev = json!({"effect_id": "", "type": t, "branch": branch});
            let sel_free = {
                let mut x = s.clone();
                x["body"]["selector"] = Value::Null;
                x
            };
            if !listens(&sel_free, &ev, branch) {
                continue;
            }
        }
        if let Some(h) = handler {
            let text = format!(
                "{} {}",
                b["name"].as_str().unwrap_or_default(),
                b["handler"]
            );
            if !text.contains(h) {
                continue;
            }
        }
        out.push(json!({"subscription": s["object_id"], "name": b["name"], "event_types": b["event_types"],
            "branches": b.get("branches").cloned().filter(|x| !x.is_null()).unwrap_or_else(|| json!(["main"])),
            "selector": b.get("selector").cloned().unwrap_or(Value::Null), "handler": b["handler"],
            "run_as": b["run_as"], "owner": b.get("owner").cloned().unwrap_or(Value::Null),
            "enabled": b["enabled"] != json!(false)}));
    }
    Ok(out)
}

/// A UUID derived from a key (job and process identifiers).
fn derived_uuid(domain: &str, key: &str) -> Result<String, BpaError> {
    let h = content_id("ubos.chunk.v1", &json!({domain: key}))?;
    let hex: String = h.trim_start_matches("sha256:").chars().take(32).collect();
    Ok(format!(
        "{}-{}-8{}-8{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[13..16],
        &hex[17..20],
        &hex[20..32]
    ))
}

/// The job objects' state of a table state.
pub fn object_state(table_state: &str) -> &'static str {
    match table_state {
        "done" => "succeeded",
        "dead" => "dead",
        "cancelled" => "cancelled",
        "running" => "running",
        _ => "pending",
    }
}

/// Create the `Job` objects of job specifications (`{job_id, kind, queue?, priority?,
/// payload, max_attempts?, dedupe_key?, delay_ms?}`) in one platform commit, skipping those
/// that exist, then enqueue their rows (FR-EVT-031). Returns how many were new.
pub fn create_jobs(vae: &mut Vae, specs: &[Value]) -> Result<usize, BpaError> {
    let mut changes = Vec::new();
    let mut new = Vec::new();
    for sp in specs {
        let id = sp["job_id"].as_str().unwrap_or_default().to_string();
        match vae.call("read", &json!({"branch": "main", "object_id": id})) {
            Ok(_) => continue,
            Err(e) if e.code == "IAM.NOT_FOUND" => {}
            Err(e) => return Err(e),
        }
        changes.push(json!({"op": "create", "class": "Job", "object_id": id, "slug": format!("job-{id}"),
            "body": {"job_type": sp["kind"], "queue": sp.get("queue").cloned().unwrap_or_else(|| json!("default")),
                "payload": sp["payload"], "state": "pending", "attempts": 0,
                "max_attempts": sp.get("max_attempts").cloned().unwrap_or_else(|| json!(3)),
                "priority": sp.get("priority").cloned().unwrap_or_else(|| json!(0)),
                "dedupe_key": sp.get("dedupe_key").cloned().unwrap_or(Value::Null)}}));
        new.push(sp.clone());
    }
    if !changes.is_empty() {
        vae.call(
            "system_commit",
            &json!({"branch": "main", "changes": changes, "process": {"kind": "job", "message": "jobs enqueued"}}),
        )?;
    }
    // rows of every spec: a crash between the commit and the rows is repaired here on the
    // next release round, or by the sweeper
    for sp in specs {
        vae.services().jobs.enqueue(sp)?;
    }
    Ok(new.len())
}

/// The task type and subject kind of the task of a dead job (STD-TXN-093 since 1.0-rc12,
/// finding K11-8): a job that is dead after its attempts is presented to the operators as
/// a suspended workflow instance is, by a task for the role `operations`.
pub const JOB_DEAD_TASK_KIND: &str = "job_dead";

/// Commit a job object's new state (`set` merged into its body), and keep the task of a
/// dead job with it ([`job_dead_task`]).
pub fn job_state(vae: &mut Vae, job_id: &str, set: &Value) -> Result<(), BpaError> {
    vae.call(
        "system_commit",
        &json!({"branch": "main", "changes": [{"op": "update", "object_id": job_id, "body": set}],
            "process": {"kind": "job", "message": "job state"}}),
    )?;
    job_dead_task(vae, job_id, set)
}

/// The task `job_dead` of a job (finding K11-8 of PH-2 step 7; PH-3 step 6b, DEC-124):
/// opened for the role `operations` when the job becomes dead — a dead letter is a dead
/// job — and ended when an operator retries or cancels the job. A job that dies again
/// after a retry gets a task of its own (the identifier is derived from the job and its
/// attempts). Made where the host serves inboxes (`workflow_tasks`), as the task of a
/// suspended workflow instance is. The task carries the job's kind, attempts and the code
/// of its last error, not its payload.
fn job_dead_task(vae: &mut Vae, job_id: &str, set: &Value) -> Result<(), BpaError> {
    use ubos_dvm::{tasks, workflows};
    if !vae.engine_mut().workflow_tasks {
        return Ok(());
    }
    let ctx = json!({"process": {"kind": "kernel"}});
    match set["state"].as_str() {
        Some("dead") => {
            let job =
                vae.call("read", &json!({"branch": "main", "object_id": job_id}))?["body"].clone();
            let attempts = job["attempts"].as_i64().unwrap_or(0);
            // the code of the error, the text before the first colon of what was recorded
            let code = job["last_error"]
                .as_str()
                .and_then(|e| e.split(':').next())
                .unwrap_or_default()
                .to_string();
            let kind = job["job_type"].as_str().unwrap_or("job").to_string();
            let task_id = derived_uuid("job_dead", &format!("{job_id}@{attempts}"))?;
            let i = json!({"task_id": task_id, "task_type": JOB_DEAD_TASK_KIND,
                "assignee": {"role": workflows::OPERATIONS_ROLE},
                "title": format!("{kind} job dead after {attempts} attempts: {code}"),
                "subject": {"kind": JOB_DEAD_TASK_KIND, "id": job_id, "branch": "main"},
                "attributes": {"job_type": kind, "attempts": attempts, "code": code,
                    "poison": job["poison"] == json!(true)},
                "process": ctx["process"]});
            match vae.engine_mut().task_create(&i) {
                Ok(_) => Ok(()),
                Err(e) if e.code == "TXN.ALREADY_EXISTS" => Ok(()),
                Err(e) => Err(e),
            }
        }
        // a retry queues the job again, a cancellation ends it: the task is over
        Some(state @ ("pending" | "cancelled")) => {
            for t in vae.engine_mut().tasks_of(JOB_DEAD_TASK_KIND, job_id)? {
                if !matches!(t["state"].as_str(), Some(tasks::OPEN | tasks::CLAIMED)) {
                    continue;
                }
                let mut i = ctx.clone();
                i["task_id"] = t["task_id"].clone();
                let (end, outcome) = match state {
                    "pending" => (tasks::COMPLETED, "retried"),
                    _ => (tasks::CANCELLED, "cancelled"),
                };
                vae.engine_mut().task_close(&i, end, Some(outcome))?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// The `Job` objects still pending that have no row among `known`, as specifications for
/// the sweeper (FR-EVT-032): one listing of the objects, and a read only of those without a
/// row (normally none), so that a sweep does not grow with the history of jobs.
pub fn open_jobs(
    vae: &mut Vae,
    known: &std::collections::HashSet<String>,
) -> Result<Vec<Value>, BpaError> {
    let ids = match vae.call("list_objects", &json!({"class": "Job", "branch": "main"})) {
        Ok(v) => v["objects"].as_array().cloned().unwrap_or_default(),
        Err(_) => return Ok(Vec::new()),
    };
    let mut out = Vec::new();
    for id in ids {
        let oid = id.as_str().unwrap_or_default();
        if known.contains(oid) {
            continue;
        }
        let b = vae.call("read", &json!({"branch": "main", "object_id": oid}))?["body"].clone();
        if matches!(b["state"].as_str(), Some("pending" | "running")) {
            out.push(json!({"job_id": oid, "kind": b["job_type"], "queue": b["queue"], "priority": b["priority"],
                "payload": b["payload"], "max_attempts": b["max_attempts"], "attempts": b["attempts"],
                "dedupe_key": b["dedupe_key"]}));
        }
    }
    Ok(out)
}

/// The job specification of a `Job` effect of the kernel (`run.async`): a port job on the
/// effect's object, run as the parent process's initiator after `not_before`.
pub fn effect_job(e: &Value, now: &str) -> Option<Value> {
    if e["type"] != "Job" {
        return None;
    }
    let p = &e["payload"];
    let id = p["job_id"].as_str()?;
    let delay = match (
        p["not_before"].as_str(),
        ubos_dvm::types::time::parse_instant(now),
    ) {
        (Some(nb), Ok(n)) => ubos_dvm::types::time::parse_instant(nb)
            .map(|t| (t - n).num_milliseconds().max(0))
            .unwrap_or(0),
        _ => 0,
    };
    Some(
        json!({"job_id": id, "kind": "port", "queue": "default", "max_attempts": 5, "delay_ms": delay,
        "dedupe_key": format!("effect:{}", e["effect_id"].as_str().unwrap_or(id)),
        "payload": {"branch": e["branch"], "target": e["object_id"], "port": p["port"], "params": p["params"],
            "parent_process": p["parent_process"]}}),
    )
}

/// The jobs of released effects (before they are acknowledged): one delivery per
/// subscription and event, and a port job per `Job` effect. Returns the specifications.
pub fn dispatch_specs(vae: &mut Vae, effects: &[Value], now: &str) -> Result<Vec<Value>, BpaError> {
    let mut specs: Vec<Value> = effects.iter().filter_map(|e| effect_job(e, now)).collect();
    specs.extend(delivery_specs(vae, effects)?);
    Ok(specs)
}

/// Create and enqueue the jobs of released effects; returns how many jobs.
pub fn dispatch(vae: &mut Vae, effects: &[Value]) -> Result<usize, BpaError> {
    let now = ubos_dvm::types::time::format_instant(&chrono::DateTime::<chrono::Utc>::from(
        std::time::SystemTime::now(),
    ));
    let specs = dispatch_specs(vae, effects, &now)?;
    if specs.is_empty() {
        return Ok(0);
    }
    create_jobs(vae, &specs)?;
    Ok(specs.len())
}

/// The delivery jobs of released effects: one per subscription and event.
fn delivery_specs(vae: &mut Vae, effects: &[Value]) -> Result<Vec<Value>, BpaError> {
    let mut by_branch: std::collections::BTreeMap<String, Vec<Value>> =
        std::collections::BTreeMap::new();
    for e in effects {
        let b = e["branch"].as_str().unwrap_or("main").to_string();
        by_branch.entry(b).or_default().push(e.clone());
    }
    let mut out = Vec::new();
    for (branch, evs) in by_branch {
        let subs = subscriptions(vae, &branch)?;
        if subs.is_empty() {
            continue;
        }
        for e in &evs {
            for s in subs.iter().filter(|s| listens(s, e, &branch)) {
                let b = &s["body"];
                let policy = b
                    .get("policy")
                    .cloned()
                    .filter(|x| x.is_object())
                    .unwrap_or_else(|| json!({}));
                let max = crate::services::RetryPolicy::from_json(&policy).max_attempts;
                let sub = s["object_id"].as_str().unwrap_or_default();
                let effect = e["effect_id"].as_str().unwrap_or_default();
                let dedupe = format!("{sub}:{effect}");
                out.push(json!({"job_id": delivery_job_id(sub, effect)?, "kind": "delivery", "queue": "deliveries",
                    "max_attempts": max, "dedupe_key": dedupe,
                    "payload": {"subscription": sub, "name": b["name"], "run_as": b["run_as"], "handler": b["handler"],
                        "policy": policy, "event": event_view(e)}}));
            }
        }
    }
    Ok(out)
}

/// The job identifier of a delivery: a UUID derived from `(subscription, effect)`.
pub fn delivery_job_id(subscription: &str, effect_id: &str) -> Result<String, BpaError> {
    derived_uuid("delivery", &format!("{subscription}:{effect_id}"))
}

/// The process identifier of a delivery: a UUID derived from `(subscription, event)`.
pub fn delivery_process_id(subscription: &str, event_id: &str) -> Result<String, BpaError> {
    let h = content_id(
        "ubos.chunk.v1",
        &json!({"delivery": [subscription, event_id]}),
    )?;
    let hex: String = h.trim_start_matches("sha256:").chars().take(32).collect();
    Ok(format!(
        "{}-{}-8{}-8{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[13..16],
        &hex[17..20],
        &hex[20..32]
    ))
}

/// Replace `$event.<path>` strings by members of the event.
pub fn template(v: &Value, event: &Value) -> Value {
    match v {
        Value::String(s) if s.starts_with("$event.") => {
            let path = s.trim_start_matches("$event.").replace('.', "/");
            event
                .pointer(&format!("/{path}"))
                .cloned()
                .unwrap_or(Value::Null)
        }
        Value::String(s) if s == "$event" => event.clone(),
        Value::Object(o) => Value::Object(
            o.iter()
                .map(|(k, x)| (k.clone(), template(x, event)))
                .collect::<Map<_, _>>(),
        ),
        Value::Array(a) => Value::Array(a.iter().map(|x| template(x, event)).collect()),
        other => other.clone(),
    }
}

/// Run one delivery (DSN-NOD-204): `job` is the claimed delivery job, `principal` the
/// service principal it runs as (`{did, kind, role?, grants?}`). Returns `{status, process_id,
/// result?}`; `status` is `done`, or `already_done` when the process of this delivery
/// committed before (a redelivery after a crash).
pub fn deliver(vae: &mut Vae, job: &Value, principal: &Value) -> Result<Value, BpaError> {
    let p = &job["payload"];
    let sub = p["subscription"].as_str().unwrap_or_default();
    let event = &p["event"];
    let event_id = event["event_id"].as_str().unwrap_or_default();
    // a delivery of a replay (DSN-NOD-206) is a process of its own per replay, subscription
    // and event: the event is delivered once in the replay, whatever its first delivery did
    let replay_id = event["replay_id"].as_str();
    let pid = match replay_id {
        Some(r) => crate::replay::delivery_process_id(r, sub, event_id)?,
        None => delivery_process_id(sub, event_id)?,
    };
    if let Ok(info) = vae.call("process_info", &json!({"process_id": pid}))
        && info["state"] == "committed"
    {
        return Ok(json!({"status": "already_done", "process_id": pid}));
    }
    let branch = event["branch"].as_str().unwrap_or("main");
    let did = principal["did"].as_str().unwrap_or_default();
    let kind = principal["kind"].as_str().unwrap_or("service");
    // the event's process is the parent when the kernel recorded it
    let parent = event_id
        .split('/')
        .next()
        .filter(|x| x.len() == 36)
        .filter(|x| vae.call("process_info", &json!({"process_id": x})).is_ok())
        .map(str::to_string);
    let mut trigger = json!({"type": if parent.is_some() { "event" } else { "external" }, "source": "subscription",
        "subscription": sub, "event_id": event_id, "event_type": event["type"]});
    // FR-EVT-073: the handler receives the flag, and the kernel suppresses its connector
    // calls unless the subscription allows the effects of its replays
    crate::replay::mark_trigger(&mut trigger, event, &p["policy"]);
    // the job's idempotency key commits the handler's work once, whichever holder of the
    // lease gets there first (DEC-076)
    let mut process = json!({"process_id": pid, "kind": "action", "initiator": did, "principal_kind": kind,
        "channel": "event", "trigger": trigger, "idempotency_key": format!("job:{}", job["job_id"].as_str().unwrap_or(pid.as_str()))});
    if let Some(pp) = parent {
        process["parent_process"] = json!(pp);
    }
    let mut ctx = json!({"principal": did, "principal_kind": kind, "channel": "event"});
    if let Some(r) = principal["role"].as_str() {
        process["role"] = json!(r);
        ctx["role"] = json!(r);
    }
    run_handler(
        vae,
        &p["handler"],
        event,
        branch,
        process,
        ctx,
        principal,
        &pid,
    )
}

/// The roles of a principal that holds several (`roles` of what the tenant's identity
/// says of it; DEC-140 item 3), for the host input beside the `role` of the context.
fn several_roles(principal: &Value) -> Option<Value> {
    let all = ubos_proto::role_set(principal["role"].as_str(), principal.get("roles"));
    (all.len() > 1).then(|| json!(all))
}

/// Run a handler or a schedule's target (`{kind: "port" | "logic", …}`) as the process
/// `process`; parameters may refer to `event` (`$event.<path>`).
#[allow(clippy::too_many_arguments)]
fn run_handler(
    vae: &mut Vae,
    h: &Value,
    event: &Value,
    branch: &str,
    process: Value,
    ctx: Value,
    principal: &Value,
    pid: &str,
) -> Result<Value, BpaError> {
    let mut input = match h["kind"].as_str() {
        Some("port") => {
            let port = h["port"].as_str().ok_or_else(|| {
                BpaError::new("MODEL.INVALID_VALUE", "a port handler names its port")
            })?;
            let target = match h.get("target").filter(|t| !t.is_null()) {
                Some(t) => template(t, event),
                None => event["object_id"].clone(),
            };
            json!({"branch": branch, "target": target, "port": port,
                "params": template(h.get("params").filter(|x| !x.is_null()).unwrap_or(&json!({})), event)})
        }
        Some("logic") => {
            let (Some(asset), Some(function)) = (h["asset"].as_str(), h["function"].as_str())
            else {
                return Err(BpaError::new(
                    "MODEL.INVALID_VALUE",
                    "a logic handler names its asset and function",
                ));
            };
            json!({"branch": branch, "asset": asset, "function": function,
                "args": template(h.get("args").filter(|x| !x.is_null()).unwrap_or(&json!({})), event)})
        }
        other => {
            return Err(BpaError::new(
                "LOGIC.NOT_AVAILABLE",
                format!(
                    "handlers of kind {other:?} come in PH-2 (DEC-076); PH-1 runs port and logic handlers"
                ),
            ));
        }
    };
    input["process"] = process;
    input["ctx"] = ctx;
    if let Some(g) = principal.get("grants").filter(|g| g.is_array()) {
        input["grants"] = g.clone();
    }
    if let Some(r) = several_roles(principal) {
        input["roles"] = r;
    }
    let r = vae.call("execute", &input)?;
    Ok(
        json!({"status": "done", "process_id": pid, "result": r.get("result").cloned().unwrap_or(Value::Null)}),
    )
}

/// The principal of a process recorded by the kernel (its initiator), if any.
pub fn initiator_of(vae: &mut Vae, process_id: &str) -> Option<String> {
    vae.call("process_info", &json!({"process_id": process_id}))
        .ok()
        .and_then(|i| i["initiator"].as_str().map(str::to_string))
}

/// Run a port job (a `Job` effect of `run.async`, or an operator's): the port on its target
/// as one process with the job's identifier, the parent as trigger when the kernel recorded
/// it, and the job's idempotency key; `already_done` when that process committed before.
pub fn run_port(vae: &mut Vae, job: &Value, principal: &Value) -> Result<Value, BpaError> {
    let p = &job["payload"];
    let job_id = job["job_id"].as_str().unwrap_or_default();
    if let Ok(info) = vae.call("process_info", &json!({"process_id": job_id}))
        && info["state"] == "committed"
    {
        return Ok(json!({"status": "already_done", "process_id": job_id}));
    }
    let port = p["port"]
        .as_str()
        .ok_or_else(|| BpaError::new("MODEL.INVALID_VALUE", "a port job names its port"))?;
    let parent = p["parent_process"]
        .as_str()
        .filter(|x| vae.call("process_info", &json!({"process_id": x})).is_ok())
        .map(str::to_string);
    let did = principal["did"].as_str().unwrap_or_default();
    let kind = principal["kind"].as_str().unwrap_or("service");
    let mut process = json!({"process_id": job_id, "kind": "job", "initiator": did, "principal_kind": kind,
        "channel": "job", "idempotency_key": format!("job:{job_id}"),
        "trigger": {"type": if parent.is_some() { "job" } else { "external" }, "source": "job", "job_id": job_id}});
    if let Some(pp) = parent {
        process["parent_process"] = json!(pp);
    }
    let mut ctx = json!({"principal": did, "principal_kind": kind, "channel": "job"});
    if let Some(r) = principal["role"].as_str() {
        process["role"] = json!(r);
        ctx["role"] = json!(r);
    }
    let mut input = json!({"branch": p["branch"].as_str().unwrap_or("main"), "target": p["target"], "port": port,
        "params": p.get("params").filter(|x| x.is_object()).cloned().unwrap_or_else(|| json!({})),
        "process": process, "ctx": ctx});
    if let Some(g) = principal.get("grants").filter(|g| g.is_array()) {
        input["grants"] = g.clone();
    }
    if let Some(r) = several_roles(principal) {
        input["roles"] = r;
    }
    let r = vae.call("execute", &input)?;
    Ok(
        json!({"status": "done", "process_id": job_id, "result": r.get("result").cloned().unwrap_or(Value::Null)}),
    )
}

/// One step of a bulk job (DSN-NOD-230, DSN-DVM-560): at most `max_chunks` chunks of the
/// kernel's bulk process named by the job (its identifier unless the payload names one),
/// resumed when it exists; returns the bulk result (`suspended`, `committed` or `failed`).
pub fn run_bulk(vae: &mut Vae, job: &Value, max_chunks: u64) -> Result<Value, BpaError> {
    let mut input = job["payload"].clone();
    if !input.is_object() {
        return Err(BpaError::new(
            "MODEL.INVALID_VALUE",
            "a bulk job's payload is the bulk input",
        ));
    }
    let pid = input["process_id"]
        .as_str()
        .map(str::to_string)
        .unwrap_or_else(|| job["job_id"].as_str().unwrap_or_default().to_string());
    let known = vae
        .call("process_info", &json!({"process_id": pid}))
        .ok()
        .map(|i| i["state"].clone());
    if known == Some(json!("committed")) {
        return Ok(json!({"state": "committed", "process_id": pid}));
    }
    input["process_id"] = json!(pid);
    input["max_chunks"] = json!(max_chunks);
    input["resume"] = json!(known.is_some());
    vae.call("bulk", &input)
}

// ---- schedules (step 15d; the schedules of the standard since PH-3 step 6b) ----

/// The objects of the genesis class `Schedule` and of the classes below it on `main` —
/// the schedules of the standard (STD-TXN-095), which a Buk ships and an organisation
/// commits — and main's head; `unchanged` when the head is `known`.
pub fn standard_schedules(vae: &mut Vae, known: Option<&str>) -> Result<Value, BpaError> {
    let head = vae.call("branch_info", &json!({"branch": "main"}))?["head"].clone();
    if known.is_some_and(|k| head == json!(k)) {
        return Ok(json!({"head": head, "unchanged": true}));
    }
    let base = ubos_dvm::schedules::SCHEDULE_CLASS;
    let classes: Vec<String> = {
        let reg = &vae.engine_mut().registry;
        reg.classes()
            .filter(|k| k.linearization.iter().any(|x| x == base))
            .map(|k| k.name.clone())
            .collect()
    };
    let mut items = Vec::new();
    for class in classes {
        let ids = match vae.call("list_objects", &json!({"class": class, "branch": "main"})) {
            Ok(v) => v["objects"].as_array().cloned().unwrap_or_default(),
            Err(_) => Vec::new(),
        };
        items.extend(ids);
    }
    Ok(json!({"head": head, "items": items}))
}

/// How long the cursor of a standard schedule stays where it is while no slot falls due:
/// the range one evaluation reads is at most this long, and the store is written once
/// per interval and schedule, not once per second.
const STANDARD_CURSOR_SECS: i64 = 900;

fn standard_cursor(schedule: &str) -> String {
    format!("node:schedule:cursor:{schedule}")
}

fn standard_hold(schedule: &str) -> String {
    format!("node:schedule:hold:{schedule}")
}

/// The hold an operator put on a schedule (`{by, at}`), if any.
fn hold_of(vae: &mut Vae, schedule: &str) -> Result<Option<Value>, BpaError> {
    Ok(vae
        .engine_mut()
        .store
        .meta(&standard_hold(schedule))?
        .filter(|h| !h.is_null()))
}

/// `schedule_due` of a schedule since its cursor. The kernel reads at most 1,000 slots and
/// ten years in one request (`LOGIC.LIMIT_EXCEEDED`); after a longer outage or hold the
/// oldest slots are dropped — the range is halved from its old end until it can be read —
/// as the misfire policies keep the latest slots anyway (DSN-NOD-226).
fn due_since(vae: &mut Vae, oid: &str, cursor: &str, now: &str) -> Result<Value, BpaError> {
    use ubos_dvm::types::time::{format_instant, parse_instant};
    let mut after = cursor.to_string();
    for _ in 0..48 {
        match vae.call(
            "schedule_due",
            &json!({"branch": "main", "schedule": oid, "after": after}),
        ) {
            Err(e) if e.code == "LOGIC.LIMIT_EXCEEDED" => {
                let (a, n) = (parse_instant(&after)?, parse_instant(now)?);
                let half = (n - a) / 2;
                if half.num_seconds() < 60 {
                    return Err(e);
                }
                after = format_instant(&(a + half));
            }
            other => return other,
        }
    }
    Err(BpaError::new(
        "LOGIC.LIMIT_EXCEEDED",
        "the slots of the schedule since its cursor cannot be read",
    ))
}

/// The job identifier of a slot of a standard schedule.
pub fn standard_job_id(schedule: &str, slot: &str) -> Result<String, BpaError> {
    derived_uuid("standard-schedule", &format!("{schedule}@{slot}"))
}

/// Evaluate the standard schedules `ids` of `main` at the node's clock (the node drives
/// the schedules of the standard, STD-TXN-095): for each, the slots due since its cursor
/// after the misfire policy (`schedule_due`) become jobs of the kind `schedule` — one per
/// `(schedule, slot)`, run by the job worker with its retries, its dead letters and the
/// task of a dead job — and the cursor moves to now. A schedule seen for the first time
/// has its cursor set and fires nothing: its slots count from then on, (finding
/// SV-5). The slots are enqueued before the cursor moves; a crash
/// between the two enqueues the same jobs again, which is no second job, and the kernel
/// fires a slot once whoever asks (`fire_schedule`). Returns `{enqueued, failed}`; a
/// schedule that cannot be evaluated is listed in `failed` and does not stop the others.
pub fn standard_due(vae: &mut Vae, ids: &[Value]) -> Result<Value, BpaError> {
    // the clock is read by the first kernel call
    vae.call("branch_info", &json!({"branch": "main"}))?;
    let now = vae.engine_mut().now.clone();
    let mut specs = Vec::new();
    let mut moved = Vec::new();
    let mut failed = Vec::new();
    for id in ids {
        let Some(oid) = id.as_str() else { continue };
        // an operator holds the schedule (FR-EVT-044): nothing is evaluated and the cursor
        // stays, so the slots of the hold are missed slots when it is released
        if hold_of(vae, oid)?.is_some() {
            continue;
        }
        let key = standard_cursor(oid);
        let cursor = vae
            .engine_mut()
            .store
            .meta(&key)?
            .and_then(|c| c.as_str().map(str::to_string));
        let Some(cursor) = cursor else {
            moved.push(key);
            continue;
        };
        // a clock set back: nothing is due until it passes the cursor again
        if cursor >= now {
            continue;
        }
        let due = match due_since(vae, oid, &cursor, &now) {
            Ok(d) => d,
            Err(e) => {
                failed.push(json!({"schedule": oid, "error": e.to_string()}));
                continue;
            }
        };
        let fire = due["fire"].as_array().cloned().unwrap_or_default();
        let skipped = due["skipped"].as_array().map_or(0, Vec::len);
        if !fire.is_empty() {
            let body =
                vae.call("read", &json!({"branch": "main", "object_id": oid}))?["body"].clone();
            for slot in &fire {
                let slot = slot.as_str().unwrap_or_default();
                specs.push(
                    json!({"job_id": standard_job_id(oid, slot)?, "kind": "schedule",
                    "queue": "schedules", "max_attempts": 3,
                    "dedupe_key": format!("standard-schedule:{oid}@{slot}"),
                    "payload": {"standard": true, "schedule": oid, "slot": slot,
                        "run_as": body["run_as"]}}),
                );
            }
        }
        let old = ubos_dvm::types::time::parse_instant(&cursor)
            .and_then(|c| Ok((ubos_dvm::types::time::parse_instant(&now)? - c).num_seconds()))
            .unwrap_or(i64::MAX);
        if !fire.is_empty() || skipped > 0 || old >= STANDARD_CURSOR_SECS {
            moved.push(key);
        }
    }
    let enqueued = if specs.is_empty() {
        0
    } else {
        create_jobs(vae, &specs)?
    };
    for key in moved {
        vae.engine_mut().store.put_meta(&key, &json!(now))?;
    }
    Ok(json!({"enqueued": enqueued, "failed": failed}))
}

/// Run the job of a slot of a standard schedule: the kernel fires the slot
/// (`fire_schedule`: the target as one process of the schedule's principal, once per
/// schedule and slot) with the principal context the tenant's identity gives for
/// `run_as`. A slot fired before answers `duplicate`, which is done.
pub fn fire_standard(vae: &mut Vae, job: &Value, principal: &Value) -> Result<Value, BpaError> {
    let p = &job["payload"];
    let mut ctx = json!({"principal": principal["did"],
        "principal_kind": principal["kind"].as_str().unwrap_or("service"),
        "channel": "schedule"});
    if let Some(r) = principal["role"].as_str() {
        ctx["role"] = json!(r);
    }
    let mut input = json!({"branch": "main", "schedule": p["schedule"], "slot": p["slot"],
        "ctx": ctx});
    if let Some(g) = principal.get("grants").filter(|g| g.is_array()) {
        input["grants"] = g.clone();
    }
    if let Some(r) = several_roles(principal) {
        input["roles"] = r;
    }
    let r = vae.call("fire_schedule", &input)?;
    Ok(json!({"status": r["status"], "process_id": r["process_id"], "result": r.get("result")}))
}

/// The schedules of `main` for an operator (the route `GET schedules`): each `Schedule`
/// object with its rule, whether it is enabled, paused by its own `paused` member or held
/// by an operator, the cursor of the node and its next three slots (`schedule_slots`).
/// `retired` counts the objects of the platform class of PH-1 that are still on `main`:
/// nothing evaluates them.
pub fn schedule_list(vae: &mut Vae) -> Result<Value, BpaError> {
    use ubos_dvm::types::time::{format_instant, parse_instant};
    let ids = standard_schedules(vae, None)?["items"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let now = vae.engine_mut().now.clone();
    let mut out = Vec::new();
    for id in ids {
        let Some(oid) = id.as_str() else { continue };
        let b = vae.call("read", &json!({"branch": "main", "object_id": oid}))?["body"].clone();
        let cursor = vae.engine_mut().store.meta(&standard_cursor(oid))?;
        let hold = hold_of(vae, oid)?;
        // the next slots: the range grows until it holds three, or cannot be read
        let (mut next, mut error) = (Vec::new(), Value::Null);
        let from = parse_instant(&now)? + chrono::Duration::microseconds(1);
        for hours in [1, 24, 24 * 40, 24 * 400, 24 * 3_600] {
            let to = format_instant(&(from + chrono::Duration::hours(hours)));
            match vae.call(
                "schedule_slots",
                &json!({"branch": "main", "schedule": oid, "from": format_instant(&from), "to": to}),
            ) {
                Ok(r) => {
                    next = r["slots"].as_array().cloned().unwrap_or_default();
                    if next.len() >= 3 {
                        break;
                    }
                }
                Err(e) if e.code == "LOGIC.LIMIT_EXCEEDED" => break,
                Err(e) => {
                    error = json!(e.to_string());
                    break;
                }
            }
        }
        next.truncate(3);
        out.push(
            json!({"schedule_id": oid, "name": b["name"], "rule": b["rule"],
            "time_zone": b["time_zone"],
            "misfire": b["misfire"].as_str().unwrap_or("fire_once"),
            "enabled": b.get("enabled").and_then(Value::as_bool).unwrap_or(true),
            "paused": hold.is_some() || b.get("paused").and_then(Value::as_bool).unwrap_or(false),
            "hold": hold, "run_as": b["run_as"], "cursor": cursor, "next": next, "error": error}),
        );
    }
    let retired = match vae.call(
        "list_objects",
        &json!({"class": RETIRED_SCHEDULE_CLASS, "branch": "main"}),
    ) {
        Ok(v) => v["objects"].as_array().map_or(0, Vec::len),
        Err(_) => 0,
    };
    Ok(json!({"items": out, "retired": retired}))
}

/// An operator holds a schedule, or releases it (FR-EVT-044; the routes `pause` and
/// `resume`). The hold is the node's, kept with the settings of the VAE beside the cursor:
/// a `Schedule` is configuration, which changes on `main` by a change set (STD-VER-012),
/// and an incident does not wait for one. While a schedule is held the node evaluates
/// nothing of it and its cursor stays; when the hold is released, the slots that passed
/// are missed slots and follow the misfire policy of the schedule (`fire_once`: one
/// catch-up firing). The member `paused` of the object, set by a change set, is the
/// standard's own pause and stays what it was. Returns `{ok, held}`.
pub fn schedule_hold(
    vae: &mut Vae,
    schedule: &str,
    held: bool,
    by: &str,
) -> Result<Value, BpaError> {
    let known = standard_schedules(vae, None)?;
    if !known["items"]
        .as_array()
        .is_some_and(|a| a.contains(&json!(schedule)))
    {
        return Err(BpaError::new("IAM.NOT_FOUND", "no such schedule"));
    }
    let key = standard_hold(schedule);
    let now = vae.engine_mut().now.clone();
    match (held, hold_of(vae, schedule)?) {
        (true, None) => vae
            .engine_mut()
            .store
            .put_meta(&key, &json!({"by": by, "at": now}))?,
        (false, Some(_)) => vae.engine_mut().store.put_meta(&key, &Value::Null)?,
        _ => {}
    }
    Ok(json!({"ok": true, "held": held}))
}

// ---- the tenant projection (DSN-NOD-401, step 16b) ----

/// The identifier of a VAE's `Tenant` object.
pub fn tenant_object_id(tenant_id: &str) -> Result<String, BpaError> {
    derived_uuid("tenant", tenant_id)
}

/// Project a registry record into a VAE as its `Tenant` object (created, or updated when
/// it differs); `true` when it wrote.
pub fn project_tenant(vae: &mut Vae, record: &Value) -> Result<bool, BpaError> {
    let tid = record["tenant_id"].as_str().unwrap_or_default();
    let oid = tenant_object_id(tid)?;
    let body = json!({"tenant_id": tid, "slug": record["slug"], "state": record["state"], "plan": record["plan"],
        "placement": record["placement"], "residency": record["residency"], "keys_ref": record["keys_ref"], "vaes": record["vaes"]});
    let change = match vae.call("read", &json!({"branch": "main", "object_id": oid})) {
        Ok(cur) => {
            let same = body
                .as_object()
                .into_iter()
                .flatten()
                .all(|(k, v)| cur["body"].get(k).unwrap_or(&Value::Null) == v);
            if same {
                return Ok(false);
            }
            json!({"op": "update", "object_id": oid, "body": body})
        }
        Err(e) if e.code == "IAM.NOT_FOUND" => {
            json!({"op": "create", "class": "Tenant", "object_id": oid, "slug": format!("tenant-{}", record["slug"].as_str().unwrap_or("x")), "body": body})
        }
        Err(e) => return Err(e),
    };
    vae.call(
        "system_commit",
        &json!({"branch": "main", "changes": [change], "process": {"kind": "sync", "message": "tenant projection"}}),
    )?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dead_tasks(vae: &mut Vae, job: &str) -> Vec<(String, String, Value)> {
        vae.engine_mut()
            .tasks_of(JOB_DEAD_TASK_KIND, job)
            .expect("tasks")
            .iter()
            .map(|t| {
                let text = |k: &str| t[k].as_str().unwrap_or_default().to_string();
                (text("state"), text("outcome"), t["assignee"].clone())
            })
            .collect()
    }

    /// Finding K11-8 (STD-TXN-093 since 1.0-rc12): a dead job has a task `job_dead` for
    /// the role `operations`; the task ends when an operator retries or cancels the job,
    /// and a job that dies again has a task again.
    #[test]
    fn a_dead_job_is_a_task_of_the_operators() {
        let mut vae = crate::server::memory_vae(None).expect("VAE");
        ensure(&mut vae).expect("platform classes");
        let job = "01890a5d-ac9f-7021-8000-000000000001";
        create_jobs(
            &mut vae,
            &[
                json!({"job_id": job, "kind": "port", "queue": "default", "max_attempts": 3,
                "payload": {"branch": "main", "port": "none"}}),
            ],
        )
        .expect("job");
        let dead = |attempts: i64| {
            json!({"state": "dead", "attempts": attempts, "poison": false,
                "last_error": "LOGIC.NOT_AVAILABLE: the target is gone"})
        };
        // a host that serves no inbox opens no task
        job_state(&mut vae, job, &dead(3)).expect("dead");
        assert!(dead_tasks(&mut vae, job).is_empty());
        vae.engine_mut().workflow_tasks = true;
        job_state(&mut vae, job, &dead(3)).expect("dead");
        // written again (a node that repeats the state after a crash): one task
        job_state(&mut vae, job, &dead(3)).expect("dead again");
        let role = json!({"role": ubos_dvm::workflows::OPERATIONS_ROLE});
        assert_eq!(
            dead_tasks(&mut vae, job),
            vec![("open".to_string(), String::new(), role.clone())]
        );
        let t = vae
            .engine_mut()
            .tasks(&json!({"task_type": JOB_DEAD_TASK_KIND}))
            .expect("tasks")["tasks"][0]
            .clone();
        assert_eq!(t["subject"]["id"], json!(job), "{t}");
        assert_eq!(
            t["attributes"],
            json!({"job_type": "port", "attempts": 3, "code": "LOGIC.NOT_AVAILABLE", "poison": false}),
            "{t}"
        );
        assert_eq!(
            t["title"],
            json!("port job dead after 3 attempts: LOGIC.NOT_AVAILABLE"),
            "{t}"
        );
        // the operator retries: the task is completed; the job dies again: a new task
        job_state(
            &mut vae,
            job,
            &json!({"state": "pending", "attempts": 0, "poison": false}),
        )
        .expect("retry");
        assert_eq!(
            dead_tasks(&mut vae, job),
            vec![("completed".to_string(), "retried".to_string(), role.clone())]
        );
        job_state(&mut vae, job, &dead(2)).expect("dead");
        let now: Vec<String> = dead_tasks(&mut vae, job).into_iter().map(|t| t.0).collect();
        assert_eq!(now.iter().filter(|s| *s == "open").count(), 1, "{now:?}");
        assert_eq!(now.len(), 2, "{now:?}");
        // the operator cancels the job: the task is cancelled
        job_state(&mut vae, job, &json!({"state": "cancelled"})).expect("cancel");
        let now = dead_tasks(&mut vae, job);
        assert!(
            now.iter().any(|t| t.0 == "cancelled" && t.1 == "cancelled"),
            "{now:?}"
        );
        assert!(now.iter().all(|t| t.0 != "open"), "{now:?}");
    }
}

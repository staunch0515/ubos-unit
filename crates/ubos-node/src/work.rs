//! The REST routes of the kernel's task operations and the due-date and escalation job of
//! the Server (PH-2 step 4d, DEC-101; DSN-NOD-227, -231; FR-FLOW-051…054, -081…083,
//! -091…093).
//!
//! BPA 1.0-rc9 has no UBTP request kind for tasks, queues and delegations, so the Server
//! exposes the kernel's host operations as a route group of its REST facade, like the
//! ledger group (`crate::ledger`):
//!
//! | Method and path under `/api/v1/work/{vae}` | Host operation | Kind | Permission | Input |
//! |---|---|---|---|---|
//! | `GET inbox` | `inbox` | read | `task.read` | query `limit?` |
//! | `GET tasks` | `tasks` | read | `task.read` | query `state?`, `queue?`, `task_type?`, `owner?`, `overdue?`, `subject_kind?` with `subject_id?`, `limit?` |
//! | `GET tasks/item` | `task` | read | `task.read` | query `task_id` |
//! | `GET tasks/history` | `task_history` | read | `task.read` | query `task_id` |
//! | `POST tasks` | `task_create` | mutation | `task.create` | `{task_type, assignee, subject?, title?, priority?, due_at? or due?, escalation?, attributes?, task_id?}` |
//! | `POST tasks/claim` | `task_claim` | mutation | `task.work` | `{task_id, base?, on_behalf_of?}` |
//! | `POST tasks/release` | `task_release` | mutation | `task.work` | `{task_id, base?}` |
//! | `POST tasks/complete` | `task_complete` | mutation | `task.work` | `{task_id, outcome, data?, base?, on_behalf_of?}` |
//! | `POST tasks/reassign` | `task_reassign` | mutation | `task.reassign` | `{task_id, assignee, reason?, base?}` |
//! | `POST tasks/cancel` | `task_cancel` | mutation | `task.reassign` | `{task_id, reason?, base?}` |
//! | `GET queues` | `queues` | read | `task.read` | — |
//! | `GET queues/item` | `queue` | read | `task.read` | query `name` |
//! | `POST queues` | `queue_define` | mutation | `queue.define` | `{name, members?, roles?, supervisors?, assignment?, attribute?, skills?, due?, escalation?}` |
//! | `POST due-date` | `due_date` | read | `task.read` | `{due, branch?}` |
//! | `GET sla` | `sla_report` | read | `task.read` | query `from?`, `to?` |
//! | `GET delegations` | `delegations` | read | `delegation.read` | query `delegator?`, `delegate?`, `history?` |
//! | `POST delegations` | `delegation` | mutation | `delegation.write` | `{delegate, from?, until?, scope?, delegator?}` |
//! | `POST delegations/revoke` | `revoke_delegation` | mutation | `delegation.write` | `{delegate, delegator?}` |
//!
//! Every request runs on the VAE's actor as the principal of the caller's session, through
//! the request pipeline of the ledger group. Identity never comes from the request: a body
//! that names `principal`, `role`, `process` or another member of the context is refused
//! (STD-CTX-002). The one exception is `on_behalf_of` on a claim and a completion: it names
//! the principal the caller acts for, and the kernel accepts it only with a delegation in
//! force that covers the task (DSN-DVM-745).
//!
//! Authorization ([`call`]):
//!
//! - the permission of the route, when the credential is scoped (an API key; STD-ISA-005);
//! - the policy set of `main`: `read` on the class `Task` (on `WorkQueue` for the queue
//!   routes), decided by the kernel like the reads of the ledger group; a principal who may
//!   not see tasks gets `IAM.NOT_FOUND`. Not on the claim, the release and the completion
//!   of a task: there the assignment is the grant (the kernel's eligibility), and the
//!   default policy `task-workers` gives every principal `task.work` (PH-3 step 6b,
//!   DEC-124; DSN-DVM-743);
//! - the kernel's own rules for each operation: eligibility for a claim, the owner for a
//!   release and a completion, a supervisor of the queue or the creator for a
//!   reassignment and a cancellation (the route asks for `task.reassign` first);
//! - delegations: a principal records, revokes and lists its own delegations (as the
//!   delegator; as either party in a listing). A scoped credential with
//!   `delegation.admin` does so for any principal — the listing of an access review
//!   (FR-FLOW-093).
//!
//! Mutations are recorded like those of the ledger group: a recorded process whose
//! initiator is the principal, with the channel `api`. They are not replayed under an
//! `Idempotency-Key`: a transition names the version it was decided on (`base`) and a
//! repeated one fails on the state of the task; a creation is repeatable when the request
//! names its `task_id` (`TXN.ALREADY_EXISTS` on the retry).
//!
//! The job ([`tick`], DSN-NOD-231): the leader of a VAE calls the kernel's `escalate` on
//! every tick (at least every second, DSN-NOD-227), which applies the work timers due at
//! the node's clock: a task becomes overdue, and the steps of its escalation chain are
//! applied in order, each once. The events (`TaskOverdue`, `TaskEscalated`, …) leave
//! through the outbox like every effect, so subscriptions deliver the reminders.

use crate::ledger::{Caller, Kind, Resource, Route};
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use ubos_dvm::host::Vae;
use ubos_dvm::tasks::{BRANCH, QUEUE_CLASS, TASK_CLASS};
use ubos_dvm::types::BpaError;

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
    route("GET", "inbox", "inbox", Kind::Read),
    route("GET", "tasks", "tasks", Kind::Read),
    route("GET", "tasks/item", "task", Kind::Read),
    route("GET", "tasks/history", "task_history", Kind::Read),
    route("POST", "tasks", "task_create", Kind::Mutation),
    route("POST", "tasks/claim", "task_claim", Kind::Mutation),
    route("POST", "tasks/release", "task_release", Kind::Mutation),
    route("POST", "tasks/complete", "task_complete", Kind::Mutation),
    route("POST", "tasks/reassign", "task_reassign", Kind::Mutation),
    route("POST", "tasks/cancel", "task_cancel", Kind::Mutation),
    route("GET", "queues", "queues", Kind::Read),
    route("GET", "queues/item", "queue", Kind::Read),
    route("POST", "queues", "queue_define", Kind::Mutation),
    route("POST", "due-date", "due_date", Kind::Read),
    route("GET", "sla", "sla_report", Kind::Read),
    route("GET", "delegations", "delegations", Kind::Read),
    route("POST", "delegations", "delegation", Kind::Mutation),
    route(
        "POST",
        "delegations/revoke",
        "revoke_delegation",
        Kind::Mutation,
    ),
];

/// The members of the execution context, which never come from a request (STD-CTX-002);
/// `on_behalf_of` is accepted where an operation takes it.
const CONTEXT_MEMBERS: &[&str] = &[
    "principal",
    "principal_kind",
    "role",
    "roles",
    "auth_level",
    "grants",
    "channel",
    "signer",
    "process",
    "ctx",
    "__platform",
];

/// The operations a caller may act in for another principal.
const DELEGABLE: &[&str] = &["task_claim", "task_complete"];

/// How many timers one tick applies; the rest waits for the next tick.
const TICK_LIMIT: u64 = 500;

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
    ROUTES.iter().any(|r| r.op == op)
}

/// The permission a scoped credential needs for an operation.
pub fn permission(op: &str) -> &'static str {
    match op {
        "task_create" => "task.create",
        "task_claim" | "task_release" | "task_complete" => "task.work",
        "task_reassign" | "task_cancel" => "task.reassign",
        "queue_define" => "queue.define",
        "delegations" => "delegation.read",
        "delegation" | "revoke_delegation" => "delegation.write",
        _ => "task.read",
    }
}

/// The operation's input of a request: the JSON map of the body (a `POST`), completed by
/// the query parameters it does not name (`limit` is a number, `history` and `overdue`
/// flags, `subject_kind` and `subject_id` the subject; the others are text). A member of
/// the execution context is refused.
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
        if input.contains_key(k) || k == "branch" {
            continue;
        }
        let value = match k.as_str() {
            "limit" => v.parse::<u64>().map(Value::from).unwrap_or(json!(v)),
            "history" | "overdue" => json!(v == "true" || v == "1"),
            _ => json!(v),
        };
        input.insert(k.clone(), value);
    }
    if let (Some(kind), Some(id)) = (input.remove("subject_kind"), input.remove("subject_id")) {
        input.insert("subject".into(), json!({"kind": kind, "id": id}));
    }
    let forbidden = CONTEXT_MEMBERS
        .iter()
        .copied()
        .chain((!DELEGABLE.contains(&route.op)).then_some("on_behalf_of"))
        .find(|k| input.contains_key(*k));
    if let Some(k) = forbidden {
        return Err(BpaError::with_details(
            "LOGIC.PARAMETER_FORBIDDEN",
            json!({"parameter": k,
                "message": "the execution context comes from the session, not from the request"}),
        ));
    }
    Ok(Value::Object(input))
}

/// Run one request of the group on the VAE's actor: `{op, input, who, mutating}` (the
/// operation of a route, the input of [`input_of`], the session's principal). Returns
/// `{answer, replayed: false}` like the ledger group. See the module documentation for the
/// authorization and the recorded process of a mutation.
pub(crate) fn call(vae: &mut Vae, request: &Value) -> Result<Value, BpaError> {
    let op = s(request, "op").unwrap_or_default();
    if !handles(op) {
        return Err(BpaError::new("IAM.NOT_FOUND", "unknown operation"));
    }
    let mut input = match request.get("input") {
        Some(Value::Object(m)) => Value::Object(m.clone()),
        _ => json!({}),
    };
    let caller = Caller::of(vae, &request["who"]);
    // the clock is read by the first kernel call
    vae.call("branch_info", &json!({"branch": BRANCH}))?;
    caller.holds(vae, BRANCH, permission(op))?;
    vae.engine_mut().ensure_work_classes()?;
    match op {
        "delegation" | "revoke_delegation" | "delegations" => {
            own_delegations(&caller, op, &mut input)?
        }
        "queue" | "queues" | "queue_define" => {
            caller.permit(vae, BRANCH, "read", &Resource::Class(QUEUE_CLASS.into()))?;
        }
        // working a task is the assignee's (finding O-9; PH-3 step 6b, DEC-124): the
        // kernel admits the assignee, a member of the queue, the owner and refuses
        // everybody else (`not_eligible`), so the assignment is what lets a principal
        // see and work the one task; reading the tasks of others stays a policy's
        "task_claim" | "task_release" | "task_complete" => {}
        _ => caller.permit(vae, BRANCH, "read", &Resource::Class(TASK_CLASS.into()))?,
    }
    caller.onto(&mut input);
    if op == "queue_define" {
        // `roles` of this operation are the roles of the queue, which this group does
        // not take from a request; the roles of the caller are not the queue's
        input.as_object_mut().map(|i| i.remove("roles"));
    }
    // the roles of the principal acted for, as the tenant's identity has them
    crate::ledger::acted_for(vae, request)?;
    if request["mutating"] == json!(true) && !matches!(op, "delegation" | "revoke_delegation") {
        // the delegation directory makes no commit; every other mutation is a recorded
        // process of the caller
        let message = input.as_object_mut().and_then(|m| m.remove("message"));
        let mut process = caller.process(vae, &json!({"message": message}), op);
        if let Some(o) = s(&input, "on_behalf_of") {
            process["on_behalf_of"] = json!(o);
        }
        input["process"] = process;
    }
    let answer = vae.call(op, &input)?;
    Ok(json!({"answer": answer, "replayed": false}))
}

/// A principal manages and lists its own delegations; a scoped credential with
/// `delegation.admin` does so for any principal.
fn own_delegations(caller: &Caller, op: &str, input: &mut Value) -> Result<(), BpaError> {
    let admin = caller
        .grants
        .as_ref()
        .is_some_and(|g| g.iter().any(|x| x == "delegation.admin"));
    if op == "delegations" {
        if !admin
            && s(input, "delegator") != Some(caller.principal.as_str())
            && s(input, "delegate") != Some(caller.principal.as_str())
        {
            // the delegations the caller gave or holds
            if input.get("delegator").is_some() || input.get("delegate").is_some() {
                return Err(BpaError::with_details(
                    "IAM.DENIED",
                    json!({"permission": "delegation.admin", "reason": "not_granted"}),
                ));
            }
            input["party"] = json!(caller.principal);
        }
        return Ok(());
    }
    match s(input, "delegator") {
        None => input["delegator"] = json!(caller.principal),
        Some(d) if d == caller.principal || admin => {}
        Some(_) => {
            return Err(BpaError::with_details(
                "IAM.DENIED",
                json!({"permission": "delegation.admin", "reason": "not_granted",
                    "message": "a principal delegates its own authority"}),
            ));
        }
    }
    Ok(())
}

/// The timer job of a VAE (DSN-NOD-227, -231): claim the work timers due at the node's
/// clock under a lease and apply each — the due time and the escalation steps of tasks,
/// the timers of workflow steps and the resumption of workflow instances (PH-2 step 6d).
/// Returns `{applied, fired, failed, more}`; a VAE without timers due is not written.
pub(crate) fn tick(vae: &mut Vae) -> Result<Value, BpaError> {
    vae.call("timers_run", &json!({"limit": TICK_LIMIT}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use ubos_dvm::host::{FixedClock, NoConnectors, NoModels, Recorder, SeededEntropy, Services};

    const ANN: &str = "did:ubos:acme:01900000-0000-7000-8000-000000000021";
    const BOB: &str = "did:ubos:acme:01900000-0000-7000-8000-000000000022";

    fn vae() -> (Vae, Arc<FixedClock>, Arc<Recorder>) {
        let clock = Arc::new(FixedClock::new("2026-03-13T09:00:00.000000Z"));
        let rec = Arc::new(Recorder::default());
        let services = Services {
            clock: clock.clone(),
            entropy: Arc::new(SeededEntropy::new([7; 32])),
            connectors: Arc::new(NoConnectors),
            models: Arc::new(NoModels),
            outbox: rec.clone(),
            jobs: rec.clone(),
            telemetry: rec.clone(),
        };
        let engine =
            ubos_dvm::Engine::new(Box::new(ubos_dvm::store::MemStore::default())).expect("engine");
        (Vae::open(engine, services), clock, rec)
    }

    fn request(method: &str, path: &str, who: Value, query: &[(&str, &str)], body: Value) -> Value {
        let route = find(method, path).expect("route");
        let q: HashMap<String, String> = query
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        let bytes = if body.is_null() {
            Vec::new()
        } else {
            serde_json::to_vec(&body).expect("body")
        };
        let input = input_of(route, &q, &bytes).expect("input");
        json!({"op": route.op, "input": input, "who": who,
            "mutating": crate::ledger::mutates(route, &json!({}))})
    }

    fn who(principal: &str) -> Value {
        json!({"principal": principal, "principal_kind": "human"})
    }

    fn run(vae: &mut Vae, r: Value) -> Result<Value, BpaError> {
        call(vae, &r).map(|v| v["answer"].clone())
    }

    #[test]
    fn routes_map_to_operations_and_refuse_context_members() {
        assert_eq!(
            find("POST", "/tasks/claim/").map(|r| r.op),
            Some("task_claim")
        );
        assert!(find("DELETE", "tasks").is_none());
        for r in ROUTES {
            assert!(!permission(r.op).is_empty());
            assert_eq!(
                ROUTES
                    .iter()
                    .filter(|x| x.method == r.method && x.path == r.path)
                    .count(),
                1
            );
        }
        let none = HashMap::new();
        let e = input_of(
            find("POST", "tasks").expect("route"),
            &none,
            br#"{"principal": "x"}"#,
        )
        .expect_err("context member");
        assert_eq!(e.code, "LOGIC.PARAMETER_FORBIDDEN");
        // acting for another principal is stated on a claim, nowhere else
        let obo = br#"{"task_id": "t", "on_behalf_of": "x"}"#;
        assert!(input_of(find("POST", "tasks/claim").expect("route"), &none, obo).is_ok());
        let e = input_of(find("POST", "tasks/release").expect("route"), &none, obo)
            .expect_err("on_behalf_of");
        assert_eq!(e.code, "LOGIC.PARAMETER_FORBIDDEN");
        let q: HashMap<String, String> = [
            ("subject_kind", "pending_change"),
            ("subject_id", "p1"),
            ("limit", "5"),
        ]
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
        let i = input_of(find("GET", "tasks").expect("route"), &q, b"").expect("input");
        assert_eq!(
            i,
            json!({"subject": {"kind": "pending_change", "id": "p1"}, "limit": 5})
        );
    }

    #[test]
    fn a_task_goes_through_the_routes_as_the_session_principal() {
        let (mut vae, clock, rec) = vae();
        let t = run(
            &mut vae,
            request(
                "POST",
                "tasks",
                who(ANN),
                &[],
                json!({"task_type": "review",
                "assignee": {"principal": BOB}, "due_at": "2026-03-14T09:00:00.000000Z",
                "escalation": [{"after": "P1D", "action": "notify", "to": ANN}]}),
            ),
        )
        .expect("create");
        let id = t["task_id"].as_str().expect("id").to_string();
        assert_eq!(t["created_by"], ANN);
        // the inbox of the assignee, not of the creator
        let inbox = run(
            &mut vae,
            request("GET", "inbox", who(BOB), &[], Value::Null),
        )
        .expect("inbox");
        assert_eq!(inbox["counts"]["total"], 1);
        let inbox = run(
            &mut vae,
            request("GET", "inbox", who(ANN), &[], Value::Null),
        )
        .expect("inbox");
        assert_eq!(inbox["counts"]["total"], 0);
        // a claim by the wrong principal is the kernel's denial
        let e = run(
            &mut vae,
            request("POST", "tasks/claim", who(ANN), &[], json!({"task_id": id})),
        )
        .expect_err("not eligible");
        assert_eq!(e.code, "IAM.DENIED");
        let c = run(
            &mut vae,
            request("POST", "tasks/claim", who(BOB), &[], json!({"task_id": id})),
        )
        .expect("claim");
        assert_eq!(c["owner"], BOB);
        // the mutation is a recorded process of the caller on the channel `api`
        let h = run(
            &mut vae,
            request(
                "GET",
                "tasks/history",
                who(BOB),
                &[("task_id", &id)],
                Value::Null,
            ),
        )
        .expect("history");
        assert_eq!(h["items"][1]["author"], BOB);

        // a scoped credential needs the permission of the route
        let mut scoped = who(BOB);
        scoped["grants"] = json!(["task.read", "read"]);
        let e = run(
            &mut vae,
            request(
                "POST",
                "tasks/release",
                scoped.clone(),
                &[],
                json!({"task_id": id}),
            ),
        )
        .expect_err("no task.work");
        assert_eq!(
            (e.code, e.details.expect("details")["permission"].clone()),
            ("IAM.DENIED", json!("task.work"))
        );
        run(
            &mut vae,
            request(
                "GET",
                "tasks/item",
                scoped,
                &[("task_id", &id)],
                Value::Null,
            ),
        )
        .expect("read");

        // the job: overdue at the due time, the notification a day later, each once
        assert_eq!(tick(&mut vae).expect("tick")["applied"], json!([]));
        clock.set("2026-03-15T09:00:00.000000Z");
        let r = tick(&mut vae).expect("tick");
        let actions: Vec<&str> = r["applied"]
            .as_array()
            .expect("applied")
            .iter()
            .filter_map(|a| a["action"].as_str())
            .collect();
        assert_eq!(actions, ["overdue", "notify"]);
        assert_eq!(tick(&mut vae).expect("tick")["applied"], json!([]));
        let released = rec.effects.lock().expect("effects");
        let types: Vec<&str> = released.iter().filter_map(|e| e["type"].as_str()).collect();
        assert_eq!(
            types,
            ["TaskCreated", "TaskClaimed", "TaskOverdue", "TaskEscalated"]
        );
        assert_eq!(released[3]["payload"]["to"], ANN);
    }

    /// DEC-121 item 1d: the node counts the work timers it applies on a VAE whoever ticks
    /// — the leader's loop or a run of the due work on request —, so the counts a run
    /// reports since a snapshot (`run.timers` of `POST clock`) do not depend on which of
    /// the two came first.
    #[test]
    fn the_work_timers_a_node_applies_are_counted_whoever_ticks() {
        use crate::server::host_call;
        let (mut vae, clock, _rec) = vae();
        let counts =
            |vae: &mut Vae| host_call(vae, "host.work_counts", &json!({})).expect("counts");
        let since = counts(&mut vae);
        run(
            &mut vae,
            request(
                "POST",
                "tasks",
                who(ANN),
                &[],
                json!({"task_type": "review",
                "assignee": {"principal": BOB}, "due_at": "2026-03-14T09:00:00.000000Z",
                "escalation": [{"after": "P1D", "action": "notify", "to": ANN}]}),
            ),
        )
        .expect("create");
        // nothing is due: a tick counts nothing
        host_call(&mut vae, "host.work_tick", &json!({})).expect("tick");
        assert_eq!(counts(&mut vae), since);
        // the clock moves; the leader's loop ticks before the run on request does
        clock.set("2026-03-15T09:00:00.000000Z");
        let leader = host_call(&mut vae, "host.work_tick", &json!({})).expect("leader tick");
        assert_eq!(leader["applied"].as_array().map(Vec::len), Some(2));
        let own = host_call(&mut vae, "host.work_tick", &json!({})).expect("own tick");
        assert_eq!(own["applied"], json!([]), "a timer is applied once");
        let now = counts(&mut vae);
        let delta = |k: &str| now[k].as_u64().expect(k) - since[k].as_u64().expect(k);
        assert_eq!((delta("applied"), delta("fired")), (2, 0), "{now}");
    }

    /// PH-3 step 6b (DEC-124): a principal has its role in the tenant's identity; the
    /// Server states the role of a principal acted for (`acted_for`), and the kernel's
    /// directory then gives it for the eligibility of the delegate.
    #[test]
    fn a_delegate_works_a_task_of_the_role_of_the_principal_acted_for() {
        let (mut vae, _clock, _rec) = vae();
        let t = run(
            &mut vae,
            request(
                "POST",
                "tasks",
                who(ANN),
                &[],
                json!({"task_type": "review", "assignee": {"role": "desk.lead"}}),
            ),
        )
        .expect("task");
        let id = t["task_id"].as_str().expect("task id").to_string();
        run(
            &mut vae,
            request(
                "POST",
                "delegations",
                who(ANN),
                &[],
                json!({"delegate": BOB}),
            ),
        )
        .expect("delegation");
        let claim = || {
            request(
                "POST",
                "tasks/claim",
                who(BOB),
                &[],
                json!({"task_id": id, "on_behalf_of": ANN}),
            )
        };
        // the kernel's directory does not know the role of the delegator
        let e = run(&mut vae, claim()).expect_err("not eligible");
        assert_eq!(e.code, "IAM.DENIED", "{e:?}");
        // the Server states it from the identity
        let mut r = claim();
        r["acted_for"] = json!({"did": ANN, "roles": ["desk.lead"]});
        let c = run(&mut vae, r).expect("claim");
        assert_eq!(
            (c["owner"].as_str(), c["on_behalf_of"].as_str()),
            (Some(BOB), Some(ANN))
        );
        // the entry keeps the clearances it had and follows the identity
        let entry = vae.engine_mut().directory_entry(ANN).expect("entry");
        assert_eq!(
            entry,
            Some(json!({"did": ANN, "clearances": ["internal"], "roles": ["desk.lead"]}))
        );
        vae.call(
            "principal",
            &json!({"did": ANN, "clearances": ["confidential"], "roles": ["desk.lead"]}),
        )
        .expect("clearance");
        crate::ledger::acted_for(&mut vae, &json!({"acted_for": {"did": ANN, "roles": []}}))
            .expect("sync");
        let entry = vae.engine_mut().directory_entry(ANN).expect("entry");
        assert_eq!(
            entry,
            Some(json!({"did": ANN, "clearances": ["confidential"], "roles": []}))
        );
    }

    #[test]
    fn a_principal_manages_its_own_delegations() {
        let (mut vae, _, _) = vae();
        let d = run(
            &mut vae,
            request(
                "POST",
                "delegations",
                who(ANN),
                &[],
                json!({"delegate": BOB,
            "until": "2026-04-01T00:00:00.000000Z"}),
            ),
        )
        .expect("delegation");
        assert_eq!(
            (d["delegator"].as_str(), d["delegate"].as_str()),
            (Some(ANN), Some(BOB))
        );
        // nobody delegates another principal's authority
        let e = run(
            &mut vae,
            request(
                "POST",
                "delegations",
                who(BOB),
                &[],
                json!({"delegator": ANN,
            "delegate": BOB}),
            ),
        )
        .expect_err("not the delegator");
        assert_eq!(e.code, "IAM.DENIED");
        // each party lists it; a third principal sees nothing
        for p in [ANN, BOB] {
            let l = run(
                &mut vae,
                request("GET", "delegations", who(p), &[], Value::Null),
            )
            .expect("list");
            assert_eq!(l["delegations"].as_array().map(Vec::len), Some(1), "{p}");
            assert_eq!(l["delegations"][0]["state"], "in_force");
        }
        let other = "did:ubos:acme:01900000-0000-7000-8000-000000000023";
        let l = run(
            &mut vae,
            request("GET", "delegations", who(other), &[], Value::Null),
        )
        .expect("list");
        assert_eq!(l["delegations"], json!([]));
        let e = run(
            &mut vae,
            request(
                "GET",
                "delegations",
                who(other),
                &[("delegator", ANN)],
                Value::Null,
            ),
        )
        .expect_err("another principal's delegations");
        assert_eq!(e.code, "IAM.DENIED");
        // the access review: a scoped credential with delegation.admin lists them all
        let mut reviewer = who(other);
        reviewer["grants"] = json!(["delegation.read", "delegation.admin"]);
        let l = run(
            &mut vae,
            request(
                "GET",
                "delegations",
                reviewer,
                &[("history", "true")],
                Value::Null,
            ),
        )
        .expect("review");
        assert_eq!(l["delegations"].as_array().map(Vec::len), Some(1));
        // the delegate acts for the delegator through the claim route
        let t = run(
            &mut vae,
            request(
                "POST",
                "tasks",
                who(other),
                &[],
                json!({"task_type": "review",
            "assignee": {"principal": ANN}}),
            ),
        )
        .expect("create");
        let c = run(
            &mut vae,
            request(
                "POST",
                "tasks/claim",
                who(BOB),
                &[],
                json!({"task_id": t["task_id"],
            "on_behalf_of": ANN}),
            ),
        )
        .expect("claim for Ann");
        assert_eq!(
            (c["owner"].as_str(), c["on_behalf_of"].as_str()),
            (Some(BOB), Some(ANN))
        );
        let r = run(
            &mut vae,
            request(
                "POST",
                "delegations/revoke",
                who(ANN),
                &[],
                json!({"delegate": BOB}),
            ),
        )
        .expect("revoke");
        assert!(r["revoked_at"].is_string());
    }
}

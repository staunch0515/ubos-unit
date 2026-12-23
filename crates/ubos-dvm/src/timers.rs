//! Work timers of the kernel (PH-2 step 6d, DEC-105; DSN-DVM-751, -752; IF-DVM-034;
//! DSN-NOD-227; findings W-2, W-3 and W-4 of PH-2 step 4).
//!
//! - **Rows of a commit (W-2).** The timers and the correlation keys of a work item are
//!   written in the flush of the commit that writes the item ([`commit_hook`]): for a
//!   task its due time and the steps of its escalation chain, for a workflow instance the
//!   due time of every waiting timer step (the step of the row is the number of the
//!   token), the correlation key of every waiting event step and, when a token waits for
//!   nothing, a resume timer (step 0) due at once. A commit of the platform may carry the
//!   event records it settles (`work_events`).
//! - **Leases (W-3).** A host scheduler claims the timers due with `timers_claim`: each
//!   claimed row is leased to the holder until the lease ends and carries a fencing token
//!   that grows with every claim. `timer_fire` applies one timer: the step of a task's
//!   escalation, the timer of a workflow step or the resumption of an instance. A timer
//!   is applied exactly once whatever the number of claims, because applying it is a
//!   commit on the version of the item that was read, and that commit replaces the rows
//!   of the item. `timers_run` claims and fires in one call (the job of DSN-NOD-227).
//! - **Calendars (W-4; STD-TXN-091 since 1.0-rc11, WF-1).** The commit of a business
//!   calendar evaluates again the due rules that may read it
//!   ([`Engine::calendar_changed`]): those of the waiting timer steps on the branch of
//!   the commit and those of the active tasks of that branch (a task belongs to the
//!   branch its subject names, to `main` without one). A calendar written by an action
//!   step of a workflow is followed after the commit of the step
//!   ([`Engine::wf_step_held`]; finding K11-11 of PH-2 step 7).

use crate::stateful::{Engine, SYSTEM_MARK};
use crate::tasks::{NAMESPACE, TASK_CLASS};
use crate::workflows::{DEFINITION_CLASS, INSTANCE_CLASS, check_definition, token_number};
use serde_json::{Value, json};
use ubos_store::WorkRows;
use ubos_types::{BpaError, canonical};
use ubos_version::{Repo, Tx};

/// The member of a platform commit that carries the event records it settles.
pub(crate) const EVENTS_MEMBER: &str = "work_events";
/// The default length of a lease, in milliseconds.
pub const LEASE_MS: u64 = 30_000;
/// The default holder of a lease.
pub const HOLDER: &str = "kernel";

fn s<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

/// The runtime rows of a workflow instance in a state: nothing once it ended.
pub(crate) fn instance_rows(iid: &str, body: &Value, now: &str) -> Result<WorkRows, BpaError> {
    let mut rows = WorkRows {
        target: iid.to_string(),
        ..Default::default()
    };
    if body["status"] != "running" {
        return Ok(rows);
    }
    let mut runnable = false;
    for t in body["tokens"].as_array().into_iter().flatten() {
        let Some(n) = s(t, "id").and_then(token_number) else {
            continue;
        };
        let Some(wait) = t.get("wait").filter(|w| w.is_object()) else {
            runnable = true;
            continue;
        };
        if let Some(due) = s(wait, "due") {
            rows.timers.push((n, due.to_string()));
        }
        if let Some(event_type) = s(wait, "event_type") {
            rows.waits.push((
                n,
                event_type.to_string(),
                canonical(wait.get("key").unwrap_or(&Value::Null))?,
                wait["since"].as_u64().unwrap_or_default(),
            ));
        }
    }
    if runnable {
        rows.timers.push((0, now.to_string()));
    }
    Ok(rows)
}

/// The part of a commit that concerns work items (called by `commit_on` for every
/// commit): the declaration check of the workflow definitions written (STD-TXN-090), the
/// runtime rows of the workflow instances and tasks written, and the event records of a
/// platform commit.
pub(crate) fn commit_hook(
    repo: &mut Repo<'_>,
    tx: &mut Tx,
    input: &Value,
    now: &str,
    written: &[(String, String)],
) -> Result<(), BpaError> {
    for (oid, vh) in written {
        let Some(class) = tx.state.objects.get(oid).map(|o| o.class.clone()) else {
            continue;
        };
        let task = class == TASK_CLASS
            && repo
                .reg
                .decl(TASK_CLASS)
                .is_ok_and(|c| c["namespace"] == json!(NAMESPACE));
        // STD-TXN-095 (1.0-rc12): a schedule has the form of `DAT-Schedule`
        if repo.reg.class(&class).is_ok_and(|c| {
            c.linearization
                .iter()
                .any(|x| x == crate::schedules::SCHEDULE_CLASS)
        }) {
            let v = repo.version_in(tx, vh)?;
            if v["tombstone"] != json!(true) {
                crate::schedules::check_schedule(&v["body"])?;
            }
            continue;
        }
        if !(task || class == DEFINITION_CLASS || class == INSTANCE_CLASS) {
            continue;
        }
        let v = repo.version_in(tx, vh)?;
        let dead = v["tombstone"] == json!(true);
        let rows = match class.as_str() {
            DEFINITION_CLASS => {
                if !dead {
                    check_definition(&v["body"])?;
                }
                continue;
            }
            _ if dead => WorkRows {
                target: oid.clone(),
                ..Default::default()
            },
            INSTANCE_CLASS => instance_rows(oid, &v["body"], now)?,
            _ => WorkRows {
                target: oid.clone(),
                timers: crate::tasks::timers_of(&v["body"])?,
                waits: Vec::new(),
            },
        };
        tx.work.rows.push(rows);
    }
    let changes = input["changes"].as_array();
    if let Some(events) = input.get(EVENTS_MEMBER).and_then(Value::as_array)
        && changes
            .is_some_and(|cs| !cs.is_empty() && cs.iter().all(|c| c.get(SYSTEM_MARK).is_some()))
    {
        tx.work.events.extend(events.iter().cloned());
    }
    Ok(())
}

/// Whether a commit that wrote objects of these classes wrote a business calendar.
pub(crate) fn writes_calendar(reg: &ubos_model::Registry, classes: &[String]) -> bool {
    classes.iter().any(|c| {
        c == crate::money::CALENDAR_CLASS
            || reg.class(c).is_ok_and(|k| {
                k.linearization
                    .iter()
                    .any(|l| l == crate::money::CALENDAR_CLASS)
            })
    })
}

/// Keep the failures of the node, drop the others.
fn storage_only(r: Result<Value, BpaError>) -> Result<(), BpaError> {
    match r {
        Err(e) if e.code.starts_with("NOD.") => Err(e),
        _ => Ok(()),
    }
}

impl Engine {
    /// `timers_claim {limit?, lease_ms?, holder?}` (IF-DVM-034): claim the work timers due
    /// at the clock that no lease holds, earliest first (`n` is another name of `limit`).
    /// Returns `{timers: [{id, branch, target, step, due_at, token, holder,
    /// lease_until}]}`; `token` fences an earlier holder of the same timer.
    pub fn timers_claim(&mut self, i: &Value) -> Result<Value, BpaError> {
        let limit = i
            .get("limit")
            .or_else(|| i.get("n"))
            .and_then(Value::as_u64)
            .unwrap_or(1000) as usize;
        let now = self.now.clone();
        // nothing due: no write
        if self.store.due_work_timers(&now, 1)?.is_empty() {
            return Ok(json!({"timers": []}));
        }
        let lease = i
            .get("lease_ms")
            .and_then(Value::as_u64)
            .unwrap_or(LEASE_MS);
        let until =
            crate::workflows::shift(&now, &format!("PT{}.{:03}S", lease / 1000, lease % 1000), 1)?;
        let holder = s(i, "holder").unwrap_or(HOLDER);
        let mut timers = self.store.claim_work_timers(&now, holder, &until, limit)?;
        for t in timers.iter_mut() {
            t["id"] = json!(format!(
                "{}:{}:{}",
                s(t, "branch").unwrap_or("main"),
                s(t, "target").unwrap_or_default(),
                t["step"]
            ));
        }
        Ok(json!({"timers": timers}))
    }

    /// `timer_fire {branch?, target, step, token?}`: apply one work timer that is due.
    /// With `token`, the timer is applied only while the caller's claim is the latest.
    /// Returns `{fired, …}`; a timer whose item moved on is dropped (`fired: false`).
    pub fn timer_fire(&mut self, i: &Value) -> Result<Value, BpaError> {
        let branch = s(i, "branch").unwrap_or("main").to_string();
        let target = s(i, "target").unwrap_or_default().to_string();
        let step = i["step"].as_u64().unwrap_or_default();
        let step32 = u32::try_from(step).unwrap_or(u32::MAX);
        let row = self.store.work_timers(&target)?.into_iter().find(|t| {
            s(t, "branch").unwrap_or("main") == branch && t["step"].as_u64() == Some(step)
        });
        let Some(row) = row else {
            return Ok(json!({"fired": false, "reason": "no timer"}));
        };
        if i.get("token")
            .is_some_and(|t| !t.is_null() && *t != row["token"])
        {
            return Ok(json!({"fired": false, "reason": "claimed again"}));
        }
        if s(&row, "due_at").is_some_and(|d| d > self.now.as_str()) {
            return Ok(json!({"fired": false, "reason": "not due"}));
        }
        let class = match self.object_view(&branch, &json!({}), &target) {
            Ok((o, ..)) => Some(o.class),
            Err(e) if e.code == "IAM.NOT_FOUND" => None,
            Err(e) => return Err(e),
        };
        match class.as_deref() {
            Some(INSTANCE_CLASS) => {
                let fired = if step == 0 {
                    // resume: the instance has a token that waits for nothing
                    self.wf_run(&branch, &target)?;
                    true
                } else {
                    self.wf_fire(&branch, &target, &format!("t{step}"))?
                };
                // a firing commit replaced the rows of the instance; a timer that is
                // still there with this claim has nothing left to do
                let left = self.store.work_timers(&target)?.into_iter().any(|t| {
                    s(&t, "branch").unwrap_or("main") == branch
                        && t["step"].as_u64() == Some(step)
                        && t["token"] == row["token"]
                        && t["due_at"] == row["due_at"]
                });
                if left {
                    self.store.remove_work_timer_on(&branch, &target, step32)?;
                }
                Ok(json!({"fired": fired, "kind": "workflow", "branch": branch,
                    "instance": target, "step": step}))
            }
            Some(c) if crate::sagas::is_saga(&self.registry, c) => {
                // the timeout of the current attempt or the resumption of a saga no
                // execution advanced (STD-TXN-081, DSN-NOD-230): both resume the saga,
                // whose transitions replace its rows
                let fired = self.saga_timer(&branch, &target)?;
                Ok(json!({"fired": fired, "kind": "saga", "branch": branch,
                    "saga": target, "step": step}))
            }
            Some(TASK_CLASS) if branch == crate::tasks::BRANCH => {
                let ctx = json!({"process": {"kind": "schedule", "trigger": {"type": "schedule"}}});
                let applied = self.escalate_timer(&ctx, &row)?;
                Ok(json!({"fired": applied.is_some(), "kind": "task", "applied": applied}))
            }
            _ => {
                self.store.remove_work_timer_on(&branch, &target, step32)?;
                Ok(json!({"fired": false, "reason": "no work item"}))
            }
        }
    }

    /// `timers_run {limit?, lease_ms?, holder?}` (DSN-NOD-227): claim the timers due and
    /// apply each. Returns `{applied, fired, failed, more}`: the escalation steps applied
    /// to tasks, the workflow timers fired, the timers whose item failed (they stay leased
    /// and are tried again when the lease ends) and whether timers are still due.
    pub fn timers_run(&mut self, i: &Value) -> Result<Value, BpaError> {
        let limit = i.get("limit").and_then(Value::as_u64).unwrap_or(1000);
        let mut claim = i.clone();
        claim["limit"] = json!(limit);
        let timers = self.timers_claim(&claim)?["timers"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let more = timers.len() as u64 >= limit;
        let (mut applied, mut fired, mut failed) = (Vec::new(), Vec::new(), Vec::new());
        for t in timers {
            match self.timer_fire(&t) {
                Ok(r) if r["kind"] == "task" => {
                    if !r["applied"].is_null() {
                        applied.push(r["applied"].clone());
                    }
                }
                Ok(r) if r["fired"] == json!(true) => fired.push(r),
                Ok(_) => {}
                Err(e) if e.code.starts_with("NOD.") => return Err(e),
                Err(e) => failed.push(json!({"branch": t["branch"], "target": t["target"],
                    "step": t["step"], "code": e.code})),
            }
        }
        Ok(json!({"applied": applied, "fired": fired, "failed": failed, "more": more}))
    }

    /// After a commit that wrote a business calendar, evaluate again the due rules of the
    /// work items with timers: those of the waiting timer steps of the workflow instances
    /// on the branch of the commit (STD-TXN-091 since 1.0-rc11, finding WF-1), and those
    /// of the active tasks of that branch (finding W-4 of step 4; finding K11-4). A rule
    /// that fails now keeps its due time: the commit of the calendar has been made.
    ///
    /// While a workflow step runs, the evaluation waits for the commit of the step
    /// (finding K11-11 of PH-2 step 7): the step writes its instance on the version it
    /// read, and a recomputation in between would move that version.
    pub(crate) fn calendar_changed(&mut self, branch: &str) -> Result<(), BpaError> {
        if let Some(held) = self.calendar_hold.as_mut() {
            held.insert(branch.to_string());
            return Ok(());
        }
        if self
            .store
            .due_work_timers("9999-12-31T23:59:59.999999Z", 1)?
            .is_empty()
        {
            return Ok(());
        }
        if self
            .registry
            .decl(TASK_CLASS)
            .is_ok_and(|c| c["namespace"] == json!(NAMESPACE))
        {
            storage_only(self.recompute_due_on(&json!({}), Some(branch)))?;
        }
        storage_only(self.recompute_workflow_due(&json!({"branch": branch})))
    }
}

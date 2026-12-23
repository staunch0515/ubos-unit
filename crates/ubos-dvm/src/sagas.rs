//! Sagas (PH-2 step 6c, DEC-105; STD-TXN-080, STD-TXN-081; DSN-DVM-564…566, DSN-NOD-230;
//! FR-TXN-061…064).
//!
//! A saga is an object of the genesis class `Saga` (`DAT-Saga`): named steps, each a port
//! call with an optional compensation, and the state its execution writes. This module
//! holds its declaration check, the execution (`run_saga`), the outcome records of its
//! step processes, its timeouts and its monitoring.
//!
//! - **Outcomes (S-2).** The outcome of every step process and compensation process —
//!   `ok`, `error` or `timed_out` — is recorded once under the key `(branch, saga, step,
//!   attempt, phase)` in the store (`Store::saga_outcome`). The `ok` outcome of a process
//!   that commits is written in the flush of its commit ([`commit_hook`]), so the effect
//!   and its outcome are one storage transaction. The execution acts on recorded outcomes
//!   only, and an invocation under a key that has an outcome runs nothing
//!   (`Engine::saga_taken`). The key contains the branch, because the state of a saga is
//!   the state of its object on one branch.
//! - **Transitions (S-5).** Every transition is a commit of the kernel on the head of the
//!   saga object as base. An execution whose commit conflicts reads the saga again; two
//!   executions of one saga (a restarted node and a slow one) therefore make each
//!   transition once, and the key keeps a step process from taking effect twice.
//! - **Timeouts (S-1, S-4, S-6).** The commit that makes an attempt the current one writes,
//!   in its flush, a work timer of the saga (step [`TIMEOUT_STEP`]) due when the timeout of
//!   the step passes; the timeout of a step also holds for each attempt of its
//!   compensation. A step without `timeout` has none: this is the documented default of
//!   this implementation. When the timer is due and the key has no outcome, the execution
//!   first records `timed_out` under the key — which fences the attempt: the flush of a
//!   step process that would still commit fails, and the process does nothing — and then
//!   acts as the step declares (`on_timeout`: `fail` or `escalate`).
//! - **Resumption (DSN-NOD-230).** A saga that runs has a second work timer (step
//!   [`RESUME_STEP`]) due [`RESUME_MS`] after its last transition. The timer job of the
//!   host (`timers_run`, DSN-NOD-227) claims due timers under leases and resumes the saga
//!   (`Engine::saga_timer`): after a node failure another node continues it. The lease is
//!   an optimisation; safety rests on the base of the transitions and on the outcome keys.
//!   A saga that waits for the pending change of its current attempt keeps no resume
//!   timer that is due (finding K11-10 of PH-2 step 7): the timer stands at the expiry of
//!   the pending change, and the end of the pending change makes it due at once. An end
//!   that only a read discovers — a pending change invalidated by a moved base — resumes
//!   the saga at that read, at the latest at the expiry or at the timeout of the attempt.
//! - **Monitoring (FR-TXN-064).** `sagas` lists the sagas of a branch by status, age and
//!   failing step with a `stuck` mark; `saga_resolve` retries, skips or cancels the step a
//!   saga failed or escalated on, as a recorded transition with principal and reason.

use crate::stateful::{Engine, SYSTEM_MARK};
use crate::workflows::{MAX_STEPS, derived_uuid, shift};
use serde_json::{Map, Value, json};
use ubos_store::WorkRows;
use ubos_types::BpaError;
use ubos_version::{Repo, Tx};

/// The genesis class of sagas.
pub const SAGA_CLASS: &str = "Saga";
/// The members of a saga that only its execution writes (STD-TXN-080).
pub const SAGA_STATE: &[&str] = &[
    "status",
    "completed",
    "compensated",
    "current",
    "error",
    "log",
];
/// The states in which a saga has ended.
pub const SAGA_END: &[&str] = &["completed", "compensated", "failed", "escalated"];
/// The error code of an attempt whose timeout passed (STD-TXN-081).
pub const TIMED_OUT: &str = "FLOW.STEP_TIMED_OUT";
/// The work timer of a running saga that resumes it when no execution advanced it.
pub const RESUME_STEP: u32 = 0;
/// The work timer of the timeout of the current attempt.
pub const TIMEOUT_STEP: u32 = 1;
/// The time after the last transition of a running saga at which the timer job resumes
/// it, in milliseconds.
pub const RESUME_MS: u64 = 30_000;
/// The member of a process that carries the outcome its commit records; set by the
/// kernel only (`versioning::process` removes it from a caller's process).
pub(crate) const OUTCOME_MEMBER: &str = "saga_outcome";

/// True for the class `Saga` and every class below it (STD-TXN-080 since 1.0-rc11,
/// finding SG-4): an object of such a class is a saga.
pub(crate) fn is_saga(reg: &ubos_model::Registry, class: &str) -> bool {
    class == SAGA_CLASS
        || reg
            .class(class)
            .is_ok_and(|c| c.linearization.iter().any(|l| l == SAGA_CLASS))
}

fn s<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

fn incomplete(m: &str) -> BpaError {
    BpaError::new("MODEL.DECLARATION_INCOMPLETE", m)
}

fn invalid(m: &str) -> BpaError {
    BpaError::new("MODEL.INVALID_VALUE", m)
}

fn not_found() -> BpaError {
    BpaError::new("IAM.NOT_FOUND", "unknown Saga")
}

fn present(v: Option<&Value>) -> bool {
    v.is_some_and(|x| !x.is_null())
}

fn names(v: &Value, k: &str) -> Vec<String> {
    v[k].as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect()
}

fn list(v: &Value, k: &str) -> Vec<Value> {
    v[k].as_array().cloned().unwrap_or_default()
}

fn status_of(body: &Value) -> &str {
    s(body, "status").unwrap_or("pending")
}

fn step_of<'a>(body: &'a Value, name: &str) -> Option<&'a Value> {
    body["steps"]
        .as_array()?
        .iter()
        .find(|x| s(x, "name") == Some(name))
}

/// A step attempt timed out: its timeout passed, or its process ended by a limit
/// termination (STD-TXN-080).
fn timed_out(kind: &str, code: &str) -> bool {
    kind == "timed_out" || code == "LOGIC.LIMIT_EXCEEDED"
}

/// `DAT-Saga` (STD-TXN-080, -081): named steps, each a port call with an optional
/// compensation, a timeout and its action.
pub fn check_saga(b: &Value) -> Result<(), BpaError> {
    let steps = b["steps"]
        .as_array()
        .filter(|l| !l.is_empty())
        .ok_or_else(|| incomplete("a saga lists its steps"))?;
    let mut seen = std::collections::BTreeSet::new();
    for st in steps {
        let name = s(st, "name").filter(|_| st.is_object());
        if !name.is_some_and(|n| seen.insert(n.to_string())) {
            return Err(invalid("saga steps have unique names"));
        }
        for k in ["process", "compensation"] {
            let spec = st.get(k).filter(|v| !v.is_null());
            if spec.is_none() && k == "compensation" {
                continue;
            }
            let ok = spec.is_some_and(|c| {
                c.is_object()
                    && c["target"].is_string()
                    && c["port"].is_string()
                    && c.get("params").is_none_or(|p| p.is_null() || p.is_object())
            });
            if !ok {
                return Err(incomplete(&format!(
                    "a saga step {k} is {{target, port, params}}"
                )));
            }
            // 1.0-rc11 (finding SG-5): a step process may run as a deferring request
            if spec.is_some_and(|c| {
                c.get("defer")
                    .is_some_and(|d| !d.is_null() && !d.is_boolean())
            }) {
                return Err(invalid("defer is a boolean"));
            }
        }
        if let Some(t) = st.get("timeout").filter(|v| !v.is_null()) {
            let us = t
                .as_str()
                .map(ubos_expr::value::parse_duration)
                .transpose()?;
            if us.is_none_or(|u| u <= 0) {
                return Err(invalid("the timeout of a saga step is a positive duration"));
            }
        }
        if !matches!(
            st.get("on_timeout").filter(|v| !v.is_null()),
            None | Some(Value::String(_))
        ) || !matches!(s(st, "on_timeout").unwrap_or("fail"), "fail" | "escalate")
        {
            return Err(invalid("on_timeout is fail or escalate"));
        }
    }
    if !matches!(
        b.get("recovery").filter(|v| !v.is_null()),
        None | Some(Value::String(_))
    ) || !matches!(
        s(b, "recovery").unwrap_or("backward"),
        "backward" | "forward"
    ) {
        return Err(invalid("recovery is backward or forward"));
    }
    if let Some(m) = b.get("max_attempts").filter(|v| !v.is_null())
        && m.as_u64().is_none_or(|n| n < 1)
    {
        return Err(invalid("max_attempts is a positive integer"));
    }
    Ok(())
}

/// STD-TXN-080: the state of a saga is written by its execution only. `ch` is a change
/// on an object of `class`; the execution marks its changes as the platform's.
pub(crate) fn guard(reg: &ubos_model::Registry, class: &str, ch: &Value) -> Result<(), BpaError> {
    if is_saga(reg, class)
        && ch.get(SYSTEM_MARK) != Some(&json!(true))
        && ch
            .get("body")
            .and_then(Value::as_object)
            .is_some_and(|b| SAGA_STATE.iter().any(|k| b.contains_key(*k)))
    {
        return Err(BpaError::new(
            "FLOW.STATE_DIRECT_WRITE",
            "the state of a saga is written by its execution",
        ));
    }
    Ok(())
}

/// The work timers of a saga in a state: none unless it runs.
fn timers_of(
    repo: &mut Repo<'_>,
    tx: &Tx,
    input: &Value,
    oid: &str,
    body: &Value,
    now: &str,
) -> Result<Vec<(u32, String)>, BpaError> {
    if !matches!(status_of(body), "running" | "compensating") {
        return Ok(Vec::new());
    }
    let resume = format!("PT{}.{:03}S", RESUME_MS / 1000, RESUME_MS % 1000);
    let mut timers = vec![(RESUME_STEP, shift(now, &resume, 1)?)];
    let cur = &body["current"];
    let timeout = s(cur, "step")
        .and_then(|n| step_of(body, n))
        .and_then(|st| s(st, "timeout"));
    if let Some(timeout) = timeout {
        // the timeout runs from the commit that made the attempt the current one: a
        // commit that leaves the current attempt as it was keeps its start
        let base = input["changes"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|c| s(c, "object_id") == Some(oid))
            .and_then(|c| s(c, "base"));
        let mut started = None;
        if let Some(base) = base {
            let before = repo.version_in(tx, base)?["body"].clone();
            let old = s(&before["current"], "step")
                .and_then(|n| step_of(&before, n))
                .and_then(|st| s(st, "timeout"));
            if before["current"] == *cur
                && let Some(old) = old
            {
                let due = repo.store.work_timers(oid)?.into_iter().find(|t| {
                    s(t, "branch").unwrap_or("main") == tx.branch
                        && t["step"].as_u64() == Some(u64::from(TIMEOUT_STEP))
                });
                if let Some(due) = due.as_ref().and_then(|t| s(t, "due_at")) {
                    started = Some(shift(due, old, -1)?);
                }
            }
        }
        let started = started.unwrap_or_else(|| now.to_string());
        timers.push((TIMEOUT_STEP, shift(&started, timeout, 1)?));
    }
    Ok(timers)
}

/// The part of a commit that concerns sagas (called by `commit_on` for every commit): the
/// declaration check of the sagas written and its warnings (STD-TXN-080, -081), the work
/// timers of the sagas written, and the outcome the process of the commit records under
/// its key. Returns the warnings.
pub(crate) fn commit_hook(
    repo: &mut Repo<'_>,
    tx: &mut Tx,
    process: &Value,
    input: &Value,
    now: &str,
    written: &[(String, String)],
) -> Result<Vec<Value>, BpaError> {
    let mut warnings = Vec::new();
    for (oid, vh) in written {
        if !tx
            .state
            .objects
            .get(oid)
            .is_some_and(|o| is_saga(repo.reg, &o.class))
        {
            continue;
        }
        let v = repo.version_in(tx, vh)?;
        let body = &v["body"];
        let dead = v["tombstone"] == json!(true);
        if !dead {
            check_saga(body)?;
            // finding S-6: under backward recovery a step without a compensation that
            // another step follows keeps its effect when the saga ends `compensated`
            if s(body, "recovery").unwrap_or("backward") == "backward" {
                let steps = list(body, "steps");
                for st in steps.iter().take(steps.len().saturating_sub(1)) {
                    if !present(st.get("compensation")) {
                        warnings.push(json!({"code": "MODEL.DECLARATION_INCOMPLETE",
                            "object_id": oid, "name": st["name"], "severity": "warning",
                            "message": "the step has no compensation and another step follows it"}));
                    }
                }
            }
        }
        // a saga that never ran has no rows, and none is written for it
        if dead || present(body.get("status")) {
            let timers = match dead {
                true => Vec::new(),
                false => timers_of(repo, tx, input, oid, body, now)?,
            };
            tx.work.rows.push(WorkRows {
                target: oid.clone(),
                timers,
                waits: Vec::new(),
            });
        }
    }
    // STD-TXN-081: the outcome of a step process is recorded in the commit of its effect
    if let Some(o) = process.get(OUTCOME_MEMBER).filter(|o| o.is_object()) {
        let mut o = o.clone();
        o["cseq"] = json!(tx.cseq);
        o["recorded_at"] = json!(now);
        tx.work.outcomes.push(o);
    }
    Ok(warnings)
}

/// The key `{branch, saga, step, attempt, phase}` of a step process (STD-TXN-081), or
/// `None` for a process that belongs to no saga.
pub(crate) fn key_of(branch: &str, p: &Value) -> Result<Option<Value>, BpaError> {
    let Some(saga) = p.get("saga").filter(|v| !v.is_null()) else {
        return Ok(None);
    };
    let st = &p["saga_step"];
    let ok = saga.is_string()
        && st.is_object()
        && st["step"].is_string()
        && st["attempt"].as_u64().is_some_and(|a| a >= 1)
        && matches!(s(st, "phase"), Some("forward" | "compensate"));
    if !ok {
        return Err(invalid("saga_step is {step, attempt, phase}"));
    }
    Ok(Some(
        json!({"branch": branch, "saga": saga, "step": st["step"],
        "attempt": st["attempt"], "phase": st["phase"]}),
    ))
}

/// An outcome record under `key`.
pub(crate) fn outcome(key: &Value, kind: &str, detail: Value, process: Option<&str>) -> Value {
    let mut o = key.clone();
    o["outcome"] = json!(kind);
    match kind {
        "ok" => o["result"] = detail,
        _ => o["code"] = detail,
    }
    if let Some(p) = process {
        o["process_id"] = json!(p);
    }
    o
}

/// The answer to an invocation under a key that has an outcome: the process does nothing.
pub(crate) fn taken(rec: &Value) -> Value {
    let kind = s(rec, "outcome").unwrap_or_default();
    let mut out = json!({"result": Value::Null, "attempts": 0, "saga_outcome": {"outcome": kind}});
    if kind == "ok" {
        out["result"] = rec.get("result").cloned().unwrap_or(Value::Null);
    } else {
        out["saga_outcome"]["code"] = rec["code"].clone();
    }
    out
}

/// One invocation of `run_saga`: the commits it may still make and those it made.
struct Run {
    left: Option<u64>,
    commits: u64,
    initiator: Option<String>,
}

impl Run {
    /// Count a commit; true when the run stops here (a simulated crash).
    fn counted(&mut self) -> bool {
        self.commits += 1;
        if let Some(n) = self.left.as_mut() {
            *n -= 1;
            return *n == 0;
        }
        false
    }
}

/// What the invocation of the process of an attempt came to.
enum Called {
    /// The outcome recorded under the key of the attempt: its kind and its result or code.
    Outcome(String, Value),
    /// The run stops after the commit of the process (a simulated crash).
    Interrupted,
    /// The process stored a pending change that has not ended (STD-TXN-081 since
    /// 1.0-rc11, finding SG-5): the attempt has no outcome yet.
    Waiting,
}

/// What a transition of the execution came to.
enum Moved {
    /// The commit was made.
    Done,
    /// The commit was made and the run stops after it.
    Interrupted,
    /// Another execution moved the saga first: read it again.
    Conflict,
}

impl Engine {
    /// The head version and the body of a saga on a branch.
    pub(crate) fn saga_body(
        &mut self,
        branch: &str,
        sid: &str,
    ) -> Result<(String, Value), BpaError> {
        let o = match self.object_view(branch, &json!({}), sid) {
            Ok((o, ..)) if is_saga(&self.registry, &o.class) => o,
            Ok(_) => return Err(not_found()),
            Err(e) if e.code == "IAM.NOT_FOUND" => return Err(not_found()),
            Err(e) => return Err(e),
        };
        let body = self.version_body(&o.head)?;
        Ok((o.head, body))
    }

    /// Commit a transition of a saga on the version it was read from (finding S-5).
    fn saga_set(
        &mut self,
        branch: &str,
        sid: &str,
        head: &str,
        changes: Value,
        run: &mut Run,
    ) -> Result<Moved, BpaError> {
        let mut p = json!({"kind": "kernel"});
        if let Some(i) = &run.initiator {
            p["initiator"] = json!(i);
        }
        let input = json!({"branch": branch, "process": p, "changes": [
            {"op": "update", "object_id": sid, "base": head, "body": changes, SYSTEM_MARK: true}]});
        self.system_write = true;
        let r = self.commit(&input);
        self.system_write = false;
        match r {
            Ok(_) => Ok(match run.counted() {
                true => Moved::Interrupted,
                false => Moved::Done,
            }),
            Err(e) if e.code == "TXN.HEAD_MOVED" => Ok(Moved::Conflict),
            Err(e) => Err(e),
        }
    }

    /// The due time of the timeout of the current attempt of a saga, when it has one.
    fn saga_deadline(&mut self, branch: &str, sid: &str) -> Result<Option<String>, BpaError> {
        Ok(self
            .store
            .work_timers(sid)?
            .into_iter()
            .find(|t| {
                s(t, "branch").unwrap_or("main") == branch
                    && t["step"].as_u64() == Some(u64::from(TIMEOUT_STEP))
            })
            .and_then(|t| s(&t, "due_at").map(str::to_string)))
    }

    /// DSN-NOD-230 (finding K11-10 of PH-2 step 7): a saga that waits for the pending
    /// change of its current attempt keeps no resume timer that is due — the timer job
    /// would claim it in every run and find nothing to do. Its resume timer moves to the
    /// instant the pending change expires, which nobody else reports; the end of the
    /// pending change makes it due at once ([`Engine::saga_wake`]). The timeout of the
    /// attempt keeps its own timer.
    fn saga_park(&mut self, branch: &str, sid: &str, pending: &str) -> Result<(), BpaError> {
        let expires = self
            .store
            .pending_change_rec(pending)?
            .and_then(|r| s(&r, "expires_at").map(str::to_string));
        match expires {
            Some(at) => self.store.set_work_timer_on(branch, sid, RESUME_STEP, &at),
            None => self
                .store
                .remove_work_timer_on(branch, sid, RESUME_STEP)
                .map(|_| ()),
        }
    }

    /// The pending change of the attempt under `key` ended: the saga that waits for it is
    /// resumed by the timer job at once (finding K11-10). Nothing is done for a saga that
    /// moved on or ended, or whose resume timer is already due.
    pub(crate) fn saga_wake(&mut self, key: &Value) -> Result<(), BpaError> {
        let (Some(branch), Some(sid)) = (s(key, "branch"), s(key, "saga")) else {
            return Ok(());
        };
        let body = match self.saga_body(branch, sid) {
            Ok((_, b)) => b,
            Err(e) if e.code.starts_with("NOD.") => return Err(e),
            // the saga or its branch is gone
            Err(_) => return Ok(()),
        };
        let cur = &body["current"];
        if !matches!(status_of(&body), "running" | "compensating")
            || ["step", "attempt", "phase"]
                .iter()
                .any(|k| cur[*k] != key[*k])
        {
            return Ok(());
        }
        let now = self.now.clone();
        let due = self.store.work_timers(sid)?.into_iter().any(|t| {
            s(&t, "branch").unwrap_or("main") == branch
                && t["step"].as_u64() == Some(u64::from(RESUME_STEP))
                && s(&t, "due_at").is_some_and(|d| d <= now.as_str())
        });
        if due {
            return Ok(());
        }
        self.store.set_work_timer_on(branch, sid, RESUME_STEP, &now)
    }

    /// The recorded outcome `(kind, code or result)` of the process under the key of the
    /// current attempt. Without one the process is invoked, unless the timeout of the
    /// attempt has passed: then `timed_out` is recorded under the key first, which fences
    /// the attempt (STD-TXN-081). A process that stored a pending change has no outcome
    /// until the pending change ends: the attempt waits, and its timeout keeps running.
    #[allow(clippy::too_many_arguments)]
    fn saga_call(
        &mut self,
        branch: &str,
        sid: &str,
        spec: &Value,
        step: &str,
        attempt: u64,
        phase: &str,
        run: &mut Run,
    ) -> Result<Called, BpaError> {
        let key = json!({"branch": branch, "saga": sid, "step": step, "attempt": attempt, "phase": phase});
        if self.store.saga_outcome(&key)?.is_none() {
            let now = self.now.clone();
            let due = self
                .saga_deadline(branch, sid)?
                .is_some_and(|d| d.as_str() <= now.as_str());
            if due {
                let mut o = outcome(&key, "timed_out", json!(TIMED_OUT), None);
                o["recorded_at"] = json!(now);
                // when the process recorded its outcome first, the timeout is void
                if self.store.put_saga_outcome(&o)? {
                    // 1.0-rc12 (finding K11-9): the pending change of the attempt ends
                    // with the timeout
                    self.saga_timeout_voids(&key)?;
                }
            } else if let Some(id) = self.saga_waiting(&key)? {
                // the pending change of the attempt has not ended
                self.saga_park(branch, sid, &id)?;
                return Ok(Called::Waiting);
            } else if self.store.saga_outcome(&key)?.is_none() {
                let mut process = json!({"kind": "job", "saga": sid,
                    "saga_step": {"step": step, "attempt": attempt, "phase": phase}});
                if let Some(i) = &run.initiator {
                    process["initiator"] = json!(i);
                }
                if self.services.is_some() {
                    // under a host the process is recorded, linked to its saga (FR-TXN-062)
                    process["process_id"] = json!(derived_uuid(&json!(["ubos.saga.step", key]))?);
                }
                let r = self.execute(&json!({"branch": branch, "target": spec["target"],
                    "port": spec["port"],
                    "params": spec.get("params").filter(|p| !p.is_null()).cloned().unwrap_or(json!({})),
                    "process": process, "defer": spec["defer"] == json!(true)}));
                match r {
                    Ok(out) => {
                        if out.get("cseq").is_some_and(|c| !c.is_null()) && run.counted() {
                            return Ok(Called::Interrupted);
                        }
                        if out.get("pending").is_some_and(|p| !p.is_null()) {
                            if let Some(id) = self.saga_waiting(&key)? {
                                self.saga_park(branch, sid, &id)?;
                            }
                            return Ok(Called::Waiting);
                        }
                    }
                    // a failure of the node is not an outcome of the step
                    Err(e) if e.code.starts_with("NOD.") => return Err(e),
                    Err(e) => {
                        // a process that failed before it ran records its failure here
                        let mut o = outcome(&key, "error", json!(e.code), None);
                        o["recorded_at"] = json!(now);
                        self.store.put_saga_outcome(&o)?;
                    }
                }
            }
        }
        let rec = self.store.saga_outcome(&key)?.ok_or_else(|| {
            BpaError::new(
                "LOGIC.NOT_AVAILABLE",
                "the step process recorded no outcome",
            )
        })?;
        let kind = s(&rec, "outcome").unwrap_or_default().to_string();
        let detail = match kind.as_str() {
            "ok" => rec.get("result").cloned().unwrap_or(Value::Null),
            _ => rec["code"].clone(),
        };
        Ok(Called::Outcome(kind, detail))
    }

    /// Advance a saga until it ends or waits for the pending change of its current attempt;
    /// true when the run was interrupted. Every decision is derived from the saga object
    /// and the recorded outcomes.
    fn saga_loop(&mut self, branch: &str, sid: &str, run: &mut Run) -> Result<bool, BpaError> {
        for _ in 0..MAX_STEPS {
            let (head, b) = self.saga_body(branch, sid)?;
            let status = status_of(&b).to_string();
            let log = list(&b, "log");
            let cur = b["current"].clone();
            let cur_attempt = cur["attempt"].as_u64().unwrap_or(1);
            let attempts = b["max_attempts"].as_u64().unwrap_or(1);
            let done = names(&b, "completed");
            let comped = names(&b, "compensated");
            let order: Vec<String> = list(&b, "steps")
                .iter()
                .filter_map(|x| s(x, "name").map(str::to_string))
                .collect();
            let current = |name: &str, attempt: u64, phase: &str| json!({"step": name, "attempt": attempt, "phase": phase});
            let with = |log: &[Value], entry: &Value| {
                let mut l = log.to_vec();
                l.push(entry.clone());
                Value::Array(l)
            };
            let changes = match status.as_str() {
                "pending" => {
                    json!({"status": "running", "completed": [], "compensated": [], "log": []})
                }
                x if SAGA_END.contains(&x) => return Ok(false),
                "running" => {
                    if done.len() >= order.len() {
                        json!({"status": "completed", "current": null})
                    } else {
                        let name = order[done.len()].clone();
                        let st = step_of(&b, &name).cloned().unwrap_or(Value::Null);
                        if s(&cur, "step") != Some(name.as_str())
                            || s(&cur, "phase") != Some("forward")
                        {
                            json!({"current": current(&name, 1, "forward")})
                        } else {
                            let (kind, res) = match self.saga_call(
                                branch,
                                sid,
                                &st["process"],
                                &name,
                                cur_attempt,
                                "forward",
                                run,
                            )? {
                                Called::Outcome(kind, res) => (kind, res),
                                Called::Interrupted => return Ok(true),
                                Called::Waiting => return Ok(false),
                            };
                            let mut entry = json!({"step": name, "attempt": cur_attempt,
                                "phase": "forward", "outcome": kind});
                            if kind == "ok" {
                                let mut d = done.clone();
                                d.push(name.clone());
                                json!({"completed": d, "current": null, "log": with(&log, &entry)})
                            } else {
                                entry["code"] = res.clone();
                                let code = res.as_str().unwrap_or_default();
                                if timed_out(&kind, code)
                                    && s(&st, "on_timeout") == Some("escalate")
                                {
                                    json!({"status": "escalated", "current": null,
                                        "log": with(&log, &entry),
                                        "error": {"step": name, "code": res}})
                                } else if s(&b, "recovery") == Some("forward") {
                                    if cur_attempt < attempts {
                                        json!({"current": current(&name, cur_attempt + 1, "forward"),
                                            "log": with(&log, &entry)})
                                    } else {
                                        json!({"status": "failed", "current": null,
                                            "log": with(&log, &entry),
                                            "error": {"step": name, "code": res,
                                                "attempts": cur_attempt}})
                                    }
                                } else {
                                    json!({"status": "compensating", "current": null,
                                        "log": with(&log, &entry),
                                        "error": {"step": name, "code": res}})
                                }
                            }
                        }
                    }
                }
                "compensating" => {
                    let todo = done.iter().rev().find(|n| !comped.contains(n)).cloned();
                    match todo {
                        None => json!({"status": "compensated"}),
                        Some(name) => {
                            let st = step_of(&b, &name).cloned().unwrap_or(Value::Null);
                            let mut c = comped.clone();
                            c.push(name.clone());
                            if !present(st.get("compensation")) {
                                json!({"compensated": c, "log": with(&log,
                                    &json!({"step": name, "phase": "compensate", "outcome": "none"}))})
                            } else if s(&cur, "step") != Some(name.as_str())
                                || s(&cur, "phase") != Some("compensate")
                            {
                                json!({"current": current(&name, 1, "compensate")})
                            } else {
                                let (kind, res) = match self.saga_call(
                                    branch,
                                    sid,
                                    &st["compensation"],
                                    &name,
                                    cur_attempt,
                                    "compensate",
                                    run,
                                )? {
                                    Called::Outcome(kind, res) => (kind, res),
                                    Called::Interrupted => return Ok(true),
                                    Called::Waiting => return Ok(false),
                                };
                                let mut entry = json!({"step": name, "attempt": cur_attempt,
                                    "phase": "compensate", "outcome": kind});
                                if kind == "ok" {
                                    json!({"compensated": c, "current": null,
                                        "log": with(&log, &entry)})
                                } else {
                                    entry["code"] = res.clone();
                                    let code = res.as_str().unwrap_or_default();
                                    let mut failure = match &b["error"] {
                                        Value::Object(m) => Value::Object(m.clone()),
                                        _ => json!({}),
                                    };
                                    failure["compensation"] = json!({"step": name, "code": res,
                                        "attempts": cur_attempt});
                                    // finding S-6: a compensation that timed out escalates
                                    // where the step declares it; otherwise a failed
                                    // compensation is retried up to max_attempts
                                    if timed_out(&kind, code)
                                        && s(&st, "on_timeout") == Some("escalate")
                                    {
                                        json!({"status": "escalated", "current": null,
                                            "log": with(&log, &entry), "error": failure})
                                    } else if cur_attempt < attempts {
                                        json!({"current": current(&name, cur_attempt + 1, "compensate"),
                                            "log": with(&log, &entry)})
                                    } else {
                                        json!({"status": "failed", "current": null,
                                            "log": with(&log, &entry), "error": failure})
                                    }
                                }
                            }
                        }
                    }
                }
                _ => return Err(invalid("the status of the saga")),
            };
            if let Moved::Interrupted = self.saga_set(branch, sid, &head, changes, run)? {
                return Ok(true);
            }
        }
        Err(BpaError::new("LOGIC.LIMIT_EXCEEDED", "saga steps"))
    }

    /// The state of a saga with its recorded outcomes, in the order recorded.
    fn saga_view(&mut self, branch: &str, sid: &str) -> Result<Value, BpaError> {
        let (_, b) = self.saga_body(branch, sid)?;
        let mut out = json!({"saga_id": sid, "status": status_of(&b),
            "completed": names(&b, "completed"), "compensated": names(&b, "compensated")});
        if b["error"].as_object().is_some_and(|m| !m.is_empty()) {
            out["error"] = b["error"].clone();
        }
        let outcomes: Vec<Value> = self
            .store
            .saga_outcomes(branch, sid)?
            .iter()
            .map(|r| {
                let mut o = json!({"step": r["step"], "attempt": r["attempt"],
                    "phase": r["phase"], "outcome": r["outcome"]});
                if r["outcome"] != "ok" {
                    o["code"] = r["code"].clone();
                } else if let Some(c) = r.get("cseq").filter(|c| c.is_u64()) {
                    // 1.0-rc11 (finding SG-10): the commit of the process
                    o["cseq"] = c.clone();
                }
                o
            })
            .collect();
        let mut outcomes = outcomes;
        for o in &mut outcomes {
            if let Some(c) = o["cseq"].as_u64() {
                let mut repo = Repo::new(self.store.as_mut(), &self.registry);
                let id = repo.commit_at(branch, Some(c))?;
                o["commit_id"] = json!(repo.meta(id)?.commit_id);
            }
        }
        out["outcomes"] = Value::Array(outcomes);
        // 1.0-rc11 (finding SG-5): the pending change the current attempt waits for
        let cur = &b["current"];
        if matches!(status_of(&b), "running" | "compensating") && cur.is_object() {
            let key = json!({"branch": branch, "saga": sid, "step": cur["step"],
                "attempt": cur["attempt"], "phase": cur["phase"]});
            if self.store.saga_outcome(&key)?.is_none()
                && let Some(id) = self.saga_waiting(&key)?
            {
                out["waiting"] = json!({"pending_change_id": id});
            }
        }
        Ok(out)
    }

    /// `run_saga {branch?, saga, process?, interrupt_after?}` (STD-TXN-080, -081): run or
    /// resume a saga. Each step is a process linked to the saga, every state change of
    /// the saga is committed, and a resumed saga repeats no step whose process recorded
    /// an outcome. `interrupt_after` stops the run after that many commits (a simulated
    /// crash). Returns `{saga_id, status, completed, compensated, error?, outcomes,
    /// commits, waiting?}`, or `{saga_id, status: interrupted, commits}`. An outcome `ok`
    /// whose process committed names `cseq` and `commit_id`; `waiting` is
    /// `{pending_change_id}` while the current attempt waits for its pending change.
    pub fn run_saga(&mut self, i: &Value) -> Result<Value, BpaError> {
        let branch = s(i, "branch").unwrap_or("main").to_string();
        let now = self.now.clone();
        Repo::new(self.store.as_mut(), &self.registry).check_active(&branch, &now)?;
        let (sid, _) = self.wf_ref(&branch, i.get("saga"), SAGA_CLASS)?;
        let left = match i.get("interrupt_after").filter(|v| !v.is_null()) {
            None => None,
            Some(n) => Some(
                n.as_u64()
                    .filter(|n| *n >= 1)
                    .ok_or_else(|| invalid("interrupt_after is a positive integer"))?,
            ),
        };
        let mut run = Run {
            left,
            commits: 0,
            initiator: s(&i["process"], "initiator").map(str::to_string),
        };
        if self.saga_loop(&branch, &sid, &mut run)? {
            return Ok(json!({"saga_id": sid, "status": "interrupted", "commits": run.commits}));
        }
        let mut out = self.saga_view(&branch, &sid)?;
        out["commits"] = json!(run.commits);
        Ok(out)
    }

    /// A due work timer of a saga (`timer_fire`): resume the saga. A timeout that is due
    /// is recorded and acted on by the execution; a resume timer continues a saga no
    /// execution advanced (DSN-NOD-230). Returns whether the saga moved.
    pub(crate) fn saga_timer(&mut self, branch: &str, sid: &str) -> Result<bool, BpaError> {
        let before = match self.saga_body(branch, sid) {
            Ok((head, _)) => head,
            Err(e) if e.code == "IAM.NOT_FOUND" => return Ok(false),
            Err(e) => return Err(e),
        };
        let mut run = Run {
            left: None,
            commits: 0,
            initiator: None,
        };
        self.saga_loop(branch, sid, &mut run)?;
        Ok(self.saga_body(branch, sid)?.0 != before)
    }

    /// `sagas {branch?, status?, step?, stuck?, older_than?}` (FR-TXN-064, DSN-DVM-565):
    /// the sagas of a branch by state, failing step and age. Each is `{saga_id, slug,
    /// name, status, completed, compensated, current?, error?, attempts, since, age_ms,
    /// stuck}`: `since` is the instant of the last recorded outcome, `age_ms` the time
    /// since then, and `stuck` marks a saga that waits for somebody — one that ended
    /// `escalated` or `failed`, and one that runs with a timer that is overdue.
    /// `older_than` is a duration.
    pub fn sagas(&mut self, i: &Value) -> Result<Value, BpaError> {
        let branch = s(i, "branch").unwrap_or("main").to_string();
        let now = self.now.clone();
        let min_age = match s(i, "older_than") {
            Some(d) => Some(ubos_expr::value::parse_duration(d)?),
            None => None,
        };
        let ids: Vec<(String, String, String)> = {
            let mut repo = Repo::new(self.store.as_mut(), &self.registry);
            let h = repo.head(&branch)?;
            let cseq = repo.meta(h)?.cseq;
            let reg = repo.reg;
            repo.objects_in(&branch, cseq, None)?
                .into_iter()
                .filter(|(_, o)| is_saga(reg, &o.class))
                .map(|(id, o)| (id, o.head, o.slug))
                .collect()
        };
        let mut out = Vec::new();
        for (sid, head, slug) in ids {
            let v = Repo::new(self.store.as_mut(), &self.registry).version(&head)?;
            if v["tombstone"] == json!(true) {
                continue;
            }
            let b = &v["body"];
            let status = status_of(b);
            let outcomes = self.store.saga_outcomes(&branch, &sid)?;
            let since = outcomes
                .last()
                .and_then(|o| s(o, "recorded_at"))
                .map(str::to_string);
            let age_us = match &since {
                Some(t) => (ubos_types::time::parse_instant(&now)?
                    - ubos_types::time::parse_instant(t)?)
                .num_microseconds()
                .unwrap_or(i64::MAX),
                None => 0,
            };
            let overdue = self.store.work_timers(&sid)?.into_iter().any(|t| {
                s(&t, "branch").unwrap_or("main") == branch
                    && s(&t, "due_at").is_some_and(|d| d <= now.as_str())
            });
            let stuck = matches!(status, "escalated" | "failed")
                || (matches!(status, "running" | "compensating") && overdue);
            let failing = s(&b["error"]["compensation"], "step").or(s(&b["error"], "step"));
            if s(i, "status").is_some_and(|x| x != status)
                || s(i, "step")
                    .is_some_and(|x| Some(x) != failing && Some(x) != s(&b["current"], "step"))
                || i.get("stuck")
                    .and_then(Value::as_bool)
                    .is_some_and(|x| x != stuck)
                || min_age.is_some_and(|m| i128::from(age_us) < m)
            {
                continue;
            }
            let mut row = json!({"saga_id": sid, "slug": slug, "name": b["name"],
                "status": status, "completed": names(b, "completed"),
                "compensated": names(b, "compensated"), "attempts": outcomes.len(),
                "since": since, "age_ms": age_us / 1000, "stuck": stuck});
            for k in ["current", "error"] {
                if present(b.get(k)) {
                    row[k] = b[k].clone();
                }
            }
            out.push(row);
        }
        Ok(json!({"sagas": out}))
    }

    /// `saga {branch?, saga}`: the state of one saga with the full records of its
    /// outcomes — each with the process that recorded it and, for a process that
    /// committed, the ordinal of its commit (FR-TXN-062).
    pub fn saga(&mut self, i: &Value) -> Result<Value, BpaError> {
        let branch = s(i, "branch").unwrap_or("main").to_string();
        let (sid, _) = self.wf_ref(&branch, i.get("saga"), SAGA_CLASS)?;
        let (head, b) = self.saga_body(&branch, &sid)?;
        let mut out = self.saga_view(&branch, &sid)?;
        out["version"] = json!(head);
        out["current"] = b["current"].clone();
        out["log"] = Value::Array(list(&b, "log"));
        out["records"] = Value::Array(self.store.saga_outcomes(&branch, &sid)?);
        out["timers"] = Value::Array(
            self.store
                .work_timers(&sid)?
                .into_iter()
                .filter(|t| s(t, "branch").unwrap_or("main") == branch)
                .collect(),
        );
        Ok(out)
    }

    /// `saga_resolve {branch?, saga, action, reason, principal?}` (FR-TXN-064): resolve
    /// the step a saga ended `failed` or `escalated` on. `retry` makes a new attempt of
    /// the step (or of the compensation that failed) the current one; `skip` counts the
    /// step as completed (or its compensation as made) without running it; `cancel` gives
    /// the step up: the completed steps are compensated, and a compensation that is given
    /// up leaves the saga `failed`. The resolution is a transition of the saga — a commit
    /// on its head — recorded in its log with the principal and the reason; the saga then
    /// continues with `run_saga` or its resume timer. The permission is the host's
    /// (`saga.resolve`).
    pub fn saga_resolve(&mut self, i: &Value) -> Result<Value, BpaError> {
        let branch = s(i, "branch").unwrap_or("main").to_string();
        let now = self.now.clone();
        Repo::new(self.store.as_mut(), &self.registry).check_active(&branch, &now)?;
        let (sid, _) = self.wf_ref(&branch, i.get("saga"), SAGA_CLASS)?;
        let action = s(i, "action").unwrap_or_default().to_string();
        if !matches!(action.as_str(), "retry" | "skip" | "cancel") {
            return Err(invalid("action is retry, skip or cancel"));
        }
        let reason = s(i, "reason")
            .filter(|r| !r.trim().is_empty())
            .ok_or_else(|| incomplete("a resolution states its reason"))?
            .to_string();
        let principal = s(i, "principal").unwrap_or(&self.principal).to_string();
        let (head, b) = self.saga_body(&branch, &sid)?;
        let status = status_of(&b);
        if !matches!(status, "failed" | "escalated") {
            return Err(BpaError::with_details(
                "FLOW.TRANSITION_NOT_ALLOWED",
                json!({"status": status, "message": "only a failed or escalated saga is resolved"}),
            ));
        }
        let error = b["error"].clone();
        let comp = error.get("compensation").filter(|c| c.is_object()).cloned();
        let (step, phase) = match &comp {
            Some(c) => (s(c, "step").unwrap_or_default().to_string(), "compensate"),
            None => (s(&error, "step").unwrap_or_default().to_string(), "forward"),
        };
        // the next attempt follows the attempts recorded for the step in this phase
        let last = self
            .store
            .saga_outcomes(&branch, &sid)?
            .iter()
            .filter(|o| s(o, "step") == Some(step.as_str()) && s(o, "phase") == Some(phase))
            .filter_map(|o| o["attempt"].as_u64())
            .max()
            .unwrap_or(0);
        let mut log = list(&b, "log");
        log.push(
            json!({"step": step, "phase": phase, "outcome": "resolved", "action": action,
            "principal": principal, "reason": reason, "at": now}),
        );
        let mut done = names(&b, "completed");
        let mut comped = names(&b, "compensated");
        let mut changes = Map::new();
        // what stays of the error: a resolved compensation leaves the failure of the step
        let mut rest = error.clone();
        if let Some(m) = rest.as_object_mut() {
            m.remove("compensation");
        }
        match (action.as_str(), phase) {
            ("retry", "forward") => {
                changes.insert("status".into(), json!("running"));
                changes.insert(
                    "current".into(),
                    json!({"step": step, "attempt": last + 1, "phase": "forward"}),
                );
                changes.insert("error".into(), Value::Null);
            }
            ("retry", _) => {
                changes.insert("status".into(), json!("compensating"));
                changes.insert(
                    "current".into(),
                    json!({"step": step, "attempt": last + 1, "phase": "compensate"}),
                );
                changes.insert("error".into(), rest);
            }
            ("skip", "forward") => {
                done.push(step.clone());
                changes.insert("status".into(), json!("running"));
                changes.insert("completed".into(), json!(done));
                changes.insert("current".into(), Value::Null);
                changes.insert("error".into(), Value::Null);
            }
            ("skip", _) => {
                comped.push(step.clone());
                changes.insert("status".into(), json!("compensating"));
                changes.insert("compensated".into(), json!(comped));
                changes.insert("current".into(), Value::Null);
                changes.insert("error".into(), rest);
            }
            ("cancel", "forward") => {
                changes.insert("status".into(), json!("compensating"));
                changes.insert("current".into(), Value::Null);
            }
            _ => {
                changes.insert("status".into(), json!("failed"));
                changes.insert("current".into(), Value::Null);
            }
        }
        changes.insert("log".into(), Value::Array(log));
        let mut run = Run {
            left: None,
            commits: 0,
            initiator: Some(principal),
        };
        if let Moved::Conflict =
            self.saga_set(&branch, &sid, &head, Value::Object(changes), &mut run)?
        {
            return Err(BpaError::new("TXN.HEAD_MOVED", "the saga moved"));
        }
        let mut out = self.saga_view(&branch, &sid)?;
        out["resolved"] = json!({"step": step, "phase": phase, "action": action});
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(name: &str) -> Value {
        json!({"name": name, "process": {"target": "ubos://a/B/c", "port": "p", "params": {}}})
    }

    #[test]
    fn the_declaration_of_a_saga_is_checked() {
        assert!(check_saga(&json!({"steps": [step("a"), step("b")]})).is_ok());
        assert_eq!(
            check_saga(&json!({"steps": []})).unwrap_err().code,
            "MODEL.DECLARATION_INCOMPLETE"
        );
        assert_eq!(
            check_saga(&json!({"steps": [step("a"), step("a")]}))
                .unwrap_err()
                .code,
            "MODEL.INVALID_VALUE"
        );
        let mut t = step("a");
        t["timeout"] = json!("PT0S");
        assert_eq!(
            check_saga(&json!({"steps": [t.clone()]})).unwrap_err().code,
            "MODEL.INVALID_VALUE"
        );
        t["timeout"] = json!("PT5M");
        t["on_timeout"] = json!("escalate");
        assert!(check_saga(&json!({"steps": [t.clone()], "max_attempts": 2})).is_ok());
        t["on_timeout"] = json!("compensate");
        assert!(check_saga(&json!({"steps": [t]})).is_err());
        assert!(check_saga(&json!({"steps": [step("a")], "max_attempts": 0})).is_err());
        assert!(check_saga(&json!({"steps": [step("a")], "recovery": "sideways"})).is_err());
    }

    #[test]
    fn the_key_of_a_step_process_is_complete() {
        assert!(key_of("main", &json!({})).expect("none").is_none());
        let p = json!({"saga": "s", "saga_step": {"step": "a", "attempt": 1, "phase": "forward"}});
        assert_eq!(
            key_of("b", &p).expect("key").expect("some"),
            json!({"branch": "b", "saga": "s", "step": "a", "attempt": 1, "phase": "forward"})
        );
        let bad =
            json!({"saga": "s", "saga_step": {"step": "a", "attempt": 0, "phase": "forward"}});
        assert_eq!(key_of("b", &bad).unwrap_err().code, "MODEL.INVALID_VALUE");
    }

    #[test]
    fn an_invocation_under_a_taken_key_answers_with_the_outcome() {
        let key =
            json!({"branch": "b", "saga": "s", "step": "a", "attempt": 1, "phase": "forward"});
        let ok = taken(&outcome(&key, "ok", json!("30"), None));
        assert_eq!(
            ok,
            json!({"result": "30", "attempts": 0, "saga_outcome": {"outcome": "ok"}})
        );
        let late = taken(&outcome(&key, "timed_out", json!(TIMED_OUT), None));
        assert_eq!(late["saga_outcome"]["code"], TIMED_OUT);
        assert!(late["result"].is_null());
    }
}

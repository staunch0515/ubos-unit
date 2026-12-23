//! Deferred commits and pending changes in the kernel (PH-2 step 4b, DEC-101): STD-TXN-060
//! of BPA 1.0-rc9, DSN-DVM-550 (deferred commits), DSN-DVM-551 (applying a pending change)
//! and DSN-DVM-552 (expiry), with the state machine of UBS-SYS-DVM-05 §2.
//!
//! A port call made with `defer` whose decisions require steps does not commit: the
//! changes of its process, with their bases and the preview hash, are stored as a pending
//! change (`pending_change` in the store, the record as a chunk), and the process ends
//! `committed` without a commit (kernel phase `deferred`). Decisions on the pending change
//! are recorded with it; the final approval applies the stored changes in a new process
//! with the requester as initiator, after re-validation at the head the branch has then:
//! the bases must still be the heads, the rules of the commit must hold and the
//! commit-time checks on the approvals must pass. Otherwise the pending change is
//! `invalidated`, which is final; its process may be run again once (`rerun_of`), which
//! stores a new pending change that names it.
//!
//! | Operation | Input | Result |
//! |---|---|---|
//! | `execute` with `defer` | the port call, optionally `rerun_of` | the result of `execute` with `pending` |
//! | `pending_change` | `{pending_change_id}` | the view of the pending change |
//! | `approve` | `{pending_change_id, approver, decision?, preview?, comment?, auth_level?, on_behalf_of?, roles?, signature?, refuse_ended?}` | the view after the decision; on a pending change that ended, the view as it is or, with `refuse_ended: true`, `FLOW.TRANSITION_NOT_ALLOWED` with `{pending_change_id, state}` (finding LV-21, DEC-121; also `withdraw_pending_change`) |
//! | `reassign_pending_change` | `{pending_change_id, principal, to, comment?}` | the view with `reassignments`, after `principal` passed its place among the approvers to `to`; STD-CONF-005 since 1.0-rc12 |
//! | `withdraw_pending_change` | `{pending_change_id, principal, reason?}` | the view (`withdrawn`, with `withdrawn_by`, `withdraw_reason` and the approvals as `voided`); STD-CONF-005 since 1.0-rc10 |
//! | `pending_changes` | `{state?, branch?, initiator?, limit?}` | `{items}`: the views in order of creation; kernel operation |
//! | `sweep_pending_changes` | `{limit?}` | `{expired, resumed}`; kernel operation, also run by the engine's tick |
//!
//! Every write of a pending change is a compare-and-set on its revision, so a pending
//! change is decided, applied and ended once whatever the number of nodes. From the final
//! approval until the applying process ends the stored state is `applying` (the
//! application window): no decision is accepted and the pending change does not expire.
//! The applying commit runs under an idempotency key derived from the pending change, so
//! an application interrupted by a crash is resumed after its lease without committing
//! twice.
//!
//! Who may decide on a pending change is the business of [`crate::approvals`] (PH-2 step
//! 4c: STD-LGS-041…043): [`Engine::approval_counts`] decides at each decision whether the
//! approver is eligible and which requirements the approval counts for,
//! [`Engine::approvals_hold`] is the check point of the applying process, the commit of
//! the applying process carries the approval evidence ([`crate::approvals::evidence`]),
//! and the tasks of a pending change follow its transitions.

use crate::stateful::{Engine, commit_on};
use crate::versioning::{Process, record};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use ubos_runtime::Core;
use ubos_store::PendingFilter;
use ubos_types::{BpaError, content_id, names};
use ubos_version::Repo;

/// A `require` outcome of a deferred process: `(object, port, decision result)`.
pub type Required = (String, String, Value);

/// The default expiry of a pending change without `expires_in`, in days (STD-TXN-060 since
/// 1.0-rc9; `txn.pending_change_expiry_days`, DSN-DVM-552).
pub const DEFAULT_EXPIRY_DAYS: u64 = 30;
/// The bounds of `txn.pending_change_expiry_days` (UBS-SYS-DVM-06).
pub const EXPIRY_DAYS_RANGE: (u64, u64) = (1, 365);
/// The lease of an application: an `applying` pending change whose lease passed is resumed
/// by the next read, decision or sweep.
const APPLY_LEASE_SECONDS: i64 = 60;
/// Attempts of a decision whose compare-and-set lost against another writer.
const CAS_ATTEMPTS: usize = 4;
/// Views of one `pending_changes` listing unless `limit` is given, and at most.
const LIST_DEFAULT: usize = 100;
const LIST_MAX: usize = 1000;

fn s<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

fn not_found() -> BpaError {
    BpaError::new("IAM.NOT_FOUND", "unknown pending change")
}

/// The truth of an optional input member.
pub(crate) fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

// ---- the state machine of UBS-SYS-DVM-05 §2 (DSN-DVM-550) ----

/// A state of a pending change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum State {
    /// Waiting for decisions: the state `pending` of STD-TXN-060.
    Awaiting,
    /// The applying process runs (the application window of DSN-DVM-551).
    Applying,
    /// The changes are committed (final).
    Applied,
    /// An approver rejected (final).
    Rejected,
    /// The expiry passed (final).
    Expired,
    /// The bases changed, a commit-time check failed or validation failed; the approvals
    /// are void (final).
    Invalidated,
    /// The requester took the request back (final; no counterpart in BPA 1.0-rc9).
    Withdrawn,
}

/// An event of the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// An approval that leaves requirements open.
    Approval,
    /// The approval that completes the requirements.
    FinalApproval,
    /// The applying process committed.
    Flushed,
    /// The bases changed, a commit-time check failed or the commit failed validation.
    Voided,
    /// An approver rejects.
    Reject,
    /// The requester withdraws.
    Withdraw,
    /// The expiry passed.
    Expire,
}

impl State {
    /// Every state.
    pub const ALL: [State; 7] = [
        State::Awaiting,
        State::Applying,
        State::Applied,
        State::Rejected,
        State::Expired,
        State::Invalidated,
        State::Withdrawn,
    ];

    /// The name as stored.
    pub fn name(self) -> &'static str {
        match self {
            State::Awaiting => "pending",
            State::Applying => "applying",
            State::Applied => "applied",
            State::Rejected => "rejected",
            State::Expired => "expired",
            State::Invalidated => "invalidated",
            State::Withdrawn => "withdrawn",
        }
    }

    /// The state of a stored name.
    pub fn of(name: &str) -> Option<State> {
        State::ALL.into_iter().find(|x| x.name() == name)
    }

    /// The name STD-TXN-060 reports: the application window is still `pending`.
    pub fn reported(self) -> &'static str {
        match self {
            State::Applying => State::Awaiting.name(),
            other => other.name(),
        }
    }

    /// Final states never change again.
    pub fn is_final(self) -> bool {
        !matches!(self, State::Awaiting | State::Applying)
    }
}

/// The transition table: the state an event leads to, or `None` for a transition the
/// table does not list. A re-run does not move the invalidated pending change: it stores
/// a new one in `Awaiting`.
pub fn step(from: State, event: Event) -> Option<State> {
    use Event::*;
    use State::*;
    Some(match (from, event) {
        (Awaiting, Approval) => Awaiting,
        (Awaiting, FinalApproval) => Applying,
        (Applying, Flushed) => Applied,
        (Awaiting | Applying, Voided) => Invalidated,
        (Awaiting, Reject) => Rejected,
        (Awaiting, Withdraw) => Withdrawn,
        (Awaiting, Expire) => Expired,
        _ => return None,
    })
}

/// Move a record along the table; an unlisted transition is a kernel invariant violation.
fn fire(rec: &mut Value, event: Event) -> Result<State, BpaError> {
    let from = state_of(rec);
    let to = step(from, event).ok_or_else(|| {
        BpaError::new(
            "LOGIC.NOT_AVAILABLE",
            format!("illegal pending-change transition {from:?} on {event:?}"),
        )
    })?;
    rec["state"] = json!(to.name());
    Ok(to)
}

/// The refusal of a decision on a pending change that is not awaiting one — it ended, or
/// it is being applied: `FLOW.TRANSITION_NOT_ALLOWED` with the pending change and its
/// state (finding LV-21, DEC-121).
fn ended(rec: &Value) -> BpaError {
    BpaError::with_details(
        "FLOW.TRANSITION_NOT_ALLOWED",
        json!({"pending_change_id": rec["pending_change_id"],
            "state": state_of(rec).reported()}),
    )
}

/// The answer to an approval, a rejection or a withdrawal of a pending change that is not
/// awaiting one. BPA 1.0-rc12 returns the pending change as it is (STD-TXN-060, the
/// vectors of 1.0-rc10); a request with `refuse_ended: true` — every request of the
/// Server — is refused as a reassignment is ([`ended`]). The refusal becomes the only
/// answer with 1.0-rc13 (DEC-121 item 2).
fn not_awaiting(rec: &Value, i: &Value) -> Result<Value, BpaError> {
    match i.get("refuse_ended") == Some(&Value::Bool(true)) && state_of(rec).is_final() {
        true => Err(ended(rec)),
        false => Ok(view(rec)),
    }
}

pub(crate) fn state_of(rec: &Value) -> State {
    s(rec, "state")
        .and_then(State::of)
        .unwrap_or(State::Invalidated)
}

// ---- requirements, expiry and the preview ----

/// The requirements of the `require` outcomes of a deferred process (STD-LGS-041): one
/// item per step and object, the `approval` items with their specification.
pub fn requirements(required: &[Required]) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    for (oid, port, r) in required {
        for step in r["steps"].as_array().into_iter().flatten() {
            let mut item = json!({"step": step, "object_id": oid, "port": port});
            if step == "approval" {
                let spec = r["explanations"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find(|e| s(e, "name") == Some("approvals") && e["value"].is_object())
                    .map(|e| e["value"].clone())
                    .unwrap_or_else(|| json!({}));
                item["count"] = spec.get("count").cloned().unwrap_or(json!(1));
                item["order"] = spec.get("order").cloned().unwrap_or(json!("any"));
                for k in [
                    "roles",
                    "principals",
                    "incompatible",
                    "expires_in",
                    "approvers",
                ] {
                    if let Some(v) = spec.get(k).filter(|v| !v.is_null()) {
                        item[k] = v.clone();
                    }
                }
            }
            if !out
                .iter()
                .any(|x| x["step"] == item["step"] && s(x, "object_id") == Some(oid.as_str()))
            {
                out.push(item);
            }
        }
    }
    out
}

/// The preview of a pending change: the content ID of `{branch, changes}` without the
/// derivations (STD-TXN-060). It contains the bases, so a change of an object the pending
/// change writes changes the preview.
pub fn preview_of(branch: &str, changes: &[Value]) -> Result<String, BpaError> {
    let list: Vec<Value> = changes
        .iter()
        .map(|c| {
            let mut c = c.clone();
            c.as_object_mut().map(|m| m.remove("derivation"));
            c
        })
        .collect();
    content_id("ubos.chunk.v1", &json!({"branch": branch, "changes": list}))
}

/// An instant plus a duration of days, hours, minutes and seconds.
pub(crate) fn plus(now: &str, duration: &str) -> Result<String, BpaError> {
    let us = ubos_expr::value::parse_duration(duration)?;
    let us = i64::try_from(us)
        .map_err(|_| BpaError::new("MODEL.INVALID_VALUE", "the duration is too long"))?;
    let t = ubos_types::time::parse_instant(now)?
        .checked_add_signed(chrono::Duration::microseconds(us))
        .ok_or_else(|| BpaError::new("MODEL.INVALID_VALUE", "the expiry is out of range"))?;
    Ok(ubos_types::time::format_instant(&t))
}

/// The process identifier of the application of a pending change that names none (a
/// record written before 1.0-rc10): derived from the pending change, so that a resumed
/// application is the same process.
fn applying_process(id: &str) -> String {
    let mut h = Sha256::new();
    h.update(b"ubos.pending-change.apply.v1\0");
    h.update(id.as_bytes());
    let d = h.finalize();
    let x: String = d[..16].iter().map(|b| format!("{b:02x}")).collect();
    // a version-8 UUID (custom), variant 10
    format!(
        "{}-{}-8{}-a{}-{}",
        &x[..8],
        &x[8..12],
        &x[13..16],
        &x[17..20],
        &x[20..32]
    )
}

/// The view of a pending change (`DAT-PendingChange` as the adapter returns it).
pub fn view(rec: &Value) -> Value {
    let mut out = Map::new();
    for k in [
        "pending_change_id",
        "target_branch",
        "preview",
        "requirements",
        "approvals",
    ] {
        if let Some(v) = rec.get(k) {
            out.insert(k.into(), v.clone());
        }
    }
    let state = state_of(rec);
    out.insert("state".into(), json!(state.reported()));
    if state == State::Applying {
        out.insert("applying".into(), json!(true));
    }
    for k in [
        "expires_at",
        "voided",
        "changed_since",
        "invalid_reason",
        "invalid_details",
        "cseq",
        "commit_id",
        "supersedes",
        "superseded_by",
        "withdrawn_by",
        "withdraw_reason",
        "initiator",
        "requested_at",
        "ended_at",
        // 1.0-rc11: the applying process (finding AL-8) and the compensations of the
        // calls the deferring process made (finding F-6)
        "applying_process",
        "compensations",
        // 1.0-rc12 (finding LV-5): the places approvers passed on
        "reassignments",
    ] {
        if let Some(v) = rec.get(k).filter(|v| !v.is_null()) {
            out.insert(k.into(), v.clone());
        }
    }
    Value::Object(out)
}

/// Whether requirement `n` of a record is met by its approvals (STD-LGS-041): the count
/// of an `approval` requirement among the approvals that count for it, any approval for a
/// `second_person` step and a signed approval for a `signature` step.
pub fn requirement_met(rec: &Value, n: usize, req: &Value) -> bool {
    let mut approvals = rec["approvals"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|a| s(a, "decision") == Some("approve"));
    match s(req, "step") {
        Some("approval") => {
            let have = approvals
                .filter(|a| {
                    a["counts_for"]
                        .as_array()
                        .is_some_and(|c| c.iter().any(|x| x.as_u64() == Some(n as u64)))
                })
                .count() as u64;
            have >= req["count"].as_u64().unwrap_or(1)
        }
        Some("second_person") => approvals.next().is_some(),
        Some("signature") => approvals.any(|a| a.get("signature").is_some_and(truthy)),
        _ => true,
    }
}

/// Whether the approvals of a record satisfy its requirements (STD-LGS-041): every
/// requirement is met.
pub fn satisfied(rec: &Value) -> bool {
    rec["requirements"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .all(|(n, req)| requirement_met(rec, n, req))
}

impl Engine {
    // ---- storing (DSN-DVM-550) ----

    /// The default expiry as a duration.
    fn default_expiry(&self) -> String {
        format!("P{}D", self.pending_expiry_days)
    }

    /// Validate the changes of a deferred process as its commit would validate them now,
    /// without committing (STD-LGS-030): a change that cannot be committed at the request
    /// is not stored for approval.
    pub(crate) fn validate_deferred(
        &mut self,
        core: &Core,
        serializable: bool,
        p: &Process,
        flow: &ubos_flow::Flow,
    ) -> Result<(), BpaError> {
        let mut pc = p.p.clone();
        pc["serializable"] = json!(serializable);
        pc["reads"] = json!(core.reads);
        pc["effects"] = json!(core.effects);
        pc["origins"] = json!(core.origins);
        let pr = Process {
            id: p.id.clone(),
            explicit: p.explicit,
            p: pc,
        };
        let meta = self.branch_meta(&core.branch)?;
        let input = json!({"branch": core.branch, "changes": core.uow, "process": pr.p});
        let refs = self.refs_indexed(&core.branch)?;
        commit_on(
            self.store.as_mut(),
            &self.registry,
            &self.now,
            &input,
            &pr,
            false,
            &meta,
            self.max_inputs,
            None,
            true,
            self.max_violations,
            &mut self.rules,
            Some(flow),
            refs,
        )
        .map(|_| ())
    }

    /// The record of the pending change a deferred process stores: its changes with their
    /// bases, the preview, the requirements of its decisions, the expiry and, for a
    /// re-run, the link to the invalidated pending change (checked here, written by
    /// [`Engine::store_pending`]).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn pending_record(
        &mut self,
        core: &Core,
        i: &Value,
        p: &Process,
        required: &[Required],
        flow: &ubos_flow::Flow,
        request: Option<&(String, String, String)>,
        result: &Value,
    ) -> Result<Value, BpaError> {
        let id = p.id.clone();
        if self.store.pending_change_rec(&id)?.is_some() {
            return Err(BpaError::with_details(
                "MODEL.CONSTRAINT_VIOLATED",
                json!({"pending_change_id": id, "message": "the process already stored a pending change"}),
            ));
        }
        let reqs = requirements(required);
        let initiator = s(&core.context, "principal")
            .or_else(|| s(&p.p, "initiator"))
            .unwrap_or_default()
            .to_string();
        // every pending change expires: after the shortest `expires_in`, else after the default
        let mut durations: Vec<String> = reqs
            .iter()
            .filter_map(|r| s(r, "expires_in").map(str::to_string))
            .collect();
        if durations.is_empty() {
            durations.push(self.default_expiry());
        }
        let mut expires_at: Option<String> = None;
        for d in &durations {
            let t = plus(&self.now, d)?;
            if expires_at.as_ref().is_none_or(|e| t < *e) {
                expires_at = Some(t);
            }
        }
        let mut expires_at = expires_at.expect("an expiry");
        // the requester's process, for the applying process and the record
        let mut requester = Map::new();
        for k in [
            "kind",
            "principal_kind",
            "role",
            "roles",
            "auth_level",
            "channel",
            "on_behalf_of",
            "message",
            "reason",
        ] {
            if let Some(v) = p.p.get(k).filter(|v| !v.is_null()) {
                requester.insert(k.into(), v.clone());
            }
        }
        let transitions: Map<String, Value> = flow
            .transitions
            .iter()
            .map(|(oid, m)| {
                (
                    oid.clone(),
                    json!({"from": m.from, "to": m.to, "fields": m.fields}),
                )
            })
            .collect();
        let mut rec = json!({
            "pending_change_id": id,
            "process_id": id,
            "target_branch": core.branch,
            "changes": core.uow,
            "preview": preview_of(&core.branch, &core.uow)?,
            "requirements": reqs,
            "approvals": [],
            "state": State::Awaiting.name(),
            "initiator": initiator,
            "requested_at": self.now,
            "revision": 1,
            "requester": requester,
            "effects": core.effects,
            "flow": {"transitions": transitions, "guards": flow.guards},
            "result": result,
        });
        // STD-CTX-001 (1.0-rc12, finding LV-12): the origin of each write is kept with the
        // pending change, for the commit properties of the applying commit
        if !core.origins.is_empty() {
            rec["origins"] = json!(core.origins);
        }
        // STD-ISA-056 (1.0-rc12): the workflow instances the process created with
        // `run.workflow` are created by the applying commit and run after it, in the role
        // and the kind of the principal of the deferring process (PH-3 step 4)
        if !core.starts.is_empty() {
            let mut who = Map::new();
            for k in ["principal_kind", "role"] {
                if let Some(v) = s(&core.context, k) {
                    who.insert(k.to_string(), json!(v));
                }
            }
            rec["starts"] = json!({"instances": core.starts, "who": who});
        }
        // STD-ISA-053: the table versions the process evaluated go to the rule binding of
        // the applied commit
        if !flow.tables.is_empty() {
            rec["flow"]["tables"] = json!(flow.tables);
        }
        if let Some((scope, key, hash)) = request {
            rec["request"] = json!({"scope": scope, "key": key, "hash": hash});
        }
        // a re-run of the process of an invalidated pending change: a new pending change
        // linked to it, which needs new approvals and does not outlive the request it re-runs
        if let Some(old_id) = i.get("rerun_of").filter(|v| !v.is_null()) {
            let old_id = old_id
                .as_str()
                .filter(|x| names::matches("uuid", x))
                .ok_or_else(not_found)?;
            let old = self.load_pending(old_id)?;
            if state_of(&old) != State::Invalidated || old.get("superseded_by").is_some() {
                return Err(BpaError::with_details(
                    "MODEL.CONSTRAINT_VIOLATED",
                    json!({"rerun_of": old_id, "state": state_of(&old).reported()}),
                ));
            }
            if s(&old, "initiator") != s(&rec, "initiator")
                || s(&old, "target_branch") != s(&rec, "target_branch")
            {
                return Err(BpaError::with_details(
                    "IAM.DENIED",
                    json!({"rerun_of": old_id}),
                ));
            }
            if let Some(e) = s(&old, "expires_at")
                && e < expires_at.as_str()
            {
                expires_at = e.to_string();
            }
            rec["supersedes"] = json!(old_id);
        }
        rec["expires_at"] = json!(expires_at);
        Ok(rec)
    }

    /// Store a new pending change; a re-run first claims the invalidated pending change it
    /// supersedes, so that one is re-run once. Returns the view.
    pub(crate) fn store_pending(&mut self, rec: Value) -> Result<Value, BpaError> {
        let id = s(&rec, "pending_change_id").unwrap_or_default().to_string();
        if let Some(old_id) = s(&rec, "supersedes").map(str::to_string) {
            let mut old = self
                .store
                .pending_change_rec(&old_id)?
                .ok_or_else(not_found)?;
            let claimed =
                state_of(&old) == State::Invalidated && old.get("superseded_by").is_none() && {
                    old["superseded_by"] = json!(id);
                    self.put_pending(&mut old)?
                };
            if !claimed {
                return Err(BpaError::with_details(
                    "MODEL.CONSTRAINT_VIOLATED",
                    json!({"rerun_of": old_id, "state": state_of(&old).reported()}),
                ));
            }
        }
        if let Some(k) = rec.get("saga_key") {
            // the attempt of a saga finds its pending change by its key; written first, so
            // that a key without a pending change is an attempt that never deferred
            self.store
                .put_meta(&saga_waiting_key(k)?, &json!({"pending_change_id": id}))?;
        }
        if !self.store.put_pending_change_rec(&id, &rec, None)? {
            return Err(BpaError::with_details(
                "MODEL.CONSTRAINT_VIOLATED",
                json!({"pending_change_id": id, "message": "the process already stored a pending change"}),
            ));
        }
        if let Some(r) = rec.get("request") {
            self.store
                .put_meta(&request_key(r)?, &json!({"pending_change_id": id}))?;
        }
        self.pending_event(&rec, "PendingChangeRequested")?;
        Ok(view(&rec))
    }

    /// The answer to a repeated deferred request (STD-TXN-040): the result of the process
    /// that stored the pending change, with the pending change as it is now.
    pub(crate) fn pending_replay(
        &mut self,
        scope: &str,
        key: &str,
        hash: &str,
    ) -> Result<Option<Value>, BpaError> {
        let request = json!({"scope": scope, "key": key});
        let Some(known) = self.store.meta(&request_key(&request)?)? else {
            return Ok(None);
        };
        let Some(id) = s(&known, "pending_change_id").map(str::to_string) else {
            return Ok(None);
        };
        let rec = self.load_pending(&id)?;
        if s(&rec["request"], "hash") != Some(hash) {
            return Err(BpaError::new(
                "TXN.IDEMPOTENCY_MISMATCH",
                "another payload under the same key",
            ));
        }
        // a request repeated after a failure between the store and its tasks completes them
        self.approval_tasks_open(&id)?;
        let mut out = json!({"result": rec["result"], "attempts": 1, "process_id": id,
            "pending": view(&rec)});
        if let Ok(m) = self.metering_record(&id) {
            out["metering"] = m;
        }
        Ok(Some(out))
    }

    /// Write a record back under the revision it was read at; false when another writer
    /// came first. The record's revision advances on success.
    fn put_pending(&mut self, rec: &mut Value) -> Result<bool, BpaError> {
        let id = s(rec, "pending_change_id").unwrap_or_default().to_string();
        let revision = rec["revision"].as_u64().unwrap_or_default();
        rec["revision"] = json!(revision + 1);
        let stored = self
            .store
            .put_pending_change_rec(&id, rec, Some(revision))?;
        if !stored {
            rec["revision"] = json!(revision);
        }
        Ok(stored)
    }

    /// An event of a pending change for the outbox (FR-FLOW-045, DSN-DVM-552): the
    /// identifiers and the principals concerned, never the changes.
    fn pending_event(&mut self, rec: &Value, kind: &str) -> Result<(), BpaError> {
        // the tasks of the pending change follow its transitions (DSN-DVM-743); those of
        // a new one are created when its process has ended
        if kind != "PendingChangeRequested" {
            self.approval_tasks_sync(rec)?;
        }
        if !self.pending_events {
            return Ok(());
        }
        let id = s(rec, "pending_change_id").unwrap_or_default();
        let approvers: Vec<Value> = ["approvals", "voided"]
            .iter()
            .flat_map(|k| rec[*k].as_array().into_iter().flatten())
            .filter_map(|a| a.get("approver").cloned())
            .collect();
        let mut payload = json!({"pending_change_id": id, "state": state_of(rec).reported(),
            "initiator": rec["initiator"], "approvers": approvers, "expires_at": rec["expires_at"]});
        for k in [
            "invalid_reason",
            "supersedes",
            "superseded_by",
            "cseq",
            "commit_id",
        ] {
            if let Some(v) = rec.get(k).filter(|v| !v.is_null()) {
                payload[k] = v.clone();
            }
        }
        let mut effect_id = format!("pending-change/{id}/{kind}");
        if kind == "PendingChangeReassigned" {
            // one event per reassignment (STD-LGS-041, 1.0-rc12)
            let list = rec["reassignments"].as_array().cloned().unwrap_or_default();
            if let Some(last) = list.last() {
                payload["reassigned"] = json!({"from": last["from"], "to": last["to"]});
            }
            effect_id = format!("{effect_id}/{}", list.len());
        }
        self.store.outbox_push(&[json!({
            "effect_id": effect_id,
            "type": kind, "branch": rec["target_branch"], "payload": payload})])
    }

    // ---- reading (STD-TXN-060 "States") ----

    /// A pending change as stored, brought up to date: an expired one becomes `expired`,
    /// one whose bases are no longer the heads `invalidated`, and an application whose
    /// lease passed is resumed.
    fn load_pending(&mut self, id: &str) -> Result<Value, BpaError> {
        if !names::matches("uuid", id) {
            return Err(not_found());
        }
        for _ in 0..CAS_ATTEMPTS {
            let mut rec = self.store.pending_change_rec(id)?.ok_or_else(not_found)?;
            match state_of(&rec) {
                State::Awaiting => {
                    let Some(event) = self.refresh_pending(&mut rec)? else {
                        return Ok(rec);
                    };
                    if self.put_pending(&mut rec)? {
                        self.pending_ended(&mut rec)?;
                        self.pending_event(&rec, event)?;
                        return Ok(rec);
                    }
                }
                State::Applying
                    if s(&rec, "applying_until").is_none_or(|t| self.now.as_str() >= t) =>
                {
                    // the application was interrupted: this reader takes the lease
                    rec["applying_until"] = json!(self.lease()?);
                    if self.put_pending(&mut rec)? {
                        return self.apply_pending(rec);
                    }
                }
                _ => {
                    // an end whose consequences a stopped node left open is completed
                    self.pending_ended(&mut rec)?;
                    return Ok(rec);
                }
            }
        }
        Err(BpaError::new(
            "TXN.HEAD_MOVED",
            "the pending change is being changed by other requests",
        ))
    }

    /// The consequences of the end of a pending change beyond its record (1.0-rc11,
    /// findings F-6 and SG-5): the calls its process made before the request are
    /// compensated, last call first, unless it was applied, and the outcome of the saga
    /// step it stands for is recorded — `error` with `RULE.DECISION_DENIED` when it was
    /// rejected, with its `invalid_reason` when it was invalidated, and with
    /// `RULE.DECISION_REQUIRES` when it expired or was withdrawn (`ok` is recorded in the
    /// applying commit). Repeatable: a reader completes what a stopped node left open.
    fn pending_ended(&mut self, rec: &mut Value) -> Result<(), BpaError> {
        let state = state_of(rec);
        if !state.is_final() {
            return Ok(());
        }
        let id = s(rec, "pending_change_id").unwrap_or_default().to_string();
        let saga_key = rec.get("saga_key").filter(|k| k.is_object()).cloned();
        if state != State::Applied
            && let Some(k) = saga_key.clone()
            && self.store.saga_outcome(&k)?.is_none()
        {
            let code = match state {
                State::Rejected => "RULE.DECISION_DENIED",
                State::Invalidated => s(rec, "invalid_reason").unwrap_or("RULE.DECISION_REQUIRES"),
                _ => "RULE.DECISION_REQUIRES",
            };
            let mut o = crate::sagas::outcome(&k, "error", json!(code), Some(&id));
            o["recorded_at"] = json!(self.now);
            // the first outcome under the key stands
            self.store.put_saga_outcome(&o)?;
        }
        if let Some(k) = &saga_key {
            // DSN-NOD-230 (finding K11-10): the saga that waited is resumed at once
            self.saga_wake(k)?;
        }
        if rec["calls_held"] != json!(true) {
            return Ok(());
        }
        let made = self.calls_release(&id, state == State::Applied)?;
        for _ in 0..CAS_ATTEMPTS {
            if let Some(m) = rec.as_object_mut() {
                m.remove("calls_held");
            }
            if state != State::Applied
                && let Some(list) = &made
            {
                rec["compensations"] = list.clone();
            }
            if self.put_pending(rec)? {
                return Ok(());
            }
            *rec = self.store.pending_change_rec(&id)?.ok_or_else(not_found)?;
            if rec["calls_held"] != json!(true) {
                return Ok(());
            }
        }
        Ok(())
    }

    /// The pending change the attempt of a saga under `key` waits for (STD-TXN-081 since
    /// 1.0-rc11, finding SG-5): the one its step process stored, while it has not ended.
    /// Reading brings the pending change up to date, so one that expired records the
    /// outcome of the attempt here.
    pub(crate) fn saga_waiting(&mut self, key: &Value) -> Result<Option<String>, BpaError> {
        let Some(known) = self.store.meta(&saga_waiting_key(key)?)? else {
            return Ok(None);
        };
        let Some(id) = s(&known, "pending_change_id").map(str::to_string) else {
            return Ok(None);
        };
        if self.store.pending_change_rec(&id)?.is_none() {
            return Ok(None);
        }
        let rec = self.load_pending(&id)?;
        Ok((!state_of(&rec).is_final()).then_some(id))
    }

    /// STD-TXN-081 since 1.0-rc12 (finding K11-9): the timeout of a saga attempt was
    /// recorded under `key` — the pending change its step process stored, while it awaits
    /// its approvals, ends `invalidated` with `FLOW.STEP_TIMED_OUT`. One that is being
    /// applied is fenced by the key (`saga_key_taken`).
    pub(crate) fn saga_timeout_voids(&mut self, key: &Value) -> Result<(), BpaError> {
        let Some(id) = self.saga_waiting(key)? else {
            return Ok(());
        };
        for _ in 0..CAS_ATTEMPTS {
            let mut rec = self.load_pending(&id)?;
            if state_of(&rec) != State::Awaiting {
                return Ok(());
            }
            self.void(&mut rec, crate::sagas::TIMED_OUT, None)?;
            if self.put_pending(&mut rec)? {
                self.pending_ended(&mut rec)?;
                return self.pending_event(&rec, "PendingChangeInvalidated");
            }
        }
        Ok(())
    }

    fn lease(&self) -> Result<String, BpaError> {
        let t = ubos_types::time::parse_instant(&self.now)?
            + chrono::Duration::seconds(APPLY_LEASE_SECONDS);
        Ok(ubos_types::time::format_instant(&t))
    }

    /// The objects a pending change writes whose head is no longer its base, with their
    /// approved and current bodies.
    fn changed_bases(&mut self, rec: &Value) -> Result<Vec<Value>, BpaError> {
        let branch = s(rec, "target_branch").unwrap_or_default().to_string();
        let mut repo = Repo::new(self.store.as_mut(), &self.registry);
        let mut changed = Vec::new();
        for c in rec["changes"].as_array().into_iter().flatten() {
            let (Some(base), Some(oid)) = (s(c, "base"), s(c, "object_id")) else {
                continue;
            };
            let head = repo.object_at(&branch, None, oid)?.map(|o| o.head);
            if head.as_deref() != Some(base) {
                let current = match &head {
                    Some(h) => repo.version(h)?["body"].clone(),
                    None => Value::Null,
                };
                changed.push(
                    json!({"object_id": oid, "approved": repo.version(base)?["body"],
                    "current": current}),
                );
            }
        }
        Ok(changed)
    }

    /// Expiry and invalidation of an awaiting record (FR-FLOW-045); the event to emit when
    /// the record changed.
    fn refresh_pending(&mut self, rec: &mut Value) -> Result<Option<&'static str>, BpaError> {
        if s(rec, "expires_at").is_some_and(|e| self.now.as_str() >= e) {
            fire(rec, Event::Expire)?;
            rec["ended_at"] = json!(self.now);
            return Ok(Some("PendingChangeExpired"));
        }
        let changed = match self.changed_bases(rec) {
            Ok(c) => c,
            Err(e) if e.code.starts_with("NOD.") => return Err(e),
            // the target branch is gone: the change can never be applied
            Err(e) => {
                self.void(rec, e.code, None)?;
                return Ok(Some("PendingChangeInvalidated"));
            }
        };
        if changed.is_empty() {
            return Ok(None);
        }
        rec["changed_since"] = Value::Array(changed);
        self.void(rec, "TXN.HEAD_MOVED", None)?;
        Ok(Some("PendingChangeInvalidated"))
    }

    /// Invalidate a record: its approvals are void and stay visible (STD-LGS-043).
    fn void(
        &mut self,
        rec: &mut Value,
        reason: &str,
        details: Option<Value>,
    ) -> Result<(), BpaError> {
        fire(rec, Event::Voided)?;
        rec["invalid_reason"] = json!(reason);
        if let Some(d) = details.filter(|d| !d.is_null()) {
            rec["invalid_details"] = d;
        }
        if rec["approvals"].as_array().is_some_and(|a| !a.is_empty()) {
            rec["voided"] = rec["approvals"].take();
            rec["approvals"] = json!([]);
        }
        rec["ended_at"] = json!(self.now);
        if let Some(m) = rec.as_object_mut() {
            m.remove("applying_until");
        }
        Ok(())
    }

    /// `pending_change {pending_change_id}`: the pending change as it is now.
    pub fn pending_change(&mut self, i: &Value) -> Result<Value, BpaError> {
        let id = s(i, "pending_change_id").ok_or_else(not_found)?;
        Ok(view(&self.load_pending(id)?))
    }

    /// `pending_changes {state?, branch?, initiator?, limit?}`: the pending changes in
    /// order of creation; those awaiting are brought up to date first. `state` is a
    /// reported state (`pending` includes the application window).
    pub fn pending_changes(&mut self, i: &Value) -> Result<Value, BpaError> {
        let limit = i
            .get("limit")
            .and_then(Value::as_u64)
            .map_or(LIST_DEFAULT, |n| (n as usize).clamp(1, LIST_MAX));
        let wanted = s(i, "state");
        if let Some(w) = wanted
            && !State::ALL.iter().any(|x| x.reported() == w)
        {
            return Err(BpaError::new(
                "MODEL.INVALID_VALUE",
                "state is pending, applied, rejected, expired, invalidated or withdrawn",
            ));
        }
        let filter = PendingFilter {
            branch: s(i, "branch").map(str::to_string),
            initiator: s(i, "initiator").map(str::to_string),
            // a final state never changes, so the store can select it
            state: wanted.filter(|w| *w != "pending").map(str::to_string),
            ..PendingFilter::default()
        };
        let mut items = Vec::new();
        for id in self.store.pending_change_ids(&filter)? {
            let rec = self.load_pending(&id)?;
            if wanted.is_none_or(|w| state_of(&rec).reported() == w) {
                items.push(view(&rec));
                if items.len() >= limit {
                    break;
                }
            }
        }
        Ok(json!({ "items": items }))
    }

    /// `sweep_pending_changes {limit?}` (DSN-DVM-552): expire the pending changes whose
    /// expiry passed and resume the applications whose lease passed.
    pub fn sweep_pending_changes(&mut self, i: &Value) -> Result<Value, BpaError> {
        let limit = i.get("limit").and_then(Value::as_u64).map(|n| n as usize);
        let (mut expired, mut resumed) = (Vec::new(), Vec::new());
        let due = PendingFilter {
            state: Some(State::Awaiting.name().into()),
            due: Some(self.now.clone()),
            limit,
            ..PendingFilter::default()
        };
        for id in self.store.pending_change_ids(&due)? {
            if state_of(&self.load_pending(&id)?) == State::Expired {
                expired.push(json!(id));
            }
        }
        let stuck = PendingFilter {
            state: Some(State::Applying.name().into()),
            limit,
            ..PendingFilter::default()
        };
        for id in self.store.pending_change_ids(&stuck)? {
            if state_of(&self.load_pending(&id)?) != State::Applying {
                resumed.push(json!(id));
            }
        }
        Ok(json!({"expired": expired, "resumed": resumed}))
    }

    // ---- decisions (IF-DVM-028) ----

    /// The `incompatible_duty` check of STD-LGS-042 over the incompatible duties of all
    /// requirements, each on the object of its requirement: the details of the first
    /// violation by one of `actors`, or `None`. A duty is a port call of a process that
    /// ended `committed`.
    ///
    /// The duties are found by reading the journals of the recorded processes, which is
    /// linear in their number; the design has no index of duties by object and port
    /// (DSN-DVM-741 states the rule only).
    pub(crate) fn duty_violation(
        &mut self,
        rec: &Value,
        actors: &[String],
    ) -> Result<Option<Value>, BpaError> {
        // for a change set the duty is checked on the objects its preview changes
        // (STD-LGS-042 since BPA 1.0-rc10)
        let objects: Option<Vec<String>> = rec.get("objects").and_then(Value::as_array).map(|l| {
            l.iter()
                .filter_map(|o| o.as_str().map(str::to_string))
                .collect()
        });
        let wanted: Vec<(String, String)> = rec["requirements"]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|r| {
                let on = match &objects {
                    Some(o) => o.clone(),
                    None => vec![s(r, "object_id").unwrap_or_default().to_string()],
                };
                r["incompatible"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .flat_map(|port| on.iter().map(move |o| (o.clone(), port.to_string())))
                    .collect::<Vec<_>>()
            })
            .collect();
        if wanted.is_empty() || actors.is_empty() {
            return Ok(None);
        }
        // the committed port calls of the actors on the duties' ports: (port, principal, object)
        let mut duties: Vec<(String, String, String)> = Vec::new();
        let mut ids: Vec<String> = self.store.process_ids()?;
        ids.extend(
            self.store
                .meta("runs")?
                .and_then(|v| v.as_array().cloned())
                .unwrap_or_default()
                .iter()
                .filter_map(|v| v.as_str().map(str::to_string)),
        );
        for pid in ids {
            let Ok(journal) = self.journal_full(&pid) else {
                continue;
            };
            let inv = &journal["invocation"];
            let Some(port) = s(inv, "port").filter(|p| wanted.iter().any(|(_, w)| w == p)) else {
                continue;
            };
            let Some(principal) =
                s(&journal["context"], "principal").filter(|p| actors.iter().any(|a| a == p))
            else {
                continue;
            };
            if !self
                .metering_record(&pid)
                .is_ok_and(|m| s(&m, "outcome") == Some("ok"))
            {
                continue;
            }
            let branch = s(inv, "branch").unwrap_or("main");
            let Some(oid) = self.invocation_target(branch, &inv["target"])? else {
                continue;
            };
            duties.push((port.to_string(), principal.to_string(), oid));
        }
        for (oid, port) in &wanted {
            if let Some((_, principal, _)) = duties.iter().find(|(p, _, o)| p == port && o == oid) {
                return Ok(Some(
                    json!({"sod": "incompatible_duty", "duty": port, "principal": principal}),
                ));
            }
        }
        Ok(None)
    }

    /// The object a recorded port call targeted: an identifier, or a URI resolved on the
    /// branch as it is now.
    fn invocation_target(
        &mut self,
        branch: &str,
        target: &Value,
    ) -> Result<Option<String>, BpaError> {
        let Some(t) = target.as_str() else {
            return Ok(None);
        };
        if !t.starts_with("ubos://") {
            return Ok(Some(t.to_string()));
        }
        let Ok(p) = ubos_types::addr::parse_uri(target) else {
            return Ok(None);
        };
        let mut repo = Repo::new(self.store.as_mut(), &self.registry);
        let Ok(cseq) = repo.ordinal(branch, None) else {
            return Ok(None);
        };
        Ok(repo
            .object_by_slug(
                branch,
                cseq,
                s(&p, "class").unwrap_or_default(),
                s(&p, "slug").unwrap_or_default(),
            )?
            .map(|(oid, _)| oid))
    }

    /// `approve {pending_change_id, approver, decision?, preview?, …}` (STD-LGS-043,
    /// IF-DVM-028): record an approval or a rejection of a pending change. The approval
    /// that completes the requirements applies the changes in a new process
    /// (STD-TXN-060). A decision on a pending change that is no longer pending, or that is
    /// being applied, returns it as it is; with `refuse_ended` it is refused with
    /// `FLOW.TRANSITION_NOT_ALLOWED` naming the state ([`not_awaiting`]).
    pub fn approve(&mut self, i: &Value) -> Result<Value, BpaError> {
        let id = s(i, "pending_change_id").ok_or_else(not_found)?.to_string();
        for _ in 0..CAS_ATTEMPTS {
            let mut rec = self.load_pending(&id)?;
            if state_of(&rec) != State::Awaiting {
                return not_awaiting(&rec, i);
            }
            // the checks and the item are those of every approval (FR-FLOW-046)
            let (a, reject) = self.approval_item(&rec, i)?;
            rec["approvals"].as_array_mut().expect("approvals").push(a);
            if reject {
                fire(&mut rec, Event::Reject)?;
                rec["ended_at"] = json!(self.now);
                if self.put_pending(&mut rec)? {
                    self.pending_ended(&mut rec)?;
                    self.pending_event(&rec, "PendingChangeRejected")?;
                    return Ok(view(&rec));
                }
            } else if satisfied(&rec) {
                // the application window opens with the final approval (DSN-DVM-551)
                fire(&mut rec, Event::FinalApproval)?;
                rec["applying_until"] = json!(self.lease()?);
                // the final approval applies the change in a new process (STD-TXN-060);
                // its identifier is kept so that a resumed application is the same process
                if rec.get("applying_process").is_none() {
                    self.next_process += 1;
                    rec["applying_process"] =
                        json!(crate::versioning::process_id(self.next_process));
                }
                if self.put_pending(&mut rec)? {
                    return Ok(view(&self.apply_pending(rec)?));
                }
            } else {
                fire(&mut rec, Event::Approval)?;
                if self.put_pending(&mut rec)? {
                    self.approval_tasks_sync(&rec)?;
                    return Ok(view(&rec));
                }
            }
        }
        Err(BpaError::new(
            "TXN.HEAD_MOVED",
            "the pending change is being changed by other requests",
        ))
    }

    /// `withdraw_pending_change {pending_change_id}` with the principal of the input: the
    /// requester takes the request back (UBS-SYS-DVM-05 §2). Only the requester may; a
    /// pending change that is no longer pending is returned as it is, or refused with
    /// `refuse_ended` ([`not_awaiting`]).
    pub fn withdraw_pending_change(&mut self, i: &Value) -> Result<Value, BpaError> {
        let id = s(i, "pending_change_id").ok_or_else(not_found)?.to_string();
        let who = s(i, "principal").unwrap_or(&self.principal).to_string();
        for _ in 0..CAS_ATTEMPTS {
            let mut rec = self.load_pending(&id)?;
            if s(&rec, "initiator") != Some(who.as_str()) {
                return Err(BpaError::with_details(
                    "IAM.DENIED",
                    json!({"withdraw": "requester_only", "principal": who}),
                ));
            }
            if state_of(&rec) != State::Awaiting {
                return not_awaiting(&rec, i);
            }
            fire(&mut rec, Event::Withdraw)?;
            rec["ended_at"] = json!(self.now);
            rec["withdrawn_by"] = json!(who);
            if let Some(r) = s(i, "reason").filter(|r| !r.is_empty()) {
                rec["withdraw_reason"] = json!(r);
            }
            // the approvals given so far are void and stay visible (STD-TXN-060 since
            // 1.0-rc10, finding B-7)
            if rec["approvals"].as_array().is_some_and(|a| !a.is_empty()) {
                rec["voided"] = rec["approvals"].take();
                rec["approvals"] = json!([]);
            }
            if self.put_pending(&mut rec)? {
                self.pending_ended(&mut rec)?;
                self.pending_event(&rec, "PendingChangeWithdrawn")?;
                return Ok(view(&rec));
            }
        }
        Err(BpaError::new(
            "TXN.HEAD_MOVED",
            "the pending change is being changed by other requests",
        ))
    }

    /// `reassign_pending_change {pending_change_id, principal?, to, comment?}`
    /// (STD-LGS-041 since 1.0-rc12, finding LV-5): a named approver who has not decided
    /// passes the place in the requirements to another principal, who is neither a maker
    /// nor has decided. The reassignment is recorded (`reassignments`) and emits
    /// `PendingChangeReassigned`.
    pub fn reassign_pending_change(&mut self, i: &Value) -> Result<Value, BpaError> {
        let id = s(i, "pending_change_id").ok_or_else(not_found)?.to_string();
        let who = s(i, "principal").unwrap_or(&self.principal).to_string();
        for _ in 0..CAS_ATTEMPTS {
            let mut rec = self.load_pending(&id)?;
            let Some(to) = s(i, "to").filter(|t| !t.is_empty()).map(str::to_string) else {
                return Err(BpaError::new(
                    "MODEL.DECLARATION_INCOMPLETE",
                    "a reassignment names the new approver",
                ));
            };
            if state_of(&rec) != State::Awaiting {
                return Err(ended(&rec));
            }
            let decided: Vec<String> = rec["approvals"]
                .as_array()
                .into_iter()
                .flatten()
                .flat_map(|a| [s(a, "approver"), s(a, "on_behalf_of")])
                .flatten()
                .map(str::to_string)
                .collect();
            let named = |r: &Value, p: &str| {
                r["principals"]
                    .as_array()
                    .is_some_and(|ps| ps.iter().any(|x| x.as_str() == Some(p)))
            };
            let places: Vec<usize> = rec["requirements"]
                .as_array()
                .into_iter()
                .flatten()
                .enumerate()
                .filter(|(_, r)| r["step"] == json!("approval") && named(r, &who))
                .map(|(n, _)| n)
                .collect();
            if places.is_empty() || decided.contains(&who) {
                return Err(BpaError::with_details(
                    "IAM.DENIED",
                    json!({"approval": "not_eligible", "principal": who}),
                ));
            }
            let makers: Vec<String> = match rec["makers"].as_array().filter(|m| !m.is_empty()) {
                Some(m) => m
                    .iter()
                    .filter_map(|x| x.as_str().map(str::to_string))
                    .collect(),
                None => [s(&rec, "initiator"), s(&rec["requester"], "on_behalf_of")]
                    .into_iter()
                    .flatten()
                    .map(str::to_string)
                    .collect(),
            };
            if makers.contains(&to) {
                return Err(BpaError::with_details(
                    "IAM.DENIED",
                    json!({"sod": "maker_checker", "principal": to}),
                ));
            }
            if decided.contains(&to) {
                return Err(BpaError::with_details(
                    "IAM.DENIED",
                    json!({"sod": "one_decision_per_principal", "principal": to}),
                ));
            }
            for n in &places {
                if let Some(ps) = rec["requirements"][*n]["principals"].as_array_mut() {
                    if ps.iter().any(|x| x.as_str() == Some(to.as_str())) {
                        ps.retain(|x| x.as_str() != Some(who.as_str()));
                    } else if let Some(x) = ps.iter_mut().find(|x| x.as_str() == Some(who.as_str()))
                    {
                        *x = json!(to);
                    }
                }
            }
            let mut item = json!({"from": who, "to": to, "at": self.now, "requirements": places});
            if let Some(c) = s(i, "comment").filter(|c| !c.is_empty()) {
                item["comment"] = json!(c);
            }
            match rec["reassignments"].as_array_mut() {
                Some(list) => list.push(item),
                None => rec["reassignments"] = json!([item]),
            }
            if self.put_pending(&mut rec)? {
                self.pending_event(&rec, "PendingChangeReassigned")?;
                return Ok(view(&rec));
            }
        }
        Err(BpaError::new(
            "TXN.HEAD_MOVED",
            "the pending change is being changed by other requests",
        ))
    }

    // ---- application (DSN-DVM-551) ----

    /// The applying process of a pending change in `applying`: the commit-time checks on
    /// the approvals, then the commit of the stored changes with full re-validation at the
    /// current head, the requester as initiator. Ends the pending change `applied` or
    /// `invalidated`; a storage failure leaves it `applying` for a later resumption.
    fn apply_pending(&mut self, mut rec: Value) -> Result<Value, BpaError> {
        let id = s(&rec, "pending_change_id").unwrap_or_default().to_string();
        let branch = s(&rec, "target_branch").unwrap_or_default().to_string();
        // separation of duties holds at the commit, for every approver and every principal
        // acted for (STD-TXN-060 since 1.0-rc9, STD-LGS-042)
        if let Some(problem) = self.approvals_hold(&rec)? {
            self.void(&mut rec, problem.code, problem.details)?;
            return self.end_application(rec, "PendingChangeInvalidated");
        }
        let initiator = s(&rec, "initiator").unwrap_or_default().to_string();
        let mut process = rec["requester"].as_object().cloned().unwrap_or_default();
        let applying = s(&rec, "applying_process")
            .map(str::to_string)
            .unwrap_or_else(|| applying_process(&id));
        // STD-TXN-081 since 1.0-rc11 (finding SG-5): the timeout of a saga step fences
        // its deferred process — a key that has an outcome of another process ends the
        // pending change `invalidated` with the code of that outcome
        let saga_key = rec.get("saga_key").filter(|k| k.is_object()).cloned();
        if let Some(code) = self.saga_key_taken(saga_key.as_ref(), &applying)? {
            self.void(&mut rec, &code, None)?;
            return self.end_application(rec, "PendingChangeInvalidated");
        }
        process.insert("process_id".into(), json!(applying));
        process.insert("initiator".into(), json!(initiator));
        process.insert("kind".into(), json!("action"));
        process.insert("effects".into(), rec["effects"].clone());
        process.insert("idempotency_key".into(), json!({"pending_change": id}));
        if self.store.process_rec(&id)?.is_some() {
            process.insert("parent_process".into(), json!(id));
        }
        let committed = self.commit_pending(&rec, &branch, Value::Object(process));
        match committed {
            Ok(r) => {
                fire(&mut rec, Event::Flushed)?;
                rec["cseq"] = r["cseq"].clone();
                if let Some(c) = r.get("commit_id").filter(|c| !c.is_null()) {
                    rec["commit_id"] = c.clone();
                }
                rec["applied_by"] = json!(applying);
                rec["ended_at"] = json!(self.now);
                if let Some(m) = rec.as_object_mut() {
                    m.remove("applying_until");
                }
                let starts = rec.get("starts").cloned();
                let rec = self.end_application(rec, "PendingChangeApplied")?;
                // STD-ISA-056: the instances the applied changes created run now, as those
                // of a process that committed at once do (an instance that already
                // advanced is only advanced again, which changes nothing)
                if let Some(st) = starts {
                    // the approvals that let the instances start: the audit trail of what
                    // their steps change names them (PH-3 part 5c, DEC-123)
                    let evidence = crate::approvals::evidence(&rec);
                    for iid in st["instances"].as_array().into_iter().flatten() {
                        let Some(iid) = iid.as_str() else { continue };
                        self.wf_approved_by(&branch, iid, &evidence)?;
                        self.wf_started_by(&branch, iid, &st["who"])?;
                        self.wf_run(&branch, iid)?;
                    }
                }
                Ok(rec)
            }
            // the storage is unavailable: the application is resumed after its lease
            Err(e) if e.code.starts_with("NOD.") => Err(e),
            Err(e) => {
                if let Some(code) = self.saga_key_taken(saga_key.as_ref(), &applying)? {
                    // the key was taken while the commit was made: its flush failed
                    self.void(&mut rec, &code, None)?;
                } else if e.code == "TXN.HEAD_MOVED" {
                    let changed = self.changed_bases(&rec)?;
                    if !changed.is_empty() {
                        rec["changed_since"] = Value::Array(changed);
                    }
                    self.void(&mut rec, e.code, None)?;
                } else {
                    self.void(&mut rec, e.code, e.details.clone())?;
                }
                self.end_application(rec, "PendingChangeInvalidated")
            }
        }
    }

    /// The code under which the key of a saga step is taken by another process than
    /// `applying`: the code of an `error` or `timed_out` outcome, `LOGIC.CANCELLED` for an
    /// `ok` outcome of another process.
    fn saga_key_taken(
        &mut self,
        key: Option<&Value>,
        applying: &str,
    ) -> Result<Option<String>, BpaError> {
        let Some(key) = key else {
            return Ok(None);
        };
        let Some(o) = self.store.saga_outcome(key)? else {
            return Ok(None);
        };
        if s(&o, "process_id") == Some(applying) {
            return Ok(None);
        }
        Ok(Some(s(&o, "code").unwrap_or("LOGIC.CANCELLED").to_string()))
    }

    /// Write the end of an application. The compare-and-set can only lose against a
    /// reader that took the lease of this application; that reader ends it.
    fn end_application(&mut self, mut rec: Value, event: &str) -> Result<Value, BpaError> {
        if self.put_pending(&mut rec)? {
            self.pending_ended(&mut rec)?;
            self.pending_event(&rec, event)?;
            return Ok(rec);
        }
        let id = s(&rec, "pending_change_id").unwrap_or_default().to_string();
        self.store.pending_change_rec(&id)?.ok_or_else(not_found)
    }

    /// The commit of the applying process, as the commit of an execution (the transitions
    /// and guards of the deferred process are handed to it, STD-ISA-017). Idempotent
    /// under the key of the pending change: a commit already made is returned.
    fn commit_pending(
        &mut self,
        rec: &Value,
        branch: &str,
        process: Value,
    ) -> Result<Value, BpaError> {
        let now = self.now.clone();
        Repo::new(self.store.as_mut(), &self.registry).check_active(branch, &now)?;
        let mut next = self.next_process;
        let mut p = crate::versioning::process(
            self.store.as_mut(),
            Some(&process),
            "action",
            &mut next,
            &self.principal,
        )?;
        self.next_process = next;
        let input = json!({"branch": branch, "changes": rec["changes"], "process": p.p});
        let idem = Engine::idempotency(&p, &input)?;
        // the commit references the pending change, its preview and the approvers
        // (STD-LGS-043); only this process sets the member (`versioning::process` drops
        // one a caller gives)
        p.p["approvals"] = crate::approvals::evidence(rec);
        // the effects held since the request are released by this commit under the
        // identifiers the deferring process gave them (STD-TXN-060 since 1.0-rc10,
        // finding B-2): `<deferring process>/<n>`, as `emit.event` answered them
        if rec["effects"].as_array().is_some_and(|e| !e.is_empty()) {
            p.p["effects_as"] = rec["pending_change_id"].clone();
        }
        // STD-CTX-001 (1.0-rc12): the origin of each write, as the deferring process had it
        if let Some(o) = rec.get("origins").filter(|o| o.is_object()) {
            p.p["origins"] = o.clone();
        }
        // STD-TXN-081 since 1.0-rc11 (finding SG-5): the outcome `ok` of a deferred step
        // process of a saga is recorded in the applying commit
        if let Some(k) = rec.get("saga_key").filter(|k| k.is_object()) {
            p.p[crate::sagas::OUTCOME_MEMBER] =
                crate::sagas::outcome(k, "ok", rec["result"].clone(), Some(&p.id));
        }
        if let Some((scope, key, hash)) = &idem
            && let Some(result) = self.replay(scope, key, hash)?
        {
            return Ok(result);
        }
        let mut flow = ubos_flow::Flow::default();
        for (oid, m) in rec["flow"]["transitions"].as_object().into_iter().flatten() {
            flow.transitions.insert(
                oid.clone(),
                ubos_flow::Moved {
                    from: s(m, "from").unwrap_or_default().to_string(),
                    to: s(m, "to").unwrap_or_default().to_string(),
                    fields: m["fields"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|f| f.as_str().map(str::to_string))
                        .collect(),
                },
            );
        }
        flow.guards = rec["flow"]["guards"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        flow.tables = rec["flow"]["tables"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|t| t.as_str().map(str::to_string))
            .collect();
        let meta = self.branch_meta(branch)?;
        let refs = self.refs_indexed(branch)?;
        let committed = commit_on(
            self.store.as_mut(),
            &self.registry,
            &self.now,
            &input,
            &p,
            false,
            &meta,
            self.max_inputs,
            idem,
            false,
            self.max_violations,
            &mut self.rules,
            Some(&flow),
            refs,
        );
        let (r, classes, effects) = match committed {
            Ok(x) => x,
            Err(e) => {
                if !e.code.starts_with("NOD.") {
                    record(self.store.as_mut(), &p, "failed", None, 0)?;
                }
                return Err(e);
            }
        };
        self.touch_branch(branch)?;
        record(
            self.store.as_mut(),
            &p,
            "committed",
            Some((branch, r["cseq"].as_u64().unwrap_or_default())),
            effects,
        )?;
        let calendar = crate::timers::writes_calendar(&self.registry, &classes);
        self.instances.extend(classes);
        self.log_policy_changes(branch, &r)?;
        if calendar {
            // STD-TXN-091 since 1.0-rc11: the due rules that read a calendar follow it
            self.calendar_changed(branch)?;
        }
        Ok(r)
    }
}

/// The settings key of the pending change of a saga attempt (STD-TXN-081).
fn saga_waiting_key(key: &Value) -> Result<String, BpaError> {
    let id = content_id("ubos.chunk.v1", key)?;
    Ok(format!("saga-waiting:{id}"))
}

/// The settings key of a deferred request under an idempotency key.
fn request_key(request: &Value) -> Result<String, BpaError> {
    let id = content_id(
        "ubos.chunk.v1",
        &json!({"scope": request["scope"], "key": request["key"]}),
    )?;
    Ok(format!("pending-request:{id}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn final_states_absorb_every_event() {
        let events = [
            Event::Approval,
            Event::FinalApproval,
            Event::Flushed,
            Event::Voided,
            Event::Reject,
            Event::Withdraw,
            Event::Expire,
        ];
        for st in State::ALL {
            for ev in events {
                let to = step(st, ev);
                if st.is_final() {
                    assert_eq!(to, None, "{st:?} on {ev:?}");
                }
            }
        }
        // invalidation is final: no event leads back to awaiting
        assert!(
            events
                .iter()
                .all(|e| step(State::Invalidated, *e).is_none())
        );
        // the application window accepts no decision and does not expire
        for ev in [
            Event::Approval,
            Event::FinalApproval,
            Event::Reject,
            Event::Withdraw,
            Event::Expire,
        ] {
            assert_eq!(step(State::Applying, ev), None);
        }
        assert_eq!(step(State::Applying, Event::Flushed), Some(State::Applied));
        assert_eq!(
            step(State::Applying, Event::Voided),
            Some(State::Invalidated)
        );
    }

    #[test]
    fn applying_process_is_a_uuid_derived_from_the_pending_change() {
        let a = applying_process("01890a5d-ac96-71f5-8000-0000000001f5");
        assert!(names::matches("uuid", &a), "{a}");
        assert_eq!(a, applying_process("01890a5d-ac96-71f5-8000-0000000001f5"));
        assert_ne!(a, applying_process("01890a5d-ac96-71f6-8000-0000000001f6"));
    }

    #[test]
    fn default_expiry_is_thirty_days() {
        assert_eq!(
            plus("2026-03-15T10:00:00.000000Z", "P30D").unwrap(),
            "2026-04-14T10:00:00.000000Z"
        );
    }
}

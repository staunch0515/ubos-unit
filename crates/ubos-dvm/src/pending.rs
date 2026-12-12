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
//! | `approve` | `{pending_change_id, approver, decision?, preview?, comment?, auth_level?, on_behalf_of?, roles?, signature?}` | the view after the decision |
//! | `withdraw_pending_change` | `{pending_change_id}` and the principal | the view (`withdrawn`); kernel operation, no counterpart in BPA 1.0-rc9 |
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
//! Hooks for the approval rules of PH-2 step 4c (STD-LGS-041…043), which this part does
//! not implement: [`Engine::approval_counts`] decides at each decision whether the
//! approver is eligible and which requirements the approval counts for (here: every
//! `approval` requirement, no eligibility or separation-of-duties check), and
//! [`Engine::approvals_hold`] is the check point of the applying process (here: the
//! `incompatible_duty` check that STD-TXN-060 itself requires at the commit).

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

fn state_of(rec: &Value) -> State {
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
                for k in ["roles", "principals", "incompatible", "expires_in"] {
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
fn plus(now: &str, duration: &str) -> Result<String, BpaError> {
    let us = ubos_expr::value::parse_duration(duration)?;
    let us = i64::try_from(us)
        .map_err(|_| BpaError::new("MODEL.INVALID_VALUE", "the duration is too long"))?;
    let t = ubos_types::time::parse_instant(now)?
        .checked_add_signed(chrono::Duration::microseconds(us))
        .ok_or_else(|| BpaError::new("MODEL.INVALID_VALUE", "the expiry is out of range"))?;
    Ok(ubos_types::time::format_instant(&t))
}

/// The process identifier of the application of a pending change: derived from the
/// pending change, so that a resumed application is the same process.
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
        "initiator",
        "requested_at",
        "ended_at",
    ] {
        if let Some(v) = rec.get(k).filter(|v| !v.is_null()) {
            out.insert(k.into(), v.clone());
        }
    }
    Value::Object(out)
}

/// Whether the approvals of a record satisfy its requirements (STD-LGS-041): the count of
/// each `approval` requirement among the approvals that count for it, any approval for a
/// `second_person` step and a signed approval for a `signature` step.
pub fn satisfied(rec: &Value) -> bool {
    let approvals: Vec<&Value> = rec["approvals"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|a| s(a, "decision") == Some("approve"))
        .collect();
    for (n, req) in rec["requirements"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
    {
        let ok = match s(req, "step") {
            Some("approval") => {
                let have = approvals
                    .iter()
                    .filter(|a| {
                        a["counts_for"]
                            .as_array()
                            .is_some_and(|c| c.iter().any(|x| x.as_u64() == Some(n as u64)))
                    })
                    .count() as u64;
                have >= req["count"].as_u64().unwrap_or(1)
            }
            Some("second_person") => !approvals.is_empty(),
            Some("signature") => approvals
                .iter()
                .any(|a| a.get("signature").is_some_and(truthy)),
            _ => true,
        };
        if !ok {
            return false;
        }
    }
    true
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
        i: &Value,
        p: &Process,
        flow: &ubos_flow::Flow,
    ) -> Result<(), BpaError> {
        let mut pc = p.p.clone();
        pc["serializable"] = i.get("serializable").cloned().unwrap_or(json!(false));
        pc["reads"] = json!(core.reads);
        pc["effects"] = json!(core.effects);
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
        self.store.outbox_push(&[json!({
            "effect_id": format!("pending-change/{id}/{kind}"),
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
                _ => return Ok(rec),
            }
        }
        Err(BpaError::new(
            "TXN.HEAD_MOVED",
            "the pending change is being changed by other requests",
        ))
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

    /// Hook of PH-2 step 4c (STD-LGS-041, -042): whether `approver` may decide on the
    /// pending change now, and the positions of the `approval` requirements the decision
    /// counts for. An ineligible approver is `IAM.DENIED` with the reason in the details.
    ///
    /// This part implements no eligibility rule: the decision counts for every `approval`
    /// requirement. Step 4c adds the roles and principals of the requirements, the order,
    /// delegations (`on_behalf_of`), maker-checker, one decision per principal and the
    /// `incompatible_duty` check at the decision (see [`Engine::duty_violation`]).
    pub(crate) fn approval_counts(
        &mut self,
        rec: &Value,
        _input: &Value,
        _approver: &str,
    ) -> Result<Vec<usize>, BpaError> {
        Ok(rec["requirements"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
            .filter(|(_, r)| s(r, "step") == Some("approval"))
            .map(|(n, _)| n)
            .collect())
    }

    /// Hook of PH-2 step 4c and check point of the applying process (STD-TXN-060
    /// "Commit-time checks", DSN-DVM-551): whether the approvals of the pending change
    /// still hold when it is committed. Returns the details of the first check that
    /// fails; the pending change is then invalidated with `IAM.DENIED`.
    ///
    /// This part evaluates the `incompatible_duty` check of STD-LGS-042 for every approver
    /// and every principal acted for; step 4c adds what else must hold at the commit (a
    /// delegation still in force, for instance).
    pub(crate) fn approvals_hold(&mut self, rec: &Value) -> Result<Option<Value>, BpaError> {
        let actors: Vec<String> = rec["approvals"]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|a| [s(a, "approver"), s(a, "on_behalf_of")])
            .flatten()
            .map(str::to_string)
            .collect();
        self.duty_violation(rec, &actors)
    }

    /// The `incompatible_duty` check of STD-LGS-042 over the incompatible duties of all
    /// requirements, each on the object of its requirement: the details of the first
    /// violation by one of `actors`, or `None`. A duty is a port call of a process that
    /// ended `committed`.
    ///
    /// The duties are found by reading the journals of the recorded processes, which is
    /// linear in their number; an index of duties by object and port belongs to step 4c
    /// (DSN-DVM-741).
    pub(crate) fn duty_violation(
        &mut self,
        rec: &Value,
        actors: &[String],
    ) -> Result<Option<Value>, BpaError> {
        let wanted: Vec<(String, String)> = rec["requirements"]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|r| {
                let oid = s(r, "object_id").unwrap_or_default().to_string();
                r["incompatible"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(move |port| (oid.clone(), port.to_string()))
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
    /// being applied, returns it as it is.
    pub fn approve(&mut self, i: &Value) -> Result<Value, BpaError> {
        let id = s(i, "pending_change_id").ok_or_else(not_found)?.to_string();
        for _ in 0..CAS_ATTEMPTS {
            let mut rec = self.load_pending(&id)?;
            if state_of(&rec) != State::Awaiting {
                return Ok(view(&rec));
            }
            let approver = s(i, "approver").filter(|a| !a.is_empty()).ok_or_else(|| {
                BpaError::new(
                    "MODEL.DECLARATION_INCOMPLETE",
                    "an approval names its approver",
                )
            })?;
            let decision = match i.get("decision") {
                None | Some(Value::Null) => "approve",
                Some(d) => d
                    .as_str()
                    .filter(|d| matches!(*d, "approve" | "reject"))
                    .ok_or_else(|| {
                        BpaError::new("MODEL.INVALID_VALUE", "decision is approve or reject")
                    })?,
            };
            // the request names the preview it decides on (STD-LGS-043 since 1.0-rc9); the
            // current preview when it names none
            if let Some(pv) = i.get("preview").filter(|v| !v.is_null())
                && pv != &rec["preview"]
            {
                return Err(BpaError::with_details(
                    "IAM.DENIED",
                    json!({"approval": "preview_mismatch", "principal": approver}),
                ));
            }
            let step = {
                let reqs = rec["requirements"].as_array().cloned().unwrap_or_default();
                if reqs.iter().any(|r| s(r, "step") == Some("approval")) {
                    "approval".to_string()
                } else {
                    reqs.first()
                        .and_then(|r| s(r, "step"))
                        .unwrap_or("approval")
                        .to_string()
                }
            };
            let counts_for = self.approval_counts(&rec, i, approver)?;
            let mut a = json!({"approver": approver, "decision": decision, "preview": rec["preview"],
                "at": self.now, "auth_level": s(i, "auth_level").unwrap_or("basic"), "step": step});
            if step == "approval" {
                a["counts_for"] = json!(counts_for);
            }
            for k in ["on_behalf_of", "comment", "signature"] {
                if let Some(v) = i.get(k).filter(|v| !v.is_null()) {
                    a[k] = v.clone();
                }
            }
            rec["approvals"].as_array_mut().expect("approvals").push(a);
            if decision == "reject" {
                fire(&mut rec, Event::Reject)?;
                rec["ended_at"] = json!(self.now);
                if self.put_pending(&mut rec)? {
                    self.pending_event(&rec, "PendingChangeRejected")?;
                    return Ok(view(&rec));
                }
            } else if satisfied(&rec) {
                // the application window opens with the final approval (DSN-DVM-551)
                fire(&mut rec, Event::FinalApproval)?;
                rec["applying_until"] = json!(self.lease()?);
                if self.put_pending(&mut rec)? {
                    return Ok(view(&self.apply_pending(rec)?));
                }
            } else {
                fire(&mut rec, Event::Approval)?;
                if self.put_pending(&mut rec)? {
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
    /// pending change that is no longer pending is returned as it is.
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
                return Ok(view(&rec));
            }
            fire(&mut rec, Event::Withdraw)?;
            rec["ended_at"] = json!(self.now);
            if let Some(r) = s(i, "reason").filter(|r| !r.is_empty()) {
                rec["withdraw_reason"] = json!(r);
            }
            if self.put_pending(&mut rec)? {
                self.pending_event(&rec, "PendingChangeWithdrawn")?;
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
        // acted for (STD-TXN-060 since 1.0-rc9; the check point of step 4c)
        if let Some(details) = self.approvals_hold(&rec)? {
            self.void(&mut rec, "IAM.DENIED", Some(details))?;
            return self.end_application(rec, "PendingChangeInvalidated");
        }
        let initiator = s(&rec, "initiator").unwrap_or_default().to_string();
        let mut process = rec["requester"].as_object().cloned().unwrap_or_default();
        process.insert("process_id".into(), json!(applying_process(&id)));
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
                rec["applied_by"] = json!(applying_process(&id));
                rec["ended_at"] = json!(self.now);
                if let Some(m) = rec.as_object_mut() {
                    m.remove("applying_until");
                }
                self.end_application(rec, "PendingChangeApplied")
            }
            // the storage is unavailable: the application is resumed after its lease
            Err(e) if e.code.starts_with("NOD.") => Err(e),
            Err(e) => {
                if e.code == "TXN.HEAD_MOVED" {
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

    /// Write the end of an application. The compare-and-set can only lose against a
    /// reader that took the lease of this application; that reader ends it.
    fn end_application(&mut self, mut rec: Value, event: &str) -> Result<Value, BpaError> {
        if self.put_pending(&mut rec)? {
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
        let p = crate::versioning::process(
            self.store.as_mut(),
            Some(&process),
            "action",
            &mut next,
            &self.principal,
        )?;
        self.next_process = next;
        let input = json!({"branch": branch, "changes": rec["changes"], "process": p.p});
        let idem = Engine::idempotency(&p, &input)?;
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
        self.instances.extend(classes);
        self.log_policy_changes(branch, &r)?;
        Ok(r)
    }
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

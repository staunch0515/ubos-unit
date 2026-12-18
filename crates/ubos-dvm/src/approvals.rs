//! Approval requirements, separation of duties and approval evidence in the kernel (PH-2
//! step 4c, DEC-101): STD-LGS-041, STD-LGS-042 and STD-LGS-043 of BPA 1.0-rc9 with the
//! commit-time check of STD-TXN-060, DSN-DVM-740 (approval requirements), DSN-DVM-741
//! (maker–checker and separation of duties), DSN-DVM-742 (approval evidence) and
//! DSN-DVM-745 (delegation). The formal reference is `verify/models/approval.tla`
//! (`SoDAtCommit`).
//!
//! The pending changes themselves (their states, storage, expiry and application) are in
//! [`crate::pending`]; this module decides who may decide on one:
//!
//! - **The directory of principals** (STD-ISA-071, adapter operation `principal`): the
//!   clearances and roles of a principal, kept with the settings of the VAE. The roles of
//!   a principal acted for are those of the directory (STD-LGS-041).
//! - **Separation of duties** (STD-LGS-042), over the approver and the principal named in
//!   `on_behalf_of`: neither made the request (`maker_checker`; the principal the
//!   requester acted for is a maker as well, DSN-DVM-741), neither decided before
//!   (`one_decision_per_principal`), neither made a committed call of a port a requirement
//!   lists as incompatible on the object of that requirement (`incompatible_duty`). The
//!   last check is made again when the change is applied ([`Engine::approvals_hold`]),
//!   with the delegations of the approvals given on behalf (finding C-11).
//! - **Delegation** (STD-LGS-041 since 1.0-rc9): with `on_behalf_of` the approver holds a
//!   delegation in force from the principal acted for ([`Engine::delegated`]), and the
//!   approval counts once, for that principal. A delegation whose scope names classes
//!   covers the requirements on objects of those classes only.
//! - **Eligibility** (STD-LGS-041): the approval counts for every `approval` requirement
//!   whose `principals` name its principal or whose `roles` it holds (every principal
//!   when the requirement names neither), in the order of a `sequence`.
//! - **Evidence** (STD-LGS-043 since BPA 1.0-rc10): the commit that applies a pending
//!   change carries `approvals: [{pending_change_id, preview, approvers, decisions}]` in
//!   its hashed record ([`evidence`]); only the applying process can set this member.
//! - **Tasks** (DSN-DVM-743): when [`Engine::approval_tasks`] is set, a pending change has
//!   one task of type `approval` per requirement, with the subject
//!   `{kind: "pending_change", id}` and the eligible principals and roles as assignee.
//!   A task is completed when its requirement is met or the change is rejected, and
//!   cancelled when the pending change expires, is invalidated or withdrawn. Tasks are
//!   commits of the platform on `main`, so the switch is off unless a host sets it.
//! - **Change sets** (STD-VER-021 since BPA 1.0-rc10, findings G-1…G-4): the approvals of
//!   a change set take the same path. The requirements are those the sheets of the
//!   target declare for the class `ChangeSet` (`approvals`, `require_signature`,
//!   `maker_checker`; [`Engine::change_set_requirements`]); without a declaration a
//!   protected target requires one approval and another target none. They are fixed when
//!   the change set is submitted for a preview, with the makers — the principal that
//!   opened it, the one that submitted it and the authors of the commits it brings — as
//!   the members `requirements` and `makers` of the change set. A changed preview,
//!   changed declarations and an approval older than `expires_in` void the approvals;
//!   the commit-time checks are made at the merge, and one that fails returns the change
//!   set to `submitted`. The duty check is on the objects the preview changes. The merge
//!   commit carries `approvals: [{change_set_id, preview, approvers, decisions}]`
//!   ([`evidence_of`]) and the tasks have the subject `{kind: "change_set", id}`. Where
//!   an unprotected target declares nothing, one approval by any principal is final.

use crate::delegation::Usage;
use crate::pending::{State, requirement_met, state_of};
use crate::stateful::Engine;
use crate::tasks::{CANCELLED, CLAIMED, COMPLETED, OPEN};
use serde_json::{Value, json};
use ubos_types::{BpaError, values};
use ubos_version::Repo;

/// The task type of the tasks of a pending change.
pub const TASK_TYPE: &str = "approval";
/// The subject kind of those tasks.
pub const SUBJECT_KIND: &str = "pending_change";
/// The subject kind of the approval tasks of a change set.
pub const CHANGE_SET_SUBJECT: &str = "change_set";
/// The port the requirements of a change set name: the action they gate.
pub const CHANGE_SET_PORT: &str = "merge";
/// The role a task is assigned to when its requirement names neither principals nor roles.
pub const ANY_APPROVER_ROLE: &str = "approver";

fn s<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

fn texts(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| x.as_str().map(str::to_string))
        .collect()
}

fn denied(details: Value) -> BpaError {
    BpaError::with_details("IAM.DENIED", details)
}

/// The settings key of a directory entry.
fn directory_key(did: &str) -> String {
    format!("principal:{did}")
}

/// The approval evidence of the commit that applies a pending change (STD-LGS-043): the
/// pending change, its preview and the approvers.
pub fn evidence(rec: &Value) -> Value {
    evidence_of("pending_change_id", rec)
}

/// The approval evidence of a commit made on approvals (STD-LGS-043 since BPA 1.0-rc10,
/// findings C-2, C-3, C-7): what was approved (under `key`), the preview the approvals
/// decided on, the approvers and their decisions in full. The commit that applies a
/// pending change names it by `pending_change_id`; the merge commit of a change set names
/// the change set by `change_set_id` (FR-FLOW-046: one evidence model). The evidence is
/// content of the hashed commit record (`ubos_version::state::commit_identity`).
pub fn evidence_of(key: &str, rec: &Value) -> Value {
    let approvals: Vec<&Value> = rec["approvals"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|a| s(a, "decision") != Some("reject"))
        .collect();
    let approvers: Vec<Value> = approvals
        .iter()
        .filter_map(|a| a.get("approver").cloned())
        .collect();
    let decisions: Vec<Value> = approvals
        .iter()
        .map(|a| {
            let mut d = serde_json::Map::new();
            for k in DECISION_MEMBERS {
                if let Some(v) = a.get(*k).filter(|v| !v.is_null()) {
                    d.insert((*k).to_string(), v.clone());
                }
            }
            Value::Object(d)
        })
        .collect();
    let mut item = serde_json::Map::new();
    item.insert(key.to_string(), rec["pending_change_id"].clone());
    item.insert("preview".into(), rec["preview"].clone());
    item.insert("approvers".into(), Value::Array(approvers));
    item.insert("decisions".into(), Value::Array(decisions));
    json!([item])
}

/// The members of an approval the evidence lists for each decision (STD-LGS-043).
pub const DECISION_MEMBERS: &[&str] = &[
    "approver",
    "on_behalf_of",
    "decision",
    "at",
    "auth_level",
    "comment",
    "signature",
    "step",
];

impl Engine {
    // ---- the directory of principals (STD-ISA-071) ----

    /// `principal {did, clearances?, roles?}` (STD-CONF-005 since BPA 1.0-rc8): register
    /// the clearances (default `internal`) and the roles of a principal in the directory
    /// of the VAE; a later entry replaces the earlier one. Returns the entry
    /// `{did, clearances, roles}` with the roles in order.
    pub fn principal_entry(&mut self, i: &Value) -> Result<Value, BpaError> {
        let did = s(i, "did").ok_or_else(|| {
            BpaError::new(
                "MODEL.DECLARATION_INCOMPLETE",
                "a principal entry names its did",
            )
        })?;
        let invalid = |m: &str| BpaError::new("MODEL.INVALID_VALUE", m);
        let clearances = match i.get("clearances") {
            None => vec!["internal".to_string()],
            Some(Value::Array(l)) => l
                .iter()
                .map(|c| {
                    c.as_str()
                        .filter(|c| values::LEVELS.contains(c))
                        .map(str::to_string)
                })
                .collect::<Option<Vec<_>>>()
                .ok_or_else(|| invalid("clearances are classification levels"))?,
            Some(_) => return Err(invalid("clearances are classification levels")),
        };
        let mut roles = match i.get("roles") {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Array(l)) => l
                .iter()
                .map(|r| r.as_str().map(str::to_string))
                .collect::<Option<Vec<_>>>()
                .ok_or_else(|| invalid("roles are names"))?,
            Some(_) => return Err(invalid("roles are names")),
        };
        roles.sort();
        let entry = json!({"clearances": clearances, "roles": roles});
        self.store.put_meta(&directory_key(did), &entry)?;
        let mut out = entry;
        out["did"] = json!(did);
        Ok(out)
    }

    /// The directory entry of a principal `{did, clearances, roles}`, if it has one.
    pub fn directory_entry(&mut self, did: &str) -> Result<Option<Value>, BpaError> {
        Ok(self.store.meta(&directory_key(did))?.map(|mut e| {
            e["did"] = json!(did);
            e
        }))
    }

    // ---- eligibility and separation of duties (STD-LGS-041, -042) ----

    /// The class of the object of a requirement: of the change that creates it, else of
    /// the object on the target branch.
    fn requirement_class(&mut self, rec: &Value, req: &Value) -> Option<String> {
        let oid = s(req, "object_id")?;
        if let Some(c) = rec["changes"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|c| s(c, "object_id") == Some(oid))
            .and_then(|c| s(c, "class"))
        {
            return Some(c.to_string());
        }
        let branch = s(rec, "target_branch")?.to_string();
        self.object_view(&branch, &json!({}), oid)
            .ok()
            .map(|o| o.0.class)
    }

    /// Whether `approver` may decide on the pending change now (STD-LGS-041, -042), and
    /// the positions of the `approval` requirements the decision counts for.
    ///
    /// The checks, in the order of the reference model: `maker_checker`,
    /// `one_decision_per_principal` and `incompatible_duty` over the approver and the
    /// principal acted for (`IAM.DENIED` with `details.sod`); the delegation of an
    /// approval on behalf (`no_delegation`, `IAM.DELEGATION_EXPIRED`, `delegation_scope`);
    /// eligibility by principals and roles (`not_eligible`) and the order of a sequence
    /// (`out_of_sequence`).
    ///
    /// The roles of the approver are those the request states (`roles`, `role`; the host states
    /// the roles of the session), else those of the directory; the roles of a principal
    /// acted for are those of the directory.
    pub(crate) fn approval_counts(
        &mut self,
        rec: &Value,
        input: &Value,
        approver: &str,
    ) -> Result<Vec<usize>, BpaError> {
        let obo = s(input, "on_behalf_of").filter(|o| !o.is_empty());
        let actors: Vec<String> = [Some(approver), obo]
            .into_iter()
            .flatten()
            .map(str::to_string)
            .collect();
        // maker-checker: the requester, and the principal the requester acted for
        // (a change set has further makers: who opened it and the authors of its commits)
        for maker in [s(rec, "initiator"), s(&rec["requester"], "on_behalf_of")]
            .into_iter()
            .flatten()
            .chain(
                rec["makers"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str),
            )
        {
            if actors.iter().any(|a| a == maker) {
                return Err(denied(json!({"sod": "maker_checker", "principal": maker})));
            }
        }
        // one decision per principal, whether it decided itself or was acted for
        let done: Vec<&str> = rec["approvals"]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|a| [s(a, "approver"), s(a, "on_behalf_of")])
            .flatten()
            .collect();
        if let Some(a) = actors.iter().find(|a| done.contains(&a.as_str())) {
            return Err(denied(
                json!({"sod": "one_decision_per_principal", "principal": a}),
            ));
        }
        if let Some(duty) = self.duty_violation(rec, &actors)? {
            return Err(denied(duty));
        }
        let reqs = rec["requirements"].as_array().cloned().unwrap_or_default();
        // the approval counts for the principal acted for, who must be eligible; the
        // approver holds a delegation in force from it that covers the requirement
        let (principal, roles, covered) = match obo {
            Some(obo) => {
                let mut covered = Vec::with_capacity(reqs.len());
                let mut out_of_scope = None;
                let mut classes: Vec<Option<String>> = reqs
                    .iter()
                    .map(|r| self.requirement_class(rec, r))
                    .collect();
                if classes.is_empty() {
                    classes.push(None);
                }
                for class in classes {
                    let usage = Usage {
                        class,
                        ..Usage::of("approval")
                    };
                    match self.delegated(obo, approver, &usage) {
                        Ok(_) => covered.push(true),
                        Err(e)
                            if e.details
                                .as_ref()
                                .is_some_and(|d| d["approval"] == "delegation_scope") =>
                        {
                            covered.push(false);
                            out_of_scope = Some(e);
                        }
                        Err(e) => return Err(e),
                    }
                }
                if let Some(e) = out_of_scope
                    && !covered.contains(&true)
                {
                    return Err(e);
                }
                (obo, self.directory_roles(obo)?, covered)
            }
            None => {
                let mut stated = input.get("roles").filter(|r| !r.is_null()).map(texts);
                if let Some(r) = s(input, "role").filter(|r| !r.is_empty()) {
                    stated.get_or_insert_with(Vec::new).push(r.to_string());
                }
                let roles = match stated {
                    Some(r) => r,
                    None => self.directory_roles(approver)?,
                };
                (approver, roles, vec![true; reqs.len().max(1)])
            }
        };
        // the approval counts for every requirement its principal is eligible for
        let (mut counts_for, mut in_sequence, mut any) = (Vec::new(), true, false);
        for (n, req) in reqs.iter().enumerate() {
            if s(req, "step") != Some("approval") {
                continue;
            }
            any = true;
            let named = texts(&req["principals"]);
            let wanted = texts(&req["roles"]);
            let open = named.is_empty() && wanted.is_empty();
            let eligible = open
                || named.iter().any(|p| p == principal)
                || wanted.iter().any(|r| roles.contains(r));
            if !eligible || !covered.get(n).copied().unwrap_or(true) {
                continue;
            }
            counts_for.push(n);
            if s(req, "order") == Some("sequence") && !named.is_empty() {
                let given = rec["approvals"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|a| {
                        a["counts_for"]
                            .as_array()
                            .is_some_and(|c| c.iter().any(|x| x.as_u64() == Some(n as u64)))
                    })
                    .count();
                if named.get(given).map(String::as_str) != Some(principal) {
                    in_sequence = false;
                }
            }
        }
        if any && counts_for.is_empty() {
            return Err(denied(
                json!({"approval": "not_eligible", "principal": principal}),
            ));
        }
        if !in_sequence {
            return Err(denied(
                json!({"approval": "out_of_sequence", "principal": principal}),
            ));
        }
        Ok(counts_for)
    }

    /// The `DAT-Approval` item of a decision on what `rec` describes — a pending change,
    /// or a change set with declared requirements (FR-FLOW-046: one mechanism and one
    /// item) — after the checks of STD-LGS-041…043: the request names an approver and a
    /// decision (`approve` when absent), the preview it names is the current one
    /// (`preview_mismatch`), and the approver may decide ([`Engine::approval_counts`]).
    /// Returns the item and whether it rejects; nothing is recorded here.
    pub(crate) fn approval_item(
        &mut self,
        rec: &Value,
        i: &Value,
    ) -> Result<(Value, bool), BpaError> {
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
            return Err(denied(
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
        let counts_for = self.approval_counts(rec, i, approver)?;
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
        Ok((a, decision == "reject"))
    }

    /// The check point of the applying process (STD-TXN-060 "Commit-time checks",
    /// STD-LGS-042, DSN-DVM-551; `SoDAtCommit` of the formal model): whether the approvals
    /// of the pending change (or the change set) still hold when it is committed. Returns
    /// the error of the first check that fails; the approvals are then void with its code
    /// and details.
    ///
    /// The `incompatible_duty` check is evaluated again for every approver and every
    /// principal acted for (`IAM.DENIED`). Since BPA 1.0-rc10 (finding C-11) the delegation
    /// of every approval given on behalf must be in force as well: one that was revoked or
    /// ended by its `until` fails with `IAM.DELEGATION_EXPIRED`. The scope of a delegation
    /// was checked against the requirements when the approval was given. The
    /// `maker_checker` and `one_decision_per_principal` checks cannot change after the
    /// decision.
    pub(crate) fn approvals_hold(&mut self, rec: &Value) -> Result<Option<BpaError>, BpaError> {
        let approvals = rec["approvals"].as_array().cloned().unwrap_or_default();
        let actors: Vec<String> = approvals
            .iter()
            .flat_map(|a| [s(a, "approver"), s(a, "on_behalf_of")])
            .flatten()
            .map(str::to_string)
            .collect();
        if let Some(duty) = self.duty_violation(rec, &actors)? {
            return Ok(Some(denied(duty)));
        }
        for a in &approvals {
            let (Some(obo), Some(approver)) = (s(a, "on_behalf_of"), s(a, "approver")) else {
                continue;
            };
            match self.delegated(obo, approver, &Usage::of("approval")) {
                Ok(_) => {}
                Err(e) if e.code.starts_with("NOD.") => return Err(e),
                Err(e)
                    if e.details
                        .as_ref()
                        .is_some_and(|d| d["approval"] == "delegation_scope") => {}
                Err(e) => return Ok(Some(e)),
            }
        }
        Ok(None)
    }

    // ---- the tasks of a pending change (DSN-DVM-743) ----

    /// The identifier of the task of requirement `n` of what `key` names: a pending
    /// change, or a change set with the preview its approvals decide on.
    fn approval_task_id(key: &str, n: usize) -> String {
        crate::tasks::derived_id("approval-task", &format!("{key}:{n}"))
    }

    /// Create the tasks of an awaiting pending change, one per requirement; a task that
    /// exists is left as it is, so the call may be repeated. Nothing unless
    /// [`Engine::approval_tasks`] is set. Only a storage failure is an error: a VAE that
    /// cannot hold tasks still decides on its pending changes.
    pub(crate) fn approval_tasks_open(&mut self, id: &str) -> Result<(), BpaError> {
        if !self.approval_tasks {
            return Ok(());
        }
        let Some(rec) = self.store.pending_change_rec(id)? else {
            return Ok(());
        };
        if state_of(&rec) != State::Awaiting {
            return Ok(());
        }
        self.tasks_open(SUBJECT_KIND, id, id, &rec)
    }

    /// One task of type `approval` per requirement of `rec`, with the subject `{kind, id}`.
    fn tasks_open(&mut self, kind: &str, id: &str, key: &str, rec: &Value) -> Result<(), BpaError> {
        if !self.approval_tasks {
            return Ok(());
        }
        for (n, req) in rec["requirements"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
        {
            let mut assignee = json!({});
            for k in ["principals", "roles"] {
                if req[k].as_array().is_some_and(|l| !l.is_empty()) {
                    assignee[k] = req[k].clone();
                }
            }
            if assignee.as_object().is_some_and(|m| m.is_empty()) {
                assignee = json!({"role": ANY_APPROVER_ROLE});
            }
            let task = json!({
                "task_type": TASK_TYPE,
                "task_id": Engine::approval_task_id(key, n),
                "subject": {"kind": kind, "id": id},
                "assignee": assignee,
                "attributes": {"requirement": n, "step": req["step"],
                    "object_id": req["object_id"], "port": req["port"],
                    "target_branch": rec["target_branch"], "expires_at": rec["expires_at"]},
                "principal": s(rec, "initiator").or(s(rec, "submitted_by")),
            });
            match self.task_create(&task) {
                Ok(_) => {}
                Err(e) if e.code.starts_with("NOD.") => return Err(e),
                Err(_) => {}
            }
        }
        Ok(())
    }

    /// Bring the tasks of a pending change in line with it after a decision or the end:
    /// the task of a requirement that is met is completed (`approved`), every task of a
    /// rejected change is completed (`rejected`) and every task of a change that expired,
    /// was invalidated or withdrawn is cancelled with that state as its outcome.
    pub(crate) fn approval_tasks_sync(&mut self, rec: &Value) -> Result<(), BpaError> {
        let id = s(rec, "pending_change_id").unwrap_or_default().to_string();
        self.tasks_sync(SUBJECT_KIND, &id, rec)
    }

    /// [`Engine::approval_tasks_sync`] for the tasks of the subject `{kind, id}`; `rec`
    /// has the members of a pending-change record the tasks follow.
    fn tasks_sync(&mut self, kind: &str, id: &str, rec: &Value) -> Result<(), BpaError> {
        if !self.approval_tasks {
            return Ok(());
        }
        let state = state_of(rec);
        // who decided last, for the task: the approver, or the requester who withdrew
        let by = match state {
            State::Withdrawn => s(rec, "initiator"),
            State::Expired | State::Invalidated => None,
            _ => rec["approvals"]
                .as_array()
                .and_then(|a| a.last())
                .and_then(|a| s(a, "approver")),
        }
        .map(str::to_string);
        let tasks = match self.tasks_of(kind, id) {
            Ok(t) => t,
            Err(e) if e.code.starts_with("NOD.") => return Err(e),
            Err(_) => return Ok(()),
        };
        for t in tasks {
            if s(&t, "task_type") != Some(TASK_TYPE)
                || !matches!(s(&t, "state"), Some(OPEN | CLAIMED))
            {
                continue;
            }
            let (to, outcome) = match state {
                State::Awaiting | State::Applying => {
                    let n = t["attributes"]["requirement"].as_u64().unwrap_or(u64::MAX) as usize;
                    match rec["requirements"].get(n) {
                        Some(req) if requirement_met(rec, n, req) => (COMPLETED, "approved"),
                        _ => continue,
                    }
                }
                State::Applied => (COMPLETED, "approved"),
                State::Rejected => (COMPLETED, "rejected"),
                other => (CANCELLED, other.name()),
            };
            let mut input = json!({"task_id": t["task_id"]});
            if let Some(by) = &by {
                input["principal"] = json!(by);
            }
            match self.task_close(&input, to, Some(outcome)) {
                Ok(_) => {}
                Err(e) if e.code.starts_with("NOD.") => return Err(e),
                Err(_) => {}
            }
        }
        Ok(())
    }

    // ---- change sets on the same mechanism (STD-VER-021 since BPA 1.0-rc10; FR-FLOW-046) ----

    /// The approval requirements of a change set (STD-VER-021 since BPA 1.0-rc10, findings
    /// G-1, G-3): the steps the action properties `approvals`, `require_signature` and
    /// `maker_checker` require for the `ChangeSet` object in the cascade of the target
    /// branch, as the requirements of a pending change are made from the outcome of a
    /// decision ([`crate::pending::requirements`]). Without a declaration a protected
    /// target (`main`, `release`, `overlay`) requires one approval — by a principal who is
    /// not a maker, as for every requirement — and another target requires none.
    pub(crate) fn change_set_requirements(
        &mut self,
        id: &str,
        target: &str,
    ) -> Result<Vec<Value>, BpaError> {
        let eff = self.cascade(&json!({"branch": target, "object_id": id}))?;
        let (mut steps, mut explanations) = (Vec::new(), Vec::new());
        for (prop, step) in crate::rules::STEP_OF {
            let v = &eff["properties"][*prop];
            if *v == json!(true) || v.get("count").and_then(Value::as_i64).unwrap_or(0) > 0 {
                steps.push(json!(step));
                explanations.push(json!({"name": prop, "value": v}));
            }
        }
        if steps.is_empty() {
            let kind = self.branch_meta(target)?.kind;
            if !ubos_version::PROTECTED.contains(&kind.as_str()) {
                return Ok(Vec::new());
            }
            steps.push(json!("approval"));
        }
        Ok(crate::pending::requirements(&[(
            id.to_string(),
            CHANGE_SET_PORT.to_string(),
            json!({"steps": steps, "explanations": explanations}),
        )]))
    }

    /// Fix the requirements and the makers of a change set for a preview (STD-VER-021):
    /// the change set is `submitted` for that preview and the approvals given so far are
    /// void. The requirements and the makers are members of the body (finding G-3); the
    /// makers are who opened and who submitted the change set and the authors of the
    /// commits it brings, sorted. `by` is the submitter; without one the earlier submitter
    /// stays. The caller writes the body ([`Engine::cs_write`]) and then opens the tasks
    /// ([`Engine::change_set_tasks_open`]).
    pub(crate) fn change_set_fix(
        &mut self,
        id: &str,
        body: &mut serde_json::Map<String, Value>,
        preview: &Value,
        by: Option<&str>,
    ) -> Result<(), BpaError> {
        let mut cs = self
            .store
            .change_set_rec(id)?
            .unwrap_or_else(|| json!({}));
        if let Some(by) = by {
            cs["submitted_by"] = json!(by);
            self.store.put_change_set_rec(id, &cs)?;
        }
        let text = |k: &str| {
            body.get(k)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string()
        };
        let (source, target) = (text("source"), text("target"));
        // the tasks of the earlier preview are over
        if body
            .get("requirements")
            .and_then(Value::as_array)
            .is_some_and(|r| !r.is_empty())
        {
            let mut gone = self.change_set_rec(id, body)?;
            gone["state"] = json!(State::Invalidated.name());
            self.tasks_sync(CHANGE_SET_SUBJECT, id, &gone)?;
        }
        let requirements = self.change_set_requirements(id, &target)?;
        body.insert("state".into(), json!("submitted"));
        body.insert("preview".into(), preview.clone());
        body.insert("approvals".into(), json!([]));
        body.remove("requirements");
        body.remove("makers");
        if !requirements.is_empty() {
            let mut makers: std::collections::BTreeSet<String> =
                Repo::new(self.store.as_mut(), &self.registry)
                    .authors_ahead(&source, &target)?
                    .into_iter()
                    .collect();
            for k in ["opened_by", "submitted_by"] {
                makers.extend(s(&cs, k).map(str::to_string));
            }
            body.insert("requirements".into(), Value::Array(requirements));
            body.insert("makers".into(), json!(makers));
        }
        Ok(())
    }

    /// A change set as the approval path reads a pending change (STD-LGS-043: one item, one
    /// mechanism): its requirements, makers and approvals, and the objects its preview
    /// changes — the separation of duties of a change set is checked on them (STD-LGS-042
    /// since BPA 1.0-rc10).
    pub(crate) fn change_set_rec(
        &mut self,
        id: &str,
        body: &serde_json::Map<String, Value>,
    ) -> Result<Value, BpaError> {
        let state = match body.get("state").and_then(Value::as_str) {
            Some("merged") => State::Applied,
            Some("rejected") => State::Rejected,
            Some("abandoned") => State::Withdrawn,
            _ => State::Awaiting,
        };
        let requirements = body
            .get("requirements")
            .filter(|r| r.is_array())
            .cloned()
            .unwrap_or_else(|| json!([]));
        let incompatible = requirements
            .as_array()
            .into_iter()
            .flatten()
            .any(|r| r["incompatible"].as_array().is_some_and(|l| !l.is_empty()));
        let mut objects: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        if incompatible && state == State::Awaiting {
            let text = |k: &str| {
                body.get(k)
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string()
            };
            let preview = self.merge_preview(&text("source"), &text("target"))?;
            objects.extend(
                preview["changes"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|c| s(c, "object_id").map(str::to_string)),
            );
        }
        let submitted_by = self
            .store
            .change_set_rec(id)?
            .and_then(|cs| s(&cs, "submitted_by").map(str::to_string));
        Ok(json!({
            "pending_change_id": id,
            "target_branch": body.get("target"),
            "preview": body.get("preview"),
            "requirements": requirements,
            "approvals": body.get("approvals").cloned().unwrap_or_else(|| json!([])),
            "initiator": null,
            "submitted_by": submitted_by,
            "makers": body.get("makers").cloned().unwrap_or_else(|| json!([])),
            "objects": objects,
            "requester": {},
            "changes": [],
            "state": state.name(),
        }))
    }

    /// Open the approval tasks of a change set for the preview it has now.
    pub(crate) fn change_set_tasks_open(
        &mut self,
        id: &str,
        body: &serde_json::Map<String, Value>,
    ) -> Result<(), BpaError> {
        if !self.approval_tasks
            || body
                .get("requirements")
                .and_then(Value::as_array)
                .is_none_or(Vec::is_empty)
        {
            return Ok(());
        }
        let view = self.change_set_rec(id, body)?;
        let key = format!("{id}:{}", s(&view, "preview").unwrap_or_default());
        self.tasks_open(CHANGE_SET_SUBJECT, id, &key, &view)
    }

    /// Bring the approval tasks of a change set in line with it.
    pub(crate) fn change_set_tasks(
        &mut self,
        id: &str,
        body: &serde_json::Map<String, Value>,
    ) -> Result<(), BpaError> {
        if !self.approval_tasks
            || body
                .get("requirements")
                .and_then(Value::as_array)
                .is_none_or(Vec::is_empty)
        {
            return Ok(());
        }
        let rec = self.change_set_rec(id, body)?;
        self.tasks_sync(CHANGE_SET_SUBJECT, id, &rec)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Adapter;

    const A: &str = "did:ubos:acme:01900000-0000-7000-8000-000000000021";

    #[test]
    fn the_directory_entry_follows_the_reference_model() {
        let mut a = Adapter::new().expect("adapter");
        let e = a
            .execute("principal", &json!({"did": A, "roles": ["b", "a"]}))
            .expect("principal");
        assert_eq!(
            e,
            json!({"did": A, "clearances": ["internal"], "roles": ["a", "b"]})
        );
        assert_eq!(
            a.engine_mut().directory_roles(A).expect("roles"),
            vec!["a".to_string(), "b".to_string()]
        );
        // a later entry replaces the earlier one
        a.execute(
            "principal",
            &json!({"did": A, "clearances": ["confidential"]}),
        )
        .expect("principal");
        assert_eq!(
            a.engine_mut().directory_entry(A).expect("entry"),
            Some(json!({"did": A, "clearances": ["confidential"], "roles": []}))
        );
        for (input, code) in [
            (json!({"roles": ["a"]}), "MODEL.DECLARATION_INCOMPLETE"),
            (
                json!({"did": A, "clearances": ["secret"]}),
                "MODEL.INVALID_VALUE",
            ),
            (
                json!({"did": A, "clearances": "internal"}),
                "MODEL.INVALID_VALUE",
            ),
            (json!({"did": A, "roles": [1]}), "MODEL.INVALID_VALUE"),
        ] {
            assert_eq!(
                a.execute("principal", &input).expect_err("refused").code,
                code
            );
        }
    }

    #[test]
    fn the_evidence_names_the_pending_change_its_preview_and_the_approvers() {
        let rec = json!({"pending_change_id": "p", "preview": "sha256:x",
            "approvals": [{"approver": "a", "on_behalf_of": "b"}, {"approver": "c"}]});
        assert_eq!(
            evidence(&rec),
            json!([{"pending_change_id": "p", "preview": "sha256:x", "approvers": ["a", "c"],
                "decisions": [{"approver": "a", "on_behalf_of": "b"}, {"approver": "c"}]}])
        );
    }
}

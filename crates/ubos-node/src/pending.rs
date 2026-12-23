//! The REST routes of pending changes (PH-2 step 4b, DEC-101; IF-DVM-028): the kernel's
//! operations on the pending changes of deferred commits (STD-TXN-060; DSN-DVM-550…552).
//!
//! A port call whose decisions require steps stores a pending change; over the Protocol
//! and the REST facade the answer names it (`pending`, HTTP 202). BPA 1.0-rc9 has no UBTP
//! request kind for reading or deciding on one, so the Server exposes the operations as a
//! route group of its REST facade:
//!
//! | Method and path under `/api/v1/pending/{vae}` | Host operation | Kind | Input |
//! |---|---|---|---|
//! | `GET changes` | `pending_changes` | read | query `state?`, `branch?`, `initiator?`, `limit?` |
//! | `GET changes/{id}` | `pending_change` | read | — |
//! | `POST changes/{id}/approve` | `approve` | mutation | `{preview?, comment?, signature?, on_behalf_of?}` |
//! | `POST changes/{id}/reject` | `approve` with `decision: reject` | mutation | `{preview?, comment?}` |
//! | `POST changes/{id}/withdraw` | `withdraw_pending_change` | mutation | `{reason?}` |
//! | `POST changes/{id}/reassign` | `reassign_pending_change` | mutation | `{to, comment?}` |
//!
//! Answers are the view of the pending change (`{items}` for the list); errors are RFC
//! 9457 problems with the `code` and `explanation` extensions, as on the rest of the
//! facade. A read brings the pending change up to date first: an expired one answers
//! `expired`, one whose bases moved `invalidated` (STD-TXN-060).
//!
//! A decision — approve, reject, withdraw, reassign — on a pending change that has ended
//! (applied, rejected, withdrawn, expired or invalidated) is refused with
//! `FLOW.TRANSITION_NOT_ALLOWED` (HTTP 409) whose details name the pending change and its
//! state (finding LV-21, DEC-121): the routes ask the kernel with `refuse_ended`.
//!
//! Every request runs on the VAE's actor as the principal of the caller's session.
//! Identity never comes from the request: the approver of a decision is the session's
//! principal with its role and authentication level, and a body that names `approver`,
//! `decision`, `principal`, `roles` or another member of the context is refused
//! (STD-CTX-002).
//!
//! Authorization ([`call`]): the requester of a pending change may read and withdraw it.
//! Anyone else needs, on every object its requirements name and on the target branch,
//! the `read` action to read it and the `approve` action to decide on it or to pass
//! the place among its approvers to another principal — the
//! permissions of the credential first (the scopes of an API key, STD-ISA-005), then the
//! policy set of the branch (default deny once the branch holds policies; a denial is
//! written to the security log). A pending change the caller may not read is
//! `IAM.NOT_FOUND`, and the list leaves it out. Whether the approver is eligible for the
//! requirements is the kernel's decision (STD-LGS-041, -042; PH-2 step 4c).
//!
//! The final approval applies the change in a new process of the kernel with the
//! requester as initiator; its effects are released like those of any commit.

use crate::ledger::{CONTEXT_MEMBERS, Caller, Resource};
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use ubos_dvm::host::Vae;
use ubos_dvm::types::BpaError;

/// What a request of the group does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// `GET changes`.
    List,
    /// `GET changes/{id}`.
    Read,
    /// `POST changes/{id}/approve`.
    Approve,
    /// `POST changes/{id}/reject`.
    Reject,
    /// `POST changes/{id}/withdraw`.
    Withdraw,
    /// `POST changes/{id}/reassign` (STD-LGS-041 since 1.0-rc12; PH-3 step 4).
    Reassign,
}

impl Action {
    /// The name in requests to the actor, spans and logs.
    pub fn name(self) -> &'static str {
        match self {
            Action::List => "list",
            Action::Read => "read",
            Action::Approve => "approve",
            Action::Reject => "reject",
            Action::Withdraw => "withdraw",
            Action::Reassign => "reassign",
        }
    }

    /// Whether the request can change the VAE.
    pub fn mutates(self) -> bool {
        matches!(
            self,
            Action::Approve | Action::Reject | Action::Withdraw | Action::Reassign
        )
    }

    fn of(name: &str) -> Option<Action> {
        [
            Action::List,
            Action::Read,
            Action::Approve,
            Action::Reject,
            Action::Withdraw,
            Action::Reassign,
        ]
        .into_iter()
        .find(|a| a.name() == name)
    }
}

/// Members of a decision that come from the session, never from the request.
const DECISION_MEMBERS: &[&str] = &["approver", "decision", "pending_change_id"];

fn invalid(m: impl Into<String>) -> BpaError {
    BpaError::new("MODEL.INVALID_VALUE", m)
}

fn s<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

/// The action and the pending change of a method and a path under the group, if any.
pub fn find(method: &str, path: &str) -> Option<(Action, Option<String>)> {
    let segments: Vec<&str> = path.trim_matches('/').split('/').collect();
    match (method, segments.as_slice()) {
        ("GET", ["changes"]) => Some((Action::List, None)),
        ("GET", ["changes", id]) => Some((Action::Read, Some((*id).to_string()))),
        ("POST", ["changes", id, verb]) => {
            let action = match *verb {
                "approve" => Action::Approve,
                "reject" => Action::Reject,
                "withdraw" => Action::Withdraw,
                "reassign" => Action::Reassign,
                _ => return None,
            };
            Some((action, Some((*id).to_string())))
        }
        _ => None,
    }
}

/// The input of a request: the JSON map of the body of a `POST`, the query parameters of
/// a `GET` (`limit` is a number). A member of the execution context or of the decision is
/// refused.
pub fn input_of(
    action: Action,
    id: Option<&str>,
    query: &HashMap<String, String>,
    body: &[u8],
) -> Result<Value, BpaError> {
    let mut input = if !action.mutates() || body.is_empty() {
        Map::new()
    } else {
        match serde_json::from_slice::<Value>(body) {
            Ok(Value::Object(m)) => m,
            _ => return Err(invalid("the body is the JSON map of the request")),
        }
    };
    if !action.mutates() {
        for (k, v) in query {
            let value = match k.as_str() {
                "limit" => v.parse::<u64>().map(Value::from).unwrap_or(json!(v)),
                _ => json!(v),
            };
            input.insert(k.clone(), value);
        }
    }
    if let Some(k) = CONTEXT_MEMBERS
        .iter()
        .chain(DECISION_MEMBERS)
        .find(|k| input.contains_key(**k))
    {
        return Err(BpaError::with_details(
            "LOGIC.PARAMETER_FORBIDDEN",
            json!({"parameter": k,
                "message": "the execution context comes from the session, not from the request"}),
        ));
    }
    if let Some(id) = id {
        input.insert("pending_change_id".into(), json!(id));
    }
    Ok(Value::Object(input))
}

/// The objects the requirements of a pending change name.
fn subjects(view: &Value) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for r in view["requirements"].as_array().into_iter().flatten() {
        if let Some(oid) = s(r, "object_id")
            && !out.iter().any(|x| x == oid)
        {
            out.push(oid.to_string());
        }
    }
    out
}

/// Authorize an action of the caller on a pending change: on every object its
/// requirements name, then on its target branch when it names none.
fn permit(vae: &mut Vae, caller: &Caller, view: &Value, action: &str) -> Result<(), BpaError> {
    let branch = s(view, "target_branch").unwrap_or("main").to_string();
    let objects = subjects(view);
    if objects.is_empty() {
        return caller.permit(vae, &branch, action, &Resource::Branch);
    }
    for oid in objects {
        caller.permit(vae, &branch, action, &Resource::Object(oid))?;
    }
    Ok(())
}

/// Whether the caller may read a pending change: its requester, or a principal that may
/// read its subjects.
fn readable(vae: &mut Vae, caller: &Caller, view: &Value) -> Result<bool, BpaError> {
    if s(view, "initiator") == Some(caller.principal.as_str()) {
        return Ok(true);
    }
    match permit(vae, caller, view, "read") {
        Ok(()) => Ok(true),
        Err(e) if matches!(e.code, "IAM.NOT_FOUND" | "IAM.DENIED") => Ok(false),
        Err(e) => Err(e),
    }
}

/// Run one request of the group on the VAE's actor: `{action, input, who}` (the action of
/// [`find`], the input of [`input_of`], the session's principal). Returns the view of the
/// pending change, or `{items}`. See the module documentation for the authorization.
pub(crate) fn call(vae: &mut Vae, request: &Value) -> Result<Value, BpaError> {
    let action = s(request, "action")
        .and_then(Action::of)
        .ok_or_else(|| BpaError::new("IAM.NOT_FOUND", "unknown operation"))?;
    let input = match request.get("input") {
        Some(Value::Object(m)) => Value::Object(m.clone()),
        _ => json!({}),
    };
    let caller = Caller::of(vae, &request["who"]);
    if action == Action::List {
        let mut query = json!({});
        for k in ["state", "branch", "initiator", "limit"] {
            if let Some(v) = input.get(k).filter(|v| !v.is_null()) {
                query[k] = v.clone();
            }
        }
        let listed = vae.call("pending_changes", &query)?;
        let mut items = Vec::new();
        for view in listed["items"].as_array().into_iter().flatten() {
            if readable(vae, &caller, view)? {
                items.push(view.clone());
            }
        }
        return Ok(json!({ "items": items }));
    }
    let id = json!({"pending_change_id": input["pending_change_id"]});
    let view = vae.call("pending_change", &id)?;
    if !readable(vae, &caller, &view)? {
        return Err(BpaError::new("IAM.NOT_FOUND", "unknown pending change"));
    }
    // a decision on a pending change that ended is refused with its state
    // (`FLOW.TRANSITION_NOT_ALLOWED`; finding LV-21, DEC-121)
    let mut id = id;
    if action != Action::Read {
        id["refuse_ended"] = json!(true);
    }
    match action {
        Action::Read => Ok(view),
        Action::Withdraw => {
            let mut i = id;
            caller.onto(&mut i);
            if let Some(r) = input.get("reason").filter(|v| !v.is_null()) {
                i["reason"] = r.clone();
            }
            vae.call("withdraw_pending_change", &i)
        }
        Action::Reassign => {
            // the approver who passes the place on is the session's principal; whether it
            // holds one and whether `to` may take it is the kernel's decision
            permit(vae, &caller, &view, "approve")?;
            let mut i = id;
            i["principal"] = json!(caller.principal);
            for k in ["to", "comment"] {
                if let Some(v) = input.get(k).filter(|v| !v.is_null()) {
                    i[k] = v.clone();
                }
            }
            vae.call("reassign_pending_change", &i)
        }
        Action::Approve | Action::Reject => {
            permit(vae, &caller, &view, "approve")?;
            // the roles of the principal acted for, as the tenant's identity has them
            crate::ledger::acted_for(vae, request)?;
            let mut i = id;
            i["approver"] = json!(caller.principal);
            i["decision"] = json!(action.name());
            if let Some(r) = &caller.role {
                i["roles"] = json!([r]);
            }
            if let Some(a) = &caller.auth_level {
                i["auth_level"] = json!(a);
            }
            for k in ["preview", "comment", "signature", "on_behalf_of"] {
                if let Some(v) = input.get(k).filter(|v| !v.is_null()) {
                    i[k] = v.clone();
                }
            }
            vae.call("approve", &i)
        }
        Action::List => unreachable!("handled above"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALICE: &str = "did:ubos:acme:01900000-0000-7000-8000-000000000020";
    const BOB: &str = "did:ubos:acme:01900000-0000-7000-8000-000000000021";
    const CAROL: &str = "did:ubos:acme:01900000-0000-7000-8000-000000000022";
    const ITEM: &str = "01890a5d-ac9f-7001-8000-000000000001";
    const LOGIC: &str = "01890a5d-ac9f-7002-8000-000000000002";
    const SHEET: &str = "01890a5d-ac9f-7003-8000-000000000003";

    fn field(name: &str, type_: &str) -> Value {
        json!({"name": name, "type": type_, "label": name, "description": name})
    }

    const BRANCH: &str = "feature/work";

    /// A memory VAE with a class `Item` whose port `settle` needs one approval.
    fn vae() -> Vae {
        vae_with("approvals: 1;")
    }

    /// A memory VAE with a class `Item` and a sheet with the given declarations for it.
    fn vae_with(declarations: &str) -> Vae {
        let classes = json!([{
            "name": "Item", "namespace": "acme.work", "kind": "definition", "parent": "DataObject",
            "label": "Item", "description": "An item of work", "schema_version": 1,
            "fields": [field("name", "text"), field("status", "text")],
            "ports": [{"name": "settle", "kind": "command", "description": "Settle the item",
                "params": [], "permission": "settle", "impl": "acme.items#settle"}],
        }]);
        let mut vae = crate::server::memory_vae(Some(&classes)).expect("memory VAE");
        vae.call("create_branch", &json!({"name": BRANCH, "from": "main"}))
            .expect("branch");
        let logic = json!({"name": "acme.items", "abi": "1.0", "profile": "standard",
            "capabilities": ["commit", "read", "run"], "exports": ["settle"],
            "state": "committed", "tier": "host",
            "source": {"functions": {"settle": {"params": [], "body": [
                {"do": "read.get", "args": {"target": "self_id"}},
                {"do": "commit.update", "args": {"target": "self_id", "set": {"status": "\"settled\""}}},
                {"return": "\"settled\""}]}}}});
        let sheet = json!({"name": "acme.approvals", "description": "approvals", "layer": "tenant",
            "source": format!("Item {{ {declarations} }}")});
        let changes = json!([
            {"op": "create", "object_id": LOGIC, "class": "Logic", "slug": "acme-items", "body": logic},
            {"op": "create", "object_id": ITEM, "class": "Item", "slug": "i-1",
                "body": {"name": "First", "status": "open"}},
        ]);
        vae.call("commit", &json!({"branch": BRANCH, "changes": changes}))
            .expect("setup commit");
        let changes = json!([{"op": "create", "object_id": SHEET, "class": "GovernanceSheet",
            "slug": "approvals", "body": sheet}]);
        vae.call("commit", &json!({"branch": BRANCH, "changes": changes}))
            .expect("sheet commit");
        vae
    }

    fn who(principal: &str) -> Value {
        json!({"principal": principal, "principal_kind": "human"})
    }

    fn request(vae: &mut Vae, principal: &str) -> String {
        let out = vae
            .call(
                "execute",
                &json!({"branch": BRANCH, "target": "ubos://acme/Item/i-1", "port": "settle",
                    "params": {}, "defer": true, "process": {"initiator": principal}}),
            )
            .expect("deferred call");
        out["pending"]["pending_change_id"]
            .as_str()
            .expect("a pending change")
            .to_string()
    }

    fn act(
        vae: &mut Vae,
        principal: &str,
        action: Action,
        id: &str,
        body: Value,
    ) -> Result<Value, BpaError> {
        let input = input_of(
            action,
            Some(id),
            &HashMap::new(),
            body.to_string().as_bytes(),
        )?;
        call(
            vae,
            &json!({"action": action.name(), "input": input, "who": who(principal)}),
        )
    }

    #[test]
    fn routes_are_found_by_method_and_path() {
        assert_eq!(find("GET", "changes"), Some((Action::List, None)));
        assert_eq!(
            find("GET", "/changes/x/"),
            Some((Action::Read, Some("x".into())))
        );
        assert_eq!(
            find("POST", "changes/x/approve"),
            Some((Action::Approve, Some("x".into())))
        );
        assert_eq!(
            find("POST", "changes/x/reject"),
            Some((Action::Reject, Some("x".into())))
        );
        assert_eq!(
            find("POST", "changes/x/withdraw"),
            Some((Action::Withdraw, Some("x".into())))
        );
        assert_eq!(
            find("POST", "changes/x/reassign"),
            Some((Action::Reassign, Some("x".into())))
        );
        assert_eq!(find("GET", "changes/x/reassign"), None);
        assert!(Action::Reassign.mutates());
        assert_eq!(find("POST", "changes/x/apply"), None);
        assert_eq!(find("POST", "changes"), None);
        assert_eq!(find("DELETE", "changes/x"), None);
    }

    #[test]
    fn identity_never_comes_from_the_request() {
        for member in [
            "approver",
            "decision",
            "principal",
            "roles",
            "auth_level",
            "process",
        ] {
            let body = json!({ member: "x" }).to_string();
            let e = input_of(Action::Approve, Some("x"), &HashMap::new(), body.as_bytes())
                .expect_err(member);
            assert_eq!(e.code, "LOGIC.PARAMETER_FORBIDDEN", "{member}");
        }
        let q: HashMap<String, String> = [("limit".to_string(), "5".to_string())].into();
        let i = input_of(Action::List, None, &q, b"").expect("list input");
        assert_eq!(i["limit"], json!(5));
    }

    #[test]
    fn an_approval_applies_the_change_as_the_sessions_principal() {
        let mut vae = vae();
        let id = request(&mut vae, ALICE);
        let read = act(&mut vae, BOB, Action::Read, &id, json!({})).expect("read");
        assert_eq!(read["state"], json!("pending"));
        let listed = call(
            &mut vae,
            &json!({"action": "list", "input": {"state": "pending"}, "who": who(BOB)}),
        )
        .expect("list");
        assert_eq!(listed["items"].as_array().map(Vec::len), Some(1));
        let done = act(
            &mut vae,
            BOB,
            Action::Approve,
            &id,
            json!({"comment": "fine"}),
        )
        .expect("approve");
        assert_eq!(done["state"], json!("applied"), "{done}");
        assert_eq!(done["approvals"][0]["approver"], json!(BOB));
        assert_eq!(done["approvals"][0]["comment"], json!("fine"));
        let item = vae
            .call("read", &json!({"branch": BRANCH, "object_id": ITEM}))
            .expect("item");
        assert_eq!(item["body"]["status"], json!("settled"));
        // a decision on a pending change that ended is refused with its state (LV-21)
        for (who, action) in [
            (CAROL, Action::Reject),
            (BOB, Action::Approve),
            (ALICE, Action::Withdraw),
        ] {
            let e = act(&mut vae, who, action, &id, json!({})).expect_err("late decision");
            assert_eq!(e.code, "FLOW.TRANSITION_NOT_ALLOWED", "{action:?}: {e}");
            assert_eq!(
                e.details,
                Some(json!({"pending_change_id": id, "state": "applied"})),
                "{action:?}"
            );
        }
        let read = act(&mut vae, CAROL, Action::Read, &id, json!({})).expect("read");
        assert_eq!(read["state"], json!("applied"));
        assert_eq!(
            read["approvals"].as_array().map(Vec::len),
            Some(1),
            "{read}"
        );
    }

    #[test]
    fn a_rejection_and_a_withdrawal_end_the_pending_change() {
        let mut vae = vae();
        let id = request(&mut vae, ALICE);
        let e =
            act(&mut vae, BOB, Action::Withdraw, &id, json!({})).expect_err("not the requester");
        assert_eq!(e.code, "IAM.DENIED");
        let gone = act(
            &mut vae,
            ALICE,
            Action::Withdraw,
            &id,
            json!({"reason": "typo"}),
        )
        .expect("withdraw");
        assert_eq!(gone["state"], json!("withdrawn"));
        // withdrawn: neither decided nor withdrawn again (LV-21)
        for (who, action) in [(BOB, Action::Approve), (ALICE, Action::Withdraw)] {
            let e = act(&mut vae, who, action, &id, json!({})).expect_err("withdrawn");
            assert_eq!(e.code, "FLOW.TRANSITION_NOT_ALLOWED", "{action:?}: {e}");
            assert_eq!(e.details.unwrap_or_default()["state"], json!("withdrawn"));
        }
        let id = request(&mut vae, ALICE);
        let no = act(&mut vae, BOB, Action::Reject, &id, json!({"comment": "no"})).expect("reject");
        assert_eq!(no["state"], json!("rejected"));
        let e = act(&mut vae, CAROL, Action::Approve, &id, json!({})).expect_err("rejected");
        assert_eq!(e.code, "FLOW.TRANSITION_NOT_ALLOWED", "{e}");
        assert_eq!(e.details.unwrap_or_default()["state"], json!("rejected"));
        let item = vae
            .call("read", &json!({"branch": BRANCH, "object_id": ITEM}))
            .expect("item");
        assert_eq!(item["body"]["status"], json!("open"));
        let e = act(
            &mut vae,
            BOB,
            Action::Read,
            "01890a5d-ac9f-7fff-8000-00000000ffff",
            json!({}),
        )
        .expect_err("unknown");
        assert_eq!(e.code, "IAM.NOT_FOUND");
    }

    /// The principals the requirements of a pending change name.
    fn named(view: &Value) -> Vec<&str> {
        view["requirements"]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|r| r["principals"].as_array().into_iter().flatten())
            .filter_map(Value::as_str)
            .collect()
    }

    /// PH-3 step 4 (DEC-120), STD-LGS-041: `POST changes/{id}/reassign {to, comment?}` —
    /// the named approver, who is the session's principal, passes the place to another
    /// principal, who then decides.
    #[test]
    fn a_named_approver_passes_the_place_to_another_principal() {
        let mut vae = vae_with(&format!(
            "approvals: {{count: 1, principals: [\"{BOB}\"]}};"
        ));
        let id = request(&mut vae, ALICE);
        let before = act(&mut vae, BOB, Action::Read, &id, json!({})).expect("read");
        assert_eq!(named(&before), [BOB], "{before}");
        let passed = act(
            &mut vae,
            BOB,
            Action::Reassign,
            &id,
            json!({"to": CAROL, "comment": "away"}),
        )
        .expect("reassign");
        assert_eq!(passed["state"], json!("pending"), "{passed}");
        assert_eq!(named(&passed), [CAROL], "{passed}");
        let list = passed["reassignments"].as_array().expect("reassignments");
        assert_eq!(list.len(), 1, "{passed}");
        assert_eq!(list[0]["from"], json!(BOB));
        assert_eq!(list[0]["to"], json!(CAROL));
        assert_eq!(list[0]["comment"], json!("away"));
        // the place is passed on: the former approver neither decides nor reassigns again
        let e = act(&mut vae, BOB, Action::Approve, &id, json!({})).expect_err("no place");
        assert_eq!(e.code, "IAM.DENIED");
        let e =
            act(&mut vae, BOB, Action::Reassign, &id, json!({"to": CAROL})).expect_err("no place");
        assert_eq!(e.code, "IAM.DENIED");
        let done = act(&mut vae, CAROL, Action::Approve, &id, json!({})).expect("approve");
        assert_eq!(done["state"], json!("applied"), "{done}");
        assert_eq!(done["approvals"][0]["approver"], json!(CAROL));
        let item = vae
            .call("read", &json!({"branch": BRANCH, "object_id": ITEM}))
            .expect("item");
        assert_eq!(item["body"]["status"], json!("settled"));
    }

    /// The refusals of a reassignment: who passes the place on is the session's principal
    /// and never a member of the request; only a named approver passes it on; not to the
    /// requester; a new approver is named; a pending change that ended is not reassigned;
    /// an unknown one is not found. A refused reassignment changes nothing.
    #[test]
    fn a_reassignment_is_refused() {
        // identity never comes from the request
        for member in ["principal", "approver", "roles", "process"] {
            let body = json!({"to": CAROL, member: BOB}).to_string();
            let e = input_of(
                Action::Reassign,
                Some("x"),
                &HashMap::new(),
                body.as_bytes(),
            )
            .expect_err(member);
            assert_eq!(e.code, "LOGIC.PARAMETER_FORBIDDEN", "{member}");
        }
        let mut vae = vae_with(&format!(
            "approvals: {{count: 1, principals: [\"{BOB}\"]}};"
        ));
        let id = request(&mut vae, ALICE);
        // a principal the requirements do not name, and the requester
        for who in [CAROL, ALICE] {
            let e = act(&mut vae, who, Action::Reassign, &id, json!({"to": CAROL}))
                .expect_err("not a named approver");
            assert_eq!(e.code, "IAM.DENIED", "{who}");
            assert_eq!(
                e.details,
                Some(json!({"approval": "not_eligible", "principal": who})),
                "{who}"
            );
        }
        // to the requester (maker and checker)
        let e = act(&mut vae, BOB, Action::Reassign, &id, json!({"to": ALICE}))
            .expect_err("to the requester");
        assert_eq!(e.code, "IAM.DENIED");
        assert_eq!(
            e.details,
            Some(json!({"sod": "maker_checker", "principal": ALICE}))
        );
        // without a new approver
        for body in [json!({}), json!({"to": ""}), json!({"comment": "away"})] {
            let e = act(&mut vae, BOB, Action::Reassign, &id, body.clone())
                .expect_err("no new approver");
            assert_eq!(e.code, "MODEL.DECLARATION_INCOMPLETE", "{body}");
        }
        // nothing changed: the approver is the one the rule named
        let view = act(&mut vae, BOB, Action::Read, &id, json!({})).expect("read");
        assert_eq!(named(&view), [BOB], "{view}");
        assert!(
            view.get("reassignments").is_none_or(Value::is_null),
            "{view}"
        );
        // an unknown pending change
        let e = act(
            &mut vae,
            BOB,
            Action::Reassign,
            "01890a5d-ac9f-7fff-8000-00000000ffff",
            json!({"to": CAROL}),
        )
        .expect_err("unknown");
        assert_eq!(e.code, "IAM.NOT_FOUND");
        // a pending change that ended: applied, rejected, withdrawn
        let ended: [(&str, Action, &str); 3] = [
            (BOB, Action::Approve, "applied"),
            (BOB, Action::Reject, "rejected"),
            (ALICE, Action::Withdraw, "withdrawn"),
        ];
        for (n, (who, action, state)) in ended.into_iter().enumerate() {
            let id = if n == 0 {
                id.clone()
            } else {
                request(&mut vae, ALICE)
            };
            let end = act(&mut vae, who, action, &id, json!({})).expect("ends");
            assert_eq!(end["state"], json!(state), "{end}");
            let e =
                act(&mut vae, BOB, Action::Reassign, &id, json!({"to": CAROL})).expect_err("ended");
            assert_eq!(e.code, "FLOW.TRANSITION_NOT_ALLOWED", "{state}");
            assert_eq!(
                e.details,
                Some(json!({"pending_change_id": id, "state": state})),
                "{state}"
            );
        }
    }
}

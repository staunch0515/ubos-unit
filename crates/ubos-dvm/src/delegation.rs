//! Delegation in the kernel (PH-2 step 4d, DEC-101): the delegation directory of a VAE
//! (STD-LGS-041 since BPA 1.0-rc9, adapter operation `delegation`; DSN-DVM-745;
//! FR-FLOW-091…093).
//!
//! A delegation says that `delegate` may act for `delegator` between the instants `from`
//! and `until` (open when absent). The directory keeps one delegation per pair
//! `(delegator, delegate)`: a later entry replaces the earlier one, which stays in the
//! history of the pair (`Store::put_delegation`). The directory is not versioned state of
//! a branch: recording a delegation makes no commit, as in the reference model.
//!
//! Beyond BPA 1.0-rc9 (which has no clause for them) a delegation may carry:
//!
//! - a **scope** (FR-FLOW-091) `{uses?, task_types?, classes?, limit?}`: the uses it
//!   covers (`approval`, `task`; all when absent), the task types and the classes of the
//!   subject it covers (all when absent) and an amount limit `{amount, currency}`. A use
//!   outside the scope is denied with `IAM.DENIED` and the details
//!   `{<use>: "delegation_scope", scope: <member>}`;
//! - a **revocation**: `revoke_delegation` records a revision with `revoked_at`; a revoked
//!   delegation has ended and fails like one past its `until`.
//!
//! [`Engine::delegated`] is the single check of a delegated action: the approval engine
//! (STD-LGS-041) and the task operations call it. It follows the reference model: no
//! delegation, or one that has not started, is `IAM.DENIED` with
//! `{<use>: "no_delegation", principal, on_behalf_of}`; one that ended is
//! `IAM.DELEGATION_EXPIRED` with `{principal, on_behalf_of, until}`.
//! [`Engine::delegation_chain`] checks a chain of delegations (DSN-DVM-741, -745): every
//! link must be in force and cover the use, so a chain never carries more than its
//! narrowest link (FR-FLOW-092).

use crate::stateful::Engine;
use serde_json::{Map, Value, json};
use ubos_types::BpaError;
use ubos_types::decimal::Decimal;
use ubos_types::time::parse_instant;

/// The uses a delegation scope may name.
pub const USES: &[&str] = &["approval", "task"];

fn s<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

fn invalid(m: impl Into<String>) -> BpaError {
    BpaError::new("MODEL.INVALID_VALUE", m)
}

/// What a delegate does for a delegator: the use (`approval` or `task`) with the task
/// type, the class of the subject and the amount concerned, when known.
#[derive(Debug, Clone, Default)]
pub struct Usage {
    /// `approval` or `task`.
    pub kind: String,
    /// The type of the task claimed or completed.
    pub task_type: Option<String>,
    /// The class of the object the action concerns.
    pub class: Option<String>,
    /// The amount the action concerns: `{amount, currency}`.
    pub amount: Option<Value>,
}

impl Usage {
    /// A use of a kind without further facts.
    pub fn of(kind: &str) -> Usage {
        Usage {
            kind: kind.to_string(),
            ..Usage::default()
        }
    }
}

fn text_list(v: &Value, what: &str) -> Result<Vec<String>, BpaError> {
    let list = v
        .as_array()
        .ok_or_else(|| invalid(format!("{what} is a list of texts")))?;
    list.iter()
        .map(|x| {
            x.as_str()
                .filter(|t| !t.is_empty())
                .map(str::to_string)
                .ok_or_else(|| invalid(format!("{what} is a list of texts")))
        })
        .collect()
}

fn decimal(v: &Value) -> Option<Decimal> {
    match v {
        Value::String(t) => Decimal::parse(t).ok(),
        Value::Number(n) => Decimal::parse(&n.to_string()).ok(),
        _ => None,
    }
}

/// Check a scope and return it in normal form (members in a fixed set, lists sorted).
fn scope_of(v: &Value) -> Result<Value, BpaError> {
    let m = v
        .as_object()
        .ok_or_else(|| invalid("a delegation scope is a map"))?;
    let mut out = Map::new();
    for (k, x) in m {
        match k.as_str() {
            "uses" => {
                let mut uses = text_list(x, "uses")?;
                if let Some(u) = uses.iter().find(|u| !USES.contains(&u.as_str())) {
                    return Err(invalid(format!("unknown use {u}")));
                }
                uses.sort();
                uses.dedup();
                out.insert(k.clone(), json!(uses));
            }
            "task_types" | "classes" => {
                let mut l = text_list(x, k)?;
                l.sort();
                l.dedup();
                out.insert(k.clone(), json!(l));
            }
            "limit" => {
                let amount = x.get("amount").and_then(decimal);
                let currency = s(x, "currency").filter(|c| !c.is_empty());
                match (amount, currency) {
                    (Some(a), Some(c)) => {
                        out.insert(k.clone(), json!({"amount": a.format(None), "currency": c}));
                    }
                    _ => return Err(invalid("a limit is {amount, currency}")),
                }
            }
            _ => return Err(invalid(format!("unknown scope member {k}"))),
        }
    }
    Ok(Value::Object(out))
}

/// The member of a scope a use falls outside of, if any.
fn outside(
    scope: &Value,
    usage: &Usage,
    classes: &dyn Fn(&str) -> Vec<String>,
) -> Option<&'static str> {
    let has = |k: &str, x: &str| scope[k].as_array().is_none_or(|l| l.iter().any(|v| v == x));
    if !has("uses", &usage.kind) {
        return Some("uses");
    }
    if scope.get("task_types").is_some() {
        match &usage.task_type {
            Some(t) if has("task_types", t) => {}
            // an approval is not a task: task types restrict the tasks only
            None if usage.kind != "task" => {}
            _ => return Some("task_types"),
        }
    }
    if scope.get("classes").is_some() {
        // a class is covered by itself or one of its ancestors
        let covered = usage
            .class
            .as_deref()
            .is_some_and(|c| classes(c).iter().any(|a| has("classes", a)));
        if !covered {
            return Some("classes");
        }
    }
    if let Some(limit) = scope.get("limit")
        && let Some(a) = &usage.amount
    {
        let within = s(a, "currency") == s(limit, "currency")
            && match (
                a.get("amount").and_then(decimal),
                limit.get("amount").and_then(decimal),
            ) {
                (Some(x), Some(l)) => x <= l,
                _ => false,
            };
        if !within {
            return Some("limit");
        }
    }
    None
}

/// The state of a directory record at `now`: `pending`, `in_force`, `ended` or `revoked`.
pub fn state_at(rec: &Value, now: &str) -> &'static str {
    if rec.get("revoked_at").is_some_and(|v| !v.is_null()) {
        "revoked"
    } else if s(rec, "from").is_some_and(|f| now < f) {
        "pending"
    } else if s(rec, "until").is_some_and(|u| now >= u) {
        "ended"
    } else {
        "in_force"
    }
}

/// The directory entry as the adapter operation returns it.
fn entry(rec: &Value) -> Value {
    let mut out = json!({"delegator": rec["delegator"], "delegate": rec["delegate"]});
    for k in ["from", "until", "scope", "revoked_at"] {
        if let Some(v) = rec.get(k).filter(|v| !v.is_null()) {
            out[k] = v.clone();
        }
    }
    out
}

impl Engine {
    /// `delegation {delegator, delegate, from?, until?, scope?, revoke?}` (STD-CONF-005
    /// since BPA 1.0-rc9, STD-LGS-041): register a delegation in the directory; a later
    /// entry for the same pair replaces the earlier one. With `revoke` (since 1.0-rc10) the
    /// delegation of the pair ends now ([`Engine::revoke_delegation`]). Returns the entry
    /// `{delegator, delegate, from?, until?, scope?, revoked_at?}`.
    pub fn delegation(&mut self, i: &Value) -> Result<Value, BpaError> {
        let (d, g) = match (s(i, "delegator"), s(i, "delegate")) {
            (Some(d), Some(g)) if !d.is_empty() && !g.is_empty() => (d, g),
            _ => {
                return Err(BpaError::new(
                    "MODEL.DECLARATION_INCOMPLETE",
                    "a delegation names its delegator and its delegate",
                ));
            }
        };
        if d == g {
            return Err(invalid("a principal does not delegate to itself"));
        }
        // STD-LGS-041 since BPA 1.0-rc10 (finding C-11): `revoke` ends the delegation of
        // the pair now
        if i.get("revoke").is_some_and(crate::pending::truthy) {
            return self.revoke_delegation(i);
        }
        let mut rec = json!({"delegator": d, "delegate": g});
        for k in ["from", "until"] {
            match i.get(k) {
                None | Some(Value::Null) => {}
                Some(Value::String(t)) => {
                    parse_instant(t)?;
                    rec[k] = json!(t);
                }
                Some(_) => return Err(invalid(format!("{k} is an instant"))),
            }
        }
        if let (Some(f), Some(u)) = (s(&rec, "from"), s(&rec, "until"))
            && u <= f
        {
            return Err(invalid("a delegation ends after it starts"));
        }
        if let Some(sc) = i.get("scope").filter(|v| !v.is_null()) {
            let sc = scope_of(sc)?;
            for c in sc["classes"].as_array().into_iter().flatten() {
                self.registry.decl(c.as_str().unwrap_or_default())?;
            }
            rec["scope"] = sc;
        }
        let out = entry(&rec);
        rec["recorded_at"] = json!(self.now);
        rec["recorded_by"] = json!(s(i, "principal").unwrap_or(&self.principal));
        self.store.put_delegation(&rec)?;
        Ok(out)
    }

    /// `revoke_delegation {delegator, delegate}`: end the delegation of a pair now. The
    /// revocation is a revision of the pair, so the delegation it ends stays in the
    /// history. Returns the entry with `revoked_at`.
    pub fn revoke_delegation(&mut self, i: &Value) -> Result<Value, BpaError> {
        let (d, g) = (
            s(i, "delegator").unwrap_or_default(),
            s(i, "delegate").unwrap_or_default(),
        );
        let Some(mut rec) = self.store.delegation(d, g)? else {
            return Err(BpaError::new("IAM.NOT_FOUND", "unknown delegation"));
        };
        if rec.get("revoked_at").is_some_and(|v| !v.is_null()) {
            return Ok(entry(&rec));
        }
        if let Some(m) = rec.as_object_mut() {
            m.remove("revision");
        }
        rec["revoked_at"] = json!(self.now);
        rec["recorded_at"] = json!(self.now);
        rec["recorded_by"] = json!(s(i, "principal").unwrap_or(&self.principal));
        self.store.put_delegation(&rec)?;
        Ok(entry(&rec))
    }

    /// `delegations {party?, delegator?, delegate?, history?}` (FR-FLOW-093): the
    /// delegations of the directory with their state at the clock (`pending`, `in_force`,
    /// `ended` or `revoked`), of all principals or those a `party` gave or holds; with
    /// `history`, every revision. This is the listing an access review reads.
    pub fn delegations(&mut self, i: &Value) -> Result<Value, BpaError> {
        let history = i.get("history").and_then(Value::as_bool).unwrap_or(false);
        let now = self.now.clone();
        let list: Vec<Value> = self
            .store
            .delegations(history)?
            .into_iter()
            .filter(|r| {
                s(i, "party").is_none_or(|p| r["delegator"] == p || r["delegate"] == p)
                    && s(i, "delegator").is_none_or(|p| r["delegator"] == p)
                    && s(i, "delegate").is_none_or(|p| r["delegate"] == p)
            })
            .map(|mut r| {
                r["state"] = json!(state_at(&r, &now));
                r
            })
            .collect();
        Ok(json!({"delegations": list, "at": now}))
    }

    /// The delegate holds a delegation from the delegator that is in force now and covers
    /// the use (STD-LGS-041, DSN-DVM-745): the delegation, or
    ///
    /// - `IAM.DENIED {<use>: "no_delegation", principal, on_behalf_of}` without one, or
    ///   before it starts;
    /// - `IAM.DELEGATION_EXPIRED {principal, on_behalf_of, until}` when it ended or was
    ///   revoked;
    /// - `IAM.DENIED {<use>: "delegation_scope", scope, principal, on_behalf_of}` when the
    ///   use is outside its scope.
    pub fn delegated(
        &mut self,
        delegator: &str,
        delegate: &str,
        usage: &Usage,
    ) -> Result<Value, BpaError> {
        let who = |mut d: Value| {
            d["principal"] = json!(delegate);
            d["on_behalf_of"] = json!(delegator);
            d
        };
        let key = match usage.kind.as_str() {
            "task" => "task",
            _ => "approval",
        };
        let rec = self
            .store
            .delegation(delegator, delegate)?
            .filter(|r| s(r, "from").is_none_or(|f| self.now.as_str() >= f));
        let Some(rec) = rec else {
            return Err(BpaError::with_details(
                "IAM.DENIED",
                who(json!({key: "no_delegation"})),
            ));
        };
        let ended = match (s(&rec, "revoked_at"), s(&rec, "until")) {
            (Some(r), Some(u)) => Some(r.min(u)),
            (Some(r), None) => Some(r),
            (None, Some(u)) if self.now.as_str() >= u => Some(u),
            _ => None,
        };
        if let Some(until) = ended {
            return Err(BpaError::with_details(
                "IAM.DELEGATION_EXPIRED",
                who(json!({"until": until})),
            ));
        }
        if let Some(scope) = rec.get("scope") {
            let reg = &self.registry;
            let ancestors = |c: &str| {
                reg.class(c)
                    .map(|k| k.linearization.clone())
                    .unwrap_or_else(|_| vec![c.to_string()])
            };
            if let Some(member) = outside(scope, usage, &ancestors) {
                return Err(BpaError::with_details(
                    "IAM.DENIED",
                    who(json!({key: "delegation_scope", "scope": member})),
                ));
            }
        }
        Ok(entry(&rec))
    }

    /// Check a delegation chain (DSN-DVM-741, -745): `chain` lists the principals acted
    /// for, outermost first (`ctx.on_behalf_of`); the actor holds a delegation from the
    /// last, and each one from the one before it. Every link must be in force and cover
    /// the use. Returns the delegations, outermost first.
    pub fn delegation_chain(
        &mut self,
        actor: &str,
        chain: &[String],
        usage: &Usage,
    ) -> Result<Vec<Value>, BpaError> {
        let mut out = Vec::new();
        for (n, delegator) in chain.iter().enumerate() {
            let delegate = chain.get(n + 1).map(String::as_str).unwrap_or(actor);
            out.push(self.delegated(delegator, delegate, usage)?);
        }
        Ok(out)
    }

    /// The roles of a principal in the directory of principals (STD-ISA-071), for a
    /// principal acted for (STD-LGS-041: "the roles are those of the directory"): those of
    /// the entry the operation `principal` registered ([`Engine::principal_entry`]), none
    /// without an entry.
    pub fn directory_roles(&mut self, did: &str) -> Result<Vec<String>, BpaError> {
        Ok(self
            .store
            .meta(&format!("principal:{did}"))?
            .and_then(|r| r.get("roles").and_then(Value::as_array).cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Adapter;

    const A: &str = "did:ubos:acme:01900000-0000-7000-8000-000000000021";
    const B: &str = "did:ubos:acme:01900000-0000-7000-8000-000000000022";
    const C: &str = "did:ubos:acme:01900000-0000-7000-8000-000000000023";

    fn adapter() -> Adapter {
        let mut a = Adapter::new().expect("adapter");
        a.execute("set_now", &json!({"now": "2026-03-15T10:00:00.000000Z"}))
            .expect("now");
        a
    }

    fn code(r: Result<Value, BpaError>) -> (&'static str, Value) {
        let e = r.expect_err("refused");
        (e.code, e.details.unwrap_or(Value::Null))
    }

    #[test]
    fn the_directory_entry_follows_the_reference_model() {
        let mut a = adapter();
        let r = a
            .execute("delegation", &json!({"delegator": A, "delegate": B}))
            .expect("delegation");
        assert_eq!(r, json!({"delegator": A, "delegate": B}));
        let r = a
            .execute(
                "delegation",
                &json!({"delegator": A, "delegate": B, "until": "2026-03-16T00:00:00.000000Z"}),
            )
            .expect("delegation");
        assert_eq!(r["until"], "2026-03-16T00:00:00.000000Z");
        assert_eq!(
            code(a.execute("delegation", &json!({"delegator": A}))).0,
            "MODEL.DECLARATION_INCOMPLETE"
        );
        assert_eq!(
            code(a.execute("delegation", &json!({"delegator": A, "delegate": A}))).0,
            "MODEL.INVALID_VALUE"
        );
        assert_eq!(
            code(a.execute(
                "delegation",
                &json!({"delegator": A, "delegate": B, "from": "2026-03-16T00:00:00.000000Z",
                    "until": "2026-03-16T00:00:00.000000Z"})
            ))
            .0,
            "MODEL.INVALID_VALUE"
        );
    }

    #[test]
    fn a_delegation_is_checked_at_the_clock() {
        let mut a = adapter();
        let e = a.engine_mut();
        let approval = Usage::of("approval");
        let (c, d) = code(e.delegated(A, B, &approval));
        assert_eq!(c, "IAM.DENIED");
        assert_eq!(
            d,
            json!({"approval": "no_delegation", "principal": B, "on_behalf_of": A})
        );
        e.delegation(
            &json!({"delegator": A, "delegate": B, "from": "2026-03-16T00:00:00.000000Z",
            "until": "2026-03-17T00:00:00.000000Z"}),
        )
        .expect("delegation");
        assert_eq!(
            code(e.delegated(A, B, &approval)).1["approval"],
            "no_delegation"
        );
        e.now = "2026-03-16T12:00:00.000000Z".into();
        assert_eq!(
            e.delegated(A, B, &approval).expect("in force")["delegator"],
            A
        );
        // the direction matters
        assert_eq!(code(e.delegated(B, A, &approval)).0, "IAM.DENIED");
        e.now = "2026-03-17T00:00:00.000000Z".into();
        let (c, d) = code(e.delegated(A, B, &approval));
        assert_eq!(c, "IAM.DELEGATION_EXPIRED");
        assert_eq!(
            d,
            json!({"principal": B, "on_behalf_of": A, "until": "2026-03-17T00:00:00.000000Z"})
        );
    }

    #[test]
    fn scope_revocation_chain_and_review() {
        let mut a = adapter();
        let e = a.engine_mut();
        e.delegation(
            &json!({"delegator": A, "delegate": B, "scope": {"uses": ["approval"],
            "limit": {"amount": "100000", "currency": "USD"}}}),
        )
        .expect("delegation");
        let mut u = Usage::of("approval");
        u.amount = Some(json!({"amount": "80000.00", "currency": "USD"}));
        e.delegated(A, B, &u).expect("within the limit");
        u.amount = Some(json!({"amount": "120000", "currency": "USD"}));
        let (c, d) = code(e.delegated(A, B, &u));
        assert_eq!(
            (c, d["approval"].as_str(), d["scope"].as_str()),
            ("IAM.DENIED", Some("delegation_scope"), Some("limit"))
        );
        u.amount = Some(json!({"amount": "10", "currency": "EUR"}));
        assert_eq!(code(e.delegated(A, B, &u)).1["scope"], "limit");
        let (c, d) = code(e.delegated(A, B, &Usage::of("task")));
        assert_eq!(
            (c, d["task"].as_str(), d["scope"].as_str()),
            ("IAM.DENIED", Some("delegation_scope"), Some("uses"))
        );
        assert_eq!(
            code(
                e.delegation(&json!({"delegator": A, "delegate": B, "scope": {"uses": ["vote"]}}))
            )
            .0,
            "MODEL.INVALID_VALUE"
        );

        // a chain is as narrow as its narrowest link
        e.delegation(&json!({"delegator": B, "delegate": C}))
            .expect("delegation");
        let chain = [A.to_string(), B.to_string()];
        assert_eq!(
            e.delegation_chain(C, &chain, &Usage::of("approval"))
                .expect("chain")
                .len(),
            2
        );
        assert_eq!(
            code(
                e.delegation_chain(C, &chain, &Usage::of("task"))
                    .map(Value::from)
            )
            .1["scope"],
            "uses"
        );

        // a revocation ends the delegation and stays in the history
        e.now = "2026-03-15T11:00:00.000000Z".into();
        let r = e
            .revoke_delegation(&json!({"delegator": A, "delegate": B}))
            .expect("revoke");
        assert_eq!(r["revoked_at"], "2026-03-15T11:00:00.000000Z");
        let (c, d) = code(e.delegated(A, B, &Usage::of("approval")));
        assert_eq!(
            (c, d["until"].as_str()),
            (
                "IAM.DELEGATION_EXPIRED",
                Some("2026-03-15T11:00:00.000000Z")
            )
        );
        let l = e.delegations(&json!({"party": B})).expect("list");
        let states: Vec<&str> = l["delegations"]
            .as_array()
            .expect("list")
            .iter()
            .map(|r| r["state"].as_str().expect("state"))
            .collect();
        assert_eq!(states, ["revoked", "in_force"]);
        let h = e
            .delegations(&json!({"delegator": A, "history": true}))
            .expect("history");
        assert_eq!(h["delegations"].as_array().expect("list").len(), 2);
        assert_eq!(h["delegations"][0]["recorded_by"], e.principal);
    }
}

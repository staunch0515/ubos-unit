//! Execution of logic (PH-1 step 5b, DEC-056): the store-facing half of the instructions
//! of ABI 1.0 ([`EngineHost`], STD-ISA-010…), the `execute` operation (one process per
//! invocation, STD-TXN-001; automatic retry on `TXN.HEAD_MOVED` and
//! `TXN.READ_SET_CHANGED`, STD-TXN-023), its journal and metering records
//! (STD-CTX-005, -011) and the logic-asset rules of STD-CTX-022 and -030. The interpreter
//! and the gateway live in `ubos-runtime`.

use crate::relations::{self, extensions_of};
use crate::stateful::{Engine, commit_on};
use crate::transactions::effects_of;
use crate::versioning::{Process, process, record};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};
use ubos_expr::{Ty, Val, from_json};
use ubos_model::Registry;
use ubos_runtime::isa;
use ubos_runtime::program::{self, PROTECTED};
use ubos_runtime::{Core, Frame, Host, Instruction, Pending, Replay};
use ubos_types::{BpaError, canonical, content_id, names};
use ubos_version::{ObjectState, Repo, Segment, State, at};

/// Codes that start another attempt (STD-TXN-023).
const RETRY_CODES: &[&str] = &["TXN.HEAD_MOVED", "TXN.READ_SET_CHANGED"];
/// Attempts per invocation unless `max_attempts` is given.
const MAX_ATTEMPTS: u64 = 5;

fn s<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

fn invalid(m: &str) -> BpaError {
    BpaError::new("MODEL.INVALID_VALUE", m)
}

fn not_found(m: &str) -> BpaError {
    BpaError::new("IAM.NOT_FOUND", m)
}

/// The answer for a target that names no object: an identifier, or a URI of this VAE.
fn missing_target(t: &Value) -> BpaError {
    match ubos_types::addr::parse_uri(t) {
        Ok(p) => not_found(&format!(
            "no object at {}",
            s(&p, "canonical").unwrap_or_default()
        )),
        Err(_) => not_found("unknown object"),
    }
}

fn last_segment(v: &Value) -> String {
    v.as_str()
        .map(|c| c.rsplit('/').next().unwrap_or(c).to_string())
        .unwrap_or_default()
}

/// 32 bytes from lowercase hexadecimal.
fn unhex32(v: &Value, what: &str) -> Result<[u8; 32], BpaError> {
    let bad = || invalid(&format!("{what} is 32 bytes in hexadecimal"));
    let s = v.as_str().ok_or_else(bad)?;
    if s.len() != 64 || !s.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err(bad());
    }
    let mut out = [0u8; 32];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).map_err(|_| bad())?;
    }
    Ok(out)
}

/// The engine as the host of a run: the snapshot of the branch, the pending objects and
/// the instructions that read or change the store.
pub struct EngineHost<'a> {
    e: &'a mut Engine,
    /// The part of the pinned snapshot the process has read (PH-2 step 0b, DEC-087): the
    /// governance objects and logic assets, then each object on its first use; the whole
    /// snapshot on a branch with a parent line.
    view: Option<State>,
    /// `(branch, cseq)` of the pinned snapshot.
    coord: Option<(String, u64)>,
    /// The view holds the whole snapshot.
    full: bool,
    /// Objects already looked up in the index (present or not).
    tried: HashSet<String>,
    /// The transitions and guards of the process for its commit (STD-ISA-017, since 1.0-rc3).
    pub(crate) flow: ubos_flow::Flow,
    /// The policy set of the branch at the snapshot, resolved on the first enforcement
    /// (`None` inside: no policies, grants only; DSN-DVM-801, step 13b).
    policies: Option<Option<crate::authz::PolicySet>>,
    /// Decisions of this attempt by `(action, class, object, origin)` (DSN-DVM-806); the
    /// origin is the port and the asset of the frame that asks (PH-3 step 3).
    decisions: BTreeMap<(String, String, Option<String>, String), Option<BpaError>>,
    /// The stored calendars and rates at the pinned snapshot and the valid time of the
    /// process, resolved when an expression first names one (DSN-DVM-410, -447): the
    /// key is `(pinned commit, asof)`.
    reference: Option<((String, String), std::rc::Rc<crate::money::Snapshot>)>,
    /// The `require` outcomes of the decisions of this attempt as `(object, port,
    /// decision result)`, collected instead of stopping the call when the request defers
    /// (STD-TXN-060, DSN-DVM-550); `None` when it does not.
    pub(crate) deferring: Option<Vec<crate::pending::Required>>,
    /// The classes the process reads and writes in an earlier schema version than the
    /// current one, with that version (STD-CLS-061 since 1.0-rc12): those the
    /// installation record of their Buk states on the branch, after the revert of an
    /// upgrade. Resolved on the first read or write once the snapshot is pinned.
    logic_schemas: Option<BTreeMap<String, i64>>,
    /// The reads of this attempt that are not the read of one object — the totals of a
    /// ledger key and the results of the queries of the logic — with what they gave
    /// (DSN-DVM-511): part of the read set of a serializable process.
    pub(crate) ranges: Vec<RangeRead>,
    /// The attempt of the process this host serves, from 1 (STD-TXN-023): the calls of
    /// an attempt are recorded and compensated under it (STD-TXN-051; finding K11-2).
    pub(crate) attempt: u64,
}

/// A read of a process over a set that a later commit may extend: its kind (`balance` or
/// `query`), the request that repeats it at another commit of the branch, and its result.
#[derive(Clone, Debug)]
pub(crate) struct RangeRead {
    kind: &'static str,
    /// The request, without its coordinate on the branch.
    input: Value,
    /// The origin of the instruction, which filters the rows of a query (PH-3 step 3).
    origin: Option<Value>,
    seen: Value,
}

/// The message of the `TXN.READ_SET_CHANGED` of a commit that reached its flush at
/// another head than the one its range reads were compared at (another writer of the
/// store committed in between): nothing was written, and the reads are compared again.
pub(crate) const RANGE_RACE: &str = "the range reads were compared at another head";

/// How often the range reads of a commit are compared again after such a race.
const RANGE_RACES: u32 = 8;

impl Engine {
    /// STD-TXN-022, DSN-DVM-511: the range reads of a serializable process, repeated at
    /// the head of its branch. Returns the sequence number of that head when every read
    /// gives what the process saw; fails with `TXN.READ_SET_CHANGED` naming the reads
    /// that a commit since the snapshot changed.
    pub(crate) fn ranges_unchanged(
        &mut self,
        branch: &str,
        ranges: &[RangeRead],
    ) -> Result<u64, BpaError> {
        let (head, cseq) = {
            let mut repo = Repo::new(self.store.as_mut(), &self.registry);
            let head = repo.head(branch)?;
            let m = repo.meta(head)?;
            (m.commit_id, m.cseq)
        };
        let mut changed = Vec::new();
        for r in ranges {
            let mut input = r.input.clone();
            let now = match r.kind {
                "balance" => {
                    input["time"] = json!(cseq);
                    let t = self.ledger_totals(&input)?;
                    json!({"totals": t["totals"], "entries": t["entries"]})
                }
                _ => {
                    input["commit"] = json!(head);
                    self.authz.origin = r.origin.clone();
                    let q = self.query(&input);
                    self.authz.origin = None;
                    q?["objects"].clone()
                }
            };
            if now != r.seen {
                changed.push(match r.kind {
                    "balance" => json!({"kind": "balance", "class": input["class"],
                        "ledger_key": input["ledger_key"]}),
                    _ => json!({"kind": "query", "from": input["from"], "where": input["where"]}),
                });
            }
        }
        if changed.is_empty() {
            Ok(cseq)
        } else {
            Err(BpaError::with_details(
                "TXN.READ_SET_CHANGED",
                json!({"reads": changed}),
            ))
        }
    }
}

impl<'a> EngineHost<'a> {
    pub(crate) fn new(e: &'a mut Engine) -> EngineHost<'a> {
        EngineHost {
            e,
            view: None,
            coord: None,
            full: false,
            tried: HashSet::new(),
            flow: ubos_flow::Flow::default(),
            policies: None,
            decisions: BTreeMap::new(),
            reference: None,
            deferring: None,
            logic_schemas: None,
            ranges: Vec::new(),
            attempt: 1,
        }
    }

    // ---- stored calendars and rates (DSN-DVM-410, -447; PH-2 step 3a) ----

    /// The calendars and rates at the coordinates of the process, when `text` (an
    /// expression, or a declaration that holds expressions) may name one.
    fn stored_reference(
        &mut self,
        core: &mut Core,
        text: &str,
    ) -> Result<Option<std::rc::Rc<crate::money::Snapshot>>, BpaError> {
        if !ubos_expr::mentions_reference(text) {
            return Ok(None);
        }
        let st = self.state(core)?.clone();
        let asof = core.asof();
        let key = (
            core.pins.get(&core.branch).cloned().unwrap_or_default(),
            asof.clone(),
        );
        if let Some((k, data)) = &self.reference
            && *k == key
        {
            return Ok(Some(data.clone()));
        }
        let lazy = self.lazy();
        let data = std::rc::Rc::new(self.e.reference_in(
            &st,
            lazy,
            Some(asof.as_str()).filter(|a| !a.is_empty()),
        )?);
        self.reference = Some((key, data.clone()));
        Ok(Some(data))
    }

    /// The versions of calendars and rates an evaluation used become inputs of the
    /// process, so that the derivation of its changes names them (DSN-DVM-410: the rate
    /// version of a conversion is part of the evidence).
    /// The decision tables at the coordinates of the process, when the guards in `text`
    /// may call `decide` (STD-LGS-040, 1.0-rc10).
    fn deciding(
        &mut self,
        core: &mut Core,
        text: &str,
        ctx: &Map<String, Value>,
        stored: &Option<std::rc::Rc<crate::money::Snapshot>>,
    ) -> Result<Option<std::rc::Rc<crate::deciding::Deciding>>, BpaError> {
        if !ubos_expr::mentions_decide(text) {
            return Ok(None);
        }
        let st = self.state(core)?.clone();
        let lazy = self.lazy();
        let asof = core.asof();
        self.e
            .deciding_in(&st, lazy, &asof, ctx, stored.clone())
            .map(Some)
    }

    /// The table versions the guards consulted go to the rule binding of the commit.
    fn note_decided(&mut self, deciding: &Option<std::rc::Rc<crate::deciding::Deciding>>) {
        if let Some(d) = deciding {
            for t in d.settle(&mut self.e.rules) {
                self.flow.evaluated(&t);
            }
        }
    }

    fn note_reference(&mut self, core: &mut Core) {
        let Some((_, data)) = &self.reference else {
            return;
        };
        for (oid, version) in data.take_used() {
            let trip = json!({"object": oid, "version": version, "asof": core.asof()});
            if !core.triples.contains(&trip) {
                core.triples.push(trip);
            }
        }
    }

    // ---- authorization (STD-ISA-005; DSN-DVM-801, -804, -806, -807; step 13b) ----

    /// Where an instruction runs (STD-LGS-020 since 1.0-rc12; PH-3 step 3): `{origin,
    /// origin_port?, origin_asset}` of the logic frame that runs it — the port whose logic
    /// it is and the asset of that logic — or nothing for the request itself and for an
    /// evaluation, whose frames have no logic asset.
    fn origin_of(core: &Core) -> Option<Value> {
        let f = core.frames.last()?;
        let asset = f.asset.get("name").filter(|a| a.is_string())?;
        let mut o = json!({"origin": if f.origin_port.is_some() { "port" } else { "logic" },
            "origin_asset": asset});
        if let Some(p) = &f.origin_port {
            o["origin_port"] = json!(p);
        }
        Some(o)
    }

    /// Authorize an action of the process on a class or an object: the grants of the
    /// process (STD-ISA-005) and, when the branch holds a policy set, the policies — on
    /// the resource and on the branch (DSN-DVM-807). A denial is `IAM.DENIED`, or
    /// `IAM.NOT_FOUND` for a read-type action and for a resource the principal may not
    /// read (DSN-DVM-804). Decisions are cached per attempt (DSN-DVM-806).
    fn permit(
        &mut self,
        core: &mut Core,
        action: &str,
        cls: &str,
        oid: Option<&str>,
    ) -> Result<(), BpaError> {
        core.authorize(action, cls)?;
        if action == "none" {
            return Ok(());
        }
        if self.policies.is_none() {
            let st = self.state(core)?.clone();
            let set = self.e.policy_set_in(&st, &core.branch)?;
            self.policies = Some(set);
        }
        let Some(set) = self.policies.as_ref().and_then(|p| p.clone()) else {
            return Ok(());
        };
        // STD-LGS-020 (1.0-rc12), PH-3 step 3: where the instruction runs — the port whose
        // logic runs it and the asset of that logic; nothing for the request itself
        let origin = Self::origin_of(core);
        let key = (
            action.to_string(),
            cls.to_string(),
            oid.map(str::to_string),
            origin.as_ref().map(Value::to_string).unwrap_or_default(),
        );
        if let Some(decided) = self.decisions.get(&key) {
            // the decision as it was made, with its details: the admission of a port
            // call decides first and the instruction answers with the same refusal
            return match decided {
                None => Ok(()),
                Some(e) => Err(e.clone()),
            };
        }
        let principal = ubos_authz::Principal {
            id: s(&core.context, "principal")
                .unwrap_or_default()
                .to_string(),
            kind: s(&core.context, "principal_kind")
                .unwrap_or("human")
                .to_string(),
            // the role of the context and the roles the host states of the principal
            // beside it (DEC-140 item 3)
            roles: ubos_proto::role_set(s(&core.context, "role"), Some(&json!(core.roles))),
            auth_level: s(&core.context, "auth_level").map(str::to_string),
        };
        let mut ctx = self
            .decision_ctx(core)?
            .as_object()
            .cloned()
            .unwrap_or_default();
        if let Some(a) = s(&core.context, "auth_level") {
            ctx.insert("auth_level".into(), json!(a));
        }
        for (k, v) in origin
            .as_ref()
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            ctx.insert(k.clone(), v.clone());
        }
        let branch = core.branch.clone();
        let kind = self.e.branch_meta(&branch)?.kind;
        let resource = match oid {
            Some(oid) => {
                let body = self.head_body(core, oid)?;
                let state = self.object_state(core, oid)?;
                let slug = self.slug_of(core, oid)?;
                ubos_authz::Resource::Object {
                    oid: oid.to_string(),
                    class: cls.to_string(),
                    lineage: self.registry(core)?.class(cls)?.linearization.clone(),
                    branch: branch.clone(),
                    branch_kind: kind.clone(),
                    slug,
                    state,
                    body,
                }
            }
            None => ubos_authz::Resource::Class {
                name: cls.to_string(),
            },
        };
        let pid = core.process_id.clone();
        let outcome = (|| -> Result<(), BpaError> {
            for res in [
                &resource,
                &ubos_authz::Resource::Branch {
                    name: branch.clone(),
                    kind: kind.clone(),
                },
            ] {
                let d = self.e.decide_access(
                    &set,
                    &branch,
                    &principal,
                    action,
                    res,
                    &ctx,
                    Some(&pid),
                )?;
                if d.allow {
                    continue;
                }
                if program::READ_ACTIONS.contains(&action) {
                    return Err(BpaError::new("IAM.NOT_FOUND", "not visible"));
                }
                let visible = self.e.decide_access(
                    &set,
                    &branch,
                    &principal,
                    "read",
                    res,
                    &ctx,
                    Some(&pid),
                )?;
                if !visible.allow {
                    return Err(BpaError::new("IAM.NOT_FOUND", "not visible"));
                }
                return Err(BpaError::with_details(
                    "IAM.DENIED",
                    json!({"action": action, "policies": d.policies}),
                ));
            }
            Ok(())
        })();
        // only decisions are kept: a failure of the evaluation is not one
        match &outcome {
            Ok(()) => {
                self.decisions.insert(key, None);
            }
            Err(e) if e.code == "IAM.NOT_FOUND" || e.code == "IAM.DENIED" => {
                self.decisions.insert(key, Some(e.clone()));
            }
            Err(_) => {}
        }
        outcome
    }

    // ---- lifecycles (STD-CLS-004, since 1.0-rc3) ----

    /// The lifecycle in force for a class on the snapshot.
    fn lifecycle_of(
        &mut self,
        core: &mut Core,
        cls: &str,
    ) -> Result<Option<crate::flow::Lifecycle>, BpaError> {
        let st = self.state(core)?.clone();
        let reg = self.registry(core)?;
        let mut repo = self.repo();
        crate::flow::Lifecycles::of(&repo).lifecycle(&mut repo, None, &st, &reg, cls)
    }

    /// The lifecycle state of an object as this process sees it: after its pending
    /// transition, the initial state of a pending create, else the head version's.
    fn object_state(&mut self, core: &mut Core, oid: &str) -> Result<Option<String>, BpaError> {
        if let Some(m) = self.flow.transitions.get(oid) {
            return Ok(Some(m.to.clone()));
        }
        if let Some(p) = core.pending.get(oid).filter(|p| p.change.is_some()) {
            let cls = p.class.clone();
            return Ok(self
                .lifecycle_of(core, &cls)?
                .and_then(|(_, _, b)| s(&b, "initial").map(str::to_string)));
        }
        let head = self
            .object(core, oid)?
            .map(|o| o.head.clone())
            .ok_or_else(|| not_found("unknown object"))?;
        Ok(crate::flow::state_of(&self.version(&head)?))
    }

    /// STD-ISA-017: a lifecycle transition as the effect of the current port.
    fn commit_transition(
        &mut self,
        core: &mut Core,
        a: &Map<String, Value>,
        d: &Instruction,
    ) -> Result<Value, BpaError> {
        let oid = self.target(core, &a["target"])?;
        let cls = self.class_of(core, &oid)?;
        let name = s(&Value::Object(a.clone()), "transition")
            .unwrap_or_default()
            .to_string();
        let frame = core.frames.last().cloned().unwrap_or_default();
        let reg = self.registry(core)?;
        let decl = frame.port.as_deref().and_then(|p| {
            reg.class(&cls)
                .ok()
                .and_then(|c| c.ports.get(p).map(|q| q.decl.clone()))
        });
        let Some(decl) = decl.filter(|p| s(p, "transition") == Some(name.as_str())) else {
            return Err(BpaError::with_details(
                "FLOW.TRANSITION_NOT_ALLOWED",
                json!({"transition": name, "message": "the port does not name the transition"}),
            ));
        };
        let Some((_, _, lc)) = self.lifecycle_of(core, &cls)? else {
            return Err(BpaError::with_details(
                "FLOW.TRANSITION_NOT_ALLOWED",
                json!({"transition": name, "message": "the class has no lifecycle"}),
            ));
        };
        let current = self.object_state(core, &oid)?;
        let Some(t) = ubos_flow::transition(&lc, &name)
            .filter(|t| ubos_flow::leaves(t, current.as_deref()))
            .cloned()
        else {
            return Err(BpaError::with_details(
                "FLOW.TRANSITION_NOT_ALLOWED",
                json!({"transition": name, "from": current}),
            ));
        };
        let current = current.unwrap_or_default();
        let to = s(&t, "to").unwrap_or_default().to_string();
        let guards = t
            .get("guards")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let n_effects = ubos_flow::effects(&lc, &current, "exit").len()
            + ubos_flow::effects(&lc, &to, "entry").len();
        core.per_item(d, (guards.len() + n_effects) as u64)?;
        let mut body = Value::Object(self.head_body(core, &oid)?);
        let decls = ubos_flow::param_decls(&decl);
        let params = ubos_flow::params_json(&frame.params)?;
        let ctx = self.decision_ctx(core)?;
        let ctx = ctx.as_object().cloned().unwrap_or_default();
        let stored = self.stored_reference(core, &format!("{t}{lc}"))?;
        let deciding = self.deciding(core, &t.to_string(), &ctx, &stored)?;
        let failed = scoped_deciding(&deciding, &stored, || {
            ubos_flow::failed_transition_guards(&reg, &cls, &t, &decls, &body, &params, &ctx)
        });
        self.note_reference(core);
        self.note_decided(&deciding);
        let failed = failed?;
        if !failed.is_empty() {
            return Err(BpaError::with_details(
                "FLOW.GUARD_FAILED",
                json!({"transition": name, "failed": failed}),
            ));
        }
        let mut sets: Map<String, Value> = Map::new();
        for (state, kind) in [(current.as_str(), "exit"), (to.as_str(), "entry")] {
            for ef in ubos_flow::effects(&lc, state, kind) {
                let r = (|| -> Result<(), BpaError> {
                    if let Some(set) = ef.get("set").and_then(Value::as_object) {
                        for (f, text) in set {
                            if !reg.class(&cls)?.fields.contains_key(f) {
                                return Err(invalid(&format!("undeclared field {f}")));
                            }
                            let text = text.as_str().unwrap_or_default();
                            let v = crate::money::scoped(&stored, || {
                                ubos_flow::eval_value(
                                    &reg,
                                    &cls,
                                    text,
                                    &body,
                                    Some((&decls, &params)),
                                    Some(&ctx),
                                )
                            })?;
                            body[f] = v.clone();
                            sets.insert(f.clone(), v);
                        }
                    } else {
                        let logic = s(ef, "logic").unwrap_or_default();
                        let (asset_name, fname) = logic.split_once('#').unwrap_or((logic, ""));
                        let (asset, vh) = self.asset(core, asset_name)?;
                        let fr = Frame {
                            asset,
                            vh: Some(vh),
                            fname: Some(fname.to_string()),
                            oid: Some(oid.clone()),
                            this: Some(body.clone()),
                            cls: Some(cls.clone()),
                            port: frame.port.clone(),
                            impl_class: None,
                            params: BTreeMap::new(),
                            param_types: frame.param_types.clone(),
                            origin_port: frame.port.as_ref().map(|p| format!("{cls}.{p}")),
                            internal: false,
                        };
                        program::run_function(core, self, fr, &params)?;
                        body = Value::Object(self.head_body(core, &oid)?);
                    }
                    Ok(())
                })();
                if let Err(e) = r {
                    return Err(BpaError::with_details(
                        "FLOW.EFFECT_FAILED",
                        json!({"state": state, "effect": kind, "code": e.code}),
                    ));
                }
            }
        }
        for f in ubos_flow::field_rules(&lc, &to)
            .and_then(|r| r.get("required"))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            if body.get(f).is_none_or(Value::is_null) {
                return Err(BpaError::with_details(
                    "FLOW.FIELD_RULE_VIOLATED",
                    json!({"state": to, "field": f, "rule": "required"}),
                ));
            }
        }
        self.stage_update(core, &oid, sets.clone(), None, None, None)?;
        let moved = self.flow.transitions.entry(oid.clone()).or_default();
        moved.from = current.clone();
        moved.to = to.clone();
        moved.fields.extend(sets.keys().cloned());
        for g in &guards {
            self.flow
                .passed(&format!("{name}/{}", s(g, "name").unwrap_or_default()));
        }
        Ok(json!({"from": current, "to": to}))
    }

    /// STD-ISA-036: the ports of an object with their availability for this principal.
    fn read_actions(
        &mut self,
        core: &mut Core,
        a: &Map<String, Value>,
        d: &Instruction,
    ) -> Result<Value, BpaError> {
        let oid = self.target(core, &a["target"])?;
        let cls = self.class_of(core, &oid)?;
        self.permit(core, &d.authorization, &cls, Some(&oid))?;
        self.object(core, &oid)?;
        let st = self.state(core)?.clone();
        let lazy = self.lazy();
        let dctx = self.decision_ctx(core)?;
        let dctx = dctx.as_object().cloned().unwrap_or_default();
        let branch = core.branch.clone();
        let grants = core.grants.clone();
        // the principal's permission as `Core::authorize` decides it (STD-ISA-005)
        let mut permit = |action: &str, c: &str| match &grants {
            None => true,
            Some(g) => {
                action == "none"
                    || g.iter()
                        .any(|x| x == action || *x == format!("{action}:{c}"))
            }
        };
        let out = self
            .e
            .actions_in(&st, &branch, &oid, &dctx, Some(&mut permit), lazy)?;
        let n = out["actions"].as_array().map_or(0, Vec::len) as u64;
        core.per_item(d, n)?;
        Ok(out)
    }

    fn repo(&mut self) -> Repo<'_> {
        Repo::new(self.e.store.as_mut(), &self.e.registry)
    }

    /// The pinned snapshot of the branch (STD-TXN-002), as far as the process has read it:
    /// the objects a process reads as a whole (policies, lifecycles, class extensions,
    /// sheets and property declarations, logic assets) are loaded first, every other object
    /// on its first use ([`Self::object`]), so that a process costs what it reads and not
    /// the size of its branch (PH-2 step 0b, DEC-087). A branch with a parent line
    /// (STD-VER-080) is read as a whole view.
    fn state(&mut self, core: &mut Core) -> Result<&State, BpaError> {
        if !core.pins.contains_key(&core.branch) {
            let mut repo = self.repo();
            let head = repo.head(&core.branch)?;
            let id = repo.meta(head)?.commit_id;
            core.pins.insert(core.branch.clone(), id);
        }
        if self.view.is_none() {
            let branch = core.branch.clone();
            let parent_line = self.e.branch_meta(&branch)?.parent_line.is_some();
            let classes = self.whole_classes();
            let mut repo = self.repo();
            let snap = repo.select(&branch, &json!({"commit": core.pins[&branch]}))?;
            let cseq = repo.meta(snap.commit)?.cseq;
            let st = if parent_line {
                repo.view(&branch, &json!({"evaluated_at": core.pins}))?
                    .0
                    .state
            } else {
                let mut st = State::default();
                for c in &classes {
                    st.objects.extend(repo.objects_in(&branch, cseq, Some(c))?);
                }
                st
            };
            self.full = parent_line;
            self.coord = Some((branch, cseq));
            self.view = Some(st);
        }
        Ok(self.view.as_ref().expect("view"))
    }

    /// The classes a process reads as a whole: the governance classes and the logic
    /// asset classes.
    fn whole_classes(&self) -> Vec<String> {
        let mut out: Vec<String> = [
            "Policy",
            "Lifecycle",
            "ClassExtension",
            "GovernanceSheet",
            "PropertyDecl",
        ]
        .iter()
        .map(|c| c.to_string())
        .collect();
        // the attachments the sheets and tables apply through (PH-2 step 5b)
        if crate::attachments::declared(&self.e.registry) {
            out.push(crate::attachments::ATTACHMENT_CLASS.to_string());
        }
        out.extend(
            self.e
                .registry
                .classes()
                .filter(|c| c.linearization.iter().any(|x| x == "LogicAsset"))
                .map(|c| c.name.clone()),
        );
        out
    }

    /// An object of the pinned snapshot, read from the index on its first use.
    fn object(&mut self, core: &mut Core, oid: &str) -> Result<Option<ObjectState>, BpaError> {
        self.state(core)?;
        if !self.full
            && !self.tried.contains(oid)
            && !self
                .view
                .as_ref()
                .is_some_and(|v| v.objects.contains_key(oid))
        {
            let (branch, cseq) = self.coord.clone().expect("coordinate");
            let found = self
                .repo()
                .objects_in_ids(&branch, cseq, &[oid.to_string()])?;
            if let (Some(v), Some(o)) = (self.view.as_mut(), found.get(oid)) {
                v.objects.insert(oid.to_string(), o.clone());
            }
            self.tried.insert(oid.to_string());
        }
        Ok(self.view.as_ref().and_then(|v| v.objects.get(oid).cloned()))
    }

    /// The `:rel` coordinate of a cascade over the view: the snapshot, unless the view is
    /// whole.
    fn lazy(&self) -> Option<(String, Option<u64>)> {
        match (&self.coord, self.full) {
            (Some((b, c)), false) => Some((b.clone(), Some(*c))),
            _ => None,
        }
    }

    /// The schema version in which the process reads and writes a class, when it is not
    /// the current one (STD-CLS-061 since 1.0-rc12, the open point of 1.0-rc11): the one
    /// the installation record of the Buk that supplied the class states on the branch.
    /// After the revert of an upgrade the record states the earlier version, so the logic
    /// of the earlier version runs unchanged — its reads are lensed backward and its
    /// writes forward, as those of a client of the earlier version.
    fn logic_schema(&mut self, class: &str) -> Result<Option<i64>, BpaError> {
        if self.e.registry.no_steps() || self.e.registry.packages.classes.is_empty() {
            return Ok(None);
        }
        if self.logic_schemas.is_none() {
            let Some((branch, _)) = self.coord.clone() else {
                return Ok(None);
            };
            self.logic_schemas = Some(self.e.buk_schema_versions(&branch)?);
        }
        Ok(self
            .logic_schemas
            .as_ref()
            .and_then(|m| m.get(class))
            .copied())
    }

    /// A version as the process reads it: in the schema version of its logic
    /// ([`Self::logic_schema`]), else in the current one as every read (STD-CLS-061).
    fn version(&mut self, vh: &str) -> Result<Value, BpaError> {
        if self.e.registry.no_steps() || self.e.registry.packages.classes.is_empty() {
            return self.repo().version(vh);
        }
        let mut v = self.repo().stored_version(vh)?;
        let class = s(&v, "class").unwrap_or_default().to_string();
        match (
            self.logic_schema(&class)?,
            v.get("schema_version").and_then(Value::as_i64),
        ) {
            (Some(t), Some(stored)) => {
                if stored != t {
                    let body = v["body"].as_object().cloned().unwrap_or_default();
                    v["body"] = Value::Object(self.e.registry.lens_body(&class, &body, stored, t)?);
                    v["schema_version"] = json!(t);
                }
                Ok(v)
            }
            _ => self.e.registry.to_current(v),
        }
    }

    /// A create or an update of the process names the schema version of its logic when
    /// that is not the current one, so that the commit lenses it forward (STD-CLS-061).
    fn stamp_schema(&mut self, ch: &mut Value, class: &str) -> Result<(), BpaError> {
        if ch.get("schema_version").is_none()
            && let Some(t) = self.logic_schema(class)?
        {
            ch["schema_version"] = json!(t);
        }
        Ok(())
    }

    /// The registry with the extensions in force on the snapshot.
    fn registry(&mut self, core: &mut Core) -> Result<Registry, BpaError> {
        let st = self.state(core)?.clone();
        let exts = extensions_of(&mut self.repo(), &st)?;
        if exts.is_empty() {
            Ok(self.e.registry.clone())
        } else {
            self.e.registry.with_extensions(&exts)
        }
    }

    // ---- targets ----

    fn target_id(
        &mut self,
        core: &mut Core,
        t: &Value,
        missing_ok: bool,
    ) -> Result<Option<String>, BpaError> {
        if let Some(id) = t.as_str().filter(|x| names::matches("uuid", x)) {
            if core.pending.contains_key(id) || self.object(core, id)?.is_some() {
                return Ok(Some(id.to_string()));
            }
            if missing_ok {
                return Ok(None);
            }
            return Err(not_found("unknown object"));
        }
        if !t.as_str().is_some_and(|x| x.starts_with("ubos://")) {
            return Err(invalid("a target is a URI or an object id"));
        }
        let p = ubos_types::addr::parse_uri(t)?;
        if !ubos_types::addr::is_own(&p, &self.e.store.authority()) {
            return Err(not_found(
                "objects of other VAEs are reached only as published objects",
            ));
        }
        let (class, slug) = (
            s(&p, "class").unwrap_or_default(),
            s(&p, "slug").unwrap_or_default(),
        );
        if let Some((oid, _)) = core
            .pending
            .iter()
            .find(|(_, o)| o.class == class && o.slug == slug)
        {
            return Ok(Some(oid.clone()));
        }
        self.state(core)?;
        let found = if self.full {
            self.view.as_ref().and_then(|st| {
                st.objects
                    .iter()
                    .find(|(_, o)| o.class == class && o.slug == slug)
                    .map(|(id, o)| (id.clone(), o.clone()))
            })
        } else {
            let (branch, cseq) = self.coord.clone().expect("coordinate");
            self.repo().object_by_slug(&branch, cseq, class, slug)?
        };
        if let Some((oid, o)) = found {
            if let Some(v) = self.view.as_mut() {
                v.objects.insert(oid.clone(), o);
            }
            self.tried.insert(oid.clone());
            return Ok(Some(oid));
        }
        if missing_ok {
            return Ok(None);
        }
        Err(missing_target(t))
    }

    fn target(&mut self, core: &mut Core, t: &Value) -> Result<String, BpaError> {
        Ok(self.target_id(core, t, false)?.expect("present"))
    }

    fn segment(&mut self, core: &mut Core, oid: &str) -> Result<Option<Segment>, BpaError> {
        let asof = core.asof();
        Ok(self
            .object(core, oid)?
            .and_then(|o| at(&o.timeline, &asof).cloned()))
    }

    fn class_of(&mut self, core: &mut Core, oid: &str) -> Result<String, BpaError> {
        if let Some(p) = core.pending.get(oid) {
            return Ok(p.class.clone());
        }
        Ok(self
            .object(core, oid)?
            .map(|o| o.class.clone())
            .unwrap_or_default())
    }

    fn head_body(&mut self, core: &mut Core, oid: &str) -> Result<Map<String, Value>, BpaError> {
        if let Some(p) = core.pending.get(oid) {
            return Ok(p.body.clone());
        }
        let head = self
            .object(core, oid)?
            .map(|o| o.head.clone())
            .ok_or_else(|| not_found("unknown object"))?;
        Ok(self.version(&head)?["body"]
            .as_object()
            .cloned()
            .unwrap_or_default())
    }

    fn slug_of(&mut self, core: &mut Core, oid: &str) -> Result<String, BpaError> {
        if let Some(p) = core.pending.get(oid) {
            return Ok(p.slug.clone());
        }
        Ok(self
            .object(core, oid)?
            .map(|o| o.slug.clone())
            .unwrap_or_default())
    }

    // ---- assets (STD-CTX-022, -023, -030) ----

    /// `(body, version hash)` of a logic asset by object id or name, pinned for the process.
    pub(crate) fn asset(
        &mut self,
        core: &mut Core,
        key: &str,
    ) -> Result<(Value, String), BpaError> {
        if names::matches("uuid", key) {
            self.object(core, key)?;
        }
        let objects: Vec<(String, String, String)> = self
            .state(core)?
            .objects
            .iter()
            .map(|(id, o)| (id.clone(), o.class.clone(), o.head.clone()))
            .collect();
        let mut cands = Vec::new();
        for (oid, class, head) in &objects {
            let is_logic = self
                .e
                .registry
                .class(class)
                .is_ok_and(|c| c.linearization.iter().any(|x| x == "LogicAsset"));
            let v = self.version(head)?;
            if v["tombstone"] == json!(true) {
                continue;
            }
            if oid == key || (is_logic && s(&v["body"], "name") == Some(key)) {
                cands.push((oid.clone(), class.clone(), head.clone()));
            }
        }
        let Some((oid, class, head)) = cands.into_iter().next() else {
            return Err(not_found(&format!("no logic asset {key}")));
        };
        if !self
            .e
            .registry
            .class(&class)
            .is_ok_and(|c| c.linearization.iter().any(|x| x == "LogicAsset"))
        {
            return Err(BpaError::new(
                "MODEL.REFERENCE_INVALID",
                "not a logic asset",
            ));
        }
        // STD-TIME-041 (1.0-rc8): under a restatement, the version of its mode
        let head = match self.e.logic_mode.clone() {
            Some(lm) if !core.pinned.contains_key(&oid) => {
                let timeline = self
                    .state(core)?
                    .objects
                    .get(&oid)
                    .map(|o| o.timeline.clone())
                    .unwrap_or_default();
                lm.version(&head, &timeline)
            }
            _ => head,
        };
        let vh = core.pinned.entry(oid).or_insert(head).clone();
        let body = self.version(&vh)?["body"].clone();
        self.check_asset(core, &body)?;
        if !core.logic.contains(&vh) {
            core.logic.push(vh.clone());
        }
        Ok((body, vh))
    }

    fn check_asset(&mut self, core: &mut Core, body: &Value) -> Result<(), BpaError> {
        let (major, minor) = isa::abi_version(body.get("abi"))?;
        if major != 1 || minor > 0 {
            return Err(BpaError::new(
                "LOGIC.ABI_UNSUPPORTED",
                "this implementation supports ABI 1.0",
            ));
        }
        match s(body, "tier") {
            Some("host") => {}
            Some("l2") if self.e.l2 => {}
            Some("l2") => {
                return Err(BpaError::new(
                    "LOGIC.NOT_AVAILABLE",
                    "L2 execution is not enabled",
                ));
            }
            _ => {
                return Err(BpaError::new(
                    "LOGIC.NOT_AVAILABLE",
                    "L3 components come with a later release",
                ));
            }
        }
        let kind = self.e.branch_meta(&core.branch)?.kind;
        if PROTECTED.contains(&kind.as_str()) {
            let ok = matches!(s(body, "state"), Some("verified" | "deprecated"))
                && self.e.asset_verified(body)?;
            if !ok {
                return Err(BpaError::new("LOGIC.UNVERIFIED_ASSET", "unverified asset"));
            }
        } else if s(body, "state") == Some("retired") {
            return Err(BpaError::new("LOGIC.UNVERIFIED_ASSET", "retired"));
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn call_impl(
        &mut self,
        core: &mut Core,
        found: &Value,
        oid: &str,
        cls: &str,
        body: Value,
        port: &str,
        params: &Value,
    ) -> Result<Value, BpaError> {
        let implementation = s(found, "impl").unwrap_or_default();
        let (name, fname) = implementation
            .split_once('#')
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .unwrap_or((implementation.to_string(), String::new()));
        let (asset, vh) = self.asset(core, &name)?;
        // STD-ISA-050 (1.0-rc12, finding LV-8): the declared types of the parameters
        let mut param_types = BTreeMap::new();
        if let Some(p) = self.registry(core)?.class(cls)?.ports.get(port) {
            for q in p.decl["params"].as_array().into_iter().flatten() {
                if let Some(n) = s(q, "name") {
                    param_types.insert(
                        n.to_string(),
                        ubos_expr::field_type(q, self.e.registry.value_types()),
                    );
                }
            }
        }
        let impl_class = s(found, "class").map(str::to_string);
        let frame = Frame {
            asset,
            vh: Some(vh),
            fname: Some(fname),
            oid: Some(oid.to_string()),
            this: Some(body),
            cls: Some(cls.to_string()),
            port: Some(port.to_string()),
            // STD-CTX-001 (1.0-rc12, finding LV-12): the port whose logic runs
            origin_port: Some(format!("{}.{port}", impl_class.as_deref().unwrap_or(cls))),
            impl_class,
            params: BTreeMap::new(),
            param_types,
            internal: false,
        };
        program::run_function(core, self, frame, params)
    }

    // ---- commit.* ----

    fn commit_create(
        &mut self,
        core: &mut Core,
        a: &Map<String, Value>,
        d: &Instruction,
    ) -> Result<Value, BpaError> {
        let cls = last_segment(&a["class"]);
        self.permit(core, &d.authorization, &cls, None)?;
        let fields = a
            .get("fields")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        core.per_item(d, fields.len() as u64)?;
        let given = a.get("object_id").filter(|v| !v.is_null());
        if given.is_some() && core.process_kind != "import" {
            return Err(invalid("object_id is given by import processes only"));
        }
        let oid = given
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| core.uuid());
        let slug = s(&Value::Object(a.clone()), "slug")
            .map(str::to_string)
            .unwrap_or_else(|| oid.clone());
        let mut ch =
            json!({"op": "create", "object_id": oid, "class": cls, "slug": slug, "body": fields});
        if let Some(v) = a.get("valid").filter(|v| v.is_object()) {
            ch["valid"] = json!({"from": v.get("from").cloned().unwrap_or(Value::Null)});
        }
        self.state(core)?;
        self.stamp_schema(&mut ch, &cls)?;
        let idx = core.add(ch)?;
        core.pending.insert(
            oid.clone(),
            Pending {
                class: cls.clone(),
                slug: slug.clone(),
                body: fields,
                change: Some(idx),
                update: None,
            },
        );
        // 1.0-rc12 (findings LV-4, DM-8): the URI of the object, for a reference to it
        let uri = format!("ubos://{}/{cls}/{slug}", self.e.store.authority());
        Ok(json!({"object_id": oid, "version": null, "uri": uri}))
    }

    fn base_of(&self, core: &Core, oid: &str, given: Option<&Value>) -> Result<Value, BpaError> {
        if let Some(b) = given.filter(|v| !v.is_null()) {
            return Ok(b.clone());
        }
        core.reads.get(oid).map(|h| json!(h)).ok_or_else(|| {
            BpaError::new(
                "MODEL.DECLARATION_INCOMPLETE",
                "the base is required when the object was not read",
            )
        })
    }

    fn commit_update(
        &mut self,
        core: &mut Core,
        a: &Map<String, Value>,
        d: &Instruction,
        slug: Option<&str>,
    ) -> Result<Value, BpaError> {
        let oid = self.target(core, &a["target"])?;
        let cls = self.class_of(core, &oid)?;
        self.permit(core, &d.authorization, &cls, Some(&oid))?;
        let sets = a
            .get("set")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        core.per_item(d, sets.len() as u64)?;
        self.stage_update(core, &oid, sets, slug, a.get("base"), a.get("timeline"))
    }

    /// Merge field sets into the pending change of an object, or stage an update.
    fn stage_update(
        &mut self,
        core: &mut Core,
        oid: &str,
        sets: Map<String, Value>,
        slug: Option<&str>,
        base: Option<&Value>,
        timeline: Option<&Value>,
    ) -> Result<Value, BpaError> {
        let oid = oid.to_string();
        if let Some(p) = core.pending.get_mut(&oid) {
            p.body
                .extend(sets.iter().map(|(k, v)| (k.clone(), v.clone())));
            let idx = p.change.or(p.update).expect("a pending change");
            if let Some(sl) = slug {
                p.slug = sl.to_string();
                core.uow[idx]["slug"] = json!(sl);
            }
            if let Some(b) = core.uow[idx]["body"].as_object_mut() {
                b.extend(sets);
            }
            return Ok(json!({"version": null}));
        }
        let mut ch = json!({"op": "update", "object_id": oid, "base": self.base_of(core, &oid, base)?, "body": sets});
        if let Some(sl) = slug {
            ch["slug"] = json!(sl);
        }
        if let Some(tl) = timeline.filter(|v| v.is_object()) {
            ch["valid"] = json!({"kind": tl.get("op"), "from": tl.get("from")});
            if let Some(to) = tl.get("to").filter(|v| !v.is_null()) {
                ch["valid"]["to"] = to.clone();
            }
        }
        let (class, old_slug) = {
            let o = self
                .object(core, &oid)?
                .ok_or_else(|| not_found("unknown object"))?;
            (o.class.clone(), o.slug.clone())
        };
        self.stamp_schema(&mut ch, &class)?;
        let idx = core.add(ch)?;
        let mut body = self.head_body(core, &oid)?;
        body.extend(sets);
        core.pending.insert(
            oid,
            Pending {
                class,
                slug: slug.map(str::to_string).unwrap_or(old_slug),
                body,
                change: None,
                update: Some(idx),
            },
        );
        Ok(json!({"version": null}))
    }

    fn commit_end(
        &mut self,
        core: &mut Core,
        a: &Map<String, Value>,
        d: &Instruction,
    ) -> Result<Value, BpaError> {
        let oid = self.target(core, &a["target"])?;
        let cls = self.class_of(core, &oid)?;
        self.permit(core, &d.authorization, &cls, Some(&oid))?;
        let mut ch = json!({"op": "end", "object_id": oid, "base": self.base_of(core, &oid, a.get("base"))?});
        if let Some(f) = a.get("from").filter(|v| !v.is_null()) {
            ch["valid"] = json!({"from": f});
        }
        core.add(ch)?;
        Ok(json!({"version": null}))
    }

    fn commit_append(
        &mut self,
        core: &mut Core,
        a: &Map<String, Value>,
        d: &Instruction,
    ) -> Result<Value, BpaError> {
        let cls = last_segment(&a["class"]);
        self.permit(core, &d.authorization, &cls, None)?;
        let fields = a.get("fields").cloned().unwrap_or(Value::Null);
        core.per_item(d, fields.as_object().map(Map::len).unwrap_or(0) as u64)?;
        let eid = core.uuid();
        let mut ch = json!({"op": "append", "class": cls, "entry_id": eid, "ledger_key": a.get("ledger_key"), "body": fields});
        for k in ["valid_at", "posting_group", "source_refs"] {
            if let Some(v) = a.get(k).filter(|v| !v.is_null()) {
                ch[k] = v.clone();
            }
        }
        core.add(ch)?;
        Ok(json!({"entry_id": eid}))
    }

    fn entry_class(&mut self, core: &mut Core, eid: &Value) -> Result<String, BpaError> {
        let eid = eid.as_str().unwrap_or_default();
        self.state(core)?;
        if let Some(e) = self.view.as_ref().and_then(|v| v.find_entry(eid)) {
            return Ok(e.class.clone());
        }
        let (branch, cseq) = self.coord.clone().expect("coordinate");
        self.repo()
            .entries_in(&branch, cseq, None, Some(eid))?
            .into_iter()
            .next()
            .map(|e| e.class)
            .ok_or_else(|| not_found("unknown entry"))
    }

    fn commit_reverse(
        &mut self,
        core: &mut Core,
        a: &Map<String, Value>,
        d: &Instruction,
    ) -> Result<Value, BpaError> {
        let cls = self.entry_class(core, &a["entry"])?;
        self.permit(core, &d.authorization, &cls, None)?;
        let nid = core.uuid();
        let mut ch = json!({"op": "reverse", "entry_id": a["entry"], "new_entry_id": nid});
        if let Some(v) = a.get("valid_at").filter(|v| !v.is_null()) {
            ch["valid_at"] = v.clone();
        }
        core.add(ch)?;
        Ok(json!({"entry_id": nid}))
    }

    fn commit_adjust(
        &mut self,
        core: &mut Core,
        a: &Map<String, Value>,
        d: &Instruction,
    ) -> Result<Value, BpaError> {
        let corrects = a.get("corrects").and_then(Value::as_array);
        let Some(first) = corrects.filter(|c| c.len() == 1).and_then(|c| c.first()) else {
            return Err(invalid("an adjustment corrects one entry in BPA 1.0-rc1"));
        };
        let cls = self.entry_class(core, first)?;
        self.permit(core, &d.authorization, &cls, None)?;
        let nid = core.uuid();
        let mut ch = json!({"op": "adjust", "entry_id": first, "new_entry_id": nid, "body": a.get("fields")});
        if let Some(v) = a.get("valid_at").filter(|v| !v.is_null()) {
            ch["valid_at"] = v.clone();
        }
        core.add(ch)?;
        Ok(json!({"entry_id": nid}))
    }

    fn link(
        &mut self,
        core: &mut Core,
        a: &Map<String, Value>,
        d: &Instruction,
        on: bool,
    ) -> Result<Value, BpaError> {
        let oid = self.target(core, &a["from"])?;
        let cls = self.class_of(core, &oid)?;
        self.permit(core, &d.authorization, &cls, Some(&oid))?;
        let rel = s(&Value::Object(a.clone()), "relationship")
            .unwrap_or_default()
            .to_string();
        let f = self
            .e
            .registry
            .class(&cls)?
            .fields
            .get(&rel)
            .filter(|f| f.get("relationship").is_some_and(|r| !r.is_null()))
            .cloned()
            .ok_or_else(|| {
                BpaError::new(
                    "MODEL.REFERENCE_INVALID",
                    format!("{rel} is not a relationship of {cls}"),
                )
            })?;
        let tid = self.target(core, &a["to"])?;
        let tcls = self.class_of(core, &tid)?;
        let tslug = self.slug_of(core, &tid)?;
        let uri = relations::uri_of(&self.e.store.authority(), &tcls, &tslug);
        let body = self.head_body(core, &oid)?;
        let cur = body.get(&rel).cloned().unwrap_or(Value::Null);
        let new = if s(&f, "type") == Some("list") {
            let mut vals: Vec<Value> = cur.as_array().cloned().unwrap_or_default();
            if on {
                if !vals.iter().any(|x| x == &json!(uri)) {
                    vals.push(json!(uri));
                }
            } else {
                vals.retain(|x| x != &json!(uri));
            }
            Value::Array(vals)
        } else if on {
            json!(uri)
        } else {
            Value::Null
        };
        if !core.pending.contains_key(&oid) && !core.reads.contains_key(&oid) {
            let head = self
                .object(core, &oid)?
                .map(|o| o.head.clone())
                .unwrap_or_default();
            core.reads.insert(oid.clone(), head);
        }
        let mut args = Map::new();
        args.insert("target".into(), json!(oid));
        args.insert("set".into(), json!({rel: new}));
        let upd = isa::by_name("commit.update").expect("catalogue");
        self.commit_update(core, &args, upd, None)?;
        Ok(json!({"link": null}))
    }

    // ---- read.* ----

    fn read_get(
        &mut self,
        core: &mut Core,
        a: &Map<String, Value>,
        d: &Instruction,
    ) -> Result<Value, BpaError> {
        let t = a["target"].clone();
        let mut out = if t.as_str().is_some_and(|x| x.contains('?')) {
            let r = self.e.resolve(&t)?;
            let vh = s(&r, "version_hash").unwrap_or_default().to_string();
            let cls = s(&self.version(&vh)?, "class")
                .unwrap_or_default()
                .to_string();
            self.permit(core, &d.authorization, &cls, None)?;
            let branch = s(&r, "branch").unwrap_or_default().to_string();
            json!({"object_id": r["object_id"], "class": cls, "version": vh, "fields": r["body"], "valid": r["valid"],
                "resolved_from": {"branch": branch, "commit": r["evaluated_at"][&branch]}})
        } else {
            let oid = self.target(core, &t)?;
            let cls = self.class_of(core, &oid)?;
            self.permit(core, &d.authorization, &cls, Some(&oid))?;
            if let Some(p) = core.pending.get(&oid) {
                // 1.0-rc12 (findings LV-4, DM-8): the staged body of the process
                json!({"object_id": oid, "class": cls, "version": null, "fields": p.body, "valid": null,
                    "resolved_from": {"branch": core.branch, "commit": null},
                    "slug": p.slug, "pending": true})
            } else {
                let seg = self
                    .segment(core, &oid)?
                    .ok_or_else(|| BpaError::new("QRY.NOT_FOUND_AT_TIME", "no segment at asof"))?;
                let head = self
                    .object(core, &oid)?
                    .map(|o| o.head.clone())
                    .unwrap_or_default();
                core.reads.entry(oid.clone()).or_insert(head);
                let trip = json!({"object": oid, "version": seg.version, "asof": core.asof()});
                if !core.triples.contains(&trip) {
                    core.triples.push(trip);
                }
                let v = self.version(&seg.version)?;
                let mut out = json!({"object_id": oid, "class": cls, "version": seg.version, "fields": v["body"],
                    "valid": {"from": seg.from, "to": seg.to},
                    "resolved_from": {"branch": core.branch, "commit": core.pins.get(&core.branch)}});
                if let Some(st) = v.get("state").filter(|x| !x.is_null()) {
                    out["state"] = st.clone();
                }
                out["slug"] = v["slug"].clone();
                out
            }
        };
        if let Some(keep) = a.get("fields").and_then(Value::as_array) {
            let fields: Map<String, Value> = out["fields"]
                .as_object()
                .into_iter()
                .flatten()
                .filter(|(k, _)| keep.iter().any(|x| x.as_str() == Some(k.as_str())))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            out["fields"] = Value::Object(fields);
        }
        let bytes = canonical(&out["fields"])?.len() as u64;
        core.per_item(d, bytes.div_ceil(1024))?;
        // 1.0-rc12 (findings LV-4, DM-8): the slug and the canonical URI of the object read
        if out.get("slug").is_none_or(Value::is_null) {
            let vh = s(&out, "version").unwrap_or_default().to_string();
            out["slug"] = self.version(&vh)?["slug"].clone();
        }
        out["uri"] = json!(format!(
            "ubos://{}/{}/{}",
            self.e.store.authority(),
            s(&out, "class").unwrap_or_default(),
            s(&out, "slug").unwrap_or_default()
        ));
        Ok(out)
    }

    /// STD-ISA-037 (1.0-rc12, finding LV-10): the totals of a ledger key over the entries
    /// of the snapshot of the process that are valid at its `asof`, per amount field. A
    /// decimal field totals to a decimal (`"0"` without entries), a money field to a list
    /// per currency; entries the process appends are not part of its snapshot.
    fn read_balance(
        &mut self,
        core: &mut Core,
        a: &Map<String, Value>,
        d: &Instruction,
    ) -> Result<Value, BpaError> {
        let cls = last_segment(&a["class"]);
        let ledger = self
            .e
            .registry
            .class(&cls)
            .ok()
            .filter(|c| c.kind.as_deref() == Some("ledger"))
            .and_then(|c| c.ledger.clone());
        let Some(ledger) = ledger else {
            return Err(BpaError::new(
                "MODEL.REFERENCE_INVALID",
                "class is a Ledger class",
            ));
        };
        self.permit(core, &d.authorization, &cls, None)?;
        let asof = a
            .get("asof")
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| core.asof());
        self.state(core)?;
        let (branch, cseq) = self.coord.clone().expect("coordinate");
        let mut input = json!({"class": cls, "ledger_key": a["ledger_key"],
            "branch": branch, "time": cseq, "asof": asof});
        let r = self.e.ledger_totals(&input)?;
        // the read set of a serializable process (STD-TXN-022, finding LV-23)
        input.as_object_mut().map(|m| m.remove("time"));
        self.ranges.push(RangeRead {
            kind: "balance",
            input,
            origin: None,
            seen: json!({"totals": r["totals"], "entries": r["entries"]}),
        });
        let n = r["entries"].as_u64().unwrap_or_default();
        core.per_item(d, n)?;
        let c = self.e.registry.class(&cls)?;
        let mut totals = Map::new();
        for f in ledger["amounts"].as_array().into_iter().flatten() {
            let Some(f) = f.as_str() else { continue };
            let money = c
                .fields
                .get(f)
                .is_some_and(|x| s(x, "type") == Some("money"));
            let v = r["totals"].get(f).cloned().unwrap_or(Value::Null);
            let empty = v.is_null() || v.as_array().is_some_and(Vec::is_empty);
            totals.insert(f.to_string(), if empty && !money { json!("0") } else { v });
        }
        Ok(json!({"totals": totals, "entries": n, "asof": asof}))
    }

    fn read_history(
        &mut self,
        core: &mut Core,
        a: &Map<String, Value>,
        d: &Instruction,
    ) -> Result<Value, BpaError> {
        let oid = self.target(core, &a["target"])?;
        let cls = self.class_of(core, &oid)?;
        self.permit(core, &d.authorization, &cls, Some(&oid))?;
        let h = self
            .e
            .history(&json!({"branch": core.branch, "object_id": oid,
            "from": a.get("from_time"), "to": a.get("to_time")}))?;
        let commits: Vec<Value> = h["commits"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|c| json!({"cseq": c["cseq"], "tx_time": c["tx_time"], "ops": c["ops"]}))
            .collect();
        core.per_item(d, commits.len() as u64)?;
        Ok(json!({"commits": commits}))
    }

    fn read_timeline(
        &mut self,
        core: &mut Core,
        a: &Map<String, Value>,
        d: &Instruction,
    ) -> Result<Value, BpaError> {
        let oid = self.target(core, &a["target"])?;
        let cls = self.class_of(core, &oid)?;
        self.permit(core, &d.authorization, &cls, Some(&oid))?;
        let first = self
            .object(core, &oid)?
            .and_then(|o| o.timeline.iter().map(|x| x.from.clone()).min());
        let lo = a
            .get("valid_from")
            .filter(|v| !v.is_null())
            .cloned()
            .or(first.map(Value::String));
        let segs: Vec<Value> = match lo {
            Some(lo) => self
                .e
                .read_range(&json!({"branch": core.branch, "object_id": oid, "from": lo,
                "to": a.get("valid_to"), "evaluated_at": core.pins}))?["segments"]
                .as_array()
                .cloned()
                .unwrap_or_default(),
            None => Vec::new(),
        };
        core.per_item(d, segs.len() as u64)?;
        Ok(
            json!({"segments": segs.iter().map(|x| json!({"from": x["valid"]["from"], "to": x["valid"]["to"], "fields": x["body"]})).collect::<Vec<_>>()}),
        )
    }

    fn read_diff(
        &mut self,
        core: &mut Core,
        a: &Map<String, Value>,
        d: &Instruction,
    ) -> Result<Value, BpaError> {
        let oid = self.target(core, &a["scope"])?;
        let cls = self.class_of(core, &oid)?;
        self.permit(core, &d.authorization, &cls, Some(&oid))?;
        let coord = |v: &Value| -> Value {
            let mut c = v.clone();
            if c.get("branch").is_none() {
                c["branch"] = json!(core.branch);
            }
            if let Some(t) = c
                .get("time")
                .and_then(Value::as_str)
                .and_then(|t| t.parse::<u64>().ok())
            {
                c["time"] = json!(t);
            }
            c
        };
        let (ca, cb) = (coord(&a["a"]), coord(&a["b"]));
        let entries: Vec<Value> = self
            .repo()
            .diff(&ca, &cb)?
            .as_array()
            .into_iter()
            .flatten()
            .filter(|e| e["object_id"] == json!(oid))
            .map(|e| {
                let mut e = e.clone();
                e.as_object_mut().map(|m| m.remove("versions"));
                e
            })
            .collect();
        core.per_item(d, entries.len() as u64)?;
        Ok(json!({"entries": entries}))
    }

    fn read_effective(
        &mut self,
        core: &mut Core,
        a: &Map<String, Value>,
        d: &Instruction,
    ) -> Result<Value, BpaError> {
        let cls = last_segment(&a["target"]);
        self.permit(core, &d.authorization, &cls, None)?;
        match s(&Value::Object(a.clone()), "what") {
            Some("class") => {
                let mut i = json!({"branch": core.branch, "class": cls});
                if !core.pins.is_empty() {
                    i["evaluated_at"] = json!(core.pins);
                }
                self.e.other("class_at", &i)
            }
            Some("descriptor") => {
                let branch = core.branch.clone();
                self.e.bpu_descriptor(&branch, &cls)
            }
            Some("declarations") => {
                // since 1.0-rc2 (DEC-067): the effective sheet declarations of an object
                let oid = self.target(core, &a["target"])?;
                let mut i = json!({"branch": core.branch, "object_id": oid, "ctx": self.decision_ctx(core)?});
                if !core.pins.is_empty() {
                    i["evaluated_at"] = json!(core.pins);
                }
                let r = self.e.cascade(&i)?;
                Ok(json!({"properties": r["properties"], "bindings": r["bindings"]}))
            }
            _ => Err(BpaError::new(
                "MODEL.INVALID_VALUE",
                "what is class, declarations or descriptor",
            )),
        }
    }

    /// The principal context a workflow instance keeps of the process that started it
    /// ([`Engine::wf_started_by`]): the kind and the role of its context, and the roles
    /// the host states of the principal beside that role (DEC-140 item 3).
    pub(crate) fn started_by(core: &Core) -> Value {
        let mut who = Map::new();
        for k in ["principal_kind", "role"] {
            if let Some(v) = s(&core.context, k) {
                who.insert(k.to_string(), json!(v));
            }
        }
        if !core.roles.is_empty() {
            who.insert("roles".into(), json!(core.roles));
        }
        Value::Object(who)
    }

    /// The context the decisions and the cascade see (STD-LGS-020, -031; DEC-067).
    fn decision_ctx(&mut self, core: &Core) -> Result<Value, BpaError> {
        let c = &core.context;
        let mut out = json!({
            "principal_kind": c["principal_kind"], "channel": c["channel"], "vae": c["vae"],
            "branch_kind": self.e.branch_meta(&core.branch)?.kind,
            // 1.0-rc12 (finding LV-5): the principal of the process
            "principal": c["principal"],
        });
        if let Some(r) = c.get("role").filter(|v| !v.is_null()) {
            out["role"] = r.clone();
        }
        Ok(out)
    }

    /// STD-LGS-041 (1.0-rc12, finding LV-5): the approvers a requirement derives from its
    /// object — the L1 expression `approvers` over `this`, the object as the process read
    /// it, whose value is a principal or a list of principals. They are evaluated once,
    /// when the change is requested, and added to the named principals of the
    /// requirement; a requirement whose expression names nobody refuses the request
    /// (`RULE.DECISION_REQUIRES`, `approval: no_approver`). The evaluation is not metered.
    pub(crate) fn fix_approvers(
        &mut self,
        core: &mut Core,
        required: &mut [crate::pending::Required],
    ) -> Result<(), BpaError> {
        for (oid, port, r) in required.iter_mut() {
            let Some(spec) = r["explanations"]
                .as_array_mut()
                .into_iter()
                .flatten()
                .find(|e| s(e, "name") == Some("approvals") && e["value"].is_object())
                .map(|e| &mut e["value"])
            else {
                continue;
            };
            let Some(expr) = s(spec, "approvers")
                .filter(|x| !x.is_empty())
                .map(str::to_string)
            else {
                continue;
            };
            let found = match self.object(core, oid)? {
                Some(o) => Some((o.class.clone(), self.version(&o.head)?["body"].clone())),
                None => None,
            };
            let value = match found {
                None => Value::Null,
                Some((class, body)) => {
                    let units = core.units;
                    core.frames.push(Frame {
                        asset: json!({}),
                        this: Some(body),
                        cls: Some(class),
                        ..Frame::default()
                    });
                    let v = program::eval(core, self, &json!(expr), &BTreeMap::new());
                    core.frames.pop();
                    core.units = units;
                    match v {
                        Ok(v) => ubos_expr::to_json(&v)?,
                        Err(e)
                            if matches!(
                                e.code,
                                "LOGIC.TYPE_ERROR" | "LOGIC.NULL_ACCESS" | "LOGIC.UNKNOWN_FIELD"
                            ) =>
                        {
                            Value::Null
                        }
                        Err(e) => return Err(e),
                    }
                }
            };
            let named: Vec<Value> = match value {
                Value::Array(a) => a,
                v => vec![v],
            };
            if named.is_empty()
                || named
                    .iter()
                    .any(|x| x.as_str().is_none_or(|t| t.is_empty()))
            {
                return Err(BpaError::with_details(
                    "RULE.DECISION_REQUIRES",
                    json!({"approval": "no_approver", "object_id": oid, "port": port}),
                ));
            }
            let mut principals: Vec<Value> =
                spec["principals"].as_array().cloned().unwrap_or_default();
            for x in named {
                if !principals.contains(&x) {
                    principals.push(x);
                }
            }
            spec["principals"] = Value::Array(principals);
        }
        Ok(())
    }

    /// STD-ISA-054: the validation preview of proposed changes or of the unit of work on a
    /// target (FR-RULE-035).
    fn run_validate(
        &mut self,
        core: &mut Core,
        a: &Map<String, Value>,
        _d: &Instruction,
    ) -> Result<Value, BpaError> {
        let changes: Vec<Value> = if let Some(c) = a.get("changes").filter(|v| !v.is_null()) {
            c.as_array().cloned().unwrap_or_default()
        } else {
            let Some(t) = a.get("target").filter(|v| !v.is_null()) else {
                return Err(BpaError::new(
                    "MODEL.DECLARATION_INCOMPLETE",
                    "run.validate takes changes or a target",
                ));
            };
            let oid = self.target(core, t)?;
            core.uow
                .iter()
                .filter(|c| s(c, "object_id") == Some(&oid))
                .map(|c| {
                    let mut c = c.clone();
                    c.as_object_mut().map(|m| m.remove("derivation"));
                    c
                })
                .collect()
        };
        for c in &changes {
            if let Some(oid) = s(c, "object_id") {
                let cls = self.class_of(core, oid)?;
                self.permit(core, "read", &cls, Some(oid))?;
            }
        }
        let process = json!({
            "channel": core.context["channel"], "principal_kind": core.context["principal_kind"],
        });
        self.e
            .validate(&json!({"branch": core.branch, "changes": changes, "process": process}))
    }

    /// STD-ISA-035: explanations of a cascade, a validation outcome or a decision.
    /// STD-ISA-080: a criteria query at the process snapshot (since 1.0-rc2; step 13a).
    fn search_query(
        &mut self,
        core: &mut Core,
        a: &Map<String, Value>,
        d: &Instruction,
    ) -> Result<Value, BpaError> {
        let q = match a.get("query") {
            Some(Value::String(t)) => json!({"text": t}),
            Some(v @ Value::Object(_)) => v.clone(),
            _ => {
                return Err(BpaError::new(
                    "QRY.INVALID_QUERY",
                    "query is a DAT-Query or its text",
                ));
            }
        };
        if a.get("coordinates").is_some_and(|c| !c.is_null()) {
            return Err(BpaError::new(
                "LOGIC.NOT_AVAILABLE",
                "explicit coordinates come with PH-2",
            ));
        }
        self.state(core)?;
        // `limit` and `cursor` are members of the query object (DAT-Query): the ABI 1.0
        // catalogue stays as released
        let mut input = q;
        input["branch"] = json!(core.branch);
        input["commit"] = json!(core.pins.get(&core.branch));
        input["profile"] = json!(core.profile);
        // row filters (DSN-DVM-820): the principal of the process
        for k in [
            "principal",
            "principal_kind",
            "role",
            "auth_level",
            "channel",
        ] {
            if let Some(v) = core.context.get(k).filter(|v| v.is_string()) {
                input[k] = v.clone();
            }
        }
        if !core.roles.is_empty() {
            input["roles"] = json!(core.roles);
        }
        let from = input
            .get("from")
            .and_then(Value::as_str)
            .map(str::to_string)
            .or_else(|| {
                input
                    .get("text")
                    .and_then(|t| ubos_query::parse_query(t).ok())
                    .and_then(|p| p.get("from").and_then(Value::as_str).map(str::to_string))
            })
            .unwrap_or_default();
        self.permit(core, &d.authorization, &from, None)?;
        // the rows are filtered with the origin of the instruction (PH-3 step 3)
        let origin = Self::origin_of(core);
        self.e.authz.origin = origin.clone();
        let r = self.e.query(&input);
        self.e.authz.origin = None;
        let r = r?;
        let items = r["objects"].clone();
        // the read set of a serializable process (STD-TXN-022, finding LV-23): a page
        // read through a cursor stays at the commit of its cursor and is not repeated
        if input.get("cursor").is_none_or(Value::is_null) {
            let mut again = input.clone();
            again.as_object_mut().map(|m| m.remove("commit"));
            self.ranges.push(RangeRead {
                kind: "query",
                input: again,
                origin,
                seen: items.clone(),
            });
        }
        core.per_item(d, items.as_array().map_or(0, Vec::len) as u64)?;
        let mut out = json!({"items": items, "evaluated_at": r["evaluated_at"]});
        if let Some(c) = r.get("cursor").filter(|c| !c.is_null()) {
            out["cursor"] = c.clone();
        }
        Ok(out)
    }

    fn read_explain(
        &mut self,
        core: &mut Core,
        a: &Map<String, Value>,
        d: &Instruction,
    ) -> Result<Value, BpaError> {
        let oid = self.target(core, &a["target"])?;
        let cls = self.class_of(core, &oid)?;
        self.permit(core, &d.authorization, &cls, Some(&oid))?;
        match s(&Value::Object(a.clone()), "kind") {
            Some("cascade") => {
                let Some(property) = a.get("property").and_then(Value::as_str) else {
                    return Err(BpaError::new(
                        "MODEL.DECLARATION_INCOMPLETE",
                        "a cascade explanation names the property",
                    ));
                };
                let mut i = json!({"branch": core.branch, "object_id": oid, "property": property,
                    "ctx": self.decision_ctx(core)?});
                if !core.pins.is_empty() {
                    i["evaluated_at"] = json!(core.pins);
                }
                let mut r = self.e.explain_cascade(&i)?;
                r.as_object_mut().map(|m| m.remove("evaluated_at"));
                Ok(r)
            }
            Some("validation") => {
                let mut b = Map::new();
                b.insert("target".into(), a["target"].clone());
                self.run_validate(core, &b, d)
            }
            Some("decision") => {
                let Some(port) = a.get("property").and_then(Value::as_str) else {
                    return Err(BpaError::new(
                        "MODEL.DECLARATION_INCOMPLETE",
                        "a decision explanation names the port",
                    ));
                };
                self.object(core, &oid)?;
                let st = self.state(core)?.clone();
                let lazy = self.lazy();
                let dctx = self.decision_ctx(core)?;
                let branch = core.branch.clone();
                self.e.decide_in(
                    &st,
                    &branch,
                    &oid,
                    port,
                    &json!({}),
                    dctx.as_object().expect("context"),
                    lazy,
                )
            }
            _ => Err(BpaError::new(
                "LOGIC.NOT_AVAILABLE",
                "lineage explanations come with PH-2",
            )),
        }
    }

    // ---- run.* and emit.* ----

    /// The admission of a port call that comes from outside (DSN-DVM-804, DSN-NOD-012;
    /// DEC-133, finding SEC-2950-1): before `run.port` looks at the lifecycle, a caller
    /// that holds neither the permission of the port nor `read` on the target is answered
    /// as for an object that does not exist, so the refusal tells neither that the object
    /// exists nor its state. A caller that can read the object, or holds the permission,
    /// is passed to the instruction, whose order is the one of STD-ISA-050: availability,
    /// then the permission. A port the class does not have is asked for as a read.
    fn admit_port(&mut self, core: &mut Core, a: &Map<String, Value>) -> Result<(), BpaError> {
        let oid = self.target(core, &a["target"])?;
        let cls = self.class_of(core, &oid)?;
        let port = a.get("port").and_then(Value::as_str).unwrap_or_default();
        let reg = self.registry(core)?;
        let action = match reg.class(&cls)?.ports.get(port) {
            Some(p) => s(&p.decl, "permission").unwrap_or("none").to_string(),
            None => "read".to_string(),
        };
        match self.permit(core, &action, &cls, Some(&oid)) {
            // word for word the answer of a target that names no object
            Err(e) if e.code == "IAM.NOT_FOUND" => Err(missing_target(&a["target"])),
            _ => Ok(()),
        }
    }

    fn run_port(&mut self, core: &mut Core, a: &Map<String, Value>) -> Result<Value, BpaError> {
        let oid = self.target(core, &a["target"])?;
        let cls = self.class_of(core, &oid)?;
        let port = s(&Value::Object(a.clone()), "port")
            .unwrap_or_default()
            .to_string();
        let reg = self.registry(core)?;
        let Some(p) = reg.class(&cls)?.ports.get(&port) else {
            return Err(BpaError::new(
                "MODEL.PORT_NOT_IMPLEMENTED",
                format!("no port {port}"),
            ));
        };
        let decl = p.decl.clone();
        // STD-ISA-050 (1.0-rc3): the port is available in the object's lifecycle state
        let state = self.object_state(core, &oid)?;
        let lc = self.lifecycle_of(core, &cls)?;
        if !ubos_flow::available(&decl, lc.as_ref().map(|l| &l.2), state.as_deref()) {
            return Err(BpaError::with_details(
                "FLOW.PORT_UNAVAILABLE",
                json!({"port": port, "state": state}),
            ));
        }
        let permission = s(&decl, "permission").unwrap_or("none").to_string();
        self.permit(core, &permission, &cls, Some(&oid))?;
        if !core.pending.contains_key(&oid) {
            // STD-LGS-031: the decisions of a command port run before it (DSN-DVM-720) and
            // their result is journaled (DSN-DVM-721)
            let params = a.get("params").cloned().unwrap_or_else(|| json!({}));
            self.object(core, &oid)?;
            let st = self.state(core)?.clone();
            let lazy = self.lazy();
            let dctx = self.decision_ctx(core)?;
            let branch = core.branch.clone();
            let args = json!({"target": oid, "port": port, "params": params});
            let r = ubos_runtime::program::journaled(core, "decision", &args, |_| {
                self.e.decide_in(
                    &st,
                    &branch,
                    &oid,
                    &port,
                    &params,
                    dctx.as_object().expect("context"),
                    lazy.clone(),
                )
            })?;
            match s(&r, "outcome") {
                Some("deny") => return Err(BpaError::with_details("RULE.DECISION_DENIED", r)),
                Some("require") => match self.deferring.as_mut() {
                    // STD-TXN-060: with `defer` the port runs and its changes are stored
                    // as a pending change instead of being committed
                    Some(d) => d.push((oid.clone(), port.clone(), r)),
                    None => return Err(BpaError::with_details("RULE.DECISION_REQUIRES", r)),
                },
                _ => {}
            }
        }
        let found = reg.dispatch(&cls, &port, None)?;
        let body = Value::Object(self.head_body(core, &oid)?);
        let params = a.get("params").cloned().unwrap_or_else(|| json!({}));
        // STD-ISA-050 (1.0-rc3): the port's guards, L1 booleans over this, params and ctx
        let dctx = self.decision_ctx(core)?;
        let dctx = dctx.as_object().cloned().unwrap_or_default();
        let stored = self.stored_reference(core, &decl.to_string())?;
        let deciding = self.deciding(core, &decl.to_string(), &dctx, &stored)?;
        let failed = scoped_deciding(&deciding, &stored, || {
            ubos_flow::failed_port_guards(&reg, &cls, &decl, &body, &params, &dctx)
        });
        self.note_reference(core);
        self.note_decided(&deciding);
        let failed = failed?;
        if !failed.is_empty() {
            let failed: Vec<Value> = failed.iter().map(|(_, g)| json!({"guard": g})).collect();
            return Err(BpaError::with_details(
                "FLOW.GUARD_FAILED",
                json!({"port": port, "failed": failed}),
            ));
        }
        let n = decl
            .get("guards")
            .and_then(Value::as_array)
            .map_or(0, Vec::len);
        for i in 0..n {
            self.flow.passed(&format!("{port}/{i}"));
        }
        self.call_impl(core, &found, &oid, &cls, body, &port, &params)
    }

    fn run_super(&mut self, core: &mut Core) -> Result<Value, BpaError> {
        let f = core.frame().clone();
        let Some(port) = f.port.clone() else {
            return Err(BpaError::new(
                "MODEL.PORT_NOT_IMPLEMENTED",
                "run.super outside a port",
            ));
        };
        let cls = f.cls.clone().unwrap_or_default();
        let reg = self.registry(core)?;
        let found = reg.dispatch(&cls, &port, f.impl_class.as_deref())?;
        let mut params = Map::new();
        for (k, v) in &f.params {
            params.insert(k.clone(), ubos_expr::to_json(v)?);
        }
        self.call_impl(
            core,
            &found,
            f.oid.as_deref().unwrap_or_default(),
            &cls,
            f.this.clone().unwrap_or(Value::Null),
            &port,
            &Value::Object(params),
        )
    }

    fn run_logic(
        &mut self,
        core: &mut Core,
        a: &Map<String, Value>,
        d: &Instruction,
    ) -> Result<Value, BpaError> {
        let f = core.frame().clone();
        let name = s(&Value::Object(a.clone()), "asset")
            .unwrap_or_default()
            .to_string();
        let pin = f.asset["imports"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|x| s(x, "name") == Some(name.as_str()))
            .map(|x| x.get("version").cloned().unwrap_or(Value::Null));
        let Some(vh) = pin else {
            return Err(BpaError::new(
                "LOGIC.FORBIDDEN_CAPABILITY",
                "the asset is not among the imports",
            ));
        };
        let vh = vh.as_str().unwrap_or_default().to_string();
        let v = self.version(&vh).ok();
        let Some(v) = v.filter(|v| s(&v["body"], "name") == Some(name.as_str())) else {
            return Err(BpaError::new(
                "MODEL.REFERENCE_INVALID",
                format!("the pinned version of {name} is unknown"),
            ));
        };
        let asset_class = s(&v, "class").unwrap_or_default().to_string();
        self.permit(core, &d.authorization, &asset_class, None)?;
        self.check_asset(core, &v["body"])?;
        if !core.logic.contains(&vh) {
            core.logic.push(vh.clone());
        }
        let frame = Frame {
            asset: v["body"].clone(),
            vh: Some(vh),
            fname: s(&Value::Object(a.clone()), "function").map(str::to_string),
            ..Frame::default()
        };
        let args = a.get("args").cloned().unwrap_or_else(|| json!([]));
        program::run_function(core, self, frame, &args)
    }

    /// STD-ISA-053 (1.0-rc8): evaluate a decision table in its version valid at the `asof`
    /// of the process (or `asof`), on the pinned snapshot; the result is the outputs, and
    /// the version goes to the `tables` of the rule binding of the commit.
    fn run_decision(
        &mut self,
        core: &mut Core,
        a: &Map<String, Value>,
        d: &Instruction,
    ) -> Result<Value, BpaError> {
        let unknown = || not_found("unknown decision table");
        let table = a.get("table").cloned().unwrap_or(Value::Null);
        let oid = self.target_id(core, &table, true)?.ok_or_else(unknown)?;
        let o = self
            .object(core, &oid)?
            .filter(|o| crate::tables::is_table_class(&self.e.registry, &o.class))
            .ok_or_else(unknown)?;
        self.permit(core, &d.authorization, &o.class, Some(&oid))?;
        let asof = a
            .get("asof")
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| core.asof());
        // FR-RULE-061…063 (PH-2 step 5b): an attached table is evaluated through the
        // attachment in force at `asof` for the context of the process
        let attached = crate::attachments::of_state(self.state(core)?);
        let dctx = if attached.is_empty() {
            Map::new()
        } else {
            self.decision_ctx(core)?
                .as_object()
                .cloned()
                .unwrap_or_default()
        };
        let choice = crate::attachments::table_choice(
            &mut self.repo(),
            None,
            &attached,
            &oid,
            &o,
            &asof,
            &dctx,
        )?;
        let compiled = self.e.compiled_table(&choice.version)?;
        core.per_item(d, compiled.rows.len() as u64)?;
        self.flow.evaluated(&choice.version);
        if let Some(a) = &choice.attachment {
            self.flow.evaluated(&crate::attachments::mark(a));
        }
        let decision = compiled.evaluate(a.get("inputs").unwrap_or(&Value::Null))?;
        // rule coverage (FR-RULE-083): the rows that decided
        if let Some(h) = self.e.rules.hits.as_mut() {
            h.rows
                .extend(decision.rows.iter().map(|r| (choice.version.clone(), *r)));
            h.attachments.extend(choice.attachment.iter().cloned());
        }
        Ok(decision.outputs)
    }

    fn run_async(&mut self, core: &mut Core, a: &Map<String, Value>) -> Result<Value, BpaError> {
        let job = core.uuid();
        let oid = self.target(core, a.get("target").unwrap_or(&Value::Null))?;
        core.effects.push(json!({"type": "Job", "object_id": oid,
            "payload": {"job_id": job, "port": a.get("port"), "params": a.get("params").cloned().unwrap_or_else(|| json!({})),
                "not_before": a.get("not_before"), "parent_process": core.process_id}}));
        Ok(json!({"job_id": job}))
    }

    /// STD-ISA-056 (1.0-rc12, finding LV-6): start a workflow instance in the commit of
    /// the process. The instance is a change of the unit of work, so a process that fails
    /// leaves none; it is advanced when the commit has been made.
    fn run_workflow(
        &mut self,
        core: &mut Core,
        a: &Map<String, Value>,
        d: &Instruction,
    ) -> Result<Value, BpaError> {
        use crate::workflows::{DEFINITION_CLASS, INSTANCE_CLASS};
        let branch = core.branch.clone();
        let (doid, o) = self
            .e
            .wf_ref(&branch, a.get("definition"), DEFINITION_CLASS)?;
        self.permit(core, &d.authorization, DEFINITION_CLASS, None)?;
        let iid = match a.get("instance_id").and_then(Value::as_str) {
            Some(x) if !x.is_empty() => x.to_string(),
            _ => core.uuid(),
        };
        let variables = match a.get("variables") {
            Some(v) if !v.is_null() => v.clone(),
            _ => json!({}),
        };
        let initiator = s(&core.context, "principal").map(str::to_string);
        let body = self.e.wf_new(&doid, &o.head, &variables, initiator, None)?;
        core.add(
            json!({"op": "create", "object_id": iid, "class": INSTANCE_CLASS,
            "slug": format!("wf-{iid}"), "body": body,
            crate::stateful::SYSTEM_MARK: true}),
        )?;
        core.starts.push(iid.clone());
        Ok(json!({"instance_id": iid, "definition_version": o.head}))
    }

    fn emit_event(
        &mut self,
        core: &mut Core,
        a: &Map<String, Value>,
        d: &Instruction,
    ) -> Result<Value, BpaError> {
        let oid = self.target(core, &a["subject"])?;
        let cls = self.class_of(core, &oid)?;
        self.permit(core, &d.authorization, &cls, Some(&oid))?;
        let lin = self.e.registry.class(&cls)?.linearization.clone();
        let mut declared = Vec::new();
        for c in &lin {
            for e in self.e.registry.decl(c)?["events"]
                .as_array()
                .into_iter()
                .flatten()
            {
                declared.push(s(e, "name").unwrap_or_default().to_string());
            }
        }
        let t = s(&Value::Object(a.clone()), "type")
            .unwrap_or_default()
            .to_string();
        if !declared.contains(&t) {
            return Err(BpaError::new("EVT.UNKNOWN_EVENT_TYPE", t));
        }
        core.effects.push(json!({"type": t, "object_id": oid, "payload": a.get("payload").cloned().unwrap_or_else(|| json!({}))}));
        let before = self
            .e
            .store
            .process_rec(&core.process_id)?
            .and_then(|r| r["effects"].as_u64())
            .unwrap_or_default();
        Ok(
            json!({"event_id": format!("{}/{}", core.process_id, before + core.effects.len() as u64)}),
        )
    }
}

impl Host for EngineHost<'_> {
    fn instruction(
        &mut self,
        core: &mut Core,
        d: &Instruction,
        a: &Map<String, Value>,
    ) -> Result<Value, BpaError> {
        match d.name.as_str() {
            "commit.create" => self.commit_create(core, a, d),
            "commit.update" => self.commit_update(core, a, d, None),
            "commit.end" => self.commit_end(core, a, d),
            "commit.move" => {
                let mut b = Map::new();
                b.insert("target".into(), a["target"].clone());
                b.insert("set".into(), json!({}));
                if let Some(x) = a.get("base") {
                    b.insert("base".into(), x.clone());
                }
                let slug = s(&Value::Object(a.clone()), "slug").map(str::to_string);
                self.commit_update(core, &b, d, slug.as_deref())
            }
            "commit.append" => self.commit_append(core, a, d),
            "commit.reverse" => self.commit_reverse(core, a, d),
            "commit.adjust" => self.commit_adjust(core, a, d),
            "commit.link" => self.link(core, a, d, true),
            "commit.unlink" => self.link(core, a, d, false),
            "commit.transition" => self.commit_transition(core, a, d),
            "read.get" => self.read_get(core, a, d),
            "read.balance" => self.read_balance(core, a, d),
            "read.actions" => self.read_actions(core, a, d),
            "read.history" => self.read_history(core, a, d),
            "read.timeline" => self.read_timeline(core, a, d),
            "read.diff" => self.read_diff(core, a, d),
            "read.effective" => self.read_effective(core, a, d),
            "read.explain" => self.read_explain(core, a, d),
            "search.query" => self.search_query(core, a, d),
            "run.validate" => self.run_validate(core, a, d),
            "run.port" => self.run_port(core, a),
            "run.super" => self.run_super(core),
            "run.logic" => self.run_logic(core, a, d),
            "run.decision" => self.run_decision(core, a, d),
            "run.async" => self.run_async(core, a),
            "run.workflow" => self.run_workflow(core, a, d),
            "emit.event" => self.emit_event(core, a, d),
            "call.connector" | "ask.model" => self.host_call(core, d, a),
            other => Err(BpaError::new(
                "LOGIC.NOT_AVAILABLE",
                format!("{other} is not available in BPA 1.0-rc1"),
            )),
        }
    }

    fn implements(&self, name: &str) -> bool {
        // connectors are objects of the VAE (STD-ISA-090); the model needs a host
        name == "call.connector" || (self.e.services.is_some() && name == "ask.model")
    }

    fn typed_ref(&mut self, core: &mut Core, uri: &str) -> Result<Option<Val>, BpaError> {
        let Some(oid) = self.target_id(core, &json!(uri), true)? else {
            return Ok(None);
        };
        let (body, cls) = if let Some(p) = core.pending.get(&oid) {
            (Value::Object(p.body.clone()), p.class.clone())
        } else {
            let Some(seg) = self.segment(core, &oid)? else {
                return Ok(None);
            };
            let cls = self.class_of(core, &oid)?;
            (self.version(&seg.version)?["body"].clone(), cls)
        };
        Ok(Some(from_json(&self.class_type(&cls)?, &body)))
    }

    fn class_type(&mut self, class: &str) -> Result<Ty, BpaError> {
        ubos_expr::class_type(&self.e.registry, class)
    }

    fn reference(
        &mut self,
        core: &mut Core,
    ) -> Result<Option<std::rc::Rc<dyn ubos_expr::ReferenceData>>, BpaError> {
        Ok(self
            .stored_reference(core, "convert")?
            .map(|d| d as std::rc::Rc<dyn ubos_expr::ReferenceData>))
    }

    fn reference_used(&mut self, core: &mut Core) -> Result<(), BpaError> {
        self.note_reference(core);
        Ok(())
    }
}

impl EngineHost<'_> {
    /// `call.connector` and `ask.model` through the host services (CTR-002), journaled
    /// before use (STD-CTX-011): a replay serves the recorded result and never calls the
    /// host (SCN-011 A1).
    fn host_call(
        &mut self,
        core: &mut Core,
        d: &Instruction,
        a: &Map<String, Value>,
    ) -> Result<Value, BpaError> {
        let args = Value::Object(a.clone());
        // STD-ISA-090 (PH-2 step 6b): a connector named by URI or object identifier is an
        // object of the class `Connector`; a bare name is a connector the host registered
        // (DSN-NOD-301)
        if d.name == "call.connector"
            && a.get("connector")
                .and_then(Value::as_str)
                .is_some_and(|c| c.starts_with("ubos://") || names::matches("uuid", c))
        {
            return self.call_connector(core, d, a);
        }
        if core.recorded.is_some() {
            // FR-DEV-042: a simulation serves the recorded response and calls no host
            return program::journaled(core, &d.name, &args, |c| {
                c.take_recorded(&d.name, &args).unwrap_or(Ok(Value::Null))
            });
        }
        if d.name == "call.connector" && crate::replay::suppresses(core) {
            // FR-EVT-073 (PH-2 step 6e): a replayed delivery calls no connector
            return program::journaled(core, &d.name, &args, |_| Ok(crate::replay::suppressed()));
        }
        let Some(sv) = self.e.services.clone() else {
            return Err(BpaError::new(
                "LOGIC.NOT_AVAILABLE",
                format!("{} needs a host", d.name),
            ));
        };
        program::journaled(core, &d.name, &args, |_| {
            if d.name == "ask.model" {
                return sv.models.ask(&args);
            }
            let text = |k: &str| a.get(k).and_then(Value::as_str).unwrap_or_default();
            sv.connectors.call(
                text("connector"),
                text("operation"),
                a.get("request").unwrap_or(&Value::Null),
            )
        })
    }
}

impl EngineHost<'_> {
    /// `call.connector` on a connector object (STD-ISA-090 since 1.0-rc8): the checks of a
    /// call in the order of the clause, then an effect `connector.call` (`when:
    /// after_commit`) or the exchange itself (`when: now`), journaled and recorded for
    /// compensation before it is made (STD-TXN-051, DSN-DVM-536).
    fn call_connector(
        &mut self,
        core: &mut Core,
        d: &Instruction,
        a: &Map<String, Value>,
    ) -> Result<Value, BpaError> {
        use crate::integration::{
            CALL_EFFECT, CONNECTOR, classified, conforms, is_connector_class,
        };
        let unknown = || not_found("unknown Connector");
        let args = Value::Object(a.clone());
        let reference = a.get("connector").cloned().unwrap_or(Value::Null);
        let oid = self
            .target_id(core, &reference, true)?
            .ok_or_else(unknown)?;
        let o = self
            .object(core, &oid)?
            .filter(|o| is_connector_class(&self.e.registry, &o.class))
            .ok_or_else(unknown)?;
        let v = self.version(&o.head)?;
        if v["tombstone"] == json!(true) {
            return Err(unknown());
        }
        let c = &v["body"];
        let uri = format!("ubos://{}/{CONNECTOR}/{}", self.e.store.authority(), o.slug);
        // FR-LOGIC-102: the asset names the connector among its capabilities
        let listed = core.frames.last().is_some_and(|f| {
            f.asset["capabilities"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|x| x.as_str() == Some(format!("connector:{uri}").as_str()))
        });
        if !listed {
            return Err(BpaError::new(
                "LOGIC.FORBIDDEN_CAPABILITY",
                "the asset does not list the connector",
            ));
        }
        self.permit(core, &d.authorization, CONNECTOR, Some(&oid))?;
        let operation = s(&args, "operation").unwrap_or_default().to_string();
        let op = c["operations"]
            .get(&operation)
            .filter(|x| x.is_object())
            .ok_or_else(|| invalid(&format!("unknown operation {operation}")))?;
        let when = s(&args, "when").unwrap_or_default();
        if !matches!(when, "now" | "after_commit") {
            return Err(invalid("when is now or after_commit"));
        }
        let request = a.get("request").cloned().unwrap_or(Value::Null);
        conforms(&op["request"], &request, "the request")?;
        let denied = classified(c, &op["request"], &request);
        if !denied.is_empty() {
            return Err(BpaError::with_details(
                "LOGIC.CLASSIFICATION_EGRESS_DENIED",
                json!({"fields": denied}),
            ));
        }
        let host_name = s(&c["endpoint"], "host").unwrap_or_default();
        let allowed = self
            .e
            .store
            .meta("egress")?
            .and_then(|l| l.as_array().cloned())
            .unwrap_or_default();
        if !allowed.iter().any(|h| h.as_str() == Some(host_name)) {
            return Err(BpaError::with_details(
                "LOGIC.EGRESS_NOT_ALLOWED",
                json!({"host": host_name}),
            ));
        }
        let key = a.get("idempotency_key").filter(|k| !k.is_null()).cloned();
        // FR-EVT-073 (PH-2 step 6e): the checks of the call were made; a replayed
        // delivery writes no effect and makes no exchange
        let suppress = crate::replay::suppresses(core);
        if when == "after_commit" && suppress {
            let mut r = crate::replay::suppressed();
            r["effect_id"] = Value::Null;
            return Ok(r);
        }
        if when == "after_commit" {
            let mut payload = json!({"operation": operation, "request": request});
            if let Some(k) = &key {
                payload["idempotency_key"] = k.clone();
            }
            core.effects
                .push(json!({"type": CALL_EFFECT, "object_id": oid, "payload": payload}));
            let before = self
                .e
                .store
                .process_rec(&core.process_id)?
                .and_then(|r| r["effects"].as_u64())
                .unwrap_or_default();
            return Ok(
                json!({"effect_id": format!("{}/{}", core.process_id, before + core.effects.len() as u64)}),
            );
        }
        if !op.get("now").is_some_and(crate::pending::truthy) {
            return Err(BpaError::new(
                "LOGIC.FORBIDDEN_CAPABILITY",
                "the operation is not declared for calls before commit",
            ));
        }
        let made = core
            .records
            .iter()
            .filter(|r| r["instruction"] == json!("call.connector"))
            .count() as u64;
        if made + 1 > core.limits.connector_calls {
            return Err(BpaError::new("LOGIC.LIMIT_EXCEEDED", "connector calls"));
        }
        // a replay and a simulation serve the journaled response and call nothing
        let live = core.replay.is_none() && core.recorded.is_none();
        let val = if suppress {
            program::journaled(core, &d.name, &args, |_| Ok(crate::replay::suppressed()))?
        } else if !live {
            program::journaled(core, &d.name, &args, |c| {
                c.take_recorded(&d.name, &args).unwrap_or(Ok(Value::Null))
            })?
        } else {
            // the number of the call among the connector calls of the attempt, from 1
            // (STD-TXN-051 `comp:<process>:<seq>` since 1.0-rc12, finding K11-1): not a
            // position in the journal, so the other records of the journal — the decision
            // records before a port (DSN-DVM-721), for example — do not change the keys
            let seq = made + 1;
            let pid = core.process_id.clone();
            self.e.call_begin(
                &pid,
                &core.branch,
                json!({"seq": seq, "connector": oid, "version": o.head, "uri": uri,
                    "operation": operation, "request": request,
                    "compensation": op.get("compensation").cloned().unwrap_or(Value::Null)}),
                self.attempt,
            )?;
            let done = self.e.exchange(
                &oid,
                &uri,
                c,
                &operation,
                &request,
                "call",
                &pid,
                key.as_ref().and_then(Value::as_str),
            );
            self.e.call_end(&pid, seq, done.is_ok())?;
            let val = match done {
                Ok(body) => body,
                Err(e) if e.code.starts_with("LOGIC.CONNECTOR_") => {
                    json!({"error": e.code, "details": e.details})
                }
                Err(e) => return Err(e),
            };
            program::journaled(core, &d.name, &args, |_| Ok(val))?
        };
        // a failed exchange is journaled as its error, so a replay fails the same way
        if let Some(m) = val.as_object()
            && m.len() == 2
            && m.contains_key("details")
            && let Some(code) = m.get("error").and_then(Value::as_str)
        {
            let code = match code {
                "LOGIC.CONNECTOR_ERROR" => "LOGIC.CONNECTOR_ERROR",
                _ => "LOGIC.CONNECTOR_UNAVAILABLE",
            };
            return Err(match m["details"].is_null() {
                true => BpaError::new(code, "the exchange failed"),
                false => BpaError::with_details(code, m["details"].clone()),
            });
        }
        Ok(val)
    }
}

/// Whether the run journaled a connector call: its process may have a record of calls
/// made before the commit (DSN-DVM-536).
fn called_connectors(core: &Core) -> bool {
    core.records
        .iter()
        .any(|r| r["instruction"] == json!("call.connector"))
}

/// Content ID of the code of an asset (STD-CTX-023).
pub fn code_identity(body: &Value) -> Result<String, BpaError> {
    let mut m = Map::new();
    for k in [
        "tier",
        "abi",
        "source",
        "exports",
        "imports",
        "capabilities",
    ] {
        m.insert(k.into(), body.get(k).cloned().unwrap_or(Value::Null));
    }
    content_id("ubos.chunk.v1", &Value::Object(m))
}

fn seed_of(i: &Value, pid: &str) -> Result<[u8; 32], BpaError> {
    if let Some(s) = i.get("entropy_seed").filter(|v| !v.is_null()) {
        return unhex32(s, "entropy_seed");
    }
    let mut h = Sha256::new();
    h.update(b"ubos.entropy.v1\0");
    h.update(pid.as_bytes());
    Ok(h.finalize().into())
}

pub(crate) fn changes_hash(uow: &[Value]) -> Result<String, BpaError> {
    let list: Vec<Value> = uow
        .iter()
        .map(|c| {
            let mut c = c.clone();
            c.as_object_mut().map(|m| m.remove("derivation"));
            c
        })
        .collect();
    content_id("ubos.chunk.v1", &Value::Array(list))
}

impl Engine {
    /// `execute`: run a logic function or a port as one process (STD-TXN-001) and commit
    /// its unit of work; retried on head movement or read-set change when the function is
    /// retryable (STD-TXN-023).
    pub fn execute(&mut self, i: &Value) -> Result<Value, BpaError> {
        self.run(i, None)
    }

    /// One invocation, or its replay from journal records (STD-CTX-012): a replay stops
    /// after the run and compares the outputs; nothing is committed or recorded.
    pub(crate) fn run(&mut self, i: &Value, replay: Option<Replay>) -> Result<Value, BpaError> {
        let branch = s(i, "branch").unwrap_or("main").to_string();
        let now = self.now.clone();
        Repo::new(self.store.as_mut(), &self.registry).check_active(&branch, &now)?;
        // STD-PKG-020 (PH-2 step 7c): a port of a class of a Buk is called where the Buk
        // is installed
        self.buk_gate_call(i)?;
        let mut next = self.next_process;
        let p = process(
            self.store.as_mut(),
            i.get("process"),
            "action",
            &mut next,
            &self.principal,
        )?;
        self.next_process = next;
        // STD-TXN-081 (PH-2 step 6c): a step process of a saga records its outcome once
        // under its key; an invocation under a key that has an outcome does nothing
        let saga_key = match replay {
            None => crate::sagas::key_of(&branch, &p.p)?,
            Some(_) => None,
        };
        if let Some(k) = &saga_key
            && let Some(rec) = self.store.saga_outcome(k)?
        {
            return Ok(crate::sagas::taken(&rec));
        }
        // STD-TXN-040 for executions (PH-1 step 15c, DEC-076): a process naming an
        // idempotency key commits once; a repeated request returns the stored result. The
        // request hash is over what was asked, not over the changes it produced.
        let idem = match (
            replay.is_none(),
            p.p.get("idempotency_key").filter(|k| !k.is_null()),
        ) {
            (true, Some(k)) => {
                let mut req = Map::new();
                for key in [
                    "branch", "target", "port", "params", "asset", "function", "args",
                ] {
                    if let Some(v) = i.get(key) {
                        req.insert(key.into(), v.clone());
                    }
                }
                let h = content_id("ubos.chunk.v1", &Value::Object(req))?;
                let scope = s(&p.p, "initiator").unwrap_or_default().to_string();
                Some((scope, canonical(k)?, h))
            }
            _ => None,
        };
        if let Some((scope, key, hash)) = &idem
            && let Some(result) = self.replay(scope, key, hash)?
        {
            return Ok(result);
        }
        // a repeated request that was deferred answers with its pending change
        if let Some((scope, key, hash)) = &idem
            && let Some(result) = self.pending_replay(scope, key, hash)?
        {
            return Ok(result);
        }
        let seed0 = match (
            &self.services,
            i.get("entropy_seed").filter(|v| !v.is_null()),
        ) {
            (Some(sv), None) => {
                // a host seeds the process from its entropy (CTR-002); the seed is recorded
                // with the process, so a replay needs no host
                let mut seed = [0u8; 32];
                sv.entropy.fill(&mut seed)?;
                seed
            }
            _ => seed_of(i, &p.id)?,
        };
        let interfere: BTreeMap<u64, Value> = i
            .get("interfere")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|x| {
                x.get("attempt")
                    .and_then(Value::as_u64)
                    .map(|a| (a, x["changes"].clone()))
            })
            .collect();
        let max_attempts = i
            .get("max_attempts")
            .and_then(Value::as_u64)
            .unwrap_or(MAX_ATTEMPTS);
        let mut attempt = 0u64;
        // STD-TXN-060: a request that defers stores a pending change when a decision
        // requires steps; a replay re-runs the port the same way and commits nothing
        let defer = i.get("defer").is_some_and(crate::pending::truthy);
        if !defer && i.get("rerun_of").is_some_and(|v| !v.is_null()) {
            return Err(BpaError::new(
                "MODEL.CONSTRAINT_VIOLATED",
                "a re-run of a pending change defers",
            ));
        }
        // the process state machine of DSN-DVM-501 (UBS-SYS-DVM-05 §1)
        let mut machine = crate::process::Machine::new();
        let invariant = |e: String| BpaError::new("LOGIC.NOT_AVAILABLE", e);
        loop {
            attempt += 1;
            machine.attempts = attempt;
            if machine.phase == crate::process::Phase::Created {
                machine
                    .fire(crate::process::Event::FirstInstruction)
                    .map_err(invariant)?;
            }
            let seed = if attempt == 1 {
                seed0
            } else {
                let mut h = Sha256::new();
                h.update(seed0);
                h.update((attempt as u32).to_be_bytes());
                h.finalize().into()
            };
            let mut core = Core::new(i, seed, &p.id, s(&p.p, "kind").unwrap_or("action"))?;
            core.replay = replay.clone();
            if let Some(lm) = &self.logic_mode {
                core.mode = lm.mode.as_str().to_string();
            }
            if let Some(r) = &replay {
                core.pins = r.pins.clone();
            }
            if let Some(sim) = &self.simulation {
                core.recorded = Some(sim.records.clone());
            }
            let today = self.now[..10].to_string();
            core.build_context(
                i,
                s(&p.p, "initiator").unwrap_or_default(),
                &self.store.authority(),
                &today,
                &self.now,
                &p.p["trigger"],
            )?;
            let mut retryable = false;
            // STD-TXN-060: the pending change this attempt stored instead of committing
            let mut pending = None;
            // STD-TXN-091 since 1.0-rc11: the commit of the process wrote a calendar
            let mut calendar = false;
            let r = (|| -> Result<(Value, Option<u64>), BpaError> {
                self.rules.consulted.clear();
                let mut host = EngineHost::new(self);
                host.attempt = attempt;
                host.deferring = defer.then(Vec::new);
                let (result, rt, sz) = start(&mut core, &mut host, i)?;
                let mut flow = std::mem::take(&mut host.flow);
                // STD-TXN-022: the request or the function declares the mode
                let serializable = sz || i.get("serializable") == Some(&Value::Bool(true));
                let ranges = match serializable {
                    true => std::mem::take(&mut host.ranges),
                    false => Vec::new(),
                };
                // STD-LGS-040 (1.0-rc10): the table versions the cascades and the guards
                // of the run consulted through `decide`
                for t in std::mem::take(&mut host.e.rules.consulted) {
                    flow.evaluated(&t);
                }
                let mut required = host.deferring.take().unwrap_or_default();
                retryable = rt;
                if replay.is_some() {
                    return Ok((result, None));
                }
                host.fix_approvers(&mut core, &mut required)?;
                if !required.is_empty() {
                    // staged → deferred (DSN-DVM-501): nothing is committed to the target.
                    // The changes are validated as the commit would validate them now, so
                    // that what is stored for approval is a change that could be applied
                    machine
                        .fire(crate::process::Event::CommitStaged)
                        .map_err(invariant)?;
                    let validated = match ranges.is_empty() {
                        true => Ok(0),
                        false => self.ranges_unchanged(&branch, &ranges),
                    }
                    .and_then(|_| self.validate_deferred(&core, serializable, &p, &flow));
                    {
                        use crate::process::Event;
                        let events: Vec<Event> = match &validated {
                            Ok(()) => Vec::new(),
                            Err(e) if RETRY_CODES.contains(&e.code) => vec![
                                Event::Enqueued,
                                Event::Conflict {
                                    retry: retryable && attempt < max_attempts,
                                },
                            ],
                            Err(e) if e.code.starts_with("NOD.") => {
                                vec![Event::Enqueued, Event::StorageFailure]
                            }
                            Err(_) => vec![Event::ValidationFailed],
                        };
                        for ev in events {
                            machine.fire(ev).map_err(invariant)?;
                        }
                    }
                    validated?;
                    let rec = self.pending_record(
                        &core,
                        i,
                        &p,
                        &required,
                        &flow,
                        idem.as_ref(),
                        &result,
                    )?;
                    let mut rec = rec;
                    if called_connectors(&core) {
                        // STD-TXN-051 since 1.0-rc11 (finding F-6): the calls made before
                        // the request are compensated when the pending change ends
                        // without being applied
                        rec["calls_held"] = json!(true);
                    }
                    if let Some(k) = &saga_key {
                        // STD-TXN-081 since 1.0-rc11 (finding SG-5): the outcome of the
                        // step is recorded when the pending change ends
                        rec["saga_key"] = k.clone();
                    }
                    // a simulation re-run stores no pending change (STD-LGS-044,
                    // 1.0-rc10): its outcome is `pending`, and nothing waits for approval
                    let view = match self.simulation {
                        Some(_) => crate::pending::view(&rec),
                        None => self.store_pending(rec)?,
                    };
                    machine
                        .fire(crate::process::Event::Requires)
                        .map_err(invariant)?;
                    pending = Some(view);
                    return Ok((result, None));
                }
                if let Some(changes) = interfere.get(&attempt) {
                    self.commit(&json!({"branch": branch, "changes": changes}))?;
                }
                // STD-TXN-051, DSN-DVM-536: a process that called connectors before its
                // commit passes the fence of its calls; one whose calls a sweep compensated
                // (its lease passed) does not commit
                let fenced = match called_connectors(&core) {
                    true => self.calls_fence(&p.id)?,
                    false => crate::integration::Fence::None,
                };
                if fenced == crate::integration::Fence::Lost {
                    return Err(BpaError::new(
                        "LOGIC.CANCELLED",
                        "the calls of the process were compensated after its lease passed",
                    ));
                }
                let mut cseq = None;
                if core.uow.is_empty() {
                    machine
                        .fire(crate::process::Event::CommitEmpty)
                        .map_err(invariant)?;
                } else {
                    machine
                        .fire(crate::process::Event::CommitStaged)
                        .map_err(invariant)?;
                    let mut pc = p.p.clone();
                    pc["serializable"] = json!(serializable);
                    pc["reads"] = json!(core.reads);
                    // a simulation re-run releases nothing (STD-LGS-044, DSN-DVM-760): its
                    // effects stay captured in its journal
                    pc["effects"] = match self.simulation {
                        Some(_) => json!([]),
                        None => json!(core.effects),
                    };
                    // where the write of each object comes from (STD-CTX-001, 1.0-rc12): read
                    // by the commit properties, never stored
                    pc["origins"] = json!(core.origins);
                    if fenced == crate::integration::Fence::Held {
                        // the commit names the fence it passed, for the sweep
                        pc["precommit"] = json!(p.id);
                    }
                    if let Some(k) = &saga_key {
                        // the outcome is recorded in the commit of the effect; a key
                        // taken meanwhile (a timeout) fails the flush (STD-TXN-081)
                        pc[crate::sagas::OUTCOME_MEMBER] =
                            crate::sagas::outcome(k, "ok", result.clone(), Some(&p.id));
                    }
                    let mut pr = Process {
                        id: p.id.clone(),
                        explicit: p.explicit,
                        p: pc,
                    };
                    let meta = self.branch_meta(&branch)?;
                    let refs = self.refs_indexed(&branch)?;
                    let mut races = 0;
                    let committed = loop {
                        // STD-TXN-022 (finding LV-23): the totals and the query results
                        // the process read are compared at the head; the commit extends
                        // exactly that head, else they are compared again
                        if !ranges.is_empty() {
                            match self.ranges_unchanged(&branch, &ranges) {
                                Ok(at) => pr.p["reads_at"] = json!(at),
                                Err(e) => break Err(e),
                            }
                        }
                        let input = json!({"branch": branch, "changes": core.uow,
                            "process": pr.p, "returned": result});
                        let c = commit_on(
                            self.store.as_mut(),
                            &self.registry,
                            &self.now,
                            &input,
                            &pr,
                            false,
                            &meta,
                            self.max_inputs,
                            idem.clone(),
                            false,
                            self.max_violations,
                            &mut self.rules,
                            Some(&flow),
                            refs,
                        );
                        match c {
                            Err(e)
                                if e.code == "TXN.READ_SET_CHANGED"
                                    && e.message == RANGE_RACE
                                    && races < RANGE_RACES =>
                            {
                                races += 1;
                            }
                            c => break c,
                        }
                    };

                    // staged → flushing → committed; a conflict re-runs or aborts, a storage
                    // failure aborts, any other error is the pre-lock validation failing
                    use crate::process::Event;
                    let events: Vec<Event> = match &committed {
                        Ok(_) => vec![Event::Enqueued, Event::Flushed],
                        Err(e) if RETRY_CODES.contains(&e.code) => vec![
                            Event::Enqueued,
                            Event::Conflict {
                                retry: retryable && attempt < max_attempts,
                            },
                        ],
                        Err(e) if e.code.starts_with("NOD.") => {
                            vec![Event::Enqueued, Event::StorageFailure]
                        }
                        Err(_) => vec![Event::ValidationFailed],
                    };
                    for ev in events {
                        machine.fire(ev).map_err(invariant)?;
                    }
                    let (r, classes, effects) = committed?;
                    self.touch_branch(&branch)?;
                    let n = r["cseq"].as_u64().unwrap_or_default();
                    record(
                        self.store.as_mut(),
                        &pr,
                        "committed",
                        Some((&branch, n)),
                        effects,
                    )?;
                    calendar = crate::timers::writes_calendar(&self.registry, &classes);
                    self.instances.extend(classes);
                    cseq = Some(n);
                }
                Ok((result, cseq))
            })();
            match r {
                Ok((result, cseq)) => {
                    if replay.is_some() {
                        let j = self.journal_full(&p.id)?;
                        return Engine::compare_replay(&core, &result, &j);
                    }
                    let held = pending.is_some();
                    // STD-TXN-081: a step process that made no change records its outcome
                    // alone, before its effects are released; when the key was taken
                    // meanwhile (its timeout), it does nothing
                    if let Some(k) = &saga_key
                        && cseq.is_none()
                        && !held
                    {
                        let mut o = crate::sagas::outcome(k, "ok", result.clone(), Some(&p.id));
                        o["recorded_at"] = json!(self.now);
                        if !self.store.put_saga_outcome(&o)? {
                            return self.saga_fenced(&core, i, &p, k, attempt, &mut machine);
                        }
                    }
                    let mut out = self.finish(
                        &core,
                        i,
                        &p,
                        Some(result),
                        cseq,
                        "ok",
                        attempt,
                        &machine,
                        held,
                        None,
                    )?;
                    if called_connectors(&core) {
                        if held && self.simulation.is_none() {
                            // the calls wait for the end of the pending change
                            self.calls_hold(&p.id)?;
                        } else {
                            // the process ended: nothing more is compensated; the
                            // compensations of its retried attempts are in its record
                            self.calls_settle(&p.id)?;
                        }
                    }
                    if calendar {
                        // the due rules that read a calendar follow its change
                        self.calendar_changed(&branch)?;
                    }
                    if cseq.is_some() && !held {
                        // STD-ISA-056 (1.0-rc12): the instances the commit created run
                        // in the role and the kind of the principal of the process
                        // (PH-3 step 4), as an instance of `start_workflow` runs
                        for iid in &core.starts {
                            self.wf_started_by(&branch, iid, &EngineHost::started_by(&core))?;
                            self.wf_run(&branch, iid)?;
                        }
                    }
                    if let Some(view) = pending {
                        // one task per requirement, once the deferring process has ended
                        // (DSN-DVM-743)
                        if let Some(id) = view["pending_change_id"].as_str() {
                            self.approval_tasks_open(id)?;
                        }
                        out["pending"] = view;
                    }
                    return Ok(out);
                }
                Err(e) => {
                    if replay.is_some() {
                        return Err(e);
                    }
                    // another execution of the same request committed meanwhile (its
                    // idempotency record was written first): its result stands, and this
                    // execution is not committed (DEC-076)
                    // STD-TXN-051: the calls this attempt made before its commit are
                    // compensated, last call first, whether the attempt is retried or the
                    // process fails
                    let called = called_connectors(&core);
                    // STD-TXN-081: the key of the step process was taken while it ran (the
                    // timeout of its attempt was recorded, or another invocation
                    // committed): its commit was refused, and it does nothing
                    if RETRY_CODES.contains(&e.code)
                        && let Some(k) = &saga_key
                        && self.store.saga_outcome(k)?.is_some()
                    {
                        return self.saga_fenced(&core, i, &p, k, attempt, &mut machine);
                    }
                    if RETRY_CODES.contains(&e.code)
                        && let Some((scope, key, hash)) = &idem
                        && let Some(result) = self.replay(scope, key, hash)?
                    {
                        if called {
                            self.compensate_calls(&p.id, true)?;
                        }
                        return Ok(result);
                    }
                    if RETRY_CODES.contains(&e.code) && retryable && attempt < max_attempts {
                        if called {
                            self.compensate_calls(&p.id, false)?;
                        }
                        continue;
                    }
                    if !machine.phase.is_terminal() {
                        // a limit, a cancellation or a fault while running (or staged)
                        machine
                            .fire(crate::process::Event::Fault)
                            .map_err(invariant)?;
                    }
                    let outcome = match e.code {
                        "LOGIC.LIMIT_EXCEEDED" => "limit",
                        "LOGIC.CANCELLED" => "cancelled",
                        _ => "error",
                    };
                    // 1.0-rc10 (finding S5-1): the journal keeps the error code
                    self.finish(
                        &core,
                        i,
                        &p,
                        None,
                        None,
                        outcome,
                        attempt,
                        &machine,
                        false,
                        Some(e.code),
                    )?;
                    if called {
                        self.compensate_calls(&p.id, true)?;
                    }
                    // STD-TXN-081: a failed attempt is recorded under its key and is
                    // final; a failure of the node is not an outcome of the step
                    if let Some(k) = &saga_key
                        && !e.code.starts_with("NOD.")
                    {
                        let mut o = crate::sagas::outcome(k, "error", json!(e.code), Some(&p.id));
                        o["recorded_at"] = json!(self.now);
                        self.store.put_saga_outcome(&o)?;
                    }
                    return Err(e);
                }
            }
        }
    }

    /// The end of a step process of a saga whose key was taken while it ran
    /// (STD-TXN-081): nothing of it is committed, the calls it made before its commit are
    /// compensated, and it answers with the outcome recorded under its key.
    fn saga_fenced(
        &mut self,
        core: &Core,
        i: &Value,
        p: &Process,
        key: &Value,
        attempt: u64,
        machine: &mut crate::process::Machine,
    ) -> Result<Value, BpaError> {
        if !machine.phase.is_terminal() {
            machine
                .fire(crate::process::Event::Fault)
                .map_err(|e| BpaError::new("LOGIC.NOT_AVAILABLE", e))?;
        }
        self.finish(
            core,
            i,
            p,
            None,
            None,
            "cancelled",
            attempt,
            machine,
            false,
            None,
        )?;
        if called_connectors(core) {
            self.compensate_calls(&p.id, true)?;
        }
        let rec = self.store.saga_outcome(key)?.unwrap_or(Value::Null);
        Ok(crate::sagas::taken(&rec))
    }

    /// Record the process, its effects, the metering record and the journal. With `held`
    /// the process was deferred: its effects are not released.
    #[allow(clippy::too_many_arguments)]
    fn finish(
        &mut self,
        core: &Core,
        i: &Value,
        p: &Process,
        result: Option<Value>,
        cseq: Option<u64>,
        outcome: &str,
        attempt: u64,
        machine: &crate::process::Machine,
        held: bool,
        error: Option<&str>,
    ) -> Result<Value, BpaError> {
        let pid = p.id.clone();
        if outcome == "ok" {
            if cseq.is_none() {
                let mut pc = p.p.clone();
                pc["effects"] = json!(core.effects);
                let pr = Process {
                    id: pid.clone(),
                    explicit: p.explicit,
                    p: pc,
                };
                record(self.store.as_mut(), &pr, "committed", None, 0)?;
                // the effects of a deferred process are held by its pending change and
                // released by the commit that applies it (DSN-DVM-551)
                if !core.effects.is_empty() && !held && self.simulation.is_none() {
                    let head = {
                        let mut repo = Repo::new(self.store.as_mut(), &self.registry);
                        let h = repo.head(&core.branch)?;
                        repo.meta(h)?.cseq
                    };
                    let rows = effects_of(self.store.as_mut(), &pr, &core.branch, head)?;
                    let n = rows.len() as u32;
                    self.store.outbox_push(&rows)?;
                    record(self.store.as_mut(), &pr, "committed", None, n)?;
                }
            }
        } else {
            record(self.store.as_mut(), p, "failed", None, 0)?;
        }
        crate::versioning::record_phases(self.store.as_mut(), p, machine)?;
        let m = core.metering(outcome);
        let commit_ids: Vec<String> = match cseq {
            Some(_) => {
                let mut repo = Repo::new(self.store.as_mut(), &self.registry);
                let h = repo.head(&core.branch)?;
                vec![repo.meta(h)?.commit_id]
            }
            None => Vec::new(),
        };
        let journal = json!({
            "context": core.context,
            "snapshots": core.pins,
            "logic": core.logic,
            "entropy_seed": ubos_types::addr::b64u(&core.seed),
            "tzdb": program::TZDB,
            "records": core.records,
            "outputs": {
                "commit_ids": commit_ids,
                "result_hash": content_id("ubos.chunk.v1", result.as_ref().unwrap_or(&Value::Null))?,
                "changes_hash": changes_hash(&core.uow)?,
                "effects": core.effects.iter().map(|e| e["type"].clone()).collect::<Vec<_>>(),
            },
        });
        let invocation: Map<String, Value> = i
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(k, _)| !matches!(k.as_str(), "interfere" | "process" | "world"))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let mut journal = journal;
        if let Some(code) = error {
            journal["outputs"]["error"] = json!(code);
        }
        journal["invocation"] = Value::Object(invocation);
        let journal_id = self.store.put_record(&journal)?;
        let metering_id = self.store.put_record(&m)?;
        let refs = json!({"journal_id": journal_id, "metering": metering_id});
        match self.store.process_rec(&pid)? {
            Some(mut rec) => {
                rec["journal_id"] = refs["journal_id"].clone();
                rec["metering"] = refs["metering"].clone();
                self.store.put_process_rec(&pid, &rec)?;
            }
            None => {
                self.store.put_meta(&format!("run:{pid}"), &refs)?;
                let mut runs = self
                    .store
                    .meta("runs")?
                    .and_then(|v| v.as_array().cloned())
                    .unwrap_or_default();
                if !runs.iter().any(|x| x.as_str() == Some(pid.as_str())) {
                    runs.push(json!(pid));
                    self.store.put_meta("runs", &Value::Array(runs))?;
                }
            }
        }
        if outcome != "ok" {
            return Ok(Value::Null);
        }
        let mut out =
            json!({"result": result.unwrap_or(Value::Null), "attempts": attempt, "metering": m});
        if let Some(n) = cseq {
            out["cseq"] = json!(n);
        }
        if p.explicit || self.services.is_some() {
            // a host always learns the process identifier (CTR-001 `invoke_port`)
            out["process_id"] = json!(pid);
        }
        Ok(out)
    }

    /// The journal and metering references of a process, from its record or, for a
    /// process that was not named, from the run index.
    fn run_refs(&mut self, process_id: &str) -> Result<Option<Value>, BpaError> {
        if let Some(rec) = self.store.process_rec(process_id)?
            && rec.get("journal_id").is_some_and(|v| v.is_string())
        {
            return Ok(Some(rec));
        }
        self.store.meta(&format!("run:{process_id}"))
    }

    /// The stored journal of a process, with the observed results and the invocation.
    pub(crate) fn journal_full(&mut self, process_id: &str) -> Result<Value, BpaError> {
        let id = self
            .run_refs(process_id)?
            .and_then(|r| s(&r, "journal_id").map(str::to_string))
            .ok_or_else(|| not_found("no journal for the process"))?;
        self.store
            .record(&id)?
            .ok_or_else(|| not_found("no journal for the process"))
    }

    /// `journal` (STD-CTX-011): the journal of a process, without the observed results.
    pub fn journal(&mut self, process_id: &str) -> Result<Value, BpaError> {
        let mut j = self.journal_full(process_id)?;
        if let Some(recs) = j["records"].as_array_mut() {
            for r in recs {
                r.as_object_mut().map(|m| m.remove("result"));
            }
        }
        let logic = j["logic"].take();
        if let Some(m) = j.as_object_mut() {
            m.remove("logic");
            m.remove("invocation");
        }
        j["logic_versions"] = logic;
        Ok(j)
    }

    /// `metering` (STD-CTX-005): the metering record of a process.
    pub fn metering_record(&mut self, process_id: &str) -> Result<Value, BpaError> {
        let id = self
            .run_refs(process_id)?
            .and_then(|r| s(&r, "metering").map(str::to_string))
            .ok_or_else(|| not_found("no metering record for the process"))?;
        self.store
            .record(&id)?
            .ok_or_else(|| not_found("no metering record for the process"))
    }

    /// `metering_total` (STD-CTX-006): units and processes per tenant.
    pub fn metering_total(&mut self) -> Result<Value, BpaError> {
        let mut ids: Vec<String> = self.store.process_ids()?;
        ids.extend(
            self.store
                .meta("runs")?
                .and_then(|v| v.as_array().cloned())
                .unwrap_or_default()
                .iter()
                .filter_map(|v| v.as_str().map(str::to_string)),
        );
        let (mut units, mut n) = (0u64, 0usize);
        for id in &ids {
            let Some(mid) = self
                .run_refs(id)?
                .and_then(|r| s(&r, "metering").map(str::to_string))
            else {
                continue;
            };
            if let Some(m) = self.store.record(&mid)? {
                units += m["units"].as_u64().unwrap_or_default();
                n += 1;
            }
        }
        Ok(json!({"tenants": {self.store.authority(): {"units": units, "processes": n}}}))
    }
}

/// Start a run: a port on a target, or an exported function of an asset. Returns the
/// result and whether the function is retryable (STD-TXN-023) and serializable
/// (STD-TXN-022).
fn start(
    core: &mut Core,
    host: &mut EngineHost<'_>,
    i: &Value,
) -> Result<(Value, bool, bool), BpaError> {
    let (res, asset, fname) = if let Some(port) = s(i, "port") {
        core.frames.push(Frame {
            asset: json!({"capabilities": ["run"], "abi": "1.0"}),
            ..Frame::default()
        });
        let mut a = Map::new();
        a.insert(
            "target".into(),
            i.get("target").cloned().unwrap_or(Value::Null),
        );
        a.insert("port".into(), json!(port));
        a.insert(
            "params".into(),
            i.get("params").cloned().unwrap_or_else(|| json!({})),
        );
        // the binding of a protocol asks for the admission of its caller (DEC-133)
        let admitted = match i.get("admit") == Some(&Value::Bool(true)) {
            true => host.admit_port(core, &a),
            false => Ok(()),
        };
        let res = admitted.and_then(|()| host.run_port(core, &a));
        core.frames.pop();
        let res = res?;
        let oid = host.target(core, i.get("target").unwrap_or(&Value::Null))?;
        let cls = host.class_of(core, &oid)?;
        let found = host.registry(core)?.dispatch(&cls, port, None)?;
        let implementation = s(&found, "impl").unwrap_or_default().to_string();
        let (name, fname) = implementation
            .split_once('#')
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .unwrap_or((implementation.clone(), String::new()));
        let (asset, _) = host.asset(core, &name)?;
        (res, asset, fname)
    } else {
        let (asset, vh) = host.asset(core, s(i, "asset").unwrap_or_default())?;
        let fname = s(i, "function").unwrap_or_default().to_string();
        let frame = Frame {
            asset: asset.clone(),
            vh: Some(vh),
            fname: Some(fname.clone()),
            ..Frame::default()
        };
        let args = i.get("args").cloned().unwrap_or_else(|| json!([]));
        let res = program::run_function(core, host, frame, &args)?;
        (res, asset, fname)
    };
    let declares = |member: &str| {
        asset["source"]["functions"]
            .get(&fname)
            .is_some_and(|f| f[member] == json!(true))
    };
    Ok((res, declares("retryable"), declares("serializable")))
}

/// Run `f` with the decision tables, else the calendars and rates, as the reference data
/// of its L1 evaluations.
fn scoped_deciding<T>(
    deciding: &Option<std::rc::Rc<crate::deciding::Deciding>>,
    stored: &Option<std::rc::Rc<crate::money::Snapshot>>,
    f: impl FnOnce() -> T,
) -> T {
    match deciding {
        Some(d) => ubos_expr::with_reference(d.clone(), f),
        None => crate::money::scoped(stored, f),
    }
}

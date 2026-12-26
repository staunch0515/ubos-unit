//! The state of one attempt of one process ([`Core`]), the engine-facing [`Host`] trait and
//! the interpreter of host-tier programs: a port of the oracle `exec.py::Run`.
//!
//! A program is JSON `{"functions": {name: {"params": [..], "body": [statement, ..],
//! "retryable": bool}}}`; a statement is one of `let`, `do`, `if`, `each`, `repeat`, `try`,
//! `return`, `fail`, `call` (a function of the same asset, since BPA 1.0-rc12). A template is JSON whose strings are L1 expressions.

use crate::isa::{self, Instruction, Limits};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::cell::RefCell;
use std::collections::BTreeMap;
use ubos_expr::model::types::BpaError;
use ubos_expr::{Env, Evaluator, Resolver, Ty, Val, check, from_json, parse, to_json};

/// Statement kinds.
pub const STATEMENTS: &[&str] = &[
    "let", "do", "if", "each", "repeat", "try", "return", "fail", "call",
];
/// Roots of L1 paths; never assignable.
pub const ROOTS: &[&str] = &["this", "ctx", "params", "old"];
/// Identity parameters come from the context, never from arguments (STD-CTX-002).
pub const IDENTITY: &[&str] = &["tenant", "vae", "principal", "on_behalf_of"];
/// The instructions the kernel implements (STD-CONF-004).
pub const IMPLEMENTED: &[&str] = &[
    "commit.create",
    "commit.update",
    "commit.end",
    "commit.move",
    "commit.append",
    "commit.reverse",
    "commit.adjust",
    "commit.link",
    "commit.unlink",
    // BPA 1.0-rc3, PH-1 step 12b (DEC-071)
    "commit.transition",
    "read.get",
    "read.actions",
    "read.history",
    "read.timeline",
    "read.diff",
    "read.effective",
    "read.explain",
    "run.port",
    "run.validate",
    "run.super",
    "run.logic",
    "run.async",
    "emit.event",
    // BPA 1.0-rc2, PH-1 step 13a (DEC-073)
    "search.query",
    // BPA 1.0-rc8, PH-2 step 5a (DEC-103)
    "run.decision",
    // BPA 1.0-rc12, PH-3 step 2 (DEC-117, findings LV-10, LV-6)
    "read.balance",
    "run.workflow",
];
/// System instructions and their determinism class.
pub const SYSTEM: &[(&str, &str)] = &[
    ("sys.uuid", "pure"),
    ("sys.random_bytes", "pure"),
    ("adapter.observe", "journaled"),
];
/// Actions whose denial reads as absence (STD-ISA-005).
pub const READ_ACTIONS: &[&str] = &["read", "read_history", "reflect", "explain"];
/// Branch kinds that run verified assets only (STD-CTX-022).
pub const PROTECTED: &[&str] = &["main", "release", "overlay"];
/// Time-zone database version recorded in journals.
pub const TZDB: &str = "2025b";

fn invalid(m: &str) -> BpaError {
    BpaError::new("MODEL.INVALID_VALUE", m)
}

fn s<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

/// A function activation.
#[derive(Debug, Clone, Default)]
pub struct Frame {
    /// The asset body.
    pub asset: Value,
    /// Version hash of the asset (none for the synthetic frame of a port entry).
    pub vh: Option<String>,
    /// Function name.
    pub fname: Option<String>,
    /// Object identifier for port functions (`self_id`).
    pub oid: Option<String>,
    /// Body of `this` for port functions.
    pub this: Option<Value>,
    /// Class of `this`.
    pub cls: Option<String>,
    /// Port name.
    pub port: Option<String>,
    /// Class whose implementation runs (for `run.super`).
    pub impl_class: Option<String>,
    /// Parameters.
    pub params: BTreeMap<String, Val>,
    /// The declared types of the parameters of the port (STD-ISA-050, 1.0-rc12): a
    /// parameter arrives in its declared type.
    pub param_types: BTreeMap<String, Ty>,
    /// The port whose logic runs in the frame, `Class.port` (STD-CTX-001, 1.0-rc12): the
    /// origin of the writes of the frame; a called function inherits it.
    pub origin_port: Option<String>,
    /// True for a function called by a `call` statement of its own asset: it need not be
    /// exported (STD-CTX-024, 1.0-rc12).
    pub internal: bool,
}

/// An object created or updated in the unit of work.
#[derive(Debug, Clone)]
pub struct Pending {
    /// Class.
    pub class: String,
    /// Slug.
    pub slug: String,
    /// Body after the pending changes.
    pub body: Map<String, Value>,
    /// Index of the `create` change in the unit of work.
    pub change: Option<usize>,
    /// Index of the `update` change in the unit of work.
    pub update: Option<usize>,
}

/// Journal records being replayed (STD-CTX-012).
#[derive(Debug, Clone)]
pub struct Replay {
    /// Journal records with their results.
    pub records: Vec<Value>,
    /// First divergence found.
    pub divergence: Option<Value>,
    /// The snapshot pins the journal recorded (branch → commit ID): a replay reads the
    /// state the process read (STD-CTX-012; since BPA 1.0-rc4, DEC-079).
    pub pins: BTreeMap<String, String>,
}

/// The state of one attempt of one process.
#[derive(Debug)]
pub struct Core {
    /// Branch.
    pub branch: String,
    /// Profile.
    pub profile: String,
    /// Effective limits.
    pub limits: Limits,
    /// Grants (`action` or `action:Class`); `None` means unrestricted.
    pub grants: Option<Vec<String>>,
    /// Observed values of the outside world (`adapter.observe`).
    pub world: Map<String, Value>,
    /// Entropy seed.
    pub seed: [u8; 32],
    /// Replay, when re-executing from a journal.
    pub replay: Option<Replay>,
    /// The journal records of the historical process a simulation re-runs (STD-LGS-044,
    /// FR-DEV-042): observations of the outside world, connector and model calls are
    /// served from them and never performed. `None` outside a simulation.
    pub recorded: Option<Vec<Value>>,
    /// Units charged.
    pub units: u64,
    /// Instruction calls.
    pub calls: u64,
    entropy_n: u64,
    /// Instruction calls per family.
    pub families: BTreeMap<String, u64>,
    /// Unit of work: the changes of the commit.
    pub uow: Vec<Value>,
    /// Objects created or updated so far, by identifier.
    pub pending: BTreeMap<String, Pending>,
    /// Read set: object → head version read.
    pub reads: BTreeMap<String, String>,
    /// Derivation inputs `(object, version, asof)` read so far.
    pub triples: Vec<Value>,
    /// Effects emitted.
    pub effects: Vec<Value>,
    /// Journal records.
    pub records: Vec<Value>,
    /// Snapshot pins: branch → commit ID.
    pub pins: BTreeMap<String, String>,
    /// Logic assets pinned for the process: object → version hash.
    pub pinned: BTreeMap<String, String>,
    /// Logic versions used, in first-use order.
    pub logic: Vec<String>,
    /// Activation stack.
    pub frames: Vec<Frame>,
    /// Cancel once this many units are spent (adapter test hook).
    pub cancel_after: Option<u64>,
    /// The execution context (STD-CTX-001), as JSON.
    pub context: Value,
    /// Process identifier.
    pub process_id: String,
    /// Process kind.
    pub process_kind: String,
    /// The origin of the write of each object of the unit of work (STD-CTX-001,
    /// 1.0-rc12): `{origin, origin_port, origin_asset}` of the frame that wrote it last.
    pub origins: BTreeMap<String, Value>,
    /// The workflow instances `run.workflow` created in the unit of work (STD-ISA-056).
    pub starts: Vec<String>,
    /// The roles the host states of the principal beside the `role` of the context
    /// (`roles` of the input; DEC-140 item 3): what the principal may do is decided for
    /// all of them. They are no member of `ctx`: logic reads the one `ctx.role`.
    pub roles: Vec<String>,
    /// The re-evaluation mode recorded in the derivations of the process (STD-TIME-041):
    /// `as_effective` unless a restatement runs the process in another mode.
    pub mode: String,
}

/// The engine side of the instructions: everything that touches the store.
pub trait Host {
    /// Run an implemented, validated instruction.
    fn instruction(
        &mut self,
        core: &mut Core,
        decl: &Instruction,
        args: &Map<String, Value>,
    ) -> Result<Value, BpaError>;
    /// The typed object behind a reference in L1 (`ref()`, `exists()`).
    fn typed_ref(&mut self, core: &mut Core, uri: &str) -> Result<Option<Val>, BpaError>;
    /// The static type of a class (custom value types as their base).
    fn class_type(&mut self, class: &str) -> Result<Ty, BpaError>;
    /// The stored calendars and rate objects at the coordinates of the process, for an L1
    /// expression that may name one (DSN-DVM-410, DSN-DVM-447); `None` when the host
    /// keeps none.
    fn reference(
        &mut self,
        _core: &mut Core,
    ) -> Result<Option<std::rc::Rc<dyn ubos_expr::ReferenceData>>, BpaError> {
        Ok(None)
    }
    /// Called after an evaluation that had the reference data in scope: the host records
    /// the versions the evaluation used as inputs of the process.
    fn reference_used(&mut self, _core: &mut Core) -> Result<(), BpaError> {
        Ok(())
    }
    /// Whether the host implements an instruction outside `IMPLEMENTED` (the connector and
    /// model instructions of a node host with services, CTR-002).
    fn implements(&self, _name: &str) -> bool {
        false
    }
}

impl Core {
    /// A new run: profile and limits from the input (`ctx.profile`, `limits`), grants,
    /// world, seed; the context is built by the engine.
    pub fn new(
        i: &Value,
        seed: [u8; 32],
        process_id: &str,
        process_kind: &str,
    ) -> Result<Core, BpaError> {
        let branch = s(i, "branch").unwrap_or("main").to_string();
        let profile = i
            .get("ctx")
            .and_then(|c| s(c, "profile"))
            .unwrap_or("standard")
            .to_string();
        let mut limits = isa::limits(&profile).ok_or_else(|| invalid("unknown profile"))?;
        for (k, v) in i
            .get("limits")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            let (Some(cur), Some(n)) = (limits.get(k), v.as_u64().filter(|_| v.is_u64())) else {
                return Err(invalid(&format!("unknown limit {k}")));
            };
            if n > cur {
                return Err(BpaError::new(
                    "IAM.DENIED",
                    "raising a limit needs an entitlement",
                ));
            }
            limits.set(k, n);
        }
        Ok(Core {
            branch,
            profile,
            limits,
            grants: i.get("grants").and_then(Value::as_array).map(|g| {
                g.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            }),
            world: i
                .get("world")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default(),
            seed,
            replay: None,
            recorded: None,
            units: 0,
            calls: 0,
            entropy_n: 0,
            families: BTreeMap::new(),
            uow: Vec::new(),
            pending: BTreeMap::new(),
            reads: BTreeMap::new(),
            triples: Vec::new(),
            effects: Vec::new(),
            records: Vec::new(),
            pins: BTreeMap::new(),
            pinned: BTreeMap::new(),
            logic: Vec::new(),
            frames: Vec::new(),
            cancel_after: i.get("cancel_after_units").and_then(Value::as_u64),
            context: Value::Null,
            process_id: process_id.to_string(),
            process_kind: process_kind.to_string(),
            origins: BTreeMap::new(),
            starts: Vec::new(),
            roles: i
                .get("roles")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect(),
            mode: "as_effective".to_string(),
        })
    }

    /// Build the execution context (STD-CTX-001): the caller sets the members the
    /// standard lets it set; the implementation sets the rest.
    #[allow(clippy::too_many_arguments)]
    pub fn build_context(
        &mut self,
        i: &Value,
        initiator: &str,
        tenant: &str,
        today: &str,
        now: &str,
        trigger: &Value,
    ) -> Result<(), BpaError> {
        let c = i.get("ctx").cloned().unwrap_or_else(|| json!({}));
        let g = |k: &str, d: &str| -> Value { c.get(k).cloned().unwrap_or_else(|| json!(d)) };
        let mut ctx = json!({
            "principal": g("principal", initiator),
            "principal_kind": g("principal_kind", "human"),
            "auth_level": g("auth_level", "aal1"),
            "tenant": tenant, "vae": tenant, "branch": self.branch,
            "asof": c.get("asof").filter(|v| !v.is_null()).cloned().unwrap_or_else(|| json!(today)),
            "time": "head", "now": now,
            "locale": g("locale", "en-US"),
            "time_zone": g("time_zone", "UTC"),
            "process_id": self.process_id,
            "trigger": trigger,
            "channel": g("channel", "api"),
            "profile": self.profile,
            "budget_remaining": {"units": self.limits.units, "instruction_calls": self.limits.instruction_calls},
            "replay": self.replay.is_some(),
        });
        if let Some(o) = c
            .get("on_behalf_of")
            .filter(|v| !v.is_null() && **v != json!(false))
        {
            ctx["on_behalf_of"] = o.clone();
        }
        if let Some(x) = c.get("input").filter(|v| !v.is_null()) {
            ctx["input"] = x.clone();
        }
        if let Some(r) = c.get("role").filter(|v| !v.is_null()) {
            ctx["role"] = r.clone();
        }
        for k in c.as_object().map(|m| m.keys()).into_iter().flatten() {
            if !matches!(
                k.as_str(),
                "principal"
                    | "principal_kind"
                    | "auth_level"
                    | "asof"
                    | "locale"
                    | "time_zone"
                    | "channel"
                    | "profile"
                    | "on_behalf_of"
                    | "input"
                    | "role"
            ) {
                return Err(BpaError::new(
                    "LOGIC.CONTEXT_IMMUTABLE",
                    format!("the implementation sets {k}"),
                ));
            }
        }
        self.context = ctx;
        Ok(())
    }

    /// In a simulation re-run (STD-LGS-044, FR-DEV-042): the recorded result of the first
    /// unused journal record of the historical process with this instruction and these
    /// arguments, or `LOGIC.CONNECTOR_UNAVAILABLE` when the historical process made no
    /// such call (nothing is performed). `None` outside a simulation.
    pub fn take_recorded(&mut self, name: &str, args: &Value) -> Option<Result<Value, BpaError>> {
        use ubos_expr::model::types::content_id;
        let records = self.recorded.as_mut()?;
        let hash = match content_id("ubos.chunk.v1", args) {
            Ok(h) => h,
            Err(e) => return Some(Err(e)),
        };
        let found = records.iter().position(|r| {
            s(r, "instruction") == Some(name) && s(r, "args_hash") == Some(hash.as_str())
        });
        Some(match found {
            Some(n) => Ok(records.remove(n)["result"].take()),
            None => Err(BpaError::new(
                "LOGIC.CONNECTOR_UNAVAILABLE",
                format!(
                    "a simulation performs no {name}: the historical process recorded no such call"
                ),
            )),
        })
    }

    /// `ctx.asof`.
    pub fn asof(&self) -> String {
        s(&self.context, "asof").unwrap_or_default().to_string()
    }

    // ---- metering (STD-CTX-004…006) ----

    /// Charge `n` units; `LOGIC.LIMIT_EXCEEDED` past the budget, `LOGIC.CANCELLED` past the
    /// cancellation point.
    pub fn charge(&mut self, n: u64) -> Result<(), BpaError> {
        self.units = self.units.saturating_add(n);
        if self.cancel_after.is_some_and(|c| self.units > c) {
            return Err(BpaError::new("LOGIC.CANCELLED", "cancelled"));
        }
        if self.units > self.limits.units {
            return Err(BpaError::new("LOGIC.LIMIT_EXCEEDED", "operation units"));
        }
        Ok(())
    }

    /// Charge the per-item cost of an instruction.
    pub fn per_item(&mut self, d: &Instruction, n: u64) -> Result<(), BpaError> {
        self.charge(d.per_item.saturating_mul(n))
    }

    /// The metering record of the run (STD-CTX-005).
    pub fn metering(&self, outcome: &str) -> Value {
        // the calls made before commit are the journaled ones (STD-ISA-090 "Records"); a
        // call after commit is an effect and counts as an instruction only
        let connector_calls = self
            .records
            .iter()
            .filter(|r| r["instruction"] == json!("call.connector"))
            .count();
        json!({"process_id": self.process_id, "asset": self.logic.first(), "units": self.units,
            "cpu_us": 0, "peak_memory": 0, "wall_us": 0, "instructions": self.families,
            "connector_calls": connector_calls, "outcome": outcome})
    }

    // ---- entropy (STD-CTX-010) ----

    /// `n` deterministic bytes from the seed.
    pub fn random_bytes(&mut self, n: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(n + 32);
        while out.len() < n {
            let mut h = Sha256::new();
            h.update(self.seed);
            h.update(self.entropy_n.to_be_bytes());
            out.extend_from_slice(&h.finalize());
            self.entropy_n += 1;
        }
        out.truncate(n);
        out
    }

    /// A deterministic UUID (version 4 layout).
    pub fn uuid(&mut self) -> String {
        let mut b = self.random_bytes(16);
        b[6] = (b[6] & 0x0f) | 0x40;
        b[8] = (b[8] & 0x3f) | 0x80;
        let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
        format!(
            "{}-{}-{}-{}-{}",
            &h[..8],
            &h[8..12],
            &h[12..16],
            &h[16..20],
            &h[20..]
        )
    }

    // ---- authorization (STD-ISA-005) ----

    /// Check an action against the grants.
    pub fn authorize(&self, action: &str, cls: &str) -> Result<(), BpaError> {
        let Some(g) = &self.grants else {
            return Ok(());
        };
        if action == "none"
            || g.iter()
                .any(|x| x == action || *x == format!("{action}:{cls}"))
        {
            return Ok(());
        }
        if READ_ACTIONS.contains(&action) {
            return Err(BpaError::new("IAM.NOT_FOUND", "not visible"));
        }
        Err(BpaError::new("IAM.DENIED", format!("{action} on {cls}")))
    }

    // ---- unit of work ----

    /// Add a change to the unit of work; creates, updates and appends carry the
    /// derivation of the current frame (STD-TXN-030). Returns its index.
    pub fn add(&mut self, mut change: Value) -> Result<usize, BpaError> {
        if (self.uow.len() as u64).saturating_add(1) > self.limits.changes {
            return Err(BpaError::new("LOGIC.LIMIT_EXCEEDED", "changes per commit"));
        }
        if let (Some(oid), Some(f)) = (s(&change, "object_id"), self.frames.last()) {
            // STD-CTX-001 (1.0-rc12, finding LV-12): where the write of the object comes from
            let mut o = json!({"origin": if f.origin_port.is_some() { "port" } else { "logic" },
                "origin_asset": f.asset.get("name").cloned().unwrap_or(Value::Null)});
            if let Some(p) = &f.origin_port {
                o["origin_port"] = json!(p);
            }
            self.origins.insert(oid.to_string(), o);
        }
        if matches!(s(&change, "op"), Some("create" | "update" | "append")) {
            let vh = self.frames.last().and_then(|f| f.vh.clone());
            change["derivation"] =
                json!({"logic": [vh], "inputs": self.triples, "mode": self.mode});
        }
        self.uow.push(change);
        Ok(self.uow.len() - 1)
    }

    /// The current frame.
    pub fn frame(&self) -> &Frame {
        self.frames.last().expect("a frame")
    }
}

/// Resolver of `ref()` and `exists()` inside programs.
struct RefResolver<'a> {
    inner: RefCell<(&'a mut Core, &'a mut dyn Host)>,
}

impl Resolver for RefResolver<'_> {
    fn resolve(&self, uri: &str) -> Result<Option<Val>, BpaError> {
        let mut b = self.inner.borrow_mut();
        let (core, host) = &mut *b;
        host.typed_ref(core, uri)
    }
}

/// Evaluate an L1 expression of a program in the current frame; a non-text value is
/// returned as it is.
pub fn eval(
    core: &mut Core,
    host: &mut dyn Host,
    text: &Value,
    scope: &BTreeMap<String, Val>,
) -> Result<Val, BpaError> {
    if !text.is_string() {
        return Ok(from_json(&Ty::Any, text));
    }
    let f = core.frame().clone();
    let this_t = match &f.cls {
        Some(c) => Some(host.class_type(c)?),
        None => None,
    };
    let mut env = Env::new(
        this_t.clone(),
        Some(Ty::Obj(
            f.params.keys().map(|k| (k.clone(), Ty::Any)).collect(),
        )),
        None,
        None,
    );
    for k in scope.keys() {
        env.vars.insert(k.clone(), Ty::Any);
    }
    let ast = checked(text, &mut env)?;
    let ctx = from_json(&ubos_expr::check::ctx_type(), &core.context);
    let budget = core.limits.units.saturating_sub(core.units);
    let this = match (&this_t, &f.this) {
        (Some(t), Some(b)) => Some(from_json(t, b)),
        _ => None,
    };
    let reference = match text.as_str() {
        Some(t) if ubos_expr::mentions_reference(t) => host.reference(core)?,
        _ => None,
    };
    let resolver = RefResolver {
        inner: RefCell::new((core, host)),
    };
    let mut ev = Evaluator::new(&env);
    ev.ctx = ctx;
    ev.max_units = budget;
    ev.this = this;
    ev.params = Some(Val::Map(f.params.clone()));
    ev.vars = scope.clone();
    ev.resolver = Some(&resolver);
    let r = match &reference {
        Some(data) => ubos_expr::with_reference(data.clone(), || ev.eval(&ast.0)),
        None => ev.eval(&ast.0),
    };
    let used = ev.units();
    drop(ev);
    let (core, host) = resolver.inner.into_inner();
    core.charge(used)?;
    if reference.is_some() {
        host.reference_used(core)?;
    }
    r
}

thread_local! {
    static L1: RefCell<std::collections::HashMap<String, std::rc::Rc<crate::program::NodeBox>>> =
        RefCell::new(std::collections::HashMap::new());
}

/// A checked syntax tree in the cache.
pub struct NodeBox(pub ubos_expr::Node);

/// The parsed and type-checked tree of an expression, cached by the expression text and
/// the static environment it was checked in (DSN-DVM-610: by expression and model).
fn checked(text: &Value, env: &mut Env) -> Result<std::rc::Rc<NodeBox>, BpaError> {
    let key = format!(
        "{:?}|{:?}|{:?}|{:?}|{:?}",
        text, env.this, env.params, env.vars, env.target
    );
    if let Some(n) = L1.with(|c| c.borrow().get(&key).cloned()) {
        return Ok(n);
    }
    let ast = parse(text)?;
    check(&ast, env)?;
    let n = std::rc::Rc::new(NodeBox(ast));
    L1.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() > 8192 {
            c.clear();
        }
        c.insert(key, n.clone());
    });
    Ok(n)
}

/// Instantiate a template: strings are L1 expressions.
pub fn template(
    core: &mut Core,
    host: &mut dyn Host,
    t: &Value,
    scope: &BTreeMap<String, Val>,
) -> Result<Value, BpaError> {
    Ok(match t {
        Value::Object(m) => {
            let mut out = Map::new();
            for (k, v) in m {
                out.insert(k.clone(), template(core, host, v, scope)?);
            }
            Value::Object(out)
        }
        Value::Array(a) => Value::Array(
            a.iter()
                .map(|v| template(core, host, v, scope))
                .collect::<Result<_, _>>()?,
        ),
        Value::String(_) => to_json(&eval(core, host, t, scope)?)?,
        other => other.clone(),
    })
}

/// Run an exported function of the frame's asset with `args` (a list or a map).
pub fn run_function(
    core: &mut Core,
    host: &mut dyn Host,
    mut frame: Frame,
    args: &Value,
) -> Result<Value, BpaError> {
    if s(&frame.asset, "tier") == Some("l2") {
        return crate::l2::run_function(core, host, frame, args);
    }
    if (core.frames.len() as u64).saturating_add(1) > core.limits.depth {
        return Err(BpaError::new("LOGIC.LIMIT_EXCEEDED", "nesting depth"));
    }
    let fname = frame.fname.clone().unwrap_or_default();
    let fun = frame.asset["source"]["functions"].get(&fname).cloned();
    let exported = frame.asset["exports"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|e| e.as_str() == Some(fname.as_str()) || s(e, "name") == Some(fname.as_str()));
    let Some(fun) = fun.filter(|_| exported || frame.internal) else {
        return Err(BpaError::new(
            "LOGIC.FORBIDDEN_CAPABILITY",
            format!("function {fname} is not exported"),
        ));
    };
    let names: Vec<String> = fun["params"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect();
    let given: Map<String, Value> = match args {
        Value::Array(a) => {
            if a.len() > names.len() {
                return Err(invalid("too many arguments"));
            }
            names.iter().cloned().zip(a.iter().cloned()).collect()
        }
        Value::Object(m) => m.clone(),
        _ => Map::new(),
    };
    // STD-ISA-050 (1.0-rc12, finding LV-8): a parameter of a port has its declared type; a
    // value that does not have the form of the type stays as it is
    let types = frame.param_types.clone();
    let typed = |n: &String, v: &Value| from_json(types.get(n).unwrap_or(&Ty::Any), v);
    let mut params: BTreeMap<String, Val> = names
        .iter()
        .map(|n| (n.clone(), typed(n, given.get(n).unwrap_or(&Value::Null))))
        .collect();
    if frame.port.is_some() {
        for (k, v) in &given {
            params.entry(k.clone()).or_insert_with(|| typed(k, v));
        }
    }
    frame.params = params;
    let mut scope = BTreeMap::new();
    if let Some(oid) = &frame.oid {
        scope.insert("self_id".to_string(), Val::Text(oid.clone()));
    }
    core.frames.push(frame);
    let out = block(
        core,
        host,
        fun["body"].as_array().map(Vec::as_slice).unwrap_or(&[]),
        &mut scope,
    );
    core.frames.pop();
    Ok(out?.unwrap_or(Value::Null))
}

/// Execute statements; `Some(value)` when a `return` was reached.
fn block(
    core: &mut Core,
    host: &mut dyn Host,
    stmts: &[Value],
    scope: &mut BTreeMap<String, Val>,
) -> Result<Option<Value>, BpaError> {
    for st in stmts {
        core.charge(1)?;
        let kinds: Vec<&str> = STATEMENTS
            .iter()
            .copied()
            .filter(|k| st.is_object() && st.get(k).is_some())
            .collect();
        if kinds.len() != 1 {
            return Err(invalid("a statement has one kind"));
        }
        let body = |k: &str| -> &[Value] { st[k].as_array().map(Vec::as_slice).unwrap_or(&[]) };
        match kinds[0] {
            "let" => {
                let name = s(st, "let").unwrap_or_default().to_string();
                if ROOTS.contains(&name.as_str()) {
                    return Err(BpaError::new(
                        "LOGIC.CONTEXT_IMMUTABLE",
                        format!("{name} cannot be assigned"),
                    ));
                }
                let v = eval(core, host, st.get("value").unwrap_or(&Value::Null), scope)?;
                scope.insert(name, v);
            }
            "do" => {
                let args = template(core, host, st.get("args").unwrap_or(&json!({})), scope)?;
                let res = instruction(core, host, s(st, "do").unwrap_or_default(), args)?;
                if let Some(name) = s(st, "as") {
                    if ROOTS.contains(&name) {
                        return Err(BpaError::new(
                            "LOGIC.CONTEXT_IMMUTABLE",
                            format!("{name} cannot be assigned"),
                        ));
                    }
                    let mut val = from_json(&Ty::Any, &res);
                    // 1.0-rc12 (finding LV-8): the fields of a read have the types of the class
                    if s(st, "do") == Some("read.get")
                        && let (Val::Map(m), Some(cls), Some(fields)) =
                            (&mut val, s(&res, "class"), res.get("fields"))
                        && let Ok(t) = host.class_type(cls)
                    {
                        m.insert("fields".to_string(), from_json(&t, fields));
                    }
                    scope.insert(name.to_string(), val);
                }
            }
            "call" => {
                // 1.0-rc12 (finding LV-7): a function of the same asset, exported or not
                let f = core.frame().clone();
                let callee = s(st, "call").unwrap_or_default();
                if f.asset["source"]["functions"].get(callee).is_none() {
                    return Err(BpaError::with_details(
                        "MODEL.REFERENCE_INVALID",
                        json!({"reason": "the asset has no such function", "function": callee}),
                    ));
                }
                let args = template(core, host, st.get("args").unwrap_or(&json!([])), scope)?;
                let inner = Frame {
                    asset: f.asset,
                    vh: f.vh,
                    fname: Some(callee.to_string()),
                    oid: f.oid,
                    this: f.this,
                    cls: f.cls,
                    origin_port: f.origin_port,
                    internal: true,
                    ..Frame::default()
                };
                let res = run_function(core, host, inner, &args)?;
                if let Some(name) = s(st, "as") {
                    if ROOTS.contains(&name) {
                        return Err(BpaError::new(
                            "LOGIC.CONTEXT_IMMUTABLE",
                            format!("{name} cannot be assigned"),
                        ));
                    }
                    scope.insert(name.to_string(), from_json(&Ty::Any, &res));
                }
            }
            "if" => {
                let c = eval(core, host, &st["if"], scope)?;
                let branch = if c == Val::Bool(true) { "then" } else { "else" };
                if let Some(out) = block(core, host, body(branch), scope)? {
                    return Ok(Some(out));
                }
            }
            "each" => {
                let Val::List(items) = eval(core, host, &st["in"], scope)? else {
                    return Err(BpaError::new("LOGIC.TYPE_ERROR", "each needs a list"));
                };
                let var = s(st, "each").unwrap_or_default().to_string();
                for x in items {
                    scope.insert(var.clone(), x);
                    if let Some(out) = block(core, host, body("body"), scope)? {
                        return Ok(Some(out));
                    }
                }
            }
            "repeat" => {
                let n = match eval(core, host, &st["repeat"], scope)? {
                    Val::Int(n) if n > 0 => n,
                    _ => 0,
                };
                for _ in 0..n {
                    if let Some(out) = block(core, host, body("body"), scope)? {
                        return Ok(Some(out));
                    }
                }
            }
            "try" => {
                let out = match block(core, host, body("try"), scope) {
                    Ok(out) => out,
                    Err(e) => {
                        if isa::catchable(e.code) != Some(true) {
                            return Err(e);
                        }
                        if let Some(name) = s(st, "as") {
                            // 1.0-rc12 (findings LV-11, DM-6): the details as a map
                            let details = e
                                .details
                                .as_ref()
                                .filter(|d| d.is_object())
                                .cloned()
                                .unwrap_or_else(|| json!({}));
                            scope.insert(
                                name.to_string(),
                                Val::Map(
                                    [
                                        ("code".to_string(), Val::Text(e.code.to_string())),
                                        ("details".to_string(), from_json(&Ty::Any, &details)),
                                    ]
                                    .into(),
                                ),
                            );
                        }
                        block(core, host, body("catch"), scope)?
                    }
                };
                if let Some(out) = out {
                    return Ok(Some(out));
                }
            }
            "return" => {
                return Ok(Some(to_json(&eval(core, host, &st["return"], scope)?)?));
            }
            _ => {
                let Some(code) = isa::registered(s(st, "fail").unwrap_or_default()) else {
                    return Err(invalid("unregistered error code"));
                };
                // 1.0-rc12 (findings LV-11, DM-6): the details of a failure are a map of
                // expressions; the message is a member of them
                let mut details = match st.get("details").filter(|d| !d.is_null()) {
                    None => Map::new(),
                    Some(d @ Value::Object(m)) if !m.is_empty() => {
                        match template(core, host, d, scope)? {
                            Value::Object(m) => m,
                            _ => Map::new(),
                        }
                    }
                    Some(Value::Object(_)) => Map::new(),
                    Some(_) => {
                        return Err(invalid("the details of a failure are a map of expressions"));
                    }
                };
                let message = s(st, "message").unwrap_or_default();
                if st.get("message").is_some_and(|m| !m.is_null()) {
                    details
                        .entry("message".to_string())
                        .or_insert_with(|| st["message"].clone());
                }
                let mut e = BpaError::new(code, message);
                if !details.is_empty() {
                    e.details = Some(Value::Object(details));
                }
                return Err(e);
            }
        }
    }
    Ok(None)
}

/// The gateway (STD-CTX-003): limits, capabilities, ABI, parameters and cost of an
/// instruction call, then the host's implementation.
pub fn instruction(
    core: &mut Core,
    host: &mut dyn Host,
    name: &str,
    args: Value,
) -> Result<Value, BpaError> {
    core.calls += 1;
    if core.calls > core.limits.instruction_calls {
        return Err(BpaError::new("LOGIC.LIMIT_EXCEEDED", "instruction calls"));
    }
    if SYSTEM.iter().any(|(n, _)| *n == name) {
        return system(core, name, &args);
    }
    let asset = core.frame().asset.clone();
    let fam = name.split('.').next().unwrap_or_default();
    let caps: Vec<&str> = asset["capabilities"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let Some(d) = isa::by_name(name).filter(|_| {
        isa::families(&core.profile).iter().any(|f| f == fam)
            && (caps.contains(&fam) || caps.contains(&name))
    }) else {
        return Err(BpaError::new("LOGIC.FORBIDDEN_CAPABILITY", name));
    };
    let since = isa::abi_version(Some(&json!(d.since)))?;
    let abi = isa::abi_version(Some(asset.get("abi").unwrap_or(&json!("1.0"))))?;
    if since > abi {
        return Err(BpaError::new(
            "LOGIC.FORBIDDEN_CAPABILITY",
            format!("{name} is newer than the asset ABI"),
        ));
    }
    let Value::Object(args) = args else {
        return Err(invalid("arguments are a map"));
    };
    if let Some(k) = args.keys().find(|k| IDENTITY.contains(&k.as_str())) {
        return Err(BpaError::new(
            "LOGIC.PARAMETER_FORBIDDEN",
            format!("identity comes from the context ({k})"),
        ));
    }
    if args
        .keys()
        .any(|k| !d.params.iter().any(|(n, _, _)| n == k))
    {
        return Err(invalid(&format!("unknown parameter of {name}")));
    }
    if name != "run.async"
        && let Some((p, _, _)) = d.params.iter().find(|(p, _, opt)| {
            !opt && args.get(p).is_none_or(Value::is_null)
                && !(name == "commit.update" && p == "set" && args.contains_key("timeline"))
                // STD-ISA-054: `changes` or `target`
                && !(name == "run.validate"
                    && ["changes", "target"]
                        .iter()
                        .any(|k| args.get(*k).is_some_and(|v| !v.is_null())))
        })
    {
        return Err(BpaError::new(
            "MODEL.DECLARATION_INCOMPLETE",
            format!("missing parameter {p} of {name}"),
        ));
    }
    core.charge(d.base_cost)?;
    if !IMPLEMENTED.contains(&name) && !host.implements(name) {
        // STD-CONF-004 (1.0-rc12, finding K11-3): the catalogue is the vocabulary of the
        // ABI; an instruction the implementation does not claim answers so
        let mut e = BpaError::with_details(
            "LOGIC.NOT_AVAILABLE",
            json!({"instruction": name, "clause": d.clause}),
        );
        e.message = format!("{name} is not claimed by this implementation");
        return Err(e);
    }
    *core.families.entry(fam.to_string()).or_insert(0) += 1;
    host.instruction(core, d, &args)
}

/// System instructions: entropy, and the journaled observation of the adapter.
fn system(core: &mut Core, name: &str, args: &Value) -> Result<Value, BpaError> {
    match name {
        "sys.uuid" => Ok(json!(core.uuid())),
        "sys.random_bytes" => {
            let n = args.get("n").and_then(Value::as_u64);
            let Some(n) = n.filter(|n| (1..=1024).contains(n)) else {
                return Err(invalid("n is 1 to 1024"));
            };
            let b = core.random_bytes(n as usize);
            Ok(json!(
                b.iter().map(|x| format!("{x:02x}")).collect::<String>()
            ))
        }
        _ => journaled(core, name, args, |core| {
            if let Some(r) = core.take_recorded(name, args) {
                return r;
            }
            let key = s(args, "name").unwrap_or_default();
            match core.world.get(key) {
                Some(v) => Ok(v.clone()),
                None => Err(BpaError::new(
                    "LOGIC.CONNECTOR_UNAVAILABLE",
                    format!("nothing observed as {key}"),
                )),
            }
        }),
    }
}

/// A journaled instruction (STD-CTX-011): on a replay the result comes from the journal
/// record of this sequence number (`LOGIC.REPLAY_INPUT_MISSING` when absent, a divergence
/// when the instruction or its arguments differ); otherwise `fetch` produces it. The
/// record `{instruction, args_hash, seq, result_ref, result}` is appended either way.
pub fn journaled(
    core: &mut Core,
    name: &str,
    args: &Value,
    fetch: impl FnOnce(&mut Core) -> Result<Value, BpaError>,
) -> Result<Value, BpaError> {
    use ubos_expr::model::types::content_id;
    let req = json!({"instruction": name, "args_hash": content_id("ubos.chunk.v1", args)?});
    let seq = core.records.len() + 1;
    let val = if let Some(rp) = &mut core.replay {
        let Some(r) = rp.records.get(seq - 1).cloned() else {
            return Err(BpaError::new(
                "LOGIC.REPLAY_INPUT_MISSING",
                format!("no journal record {seq}"),
            ));
        };
        if r.get("instruction") != req.get("instruction")
            || r.get("args_hash") != req.get("args_hash")
        {
            rp.divergence.get_or_insert_with(
                // the number the journal gave the record (it may hold further records)
                || {
                    json!({"seq": r.get("seq").and_then(Value::as_u64).unwrap_or(seq as u64),
                    "expected": r["instruction"], "actual": name})
                },
            );
        }
        r["result"].clone()
    } else {
        fetch(core)?
    };
    let mut rec = req;
    rec["seq"] = json!(seq);
    rec["result_ref"] = json!(content_id("ubos.chunk.v1", &val)?);
    rec["result"] = val.clone();
    core.records.push(rec);
    Ok(val)
}

//! `forge test` (DSN-FRG-201…204): unit, port, scenario and property tests in YAML, run
//! against a VAE built from the model and seed under the deterministic host services (fixed
//! clock, seeded entropy, mocked connectors: DSN-FRG-202, -203), in memory or on a fresh
//! VAE of a PostgreSQL database; reports as JSON and JUnit XML (DSN-FRG-204).
//!
//! Two fixtures (PH-3 step 4, DEC-120; findings FG-2 and LV-3):
//!
//! - **the installed fixture** of a test of `kind: buk`: a fresh VAE with the packed
//!   archive of the project installed the way an installation installs it
//!   ([`crate::check::install_vae`]) — installation record, objects of `views/` and
//!   `sheets/`, seed by `branch_kinds`. The scenario is run by the kernel as `forge
//!   verify` and every installation run it (STD-PKG-003): with its configuration values,
//!   its labels and principals, on a sandbox branch, or with its `clock` in an isolated
//!   sandbox whose `advance` steps fire the timers that fall due. A test of
//!   `kind: scenario` asks for the same fixture with `fixture: installed`; its steps are
//!   adapter operations on that VAE, and the grants of every principal are computed from
//!   the policy set as on a Server with `--access policy` (FR-DEV-054, DEC-148:
//!   [`policy_access`]). The scenarios of `kind: buk` run without access control, as the
//!   kernel runs them at an installation (DEC-148 item 3);
//! - **the model fixture** of every other test, unchanged since PH-1: the classes loaded
//!   as genesis classes, the seed committed on `main` and the logic on `feature/forge`.
//!
//! Test shapes (one list under `tests:`):
//!
//! ```yaml
//! - name: …            # every test
//!   kind: scenario     # steps of adapter operations with vector-style expectations
//!   clock: 2026-03-15T10:00:00.000000Z   # optional start; `advance: 30d|12h|5m|10s` steps move it
//!   connectors: {rate: {get: {usd: "1.10"}}}  # mocked connector responses (operation or `*`)
//!   steps:
//!     - {op: commit, input: {…}, expect: {match: subset, result: {…}}, label: c1}
//!     - {op: execute, as: <DID>, input: {…}}   # or `principal` or `ctx.principal` in the input
//!     - {advance: 30d}
//!     - {op: released_effects, expect: {match: subset, result: {effects: [{type: BecameEffective}]}}}
//!     - {concurrent: 100, op: commit, input: {…}, expect: {match: subset, result: {ok: 1}}}
//!     - {op: change_set, as: <principal>, input: {action: approve, id: …}}   # the step of another principal
//! - name: …
//!   kind: unit         # a logic function
//!   asset: acme.app, function: main, args: [], expect: {result: …} | {error: CODE}
//! - name: …
//!   kind: port         # a port of a seeded object
//!   target: <object id or URI>, port: describe, params: {}, expect: {result: …} | {error: CODE}
//! - name: …
//!   kind: property     # a function over generated arguments; an L1 invariant over `result`
//!   asset: …, function: …, cases: 50, params: [{type: integer, min: 0, max: 100}], result_type: integer,
//!   invariant: "params.result >= 0"
//! - name: …
//!   kind: buk          # a scenario of the Buk (STD-PKG-003): `forge pack` ships it as an item
//!   configuration: {…} # optional configuration values of the Buk
//!   clock: 2026-03-15T10:00:00.000000Z   # optional: an isolated sandbox at this instant
//!   steps:
//!     - {do: commit, changes: […], error: CODE, as: <DID>, label: c1}
//!     - {do: call, target: <object id or URI>, port: …, params: {}, expect: …}
//!     - {do: read, object: <object id or URI>, expect: {…}}   # `expect` is a subset of the body
//!     - {do: advance, to: 2026-03-17T10:00:00.000000Z}       # with a clock
//! ```

use crate::check::{Backend, CLOCK, install_vae, seed_vae_with};
use crate::project::{Finding, Project};
use crate::runner::{resolve, strip, subset};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use ubos_dvm::host::{Clock, Connectors, Context, FixedClock, Services, Vae};
use ubos_dvm::{BpaError, canonical};

/// Mocked connectors of a test (DSN-FRG-202): `connectors: {name: {operation: response}}`
/// in the test; an operation named `*` answers every operation.
#[derive(Default)]
pub struct MockConnectors {
    responses: Mutex<BTreeMap<String, Value>>,
    /// Calls made `(connector, operation)`.
    pub calls: Mutex<Vec<(String, String)>>,
}

impl MockConnectors {
    fn set(&self, spec: Option<&Value>) {
        if let Ok(mut g) = self.responses.lock() {
            g.clear();
            for (name, ops) in spec.and_then(Value::as_object).into_iter().flatten() {
                g.insert(name.clone(), ops.clone());
            }
        }
    }
}

impl Connectors for MockConnectors {
    fn call(&self, connector: &str, operation: &str, _request: &Value) -> Result<Value, BpaError> {
        if let Ok(mut c) = self.calls.lock() {
            c.push((connector.to_string(), operation.to_string()));
        }
        let g = self
            .responses
            .lock()
            .map_err(|_| BpaError::new("NOD.STORAGE_UNAVAILABLE", "lock"))?;
        let Some(ops) = g.get(connector) else {
            return Err(BpaError::new(
                "LOGIC.CONNECTOR_UNAVAILABLE",
                format!("no mocked connector {connector}"),
            ));
        };
        ops.get(operation)
            .or_else(|| ops.get("*"))
            .cloned()
            .ok_or_else(|| {
                BpaError::new(
                    "LOGIC.CONNECTOR_ERROR",
                    format!("{connector} has no mocked {operation}"),
                )
            })
    }
}

/// The outcome of one test.
#[derive(Debug, Clone)]
pub struct TestResult {
    /// Test name.
    pub name: String,
    /// Test kind.
    pub kind: String,
    /// File.
    pub file: String,
    /// Passed.
    pub pass: bool,
    /// Failure: expected, actual, step.
    pub failure: Option<Value>,
    /// Milliseconds.
    pub ms: u128,
    /// Steps executed.
    pub steps: usize,
}

/// The report of a run.
#[derive(Debug, Clone)]
pub struct Report {
    /// Results in order.
    pub results: Vec<TestResult>,
    /// Functions invoked per asset, for coverage.
    pub invoked: BTreeMap<String, Vec<String>>,
    /// Genesis and seed roots (DSN-FRG-203).
    pub roots: Value,
    /// Findings of the fixture build.
    pub findings: Vec<Finding>,
}

fn ctx() -> Context {
    Context {
        principal: "did:ubos:acme:01900000-0000-7000-8000-000000000002".into(),
        on_behalf_of: None,
    }
}

fn advance(now: &str, by: &str) -> Result<String, BpaError> {
    let (n, unit) = by.split_at(by.len().saturating_sub(1));
    let n: i64 = n
        .parse()
        .map_err(|_| BpaError::new("MODEL.INVALID_VALUE", "advance is <n>d|h|m|s"))?;
    let secs = match unit {
        "d" => n * 86_400,
        "h" => n * 3_600,
        "m" => n * 60,
        "s" => n,
        _ => {
            return Err(BpaError::new(
                "MODEL.INVALID_VALUE",
                "advance is <n>d|h|m|s",
            ));
        }
    };
    let t =
        ubos_dvm::types::time::parse_instant(now)? + ubos_dvm::types::time::Duration::seconds(secs);
    Ok(ubos_dvm::types::time::format_instant(&t))
}

/// A deterministic value for a generated parameter.
fn gen_value(spec: &Value, seed: u64, i: u64) -> Value {
    let mut z = seed ^ i.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    match spec
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or("integer")
    {
        "integer" => {
            let min = spec.get("min").and_then(Value::as_i64).unwrap_or(0);
            let max = spec.get("max").and_then(Value::as_i64).unwrap_or(1000);
            json!(min + (z % ((max - min + 1).max(1)) as u64) as i64)
        }
        "boolean" => json!(z.is_multiple_of(2)),
        "decimal" => json!(format!("{}.{:02}", z % 1000, (z >> 10) % 100)),
        _ => json!(format!("t{}", z % 100_000)),
    }
}

/// Run `op` `n` times at once; `{ok, errors: {code: count}, parallel}`. On PostgreSQL every
/// writer has its own adapter on the VAE; in memory the writers run one after the other.
fn concurrent(
    vae: &mut Vae,
    backend: &Backend,
    scope: Option<&ubos_dvm::store::kernel::Scope>,
    n: u64,
    op: &str,
    input: &Value,
) -> Result<Value, BpaError> {
    let mut ok = 0u64;
    let mut errors: BTreeMap<String, u64> = BTreeMap::new();
    match (&backend.database, scope) {
        (Some(url), Some(sc)) => {
            let now = vae.engine_mut().now.clone();
            // every writer decides as the fixture does (FR-DEV-054)
            let policy = vae.engine_mut().authz.policy_access;
            // waves of writers, so that their connections stay within the database's limit
            const WAVE: u64 = 16;
            let mut started = 0;
            while started < n {
                let wave = WAVE.min(n - started);
                let handles: Vec<_> = (0..wave)
                    .map(|_| {
                        let (url, sc, op, input, now) = (
                            url.clone(),
                            sc.clone(),
                            op.to_string(),
                            input.clone(),
                            now.clone(),
                        );
                        std::thread::spawn(move || -> Result<Result<Value, BpaError>, BpaError> {
                            let mut a = ubos_dvm::Adapter::postgres_existing(
                                &url,
                                &sc.tenant,
                                &sc.vae,
                                &sc.authority,
                            )?;
                            a.engine_mut().now = now;
                            a.engine_mut().authz.policy_access = policy;
                            Ok(a.execute(&op, &input))
                        })
                    })
                    .collect();
                for h in handles {
                    match h.join().map_err(|_| {
                        BpaError::new("NOD.STORAGE_UNAVAILABLE", "writer thread panicked")
                    })?? {
                        Ok(_) => ok += 1,
                        Err(e) => *errors.entry(e.code.to_string()).or_default() += 1,
                    }
                }
                started += wave;
            }
            vae.engine_mut().branch_cache.clear();
            Ok(json!({"ok": ok, "errors": errors, "parallel": true}))
        }
        _ => {
            for _ in 0..n {
                match vae.call(op, input) {
                    Ok(_) => ok += 1,
                    Err(e) => *errors.entry(e.code.to_string()).or_default() += 1,
                }
            }
            Ok(json!({"ok": ok, "errors": errors, "parallel": false}))
        }
    }
}

fn note_invocation(invoked: &mut BTreeMap<String, Vec<String>>, input: &Value) {
    if let Some(asset) = input.get("asset").and_then(Value::as_str) {
        let f = input
            .get("function")
            .and_then(Value::as_str)
            .unwrap_or("main")
            .to_string();
        let e = invoked.entry(asset.to_string()).or_default();
        if !e.contains(&f) {
            e.push(f);
        }
    }
}

/// Compare a step's outcome with its vector-style expectation; `Some(detail)` on a failure.
pub(crate) fn expectation(
    exp: Option<&Value>,
    out: &Result<Value, BpaError>,
    labels: &HashMap<String, Value>,
    step: usize,
) -> Option<Value> {
    let Some(exp) = exp else {
        return match out {
            Ok(_) => None,
            Err(e) => {
                Some(json!({"step": step, "actual": {"error": e.code, "message": e.message}}))
            }
        };
    };
    if let Some(code) = exp.get("error_code").and_then(Value::as_str) {
        return match out {
            Err(e) if e.code == code => match exp.get("details") {
                Some(d) if !e.details.as_ref().is_some_and(|x| subset(d, x)) => Some(
                    json!({"step": step, "expected": exp, "actual": {"error": e.code, "details": e.details}}),
                ),
                _ => None,
            },
            Err(e) => Some(
                json!({"step": step, "expected": exp, "actual": {"error": e.code, "message": e.message}}),
            ),
            Ok(v) => Some(json!({"step": step, "expected": exp, "actual": v})),
        };
    }
    let v = match out {
        Ok(v) => v,
        Err(e) => {
            return Some(
                json!({"step": step, "expected": exp, "actual": {"error": e.code, "message": e.message}}),
            );
        }
    };
    if let Some(r) = exp.get("same_as").and_then(Value::as_str) {
        let same = crate::runner::pointer(labels, r).is_some_and(|x| x == v);
        return if same {
            None
        } else {
            Some(json!({"step": step, "expected": exp, "actual": v}))
        };
    }
    let want = resolve(exp.get("result").unwrap_or(&Value::Null), labels).unwrap_or(Value::Null);
    let ok = match exp.get("match").and_then(Value::as_str).unwrap_or("exact") {
        "subset" => subset(&want, v),
        _ => canonical(&strip(v)).ok() == canonical(&strip(&want)).ok(),
    };
    if ok {
        None
    } else {
        Some(json!({"step": step, "expected": want, "actual": v}))
    }
}

/// Operations that carry the principal of the context.
const WITH_PRINCIPAL: &[&str] = &[
    "commit",
    "execute",
    "merge",
    "read",
    "read_ledger",
    "query",
    "bulk",
    "revert",
];

/// Operations that read the principal of their input as `principal` without running as
/// the default principal of the fixture when it is absent.
const TAKES_PRINCIPAL: &[&str] = &[
    "change_set",
    "authorize",
    "start_workflow",
    "deliver_event",
    "complete_task",
    "withdraw_pending_change",
    "reassign_pending_change",
];

/// Operations that read no principal themselves and need a named permission as a request
/// of the Protocol: a principal counts for them where the fixture decides by the policies
/// ([`policy_access`]).
const DECIDED_ONLY: &[&str] = &[
    "create_branch",
    "rule_tests",
    "close_period",
    "reopen_period",
    "match",
    "unmatch",
    "restate",
    "ingest",
    "rebuild_projection",
];

/// The operations a Server offers as requests of the Protocol only, where a named
/// permission of the session is what admits them (STD-PROTO-014): `commit.raw`,
/// `branch.create`, `branch.merge`, `workflow.start` of the workflow, …. The decisions on
/// pending changes and the delegations are not among them: a Server takes those on
/// routes of their own, which decide by the policies on the object and the rules of the
/// kernel.
fn by_named_permission(op: &str) -> bool {
    const REQUESTS: &[&str] = &[
        "commit",
        "bulk",
        "merge",
        "revert",
        "change_set",
        "start_workflow",
        "deliver_event",
        "complete_task",
    ];
    REQUESTS.contains(&op) || DECIDED_ONLY.contains(&op)
}

/// The member of its input an operation reads the principal from, when it is not
/// `principal`.
fn principal_member(op: &str) -> Option<&'static str> {
    match op {
        "approve" => Some("approver"),
        "delegation" => Some("delegator"),
        _ => None,
    }
}

/// The decisions on a pending change, as the route of a Server takes them
/// (`ubos-node`, `pending.rs`): the decider must be able to read the change (its
/// requester, or `read` on its subjects; else `IAM.NOT_FOUND`) and hold `approve` on every
/// object its requirements name, or on its target branch when it names none. The
/// installed fixture asks the same before an `approve` or `reassign_pending_change` step
/// (FR-DEV-054).
fn pending_admitted(vae: &mut Vae, op: &str, who: &Value, input: &Value) -> Result<(), BpaError> {
    if !matches!(op, "approve" | "reassign_pending_change") {
        return Ok(());
    }
    let Some(id) = input.get("pending_change_id").filter(|v| !v.is_null()) else {
        return Ok(());
    };
    // an unknown change is refused by the operation itself, with its own error
    let Ok(view) = vae.call("pending_change", &json!({"pending_change_id": id})) else {
        return Ok(());
    };
    let branch = view["target_branch"].as_str().unwrap_or("main").to_string();
    let mut subjects: Vec<String> = Vec::new();
    for r in view["requirements"].as_array().into_iter().flatten() {
        if let Some(oid) = r["object_id"].as_str()
            && !subjects.iter().any(|x| x == oid)
        {
            subjects.push(oid.to_string());
        }
    }
    // the refusing decision, or `None` when every resource permits the action
    let refused = |vae: &mut Vae, action: &str| -> Result<Option<Value>, BpaError> {
        let resources: Vec<Value> = if subjects.is_empty() {
            vec![json!({})]
        } else {
            subjects.iter().map(|o| json!({"object_id": o})).collect()
        };
        for resource in resources {
            let mut i = json!({"branch": branch, "action": action, "resource": resource});
            for k in ["principal", "principal_kind", "role", "roles", "auth_level"] {
                if let Some(v) = who.get(k).filter(|v| !v.is_null()) {
                    i[k] = v.clone();
                }
            }
            let d = vae.call("authorize", &i)?;
            if d["allow"] != json!(true) {
                return Ok(Some(d));
            }
        }
        Ok(None)
    };
    let requester = view["initiator"].as_str().is_some() && view["initiator"] == who["principal"];
    if !requester && refused(vae, "read")?.is_some() {
        return Err(BpaError::new("IAM.NOT_FOUND", "unknown pending change"));
    }
    if let Some(d) = refused(vae, "approve")? {
        return Err(BpaError::with_details(
            "IAM.DENIED",
            json!({"action": "approve", "policies": d["policies"]}),
        ));
    }
    Ok(())
}

/// The role every principal of a VAE without any policy may act in: the one the
/// administrators policy of a Server names (`ubos-server`, presets `dev` and `server`).
const ADMIN_ROLE: &str = "admin";

/// FR-DEV-054 (DEC-148 item 2): the installed fixture of a `kind: scenario` test computes
/// the grants of every principal from the policy set, the way a Server with
/// `--access policy` opens a VAE (`host.mode` of `ubos-node`: `policy_access`, and the
/// administrators policy where `main` holds no policy at all). The named permissions
/// (`workflow.start:<slug>`, `commit.raw`, …) are then decided by the policies and a
/// branch without policies permits nothing.
fn policy_access(vae: &mut Vae) -> Result<(), BpaError> {
    vae.engine_mut().authz.policy_access = true;
    // the clock is read by the first kernel call
    vae.call("branch_info", &json!({"branch": "main"}))?;
    vae.engine_mut().ensure_admin_policy(ADMIN_ROLE)?;
    Ok(())
}

/// A test error of a step or test (FR-DEV-055): the test is wrong, not the Buk.
fn test_error(step: usize, message: String) -> Value {
    json!({"step": step, "reason": "test error", "message": message})
}

/// The principal a step or test names (FR-DEV-055), whatever the form: `as` or
/// `principal` beside the input, and `principal` or `ctx.principal` in the input (`given`
/// lists the forms with what each holds). `Ok(None)` when none is named; an error when a
/// form is not a DID in text or when two forms name different principals.
fn named_principal(given: &[(&str, Option<&Value>)]) -> Result<Option<String>, String> {
    let mut found: Option<(&str, &str)> = None;
    for (form, v) in given {
        let Some(v) = v.filter(|v| !v.is_null()) else {
            continue;
        };
        let Some(p) = v.as_str().filter(|p| !p.is_empty()) else {
            return Err(format!(
                "the principal given as `{form}` is {v}: a principal is a DID in text"
            ));
        };
        match found {
            Some((first, q)) if q != p => {
                return Err(format!(
                    "two principals are named: `{first}` says {q} and `{form}` says {p}; name the principal once, or the same one in every form"
                ));
            }
            Some(_) => {}
            None => found = Some((form, p)),
        }
    }
    Ok(found.map(|(_, p)| p.to_string()))
}

/// Make `execute` run as `p` the way a session of that principal calls a port: the caller
/// of the port is the principal of the context, and the process is initiated by it.
fn execute_as(input: &mut Value, p: &str) {
    if !input["ctx"].is_object() {
        input["ctx"] = json!({});
    }
    input["ctx"]["principal"] = json!(p);
    input["principal"] = json!(p);
    if input.get("process").is_none_or(Value::is_null) {
        input["process"] = json!({});
    }
    if input["process"].is_object() && input["process"].get("initiator").is_none() {
        input["process"]["initiator"] = json!(p);
    }
}

/// Set the principal of a scenario step on its input (FR-DEV-055) and answer it, with
/// the roles and grants the input states, as a session states a principal. The principal
/// is the one the step names — `as` or `principal` on the step, `principal` in the input,
/// or the member the operation reads it from (`ctx.principal` of `execute`, `approver`,
/// `delegator`) — else the default principal of the fixture for the operations of
/// [`WITH_PRINCIPAL`] and, where the policies decide (`decided`), for the start of a
/// workflow and the delivery of an event. `principal: null` in the input says that nobody
/// makes the request: the data a test sets up as the platform. A principal named twice
/// with different values, or named for an operation that would ignore it, is an error.
fn step_principal(
    step: &Value,
    op: &str,
    input: &mut Value,
    default: &str,
    decided: bool,
) -> Result<Option<Value>, String> {
    let on_step = [("as", step.get("as")), ("principal", step.get("principal"))];
    let named_on_step = named_principal(&on_step)?;
    if !input.is_object() {
        return match named_on_step {
            Some(p) => Err(format!(
                "the step names the principal {p} and its input is not a map"
            )),
            None => Ok(None),
        };
    }
    let member = principal_member(op);
    let own = match (op, member) {
        ("execute", _) => (
            "input.ctx.principal",
            input.get("ctx").and_then(|c| c.get("principal")).cloned(),
        ),
        (_, Some(m)) => (m, input.get(m).cloned()),
        _ => ("input.principal", None),
    };
    let named = named_principal(&[
        on_step[0],
        on_step[1],
        ("input.principal", input.get("principal")),
        (own.0, own.1.as_ref()),
    ])?;
    let takes = op == "execute"
        || member.is_some()
        || WITH_PRINCIPAL.contains(&op)
        || TAKES_PRINCIPAL.contains(&op)
        || (decided && DECIDED_ONLY.contains(&op));
    if let Some(p) = &named_on_step
        && !takes
    {
        return Err(format!(
            "the step names the principal {p}, and the operation `{op}` takes no principal here: it would be ignored. Name the person in the input as the operation reads it, or leave the principal out"
        ));
    }
    let nobody = input.get("principal").is_some_and(Value::is_null);
    let runs_as_default = WITH_PRINCIPAL.contains(&op)
        || (decided && matches!(op, "start_workflow" | "deliver_event"));
    let who = match named {
        Some(p) => Some(p),
        None if runs_as_default && !nobody => Some(default.to_string()),
        None => None,
    };
    let Some(p) = who else {
        return Ok(None);
    };
    match (op, member) {
        ("execute", _) => execute_as(input, &p),
        (_, Some(m)) => input[m] = json!(p),
        _ => {
            input["principal"] = json!(p);
            if op == "change_set"
                && named_on_step.is_some()
                && matches!(input["action"].as_str(), Some("approve" | "reject"))
                && input.get("approver").is_none()
            {
                input["approver"] = json!(p);
            }
        }
    }
    // the principal as a session states it: the role of the context of an execution or
    // of a start, else the role of the input
    let mut who = json!({"principal": p});
    for k in ["principal_kind", "role", "roles", "auth_level", "grants"] {
        let v = input
            .get(k)
            .or_else(|| input.get("ctx").and_then(|c| c.get(k)))
            .filter(|v| !v.is_null());
        if let Some(v) = v {
            who[k] = v.clone();
        }
    }
    Ok(Some(who))
}

/// The input of the one execution of a `unit`, `port` or `property` test: it runs on the
/// branch of the logic as the principal the test names (`as`, `principal` or
/// `ctx.principal`: FR-DEV-055), else as the default principal of the fixture.
fn execution(t: &Value, mut input: Value, default: &str) -> Result<Value, String> {
    input["branch"] = json!("feature/forge");
    if let Some(c) = t.get("ctx").filter(|c| !c.is_null()) {
        if !c.is_object() {
            return Err(format!("`ctx` is {c}: the context is a map"));
        }
        input["ctx"] = c.clone();
    }
    let named = named_principal(&[
        ("as", t.get("as")),
        ("principal", t.get("principal")),
        (
            "ctx.principal",
            t.get("ctx").and_then(|c| c.get("principal")),
        ),
    ])?;
    match named {
        Some(p) => execute_as(&mut input, &p),
        None => input["principal"] = json!(default),
    }
    Ok(input)
}

/// Run every test of the project on the given backend.
pub fn run(project: &Project, backend: &Backend) -> Result<Report, BpaError> {
    // every test runs on its own fixture built from the model and seed (DSN-FRG-203), so
    // that tests cannot see each other's state; the roots of the first fixture are reported
    let decls = project.declarations();
    let clock: Arc<FixedClock> = Arc::new(FixedClock::new(CLOCK));
    let mocks: Arc<MockConnectors> = Arc::new(MockConnectors::default());
    let attach = |mut vae: Vae, clock: &Arc<FixedClock>, mocks: &Arc<MockConnectors>| {
        let s = vae.services().clone();
        vae.set_services(Services {
            clock: clock.clone(),
            connectors: mocks.clone(),
            ..s
        });
        let scope = vae.engine_mut().store.scope();
        (vae, scope)
    };
    let fixture = |clock: &Arc<FixedClock>, mocks: &Arc<MockConnectors>| -> Result<_, BpaError> {
        let (vae, findings, recorder) = seed_vae_with(project, &decls, backend)?;
        let (vae, scope) = attach(vae, clock, mocks);
        Ok((vae, findings, recorder, scope))
    };
    // the installed fixture: the archive is packed once, and installed for every test
    let mut archive: Option<Result<Value, BpaError>> = None;
    let on_installed = |t: &Value| {
        t.get("kind").and_then(Value::as_str) == Some(crate::pack::SCENARIO_KIND)
            || t.get("fixture").and_then(Value::as_str) == Some("installed")
    };
    let roots_of = |vae: &mut Vae| -> Result<Value, BpaError> {
        let genesis =
            vae.call("export_state", &json!({"branch": "main", "time": 0}))?["root"].clone();
        let seed = vae.call("export_state", &json!({"branch": "main"}))?["root"].clone();
        Ok(json!({"genesis": genesis, "seed": seed}))
    };
    // the roots of the report (DSN-FRG-203) are those of the model fixture; a project
    // whose tests all run on the installed fixture reports the roots of that one, and
    // the model fixture is not built
    let all_installed =
        !project.tests.is_empty() && project.tests.iter().all(|i| on_installed(&i.value));
    let (roots, findings, mut spare) = if all_installed {
        let arch = archive.get_or_insert_with(|| crate::pack::pack(project));
        let roots = arch
            .clone()
            .and_then(|a| install_vae(&a, backend, CLOCK))
            .and_then(|(mut v, _)| roots_of(&mut v))
            // a Buk that cannot be installed fails each of its tests with the reason
            .unwrap_or_else(|_| json!({"genesis": null, "seed": null}));
        (roots, Vec::new(), None)
    } else {
        let (mut vae, findings, recorder, scope) = fixture(&clock, &mocks)?;
        let roots = roots_of(&mut vae)?;
        (roots, findings, Some((vae, recorder, scope)))
    };
    let mut results = Vec::new();
    let mut invoked: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let c = ctx();
    for item in &project.tests {
        let t = &item.value;
        let name = t
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("unnamed")
            .to_string();
        let kind = t
            .get("kind")
            .and_then(Value::as_str)
            .unwrap_or("scenario")
            .to_string();
        let started = Instant::now();
        let start_clock = t
            .get("clock")
            .and_then(Value::as_str)
            .unwrap_or(CLOCK)
            .to_string();
        let is_buk = kind == crate::pack::SCENARIO_KIND;
        let installed = on_installed(t);
        let built = if installed {
            // a scenario with a clock runs in a sandbox of its own: the VAE it is
            // installed in stands at the instant of the fixture
            let at = if is_buk { CLOCK } else { &start_clock };
            let arch = archive.get_or_insert_with(|| crate::pack::pack(project));
            arch.clone()
                .and_then(|a| install_vae(&a, backend, at))
                .and_then(|(mut v, r)| {
                    // FR-DEV-054: the steps of a scenario test are decided by the
                    // policies as on a Server with `--access policy`; the scenarios of
                    // the Buk run as the kernel runs them at an installation
                    if !is_buk {
                        policy_access(&mut v)?;
                    }
                    let (v, sc) = attach(v, &clock, &mocks);
                    Ok((v, r, sc))
                })
                .map_err(|e| {
                    json!({"step": 0, "reason": "the installation of the Buk fails",
                        "actual": {"error": e.code, "message": e.message, "details": e.details}})
                })
        } else {
            // the first test of the model fixture runs on the one built for the roots
            match spare.take() {
                Some(f) => Ok(f),
                None => fixture(&clock, &mocks)
                    .map(|(v, _, r, sc)| (v, r, sc))
                    .map_err(|e| json!({"error": e.code, "message": e.message})),
            }
        };
        let (mut vae, recorder, scope) = match built {
            Ok(f) => f,
            Err(failure) => {
                results.push(TestResult {
                    name,
                    kind,
                    file: item.file.clone(),
                    pass: false,
                    failure: Some(failure),
                    ms: started.elapsed().as_millis(),
                    steps: 0,
                });
                continue;
            }
        };
        clock.set(&start_clock);
        mocks.set(t.get("connectors"));
        if let Ok(mut g) = recorder.effects.lock() {
            g.clear();
        }
        let mut now = start_clock;
        let mut steps = 0;
        let outcome: Result<Option<Value>, BpaError> = (|| match kind.as_str() {
            "scenario" => {
                let mut labels: HashMap<String, Value> = HashMap::new();
                for step in t
                    .get("steps")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                {
                    steps += 1;
                    if let Some(by) = step.get("advance").and_then(Value::as_str) {
                        now = advance(&now, by)?;
                        clock.set(&now);
                        // the clock moves even without an operation: due timers fire
                        vae.call("outbox", &json!({}))?;
                        continue;
                    }
                    let op = step.get("op").and_then(Value::as_str).unwrap_or("read");
                    let mut input = resolve(step.get("input").unwrap_or(&json!({})), &labels)
                        .map_err(|e| BpaError::new("MODEL.INVALID_VALUE", e))?;
                    // the principal the step names, whatever the form (FR-DEV-055)
                    let who = match step_principal(step, op, &mut input, &c.principal, installed) {
                        Ok(w) => w,
                        Err(m) => return Ok(Some(test_error(steps, m))),
                    };
                    // FR-DEV-054: a request made by a principal needs the named permission
                    // the Protocol asks for it on a Server (`commit.raw`, `branch.create`,
                    // `workflow.start` of the workflow, …)
                    let admitted = match &who {
                        Some(w) if installed && by_named_permission(op) => {
                            vae.engine_mut().request_admitted(op, w, &input)
                        }
                        Some(w) if installed => pending_admitted(&mut vae, op, w, &input),
                        _ => Ok(()),
                    };
                    let out = if let Err(e) = admitted {
                        Err(e)
                    } else if op == "released_effects" {
                        let effects: Vec<Value> = recorder
                            .effects
                            .lock()
                            .map(|g| g.clone())
                            .unwrap_or_default();
                        Ok(json!({"effects": effects}))
                    } else if let Some(n) = step.get("concurrent").and_then(Value::as_u64) {
                        concurrent(&mut vae, backend, scope.as_ref(), n, op, &input)
                    } else {
                        let out = vae.call(op, &input);
                        if op == "execute" && out.is_ok() {
                            note_invocation(&mut invoked, &input);
                        }
                        out
                    };
                    if let Ok(v) = &out
                        && let Some(l) = step.get("label").and_then(Value::as_str)
                    {
                        labels.insert(l.to_string(), v.clone());
                    }
                    if let Some(d) = expectation(step.get("expect"), &out, &labels, steps) {
                        return Ok(Some(d));
                    }
                }
                Ok(None)
            }
            "unit" | "port" => {
                steps = 1;
                let input = if kind == "unit" {
                    let asset = t.get("asset").and_then(Value::as_str).unwrap_or_default();
                    json!({"asset": asset, "function": t.get("function").cloned().unwrap_or(json!("main")),
                        "args": t.get("args").cloned().unwrap_or(json!([]))})
                } else {
                    json!({"target": t.get("target").cloned().or_else(|| t.get("object_id").cloned()), "port": t.get("port"),
                        "params": t.get("params").cloned().unwrap_or(json!({}))})
                };
                let input = match execution(t, input, &c.principal) {
                    Ok(i) => i,
                    Err(m) => return Ok(Some(test_error(1, m))),
                };
                let out = vae.call("execute", &input);
                if out.is_ok() {
                    note_invocation(&mut invoked, &input);
                }
                let expect = t.get("expect").cloned().unwrap_or(json!({}));
                let d = match (&out, expect.get("error").and_then(Value::as_str)) {
                    (Err(e), Some(code)) if e.code == code => None,
                    (Err(e), _) => Some(
                        json!({"expected": expect, "actual": {"error": e.code, "message": e.message}}),
                    ),
                    (Ok(v), Some(_)) => Some(json!({"expected": expect, "actual": v})),
                    (Ok(v), None) => {
                        let want = expect.get("result").cloned().unwrap_or(Value::Null);
                        if strip(&v["result"]) == strip(&want) || subset(&want, &v["result"]) {
                            None
                        } else {
                            Some(json!({"expected": expect, "actual": v["result"]}))
                        }
                    }
                };
                Ok(d)
            }
            "property" => {
                let asset = t.get("asset").and_then(Value::as_str).unwrap_or_default();
                let cases = t.get("cases").and_then(Value::as_u64).unwrap_or(25);
                let params = t
                    .get("params")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                let seed = t.get("seed").and_then(Value::as_u64).unwrap_or(1);
                for i in 0..cases {
                    steps += 1;
                    let args: Vec<Value> = params.iter().map(|p| gen_value(p, seed, i)).collect();
                    let input = json!({"asset": asset, "function": t.get("function").cloned().unwrap_or(json!("main")),
                        "args": args});
                    let input = match execution(t, input, &c.principal) {
                        Ok(i) => i,
                        Err(m) => return Ok(Some(test_error(steps, m))),
                    };
                    let out = match vae.call("execute", &input) {
                        Ok(v) => v,
                        Err(e) => {
                            return Ok(Some(
                                json!({"case": i, "args": args, "actual": {"error": e.code, "message": e.message}}),
                            ));
                        }
                    };
                    note_invocation(&mut invoked, &input);
                    if let Some(inv) = t.get("invariant").and_then(Value::as_str) {
                        let rt = t
                            .get("result_type")
                            .and_then(Value::as_str)
                            .unwrap_or("text");
                        let ok = vae.call(
                            "eval_expr",
                            &json!({"expr": inv, "params_types": {"result": {"type": rt}}, "params": {"result": out["result"]}}),
                        )?;
                        if ok["value"] != json!(true) {
                            return Ok(Some(
                                json!({"case": i, "args": args, "invariant": inv, "result": out["result"], "evaluated": ok}),
                            ));
                        }
                    }
                }
                Ok(None)
            }
            k if k == crate::pack::SCENARIO_KIND => {
                // a scenario of the Buk (STD-PKG-003), run by the kernel on the installed
                // fixture as an installation runs it
                let arch = match &archive {
                    Some(Ok(a)) => a.clone(),
                    _ => return Err(BpaError::new("PKG.ARCHIVE_INVALID", "no archive")),
                };
                let sc = crate::pack::scenario(t);
                let list = sc["steps"].as_array().cloned().unwrap_or_default();
                steps = list.len();
                vae.engine_mut().now = clock.now();
                let Some(found) = vae.engine_mut().buk_try_scenario(&arch, &sc)? else {
                    return Ok(None);
                };
                let k = found["finding"]["step"].as_u64().unwrap_or_default() as usize;
                steps = k;
                let mut detail = json!({"step": k, "actual": found["actual"],
                    "finding": found["finding"]});
                match k.checked_sub(1).and_then(|n| list.get(n)) {
                    Some(st) => {
                        detail["expected"] =
                            json!({"error": st.get("error"), "result": st.get("expect")});
                    }
                    None => {
                        detail["reason"] = json!("the configuration values are refused");
                    }
                }
                Ok(Some(detail))
            }
            other => Err(BpaError::new(
                "MODEL.INVALID_VALUE",
                format!("unknown test kind {other}"),
            )),
        })();
        let (pass, failure) = match outcome {
            Ok(None) => (true, None),
            Ok(Some(d)) => (false, Some(d)),
            Err(e) => (false, Some(json!({"error": e.code, "message": e.message}))),
        };
        results.push(TestResult {
            name,
            kind,
            file: item.file.clone(),
            pass,
            failure,
            ms: started.elapsed().as_millis(),
            steps,
        });
    }
    Ok(Report {
        results,
        invoked,
        roots,
        findings,
    })
}

impl Report {
    /// The JSON report (DSN-FRG-204).
    pub fn to_json(&self, project: &Project) -> Value {
        let mut coverage = Map::new();
        for item in &project.logic {
            let name = item
                .value
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("?");
            let exports: Vec<String> = item.value["exports"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|e| e.as_str().map(str::to_string))
                .collect();
            let hit = self
                .invoked
                .get(name)
                .map(|v| v.iter().filter(|f| exports.contains(f)).count())
                .unwrap_or(0);
            coverage.insert(
                name.to_string(),
                json!({"functions": exports.len(), "invoked": hit,
                    "fraction": if exports.is_empty() { 1.0 } else { hit as f64 / exports.len() as f64 }}),
            );
        }
        json!({
            "project": project.manifest.name, "tests": self.results.len(),
            "passed": self.results.iter().filter(|r| r.pass).count(),
            "failed": self.results.iter().filter(|r| !r.pass).count(),
            "roots": self.roots, "coverage": coverage,
            "results": self.results.iter().map(|r| json!({"name": r.name, "kind": r.kind, "file": r.file,
                "result": if r.pass { "pass" } else { "fail" }, "ms": r.ms, "steps": r.steps, "failure": r.failure})).collect::<Vec<_>>(),
            "fixture_findings": self.findings.iter().map(Finding::to_json).collect::<Vec<_>>(),
        })
    }

    /// JUnit XML (DSN-FRG-204).
    pub fn to_junit(&self, project: &Project) -> String {
        fn esc(s: &str) -> String {
            s.replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;")
                .replace('"', "&quot;")
        }
        let failed = self.results.iter().filter(|r| !r.pass).count();
        let time: f64 = self.results.iter().map(|r| r.ms as f64 / 1000.0).sum();
        let mut x = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<testsuites tests=\"{}\" failures=\"{failed}\" time=\"{time:.3}\">\n  <testsuite name=\"{}\" tests=\"{}\" failures=\"{failed}\" time=\"{time:.3}\">\n",
            self.results.len(),
            esc(&project.manifest.name),
            self.results.len()
        );
        for r in &self.results {
            x.push_str(&format!(
                "    <testcase name=\"{}\" classname=\"{}\" time=\"{:.3}\"",
                esc(&r.name),
                esc(&r.file),
                r.ms as f64 / 1000.0
            ));
            match &r.failure {
                None => x.push_str(" />\n"),
                Some(f) => x.push_str(&format!(
                    ">\n      <failure message=\"{}\">{}</failure>\n    </testcase>\n",
                    esc(&r.kind),
                    esc(&serde_json::to_string_pretty(f).unwrap_or_default())
                )),
            }
        }
        x.push_str("  </testsuite>\n</testsuites>\n");
        x
    }
}

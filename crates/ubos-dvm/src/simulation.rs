//! Simulation of rule changes and impact analysis (STD-LGS-044; DSN-DVM-760…763;
//! FR-RULE-071…074, FR-DEV-041, FR-DEV-042; PH-2 step 5c, DEC-103).
//!
//! - **`simulate`** selects the historical port calls of a target branch in a window (and
//!   by an optional port) in commit order and re-runs each, up to a budget, in the
//!   `simulation` profile on a sandbox branch of its own, created from the target as of
//!   just before the call's commit, with the candidate rules of the source branch written
//!   to it: its objects of `GovernanceSheet`, `PropertyDecl`, `DecisionTable` and of the
//!   classes below them, with the rule attachments of the source when the VAE has them,
//!   each with the valid-time segments it has on the source (an ended rule included).
//!   Since BPA 1.0-rc10 a call is re-run with its recorded request (`defer` included) at
//!   its recorded `now`, twice: once without the candidates on a `…-control` sandbox (the
//!   control) and once with them. The outcomes (`committed` with the result hash,
//!   `pending`, or `failed` with the error code) of the actual call, the control and the
//!   simulation are reported; `changed` compares the simulation with the control, so that
//!   a difference that comes from the re-run itself is not counted. A re-run that would be
//!   deferred stores no pending change. The run is stored as
//!   an object of the genesis System class `SimulationRun` on the target branch and, when
//!   a change set is named, linked from the change set's `simulations`.
//! - **No effect leaves a simulation** (DSN-DVM-760, FR-DEV-042): while a re-run executes,
//!   the engine holds the journal records of the historical process
//!   (`Engine::simulation`); the effects of the re-run stay captured in its journal and
//!   are not written to the outbox, the timers of the sandbox branches are removed, and
//!   observations, connector calls and model calls are served from the recorded responses
//!   and never performed (`ubos_runtime::program::Core::take_recorded`).
//! - **Evidence** (DSN-DVM-762): the sandbox branches stay; the simulation is a process of
//!   kind `job`, named by the result of `simulate`, and the re-runs are its children,
//!   each with its journal and metering record. Every result names its sandbox `branch`
//!   and its `rerun` process (whose `parent_process` is the simulation), from which
//!   `simulation_diff` reports what the re-run wrote differently (DSN-DVM-761).
//! - **`rule_impact`** counts, by class, the current objects of the target whose effective
//!   declarations differ under the rules of the source branch (DSN-DVM-763), over the
//!   classes the selectors of the changed sheets name.

use crate::stateful::Engine;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use ubos_model::Registry;
use ubos_types::{BpaError, content_id, names};
use ubos_version::{ObjectState, Repo};

/// The genesis System class of simulation runs (STD-LGS-044).
pub const RUN_CLASS: &str = "SimulationRun";

/// The classes whose objects are rules: the candidates of a simulation are the objects of
/// these classes, and of the classes below them, on the source branch.
pub const RULE_CLASSES: &[&str] = &[
    "GovernanceSheet",
    "PropertyDecl",
    "DecisionTable",
    "RuleAttachment",
];

/// The largest number of objects `rule_impact` evaluates when no budget is given.
pub const IMPACT_OBJECTS: u64 = 10_000;

/// The journal records of the historical process a simulation re-runs: the recorded
/// responses of the outside world (FR-DEV-042).
#[derive(Debug, Clone, Default)]
pub struct Recorded {
    /// Journal records `{instruction, args_hash, seq, result_ref, result}`.
    pub records: Vec<Value>,
}

fn s<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

fn incomplete(what: &str) -> BpaError {
    BpaError::new("MODEL.DECLARATION_INCOMPLETE", what)
}

/// True for a rule class or a class below one.
pub fn is_rule_class(reg: &Registry, class: &str) -> bool {
    RULE_CLASSES.contains(&class)
        || reg.class(class).is_ok_and(|c| {
            c.linearization
                .iter()
                .any(|l| RULE_CLASSES.contains(&l.as_str()))
        })
}

/// The name of the sandbox branch of the `n`-th re-run of a simulation run.
pub fn sandbox_branch(run_id: &str, n: usize) -> String {
    format!("sandbox/sim-{run_id}-{n}")
}

/// The identifier of a process of a simulation run, derived from the run: 0 is the
/// simulation itself, `n` its `n`-th re-run. A run names its processes the same way on
/// every node and in every session, and two runs never share one.
pub fn process_of(run_id: &str, n: usize) -> String {
    let mut h = Sha256::new();
    h.update(b"ubos.simulation.v1\0");
    h.update(run_id.as_bytes());
    h.update((n as u64).to_be_bytes());
    let d: [u8; 32] = h.finalize().into();
    let x: String = d[..16].iter().map(|b| format!("{b:02x}")).collect();
    format!(
        "{}-{}-4{}-8{}-{}",
        &x[..8],
        &x[8..12],
        &x[13..16],
        &x[17..20],
        &x[20..32]
    )
}

/// A date bound of the window: absent, or a date.
fn bound(input: &Value, key: &str) -> Result<Option<String>, BpaError> {
    match input.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(d)) if ubos_types::time::parse_date(d).is_ok() => Ok(Some(d.clone())),
        Some(_) => Err(BpaError::new(
            "MODEL.INVALID_VALUE",
            format!("{key} is a date"),
        )),
    }
}

/// A positive integer member of the budget, when given.
fn budget_of(budget: Option<&Value>, key: &str) -> Result<Option<u64>, BpaError> {
    match budget.and_then(|b| b.get(key)) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v
            .as_u64()
            .filter(|n| *n >= 1)
            .map(Some)
            .ok_or_else(|| incomplete("a budget is a positive integer")),
    }
}

/// A historical port call selected for a simulation.
struct Call {
    /// The day of the call (`context.now` of its journal).
    date: String,
    /// The ordinal of its first commit on the target, when it committed there.
    cseq: Option<u64>,
    /// The process.
    process_id: String,
    /// Its journal with the invocation.
    journal: Value,
    /// Its outcome.
    actual: Value,
    /// The initiator of a recorded process.
    initiator: Option<String>,
}

/// The types the selectors of a sheet name, from its stored `ast`; `None` when a selector
/// is universal (or the sheet has no readable selector): every class may be affected.
fn selector_types(ast: &Value) -> Option<BTreeSet<String>> {
    fn types(v: &Value, out: &mut BTreeSet<String>) {
        match v {
            Value::Object(m) => {
                if let Some(Value::String(t)) = m.get("type") {
                    out.insert(t.clone());
                }
                for (k, x) in m {
                    // a qualifier's own members are not subject types
                    if k != "qualifiers" {
                        types(x, out);
                    }
                }
            }
            Value::Array(a) => a.iter().for_each(|x| types(x, out)),
            _ => {}
        }
    }
    fn walk(v: &Value, out: &mut BTreeSet<String>, blocks: &mut usize) {
        match v {
            Value::Object(m) => {
                for (k, x) in m {
                    if k == "selectors" || k == "selector" {
                        *blocks += 1;
                        types(x, out);
                    } else {
                        walk(x, out, blocks);
                    }
                }
            }
            Value::Array(a) => a.iter().for_each(|x| walk(x, out, blocks)),
            _ => {}
        }
    }
    let (mut out, mut blocks) = (BTreeSet::new(), 0);
    walk(ast, &mut out, &mut blocks);
    (blocks > 0 && !out.is_empty() && !out.contains("*")).then_some(out)
}

impl Engine {
    /// The objects of a class and of the classes below it at the head of a branch: the
    /// live ones, and with `ended` also those whose period has an end (the head is a
    /// tombstone) — an ended rule is a candidate of a simulation like a live one.
    pub(crate) fn objects_below(
        &mut self,
        branch: &str,
        roots: &[&str],
        ended: bool,
    ) -> Result<BTreeMap<String, ObjectState>, BpaError> {
        let mut classes: BTreeSet<String> = BTreeSet::new();
        for r in roots {
            classes.insert((*r).to_string());
            classes.extend(self.registry.subclasses(r));
        }
        let mut found = BTreeMap::new();
        if self.needs_view(branch, &json!({}))? {
            let (v, _) = Repo::new(self.store.as_mut(), &self.registry).view(branch, &json!({}))?;
            found.extend(
                v.state
                    .objects
                    .into_iter()
                    .filter(|(_, o)| classes.contains(&o.class)),
            );
        } else {
            let mut repo = Repo::new(self.store.as_mut(), &self.registry);
            let head = repo.ordinal(branch, None)?;
            for c in &classes {
                found.extend(repo.objects_in(branch, head, Some(c))?);
            }
        }
        let mut live = BTreeMap::new();
        for (oid, o) in found {
            if ended || self.store.version(&o.head)?["tombstone"] != json!(true) {
                live.insert(oid, o);
            }
        }
        Ok(live)
    }

    /// The rule objects of a branch at its head (the candidates of a simulation), by
    /// object identifier.
    pub fn rule_objects(
        &mut self,
        branch: &str,
    ) -> Result<BTreeMap<String, ObjectState>, BpaError> {
        self.objects_below(branch, RULE_CLASSES, false)
    }

    /// The identifiers of every process with a journal: the recorded processes and the
    /// runs of the processes the caller did not name.
    fn journaled_processes(&mut self) -> Result<Vec<String>, BpaError> {
        let mut ids = self.store.process_ids()?;
        let mut seen: BTreeSet<String> = ids.iter().cloned().collect();
        for v in self
            .store
            .meta("runs")?
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default()
        {
            if let Some(id) = v.as_str()
                && seen.insert(id.to_string())
            {
                ids.push(id.to_string());
            }
        }
        Ok(ids)
    }

    /// The historical port calls of a branch in a window and by an optional port, in
    /// commit order (STD-LGS-044).
    fn port_calls(
        &mut self,
        target: &str,
        from: Option<&str>,
        to: Option<&str>,
        port: Option<&str>,
    ) -> Result<Vec<Call>, BpaError> {
        let mut calls = Vec::new();
        for pid in self.journaled_processes()? {
            let Ok(journal) = self.journal_full(&pid) else {
                continue;
            };
            let inv = &journal["invocation"];
            let Some(called) = s(inv, "port") else {
                continue;
            };
            if s(inv, "branch").unwrap_or("main") != target || port.is_some_and(|p| p != called) {
                continue;
            }
            let Some(date) = s(&journal["context"], "now")
                .and_then(|n| n.get(..10))
                .map(str::to_string)
            else {
                continue;
            };
            if from.is_some_and(|f| date.as_str() < f) || to.is_some_and(|t| date.as_str() >= t) {
                continue;
            }
            let rec = self.store.process_rec(&pid)?;
            // the first commit of the process on the target: from its record, or, for a
            // process the caller did not name, from the commits of its journal
            let mut cseq = rec.as_ref().and_then(|r| {
                r["commits"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find(|c| c[0].as_str() == Some(target))
                    .and_then(|c| c[1].as_u64())
            });
            if cseq.is_none() {
                let mut repo = Repo::new(self.store.as_mut(), &self.registry);
                for id in journal["outputs"]["commit_ids"]
                    .as_array()
                    .into_iter()
                    .flatten()
                {
                    if let Ok(c) = repo.by_id(target, id.as_str().unwrap_or_default()) {
                        let m = repo.meta(c)?;
                        if m.branch == target {
                            cseq = Some(m.cseq);
                            break;
                        }
                    }
                }
            }
            let committed = match &rec {
                Some(r) => s(r, "state") == Some("committed"),
                None => self
                    .metering_record(&pid)
                    .is_ok_and(|m| s(&m, "outcome") == Some("ok")),
            };
            // 1.0-rc10: a deferred call is `pending` with its result, and a failed call
            // carries the error code its journal kept (finding S5-1)
            let actual = if committed {
                let outcome = match self.store.pending_change_rec(&pid)? {
                    Some(_) => "pending",
                    None => "committed",
                };
                json!({"outcome": outcome, "result_hash": journal["outputs"]["result_hash"]})
            } else {
                let mut out = json!({"outcome": "failed"});
                if let Some(e) = journal["outputs"].get("error").filter(|e| !e.is_null()) {
                    out["error"] = e.clone();
                }
                out
            };
            calls.push(Call {
                date,
                cseq,
                process_id: pid,
                initiator: rec
                    .as_ref()
                    .and_then(|r| s(r, "initiator"))
                    .map(str::to_string),
                journal,
                actual,
            });
        }
        calls.sort_by(|a, b| {
            (&a.date, a.cseq.map_or(-1, |c| c as i128), &a.process_id).cmp(&(
                &b.date,
                b.cseq.map_or(-1, |c| c as i128),
                &b.process_id,
            ))
        });
        Ok(calls)
    }

    /// Write the candidate rules to a sandbox branch with their valid time (finding S5-3
    /// of step 5c): the sandbox gets every segment of a candidate's timeline — a segment
    /// starts where it starts on the source, and a period that ends there ends on the
    /// sandbox — so that a historical call evaluates the candidates at its `asof` as the
    /// source would. A candidate the branch has with the same head and timeline is left
    /// alone; one whose whole period the source took back is ended from its start. All in
    /// one commit.
    pub(crate) fn write_candidates(
        &mut self,
        sandbox: &str,
        candidates: &BTreeMap<String, ObjectState>,
    ) -> Result<(), BpaError> {
        let mut changes = Vec::new();
        for (oid, o) in candidates {
            let current = {
                let mut repo = Repo::new(self.store.as_mut(), &self.registry);
                repo.object_at(sandbox, None, oid)?
            };
            if current
                .as_ref()
                .is_some_and(|c| c.head == o.head && c.timeline == o.timeline)
            {
                continue;
            }
            // every change of an object names the head the commit starts from; an object
            // the commit creates has none yet
            let base = current
                .as_ref()
                .map_or_else(|| "created".to_string(), |c| c.head.clone());
            let Some(first) = o.timeline.first() else {
                // the source took the whole period back
                if let Some(start) = current.as_ref().and_then(|c| c.timeline.first()) {
                    changes.push(json!({"op": "end", "object_id": oid, "base": base,
                        "valid": {"from": start.from}}));
                }
                continue;
            };
            let body = self.store.version(&first.version)?["body"].clone();
            changes.push(match &current {
                None => json!({"op": "create", "object_id": oid, "class": o.class,
                    "slug": o.slug, "body": body, "valid": {"from": first.from}}),
                // what the sandbox has from the start of the candidate on is replaced
                Some(_) => json!({"op": "update", "object_id": oid, "base": base,
                    "body": body, "valid": {"kind": "replace_future", "from": first.from}}),
            });
            let mut open_until = first.to.clone();
            for seg in &o.timeline[1..] {
                // a gap: the period before it ends, the next one starts later
                if let Some(to) = open_until.as_ref().filter(|to| **to != seg.from) {
                    changes.push(json!({"op": "end", "object_id": oid, "base": base,
                        "valid": {"from": to}}));
                }
                let body = self.store.version(&seg.version)?["body"].clone();
                changes.push(json!({"op": "update", "object_id": oid, "base": base,
                    "body": body, "valid": {"from": seg.from}}));
                open_until = seg.to.clone();
            }
            if let Some(to) = open_until {
                changes.push(json!({"op": "end", "object_id": oid, "base": base,
                    "valid": {"from": to}}));
            }
        }
        if !changes.is_empty() {
            self.commit(&json!({"branch": sandbox, "changes": changes}))?;
        }
        Ok(())
    }

    /// The invocation of a re-run: the recorded invocation on the sandbox branch in the
    /// `simulation` profile, with the recorded entropy seed, as a child of the simulation.
    fn rerun_invocation(
        &mut self,
        call: &Call,
        sandbox: &str,
        job: &str,
        child: String,
    ) -> Result<(Value, String), BpaError> {
        let j = &call.journal;
        let mut inv = j["invocation"].clone();
        inv["branch"] = json!(sandbox);
        let mut ctx = inv
            .get("ctx")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        ctx.insert("profile".into(), json!("simulation"));
        if let Some(m) = inv.as_object_mut() {
            // the recorded request, `defer` included (1.0-rc10, finding S5-14): a deferred
            // call is `pending` again, and the engine stores no pending change for a
            // simulation
            m.remove("rerun_of");
        }
        let mut process = json!({"process_id": child, "parent_process": job,
            "trigger": {"type": "job", "ref": job}});
        let initiator = call.initiator.clone().or_else(|| {
            (!ctx.contains_key("principal"))
                .then(|| s(&j["context"], "principal").map(str::to_string))
                .flatten()
        });
        if let Some(i) = initiator {
            process["initiator"] = json!(i);
        }
        inv["ctx"] = Value::Object(ctx);
        inv["process"] = process;
        // the recorded seed, so that the re-run generates what the call generated
        let seed = crate::verification::unb64u32(s(j, "entropy_seed").unwrap_or_default())?;
        inv["entropy_seed"] = json!(seed.iter().map(|b| format!("{b:02x}")).collect::<String>());
        Ok((inv, child))
    }

    /// Remove the timers the commits on the sandbox branches of a run wrote: no
    /// became-effective event is released for a simulation.
    fn drop_sandbox_timers(&mut self, run_id: &str) -> Result<(), BpaError> {
        let prefix = format!("sandbox/sim-{run_id}-");
        let ids: Vec<String> = self
            .store
            .timers()?
            .iter()
            .filter(|t| t["key"][0].as_str().is_some_and(|b| b.starts_with(&prefix)))
            .filter_map(|t| s(t, "id").map(str::to_string))
            .collect();
        if ids.is_empty() {
            return Ok(());
        }
        self.store.remove_timers(&ids)
    }

    /// `simulate {source, target?, from?, to?, select?: {port}, budget: {processes,
    /// units?}, run_id, change_set?, candidates?, process?}` (STD-LGS-044, STD-CONF-005).
    ///
    /// `candidates` names further classes whose objects on the source are written to the
    /// sandbox branches with the rules (`["Logic"]` simulates changed logic, FR-DEV-041);
    /// their versions are listed in `rule_versions` with those of the rules.
    ///
    /// The window is `from <= day < to` over the days of the calls. `budget.processes`
    /// bounds the calls re-run; `budget.units`, when given, stops the run once the re-runs
    /// have metered that many units. Returns the stored run without `rule_versions`, with
    /// `run_id` and the `process_id` of the simulation: `{source, target, window, budget,
    /// coverage: {processes, selected, complete, from?, to?}, results: [{process_id, date,
    /// actual, simulated, changed, branch, rerun}], changed, change_set?}`.
    ///
    /// A candidate rule that cannot be committed on a sandbox branch, or a storage
    /// failure, stops the simulation with its error; nothing is stored then, and the
    /// sandbox branches made so far stay.
    pub fn simulate(&mut self, input: &Value) -> Result<Value, BpaError> {
        self.composite("simulate", input, Self::simulate_once)
    }

    /// `simulate` without the idempotency record of the composite operation (STD-TXN-040).
    fn simulate_once(&mut self, input: &Value) -> Result<Value, BpaError> {
        let source = s(input, "source").unwrap_or_default().to_string();
        let target = s(input, "target").unwrap_or("main").to_string();
        self.branch_meta(&source)?;
        // 1.0-rc10 (finding S5-12): the run is stored on the target, which is active
        let meta = self.branch_meta(&target)?;
        if ubos_version::expires_of(&meta)?.is_some_and(|exp| self.now >= exp) {
            return Err(BpaError::new("VER.BRANCH_ARCHIVED", target));
        }
        let from = bound(input, "from")?;
        let to = bound(input, "to")?;
        let budget_in = input.get("budget").filter(|b| b.is_object());
        let budget = budget_of(budget_in, "processes")?
            .ok_or_else(|| incomplete("a simulation has a budget of processes"))?;
        let units_budget = budget_of(budget_in, "units")?;
        let run_id = s(input, "run_id")
            .ok_or_else(|| incomplete("run_id"))?
            .to_string();
        if !names::matches("uuid", &run_id) {
            return Err(BpaError::new("MODEL.INVALID_VALUE", "run_id is a UUID"));
        }
        let change_set = match input.get("change_set") {
            None | Some(Value::Null) => None,
            Some(v) => {
                let id = v
                    .as_str()
                    .ok_or_else(|| BpaError::new("IAM.NOT_FOUND", "unknown change set"))?;
                // 1.0-rc10 (finding S5-8), before anything runs: the change set is one
                // of the source and the target of the simulation
                let (cs_target, _, cbody) = self.cs_body(id)?;
                if cs_target != target || cbody.get("source") != Some(&json!(source)) {
                    return Err(BpaError::with_details(
                        "MODEL.INVALID_VALUE",
                        json!({"change_set": id}),
                    ));
                }
                Some(id.to_string())
            }
        };
        if Repo::new(self.store.as_mut(), &self.registry)
            .object_at(&target, None, &run_id)?
            .is_some()
        {
            return Err(BpaError::new("TXN.ALREADY_EXISTS", run_id));
        }
        let port = input.get("select").and_then(|x| s(x, "port"));
        let calls = self.port_calls(&target, from.as_deref(), to.as_deref(), port)?;
        // the candidates: the rules of the source and, when asked for, its objects of
        // further classes (changed logic, FR-DEV-041)
        let mut roots: Vec<&str> = RULE_CLASSES.to_vec();
        for c in input["candidates"].as_array().into_iter().flatten() {
            let name = c.as_str().unwrap_or_default();
            let kind = self.registry.class(name)?.kind.clone();
            if matches!(kind.as_deref(), Some("system" | "ledger")) {
                return Err(BpaError::new(
                    "MODEL.INVALID_VALUE",
                    format!("{name} is not a class of candidates"),
                ));
            }
            roots.push(name);
        }
        let candidates = self.objects_below(&source, &roots, true)?;
        let rule_versions: Vec<&str> = candidates.values().map(|o| o.head.as_str()).collect();

        // the simulation is a process of kind `job`; the re-runs are its children
        let mut named = input
            .get("process")
            .filter(|p| p.is_object())
            .cloned()
            .unwrap_or_else(|| json!({}));
        if named.get("process_id").is_none_or(Value::is_null) {
            named["process_id"] = json!(process_of(&run_id, 0));
        }
        let mut next = self.next_process;
        let mut p = crate::versioning::process(
            self.store.as_mut(),
            Some(&named),
            "job",
            &mut next,
            &self.principal,
        )?;
        self.next_process = next;
        p.explicit = true;
        crate::versioning::record(self.store.as_mut(), &p, "running", None, 0)?;

        let mut results = Vec::new();
        let mut units = 0u64;
        let mut failure = None;
        for (n, call) in calls.iter().take(budget as usize).enumerate() {
            if units_budget.is_some_and(|b| units >= b) {
                break;
            }
            match self.rerun(call, &run_id, n + 1, &target, &candidates, &p.id) {
                Ok((item, used)) => {
                    units = units.saturating_add(used);
                    results.push(item);
                }
                Err(e) => {
                    failure = Some(e);
                    break;
                }
            }
        }
        self.simulation = None;
        self.drop_sandbox_timers(&run_id)?;
        if let Some(e) = failure {
            crate::versioning::record(self.store.as_mut(), &p, "failed", None, 0)?;
            return Err(e);
        }

        let changed = results
            .iter()
            .filter(|r| r["changed"] == json!(true))
            .count();
        let mut coverage = json!({"processes": results.len(), "selected": calls.len(),
            "complete": results.len() == calls.len()});
        if let (Some(first), Some(last)) = (results.first(), results.last()) {
            coverage["from"] = first["date"].clone();
            coverage["to"] = last["date"].clone();
        }
        let mut budget_out = json!({"processes": budget});
        if let Some(b) = units_budget {
            budget_out["units"] = json!(b);
        }
        let mut body = json!({"source": source, "target": target,
            "window": {"from": from, "to": to}, "budget": budget_out,
            "rule_versions": rule_versions, "coverage": coverage, "results": results,
            "changed": changed});
        if let Some(cs) = &change_set {
            body["change_set"] = json!(cs);
        }
        let stored = self.store_run(&target, &run_id, &body);
        if let Err(e) = stored {
            crate::versioning::record(self.store.as_mut(), &p, "failed", None, 0)?;
            return Err(e);
        }
        if let Some(cs) = &change_set {
            let (_, _, mut cbody) = self.cs_body(cs)?;
            let mut runs = cbody
                .get("simulations")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            runs.push(json!(run_id));
            cbody.insert("simulations".into(), Value::Array(runs));
            self.cs_write(cs, &cbody)?;
        }
        crate::versioning::record(self.store.as_mut(), &p, "committed", None, 0)?;
        if let Some(m) = body.as_object_mut() {
            m.remove("rule_versions");
            m.insert("run_id".into(), json!(run_id));
            m.insert("process_id".into(), json!(p.id));
        }
        Ok(body)
    }

    /// Store a run as an object of `SimulationRun` on the target branch. Its slug is
    /// `sim-` with the first eight characters of the run identifier, or with the whole
    /// identifier when another run holds that slug.
    fn store_run(&mut self, target: &str, run_id: &str, body: &Value) -> Result<(), BpaError> {
        let short = format!("sim-{}", &run_id[..8]);
        let taken = {
            let mut repo = Repo::new(self.store.as_mut(), &self.registry);
            let head = repo.ordinal(target, None)?;
            repo.object_by_slug(target, head, RUN_CLASS, &short)?
                .is_some()
        };
        let slug = if taken {
            format!("sim-{run_id}")
        } else {
            short
        };
        self.system_commit(&json!({"branch": target, "changes": [{"op": "create",
            "object_id": run_id, "class": RUN_CLASS, "slug": slug, "body": body}]}))?;
        Ok(())
    }

    /// Re-run one historical call twice, each on a sandbox branch of its own: the control
    /// without the candidates and the simulation with them (1.0-rc10, finding S5-4);
    /// returns the result item and the units the re-runs metered.
    fn rerun(
        &mut self,
        call: &Call,
        run_id: &str,
        n: usize,
        target: &str,
        candidates: &BTreeMap<String, ObjectState>,
        job: &str,
    ) -> Result<(Value, u64), BpaError> {
        let sandbox = sandbox_branch(run_id, n);
        let control_branch = format!("{sandbox}-control");
        let (control, _, used_control) = self.rerun_on(
            call,
            &control_branch,
            process_of(&format!("{run_id}/control"), n),
            target,
            None,
            job,
        )?;
        let (simulated, child, used) = self.rerun_on(
            call,
            &sandbox,
            process_of(run_id, n),
            target,
            Some(candidates),
            job,
        )?;
        let changed = control != simulated;
        Ok((
            json!({"process_id": call.process_id, "date": call.date, "actual": call.actual,
                   "control": control, "simulated": simulated, "changed": changed,
                   "branch": sandbox, "rerun": child}),
            used.saturating_add(used_control),
        ))
    }

    /// One re-run of a historical call on a new sandbox branch, with the candidate rules
    /// or without any, at the recorded `now` of the call: `(outcome, process, units)`.
    fn rerun_on(
        &mut self,
        call: &Call,
        sandbox: &str,
        child: String,
        target: &str,
        candidates: Option<&BTreeMap<String, ObjectState>>,
        job: &str,
    ) -> Result<(Value, String, u64), BpaError> {
        // the target as of just before the call's commit; a call that committed nothing
        // is re-run on the head
        let at = match call.cseq {
            Some(c) => c.saturating_sub(1),
            None => Repo::new(self.store.as_mut(), &self.registry).ordinal(target, None)?,
        };
        self.other(
            "create_branch",
            &json!({"name": sandbox, "from": target, "time": at}),
        )?;
        if let Some(candidates) = candidates {
            self.write_candidates(sandbox, candidates)?;
        }
        let (inv, child) = self.rerun_invocation(call, sandbox, job, child)?;
        self.simulation = Some(Recorded {
            records: call.journal["records"]
                .as_array()
                .cloned()
                .unwrap_or_default(),
        });
        // the re-run takes the recorded `now` (1.0-rc10, finding S5-2)
        let now = match s(&call.journal["context"], "now") {
            Some(recorded) => std::mem::replace(&mut self.now, recorded.to_string()),
            None => self.now.clone(),
        };
        let out = self.execute(&inv);
        self.now = now;
        self.simulation = None;
        Ok(match out {
            Ok(out) => {
                let outcome = match out.get("pending").filter(|p| !p.is_null()) {
                    Some(_) => "pending",
                    None => "committed",
                };
                (
                    json!({"outcome": outcome,
                       "result_hash": content_id("ubos.chunk.v1", out.get("result").unwrap_or(&Value::Null))?}),
                    child,
                    out["metering"]["units"].as_u64().unwrap_or_default(),
                )
            }
            // the store failing is not an outcome of the call
            Err(e) if e.code.starts_with("NOD.") => return Err(e),
            Err(e) => {
                let used = self
                    .metering_record(&child)
                    .ok()
                    .and_then(|m| m["units"].as_u64())
                    .unwrap_or_default();
                (json!({"outcome": "failed", "error": e.code}), child, used)
            }
        })
    }

    /// The body of a stored simulation run.
    fn run_body(&mut self, branch: &str, run_id: &str) -> Result<Value, BpaError> {
        let unknown = || BpaError::new("IAM.NOT_FOUND", "unknown simulation run");
        let o = Repo::new(self.store.as_mut(), &self.registry)
            .object_at(branch, None, run_id)?
            .filter(|o| o.class == RUN_CLASS)
            .ok_or_else(unknown)?;
        Ok(self.store.version(&o.head)?["body"].clone())
    }

    /// What the commits of a process wrote on a branch: the bodies of the objects (with
    /// their classes) after its last commit there, and the entries it appended, without
    /// their identifiers.
    #[allow(clippy::type_complexity)]
    fn written_by(
        &mut self,
        process_id: &str,
        branch: &str,
    ) -> Result<(BTreeMap<String, (String, Value)>, Vec<Value>), BpaError> {
        let mut objects = BTreeMap::new();
        let mut entries = Vec::new();
        let Ok(journal) = self.journal_full(process_id) else {
            return Ok((objects, entries));
        };
        let mut repo = Repo::new(self.store.as_mut(), &self.registry);
        let head = repo.ordinal(branch, None)?;
        for id in journal["outputs"]["commit_ids"]
            .as_array()
            .into_iter()
            .flatten()
        {
            let Ok(c) = repo.by_id(branch, id.as_str().unwrap_or_default()) else {
                continue;
            };
            let record = repo.commit(c)?;
            for oid in record.ops.keys() {
                if let Some(o) = repo.object_at(branch, Some(record.cseq), oid)? {
                    let body = repo.version(&o.head)?["body"].clone();
                    objects.insert(oid.clone(), (o.class, body));
                }
            }
            for eid in record
                .extra
                .get("appended")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
            {
                for e in repo.entries_in(branch, head, None, Some(eid))? {
                    entries.push(json!({"class": e.class, "ledger_key": e.ledger_key,
                        "valid_at": e.valid_at, "body": e.body}));
                }
            }
        }
        Ok((objects, entries))
    }

    /// `simulation_diff {branch?, run_id, process_id?}` (kernel host API, DSN-DVM-761,
    /// FR-DEV-041): for the calls of a stored run (or one of them) what the re-run wrote
    /// differently from the historical process. Returns `{run_id, processes:
    /// [{process_id, rerun, branch, actual, simulated, objects: [{object_id, class,
    /// actual, simulated}], entries?: {actual, simulated}}]}` for the calls whose outcome
    /// or writes differ; `actual` and `simulated` of an object are its body after the
    /// commit, or null when that side did not write it.
    pub fn simulation_diff(&mut self, input: &Value) -> Result<Value, BpaError> {
        let branch = s(input, "branch").unwrap_or("main").to_string();
        let run_id = s(input, "run_id").unwrap_or_default().to_string();
        let body = self.run_body(&branch, &run_id)?;
        let target = s(&body, "target").unwrap_or(&branch).to_string();
        let only = s(input, "process_id");
        let mut processes = Vec::new();
        for item in body["results"].as_array().into_iter().flatten() {
            let pid = s(item, "process_id").unwrap_or_default();
            if only.is_some_and(|p| p != pid) {
                continue;
            }
            let (Some(sandbox), Some(rerun)) = (s(item, "branch"), s(item, "rerun")) else {
                continue;
            };
            let (old, old_entries) = self.written_by(pid, &target)?;
            let (new, new_entries) = self.written_by(rerun, sandbox)?;
            let ids: BTreeSet<&String> = old.keys().chain(new.keys()).collect();
            let mut objects = Vec::new();
            for oid in ids {
                let (a, b) = (old.get(oid), new.get(oid));
                if a.map(|x| &x.1) == b.map(|x| &x.1) {
                    continue;
                }
                let class = a.or(b).map(|x| x.0.as_str()).unwrap_or_default();
                objects.push(json!({"object_id": oid, "class": class,
                    "actual": a.map(|x| &x.1), "simulated": b.map(|x| &x.1)}));
            }
            let entries_differ = old_entries != new_entries;
            if objects.is_empty() && !entries_differ && item["changed"] != json!(true) {
                continue;
            }
            let mut out = json!({"process_id": pid, "rerun": rerun, "branch": sandbox,
                "date": item["date"], "actual": item["actual"], "simulated": item["simulated"],
                "objects": objects});
            if entries_differ {
                out["entries"] = json!({"actual": old_entries, "simulated": new_entries});
            }
            processes.push(out);
        }
        Ok(json!({"run_id": run_id, "processes": processes}))
    }

    /// `rule_impact {source, target?, budget?: {objects}}` (kernel host API, DSN-DVM-763,
    /// FR-RULE-074): the number of current objects of the target, by class, whose
    /// effective declarations differ under the rules of the source branch.
    ///
    /// Only the classes that the selectors of the changed sheets name (and the classes
    /// below them) are evaluated; a universal selector or a changed property declaration
    /// selects every class with instances. An object the source branch holds in another
    /// version, or not at all, is counted in `skipped`. Returns `{source, target, rules,
    /// counts: {<class>: n}, total, evaluated, skipped, complete}`; `rules` is the number
    /// of rule objects that differ, and `complete` is false when the budget of objects
    /// ended the count.
    pub fn rule_impact(&mut self, input: &Value) -> Result<Value, BpaError> {
        let source = s(input, "source").unwrap_or_default().to_string();
        let target = s(input, "target").unwrap_or("main").to_string();
        self.branch_meta(&source)?;
        self.branch_meta(&target)?;
        let limit = budget_of(input.get("budget").filter(|b| b.is_object()), "objects")?
            .unwrap_or(IMPACT_OBJECTS);
        let sheet_classes = crate::sheets::SHEET_CLASSES;
        let candidate = self.objects_below(&source, sheet_classes, false)?;
        let current = self.objects_below(&target, sheet_classes, false)?;
        let ids: BTreeSet<&String> = candidate.keys().chain(current.keys()).collect();
        let mut rules = 0u64;
        let mut every_class = false;
        let mut types: BTreeSet<String> = BTreeSet::new();
        for oid in ids {
            let (a, b) = (current.get(oid), candidate.get(oid));
            if a.map(|o| &o.head) == b.map(|o| &o.head) {
                continue;
            }
            rules += 1;
            for o in [a, b].into_iter().flatten() {
                let body = self.store.version(&o.head)?["body"].clone();
                match (o.class.as_str(), selector_types(&body["ast"])) {
                    ("GovernanceSheet", Some(t)) => types.extend(t),
                    _ => every_class = true,
                }
            }
        }
        let mut counts: BTreeMap<String, u64> = BTreeMap::new();
        let (mut evaluated, mut skipped, mut complete) = (0u64, 0u64, true);
        if rules > 0 {
            let mut classes: BTreeSet<String> = BTreeSet::new();
            if every_class {
                classes.extend(self.registry.subclasses("Object"));
            } else {
                for t in &types {
                    classes.insert(t.clone());
                    classes.extend(self.registry.subclasses(t));
                }
            }
            classes.retain(|c| {
                self.registry
                    .class(c)
                    .is_ok_and(|k| !matches!(k.kind.as_deref(), Some("system" | "ledger")))
                    && !is_rule_class(&self.registry, c)
            });
            'classes: for class in &classes {
                let on_target = self.objects_below(&target, &[class.as_str()], false)?;
                let on_source = self.objects_below(&source, &[class.as_str()], false)?;
                for (oid, o) in on_target.iter().filter(|(_, o)| &o.class == class) {
                    if evaluated + skipped >= limit {
                        complete = false;
                        break 'classes;
                    }
                    if on_source.get(oid).is_none_or(|x| x.head != o.head) {
                        skipped += 1;
                        continue;
                    }
                    let before = self.cascade(&json!({"branch": target, "object_id": oid}));
                    let after = self.cascade(&json!({"branch": source, "object_id": oid}));
                    let (Ok(before), Ok(after)) = (before, after) else {
                        skipped += 1;
                        continue;
                    };
                    evaluated += 1;
                    if before["properties"] != after["properties"] {
                        *counts.entry(class.clone()).or_default() += 1;
                    }
                }
            }
        }
        let total: u64 = counts.values().sum();
        let counts: Map<String, Value> = counts.into_iter().map(|(k, v)| (k, json!(v))).collect();
        Ok(
            json!({"source": source, "target": target, "rules": rules, "counts": counts,
            "total": total, "evaluated": evaluated, "skipped": skipped, "complete": complete}),
        )
    }
}

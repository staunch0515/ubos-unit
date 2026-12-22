//! The host boundary of the DVM (PH-1 step 7a, DEC-060): the host services the kernel must
//! not own (CTR-002) and the host API a host calls (CTR-001).
//!
//! * [`Services`] bundles the CTR-002 interfaces: `clock.now`, `entropy.fill`, `blob.put/get`
//!   ([`BlobStore`]), the key service ([`KeyService`]), `secret.resolve` (used only inside a
//!   connector), `connector.call`, `model.ask`, `outbox.release`, `jobs.enqueue` and
//!   `telemetry.emit`. Every non-deterministic result crosses into the kernel through a
//!   journaled instruction or the recorded entropy seed, so a process replays without the
//!   host (STD-CTX-011, -012).
//! * [`Vae`] is the in-process host API over one VAE: it owns the engine, reads the clock
//!   before every operation, seeds every process from the host's entropy and releases the
//!   outbox to the host's event log. Forge's test host and the node host of `ubos-node`
//!   provide the services.

use crate::adapter::Adapter;
use crate::stateful::Engine;
use serde_json::{Value, json};
use std::sync::Arc;
pub use ubos_crypto::KeyService;
pub use ubos_store::physical::BlobStore;
use ubos_types::BpaError;

/// `clock.now`: the physical clock as a canonical instant.
pub trait Clock: Send + Sync {
    /// The current instant, canonical text (STD-TIME-001).
    fn now(&self) -> String;
}

/// `entropy.fill`: random bytes for process seeds.
pub trait Entropy: Send + Sync {
    /// Fill `buf` with random bytes.
    fn fill(&self, buf: &mut [u8]) -> Result<(), BpaError>;
}

/// `secret.resolve`: a secret by handle, for connector execution only (DSN-NOD-130). The
/// bytes never reach logic or the journal.
pub trait Secrets: Send + Sync {
    /// The secret behind a handle, or `IAM.NOT_FOUND`.
    fn resolve(&self, handle: &str) -> Result<Vec<u8>, BpaError>;
}

/// `connector.call`: a call of a registered connector (DSN-NOD-301). The result is
/// journaled by the kernel before use.
pub trait Connectors: Send + Sync {
    /// Call `operation` of `connector` with `request`; `LOGIC.CONNECTOR_UNAVAILABLE` for an
    /// unknown connector, `LOGIC.CONNECTOR_ERROR` for a failed call.
    fn call(&self, connector: &str, operation: &str, request: &Value) -> Result<Value, BpaError>;
    /// The call under an idempotency key (STD-ISA-090; the compensations of STD-TXN-051
    /// are made under `comp:<process>:<seq>`): a connector that deduplicates passes the
    /// key on. The default makes the call without it.
    fn call_keyed(
        &self,
        connector: &str,
        operation: &str,
        request: &Value,
        _idempotency_key: Option<&str>,
    ) -> Result<Value, BpaError> {
        self.call(connector, operation, request)
    }
}

/// `model.ask`: a model call; journaled like a connector.
pub trait Models: Send + Sync {
    /// Ask a model; `AI.PROVIDER_UNAVAILABLE` when no provider is configured.
    fn ask(&self, request: &Value) -> Result<Value, BpaError>;
}

/// `outbox.release`: effects released after their commit (DSN-NOD-201).
pub trait OutboxSink: Send + Sync {
    /// Deliver released effects (`{effect_id, type, branch, cseq, object_id?, payload?}`);
    /// a delivered effect is then acknowledged in the store.
    fn release(&self, effects: &[Value]) -> Result<(), BpaError>;
}

/// `jobs.enqueue`: background work (DSN-NOD-220).
pub trait Jobs: Send + Sync {
    /// Enqueue a job `{kind, payload, max_attempts?}`; returns its identifier.
    fn enqueue(&self, job: &Value) -> Result<String, BpaError>;
}

/// `telemetry.emit`: operational events without business data (DSN-NOD-610, -611).
pub trait Telemetry: Send + Sync {
    /// Emit an event `{name, …}`.
    fn emit(&self, event: &Value);
}

/// The CTR-002 services of a host.
#[derive(Clone)]
pub struct Services {
    /// `clock.now`.
    pub clock: Arc<dyn Clock>,
    /// `entropy.fill`.
    pub entropy: Arc<dyn Entropy>,
    /// `connector.call`.
    pub connectors: Arc<dyn Connectors>,
    /// `model.ask`.
    pub models: Arc<dyn Models>,
    /// `outbox.release`.
    pub outbox: Arc<dyn OutboxSink>,
    /// `jobs.enqueue`.
    pub jobs: Arc<dyn Jobs>,
    /// `telemetry.emit`.
    pub telemetry: Arc<dyn Telemetry>,
}

// ---- deterministic defaults (tests, the conformance adapter when a host is absent) ----

/// A clock that reads a fixed instant until set.
pub struct FixedClock(std::sync::Mutex<String>);

impl FixedClock {
    /// A clock at `now`.
    pub fn new(now: &str) -> FixedClock {
        FixedClock(std::sync::Mutex::new(now.to_string()))
    }
    /// Set the clock.
    pub fn set(&self, now: &str) {
        if let Ok(mut g) = self.0.lock() {
            *g = now.to_string();
        }
    }
}

impl Clock for FixedClock {
    fn now(&self) -> String {
        self.0.lock().map(|g| g.clone()).unwrap_or_default()
    }
}

/// Seeded entropy: a deterministic stream from one seed (test hosts, DSN-FRG-202).
pub struct SeededEntropy(std::sync::Mutex<([u8; 32], u64)>);

impl SeededEntropy {
    /// A stream from `seed`.
    pub fn new(seed: [u8; 32]) -> SeededEntropy {
        SeededEntropy(std::sync::Mutex::new((seed, 0)))
    }
}

impl Entropy for SeededEntropy {
    fn fill(&self, buf: &mut [u8]) -> Result<(), BpaError> {
        use sha2::{Digest, Sha256};
        let mut g = self
            .0
            .lock()
            .map_err(|_| BpaError::new("NOD.STORAGE_UNAVAILABLE", "entropy poisoned"))?;
        for chunk in buf.chunks_mut(32) {
            let mut h = Sha256::new();
            h.update(b"ubos.seeded-entropy.v1\0");
            h.update(g.0);
            h.update(g.1.to_be_bytes());
            g.1 += 1;
            let d = h.finalize();
            chunk.copy_from_slice(&d[..chunk.len()]);
        }
        Ok(())
    }
}

/// Entropy from the operating system.
pub struct OsEntropy;

impl Entropy for OsEntropy {
    fn fill(&self, buf: &mut [u8]) -> Result<(), BpaError> {
        getrandom::getrandom(buf)
            .map_err(|e| BpaError::new("NOD.STORAGE_UNAVAILABLE", e.to_string()))
    }
}

/// The system clock.
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> String {
        ubos_types::time::format_instant(&chrono::DateTime::<chrono::Utc>::from(
            std::time::SystemTime::now(),
        ))
    }
}

/// No connectors: every call is `LOGIC.CONNECTOR_UNAVAILABLE`.
pub struct NoConnectors;

impl Connectors for NoConnectors {
    fn call(&self, connector: &str, _operation: &str, _request: &Value) -> Result<Value, BpaError> {
        Err(BpaError::new(
            "LOGIC.CONNECTOR_UNAVAILABLE",
            format!("no connector {connector} is registered"),
        ))
    }
}

/// No model provider: every call is `AI.PROVIDER_UNAVAILABLE`.
pub struct NoModels;

impl Models for NoModels {
    fn ask(&self, _request: &Value) -> Result<Value, BpaError> {
        Err(BpaError::new(
            "AI.PROVIDER_UNAVAILABLE",
            "no model provider is configured",
        ))
    }
}

/// Released effects, jobs and telemetry kept in memory (test hosts).
#[derive(Default)]
pub struct Recorder {
    /// Released effects in order.
    pub effects: std::sync::Mutex<Vec<Value>>,
    /// Enqueued jobs in order.
    pub jobs: std::sync::Mutex<Vec<Value>>,
    /// Emitted telemetry events in order.
    pub events: std::sync::Mutex<Vec<Value>>,
}

impl OutboxSink for Recorder {
    fn release(&self, effects: &[Value]) -> Result<(), BpaError> {
        if let Ok(mut g) = self.effects.lock() {
            g.extend(effects.iter().cloned());
        }
        Ok(())
    }
}

impl Jobs for Recorder {
    fn enqueue(&self, job: &Value) -> Result<String, BpaError> {
        let id = format!("job-{}", self.jobs.lock().map(|g| g.len() + 1).unwrap_or(0));
        if let Ok(mut g) = self.jobs.lock() {
            let mut j = job.clone();
            j["job_id"] = json!(id);
            g.push(j);
        }
        Ok(id)
    }
}

impl Telemetry for Recorder {
    fn emit(&self, event: &Value) {
        if let Ok(mut g) = self.events.lock() {
            g.push(event.clone());
        }
    }
}

impl Services {
    /// Deterministic services for tests: a fixed clock, seeded entropy, no connectors or
    /// models, and a recorder for effects, jobs and telemetry (DSN-FRG-202).
    pub fn deterministic(now: &str, seed: [u8; 32]) -> (Services, Arc<Recorder>) {
        let rec = Arc::new(Recorder::default());
        let s = Services {
            clock: Arc::new(FixedClock::new(now)),
            entropy: Arc::new(SeededEntropy::new(seed)),
            connectors: Arc::new(NoConnectors),
            models: Arc::new(NoModels),
            outbox: rec.clone(),
            jobs: rec.clone(),
            telemetry: rec.clone(),
        };
        (s, rec)
    }
}

// ---- the host API (CTR-001) ----

/// The execution context a host supplies (AR-007): identity parameters never come from
/// arguments (STD-CTX-002).
#[derive(Debug, Clone)]
pub struct Context {
    /// Principal DID.
    pub principal: String,
    /// Principal acted for, if any.
    pub on_behalf_of: Option<String>,
}

/// One open VAE: the engine behind the host API, with the host's services.
pub struct Vae {
    adapter: Adapter,
    services: Services,
    /// The host's releaser claims the outbox (`release_claimed`) instead of the outbox
    /// being released after every operation (DSN-NOD-201).
    claimed_release: bool,
    /// Fire due became-effective timers when the clock moves before an operation; off when
    /// a leader drives them (`tick`, DSN-NOD-208).
    auto_tick: bool,
}

impl Vae {
    /// Open a VAE over an engine with the given services; the engine reads the clock and
    /// seeds processes from the entropy of the services from now on.
    pub fn open(mut engine: Engine, services: Services) -> Vae {
        engine.services = Some(services.clone());
        Vae {
            adapter: Adapter::from_engine(engine),
            services,
            claimed_release: false,
            auto_tick: true,
        }
    }

    /// Host mode of a Server (DSN-NOD-201, -208): the host's releaser claims the outbox
    /// instead of every operation releasing it, and a leader drives the became-effective
    /// timers instead of every operation firing them.
    pub fn set_server_mode(&mut self, claimed_release: bool, auto_tick: bool) {
        self.claimed_release = claimed_release;
        self.auto_tick = auto_tick;
    }

    /// Read the clock and fire the due became-effective timers (the leader's tick);
    /// returns how many effects are pending afterwards.
    pub fn tick(&mut self) -> Result<usize, BpaError> {
        let now = self.services.clock.now();
        let e = self.adapter.engine_mut();
        e.now = now;
        e.tick()?;
        Ok(e.outbox()?["effects"].as_array().map_or(0, Vec::len))
    }

    /// One round of the releaser (DSN-NOD-201, IF-DVM-033): claim up to `n` effects for
    /// `holder` with a lease, deliver them to the host's sink and acknowledge them. A
    /// failed delivery leaves the claims to expire, so the effects are delivered again
    /// (at least once). Returns the number delivered.
    pub fn release_claimed(
        &mut self,
        holder: &str,
        n: usize,
        lease_ms: i64,
    ) -> Result<usize, BpaError> {
        let now = self.services.clock.now();
        let now_ms = ubos_types::time::parse_instant(&now)
            .map(|t| t.timestamp_millis())
            .unwrap_or_default();
        let e = self.adapter.engine_mut();
        e.now = now;
        let rows = e.outbox_claim(
            &json!({"holder": holder, "n": n, "lease_ms": lease_ms, "now_ms": now_ms}),
        )?;
        let mut effects: Vec<Value> = rows["rows"].as_array().cloned().unwrap_or_default();
        if effects.is_empty() {
            return Ok(0);
        }
        for f in effects.iter_mut() {
            if let Some(m) = f.as_object_mut() {
                m.remove("attempts");
            }
        }
        self.services.outbox.release(&effects)?;
        let ids: Vec<Value> = effects.iter().map(|e| e["effect_id"].clone()).collect();
        self.adapter.engine_mut().ack(&Value::Array(ids))?;
        Ok(effects.len())
    }

    /// The services.
    pub fn services(&self) -> &Services {
        &self.services
    }

    /// Replace the services (a test host swapping its clock or connectors).
    pub fn set_services(&mut self, services: Services) {
        self.adapter.engine_mut().services = Some(services.clone());
        self.services = services;
    }

    /// The engine (verifiers and suites).
    pub fn engine_mut(&mut self) -> &mut Engine {
        self.adapter.engine_mut()
    }

    /// Read the clock, fire due timers, run one operation and release the outbox.
    pub fn call(&mut self, op: &str, input: &Value) -> Result<Value, BpaError> {
        let now = self.services.clock.now();
        let auto_tick = self.auto_tick;
        let e = self.adapter.engine_mut();
        if e.now != now {
            e.now = now;
            if auto_tick {
                e.tick()?;
            }
        }
        let started = std::time::Instant::now();
        let out = self.adapter.execute(op, input);
        self.services.telemetry.emit(&json!({
            "name": "dvm.operation", "op": op,
            "duration_us": started.elapsed().as_micros() as u64,
            "code": out.as_ref().err().map(|e| e.code),
        }));
        let out = out?;
        if !self.claimed_release {
            self.release_outbox()?;
        }
        Ok(out)
    }

    /// Release the pending effects to the host (`outbox.release`) and acknowledge them.
    pub fn release_outbox(&mut self) -> Result<usize, BpaError> {
        let pending = self.adapter.engine_mut().outbox()?;
        let effects: Vec<Value> = pending["effects"].as_array().cloned().unwrap_or_default();
        if effects.is_empty() {
            return Ok(0);
        }
        self.services.outbox.release(&effects)?;
        let ids: Vec<Value> = effects.iter().map(|e| e["effect_id"].clone()).collect();
        self.adapter.engine_mut().ack(&Value::Array(ids))?;
        Ok(effects.len())
    }

    fn with_ctx(ctx: &Context, mut input: Value) -> Value {
        input["principal"] = json!(ctx.principal);
        if let Some(o) = &ctx.on_behalf_of {
            input["on_behalf_of"] = json!(o);
        }
        input
    }

    /// `begin_process(ctx)`: a recorded process for the commits and invocations that follow
    /// (`{process_id, kind}`).
    pub fn begin_process(&mut self, ctx: &Context, kind: &str) -> Result<Value, BpaError> {
        let e = self.adapter.engine_mut();
        let mut next = e.next_process;
        let p = crate::versioning::process(
            e.store.as_mut(),
            Some(&json!({"kind": kind, "author": ctx.principal})),
            kind,
            &mut next,
            &ctx.principal,
        )?;
        e.next_process = next;
        // recorded now, so that a reopened VAE continues after it (STD-TXN-010)
        let mut rec = p.p.clone();
        rec["process_id"] = json!(p.id);
        rec["state"] = json!("open");
        e.store.put_process_rec(&p.id, &rec)?;
        Ok(json!({"process_id": p.id, "kind": kind}))
    }

    /// `commit`.
    pub fn commit(&mut self, ctx: &Context, input: Value) -> Result<Value, BpaError> {
        self.call("commit", &Self::with_ctx(ctx, input))
    }

    /// `read` (an object) or `read_ledger` when the input names a ledger key.
    pub fn read(&mut self, ctx: &Context, input: Value) -> Result<Value, BpaError> {
        let op = if input.get("ledger_key").is_some() {
            "read_ledger"
        } else {
            "read"
        };
        self.call(op, &Self::with_ctx(ctx, input))
    }

    /// `query` (STD-EXPR-011).
    pub fn query(&mut self, ctx: &Context, input: Value) -> Result<Value, BpaError> {
        self.call("query", &Self::with_ctx(ctx, input))
    }

    /// `invoke_port`: execute a port or a logic function as a process (STD-CTX-001).
    pub fn invoke_port(&mut self, ctx: &Context, input: Value) -> Result<Value, BpaError> {
        self.call("execute", &Self::with_ctx(ctx, input))
    }

    /// `match`: run matching rules over two ledger sides and, with `commit`, append the
    /// match records (STD-KIND-027, -028; DSN-DVM-445).
    pub fn match_entries(&mut self, ctx: &Context, input: Value) -> Result<Value, BpaError> {
        self.call("match", &Self::with_ctx(ctx, input))
    }

    /// `unmatch`: undo a match by a superseding record (STD-KIND-028).
    pub fn unmatch(&mut self, ctx: &Context, input: Value) -> Result<Value, BpaError> {
        self.call("unmatch", &Self::with_ctx(ctx, input))
    }

    /// `ingest`: append the lines of a delivered statement, each line once (DSN-DVM-446).
    pub fn ingest(&mut self, ctx: &Context, input: Value) -> Result<Value, BpaError> {
        self.call("ingest", &Self::with_ctx(ctx, input))
    }

    /// `close_period`: close a period in `closing` — the period becomes `closed`, a close
    /// artefact records the balances and a signed tag names the closing commit
    /// (STD-KIND-026; DSN-DVM-442, -443).
    pub fn close_period(&mut self, ctx: &Context, input: Value) -> Result<Value, BpaError> {
        self.call("close_period", &Self::with_ctx(ctx, input))
    }

    /// `reopen_period`: reopen a closed period with a reason; its close artefacts stay
    /// (STD-KIND-025; DSN-DVM-444).
    pub fn reopen_period(&mut self, ctx: &Context, input: Value) -> Result<Value, BpaError> {
        self.call("reopen_period", &Self::with_ctx(ctx, input))
    }

    /// `pending_change`: a pending change of a deferred commit as it is now — expired
    /// when its expiry passed, invalidated when its bases moved (STD-TXN-060; IF-DVM-028).
    pub fn pending_change(&mut self, input: Value) -> Result<Value, BpaError> {
        self.call("pending_change", &input)
    }

    /// `pending_changes`: the pending changes of a state, a branch or a requester, in
    /// order of creation (DSN-DVM-550).
    pub fn pending_changes(&mut self, input: Value) -> Result<Value, BpaError> {
        self.call("pending_changes", &input)
    }

    /// `approve`: record the approval or the rejection of `approver` on a pending change;
    /// the approval that completes its requirements applies the change in a new process,
    /// after re-validation at the head of the branch (STD-TXN-060; DSN-DVM-551).
    pub fn approve(&mut self, input: Value) -> Result<Value, BpaError> {
        self.call("approve", &input)
    }

    /// `withdraw_pending_change`: the requester takes a pending change back
    /// (UBS-SYS-DVM-05 §2).
    pub fn withdraw_pending_change(
        &mut self,
        ctx: &Context,
        input: Value,
    ) -> Result<Value, BpaError> {
        self.call("withdraw_pending_change", &Self::with_ctx(ctx, input))
    }

    /// `reassign_pending_change`: a named approver who has not decided passes its place
    /// in the requirements of a pending change to another principal (STD-LGS-041 since
    /// BPA 1.0-rc12).
    pub fn reassign_pending_change(
        &mut self,
        ctx: &Context,
        input: Value,
    ) -> Result<Value, BpaError> {
        self.call("reassign_pending_change", &Self::with_ctx(ctx, input))
    }

    /// `declare_projection`: declare a balance projection of a ledger class — its group-by
    /// fields, its summed amounts and its mode (FR-LEDG-031; DSN-DVM-420; PH-2 step 3e).
    pub fn declare_projection(&mut self, input: Value) -> Result<Value, BpaError> {
        self.call("declare_projection", &input)
    }

    /// `drop_projection`: withdraw a declaration and its derived rows.
    pub fn drop_projection(&mut self, input: Value) -> Result<Value, BpaError> {
        self.call("drop_projection", &input)
    }

    /// `projections`: the declarations with their watermark and lag per branch
    /// (FR-LEDG-033).
    pub fn projections(&mut self, input: Value) -> Result<Value, BpaError> {
        self.call("projections", &input)
    }

    /// `balance`: read a projection at a valid-time and transaction-time coordinate; the
    /// answer names the commit it reflects (FR-LEDG-031, -033; DSN-DVM-420).
    pub fn balance(&mut self, input: Value) -> Result<Value, BpaError> {
        self.call("balance", &input)
    }

    /// `rebuild_projection`: rebuild a projection from the entries of a branch, or of every
    /// branch (FR-ANL-021; DSN-DVM-423); the refresh step of an asynchronous projection.
    pub fn rebuild_projection(&mut self, input: Value) -> Result<Value, BpaError> {
        self.call("rebuild_projection", &input)
    }

    /// `checkpoint_projections`: write the due balance checkpoints (DSN-DVM-421); a host
    /// background task.
    pub fn checkpoint_projections(&mut self, input: Value) -> Result<Value, BpaError> {
        self.call("checkpoint_projections", &input)
    }

    /// `verify_projections`: compare the projections with a recomputation from the entries
    /// (DSN-DVM-423).
    pub fn verify_projections(&mut self, input: Value) -> Result<Value, BpaError> {
        self.call("verify_projections", &input)
    }

    /// `restate`: re-run the processes behind the impact set of a correcting commit on a
    /// correction branch, in a re-evaluation mode, and report the changes and the
    /// compensation proposals (STD-TIME-041, -042; DSN-DVM-322, -323).
    pub fn restate(&mut self, ctx: &Context, input: Value) -> Result<Value, BpaError> {
        self.call("restate", &Self::with_ctx(ctx, input))
    }

    /// `simulate`: re-run the historical port calls of a window on sandbox branches with
    /// the candidate rules of a source branch, within a budget, and store the run
    /// (STD-LGS-044; DSN-DVM-760…762). No effect is released and no connector is called.
    pub fn simulate(&mut self, ctx: &Context, input: Value) -> Result<Value, BpaError> {
        self.call("simulate", &Self::with_ctx(ctx, input))
    }

    /// `simulation_diff`: the objects and entries the re-runs of a stored simulation run
    /// wrote differently from the historical processes (DSN-DVM-761).
    pub fn simulation_diff(&mut self, input: Value) -> Result<Value, BpaError> {
        self.call("simulation_diff", &input)
    }

    /// `rule_impact`: the number of current objects, by class, whose effective
    /// declarations the candidate rules of a branch would change (DSN-DVM-763).
    pub fn rule_impact(&mut self, input: Value) -> Result<Value, BpaError> {
        self.call("rule_impact", &input)
    }

    /// `merge`.
    pub fn merge(&mut self, ctx: &Context, input: Value) -> Result<Value, BpaError> {
        self.call("merge", &Self::with_ctx(ctx, input))
    }

    /// `preview`: a merge preview.
    pub fn preview(&mut self, ctx: &Context, input: Value) -> Result<Value, BpaError> {
        self.call("merge_preview", &Self::with_ctx(ctx, input))
    }

    /// `replay` of a recorded process (STD-CTX-012).
    pub fn replay(&mut self, process_id: &str) -> Result<Value, BpaError> {
        self.call("replay", &json!({"process_id": process_id}))
    }

    /// `export`: the portable archive (STD-PROOF-070).
    pub fn export(&mut self) -> Result<Value, BpaError> {
        self.call("export_archive", &json!({}))
    }

    /// `import` of a portable archive into this empty VAE.
    pub fn import(&mut self, archive: &Value) -> Result<Value, BpaError> {
        self.call("import_archive", &json!({"archive": archive}))
    }

    /// `verify`: the verification gate of a logic asset (STD-CTX-023).
    pub fn verify(&mut self, input: Value) -> Result<Value, BpaError> {
        self.call("verify_asset", &input)
    }

    /// `view`: the view payload of an object or of a class form for the principal
    /// (DSN-DVM-920…922; step 13c).
    pub fn view(&mut self, ctx: &Context, input: Value) -> Result<Value, BpaError> {
        self.call("view", &Self::with_ctx(ctx, input))
    }

    /// `audit`: the audit trail of an object (FR-AUD-011; step 13c).
    pub fn audit(&mut self, ctx: &Context, input: Value) -> Result<Value, BpaError> {
        self.call("audit", &Self::with_ctx(ctx, input))
    }

    /// `changes`: a change query over a branch (FR-QRY-051; step 13c).
    pub fn changes(&mut self, ctx: &Context, input: Value) -> Result<Value, BpaError> {
        self.call("changes", &Self::with_ctx(ctx, input))
    }

    /// `transitions`: a transition query over a branch (FR-QRY-052; step 13c).
    pub fn transitions(&mut self, ctx: &Context, input: Value) -> Result<Value, BpaError> {
        self.call("transitions", &Self::with_ctx(ctx, input))
    }

    /// `security_log`: the entries of the hash-chained security log (FR-AUD-012).
    pub fn security_log(&mut self, input: Value) -> Result<Value, BpaError> {
        self.call("security_log", &input)
    }

    /// `explain`: the history of an object and, when a process is named, its lineage.
    pub fn explain(&mut self, input: Value) -> Result<Value, BpaError> {
        let mut out = json!({});
        if input.get("object_id").is_some() {
            out["history"] = self.call("history", &input)?;
        }
        if let Some(p) = input.get("process_id") {
            out["process"] = self.call("process_info", &json!({"process_id": p}))?;
            out["lineage"] = self.call("lineage", &json!({"process_id": p}))?;
        }
        Ok(out)
    }

    /// `reflect`: the effective class, or the declarations when none is named.
    pub fn reflect(&mut self, input: Value) -> Result<Value, BpaError> {
        match input.get("class").and_then(Value::as_str) {
            Some(class) => self.call("class_at", &input).or_else(|_| {
                let e = self.adapter.engine_mut();
                e.registry.class(class).map(|c| c.to_json())
            }),
            None => Ok(json!({"classes": self.adapter.engine_mut().registry.declarations()})),
        }
    }
}

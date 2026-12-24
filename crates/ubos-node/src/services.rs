//! The host services on PostgreSQL (CTR-002): blob service, connectors with an allow-list
//! and the tenant's secrets, the event log that receives released effects, jobs with leases
//! and retries, telemetry without business data.

use crate::db::{Db, Param};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, RwLock};
use ubos_dvm::host::{Connectors, Jobs, OutboxSink, Secrets, Telemetry};
use ubos_dvm::store::physical::BlobStore;
use ubos_dvm::types::BpaError;

// ---- blob service (DSN-NOD-320, -321) ----

/// Blobs in the `blob` table of the tenant (content-addressed paths deduplicate, -321).
pub struct PgBlobs {
    db: Arc<Db>,
    tenant: String,
}

impl PgBlobs {
    /// The blob service of a tenant.
    pub fn new(db: Arc<Db>, tenant: &str) -> PgBlobs {
        PgBlobs {
            db,
            tenant: tenant.to_string(),
        }
    }

    /// Number of blobs of the tenant.
    pub fn count(&self) -> Result<u64, BpaError> {
        let rows = self.db.query(
            "SELECT count(*)::bigint AS n FROM blob WHERE tenant_id = $1::uuid",
            &[Param::Text(&self.tenant)],
        )?;
        Ok(rows.first().and_then(|r| r["n"].as_u64()).unwrap_or(0))
    }
}

impl BlobStore for PgBlobs {
    fn put(&self, path: &str, bytes: &[u8]) -> Result<(), BpaError> {
        self.db.execute(
            "INSERT INTO blob (tenant_id, path, bytes) VALUES ($1::uuid, $2, $3) ON CONFLICT DO NOTHING",
            &[Param::Text(&self.tenant), Param::Text(path), Param::Bytes(bytes)],
        )?;
        Ok(())
    }
    fn get(&self, path: &str) -> Result<Vec<u8>, BpaError> {
        let rows = self.db.query(
            "SELECT bytes FROM blob WHERE tenant_id = $1::uuid AND path = $2",
            &[Param::Text(&self.tenant), Param::Text(path)],
        )?;
        let Some(r) = rows.first() else {
            let mut e = BpaError::new("NOD.BLOB_UNAVAILABLE", format!("blob {path} missing"));
            e.details = Some(json!({"integrity": false}));
            return Err(e);
        };
        let hex = r["bytes"].as_str().unwrap_or_default();
        Ok((0..hex.len() / 2)
            .map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap_or_default())
            .collect())
    }
}

// ---- connectors (DSN-NOD-301, -302) ----

/// A connector implemented in the node: `(operation, request, secrets) -> response`.
pub type Connector =
    Arc<dyn Fn(&str, &Value, &dyn Secrets) -> Result<Value, BpaError> + Send + Sync>;

/// The registered connectors: the allow-list of the node (DSN-NOD-302). An unregistered
/// connector is `LOGIC.CONNECTOR_UNAVAILABLE`.
#[derive(Default)]
pub struct ConnectorRegistry {
    connectors: RwLock<BTreeMap<String, Connector>>,
    /// Calls made, for suites: `(connector, operation)`.
    pub calls: Mutex<Vec<(String, String)>>,
}

impl ConnectorRegistry {
    /// Register a connector under its name (`ubos://…` URIs are matched on the whole text).
    pub fn register(&self, name: &str, connector: Connector) {
        if let Ok(mut g) = self.connectors.write() {
            g.insert(name.to_string(), connector);
        }
    }

    /// Names of the registered connectors.
    pub fn names(&self) -> Vec<String> {
        self.connectors
            .read()
            .map(|g| g.keys().cloned().collect())
            .unwrap_or_default()
    }
}

/// The connectors of a node bound to one tenant's secrets.
pub struct BoundConnectors {
    /// The node's registry.
    pub registry: Arc<ConnectorRegistry>,
    /// The tenant's secrets, resolved only here (never returned to logic).
    pub secrets: Arc<dyn Secrets>,
}

impl Connectors for BoundConnectors {
    fn call(&self, connector: &str, operation: &str, request: &Value) -> Result<Value, BpaError> {
        let c = self
            .registry
            .connectors
            .read()
            .ok()
            .and_then(|g| g.get(connector).cloned())
            .ok_or_else(|| {
                BpaError::new(
                    "LOGIC.CONNECTOR_UNAVAILABLE",
                    format!("connector {connector} is not registered"),
                )
            })?;
        if let Ok(mut g) = self.registry.calls.lock() {
            g.push((connector.to_string(), operation.to_string()));
        }
        c(operation, request, self.secrets.as_ref()).map_err(|e| {
            if e.code == "LOGIC.CONNECTOR_UNAVAILABLE" || e.code == "LOGIC.CONNECTOR_ERROR" {
                e
            } else {
                let mut out = BpaError::new("LOGIC.CONNECTOR_ERROR", e.message);
                out.details = Some(json!({"code": e.code}));
                out
            }
        })
    }
}

// ---- event log (DSN-NOD-201, -202) ----

/// What an event-log query selects (DSN-NOD-202): every member optional.
#[derive(Debug, Clone, Default)]
pub struct EventFilter {
    /// Event type.
    pub type_: Option<String>,
    /// Object identifier.
    pub object_id: Option<String>,
    /// Released at or after this instant.
    pub from: Option<String>,
    /// Released before this instant.
    pub to: Option<String>,
    /// Sequence numbers after this one (paging).
    pub after: i64,
    /// At most this many (1…1,000; 100 by default).
    pub limit: i64,
}

impl EventFilter {
    fn limit(&self) -> i64 {
        if self.limit <= 0 {
            100
        } else {
            self.limit.min(1_000)
        }
    }
}

/// The event log of a VAE: the sink of the releaser, queries and the retention sweep.
pub trait EventStore: OutboxSink {
    /// Events matching a filter, by sequence number.
    fn query(&self, f: &EventFilter) -> Result<Vec<Value>, BpaError>;
    /// The retention rules `(type, days)` of the tenant (`*` for the other types).
    fn retention(&self) -> Result<Vec<(String, i64)>, BpaError>;
    /// Set (or with `None` remove) the retention of an event type.
    fn set_retention(&self, type_: &str, days: Option<i64>) -> Result<(), BpaError>;
    /// Remove the events older than their type's retention at `now` (canonical instant);
    /// returns how many were removed (FR-EVT-015, DSN-NOD-202 acceptance 1).
    fn sweep(&self, now: &str) -> Result<u64, BpaError>;
}

fn check_retention(type_: &str, days: Option<i64>) -> Result<(), BpaError> {
    if type_.is_empty() || type_.len() > 200 {
        return Err(BpaError::new(
            "MODEL.INVALID_VALUE",
            "an event type is 1 to 200 characters",
        ));
    }
    if days.is_some_and(|d| d <= 0 || d > 36_500) {
        return Err(BpaError::new("MODEL.INVALID_VALUE", "days is 1 to 36,500"));
    }
    Ok(())
}

/// The instant `days` before `now`.
fn cutoff(now: &str, days: i64) -> Result<String, BpaError> {
    let t = ubos_dvm::types::time::parse_instant(now)?;
    Ok(ubos_dvm::types::time::format_instant(
        &(t - chrono::Duration::days(days)),
    ))
}

/// Released effects of a VAE in the `event_log` table.
pub struct EventLog {
    db: Arc<Db>,
    tenant: String,
    vae: String,
}

impl EventLog {
    /// The event log of a VAE.
    pub fn new(db: Arc<Db>, tenant: &str, vae: &str) -> EventLog {
        EventLog {
            db,
            tenant: tenant.to_string(),
            vae: vae.to_string(),
        }
    }

    /// Events after `after` (sequence number), in order.
    pub fn events(&self, after: i64, limit: i64) -> Result<Vec<Value>, BpaError> {
        self.db.query(
            "SELECT seq, effect_id, type, branch, cseq, object_id, payload FROM event_log WHERE tenant_id = $1::uuid AND vae_id = $2::uuid AND seq > $3 ORDER BY seq LIMIT $4",
            &[Param::Text(&self.tenant), Param::Text(&self.vae), Param::Int(after), Param::Int(limit)],
        )
    }
}

const RELEASED_AT: &str =
    "to_char(released_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') AS released_at";

impl EventStore for EventLog {
    fn query(&self, f: &EventFilter) -> Result<Vec<Value>, BpaError> {
        let (t, o) = (
            f.type_.clone().unwrap_or_default(),
            f.object_id.clone().unwrap_or_default(),
        );
        let (from, to) = (
            f.from.clone().unwrap_or_default(),
            f.to.clone().unwrap_or_default(),
        );
        self.db.query(
            &format!("SELECT seq, effect_id, type, branch, cseq, object_id, payload, {RELEASED_AT} FROM event_log \
              WHERE tenant_id = $1::uuid AND vae_id = $2::uuid AND seq > $3 \
                AND ($4 = '' OR type = $4) AND ($5 = '' OR object_id = $5) \
                AND ($6 = '' OR released_at >= nullif($6, '')::timestamptz) \
                AND ($7 = '' OR released_at < nullif($7, '')::timestamptz) \
              ORDER BY seq LIMIT $8"),
            &[
                Param::Text(&self.tenant),
                Param::Text(&self.vae),
                Param::Int(f.after),
                Param::Text(&t),
                Param::Text(&o),
                Param::Text(&from),
                Param::Text(&to),
                Param::Int(f.limit()),
            ],
        )
    }
    fn retention(&self) -> Result<Vec<(String, i64)>, BpaError> {
        Ok(self
            .db
            .query(
                "SELECT type, days FROM event_retention WHERE tenant_id = $1::uuid ORDER BY type",
                &[Param::Text(&self.tenant)],
            )?
            .iter()
            .map(|r| {
                (
                    r["type"].as_str().unwrap_or_default().to_string(),
                    r["days"].as_i64().unwrap_or(0),
                )
            })
            .collect())
    }
    fn set_retention(&self, type_: &str, days: Option<i64>) -> Result<(), BpaError> {
        check_retention(type_, days)?;
        match days {
            Some(d) => self.db.execute(
                "INSERT INTO event_retention (tenant_id, type, days) VALUES ($1::uuid, $2, $3) ON CONFLICT (tenant_id, type) DO UPDATE SET days = EXCLUDED.days",
                &[Param::Text(&self.tenant), Param::Text(type_), Param::Int(d)],
            )?,
            None => self.db.execute(
                "DELETE FROM event_retention WHERE tenant_id = $1::uuid AND type = $2",
                &[Param::Text(&self.tenant), Param::Text(type_)],
            )?,
        };
        Ok(())
    }
    fn sweep(&self, now: &str) -> Result<u64, BpaError> {
        let rules = self.retention()?;
        let named: Vec<String> = rules
            .iter()
            .filter(|(t, _)| t != "*")
            .map(|(t, _)| t.clone())
            .collect();
        let mut removed = 0;
        for (t, days) in &rules {
            let before = cutoff(now, *days)?;
            removed += if t == "*" {
                self.db.execute(
                    "DELETE FROM event_log WHERE tenant_id = $1::uuid AND vae_id = $2::uuid AND released_at < $3::timestamptz AND NOT (type = ANY(string_to_array($4, chr(31))))",
                    &[Param::Text(&self.tenant), Param::Text(&self.vae), Param::Text(&before), Param::Text(&named.join("\u{1f}"))],
                )?
            } else {
                self.db.execute(
                    "DELETE FROM event_log WHERE tenant_id = $1::uuid AND vae_id = $2::uuid AND type = $3 AND released_at < $4::timestamptz",
                    &[Param::Text(&self.tenant), Param::Text(&self.vae), Param::Text(t), Param::Text(&before)],
                )?
            };
        }
        Ok(removed)
    }
}

/// An event log in memory (the `memory` preset, suites): the same queries and sweep.
#[derive(Default)]
pub struct MemEventLog {
    rows: Mutex<Vec<Value>>,
    retention: Mutex<BTreeMap<String, i64>>,
    fixed_now: Mutex<Option<String>>,
}

impl MemEventLog {
    /// Fix the release time stamps (suites); `None` returns to the system clock.
    pub fn set_now(&self, at: Option<&str>) {
        if let Ok(mut g) = self.fixed_now.lock() {
            *g = at.map(str::to_string);
        }
    }

    fn now(&self) -> String {
        if let Ok(g) = self.fixed_now.lock()
            && let Some(t) = g.clone()
        {
            return t;
        }
        ubos_dvm::types::time::format_instant(&chrono::DateTime::<chrono::Utc>::from(
            std::time::SystemTime::now(),
        ))
    }

    /// Every event, in order (suites).
    pub fn all(&self) -> Vec<Value> {
        self.rows.lock().map(|r| r.clone()).unwrap_or_default()
    }
}

fn mem_err() -> BpaError {
    BpaError::new("NOD.STORAGE_UNAVAILABLE", "event log lock")
}

impl OutboxSink for MemEventLog {
    fn release(&self, effects: &[Value]) -> Result<(), BpaError> {
        let now = self.now();
        let mut rows = self.rows.lock().map_err(|_| mem_err())?;
        for e in effects {
            if rows.iter().any(|r| r["effect_id"] == e["effect_id"]) {
                continue;
            }
            let seq = rows.last().and_then(|r| r["seq"].as_i64()).unwrap_or(0) + 1;
            rows.push(json!({"seq": seq, "effect_id": e["effect_id"], "type": e["type"], "branch": e["branch"],
                "cseq": e.get("cseq").cloned().unwrap_or(Value::Null), "object_id": e.get("object_id").cloned().unwrap_or(Value::Null),
                "payload": e.get("payload").cloned().unwrap_or(Value::Null), "released_at": now}));
        }
        Ok(())
    }
}

impl EventStore for MemEventLog {
    fn query(&self, f: &EventFilter) -> Result<Vec<Value>, BpaError> {
        let rows = self.rows.lock().map_err(|_| mem_err())?;
        Ok(rows
            .iter()
            .filter(|r| r["seq"].as_i64().unwrap_or(0) > f.after)
            .filter(|r| f.type_.as_ref().is_none_or(|t| r["type"] == json!(t)))
            .filter(|r| {
                f.object_id
                    .as_ref()
                    .is_none_or(|o| r["object_id"] == json!(o))
            })
            .filter(|r| {
                f.from
                    .as_ref()
                    .is_none_or(|t| r["released_at"].as_str().unwrap_or_default() >= t.as_str())
            })
            .filter(|r| {
                f.to.as_ref()
                    .is_none_or(|t| r["released_at"].as_str().unwrap_or_default() < t.as_str())
            })
            .take(f.limit() as usize)
            .cloned()
            .collect())
    }
    fn retention(&self) -> Result<Vec<(String, i64)>, BpaError> {
        Ok(self
            .retention
            .lock()
            .map_err(|_| mem_err())?
            .iter()
            .map(|(k, v)| (k.clone(), *v))
            .collect())
    }
    fn set_retention(&self, type_: &str, days: Option<i64>) -> Result<(), BpaError> {
        check_retention(type_, days)?;
        let mut r = self.retention.lock().map_err(|_| mem_err())?;
        match days {
            Some(d) => r.insert(type_.to_string(), d),
            None => r.remove(type_),
        };
        Ok(())
    }
    fn sweep(&self, now: &str) -> Result<u64, BpaError> {
        let rules = self.retention()?;
        let mut cut: BTreeMap<String, String> = BTreeMap::new();
        for (t, d) in &rules {
            cut.insert(t.clone(), cutoff(now, *d)?);
        }
        let mut rows = self.rows.lock().map_err(|_| mem_err())?;
        let before = rows.len();
        rows.retain(|r| {
            let t = r["type"].as_str().unwrap_or_default();
            let at = r["released_at"].as_str().unwrap_or_default();
            match cut.get(t).or_else(|| cut.get("*")) {
                Some(c) => at >= c.as_str(),
                None => true,
            }
        });
        Ok((before - rows.len()) as u64)
    }
}

impl OutboxSink for EventLog {
    fn release(&self, effects: &[Value]) -> Result<(), BpaError> {
        for e in effects {
            let text = |k: &str| {
                e.get(k)
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string()
            };
            let cseq = e.get("cseq").and_then(Value::as_i64).unwrap_or(0);
            let object = e
                .get("object_id")
                .and_then(Value::as_str)
                .map(str::to_string);
            let payload = e.get("payload").cloned().unwrap_or(Value::Null);
            let mut params = vec![Param::Text(&self.tenant), Param::Text(&self.vae)];
            let (effect_id, kind, branch) = (text("effect_id"), text("type"), text("branch"));
            params.push(Param::Text(&effect_id));
            params.push(Param::Text(&kind));
            params.push(Param::Text(&branch));
            params.push(Param::Int(cseq));
            let object_text = object.unwrap_or_default();
            params.push(Param::Text(&object_text));
            params.push(Param::Json(&payload));
            self.db.execute(
                "INSERT INTO event_log (tenant_id, vae_id, effect_id, type, branch, cseq, object_id, payload) VALUES ($1::uuid, $2::uuid, $3, $4, $5, $6, nullif($7, ''), $8) ON CONFLICT (tenant_id, vae_id, effect_id) DO NOTHING",
                &params,
            )?;
        }
        Ok(())
    }
}

// ---- jobs (DSN-NOD-220…-223, -229; FR-EVT-031…-034, -051…-053; steps 15b, 15c) ----

/// Failures with the same error signature after which a job is poison (FR-EVT-053,
/// DSN-NOD-223).
pub const POISON_AFTER: i64 = 3;
/// Running jobs of a tenant at once when the tenant sets no limit (FR-EVT-034).
pub const TENANT_CONCURRENCY: i64 = 16;

/// The retry policy of a job (FR-EVT-051): `max_attempts` attempts with an exponential
/// backoff from `backoff_ms`, at most `max_backoff_ms`, with jitter. The standard default
/// is 5 attempts from 1 s.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetryPolicy {
    /// Attempts in all.
    pub max_attempts: i64,
    /// The first delay.
    pub backoff_ms: i64,
    /// The longest delay.
    pub max_backoff_ms: i64,
    /// Whether delays are jittered (between half and the whole delay).
    pub jitter: bool,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        RetryPolicy {
            max_attempts: 5,
            backoff_ms: 1_000,
            max_backoff_ms: 300_000,
            jitter: true,
        }
    }
}

impl RetryPolicy {
    /// A policy from `{max_attempts?, backoff_ms?, max_backoff_ms?, jitter?}`.
    pub fn from_json(v: &Value) -> RetryPolicy {
        let d = RetryPolicy::default();
        let int = |k: &str, dv: i64, lo: i64, hi: i64| {
            v.get(k).and_then(Value::as_i64).unwrap_or(dv).clamp(lo, hi)
        };
        RetryPolicy {
            max_attempts: int("max_attempts", d.max_attempts, 1, 100),
            backoff_ms: int("backoff_ms", d.backoff_ms, 0, 3_600_000),
            max_backoff_ms: int("max_backoff_ms", d.max_backoff_ms, 0, 86_400_000),
            jitter: v.get("jitter").and_then(Value::as_bool).unwrap_or(d.jitter),
        }
    }

    /// The delay before the attempt after `attempts` failed ones.
    pub fn delay_ms(&self, attempts: i64) -> i64 {
        let exp = attempts.saturating_sub(1).clamp(0, 30) as u32;
        let base = self
            .backoff_ms
            .saturating_mul(1i64 << exp)
            .min(self.max_backoff_ms);
        if !self.jitter || base == 0 {
            return base;
        }
        let r: [u8; 2] = ubos_dvm::crypto::random_bytes().unwrap_or([0, 0]);
        let frac = f64::from(u16::from_le_bytes(r)) / f64::from(u16::MAX);
        (base as f64 * (0.5 + 0.5 * frac)) as i64
    }
}

/// The signature of an error for poison detection: its text with digits folded and cut to
/// 160 characters, so the same failure counts as one whatever its numbers.
pub fn error_signature(error: &str) -> String {
    error
        .chars()
        .map(|c| if c.is_ascii_digit() { '#' } else { c })
        .take(160)
        .collect()
}

/// What a job listing selects.
#[derive(Debug, Clone, Default)]
pub struct JobFilter {
    /// State (`queued`, `running`, `done`, `dead`, `cancelled`).
    pub state: Option<String>,
    /// Kind.
    pub kind: Option<String>,
    /// Queue.
    pub queue: Option<String>,
    /// At most this many (1…1,000; 100 by default).
    pub limit: i64,
}

/// The outcome of a failed attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failed {
    /// `queued` (retried after its delay), `dead` or `cancelled`.
    pub state: String,
    /// Whether the job is poison (the same error `POISON_AFTER` times).
    pub poison: bool,
}

/// The jobs of a VAE (the runtime hint beside the `Job` objects, DEC-076): enqueue with
/// an identifier, queue, priority, dedupe key and earliest start; claim under a lease whose
/// token fences the result (DSN-NOD-221); heartbeats; retries with backoff, poison
/// detection and dead letters; the operator actions (DSN-NOD-229, FR-EVT-052); queue pause
/// and concurrency limits per queue and tenant (FR-EVT-034); restore from an object (the
/// sweeper, FR-EVT-032). A `None` token is an unfenced write (the operator, gate 1a).
pub trait JobStore: Jobs {
    /// Claim the next ready job of one of `kinds` for `worker`: the highest priority, then
    /// the earliest start, in unpaused queues within the queue's and the tenant's limits.
    /// A job with an [`order_key`] waits for every earlier unfinished job with that key.
    fn claim(&self, kinds: &[&str], worker: &str, lease_ms: i64)
    -> Result<Option<Value>, BpaError>;
    /// Extend the lease of a running job whose token still matches.
    fn heartbeat(&self, job_id: &str, token: i64, lease_ms: i64) -> Result<bool, BpaError>;
    /// Complete a job; `false` when the token no longer holds (fenced).
    fn complete(&self, job_id: &str, token: Option<i64>, result: &Value) -> Result<bool, BpaError>;
    /// Fail an attempt: requeue after `retry_ms`, or `dead` when the attempts are spent,
    /// the error repeats `POISON_AFTER` times or `final_` is set, or `cancelled` when an
    /// operator asked for it; `None` when fenced.
    fn fail(
        &self,
        job_id: &str,
        token: Option<i64>,
        error: &str,
        retry_ms: i64,
        final_: bool,
    ) -> Result<Option<Failed>, BpaError>;
    /// A job.
    fn job(&self, job_id: &str) -> Result<Option<Value>, BpaError>;
    /// Jobs by filter, newest first.
    fn list(&self, f: &JobFilter) -> Result<Vec<Value>, BpaError>;
    /// Re-drive a dead or cancelled job: queued now with a fresh attempt budget.
    fn retry(&self, job_id: &str) -> Result<bool, BpaError>;
    /// Cancel a queued or dead job at once, or ask a running one to stop (its attempt ends
    /// as `cancelled`); returns whether anything changed.
    fn cancel(&self, job_id: &str) -> Result<bool, BpaError>;
    /// End a running job whose cancellation was asked (fenced by the token).
    fn finish_cancelled(&self, job_id: &str, token: i64) -> Result<bool, BpaError>;
    /// Add an operator's note.
    fn annotate(&self, job_id: &str, by: &str, text: &str) -> Result<bool, BpaError>;
    /// Change a job's priority.
    fn reprioritise(&self, job_id: &str, priority: i64) -> Result<bool, BpaError>;
    /// The queues with their settings and counts by state.
    fn queues(&self) -> Result<Vec<Value>, BpaError>;
    /// Pause or resume a queue, or set (`Some(None)` clears) its concurrency limit.
    fn set_queue(
        &self,
        queue: &str,
        paused: Option<bool>,
        concurrency: Option<Option<i64>>,
    ) -> Result<(), BpaError>;
    /// Set (`None` clears) the tenant's concurrency limit.
    fn set_tenant_limit(&self, concurrency: Option<i64>) -> Result<(), BpaError>;
    /// Insert the row of a job object that has none (the sweeper); `true` when inserted.
    fn restore(&self, job: &Value) -> Result<bool, BpaError>;
    /// The identifiers of the jobs that have a row (the sweeper reads only the others).
    fn ids(&self) -> Result<std::collections::HashSet<String>, BpaError>;
}

fn job_spec(job: &Value) -> (String, String, Value, i64, String, String, i64, i64) {
    let text = |k: &str, d: &str| job.get(k).and_then(Value::as_str).unwrap_or(d).to_string();
    (
        job.get("job_id")
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_default(),
        text("kind", "job"),
        job.get("payload").cloned().unwrap_or(json!({})),
        job.get("max_attempts").and_then(Value::as_i64).unwrap_or(3),
        text("dedupe_key", ""),
        text("queue", "default"),
        job.get("priority").and_then(Value::as_i64).unwrap_or(0),
        job.get("delay_ms")
            .and_then(Value::as_i64)
            .unwrap_or(0)
            .max(0),
    )
}

/// The order key of a job (DSN-NOD-201, DEC-132 item 2): the member `order_key` of its
/// specification when it has one, else, for the delivery of an event of an object,
/// `<subscription>:<object>`; `None` for every other job. Jobs with one key run in the
/// order they were enqueued: a queued one is not claimed while an earlier one is queued or
/// running, whoever holds its lease.
pub fn order_key(job: &Value) -> Option<String> {
    if let Some(k) = job.get("order_key").and_then(Value::as_str) {
        return Some(k.to_string()).filter(|k| !k.is_empty());
    }
    if job.get("kind").and_then(Value::as_str) != Some("delivery") {
        return None;
    }
    let p = &job["payload"];
    let sub = p["subscription"].as_str().filter(|s| !s.is_empty())?;
    let object = p["event"]["object_id"].as_str().filter(|s| !s.is_empty())?;
    Some(format!("{sub}:{object}"))
}

const JOB_COLUMNS: &str = "job_id::text AS job_id, kind, queue, priority, payload, state, attempts, max_attempts, worker, lease_token, result, error, poison, cancel_requested, dedupe_key, annotations, \
    to_char(not_before AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') AS not_before, \
    to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') AS created_at";

/// Jobs of a VAE in the `job` table.
pub struct JobQueue {
    db: Arc<Db>,
    tenant: String,
    vae: String,
}

impl JobQueue {
    /// The jobs of a VAE.
    pub fn new(db: Arc<Db>, tenant: &str, vae: &str) -> JobQueue {
        JobQueue {
            db,
            tenant: tenant.to_string(),
            vae: vae.to_string(),
        }
    }

    /// Claim the next ready job of any kind for `worker` under a lease of `lease_seconds`
    /// (gate 1a).
    pub fn claim(&self, worker: &str, lease_seconds: i64) -> Result<Option<Value>, BpaError> {
        let kinds: Vec<String> = self
            .db
            .query(
                "SELECT DISTINCT kind FROM job WHERE tenant_id = $1::uuid AND vae_id = $2::uuid",
                &[Param::Text(&self.tenant), Param::Text(&self.vae)],
            )?
            .iter()
            .filter_map(|r| r["kind"].as_str().map(str::to_string))
            .collect();
        let k: Vec<&str> = kinds.iter().map(String::as_str).collect();
        JobStore::claim(self, &k, worker, lease_seconds * 1000)
    }

    /// Complete a job (unfenced, gate 1a).
    pub fn complete(&self, job_id: &str, result: &Value) -> Result<(), BpaError> {
        JobStore::complete(self, job_id, None, result).map(|_| ())
    }

    /// Fail an attempt with no delay (gate 1a): requeued, or dead when spent.
    pub fn fail(&self, job_id: &str, error: &str) -> Result<String, BpaError> {
        Ok(JobStore::fail(self, job_id, None, error, 0, false)?
            .map(|f| f.state)
            .unwrap_or_default())
    }

    /// A job.
    pub fn job(&self, job_id: &str) -> Result<Option<Value>, BpaError> {
        JobStore::job(self, job_id)
    }

    fn params<'a>(&'a self, rest: Vec<Param<'a>>) -> Vec<Param<'a>> {
        let mut p = vec![Param::Text(&self.tenant), Param::Text(&self.vae)];
        p.extend(rest);
        p
    }
}

fn token_text(t: Option<i64>) -> i64 {
    t.unwrap_or(-1)
}

impl JobStore for JobQueue {
    fn claim(
        &self,
        kinds: &[&str],
        worker: &str,
        lease_ms: i64,
    ) -> Result<Option<Value>, BpaError> {
        let k = kinds.join(",");
        let rows = self.db.query(
            &format!("UPDATE job SET state = 'running', worker = $3, attempts = attempts + 1, lease_token = lease_token + 1, \
               lease_until = now() + make_interval(secs => $4::bigint / 1000.0), heartbeat_at = now(), updated_at = now() \
             WHERE (tenant_id, job_id) = (SELECT j.tenant_id, j.job_id FROM job j \
               WHERE j.tenant_id = $1::uuid AND j.vae_id = $2::uuid AND j.kind = ANY(string_to_array($5, ',')) \
                 AND ((j.state = 'queued' AND j.not_before <= now()) OR (j.state = 'running' AND j.lease_until < now())) \
                 AND NOT EXISTS (SELECT 1 FROM job_queue q WHERE q.tenant_id = j.tenant_id AND q.vae_id = j.vae_id AND q.queue = j.queue AND q.paused) \
                 AND (j.order_key IS NULL OR NOT EXISTS (SELECT 1 FROM job e WHERE e.tenant_id = j.tenant_id AND e.vae_id = j.vae_id \
                     AND e.order_key = j.order_key AND e.seq < j.seq AND e.state IN ('queued', 'running'))) \
                 AND (SELECT count(*) FROM job r WHERE r.tenant_id = j.tenant_id AND r.vae_id = j.vae_id AND r.queue = j.queue AND r.state = 'running' AND r.lease_until > now()) \
                     < coalesce((SELECT q.concurrency FROM job_queue q WHERE q.tenant_id = j.tenant_id AND q.vae_id = j.vae_id AND q.queue = j.queue), 1000000) \
                 AND (SELECT count(*) FROM job r WHERE r.tenant_id = j.tenant_id AND r.state = 'running' AND r.lease_until > now()) \
                     < coalesce((SELECT t.concurrency FROM job_tenant t WHERE t.tenant_id = j.tenant_id), $6) \
               ORDER BY j.priority DESC, j.not_before, j.created_at, j.seq LIMIT 1 FOR UPDATE OF j SKIP LOCKED) \
             RETURNING {JOB_COLUMNS}"),
            &self.params(vec![Param::Text(worker), Param::Int(lease_ms), Param::Text(&k), Param::Int(TENANT_CONCURRENCY)]),
        )?;
        Ok(rows.into_iter().next())
    }

    fn heartbeat(&self, job_id: &str, token: i64, lease_ms: i64) -> Result<bool, BpaError> {
        let n = self.db.execute(
            "UPDATE job SET lease_until = now() + make_interval(secs => $4::bigint / 1000.0), heartbeat_at = now() \
             WHERE tenant_id = $1::uuid AND vae_id = $2::uuid AND job_id = $5::uuid AND state = 'running' AND lease_token = $3",
            &self.params(vec![Param::Int(token), Param::Int(lease_ms), Param::Text(job_id)]),
        )?;
        Ok(n == 1)
    }

    fn complete(&self, job_id: &str, token: Option<i64>, result: &Value) -> Result<bool, BpaError> {
        let n = self.db.execute(
            "UPDATE job SET state = 'done', result = $4, error = NULL, lease_until = NULL, updated_at = now() \
             WHERE tenant_id = $1::uuid AND vae_id = $2::uuid AND job_id = $3::uuid AND ($5 = -1 OR (lease_token = $5 AND state = 'running'))",
            &self.params(vec![Param::Text(job_id), Param::Json(result), Param::Int(token_text(token))]),
        )?;
        Ok(n == 1)
    }

    fn fail(
        &self,
        job_id: &str,
        token: Option<i64>,
        error: &str,
        retry_ms: i64,
        final_: bool,
    ) -> Result<Option<Failed>, BpaError> {
        let sig = error_signature(error);
        let rows = self.db.query(
            "UPDATE job SET \
               signature_count = CASE WHEN error_signature = $5 THEN signature_count + 1 ELSE 1 END, \
               poison = (CASE WHEN error_signature = $5 THEN signature_count + 1 ELSE 1 END) >= $8, \
               state = CASE WHEN $7 = 'true' OR attempts >= max_attempts OR (CASE WHEN error_signature = $5 THEN signature_count + 1 ELSE 1 END) >= $8 THEN 'dead' \
                            WHEN cancel_requested THEN 'cancelled' ELSE 'queued' END, \
               error_signature = $5, error = $4, lease_until = NULL, \
               not_before = now() + make_interval(secs => $6::bigint / 1000.0), updated_at = now() \
             WHERE tenant_id = $1::uuid AND vae_id = $2::uuid AND job_id = $3::uuid AND ($9 = -1 OR (lease_token = $9 AND state = 'running')) \
             RETURNING state, poison",
            &self.params(vec![
                Param::Text(job_id),
                Param::Text(error),
                Param::Text(&sig),
                Param::Int(retry_ms),
                Param::Text(if final_ { "true" } else { "false" }),
                Param::Int(POISON_AFTER),
                Param::Int(token_text(token)),
            ]),
        )?;
        Ok(rows.first().map(|r| Failed {
            state: r["state"].as_str().unwrap_or_default().to_string(),
            poison: r["poison"].as_bool().unwrap_or(false),
        }))
    }

    fn job(&self, job_id: &str) -> Result<Option<Value>, BpaError> {
        let rows = self.db.query(
            &format!("SELECT {JOB_COLUMNS} FROM job WHERE tenant_id = $1::uuid AND vae_id = $2::uuid AND job_id = $3::uuid"),
            &self.params(vec![Param::Text(job_id)]),
        )?;
        Ok(rows.into_iter().next())
    }

    fn list(&self, f: &JobFilter) -> Result<Vec<Value>, BpaError> {
        let (st, k, q) = (
            f.state.clone().unwrap_or_default(),
            f.kind.clone().unwrap_or_default(),
            f.queue.clone().unwrap_or_default(),
        );
        let limit = if f.limit <= 0 {
            100
        } else {
            f.limit.min(1_000)
        };
        self.db.query(
            &format!("SELECT {JOB_COLUMNS} FROM job WHERE tenant_id = $1::uuid AND vae_id = $2::uuid \
              AND ($3 = '' OR state = $3) AND ($4 = '' OR kind = $4) AND ($5 = '' OR queue = $5) ORDER BY created_at DESC LIMIT $6"),
            &self.params(vec![Param::Text(&st), Param::Text(&k), Param::Text(&q), Param::Int(limit)]),
        )
    }

    fn retry(&self, job_id: &str) -> Result<bool, BpaError> {
        let n = self.db.execute(
            "UPDATE job SET state = 'queued', attempts = 0, not_before = now(), lease_until = NULL, signature_count = 0, \
               poison = false, cancel_requested = false, updated_at = now() \
             WHERE tenant_id = $1::uuid AND vae_id = $2::uuid AND job_id = $3::uuid AND state IN ('dead', 'cancelled')",
            &self.params(vec![Param::Text(job_id)]),
        )?;
        Ok(n == 1)
    }

    fn cancel(&self, job_id: &str) -> Result<bool, BpaError> {
        let n = self.db.execute(
            "UPDATE job SET state = CASE WHEN state = 'running' THEN 'running' ELSE 'cancelled' END, \
               cancel_requested = (state = 'running'), updated_at = now() \
             WHERE tenant_id = $1::uuid AND vae_id = $2::uuid AND job_id = $3::uuid AND state IN ('queued', 'dead', 'running')",
            &self.params(vec![Param::Text(job_id)]),
        )?;
        Ok(n == 1)
    }

    fn finish_cancelled(&self, job_id: &str, token: i64) -> Result<bool, BpaError> {
        let n = self.db.execute(
            "UPDATE job SET state = 'cancelled', lease_until = NULL, updated_at = now() \
             WHERE tenant_id = $1::uuid AND vae_id = $2::uuid AND job_id = $3::uuid AND state = 'running' AND lease_token = $4",
            &self.params(vec![Param::Text(job_id), Param::Int(token)]),
        )?;
        Ok(n == 1)
    }

    fn annotate(&self, job_id: &str, by: &str, text: &str) -> Result<bool, BpaError> {
        let note = json!([{"at": ubos_dvm::types::time::format_instant(&chrono::DateTime::<chrono::Utc>::from(std::time::SystemTime::now())), "by": by, "text": text}]);
        let n = self.db.execute(
            "UPDATE job SET annotations = annotations || $4, updated_at = now() WHERE tenant_id = $1::uuid AND vae_id = $2::uuid AND job_id = $3::uuid",
            &self.params(vec![Param::Text(job_id), Param::Json(&note)]),
        )?;
        Ok(n == 1)
    }

    fn reprioritise(&self, job_id: &str, priority: i64) -> Result<bool, BpaError> {
        let n = self.db.execute(
            "UPDATE job SET priority = $4, updated_at = now() WHERE tenant_id = $1::uuid AND vae_id = $2::uuid AND job_id = $3::uuid",
            &self.params(vec![Param::Text(job_id), Param::Int(priority)]),
        )?;
        Ok(n == 1)
    }

    fn queues(&self) -> Result<Vec<Value>, BpaError> {
        self.db.query(
            "SELECT q.queue, coalesce(c.paused, false) AS paused, c.concurrency, \
               count(*) FILTER (WHERE j.state = 'queued')::bigint AS queued, \
               count(*) FILTER (WHERE j.state = 'running')::bigint AS running, \
               count(*) FILTER (WHERE j.state = 'dead')::bigint AS dead \
             FROM (SELECT queue FROM job WHERE tenant_id = $1::uuid AND vae_id = $2::uuid \
                   UNION SELECT queue FROM job_queue WHERE tenant_id = $1::uuid AND vae_id = $2::uuid) q \
             LEFT JOIN job_queue c ON c.tenant_id = $1::uuid AND c.vae_id = $2::uuid AND c.queue = q.queue \
             LEFT JOIN job j ON j.tenant_id = $1::uuid AND j.vae_id = $2::uuid AND j.queue = q.queue \
             GROUP BY q.queue, c.paused, c.concurrency ORDER BY q.queue",
            &self.params(vec![]),
        )
    }

    fn set_queue(
        &self,
        queue: &str,
        paused: Option<bool>,
        concurrency: Option<Option<i64>>,
    ) -> Result<(), BpaError> {
        self.db.execute(
            "INSERT INTO job_queue (tenant_id, vae_id, queue) VALUES ($1::uuid, $2::uuid, $3) ON CONFLICT DO NOTHING",
            &self.params(vec![Param::Text(queue)]),
        )?;
        if let Some(p) = paused {
            self.db.execute(
                "UPDATE job_queue SET paused = ($4 = 'true') WHERE tenant_id = $1::uuid AND vae_id = $2::uuid AND queue = $3",
                &self.params(vec![Param::Text(queue), Param::Text(if p { "true" } else { "false" })]),
            )?;
        }
        if let Some(c) = concurrency {
            self.db.execute(
                "UPDATE job_queue SET concurrency = nullif($4, 0) WHERE tenant_id = $1::uuid AND vae_id = $2::uuid AND queue = $3",
                &self.params(vec![Param::Text(queue), Param::Int(c.unwrap_or(0).max(0))]),
            )?;
        }
        Ok(())
    }

    fn set_tenant_limit(&self, concurrency: Option<i64>) -> Result<(), BpaError> {
        match concurrency {
            Some(c) => self.db.execute(
                "INSERT INTO job_tenant (tenant_id, concurrency) VALUES ($1::uuid, $2) ON CONFLICT (tenant_id) DO UPDATE SET concurrency = EXCLUDED.concurrency",
                &[Param::Text(&self.tenant), Param::Int(c.max(1))],
            )?,
            None => self.db.execute("DELETE FROM job_tenant WHERE tenant_id = $1::uuid", &[Param::Text(&self.tenant)])?,
        };
        Ok(())
    }

    fn ids(&self) -> Result<std::collections::HashSet<String>, BpaError> {
        let rows = self.db.query(
            "SELECT job_id::text AS id FROM job WHERE tenant_id = $1::uuid AND vae_id = $2::uuid",
            &self.params(vec![]),
        )?;
        Ok(rows
            .iter()
            .filter_map(|r| r["id"].as_str().map(str::to_string))
            .collect())
    }
    fn restore(&self, job: &Value) -> Result<bool, BpaError> {
        let (id, kind, payload, max, dedupe, queue, priority, _) = job_spec(job);
        let attempts = job.get("attempts").and_then(Value::as_i64).unwrap_or(0);
        let order = order_key(job).unwrap_or_default();
        let n = self.db.execute(
            "INSERT INTO job (tenant_id, job_id, vae_id, kind, payload, max_attempts, attempts, dedupe_key, queue, priority, order_key) \
             VALUES ($1::uuid, $3::uuid, $2::uuid, $4, $5, $6, $7, nullif($8, ''), $9, $10, nullif($11, '')) ON CONFLICT DO NOTHING",
            &self.params(vec![Param::Text(&id), Param::Text(&kind), Param::Json(&payload), Param::Int(max), Param::Int(attempts), Param::Text(&dedupe), Param::Text(&queue), Param::Int(priority), Param::Text(&order)]),
        )?;
        Ok(n == 1)
    }
}

impl Jobs for JobQueue {
    fn enqueue(&self, job: &Value) -> Result<String, BpaError> {
        let (id, kind, payload, max, dedupe, queue, priority, delay) = job_spec(job);
        let id = if id.is_empty() { crate::uuid()? } else { id };
        let order = order_key(job).unwrap_or_default();
        let rows = self.db.query(
            "INSERT INTO job (tenant_id, job_id, vae_id, kind, payload, max_attempts, dedupe_key, queue, priority, not_before, order_key) \
             VALUES ($1::uuid, $3::uuid, $2::uuid, $4, $5, $6, nullif($7, ''), $8, $9, now() + make_interval(secs => $10::bigint / 1000.0), nullif($11, '')) \
             ON CONFLICT DO NOTHING RETURNING job_id::text AS job_id",
            &self.params(vec![Param::Text(&id), Param::Text(&kind), Param::Json(&payload), Param::Int(max), Param::Text(&dedupe), Param::Text(&queue), Param::Int(priority), Param::Int(delay), Param::Text(&order)]),
        )?;
        if rows.is_empty() && !dedupe.is_empty() {
            // a job with this dedupe key exists: its identifier
            let r = self.db.query(
                "SELECT job_id::text AS job_id FROM job WHERE tenant_id = $1::uuid AND vae_id = $2::uuid AND dedupe_key = $3",
                &self.params(vec![Param::Text(&dedupe)]),
            )?;
            return Ok(r
                .first()
                .and_then(|x| x["job_id"].as_str())
                .unwrap_or_default()
                .to_string());
        }
        Ok(id)
    }
}

/// Jobs in memory (the `memory` preset, suites): the same behaviour as the `job` table.
#[derive(Default)]
pub struct MemJobQueue {
    rows: Mutex<Vec<Value>>,
    queues: Mutex<BTreeMap<String, (bool, Option<i64>)>>,
    tenant_limit: Mutex<Option<i64>>,
    fixed_now: Mutex<Option<i64>>,
}

impl MemJobQueue {
    /// Fix the clock in milliseconds (suites); `None` returns to the system clock.
    pub fn set_now(&self, at: Option<i64>) {
        if let Ok(mut g) = self.fixed_now.lock() {
            *g = at;
        }
    }

    fn now_ms(&self) -> i64 {
        if let Ok(g) = self.fixed_now.lock()
            && let Some(t) = *g
        {
            return t;
        }
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or_default()
    }

    fn with<R>(
        &self,
        job_id: &str,
        f: impl FnOnce(&mut Value) -> R,
    ) -> Result<Option<R>, BpaError> {
        let mut rows = self.rows.lock().map_err(|_| mem_err())?;
        Ok(rows
            .iter_mut()
            .find(|r| r["job_id"] == json!(job_id))
            .map(f))
    }

    fn row(spec: &Value, now: i64, id: &str) -> Value {
        let (_, kind, payload, max, dedupe, queue, priority, delay) = job_spec(spec);
        json!({"job_id": id, "kind": kind, "queue": queue, "priority": priority, "payload": payload, "state": "queued",
            "attempts": spec.get("attempts").and_then(Value::as_i64).unwrap_or(0), "max_attempts": max, "worker": null,
            "lease_token": 0, "result": null, "error": null, "poison": false, "cancel_requested": false,
            "dedupe_key": if dedupe.is_empty() { Value::Null } else { json!(dedupe) }, "annotations": [],
            "error_signature": null, "signature_count": 0, "order_key": order_key(spec),
            "not_before_ms": now + delay, "lease_until_ms": 0, "created_ms": now})
    }
}

fn public_job(r: &Value) -> Value {
    let mut v = r.clone();
    if let Some(m) = v.as_object_mut() {
        for k in [
            "not_before_ms",
            "lease_until_ms",
            "created_ms",
            "error_signature",
            "signature_count",
            "order_key",
        ] {
            m.remove(k);
        }
    }
    v
}

fn token_ok(r: &Value, token: Option<i64>) -> bool {
    match token {
        None => true,
        Some(t) => r["state"] == "running" && r["lease_token"].as_i64() == Some(t),
    }
}

impl Jobs for MemJobQueue {
    fn enqueue(&self, job: &Value) -> Result<String, BpaError> {
        let now = self.now_ms();
        let mut rows = self.rows.lock().map_err(|_| mem_err())?;
        let (id, _, _, _, dedupe, ..) = job_spec(job);
        if !dedupe.is_empty()
            && let Some(r) = rows.iter().find(|r| r["dedupe_key"] == json!(dedupe))
        {
            return Ok(r["job_id"].as_str().unwrap_or_default().to_string());
        }
        if !id.is_empty() && rows.iter().any(|r| r["job_id"] == json!(id)) {
            return Ok(id);
        }
        let id = if id.is_empty() { crate::uuid()? } else { id };
        rows.push(MemJobQueue::row(job, now, &id));
        Ok(id)
    }
}

impl JobStore for MemJobQueue {
    fn claim(
        &self,
        kinds: &[&str],
        worker: &str,
        lease_ms: i64,
    ) -> Result<Option<Value>, BpaError> {
        let now = self.now_ms();
        let queues = self.queues.lock().map_err(|_| mem_err())?.clone();
        let limit = self
            .tenant_limit
            .lock()
            .map_err(|_| mem_err())?
            .unwrap_or(TENANT_CONCURRENCY);
        let mut rows = self.rows.lock().map_err(|_| mem_err())?;
        let live =
            |r: &Value| r["state"] == "running" && r["lease_until_ms"].as_i64().unwrap_or(0) > now;
        let running = rows.iter().filter(|r| live(r)).count() as i64;
        if running >= limit {
            return Ok(None);
        }
        let per_queue = |q: &str, rows: &Vec<Value>| {
            rows.iter()
                .filter(|r| live(r) && r["queue"] == json!(q))
                .count() as i64
        };
        let mut best: Option<usize> = None;
        for (i, r) in rows.iter().enumerate() {
            let ready = (r["state"] == "queued" && r["not_before_ms"].as_i64().unwrap_or(0) <= now)
                || (r["state"] == "running" && r["lease_until_ms"].as_i64().unwrap_or(0) < now);
            let kind_ok = kinds.iter().any(|k| r["kind"] == json!(k));
            let q = r["queue"].as_str().unwrap_or("default");
            let (paused, conc) = queues.get(q).cloned().unwrap_or((false, None));
            if !ready || !kind_ok || paused || conc.is_some_and(|c| per_queue(q, &rows) >= c) {
                continue;
            }
            // jobs with one order key (the deliveries of a subscription for an object) in
            // the order they were enqueued, which is the order of the rows: an earlier
            // unfinished one goes first
            if !r["order_key"].is_null()
                && rows[..i].iter().any(|e| {
                    e["order_key"] == r["order_key"]
                        && (e["state"] == "queued" || e["state"] == "running")
                })
            {
                continue;
            }
            let key = |x: &Value| {
                (
                    -x["priority"].as_i64().unwrap_or(0),
                    x["not_before_ms"].as_i64().unwrap_or(0),
                    x["created_ms"].as_i64().unwrap_or(0),
                )
            };
            if best.is_none_or(|b| key(r) < key(&rows[b])) {
                best = Some(i);
            }
        }
        let Some(i) = best else { return Ok(None) };
        let r = &mut rows[i];
        r["state"] = json!("running");
        r["worker"] = json!(worker);
        r["attempts"] = json!(r["attempts"].as_i64().unwrap_or(0) + 1);
        r["lease_token"] = json!(r["lease_token"].as_i64().unwrap_or(0) + 1);
        r["lease_until_ms"] = json!(now + lease_ms);
        Ok(Some(public_job(r)))
    }
    fn heartbeat(&self, job_id: &str, token: i64, lease_ms: i64) -> Result<bool, BpaError> {
        let now = self.now_ms();
        Ok(self
            .with(job_id, |r| {
                if token_ok(r, Some(token)) {
                    r["lease_until_ms"] = json!(now + lease_ms);
                    true
                } else {
                    false
                }
            })?
            .unwrap_or(false))
    }
    fn complete(&self, job_id: &str, token: Option<i64>, result: &Value) -> Result<bool, BpaError> {
        Ok(self
            .with(job_id, |r| {
                if !token_ok(r, token) {
                    return false;
                }
                r["state"] = json!("done");
                r["result"] = result.clone();
                r["error"] = Value::Null;
                r["lease_until_ms"] = json!(0);
                true
            })?
            .unwrap_or(false))
    }
    fn fail(
        &self,
        job_id: &str,
        token: Option<i64>,
        error: &str,
        retry_ms: i64,
        final_: bool,
    ) -> Result<Option<Failed>, BpaError> {
        let now = self.now_ms();
        let sig = error_signature(error);
        Ok(self
            .with(job_id, |r| {
                if !token_ok(r, token) {
                    return None;
                }
                let count = if r["error_signature"] == json!(sig) {
                    r["signature_count"].as_i64().unwrap_or(0) + 1
                } else {
                    1
                };
                let poison = count >= POISON_AFTER;
                let spent =
                    r["attempts"].as_i64().unwrap_or(0) >= r["max_attempts"].as_i64().unwrap_or(0);
                let st = if final_ || spent || poison {
                    "dead"
                } else if r["cancel_requested"] == json!(true) {
                    "cancelled"
                } else {
                    "queued"
                };
                r["state"] = json!(st);
                r["error"] = json!(error);
                r["error_signature"] = json!(sig);
                r["signature_count"] = json!(count);
                r["poison"] = json!(poison);
                r["not_before_ms"] = json!(now + retry_ms);
                r["lease_until_ms"] = json!(0);
                Some(Failed {
                    state: st.to_string(),
                    poison,
                })
            })?
            .flatten())
    }
    fn job(&self, job_id: &str) -> Result<Option<Value>, BpaError> {
        let rows = self.rows.lock().map_err(|_| mem_err())?;
        Ok(rows
            .iter()
            .find(|r| r["job_id"] == json!(job_id))
            .map(public_job))
    }
    fn list(&self, f: &JobFilter) -> Result<Vec<Value>, BpaError> {
        let rows = self.rows.lock().map_err(|_| mem_err())?;
        let limit = if f.limit <= 0 {
            100
        } else {
            f.limit.min(1_000)
        } as usize;
        Ok(rows
            .iter()
            .rev()
            .filter(|r| f.state.as_ref().is_none_or(|s| r["state"] == json!(s)))
            .filter(|r| f.kind.as_ref().is_none_or(|k| r["kind"] == json!(k)))
            .filter(|r| f.queue.as_ref().is_none_or(|q| r["queue"] == json!(q)))
            .take(limit)
            .map(public_job)
            .collect())
    }
    fn retry(&self, job_id: &str) -> Result<bool, BpaError> {
        let now = self.now_ms();
        Ok(self
            .with(job_id, |r| {
                if r["state"] == "dead" || r["state"] == "cancelled" {
                    r["state"] = json!("queued");
                    r["attempts"] = json!(0);
                    r["signature_count"] = json!(0);
                    r["poison"] = json!(false);
                    r["cancel_requested"] = json!(false);
                    r["not_before_ms"] = json!(now);
                    true
                } else {
                    false
                }
            })?
            .unwrap_or(false))
    }
    fn cancel(&self, job_id: &str) -> Result<bool, BpaError> {
        Ok(self
            .with(job_id, |r| match r["state"].as_str() {
                Some("queued" | "dead") => {
                    r["state"] = json!("cancelled");
                    true
                }
                Some("running") => {
                    r["cancel_requested"] = json!(true);
                    true
                }
                _ => false,
            })?
            .unwrap_or(false))
    }
    fn finish_cancelled(&self, job_id: &str, token: i64) -> Result<bool, BpaError> {
        Ok(self
            .with(job_id, |r| {
                if token_ok(r, Some(token)) {
                    r["state"] = json!("cancelled");
                    r["lease_until_ms"] = json!(0);
                    true
                } else {
                    false
                }
            })?
            .unwrap_or(false))
    }
    fn annotate(&self, job_id: &str, by: &str, text: &str) -> Result<bool, BpaError> {
        let at = ubos_dvm::types::time::format_instant(&chrono::DateTime::<chrono::Utc>::from(
            std::time::SystemTime::now(),
        ));
        Ok(self
            .with(job_id, |r| {
                if let Some(a) = r["annotations"].as_array_mut() {
                    a.push(json!({"at": at, "by": by, "text": text}));
                }
                true
            })?
            .unwrap_or(false))
    }
    fn reprioritise(&self, job_id: &str, priority: i64) -> Result<bool, BpaError> {
        Ok(self
            .with(job_id, |r| r["priority"] = json!(priority))?
            .is_some())
    }
    fn queues(&self) -> Result<Vec<Value>, BpaError> {
        let rows = self.rows.lock().map_err(|_| mem_err())?;
        let settings = self.queues.lock().map_err(|_| mem_err())?;
        let mut names: std::collections::BTreeSet<String> = settings.keys().cloned().collect();
        for r in rows.iter() {
            names.insert(r["queue"].as_str().unwrap_or("default").to_string());
        }
        Ok(names
            .into_iter()
            .map(|q| {
                let count = |st: &str| rows.iter().filter(|r| r["queue"] == json!(q) && r["state"] == json!(st)).count();
                let (paused, conc) = settings.get(&q).cloned().unwrap_or((false, None));
                json!({"queue": q, "paused": paused, "concurrency": conc, "queued": count("queued"), "running": count("running"), "dead": count("dead")})
            })
            .collect())
    }
    fn set_queue(
        &self,
        queue: &str,
        paused: Option<bool>,
        concurrency: Option<Option<i64>>,
    ) -> Result<(), BpaError> {
        let mut q = self.queues.lock().map_err(|_| mem_err())?;
        let e = q.entry(queue.to_string()).or_insert((false, None));
        if let Some(p) = paused {
            e.0 = p;
        }
        if let Some(c) = concurrency {
            e.1 = c.filter(|x| *x > 0);
        }
        Ok(())
    }
    fn set_tenant_limit(&self, concurrency: Option<i64>) -> Result<(), BpaError> {
        *self.tenant_limit.lock().map_err(|_| mem_err())? = concurrency.map(|c| c.max(1));
        Ok(())
    }
    fn ids(&self) -> Result<std::collections::HashSet<String>, BpaError> {
        let rows = self.rows.lock().map_err(|_| mem_err())?;
        Ok(rows
            .iter()
            .filter_map(|r| r["job_id"].as_str().map(str::to_string))
            .collect())
    }
    fn restore(&self, job: &Value) -> Result<bool, BpaError> {
        let now = self.now_ms();
        let mut rows = self.rows.lock().map_err(|_| mem_err())?;
        let id = job
            .get("job_id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        if id.is_empty() || rows.iter().any(|r| r["job_id"] == json!(id)) {
            return Ok(false);
        }
        rows.push(MemJobQueue::row(job, now, &id));
        Ok(true)
    }
}

// ---- telemetry (DSN-NOD-610, -611) ----

/// Members a telemetry event may carry: names, identifiers, codes and measures, never
/// business data (DSN-NOD-611). Other members are dropped before the event is kept.
pub const TELEMETRY_FIELDS: &[&str] = &[
    "name",
    "op",
    "code",
    "duration_us",
    "tenant",
    "vae",
    "process_id",
    "branch",
    "count",
    "bytes",
    "units",
    "worker",
    "kind",
];

/// Telemetry kept in a bounded ring (and written to standard error when `UBOS_TELEMETRY`
/// is `stderr`); OpenTelemetry export follows with the Server of gate 1b.
#[derive(Default)]
pub struct LogTelemetry {
    /// The last events, redacted.
    pub events: Mutex<std::collections::VecDeque<Value>>,
}

impl LogTelemetry {
    /// Redact an event to `TELEMETRY_FIELDS`.
    pub fn redact(event: &Value) -> Value {
        let mut out = serde_json::Map::new();
        for (k, v) in event.as_object().into_iter().flatten() {
            if TELEMETRY_FIELDS.contains(&k.as_str()) && !v.is_object() && !v.is_array() {
                out.insert(k.clone(), v.clone());
            }
        }
        Value::Object(out)
    }

    /// Emit (the trait method, for callers holding the concrete type).
    pub fn emit_now(&self, event: &Value) {
        self.emit(event);
    }
}

impl Telemetry for LogTelemetry {
    fn emit(&self, event: &Value) {
        let e = LogTelemetry::redact(event);
        if std::env::var("UBOS_TELEMETRY").is_ok_and(|v| v == "stderr") {
            eprintln!("telemetry {e}");
        }
        if let Ok(mut g) = self.events.lock() {
            if g.len() >= 10_000 {
                g.pop_front();
            }
            g.push_back(e);
        }
    }
}

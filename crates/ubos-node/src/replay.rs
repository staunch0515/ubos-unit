//! Replay to a subscription and projection backfill on the Server (PH-2 step 6e, DEC-105;
//! DSN-NOD-206, DSN-NOD-207; FR-EVT-071, -072, -073). BPA 1.0-rc10 has no clause on
//! them: this is platform behaviour next to the standard.
//!
//! **Replay (DSN-NOD-206).** An operator replays the events of the event log that match
//! a range — release time `from <= t < to`, commit ordinals `from_cseq ..= to_cseq`,
//! event types — to one subscription of a branch. [`select`] reads the events,
//! [`replay_events`] enqueues one delivery job per event the subscription listens to:
//!
//! - the job, its dedupe key (`replay:<replay>:<subscription>:<event>`) and the process
//!   of the delivery are derived from the replay, the subscription and the event, so an
//!   event is delivered once in a replay — whatever its first delivery did, and however
//!   often the request is repeated — and a new replay delivers it again;
//! - the event the handler sees carries `replay: true` and `replay_id`
//!   (`$event.replay` in the handler's parameters), and the trigger of the process
//!   carries them too (`ctx.trigger.replay` in the logic);
//! - the kernel suppresses the connector calls of such a process (`ubos_dvm::replay`),
//!   unless the subscription allows the effects of its replays: `replay_effects: true`
//!   in its `policy`. The events a replayed handler emits are marked by the kernel, and
//!   the deliveries they cause are replayed deliveries as well.
//!
//! **Backfill (DSN-NOD-207).** The rows of a projection are built by the kernel's
//! `backfill_projection` from the ledger entries, chunk by chunk beside live writes, with
//! the switch to live maintenance at the head. The Server bounds a request to
//! [`BACKFILL_STEPS`] chunks per branch unless the caller names `steps`; the operator
//! repeats it until `done` and reads the progress with `backfill_status`.
//!
//! | `op` of [`call`] | Input | Result |
//! |---|---|---|
//! | `replay_events` | `{subscription, replay_id, branch?, types?, events}` | `{replay_id, subscription, branch, events, matched, deliveries}` |
//! | `backfill` | `{name, branch?, chunk?, steps?, restart?}` | the kernel's result |
//! | `backfill_status` | `{name?}` | the kernel's result |
//! | `projection_build` | `{mode?}` | the kernel's result |

use crate::platform;
use crate::services::{EventFilter, EventStore};
use serde_json::{Value, json};
use ubos_dvm::host::Vae;
use ubos_dvm::types::BpaError;

/// Chunks per branch of a backfill request that names no `steps`.
pub const BACKFILL_STEPS: u64 = 20;
/// Events of a replay request when it names no `limit`, and at most.
pub const REPLAY_EVENTS: usize = 1_000;
const REPLAY_EVENTS_MAX: usize = 10_000;
const PAGE: i64 = 1_000;

fn invalid(m: &str) -> BpaError {
    BpaError::new("MODEL.INVALID_VALUE", m)
}

/// A replay identifier: 1 to 64 letters, digits, `.`, `_` or `-`.
pub fn check_replay_id(id: &str) -> Result<(), BpaError> {
    let ok = (1..=64).contains(&id.len())
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
    if ok {
        Ok(())
    } else {
        Err(invalid(
            "replay_id is 1 to 64 letters, digits, '.', '_' or '-'",
        ))
    }
}

fn key(replay: &str, event_id: &str) -> String {
    format!("{event_id}@replay:{replay}")
}

/// The process identifier of a delivery of a replay: derived from `(replay,
/// subscription, event)`.
pub fn delivery_process_id(
    replay: &str,
    subscription: &str,
    event_id: &str,
) -> Result<String, BpaError> {
    platform::delivery_process_id(subscription, &key(replay, event_id))
}

/// The job identifier of a delivery of a replay.
pub fn delivery_job_id(
    replay: &str,
    subscription: &str,
    event_id: &str,
) -> Result<String, BpaError> {
    platform::delivery_job_id(subscription, &key(replay, event_id))
}

/// Add the replay members to the trigger of a delivery (FR-EVT-073): `replay: true` and
/// `replay_id` when the event is replayed, and `allow_effects: true` when the policy of
/// the subscription has `replay_effects: true`.
pub fn mark_trigger(trigger: &mut Value, event: &Value, policy: &Value) {
    if event.get("replay") != Some(&json!(true)) {
        return;
    }
    trigger["replay"] = json!(true);
    if let Some(r) = event["replay_id"].as_str() {
        trigger["replay_id"] = json!(r);
    }
    if policy.get("replay_effects") == Some(&json!(true)) {
        trigger["allow_effects"] = json!(true);
    }
}

fn types_of(v: &Value) -> Result<Option<Vec<String>>, BpaError> {
    match v {
        Value::Null => Ok(None),
        Value::Array(l) if l.iter().all(Value::is_string) => {
            let l: Vec<String> = l
                .iter()
                .filter_map(|x| x.as_str().map(str::to_string))
                .collect();
            Ok((!l.iter().any(|t| t == "*")).then_some(l))
        }
        _ => Err(invalid("types is a list of event types")),
    }
}

/// The events of the event log in a range (DSN-NOD-206): `{branch?, from?, to?,
/// from_cseq?, to_cseq?, types?, after?, limit?}`. `from` and `to` bound the release time
/// (`from <= t < to`), `from_cseq` and `to_cseq` the commit ordinal (inclusive); `after`
/// is the sequence number to read on from. Returns the events in order and, when `limit`
/// (default 1,000, at most 10,000) ended the read, the sequence number to continue after.
pub fn select(store: &dyn EventStore, f: &Value) -> Result<(Vec<Value>, Option<i64>), BpaError> {
    let text = |k: &str| -> Result<Option<String>, BpaError> {
        match f.get(k).filter(|v| !v.is_null()) {
            None => Ok(None),
            Some(v) => v
                .as_str()
                .map(|s| Some(s.to_string()))
                .ok_or_else(|| invalid(&format!("{k} is text"))),
        }
    };
    let instant = |k: &str| -> Result<Option<String>, BpaError> {
        match text(k)? {
            None => Ok(None),
            Some(t) => ubos_dvm::types::time::parse_instant(&t)
                .map(|x| Some(ubos_dvm::types::time::format_instant(&x)))
                .map_err(|_| invalid(&format!("{k} is an instant"))),
        }
    };
    let ordinal = |k: &str| -> Result<Option<i64>, BpaError> {
        match f.get(k).filter(|v| !v.is_null()) {
            None => Ok(None),
            Some(v) => v
                .as_i64()
                .filter(|n| *n >= 0)
                .map(Some)
                .ok_or_else(|| invalid(&format!("{k} is a commit ordinal"))),
        }
    };
    let branch = text("branch")?.unwrap_or_else(|| "main".into());
    let types = types_of(f.get("types").unwrap_or(&Value::Null))?;
    let (lo, hi) = (ordinal("from_cseq")?, ordinal("to_cseq")?);
    let limit = match f.get("limit").filter(|v| !v.is_null()) {
        None => REPLAY_EVENTS,
        Some(v) => v
            .as_u64()
            .filter(|n| *n >= 1)
            .map(|n| (n as usize).min(REPLAY_EVENTS_MAX))
            .ok_or_else(|| invalid("limit is a number of events, at least 1"))?,
    };
    let mut filter = EventFilter {
        type_: types
            .as_ref()
            .filter(|l| l.len() == 1)
            .map(|l| l[0].clone()),
        object_id: None,
        from: instant("from")?,
        to: instant("to")?,
        after: ordinal("after")?.unwrap_or(0),
        limit: PAGE,
    };
    let mut out = Vec::new();
    loop {
        let page = store.query(&filter)?;
        let full = page.len() as i64 >= PAGE;
        for e in page {
            let seq = e["seq"].as_i64().unwrap_or(filter.after);
            filter.after = seq;
            let cseq = e["cseq"].as_i64().unwrap_or(0);
            let wanted = e["branch"].as_str() == Some(branch.as_str())
                && lo.is_none_or(|x| cseq >= x)
                && hi.is_none_or(|x| cseq <= x)
                && types
                    .as_ref()
                    .is_none_or(|l| l.iter().any(|t| Some(t.as_str()) == e["type"].as_str()));
            if wanted {
                out.push(e);
                if out.len() >= limit {
                    return Ok((out, Some(seq)));
                }
            }
        }
        if !full {
            return Ok((out, None));
        }
    }
}

/// The delivery jobs of a replay (DSN-NOD-206): one per event of `events` on `branch`
/// that the subscription listens to. The subscription is named by its object identifier,
/// slug or name and is read from the state of the branch.
pub fn replay_specs(
    vae: &mut Vae,
    subscription: &str,
    replay_id: &str,
    branch: &str,
    events: &[Value],
) -> Result<(String, Vec<Value>), BpaError> {
    check_replay_id(replay_id)?;
    let sub = platform::subscriptions(vae, branch)?
        .into_iter()
        .find(|s| {
            [&s["object_id"], &s["slug"], &s["body"]["name"]]
                .iter()
                .any(|x| x.as_str() == Some(subscription))
        })
        .ok_or_else(|| BpaError::new("IAM.NOT_FOUND", "unknown subscription"))?;
    let b = &sub["body"];
    let id = sub["object_id"].as_str().unwrap_or_default().to_string();
    let policy = b
        .get("policy")
        .cloned()
        .filter(|x| x.is_object())
        .unwrap_or_else(|| json!({}));
    let max = crate::services::RetryPolicy::from_json(&policy).max_attempts;
    let mut out = Vec::new();
    for e in events {
        if e["branch"].as_str().unwrap_or("main") != branch || !platform::listens(&sub, e, branch) {
            continue;
        }
        let effect = e["effect_id"].as_str().unwrap_or_default();
        let mut event = platform::event_view(e);
        event["replay"] = json!(true);
        event["replay_id"] = json!(replay_id);
        out.push(json!({"job_id": delivery_job_id(replay_id, &id, effect)?, "kind": "delivery",
            "queue": "deliveries", "max_attempts": max,
            "dedupe_key": format!("replay:{replay_id}:{id}:{effect}"),
            "payload": {"subscription": id, "name": b["name"], "run_as": b["run_as"],
                "handler": b["handler"], "policy": policy, "replay_id": replay_id, "event": event}}));
    }
    Ok((id, out))
}

/// `replay_events {subscription, replay_id, branch?, types?, events}` (FR-EVT-071,
/// DSN-NOD-206): enqueue the deliveries of a replay. `events` are events as the event log
/// or the kernel's `released_events` returns them; `types` narrows them further. A
/// repeated request enqueues nothing new. Returns `{replay_id, subscription, branch,
/// events, matched, deliveries}` (`deliveries` counts the jobs that were new).
pub fn replay_events(vae: &mut Vae, i: &Value) -> Result<Value, BpaError> {
    let subscription = i["subscription"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| invalid("subscription is required"))?;
    let replay_id = i["replay_id"]
        .as_str()
        .ok_or_else(|| invalid("replay_id is required"))?;
    let branch = i["branch"].as_str().unwrap_or("main");
    let types = types_of(i.get("types").unwrap_or(&Value::Null))?;
    let events: Vec<Value> = i["events"]
        .as_array()
        .ok_or_else(|| invalid("events is a list of events"))?
        .iter()
        .filter(|e| {
            types
                .as_ref()
                .is_none_or(|l| l.iter().any(|t| Some(t.as_str()) == e["type"].as_str()))
        })
        .cloned()
        .collect();
    let (id, specs) = replay_specs(vae, subscription, replay_id, branch, &events)?;
    let new = if specs.is_empty() {
        0
    } else {
        platform::create_jobs(vae, &specs)?
    };
    Ok(
        json!({"replay_id": replay_id, "subscription": id, "branch": branch,
        "events": events.len(), "matched": specs.len(), "deliveries": new}),
    )
}

/// The replay and backfill operations of the VAE actor (`host.replay`): see the module
/// documentation.
pub fn call(vae: &mut Vae, input: &Value) -> Result<Value, BpaError> {
    match input["op"].as_str() {
        Some("replay_events") => replay_events(vae, input),
        Some("backfill") => {
            let mut i = input.clone();
            if let Some(m) = i.as_object_mut() {
                m.remove("op");
                if m.get("steps").is_none_or(Value::is_null) {
                    m.insert("steps".into(), json!(BACKFILL_STEPS));
                }
            }
            vae.call("backfill_projection", &i)
        }
        Some("backfill_status") => vae.call(
            "backfill_status",
            &match input["name"].as_str() {
                Some(n) => json!({ "name": n }),
                None => json!({}),
            },
        ),
        Some("projection_build") => vae.call(
            "projection_build",
            &match input.get("mode").filter(|m| !m.is_null()) {
                Some(m) => json!({ "mode": m }),
                None => json!({}),
            },
        ),
        _ => Err(BpaError::new("IAM.NOT_FOUND", "unknown replay operation")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::MemEventLog;
    use std::sync::{Arc, Mutex};
    use ubos_dvm::host::{
        Connectors, FixedClock, NoModels, OutboxSink, Recorder, SeededEntropy, Services,
    };

    const NOW: &str = "2026-11-02T09:00:00.000000Z";
    const BRANCH: &str = "feature/work";
    const SVC: &str = "did:ubos:acme:01900000-0000-7000-8000-000000000031";

    /// A connector of the host that records its calls.
    #[derive(Default)]
    struct Mailer(Mutex<Vec<Value>>);

    impl Connectors for Mailer {
        fn call(
            &self,
            connector: &str,
            operation: &str,
            request: &Value,
        ) -> Result<Value, BpaError> {
            let mut g = self.0.lock().expect("mailer");
            g.push(json!({"connector": connector, "operation": operation, "request": request}));
            Ok(json!({"sent": g.len()}))
        }
    }

    fn uuid(n: u32) -> String {
        format!("01890a5d-ac6f-7{:03x}-8000-{:012x}", n & 0xfff, n)
    }

    struct Host {
        vae: Vae,
        rec: Arc<Recorder>,
        mailer: Arc<Mailer>,
        log: MemEventLog,
        letters: u32,
    }

    /// A VAE with a class `Letter` whose port `post` mails through the host's connector
    /// and emits `LetterPosted`, and the subscription `on-written` on a working branch.
    fn host(policy: Value) -> Host {
        let rec = Arc::new(Recorder::default());
        let mailer = Arc::new(Mailer::default());
        let services = Services {
            clock: Arc::new(FixedClock::new(NOW)),
            entropy: Arc::new(SeededEntropy::new([9; 32])),
            connectors: mailer.clone(),
            models: Arc::new(NoModels),
            outbox: rec.clone(),
            jobs: rec.clone(),
            telemetry: rec.clone(),
        };
        let engine =
            ubos_dvm::Engine::new(Box::new(ubos_dvm::store::MemStore::default())).expect("engine");
        let mut vae = Vae::open(engine, services);
        platform::ensure(&mut vae).expect("platform classes");
        let f = |n: &str, t: &str| json!({"name": n, "type": t, "label": n, "description": n});
        vae.call(
            "load_genesis",
            &json!({"classes": [{"name": "Letter", "label": "Letter", "description": "Letter",
                "namespace": "t.replay", "parent": "DataObject", "kind": "definition",
                "schema_version": 1, "fields": [f("name", "text"), f("posted", "text")],
                "events": [{"name": "LetterWritten", "description": "written"},
                    {"name": "LetterPosted", "description": "posted"}],
                "ports": [{"name": "post", "description": "post", "impl": "t.post#post",
                    "kind": "command", "permission": "post", "params": [{"name": "note",
                        "label": "note", "description": "note", "type": "text", "required": true}]}]}]}),
        )
        .expect("classes");
        vae.call("create_branch", &json!({"name": BRANCH, "from": "main"}))
            .expect("branch");
        vae.call(
            "commit",
            &json!({"branch": BRANCH, "changes": [
                {"op": "create", "class": "Logic", "object_id": uuid(50), "slug": "t-post",
                 "body": {"abi": "1.0", "capabilities": ["commit", "read", "run", "emit", "call"],
                    "exports": ["post"], "name": "t.post", "profile": "standard",
                    "state": "committed", "tier": "host",
                    "source": {"functions": {"post": {"params": ["note"], "body": [
                        {"do": "call.connector", "as": "r", "args": {"connector": "\"mailer\"",
                            "operation": "\"send\"", "request": {"note": "params.note"},
                            "when": "\"now\""}},
                        {"do": "read.get", "args": {"target": "self_id"}},
                        {"do": "commit.update", "args": {"target": "self_id",
                            "set": {"posted": "params.note"}}},
                        {"do": "emit.event", "args": {"type": "\"LetterPosted\"",
                            "subject": "self_id", "payload": {"note": "params.note"}}},
                        {"return": "r"}]}}}}},
                {"op": "create", "class": "Subscription", "object_id": uuid(60),
                 "slug": "sub-on-written",
                 "body": {"name": "on-written", "event_types": ["LetterWritten"],
                    "branches": [BRANCH], "run_as": SVC, "policy": policy,
                    "handler": {"kind": "port", "port": "post",
                        "params": {"note": "$event.payload.note"}}}}]}),
        )
        .expect("fixture");
        Host {
            vae,
            rec,
            mailer,
            log: MemEventLog::default(),
            letters: 0,
        }
    }

    impl Host {
        /// Write a letter per note: one commit and one event `LetterWritten` each.
        fn write(&mut self, notes: &[&str]) {
            for note in notes {
                self.letters += 1;
                let n = self.letters;
                self.vae
                    .call(
                        "commit",
                        &json!({"branch": BRANCH,
                            "changes": [{"op": "create", "class": "Letter", "object_id": uuid(n),
                                "slug": format!("l-{n}"), "body": {"name": note, "posted": "no"}}],
                            "process": {"process_id": uuid(100 + n),
                                "effects": [{"type": "LetterWritten", "object_id": uuid(n),
                                    "payload": {"note": note}}]}}),
                    )
                    .expect("write");
            }
        }

        /// The effects the host released since the last call.
        fn released(&mut self) -> Vec<Value> {
            std::mem::take(&mut *self.rec.effects.lock().expect("effects"))
        }

        /// One round of the releaser: the released effects go to the event log and to
        /// the deliveries of the subscriptions; returns the jobs enqueued since.
        fn release(&mut self) -> Vec<Value> {
            let before = self.rec.jobs.lock().expect("jobs").len();
            let effects = self.released();
            self.log.release(&effects).expect("log");
            platform::dispatch(&mut self.vae, &effects).expect("dispatch");
            self.jobs_since(before)
        }

        fn jobs_since(&self, n: usize) -> Vec<Value> {
            self.rec.jobs.lock().expect("jobs")[n..].to_vec()
        }

        fn deliver(&mut self, job: &Value) -> Value {
            let principal = json!({"did": SVC, "kind": "service"});
            platform::deliver(&mut self.vae, job, &principal).expect("deliver")
        }

        fn mails(&self) -> usize {
            self.mailer.0.lock().expect("mailer").len()
        }

        fn replay(&mut self, replay_id: &str, filter: Value) -> (Value, Vec<Value>) {
            let before = self.rec.jobs.lock().expect("jobs").len();
            let (events, next) = select(&self.log, &filter).expect("select");
            assert!(next.is_none());
            let out = call(
                &mut self.vae,
                &json!({"op": "replay_events", "subscription": "on-written",
                    "replay_id": replay_id, "branch": BRANCH, "events": events}),
            )
            .expect("replay");
            (out, self.jobs_since(before))
        }
    }

    #[test]
    fn a_replay_delivers_each_event_once_and_mails_nothing() {
        let mut h = host(json!({}));
        h.write(&["a", "b", "c"]);
        // the live deliveries: the handler mails once per event
        let live = h.release();
        assert_eq!(live.len(), 3);
        for j in &live {
            let r = h.deliver(j);
            assert_eq!(r["status"], json!("done"), "{r}");
        }
        assert_eq!(h.mails(), 3);
        // the events of the handler reach no subscription; they are in the log
        assert!(h.release().is_empty());

        // DSN-NOD-206 acceptance 1, FR-EVT-071 acceptance 1: the replay of the range
        let filter = json!({"branch": BRANCH, "types": ["LetterWritten"]});
        let (out, jobs) = h.replay("r-1", filter.clone());
        assert_eq!(out["events"], json!(3));
        assert_eq!(out["matched"], json!(3));
        assert_eq!(out["deliveries"], json!(3));
        assert_eq!(out["subscription"], json!(uuid(60)));
        assert_eq!(jobs.len(), 3);
        let mut processes = Vec::new();
        for (j, note) in jobs.iter().zip(["a", "b", "c"]) {
            let ev = &j["payload"]["event"];
            assert_eq!(ev["replay"], json!(true));
            assert_eq!(ev["replay_id"], json!("r-1"));
            assert_eq!(ev["payload"]["note"], json!(note));
            assert!(
                j["dedupe_key"]
                    .as_str()
                    .is_some_and(|k| k.starts_with("replay:r-1:"))
            );
            let r = h.deliver(j);
            assert_eq!(r["status"], json!("done"), "{r}");
            // the handler ran, was told that its call was suppressed, and mailed nothing
            assert_eq!(r["result"], json!({"suppressed": true, "reason": "replay"}));
            processes.push(r["process_id"].clone());
        }
        assert_eq!(h.mails(), 3, "a replay mails nothing");
        // a delivery of the replay that is run again finds its process committed
        for j in &jobs {
            assert_eq!(h.deliver(j)["status"], json!("already_done"));
        }
        // the processes of the replay are not those of the first deliveries
        for (j, p) in live.iter().zip(&processes) {
            let first = platform::delivery_process_id(
                j["payload"]["subscription"].as_str().expect("subscription"),
                j["payload"]["event"]["event_id"].as_str().expect("event"),
            )
            .expect("process");
            assert_ne!(json!(first), *p);
            let j = h
                .vae
                .call("journal", &json!({ "process_id": p }))
                .expect("journal");
            assert_eq!(j["context"]["trigger"]["replay"], json!(true));
            assert_eq!(j["context"]["trigger"]["replay_id"], json!("r-1"));
        }
        // the events the replayed handler emitted are marked in the outbox
        let marked = h.released();
        assert_eq!(marked.len(), 3);
        assert!(
            marked
                .iter()
                .all(|e| e["type"] == json!("LetterPosted") && e["replay"] == json!(true))
        );
        assert_eq!(platform::event_view(&marked[0])["replay"], json!(true));
        h.log.release(&marked).expect("log");

        // the same replay again enqueues nothing; a new replay delivers again
        let (again, jobs) = h.replay("r-1", filter.clone());
        assert_eq!(again["matched"], json!(3));
        assert_eq!(again["deliveries"], json!(0));
        for j in &jobs {
            assert_eq!(h.deliver(j)["status"], json!("already_done"));
        }
        let (second, jobs) = h.replay(
            "r-2",
            json!({"branch": BRANCH, "types": ["LetterWritten"],
            "from_cseq": 3, "to_cseq": 3}),
        );
        assert_eq!(second["matched"], json!(1));
        assert_eq!(second["deliveries"], json!(1));
        assert_eq!(h.deliver(&jobs[0])["status"], json!("done"));
        assert_eq!(h.mails(), 3);
        // events the subscription does not listen to are not delivered
        let (none, _) = h.replay("r-3", json!({"branch": BRANCH, "types": ["LetterPosted"]}));
        assert_eq!(none["events"], json!(6));
        assert_eq!(none["matched"], json!(0));
    }

    #[test]
    fn a_subscription_may_allow_the_effects_of_its_replays() {
        let mut h = host(json!({"replay_effects": true}));
        h.write(&["a"]);
        for j in h.release() {
            h.deliver(&j);
        }
        assert_eq!(h.mails(), 1);
        let (_, jobs) = h.replay("r-1", json!({"branch": BRANCH}));
        assert_eq!(jobs.len(), 1);
        let r = h.deliver(&jobs[0]);
        assert_eq!(r["result"], json!({"sent": 2}), "{r}");
        assert_eq!(h.mails(), 2);
    }

    #[test]
    fn the_range_and_the_request_are_checked() {
        let mut h = host(json!({}));
        h.write(&["a", "b"]);
        h.release();
        let (page, next) = select(&h.log, &json!({"branch": BRANCH, "limit": 1})).expect("page");
        assert_eq!(page.len(), 1);
        let (rest, end) = select(&h.log, &json!({"branch": BRANCH, "after": next})).expect("rest");
        assert_eq!(rest.len(), 1);
        assert!(end.is_none());
        assert_ne!(page[0]["effect_id"], rest[0]["effect_id"]);
        assert!(select(&h.log, &json!({})).expect("main").0.is_empty());
        for bad in [
            json!({"from": "soon"}),
            json!({"types": "LetterWritten"}),
            json!({"limit": 0}),
            json!({"from_cseq": -1}),
        ] {
            assert_eq!(
                select(&h.log, &bad).expect_err("refused").code,
                "MODEL.INVALID_VALUE",
                "{bad}"
            );
        }
        let events = select(&h.log, &json!({"branch": BRANCH}))
            .expect("events")
            .0;
        let run = |h: &mut Host, i: Value| call(&mut h.vae, &i).expect_err("refused").code;
        assert_eq!(
            run(
                &mut h,
                json!({"op": "replay_events", "subscription": "nobody", "replay_id": "r",
                "branch": BRANCH, "events": events})
            ),
            "IAM.NOT_FOUND"
        );
        assert_eq!(
            run(
                &mut h,
                json!({"op": "replay_events", "subscription": "on-written",
                "replay_id": "r:1", "branch": BRANCH, "events": events})
            ),
            "MODEL.INVALID_VALUE"
        );
        assert_eq!(
            run(
                &mut h,
                json!({"op": "replay_events", "subscription": "on-written",
                "branch": BRANCH, "events": events})
            ),
            "MODEL.INVALID_VALUE"
        );
        assert_eq!(run(&mut h, json!({"op": "nothing"})), "IAM.NOT_FOUND");
        // the backfill operations reach the kernel
        assert_eq!(
            call(&mut h.vae, &json!({"op": "projection_build"})).expect("build")["mode"],
            json!("at_once")
        );
        assert_eq!(
            call(&mut h.vae, &json!({"op": "backfill_status"})).expect("status")["backfills"],
            json!([])
        );
        assert_eq!(
            run(&mut h, json!({"op": "backfill", "name": "nothing"})),
            "IAM.NOT_FOUND"
        );
    }
}

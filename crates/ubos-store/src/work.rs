//! Storage of work timers and of the delegation directory (PH-2 step 4d, DEC-101;
//! DSN-DVM-744, -745, -751).
//!
//! * **Work timers.** A work item (a System-kind object of the layer above) has at most
//!   one timer per step: step 0 is its due time, step `n` the `n`-th step of its
//!   escalation chain. A timer is `{target, step, due_at}`; `due_at` is a canonical
//!   instant, compared bytewise. The rows are a runtime hint: the layer above can rebuild
//!   them from the items.
//! * **Delegations.** The directory holds revisions of the delegation of a pair
//!   `(delegator, delegate)`; the latest revision is in force and earlier ones are its
//!   history (FR-FLOW-093).
//!
//! * **Rows of a flush (PH-2 step 6d, DEC-105; findings W-2, W-3).** A commit that writes
//!   a work item carries its runtime rows in the flush ([`WorkWrite`]): the timers of the
//!   item on the branch of the commit, the correlation keys its steps wait for
//!   (DSN-DVM-752) and the event records the commit settles. A timer is claimed under a
//!   lease `(holder, lease_until, token)` by the host scheduler (IF-DVM-034); the token
//!   grows with every claim and fences an earlier holder.
//! * **Events.** A delivered event is kept under its identifier with the hash of what was
//!   delivered and its result, so a repeated delivery returns the first result
//!   (STD-TXN-091); an event that woke no step stays `buffered` in arrival order until a
//!   step takes it.
//!
//! The functions here are the default implementation of the [`Store`] methods over the
//! settings keys `work_timers`, `work_waits`, `work_events` and `delegations` (memory
//! store, overlays).

use crate::Store;
use serde_json::{Value, json};
use ubos_types::BpaError;

const TIMERS: &str = "work_timers";
const WAITS: &str = "work_waits";
const EVENTS: &str = "work_events";
const DELEGATIONS: &str = "delegations";
/// The branch of the work items that name none (tasks and queues live on `main`).
pub const MAIN: &str = "main";

/// The runtime rows of one work item on the branch of a commit: they replace the rows the
/// item had there.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorkRows {
    /// The object identifier of the item.
    pub target: String,
    /// Its timers: `(step, due_at)`, `due_at` a canonical instant.
    pub timers: Vec<(u32, String)>,
    /// The events its steps wait for: `(step, event type, canonical key, since)`; `since`
    /// orders the steps that wait for the same type and key (STD-TXN-091).
    pub waits: Vec<(u32, String, String, u64)>,
}

/// What a flush writes for work items beside their objects (DSN-DVM-751, -752).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WorkWrite {
    /// The rows of the items the commit wrote.
    pub rows: Vec<WorkRows>,
    /// Event records the commit settles (`{event_id, branch, event_type, key, state, …}`),
    /// stored or replaced by identifier.
    pub events: Vec<Value>,
    /// Outcomes of saga attempts the commit records (STD-TXN-081; `sagas`): each is
    /// recorded once under its key, and a flush with an outcome whose key is taken fails
    /// like a moved head.
    pub outcomes: Vec<Value>,
}

impl WorkWrite {
    /// Whether the flush writes nothing for work items.
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty() && self.events.is_empty() && self.outcomes.is_empty()
    }
}

fn list<S: Store + ?Sized>(s: &mut S, key: &str) -> Result<Vec<Value>, BpaError> {
    Ok(s.meta(key)?
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default())
}

fn text(v: &Value, k: &str) -> String {
    v.get(k)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

/// The branch of a row (`main` for the rows written before branches were recorded).
fn branch_of(t: &Value) -> &str {
    t.get("branch").and_then(Value::as_str).unwrap_or(MAIN)
}

/// The order of timers: due time, branch, target, step.
fn timer_key(t: &Value) -> (String, String, String, u64) {
    (
        text(t, "due_at"),
        branch_of(t).to_string(),
        text(t, "target"),
        t["step"].as_u64().unwrap_or_default(),
    )
}

/// Replace the timers of a target on a branch. A timer that stays with its due time keeps
/// its lease and its token; one whose due time moves keeps its token and loses the lease.
pub fn put_timers<S: Store + ?Sized>(
    s: &mut S,
    branch: &str,
    target: &str,
    timers: &[(u32, String)],
) -> Result<(), BpaError> {
    let (old, mut all): (Vec<Value>, Vec<Value>) = list(s, TIMERS)?
        .into_iter()
        .partition(|t| t["target"] == target && branch_of(t) == branch);
    for (step, due_at) in timers {
        // a timer that stays with its due time keeps its lease; its token never goes back
        let known = old.iter().find(|t| t["step"] == *step);
        match known {
            Some(t) if t["due_at"] == due_at.as_str() => all.push(t.clone()),
            _ => all.push(json!({"branch": branch, "target": target, "step": step,
                "due_at": due_at,
                "token": known.and_then(|t| t["token"].as_u64()).unwrap_or_default()})),
        }
    }
    all.sort_by_key(timer_key);
    s.put_meta(TIMERS, &Value::Array(all))
}

/// Set one timer of a target on a branch; its other timers stay as they are.
pub fn set_timer<S: Store + ?Sized>(
    s: &mut S,
    branch: &str,
    target: &str,
    step: u32,
    due_at: &str,
) -> Result<(), BpaError> {
    let mut timers: Vec<(u32, String)> = list(s, TIMERS)?
        .iter()
        .filter(|t| t["target"] == target && branch_of(t) == branch && t["step"] != step)
        .filter_map(|t| {
            let n = u32::try_from(t["step"].as_u64()?).ok()?;
            Some((n, text(t, "due_at")))
        })
        .collect();
    timers.push((step, due_at.to_string()));
    put_timers(s, branch, target, &timers)
}

/// Write the work rows and event records of a flush.
pub fn put_write<S: Store + ?Sized>(
    s: &mut S,
    branch: &str,
    w: &WorkWrite,
) -> Result<(), BpaError> {
    for r in &w.rows {
        put_timers(s, branch, &r.target, &r.timers)?;
        let mut waits: Vec<Value> = list(s, WAITS)?
            .into_iter()
            .filter(|x| !(x["target"] == r.target.as_str() && x["branch"] == branch))
            .collect();
        for (step, event_type, key, since) in &r.waits {
            waits.push(json!({"branch": branch, "target": r.target, "step": step,
                "event_type": event_type, "key": key, "since": since}));
        }
        // nothing to write for an item that never waited
        if !(waits.is_empty() && s.meta(WAITS)?.is_none()) {
            s.put_meta(WAITS, &Value::Array(waits))?;
        }
    }
    for o in &w.outcomes {
        crate::sagas::put(s, o)?;
    }
    put_events(s, &w.events)
}

/// Store or replace event records by identifier; a new record takes the next arrival
/// number `seq`.
pub fn put_events<S: Store + ?Sized>(s: &mut S, events: &[Value]) -> Result<(), BpaError> {
    if events.is_empty() {
        return Ok(());
    }
    let mut all = list(s, EVENTS)?;
    for e in events {
        match all.iter_mut().find(|x| x["event_id"] == e["event_id"]) {
            Some(known) => {
                let seq = known["seq"].clone();
                *known = e.clone();
                known["seq"] = seq;
            }
            None => {
                let mut e = e.clone();
                e["seq"] = json!(all.len() as u64 + 1);
                all.push(e);
            }
        }
    }
    s.put_meta(EVENTS, &Value::Array(all))
}

/// The record of an event.
pub fn event<S: Store + ?Sized>(s: &mut S, event_id: &str) -> Result<Option<Value>, BpaError> {
    Ok(list(s, EVENTS)?
        .into_iter()
        .find(|e| e["event_id"] == event_id))
}

/// The buffered events of a type and key on a branch, in arrival order.
pub fn buffered<S: Store + ?Sized>(
    s: &mut S,
    branch: &str,
    event_type: &str,
    key: &str,
) -> Result<Vec<Value>, BpaError> {
    Ok(list(s, EVENTS)?
        .into_iter()
        .filter(|e| {
            e["state"] == "buffered"
                && e["branch"] == branch
                && e["event_type"] == event_type
                && e["key"] == key
        })
        .collect())
}

/// Remove the event records that arrived before `before` and are not buffered, and the
/// buffered ones as well when `buffered` is set; the number removed.
pub fn sweep_events<S: Store + ?Sized>(
    s: &mut S,
    before: &str,
    buffered: bool,
) -> Result<u64, BpaError> {
    let all = list(s, EVENTS)?;
    let keep: Vec<Value> = all
        .iter()
        .filter(|e| {
            !(e["arrived_at"].as_str().is_some_and(|a| a < before)
                && (buffered || e["state"] != "buffered"))
        })
        .cloned()
        .collect();
    let n = (all.len() - keep.len()) as u64;
    if n > 0 {
        s.put_meta(EVENTS, &Value::Array(keep))?;
    }
    Ok(n)
}

/// The steps that wait for an event type and key on a branch: longest wait first (`since`,
/// then target and step).
pub fn waits<S: Store + ?Sized>(
    s: &mut S,
    branch: &str,
    event_type: &str,
    key: &str,
    limit: usize,
) -> Result<Vec<Value>, BpaError> {
    let mut out: Vec<Value> = list(s, WAITS)?
        .into_iter()
        .filter(|w| w["branch"] == branch && w["event_type"] == event_type && w["key"] == key)
        .collect();
    out.sort_by_key(|w| {
        (
            w["since"].as_u64().unwrap_or_default(),
            text(w, "target"),
            w["step"].as_u64().unwrap_or_default(),
        )
    });
    out.truncate(limit);
    Ok(out)
}

/// Claim the timers due at `now` that no lease holds (or whose lease ended), earliest
/// first, for `holder` until `lease_until`; each claimed row carries its new `token`.
pub fn claim_timers<S: Store + ?Sized>(
    s: &mut S,
    now: &str,
    holder: &str,
    lease_until: &str,
    limit: usize,
) -> Result<Vec<Value>, BpaError> {
    let mut all = list(s, TIMERS)?;
    all.sort_by_key(timer_key);
    let mut out = Vec::new();
    for t in all.iter_mut() {
        if out.len() >= limit {
            break;
        }
        let due = t["due_at"].as_str().is_some_and(|d| d <= now);
        let free = t["lease_until"].as_str().is_none_or(|l| l <= now);
        if due && free {
            t["holder"] = json!(holder);
            t["lease_until"] = json!(lease_until);
            t["token"] = json!(t["token"].as_u64().unwrap_or_default() + 1);
            out.push(t.clone());
        }
    }
    if !out.is_empty() {
        s.put_meta(TIMERS, &Value::Array(all))?;
    }
    Ok(out)
}

/// The timers due at `now` (all when `None`) of one target (of all when `None`), on
/// every branch.
pub fn due_timers<S: Store + ?Sized>(
    s: &mut S,
    now: Option<&str>,
    target: Option<&str>,
    limit: usize,
) -> Result<Vec<Value>, BpaError> {
    let mut out: Vec<Value> = list(s, TIMERS)?
        .into_iter()
        .filter(|t| {
            now.is_none_or(|n| t["due_at"].as_str().is_some_and(|d| d <= n))
                && target.is_none_or(|x| t["target"] == x)
        })
        .collect();
    out.sort_by_key(timer_key);
    out.truncate(limit);
    Ok(out)
}

/// Remove one timer of a target on a branch.
pub fn remove_timer<S: Store + ?Sized>(
    s: &mut S,
    branch: &str,
    target: &str,
    step: u32,
) -> Result<bool, BpaError> {
    let all = list(s, TIMERS)?;
    let keep: Vec<Value> = all
        .iter()
        .filter(|t| !(t["target"] == target && t["step"] == step && branch_of(t) == branch))
        .cloned()
        .collect();
    if keep.len() == all.len() {
        return Ok(false);
    }
    s.put_meta(TIMERS, &Value::Array(keep))?;
    Ok(true)
}

/// Append a revision of a delegation.
pub fn put_delegation<S: Store + ?Sized>(s: &mut S, record: &Value) -> Result<u64, BpaError> {
    let mut all = list(s, DELEGATIONS)?;
    let revision = 1 + all
        .iter()
        .filter(|r| r["delegator"] == record["delegator"] && r["delegate"] == record["delegate"])
        .count() as u64;
    let mut rec = record.clone();
    rec["revision"] = json!(revision);
    all.push(rec);
    s.put_meta(DELEGATIONS, &Value::Array(all))?;
    Ok(revision)
}

/// Every revision, ordered by delegator, delegate and revision.
pub fn all_delegations<S: Store + ?Sized>(s: &mut S) -> Result<Vec<Value>, BpaError> {
    let mut all = list(s, DELEGATIONS)?;
    all.sort_by_key(|r| {
        (
            text(r, "delegator"),
            text(r, "delegate"),
            r["revision"].as_u64().unwrap_or_default(),
        )
    });
    Ok(all)
}

/// Of revisions in the order of [`all_delegations`], the latest of every pair, or all.
pub fn latest(all: Vec<Value>, history: bool) -> Vec<Value> {
    if history {
        return all;
    }
    let mut out: Vec<Value> = Vec::new();
    for r in all {
        match out.last_mut() {
            Some(l) if l["delegator"] == r["delegator"] && l["delegate"] == r["delegate"] => *l = r,
            _ => out.push(r),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use crate::{MemStore, Store};
    use serde_json::json;

    #[test]
    fn timers_and_delegations_in_memory() {
        let mut s = MemStore::default();
        s.put_work_timers(
            "t1",
            &[
                (0, "2026-03-02T00:00:00.000000Z".into()),
                (1, "2026-03-03T00:00:00.000000Z".into()),
            ],
        )
        .expect("put");
        s.put_work_timers("t2", &[(0, "2026-03-01T00:00:00.000000Z".into())])
            .expect("put");
        let due = s
            .due_work_timers("2026-03-02T00:00:00.000000Z", 10)
            .expect("due");
        assert_eq!(due.len(), 2);
        assert_eq!(due[0]["target"], "t2");
        assert!(s.remove_work_timer("t1", 0).expect("remove"));
        assert!(!s.remove_work_timer("t1", 0).expect("remove"));
        assert_eq!(s.work_timers("t1").expect("timers").len(), 1);
        s.put_work_timers("t1", &[]).expect("clear");
        assert!(s.work_timers("t1").expect("timers").is_empty());

        s.put_work_timers("t2", &[]).expect("clear");
        // rows of a flush: timers on a branch, waits and events; claims under leases
        let w = super::WorkWrite {
            rows: vec![super::WorkRows {
                target: "i1".into(),
                timers: vec![(3, "2026-03-01T00:00:00.000000Z".into())],
                waits: vec![(2, "Paid".into(), "\"k\"".into(), 7)],
            }],
            events: vec![
                json!({"event_id": "e1", "branch": "b", "event_type": "Paid", "key": "\"k\"",
                "state": "buffered", "arrived_at": "2026-03-01T00:00:00.000000Z"}),
            ],
            outcomes: vec![],
        };
        s.put_work("b", &w).expect("write");
        assert_eq!(s.work_timers("i1").expect("timers")[0]["branch"], "b");
        assert_eq!(
            s.work_waits("b", "Paid", "\"k\"", 10).expect("waits").len(),
            1
        );
        assert!(
            s.work_waits("main", "Paid", "\"k\"", 10)
                .expect("waits")
                .is_empty()
        );
        assert_eq!(
            s.buffered_work_events("b", "Paid", "\"k\"")
                .expect("buffer")
                .len(),
            1
        );
        assert_eq!(s.work_event("e1").expect("event").expect("some")["seq"], 1);
        let now = "2026-03-01T00:00:00.000000Z";
        let c = s
            .claim_work_timers(now, "n1", "2026-03-01T00:00:30.000000Z", 10)
            .expect("claim");
        assert_eq!((c.len(), c[0]["token"].as_u64()), (1, Some(1)));
        assert!(
            s.claim_work_timers(now, "n2", "2026-03-01T00:00:30.000000Z", 10)
                .expect("claim")
                .is_empty()
        );
        let later = "2026-03-01T00:00:30.000000Z";
        let c = s
            .claim_work_timers(later, "n2", "2026-03-01T00:01:00.000000Z", 10)
            .expect("claim");
        assert_eq!((c.len(), c[0]["token"].as_u64()), (1, Some(2)));
        s.put_work(
            "b",
            &super::WorkWrite {
                rows: vec![super::WorkRows {
                    target: "i1".into(),
                    ..Default::default()
                }],
                events: vec![],
                outcomes: vec![],
            },
        )
        .expect("clear");
        assert!(s.work_timers("i1").expect("timers").is_empty());
        assert!(
            s.work_waits("b", "Paid", "\"k\"", 10)
                .expect("waits")
                .is_empty()
        );
        assert_eq!(
            s.sweep_work_events("2026-03-02T00:00:00.000000Z", false)
                .expect("sweep"),
            0
        );
        assert_eq!(
            s.sweep_work_events("2026-03-02T00:00:00.000000Z", true)
                .expect("sweep"),
            1
        );

        let d = json!({"delegator": "a", "delegate": "b"});
        assert_eq!(s.put_delegation(&d).expect("put"), 1);
        let mut e = d.clone();
        e["until"] = json!("2026-03-16T00:00:00.000000Z");
        assert_eq!(s.put_delegation(&e).expect("put"), 2);
        let cur = s.delegation("a", "b").expect("get").expect("some");
        assert_eq!(cur["revision"], 2);
        assert_eq!(cur["until"], "2026-03-16T00:00:00.000000Z");
        assert_eq!(s.delegations(false).expect("list").len(), 1);
        assert_eq!(s.delegations(true).expect("list").len(), 2);
        assert!(s.delegation("b", "a").expect("get").is_none());
    }
}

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
//! The functions here are the default implementation of the [`Store`] methods over the
//! settings keys `work_timers` and `delegations` (memory store, overlays).

use crate::Store;
use serde_json::{Value, json};
use ubos_types::BpaError;

const TIMERS: &str = "work_timers";
const DELEGATIONS: &str = "delegations";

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

/// The order of timers: due time, target, step.
fn timer_key(t: &Value) -> (String, String, u64) {
    (
        text(t, "due_at"),
        text(t, "target"),
        t["step"].as_u64().unwrap_or_default(),
    )
}

/// Replace the timers of a target.
pub fn put_timers<S: Store + ?Sized>(
    s: &mut S,
    target: &str,
    timers: &[(u32, String)],
) -> Result<(), BpaError> {
    let mut all: Vec<Value> = list(s, TIMERS)?
        .into_iter()
        .filter(|t| t["target"] != target)
        .collect();
    for (step, due_at) in timers {
        all.push(json!({"target": target, "step": step, "due_at": due_at}));
    }
    all.sort_by_key(timer_key);
    s.put_meta(TIMERS, &Value::Array(all))
}

/// The timers due at `now` (all when `None`) of one target (of all when `None`).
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

/// Remove one timer.
pub fn remove_timer<S: Store + ?Sized>(
    s: &mut S,
    target: &str,
    step: u32,
) -> Result<bool, BpaError> {
    let all = list(s, TIMERS)?;
    let keep: Vec<Value> = all
        .iter()
        .filter(|t| !(t["target"] == target && t["step"] == step))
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

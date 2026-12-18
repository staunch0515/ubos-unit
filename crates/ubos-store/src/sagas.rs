//! Storage of the recorded outcomes of saga attempts (PH-2 step 6c, DEC-105; STD-TXN-081,
//! DSN-DVM-564, -565).
//!
//! The outcome of a step process or compensation process of a saga is recorded once under
//! the key `(branch, saga, step, attempt, phase)`:
//! `{branch, saga, step, attempt, phase, outcome, code?, result?, process_id?, cseq?,
//! recorded_at}` with `outcome` one of `ok`, `error` and `timed_out`. The first record
//! under a key stands; a later one is refused. A commit carries the `ok` outcome of its
//! process in its flush ([`crate::WorkWrite::outcomes`]), and the flush fails like a moved
//! head when the key is taken: this is the fence of a timeout (finding S-1).
//!
//! The functions here are the default implementation of the [`Store`] methods over
//! settings keys (memory store, overlays); the PostgreSQL adapter keeps the table
//! `saga_outcome`.

use crate::Store;
use serde_json::Value;
use ubos_types::BpaError;

fn list_key(branch: &str, saga: &str) -> String {
    format!("saga_outcomes:{branch}:{saga}")
}

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or_default()
}

/// True when two records have the same key.
fn same_key(a: &Value, b: &Value) -> bool {
    ["branch", "saga", "step", "attempt", "phase"]
        .iter()
        .all(|k| a.get(*k) == b.get(*k))
}

/// The recorded outcomes of a saga on a branch, in the order recorded.
pub fn list<S: Store + ?Sized>(
    s: &mut S,
    branch: &str,
    saga: &str,
) -> Result<Vec<Value>, BpaError> {
    Ok(s.meta(&list_key(branch, saga))?
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default())
}

/// The outcome recorded under the key of `key` (a record or its key members).
pub fn get<S: Store + ?Sized>(s: &mut S, key: &Value) -> Result<Option<Value>, BpaError> {
    Ok(list(s, text(key, "branch"), text(key, "saga"))?
        .into_iter()
        .find(|r| same_key(r, key)))
}

/// Record an outcome when its key is free; false, storing nothing, when it is taken.
pub fn put<S: Store + ?Sized>(s: &mut S, rec: &Value) -> Result<bool, BpaError> {
    let (branch, saga) = (text(rec, "branch"), text(rec, "saga"));
    let mut all = list(s, branch, saga)?;
    if all.iter().any(|r| same_key(r, rec)) {
        return Ok(false);
    }
    all.push(rec.clone());
    s.put_meta(&list_key(branch, saga), &Value::Array(all))?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use crate::{MemStore, Store};
    use serde_json::json;

    #[test]
    fn the_first_outcome_under_a_key_stands() {
        let mut s = MemStore::default();
        let key =
            json!({"branch": "b", "saga": "s1", "step": "pay", "attempt": 1, "phase": "forward"});
        let mut ok = key.clone();
        ok["outcome"] = json!("ok");
        let mut late = key.clone();
        late["outcome"] = json!("timed_out");
        assert!(s.saga_outcome(&key).expect("get").is_none());
        assert!(s.put_saga_outcome(&ok).expect("put"));
        assert!(!s.put_saga_outcome(&late).expect("put"));
        assert_eq!(
            s.saga_outcome(&key).expect("get").expect("some")["outcome"],
            "ok"
        );
        let mut second = key.clone();
        second["attempt"] = json!(2);
        second["outcome"] = json!("error");
        assert!(s.put_saga_outcome(&second).expect("put"));
        let all = s.saga_outcomes("b", "s1").expect("list");
        assert_eq!(all.len(), 2);
        assert_eq!(all[1]["attempt"], 2);
        assert!(s.saga_outcomes("main", "s1").expect("list").is_empty());
    }
}

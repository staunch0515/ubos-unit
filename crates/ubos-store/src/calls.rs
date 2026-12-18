//! Storage of the connector calls made before a commit and of the record of exchanges
//! (PH-2 step 6b, DEC-105; STD-TXN-051, STD-ISA-090, DSN-DVM-536).
//!
//! * **Calls before commit.** A process that calls a connector before its commit has one
//!   record `{process_id, branch, state, lease_until, revision, calls, compensations}`,
//!   written outside its commit. `state` is `open` while the process runs, `committing`
//!   from the fence before its commit, and `settled` or `compensated` at its end. Every
//!   write is a compare-and-set on `revision`.
//! * **Exchanges.** The exchanges with the outside world, in order.
//!
//! The functions here are the default implementation of the [`Store`] methods over
//! settings keys (memory store, overlays); the PostgreSQL adapter keeps the tables
//! `connector_call` and `connector_exchange`.

use crate::Store;
use serde_json::{Value, json};
use ubos_types::BpaError;

const INDEX: &str = "connector_calls";
const COUNT: &str = "exchange_n";

fn key(process: &str) -> String {
    format!("connector_calls:{process}")
}

/// The states of a record whose process has not ended.
pub fn unsettled(state: &str) -> bool {
    matches!(state, "open" | "committing")
}

/// The record of a process.
pub fn rec<S: Store + ?Sized>(s: &mut S, process: &str) -> Result<Option<Value>, BpaError> {
    s.meta(&key(process))
}

/// Store a record when the stored revision is `expect`.
pub fn put<S: Store + ?Sized>(
    s: &mut S,
    process: &str,
    rec: &Value,
    expect: Option<u64>,
) -> Result<bool, BpaError> {
    let k = key(process);
    let stored = s.meta(&k)?.map(|r| r["revision"].as_u64().unwrap_or(0));
    if stored != expect {
        return Ok(false);
    }
    if stored.is_none() {
        let mut ids = s
            .meta(INDEX)?
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        ids.push(json!(process));
        s.put_meta(INDEX, &Value::Array(ids))?;
    }
    s.put_meta(&k, rec)?;
    Ok(true)
}

/// The processes whose record is unsettled with a lease that passed at `now`, oldest
/// first.
pub fn due<S: Store + ?Sized>(
    s: &mut S,
    now: &str,
    limit: usize,
) -> Result<Vec<String>, BpaError> {
    let ids = s
        .meta(INDEX)?
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default();
    let mut out = Vec::new();
    for id in ids.iter().filter_map(Value::as_str) {
        if out.len() >= limit {
            break;
        }
        let Some(r) = s.meta(&key(id))? else {
            continue;
        };
        let state = r["state"].as_str().unwrap_or_default();
        if unsettled(state) && r["lease_until"].as_str().unwrap_or_default() <= now {
            out.push(id.to_string());
        }
    }
    Ok(out)
}

/// Append an exchange.
pub fn push_exchange<S: Store + ?Sized>(s: &mut S, rec: &Value) -> Result<(), BpaError> {
    let n = s.meta(COUNT)?.and_then(|v| v.as_u64()).unwrap_or(0) + 1;
    s.put_meta(&format!("exchange:{n:012}"), rec)?;
    s.put_meta(COUNT, &json!(n))
}

/// The exchanges in order.
pub fn exchanges<S: Store + ?Sized>(s: &mut S) -> Result<Vec<Value>, BpaError> {
    let n = s.meta(COUNT)?.and_then(|v| v.as_u64()).unwrap_or(0);
    let mut out = Vec::new();
    for k in 1..=n {
        if let Some(r) = s.meta(&format!("exchange:{k:012}"))? {
            out.push(r);
        }
    }
    Ok(out)
}

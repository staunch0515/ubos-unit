//! `ubos-bench balance`: balance reads with and without a declared balance projection and
//! the flush cost of maintaining one (PH-2 step 3e; FR-LEDG-031, DSN-DVM-420, -421), in
//! memory or on PostgreSQL.
//!
//! The dataset is one ledger class `Movement` keyed by `item` (`--keys` values) with the
//! decimal amount `quantity`, appended in commits of `--per-commit` entries with valid
//! dates spread over 336 days. The run loads `--entries` entries without a projection and
//! then, in this order:
//!
//! 1. appends `--tail` more commits, still without a projection (`append.before`);
//! 2. reads `ledger_totals` of one key at the head and at a valid date in the middle of the
//!    range by a scan of the entries of the key (`totals.scan`, `totals_asof.scan`);
//! 3. declares the synchronous projection `by_item`, which builds its rows from the
//!    entries (`build`), and reads the same totals from the projection
//!    (`totals.projection`, `totals_asof.projection`) and the projection itself for one key
//!    (`balance`) and for every key, against a scan of all entries (`all_keys`);
//! 4. appends `--tail` commits with the projection maintained in the flush
//!    (`append.with`);
//! 5. writes the checkpoints of the keys with `--checkpoint-every` delta rows and reads one
//!    key again (`balance_checkpointed`); verifies the projection against the entries;
//! 6. drops the projection and appends `--tail` commits (`append.after`).
//!
//! The flush overhead per append is `append.with` less the mean of `append.before` and
//! `append.after` (the two bracket the growth of the dataset).

use std::time::Instant;

use serde_json::{Value, json};
use ubos_dvm::Engine;
use ubos_store::{MemStore, PgStore};
use ubos_types::BpaError;

use crate::run::summary;

const BRANCH: &str = "feature/bench";

fn opt<T: std::str::FromStr>(args: &[String], k: &str, d: T) -> T {
    args.iter()
        .position(|a| a == k)
        .and_then(|i| args.get(i + 1))
        .and_then(|v| v.parse().ok())
        .unwrap_or(d)
}

fn uuid(i: u64) -> String {
    format!("01890a5d-ac9e-7000-8000-{i:012x}")
}

fn classes() -> Value {
    let f = |n: &str, t: &str| json!({"name": n, "type": t, "label": n, "description": n});
    json!([{
        "name": "Movement", "namespace": "bench.balance", "kind": "ledger", "label": "Movement",
        "description": "Movement", "parent": "DataObject", "schema_version": 1,
        "fields": [f("item", "text"), f("quantity", "decimal")],
        "ledger": {"key": ["item"], "amounts": ["quantity"], "double_entry": false},
    }])
}

fn date(day: u64) -> String {
    format!(
        "2026-{:02}-{:02}T00:00:00.000000Z",
        day / 28 + 1,
        day % 28 + 1
    )
}

struct Params {
    entries: u64,
    keys: u64,
    per_commit: u64,
    rounds: u64,
    tail: u64,
}

/// Append the entries `from..to` in commits of `per_commit`; returns µs per entry.
fn append(e: &mut Engine, p: &Params, from: u64, to: u64) -> Result<f64, BpaError> {
    let t0 = Instant::now();
    let mut i = from;
    while i < to {
        let n = p.per_commit.min(to - i);
        let changes: Vec<Value> = (i..i + n)
            .map(|k| {
                let r = k.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 16;
                json!({"op": "append", "class": "Movement", "entry_id": uuid(k),
                    "valid_at": date((k % p.entries) * 336 / p.entries),
                    "ledger_key": {"item": format!("i-{:06}", r % p.keys)},
                    "body": {"quantity": format!("{}.{:02}", r % 1_000, (r >> 12) % 100)}})
            })
            .collect();
        e.commit(&json!({"branch": BRANCH, "changes": changes}))?;
        i += n;
    }
    Ok(t0.elapsed().as_secs_f64() * 1e6 / (to - from).max(1) as f64)
}

fn timed(
    e: &mut Engine,
    rounds: u64,
    input: impl Fn(u64) -> Value,
    read: impl Fn(&mut Engine, &Value) -> Result<Value, BpaError>,
) -> Result<(Value, Vec<Value>), BpaError> {
    let mut lat = Vec::new();
    let mut out = Vec::new();
    for r in 0..rounds {
        let i = input(r);
        let t = Instant::now();
        let v = read(e, &i)?;
        lat.push(t.elapsed().as_micros() as u64);
        out.push(v);
    }
    Ok((summary(lat), out))
}

/// `ubos-bench balance`.
pub fn balance(args: &[String], url: &str) -> Result<Value, BpaError> {
    let p = Params {
        entries: opt(args, "--entries", 100_000),
        keys: opt(args, "--keys", 1_000),
        per_commit: opt(args, "--per-commit", 1_000),
        rounds: opt(args, "--rounds", 50),
        tail: opt(args, "--tail", 10),
    };
    let every: u64 = opt(args, "--checkpoint-every", 100);
    let backend: String = opt(args, "--backend", "memory".to_string());
    let key = |r: u64| format!("i-{:06}", (r * 7919) % p.keys);
    let totals =
        |r: u64| json!({"class": "Movement", "branch": BRANCH, "ledger_key": {"item": key(r)}});
    let totals_asof = |r: u64| {
        let mut v = totals(r);
        v["asof"] = json!(date(168));
        v
    };
    let one = |r: u64| json!({"projection": "by_item", "branch": BRANCH, "key": {"item": key(r)}});
    let all = |_: u64| json!({"projection": "by_item", "branch": BRANCH});
    let scan = |_: u64| json!({"projection": "by_item", "branch": BRANCH, "scan": true});
    let few = p.rounds.clamp(1, 5);
    let tail = p.tail * p.per_commit;

    let mut e = match backend.as_str() {
        "postgres" => Engine::new(Box::new(PgStore::connect(url)?.with_fixed_scope()))?,
        _ => Engine::new(Box::new(MemStore::default()))?,
    };
    e.load_genesis(&classes(), None)?;
    e.other("create_branch", &json!({"name": BRANCH, "from": "main"}))?;
    let load_us = append(&mut e, &p, 0, p.entries)?;
    let before_us = append(&mut e, &p, p.entries, p.entries + tail)?;
    let (scan_totals, want) = timed(&mut e, p.rounds, totals, |e, i| e.ledger_totals(i))?;
    let (scan_asof, want_asof) = timed(&mut e, p.rounds, totals_asof, |e, i| e.ledger_totals(i))?;

    let t = Instant::now();
    let declared = e.declare_projection(&json!({"name": "by_item", "class": "Movement"}))?;
    let build_ms = t.elapsed().as_secs_f64() * 1000.0;
    let (proj_totals, got) = timed(&mut e, p.rounds, totals, |e, i| e.ledger_totals(i))?;
    let (proj_asof, got_asof) = timed(&mut e, p.rounds, totals_asof, |e, i| e.ledger_totals(i))?;
    let (bal, _) = timed(&mut e, p.rounds, one, |e, i| e.balance(i))?;
    let (all_proj, a) = timed(&mut e, few, all, |e, i| e.balance(i))?;
    let (all_scan, b) = timed(&mut e, few, scan, |e, i| e.balance(i))?;

    let with_us = append(&mut e, &p, p.entries + tail, p.entries + 2 * tail)?;
    let t = Instant::now();
    let checkpoints = e.checkpoint_projections(&json!({"every": every}))?;
    let checkpoint_ms = t.elapsed().as_secs_f64() * 1000.0;
    let (bal_cp, _) = timed(&mut e, p.rounds, one, |e, i| e.balance(i))?;
    let t = Instant::now();
    let verified = e.verify_projections(&json!({}))?;
    let verify_ms = t.elapsed().as_secs_f64() * 1000.0;
    e.drop_projection(&json!({"name": "by_item"}))?;
    let after_us = append(&mut e, &p, p.entries + 2 * tail, p.entries + 3 * tail)?;

    let equal = want == got
        && want_asof == got_asof
        && a.first().map(|v| &v["balances"]) == b.first().map(|v| &v["balances"]);
    let without_us = (before_us + after_us) / 2.0;
    Ok(json!({
        "benchmark": "balance", "requirement": "FR-LEDG-031",
        "params": {"entries": p.entries, "keys": p.keys, "per_commit": p.per_commit,
            "rounds": p.rounds, "tail_commits": p.tail, "backend": backend,
            "checkpoint_every": every,
            "build": if cfg!(debug_assertions) { "debug" } else { "release" }},
        "result": {
            "errors": u64::from(!equal) + verified["findings"].as_array().map_or(1, Vec::len) as u64,
            "same_results": equal,
            "load_us_per_entry": load_us,
            "append": {"before_us_per_entry": before_us, "with_us_per_entry": with_us,
                "after_us_per_entry": after_us, "without_us_per_entry": without_us,
                "overhead_us_per_entry": with_us - without_us,
                "overhead_percent": (with_us - without_us) * 100.0 / without_us},
            "build": {"ms": build_ms, "projection": declared},
            "totals": {"scan": scan_totals, "projection": proj_totals},
            "totals_asof": {"scan": scan_asof, "projection": proj_asof},
            "balance": bal, "balance_checkpointed": bal_cp,
            "checkpoint": {"ms": checkpoint_ms, "result": checkpoints},
            "verify_ms": verify_ms,
            "all_keys": {"projection": all_proj, "scan": all_scan},
        },
    }))
}

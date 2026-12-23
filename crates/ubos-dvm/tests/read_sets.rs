//! The read set of a serializable process beyond the objects it read (PH-3 part 4d,
//! DEC-121 item 1a, finding LV-23; STD-TXN-022, DSN-DVM-511): a total read with
//! `read.balance` and the result of a query made by the logic take part in the conflict
//! check of the commit.
//!
//! The data is neutral: `Slip` is a ledger class of quantities per item, `Hold` a class
//! of reservations of an item. A function checks that an item has enough quantity — the
//! total of its ledger key, less the open holds found by a query — and then appends a slip
//! or creates a hold. The second execution "from the same base" is the commit of another
//! process between the run and the flush of the first attempt (`interfere`, STD-CONF-005).
//!
//! Every test runs on the in-memory store and, when `UBOS_TEST_DATABASE` names a
//! PostgreSQL connection string, on PostgreSQL as well (each test in its own VAE scope).

use serde_json::{Value, json};
use ubos_dvm::Adapter;
use ubos_types::BpaError;

const NOW: &str = "2026-11-02T09:00:00.000000Z";
const BRANCH: &str = "feature/work";

/// The adapters a test runs on: `(backend, adapter)`.
fn adapters(test: &str) -> Vec<(&'static str, Adapter)> {
    let mut out = vec![("memory", Adapter::new().expect("memory adapter"))];
    match std::env::var("UBOS_TEST_DATABASE") {
        Ok(url) => {
            // one tenant per test, so that the tests of this file run side by side
            let n = test
                .bytes()
                .fold(0u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b)));
            let tenant = format!("01890a5d-4d00-7000-8000-{:012x}", n);
            let vae = format!("01890a5d-4d00-7001-8000-{:012x}", n);
            out.push((
                "postgres",
                Adapter::postgres_scope(&url, &tenant, &vae).expect("postgres adapter"),
            ));
        }
        Err(_) => eprintln!("UBOS_TEST_DATABASE not set: {test} runs in memory only"),
    }
    out
}

fn ok(a: &mut Adapter, op: &str, input: Value) -> Value {
    a.execute(op, &input)
        .unwrap_or_else(|e| panic!("{op} {input}: {e} {:?}", e.details))
}

fn fails(a: &mut Adapter, op: &str, input: Value) -> BpaError {
    match a.execute(op, &input) {
        Ok(v) => panic!("{op} {input} gave {v}"),
        Err(e) => e,
    }
}

fn uuid(n: u32) -> String {
    format!("01890a5d-4d0f-7{:03x}-8000-{:012x}", n & 0xfff, n)
}

fn field(name: &str, type_: &str) -> Value {
    json!({"name": name, "type": type_, "label": name, "description": name})
}

/// `take`: append a slip of `-n` when the total of the item holds `n`. `hold`: create a
/// hold of `n` when the total less the holds of the item holds `n`. Both read first and
/// write what they do not read back; `name` selects the declarations of the function.
fn functions() -> Value {
    let balance = json!({"do": "read.balance", "as": "b",
        "args": {"class": "\"Slip\"", "ledger_key": {"item": "params.item"}}});
    let short = json!({"fail": "RULE.INVARIANT_VIOLATED", "message": "short: not enough quantity"});
    let take = json!([
        balance,
        {"if": "params.n > decimal(b.totals.quantity)", "then": [short]},
        {"do": "commit.append", "args": {"class": "\"Slip\"", "ledger_key": {"item": "params.item"},
            "fields": {"item": "params.item", "quantity": "round(0 - params.n, 0)"}}},
        {"return": "decimal(b.totals.quantity) - params.n"},
    ]);
    let hold = json!([
        balance,
        {"do": "search.query", "as": "found", "args": {"query": {"from": "\"Hold\"",
            "where": "concat(\"this.item == \\\"\", params.item, \"\\\"\")", "limit": 100}}},
        {"let": "held", "value": "0"},
        {"each": "h", "in": "found.items", "body": [
            {"do": "read.get", "args": {"target": "h"}, "as": "x"},
            {"let": "held", "value": "held + x.fields.quantity"},
        ]},
        {"if": "params.n > decimal(b.totals.quantity) - held", "then": [short]},
        {"do": "commit.create", "args": {"class": "\"Hold\"", "slug": "params.slug",
            "fields": {"item": "params.item", "quantity": "round(params.n, 0)"}}},
        {"return": "decimal(b.totals.quantity) - held - params.n"},
    ]);
    let f = |body: &Value, params: Value, serializable: bool, retryable: bool| {
        let mut f = json!({"params": params, "body": body});
        if serializable {
            f["serializable"] = json!(true);
        }
        if retryable {
            f["retryable"] = json!(true);
        }
        f
    };
    let (tp, hp) = (json!(["item", "n"]), json!(["item", "n", "slug"]));
    json!({
        "take": f(&take, tp.clone(), false, false),
        "take_s": f(&take, tp.clone(), true, false),
        "take_sr": f(&take, tp.clone(), true, true),
        "take_r": f(&take, tp, false, true),
        "hold": f(&hold, hp.clone(), false, false),
        "hold_s": f(&hold, hp.clone(), true, false),
        "hold_sr": f(&hold, hp, true, true),
    })
}

/// A VAE with the classes, the logic and 10 units of the item `a` (and of `b`).
fn start(a: &mut Adapter) {
    ok(a, "reset", json!({}));
    ok(a, "set_now", json!({"now": NOW}));
    let classes = json!([
        {"name": "Slip", "namespace": "acme.stock", "kind": "ledger", "parent": "DataObject",
            "label": "Slip", "description": "A quantity of an item", "schema_version": 1,
            "fields": [field("item", "text"), field("quantity", "decimal")],
            "ledger": {"key": ["item"], "amounts": ["quantity"], "double_entry": false}},
        {"name": "Hold", "namespace": "acme.stock", "kind": "definition", "parent": "DataObject",
            "label": "Hold", "description": "A reservation of an item", "schema_version": 1,
            "fields": [field("item", "text"), field("quantity", "decimal")]},
    ]);
    ok(a, "load_genesis", json!({"classes": classes}));
    ok(a, "create_branch", json!({"name": BRANCH, "from": "main"}));
    let names: Vec<String> = functions()
        .as_object()
        .expect("functions")
        .keys()
        .cloned()
        .collect();
    let logic = json!({"name": "acme.stock", "abi": "1.0", "profile": "standard",
        "capabilities": ["commit", "read", "run", "search"], "exports": names,
        "state": "committed", "tier": "host", "source": {"functions": functions()}});
    ok(
        a,
        "commit",
        json!({"branch": BRANCH, "changes": [
            {"op": "create", "object_id": uuid(50), "class": "Logic", "slug": "acme-stock",
                "body": logic},
            slip(1, "a", "10"),
            slip(2, "b", "10"),
        ]}),
    );
}

fn slip(n: u32, item: &str, quantity: &str) -> Value {
    json!({"op": "append", "class": "Slip", "ledger_key": {"item": item}, "entry_id": uuid(700 + n),
        "body": {"item": item, "quantity": quantity}})
}

fn hold(n: u32, item: &str, quantity: &str) -> Value {
    json!({"op": "create", "class": "Hold", "object_id": uuid(800 + n),
        "slug": format!("other-{n}"), "body": {"item": item, "quantity": quantity}})
}

/// The execution of `function` as process `n`, with the commit of another process before
/// the flush of its first attempt.
fn run(function: &str, n: u32, args: Value, other: Value) -> Value {
    json!({"branch": BRANCH, "asset": "acme.stock", "function": function, "args": args,
        "entropy_seed": format!("{n:064x}"), "process": {"process_id": uuid(n)},
        "interfere": [{"attempt": 1, "changes": [other]}]})
}

fn total(a: &mut Adapter, item: &str) -> Value {
    ok(
        a,
        "ledger_totals",
        json!({"branch": BRANCH, "class": "Slip", "ledger_key": {"item": item}}),
    )["totals"]["quantity"]
        .clone()
}

fn holds(a: &mut Adapter, item: &str) -> usize {
    ok(
        a,
        "query",
        json!({"branch": BRANCH, "from": "Hold", "where": format!("this.item == \"{item}\"")}),
    )["objects"]
        .as_array()
        .map_or(0, Vec::len)
}

/// LV-23 as found: a process that is not serializable compares the bases of its updates
/// only (STD-TXN-021), so both executions commit and the total goes below zero.
#[test]
fn without_the_serializable_mode_both_executions_commit() {
    for (backend, mut a) in adapters("both_commit") {
        let a = &mut a;
        start(a);
        let out = ok(
            a,
            "execute",
            run("take", 100, json!(["a", 7]), slip(10, "a", "-7")),
        );
        assert_eq!(out["attempts"], json!(1), "{backend}: {out}");
        assert_eq!(total(a, "a"), json!("-4"), "{backend}");
        let out = ok(
            a,
            "execute",
            run("hold", 101, json!(["b", 7, "h-1"]), hold(1, "b", "7")),
        );
        assert_eq!(out["attempts"], json!(1), "{backend}: {out}");
        assert_eq!(holds(a, "b"), 2, "{backend}");
    }
}

/// A serializable process whose balance read another commit changed is refused.
#[test]
fn a_balance_read_takes_part_in_the_conflict_check() {
    for (backend, mut a) in adapters("balance_read") {
        let a = &mut a;
        start(a);
        let e = fails(
            a,
            "execute",
            run("take_s", 100, json!(["a", 7]), slip(10, "a", "-7")),
        );
        assert_eq!(e.code, "TXN.READ_SET_CHANGED", "{backend}: {e}");
        let d = e.details.clone().unwrap_or_default();
        assert_eq!(d["reads"][0]["kind"], json!("balance"), "{backend}: {d}");
        assert_eq!(d["reads"][0]["class"], json!("Slip"), "{backend}: {d}");
        assert_eq!(
            d["reads"][0]["ledger_key"],
            json!({"item": "a"}),
            "{backend}: {d}"
        );
        assert_eq!(
            total(a, "a"),
            json!("3"),
            "{backend}: only the other commit"
        );
        let p = ok(a, "process_info", json!({"process_id": uuid(100)}));
        assert_eq!(p["state"], json!("failed"), "{backend}: {p}");
        // the request names the mode as well as the function (STD-CONF-005 `execute`)
        let mut i = run("take", 101, json!(["a", 2]), slip(11, "a", "-2"));
        i["serializable"] = json!(true);
        let e = fails(a, "execute", i);
        assert_eq!(e.code, "TXN.READ_SET_CHANGED", "{backend}: {e}");
        assert_eq!(total(a, "a"), json!("1"), "{backend}");
    }
}

/// A retryable function runs again on the new snapshot (STD-TXN-023): it meets the
/// business refusal when the quantity is gone and commits when enough is left.
#[test]
fn a_retried_execution_decides_on_the_new_total() {
    for (backend, mut a) in adapters("retried_total") {
        let a = &mut a;
        start(a);
        let e = fails(
            a,
            "execute",
            run("take_sr", 100, json!(["a", 7]), slip(10, "a", "-7")),
        );
        assert_eq!(e.code, "RULE.INVARIANT_VIOLATED", "{backend}: {e}");
        assert_eq!(total(a, "a"), json!("3"), "{backend}");
        let out = ok(
            a,
            "execute",
            run("take_sr", 101, json!(["b", 4]), slip(11, "b", "-5")),
        );
        assert_eq!(out["attempts"], json!(2), "{backend}: {out}");
        assert_eq!(out["result"], json!("1"), "{backend}: {out}");
        assert_eq!(total(a, "b"), json!("1"), "{backend}");
        // a function that is retryable and not serializable is not retried: nothing fails
        let out = ok(
            a,
            "execute",
            run("take_r", 102, json!(["b", 1]), slip(12, "b", "-1")),
        );
        assert_eq!(out["attempts"], json!(1), "{backend}: {out}");
        assert_eq!(total(a, "b"), json!("-1"), "{backend}");
    }
}

/// The result of a query is part of the read set: an object that comes to match it (a
/// phantom) is a conflict.
#[test]
fn a_query_takes_part_in_the_conflict_check() {
    for (backend, mut a) in adapters("query_read") {
        let a = &mut a;
        start(a);
        let e = fails(
            a,
            "execute",
            run("hold_s", 100, json!(["a", 7, "h-1"]), hold(1, "a", "7")),
        );
        assert_eq!(e.code, "TXN.READ_SET_CHANGED", "{backend}: {e}");
        let d = e.details.clone().unwrap_or_default();
        assert_eq!(d["reads"][0]["kind"], json!("query"), "{backend}: {d}");
        assert_eq!(d["reads"][0]["from"], json!("Hold"), "{backend}: {d}");
        assert_eq!(holds(a, "a"), 1, "{backend}");
        // retried, it finds the hold of the other process and refuses
        let e = fails(
            a,
            "execute",
            run("hold_sr", 101, json!(["b", 7, "h-2"]), hold(2, "b", "7")),
        );
        assert_eq!(e.code, "RULE.INVARIANT_VIOLATED", "{backend}: {e}");
        assert_eq!(holds(a, "b"), 1, "{backend}");
        // ... and commits when the rest is enough
        let out = ok(
            a,
            "execute",
            run("hold_sr", 102, json!(["b", 2, "h-3"]), hold(3, "b", "1")),
        );
        assert_eq!(out["attempts"], json!(2), "{backend}: {out}");
        assert_eq!(out["result"], json!("0"), "{backend}: {out}");
        assert_eq!(holds(a, "b"), 3, "{backend}");
    }
}

/// A commit that changes nothing the process read is no conflict: another ledger key,
/// an object outside the predicate of the query.
#[test]
fn a_commit_outside_the_read_set_is_no_conflict() {
    for (backend, mut a) in adapters("outside") {
        let a = &mut a;
        start(a);
        let out = ok(
            a,
            "execute",
            run("take_s", 100, json!(["a", 7]), slip(10, "b", "-7")),
        );
        assert_eq!(out["attempts"], json!(1), "{backend}: {out}");
        assert_eq!(total(a, "a"), json!("3"), "{backend}");
        let out = ok(
            a,
            "execute",
            run("hold_s", 101, json!(["a", 3, "h-1"]), hold(1, "b", "3")),
        );
        assert_eq!(out["attempts"], json!(1), "{backend}: {out}");
        assert_eq!(holds(a, "a"), 1, "{backend}");
        // an entry of the key that is not valid at the asof of the read changes no total
        let mut later = slip(11, "a", "-3");
        later["valid_at"] = json!("2027-06-01");
        let out = ok(a, "execute", run("take_s", 102, json!(["a", 3]), later));
        assert_eq!(out["attempts"], json!(1), "{backend}: {out}");
    }
}

/// Several writers of one PostgreSQL store at once (several nodes on one VAE): each runs
/// the serializable, retryable `take` of 4 against a total of 10 on a connection of its
/// own. Whatever the order of their flushes, exactly two commit and the others meet the
/// business refusal — the range reads are compared at the head the commit extends.
#[test]
fn writers_of_one_store_at_once_do_not_overdraw() {
    let Ok(url) = std::env::var("UBOS_TEST_DATABASE") else {
        eprintln!("UBOS_TEST_DATABASE not set: writers_of_one_store_at_once runs on PostgreSQL");
        return;
    };
    let mut a = Adapter::postgres_scope(
        &url,
        "01890a5d-4d00-7000-8000-0000000000aa",
        "01890a5d-4d00-7001-8000-0000000000aa",
    )
    .expect("adapter");
    start(&mut a);
    let scope = a.engine_mut().store.scope().expect("scope");
    const WRITERS: u32 = 6;
    for round in 0..3u32 {
        // 10 units of a fresh item per round
        let item = format!("r{round}");
        ok(
            &mut a,
            "commit",
            json!({"branch": BRANCH, "changes": [slip(20 + round, &item, "10")]}),
        );
        let handles: Vec<_> = (0..WRITERS)
            .map(|w| {
                let (url, scope, item) = (url.clone(), scope.clone(), item.clone());
                std::thread::spawn(move || {
                    let mut b = Adapter::postgres_existing(
                        &url,
                        &scope.tenant,
                        &scope.vae,
                        &scope.authority,
                    )
                    .expect("writer");
                    b.engine_mut().now = NOW.to_string();
                    let n = 1000 + round * 100 + w;
                    b.execute(
                        "execute",
                        &json!({"branch": BRANCH, "asset": "acme.stock", "function": "take_sr",
                            "args": [item, 4], "entropy_seed": format!("{n:064x}"),
                            "max_attempts": WRITERS + 2,
                            "process": {"process_id": uuid(n)}}),
                    )
                })
            })
            .collect();
        let (mut done, mut short) = (0, 0);
        for h in handles {
            match h.join().expect("writer thread") {
                Ok(_) => done += 1,
                Err(e) if e.code == "RULE.INVARIANT_VIOLATED" => short += 1,
                Err(e) => panic!("round {round}: {e} {:?}", e.details),
            }
        }
        assert_eq!((done, short), (2, WRITERS - 2), "round {round}");
        a.engine_mut().branch_cache.clear();
        assert_eq!(total(&mut a, &item), json!("2"), "round {round}");
    }
}

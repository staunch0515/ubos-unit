//! Declared balance projections (PH-2 step 3e, DEC-098): the acceptance criteria of
//! FR-LEDG-031 (declared projections, read in the snapshot of the commit), FR-LEDG-033
//! (freshness: the watermark, `min_commit`, `ANL.PROJECTION_STALE`), FR-ANL-021 and
//! DSN-DVM-423 (rebuild from the entries, the verifier) and DSN-DVM-420, -421 (deltas in
//! the flush, checkpoints, balances equal to the sums of the entries at both times).
//!
//! The classes of the tests are neutral: `Bucket` is a class below the genesis class
//! `LedgerNode`, `Line` a ledger class keyed by a bucket with a money and a decimal
//! amount, `Slip` a second ledger class.
//!
//! Every test runs on the in-memory store and, when `UBOS_TEST_DATABASE` names a
//! PostgreSQL connection string, on PostgreSQL as well (each test in its own VAE scope).

use serde_json::{Value, json};
use ubos_dvm::Adapter;
use ubos_dvm::store::DeltaRow;
use ubos_types::BpaError;

const NOW: &str = "2026-11-02T09:00:00.000000Z";

fn scope(test: &str) -> (String, String) {
    let n = test
        .bytes()
        .fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b)));
    (
        format!("01890a5d-3e00-7000-8000-{:012x}", n),
        format!("01890a5d-3e00-7001-8000-{:012x}", n),
    )
}

/// The adapters a test runs on: `(backend, adapter)`.
fn adapters(test: &str) -> Vec<(&'static str, Adapter)> {
    let mut out = vec![("memory", Adapter::new().expect("memory adapter"))];
    match std::env::var("UBOS_TEST_DATABASE") {
        Ok(url) => {
            let (tenant, vae) = scope(test);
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
    format!("01890a5d-ac9e-7{:03x}-8000-{:012x}", n & 0xfff, n)
}

fn field(name: &str, type_: &str) -> Value {
    json!({"name": name, "type": type_, "label": name, "description": name})
}

fn class(name: &str, parent: &str, fields: Vec<Value>) -> Value {
    json!({"name": name, "label": name, "description": name, "namespace": "t.projection",
        "parent": parent, "kind": "definition", "schema_version": 1, "fields": fields})
}

fn ledger(name: &str, fields: Vec<Value>, decl: Value) -> Value {
    let mut c = class(name, "DataObject", fields);
    c["kind"] = json!("ledger");
    c["ledger"] = decl;
    c
}

fn classes() -> Vec<Value> {
    let mut node = field("node", "reference");
    node["constraints"] = json!({"target_class": "Bucket"});
    vec![
        class("Bucket", "LedgerNode", vec![]),
        ledger(
            "Line",
            vec![
                node,
                field("amount", "money"),
                field("quantity", "decimal"),
                field("memo", "text"),
            ],
            json!({"key": ["node"], "amounts": ["amount", "quantity"], "double_entry": false}),
        ),
        ledger(
            "Slip",
            vec![field("item", "text"), field("quantity", "decimal")],
            json!({"key": ["item"], "amounts": ["quantity"], "double_entry": false}),
        ),
    ]
}

/// A started adapter with the buckets `top` over `a` (`a1`, `a2`) and `b`; returns the URI
/// prefix of the buckets.
fn start(a: &mut Adapter) -> String {
    ok(a, "reset", json!({}));
    ok(a, "set_now", json!({"now": NOW}));
    ok(a, "load_genesis", json!({"classes": classes()}));
    let pre = format!("ubos://{}/Bucket/", a.engine_mut().store.authority());
    let bucket = |n: u32, slug: &str, parent: Option<&str>| {
        let mut body = json!({"name": slug});
        if let Some(p) = parent {
            body["parent"] = json!(format!("{pre}{p}"));
        }
        json!({"op": "create", "class": "Bucket", "object_id": uuid(n), "slug": slug,
            "body": body, "valid": {"from": "2026-01-01"}})
    };
    commit(
        a,
        "main",
        json!([
            bucket(1, "top", None),
            bucket(2, "a", Some("top")),
            bucket(3, "a1", Some("a")),
            bucket(4, "a2", Some("a")),
            bucket(5, "b", Some("top")),
        ]),
    );
    pre
}

fn commit(a: &mut Adapter, branch: &str, changes: Value) -> u64 {
    ok(a, "commit", json!({"branch": branch, "changes": changes}))["cseq"]
        .as_u64()
        .expect("cseq")
}

fn money(amount: &str, currency: &str) -> Value {
    json!({"amount": amount, "currency": currency})
}

/// An appended line: `n` its identifier, `slug` the bucket, an amount of a currency, a
/// quantity and a valid date.
fn line(n: u32, pre: &str, slug: &str, amount: Value, quantity: &str, valid_at: &str) -> Value {
    json!({"op": "append", "class": "Line", "entry_id": uuid(1000 + n),
        "ledger_key": {"node": format!("{pre}{slug}")},
        "body": {"amount": amount, "quantity": quantity, "memo": format!("m{}", n % 2)},
        "valid_at": valid_at})
}

fn key(pre: &str, slug: &str) -> Value {
    json!({"node": format!("{pre}{slug}")})
}

fn head(a: &mut Adapter, branch: &str) -> u64 {
    ok(a, "branch_info", json!({"name": branch}))["head_cseq"]
        .as_u64()
        .or_else(|| {
            a.engine_mut()
                .store
                .branch(branch)
                .expect("branch")
                .map(|b| b.head_cseq)
        })
        .expect("head")
}

/// The balances of a projection at coordinates, from the projection and from the
/// entries; the two must agree.
fn checked_balance(a: &mut Adapter, backend: &str, input: Value) -> Value {
    let got = ok(a, "balance", input.clone());
    assert_eq!(got["source"], json!("projection"), "{backend} {input}");
    let mut scan = input.clone();
    scan["scan"] = json!(true);
    let want = ok(a, "balance", scan);
    assert_eq!(want["source"], json!("entries"), "{backend}");
    assert_eq!(got["balances"], want["balances"], "{backend} {input}");
    got
}

/// `by_node`: a sync projection grouped by the ledger key.
fn declare(a: &mut Adapter) {
    ok(
        a,
        "declare_projection",
        json!({"name": "by_node", "class": "Line"}),
    );
}

fn clean(a: &mut Adapter, backend: &str) {
    let r = ok(a, "verify_projections", json!({}));
    assert_eq!(r["findings"], json!([]), "{backend}");
}

// ---- FR-LEDG-031, FR-LEDG-032, DSN-DVM-420: declared, maintained in the flush ----

#[test]
fn a_sync_projection_reflects_every_commit_at_both_times() {
    for (backend, mut a) in adapters("both_times") {
        let a = &mut a;
        let pre = start(a);
        let info = ok(
            a,
            "declare_projection",
            json!({"name": "by_node", "class": "Line"}),
        );
        assert_eq!(
            info["projections"][0]["group_by"],
            json!(["node"]),
            "{backend}"
        );
        assert_eq!(
            info["projections"][0]["amounts"],
            json!(["amount", "quantity"])
        );
        assert_eq!(info["projections"][0]["mode"], json!("sync"));
        ok(
            a,
            "declare_projection",
            json!({"name": "by_memo", "class": "Line", "group_by": ["memo"],
                "amounts": ["amount"]}),
        );
        // FR-LEDG-031 acceptance 1: the balance read at the commit includes its movement
        let c1 = commit(
            a,
            "main",
            json!([
                line(1, &pre, "a1", money("100.00", "USD"), "1.5", "2026-03-10"),
                line(2, &pre, "a1", money("40.00", "EUR"), "2", "2026-03-12"),
                line(3, &pre, "b", money("7.25", "USD"), "0.125", "2026-03-10"),
            ]),
        );
        let b = ok(
            a,
            "balance",
            json!({"projection": "by_node", "key": key(&pre, "a1")}),
        );
        assert_eq!(
            b["balances"],
            json!([{"key": key(&pre, "a1"), "entries": 2,
                "amounts": {"amount": [money("40.00", "EUR"), money("100.00", "USD")],
                    "quantity": "3.5"}}]),
            "{backend}"
        );
        // FR-LEDG-033: the read names the commit it reflects
        let commit_id = ok(a, "commit_info", json!({"branch": "main", "cseq": c1}))["commit_id"]
            .as_str()
            .map(str::to_string);
        assert_eq!(b["fresh"], json!(true));
        assert_eq!(b["watermark"]["cseq"], json!(c1), "{backend}");
        assert_eq!(b["evaluated_at"]["main"], b["watermark"]["commit_id"]);
        if let Some(id) = &commit_id {
            assert_eq!(b["watermark"]["commit_id"], json!(id), "{backend}");
        }
        // a back-valued posting: valid before the first commit's entries, committed later
        let c2 = commit(
            a,
            "main",
            json!([line(
                4,
                &pre,
                "a1",
                money("-30.00", "USD"),
                "1",
                "2026-03-05"
            )]),
        );
        // FR-LEDG-032 acceptance 1: the four combinations of asof and time
        let at = |a: &mut Adapter, time: u64, asof: &str| {
            checked_balance(
                a,
                backend,
                json!({"projection": "by_node", "key": key(&pre, "a1"), "time": time,
                    "asof": asof}),
            )["balances"][0]["amounts"]["amount"]
                .clone()
        };
        assert_eq!(at(a, c1, "2026-03-05"), json!([]), "{backend}");
        assert_eq!(at(a, c1, "2026-03-10"), json!([money("100.00", "USD")]));
        assert_eq!(at(a, c2, "2026-03-05"), json!([money("-30.00", "USD")]));
        assert_eq!(
            at(a, c2, "2026-03-10"),
            json!([money("70.00", "USD")]),
            "{backend}"
        );
        assert_eq!(
            at(a, c2, "2026-03-31"),
            json!([money("40.00", "EUR"), money("70.00", "USD")])
        );
        // every group at once, and the other selectors of a read
        let all = checked_balance(a, backend, json!({"projection": "by_node"}));
        assert_eq!(all["balances"].as_array().map(Vec::len), Some(2));
        assert_eq!(
            all["balances"][1],
            json!({"key": key(&pre, "b"), "entries": 1,
                "amounts": {"amount": [money("7.25", "USD")], "quantity": "0.125"}}),
            "{backend}"
        );
        if let Some(id) = &commit_id {
            let by_commit = ok(
                a,
                "balance",
                json!({"projection": "by_node", "key": key(&pre, "a1"), "commit": id}),
            );
            assert_eq!(by_commit["balances"], b["balances"], "{backend}");
            assert_eq!(by_commit["watermark"]["cseq"], json!(c1));
        }
        // grouped by a body field
        let memo = ok(a, "balance", json!({"projection": "by_memo"}));
        assert_eq!(
            memo["balances"],
            json!([
                {"key": {"memo": "m0"}, "entries": 2,
                    "amounts": {"amount": [money("40.00", "EUR"), money("-30.00", "USD")]}},
                {"key": {"memo": "m1"}, "entries": 2,
                    "amounts": {"amount": [money("107.25", "USD")]}},
            ]),
            "{backend}"
        );
        // a key without entries has an empty balance; a key of other fields is refused
        let none = ok(
            a,
            "balance",
            json!({"projection": "by_node", "key": key(&pre, "a2")}),
        );
        assert_eq!(
            none["balances"],
            json!([{"key": key(&pre, "a2"), "entries": 0,
                "amounts": {"amount": [], "quantity": []}}])
        );
        assert_eq!(
            fails(
                a,
                "balance",
                json!({"projection": "by_node", "key": {"memo": "m0"}})
            )
            .code,
            "MODEL.INVALID_VALUE"
        );
        assert_eq!(
            fails(a, "balance", json!({"projection": "nope"})).code,
            "IAM.NOT_FOUND"
        );
        // FR-LEDG-033: a commit that does not exist yet is not reflected
        let e = fails(
            a,
            "balance",
            json!({"projection": "by_node", "min_commit": c2 + 1}),
        );
        assert_eq!(e.code, "ANL.PROJECTION_STALE", "{backend}");
        assert_eq!(
            ok(
                a,
                "balance",
                json!({"projection": "by_node", "min_commit": c2})
            )["fresh"],
            json!(true)
        );
        clean(a, backend);
    }
}

#[test]
fn declarations_are_checked() {
    for (backend, mut a) in adapters("declarations") {
        let a = &mut a;
        start(a);
        let code = |a: &mut Adapter, d: Value| fails(a, "declare_projection", d).code;
        assert_eq!(
            code(a, json!({"name": "p", "class": "Bucket"})),
            "MODEL.INVALID_VALUE",
            "{backend}"
        );
        assert_eq!(
            code(
                a,
                json!({"name": "p", "class": "Line", "amounts": ["memo"]})
            ),
            "MODEL.INVALID_VALUE"
        );
        assert_eq!(
            code(
                a,
                json!({"name": "p", "class": "Line", "group_by": ["nope"]})
            ),
            "MODEL.INVALID_VALUE"
        );
        assert_eq!(
            code(a, json!({"class": "Line"})),
            "MODEL.DECLARATION_INCOMPLETE"
        );
        ok(
            a,
            "declare_projection",
            json!({"name": "p", "class": "Line"}),
        );
        // the same declaration again changes nothing; another one of the name is refused
        ok(
            a,
            "declare_projection",
            json!({"name": "p", "class": "Line"}),
        );
        assert_eq!(
            code(a, json!({"name": "p", "class": "Slip"})),
            "MODEL.INVALID_VALUE",
            "{backend}"
        );
        assert_eq!(
            ok(a, "projections", json!({}))["projections"]
                .as_array()
                .map(Vec::len),
            Some(1)
        );
        ok(a, "drop_projection", json!({"name": "p"}));
        assert_eq!(
            fails(a, "drop_projection", json!({"name": "p"})).code,
            "IAM.NOT_FOUND"
        );
        ok(
            a,
            "declare_projection",
            json!({"name": "p", "class": "Slip"}),
        );
    }
}

// ---- the projection replaces the scans of totals and roll-ups without changing them ----

#[test]
fn totals_and_rollups_are_the_same_with_and_without_a_projection() {
    for (backend, mut a) in adapters("same_results") {
        let a = &mut a;
        let pre = start(a);
        let c1 = commit(
            a,
            "main",
            json!([
                line(1, &pre, "a1", money("100.00", "USD"), "1.5", "2026-03-10"),
                line(2, &pre, "a1", money("40.00", "EUR"), "2", "2026-03-12"),
                line(3, &pre, "a2", money("7.25", "USD"), "0.125", "2026-03-10"),
                line(4, &pre, "b", money("0.005", "USD"), "1", "2026-03-11"),
            ]),
        );
        let c2 = commit(
            a,
            "main",
            json!([
                line(5, &pre, "a1", money("-100.00", "USD"), "-1.5", "2026-03-04"),
                line(6, &pre, "a2", money("3", "JPY"), "4.000", "2026-03-20"),
            ]),
        );
        ok(
            a,
            "create_branch",
            json!({"name": "feature/x", "from": "main"}),
        );
        commit(
            a,
            "feature/x",
            json!([line(7, &pre, "a1", money("9.00", "USD"), "1", "2026-03-15")]),
        );
        let mut reads: Vec<(&str, Value)> = Vec::new();
        for slug in ["a1", "a2", "b", "a"] {
            for extra in [
                json!({}),
                json!({"time": c1}),
                json!({"asof": "2026-03-10"}),
                json!({"time": c1, "asof": "2026-03-10"}),
                json!({"time": c2, "asof": "2026-03-04"}),
                json!({"branch": "feature/x"}),
                json!({"branch": "feature/x", "asof": "2026-03-12"}),
                json!({"branch": "feature/x", "time": c1}),
            ] {
                let mut i = json!({"class": "Line", "ledger_key": key(&pre, slug)});
                for (k, v) in extra.as_object().into_iter().flatten() {
                    i[k] = v.clone();
                }
                reads.push(("ledger_totals", i));
            }
        }
        // a key that is not the ledger key of the class finds nothing, either way
        reads.push((
            "ledger_totals",
            json!({"class": "Line", "ledger_key": {"node": format!("{pre}a1"), "memo": "m0"}}),
        ));
        reads.push((
            "ledger_totals",
            json!({"class": "Slip", "ledger_key": {"item": "x"}}),
        ));
        for slug in ["top", "a", "a1", "b"] {
            for extra in [
                json!({"detail": true}),
                json!({"time": c1}),
                json!({"asof": "2026-03-10", "detail": true}),
                json!({"branch": "feature/x", "detail": true}),
            ] {
                let mut i = json!({"class": "Line", "node": format!("{pre}{slug}")});
                for (k, v) in extra.as_object().into_iter().flatten() {
                    i[k] = v.clone();
                }
                reads.push(("ledger_rollup", i));
            }
        }
        let before: Vec<Value> = reads.iter().map(|(op, i)| ok(a, op, i.clone())).collect();
        // sanity of the scanned results
        assert_eq!(
            before[0]["totals"],
            json!({"amount": [money("40.00", "EUR"), money("0.00", "USD")], "quantity": "2"}),
            "{backend}"
        );
        assert_eq!(before[0]["entries"], json!(3));
        // the projection over the existing entries is built at its declaration
        let info = ok(
            a,
            "declare_projection",
            json!({"name": "by_node", "class": "Line"}),
        );
        for b in info["projections"][0]["branches"]
            .as_array()
            .expect("branches")
        {
            assert_eq!(b["state"], json!("current"), "{backend}");
        }
        let after: Vec<Value> = reads.iter().map(|(op, i)| ok(a, op, i.clone())).collect();
        for ((read, x), y) in reads.iter().zip(&before).zip(&after) {
            assert_eq!(x, y, "{backend} {} {}", read.0, read.1);
        }
        // and it stays the same for entries appended after the declaration
        ok(a, "drop_projection", json!({"name": "by_node"}));
        commit(
            a,
            "main",
            json!([line(
                8,
                &pre,
                "a2",
                money("1.10", "USD"),
                "0.5",
                "2026-03-21"
            )]),
        );
        let before: Vec<Value> = reads.iter().map(|(op, i)| ok(a, op, i.clone())).collect();
        ok(
            a,
            "declare_projection",
            json!({"name": "by_node", "class": "Line"}),
        );
        ok(a, "drop_projection", json!({"name": "by_node"}));
        ok(
            a,
            "declare_projection",
            json!({"name": "by_node", "class": "Line", "build": false}),
        );
        // pending: the reads fall back to the entries
        let pending: Vec<Value> = reads.iter().map(|(op, i)| ok(a, op, i.clone())).collect();
        assert_eq!(before, pending, "{backend}");
        ok(a, "rebuild_projection", json!({"name": "by_node"}));
        let rebuilt: Vec<Value> = reads.iter().map(|(op, i)| ok(a, op, i.clone())).collect();
        assert_eq!(before, rebuilt, "{backend}");
        clean(a, backend);
    }
}

// ---- branches, merges and reverts; DSN-DVM-420 acceptance 2 ----

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

fn random_lines(rng: &mut Rng, next: &mut u32, pre: &str) -> Value {
    let slugs = ["a1", "a2", "b"];
    let units = ["USD", "EUR", "JPY"];
    let mut out = Vec::new();
    for _ in 0..1 + rng.below(4) {
        *next += 1;
        let unit = units[rng.below(3) as usize];
        let cents = rng.below(200_001) as i64 - 100_000;
        let amount = if unit == "JPY" {
            cents.to_string()
        } else {
            format!(
                "{}{}.{:02}",
                if cents < 0 { "-" } else { "" },
                cents.abs() / 100,
                cents.abs() % 100
            )
        };
        out.push(line(
            *next,
            pre,
            slugs[rng.below(3) as usize],
            money(&amount, unit),
            &format!("{}.{:03}", rng.below(50), rng.below(1000)),
            &format!("2026-03-{:02}", 1 + rng.below(28)),
        ));
    }
    Value::Array(out)
}

#[test]
fn branches_merges_and_reverts_keep_the_projection_equal_to_the_entries() {
    for (backend, mut a) in adapters("branches") {
        let a = &mut a;
        let pre = start(a);
        declare(a);
        let mut rng = Rng(423);
        let mut next = 0u32;
        let check = |a: &mut Adapter, rng: &mut Rng, branch: &str| {
            let top = head(a, branch);
            for _ in 0..4 {
                let mut i = json!({"projection": "by_node", "branch": branch,
                    "time": rng.below(top + 1)});
                if rng.below(3) > 0 {
                    i["asof"] = json!(format!("2026-03-{:02}", 1 + rng.below(28)));
                }
                if rng.below(2) > 0 {
                    i["key"] = key(&pre, ["a1", "a2", "b"][rng.below(3) as usize]);
                }
                checked_balance(a, backend, i);
            }
        };
        for round in 0..3 {
            for _ in 0..3 {
                let changes = random_lines(&mut rng, &mut next, &pre);
                commit(a, "main", changes);
            }
            check(a, &mut rng, "main");
            // a branch reads the rows of main up to its fork point and its own after it
            let branch = format!("feature/r{round}");
            ok(a, "create_branch", json!({"name": branch, "from": "main"}));
            for _ in 0..2 {
                let changes = random_lines(&mut rng, &mut next, &pre);
                commit(a, &branch, changes);
            }
            let changes = random_lines(&mut rng, &mut next, &pre);
            let reversal_ids: serde_json::Map<String, Value> = changes
                .as_array()
                .expect("changes")
                .iter()
                .enumerate()
                .map(|(k, c)| {
                    (
                        c["entry_id"].as_str().expect("entry").to_string(),
                        json!(uuid(5000 + next * 10 + k as u32)),
                    )
                })
                .collect();
            let on_main = commit(a, "main", changes);
            check(a, &mut rng, &branch);
            check(a, &mut rng, "main");
            // the merge appends the entries of the branch to main, with their deltas
            let before = ok(a, "balance", json!({"projection": "by_node"}));
            ok(a, "merge", json!({"source": branch, "target": "main"}));
            let after = checked_balance(a, backend, json!({"projection": "by_node"}));
            assert_ne!(before["balances"], after["balances"], "{backend}");
            check(a, &mut rng, "main");
            check(a, &mut rng, &branch);
            // a revert of a commit of main reverses its entries
            let before = ok(a, "balance", json!({"projection": "by_node"}));
            ok(
                a,
                "revert",
                json!({"branch": "main", "time": on_main, "reversal_ids": reversal_ids}),
            );
            let after = checked_balance(a, backend, json!({"projection": "by_node"}));
            assert_ne!(before["balances"], after["balances"], "{backend}");
            check(a, &mut rng, "main");
            clean(a, backend);
        }
        // nothing differs from a rebuild (FR-ANL-021 acceptance 1): the rows of every
        // branch are the same before and after
        let rows = |a: &mut Adapter| -> Vec<Vec<(u64, DeltaRow)>> {
            let store = &mut a.engine_mut().store;
            let mut out = Vec::new();
            for b in store.branch_names().expect("branches") {
                let mut r = store.delta_rows(&b, "by_node").expect("rows");
                r.sort_by(|x, y| format!("{x:?}").cmp(&format!("{y:?}")));
                out.push(r);
            }
            out
        };
        let before = rows(a);
        assert!(before.iter().map(Vec::len).sum::<usize>() > 30, "{backend}");
        let r = ok(a, "rebuild_projection", json!({"name": "by_node"}));
        assert_eq!(r["swapped"], json!(true));
        assert_eq!(rows(a), before, "{backend}");
        clean(a, backend);
    }
}

// ---- FR-LEDG-033: freshness ----

#[test]
fn a_projection_declared_over_existing_entries_is_built_or_pending() {
    for (backend, mut a) in adapters("pending") {
        let a = &mut a;
        let pre = start(a);
        commit(
            a,
            "main",
            json!([line(
                1,
                &pre,
                "a1",
                money("100.00", "USD"),
                "1",
                "2026-03-10"
            )]),
        );
        ok(
            a,
            "create_branch",
            json!({"name": "feature/x", "from": "main"}),
        );
        commit(
            a,
            "feature/x",
            json!([line(2, &pre, "a1", money("5.00", "USD"), "1", "2026-03-11")]),
        );
        // not built: pending on the branches that exist
        let info = ok(
            a,
            "declare_projection",
            json!({"name": "by_node", "class": "Line", "build": false}),
        );
        let states = |info: &Value| -> Vec<(String, String)> {
            info["projections"][0]["branches"]
                .as_array()
                .expect("branches")
                .iter()
                .map(|b| {
                    (
                        b["branch"].as_str().expect("branch").to_string(),
                        b["state"].as_str().expect("state").to_string(),
                    )
                })
                .collect()
        };
        assert_eq!(
            states(&info),
            vec![
                ("feature/x".to_string(), "pending".to_string()),
                ("main".to_string(), "pending".to_string())
            ],
            "{backend}"
        );
        // entries appended meanwhile are projected, but the balance is not served
        commit(
            a,
            "main",
            json!([line(3, &pre, "a1", money("1.00", "USD"), "1", "2026-03-12")]),
        );
        let read = json!({"projection": "by_node", "key": key(&pre, "a1")});
        let e = fails(a, "balance", read.clone());
        assert_eq!(e.code, "ANL.PROJECTION_STALE", "{backend}");
        assert_eq!(
            e.details.as_ref().map(|d| d["branches"].clone()),
            Some(json!(["main"]))
        );
        // from the entries when asked
        let mut scan = read.clone();
        scan["scan"] = json!(true);
        let scanned = ok(a, "balance", scan);
        assert_eq!(scanned["source"], json!("entries"), "{backend}");
        assert_eq!(
            scanned["balances"][0]["amounts"]["amount"],
            json!([money("101.00", "USD")])
        );
        // the verifier names the pending branches instead of comparing them
        let v = ok(a, "verify_projections", json!({}));
        assert_eq!(v["findings"].as_array().map(Vec::len), Some(2), "{backend}");
        assert_eq!(v["findings"][0]["check"], json!("projection_pending"));
        // a rebuild of one branch: main is current; the other branch still is not, but it
        // reads main alone at a commit before its fork
        ok(
            a,
            "rebuild_projection",
            json!({"name": "by_node", "branch": "main"}),
        );
        let got = ok(a, "balance", read.clone());
        assert_eq!(got["balances"], scanned["balances"], "{backend}");
        let mut on_branch = read.clone();
        on_branch["branch"] = json!("feature/x");
        assert_eq!(
            fails(a, "balance", on_branch.clone()).code,
            "ANL.PROJECTION_STALE",
            "{backend}"
        );
        ok(a, "rebuild_projection", json!({"name": "by_node"}));
        assert_eq!(
            ok(a, "balance", on_branch)["balances"][0]["amounts"]["amount"],
            json!([money("105.00", "USD")]),
            "{backend}"
        );
        let info = ok(a, "projections", json!({"name": "by_node"}));
        assert!(states(&info).iter().all(|(_, s)| s == "current"));
        // a branch created after the declaration needs no rebuild
        ok(
            a,
            "create_branch",
            json!({"name": "feature/y", "from": "main"}),
        );
        commit(
            a,
            "feature/y",
            json!([line(4, &pre, "a1", money("2.00", "USD"), "1", "2026-03-13")]),
        );
        let mut on_new = read.clone();
        on_new["branch"] = json!("feature/y");
        assert_eq!(
            ok(a, "balance", on_new)["balances"][0]["amounts"]["amount"],
            json!([money("103.00", "USD")]),
            "{backend}"
        );
        clean(a, backend);
    }
}

#[test]
fn an_async_projection_names_the_commit_it_reflects() {
    for (backend, mut a) in adapters("async") {
        let a = &mut a;
        let pre = start(a);
        ok(
            a,
            "declare_projection",
            json!({"name": "later", "class": "Line", "mode": "async"}),
        );
        let built = head(a, "main");
        let c1 = commit(
            a,
            "main",
            json!([line(
                1,
                &pre,
                "a1",
                money("100.00", "USD"),
                "1",
                "2026-03-10"
            )]),
        );
        let c2 = commit(
            a,
            "main",
            json!([line(2, &pre, "a1", money("5.00", "USD"), "1", "2026-03-11")]),
        );
        let read = json!({"projection": "later", "key": key(&pre, "a1")});
        // FR-LEDG-033: the read returns the watermark — the projection lags by 2 commits
        let b = ok(a, "balance", read.clone());
        assert_eq!(b["fresh"], json!(false), "{backend}");
        assert_eq!(b["watermark"]["cseq"], json!(built), "{backend}");
        assert_ne!(b["watermark"]["commit_id"], b["evaluated_at"]["main"]);
        assert_eq!(b["balances"][0]["entries"], json!(0));
        let info = ok(a, "projections", json!({"name": "later"}));
        assert_eq!(
            info["projections"][0]["branches"][0],
            json!({"branch": "main", "state": "lagging", "watermark": built, "head": c2}),
            "{backend}"
        );
        // FR-LEDG-033 acceptance 1: read with min_commit equal to the head
        let mut at_least = read.clone();
        at_least["min_commit"] = json!(c2);
        let e = fails(a, "balance", at_least.clone());
        assert_eq!(e.code, "ANL.PROJECTION_STALE", "{backend}");
        assert_eq!(
            e.details.as_ref().map(|d| d["watermark"]["cseq"].clone()),
            Some(json!(built))
        );
        // the entries answer when asked
        let mut scan = at_least.clone();
        scan["scan"] = json!(true);
        let scanned = ok(a, "balance", scan);
        assert_eq!(scanned["source"], json!("entries"));
        assert_eq!(scanned["fresh"], json!(true));
        assert_eq!(
            scanned["balances"][0]["amounts"]["amount"],
            json!([money("105.00", "USD")])
        );
        // refreshed: it reflects the head; a read at an earlier commit is exact
        ok(a, "rebuild_projection", json!({"name": "later"}));
        let b = ok(a, "balance", at_least);
        assert_eq!(b["fresh"], json!(true), "{backend}");
        assert_eq!(b["watermark"]["cseq"], json!(c2));
        assert_eq!(b["balances"], scanned["balances"], "{backend}");
        let mut earlier = read.clone();
        earlier["time"] = json!(c1);
        assert_eq!(
            ok(a, "balance", earlier)["balances"][0]["amounts"]["amount"],
            json!([money("100.00", "USD")]),
            "{backend}"
        );
        // behind again after the next commit, at the refreshed commit
        commit(
            a,
            "main",
            json!([line(3, &pre, "a1", money("1.00", "USD"), "1", "2026-03-12")]),
        );
        let b = ok(a, "balance", read);
        assert_eq!(b["fresh"], json!(false));
        assert_eq!(b["watermark"]["cseq"], json!(c2), "{backend}");
        assert_eq!(
            b["balances"][0]["amounts"]["amount"],
            json!([money("105.00", "USD")])
        );
        clean(a, backend);
    }
}

// ---- DSN-DVM-423, DSN-DVM-092, FR-ANL-021: rebuild and verifier; checkpoints ----

#[test]
fn a_corrupted_projection_is_found_and_rebuilt() {
    for (backend, mut a) in adapters("corrupted") {
        let a = &mut a;
        let pre = start(a);
        declare(a);
        let mut rng = Rng(92);
        let mut next = 0u32;
        for _ in 0..6 {
            let changes = random_lines(&mut rng, &mut next, &pre);
            commit(a, "main", changes);
        }
        let read = json!({"projection": "by_node", "key": key(&pre, "a1")});
        let good = checked_balance(a, backend, read.clone());
        clean(a, backend);
        // a row that no entry stands for, and a row with another amount
        let group = format!(r#"["{pre}a1"]"#);
        let bogus = |field: &str, unit: &str, valid_at: &str, amount: &str| DeltaRow {
            projection: "by_node".into(),
            key: group.clone(),
            field: field.into(),
            unit: unit.into(),
            valid_at: valid_at.into(),
            amount: amount.into(),
        };
        let existing = a
            .engine_mut()
            .store
            .delta_rows("main", "by_node")
            .expect("rows")
            .into_iter()
            .find(|(_, r)| r.key == group && r.field == "amount")
            .expect("a row of a1");
        let mut changed = existing.1.clone();
        changed.amount = "0.01".into();
        a.engine_mut()
            .store
            .put_deltas(
                "main",
                "by_node",
                &[
                    (2, bogus("amount", "CHF", "2026-03-01", "12.00")),
                    (existing.0, changed),
                ],
                false,
            )
            .expect("corruption");
        // DSN-DVM-092 acceptance 1: the affected keys are reported
        let v = ok(a, "verify_projections", json!({"name": "by_node"}));
        let findings = v["findings"].as_array().expect("findings");
        assert_eq!(findings.len(), 2, "{backend} {v}");
        assert!(
            findings
                .iter()
                .all(|f| f["check"] == json!("balance_delta"))
        );
        assert!(
            findings
                .iter()
                .any(|f| f["key"].as_str().is_some_and(|k| k.contains("CHF"))
                    && f["detail"] == json!("recomputed no row, stored 12")),
            "{backend} {v}"
        );
        assert_eq!(v["buckets_differing"], json!(1));
        let wrong = ok(a, "balance", read.clone());
        assert_ne!(wrong["balances"], good["balances"], "{backend}");
        // DSN-DVM-423 acceptance 1: rebuilt, it equals the verifier's expected values
        let r = ok(
            a,
            "rebuild_projection",
            json!({"name": "by_node", "branch": "main"}),
        );
        assert_eq!(r["swapped"], json!(true), "{backend}");
        clean(a, backend);
        assert_eq!(
            checked_balance(a, backend, read.clone())["balances"],
            good["balances"],
            "{backend}"
        );

        // checkpoints (DSN-DVM-420, -421): reads at every coordinate stay the same
        let top = head(a, "main");
        let mut reads = Vec::new();
        for time in 0..=top + 3 {
            for asof in [
                None,
                Some("2026-03-01"),
                Some("2026-03-14"),
                Some("2026-03-28"),
            ] {
                for slug in [Some("a1"), Some("b"), None] {
                    let mut i = json!({"projection": "by_node", "time": time});
                    if let Some(x) = asof {
                        i["asof"] = json!(x);
                    }
                    if let Some(k) = slug {
                        i["key"] = key(&pre, k);
                    }
                    reads.push(i);
                }
            }
        }
        let run = |a: &mut Adapter, reads: &[Value]| -> Vec<Value> {
            reads
                .iter()
                .map(|i| match a.execute("balance", i) {
                    Ok(v) => v["balances"].clone(),
                    Err(e) => json!(e.code),
                })
                .collect()
        };
        let n = ok(
            a,
            "checkpoint_projections",
            json!({"name": "by_node", "every": 2}),
        );
        assert_eq!(n["keys"], json!(3), "{backend}");
        // back-valued and later entries after the checkpoint
        for _ in 0..3 {
            let changes = random_lines(&mut rng, &mut next, &pre);
            commit(a, "main", changes);
        }
        let with = run(a, &reads);
        assert_eq!(
            ok(
                a,
                "checkpoint_projections",
                json!({"name": "by_node", "every": 1})
            )["keys"],
            json!(3)
        );
        assert_eq!(run(a, &reads), with, "{backend}");
        for i in reads.iter().filter(|i| i["time"].as_u64() <= Some(top + 3)) {
            checked_balance(a, backend, i.clone());
        }
        assert!(
            !a.engine_mut()
                .store
                .checkpoint_rows("main", "by_node")
                .expect("checkpoints")
                .is_empty()
        );
        clean(a, backend);
        // a rebuild drops the checkpoints with the rows it replaces; reads are unchanged
        ok(a, "rebuild_projection", json!({"name": "by_node"}));
        assert!(
            a.engine_mut()
                .store
                .checkpoint_rows("main", "by_node")
                .expect("checkpoints")
                .is_empty()
        );
        assert_eq!(run(a, &reads), with, "{backend}");
        // a wrong checkpoint is found: corrupt the rows under a checkpoint
        ok(
            a,
            "checkpoint_projections",
            json!({"name": "by_node", "every": 1}),
        );
        a.engine_mut()
            .store
            .put_deltas(
                "main",
                "by_node",
                &[(2, bogus("amount", "CHF", "2026-03-01", "1.00"))],
                false,
            )
            .expect("corruption");
        let v = ok(a, "verify_projections", json!({"name": "by_node"}));
        assert_eq!(v["findings"].as_array().map(Vec::len), Some(1), "{backend}");
    }
}

#[test]
fn a_group_of_commits_writes_its_deltas() {
    for (backend, mut a) in adapters("group") {
        let a = &mut a;
        let pre = start(a);
        declare(a);
        let inputs: Vec<Value> = (1..=4)
            .map(|n| {
                json!({"branch": "main", "changes": [line(n, &pre, "a1",
                    money(&format!("{n}.00"), "USD"), "1", "2026-03-10")]})
            })
            .collect();
        let results = a.engine_mut().commit_group(&inputs).expect("group");
        assert!(results.iter().all(Result::is_ok), "{backend}");
        let b = checked_balance(
            a,
            backend,
            json!({"projection": "by_node", "key": key(&pre, "a1")}),
        );
        assert_eq!(
            b["balances"][0]["amounts"]["amount"],
            json!([money("10.00", "USD")]),
            "{backend}"
        );
        assert_eq!(b["balances"][0]["entries"], json!(4));
        clean(a, backend);
    }
}

#[test]
fn declarations_survive_a_reopened_vae() {
    let Ok(url) = std::env::var("UBOS_TEST_DATABASE") else {
        eprintln!("UBOS_TEST_DATABASE not set: the reopen test needs PostgreSQL");
        return;
    };
    let (tenant, vae) = scope("reopen");
    let mut a = Adapter::postgres_scope(&url, &tenant, &vae).expect("postgres adapter");
    let pre = start(&mut a);
    declare(&mut a);
    commit(
        &mut a,
        "main",
        json!([line(
            1,
            &pre,
            "a1",
            money("100.00", "USD"),
            "1",
            "2026-03-10"
        )]),
    );
    let scope = a.engine_mut().store.scope().expect("scope");
    drop(a);
    // a second engine over the same VAE knows the declarations and keeps maintaining them
    let mut b = Adapter::postgres_existing(&url, &scope.tenant, &scope.vae, &scope.authority)
        .expect("reopened");
    ok(&mut b, "set_now", json!({"now": NOW}));
    commit(
        &mut b,
        "main",
        json!([line(2, &pre, "a1", money("5.00", "USD"), "1", "2026-03-11")]),
    );
    let got = checked_balance(
        &mut b,
        "postgres",
        json!({"projection": "by_node", "key": key(&pre, "a1")}),
    );
    assert_eq!(
        got["balances"][0]["amounts"]["amount"],
        json!([money("105.00", "USD")])
    );
    clean(&mut b, "postgres");
}

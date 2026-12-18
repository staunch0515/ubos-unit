//! Simulation of rule changes and impact analysis (PH-2 step 5c, DEC-103): STD-LGS-044 of
//! BPA 1.0-rc9 with DSN-DVM-760 (simulation branches, nothing released), DSN-DVM-761
//! (historical simulation with differences), DSN-DVM-762 (budgets and stored runs),
//! DSN-DVM-763 (live impact count), FR-RULE-071…074, FR-DEV-041 and FR-DEV-042, through the
//! adapter operation `simulate` and the kernel operations `simulation_diff` and
//! `rule_impact`.
//!
//! The classes are neutral: `Parcel` has an amount and the command ports `rate` (its
//! logic evaluates the decision table `tiers` and writes the outputs), `settle` (emits an
//! event), `quote` (observes the outside world) and `ask` (calls a connector); `Crate` is
//! a class no rule names.
//!
//! Every test runs on the in-memory store and, when `UBOS_TEST_DATABASE` names a
//! PostgreSQL connection string, on PostgreSQL as well (each test in its own VAE scope).

use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use ubos_dvm::Adapter;
use ubos_dvm::host::{Connectors, Context, Services, Vae};
use ubos_types::BpaError;

const DAY1: &str = "2026-11-02T09:00:00.000000Z";
const DAY2: &str = "2026-11-03T09:00:00.000000Z";
const DAY3: &str = "2026-11-04T09:00:00.000000Z";
const DAY4: &str = "2026-11-05T09:00:00.000000Z";
const BRANCH: &str = "feature/rules";
const CANDIDATE: &str = "feature/candidate";
const ALICE: &str = "did:ubos:acme:01900000-0000-7000-8000-000000000020";
const TIERS_URI: &str = "ubos://acme/DecisionTable/tiers";

const TIERS: u32 = 10;
const P1: u32 = 20;
const P2: u32 = 21;
const RATE_1: u32 = 101;
const RATE_2: u32 = 102;
const SETTLE_1: u32 = 103;
const QUOTE_1: u32 = 104;
const ASK_1: u32 = 105;

/// The adapters a test runs on: `(backend, adapter)`.
fn adapters(test: &str) -> Vec<(&'static str, Adapter)> {
    let mut out = vec![("memory", Adapter::new().expect("memory adapter"))];
    match std::env::var("UBOS_TEST_DATABASE") {
        Ok(url) => {
            let n = test
                .bytes()
                .fold(23u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b)));
            let tenant = format!("01890a5d-5c00-7000-8000-{:012x}", n);
            let vae = format!("01890a5d-5c00-7001-8000-{:012x}", n);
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
    format!("01890a5d-ac9c-7{:03x}-8000-{:012x}", n & 0xfff, n)
}

fn field(name: &str, type_: &str) -> Value {
    json!({"name": name, "type": type_, "label": name, "description": name})
}

fn port(name: &str, asset: &str) -> Value {
    json!({"name": name, "kind": "command", "description": name, "params": [],
        "impl": format!("{asset}#{name}"), "permission": name})
}

/// The tiered table: policy `first` over an amount.
fn tiers(medium_fee: &str) -> Value {
    json!({
        "name": "tiers", "description": "tiers by amount", "hit_policy": "first",
        "inputs": [{"name": "amount", "type": "decimal"}],
        "outputs": [{"name": "tier", "type": "text"}, {"name": "fee", "type": "decimal"}],
        "rows": [
            {"when": {"amount": "params.amount < 1000"}, "then": {"tier": "small", "fee": "5.00"}},
            {"when": {"amount": "params.amount < 10000"}, "then": {"tier": "medium", "fee": medium_fee}},
            {"when": {"amount": "-"}, "then": {"tier": "large", "fee": "50.00"}},
        ],
    })
}

fn create(n: u32, class: &str, slug: &str, body: Value) -> Value {
    json!({"op": "create", "object_id": uuid(n), "class": class, "slug": slug, "body": body})
}

fn commit(a: &mut Adapter, branch: &str, changes: Value) -> Value {
    ok(a, "commit", json!({"branch": branch, "changes": changes}))
}

fn read(a: &mut Adapter, branch: &str, n: u32) -> Value {
    ok(a, "read", json!({"branch": branch, "object_id": uuid(n)}))
}

/// A port call of a parcel as a named process.
fn call(a: &mut Adapter, slug: &str, port: &str, process: u32) -> Value {
    ok(
        a,
        "execute",
        json!({"branch": BRANCH, "target": format!("ubos://acme/Parcel/{slug}"), "port": port,
            "params": {}, "process": {"process_id": uuid(process), "initiator": ALICE}}),
    )
}

fn classes() -> Value {
    json!([
        {
            "name": "Parcel", "namespace": "acme.work", "kind": "definition", "parent": "DataObject",
            "label": "Parcel", "description": "A parcel", "schema_version": 1,
            "fields": [field("amount", "decimal"), field("tier", "text"), field("fee", "decimal"),
                field("status", "text"), field("note", "text")],
            "events": [{"name": "ParcelSettled", "description": "a parcel was settled"}],
            "ports": [port("rate", "acme.rating"), port("settle", "acme.rating"),
                port("quote", "acme.rating"), port("ask", "acme.gate")],
        },
        {
            "name": "Crate", "namespace": "acme.work", "kind": "definition", "parent": "DataObject",
            "label": "Crate", "description": "A crate", "schema_version": 1,
            "fields": [field("weight", "decimal")],
        },
    ])
}

fn logic() -> Value {
    json!({"name": "acme.rating", "abi": "1.0", "profile": "standard",
    "capabilities": ["commit", "read", "run", "emit"], "exports": ["rate", "settle", "quote"],
    "state": "committed", "tier": "host",
    "source": {"functions": {
        "rate": {"params": [], "body": [
            {"do": "read.get", "args": {"target": "self_id"}, "as": "o"},
            {"do": "run.decision", "args": {"table": format!("\"{TIERS_URI}\""),
                "inputs": {"amount": "o.fields.amount"}}, "as": "d"},
            {"do": "commit.update", "args": {"target": "self_id",
                "set": {"tier": "d.tier", "fee": "d.fee"}}},
            {"return": "d"}]},
        "settle": {"params": [], "body": [
            {"do": "read.get", "args": {"target": "self_id"}},
            {"do": "commit.update", "args": {"target": "self_id", "set": {"status": "\"settled\""}}},
            {"do": "emit.event", "args": {"type": "\"ParcelSettled\"", "subject": "self_id", "payload": {}}},
            {"return": "\"settled\""}]},
        "quote": {"params": [], "body": [
            {"do": "adapter.observe", "args": {"name": "\"rate\""}, "as": "r"},
            {"do": "read.get", "args": {"target": "self_id"}},
            {"do": "commit.update", "args": {"target": "self_id", "set": {"note": "r"}}},
            {"return": "r"}]},
    }}})
}

/// A started adapter: the classes, the branch with the logic, two parcels, two crates and
/// the table `tiers`; then the history of three days: `rate` of the first parcel, `rate` of
/// the second, `settle` of the first. The clock ends on the fourth day.
fn start(a: &mut Adapter) {
    ok(a, "reset", json!({}));
    ok(a, "set_now", json!({"now": DAY1}));
    ok(a, "load_genesis", json!({"classes": classes()}));
    ok(a, "create_branch", json!({"name": BRANCH, "from": "main"}));
    let dated = |mut c: Value| {
        c["valid"] = json!({"from": "2026-01-01"});
        c
    };
    commit(
        a,
        BRANCH,
        json!([
            create(50, "Logic", "acme-rating", logic()),
            dated(create(P1, "Parcel", "p-1", json!({"amount": "2500"}))),
            dated(create(P2, "Parcel", "p-2", json!({"amount": "500"}))),
            create(30, "Crate", "c-1", json!({"weight": "4000"})),
            create(31, "Crate", "c-2", json!({"weight": "7"})),
        ]),
    );
    commit(
        a,
        BRANCH,
        json!([dated(create(
            TIERS,
            "DecisionTable",
            "tiers",
            tiers("20.00")
        ))]),
    );
    call(a, "p-1", "rate", RATE_1);
    ok(a, "set_now", json!({"now": DAY2}));
    call(a, "p-2", "rate", RATE_2);
    ok(a, "set_now", json!({"now": DAY3}));
    call(a, "p-1", "settle", SETTLE_1);
    ok(a, "set_now", json!({"now": DAY4}));
}

/// The candidate branch with the medium fee of the table raised.
fn candidate_table(a: &mut Adapter) {
    ok(
        a,
        "create_branch",
        json!({"name": CANDIDATE, "from": BRANCH}),
    );
    let base = read(a, CANDIDATE, TIERS)["version_hash"].clone();
    commit(
        a,
        CANDIDATE,
        // BPA 1.0-rc10 (STD-LGS-044): a call is re-run at its recorded `now`, so the
        // candidate is in force on the days of the history
        json!([{"op": "update", "object_id": uuid(TIERS), "base": base, "body": tiers("25.00"),
            "valid": {"from": "2026-01-01"}}]),
    );
}

/// The candidate branch with a sheet.
fn candidate_sheet(a: &mut Adapter, n: u32, source: &str) {
    if a.execute("branch_info", &json!({"branch": CANDIDATE}))
        .is_err()
    {
        ok(
            a,
            "create_branch",
            json!({"name": CANDIDATE, "from": BRANCH}),
        );
    }
    let mut c = create(
        n,
        "GovernanceSheet",
        &format!("sheet-{n}"),
        json!({"name": format!("acme.s{n}"), "description": "d", "layer": "tenant", "source": source}),
    );
    // in force on the days of the history (re-runs at the recorded `now`, 1.0-rc10)
    c["valid"] = json!({"from": "2026-01-01"});
    commit(a, CANDIDATE, json!([c]));
}

fn simulate(a: &mut Adapter, run: u32, extra: Value) -> Value {
    let mut i = json!({"source": CANDIDATE, "target": BRANCH, "run_id": uuid(run),
        "budget": {"processes": 100}});
    for (k, v) in extra.as_object().expect("object") {
        i[k] = v.clone();
    }
    ok(a, "simulate", i)
}

#[test]
fn a_rule_change_is_simulated_over_history() {
    for (backend, mut a) in adapters("history") {
        let a = &mut a;
        start(a);
        candidate_table(a);
        let head = ok(a, "commit_info", json!({"branch": BRANCH}))["cseq"].clone();
        let r = simulate(a, 200, json!({"from": "2026-11-01", "to": "2026-12-01"}));
        // FR-RULE-071, FR-DEV-041: the three calls are re-run in commit order, and the one
        // whose outcome the candidate table changes is reported
        assert_eq!(
            r["coverage"],
            json!({"processes": 3, "selected": 3, "complete": true,
                "from": "2026-11-02", "to": "2026-11-04"}),
            "{backend}"
        );
        let results = r["results"].as_array().expect("results");
        let ids: Vec<&Value> = results.iter().map(|x| &x["process_id"]).collect();
        assert_eq!(
            ids,
            [
                &json!(uuid(RATE_1)),
                &json!(uuid(RATE_2)),
                &json!(uuid(SETTLE_1))
            ]
        );
        let changed: Vec<&Value> = results.iter().map(|x| &x["changed"]).collect();
        assert_eq!(
            changed,
            [&json!(true), &json!(false), &json!(false)],
            "{backend}"
        );
        assert_eq!(r["changed"], json!(1), "{backend}");
        for x in results {
            assert_eq!(x["actual"]["outcome"], json!("committed"), "{backend}");
            assert_eq!(x["simulated"]["outcome"], json!("committed"), "{backend}");
        }
        assert_ne!(
            results[0]["actual"]["result_hash"], results[0]["simulated"]["result_hash"],
            "{backend}"
        );
        assert_eq!(
            r["window"],
            json!({"from": "2026-11-01", "to": "2026-12-01"})
        );

        // DSN-DVM-761: the differences of the changed call, old and new values
        let d = ok(
            a,
            "simulation_diff",
            json!({"branch": BRANCH, "run_id": uuid(200)}),
        );
        let ps = d["processes"].as_array().expect("processes");
        assert_eq!(ps.len(), 1, "{backend} {d}");
        assert_eq!(ps[0]["process_id"], json!(uuid(RATE_1)));
        let objects = ps[0]["objects"].as_array().expect("objects");
        assert_eq!(objects.len(), 1, "{backend} {d}");
        assert_eq!(objects[0]["object_id"], json!(uuid(P1)));
        assert_eq!(objects[0]["class"], json!("Parcel"));
        assert_eq!(objects[0]["actual"]["fee"], json!("20"), "{backend}");
        assert_eq!(objects[0]["simulated"]["fee"], json!("25"), "{backend}");

        // the target keeps its results; it gained the run object only
        assert_eq!(read(a, BRANCH, P1)["body"]["fee"], json!("20"), "{backend}");
        let after = ok(a, "commit_info", json!({"branch": BRANCH}))["cseq"].clone();
        assert_eq!(after.as_u64(), head.as_u64().map(|c| c + 1), "{backend}");

        // DSN-DVM-760, -762: each re-run has a sandbox branch of its own, kept as
        // evidence, whose commit binds the candidate table; the simulation is a process
        // with the re-runs as its children
        let sandbox = results[0]["branch"].as_str().expect("branch");
        assert_eq!(sandbox, format!("sandbox/sim-{}-1", uuid(200)));
        let info = ok(a, "branch_info", json!({"branch": sandbox}));
        assert_eq!(info["kind"], json!("sandbox"), "{backend}");
        let binding = ok(a, "commit_info", json!({"branch": sandbox}))["rule_binding"].clone();
        assert_eq!(
            binding["tables"].as_array().map(Vec::len),
            Some(1),
            "{backend} {binding}"
        );
        let job = ok(a, "process_info", json!({"process_id": r["process_id"]}));
        assert_eq!(job["kind"], json!("job"));
        assert_eq!(job["state"], json!("committed"));
        let child = ok(
            a,
            "process_info",
            json!({"process_id": results[0]["rerun"]}),
        );
        assert_eq!(child["parent_process"], r["process_id"], "{backend}");
        assert_eq!(child["initiator"], json!(ALICE), "{backend}");
        let journal = ok(a, "journal", json!({"process_id": results[0]["rerun"]}));
        assert_eq!(
            journal["context"]["profile"],
            json!("simulation"),
            "{backend}"
        );

        // a selection by port, and a window that ends before the third day
        let r = simulate(a, 201, json!({"select": {"port": "settle"}}));
        assert_eq!(r["coverage"]["selected"], json!(1), "{backend}");
        assert_eq!(r["results"][0]["process_id"], json!(uuid(SETTLE_1)));
        let r = simulate(a, 202, json!({"from": "2026-11-03", "to": "2026-11-04"}));
        assert_eq!(r["coverage"]["selected"], json!(1), "{backend}");
        assert_eq!(r["results"][0]["process_id"], json!(uuid(RATE_2)));
        // the re-runs of a simulation are not history of the target
        let r = simulate(a, 203, json!({}));
        assert_eq!(r["coverage"]["selected"], json!(3), "{backend}");
    }
}

#[test]
fn a_budget_gives_partial_results_with_coverage() {
    for (backend, mut a) in adapters("budget") {
        let a = &mut a;
        start(a);
        candidate_table(a);
        // FR-RULE-072, DSN-DVM-762: the budget of processes ends before the selection
        let r = simulate(a, 210, json!({"budget": {"processes": 2}}));
        assert_eq!(
            r["coverage"],
            json!({"processes": 2, "selected": 3, "complete": false,
                "from": "2026-11-02", "to": "2026-11-03"}),
            "{backend}"
        );
        assert_eq!(r["budget"], json!({"processes": 2}));
        // a budget of metered units stops the run after the re-run that reaches it
        let r = simulate(a, 211, json!({"budget": {"processes": 100, "units": 1}}));
        assert_eq!(r["coverage"]["processes"], json!(1), "{backend}");
        assert_eq!(r["coverage"]["complete"], json!(false), "{backend}");
        assert_eq!(r["budget"], json!({"processes": 100, "units": 1}));
        let stored = read(a, BRANCH, 211);
        assert_eq!(stored["body"]["coverage"], r["coverage"], "{backend}");
        // a simulation has a budget
        for budget in [
            Value::Null,
            json!({}),
            json!({"processes": 0}),
            json!({"units": 5}),
        ] {
            let e = fails(
                a,
                "simulate",
                json!({"source": CANDIDATE, "target": BRANCH, "run_id": uuid(212), "budget": budget}),
            );
            assert_eq!(e.code, "MODEL.DECLARATION_INCOMPLETE", "{backend} {budget}");
        }
        assert!(
            a.execute("read", &json!({"branch": BRANCH, "object_id": uuid(212)}))
                .is_err()
        );
    }
}

#[test]
fn a_simulation_releases_nothing_and_observes_nothing() {
    for (backend, mut a) in adapters("effects") {
        let a = &mut a;
        start(a);
        // a call that observed the outside world
        ok(a, "set_now", json!({"now": DAY3}));
        ok(
            a,
            "execute",
            json!({"branch": BRANCH, "target": "ubos://acme/Parcel/p-2", "port": "quote",
                "params": {}, "world": {"rate": "1.5"},
                "process": {"process_id": uuid(QUOTE_1), "initiator": ALICE}}),
        );
        ok(a, "set_now", json!({"now": DAY4}));
        candidate_table(a);
        let before = ok(a, "outbox", json!({}));
        assert_eq!(
            before["effects"].as_array().map(Vec::len),
            Some(1),
            "{backend}"
        );
        let r = simulate(a, 220, json!({}));
        assert_eq!(r["coverage"]["processes"], json!(4), "{backend}");
        // DSN-DVM-760 acceptance: the re-run of `settle` emitted its event, and nothing
        // was released
        assert_eq!(ok(a, "outbox", json!({})), before, "{backend}");
        let settle = r["results"]
            .as_array()
            .expect("results")
            .iter()
            .find(|x| x["process_id"] == json!(uuid(SETTLE_1)))
            .expect("settle");
        assert_eq!(settle["changed"], json!(false), "{backend}");
        let journal = ok(a, "journal", json!({"process_id": settle["rerun"]}));
        assert_eq!(
            journal["outputs"]["effects"],
            json!(["ParcelSettled"]),
            "{backend}"
        );
        let child = ok(a, "process_info", json!({"process_id": settle["rerun"]}));
        assert!(
            child.get("effects").is_none_or(|e| *e == json!(0)),
            "{backend}"
        );
        // FR-DEV-042: the observation of the historical call is served from its journal
        let quote = r["results"]
            .as_array()
            .expect("results")
            .iter()
            .find(|x| x["process_id"] == json!(uuid(QUOTE_1)))
            .expect("quote");
        assert_eq!(
            quote["simulated"]["outcome"],
            json!("committed"),
            "{backend} {quote}"
        );
        assert_eq!(quote["changed"], json!(false), "{backend}");
        let sandbox = quote["branch"].as_str().expect("branch");
        assert_eq!(
            read(a, sandbox, P2)["body"]["note"],
            json!("1.5"),
            "{backend}"
        );
    }
}

/// A connector that counts its calls.
struct Counting(AtomicU64);

impl Connectors for Counting {
    fn call(
        &self,
        _connector: &str,
        _operation: &str,
        _request: &Value,
    ) -> Result<Value, BpaError> {
        let n = self.0.fetch_add(1, Ordering::SeqCst) + 1;
        Ok(json!({"code": format!("ok-{n}")}))
    }
}

#[test]
fn a_simulation_calls_no_connector() {
    for (backend, mut a) in adapters("connectors") {
        start(&mut a);
        candidate_table(&mut a);
        let connector = Arc::new(Counting(AtomicU64::new(0)));
        let (mut services, recorder) = Services::deterministic(DAY4, [7u8; 32]);
        services.connectors = connector.clone();
        let mut vae = Vae::open(a.into_engine(), services);
        let ctx = Context {
            principal: ALICE.to_string(),
            on_behalf_of: None,
        };
        let gate = json!({"name": "acme.gate", "abi": "1.0", "profile": "standard",
            "capabilities": ["commit", "read", "call"], "exports": ["ask"],
            "state": "committed", "tier": "host",
            "source": {"functions": {"ask": {"params": [], "body": [
                {"do": "call.connector", "as": "r", "args": {"connector": "\"bank\"",
                    "operation": "\"pay\"", "request": {"n": 1}, "when": "\"now\""}},
                {"do": "read.get", "args": {"target": "self_id"}},
                {"do": "commit.update", "args": {"target": "self_id", "set": {"note": "r.code"}}},
                {"return": "r.code"}]}}}});
        vae.commit(
            &ctx,
            json!({"branch": BRANCH, "changes": [create(51, "Logic", "acme-gate", gate)]}),
        )
        .unwrap_or_else(|e| panic!("{backend}: {e}"));
        let r = vae
            .invoke_port(
                &ctx,
                json!({"branch": BRANCH, "target": "ubos://acme/Parcel/p-2", "port": "ask",
                    "params": {}, "process": {"process_id": uuid(ASK_1)}}),
            )
            .unwrap_or_else(|e| panic!("{backend}: {e}"));
        assert_eq!(r["result"], json!("ok-1"), "{backend}");
        assert_eq!(connector.0.load(Ordering::SeqCst), 1);
        let released = recorder.effects.lock().expect("effects").len();
        // FR-DEV-042 acceptance: the simulation of the call makes no connector call; the
        // recorded response is served
        let r = vae
            .simulate(
                &ctx,
                json!({"source": CANDIDATE, "target": BRANCH, "run_id": uuid(230),
                    "budget": {"processes": 100}, "select": {"port": "ask"}}),
            )
            .unwrap_or_else(|e| panic!("{backend}: {e}"));
        assert_eq!(connector.0.load(Ordering::SeqCst), 1, "{backend}");
        assert_eq!(r["coverage"]["processes"], json!(1), "{backend}");
        assert_eq!(
            r["results"][0]["simulated"]["outcome"],
            json!("committed"),
            "{backend} {r}"
        );
        assert_eq!(r["results"][0]["changed"], json!(false), "{backend} {r}");
        assert_eq!(
            recorder.effects.lock().expect("effects").len(),
            released,
            "{backend}"
        );
        // the whole history, with the calls that emit: still nothing released or called
        vae.simulate(
            &ctx,
            json!({"source": CANDIDATE, "target": BRANCH, "run_id": uuid(231),
                "budget": {"processes": 100}}),
        )
        .unwrap_or_else(|e| panic!("{backend}: {e}"));
        assert_eq!(connector.0.load(Ordering::SeqCst), 1, "{backend}");
        assert_eq!(
            recorder.effects.lock().expect("effects").len(),
            released,
            "{backend}"
        );
    }
}

#[test]
fn a_run_is_evidence_linked_to_its_change_set() {
    for (backend, mut a) in adapters("evidence") {
        let a = &mut a;
        start(a);
        candidate_sheet(
            a,
            60,
            "Parcel { decisions: [{name: \"frozen\", outcome: \"deny\"}]; }",
        );
        ok(
            a,
            "change_set",
            json!({"action": "open", "id": uuid(70), "source": CANDIDATE, "target": BRANCH,
                "title": "freeze"}),
        );
        // an unknown change set stops the simulation before anything is written
        let e = fails(
            a,
            "simulate",
            json!({"source": CANDIDATE, "target": BRANCH, "run_id": uuid(240),
                "budget": {"processes": 10}, "change_set": uuid(71)}),
        );
        assert_eq!(e.code, "IAM.NOT_FOUND", "{backend}");
        assert!(
            a.execute("read", &json!({"branch": BRANCH, "object_id": uuid(240)}))
                .is_err()
        );

        let r = simulate(a, 240, json!({"change_set": uuid(70)}));
        // every call is denied by the candidate sheet
        assert_eq!(r["changed"], json!(3), "{backend}");
        for x in r["results"].as_array().expect("results") {
            assert_eq!(
                x["simulated"],
                json!({"outcome": "failed", "error": "RULE.DECISION_DENIED"}),
                "{backend}"
            );
        }
        // FR-RULE-073: the run is an object with parameters, versions, results and
        // coverage, linked from the change set it evaluated
        let run = read(a, BRANCH, 240);
        assert_eq!(run["slug"], json!("sim-01890a5d"), "{backend}");
        let body = &run["body"];
        assert_eq!(body["source"], json!(CANDIDATE));
        assert_eq!(body["target"], json!(BRANCH));
        assert_eq!(body["budget"], json!({"processes": 100}));
        assert_eq!(body["change_set"], json!(uuid(70)));
        assert_eq!(body["results"], r["results"], "{backend}");
        assert_eq!(body["coverage"], r["coverage"], "{backend}");
        // the versions of the candidate rules: the table and the sheet of the source
        let table = read(a, CANDIDATE, TIERS)["version_hash"].clone();
        let sheet = read(a, CANDIDATE, 60)["version_hash"].clone();
        assert_eq!(body["rule_versions"], json!([table, sheet]), "{backend}");
        let cs = read(a, BRANCH, 70);
        assert_eq!(cs["body"]["simulations"], json!([uuid(240)]), "{backend}");

        // a second run of the change set is linked after the first; its slug does not
        // collide with the first run's
        simulate(a, 241, json!({"change_set": uuid(70)}));
        let cs = read(a, BRANCH, 70);
        assert_eq!(
            cs["body"]["simulations"],
            json!([uuid(240), uuid(241)]),
            "{backend}"
        );
        assert_eq!(
            read(a, BRANCH, 241)["slug"],
            json!(format!("sim-{}", uuid(241)))
        );

        // runs are written by `simulate` only, once per identifier
        let e = fails(
            a,
            "commit",
            json!({"branch": BRANCH, "changes": [create(242, "SimulationRun", "sim-x", body.clone())]}),
        );
        assert_eq!(e.code, "LOGIC.FORBIDDEN_TARGET", "{backend}");
        let e = fails(
            a,
            "simulate",
            json!({"source": CANDIDATE, "target": BRANCH, "run_id": uuid(240),
                "budget": {"processes": 10}}),
        );
        assert_eq!(e.code, "TXN.ALREADY_EXISTS", "{backend}");
    }
}

#[test]
fn the_impact_of_a_rule_change_is_counted_by_class() {
    for (backend, mut a) in adapters("impact") {
        let a = &mut a;
        start(a);
        // a table change alone changes no effective declaration
        candidate_table(a);
        let r = ok(
            a,
            "rule_impact",
            json!({"source": CANDIDATE, "target": BRANCH}),
        );
        assert_eq!(r["rules"], json!(0), "{backend}");
        assert_eq!(r["total"], json!(0), "{backend}");
        // FR-RULE-074, DSN-DVM-763: a sheet over the parcels above an amount changes the
        // declarations of one parcel; the crates are not named by the rule
        candidate_sheet(
            a,
            61,
            "Parcel[this.amount > 1000] { audit_level: \"strict\"; }",
        );
        let r = ok(
            a,
            "rule_impact",
            json!({"source": CANDIDATE, "target": BRANCH}),
        );
        assert_eq!(
            r,
            json!({"source": CANDIDATE, "target": BRANCH, "rules": 1, "counts": {"Parcel": 1},
                "total": 1, "evaluated": 2, "skipped": 0, "complete": true}),
            "{backend}"
        );
        // the count equals a full evaluation of the cascade on both branches
        let mut full = 0;
        for n in [P1, P2, 30, 31] {
            let old = ok(
                a,
                "cascade",
                json!({"branch": BRANCH, "object_id": uuid(n)}),
            );
            let new = ok(
                a,
                "cascade",
                json!({"branch": CANDIDATE, "object_id": uuid(n)}),
            );
            if old["properties"] != new["properties"] {
                full += 1;
            }
        }
        assert_eq!(r["total"], json!(full), "{backend}");
        // a universal sheet selects every class with instances, the logic asset included
        candidate_sheet(a, 62, "* { read_only: true; }");
        let r = ok(
            a,
            "rule_impact",
            json!({"source": CANDIDATE, "target": BRANCH}),
        );
        assert_eq!(
            r["counts"],
            json!({"Crate": 2, "Logic": 1, "Parcel": 2}),
            "{backend} {r}"
        );
        // a budget of objects ends the count
        let r = ok(
            a,
            "rule_impact",
            json!({"source": CANDIDATE, "target": BRANCH, "budget": {"objects": 1}}),
        );
        assert_eq!(r["complete"], json!(false), "{backend}");
        assert_eq!(r["evaluated"], json!(1), "{backend}");
    }
}

/// Finding S5-3 of step 5c: the candidates go to the sandbox with the valid time they have
/// on the source, so a historical call that evaluates the rules at an `asof` of its own
/// meets the candidate version valid then; the attachments of the source are candidates.
#[test]
fn candidates_keep_their_valid_time_on_the_sandbox() {
    for (backend, mut a) in adapters("valid-time") {
        let a = &mut a;
        start(a);
        // a call that rates the first parcel as of a day in June
        ok(
            a,
            "execute",
            json!({"branch": BRANCH, "target": "ubos://acme/Parcel/p-1", "port": "rate",
                "params": {}, "ctx": {"asof": "2026-06-01"},
                "process": {"process_id": uuid(110), "initiator": ALICE}}),
        );
        ok(
            a,
            "create_branch",
            json!({"name": CANDIDATE, "from": BRANCH}),
        );
        // the candidate table: the medium fee raised for March to August only
        for (from, fee) in [("2026-03-01", "25.00"), ("2026-09-01", "20.00")] {
            let base = read(a, CANDIDATE, TIERS)["version_hash"].clone();
            commit(
                a,
                CANDIDATE,
                json!([{"op": "update", "object_id": uuid(TIERS), "base": base,
                    "body": tiers(fee), "valid": {"from": from}}]),
            );
        }
        let r = simulate(a, 210, json!({}));
        let results = r["results"].as_array().expect("results");
        let changed: BTreeMap<&str, bool> = results
            .iter()
            .map(|x| {
                (
                    x["process_id"].as_str().expect("id"),
                    x["changed"] == json!(true),
                )
            })
            .collect();
        // the calls of November meet the unchanged version, the call as of June the raised fee
        assert!(!changed[uuid(RATE_1).as_str()], "{backend} {r}");
        assert!(!changed[uuid(RATE_2).as_str()], "{backend} {r}");
        assert!(changed[uuid(110).as_str()], "{backend} {r}");
        // the sandbox of the June call has the timeline of the source
        let june = results
            .iter()
            .find(|x| x["process_id"] == json!(uuid(110)))
            .expect("the call");
        let sandbox = june["branch"].as_str().expect("branch");
        let fee = |a: &mut Adapter, asof: &str| {
            ok(
                a,
                "decide_table",
                json!({"branch": sandbox, "table": TIERS_URI, "asof": asof,
                    "inputs": {"amount": "2500"}}),
            )["outputs"]["fee"]
                .clone()
        };
        assert_eq!(fee(a, "2026-02-01"), json!("20.00"), "{backend}");
        assert_eq!(fee(a, "2026-06-01"), json!("25.00"), "{backend}");
        assert_eq!(fee(a, "2026-10-01"), json!("20.00"), "{backend}");

        // an attachment of the source is a candidate with its period: the table attached
        // for October only is not in force in June on the sandbox
        let at = ok(
            a,
            "attach_rule",
            json!({"branch": CANDIDATE, "rule": TIERS_URI, "from": "2026-10-01", "to": "2026-11-01"}),
        );
        let r = simulate(a, 211, json!({"select": {"port": "rate"}}));
        let june = r["results"]
            .as_array()
            .expect("results")
            .iter()
            .find(|x| x["process_id"] == json!(uuid(110)))
            .expect("the call")
            .clone();
        assert_eq!(
            june["simulated"]["outcome"],
            json!("failed"),
            "{backend} {r}"
        );
        assert_eq!(
            june["simulated"]["error"],
            json!("QRY.NOT_FOUND_AT_TIME"),
            "{backend} {r}"
        );
        let sandbox = june["branch"].as_str().expect("branch");
        let found = ok(
            a,
            "attachments",
            json!({"branch": sandbox, "rule": TIERS_URI, "asof": "2026-10-15"}),
        );
        assert_eq!(
            found["attachments"][0]["attachment"], at["attachment"],
            "{backend} {found}"
        );
    }
}

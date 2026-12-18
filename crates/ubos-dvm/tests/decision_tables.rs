//! Decision tables (PH-2 step 5a, DEC-103): STD-LGS-040 and STD-ISA-053 of BPA 1.0-rc9
//! with DSN-DVM-722 (compiler, declaration check with gaps and overlaps at the commit),
//! DSN-DVM-723 (no match and multiple match) and FR-RULE-041…043 (hit policies, authoring
//! check, versioned tables recorded in the rule binding), through the adapter operations
//! `decide_table`, `check_table`, `commit`, `validate` and `execute`.
//!
//! The classes are neutral: `Parcel` has an amount and a command port `rate` whose logic
//! evaluates the table `tiers` with `run.decision` and writes the outputs to the parcel;
//! `TierTable` is a class below the genesis class `DecisionTable`.
//!
//! Every test runs on the in-memory store and, when `UBOS_TEST_DATABASE` names a
//! PostgreSQL connection string, on PostgreSQL as well (each test in its own VAE scope).

use serde_json::{Value, json};
use ubos_dvm::Adapter;
use ubos_types::BpaError;

const NOW: &str = "2026-11-02T09:00:00.000000Z";
const BRANCH: &str = "feature/rules";
const ALICE: &str = "did:ubos:acme:01900000-0000-7000-8000-000000000020";
const BOB: &str = "did:ubos:acme:01900000-0000-7000-8000-000000000021";
const TIERS_URI: &str = "ubos://acme/DecisionTable/tiers";
const PARCEL_URI: &str = "ubos://acme/Parcel/p-1";

/// The adapters a test runs on: `(backend, adapter)`.
fn adapters(test: &str) -> Vec<(&'static str, Adapter)> {
    let mut out = vec![("memory", Adapter::new().expect("memory adapter"))];
    match std::env::var("UBOS_TEST_DATABASE") {
        Ok(url) => {
            let n = test
                .bytes()
                .fold(17u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b)));
            let tenant = format!("01890a5d-5a00-7000-8000-{:012x}", n);
            let vae = format!("01890a5d-5a00-7001-8000-{:012x}", n);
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
    format!("01890a5d-ac9a-7{:03x}-8000-{:012x}", n & 0xfff, n)
}

fn field(name: &str, type_: &str) -> Value {
    json!({"name": name, "type": type_, "label": name, "description": name})
}

const TIERS: u32 = 10;
const PARCEL: u32 = 20;

/// The tiered table of FR-RULE-041: policy `first` over an amount.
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

/// A table over an integer `rating` with two overlapping rows and a gap below 3.
fn rated(policy: &str) -> Value {
    json!({
        "name": "rated", "description": "rated", "hit_policy": policy,
        "inputs": [{"name": "rating", "type": "integer"}],
        "outputs": [{"name": "limit", "type": "decimal"}],
        "rows": [
            {"priority": 1, "when": {"rating": "params.rating >= 3"}, "then": {"limit": "1"}},
            {"priority": 5, "when": {"rating": "params.rating >= 4"}, "then": {"limit": "2"}},
        ],
    })
}

fn create(n: u32, class: &str, slug: &str, body: Value) -> Value {
    json!({"op": "create", "object_id": uuid(n), "class": class, "slug": slug, "body": body})
}

fn commit(a: &mut Adapter, changes: Value) -> Value {
    ok(a, "commit", json!({"branch": BRANCH, "changes": changes}))
}

fn commit_fails(a: &mut Adapter, changes: Value) -> BpaError {
    fails(a, "commit", json!({"branch": BRANCH, "changes": changes}))
}

fn decide(a: &mut Adapter, table: &str, inputs: Value) -> Value {
    ok(
        a,
        "decide_table",
        json!({"branch": BRANCH, "table": table, "inputs": inputs}),
    )
}

/// A started adapter with the classes, the branch, the logic of the port, a parcel and the
/// table `tiers` valid from 2026-01-01.
fn start(a: &mut Adapter) {
    ok(a, "reset", json!({}));
    ok(a, "set_now", json!({"now": NOW}));
    let classes = json!([
        {
            "name": "Parcel", "namespace": "acme.work", "kind": "definition", "parent": "DataObject",
            "label": "Parcel", "description": "A parcel", "schema_version": 1,
            "fields": [field("amount", "decimal"), field("tier", "text"), field("fee", "decimal")],
            "ports": [{"name": "rate", "kind": "command", "description": "rate", "params": [],
                "impl": "acme.rating#rate", "permission": "rate"}],
        },
        {
            "name": "TierTable", "namespace": "acme.work", "kind": "definition",
            "parent": "DecisionTable", "label": "TierTable", "description": "A tier table",
            "schema_version": 1, "fields": [field("owner", "text")],
        },
    ]);
    ok(a, "load_genesis", json!({"classes": classes}));
    ok(a, "create_branch", json!({"name": BRANCH, "from": "main"}));
    let logic = json!({"name": "acme.rating", "abi": "1.0", "profile": "standard",
    "capabilities": ["commit", "read", "run"], "exports": ["rate"],
    "state": "committed", "tier": "host",
    "source": {"functions": {
        "rate": {"params": [], "body": [
            {"do": "read.get", "args": {"target": "self_id"}, "as": "o"},
            {"do": "run.decision", "args": {"table": format!("\"{TIERS_URI}\""),
                "inputs": {"amount": "o.fields.amount"}}, "as": "d"},
            {"do": "commit.update", "args": {"target": "self_id",
                "set": {"tier": "d.tier", "fee": "d.fee"}}},
            {"return": "d"}]},
    }}});
    let mut parcel = create(PARCEL, "Parcel", "p-1", json!({"amount": "2500"}));
    parcel["valid"] = json!({"from": "2026-01-01"});
    commit(
        a,
        json!([create(50, "Logic", "acme-rating", logic), parcel]),
    );
    let mut table = create(TIERS, "DecisionTable", "tiers", tiers("20.00"));
    table["valid"] = json!({"from": "2026-01-01"});
    commit(a, json!([table]));
}

fn version_of(a: &mut Adapter, n: u32, asof: Option<&str>) -> Value {
    let mut i = json!({"branch": BRANCH, "object_id": uuid(n)});
    if let Some(d) = asof {
        i["asof"] = json!(d);
    }
    ok(a, "read", i)["version_hash"].clone()
}

/// The port call `rate` of the parcel as a named process.
fn rate(process: u32) -> Value {
    json!({"branch": BRANCH, "target": PARCEL_URI, "port": "rate", "params": {},
        "process": {"process_id": uuid(process), "initiator": ALICE}})
}

fn binding(a: &mut Adapter) -> Value {
    ok(a, "commit_info", json!({"branch": BRANCH}))["rule_binding"].clone()
}

#[test]
fn a_table_decides_under_its_hit_policy() {
    for (backend, mut a) in adapters("policies") {
        let a = &mut a;
        start(a);
        // FR-RULE-041 acceptance 1: each boundary value chooses the expected tier
        for (amount, tier, row) in [
            ("999.99", "small", 0),
            ("1000", "medium", 1),
            ("9999.99", "medium", 1),
            ("10000", "large", 2),
        ] {
            let d = decide(a, &uuid(TIERS), json!({"amount": amount}));
            assert_eq!(d["outputs"]["tier"], json!(tier), "{backend} {amount}");
            assert_eq!(d["rows"], json!([row]), "{backend} {amount}");
        }
        // a table is named by its identifier or by its URI
        let d = decide(a, TIERS_URI, json!({"amount": "5"}));
        assert_eq!(
            d,
            json!({"outputs": {"tier": "small", "fee": "5.00"}, "rows": [0]}),
            "{backend}"
        );
        commit(
            a,
            json!([
                create(11, "DecisionTable", "unique", rated("unique")),
                create(12, "DecisionTable", "priority", rated("priority")),
                create(13, "DecisionTable", "collect", rated("collect")),
                create(14, "DecisionTable", "sum", {
                    let mut t = rated("collect");
                    t["aggregator"] = json!("sum");
                    t
                }),
            ]),
        );
        // DSN-DVM-723: no match with the input values, several matches with the rows
        let e = fails(
            a,
            "decide_table",
            json!({"branch": BRANCH, "table": uuid(11), "inputs": {"rating": 1}}),
        );
        assert_eq!(e.code, "RULE.NO_MATCH", "{backend}");
        assert_eq!(
            e.details,
            Some(json!({"inputs": {"rating": 1}})),
            "{backend}"
        );
        let e = fails(
            a,
            "decide_table",
            json!({"branch": BRANCH, "table": uuid(11), "inputs": {"rating": 5}}),
        );
        assert_eq!(e.code, "RULE.MULTIPLE_MATCH", "{backend}");
        assert_eq!(e.details, Some(json!({"rows": [0, 1]})), "{backend}");
        assert_eq!(
            decide(a, &uuid(12), json!({"rating": 5})),
            json!({"outputs": {"limit": "2"}, "rows": [1]}),
            "{backend}"
        );
        assert_eq!(
            decide(a, &uuid(13), json!({"rating": 5})),
            json!({"outputs": [{"limit": "1"}, {"limit": "2"}], "rows": [0, 1]}),
            "{backend}"
        );
        assert_eq!(
            decide(a, &uuid(14), json!({"rating": 5})),
            json!({"outputs": {"limit": "3"}, "rows": [0, 1]}),
            "{backend}"
        );
        // typed inputs
        let e = fails(
            a,
            "decide_table",
            json!({"branch": BRANCH, "table": uuid(11), "inputs": {"rating": "high"}}),
        );
        assert_eq!(e.code, "MODEL.INVALID_VALUE", "{backend}");
        // an unknown table, and an object that is not a table
        for table in [
            uuid(99),
            uuid(PARCEL),
            "ubos://acme/DecisionTable/none".to_string(),
        ] {
            let e = fails(
                a,
                "decide_table",
                json!({"branch": BRANCH, "table": table, "inputs": {"rating": 1}}),
            );
            assert_eq!(e.code, "IAM.NOT_FOUND", "{backend} {table}");
        }
        // the table is not on main
        let e = fails(
            a,
            "decide_table",
            json!({"table": uuid(TIERS), "inputs": {"amount": "1"}}),
        );
        assert_eq!(e.code, "IAM.NOT_FOUND", "{backend}");
    }
}

#[test]
fn a_table_is_evaluated_in_its_version_valid_at_asof() {
    for (backend, mut a) in adapters("versions") {
        let a = &mut a;
        start(a);
        let v1 = version_of(a, TIERS, None);
        let first = ok(a, "commit_info", json!({"branch": BRANCH}))["commit_id"].clone();
        assert!(first.is_string(), "{backend}");
        commit(
            a,
            json!([{"op": "update", "object_id": uuid(TIERS), "base": v1,
                "body": {"rows": tiers("25.00")["rows"]},
                "valid": {"from": "2026-07-01", "kind": "supersede_from"}}]),
        );
        let at = |a: &mut Adapter, asof: Option<&str>| {
            let mut i = json!({"branch": BRANCH, "table": TIERS_URI, "inputs": {"amount": "2500"}});
            if let Some(d) = asof {
                i["asof"] = json!(d);
            }
            a.execute("decide_table", &i)
        };
        assert_eq!(
            at(a, Some("2026-06-30")).unwrap()["outputs"]["fee"],
            json!("20.00"),
            "{backend}"
        );
        assert_eq!(
            at(a, Some("2026-07-01")).unwrap()["outputs"]["fee"],
            json!("25.00"),
            "{backend}"
        );
        // the default is today
        assert_eq!(
            at(a, None).unwrap()["outputs"]["fee"],
            json!("25.00"),
            "{backend}"
        );
        assert_eq!(
            at(a, Some("2025-12-31")).unwrap_err().code,
            "QRY.NOT_FOUND_AT_TIME",
            "{backend}"
        );
        // the snapshot before the second version (FR-RULE-043: bitemporal)
        let old = ok(
            a,
            "decide_table",
            json!({"branch": BRANCH, "time": 2, "table": uuid(TIERS), "inputs": {"amount": "2500"}}),
        );
        assert_eq!(old["outputs"]["fee"], json!("20.00"), "{backend}");
        // and at a commit, by URI (the view path)
        let old = ok(
            a,
            "decide_table",
            json!({"branch": BRANCH, "commit": first, "table": TIERS_URI,
                "inputs": {"amount": "2500"}}),
        );
        assert_eq!(old["outputs"]["fee"], json!("20.00"), "{backend}");
        // a class below DecisionTable holds tables as well
        let mut body = tiers("30.00");
        body["owner"] = json!("ops");
        commit(a, json!([create(15, "TierTable", "own", body)]));
        let d = decide(a, "ubos://acme/TierTable/own", json!({"amount": "2500"}));
        assert_eq!(d["outputs"]["fee"], json!("30.00"), "{backend}");
    }
}

#[test]
fn a_commit_checks_the_declaration_and_reports_gaps_and_overlaps() {
    for (backend, mut a) in adapters("declaration") {
        let a = &mut a;
        start(a);
        // the members of the declaration
        let mut bad = tiers("20.00");
        bad["aggregator"] = json!("sum");
        let e = commit_fails(a, json!([create(30, "DecisionTable", "bad", bad)]));
        assert_eq!(e.code, "MODEL.INVALID_VALUE", "{backend}");
        let mut bad = tiers("20.00");
        bad["rows"][0]["then"] = json!({"tier": "small"});
        let e = commit_fails(a, json!([create(30, "DecisionTable", "bad", bad)]));
        assert_eq!(e.code, "MODEL.INVALID_VALUE", "{backend}");
        let mut bad = tiers("20.00");
        bad["hit_policy"] = json!("any");
        let e = commit_fails(a, json!([create(30, "DecisionTable", "bad", bad)]));
        assert_eq!(e.code, "MODEL.CONSTRAINT_VIOLATED", "{backend}");
        // a condition that is not an L1 expression over the inputs
        let mut bad = tiers("20.00");
        bad["rows"][1]["when"]["amount"] = json!("params.total < 10");
        let e = commit_fails(a, json!([create(30, "DecisionTable", "bad", bad)]));
        assert_eq!(e.code, "LOGIC.TYPE_ERROR", "{backend}");
        // a change that leaves the table incomplete is not committed either
        let v = version_of(a, TIERS, None);
        let e = commit_fails(
            a,
            json!([{"op": "update", "object_id": uuid(TIERS), "base": v,
                "body": {"hit_policy": "priority"}}]),
        );
        assert_eq!(e.code, "MODEL.DECLARATION_INCOMPLETE", "{backend}");
        // DSN-DVM-722 acceptance 1, FR-RULE-042 acceptance 1: a table missing the range
        // 1M–2M is committed with the gap reported as concrete input tuples
        let credit = json!({
            "name": "credit", "description": "credit", "hit_policy": "unique",
            "inputs": [{"name": "exposure", "type": "decimal"}],
            "outputs": [{"name": "approver", "type": "text"}],
            "rows": [
                {"when": {"exposure": "params.exposure < 1000000"}, "then": {"approver": "manager"}},
                {"when": {"exposure": "params.exposure >= 2000000"}, "then": {"approver": "board"}},
            ],
        });
        let gaps = json!([{"exposure": "1000000"}, {"exposure": "1000000.01"},
            {"exposure": "1500000"}, {"exposure": "1999999.99"}]);
        // the validation preview reports it before the commit
        let preview = ok(
            a,
            "validate",
            json!({"branch": BRANCH, "changes": [create(31, "DecisionTable", "credit", credit.clone())]}),
        );
        assert_eq!(preview["violations"], json!([]), "{backend}");
        assert_eq!(
            preview["warnings"][0]["details"]["gaps"], gaps,
            "{backend}: {preview}"
        );
        let r = commit(
            a,
            json!([create(31, "DecisionTable", "credit", credit.clone())]),
        );
        assert_eq!(
            r["warnings"],
            json!([{"code": "RULE.NO_MATCH", "object_id": uuid(31), "name": "credit",
                "severity": "warning", "message": "no row matches some input combinations",
                "details": {"gaps": gaps}}]),
            "{backend}"
        );
        // the pure operation gives the same counter-examples
        let c = ok(a, "check_table", json!({"table": credit}));
        assert_eq!(c["gaps"], gaps, "{backend}");
        assert_eq!(
            (&c["points"], &c["unchecked"]),
            (&json!(7), &json!([])),
            "{backend}"
        );
        // overlaps a unique table forbids, and its gap
        let r = commit(
            a,
            json!([create(32, "DecisionTable", "rated", rated("unique"))]),
        );
        let w = r["warnings"].as_array().cloned().unwrap_or_default();
        assert_eq!(w.len(), 2, "{backend}: {r}");
        assert_eq!(w[0]["details"]["gaps"], json!([{"rating": 2}]), "{backend}");
        assert_eq!(w[1]["code"], json!("RULE.MULTIPLE_MATCH"), "{backend}");
        assert_eq!(
            w[1]["details"]["overlaps"],
            json!([{"point": {"rating": 4}, "rows": [0, 1]}, {"point": {"rating": 5}, "rows": [0, 1]}]),
            "{backend}"
        );
        // a condition that fails on a representative value leaves the table unchecked
        let mut ratio = rated("first");
        ratio["rows"] = json!([{"when": {"rating": "div(100, params.rating, 0, \"half_even\") > 3"}, "then": {"limit": "1"}},
            {"then": {"limit": "2"}}]);
        let r = commit(a, json!([create(34, "DecisionTable", "ratio", ratio)]));
        assert_eq!(
            r["warnings"][0]["code"],
            json!("LOGIC.DIVISION_BY_ZERO"),
            "{backend}: {r}"
        );
        assert_eq!(
            decide(a, &uuid(34), json!({"rating": 50}))["rows"],
            json!([1]),
            "{backend}"
        );
        // a complete table without overlaps is committed without warnings
        let r = commit(
            a,
            json!([create(33, "DecisionTable", "clean", tiers("1.00"))]),
        );
        assert!(r.get("warnings").is_none(), "{backend}: {r}");
    }
}

#[test]
fn a_process_binds_the_table_versions_it_evaluated() {
    for (backend, mut a) in adapters("binding") {
        let a = &mut a;
        start(a);
        let v1 = version_of(a, TIERS, None);
        let out = ok(a, "execute", rate(101));
        assert_eq!(
            out["result"],
            json!({"tier": "medium", "fee": "20.00"}),
            "{backend}"
        );
        let parcel = ok(
            a,
            "read",
            json!({"branch": BRANCH, "object_id": uuid(PARCEL)}),
        );
        assert_eq!(parcel["body"]["fee"], json!("20"), "{backend}");
        // FR-RULE-043 acceptance 1: the commit lists the table version used
        assert_eq!(binding(a)["tables"], json!([v1]), "{backend}");
        // 10 for the instruction and 1 per row of the table (STD-ISA-053)
        let m = &out["metering"];
        assert_eq!(m["instructions"]["run"], json!(1), "{backend}: {m}");
        // a later version of the table from 2026-07-01: the process binds the version
        // valid at its asof
        commit(
            a,
            json!([{"op": "update", "object_id": uuid(TIERS), "base": v1,
                "body": {"rows": tiers("25.00")["rows"]},
                "valid": {"from": "2026-07-01", "kind": "supersede_from"}}]),
        );
        let v2 = version_of(a, TIERS, None);
        assert_ne!(v1, v2, "{backend}");
        assert_eq!(version_of(a, TIERS, Some("2026-03-01")), v1, "{backend}");
        let out = ok(a, "execute", rate(102));
        assert_eq!(out["result"]["fee"], json!("25.00"), "{backend}");
        assert_eq!(binding(a)["tables"], json!([v2]), "{backend}");
        let mut past = rate(103);
        past["ctx"] = json!({"asof": "2026-03-01"});
        let out = ok(a, "execute", past);
        assert_eq!(out["result"]["fee"], json!("20.00"), "{backend}");
        assert_eq!(binding(a)["tables"], json!([v1]), "{backend}");
        // a commit that evaluated no table has no `tables`
        commit(
            a,
            json!([create(21, "Parcel", "p-2", json!({"amount": "1"}))]),
        );
        assert!(binding(a).get("tables").is_none(), "{backend}");
    }
}

#[test]
fn a_failed_decision_commits_nothing() {
    for (backend, mut a) in adapters("failed") {
        let a = &mut a;
        start(a);
        let before = ok(a, "branch_info", json!({"branch": BRANCH}));
        // the table gives no row for the amount: the process fails with the inputs
        let v = version_of(a, TIERS, None);
        let mut narrow = tiers("20.00");
        narrow["rows"].as_array_mut().expect("rows").truncate(1);
        commit(
            a,
            json!([{"op": "update", "object_id": uuid(TIERS), "base": v,
                "body": {"rows": narrow["rows"]}, "valid": {"from": "2026-01-01"}}]),
        );
        let moved = ok(a, "branch_info", json!({"branch": BRANCH}));
        assert_ne!(before, moved, "{backend}");
        let e = fails(a, "execute", rate(111));
        assert_eq!(e.code, "RULE.NO_MATCH", "{backend}");
        assert_eq!(
            e.details.as_ref().map(|d| &d["inputs"]),
            Some(&json!({"amount": "2500"})),
            "{backend}"
        );
        assert_eq!(
            ok(a, "branch_info", json!({"branch": BRANCH})),
            moved,
            "{backend}"
        );
        let parcel = ok(
            a,
            "read",
            json!({"branch": BRANCH, "object_id": uuid(PARCEL)}),
        );
        assert!(parcel["body"].get("fee").is_none(), "{backend}: {parcel}");
    }
}

#[test]
fn a_deferred_process_binds_its_tables_at_the_application() {
    for (backend, mut a) in adapters("deferred") {
        let a = &mut a;
        start(a);
        commit(
            a,
            json!([create(
                60,
                "GovernanceSheet",
                "sheet-60",
                json!({"name": "acme.s60",
                "description": "rules", "layer": "tenant", "source": "Parcel { approvals: 1; }"})
            )]),
        );
        let v1 = version_of(a, TIERS, None);
        let mut call = rate(121);
        call["defer"] = json!(true);
        let out = ok(a, "execute", call);
        assert!(out.get("cseq").is_none(), "{backend}: {out}");
        let done = ok(
            a,
            "approve",
            json!({"pending_change_id": uuid(121), "approver": BOB}),
        );
        assert_eq!(done["state"], json!("applied"), "{backend}: {done}");
        let parcel = ok(
            a,
            "read",
            json!({"branch": BRANCH, "object_id": uuid(PARCEL)}),
        );
        assert_eq!(parcel["body"]["fee"], json!("20"), "{backend}");
        assert_eq!(binding(a)["tables"], json!([v1]), "{backend}");
    }
}

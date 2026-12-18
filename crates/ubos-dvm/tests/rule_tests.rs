//! Rule tests and rule coverage (PH-2 step 5d, DEC-103): FR-RULE-081 (test cases for
//! rules), FR-RULE-082 (tests gate merges, `RULE.TESTS_FAILED`), FR-RULE-083 (coverage)
//! and DSN-DVM-764, through the kernel operations `rule_test_define` and `rule_tests` and
//! the merge of a change set; the merge-time handling of attachments (finding M-8 of step
//! 5b) is tested here too.
//!
//! The classes are neutral: `Parcel` has an amount, a validation and the command ports
//! `rate` (its logic evaluates the decision table `tiers` and writes the outputs),
//! `settle` (emits an event) and `quote` (observes the outside world).
//!
//! Every test runs on the in-memory store and, when `UBOS_TEST_DATABASE` names a
//! PostgreSQL connection string, on PostgreSQL as well (each test in its own VAE scope).

use serde_json::{Value, json};
use ubos_dvm::Adapter;
use ubos_types::BpaError;

const NOW: &str = "2026-11-02T09:00:00.000000Z";
const BRANCH: &str = "feature/rules";
const ALICE: &str = "did:ubos:acme:01900000-0000-7000-8000-000000000020";
const TIERS_URI: &str = "ubos://acme/DecisionTable/tiers";
const P1_URI: &str = "ubos://acme/Parcel/p-1";

const TIERS: u32 = 10;
const SHEET: u32 = 11;
const P1: u32 = 20;
const P2: u32 = 21;

/// The adapters a test runs on: `(backend, adapter)`.
fn adapters(test: &str) -> Vec<(&'static str, Adapter)> {
    let mut out = vec![("memory", Adapter::new().expect("memory adapter"))];
    match std::env::var("UBOS_TEST_DATABASE") {
        Ok(url) => {
            let n = test
                .bytes()
                .fold(29u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b)));
            let tenant = format!("01890a5d-5d00-7000-8000-{:012x}", n);
            let vae = format!("01890a5d-5d00-7001-8000-{:012x}", n);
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
    format!("01890a5d-ac9d-7{:03x}-8000-{:012x}", n & 0xfff, n)
}

fn field(name: &str, type_: &str) -> Value {
    json!({"name": name, "type": type_, "label": name, "description": name})
}

fn port(name: &str) -> Value {
    json!({"name": name, "kind": "command", "description": name, "params": [],
        "impl": format!("acme.rating#{name}"), "permission": name})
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

fn sheet_body(source: &str) -> Value {
    json!({"name": "acme.parcels", "description": "rules of parcels", "layer": "tenant",
        "source": source})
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

fn update(a: &mut Adapter, branch: &str, n: u32, body: Value) {
    let base = read(a, branch, n)["version_hash"].clone();
    commit(
        a,
        branch,
        json!([{"op": "update", "object_id": uuid(n), "base": base, "body": body}]),
    );
}

fn classes() -> Value {
    json!([{
        "name": "Parcel", "namespace": "acme.work", "kind": "definition", "parent": "DataObject",
        "label": "Parcel", "description": "A parcel", "schema_version": 1,
        "fields": [field("amount", "decimal"), field("tier", "text"), field("fee", "decimal"),
            field("status", "text"), field("note", "text")],
        "events": [{"name": "ParcelSettled", "description": "a parcel was settled"}],
        "validations": [
            {"name": "amount_positive", "message": "the amount is positive",
                "rule": "this.amount is null or this.amount > 0", "severity": "error"},
            {"name": "note_short", "message": "the note is short",
                "rule": "this.note is null or length(this.note) < 20", "severity": "warning"}],
        "ports": [port("rate"), port("settle"), port("quote")],
    }])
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

/// A started adapter: the class, a branch with the logic, two parcels, the table `tiers`
/// and a sheet with two blocks.
fn start(a: &mut Adapter) {
    ok(a, "reset", json!({}));
    ok(a, "set_now", json!({"now": NOW}));
    ok(a, "load_genesis", json!({"classes": classes()}));
    ok(a, "create_branch", json!({"name": BRANCH, "from": "main"}));
    commit(
        a,
        BRANCH,
        json!([
            create(50, "Logic", "acme-rating", logic()),
            create(P1, "Parcel", "p-1", json!({"amount": "2500"})),
            create(P2, "Parcel", "p-2", json!({"amount": "500"})),
            create(TIERS, "DecisionTable", "tiers", tiers("20.00")),
        ]),
    );
    commit(
        a,
        BRANCH,
        json!([create(
            SHEET,
            "GovernanceSheet",
            "parcels",
            sheet_body(
                "Parcel { approvals: 2; }\nParcel[this.amount > 100000] { audit_level: \"strict\"; }"
            )
        )]),
    );
}

#[allow(clippy::too_many_arguments)]
fn define(
    a: &mut Adapter,
    branch: &str,
    n: u32,
    name: &str,
    kind: &str,
    rules: Value,
    given: Value,
    expect: Value,
) -> Value {
    ok(
        a,
        "rule_test_define",
        json!({"branch": branch, "object_id": uuid(n), "name": name, "kind": kind,
            "rules": rules, "given": given, "expect": expect}),
    )
}

fn run(a: &mut Adapter, input: Value) -> Value {
    ok(a, "rule_tests", input)
}

/// The result of a test of a run by its name.
fn result<'a>(report: &'a Value, name: &str) -> &'a Value {
    report["tests"]
        .as_array()
        .expect("tests")
        .iter()
        .find(|t| t["name"] == json!(name))
        .unwrap_or_else(|| panic!("no test {name} in {report}"))
}

fn outbox(a: &mut Adapter) -> Value {
    ok(a, "outbox", json!({}))
}

/// FR-RULE-081 acceptance: a test expecting `approvals: 2` fails when the rule changes so
/// that it yields 1.
#[test]
fn a_test_fails_when_the_rule_changes_the_expected_declaration() {
    for (backend, mut a) in adapters("declarations") {
        let a = &mut a;
        start(a);
        let t = define(
            a,
            BRANCH,
            100,
            "two approvals",
            "declarations",
            json!([format!("ubos://acme/GovernanceSheet/parcels")]),
            json!({"object": P1_URI}),
            json!({"properties": {"approvals": 2}}),
        );
        // the test is attached to the sheet by its object identifier
        assert_eq!(t["rules"], json!([uuid(SHEET)]), "{backend}");
        let r = run(a, json!({"branch": BRANCH}));
        assert_eq!(
            (&r["passed"], &r["failed"]),
            (&json!(1), &json!(0)),
            "{backend} {r}"
        );
        assert_eq!(r["branch"], json!(BRANCH), "{backend}");
        let item = result(&r, "two approvals");
        assert_eq!(item["passed"], json!(true), "{backend}");
        assert_eq!(item["actual"]["properties"]["approvals"]["count"], json!(2));
        // the rule changes: the test fails and says what it found
        update(a, BRANCH, SHEET, sheet_body("Parcel { approvals: 1; }"));
        let r = run(a, json!({"branch": BRANCH}));
        assert_eq!(
            (&r["passed"], &r["failed"]),
            (&json!(0), &json!(1)),
            "{backend} {r}"
        );
        let item = result(&r, "two approvals");
        assert_eq!(item["passed"], json!(false), "{backend}");
        assert_eq!(item["expected"], json!({"properties": {"approvals": 2}}));
        assert_eq!(item["actual"]["properties"]["approvals"]["count"], json!(1));

        // a test names rules of the branch, has a known kind and is attached to a rule
        for (input, code) in [
            (json!({"rules": [uuid(P1)]}), "MODEL.REFERENCE_INVALID"),
            (json!({"rules": []}), "MODEL.DECLARATION_INCOMPLETE"),
            (json!({"kind": "guess"}), "MODEL.INVALID_VALUE"),
            (json!({"name": ""}), "MODEL.DECLARATION_INCOMPLETE"),
        ] {
            let mut i = json!({"branch": BRANCH, "name": "x", "kind": "table",
                "rules": [uuid(TIERS)], "given": {}, "expect": {}});
            for (k, v) in input.as_object().expect("object") {
                i[k] = v.clone();
            }
            assert_eq!(fails(a, "rule_test_define", i).code, code, "{backend}");
        }
    }
}

/// FR-RULE-081: the kinds of a test — declarations, decision, validation, table and a
/// port call — over an object of the branch, a hypothetical object or fixtures; a port
/// call runs in the simulation profile and releases nothing.
#[test]
fn every_kind_of_rule_is_tested() {
    for (backend, mut a) in adapters("kinds") {
        let a = &mut a;
        start(a);
        let sheet = json!([uuid(SHEET)]);
        let table = json!([uuid(TIERS)]);
        // a decision of a port call: the sheet requires approvals for every parcel
        define(
            a,
            BRANCH,
            101,
            "settle needs approval",
            "decision",
            sheet.clone(),
            json!({"object": P1_URI, "port": "settle"}),
            json!({"outcome": "require", "steps": ["approval"]}),
        );
        // a hypothetical object above the threshold of the second block
        define(
            a,
            BRANCH,
            102,
            "large parcels are strict",
            "declarations",
            sheet.clone(),
            json!({"object": {"class": "Parcel", "body": {"amount": "250000"}}}),
            json!({"properties": {"audit_level": "strict", "approvals": 2}}),
        );
        // validations: an object that violates one, and one that only warns
        define(
            a,
            BRANCH,
            103,
            "negative amounts are refused",
            "validation",
            sheet.clone(),
            json!({"object": {"class": "Parcel", "body": {"amount": "-1"}}}),
            json!({"valid": false, "violations": ["amount_positive"]}),
        );
        define(
            a,
            BRANCH,
            104,
            "long notes warn",
            "validation",
            sheet.clone(),
            json!({"changes": [{"op": "create", "object_id": uuid(900), "class": "Parcel",
                "slug": "p-900", "body": {"amount": "1", "note": "a note that is rather long"}}]}),
            json!({"valid": true, "warnings": ["note_short"]}),
        );
        // the table, by its inputs
        define(
            a,
            BRANCH,
            105,
            "medium tier",
            "table",
            table.clone(),
            json!({"inputs": {"amount": "2500"}}),
            json!({"outputs": {"tier": "medium", "fee": "20.00"}, "rows": [1]}),
        );
        define(
            a,
            BRANCH,
            106,
            "an amount is needed",
            "table",
            table.clone(),
            json!({"inputs": {}}),
            json!({"error": "MODEL.DECLARATION_INCOMPLETE"}),
        );
        // a port call that evaluates the table: on a fixture, without approvals in force
        let sheet_head = read(a, BRANCH, SHEET)["version_hash"].clone();
        define(
            a,
            BRANCH,
            107,
            "rating writes the fee",
            "call",
            table.clone(),
            json!({"object": "ubos://acme/Parcel/p-9", "port": "rate", "principal": ALICE,
                "fixtures": [
                    {"op": "update", "object_id": uuid(SHEET), "base": sheet_head,
                        "body": sheet_body("Parcel[this.amount > 100000] { audit_level: \"strict\"; }")},
                    create(9, "Parcel", "p-9", json!({"amount": "50000"}))]}),
            json!({"outcome": "committed", "result": {"tier": "large", "fee": "50.00"}}),
        );
        // a call the rules stop: the decision requires an approval
        define(
            a,
            BRANCH,
            108,
            "settling is not immediate",
            "call",
            sheet.clone(),
            json!({"object": P1_URI, "port": "settle"}),
            json!({"error": "RULE.DECISION_REQUIRES"}),
        );
        // a call that observes the outside world gets the response the test gives
        define(
            a,
            BRANCH,
            109,
            "a quote notes the rate",
            "call",
            sheet.clone(),
            json!({"object": P1_URI, "port": "quote",
                "fixtures": [{"op": "update", "object_id": uuid(SHEET),
                    "base": sheet_head,
                    "body": sheet_body("Parcel[this.amount > 100000] { audit_level: \"strict\"; }")}],
                "responses": [{"instruction": "adapter.observe", "args": {"name": "rate"}, "result": "1.5"}]}),
            json!({"outcome": "committed", "result": "1.5"}),
        );
        // and an emitting call: nothing is released
        define(
            a,
            BRANCH,
            110,
            "settling without approvals",
            "call",
            sheet.clone(),
            json!({"object": P1_URI, "port": "settle",
                "fixtures": [{"op": "update", "object_id": uuid(SHEET),
                    "base": sheet_head,
                    "body": sheet_body("Parcel[this.amount > 100000] { audit_level: \"strict\"; }")}]}),
            json!({"outcome": "committed", "result": "settled"}),
        );

        let before = outbox(a);
        let head = ok(a, "commit_info", json!({"branch": BRANCH}))["cseq"].clone();
        let r = run(a, json!({"branch": BRANCH, "run_id": uuid(500)}));
        for t in r["tests"].as_array().expect("tests") {
            assert_eq!(t["passed"], json!(true), "{backend} {t}");
        }
        assert_eq!(
            (&r["passed"], &r["failed"]),
            (&json!(10), &json!(0)),
            "{backend}"
        );
        // nothing was released and the branch is as it was: the tests wrote on sandbox
        // branches of their own, which stay
        assert_eq!(outbox(a), before, "{backend}");
        assert_eq!(
            ok(a, "commit_info", json!({"branch": BRANCH}))["cseq"],
            head,
            "{backend}"
        );
        assert_eq!(read(a, BRANCH, P1)["body"].get("status"), None, "{backend}");
        let rating = result(&r, "rating writes the fee");
        let sandbox = rating["branch"].as_str().expect("branch");
        assert!(
            sandbox.starts_with(&format!("sandbox/test-{}-", uuid(500))),
            "{backend}"
        );
        assert_eq!(
            ok(a, "branch_info", json!({"branch": sandbox}))["kind"],
            json!("sandbox"),
            "{backend}"
        );
        assert_eq!(
            ok(a, "read", json!({"branch": sandbox, "object_id": uuid(9)}))["body"]["fee"],
            json!("50"),
            "{backend}"
        );
        // a test without fixtures read the branch itself
        assert_eq!(result(&r, "medium tier").get("branch"), None, "{backend}");
        // the run is a process, the port calls are its children
        let p = ok(a, "process_info", json!({"process_id": r["process_id"]}));
        assert_eq!(
            (&p["kind"], &p["state"]),
            (&json!("job"), &json!("committed")),
            "{backend}"
        );
        let kids = ok(
            a,
            "lineage",
            json!({"process_id": r["process_id"], "direction": "descendants"}),
        );
        assert_eq!(
            kids["processes"].as_array().map(Vec::len),
            Some(4),
            "{backend} {kids}"
        );

        // the run can be narrowed to tests, or to the tests attached to a rule
        let r = run(a, json!({"branch": BRANCH, "tests": [uuid(105)]}));
        assert_eq!(r["tests"].as_array().map(Vec::len), Some(1), "{backend}");
        let r = run(a, json!({"branch": BRANCH, "rules": [uuid(TIERS)]}));
        assert_eq!(r["tests"].as_array().map(Vec::len), Some(3), "{backend}");
    }
}

/// FR-RULE-083 acceptance: of the rows of a table, those no test exercises are listed as
/// uncovered; so are the blocks of a sheet, the attachments and the class validations.
#[test]
fn coverage_lists_what_no_test_exercises() {
    for (backend, mut a) in adapters("coverage") {
        let a = &mut a;
        start(a);
        let table = json!([uuid(TIERS)]);
        // the sheet applies to parcels through an attachment
        let att = ok(
            a,
            "attach_rule",
            json!({"branch": BRANCH, "rule": uuid(SHEET), "from": "2026-01-01"}),
        );
        define(
            a,
            BRANCH,
            101,
            "small tier",
            "table",
            table.clone(),
            json!({"inputs": {"amount": "5"}}),
            json!({"outputs": {"tier": "small", "fee": "5.00"}}),
        );
        define(
            a,
            BRANCH,
            102,
            "medium tier",
            "table",
            table.clone(),
            json!({"inputs": {"amount": "2500"}}),
            json!({"rows": [1]}),
        );
        let r = run(a, json!({"branch": BRANCH}));
        assert_eq!(r["failed"], json!(0), "{backend} {r}");
        let c = &r["coverage"];
        // two of the three rows are exercised; the third is listed
        let t = &c["tables"][0];
        assert_eq!(t["object_id"], json!(uuid(TIERS)), "{backend} {c}");
        assert_eq!(
            (&t["rows"], &t["hit"], &t["uncovered"], &t["tests"]),
            (&json!(3), &json!([0, 1]), &json!([2]), &json!(2)),
            "{backend} {c}"
        );
        // no test evaluated the sheet: both blocks, its attachment and the validations
        // are uncovered, and the sheet has no test attached
        let sh = &c["sheets"][0];
        assert_eq!(
            (&sh["blocks"], &sh["hit"], &sh["uncovered"], &sh["tests"]),
            (&json!(2), &json!([]), &json!([0, 1]), &json!(0)),
            "{backend} {c}"
        );
        assert_eq!(
            c["attachments"][0]["object_id"], att["attachment"],
            "{backend}"
        );
        assert_eq!(c["attachments"][0]["hit"], json!(false), "{backend}");
        assert_eq!(
            c["summary"],
            json!({"attachments": {"total": 1, "hit": 0}, "blocks": {"total": 2, "hit": 0},
                "rows": {"total": 3, "hit": 2}, "sheets": {"total": 1, "hit": 0},
                "tables": {"total": 1, "hit": 1}, "validations": {"total": 2, "hit": 0}}),
            "{backend}"
        );

        // a test of the declarations exercises the first block through the attachment; a
        // port call exercises the last row and the validations of the class
        define(
            a,
            BRANCH,
            103,
            "two approvals",
            "declarations",
            json!([uuid(SHEET), att["attachment"]]),
            json!({"object": P1_URI}),
            json!({"properties": {"approvals": 2}}),
        );
        let att_head = ok(
            a,
            "read",
            json!({"branch": BRANCH, "object_id": att["attachment"]}),
        )["version_hash"]
            .clone();
        define(
            a,
            BRANCH,
            104,
            "large tier by a call",
            "call",
            table.clone(),
            json!({"object": "ubos://acme/Parcel/p-9", "port": "rate",
                "fixtures": [
                    {"op": "end", "object_id": att["attachment"],
                        "base": att_head,
                        "valid": {"from": "2026-01-01"}},
                    create(9, "Parcel", "p-9", json!({"amount": "50000"}))]}),
            json!({"outcome": "committed"}),
        );
        let r = run(a, json!({"branch": BRANCH}));
        assert_eq!(r["failed"], json!(0), "{backend} {r}");
        let c = &r["coverage"];
        assert_eq!(c["tables"][0]["uncovered"], json!([]), "{backend} {c}");
        assert_eq!(
            (
                &c["sheets"][0]["hit"],
                &c["sheets"][0]["uncovered"],
                &c["sheets"][0]["tests"]
            ),
            (&json!([0]), &json!([1]), &json!(1)),
            "{backend} {c}"
        );
        assert_eq!(
            (&c["attachments"][0]["hit"], &c["attachments"][0]["tests"]),
            (&json!(true), &json!(1)),
            "{backend} {c}"
        );
        assert_eq!(
            c["validations"],
            json!([{"class": "Parcel", "name": "amount_positive", "hit": true},
                {"class": "Parcel", "name": "note_short", "hit": true}]),
            "{backend}"
        );
        assert_eq!(
            c["summary"]["rows"],
            json!({"total": 3, "hit": 3}),
            "{backend}"
        );
    }
}

fn change_set(a: &mut Adapter, n: u32, source: &str, action: &str) -> Result<Value, BpaError> {
    let mut i = json!({"action": action, "id": uuid(n)});
    match action {
        "open" => {
            i["source"] = json!(source);
            i["target"] = json!("main");
            i["title"] = json!("rules");
        }
        "approve" => i["approver"] = json!(ALICE),
        _ => {}
    }
    a.execute("change_set", &i)
}

/// Open, submit and approve a change set, and try its merge.
fn promote(a: &mut Adapter, n: u32, source: &str) -> Result<Value, BpaError> {
    for action in ["open", "submit", "approve"] {
        change_set(a, n, source, action)
            .unwrap_or_else(|e| panic!("{action}: {e} {:?}", e.details));
    }
    change_set(a, n, source, "merge")
}

/// FR-RULE-082, DSN-DVM-764 acceptance: a failing rule test refuses the merge of a change
/// set into a protected branch with `RULE.TESTS_FAILED`, listing the test.
#[test]
fn failing_tests_block_the_merge_of_rule_changes() {
    for (backend, mut a) in adapters("gate") {
        let a = &mut a;
        start(a);
        define(
            a,
            BRANCH,
            101,
            "medium fee",
            "table",
            json!([uuid(TIERS)]),
            json!({"inputs": {"amount": "2500"}}),
            json!({"outputs": {"tier": "medium", "fee": "20.00"}}),
        );
        define(
            a,
            BRANCH,
            102,
            "two approvals",
            "declarations",
            json!([uuid(SHEET)]),
            json!({"object": P1_URI}),
            json!({"properties": {"approvals": 2}}),
        );
        // the rules reach `main` with their tests: the tests pass on the merged state
        let merged = promote(a, 70, BRANCH).expect("merge");
        assert_eq!(merged["state"], json!("merged"), "{backend}");
        let summary = &merged["rule_tests"];
        assert_eq!(
            (&summary["tests"], &summary["passed"]),
            (&json!(2), &json!(2)),
            "{backend} {merged}"
        );
        assert_eq!(
            summary["coverage"]["rows"],
            json!({"total": 3, "hit": 1}),
            "{backend}"
        );
        // the merge commit carries the summary, and the approval evidence
        let audit = ok(
            a,
            "audit",
            json!({"branch": "main", "object_id": uuid(TIERS)}),
        );
        assert!(audit.to_string().contains(ALICE), "{backend} {audit}");

        // a change of the table that breaks a test of `main`
        ok(
            a,
            "create_branch",
            json!({"name": "feature/fees", "from": "main"}),
        );
        update(a, "feature/fees", TIERS, tiers("25.00"));
        let e = promote(a, 71, "feature/fees").expect_err("blocked");
        assert_eq!(e.code, "RULE.TESTS_FAILED", "{backend}");
        let d = e.details.expect("details");
        assert_eq!(
            (&d["tests"], &d["passed"]),
            (&json!(2), &json!(1)),
            "{backend} {d}"
        );
        let failed = d["failed"].as_array().expect("failed");
        assert_eq!(failed.len(), 1, "{backend} {d}");
        assert_eq!(failed[0]["test"], json!(uuid(101)), "{backend}");
        assert_eq!(failed[0]["name"], json!("medium fee"), "{backend}");
        assert_eq!(
            failed[0]["actual"]["outputs"]["fee"],
            json!("25.00"),
            "{backend}"
        );
        // nothing was merged, and the change set is still approved
        assert_eq!(
            ok(
                a,
                "decide_table",
                json!({"branch": "main", "table": TIERS_URI,
                "inputs": {"amount": "2500"}})
            )["outputs"]["fee"],
            json!("20.00"),
            "{backend}"
        );
        assert_eq!(
            ok(a, "change_set", json!({"action": "get", "id": uuid(71)}))["state"],
            json!("approved"),
            "{backend}"
        );
        // the same run can be made before the merge is asked for
        let r = run(a, json!({"source": "feature/fees", "target": "main"}));
        assert_eq!(
            (&r["passed"], &r["failed"]),
            (&json!(1), &json!(1)),
            "{backend}"
        );
        // BPA 1.0-rc10 (STD-LGS-047): `branch` is the target, `base` the sandbox with the
        // merged state
        assert_eq!(r["branch"], json!("main"), "{backend}");
        assert!(
            r["base"]
                .as_str()
                .expect("base")
                .starts_with("sandbox/test-"),
            "{backend}"
        );

        // the test is brought in line with the rule on the branch: the change set gets a
        // new preview, is approved again and merges
        define(
            a,
            "feature/fees",
            101,
            "medium fee",
            "table",
            json!([uuid(TIERS)]),
            json!({"inputs": {"amount": "2500"}}),
            json!({"outputs": {"tier": "medium", "fee": "25.00"}}),
        );
        let cs = ok(a, "change_set", json!({"action": "get", "id": uuid(71)}));
        assert_eq!(cs["state"], json!("submitted"), "{backend}");
        change_set(a, 71, "feature/fees", "approve").expect("approve");
        let merged = change_set(a, 71, "feature/fees", "merge").expect("merge");
        assert_eq!(
            merged["rule_tests"]["passed"],
            json!(2),
            "{backend} {merged}"
        );
        assert_eq!(
            ok(
                a,
                "decide_table",
                json!({"branch": "main", "table": TIERS_URI,
                "inputs": {"amount": "2500"}})
            )["outputs"]["fee"],
            json!("25.00"),
            "{backend}"
        );

        // a merge that changes no rule runs no tests
        ok(
            a,
            "create_branch",
            json!({"name": "feature/data", "from": "main"}),
        );
        commit(
            a,
            "feature/data",
            json!([create(30, "Parcel", "p-30", json!({"amount": "7"}))]),
        );
        let merged = ok(
            a,
            "merge",
            json!({"source": "feature/data", "target": "main"}),
        );
        assert_eq!(merged["merged"], json!(true), "{backend}");
        assert_eq!(merged.get("rule_tests"), None, "{backend}");
    }
}

/// Finding M-8 of step 5b: a merge handles the ends of the periods of the attachments it
/// brings — an end the clock has reached is an event of the merge commit, a
/// later end a timer.
#[test]
fn a_merge_handles_the_attachments_it_brings() {
    for (backend, mut a) in adapters("merge-attachments") {
        let a = &mut a;
        start(a);
        ok(
            a,
            "create_branch",
            json!({"name": "feature/base", "from": BRANCH}),
        );
        ok(
            a,
            "create_branch",
            json!({"name": "feature/work", "from": "feature/base"}),
        );
        // an attachment whose period is over, and one that ends in the future
        let past = ok(
            a,
            "attach_rule",
            json!({"branch": "feature/work", "rule": uuid(SHEET), "from": "2026-01-01", "to": "2026-06-01"}),
        );
        let future = ok(
            a,
            "attach_rule",
            json!({"branch": "feature/work", "rule": uuid(SHEET), "from": "2026-01-01", "to": "2026-12-01"}),
        );
        let ended = |a: &mut Adapter| -> Vec<Value> {
            let all = outbox(a)["effects"].as_array().cloned().unwrap_or_default();
            let mine: Vec<Value> = all
                .into_iter()
                .filter(|e| e["type"] == json!("RuleAttachmentEnded"))
                .collect();
            let ids: Vec<Value> = mine.iter().map(|e| e["effect_id"].clone()).collect();
            if !ids.is_empty() {
                ok(a, "ack", json!({"effect_ids": ids}));
            }
            mine
        };
        ended(a);
        let merged = ok(
            a,
            "merge",
            json!({"source": "feature/work", "target": "feature/base"}),
        );
        assert_eq!(merged["merged"], json!(true), "{backend}");
        // the end already reached is an event of the merge commit on the target
        let events = ended(a);
        assert_eq!(events.len(), 1, "{backend} {events:?}");
        assert_eq!(events[0]["branch"], json!("feature/base"), "{backend}");
        assert_eq!(events[0]["object_id"], past["attachment"], "{backend}");
        assert_eq!(
            events[0]["payload"],
            json!({"rule": uuid(SHEET), "valid_to": "2026-06-01"}),
            "{backend}"
        );
        // the later end is fired by the clock on the target
        ok(a, "set_now", json!({"now": "2026-12-01T00:00:01.000000Z"}));
        let events = ended(a);
        let on_base: Vec<&Value> = events
            .iter()
            .filter(|e| e["branch"] == json!("feature/base"))
            .collect();
        assert_eq!(on_base.len(), 1, "{backend} {events:?}");
        assert_eq!(on_base[0]["object_id"], future["attachment"], "{backend}");

        // the merged attachments are in force on the target as on the source
        ok(a, "set_now", json!({"now": NOW}));
        let list = ok(
            a,
            "attachments",
            json!({"branch": "feature/base", "rule": uuid(SHEET)}),
        );
        assert_eq!(
            list["attachments"].as_array().map(Vec::len),
            Some(1),
            "{backend} {list}"
        );
        assert_eq!(
            list["attachments"][0]["attachment"], future["attachment"],
            "{backend}"
        );
    }
}

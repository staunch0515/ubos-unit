//! `forge simulate` (DSN-FRG-205; FR-DEV-041, FR-DEV-042; PH-2 step 5c, DEC-103): a
//! changed fee logic is replayed over the recorded port calls of a VAE, and every changed
//! fee is listed with its old and new value; nothing is released. The library runs in
//! memory and, when `UBOS_TEST_DATABASE` names a PostgreSQL connection string, the command
//! line runs against a VAE of that database.

use serde_json::{Value, json};
use std::process::Command;
use ubos_dvm::Adapter;
use ubos_forge::simulate::{Spec, run, run_id, text, unchanged};

const BRANCH: &str = "feature/app";
const CANDIDATE: &str = "feature/candidate";
const ALICE: &str = "did:ubos:acme:01900000-0000-7000-8000-000000000020";

fn uuid(n: u32) -> String {
    format!("01890a5d-ac9d-7{:03x}-8000-{:012x}", n & 0xfff, n)
}

fn ok(a: &mut Adapter, op: &str, input: Value) -> Value {
    a.execute(op, &input)
        .unwrap_or_else(|e| panic!("{op} {input}: {e} {:?}", e.details))
}

fn field(name: &str, type_: &str) -> Value {
    json!({"name": name, "type": type_, "label": name, "description": name})
}

/// The fee logic: `charge` writes the flat fee of a parcel; `ship` emits an event.
fn logic(rate: &str) -> Value {
    json!({"name": "acme.fees", "abi": "1.0", "profile": "standard",
    "capabilities": ["commit", "read", "emit"], "exports": ["charge", "ship"],
    "state": "committed", "tier": "host",
    "source": {"functions": {
        "charge": {"params": [], "body": [
            {"do": "read.get", "args": {"target": "self_id"}},
            {"do": "commit.update", "args": {"target": "self_id",
                "set": {"fee": format!("\"{rate}\"")}}},
            {"return": format!("\"{rate}\"")}]},
        "ship": {"params": [], "body": [
            {"do": "read.get", "args": {"target": "self_id"}},
            {"do": "commit.update", "args": {"target": "self_id", "set": {"status": "\"shipped\""}}},
            {"do": "emit.event", "args": {"type": "\"ParcelShipped\"", "subject": "self_id", "payload": {}}},
            {"return": "\"shipped\""}]},
    }}})
}

/// The four days of the fixed history.
const DAYS: [&str; 4] = ["2024-03-04", "2024-03-05", "2024-03-06", "2024-03-07"];

/// The day `back` days before today (UTC), from the system clock.
fn day_before_today(back: u64) -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_secs();
    // civil date from the days since 1970-01-01 (proleptic Gregorian calendar)
    let z = (secs / 86_400 - back) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (
        doy - (153 * mp + 2) / 5 + 1,
        if mp < 10 { mp + 3 } else { mp - 9 },
    );
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// A VAE with three days of history (two charges and a shipment) and, on the fourth day,
/// a candidate branch whose fee logic has another fee.
fn history(a: &mut Adapter, days: &[String; 4]) {
    ok(a, "reset", json!({}));
    ok(
        a,
        "set_now",
        json!({"now": format!("{}T09:00:00.000000Z", days[0])}),
    );
    let port = |name: &str| {
        json!({"name": name, "kind": "command", "description": name, "params": [],
            "impl": format!("acme.fees#{name}"), "permission": name})
    };
    let classes = json!([{
        "name": "Parcel", "namespace": "acme.work", "kind": "definition", "parent": "DataObject",
        "label": "Parcel", "description": "A parcel", "schema_version": 1,
        "fields": [field("amount", "decimal"), field("fee", "decimal"), field("status", "text")],
        "events": [{"name": "ParcelShipped", "description": "a parcel was shipped"}],
        "ports": [port("charge"), port("ship")],
    }]);
    ok(a, "load_genesis", json!({"classes": classes}));
    ok(a, "create_branch", json!({"name": BRANCH, "from": "main"}));
    ok(
        a,
        "commit",
        json!({"branch": BRANCH, "changes": [
            {"op": "create", "object_id": uuid(50), "class": "Logic", "slug": "acme-fees",
                "body": logic("10")},
            {"op": "create", "object_id": uuid(1), "class": "Parcel", "slug": "p-1",
                "body": {"amount": "2500"}},
            {"op": "create", "object_id": uuid(2), "class": "Parcel", "slug": "p-2",
                "body": {"amount": "400"}},
        ]}),
    );
    let call = |a: &mut Adapter, now: &str, slug: &str, port: &str, process: u32| {
        ok(a, "set_now", json!({"now": now}));
        ok(
            a,
            "execute",
            json!({"branch": BRANCH, "target": format!("ubos://acme/Parcel/{slug}"), "port": port,
                "params": {}, "process": {"process_id": uuid(process), "initiator": ALICE}}),
        );
    };
    call(
        a,
        &format!("{}T10:00:00.000000Z", days[0]),
        "p-1",
        "charge",
        101,
    );
    call(
        a,
        &format!("{}T10:00:00.000000Z", days[1]),
        "p-2",
        "charge",
        102,
    );
    call(
        a,
        &format!("{}T10:00:00.000000Z", days[2]),
        "p-1",
        "ship",
        103,
    );
    ok(
        a,
        "set_now",
        json!({"now": format!("{}T00:00:01.000000Z", days[3])}),
    );
    ok(
        a,
        "create_branch",
        json!({"name": CANDIDATE, "from": BRANCH}),
    );
    let base = ok(
        a,
        "read",
        json!({"branch": CANDIDATE, "object_id": uuid(50)}),
    )["version_hash"]
        .clone();
    ok(
        a,
        "commit",
        json!({"branch": CANDIDATE, "changes": [
            {"op": "update", "object_id": uuid(50), "base": base, "body": logic("12")}]}),
    );
}

fn spec() -> Spec {
    let mut s = Spec::new(CANDIDATE);
    s.target = BRANCH.into();
    s.logic = true;
    s
}

#[test]
fn a_changed_fee_logic_is_replayed_and_every_changed_fee_listed() {
    let mut a = Adapter::new().expect("adapter");
    history(&mut a, &DAYS.map(String::from));
    let outbox = ok(&mut a, "outbox", json!({}));
    let report = run(&mut a, &spec()).expect("simulate");
    // DSN-FRG-205 acceptance: every changed fee with its old and new value
    assert_eq!(report["command"], json!("simulate"));
    assert_eq!(report["coverage"]["processes"], json!(3));
    assert_eq!(report["changed"], json!(2), "{report}");
    let results = report["results"].as_array().expect("results");
    let fee = |n: usize| {
        let d = results[n]["differences"].as_array().expect("differences");
        assert_eq!(d.len(), 1, "{d:?}");
        assert_eq!(d[0]["class"], json!("Parcel"));
        assert_eq!(d[0]["field"], json!("fee"));
        (
            d[0]["object_id"].clone(),
            d[0]["actual"].clone(),
            d[0]["simulated"].clone(),
        )
    };
    assert_eq!(fee(0), (json!(uuid(1)), json!("10"), json!("12")));
    assert_eq!(fee(1), (json!(uuid(2)), json!("10"), json!("12")));
    assert_eq!(results[2]["changed"], json!(false));
    assert!(results[2].get("differences").is_none());
    // FR-DEV-042: the shipment of the history emitted an event; its re-run released none
    assert_eq!(report["external_effects"], json!("disabled"));
    assert_eq!(ok(&mut a, "outbox", json!({})), outbox);
    assert!(!unchanged(&report));
    let t = text(&report);
    assert!(t.contains("CHANGED 2024-03-04"), "{t}");
    assert!(t.contains(".fee: \"10\" -> \"12\""), "{t}");
    assert!(
        t.contains("3 of 3 calls simulated (2024-03-04 to 2024-03-06), 2 changed"),
        "{t}"
    );
    // the run is stored in the VAE under a generated identifier
    let id = report["run_id"].as_str().expect("run_id");
    let stored = ok(&mut a, "read", json!({"branch": BRANCH, "object_id": id}));
    assert_eq!(stored["body"]["results"].as_array().map(Vec::len), Some(3));

    // without `--logic` the rules alone are candidates: nothing changes
    let mut rules_only = spec();
    rules_only.logic = false;
    let report = run(&mut a, &rules_only).expect("simulate");
    assert!(unchanged(&report), "{report}");

    // FR-RULE-072: a budget smaller than the selection states the coverage and asks to
    // narrow the window
    let mut small = spec();
    small.processes = 1;
    small.port = Some("charge".into());
    let report = run(&mut a, &small).expect("simulate");
    assert_eq!(
        report["coverage"],
        json!({"processes": 1, "selected": 2, "complete": false,
            "from": "2024-03-04", "to": "2024-03-04"})
    );
    assert!(text(&report).contains("narrow the window"));
}

#[test]
fn generated_run_identifiers_are_uuids() {
    let (a, b) = (run_id().expect("id"), run_id().expect("id"));
    assert_ne!(a, b);
    for id in [a, b] {
        let parts: Vec<&str> = id.split('-').collect();
        let lengths: Vec<usize> = parts.iter().map(|p| p.len()).collect();
        assert_eq!(lengths, [8, 4, 4, 4, 12], "{id}");
        assert!(parts[2].starts_with('7'), "{id}");
        assert!(
            id.bytes().all(|c| c == b'-' || c.is_ascii_hexdigit()),
            "{id}"
        );
    }
}

fn forge(args: &[&str]) -> (Option<i32>, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_forge"))
        .args(args)
        .output()
        .expect("forge");
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn the_command_states_its_usage() {
    for args in [
        vec!["simulate"],
        vec!["simulate", "--database", "x"],
        vec!["simulate", "--source", "feature/candidate"],
        vec![
            "simulate",
            "--database",
            "x",
            "--source",
            "y",
            "--budget",
            "0",
        ],
        vec![
            "simulate",
            "--database",
            "x",
            "--source",
            "y",
            "--tenant",
            "z",
        ],
        vec!["simulate", "--database", "x", "--source", "y", "--what"],
    ] {
        let (code, _, err) = forge(&args);
        assert_eq!(code, Some(2), "{args:?}");
        assert!(!err.is_empty(), "{args:?}");
    }
    let (_, _, err) = forge(&["simulate"]);
    assert!(err.contains("forge simulate --database"), "{err}");
}

#[test]
fn the_command_simulates_a_vae_of_a_database() {
    let Ok(url) = std::env::var("UBOS_TEST_DATABASE") else {
        eprintln!("UBOS_TEST_DATABASE not set: the command line is not run against a VAE");
        return;
    };
    let mut a = Adapter::postgres_scope(
        &url,
        "01890a5d-5c10-7000-8000-000000000001",
        "01890a5d-5c10-7001-8000-000000000001",
    )
    .expect("postgres adapter");
    // the command reads the system clock: the history lies in the three days before today
    let days = [3, 2, 1, 0].map(day_before_today);
    history(&mut a, &days);
    let scope = a.engine_mut().store.scope().expect("scope");
    drop(a);
    let dir = std::env::temp_dir().join(format!("forge-simulate-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let file = dir.join("report.json");
    let common = [
        "--database",
        url.as_str(),
        "--tenant",
        scope.tenant.as_str(),
        "--vae",
        scope.vae.as_str(),
        "--authority",
        scope.authority.as_str(),
        "--source",
        CANDIDATE,
        "--target",
        BRANCH,
    ];
    // changed logic: exit status 1, the changed fees listed, the report written
    let mut args = vec![
        "simulate",
        "--logic",
        "--json",
        "--report",
        file.to_str().expect("path"),
    ];
    args.extend(common);
    let (code, out, err) = forge(&args);
    assert_eq!(code, Some(1), "{out}\n{err}");
    let report: Value = serde_json::from_str(&out).expect("json");
    assert_eq!(report["changed"], json!(2), "{report}");
    assert_eq!(report["coverage"]["complete"], json!(true));
    assert_eq!(
        report["results"][0]["differences"][0]["actual"],
        json!("10")
    );
    assert_eq!(
        report["results"][0]["differences"][0]["simulated"],
        json!("12")
    );
    let written: Value =
        serde_json::from_str(&std::fs::read_to_string(&file).expect("report")).expect("json");
    assert_eq!(written, report);
    // the rules alone: nothing changes, exit status 0, and the text form
    let mut args = vec![
        "simulate",
        "--from",
        days[1].as_str(),
        "--to",
        days[2].as_str(),
    ];
    args.extend(common);
    let (code, out, err) = forge(&args);
    assert_eq!(code, Some(0), "{out}\n{err}");
    let line = format!("1 of 1 calls simulated ({0} to {0}), 0 changed", days[1]);
    assert!(out.contains(&line), "{out}");
    // an unknown source branch: the simulation cannot run
    let mut args = vec!["simulate"];
    args.extend(common);
    args.extend(["--source", "feature/none"]);
    let (code, _, err) = forge(&args);
    assert_eq!(code, Some(2), "{err}");
    std::fs::remove_dir_all(&dir).ok();
    // nothing was released by the two simulations
    let mut a = Adapter::postgres_existing(&url, &scope.tenant, &scope.vae, &scope.authority)
        .expect("postgres adapter");
    let effects = ok(&mut a, "outbox", json!({}))["effects"]
        .as_array()
        .map(Vec::len);
    assert_eq!(effects, Some(1));
}

//! A Forge project as a Buk, end to end (VER-CONF-8424; PH-2 step 7d, DEC-107, DEC-108;
//! FR-DEV-011, DSN-FRG-301, -304, -305, -307): the `forge` binary scaffolds a project,
//! checks, tests, packs (twice, the same bytes), signs and verifies it; the archive is
//! installed on `main` of an in-memory VAE with its verification record. A second version
//! adds a required field through a lens and a view; after the upgrade an object written
//! under the first version is read through the lens.

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;
use ubos_dvm::Adapter;

const NOW: &str = "2026-12-01T09:00:00.000000Z";
const NAME: &str = "acme.stock";
const KEY: &str = "1111111111111111111111111111111111111111111111111111111111111111";
const MAKER: &str = "did:ubos:acme:01900000-0000-7000-8000-000000000020";
const CHECKER: &str = "did:ubos:acme:01900000-0000-7000-8000-000000000021";
const OLD: &str = "00000000-0000-4000-8000-000000000801";
const VIEW: &str = "00000000-0000-4000-8000-000000000901";

/// Run `forge` in `dir`; `(exit status, stdout)`.
fn forge(dir: &Path, args: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_forge"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("forge runs");
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    (out.status.code().unwrap_or(-1), text)
}

fn ok(dir: &Path, args: &[&str]) -> String {
    let (status, text) = forge(dir, args);
    assert_eq!(status, 0, "forge {args:?}:\n{text}");
    text
}

fn json_of(dir: &Path, args: &[&str]) -> Value {
    let text = ok(dir, args);
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("forge {args:?}: {e}\n{text}"))
}

fn read(path: &Path) -> Value {
    ubos_forge::pack::read(path).expect("a JSON file")
}

fn call(a: &mut Adapter, op: &str, input: Value) -> Value {
    a.execute(op, &input)
        .unwrap_or_else(|e| panic!("{op}: {}", ubos_forge::pack::explain(&e)))
}

fn uuid(n: u32) -> String {
    format!("00000000-0000-4000-8000-{n:012x}")
}

/// Stage an archive on `main` with its verification record and merge its change set.
fn install(a: &mut Adapter, archive: &Value, record: &Value, cs: u32) -> Value {
    let staged = call(
        a,
        "buk_install",
        json!({"archive": archive, "target": "main", "change_set": uuid(cs),
               "principal": MAKER, "verifications": [record]}),
    );
    let step = |action: &str, who: &str, by: &str| {
        let mut i = json!({"action": action, "id": uuid(cs)});
        if !who.is_empty() {
            i[who] = json!(by);
        }
        i
    };
    call(a, "change_set", step("submit", "principal", MAKER));
    call(a, "change_set", step("approve", "approver", CHECKER));
    call(a, "change_set", step("merge", "", ""));
    staged
}

/// check → test → pack twice → sign → verify; the signed archive and its record.
fn build(work: &Path, version: &str, previous: Option<&str>) -> (Value, Value, PathBuf) {
    let check = json_of(work, &["check", NAME, "--json"]);
    assert_eq!(check["errors"], 0, "{check}");
    let test = json_of(work, &["test", NAME, "--json"]);
    assert_eq!(test["failed"], 0, "{test}");
    assert_eq!(test["results"][0]["kind"], "buk", "{test}");
    // the same sources give the same bytes and the same root (FR-PKG-012)
    let file = work.join(format!("{NAME}/dist/{NAME}-{version}.buk"));
    let first = json_of(work, &["pack", NAME, "--json"]);
    let bytes = std::fs::read(&file).expect("archive");
    let second = json_of(work, &["pack", NAME, "--out", "again.buk", "--json"]);
    assert_eq!(first["root"], second["root"]);
    assert_eq!(
        bytes,
        std::fs::read(work.join("again.buk")).expect("archive")
    );
    let paths: Vec<&str> = first["items"]
        .as_array()
        .expect("items")
        .iter()
        .filter_map(|x| x["path"].as_str())
        .collect();
    assert!(paths.windows(2).all(|w| w[0] < w[1]), "{paths:?}");
    // an unsigned archive is not verified: exit status 1, the check `signature` fails
    let archive = file.to_str().expect("path");
    let (status, text) = forge(work, &["verify", archive, "--at", NOW]);
    assert_eq!(status, 1, "{text}");
    assert!(text.contains("FAIL signature"), "{text}");
    let signed = json_of(
        work,
        &[
            "sign",
            archive,
            "--key",
            "publisher.key",
            "--publisher",
            "publisher.json",
            "--json",
        ],
    );
    assert_eq!(signed["root"], first["root"]);
    assert_eq!(signed["key_id"], "did:web:acme.example#k1");
    let mut args = vec![
        "verify",
        archive,
        "--publishers",
        "publisher.json",
        "--at",
        NOW,
        "--out",
        "record.json",
        "--json",
    ];
    if let Some(p) = previous {
        args.extend(["--previous", p]);
    }
    let verified = json_of(work, &args);
    assert_eq!(verified["status"], "verified", "{verified}");
    let record = read(&work.join("record.json"));
    assert_eq!(record, verified["record"]);
    let names: Vec<&str> = record["checks"]
        .as_array()
        .expect("checks")
        .iter()
        .filter_map(|c| c["name"].as_str())
        .collect();
    assert_eq!(
        names,
        [
            "archive",
            "signature",
            "abi",
            "capabilities",
            "documentation",
            "namespaces",
            "dependencies",
            "lenses",
            "logic",
            "scenarios"
        ]
    );
    assert_eq!(record["archive_root"], first["root"]);
    (read(&file), record, file)
}

fn replace(path: &Path, from: &str, to: &str) {
    let text = std::fs::read_to_string(path).expect("source");
    assert!(text.contains(from), "{}: no {from}", path.display());
    std::fs::write(path, text.replace(from, to)).expect("write");
}

#[test]
fn a_scaffolded_buk_is_packed_signed_verified_installed_and_upgraded() {
    let work = Path::new(env!("CARGO_TARGET_TMPDIR")).join("forge-buk");
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).expect("work directory");
    std::fs::write(work.join("publisher.key"), KEY).expect("key");

    // version 0.1.0: the scaffold as `forge new` wrote it
    let new = json_of(&work, &["new", NAME, "--json"]);
    assert_eq!(new["written"].as_array().map(Vec::len), Some(5), "{new}");
    let (status, _) = forge(&work, &["new", NAME]);
    assert_eq!(status, 2, "a second scaffold in the same directory");
    let (v1, record1, file1) = build(&work, "0.1.0", None);
    let kinds: Vec<&str> = v1["items"]
        .as_array()
        .expect("items")
        .iter()
        .filter_map(|x| x["kind"].as_str())
        .collect();
    assert_eq!(kinds, ["class", "scenario", "seed"]);
    assert_eq!(v1["manifest"]["namespaces"], json!([NAME]));

    // a VAE trusts the publisher and installs the Buk on `main` with the record
    let mut a = Adapter::new().expect("memory adapter");
    call(&mut a, "set_now", json!({"now": NOW}));
    call(&mut a, "load_genesis", json!({"classes": []}));
    call(
        &mut a,
        "buk_trust",
        json!({"did": read(&work.join("publisher.json"))}),
    );
    let e = a
        .execute(
            "buk_install",
            &json!({"archive": v1, "target": "main", "change_set": uuid(9), "principal": MAKER}),
        )
        .expect_err("main admits a verified Buk only");
    assert_eq!(e.code, "PKG.NOT_VERIFIED");
    let staged = install(&mut a, &v1, &record1, 1);
    assert_eq!(staged["plan"]["action"], "install", "{staged}");
    let buks = call(&mut a, "buks", json!({"branch": "main"}));
    assert_eq!(buks["buks"][0]["name"], NAME);
    assert_eq!(buks["buks"][0]["version"], "0.1.0");
    assert_eq!(buks["buks"][0]["status"], "installed");
    // the class and its rule are in force; the seed is there
    call(
        &mut a,
        "commit",
        json!({"branch": "main", "changes": [{"op": "create", "object_id": OLD,
            "class": "StockItem", "slug": "old", "body": {"title": "Old", "quantity": 3}}]}),
    );
    let e = a
        .execute(
            "commit",
            &json!({"branch": "main", "changes": [{"op": "create", "object_id": uuid(0x802),
                "class": "StockItem", "slug": "bad", "body": {"title": "Bad", "quantity": 0}}]}),
        )
        .expect_err("the validation of the class");
    assert_eq!(e.code, "RULE.VALIDATION_FAILED");
    let seed = call(
        &mut a,
        "read",
        json!({"branch": "main", "object_id": v1["content"]["seed/sample"]["object_id"]}),
    );
    assert_eq!(seed["body"]["title"], "Sample", "{seed}");

    // version 0.2.0: a required field `priority`, filled for stored objects by a lens,
    // and a view
    let project = work.join(NAME);
    replace(
        &project.join("forge.toml"),
        "version = \"0.1.0\"",
        "version = \"0.2.0\"",
    );
    let model = project.join("model/stock.yaml");
    replace(&model, "schema_version: 1", "schema_version: 2");
    replace(
        &model,
        "    validations:",
        "      - {name: priority, label: Priority, description: How urgent, type: text, required: true}\n    validations:",
    );
    let mut text = std::fs::read_to_string(&model).expect("model");
    text.push_str(
        "lenses:\n  - class: StockItem\n    from: 1\n    to: 2\n    ops:\n      - {op: default, field: priority, value: normal}\n",
    );
    std::fs::write(&model, text).expect("model");
    replace(
        &project.join("seed/sample.yaml"),
        "quantity: 1}",
        "quantity: 1, priority: low}",
    );
    let tests = project.join("tests/stock.yaml");
    replace(&tests, "quantity: 2}}", "quantity: 2, priority: high}}");
    replace(&tests, "quantity: 0}}", "quantity: 0, priority: high}}");
    std::fs::create_dir_all(project.join("views")).expect("views");
    std::fs::write(
        project.join("views/items.yaml"),
        format!(
            "objects:\n  - object_id: {VIEW}\n    class: View\n    slug: items\n    body: {{name: acme.stock.items, description: All items}}\n"
        ),
    )
    .expect("view");
    let (v2, record2, _) = build(&work, "0.2.0", file1.to_str());
    let kinds: Vec<(&str, &str)> = v2["items"]
        .as_array()
        .expect("items")
        .iter()
        .filter_map(|x| Some((x["kind"].as_str()?, x["path"].as_str()?)))
        .collect();
    assert_eq!(
        kinds,
        [
            ("class", "classes/stock-item"),
            ("object", "lenses/stock-item-2"),
            ("migration", "migrations/stock-item-2"),
            ("scenario", "scenarios/items"),
            ("seed", "seed/sample"),
            ("object", "views/items"),
        ]
    );
    let staged = install(&mut a, &v2, &record2, 2);
    assert_eq!(staged["plan"]["action"], "upgrade", "{staged}");
    assert_eq!(staged["plan"]["from_version"], "0.1.0", "{staged}");
    assert_eq!(
        call(&mut a, "buks", json!({"branch": "main"}))["buks"][0]["version"],
        "0.2.0"
    );
    // the object written under version 1 is read through the lens, and as it was written
    let now = call(&mut a, "read", json!({"branch": "main", "object_id": OLD}));
    assert_eq!(
        now["body"],
        json!({"title": "Old", "quantity": 3, "priority": "normal"}),
        "{now}"
    );
    let then = call(
        &mut a,
        "read",
        json!({"branch": "main", "object_id": OLD, "schema_version": 1}),
    );
    assert_eq!(
        then["body"],
        json!({"title": "Old", "quantity": 3}),
        "{then}"
    );
    // version 2 is in force for writes, and the view of the Buk is installed
    let e = a
        .execute(
            "commit",
            &json!({"branch": "main", "changes": [{"op": "create", "object_id": uuid(0x803),
                "class": "StockItem", "slug": "new", "body": {"title": "New"}}]}),
        )
        .expect_err("priority is required");
    assert_eq!(e.code, "MODEL.CONSTRAINT_VIOLATED");
    let view = call(&mut a, "read", json!({"branch": "main", "object_id": VIEW}));
    assert_eq!(view["body"]["name"], "acme.stock.items");
}

#[test]
fn a_project_without_a_buk_table_is_not_packed() {
    // the PH-1 form of `forge init` still loads, checks and tests; `forge pack` names
    // what the manifest lacks
    let work = Path::new(env!("CARGO_TARGET_TMPDIR")).join("forge-buk-ph1");
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).expect("work directory");
    ok(&work, &["init", "app"]);
    ok(&work, &["check", "app"]);
    ok(&work, &["test", "app"]);
    let (status, text) = forge(&work, &["pack", "app"]);
    assert_eq!(status, 2, "{text}");
    assert!(
        text.contains("PKG.MANIFEST_INVALID") && text.contains("[buk]"),
        "{text}"
    );
    // a signer that is not the publisher, and a missing key, are usage errors
    ok(
        &work,
        &[
            "new",
            "acme.things",
            "--publisher",
            "did:web:things.example",
        ],
    );
    let packed = json_of(
        &work,
        &["pack", "acme.things", "--out", "things.buk", "--json"],
    );
    assert_eq!(packed["name"], "acme.things");
    std::fs::write(work.join("k"), KEY).expect("key");
    let (status, text) = forge(
        &work,
        &[
            "sign",
            "things.buk",
            "--key",
            "k",
            "--did",
            "did:web:other.example",
        ],
    );
    assert_eq!(status, 2, "{text}");
    assert!(text.contains("PKG.SIGNATURE_INVALID"), "{text}");
    let (status, _) = forge(&work, &["sign", "things.buk"]);
    assert_eq!(status, 2);
    ok(
        &work,
        &[
            "sign",
            "things.buk",
            "--key",
            "k",
            "--did",
            "did:web:things.example#k2",
        ],
    );
    assert_eq!(
        read(&work.join("things.buk"))["signatures"][0]["key_id"],
        "did:web:things.example#k2"
    );
}

// ---- PH-3 step 4 (DEC-120): the installed fixture and the trial of an installation ----

const DESK: &str = "acme.desk";
const LIFECYCLE: &str = "00000000-0000-4000-8000-000000000a01";
const TABLE: &str = "00000000-0000-4000-8000-000000000a02";
const SANDBOX_ONLY: &str = "00000000-0000-4000-8000-000000000a03";
const DRAFT: &str = "00000000-0000-4000-8000-000000000a04";

/// The scaffold of `forge new acme.desk` with what the PH-1 fixture of `forge test` could
/// not hold (findings FG-2, LV-3): a configuration entry, an object of `sheets/`, a seed
/// of a configuration class, a seed for sandbox branches only, and scenarios that read
/// the installation record, a canonical URI, a configuration value and a clock.
fn desk(work: &Path) -> PathBuf {
    let _ = std::fs::remove_dir_all(work);
    std::fs::create_dir_all(work).expect("work directory");
    ok(work, &["new", DESK]);
    let project = work.join(DESK);
    let mut toml = std::fs::read_to_string(project.join("forge.toml")).expect("manifest");
    toml.push_str(
        "\n[[buk.configuration]]\nname = \"limit\"\ntype = \"integer\"\ndescription = \"The largest quantity of an item\"\n",
    );
    std::fs::write(project.join("forge.toml"), toml).expect("manifest");
    std::fs::create_dir_all(project.join("sheets")).expect("sheets");
    std::fs::write(
        project.join("sheets/lifecycle.yaml"),
        format!(
            "objects:\n  - object_id: {LIFECYCLE}\n    class: Lifecycle\n    slug: desk-item\n    body:\n      name: acme.desk.item\n      description: The states of an item\n      states: [open, done]\n      initial: open\n      final: [done]\n      transitions:\n        - {{name: finish, from: [open], to: done}}\n"
        ),
    )
    .expect("sheet");
    let mut seed = std::fs::read_to_string(project.join("seed/sample.yaml")).expect("seed");
    seed.push_str(&format!(
        "  - op: create\n    class: DecisionTable\n    object_id: {TABLE}\n    slug: desk-sizes\n    valid: {{from: \"2026-01-01\"}}\n    branch_kinds: [main, sandbox]\n    body:\n      name: desk-sizes\n      description: The size of an item by its quantity\n      hit_policy: first\n      inputs: [{{name: quantity, type: integer}}]\n      outputs: [{{name: size, type: text}}]\n      rows:\n        - {{when: {{quantity: \"params.quantity >= 10\"}}, then: {{size: large}}}}\n        - {{when: {{quantity: \"-\"}}, then: {{size: small}}}}\n  - op: create\n    class: DeskItem\n    object_id: {SANDBOX_ONLY}\n    slug: trial\n    valid: {{from: \"2026-01-01\"}}\n    branch_kinds: [sandbox]\n    body: {{title: Trial, quantity: 1}}\n"
    ));
    std::fs::write(project.join("seed/sample.yaml"), seed).expect("seed");
    let record = ubos_dvm::buk::record_id(DESK);
    let sample = read_yaml_id(&project.join("seed/sample.yaml"));
    std::fs::write(
        project.join("tests/installed.yaml"),
        format!(
            "tests:\n  - name: installed\n    kind: buk\n    steps:\n      # the installation record gates the classes of the Buk\n      - {{do: read, object: {record}, expect: {{name: {DESK}, status: installed, classes: {{DeskItem: 1}}}}}}\n      # the object of sheets/ is applied, the seed of a configuration class is loaded\n      - {{do: read, object: {LIFECYCLE}, expect: {{name: acme.desk.item, initial: open}}}}\n      - {{do: read, object: {TABLE}, expect: {{name: desk-sizes}}}}\n      # a reference is resolved as the kernel resolves it\n      - {{do: read, object: \"ubos://acme/DeskItem/sample\", expect: {{title: Sample}}}}\n      - {{do: read, object: {sample}, expect: {{title: Sample}}}}\n      # a seed for sandbox branches only is not loaded on main\n      - {{do: read, object: {SANDBOX_ONLY}, error: IAM.NOT_FOUND}}\n  - name: configured\n    kind: buk\n    configuration: {{limit: 5}}\n    steps:\n      - {{do: read, object: {record}, expect: {{configuration: {{limit: 5}}}}}}\n  - name: clocked\n    kind: buk\n    clock: 2026-03-13T09:00:00.000000Z\n    steps:\n      - do: commit\n        label: made\n        as: did:example:desk-1\n        changes:\n          - {{op: create, class: DeskItem, object_id: {DRAFT}, slug: draft, body: {{title: Draft, quantity: 2}}}}\n      - {{do: advance, to: 2026-03-16T09:00:00.000000Z}}\n      - {{do: read, object: {DRAFT}, expect: {{title: Draft}}}}\n"
        ),
    )
    .expect("tests");
    project
}

/// The object identifier of the first seed change of a file.
fn read_yaml_id(path: &Path) -> String {
    let text = std::fs::read_to_string(path).expect("seed");
    let at = text.find("object_id: ").expect("an object") + "object_id: ".len();
    text[at..].lines().next().expect("id").trim().to_string()
}

/// FG-2, LV-3: `forge test` runs a test of `kind: buk` on a VAE in which the packed
/// archive is installed, as an installation does, and the kernel runs the scenario.
#[test]
fn forge_test_runs_a_buk_scenario_on_the_installed_package() {
    let work = Path::new(env!("CARGO_TARGET_TMPDIR")).join("forge-buk-installed");
    let project = desk(&work);
    let check = json_of(&work, &["check", DESK, "--json"]);
    assert_eq!(check["errors"], 0, "{check}");
    assert_eq!(
        check["findings"],
        json!([]),
        "no later_gate warning: {check}"
    );
    let test = json_of(&work, &["test", DESK, "--json"]);
    assert_eq!(test["failed"], 0, "{test}");
    let names: Vec<&str> = test["results"]
        .as_array()
        .expect("results")
        .iter()
        .filter(|r| r["kind"] == "buk")
        .filter_map(|r| r["name"].as_str())
        .collect();
    assert_eq!(
        names,
        ["items", "installed", "configured", "clocked"],
        "{test}"
    );
    // what `forge test` ran is what `forge pack` ships: the clock is part of the scenario
    let packed = json_of(&work, &["pack", DESK, "--out", "desk.buk", "--json"]);
    assert_eq!(packed["name"], DESK);
    let archive = read(&work.join("desk.buk"));
    assert_eq!(
        archive["content"]["scenarios/clocked"]["clock"],
        "2026-03-13T09:00:00.000000Z"
    );
    assert_eq!(
        archive["content"]["scenarios/configured"]["configuration"],
        json!({"limit": 5})
    );
    // a failing step is reported with what it gave
    replace(
        &project.join("tests/installed.yaml"),
        "expect: {title: Draft}",
        "expect: {title: Final}",
    );
    let (status, text) = forge(&work, &["test", DESK, "--json"]);
    assert_eq!(status, 1, "{text}");
    let report: Value = serde_json::from_str(&text).expect("report");
    let failed: Vec<&Value> = report["results"]
        .as_array()
        .expect("results")
        .iter()
        .filter(|r| r["result"] == "fail")
        .collect();
    assert_eq!(failed.len(), 1, "{report}");
    assert_eq!(failed[0]["name"], "clocked");
    assert_eq!(failed[0]["failure"]["step"], 3, "{report}");
    assert_eq!(failed[0]["failure"]["actual"]["title"], "Draft", "{report}");
    assert_eq!(
        failed[0]["failure"]["expected"]["result"],
        json!({"title": "Final"})
    );
    // a test of kind scenario asks for the same fixture: adapter operations on the VAE
    // with the Buk installed, decided as on a Server with `--access policy` (FR-DEV-054):
    // the Buk ships no policy, so the read is made in the role of the administrators
    std::fs::write(
        project.join("tests/operations.yaml"),
        format!(
            "tests:\n  - name: operations\n    kind: scenario\n    fixture: installed\n    steps:\n      - op: buks\n        input: {{branch: main}}\n        expect: {{match: subset, result: {{buks: [{{name: {DESK}, status: installed}}]}}}}\n      - op: read\n        input: {{branch: main, role: admin, object_id: {LIFECYCLE}}}\n        expect: {{match: subset, result: {{body: {{initial: open}}}}}}\n"
        ),
    )
    .expect("tests");
    let report: Value =
        serde_json::from_str(&forge(&work, &["test", DESK, "--json"]).1).expect("report");
    let ops = report["results"]
        .as_array()
        .expect("results")
        .iter()
        .find(|r| r["name"] == "operations")
        .expect("the test");
    assert_eq!(ops["result"], "pass", "{report}");
}

/// FG-7: `forge check` checks the files of `sheets/` and `views/`, and the seed of a
/// Buk, by the trial of an installation; a finding names the source file.
#[test]
fn forge_check_tries_the_installation_of_a_buk() {
    let work = Path::new(env!("CARGO_TARGET_TMPDIR")).join("forge-buk-trial");
    let project = desk(&work);
    ok(&work, &["check", DESK]);
    // a lifecycle whose initial state is not one of its states
    let sheet = project.join("sheets/lifecycle.yaml");
    replace(&sheet, "initial: open", "initial: started");
    let (status, text) = forge(&work, &["check", DESK, "--json"]);
    assert_eq!(status, 1, "{text}");
    let report: Value = serde_json::from_str(&text).expect("report");
    let findings = report["findings"].as_array().expect("findings");
    assert_eq!(findings.len(), 1, "{report}");
    assert_eq!(findings[0]["file"], "sheets/lifecycle.yaml", "{report}");
    assert_eq!(findings[0]["severity"], "error");
    assert_eq!(findings[0]["stage"], "sheets");
    replace(&sheet, "initial: started", "initial: open");
    // a view of a class that does not exist
    std::fs::create_dir_all(project.join("views")).expect("views");
    std::fs::write(
        project.join("views/items.yaml"),
        format!(
            "objects:\n  - object_id: {VIEW}\n    class: Vista\n    slug: items\n    body: {{name: acme.desk.items, description: All items}}\n"
        ),
    )
    .expect("view");
    let (status, text) = forge(&work, &["check", DESK, "--json"]);
    assert_eq!(status, 1, "{text}");
    let report: Value = serde_json::from_str(&text).expect("report");
    assert_eq!(
        report["findings"][0]["file"], "views/items.yaml",
        "{report}"
    );
    assert_eq!(report["findings"][0]["stage"], "views", "{report}");
    replace(
        &project.join("views/items.yaml"),
        "class: Vista",
        "class: View",
    );
    ok(&work, &["check", DESK]);
    // a seed that breaks a rule of its class
    replace(
        &project.join("seed/sample.yaml"),
        "body: {title: Trial, quantity: 1}",
        "body: {title: Trial, quantity: 0}",
    );
    replace(
        &project.join("seed/sample.yaml"),
        "branch_kinds: [sandbox]",
        "branch_kinds: [main]",
    );
    let (status, text) = forge(&work, &["check", DESK, "--json"]);
    assert_eq!(status, 1, "{text}");
    let report: Value = serde_json::from_str(&text).expect("report");
    assert_eq!(
        report["findings"][0]["file"], "seed/sample.yaml",
        "{report}"
    );
    assert_eq!(report["findings"][0]["stage"], "seed", "{report}");
    assert!(
        report["findings"][0]["message"]
            .as_str()
            .is_some_and(|m| m.contains("RULE.VALIDATION_FAILED")),
        "{report}"
    );
}

/// PH-3 step 4 (DEC-120): a scenario of `kind: buk` with a clock runs on a feature branch
/// of its isolated VAE, as a scenario without a clock runs on a sandbox branch of the
/// target. The Buk is installed there without a verification record, so on `main` every
/// port of it would fail with `LOGIC.UNVERIFIED_ASSET`; the branch does not expire while
/// the clock of the scenario moves — by a month, or by more than the lifetime of any
/// branch kind (finding LV-22, DEC-121: `restocked-next-year`).
#[test]
fn a_clocked_buk_scenario_calls_the_ports_of_the_buk() {
    let work = Path::new(env!("CARGO_TARGET_TMPDIR")).join("forge-buk-clocked-port");
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).expect("work directory");
    ok(&work, &["new", DESK]);
    let project = work.join(DESK);
    replace(
        &project.join("forge.toml"),
        "capabilities = []",
        "capabilities = [\"read\", \"commit\"]",
    );
    // a port of the class and the logic behind it
    let mut model = std::fs::read_to_string(project.join("model/desk.yaml")).expect("model");
    model.push_str(
        "    ports:\n      - name: restock\n        description: Add to the quantity of the item\n        kind: command\n        permission: desk.restock\n        impl: acme.desk.logic#restock\n        params:\n          - {name: by, label: By, description: How many more, type: integer, required: true}\n",
    );
    std::fs::write(project.join("model/desk.yaml"), model).expect("model");
    std::fs::create_dir_all(project.join("logic")).expect("logic");
    std::fs::write(
        project.join("logic/desk.yaml"),
        "assets:\n  - name: acme.desk.logic\n    abi: \"1.0\"\n    tier: host\n    profile: standard\n    state: committed\n    capabilities: [read, commit]\n    exports: [restock]\n    source:\n      functions:\n        restock:\n          params: [by]\n          body:\n            - {do: read.get, args: {target: self_id}}\n            - {do: commit.update, args: {target: self_id, set: {quantity: \"this.quantity + params.by\"}}}\n            - {return: \"this.quantity + params.by\"}\n",
    )
    .expect("logic");
    let sample = read_yaml_id(&project.join("seed/sample.yaml"));
    // the same steps with and without a clock; with it the clock moves by more than a
    // month between two calls
    let steps = |advance: &str| {
        format!(
            "      - {{do: call, target: {sample}, port: restock, params: {{by: 2}}, expect: 3}}\n{advance}      - {{do: call, target: {sample}, port: restock, params: {{by: 1}}, expect: 4}}\n      - {{do: read, object: {sample}, expect: {{quantity: 4}}}}\n"
        )
    };
    std::fs::write(
        project.join("tests/ports.yaml"),
        format!(
            "tests:\n  - name: restocked\n    kind: buk\n    steps:\n{}  - name: restocked-later\n    kind: buk\n    clock: 2026-03-13T09:00:00.000000Z\n    steps:\n{}  - name: restocked-next-year\n    kind: buk\n    clock: 2026-01-01T00:00:00.000000Z\n    steps:\n{}",
            steps(""),
            steps("      - {do: advance, to: 2026-04-20T09:00:00.000000Z}\n"),
            steps(
                "      - {do: advance, to: 2026-12-31T23:59:00.000000Z}\n      - {do: advance, to: 2027-09-20T09:00:00.000000Z}\n"
            )
        ),
    )
    .expect("tests");
    let check = json_of(&work, &["check", DESK, "--json"]);
    assert_eq!(check["errors"], 0, "{check}");
    let test = json_of(&work, &["test", DESK, "--json"]);
    assert_eq!(test["failed"], 0, "{test}");
    assert_eq!(test["fixture_findings"], json!([]), "{test}");
    for (name, steps) in [
        ("restocked", 3),
        ("restocked-later", 4),
        ("restocked-next-year", 5),
    ] {
        let r = test["results"]
            .as_array()
            .expect("results")
            .iter()
            .find(|r| r["name"] == name)
            .unwrap_or_else(|| panic!("{name}: {test}"));
        assert_eq!(r["kind"], "buk", "{test}");
        assert_eq!(r["result"], "pass", "{name}: {test}");
        assert_eq!(r["steps"], steps, "{name}: {test}");
    }
    // the verifier runs the shipped scenarios the same way (the archive is not signed, so
    // it is not verified; the check of the scenarios passes)
    ok(&work, &["pack", DESK, "--out", "desk.buk"]);
    let (status, text) = forge(&work, &["verify", "desk.buk", "--at", NOW, "--json"]);
    assert_eq!(status, 1, "{text}");
    let verified: Value = serde_json::from_str(&text).expect("report");
    let scenarios = verified["record"]["checks"]
        .as_array()
        .expect("checks")
        .iter()
        .find(|c| c["name"] == "scenarios")
        .expect("the check of the scenarios");
    assert_eq!(
        scenarios,
        &json!({"name": "scenarios", "result": "pass", "findings": []}),
        "{verified}"
    );
    // a failing call of a port in the clocked scenario is reported with what it gave: the
    // port ran
    let text = std::fs::read_to_string(project.join("tests/ports.yaml")).expect("tests");
    let at = text.rfind("expect: 4}").expect("the last call");
    let mut wrong = text.clone();
    wrong.replace_range(at..at + "expect: 4}".len(), "expect: 5}");
    std::fs::write(project.join("tests/ports.yaml"), wrong).expect("tests");
    let (status, text) = forge(&work, &["test", DESK, "--json"]);
    assert_eq!(status, 1, "{text}");
    let report: Value = serde_json::from_str(&text).expect("report");
    let failed: Vec<&Value> = report["results"]
        .as_array()
        .expect("results")
        .iter()
        .filter(|r| r["result"] == "fail")
        .collect();
    assert_eq!(failed.len(), 1, "{report}");
    assert_eq!(failed[0]["name"], "restocked-next-year", "{report}");
    assert_eq!(failed[0]["failure"]["step"], 4, "{report}");
    assert_eq!(failed[0]["failure"]["actual"], 4, "{report}");
}

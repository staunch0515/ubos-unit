//! `forge` command line: `init`, `check`, `types`, `test` (PH-1 step 7b, DEC-060), `dev`
//! (step 17e, DEC-078), `simulate` (PH-2 step 5c, DEC-103), `new`, `pack`, `sign`, `verify`
//! (PH-2 step 7d, DEC-107) and `conform` (PH-0). Every command takes `--json`; exit
//! status 0 on success, 1 on findings or failures, 2 on usage (DSN-FRG-001).

use ed25519_dalek::{Signer, SigningKey};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use ubos_dvm::{Adapter, canonical};
use ubos_forge::runner::{Outcome, run_vector};

/// Live bytes are counted for the memory limit of the L2 host (DSN-DVM-612, W-2).
#[global_allocator]
static ALLOC: cap::Cap<std::alloc::System> = cap::Cap::new(std::alloc::System, usize::MAX);

/// The BPA release a conformance report states unless `--standard` names another: the
/// version of `standard/release/1.0/manifest.json`, the release the kernel claims.
const STANDARD: &str = "1.0.0";

/// The profiles `forge conform` checks unless `--profiles` names others: the six profiles
/// of BPA 1.0, which the kernel claims (DEC-130).
const PROFILES: [&str; 6] = [
    "Core",
    "Bitemporal",
    "Ledger",
    "Proof",
    "Governance",
    "Protocol",
];

const USAGE: &str = "usage:
  forge init <dir> [--name <name>] [--json]
  forge check [<project dir>] [--json]
  forge types [<project dir>] [--out <dir>] [--sdk <module>] [--json]
  forge test [<project dir>] [--report <json file>] [--junit <xml file>] [--records <dir>] \
[--key <file with 64 hex chars>] [--backend memory|postgres|ubtp] [--database <connection string>] \
[--server <ubos-server>] [--binding ws|http] [--json]
  forge dev [<project dir>] [--database <connection string>] [--listen <host:port>] \
[--server <ubos-server>] [--cors <origin>]... [--test] [--types] [--once] [--json]
  forge simulate --database <connection string> --source <branch> [--target <branch>] \
[--from <date>] [--to <date>] [--port <port>] [--budget <processes>] [--units <units>] [--logic] \
[--change-set <id>] [--run-id <uuid>] [--tenant <uuid> --vae <uuid>] [--authority <name>] \
[--report <json file>] [--json]
  forge new <name> [--dir <dir>] [--publisher <did>] [--json]
  forge pack [<project dir>] [--out <archive file>] [--json]
  forge sign <archive file> --key <file with 64 hex chars> [--did <did or key id>] \
[--out <archive file>] [--publisher <DID document file>] [--json]
  forge verify <archive file> [--previous <archive file>] [--deps <archive file>,...] \
[--publishers <DID documents file>] [--out <record file>] \
[--key <file with 64 hex chars> --did <did or key id>] [--verifier <DID document file>] \
[--l2] [--at <instant>] [--json]
  forge conform --vectors <dir> [--tag <tag>] [--profiles <p1,p2, default \
Core,Bitemporal,Ledger,Proof,Governance,Protocol>] [--parts <part1,part2>] [--report <file>] \
[--key <file with 64 hex chars>] [--standard <version, default 1.0.0>] [--build <hash>] \
[--backend memory|postgres] [--database <connection string>] [--l2] [--verbose]";

fn files(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for e in std::fs::read_dir(dir)? {
        let p = e?.path();
        if p.is_dir() {
            files(&p, out)?;
        } else if p.extension().is_some_and(|x| x == "json") {
            out.push(p);
        }
    }
    Ok(())
}

fn seed(path: Option<&str>) -> Result<[u8; 32], String> {
    let text = match path {
        Some(p) => std::fs::read_to_string(p).map_err(|e| e.to_string())?,
        None => {
            // an ephemeral runner key; its public key is part of the report
            let mut s = [0u8; 32];
            // the random source of the operating system, on every platform
            getrandom::getrandom(&mut s).map_err(|e| e.to_string())?;
            return Ok(s);
        }
    };
    let t = text.trim();
    if t.len() != 64 {
        return Err("key file must hold 64 hex characters".into());
    }
    let mut s = [0u8; 32];
    for (i, b) in s.iter_mut().enumerate() {
        *b = u8::from_str_radix(&t[2 * i..2 * i + 2], 16).map_err(|e| e.to_string())?;
    }
    Ok(s)
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn conform(args: &[String]) -> Result<bool, String> {
    let mut opts: BTreeMap<&str, String> = BTreeMap::new();
    let mut verbose = false;
    let mut l2 = false;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--verbose" => verbose = true,
            "--l2" => l2 = true,
            "--vectors" | "--tag" | "--profiles" | "--parts" | "--report" | "--key"
            | "--standard" | "--build" | "--backend" | "--database" => {
                opts.insert(a.as_str(), it.next().ok_or(USAGE)?.clone());
            }
            _ => return Err(USAGE.into()),
        }
    }
    let dir = opts.get("--vectors").ok_or(USAGE)?;
    let profiles: Vec<String> = opts
        .get("--profiles")
        .map(|p| p.split(',').map(str::to_string).collect())
        .unwrap_or_else(|| PROFILES.map(String::from).to_vec());
    let mut adapter = match opts
        .get("--backend")
        .map(String::as_str)
        .unwrap_or("memory")
    {
        "memory" => Adapter::new(),
        "postgres" => Adapter::postgres(
            opts.get("--database")
                .map(String::as_str)
                .unwrap_or("host=127.0.0.1 user=postgres"),
        ),
        _ => return Err(USAGE.into()),
    }
    .map_err(|e| e.to_string())?;
    ubos_dvm::memory::install_probe(|| ALLOC.allocated());
    if l2 {
        adapter.enable_l2();
    }
    let mut paths = Vec::new();
    files(Path::new(dir), &mut paths).map_err(|e| e.to_string())?;
    paths.sort();
    let superseded = ubos_forge::runner::superseded(Path::new(dir));
    // STD-CONF-006 (BPA 1.0-rc12): the vectors of an optional part are not applicable
    // unless the part is claimed (`--parts`)
    let parts = ubos_forge::runner::optional_parts(Path::new(dir));
    let claimed_parts: Vec<String> = opts
        .get("--parts")
        .map(|p| p.split(',').map(str::to_string).collect())
        .unwrap_or_default();
    let mut results = Vec::new();
    let mut summary: BTreeMap<String, BTreeMap<&str, u64>> = BTreeMap::new();
    let mut failed = 0;
    for p in &paths {
        let v: Value =
            serde_json::from_str(&std::fs::read_to_string(p).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
        let profile = v["profile"].as_str().unwrap_or_default().to_string();
        let outcome = if superseded.contains(v["id"].as_str().unwrap_or_default()) {
            Outcome::NotApplicable("superseded by a later release".into())
        } else if let Some(part) = ubos_forge::runner::part_of(&parts, &v)
            .filter(|p| !claimed_parts.iter().any(|c| c == p))
        {
            Outcome::NotApplicable(format!("optional part {part} not claimed"))
        } else if profiles.contains(&profile) {
            run_vector(&mut adapter, &v, opts.get("--tag").map(String::as_str))
        } else {
            Outcome::NotApplicable("profile not claimed".into())
        };
        let (name, detail) = match &outcome {
            Outcome::Pass => ("pass", String::new()),
            Outcome::Fail(d) => {
                failed += 1;
                ("fail", d.clone())
            }
            Outcome::NotApplicable(d) => ("not_applicable", d.clone()),
        };
        if verbose && name == "fail" {
            eprintln!("FAIL {} {}", v["id"].as_str().unwrap_or("?"), detail);
        }
        *summary.entry(profile).or_default().entry(name).or_default() += 1;
        let mut r = json!({"vector": v["id"], "outcome": name});
        if !detail.is_empty() {
            r["detail"] = Value::String(detail);
        }
        results.push(r);
    }
    let key = SigningKey::from_bytes(&seed(opts.get("--key").map(String::as_str))?);
    let mut report = json!({
        // the release the kernel claims: BPA 1.0 (PH-3 part 7d, DEC-129 item 5)
        "standard_version": opts.get("--standard").cloned().unwrap_or_else(|| STANDARD.into()),
        "implementation": {"name": "ubos-dvm prototype", "vendor": "UBOS", "version": env!("CARGO_PKG_VERSION"),
                           "build_hash": opts.get("--build").cloned().unwrap_or_default(), "backends": [adapter.backend()]},
        "profiles_claimed": profiles,
        "results": results,
        "summary": summary,
        "environment": {"os": std::env::consts::OS, "arch": std::env::consts::ARCH},
    });
    // a claim names the optional parts it covers (STD-CONF-006)
    if !claimed_parts.is_empty() {
        report["parts_claimed"] = json!(claimed_parts);
    }
    let body = canonical(&report).map_err(|e| e.to_string())?;
    let sig = key.sign(body.as_bytes());
    report["signature"] = json!({"alg": "ed25519", "key": hex(key.verifying_key().as_bytes()), "sig": hex(&sig.to_bytes())});
    let text = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
    if let Some(path) = opts.get("--report") {
        std::fs::write(path, text + "\n").map_err(|e| e.to_string())?;
    }
    let mut line = Map::new();
    for (p, counts) in &summary {
        line.insert(p.clone(), json!(counts));
    }
    println!(
        "conformance: {} vectors, {}",
        paths.len(),
        Value::Object(line)
    );
    println!("failures: {failed}");
    Ok(failed == 0)
}

/// Options of a project command: the positional project directory and `--k v` pairs.
fn options(args: &[String]) -> (PathBuf, BTreeMap<String, String>, bool) {
    let mut dir = PathBuf::from(".");
    let mut opts = BTreeMap::new();
    let mut json_out = false;
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a == "--json" {
            json_out = true;
        } else if let Some(k) = a.strip_prefix("--") {
            if let Some(v) = args.get(i + 1) {
                opts.insert(k.to_string(), v.clone());
                i += 1;
            }
        } else {
            dir = PathBuf::from(a);
        }
        i += 1;
    }
    (dir, opts, json_out)
}

fn load(dir: &Path) -> Result<ubos_forge::project::Project, String> {
    ubos_forge::project::Project::load(dir)
}

fn emit(json_out: bool, v: &Value, text: &str) {
    if json_out {
        println!("{}", serde_json::to_string_pretty(v).unwrap_or_default());
    } else {
        println!("{text}");
    }
}

fn init(args: &[String]) -> Result<bool, String> {
    let (dir, opts, json_out) = options(args);
    let name = opts
        .get("name")
        .cloned()
        .or_else(|| dir.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "project".into());
    let written = ubos_forge::project::Project::init(&dir, &name)?;
    emit(
        json_out,
        &json!({"command": "init", "project": name, "dir": dir.display().to_string(), "written": written}),
        &format!(
            "forge init: {} files written to {}",
            written.len(),
            dir.display()
        ),
    );
    Ok(true)
}

fn check(args: &[String]) -> Result<bool, String> {
    let (dir, _, json_out) = options(args);
    let project = load(&dir)?;
    let findings = ubos_forge::check::check(&project);
    let errors = findings.iter().filter(|f| f.severity == "error").count();
    let list: Vec<Value> = findings.iter().map(|f| f.to_json()).collect();
    let mut text = String::new();
    for f in &findings {
        text.push_str(&format!(
            "{}{}: {} [{}] {}\n",
            f.file,
            f.line.map(|l| format!(":{l}")).unwrap_or_default(),
            f.severity,
            f.rule,
            f.message
        ));
    }
    let cls = ubos_forge::check::classification(&project);
    let levels: Vec<String> = cls["by_level"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(l, n)| format!("{l} {n}"))
        .collect();
    text.push_str(&format!(
        "classification: {} fields; {} declared, {} by class default, {} default internal; {}\n",
        cls["fields"],
        cls["declared"],
        cls["class_default"],
        cls["default_internal"],
        levels.join(", ")
    ));
    text.push_str(&format!(
        "forge check: {} classes, {} assets, {} seed changes, {} tests; {} findings, {errors} errors",
        project.classes.len(), project.logic.len(), project.seed.len(), project.tests.len(), findings.len()
    ));
    emit(
        json_out,
        &json!({"command": "check", "project": project.manifest.name, "findings": list, "errors": errors,
            "classification": cls,
            "counts": {"classes": project.classes.len(), "assets": project.logic.len(), "seed": project.seed.len(), "tests": project.tests.len()}}),
        &text,
    );
    Ok(errors == 0)
}

fn types(args: &[String]) -> Result<bool, String> {
    let (dir, opts, json_out) = options(args);
    let project = load(&dir)?;
    let sdk = opts.get("sdk").map(String::as_str).unwrap_or("@ubos/sdk");
    let (ts, rs, header) =
        ubos_forge::types::generate_with(&project, sdk).map_err(|e| e.to_string())?;
    let out = opts
        .get("out")
        .map(PathBuf::from)
        .unwrap_or_else(|| dir.join("generated"));
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    std::fs::write(out.join("types.ts"), ts).map_err(|e| e.to_string())?;
    std::fs::write(out.join("types.rs"), rs).map_err(|e| e.to_string())?;
    let model = ubos_forge::types::model(&project).map_err(|e| e.to_string())?;
    let model_text = serde_json::to_string_pretty(&model).unwrap_or_default() + "\n";
    std::fs::write(out.join("model.json"), model_text).map_err(|e| e.to_string())?;
    emit(
        json_out,
        &json!({"command": "types", "header": header, "files": [out.join("types.ts").display().to_string(),
            out.join("types.rs").display().to_string(), out.join("model.json").display().to_string()]}),
        &format!(
            "forge types: types.ts, types.rs and model.json written to {} (model {})",
            out.display(),
            header["model_hash"]
        ),
    );
    Ok(true)
}

/// `forge dev` (DSN-FRG-501): flags without values (`--test`, `--types`, `--once`,
/// `--json`) and options with one.
fn dev(args: &[String]) -> Result<bool, String> {
    let mut o = ubos_forge::dev::Options {
        dir: PathBuf::from("."),
        server: ubos_forge::dev::default_server(),
        database: std::env::var("UBOS_DEV_DATABASE").ok(),
        listen: "127.0.0.1:7070".into(),
        cors: vec![
            "http://127.0.0.1:7080".into(),
            "http://localhost:7080".into(),
        ],
        test: false,
        types: false,
        once: false,
        json: false,
        poll: std::time::Duration::from_millis(150),
    };
    let mut i = 0;
    while i < args.len() {
        let value = || {
            args.get(i + 1)
                .cloned()
                .ok_or(format!("{} needs a value", args[i]))
        };
        match args[i].as_str() {
            "--test" => o.test = true,
            "--types" => o.types = true,
            "--once" => o.once = true,
            "--json" => o.json = true,
            "--database" => {
                o.database = Some(value()?);
                i += 1;
            }
            "--memory" => o.database = None,
            "--listen" => {
                o.listen = value()?;
                i += 1;
            }
            "--server" => {
                o.server = PathBuf::from(value()?);
                i += 1;
            }
            "--cors" => {
                o.cors.push(value()?);
                i += 1;
            }
            a if a.starts_with("--") => return Err(format!("unknown option {a}\n{USAGE}")),
            a => o.dir = PathBuf::from(a),
        }
        i += 1;
    }
    ubos_forge::dev::run(o).map(|()| true)
}

/// `forge test --backend ubtp` (PH-1 step 18d-2, DEC-082): the scenario tests over UBTP
/// against a `dev`-preset Server on PostgreSQL.
fn test_ubtp(dir: &Path, opts: &BTreeMap<String, String>, json_out: bool) -> Result<bool, String> {
    let project = load(dir)?;
    let binding = match opts.get("binding").map(String::as_str) {
        Some("http") => ubos_sdk::Binding::Http,
        Some("ws") | None => ubos_sdk::Binding::WebSocket,
        Some(other) => return Err(format!("unknown binding {other}")),
    };
    let o = ubos_forge::ubtp_test::Options {
        server: opts
            .get("server")
            .map(PathBuf::from)
            .unwrap_or_else(ubos_forge::dev::default_server),
        database: opts
            .get("database")
            .cloned()
            .ok_or("--database is required with --backend ubtp")?,
        binding,
    };
    let outcome = ubos_forge::ubtp_test::run(&project, &o).map_err(|e| e.to_string())?;
    let report = &outcome.report;
    let mut out = report.to_json(&project);
    let name = if binding == ubos_sdk::Binding::Http {
        "http"
    } else {
        "ws"
    };
    out["backend"] = json!("ubtp");
    out["binding"] = json!(name);
    out["in_process_only"] = json!(
        outcome
            .in_process_only
            .iter()
            .map(|(t, r)| json!({"test": t, "reason": r}))
            .collect::<Vec<_>>()
    );
    if let Some(p) = opts.get("report") {
        std::fs::write(p, serde_json::to_string_pretty(&out).unwrap_or_default())
            .map_err(|e| e.to_string())?;
    }
    let mut text = String::new();
    for r in &report.results {
        let only = outcome.in_process_only.iter().any(|(t, _)| *t == r.name);
        text.push_str(&format!(
            "{} {} ({} ms){}\n",
            if only {
                "proc"
            } else if r.pass {
                "ok  "
            } else {
                "FAIL"
            },
            r.name,
            r.ms,
            r.failure
                .as_ref()
                .map(|f| format!(": {f}"))
                .unwrap_or_default()
        ));
    }
    text.push_str(&format!(
        "forge test: {} of {} tests passed over UBTP ({name}); {} verified in process only",
        out["passed"],
        out["tests"],
        outcome.in_process_only.len()
    ));
    emit(json_out, &out, &text);
    Ok(out["failed"] == json!(0))
}

fn test(args: &[String]) -> Result<bool, String> {
    let (dir, opts, json_out) = options(args);
    if opts.get("backend").map(String::as_str) == Some("ubtp") {
        return test_ubtp(&dir, &opts, json_out);
    }
    let project = load(&dir)?;
    let backend = ubos_forge::check::Backend {
        database: match opts.get("backend").map(String::as_str) {
            Some("postgres") => Some(
                opts.get("database")
                    .cloned()
                    .ok_or("--database is required with --backend postgres")?,
            ),
            Some("memory") | None => None,
            Some(other) => return Err(format!("unknown backend {other}")),
        },
    };
    let report = ubos_forge::test::run(&project, &backend).map_err(|e| e.to_string())?;
    let mut out = report.to_json(&project);
    // verification records of the assets (DSN-FRG-103), signed with the verifier key
    let key = ubos_forge::records::VerifierKey::new(seed(opts.get("key").map(String::as_str))?)
        .map_err(|e| e.to_string())?;
    let mut records = Vec::new();
    for item in &project.logic {
        let name = item
            .value
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("?")
            .to_string();
        let tests_of = |pass: bool| {
            report
                .results
                .iter()
                .filter(|r| r.pass == pass && matches!(r.kind.as_str(), "unit" | "property"))
                .count() as u64
        };
        let coverage = out["coverage"][&name]["fraction"].as_f64().unwrap_or(0.0);
        let rec = ubos_forge::records::record(
            &key,
            &item.value,
            (tests_of(true), tests_of(false)),
            coverage,
            ubos_forge::check::CLOCK,
        )
        .map_err(|e| e.to_string())?;
        if let Some(d) = opts.get("records") {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
            std::fs::write(
                Path::new(d).join(format!("{name}.json")),
                serde_json::to_string_pretty(&rec).unwrap_or_default(),
            )
            .map_err(|e| e.to_string())?;
        }
        records.push(json!({"asset": name, "record_id": rec["record_id"], "result": if rec["checks"].as_array().is_some_and(|c| c.iter().all(|x| x["result"] == json!("pass"))) { "pass" } else { "fail" }}));
    }
    out["verifier"] = json!(key.did);
    out["records"] = json!(records);
    if let Some(p) = opts.get("report") {
        std::fs::write(p, serde_json::to_string_pretty(&out).unwrap_or_default())
            .map_err(|e| e.to_string())?;
    }
    if let Some(p) = opts.get("junit") {
        std::fs::write(p, report.to_junit(&project)).map_err(|e| e.to_string())?;
    }
    let mut text = String::new();
    for r in &report.results {
        text.push_str(&format!(
            "{} {} ({}, {} ms){}\n",
            if r.pass { "ok  " } else { "FAIL" },
            r.name,
            r.kind,
            r.ms,
            r.failure
                .as_ref()
                .map(|f| format!(": {f}"))
                .unwrap_or_default()
        ));
    }
    for f in &report.findings {
        text.push_str(&format!(
            "{}: {} [{}] {}\n",
            f.file, f.severity, f.rule, f.message
        ));
    }
    text.push_str(&format!(
        "forge test: {} of {} tests passed on {}; roots genesis {} seed {}",
        out["passed"],
        out["tests"],
        if backend.database.is_some() {
            "postgres"
        } else {
            "memory"
        },
        report.roots["genesis"],
        report.roots["seed"]
    ));
    out["backend"] = json!(if backend.database.is_some() {
        "postgres"
    } else {
        "memory"
    });
    let ok = out["failed"] == json!(0) && report.findings.is_empty();
    emit(json_out, &out, &text);
    Ok(ok)
}

/// `forge simulate` (DSN-FRG-205): exit status 0 when the selection was covered and no
/// outcome changed, 1 when an outcome changed or the budget ended first, 2 on usage or
/// when the simulation could not run.
fn simulate(args: &[String]) -> Result<bool, String> {
    let mut opts: BTreeMap<&str, String> = BTreeMap::new();
    let (mut json_out, mut logic) = (false, false);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--json" => json_out = true,
            "--logic" => logic = true,
            "--database" | "--source" | "--target" | "--from" | "--to" | "--port" | "--budget"
            | "--units" | "--change-set" | "--run-id" | "--tenant" | "--vae" | "--authority"
            | "--report" => {
                let v = it.next().ok_or(format!("{a} needs a value\n{USAGE}"))?;
                opts.insert(a.as_str(), v.clone());
            }
            _ => return Err(format!("unknown option {a}\n{USAGE}")),
        }
    }
    let get = |k: &str| opts.get(k).cloned();
    let number = |k: &str| -> Result<Option<u64>, String> {
        opts.get(k)
            .map(|v| {
                v.parse::<u64>()
                    .ok()
                    .filter(|n| *n >= 1)
                    .ok_or(format!("{k} is a positive integer"))
            })
            .transpose()
    };
    let database = get("--database").ok_or(format!("--database is required\n{USAGE}"))?;
    let mut spec = ubos_forge::simulate::Spec::new(
        &get("--source").ok_or(format!("--source is required\n{USAGE}"))?,
    );
    if let Some(t) = get("--target") {
        spec.target = t;
    }
    if opts.contains_key("--tenant") != opts.contains_key("--vae") {
        return Err(format!("--tenant and --vae go together\n{USAGE}"));
    }
    spec.from = get("--from");
    spec.to = get("--to");
    spec.port = get("--port");
    spec.processes = number("--budget")?.unwrap_or(ubos_forge::simulate::BUDGET_PROCESSES);
    spec.units = number("--units")?;
    spec.logic = logic;
    spec.change_set = get("--change-set");
    spec.run_id = get("--run-id");
    let mut adapter = ubos_forge::simulate::open(
        &database,
        opts.get("--tenant").map(String::as_str),
        opts.get("--vae").map(String::as_str),
        opts.get("--authority").map(String::as_str),
    )
    .map_err(|e| e.to_string())?;
    let report = ubos_forge::simulate::run(&mut adapter, &spec).map_err(|e| e.to_string())?;
    if let Some(p) = opts.get("--report") {
        std::fs::write(
            p,
            serde_json::to_string_pretty(&report).unwrap_or_default() + "\n",
        )
        .map_err(|e| e.to_string())?;
    }
    emit(json_out, &report, &ubos_forge::simulate::text(&report));
    Ok(ubos_forge::simulate::unchanged(&report))
}

/// `forge new` (IF-FRG-007): the scaffold of a Buk project.
fn new(args: &[String]) -> Result<bool, String> {
    let (name, opts, json_out) = options(args);
    let name = name.to_string_lossy().into_owned();
    if name == "." {
        return Err(format!("forge new needs a name\n{USAGE}"));
    }
    let dir = opts
        .get("dir")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(&name));
    let written =
        ubos_forge::pack::new_project(&dir, &name, opts.get("publisher").map(String::as_str))?;
    emit(
        json_out,
        &json!({"command": "new", "project": name, "dir": dir.display().to_string(), "written": written}),
        &format!(
            "forge new: {} files written to {}",
            written.len(),
            dir.display()
        ),
    );
    Ok(true)
}

/// `forge pack` (IF-FRG-008): the canonical archive of the project; a project with check
/// errors is not packed.
fn pack(args: &[String]) -> Result<bool, String> {
    let (dir, opts, json_out) = options(args);
    let project = load(&dir)?;
    let errors: Vec<Value> = ubos_forge::check::check(&project)
        .iter()
        .filter(|f| f.severity == "error")
        .map(|f| f.to_json())
        .collect();
    if !errors.is_empty() {
        let lines: Vec<String> = errors
            .iter()
            .map(|f| format!("{}: error [{}] {}", f["file"], f["rule"], f["message"]))
            .collect();
        emit(
            json_out,
            &json!({"command": "pack", "project": project.manifest.name, "findings": errors}),
            &format!(
                "{}\nforge pack: {} errors, nothing packed",
                lines.join("\n"),
                errors.len()
            ),
        );
        return Ok(false);
    }
    let archive = ubos_forge::pack::pack(&project).map_err(|e| ubos_forge::pack::explain(&e))?;
    let m = &archive["manifest"];
    let out = opts.get("out").map(PathBuf::from).unwrap_or_else(|| {
        dir.join("dist").join(format!(
            "{}-{}.buk",
            m["name"].as_str().unwrap_or("buk"),
            m["version"].as_str().unwrap_or("0")
        ))
    });
    ubos_forge::pack::write(&out, &archive)?;
    let items = archive["items"].as_array().map_or(0, Vec::len);
    emit(
        json_out,
        &json!({"command": "pack", "name": m["name"], "version": m["version"], "root": archive["root"],
            "items": archive["items"], "archive": out.display().to_string()}),
        &format!(
            "forge pack: {} {} with {items} items written to {}\nroot {}",
            m["name"].as_str().unwrap_or("?"),
            m["version"].as_str().unwrap_or("?"),
            out.display(),
            archive["root"].as_str().unwrap_or("?")
        ),
    );
    Ok(true)
}

/// The archive file of `forge sign` and `forge verify`: the positional argument.
fn archive_arg(path: &Path, command: &str) -> Result<Value, String> {
    if path == Path::new(".") {
        return Err(format!("forge {command} needs an archive file\n{USAGE}"));
    }
    ubos_forge::pack::read(path)
}

fn key_hex(path: &str) -> Result<String, String> {
    Ok(hex(&seed(Some(path))?))
}

/// `forge sign` (IF-FRG-009): the publisher's signature over the root of an archive.
fn sign(args: &[String]) -> Result<bool, String> {
    let (path, opts, json_out) = options(args);
    let archive = archive_arg(&path, "sign")?;
    let key = key_hex(
        opts.get("key")
            .ok_or(format!("--key is required\n{USAGE}"))?,
    )?;
    let (signed, did) = ubos_forge::pack::sign(&archive, &key, opts.get("did").map(String::as_str))
        .map_err(|e| ubos_forge::pack::explain(&e))?;
    let out = opts.get("out").map(PathBuf::from).unwrap_or(path);
    ubos_forge::pack::write(&out, &signed)?;
    if let Some(p) = opts.get("publisher") {
        ubos_forge::pack::write(Path::new(p), &did)?;
    }
    let key_id = did["keys"][0]["key_id"].clone();
    emit(
        json_out,
        &json!({"command": "sign", "root": signed["root"], "key_id": key_id, "publisher": did,
            "signatures": signed["signatures"].as_array().map_or(0, Vec::len),
            "archive": out.display().to_string()}),
        &format!(
            "forge sign: root {} signed by {} (public key {})\nwritten to {}",
            signed["root"].as_str().unwrap_or("?"),
            key_id.as_str().unwrap_or("?"),
            did["keys"][0]["public_key"].as_str().unwrap_or("?"),
            out.display()
        ),
    );
    Ok(true)
}

/// `forge verify` (IF-FRG-010): the ten checks of STD-PKG-050 in a clean in-memory VAE
/// and the signed record; exit status 1 when the archive is not verified.
fn verify(args: &[String]) -> Result<bool, String> {
    use ubos_dvm::host::Clock;
    // `--l2` takes no value: the clean VAE runs `l2` logic (FG-12)
    let l2 = args.iter().any(|a| a == "--l2");
    let args: Vec<String> = args.iter().filter(|a| *a != "--l2").cloned().collect();
    let (path, opts, json_out) = options(&args);
    let archive = archive_arg(&path, "verify")?;
    if opts.contains_key("key") != opts.contains_key("did") {
        return Err(
            "forge verify: --key and --did go together (the key and the DID of the verifier)"
                .into(),
        );
    }
    let file = |k: &str| {
        opts.get(k)
            .map(|p| ubos_forge::pack::read(Path::new(p)))
            .transpose()
    };
    let mut dependencies = Vec::new();
    for p in opts.get("deps").into_iter().flat_map(|d| d.split(',')) {
        dependencies.push(ubos_forge::pack::read(Path::new(p))?);
    }
    let input = ubos_forge::pack::Verify {
        archive,
        previous: file("previous")?,
        dependencies,
        publishers: ubos_forge::pack::publishers(&file("publishers")?.unwrap_or(Value::Null)),
        at: opts
            .get("at")
            .cloned()
            .unwrap_or_else(|| ubos_dvm::host::SystemClock.now()),
        key: opts.get("key").map(|p| key_hex(p)).transpose()?,
        did: opts.get("did").cloned(),
        l2,
    };
    let (record, verifier) =
        ubos_forge::pack::verify(&input).map_err(|e| ubos_forge::pack::explain(&e))?;
    let out = opts
        .get("out")
        .map(PathBuf::from)
        .unwrap_or_else(|| path.with_extension("verification.json"));
    ubos_forge::pack::write(&out, &record)?;
    let ok = ubos_forge::pack::verified(&record);
    let mut json = json!({"command": "verify", "status": record["status"], "record": record,
        "record_file": out.display().to_string()});
    if let Some(v) = verifier {
        // the DID document a VAE trusts with `buk_trust` and the role `verifier`
        if let Some(p) = opts.get("verifier") {
            ubos_forge::pack::write(Path::new(p), &v)?;
        }
        json["verifier"] = v;
    }
    emit(
        json_out,
        &json,
        &format!(
            "{}forge verify: {} {} {} by {}; record {} written to {}",
            ubos_forge::pack::checks_text(&record),
            record["name"].as_str().unwrap_or("?"),
            record["version"].as_str().unwrap_or("?"),
            record["status"].as_str().unwrap_or("?"),
            record["verified_by"].as_str().unwrap_or("?"),
            record["record_id"].as_str().unwrap_or("?"),
            out.display()
        ),
    );
    Ok(ok)
}

/// The stack of the thread the commands run on.
const STACK: usize = 64 << 20;

/// The commands run on a thread with a stack of a stated size, not on the main thread: a
/// static (musl) build reports only the part of the main stack that is mapped so far, and
/// the policy engine refuses to evaluate when it sees too little stack left ("recursion
/// limit reached"), so tests with policies failed in the static binary only.
fn main() -> ExitCode {
    match std::thread::Builder::new()
        .name("forge".into())
        .stack_size(STACK)
        .spawn(run)
        .map(std::thread::JoinHandle::join)
    {
        Ok(Ok(code)) => code,
        Ok(Err(_)) => ExitCode::from(101),
        Err(e) => {
            eprintln!("forge: {e}");
            ExitCode::from(2)
        }
    }
}

fn run() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let project_cmd = |r: Result<bool, String>| match r {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(2)
        }
    };
    match args.first().map(String::as_str) {
        Some("init") => project_cmd(init(&args[1..])),
        Some("check") => project_cmd(check(&args[1..])),
        Some("types") => project_cmd(types(&args[1..])),
        Some("test") => project_cmd(test(&args[1..])),
        Some("dev") => project_cmd(dev(&args[1..])),
        Some("simulate") => project_cmd(simulate(&args[1..])),
        Some("new") => project_cmd(new(&args[1..])),
        Some("pack") => project_cmd(pack(&args[1..])),
        Some("sign") => project_cmd(sign(&args[1..])),
        Some("verify") => project_cmd(verify(&args[1..])),
        Some("conform") => match conform(&args[1..]) {
            Ok(true) => ExitCode::SUCCESS,
            Ok(false) => ExitCode::FAILURE,
            Err(e) => {
                eprintln!("{e}");
                ExitCode::from(2)
            }
        },
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

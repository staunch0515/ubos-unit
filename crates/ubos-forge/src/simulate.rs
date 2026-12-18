//! `forge simulate` (DSN-FRG-205; FR-DEV-041, FR-DEV-042, FR-RULE-071…073; PH-2 step 5c,
//! DEC-103): the simulator.
//!
//! It opens a VAE in a PostgreSQL database with the permissions of the database user,
//! selects the port calls of a window of the target branch, and has the kernel re-run
//! them on sandbox branches with the rules of a source branch (`simulate`, STD-LGS-044)
//! and, with `--logic`, with its logic assets too. External effects are disabled by the
//! kernel: nothing is released to the outbox, and connector and model calls are served
//! from the recorded responses. The report lists every call with its actual and its
//! simulated outcome and, for the calls that changed, the fields the re-run wrote
//! differently with their old and new values (`simulation_diff`, DSN-DVM-761). The run is
//! stored in the VAE as a `SimulationRun` object; the sandbox branches stay as evidence.
//!
//! The command reaches a VAE through its database. A VAE behind a Server is reached
//! through the Forge service of the node (CTR-012), which is not built yet.

use serde_json::{Value, json};
use ubos_dvm::host::{Clock, SystemClock};
use ubos_dvm::{Adapter, BpaError};

/// `simulate.budget.processes` (UBS-SYS-FRG-06): the default budget of processes.
pub const BUDGET_PROCESSES: u64 = 100_000;

/// What to simulate.
#[derive(Debug, Clone)]
pub struct Spec {
    /// The branch with the candidate rules (and logic).
    pub source: String,
    /// The branch whose history is replayed.
    pub target: String,
    /// First day of the window.
    pub from: Option<String>,
    /// The day the window ends before.
    pub to: Option<String>,
    /// Only the calls of this port.
    pub port: Option<String>,
    /// The budget of processes.
    pub processes: u64,
    /// The budget of metered units, if any.
    pub units: Option<u64>,
    /// Whether the logic assets of the source are candidates too (FR-DEV-041).
    pub logic: bool,
    /// The change set the run is linked from (FR-RULE-073).
    pub change_set: Option<String>,
    /// The identifier of the run; generated when absent.
    pub run_id: Option<String>,
}

impl Spec {
    /// A simulation of the whole history of `main` with the rules of `source`.
    pub fn new(source: &str) -> Spec {
        Spec {
            source: source.into(),
            target: "main".into(),
            from: None,
            to: None,
            port: None,
            processes: BUDGET_PROCESSES,
            units: None,
            logic: false,
            change_set: None,
            run_id: None,
        }
    }
}

/// A UUIDv7 from the system clock and the randomness of the operating system.
pub fn run_id() -> Result<String, String> {
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_millis() as u64;
    let mut r = [0u8; 11];
    let mut f = std::fs::File::open("/dev/urandom").map_err(|e| e.to_string())?;
    std::io::Read::read_exact(&mut f, &mut r).map_err(|e| e.to_string())?;
    let hex = |b: &[u8]| b.iter().map(|x| format!("{x:02x}")).collect::<String>();
    let t = format!("{:012x}", ms & 0xffff_ffff_ffff);
    Ok(format!(
        "{}-{}-7{}-{:x}{}-{}",
        &t[..8],
        &t[8..12],
        &hex(&r[..2])[1..],
        8 | (r[2] & 3),
        &hex(&r[3..5])[1..],
        hex(&r[5..11]),
    ))
}

/// Open an existing VAE of a PostgreSQL database with the clock of the system. Without a
/// scope it is the default VAE of the database (the one `forge test --backend postgres`
/// and the conformance runner use).
pub fn open(
    database: &str,
    tenant: Option<&str>,
    vae: Option<&str>,
    authority: Option<&str>,
) -> Result<Adapter, BpaError> {
    let (t, v) = ubos_dvm::store::DEFAULT_SCOPE;
    let mut a = Adapter::postgres_existing(
        database,
        tenant.unwrap_or(t),
        vae.unwrap_or(v),
        authority.unwrap_or("acme"),
    )?;
    a.engine_mut().now = SystemClock.now();
    Ok(a)
}

/// The fields two bodies differ in, as `{field, actual, simulated}`.
fn fields(actual: &Value, simulated: &Value) -> Vec<Value> {
    let mut names: Vec<&String> = actual
        .as_object()
        .into_iter()
        .chain(simulated.as_object())
        .flat_map(|m| m.keys())
        .collect();
    names.sort();
    names.dedup();
    names
        .into_iter()
        .filter(|k| actual.get(k.as_str()) != simulated.get(k.as_str()))
        .map(|k| json!({"field": k, "actual": actual.get(k.as_str()), "simulated": simulated.get(k.as_str())}))
        .collect()
}

/// Run a simulation on an open VAE and report it: `{command, run_id, process_id, source,
/// target, window, budget, coverage, changed, external_effects, results: [{process_id,
/// date, actual, simulated, changed, branch, rerun, differences?: [{object_id, class,
/// field, actual, simulated}], entries?: {actual, simulated}}]}`.
pub fn run(adapter: &mut Adapter, spec: &Spec) -> Result<Value, BpaError> {
    let id = match &spec.run_id {
        Some(id) => id.clone(),
        None => run_id().map_err(|e| BpaError::new("NOD.STORAGE_UNAVAILABLE", e))?,
    };
    let mut input = json!({"source": spec.source, "target": spec.target, "run_id": id,
        "budget": {"processes": spec.processes}});
    if let Some(u) = spec.units {
        input["budget"]["units"] = json!(u);
    }
    for (k, v) in [
        ("from", &spec.from),
        ("to", &spec.to),
        ("change_set", &spec.change_set),
    ] {
        if let Some(v) = v {
            input[k] = json!(v);
        }
    }
    if let Some(p) = &spec.port {
        input["select"] = json!({"port": p});
    }
    if spec.logic {
        input["candidates"] = json!(["Logic"]);
    }
    let mut report = adapter.execute("simulate", &input)?;
    let diff = adapter.execute(
        "simulation_diff",
        &json!({"branch": spec.target, "run_id": id}),
    )?;
    for item in report["results"].as_array_mut().into_iter().flatten() {
        let Some(d) = diff["processes"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|d| d["process_id"] == item["process_id"])
        else {
            continue;
        };
        let mut differences = Vec::new();
        for o in d["objects"].as_array().into_iter().flatten() {
            for mut f in fields(&o["actual"], &o["simulated"]) {
                f["object_id"] = o["object_id"].clone();
                f["class"] = o["class"].clone();
                differences.push(f);
            }
        }
        item["differences"] = Value::Array(differences);
        if let Some(e) = d.get("entries") {
            item["entries"] = e.clone();
        }
    }
    report["command"] = json!("simulate");
    // FR-DEV-042: the kernel releases no effect and calls no connector in a simulation
    report["external_effects"] = json!("disabled");
    Ok(report)
}

/// True when the simulation covered its selection and no outcome changed.
pub fn unchanged(report: &Value) -> bool {
    report["changed"] == json!(0) && report["coverage"]["complete"] == json!(true)
}

fn outcome(o: &Value) -> String {
    match o["outcome"].as_str() {
        Some("committed") => "committed".into(),
        _ => match o["error"].as_str() {
            Some(code) => format!("failed {code}"),
            None => "failed".into(),
        },
    }
}

/// The report as text: one line per call, the differences of the changed calls, the
/// coverage and, when the budget ended before the selection, the advice to narrow the
/// window (FR-RULE-072).
pub fn text(report: &Value) -> String {
    let mut out = String::new();
    for r in report["results"].as_array().into_iter().flatten() {
        out.push_str(&format!(
            "{} {} {}: {} -> {}\n",
            if r["changed"] == json!(true) {
                "CHANGED"
            } else {
                "same   "
            },
            r["date"].as_str().unwrap_or("?"),
            r["process_id"].as_str().unwrap_or("?"),
            outcome(&r["actual"]),
            outcome(&r["simulated"]),
        ));
        for d in r["differences"].as_array().into_iter().flatten() {
            out.push_str(&format!(
                "        {} {}.{}: {} -> {}\n",
                d["class"].as_str().unwrap_or("?"),
                d["object_id"].as_str().unwrap_or("?"),
                d["field"].as_str().unwrap_or("?"),
                d["actual"],
                d["simulated"],
            ));
        }
        if r.get("entries").is_some() {
            out.push_str(&format!(
                "        entries: {} appended -> {} appended\n",
                r["entries"]["actual"].as_array().map_or(0, Vec::len),
                r["entries"]["simulated"].as_array().map_or(0, Vec::len),
            ));
        }
    }
    let c = &report["coverage"];
    out.push_str(&format!(
        "forge simulate: run {}: {} of {} calls simulated{}, {} changed; external effects disabled",
        report["run_id"].as_str().unwrap_or("?"),
        c["processes"],
        c["selected"],
        match (c["from"].as_str(), c["to"].as_str()) {
            (Some(f), Some(t)) => format!(" ({f} to {t})"),
            _ => String::new(),
        },
        report["changed"],
    ));
    if c["complete"] != json!(true) {
        out.push_str(
            "\nthe budget ended before the selection: narrow the window (--from, --to, --port) or raise --budget",
        );
    }
    out
}

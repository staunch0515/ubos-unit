//! The metrics catalogue of the node and its Prometheus exposition (PH-3 step 6, DEC-124;
//! NR-OBS-002, FR-OPS-043, DSN-NOD-617).
//!
//! [`CATALOGUE`] is the single list of what a node exports: [`render`] writes exactly its
//! metrics, `ubos-server metrics-catalogue` prints it, and the document
//! `crates/ubos-node/packaging/monitoring/metrics-catalogue.md` is checked against both
//! (`crates/ubos-node/ops/monitoring_check.py`). No label carries business data: the
//! values of `span` are operation names (`ubtp.mutate`, `dvm.commit`, `job.delivery`), of
//! `check` the names of the self-checks, of `state` the states of a job.

use serde_json::{Value, json};
use std::fmt::Write as _;
use std::sync::OnceLock;

/// A metric of the catalogue.
#[derive(Debug, Clone, Copy)]
pub struct Metric {
    /// The exported name.
    pub name: &'static str,
    /// `counter` or `gauge`.
    pub kind: &'static str,
    /// The unit of the value (`1` for a count or a flag).
    pub unit: &'static str,
    /// The label names.
    pub labels: &'static [&'static str],
    /// What the value means.
    pub help: &'static str,
}

const fn m(
    name: &'static str,
    kind: &'static str,
    unit: &'static str,
    labels: &'static [&'static str],
    help: &'static str,
) -> Metric {
    Metric {
        name,
        kind,
        unit,
        labels,
        help,
    }
}

/// Every metric a node exports.
pub const CATALOGUE: &[Metric] = &[
    m(
        "ubos_build_info",
        "gauge",
        "1",
        &["version", "preset", "access"],
        "Always 1; the labels carry the version of the Server, its preset and where grants come from",
    ),
    m(
        "ubos_process_start_time_seconds",
        "gauge",
        "seconds",
        &[],
        "Unix time at which the process started",
    ),
    m(
        "ubos_ready",
        "gauge",
        "1",
        &[],
        "1 when the node is ready (database and keys answer), 0 otherwise",
    ),
    m(
        "ubos_read_only",
        "gauge",
        "1",
        &[],
        "1 while the node is in read-only mode (the database refuses writes)",
    ),
    m(
        "ubos_effects_paused",
        "gauge",
        "1",
        &[],
        "1 while the release of effects is paused",
    ),
    m(
        "ubos_requests_total",
        "counter",
        "1",
        &["span"],
        "Requests and operations finished, by span name: ubtp.<message type> and rest.<message type> at the edge, dvm.<operation> in the kernel, job.<kind> for jobs (rate)",
    ),
    m(
        "ubos_request_errors_total",
        "counter",
        "1",
        &["span"],
        "Requests and operations that ended with an error, by span name (errors)",
    ),
    m(
        "ubos_request_duration_seconds_total",
        "counter",
        "seconds",
        &["span"],
        "Summed duration of the requests and operations, by span name (duration: divide its rate by the rate of ubos_requests_total)",
    ),
    m("ubos_sessions", "gauge", "1", &[], "Open UBTP sessions"),
    m(
        "ubos_vaes_open",
        "gauge",
        "1",
        &[],
        "VAEs the node has open",
    ),
    m(
        "ubos_jobs",
        "gauge",
        "1",
        &["state"],
        "Jobs in the queue of the database by state: queued, running, done, failed, poison",
    ),
    m(
        "ubos_outbox_unreleased",
        "gauge",
        "1",
        &[],
        "Effects committed and not yet released from the outbox",
    ),
    m(
        "ubos_release_failures",
        "gauge",
        "1",
        &[],
        "Consecutive failed rounds of the outbox releaser (0 when it works)",
    ),
    m(
        "ubos_database_size_bytes",
        "gauge",
        "bytes",
        &[],
        "Size of the node's database",
    ),
    m(
        "ubos_database_connections",
        "gauge",
        "1",
        &[],
        "Connections to the node's database",
    ),
    m(
        "ubos_database_connections_max",
        "gauge",
        "1",
        &[],
        "The connection limit of the database server (max_connections)",
    ),
    m(
        "ubos_disk_free_bytes",
        "gauge",
        "bytes",
        &["path"],
        "Free space of the file system of the working directory (.) and of backup.dir",
    ),
    m(
        "ubos_selfcheck_status",
        "gauge",
        "1",
        &["check"],
        "Result of the last run of a self-check: 0 ok, 1 warning, 2 error (clock, certificate, keys, disk, backup age, wal archive, dvm verifier, isolation, telemetry export)",
    ),
    m(
        "ubos_backup_base_age_seconds",
        "gauge",
        "seconds",
        &[],
        "Age of the newest base backup; absent until the first one exists",
    ),
    m(
        "ubos_backup_wal_age_seconds",
        "gauge",
        "seconds",
        &[],
        "Age of the newest archived WAL segment; absent until the first one exists",
    ),
    m(
        "ubos_tls_certificate_not_after_seconds",
        "gauge",
        "seconds",
        &[],
        "Unix time at which the certificate of the endpoint expires; absent without a certificate",
    ),
    m(
        "ubos_isolation_defects_total",
        "counter",
        "1",
        &[],
        "Tenant-isolation defects detected by the storage guard (must stay 0)",
    ),
    m(
        "ubos_telemetry_spans_dropped_total",
        "counter",
        "1",
        &[],
        "Spans dropped because the export queue was full",
    ),
    m(
        "ubos_telemetry_export_errors_total",
        "counter",
        "1",
        &[],
        "Failed exports to the OTLP collector",
    ),
];

/// The catalogue as JSON (`ubos-server metrics-catalogue`).
pub fn catalogue() -> Value {
    Value::Array(
        CATALOGUE
            .iter()
            .map(|c| json!({"name": c.name, "type": c.kind, "unit": c.unit, "labels": c.labels, "help": c.help}))
            .collect(),
    )
}

static STARTED: OnceLock<f64> = OnceLock::new();

fn started() -> f64 {
    *STARTED.get_or_init(|| {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or_default()
    })
}

/// Note the start of the process (called when the node starts to serve).
pub fn mark_started() {
    started();
}

fn label(v: &str) -> String {
    v.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
}

/// A sample: the metric, its label values and the value.
type Sample = (&'static str, Vec<(&'static str, String)>, f64);

/// The exposition of a snapshot of the node ([`crate::server::Server::metrics_text`]):
/// every metric of the catalogue with its `# HELP` and `# TYPE` lines, in catalogue order.
/// A metric without a sample at the moment (no backup yet, no certificate, no database)
/// keeps its two comment lines, so that a scrape always names the whole catalogue.
pub fn render(s: &Value) -> String {
    let n = |v: &Value| v.as_f64().unwrap_or(0.0);
    let flag = |v: &Value| {
        if v.as_bool().unwrap_or(false) || v.as_i64().unwrap_or(0) > 0 {
            1.0
        } else {
            0.0
        }
    };
    let mut samples: Vec<Sample> = Vec::new();
    samples.push((
        "ubos_build_info",
        vec![
            ("version", crate::VERSION.to_string()),
            ("preset", s["preset"].as_str().unwrap_or("").to_string()),
            ("access", s["access"].as_str().unwrap_or("").to_string()),
        ],
        1.0,
    ));
    samples.push(("ubos_process_start_time_seconds", vec![], started().floor()));
    samples.push(("ubos_ready", vec![], flag(&s["ready"])));
    let g = &s["gauges"];
    samples.push(("ubos_read_only", vec![], flag(&g["read_only"])));
    samples.push(("ubos_effects_paused", vec![], flag(&g["effects_paused"])));
    for (span, v) in s["spans"].as_object().into_iter().flatten() {
        samples.push((
            "ubos_requests_total",
            vec![("span", span.clone())],
            n(&v["count"]),
        ));
        samples.push((
            "ubos_request_errors_total",
            vec![("span", span.clone())],
            n(&v["errors"]),
        ));
        samples.push((
            "ubos_request_duration_seconds_total",
            vec![("span", span.clone())],
            n(&v["total_us"]) / 1e6,
        ));
    }
    samples.push(("ubos_sessions", vec![], n(&g["sessions"])));
    samples.push(("ubos_vaes_open", vec![], n(&g["vaes_open"])));
    let st = &s["storage"];
    if st.is_object() {
        for state in ["queued", "running", "done", "failed", "poison"] {
            samples.push((
                "ubos_jobs",
                vec![("state", state.to_string())],
                n(&st["jobs"][state]),
            ));
        }
        samples.push((
            "ubos_outbox_unreleased",
            vec![],
            n(&st["outbox_unreleased"]),
        ));
        samples.push(("ubos_database_size_bytes", vec![], n(&st["database_bytes"])));
        samples.push(("ubos_database_connections", vec![], n(&st["connections"])));
        samples.push((
            "ubos_database_connections_max",
            vec![],
            n(&st["max_connections"]),
        ));
    }
    samples.push(("ubos_release_failures", vec![], n(&g["release_failures"])));
    for (path, mb) in s["disk_free_mb"].as_object().into_iter().flatten() {
        samples.push((
            "ubos_disk_free_bytes",
            vec![("path", path.clone())],
            n(mb) * 1048576.0,
        ));
    }
    // the worst result per check name (the disk check runs per path)
    let mut checks: std::collections::BTreeMap<String, f64> = Default::default();
    for c in s["selfchecks"].as_array().into_iter().flatten() {
        let v = match c["status"].as_str() {
            Some("ok") => 0.0,
            Some("warning") => 1.0,
            _ => 2.0,
        };
        let e = checks
            .entry(c["check"].as_str().unwrap_or("").to_string())
            .or_insert(0.0);
        *e = e.max(v);
    }
    for (name, v) in checks {
        samples.push(("ubos_selfcheck_status", vec![("check", name)], v));
    }
    if let Some(a) = s["backup"]["base_age_secs"].as_f64() {
        samples.push(("ubos_backup_base_age_seconds", vec![], a));
    }
    if let Some(a) = s["backup"]["wal_age_secs"].as_f64() {
        samples.push(("ubos_backup_wal_age_seconds", vec![], a));
    }
    if let Some(t) = s["certificate_not_after"].as_f64() {
        samples.push(("ubos_tls_certificate_not_after_seconds", vec![], t));
    }
    samples.push((
        "ubos_isolation_defects_total",
        vec![],
        n(&g["isolation_defects"]),
    ));
    samples.push((
        "ubos_telemetry_spans_dropped_total",
        vec![],
        n(&g["spans_dropped"]),
    ));
    samples.push((
        "ubos_telemetry_export_errors_total",
        vec![],
        n(&s["export_errors"]),
    ));
    let mut out = String::new();
    for c in CATALOGUE {
        let _ = writeln!(out, "# HELP {} {}", c.name, c.help);
        let _ = writeln!(out, "# TYPE {} {}", c.name, c.kind);
        for (name, labels, value) in samples.iter().filter(|x| x.0 == c.name) {
            let l = if labels.is_empty() {
                String::new()
            } else {
                format!(
                    "{{{}}}",
                    labels
                        .iter()
                        .map(|(k, v)| format!("{k}=\"{}\"", label(v)))
                        .collect::<Vec<_>>()
                        .join(",")
                )
            };
            let _ = writeln!(out, "{name}{l} {value}");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sample_is_a_metric_of_the_catalogue_with_its_labels() {
        let snapshot = json!({"preset": "production", "access": "policy", "ready": true,
            "gauges": {"sessions": 2, "vaes_open": 1, "isolation_defects": 0, "spans_dropped": 0,
                "release_failures": 0, "read_only": 0, "effects_paused": 0},
            "spans": {"ubtp.mutate": {"count": 3, "total_us": 4500, "errors": 1}},
            "export_errors": 0,
            "selfchecks": [{"check": "disk", "status": "ok"}, {"check": "disk", "status": "warning"},
                {"check": "back\"up", "status": "error"}],
            "certificate_not_after": 1_900_000_000, "backup": {"base_age_secs": 60, "wal_age_secs": 5},
            "disk_free_mb": {".": 10},
            "storage": {"jobs": {"queued": 4}, "outbox_unreleased": 1, "database_bytes": 1000,
                "connections": 3, "max_connections": 100}});
        let text = render(&snapshot);
        let mut seen = std::collections::BTreeSet::new();
        for line in text.lines().filter(|l| !l.starts_with('#')) {
            let name = line.split(['{', ' ']).next().unwrap_or_default();
            let def = CATALOGUE
                .iter()
                .find(|c| c.name == name)
                .unwrap_or_else(|| panic!("{name} is not in the catalogue"));
            for part in line
                .split_once('{')
                .and_then(|x| x.1.split_once('}'))
                .map(|x| x.0)
                .into_iter()
                .flat_map(|l| l.split("\","))
            {
                let key = part.split('=').next().unwrap_or_default();
                assert!(def.labels.contains(&key), "{name} has no label {key}");
            }
            seen.insert(name.to_string());
        }
        // with a database, a backup and a certificate every metric has a sample
        assert_eq!(seen.len(), CATALOGUE.len());
        for c in CATALOGUE {
            assert!(text.contains(&format!("# TYPE {} {}\n", c.name, c.kind)));
            assert!(matches!(c.kind, "counter" | "gauge"));
            assert_eq!(
                c.kind == "counter",
                c.name.ends_with("_total"),
                "{}",
                c.name
            );
        }
        assert!(text.contains("ubos_requests_total{span=\"ubtp.mutate\"} 3\n"));
        assert!(
            text.contains("ubos_request_duration_seconds_total{span=\"ubtp.mutate\"} 0.0045\n")
        );
        // the worst result of a check that runs twice, and an escaped label value
        assert!(text.contains("ubos_selfcheck_status{check=\"disk\"} 1\n"));
        assert!(text.contains("ubos_selfcheck_status{check=\"back\\\"up\"} 2\n"));
        assert!(text.contains("ubos_jobs{state=\"queued\"} 4\n"));
        assert!(text.contains("ubos_jobs{state=\"poison\"} 0\n"));
    }

    #[test]
    fn a_node_without_database_backup_or_certificate_still_names_the_whole_catalogue() {
        let text = render(&json!({"preset": "dev", "access": "open", "ready": true, "gauges": {}}));
        for c in CATALOGUE {
            assert!(text.contains(&format!("# HELP {} ", c.name)), "{}", c.name);
        }
        assert!(!text.contains("\nubos_backup_base_age_seconds "));
        assert!(!text.contains("\nubos_jobs{"));
    }
}

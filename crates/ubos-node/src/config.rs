//! Node configuration (PH-1 step 16a, DEC-077; DSN-NOD-603…-605; FR-OPS-091…-093;
//! NR-OPER-003).
//!
//! The configuration of a node is a versioned TOML document (`ubos.toml`) checked against
//! [`SCHEMA`]: every key has a type, a range and whether it is reloadable. A document
//! with an unknown key, a wrong type, a value out of range or an inline secret is rejected
//! as a whole, with every error named, and the running configuration stays (FR-OPS-091).
//! Secrets are references only: `env:NAME`, `file:/path` or `kms:<provider>/<key>`
//! (DSN-NOD-605). An applied version is recorded with its hash, author and diff
//! (FR-OPS-093); reloadable keys take effect at once, the others at the next start
//! (DSN-NOD-604).
//!
//! ```toml
//! version = 1
//! [server]
//! listen = "0.0.0.0:8080"
//! preset = "server"
//! [database]
//! url = "env:UBOS_DATABASE_URL"
//! [limits]
//! requests_per_second = 50
//! ```
//!
//! **The `production` preset (PH-3 step 6, DEC-124; FR-OPS-014, DSN-NOD-607).** A
//! deployment in use: the document must name a database, the root key, the backup target
//! and the certificate and key of the endpoint (`tls.certificate`, `tls.key`); it accepts
//! no `dev` fixture and no open access; the metrics listener and a plain-HTTP telemetry
//! collector stay on the loopback interface, and browser origins are `https://`.
//! [`production_findings`] adds what the files themselves show (a secret file others can
//! read, the development root key, a fault-injection variable in the environment). A node
//! in this preset does not start with an insecure configuration.

use serde_json::{Map, Value, json};
use ubos_dvm::types::{BpaError, content_id};

/// The type of a configuration key.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    /// Text, at most 1,024 characters.
    Text,
    /// One of the listed values.
    Choice(&'static [&'static str]),
    /// An integer in `[min, max]`.
    Int(i64, i64),
    /// A number in `[min, max]`.
    Float(f64, f64),
    /// A socket address `host:port`.
    Address,
    /// An `http://` or `https://` URL.
    Url,
    /// An absolute path.
    Path,
    /// A secret: a reference only.
    Secret,
    /// A PostgreSQL connection string: a reference, or inline without a password.
    Database,
    /// A tenant slug or a VAE authority (`[a-z0-9-]`, 1…63).
    Name,
    /// A list of web origins `http[s]://host[:port]` (at most 64).
    Origins,
    /// A list of tenant slugs (at most 1,024; each as [`Kind::Name`]).
    Names,
}

/// A key of the schema.
#[derive(Debug, Clone, Copy)]
pub struct Key {
    /// `section.key`.
    pub path: &'static str,
    /// Its type and range.
    pub kind: Kind,
    /// The default (JSON text), or `None` when the key is optional without one.
    pub default: Option<&'static str>,
    /// Whether it takes effect without a restart.
    pub reloadable: bool,
    /// What it sets.
    pub description: &'static str,
}

const fn key(
    path: &'static str,
    kind: Kind,
    default: Option<&'static str>,
    reloadable: bool,
    description: &'static str,
) -> Key {
    Key {
        path,
        kind,
        default,
        reloadable,
        description,
    }
}

/// The log levels.
pub const LEVELS: &[&str] = &["error", "warn", "info", "debug", "trace"];

/// The schema of `ubos.toml` (schema version 1; 32 keys).
pub const SCHEMA: &[Key] = &[
    key(
        "server.listen",
        Kind::Address,
        Some("\"127.0.0.1:8080\""),
        false,
        "the address the Server listens on",
    ),
    key(
        "server.preset",
        Kind::Choice(&["dev", "server", "production"]),
        Some("\"server\""),
        false,
        "the edition preset (DSN-NOD-004): dev, server, or production — a deployment in use, which needs TLS, a database, the root key and backups and accepts no dev fixture (FR-OPS-014)",
    ),
    key(
        "server.access",
        Kind::Choice(&["open", "policy"]),
        None,
        false,
        "where grants come from: policy (computed from the policy set for every request; a principal without a grant is allowed nothing; the server preset) or open (the default of the dev preset, refused by the server preset)",
    ),
    key(
        "server.tenant",
        Kind::Name,
        Some("\"acme\""),
        false,
        "the default tenant",
    ),
    key(
        "server.tenants",
        Kind::Names,
        Some("[]"),
        false,
        "the tenants this node serves: it opens, works (events, timers, jobs, schedules) and answers for these tenants only; empty: every tenant of the database (PH-3 step 6b)",
    ),
    key(
        "server.vae",
        Kind::Name,
        Some("\"acme\""),
        false,
        "the default VAE authority",
    ),
    key(
        "database.url",
        Kind::Database,
        None,
        false,
        "the PostgreSQL connection string (memory store when absent)",
    ),
    key(
        "keys.root_kek",
        Kind::Secret,
        None,
        false,
        "the root key-encryption key (64 hex digits), as a reference",
    ),
    key(
        "log.level",
        Kind::Choice(LEVELS),
        Some("\"info\""),
        true,
        "the log level",
    ),
    key(
        "telemetry.export",
        Kind::Choice(&["none", "stderr", "otlp"]),
        Some("\"none\""),
        true,
        "where telemetry goes",
    ),
    key(
        "telemetry.otlp_endpoint",
        Kind::Url,
        None,
        true,
        "the OTLP/HTTP endpoint",
    ),
    key(
        "telemetry.sample_ratio",
        Kind::Float(0.0, 1.0),
        Some("1.0"),
        true,
        "the share of traces kept",
    ),
    key(
        "limits.requests_per_second",
        Kind::Int(0, 100_000),
        Some("0"),
        true,
        "requests per principal per second (0: no limit)",
    ),
    key(
        "txn.pending_change_expiry_days",
        Kind::Int(1, 365),
        Some("30"),
        true,
        "the expiry of a pending change whose requirements name none, in days (DSN-DVM-552)",
    ),
    key(
        "limits.burst",
        Kind::Int(1, 100_000),
        Some("20"),
        true,
        "the burst of the request limit",
    ),
    key(
        "backup.dir",
        Kind::Path,
        None,
        true,
        "the backup directory (a separate failure domain)",
    ),
    key(
        "backup.key",
        Kind::Secret,
        None,
        true,
        "the backup key (64 hex digits), as a reference",
    ),
    key(
        "backup.retention_days",
        Kind::Int(1, 365),
        Some("35"),
        true,
        "the point-in-time window in days",
    ),
    key(
        "files.max_upload_mb",
        Kind::Int(1, 1_048_576),
        Some("1024"),
        true,
        "the largest file an upload may declare, in MiB (FR-FILE-012)",
    ),
    key(
        "files.download_link_seconds",
        Kind::Int(30, 3600),
        Some("300"),
        true,
        "the lifetime of a download link (DSN-NOD-327)",
    ),
    key(
        "backup.restore_point_minutes",
        Kind::Int(0, 1440),
        Some("10"),
        true,
        "the interval of named restore points with recorded heads (0: none)",
    ),
    key(
        "server.cors_origins",
        Kind::Origins,
        Some("[]"),
        true,
        "the web origins whose browsers may call the node (CORS); none by default",
    ),
    key(
        "server.web_root",
        Kind::Path,
        None,
        true,
        "the directory of the built web client, served at /app (PH-3 step 5; DSN-WSP-001); none by default",
    ),
    key(
        "server.public_url",
        Kind::Url,
        None,
        false,
        "the URL people reach the Server at (https://host[:port]); the invitation link of bootstrap starts with it",
    ),
    key(
        "tls.certificate",
        Kind::Path,
        None,
        false,
        "the PEM certificate chain of the endpoint; with tls.key the Server serves TLS 1.3 only (NR-SEC-004); read again on SIGHUP",
    ),
    key(
        "tls.key",
        Kind::Path,
        None,
        false,
        "the PEM private key of tls.certificate (PKCS#8, PKCS#1 or SEC1), readable by the service user only",
    ),
    key(
        "telemetry.metrics_listen",
        Kind::Address,
        None,
        false,
        "the address of the metrics listener (Prometheus text format at /metrics, plain HTTP); none by default; a loopback address in the production preset",
    ),
    key(
        "server.tls_certificate",
        Kind::Path,
        None,
        true,
        "a PEM certificate whose expiry the self-checks watch",
    ),
    key(
        "selfcheck.interval_secs",
        Kind::Int(5, 3600),
        Some("60"),
        true,
        "the interval of the self-checks",
    ),
    key(
        "selfcheck.disk_min_free_mb",
        Kind::Int(0, 10_000_000),
        Some("1024"),
        true,
        "the free disk space below which the self-checks warn",
    ),
    key(
        "bootstrap.admin_username",
        Kind::Text,
        Some("\"admin\""),
        false,
        "the first administrator's username",
    ),
    // dev preset fixtures for scenarios over UBTP (PH-1 step 18d, DEC-082)
    key(
        "dev.test_clock",
        Kind::Text,
        None,
        false,
        "dev preset only: the instant the node clock starts at (bootstrap and serve)",
    ),
    key(
        "dev.connectors",
        Kind::Text,
        None,
        false,
        "dev preset only: connectors with fixed responses, JSON {name: {operation | *: response}}",
    ),
];

/// The schema version of this build.
pub const SCHEMA_VERSION: i64 = 1;

fn invalid(errors: Vec<Value>) -> BpaError {
    let first = errors
        .first()
        .and_then(|e| e["message"].as_str())
        .unwrap_or("invalid configuration")
        .to_string();
    BpaError::with_details(
        "MODEL.INVALID_VALUE",
        json!({"reason": "configuration_invalid", "errors": errors, "message": first}),
    )
}

/// Whether a text is a secret reference (`env:NAME`, `file:/path`, `kms:<provider>/<key>`).
pub fn is_reference(v: &str) -> bool {
    if let Some(n) = v.strip_prefix("env:") {
        return !n.is_empty()
            && n.chars()
                .next()
                .is_some_and(|c| c.is_ascii_uppercase() || c == '_')
            && n.chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
    }
    if let Some(p) = v.strip_prefix("file:") {
        return p.starts_with('/') && p.len() > 1 && !p.contains(char::is_whitespace);
    }
    if let Some(k) = v.strip_prefix("kms:") {
        return k.split_once('/').is_some_and(|(prov, rest)| {
            !prov.is_empty()
                && prov
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
                && !rest.is_empty()
                && !rest.contains(char::is_whitespace)
        });
    }
    false
}

/// Whether an inline connection string carries a password.
fn has_password(url: &str) -> bool {
    let l = url.to_ascii_lowercase();
    if l.contains("password=") {
        return true;
    }
    // postgres://user:password@host
    if let Some(rest) = l.split_once("://").map(|x| x.1) {
        let auth = rest.split(['@', '/']).next().unwrap_or_default();
        return rest.contains('@') && auth.contains(':');
    }
    false
}

fn check_value(k: &Key, v: &Value) -> Result<(), String> {
    let text = || v.as_str().ok_or_else(|| "a text value".to_string());
    match k.kind {
        Kind::Text => {
            let t = text()?;
            if t.is_empty() || t.chars().count() > 1024 {
                return Err("1 to 1,024 characters".into());
            }
        }
        Kind::Choice(list) => {
            let t = text()?;
            if !list.contains(&t) {
                return Err(format!("one of {}", list.join(", ")));
            }
        }
        Kind::Int(lo, hi) => {
            let n = v.as_i64().ok_or("an integer")?;
            if n < lo || n > hi {
                return Err(format!("an integer from {lo} to {hi}"));
            }
        }
        Kind::Float(lo, hi) => {
            let n = v.as_f64().ok_or("a number")?;
            if !(lo..=hi).contains(&n) {
                return Err(format!("a number from {lo} to {hi}"));
            }
        }
        Kind::Address => {
            let t = text()?;
            if t.parse::<std::net::SocketAddr>().is_err() {
                return Err("an address host:port (an IP address and a port)".into());
            }
        }
        Kind::Url => {
            let t = text()?;
            let ok = (t.starts_with("http://") || t.starts_with("https://"))
                && t.len() > 8
                && !t.contains(char::is_whitespace);
            if !ok {
                return Err("an http:// or https:// URL".into());
            }
        }
        Kind::Path => {
            let t = text()?;
            if !t.starts_with('/') || t.contains('\0') || t.len() > 4096 {
                return Err("an absolute path".into());
            }
        }
        Kind::Secret => {
            let t = text()?;
            if !is_reference(t) {
                return Err(
                    "an inline secret: write a reference (env:NAME, file:/path or kms:provider/key)"
                        .into(),
                );
            }
        }
        Kind::Database => {
            let t = text()?;
            if is_reference(t) {
                return Ok(());
            }
            if ["env:", "file:", "kms:"].iter().any(|p| t.starts_with(p)) {
                return Err(
                    "a well-formed reference (env:NAME, file:/path or kms:provider/key)".into(),
                );
            }
            if has_password(t) {
                return Err("an inline database password: write a reference (env:NAME, file:/path or kms:provider/key)".into());
            }
            if t.is_empty() || t.len() > 4096 {
                return Err("a connection string".into());
            }
        }
        Kind::Origins => {
            let list = v.as_array().ok_or("a list of origins")?;
            if list.len() > 64 {
                return Err("at most 64 origins".into());
            }
            for o in list {
                let t = o.as_str().unwrap_or_default();
                let rest = t
                    .strip_prefix("https://")
                    .or_else(|| t.strip_prefix("http://"))
                    .unwrap_or_default();
                if rest.is_empty() || rest.contains(['/', '?', '#', ' ']) || t.len() > 255 {
                    return Err("origins http[s]://host[:port] without a path".into());
                }
            }
        }
        Kind::Name => {
            if !is_name(text()?) {
                return Err("a name of 1 to 63 characters a-z, 0-9 and -".into());
            }
        }
        Kind::Names => {
            let list = v.as_array().ok_or("a list of tenant slugs")?;
            if list.len() > 1024 {
                return Err("at most 1024 tenants".into());
            }
            if !list.iter().all(|x| x.as_str().is_some_and(is_name)) {
                return Err("tenant slugs of 1 to 63 characters a-z, 0-9 and -".into());
            }
        }
    }
    Ok(())
}

/// A tenant slug or a VAE authority.
fn is_name(t: &str) -> bool {
    !t.is_empty()
        && t.len() <= 63
        && t.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !t.starts_with('-')
}

/// A validated configuration: every key of [`SCHEMA`] with its value (defaults filled in)
/// and the hash of the document as written.
#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    values: Map<String, Value>,
    hash: String,
    text: String,
}

fn toml_to_json(v: toml::Value) -> Value {
    match v {
        toml::Value::String(s) => json!(s),
        toml::Value::Integer(i) => json!(i),
        toml::Value::Float(f) => json!(f),
        toml::Value::Boolean(b) => json!(b),
        toml::Value::Datetime(d) => json!(d.to_string()),
        toml::Value::Array(a) => Value::Array(a.into_iter().map(toml_to_json).collect()),
        toml::Value::Table(t) => {
            Value::Object(t.into_iter().map(|(k, v)| (k, toml_to_json(v))).collect())
        }
    }
}

impl Config {
    /// Parse and validate a document; every error is named (`MODEL.INVALID_VALUE` with
    /// `details.errors`).
    pub fn parse(text: &str) -> Result<Config, BpaError> {
        let doc: toml::Value = text.parse().map_err(|e: toml::de::Error| {
            invalid(vec![
                json!({"key": null, "message": format!("not TOML: {}", e.message())}),
            ])
        })?;
        let doc = toml_to_json(doc);
        let mut errors = Vec::new();
        let mut values = Map::new();
        let Some(top) = doc.as_object() else {
            return Err(invalid(vec![json!({"key": null, "message": "a table"})]));
        };
        match top.get("version") {
            Some(v) if v.as_i64() == Some(SCHEMA_VERSION) => {}
            Some(v) => errors.push(json!({"key": "version", "message": format!("schema version {SCHEMA_VERSION} (found {v})")})),
            None => errors.push(json!({"key": "version", "message": format!("version = {SCHEMA_VERSION} is required")})),
        }
        for (section, body) in top {
            if section == "version" {
                continue;
            }
            let Some(tbl) = body.as_object() else {
                errors.push(json!({"key": section, "message": "a section ([name])"}));
                continue;
            };
            for (k, v) in tbl {
                let path = format!("{section}.{k}");
                match SCHEMA.iter().find(|x| x.path == path) {
                    None => errors.push(json!({"key": path, "message": "an unknown key"})),
                    Some(def) => match check_value(def, v) {
                        Ok(()) => {
                            values.insert(path, v.clone());
                        }
                        Err(m) => {
                            // "is an inline secret …" or "expects <type>"
                            let m = if m.starts_with("an inline") {
                                format!("is {m}")
                            } else {
                                format!("expects {m}")
                            };
                            errors.push(json!({"key": path, "message": m}))
                        }
                    },
                }
            }
        }
        // keys that need one another
        let get = |k: &str| values.get(k).and_then(Value::as_str);
        if get("telemetry.export") == Some("otlp")
            && !values.contains_key("telemetry.otlp_endpoint")
        {
            errors.push(json!({"key": "telemetry.otlp_endpoint", "message": "required when telemetry.export is otlp"}));
        }
        if values.contains_key("backup.dir") != values.contains_key("backup.key") {
            errors.push(
                json!({"key": "backup.key", "message": "backup.dir and backup.key go together"}),
            );
        }
        if get("server.preset") != Some("dev") {
            for k in ["dev.test_clock", "dev.connectors"] {
                if values.contains_key(k) {
                    errors.push(json!({"key": k, "message": "a dev preset fixture; refused by the server preset"}));
                }
            }
        }
        if get("server.preset") != Some("dev") && get("server.access") == Some("open") {
            errors.push(json!({"key": "server.access", "message": "open access is a dev preset setting; the server preset computes grants from the policy set"}));
        }
        if let Some(t) = get("dev.test_clock")
            && ubos_dvm::types::time::parse_instant(t).is_err()
        {
            errors.push(json!({"key": "dev.test_clock", "message": "a canonical instant"}));
        }
        if let Some(t) = get("dev.connectors")
            && !serde_json::from_str::<Value>(t).is_ok_and(|v| v.is_object())
        {
            errors.push(json!({"key": "dev.connectors", "message": "a JSON object {name: {operation: response}}"}));
        }
        if !matches!(get("server.preset"), Some("dev" | "production"))
            && values.contains_key("database.url")
            && !values.contains_key("keys.root_kek")
        {
            errors.push(json!({"key": "keys.root_kek", "message": "required with a database in the server preset"}));
        }
        if values.contains_key("tls.certificate") != values.contains_key("tls.key") {
            errors.push(
                json!({"key": "tls.key", "message": "tls.certificate and tls.key go together"}),
            );
        }
        if get("server.preset") == Some("production") {
            production_rules(&values, &mut errors);
        }
        if !errors.is_empty() {
            return Err(invalid(errors));
        }
        for k in SCHEMA {
            if let (false, Some(d)) = (values.contains_key(k.path), k.default) {
                values.insert(
                    k.path.to_string(),
                    serde_json::from_str(d).unwrap_or(Value::Null),
                );
            }
        }
        let hash = content_id("ubos.chunk.v1", &json!({"config": text}))?;
        Ok(Config {
            values,
            hash,
            text: text.to_string(),
        })
    }

    /// The defaults (no file).
    pub fn defaults() -> Config {
        Config::parse("version = 1\n[server]\npreset = \"dev\"\n").unwrap_or_else(|_| Config {
            values: Map::new(),
            hash: String::new(),
            text: String::new(),
        })
    }

    /// A value.
    pub fn get(&self, path: &str) -> Option<&Value> {
        self.values.get(path).filter(|v| !v.is_null())
    }
    /// A text value.
    pub fn text(&self, path: &str) -> Option<&str> {
        self.get(path).and_then(Value::as_str)
    }
    /// An integer value.
    pub fn int(&self, path: &str) -> i64 {
        self.get(path).and_then(Value::as_i64).unwrap_or(0)
    }
    /// A number value.
    pub fn float(&self, path: &str) -> f64 {
        self.get(path).and_then(Value::as_f64).unwrap_or(0.0)
    }
    /// The content hash of the document.
    pub fn hash(&self) -> &str {
        &self.hash
    }
    /// The document as written.
    pub fn document(&self) -> &str {
        &self.text
    }
    /// Every key with its value (references, never secrets).
    pub fn values(&self) -> Value {
        Value::Object(self.values.clone())
    }

    /// The keys that differ from `old`: `[{key, from, to, reloadable}]`.
    pub fn diff(&self, old: &Config) -> Vec<Value> {
        SCHEMA
            .iter()
            .filter(|k| self.values.get(k.path) != old.values.get(k.path))
            .map(|k| {
                json!({"key": k.path, "from": old.values.get(k.path).cloned().unwrap_or(Value::Null),
                    "to": self.values.get(k.path).cloned().unwrap_or(Value::Null), "reloadable": k.reloadable})
            })
            .collect()
    }

    /// The running configuration after a reload to `new`: the reloadable keys from `new`,
    /// the others kept (they take effect at the next start).
    pub fn reloaded(&self, new: &Config) -> Config {
        let mut values = self.values.clone();
        for k in SCHEMA.iter().filter(|k| k.reloadable) {
            match new.values.get(k.path) {
                Some(v) => values.insert(k.path.to_string(), v.clone()),
                None => values.remove(k.path),
            };
        }
        Config {
            values,
            hash: new.hash.clone(),
            text: new.text.clone(),
        }
    }
}

/// Whether an address `host:port` or the host of a URL is a loopback address.
fn is_loopback(host: &str) -> bool {
    let h = host.trim_start_matches('[').trim_end_matches(']');
    h == "localhost"
        || h.parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback())
}

/// The host of an `http[s]://host[:port][/path]` URL.
fn url_host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |x| x.1);
    let auth = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if let Some(v6) = auth.strip_prefix('[') {
        return v6.split(']').next().unwrap_or_default();
    }
    auth.rsplit_once(':').map_or(auth, |x| x.0)
}

/// What the `production` preset requires of the document itself (FR-OPS-014,
/// DSN-NOD-607): every missing or insecure setting is an error of its key.
fn production_rules(values: &Map<String, Value>, errors: &mut Vec<Value>) {
    let get = |k: &str| values.get(k).and_then(Value::as_str);
    let mut need = |k: &str, why: &str| {
        if !values.contains_key(k) {
            errors.push(
                json!({"key": k, "message": format!("required in the production preset: {why}")}),
            );
        }
    };
    need(
        "database.url",
        "a deployment in use keeps its data in PostgreSQL",
    );
    need("keys.root_kek", "the root key wraps the tenant keys");
    need(
        "tls.certificate",
        "external traffic uses TLS 1.3 (NR-SEC-004)",
    );
    need("tls.key", "external traffic uses TLS 1.3 (NR-SEC-004)");
    need(
        "backup.dir",
        "an upgrade and a restore need backups (FR-OPS-034)",
    );
    need(
        "backup.key",
        "an upgrade and a restore need backups (FR-OPS-034)",
    );
    if let Some(u) = get("server.public_url")
        && !u.starts_with("https://")
    {
        errors.push(json!({"key": "server.public_url", "message": "an https:// URL in the production preset"}));
    }
    for o in values
        .get("server.cors_origins")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        if !o.as_str().unwrap_or_default().starts_with("https://") {
            errors.push(json!({"key": "server.cors_origins", "message": "https:// origins only in the production preset"}));
            break;
        }
    }
    if let Some(a) = get("telemetry.metrics_listen")
        && !a
            .parse::<std::net::SocketAddr>()
            .is_ok_and(|a| a.ip().is_loopback())
    {
        errors.push(json!({"key": "telemetry.metrics_listen", "message": "a loopback address in the production preset: the metrics listener speaks plain HTTP"}));
    }
    if let Some(u) = get("telemetry.otlp_endpoint")
        && u.starts_with("http://")
        && !is_loopback(url_host(u))
    {
        errors.push(json!({"key": "telemetry.otlp_endpoint", "message": "a collector on the loopback interface in the production preset: the export speaks plain HTTP"}));
    }
}

/// The environment variables that inject faults or development credentials; a node in the
/// `production` preset refuses to run with one of them set.
pub const DEV_ENVIRONMENT: &[&str] = &[
    "UBOS_FAULT_AFTER_STEP",
    "UBOS_FAULT_BUK_SIGNATURE",
    "UBOS_ADMIN",
];

/// What the files and the environment of a `production` configuration show beyond the
/// document (DSN-NOD-607): the certificate and key load and fit TLS 1.3, no secret file is
/// readable by other users, the root key is not the development key and differs from the
/// backup key, and no fault-injection or development variable is set. Empty for another
/// preset and for a configuration a deployment may run with. `ubos-server check-config`
/// reports these too.
pub fn production_findings(cfg: &Config) -> Vec<String> {
    let mut out = Vec::new();
    if cfg.text("server.preset") != Some("production") {
        return out;
    }
    if let (Some(c), Some(k)) = (cfg.text("tls.certificate"), cfg.text("tls.key")) {
        if let Err(e) = crate::tls::load(std::path::Path::new(c), std::path::Path::new(k)) {
            out.push(format!("tls: {}", e.message));
        }
        if let Some(m) = others_can_read(k) {
            out.push(format!("tls.key: {m}"));
        }
    }
    for k in SCHEMA
        .iter()
        .filter(|k| matches!(k.kind, Kind::Secret | Kind::Database))
    {
        let Some(v) = cfg.text(k.path) else { continue };
        if let Some(p) = v.strip_prefix("file:")
            && let Some(m) = others_can_read(p)
        {
            out.push(format!("{}: {m}", k.path));
        }
        if let Err(e) = resolve(v) {
            out.push(format!("{}: {}", k.path, e.message));
        }
    }
    if let Some(root) = cfg.text("keys.root_kek").and_then(|r| resolve(r).ok()) {
        let root = root.trim().to_ascii_lowercase();
        let dev: String = b"ubos-development-root-kek-000000"
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        if root == dev {
            out.push("keys.root_kek: the development root key".into());
        } else if root.len() != 64 || !root.chars().all(|c| c.is_ascii_hexdigit()) {
            out.push("keys.root_kek: 64 hexadecimal digits".into());
        }
    }
    if let Err(e) = crate::backup::Target::of(cfg) {
        out.push(format!("backup.key: {}", e.message));
    }
    for name in DEV_ENVIRONMENT {
        if std::env::var_os(name).is_some() {
            out.push(format!(
                "the environment variable {name} is set: a development or fault-injection switch"
            ));
        }
    }
    let mut seen = std::collections::BTreeSet::new();
    out.retain(|f| seen.insert(f.clone()));
    out
}

/// A finding when a file is readable or writable by users other than its owner and group.
#[cfg(unix)]
fn others_can_read(path: &str) -> Option<String> {
    use std::os::unix::fs::PermissionsExt;
    let mode = std::fs::metadata(path).ok()?.permissions().mode();
    (mode & 0o007 != 0).then(|| {
        format!(
            "{path} is accessible to every user (mode {:o}): chmod o-rwx",
            mode & 0o777
        )
    })
}

#[cfg(not(unix))]
fn others_can_read(_path: &str) -> Option<String> {
    None
}

/// The secret values the configuration refers to, resolved where they resolve: the
/// diagnostic bundle is checked against them (DSN-NOD-615). A connection string yields its
/// password too.
pub fn secret_values(cfg: &Config) -> Vec<String> {
    let mut out = Vec::new();
    for k in SCHEMA
        .iter()
        .filter(|k| matches!(k.kind, Kind::Secret | Kind::Database))
    {
        let Some(v) = cfg.text(k.path) else { continue };
        let Ok(v) = resolve(v) else { continue };
        if k.kind == Kind::Database {
            out.extend(password_of(&v));
        }
        out.push(v);
    }
    out.retain(|s| s.len() >= 6);
    out
}

/// The password of a connection string (`password=…` or `scheme://user:password@host`).
fn password_of(url: &str) -> Option<String> {
    for part in url.split_whitespace() {
        if let Some(p) = part.strip_prefix("password=") {
            return Some(p.trim_matches('\'').to_string());
        }
    }
    let rest = url.split_once("://")?.1;
    let (auth, _) = rest.split_once('@')?;
    auth.split_once(':').map(|(_, p)| p.to_string())
}

/// Resolve a secret reference: `env:NAME` from the environment, `file:/path` from the
/// file (trimmed). `kms:` references need the KMS integration (PH-2).
pub fn resolve(reference: &str) -> Result<String, BpaError> {
    if let Some(n) = reference.strip_prefix("env:") {
        return std::env::var(n).map_err(|_| {
            BpaError::new(
                "IAM.KEY_UNAVAILABLE",
                format!("the environment variable {n} is not set"),
            )
        });
    }
    if let Some(p) = reference.strip_prefix("file:") {
        return std::fs::read_to_string(p)
            .map(|t| t.trim().to_string())
            .map_err(|e| BpaError::new("IAM.KEY_UNAVAILABLE", format!("{p}: {e}")));
    }
    if reference.starts_with("kms:") {
        return Err(BpaError::new(
            "IAM.KEY_UNAVAILABLE",
            "kms: references need the KMS integration (PH-2); use env: or file:",
        ));
    }
    Ok(reference.to_string())
}

/// A secret-free description of the schema (operators and the diagnostic bundle).
pub fn schema() -> Value {
    Value::Array(
        SCHEMA
            .iter()
            .map(|k| {
                json!({"key": k.path, "type": format!("{:?}", k.kind), "default": k.default.and_then(|d| serde_json::from_str::<Value>(d).ok()),
                    "reloadable": k.reloadable, "description": k.description})
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn production(extra: &str, drop: &[&str]) -> String {
        let mut lines = vec![
            ("", "version = 1"),
            ("", "[server]"),
            ("server.preset", "preset = \"production\""),
            ("server.listen", "listen = \"0.0.0.0:8443\""),
            ("", "[database]"),
            ("database.url", "url = \"file:/etc/ubos/database.url\""),
            ("", "[keys]"),
            ("keys.root_kek", "root_kek = \"file:/etc/ubos/root.key\""),
            ("", "[tls]"),
            (
                "tls.certificate",
                "certificate = \"/etc/ubos/tls/fullchain.pem\"",
            ),
            ("tls.key", "key = \"/etc/ubos/tls/privkey.pem\""),
            ("", "[backup]"),
            ("backup.dir", "dir = \"/var/backups/ubos\""),
            ("backup.key", "key = \"file:/etc/ubos/backup.key\""),
        ];
        lines.retain(|(k, _)| !drop.contains(k));
        lines.iter().map(|(_, l)| *l).collect::<Vec<_>>().join("\n") + "\n" + extra
    }

    fn keys_of(e: &BpaError) -> Vec<String> {
        e.details
            .as_ref()
            .and_then(|d| d["errors"].as_array())
            .into_iter()
            .flatten()
            .filter_map(|x| x["key"].as_str().map(str::to_string))
            .collect()
    }

    #[test]
    fn a_complete_production_configuration_is_accepted() {
        let c = Config::parse(&production("", &[])).expect("valid");
        assert_eq!(c.text("server.preset"), Some("production"));
        assert_eq!(c.text("tls.key"), Some("/etc/ubos/tls/privkey.pem"));
        // a metrics listener and a collector on the loopback interface, https origins
        Config::parse(&production(
            "[telemetry]\nmetrics_listen = \"127.0.0.1:9464\"\nexport = \"otlp\"\notlp_endpoint = \"http://localhost:4318\"\n",
            &[],
        ))
        .expect("loopback telemetry");
    }

    #[test]
    fn the_production_preset_requires_tls_database_keys_and_backups() {
        for (drop, named) in [
            (
                vec!["tls.certificate", "tls.key"],
                vec!["tls.certificate", "tls.key"],
            ),
            (vec!["database.url"], vec!["database.url"]),
            (vec!["keys.root_kek"], vec!["keys.root_kek"]),
            (
                vec!["backup.dir", "backup.key"],
                vec!["backup.dir", "backup.key"],
            ),
        ] {
            let e = Config::parse(&production("", &drop)).expect_err("incomplete");
            assert_eq!(e.code, "MODEL.INVALID_VALUE");
            let keys = keys_of(&e);
            for n in named {
                assert!(keys.iter().any(|k| k == n), "{n} is named in {keys:?}");
            }
        }
        // one of the two TLS files alone is refused in every preset
        let e = Config::parse(
            "version = 1\n[server]\npreset = \"server\"\n[tls]\ncertificate = \"/c.pem\"\n",
        )
        .expect_err("half");
        assert_eq!(keys_of(&e), ["tls.key"]);
    }

    #[test]
    fn the_production_preset_accepts_no_dev_fixture_and_no_open_access() {
        // FR-OPS-014 acceptance 3
        let e = Config::parse(&production(
            "[dev]\ntest_clock = \"2027-01-01T00:00:00.000000Z\"\nconnectors = \"{}\"\n",
            &[],
        ))
        .expect_err("fixtures");
        let keys = keys_of(&e);
        assert!(keys.contains(&"dev.test_clock".to_string()), "{keys:?}");
        assert!(keys.contains(&"dev.connectors".to_string()), "{keys:?}");
        let open = production("", &[]).replace(
            "preset = \"production\"",
            "preset = \"production\"\naccess = \"open\"",
        );
        assert_eq!(
            keys_of(&Config::parse(&open).expect_err("open")),
            ["server.access"]
        );
        // the preset itself is one of the three names
        let e = Config::parse("version = 1\n[server]\npreset = \"prod\"\n").expect_err("name");
        assert_eq!(keys_of(&e), ["server.preset"]);
    }

    #[test]
    fn plain_http_stays_on_the_loopback_interface_in_production() {
        for (extra, key) in [
            (
                "[telemetry]\nmetrics_listen = \"0.0.0.0:9464\"\n",
                "telemetry.metrics_listen",
            ),
            (
                "[telemetry]\nexport = \"otlp\"\notlp_endpoint = \"http://collector.example:4318\"\n",
                "telemetry.otlp_endpoint",
            ),
        ] {
            let e = Config::parse(&production(extra, &[])).expect_err(key);
            assert_eq!(keys_of(&e), [key]);
        }
        let cors = production("", &[]).replace(
            "listen = \"0.0.0.0:8443\"",
            "listen = \"0.0.0.0:8443\"\ncors_origins = [\"http://app.example\"]\npublic_url = \"http://ubos.example\"",
        );
        let keys = keys_of(&Config::parse(&cors).expect_err("http origins"));
        assert_eq!(keys, ["server.public_url", "server.cors_origins"]);
        // the same settings are accepted by the server preset
        Config::parse(
            "version = 1\n[server]\npreset = \"server\"\ncors_origins = [\"http://app.example\"]\n[telemetry]\nmetrics_listen = \"0.0.0.0:9464\"\n",
        )
        .expect("server preset");
    }

    #[cfg(unix)]
    #[test]
    fn the_files_of_a_production_configuration_are_checked() {
        use std::os::unix::fs::PermissionsExt;
        let d = std::env::temp_dir().join(format!("ubos-config-prod-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("dir");
        let fx = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tls");
        let put = |name: &str, text: &str, mode: u32| {
            let p = d.join(name);
            std::fs::write(&p, text).expect("write");
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(mode)).expect("mode");
            p.display().to_string()
        };
        let read = |n: &str| std::fs::read_to_string(fx.join(n)).expect("fixture");
        let crt = put("tls.crt", &read("test.crt"), 0o644);
        let key = put("tls.key", &read("test.key"), 0o640);
        let root = put("root.key", &"ab".repeat(32), 0o640);
        let backup = put("backup.key", &"cd".repeat(32), 0o640);
        let url = put(
            "database.url",
            "host=127.0.0.1 user=ubos dbname=ubos password=x",
            0o640,
        );
        let doc = |crt: &str, key: &str, root: &str, backup: &str| {
            format!(
                "version = 1\n[server]\npreset = \"production\"\n[database]\nurl = \"file:{url}\"\n[keys]\nroot_kek = \"file:{root}\"\n[tls]\ncertificate = \"{crt}\"\nkey = \"{key}\"\n[backup]\ndir = \"{}\"\nkey = \"file:{backup}\"\n",
                d.display()
            )
        };
        let good = Config::parse(&doc(&crt, &key, &root, &backup)).expect("document");
        assert_eq!(production_findings(&good), Vec::<String>::new());
        // another preset has no findings, whatever its files
        assert!(production_findings(&Config::defaults()).is_empty());
        // a private key every user can read
        let open_key = put("open.key", &read("test.key"), 0o644);
        let f = production_findings(
            &Config::parse(&doc(&crt, &open_key, &root, &backup)).expect("doc"),
        );
        assert!(
            f.len() == 1 && f[0].starts_with("tls.key: ") && f[0].contains("mode 644"),
            "{f:?}"
        );
        // a key that does not belong to the certificate
        let other = put("other.key", &read("other.key"), 0o600);
        let f =
            production_findings(&Config::parse(&doc(&crt, &other, &root, &backup)).expect("doc"));
        assert!(f.len() == 1 && f[0].starts_with("tls: "), "{f:?}");
        // the development root key, and a root key every user can read
        let dev: String = b"ubos-development-root-kek-000000"
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let dev_root = put("dev.key", &dev, 0o644);
        let f =
            production_findings(&Config::parse(&doc(&crt, &key, &dev_root, &backup)).expect("doc"));
        assert!(
            f.iter()
                .any(|x| x == "keys.root_kek: the development root key"),
            "{f:?}"
        );
        assert!(
            f.iter()
                .any(|x| x.starts_with("keys.root_kek: ") && x.contains("chmod")),
            "{f:?}"
        );
        // the backup key equal to the root key, and a secret file that is missing
        let f = production_findings(&Config::parse(&doc(&crt, &key, &root, &root)).expect("doc"));
        assert!(
            f.iter()
                .any(|x| x.starts_with("backup.key: ") && x.contains("differ")),
            "{f:?}"
        );
        let missing = d.join("none.key").display().to_string();
        let f =
            production_findings(&Config::parse(&doc(&crt, &key, &missing, &backup)).expect("doc"));
        assert!(f.iter().any(|x| x.starts_with("keys.root_kek: ")), "{f:?}");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn hosts_of_urls_and_loopback_addresses() {
        assert_eq!(url_host("http://localhost:4318/v1"), "localhost");
        assert_eq!(url_host("http://[::1]:4318"), "::1");
        assert_eq!(url_host("https://collector.example"), "collector.example");
        assert!(is_loopback("127.0.0.1") && is_loopback("::1") && is_loopback("localhost"));
        assert!(!is_loopback("10.0.0.1") && !is_loopback("collector.example"));
    }
}

//! The `production` preset (PH-3 step 6, DEC-124; FR-OPS-014, NR-SEC-004, DSN-NOD-607,
//! -608, -617, -635): a Server over a memory VAE served with TLS as the preset serves it,
//! and the `ubos-server` binary started with configurations it must refuse.

use serde_json::{Value, json};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;
use tokio_rustls::rustls;
use tokio_rustls::rustls::pki_types::CertificateDer;
use tokio_rustls::rustls::pki_types::pem::PemObject;
use ubos_node::identity::Identity;
use ubos_node::server::{Preset, Server, VaeHandle, memory_vae};

const PW: &str = "Correct-horse-battery-1";

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/tls")
        .join(name)
}

struct Node {
    addr: String,
    admin: String,
    guest: String,
    _rt: tokio::runtime::Runtime,
}

/// A Server over a memory VAE, served with TLS as the given preset.
fn node(preset: Preset) -> Node {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("runtime");
    let id = Arc::new(Identity::memory("acme", "acme").expect("identity"));
    id.bootstrap_admin("admin", PW).expect("administrator");
    let admin = id
        .sign_in("admin", PW, None, "test", None)
        .expect("sign-in")
        .token;
    // a principal without a role: no policy grants it anything
    let p = id
        .create_principal("human", "Guest", None, None)
        .expect("principal");
    id.set_password("guest", p["did"].as_str().expect("did"), PW)
        .expect("password");
    let guest = id
        .sign_in("guest", PW, None, "test", None)
        .expect("sign-in")
        .token;
    let handle = VaeHandle::spawn(|| memory_vae(None)).expect("VAE");
    let server = Server::single(handle, id, preset, "acme", "acme");
    let listener = rt
        .block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))
        .expect("listener");
    let addr = listener.local_addr().expect("address").to_string();
    let tls = ubos_node::tls::Live::open(&fixture("test.crt"), &fixture("test.key")).expect("tls");
    rt.spawn(server.serve_tls_with(listener, tls));
    Node {
        addr,
        admin,
        guest,
        _rt: rt,
    }
}

fn client_config(
    versions: &[&'static rustls::SupportedProtocolVersion],
) -> Arc<rustls::ClientConfig> {
    let mut roots = rustls::RootCertStore::empty();
    for c in CertificateDer::pem_file_iter(fixture("test.crt")).expect("certificate") {
        roots.add(c.expect("pem")).expect("root");
    }
    Arc::new(
        rustls::ClientConfig::builder_with_provider(Arc::new(
            rustls::crypto::ring::default_provider(),
        ))
        .with_protocol_versions(versions)
        .expect("versions")
        .with_root_certificates(roots)
        .with_no_client_auth(),
    )
}

/// One HTTPS exchange: the protocol version, the status and the body.
fn https(
    addr: &str,
    versions: &[&'static rustls::SupportedProtocolVersion],
    method: &str,
    path: &str,
    token: Option<&str>,
    body: Option<&Value>,
) -> Result<(rustls::ProtocolVersion, u16, Value), String> {
    let tcp = std::net::TcpStream::connect(addr).map_err(|e| e.to_string())?;
    tcp.set_read_timeout(Some(Duration::from_secs(60)))
        .map_err(|e| e.to_string())?;
    let conn = rustls::ClientConnection::new(
        client_config(versions),
        "localhost".try_into().expect("name"),
    )
    .map_err(|e| e.to_string())?;
    let mut s = rustls::StreamOwned::new(conn, tcp);
    let b = body.map(Value::to_string).unwrap_or_default();
    let auth = token
        .map(|t| format!("Authorization: Bearer {t}\r\n"))
        .unwrap_or_default();
    write!(s, "{method} {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\nUbtp-Tenant: acme\r\nContent-Type: application/json\r\n{auth}Content-Length: {}\r\n\r\n{b}", b.len())
        .map_err(|e| e.to_string())?;
    let mut raw = Vec::new();
    // the server closes after the response; a close without close_notify still has it
    let _ = s.read_to_end(&mut raw);
    let version = s.conn.protocol_version().ok_or("no handshake")?;
    let split = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or("no response head")?;
    let head = String::from_utf8_lossy(&raw[..split]).to_ascii_lowercase();
    let status = head
        .split_whitespace()
        .nth(1)
        .and_then(|c| c.parse().ok())
        .unwrap_or(0);
    let payload = &raw[split + 4..];
    let text = String::from_utf8_lossy(payload);
    // a chunked body: the JSON is between the first size line and the last chunk
    let json_text = match (text.find(['{', '[']), text.rfind(['}', ']'])) {
        (Some(a), Some(b)) if b >= a => &text[a..=b],
        _ => "null",
    };
    Ok((
        version,
        status,
        serde_json::from_str(json_text).unwrap_or(Value::Null),
    ))
}

const TLS13: &[&rustls::SupportedProtocolVersion] = &[&rustls::version::TLS13];
const TLS12: &[&rustls::SupportedProtocolVersion] = &[&rustls::version::TLS12];

#[test]
fn the_endpoint_speaks_tls13_and_nothing_weaker() {
    let n = node(Preset::Production);
    let (version, status, body) =
        https(&n.addr, TLS13, "GET", "/readyz", None, None).expect("TLS 1.3");
    assert_eq!(version, rustls::ProtocolVersion::TLSv1_3);
    assert_eq!(status, 200, "{body}");
    // FR-OPS-014: the node says which preset it runs in and where grants come from
    assert_eq!(body["preset"], "production");
    assert_eq!(body["access"], "policy");
    // a client that offers TLS 1.2 only gets no connection (NR-SEC-004)
    let e = https(&n.addr, TLS12, "GET", "/readyz", None, None).expect_err("no TLS 1.2");
    assert!(!e.is_empty());
    // plain HTTP on the TLS port gets no HTTP answer
    let mut s = std::net::TcpStream::connect(&n.addr).expect("connect");
    s.set_read_timeout(Some(Duration::from_secs(30)))
        .expect("timeout");
    s.write_all(b"GET /readyz HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .expect("write");
    let mut raw = Vec::new();
    let _ = s.read_to_end(&mut raw);
    assert!(
        !raw.starts_with(b"HTTP/"),
        "{}",
        String::from_utf8_lossy(&raw)
    );
    // the node still serves after the refused connections
    let (_, status, _) = https(&n.addr, TLS13, "GET", "/livez", None, None).expect("alive");
    assert_eq!(status, 200);
}

#[test]
fn production_has_no_anonymous_access_no_test_clock_and_no_grant_of_its_own() {
    let n = node(Preset::Production);
    // no credential: refused (the dev preset would open a session for the default principal)
    let (_, status, body) =
        https(&n.addr, TLS13, "GET", "/api/v1/acme/Policy", None, None).expect("request");
    assert_eq!((status, body["code"].as_str()), (403, Some("IAM.DENIED")));
    // the test clock is refused for an administrator too (FR-OPS-014 acceptance 1)
    for (path, input) in [
        (
            "/api/v1/admin/clock",
            json!({"set": "2027-01-01T00:00:00.000000Z"}),
        ),
        ("/api/v1/admin/clock/run", json!({})),
    ] {
        let (_, _, body) =
            https(&n.addr, TLS13, "POST", path, Some(&n.admin), Some(&input)).expect("request");
        assert_eq!(body["code"], "LOGIC.NOT_AVAILABLE", "{path}: {body}");
    }
    // a principal without grants is allowed nothing (acceptance 2)
    let commit = |token: &str| {
        let messages = json!([
            {"v": "1.0", "id": "h", "type": "handshake", "body": {"vae": "acme", "versions": ["1.0"],
                "credentials": {"kind": "bearer", "token": token}}},
            {"v": "1.0", "id": "m", "type": "mutate", "body": {"vae": "acme", "branch": "main",
                "commit": {"changes": [{"op": "create", "class": "Policy",
                    "object_id": "01890a5d-ac9f-7004-8000-0000000000aa", "slug": "mine",
                    "body": {"name": "mine", "description": "mine",
                        "source": "permit(principal, action, resource);"}}]}}}]);
        let (_, status, body) = https(
            &n.addr,
            TLS13,
            "POST",
            "/ubtp/v1",
            Some(token),
            Some(&messages),
        )
        .expect("request");
        (status, body)
    };
    let (_, body) = commit(&n.guest);
    let last = &body["responses"][1];
    assert_eq!(last["type"], "error", "{body}");
    assert_eq!(last["body"]["code"], "IAM.DENIED", "{body}");
    // serving writes no policy by itself in production: until `ubos-server bootstrap` has
    // written `administrators`, the administrator is granted nothing either (DSN-NOD-607)
    let (_, body) = commit(&n.admin);
    assert_eq!(body["responses"][1]["body"]["code"], "IAM.DENIED", "{body}");
}

#[test]
fn the_server_preset_still_writes_the_bootstrap_policy_when_it_opens_a_vae() {
    // the difference to production: the `server` preset writes `administrators` at the
    // first opening of a VAE without policies (PH-3 step 3)
    let n = node(Preset::Server);
    let messages = json!([
        {"v": "1.0", "id": "h", "type": "handshake", "body": {"vae": "acme", "versions": ["1.0"],
            "credentials": {"kind": "bearer", "token": n.admin}}},
        {"v": "1.0", "id": "q", "type": "query", "body": {"vae": "acme", "branch": "main",
            "read": "ubos://acme/Policy/administrators"}}]);
    let (_, _, body) = https(
        &n.addr,
        TLS13,
        "POST",
        "/ubtp/v1",
        Some(&n.admin),
        Some(&messages),
    )
    .expect("request");
    assert_eq!(body["responses"][1]["type"], "result", "{body}");
}

// ---- the binary ----

struct Files {
    dir: PathBuf,
}

impl Files {
    fn new(name: &str) -> Files {
        let dir =
            std::env::temp_dir().join(format!("ubos-production-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("backups")).expect("dir");
        let f = Files { dir };
        f.put(
            "tls.crt",
            &std::fs::read_to_string(fixture("test.crt")).expect("crt"),
            0o644,
        );
        f.put(
            "tls.key",
            &std::fs::read_to_string(fixture("test.key")).expect("key"),
            0o600,
        );
        f.put("root.key", &"ab".repeat(32), 0o600);
        f.put("backup.key", &"cd".repeat(32), 0o600);
        // nothing listens there: no command of these tests reaches the database
        f.put(
            "database.url",
            "host=127.0.0.1 port=1 user=ubos dbname=ubos",
            0o600,
        );
        f
    }
    fn put(&self, name: &str, text: &str, mode: u32) -> String {
        use std::os::unix::fs::PermissionsExt;
        let p = self.dir.join(name);
        std::fs::write(&p, text).expect("write");
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(mode)).expect("mode");
        p.display().to_string()
    }
    fn path(&self, name: &str) -> String {
        self.dir.join(name).display().to_string()
    }
    /// A production configuration over the files, with extra lines per section.
    fn config(&self, server: &str, tail: &str) -> String {
        let text = format!(
            "version = 1\n[server]\npreset = \"production\"\nlisten = \"127.0.0.1:1\"\n{server}[database]\nurl = \"file:{}\"\n[keys]\nroot_kek = \"file:{}\"\n[tls]\ncertificate = \"{}\"\nkey = \"{}\"\n[backup]\ndir = \"{}\"\nkey = \"file:{}\"\n{tail}",
            self.path("database.url"),
            self.path("root.key"),
            self.path("tls.crt"),
            self.path("tls.key"),
            self.path("backups"),
            self.path("backup.key"),
        );
        self.put("ubos.toml", &text, 0o640)
    }
}

impl Drop for Files {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn server(args: &[&str], env: &[(&str, &str)]) -> (i32, String, String) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_ubos-server"));
    c.args(args);
    for name in ubos_node::config::DEV_ENVIRONMENT {
        c.env_remove(name);
    }
    for (k, v) in env {
        c.env(k, v);
    }
    let o = c.output().expect("ubos-server runs");
    (
        o.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&o.stdout).to_string(),
        String::from_utf8_lossy(&o.stderr).to_string(),
    )
}

#[test]
fn check_config_accepts_a_secure_production_configuration_and_names_every_finding() {
    let f = Files::new("check");
    let cfg = f.config("", "");
    let (code, out, err) = server(&["check-config", &cfg], &[]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("valid"));
    // a private key and a root key every user can read
    f.put(
        "tls.key",
        &std::fs::read_to_string(fixture("test.key")).expect("key"),
        0o644,
    );
    f.put("root.key", &"ab".repeat(32), 0o604);
    let (code, _, err) = server(&["check-config", &cfg], &[]);
    assert_eq!(code, 2, "{err}");
    assert!(
        err.contains("tls.key: ") && err.contains("keys.root_kek: "),
        "{err}"
    );
    // the document itself: a dev fixture, open access, no TLS
    let bad = f.put(
        "bad.toml",
        "version = 1\n[server]\npreset = \"production\"\naccess = \"open\"\n[dev]\ntest_clock = \"2027-01-01T00:00:00.000000Z\"\n",
        0o640,
    );
    let (code, _, err) = server(&["check-config", &bad], &[]);
    assert_eq!(code, 2);
    for key in [
        "dev.test_clock",
        "server.access",
        "tls.certificate",
        "tls.key",
        "database.url",
        "keys.root_kek",
        "backup.dir",
    ] {
        assert!(err.contains(key), "{key} is named in: {err}");
    }
}

#[test]
fn a_production_node_does_not_start_with_development_switches() {
    let f = Files::new("switches");
    let cfg = f.config("", "");
    // a fault-injection variable in the environment
    let (code, _, err) = server(&["--config", &cfg], &[("UBOS_FAULT_AFTER_STEP", "genesis")]);
    assert_eq!(code, 2, "{err}");
    assert!(
        err.contains("does not start with an insecure configuration")
            && err.contains("UBOS_FAULT_AFTER_STEP"),
        "{err}"
    );
    // a development administrator, on the command line and in the environment
    let (code, _, err) = server(&["--config", &cfg, "--admin", "admin:secret"], &[]);
    assert_eq!(code, 2);
    assert!(err.contains("--admin"), "{err}");
    let (code, _, err) = server(&["--config", &cfg], &[("UBOS_ADMIN", "admin:secret")]);
    assert_eq!(code, 2);
    assert!(err.contains("UBOS_ADMIN"), "{err}");
    // project classes from a file, and bootstrap is held to the same rules
    let (code, _, err) = server(&["--config", &cfg, "--genesis", "/dev/null"], &[]);
    assert_eq!(code, 2);
    assert!(err.contains("--genesis"), "{err}");
    let (code, _, err) = server(&["bootstrap", "--config", &cfg], &[("UBOS_ADMIN", "a:b")]);
    assert_eq!(code, 2);
    assert!(err.contains("UBOS_ADMIN"), "{err}");
    // the preset cannot be reached by options alone: it needs the file with TLS
    let (code, _, err) = server(&["--preset", "production", "--memory"], &[]);
    assert_eq!(code, 2);
    assert!(err.contains("tls.certificate"), "{err}");
}

#[test]
fn a_node_does_not_start_while_an_upgrade_is_incomplete() {
    let f = Files::new("pending");
    let cfg = f.config("", "");
    let marker = f.dir.join("backups").join(ubos_node::upgrade::MARKER);
    std::fs::write(
        &marker,
        json!({"state": "running", "step": "migrations", "from": "1.0.0", "to": "1.1.0",
            "point": "pre-upgrade-42"})
        .to_string(),
    )
    .expect("marker");
    // the upgrade was killed inside its migration step: the node refuses to serve and
    // names the restore point to return to
    let (code, _, err) = server(&["--config", &cfg], &[]);
    assert_eq!(code, 3, "{err}");
    assert!(
        err.contains("did not complete") && err.contains("pre-upgrade-42") && err.contains("RB-12"),
        "{err}"
    );
    let (code, out, _) = server(&["upgrade", "--config", &cfg, "--status"], &[]);
    assert_eq!(code, 1);
    let status: Value = serde_json::from_str(&out).expect("json");
    assert_eq!(status["pending"]["point"], "pre-upgrade-42");
    assert_eq!(status["may_start"], false);
    // a second upgrade does not begin on top of it
    let (code, out, err) = server(
        &[
            "upgrade",
            "--config",
            &cfg,
            "--binary",
            env!("CARGO_BIN_EXE_ubos-server"),
        ],
        &[],
    );
    assert_eq!(code, 1, "{out}{err}");
    let report: Value = serde_json::from_str(&out).expect("json");
    assert_eq!(report["failed_step"], "no upgrade pending");
    assert!(err.contains("FAILED at the step"), "{err}");
    assert!(marker.exists());
    // after the restore the operator clears the marker
    let (code, out, _) = server(&["upgrade", "--config", &cfg, "--clear"], &[]);
    assert_eq!(code, 0);
    assert_eq!(
        serde_json::from_str::<Value>(&out).expect("json")["cleared"]["step"],
        "migrations"
    );
    assert!(!marker.exists());
    let (code, _, _) = server(&["upgrade", "--config", &cfg, "--status"], &[]);
    assert_eq!(code, 0);
}

#[test]
fn an_upgrade_whose_new_binary_is_refused_changes_nothing() {
    let f = Files::new("refused");
    let cfg = f.config("", "");
    // the new binary does not accept the configuration: the upgrade stops before the
    // backup, with a clear error, and leaves no marker
    let new = f.put(
        "new-ubos-server",
        "#!/bin/sh\nif [ \"$1\" = version ]; then echo 'ubos-server 9.9.9'; exit 0; fi\necho \"unknown key in $2\" >&2\nexit 2\n",
        0o755,
    );
    let (code, out, err) = server(&["upgrade", "--config", &cfg, "--binary", &new], &[]);
    assert_eq!(code, 1, "{out}{err}");
    let report: Value = serde_json::from_str(&out).expect("json");
    assert_eq!(report["failed_step"], "configuration");
    assert_eq!(report["to"], "9.9.9");
    assert!(
        report["error"]
            .as_str()
            .is_some_and(|e| e.contains("unknown key"))
    );
    assert!(err.contains("the deployment was not changed"), "{err}");
    assert!(
        !f.dir
            .join("backups")
            .join(ubos_node::upgrade::MARKER)
            .exists()
    );
    // the report is kept with the backups
    let reports: Vec<_> = std::fs::read_dir(f.dir.join("backups/reports"))
        .expect("reports")
        .flatten()
        .collect();
    assert_eq!(reports.len(), 1);
}

#[test]
fn the_binary_prints_the_metrics_catalogue() {
    let (code, out, _) = server(&["metrics-catalogue"], &[]);
    assert_eq!(code, 0);
    let list: Value = serde_json::from_str(&out).expect("json");
    let list = list.as_array().expect("a list");
    assert_eq!(list.len(), ubos_node::metrics::CATALOGUE.len());
    for m in list {
        assert!(m["name"].as_str().is_some_and(|n| n.starts_with("ubos_")));
        assert!(m["help"].as_str().is_some_and(|h| !h.is_empty()));
    }
}

//! `ubos-server` — the single-node Server over UBTP (PH-1 step 14b, DEC-075; configuration
//! and bootstrap of step 16a, DEC-077).
//!
//! ```text
//! ubos-server [serve] --config ubos.toml [--genesis FILE]
//! ubos-server bootstrap --config ubos.toml [--genesis FILE] [--new-invitation]
//! ubos-server check-config ubos.toml
//! ubos-server config-schema
//! ubos-server genesis-verify | genesis-sign [DIR]
//! ubos-server diagnostics --config ubos.toml [--out FILE]
//! ubos-server backup (base | point NAME | list | prune | wal-push PATH FILE | wal-fetch FILE PATH) --config ubos.toml
//! ubos-server restore --config ubos.toml --into DIR (--point NAME | --time T | --latest) [--port N] [--hba-from FILE]
//! ubos-server verify --config ubos.toml [--database URL] [--point NAME | --expected FILE] [--last N]
//! ubos-server drill --config ubos.toml [--point NAME] [--work DIR] [--port N] [--pg-bin DIR] [--last N] [--keep]
//! ubos-server drill --config ubos.toml (--public-key | --check REPORT [--key HEX])
//! ubos-server upgrade --config ubos.toml --binary NEW [--service UNIT] | upgrade --config ubos.toml (--status | --clear)
//! ubos-server migrate --config ubos.toml | version | metrics-catalogue
//! ubos-server --help | -h | help | --version | -V
//!
//! ubos-server [--listen 127.0.0.1:8080] [--database URL | --memory [--genesis FILE]]
//!             [--tenant SLUG] [--vae AUTHORITY] [--preset dev|server] [--access open|policy]
//!             [--admin USERNAME:PASSWORD]                        (development, no file)
//! ```
//!
//! **The `production` preset** (FR-OPS-014, DSN-NOD-607; PH-3 step 6, DEC-124) is set in
//! the file only (`server.preset = "production"`). The node then serves TLS 1.3 on
//! `server.listen` with `tls.certificate` and `tls.key` (DSN-NOD-608), accepts no
//! development option (`--admin`, `--genesis`, `--memory`, the fault-injection variables)
//! and refuses to start, with every finding named, when the configuration is insecure.
//! The first policy of a VAE (`administrators`) is written by `bootstrap` only.
//!
//! `drill` (FR-OPS-023, DSN-NOD-622) restores the backups to a new restore point in an
//! instance of its own, compares the heads of every VAE with the recorded ones and writes
//! a signed report (`ubos_node::drill`).
//!
//! `--help`, `-h` and `help` print the usage and end with status 0; `--version` and `-V`
//! print what `version` prints. An unknown command, an unknown option and an option
//! without its value are refused with status 2 before anything is read or started (D-6
//! of the checklist rehearsal, DEC-135; PH-4 step 2, DEC-138).
//!
//! With `--config` the node reads `ubos.toml` (DSN-NOD-603): an invalid file stops the
//! start with every error named; SIGHUP reads it again and applies its reloadable keys
//! (DSN-NOD-604), keeping the running configuration when the file is invalid. Without a
//! file, the flags make the configuration.
//!
//! `bootstrap` (DSN-NOD-602) checks the prerequisites (PostgreSQL version, extensions,
//! clock, root key), applies the migrations, creates the default tenant and VAE and prints
//! a one-time administrator invitation link; it can run again and completes what is
//! missing. `--genesis FILE` declares the classes of a JSON list in the memory VAE, or in
//! the default VAE when it is created; a `{classes, branches}` object also creates the
//! branches the VAE lacks.
//!
//! `diagnostics` (DSN-NOD-615, step 16d) writes the offline part of a diagnostic bundle
//! (versions, host, configuration, prerequisites, database counts) for a node that does
//! not start; the running node serves the full bundle at `POST /api/v1/admin/diagnostics`.
//!
//! `backup`, `restore`, `verify` and `upgrade` (DSN-NOD-620, -623, -633; step 16e) are
//! described in `ubos_node::backup`: sealed base backups and WAL archive under
//! `backup.dir`, named restore points with recorded heads, a restore prepared into a new
//! data directory, its verification, and a one-command upgrade with backup and report
//! (`ubos_node::upgrade`: the steps, the marker of an upgrade that did not complete and
//! the way back).

use serde_json::{Value, json};
use std::sync::Arc;
use ubos_dvm::types::BpaError;
use ubos_node::config::Config;
use ubos_node::server::{Access, NodeVaes, Preset, Server, VaeHandle, memory_vae_with};
use ubos_node::services::{MemEventLog, MemJobQueue};

/// The usage, printed by `--help`.
const USAGE: &str = "\
ubos-server — the single-node UBOS Server

Usage:
  ubos-server [serve] --config ubos.toml [--genesis FILE]
  ubos-server bootstrap --config ubos.toml [--genesis FILE] [--new-invitation]
  ubos-server check-config ubos.toml
  ubos-server config-schema
  ubos-server genesis-verify | genesis-sign [DIR]
  ubos-server diagnostics --config ubos.toml [--out FILE]
  ubos-server backup (base | point NAME | list [--heads] | prune | wal-push PATH FILE | wal-fetch FILE PATH)
                     --config ubos.toml
  ubos-server restore --config ubos.toml --into DIR (--point NAME | --time T | --latest)
                      [--port N] [--hba-from FILE]
  ubos-server verify --config ubos.toml [--database URL] [--point NAME | --expected FILE]
                     [--last N] [--report FILE]
  ubos-server drill --config ubos.toml [--point NAME] [--work DIR] [--port N] [--pg-bin DIR]
                    [--last N] [--archive-wait SECONDS] [--keep]
  ubos-server drill --config ubos.toml (--public-key | --check REPORT [--key HEX])
  ubos-server upgrade --config ubos.toml --binary NEW [--service UNIT] [--last N]
  ubos-server upgrade --config ubos.toml (--status | --clear)
  ubos-server migrate --config ubos.toml
  ubos-server version | metrics-catalogue
  ubos-server --help | --version

Development, without a configuration file:
  ubos-server [--listen 127.0.0.1:8080] [--database URL | --memory] [--genesis FILE]
              [--tenant SLUG] [--vae AUTHORITY] [--preset dev|server] [--access open|policy]
              [--admin USERNAME:PASSWORD] [--web DIR]

Without a command the Server starts (`serve`). The `production` preset is set in the
configuration file only and accepts no development option. See INSTALL.md.
";

/// The commands (the first argument).
const COMMANDS: &[&str] = &[
    "serve",
    "bootstrap",
    "check-config",
    "config-schema",
    "genesis-verify",
    "genesis-sign",
    "diagnostics",
    "backup",
    "restore",
    "verify",
    "drill",
    "upgrade",
    "migrate",
    "version",
    "metrics-catalogue",
];

/// The options that take a value.
const VALUE_OPTIONS: &[&str] = &[
    "--config",
    "--listen",
    "--preset",
    "--access",
    "--tenant",
    "--vae",
    "--web",
    "--database",
    "--genesis",
    "--admin",
    "--out",
    "--into",
    "--point",
    "--time",
    "--port",
    "--hba-from",
    "--expected",
    "--last",
    "--report",
    "--binary",
    "--service",
    "--check",
    "--key",
    "--work",
    "--pg-bin",
    "--archive-wait",
];

/// The options without a value.
const FLAG_OPTIONS: &[&str] = &[
    "--memory",
    "--new-invitation",
    "--heads",
    "--latest",
    "--status",
    "--clear",
    "--public-key",
    "--keep",
];

/// What is wrong with the arguments, if anything: an unknown command, an unknown option or
/// an option without its value. The value of an option is not looked at.
fn usage_finding(args: &[String]) -> Option<String> {
    if let Some(first) = args.first()
        && !first.starts_with('-')
        && !COMMANDS.contains(&first.as_str())
    {
        return Some(format!("unknown command '{first}'"));
    }
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        if VALUE_OPTIONS.contains(&a) {
            if i + 1 >= args.len() {
                return Some(format!("the option {a} needs a value"));
            }
            i += 1;
        } else if a.starts_with('-') && a.len() > 1 && !FLAG_OPTIONS.contains(&a) {
            return Some(format!("unknown option '{a}'"));
        }
        i += 1;
    }
    None
}

/// `--help` and `--version` are answered, and arguments the Server does not know are
/// refused with status 2, before anything is read or started.
fn usage_gate(args: &[String]) {
    // the value of an option is not an option
    let mut options = Vec::new();
    let mut i = 0;
    while i < args.len() {
        if VALUE_OPTIONS.contains(&args[i].as_str()) {
            i += 1;
        } else {
            options.push(args[i].as_str());
        }
        i += 1;
    }
    if options.iter().any(|a| matches!(*a, "--help" | "-h")) || options.first() == Some(&"help") {
        print!("{USAGE}");
        std::process::exit(0)
    }
    if options.iter().any(|a| matches!(*a, "--version" | "-V")) {
        println!("ubos-server {}", ubos_node::VERSION);
        std::process::exit(0)
    }
    if let Some(f) = usage_finding(args) {
        eprintln!("ubos-server: {f}");
        eprintln!("Try 'ubos-server --help' for the usage.");
        std::process::exit(2)
    }
}

fn fail(e: impl std::fmt::Display) -> ! {
    eprintln!("{e}");
    std::process::exit(1)
}

/// The errors of an invalid configuration, one per line.
fn report_invalid(e: &BpaError) {
    match e.details.as_ref().and_then(|d| d["errors"].as_array()) {
        Some(list) => {
            for x in list {
                eprintln!(
                    "  {}: {}",
                    x["key"].as_str().unwrap_or("(document)"),
                    x["message"].as_str().unwrap_or("")
                );
            }
        }
        None => eprintln!("  {e}"),
    }
}

/// The configuration from `--config`, or from the flags of a development start.
fn load(
    opt: &dyn Fn(&str) -> Option<String>,
    flag: &dyn Fn(&str) -> bool,
) -> (Config, Option<std::path::PathBuf>) {
    if let Some(p) = opt("--config") {
        let text = std::fs::read_to_string(&p).unwrap_or_else(|e| fail(format!("{p}: {e}")));
        match Config::parse(&text) {
            Ok(c) => return (c, Some(p.into())),
            Err(e) => {
                eprintln!("{p}: the configuration is invalid:");
                report_invalid(&e);
                std::process::exit(2)
            }
        }
    }
    let q = |s: String| serde_json::to_string(&s).unwrap_or_default();
    let mut t = String::from("version = 1\n[server]\n");
    t += &format!(
        "listen = {}\n",
        q(opt("--listen").unwrap_or_else(|| "127.0.0.1:8080".into()))
    );
    t += &format!(
        "preset = {}\n",
        q(opt("--preset").unwrap_or_else(|| "dev".into()))
    );
    if let Some(a) = opt("--access") {
        t += &format!("access = {}\n", q(a));
    }
    // a development start serves its own tenant only (`server.tenants`, DSN-NOD-008): the
    // test clock of the `dev` preset is a clock of this process, so the node does not
    // work the VAEs other runs keep in the same database (PH-3 part 8a, DEC-131)
    let tenant = q(opt("--tenant").unwrap_or_else(|| "acme".into()));
    t += &format!("tenant = {tenant}\ntenants = [{tenant}]\n");
    t += &format!(
        "vae = {}\n",
        q(opt("--vae").unwrap_or_else(|| "acme".into()))
    );
    if let Some(w) = opt("--web") {
        // the built web client (`clients/web/dist`), served at /app
        let dir = std::fs::canonicalize(&w).unwrap_or_else(|e| fail(format!("--web {w}: {e}")));
        t += &format!("web_root = {}\n", q(dir.to_string_lossy().into_owned()));
    }
    if let (Some(db), false) = (opt("--database"), flag("--memory")) {
        t += &format!("[database]\nurl = {}\n", q(db));
        if std::env::var("UBOS_ROOT_KEK").is_ok() {
            t += "[keys]\nroot_kek = \"env:UBOS_ROOT_KEK\"\n";
        } else if let Ok(f) = std::env::var("UBOS_ROOT_KEK_FILE") {
            t += &format!("[keys]\nroot_kek = {}\n", q(format!("file:{f}")));
        }
    }
    match Config::parse(&t) {
        Ok(c) => (c, None),
        Err(e) => {
            eprintln!("the options make an invalid configuration:");
            report_invalid(&e);
            std::process::exit(2)
        }
    }
}

/// The database URL and root key of a configuration (references resolved).
fn database(cfg: &Config) -> Option<(String, [u8; 32])> {
    let url = cfg.text("database.url")?;
    let url =
        ubos_node::config::resolve(url).unwrap_or_else(|e| fail(format!("database.url: {e}")));
    let root = match cfg.text("keys.root_kek") {
        Some(r) => {
            let hex = ubos_node::config::resolve(r)
                .unwrap_or_else(|e| fail(format!("keys.root_kek: {e}")));
            ubos_dvm::crypto::unhex32(&json!(hex), "keys.root_kek")
                .unwrap_or_else(|_| fail("keys.root_kek: 64 hex digits"))
        }
        None => ubos_node::root_kek().unwrap_or_else(|e| fail(e)),
    };
    Some((url, root))
}

/// The `--genesis` file: a list of class declarations, or `{classes, value_types?,
/// branches}` where the branches are created from `main` when missing (suites and `forge
/// dev` run uncertified logic on them).
fn classes(opt: &dyn Fn(&str) -> Option<String>) -> Option<Value> {
    opt("--genesis").map(|p| {
        let t = std::fs::read_to_string(&p).unwrap_or_else(|e| fail(format!("{p}: {e}")));
        let v: Value = serde_json::from_str(&t).unwrap_or_else(|e| fail(format!("{p}: {e}")));
        if v.is_array() {
            json!({"classes": v, "branches": []})
        } else {
            v
        }
    })
}

/// Where the grants of a principal come from (PH-3 step 3, FR-OPS-014): the policy set in
/// the `server` preset; open in the `dev` preset unless `server.access` says policy.
fn access_of(cfg: &Config) -> Access {
    let preset = Preset::of(cfg);
    match cfg.text("server.access") {
        Some("open") => Access::Open,
        Some(_) => Access::Policy,
        None => Access::of(preset),
    }
}

/// Where grants come from the policy set, a VAE without any policy gets the
/// administrators' policy before its genesis branches are created: a branch carries the
/// policies of `main` from where it was created.
fn first_policy(vae: &mut ubos_dvm::host::Vae, access: Access) -> Result<(), BpaError> {
    if access == Access::Policy {
        // the clock is read by the first kernel call
        vae.call("branch_info", &json!({"branch": "main"}))?;
        vae.engine_mut().ensure_admin_policy("admin")?;
    }
    Ok(())
}

/// Create the genesis branches a VAE lacks.
fn genesis_branches(
    call: &mut dyn FnMut(&str, &Value) -> Result<Value, BpaError>,
    genesis: &Value,
) -> Result<(), BpaError> {
    for b in genesis["branches"].as_array().into_iter().flatten() {
        let name = b.as_str().unwrap_or_default();
        if call("branch_info", &json!({"branch": name})).is_err() {
            call("create_branch", &json!({"name": name, "from": "main"}))?;
        }
    }
    Ok(())
}

/// Provision the default tenant and VAE (DSN-NOD-402: resumable steps, genesis Buks,
/// projection, creation event), then declare the `--genesis` classes in a VAE that lacks
/// them, refusing one that a platform genesis Buk holds (DEC-083); returns the provisioning
/// report.
fn ensure_tenant(
    node: &ubos_node::Node,
    tenant: &str,
    authority: &str,
    classes: Option<&Value>,
    admin: Option<&str>,
    access: Access,
) -> Result<Value, BpaError> {
    if let Some(c) = classes {
        ubos_node::genesis::check_project_classes(c)?;
    }
    let report = node.provision(tenant, authority, admin)?;
    if let Some(c) = classes {
        let t = node
            .tenant(tenant)?
            .ok_or_else(|| BpaError::new("IAM.NOT_FOUND", "tenant"))?;
        let mut vae = node.open_vae(&t, authority)?;
        let fresh: Vec<Value> = c["classes"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|d| {
                vae.engine_mut()
                    .registry
                    .decl(d["name"].as_str().unwrap_or_default())
                    .is_err()
            })
            .cloned()
            .collect();
        if !fresh.is_empty() {
            let mut g = json!({"classes": fresh});
            if let Some(vt) = c.get("value_types").filter(|v| !v.is_null()) {
                g["value_types"] = vt.clone();
            }
            vae.call("load_genesis", &g)?;
        }
        first_policy(&mut vae, access)?;
        genesis_branches(&mut |op, input| vae.call(op, input), c)?;
    }
    Ok(report)
}

/// The `production` preset starts only with a secure configuration (FR-OPS-014,
/// DSN-NOD-607): the findings of [`ubos_node::config::production_findings`] and the
/// development options on the command line stop the command, every one named.
fn production_gate(cfg: &Config, args: &[String], from_file: bool) {
    let mut findings = ubos_node::config::production_findings(cfg);
    if !from_file {
        findings.push("the production preset is set in a configuration file (--config)".into());
    }
    for dev in ["--admin", "--genesis", "--memory", "--access", "--preset"] {
        if args.iter().any(|a| a == dev) {
            findings.push(format!(
                "the option {dev} is a development option, refused by the production preset"
            ));
        }
    }
    if !findings.is_empty() {
        eprintln!(
            "ubos-server: the production preset does not start with an insecure configuration:"
        );
        for f in &findings {
            eprintln!("  {f}");
        }
        std::process::exit(2)
    }
}

/// A node does not start on a deployment whose upgrade did not complete (DSN-NOD-635).
fn pending_upgrade_gate(cfg: &Config) {
    if let Ok(Some(t)) = ubos_node::backup::Target::of(cfg)
        && let Some(m) = ubos_node::upgrade::pending(&t)
    {
        if ubos_node::upgrade::may_start(&m) {
            eprintln!(
                "ubos-server: starting as the new version of the upgrade from {} to {}",
                m["from"], m["to"]
            );
        } else {
            eprintln!("ubos-server: {}", ubos_node::upgrade::explain(&m));
            std::process::exit(3)
        }
    }
}

/// The URL people reach the Server at: `server.public_url`, or the listen address with
/// the scheme of the preset.
fn public_url(cfg: &Config) -> String {
    match cfg.text("server.public_url") {
        Some(u) => u.trim_end_matches('/').to_string(),
        None => format!(
            "{}://{}",
            if cfg.text("tls.certificate").is_some() {
                "https"
            } else {
                "http"
            },
            cfg.text("server.listen").unwrap_or("127.0.0.1:8080")
        ),
    }
}

/// `bootstrap` (DSN-NOD-602): checks, migrations, tenant, VAE, administrator invitation.
fn bootstrap(cfg: &Config, classes: Option<Value>, new_invitation: bool) -> i32 {
    let Some((url, root)) = database(cfg) else {
        eprintln!("bootstrap needs database.url");
        return 2;
    };
    let mut report = Vec::new();
    let mut ok = true;
    for c in ubos_node::Node::prerequisites(&url, ubos_node::EXTENSIONS) {
        ok &= c["ok"] == json!(true);
        report.push(c);
    }
    let dev_root = root == *b"ubos-development-root-kek-000000";
    let server = cfg.text("server.preset") != Some("dev");
    let key_ok = !(dev_root && server);
    report.push(json!({"check": "root key", "ok": key_ok,
        "detail": if dev_root { "the development root key" } else { "a root key from keys.root_kek" },
        "fix": if key_ok { Value::Null } else { json!("set keys.root_kek to a reference to 64 hex digits (env: or file:)") }}));
    ok &= key_ok;
    let print = |r: &[Value]| {
        for c in r {
            let mark = if c["ok"] == json!(true) {
                "ok  "
            } else {
                "FAIL"
            };
            println!(
                "{mark} {}: {}",
                c["check"].as_str().unwrap_or("?"),
                c["detail"].as_str().unwrap_or("")
            );
            if let Some(f) = c["fix"].as_str() {
                println!("     fix: {f}");
            }
        }
    };
    if !ok {
        print(&report);
        eprintln!("bootstrap stopped: a prerequisite is missing");
        return 2;
    }
    let node = match ubos_node::Node::connect_with_root(&url, root) {
        Ok(n) => n,
        Err(e) => {
            print(&report);
            eprintln!("bootstrap stopped: {e}");
            return 2;
        }
    };
    report.push(json!({"check": "migrations", "ok": true, "detail": "applied"}));
    let (tenant, authority) = (
        cfg.text("server.tenant").unwrap_or("acme"),
        cfg.text("server.vae").unwrap_or("acme"),
    );
    let user = cfg.text("bootstrap.admin_username").unwrap_or("admin");
    let prov = match ensure_tenant(
        &node,
        tenant,
        authority,
        classes.as_ref(),
        Some(user),
        access_of(cfg),
    ) {
        Ok(p) => p,
        Err(e) => {
            print(&report);
            eprintln!("bootstrap stopped: {e}");
            return 2;
        }
    };
    for st in prov["steps"].as_array().into_iter().flatten() {
        report.push(
            json!({"check": format!("tenant {}", st["step"].as_str().unwrap_or("?")), "ok": true,
            "detail": format!("{tenant}/{authority}: {}", st["status"].as_str().unwrap_or(""))}),
        );
    }
    // the first policy of the VAE: with grants computed from the policy set nobody could
    // write one without it. The production preset writes it here and nowhere else — the
    // operator's explicit command, for the administrator it invites (DSN-NOD-607).
    if access_of(cfg) == Access::Policy {
        let made = (|| -> Result<bool, BpaError> {
            let t = node
                .tenant(tenant)?
                .ok_or_else(|| BpaError::new("IAM.NOT_FOUND", "tenant"))?;
            let mut vae = node.open_vae(&t, authority)?;
            vae.call("branch_info", &json!({"branch": "main"}))?;
            vae.engine_mut().ensure_admin_policy("admin")
        })();
        match made {
            Ok(made) => report.push(json!({"check": "bootstrap policy", "ok": true,
                "detail": if made { "the policy administrators is written: the role admin may do everything; change it by a change set" }
                    else { "the VAE has policies; none is written" }})),
            Err(e) => {
                print(&report);
                eprintln!("bootstrap stopped: the bootstrap policy: {e}");
                return 2;
            }
        }
    }
    let base = public_url(cfg);
    let link = |inv: &Value| {
        format!(
            "{base}/api/v1/identity/invitations/{}",
            inv["token"].as_str().unwrap_or("")
        )
    };
    let invited = (|| -> Result<Value, BpaError> {
        let inv = &prov["invitation"];
        if inv["token"].is_string() {
            return Ok(json!({"check": "administrator", "ok": true,
                "detail": format!("{user} invited until {}", inv["expires_at"].as_str().unwrap_or("")), "link": link(inv)}));
        }
        let t = node
            .tenant(tenant)?
            .ok_or_else(|| BpaError::new("IAM.NOT_FOUND", "tenant"))?;
        let id = node.identity(&t)?;
        let active = id.principals()?.iter().any(|p| {
            ubos_node::identity::roles_of(p)
                .iter()
                .any(|r| r == "admin")
                && p["kind"] == "human"
                && p["state"] == "active"
        });
        if active || !new_invitation {
            return Ok(json!({"check": "administrator", "ok": true,
                "detail": if active { "an administrator exists" } else { "an invitation is pending (--new-invitation issues another)" }}));
        }
        let inv = id.invite(user, "admin", 24 * 3600)?;
        Ok(json!({"check": "administrator", "ok": true,
            "detail": format!("{user} invited until {}", inv["expires_at"].as_str().unwrap_or("")), "link": link(&inv)}))
    })();
    match invited {
        Ok(v) => report.push(v),
        Err(e) => {
            print(&report);
            eprintln!("bootstrap stopped: {e}");
            return 2;
        }
    }
    print(&report);
    if let Some(link) = report.last().and_then(|r| r["link"].as_str()) {
        println!("\nThe administrator sets a password once, within 24 hours:");
        println!(
            "  curl -X POST {link} -H 'content-type: application/json' -d '{{\"password\": \"…\"}}'"
        );
    }
    println!("bootstrap complete");
    0
}

fn print(v: &Value) {
    println!("{}", serde_json::to_string_pretty(v).unwrap_or_default());
}

/// `backup base | point NAME | wal-push PATH FILE | wal-fetch FILE PATH | list [--heads] | prune`
/// (DSN-NOD-620, -623; step 16e).
fn backup_cmd(
    args: &[String],
    opt: &dyn Fn(&str) -> Option<String>,
    flag: &dyn Fn(&str) -> bool,
) -> i32 {
    use ubos_node::backup;
    let (cfg, _) = load(opt, flag);
    let target = backup::Target::required(&cfg).unwrap_or_else(|e| fail(e));
    let arg = |i: usize| {
        args.get(i)
            .filter(|a| !a.starts_with("--"))
            .cloned()
            .unwrap_or_else(|| fail("backup: a missing argument"))
    };
    let owner = || {
        let (url, _) = database(&cfg).unwrap_or_else(|| fail("database.url is not configured"));
        let db = ubos_node::db::Db::owner(&url).unwrap_or_else(|e| fail(e));
        (url, db)
    };
    let r = match args.get(1).map(String::as_str) {
        Some("base") => {
            let (url, db) = owner();
            backup::base_backup(&db, &url, &target)
        }
        Some("point") => backup::restore_point(&owner().1, &target, &arg(2)),
        Some("wal-push") => {
            // PostgreSQL's archive_command: a non-zero exit keeps the segment for a retry
            return match backup::wal_push(&target, std::path::Path::new(&arg(2)), &arg(3)) {
                Ok(()) => 0,
                Err(e) => {
                    eprintln!("ubos-server backup wal-push: {e}");
                    1
                }
            };
        }
        Some("wal-fetch") => {
            return match backup::wal_fetch(&target, &arg(2), std::path::Path::new(&arg(3))) {
                Ok(()) => 0,
                Err(_) => 1,
            };
        }
        Some("list") => (|| {
            let bases = backup::bases(&target)?;
            let points: Vec<Value> = backup::points(&target)?
                .into_iter()
                .map(|p| {
                    let mut o =
                        json!({"name": p["name"], "at": p["at"], "wal_file": p["wal_file"]});
                    // `--heads`: the heads of every VAE recorded at the point
                    if flag("--heads") {
                        o["heads"] = p["heads"].clone();
                    }
                    o
                })
                .collect();
            let chain = match bases.first().and_then(|b| b["start_wal"].as_str()) {
                Some(s) => backup::chain_end(&target, s)?,
                None => None,
            };
            Ok(json!({"base_backups": bases, "points": points, "wal_chain_end": chain}))
        })(),
        Some("prune") => backup::prune(&target),
        _ => fail(
            "backup base | point NAME | wal-push PATH FILE | wal-fetch FILE PATH | list [--heads] | prune",
        ),
    };
    match r {
        Ok(v) => {
            print(&v);
            0
        }
        Err(e) => {
            eprintln!("ubos-server backup: {e}");
            if let Some(d) = &e.details {
                print(d);
            }
            1
        }
    }
}

/// `restore --into DIR (--point NAME | --time T | --latest) [--port N] [--hba-from FILE]`
/// (DSN-NOD-620).
fn restore_cmd(opt: &dyn Fn(&str) -> Option<String>, flag: &dyn Fn(&str) -> bool) -> i32 {
    use ubos_node::backup::{self, Stop};
    let (cfg, _) = load(opt, flag);
    let target = backup::Target::required(&cfg).unwrap_or_else(|e| fail(e));
    let into = opt("--into").unwrap_or_else(|| fail("restore --into DIR"));
    let stop = match (opt("--point"), opt("--time"), flag("--latest")) {
        (Some(p), None, false) => Stop::Point(p),
        (None, Some(t), false) => Stop::Time(t),
        (None, None, true) => Stop::Latest,
        _ => fail("restore: one of --point NAME, --time T or --latest"),
    };
    let port = opt("--port").and_then(|p| p.parse().ok()).unwrap_or(5433);
    let hba = opt("--hba-from");
    match backup::prepare_restore(
        &target,
        &stop,
        std::path::Path::new(&into),
        port,
        hba.as_deref().map(std::path::Path::new),
    ) {
        Ok(v) => {
            print(&v);
            eprintln!(
                "start the restored server with: {}\nthen verify it with: ubos-server verify --config FILE --database \"host=... port={port} ...\"{}",
                v["start"].as_str().unwrap_or_default(),
                match &stop {
                    Stop::Point(p) => format!(" --point {p}"),
                    _ => String::new(),
                }
            );
            0
        }
        Err(e) => {
            eprintln!("ubos-server restore: {e}");
            if let Some(d) = &e.details {
                print(d);
            }
            1
        }
    }
}

/// `verify [--database URL] [--point NAME | --expected FILE] [--last N] [--report FILE]`:
/// the heads against a restore point's, the DVM roots and the indexes of the last commits
/// of every VAE (DSN-NOD-620 acceptance 1, DSN-NOD-633).
fn verify_cmd(opt: &dyn Fn(&str) -> Option<String>, flag: &dyn Fn(&str) -> bool) -> i32 {
    use ubos_node::backup;
    let (cfg, _) = load(opt, flag);
    let (url, root) = database(&cfg).unwrap_or_else(|| fail("verify needs database.url"));
    let url = opt("--database").unwrap_or(url);
    let target = backup::Target::of(&cfg).unwrap_or_else(|e| fail(e));
    let expected = match (opt("--point"), opt("--expected")) {
        (Some(p), _) => {
            let t = target
                .as_ref()
                .unwrap_or_else(|| fail("--point needs backup.dir and backup.key"));
            let pts = backup::points(t).unwrap_or_else(|e| fail(e));
            Some(
                pts.into_iter()
                    .find(|x| x["name"] == json!(p))
                    .unwrap_or_else(|| fail(format!("no restore point {p}")))["heads"]
                    .clone(),
            )
        }
        (None, Some(f)) => Some(
            serde_json::from_str(&std::fs::read_to_string(&f).unwrap_or_else(|e| fail(e)))
                .unwrap_or_else(|e| fail(e)),
        ),
        _ => None,
    };
    let last = opt("--last").and_then(|n| n.parse().ok()).unwrap_or(1000);
    let mut report =
        backup::verify(&url, root, expected.as_ref(), last).unwrap_or_else(|e| fail(e));
    report["point"] = json!(opt("--point"));
    let path = match (opt("--report"), &target) {
        (Some(p), _) => {
            std::fs::write(&p, serde_json::to_vec_pretty(&report).unwrap_or_default())
                .unwrap_or_else(|e| fail(e));
            Some(p)
        }
        (None, Some(t)) => backup::write_report(t, "verify", &report)
            .ok()
            .map(|p| p.display().to_string()),
        _ => None,
    };
    print(
        &json!({"ok": report["ok"], "heads_equal": report["heads_equal"], "vaes": report["checks"].as_array().map_or(0, Vec::len),
        "mismatches": report["mismatches"], "failed": report["checks"].as_array().map(|a| a.iter().filter(|c| c["ok"] != json!(true)).cloned().collect::<Vec<_>>()),
        "report": path}),
    );
    if report["ok"] == json!(true) { 0 } else { 1 }
}

/// The steps of an upgrade on this installation (`ubos_node::upgrade::Steps`).
struct Installation {
    file: std::path::PathBuf,
    new: String,
    service: Option<String>,
    last: String,
    url: String,
    listen: String,
    exe: std::path::PathBuf,
    target: ubos_node::backup::Target,
    installed: bool,
}

impl Installation {
    fn run(c: &mut std::process::Command) -> Result<String, String> {
        match c.output() {
            Ok(o) if o.status.success() => {
                Ok(String::from_utf8_lossy(&o.stdout).trim().to_string())
            }
            Ok(o) => Err([&o.stdout, &o.stderr]
                .iter()
                .map(|b| String::from_utf8_lossy(b).trim().to_string())
                .filter(|t| !t.is_empty())
                .collect::<Vec<_>>()
                .join("\n")),
            Err(e) => Err(e.to_string()),
        }
    }
    fn live(&self) -> bool {
        self.listen
            .parse::<std::net::SocketAddr>()
            .ok()
            .and_then(|a| {
                std::net::TcpStream::connect_timeout(&a, std::time::Duration::from_millis(300)).ok()
            })
            .is_some()
    }
    fn previous(&self) -> std::path::PathBuf {
        self.exe.with_extension("previous")
    }
    fn same(&self) -> bool {
        std::fs::canonicalize(&self.new).ok() == std::fs::canonicalize(&self.exe).ok()
    }
}

impl ubos_node::upgrade::Steps for Installation {
    fn new_version(&mut self) -> Result<String, String> {
        use std::process::Command;
        Self::run(Command::new(&self.new).arg("version"))
            .map(|v| v.trim_start_matches("ubos-server ").to_string())
    }
    fn check_configuration(&mut self) -> Result<String, String> {
        use std::process::Command;
        Self::run(Command::new(&self.new).arg("check-config").arg(&self.file))
    }
    fn base_backup(&mut self) -> Result<Value, String> {
        let db = ubos_node::db::Db::owner(&self.url).map_err(|e| e.to_string())?;
        ubos_node::backup::base_backup(&db, &self.url, &self.target).map_err(|e| e.to_string())
    }
    fn stop(&mut self) -> Result<String, String> {
        use std::process::Command;
        match &self.service {
            Some(u) => {
                Self::run(Command::new("systemctl").args(["stop", u]))?;
                let t0 = std::time::Instant::now();
                while self.live() && t0.elapsed().as_secs() < 60 {
                    std::thread::sleep(std::time::Duration::from_millis(200));
                }
                if self.live() {
                    return Err(format!("{u} is stopped but {} still answers", self.listen));
                }
                Ok(format!("{u} stopped"))
            }
            None if self.live() => Err(format!(
                "a node listens on {}: stop it first, or pass --service UNIT",
                self.listen
            )),
            None => Ok("no node listens".into()),
        }
    }
    fn restore_point(&mut self, name: &str) -> Result<Value, String> {
        use ubos_node::backup;
        let db = ubos_node::db::Db::owner(&self.url).map_err(|e| e.to_string())?;
        let mut p = backup::restore_point(&db, &self.target, name).map_err(|e| e.to_string())?;
        // the point is restorable once its WAL segment is in the archive
        let switched = backup::switch_wal(&db);
        let archived = switched
            && p["wal_file"]
                .as_str()
                .is_some_and(|w| backup::wait_archived(&self.target, w, 60));
        p["archived"] = json!(archived);
        Ok(p)
    }
    fn migrate(&mut self) -> Result<String, String> {
        use std::process::Command;
        Self::run(
            Command::new(&self.new)
                .args(["migrate", "--config"])
                .arg(&self.file),
        )
    }
    fn install(&mut self) -> Result<String, String> {
        if self.same() {
            return Ok("the running binary is the new one".into());
        }
        // the new binary and the kept earlier one belong to whoever owns the binary
        // they replace (DEC-125). Root can always give them that owner; another user
        // cannot give a file away, and its copies stay its own — the upgrade goes on.
        let owner = ubos_node::upgrade::owner_of(&self.exe)?;
        let previous = self.previous();
        std::fs::copy(&self.exe, &previous).map_err(|e| e.to_string())?;
        let _ = ubos_node::upgrade::same_owner(&previous, owner);
        let staged = self.exe.with_extension("new");
        std::fs::copy(&self.new, &staged).map_err(|e| e.to_string())?;
        let _ = ubos_node::upgrade::same_owner(&staged, owner);
        std::fs::rename(&staged, &self.exe).map_err(|e| e.to_string())?;
        self.installed = true;
        Ok(format!(
            "{} (previous kept as {})",
            self.exe.display(),
            previous.display()
        ))
    }
    fn verify(&mut self, point: &str) -> Result<Value, Value> {
        use std::process::Command;
        let v = Self::run(
            Command::new(&self.exe)
                .args(["verify", "--config"])
                .arg(&self.file)
                .args(["--point", point, "--last", &self.last]),
        );
        let parse = |t: &str| serde_json::from_str::<Value>(t).unwrap_or(json!(t));
        match v {
            Ok(t) => Ok(parse(&t)),
            Err(t) => Err(parse(&t)),
        }
    }
    fn start(&mut self) -> Result<String, String> {
        use std::process::Command;
        // the node runs as the service account: before it starts, what this command
        // wrote under backup.dir (the marker it reads, the base backup it prunes) is
        // given back to the owner of that directory (DEC-125); a refusal is reported
        // when the command ends
        let _ = ubos_node::upgrade::return_ownership(&self.target.dir);
        let Some(u) = &self.service else {
            return Ok("no service named: start the node now".into());
        };
        Self::run(Command::new("systemctl").args(["start", u]))?;
        let t0 = std::time::Instant::now();
        while !self.live() && t0.elapsed().as_secs() < 90 {
            std::thread::sleep(std::time::Duration::from_millis(300));
        }
        if self.live() {
            Ok(format!("{u} answers on {}", self.listen))
        } else {
            let _ = Self::run(Command::new("systemctl").args(["stop", u]));
            Err(format!(
                "{u} was started but does not answer on {} within 90 s",
                self.listen
            ))
        }
    }
    fn rollback(&mut self) -> Option<String> {
        if !std::mem::take(&mut self.installed) {
            return None;
        }
        let previous = self.previous();
        std::fs::copy(&previous, &self.exe)
            .ok()
            .map(|_| format!("the previous binary is back ({})", self.exe.display()))
    }
}

/// `upgrade --binary NEW [--service UNIT] [--last N]` (FR-OPS-034, DSN-NOD-633, -635): one
/// command — the steps of `ubos_node::upgrade`. `upgrade --status` prints the marker of an
/// upgrade that did not complete; `upgrade --clear` removes it after the restore of the
/// earlier version. The report is written under `backup.dir/reports/`.
fn upgrade_cmd(opt: &dyn Fn(&str) -> Option<String>, flag: &dyn Fn(&str) -> bool) -> i32 {
    use ubos_node::{backup, upgrade};
    let (cfg, file) = load(opt, flag);
    let file = file.unwrap_or_else(|| fail("upgrade --config FILE"));
    let target = backup::Target::required(&cfg)
        .unwrap_or_else(|e| fail(format!("an upgrade backs up first: {e}")));
    if flag("--status") {
        return match upgrade::pending(&target) {
            Some(m) => {
                print(&json!({"pending": m, "may_start": upgrade::may_start(&m)}));
                1
            }
            None => {
                print(&json!({"pending": null}));
                0
            }
        };
    }
    if flag("--clear") {
        return match upgrade::clear(&target) {
            Ok(m) => {
                print(&json!({"cleared": m}));
                0
            }
            Err(e) => {
                eprintln!("ubos-server upgrade --clear: {e}");
                1
            }
        };
    }
    let new = opt("--binary").unwrap_or_else(|| fail("upgrade --binary NEW"));
    let (url, _) = database(&cfg).unwrap_or_else(|| fail("upgrade needs database.url"));
    let mut steps = Installation {
        file,
        new: new.clone(),
        service: opt("--service"),
        last: opt("--last").unwrap_or_else(|| "1000".into()),
        url,
        listen: cfg
            .text("server.listen")
            .unwrap_or("127.0.0.1:8080")
            .to_string(),
        exe: std::env::current_exe().unwrap_or_else(|e| fail(e)),
        target: target.clone(),
        installed: false,
    };
    let point = format!(
        "pre-upgrade-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or_default()
    );
    let (ok, mut report) = upgrade::run(
        &upgrade::Plan {
            target: &target,
            from: ubos_node::VERSION,
            binary: &new,
            point: &point,
        },
        &mut steps,
    );
    report["service"] = json!(steps.service);
    let path = backup::write_report(&target, "upgrade", &report)
        .map(|p| p.display().to_string())
        .unwrap_or_default();
    report["report"] = json!(path);
    // the report and, after a failed step, the marker are the last things written: they
    // too go back to the service account (the owner of backup.dir; DEC-125)
    match upgrade::return_ownership(&target.dir) {
        Ok(o) => report["ownership"] = o,
        Err(e) => {
            report["ownership"] = json!({"error": e});
            eprintln!(
                "ubos-server upgrade: the ownership of what was written under {} was not returned to its owner ({e}); \
                 run `chown -R --reference={} {}` (INSTALL.md section 11)",
                target.dir.display(),
                target.dir.display(),
                target.dir.display()
            );
        }
    }
    print(&report);
    if !ok {
        eprintln!(
            "ubos-server upgrade: FAILED at the step `{}`: {}",
            report["failed_step"].as_str().unwrap_or("?"),
            report["error"].as_str().unwrap_or("")
        );
        if let Some(m) = upgrade::pending(&target) {
            eprintln!("ubos-server upgrade: {}", upgrade::explain(&m));
        } else {
            eprintln!("ubos-server upgrade: the deployment was not changed");
        }
    }
    if ok { 0 } else { 1 }
}

/// `drill [--point NAME] [--work DIR] [--port N] [--pg-bin DIR] [--last N] [--keep]`
/// (FR-OPS-023, DSN-NOD-622): a restore drill with a signed report; `--public-key` prints
/// the key the reports are signed with, `--check REPORT [--key HEX]` verifies one.
fn drill_cmd(opt: &dyn Fn(&str) -> Option<String>, flag: &dyn Fn(&str) -> bool) -> i32 {
    use ubos_node::{backup, drill};
    let (cfg, _) = load(opt, flag);
    let target = backup::Target::required(&cfg).unwrap_or_else(|e| fail(e));
    if let Some(f) = opt("--check") {
        let report: Value = serde_json::from_str(
            &std::fs::read_to_string(&f).unwrap_or_else(|e| fail(format!("{f}: {e}"))),
        )
        .unwrap_or_else(|e| fail(format!("{f}: {e}")));
        let key = opt("--key").unwrap_or_else(|| drill::public_key(&target));
        return match drill::check(&report, Some(&key)) {
            Ok(()) => {
                print(
                    &json!({"signature": "valid", "public_key": key, "ok": report["ok"],
                    "heads_equal": report["heads_equal"], "point": report["point"]}),
                );
                0
            }
            Err(e) => {
                eprintln!("ubos-server drill --check: {e}");
                1
            }
        };
    }
    if flag("--public-key") {
        println!("{}", drill::public_key(&target));
        return 0;
    }
    let (url, root) = database(&cfg).unwrap_or_else(|| fail("drill needs database.url"));
    let options = drill::Options {
        point: opt("--point"),
        work: opt("--work").map(Into::into),
        port: opt("--port").and_then(|p| p.parse().ok()),
        pg_bin: opt("--pg-bin"),
        last: opt("--last").and_then(|n| n.parse().ok()).unwrap_or(1000),
        keep: flag("--keep"),
        archive_wait_secs: opt("--archive-wait")
            .and_then(|n| n.parse().ok())
            .unwrap_or(120),
    };
    match drill::run(&cfg, &url, root, &options) {
        Ok(r) => {
            print(
                &json!({"ok": r["ok"], "point": r["point"], "vaes": r["vaes"], "branches": r["branches"],
                "heads_equal": r["heads_equal"], "mismatches": r["mismatches"], "seconds": r["seconds"],
                "public_key": r["signature"]["public_key"], "report": r["report_file"]}),
            );
            if r["ok"] == json!(true) { 0 } else { 1 }
        }
        Err(e) => {
            eprintln!("ubos-server drill: {e}");
            if let Some(d) = &e.details {
                print(d);
            }
            1
        }
    }
}

/// The fixtures of the `dev` preset for scenarios over UBTP (PH-1 step 18d, DEC-082): the
/// node clock starts at `dev.test_clock`, and `dev.connectors` registers connectors with
/// fixed responses. The configuration refuses both in the `server` preset.
fn dev_fixtures(cfg: &Config, node: Option<&ubos_node::Node>) {
    if let Some(t) = cfg.text("dev.test_clock") {
        ubos_node::clock::set(Some(t)).unwrap_or_else(|e| fail(e));
    }
    if let (Some(n), Some(spec)) = (node, cfg.text("dev.connectors")) {
        let v: Value = serde_json::from_str(spec).unwrap_or_else(|e| fail(e));
        for (name, ops) in v.as_object().into_iter().flatten() {
            let (ops, conn) = (ops.clone(), name.clone());
            n.services().connectors.register(
                name,
                Arc::new(
                    move |op: &str, _req: &Value, _s: &dyn ubos_dvm::host::Secrets| {
                        ops.get(op)
                            .or_else(|| ops.get("*"))
                            .cloned()
                            .ok_or_else(|| {
                                BpaError::new(
                                    "LOGIC.CONNECTOR_ERROR",
                                    format!("{conn} has no fixed response for {op}"),
                                )
                            })
                    },
                ),
            );
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    usage_gate(&args);
    let opt = |k: &str| {
        args.iter()
            .position(|a| a == k)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let flag = |k: &str| args.iter().any(|a| a == k);
    match args.first().map(String::as_str) {
        Some("genesis-verify") => {
            // the embedded genesis Buks verify against the trusted publisher key (CI)
            let mut bad = false;
            for b in ubos_node::genesis::embedded().unwrap_or_else(|e| fail(e)) {
                match b.verify() {
                    Ok(()) => println!("ok   {} {} {}", b.name(), b.version(), b.hash),
                    Err(e) => {
                        bad = true;
                        println!("FAIL {} {}: {e}", b.name(), b.version());
                    }
                }
            }
            std::process::exit(if bad { 1 } else { 0 });
        }
        Some("genesis-sign") => {
            // sign the embedded genesis manifests (development publisher key in PH-1)
            let seed = ubos_node::genesis::dev_publisher_seed();
            let dir = args
                .get(1)
                .cloned()
                .unwrap_or_else(|| "crates/ubos-node/genesis".into());
            for n in ["system", "ontology"] {
                let m = std::fs::read_to_string(format!("{dir}/{n}.json"))
                    .unwrap_or_else(|e| fail(format!("{dir}/{n}.json: {e}")));
                let sig = ubos_node::genesis::sign(&m, &seed).unwrap_or_else(|e| fail(e));
                std::fs::write(format!("{dir}/{n}.sig"), sig).unwrap_or_else(|e| fail(e));
                println!("signed {dir}/{n}.json");
            }
            return;
        }
        Some("config-schema") => {
            println!(
                "{}",
                serde_json::to_string_pretty(&ubos_node::config::schema()).unwrap_or_default()
            );
            return;
        }
        Some("check-config") => {
            let p = args
                .get(1)
                .cloned()
                .unwrap_or_else(|| fail("check-config FILE"));
            let text = std::fs::read_to_string(&p).unwrap_or_else(|e| fail(format!("{p}: {e}")));
            match Config::parse(&text) {
                Ok(c) => {
                    // the production preset: what the files and the environment show too
                    let findings = ubos_node::config::production_findings(&c);
                    if !findings.is_empty() {
                        eprintln!("{p}: the configuration is invalid for the production preset:");
                        for f in &findings {
                            eprintln!("  {f}");
                        }
                        std::process::exit(2)
                    }
                    println!("{p}: valid ({})", c.hash())
                }
                Err(e) => {
                    eprintln!("{p}: the configuration is invalid:");
                    report_invalid(&e);
                    std::process::exit(2)
                }
            }
            return;
        }
        Some("diagnostics") => {
            // the offline part of a diagnostic bundle, for a node that does not start
            // (DSN-NOD-615); the running node serves the full bundle at
            // POST /api/v1/admin/diagnostics
            let started = std::time::Instant::now();
            let (cfg, file) = load(&opt, &flag);
            let mut m = serde_json::Map::new();
            m.insert("versions".into(), ubos_node::diagnostics::versions());
            m.insert("host".into(), ubos_node::diagnostics::host());
            m.insert(
                "configuration".into(),
                json!({"file": file.as_ref().map(|f| f.display().to_string()),
                "hash": cfg.hash(), "values": cfg.values()}),
            );
            if let Some(url) = cfg.text("database.url") {
                match ubos_node::config::resolve(url) {
                    Ok(url) => {
                        m.insert(
                            "prerequisites".into(),
                            json!(ubos_node::Node::prerequisites(&url, ubos_node::EXTENSIONS)),
                        );
                        m.insert(
                            "database".into(),
                            match ubos_node::db::Db::owner(&url) {
                                Ok(db) => ubos_node::diagnostics::database(&db),
                                Err(e) => json!({"error": e.to_string()}),
                            },
                        );
                    }
                    Err(e) => {
                        m.insert("database".into(), json!({"error": e.to_string()}));
                    }
                }
            }
            let bundle = ubos_node::diagnostics::finish(
                m,
                &ubos_node::config::secret_values(&cfg),
                "offline",
                started,
            );
            let text = serde_json::to_string_pretty(&bundle).unwrap_or_default() + "\n";
            match opt("--out") {
                Some(p) => {
                    std::fs::write(&p, text).unwrap_or_else(|e| fail(format!("{p}: {e}")));
                    eprintln!(
                        "diagnostic bundle written to {p} ({} ms, {} redactions)",
                        bundle["manifest"]["duration_ms"], bundle["manifest"]["redactions"]
                    );
                }
                None => print!("{text}"),
            }
            return;
        }
        Some("version") => {
            println!("ubos-server {}", ubos_node::VERSION);
            return;
        }
        Some("metrics-catalogue") => {
            // every metric the node exports (NR-OBS-002, DSN-NOD-617)
            print(&ubos_node::metrics::catalogue());
            return;
        }
        Some("migrate") => {
            let (cfg, _) = load(&opt, &flag);
            let (url, _) = database(&cfg).unwrap_or_else(|| fail("migrate needs database.url"));
            ubos_dvm::store::PgBackend::migrate(&url).unwrap_or_else(|e| fail(e));
            println!("migrations applied");
            return;
        }
        Some("backup") => std::process::exit(backup_cmd(&args, &opt, &flag)),
        Some("restore") => std::process::exit(restore_cmd(&opt, &flag)),
        Some("verify") => std::process::exit(verify_cmd(&opt, &flag)),
        Some("upgrade") => std::process::exit(upgrade_cmd(&opt, &flag)),
        Some("drill") => std::process::exit(drill_cmd(&opt, &flag)),
        Some("bootstrap") => {
            let (cfg, file) = load(&opt, &flag);
            if Preset::of(&cfg) == Preset::Production {
                production_gate(&cfg, &args, file.is_some());
            }
            dev_fixtures(&cfg, None);
            std::process::exit(bootstrap(&cfg, classes(&opt), flag("--new-invitation")));
        }
        _ => {}
    }
    let (cfg, file) = load(&opt, &flag);
    let listen: std::net::SocketAddr = cfg
        .text("server.listen")
        .unwrap_or("127.0.0.1:8080")
        .parse()
        .unwrap_or_else(|e| fail(format!("server.listen: {e}")));
    let preset = Preset::of(&cfg);
    if preset == Preset::Production {
        production_gate(&cfg, &args, file.is_some());
    }
    pending_upgrade_gate(&cfg);
    let tenant = cfg.text("server.tenant").unwrap_or("acme").to_string();
    let authority = cfg.text("server.vae").unwrap_or("acme").to_string();
    let classes = classes(&opt);
    let access = access_of(&cfg);
    let server = match database(&cfg) {
        None => {
            let events = Arc::new(MemEventLog::default());
            let jobs = Arc::new(MemJobQueue::default());
            let (ev, jb) = (events.clone(), jobs.clone());
            let handle = VaeHandle::spawn(move || {
                let mut v = memory_vae_with(None, Some(ev), Some(jb))?;
                ubos_node::genesis::install_all(&mut v)?;
                if let Some(c) = classes {
                    ubos_node::genesis::check_project_classes(&c)?;
                    let mut g = json!({"classes": c["classes"]});
                    if let Some(vt) = c.get("value_types").filter(|v| !v.is_null()) {
                        g["value_types"] = vt.clone();
                    }
                    v.call("load_genesis", &g)?;
                    first_policy(&mut v, access)?;
                    genesis_branches(&mut |op, input| v.call(op, input), &c)?;
                }
                Ok(v)
            })
            .unwrap_or_else(|e| fail(e));
            let identity = ubos_node::identity::Identity::memory(&tenant, &authority)
                .unwrap_or_else(|e| fail(e));
            Server::single_with(
                handle,
                Arc::new(identity),
                Some(events),
                Some(jobs),
                preset,
                &tenant,
                &authority,
            )
        }
        Some((url, root)) => {
            let node = ubos_node::Node::connect_with_root(&url, root).unwrap_or_else(|e| fail(e));
            dev_fixtures(&cfg, Some(&node));
            match ensure_tenant(&node, &tenant, &authority, classes.as_ref(), None, access) {
                Ok(r) => {
                    let created = r["steps"].as_array().is_some_and(|a| {
                        a.iter()
                            .any(|x| x["step"] == "register" && x["status"] == "done")
                    });
                    if created {
                        eprintln!("tenant {tenant} with VAE {authority} created");
                    }
                }
                Err(e) => fail(e),
            }
            Server::new(
                Box::new(NodeVaes(Arc::new(node))),
                preset,
                &tenant,
                &authority,
            )
        }
    };
    server.set_access(access);
    let who = format!(
        "start:{}",
        std::env::var("USER").unwrap_or_else(|_| "operator".into())
    );
    let cfg_tls = (
        cfg.text("tls.certificate").map(str::to_string),
        cfg.text("tls.key").map(str::to_string),
    );
    let metrics_listen: Option<std::net::SocketAddr> = cfg
        .text("telemetry.metrics_listen")
        .and_then(|a| a.parse().ok());
    if let Err(e) = server.configure(cfg, file.clone(), &who) {
        fail(e);
    }
    // the first administrator of the default tenant in development (`--admin` or
    // `UBOS_ADMIN`), when the username is free; a server is bootstrapped instead
    if let Some(a) = opt("--admin").or_else(|| std::env::var("UBOS_ADMIN").ok()) {
        let Some((user, password)) = a.split_once(':') else {
            fail("--admin takes USERNAME:PASSWORD")
        };
        match server
            .identity(&tenant)
            .and_then(|id| id.bootstrap_admin(user, password))
        {
            Ok(Some(did)) => eprintln!("administrator {user} created as {did}"),
            Ok(None) => eprintln!("administrator {user} exists"),
            Err(e) => fail(e),
        }
    }
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("runtime");
    ubos_node::metrics::mark_started();
    // TLS 1.3 on the endpoint when the configuration names a certificate (always in the
    // production preset, DSN-NOD-608)
    let tls = match (cfg_tls.0.as_deref(), cfg_tls.1.as_deref()) {
        (Some(c), Some(k)) => Some(
            ubos_node::tls::Live::open(std::path::Path::new(c), std::path::Path::new(k))
                .unwrap_or_else(|e| fail(format!("tls: {}", e.message))),
        ),
        _ => None,
    };
    if let Some(addr) = metrics_listen {
        let m = server.clone();
        rt.spawn(async move {
            if let Err(e) = m.serve_metrics(addr).await {
                eprintln!("ubos-server: the metrics listener on {addr}: {e}");
                std::process::exit(1)
            }
        });
    }
    // SIGHUP reads the configuration file again (DSN-NOD-604)
    if file.is_some() {
        let s2 = server.clone();
        let tls2 = tls.clone();
        rt.spawn(async move {
            let Ok(mut hup) = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::hangup()) else {
                return;
            };
            while hup.recv().await.is_some() {
                let who = format!("sighup:{}", std::env::var("USER").unwrap_or_else(|_| "operator".into()));
                let s3 = s2.clone();
                // a renewed certificate is served from the next connection on
                if let Some(t) = &tls2 {
                    match t.reload() {
                        Ok(()) => eprintln!("ubos-server: the certificate and key are read again"),
                        Err(e) => eprintln!("ubos-server: the certificate in use stays: {}", e.message),
                    }
                }
                let r = tokio::task::spawn_blocking(move || s3.reload(&who)).await;
                match r {
                    Ok(Ok(v)) => eprintln!("ubos-server: configuration {} applied; restart required for {}", v["hash"], v["restart_required"]),
                    Ok(Err(e)) => {
                        eprintln!("ubos-server: the configuration file is invalid; the running configuration stays:");
                        report_invalid(&e);
                    }
                    Err(e) => eprintln!("ubos-server: reload: {e}"),
                }
            }
        });
    }
    eprintln!(
        "ubos-server {} listening on {listen} ({} preset, {}, grants: {})",
        ubos_node::VERSION,
        format!("{preset:?}").to_lowercase(),
        if tls.is_some() {
            "TLS 1.3"
        } else {
            "plain HTTP"
        },
        match access {
            Access::Open =>
                "open — a principal without grants is unrestricted where no policy exists",
            Access::Policy => "computed from the policy set",
        }
    );
    if preset == Preset::Dev {
        // FR-OPS-014: a Server in the dev preset says so
        eprintln!(
            "ubos-server: the dev preset is for development: unrestricted credentials and a test clock"
        );
    }
    let served = match tls {
        Some(t) => rt.block_on(server.serve_tls(listen, t)),
        None => rt.block_on(server.serve(listen)),
    };
    if let Err(e) = served {
        fail(e);
    }
}

//! Restore drills (PH-3 step 6, DEC-124; FR-OPS-023, MET-OPS-022, DSN-NOD-622).
//!
//! A drill proves that the backups restore: one command creates a restore point with the
//! heads of every VAE recorded, restores the newest base backup and the archived WAL to
//! that point into a **new data directory**, starts a PostgreSQL instance of its own on
//! it — on the loopback interface and another port, the serving database is not touched —
//! compares the head of every branch of every VAE with the recorded one, runs the DVM
//! root verifier and the index check over the last commits ([`crate::backup::verify`]),
//! stops the instance and removes the directory. The result is a signed report under
//! `backup.dir/reports/`.
//!
//! **Signature.** The report carries `signature: {alg: "ed25519", public_key,
//! content_hash, value}`: the content identifier of the report without its signature,
//! signed with a key derived from the backup key ([`crate::backup::Target::report_seed`]).
//! `ubos-server drill --public-key` prints the public key once; `ubos-server drill
//! --check FILE [--key HEX]` verifies a report against it.

use crate::backup::{self, Stop, Target};
use crate::config::Config;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use ubos_dvm::crypto;
use ubos_dvm::types::{BpaError, content_id};

fn fail(m: impl Into<String>) -> BpaError {
    BpaError::new("NOD.STORAGE_UNAVAILABLE", m.into())
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) || !s.is_ascii() {
        return None;
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok())
        .collect()
}

const DOMAIN: &str = "ubos.drill.report.v1";

fn signed_bytes(report: &Value) -> Result<(String, Vec<u8>), BpaError> {
    let mut body = report.clone();
    if let Some(o) = body.as_object_mut() {
        o.remove("signature");
    }
    let hash = content_id("ubos.chunk.v1", &body)?;
    let msg = format!("{DOMAIN}\n{hash}").into_bytes();
    Ok((hash, msg))
}

/// A report in the canonical encoding the signature is computed over, which has integers
/// only: a number with a fraction becomes its decimal text.
fn plain(mut v: Value) -> Value {
    fn walk(v: &mut Value) {
        match v {
            Value::Number(n) if n.as_i64().is_none() && n.as_u64().is_none() => {
                *v = Value::String(n.to_string())
            }
            Value::Array(a) => a.iter_mut().for_each(walk),
            Value::Object(o) => o.values_mut().for_each(walk),
            _ => {}
        }
    }
    walk(&mut v);
    v
}

/// The public key reports of a backup target are signed with (64 hexadecimal digits).
pub fn public_key(target: &Target) -> String {
    hex(&crypto::ed25519_public(&target.report_seed()))
}

/// Sign a report: adds `signature`.
pub fn sign(target: &Target, mut report: Value) -> Result<Value, BpaError> {
    let (hash, msg) = signed_bytes(&report)?;
    let seed = target.report_seed();
    report["signature"] = json!({"alg": "ed25519", "public_key": public_key(target),
        "content_hash": hash, "value": hex(&crypto::ed25519_sign(&seed, &msg))});
    Ok(report)
}

/// Check the signature of a report against the key it names, and against `expected` (the
/// public key the operator keeps) when given. A changed report, a signature of another
/// key and a report without a signature are refused.
pub fn check(report: &Value, expected: Option<&str>) -> Result<(), BpaError> {
    let bad = |m: &str| BpaError::new("PROOF.VERIFICATION_FAILED", m);
    let sig = &report["signature"];
    let public = sig["public_key"]
        .as_str()
        .ok_or_else(|| bad("the report carries no signature"))?;
    if expected.is_some_and(|e| !e.eq_ignore_ascii_case(public)) {
        return Err(bad("the report is signed with another key"));
    }
    let pk: [u8; 32] = unhex(public)
        .and_then(|b| b.try_into().ok())
        .ok_or_else(|| bad("the public key is 64 hexadecimal digits"))?;
    let value: [u8; 64] = sig["value"]
        .as_str()
        .and_then(unhex)
        .and_then(|b| b.try_into().ok())
        .ok_or_else(|| bad("the signature is 128 hexadecimal digits"))?;
    let (hash, msg) = signed_bytes(report)?;
    if sig["content_hash"] != json!(hash) || !crypto::ed25519_verify(&pk, &msg, &value) {
        return Err(bad(
            "the signature does not fit the report: it was changed after signing",
        ));
    }
    Ok(())
}

/// A connection string pointed at another server: `host` and `port` replaced, everything
/// else kept (both the `key=value` and the `postgres://` forms).
pub fn with_endpoint(url: &str, host: &str, port: u16) -> String {
    if let Some((scheme, rest)) = url.split_once("://") {
        let (authority, tail) = match rest.find(['/', '?']) {
            Some(i) => rest.split_at(i),
            None => (rest, ""),
        };
        let user = authority.rsplit_once('@').map(|x| x.0);
        return match user {
            Some(u) => format!("{scheme}://{u}@{host}:{port}{tail}"),
            None => format!("{scheme}://{host}:{port}{tail}"),
        };
    }
    let mut parts: Vec<String> = url
        .split_whitespace()
        .filter(|p| {
            !["host=", "hostaddr=", "port="]
                .iter()
                .any(|k| p.starts_with(k))
        })
        .map(str::to_string)
        .collect();
    parts.insert(0, format!("port={port}"));
    parts.insert(0, format!("host={host}"));
    parts.join(" ")
}

/// The directory of the PostgreSQL server binaries (`pg_ctl`): the one given, `pg_config
/// --bindir`, the newest `/usr/lib/postgresql/<version>/bin`, or the `PATH`.
pub fn pg_bin(explicit: Option<&str>) -> Option<PathBuf> {
    let has = |d: &Path| d.join("pg_ctl").exists();
    if let Some(d) = explicit {
        return Some(PathBuf::from(d)).filter(|d| has(d));
    }
    if let Ok(o) = std::process::Command::new("pg_config")
        .arg("--bindir")
        .output()
    {
        let d = PathBuf::from(String::from_utf8_lossy(&o.stdout).trim());
        if o.status.success() && has(&d) {
            return Some(d);
        }
    }
    let mut found: Vec<PathBuf> = std::fs::read_dir("/usr/lib/postgresql")
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok().map(|e| e.path().join("bin")))
        .filter(|d| has(d))
        .collect();
    found.sort();
    if let Some(d) = found.pop() {
        return Some(d);
    }
    std::env::var_os("PATH").and_then(|p| std::env::split_paths(&p).find(|d| has(d)))
}

fn free_port() -> Result<u16, BpaError> {
    std::net::TcpListener::bind("127.0.0.1:0")
        .and_then(|l| l.local_addr())
        .map(|a| a.port())
        .map_err(|e| fail(format!("no free port: {e}")))
}

/// The options of a drill.
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// An existing restore point to drill; a new one (`drill-<time>`) when `None`.
    pub point: Option<String>,
    /// The parent of the data directory of the restore (default: `backup.dir`).
    pub work: Option<PathBuf>,
    /// The port of the restored instance (default: a free one).
    pub port: Option<u16>,
    /// The directory of `pg_ctl` (default: found, see [`pg_bin`]).
    pub pg_bin: Option<String>,
    /// How many commits of `main` per VAE the verifiers check (default 1,000).
    pub last: u64,
    /// Keep the restored instance running and its directory (to look at it).
    pub keep: bool,
    /// Seconds to wait for the WAL segment of the point to reach the archive.
    pub archive_wait_secs: u64,
}

/// Run a restore drill; the signed report (also written under `backup.dir/reports/`,
/// its path in `report_file`). `ok` is true when every recorded head equals the restored
/// one and the verifiers found nothing.
pub fn run(cfg: &Config, url: &str, root: [u8; 32], opt: &Options) -> Result<Value, BpaError> {
    let target = Target::required(cfg)?;
    let started = std::time::Instant::now();
    let bin = pg_bin(opt.pg_bin.as_deref()).ok_or_else(|| {
        fail("the PostgreSQL server binaries (pg_ctl) were not found: pass --pg-bin DIR")
    })?;
    let mut steps: Vec<Value> = Vec::new();
    // 1. the point: the heads recorded at it are what the restore must show
    let name = match &opt.point {
        Some(p) => p.clone(),
        None => {
            let db = crate::db::Db::owner(url)?;
            let name = format!(
                "drill-{}",
                chrono::DateTime::<chrono::Utc>::from(std::time::SystemTime::now())
                    .format("%Y%m%dT%H%M%SZ")
            );
            let p = backup::restore_point(&db, &target, &name)?;
            let switched = backup::switch_wal(&db);
            steps.push(
                json!({"step": "restore point", "ok": true, "detail": p, "wal_switched": switched}),
            );
            name
        }
    };
    let point = backup::points(&target)?
        .into_iter()
        .rev()
        .find(|p| p["name"] == json!(name))
        .ok_or_else(|| BpaError::new("IAM.NOT_FOUND", format!("no restore point {name}")))?;
    let wal = point["wal_file"].as_str().unwrap_or_default().to_string();
    let wait = if opt.archive_wait_secs == 0 {
        120
    } else {
        opt.archive_wait_secs
    };
    let archived = backup::wait_archived(&target, &wal, wait);
    steps.push(json!({"step": "wal archived", "ok": archived, "detail": wal}));
    if !archived {
        return Err(fail(format!(
            "the WAL segment {wal} of the point {name} did not reach the archive within {wait} s: check archive_command and the self-check `wal archive`"
        )));
    }
    // 2. the restore into a directory of its own
    let stamp = chrono::DateTime::<chrono::Utc>::from(std::time::SystemTime::now())
        .format("%Y%m%dT%H%M%S%3fZ")
        .to_string();
    let parent = opt.work.clone().unwrap_or_else(|| target.dir.clone());
    let into = parent.join(format!("drill-{stamp}"));
    let port = match opt.port {
        Some(p) => p,
        None => free_port()?,
    };
    let prepared = backup::prepare_restore(&target, &Stop::Point(name.clone()), &into, port, None)?;
    steps.push(json!({"step": "restore prepared", "ok": true,
        "detail": {"base_backup": prepared["base_backup"], "wal_staged": prepared["wal_staged"],
            "data_directory": prepared["data_directory"], "port": port}}));
    let log = PathBuf::from(format!("{}.log", into.display()));
    let cleanup = |keep: bool| {
        if keep {
            return;
        }
        let _ = std::process::Command::new(bin.join("pg_ctl"))
            .arg("-D")
            .arg(&into)
            .args(["-m", "immediate", "-w", "stop"])
            .output();
        let _ = std::fs::remove_dir_all(&into);
        let _ = std::fs::remove_dir_all(format!("{}.wal", into.display()));
        let _ = std::fs::remove_file(&log);
    };
    // 3. an instance of its own: the loopback interface only, no Unix socket
    let out = std::process::Command::new(bin.join("pg_ctl"))
        .arg("-D")
        .arg(&into)
        .arg("-l")
        .arg(&log)
        .arg("-o")
        .arg(format!(
            "-p {port} -c listen_addresses=127.0.0.1 -c unix_socket_directories='' -c archive_mode=off -c shared_buffers=128MB"
        ))
        .args(["-w", "-t", "600", "start"])
        .output()
        .map_err(|e| fail(format!("pg_ctl: {e}")))?;
    if !out.status.success() {
        let tail = std::fs::read_to_string(&log).unwrap_or_default();
        let tail: String = tail
            .lines()
            .rev()
            .take(12)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join("\n");
        cleanup(opt.keep);
        return Err(fail(format!(
            "the restored instance did not start: {}{}\n{tail}",
            String::from_utf8_lossy(&out.stdout).trim(),
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    let restored = with_endpoint(url, "127.0.0.1", port);
    let result = (|| -> Result<Value, BpaError> {
        // recovery ends at the point and the instance is promoted
        let t0 = std::time::Instant::now();
        loop {
            let up = crate::db::Db::owner(&restored).and_then(|db| {
                db.query("SELECT pg_is_in_recovery() AS r", &[])
                    .map(|r| r.first().is_some_and(|x| x["r"] == json!(false)))
            });
            if matches!(up, Ok(true)) {
                break;
            }
            if t0.elapsed().as_secs() > 600 {
                return Err(fail(format!(
                    "the restored instance did not finish recovery in 10 minutes: {}",
                    up.err().map(|e| e.to_string()).unwrap_or_default()
                )));
            }
            std::thread::sleep(std::time::Duration::from_millis(300));
        }
        steps.push(json!({"step": "restored instance", "ok": true,
            "detail": format!("recovered to {name} and promoted on 127.0.0.1:{port}")}));
        let last = if opt.last == 0 { 1000 } else { opt.last };
        backup::verify(&restored, root, Some(&point["heads"]), last)
    })();
    cleanup(opt.keep);
    let v = result?;
    let ok = v["ok"] == json!(true) && v["heads_equal"] == json!(true);
    let branches = point["heads"].as_array().map_or(0, Vec::len);
    let mut vaes: Vec<String> = point["heads"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|h| {
            format!(
                "{}/{}",
                h["tenant"].as_str().unwrap_or(""),
                h["vae"].as_str().unwrap_or("")
            )
        })
        .collect();
    vaes.sort();
    vaes.dedup();
    steps.push(
        json!({"step": "heads compared", "ok": v["heads_equal"] == json!(true),
        "detail": format!("{} of {branches} branch heads equal the recorded ones",
            branches - v["mismatches"].as_array().map_or(0, Vec::len))}),
    );
    steps.push(
        json!({"step": "roots and indexes verified", "ok": v["ok"] == json!(true),
        "detail": v["checks"]}),
    );
    let report = json!({
        "kind": "restore-drill", "ok": ok, "point": name, "point_at": point["at"],
        "ubos_server": crate::VERSION,
        "isolated": {"data_directory": into.display().to_string(), "port": port, "kept": opt.keep},
        "vaes": vaes.len(), "branches": branches, "heads_equal": v["heads_equal"],
        "mismatches": v["mismatches"], "recorded_heads": point["heads"], "restored_heads": v["heads"],
        "checks": v["checks"], "steps": steps, "verified_at": v["verified_at"],
        "seconds": started.elapsed().as_secs(),
    });
    let mut report = sign(&target, plain(report))?;
    let path = backup::write_report(&target, "drill", &report)?;
    report["report_file"] = json!(path.display().to_string());
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(dir: &Path, key: &str) -> Target {
        let k = dir.join("backup.key");
        std::fs::write(&k, key).expect("key");
        let cfg = Config::parse(&format!(
            "version = 1\n[server]\npreset = \"dev\"\n[backup]\ndir = \"{}\"\nkey = \"file:{}\"\n",
            dir.display(),
            k.display()
        ))
        .expect("config");
        Target::required(&cfg).expect("target")
    }

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ubos-drill-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("dir");
        d
    }

    #[test]
    fn a_signed_report_verifies_and_a_changed_one_does_not() {
        let d = scratch("sign");
        let t = target(&d, &"11".repeat(32));
        let report = sign(
            &t,
            json!({"kind": "restore-drill", "ok": true, "heads_equal": true,
            "recorded_heads": [{"tenant": "acme", "vae": "acme", "branch": "main", "root": "ab"}]}),
        )
        .expect("sign");
        assert_eq!(report["signature"]["alg"], "ed25519");
        check(&report, None).expect("the report verifies");
        // the durations of the verifiers are numbers with a fraction: they are signed as text
        let timed = plain(json!({"ok": true, "checks": [{"seconds": 1.25, "commits": 7}]}));
        assert_eq!(timed["checks"][0], json!({"seconds": "1.25", "commits": 7}));
        check(&sign(&t, timed).expect("sign"), None).expect("verifies");
        check(&report, Some(&public_key(&t))).expect("against the operator's key");
        // a report whose result was edited
        let mut forged = report.clone();
        forged["recorded_heads"][0]["root"] = json!("cd");
        assert_eq!(
            check(&forged, None).expect_err("changed").code,
            "PROOF.VERIFICATION_FAILED"
        );
        // a report signed with the key of another backup target
        let d2 = scratch("sign2");
        let other = target(&d2, &"22".repeat(32));
        let theirs = sign(&other, json!({"kind": "restore-drill", "ok": true})).expect("sign");
        check(&theirs, None).expect("self-consistent");
        assert!(check(&theirs, Some(&public_key(&t))).is_err());
        // no signature
        assert!(check(&json!({"ok": true}), None).is_err());
        let _ = std::fs::remove_dir_all(d);
        let _ = std::fs::remove_dir_all(d2);
    }

    #[test]
    fn a_connection_string_is_pointed_at_the_restored_instance() {
        assert_eq!(
            with_endpoint(
                "host=db.internal port=5432 user=ubos dbname=ubos password=x",
                "127.0.0.1",
                5544
            ),
            "host=127.0.0.1 port=5544 user=ubos dbname=ubos password=x"
        );
        assert_eq!(
            with_endpoint("user=ubos dbname=ubos", "127.0.0.1", 1),
            "host=127.0.0.1 port=1 user=ubos dbname=ubos"
        );
        assert_eq!(
            with_endpoint(
                "postgres://ubos:pw@db:5432/ubos?sslmode=disable",
                "127.0.0.1",
                5544
            ),
            "postgres://ubos:pw@127.0.0.1:5544/ubos?sslmode=disable"
        );
        assert_eq!(
            with_endpoint("postgres://localhost/ubos", "127.0.0.1", 7),
            "postgres://127.0.0.1:7/ubos"
        );
    }
}

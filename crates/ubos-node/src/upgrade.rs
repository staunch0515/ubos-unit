//! The in-place upgrade of a single-node Server (PH-3 step 6, DEC-124; FR-OPS-034,
//! DSN-NOD-633, DSN-NOD-635; VER-FAULT-2110).
//!
//! `ubos-server upgrade --binary NEW [--service UNIT]` runs [`run`] with the steps of the
//! running installation ([`Steps`]):
//!
//! 1. the new binary answers `version` and accepts the configuration;
//! 2. a base backup;
//! 3. the node is stopped, then a restore point records the heads of every VAE — nothing
//!    commits after it — and its WAL segment is pushed to the archive;
//! 4. the storage migrations, applied by the new binary;
//! 5. the new binary is installed (the earlier one kept beside it as `.previous`);
//! 6. the heads of every VAE are compared with the recorded ones and the DVM roots of the
//!    last commits verified, by the new binary, while the node is still stopped;
//! 7. the node is started and must answer.
//!
//! **The marker.** Before the node is stopped the command writes
//! `backup.dir/upgrade.pending.json` (`{from, to, point, step, …}`) and moves it on with
//! every step; it removes it when step 7 has passed. A step that fails leaves the marker
//! with `state: "failed"`; a command that is killed leaves it at the step it was in. A
//! node finds the marker when it starts and **refuses to serve** unless the marker says
//! the upgrade reached the start of the new version: a half-upgraded deployment is never
//! served by mistake, and the error names the restore point to return to.
//!
//! **Return to the earlier version.** A failed step never leaves the deployment
//! unrecoverable: the earlier binary is put back when the new one was installed, and the
//! database is restored to the point of step 3 by the restore of DSN-NOD-620 (runbook
//! RB-12 of the installation guide). After the restore, `ubos-server upgrade --clear`
//! removes the marker and the earlier version starts.
//!
//! **Ownership.** The command is run by root (it stops and starts the service and replaces
//! the binary), so what it writes under `backup.dir` — the base backup, the restore point,
//! the marker, the report — would belong to root, and the service account could not read
//! or prune it. [`return_ownership`] gives every entry the command wrote back to the
//! account that owns `backup.dir` (the service account of the installation guide): before
//! the node is started and again when the command ends, also after a failed step. The
//! installed binary and the kept `.previous` take the owner of the binary they replace
//! ([`same_owner`]). Run by the service account itself, the command changes nothing
//! (DEC-125).

use crate::backup::Target;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use ubos_dvm::types::BpaError;

/// The file name of the marker under `backup.dir`.
pub const MARKER: &str = "upgrade.pending.json";

/// The path of the marker of a backup target.
pub fn marker_path(target: &Target) -> PathBuf {
    target.dir.join(MARKER)
}

/// The marker of an upgrade that has not completed, if any. A marker that cannot be read
/// counts as one (`{state: "unreadable"}`): the node must not start on a guess.
pub fn pending(target: &Target) -> Option<Value> {
    let p = marker_path(target);
    if !p.exists() {
        return None;
    }
    Some(
        std::fs::read(&p)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_else(|| json!({"state": "unreadable", "file": p.display().to_string()})),
    )
}

fn write_marker(target: &Target, m: &Value) -> Result<(), String> {
    let p = marker_path(target);
    let tmp = p.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(m).unwrap_or_default())
        .and_then(|_| std::fs::rename(&tmp, &p))
        .map_err(|e| format!("{}: {e}", p.display()))
}

/// Remove the marker (after the restore of the earlier version, or when the operator
/// decides to go on); the marker that was there.
pub fn clear(target: &Target) -> Result<Option<Value>, BpaError> {
    let m = pending(target);
    if m.is_some() {
        let p = marker_path(target);
        std::fs::remove_file(&p).map_err(|e| {
            BpaError::new("NOD.STORAGE_UNAVAILABLE", format!("{}: {e}", p.display()))
        })?;
    }
    Ok(m)
}

/// The owner (user, group) of a file or directory.
fn owner(p: &Path) -> Result<(u32, u32), String> {
    use std::os::unix::fs::MetadataExt;
    std::fs::symlink_metadata(p)
        .map(|m| (m.uid(), m.gid()))
        .map_err(|e| format!("{}: {e}", p.display()))
}

/// The user this process writes files as under `dir`: the owner of a file it creates there.
fn writer(dir: &Path) -> Result<u32, String> {
    let probe = dir.join(format!(".owner-probe-{}", std::process::id()));
    std::fs::write(&probe, b"").map_err(|e| format!("{}: {e}", probe.display()))?;
    let uid = owner(&probe).map(|(uid, _)| uid);
    let _ = std::fs::remove_file(&probe);
    uid
}

/// The entries below `dir` that belong to the user `writer`, deepest last; symbolic links
/// are listed, not followed.
pub fn owned_by(dir: &Path, writer: u32) -> Result<Vec<PathBuf>, String> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let entries = std::fs::read_dir(&d).map_err(|e| format!("{}: {e}", d.display()))?;
        for entry in entries {
            let p = entry.map_err(|e| format!("{}: {e}", d.display()))?.path();
            let meta =
                std::fs::symlink_metadata(&p).map_err(|e| format!("{}: {e}", p.display()))?;
            if std::os::unix::fs::MetadataExt::uid(&meta) == writer {
                out.push(p.clone());
            }
            if meta.is_dir() {
                stack.push(p);
            }
        }
    }
    out.sort();
    Ok(out)
}

/// Give what this command wrote under `dir` back to the account that owns `dir` — the
/// service account, which must read, prune and add to the backups after the upgrade:
/// every entry below `dir` that belongs to the user of this process gets the user and
/// the group of `dir`. Entries of other users (the WAL archive PostgreSQL writes) are not
/// touched. Nothing happens when the command runs as the owner of `dir`. The result
/// names the owner and the number of entries changed.
pub fn return_ownership(dir: &Path) -> Result<Value, String> {
    let (uid, gid) = owner(dir)?;
    let me = writer(dir)?;
    return_ownership_from(dir, me, (uid, gid), &mut |p, uid, gid| {
        std::os::unix::fs::lchown(p, Some(uid), Some(gid))
    })
}

/// [`return_ownership`] with the writing user, the owner and the change given.
fn return_ownership_from(
    dir: &Path,
    writer: u32,
    (uid, gid): (u32, u32),
    change: &mut dyn FnMut(&Path, u32, u32) -> std::io::Result<()>,
) -> Result<Value, String> {
    let mut changed = 0;
    if writer != uid {
        for p in owned_by(dir, writer)? {
            change(&p, uid, gid).map_err(|e| format!("{}: {e}", p.display()))?;
            changed += 1;
        }
    }
    Ok(json!({"dir": dir.display().to_string(), "uid": uid, "gid": gid, "changed": changed}))
}

/// Give `file` the owner (user and group) of `like`: the installed binary and the kept
/// earlier one belong to whoever owned the binary they replace. Nothing happens when the
/// owners are the same already.
pub fn same_owner(file: &Path, like: (u32, u32)) -> Result<(), String> {
    if owner(file)? == like {
        return Ok(());
    }
    std::os::unix::fs::chown(file, Some(like.0), Some(like.1))
        .map_err(|e| format!("{}: {e}", file.display()))
}

/// The owner (user, group) of a file, for [`same_owner`].
pub fn owner_of(file: &Path) -> Result<(u32, u32), String> {
    owner(file)
}

/// Whether a node may start with this marker: only when the upgrade had reached the start
/// of the new version (the node is that new version being started).
pub fn may_start(marker: &Value) -> bool {
    marker["state"] == "running" && marker["step"] == "start"
}

/// What the operator reads when a node refuses to start, or an upgrade to begin, because
/// of a marker.
pub fn explain(marker: &Value) -> String {
    let point = marker["point"]
        .as_str()
        .unwrap_or("(none: the node was not stopped yet)");
    format!(
        "an upgrade from {} to {} did not complete (state {}, step {}{}). The node does not start in this state. \
         Return to the earlier version: put the earlier binary back if the new one was installed, restore the \
         database to the restore point {point} and verify it (runbook RB-12 in INSTALL.md), then run \
         `ubos-server upgrade --clear --config FILE` and start the node.",
        marker["from"].as_str().unwrap_or("?"),
        marker["to"].as_str().unwrap_or("?"),
        marker["state"].as_str().unwrap_or("?"),
        marker["step"].as_str().unwrap_or("?"),
        marker["error"]
            .as_str()
            .map(|e| format!(": {e}"))
            .unwrap_or_default(),
    )
}

/// The steps of an upgrade on the running installation; the tests give their own.
pub trait Steps {
    /// The version the new binary reports.
    fn new_version(&mut self) -> Result<String, String>;
    /// The new binary accepts the configuration.
    fn check_configuration(&mut self) -> Result<String, String>;
    /// A base backup; its identifier.
    fn base_backup(&mut self) -> Result<Value, String>;
    /// Stop the node (or find it stopped).
    fn stop(&mut self) -> Result<String, String>;
    /// Create the restore point `name` with the heads recorded and push it to the archive.
    fn restore_point(&mut self, name: &str) -> Result<Value, String>;
    /// Apply the storage migrations with the new binary.
    fn migrate(&mut self) -> Result<String, String>;
    /// Install the new binary, keeping the earlier one.
    fn install(&mut self) -> Result<String, String>;
    /// Compare the heads with those of the point and verify the roots, with the new binary.
    fn verify(&mut self, point: &str) -> Result<Value, Value>;
    /// Start the node; it must answer.
    fn start(&mut self) -> Result<String, String>;
    /// Put the earlier binary back; `None` when the new one was not installed.
    fn rollback(&mut self) -> Option<String>;
}

/// What an upgrade is told.
pub struct Plan<'a> {
    /// The backup target (the marker and the reports live there).
    pub target: &'a Target,
    /// The version that runs now.
    pub from: &'a str,
    /// The path of the new binary (for the record).
    pub binary: &'a str,
    /// The name of the restore point to create.
    pub point: &'a str,
}

/// Run an upgrade; `(ok, report)`. The report lists every step with its result; a failed
/// upgrade names the failed step and the way back in `recovery`.
pub fn run(plan: &Plan<'_>, s: &mut dyn Steps) -> (bool, Value) {
    let started = std::time::Instant::now();
    let now = || {
        chrono::DateTime::<chrono::Utc>::from(std::time::SystemTime::now())
            .to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
    };
    let mut steps: Vec<Value> = Vec::new();
    let mut marker = json!({"state": "running", "from": plan.from, "to": Value::Null, "binary": plan.binary,
        "point": Value::Null, "step": "backup", "started_at": now()});
    let mut marked = false;
    let finish = |steps: Vec<Value>,
                  failed: Option<(&str, String)>,
                  marker: &Value,
                  rolled_back: Option<String>| {
        let ok = failed.is_none();
        let mut report = json!({"ok": ok, "from": plan.from, "to": marker["to"], "binary": plan.binary,
            "point": marker["point"], "seconds": started.elapsed().as_secs_f64(), "steps": steps});
        if let Some((step, error)) = failed {
            report["failed_step"] = json!(step);
            report["error"] = json!(error);
            report["recovery"] = json!({
                "node": "stopped; it refuses to start until the marker is cleared",
                "binary": rolled_back.unwrap_or_else(|| "the earlier binary is still installed".into()),
                "restore_point": marker["point"],
                "marker": marker_path(plan.target).display().to_string(),
                "runbook": "RB-12 (INSTALL.md): restore the database to the restore point, verify, `ubos-server upgrade --clear`, start the earlier version"});
        }
        (ok, report)
    };
    macro_rules! step {
        ($name:expr, $call:expr) => {{
            marker["step"] = json!($name);
            if marked {
                if let Err(e) = write_marker(plan.target, &marker) {
                    steps.push(json!({"step": $name, "ok": false, "detail": e}));
                    return finish(steps, Some(($name, e)), &marker, s.rollback());
                }
            }
            match $call {
                Ok(v) => {
                    let v = json!(v);
                    steps.push(json!({"step": $name, "ok": true, "detail": v}));
                    v
                }
                Err(e) => {
                    let text = match json!(e) {
                        Value::String(t) => t,
                        other => other.to_string(),
                    };
                    steps.push(json!({"step": $name, "ok": false, "detail": json!(e)}));
                    let rolled_back = if marked { s.rollback() } else { None };
                    if let Some(r) = &rolled_back {
                        steps.push(json!({"step": "rollback", "ok": true, "detail": r}));
                    }
                    if marked {
                        marker["state"] = json!("failed");
                        marker["error"] = json!(format!("{}: {text}", $name));
                        marker["failed_at"] = json!(now());
                        let _ = write_marker(plan.target, &marker);
                    }
                    return finish(steps, Some(($name, text)), &marker, rolled_back);
                }
            }
        }};
    }
    if let Some(m) = pending(plan.target) {
        let e = explain(&m);
        steps.push(json!({"step": "no upgrade pending", "ok": false, "detail": e}));
        // the marker of the earlier upgrade stays as it is
        return finish(steps, Some(("no upgrade pending", e)), &m, None);
    }
    let to = step!("new version", s.new_version());
    marker["to"] = to;
    step!("configuration", s.check_configuration());
    step!("base backup", s.base_backup());
    // from here on the deployment is touched: the marker exists until the upgrade is done
    marked = true;
    step!("node stopped", s.stop());
    let p = step!("restore point", s.restore_point(plan.point));
    marker["point"] = json!(p["name"].as_str().unwrap_or(plan.point));
    marker["heads"] = p["vaes"].clone();
    let point = marker["point"].as_str().unwrap_or(plan.point).to_string();
    step!("migrations", s.migrate());
    step!("install", s.install());
    step!("verification", s.verify(&point));
    step!("start", s.start());
    if let Err(e) = clear(plan.target) {
        steps.push(json!({"step": "marker cleared", "ok": false, "detail": e.to_string()}));
        return finish(
            steps,
            Some(("marker cleared", e.to_string())),
            &marker,
            None,
        );
    }
    finish(steps, None, &marker, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    fn target(name: &str) -> (Target, PathBuf) {
        let d = std::env::temp_dir().join(format!("ubos-upgrade-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("dir");
        let k = d.join("backup.key");
        std::fs::write(&k, "33".repeat(32)).expect("key");
        let cfg = Config::parse(&format!(
            "version = 1\n[server]\npreset = \"dev\"\n[backup]\ndir = \"{}\"\nkey = \"file:{}\"\n",
            d.display(),
            k.display()
        ))
        .expect("config");
        (Target::required(&cfg).expect("target"), d)
    }

    /// An installation whose steps succeed unless `fail_at` names them; it records what ran
    /// and what the marker said while the migrations ran.
    #[derive(Default)]
    struct Fake {
        fail_at: Option<&'static str>,
        ran: Vec<&'static str>,
        installed: bool,
        marker_at_migration: Option<Value>,
        marker_at_start: Option<Value>,
        dir: PathBuf,
    }

    impl Fake {
        fn at(&mut self, name: &'static str) -> Result<String, String> {
            self.ran.push(name);
            if self.fail_at == Some(name) {
                Err(format!("{name} failed (injected)"))
            } else {
                Ok(name.to_string())
            }
        }
        fn marker(&self) -> Option<Value> {
            std::fs::read(self.dir.join(MARKER))
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
        }
    }

    impl Steps for Fake {
        fn new_version(&mut self) -> Result<String, String> {
            self.at("new version").map(|_| "9.9.9".to_string())
        }
        fn check_configuration(&mut self) -> Result<String, String> {
            self.at("configuration")
        }
        fn base_backup(&mut self) -> Result<Value, String> {
            self.at("base backup").map(|_| json!({"id": "b1"}))
        }
        fn stop(&mut self) -> Result<String, String> {
            self.at("node stopped")
        }
        fn restore_point(&mut self, name: &str) -> Result<Value, String> {
            self.at("restore point")
                .map(|_| json!({"name": name, "vaes": 2}))
        }
        fn migrate(&mut self) -> Result<String, String> {
            self.marker_at_migration = self.marker();
            self.at("migrations")
        }
        fn install(&mut self) -> Result<String, String> {
            let r = self.at("install");
            self.installed = r.is_ok();
            r
        }
        fn verify(&mut self, point: &str) -> Result<Value, Value> {
            self.at("verification")
                .map(|_| json!({"heads_equal": true, "point": point}))
                .map_err(|e| json!({"heads_equal": false, "error": e}))
        }
        fn start(&mut self) -> Result<String, String> {
            self.marker_at_start = self.marker();
            self.at("start")
        }
        fn rollback(&mut self) -> Option<String> {
            self.ran.push("rollback");
            std::mem::take(&mut self.installed).then(|| "the earlier binary is back".to_string())
        }
    }

    fn upgrade(name: &str, fail_at: Option<&'static str>) -> (bool, Value, Fake, Target, PathBuf) {
        let (t, d) = target(name);
        let mut f = Fake {
            fail_at,
            dir: d.clone(),
            ..Default::default()
        };
        let (ok, report) = run(
            &Plan {
                target: &t,
                from: "1.0.0",
                binary: "/new/ubos-server",
                point: "pre-upgrade-1",
            },
            &mut f,
        );
        (ok, report, f, t, d)
    }

    #[test]
    fn an_upgrade_runs_its_steps_in_order_and_leaves_no_marker() {
        let (ok, report, f, t, d) = upgrade("ok", None);
        assert!(ok, "{report}");
        assert_eq!(
            f.ran,
            [
                "new version",
                "configuration",
                "base backup",
                "node stopped",
                "restore point",
                "migrations",
                "install",
                "verification",
                "start"
            ]
        );
        // the heads are verified while the node is stopped: before the start
        assert_eq!(report["to"], "9.9.9");
        assert_eq!(report["point"], "pre-upgrade-1");
        assert!(pending(&t).is_none(), "the marker is removed");
        // while the migrations ran, a node would have refused to start; at the start of
        // the new version it may
        let m = f
            .marker_at_migration
            .expect("a marker during the migrations");
        assert_eq!(m["step"], "migrations");
        assert_eq!(m["point"], "pre-upgrade-1");
        assert!(!may_start(&m));
        assert!(may_start(
            &f.marker_at_start.expect("a marker at the start")
        ));
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn a_failing_migration_stops_the_upgrade_with_the_way_back() {
        let (ok, report, f, t, d) = upgrade("migration", Some("migrations"));
        assert!(!ok);
        assert_eq!(report["failed_step"], "migrations");
        assert_eq!(report["error"], "migrations failed (injected)");
        // nothing after the failed step ran: no install, no start
        assert!(!f.ran.contains(&"install") && !f.ran.contains(&"start"));
        assert_eq!(report["recovery"]["restore_point"], "pre-upgrade-1");
        assert_eq!(
            report["recovery"]["binary"],
            "the earlier binary is still installed"
        );
        // the marker stays, names the point, and keeps a node from starting
        let m = pending(&t).expect("the marker stays");
        assert_eq!(m["state"], "failed");
        assert_eq!(m["step"], "migrations");
        assert_eq!(m["point"], "pre-upgrade-1");
        assert!(!may_start(&m));
        let text = explain(&m);
        assert!(
            text.contains("pre-upgrade-1") && text.contains("RB-12"),
            "{text}"
        );
        // a second upgrade is refused until the operator has decided
        let mut again = Fake {
            dir: d.clone(),
            ..Default::default()
        };
        let (ok2, r2) = run(
            &Plan {
                target: &t,
                from: "1.0.0",
                binary: "/new/ubos-server",
                point: "pre-upgrade-2",
            },
            &mut again,
        );
        assert!(!ok2 && again.ran.is_empty(), "{r2}");
        assert_eq!(r2["failed_step"], "no upgrade pending");
        assert_eq!(pending(&t).expect("kept")["point"], "pre-upgrade-1");
        // after the restore the operator clears it
        assert_eq!(
            clear(&t).expect("clear").expect("was there")["state"],
            "failed"
        );
        assert!(pending(&t).is_none());
        assert!(clear(&t).expect("clear again").is_none());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn a_failure_after_the_installation_puts_the_earlier_binary_back() {
        for step in ["verification", "start"] {
            let (ok, report, f, t, d) = upgrade(step, Some(step));
            assert!(!ok);
            assert_eq!(report["failed_step"], step);
            assert_eq!(f.ran.last(), Some(&"rollback"));
            assert!(!f.installed, "the new binary is not left installed");
            assert_eq!(report["recovery"]["binary"], "the earlier binary is back");
            assert!(
                report["steps"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|s| s["step"] == "rollback"))
            );
            assert_eq!(pending(&t).expect("marker")["state"], "failed");
            let _ = std::fs::remove_dir_all(d);
        }
    }

    #[test]
    fn a_failure_before_the_node_is_touched_leaves_no_marker() {
        for step in ["new version", "configuration", "base backup"] {
            let (ok, report, f, t, d) = upgrade(&step.replace(' ', "-"), Some(step));
            assert!(!ok);
            assert_eq!(report["failed_step"], step);
            assert!(!f.ran.contains(&"node stopped"));
            assert!(pending(&t).is_none(), "{step}: the node was never stopped");
            let _ = std::fs::remove_dir_all(d);
        }
    }

    #[test]
    fn a_killed_upgrade_leaves_the_marker_of_its_step() {
        // the command dies inside the migration step: nothing after it runs, nothing
        // rewrites the marker
        let (t, d) = target("killed");
        struct Killed(Fake);
        impl Steps for Killed {
            fn new_version(&mut self) -> Result<String, String> {
                self.0.new_version()
            }
            fn check_configuration(&mut self) -> Result<String, String> {
                self.0.check_configuration()
            }
            fn base_backup(&mut self) -> Result<Value, String> {
                self.0.base_backup()
            }
            fn stop(&mut self) -> Result<String, String> {
                self.0.stop()
            }
            fn restore_point(&mut self, name: &str) -> Result<Value, String> {
                self.0.restore_point(name)
            }
            fn migrate(&mut self) -> Result<String, String> {
                panic!("killed")
            }
            fn install(&mut self) -> Result<String, String> {
                self.0.install()
            }
            fn verify(&mut self, point: &str) -> Result<Value, Value> {
                self.0.verify(point)
            }
            fn start(&mut self) -> Result<String, String> {
                self.0.start()
            }
            fn rollback(&mut self) -> Option<String> {
                self.0.rollback()
            }
        }
        let mut k = Killed(Fake {
            dir: d.clone(),
            ..Default::default()
        });
        let plan = Plan {
            target: &t,
            from: "1.0.0",
            binary: "/new/ubos-server",
            point: "pre-upgrade-k",
        };
        let died = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&plan, &mut k)));
        assert!(died.is_err());
        let m = pending(&t).expect("the marker of the killed upgrade");
        assert_eq!(m["state"], "running");
        assert_eq!(m["step"], "migrations");
        assert_eq!(m["point"], "pre-upgrade-k");
        assert!(
            !may_start(&m),
            "a node does not start after a killed upgrade"
        );
        // an unreadable marker keeps the node down too
        std::fs::write(marker_path(&t), b"{half").expect("write");
        let m = pending(&t).expect("unreadable counts");
        assert_eq!(m["state"], "unreadable");
        assert!(!may_start(&m));
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn what_the_command_wrote_goes_back_to_the_owner_of_the_backup_directory() {
        use std::os::unix::fs::MetadataExt;
        let (t, d) = target("ownership");
        std::fs::create_dir_all(d.join("base/b1")).expect("dir");
        std::fs::create_dir_all(d.join("reports")).expect("dir");
        std::fs::write(d.join("base/b1/part.000"), b"x").expect("write");
        std::fs::write(d.join("reports/upgrade-1.json"), b"{}").expect("write");
        std::fs::write(marker_path(&t), b"{}").expect("write");
        std::os::unix::fs::symlink("/nonexistent", d.join("link")).expect("link");
        let me = writer(&d).expect("writer");
        assert_eq!(me, owner(&d).expect("owner").0);
        assert!(
            !d.join(format!(".owner-probe-{}", std::process::id()))
                .exists()
        );
        let all = owned_by(&d, me).expect("walk");
        let names: Vec<String> = all
            .iter()
            .map(|p| p.strip_prefix(&d).expect("below").display().to_string())
            .collect();
        assert_eq!(
            names,
            [
                "backup.key",
                "base",
                "base/b1",
                "base/b1/part.000",
                "link",
                "reports",
                "reports/upgrade-1.json",
                MARKER
            ]
        );
        assert!(owned_by(&d, me + 1).expect("walk").is_empty());

        // run by the owner of the directory (the service account): nothing changes
        let mut calls: Vec<(PathBuf, u32, u32)> = Vec::new();
        let r = return_ownership_from(&d, me, (me, 7), &mut |p, u, g| {
            calls.push((p.to_path_buf(), u, g));
            Ok(())
        })
        .expect("same user");
        assert_eq!(r["changed"], 0);
        assert!(calls.is_empty());
        // run by another user (root): every entry it wrote gets the user and the group of
        // the directory; the directory itself and the entries of other users are not touched
        let r = return_ownership_from(&d, me, (me + 1, 7), &mut |p, u, g| {
            calls.push((p.to_path_buf(), u, g));
            Ok(())
        })
        .expect("other user");
        assert_eq!(r["changed"], 8);
        assert_eq!(r["uid"], me + 1);
        assert_eq!(calls.len(), 8);
        assert!(
            calls
                .iter()
                .all(|(p, u, g)| *u == me + 1 && *g == 7 && p != &d)
        );
        let none = return_ownership_from(&d, me + 2, (me + 1, 7), &mut |_, _, _| {
            panic!("not written by the command")
        })
        .expect("nothing of that user");
        assert_eq!(none["changed"], 0);
        // a change that is refused is an error that names the entry
        let e = return_ownership_from(&d, me, (me + 1, 7), &mut |_, _, _| {
            Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied))
        })
        .expect_err("refused");
        assert!(e.contains("backup.key"), "{e}");

        // the real thing needs root: the directory belongs to the service account, root
        // writes into it, and the entries end with the account of the directory
        if me == 0 {
            let (uid, gid) = (54_321, 54_322);
            std::os::unix::fs::chown(&d, Some(uid), Some(gid)).expect("chown");
            let before = owner(&d.join("link")).expect("link");
            assert_eq!(before.0, 0);
            let r = return_ownership(&d).expect("return");
            assert_eq!(r["changed"], 8);
            for p in owned_by(&d, uid).expect("walk") {
                let m = std::fs::symlink_metadata(&p).expect("meta");
                assert_eq!((m.uid(), m.gid()), (uid, gid), "{}", p.display());
            }
            assert_eq!(owned_by(&d, uid).expect("walk").len(), 8);
            assert!(owned_by(&d, 0).expect("walk").is_empty());
            // a second call finds nothing left to change
            assert_eq!(return_ownership(&d).expect("again")["changed"], 0);
            // the installed binary takes the owner of the one it replaces
            let b = d.join("ubos-server.new");
            std::fs::write(&b, b"bin").expect("write");
            same_owner(&b, (uid, gid)).expect("same owner");
            assert_eq!(owner_of(&b).expect("owner"), (uid, gid));
        } else {
            // without root: the same owner is no change, and no error
            let f = d.join("reports/upgrade-1.json");
            same_owner(&f, owner_of(&f).expect("owner")).expect("unchanged");
        }
        let _ = std::fs::remove_dir_all(d);
    }
}

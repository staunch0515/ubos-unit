//! The lifecycle of Buks in a VAE (STD-PKG-004, -020…023, -030, -031, -040, -050 of BPA
//! 1.0-rc11; DSN-FRG-304…308; FR-PKG-031…062; PH-2 step 7c, DEC-107, DEC-108).
//!
//! - **The installation record** (`DAT-PkgInstallation`) is an object of the genesis class
//!   `BukInstallation` on the branch the Buk is installed on; its object identifier is
//!   derived from the name of the Buk ([`crate::buk::record_id`]). Only the package
//!   operations write it (`IAM.DENIED`).
//! - **Staging** (`buk_install`, `buk_remove`): the archive is checked, its signature
//!   verified against the trusted publisher, the dependencies resolved, and the whole
//!   installation tried with the scenarios of the Buk on sandbox branches; the result is
//!   the plan, a loader branch that holds the staged record, and an open change set.
//!   Nothing of the target changes before the merge.
//! - **The merge** of the change set applies what it staged as one step: the class
//!   declarations and changes (with the lenses the Buk ships), then one commit with the
//!   content and the record. It is tried first, so that a Buk that cannot be applied is
//!   refused with its findings, and the application itself — the merge commit, the
//!   declarations, the applying commits and the records — is one transaction of the
//!   store ([`Engine::atomic`]; PH-3 step 6b, finding PK-3): a failure after the trial
//!   leaves the target as it was too, in memory and on PostgreSQL.
//!   One revert of the change set takes all of it back; an upgrade that shipped a one-way
//!   lens is not reverted (`MODEL.LENS_REQUIRED`).
//! - **Gates**: a class a Buk declared is written, and its ports are called, only on a
//!   branch whose record of that Buk is `installed` and lists the class
//!   (`PKG.NOT_INSTALLED`); a Buk that others depend on is not removed
//!   (`PKG.DEPENDENTS_EXIST`).
//! - **Verification** (`buk_verify`): ten ordered checks in a clean VAE, recorded and
//!   signed with the role `notary` by the signer the caller names or, without one, by the
//!   node. A protected line admits a record of a verifier the VAE trusts: one of
//!   `buk_trust` with the role `verifier`, or its own node (a host does not trust a node
//!   that keeps the public key of the conformance convention; PH-2 step 22b, FG-3).
//!
//! A trial leaves no change (1.0-rc12, finding PK-2): what it declares is taken back, the
//! archives it installs are not stored and the sandbox branches it ran on are removed.
//! A scenario with a clock runs in an isolated sandbox, a VAE of its own in memory
//! (finding LV-1). Not built here: STD-PKG-032 (`buk_bootstrap` as an operation), -041
//! (`buk_deprecate`) and the merge check of -051 (PH-3 step 3).

use crate::buk::{self, ABI, VERIFIER};
use crate::stateful::Engine;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use ubos_model::{BUK_INSTALLATION as RECORD, Registry};
use ubos_types::{BpaError, content_id, names};
use ubos_version::{ObjectState, Repo, Tx};

/// The lines an installation reaches verified only (STD-PKG-050).
const PROTECTED_LINES: &[&str] = &["main", "release"];
/// The categories of a plan (STD-PKG-021).
const CATEGORIES: &[&str] = &[
    "classes",
    "extensions",
    "sheets",
    "logic",
    "views",
    "seeds",
    "subscriptions",
    "schedules",
    "connectors",
    "other",
    "configuration",
];
/// The roots of the asset classes: an `object` item is an asset (STD-PKG-003).
const ASSET_ROOTS: &[&str] = &["LogicAsset", "ViewAsset", "ConfigAsset"];

fn s<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

fn bad(code: &'static str, details: Value) -> BpaError {
    BpaError::with_details(code, details)
}

fn not_found(m: &str) -> BpaError {
    BpaError::new("IAM.NOT_FOUND", m)
}

fn invalid(m: &str) -> BpaError {
    BpaError::new("MODEL.INVALID_VALUE", m)
}

fn list(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}

fn schema_version(decl: &Value) -> i64 {
    decl.get("schema_version")
        .and_then(Value::as_i64)
        .unwrap_or(1)
}

fn permission(action: &str) -> &'static str {
    match action {
        "install" => "buk.install",
        "upgrade" => "buk.upgrade",
        _ => "buk.remove",
    }
}

/// The installation records of a branch by the name of their Buk: `(object identifier,
/// object, body)`.
type Records = BTreeMap<String, (String, ObjectState, Value)>;

/// The plan entry of an item: its category key (`None` for a class, else the kind and
/// the class of the object) and `{path, op, …}`.
type PlanEntry = (Option<(String, String)>, Value);

/// What installing an archive does on a branch.
struct Prep {
    items: Vec<Value>,
    changes: Vec<Value>,
    entries: Vec<PlanEntry>,
    /// `(declaration, path of the lens item, path of the class item)`.
    class_changes: Vec<(Value, Option<String>, String)>,
    new_classes: Vec<Value>,
    /// The value types the archive declares for the VAE (1.0-rc12, finding FG-4).
    new_value_types: Vec<Value>,
    decls: BTreeMap<String, Value>,
}

/// One archive of a staging.
struct Todo {
    archive: Value,
    action: String,
    from_version: Option<String>,
    verification: Option<Value>,
}

/// The status and the configuration of the record a gate consults.
fn gate_of(
    reg: &Registry,
    records: &BTreeMap<String, Value>,
    classes: &BTreeSet<String>,
) -> Result<Vec<(String, String, Value)>, BpaError> {
    let mut passed = Vec::new();
    for class in classes {
        let Ok(c) = reg.class(class) else { continue };
        let Some((owner, buk)) = c
            .linearization
            .iter()
            .find_map(|l| reg.packages.classes.get(l).map(|b| (l.clone(), b.clone())))
        else {
            continue;
        };
        let body = records.get(&buk);
        let installed = body.is_some_and(|b| {
            s(b, "status") == Some("installed") && b["classes"].get(&owner).is_some()
        });
        if !installed {
            return Err(bad(
                "PKG.NOT_INSTALLED",
                json!({"buk": buk, "status": body.and_then(|b| b.get("status")), "class": owner}),
            ));
        }
        passed.push((owner, buk, body.cloned().unwrap_or(Value::Null)));
    }
    Ok(passed)
}

/// The gate of a commit (STD-PKG-020, -040): an installation record is written by the
/// package operations only, and a class of a Buk only where the Buk is installed.
pub(crate) fn gate_commit(
    repo: &mut Repo<'_>,
    tx: &mut Tx,
    reg: &Registry,
    written: &[String],
    classes: &[String],
) -> Result<(), BpaError> {
    if reg.packages.writer {
        return Ok(());
    }
    if written.iter().any(|c| c == RECORD) {
        return Err(bad(
            "IAM.DENIED",
            json!({"reason": "an installation record is written by the package operations"}),
        ));
    }
    if reg.packages.classes.is_empty() {
        return Ok(());
    }
    let classes: BTreeSet<String> = classes.iter().cloned().collect();
    if !classes.iter().any(|c| {
        reg.class(c).is_ok_and(|k| {
            k.linearization
                .iter()
                .any(|l| reg.packages.classes.contains_key(l))
        })
    }) {
        return Ok(());
    }
    repo.load_class(tx, RECORD)?;
    let mut records = BTreeMap::new();
    let heads: Vec<String> = tx
        .state
        .objects
        .values()
        .filter(|o| o.class == RECORD && !o.timeline.is_empty())
        .map(|o| o.head.clone())
        .collect();
    for h in heads {
        let v = repo.version_in(tx, &h)?;
        if v["tombstone"] != json!(true) {
            records.insert(
                s(&v["body"], "name").unwrap_or_default().to_string(),
                v["body"].clone(),
            );
        }
    }
    gate_of(reg, &records, &classes).map(|_| ())
}

impl Engine {
    // ---- trust and the stored archives ----

    /// `buk_trust {did, role?}`: trust the DID document of a publisher (or of a verifier
    /// beside the node).
    pub fn buk_trust(&mut self, i: &Value) -> Result<Value, BpaError> {
        let did = i.get("did").unwrap_or(&Value::Null);
        let (Some(id), Some(keys)) = (s(did, "id"), did["keys"].as_array()) else {
            return Err(invalid("a DID document is {id, keys}"));
        };
        let role = s(i, "role").unwrap_or("publisher");
        if !matches!(role, "publisher" | "verifier")
            || i.get("role").is_some_and(|r| !r.is_string())
        {
            return Err(invalid("role is publisher or verifier"));
        }
        self.store
            .put_buk_rec("trust", &format!("{role}:{id}"), did)?;
        Ok(json!({"did": id, "role": role, "keys": keys.len()}))
    }

    /// The trusted DID documents of a role, by DID.
    pub fn buk_trusted(&mut self, role: &str) -> Result<BTreeMap<String, Value>, BpaError> {
        let prefix = format!("{role}:");
        Ok(self
            .store
            .buk_recs("trust")?
            .into_iter()
            .filter_map(|(k, v)| k.strip_prefix(&prefix).map(|id| (id.to_string(), v)))
            .collect())
    }

    /// The archive of a root the VAE holds.
    pub fn buk_archive(&mut self, root: &str) -> Result<Option<Value>, BpaError> {
        if let Some(a) = self.registry.packages.trial_archives.get(root) {
            return Ok(Some(a.clone()));
        }
        self.store.buk_rec("archive", root)
    }

    /// Keep an archive the VAE installs; a trial keeps it for itself only, so that a
    /// refused staging leaves no archive (STD-PKG-020 since 1.0-rc12, finding PK-2).
    fn buk_keep(&mut self, arch: &Value) -> Result<(), BpaError> {
        let root = s(arch, "root").unwrap_or_default();
        if self.registry.packages.trial {
            self.registry
                .packages
                .trial_archives
                .insert(root.to_string(), arch.clone());
            return Ok(());
        }
        self.store.put_buk_rec("archive", root, arch)
    }

    /// Whether a branch holds a ledger entry of this identifier.
    fn buk_entry(&mut self, branch: &str, entry_id: &str) -> Result<bool, BpaError> {
        let mut repo = Repo::new(self.store.as_mut(), &self.registry);
        let tx = repo.begin(branch)?;
        Ok(repo.find_entry(&tx, entry_id)?.is_some())
    }

    /// Classes of the Buks as persisted, into the registry (a host opens a VAE).
    pub(crate) fn load_buk_classes(&mut self) -> Result<(), BpaError> {
        self.registry.packages = Default::default();
        for (class, owner) in self.store.buk_recs("class")? {
            if let Some(b) = owner.as_str() {
                self.registry.packages.classes.insert(class, b.to_string());
            }
        }
        for (name, owner) in self.store.buk_recs("value_type")? {
            if let Some(b) = owner.as_str() {
                self.registry
                    .packages
                    .value_types
                    .insert(name, b.to_string());
            }
        }
        Ok(())
    }

    fn buk_own_type(&mut self, name: &str, buk: &str) -> Result<(), BpaError> {
        self.registry
            .packages
            .value_types
            .insert(name.to_string(), buk.to_string());
        if !self.registry.packages.trial {
            self.store.put_buk_rec("value_type", name, &json!(buk))?;
        }
        Ok(())
    }

    fn buk_own(&mut self, class: &str, buk: &str) -> Result<(), BpaError> {
        self.registry
            .packages
            .classes
            .insert(class.to_string(), buk.to_string());
        if !self.registry.packages.trial {
            self.store.put_buk_rec("class", class, &json!(buk))?;
        }
        Ok(())
    }

    // ---- the records of a branch ----

    fn buk_records_at(&mut self, branch: &str, sel: &Value) -> Result<Records, BpaError> {
        let selected = ["time", "commit", "tag", "tx_time"]
            .iter()
            .any(|k| sel.get(k).is_some_and(|v| !v.is_null()));
        let found: BTreeMap<String, ObjectState> = if selected {
            let (v, _) = Repo::new(self.store.as_mut(), &self.registry).view(branch, sel)?;
            v.state
                .objects
                .into_iter()
                .filter(|(_, o)| o.class == RECORD)
                .collect()
        } else {
            self.objects_below(branch, &[RECORD], true)?
        };
        let mut out = Records::new();
        for (oid, o) in found {
            let v = Repo::new(self.store.as_mut(), &self.registry).version(&o.head)?;
            if !o.timeline.is_empty() && v["tombstone"] != json!(true) {
                let name = s(&v["body"], "name").unwrap_or_default().to_string();
                out.insert(name, (oid, o, v["body"].clone()));
            }
        }
        Ok(out)
    }

    pub(crate) fn buk_records(&mut self, branch: &str) -> Result<Records, BpaError> {
        self.buk_records_at(branch, &Value::Null)
    }

    /// The classes of the Buks that the installation records of a branch state at an
    /// earlier schema version than the current one, with that version (STD-CLS-061 since
    /// 1.0-rc12, STD-PKG-031): after the revert of an upgrade the record names the
    /// versions of the earlier Buk version, and its logic runs in them.
    pub(crate) fn buk_schema_versions(
        &mut self,
        branch: &str,
    ) -> Result<BTreeMap<String, i64>, BpaError> {
        let mut out = BTreeMap::new();
        if self.registry.packages.classes.is_empty() || self.registry.no_steps() {
            return Ok(out);
        }
        let records = self.buk_records(branch)?;
        for (class, buk) in &self.registry.packages.classes {
            let Ok(cur) = self.registry.schema_version(class) else {
                continue;
            };
            if let Some(v) = records
                .get(buk)
                .and_then(|r| r.2["classes"].get(class))
                .and_then(Value::as_i64)
                && (1..cur).contains(&v)
            {
                out.insert(class.clone(), v);
            }
        }
        Ok(out)
    }

    /// STD-PKG-051 (PH-3 step 3, finding PK-5): an installation reaches `main` or
    /// `release` only by its own change set or by bootstrap. A merge whose result would
    /// add an installed Buk, or change the version, the status, the items, the classes or
    /// the lock of an installation of the target, is refused with `PKG.NOT_VERIFIED`; the
    /// record a loader branch stages (a new record with the status `staged`, or the
    /// member `staged` of an existing one) is what the Buk's own change set brings.
    /// Configuration values are not compared (STD-PKG-024).
    pub(crate) fn buk_merge_check(
        &mut self,
        target: &str,
        before: &ubos_version::State,
        merged: &ubos_version::State,
    ) -> Result<(), BpaError> {
        let kind = self.branch_meta(target)?.kind;
        if !PROTECTED_LINES.contains(&kind.as_str()) {
            return Ok(());
        }
        let facts = |b: &Value| -> Vec<Value> {
            ["version", "status", "items", "classes", "lock"]
                .iter()
                .map(|k| b.get(*k).cloned().unwrap_or(Value::Null))
                .collect()
        };
        let mut repo = Repo::new(self.store.as_mut(), &self.registry);
        for (oid, o) in &merged.objects {
            if o.class != RECORD {
                continue;
            }
            let was = before.objects.get(oid);
            if was.is_some_and(|w| w.head == o.head) {
                continue;
            }
            let now = repo.version(&o.head)?["body"].clone();
            let same = match was {
                Some(w) => facts(&repo.version(&w.head)?["body"]) == facts(&now),
                None => s(&now, "status") == Some("staged"),
            };
            if !same {
                return Err(bad(
                    "PKG.NOT_VERIFIED",
                    json!({"buk": now.get("name"),
                        "reason": "an installation reaches a protected line by its own change set"}),
                ));
            }
        }
        Ok(())
    }

    fn buk_installed(&mut self, branch: &str) -> Result<BTreeMap<String, Value>, BpaError> {
        Ok(self
            .buk_records(branch)?
            .into_iter()
            .filter(|(_, r)| s(&r.2, "status") == Some("installed"))
            .map(|(n, r)| (n, r.2))
            .collect())
    }

    fn buk_uri(&self, name: &str) -> String {
        crate::relations::uri_of(&self.store.authority(), RECORD, &buk::record_slug(name))
    }

    /// The required configuration entries without a value (those that gate `class`).
    fn buk_missing(&mut self, b: &Value, class: Option<&str>) -> Result<Vec<String>, BpaError> {
        let arch = match s(b, "archive_root") {
            Some(root) => self.buk_archive(root)?,
            None => None,
        };
        let conf = &b["configuration"];
        let mut out: Vec<String> = arch
            .iter()
            .flat_map(|a| list(&a["manifest"]["configuration"]))
            .filter(|c| {
                c["required"] == json!(true)
                    && conf
                        .get(s(c, "name").unwrap_or_default())
                        .is_none_or(Value::is_null)
                    && (class.is_none()
                        || c["classes"].as_array().is_none_or(Vec::is_empty)
                        || list(&c["classes"]).any(|x| x.as_str() == class))
            })
            .filter_map(|c| s(c, "name").map(str::to_string))
            .collect();
        out.sort();
        Ok(out)
    }

    fn buk_view(&mut self, b: &Value) -> Result<Value, BpaError> {
        let mut out = Map::new();
        for k in [
            "name",
            "version",
            "publisher",
            "archive_root",
            "status",
            "namespaces",
            "dependencies",
            "classes",
            "configuration",
            "genesis",
            "verification",
            "history",
            "staged",
        ] {
            if let Some(v) = b.get(k).filter(|v| !v.is_null()) {
                out.insert(k.into(), v.clone());
            }
        }
        out.insert(
            "uri".into(),
            json!(self.buk_uri(s(b, "name").unwrap_or_default())),
        );
        if b.get("lock").is_some_and(|l| !l.is_null()) {
            out.insert("lock".into(), b["lock"].clone());
        }
        let missing = self.buk_missing(b, None)?;
        if !missing.is_empty() {
            out.insert("configuration_missing".into(), json!(missing));
        }
        Ok(Value::Object(out))
    }

    /// `buks {branch?}`: the Buks of a branch, by name (STD-PKG-020).
    pub fn buks(&mut self, i: &Value) -> Result<Value, BpaError> {
        let recs = self.buk_records_at(s(i, "branch").unwrap_or("main"), i)?;
        let mut out = Vec::new();
        for (_, (_, _, b)) in recs {
            out.push(self.buk_view(&b)?);
        }
        Ok(json!({"buks": out}))
    }

    /// `buk_info {branch?, buk}`: the record of a Buk with its items.
    pub fn buk_info(&mut self, i: &Value) -> Result<Value, BpaError> {
        let mut recs = self.buk_records_at(s(i, "branch").unwrap_or("main"), i)?;
        let (_, _, b) = recs
            .remove(s(i, "buk").unwrap_or_default())
            .ok_or_else(|| not_found("no such Buk on the branch"))?;
        let mut out = self.buk_view(&b)?;
        out["items"] = json!(list(&b["items"]).collect::<Vec<_>>());
        Ok(out)
    }

    /// `buk_origin {branch?, object_id | class}`: the Buk, version and item that supplied
    /// an object or a class (STD-PKG-004).
    pub fn buk_origin(&mut self, i: &Value) -> Result<Value, BpaError> {
        let recs = self.buk_records_at(s(i, "branch").unwrap_or("main"), i)?;
        let given = |k: &str| i.get(k).filter(|v| !v.is_null());
        for (name, (_, _, b)) in recs {
            for it in list(&b["items"]) {
                let object = given("object_id").is_some_and(|o| it.get("object_id") == Some(o));
                let class = given("class")
                    .is_some_and(|c| it.get("class") == Some(c) && s(it, "kind") == Some("class"));
                if object || class {
                    return Ok(
                        json!({"buk": name, "version": b["version"], "path": it["path"],
                        "kind": it["kind"], "status": b["status"], "uri": self.buk_uri(&name)}),
                    );
                }
            }
        }
        Err(not_found("no Buk of the branch supplies it"))
    }

    // ---- gates ----

    /// The gate of a call (STD-PKG-020, -024): a port of a class of a Buk is called where
    /// the Buk is installed and its required configuration is set.
    pub(crate) fn buk_gate_call(&mut self, i: &Value) -> Result<(), BpaError> {
        if self.registry.packages.classes.is_empty() || self.registry.packages.writer {
            return Ok(());
        }
        let Some(target) = i.get("target").filter(|t| !t.is_null()) else {
            return Ok(());
        };
        let branch = s(i, "branch").unwrap_or("main").to_string();
        let Some((_, o)) = self.buk_ref(&branch, target) else {
            return Ok(());
        };
        let records: BTreeMap<String, Value> = self
            .buk_records(&branch)?
            .into_iter()
            .map(|(n, r)| (n, r.2))
            .collect();
        let classes = BTreeSet::from([o.class.clone()]);
        for (owner, name, body) in gate_of(&self.registry, &records, &classes)? {
            let missing = self.buk_missing(&body, Some(&owner))?;
            if !missing.is_empty() {
                return Err(bad(
                    "PKG.CONFIGURATION_INCOMPLETE",
                    json!({"buk": name, "missing": missing}),
                ));
            }
        }
        Ok(())
    }

    /// The object a reference names (an identifier or a canonical URI) on a branch.
    pub(crate) fn buk_ref(
        &mut self,
        branch: &str,
        reference: &Value,
    ) -> Option<(String, ObjectState)> {
        let text = reference.as_str()?;
        if text.starts_with("ubos://") {
            let class = text.split('/').nth(3)?.to_string();
            return self.wf_ref(branch, Some(reference), &class).ok();
        }
        self.object_view(branch, &json!({}), text)
            .ok()
            .map(|v| (text.to_string(), v.0))
    }

    /// An object of a branch: `(object, live, body of its head)`.
    fn buk_object(
        &mut self,
        branch: &str,
        oid: &str,
    ) -> Result<Option<(ObjectState, bool, Value)>, BpaError> {
        match self.object_view(branch, &json!({}), oid) {
            Ok((o, ..)) => {
                let v = Repo::new(self.store.as_mut(), &self.registry).version(&o.head)?;
                let live = !o.timeline.is_empty() && v["tombstone"] != json!(true);
                Ok(Some((o, live, v["body"].clone())))
            }
            Err(e) if e.code == "IAM.NOT_FOUND" => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// A commit of the package operations: it writes records and the content of a Buk
    /// before its record is in force.
    fn buk_commit(
        &mut self,
        branch: &str,
        changes: Vec<Value>,
        who: Option<&str>,
    ) -> Result<Value, BpaError> {
        let mut process = json!({"kind": "import"});
        if let Some(w) = who.filter(|w| !w.is_empty()) {
            process["initiator"] = json!(w);
        }
        let before = self.registry.packages.clone();
        self.registry.packages.writer = true;
        self.registry.packages.applying = true;
        let r = self.commit(&json!({"branch": branch, "changes": changes, "process": process}));
        self.registry.packages.writer = before.writer;
        self.registry.packages.applying = before.applying;
        r
    }

    // ---- staging ----

    /// STD-PKG-022: the principal who stages the operation holds its permission — in the
    /// `grants` the caller gives and, where the grants are computed from the policy set
    /// (PH-3 step 3, finding PK-12), by the policies of the target.
    fn buk_authorize(&mut self, i: &Value, target: &str, action: &str) -> Result<(), BpaError> {
        if self.permitted(i, target, permission(action))? {
            return Ok(());
        }
        Err(bad(
            "IAM.DENIED",
            json!({"permission": permission(action), "principal": i.get("principal")}),
        ))
    }

    /// An archive that may be installed: sound, signed by its trusted publisher and, for a
    /// protected line, verified.
    fn buk_admit(
        &mut self,
        arch: &Value,
        protected: bool,
        verifications: &[Value],
    ) -> Result<(Value, Option<Value>), BpaError> {
        let m = buk::check_archive(arch)?;
        let publishers = self.buk_trusted("publisher")?;
        buk::check_signature(arch, &publishers, Some(&self.now.clone()))?;
        let mut ver = None;
        if protected {
            ver = verifications
                .iter()
                .find(|v| v.is_object() && v.get("archive_root") == arch.get("root"))
                .cloned();
            self.buk_verified(arch, ver.as_ref())?;
        }
        Ok((m, ver))
    }

    /// The verification record of an archive holds: it is signed by a trusted verifier
    /// and states `verified` (`PKG.NOT_VERIFIED`).
    fn buk_verified(&mut self, arch: &Value, rec: Option<&Value>) -> Result<(), BpaError> {
        let name = arch["manifest"]["name"].clone();
        let Some(rec) = rec else {
            return Err(bad(
                "PKG.NOT_VERIFIED",
                json!({"buk": name, "reason": "no verification record"}),
            ));
        };
        let body: Map<String, Value> = rec
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(k, _)| !matches!(k.as_str(), "signature" | "record_id"))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        // the verifiers the VAE trusts: those of `buk_trust` and its own node, unless the
        // node keeps the public key of the conformance convention outside conformance
        let mut dids = self.buk_trusted("verifier")?;
        let node = self.node_did()?;
        if self.convention_verifier || !convention_key(&node) {
            dids.insert(s(&node, "id").unwrap_or_default().to_string(), node);
        }
        let cid = content_id("ubos.chunk.v1", &json!({"buk_verification": body}))?;
        let signed = dids
            .get(s(rec, "verified_by").unwrap_or_default())
            .is_some_and(|did| {
                matches!(
                    ubos_crypto::verify(
                        rec.get("signature").unwrap_or(&Value::Null),
                        &cid,
                        did,
                        None
                    ),
                    Ok(true)
                )
            });
        if !signed {
            return Err(bad(
                "PKG.NOT_VERIFIED",
                json!({"buk": name, "reason": "the record is not signed by a trusted verifier"}),
            ));
        }
        if s(rec, "status") != Some("verified") {
            let failed: Vec<&Value> = list(&rec["checks"])
                .filter(|c| s(c, "result") != Some("pass"))
                .map(|c| &c["name"])
                .collect();
            return Err(bad(
                "PKG.NOT_VERIFIED",
                json!({"buk": name, "reason": "not verified", "failed": failed}),
            ));
        }
        Ok(())
    }

    /// The lock of installing `arch` beside the installed Buks, `others` being the
    /// archives given.
    fn buk_lock(
        &mut self,
        arch: &Value,
        others: &[Value],
        installed: &BTreeMap<String, Value>,
    ) -> Result<Value, BpaError> {
        let m = &arch["manifest"];
        let entry = |a: &Value| json!({"manifest": a["manifest"], "root": a["root"]});
        let mut avail = vec![entry(arch)];
        avail.extend(others.iter().map(entry));
        let mut inst = Vec::new();
        for (n, b) in installed {
            if Some(n.as_str()) == s(m, "name") {
                continue;
            }
            if let Some(a) = self.buk_archive(s(b, "archive_root").unwrap_or_default())? {
                avail.push(entry(&a));
                inst.push(json!({"name": n, "version": b["version"]}));
            }
        }
        // the installed Buks stay in the selection: an upgrade must suit those that
        // depend on it
        let exact = |v: &Value| format!("={}", v.as_str().unwrap_or_default());
        let mut reqs = vec![json!({"name": m["name"], "range": exact(&m["version"])})];
        reqs.extend(inst.iter().map(
            |x| json!({"name": x["name"], "range": exact(&x["version"]), "by": "(installed)"}),
        ));
        buk::resolve(
            &json!({"requirements": reqs, "available": avail, "installed": inst, "abi": ABI}),
        )
    }

    fn buk_declared(&self, name: &str) -> Option<&Value> {
        if ubos_model::is_genesis(name) {
            return None;
        }
        self.registry.decl(name).ok()
    }

    /// What installing `arch` over the installed archive `old` does on a branch: class
    /// steps, object changes and the items of the record.
    fn buk_changes(
        &mut self,
        branch: &str,
        arch: &Value,
        old: Option<&Value>,
        branch_kind: &str,
    ) -> Result<Prep, BpaError> {
        let (m, content) = (&arch["manifest"], &arch["content"]);
        let buk_name = s(m, "name").unwrap_or_default();
        let owned = &m["namespaces"];
        let mut prep = Prep {
            items: Vec::new(),
            changes: Vec::new(),
            entries: Vec::new(),
            class_changes: Vec::new(),
            new_classes: Vec::new(),
            new_value_types: Vec::new(),
            decls: BTreeMap::new(),
        };
        let old_items: BTreeMap<String, Value> = old
            .iter()
            .flat_map(|o| list(&o["items"]))
            .map(|x| (s(x, "path").unwrap_or_default().to_string(), x.clone()))
            .collect();
        let none = json!({});
        let old_content = old.map_or(&none, |o| &o["content"]);
        let today = self.today();
        let of = |x: &Value| content[s(x, "path").unwrap_or_default()].clone();
        // the migrations by class and by the schema version they start from: an archive
        // holds one for every step that has a lens, and a class change takes the one of
        // its own step (DEC-139 item 2)
        let migrations: BTreeMap<(String, i64), Value> = list(&arch["items"])
            .filter(|x| s(x, "kind") == Some("migration"))
            .map(|x| {
                let c = of(x);
                let from = c["from"].as_i64().unwrap_or_default();
                ((s(&c, "class").unwrap_or_default().to_string(), from), c)
            })
            .collect();
        for x in list(&arch["items"]) {
            let c = of(x);
            let path = s(x, "path").unwrap_or_default();
            let kind = s(x, "kind").unwrap_or_default();
            let mut it = json!({"path": path, "kind": kind, "content_id": x["content_id"]});
            match kind {
                // STD-PKG-003 (1.0-rc12, FG-4): a value type is declared once for the VAE
                // and does not change
                "value_type" => {
                    let name = s(&c, "name").unwrap_or_default();
                    it["value_type"] = json!(name);
                    let holder = self.registry.packages.value_types.get(name).cloned();
                    match self.registry.value_types().get(name) {
                        Some(_) if holder.as_deref() != Some(buk_name) => {
                            return Err(bad(
                                "PKG.NAMESPACE_VIOLATION",
                                json!({"path": path, "value_type": name, "held_by": holder,
                                       "reason": "the value type is declared outside the Buk"}),
                            ));
                        }
                        Some(cur) if *cur != c => {
                            return Err(bad(
                                "PKG.VALIDATION_FAILED",
                                json!({"findings": [{"path": path, "value_type": name,
                                    "reason": "the declaration of a value type does not change"}]}),
                            ));
                        }
                        Some(_) => {}
                        None => {
                            prep.new_value_types.push(c.clone());
                            prep.entries.push((
                                None,
                                json!({"path": path, "op": "add", "value_type": name}),
                            ));
                        }
                    }
                }
                // STD-PKG-003 (1.0-rc12): an opening entry is appended once
                "opening_entry" => {
                    let eid = s(&c, "entry_id").unwrap_or_default();
                    let class = s(&c, "class").unwrap_or_default();
                    it["class"] = json!(class);
                    it["entry_id"] = json!(eid);
                    let prev = old_items.get(path);
                    if !list(&c["branch_kinds"]).any(|k| k == branch_kind) {
                        it["skipped"] = json!(true);
                    } else if self.buk_entry(branch, eid)? {
                        if prev.is_none_or(|p| p["content_id"] != x["content_id"]) {
                            let reason = if prev.is_some() {
                                "an opening entry does not change"
                            } else {
                                "the entry exists outside the Buk"
                            };
                            return Err(bad(
                                "PKG.VALIDATION_FAILED",
                                json!({"findings": [{"path": path, "entry_id": eid,
                                                     "reason": reason}]}),
                            ));
                        }
                    } else {
                        prep.changes.push(json!({"op": "append", "class": class,
                            "entry_id": eid, "ledger_key": c["ledger_key"], "body": c["body"],
                            "valid_at": c["valid_at"]}));
                        prep.entries.push((
                            Some(("seed".to_string(), class.to_string())),
                            json!({"path": path, "op": "add", "entry_id": eid}),
                        ));
                    }
                }
                "class" => {
                    let name = s(&c, "name").unwrap_or_default();
                    it["class"] = json!(name);
                    let holder = self.registry.packages.classes.get(name).cloned();
                    let current = self.buk_declared(name).cloned();
                    if current.is_some() && holder.as_deref() != Some(buk_name) {
                        return Err(bad(
                            "PKG.NAMESPACE_VIOLATION",
                            json!({"path": path, "class": name, "held_by": holder,
                                   "reason": "the class is declared outside the Buk"}),
                        ));
                    }
                    if !buk::in_namespaces(s(&c, "namespace").unwrap_or_default(), owned) {
                        return Err(bad(
                            "PKG.NAMESPACE_VIOLATION",
                            json!({"path": path, "namespace": c.get("namespace"),
                                   "reason": "the namespace of the class is not one of the Buk"}),
                        ));
                    }
                    match &current {
                        None => {
                            prep.new_classes.push(c.clone());
                            prep.entries
                                .push((None, json!({"path": path, "op": "add", "class": name})));
                        }
                        // an earlier declaration (after a revert): the class stays at its
                        // schema version
                        Some(cur) if schema_version(&c) < schema_version(cur) => {}
                        Some(cur) if *cur != c => {
                            let lens = migrations
                                .get(&(name.to_string(), schema_version(cur)))
                                .and_then(|g| s(g, "lens"))
                                .map(str::to_string);
                            prep.class_changes.push((c.clone(), lens, path.to_string()));
                            prep.entries
                                .push((None, json!({"path": path, "op": "change", "class": name})));
                        }
                        Some(_) => {}
                    }
                    if current
                        .as_ref()
                        .is_none_or(|cur| schema_version(&c) >= schema_version(cur))
                    {
                        prep.decls.insert(name.to_string(), c.clone());
                    }
                }
                "object" | "seed" => {
                    let oid = s(&c, "object_id").unwrap_or_default();
                    let class = s(&c, "class").unwrap_or_default();
                    it["object_id"] = json!(oid);
                    it["class"] = json!(class);
                    if kind == "seed" && !list(&c["branch_kinds"]).any(|k| k == branch_kind) {
                        it["skipped"] = json!(true);
                        prep.items.push(it);
                        continue;
                    }
                    let cat = Some((kind.to_string(), class.to_string()));
                    let entry = |op: &str| json!({"path": path, "op": op, "object_id": oid});
                    let body = c["body"].as_object().cloned().unwrap_or_default();
                    let absent = |before: &Value, patch: &mut Map<String, Value>| {
                        for k in before.as_object().into_iter().flatten().map(|x| x.0) {
                            if !body.contains_key(k) {
                                patch.insert(k.clone(), Value::Null);
                            }
                        }
                    };
                    let found = self.buk_object(branch, oid)?;
                    // STD-OBJ-013 (1.0-rc12, CL-1): an item whose timeline a revert
                    // emptied is created again
                    let found = found.filter(|(cur, _, _)| !cur.timeline.is_empty());
                    match found {
                        None => {
                            let mut ch = json!({"op": "create", "object_id": oid, "class": class,
                                                "slug": c["slug"], "body": body});
                            if c.get("valid").is_some_and(|v| !v.is_null()) {
                                ch["valid"] = c["valid"].clone();
                            }
                            prep.changes.push(ch);
                            prep.entries.push((cat, entry("add")));
                        }
                        // an object that was ended (a removed Buk, a reverted item) is
                        // valid again from the date of the merge
                        Some((cur, false, before)) => {
                            let mut patch = body.clone();
                            absent(&before, &mut patch);
                            prep.changes.push(json!({"op": "update", "object_id": oid,
                                "base": cur.head, "body": patch, "valid": {"from": today}}));
                            prep.entries.push((cat, entry("add")));
                        }
                        Some((cur, true, _)) => match old_items.get(path) {
                            None => {
                                return Err(bad(
                                    "PKG.VALIDATION_FAILED",
                                    json!({"findings": [{"path": path, "object_id": oid,
                                        "reason": "the object exists outside the Buk"}]}),
                                ));
                            }
                            Some(prev) if prev["content_id"] != x["content_id"] => {
                                let before = old_content[path]
                                    .get("body")
                                    .cloned()
                                    .unwrap_or_else(|| json!({}));
                                let mut patch: Map<String, Value> = body
                                    .iter()
                                    .filter(|(k, v)| before.get(k.as_str()) != Some(v))
                                    .map(|(k, v)| (k.clone(), v.clone()))
                                    .collect();
                                absent(&before, &mut patch);
                                if cur.class != class {
                                    return Err(bad(
                                        "PKG.VALIDATION_FAILED",
                                        json!({"findings": [{"path": path,
                                            "reason": "an item keeps the class of its object"}]}),
                                    ));
                                }
                                prep.changes.push(json!({"op": "update", "object_id": oid,
                                    "base": cur.head, "body": patch}));
                                prep.entries.push((cat, entry("change")));
                            }
                            Some(_) => {}
                        },
                    }
                }
                _ => {}
            }
            prep.items.push(it);
        }
        // an asset the new version no longer ships is ended; seed data stays
        for (path, x) in &old_items {
            if content.get(path).is_some() || s(x, "kind") != Some("object") {
                continue;
            }
            let oc = &old_content[path];
            let oid = s(oc, "object_id").unwrap_or_default();
            if let Some((cur, true, _)) = self.buk_object(branch, oid)? {
                prep.changes
                    .push(json!({"op": "end", "object_id": oid, "base": cur.head,
                                         "valid": {"from": today}}));
                prep.entries.push((
                    Some((
                        "object".to_string(),
                        s(oc, "class").unwrap_or_default().to_string(),
                    )),
                    json!({"path": path, "op": "remove", "object_id": oid}),
                ));
            }
        }
        Ok(prep)
    }

    /// Make a prepared installation effective on `branch`: the class declarations and
    /// changes, then one commit with the content and the record. Returns the class steps
    /// and the `cseq` of the commit.
    #[allow(clippy::too_many_arguments)]
    fn buk_apply(
        &mut self,
        branch: &str,
        arch: &Value,
        prep: &Prep,
        lock: &Value,
        action: &str,
        via: Option<&str>,
        who: &str,
        verification: Option<&Value>,
    ) -> Result<(Vec<Value>, Value), BpaError> {
        let m = &arch["manifest"];
        let name = s(m, "name").unwrap_or_default().to_string();
        // the archive first: it is content-addressed, and the record refers to it
        self.buk_keep(arch)?;
        if !prep.new_value_types.is_empty() {
            let mut all: Vec<Value> = self.registry.value_types().values().cloned().collect();
            all.extend(prep.new_value_types.iter().cloned());
            self.load_genesis(&json!([]), Some(&json!(all)))?;
            for d in &prep.new_value_types {
                self.buk_own_type(s(d, "name").unwrap_or_default(), &name)?;
            }
        }
        if !prep.new_classes.is_empty() {
            self.load_genesis(&json!(prep.new_classes), None)?;
        }
        for c in &prep.new_classes {
            self.buk_own(s(c, "name").unwrap_or_default(), &name)?;
        }
        let is_lens = |ch: &Value| s(ch, "class") == Some(ubos_model::lens::LENS_CLASS);
        let mut changes = prep.changes.clone();
        let mut steps = Vec::new();
        if !prep.class_changes.is_empty() && changes.iter().any(is_lens) {
            // the lenses of the class changes are committed first: a class change reads
            // its lens
            let lenses: Vec<Value> = changes.iter().filter(|c| is_lens(c)).cloned().collect();
            self.buk_commit(branch, lenses, None)?;
            changes.retain(|c| !is_lens(c));
        }
        for (decl, lens, _) in &prep.class_changes {
            let mut inp = json!({"branch": branch, "class": decl});
            if let Some(l) = lens {
                inp["lens"] = arch["content"][l]["object_id"].clone();
            }
            steps.push(self.change_class(&inp)?);
            self.buk_own(s(decl, "name").unwrap_or_default(), &name)?;
        }
        let old = self.buk_records(branch)?.remove(&name);
        let classes: Map<String, Value> = list(&arch["items"])
            .filter(|x| s(x, "kind") == Some("class"))
            .map(|x| &arch["content"][s(x, "path").unwrap_or_default()])
            .map(|c| {
                (
                    s(c, "name").unwrap_or_default().to_string(),
                    json!(schema_version(c)),
                )
            })
            .collect();
        let before = old.as_ref().map(|o| o.2["configuration"].clone());
        let conf: Map<String, Value> = list(&m["configuration"])
            .map(|c| {
                let k = s(c, "name").unwrap_or_default();
                let v = before.as_ref().and_then(|b| b.get(k)).cloned();
                (k.to_string(), v.unwrap_or(Value::Null))
            })
            .collect();
        let mut hist: Vec<Value> = old
            .iter()
            .flat_map(|o| list(&o.2["history"]))
            .cloned()
            .collect();
        let mut entry =
            json!({"action": action, "version": m["version"], "by": who, "at": self.now});
        if let Some(o) = &old
            && s(&o.2, "status") == Some("installed")
            && action == "upgrade"
        {
            entry["from_version"] = o.2["version"].clone();
        }
        if let Some(cs) = via {
            entry["change_set"] = json!(cs);
        }
        hist.push(entry);
        let body = json!({"name": name, "version": m["version"], "publisher": m["publisher"],
            "archive_root": arch["root"], "status": "installed", "namespaces": m["namespaces"],
            "dependencies": m["dependencies"], "lock": lock, "classes": classes,
            "items": prep.items, "configuration": conf, "history": hist,
            "genesis": m.get("genesis").is_some_and(|g| g == &json!(true) || g == &json!(1)),
            "description": m["description"], "staged": null,
            "verification": verification
                .map(|v| json!({"status": v["status"], "verified_by": v["verified_by"]}))});
        let rid = buk::record_id(&name);
        changes.push(match &old {
            None => json!({"op": "create", "object_id": rid, "class": RECORD,
                           "slug": buk::record_slug(&name), "body": body}),
            Some(o) => json!({"op": "update", "object_id": rid, "base": o.1.head, "body": body}),
        });
        let r = self.buk_commit(branch, changes, Some(who))?;
        Ok((steps, r["cseq"].clone()))
    }

    /// Classes the archive declares at a schema version below the current one.
    fn buk_older(&self, arch: &Value) -> BTreeMap<String, i64> {
        list(&arch["items"])
            .filter(|x| s(x, "kind") == Some("class"))
            .map(|x| &arch["content"][s(x, "path").unwrap_or_default()])
            .filter_map(|c| {
                let name = s(c, "name")?;
                let cur = self.buk_declared(name)?;
                (schema_version(c) < schema_version(cur))
                    .then(|| (name.to_string(), schema_version(c)))
            })
            .collect()
    }

    /// STD-PKG-003 (1.0-rc12, finding LV-1): the isolated sandbox of a scenario with a
    /// clock — a VAE of its own that holds the genesis classes and the Buks installed on
    /// `branch` (with `arch`), installed as at bootstrap, and nothing else; its clock
    /// stands at `clock`. It lives in memory and is discarded after the run.
    fn buk_isolated(
        &mut self,
        branch: &str,
        arch: &Value,
        clock: &str,
    ) -> Result<Engine, BpaError> {
        let mut iso = Engine::new(Box::new(ubos_store::MemStore::default()))?;
        iso.load_genesis(&json!([]), None)?;
        iso.now = clock.to_string();
        iso.l2 = self.l2;
        for did in self.buk_trusted("publisher")?.values() {
            iso.buk_trust(&json!({"did": did}))?;
        }
        let mut archives: BTreeMap<String, Value> = BTreeMap::new();
        for (n, b) in self.buk_installed(branch)? {
            if let Some(a) = self.buk_archive(s(&b, "archive_root").unwrap_or_default())? {
                archives.insert(n, a);
            }
        }
        archives.insert(
            s(&arch["manifest"], "name").unwrap_or_default().to_string(),
            arch.clone(),
        );
        fn visit(
            n: &str,
            archives: &BTreeMap<String, Value>,
            done: &mut Vec<String>,
            iso: &mut Engine,
        ) -> Result<(), BpaError> {
            let Some(a) = archives.get(n) else {
                return Ok(());
            };
            if done.iter().any(|d| d == n) {
                return Ok(());
            }
            done.push(n.to_string());
            let mut deps: Vec<&str> = list(&a["manifest"]["dependencies"])
                .filter_map(|d| s(d, "name"))
                .collect();
            deps.sort_unstable();
            for d in deps {
                visit(d, archives, done, iso)?;
            }
            iso.buk_place(a)
        }
        let mut done = Vec::new();
        for n in archives.keys() {
            visit(n, &archives, &mut done, &mut iso)?;
        }
        Ok(iso)
    }

    /// Run the scenarios of a Buk; the findings. A scenario with a clock runs in an
    /// isolated sandbox (1.0-rc12), any other on a sandbox branch of `branch`, which is
    /// removed after the run (finding PK-2).
    fn buk_scenarios(&mut self, branch: &str, arch: &Value) -> Result<Vec<Value>, BpaError> {
        let name = s(&arch["manifest"], "name").unwrap_or_default().to_string();
        let slug = buk::record_slug(&name);
        let mut findings = Vec::new();
        let scenarios: Vec<Value> = list(&arch["items"])
            .filter(|x| s(x, "kind") == Some("scenario"))
            .map(|x| arch["content"][s(x, "path").unwrap_or_default()].clone())
            .collect();
        for (n, sc) in scenarios.iter().enumerate() {
            if let Some(clock) = s(sc, "clock") {
                match self.buk_isolated(branch, arch, clock) {
                    Ok(mut iso) => {
                        iso.buk_scenario_isolated(arch, sc, &mut findings);
                    }
                    Err(e) => {
                        findings.push(json!({"scenario": sc["name"], "step": 0, "got": e.code}))
                    }
                }
                continue;
            }
            let sb = match branch.strip_prefix("sandbox/") {
                Some(tail) => format!("sandbox/{tail}-{}-{n}", &slug[4..]),
                None => format!("sandbox/{slug}-{n}"),
            };
            self.other("create_branch", &json!({"name": sb, "from": branch}))?;
            self.buk_scenario(&sb, arch, sc, &mut findings);
            self.buk_drop_branch(&sb)?;
        }
        Ok(findings)
    }

    /// One scenario with a clock on this VAE, the isolated sandbox of
    /// [`Engine::buk_isolated`]: on a branch of it, as a scenario without a clock runs on a
    /// sandbox branch of the target — the logic of a Buk that is installed without a
    /// verification record runs there (PH-3 step 4). The branch has no expiry: the clock
    /// of a scenario may move by any time, and the sandbox is discarded with the scenario
    /// (finding LV-22, DEC-121). What the failing step gave, as [`Engine::buk_scenario`].
    fn buk_scenario_isolated(
        &mut self,
        arch: &Value,
        sc: &Value,
        findings: &mut Vec<Value>,
    ) -> Option<Value> {
        let sb = "feature/scenario";
        let made = self
            .other("create_branch", &json!({"name": sb, "from": "main"}))
            .and_then(|_| self.branch_permanent(sb));
        match made {
            Ok(_) => self.buk_scenario(sb, arch, sc, findings),
            Err(e) => {
                findings.push(json!({"scenario": sc["name"], "step": 0, "got": e.code}));
                None
            }
        }
    }

    /// Remove a branch a trial made (STD-PKG-020 since 1.0-rc12, finding PK-2): with what
    /// was scheduled on it.
    fn buk_drop_branch(&mut self, branch: &str) -> Result<(), BpaError> {
        let ids: Vec<String> = self
            .store
            .timers()?
            .iter()
            .filter(|t| t["key"][0].as_str() == Some(branch))
            .filter_map(|t| s(t, "id").map(str::to_string))
            .collect();
        if !ids.is_empty() {
            self.store.remove_timers(&ids)?;
        }
        self.branch_cache.remove(branch);
        self.store.drop_branch(branch)
    }

    /// One scenario on the branch `sb` of this VAE; its first failing step is a finding.
    /// The steps run without access control (PH-3 step 3): a scenario declares no
    /// directory of principals, so the policies of the sandbox — those of the target and
    /// those the Buk ships — are not asked. The `role` a step names (STD-PKG-003 since
    /// 1.0-rc13) is what the guards and rules of the step read (`ctx.role`) and what an
    /// approval requirement on roles sees.
    ///
    /// Returns what the failing step gave, for a developer (`forge test`): the finding of
    /// a record states the step and the code only.
    fn buk_scenario(
        &mut self,
        sb: &str,
        arch: &Value,
        sc: &Value,
        findings: &mut Vec<Value>,
    ) -> Option<Value> {
        let before = std::mem::replace(&mut self.authz.suspended, true);
        let actual = self.buk_scenario_steps(sb, arch, sc, findings);
        self.authz.suspended = before;
        actual
    }

    fn buk_scenario_steps(
        &mut self,
        sb: &str,
        arch: &Value,
        sc: &Value,
        findings: &mut Vec<Value>,
    ) -> Option<Value> {
        let name = s(&arch["manifest"], "name").unwrap_or_default();
        if sc
            .get("configuration")
            .is_some_and(|c| c.as_object().is_some_and(|o| !o.is_empty()))
            && let Err(e) = self
                .buk_configure(&json!({"branch": sb, "buk": name, "values": sc["configuration"]}))
        {
            findings.push(json!({"scenario": sc["name"], "step": 0, "got": e.code}));
            return Some(json!({"error": e.code, "message": e.message, "details": e.details}));
        }
        let mut results: BTreeMap<String, Value> = BTreeMap::new();
        for (k, st) in list(&sc["steps"]).enumerate() {
            let k = k + 1;
            let run = step_refs(st, &results).and_then(|st| {
                let r = self.buk_step(sb, arch, &st)?;
                Ok((st, r))
            });
            match run {
                Ok((st, (got, full))) => {
                    if let Some(l) = s(&st, "label") {
                        results.insert(l.to_string(), full);
                    }
                    if let Some(e) = st.get("error").filter(|e| !e.is_null()) {
                        findings.push(json!({"scenario": sc["name"], "step": k,
                                             "expected": e, "got": "ok"}));
                        return Some(got);
                    }
                    if let Some(x) = st.get("expect")
                        && !crate::vectors::subset(x, &got)
                    {
                        findings.push(json!({"scenario": sc["name"], "step": k,
                            "reason": "the result is not the expected one"}));
                        return Some(got);
                    }
                }
                Err(e) => {
                    if s(st, "error") != Some(e.code) {
                        let mut f = json!({"scenario": sc["name"], "step": k, "got": e.code});
                        if let Some(x) = st.get("error").filter(|x| !x.is_null()) {
                            f["expected"] = x.clone();
                        }
                        findings.push(f);
                        return Some(
                            json!({"error": e.code, "message": e.message, "details": e.details}),
                        );
                    }
                }
            }
        }
        None
    }

    /// One step of a scenario: a commit, a call, a read, an advance of the clock or a
    /// decision on a pending change; what it gives — the value an `expect` is compared
    /// with, and the full result a `label` keeps.
    fn buk_step(&mut self, sb: &str, arch: &Value, st: &Value) -> Result<(Value, Value), BpaError> {
        let older = self.buk_older(arch);
        // the principal of the step and, since 1.0-rc13, the role it acts in
        let role = s(st, "role").filter(|r| !r.is_empty());
        let process = s(st, "as").map(|p| {
            let mut p = json!({"initiator": p});
            if let Some(r) = role {
                p["role"] = json!(r);
            }
            p
        });
        match s(st, "do") {
            // STD-PKG-003 since 1.0-rc13 (finding LV-18): a step decides, rejects or
            // reassigns the pending change an earlier step stored
            Some(kind @ ("approve" | "reject" | "reassign")) => {
                let mut inp = json!({"pending_change_id": st.get("pending_change")});
                if let Some(c) = s(st, "comment").filter(|c| !c.is_empty()) {
                    inp["comment"] = json!(c);
                }
                let r = if kind == "reassign" {
                    inp["principal"] = st["as"].clone();
                    inp["to"] = st["to"].clone();
                    self.reassign_pending_change(&inp)?
                } else {
                    inp["approver"] = st["as"].clone();
                    inp["decision"] = json!(kind);
                    if let Some(r) = role {
                        inp["roles"] = json!([r]);
                    }
                    self.approve(&inp)?
                };
                Ok((r.clone(), r))
            }
            Some("advance") => {
                // the clock of an isolated sandbox moves: the timers that fall due fire
                self.now = s(st, "to").unwrap_or_default().to_string();
                self.tick()?;
                self.workflow_timers()?;
                Ok((Value::Null, Value::Null))
            }
            Some("commit") => {
                // a scenario writes in the schema versions its Buk declares (STD-CLS-061)
                let mut changes: Vec<Value> = list(&st["changes"]).cloned().collect();
                if !older.is_empty() {
                    for ch in changes.iter_mut() {
                        let class = match s(ch, "class") {
                            Some(c) => Some(c.to_string()),
                            None => self
                                .buk_object(sb, s(ch, "object_id").unwrap_or_default())?
                                .map(|o| o.0.class),
                        };
                        if let Some(v) = class.and_then(|c| older.get(&c))
                            && ch.get("schema_version").is_none()
                        {
                            ch["schema_version"] = json!(v);
                        }
                    }
                }
                let mut inp = json!({"branch": sb, "changes": changes});
                if let Some(p) = process {
                    inp["process"] = p;
                }
                let r = self.commit(&inp)?;
                Ok((r.clone(), r))
            }
            Some("call") => {
                let params = st.get("params").filter(|p| !p.is_null()).cloned();
                let mut inp = json!({"branch": sb, "target": st.get("target"),
                    "port": st.get("port"), "params": params.unwrap_or_else(|| json!({}))});
                if let Some(p) = process {
                    inp["process"] = p;
                }
                if let Some(r) = role {
                    inp["ctx"] = json!({"role": r});
                }
                if st["defer"] == json!(true) {
                    inp["defer"] = json!(true);
                }
                let r = self.execute(&inp)?;
                Ok((r.get("result").cloned().unwrap_or(Value::Null), r))
            }
            _ => {
                let reference = st.get("object").cloned().unwrap_or(Value::Null);
                let found = self.buk_ref(sb, &reference);
                let oid = match &found {
                    Some((oid, _)) => json!(oid),
                    None => reference,
                };
                let mut inp = json!({"branch": sb, "object_id": oid});
                if let Some(a) = st.get("asof").filter(|a| !a.is_null()) {
                    inp["asof"] = a.clone();
                }
                if let Some(v) = found.and_then(|(_, o)| older.get(&o.class).copied()) {
                    inp["schema_version"] = json!(v);
                }
                let r = self.read(&inp)?;
                Ok((r.get("body").cloned().unwrap_or(Value::Null), r))
            }
        }
    }

    /// The linearization of a class the registry or the declarations of a Buk know.
    fn buk_lin(&self, decls: &BTreeMap<String, Value>, class: &str) -> Vec<String> {
        if let Ok(c) = self.registry.class(class) {
            return c.linearization.clone();
        }
        let mut out: Vec<String> = Vec::new();
        let mut at = Some(class.to_string());
        while let Some(c) = at.take() {
            if out.contains(&c) {
                break;
            }
            if let Some(d) = decls.get(&c) {
                out.push(c);
                at = s(d, "parent").map(str::to_string);
            } else if let Ok(k) = self.registry.class(&c) {
                out.extend(k.linearization.iter().cloned());
            }
        }
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn buk_plan(
        &mut self,
        arch: &Value,
        prep: &Prep,
        action: &str,
        old_version: Option<&str>,
        lock: &Value,
        class_changes: &[Value],
        reversible: bool,
        also: &[Value],
    ) -> Value {
        let m = &arch["manifest"];
        let mut cats: BTreeMap<&str, (u64, u64, u64, Vec<Value>)> = CATEGORIES
            .iter()
            .map(|c| (*c, (0, 0, 0, Vec::new())))
            .collect();
        let mut objects = Vec::new();
        for (cat, e) in &prep.entries {
            let key = match cat {
                None => "classes",
                Some((kind, class)) => {
                    let op = match s(e, "op") {
                        Some("add") => "added",
                        Some("change") => "changed",
                        _ => "ended",
                    };
                    if e.get("object_id").is_some() {
                        objects
                            .push(json!({"object_id": e["object_id"], "class": class, "op": op}));
                    }
                    buk::category(kind, &self.buk_lin(&prep.decls, class), class)
                }
            };
            let c = cats.get_mut(key).expect("category");
            match s(e, "op") {
                Some("add") => c.0 += 1,
                Some("change") => c.1 += 1,
                _ => c.2 += 1,
            }
            c.3.push(e.clone());
        }
        let conf: Vec<Value> = list(&m["configuration"])
            .map(|c| json!({"name": c["name"], "type": c["type"], "required": c["required"] == json!(true)}))
            .collect();
        if let Some(c) = cats.get_mut("configuration") {
            c.0 = conf.len() as u64;
            c.3 = conf;
        }
        let cats: Map<String, Value> = cats
            .into_iter()
            .map(|(k, (a, c, r, items))| {
                (
                    k.to_string(),
                    json!({"add": a, "change": c, "remove": r, "items": items, "count": a + c + r}),
                )
            })
            .collect();
        objects.sort_by(|a, b| s(a, "object_id").cmp(&s(b, "object_id")));
        let packages: Vec<Value> = list(&lock["packages"])
            .map(|p| json!({"name": p["name"], "version": p["version"]}))
            .collect();
        let mut plan = json!({"buk": m["name"], "version": m["version"], "action": action,
            "archive_root": arch["root"], "categories": cats, "objects": objects,
            "capabilities": m["capabilities"], "packages": packages,
            "class_changes": class_changes, "reversible": reversible, "warnings": []});
        if let Some(v) = old_version {
            plan["from_version"] = json!(v);
        }
        if !also.is_empty() {
            plan["also"] = json!(also);
        }
        plan
    }

    /// An `object` item is an asset; data is shipped as seed.
    fn buk_check_assets(&self, arch: &Value, prep: &Prep) -> Result<(), BpaError> {
        for x in list(&arch["items"]) {
            let kind = s(x, "kind").unwrap_or_default();
            if !matches!(kind, "object" | "seed") {
                continue;
            }
            let c = &arch["content"][s(x, "path").unwrap_or_default()];
            let lin = self.buk_lin(&prep.decls, s(c, "class").unwrap_or_default());
            if lin.is_empty() {
                return Err(bad(
                    "PKG.VALIDATION_FAILED",
                    json!({"findings": [{"path": x["path"], "reason": "unknown class",
                                         "class": c["class"]}]}),
                ));
            }
            if kind == "object" && !ASSET_ROOTS.iter().any(|r| lin.iter().any(|l| l == r)) {
                return Err(bad(
                    "PKG.ARCHIVE_INVALID",
                    json!({"path": x["path"], "reason": "an object item is an asset; data is a seed"}),
                ));
            }
        }
        Ok(())
    }

    /// The archives a staging installs, dependencies first, with the lock.
    fn buk_sequence(
        &mut self,
        target: &str,
        arch: &Value,
        others: &[Value],
        verifications: &[Value],
        protected: bool,
    ) -> Result<(Vec<Todo>, Value), BpaError> {
        let (_, ver) = self.buk_admit(arch, protected, verifications)?;
        let installed = self.buk_installed(target)?;
        for a in others {
            buk::check_archive(a)?;
        }
        let lock = self.buk_lock(arch, others, &installed)?;
        let names: BTreeMap<String, Value> = list(&lock["packages"])
            .map(|p| (s(p, "name").unwrap_or_default().to_string(), p.clone()))
            .collect();
        fn visit(n: &str, names: &BTreeMap<String, Value>, order: &mut Vec<String>) {
            if order.iter().any(|x| x == n) {
                return;
            }
            let deps: Vec<String> = names
                .get(n)
                .and_then(|p| p["dependencies"].as_object())
                .map(|d| d.keys().cloned().collect())
                .unwrap_or_default();
            for d in deps {
                if names.contains_key(&d) {
                    visit(&d, names, order);
                }
            }
            order.push(n.to_string());
        }
        let mut order = Vec::new();
        for n in names.keys() {
            visit(n, &names, &mut order);
        }
        let mut todo = Vec::new();
        for n in &order {
            let p = &names[n];
            let cur = installed.get(n);
            if cur.is_some_and(|c| {
                c["version"] == p["version"] && c["archive_root"] == p["archive_root"]
            }) {
                continue;
            }
            let a = std::iter::once(arch)
                .chain(others.iter())
                .rfind(|a| a["root"] == p["archive_root"]);
            let Some(a) = a else {
                let range = format!("={}", s(p, "version").unwrap_or_default());
                return Err(bad(
                    "PKG.RESOLUTION_FAILED",
                    json!({"conflicts": [{"kind": "missing", "buk": n, "requirements":
                        [{"range": range, "required_by": "(lock)"}]}]}),
                ));
            };
            let av = if a["root"] == arch["root"] {
                ver.clone()
            } else {
                self.buk_admit(a, protected, verifications)?.1
            };
            let from_version = cur.and_then(|c| s(c, "version")).map(str::to_string);
            if let Some(f) = &from_version
                && buk::parse_version(f)? > buk::parse_version(s(p, "version").unwrap_or_default())?
            {
                return Err(bad(
                    "PKG.RESOLUTION_FAILED",
                    json!({"conflicts": [{"kind": "downgrade", "buk": n, "installed": f,
                                          "requested": p["version"]}]}),
                ));
            }
            if let Some(rec) = &av {
                // STD-PKG-051 (1.0-rc12, finding DM-1): the record was made over what the
                // installation finds
                let mut deps: BTreeSet<String> = BTreeSet::new();
                let mut stack: Vec<String> = p["dependencies"]
                    .as_object()
                    .map(|d| d.keys().cloned().collect())
                    .unwrap_or_default();
                while let Some(d) = stack.pop() {
                    if deps.insert(d.clone()) {
                        stack.extend(
                            names
                                .get(&d)
                                .and_then(|x| x["dependencies"].as_object())
                                .into_iter()
                                .flat_map(|m| m.keys().cloned()),
                        );
                    }
                }
                let mut roots: Vec<&Value> = deps
                    .iter()
                    .filter_map(|d| names.get(d))
                    .map(|x| &x["archive_root"])
                    .collect();
                roots.sort_by(|a, b| a.as_str().cmp(&b.as_str()));
                let previous = cur.map_or(Value::Null, |c| c["archive_root"].clone());
                for (k, want, what, found) in [
                    ("previous_root", previous, "installed version", "installed"),
                    (
                        "dependency_roots",
                        json!(roots),
                        "set of dependencies",
                        "locked",
                    ),
                ] {
                    let Some(stated) = rec.get(k) else {
                        return Err(bad(
                            "PKG.NOT_VERIFIED",
                            json!({"buk": n, "reason": format!("the record does not state {k}")}),
                        ));
                    };
                    if *stated != want {
                        let mut d = json!({"buk": n,
                            "reason": format!("the record was made over another {what}")});
                        d[k] = stated.clone();
                        d[found] = want;
                        return Err(bad("PKG.NOT_VERIFIED", d));
                    }
                }
            }
            todo.push(Todo {
                archive: a.clone(),
                action: if cur.is_some() { "upgrade" } else { "install" }.to_string(),
                from_version,
                verification: av,
            });
        }
        Ok((todo, lock))
    }

    /// Prepare and apply one archive on `branch`; the preparation and the class steps.
    fn buk_one(
        &mut self,
        branch: &str,
        t: &Todo,
        lock: &Value,
        via: Option<&str>,
        who: &str,
        kind: &str,
    ) -> Result<(Prep, Vec<Value>, Value), BpaError> {
        let arch = &t.archive;
        let rec = self
            .buk_records(branch)?
            .remove(s(&arch["manifest"], "name").unwrap_or_default());
        let old = match &rec {
            Some((_, _, b)) if matches!(s(b, "status"), Some("installed" | "removed")) => {
                self.buk_archive(s(b, "archive_root").unwrap_or_default())?
            }
            _ => None,
        };
        let prep = self.buk_changes(branch, arch, old.as_ref(), kind)?;
        self.buk_check_assets(arch, &prep)?;
        let (steps, cseq) = self.buk_apply(
            branch,
            arch,
            &prep,
            lock,
            &t.action,
            via,
            who,
            t.verification.as_ref(),
        )?;
        if PROTECTED_LINES.contains(&kind) {
            let findings = self.buk_logic(branch, arch)?;
            if !findings.is_empty() {
                return Err(bad("PKG.VALIDATION_FAILED", json!({"findings": findings})));
            }
        }
        Ok((prep, steps, cseq))
    }

    /// The logic assets of a Buk are verified (STD-CTX-023) where it is installed on a
    /// protected line and when it is verified; the findings of those that fail.
    fn buk_logic(&mut self, branch: &str, arch: &Value) -> Result<Vec<Value>, BpaError> {
        let mut findings = Vec::new();
        for x in list(&arch["items"]) {
            let c = &arch["content"][s(x, "path").unwrap_or_default()];
            let asset = self
                .registry
                .class(s(c, "class").unwrap_or_default())
                .is_ok_and(|k| k.linearization.iter().any(|l| l == "LogicAsset"));
            if s(x, "kind") != Some("object") || !asset {
                continue;
            }
            let oid = s(c, "object_id").unwrap_or_default();
            let Some((_, _, body)) = self.buk_object(branch, oid)? else {
                continue;
            };
            if matches!(s(&body, "state"), Some("verified" | "deprecated"))
                && self.asset_verified(&body)?
            {
                continue;
            }
            let res = self.verify_asset(branch, oid, None)?;
            if res["verified"] != json!(true) {
                let failed: Vec<&Value> = list(&res["record"]["checks"])
                    .filter(|k| s(k, "result") != Some("pass"))
                    .map(|k| &k["name"])
                    .collect();
                findings.push(json!({"path": x["path"], "failed": failed}));
            }
        }
        Ok(findings)
    }

    /// Run `f` on a sandbox branch made from `from`. The trial leaves no change (STD-PKG-020
    /// since 1.0-rc12, finding PK-2): what it declared is taken back, the archives it
    /// installed are not stored, and its branch is removed.
    fn buk_trial<T>(
        &mut self,
        from: &str,
        f: impl FnOnce(&mut Engine, &str) -> Result<T, BpaError>,
    ) -> Result<T, BpaError> {
        let n = self.store.next_counter("buk:trial")?;
        let branch = format!("sandbox/pkg-{n}");
        self.other("create_branch", &json!({"name": branch, "from": from}))?;
        let registry = self.registry.clone();
        let instances = self.instances.clone();
        let next = self.next_process;
        self.registry.packages.trial = true;
        let r = f(self, &branch);
        let declared = self.registry.declarations() != registry.declarations()
            || self.registry.value_types() != registry.value_types();
        self.registry = registry;
        self.instances = instances;
        self.next_process = next;
        self.rules.clear();
        self.authz.clear();
        if declared {
            self.store.put_meta(
                "genesis",
                &json!({"classes": self.registry.declarations(),
                    "value_types": self.registry.value_types().values().collect::<Vec<_>>()}),
            )?;
            self.ensure_ref_rows()?;
            self.sync_class_projections()?;
        }
        // the trial schedules nothing and its branch does not stay
        self.buk_drop_branch(&branch)?;
        r
    }

    fn buk_change_set_id(i: &Value) -> Result<String, BpaError> {
        s(i, "change_set")
            .filter(|c| names::matches("uuid", c))
            .map(str::to_string)
            .ok_or_else(|| invalid("a change set id is a UUID"))
    }

    fn buk_loader_free(&mut self, loader: &str) -> Result<(), BpaError> {
        if self.store.branch(loader)?.is_some() {
            return Err(bad("TXN.ALREADY_EXISTS", json!({"branch": loader})));
        }
        names::check_name("branch-name", loader)
    }

    /// `buk_install {archive, with?, target?, change_set, principal?, grants?,
    /// verifications?, loader?}`: stage a Buk on a loader branch and open its change set;
    /// nothing of the target changes (STD-PKG-020…022, -030).
    pub fn buk_install(&mut self, i: &Value) -> Result<Value, BpaError> {
        let arch = i.get("archive").cloned().unwrap_or(Value::Null);
        let target = s(i, "target").unwrap_or("main").to_string();
        let now = self.now.clone();
        Repo::new(self.store.as_mut(), &self.registry).check_active(&target, &now)?;
        let kind = self.branch_meta(&target)?.kind.clone();
        let protected = PROTECTED_LINES.contains(&kind.as_str());
        let m = buk::check_archive(&arch)?;
        let name = s(&m, "name").unwrap_or_default().to_string();
        let version = s(&m, "version").unwrap_or_default().to_string();
        let cur = self.buk_installed(&target)?.remove(&name);
        let action = if cur.is_some() { "upgrade" } else { "install" };
        self.buk_authorize(i, &target, action)?;
        if cur
            .as_ref()
            .is_some_and(|c| c["version"] == m["version"] && c["archive_root"] == arch["root"])
        {
            return Err(bad(
                "TXN.ALREADY_EXISTS",
                json!({"buk": name, "version": version}),
            ));
        }
        let others: Vec<Value> = list(&i["with"]).cloned().collect();
        let verifications: Vec<Value> = list(&i["verifications"]).cloned().collect();
        let (todo, lock) = self.buk_sequence(&target, &arch, &others, &verifications, protected)?;
        let who = s(i, "principal")
            .filter(|p| !p.is_empty())
            .unwrap_or(&self.principal)
            .to_string();
        let cs = Self::buk_change_set_id(i)?;
        let loader = match s(i, "loader").filter(|l| !l.is_empty()) {
            Some(l) => l.to_string(),
            None => {
                let v: String = version
                    .to_lowercase()
                    .chars()
                    .map(|c| {
                        if c.is_ascii_lowercase() || c.is_ascii_digit() {
                            c
                        } else {
                            '-'
                        }
                    })
                    .collect();
                let mut dashed = String::new();
                for c in v.chars() {
                    if c != '-' || !dashed.ends_with('-') {
                        dashed.push(c);
                    }
                }
                format!("loader/{}-{dashed}", &buk::record_slug(&name)[4..])
            }
        };
        self.buk_loader_free(&loader)?;
        // the trial: the installation is made and its scenarios run on sandbox branches
        let old_version = cur
            .as_ref()
            .and_then(|c| s(c, "version"))
            .map(str::to_string);
        let plan = self.buk_trial(&target, |e, trial| {
            let mut plans: Vec<(&Todo, Prep, Vec<Value>)> = Vec::new();
            let mut reversible = true;
            for t in &todo {
                let (prep, steps, _) =
                    e.buk_one(trial, t, &lock, Some(&cs), &who, &kind)
                        .map_err(|err| {
                            if err.code.starts_with("PKG.") || err.code == "VER.CHANGE_SET_REQUIRED"
                            {
                                return err;
                            }
                            let mut f =
                                json!({"buk": t.archive["manifest"]["name"], "code": err.code});
                            if let Some(d) = err.details.filter(Value::is_object) {
                                f["details"] = d;
                            }
                            bad("PKG.VALIDATION_FAILED", json!({"findings": [f]}))
                        })?;
                let mut cc = Vec::new();
                for (step, (_, lens, _)) in steps.iter().zip(&prep.class_changes) {
                    let mut c = json!({"class": step["class"], "from": step["from"],
                        "to": step["to"], "classification": step["classification"]});
                    if let Some(l) = lens {
                        c["lens"] = json!(l);
                        if t.archive["content"][l]["body"]["one_way"] == json!(true) {
                            c["one_way"] = json!(true);
                            reversible = false;
                        }
                    }
                    cc.push(c);
                }
                plans.push((t, prep, cc));
            }
            let mut findings = Vec::new();
            for t in &todo {
                for mut f in e.buk_scenarios(trial, &t.archive)? {
                    f["buk"] = t.archive["manifest"]["name"].clone();
                    findings.push(f);
                }
            }
            if !findings.is_empty() {
                return Err(bad("PKG.VALIDATION_FAILED", json!({"findings": findings})));
            }
            let Some((last, rest)) = plans.split_last() else {
                return Err(invalid("nothing to install"));
            };
            let also: Vec<Value> = rest
                .iter()
                .map(|(t, _, _)| {
                    json!({"buk": t.archive["manifest"]["name"],
                           "version": t.archive["manifest"]["version"], "action": t.action})
                })
                .collect();
            let mut plan = e.buk_plan(
                &arch,
                &last.1,
                action,
                old_version.as_deref(),
                &lock,
                &last.2,
                reversible,
                &also,
            );
            if !also.is_empty() {
                let mut objs: Vec<Value> = list(&plan["objects"]).cloned().collect();
                for (t, prep, _) in rest {
                    let p = e.buk_plan(
                        &t.archive,
                        prep,
                        &t.action,
                        t.from_version.as_deref(),
                        &lock,
                        &[],
                        true,
                        &[],
                    );
                    objs.extend(list(&p["objects"]).cloned());
                }
                objs.sort_by(|a, b| s(a, "object_id").cmp(&s(b, "object_id")));
                plan["objects"] = json!(objs);
            }
            Ok(plan)
        })?;
        let reversible = plan["reversible"] != json!(false);
        // staging: the loader branch holds the record of what is staged
        self.other("create_branch", &json!({"name": loader, "from": target}))?;
        let rid = buk::record_id(&name);
        let staged = json!({"version": version, "archive_root": arch["root"], "action": action,
            "plan": plan, "lock_id": lock["lock_id"], "by": who, "at": self.now});
        let ch = match self.buk_records(&loader)?.remove(&name) {
            None => json!({"op": "create", "object_id": rid, "class": RECORD,
                "slug": buk::record_slug(&name),
                "body": {"name": name, "version": version, "publisher": m["publisher"],
                    "archive_root": arch["root"], "status": "staged",
                    "namespaces": m["namespaces"], "dependencies": m["dependencies"],
                    "description": m["description"], "staged": staged}}),
            Some(rec) => json!({"op": "update", "object_id": rid, "base": rec.1.head,
                                "body": {"staged": staged}}),
        };
        self.buk_commit(&loader, vec![ch], Some(&who))?;
        for t in &todo {
            let root = s(&t.archive, "root").unwrap_or_default();
            if self.buk_archive(root)?.is_none() {
                self.store.put_buk_rec("archive", root, &t.archive)?;
            }
        }
        self.change_set(
            &json!({"action": "open", "id": cs, "source": loader, "target": target,
            "title": format!("{action} {name} {version}"), "principal": who}),
        )?;
        let staged_todo: Vec<Value> = todo
            .iter()
            .map(|t| {
                json!({"root": t.archive["root"], "action": t.action,
                       "from_version": t.from_version, "verification": t.verification})
            })
            .collect();
        self.store.put_buk_rec(
            "staged",
            &cs,
            &json!({"loader": loader, "target": target, "todo": staged_todo, "lock": lock,
                "who": who, "kind": kind, "action": action, "reversible": reversible,
                "buk": name}),
        )?;
        Ok(
            json!({"buk": name, "version": version, "action": action, "loader": loader,
                  "change_set": cs, "plan": plan, "lock": lock}),
        )
    }

    /// `buk_remove {buk, target?, change_set, principal?, grants?, loader?}`: stage the
    /// removal of a Buk (STD-PKG-040).
    pub fn buk_remove(&mut self, i: &Value) -> Result<Value, BpaError> {
        let target = s(i, "target").unwrap_or("main").to_string();
        let name = s(i, "buk").unwrap_or_default().to_string();
        let now = self.now.clone();
        Repo::new(self.store.as_mut(), &self.registry).check_active(&target, &now)?;
        self.buk_authorize(i, &target, "remove")?;
        let installed = self.buk_installed(&target)?;
        let Some(cur) = installed.get(&name) else {
            return Err(not_found("the Buk is not installed on the branch"));
        };
        let dependents: Vec<Value> = installed
            .iter()
            .filter(|(_, b)| list(&b["dependencies"]).any(|d| s(d, "name") == Some(&name)))
            .map(|(n, b)| json!({"buk": n, "version": b["version"]}))
            .collect();
        if !dependents.is_empty() {
            return Err(bad(
                "PKG.DEPENDENTS_EXIST",
                json!({"buk": name, "dependents": dependents}),
            ));
        }
        let who = s(i, "principal")
            .filter(|p| !p.is_empty())
            .unwrap_or(&self.principal)
            .to_string();
        let cs = Self::buk_change_set_id(i)?;
        let mut cats: BTreeMap<&str, (u64, Vec<Value>)> =
            CATEGORIES.iter().map(|c| (*c, (0, Vec::new()))).collect();
        let mut objects = Vec::new();
        for it in list(&cur["items"]) {
            let oid = s(it, "object_id").unwrap_or_default();
            if s(it, "kind") != Some("object")
                || !matches!(self.buk_object(&target, oid)?, Some((_, true, _)))
            {
                continue;
            }
            let class = s(it, "class").unwrap_or_default();
            let lin = self.buk_lin(&BTreeMap::new(), class);
            if let Some(c) = cats.get_mut(buk::category("object", &lin, class)) {
                c.0 += 1;
                c.1.push(json!({"path": it["path"], "op": "remove", "object_id": oid}));
            }
            objects.push(json!({"object_id": oid, "class": class, "op": "ended"}));
        }
        objects.sort_by(|a, b| s(a, "object_id").cmp(&s(b, "object_id")));
        let cats: Map<String, Value> = cats
            .into_iter()
            .map(|(k, (n, items))| {
                (
                    k.to_string(),
                    json!({"add": 0, "change": 0, "remove": n, "items": items, "count": n}),
                )
            })
            .collect();
        let read_only: Vec<&String> = cur["classes"]
            .as_object()
            .map(|c| c.keys().collect())
            .unwrap_or_default();
        let plan = json!({"buk": name, "version": cur["version"], "action": "remove",
            "archive_root": cur["archive_root"], "categories": cats, "objects": objects,
            "read_only": read_only, "reversible": true, "warnings": []});
        let loader = match s(i, "loader").filter(|l| !l.is_empty()) {
            Some(l) => l.to_string(),
            None => format!("loader/{}-remove", &buk::record_slug(&name)[4..]),
        };
        self.buk_loader_free(&loader)?;
        self.other("create_branch", &json!({"name": loader, "from": target}))?;
        let rec = self
            .buk_records(&loader)?
            .remove(&name)
            .ok_or_else(|| not_found("the Buk is not installed on the branch"))?;
        self.buk_commit(
            &loader,
            vec![
                json!({"op": "update", "object_id": rec.0, "base": rec.1.head,
                "body": {"staged": {"action": "remove", "version": cur["version"],
                                    "plan": plan, "by": who, "at": self.now}}}),
            ],
            Some(&who),
        )?;
        let version = cur["version"].clone();
        self.change_set(
            &json!({"action": "open", "id": cs, "source": loader, "target": target,
            "title": format!("remove {name} {}", version.as_str().unwrap_or_default()),
            "principal": who}),
        )?;
        let kind = self.branch_meta(&target)?.kind.clone();
        self.store.put_buk_rec(
            "staged",
            &cs,
            &json!({"loader": loader, "target": target, "todo": [], "who": who,
                "action": "remove", "buk": name, "reversible": true, "kind": kind}),
        )?;
        Ok(
            json!({"buk": name, "version": version, "action": "remove", "loader": loader,
                  "change_set": cs, "plan": plan}),
        )
    }

    // ---- the merge of a Buk change set ----

    /// What a change set stages, while it is not applied.
    pub(crate) fn buk_staged(&mut self, cs: &str) -> Result<Option<Value>, BpaError> {
        Ok(self
            .store
            .buk_rec("staged", cs)?
            .filter(|st| st["done"] != json!(true)))
    }

    /// Apply what a change set staged on `branch` (the target, or the sandbox of the
    /// trial).
    fn buk_staged_apply(&mut self, cs: &str, st: &Value, branch: &str) -> Result<(), BpaError> {
        let who = s(st, "who").unwrap_or_default().to_string();
        let name = s(st, "buk").unwrap_or_default().to_string();
        if s(st, "action") == Some("remove") {
            let (rid, o, b) = self
                .buk_records(branch)?
                .remove(&name)
                .ok_or_else(|| not_found("the Buk is not installed on the branch"))?;
            let today = self.today();
            let mut changes = Vec::new();
            for it in list(&b["items"]) {
                let oid = s(it, "object_id").unwrap_or_default();
                if s(it, "kind") == Some("object")
                    && let Some((cur, true, _)) = self.buk_object(branch, oid)?
                {
                    changes.push(json!({"op": "end", "object_id": oid, "base": cur.head,
                                        "valid": {"from": today}}));
                }
            }
            let mut hist: Vec<Value> = list(&b["history"]).cloned().collect();
            hist.push(
                json!({"action": "remove", "version": b["version"], "by": who,
                             "at": self.now, "change_set": cs}),
            );
            changes.push(json!({"op": "update", "object_id": rid, "base": o.head,
                "body": {"status": "removed", "staged": null, "history": hist}}));
            self.buk_commit(branch, changes, Some(&who))?;
            return Ok(());
        }
        let kind = s(st, "kind").unwrap_or_default().to_string();
        for t in list(&st["todo"]) {
            let root = s(t, "root").unwrap_or_default();
            let archive = self
                .buk_archive(root)?
                .ok_or_else(|| not_found("the archive of a staged Buk"))?;
            let todo = Todo {
                archive,
                action: s(t, "action").unwrap_or("install").to_string(),
                from_version: s(t, "from_version").map(str::to_string),
                verification: t.get("verification").filter(|v| !v.is_null()).cloned(),
            };
            self.buk_one(branch, &todo, &st["lock"], Some(cs), &who, &kind)?;
        }
        Ok(())
    }

    fn buk_wrap(st: &Value, e: BpaError) -> BpaError {
        if e.code.starts_with("PKG.") {
            return e;
        }
        bad(
            "PKG.VALIDATION_FAILED",
            json!({"findings": [{"buk": st["buk"], "code": e.code}]}),
        )
    }

    /// Before the merge of a Buk change set: what it staged is tried on a sandbox branch
    /// of the target, so that a failure leaves the target as it was (STD-PKG-020).
    pub(crate) fn buk_merge_try(&mut self, cs: &str, st: &Value) -> Result<(), BpaError> {
        let target = s(st, "target").unwrap_or("main").to_string();
        self.buk_trial(&target, |e, trial| e.buk_staged_apply(cs, st, trial))
            .map_err(|e| Self::buk_wrap(st, e))
    }

    /// After the merge of a Buk change set: apply what it staged, in the same step; the
    /// commits made are reverted with the merge.
    pub(crate) fn buk_merged(&mut self, cs: &str, st: &Value) -> Result<(), BpaError> {
        let target = s(st, "target").unwrap_or("main").to_string();
        let before = Repo::new(self.store.as_mut(), &self.registry).head(&target)?;
        self.buk_staged_apply(cs, st, &target)
            .map_err(|e| Self::buk_wrap(st, e))?;
        let mut commits = Vec::new();
        {
            let mut repo = Repo::new(self.store.as_mut(), &self.registry);
            let mut c = repo.head(&target)?;
            while c != before {
                commits.push(c);
                match repo.commit(c)?.parents.first() {
                    Some(p) => c = *p,
                    None => break,
                }
            }
        }
        // verification of the one step of the merge (finding PK-3)
        self.fail_point("buk.merge.applied")?;
        let mut done = st.clone();
        done["done"] = json!(true);
        done["install"] = json!(commits);
        self.store.put_buk_rec("staged", cs, &done)
    }

    /// STD-PKG-031: the commits that applied what a change set staged, reverted with its
    /// merge; an upgrade that shipped a one-way lens is not reverted.
    pub(crate) fn buk_revert_commits(&mut self, cs: &str) -> Result<Vec<u64>, BpaError> {
        match self.store.buk_rec("staged", cs)? {
            Some(st) if st["reversible"] == json!(false) => Err(bad(
                "MODEL.LENS_REQUIRED",
                json!({"buk": st["buk"], "reason": "the upgrade ships a one-way lens"}),
            )),
            Some(st) => Ok(list(&st["install"]).filter_map(Value::as_u64).collect()),
            None => Ok(Vec::new()),
        }
    }

    // ---- configuration (STD-PKG-024; the operation serves the scenarios and the
    // removal vectors, the clause is deferred to PH-3, DEC-108) ----

    /// `buk_configure {branch?, buk, values, principal?}`: one commit that sets
    /// configuration values of an installed Buk on a working branch.
    pub fn buk_configure(&mut self, i: &Value) -> Result<Value, BpaError> {
        let branch = s(i, "branch").unwrap_or("main").to_string();
        let now = self.now.clone();
        Repo::new(self.store.as_mut(), &self.registry).check_active(&branch, &now)?;
        let absent = || not_found("the Buk is not installed on the branch");
        let (rid, o, b) = self
            .buk_records(&branch)?
            .remove(s(i, "buk").unwrap_or_default())
            .filter(|r| s(&r.2, "status") == Some("installed"))
            .ok_or_else(absent)?;
        let arch = self
            .buk_archive(s(&b, "archive_root").unwrap_or_default())?
            .ok_or_else(absent)?;
        let values = i
            .get("values")
            .and_then(Value::as_object)
            .filter(|v| !v.is_empty())
            .ok_or_else(|| {
                BpaError::new(
                    "MODEL.DECLARATION_INCOMPLETE",
                    "values is a map of configuration entries",
                )
            })?;
        let mut conf = b["configuration"].as_object().cloned().unwrap_or_default();
        for (k, v) in values {
            let Some(d) =
                list(&arch["manifest"]["configuration"]).find(|c| s(c, "name") == Some(k))
            else {
                return Err(bad(
                    "MODEL.INVALID_VALUE",
                    json!({"entry": k, "reason": "the Buk declares no such configuration entry"}),
                ));
            };
            let value = if v.is_null() {
                Value::Null
            } else {
                ubos_types::values::validate_value(
                    s(d, "type").unwrap_or_default(),
                    d.get("constraints"),
                    v,
                )?
            };
            conf.insert(k.clone(), value);
        }
        let who = s(i, "principal")
            .filter(|p| !p.is_empty())
            .unwrap_or(&self.principal)
            .to_string();
        let before = std::mem::replace(&mut self.registry.packages.writer, true);
        let res = self.commit(&json!({"branch": branch, "process": {"initiator": who},
            "changes": [{"op": "update", "object_id": rid, "base": o.head,
                         "body": {"configuration": conf}}]}));
        self.registry.packages.writer = before;
        let res = res?;
        let mut out = self.buk_info(&json!({"branch": branch, "buk": b["name"]}))?;
        out["cseq"] = res["cseq"].clone();
        Ok(out)
    }

    // ---- the genesis Buks of a node (FR-PKG-071, -072) ----

    /// `buk_genesis {name, version, publisher, archive_root, description?, classes,
    /// message?}` (host-internal): record a genesis Buk the node embeds as an installation
    /// record on `main`, by one commit of the platform. The node verified the Buk and
    /// declared its classes; the classes of a genesis Buk are not gated. A record of the
    /// same root is left as it is (`status: present`); the upgrade of a genesis Buk is
    /// STD-PKG-032 (PH-3, DEC-108).
    pub fn buk_genesis(&mut self, i: &Value) -> Result<Value, BpaError> {
        let text = |k: &str| {
            s(i, k).filter(|t| !t.is_empty()).ok_or_else(|| {
                bad(
                    "PKG.MANIFEST_INVALID",
                    json!({"reason": format!("a manifest states its {k}"), "member": k}),
                )
            })
        };
        let (name, version) = (text("name")?, text("version")?);
        let (publisher, root) = (text("publisher")?, text("archive_root")?);
        if let Some((_, _, cur)) = self.buk_records("main")?.remove(name) {
            if s(&cur, "archive_root") == Some(root) {
                return Ok(json!({"buk": name, "version": version, "status": "present"}));
            }
            return Err(bad(
                "TXN.ALREADY_EXISTS",
                json!({"buk": name, "version": cur["version"]}),
            ));
        }
        let mut classes = Map::new();
        let mut namespaces = BTreeSet::new();
        let mut items = Vec::new();
        for c in list(&i["classes"]) {
            let class = s(c, "name").unwrap_or_default();
            classes.insert(class.to_string(), json!(schema_version(c)));
            namespaces.extend(s(c, "namespace").map(str::to_string));
            items.push(json!({"path": format!("classes/{}", class.to_lowercase()),
                "kind": "class", "class": class,
                "content_id": content_id("ubos.chunk.v1", c)?}));
        }
        items.sort_by(|a, b| s(a, "path").cmp(&s(b, "path")));
        let who = s(&self.node_did()?, "id").unwrap_or_default().to_string();
        let body = json!({"name": name, "version": version, "publisher": publisher,
            "archive_root": root, "status": "installed", "namespaces": namespaces,
            "dependencies": [], "classes": classes, "items": items, "configuration": {},
            "history": [{"action": "install", "version": version, "by": who, "at": self.now}],
            "genesis": true,
            "description": i.get("description").cloned().unwrap_or(Value::Null)});
        let mut process = json!({"kind": "import"});
        if let Some(m) = s(i, "message") {
            process["message"] = json!(m);
        }
        let before = self.registry.packages.clone();
        self.registry.packages.writer = true;
        self.registry.packages.applying = true;
        let r = self.commit(&json!({"branch": "main", "process": process,
            "changes": [{"op": "create", "object_id": buk::record_id(name), "class": RECORD,
                         "slug": buk::record_slug(name), "body": body}]}));
        self.registry.packages.writer = before.writer;
        self.registry.packages.applying = before.applying;
        Ok(
            json!({"buk": name, "version": version, "status": "installed",
                  "cseq": r?["cseq"]}),
        )
    }

    // ---- verification (STD-PKG-050) ----

    /// Install an archive on `main` of a clean VAE by platform commits (the dependencies
    /// and the previous version of a verification).
    fn buk_embed(&mut self, arch: &Value) -> Result<(), BpaError> {
        let m = buk::check_archive(arch)?;
        let publishers = self.buk_trusted("publisher")?;
        buk::check_signature(arch, &publishers, Some(&self.now.clone()))?;
        let name = s(&m, "name").unwrap_or_default();
        if let Some((_, _, cur)) = self.buk_records("main")?.remove(name) {
            if cur["archive_root"] == arch["root"] {
                return Ok(());
            }
            return Err(bad(
                "TXN.ALREADY_EXISTS",
                json!({"buk": name, "version": cur["version"]}),
            ));
        }
        self.buk_place(arch)
    }

    /// Install an archive on `main` as at bootstrap: one platform commit, no staging.
    fn buk_place(&mut self, arch: &Value) -> Result<(), BpaError> {
        let installed = self.buk_installed("main")?;
        let lock = self.buk_lock(arch, &[], &installed)?;
        let prep = self.buk_changes("main", arch, None, "main")?;
        self.buk_check_assets(arch, &prep)?;
        let who = s(&self.node_did()?, "id").unwrap_or_default().to_string();
        self.buk_apply("main", arch, &prep, &lock, "install", None, &who, None)?;
        Ok(())
    }

    // ---- the trial of a developer (DSN-FRG-101, -203) ----

    /// The trial of an installation for the developer of a Buk (`forge check`, `forge
    /// test`; findings FG-2, FG-7 and LV-3 of PH-2 steps 7 and 22): install the archive on
    /// `main` of this VAE as at bootstrap — the classes declared and held by the Buk, the
    /// lenses, the logic and the objects of `views/` and `sheets/` applied, the seed of
    /// the branch kind `main` loaded, all by commits of the package operations (so a
    /// seed of a configuration class needs no change set), and the installation record
    /// written, which gates the classes of the Buk. The archive is checked as
    /// `buk_install` checks it; its signature and its verification record are not asked
    /// for: a developer tries sources that are not signed yet. `dependencies` are the
    /// archives of the Buks it depends on, installed first. The VAE is one made for the
    /// trial: nothing is staged and nothing is taken back.
    pub fn buk_try(&mut self, arch: &Value, dependencies: &[Value]) -> Result<(), BpaError> {
        buk::check_archive(arch)?;
        for d in dependencies {
            buk::check_archive(d)?;
            self.buk_place(d)?;
        }
        self.buk_place(arch)
    }

    /// One scenario of a Buk on the VAE of [`Engine::buk_try`], run as an installation
    /// runs it (STD-PKG-003): with a clock in an isolated sandbox, without one on a
    /// sandbox branch of `main`, which is removed after the run. `None` when every step
    /// gave what the scenario expects; else `{finding, actual}` — the finding as a
    /// verification record states it, and what the failing step gave.
    pub fn buk_try_scenario(
        &mut self,
        arch: &Value,
        sc: &Value,
    ) -> Result<Option<Value>, BpaError> {
        let mut findings = Vec::new();
        let actual = match s(sc, "clock") {
            Some(clock) => {
                let mut iso = self.buk_isolated("main", arch, clock)?;
                iso.buk_scenario_isolated(arch, sc, &mut findings)
            }
            None => {
                let n = self.store.next_counter("buk:trial")?;
                let sb = format!("sandbox/try-{n}");
                self.other("create_branch", &json!({"name": sb, "from": "main"}))?;
                let actual = self.buk_scenario(&sb, arch, sc, &mut findings);
                self.buk_drop_branch(&sb)?;
                actual
            }
        };
        Ok(findings
            .into_iter()
            .next()
            .map(|f| json!({"finding": f, "actual": actual})))
    }

    /// `buk_verify {archive, previous?, dependencies?, publishers?, signer?}`: the signed
    /// verification record of an archive (`DAT-PkgVerification`), made in a clean VAE;
    /// the same inputs give the same record. The record is signed by `signer`
    /// (`{did, key, key_id?}`: the DID of the verifier, the seed of its Ed25519 key in
    /// hexadecimal and the key identifier, `<did>#k1` when absent) or, without one, by
    /// the node of this VAE (IF-DVM-073; FG-3, PK-11).
    pub fn buk_verify(&mut self, i: &Value) -> Result<Value, BpaError> {
        let arch = i.get("archive").cloned().unwrap_or(Value::Null);
        let signer = match i.get("signer").filter(|x| !x.is_null()) {
            Some(x) => {
                let did = s(x, "did")
                    .filter(|d| d.starts_with("did:") && !d.contains('#'))
                    .ok_or_else(|| invalid("signer is {did, key, key_id?}"))?;
                let seed = ubos_crypto::unhex32(x.get("key").unwrap_or(&Value::Null), "key")?;
                let key_id = match x.get("key_id").filter(|k| !k.is_null()) {
                    Some(k) => k
                        .as_str()
                        .filter(|k| k.starts_with(&format!("{did}#")))
                        .ok_or_else(|| invalid("key_id is a key of the signer"))?
                        .to_string(),
                    None => format!("{did}#k1"),
                };
                Some((did.to_string(), key_id, seed))
            }
            None => None,
        };
        let mut checks: Vec<Value> = Vec::new();
        fn check(checks: &mut Vec<Value>, name: &str, r: Result<Vec<Value>, BpaError>) -> bool {
            let findings = match r {
                Ok(f) => f,
                Err(e) => {
                    let d = e.details.unwrap_or(Value::Null);
                    match d.get("findings").and_then(Value::as_array) {
                        Some(f) if !f.is_empty() => f.clone(),
                        _ => {
                            let mut f = Map::new();
                            f.insert("code".into(), json!(e.code));
                            for (k, v) in d.as_object().into_iter().flatten() {
                                let whole = v.is_i64() || v.is_u64();
                                if v.is_string() || v.is_boolean() || v.is_array() || whole {
                                    f.insert(k.clone(), v.clone());
                                }
                            }
                            vec![Value::Object(f)]
                        }
                    }
                }
            };
            let ok = findings.is_empty();
            checks.push(
                json!({"name": name, "result": if ok { "pass" } else { "fail" },
                               "findings": findings}),
            );
            ok
        }
        let given = buk::by_did(&list(&i["publishers"]).cloned().collect::<Vec<_>>());
        let publishers = if given.is_empty() {
            self.buk_trusted("publisher")?
        } else {
            given
        };
        let now = self.now.clone();
        let sound = check(
            &mut checks,
            "archive",
            buk::check_archive(&arch).map(|_| Vec::new()),
        );
        if sound {
            let m = arch["manifest"].clone();
            check(
                &mut checks,
                "signature",
                buk::check_signature(&arch, &publishers, Some(&now)).map(|_| Vec::new()),
            );
            let abi = buk::abi_compatible(s(&m, "abi").unwrap_or_default(), ABI).map(|ok| {
                if ok {
                    Vec::new()
                } else {
                    vec![json!({"declared": m["abi"], "abi": ABI})]
                }
            });
            check(&mut checks, "abi", abi);
            check(&mut checks, "capabilities", Ok(capabilities(&arch)));
            check(&mut checks, "documentation", Ok(documentation(&arch)));
            // the clean VAE: an engine of its own over an empty store
            let mut clean = Engine::new(Box::new(ubos_store::MemStore::default()))?;
            clean.load_genesis(&json!([]), None)?;
            clean.now = now;
            clean.l2 = self.l2;
            for did in publishers.values() {
                clean.buk_trust(&json!({"did": did}))?;
            }
            check(&mut checks, "namespaces", Ok(namespaces(&arch)));
            let mut lock = Value::Null;
            let prepared = (|| {
                for a in list(&i["dependencies"]) {
                    clean.buk_embed(a)?;
                }
                if let Some(p) = i.get("previous").filter(|p| !p.is_null()) {
                    clean.buk_embed(p)?;
                }
                clean.other(
                    "create_branch",
                    &json!({"name": "sandbox/verify", "from": "main"}),
                )?;
                let installed = clean.buk_installed("sandbox/verify")?;
                lock = clean.buk_lock(&arch, &[], &installed)?;
                Ok(Vec::new())
            })();
            let mut ok = check(&mut checks, "dependencies", prepared);
            if ok {
                let installed = (|| {
                    let rec = clean
                        .buk_records("sandbox/verify")?
                        .remove(s(&m, "name").unwrap_or_default());
                    let t = Todo {
                        archive: arch.clone(),
                        action: if rec.is_some() { "upgrade" } else { "install" }.to_string(),
                        from_version: rec
                            .as_ref()
                            .and_then(|r| s(&r.2, "version"))
                            .map(str::to_string),
                        verification: None,
                    };
                    let who = s(&clean.node_did()?, "id").unwrap_or_default().to_string();
                    clean.buk_one("sandbox/verify", &t, &lock, None, &who, "sandbox")?;
                    Ok(Vec::new())
                })();
                ok = check(&mut checks, "lenses", installed);
            }
            if ok {
                let logic = clean.buk_logic("sandbox/verify", &arch);
                ok = check(&mut checks, "logic", logic);
            }
            if ok {
                let scenarios = clean.buk_scenarios("sandbox/verify", &arch);
                check(&mut checks, "scenarios", scenarios);
            } else {
                for n in ["lenses", "logic", "scenarios"] {
                    if !checks.iter().any(|c| s(c, "name") == Some(n)) {
                        checks.push(json!({"name": n, "result": "fail",
                                           "findings": [{"reason": "not run"}]}));
                    }
                }
            }
        }
        let m = arch
            .get("manifest")
            .filter(|m| m.is_object())
            .cloned()
            .unwrap_or_else(|| json!({}));
        let verified = checks.iter().all(|c| s(c, "result") == Some("pass"));
        let mut dependency_roots: Vec<&str> = list(&i["dependencies"])
            .filter_map(|a| s(a, "root"))
            .collect();
        dependency_roots.sort_unstable();
        let by = match &signer {
            Some((did, _, _)) => json!(did),
            None => self.node_did()?["id"].clone(),
        };
        let mut rec = json!({"archive_root": arch.get("root"), "name": m.get("name"),
            "version": m.get("version"), "verifier_version": VERIFIER, "abi": ABI,
            "checks": checks,
            // 1.0-rc12 (finding DM-1): what the archive was verified over
            "previous_root": i.get("previous").and_then(|p| p.get("root")).cloned(),
            "dependency_roots": dependency_roots,
            "status": if verified { "verified" } else { "not_verified" },
            "verified_by": by});
        let rid = content_id("ubos.chunk.v1", &json!({"buk_verification": rec}))?;
        rec["signature"] = match &signer {
            Some((did, key_id, seed)) => ubos_crypto::sign(seed, &rid, did, key_id, "notary")?,
            None => self.node_sign(&rid, "notary")?,
        };
        rec["record_id"] = json!(rid);
        Ok(rec)
    }
}

/// A step with every `{"$step": "label/pointer"}` in its `changes`, `target`, `params`,
/// `object` and `expect` replaced by the member of the result of the labelled step
/// (STD-PKG-003 since 1.0-rc12, finding LV-1).
fn step_refs(st: &Value, results: &BTreeMap<String, Value>) -> Result<Value, BpaError> {
    fn walk(v: &Value, results: &BTreeMap<String, Value>) -> Result<Value, BpaError> {
        match v {
            Value::Object(o) => {
                if let (1, Some(Value::String(r))) = (o.len(), o.get("$step")) {
                    let (label, ptr) = r.split_once('/').unwrap_or((r.as_str(), ""));
                    let Some(mut cur) = results.get(label) else {
                        return Err(bad(
                            "MODEL.INVALID_VALUE",
                            json!({"reason": "a reference names an earlier labelled step",
                                   "label": label}),
                        ));
                    };
                    for part in ptr.split('/').filter(|p| !p.is_empty()) {
                        let next = match cur {
                            Value::Array(a) => part.parse::<usize>().ok().and_then(|n| a.get(n)),
                            Value::Object(m) => m.get(part),
                            _ => None,
                        };
                        cur = next.ok_or_else(|| {
                            bad(
                                "MODEL.INVALID_VALUE",
                                json!({"reason": "a reference names a member of the result",
                                       "label": label, "pointer": ptr}),
                            )
                        })?;
                    }
                    return Ok(cur.clone());
                }
                let mut out = Map::new();
                for (k, x) in o {
                    out.insert(k.clone(), walk(x, results)?);
                }
                Ok(Value::Object(out))
            }
            Value::Array(a) => a
                .iter()
                .map(|x| walk(x, results))
                .collect::<Result<Vec<_>, _>>()
                .map(Value::Array),
            other => Ok(other.clone()),
        }
    }
    let mut out = st.clone();
    for m in [
        "changes",
        "target",
        "params",
        "object",
        "expect",
        "pending_change",
    ] {
        if let Some(v) = st.get(m) {
            out[m] = walk(v, results)?;
        }
    }
    Ok(out)
}

/// Whether a node DID document is the one of the conformance convention: its current
/// key is the public key of the seed every adapter starts with (STD-CONF-005).
fn convention_key(node: &Value) -> bool {
    let public = ubos_types::addr::b64u(&ubos_crypto::ed25519_public(&ubos_store::node::NODE_SEED));
    list(&node["keys"])
        .last()
        .is_some_and(|k| s(k, "public_key") == Some(public.as_str()))
}

/// The classes of an archive outside the namespaces of its Buk.
fn namespaces(arch: &Value) -> Vec<Value> {
    list(&arch["items"])
        .filter(|x| s(x, "kind") == Some("class"))
        .filter_map(|x| {
            let ns = &arch["content"][s(x, "path").unwrap_or_default()]["namespace"];
            (!buk::in_namespaces(
                ns.as_str().unwrap_or_default(),
                &arch["manifest"]["namespaces"],
            ))
            .then(|| json!({"path": x["path"], "namespace": ns}))
        })
        .collect()
}

/// The capabilities a logic asset lists that the capabilities requested by the manifest
/// of its Buk (`asked`) do not hold, in name order: the comparison of the check
/// `capabilities` of a verification, for tools that report it before an archive is packed
/// (FR-DEV-014).
pub fn capabilities_missing<'a>(asked: &BTreeSet<&str>, body: &'a Value) -> BTreeSet<&'a str> {
    list(&body["capabilities"])
        .filter_map(Value::as_str)
        .filter(|k| !asked.contains(k))
        .collect()
}

/// The capabilities the logic of a Buk uses are those its manifest requests.
fn capabilities(arch: &Value) -> Vec<Value> {
    let asked: BTreeSet<&str> = list(&arch["manifest"]["capabilities"])
        .filter_map(Value::as_str)
        .collect();
    let mut out = Vec::new();
    for x in list(&arch["items"]) {
        let c = &arch["content"][s(x, "path").unwrap_or_default()];
        if s(x, "kind") == Some("object") && s(c, "class") == Some("Logic") {
            let missing = capabilities_missing(&asked, &c["body"]);
            if !missing.is_empty() {
                out.push(json!({"path": x["path"], "missing": missing}));
            }
        }
    }
    out
}

/// A class and its fields have a label and a description.
fn documentation(arch: &Value) -> Vec<Value> {
    let empty = |v: &Value, k: &str| match v.get(k) {
        None | Some(Value::Null) => true,
        Some(Value::String(t)) => t.is_empty(),
        _ => false,
    };
    let mut out = Vec::new();
    for x in list(&arch["items"]) {
        if s(x, "kind") != Some("class") {
            continue;
        }
        let c = &arch["content"][s(x, "path").unwrap_or_default()];
        if empty(c, "description") || empty(c, "label") {
            out.push(json!({"path": x["path"], "reason": "a class has a label and a description"}));
        }
        for f in list(&c["fields"]) {
            if empty(f, "description") || empty(f, "label") {
                out.push(json!({"path": x["path"], "field": f.get("name"),
                                "reason": "a field has a label and a description"}));
            }
        }
    }
    out
}

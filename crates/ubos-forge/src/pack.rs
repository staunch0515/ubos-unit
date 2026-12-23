//! `forge new`, `forge pack`, `forge sign` and `forge verify` (PH-2 step 7d, DEC-107,
//! DEC-108; DSN-FRG-301, -304, -305, -307; FR-DEV-011): a Forge project as a Buk of BPA
//! 1.0-rc11.
//!
//! The archive is the canonical document `ubos.buk.v1` of the kernel
//! ([`ubos_dvm::buk`], STD-PKG-001…003). Forge adds the mapping of a project to its items:
//!
//! | Source | Item | Path |
//! |---|---|---|
//! | `forge.toml`, `[project]` and `[buk]` | the manifest (`DAT-PkgManifest`) | — |
//! | `model/`, `classes` | `class` | `classes/<class>` |
//! | `model/`, `lenses` | `object` of the class `Lens` and its `migration` | `lenses/<class>-<to>`, `migrations/<class>-<to>` |
//! | `logic/`, `assets` | `object` of the class `Logic` | `logic/<name>` |
//! | `views/`, `sheets/`, `objects` | `object` | `<folder>/<slug>` |
//! | `seed/`, `changes` (`op: create`) | `seed` | `seed/<slug>` |
//! | `tests/`, tests of `kind: buk` (`name`, `configuration`, `clock`, `steps`) | `scenario` | `scenarios/<name>` |
//!
//! Nothing of the machine or of the time enters the archive: the same sources give the
//! same bytes and the same root (FR-PKG-012).

use crate::check::{CLOCK, asset_object_id};
use crate::project::{Item, Project, parse_source};
use serde_json::{Map, Value, json};
use std::path::Path;
use ubos_dvm::{Adapter, BpaError, buk, canonical};

/// The branch kinds a seed change is installed on when it names none.
pub const SEED_BRANCH_KINDS: &[&str] = &["main", "release", "draft", "feature", "sandbox"];

/// The kind of a test that is a scenario of the Buk (STD-PKG-003).
pub const SCENARIO_KIND: &str = "buk";

fn text<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

/// An error in one line: its code, its message and its details.
pub fn explain(e: &BpaError) -> String {
    let mut out = e.code.to_string();
    if !e.message.is_empty() {
        out.push_str(&format!(": {}", e.message));
    }
    if let Some(d) = &e.details {
        out.push_str(&format!(" {d}"));
    }
    out
}

/// A path segment from a name: lower case, words joined by `-` (`PurchaseOrder` →
/// `purchase-order`, `acme.stock` → `acme-stock`).
pub fn segment(name: &str) -> String {
    let mut out = String::new();
    let mut prev_lower = false;
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            if c.is_ascii_uppercase() && prev_lower {
                out.push('-');
            }
            prev_lower = c.is_ascii_lowercase() || c.is_ascii_digit();
            out.push(c.to_ascii_lowercase());
        } else {
            prev_lower = false;
            if !out.is_empty() && !out.ends_with('-') {
                out.push('-');
            }
        }
    }
    out.trim_end_matches('-').to_string()
}

/// The manifest of the project's Buk in canonical form (`DAT-PkgManifest`): the members
/// of `[buk]`, with `name` and `version` of `[project]` and the ABI range `^<abi>` where
/// `[buk]` does not state them.
pub fn manifest(project: &Project) -> Result<Value, BpaError> {
    let Some(table) = &project.manifest.buk else {
        return Err(BpaError::with_details(
            "PKG.MANIFEST_INVALID",
            json!({"reason": "forge.toml has no [buk] table: state publisher, namespaces, \
                licence and description (DAT-PkgManifest)", "member": "publisher"}),
        ));
    };
    let mut m = table.as_object().cloned().unwrap_or_default();
    let p = &project.manifest;
    for (k, v) in [
        ("name", p.name.clone()),
        ("version", p.version.clone()),
        ("abi", format!("^{}", p.abi)),
    ] {
        m.entry(k).or_insert(json!(v));
    }
    buk::check_manifest(&Value::Object(m))
}

fn item(path: String, kind: &str, content: Value) -> Value {
    json!({"path": path, "kind": kind, "content": content})
}

fn source(it: &Item, what: &str) -> BpaError {
    BpaError::with_details(
        "PKG.ARCHIVE_INVALID",
        json!({"file": it.file, "reason": what}),
    )
}

/// The object items of a folder whose files hold `objects: [{object_id, class, slug,
/// body}]` (`views/`, `sheets/`).
fn objects(project: &Project, folder: &str, out: &mut Vec<Value>) -> Result<(), BpaError> {
    for (_, o) in folder_objects(project, folder)? {
        let slug = text_of(&o, "slug").unwrap_or_default();
        out.push(item(format!("{folder}/{slug}"), "object", o.clone()));
    }
    Ok(())
}

/// The objects of a folder of object files with the file each came from.
pub fn folder_objects(project: &Project, folder: &str) -> Result<Vec<(String, Value)>, BpaError> {
    let mut out = Vec::new();
    for (file, _) in &project.later {
        if !file.starts_with(&format!("{folder}/")) {
            continue;
        }
        let at = |what: &str| {
            BpaError::with_details("PKG.ARCHIVE_INVALID", json!({"file": file, "reason": what}))
        };
        let text =
            std::fs::read_to_string(project.root.join(file)).map_err(|e| at(&e.to_string()))?;
        let v = parse_source(file, &text).map_err(|(_, m)| at(&m))?;
        let list = match &v {
            Value::Array(l) => l,
            _ => v["objects"]
                .as_array()
                .ok_or_else(|| at("the file holds objects: [{object_id, class, slug, body}]"))?,
        };
        for o in list {
            text_of(o, "slug").ok_or_else(|| at("an object has a slug"))?;
            out.push((file.clone(), o.clone()));
        }
    }
    Ok(out)
}

fn text_of<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    text(v, k).filter(|t| !t.is_empty())
}

/// The items `{path, kind, content}` of the project's Buk (STD-PKG-003).
pub fn items(project: &Project, buk_name: &str) -> Result<Vec<Value>, BpaError> {
    let mut out = Vec::new();
    if let Some(vt) = project.value_types.first() {
        return Err(source(
            vt,
            "a custom value type is not an item of ubos.buk.v1; the model of a Buk is its classes",
        ));
    }
    for c in &project.classes {
        let name = text_of(&c.value, "name").ok_or_else(|| source(c, "a class has a name"))?;
        out.push(item(
            format!("classes/{}", segment(name)),
            "class",
            c.value.clone(),
        ));
    }
    for l in &project.lenses {
        let (Some(class), Some(to)) = (text_of(&l.value, "class"), l.value["to"].as_i64()) else {
            return Err(source(l, "a lens is {class, from, to, ops}"));
        };
        let slug = format!("{}-{to}", segment(class));
        let path = format!("lenses/{slug}");
        out.push(item(
            format!("migrations/{slug}"),
            "migration",
            json!({"class": class, "from": l.value["from"], "to": to, "lens": path}),
        ));
        out.push(item(
            path,
            "object",
            json!({"object_id": asset_object_id(&format!("lens:{buk_name}:{class}:{to}")),
                   "class": "Lens", "slug": slug, "body": l.value}),
        ));
    }
    for a in &project.logic {
        let name = text_of(&a.value, "name").ok_or_else(|| source(a, "an asset has a name"))?;
        let slug = name.replace('.', "-");
        out.push(item(
            format!("logic/{slug}"),
            "object",
            json!({"object_id": asset_object_id(name), "class": "Logic", "slug": slug,
                   "body": a.value}),
        ));
    }
    for folder in ["views", "sheets"] {
        objects(project, folder, &mut out)?;
    }
    for s in &project.seed {
        let c = &s.value;
        let slug = text_of(c, "slug");
        let (Some("create"), Some(slug)) = (text(c, "op"), slug) else {
            return Err(source(
                s,
                "a seed change of a Buk is {op: create, object_id, class, slug, body}",
            ));
        };
        let mut content = Map::new();
        for k in ["object_id", "class", "slug", "body"] {
            content.insert(k.into(), c.get(k).cloned().unwrap_or(Value::Null));
        }
        let valid = match c.get("valid").filter(|v| !v.is_null()) {
            Some(v) => v.clone(),
            // the valid time the fixture of `forge test` gives the change
            None => json!({"from": &CLOCK[..10]}),
        };
        content.insert("valid".into(), valid);
        let kinds = match c.get("branch_kinds").filter(|v| !v.is_null()) {
            Some(k) => k.clone(),
            None => json!(SEED_BRANCH_KINDS),
        };
        content.insert("branch_kinds".into(), kinds);
        out.push(item(format!("seed/{slug}"), "seed", Value::Object(content)));
    }
    for t in &project.tests {
        if text(&t.value, "kind") != Some(SCENARIO_KIND) {
            continue;
        }
        let name = text_of(&t.value, "name").ok_or_else(|| source(t, "a test has a name"))?;
        out.push(item(
            format!("scenarios/{}", segment(name)),
            "scenario",
            scenario(&t.value),
        ));
    }
    Ok(out)
}

/// The scenario of a Buk a test of `kind: buk` states (`DAT-PkgScenario`): its name, its
/// configuration values, its clock and its steps. `forge test` runs what `forge pack`
/// ships.
pub fn scenario(test: &Value) -> Value {
    let mut content = Map::new();
    for k in ["name", "configuration", "clock", "steps"] {
        if let Some(v) = test.get(k).filter(|v| !v.is_null()) {
            content.insert(k.into(), v.clone());
        }
    }
    Value::Object(content)
}

/// The source file of an item of the archive (`seed/<slug>`, `views/<slug>`,
/// `sheets/<slug>`, `classes/<class>`, `logic/<name>`, `scenarios/<name>`), for a finding
/// of the trial of an installation.
pub fn source_of(project: &Project, path: &str) -> Option<String> {
    let (folder, name) = path.split_once('/')?;
    let named = |items: &[Item], key: &str, seg: &dyn Fn(&str) -> String| {
        items
            .iter()
            .find(|i| text(&i.value, key).is_some_and(|n| seg(n) == name))
            .map(|i| i.file.clone())
    };
    match folder {
        "classes" => named(&project.classes, "name", &|n| segment(n)),
        "logic" => named(&project.logic, "name", &|n| n.replace('.', "-")),
        "seed" => named(&project.seed, "slug", &|n| n.to_string()),
        "scenarios" => named(&project.tests, "name", &|n| segment(n)),
        "lenses" | "migrations" => project
            .lenses
            .iter()
            .find(|l| {
                text(&l.value, "class")
                    .zip(l.value["to"].as_i64())
                    .is_some_and(|(c, to)| format!("{}-{to}", segment(c)) == name)
            })
            .map(|l| l.file.clone()),
        "views" | "sheets" => folder_objects(project, folder)
            .ok()?
            .into_iter()
            .find(|(_, o)| text(o, "slug") == Some(name))
            .map(|(file, _)| file),
        _ => None,
    }
}

/// `forge pack`: the unsigned canonical archive `ubos.buk.v1` of the project.
pub fn pack(project: &Project) -> Result<Value, BpaError> {
    let m = manifest(project)?;
    let items = items(project, text(&m, "name").unwrap_or_default())?;
    buk::pack(&json!({"manifest": m, "items": items}))
}

/// The bytes of an archive or of a record in a file: its canonical JSON.
pub fn bytes(v: &Value) -> Result<String, BpaError> {
    canonical(v)
}

/// Read an archive (or any JSON document) from a file.
pub fn read(path: &Path) -> Result<Value, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Write a document in canonical form.
pub fn write(path: &Path, v: &Value) -> Result<(), String> {
    if let Some(d) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    let text = bytes(v).map_err(|e| explain(&e))?;
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

/// The DID document `{id, keys}` of a seed under a key identifier.
pub fn did_document(did: &str, key_id: &str, seed_hex: &str) -> Result<Value, BpaError> {
    let seed = ubos_dvm::crypto::unhex32(&json!(seed_hex), "seed")?;
    let public = ubos_dvm::types::addr::b64u(&ubos_dvm::crypto::ed25519_public(&seed));
    Ok(json!({"id": did, "keys": [{"key_id": key_id, "public_key": public}]}))
}

/// `forge sign`: the archive with the publisher's Ed25519 signature over its root (role
/// `signer`, STD-PKG-002), and the DID document of the key. `did` is the DID of the
/// publisher or one of its key identifiers (`<did>#<key>`); the key `#k1` of the
/// publisher of the manifest when absent.
pub fn sign(
    archive: &Value,
    seed_hex: &str,
    did: Option<&str>,
) -> Result<(Value, Value), BpaError> {
    let publisher = text(&archive["manifest"], "publisher").unwrap_or_default();
    let key_id = match did {
        Some(k) if k.contains('#') => k.to_string(),
        Some(d) => format!("{d}#k1"),
        None => format!("{publisher}#k1"),
    };
    if key_id.split('#').next() != Some(publisher) {
        return Err(BpaError::with_details(
            "PKG.SIGNATURE_INVALID",
            json!({"reason": "the signer is the publisher of the manifest",
                   "publisher": publisher, "key_id": key_id}),
        ));
    }
    let signed = buk::sign(&json!({"archive": archive, "seed": seed_hex, "key_id": key_id}))?;
    Ok((signed, did_document(publisher, &key_id, seed_hex)?))
}

/// The DID documents of a file: one document or a list of them.
pub fn publishers(v: &Value) -> Vec<Value> {
    match v {
        Value::Array(l) => l.clone(),
        Value::Null => Vec::new(),
        one => vec![one.clone()],
    }
}

/// The inputs of `forge verify`.
#[derive(Debug, Clone, Default)]
pub struct Verify {
    /// The archive to verify.
    pub archive: Value,
    /// The archive of the installed version an upgrade starts from.
    pub previous: Option<Value>,
    /// The archives of the dependencies.
    pub dependencies: Vec<Value>,
    /// The DID documents of the trusted publishers.
    pub publishers: Vec<Value>,
    /// The instant of the verification (signatures are checked at it).
    pub at: String,
    /// The seed of the verifier key in hex, with `did`; the record is signed with the
    /// node key of the conformance convention (STD-CONF-005) when both are absent.
    pub key: Option<String>,
    /// The DID of the verifier, or one of its key identifiers (`<did>#<key>`); with `key`.
    pub did: Option<String>,
    /// Whether the clean VAE runs `l2` logic (STD-CTX-020; FG-12).
    pub l2: bool,
}

/// `forge verify`: the signed verification record of an archive (`DAT-PkgVerification`,
/// STD-PKG-050), made by `buk_verify` in a clean in-memory VAE. With a key and a DID the
/// record is signed by that verifier (IF-DVM-073), and the DID document a VAE has to
/// trust (`buk_trust`, role `verifier`) is returned; with neither it is signed with the
/// public key of the conformance convention, which only a conformance adapter admits.
pub fn verify(v: &Verify) -> Result<(Value, Option<Value>), BpaError> {
    let mut a = Adapter::new()?;
    a.execute("set_now", &json!({"now": v.at}))?;
    a.engine_mut().l2 = v.l2;
    let mut input = json!({"archive": v.archive, "dependencies": v.dependencies,
                           "publishers": v.publishers});
    let mut verifier = None;
    match (&v.key, &v.did) {
        (Some(seed), Some(d)) => {
            let (id, key_id) = match d.split_once('#') {
                Some((id, _)) => (id.to_string(), d.clone()),
                None => (d.clone(), format!("{d}#k1")),
            };
            input["signer"] = json!({"did": id, "key": seed, "key_id": key_id});
            verifier = Some(did_document(&id, &key_id, seed)?);
        }
        (None, None) => {}
        _ => {
            return Err(BpaError::new(
                "MODEL.INVALID_VALUE",
                "a verifier is a key and a DID: give both or neither",
            ));
        }
    }
    if let Some(p) = &v.previous {
        input["previous"] = p.clone();
    }
    Ok((a.execute("buk_verify", &input)?, verifier))
}

/// Whether a verification record states `verified`.
pub fn verified(record: &Value) -> bool {
    text(record, "status") == Some("verified")
}

/// The checks of a record, one per line.
pub fn checks_text(record: &Value) -> String {
    let mut out = String::new();
    for c in record["checks"].as_array().into_iter().flatten() {
        let pass = text(c, "result") == Some("pass");
        out.push_str(&format!(
            "{} {}",
            if pass { "ok  " } else { "FAIL" },
            text(c, "name").unwrap_or("?")
        ));
        if !pass {
            out.push_str(&format!(": {}", c["findings"]));
        }
        out.push('\n');
    }
    out
}

/// What `forge new` writes for the Buk `name`: `(file, text)` in the layout of a Forge
/// project (DSN-FRG-002). The project passes `forge check`, `forge test` and `forge pack`
/// as written.
pub fn scaffold(name: &str, publisher: Option<&str>) -> Result<Vec<(String, String)>, BpaError> {
    let last = name.rsplit('.').next().unwrap_or(name);
    let first = name.split('.').next().unwrap_or(name);
    let publisher = match publisher {
        Some(p) => p.to_string(),
        None => format!("did:web:{first}.example"),
    };
    // the manifest is checked before anything is written
    buk::check_manifest(
        &json!({"name": name, "publisher": publisher, "version": "0.1.0",
        "abi": "^1.0", "namespaces": [name], "licence": "Apache-2.0", "description": name}),
    )?;
    let mut class = String::new();
    for word in last.split('-').filter(|w| !w.is_empty()) {
        class.push_str(&word[..1].to_ascii_uppercase());
        class.push_str(&word[1..]);
    }
    class.push_str("Item");
    let id = |what: &str| asset_object_id(&format!("{what}:{name}"));
    let (sample, second, bad) = (id("seed"), id("scenario-1"), id("scenario-2"));
    let kinds = SEED_BRANCH_KINDS.join(", ");
    let from = &CLOCK[..10];
    Ok(vec![
        (
            "forge.toml".into(),
            format!(
                "[project]\nname = \"{name}\"\nversion = \"0.1.0\"\nvae = \"acme\"\nabi = \"1.0\"\nbranch = \"main\"\n\n\
# The manifest of the Buk (DAT-PkgManifest of BPA 1.0): name and version are those of\n\
# [project]; dependencies are [[buk.dependencies]] with name and range.\n\
[buk]\npublisher = \"{publisher}\"\nabi = \"^1.0\"\nnamespaces = [\"{name}\"]\ncapabilities = []\n\
licence = \"Apache-2.0\"\ndescription = \"{name}\"\n"
            ),
        ),
        (
            format!("model/{last}.yaml"),
            format!(
                "classes:\n  - name: {class}\n    label: {class}\n    description: An item of {name}\n    namespace: {name}\n    parent: DataObject\n    kind: definition\n    schema_version: 1\n    fields:\n      - {{name: title, label: Title, description: What the item is about, type: text, required: true}}\n      - {{name: quantity, label: Quantity, description: How many, type: integer}}\n    validations:\n      - name: quantity_positive\n        rule: \"this.quantity is null or this.quantity > 0\"\n        severity: error\n        message: the quantity is positive\n"
            ),
        ),
        (
            "seed/sample.yaml".into(),
            format!(
                "changes:\n  - op: create\n    class: {class}\n    object_id: {sample}\n    slug: sample\n    body: {{title: Sample, quantity: 1}}\n    valid: {{from: \"{from}\"}}\n    branch_kinds: [{kinds}]\n"
            ),
        ),
        (
            format!("tests/{last}.yaml"),
            format!(
                "tests:\n  # a test of kind buk is a scenario of the Buk: forge test runs it, forge pack ships it\n  - name: items\n    kind: {SCENARIO_KIND}\n    steps:\n      - {{do: read, object: {sample}, expect: {{title: Sample}}}}\n      - do: commit\n        changes:\n          - {{op: create, class: {class}, object_id: {second}, slug: second, body: {{title: Second, quantity: 2}}}}\n      - {{do: read, object: {second}, expect: {{quantity: 2}}}}\n      - do: commit\n        changes:\n          - {{op: create, class: {class}, object_id: {bad}, slug: bad, body: {{title: Bad, quantity: 0}}}}\n        error: RULE.VALIDATION_FAILED\n"
            ),
        ),
        (
            "docs/README.md".into(),
            format!(
                "# {name}\n\n    forge check\n    forge test\n    forge pack\n    forge sign dist/{name}-0.1.0.buk --key <key file> --publisher publisher.json\n    forge verify dist/{name}-0.1.0.buk --publishers publisher.json\n"
            ),
        ),
    ])
}

/// `forge new`: write the scaffold of the Buk `name` into `root`; the files written.
pub fn new_project(
    root: &Path,
    name: &str,
    publisher: Option<&str>,
) -> Result<Vec<String>, String> {
    if root.join("forge.toml").exists() {
        return Err(format!("{} already holds a project", root.display()));
    }
    let files = scaffold(name, publisher).map_err(|e| explain(&e))?;
    let mut written = Vec::new();
    for (rel, text) in files {
        let p = root.join(&rel);
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        std::fs::write(&p, text).map_err(|e| format!("{}: {e}", p.display()))?;
        written.push(rel);
    }
    Ok(written)
}

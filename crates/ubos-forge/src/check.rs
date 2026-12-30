//! `forge check` (DSN-FRG-101): parse → model checks → sheets → decision tables → script
//! type checks → static analysis → lenses and views → seed data, every stage reported in one
//! run with file, line, rule and severity. The checks are the engine's own (DSN-FRG-004):
//! the class registry of `ubos-model` and the analyser of the verification gate.
//!
//! What otherwise fails only at run time is reported as well, as errors that name their
//! place (FR-DEV-014, FR-DEV-015; DEC-148): [`crate::static_checks`] checks the rules,
//! keys, guards, effects and field rules against the fields of the classes, the
//! lifecycle, states and transitions the classes and ports name, the members of the
//! declarations, every expression of the logic with its function and step, and the
//! capabilities of the assets against the manifest.
//!
//! A project with the table `[buk]` is checked as the Buk it packs (PH-3 step 4, DEC-120;
//! findings FG-2, FG-7 and LV-3): after the stages that need no VAE, the archive is
//! packed and installed in a clean in-memory VAE, the trial of an installation
//! ([`install_vae`]). The objects of `views/` and `sheets/` and the seed are checked by
//! that trial — by the kernel that will apply them — and a finding names the source file.
//! A project without `[buk]` (the PH-1 form) keeps the seed load on `main` and the
//! warning `later_gate` for the files of `sheets/` and `views/`.

use crate::project::{Finding, Project};
use serde_json::{Value, json};
use ubos_dvm::Adapter;
use ubos_dvm::host::{Services, Vae};
use ubos_dvm::verification::analyse;

/// The deterministic clock of checks and tests.
pub const CLOCK: &str = "2026-01-01T00:00:00.000000Z";

fn finding(
    file: &str,
    rule: &str,
    severity: &'static str,
    message: String,
    stage: &'static str,
) -> Finding {
    Finding {
        file: file.to_string(),
        line: None,
        rule: rule.to_string(),
        severity,
        message,
        stage,
    }
}

/// Run the pipeline; returns every finding.
pub fn check(project: &Project) -> Vec<Finding> {
    let mut out = project.findings.clone();
    // model checks (linearization, narrowing, kinds): the registry loads every declaration
    let base = ubos_dvm::expressions::registry();
    let decls = project.declarations();
    let vts = project.value_type_decls();
    let vts_opt = if vts.is_empty() {
        None
    } else {
        Some(vts.as_slice())
    };
    let registry = match base.load(&decls, vts_opt) {
        Ok(r) => Some(r),
        Err(e) => {
            // one declaration at a time names the file; the declarations that load alone
            // still serve the later stages, so that every stage reports in one run
            let mut good = Vec::new();
            let mut named = false;
            for item in &project.classes {
                match base.load(std::slice::from_ref(&item.value), vts_opt) {
                    Ok(_) => good.push(item.value.clone()),
                    Err(e1) => {
                        named = true;
                        out.push(finding(
                            &item.file,
                            e1.code,
                            "error",
                            e1.message.clone(),
                            "model",
                        ));
                    }
                }
            }
            if !named {
                out.push(finding(
                    "model/",
                    e.code,
                    "error",
                    e.message.clone(),
                    "model",
                ));
            }
            base.load(&good, vts_opt).ok()
        }
    };
    // what otherwise fails at run time (FR-DEV-014): the members of the declarations, the
    // rules, keys and guards, and the lifecycles the classes name
    crate::static_checks::model(project, registry.as_ref(), &mut out);
    // sheets and views: the objects of a Buk are checked below by the trial of its
    // installation (finding FG-7). A project without `[buk]` is not packed, and L3
    // components are no item of an archive: those files are not checked
    let is_buk = project.manifest.buk.is_some();
    for (file, what) in &project.later {
        if is_buk && !file.starts_with("components/") {
            continue;
        }
        let why = if is_buk {
            "are no item of a Buk yet"
        } else {
            "are checked by the trial of an installation, which needs the table [buk]"
        };
        out.push(finding(
            file,
            "later_gate",
            "warning",
            format!("{what} {why}; the file is not checked"),
            "sheets",
        ));
    }
    // script type checks and static analysis: every expression as the interpreter checks
    // it when its statement runs, with its place (FR-DEV-014, FR-DEV-015), and the
    // analyser of the verification gate
    let mut typed = Vec::new();
    let placed = crate::static_checks::logic(project, registry.as_ref(), &mut typed);
    for item in &project.logic {
        let body = &item.value;
        let name = body.get("name").and_then(Value::as_str).unwrap_or("?");
        if body.get("abi").and_then(Value::as_str) != Some(project.manifest.abi.as_str()) {
            out.push(finding(
                &item.file,
                "abi",
                "error",
                format!("asset {name}: abi is {}", project.manifest.abi),
                "scripts",
            ));
        }
        match analyse(body) {
            Ok(findings) => {
                for f in findings {
                    let rule = f
                        .get("rule")
                        .and_then(Value::as_str)
                        .unwrap_or("finding")
                        .to_string();
                    // a type error of the gate is reported above with its step and its
                    // expression; the finding of the gate stands only where that walk
                    // found none in the function
                    if rule == "type_error"
                        && f.get("function")
                            .and_then(Value::as_str)
                            .is_some_and(|g| placed.contains(&(item.file.clone(), g.to_string())))
                    {
                        continue;
                    }
                    let stage = if rule == "type_error" {
                        "scripts"
                    } else {
                        "static_analysis"
                    };
                    let detail: Vec<String> = f
                        .as_object()
                        .into_iter()
                        .flatten()
                        .filter(|(k, _)| *k != "rule")
                        .map(|(k, v)| format!("{k} {v}"))
                        .collect();
                    out.push(finding(
                        &item.file,
                        &rule,
                        "error",
                        format!("asset {name}: {rule} {}", detail.join(", ")),
                        stage,
                    ));
                }
            }
            Err(e) => out.push(finding(
                &item.file,
                e.code,
                "error",
                format!("asset {name}: {}", e.message),
                "static_analysis",
            )),
        }
    }
    out.extend(typed);
    // the capabilities of the assets are granted by the manifest (FR-DEV-014)
    crate::static_checks::capabilities(project, &mut out);
    // port implementations named by classes (`<asset>#<function>`) must exist in logic/
    for item in &project.classes {
        for port in item
            .value
            .get("ports")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let Some(imp) = port.get("impl").and_then(Value::as_str) else {
                continue;
            };
            let (asset, function) = imp.split_once('#').unwrap_or((imp, ""));
            let found = project
                .logic
                .iter()
                .find(|l| l.value.get("name").and_then(Value::as_str) == Some(asset));
            let exported = found.is_some_and(|l| {
                function.is_empty()
                    || l.value["exports"]
                        .as_array()
                        .is_some_and(|e| e.iter().any(|x| x.as_str() == Some(function)))
            });
            if found.is_none() || !exported {
                out.push(finding(
                    &item.file,
                    "port_impl_missing",
                    "error",
                    format!(
                        "port {} names {imp}, which no asset of logic/ exports",
                        port.get("name").and_then(Value::as_str).unwrap_or("?")
                    ),
                    "scripts",
                ));
            }
        }
    }
    // seed data: loaded into an in-memory VAE with the deterministic services (the
    // declarations that load, when some do not). The seed of a Buk is checked with its
    // other items by the trial of its installation, below
    if let Some(reg) = &registry
        && !is_buk
    {
        match seed_vae_with(project, &reg.declarations(), &Backend::default()) {
            Ok((_, findings, _)) => out.extend(findings),
            Err(e) => out.push(finding("seed/", e.code, "error", e.message, "seed")),
        }
    }
    // the lenses of the model (STD-CLS-060) and, for a project with `[buk]`, the Buk
    // (STD-PKG-001…003): the manifest and the items `forge pack` would write
    for l in &project.lenses {
        if let Err(e) = ubos_dvm::model::lens::check_lens(&l.value) {
            out.push(finding(&l.file, e.code, "error", e.message, "model"));
        }
    }
    if is_buk && !out.iter().any(|f| f.severity == "error") {
        match crate::pack::pack(project) {
            Err(e) => {
                let file = e
                    .details
                    .as_ref()
                    .and_then(|d| d.get("file"))
                    .and_then(Value::as_str)
                    .unwrap_or("forge.toml")
                    .to_string();
                out.push(finding(
                    &file,
                    e.code,
                    "error",
                    crate::pack::explain(&e),
                    "package",
                ));
            }
            // the trial of the installation (DSN-FRG-101; findings FG-2, FG-7): the
            // classes, the logic, the objects of `views/` and `sheets/` and the seed
            // are applied to a clean VAE as an installation applies them
            Ok(archive) => {
                if let Err(e) = install_vae(&archive, &Backend::default(), CLOCK) {
                    let file = blame(project, &e);
                    let stage = match file.as_deref().and_then(|f| f.split('/').next()) {
                        Some("sheets") => "sheets",
                        Some("views") => "views",
                        Some("seed") => "seed",
                        Some("logic") => "scripts",
                        Some("model") => "model",
                        _ => "package",
                    };
                    out.push(finding(
                        file.as_deref().unwrap_or("forge.toml"),
                        e.code,
                        "error",
                        format!(
                            "the installation of the Buk fails: {}",
                            crate::pack::explain(&e)
                        ),
                        stage,
                    ));
                }
            }
        }
    }
    out
}

/// The source file an error of the trial of an installation is about: the file of an
/// item or of an object its details name, or else the one file of `sheets/`, `views/` or
/// `seed/` without which the installation succeeds.
fn blame(project: &Project, e: &ubos_dvm::BpaError) -> Option<String> {
    fn texts<'a>(v: &'a Value, out: &mut Vec<(&'a str, &'a str)>) {
        match v {
            Value::Object(m) => {
                for (k, x) in m {
                    match x {
                        Value::String(t) => out.push((k.as_str(), t.as_str())),
                        _ => texts(x, out),
                    }
                }
            }
            Value::Array(l) => l.iter().for_each(|x| texts(x, out)),
            _ => {}
        }
    }
    let mut named = Vec::new();
    if let Some(d) = &e.details {
        texts(d, &mut named);
    }
    let objects: Vec<(String, Value)> = ["views", "sheets"]
        .iter()
        .filter_map(|f| crate::pack::folder_objects(project, f).ok())
        .flatten()
        .chain(
            project
                .seed
                .iter()
                .map(|i| (i.file.clone(), i.value.clone())),
        )
        .collect();
    for (k, t) in named {
        let file = match k {
            "path" => crate::pack::source_of(project, t),
            "object_id" | "target" => objects
                .iter()
                .find(|(_, o)| o["object_id"] == json!(t))
                .map(|(f, _)| f.clone()),
            _ => None,
        };
        if file.is_some() {
            return file;
        }
    }
    let mut files: Vec<String> = objects.into_iter().map(|(f, _)| f).collect();
    files.dedup();
    let mut found = None;
    for file in files {
        let mut without = project.clone();
        without.later.retain(|(f, _)| *f != file);
        without.seed.retain(|i| i.file != file);
        let passes = crate::pack::pack(&without)
            .and_then(|a| install_vae(&a, &Backend::default(), CLOCK))
            .is_ok();
        if passes {
            if found.is_some() {
                // more than one file alone explains the failure: none is named
                return None;
            }
            found = Some(file);
        }
    }
    found
}

/// The fixture of a Buk (DSN-FRG-203; findings FG-2 and LV-3): a fresh VAE — in memory,
/// or of a PostgreSQL database — under the deterministic services, at the instant
/// `clock`, with the packed archive installed the way an installation installs it
/// ([`ubos_dvm::stateful::Engine::buk_try`]): the classes are those of the Buk and are
/// gated by its installation record, the objects of `views/` and `sheets/` are applied,
/// the seed is loaded where its `branch_kinds` name `main`, and a seed of a
/// configuration class needs no change set of its own. The L2 host is on.
pub fn install_vae(
    archive: &Value,
    backend: &Backend,
    clock: &str,
) -> Result<(Vae, std::sync::Arc<ubos_dvm::host::Recorder>), ubos_dvm::BpaError> {
    let (services, recorder) = Services::deterministic(clock, [1u8; 32]);
    let adapter = match &backend.database {
        Some(url) => Adapter::postgres(url)?,
        None => Adapter::new()?,
    };
    let mut engine = adapter.into_engine();
    engine.l2 = true;
    let mut vae = Vae::open(engine, services);
    vae.call("load_genesis", &json!({"classes": []}))?;
    vae.engine_mut().buk_try(archive, &[])?;
    vae.release_outbox()?;
    Ok((vae, recorder))
}

/// The store a fixture is built on: in memory, or a fresh VAE of a PostgreSQL database.
#[derive(Debug, Clone, Default)]
pub struct Backend {
    /// `postgres` connection string; in memory when `None`.
    pub database: Option<String>,
}

/// The fixture of a project: the VAE, the findings of the seed load and the recorder of the
/// deterministic services (released effects, jobs, telemetry).
pub type Fixture = (Vae, Vec<Finding>, std::sync::Arc<ubos_dvm::host::Recorder>);

/// An in-memory VAE with the project's model and seed loaded under the deterministic
/// services; the findings of the seed load name the seed file of a failing change.
pub fn seed_vae(project: &Project) -> Result<Fixture, ubos_dvm::BpaError> {
    seed_vae_with(project, &project.declarations(), &Backend::default())
}

/// `seed_vae` over the given declarations and backend. The L2 host is on, so that `l2`
/// assets of the project run (STD-CTX-020).
pub fn seed_vae_with(
    project: &Project,
    decls: &[Value],
    backend: &Backend,
) -> Result<Fixture, ubos_dvm::BpaError> {
    let (services, recorder) = Services::deterministic(CLOCK, [1u8; 32]);
    let adapter = match &backend.database {
        Some(url) => Adapter::postgres(url)?,
        None => Adapter::new()?,
    };
    let mut engine = adapter.into_engine();
    engine.l2 = true;
    let mut vae = Vae::open(engine, services);
    let vts = project.value_type_decls();
    let mut genesis = json!({"classes": decls});
    if !vts.is_empty() {
        genesis["value_types"] = json!(vts);
    }
    vae.call("load_genesis", &genesis)?;
    let mut findings = Vec::new();
    let ctx = ubos_dvm::host::Context {
        principal: "did:ubos:acme:01900000-0000-7000-8000-000000000002".into(),
        on_behalf_of: None,
    };
    // the seed is committed file by file, so that a failing change names its file
    let mut files: Vec<String> = Vec::new();
    for item in &project.seed {
        if !files.contains(&item.file) {
            files.push(item.file.clone());
        }
    }
    for file in files {
        let changes: Vec<Value> = project
            .seed
            .iter()
            .filter(|i| i.file == file)
            .map(|i| {
                // `branch_kinds` is a member of the seed item of a Buk, not of a change
                let mut v = i.value.clone();
                if let Some(o) = v.as_object_mut() {
                    o.remove("branch_kinds");
                }
                v
            })
            .collect();
        if let Err(e) = vae.commit(&ctx, json!({"branch": "main", "changes": changes})) {
            findings.push(finding(&file, e.code, "error", e.message, "seed"));
        }
    }
    // logic assets are committed on a feature branch (write policies of `main`)
    if !project.logic.is_empty() {
        vae.call(
            "create_branch",
            &json!({"name": "feature/forge", "from": "main"}),
        )?;
        for item in &project.logic {
            let name = item
                .value
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("asset")
                .to_string();
            let oid = asset_object_id(&name);
            let slug = name.replace('.', "-");
            if let Err(e) = vae.commit(
                &ctx,
                json!({"branch": "feature/forge", "changes": [{"op": "create", "class": "Logic",
                "object_id": oid, "slug": slug, "body": item.value}]}),
            ) {
                findings.push(finding(
                    &item.file,
                    e.code,
                    "error",
                    format!("asset {name}: {}", e.message),
                    "scripts",
                ));
            }
        }
    }
    Ok((vae, findings, recorder))
}

/// A stable object identifier for a logic asset of a project (from its name).
pub fn asset_object_id(name: &str) -> String {
    let h = ubos_dvm::content_id("ubos.chunk.v1", &json!(name)).unwrap_or_default();
    let x = &h[7..];
    format!(
        "{}-{}-7{}-8{}-{}",
        &x[0..8],
        &x[8..12],
        &x[13..16],
        &x[17..20],
        &x[20..32]
    )
}

/// Classification coverage of the project's own fields (NR-PRIV-003, DSN-DVM-824): every
/// field's effective level (declared, else the class `classification_default`, else
/// `internal`), counted by level and by source, with the fields above `confidential` named.
pub fn classification(project: &Project) -> Value {
    let base = ubos_dvm::expressions::registry();
    let decls = project.declarations();
    let vts = project.value_type_decls();
    let vts_opt = if vts.is_empty() {
        None
    } else {
        Some(vts.as_slice())
    };
    let reg = base.load(&decls, vts_opt).ok();
    let mut by_level: serde_json::Map<String, Value> = ubos_dvm::types::values::LEVELS
        .iter()
        .map(|l| (l.to_string(), json!(0)))
        .collect();
    let (mut total, mut declared, mut class_default, mut defaulted) = (0u64, 0u64, 0u64, 0u64);
    let mut personal = Vec::new();
    for d in &decls {
        let Some(class) = d.get("name").and_then(Value::as_str) else {
            continue;
        };
        let default = d.get("classification_default").and_then(Value::as_str);
        let effective = reg.as_ref().and_then(|r| r.class(class).ok());
        for f in d
            .get("fields")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let Some(name) = f.get("name").and_then(Value::as_str) else {
                continue;
            };
            let own = effective
                .and_then(|c| c.fields.get(name))
                .unwrap_or(f)
                .get("classification")
                .and_then(Value::as_str);
            let level = match (own, default) {
                (Some(l), _) => {
                    declared += 1;
                    l
                }
                (None, Some(l)) => {
                    class_default += 1;
                    l
                }
                (None, None) => {
                    defaulted += 1;
                    "internal"
                }
            };
            total += 1;
            if let Some(n) = by_level.get_mut(level) {
                *n = json!(n.as_u64().unwrap_or(0) + 1);
            }
            if matches!(level, "personal" | "sensitive_personal") {
                personal.push(json!(format!("{class}.{name} ({level})")));
            }
        }
    }
    json!({"fields": total, "declared": declared, "class_default": class_default,
        "default_internal": defaulted, "by_level": by_level, "personal": personal})
}

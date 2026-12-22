//! Schema evolution in the kernel (STD-CLS-050, -060, -061, -062 of BPA 1.0-rc11;
//! DSN-DVM-120…124; FR-MODEL-081…086; PH-2 step 7b, DEC-107).
//!
//! The pure engine — classification, the nine lens operations, the totality check — is
//! `ubos_model::lens`; the steps of the classes live in the registry
//! (`Registry::lens_body`, `Registry::current_body`) and persist with the VAE
//! (`Store::schema_steps`; the table `schema_step` on PostgreSQL). Here are:
//!
//! - the evaluator of lens expressions over `ubos-expr` ([`ExprLens`]);
//! - the declaration check of the `Lens` objects a commit writes;
//! - `change_class`: the classification of a class change on the data of a branch, the
//!   totality check of its lens and the step it records when it takes effect;
//! - the read of a version in the schema version asked for ([`lens_read`]) and the write
//!   of a change made in an older schema version ([`lens_change`]).
//!
//! **What is stored.** A version is stamped with the schema version of its class at the
//! write and never rewritten (DSN-DVM-120, -122). Every write is made in the current
//! schema version: the base of an update is read through the lenses first, and the sides
//! of a merge are aligned to it (`ubos_version` `merge_body`, DSN-DVM-124).
//!
//! **Rules of BPA 1.0-rc11.** The schema version of a class is never lowered
//! (`Engine::load_genesis` keeps the current declaration when an earlier one is loaded);
//! backward across an additive step the fields it added are left out; a step keeps the
//! body of its lens, so the lens stays in force when the `Lens` object ends; and a
//! one-way lens makes its step irreversible ([`Engine::schema_reversible`]).
//!
//! **Rules of BPA 1.0-rc12 (PH-3 step 2a, DEC-117).** Every read is a read through the
//! lenses: `Repo::version`, `version_in` and `versions` give a version in the current
//! schema version of its class, `Repo::stored_version` gives it as it was written (the
//! `schema_version` selector of a read, `diff`). A field index is an index over the lensed
//! body, rebuilt for the class after a step with a lens (`reindex_classes`). A class
//! change is classified on the named branch and on every `main` and `release` branch, and
//! steps the subclasses of the class with it (`subclasses` in the result). Loading a
//! declaration is not a class change and never lowers a schema version
//! ([`Engine::check_not_lowered`]); logic runs in the schema versions of the installation
//! record of its Buk (`EngineHost` in `execution`).

use crate::stateful::Engine;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use ubos_model::Registry;
use ubos_model::lens::{self, Fields, LENS_CLASS, LensEval, SAMPLE, Step};
use ubos_types::BpaError;
use ubos_version::{Repo, Tx};

/// The evaluator of lens expressions over `ubos-expr`: the body is `params`, typed by the
/// field declarations.
#[derive(Debug, Default)]
pub struct ExprLens;

impl LensEval for ExprLens {
    fn eval(
        &self,
        expr: &Value,
        types: &Fields,
        body: &Map<String, Value>,
    ) -> Result<Value, BpaError> {
        let params: Map<String, Value> = body
            .iter()
            .filter(|(k, v)| types.contains_key(*k) && !v.is_null())
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let r = ubos_expr::eval_expr(
            &json!({"expr": expr, "params_types": types, "params": params}),
            None,
        )?;
        Ok(r["value"].clone())
    }
}

fn s<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

fn invalid(what: &str) -> BpaError {
    BpaError::new("MODEL.INVALID_VALUE", what)
}

/// The declaration check of the lenses a commit writes (`DAT-Lens`, STD-CLS-060).
pub(crate) fn check_written(
    repo: &mut Repo<'_>,
    tx: &Tx,
    written: &[(String, String)],
) -> Result<(), BpaError> {
    for (oid, vh) in written {
        if tx.state.objects.get(oid).map(|o| o.class.as_str()) != Some(LENS_CLASS) {
            continue;
        }
        let v = repo.version_in(tx, vh)?;
        if v["tombstone"] != json!(true) {
            lens::check_lens(&v["body"])?;
        }
    }
    Ok(())
}

/// The schema version a read or a change names, when it names one.
fn asked(input: &Value) -> Result<Option<i64>, BpaError> {
    match input.get("schema_version").filter(|v| !v.is_null()) {
        None => Ok(None),
        Some(v) => v
            .as_i64()
            .map(Some)
            .ok_or_else(|| invalid("schema_version is a schema version of the class")),
    }
}

/// STD-CLS-061: the segment of a read in the schema version asked for (default: the
/// current one of the class). `version` is the stored record; nothing is stored.
pub(crate) fn lens_read(
    reg: &Registry,
    out: &mut Value,
    version: &Value,
    input: &Value,
) -> Result<(), BpaError> {
    let class = s(version, "class").unwrap_or_default();
    let (Some(stored), Ok(cur)) = (
        version.get("schema_version").and_then(Value::as_i64),
        reg.schema_version(class),
    ) else {
        return Ok(());
    };
    let wanted = asked(input)?;
    let t = wanted.unwrap_or(cur);
    if stored != t {
        let body = version["body"].as_object().cloned().unwrap_or_default();
        out["body"] = Value::Object(reg.lens_body(class, &body, stored, t)?);
    }
    if stored != t || wanted.is_some() {
        out["schema_version"] = json!(t);
    }
    Ok(())
}

/// STD-CLS-061: a create or an update made in an older schema version, as the change in
/// the current one. The body of a create is lensed forward; the patch of an update
/// applies to its base seen in that version, which needs the backward lenses. `None` for
/// a change that names no schema version.
pub(crate) fn lens_change(
    repo: &mut Repo<'_>,
    tx: &mut Tx,
    ch: &Value,
) -> Result<Option<Value>, BpaError> {
    let op = s(ch, "op").unwrap_or_default();
    if !matches!(op, "create" | "update") || ch.get("schema_version").is_none() {
        return Ok(None);
    }
    let given = ch
        .get("body")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    // 1.0-rc12 (finding LN-5): a change names a schema version the class has had — not
    // one above the current one, nor one below 1
    let older = |reg: &Registry, class: &str| -> Result<(i64, i64), BpaError> {
        let cur = reg.schema_version(class)?;
        match ch["schema_version"].as_i64() {
            Some(v) if (1..=cur).contains(&v) => Ok((v, cur)),
            _ => Err(BpaError::with_details(
                "MODEL.INVALID_VALUE",
                json!({"schema_version": ch["schema_version"], "current": cur,
                       "reason": "schema_version is a schema version of the class"}),
            )),
        }
    };
    let body = if op == "create" {
        let class = s(ch, "class").unwrap_or_default();
        if repo.reg.class(class).is_err() {
            // the create fails on its class
            return Ok(None);
        }
        let (v, cur) = older(repo.reg, class)?;
        repo.reg.lens_body(class, &given, v, cur)?
    } else {
        let oid = s(ch, "object_id").unwrap_or_default();
        let Some(o) = repo.obj(tx, oid)? else {
            return Err(BpaError::new("IAM.NOT_FOUND", "unknown object"));
        };
        let (v, cur) = older(repo.reg, &o.class)?;
        let head = repo.version_in(tx, &o.head)?;
        let mut seen = repo
            .reg
            .lens_body(&o.class, &repo.reg.current_body(&head)?, cur, v)?;
        seen.extend(given);
        repo.reg.lens_body(&o.class, &seen, v, cur)?
    };
    let mut out = ch.as_object().cloned().unwrap_or_default();
    out.remove("schema_version");
    out.insert("body".into(), Value::Object(body));
    Ok(Some(Value::Object(out)))
}

impl Engine {
    /// The steps of the classes as the store holds them, into the registry (a VAE a host
    /// reopens). A step above the current schema version of its class — a class change
    /// that did not complete — is not loaded.
    pub(crate) fn load_schema_steps(&mut self) -> Result<(), BpaError> {
        for r in self.store.schema_steps()? {
            let (Some(class), Some(n)) = (s(&r, "class"), r["schema_version"].as_i64()) else {
                continue;
            };
            if self
                .registry
                .schema_version(class)
                .is_ok_and(|cur| n <= cur)
            {
                self.registry
                    .set_step(class, n, Step::from_json(&r["step"]));
            }
        }
        Ok(())
    }

    /// The branches a class change is classified on (STD-CLS-050 since 1.0-rc12, finding
    /// LN-1): the branch named and every `main` and `release` branch — declarations are
    /// those of the VAE, so the change takes effect on all of them.
    fn class_branches(&mut self, branch: &str) -> Result<Vec<String>, BpaError> {
        let mut names = vec![branch.to_string()];
        let mut others = self.store.branch_names()?;
        others.sort();
        for b in others {
            if b != branch && matches!(self.branch_meta(&b)?.kind.as_str(), "main" | "release") {
                names.push(b);
            }
        }
        Ok(names)
    }

    /// The bodies of the current versions of a class on the branches, in the current
    /// schema version, each version once, sampled in branch and object order
    /// (STD-CLS-062): at most [`SAMPLE`].
    fn stored_current(
        &mut self,
        branches: &[String],
        class: &str,
    ) -> Result<Vec<Map<String, Value>>, BpaError> {
        let mut out = Vec::new();
        let mut seen: BTreeSet<String> = BTreeSet::new();
        for branch in branches {
            let view = self.needs_view(branch, &json!({}))?;
            let mut repo = Repo::new(self.store.as_mut(), &self.registry);
            let heads: Vec<String> = if view {
                let (v, _) = repo.view(branch, &json!({}))?;
                v.state
                    .objects
                    .values()
                    .filter(|o| o.class == class)
                    .map(|o| o.head.clone())
                    .collect()
            } else {
                let h = repo.head(branch)?;
                let cseq = repo.meta(h)?.cseq;
                repo.objects_in(branch, cseq, Some(class))?
                    .values()
                    .filter(|o| o.class == class)
                    .map(|o| o.head.clone())
                    .collect()
            };
            let heads: Vec<String> = heads
                .into_iter()
                .filter(|h| seen.insert(h.clone()))
                .collect();
            for chunk in heads.chunks(1000) {
                let versions = repo.versions(chunk)?;
                for h in chunk {
                    let Some(v) = versions.get(h) else { continue };
                    if v["tombstone"] == json!(true) {
                        continue;
                    }
                    out.push(self.registry.current_body(v)?);
                    if out.len() == SAMPLE {
                        return Ok(out);
                    }
                }
            }
        }
        Ok(out)
    }

    /// STD-CLS-050 (1.0-rc12, finding LN-9): a load never lowers the schema version of a
    /// class. The declarations a load names are checked against the current ones.
    pub fn check_not_lowered(&self, classes: &Value) -> Result<(), BpaError> {
        for d in classes.as_array().into_iter().flatten() {
            let name = s(d, "name").unwrap_or_default();
            let (Some(v), Ok(old)) = (
                d.get("schema_version").and_then(Value::as_i64),
                self.registry.decl(name),
            ) else {
                continue;
            };
            let cur = old
                .get("schema_version")
                .and_then(Value::as_i64)
                .unwrap_or(1);
            if v < cur {
                return Err(BpaError::with_details(
                    "MODEL.INVALID_VALUE",
                    json!({"class": name, "schema_version": v, "current": cur,
                           "reason": "the schema version of a class is never lowered"}),
                ));
            }
        }
        Ok(())
    }

    /// The field index after a schema step (STD-CLS-061 since 1.0-rc12, findings LN-3 and
    /// DM-5): a field index is an index over the lensed body, so the rows of the classes
    /// that took a step with a lens are rebuilt over the head objects of every branch.
    /// The index serves a branch from its head commit at the rebuild (`index_since`); a
    /// query at an earlier commit scans. Until the rebuild is complete no query answers
    /// from the index: the classes are marked unusable first.
    fn reindex_classes(&mut self, classes: &[String]) -> Result<(), BpaError> {
        if classes.is_empty() || !self.store.has_field_index() {
            return Ok(());
        }
        let mut keys: BTreeSet<String> = BTreeSet::new();
        let mut refs = false;
        for c in classes {
            let lin = self.registry.class(c)?.linearization.clone();
            for (f, _) in self.registry.indexed_fields(c) {
                keys.extend(lin.iter().map(|a| format!("{a}.{f}")));
            }
            refs |= ubos_version::state::has_relationships(&self.registry, c);
        }
        if refs {
            keys.insert(crate::stateful::REF_SINCE.to_string());
        }
        if keys.is_empty() {
            return Ok(());
        }
        let branches = self.store.branch_names()?;
        let mark = |e: &mut Engine, at: &dyn Fn(&str) -> u64| -> Result<(), BpaError> {
            for k in &keys {
                let since = e.index_since.entry(k.clone()).or_default();
                for b in &branches {
                    since.insert(b.clone(), at(b));
                }
            }
            let since = serde_json::to_value(&e.index_since).unwrap_or_default();
            e.store.put_meta("index_since", &since)
        };
        mark(self, &|_| u64::MAX)?;
        let mut heads: BTreeMap<String, u64> = BTreeMap::new();
        for branch in &branches {
            let mut repo = Repo::new(self.store.as_mut(), &self.registry);
            let head = repo.head(branch)?;
            let cseq = repo.meta(head)?.cseq;
            let mut rows: Vec<(String, String, Vec<u8>, String)> = Vec::new();
            for c in classes {
                for (oid, o) in repo.objects_in(branch, cseq, Some(c))? {
                    if o.class != *c {
                        continue;
                    }
                    // the version as a read gives it: the lensed body
                    let v = repo.version(&o.head)?;
                    for (f, key) in ubos_version::state::index_rows(&self.registry, &o.class, &v) {
                        rows.push((o.class.clone(), f, key, oid.clone()));
                    }
                }
            }
            self.store
                .replace_field_rows(branch, cseq, classes, &rows)?;
            heads.insert(branch.clone(), cseq);
        }
        mark(self, &|b| heads.get(b).copied().unwrap_or(u64::MAX))
    }

    /// `change_class {class, lens?, branch?}` (STD-CLS-050, -062): change a class
    /// declaration by one schema version. The change is classified by the kernel on the
    /// current versions of the class on `branch` and on every `main` and `release` branch
    /// (finding LN-1). An additive change takes effect; a lens-required change takes
    /// effect with a total lens and fails with `MODEL.LENS_REQUIRED` without one; a
    /// breaking change fails with `MODEL.MIGRATION_REQUIRED`, reporting its items. `lens`
    /// names a `Lens` object of the branch. `dry_run: true` classifies and changes
    /// nothing: the result is returned also for a change that would be refused, with
    /// `effective: false` (the impact report of DSN-DVM-108 as far as the classification
    /// goes).
    ///
    /// A subclass that inherits changed fields takes one schema step in the same change,
    /// with the lens of the change (finding LN-2): its stored versions take part in the
    /// classification and in the totality check, and the change is classified by the
    /// highest item over the class and these subclasses.
    ///
    /// Result: `{class, from, to, classification, changes, totality?, subclasses?}`.
    pub fn change_class(&mut self, i: &Value) -> Result<Value, BpaError> {
        let new = i.get("class").filter(|c| c.is_object());
        let name = new
            .and_then(|c| s(c, "name"))
            .filter(|n| !ubos_model::is_genesis(n) && self.registry.decl(n).is_ok())
            .ok_or_else(|| {
                BpaError::new("MODEL.REFERENCE_INVALID", "a change names a declared class")
            })?
            .to_string();
        let new = new.cloned().unwrap_or_default();
        let old = self.registry.decl(&name)?.clone();
        let from = old
            .get("schema_version")
            .and_then(Value::as_i64)
            .unwrap_or(1);
        if new.get("schema_version").and_then(Value::as_i64) != Some(from + 1) {
            return Err(invalid("a class change increments schema_version by one"));
        }
        let branch = s(i, "branch").unwrap_or("main").to_string();
        Repo::new(self.store.as_mut(), &self.registry).head(&branch)?;
        let lens = match i.get("lens").filter(|l| !l.is_null()) {
            None => None,
            Some(reference) => {
                let (_, o) = self.wf_ref(&branch, Some(reference), LENS_CLASS)?;
                let body = self.version_body(&o.head)?;
                let uri = format!("ubos://{}/Class/{name}", self.store.authority());
                let class = s(&body, "class").unwrap_or_default();
                if (class != name && class != uri) || body["from"].as_i64() != Some(from) {
                    return Err(invalid(
                        "the lens maps this class from its current schema version",
                    ));
                }
                Some(body)
            }
        };
        let old_fields = self.registry.class(&name)?.fields.clone();
        let next = self.registry.load(std::slice::from_ref(&new), None)?;
        let new_fields = next.class(&name)?.fields.clone();
        let branches = self.class_branches(&branch)?;
        let stored = self.stored_current(&branches, &name)?;
        let res = lens::classify(
            &old,
            &new,
            &old_fields,
            &new_fields,
            &stored,
            lens.as_ref(),
            self.registry.lens_eval()?,
        )?;
        let rank = |c: &str| {
            ["additive", "lens_required", "breaking"]
                .iter()
                .position(|x| *x == c)
        };
        let mut classification = res["classification"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        let mut out = json!({"class": name, "from": from, "to": from + 1,
                             "classification": classification, "changes": res["changes"]});
        if let Some(t) = res.get("totality") {
            out["totality"] = t.clone();
        }
        // the subclasses that inherit changed fields (finding LN-2)
        let mut subs: Vec<(String, Value, Step)> = Vec::new();
        let mut items: Vec<Value> = Vec::new();
        let mut names = self.registry.subclasses(&name);
        names.sort();
        for n in names.into_iter().filter(|n| *n != name) {
            let (of, nf) = (
                self.registry.class(&n)?.fields.clone(),
                next.class(&n)?.fields.clone(),
            );
            if of == nf {
                continue;
            }
            let d = self.registry.decl(&n)?.clone();
            let stored = self.stored_current(&branches, &n)?;
            let r = lens::classify(
                &d,
                &d,
                &of,
                &nf,
                &stored,
                lens.as_ref(),
                self.registry.lens_eval()?,
            )?;
            let sv = d.get("schema_version").and_then(Value::as_i64).unwrap_or(1);
            let c = r["classification"].as_str().unwrap_or_default().to_string();
            let mut item = json!({"class": n, "from": sv, "to": sv + 1, "classification": c});
            if let Some(t) = r.get("totality") {
                item["totality"] = t.clone();
            }
            items.push(item);
            if rank(&c) > rank(&classification) {
                classification = c.clone();
            }
            let mut decl = d;
            decl["schema_version"] = json!(sv + 1);
            subs.push((
                n,
                decl,
                Step {
                    classification: c,
                    lens: lens.clone(),
                    from_fields: of,
                    to_fields: nf,
                },
            ));
        }
        if !items.is_empty() {
            out["classification"] = json!(classification);
            out["subclasses"] = json!(items);
        }
        let refusal = match classification.as_str() {
            "breaking" => Some(BpaError::with_details(
                "MODEL.MIGRATION_REQUIRED",
                out.clone(),
            )),
            "lens_required" if lens.is_none() => {
                let items: Vec<&Value> = res["changes"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|c| c["classification"] == "lens_required")
                    .collect();
                Some(BpaError::with_details(
                    "MODEL.LENS_REQUIRED",
                    json!({"changes": items}),
                ))
            }
            _ => None,
        };
        if i.get("dry_run") == Some(&json!(true)) {
            out["effective"] = json!(refusal.is_none());
            if let Some(e) = &refusal {
                out["error"] = json!(e.code);
            }
            return Ok(out);
        }
        if let Some(e) = refusal {
            return Err(e);
        }
        let step = Step {
            classification: res["classification"]
                .as_str()
                .unwrap_or_default()
                .to_string(),
            lens: lens.clone(),
            from_fields: old_fields,
            to_fields: new_fields,
        };
        // the steps first: one that is stored above the schema version of its class is
        // not read, so a change that stops between the writes left nothing behind
        self.store
            .put_schema_step(&name, from + 1, &step.to_json())?;
        let mut decls = vec![new];
        for (n, decl, st) in &subs {
            let to = decl["schema_version"].as_i64().unwrap_or(1);
            self.store.put_schema_step(n, to, &st.to_json())?;
            decls.push(decl.clone());
        }
        self.load_genesis(&Value::Array(decls), None)?;
        self.registry.set_step(&name, from + 1, step);
        let mut stepped = vec![name.clone()];
        for (n, decl, st) in subs {
            let to = decl["schema_version"].as_i64().unwrap_or(1);
            self.registry.set_step(&n, to, st);
            stepped.push(n);
        }
        // a field index is an index over the lensed body (STD-CLS-061): a step with a
        // lens is followed by the re-indexing of the classes that took it
        if lens.is_some() {
            self.reindex_classes(&stepped)?;
        }
        Ok(out)
    }

    /// Whether the steps of a class from schema version `from` up to `to` can be taken
    /// backward (STD-CLS-060 since 1.0-rc11): a one-way lens makes the upgrade that ships
    /// it irreversible. With `to` absent, up to the current schema version.
    pub fn schema_reversible(
        &self,
        class: &str,
        from: i64,
        to: Option<i64>,
    ) -> Result<bool, BpaError> {
        let to = match to {
            Some(t) => t,
            None => self.registry.schema_version(class)?,
        };
        Ok(((from + 1)..=to).all(|n| !self.registry.step(class, n).is_some_and(Step::one_way)))
    }

    /// `schema_steps {class?}` (kernel host API): the steps of the classes, `{class,
    /// schema_version, classification, lens, one_way}` each.
    pub fn schema_steps(&mut self, i: &Value) -> Result<Value, BpaError> {
        let only = s(i, "class");
        let steps: Vec<Value> = self
            .registry
            .steps()
            .filter(|(c, _, _)| only.is_none_or(|o| o == *c))
            .map(|(c, n, st)| {
                json!({"class": c, "schema_version": n, "classification": st.classification,
                       "lens": st.lens, "one_way": st.one_way()})
            })
            .collect();
        Ok(json!({"steps": steps}))
    }
}

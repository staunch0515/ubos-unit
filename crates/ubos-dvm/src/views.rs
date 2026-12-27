//! View payloads (PH-1 step 13c, DEC-073; DSN-DVM-920…922; STD-CLS-023; FR-UX-011…015,
//! FR-UX-031).
//!
//! `view` resolves the view of an object (or of a class, for the form of a new object) in a
//! mode and returns a payload with the data, the field states and the available actions,
//! computed server-side for the principal: a field is hidden by the lifecycle's field rules
//! or a sheet's `field_visibility`, read-only when the principal may not update the object,
//! when the state's rules or a sheet say so, or when the field is computed; required by the
//! declaration, the state's rules or a sheet's `field_required`; masked by a sheet's `mask`
//! (`hide`, `partial`, `hash`; FR-IAM-061 in the view). The view is the one declared for
//! the mode by the first class of the linearization that declares one, refined by a context
//! variant (role, device, locale), else a view generated from the effective definition
//! (FR-UX-012). With `staged` edits the payload carries the violations the flush would
//! report and the field states of the edited body, without a flush (DSN-DVM-921). For a
//! snapshot, principal and view the payload is deterministic (`payload_hash`; DSN-DVM-922).

use crate::flow::{Lifecycle, Lifecycles, Permit, state_of};
use crate::relations::{extensions_of, resolve};
use crate::sheets::cascade_state;
use crate::stateful::Engine;
use serde_json::{Map, Value, json};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use ubos_authz::Resource;
use ubos_model::Registry;
use ubos_types::error::invalid;
use ubos_types::{BpaError, content_id};
use ubos_version::{Repo, State};

fn s<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

fn list(v: Option<&Value>) -> BTreeSet<String> {
    v.and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect()
}

/// The widget a generated view uses for a field type, by its name in the widget catalogue
/// 1.0 (DSN-WSP-002, FR-UX-012, FR-UX-014): `text`, `number`, `decimal`, `date`, `instant`,
/// `enum` and `reference` are widgets of the catalogue; a client renders a name its
/// catalogue does not hold with its generic read-only widget.
fn widget(t: &str) -> &'static str {
    match t {
        "text" => "text",
        "integer" => "number",
        "decimal" => "decimal",
        "money" => "money",
        "boolean" => "checkbox",
        "enum" => "enum",
        "date" => "date",
        "instant" => "instant",
        "reference" => "reference",
        "list" => "list",
        _ => "json",
    }
}

/// A masked value: `partial` keeps the last four characters of a text, `hash` replaces the
/// value by its content ID; `hide` is handled by the caller (the value is left out).
fn masked(mode: &str, v: &Value) -> Result<Value, BpaError> {
    Ok(match mode {
        "partial" => match v.as_str() {
            Some(t) => {
                let n = t.chars().count();
                let keep = n.min(4);
                let stars: String = "*".repeat(n - keep);
                let tail: String = t.chars().skip(n - keep).collect();
                json!(format!("{stars}{tail}"))
            }
            None => json!("***"),
        },
        "hash" => json!(content_id("ubos.chunk.v1", v)?),
        _ => v.clone(),
    })
}

/// The modes of a view (STD-CLS-023).
pub const VIEW_MODES: [&str; 6] = ["view", "edit", "create", "list", "card", "print"];

/// The modes that display and do not edit: every field of a generated view is read-only.
const DISPLAY_MODES: [&str; 4] = ["view", "card", "print", "list"];

/// The keys of the context a variant of a declared view names (STD-CLS-023).
const VARIANT_KEYS: [&str; 3] = ["device", "role", "locale"];

/// A view a class declares for a mode (STD-CLS-023).
struct Declared {
    /// The class of the linearization that declares the view.
    class: String,
    /// The URI of the view: that of the variant, when one matches.
    uri: String,
    /// The index of the variant that refines the view, in the order of its declaration.
    variant: Option<usize>,
}

/// The variant of a view declaration that refines it for a context (STD-CLS-023): the one
/// whose keys all match the context and that has the most keys; the first declared wins a
/// tie. A variant that names no key refines nothing.
fn best_variant(decl: &Value, vctx: &Value) -> Option<usize> {
    let mut best: Option<(usize, usize)> = None;
    for (k, var) in decl
        .get("variants")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .enumerate()
    {
        let keys: Vec<&str> = VARIANT_KEYS
            .into_iter()
            .filter(|x| var.get(*x).is_some())
            .collect();
        if !keys.is_empty()
            && keys.iter().all(|x| vctx.get(*x) == var.get(*x))
            && best.is_none_or(|(_, n)| keys.len() > n)
        {
            best = Some((k, keys.len()));
        }
    }
    best.map(|(k, _)| k)
}

/// The declared view of a class for a mode and a context (STD-CLS-023): that of the first
/// class of the linearization that declares one for the mode, refined by its best matching
/// variant. The views of a class are those of its declaration, then those the extensions
/// of that class add or override, in extension order (`order`, then namespace;
/// STD-CLS-030); a later declaration of a mode overrides an earlier one. A declaration
/// that names no view fails with `MODEL.REFERENCE_INVALID`.
fn declared_view(
    reg: &Registry,
    exts: &[Value],
    lin: &[String],
    mode: &str,
    vctx: &Value,
) -> Result<Option<Declared>, BpaError> {
    for c in lin {
        let own = reg
            .decl(c)
            .ok()
            .and_then(|d| d.get("views"))
            .and_then(Value::as_array)
            .into_iter()
            .flatten();
        let mut of_class: Vec<&Value> = exts
            .iter()
            .filter(|e| s(e, "target") == Some(c.as_str()))
            .collect();
        of_class.sort_by_key(|e| {
            (
                e.get("order").and_then(Value::as_i64).unwrap_or_default(),
                s(e, "namespace").unwrap_or_default(),
            )
        });
        let added = of_class.into_iter().flat_map(|e| {
            e.get("views")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
        });
        let Some(v) = own
            .chain(added)
            .rfind(|v| v.is_object() && s(v, "mode") == Some(mode))
        else {
            continue;
        };
        let variant = best_variant(v, vctx);
        let uri = match variant {
            Some(k) => s(&v["variants"][k], "view"),
            None => s(v, "view").or_else(|| s(v, "uri")),
        };
        let uri = uri.ok_or_else(|| {
            BpaError::new(
                "MODEL.REFERENCE_INVALID",
                format!("the view of {c} for {mode} names no view"),
            )
        })?;
        return Ok(Some(Declared {
            class: c.clone(),
            uri: uri.to_string(),
            variant,
        }));
    }
    Ok(None)
}

/// The object a declared view names (STD-CLS-023): an object below `ViewAsset` of the
/// snapshot, else `MODEL.REFERENCE_INVALID`.
fn view_object(reg: &Registry, st: &State, authority: &str, uri: &str) -> Result<String, BpaError> {
    resolve(st, uri, authority)
        .filter(|id| {
            reg.class(&st.objects[id].class)
                .is_ok_and(|c| c.linearization.iter().any(|x| x == "ViewAsset"))
        })
        .ok_or_else(|| BpaError::new("MODEL.REFERENCE_INVALID", format!("view {uri} not found")))
}

/// The fields of an effective definition in the order of their declaration (STD-CLS-012):
/// the fold over the reversed linearization, most general class first, then the fields
/// the extensions add, most general target first, then by `order`, then by namespace
/// (STD-CLS-030). A field keeps the place of its first declaration.
fn declared_order(reg: &Registry, exts: &[Value], class: &ubos_model::Class) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut add = |name: String| {
        if class.fields.contains_key(&name) && !out.contains(&name) {
            out.push(name);
        }
    };
    let names = |v: Option<&Value>| -> Vec<String> {
        v.and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|f| s(f, "name").map(str::to_string))
            .collect()
    };
    for c in class.linearization.iter().rev() {
        for n in names(reg.decl(c).ok().and_then(|d| d.get("fields"))) {
            add(n);
        }
    }
    let pos = |e: &Value| {
        class
            .linearization
            .iter()
            .rev()
            .position(|c| s(e, "target") == Some(c.as_str()))
    };
    let mut applied: Vec<&Value> = exts.iter().filter(|e| pos(e).is_some()).collect();
    applied.sort_by_key(|e| {
        (
            pos(e),
            e.get("order").and_then(Value::as_i64).unwrap_or_default(),
            s(e, "namespace").unwrap_or_default(),
        )
    });
    for e in applied {
        let ns = s(e, "namespace").unwrap_or_default();
        for n in names(e.get("fields")) {
            add(format!("{ns}.{n}"));
        }
    }
    for n in class.fields.keys() {
        add(n.clone());
    }
    out
}

/// The context variant of a view body that matches the request (role, device class,
/// locale): the first variant whose every stated key matches.
fn variant<'a>(body: &'a Value, input: &Value) -> Option<&'a Value> {
    body.get("variants")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find(|v| {
            ["role", "device", "locale"].iter().all(|k| match s(v, k) {
                Some(want) => s(input, k) == Some(want),
                None => true,
            })
        })
}

/// Whether a port is kept out of generated user interfaces (PH-3 part 5c, DEC-123): its
/// declaration says `ui: {hidden: true}`. Such a port is one that people do not call —
/// a step of a workflow, a port that another port passes a call on to, a port kept for
/// callers of an earlier version. It is a port like every other for the kernel: its
/// permission, its guards and its rules decide every call; only the navigation and the
/// actions of a view payload omit it (IF-DVM-014).
pub fn port_hidden(decl: &Value) -> bool {
    decl["ui"]["hidden"] == json!(true)
}

/// The label of a port for a user interface: `ui.label` of its declaration, else its name.
pub fn port_label(decl: &Value, name: &str) -> String {
    decl["ui"]["label"]
        .as_str()
        .filter(|l| !l.is_empty())
        .unwrap_or(name)
        .to_string()
}

/// The fields a rule reads of the object it checks: every `this.<name>` of its text, in
/// the order of their first appearance.
pub fn rule_fields(rule: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let b = rule.as_bytes();
    let word = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    let mut i = 0;
    while let Some(at) = rule[i..].find("this.") {
        let start = i + at;
        i = start + 5;
        // `this` is a word of its own, not the end of another name
        if start > 0 && (word(b[start - 1]) || b[start - 1] == b'.') {
            continue;
        }
        let end = i + b[i..].iter().take_while(|c| word(**c)).count();
        let name = &rule[i..end];
        if !name.is_empty() && !out.iter().any(|n| n == name) {
            out.push(name.to_string());
        }
        i = end;
    }
    out
}

/// The field a member of a refusal names: `name`, `this.name` or the path `/name/…`.
fn named_field(v: &Value) -> Option<String> {
    let t = v
        .as_str()?
        .trim_start_matches("this.")
        .trim_start_matches('/');
    let name = t.split(['/', '.']).next().unwrap_or_default();
    (!name.is_empty()).then(|| name.to_string())
}

/// The fields a violation or a refusal names itself, in its own members or in those of its
/// details: `field`, `parameter` and `path` (one field each) and `fields` (a list).
pub fn stated_fields(v: &Value) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut add = |name: Option<String>| {
        if let Some(n) = name
            && !out.contains(&n)
        {
            out.push(n);
        }
    };
    let details = v.get("details").or_else(|| v.get("explanation"));
    for src in [Some(v), details].into_iter().flatten() {
        for k in ["field", "parameter", "path"] {
            add(src.get(k).and_then(named_field));
        }
        for f in src
            .get("fields")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            add(named_field(f));
        }
    }
    out
}

/// What the snapshot resolves for a view: the registry with the extensions in force, the
/// lifecycle, the state, the view (declared or generated), the effective sheet values and
/// the fields of the class in the order of their declaration.
type Resolved = (
    Registry,
    Option<Lifecycle>,
    Option<String>,
    Value,
    ubos_rules::Effective,
    Vec<String>,
);

impl Engine {
    /// The fields a violation or a refusal is about (PH-3 part 5c, DEC-123; DSN-WSP-104):
    /// those it states itself ([`stated_fields`] — the details of a `fail` of a port's
    /// logic name them as `field` or `fields`), else the fields the rule of the validation
    /// it names reads — a validation of `class`, or the only validation of that name
    /// among the classes of the registry. Empty when the refusal is about no field in
    /// particular. A client shows the refusal at those of the fields that its form holds.
    pub fn refusal_fields(&self, class: &str, v: &Value) -> Vec<String> {
        let stated = stated_fields(v);
        if !stated.is_empty() {
            return stated;
        }
        // a refusal that lists violations is about the fields of each of them
        let details = v.get("details").or_else(|| v.get("explanation"));
        if let Some(list) = details
            .and_then(|d| d.get("violations"))
            .and_then(Value::as_array)
        {
            let mut out: Vec<String> = Vec::new();
            for f in list.iter().flat_map(|x| self.refusal_fields(class, x)) {
                if !out.contains(&f) {
                    out.push(f);
                }
            }
            return out;
        }
        let Some(name) = s(v, "name") else {
            return Vec::new();
        };
        let rule_in = |c: &ubos_model::Class| -> Option<String> {
            c.validations
                .iter()
                .find(|r| s(r, "name") == Some(name))
                .and_then(|r| s(r, "rule"))
                .map(str::to_string)
        };
        let rule = match self.registry.class(class).ok().and_then(rule_in) {
            Some(r) => Some(r),
            None => {
                let mut found: Vec<String> = self.registry.classes().filter_map(rule_in).collect();
                found.dedup();
                match found.as_slice() {
                    [one] => Some(one.clone()),
                    _ => None,
                }
            }
        };
        rule.map(|r| rule_fields(&r)).unwrap_or_default()
    }

    /// The violations of a validation preview: those it reports, or the error the flush
    /// would fail with (a constraint, a field rule, a declaration) as one violation. Each
    /// names the `fields` it is about, where known ([`Engine::refusal_fields`]).
    fn staged_violations(&mut self, class: &str, input: &Value) -> Result<Value, BpaError> {
        let mut violations = self.staged_violations_raw(input)?;
        for v in violations.as_array_mut().into_iter().flatten() {
            let fields = self.refusal_fields(class, v);
            if !fields.is_empty() {
                v["fields"] = json!(fields);
            }
        }
        Ok(violations)
    }

    fn staged_violations_raw(&mut self, input: &Value) -> Result<Value, BpaError> {
        match self.validate(input) {
            Ok(r) => Ok(r["violations"].clone()),
            Err(e)
                if e.code.starts_with("MODEL.")
                    || e.code.starts_with("FLOW.")
                    || e.code.starts_with("RULE.") =>
            {
                let mut v = json!({"code": e.code, "severity": "error", "message": e.message});
                if let Some(d) = e.details {
                    v["details"] = d;
                }
                Ok(json!([v]))
            }
            Err(e) => Err(e),
        }
    }

    /// `view {branch, object_id | class, mode?, staged?, principal?, role?, device?,
    /// locale?, ...coordinates}`: the view payload (DSN-DVM-920). The mode is one of the
    /// six of STD-CLS-023 ([`VIEW_MODES`]; `view` without one), another name fails with
    /// `MODEL.INVALID_VALUE` (PH-4 part 2b, DEC-138 item 5). The fields come in the order
    /// of their declaration and are read-only in a display mode, as [`Engine::resolve_view`]
    /// gives them.
    pub fn view(&mut self, input: &Value) -> Result<Value, BpaError> {
        let branch = s(input, "branch").unwrap_or("main").to_string();
        let mode = s(input, "mode").unwrap_or("view").to_string();
        if !VIEW_MODES.contains(&mode.as_str()) {
            return Err(invalid(format!("mode is one of {}", VIEW_MODES.join(", "))));
        }
        let display = DISPLAY_MODES.contains(&mode.as_str());
        let oid = s(input, "object_id").map(str::to_string);
        // the snapshot: the object's view, or the branch view for a class form
        let (object, st, ev): (
            Option<(ubos_version::ObjectState, Value)>,
            State,
            BTreeMap<String, String>,
        ) = match &oid {
            Some(oid) => {
                let (o, _, ev, st) = self.object_view(&branch, input, oid)?;
                let st = match st {
                    Some(st) => st,
                    None => {
                        let time = input.get("time").and_then(Value::as_u64);
                        Repo::new(self.store.as_mut(), &self.registry).state_at(&branch, time)?
                    }
                };
                let v = Repo::new(self.store.as_mut(), &self.registry).version(&o.head)?;
                if v["tombstone"] == json!(true) {
                    return Err(BpaError::new("IAM.NOT_FOUND", "unknown object"));
                }
                (Some((o, v)), st, ev)
            }
            None => {
                let (v, _) = Repo::new(self.store.as_mut(), &self.registry).view(&branch, input)?;
                (None, v.state, v.evaluated_at)
            }
        };
        let class = match &object {
            Some((o, _)) => o.class.clone(),
            None => s(input, "class")
                .ok_or_else(|| {
                    BpaError::new(
                        "MODEL.DECLARATION_INCOMPLETE",
                        "view names an object or a class",
                    )
                })?
                .to_string(),
        };
        self.registry.decl(&class)?;
        // authorization (DSN-DVM-804): the object must be readable; what the principal may
        // do decides the field states and the actions
        let principal = Engine::principal_of(input);
        let set = match &principal {
            Some(_) => self.policy_set_in(&st, &branch)?,
            None => None,
        };
        let ctx = self.access_ctx(input, &branch)?;
        let kind = self.branch_meta(&branch)?.kind;
        let resource = match &object {
            Some((o, v)) => {
                self.object_resource(&branch, oid.as_deref().unwrap_or_default(), o, v)?
            }
            None => Resource::Class {
                name: class.clone(),
            },
        };
        let mut may_write = true;
        let mut perms: BTreeMap<String, bool> = BTreeMap::new();
        if let (Some(p), Some(set)) = (&principal, &set) {
            if object.is_some() {
                self.enforce(set, &branch, p, "read", &resource, &ctx)?;
            }
            let write = if object.is_some() { "update" } else { "create" };
            may_write = self
                .decide_access(set, &branch, p, write, &resource, &ctx, None)?
                .allow;
            let branch_res = Resource::Branch {
                name: branch.clone(),
                kind: kind.clone(),
            };
            if may_write {
                may_write = self
                    .decide_access(set, &branch, p, write, &branch_res, &ctx, None)?
                    .allow;
            }
            let ports: Vec<String> = self
                .registry
                .class(&class)?
                .ports
                .values()
                .filter_map(|p| s(&p.decl, "permission").map(str::to_string))
                .filter(|p| p != "none")
                .collect();
            for perm in ports {
                let ok = self
                    .decide_access(set, &branch, p, &perm, &resource, &ctx, None)?
                    .allow;
                perms.insert(perm, ok);
            }
        }
        // the body, with the staged edits (DSN-DVM-921)
        // a version stored in another schema version is seen through its lenses, as a read
        // gives it (STD-CLS-061)
        let head_body: Map<String, Value> = match &object {
            Some((_, v)) => {
                let stored = v["body"].as_object().cloned().unwrap_or_default();
                match (
                    v.get("schema_version").and_then(Value::as_i64),
                    self.registry.schema_version(&class),
                ) {
                    (Some(from), Ok(to)) if from != to => {
                        self.registry.lens_body(&class, &stored, from, to)?
                    }
                    _ => stored,
                }
            }
            None => Map::new(),
        };
        let staged = input.get("staged").and_then(Value::as_object).cloned();
        let mut body = head_body.clone();
        if let Some(st_) = &staged {
            for (k, v) in st_ {
                if v.is_null() {
                    body.remove(k);
                } else {
                    body.insert(k.clone(), v.clone());
                }
            }
        }
        let body_v = Value::Object(body.clone());
        let asof = self.default_valid_of(&class);
        // the effective definition at the snapshot, the lifecycle, the declared view and
        // the sheets
        let authority = self.store.authority();
        let (reg, lc, state, view, eff, order): Resolved = {
            let mut repo = Repo::new(self.store.as_mut(), &self.registry);
            let exts = extensions_of(&mut repo, &st)?;
            let reg: Cow<Registry> = if exts.is_empty() {
                Cow::Borrowed(&self.registry)
            } else {
                Cow::Owned(self.registry.with_extensions(&exts)?)
            };
            let reg = reg.into_owned();
            let lc = Lifecycles::of(&repo).lifecycle(&mut repo, None, &st, &reg, &class)?;
            let state = match &object {
                Some((_, v)) => state_of(v),
                None => lc
                    .as_ref()
                    .and_then(|(_, _, b)| s(b, "initial").map(str::to_string)),
            };
            let lin = reg.class(&class)?.linearization.clone();
            let view = match declared_view(&reg, &exts, &lin, &mode, input)? {
                Some(d) => {
                    let (declared_by, uri) = (d.class, d.uri);
                    let void = view_object(&reg, &st, &authority, &uri)?;
                    let vo = &st.objects[&void];
                    let vv = repo.version(&vo.head)?;
                    let layout = variant(&vv["body"], input)
                        .and_then(|x| x.get("layout"))
                        .or_else(|| vv["body"].get("layout"))
                        .cloned()
                        .unwrap_or_else(|| vv["body"].clone());
                    json!({"source": "declared", "declared_by": declared_by, "uri": uri,
                        "object_id": void, "version_hash": vo.head, "layout": layout})
                }
                None => json!({"source": "generated"}),
            };
            let (eff, _, _) = cascade_state(
                &mut repo,
                None,
                &st,
                &reg,
                &mut self.rules,
                &class,
                &body_v,
                &asof,
                &ctx,
                state.as_deref(),
            )?;
            let order = declared_order(&reg, &exts, reg.class(&class)?);
            (reg, lc, state, view, eff, order)
        };
        let value = |p: &str| eff.get(p).map(|(v, _)| v.clone()).unwrap_or(Value::Null);
        // a map-typed property cascades per key (`field_visibility.note`; STD-LGS-001)
        let keyed = |p: &str| -> Map<String, Value> {
            let mut out = value(p).as_object().cloned().unwrap_or_default();
            for (path, (v, _)) in &eff {
                if let Some(k) = path.strip_prefix(p)
                    && let Some(k) = k.strip_prefix('.')
                {
                    out.insert(k.to_string(), v.clone());
                }
            }
            out
        };
        let visibility = keyed("field_visibility");
        let mask = keyed("mask");
        let sheet_required = list(Some(&value("field_required")));
        let sheet_read_only = value("read_only") == json!(true);
        let rules = match (&lc, &state) {
            (Some((_, _, lcb)), Some(st_)) => ubos_flow::field_rules(lcb, st_).cloned(),
            _ => None,
        };
        let lc_hidden = list(rules.as_ref().and_then(|r| r.get("hidden")));
        let lc_read_only = list(rules.as_ref().and_then(|r| r.get("read_only")));
        let lc_required = list(rules.as_ref().and_then(|r| r.get("required")));
        let eff_class = reg.class(&class)?.clone();
        let class_default = reg
            .decl(&class)
            .ok()
            .and_then(|d| s(d, "classification_default"))
            .unwrap_or("internal")
            .to_string();
        // the fields and the data (FR-UX-013)
        let mut fields = Vec::new();
        let mut data = Map::new();
        let mut shown: Vec<String> = Vec::new();
        for name in &order {
            let decl = &eff_class.fields[name];
            let vis = visibility.get(name).and_then(Value::as_str);
            if vis == Some("hidden") || lc_hidden.contains(name) {
                continue;
            }
            let t = s(decl, "type").unwrap_or("json");
            let computed = decl.get("computed").is_some_and(|c| !c.is_null());
            let read_only = display
                || !may_write
                || sheet_read_only
                || computed
                || vis == Some("read_only")
                || lc_read_only.contains(name);
            let required = decl.get("required") == Some(&json!(true))
                || sheet_required.contains(name)
                || lc_required.contains(name);
            let mut f = json!({"name": name, "type": t, "label": decl.get("label").cloned().unwrap_or_else(|| json!(name)),
                "required": required, "read_only": read_only, "widget": widget(t),
                "classification": decl.get("classification").cloned().unwrap_or_else(|| json!(class_default))});
            for k in ["description", "constraints", "default", "relationship"] {
                if let Some(v) = decl.get(k).filter(|v| !v.is_null()) {
                    f[k] = v.clone();
                }
            }
            let m = mask.get(name).and_then(Value::as_str);
            if let Some(m) = m {
                f["masked"] = json!(m);
            }
            if let Some(v) = body.get(name)
                && m != Some("hide")
            {
                data.insert(name.clone(), masked(m.unwrap_or(""), v)?);
            }
            shown.push(name.clone());
            fields.push(f);
        }
        let view = match view {
            Value::Object(mut m) if m.get("source") == Some(&json!("generated")) => {
                let mut layout = json!({"sections": [{"name": "fields", "fields": shown}]});
                if let Some((lo, _, _)) = &lc {
                    layout["lifecycle"] = json!(lo);
                }
                m.insert("layout".into(), layout);
                Value::Object(m)
            }
            v => v,
        };
        // the actions of the object (DSN-DVM-732)
        let actions = match &oid {
            Some(oid) if staged.is_none() => {
                let mut permit = |perm: &str, _: &str| perms.get(perm).copied().unwrap_or(true);
                let p: Permit<'_> = &mut permit;
                // the guards of a port name the caller (`ctx.principal`, STD-ISA-050)
                let mut actx = ctx.clone();
                if let Some(pr) = &principal {
                    actx.insert("principal".into(), json!(pr.id));
                }
                let a = self.actions_in(&st, &branch, oid, &actx, Some(p), None)?;
                // a port kept out of generated user interfaces is no action of the view
                let ports = &self.registry.class(&class)?.ports;
                let shown: Vec<Value> = a["actions"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|x| {
                        s(x, "port")
                            .and_then(|n| ports.get(n))
                            .is_none_or(|p| !port_hidden(&p.decl))
                    })
                    .map(|x| {
                        // the label of the port, where its declaration gives one
                        let mut x = x.clone();
                        if let Some(n) = s(&x, "port").map(str::to_string)
                            && let Some(p) = ports.get(&n)
                        {
                            x["label"] = json!(port_label(&p.decl, &n));
                        }
                        x
                    })
                    .collect();
                json!(shown)
            }
            _ => json!([]),
        };
        // the violations of the staged edits, as the flush would report them (DSN-DVM-921):
        // the validation violations, or the model, flow or rule error the flush would fail
        // with, as one violation naming its code
        let violations = match (&staged, &object) {
            (Some(_), Some((o, _))) => {
                let process =
                    json!({"channel": ctx["channel"], "principal_kind": ctx["principal_kind"]});
                Some(self.staged_violations(
                    &class,
                    &json!({"branch": branch, "changes": [{"op": "update",
                    "object_id": oid, "base": o.head, "body": body}], "process": process}),
                )?)
            }
            (Some(_), None) => {
                let new_id =
                    s(input, "object_id").unwrap_or("01900000-0000-7000-8000-00000000ffff");
                let process =
                    json!({"channel": ctx["channel"], "principal_kind": ctx["principal_kind"]});
                let slug = s(input, "slug").unwrap_or("staged");
                Some(self.staged_violations(&class, &json!({"branch": branch, "changes": [{"op": "create",
                    "object_id": new_id, "class": class, "slug": slug, "body": body}], "process": process}))?)
            }
            _ => None,
        };
        // read logging of `audit_level: strict` (STD-LGS-011; no field values)
        if value("audit_level") == json!("strict")
            && let Some(p) = &principal
        {
            self.security_append(
                "read.view",
                json!({"principal": p.id, "class": class, "object_id": oid, "branch": branch, "mode": mode}),
            )?;
        }
        let mut payload = json!({
            "class": class, "mode": mode, "view": view, "fields": fields, "data": data,
            "actions": actions,
            "permissions": {"read": true, (if object.is_some() { "update" } else { "create" }): may_write},
            "evaluated_at": ev,
        });
        if let Some(oid) = &oid {
            payload["object_id"] = json!(oid);
            if let Some((o, _)) = &object {
                payload["version_hash"] = json!(o.head);
            }
        }
        if let Some(st_) = &state {
            payload["state"] = json!(st_);
        }
        if let Some(v) = violations {
            payload["violations"] = v;
        }
        // DSN-DVM-922: the hash of the payload for the evidence of what a user saw
        payload["payload_hash"] = json!(content_id("ubos.chunk.v1", &payload)?);
        Ok(payload)
    }

    /// `resolve_view {branch, object_id | class, mode, ctx?, ...coordinates}`: the view of
    /// an object or a class for a mode and a context `{device, role, locale}`, the adapter
    /// operation of STD-CLS-023 (BPA 1.0, DEC-130). It answers with the resolution that
    /// [`Engine::view`] builds its payload on: `{source: "declared", class, mode, view,
    /// view_id, variant}` for the view declared by the first class of the linearization
    /// that declares one for the mode, refined by its best matching variant; else
    /// `{source: "generated", class, mode, generated: {fields, ports, state?}}` — the
    /// visible fields of the effective definition in the order of their declaration, each
    /// with its type, label and classification, `required` and `read_only` where they hold
    /// (the declaration, a sheet's `field_visibility`, the field rules of the lifecycle
    /// state; every field is read-only in a display mode), the ports available in the
    /// state, and the state. Unlike the payload it is the same for every principal: no
    /// data, no permissions, no masking. A mode outside the six of the clause and a context
    /// with another key fail with `MODEL.INVALID_VALUE`.
    pub fn resolve_view(&mut self, input: &Value) -> Result<Value, BpaError> {
        let branch = s(input, "branch").unwrap_or("main").to_string();
        let mode = s(input, "mode")
            .filter(|m| VIEW_MODES.contains(m))
            .ok_or_else(|| invalid(format!("mode is one of {}", VIEW_MODES.join(", "))))?
            .to_string();
        let vctx = match input.get("ctx") {
            None | Some(Value::Null) => json!({}),
            Some(Value::Object(m)) if m.keys().all(|k| VARIANT_KEYS.contains(&k.as_str())) => {
                Value::Object(m.clone())
            }
            Some(_) => return Err(invalid("ctx has device, role and locale")),
        };
        let oid = s(input, "object_id").map(str::to_string);
        // the snapshot: the object's view, or the branch view for a class
        let (object, st): (Option<Value>, State) = match &oid {
            Some(oid) => {
                let (o, _, _, st) = self.object_view(&branch, input, oid)?;
                let st = match st {
                    Some(st) => st,
                    None => {
                        let time = input.get("time").and_then(Value::as_u64);
                        Repo::new(self.store.as_mut(), &self.registry).state_at(&branch, time)?
                    }
                };
                let v = Repo::new(self.store.as_mut(), &self.registry).version(&o.head)?;
                if v["tombstone"] == json!(true) {
                    return Err(BpaError::new("IAM.NOT_FOUND", "unknown object"));
                }
                (Some(v), st)
            }
            None => {
                let (v, _) = Repo::new(self.store.as_mut(), &self.registry).view(&branch, input)?;
                (None, v.state)
            }
        };
        let class = match &oid {
            Some(oid) => st
                .objects
                .get(oid)
                .map(|o| o.class.clone())
                .ok_or_else(|| BpaError::new("IAM.NOT_FOUND", "unknown object"))?,
            None => s(input, "class")
                .ok_or_else(|| {
                    BpaError::new(
                        "MODEL.DECLARATION_INCOMPLETE",
                        "resolve_view names an object or a class",
                    )
                })?
                .to_string(),
        };
        self.registry.decl(&class)?;
        let body_v = match &object {
            Some(v) => {
                let stored = v["body"].as_object().cloned().unwrap_or_default();
                Value::Object(
                    match (
                        v.get("schema_version").and_then(Value::as_i64),
                        self.registry.schema_version(&class),
                    ) {
                        (Some(from), Ok(to)) if from != to => {
                            self.registry.lens_body(&class, &stored, from, to)?
                        }
                        _ => stored,
                    },
                )
            }
            None => json!({}),
        };
        let asof = self.default_valid_of(&class);
        let ctx = self.access_ctx(input, &branch)?;
        let authority = self.store.authority();
        let mut repo = Repo::new(self.store.as_mut(), &self.registry);
        let exts = extensions_of(&mut repo, &st)?;
        let reg: Cow<Registry> = if exts.is_empty() {
            Cow::Borrowed(&self.registry)
        } else {
            Cow::Owned(self.registry.with_extensions(&exts)?)
        };
        let reg = reg.into_owned();
        let eff_class = reg.class(&class)?.clone();
        if let Some(d) = declared_view(&reg, &exts, &eff_class.linearization, &mode, &vctx)? {
            let view_id = view_object(&reg, &st, &authority, &d.uri)?;
            return Ok(json!({"source": "declared", "class": d.class, "mode": mode,
                "view": d.uri, "view_id": view_id, "variant": d.variant}));
        }
        // the generated view of the effective definition
        let lc = Lifecycles::of(&repo).lifecycle(&mut repo, None, &st, &reg, &class)?;
        let state = match &object {
            Some(v) => state_of(v),
            None => lc
                .as_ref()
                .and_then(|(_, _, b)| s(b, "initial").map(str::to_string)),
        };
        let (eff, _, _) = cascade_state(
            &mut repo,
            None,
            &st,
            &reg,
            &mut self.rules,
            &class,
            &body_v,
            &asof,
            &ctx,
            state.as_deref(),
        )?;
        let mut visibility = eff
            .get("field_visibility")
            .and_then(|(v, _)| v.as_object().cloned())
            .unwrap_or_default();
        for (path, (v, _)) in &eff {
            if let Some(k) = path.strip_prefix("field_visibility.") {
                visibility.insert(k.to_string(), v.clone());
            }
        }
        let rules = match (&lc, &state) {
            (Some((_, _, lcb)), Some(st_)) => ubos_flow::field_rules(lcb, st_).cloned(),
            _ => None,
        };
        let lc_hidden = list(rules.as_ref().and_then(|r| r.get("hidden")));
        let lc_read_only = list(rules.as_ref().and_then(|r| r.get("read_only")));
        let lc_required = list(rules.as_ref().and_then(|r| r.get("required")));
        let class_default = reg
            .decl(&class)
            .ok()
            .and_then(|d| s(d, "classification_default"))
            .unwrap_or("internal")
            .to_string();
        let display = DISPLAY_MODES.contains(&mode.as_str());
        let mut fields = Vec::new();
        for name in declared_order(&reg, &exts, &eff_class) {
            let decl = &eff_class.fields[&name];
            let vis = visibility.get(&name).and_then(Value::as_str);
            if vis == Some("hidden") || lc_hidden.contains(&name) {
                continue;
            }
            let mut f = json!({"name": name, "type": s(decl, "type").unwrap_or("json"),
                "label": decl.get("label").filter(|l| !l.is_null()).cloned().unwrap_or_else(|| json!(name)),
                "classification": decl.get("classification").filter(|c| !c.is_null()).cloned()
                    .unwrap_or_else(|| json!(class_default))});
            if decl.get("required") == Some(&json!(true)) || lc_required.contains(&name) {
                f["required"] = json!(true);
            }
            if display || vis == Some("read_only") || lc_read_only.contains(&name) {
                f["read_only"] = json!(true);
            }
            fields.push(f);
        }
        // the ports available in the state (a port without `states` is always available)
        let ports: Vec<&String> = eff_class
            .ports
            .iter()
            .filter(|(_, p)| {
                let states = list(p.decl.get("states"));
                states.is_empty() || state.as_ref().is_some_and(|st_| states.contains(st_))
            })
            .map(|(n, _)| n)
            .collect();
        let mut generated = json!({"fields": fields, "ports": ports});
        if let Some(st_) = &state {
            generated["state"] = json!(st_);
        }
        Ok(json!({"source": "generated", "class": class, "mode": mode, "generated": generated}))
    }

    /// `navigation {branch?, principal?, role?, …}` (DSN-WSP-101, FR-UX-021): the classes
    /// the principal may use on a branch, each with the ports it is permitted — what a
    /// client builds its navigation from. A class is listed when the principal may read
    /// it (the class, or at least one of its objects) or create an object of it; a port
    /// when its permission is granted on the class and its declaration does not keep it
    /// out of generated user interfaces ([`port_hidden`]). Whether a port is available on one
    /// object — its states, its guards and the policies that name the object — is the
    /// answer of the view of that object (`actions`). Abstract classes are not listed.
    /// Nothing is written: the probes are not denials, so they are not in the security log.
    pub fn navigation(&mut self, input: &Value) -> Result<Value, BpaError> {
        let branch = s(input, "branch").unwrap_or("main").to_string();
        let principal = Engine::principal_of(input);
        let set = match &principal {
            Some(_) => self.policy_set_at(&branch, None)?,
            None => None,
        };
        let open = !self.authz.policy_access || self.authz.suspended;
        let ctx = self.access_ctx(input, &branch)?;
        let vae = self.store.authority();
        let classes: Vec<ubos_model::Class> = self
            .registry
            .classes()
            .filter(|c| !c.is_abstract)
            .cloned()
            .collect();
        let mut out = Vec::new();
        for c in classes {
            let resource = Resource::Class {
                name: c.name.clone(),
            };
            let may = |action: &str| -> Result<bool, BpaError> {
                Ok(match (&principal, &set) {
                    (Some(p), Some(set)) => {
                        ubos_authz::authorize(&set.0, &set.1, p, action, &resource, &vae, &ctx)?
                            .allow
                    }
                    (Some(_), None) => open,
                    (None, _) => true,
                })
            };
            let read = may("read")?;
            let create = may("create")? && c.kind.as_deref() != Some("ledger");
            let mut ports = Vec::new();
            for (name, p) in &c.ports {
                if port_hidden(&p.decl) {
                    continue;
                }
                let permission = s(&p.decl, "permission").unwrap_or("none");
                if permission != "none" && !may(permission)? {
                    continue;
                }
                let mut port = json!({"name": name,
                    "label": port_label(&p.decl, name),
                    "kind": p.decl.get("kind").cloned().unwrap_or_else(|| json!("command")),
                    "params": p.decl.get("params").cloned().unwrap_or_else(|| json!([]))});
                if let Some(d) = p.decl.get("description").filter(|d| !d.is_null()) {
                    port["description"] = d.clone();
                }
                ports.push(port);
            }
            // a class none of whose objects the principal may read is not shown, unless
            // an object of it can be created
            let visible = read
                || create
                || (c.kind.as_deref() != Some("ledger") && self.reads_one(input, &branch, &c.name));
            if !visible {
                continue;
            }
            let decl = self.registry.decl(&c.name).ok();
            let text = |k: &str| {
                decl.and_then(|d| d.get(k))
                    .filter(|v| !v.is_null())
                    .cloned()
            };
            let mut item = json!({"class": c.name,
                "label": text("label").unwrap_or_else(|| json!(c.name)),
                "kind": c.kind, "read": read, "create": create, "ports": ports});
            for k in ["description", "namespace"] {
                if let Some(v) = text(k) {
                    item[k] = v;
                }
            }
            out.push(item);
        }
        Ok(json!({"branch": branch, "classes": out}))
    }

    /// Whether the principal of `input` may read at least one object of a class on a
    /// branch: one row of a query as that principal. A refused query is no row.
    fn reads_one(&mut self, input: &Value, branch: &str, class: &str) -> bool {
        let mut q = json!({"branch": branch, "from": class, "only": true, "limit": 1});
        for k in Engine::PRINCIPAL_CONTEXT {
            if let Some(v) = input.get(k) {
                q[k] = v.clone();
            }
        }
        self.query(&q)
            .ok()
            .and_then(|r| r["objects"].as_array().map(|a| !a.is_empty()))
            .unwrap_or(false)
    }

    /// `{branch?, principal?, role?, …}` and a class: whether the class is one the
    /// principal may use on the branch — the rule by which [`Engine::navigation`] lists a
    /// class (PH-4 step 4, DEC-141 item 2; finding X-2): the principal may read it (the
    /// class, or at least one of its objects) or create an object of it. A class that is
    /// not declared, and an abstract one, is not visible. A host answers a request for
    /// the model of a class that is not visible — its list, the form of a new object —
    /// as for a class that does not exist, so that who may use nothing of a class does
    /// not learn its fields. Nothing is written: the probes are not denials.
    pub fn class_visible(&mut self, input: &Value, class: &str) -> Result<bool, BpaError> {
        let branch = s(input, "branch").unwrap_or("main").to_string();
        let Ok(c) = self.registry.class(class).cloned() else {
            return Ok(false);
        };
        if c.is_abstract {
            return Ok(false);
        }
        let Some(principal) = Engine::principal_of(input) else {
            return Ok(true);
        };
        let Some(set) = self.policy_set_at(&branch, None)? else {
            return Ok(!self.authz.policy_access || self.authz.suspended);
        };
        let ctx = self.access_ctx(input, &branch)?;
        let vae = self.store.authority();
        let resource = Resource::Class {
            name: c.name.clone(),
        };
        let ledger = c.kind.as_deref() == Some("ledger");
        for action in ["read", "create"] {
            if (action == "read" || !ledger)
                && ubos_authz::authorize(&set.0, &set.1, &principal, action, &resource, &vae, &ctx)?
                    .allow
            {
                return Ok(true);
            }
        }
        Ok(!ledger && self.reads_one(input, &branch, &c.name))
    }

    /// `related {branch?, objects: [object id | URI], principal?, …}` (DSN-WSP-107): what a
    /// client shows for the objects a view names — the value of a reference, or of a
    /// field that holds an object identifier: `{items: {<as named>: {object_id, class,
    /// label, slug, title, state?}}}` for those that exist on the branch and that the
    /// principal may read. The title is the object's `name`, `title`, `label` or `code`,
    /// else its slug. An object the principal may not read is left out, without a denial
    /// in the security log: a view that names it is not an attempt to read it.
    pub fn related(&mut self, input: &Value) -> Result<Value, BpaError> {
        let branch = s(input, "branch").unwrap_or("main").to_string();
        let principal = Engine::principal_of(input);
        let set = match &principal {
            Some(_) => self.policy_set_at(&branch, None)?,
            None => None,
        };
        let open = !self.authz.policy_access || self.authz.suspended;
        let ctx = self.access_ctx(input, &branch)?;
        let vae = self.store.authority();
        // one principal, action and context for every object named (PH-3 part 7e)
        let mut prepared = match (&principal, &set) {
            (Some(p), Some(set)) => {
                Some(ubos_authz::prepare(&set.0, &set.1, p, "read", &vae, &ctx)?)
            }
            _ => None,
        };
        let mut items = Map::new();
        let names: Vec<String> = list(input.get("objects")).into_iter().collect();
        for name in names {
            let oid = if name.starts_with("ubos://") {
                let mut uri = name.clone();
                if !uri.contains("branch=") {
                    uri.push(if uri.contains('?') { '&' } else { '?' });
                    uri.push_str(&format!("branch={branch}"));
                }
                match self.resolve(&json!(uri)) {
                    Ok(r) => match s(&r, "object_id") {
                        Some(o) => o.to_string(),
                        None => continue,
                    },
                    Err(_) => continue,
                }
            } else {
                name.clone()
            };
            let found = {
                let mut repo = Repo::new(self.store.as_mut(), &self.registry);
                match repo.object_at(&branch, None, &oid) {
                    Ok(Some(o)) => {
                        let v = repo.version(&o.head)?;
                        (v["tombstone"] != json!(true)).then_some((o, v))
                    }
                    _ => None,
                }
            };
            let Some((o, v)) = found else {
                continue;
            };
            let allowed = match (&principal, prepared.as_mut()) {
                (Some(_), Some(prepared)) => {
                    let resource = self.object_resource(&branch, &oid, &o, &v)?;
                    prepared.decide(&resource)?.allow
                }
                (Some(_), None) => open,
                (None, _) => true,
            };
            if !allowed {
                continue;
            }
            let title = ["name", "title", "label", "code"]
                .iter()
                .find_map(|k| v["body"].get(*k).and_then(Value::as_str))
                .filter(|t| !t.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| o.slug.clone());
            let label = self
                .registry
                .decl(&o.class)
                .ok()
                .and_then(|d| s(d, "label"))
                .unwrap_or(&o.class)
                .to_string();
            let mut item = json!({"object_id": oid, "class": o.class, "label": label,
                "slug": o.slug, "title": title});
            if let Some(st) = state_of(&v) {
                item["state"] = json!(st);
            }
            items.insert(name, item);
        }
        Ok(json!({ "items": items }))
    }
}

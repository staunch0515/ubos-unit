//! The checks of `forge check` that find what the kernel would otherwise meet only at run
//! time (FR-DEV-014, FR-DEV-015; DEC-148). Each is decided by the kernel's own parts, so
//! that a source these checks accept the kernel accepts:
//!
//! - expressions are parsed and type-checked by `ubos-expr`, in the static environment
//!   the kernel builds where it evaluates them — a validation over `this` and `old`
//!   (`ubos-dvm`, the commit enforcement), a guard and a `set` effect over `this`, the
//!   parameters of the port and `ctx` (`ubos-flow`), an expression of a logic function
//!   over `this`, `params` and the variables bound so far (`ubos-runtime`);
//! - the members of a class declaration are those of `ubos_model::CLASS_MEMBERS`;
//! - the lifecycle of a class is found the way the kernel resolves its URI, and the
//!   states and transitions of a port are those `ubos-flow` asks for;
//! - the capabilities of a logic asset are compared with those of the manifest by the
//!   comparison of a verification (`ubos_dvm::packages::capabilities_missing`).
//!
//! Every finding is an error and names its place: the file and, in its message, the
//! class, the port, the lifecycle or the function, the step and the expression.
//!
//! A finding is reported only where the failure at run time is certain. Where the kernel
//! decides by something a project does not state — a class extension, the lifecycle of a
//! dependency, a function reached from outside the Buk — the check is left out.

use crate::project::{Finding, Project};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use ubos_dvm::BpaError;
use ubos_dvm::expr::ast::{Node, ROOTS};
use ubos_dvm::expr::{self, Env, Ty};
use ubos_dvm::model::Registry;
use ubos_dvm::runtime::program::STATEMENTS;

/// A validation `rule` that does not parse or type-check, or is never true.
pub const RULE_INVALID: &str = "rule_invalid";
/// A guard of a port or of a transition that does not parse or type-check, or is never true.
pub const GUARD_INVALID: &str = "guard_invalid";
/// A key that names a field the class does not have.
pub const KEY_FIELD_UNKNOWN: &str = "key_field_unknown";
/// A field rule of a lifecycle that names a field the class does not have.
pub const FIELD_RULE_FIELD_UNKNOWN: &str = "field_rule_field_unknown";
/// A `set` effect that sets an unknown field or whose expression does not type-check.
pub const EFFECT_INVALID: &str = "effect_invalid";
/// A class `lifecycle` that names no lifecycle of the Buk.
pub const LIFECYCLE_UNKNOWN: &str = "lifecycle_unknown";
/// Port `states` that name a state the lifecycle of the class does not have.
pub const PORT_STATE_UNKNOWN: &str = "port_state_unknown";
/// A port `transition` the lifecycle of the class does not have.
pub const PORT_TRANSITION_UNKNOWN: &str = "port_transition_unknown";
/// A member of a class declaration the kernel does not know.
pub const CLASS_MEMBER_UNKNOWN: &str = "class_member_unknown";
/// A capability a logic asset lists and the manifest does not grant.
pub const CAPABILITY_NOT_GRANTED: &str = "capability_not_granted";
/// An expression of a logic function that does not parse or type-check.
pub const TYPE_ERROR: &str = "type_error";

fn s<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

fn list<'a>(v: &'a Value, k: &str) -> impl Iterator<Item = &'a Value> {
    v.get(k).and_then(Value::as_array).into_iter().flatten()
}

fn error(file: &str, rule: &str, message: String, stage: &'static str) -> Finding {
    Finding {
        file: file.to_string(),
        line: None,
        rule: rule.to_string(),
        severity: "error",
        message,
        stage,
    }
}

/// What the type checker said, with the position in the expression.
fn describe(e: &BpaError) -> String {
    let d = e.details.as_ref();
    let message = d
        .and_then(|d| s(d, "message"))
        .map(str::to_string)
        .unwrap_or_else(|| {
            if e.message.is_empty() {
                e.code.to_string()
            } else {
                e.message.clone()
            }
        });
    match d.and_then(|d| d.get("position")).and_then(Value::as_u64) {
        Some(p) => format!("{message} (position {p})"),
        None => message,
    }
}

/// Parse and type-check an expression with the kernel's parser and checker.
fn typed(text: &str, env: &mut Env) -> Result<Ty, BpaError> {
    expr::parse(&json!(text)).and_then(|ast| expr::check(&ast, env))
}

/// The static type of the parameters of a port, as `ubos-flow` builds it for a guard.
fn params_type(port: &Value, reg: &Registry) -> Ty {
    Ty::Obj(
        list(port, "params")
            .map(|q| {
                (
                    s(q, "name").unwrap_or_default().to_string(),
                    expr::field_type(q, reg.value_types()),
                )
            })
            .collect(),
    )
}

/// A rule or a guard holds only when it is `true`: an expression of another type never is.
fn never_true(t: &Ty) -> Option<String> {
    (!t.is_dyn() && *t != Ty::Boolean).then(|| {
        format!(
            "the expression is of type {}, and only true passes",
            t.short()
        )
    })
}

/// The number of single-character edits between two short names.
fn distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut prev = row[0];
        row[0] = i;
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let next = (prev + cost).min(row[j] + 1).min(row[j - 1] + 1);
            prev = row[j];
            row[j] = next;
        }
    }
    row[b.len()]
}

/// The known name a misspelt one most likely stands for.
fn nearest<'a>(name: &str, known: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    known
        .map(|k| (distance(name, k), k))
        .filter(|(d, k)| *d <= 2 || k.starts_with(name) || name.starts_with(k))
        .min()
        .map(|(_, k)| k)
}

fn hint<'a>(name: &str, known: impl Iterator<Item = &'a str>) -> String {
    nearest(name, known)
        .map(|k| format!("; did you mean \"{k}\"?"))
        .unwrap_or_default()
}

/// A lifecycle a project ships: the source file and the body.
struct Shipped {
    file: String,
    body: Value,
}

/// What the project ships beside its classes: the `Lifecycle` objects by slug, and
/// whether it ships class extensions (which add fields no declaration states).
struct Objects {
    lifecycles: BTreeMap<String, Shipped>,
    extensions: bool,
}

fn objects(project: &Project) -> Objects {
    let mut out = Objects {
        lifecycles: BTreeMap::new(),
        extensions: false,
    };
    let mut all: Vec<(String, Value)> = Vec::new();
    for folder in ["sheets", "views"] {
        all.extend(crate::pack::folder_objects(project, folder).unwrap_or_default());
    }
    all.extend(
        project
            .seed
            .iter()
            .map(|i| (i.file.clone(), i.value.clone())),
    );
    for (file, o) in all {
        match s(&o, "class") {
            Some("Lifecycle") => {
                if let Some(slug) = s(&o, "slug") {
                    out.lifecycles.insert(
                        slug.to_string(),
                        Shipped {
                            file,
                            body: o.get("body").cloned().unwrap_or(Value::Null),
                        },
                    );
                }
            }
            Some("ClassExtension") => out.extensions = true,
            _ => {}
        }
    }
    out
}

/// The slug a lifecycle URI names, as the kernel resolves it: `ubos://<authority>/
/// Lifecycle/<slug>` with the authority of the VAE or none.
fn lifecycle_slug<'a>(uri: &'a str, vae: &str) -> Option<&'a str> {
    let mut parts = uri.strip_prefix("ubos://")?.split('/');
    let (auth, class, slug) = (parts.next()?, parts.next()?, parts.next()?);
    let here = auth.is_empty() || auth == vae || auth == "acme";
    (parts.next().is_none() && here && class == "Lifecycle" && !slug.is_empty()).then_some(slug)
}

/// True when the Buk states dependencies: a name may then be one of another Buk.
fn has_dependencies(project: &Project) -> bool {
    project
        .manifest
        .buk
        .as_ref()
        .and_then(|b| b.get("dependencies"))
        .and_then(Value::as_array)
        .is_some_and(|d| !d.is_empty())
}

/// The classes of the project that have objects — neither abstract nor a trait — by each
/// class or trait of their linearization: `family[C]` are the classes whose objects are
/// objects of `C`.
fn family(project: &Project, reg: &Registry) -> BTreeMap<String, Vec<String>> {
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for item in &project.classes {
        let d = &item.value;
        let Some(name) = s(d, "name") else {
            continue;
        };
        let Ok(class) = reg.class(name) else {
            continue;
        };
        if class.is_abstract || d.get("trait").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        for anc in &class.linearization {
            out.entry(anc.clone()).or_default().push(name.to_string());
        }
    }
    out
}

/// The checks of the model and of the lifecycles the classes name (FR-DEV-014 items 1 to
/// 4). `registry` holds the declarations that load; a class that does not load has its
/// finding already and is checked for its members only.
pub fn model(project: &Project, registry: Option<&Registry>, out: &mut Vec<Finding>) {
    let shipped = objects(project);
    let deps = has_dependencies(project);
    let family = registry.map(|r| family(project, r)).unwrap_or_default();
    for item in &project.classes {
        let d = &item.value;
        let Some(name) = s(d, "name") else {
            continue;
        };
        // 4. unknown members of the declaration
        for key in d.as_object().into_iter().flat_map(Map::keys) {
            if !ubos_dvm::model::CLASS_MEMBERS.contains(&key.as_str()) {
                out.push(error(
                    &item.file,
                    CLASS_MEMBER_UNKNOWN,
                    format!(
                        "class {name}: unknown member \"{key}\"; the kernel ignores it{}",
                        hint(key, ubos_dvm::model::CLASS_MEMBERS.iter().copied())
                    ),
                    "model",
                ));
            }
        }
        // 2. the lifecycle the declaration names
        if let Some(uri) = s(d, "lifecycle") {
            let found = lifecycle_slug(uri, &project.manifest.vae)
                .is_some_and(|slug| shipped.lifecycles.contains_key(slug));
            if !found && !deps {
                let known: Vec<String> = shipped
                    .lifecycles
                    .keys()
                    .map(|k| format!("ubos://{}/Lifecycle/{k}", project.manifest.vae))
                    .collect();
                out.push(error(
                    &item.file,
                    LIFECYCLE_UNKNOWN,
                    format!(
                        "class {name}: lifecycle \"{uri}\" names no Lifecycle object of sheets/ \
                         or seed/ ({})",
                        if known.is_empty() {
                            "the project ships none".to_string()
                        } else {
                            format!("shipped: {}", known.join(", "))
                        }
                    ),
                    "model",
                ));
            }
        }
        let Some(reg) = registry else {
            continue;
        };
        // a class extension adds fields no declaration states: the fields are not known
        let open = shipped.extensions;
        // 1. the rules, keys and guards of the class meet the objects of the class and of
        // the classes below it: each is checked with the fields of every such class
        let kin: Vec<(&str, Ty)> = family
            .get(name)
            .into_iter()
            .flatten()
            .map(|k| {
                let t = match expr::class_type(reg, k) {
                    Ok(t) if !open => t,
                    _ => Ty::Any,
                };
                (k.as_str(), t)
            })
            .collect();
        let of = |k: &str| {
            if k == name {
                String::new()
            } else {
                format!(" (on an object of the class {k})")
            }
        };
        // validations: over `this` and `old`, without parameters
        for v in list(d, "validations") {
            let (Some(vname), Some(rule)) = (s(v, "name"), s(v, "rule")) else {
                continue;
            };
            for (k, t) in &kin {
                let mut env = Env::new(Some(t.clone()), None, Some(t.clone()), None);
                let why = match typed(rule, &mut env) {
                    Ok(t) => never_true(&t),
                    Err(e) => Some(describe(&e)),
                };
                if let Some(why) = why {
                    out.push(error(
                        &item.file,
                        RULE_INVALID,
                        format!(
                            "class {name}, validation \"{vname}\"{}: rule `{rule}`: {why}",
                            of(k)
                        ),
                        "model",
                    ));
                    break;
                }
            }
        }
        // keys
        for key in list(d, "keys") {
            for f in key.as_array().into_iter().flatten() {
                let Some(f) = f.as_str() else {
                    continue;
                };
                let without = kin.iter().find_map(|(k, _)| {
                    reg.class(k)
                        .ok()
                        .filter(|c| !open && !c.fields.contains_key(f))
                        .map(|c| (*k, c))
                });
                if let Some((k, c)) = without {
                    out.push(error(
                        &item.file,
                        KEY_FIELD_UNKNOWN,
                        format!(
                            "class {name}, key {key}{}: \"{f}\" is not a field of the class{}; \
                             the key is never enforced",
                            of(k),
                            hint(f, c.fields.keys().map(String::as_str))
                        ),
                        "model",
                    ));
                }
            }
        }
        // guards of the ports the class declares: over `this` and the port's parameters
        for port in list(d, "ports") {
            let pname = s(port, "name").unwrap_or("?");
            for (i, g) in list(port, "guards").enumerate() {
                let Some(g) = g.as_str() else {
                    continue;
                };
                for (k, t) in &kin {
                    let mut env =
                        Env::new(Some(t.clone()), Some(params_type(port, reg)), None, None);
                    let why = match typed(g, &mut env) {
                        Ok(t) => never_true(&t),
                        Err(e) => Some(describe(&e)),
                    };
                    if let Some(why) = why {
                        out.push(error(
                            &item.file,
                            GUARD_INVALID,
                            format!(
                                "class {name}, port \"{pname}\", guard {}{}: `{g}`: {why}",
                                i + 1,
                                of(k)
                            ),
                            "model",
                        ));
                        break;
                    }
                }
            }
        }
        // 3. the lifecycle in force (named by the class or inherited) and the ports,
        // guards, effects and field rules that meet objects of this class
        let Ok(class) = reg.class(name) else {
            continue;
        };
        let this_t = match expr::class_type(reg, name) {
            Ok(t) if !open => t,
            _ => Ty::Any,
        };
        let has_field = |f: &str| open || class.fields.contains_key(f);
        let fields = || class.fields.keys().map(String::as_str);
        if class.is_abstract || d.get("trait").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        let lifecycle = match &class.lifecycle {
            None => None,
            Some(uri) => match lifecycle_slug(uri, &project.manifest.vae)
                .and_then(|slug| shipped.lifecycles.get(slug).map(|l| (slug, l)))
            {
                Some(l) => Some(l),
                // reported above, or the lifecycle of a dependency
                None => continue,
            },
        };
        let ports: Vec<&Value> = class.ports.values().map(|p| &p.decl).collect();
        let states: Vec<&str> = lifecycle
            .iter()
            .flat_map(|(_, l)| list(&l.body, "states"))
            .filter_map(Value::as_str)
            .collect();
        let transitions: Vec<&Value> = lifecycle
            .iter()
            .flat_map(|(_, l)| ubos_dvm::flow_engine::transitions(&l.body))
            .collect();
        let tnames = || transitions.iter().filter_map(|t| s(t, "name"));
        for port in &ports {
            let pname = s(port, "name").unwrap_or("?");
            let declared: Vec<&str> = list(port, "states").filter_map(Value::as_str).collect();
            match lifecycle {
                None if !declared.is_empty() => out.push(error(
                    &item.file,
                    PORT_STATE_UNKNOWN,
                    format!(
                        "class {name}, port \"{pname}\": states {declared:?}, but the class has \
                         no lifecycle; the port is never available"
                    ),
                    "model",
                )),
                None => {}
                Some((slug, _)) => {
                    for st in &declared {
                        if !states.contains(st) {
                            out.push(error(
                                &item.file,
                                PORT_STATE_UNKNOWN,
                                format!(
                                    "class {name}, port \"{pname}\": state \"{st}\" is not a \
                                     state of the lifecycle {slug} (states: {}){}",
                                    states.join(", "),
                                    hint(st, states.iter().copied())
                                ),
                                "model",
                            ));
                        }
                    }
                    if let Some(t) = s(port, "transition")
                        && !tnames().any(|n| n == t)
                    {
                        out.push(error(
                            &item.file,
                            PORT_TRANSITION_UNKNOWN,
                            format!(
                                "class {name}, port \"{pname}\": transition \"{t}\" is not a \
                                 transition of the lifecycle {slug} (transitions: {}){}; the \
                                 port is never available",
                                tnames().collect::<Vec<_>>().join(", "),
                                hint(t, tnames())
                            ),
                            "model",
                        ));
                    }
                }
            }
        }
        let Some((slug, lc)) = lifecycle else {
            continue;
        };
        // the parameters a guard or an effect sees are those of the port that makes the
        // transition; without such a port they are not known
        let makers = |pick: &dyn Fn(&Value) -> bool| -> Vec<(Option<&str>, Ty)> {
            let found: Vec<(Option<&str>, Ty)> = ports
                .iter()
                .filter(|p| {
                    s(p, "transition")
                        .and_then(|n| transitions.iter().find(|t| s(t, "name") == Some(n)))
                        .is_some_and(|t| pick(t))
                })
                .map(|p| (s(p, "name"), params_type(p, reg)))
                .collect();
            if found.is_empty() {
                vec![(None, Ty::Any)]
            } else {
                found
            }
        };
        let by = |port: Option<&str>| match port {
            Some(p) => format!(" (class {name}, port \"{p}\")"),
            None => format!(" (class {name})"),
        };
        for t in &transitions {
            let tname = s(t, "name").unwrap_or("?");
            for g in list(t, "guards") {
                let (Some(gname), Some(rule)) = (s(g, "name"), s(g, "rule")) else {
                    continue;
                };
                for (port, params) in makers(&|x| s(x, "name") == Some(tname)) {
                    let mut env = Env::new(Some(this_t.clone()), Some(params), None, None);
                    let why = match typed(rule, &mut env) {
                        Ok(t) => never_true(&t),
                        Err(e) => Some(describe(&e)),
                    };
                    if let Some(why) = why {
                        out.push(error(
                            &lc.file,
                            GUARD_INVALID,
                            format!(
                                "lifecycle {slug}, transition \"{tname}\", guard \"{gname}\"{}: \
                                 rule `{rule}`: {why}",
                                by(port)
                            ),
                            "sheets",
                        ));
                        break;
                    }
                }
            }
        }
        for (state, kinds) in lc
            .body
            .get("effects")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            for (kind, effects) in kinds.as_object().into_iter().flatten() {
                for ef in effects.as_array().into_iter().flatten() {
                    for (f, text) in ef
                        .get("set")
                        .and_then(Value::as_object)
                        .into_iter()
                        .flatten()
                    {
                        let place = format!(
                            "lifecycle {slug}, effect {kind} of state \"{state}\", set {f}"
                        );
                        if !has_field(f) {
                            out.push(error(
                                &lc.file,
                                EFFECT_INVALID,
                                format!(
                                    "{place}{}: \"{f}\" is not a field of the class{}",
                                    by(None),
                                    hint(f, fields())
                                ),
                                "sheets",
                            ));
                            continue;
                        }
                        let Some(text) = text.as_str() else {
                            continue;
                        };
                        // an `entry` effect runs with the port that enters the state, an
                        // `exit` effect with the port that leaves it
                        let entering = kind == "entry";
                        let pick = |t: &Value| {
                            if entering {
                                s(t, "to") == Some(state.as_str())
                            } else {
                                list(t, "from").any(|x| x.as_str() == Some(state.as_str()))
                            }
                        };
                        for (port, params) in makers(&pick) {
                            let mut env = Env::new(Some(this_t.clone()), Some(params), None, None);
                            if let Err(e) = typed(text, &mut env) {
                                out.push(error(
                                    &lc.file,
                                    EFFECT_INVALID,
                                    format!(
                                        "{place}{}: expression `{text}`: {}",
                                        by(port),
                                        describe(&e)
                                    ),
                                    "sheets",
                                ));
                                break;
                            }
                        }
                    }
                }
            }
        }
        for (state, rules) in lc
            .body
            .get("field_rules")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            for (rule, names) in rules.as_object().into_iter().flatten() {
                for f in names.as_array().into_iter().flatten() {
                    let Some(f) = f.as_str() else {
                        continue;
                    };
                    if !has_field(f) {
                        out.push(error(
                            &lc.file,
                            FIELD_RULE_FIELD_UNKNOWN,
                            format!(
                                "lifecycle {slug}, field rule {rule} of state \"{state}\"{}: \
                                 \"{f}\" is not a field of the class{}",
                                by(None),
                                hint(f, fields())
                            ),
                            "sheets",
                        ));
                    }
                }
            }
        }
    }
}

/// FR-DEV-014 item 5: the capabilities every logic asset lists are granted by
/// `capabilities` of `[buk]`; `forge verify` refuses the archive otherwise.
pub fn capabilities(project: &Project, out: &mut Vec<Finding>) {
    let Some(buk) = &project.manifest.buk else {
        return;
    };
    let asked: BTreeSet<&str> = list(buk, "capabilities")
        .filter_map(Value::as_str)
        .collect();
    for item in &project.logic {
        let missing = ubos_dvm::packages::capabilities_missing(&asked, &item.value);
        if !missing.is_empty() {
            out.push(error(
                &item.file,
                CAPABILITY_NOT_GRANTED,
                format!(
                    "asset {}: the asset lists the capabilities {:?}, which capabilities of \
                     [buk] in forge.toml ({:?}) does not grant; a verification of the Buk fails",
                    s(&item.value, "name").unwrap_or("?"),
                    missing.iter().collect::<Vec<_>>(),
                    asked.iter().collect::<Vec<_>>()
                ),
                "package",
            ));
        }
    }
}

/// The static environment an expression of a function is checked in: the type of `this`
/// and the names of `params`, or `None` where they are not known.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Context {
    /// The class whose object the function runs on.
    class: Option<String>,
    /// The members of `params`.
    params: Option<BTreeSet<String>>,
}

/// The names a block binds, in any statement.
fn bound(stmts: Option<&Value>, out: &mut BTreeSet<String>) {
    for st in stmts.and_then(Value::as_array).into_iter().flatten() {
        for k in ["let", "as", "each"] {
            if let Some(n) = s(st, k) {
                out.insert(n.to_string());
            }
        }
        for k in ["then", "else", "body", "try", "catch"] {
            bound(st.get(k), out);
        }
    }
}

/// The functions a block calls with `call`.
fn callees(stmts: Option<&Value>, out: &mut BTreeSet<String>) {
    for st in stmts.and_then(Value::as_array).into_iter().flatten() {
        if let Some(n) = s(st, "call") {
            out.insert(n.to_string());
        }
        for k in ["then", "else", "body", "try", "catch"] {
            callees(st.get(k), out);
        }
    }
}

/// The variables of the lambdas of an expression.
fn lambda_vars(n: &Node, out: &mut BTreeSet<String>) {
    match n {
        Node::Lit(..) | Node::Path(..) => {}
        Node::List(_, items) | Node::Call(_, _, items) => {
            items.iter().for_each(|x| lambda_vars(x, out));
        }
        Node::Map(_, members) => members.iter().for_each(|(_, x)| lambda_vars(x, out)),
        Node::Member(_, a, _, _)
        | Node::Neg(_, a)
        | Node::IsNull(_, a, _)
        | Node::Matches(_, a, _)
        | Node::Not(_, a) => lambda_vars(a, out),
        Node::Index(_, a, b)
        | Node::Arith(_, _, a, b)
        | Node::Cmp(_, _, a, b)
        | Node::In(_, a, b)
        | Node::And(_, a, b)
        | Node::Or(_, a, b) => {
            lambda_vars(a, out);
            lambda_vars(b, out);
        }
        Node::Cond(_, a, b, c) => {
            lambda_vars(a, out);
            lambda_vars(b, out);
            lambda_vars(c, out);
        }
        Node::Lambda(_, _, a, var, b) => {
            out.insert(var.clone());
            lambda_vars(a, out);
            lambda_vars(b, out);
        }
    }
}

/// The walk of one function: where it is and what its expressions may see.
struct Walk<'a> {
    file: &'a str,
    asset: &'a str,
    fname: &'a str,
    /// `(this, params)` of every way the function is reached.
    contexts: Vec<(Ty, Ty)>,
    /// Every name the function binds and its parameters: the variables of the
    /// verification gate (STD-CTX-024).
    gate: BTreeSet<String>,
    out: &'a mut Vec<Finding>,
}

impl Walk<'_> {
    /// Check an expression as the interpreter checks it before it evaluates it: `may`
    /// are the variables that can be bound when the statement runs, `must` those that
    /// are. Reported when it fails however the function is reached.
    fn run_time(
        &self,
        text: &str,
        may: &BTreeSet<String>,
        must: &BTreeSet<String>,
    ) -> Option<String> {
        let ast = match expr::parse(&json!(text)) {
            Ok(a) => a,
            Err(e) => return Some(describe(&e)),
        };
        // a lambda variable hides a variable only when that variable is bound: one that
        // is bound on some paths only is left out, so that the check is certain
        let mut lambdas = BTreeSet::new();
        lambda_vars(&ast, &mut lambdas);
        let mut first = None;
        for (this, params) in &self.contexts {
            let mut env = Env::new(Some(this.clone()), Some(params.clone()), None, None);
            for v in may {
                if !lambdas.contains(v) || must.contains(v) {
                    env.vars.insert(v.clone(), Ty::Any);
                }
            }
            match expr::check(&ast, &mut env) {
                Ok(_) => return None,
                Err(e) => {
                    first.get_or_insert_with(|| describe(&e));
                }
            }
        }
        first
    }

    /// Check an expression as the verification gate checks it (`analyse`): `this` and
    /// `params` are dynamic and every name of the function is a variable.
    fn gate(&self, text: &str) -> Option<String> {
        let mut env = Env::new(Some(Ty::Any), Some(Ty::Any), None, None);
        for v in &self.gate {
            env.vars.insert(v.clone(), Ty::Any);
        }
        typed(text, &mut env).err().map(|e| {
            format!(
                "{}; the verification gate refuses the asset: it takes every name the \
                 function binds, its parameters included, as a variable",
                describe(&e)
            )
        })
    }

    fn expression(
        &mut self,
        v: Option<&Value>,
        place: &str,
        gated: bool,
        may: &BTreeSet<String>,
        must: &BTreeSet<String>,
    ) {
        let Some(text) = v.and_then(Value::as_str) else {
            return;
        };
        let why = self
            .run_time(text, may, must)
            .or_else(|| if gated { self.gate(text) } else { None });
        if let Some(why) = why {
            self.out.push(error(
                self.file,
                TYPE_ERROR,
                format!(
                    "asset {}, function \"{}\", {place}: expression `{text}`: {why}",
                    self.asset, self.fname
                ),
                "scripts",
            ));
        }
    }

    /// The expressions of a template: every text in it, at any depth.
    fn template(
        &mut self,
        v: Option<&Value>,
        place: &str,
        may: &BTreeSet<String>,
        must: &BTreeSet<String>,
    ) {
        match v {
            Some(Value::Object(m)) => {
                for (k, x) in m {
                    self.template(Some(x), &format!("{place}.{k}"), may, must);
                }
            }
            Some(Value::Array(a)) => {
                for (i, x) in a.iter().enumerate() {
                    self.template(Some(x), &format!("{place}[{i}]"), may, must);
                }
            }
            Some(Value::String(_)) => self.expression(v, place, false, may, must),
            _ => {}
        }
    }

    /// The statements of a block in the order the interpreter runs them
    /// (`ubos_runtime::program`); `path` is the step of the enclosing statement.
    fn block(
        &mut self,
        stmts: Option<&Value>,
        path: &str,
        may: &mut BTreeSet<String>,
        must: &mut BTreeSet<String>,
    ) {
        for (i, st) in stmts
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .enumerate()
        {
            let kinds: Vec<&str> = STATEMENTS
                .iter()
                .copied()
                .filter(|k| st.is_object() && st.get(k).is_some())
                .collect();
            let [kind] = kinds[..] else {
                // `forbidden_construct` of the analyser
                continue;
            };
            let step = format!("{path}{}", i + 1);
            let named = |what: &str| format!("step {step} ({what})");
            let inner = |branch: &str| format!("{step}.{branch}.");
            let bind =
                |name: Option<&str>, may: &mut BTreeSet<String>, must: &mut BTreeSet<String>| {
                    if let Some(n) = name.filter(|n| !ROOTS.contains(n)) {
                        may.insert(n.to_string());
                        must.insert(n.to_string());
                    }
                };
            match kind {
                "let" => {
                    let name = s(st, "let").unwrap_or("?");
                    self.expression(
                        st.get("value"),
                        &named(&format!("let {name}")),
                        true,
                        may,
                        must,
                    );
                    bind(s(st, "let"), may, must);
                }
                "do" | "call" => {
                    let name = s(st, kind).unwrap_or("?");
                    let place = format!("{}, args", named(&format!("{kind} {name}")));
                    self.template(st.get("args"), &place, may, must);
                    bind(s(st, "as"), may, must);
                }
                "if" => {
                    self.expression(st.get("if"), &named("if"), true, may, must);
                    let (mut a, mut b) = (must.clone(), must.clone());
                    self.block(st.get("then"), &inner("then"), may, &mut a);
                    self.block(st.get("else"), &inner("else"), may, &mut b);
                    must.extend(a.intersection(&b).cloned());
                }
                "each" => {
                    let var = s(st, "each").unwrap_or("?");
                    self.expression(
                        st.get("in"),
                        &named(&format!("each {var}, in")),
                        true,
                        may,
                        must,
                    );
                    // a later round of the loop sees what an earlier one bound
                    bound(st.get("body"), may);
                    may.insert(var.to_string());
                    let mut m = must.clone();
                    m.insert(var.to_string());
                    self.block(st.get("body"), &inner("body"), may, &mut m);
                }
                "repeat" => {
                    self.expression(st.get("repeat"), &named("repeat"), true, may, must);
                    bound(st.get("body"), may);
                    let mut m = must.clone();
                    self.block(st.get("body"), &inner("body"), may, &mut m);
                }
                "try" => {
                    let mut m = must.clone();
                    self.block(st.get("try"), &inner("try"), may, &mut m);
                    let mut m = must.clone();
                    bind(s(st, "as"), may, &mut m);
                    self.block(st.get("catch"), &inner("catch"), may, &mut m);
                }
                "return" => self.expression(st.get("return"), &named("return"), true, may, must),
                _ => {
                    let code = s(st, "fail").unwrap_or("?");
                    if st.get("details").is_some_and(Value::is_object) {
                        let place = format!("{}, details", named(&format!("fail {code}")));
                        self.template(st.get("details"), &place, may, must);
                    }
                }
            }
        }
    }
}

/// FR-DEV-014 item 1 for logic and FR-DEV-015: every expression of every function of the
/// host-tier assets — the `value` of a `let`, an `if`, the `in` of an `each`, a `repeat`,
/// a `return`, and every text in the `args` of a `do` or `call` and in the `details` of a
/// `fail` — is checked as the interpreter checks it when the statement runs. `this` has
/// the fields of the class whose port names the function, `params` the parameters of the
/// function and of that port. Returns the `(file, function)` pairs with a finding.
pub fn logic(
    project: &Project,
    registry: Option<&Registry>,
    out: &mut Vec<Finding>,
) -> BTreeSet<(String, String)> {
    let shipped = objects(project);
    // `<asset>#<function>` -> the classes and ports that name it
    let mut bindings: BTreeMap<(String, String), Vec<(String, Value)>> = BTreeMap::new();
    for item in &project.classes {
        let Some(class) = s(&item.value, "name") else {
            continue;
        };
        for port in list(&item.value, "ports") {
            if let Some((asset, function)) = s(port, "impl").and_then(|i| i.split_once('#')) {
                bindings
                    .entry((asset.to_string(), function.to_string()))
                    .or_default()
                    .push((class.to_string(), port.clone()));
            }
        }
    }
    // the functions an effect of a lifecycle runs: with the parameters of whatever port
    // makes the transition
    let mut effects: BTreeSet<(String, String)> = BTreeSet::new();
    for l in shipped.lifecycles.values() {
        for kinds in l
            .body
            .get("effects")
            .and_then(Value::as_object)
            .into_iter()
            .flat_map(Map::values)
        {
            for ef in kinds
                .as_object()
                .into_iter()
                .flat_map(Map::values)
                .flat_map(|e| e.as_array().into_iter().flatten())
            {
                if let Some((a, f)) = s(ef, "logic").and_then(|l| l.split_once('#')) {
                    effects.insert((a.to_string(), f.to_string()));
                }
            }
        }
    }
    let class_type = |class: &Option<String>| -> Ty {
        match (class, registry) {
            (Some(c), Some(reg)) if !shipped.extensions => {
                expr::class_type(reg, c).unwrap_or(Ty::Any)
            }
            _ => Ty::Any,
        }
    };
    let family = registry.map(|r| family(project, r)).unwrap_or_default();
    let mut reported = BTreeSet::new();
    for item in &project.logic {
        let body = &item.value;
        if s(body, "tier") != Some("host") {
            continue;
        }
        let asset = s(body, "name").unwrap_or("?");
        let Some(funcs) = body["source"]["functions"].as_object() else {
            continue;
        };
        let exported = |f: &str| {
            list(body, "exports").any(|e| e.as_str() == Some(f) || s(e, "name") == Some(f))
        };
        let names = |fun: &Value| -> BTreeSet<String> {
            list(fun, "params")
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        };
        // how each function is reached from outside: by a port (the class is known, and
        // the caller may send the parameters of the port), or in a way the project does
        // not state (an exported function no port names, an effect)
        let mut direct: BTreeMap<&str, BTreeSet<Context>> = BTreeMap::new();
        for (fname, fun) in funcs {
            let mut cs = BTreeSet::new();
            let key = (asset.to_string(), fname.clone());
            let ports = bindings.get(&key).map(Vec::as_slice).unwrap_or_default();
            for (class, port) in ports {
                let mut params = names(fun);
                params.extend(
                    list(port, "params")
                        .filter_map(|q| s(q, "name"))
                        .map(str::to_string),
                );
                // the port is one of every class below the class that declares it; where
                // the project has no such class with objects, `this` is not known
                let kin = family.get(class).map(Vec::as_slice).unwrap_or_default();
                for k in kin {
                    cs.insert(Context {
                        class: Some(k.clone()),
                        params: Some(params.clone()),
                    });
                }
                if kin.is_empty() {
                    cs.insert(Context {
                        class: None,
                        params: Some(params),
                    });
                }
            }
            if (exported(fname) && ports.is_empty()) || effects.contains(&key) {
                cs.insert(Context {
                    class: None,
                    params: None,
                });
            }
            direct.insert(fname.as_str(), cs);
        }
        // a function called with `call` runs on the object of its caller, with exactly
        // its own parameters
        let mut calls: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
        for (fname, fun) in funcs {
            let mut c = BTreeSet::new();
            callees(fun.get("body"), &mut c);
            calls.insert(fname.as_str(), c);
        }
        let mut classes: BTreeMap<&str, BTreeSet<Option<String>>> = direct
            .iter()
            .map(|(f, cs)| (*f, cs.iter().map(|c| c.class.clone()).collect()))
            .collect();
        let mut inherited: BTreeMap<&str, BTreeSet<Option<String>>> = BTreeMap::new();
        loop {
            let mut changed = false;
            for (f, cs) in &calls {
                let from = classes.get(f).cloned().unwrap_or_default();
                for callee in cs {
                    let Some((callee, _)) = funcs.get_key_value(callee) else {
                        continue;
                    };
                    for c in &from {
                        changed |= inherited
                            .entry(callee.as_str())
                            .or_default()
                            .insert(c.clone());
                        changed |= classes
                            .entry(callee.as_str())
                            .or_default()
                            .insert(c.clone());
                    }
                }
            }
            if !changed {
                break;
            }
        }
        for (fname, fun) in funcs {
            let own = names(fun);
            let mut contexts = direct.get(fname.as_str()).cloned().unwrap_or_default();
            for class in inherited.get(fname.as_str()).into_iter().flatten() {
                contexts.insert(Context {
                    class: class.clone(),
                    params: Some(own.clone()),
                });
            }
            if contexts.is_empty() {
                // a function nothing reaches: its parameters are its own
                contexts.insert(Context {
                    class: None,
                    params: Some(own.clone()),
                });
            }
            let contexts: Vec<(Ty, Ty)> = contexts
                .iter()
                .map(|c| {
                    let params = match &c.params {
                        Some(names) => {
                            Ty::Obj(names.iter().map(|n| (n.clone(), Ty::Any)).collect())
                        }
                        None => Ty::Any,
                    };
                    (class_type(&c.class), params)
                })
                .collect();
            let mut gate = own;
            bound(fun.get("body"), &mut gate);
            gate.insert("self_id".to_string());
            let before = out.len();
            let mut walk = Walk {
                file: &item.file,
                asset,
                fname,
                contexts,
                gate,
                out,
            };
            let mut may: BTreeSet<String> = ["self_id".to_string()].into();
            let mut must = BTreeSet::new();
            walk.block(fun.get("body"), "", &mut may, &mut must);
            if out.len() > before {
                reported.insert((item.file.clone(), fname.clone()));
            }
        }
    }
    reported
}

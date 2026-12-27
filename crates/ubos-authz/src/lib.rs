//! Policy authorization of PH-1 step 13b (DEC-073; DSN-DVM-801…807, 820): the Cedar
//! policy engine (`cedar-policy`, DEC-021, DEC-065) as the only component that decides
//! access, the entity model generated from the business model (DSN-DVM-802), the compiled
//! policy set of the `Policy` objects of a branch (DSN-DVM-803) and the decision of a
//! request. The engine is pure: the policy objects, the versions of the resources, the
//! enforcement points and the decision log are the kernel's (`ubos-dvm`).
//!
//! Entity model (namespace `UBOS`): `User` (the principal, in its `Role`s), `VAE`, `Branch`
//! (kind), `Class` (name) and one entity type per business class under `UBOS::Model`,
//! whose attributes are the policy-visible fields (classification `public` or `internal`,
//! scalar types and, since PH-3 part 5c, lists of texts as sets) with `class`, `slug`, `branch` and the lifecycle `state`. Actions are the
//! authorization actions of the instruction catalogue (STD-ISA-005), the port
//! permissions declared in the model, and `query`, `merge`, `approve` and `export`. The
//! context carries `principal_kind`, `channel`, `vae`, `branch_kind` and, when given,
//! `role` and `auth_level` (the decision context of STD-LGS-031).
//!
//! PH-3 step 3 (DEC-119 item 4): the named permissions of the kernel's operations
//! ([`PERMISSIONS`]: branches, change sets, packages, workflows, the ledger) are actions
//! too, decided on the branch they act on, so that a policy set grants them; the context
//! carries `principal`, the DID of the principal (a policy compares it with a field of the
//! resource), and for an instruction that logic runs the origin keys of STD-LGS-020 —
//! `origin` (`port` or `logic`; `commit` for a change given in a commit without logic),
//! `origin_port` (`Class.port`) and `origin_asset` (the name of the logic asset) — so that
//! a policy permits the reads and writes of a class through its ports only (finding DM-7).
//!
//! PH-4 step 4 (DEC-141 item 1, finding X-1): the decision of `workflow.start` names the
//! workflow. The resource stays the branch (STD-ISA-005); the context carries `workflow`,
//! the slug of the definition, and `workflow_package`, the package that supplied the
//! definition when one did, so that a policy permits the start of one workflow and not of
//! every workflow of the branch. The kernel limits the grant a package ships to the
//! workflows of that package (`ubos-dvm`, `Engine::start_permitted`).
//!
//! PH-3 part 7e (DEC-127 item 3): the decisions of one request share what does not depend
//! on the resource ([`prepare`], [`Prepared`]); and a compiled policy set says whether the
//! decision of an action is the same for every object of a class on a branch
//! ([`Compiled::uniform`]), so that the rows of a query page are decided once where no
//! applicable policy looks at the row ([`Prepared::decide_row`]) — the option DEC-074
//! item 1 left open, without the crate's experimental partial evaluation.
//!
//! PH-4 part 2d (DEC-138 item 4): the bounded push-down of a row policy into a query. A
//! compiled policy set also says which attributes of the row its policies read
//! ([`Compiled::reads`]); where a query fixes every one of them by an equality of its
//! `where`, the rows the query can return are decided once, before any of them is
//! fetched, on a row that carries the fixed values ([`Prepared::decide_fixed`]).

use cedar_policy::{
    Authorizer, Context, Decision as CedarDecision, Entities, Entity, EntityId, EntityTypeName,
    EntityUid, Policy, PolicyId, PolicySet, Request, RestrictedExpression, Schema, ValidationMode,
    Validator,
};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::str::FromStr;
use ubos_model::Registry;
use ubos_model::types::{BpaError, content_id};

/// The authorization actions of the instruction catalogue and the host API.
pub const ACTIONS: &[&str] = &[
    "create",
    "update",
    "end",
    "append",
    "correct",
    "read",
    "read_history",
    "reflect",
    "explain",
    "execute",
    "evaluate",
    "emit",
    "notify",
    "invoke",
    "ask",
    "permission",
    "query",
    "merge",
    "approve",
    "export",
];

/// The named permissions of the kernel's operations (STD-PROTO-014, STD-PKG-022): what a
/// session needs beyond the authorization actions. Each is an action of the entity model,
/// decided on the branch the operation acts on (PH-3 step 3, findings PK-12 and DM-7).
pub const PERMISSIONS: &[&str] = &[
    "commit.raw",
    "branch.create",
    "branch.merge",
    "changeset.approve",
    "revert",
    "buk.install",
    "buk.upgrade",
    "buk.remove",
    "change.approve",
    "delegation.give",
    "workflow.start",
    "event.deliver",
    "task.complete",
    "rule.test",
    "period.close",
    "ledger.match",
    "restate",
    "ledger.ingest",
    "projection.rebuild",
    // the work routes of a host (tasks, queues, delegations)
    "task.create",
    "task.work",
    "task.reassign",
    "task.read",
    "queue.define",
    "delegation.read",
    "delegation.write",
    "delegation.admin",
];

/// The context keys of a decision: `(key, required)`.
const CONTEXT: &[(&str, bool)] = &[
    ("principal", true),
    ("principal_kind", true),
    ("channel", true),
    ("vae", true),
    ("branch_kind", true),
    ("role", false),
    ("auth_level", false),
    ("origin", false),
    ("origin_port", false),
    ("origin_asset", false),
    // the workflow a `workflow.start` is asked for: the slug of its definition and the
    // package that supplied it, if one did (PH-4 step 4, DEC-141 item 1)
    ("workflow", false),
    ("workflow_package", false),
];

/// Classification levels whose fields policies may read (STD-FND-027; DSN-DVM-802).
const VISIBLE: &[&str] = &["public", "internal"];

fn s<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

fn invalid(m: impl Into<String>) -> BpaError {
    BpaError::new("MODEL.INVALID_VALUE", m)
}

/// The Cedar type of a field type, or `None` for types policies do not see.
fn cedar_type(t: &str) -> Option<&'static str> {
    Some(match t {
        "integer" => "Long",
        "boolean" => "Bool",
        "text" | "enum" | "reference" | "date" | "instant" | "time" | "decimal" => "String",
        "money" => "{ amount: String, currency: String }",
        TEXT_LIST => "Set<String>",
        _ => return None,
    })
}

/// The type name under which a list of texts is policy-visible (PH-3 part 5c, DEC-123):
/// a `list` field whose items are of the type `text`, `enum`, `reference` or `date` is the
/// Cedar set of its items, so that a policy asks whether the list names the principal
/// (`resource.readers.contains(context.principal)`).
const TEXT_LIST: &str = "list<text>";

/// The policy-visible type of a field declaration: its type, or [`TEXT_LIST`] for a list
/// of texts.
fn visible_type(f: &Value) -> Option<&str> {
    let t = s(f, "type")?;
    if t != "list" {
        return Some(t);
    }
    let item = f.get("constraints").and_then(|c| c.get("item_type"))?;
    let item = item.as_str().or_else(|| s(item, "type"))?;
    matches!(item, "text" | "enum" | "reference" | "date").then_some(TEXT_LIST)
}

/// The entity model of a registry: the Cedar schema, its hash and the policy-visible
/// fields of every class (DSN-DVM-802).
#[derive(Debug, Clone)]
pub struct Model {
    /// The compiled schema.
    pub schema: Schema,
    /// Content identifier of the schema text.
    pub hash: String,
    /// The schema in the Cedar schema language (for policy authors).
    pub text: String,
    /// Policy-visible fields by class: `(field, field type)`.
    pub visible: BTreeMap<String, Vec<(String, String)>>,
    /// Every action of the schema.
    pub actions: BTreeSet<String>,
}

/// The policy-visible fields of a class: scalar fields whose effective classification is
/// `public` or `internal`.
fn visible_fields(reg: &Registry, class: &str) -> Vec<(String, String)> {
    let Ok(c) = reg.class(class) else {
        return Vec::new();
    };
    let default = reg
        .decl(class)
        .ok()
        .and_then(|d| s(d, "classification_default"))
        .unwrap_or("internal")
        .to_string();
    let mut out = Vec::new();
    for (name, f) in &c.fields {
        let level = s(f, "classification").unwrap_or(&default);
        if !VISIBLE.contains(&level) {
            continue;
        }
        let Some(t) = visible_type(f) else {
            continue;
        };
        if cedar_type(t).is_none() {
            continue;
        }
        // member names of extensions carry a namespace dot; Cedar attributes are plain
        if name.contains('.') {
            continue;
        }
        out.push((name.clone(), t.to_string()));
    }
    out
}

/// Generate the entity model of a registry (DSN-DVM-802).
pub fn model_of(reg: &Registry) -> Result<Model, BpaError> {
    let mut actions: BTreeSet<String> = ACTIONS
        .iter()
        .chain(PERMISSIONS)
        .map(|a| (*a).to_string())
        .collect();
    let mut classes: Vec<String> = Vec::new();
    let mut visible: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    for c in reg.classes() {
        if c.is_abstract {
            continue;
        }
        classes.push(c.name.clone());
        visible.insert(c.name.clone(), visible_fields(reg, &c.name));
        for p in c.ports.values() {
            if let Some(perm) = s(&p.decl, "permission").filter(|p| *p != "none") {
                actions.insert(perm.to_string());
            }
        }
    }
    let mut text = String::new();
    text.push_str("namespace UBOS {\n");
    text.push_str("  entity Role;\n");
    text.push_str("  entity User in [Role] { kind: String, auth_level?: String };\n");
    text.push_str("  entity VAE;\n");
    text.push_str("  entity Branch in [VAE] { name: String, kind: String };\n");
    text.push_str("  entity Class in [VAE] { name: String };\n");
    let keys: Vec<String> = CONTEXT
        .iter()
        .map(|(k, required)| format!("{k}{}: String", if *required { "" } else { "?" }))
        .collect();
    text.push_str(&format!("  type Ctx = {{ {} }};\n", keys.join(", ")));
    let mut resources: Vec<String> = vec!["VAE".into(), "Branch".into(), "Class".into()];
    resources.extend(classes.iter().map(|c| format!("UBOS::Model::{c}")));
    let acts: Vec<String> = actions.iter().map(|a| format!("\"{a}\"")).collect();
    text.push_str(&format!(
        "  action {} appliesTo {{ principal: [User], resource: [{}], context: Ctx }};\n",
        acts.join(", "),
        resources.join(", ")
    ));
    text.push_str("}\n");
    text.push_str("namespace UBOS::Model {\n");
    for c in &classes {
        let mut attrs = vec![
            "class: String".to_string(),
            "slug: String".to_string(),
            "branch: String".to_string(),
            "state?: String".to_string(),
        ];
        for (f, t) in &visible[c] {
            if matches!(f.as_str(), "class" | "slug" | "branch" | "state") {
                continue;
            }
            attrs.push(format!("{f}?: {}", cedar_type(t).expect("visible type")));
        }
        text.push_str(&format!(
            "  entity {c} in [UBOS::Class, UBOS::Branch] {{ {} }};\n",
            attrs.join(", ")
        ));
    }
    text.push_str("}\n");
    let (schema, _warnings) =
        Schema::from_cedarschema_str(&text).map_err(|e| invalid(format!("entity schema: {e}")))?;
    let hash = content_id("ubos.chunk.v1", &json!(text))?;
    Ok(Model {
        schema,
        hash,
        text,
        visible,
        actions,
    })
}

/// A compiled policy set (DSN-DVM-803): the policies of the `Policy` objects of a branch,
/// validated against the entity schema.
#[derive(Debug, Clone)]
pub struct Compiled {
    /// The policies.
    pub set: PolicySet,
    /// Content identifier of the sources (with the schema hash).
    pub hash: String,
    /// Policy identifiers (the names of the policy objects).
    pub ids: Vec<String>,
    /// The scope and the reach of every policy, for [`Compiled::uniform`].
    shapes: Vec<Shape>,
}

/// Parse one policy source under its name and validate it against the model
/// (`MODEL.INVALID_VALUE` with the reason).
pub fn check_policy(model: &Model, name: &str, source: &str) -> Result<Policy, BpaError> {
    let p = Policy::parse(Some(PolicyId::new(name)), source)
        .map_err(|e| invalid(format!("policy {name}: {e}")))?;
    let mut set = PolicySet::new();
    set.add(p.clone())
        .map_err(|e| invalid(format!("policy {name}: {e}")))?;
    let v = Validator::new(model.schema.clone());
    let r = v.validate(&set, ValidationMode::default());
    if !r.validation_passed() {
        let msgs: Vec<String> = r.validation_errors().map(|e| e.to_string()).collect();
        let mut e = BpaError::with_details(
            "MODEL.INVALID_VALUE",
            json!({"policy": name, "errors": msgs}),
        );
        e.message = format!("policy {name}: {}", msgs.join("; "));
        return Err(e);
    }
    Ok(p)
}

/// Compile the policies `(name, source)` of a branch into one validated set.
pub fn compile(model: &Model, policies: &[(String, String)]) -> Result<Compiled, BpaError> {
    let mut set = PolicySet::new();
    let mut ids = Vec::new();
    let mut shapes = Vec::new();
    for (name, source) in policies {
        let p = check_policy(model, name, source)?;
        shapes.push(shape_of(&p));
        set.add(p)
            .map_err(|e| invalid(format!("policy {name}: {e}")))?;
        ids.push(name.clone());
    }
    let hash = content_id(
        "ubos.chunk.v1",
        &json!({"schema": model.hash, "policies": policies}),
    )?;
    Ok(Compiled {
        set,
        hash,
        ids,
        shapes,
    })
}

/// The principal of a request: the DID, its kind, the roles it is in and the
/// authentication level of the session.
#[derive(Debug, Clone, Default)]
pub struct Principal {
    /// DID.
    pub id: String,
    /// `human`, `service`, `agent` (STD-CTX-001 `principal_kind`).
    pub kind: String,
    /// Roles (the `role` of the decision context and the roles the host asserts).
    pub roles: Vec<String>,
    /// Authentication level, if known.
    pub auth_level: Option<String>,
}

/// The resource of a request.
#[derive(Debug, Clone)]
pub enum Resource {
    /// The VAE itself.
    Vae,
    /// A branch.
    Branch {
        /// Branch name.
        name: String,
        /// Branch kind.
        kind: String,
    },
    /// A class (creates and appends, reflection).
    Class {
        /// Class name.
        name: String,
    },
    /// An object with its policy-visible fields.
    Object {
        /// Object identifier.
        oid: String,
        /// Class name.
        class: String,
        /// Linearization of the class (the `Class` entities the object is in).
        lineage: Vec<String>,
        /// Branch the object is read on.
        branch: String,
        /// Branch kind.
        branch_kind: String,
        /// Slug.
        slug: String,
        /// Lifecycle state, if any.
        state: Option<String>,
        /// The body (only the policy-visible fields are passed to the engine).
        body: Map<String, Value>,
    },
}

/// A decision with its diagnostics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decision {
    /// Allowed.
    pub allow: bool,
    /// The policies that determined it.
    pub policies: Vec<String>,
    /// Evaluation errors (a policy that errored counts as not satisfied).
    pub errors: Vec<String>,
}

/// What the row-independence analysis of a query page needs of one policy (PH-3 part 7e,
/// DEC-127 item 3; DSN-DVM-820): its scope on the action and the resource, and whether
/// its conditions can see the row.
#[derive(Debug, Clone)]
struct Shape {
    /// The actions the scope names (`None`: any action, or a scope the analysis does not
    /// know, which is taken as any).
    actions: Option<Vec<String>>,
    /// `resource is T` of the scope: the entity type.
    is_type: Option<String>,
    /// `resource == E` (`true`) or `resource in E` (`false`) of the scope: `(type, id)`.
    entity: Option<(bool, String, String)>,
    /// The conditions name `resource`, or an entity of a business class by a literal —
    /// the only two ways an expression reaches the entity of a row. Also set for a policy
    /// the analysis cannot read: such a policy is taken to see the row.
    sees_row: bool,
    /// The attributes of the row the conditions read (PH-4 part 2d, DEC-138 item 4), when
    /// reading attributes is all they do with the row: every `resource` of the conditions
    /// is the left side of `resource.a` or `resource has a` (the attribute is listed) or
    /// of `resource is T` without `in` (the type of a row is that of its class), and no
    /// entity of a business class is named by a literal. `None` when the conditions reach
    /// the row in another way, or the analysis cannot read them.
    reads: Option<BTreeSet<String>>,
}

/// The namespace of the entity types of the business classes.
const MODEL_NS: &str = "UBOS::Model::";

/// Whether an expression of a policy in its JSON form can reach the entity of a row: it
/// names the variable `resource`, or an entity of a business class by a literal (the
/// entity store of a decision holds the row, so such a literal may be the row).
fn sees_row(e: &Value) -> bool {
    match e {
        Value::Object(m) => m.iter().any(|(k, v)| {
            (k == "Var" && v.as_str() == Some("resource"))
                || (k == "__entity" && s(v, "type").is_none_or(|t| t.starts_with(MODEL_NS)))
                || sees_row(v)
        }),
        Value::Array(a) => a.iter().any(sees_row),
        _ => false,
    }
}

/// Collect into `out` the attributes of the row an expression of a policy in its JSON
/// form reads; `false` when the expression reaches the row otherwise than by reading its
/// attributes (see [`Shape::reads`]).
fn reads(e: &Value, out: &mut BTreeSet<String>) -> bool {
    let is_resource = |v: &Value| {
        v.as_object().is_some_and(|m| {
            m.len() == 1 && m.get("Var").and_then(Value::as_str) == Some("resource")
        })
    };
    match e {
        Value::Object(m) => m.iter().all(|(k, v)| {
            if k == "Var" && v.as_str() == Some("resource") {
                return false;
            }
            if k == "__entity" && s(v, "type").is_none_or(|t| t.starts_with(MODEL_NS)) {
                return false;
            }
            if m.len() == 1
                && let Some(args) = v.as_object()
                && args.get("left").is_some_and(is_resource)
            {
                match k.as_str() {
                    "." | "has" if args.len() == 2 => {
                        if let Some(a) = s(v, "attr") {
                            out.insert(a.to_string());
                            return true;
                        }
                    }
                    "is" if args.len() == 2 && s(v, "entity_type").is_some() => return true,
                    _ => {}
                }
            }
            reads(v, out)
        }),
        Value::Array(a) => a.iter().all(|v| reads(v, out)),
        _ => true,
    }
}

/// The shape of a policy; a policy whose JSON form is not as expected sees the row and
/// applies to every action, so that the analysis never decides for it.
fn shape_of(p: &Policy) -> Shape {
    let unknown = Shape {
        actions: None,
        is_type: None,
        entity: None,
        sees_row: true,
        reads: None,
    };
    let Ok(j) = p.to_json() else {
        return unknown;
    };
    let ent = |v: &Value| -> Option<(String, String)> {
        Some((s(v, "type")?.to_string(), s(v, "id")?.to_string()))
    };
    let action = &j["action"];
    let actions = match s(action, "op") {
        Some("All") => None,
        Some("==") => match ent(&action["entity"]) {
            Some((_, id)) => Some(vec![id]),
            None => return unknown,
        },
        Some("in") => {
            let list: Vec<&Value> = match (action.get("entities"), action.get("entity")) {
                (Some(Value::Array(a)), None) => a.iter().collect(),
                (None, Some(e)) => vec![e],
                _ => return unknown,
            };
            let mut ids = Vec::new();
            for e in list {
                match ent(e) {
                    Some((_, id)) => ids.push(id),
                    None => return unknown,
                }
            }
            Some(ids)
        }
        _ => return unknown,
    };
    let resource = &j["resource"];
    let (is_type, entity) = match s(resource, "op") {
        Some("All") => (None, None),
        Some(op @ ("==" | "in")) => match ent(&resource["entity"]) {
            Some((t, id)) => (None, Some((op == "==", t, id))),
            None => return unknown,
        },
        Some("is") => {
            let Some(t) = s(resource, "entity_type") else {
                return unknown;
            };
            let within = match resource.get("in") {
                None => None,
                Some(i) => match ent(&i["entity"]) {
                    Some((it, id)) => Some((false, it, id)),
                    None => return unknown,
                },
            };
            (Some(t.to_string()), within)
        }
        _ => return unknown,
    };
    let mut attrs = BTreeSet::new();
    let attrs = j
        .get("conditions")
        .is_some_and(|c| reads(c, &mut attrs))
        .then_some(attrs);
    Shape {
        actions,
        is_type,
        entity,
        sees_row: j.get("conditions").is_none_or(sees_row),
        reads: attrs,
    }
}

impl Compiled {
    /// Whether the decision of `action` is the same for every object of a class on a
    /// branch, whatever the object (PH-3 part 7e, DEC-127 item 3; DSN-DVM-820): no policy
    /// that can apply to such an object looks at it. Then one decision stands for all the
    /// rows of the class in a query page.
    ///
    /// The entity of a row differs from that of another row of the same class on the same
    /// branch in its identifier and its attributes only; its type and its ancestors (the
    /// branch, the classes of the lineage, the VAE) are the same, and so are the
    /// principal, the action, the context and every other entity of the decision. A
    /// policy reaches the identifier or the attributes of the row in three ways only: the
    /// scope compares `resource` with an entity of the row's type (`==` or `in`), the
    /// conditions name `resource`, or the conditions name an entity of a business class
    /// by a literal. A policy that does none of the three evaluates alike for every row:
    /// satisfied, not satisfied or in error. A policy that does one of them is left aside
    /// only when its scope cannot match any row of the class — another action, `is`
    /// another type, an entity of another type under `==`, a branch, class or business
    /// object the row is not in — because a policy whose scope does not match is neither
    /// satisfied nor in error. Whatever the analysis does not recognise counts as looking
    /// at the row.
    pub fn uniform(&self, action: &str, class: &str, lineage: &[String], branch: &str) -> bool {
        self.shapes
            .iter()
            .all(|p| match p.applies(action, class, lineage, branch) {
                Applies::Never => true,
                Applies::ByRow => false,
                Applies::ByScope => !p.sees_row,
            })
    }

    /// The attributes of the row that the decision of `action` on an object of a class on
    /// a branch can depend on (PH-4 part 2d, DEC-138 item 4; DSN-DVM-820), or `None` when
    /// a policy that can apply to such an object reaches it otherwise than by reading its
    /// attributes — by its identifier in the scope, by `resource` used in another way, by
    /// an entity of a business class named by a literal — or cannot be read by the
    /// analysis.
    ///
    /// The argument is that of [`Compiled::uniform`]: two rows of the class on the branch
    /// differ in their identifier and their attributes only. A policy that reads only the
    /// attributes listed here evaluates alike — satisfied, not satisfied or in error —
    /// for two rows that agree in these attributes, so the decision and its determining
    /// policies are the same for both.
    pub fn reads(
        &self,
        action: &str,
        class: &str,
        lineage: &[String],
        branch: &str,
    ) -> Option<BTreeSet<String>> {
        let mut out = BTreeSet::new();
        for p in &self.shapes {
            match p.applies(action, class, lineage, branch) {
                Applies::Never => {}
                Applies::ByRow => return None,
                Applies::ByScope => out.extend(p.reads.as_ref()?.iter().cloned()),
            }
        }
        Some(out)
    }
}

/// Whether the scope of a policy can match the rows of a class on a branch.
enum Applies {
    /// No row of the class: another action, another type, a branch, class or business
    /// object the row is not in.
    Never,
    /// The scope names an entity of the row's type: the identifier of the row decides.
    ByRow,
    /// Every row of the class alike, as far as the scope goes.
    ByScope,
}

impl Shape {
    fn applies(&self, action: &str, class: &str, lineage: &[String], branch: &str) -> Applies {
        let row_type = format!("{MODEL_NS}{class}");
        if self
            .actions
            .as_ref()
            .is_some_and(|a| !a.iter().any(|x| x == action))
        {
            return Applies::Never;
        }
        if self.is_type.as_ref().is_some_and(|t| *t != row_type) {
            return Applies::Never;
        }
        match &self.entity {
            // the identifier of the row decides
            Some((_, t, _)) if *t == row_type => Applies::ByRow,
            // never equal to an entity of another type
            Some((true, _, _)) => Applies::Never,
            Some((false, t, id)) => {
                let within = match t.as_str() {
                    "UBOS::Class" => lineage.iter().any(|c| c == id),
                    "UBOS::Branch" => id == branch,
                    // the VAE: every row is in it, or none
                    "UBOS::VAE" => true,
                    // a row is in its branch, its classes and the VAE only
                    _ => false,
                };
                if within {
                    Applies::ByScope
                } else {
                    Applies::Never
                }
            }
            None => Applies::ByScope,
        }
    }
}

fn type_name(t: &str) -> Result<EntityTypeName, BpaError> {
    EntityTypeName::from_str(t).map_err(|e| invalid(format!("entity type {t}: {e}")))
}

fn uid(type_: &str, id: &str) -> Result<EntityUid, BpaError> {
    Ok(EntityUid::from_type_name_and_id(
        type_name(type_)?,
        EntityId::new(id),
    ))
}

/// The attribute value of a field for the entity (visible fields only).
fn attr_of(t: &str, v: &Value) -> Option<RestrictedExpression> {
    if v.is_null() {
        return None;
    }
    let text = |x: &str| RestrictedExpression::new_string(x.to_string());
    Some(match t {
        "integer" => RestrictedExpression::new_long(match v {
            Value::Number(n) => n.as_i64()?,
            Value::String(x) => x.parse::<i64>().ok()?,
            _ => return None,
        }),
        "boolean" => RestrictedExpression::new_bool(v.as_bool()?),
        "money" => RestrictedExpression::new_record([
            ("amount".to_string(), text(s(v, "amount")?)),
            ("currency".to_string(), text(s(v, "currency")?)),
        ])
        .ok()?,
        // the texts of the list; an item that is not a text is left out
        TEXT_LIST => {
            RestrictedExpression::new_set(v.as_array()?.iter().filter_map(Value::as_str).map(text))
        }
        _ => text(v.as_str()?),
    })
}

/// The part of a decision that is the same for every resource of a request (PH-3 part
/// 7e, DEC-127 item 3; DSN-DVM-806): the principal with its roles, the action and the
/// context are built and validated once; a decision adds the entity of its resource. The
/// entities around a resource — its branch and the classes of its lineage — are built
/// once per class and branch.
pub struct Prepared<'a> {
    model: &'a Model,
    compiled: &'a Compiled,
    action: String,
    vae: String,
    principal: EntityUid,
    action_uid: EntityUid,
    context: Context,
    /// The principal, its roles and the VAE, as entity JSON.
    fixed: Vec<Value>,
    /// The entities of a decision without the object, by `(branch, class)`; the empty
    /// class is the store of a decision on the VAE.
    bases: HashMap<(String, String), Entities>,
    /// The decision of a class on a branch that no policy makes depend on the object.
    uniform: HashMap<(String, String), Option<Decision>>,
}

/// Prepare the decisions of one principal, action and context (DSN-DVM-801).
pub fn prepare<'a>(
    model: &'a Model,
    compiled: &'a Compiled,
    principal: &Principal,
    action: &str,
    vae: &str,
    context: &Map<String, Value>,
) -> Result<Prepared<'a>, BpaError> {
    let mut fixed: Vec<Value> = Vec::new();
    let mut user = json!({"uid": {"type": "UBOS::User", "id": principal.id},
        "attrs": {"kind": principal.kind}, "parents": []});
    if let Some(a) = &principal.auth_level {
        user["attrs"]["auth_level"] = json!(a);
    }
    for r in &principal.roles {
        user["parents"]
            .as_array_mut()
            .expect("list")
            .push(json!({"type": "UBOS::Role", "id": r}));
        fixed.push(json!({"uid": {"type": "UBOS::Role", "id": r}, "attrs": {}, "parents": []}));
    }
    fixed.push(user);
    fixed.push(json!({"uid": {"type": "UBOS::VAE", "id": vae}, "attrs": {}, "parents": []}));
    let action_uid = uid("UBOS::Action", action)?;
    let mut ctx = Map::new();
    for (k, _) in CONTEXT {
        if let Some(v) = context.get(*k).filter(|v| v.is_string()) {
            ctx.insert((*k).to_string(), v.clone());
        }
    }
    // the principal of the decision is the principal of the request, whatever the
    // caller's context says
    ctx.insert("principal".to_string(), json!(principal.id));
    ctx.entry("principal_kind".to_string())
        .or_insert_with(|| json!(principal.kind));
    ctx.entry("vae".to_string()).or_insert_with(|| json!(vae));
    ctx.entry("channel".to_string())
        .or_insert_with(|| json!("api"));
    ctx.entry("branch_kind".to_string())
        .or_insert_with(|| json!("main"));
    // an action the model does not know is never permitted; its context is not built
    let context = if model.actions.contains(action) {
        Context::from_json_value(Value::Object(ctx), Some((&model.schema, &action_uid)))
            .map_err(|e| invalid(format!("context: {e}")))?
    } else {
        Context::empty()
    };
    Ok(Prepared {
        model,
        compiled,
        action: action.to_string(),
        vae: vae.to_string(),
        principal: uid("UBOS::User", &principal.id)?,
        action_uid,
        context,
        fixed,
        bases: HashMap::new(),
        uniform: HashMap::new(),
    })
}

impl Prepared<'_> {
    /// The entities of a decision on a branch (if any) and the classes of a lineage,
    /// without the object: validated against the schema once.
    fn base(
        &mut self,
        key: (String, String),
        branch: Option<(&str, &str)>,
        classes: &[String],
    ) -> Result<&Entities, BpaError> {
        if !self.bases.contains_key(&key) {
            let vae = &self.vae;
            let mut entities = self.fixed.clone();
            if let Some((name, kind)) = branch {
                entities.push(json!({"uid": {"type": "UBOS::Branch", "id": name},
                    "attrs": {"name": name, "kind": kind},
                    "parents": [{"type": "UBOS::VAE", "id": vae}]}));
            }
            for name in classes {
                entities.push(json!({"uid": {"type": "UBOS::Class", "id": name},
                    "attrs": {"name": name}, "parents": [{"type": "UBOS::VAE", "id": vae}]}));
            }
            let e = Entities::from_json_value(Value::Array(entities), Some(&self.model.schema))
                .map_err(|e| invalid(format!("entities: {e}")))?;
            self.bases.insert(key.clone(), e);
        }
        Ok(&self.bases[&key])
    }

    /// Decide the request on a resource (DSN-DVM-801): default deny; `policies` names
    /// the determining policies, in the order of their names.
    pub fn decide(&mut self, resource: &Resource) -> Result<Decision, BpaError> {
        if !self.model.actions.contains(&self.action) {
            // an action the model does not know is never permitted
            return Ok(Decision {
                allow: false,
                policies: Vec::new(),
                errors: vec![format!("unknown action {}", self.action)],
            });
        }
        let schema = &self.model.schema;
        let none = String::new();
        let (resource_uid, entities) = match resource {
            Resource::Vae => {
                let vae = self.vae.clone();
                let e = self.base((none.clone(), none), None, &[])?;
                (uid("UBOS::VAE", &vae)?, e.clone())
            }
            Resource::Branch { name, kind } => {
                let e = self.base((name.clone(), none), Some((name, kind)), &[])?;
                (uid("UBOS::Branch", name)?, e.clone())
            }
            Resource::Class { name } => {
                let key = (none, format!("class {name}"));
                let e = self.base(key, None, std::slice::from_ref(name))?;
                (uid("UBOS::Class", name)?, e.clone())
            }
            Resource::Object {
                oid,
                class,
                lineage,
                branch,
                branch_kind,
                slug,
                state,
                body,
            } => {
                let text = |x: &str| RestrictedExpression::new_string(x.to_string());
                let mut attrs: HashMap<String, RestrictedExpression> = HashMap::new();
                attrs.insert("class".into(), text(class));
                attrs.insert("slug".into(), text(slug));
                attrs.insert("branch".into(), text(branch));
                if let Some(st) = state {
                    attrs.insert("state".into(), text(st));
                }
                for (f, t) in self
                    .model
                    .visible
                    .get(class)
                    .map(Vec::as_slice)
                    .unwrap_or(&[])
                {
                    if matches!(f.as_str(), "class" | "slug" | "branch" | "state") {
                        continue;
                    }
                    if let Some(v) = body.get(f).and_then(|v| attr_of(t, v)) {
                        attrs.insert(f.clone(), v);
                    }
                }
                let mut parents: HashSet<EntityUid> = HashSet::new();
                parents.insert(uid("UBOS::Branch", branch)?);
                for c in lineage {
                    parents.insert(uid("UBOS::Class", c)?);
                }
                let row_uid = uid(&format!("{MODEL_NS}{class}"), oid)?;
                let row = Entity::new(row_uid.clone(), attrs, parents)
                    .map_err(|e| invalid(format!("entities: {e}")))?;
                let base = self.base(
                    (branch.clone(), class.clone()),
                    Some((branch, branch_kind)),
                    lineage,
                )?;
                // the object is validated against the schema like the entities around it
                let e = base
                    .clone()
                    .add_entities([row], Some(schema))
                    .map_err(|e| invalid(format!("entities: {e}")))?;
                (row_uid, e)
            }
        };
        let request = Request::new(
            self.principal.clone(),
            self.action_uid.clone(),
            resource_uid,
            self.context.clone(),
            Some(schema),
        )
        .map_err(|e| invalid(format!("request: {e}")))?;
        let response = Authorizer::new().is_authorized(&request, &self.compiled.set, &entities);
        let mut policies: Vec<String> = response
            .diagnostics()
            .reason()
            .map(|p| p.to_string())
            .collect();
        policies.sort();
        let mut errors: Vec<String> = response
            .diagnostics()
            .errors()
            .map(|e| e.to_string())
            .collect();
        errors.sort();
        Ok(Decision {
            allow: response.decision() == CedarDecision::Allow,
            policies,
            errors,
        })
    }

    /// Decide the request on a row of a query page (DSN-DVM-820; PH-3 part 7e, DEC-127
    /// item 3): where no policy that can apply to the objects of the class on the branch
    /// looks at the object ([`Compiled::uniform`]), the decision of the first such row
    /// stands for the others; otherwise every row is decided on its own. The decisions
    /// are those of [`Prepared::decide`] row by row.
    pub fn decide_row(&mut self, resource: &Resource) -> Result<Decision, BpaError> {
        let Resource::Object {
            class,
            lineage,
            branch,
            ..
        } = resource
        else {
            return self.decide(resource);
        };
        let key = (branch.clone(), class.clone());
        if !self.uniform.contains_key(&key) {
            let d = if self.compiled.uniform(&self.action, class, lineage, branch) {
                Some(self.decide(resource)?)
            } else {
                None
            };
            self.uniform.insert(key.clone(), d);
        }
        match &self.uniform[&key] {
            Some(d) => Ok(d.clone()),
            None => self.decide(resource),
        }
    }
}

/// The field types whose value a query fixes for the policy engine by an equality (PH-4
/// part 2d): the attribute of the row is the text or the boolean of the body as it is.
const FIXABLE: &[&str] = &["text", "enum", "boolean"];

/// The identifier of the row that stands for the rows of a query in
/// [`Prepared::decide_fixed`]; no decision taken there depends on it.
const ANY_ROW: &str = "00000000-0000-0000-0000-000000000000";

impl Prepared<'_> {
    /// Decide the request for every object of a class on a branch whose fields have the
    /// values `fixed`, without any of them (PH-4 part 2d, DEC-138 item 4; DSN-DVM-820):
    /// `Some` with the decision and the attributes it rests on when the policies that can
    /// apply to such an object read of it only attributes that are the same for all of
    /// them ([`Compiled::reads`]) — `class` and `branch`; a field the entity model does
    /// not show (it is an attribute of no row); a field of a type in [`FIXABLE`] that
    /// `fixed` gives as a text or a boolean. `None` otherwise: the rows are then decided
    /// as before. The decision is that of [`Prepared::decide`] on any such object.
    pub fn decide_fixed(
        &mut self,
        class: &str,
        lineage: &[String],
        branch: &str,
        branch_kind: &str,
        fixed: &Map<String, Value>,
    ) -> Result<Option<(Decision, Vec<String>)>, BpaError> {
        if !self.model.actions.contains(&self.action) {
            return Ok(None);
        }
        let Some(visible) = self.model.visible.get(class) else {
            return Ok(None);
        };
        let Some(attrs) = self.compiled.reads(&self.action, class, lineage, branch) else {
            return Ok(None);
        };
        let mut body = Map::new();
        let mut rests_on = Vec::new();
        for a in attrs {
            match a.as_str() {
                "class" | "branch" => continue,
                "slug" | "state" => return Ok(None),
                _ => {}
            }
            let Some((_, t)) = visible.iter().find(|(f, _)| *f == a) else {
                continue;
            };
            let v = match fixed.get(&a) {
                Some(v) if FIXABLE.contains(&t.as_str()) => v,
                _ => return Ok(None),
            };
            let fits = if t == "boolean" {
                v.is_boolean()
            } else {
                v.is_string()
            };
            if !fits {
                return Ok(None);
            }
            body.insert(a.clone(), v.clone());
            rests_on.push(a);
        }
        let d = self.decide(&Resource::Object {
            oid: ANY_ROW.to_string(),
            class: class.to_string(),
            lineage: lineage.to_vec(),
            branch: branch.to_string(),
            branch_kind: branch_kind.to_string(),
            slug: String::new(),
            state: None,
            body,
        })?;
        Ok(Some((d, rests_on)))
    }
}

/// Decide a request (DSN-DVM-801): default deny; `policies` names the determining
/// policies.
pub fn authorize(
    model: &Model,
    compiled: &Compiled,
    principal: &Principal,
    action: &str,
    resource: &Resource,
    vae: &str,
    context: &Map<String, Value>,
) -> Result<Decision, BpaError> {
    prepare(model, compiled, principal, action, vae, context)?.decide(resource)
}

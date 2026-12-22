//! Governance sheets in the kernel (STD-LGS-002, -010, -020, -022, -023; DSN-DVM-701,
//! -703…706, -710): the sheet body derived at commit, the checks of the sheet set at
//! commit, and the cascade of an object at a coordinate over the sheets effective there,
//! compiled once per version hash and indexed per sheet set (`Engine::rules`).

use crate::relations::{extensions_of, resolve, uri_of};
use crate::stateful::Engine;
use serde_json::{Map, Value, json};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::Arc;
use ubos_expr::{Env, Evaluator, Val, from_json};
use ubos_model::Registry;
use ubos_rules::{Cache, CompiledExpr, CompiledSheet, Matcher, SheetRef};
use ubos_types::error::invalid;
use ubos_types::{BpaError, canonical};
use ubos_version::{Repo, State, Tx, at};

/// Classes whose objects take part in the sheet checks.
pub const SHEET_CLASSES: &[&str] = &["GovernanceSheet", "PropertyDecl"];

/// `ast` is derived from `source` at commit and `source` stored in its canonical form; an
/// `ast` given with the source must agree (STD-LGS-002, DEC-066 item 5).
pub fn sheet_body(class: &str, body: &mut Map<String, Value>) -> Result<(), BpaError> {
    if class != "GovernanceSheet" {
        return Ok(());
    }
    let Some(src) = body.get("source").filter(|v| v.is_string()).cloned() else {
        return Ok(());
    };
    let p = ubos_rules::parse_sheet(&src)?;
    if let Some(ast) = body.get("ast").filter(|a| !a.is_null())
        && canonical(ast)? != canonical(&p["ast"])?
    {
        return Err(invalid("ast does not match source"));
    }
    body.insert("ast".into(), p["ast"].clone());
    body.insert("source".into(), p["source"].clone());
    Ok(())
}

/// The live sheets and property declarations of a state at a coordinate: the head
/// versions in a transaction, or the versions at `asof`. Sheets come compiled from the
/// cache by version hash (DSN-DVM-701); property declarations are read (they are few).
pub(crate) struct SheetSet {
    pub refs: Vec<SheetRef>,
    pub properties: Vec<Value>,
    /// The rule attachments of the state (PH-2 step 5b, `crate::attachments`).
    pub attachments: crate::attachments::Attached,
}

impl SheetSet {
    fn compiled(&self) -> Vec<Arc<CompiledSheet>> {
        self.refs.iter().map(|r| r.sheet.clone()).collect()
    }

    fn versions(&self) -> Vec<String> {
        self.refs.iter().map(|r| r.version.clone()).collect()
    }
}

pub(crate) fn live_versions(
    repo: &mut Repo<'_>,
    tx: Option<&Tx>,
    st: &State,
    asof: Option<&str>,
    classes: &Registry,
    cache: &mut Cache,
) -> Result<SheetSet, BpaError> {
    let mut out = SheetSet {
        refs: Vec::new(),
        properties: Vec::new(),
        attachments: Vec::new(),
    };
    let authority = repo.store.authority();
    for (oid, o) in &st.objects {
        if o.class == crate::attachments::ATTACHMENT_CLASS {
            out.attachments.push((oid.clone(), o.clone()));
            continue;
        }
        if !SHEET_CLASSES.contains(&o.class.as_str()) {
            continue;
        }
        let vh = match asof {
            None => o.head.clone(),
            Some(a) => match at(&o.timeline, a) {
                Some(seg) => seg.version.clone(),
                None => continue,
            },
        };
        if o.class == "PropertyDecl" {
            let v = version_of(repo, tx, &vh)?;
            if v["tombstone"] != json!(true) {
                out.properties.push(v["body"].clone());
            }
            continue;
        }
        // a tombstone is never cached: the version is read when the sheet is not compiled
        let compiled = match cache.sheet(&vh, classes, || {
            let v = version_of(repo, tx, &vh)?;
            if v["tombstone"] == json!(true) {
                return Err(BpaError::new("IAM.NOT_FOUND", "ended sheet"));
            }
            Ok(v["body"].clone())
        }) {
            Ok(c) => c,
            Err(e) if e.code == "IAM.NOT_FOUND" && e.message == "ended sheet" => continue,
            Err(e) => return Err(e),
        };
        out.refs.push(SheetRef {
            id: oid.clone(),
            uri: uri_of(&authority, &o.class, &o.slug),
            version: vh,
            sheet: compiled,
        });
    }
    Ok(out)
}

/// The checks of the sheets and property declarations written by a commit, over the live
/// sheets of the branch (STD-LGS-002, -010, -022).
pub fn check_sheets(
    repo: &mut Repo<'_>,
    tx: &Tx,
    written: &[(String, String)],
    cache: &mut Cache,
) -> Result<(), BpaError> {
    let class_of = |oid: &str| tx.state.objects.get(oid).map(|o| o.class.as_str());
    let mut wr: BTreeSet<String> = written
        .iter()
        .filter(|(oid, _)| class_of(oid).is_some_and(|c| SHEET_CLASSES.contains(&c)))
        .map(|(oid, _)| oid.clone())
        .collect();
    // 1.0-rc10 (finding M-11): an attachment written changes where its sheet applies
    for (oid, vh) in written {
        if class_of(oid) == Some(crate::attachments::ATTACHMENT_CLASS)
            && let Some(rule) = crate::attachments::rule_of(repo, Some(tx), vh)?
            && class_of(&rule) == Some("GovernanceSheet")
        {
            wr.insert(rule);
        }
    }
    if wr.is_empty() {
        return Ok(());
    }
    let classes: &Registry = repo.reg;
    let set = live_versions(repo, Some(tx), &tx.state, None, classes, cache)?;
    let periods = crate::attachments::periods(repo, Some(tx), &set.attachments)?;
    let reg = ubos_rules::Registry::new(&set.properties)?;
    let mut order: Vec<&SheetRef> = set.refs.iter().collect();
    order.sort_by_key(|r| !wr.contains(&r.id));
    for r in order {
        ubos_rules::check_sheet(&r.sheet.sheet, classes, &reg)?;
    }
    ubos_rules::check_set(&reg, classes, &set.refs, &wr, &|a, b| {
        crate::attachments::together(&periods, a, b)
    })
}

/// True when a compiled qualifier expression holds on an object; an evaluation failure
/// (a type error at run time, a null access) does not match (STD-LGS-020).
fn eval_compiled(expr: &CompiledExpr, body: &Value) -> Result<bool, BpaError> {
    let env = Env::new(Some(expr.this.clone()), None, None, None);
    let mut ev = Evaluator::new(&env);
    ev.this = Some(from_json(&expr.this, body));
    match ev.eval(&expr.node) {
        Ok(Val::Bool(true)) => Ok(true),
        Ok(_) => Ok(false),
        Err(e) if matches!(e.code, "LOGIC.TYPE_ERROR" | "LOGIC.NULL_ACCESS") => Ok(false),
        Err(e) => Err(e),
    }
}

/// A version record, looking first at the versions of an open transaction.
pub(crate) fn version_of(
    repo: &mut Repo<'_>,
    tx: Option<&Tx>,
    vh: &str,
) -> Result<Value, BpaError> {
    match tx {
        Some(tx) => repo.version_in(tx, vh),
        None => repo.version(vh),
    }
}

/// Qualifier evaluation over a state at a coordinate. On the index path the state holds
/// only the sheets and the object evaluated; the whole state is materialised when a
/// `:rel` qualifier resolves a reference from the slug index at the coordinate (`lazy`).
struct StateMatcher<'a, 'r> {
    st: &'r State,
    repo: &'r mut Repo<'a>,
    tx: Option<&'r Tx>,
    asof: String,
    authority: String,
    lazy: Option<(String, Option<u64>)>,
    /// What a computed declaration (`decide`, STD-LGS-040) evaluates over.
    classes: &'r Registry,
    class: &'r str,
    ctx: &'r Map<String, Value>,
    tables: &'r mut ubos_rules::table::TableCache,
    attached: &'r crate::attachments::Attached,
    /// The decision tables consulted, by expression text.
    deciding: Vec<Rc<crate::deciding::Deciding>>,
}

impl StateMatcher<'_, '_> {
    /// The decision tables a computed declaration may consult: those of the state held
    /// and those its text names by a literal URI.
    fn deciding(&mut self, expr: &str) -> Result<Rc<crate::deciding::Deciding>, BpaError> {
        let mut objects: Vec<(String, ubos_version::ObjectState)> = self
            .st
            .objects
            .iter()
            .filter(|(_, o)| crate::tables::is_table_class(self.classes, &o.class))
            .map(|(id, o)| (id.clone(), o.clone()))
            .collect();
        for (class, slug) in crate::deciding::literal_uris(expr, &self.authority) {
            let uri = uri_of(&self.authority, &class, &slug);
            if let Some((id, o)) = self.resolve(&uri)?
                && !objects.iter().any(|(x, _)| *x == id)
            {
                objects.push((id, o));
            }
        }
        let d = Rc::new(crate::deciding::Deciding::build(
            self.repo,
            self.tx,
            self.tables,
            &objects,
            self.attached,
            &self.asof,
            self.ctx,
            None,
        )?);
        self.deciding.push(d.clone());
        Ok(d)
    }

    fn resolve(
        &mut self,
        uri: &str,
    ) -> Result<Option<(String, ubos_version::ObjectState)>, BpaError> {
        // a partial transaction resolves through the slug index at its base
        if let Some(tx) = self.tx
            && tx.partial
        {
            let Some((class, slug)) = crate::relations::parse_uri(uri, &self.authority) else {
                return Ok(None);
            };
            return self.repo.slug_in(tx, class, slug);
        }
        if let Some(tid) = resolve(self.st, uri, &self.authority) {
            return Ok(Some((tid.clone(), self.st.objects[&tid].clone())));
        }
        let Some((branch, time)) = &self.lazy else {
            return Ok(None);
        };
        // the object at the URI from the slug index at the coordinate (PH-2 step 0b), not a
        // view of the whole branch
        let rest = uri.strip_prefix("ubos://").unwrap_or_default();
        let mut parts = rest.split('/');
        let (Some(auth), Some(class), Some(slug), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Ok(None);
        };
        if !(auth == self.authority || auth.is_empty()) {
            return Ok(None);
        }
        let cseq = self.repo.ordinal(branch, *time)?;
        self.repo.object_by_slug(branch, cseq, class, slug)
    }
}

impl Matcher for StateMatcher<'_, '_> {
    fn attr(&mut self, expr: &CompiledExpr, body: &Value) -> Result<bool, BpaError> {
        eval_compiled(expr, body)
    }

    fn rel(&mut self, member: &str, expr: &CompiledExpr, body: &Value) -> Result<bool, BpaError> {
        let uris: Vec<String> = match body.get(member) {
            Some(Value::String(u)) => vec![u.clone()],
            Some(Value::Array(a)) => a
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect(),
            _ => Vec::new(),
        };
        for uri in uris {
            let Some((_, t)) = self.resolve(&uri)? else {
                continue;
            };
            if version_of(self.repo, self.tx, &t.head)?["tombstone"] == json!(true) {
                continue;
            }
            let Some(seg) = at(&t.timeline, &self.asof) else {
                continue;
            };
            let tbody = version_of(self.repo, self.tx, &seg.version)?["body"].clone();
            if eval_compiled(expr, &tbody)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn computed(&mut self, expr: &str, body: &Value) -> Result<Value, BpaError> {
        let data = self.deciding(expr)?;
        let this = ubos_expr::class_type(self.classes, self.class)?;
        let mut env = Env::new(Some(this.clone()), None, None, None);
        let ast = ubos_expr::parse(&Value::String(expr.to_string()))?;
        ubos_expr::check(&ast, &mut env)?;
        let mut ev = Evaluator::new(&env);
        ev.this = Some(from_json(&this, body));
        ev.ctx = from_json(
            &ubos_expr::check::ctx_type(),
            &Value::Object(self.ctx.clone()),
        );
        let v = ubos_expr::with_reference(data, || ev.eval(&ast))?;
        ubos_expr::to_json(&v)
    }
}

/// The cascade of an object body of `class` over a state at `asof` in a context: the
/// effective values with their candidates, the sheet versions bound and the property
/// registry of the coordinate (STD-LGS-020, -022). The object itself need not exist in
/// the state (the defaults of a create, STD-LGS-011 `field_default`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn cascade_state(
    repo: &mut Repo<'_>,
    tx: Option<&Tx>,
    st: &State,
    reg_ext: &Registry,
    cache: &mut Cache,
    class: &str,
    body: &Value,
    asof: &str,
    ctx: &Map<String, Value>,
    state: Option<&str>,
) -> Result<(ubos_rules::Effective, Vec<String>, ubos_rules::Registry), BpaError> {
    cascade_lazy(
        repo, tx, st, reg_ext, cache, class, body, asof, ctx, state, None,
    )
}

/// `cascade_state` over a partial state (the sheets and the object), the whole state of
/// the coordinate materialised only for a `:rel` qualifier.
#[allow(clippy::too_many_arguments)]
pub(crate) fn cascade_lazy(
    repo: &mut Repo<'_>,
    tx: Option<&Tx>,
    st: &State,
    reg_ext: &Registry,
    cache: &mut Cache,
    class: &str,
    body: &Value,
    asof: &str,
    ctx: &Map<String, Value>,
    state: Option<&str>,
    lazy: Option<(String, Option<u64>)>,
) -> Result<(ubos_rules::Effective, Vec<String>, ubos_rules::Registry), BpaError> {
    // the `:state` qualifier matches the lifecycle state (STD-CLS-004) or a field `state`
    let with_state;
    let body = match state {
        Some(st) => {
            let mut b = body.clone();
            b["state"] = json!(st);
            with_state = b;
            &with_state
        }
        None => body,
    };
    let mut set = live_versions(repo, tx, st, Some(asof), reg_ext, cache)?;
    let reg = ubos_rules::Registry::new(&set.properties)?;
    let lin = reg_ext.class(class)?.linearization.clone();
    // FR-RULE-061…063 (PH-2 step 5b): an attached sheet applies through an attachment in
    // force at `asof` whose scope includes the context
    let attached = crate::attachments::gate_sheets(
        repo,
        tx,
        &set.attachments,
        asof,
        ctx,
        &lin,
        &mut set.refs,
    )?;
    let index = cache.index(&set.versions(), &set.compiled());
    let authority = repo.store.authority();
    let mut m = StateMatcher {
        st,
        repo,
        tx,
        asof: asof.to_string(),
        authority,
        lazy,
        classes: reg_ext,
        class,
        ctx,
        tables: &mut cache.tables,
        attached: &set.attachments,
        deciding: Vec::new(),
    };
    let done = ubos_rules::cascade(&reg, &set.refs, &index, &lin, body, ctx, &mut m);
    // STD-LGS-040 (1.0-rc10): the table versions the computed declarations consulted go
    // to the rule binding of the commit in progress
    let deciding = std::mem::take(&mut m.deciding);
    for d in deciding {
        d.settle(cache);
    }
    let (out, mut bindings) = done?;
    // rule coverage (FR-RULE-083): the blocks that matched and the attachments in force
    if let Some(h) = cache.hits.as_mut() {
        for (_, cands) in out.values() {
            h.blocks
                .extend(cands.iter().map(|c| (c.sheet_version.clone(), c.block)));
        }
        h.attachments.extend(attached.iter().cloned());
    }
    // the attachments the sheets applied through follow the sheet versions
    bindings.extend(attached);
    Ok((out, bindings, reg))
}

/// The cascade of an object: `(effective, bindings, evaluated_at, object URI, version)`.
type Cascade = (
    ubos_rules::Effective,
    Vec<String>,
    BTreeMap<String, String>,
    String,
    String,
    ubos_rules::Registry,
);

impl Engine {
    fn cascade_of(&mut self, input: &Value) -> Result<Cascade, BpaError> {
        let branch = input
            .get("branch")
            .and_then(Value::as_str)
            .unwrap_or("main")
            .to_string();
        let oid = input
            .get("object_id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let kind = self.branch_meta(&branch)?.kind;
        let (o, _, ev, view) = self.object_view(&branch, input, &oid)?;
        let asof = input
            .get("asof")
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| self.default_valid_of(&o.class));
        let time = input.get("time").and_then(Value::as_u64);
        let mut repo = Repo::new(self.store.as_mut(), &self.registry);
        if repo.version(&o.head)?["tombstone"] == json!(true) {
            return Err(BpaError::new("IAM.NOT_FOUND", "unknown object"));
        }
        // the view path resolves the whole state; the index path reads the sheets, the
        // property declarations and the extensions by class (DSN-DVM-703) and materialises
        // the rest only for a `:rel` qualifier
        let (st, lazy) = match view {
            Some(s) => (s, None),
            None => {
                let cseq = repo.ordinal(&branch, time)?;
                let mut st = State::default();
                for c in SHEET_CLASSES.iter().chain(["ClassExtension"].iter()) {
                    st.objects.extend(repo.objects_in(&branch, cseq, Some(c))?);
                }
                if crate::attachments::declared(repo.reg) {
                    let class = crate::attachments::ATTACHMENT_CLASS;
                    st.objects
                        .extend(repo.objects_in(&branch, cseq, Some(class))?);
                }
                st.objects.insert(oid.clone(), o.clone());
                (st, Some((branch.clone(), time)))
            }
        };
        let seg = at(&o.timeline, &asof)
            .ok_or_else(|| BpaError::new("QRY.NOT_FOUND_AT_TIME", "no segment at asof"))?;
        let version = seg.version.clone();
        let v = repo.version(&version)?;
        let body = v["body"].clone();
        let state = crate::flow::state_of(&v);
        let exts = extensions_of(&mut repo, &st)?;
        let reg_ext: Cow<Registry> = if exts.is_empty() {
            Cow::Borrowed(&self.registry)
        } else {
            Cow::Owned(self.registry.with_extensions(&exts)?)
        };
        let mut repo = Repo::new(self.store.as_mut(), &reg_ext);
        let mut ctx: Map<String, Value> = input
            .get("ctx")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        ctx.entry("branch_kind".to_string())
            .or_insert_with(|| Value::String(kind));
        let uri = uri_of(&repo.store.authority(), &o.class, &o.slug);
        let (out, bindings, reg) = cascade_lazy(
            &mut repo,
            None,
            &st,
            &reg_ext,
            &mut self.rules,
            &o.class,
            &body,
            &asof,
            &ctx,
            state.as_deref(),
            lazy,
        )?;
        Ok((out, bindings, ev, uri, version, reg))
    }

    /// `cascade` (STD-CONF-005): the effective declarations of an object in a context.
    pub fn cascade(&mut self, input: &Value) -> Result<Value, BpaError> {
        let (out, bindings, ev, _, _, _) = self.cascade_of(input)?;
        let properties: Map<String, Value> = out
            .iter()
            .map(|(p, (v, _))| (p.clone(), v.clone()))
            .collect();
        Ok(json!({"properties": properties, "bindings": bindings, "evaluated_at": ev}))
    }

    /// `explain_cascade`: `DAT-CascadeExplanation` of one property (STD-LGS-023).
    pub fn explain_cascade(&mut self, input: &Value) -> Result<Value, BpaError> {
        let property = input
            .get("property")
            .and_then(Value::as_str)
            .ok_or_else(|| invalid("property is text"))?
            .to_string();
        let (out, _, ev, uri, version, reg) = self.cascade_of(input)?;
        reg.split_path(&property)?;
        let (effective, candidates) = match out.get(&property) {
            Some((v, cs)) => (v.clone(), ubos_rules::explain(cs)),
            None => (Value::Null, Vec::new()),
        };
        Ok(
            json!({"object": uri, "version_hash": version, "property": property, "effective": effective,
            "candidates": candidates, "evaluated_at": ev}),
        )
    }
}

//! Schema evolution (STD-CLS-050, -060, -061, -062; DSN-DVM-120…124; PH-2 step 7b, DEC-107):
//! the computed classification of a class change, the lens language of nine declarative
//! operations, the application of a lens forward and backward, and the totality check.
//!
//! Everything here is pure. The L1 expressions of `split`, `join` and `convert` are
//! evaluated through [`LensEval`], which the kernel installs over `ubos-expr` (this crate
//! depends on `ubos-types` only, AR-031). The steps of a class — one per schema version it
//! reached by a class change — are kept by the [`crate::Registry`].

use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use ubos_types::{BpaError, canonical, values};

/// Class of lens objects (STD-CLS-060).
pub const LENS_CLASS: &str = "Lens";
/// The body member in which `drop_with_archive` keeps a value; every class accepts it.
pub const ARCHIVE: &str = "_archived";
/// Stored current versions sampled by the totality check (STD-CLS-062).
pub const SAMPLE: usize = 10_000;
/// Failures a totality report carries.
pub const MAX_FAILURES: usize = 10;

const ORDER: [&str; 3] = ["additive", "lens_required", "breaking"];
const ANNOTATIONS: [&str; 2] = ["label", "description"];

/// Effective fields of a schema version of a class, by name.
pub type Fields = BTreeMap<String, Value>;
type Body = Map<String, Value>;

/// The evaluator of the L1 expressions of a lens: `expr` over the body as `params`, typed
/// by the field declarations `types`.
pub trait LensEval: Send + Sync {
    /// The value of the expression.
    fn eval(&self, expr: &Value, types: &Fields, body: &Body) -> Result<Value, BpaError>;
}

/// The step of a class from schema version `n - 1` to `n`, made by a class change: the
/// lens it was made with (none for an additive change) and the effective fields of both
/// versions. A step keeps its lens whatever happens to the `Lens` object later.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    /// `additive` or `lens_required`.
    pub classification: String,
    /// The body of the lens, as it was when the change took effect.
    pub lens: Option<Value>,
    /// Effective fields of the earlier schema version.
    pub from_fields: Fields,
    /// Effective fields of the later schema version.
    pub to_fields: Fields,
}

impl Step {
    /// The step as stored.
    pub fn to_json(&self) -> Value {
        json!({"classification": self.classification, "lens": self.lens,
               "from_fields": self.from_fields, "to_fields": self.to_fields})
    }

    /// A stored step.
    pub fn from_json(v: &Value) -> Step {
        let fields = |k: &str| -> Fields {
            v[k].as_object()
                .map(|m| m.iter().map(|(n, f)| (n.clone(), f.clone())).collect())
                .unwrap_or_default()
        };
        Step {
            classification: v["classification"]
                .as_str()
                .unwrap_or("additive")
                .to_string(),
            lens: v.get("lens").filter(|l| !l.is_null()).cloned(),
            from_fields: fields("from_fields"),
            to_fields: fields("to_fields"),
        }
    }

    /// True when the step cannot be taken backward.
    pub fn one_way(&self) -> bool {
        self.lens.as_ref().is_some_and(|l| truthy(l.get("one_way")))
    }
}

fn invalid(what: &str) -> BpaError {
    BpaError::new("MODEL.INVALID_VALUE", what)
}

fn incomplete(what: String) -> BpaError {
    BpaError::new("MODEL.DECLARATION_INCOMPLETE", what)
}

fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Number(n)) => n.as_f64() != Some(0.0),
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::Object(o)) => !o.is_empty(),
    }
}

fn present(b: &Body, k: &str) -> bool {
    b.get(k).is_some_and(|v| !v.is_null())
}

fn text<'a>(op: &'a Value, k: &str) -> &'a str {
    op.get(k).and_then(Value::as_str).unwrap_or_default()
}

fn names(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .map(|x| x.as_str().unwrap_or_default().to_string())
                .collect()
        })
        .unwrap_or_default()
}

fn parameters(op: &str) -> Option<&'static [&'static str]> {
    Some(match op {
        "rename" => &["from", "to"],
        "split" | "join" => &["from", "to", "forward", "backward"],
        "convert" => &[
            "field",
            "from_type",
            "to_type",
            "forward_expr",
            "backward_expr",
        ],
        "default" => &["field", "value"],
        "nest" => &["fields", "into"],
        "unnest" => &["from", "fields"],
        "map_enum" => &["field", "mapping"],
        "drop_with_archive" => &["field"],
        _ => return None,
    })
}

/// `DAT-Lens` (STD-CLS-060): the members of a lens, its operations and their parameters;
/// a lens whose backward mapping is not total is declared one-way with a reason.
pub fn check_lens(lens: &Value) -> Result<(), BpaError> {
    let Some(l) = lens.as_object() else {
        return Err(invalid("a lens is a map"));
    };
    for k in ["class", "from", "to", "ops"] {
        if l.get(k).is_none_or(Value::is_null) {
            return Err(incomplete(format!("lens member {k}")));
        }
    }
    let from = l["from"].as_i64().filter(|n| *n >= 1);
    if from.is_none() || l["to"].as_i64() != from.map(|n| n + 1) {
        return Err(invalid("a lens maps schema version from to from + 1"));
    }
    if ["residual_forward", "residual_backward"]
        .iter()
        .any(|k| l.get(*k).is_some_and(|v| !v.is_null()))
    {
        return Err(BpaError::new(
            "LOGIC.NOT_AVAILABLE",
            "L2 residual functions of lenses are not available",
        ));
    }
    let ops = l["ops"].as_array().filter(|a| !a.is_empty());
    let Some(ops) = ops else {
        return Err(incomplete("a lens has operations".into()));
    };
    let mut needs_one_way = false;
    for op in ops {
        let kind = text(op, "op");
        let Some(params) = parameters(kind).filter(|_| op.is_object()) else {
            return Err(invalid(
                "a lens operation is one of the nine of STD-CLS-060",
            ));
        };
        for p in params {
            if op.get(*p).is_none() {
                return Err(incomplete(format!("{kind} needs {p}")));
            }
        }
        match kind {
            "split" | "join" => {
                let (many, exprs) = if kind == "split" {
                    (&op["to"], &op["forward"])
                } else {
                    (&op["from"], &op["backward"])
                };
                let n = many.as_array().map(Vec::len).filter(|n| *n > 0);
                if n.is_none() || exprs.as_array().map(Vec::len) != n {
                    return Err(invalid("split and join give one expression per part"));
                }
            }
            "nest" | "unnest" => {
                if op["fields"].as_array().is_none_or(Vec::is_empty) {
                    return Err(invalid("nest and unnest name their fields"));
                }
            }
            "map_enum" => {
                let Some(m) = op["mapping"].as_object().filter(|m| !m.is_empty()) else {
                    return Err(invalid("a mapping is a map of values"));
                };
                let mut images = BTreeSet::new();
                for v in m.values() {
                    images.insert(canonical(v)?);
                }
                if images.len() != m.len() {
                    needs_one_way = true;
                }
            }
            _ => {}
        }
    }
    let one_way = truthy(l.get("one_way"));
    if needs_one_way && !one_way {
        return Err(invalid(
            "a mapping that is not injective makes the lens one-way",
        ));
    }
    if one_way && !truthy(l.get("one_way_reason")) {
        return Err(incomplete("a one-way lens states one_way_reason".into()));
    }
    Ok(())
}

fn forward(op: &Value, b: &mut Body, types: &Fields, ev: &dyn LensEval) -> Result<(), BpaError> {
    match text(op, "op") {
        "rename" => {
            if let Some(v) = b.remove(text(op, "from")) {
                b.insert(text(op, "to").into(), v);
            }
        }
        "split" => {
            if present(b, text(op, "from")) {
                let mut vals = Vec::new();
                for e in op["forward"].as_array().into_iter().flatten() {
                    vals.push(ev.eval(e, types, b)?);
                }
                b.remove(text(op, "from"));
                for (k, v) in names(op.get("to")).into_iter().zip(vals) {
                    b.insert(k, v);
                }
            }
        }
        "join" => {
            let parts = names(op.get("from"));
            if parts.iter().all(|f| present(b, f)) {
                let v = ev.eval(&op["forward"], types, b)?;
                for f in &parts {
                    b.remove(f);
                }
                b.insert(text(op, "to").into(), v);
            }
        }
        "convert" => {
            let f = text(op, "field");
            if present(b, f) {
                let types = Fields::from([(f.to_string(), json!({"type": op["from_type"]}))]);
                let v = ev.eval(&op["forward_expr"], &types, b)?;
                b.insert(f.into(), v);
            }
        }
        "default" => {
            let f = text(op, "field");
            if !present(b, f) {
                b.insert(f.into(), op["value"].clone());
            }
        }
        "nest" => {
            let mut inner = Map::new();
            for f in names(op.get("fields")) {
                if let Some(v) = b.remove(&f) {
                    inner.insert(f, v);
                }
            }
            if !inner.is_empty() {
                b.insert(text(op, "into").into(), Value::Object(inner));
            }
        }
        "unnest" => {
            if let Some(Value::Object(inner)) = b.remove(text(op, "from")) {
                for f in names(op.get("fields")) {
                    if let Some(v) = inner.get(&f) {
                        b.insert(f, v.clone());
                    }
                }
            }
        }
        "map_enum" => {
            let f = text(op, "field");
            if let Some(to) = b
                .get(f)
                .and_then(Value::as_str)
                .and_then(|v| op["mapping"].get(v))
            {
                b.insert(f.into(), to.clone());
            }
        }
        "drop_with_archive" => {
            let f = text(op, "field");
            if let Some(v) = b.remove(f) {
                let arch = b.entry(ARCHIVE).or_insert_with(|| json!({}));
                if let Some(a) = arch.as_object_mut() {
                    a.insert(f.into(), v);
                }
            }
        }
        _ => {}
    }
    Ok(())
}

fn backward(op: &Value, b: &mut Body, types: &Fields, ev: &dyn LensEval) -> Result<(), BpaError> {
    match text(op, "op") {
        "rename" => {
            if let Some(v) = b.remove(text(op, "to")) {
                b.insert(text(op, "from").into(), v);
            }
        }
        "split" => {
            let parts = names(op.get("to"));
            if parts.iter().all(|f| present(b, f)) {
                let v = ev.eval(&op["backward"], types, b)?;
                for f in &parts {
                    b.remove(f);
                }
                b.insert(text(op, "from").into(), v);
            }
        }
        "join" => {
            if present(b, text(op, "to")) {
                let mut vals = Vec::new();
                for e in op["backward"].as_array().into_iter().flatten() {
                    vals.push(ev.eval(e, types, b)?);
                }
                b.remove(text(op, "to"));
                for (k, v) in names(op.get("from")).into_iter().zip(vals) {
                    b.insert(k, v);
                }
            }
        }
        "convert" => {
            let f = text(op, "field");
            if present(b, f) {
                let types = Fields::from([(f.to_string(), json!({"type": op["to_type"]}))]);
                let v = ev.eval(&op["backward_expr"], &types, b)?;
                b.insert(f.into(), v);
            }
        }
        "default" => {
            let f = text(op, "field");
            if let Some(v) = b.get(f)
                && canonical(v)? == canonical(&op["value"])?
            {
                b.remove(f);
            }
        }
        "nest" => {
            if let Some(Value::Object(inner)) = b.remove(text(op, "into")) {
                for f in names(op.get("fields")) {
                    if let Some(v) = inner.get(&f) {
                        b.insert(f, v.clone());
                    }
                }
            }
        }
        "unnest" => {
            let mut inner = Map::new();
            for f in names(op.get("fields")) {
                if let Some(v) = b.remove(&f) {
                    inner.insert(f, v);
                }
            }
            if !inner.is_empty() {
                b.insert(text(op, "from").into(), Value::Object(inner));
            }
        }
        "map_enum" => {
            let f = text(op, "field");
            if let Some(v) = b.get(f).filter(|v| !v.is_null()) {
                let c = canonical(v)?;
                let mut found = None;
                for (x, image) in op["mapping"].as_object().into_iter().flatten() {
                    if canonical(image)? == c {
                        found = Some(x.clone());
                    }
                }
                if let Some(x) = found {
                    b.insert(f.into(), Value::String(x));
                }
            }
        }
        "drop_with_archive" => {
            let f = text(op, "field");
            let mut restored = None;
            let mut empty = false;
            if let Some(Value::Object(arch)) = b.get_mut(ARCHIVE) {
                restored = arch.remove(f);
                empty = restored.is_some() && arch.is_empty();
            }
            if let Some(v) = restored {
                b.insert(f.into(), v);
            }
            if empty {
                b.remove(ARCHIVE);
            }
        }
        _ => {}
    }
    Ok(())
}

fn ops(lens: &Value) -> &[Value] {
    lens["ops"].as_array().map(Vec::as_slice).unwrap_or(&[])
}

fn merged(first: &Fields, over: &Fields) -> Fields {
    let mut t = first.clone();
    t.extend(over.iter().map(|(k, v)| (k.clone(), v.clone())));
    t
}

/// A body of the source schema version of a lens in its target version. Expressions are
/// typed by the source version.
pub fn lens_forward(
    lens: &Value,
    body: &Body,
    old: &Fields,
    new: &Fields,
    ev: &dyn LensEval,
) -> Result<Body, BpaError> {
    let types = merged(new, old);
    let mut b = body.clone();
    for op in ops(lens) {
        forward(op, &mut b, &types, ev)?;
    }
    Ok(b)
}

/// A body of the target schema version of a lens in its source version; a one-way lens
/// has no backward mapping (`MODEL.LENS_REQUIRED`).
pub fn lens_backward(
    lens: &Value,
    body: &Body,
    old: &Fields,
    new: &Fields,
    ev: &dyn LensEval,
) -> Result<Body, BpaError> {
    if truthy(lens.get("one_way")) {
        return Err(BpaError::with_details(
            "MODEL.LENS_REQUIRED",
            json!({"one_way": lens.get("one_way_reason")}),
        ));
    }
    let types = merged(old, new);
    let mut b = body.clone();
    for op in ops(lens).iter().rev() {
        backward(op, &mut b, &types, ev)?;
    }
    Ok(b)
}

/// The own fields of a declaration by name (the pure forms work on declarations).
pub fn fields_of(decl: &Value) -> Fields {
    decl.get("fields")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|f| (text(f, "name").to_string(), f.clone()))
        .collect()
}

fn required(f: &Value) -> bool {
    truthy(f.get("required"))
}

fn satisfies(f: &Value, v: Option<&Value>) -> bool {
    match v.filter(|v| !v.is_null()) {
        None => !required(f),
        Some(v) => values::validate_value(text(f, "type"), f.get("constraints"), v).is_ok(),
    }
}

/// Why a body does not conform to the fields of a schema version (empty when it does).
pub fn body_problems(fields: &Fields, body: &Body) -> Vec<Value> {
    let mut out = Vec::new();
    for (k, v) in body {
        if k == ARCHIVE {
            continue;
        }
        match fields.get(k) {
            None => out.push(json!({"field": k, "problem": "undeclared"})),
            Some(f) if !satisfies(f, Some(v)) => {
                out.push(json!({"field": k, "problem": "invalid"}));
            }
            Some(_) => {}
        }
    }
    for (k, f) in fields {
        if required(f) && !present(body, k) {
            out.push(json!({"field": k, "problem": "missing"}));
        }
    }
    out
}

/// Generated values of a field type (STD-CLS-062); values the constraints of the field
/// refuse are left out.
fn generated(f: &Value) -> Vec<Value> {
    let candidates: Vec<Value> = match text(f, "type") {
        "enum" => f
            .get("constraints")
            .and_then(|c| c.get("allowed_values"))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default(),
        "text" => vec![json!(""), json!("a"), json!("Zürich 1")],
        "integer" => vec![json!(0), json!(1), json!(-7), json!(9007199254740991i64)],
        "decimal" => vec![
            json!("0"),
            json!("1.5"),
            json!("-2.25"),
            json!("1000000.01"),
        ],
        "boolean" => vec![json!(true), json!(false)],
        "date" => vec![json!("1970-01-01"), json!("2026-02-28")],
        "instant" => vec![
            json!("2026-01-01T00:00:00Z"),
            json!("2026-01-01T00:00:00.000000Z"),
        ],
        "money" => vec![
            json!({"amount": "0.00", "currency": "USD"}),
            json!({"amount": "12.34", "currency": "EUR"}),
            json!({"amount": "-5", "currency": "JPY"}),
        ],
        "json" => vec![json!({}), json!({"a": [1, "b"]})],
        // 1.0-rc12 (finding LN-10): values of the remaining built-in types
        "reference" => vec![json!("ubos://acme/DataObject/generated-1")],
        "time" => vec![json!("12:30:00")],
        "duration" => vec![json!("PT1H")],
        "period" => vec![json!({"from": "2026-01-01", "to": "2026-02-01"})],
        "list" => vec![json!([])],
        "map" => vec![json!({})],
        _ => Vec::new(),
    };
    candidates
        .iter()
        .filter_map(|v| values::validate_value(text(f, "type"), f.get("constraints"), v).ok())
        .collect()
}

/// The fields of the source version a lens touches, in the order of its operations.
fn affected(lens: &Value, old: &Fields) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for op in ops(lens) {
        for p in ["from", "field", "fields"] {
            let list: Vec<&Value> = match op.get(p) {
                Some(Value::Array(a)) => a.iter().collect(),
                Some(v) => vec![v],
                None => Vec::new(),
            };
            for n in list.into_iter().filter_map(Value::as_str) {
                if old.contains_key(n) && !out.iter().any(|x| x == n) {
                    out.push(n.to_string());
                }
            }
        }
    }
    out
}

/// Bodies of the source schema version that vary each field a lens touches over the
/// generated values of its type, the other fields set to their first generated value; and
/// the fields no value could be generated for.
fn generated_bodies(lens: &Value, old: &Fields) -> Result<(Vec<Body>, Vec<String>), BpaError> {
    let mut base = Map::new();
    for (n, f) in old {
        match generated(f).into_iter().next() {
            Some(v) => {
                base.insert(n.clone(), v);
            }
            None if required(f) => return Ok((Vec::new(), vec![n.clone()])),
            None => {}
        }
    }
    let (mut out, mut seen, mut ungenerated) = (Vec::new(), BTreeSet::new(), Vec::new());
    for n in affected(lens, old) {
        let f = &old[&n];
        let mut vals: Vec<Option<Value>> = generated(f).into_iter().map(Some).collect();
        if vals.is_empty() {
            ungenerated.push(n.clone());
        }
        if !required(f) {
            vals.push(None);
        }
        for v in vals {
            let mut b = base.clone();
            match v {
                Some(v) => b.insert(n.clone(), v),
                None => b.remove(&n),
            };
            if seen.insert(canonical(&Value::Object(b.clone()))?) {
                out.push(b);
            }
        }
    }
    if !seen.contains(&canonical(&Value::Object(base.clone()))?) {
        out.insert(0, base);
    }
    Ok((out, ungenerated))
}

/// STD-CLS-062: the round trips `backward(forward(x)) = x` and the conformance of
/// `forward(x)` to the target version, for generated values and for the stored current
/// versions; failures carry the sample values.
pub fn totality(
    lens: &Value,
    old: &Fields,
    new: &Fields,
    stored: &[Body],
    ev: &dyn LensEval,
) -> Result<Value, BpaError> {
    let (generated, ungenerated) = generated_bodies(lens, old)?;
    let sample = &stored[..stored.len().min(SAMPLE)];
    let one_way = truthy(lens.get("one_way"));
    let mut failures = Vec::new();
    for (source, bodies) in [("generated", generated.as_slice()), ("stored", sample)] {
        for x in bodies {
            let mut fail = json!({"source": source, "value": x});
            let trip = || -> Result<Option<Value>, BpaError> {
                let fx = lens_forward(lens, x, old, new, ev)?;
                let problems = body_problems(new, &fx);
                if !problems.is_empty() {
                    return Ok(Some(
                        json!({"reason": "forward_invalid", "forward": fx, "problems": problems}),
                    ));
                }
                if !one_way {
                    let bx = lens_backward(lens, &fx, old, new, ev)?;
                    if canonical(&Value::Object(bx.clone()))?
                        != canonical(&Value::Object(x.clone()))?
                    {
                        return Ok(Some(
                            json!({"reason": "round_trip", "forward": fx, "backward": bx}),
                        ));
                    }
                }
                Ok(None)
            };
            let found = match trip() {
                Ok(f) => f,
                Err(e) => Some(json!({"reason": "error", "code": e.code})),
            };
            if let Some(Value::Object(f)) = found {
                for (k, v) in f {
                    fail[k] = v;
                }
                if failures.len() < MAX_FAILURES {
                    failures.push(fail);
                }
            }
        }
    }
    let mut out = json!({"total": failures.is_empty(), "generated": generated.len(),
                         "stored": sample.len(), "failures": failures});
    if !ungenerated.is_empty() {
        out["ungenerated"] = json!(ungenerated);
    }
    if generated.is_empty() && sample.is_empty() {
        // 1.0-rc12 (finding LN-10): a lens that was checked on no value is not shown total
        out["total"] = json!(false);
        out["unchecked"] = json!(true);
    }
    Ok(out)
}

fn or_empty(v: Option<&Value>) -> Value {
    match v {
        Some(v) if truthy(Some(v)) => v.clone(),
        _ => json!({}),
    }
}

fn member<'a>(d: &'a Value, k: &str) -> &'a Value {
    d.get(k).unwrap_or(&Value::Null)
}

fn without<'a>(f: &'a Value, skip: &[&str]) -> BTreeMap<&'a String, &'a Value> {
    f.as_object()
        .into_iter()
        .flatten()
        .filter(|(k, _)| !skip.contains(&k.as_str()))
        .collect()
}

fn ports(d: &Value) -> BTreeMap<String, &Value> {
    d.get("ports")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|p| (text(p, "name").to_string(), p))
        .collect()
}

/// The members of a port that say how it is presented and documented (STD-CLS-050 since
/// 1.0-rc13).
const PORT_ANNOTATIONS: [&str; 2] = ["ui", "description"];

/// The names of the parameters `new` adds to the port `old` when that is the only
/// difference and each of them is optional or has a default; otherwise `None`
/// (STD-CLS-050 since 1.0-rc12, finding LV-9).
fn optional_params_added(old: &Value, new: &Value) -> Option<Vec<String>> {
    // 1.0-rc13 (finding LV-16): the annotations of a port do not count
    const SKIP: [&str; 3] = ["params", "ui", "description"];
    if without(old, &SKIP) != without(new, &SKIP) {
        return None;
    }
    let params = |p: &Value| -> Vec<Value> {
        p.get("params")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    let (op, np) = (params(old), params(new));
    let names: Vec<&Value> = op.iter().map(|q| member(q, "name")).collect();
    let kept: Vec<Value> = np
        .iter()
        .filter(|q| names.contains(&member(q, "name")))
        .cloned()
        .collect();
    if kept != op {
        return None;
    }
    let added: Vec<&Value> = np
        .iter()
        .filter(|q| !names.contains(&member(q, "name")))
        .collect();
    if added.is_empty()
        || added
            .iter()
            .any(|q| truthy(q.get("required")) && member(q, "default").is_null())
    {
        return None;
    }
    added
        .iter()
        .map(|q| q.get("name").and_then(Value::as_str).map(str::to_string))
        .collect()
}

/// STD-CLS-050: the computed classification of a class change from the declaration `old`
/// to `new`, with the effective fields of both and the bodies of the stored current
/// versions. With a lens, constraints are checked on the stored versions mapped forward,
/// and the lens passes the totality check or the change is breaking.
pub fn classify(
    old: &Value,
    new: &Value,
    old_fields: &Fields,
    new_fields: &Fields,
    stored: &[Body],
    lens: Option<&Value>,
    ev: &dyn LensEval,
) -> Result<Value, BpaError> {
    let mut changes: Vec<Value> = Vec::new();
    let mut mapped: Vec<Body> = stored.to_vec();
    if let Some(l) = lens {
        check_lens(l)?;
        for x in mapped.iter_mut() {
            if let Ok(fx) = lens_forward(l, x, old_fields, new_fields, ev) {
                *x = fx;
            }
        }
    }
    let mut add = |change: &str, cls: &str, extra: Value| {
        let mut c = json!({"change": change, "classification": cls});
        for (k, v) in extra.as_object().into_iter().flatten() {
            c[k] = v.clone();
        }
        changes.push(c);
    };
    let names: BTreeSet<&String> = old_fields.keys().chain(new_fields.keys()).collect();
    for n in names {
        match (old_fields.get(n), new_fields.get(n)) {
            (None, Some(b)) => {
                let needs = required(b) && b.get("default").is_none_or(Value::is_null);
                add(
                    "field_added",
                    if needs { "lens_required" } else { "additive" },
                    json!({"field": n}),
                );
            }
            (Some(_), None) => add("field_removed", "lens_required", json!({"field": n})),
            (Some(a), Some(b)) => {
                if member(a, "type") != member(b, "type") {
                    add("type_changed", "lens_required", json!({"field": n}));
                } else if or_empty(a.get("constraints")) != or_empty(b.get("constraints"))
                    || required(a) != required(b)
                {
                    let bad = mapped.iter().filter(|x| !satisfies(b, x.get(n))).count();
                    let raw = stored.iter().filter(|x| !satisfies(b, x.get(n))).count();
                    if bad > 0 {
                        add(
                            "constraint_changed",
                            "breaking",
                            json!({"field": n, "violations": bad}),
                        );
                    } else if raw > 0 {
                        add(
                            "constraint_changed",
                            "lens_required",
                            json!({"field": n, "mapped": raw}),
                        );
                    } else {
                        add("constraint_changed", "additive", json!({"field": n}));
                    }
                } else if without(a, &["label", "description", "default"])
                    != without(b, &["label", "description", "default"])
                {
                    add("field_changed", "breaking", json!({"field": n}));
                } else if a != b {
                    add("annotation", "additive", json!({"field": n}));
                }
            }
            (None, None) => {}
        }
    }
    let (po, pn) = (ports(old), ports(new));
    let port_names: BTreeSet<&String> = po.keys().chain(pn.keys()).collect();
    for n in port_names {
        match (po.get(n), pn.get(n)) {
            (None, _) => add("port_added", "additive", json!({"port": n})),
            (_, None) => add("port_removed", "breaking", json!({"port": n})),
            // 1.0-rc12 (finding LV-9): parameters added to a port that a call may leave
            // out are additive; every other change of a port is breaking
            // STD-CLS-050 since 1.0-rc13 (finding LV-16; PH-3 part 5c, DEC-124 item 1a):
            // `ui` says how a user interface presents the port (label, icon, confirmation
            // text, hidden) and `description` documents it; a change of them alone changes
            // nothing for a caller and is an annotation
            (Some(a), Some(b))
                if a != b && without(a, &PORT_ANNOTATIONS) == without(b, &PORT_ANNOTATIONS) =>
            {
                add("annotation", "additive", json!({"port": n}));
            }
            (Some(a), Some(b)) if a != b => match optional_params_added(a, b) {
                Some(added) => add(
                    "port_params_added",
                    "additive",
                    json!({"port": n, "params": added}),
                ),
                None => add("port_changed", "breaking", json!({"port": n})),
            },
            _ => {}
        }
    }
    const STRUCTURE: [&str; 4] = ["kind", "parent", "namespace", "abstract"];
    for m in STRUCTURE {
        if member(old, m) != member(new, m) {
            add(&format!("{m}_changed"), "breaking", json!({}));
        }
    }
    let keys = |d: &Value| -> Vec<String> {
        d.as_object()
            .into_iter()
            .flatten()
            .map(|(k, _)| k.clone())
            .collect()
    };
    let rest: BTreeSet<String> = keys(old).into_iter().chain(keys(new)).collect();
    for k in rest {
        let skip = STRUCTURE.contains(&k.as_str())
            || ["fields", "ports", "schema_version", "name"].contains(&k.as_str());
        if skip || member(old, &k) == member(new, &k) {
            continue;
        }
        if ANNOTATIONS.contains(&k.as_str()) {
            add("annotation", "additive", json!({"member": k}));
        } else {
            add("member_changed", "breaking", json!({"member": k}));
        }
    }
    let level = changes
        .iter()
        .map(|c| {
            ORDER
                .iter()
                .position(|o| c["classification"] == *o)
                .unwrap_or(0)
        })
        .max()
        .unwrap_or(0);
    let mut out = json!({"classification": ORDER[level], "changes": changes});
    if let Some(l) = lens
        && level < 2
    {
        let t = totality(l, old_fields, new_fields, stored, ev)?;
        if t["total"] != json!(true) {
            out["classification"] = json!("breaking");
        }
        out["totality"] = t;
    }
    Ok(out)
}

fn bodies(v: Option<&Value>) -> Vec<Body> {
    v.and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|b| b.as_object().cloned().unwrap_or_default())
        .collect()
}

fn decl_fields(i: &Value, k: &str) -> Fields {
    i.get(k).map(fields_of).unwrap_or_default()
}

/// `classify_change {from, to, stored, lens}`: the pure form of STD-CLS-050 over the own
/// fields of two class declarations.
pub fn classify_change(i: &Value, ev: &dyn LensEval) -> Result<Value, BpaError> {
    let (Some(old), Some(new)) = (
        i.get("from").filter(|v| v.is_object()),
        i.get("to").filter(|v| v.is_object()),
    ) else {
        return Err(incomplete("from and to are class declarations".into()));
    };
    classify(
        old,
        new,
        &fields_of(old),
        &fields_of(new),
        &bodies(i.get("stored")),
        i.get("lens").filter(|l| !l.is_null()),
        ev,
    )
}

/// `apply_lens {lens, from, to, body, direction}`: the pure form of STD-CLS-061 for one
/// lens.
pub fn apply_lens(i: &Value, ev: &dyn LensEval) -> Result<Value, BpaError> {
    let lens = i.get("lens").unwrap_or(&Value::Null);
    check_lens(lens)?;
    let (old, new) = (decl_fields(i, "from"), decl_fields(i, "to"));
    let body = i
        .get("body")
        .and_then(Value::as_object)
        .ok_or_else(|| invalid("body is a map"))?;
    let out = match i.get("direction").map(|d| d.as_str().unwrap_or_default()) {
        None | Some("forward") => lens_forward(lens, body, &old, &new, ev)?,
        Some("backward") => lens_backward(lens, body, &old, &new, ev)?,
        Some(_) => return Err(invalid("direction is forward or backward")),
    };
    Ok(json!({"body": out}))
}

/// `check_lens {lens, from, to, stored}`: the pure form of STD-CLS-062.
pub fn lens_check(i: &Value, ev: &dyn LensEval) -> Result<Value, BpaError> {
    let lens = i.get("lens").unwrap_or(&Value::Null);
    check_lens(lens)?;
    totality(
        lens,
        &decl_fields(i, "from"),
        &decl_fields(i, "to"),
        &bodies(i.get("stored")),
        ev,
    )
}

//! Decision tables (STD-LGS-040, BPA 1.0-rc8; DSN-DVM-722, -723; FR-RULE-041, -042): the
//! compiler of a `DAT-DecisionTable`, the evaluation under the hit policies `unique`,
//! `first`, `priority` and `collect` (with `sum`, `min`, `max`, `count`), and the authoring
//! check for gaps and hit-policy overlaps over the representative values of the enumerable
//! and range-based inputs. Pure: the table objects and their versions at a coordinate are
//! the kernel's (`ubos-dvm`). The reference semantics are those of the oracle
//! `standard/tools/bpa/tables.py`.
//!
//! A compiled table holds its columns, its rows aligned with the input columns and the
//! static type of `params`; a condition cell is parsed and type-checked once, when an
//! evaluation first reaches it (as the oracle, which evaluates a row column by column and
//! stops at the first condition that does not hold), and equal conditions of a column are
//! evaluated once per evaluation.

use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::OnceLock;
use ubos_expr::{Env, Evaluator, Node, Ty, Val, field_type, from_json};
use ubos_model::types::BpaError;
use ubos_model::types::decimal::{Decimal, Rounding};
use ubos_model::types::time::parse_date;
use ubos_model::types::values::{minor_unit, validate_value};

/// The genesis class of decision tables (STD-LGS-040).
pub const TABLE_CLASS: &str = "DecisionTable";
/// The largest number of input combinations the authoring check evaluates.
pub const MAX_POINTS: usize = 10_000;
/// The cell that matches any value.
pub const ANY: &str = "-";

/// The hit policy of a table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitPolicy {
    /// Exactly one row matches.
    Unique,
    /// The first matching row in row order.
    First,
    /// The matching row of the highest priority; the first of equal priorities.
    Priority,
    /// Every matching row, in row order.
    Collect,
}

impl HitPolicy {
    fn parse(name: &str) -> Option<HitPolicy> {
        Some(match name {
            "unique" => HitPolicy::Unique,
            "first" => HitPolicy::First,
            "priority" => HitPolicy::Priority,
            "collect" => HitPolicy::Collect,
            _ => return None,
        })
    }

    /// The name of the policy.
    pub fn name(self) -> &'static str {
        match self {
            HitPolicy::Unique => "unique",
            HitPolicy::First => "first",
            HitPolicy::Priority => "priority",
            HitPolicy::Collect => "collect",
        }
    }
}

/// The aggregator of a `collect` table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aggregator {
    /// The sum of each numeric output.
    Sum,
    /// The smallest value of each numeric output.
    Min,
    /// The largest value of each numeric output.
    Max,
    /// The number of matching rows, as `{count}`.
    Count,
}

impl Aggregator {
    fn parse(name: &str) -> Option<Aggregator> {
        Some(match name {
            "sum" => Aggregator::Sum,
            "min" => Aggregator::Min,
            "max" => Aggregator::Max,
            "count" => Aggregator::Count,
            _ => return None,
        })
    }
}

/// An input or output column: `{name, type, constraints}`.
#[derive(Debug, Clone)]
pub struct Column {
    /// The column name.
    pub name: String,
    /// The value type.
    pub type_name: String,
    /// The constraints of the type, when given.
    pub constraints: Option<Value>,
}

/// A condition cell: an L1 boolean over `params`, compiled on first use.
#[derive(Debug)]
pub struct Cell {
    /// The condition as written.
    pub text: Value,
    compiled: OnceLock<Result<(Node, Env), BpaError>>,
}

/// A row: its condition cells aligned with the input columns (`None` matches any value),
/// its outputs and its priority.
#[derive(Debug)]
pub struct Row {
    /// The cells, one per input column.
    pub cells: Vec<Option<Cell>>,
    /// The outputs as declared.
    pub then: Map<String, Value>,
    /// The priority (tables of the `priority` policy).
    pub priority: Option<i64>,
}

/// A compiled decision table.
#[derive(Debug)]
pub struct DecisionTable {
    /// The input columns.
    pub inputs: Vec<Column>,
    /// The output columns.
    pub outputs: Vec<Column>,
    /// The rows in order.
    pub rows: Vec<Row>,
    /// The hit policy.
    pub hit_policy: HitPolicy,
    /// The aggregator of a `collect` table.
    pub aggregator: Option<Aggregator>,
    /// The static type of `params`: the inputs.
    params: Ty,
}

/// The result of an evaluation (STD-LGS-040): the outputs and the indexes of the rows that
/// decided.
#[derive(Debug, Clone, PartialEq)]
pub struct Decision {
    /// The outputs: a map, or the list of the maps of the matching rows for `collect`
    /// without an aggregator.
    pub outputs: Value,
    /// The indexes of the rows that decided.
    pub rows: Vec<usize>,
}

impl Decision {
    /// `{outputs, rows}`.
    pub fn to_json(&self) -> Value {
        json!({"outputs": self.outputs, "rows": self.rows})
    }
}

/// An overlap the hit policy forbids: the input combination and the rows that match it.
#[derive(Debug, Clone, PartialEq)]
pub struct Overlap {
    /// The input combination.
    pub point: Map<String, Value>,
    /// The rows that match it (of the top priority, for `priority`).
    pub rows: Vec<usize>,
}

/// The result of the authoring check (FR-RULE-042).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TableCheck {
    /// Input combinations no row matches (counter-examples; not for `collect`).
    pub gaps: Vec<Map<String, Value>>,
    /// Input combinations several rows match against the hit policy.
    pub overlaps: Vec<Overlap>,
    /// Inputs that are neither enumerable nor ranges, or all inputs when there are more
    /// than [`MAX_POINTS`] combinations.
    pub unchecked: Vec<String>,
    /// The number of combinations evaluated.
    pub points: usize,
}

impl TableCheck {
    /// `{gaps, overlaps, unchecked, points}`.
    pub fn to_json(&self) -> Value {
        json!({
            "gaps": self.gaps,
            "overlaps": self.overlaps.iter().map(|o| json!({"point": o.point, "rows": o.rows})).collect::<Vec<_>>(),
            "unchecked": self.unchecked,
            "points": self.points,
        })
    }

    /// True when the check found neither a gap nor an overlap.
    pub fn is_clean(&self) -> bool {
        self.gaps.is_empty() && self.overlaps.is_empty()
    }
}

fn incomplete(what: &str) -> BpaError {
    BpaError::new("MODEL.DECLARATION_INCOMPLETE", what)
}

fn invalid(what: &str) -> BpaError {
    BpaError::new("MODEL.INVALID_VALUE", what)
}

fn columns(t: &Value, member: &str) -> Result<Vec<Column>, BpaError> {
    let what = || incomplete(&format!("{member} are {{name, type}} items"));
    let list = t[member]
        .as_array()
        .filter(|l| !l.is_empty())
        .ok_or_else(what)?;
    let mut out: Vec<Column> = Vec::new();
    for f in list {
        let (Some(name), Some(type_name)) = (
            f.get("name").and_then(Value::as_str),
            f.get("type").and_then(Value::as_str),
        ) else {
            return Err(what());
        };
        out.push(Column {
            name: name.to_string(),
            type_name: type_name.to_string(),
            constraints: f.get("constraints").filter(|c| !c.is_null()).cloned(),
        });
    }
    let names: BTreeSet<&str> = out.iter().map(|c| c.name.as_str()).collect();
    if names.len() != out.len() {
        return Err(invalid(&format!("{member} have unique names")));
    }
    Ok(out)
}

/// Python's falsy values, for `r.get('when') or {}`.
fn falsy(v: &Value) -> bool {
    match v {
        Value::Null => true,
        Value::Bool(b) => !b,
        Value::Number(n) => n.as_f64() == Some(0.0),
        Value::String(s) => s.is_empty(),
        Value::Array(a) => a.is_empty(),
        Value::Object(m) => m.is_empty(),
    }
}

impl DecisionTable {
    /// Compile a `DAT-DecisionTable` (the body of a `DecisionTable` version): its members
    /// are checked, the outputs of every row validated against their types.
    pub fn compile(t: &Value) -> Result<DecisionTable, BpaError> {
        if !t.is_object() {
            return Err(incomplete("a decision table is a map"));
        }
        for k in ["inputs", "outputs", "rows", "hit_policy"] {
            if t.get(k).is_none_or(Value::is_null) {
                return Err(incomplete(&format!("decision table member {k}")));
            }
        }
        let hit_policy = t["hit_policy"]
            .as_str()
            .and_then(HitPolicy::parse)
            .ok_or_else(|| invalid("hit_policy is unique, first, priority or collect"))?;
        let aggregator = match t.get("aggregator").filter(|a| !a.is_null()) {
            None => None,
            Some(a) => Some(
                a.as_str()
                    .and_then(Aggregator::parse)
                    .filter(|_| hit_policy == HitPolicy::Collect)
                    .ok_or_else(|| {
                        invalid("an aggregator (sum, min, max, count) goes with collect")
                    })?,
            ),
        };
        let inputs = columns(t, "inputs")?;
        let outputs = columns(t, "outputs")?;
        if matches!(
            aggregator,
            Some(Aggregator::Sum | Aggregator::Min | Aggregator::Max)
        ) && outputs
            .iter()
            .any(|o| !matches!(o.type_name.as_str(), "integer" | "decimal" | "money"))
        {
            return Err(invalid("sum, min and max aggregate numeric outputs"));
        }
        let list = t["rows"].as_array().ok_or_else(|| incomplete("rows"))?;
        let mut rows: Vec<Row> = Vec::new();
        for r in list {
            let Some(then) = r.get("then").and_then(Value::as_object) else {
                return Err(incomplete("a row is {when, then, priority}"));
            };
            let empty = Map::new();
            let when = match r.get("when") {
                Some(w) if !falsy(w) => w
                    .as_object()
                    .ok_or_else(|| invalid("a row condition names an input"))?,
                _ => &empty,
            };
            if when.keys().any(|k| !inputs.iter().any(|f| &f.name == k)) {
                return Err(invalid("a row condition names an input"));
            }
            if then.keys().any(|k| !outputs.iter().any(|f| &f.name == k))
                || outputs.iter().any(|f| !then.contains_key(&f.name))
            {
                return Err(invalid("a row gives every output"));
            }
            for (k, v) in then {
                let o = outputs.iter().find(|f| &f.name == k).expect("checked");
                validate_value(&o.type_name, o.constraints.as_ref(), v)?;
            }
            let priority = r.get("priority").and_then(Value::as_i64);
            if hit_policy == HitPolicy::Priority && priority.is_none() {
                return Err(incomplete("rows of a priority table have a priority"));
            }
            let cells = inputs
                .iter()
                .map(|f| {
                    when.get(&f.name)
                        .filter(|c| !c.is_null() && c.as_str() != Some(ANY))
                        .map(|c| Cell {
                            text: c.clone(),
                            compiled: OnceLock::new(),
                        })
                })
                .collect();
            rows.push(Row {
                cells,
                then: then.clone(),
                priority,
            });
        }
        let custom = BTreeMap::new();
        let params = Ty::Obj(
            inputs
                .iter()
                .map(|f| {
                    (
                        f.name.clone(),
                        field_type(
                            &json!({"type": f.type_name, "constraints": f.constraints}),
                            &custom,
                        ),
                    )
                })
                .collect(),
        );
        Ok(DecisionTable {
            inputs,
            outputs,
            rows,
            hit_policy,
            aggregator,
            params,
        })
    }

    fn compiled<'a>(&self, cell: &'a Cell) -> Result<&'a (Node, Env), BpaError> {
        cell.compiled
            .get_or_init(|| {
                let ast = ubos_expr::parse(&cell.text)?;
                let mut env = Env::new(None, Some(self.params.clone()), None, None);
                let ty = ubos_expr::check(&ast, &mut env)?;
                if !matches!(ty, ubos_expr::Ty::Boolean | ubos_expr::Ty::Any) {
                    return Err(BpaError::with_details(
                        "LOGIC.TYPE_ERROR",
                        json!({"position": 0, "message": "a condition is an L1 boolean"}),
                    ));
                }
                Ok((ast, env))
            })
            .as_ref()
            .map_err(Clone::clone)
    }

    /// Parse and type-check every condition cell (the declaration check of the kernel's
    /// commit, DSN-DVM-722): the first cell that is not an L1 expression over `params`
    /// fails.
    pub fn check_cells(&self) -> Result<(), BpaError> {
        for r in &self.rows {
            for c in r.cells.iter().flatten() {
                self.compiled(c)?;
            }
        }
        Ok(())
    }

    /// The inputs validated against their declared types, as canonical values: a missing
    /// input is `MODEL.DECLARATION_INCOMPLETE`, an undeclared one `MODEL.INVALID_VALUE`.
    pub fn check_inputs(&self, inputs: &Value) -> Result<Map<String, Value>, BpaError> {
        let Some(given) = inputs.as_object() else {
            return Err(invalid("inputs are a map"));
        };
        let mut out = Map::new();
        for f in &self.inputs {
            let Some(v) = given.get(&f.name).filter(|v| !v.is_null()) else {
                return Err(incomplete(&format!("input {}", f.name)));
            };
            out.insert(
                f.name.clone(),
                validate_value(&f.type_name, f.constraints.as_ref(), v)?,
            );
        }
        if given.keys().any(|k| !out.contains_key(k)) {
            return Err(invalid("unknown input"));
        }
        Ok(out)
    }

    /// The indexes of the rows whose conditions all hold on the inputs, in row order. A
    /// condition that is not an L1 boolean is `RULE.PARSE_ERROR`.
    pub fn matching_rows(&self, inputs: &Map<String, Value>) -> Result<Vec<usize>, BpaError> {
        let params = from_json(&self.params, &Value::Object(inputs.clone()));
        let ctx = from_json(&ubos_expr::check::ctx_type(), &json!({}));
        let mut cache: HashMap<(usize, &Value), bool> = HashMap::new();
        let mut out = Vec::new();
        'rows: for (n, r) in self.rows.iter().enumerate() {
            for (col, cell) in r.cells.iter().enumerate() {
                let Some(cell) = cell else { continue };
                let holds = match cache.get(&(col, &cell.text)) {
                    Some(b) => *b,
                    None => {
                        let (ast, env) = self.compiled(cell)?;
                        let mut ev = Evaluator::new(env);
                        ev.ctx = ctx.clone();
                        ev.params = Some(params.clone());
                        let Val::Bool(b) = ev.eval(ast)? else {
                            return Err(BpaError::new(
                                "RULE.PARSE_ERROR",
                                "a condition is an L1 boolean",
                            ));
                        };
                        cache.insert((col, &cell.text), b);
                        b
                    }
                };
                if !holds {
                    continue 'rows;
                }
            }
            out.push(n);
        }
        Ok(out)
    }

    /// STD-LGS-040: evaluate the table on typed inputs under its hit policy. Without a
    /// matching row `unique`, `first` and `priority` fail with `RULE.NO_MATCH` (details
    /// `{inputs}`); several matching rows of a `unique` table fail with
    /// `RULE.MULTIPLE_MATCH` (details `{rows}`; DSN-DVM-723).
    pub fn evaluate(&self, inputs: &Value) -> Result<Decision, BpaError> {
        let inputs = self.check_inputs(inputs)?;
        let rows = self.matching_rows(&inputs)?;
        let then = |n: usize| Value::Object(self.rows[n].then.clone());
        if self.hit_policy != HitPolicy::Collect && rows.is_empty() {
            let mut e = BpaError::with_details("RULE.NO_MATCH", json!({"inputs": inputs}));
            e.message = "no row matches the inputs".into();
            return Err(e);
        }
        match self.hit_policy {
            HitPolicy::Unique => {
                if rows.len() > 1 {
                    let mut e =
                        BpaError::with_details("RULE.MULTIPLE_MATCH", json!({"rows": rows}));
                    e.message = "several rows of a unique table match".into();
                    return Err(e);
                }
                Ok(Decision {
                    outputs: then(rows[0]),
                    rows,
                })
            }
            HitPolicy::First => Ok(Decision {
                outputs: then(rows[0]),
                rows: vec![rows[0]],
            }),
            HitPolicy::Priority => {
                let best = self.top_priority(&rows)[0];
                Ok(Decision {
                    outputs: then(best),
                    rows: vec![best],
                })
            }
            HitPolicy::Collect => {
                let outputs = match self.aggregator {
                    None => Value::Array(rows.iter().map(|n| then(*n)).collect()),
                    Some(Aggregator::Count) => json!({"count": rows.len()}),
                    Some(agg) => self.aggregate(agg, &rows)?,
                };
                Ok(Decision { outputs, rows })
            }
        }
    }

    /// The rows of the highest priority among `rows`, in row order.
    fn top_priority(&self, rows: &[usize]) -> Vec<usize> {
        let p = |n: &usize| self.rows[*n].priority.unwrap_or(0);
        let top = rows.iter().map(p).max().unwrap_or(0);
        rows.iter().filter(|n| p(n) == top).copied().collect()
    }

    fn aggregate(&self, agg: Aggregator, rows: &[usize]) -> Result<Value, BpaError> {
        let mut out = Map::new();
        for f in &self.outputs {
            if rows.is_empty() {
                out.insert(f.name.clone(), Value::Null);
                continue;
            }
            let mut currencies: BTreeSet<String> = BTreeSet::new();
            let mut nums: Vec<Decimal> = Vec::new();
            for n in rows {
                let v = &self.rows[*n].then[&f.name];
                let (cur, text) = match v {
                    Value::Object(m) => (
                        m.get("currency")
                            .and_then(Value::as_str)
                            .unwrap_or_default(),
                        m.get("amount")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_string(),
                    ),
                    Value::String(s) => ("", s.clone()),
                    Value::Number(x) => ("", x.to_string()),
                    _ => return Err(invalid("an aggregated output is a number")),
                };
                currencies.insert(cur.to_string());
                nums.push(Decimal::parse(&text)?);
            }
            if currencies.len() > 1 {
                return Err(BpaError::new(
                    "MODEL.CURRENCY_MISMATCH",
                    "an aggregator over several currencies",
                ));
            }
            let r = match agg {
                Aggregator::Sum => nums.iter().skip(1).fold(nums[0].clone(), |a, b| a.add(b)),
                Aggregator::Min => nums.iter().min().expect("rows").clone(),
                _ => nums.iter().max().expect("rows").clone(),
            };
            let v = match f.type_name.as_str() {
                "money" => {
                    let c = currencies.pop_first().unwrap_or_default();
                    let scale = minor_unit(&c).ok_or_else(|| invalid("unknown currency"))?;
                    json!({"amount": r.format(Some(scale)), "currency": c})
                }
                "integer" => json!(
                    truncated(&r)
                        .parse::<i64>()
                        .map_err(|_| invalid("an integer output out of range"))?
                ),
                _ => json!(r.format(None)),
            };
            out.insert(f.name.clone(), v);
        }
        Ok(Value::Object(out))
    }

    /// FR-RULE-042: the gaps (input combinations no row matches) and the overlaps the hit
    /// policy forbids, over the representative values of the enumerable and range-based
    /// inputs; other inputs, or more than [`MAX_POINTS`] combinations, are `unchecked`.
    pub fn check(&self) -> Result<TableCheck, BpaError> {
        let mut axes: Vec<(&str, Vec<Value>)> = Vec::new();
        let mut unchecked: Vec<String> = Vec::new();
        for (col, f) in self.inputs.iter().enumerate() {
            match self.points(col, f)? {
                Some(pts) if !pts.is_empty() => axes.push((&f.name, pts)),
                _ => unchecked.push(f.name.clone()),
            }
        }
        if !unchecked.is_empty() {
            return Ok(TableCheck {
                unchecked,
                ..TableCheck::default()
            });
        }
        let total = axes
            .iter()
            .try_fold(1usize, |n, (_, p)| n.checked_mul(p.len()))
            .filter(|n| *n <= MAX_POINTS);
        let Some(total) = total else {
            return Ok(TableCheck {
                unchecked: axes.iter().map(|(n, _)| n.to_string()).collect(),
                ..TableCheck::default()
            });
        };
        let mut out = TableCheck {
            points: total,
            ..TableCheck::default()
        };
        // the product of the axes, the last input varying fastest
        let mut at = vec![0usize; axes.len()];
        for _ in 0..total {
            let point: Map<String, Value> = axes
                .iter()
                .zip(&at)
                .map(|((n, pts), i)| (n.to_string(), pts[*i].clone()))
                .collect();
            let rows = self.matching_rows(&point)?;
            if rows.is_empty() && self.hit_policy != HitPolicy::Collect {
                out.gaps.push(point);
            } else if rows.len() > 1 {
                match self.hit_policy {
                    HitPolicy::Unique => out.overlaps.push(Overlap { point, rows }),
                    HitPolicy::Priority => {
                        let tied = self.top_priority(&rows);
                        if tied.len() > 1 {
                            out.overlaps.push(Overlap { point, rows: tied });
                        }
                    }
                    _ => {}
                }
            }
            for i in (0..at.len()).rev() {
                at[i] += 1;
                if at[i] < axes[i].1.len() {
                    break;
                }
                at[i] = 0;
            }
        }
        Ok(out)
    }

    /// The representative values of an input: its domain when enumerable, the literals its
    /// conditions compare it with and the values around and between them when range-based;
    /// `None` otherwise.
    fn points(&self, col: usize, f: &Column) -> Result<Option<Vec<Value>>, BpaError> {
        let typ = f.type_name.as_str();
        match typ {
            "boolean" => return Ok(Some(vec![json!(true), json!(false)])),
            "enum" => {
                return Ok(Some(
                    f.constraints
                        .as_ref()
                        .and_then(|c| c.get("allowed_values"))
                        .and_then(Value::as_array)
                        .cloned()
                        .unwrap_or_default(),
                ));
            }
            "integer" | "decimal" | "date" => {}
            _ => return Ok(None),
        }
        let mut lits: Vec<Val> = Vec::new();
        for r in &self.rows {
            if let Some(cell) = &r.cells[col] {
                literals(&ubos_expr::parse(&cell.text)?, &f.name, &mut lits);
            }
        }
        if typ == "date" {
            let ds: BTreeSet<_> = lits
                .iter()
                .filter_map(|v| match v {
                    Val::Date(d) => Some(*d),
                    Val::Text(s) => parse_date(s).ok(),
                    _ => None,
                })
                .collect();
            if ds.is_empty() {
                return Ok(Some(vec![json!("2000-01-01")]));
            }
            let mut pts = BTreeSet::new();
            for d in &ds {
                pts.extend(d.pred_opt());
                pts.insert(*d);
                pts.extend(d.succ_opt());
            }
            return Ok(Some(pts.iter().map(|d| json!(d.to_string())).collect()));
        }
        let cs: BTreeSet<Decimal> = lits
            .iter()
            .filter_map(|v| match v {
                Val::Int(n) => Decimal::parse(&n.to_string()).ok(),
                Val::Dec(d) => Some(d.clone()),
                Val::Text(s) => Decimal::parse(s).ok(),
                _ => None,
            })
            .collect();
        let integer = typ == "integer";
        if cs.is_empty() {
            return Ok(Some(vec![if integer { json!(0) } else { json!("0") }]));
        }
        let step = Decimal::parse(if integer { "1" } else { "0.01" })?;
        let two = Decimal::parse("2")?;
        let mut pts: BTreeSet<Decimal> = BTreeSet::new();
        for c in &cs {
            pts.insert(c.sub(&step));
            pts.insert(c.clone());
            pts.insert(c.add(&step));
        }
        for (a, b) in cs.iter().zip(cs.iter().skip(1)) {
            let sum = a.add(b);
            pts.insert(if integer {
                Decimal::parse(&truncated(&sum.div(
                    &two,
                    sum.scale() + 1,
                    Rounding::HalfEven,
                )?))?
            } else {
                sum.div(&two, sum.scale() + 1, Rounding::HalfEven)?
            });
        }
        pts.into_iter()
            .map(|p| {
                if integer {
                    truncated(&p)
                        .parse::<i64>()
                        .map(|n| json!(n))
                        .map_err(|_| invalid("an integer literal out of range"))
                } else {
                    Ok(json!(p.format(None)))
                }
            })
            .collect::<Result<Vec<_>, _>>()
            .map(Some)
    }
}

/// The integer part of a decimal (towards zero), as text.
fn truncated(d: &Decimal) -> String {
    let text = d.format(None);
    let int = text.split('.').next().unwrap_or_default();
    if int == "-0" { "0".into() } else { int.into() }
}

/// The literal of a node: a literal, `date(y, m, d)` with integer literals (BPA 1.0-rc10)
/// or a negated numeric literal.
fn literal(node: &Node) -> Option<Val> {
    match node {
        Node::Lit(_, v, _) if !v.is_null() => Some(v.clone()),
        Node::Call(_, name, args) if name == "date" && args.len() == 3 => {
            let part = |n: &Node| match n {
                Node::Lit(_, Val::Int(v), _) => Some(*v),
                _ => None,
            };
            let (y, m, d) = (part(&args[0])?, part(&args[1])?, part(&args[2])?);
            parse_date(&format!("{y:04}-{m:02}-{d:02}"))
                .ok()
                .map(Val::Date)
        }
        Node::Neg(_, x) => match x.as_ref() {
            Node::Lit(_, Val::Int(n), _) => Some(Val::Int(-n)),
            Node::Lit(_, Val::Dec(d), _) => Some(Val::Dec(d.neg())),
            _ => None,
        },
        _ => None,
    }
}

/// The literals a condition compares `params.<name>` with (`==`, `!=`, `<`, `<=`, `>`, `>=`
/// on either side, and the items of `in [...]`).
fn literals(node: &Node, name: &str, out: &mut Vec<Val>) {
    let is_input = |n: &Node, params_only: bool| {
        matches!(n, Node::Member(_, obj, member, _) if member == name
            && (!params_only || matches!(obj.as_ref(), Node::Path(_, p) if p == "params")))
    };
    match node {
        Node::Cmp(_, _, a, b) => {
            for (x, y) in [(a, b), (b, a)] {
                if is_input(x, true) {
                    out.extend(literal(y));
                }
            }
        }
        Node::In(_, a, b) if is_input(a, false) => {
            if let Node::List(_, items) = b.as_ref() {
                out.extend(items.iter().filter_map(literal));
            }
        }
        _ => {}
    }
    let mut walk = |n: &Node| literals(n, name, out);
    match node {
        Node::Lit(..) | Node::Path(..) => {}
        Node::List(_, items) | Node::Call(_, _, items) => items.iter().for_each(walk),
        Node::Map(_, members) => members.iter().for_each(|(_, x)| walk(x)),
        Node::Member(_, a, _, _)
        | Node::Neg(_, a)
        | Node::IsNull(_, a, _)
        | Node::Matches(_, a, _)
        | Node::Not(_, a) => walk(a),
        Node::Index(_, a, b)
        | Node::Arith(_, _, a, b)
        | Node::Cmp(_, _, a, b)
        | Node::In(_, a, b)
        | Node::And(_, a, b)
        | Node::Or(_, a, b)
        | Node::Lambda(_, _, a, _, b) => {
            walk(a);
            walk(b);
        }
        Node::Cond(_, a, b, c) => {
            walk(a);
            walk(b);
            walk(c);
        }
    }
}

/// The compiled tables by version hash (DSN-DVM-722: a table version is compiled once).
#[derive(Debug, Default)]
pub struct TableCache {
    tables: HashMap<String, std::sync::Arc<DecisionTable>>,
}

impl TableCache {
    /// The compiled table of a version, compiling the body `fetch` returns when it is not
    /// cached.
    pub fn table(
        &mut self,
        version: &str,
        fetch: impl FnOnce() -> Result<Value, BpaError>,
    ) -> Result<std::sync::Arc<DecisionTable>, BpaError> {
        if let Some(t) = self.tables.get(version) {
            return Ok(t.clone());
        }
        let t = std::sync::Arc::new(DecisionTable::compile(&fetch()?)?);
        self.tables.insert(version.to_string(), t.clone());
        Ok(t)
    }

    /// Number of compiled tables held.
    pub fn len(&self) -> usize {
        self.tables.len()
    }

    /// True when nothing is cached.
    pub fn is_empty(&self) -> bool {
        self.tables.is_empty()
    }
}

/// `evaluate` of a table body: compile, then evaluate (the adapter path without a cache).
pub fn evaluate(table: &Value, inputs: &Value) -> Result<Decision, BpaError> {
    DecisionTable::compile(table)?.evaluate(inputs)
}

/// `check_table` (STD-CONF-005): the authoring check of a table body.
pub fn check_table(table: &Value) -> Result<TableCheck, BpaError> {
    DecisionTable::compile(table)?.check()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fee_tiers() -> Value {
        json!({
            "name": "fee-tiers", "description": "fee-tiers", "hit_policy": "first",
            "inputs": [{"name": "amount", "type": "decimal"}],
            "outputs": [{"name": "tier", "type": "text"}, {"name": "fee", "type": "decimal"}],
            "rows": [
                {"when": {"amount": "params.amount < 1000"}, "then": {"tier": "small", "fee": "5.00"}},
                {"when": {"amount": "params.amount < 10000"}, "then": {"tier": "medium", "fee": "20.00"}},
                {"when": {"amount": "-"}, "then": {"tier": "large", "fee": "50.00"}},
            ],
        })
    }

    fn rated(policy: &str, rows: Value) -> Value {
        json!({
            "name": "t", "description": "t", "hit_policy": policy,
            "inputs": [{"name": "rating", "type": "integer"}],
            "outputs": [{"name": "limit", "type": "decimal"}],
            "rows": rows,
        })
    }

    fn overlapping(policy: &str) -> Value {
        rated(
            policy,
            json!([
                {"priority": 1, "when": {"rating": "params.rating >= 3"}, "then": {"limit": "1"}},
                {"priority": 5, "when": {"rating": "params.rating >= 4"}, "then": {"limit": "2"}},
            ]),
        )
    }

    fn bonus(aggregator: Option<&str>) -> Value {
        let mut t = json!({
            "name": "bonus", "description": "bonus", "hit_policy": "collect",
            "inputs": [{"name": "code", "type": "text"}],
            "outputs": [{"name": "points", "type": "integer"}],
            "rows": [
                {"when": {"code": "starts_with(params.code, \"A\")"}, "then": {"points": 10}},
                {"when": {"code": "ends_with(params.code, \"9\")"}, "then": {"points": 5}},
                {"when": {"code": "params.code == \"Z\""}, "then": {"points": 1}},
            ],
        });
        if let Some(a) = aggregator {
            t["aggregator"] = json!(a);
        }
        t
    }

    fn code(t: &Value, inputs: Value) -> &'static str {
        evaluate(t, &inputs).expect_err("fails").code
    }

    #[test]
    fn first_chooses_the_tier_at_each_boundary() {
        // FR-RULE-041 acceptance 1
        let t = DecisionTable::compile(&fee_tiers()).unwrap();
        for (amount, tier, row) in [
            ("0", "small", 0),
            ("999.99", "small", 0),
            ("1000", "medium", 1),
            ("9999.99", "medium", 1),
            ("10000", "large", 2),
        ] {
            let d = t.evaluate(&json!({"amount": amount})).unwrap();
            assert_eq!(d.outputs["tier"], json!(tier), "{amount}");
            assert_eq!(d.rows, vec![row]);
        }
    }

    #[test]
    fn unique_fails_without_a_match_and_with_several() {
        let t = overlapping("unique");
        let e = evaluate(&t, &json!({"rating": 1})).unwrap_err();
        assert_eq!(e.code, "RULE.NO_MATCH");
        // DSN-DVM-723 acceptance 1: the input values are in the error
        assert_eq!(e.details, Some(json!({"inputs": {"rating": 1}})));
        let e = evaluate(&t, &json!({"rating": 5})).unwrap_err();
        assert_eq!(e.code, "RULE.MULTIPLE_MATCH");
        assert_eq!(e.details, Some(json!({"rows": [0, 1]})));
        let d = evaluate(&t, &json!({"rating": 3})).unwrap();
        assert_eq!(d.to_json(), json!({"outputs": {"limit": "1"}, "rows": [0]}));
    }

    #[test]
    fn first_and_priority_fail_without_a_match() {
        assert_eq!(
            code(&overlapping("first"), json!({"rating": 1})),
            "RULE.NO_MATCH"
        );
        assert_eq!(
            code(&overlapping("priority"), json!({"rating": 1})),
            "RULE.NO_MATCH"
        );
    }

    #[test]
    fn priority_takes_the_highest_and_the_first_of_equals() {
        let d = evaluate(&overlapping("priority"), &json!({"rating": 5})).unwrap();
        assert_eq!(d.to_json(), json!({"outputs": {"limit": "2"}, "rows": [1]}));
        let tie = rated(
            "priority",
            json!([
                {"priority": 2, "when": {"rating": "params.rating >= 3"}, "then": {"limit": "1"}},
                {"priority": 2, "when": {"rating": "params.rating >= 4"}, "then": {"limit": "2"}},
            ]),
        );
        let d = evaluate(&tie, &json!({"rating": 5})).unwrap();
        assert_eq!(d.rows, vec![0]);
        let e = evaluate(
            &rated("priority", json!([{"then": {"limit": "1"}}])),
            &json!({"rating": 1}),
        );
        assert_eq!(e.unwrap_err().code, "MODEL.DECLARATION_INCOMPLETE");
    }

    #[test]
    fn collect_lists_or_aggregates_the_matching_rows() {
        let d = evaluate(&bonus(None), &json!({"code": "A19"})).unwrap();
        assert_eq!(
            d.to_json(),
            json!({"outputs": [{"points": 10}, {"points": 5}], "rows": [0, 1]})
        );
        let none = evaluate(&bonus(None), &json!({"code": "B"})).unwrap();
        assert_eq!(none.to_json(), json!({"outputs": [], "rows": []}));
        for (agg, expected) in [
            ("sum", json!({"points": 15})),
            ("min", json!({"points": 5})),
            ("max", json!({"points": 10})),
            ("count", json!({"count": 2})),
        ] {
            let d = evaluate(&bonus(Some(agg)), &json!({"code": "A19"})).unwrap();
            assert_eq!(d.outputs, expected, "{agg}");
            assert_eq!(d.rows, vec![0, 1]);
        }
        let d = evaluate(&bonus(Some("sum")), &json!({"code": "B"})).unwrap();
        assert_eq!(d.outputs, json!({"points": null}));
        let d = evaluate(&bonus(Some("count")), &json!({"code": "B"})).unwrap();
        assert_eq!(d.outputs, json!({"count": 0}));
    }

    #[test]
    fn aggregators_keep_decimal_and_money_canonical() {
        let t = |a: &str, b: &str| {
            json!({
                "name": "m", "description": "m", "hit_policy": "collect", "aggregator": "sum",
                "inputs": [{"name": "on", "type": "boolean"}],
                "outputs": [{"name": "fee", "type": "money"}, {"name": "rate", "type": "decimal"}],
                "rows": [
                    {"then": {"fee": {"amount": "1.50", "currency": a}, "rate": "0.10"}},
                    {"then": {"fee": {"amount": "2.50", "currency": b}, "rate": "0.15"}},
                ],
            })
        };
        let d = evaluate(&t("USD", "USD"), &json!({"on": true})).unwrap();
        assert_eq!(
            d.outputs,
            json!({"fee": {"amount": "4.00", "currency": "USD"}, "rate": "0.25"})
        );
        assert_eq!(
            code(&t("USD", "EUR"), json!({"on": true})),
            "MODEL.CURRENCY_MISMATCH"
        );
    }

    #[test]
    fn declarations_are_checked() {
        let with = |k: &str, v: Value| {
            let mut t = fee_tiers();
            t[k] = v;
            DecisionTable::compile(&t).map(|_| ()).map_err(|e| e.code)
        };
        assert_eq!(with("hit_policy", json!("any")), Err("MODEL.INVALID_VALUE"));
        assert_eq!(
            with("hit_policy", Value::Null),
            Err("MODEL.DECLARATION_INCOMPLETE")
        );
        assert_eq!(with("aggregator", json!("sum")), Err("MODEL.INVALID_VALUE"));
        assert_eq!(
            with("inputs", json!([])),
            Err("MODEL.DECLARATION_INCOMPLETE")
        );
        assert_eq!(
            with(
                "inputs",
                json!([{"name": "amount", "type": "decimal"}, {"name": "amount", "type": "text"}])
            ),
            Err("MODEL.INVALID_VALUE")
        );
        assert_eq!(
            with("rows", json!("x")),
            Err("MODEL.DECLARATION_INCOMPLETE")
        );
        assert_eq!(
            with("rows", json!([{"when": {}}])),
            Err("MODEL.DECLARATION_INCOMPLETE")
        );
        assert_eq!(
            with(
                "rows",
                json!([{"when": {"other": "true"}, "then": {"tier": "a", "fee": "1"}}])
            ),
            Err("MODEL.INVALID_VALUE")
        );
        assert_eq!(
            with("rows", json!([{"then": {"tier": "a"}}])),
            Err("MODEL.INVALID_VALUE")
        );
        assert_eq!(
            with("rows", json!([{"then": {"tier": "a", "fee": "much"}}])),
            Err("MODEL.INVALID_VALUE")
        );
        assert_eq!(with("rows", json!([])), Ok(()));
        // sum, min and max need numeric outputs; count does not
        let mut t = bonus(Some("sum"));
        t["outputs"] = json!([{"name": "points", "type": "text"}]);
        t["rows"] = json!([{"then": {"points": "x"}}]);
        assert_eq!(
            DecisionTable::compile(&t).unwrap_err().code,
            "MODEL.INVALID_VALUE"
        );
        t["aggregator"] = json!("count");
        assert!(DecisionTable::compile(&t).is_ok());
    }

    #[test]
    fn inputs_are_validated_against_their_types() {
        let t = fee_tiers();
        assert_eq!(code(&t, json!({"amount": "lots"})), "MODEL.INVALID_VALUE");
        assert_eq!(code(&t, json!({})), "MODEL.DECLARATION_INCOMPLETE");
        assert_eq!(
            code(&t, json!({"amount": "1", "other": 1})),
            "MODEL.INVALID_VALUE"
        );
        assert_eq!(code(&t, json!([])), "MODEL.INVALID_VALUE");
        let mut e = rated("first", json!([{"then": {"limit": "1"}}]));
        e["inputs"] =
            json!([{"name": "rating", "type": "enum", "constraints": {"allowed_values": ["a"]}}]);
        assert_eq!(
            code(&e, json!({"rating": "b"})),
            "MODEL.CONSTRAINT_VIOLATED"
        );
    }

    #[test]
    fn cells_are_compiled_when_reached() {
        let t = json!({
            "name": "t", "description": "t", "hit_policy": "first",
            "inputs": [{"name": "a", "type": "integer"}, {"name": "b", "type": "integer"}],
            "outputs": [{"name": "o", "type": "integer"}],
            "rows": [
                {"when": {"a": "params.a > 10", "b": "params.missing > 1"}, "then": {"o": 1}},
                {"when": {"a": "params.a + 1"}, "then": {"o": 2}},
                {"then": {"o": 3}},
            ],
        });
        let table = DecisionTable::compile(&t).unwrap();
        // every cell is checked by the declaration check of a commit
        assert!(table.check_cells().is_err());
        // a condition that is not a boolean (LOGIC.TYPE_ERROR since BPA 1.0-rc10)
        assert_eq!(code(&t, json!({"a": 1, "b": 1})), "LOGIC.TYPE_ERROR");
        let mut ok = t.clone();
        ok["rows"][1]["when"]["a"] = json!("params.a > 5");
        // the second cell of the first row is not reached when the first does not hold
        let d = evaluate(&ok, &json!({"a": 1, "b": 1})).unwrap();
        assert_eq!(d.rows, vec![2]);
        assert!(evaluate(&ok, &json!({"a": 11, "b": 1})).is_err());
    }

    #[test]
    fn the_check_reports_a_missing_range_as_a_gap() {
        // FR-RULE-042 acceptance 1, DSN-DVM-722 acceptance 1
        let t = json!({
            "name": "credit", "description": "credit", "hit_policy": "unique",
            "inputs": [{"name": "exposure", "type": "decimal"}],
            "outputs": [{"name": "approver", "type": "text"}],
            "rows": [
                {"when": {"exposure": "params.exposure < 1000000"}, "then": {"approver": "manager"}},
                {"when": {"exposure": "params.exposure >= 2000000"}, "then": {"approver": "board"}},
            ],
        });
        assert_eq!(
            check_table(&t).unwrap().to_json(),
            json!({
                "gaps": [{"exposure": "1000000"}, {"exposure": "1000000.01"}, {"exposure": "1500000"},
                    {"exposure": "1999999.99"}],
                "overlaps": [], "points": 7, "unchecked": [],
            })
        );
    }

    #[test]
    fn the_check_reports_overlaps_by_hit_policy() {
        let expected = json!([
            {"point": {"rating": 4}, "rows": [0, 1]},
            {"point": {"rating": 5}, "rows": [0, 1]},
        ]);
        let c = check_table(&overlapping("unique")).unwrap();
        assert_eq!(c.to_json()["overlaps"], expected);
        assert_eq!(
            c.gaps,
            vec![json!({"rating": 2}).as_object().unwrap().clone()]
        );
        assert_eq!(c.points, 4);
        // different priorities decide; equal ones are an overlap
        assert!(
            check_table(&overlapping("priority"))
                .unwrap()
                .overlaps
                .is_empty()
        );
        let mut tie = overlapping("priority");
        tie["rows"][0]["priority"] = json!(5);
        assert_eq!(check_table(&tie).unwrap().to_json()["overlaps"], expected);
        // first and collect allow several matches; collect has no gaps
        let c = check_table(&overlapping("first")).unwrap();
        assert!(c.overlaps.is_empty() && c.gaps.len() == 1);
        assert!(check_table(&overlapping("collect")).unwrap().is_clean());
    }

    #[test]
    fn enumerable_inputs_are_checked_over_their_domain() {
        let t = json!({
            "name": "risk", "description": "risk", "hit_policy": "unique",
            "inputs": [
                {"name": "vip", "type": "boolean"},
                {"name": "region", "type": "enum", "constraints": {"allowed_values": ["EU", "US", "APAC"]}},
            ],
            "outputs": [{"name": "limit", "type": "decimal"}],
            "rows": [
                {"when": {"vip": "params.vip", "region": "params.region in [\"EU\", \"US\"]"}, "then": {"limit": "9"}},
                {"when": {"vip": "not params.vip"}, "then": {"limit": "1"}},
            ],
        });
        let c = check_table(&t).unwrap();
        assert_eq!(c.points, 6);
        assert_eq!(
            c.to_json()["gaps"],
            json!([{"vip": true, "region": "APAC"}])
        );
        assert!(c.overlaps.is_empty());
    }

    #[test]
    fn date_inputs_are_checked_around_their_literals() {
        let t = json!({
            "name": "d", "description": "d", "hit_policy": "unique",
            "inputs": [{"name": "day", "type": "date"}],
            "outputs": [{"name": "o", "type": "integer"}],
            "rows": [
                {"when": {"day": "params.day < d'2026-03-01'"}, "then": {"o": 1}},
                {"when": {"day": "params.day > d'2026-03-01'"}, "then": {"o": 2}},
            ],
        });
        let c = check_table(&t).unwrap();
        assert_eq!(c.points, 3);
        assert_eq!(c.to_json()["gaps"], json!([{"day": "2026-03-01"}]));
    }

    #[test]
    fn other_inputs_and_large_products_are_unchecked() {
        let c = check_table(&bonus(None)).unwrap();
        assert_eq!(
            c.to_json(),
            json!({"gaps": [], "overlaps": [], "points": 0, "unchecked": ["code"]})
        );
        // 5 inputs of 3·3+2 = 11 points each: 161,051 combinations
        let names = ["a", "b", "c", "d", "e"];
        let when: Map<String, Value> = names
            .iter()
            .map(|n| (n.to_string(), json!(format!("params.{n} in [10, 20, 30]"))))
            .collect();
        let t = json!({
            "name": "big", "description": "big", "hit_policy": "first",
            "inputs": names.iter().map(|n| json!({"name": n, "type": "integer"})).collect::<Vec<_>>(),
            "outputs": [{"name": "o", "type": "integer"}],
            "rows": [{"when": when, "then": {"o": 1}}],
        });
        let c = check_table(&t).unwrap();
        assert_eq!(c.points, 0);
        assert_eq!(c.unchecked, names);
        // an input no condition compares has one representative value
        let c = check_table(&rated("first", json!([{"then": {"limit": "1"}}]))).unwrap();
        assert_eq!((c.points, c.is_clean()), (1, true));
    }

    #[test]
    fn integer_points_include_negative_literals_and_midpoints() {
        let t = rated(
            "unique",
            json!([
                {"when": {"rating": "params.rating < -10"}, "then": {"limit": "1"}},
                {"when": {"rating": "10 <= params.rating"}, "then": {"limit": "2"}},
            ]),
        );
        let c = check_table(&t).unwrap();
        // -11, -10, -9, 0, 9, 10, 11
        assert_eq!(c.points, 7);
        assert_eq!(
            c.to_json()["gaps"],
            json!([{"rating": -10}, {"rating": -9}, {"rating": 0}, {"rating": 9}])
        );
    }

    #[test]
    fn the_cache_compiles_a_version_once() {
        let mut cache = TableCache::default();
        let mut fetched = 0;
        for _ in 0..2 {
            cache
                .table("v1", || {
                    fetched += 1;
                    Ok(fee_tiers())
                })
                .unwrap();
        }
        assert_eq!((fetched, cache.len()), (1, 1));
    }
}

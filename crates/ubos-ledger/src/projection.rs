//! Declared balance projections (FR-LEDG-031, DSN-DVM-420, DSN-DVM-423): the deltas an
//! entry contributes to the projections of its ledger class, the balances summed from
//! deltas, and the comparison of stored deltas with the deltas recomputed from the entries
//! (the verifier of DSN-DVM-092).
//!
//! A projection is declared over one ledger class: the fields that group the entries
//! (ledger key fields or body fields) and the amount fields that are summed. An entry
//! contributes one delta per amount field that has a value, under the unit of the amount
//! (a currency code, or no unit for a plain decimal), and one delta of the entry count.
//! Deltas carry the valid time of the entry; the commit ordinal is added by the flush, so
//! a balance at `(asof, cseq)` is the sum of the deltas with `valid_at <= asof` of the
//! commits up to `cseq` (STD-TIME-020). Amounts of different units are never added.

use crate::currency;
use crate::posting::{NO_UNIT, Sums};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use ubos_types::decimal::Decimal;
use ubos_types::error::invalid;
use ubos_types::{BpaError, canonical};

/// The pseudo field under which the number of entries is kept.
pub const COUNT: &str = "#";

/// The field types an amount field of a projection may have.
pub const AMOUNT_TYPES: &[&str] = &["decimal", "money"];

fn incomplete(what: impl Into<String>) -> BpaError {
    BpaError::new("MODEL.DECLARATION_INCOMPLETE", what)
}

/// How a projection is maintained (FR-LEDG-031).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// In the flush of the commit that appends the entries.
    Sync,
    /// After the commit, by a refresh; reads report the commit the projection reflects.
    Async,
}

impl Mode {
    /// The name of the mode.
    pub fn name(self) -> &'static str {
        match self {
            Mode::Sync => "sync",
            Mode::Async => "async",
        }
    }
}

/// A declared balance projection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declaration {
    /// Name, unique in the VAE.
    pub name: String,
    /// The ledger class whose entries are projected.
    pub class: String,
    /// The fields whose values group the entries: ledger key fields or body fields.
    pub group_by: Vec<String>,
    /// The amount fields that are summed.
    pub amounts: Vec<String>,
    /// Maintenance mode.
    pub mode: Mode,
}

fn names(v: Option<&Value>, what: &str) -> Result<Option<Vec<String>>, BpaError> {
    let Some(v) = v.filter(|v| !v.is_null()) else {
        return Ok(None);
    };
    let list = v
        .as_array()
        .ok_or_else(|| invalid(format!("{what} is a list of field names")))?;
    let mut out = Vec::new();
    for f in list {
        let f = f
            .as_str()
            .filter(|f| !f.is_empty() && *f != COUNT)
            .ok_or_else(|| invalid(format!("{what} is a list of field names")))?;
        if out.iter().any(|x| x == f) {
            return Err(invalid(format!("{what} names {f} twice")));
        }
        out.push(f.to_string());
    }
    Ok(Some(out))
}

impl Declaration {
    /// A declaration from `{name, class, group_by?, amounts?, mode?}`. Without `group_by`
    /// the entries are grouped by the ledger key (`key_fields`); without `amounts` the
    /// amount fields of the ledger class (`class_amounts`) are summed.
    pub fn parse(
        v: &Value,
        key_fields: &[String],
        class_amounts: &[String],
    ) -> Result<Declaration, BpaError> {
        let text = |k: &str| v.get(k).and_then(Value::as_str).filter(|s| !s.is_empty());
        let name = text("name").ok_or_else(|| incomplete("a projection has a name"))?;
        if name.len() > 64
            || !name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
        {
            return Err(invalid(
                "a projection name has letters, digits, '_', '-' and '.'",
            ));
        }
        let class = text("class").ok_or_else(|| incomplete("a projection names a ledger class"))?;
        let mode = match text("mode") {
            None | Some("sync") => Mode::Sync,
            Some("async") => Mode::Async,
            Some(_) => return Err(invalid("mode is sync or async")),
        };
        Ok(Declaration {
            name: name.to_string(),
            class: class.to_string(),
            group_by: names(v.get("group_by"), "group_by")?.unwrap_or_else(|| key_fields.to_vec()),
            amounts: names(v.get("amounts"), "amounts")?.unwrap_or_else(|| class_amounts.to_vec()),
            mode,
        })
    }

    /// The declaration as a value.
    pub fn to_value(&self) -> Value {
        json!({"name": self.name, "class": self.class, "group_by": self.group_by,
            "amounts": self.amounts, "mode": self.mode.name()})
    }

    /// Check the declaration against its class: `field_type` gives the type of a field of
    /// the class. Group fields exist; amount fields are decimals or money.
    pub fn check(&self, field_type: &dyn Fn(&str) -> Option<String>) -> Result<(), BpaError> {
        for f in &self.group_by {
            if field_type(f).is_none() {
                return Err(invalid(format!("{} has no field {f}", self.class)));
            }
        }
        for f in &self.amounts {
            match field_type(f) {
                Some(t) if AMOUNT_TYPES.contains(&t.as_str()) => {}
                Some(t) => {
                    return Err(invalid(format!(
                        "{f} of {} is {t}: a summed field is a decimal or money",
                        self.class
                    )));
                }
                None => return Err(invalid(format!("{} has no field {f}", self.class))),
            }
        }
        Ok(())
    }

    /// The canonical group key of an entry: the values of the group fields in declared
    /// order, taken from the ledger key, else from the body (`null` when absent).
    pub fn group_key(&self, ledger_key: &Value, body: &Value) -> Result<String, BpaError> {
        let values: Vec<Value> = self
            .group_by
            .iter()
            .map(|f| {
                ledger_key
                    .get(f)
                    .or_else(|| body.get(f))
                    .cloned()
                    .unwrap_or(Value::Null)
            })
            .collect();
        canonical(&Value::Array(values))
    }

    /// The canonical group key of given group values `{field: value}`; every group field
    /// is named and nothing else.
    pub fn key_of(&self, values: &Value) -> Result<String, BpaError> {
        let m = values
            .as_object()
            .filter(|m| {
                m.len() == self.group_by.len() && self.group_by.iter().all(|f| m.contains_key(f))
            })
            .ok_or_else(|| {
                invalid(format!(
                    "key gives the values of {}",
                    self.group_by.join(", ")
                ))
            })?;
        canonical(&Value::Array(
            self.group_by.iter().map(|f| m[f].clone()).collect(),
        ))
    }

    /// The group values `{field: value}` of a canonical group key.
    pub fn key_values(&self, key: &str) -> Result<Value, BpaError> {
        let values: Vec<Value> = serde_json::from_str(key)
            .ok()
            .filter(|v: &Vec<Value>| v.len() == self.group_by.len())
            .ok_or_else(|| invalid("not a group key of the projection"))?;
        Ok(Value::Object(
            self.group_by.iter().cloned().zip(values).collect(),
        ))
    }

    /// The deltas of one entry, without the commit ordinal: the entry count and one delta
    /// per amount field with a value.
    pub fn deltas(
        &self,
        ledger_key: &Value,
        valid_at: &str,
        body: &Value,
    ) -> Result<Vec<Delta>, BpaError> {
        let key = self.group_key(ledger_key, body)?;
        let delta = |field: &str, unit: &str, amount: Decimal| Delta {
            projection: self.name.clone(),
            key: key.clone(),
            field: field.to_string(),
            unit: unit.to_string(),
            valid_at: valid_at.to_string(),
            amount,
        };
        let mut out = vec![delta(COUNT, NO_UNIT, Decimal::parse("1")?)];
        for f in &self.amounts {
            match body.get(f) {
                None | Some(Value::Null) => {}
                Some(Value::String(d)) => out.push(delta(f, NO_UNIT, Decimal::parse(d)?)),
                Some(m) => {
                    let (a, c) = currency::parse_money(m)?;
                    out.push(delta(f, &c, a));
                }
            }
        }
        Ok(out)
    }
}

/// One change to one balance: a signed amount of a unit under a group key and a field, at
/// the valid time of its entry (DAT-BalanceDelta without the commit ordinal).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Delta {
    /// Projection name.
    pub projection: String,
    /// Canonical group key.
    pub key: String,
    /// Amount field, or [`COUNT`].
    pub field: String,
    /// Currency code, or no unit.
    pub unit: String,
    /// Valid time of the entry.
    pub valid_at: String,
    /// Signed amount.
    pub amount: Decimal,
}

/// The text of an amount that keeps its fraction digits, so that sums of stored deltas
/// carry the scale of the sums of the entries.
pub fn amount_text(d: &Decimal) -> String {
    d.format(Some(d.scale()))
}

impl Delta {
    fn id(&self) -> (&str, &str, &str, &str, &str) {
        (
            &self.projection,
            &self.key,
            &self.field,
            &self.unit,
            &self.valid_at,
        )
    }
}

/// Add up the deltas of one commit that share projection, key, field, unit and valid time
/// (one row of `balance_delta`), in that order. A sum of zero stays a row: its unit was
/// posted.
pub fn aggregate(deltas: Vec<Delta>) -> Vec<Delta> {
    let mut rows: BTreeMap<(String, String, String, String, String), Decimal> = BTreeMap::new();
    for d in deltas {
        let k = (d.projection, d.key, d.field, d.unit, d.valid_at);
        let sum = match rows.get(&k) {
            Some(s) => s.add(&d.amount),
            None => d.amount,
        };
        rows.insert(k, sum);
    }
    rows.into_iter()
        .map(|((projection, key, field, unit, valid_at), amount)| Delta {
            projection,
            key,
            field,
            unit,
            valid_at,
            amount,
        })
        .collect()
}

/// The declared projections of a VAE.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Set(Vec<Declaration>);

impl Set {
    /// No projections.
    pub fn new() -> Set {
        Set::default()
    }

    /// Add a declaration, or replace the one of the same name.
    pub fn put(&mut self, d: Declaration) {
        self.0.retain(|x| x.name != d.name);
        self.0.push(d);
        self.0.sort_by(|a, b| a.name.cmp(&b.name));
    }

    /// Remove a declaration; false when there is none of the name.
    pub fn remove(&mut self, name: &str) -> bool {
        let n = self.0.len();
        self.0.retain(|x| x.name != name);
        self.0.len() != n
    }

    /// The declaration of a name.
    pub fn get(&self, name: &str) -> Option<&Declaration> {
        self.0.iter().find(|d| d.name == name)
    }

    /// The declarations, by name.
    pub fn iter(&self) -> impl Iterator<Item = &Declaration> {
        self.0.iter()
    }

    /// True without declarations.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The projection of `mode` that answers balances per ledger key of `class`: grouped
    /// by exactly the key fields and summing at least `amounts`.
    pub fn covering(
        &self,
        class: &str,
        key_fields: &[String],
        amounts: &[String],
        mode: Mode,
    ) -> Option<&Declaration> {
        let want: BTreeSet<&String> = key_fields.iter().collect();
        self.0.iter().find(|d| {
            d.class == class
                && d.mode == mode
                && d.group_by.len() == want.len()
                && d.group_by.iter().all(|f| want.contains(f))
                && amounts.iter().all(|a| d.amounts.contains(a))
        })
    }

    /// The aggregated deltas the entries of one commit contribute to the projections of
    /// `mode`: `entries` are `(class, ledger key, valid time, body)`.
    pub fn deltas<'a>(
        &self,
        entries: impl IntoIterator<Item = (&'a str, &'a Value, &'a str, &'a Value)>,
        mode: Mode,
    ) -> Result<Vec<Delta>, BpaError> {
        let mut out = Vec::new();
        for (class, ledger_key, valid_at, body) in entries {
            for d in self.0.iter().filter(|d| d.mode == mode && d.class == class) {
                out.extend(d.deltas(ledger_key, valid_at, body)?);
            }
        }
        Ok(aggregate(out))
    }
}

/// The balance of one group: the number of entries and the sums per amount field.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Balance {
    /// Number of entries.
    pub entries: u64,
    /// Sums per amount field and unit.
    pub sums: BTreeMap<String, Sums>,
}

impl Balance {
    /// The sums of a field (empty when no entry had a value).
    pub fn of(&self, field: &str) -> Sums {
        self.sums.get(field).cloned().unwrap_or_default()
    }

    /// `{field: total}` of the given fields: the decimal text of plain amounts, else the
    /// list of money values per currency (empty without amounts).
    pub fn totals(&self, fields: &[String]) -> Result<Map<String, Value>, BpaError> {
        let mut out = Map::new();
        for f in fields {
            out.insert(f.clone(), self.of(f).to_value()?);
        }
        Ok(out)
    }
}

/// Balances per group key, summed from rows `(key, field, unit, amount)`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Balances(BTreeMap<String, Balance>);

impl Balances {
    /// No balances.
    pub fn new() -> Balances {
        Balances::default()
    }

    /// Add a summed row; the count field adds to the number of entries.
    pub fn add(
        &mut self,
        key: &str,
        field: &str,
        unit: &str,
        amount: &Decimal,
    ) -> Result<(), BpaError> {
        let b = self.0.entry(key.to_string()).or_default();
        if field == COUNT {
            let n: u64 = amount
                .format(None)
                .parse()
                .map_err(|_| invalid("an entry count is a whole number"))?;
            b.entries += n;
        } else {
            b.sums
                .entry(field.to_string())
                .or_default()
                .add(unit, amount);
        }
        Ok(())
    }

    /// Add the deltas of entries.
    pub fn add_deltas<'a>(
        &mut self,
        deltas: impl IntoIterator<Item = &'a Delta>,
    ) -> Result<(), BpaError> {
        for d in deltas {
            self.add(&d.key, &d.field, &d.unit, &d.amount)?;
        }
        Ok(())
    }

    /// The balance of a group key (zero entries when the key has none).
    pub fn get(&self, key: &str) -> Balance {
        self.0.get(key).cloned().unwrap_or_default()
    }

    /// The balances by group key, groups without entries left out.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &Balance)> {
        self.0
            .iter()
            .filter(|(_, b)| b.entries > 0)
            .map(|(k, b)| (k.as_str(), b))
    }
}

/// A stored or recomputed delta row with its commit ordinal.
pub type Row = (u64, Delta);

fn row_text(cseq: u64, d: &Delta) -> String {
    format!(
        "{}\u{0}{}\u{0}{}\u{0}{}\u{0}{}\u{0}{cseq}\u{0}{}",
        d.projection,
        d.key,
        d.field,
        d.unit,
        d.valid_at,
        d.amount.format(None)
    )
}

/// An order-independent checksum of delta rows (FR-ANL-022): the XOR of the SHA-256 of
/// each row, as hex. Rows are compared by value, so `1.50` and `1.5` are the same amount.
pub fn checksum(rows: &[Row]) -> String {
    let mut acc = [0u8; 32];
    for (cseq, d) in rows {
        let h = Sha256::digest(row_text(*cseq, d).as_bytes());
        for (a, b) in acc.iter_mut().zip(h.iter()) {
            *a ^= b;
        }
    }
    acc.iter().map(|b| format!("{b:02x}")).collect()
}

/// One difference between the stored rows of a projection and the rows recomputed from
/// the entries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Difference {
    /// `projection key field unit valid_at@cseq` of the row.
    pub row: String,
    /// The amount recomputed from the entries, if the row should exist.
    pub expected: Option<String>,
    /// The amount stored, if a row is stored.
    pub stored: Option<String>,
}

type RowId<'a> = ((&'a str, &'a str, &'a str, &'a str, &'a str), u64);

fn index(rows: &[Row]) -> BTreeMap<RowId<'_>, Decimal> {
    let mut m: BTreeMap<RowId<'_>, Decimal> = BTreeMap::new();
    for (c, d) in rows {
        let k = (d.id(), *c);
        let sum = match m.get(&k) {
            Some(s) => s.add(&d.amount),
            None => d.amount.clone(),
        };
        m.insert(k, sum);
    }
    m
}

/// The rows that differ between the recomputed and the stored deltas of a projection
/// (DSN-DVM-092): missing rows, rows that should not exist and rows with another amount.
pub fn differences(expected: &[Row], stored: &[Row]) -> Vec<Difference> {
    let (e, s) = (index(expected), index(stored));
    let keys: BTreeSet<&RowId<'_>> = e.keys().chain(s.keys()).collect();
    let mut out = Vec::new();
    for k in keys {
        let (a, b) = (e.get(k), s.get(k));
        if a == b {
            continue;
        }
        let ((p, key, f, u, v), c) = k;
        out.push(Difference {
            row: format!("{p} {key} {f} {u} {v}@{c}"),
            expected: a.map(|d| d.format(None)),
            stored: b.map(|d| d.format(None)),
        });
    }
    out
}

/// A stored checkpoint of one series: the balance of `(key, field, unit)` over the deltas
/// of the commits up to `cseq`, all of which have a valid time of at most `valid_at`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checkpoint {
    /// Canonical group key.
    pub key: String,
    /// Amount field, or [`COUNT`].
    pub field: String,
    /// Currency code, or no unit.
    pub unit: String,
    /// Commit ordinal the checkpoint includes.
    pub cseq: u64,
    /// The latest valid time of the deltas of the key up to `cseq`.
    pub valid_at: String,
    /// The balance.
    pub balance: Decimal,
}

/// Check a checkpoint against the recomputed rows of its projection (DSN-DVM-420, -421):
/// its balance is the sum of the series up to its commit, and no delta of its key up to
/// that commit has a later valid time. Returns what differs.
pub fn check_checkpoint(c: &Checkpoint, expected: &[Row]) -> Option<String> {
    let mut sum: Option<Decimal> = None;
    let mut latest: Option<&str> = None;
    for (cseq, d) in expected {
        if *cseq > c.cseq || d.key != c.key {
            continue;
        }
        if latest.is_none_or(|l| d.valid_at.as_str() > l) {
            latest = Some(&d.valid_at);
        }
        if d.field == c.field && d.unit == c.unit {
            sum = Some(match sum {
                Some(s) => s.add(&d.amount),
                None => d.amount.clone(),
            });
        }
    }
    match sum {
        None => Some("no delta of the series up to the checkpoint".into()),
        Some(s) if s != c.balance => Some(format!(
            "balance {}, recomputed {}",
            c.balance.format(None),
            s.format(None)
        )),
        Some(_) if latest.is_some_and(|l| l > c.valid_at.as_str()) => Some(format!(
            "valid time {}, the deltas reach {}",
            c.valid_at,
            latest.unwrap_or_default()
        )),
        Some(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Rng;

    fn d(s: &str) -> Decimal {
        Decimal::parse(s).expect("decimal")
    }

    fn strings(xs: &[&str]) -> Vec<String> {
        xs.iter().map(|x| x.to_string()).collect()
    }

    fn decl(name: &str, group_by: &[&str], amounts: &[&str]) -> Declaration {
        Declaration {
            name: name.into(),
            class: "Line".into(),
            group_by: strings(group_by),
            amounts: strings(amounts),
            mode: Mode::Sync,
        }
    }

    fn usd(a: &str) -> Value {
        json!({"amount": a, "currency": "USD"})
    }

    #[test]
    fn a_declaration_defaults_to_the_ledger_key_and_the_amounts_of_the_class() {
        let v = json!({"name": "by_key", "class": "Line"});
        let p = Declaration::parse(&v, &strings(&["node"]), &strings(&["amount"])).unwrap();
        assert_eq!(p, decl("by_key", &["node"], &["amount"]));
        assert_eq!(
            p.to_value(),
            json!({"name": "by_key", "class": "Line", "group_by": ["node"],
                "amounts": ["amount"], "mode": "sync"})
        );
        let v = json!({"name": "by_memo", "class": "Line", "group_by": ["memo", "node"],
            "amounts": [], "mode": "async"});
        let p = Declaration::parse(&v, &strings(&["node"]), &strings(&["amount"])).unwrap();
        assert_eq!(p.group_by, strings(&["memo", "node"]));
        assert!(p.amounts.is_empty());
        assert_eq!(p.mode, Mode::Async);
    }

    #[test]
    fn a_declaration_is_checked() {
        let parse = |v: Value| Declaration::parse(&v, &[], &[]).unwrap_err().code;
        assert_eq!(
            parse(json!({"class": "Line"})),
            "MODEL.DECLARATION_INCOMPLETE"
        );
        assert_eq!(parse(json!({"name": "p"})), "MODEL.DECLARATION_INCOMPLETE");
        assert_eq!(
            parse(json!({"name": "a b", "class": "Line"})),
            "MODEL.INVALID_VALUE"
        );
        assert_eq!(
            parse(json!({"name": "p", "class": "Line", "mode": "lazy"})),
            "MODEL.INVALID_VALUE"
        );
        assert_eq!(
            parse(json!({"name": "p", "class": "Line", "group_by": ["a", "a"]})),
            "MODEL.INVALID_VALUE"
        );
        assert_eq!(
            parse(json!({"name": "p", "class": "Line", "amounts": ["#"]})),
            "MODEL.INVALID_VALUE"
        );
        let types = |f: &str| match f {
            "node" | "memo" => Some("text".to_string()),
            "amount" => Some("money".to_string()),
            "quantity" => Some("decimal".to_string()),
            _ => None,
        };
        decl("p", &["node", "memo"], &["amount", "quantity"])
            .check(&types)
            .unwrap();
        assert!(decl("p", &["nope"], &[]).check(&types).is_err());
        assert!(decl("p", &["node"], &["memo"]).check(&types).is_err());
        assert!(decl("p", &["node"], &["nope"]).check(&types).is_err());
    }

    #[test]
    fn an_entry_gives_its_count_and_one_delta_per_amount() {
        let p = decl("p", &["node", "memo"], &["amount", "quantity", "fee"]);
        let key = json!({"node": "n1"});
        let body = json!({"memo": "m", "amount": usd("12.50"), "quantity": "3.000",
            "fee": null});
        let ds = p.deltas(&key, "2026-03-01", &body).unwrap();
        let shown: Vec<(&str, &str, String)> = ds
            .iter()
            .map(|x| (x.field.as_str(), x.unit.as_str(), amount_text(&x.amount)))
            .collect();
        assert_eq!(
            shown,
            vec![
                (COUNT, NO_UNIT, "1".to_string()),
                ("amount", "USD", "12.50".to_string()),
                ("quantity", NO_UNIT, "3.000".to_string()),
            ]
        );
        assert!(ds.iter().all(|x| x.key == r#"["n1","m"]"#));
        assert!(ds.iter().all(|x| x.valid_at == "2026-03-01"));
        // the group key and the group values are each other's inverse
        assert_eq!(
            p.key_of(&json!({"memo": "m", "node": "n1"})).unwrap(),
            r#"["n1","m"]"#
        );
        assert_eq!(
            p.key_values(r#"["n1","m"]"#).unwrap(),
            json!({"node": "n1", "memo": "m"})
        );
        assert!(p.key_of(&json!({"node": "n1"})).is_err());
        assert!(
            p.key_of(&json!({"node": "n1", "memo": "m", "x": 1}))
                .is_err()
        );
        // an absent group field groups under null
        let ds = p.deltas(&key, "2026-03-01", &json!({})).unwrap();
        assert_eq!(ds[0].key, r#"["n1",null]"#);
        // an amount that is neither a decimal nor money is refused
        assert!(p.deltas(&key, "2026-03-01", &json!({"amount": 5})).is_err());
    }

    #[test]
    fn the_deltas_of_a_commit_are_one_row_per_key_field_unit_and_valid_time() {
        let mut set = Set::new();
        set.put(decl("by_node", &["node"], &["amount"]));
        set.put(decl("all", &[], &["amount"]));
        let mut later = decl("later", &["node"], &["amount"]);
        later.mode = Mode::Async;
        set.put(later);
        let (k1, k2) = (json!({"node": "n1"}), json!({"node": "n2"}));
        let (b1, b2, b3) = (
            json!({"amount": usd("10.00")}),
            json!({"amount": usd("-10.00")}),
            json!({"amount": usd("2.5")}),
        );
        let entries = vec![
            ("Line", &k1, "2026-03-01", &b1),
            ("Line", &k1, "2026-03-01", &b2),
            ("Line", &k2, "2026-03-02", &b3),
            ("Other", &k2, "2026-03-02", &b3),
        ];
        let rows = set.deltas(entries.clone(), Mode::Sync).unwrap();
        let shown: Vec<String> = rows
            .iter()
            .map(|x| {
                format!(
                    "{} {} {} {} {} {}",
                    x.projection,
                    x.key,
                    x.field,
                    x.unit,
                    x.valid_at,
                    amount_text(&x.amount)
                )
            })
            .collect();
        assert_eq!(
            shown,
            vec![
                "all [] #  2026-03-01 2",
                "all [] #  2026-03-02 1",
                "all [] amount USD 2026-03-01 0.00",
                "all [] amount USD 2026-03-02 2.5",
                r#"by_node ["n1"] #  2026-03-01 2"#,
                r#"by_node ["n1"] amount USD 2026-03-01 0.00"#,
                r#"by_node ["n2"] #  2026-03-02 1"#,
                r#"by_node ["n2"] amount USD 2026-03-02 2.5"#,
            ]
        );
        // the async projection is not maintained with the commit
        let rows = set.deltas(entries, Mode::Async).unwrap();
        assert!(rows.iter().all(|x| x.projection == "later"));
        assert_eq!(rows.len(), 4);
    }

    #[test]
    fn the_covering_projection_groups_by_exactly_the_ledger_key() {
        let mut set = Set::new();
        set.put(decl("by_memo", &["node", "memo"], &["amount"]));
        set.put(decl("counts", &["node"], &[]));
        let (key, amounts) = (strings(&["node"]), strings(&["amount"]));
        assert_eq!(set.covering("Line", &key, &amounts, Mode::Sync), None);
        assert_eq!(
            set.covering("Line", &key, &[], Mode::Sync)
                .map(|p| p.name.as_str()),
            Some("counts")
        );
        set.put(decl("by_node", &["node"], &["amount", "quantity"]));
        let found = set.covering("Line", &key, &amounts, Mode::Sync);
        assert_eq!(found.map(|p| p.name.as_str()), Some("by_node"));
        assert_eq!(set.covering("Slip", &key, &amounts, Mode::Sync), None);
        assert_eq!(set.covering("Line", &key, &amounts, Mode::Async), None);
        assert!(set.remove("by_node"));
        assert!(!set.remove("by_node"));
        assert_eq!(set.covering("Line", &key, &amounts, Mode::Sync), None);
    }

    #[test]
    fn balances_keep_units_apart_and_count_entries() {
        let p = decl("p", &["node"], &["amount", "quantity"]);
        let mut b = Balances::new();
        for (node, amount, quantity) in [
            ("n1", json!({"amount": "10.00", "currency": "USD"}), "1.5"),
            ("n1", json!({"amount": "4.00", "currency": "EUR"}), "2"),
            ("n1", json!({"amount": "-2.50", "currency": "USD"}), "0.25"),
            ("n2", json!({"amount": "7", "currency": "JPY"}), "1"),
        ] {
            let ds = p
                .deltas(
                    &json!({"node": node}),
                    "2026-03-01",
                    &json!({"amount": amount, "quantity": quantity}),
                )
                .unwrap();
            b.add_deltas(&ds).unwrap();
        }
        let n1 = b.get(r#"["n1"]"#);
        assert_eq!(n1.entries, 3);
        assert_eq!(
            Value::Object(n1.totals(&p.amounts).unwrap()),
            json!({"amount": [{"amount": "4.00", "currency": "EUR"},
                {"amount": "7.50", "currency": "USD"}], "quantity": "3.75"})
        );
        let none = b.get(r#"["n9"]"#);
        assert_eq!(none.entries, 0);
        assert_eq!(
            Value::Object(none.totals(&p.amounts).unwrap()),
            json!({"amount": [], "quantity": []})
        );
        assert_eq!(b.iter().count(), 2);
    }

    #[test]
    fn differences_name_missing_surplus_and_changed_rows() {
        let row = |cseq: u64, key: &str, a: &str| -> Row {
            (
                cseq,
                Delta {
                    projection: "p".into(),
                    key: key.into(),
                    field: "amount".into(),
                    unit: "USD".into(),
                    valid_at: "2026-03-01".into(),
                    amount: d(a),
                },
            )
        };
        let expected = vec![
            row(1, "[1]", "5.00"),
            row(2, "[1]", "1.50"),
            row(2, "[2]", "9"),
        ];
        // the same rows in another order and another scale are equal
        let same = vec![
            row(2, "[2]", "9.0"),
            row(1, "[1]", "5"),
            row(2, "[1]", "1.5"),
        ];
        assert!(differences(&expected, &same).is_empty());
        assert_eq!(checksum(&expected), checksum(&same));
        let stored = vec![
            row(1, "[1]", "5.00"),
            row(2, "[2]", "8"),
            row(3, "[3]", "1"),
        ];
        assert_ne!(checksum(&expected), checksum(&stored));
        let diff = differences(&expected, &stored);
        assert_eq!(
            diff,
            vec![
                Difference {
                    row: "p [1] amount USD 2026-03-01@2".into(),
                    expected: Some("1.5".into()),
                    stored: None
                },
                Difference {
                    row: "p [2] amount USD 2026-03-01@2".into(),
                    expected: Some("9".into()),
                    stored: Some("8".into())
                },
                Difference {
                    row: "p [3] amount USD 2026-03-01@3".into(),
                    expected: None,
                    stored: Some("1".into())
                },
            ]
        );
    }

    /// Per group key: the count of entries and the sums per field and unit.
    type Expected = BTreeMap<String, (u64, BTreeMap<(String, String), Decimal>)>;

    /// A reference balance: the entries of the commits up to `cseq` with a valid time of
    /// at most `asof`, summed directly.
    fn reference(
        p: &Declaration,
        entries: &[(u64, Value, String, Value)],
        cseq: u64,
        asof: &str,
    ) -> Expected {
        let mut out: Expected = BTreeMap::new();
        for (c, key, valid_at, body) in entries {
            if *c > cseq || valid_at.as_str() > asof {
                continue;
            }
            let g = out.entry(p.group_key(key, body).unwrap()).or_default();
            g.0 += 1;
            for f in &p.amounts {
                let (unit, a) = match &body[f] {
                    Value::Null => continue,
                    Value::String(s) => (String::new(), d(s)),
                    m => (
                        m["currency"].as_str().unwrap().to_string(),
                        d(m["amount"].as_str().unwrap()),
                    ),
                };
                let k = (f.clone(), unit);
                let sum = match g.1.get(&k) {
                    Some(s) => s.add(&a),
                    None => a,
                };
                g.1.insert(k, sum);
            }
        }
        out
    }

    #[test]
    fn property_balances_from_deltas_equal_the_sums_of_the_entries() {
        // DSN-DVM-420 acceptance 2: random workloads, balances recomputed from entries
        let p = decl("p", &["node", "memo"], &["amount", "quantity"]);
        let mut set = Set::new();
        set.put(p.clone());
        let mut rng = Rng(420);
        let units = ["USD", "EUR", "JPY"];
        for round in 0..150 {
            let commits = 1 + rng.below(12);
            let mut entries: Vec<(u64, Value, String, Value)> = Vec::new();
            let mut rows: Vec<Row> = Vec::new();
            for cseq in 1..=commits {
                let mut of_commit = Vec::new();
                for _ in 0..rng.below(6) {
                    let key = json!({"node": format!("n{}", rng.below(3))});
                    let cents = rng.below(200_001) as i64 - 100_000;
                    let mut body = json!({"memo": format!("m{}", rng.below(2))});
                    if rng.below(5) > 0 {
                        body["amount"] = json!({"amount": d(&cents.to_string())
                            .mul(&d("0.01")).format(Some(2)),
                            "currency": units[rng.below(3) as usize]});
                    }
                    if rng.below(3) > 0 {
                        body["quantity"] = json!(
                            d(&rng.below(5000).to_string())
                                .mul(&d("0.001"))
                                .format(None)
                        );
                    }
                    of_commit.push((key, rng.date(40).to_string(), body));
                }
                let ds = set
                    .deltas(
                        of_commit.iter().map(|(k, v, b)| ("Line", k, v.as_str(), b)),
                        Mode::Sync,
                    )
                    .unwrap();
                rows.extend(ds.into_iter().map(|x| (cseq, x)));
                entries.extend(of_commit.into_iter().map(|(k, v, b)| (cseq, k, v, b)));
            }
            for _ in 0..8 {
                let cseq = rng.below(commits + 1);
                let asof = rng.date(45).to_string();
                let mut got = Balances::new();
                got.add_deltas(
                    rows.iter()
                        .filter(|(c, x)| *c <= cseq && x.valid_at.as_str() <= asof.as_str())
                        .map(|(_, x)| x),
                )
                .unwrap();
                let want = reference(&p, &entries, cseq, &asof);
                assert_eq!(got.iter().count(), want.len(), "round {round}");
                for (key, (n, sums)) in &want {
                    let b = got.get(key);
                    assert_eq!(b.entries, *n, "round {round} {key}");
                    let have: BTreeMap<(String, String), Decimal> = b
                        .sums
                        .iter()
                        .flat_map(|(f, s)| {
                            s.iter()
                                .map(|(u, a)| ((f.clone(), u.to_string()), a.clone()))
                                .collect::<Vec<_>>()
                        })
                        .collect();
                    assert_eq!(&have, sums, "round {round} {key}");
                }
            }
            // a checkpoint at any commit equals the series up to it; a wrong one is found
            let Some((cseq, x)) = rows.get(rng.below(rows.len().max(1) as u64) as usize) else {
                continue;
            };
            let upto = *cseq + rng.below(3);
            let series = rows.iter().filter(|(c, y)| *c <= upto && y.key == x.key);
            let latest = series
                .clone()
                .map(|(_, y)| y.valid_at.clone())
                .max()
                .unwrap();
            let balance = series
                .filter(|(_, y)| y.field == x.field && y.unit == x.unit)
                .fold(d("0"), |s, (_, y)| s.add(&y.amount));
            let mut c = Checkpoint {
                key: x.key.clone(),
                field: x.field.clone(),
                unit: x.unit.clone(),
                cseq: upto,
                valid_at: latest,
                balance,
            };
            assert_eq!(check_checkpoint(&c, &rows), None, "round {round}");
            c.balance = c.balance.add(&d("0.01"));
            assert!(check_checkpoint(&c, &rows).is_some(), "round {round}");
        }
    }
}

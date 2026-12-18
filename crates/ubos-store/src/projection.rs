//! Storage of declared balance projections (DSN-DVM-420, -421, -423; FR-LEDG-031).
//!
//! A flush writes the delta rows of its entries in the storage transaction of the commit
//! (`Flush::deltas`, `balance_delta`); the rows are computed by the [`Projector`] the
//! engine installed in the store, so the store itself knows no declaration. Rows are local
//! to a branch like ledger entries: a read of a branch adds the rows of its parents up to
//! the fork points, which the layer above resolves.
//!
//! A balance of a group key at `(cseq, asof)` is the sum of its delta rows of the commits
//! up to `cseq` with a valid time of at most `asof`. A checkpoint of a key at commit `S`
//! holds the sums of all its deltas up to `S` and the latest valid time `V` among them; a
//! read at `cseq >= S` and `asof >= V` starts from the checkpoint and adds only the deltas
//! of later commits. A backdated delta of a later commit is such a delta, so checkpoints
//! are never modified (DSN-DVM-421).

use crate::EntryRow;
use std::collections::BTreeMap;
use ubos_types::BpaError;
use ubos_types::decimal::Decimal;

/// One delta row of a flush or of a rebuild: a signed amount of a unit under a group key
/// and a field of a projection, at the valid time of its entries (DAT-BalanceDelta; the
/// commit ordinal is the flush's).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeltaRow {
    /// Projection name.
    pub projection: String,
    /// Canonical group key.
    pub key: String,
    /// Amount field, or the count field.
    pub field: String,
    /// Currency code; empty for a plain decimal.
    pub unit: String,
    /// Valid time of the entries, as they carry it.
    pub valid_at: String,
    /// Signed amount as decimal text with its fraction digits.
    pub amount: String,
}

/// A summed row of a balance read: the sum of a field and unit of a group key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BalanceRow {
    /// Canonical group key.
    pub key: String,
    /// Amount field, or the count field.
    pub field: String,
    /// Currency code; empty for a plain decimal.
    pub unit: String,
    /// The sum.
    pub amount: Decimal,
}

/// A stored checkpoint row (`balance_checkpoint`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckpointRow {
    /// Canonical group key.
    pub key: String,
    /// Amount field, or the count field.
    pub field: String,
    /// Currency code; empty for a plain decimal.
    pub unit: String,
    /// The commit ordinal the checkpoint includes.
    pub cseq: u64,
    /// The latest valid time of the deltas of the key up to `cseq`.
    pub valid_at: String,
    /// The balance as decimal text.
    pub balance: String,
}

/// Computes the delta rows of the entries of a flush for the projections maintained with
/// the commit. Installed in the store by the engine, which holds the declarations.
pub trait Projector: Send + Sync {
    /// The delta rows of the entries, one row per projection, key, field, unit and valid
    /// time.
    fn deltas(&self, entries: &[EntryRow]) -> Result<Vec<DeltaRow>, BpaError>;
}

/// Add up balance rows of the same key, field and unit (the rows of several branches of a
/// chain, or of a store and its overlay).
pub fn merge_rows(rows: Vec<BalanceRow>) -> Vec<BalanceRow> {
    let mut sums: BTreeMap<(String, String, String), Decimal> = BTreeMap::new();
    for r in rows {
        let k = (r.key, r.field, r.unit);
        let sum = match sums.get(&k) {
            Some(s) => s.add(&r.amount),
            None => r.amount,
        };
        sums.insert(k, sum);
    }
    sums.into_iter()
        .map(|((key, field, unit), amount)| BalanceRow {
            key,
            field,
            unit,
            amount,
        })
        .collect()
}

#[derive(Debug, Clone)]
struct MemDelta {
    cseq: u64,
    field: String,
    unit: String,
    valid_at: String,
    amount: Decimal,
}

#[derive(Debug, Clone)]
struct MemCheckpoint {
    cseq: u64,
    valid_at: String,
    sums: BTreeMap<(String, String), Decimal>,
}

/// The deltas of one group key in commit order, and its checkpoints in commit order.
#[derive(Debug, Clone, Default)]
struct Series {
    rows: Vec<MemDelta>,
    checkpoints: Vec<MemCheckpoint>,
}

fn add(sums: &mut BTreeMap<(String, String), Decimal>, field: &str, unit: &str, a: &Decimal) {
    let k = (field.to_string(), unit.to_string());
    let sum = match sums.get(&k) {
        Some(s) => s.add(a),
        None => a.clone(),
    };
    sums.insert(k, sum);
}

impl Series {
    fn sums(&self, cseq: u64, asof: Option<&str>) -> BTreeMap<(String, String), Decimal> {
        let start = self
            .checkpoints
            .iter()
            .rev()
            .find(|c| c.cseq <= cseq && asof.is_none_or(|a| c.valid_at.as_str() <= a));
        let (mut sums, after) = match start {
            Some(c) => (c.sums.clone(), Some(c.cseq)),
            None => (BTreeMap::new(), None),
        };
        let from = match after {
            Some(s) => self.rows.partition_point(|r| r.cseq <= s),
            None => 0,
        };
        for r in &self.rows[from..] {
            if r.cseq > cseq {
                break;
            }
            if asof.is_some_and(|a| r.valid_at.as_str() > a) {
                continue;
            }
            add(&mut sums, &r.field, &r.unit, &r.amount);
        }
        sums
    }
}

/// The projection rows of the in-memory store: by branch, then by `(projection, key)`.
#[derive(Debug, Clone, Default)]
pub(crate) struct MemBalances(BTreeMap<String, BTreeMap<(String, String), Series>>);

impl MemBalances {
    /// Add delta rows of one commit of a branch.
    pub(crate) fn append(
        &mut self,
        branch: &str,
        cseq: u64,
        rows: &[DeltaRow],
    ) -> Result<(), BpaError> {
        if rows.is_empty() {
            return Ok(());
        }
        let of_branch = self.0.entry(branch.to_string()).or_default();
        for r in rows {
            let s = of_branch
                .entry((r.projection.clone(), r.key.clone()))
                .or_default();
            let ordered = s.rows.last().is_none_or(|l| l.cseq <= cseq);
            s.rows.push(MemDelta {
                cseq,
                field: r.field.clone(),
                unit: r.unit.clone(),
                valid_at: r.valid_at.clone(),
                amount: Decimal::parse(&r.amount)?,
            });
            if !ordered {
                s.rows.sort_by_key(|x| x.cseq);
            }
        }
        Ok(())
    }

    /// Remove the rows and checkpoints of a projection on a branch, or on every branch.
    pub(crate) fn remove(&mut self, branch: Option<&str>, projection: &str) {
        for (b, of_branch) in self.0.iter_mut() {
            if branch.is_none_or(|x| x == b) {
                of_branch.retain(|(p, _), _| p != projection);
            }
        }
    }

    /// Remove the rows a projection has on a branch for the commits `after < cseq <=
    /// upto`, and its checkpoints after `after`.
    pub(crate) fn remove_range(&mut self, branch: &str, projection: &str, after: u64, upto: u64) {
        let Some(of_branch) = self.0.get_mut(branch) else {
            return;
        };
        for ((p, _), s) in of_branch.iter_mut() {
            if p == projection {
                s.rows.retain(|r| r.cseq <= after || r.cseq > upto);
                s.checkpoints.retain(|c| c.cseq <= after);
            }
        }
    }

    fn series<'a>(
        &'a self,
        branch: &str,
        projection: &'a str,
    ) -> impl Iterator<Item = (&'a str, &'a Series)> {
        self.0
            .get(branch)
            .into_iter()
            .flat_map(move |m| {
                m.range((projection.to_string(), String::new())..)
                    .take_while(move |((p, _), _)| p == projection)
            })
            .map(|((_, k), s)| (k.as_str(), s))
    }

    /// The sums of the keys of a projection on a branch at `(cseq, asof)`, of one key or
    /// of all; keys without a delta at the coordinates are left out.
    pub(crate) fn read(
        &self,
        branch: &str,
        cseq: u64,
        projection: &str,
        key: Option<&str>,
        asof: Option<&str>,
    ) -> Vec<BalanceRow> {
        let mut out = Vec::new();
        let mut push = |k: &str, s: &Series| {
            for ((field, unit), amount) in s.sums(cseq, asof) {
                out.push(BalanceRow {
                    key: k.to_string(),
                    field,
                    unit,
                    amount,
                });
            }
        };
        match key {
            Some(k) => {
                if let Some(s) = self
                    .0
                    .get(branch)
                    .and_then(|m| m.get(&(projection.to_string(), k.to_string())))
                {
                    push(k, s);
                }
            }
            None => {
                for (k, s) in self.series(branch, projection) {
                    push(k, s);
                }
            }
        }
        out
    }

    /// The delta rows of a projection on a branch with their commit ordinals.
    pub(crate) fn rows(&self, branch: &str, projection: &str) -> Vec<(u64, DeltaRow)> {
        let mut out = Vec::new();
        for (k, s) in self.series(branch, projection) {
            for r in &s.rows {
                out.push((
                    r.cseq,
                    DeltaRow {
                        projection: projection.to_string(),
                        key: k.to_string(),
                        field: r.field.clone(),
                        unit: r.unit.clone(),
                        valid_at: r.valid_at.clone(),
                        amount: r.amount.format(Some(r.amount.scale())),
                    },
                ));
            }
        }
        out
    }

    /// The checkpoint rows of a projection on a branch.
    pub(crate) fn checkpoints(&self, branch: &str, projection: &str) -> Vec<CheckpointRow> {
        let mut out = Vec::new();
        for (k, s) in self.series(branch, projection) {
            for c in &s.checkpoints {
                for ((field, unit), b) in &c.sums {
                    out.push(CheckpointRow {
                        key: k.to_string(),
                        field: field.clone(),
                        unit: unit.clone(),
                        cseq: c.cseq,
                        valid_at: c.valid_at.clone(),
                        balance: b.format(Some(b.scale())),
                    });
                }
            }
        }
        out
    }

    /// Write a checkpoint at `cseq` for every key of the projection with at least `every`
    /// delta rows after its last checkpoint; the number of keys checkpointed.
    pub(crate) fn checkpoint(
        &mut self,
        branch: &str,
        projection: &str,
        cseq: u64,
        every: u64,
    ) -> u64 {
        let Some(of_branch) = self.0.get_mut(branch) else {
            return 0;
        };
        let mut written = 0;
        for ((p, _), s) in of_branch.iter_mut() {
            if p != projection {
                continue;
            }
            let last = s.checkpoints.last().map(|c| c.cseq);
            if last.is_some_and(|l| l >= cseq) {
                continue;
            }
            let from = match last {
                Some(l) => s.rows.partition_point(|r| r.cseq <= l),
                None => 0,
            };
            let to = s.rows.partition_point(|r| r.cseq <= cseq);
            if ((to - from) as u64) < every.max(1) {
                continue;
            }
            let mut sums = BTreeMap::new();
            let mut latest = String::new();
            for r in &s.rows[..to] {
                add(&mut sums, &r.field, &r.unit, &r.amount);
                if r.valid_at > latest {
                    latest.clone_from(&r.valid_at);
                }
            }
            s.checkpoints.push(MemCheckpoint {
                cseq,
                valid_at: latest,
                sums,
            });
            written += 1;
        }
        written
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(key: &str, valid_at: &str, amount: &str) -> DeltaRow {
        DeltaRow {
            projection: "p".into(),
            key: key.into(),
            field: "amount".into(),
            unit: "USD".into(),
            valid_at: valid_at.into(),
            amount: amount.into(),
        }
    }

    fn total(m: &MemBalances, cseq: u64, key: Option<&str>, asof: Option<&str>) -> String {
        merge_rows(m.read("main", cseq, "p", key, asof))
            .iter()
            .map(|r| format!("{}={}", r.key, r.amount.format(None)))
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[test]
    fn a_read_sums_the_deltas_at_its_coordinates_with_and_without_checkpoints() {
        let mut m = MemBalances::default();
        m.append(
            "main",
            1,
            &[row("a", "2026-01-10", "10.00"), row("b", "2026-01-10", "1")],
        )
        .unwrap();
        m.append("main", 2, &[row("a", "2026-01-20", "5.00")])
            .unwrap();
        m.append("main", 3, &[row("a", "2026-01-05", "-2.50")])
            .unwrap();
        let reads = |m: &MemBalances| {
            vec![
                total(m, 3, None, None),
                total(m, 3, Some("a"), None),
                total(m, 2, Some("a"), None),
                total(m, 3, Some("a"), Some("2026-01-10")),
                total(m, 2, Some("a"), Some("2026-01-10")),
                total(m, 3, Some("a"), Some("2026-01-04")),
                total(m, 0, Some("a"), None),
                total(m, 3, Some("c"), None),
            ]
        };
        let plain = reads(&m);
        assert_eq!(
            plain,
            vec!["a=12.5 b=1", "a=12.5", "a=15", "a=7.5", "a=10", "", "", ""]
        );
        // a checkpoint at commit 2 (valid times up to 2026-01-20) changes no read: the
        // backdated delta of commit 3 is added after it (DSN-DVM-421)
        assert_eq!(m.checkpoint("main", "p", 2, 1), 2);
        assert_eq!(m.checkpoint("main", "p", 2, 1), 0);
        assert_eq!(reads(&m), plain);
        let c = m.checkpoints("main", "p");
        assert_eq!(c.len(), 2);
        assert_eq!(
            (c[0].cseq, c[0].valid_at.as_str(), c[0].balance.as_str()),
            (2, "2026-01-20", "15.00")
        );
        assert_eq!(m.checkpoint("main", "p", 3, 2), 0);
        assert_eq!(m.checkpoint("main", "p", 3, 1), 1);
        assert_eq!(reads(&m), plain);
        // the rows are kept as written; removing the projection removes them
        assert_eq!(m.rows("main", "p").len(), 4);
        assert_eq!(m.rows("main", "q").len(), 0);
        m.remove(Some("other"), "p");
        assert_eq!(m.rows("main", "p").len(), 4);
        m.remove(None, "p");
        assert!(m.rows("main", "p").is_empty());
        assert!(m.checkpoints("main", "p").is_empty());
    }
}

//! Declared balance projections in the kernel (PH-2 step 3e, DEC-098): FR-LEDG-031,
//! FR-LEDG-033, FR-ANL-021; DSN-DVM-420, -421, -423 and the projection part of
//! DSN-DVM-092.
//!
//! A projection is declared by its ledger class (`projections` of the class declaration,
//! STD-KIND-033, BPA 1.0-rc9): the fields that group the entries and the amount fields
//! that are summed (`ubos_ledger::projection`). The declarations of the classes are taken
//! over whenever the classes are loaded (`sync_class_projections`): a new projection is
//! built on every branch, one whose class no longer declares it is dropped with its rows.
//! `declare_projection` and `drop_projection` remain as a host extension for projections
//! no class declares; `checkpoint_projections` is a host operation as well.
//!
//! - A `sync` projection is maintained as delta rows in the flush of every commit that
//!   appends entries of its class — ordinary commits, merges, reverts, restatements and
//!   the import of an archive alike, because the rows are computed where the flush is
//!   built (`ubos_store::project`). A read at a commit therefore reflects that commit.
//! - An `async` projection is brought up to the head by `rebuild_projection`; a read
//!   returns the balances at the commit the projection reflects and names that commit
//!   (the watermark, FR-LEDG-033).
//!
//! Rows are local to a branch like ledger entries, so a branch reads the rows of its
//! parents up to the fork points, a merge writes the rows of the entries it appends to
//! the target, and a revert the rows of its reversals. Reads take the coordinates of a
//! ledger read: a commit of the branch (`time`, `commit`, `tag`, `tx_time`) and a valid
//! time `asof` (STD-TIME-020).
//!
//! A projection declared over existing entries is built at once, or, with `build:
//! false`, is `pending` on the branches that existed until `rebuild_projection` ran for
//! them; a read that needs a pending branch fails with `ANL.PROJECTION_STALE` (or, with
//! `scan`, is answered from the entries). `rebuild_projection` recomputes the rows of a
//! branch from its entries and replaces them in one step; `verify_projections` compares
//! the stored rows and checkpoints with that recomputation.
//!
//! `projections`, `balance`, `rebuild_projection` and `verify_projections` are adapter
//! operations of STD-CONF-005 since BPA 1.0-rc9 (finding P-1 of PH-2 step 3).

use crate::stateful::Engine;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use ubos_ledger::periods;
use ubos_ledger::posting::Sums;
use ubos_ledger::projection::{
    self, Balance, Balances, Checkpoint, Declaration, Delta, Mode, Row, Set,
};
use ubos_store::verify::{Finding, Report};
use ubos_store::{DeltaRow, EntryRow, Projector};
use ubos_types::decimal::Decimal;
use ubos_types::error::invalid;
use ubos_types::{BpaError, canonical};
use ubos_version::Repo;

/// The settings key of the declarations and their state.
const META: &str = "projections";

/// A projection that covers a read and the chain of branches it is read over.
type Covering = (Declaration, Vec<(String, u64)>);

/// Delta rows of a key after which `checkpoint_projections` writes a checkpoint
/// (DSN-DVM-420).
pub const CHECKPOINT_EVERY: u64 = 1_000;

fn s<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

fn stale(details: Value) -> BpaError {
    BpaError::with_details("ANL.PROJECTION_STALE", details)
}

fn unknown(_name: &str) -> BpaError {
    BpaError::new("IAM.NOT_FOUND", "unknown projection")
}

/// Where a projection stands on the branches of the VAE.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Status {
    /// Branches whose rows were not built since the declaration (`sync`).
    pub pending: BTreeSet<String>,
    /// The commit ordinal up to which the rows of a branch were built (`async`).
    pub watermarks: BTreeMap<String, u64>,
}

/// The declared projections of an engine and their state.
#[derive(Debug, Clone, Default)]
pub struct Projections {
    set: Arc<Set>,
    pub(crate) status: BTreeMap<String, Status>,
    /// The projections declared by classes (the others were declared by the host).
    by_class: BTreeSet<String>,
}

impl Projections {
    /// The declarations.
    pub fn set(&self) -> &Set {
        &self.set
    }
}

/// The projector installed in the store: the delta rows of the `sync` projections.
struct Maintained(Arc<Set>);

pub(crate) fn row_of(d: &Delta) -> DeltaRow {
    DeltaRow {
        projection: d.projection.clone(),
        key: d.key.clone(),
        field: d.field.clone(),
        unit: d.unit.clone(),
        valid_at: d.valid_at.clone(),
        amount: projection::amount_text(&d.amount),
    }
}

fn delta_of(r: &DeltaRow) -> Result<Delta, BpaError> {
    Ok(Delta {
        projection: r.projection.clone(),
        key: r.key.clone(),
        field: r.field.clone(),
        unit: r.unit.clone(),
        valid_at: r.valid_at.clone(),
        amount: Decimal::parse(&r.amount)?,
    })
}

pub(crate) fn entry_parts(e: &Value) -> (&str, &Value, &str, &Value) {
    (
        s(e, "class").unwrap_or_default(),
        e.get("ledger_key").unwrap_or(&Value::Null),
        s(e, "valid_at").unwrap_or_default(),
        e.get("body").unwrap_or(&Value::Null),
    )
}

impl Projector for Maintained {
    fn deltas(&self, entries: &[EntryRow]) -> Result<Vec<DeltaRow>, BpaError> {
        let ds = self
            .0
            .deltas(entries.iter().map(|e| entry_parts(&e.entry)), Mode::Sync)?;
        Ok(ds.iter().map(row_of).collect())
    }
}

/// The coordinates a projection answers a read at.
struct Coverage {
    /// The branches and ordinals whose rows make up the read, nearest first.
    chain: Vec<(String, u64)>,
    /// The commit ordinal of the branch the rows reflect.
    cseq: u64,
}

fn key_fields(ledger: &Map<String, Value>, member: &str) -> Vec<String> {
    ledger
        .get(member)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect()
}

impl Engine {
    /// Read the declarations of the VAE from the store and install the projector (an
    /// engine opened over existing data).
    pub(crate) fn load_projections(&mut self) -> Result<(), BpaError> {
        let mut p = Projections::default();
        if let Some(m) = self.store.meta(META)? {
            let mut set = Set::new();
            for d in m["declarations"].as_array().into_iter().flatten() {
                set.put(Declaration::parse(d, &[], &[])?);
            }
            for (name, st) in m["status"].as_object().into_iter().flatten() {
                p.status.insert(
                    name.clone(),
                    Status {
                        pending: st["pending"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(|b| b.as_str().map(str::to_string))
                            .collect(),
                        watermarks: st["watermarks"]
                            .as_object()
                            .into_iter()
                            .flatten()
                            .filter_map(|(b, c)| Some((b.clone(), c.as_u64()?)))
                            .collect(),
                    },
                );
            }
            p.by_class = m["by_class"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|n| n.as_str().map(str::to_string))
                .collect();
            p.set = Arc::new(set);
        }
        self.projections = p;
        self.install_projector();
        self.sync_class_projections()
    }

    /// The projections the classes of a registry declare (STD-KIND-033).
    pub(crate) fn class_projections(
        registry: &ubos_model::Registry,
    ) -> Result<Vec<Declaration>, BpaError> {
        let mut out = Vec::new();
        for c in registry.classes() {
            for p in &c.projections {
                out.push(Declaration::parse(p, &[], &[])?);
            }
        }
        Ok(out)
    }

    /// The projections of a registry about to be loaded do not take the name of a
    /// projection the host declared with another content.
    pub(crate) fn check_class_projections(
        &self,
        next: &ubos_model::Registry,
    ) -> Result<(), BpaError> {
        for d in Self::class_projections(next)? {
            if !self.projections.by_class.contains(&d.name)
                && self.projections.set.get(&d.name).is_some_and(|k| *k != d)
            {
                return Err(invalid(format!("projection {} is declared twice", d.name)));
            }
        }
        Ok(())
    }

    /// Take over the projections the loaded classes declare (STD-KIND-033): a projection
    /// that is new or changed is built from the entries of every branch, so a `sync`
    /// projection is current and an `async` one reflects the heads at its declaration; a
    /// projection whose class no longer declares it is dropped with its rows.
    pub(crate) fn sync_class_projections(&mut self) -> Result<(), BpaError> {
        let desired = Self::class_projections(&self.registry)?;
        if desired.is_empty() && self.projections.by_class.is_empty() {
            return Ok(());
        }
        let mut set = (*self.projections.set).clone();
        let mut changed = false;
        let gone: Vec<String> = self
            .projections
            .by_class
            .iter()
            .filter(|n| !desired.iter().any(|d| d.name == **n))
            .cloned()
            .collect();
        for name in gone {
            set.remove(&name);
            self.projections.status.remove(&name);
            self.projections.by_class.remove(&name);
            self.store.drop_deltas(&name)?;
            changed = true;
        }
        let branches = self.store.branch_names()?;
        let mut build = Vec::new();
        for d in desired {
            match set.get(&d.name) {
                Some(known) if *known == d => {
                    changed |= self.projections.by_class.insert(d.name.clone());
                    continue;
                }
                Some(_) => {
                    self.projections.status.remove(&d.name);
                    self.store.drop_deltas(&d.name)?;
                }
                None => {}
            }
            set.put(d.clone());
            self.projections.by_class.insert(d.name.clone());
            if d.mode == Mode::Sync {
                self.projections
                    .status
                    .entry(d.name.clone())
                    .or_default()
                    .pending = branches.iter().cloned().collect();
            }
            build.push(d);
        }
        if !changed && build.is_empty() {
            return Ok(());
        }
        self.projections.set = Arc::new(set);
        // from here on the flush maintains the rows; the existing entries follow
        self.save_projections()?;
        // FR-EVT-072 (PH-2 step 6e): a VAE set to `deferred` leaves the rows of the existing
        // entries to `backfill_projection`, which builds them in chunks and reports progress
        if build.is_empty() || self.projection_build_deferred()? {
            return Ok(());
        }
        for d in &build {
            for b in &branches {
                self.rebuild_branch(d, b)?;
            }
        }
        self.save_projections()
    }

    /// Take over the projections of the loaded classes without building them: the store
    /// is empty and is filled next (the import of an archive).
    pub(crate) fn adopt_class_projections(&mut self) -> Result<(), BpaError> {
        let mut p = Projections::default();
        let mut set = Set::new();
        for d in Self::class_projections(&self.registry)? {
            p.by_class.insert(d.name.clone());
            set.put(d);
        }
        p.set = Arc::new(set);
        self.projections = p;
        self.install_projector();
        Ok(())
    }

    /// Record the declarations of an engine whose store was filled since they were taken
    /// over (`adopt_class_projections`).
    pub(crate) fn record_projections(&mut self) -> Result<(), BpaError> {
        if self.projections.set.is_empty() {
            return Ok(());
        }
        self.save_projections()
    }

    /// Forget the declarations (a reset store holds none).
    pub(crate) fn clear_projections(&mut self) {
        self.projections = Projections::default();
        self.store.set_projector(None);
    }

    fn install_projector(&mut self) {
        let set = self.projections.set.clone();
        let projector: Option<Arc<dyn Projector>> = if set.iter().any(|d| d.mode == Mode::Sync) {
            Some(Arc::new(Maintained(set)))
        } else {
            None
        };
        self.store.set_projector(projector);
    }

    pub(crate) fn save_projections(&mut self) -> Result<(), BpaError> {
        let declarations: Vec<Value> = self.projections.set.iter().map(|d| d.to_value()).collect();
        let mut status = Map::new();
        for (name, st) in &self.projections.status {
            status.insert(
                name.clone(),
                json!({"pending": st.pending, "watermarks": st.watermarks}),
            );
        }
        self.store.put_meta(
            META,
            &json!({"declarations": declarations, "status": status,
                "by_class": self.projections.by_class}),
        )?;
        self.install_projector();
        Ok(())
    }

    pub(crate) fn declaration(&self, name: &str) -> Result<Declaration, BpaError> {
        self.projections
            .set
            .get(name)
            .cloned()
            .ok_or_else(|| unknown(name))
    }

    pub(crate) fn branch_head(&mut self, branch: &str) -> Result<u64, BpaError> {
        Ok(self
            .store
            .branch(branch)?
            .ok_or_else(|| BpaError::new("IAM.NOT_FOUND", "unknown branch"))?
            .head_cseq)
    }

    /// The commit ordinal up to which an `async` projection reflects a branch: its
    /// watermark, else the fork point of the branch (no row is local before it).
    pub(crate) fn watermark(&mut self, name: &str, branch: &str) -> Result<u64, BpaError> {
        if let Some(w) = self
            .projections
            .status
            .get(name)
            .and_then(|st| st.watermarks.get(branch))
        {
            return Ok(*w);
        }
        Ok(self
            .store
            .branch(branch)?
            .and_then(|r| r.parent)
            .map_or(0, |(_, fork)| fork))
    }

    /// The coordinates at which a projection answers a read of `branch` at `cseq`: the
    /// chain of local rows and the ordinal they reflect, or the branches that need a
    /// rebuild first.
    fn coverage(
        &mut self,
        d: &Declaration,
        branch: &str,
        cseq: u64,
    ) -> Result<Result<Coverage, Vec<String>>, BpaError> {
        match d.mode {
            Mode::Sync if self.store.projector().is_none() => {
                // a store that maintains no rows: the entries answer
                Ok(Ok(Coverage {
                    chain: Vec::new(),
                    cseq,
                }))
            }
            Mode::Sync => {
                let chain = Repo::new(self.store.as_mut(), &self.registry).lineage(branch, cseq)?;
                let pending: Vec<String> = match self.projections.status.get(&d.name) {
                    Some(st) => chain
                        .iter()
                        .filter(|(b, _)| st.pending.contains(b))
                        .map(|(b, _)| b.clone())
                        .collect(),
                    None => Vec::new(),
                };
                Ok(if pending.is_empty() {
                    Ok(Coverage { chain, cseq })
                } else {
                    Err(pending)
                })
            }
            Mode::Async => {
                let at = cseq.min(self.watermark(&d.name, branch)?);
                let chain = Repo::new(self.store.as_mut(), &self.registry).lineage(branch, at)?;
                let mut behind = Vec::new();
                for (b, c) in &chain {
                    if self.watermark(&d.name, b)? < *c {
                        behind.push(b.clone());
                    }
                }
                // rows that are behind the commit the projection reflects (a branch forked
                // past the watermark of its parent) are not read: the entries answer
                Ok(Ok(Coverage {
                    chain: if behind.is_empty() { chain } else { Vec::new() },
                    cseq: at,
                }))
            }
        }
    }

    /// The balances of a projection over a chain of local rows, of one key or of all.
    fn summed(
        &mut self,
        name: &str,
        chain: &[(String, u64)],
        key: Option<&str>,
        asof: Option<&str>,
    ) -> Result<Balances, BpaError> {
        let mut out = Balances::new();
        for (b, c) in chain {
            for r in self.store.balance_rows(b, *c, name, key, asof)? {
                out.add(&r.key, &r.field, &r.unit, &r.amount)?;
            }
        }
        Ok(out)
    }

    /// The balances of a projection recomputed from the entries of a branch at a commit
    /// (the authoritative state).
    fn scanned(
        &mut self,
        d: &Declaration,
        branch: &str,
        cseq: u64,
        asof: Option<&str>,
    ) -> Result<Balances, BpaError> {
        let entries =
            Repo::new(self.store.as_mut(), &self.registry).entries_in(branch, cseq, None, None)?;
        let mut out = Balances::new();
        for e in entries
            .iter()
            .filter(|e| e.class == d.class && asof.is_none_or(|a| e.valid_at.as_str() <= a))
        {
            out.add_deltas(&d.deltas(&e.ledger_key, &e.valid_at, &e.body)?)?;
        }
        Ok(out)
    }

    /// The delta rows of a projection recomputed from the local entries of a branch up to
    /// a commit.
    fn recomputed(
        &mut self,
        d: &Declaration,
        branch: &str,
        upto: u64,
    ) -> Result<Vec<Row>, BpaError> {
        let mut by_commit: BTreeMap<u64, Vec<Value>> = BTreeMap::new();
        for e in self.store.entries(branch, upto, None, None)? {
            if s(&e, "class") == Some(d.class.as_str()) {
                let cseq = e.get("cseq").and_then(Value::as_u64).unwrap_or_default();
                by_commit.entry(cseq).or_default().push(e);
            }
        }
        let mut set = Set::new();
        set.put(d.clone());
        let mut out = Vec::new();
        for (cseq, entries) in &by_commit {
            let ds = set.deltas(entries.iter().map(entry_parts), d.mode)?;
            out.extend(ds.into_iter().map(|x| (*cseq, x)));
        }
        Ok(out)
    }

    fn rebuild_branch(&mut self, d: &Declaration, branch: &str) -> Result<Value, BpaError> {
        let head = self.branch_head(branch)?;
        let rows: Vec<(u64, DeltaRow)> = self
            .recomputed(d, branch, head)?
            .iter()
            .map(|(c, x)| (*c, row_of(x)))
            .collect();
        self.store.put_deltas(branch, &d.name, &rows, true)?;
        let st = self.projections.status.entry(d.name.clone()).or_default();
        st.pending.remove(branch);
        if d.mode == Mode::Async {
            st.watermarks.insert(branch.to_string(), head);
        }
        Ok(json!({"watermark": head}))
    }

    /// `declare_projection {name, class, group_by?, amounts?, mode?, build?}`
    /// (FR-LEDG-031, DSN-DVM-420): declare a balance projection over a ledger class.
    /// `group_by` names ledger key fields or body fields (default: the ledger key),
    /// `amounts` decimal or money fields (default: the amount fields of the class), `mode`
    /// is `sync` (default) or `async`. The rows of the existing entries are built on every
    /// branch unless `build` is false, in which case the projection is pending on the
    /// existing branches until `rebuild_projection`. Declaring the same projection again
    /// changes nothing.
    pub fn declare_projection(&mut self, i: &Value) -> Result<Value, BpaError> {
        let class = s(i, "class").unwrap_or_default();
        let c = self.registry.class(class)?;
        let Some(ledger) = &c.ledger else {
            return Err(invalid(format!("{class} is not a ledger class")));
        };
        let d = Declaration::parse(
            i,
            &key_fields(ledger, "key"),
            &key_fields(ledger, "amounts"),
        )?;
        d.check(&|f| {
            c.fields
                .get(f)
                .and_then(|decl| s(decl, "type"))
                .map(str::to_string)
        })?;
        match self.projections.set.get(&d.name) {
            Some(_) if self.projections.by_class.contains(&d.name) => {
                return Err(invalid(format!(
                    "projection {} is declared by its class",
                    d.name
                )));
            }
            Some(known) if *known == d => return self.projections_info(&json!({"name": d.name})),
            Some(_) => {
                return Err(invalid(format!(
                    "another projection {} is declared: drop it first",
                    d.name
                )));
            }
            None => {}
        }
        let mut set = (*self.projections.set).clone();
        set.put(d.clone());
        self.projections.set = Arc::new(set);
        let branches = self.store.branch_names()?;
        let st = self.projections.status.entry(d.name.clone()).or_default();
        if d.mode == Mode::Sync {
            st.pending = branches.iter().cloned().collect();
        }
        // from here on the flush maintains the rows; the existing entries follow
        self.save_projections()?;
        if d.mode == Mode::Sync && self.store.projector().is_none() {
            // a store that takes no projector would leave the projection behind its entries
            let mut set = (*self.projections.set).clone();
            set.remove(&d.name);
            self.projections.set = Arc::new(set);
            self.projections.status.remove(&d.name);
            self.save_projections()?;
            return Err(invalid(
                "the store of this engine maintains no synchronous projections".to_string(),
            ));
        }
        if i.get("build") != Some(&json!(false)) {
            for b in &branches {
                self.rebuild_branch(&d, b)?;
            }
            self.save_projections()?;
        }
        self.projections_info(&json!({"name": d.name}))
    }

    /// `drop_projection {name}`: remove a projection and its rows.
    pub fn drop_projection(&mut self, i: &Value) -> Result<Value, BpaError> {
        let name = s(i, "name").unwrap_or_default();
        if self.projections.by_class.contains(name) {
            return Err(invalid(format!(
                "projection {name} is declared by its class"
            )));
        }
        let mut set = (*self.projections.set).clone();
        if !set.remove(name) {
            return Err(unknown(name));
        }
        self.projections.set = Arc::new(set);
        self.projections.status.remove(name);
        self.save_projections()?;
        self.store.drop_deltas(name)?;
        Ok(json!({"dropped": name}))
    }

    /// `projections {name?}`: the declared projections with their state per branch —
    /// `current`, `pending` (a `sync` projection that needs a rebuild) or `lagging` (an
    /// `async` projection behind the head) — and the commit ordinal they reflect.
    pub fn projections_info(&mut self, i: &Value) -> Result<Value, BpaError> {
        let only = s(i, "name");
        if let Some(n) = only {
            self.declaration(n)?;
        }
        let decls: Vec<Declaration> = self
            .projections
            .set
            .iter()
            .filter(|d| only.is_none_or(|n| d.name == n))
            .cloned()
            .collect();
        let branches = self.store.branch_names()?;
        let mut out = Vec::new();
        for d in decls {
            let mut rows = Vec::new();
            for b in &branches {
                let head = self.branch_head(b)?;
                let (state, at) = match d.mode {
                    Mode::Sync => {
                        let pending = self
                            .projections
                            .status
                            .get(&d.name)
                            .is_some_and(|st| st.pending.contains(b));
                        if pending {
                            ("pending", Value::Null)
                        } else {
                            ("current", json!(head))
                        }
                    }
                    Mode::Async => {
                        let w = self.watermark(&d.name, b)?.min(head);
                        (if w < head { "lagging" } else { "current" }, json!(w))
                    }
                };
                rows.push(json!({"branch": b, "state": state, "watermark": at, "head": head}));
            }
            let mut v = d.to_value();
            v["branches"] = json!(rows);
            out.push(v);
        }
        Ok(json!({"projections": out}))
    }

    /// `rebuild_projection {name, branch?}` (STD-KIND-033, DSN-DVM-423, FR-ANL-021):
    /// recompute the rows of a projection from the ledger entries of a branch (every
    /// branch when none is named) and replace the stored rows and checkpoints in one step.
    /// A pending branch becomes current; an `async` projection reflects the head of the
    /// branch afterwards. The result is `{projection, branches: {branch: {watermark}}}`.
    pub fn rebuild_projection(&mut self, i: &Value) -> Result<Value, BpaError> {
        let d = self.declaration(s(i, "name").unwrap_or_default())?;
        let branches = match s(i, "branch") {
            Some(b) => {
                self.branch_head(b)?;
                vec![b.to_string()]
            }
            None => self.store.branch_names()?,
        };
        let mut rebuilt = Map::new();
        for b in branches {
            let r = self.rebuild_branch(&d, &b)?;
            rebuilt.insert(b, r);
        }
        self.save_projections()?;
        Ok(json!({"projection": d.name, "branches": rebuilt}))
    }

    /// `checkpoint_projections {name?, branch?, every?}` (DSN-DVM-420): write a
    /// checkpoint at the head for every group key with at least `every` (default 1,000)
    /// delta rows since its last checkpoint. The task a host runs in the background.
    pub fn checkpoint_projections(&mut self, i: &Value) -> Result<Value, BpaError> {
        let every = i
            .get("every")
            .and_then(Value::as_u64)
            .unwrap_or(CHECKPOINT_EVERY);
        let only = s(i, "name");
        if let Some(n) = only {
            self.declaration(n)?;
        }
        let names: Vec<String> = self
            .projections
            .set
            .iter()
            .filter(|d| only.is_none_or(|n| d.name == n))
            .map(|d| d.name.clone())
            .collect();
        let branches = match s(i, "branch") {
            Some(b) => vec![b.to_string()],
            None => self.store.branch_names()?,
        };
        let mut keys = 0;
        for b in &branches {
            let head = self.branch_head(b)?;
            for n in &names {
                // a pending branch holds a part of its rows (the commits since the
                // declaration, or a backfill under way): no checkpoint sums it
                if self
                    .projections
                    .status
                    .get(n)
                    .is_some_and(|st| st.pending.contains(b))
                {
                    continue;
                }
                let at = match self
                    .projections
                    .status
                    .get(n)
                    .and_then(|st| st.watermarks.get(b))
                {
                    Some(w) => head.min(*w),
                    None => head,
                };
                keys += self.store.checkpoint_deltas(b, n, at, every)?;
            }
        }
        Ok(json!({"keys": keys, "every": every}))
    }

    /// `balance {projection, key?, branch?, time?|commit?|tag?|tx_time?, asof?,
    /// min_commit?, scan?}` (FR-LEDG-031, -032, -033; IF-DVM-032): the balances of a
    /// projection at a commit of the branch and a valid time — of the group `key`
    /// (`{field: value}` of the group fields), or of every group. Each balance has the
    /// group values, the number of entries and the total of every summed field (money per
    /// currency, never across currencies).
    ///
    /// The result names the commit the read was evaluated at (`evaluated_at`) and the
    /// commit the projection reflects (`watermark`); `fresh` is false when the projection
    /// is behind the commit asked for (an `async` projection). `min_commit` (a commit
    /// ordinal or identifier of the branch) asks for at least that commit: a watermark
    /// before it is `ANL.PROJECTION_STALE`, as is a projection that is pending on a
    /// branch of the read. With `scan` the balances are summed from the entries instead
    /// (the authoritative state), whatever the state of the projection.
    pub fn balance(&mut self, i: &Value) -> Result<Value, BpaError> {
        let d = self.declaration(s(i, "projection").unwrap_or_default())?;
        let branch = s(i, "branch").unwrap_or("main").to_string();
        let asof = s(i, "asof");
        let key = match i.get("key").filter(|k| !k.is_null()) {
            Some(k) => Some(d.key_of(k)?),
            None => None,
        };
        let (read, min) = {
            let mut repo = Repo::new(self.store.as_mut(), &self.registry);
            let snap = repo.select(&branch, i)?;
            let read = repo.meta(snap.commit)?;
            let min = match i.get("min_commit").filter(|m| !m.is_null()) {
                None => None,
                Some(Value::String(id)) => {
                    let c = repo.by_id(&branch, id)?;
                    Some(repo.meta(c)?.cseq)
                }
                Some(m) => Some(
                    m.as_u64()
                        .ok_or_else(|| invalid("min_commit is a commit ordinal or identifier"))?,
                ),
            };
            (read, min)
        };
        let scan = i.get("scan") == Some(&json!(true));
        let (balances, at, source) = if scan {
            (
                self.scanned(&d, &branch, read.cseq, asof)?,
                read.cseq,
                "entries",
            )
        } else {
            match self.coverage(&d, &branch, read.cseq)? {
                Ok(c) if c.chain.is_empty() => (
                    self.scanned(&d, &branch, c.cseq, asof)?,
                    c.cseq,
                    "projection",
                ),
                Ok(c) => (
                    self.summed(&d.name, &c.chain, key.as_deref(), asof)?,
                    c.cseq,
                    "projection",
                ),
                Err(branches) => {
                    return Err(stale(json!({"projection": d.name, "branches": branches,
                        "reason": "the projection was not built on these branches"})));
                }
            }
        };
        if let Some(m) = min
            && at < m
        {
            return Err(stale(json!({"projection": d.name, "min_commit": m,
                "watermark": {"branch": branch, "cseq": at}})));
        }
        let watermark = if at == read.cseq {
            read.commit_id.clone()
        } else {
            let mut repo = Repo::new(self.store.as_mut(), &self.registry);
            let id = repo.commit_at(&branch, Some(at))?;
            repo.meta(id)?.commit_id
        };
        let row = |k: &str, b: &Balance| -> Result<Value, BpaError> {
            Ok(json!({"key": d.key_values(k)?, "entries": b.entries,
                "amounts": b.totals(&d.amounts)?}))
        };
        let rows: Vec<Value> = match &key {
            Some(k) => vec![row(k, &balances.get(k))?],
            None => balances
                .iter()
                .map(|(k, b)| row(k, b))
                .collect::<Result<_, _>>()?,
        };
        Ok(
            json!({"projection": d.name, "class": d.class, "group_by": d.group_by,
            "balances": rows, "asof": asof,
            "evaluated_at": {branch.clone(): read.commit_id},
            "watermark": {"branch": branch, "cseq": at, "commit_id": watermark},
            "fresh": at == read.cseq, "source": source}),
        )
    }

    /// The `sync` projection that answers balances per ledger key of a class, when it is
    /// current on the chain of `branch` at `cseq`: its name and the chain.
    fn key_projection(
        &mut self,
        class: &str,
        amounts: &[String],
        branch: &str,
        cseq: u64,
    ) -> Result<Option<Covering>, BpaError> {
        if self.projections.set.is_empty() {
            return Ok(None);
        }
        let Some(ledger) = self.registry.class(class)?.ledger.clone() else {
            return Ok(None);
        };
        let Some(d) = self
            .projections
            .set
            .covering(class, &key_fields(&ledger, "key"), amounts, Mode::Sync)
            .cloned()
        else {
            return Ok(None);
        };
        Ok(self
            .coverage(&d, branch, cseq)?
            .ok()
            .filter(|c| !c.chain.is_empty())
            .map(|c| (d, c.chain)))
    }

    /// The balance of one ledger key of a class at the coordinates of a ledger read
    /// `{class, ledger_key, branch?, time?, asof?, …}`: the number of entries and the sums
    /// of the amount fields, with the evidence of the read. A current projection grouped
    /// by the ledger key answers a read at a commit ordinal of the branch; every other
    /// read sums the entries (`read_ledger`). The two give the same balance.
    pub(crate) fn key_balance(
        &mut self,
        read: &Value,
        amounts: &[String],
    ) -> Result<(Balance, Value), BpaError> {
        let branch = s(read, "branch").unwrap_or("main").to_string();
        let class = s(read, "class").unwrap_or_default().to_string();
        if !self.projections.set.is_empty() && !self.needs_view(&branch, read)? {
            let ev = self.evidence(&branch, read)?;
            let cseq = Repo::new(self.store.as_mut(), &self.registry)
                .ordinal(&branch, read.get("time").and_then(Value::as_u64))?;
            if let Some((d, chain)) = self.key_projection(&class, amounts, &branch, cseq)?
                && let Ok(key) = d.key_of(read.get("ledger_key").unwrap_or(&Value::Null))
            {
                let b = self
                    .summed(&d.name, &chain, Some(&key), s(read, "asof"))?
                    .get(&key);
                return Ok((b, json!(ev)));
            }
        }
        let got = self.read_ledger(read)?;
        let entries = got["entries"].as_array().cloned().unwrap_or_default();
        let mut b = Balance {
            entries: entries.len() as u64,
            sums: BTreeMap::new(),
        };
        for f in amounts {
            let mut sums = Sums::new();
            for e in &entries {
                sums.add_value(e["body"].get(f).unwrap_or(&Value::Null))?;
            }
            b.sums.insert(f.clone(), sums);
        }
        Ok((b, got["evaluated_at"].clone()))
    }

    /// The balances per ledger key of a class over the entries posted before `end` on a
    /// branch (the balances of a close artefact, STD-KIND-026), from a current projection
    /// grouped by the ledger key: `(canonical ledger key, balance row)`. `None` when no
    /// such projection exists; the caller sums the entries then.
    ///
    /// An entry is posted on the date of the transaction time of the commit that appended
    /// it on the branch; transaction times grow with the commit ordinal, so the entries
    /// posted before `end` are those of the commits up to the last one before `end`.
    pub(crate) fn posted_balances(
        &mut self,
        branch: &str,
        class: &str,
        fields: &[String],
        end: &str,
    ) -> Result<Option<Vec<(String, Value)>>, BpaError> {
        let head = self.branch_head(branch)?;
        let Some((d, chain)) = self.key_projection(class, fields, branch, head)? else {
            return Ok(None);
        };
        let last = {
            let mut repo = Repo::new(self.store.as_mut(), &self.registry);
            let (mut lo, mut hi) = (0, head);
            while lo < hi {
                let mid = lo + (hi - lo).div_ceil(2);
                let id = repo.commit_at(branch, Some(mid))?;
                let before = repo
                    .meta(id)?
                    .tx_time
                    .is_some_and(|t| t.get(..10).unwrap_or(&t) < end);
                if before {
                    lo = mid;
                } else {
                    hi = mid - 1;
                }
            }
            lo
        };
        let chain: Vec<(String, u64)> = chain.into_iter().map(|(b, c)| (b, c.min(last))).collect();
        let balances = self.summed(&d.name, &chain, None, None)?;
        let mut out = Vec::new();
        for (key, b) in balances.iter() {
            let ledger_key = d.key_values(key)?;
            let sums: Vec<(String, BTreeMap<String, Decimal>)> = fields
                .iter()
                .map(|f| {
                    (
                        f.clone(),
                        b.of(f)
                            .iter()
                            .map(|(u, a)| (u.to_string(), a.clone()))
                            .collect(),
                    )
                })
                .collect();
            out.push((
                canonical(&ledger_key)?,
                periods::balance_row(class, &ledger_key, b.entries, &sums)?,
            ));
        }
        Ok(Some(out))
    }

    /// `verify_projections {name?, branch?}` (DSN-DVM-092, FR-ANL-022): see
    /// [`verify_projections`].
    pub fn verify_projections(&mut self, i: &Value) -> Result<Value, BpaError> {
        if let Some(b) = s(i, "branch") {
            self.branch_head(b)?;
        }
        let report = verify_projections(self, s(i, "name"), s(i, "branch"))?.to_json();
        Ok(
            json!({"findings": report["findings"], "checked": report["checked"],
            "buckets_differing": report["buckets_differing"]}),
        )
    }
}

/// Verify the stored rows of the projections against the ledger entries (DSN-DVM-092,
/// DSN-DVM-423, FR-ANL-022): for every projection and branch, the delta rows are
/// recomputed from the local entries and compared with the stored ones by an
/// order-independent checksum; when it differs, every differing row is reported. Each
/// checkpoint is checked against the recomputed rows. A branch on which a projection is
/// pending is reported, not compared.
pub fn verify_projections(
    engine: &mut Engine,
    name: Option<&str>,
    branch: Option<&str>,
) -> Result<Report, BpaError> {
    if let Some(n) = name {
        engine.declaration(n)?;
    }
    let decls: Vec<Declaration> = engine
        .projections
        .set
        .iter()
        .filter(|d| name.is_none_or(|n| d.name == n))
        .cloned()
        .collect();
    let branches = match branch {
        Some(b) => vec![b.to_string()],
        None => engine.store.branch_names()?,
    };
    let mut report = Report::default();
    for d in &decls {
        for b in &branches {
            let head = engine.branch_head(b)?;
            let status = engine.projections.status.get(&d.name);
            if status.is_some_and(|st| st.pending.contains(b)) {
                report.findings.push(Finding {
                    check: "projection_pending",
                    key: format!("{} {b}", d.name),
                    detail: "the projection was not built on the branch".into(),
                });
                continue;
            }
            let upto = match d.mode {
                Mode::Sync => head,
                Mode::Async => engine.watermark(&d.name, b)?.min(head),
            };
            let expected = engine.recomputed(d, b, upto)?;
            let stored: Vec<Row> = engine
                .store
                .delta_rows(b, &d.name)?
                .iter()
                .map(|(c, r)| Ok((*c, delta_of(r)?)))
                .collect::<Result<_, BpaError>>()?;
            report.checked += stored.len().max(expected.len()) as u64;
            if projection::checksum(&expected) != projection::checksum(&stored) {
                report.buckets_differing += 1;
                for x in projection::differences(&expected, &stored) {
                    report.findings.push(Finding {
                        check: "balance_delta",
                        key: format!("{b} {}", x.row),
                        detail: format!(
                            "recomputed {}, stored {}",
                            x.expected.as_deref().unwrap_or("no row"),
                            x.stored.as_deref().unwrap_or("no row")
                        ),
                    });
                }
            }
            let checkpoints = engine.store.checkpoint_rows(b, &d.name)?;
            // the recomputed rows per group, so that a checkpoint reads its own group only
            let mut by_key: BTreeMap<String, Vec<Row>> = BTreeMap::new();
            if !checkpoints.is_empty() {
                for row in expected {
                    by_key.entry(row.1.key.clone()).or_default().push(row);
                }
            }
            for c in checkpoints {
                report.checked += 1;
                let c = Checkpoint {
                    key: c.key,
                    field: c.field,
                    unit: c.unit,
                    cseq: c.cseq,
                    valid_at: c.valid_at,
                    balance: Decimal::parse(&c.balance)?,
                };
                if let Some(detail) = projection::check_checkpoint(
                    &c,
                    by_key.get(&c.key).map(Vec::as_slice).unwrap_or_default(),
                ) {
                    report.findings.push(Finding {
                        check: "balance_checkpoint",
                        key: format!("{b} {} {} {} {}@{}", d.name, c.key, c.field, c.unit, c.cseq),
                        detail,
                    });
                }
            }
        }
    }
    Ok(report)
}

//! `ubos-store` — engine layer (UBS-ARC-07 §2).
//!
//! Storage traits; the PostgreSQL adapter (SQLite follows in PH-4, DEC-024); chunk store;
//! kernel index maintenance. Allowed dependencies: `ubos-types`, `ubos-crypto` (AR-031).
//!
//! Two layers (DSN-DVM-001, DEC-047):
//!
//! * [`kernel`]: the backend-neutral storage traits `StoreTx` (one storage transaction with
//!   the write operations of the DVM) and `StoreRead` (snapshot reads by commit ordinal),
//!   implemented for PostgreSQL on sqlx ([`PgBackend`], migrations in `migrations/`);
//! * [`Store`]: the synchronous engine view used by the version layer, with the in-memory
//!   reference [`MemStore`], the PostgreSQL view [`PgStore`] over the kernel traits, and the
//!   commit [`Group`] overlay.
//!
//! A flush writes versions, the commit, ledger entries with sequences from the counter rows
//! (DSN-DVM-402), the kernel indexes (DSN-DVM-005) and tree nodes (DSN-DVM-007), and moves
//! the branch head under the sequencer lock in one storage transaction (DSN-DVM-006, -208).
//! Rows are local to a branch; reads of a branch fall back to its parent at the fork point,
//! which the version layer resolves.

use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use ubos_types::BpaError;

pub mod calls;
pub mod kernel;
pub mod node;
mod pg;
pub mod physical;
pub mod projection;
pub mod sagas;
pub mod verify;
pub mod work;
pub use work::{WorkRows, WorkWrite};

pub use pg::{BulkRows, DEFAULT_SCOPE, PgBackend, PgStore, PgTx, key_hash, options as pg_options};
pub use projection::{BalanceRow, CheckpointRow, DeltaRow, Projector};

/// A branch reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchRef {
    /// Head commit identifier.
    pub head: u64,
    /// Ordinal of the head commit.
    pub head_cseq: u64,
    /// Parent branch and the ordinal it was forked at.
    pub parent: Option<(String, u64)>,
}

/// An object-index row written by a flush: the object's state after the commit, or `None`
/// when the object no longer exists on the branch. The commit record carries these rows as
/// its write set (`objects`), from which the kernel indexes are rebuilt (DEC-053).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ObjectRow {
    /// Object identifier.
    pub object_id: String,
    /// Class name (for class-scoped reads).
    pub class: String,
    /// Valid-time granularity of the class: true for `instant`, false for `date`.
    #[serde(default)]
    pub instant: bool,
    /// Object state (class, kind, slug, head, timeline).
    pub state: Option<Value>,
    /// Declared field indexes of the head version: `(field, value key)` (DSN-DVM-902,
    /// PH-1 step 13a); empty when the object has no head on the branch.
    #[serde(default)]
    pub index: Vec<(String, Vec<u8>)>,
}

/// A ledger entry written by a flush.
#[derive(Debug, Clone)]
pub struct EntryRow {
    /// Entry identifier.
    pub entry_id: String,
    /// Ledger class.
    pub class: String,
    /// Canonical ledger key.
    pub ledger_key: String,
    /// The entry.
    pub entry: Value,
}

/// A filter over pending changes (`pending_change_ids`): every member given must hold.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PendingFilter {
    /// The stored state (`pending`, `applying`, `applied`, `rejected`, `expired`,
    /// `invalidated`, `withdrawn`).
    pub state: Option<String>,
    /// The target branch.
    pub branch: Option<String>,
    /// The principal that requested the change.
    pub initiator: Option<String>,
    /// Expiring at this instant or before.
    pub due: Option<String>,
    /// At most this many identifiers.
    pub limit: Option<usize>,
}

impl PendingFilter {
    /// Whether a stored record matches.
    pub fn matches(&self, rec: &Value) -> bool {
        let text = |k: &str| rec.get(k).and_then(Value::as_str);
        self.state
            .as_deref()
            .is_none_or(|s| text("state") == Some(s))
            && self
                .branch
                .as_deref()
                .is_none_or(|b| text("target_branch") == Some(b))
            && self
                .initiator
                .as_deref()
                .is_none_or(|p| text("initiator") == Some(p))
            && self
                .due
                .as_deref()
                .is_none_or(|d| text("expires_at").is_some_and(|e| e <= d))
    }
}

/// Everything a flush writes in one storage transaction.
#[derive(Debug, Clone, Default)]
pub struct Flush {
    /// New version records by hash.
    pub versions: Vec<(String, Value)>,
    /// Identifier of the new commit.
    pub commit_id: u64,
    /// The commit record.
    pub commit: Value,
    /// Branch whose head moves.
    pub branch: String,
    /// Ordinal of the new commit on the branch.
    pub cseq: u64,
    /// Head the flush was built on (compare-and-set).
    pub expected_head: u64,
    /// Changed objects.
    pub objects: Vec<ObjectRow>,
    /// Appended ledger entries, in order.
    pub entries: Vec<EntryRow>,
    /// New tree nodes by hash.
    pub nodes: Vec<(String, Value)>,
    /// Effects released with the commit (STD-TXN-050): `{effect_id, type, branch, cseq,
    /// object_id?, payload?}`.
    pub outbox: Vec<Value>,
    /// Idempotency record of the commit (STD-TXN-040): `(scope, key, request hash,
    /// outcome)`.
    pub idempotency: Option<(String, String, String, Value)>,
    /// When the idempotency record expires (DSN-DVM-531): the commit's transaction time
    /// plus the VAE's retention; a record without one does not expire.
    pub idempotency_expires: Option<String>,
    /// Derivation records of the commit (STD-TXN-030): `{id, record, inputs, outputs}`.
    pub derivations: Vec<Value>,
    /// Future segment starts to emit BecameEffective for (STD-TIME-050): `{key: [branch,
    /// object_id, from, version], class, instant}`.
    pub timers: Vec<Value>,
    /// Delta rows of the appended entries for the balance projections maintained with the
    /// commit (DSN-DVM-420), computed by the store's projector (`project`).
    pub deltas: Vec<DeltaRow>,
    /// The timers, correlation keys and event records of the work items the commit wrote
    /// (DSN-DVM-751, -752; PH-2 step 6d).
    pub work: WorkWrite,
}

/// The delta rows of the entries of a flush: those the projector installed in the store
/// computes, none without one (DSN-DVM-420).
pub fn project(store: &dyn Store, entries: &[EntryRow]) -> Result<Vec<DeltaRow>, BpaError> {
    match store.projector() {
        Some(p) if !entries.is_empty() => p.deltas(entries),
        _ => Ok(Vec::new()),
    }
}

fn no_transaction() -> BpaError {
    BpaError::new("ADAPTER.UNSUPPORTED", "no store transaction is open")
}

fn nested_transaction() -> BpaError {
    BpaError::new("ADAPTER.UNSUPPORTED", "a store transaction is already open")
}

fn no_projections() -> BpaError {
    BpaError::new(
        "NOD.STORAGE_UNAVAILABLE",
        "the store keeps no balance projections",
    )
}

/// Settings key of the steps of class changes in the default implementation.
const SCHEMA_STEPS: &str = "schema_steps";

/// Storage of versions, commits, branches, kernel indexes and tree nodes.
///
/// "Local" reads see only the rows written on the named branch with `cseq` at most the
/// given ordinal.
pub trait Store {
    /// Remove all data (adapter `reset`, STD-CONF-002).
    fn reset(&mut self) -> Result<(), BpaError>;

    // ---- store transactions (PH-3 step 6b, DEC-124; finding PK-3 of PH-2 step 7c). A
    // step of the kernel that is several commits and records — the merge of a Buk change
    // set (STD-PKG-020) — is applied whole or not at all. ----

    /// Begin a store transaction: every write of this store until [`Store::tx_commit`]
    /// becomes durable with it, and [`Store::tx_rollback`] leaves the store as it was at
    /// the begin. Reads of this store see the writes of the transaction; other handles of
    /// the same data see them from the commit on. Transactions do not nest
    /// (`ADAPTER.UNSUPPORTED`). `false` when the store has no transactions — a wrapper
    /// used by tools — and nothing was begun.
    fn tx_begin(&mut self) -> Result<bool, BpaError> {
        Ok(false)
    }
    /// Make the writes of the open transaction durable.
    fn tx_commit(&mut self) -> Result<(), BpaError> {
        Err(no_transaction())
    }
    /// Take back every write of the open transaction.
    fn tx_rollback(&mut self) -> Result<(), BpaError> {
        Err(no_transaction())
    }
    /// A version record by hash.
    fn version(&mut self, hash: &str) -> Result<Value, BpaError>;
    /// Several versions at once (the candidates of a query; step 13d): `(hash, version)`
    /// for every hash found. The default reads them one by one.
    fn versions(&mut self, hashes: &[String]) -> Result<Vec<(String, Value)>, BpaError> {
        let mut out = Vec::with_capacity(hashes.len());
        for h in hashes {
            if let Ok(v) = self.version(h) {
                out.push((h.clone(), v));
            }
        }
        Ok(out)
    }
    /// A commit record by identifier.
    fn commit(&mut self, id: u64) -> Result<Value, BpaError>;
    /// The small members of a commit record without its write set: `{branch, cseq,
    /// commit_id, tx_time, parents}` (history walks and snapshot selection read these
    /// alone; step 13d). The default reads the full record.
    fn commit_meta(&mut self, id: u64) -> Result<Value, BpaError> {
        let c = self.commit(id)?;
        let mut out = serde_json::Map::new();
        for k in ["branch", "cseq", "commit_id", "tx_time", "parents"] {
            if let Some(v) = c.get(k) {
                out.insert(k.to_string(), v.clone());
            }
        }
        Ok(Value::Object(out))
    }
    /// The commit identifier (content ID) of a commit, without the rest of its record
    /// (the evaluation evidence of a read, STD-TIME-015).
    fn commit_id(&mut self, id: u64) -> Result<String, BpaError> {
        Ok(self.commit(id)?["commit_id"]
            .as_str()
            .unwrap_or_default()
            .to_string())
    }
    /// The commit of a branch with the given ordinal, among the branch's own commits.
    fn commit_at(&mut self, branch: &str, cseq: u64) -> Result<Option<u64>, BpaError>;
    /// The commit with a commit identifier (content ID), on any branch.
    fn commit_by_id(&mut self, commit_id: &str) -> Result<Option<u64>, BpaError>;
    /// A fresh commit identifier.
    fn next_commit_id(&mut self) -> Result<u64, BpaError>;
    /// A branch reference.
    fn branch(&mut self, name: &str) -> Result<Option<BranchRef>, BpaError>;
    /// Names of every branch, sorted (tenant roots and key rotation, STD-PROOF-030).
    fn branch_names(&mut self) -> Result<Vec<String>, BpaError>;
    /// Create a branch; false when the name exists.
    fn create_branch(&mut self, name: &str, r: &BranchRef) -> Result<bool, BpaError>;
    /// Remove a branch that nothing was made from (the sandbox of a trial, STD-PKG-020
    /// since 1.0-rc12): the name no longer names a branch and may be used again; what was
    /// written on the branch is not readable any more. A store that cannot remove a branch
    /// leaves it (the default).
    fn drop_branch(&mut self, _name: &str) -> Result<(), BpaError> {
        Ok(())
    }
    /// Write a flush atomically; false (nothing written) when the head moved.
    fn flush(&mut self, f: &Flush) -> Result<bool, BpaError>;
    /// Write consecutive flushes (group commit, DSN-DVM-006); false when a head moved.
    /// The default writes them one by one; PostgreSQL writes them in one transaction.
    fn flush_many(&mut self, fs: &[Flush]) -> Result<bool, BpaError> {
        for f in fs {
            if !self.flush(f)? {
                return Ok(false);
            }
        }
        Ok(true)
    }
    /// The local row of one object: `Some(state or None)` when the branch has one.
    fn object(
        &mut self,
        branch: &str,
        cseq: u64,
        object_id: &str,
    ) -> Result<Option<Option<Value>>, BpaError>;
    /// All local object rows visible at `cseq`, optionally of one class.
    fn objects(
        &mut self,
        branch: &str,
        cseq: u64,
        class: Option<&str>,
    ) -> Result<Vec<(String, Option<Value>)>, BpaError>;
    /// The local rows of the objects of `class` whose row visible at `cseq` carries `slug`
    /// (URI resolution, PH-2 step 0b). Shadowing by a child branch is the caller's: the
    /// rows are candidates, checked against the state at the coordinate.
    fn objects_by_slug(
        &mut self,
        branch: &str,
        cseq: u64,
        class: &str,
        slug: &str,
    ) -> Result<Vec<(String, Option<Value>)>, BpaError> {
        Ok(self
            .objects(branch, cseq, Some(class))?
            .into_iter()
            .filter(|(_, v)| {
                v.as_ref()
                    .and_then(|v| v.get("slug"))
                    .and_then(Value::as_str)
                    == Some(slug)
            })
            .collect())
    }
    /// The local rows of the given objects visible at `cseq`, in one round trip where the
    /// backend allows it (objects without a local row are left out).
    fn objects_by_id(
        &mut self,
        branch: &str,
        cseq: u64,
        ids: &[String],
    ) -> Result<Vec<(String, Option<Value>)>, BpaError> {
        let mut out = Vec::new();
        for id in ids {
            if let Some(row) = self.object(branch, cseq, id)? {
                out.push((id.clone(), row));
            }
        }
        Ok(out)
    }
    /// The number of local object rows visible at `cseq`, optionally of one class (the
    /// scan estimate of the query planner, DSN-DVM-903).
    fn count_objects(
        &mut self,
        branch: &str,
        cseq: u64,
        class: Option<&str>,
    ) -> Result<u64, BpaError> {
        Ok(self.objects(branch, cseq, class)?.len() as u64)
    }
    /// Whether `field_scan` and `field_keys` answer (the backend keeps field indexes).
    fn has_field_index(&self) -> bool {
        false
    }
    /// The local rows of the objects of `class` carrying one of `slugs` at `cseq`, in one
    /// round trip where the backend allows it (the slug lookups of a commit's checks, PH-2
    /// step 0b-1b). The default asks one slug at a time.
    fn objects_by_slugs(
        &mut self,
        branch: &str,
        cseq: u64,
        class: &str,
        slugs: &[String],
    ) -> Result<Vec<(String, Option<Value>)>, BpaError> {
        let mut out = Vec::new();
        for slug in slugs {
            out.extend(self.objects_by_slug(branch, cseq, class, slug)?);
        }
        Ok(out)
    }
    /// The rows of a field index of the given classes at `cseq` whose value key is one of
    /// `keys`, as `(object_id, value key)`, in one round trip where the backend allows it;
    /// `None` without field indexes. The default scans one key at a time.
    fn field_keys(
        &mut self,
        branch: &str,
        cseq: u64,
        classes: &[String],
        field: &str,
        keys: &[Vec<u8>],
    ) -> Result<Option<FieldRows>, BpaError> {
        let mut out = Vec::new();
        for k in keys {
            let Some(rows) = self.field_scan(
                branch,
                cseq,
                classes,
                field,
                Some(k),
                Some(k),
                usize::MAX >> 2,
            )?
            else {
                return Ok(None);
            };
            out.extend(rows);
        }
        Ok(Some(out))
    }
    /// A declared field index of the given classes at `cseq`: the objects whose head
    /// version has a value key in `[lo, hi]` (either bound open when `None`), as
    /// `(object_id, value key)` in key order then object order, at most `limit` rows
    /// (DSN-DVM-902). A backend without field indexes returns `None`.
    #[allow(clippy::too_many_arguments)]
    fn field_scan(
        &mut self,
        _branch: &str,
        _cseq: u64,
        _classes: &[String],
        _field: &str,
        _lo: Option<&[u8]>,
        _hi: Option<&[u8]>,
        _limit: usize,
    ) -> Result<Option<FieldRows>, BpaError> {
        Ok(None)
    }
    /// Write field-index rows `(class, field, value key, object)` open from `cseq` for
    /// objects whose heads exist (the rebuild of a declared index over existing objects,
    /// DSN-DVM-902; PH-1 step 13d). No open row is closed: the rows of other fields stand.
    fn put_field_rows(
        &mut self,
        _branch: &str,
        _cseq: u64,
        _rows: &[(String, String, Vec<u8>, String)],
    ) -> Result<(), BpaError> {
        Err(BpaError::new(
            "NOD.STORAGE_UNAVAILABLE",
            "the store cannot rebuild field indexes",
        ))
    }
    /// Replace the open field-index rows of the objects of `classes` on a branch (the
    /// re-indexing of a class after a schema step: a field index is an index over the
    /// lensed body, STD-CLS-061 since 1.0-rc12). The open rows of the classes close at
    /// `cseq` — one that opened at `cseq` is removed — and `rows` open from `cseq`, so the
    /// index answers for the branch from that commit on.
    fn replace_field_rows(
        &mut self,
        _branch: &str,
        _cseq: u64,
        _classes: &[String],
        _rows: &[(String, String, Vec<u8>, String)],
    ) -> Result<(), BpaError> {
        Err(BpaError::new(
            "NOD.STORAGE_UNAVAILABLE",
            "the store cannot rebuild field indexes",
        ))
    }
    /// Local ledger entries up to `cseq` in append order, optionally of one ledger key or
    /// with one entry identifier.
    fn entries(
        &mut self,
        branch: &str,
        cseq: u64,
        key: Option<(&str, &str)>,
        entry_id: Option<&str>,
    ) -> Result<Vec<Value>, BpaError>;
    /// Local ledger entries of the commits `after < cseq <= upto` in append order (the
    /// chunks of a projection backfill, FR-EVT-072; PH-2 step 6e).
    fn entries_between(
        &mut self,
        branch: &str,
        after: u64,
        upto: u64,
    ) -> Result<Vec<Value>, BpaError> {
        Ok(self
            .entries(branch, upto, None, None)?
            .into_iter()
            .filter(|e| e.get("cseq").and_then(Value::as_u64).unwrap_or_default() > after)
            .collect())
    }
    /// A stored tree node.
    fn node(&mut self, hash: &str) -> Result<Value, BpaError>;
    /// Store a value under a key (class declarations, adapter clock).
    fn put_meta(&mut self, key: &str, value: &Value) -> Result<(), BpaError>;
    /// Read a value stored with `put_meta`.
    fn meta(&mut self, key: &str) -> Result<Option<Value>, BpaError>;
    /// Backend name for reports.
    fn backend(&self) -> &'static str;
    /// Authority of the VAE (STD-ADDR-001); `acme` for the conformance vectors.
    fn authority(&self) -> String {
        "acme".into()
    }
    /// Slugs the versions of an object ever carried (STD-ADDR-001 redirects).
    fn object_slugs(&mut self, object_id: &str) -> Result<Vec<String>, BpaError>;

    // ---- metadata records (DEC-054). The defaults keep them under settings keys; the
    // PostgreSQL adapter keeps them in their tables. ----

    /// Branch metadata record (`kind`, `created_at`, `active_at`, `parent_line`,
    /// `created_from`).
    fn branch_meta_rec(&mut self, name: &str) -> Result<Option<Value>, BpaError> {
        self.meta(&format!("branch:{name}"))
    }
    /// Store a branch metadata record.
    fn put_branch_meta_rec(&mut self, name: &str, rec: &Value) -> Result<(), BpaError> {
        self.put_meta(&format!("branch:{name}"), rec)
    }
    /// A tag record.
    fn tag_rec(&mut self, name: &str) -> Result<Option<Value>, BpaError> {
        self.meta(&format!("tag:{name}"))
    }
    /// Store a tag record.
    fn put_tag_rec(&mut self, name: &str, rec: &Value) -> Result<(), BpaError> {
        self.put_meta(&format!("tag:{name}"), rec)
    }
    /// Names of every tag, sorted, deleted ones included (archive export, STD-PROOF-070).
    fn tag_names(&mut self) -> Result<Vec<String>, BpaError>;
    /// A process record.
    fn process_rec(&mut self, id: &str) -> Result<Option<Value>, BpaError> {
        self.meta(&format!("process:{id}"))
    }
    /// Store a process record (new or updated).
    fn put_process_rec(&mut self, id: &str, rec: &Value) -> Result<(), BpaError> {
        if self.meta(&format!("process:{id}"))?.is_none() {
            let mut ids: Vec<Value> = self
                .meta("processes")?
                .and_then(|v| v.as_array().cloned())
                .unwrap_or_default();
            ids.push(Value::String(id.to_string()));
            self.put_meta("processes", &Value::Array(ids))?;
        }
        self.put_meta(&format!("process:{id}"), rec)
    }
    /// Identifiers of the recorded processes, in order of recording.
    fn process_ids(&mut self) -> Result<Vec<String>, BpaError> {
        Ok(self
            .meta("processes")?
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect())
    }
    /// A change-set record (`target`, `merge`).
    fn change_set_rec(&mut self, id: &str) -> Result<Option<Value>, BpaError> {
        self.meta(&format!("cs:{id}"))
    }
    /// Store a change-set record.
    fn put_change_set_rec(&mut self, id: &str, rec: &Value) -> Result<(), BpaError> {
        self.put_meta(&format!("cs:{id}"), rec)
    }
    /// A derivation record with its inputs (`{record, inputs}`), written by a flush.
    fn derivation_rec(&mut self, id: &str) -> Result<Option<Value>, BpaError> {
        self.meta(&format!("derivation:{id}"))
    }

    // ---- pending changes (STD-TXN-060, DSN-DVM-550…552; PH-2 step 4b, DEC-101). The
    // defaults keep them under settings keys; the PostgreSQL adapter keeps the index
    // columns in `pending_change` and the record as a chunk. ----

    /// A pending-change record with its `revision`.
    fn pending_change_rec(&mut self, id: &str) -> Result<Option<Value>, BpaError> {
        self.meta(&format!("pending:{id}"))
    }
    /// Store a pending-change record when the stored revision is `expect` (`None`: the
    /// record is new); the record carries its new `revision`. Returns false, storing
    /// nothing, when another writer came first: every transition of a pending change is
    /// such a compare-and-set, so two nodes never both apply or end one (DSN-DVM-551).
    fn put_pending_change_rec(
        &mut self,
        id: &str,
        rec: &Value,
        expect: Option<u64>,
    ) -> Result<bool, BpaError> {
        let key = format!("pending:{id}");
        let stored = self
            .meta(&key)?
            .map(|r| r["revision"].as_u64().unwrap_or(0));
        if stored != expect {
            return Ok(false);
        }
        if stored.is_none() {
            let mut ids: Vec<Value> = self
                .meta("pendings")?
                .and_then(|v| v.as_array().cloned())
                .unwrap_or_default();
            ids.push(Value::String(id.to_string()));
            self.put_meta("pendings", &Value::Array(ids))?;
        }
        self.put_meta(&key, rec)?;
        Ok(true)
    }
    /// Identifiers of the pending changes that match a filter, in order of creation.
    fn pending_change_ids(&mut self, filter: &PendingFilter) -> Result<Vec<String>, BpaError> {
        let ids: Vec<String> = self
            .meta("pendings")?
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect();
        let mut out = Vec::new();
        for id in ids {
            let Some(rec) = self.meta(&format!("pending:{id}"))? else {
                continue;
            };
            if filter.matches(&rec) {
                out.push(id);
                if filter.limit.is_some_and(|n| out.len() >= n) {
                    break;
                }
            }
        }
        Ok(out)
    }
    /// A record stored as a chunk under its content ID (journals, metering and
    /// verification records; DSN-DVM-630).
    fn record(&mut self, id: &str) -> Result<Option<Value>, BpaError> {
        self.meta(&format!("record:{id}"))
    }
    /// Store a record as a chunk; returns its content ID.
    fn put_record(&mut self, value: &Value) -> Result<String, BpaError> {
        let id = ubos_types::content_id("ubos.chunk.v1", value)?;
        self.put_meta(&format!("record:{id}"), value)?;
        Ok(id)
    }
    /// The released effects not yet acknowledged, in release order.
    fn outbox_pending(&mut self) -> Result<Vec<Value>, BpaError> {
        let acked: std::collections::HashSet<String> = self
            .meta("acked")?
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect();
        Ok(self
            .meta("outbox")?
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default()
            .into_iter()
            .filter(|e| {
                !acked.contains(
                    e.get("effect_id")
                        .and_then(Value::as_str)
                        .unwrap_or_default(),
                )
            })
            .collect())
    }
    /// The effects a commit released, acknowledged or not, in release order (the events
    /// subscriptions of UBTP, STD-PROTO-012: a host acknowledges the outbox after every
    /// operation, so the pending list alone loses them). Commit sequence 0 gives the effects
    /// released without a commit (STD-TIME-050).
    fn outbox_released(&mut self, branch: &str, cseq: u64) -> Result<Vec<Value>, BpaError> {
        Ok(self
            .meta("outbox")?
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default()
            .into_iter()
            .filter(|e| {
                // an effect released without a commit (STD-TIME-050) has no `cseq`: it is
                // read under 0, as PostgreSQL stores it
                e.get("branch").and_then(Value::as_str) == Some(branch)
                    && e.get("cseq").and_then(Value::as_u64).unwrap_or(0) == cseq
            })
            .collect())
    }
    /// The effects released on a branch with the commits `from..=to`, acknowledged or not,
    /// in release order, at most `limit` (the replay of events to a subscription,
    /// FR-EVT-071; PH-2 step 6e). Commit sequence 0 holds the effects released without a
    /// commit, as in `outbox_released`.
    fn outbox_between(
        &mut self,
        branch: &str,
        from: u64,
        to: u64,
        limit: usize,
    ) -> Result<Vec<Value>, BpaError> {
        let mut out: Vec<(u64, usize, Value)> = self
            .meta("outbox")?
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default()
            .into_iter()
            .enumerate()
            .filter_map(|(n, e)| {
                let c = e.get("cseq").and_then(Value::as_u64).unwrap_or(0);
                (e.get("branch").and_then(Value::as_str) == Some(branch) && c >= from && c <= to)
                    .then_some((c, n, e))
            })
            .collect();
        out.sort_by_key(|(c, n, _)| (*c, *n));
        Ok(out.into_iter().take(limit).map(|(_, _, e)| e).collect())
    }
    /// Claim up to `n` released effects that are not acknowledged and not under another
    /// holder's live claim, for `holder` until `now_ms + lease_ms` (IF-DVM-033). Per-key
    /// order: an effect is claimable only when no earlier unacknowledged effect of the same
    /// object is held by another holder, so releasers on several nodes keep each object's
    /// order. Each row carries its `attempts`.
    fn outbox_claim(
        &mut self,
        holder: &str,
        now_ms: i64,
        lease_ms: i64,
        n: usize,
    ) -> Result<Vec<Value>, BpaError> {
        let pending = self.outbox_pending()?;
        let mut claims = self
            .meta("outbox_claims")?
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default();
        let mut blocked: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut out = Vec::new();
        for e in pending {
            if out.len() >= n {
                break;
            }
            let id = e
                .get("effect_id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let key = e
                .get("object_id")
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| id.clone());
            let c = claims.get(&id).cloned().unwrap_or(Value::Null);
            let live_other = c.get("until").and_then(Value::as_i64).unwrap_or(0) > now_ms
                && c.get("holder").and_then(Value::as_str) != Some(holder);
            if live_other {
                blocked.insert(key);
                continue;
            }
            if blocked.contains(&key) {
                continue;
            }
            let attempts = c.get("attempts").and_then(Value::as_u64).unwrap_or(0) + 1;
            claims.insert(
                id,
                serde_json::json!({"holder": holder, "until": now_ms + lease_ms, "attempts": attempts}),
            );
            let mut row = e;
            row["attempts"] = Value::from(attempts);
            out.push(row);
        }
        if !out.is_empty() {
            self.put_meta("outbox_claims", &Value::Object(claims))?;
        }
        Ok(out)
    }
    /// Release effects outside a flush (BecameEffective events). An effect whose
    /// identifier the outbox already holds is not added again.
    fn outbox_push(&mut self, items: &[Value]) -> Result<(), BpaError> {
        let mut all = self
            .meta("outbox")?
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        // an effect released again under its identifier is the same effect (STD-TXN-050)
        for e in items {
            let id = e.get("effect_id").filter(|v| !v.is_null());
            if id.is_none() || !all.iter().any(|x| x.get("effect_id") == id) {
                all.push(e.clone());
            }
        }
        self.put_meta("outbox", &Value::Array(all))
    }
    /// Acknowledge effects; false when one is unknown (nothing acknowledged then).
    fn outbox_ack(&mut self, ids: &[String]) -> Result<bool, BpaError> {
        let known: std::collections::HashSet<String> = self
            .meta("outbox")?
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(|e| {
                e.get("effect_id")
                    .and_then(Value::as_str)
                    .map(str::to_string)
            })
            .collect();
        if ids.iter().any(|x| !known.contains(x)) {
            return Ok(false);
        }
        let mut acked: Vec<Value> = self
            .meta("acked")?
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        acked.extend(ids.iter().map(|x| Value::String(x.clone())));
        self.put_meta("acked", &Value::Array(acked))?;
        Ok(true)
    }
    /// All pending timers (`{id, key, class, instant}`).
    fn timers(&mut self) -> Result<Vec<Value>, BpaError> {
        Ok(self
            .meta("schedule")?
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default())
    }
    /// Remove timers by identifier.
    fn remove_timers(&mut self, ids: &[String]) -> Result<(), BpaError> {
        let keep: Vec<Value> = self
            .timers()?
            .into_iter()
            .filter(|t| {
                !ids.iter()
                    .any(|i| t.get("id").and_then(Value::as_str) == Some(i))
            })
            .collect();
        self.put_meta("schedule", &Value::Array(keep))
    }
    /// An idempotency record (`hash`, `result`, `expires_at`), written by a flush.
    fn idempotency_rec(&mut self, scope: &str, key: &str) -> Result<Option<Value>, BpaError> {
        self.meta(&format!("idem:{scope}:{key}"))
    }
    /// Store the idempotency record of an operation that is not one commit (a composite
    /// operation, STD-TXN-040 since 1.0-rc9): `hash` of the request, the `result` of the
    /// operation and the expiry. False when a record of the key that has not expired at
    /// `now` exists; nothing is written then.
    fn put_idempotency(
        &mut self,
        scope: &str,
        key: &str,
        hash: &str,
        result: &Value,
        expires_at: Option<&str>,
        now: &str,
    ) -> Result<bool, BpaError> {
        let name = format!("idem:{scope}:{key}");
        if self.meta(&name)?.is_some_and(|known| !expired(&known, now)) {
            return Ok(false);
        }
        let mut rec = serde_json::json!({"hash": hash, "result": result});
        if let Some(e) = expires_at {
            rec["expires_at"] = serde_json::json!(e);
        }
        self.put_meta(&name, &rec)?;
        Ok(true)
    }
    /// Remove the idempotency records of this VAE that expired at `now` (DSN-DVM-531);
    /// the number removed.
    fn sweep_idempotency(&mut self, _now: &str) -> Result<u64, BpaError> {
        Ok(0)
    }
    /// Tenant and VAE of a kernel store (verifiers and the storage suite), if any.
    fn scope(&self) -> Option<kernel::Scope> {
        None
    }
    /// The node signer a host installed (DSN-NOD-134); none in the conformance adapter,
    /// which signs with the node record of STD-CONF-005.
    fn signer(&self) -> Option<std::sync::Arc<dyn node::NodeSigner>> {
        None
    }

    // ---- balance projections (DSN-DVM-420, -423; PH-2 step 3e) ----

    /// The projector the engine installed: it computes the delta rows of a flush.
    fn projector(&self) -> Option<std::sync::Arc<dyn Projector>> {
        None
    }
    /// Install or remove the projector.
    fn set_projector(&mut self, _projector: Option<std::sync::Arc<dyn Projector>>) {}
    /// The local sums of a projection on a branch: per group key, field and unit, the sum
    /// of the delta rows of the commits up to `cseq` with a valid time of at most `asof`
    /// (any when `None`), of one group key or of all. Keys without a delta at the
    /// coordinates are left out.
    fn balance_rows(
        &mut self,
        _branch: &str,
        _cseq: u64,
        _projection: &str,
        _key: Option<&str>,
        _asof: Option<&str>,
    ) -> Result<Vec<BalanceRow>, BpaError> {
        Err(no_projections())
    }
    /// The local delta rows of a projection on a branch with their commit ordinals (the
    /// verifier, DSN-DVM-092).
    fn delta_rows(
        &mut self,
        _branch: &str,
        _projection: &str,
    ) -> Result<Vec<(u64, DeltaRow)>, BpaError> {
        Err(no_projections())
    }
    /// The local checkpoint rows of a projection on a branch.
    fn checkpoint_rows(
        &mut self,
        _branch: &str,
        _projection: &str,
    ) -> Result<Vec<CheckpointRow>, BpaError> {
        Err(no_projections())
    }
    /// Write delta rows of a projection on a branch outside a flush (DSN-DVM-423). With
    /// `replace`, the rows and checkpoints the projection has on the branch are replaced
    /// by `rows` in one step: a reader sees the old rows or the new ones, never a part.
    fn put_deltas(
        &mut self,
        _branch: &str,
        _projection: &str,
        _rows: &[(u64, DeltaRow)],
        _replace: bool,
    ) -> Result<(), BpaError> {
        Err(no_projections())
    }
    /// Replace the delta rows a projection has on a branch for the commits
    /// `after < cseq <= upto` by `rows`, and remove its checkpoints after `after`, in one
    /// step (a chunk of a backfill, FR-EVT-072; PH-2 step 6e). The rows of a commit are a
    /// function of its entries, so a chunk written twice, or over rows a flush wrote,
    /// leaves the same rows.
    fn put_deltas_range(
        &mut self,
        _branch: &str,
        _projection: &str,
        _after: u64,
        _upto: u64,
        _rows: &[(u64, DeltaRow)],
    ) -> Result<(), BpaError> {
        Err(no_projections())
    }
    /// Write a checkpoint at `cseq` for every group key of a projection on a branch that
    /// has at least `every` delta rows after its last checkpoint (DSN-DVM-420); the number
    /// of keys checkpointed.
    fn checkpoint_deltas(
        &mut self,
        _branch: &str,
        _projection: &str,
        _cseq: u64,
        _every: u64,
    ) -> Result<u64, BpaError> {
        Err(no_projections())
    }
    /// Remove the rows and checkpoints of a projection on every branch.
    fn drop_deltas(&mut self, _projection: &str) -> Result<(), BpaError> {
        Err(no_projections())
    }

    // ---- connector calls before commit and exchanges (STD-TXN-051, STD-ISA-090,
    // DSN-DVM-536; PH-2 step 6b, DEC-105). The defaults keep them under settings keys; the
    // PostgreSQL adapter keeps them in the tables `connector_call` and
    // `connector_exchange`. ----

    /// The record of the connector calls a process made before its commit, with its
    /// `revision`.
    fn connector_calls_rec(&mut self, process: &str) -> Result<Option<Value>, BpaError> {
        calls::rec(self, process)
    }
    /// Store the record of a process when the stored revision is `expect` (`None`: the
    /// record is new); the record carries its new `revision`, its `state` and its
    /// `lease_until`. Returns false, storing nothing, when another writer came first.
    fn put_connector_calls_rec(
        &mut self,
        process: &str,
        rec: &Value,
        expect: Option<u64>,
    ) -> Result<bool, BpaError> {
        calls::put(self, process, rec, expect)
    }
    /// The processes whose record is `open` or `committing` with a lease that passed at
    /// `now`, oldest first, at most `limit`: processes that did not end.
    fn due_connector_calls(&mut self, now: &str, limit: usize) -> Result<Vec<String>, BpaError> {
        calls::due(self, now, limit)
    }
    /// Append an exchange with the outside world to the record of exchanges.
    fn push_exchange(&mut self, rec: &Value) -> Result<(), BpaError> {
        calls::push_exchange(self, rec)
    }
    /// The recorded exchanges in order.
    fn exchanges(&mut self) -> Result<Vec<Value>, BpaError> {
        calls::exchanges(self)
    }

    // ---- work timers and delegations (DSN-DVM-744, -745, -751; PH-2 step 4d). The
    // defaults keep them under settings keys; the PostgreSQL adapter keeps them in the
    // tables `work_timer` and `delegation`. ----

    /// Replace the timers of a work item on `main`: `(step, due_at)` each, `due_at` a
    /// canonical instant. An empty list removes them.
    fn put_work_timers(&mut self, target: &str, timers: &[(u32, String)]) -> Result<(), BpaError> {
        work::put_timers(self, work::MAIN, target, timers)
    }
    /// The timers due at `now` on every branch, earliest first (then by branch, target
    /// and step), at most `limit`: `{branch, target, step, due_at, token, holder?,
    /// lease_until?}` each.
    fn due_work_timers(&mut self, now: &str, limit: usize) -> Result<Vec<Value>, BpaError> {
        work::due_timers(self, Some(now), None, limit)
    }
    /// The timers of one work item, by due time.
    fn work_timers(&mut self, target: &str) -> Result<Vec<Value>, BpaError> {
        work::due_timers(self, None, Some(target), usize::MAX)
    }
    /// Remove one timer of a work item on `main`; whether it existed.
    fn remove_work_timer(&mut self, target: &str, step: u32) -> Result<bool, BpaError> {
        work::remove_timer(self, work::MAIN, target, step)
    }
    /// Remove one timer of a work item on a branch; whether it existed.
    fn remove_work_timer_on(
        &mut self,
        branch: &str,
        target: &str,
        step: u32,
    ) -> Result<bool, BpaError> {
        work::remove_timer(self, branch, target, step)
    }
    /// Set one timer of a work item on a branch and leave its other timers as they are:
    /// a timer whose due time moves loses its lease and keeps its token.
    fn set_work_timer_on(
        &mut self,
        branch: &str,
        target: &str,
        step: u32,
        due_at: &str,
    ) -> Result<(), BpaError> {
        work::set_timer(self, branch, target, step, due_at)
    }
    // ---- recorded outcomes of saga attempts (STD-TXN-081; PH-2 step 6c, DEC-105). The
    // defaults keep them under settings keys; the PostgreSQL adapter keeps the table
    // `saga_outcome`. ----

    /// The outcome recorded under the key `{branch, saga, step, attempt, phase}`.
    fn saga_outcome(&mut self, key: &Value) -> Result<Option<Value>, BpaError> {
        sagas::get(self, key)
    }
    /// Record an outcome `{branch, saga, step, attempt, phase, outcome, …}` when its key is
    /// free. Returns false, storing nothing, when the key has an outcome.
    fn put_saga_outcome(&mut self, rec: &Value) -> Result<bool, BpaError> {
        sagas::put(self, rec)
    }
    /// The recorded outcomes of a saga on a branch, in the order recorded.
    fn saga_outcomes(&mut self, branch: &str, saga: &str) -> Result<Vec<Value>, BpaError> {
        sagas::list(self, branch, saga)
    }
    // ---- steps of class changes (STD-CLS-050, -061; PH-2 step 7b, DEC-107). The defaults
    // keep them under a settings key; the PostgreSQL adapter keeps the table
    // `schema_step`. ----

    /// The steps of the classes, `{class, schema_version, step}` each, by class and
    /// schema version reached.
    fn schema_steps(&mut self) -> Result<Vec<Value>, BpaError> {
        Ok(self
            .meta(SCHEMA_STEPS)?
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default())
    }
    /// Store the step of a class that leads to `schema_version`, replacing one stored
    /// under the same class and schema version.
    fn put_schema_step(
        &mut self,
        class: &str,
        schema_version: i64,
        step: &Value,
    ) -> Result<(), BpaError> {
        let mut all = self.schema_steps()?;
        all.retain(|r| !(r["class"] == class && r["schema_version"] == schema_version));
        all.push(
            serde_json::json!({"class": class, "schema_version": schema_version, "step": step}),
        );
        all.sort_by_key(|r| {
            (
                r["class"].as_str().unwrap_or_default().to_string(),
                r["schema_version"].as_i64().unwrap_or_default(),
            )
        });
        self.put_meta(SCHEMA_STEPS, &Value::Array(all))
    }
    // ---- Buk packages (STD-PKG-002, -020; PH-2 step 7c, DEC-107). What a VAE keeps of
    // its Buks beside the installation records: the DID documents it trusts (`trust`), the
    // Buk that declared a class (`class`), the archives by root (`archive`) and what a
    // change set stages (`staged`). The defaults keep one settings key per record; the
    // PostgreSQL adapter keeps the table `buk_record`. ----

    /// The record of a kind under a key.
    fn buk_rec(&mut self, kind: &str, key: &str) -> Result<Option<Value>, BpaError> {
        self.meta(&format!("buk:{kind}:{key}"))
    }
    /// Store the record of a kind under a key, replacing the one stored.
    fn put_buk_rec(&mut self, kind: &str, key: &str, value: &Value) -> Result<(), BpaError> {
        let index = format!("buk:{kind}");
        let mut keys = self
            .meta(&index)?
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        if !keys.iter().any(|k| k == key) {
            keys.push(Value::String(key.to_string()));
            keys.sort_by(|a, b| a.as_str().cmp(&b.as_str()));
            self.put_meta(&index, &Value::Array(keys))?;
        }
        self.put_meta(&format!("buk:{kind}:{key}"), value)
    }
    /// The records of a kind, `(key, record)` ordered by key.
    fn buk_recs(&mut self, kind: &str) -> Result<Vec<(String, Value)>, BpaError> {
        let keys = self
            .meta(&format!("buk:{kind}"))?
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        let mut out = Vec::with_capacity(keys.len());
        for k in keys.iter().filter_map(Value::as_str) {
            if let Some(v) = self.meta(&format!("buk:{kind}:{k}"))? {
                out.push((k.to_string(), v));
            }
        }
        Ok(out)
    }
    /// Add one to a counter of the VAE's settings and return it (1 the first time). The
    /// increment is atomic on a shared backend: two engines never get the same number
    /// (the epoch of generated process identifiers, finding S5-10).
    fn next_counter(&mut self, key: &str) -> Result<u64, BpaError> {
        let n = self.meta(key)?.and_then(|v| v.as_u64()).unwrap_or_default() + 1;
        self.put_meta(key, &serde_json::json!(n))?;
        Ok(n)
    }
    /// Write the work rows and event records of a commit on `branch` outside a flush (a
    /// rebuild of the rows from the items, an event that woke no step).
    fn put_work(&mut self, branch: &str, write: &WorkWrite) -> Result<(), BpaError> {
        work::put_write(self, branch, write)
    }
    /// Claim up to `limit` timers due at `now` that no lease holds, earliest first, for
    /// `holder` until `lease_until` (IF-DVM-034): the rows of [`Store::due_work_timers`]
    /// with the new `token` of each.
    fn claim_work_timers(
        &mut self,
        now: &str,
        holder: &str,
        lease_until: &str,
        limit: usize,
    ) -> Result<Vec<Value>, BpaError> {
        work::claim_timers(self, now, holder, lease_until, limit)
    }
    /// The steps that wait for an event type and canonical key on a branch, the longest
    /// wait first: `{branch, target, step, event_type, key, since}` each (DSN-DVM-752).
    fn work_waits(
        &mut self,
        branch: &str,
        event_type: &str,
        key: &str,
        limit: usize,
    ) -> Result<Vec<Value>, BpaError> {
        work::waits(self, branch, event_type, key, limit)
    }
    /// The record of a delivered event.
    fn work_event(&mut self, event_id: &str) -> Result<Option<Value>, BpaError> {
        work::event(self, event_id)
    }
    /// The buffered events of a type and canonical key on a branch, in arrival order.
    fn buffered_work_events(
        &mut self,
        branch: &str,
        event_type: &str,
        key: &str,
    ) -> Result<Vec<Value>, BpaError> {
        work::buffered(self, branch, event_type, key)
    }
    /// Remove the event records that arrived before `before`: the settled ones, and with
    /// `buffered` the buffered ones as well. Returns the number removed.
    fn sweep_work_events(&mut self, before: &str, buffered: bool) -> Result<u64, BpaError> {
        work::sweep_events(self, before, buffered)
    }
    /// Record a revision of the delegation of the pair `(delegator, delegate)` of the
    /// record; it replaces the earlier one, which stays in the history. Returns the
    /// revision number, from 1.
    fn put_delegation(&mut self, record: &Value) -> Result<u64, BpaError> {
        work::put_delegation(self, record)
    }
    /// The delegation of a pair in force (its latest revision, with `revision`).
    fn delegation(&mut self, delegator: &str, delegate: &str) -> Result<Option<Value>, BpaError> {
        Ok(work::all_delegations(self)?
            .into_iter()
            .rfind(|r| r["delegator"] == delegator && r["delegate"] == delegate))
    }
    /// The delegations of the VAE ordered by delegator, delegate and revision: the latest
    /// revision of every pair, or with `history` every revision.
    fn delegations(&mut self, history: bool) -> Result<Vec<Value>, BpaError> {
        let all = work::all_delegations(self)?;
        Ok(work::latest(all, history))
    }
}

/// Rows of a field scan: `(object_id, value key)` in key order then object order.
pub type FieldRows = Vec<(String, Vec<u8>)>;
/// The memory store's field index of one branch: `(class, field, value key, object)` →
/// the commit ranges `(cseq_from, cseq_to)` of the head versions carrying the key.
type MemFieldIndex = BTreeMap<(String, String, Vec<u8>, String), Vec<(u64, Option<u64>)>>;
/// An open field-index row of an object in the memory store: `(class, field, value key)`.
type OpenField = (String, String, Vec<u8>);

/// Kernel index rows of one engine object row: head, kind and slug and the valid-time
/// segments come from the engine state (`head`, `kind`, `slug`, `timeline[].{from, to,
/// version}`).
pub fn index_row(o: &ObjectRow) -> Result<kernel::IndexRow, BpaError> {
    let text = |k: &str| {
        o.state
            .as_ref()
            .and_then(|s| s.get(k))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    let (head, segments) = match &o.state {
        None => (None, Vec::new()),
        Some(s) => {
            let head = s
                .get("head")
                .and_then(Value::as_str)
                .map(kernel::hash_of)
                .transpose()?;
            let mut segs = Vec::new();
            for seg in s
                .get("timeline")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                let from = seg.get("from").and_then(Value::as_str).unwrap_or_default();
                let to = seg.get("to").and_then(Value::as_str).map(str::to_string);
                let ver = seg
                    .get("version")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                segs.push((from.to_string(), to, kernel::hash_of(ver)?));
            }
            (head, segs)
        }
    };
    Ok(kernel::IndexRow {
        object_id: o.object_id.clone(),
        class: o.class.clone(),
        present: o.state.is_some(),
        head,
        kind: text("kind"),
        slug: text("slug"),
        instant: o.instant,
        segments,
    })
}

/// The engine's object state from the facts of the kernel indexes (the inverse of
/// [`index_row`]): `None` when the branch holds no version of the object.
pub fn state_of(facts: &kernel::ObjectFacts) -> Option<Value> {
    let head = facts.head.as_ref()?;
    let timeline: Vec<Value> = facts
        .segments
        .iter()
        .map(|(f, t, v)| serde_json::json!({"from": f, "to": t, "version": kernel::hash_text(v)}))
        .collect();
    Some(serde_json::json!({
        "class": facts.class, "kind": facts.kind, "slug": facts.slug,
        "head": kernel::hash_text(head), "timeline": timeline,
    }))
}

/// An object-index row as kept in memory.
#[derive(Debug, Clone)]
struct MemObject {
    cseq_from: u64,
    cseq_to: Option<u64>,
    state: Option<Value>,
}

/// A ledger row as kept in memory.
#[derive(Debug, Clone)]
struct MemEntry {
    cseq: u64,
    entry_id: String,
    class: String,
    ledger_key: String,
    entry: Value,
}

/// In-memory backend with the same row model as PostgreSQL.
#[derive(Default, Clone)]
pub struct MemStore {
    /// The store as it was when the open transaction began ([`Store::tx_begin`]).
    tx: Option<Box<MemStore>>,
    versions: HashMap<String, Value>,
    commits: HashMap<u64, Value>,
    commit_ids: HashMap<u64, String>,
    /// The small members of each commit record (`commit_meta`).
    commit_metas: HashMap<u64, Value>,
    /// Object identifiers by branch and class (the class of an object never changes).
    by_class: HashMap<String, HashMap<String, Vec<String>>>,
    /// Object identifiers by branch, class and slug, for every slug an object had (the
    /// slug index; candidates are checked against the row at the ordinal).
    by_slug: HashMap<String, HashMap<(String, String), Vec<String>>>,
    by_cseq: HashMap<(String, u64), u64>,
    branches: HashMap<String, BranchRef>,
    objects: HashMap<String, BTreeMap<String, Vec<MemObject>>>,
    /// Field index rows by branch: `(class, field, value key, object)` → the commit
    /// ranges `(cseq_from, cseq_to)` of the head versions carrying the key (DSN-DVM-902).
    field_index: HashMap<String, MemFieldIndex>,
    /// The open field-index rows of each object by branch, closed when the object changes.
    open_fields: HashMap<String, HashMap<String, Vec<OpenField>>>,
    entries: HashMap<String, Vec<MemEntry>>,
    nodes: HashMap<String, Value>,
    meta: HashMap<String, Value>,
    next: u64,
    /// Delta rows and checkpoints of the balance projections (DSN-DVM-420).
    balances: projection::MemBalances,
    projector: Option<std::sync::Arc<dyn Projector>>,
}

/// Whether an idempotency record (`{hash, result, expires_at?}`) has expired at `now`.
pub fn expired(rec: &Value, now: &str) -> bool {
    rec.get("expires_at")
        .and_then(Value::as_str)
        .is_some_and(|e| !now.is_empty() && e <= now)
}

fn missing(what: &str) -> BpaError {
    BpaError::new("NOD.STORAGE_UNAVAILABLE", format!("missing {what}"))
}

fn visible(r: &MemObject, cseq: u64) -> bool {
    r.cseq_from <= cseq && r.cseq_to.is_none_or(|t| t > cseq)
}

impl Store for MemStore {
    fn reset(&mut self) -> Result<(), BpaError> {
        *self = MemStore::default();
        Ok(())
    }
    fn tx_begin(&mut self) -> Result<bool, BpaError> {
        if self.tx.is_some() {
            return Err(nested_transaction());
        }
        // the snapshot holds no snapshot itself: `tx` is `None` here
        self.tx = Some(Box::new(self.clone()));
        Ok(true)
    }
    fn tx_commit(&mut self) -> Result<(), BpaError> {
        self.tx.take().map(|_| ()).ok_or_else(no_transaction)
    }
    fn tx_rollback(&mut self) -> Result<(), BpaError> {
        let before = self.tx.take().ok_or_else(no_transaction)?;
        // the commit identifiers handed out meanwhile are not handed out again, as the
        // sequence of the PostgreSQL store does not go back
        let next = self.next;
        *self = *before;
        self.next = self.next.max(next);
        Ok(())
    }
    fn projector(&self) -> Option<std::sync::Arc<dyn Projector>> {
        self.projector.clone()
    }
    fn set_projector(&mut self, projector: Option<std::sync::Arc<dyn Projector>>) {
        self.projector = projector;
    }
    fn balance_rows(
        &mut self,
        branch: &str,
        cseq: u64,
        projection: &str,
        key: Option<&str>,
        asof: Option<&str>,
    ) -> Result<Vec<BalanceRow>, BpaError> {
        Ok(self.balances.read(branch, cseq, projection, key, asof))
    }
    fn delta_rows(
        &mut self,
        branch: &str,
        projection: &str,
    ) -> Result<Vec<(u64, DeltaRow)>, BpaError> {
        Ok(self.balances.rows(branch, projection))
    }
    fn checkpoint_rows(
        &mut self,
        branch: &str,
        projection: &str,
    ) -> Result<Vec<CheckpointRow>, BpaError> {
        Ok(self.balances.checkpoints(branch, projection))
    }
    fn put_deltas(
        &mut self,
        branch: &str,
        projection: &str,
        rows: &[(u64, DeltaRow)],
        replace: bool,
    ) -> Result<(), BpaError> {
        // the new rows are built aside and swapped in (DSN-DVM-423)
        let mut next = self.balances.clone();
        if replace {
            next.remove(Some(branch), projection);
        }
        for (cseq, r) in rows {
            next.append(branch, *cseq, std::slice::from_ref(r))?;
        }
        self.balances = next;
        Ok(())
    }
    fn put_deltas_range(
        &mut self,
        branch: &str,
        projection: &str,
        after: u64,
        upto: u64,
        rows: &[(u64, DeltaRow)],
    ) -> Result<(), BpaError> {
        let mut next = self.balances.clone();
        next.remove_range(branch, projection, after, upto);
        for (cseq, r) in rows {
            next.append(branch, *cseq, std::slice::from_ref(r))?;
        }
        self.balances = next;
        Ok(())
    }
    fn checkpoint_deltas(
        &mut self,
        branch: &str,
        projection: &str,
        cseq: u64,
        every: u64,
    ) -> Result<u64, BpaError> {
        Ok(self.balances.checkpoint(branch, projection, cseq, every))
    }
    fn drop_deltas(&mut self, projection: &str) -> Result<(), BpaError> {
        self.balances.remove(None, projection);
        Ok(())
    }
    fn version(&mut self, hash: &str) -> Result<Value, BpaError> {
        self.versions
            .get(hash)
            .cloned()
            .ok_or_else(|| missing("version"))
    }
    fn commit(&mut self, id: u64) -> Result<Value, BpaError> {
        self.commits
            .get(&id)
            .cloned()
            .ok_or_else(|| missing("commit"))
    }
    fn commit_id(&mut self, id: u64) -> Result<String, BpaError> {
        self.commit_ids
            .get(&id)
            .cloned()
            .ok_or_else(|| missing("commit"))
    }
    fn commit_meta(&mut self, id: u64) -> Result<Value, BpaError> {
        match self.commit_metas.get(&id) {
            Some(m) => Ok(m.clone()),
            None => {
                let c = self.commit(id)?;
                let mut out = serde_json::Map::new();
                for k in ["branch", "cseq", "commit_id", "tx_time", "parents"] {
                    if let Some(v) = c.get(k) {
                        out.insert(k.to_string(), v.clone());
                    }
                }
                Ok(Value::Object(out))
            }
        }
    }
    fn commit_at(&mut self, branch: &str, cseq: u64) -> Result<Option<u64>, BpaError> {
        Ok(self.by_cseq.get(&(branch.to_string(), cseq)).copied())
    }
    fn commit_by_id(&mut self, commit_id: &str) -> Result<Option<u64>, BpaError> {
        Ok(self
            .commits
            .iter()
            .find(|(_, c)| c.get("commit_id").and_then(Value::as_str) == Some(commit_id))
            .map(|(id, _)| *id))
    }
    fn next_commit_id(&mut self) -> Result<u64, BpaError> {
        self.next += 1;
        Ok(self.next)
    }
    fn branch(&mut self, name: &str) -> Result<Option<BranchRef>, BpaError> {
        Ok(self.branches.get(name).cloned())
    }
    fn branch_names(&mut self) -> Result<Vec<String>, BpaError> {
        let mut names: Vec<String> = self.branches.keys().cloned().collect();
        names.sort();
        Ok(names)
    }
    fn tag_names(&mut self) -> Result<Vec<String>, BpaError> {
        let mut names: Vec<String> = self
            .meta
            .keys()
            .filter_map(|k| k.strip_prefix("tag:").map(str::to_string))
            .collect();
        names.sort();
        Ok(names)
    }
    fn create_branch(&mut self, name: &str, r: &BranchRef) -> Result<bool, BpaError> {
        if self.branches.contains_key(name) {
            return Ok(false);
        }
        self.branches.insert(name.to_string(), r.clone());
        Ok(true)
    }
    fn drop_branch(&mut self, name: &str) -> Result<(), BpaError> {
        self.branches.remove(name);
        self.objects.remove(name);
        self.by_class.remove(name);
        self.by_slug.remove(name);
        self.entries.remove(name);
        self.field_index.remove(name);
        self.open_fields.remove(name);
        self.by_cseq.retain(|(b, _), _| b != name);
        self.meta.remove(&format!("branch:{name}"));
        Ok(())
    }
    fn flush(&mut self, f: &Flush) -> Result<bool, BpaError> {
        let _phase = ubos_types::trace::span("store.flush");
        // a request whose idempotency record another flush wrote meanwhile is not committed
        // twice: the flush fails like a moved head and the caller replays (STD-TXN-040)
        // (an expired record is replaced, DSN-DVM-531)
        if let Some((scope, key, _, _)) = &f.idempotency
            && let Some(known) = self.meta(&format!("idem:{scope}:{key}"))?
            && !expired(&known, f.commit["tx_time"].as_str().unwrap_or_default())
        {
            return Ok(false);
        }
        // an outcome of a saga attempt whose key is taken is not recorded twice: the flush
        // fails like a moved head (STD-TXN-081, the fence of a timeout)
        for o in &f.work.outcomes {
            if sagas::get(self, o)?.is_some() {
                return Ok(false);
            }
        }
        let Some(b) = self.branches.get_mut(&f.branch) else {
            return Ok(false);
        };
        if b.head != f.expected_head {
            return Ok(false);
        }
        b.head = f.commit_id;
        b.head_cseq = f.cseq;
        for (h, v) in &f.versions {
            self.versions.insert(h.clone(), v.clone());
        }
        self.commits.insert(f.commit_id, f.commit.clone());
        let mut meta = serde_json::Map::new();
        for k in ["branch", "cseq", "commit_id", "tx_time", "parents"] {
            if let Some(v) = f.commit.get(k) {
                meta.insert(k.to_string(), v.clone());
            }
        }
        self.commit_metas.insert(f.commit_id, Value::Object(meta));
        self.commit_ids.insert(
            f.commit_id,
            f.commit["commit_id"]
                .as_str()
                .unwrap_or_default()
                .to_string(),
        );
        self.by_cseq.insert((f.branch.clone(), f.cseq), f.commit_id);
        let objects = self.objects.entry(f.branch.clone()).or_default();
        let by_class = self.by_class.entry(f.branch.clone()).or_default();
        let by_slug = self.by_slug.entry(f.branch.clone()).or_default();
        for o in &f.objects {
            if let Some(slug) = o
                .state
                .as_ref()
                .and_then(|s| s.get("slug"))
                .and_then(Value::as_str)
            {
                let ids = by_slug
                    .entry((o.class.clone(), slug.to_string()))
                    .or_default();
                if !ids.contains(&o.object_id) {
                    ids.push(o.object_id.clone());
                }
            }
            let rows = objects.entry(o.object_id.clone()).or_default();
            if rows.is_empty() {
                by_class
                    .entry(o.class.clone())
                    .or_default()
                    .push(o.object_id.clone());
            }
            if let Some(last) = rows.last_mut()
                && last.cseq_to.is_none()
            {
                last.cseq_to = Some(f.cseq);
            }
            rows.push(MemObject {
                cseq_from: f.cseq,
                cseq_to: None,
                state: o.state.clone(),
            });
        }
        // the field index rows of the changed objects: the open rows close, the rows of
        // the new head open at this commit
        let fi = self.field_index.entry(f.branch.clone()).or_default();
        let open = self.open_fields.entry(f.branch.clone()).or_default();
        for o in &f.objects {
            for (c, field, key) in open.remove(&o.object_id).unwrap_or_default() {
                if let Some(ranges) = fi.get_mut(&(c, field, key, o.object_id.clone()))
                    && let Some(last) = ranges.last_mut()
                    && last.1.is_none()
                {
                    last.1 = Some(f.cseq);
                }
            }
            if o.state.is_some() && !o.index.is_empty() {
                let mut mine = Vec::new();
                for (field, key) in &o.index {
                    fi.entry((
                        o.class.clone(),
                        field.clone(),
                        key.clone(),
                        o.object_id.clone(),
                    ))
                    .or_default()
                    .push((f.cseq, None));
                    mine.push((o.class.clone(), field.clone(), key.clone()));
                }
                open.insert(o.object_id.clone(), mine);
            }
        }
        let entries = self.entries.entry(f.branch.clone()).or_default();
        for e in &f.entries {
            entries.push(MemEntry {
                cseq: f.cseq,
                entry_id: e.entry_id.clone(),
                class: e.class.clone(),
                ledger_key: e.ledger_key.clone(),
                entry: e.entry.clone(),
            });
        }
        for (h, n) in &f.nodes {
            self.nodes.insert(h.clone(), n.clone());
        }
        self.balances.append(&f.branch, f.cseq, &f.deltas)?;
        apply_metadata(self, f)?;
        Ok(true)
    }
    fn put_field_rows(
        &mut self,
        branch: &str,
        cseq: u64,
        rows: &[(String, String, Vec<u8>, String)],
    ) -> Result<(), BpaError> {
        let fi = self.field_index.entry(branch.to_string()).or_default();
        let open = self.open_fields.entry(branch.to_string()).or_default();
        for (c, field, key, oid) in rows {
            fi.entry((c.clone(), field.clone(), key.clone(), oid.clone()))
                .or_default()
                .push((cseq, None));
            open.entry(oid.clone())
                .or_default()
                .push((c.clone(), field.clone(), key.clone()));
        }
        Ok(())
    }
    fn replace_field_rows(
        &mut self,
        branch: &str,
        cseq: u64,
        classes: &[String],
        rows: &[(String, String, Vec<u8>, String)],
    ) -> Result<(), BpaError> {
        let fi = self.field_index.entry(branch.to_string()).or_default();
        let open = self.open_fields.entry(branch.to_string()).or_default();
        for (oid, mine) in open.iter_mut() {
            for (c, field, key) in mine.iter().filter(|r| classes.contains(&r.0)) {
                let k = (c.clone(), field.clone(), key.clone(), oid.clone());
                if let Some(ranges) = fi.get_mut(&k) {
                    match ranges.last_mut() {
                        Some(last) if last.1.is_none() && last.0 >= cseq => {
                            ranges.pop();
                        }
                        Some(last) if last.1.is_none() => last.1 = Some(cseq),
                        _ => {}
                    }
                    if ranges.is_empty() {
                        fi.remove(&k);
                    }
                }
            }
            mine.retain(|r| !classes.contains(&r.0));
        }
        open.retain(|_, mine| !mine.is_empty());
        self.put_field_rows(branch, cseq, rows)
    }
    fn field_scan(
        &mut self,
        branch: &str,
        cseq: u64,
        classes: &[String],
        field: &str,
        lo: Option<&[u8]>,
        hi: Option<&[u8]>,
        limit: usize,
    ) -> Result<Option<FieldRows>, BpaError> {
        let Some(fi) = self.field_index.get(branch) else {
            return Ok(Some(Vec::new()));
        };
        let mut out: FieldRows = Vec::new();
        for c in classes {
            let start = (
                c.clone(),
                field.to_string(),
                lo.map(<[u8]>::to_vec).unwrap_or_default(),
                String::new(),
            );
            for ((kc, kf, key, oid), ranges) in fi.range(start..) {
                if kc != c || kf != field || hi.is_some_and(|h| key.as_slice() > h) {
                    break;
                }
                if ranges
                    .iter()
                    .any(|(a, b)| *a <= cseq && b.is_none_or(|t| t > cseq))
                {
                    out.push((oid.clone(), key.clone()));
                }
            }
        }
        out.sort();
        out.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
        out.truncate(limit);
        Ok(Some(out))
    }
    fn object_slugs(&mut self, object_id: &str) -> Result<Vec<String>, BpaError> {
        let mut out: Vec<String> = self
            .versions
            .values()
            .filter(|v| v.get("object_id").and_then(Value::as_str) == Some(object_id))
            .filter_map(|v| v.get("slug").and_then(Value::as_str).map(str::to_string))
            .collect();
        out.sort();
        out.dedup();
        Ok(out)
    }
    fn object(
        &mut self,
        branch: &str,
        cseq: u64,
        object_id: &str,
    ) -> Result<Option<Option<Value>>, BpaError> {
        Ok(self
            .objects
            .get(branch)
            .and_then(|m| m.get(object_id))
            .and_then(|rows| rows.iter().find(|r| visible(r, cseq)))
            .map(|r| r.state.clone()))
    }
    fn has_field_index(&self) -> bool {
        true
    }
    fn objects_by_slug(
        &mut self,
        branch: &str,
        cseq: u64,
        class: &str,
        slug: &str,
    ) -> Result<Vec<(String, Option<Value>)>, BpaError> {
        let mut out = Vec::new();
        let (Some(objects), Some(ids)) = (
            self.objects.get(branch),
            self.by_slug
                .get(branch)
                .and_then(|m| m.get(&(class.to_string(), slug.to_string()))),
        ) else {
            return Ok(out);
        };
        for id in ids {
            if let Some(r) = objects
                .get(id)
                .and_then(|rows| rows.iter().find(|r| visible(r, cseq)))
                && r.state
                    .as_ref()
                    .and_then(|s| s.get("slug"))
                    .and_then(Value::as_str)
                    == Some(slug)
            {
                out.push((id.clone(), r.state.clone()));
            }
        }
        Ok(out)
    }
    fn objects(
        &mut self,
        branch: &str,
        cseq: u64,
        class: Option<&str>,
    ) -> Result<Vec<(String, Option<Value>)>, BpaError> {
        let mut out = Vec::new();
        let Some(objects) = self.objects.get(branch) else {
            return Ok(out);
        };
        if let Some(c) = class {
            // the class index: only the objects of the class are visited
            let ids = self
                .by_class
                .get(branch)
                .and_then(|m| m.get(c))
                .map(Vec::as_slice)
                .unwrap_or_default();
            for id in ids {
                if let Some(r) = objects
                    .get(id)
                    .and_then(|rows| rows.iter().find(|r| visible(r, cseq)))
                {
                    out.push((id.clone(), r.state.clone()));
                }
            }
            out.sort_by(|a, b| a.0.cmp(&b.0));
            return Ok(out);
        }
        for (id, rows) in objects {
            if let Some(r) = rows.iter().find(|r| visible(r, cseq)) {
                out.push((id.clone(), r.state.clone()));
            }
        }
        Ok(out)
    }
    fn entries(
        &mut self,
        branch: &str,
        cseq: u64,
        key: Option<(&str, &str)>,
        entry_id: Option<&str>,
    ) -> Result<Vec<Value>, BpaError> {
        Ok(self
            .entries
            .get(branch)
            .into_iter()
            .flatten()
            .filter(|e| e.cseq <= cseq)
            .filter(|e| key.is_none_or(|(c, k)| e.class == c && e.ledger_key == k))
            .filter(|e| entry_id.is_none_or(|i| e.entry_id == i))
            .map(|e| e.entry.clone())
            .collect())
    }
    fn node(&mut self, hash: &str) -> Result<Value, BpaError> {
        self.nodes
            .get(hash)
            .cloned()
            .ok_or_else(|| missing("tree node"))
    }
    fn put_meta(&mut self, key: &str, value: &Value) -> Result<(), BpaError> {
        self.meta.insert(key.to_string(), value.clone());
        Ok(())
    }
    fn meta(&mut self, key: &str) -> Result<Option<Value>, BpaError> {
        Ok(self.meta.get(key).cloned())
    }
    fn sweep_idempotency(&mut self, now: &str) -> Result<u64, BpaError> {
        let before = self.meta.len();
        self.meta
            .retain(|k, v| !(k.starts_with("idem:") && expired(v, now)));
        Ok((before - self.meta.len()) as u64)
    }
    fn backend(&self) -> &'static str {
        "memory"
    }
}

/// Apply the metadata of a flush through the settings keys of the default methods
/// (memory store and overlays): released effects, the idempotency record, derivation
/// records and timers.
fn apply_metadata(s: &mut dyn Store, f: &Flush) -> Result<(), BpaError> {
    if !f.outbox.is_empty() {
        s.outbox_push(&f.outbox)?;
    }
    if let Some((scope, key, hash, result)) = &f.idempotency {
        let mut rec = serde_json::json!({"hash": hash, "result": result});
        if let Some(e) = &f.idempotency_expires {
            rec["expires_at"] = serde_json::json!(e);
        }
        s.put_meta(&format!("idem:{scope}:{key}"), &rec)?;
    }
    for d in &f.derivations {
        let id = d.get("id").and_then(Value::as_str).unwrap_or_default();
        s.put_meta(
            &format!("derivation:{id}"),
            &serde_json::json!({"record": d["record"], "inputs": d["inputs"]}),
        )?;
    }
    if !f.timers.is_empty() {
        let mut all = s.timers()?;
        for t in &f.timers {
            if !all.iter().any(|x| x["key"] == t["key"]) {
                let mut t = t.clone();
                t["id"] = Value::String(format!("timer-{}", all.len() + 1));
                all.push(t);
            }
        }
        s.put_meta("schedule", &Value::Array(all))?;
    }
    if !f.work.is_empty() {
        work::put_write(s, &f.branch, &f.work)?;
    }
    Ok(())
}

/// A group of commits built on top of a store (DSN-DVM-006): flushes go to an in-memory
/// overlay that later commits of the group read through, and [`Group::finish`] writes them
/// all with [`Store::flush_many`].
pub struct Group {
    inner: Box<dyn Store>,
    overlay: MemStore,
    pending: Vec<Flush>,
}

impl Group {
    /// Start a group over a store.
    pub fn new(inner: Box<dyn Store>) -> Group {
        Group {
            inner,
            overlay: MemStore::default(),
            pending: Vec::new(),
        }
    }

    /// Write the group; returns the store and whether the flushes were written.
    pub fn finish(mut self) -> (Box<dyn Store>, Result<bool, BpaError>) {
        let r = if self.pending.is_empty() {
            Ok(true)
        } else {
            self.inner.flush_many(&self.pending)
        };
        (self.inner, r)
    }

    /// Number of flushes in the group.
    pub fn len(&self) -> usize {
        self.pending.len()
    }

    /// True when no flush is pending.
    pub fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }
}

fn unsupported(what: &str) -> BpaError {
    BpaError::new(
        "ADAPTER.UNSUPPORTED",
        format!("{what} inside a commit group"),
    )
}

impl Store for Group {
    fn reset(&mut self) -> Result<(), BpaError> {
        Err(unsupported("reset"))
    }
    fn version(&mut self, hash: &str) -> Result<Value, BpaError> {
        match self.overlay.versions.get(hash) {
            Some(v) => Ok(v.clone()),
            None => self.inner.version(hash),
        }
    }
    fn versions(&mut self, hashes: &[String]) -> Result<Vec<(String, Value)>, BpaError> {
        let mut out = Vec::with_capacity(hashes.len());
        let mut rest = Vec::new();
        for h in hashes {
            match self.overlay.versions.get(h) {
                Some(v) => out.push((h.clone(), v.clone())),
                None => rest.push(h.clone()),
            }
        }
        if !rest.is_empty() {
            out.extend(self.inner.versions(&rest)?);
        }
        Ok(out)
    }
    fn commit(&mut self, id: u64) -> Result<Value, BpaError> {
        match self.overlay.commits.get(&id) {
            Some(v) => Ok(v.clone()),
            None => self.inner.commit(id),
        }
    }
    fn commit_meta(&mut self, id: u64) -> Result<Value, BpaError> {
        match self.overlay.commit_metas.get(&id) {
            Some(v) => Ok(v.clone()),
            None => self.inner.commit_meta(id),
        }
    }
    fn commit_id(&mut self, id: u64) -> Result<String, BpaError> {
        match self.overlay.commit_ids.get(&id) {
            Some(v) => Ok(v.clone()),
            None => self.inner.commit_id(id),
        }
    }
    fn commit_at(&mut self, branch: &str, cseq: u64) -> Result<Option<u64>, BpaError> {
        match self.overlay.commit_at(branch, cseq)? {
            Some(id) => Ok(Some(id)),
            None => self.inner.commit_at(branch, cseq),
        }
    }
    fn commit_by_id(&mut self, commit_id: &str) -> Result<Option<u64>, BpaError> {
        match self.overlay.commit_by_id(commit_id)? {
            Some(id) => Ok(Some(id)),
            None => self.inner.commit_by_id(commit_id),
        }
    }
    fn next_commit_id(&mut self) -> Result<u64, BpaError> {
        self.inner.next_commit_id()
    }
    fn branch(&mut self, name: &str) -> Result<Option<BranchRef>, BpaError> {
        match self.overlay.branches.get(name) {
            Some(r) => Ok(Some(r.clone())),
            None => self.inner.branch(name),
        }
    }
    fn branch_names(&mut self) -> Result<Vec<String>, BpaError> {
        let mut names = self.inner.branch_names()?;
        names.extend(self.overlay.branches.keys().cloned());
        names.sort();
        names.dedup();
        Ok(names)
    }
    fn tag_names(&mut self) -> Result<Vec<String>, BpaError> {
        let mut names = self.inner.tag_names()?;
        names.extend(self.overlay.tag_names()?);
        names.sort();
        names.dedup();
        Ok(names)
    }
    fn create_branch(&mut self, _name: &str, _r: &BranchRef) -> Result<bool, BpaError> {
        Err(unsupported("create_branch"))
    }
    fn drop_branch(&mut self, _name: &str) -> Result<(), BpaError> {
        Err(unsupported("drop_branch"))
    }
    fn flush(&mut self, f: &Flush) -> Result<bool, BpaError> {
        if !self.overlay.branches.contains_key(&f.branch) {
            let Some(r) = self.inner.branch(&f.branch)? else {
                return Ok(false);
            };
            self.overlay.branches.insert(f.branch.clone(), r);
        }
        if !self.overlay.flush(f)? {
            return Ok(false);
        }
        self.pending.push(f.clone());
        Ok(true)
    }
    fn object(
        &mut self,
        branch: &str,
        cseq: u64,
        object_id: &str,
    ) -> Result<Option<Option<Value>>, BpaError> {
        match self.overlay.object(branch, cseq, object_id)? {
            Some(row) => Ok(Some(row)),
            None => self.inner.object(branch, cseq, object_id),
        }
    }
    fn objects(
        &mut self,
        branch: &str,
        cseq: u64,
        class: Option<&str>,
    ) -> Result<Vec<(String, Option<Value>)>, BpaError> {
        let mut out: BTreeMap<String, Option<Value>> = self
            .inner
            .objects(branch, cseq, class)?
            .into_iter()
            .collect();
        out.extend(self.overlay.objects(branch, cseq, class)?);
        Ok(out.into_iter().collect())
    }
    fn objects_by_slug(
        &mut self,
        branch: &str,
        cseq: u64,
        class: &str,
        slug: &str,
    ) -> Result<Vec<(String, Option<Value>)>, BpaError> {
        let mut out: BTreeMap<String, Option<Value>> = self
            .inner
            .objects_by_slug(branch, cseq, class, slug)?
            .into_iter()
            .collect();
        out.extend(self.overlay.objects_by_slug(branch, cseq, class, slug)?);
        Ok(out.into_iter().collect())
    }
    fn entries(
        &mut self,
        branch: &str,
        cseq: u64,
        key: Option<(&str, &str)>,
        entry_id: Option<&str>,
    ) -> Result<Vec<Value>, BpaError> {
        let mut out = self.inner.entries(branch, cseq, key, entry_id)?;
        out.extend(self.overlay.entries(branch, cseq, key, entry_id)?);
        Ok(out)
    }
    fn projector(&self) -> Option<std::sync::Arc<dyn Projector>> {
        self.inner.projector()
    }
    fn balance_rows(
        &mut self,
        branch: &str,
        cseq: u64,
        projection: &str,
        key: Option<&str>,
        asof: Option<&str>,
    ) -> Result<Vec<BalanceRow>, BpaError> {
        let mut out = self
            .inner
            .balance_rows(branch, cseq, projection, key, asof)?;
        out.extend(
            self.overlay
                .balance_rows(branch, cseq, projection, key, asof)?,
        );
        Ok(projection::merge_rows(out))
    }
    fn node(&mut self, hash: &str) -> Result<Value, BpaError> {
        match self.overlay.nodes.get(hash) {
            Some(v) => Ok(v.clone()),
            None => self.inner.node(hash),
        }
    }
    fn put_meta(&mut self, key: &str, value: &Value) -> Result<(), BpaError> {
        self.inner.put_meta(key, value)
    }
    fn meta(&mut self, key: &str) -> Result<Option<Value>, BpaError> {
        self.inner.meta(key)
    }
    fn sweep_idempotency(&mut self, now: &str) -> Result<u64, BpaError> {
        Ok(self.overlay.sweep_idempotency(now)? + self.inner.sweep_idempotency(now)?)
    }
    fn authority(&self) -> String {
        self.inner.authority()
    }
    fn object_slugs(&mut self, object_id: &str) -> Result<Vec<String>, BpaError> {
        let mut out = self.inner.object_slugs(object_id)?;
        out.extend(self.overlay.object_slugs(object_id)?);
        out.sort();
        out.dedup();
        Ok(out)
    }
    fn branch_meta_rec(&mut self, name: &str) -> Result<Option<Value>, BpaError> {
        self.inner.branch_meta_rec(name)
    }
    fn put_branch_meta_rec(&mut self, name: &str, rec: &Value) -> Result<(), BpaError> {
        self.inner.put_branch_meta_rec(name, rec)
    }
    fn tag_rec(&mut self, name: &str) -> Result<Option<Value>, BpaError> {
        self.inner.tag_rec(name)
    }
    fn put_tag_rec(&mut self, name: &str, rec: &Value) -> Result<(), BpaError> {
        self.inner.put_tag_rec(name, rec)
    }
    fn process_rec(&mut self, id: &str) -> Result<Option<Value>, BpaError> {
        self.inner.process_rec(id)
    }
    fn put_process_rec(&mut self, id: &str, rec: &Value) -> Result<(), BpaError> {
        self.inner.put_process_rec(id, rec)
    }
    fn process_ids(&mut self) -> Result<Vec<String>, BpaError> {
        self.inner.process_ids()
    }
    fn record(&mut self, id: &str) -> Result<Option<Value>, BpaError> {
        self.inner.record(id)
    }
    fn put_record(&mut self, value: &Value) -> Result<String, BpaError> {
        self.inner.put_record(value)
    }
    fn change_set_rec(&mut self, id: &str) -> Result<Option<Value>, BpaError> {
        self.inner.change_set_rec(id)
    }
    fn pending_change_rec(&mut self, id: &str) -> Result<Option<Value>, BpaError> {
        self.inner.pending_change_rec(id)
    }
    fn put_pending_change_rec(
        &mut self,
        id: &str,
        rec: &Value,
        expect: Option<u64>,
    ) -> Result<bool, BpaError> {
        self.inner.put_pending_change_rec(id, rec, expect)
    }
    fn pending_change_ids(&mut self, filter: &PendingFilter) -> Result<Vec<String>, BpaError> {
        self.inner.pending_change_ids(filter)
    }
    fn put_change_set_rec(&mut self, id: &str, rec: &Value) -> Result<(), BpaError> {
        self.inner.put_change_set_rec(id, rec)
    }
    fn derivation_rec(&mut self, id: &str) -> Result<Option<Value>, BpaError> {
        match self.overlay.derivation_rec(id)? {
            Some(v) => Ok(Some(v)),
            None => self.inner.derivation_rec(id),
        }
    }
    fn outbox_pending(&mut self) -> Result<Vec<Value>, BpaError> {
        self.inner.outbox_pending()
    }
    fn outbox_released(&mut self, branch: &str, cseq: u64) -> Result<Vec<Value>, BpaError> {
        self.inner.outbox_released(branch, cseq)
    }
    fn outbox_between(
        &mut self,
        branch: &str,
        from: u64,
        to: u64,
        limit: usize,
    ) -> Result<Vec<Value>, BpaError> {
        self.inner.outbox_between(branch, from, to, limit)
    }
    fn outbox_claim(
        &mut self,
        holder: &str,
        now_ms: i64,
        lease_ms: i64,
        n: usize,
    ) -> Result<Vec<Value>, BpaError> {
        self.inner.outbox_claim(holder, now_ms, lease_ms, n)
    }
    fn outbox_push(&mut self, items: &[Value]) -> Result<(), BpaError> {
        self.inner.outbox_push(items)
    }
    fn outbox_ack(&mut self, ids: &[String]) -> Result<bool, BpaError> {
        self.inner.outbox_ack(ids)
    }
    fn timers(&mut self) -> Result<Vec<Value>, BpaError> {
        self.inner.timers()
    }
    fn remove_timers(&mut self, ids: &[String]) -> Result<(), BpaError> {
        self.inner.remove_timers(ids)
    }
    fn idempotency_rec(&mut self, scope: &str, key: &str) -> Result<Option<Value>, BpaError> {
        match self.overlay.idempotency_rec(scope, key)? {
            Some(v) => Ok(Some(v)),
            None => self.inner.idempotency_rec(scope, key),
        }
    }
    fn put_idempotency(
        &mut self,
        scope: &str,
        key: &str,
        hash: &str,
        result: &Value,
        expires_at: Option<&str>,
        now: &str,
    ) -> Result<bool, BpaError> {
        if self
            .overlay
            .idempotency_rec(scope, key)?
            .is_some_and(|known| !expired(&known, now))
        {
            return Ok(false);
        }
        self.inner
            .put_idempotency(scope, key, hash, result, expires_at, now)
    }
    fn backend(&self) -> &'static str {
        self.inner.backend()
    }
}

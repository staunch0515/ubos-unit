//! Rule attachments with effective periods (PH-2 step 5b, DEC-103; CAP-RULE-06;
//! FR-RULE-061…063; DSN-DVM-710).
//!
//! BPA 1.0-rc10 has the attachment as a record of its own (STD-LGS-046): the object, its
//! period, detaching, the event at the end of a period and the query of the effective
//! scope. Nothing changes for a VAE without attachments.
//!
//! - **Object.** An attachment is a Definition object of the genesis class
//!   `RuleAttachment` below `ConfigAsset` (a platform class of the same name until
//!   1.0-rc9). Its body is `{rule, scope?, version?, priority?, description?}`: `rule` is
//!   the object identifier of a governance sheet or of a decision table and never
//!   changes. Being a `ConfigAsset`, an attachment is written on a protected branch
//!   through a change set (STD-VER-012), is versioned, branches and merges like every
//!   object, and is not itself subject to sheets. A create may state a closed period
//!   `valid: {from, to}`. The attachments of one rule that are in force together are part
//!   of the authoring check M-11 of the sheets they name ([`together`]).
//! - **End of a period.** The effect `RuleAttachmentEnded {rule, valid_to}` is released
//!   with the identifier `attachment-ended/{branch}/{object}/{to}`; when the same end is
//!   written again later the commit sequence number is appended, since an effect
//!   identifier is released once.
//! - **Period (FR-RULE-061, -062).** The period of an attachment is the valid time of the
//!   object, at date granularity like the sheets: the segment `[from, to)` of its
//!   timeline. An attachment is *in force* at a coordinate `(asof, time)` when the object
//!   has a segment covering `asof` in the state at `time` — as a read of it would find it
//!   (STD-TIME-013) — so it takes effect from the transaction time of the commit that
//!   attached it. Detaching ends the object from a date (`end`); the history stays.
//! - **Scope (FR-RULE-063).** `scope` is `{vaes?, branch_kinds?, classes?}` as for a sheet
//!   (STD-LGS-002): each list optional, an absent list meaning any; `classes` applies
//!   when it meets the linearization of the object evaluated. A table is evaluated for a
//!   process and not for an object: the attachment of a table has no `classes`.
//! - **Sheets.** A sheet no attachment names applies as BPA 1.0-rc9 says. A sheet named by
//!   at least one attachment in the state evaluated is *attached*: it applies only where,
//!   besides its own scope and validity, an attachment in force at `asof` includes the
//!   context ([`gate_sheets`]). The authoring checks of STD-LGS-022 keep running over
//!   every live sheet.
//! - **Tables.** A table no attachment names is evaluated in its version valid at `asof`.
//!   An attached table is evaluated only where an attachment is in force for the context
//!   (`QRY.NOT_FOUND_AT_TIME` otherwise); the attachment may pin a `version` of the table
//!   for its period, and of several attachments in force the one with the highest
//!   `priority`, then the latest start, then the largest identifier decides
//!   ([`table_choice`]).
//! - **Rule binding.** The commit lists the versions of the attachments its evaluation
//!   went through in `rule_binding.attachments` (sorted), next to `sheets` and `tables`
//!   (STD-TIME-040): the cascade returns them after the sheet versions in its bindings,
//!   and `run.decision` records them with the table versions of the process, marked
//!   ([`mark`]), so that they survive a deferred commit.
//! - **Events (FR-RULE-062).** The class emits `BecameEffective` at a future start
//!   (STD-TIME-050). An end emits `RuleAttachmentEnded` `{rule, valid_to}`: with the
//!   commit when the end has been reached by the clock, otherwise by a timer of the store
//!   that [`Engine::tick`](crate::stateful::Engine) fires at the end, if the period still
//!   ends there.

use crate::sheets::version_of;
use crate::stateful::Engine;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, LazyLock, Mutex};
use ubos_model::Registry;
use ubos_rules::{SheetRef, sheet_applies};
use ubos_types::time::parse_date;
use ubos_types::{BpaError, canonical};
use ubos_version::{ObjectState, Repo, Segment, State, Tx, at};

/// The genesis class of rule attachments (STD-LGS-046).
pub const ATTACHMENT_CLASS: &str = "RuleAttachment";
/// The event emitted when the period of an attachment ends (FR-RULE-062).
pub const ENDED_EVENT: &str = "RuleAttachmentEnded";
/// The class of governance sheets.
const SHEET_CLASS: &str = "GovernanceSheet";
/// Marks the version of an attachment among the table versions of a process.
const MARK: &str = "attachment:";
/// Marks the timer of an end among the timers of segment starts.
const END_MARK: &str = "end:";
/// The base of a change that follows the create of its object in the same commit.
const CREATED: &str = "created";
const SCOPE_KEYS: &[&str] = &["vaes", "branch_kinds", "classes"];

fn s<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

fn invalid(m: impl Into<String>) -> BpaError {
    BpaError::new("MODEL.INVALID_VALUE", m)
}

fn present(v: &Value, k: &str) -> bool {
    v.get(k).is_some_and(|x| !x.is_null())
}

/// True when the registry declares the class: always, since it is a genesis class
/// (STD-LGS-046, BPA 1.0-rc10).
pub(crate) fn declared(reg: &Registry) -> bool {
    reg.decl(ATTACHMENT_CLASS).is_ok()
}

/// The version of an attachment as recorded among the table versions of a process.
pub(crate) fn mark(version: &str) -> String {
    format!("{MARK}{version}")
}

/// The version of an attachment a marked item names.
pub(crate) fn marked(item: &str) -> Option<&str> {
    item.strip_prefix(MARK)
}

/// What a version of an attachment says.
#[derive(Debug)]
struct Rec {
    rule: String,
    scope: Option<Value>,
    pin: Option<String>,
    priority: i64,
}

/// Version records are immutable and named by their content: the parsed bodies are kept
/// by version hash, for every engine of the process.
static RECS: LazyLock<Mutex<HashMap<String, Arc<Rec>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
const RECS_MAX: usize = 8192;

/// The parsed body of a version of an attachment; `None` when the version is not one.
fn rec(repo: &mut Repo<'_>, tx: Option<&Tx>, vh: &str) -> Result<Option<Arc<Rec>>, BpaError> {
    if let Some(r) = RECS.lock().ok().and_then(|m| m.get(vh).cloned()) {
        return Ok(Some(r));
    }
    let v = match tx {
        Some(tx) => repo.version_in(tx, vh)?,
        None => repo.version(vh)?,
    };
    if v["class"] != json!(ATTACHMENT_CLASS) {
        return Ok(None);
    }
    let b = &v["body"];
    let r = Arc::new(Rec {
        rule: s(b, "rule").unwrap_or_default().to_string(),
        scope: b.get("scope").filter(|x| x.is_object()).cloned(),
        pin: s(b, "version").map(str::to_string),
        priority: b.get("priority").and_then(Value::as_i64).unwrap_or(0),
    });
    if let Ok(mut m) = RECS.lock() {
        if m.len() >= RECS_MAX {
            m.clear();
        }
        m.insert(vh.to_string(), r.clone());
    }
    Ok(Some(r))
}

/// The attachment objects of a state, by identifier.
pub(crate) type Attached = Vec<(String, ObjectState)>;

/// The attachment objects of a state.
pub(crate) fn of_state(st: &State) -> Attached {
    st.objects
        .iter()
        .filter(|(_, o)| o.class == ATTACHMENT_CLASS)
        .map(|(id, o)| (id.clone(), o.clone()))
        .collect()
}

/// The positions of the attachments by the rule they name. The rule of an attachment
/// never changes, so its head version tells it, also when the attachment has ended.
fn by_rule(
    repo: &mut Repo<'_>,
    tx: Option<&Tx>,
    attached: &[(String, ObjectState)],
) -> Result<BTreeMap<String, Vec<usize>>, BpaError> {
    let mut out: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, (_, o)) in attached.iter().enumerate() {
        if let Some(r) = rec(repo, tx, &o.head)? {
            out.entry(r.rule.clone()).or_default().push(i);
        }
    }
    Ok(out)
}

/// Narrow the live sheets of a cascade to those that apply through their attachments
/// (module documentation, *Sheets*): an attached sheet whose own scope includes the
/// context stays only when an attachment in force at `asof` includes it too. Returns the
/// versions of the attachments that let a sheet apply, sorted.
pub(crate) fn gate_sheets(
    repo: &mut Repo<'_>,
    tx: Option<&Tx>,
    attached: &[(String, ObjectState)],
    asof: &str,
    ctx: &Map<String, Value>,
    lin: &[String],
    refs: &mut Vec<SheetRef>,
) -> Result<Vec<String>, BpaError> {
    if attached.is_empty() {
        return Ok(Vec::new());
    }
    let rules = by_rule(repo, tx, attached)?;
    let mut used: BTreeSet<String> = BTreeSet::new();
    let mut keep = Vec::with_capacity(refs.len());
    for r in std::mem::take(refs) {
        let Some(ixs) = rules.get(&r.id) else {
            keep.push(r);
            continue;
        };
        // a sheet outside its own scope is left to the cascade, which skips it
        if !sheet_applies(r.sheet.scope.as_ref(), ctx, lin) {
            keep.push(r);
            continue;
        }
        let mut any = false;
        for &i in ixs {
            let Some(seg) = at(&attached[i].1.timeline, asof) else {
                continue;
            };
            let Some(a) = rec(repo, tx, &seg.version)? else {
                continue;
            };
            if sheet_applies(a.scope.as_ref(), ctx, lin) {
                any = true;
                used.insert(seg.version.clone());
            }
        }
        if any {
            keep.push(r);
        }
    }
    *refs = keep;
    Ok(used.into_iter().collect())
}

/// The version of a decision table an evaluation takes.
#[derive(Debug, Clone)]
pub(crate) struct Choice {
    /// The version hash of the table.
    pub version: String,
    /// The start of the period the version is taken for: the segment of the table, or of
    /// the attachment that pins the version.
    pub valid_from: String,
    /// The version of the attachment in force the choice went through.
    pub attachment: Option<String>,
}

/// The rank of an attachment of a table: priority, start of the period, identifier.
type Rank = (i64, String, String);

fn no_version() -> BpaError {
    BpaError::new("QRY.NOT_FOUND_AT_TIME", "no version of the table at asof")
}

/// The version of a table at `asof` in a context (module documentation, *Tables*).
pub(crate) fn table_choice(
    repo: &mut Repo<'_>,
    tx: Option<&Tx>,
    attached: &[(String, ObjectState)],
    table_id: &str,
    table: &ObjectState,
    asof: &str,
    ctx: &Map<String, Value>,
) -> Result<Choice, BpaError> {
    let own = || {
        at(&table.timeline, asof)
            .map(|seg| (seg.version.clone(), seg.from.clone()))
            .ok_or_else(no_version)
    };
    let ixs = if attached.is_empty() {
        Vec::new()
    } else {
        by_rule(repo, tx, attached)?
            .remove(table_id)
            .unwrap_or_default()
    };
    if ixs.is_empty() {
        let (version, valid_from) = own()?;
        return Ok(Choice {
            version,
            valid_from,
            attachment: None,
        });
    }
    // the attachment that decides: the largest (priority, start, identifier)
    let mut found: Vec<(Rank, Arc<Rec>, Segment)> = Vec::new();
    for i in ixs {
        let (id, o) = &attached[i];
        let Some(seg) = at(&o.timeline, asof) else {
            continue;
        };
        let Some(a) = rec(repo, tx, &seg.version)? else {
            continue;
        };
        if sheet_applies(a.scope.as_ref(), ctx, &[]) {
            found.push(((a.priority, seg.from.clone(), id.clone()), a, seg.clone()));
        }
    }
    let Some((_, a, seg)) = found.into_iter().max_by(|x, y| x.0.cmp(&y.0)) else {
        return Err(BpaError::with_details(
            "QRY.NOT_FOUND_AT_TIME",
            json!({"table": table_id, "asof": asof,
                "attachment": "no attachment of the table is in force for the context"}),
        ));
    };
    let (version, valid_from) = match &a.pin {
        Some(pin) => (pin.clone(), seg.from.clone()),
        None => own()?,
    };
    Ok(Choice {
        version,
        valid_from,
        attachment: Some(seg.version),
    })
}

/// The attachment versions of a rule binding (STD-TIME-040 `attachments`): of `sheets`,
/// the bound versions that are not sheets — the cascade appends the attachments it went
/// through — and the marked items of the table versions of the process. Sorted.
pub(crate) fn bound(
    repo: &mut Repo<'_>,
    tx: &Tx,
    rest: &BTreeSet<String>,
    tables: &[String],
) -> Result<Vec<String>, BpaError> {
    let mut out: BTreeSet<String> = tables
        .iter()
        .filter_map(|t| marked(t))
        .map(str::to_string)
        .collect();
    for vh in rest {
        if rec(repo, Some(tx), vh)?.is_some() {
            out.insert(vh.clone());
        }
    }
    Ok(out.into_iter().collect())
}

/// A period of an attachment: `(from, to, scope)`.
type Period = (String, Option<String>, Value);

/// The periods of the attachments of a state by the rule they name; a rule with an
/// attachment and no period (every period taken back) has an empty list.
pub(crate) fn periods(
    repo: &mut Repo<'_>,
    tx: Option<&Tx>,
    attached: &[(String, ObjectState)],
) -> Result<BTreeMap<String, Vec<Period>>, BpaError> {
    let mut out: BTreeMap<String, Vec<Period>> = BTreeMap::new();
    for (_, o) in attached {
        let Some(head) = rec(repo, tx, &o.head)? else {
            continue;
        };
        let list = out.entry(head.rule.clone()).or_default();
        for seg in &o.timeline {
            let scope = rec(repo, tx, &seg.version)?
                .and_then(|r| r.scope.clone())
                .unwrap_or_else(|| json!({}));
            list.push((seg.from.clone(), seg.to.clone(), scope));
        }
    }
    Ok(out)
}

/// The rule a version of an attachment names.
pub(crate) fn rule_of(
    repo: &mut Repo<'_>,
    tx: Option<&Tx>,
    vh: &str,
) -> Result<Option<String>, BpaError> {
    Ok(rec(repo, tx, vh)?.map(|r| r.rule.clone()))
}

/// STD-LGS-022 since 1.0-rc10 (finding M-11): two sheets can apply together unless their
/// attachments keep them apart — an attached sheet without a period never applies, and
/// two attached sheets apply together only where two of their periods overlap with scopes
/// that do not exclude each other.
pub(crate) fn together(periods: &BTreeMap<String, Vec<Period>>, a: &str, b: &str) -> bool {
    let (pa, pb) = (periods.get(a), periods.get(b));
    if pa.is_none() && pb.is_none() {
        return true;
    }
    if pa.is_some_and(Vec::is_empty) || pb.is_some_and(Vec::is_empty) {
        return false;
    }
    let (Some(pa), Some(pb)) = (pa, pb) else {
        return true;
    };
    let lt = |x: &str, y: &Option<String>| y.as_deref().is_none_or(|y| x < y);
    let names = |s: &Value, k: &str| -> Vec<String> {
        s.get(k)
            .and_then(Value::as_array)
            .map(|l| {
                l.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default()
    };
    pa.iter().any(|(fa, ta, sa)| {
        pb.iter().any(|(fb, tb, sb)| {
            lt(fa, tb)
                && lt(fb, ta)
                && ["vaes", "branch_kinds"].iter().all(|k| {
                    let (x, y) = (names(sa, k), names(sb, k));
                    x.is_empty() || y.is_empty() || x.iter().any(|n| y.contains(n))
                })
        })
    })
}

fn scope_check(reg: &Registry, scope: &Value, table: bool) -> Result<(), BpaError> {
    let Some(m) = scope.as_object() else {
        return Err(invalid("scope is {vaes?, branch_kinds?, classes?}"));
    };
    for (k, v) in m {
        if !SCOPE_KEYS.contains(&k.as_str()) {
            return Err(invalid(format!("scope has no member {k}")));
        }
        let ok = v.as_array().is_some_and(|a| {
            !a.is_empty() && a.iter().all(|x| x.as_str().is_some_and(|t| !t.is_empty()))
        });
        if !ok {
            return Err(invalid(format!("scope.{k} is a list of names")));
        }
    }
    if table && m.contains_key("classes") {
        return Err(invalid(
            "a decision table is evaluated for a process: its attachment has no scope.classes",
        ));
    }
    for c in m
        .get("classes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        if reg.class(c).is_err() {
            return Err(invalid(format!("scope.classes names an unknown class {c}")));
        }
    }
    Ok(())
}

/// The check of the attachments a commit writes: `rule` names a governance sheet or a
/// decision table of the branch (`MODEL.REFERENCE_INVALID`) and does not change, the
/// scope is well formed, and a pinned `version` is a version of the table
/// (`MODEL.INVALID_VALUE`).
pub(crate) fn check_written(
    repo: &mut Repo<'_>,
    tx: &mut Tx,
    written: &[(String, String)],
) -> Result<(), BpaError> {
    if !declared(repo.reg) {
        return Ok(());
    }
    for (oid, vh) in written {
        if tx.state.objects.get(oid).map(|o| o.class.as_str()) != Some(ATTACHMENT_CLASS) {
            continue;
        }
        let v = repo.version_in(tx, vh)?;
        let body = &v["body"];
        let rule = s(body, "rule").unwrap_or_default().to_string();
        if let Some(Some(prev)) = tx.loaded.get(oid) {
            let before = repo.version_in(tx, &prev.head)?;
            if before["body"]["rule"] != json!(rule) {
                return Err(invalid("the rule of an attachment does not change"));
            }
        }
        if v["tombstone"] == json!(true) {
            continue;
        }
        let target = repo.obj(tx, &rule)?.filter(|o| {
            o.class == SHEET_CLASS || crate::tables::is_table_class(repo.reg, &o.class)
        });
        let Some(target) = target else {
            return Err(BpaError::with_details(
                "MODEL.REFERENCE_INVALID",
                json!({"object_id": oid, "field": "rule", "rule": rule,
                    "message": "rule is the identifier of a governance sheet or of a decision table"}),
            ));
        };
        let table = target.class != SHEET_CLASS;
        if let Some(scope) = body.get("scope").filter(|x| !x.is_null()) {
            scope_check(repo.reg, scope, table)?;
        }
        if let Some(pin) = body.get("version").filter(|x| !x.is_null()) {
            if !table {
                return Err(invalid(
                    "the attachment of a sheet follows the valid time of the sheet: no version",
                ));
            }
            let pinned = match pin.as_str() {
                Some(p) => repo.version_in(tx, p).ok(),
                None => None,
            };
            if !pinned
                .is_some_and(|p| p["object_id"] == json!(rule) && p["tombstone"] != json!(true))
            {
                return Err(invalid("version is not a version of the table"));
            }
        }
    }
    Ok(())
}

/// True for the version member of a timer that marks the end of an attachment period.
pub(crate) fn is_end_timer(version: &str) -> bool {
    version.starts_with(END_MARK)
}

/// The ends of a timeline: where a segment ends and none follows.
fn ends(tl: &[Segment]) -> Vec<(String, String)> {
    tl.iter()
        .filter_map(|x| {
            let to = x.to.as_ref()?;
            (!tl.iter().any(|y| y.from == *to)).then(|| (to.clone(), x.version.clone()))
        })
        .collect()
}

/// The event of the end of a period (STD-LGS-046, 1.0-rc10): its identifier is
/// `attachment-ended/{branch}/{object}/{to}` (`withdrawn` for a period taken back), its
/// payload `{rule, valid_to}` (no `valid_to` for a period taken back).
fn ended(branch: &str, oid: &str, rule: &str, to: Option<&str>, tail: &str) -> Value {
    let mut payload = json!({"rule": rule});
    if let Some(to) = to {
        payload["valid_to"] = json!(to);
    }
    json!({
        "effect_id": format!("attachment-ended/{branch}/{oid}/{tail}"),
        "type": ENDED_EVENT, "branch": branch, "object_id": oid,
        "payload": payload,
    })
}

/// True when an earlier version of the object already ended it at `to`: the event of
/// that end may have been released, and an effect identifier is released once.
fn ended_before(
    repo: &mut Repo<'_>,
    tx: &Tx,
    head: &str,
    to: Option<&str>,
) -> Result<bool, BpaError> {
    let mut next = version_of(repo, Some(tx), head)?
        .get("predecessor")
        .and_then(Value::as_str)
        .map(str::to_string);
    while let Some(vh) = next {
        let v = version_of(repo, Some(tx), &vh)?;
        if v["tombstone"] == json!(true) && to.is_none_or(|to| s(&v["valid"], "from") == Some(to)) {
            return Ok(true);
        }
        next = v
            .get("predecessor")
            .and_then(Value::as_str)
            .map(str::to_string);
    }
    Ok(false)
}

/// The ends the attachments written by a commit gained (FR-RULE-062): `(timers, events)`.
/// An end the clock has reached is an event of the commit; a later end is a timer of the
/// store, fired by the tick. An attachment whose whole period was taken back (ended from
/// its start) emits the event without `valid_to`.
pub(crate) fn period_ends(
    repo: &mut Repo<'_>,
    tx: &Tx,
    now: &str,
    branch: &str,
    versions: &Value,
) -> Result<(Vec<Value>, Vec<Value>), BpaError> {
    let (mut timers, mut events) = (Vec::new(), Vec::new());
    if !declared(repo.reg) {
        return Ok((timers, events));
    }
    let today = &now[..now.len().min(10)];
    for oid in versions.as_object().map(|m| m.keys()).into_iter().flatten() {
        let Some(o) = tx.state.objects.get(oid) else {
            continue;
        };
        if o.class != ATTACHMENT_CLASS {
            continue;
        }
        let before: Vec<Segment> = match tx.loaded.get(oid) {
            Some(Some(prev)) => prev.timeline.clone(),
            _ => Vec::new(),
        };
        let rule = rec(repo, Some(tx), &o.head)?
            .map(|r| r.rule.clone())
            .unwrap_or_default();
        if o.timeline.is_empty() && !before.is_empty() {
            let tail = match ended_before(repo, tx, &o.head, None)? {
                true => format!("withdrawn/{}", tx.cseq),
                false => "withdrawn".to_string(),
            };
            let mut e = ended(branch, oid, &rule, None, &tail);
            e["cseq"] = json!(tx.cseq);
            events.push(e);
            continue;
        }
        let old: BTreeSet<String> = ends(&before).into_iter().map(|(to, _)| to).collect();
        for (to, vh) in ends(&o.timeline) {
            if old.contains(&to) {
                continue;
            }
            if to.as_str() <= today {
                let tail = match ended_before(repo, tx, &o.head, Some(&to))? {
                    true => format!("{to}/{}", tx.cseq),
                    false => to.clone(),
                };
                let mut e = ended(branch, oid, &rule, Some(&to), &tail);
                e["cseq"] = json!(tx.cseq);
                events.push(e);
            } else {
                timers.push(json!({
                    "key": [branch, oid, to, format!("{END_MARK}{vh}")],
                    "class": ATTACHMENT_CLASS, "instant": false,
                }));
            }
        }
    }
    Ok((timers, events))
}

/// The event of a timer of the store that marks the end of an attachment period; `None`
/// for another timer, `Some(None)` when the period no longer ends there with that
/// version.
pub(crate) fn end_timer(
    repo: &mut Repo<'_>,
    state: Option<&State>,
    branch: &str,
    oid: &str,
    to: &str,
    version: &str,
) -> Result<Option<Option<Value>>, BpaError> {
    let Some(vh) = version.strip_prefix(END_MARK) else {
        return Ok(None);
    };
    let still = state
        .and_then(|st| st.objects.get(oid))
        .is_some_and(|o| ends(&o.timeline).iter().any(|(t, v)| t == to && v == vh));
    if !still {
        return Ok(Some(None));
    }
    let rule = rec(repo, None, vh)?
        .map(|r| r.rule.clone())
        .unwrap_or_default();
    Ok(Some(Some(ended(branch, oid, &rule, Some(to), to))))
}

/// The members of an operation input that go to the commit unchanged.
const COMMIT_KEYS: &[&str] = &[
    "branch",
    "process",
    "principal",
    "on_behalf_of",
    "change_set",
    "idempotency_key",
    "ctx",
    "roles",
];

fn commit_input(i: &Value, branch: &str, changes: Vec<Value>) -> Value {
    let mut out = Map::new();
    for k in COMMIT_KEYS {
        if let Some(v) = i.get(*k).filter(|v| !v.is_null()) {
            out.insert((*k).to_string(), v.clone());
        }
    }
    out.insert("branch".into(), json!(branch));
    out.insert("changes".into(), Value::Array(changes));
    Value::Object(out)
}

fn date(v: Option<&Value>, what: &str) -> Result<Option<String>, BpaError> {
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(t)) if t.len() == 10 && parse_date(t).is_ok() => Ok(Some(t.clone())),
        Some(_) => Err(invalid(format!("{what} is a date"))),
    }
}

fn branch_of(i: &Value) -> String {
    s(i, "branch").unwrap_or("main").to_string()
}

impl Engine {
    /// The attachment objects at the coordinates of a read (`branch` with `time`,
    /// `commit`, `tag` or `tx_time`).
    pub(crate) fn attachments_at(
        &mut self,
        branch: &str,
        input: &Value,
    ) -> Result<Attached, BpaError> {
        if !declared(&self.registry) {
            return Ok(Vec::new());
        }
        let view = self.needs_view(branch, input)?;
        let mut repo = Repo::new(self.store.as_mut(), &self.registry);
        if view {
            let (v, _) = repo.view(branch, input)?;
            return Ok(of_state(&v.state));
        }
        let snap = repo.select(branch, input)?;
        let cseq = repo.commit(snap.commit)?.cseq;
        Ok(repo
            .objects_in(branch, cseq, Some(ATTACHMENT_CLASS))?
            .into_iter()
            .filter(|(_, o)| o.class == ATTACHMENT_CLASS)
            .collect())
    }

    /// The context an evaluation outside a process has: the VAE and the kind of the
    /// branch, unless `ctx` of the input says otherwise.
    pub(crate) fn attachment_ctx(
        &mut self,
        branch: &str,
        input: &Value,
    ) -> Result<Map<String, Value>, BpaError> {
        let mut ctx: Map<String, Value> = input
            .get("ctx")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        for k in ["vae", "branch_kind"] {
            if let Some(v) = input.get(k).filter(|v| v.is_string()) {
                ctx.insert(k.to_string(), v.clone());
            }
        }
        let kind = self.branch_meta(branch)?.kind;
        ctx.entry("branch_kind".to_string())
            .or_insert_with(|| json!(kind));
        let vae = self.store.authority();
        ctx.entry("vae".to_string()).or_insert_with(|| json!(vae));
        Ok(ctx)
    }

    /// The rule a reference names — an object identifier or a canonical URI — at the
    /// coordinates of a read: `(object identifier, object)` of a governance sheet or of a
    /// decision table.
    fn rule_object(
        &mut self,
        branch: &str,
        input: &Value,
        rule: Option<&Value>,
    ) -> Result<(String, ObjectState), BpaError> {
        let unknown = || BpaError::new("IAM.NOT_FOUND", "unknown rule");
        let text = rule.and_then(Value::as_str).ok_or_else(unknown)?;
        let found = if text.starts_with("ubos://") {
            let p = ubos_types::addr::parse_uri(&json!(text))?;
            let member = |k: &str| p.get(k).and_then(Value::as_str).unwrap_or_default();
            if member("tenant") != self.store.authority() || p.get("vae").is_some() {
                return Err(unknown());
            }
            let (class, slug) = (member("class").to_string(), member("slug").to_string());
            let view = self.needs_view(branch, input)?;
            let mut repo = Repo::new(self.store.as_mut(), &self.registry);
            if view {
                let (v, _) = repo.view(branch, input)?;
                v.state
                    .objects
                    .into_iter()
                    .find(|(_, o)| o.class == class && o.slug == slug)
            } else {
                let snap = repo.select(branch, input)?;
                let cseq = repo.commit(snap.commit)?.cseq;
                repo.object_by_slug(branch, cseq, &class, &slug)?
            }
        } else {
            match self.object_view(branch, input, text) {
                Ok((o, ..)) => Some((text.to_string(), o)),
                Err(e) if e.code == "IAM.NOT_FOUND" => None,
                Err(e) => return Err(e),
            }
        };
        found
            .filter(|(_, o)| {
                o.class == SHEET_CLASS || crate::tables::is_table_class(&self.registry, &o.class)
            })
            .ok_or_else(unknown)
    }

    /// `attach_rule {branch?, rule, scope?, from?, to?, version?, priority?, description?,
    /// object_id?, slug?}` (FR-RULE-061…063): attach a governance sheet or a decision
    /// table — named by object identifier or canonical URI — to a scope for the period
    /// `[from, to)` (dates; `from` defaults to today, no `to` leaves the period open).
    /// One commit of the caller on the branch, under the write policy of `ConfigAsset`
    /// (`change_set`, `process` and the other members of a commit input pass through).
    /// Returns `{attachment, version, rule, valid_from, valid_to, cseq, commit_id}`.
    pub fn attach_rule(&mut self, i: &Value) -> Result<Value, BpaError> {
        let branch = branch_of(i);
        let (rule, _) = self.rule_object(&branch, &json!({}), i.get("rule"))?;
        let from = date(i.get("from"), "from")?.unwrap_or_else(|| self.today());
        let to = date(i.get("to"), "to")?;
        if to.as_ref().is_some_and(|t| *t <= from) {
            return Err(invalid("the period of an attachment ends after it starts"));
        }
        let mut body = json!({"rule": rule});
        for k in ["scope", "version", "priority", "description"] {
            if present(i, k) {
                body[k] = i[k].clone();
            }
        }
        let id = match s(i, "object_id") {
            Some(id) => id.to_string(),
            None => {
                let head = Repo::new(self.store.as_mut(), &self.registry).ordinal(&branch, None)?;
                let name = format!(
                    "{}:{branch}:{head}:{}:{from}:{}",
                    self.store.authority(),
                    canonical(&body)?,
                    to.as_deref().unwrap_or_default()
                );
                crate::tasks::derived_id("attachment", &name)
            }
        };
        let slug = match s(i, "slug") {
            Some(x) => x.to_string(),
            None => format!("a-{}", id.replace('-', "")),
        };
        let mut changes = vec![json!({
            "op": "create", "object_id": id, "class": ATTACHMENT_CLASS, "slug": slug,
            "body": body, "valid": {"from": from},
        })];
        if let Some(to) = &to {
            // the end follows the create in the same commit: its base is the version the
            // create makes, which has no hash yet
            changes.push(json!({
                "op": "end", "object_id": id, "base": CREATED, "valid": {"from": to},
            }));
        }
        let r = self.commit(&commit_input(i, &branch, changes))?;
        let o = self.object_view(&branch, &json!({}), &id)?.0;
        let version = o.timeline.first().map(|x| x.version.clone());
        Ok(json!({
            "attachment": id, "version": version, "rule": rule, "valid_from": from,
            "valid_to": to, "cseq": r["cseq"], "commit_id": r["commit_id"],
        }))
    }

    /// `detach_rule {branch?, attachment, at?}` (FR-RULE-061, -062): end the period of an
    /// attachment at a date (default: today), which no longer belongs to it. The earlier
    /// part of the period stays, with the history of the object; a date at or before the
    /// start takes the whole period back. One commit of the caller, as for `attach_rule`.
    /// Returns `{attachment, rule, valid_to, cseq, commit_id}`.
    pub fn detach_rule(&mut self, i: &Value) -> Result<Value, BpaError> {
        let unknown = || BpaError::new("IAM.NOT_FOUND", "unknown attachment");
        let branch = branch_of(i);
        let id = s(i, "attachment").ok_or_else(unknown)?.to_string();
        let o = match self.object_view(&branch, &json!({}), &id) {
            Ok((o, ..)) if o.class == ATTACHMENT_CLASS => o,
            Ok(_) => return Err(unknown()),
            Err(e) if e.code == "IAM.NOT_FOUND" => return Err(unknown()),
            Err(e) => return Err(e),
        };
        let day = date(i.get("at"), "at")?.unwrap_or_else(|| self.today());
        // something of the period lies at or after the date
        if !o
            .timeline
            .iter()
            .any(|x| x.to.as_deref().is_none_or(|t| t > day.as_str()))
        {
            return Err(BpaError::with_details(
                "QRY.NOT_FOUND_AT_TIME",
                json!({"attachment": id, "at": day,
                    "message": "the period of the attachment has ended before the date"}),
            ));
        }
        let rule = {
            let mut repo = Repo::new(self.store.as_mut(), &self.registry);
            rec(&mut repo, None, &o.head)?
                .map(|r| r.rule.clone())
                .unwrap_or_default()
        };
        let base = s(i, "base").unwrap_or(&o.head).to_string();
        let changes = vec![json!({
            "op": "end", "object_id": id, "base": base, "valid": {"from": day},
        })];
        let r = self.commit(&commit_input(i, &branch, changes))?;
        Ok(json!({
            "attachment": id, "rule": rule, "valid_to": day,
            "cseq": r["cseq"], "commit_id": r["commit_id"],
        }))
    }

    /// The periods of the attachments at the coordinates of a read, optionally of one
    /// rule: every segment with `history`, else the segment at `asof`.
    fn attachment_items(
        &mut self,
        branch: &str,
        input: &Value,
        rule: Option<&str>,
        asof: &str,
        history: bool,
    ) -> Result<Vec<Value>, BpaError> {
        let attached = self.attachments_at(branch, input)?;
        let mut repo = Repo::new(self.store.as_mut(), &self.registry);
        let mut out = Vec::new();
        for (id, o) in &attached {
            let Some(head) = rec(&mut repo, None, &o.head)? else {
                continue;
            };
            if rule.is_some_and(|r| r != head.rule) {
                continue;
            }
            for seg in &o.timeline {
                let now = at(std::slice::from_ref(seg), asof).is_some();
                if !history && !now {
                    continue;
                }
                let Some(a) = rec(&mut repo, None, &seg.version)? else {
                    continue;
                };
                out.push(json!({
                    "attachment": id, "version": seg.version, "rule": a.rule,
                    "scope": a.scope.clone().unwrap_or_else(|| json!({})),
                    "rule_version": a.pin, "priority": a.priority,
                    "valid_from": seg.from, "valid_to": seg.to, "in_force": now,
                }));
            }
        }
        out.sort_by_key(|x| {
            (
                s(x, "rule").unwrap_or_default().to_string(),
                s(x, "valid_from").unwrap_or_default().to_string(),
                s(x, "attachment").unwrap_or_default().to_string(),
            )
        });
        Ok(out)
    }

    /// `attachments {branch?, rule?, asof?, history?, time? | commit? | tag? | tx_time?}`
    /// → `{asof, attachments: [{attachment, version, rule, scope, rule_version, priority,
    /// valid_from, valid_to, in_force}]}`: the attachments in force at `asof` (default:
    /// today) at the coordinates of the read, of one rule or of all; with `history`,
    /// every period of the attachments, past and future.
    pub fn attachments(&mut self, i: &Value) -> Result<Value, BpaError> {
        let branch = branch_of(i);
        let asof = date(i.get("asof"), "asof")?.unwrap_or_else(|| self.today());
        let rule = match i.get("rule").filter(|v| !v.is_null()) {
            Some(r) => Some(self.rule_object(&branch, i, Some(r))?.0),
            None => None,
        };
        let history = i.get("history") == Some(&json!(true));
        let items = self.attachment_items(&branch, i, rule.as_deref(), &asof, history)?;
        Ok(json!({"asof": asof, "attachments": items}))
    }

    /// `rule_scope {branch?, rule, asof?, class?, vae?, branch_kind?, time? | commit? |
    /// tag? | tx_time?}` (FR-RULE-063: the effective scope is queryable) → `{rule,
    /// rule_class, asof, rule_version, own_scope, attached, attachments, applies}`.
    ///
    /// `rule_version` is the version of the rule valid at `asof` (null when it has none),
    /// `own_scope` the scope of a sheet, `attached` whether an attachment names the rule
    /// and `attachments` those in force at `asof`: the rule is effective where its own
    /// scope and, when attached, the scope of one of them include the context. `applies`
    /// answers that for one context: the VAE and the kind of the branch (or `vae`,
    /// `branch_kind`) and, for a sheet, the class of an object (`class`; without it the
    /// class lists of the scopes are left out of the answer).
    pub fn rule_scope(&mut self, i: &Value) -> Result<Value, BpaError> {
        let branch = branch_of(i);
        let asof = date(i.get("asof"), "asof")?.unwrap_or_else(|| self.today());
        let (rule, o) = self.rule_object(&branch, i, i.get("rule"))?;
        let ctx = self.attachment_ctx(&branch, i)?;
        let sheet = o.class == SHEET_CLASS;
        let lin: Option<Vec<String>> = match s(i, "class") {
            Some(c) if sheet => Some(self.registry.class(c)?.linearization.clone()),
            _ => None,
        };
        let all = self.attachment_items(&branch, i, Some(&rule), &asof, true)?;
        let attached = !all.is_empty() || {
            // an attachment whose whole period was taken back still names the rule
            let objects = self.attachments_at(&branch, i)?;
            let mut repo = Repo::new(self.store.as_mut(), &self.registry);
            by_rule(&mut repo, None, &objects)?.contains_key(&rule)
        };
        let in_force: Vec<Value> = all
            .into_iter()
            .filter(|a| a["in_force"] == json!(true))
            .collect();
        let version = at(&o.timeline, &asof).map(|seg| seg.version.clone());
        let own_scope = match (&version, sheet) {
            (Some(vh), true) => {
                let v = Repo::new(self.store.as_mut(), &self.registry).version(vh)?;
                v["body"].get("scope").filter(|x| x.is_object()).cloned()
            }
            _ => None,
        };
        // without a class, the class lists say nothing about the context
        let includes = |scope: Option<&Value>| match &lin {
            Some(lin) => sheet_applies(scope, &ctx, lin),
            None => {
                let open = scope.map(|sc| {
                    let mut sc = sc.clone();
                    if let Some(m) = sc.as_object_mut() {
                        m.remove("classes");
                    }
                    sc
                });
                sheet_applies(open.as_ref(), &ctx, &[])
            }
        };
        let applies = version.is_some()
            && includes(own_scope.as_ref())
            && (!attached || in_force.iter().any(|a| includes(a.get("scope"))));
        Ok(json!({
            "rule": rule, "rule_class": o.class, "asof": asof, "rule_version": version,
            "own_scope": own_scope, "attached": attached, "attachments": in_force,
            "applies": applies,
        }))
    }
}

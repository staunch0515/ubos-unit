//! Replay and backfill in the kernel (PH-2 step 6e, DEC-105): FR-EVT-071, FR-EVT-072,
//! FR-EVT-073, the kernel side of DSN-NOD-206 and DSN-NOD-207, and the response of
//! IF-DVM-035. BPA 1.0-rc10 has no clause on the replay of events to a subscription or
//! on the backfill of a projection, so everything here is a kernel extension next to the
//! standard: it adds operations and one member of a process trigger, and changes no
//! outcome of a process that is not a replayed delivery.
//!
//! **Events of a range (FR-EVT-071).** The outbox keeps the effects of every commit
//! (STD-TXN-050), acknowledged or not. `released_events` reads those of a range of
//! commits of a branch in release order, filtered by commit time, type and object. A
//! host replays them to one subscription: it runs the handler once per event as a
//! process whose trigger carries `replay: true`.
//!
//! **Replayed deliveries (FR-EVT-073).** A process is a *replayed delivery* when its
//! trigger has `replay: true` (`ctx.trigger.replay` in the logic, which is how a handler
//! receives the flag). In such a process the kernel releases no external effect:
//!
//! | Instruction | In a replayed delivery |
//! |---|---|
//! | `call.connector` with `when: now` | the checks of STD-ISA-090 run, no exchange is made and nothing is recorded for compensation; the journaled result is `{suppressed: true, reason: "replay"}` |
//! | `call.connector` with `when: after_commit` | the checks run, no effect is written; the result is `{effect_id: null, suppressed: true, reason: "replay"}` |
//! | `call.connector` on a connector the host registered | no call; the journaled result is `{suppressed: true, reason: "replay"}` |
//!
//! A trigger with `allow_effects: true` — set by the host when the subscription allows
//! the effects of its replays explicitly — makes the calls as in any other process. The
//! effects a replayed delivery does release (events, jobs) carry `replay: true` in the
//! outbox, so the deliveries they cause are replayed deliveries as well and a chain of
//! handlers stays without external effects. The journal replay of STD-CTX-012 restores
//! the trigger of a replayed delivery, so such a process reproduces its outcome.
//!
//! **Backfill (FR-EVT-072).** `backfill_projection` builds the rows of a balance
//! projection from the ledger entries (the authoritative history) in chunks of commits,
//! each chunk in one step of the store, and records its progress:
//!
//! - a `sync` projection that is `pending` on a branch (declared with `build: false`, or
//!   by a class in a VAE whose `projection_build` is `deferred`) is maintained by the
//!   flush of every commit since its declaration; the backfill writes the rows of the
//!   commits from the fork point of the branch up to its head. The rows of a commit are a
//!   function of its entries, so a chunk that overlaps the rows a flush wrote, or a chunk
//!   repeated after a crash, leaves the same rows. When the cursor reaches the head the
//!   branch is switched to `current` in the same step: every commit up to the head was
//!   built, every later one is maintained — there is no gap, and the rows equal those of
//!   `rebuild_projection` at that commit;
//! - an `async` projection is brought forward from its watermark in the same chunks; the
//!   watermark moves with every chunk, so a read during the backfill is answered at the
//!   commit the projection reflects.
//!
//! While a `sync` branch is pending a read fails with `ANL.PROJECTION_STALE` or, with
//! `scan`, is answered from the entries, as before.
//!
//! | Operation | Input | Result |
//! |---|---|---|
//! | `released_events` | `{branch?, from_cseq?, to_cseq?, from?, to?, types?, object_id?, after?, limit?}` | `{events, next?}`; kernel operation |
//! | `process_replay` | `{process_id, debug?}` | `{reproduced, outcome_hash, divergence?, trace?}` (IF-DVM-035); kernel operation |
//! | `projection_build` | `{mode?}` | `{mode}`: `at_once` or `deferred`; kernel operation |
//! | `backfill_projection` | `{name, branch?, chunk?, steps?, restart?}` | `{projection, done, branches}`; kernel operation |
//! | `backfill_status` | `{name?}` | `{backfills}`; kernel operation |

use crate::projections::{entry_parts, row_of};
use crate::stateful::Engine;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use ubos_ledger::projection::{Declaration, Mode, Set};
use ubos_runtime::Core;
use ubos_store::DeltaRow;
use ubos_types::error::invalid;
use ubos_types::{BpaError, content_id};

/// The settings key of the backfills and their progress.
const BACKFILL: &str = "projection_backfill";
/// The settings key of the way class projections are built.
const BUILD: &str = "projection_build";
/// Commits of a backfill chunk when the caller names none.
pub const BACKFILL_CHUNK: u64 = 1_000;
/// Events of a page of `released_events` when the caller names none, and at most.
const EVENTS_PAGE: usize = 1_000;
const EVENTS_MAX: usize = 10_000;

fn s<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

/// True for the trigger of a replayed delivery (FR-EVT-073).
pub fn is_replayed(trigger: &Value) -> bool {
    trigger.get("replay") == Some(&json!(true))
}

/// True when the process is a replayed delivery whose external effects are suppressed:
/// its trigger has `replay: true` and not `allow_effects: true`.
pub fn suppresses(core: &Core) -> bool {
    let t = &core.context["trigger"];
    is_replayed(t) && t.get("allow_effects") != Some(&json!(true))
}

/// The result of a connector call that a replayed delivery did not make.
pub fn suppressed() -> Value {
    json!({"suppressed": true, "reason": "replay"})
}

/// Mark an effect released by a replayed delivery (`trigger` of its process), so that
/// the deliveries it causes are replayed deliveries too.
pub fn mark_effect(item: &mut Value, trigger: &Value) {
    if is_replayed(trigger) {
        item["replay"] = json!(true);
    }
}

fn instant(i: &Value, k: &str) -> Result<Option<String>, BpaError> {
    match i.get(k).filter(|v| !v.is_null()) {
        None => Ok(None),
        Some(v) => {
            let t = v
                .as_str()
                .ok_or_else(|| invalid(format!("{k} is an instant")))?;
            ubos_types::time::parse_instant(t)
                .map(|x| Some(ubos_types::time::format_instant(&x)))
                .map_err(|_| invalid(format!("{k} is an instant")))
        }
    }
}

fn ordinal(i: &Value, k: &str) -> Result<Option<u64>, BpaError> {
    match i.get(k).filter(|v| !v.is_null()) {
        None => Ok(None),
        Some(v) => v
            .as_u64()
            .map(Some)
            .ok_or_else(|| invalid(format!("{k} is a commit ordinal"))),
    }
}

fn progress(rec: &Value) -> Value {
    let g = |k: &str| rec.get(k).and_then(Value::as_u64).unwrap_or_default();
    let (from, cursor, target) = (g("from"), g("cursor"), g("target").max(g("cursor")));
    let total = target.saturating_sub(from);
    let done = cursor.saturating_sub(from);
    let percent = if total == 0 {
        100
    } else {
        done.saturating_mul(100) / total
    };
    json!({"commits_done": done, "commits_total": total, "entries": g("entries"),
        "rows": g("rows"), "chunks": g("chunks"), "percent": percent})
}

impl Engine {
    /// `released_events {branch?, from_cseq?, to_cseq?, from?, to?, types?, object_id?,
    /// after?, limit?}` (FR-EVT-071, DSN-NOD-206): the effects the commits `from_cseq
    /// ..= to_cseq` of a branch released (default: from its first commit to its head), in
    /// release order. `from` and `to` are instants: only the effects of commits with
    /// `from <= tx_time < to` are returned. `types` is a list of effect types (`["*"]`
    /// or absent for all), `object_id` the object of the effects. Each event is the
    /// effect as released — `{effect_id, type, branch, cseq, object_id?, payload?}` —
    /// with the transaction time of its commit as `at`.
    ///
    /// A page holds the matching effects among at most `limit` released ones (default
    /// 1,000, at most 10,000); `next` (`{cseq, skip}`) is given as `after` to read on.
    /// The effects released without a commit (STD-TIME-050) are under ordinal 0 and are
    /// read with `from_cseq: 0` and no time range.
    pub fn released_events(&mut self, i: &Value) -> Result<Value, BpaError> {
        let branch = s(i, "branch").unwrap_or("main").to_string();
        let head = self.branch_head(&branch)?;
        let (t_from, t_to) = (instant(i, "from")?, instant(i, "to")?);
        let timed = t_from.is_some() || t_to.is_some();
        let mut from = ordinal(i, "from_cseq")?.unwrap_or(1);
        let to = ordinal(i, "to_cseq")?.unwrap_or(head).min(head);
        let mut skip = 0usize;
        if let Some(a) = i.get("after").filter(|a| !a.is_null()) {
            let c = a
                .get("cseq")
                .and_then(Value::as_u64)
                .ok_or_else(|| invalid("after is {cseq, skip}"))?;
            from = from.max(c);
            if from == c {
                skip = a.get("skip").and_then(Value::as_u64).unwrap_or_default() as usize;
            }
        }
        let limit = i
            .get("limit")
            .and_then(Value::as_u64)
            .map_or(EVENTS_PAGE, |n| (n as usize).clamp(1, EVENTS_MAX));
        let types: Option<Vec<String>> = match i.get("types").filter(|t| !t.is_null()) {
            None => None,
            Some(t) => {
                let l = t
                    .as_array()
                    .filter(|l| l.iter().all(Value::is_string))
                    .ok_or_else(|| invalid("types is a list of event types"))?;
                let l: Vec<String> = l
                    .iter()
                    .filter_map(|x| x.as_str().map(str::to_string))
                    .collect();
                (!l.iter().any(|x| x == "*")).then_some(l)
            }
        };
        let object = s(i, "object_id");
        if from > to {
            return Ok(json!({"events": []}));
        }
        let raw = self
            .store
            .outbox_between(&branch, from, to, skip + limit + 1)?;
        let more = raw.len() > skip + limit;
        let page: Vec<Value> = raw.into_iter().skip(skip).take(limit).collect();
        let mut times: BTreeMap<u64, Option<String>> = BTreeMap::new();
        let mut events = Vec::new();
        for e in &page {
            let cseq = e.get("cseq").and_then(Value::as_u64).unwrap_or_default();
            let at = match times.get(&cseq) {
                Some(at) => at.clone(),
                None => {
                    let at = match self.store.commit_at(&branch, cseq)? {
                        Some(no) if cseq > 0 => self.store.commit_meta(no)?["tx_time"]
                            .as_str()
                            .map(str::to_string),
                        _ => None,
                    };
                    times.insert(cseq, at.clone());
                    at
                }
            };
            if timed {
                let Some(t) = at.as_deref() else {
                    continue;
                };
                if t_from.as_deref().is_some_and(|f| t < f)
                    || t_to.as_deref().is_some_and(|x| t >= x)
                {
                    continue;
                }
            }
            if types
                .as_ref()
                .is_some_and(|l| !l.iter().any(|x| Some(x.as_str()) == s(e, "type")))
                || object.is_some_and(|o| s(e, "object_id") != Some(o))
            {
                continue;
            }
            let mut ev = e.clone();
            ev["at"] = json!(at);
            events.push(ev);
        }
        let mut out = json!({ "events": events });
        if more && let Some(last) = page.last() {
            let c = last.get("cseq").and_then(Value::as_u64).unwrap_or_default();
            let same = page
                .iter()
                .filter(|e| e.get("cseq").and_then(Value::as_u64).unwrap_or_default() == c)
                .count();
            let before = if c == from { skip } else { 0 };
            out["next"] = json!({"cseq": c, "skip": before + same});
        }
        Ok(out)
    }

    /// `process_replay {process_id, debug?}` (IF-DVM-035, DSN-DVM-631, -634): re-execute
    /// a process from its journal (STD-CTX-012) and report `{reproduced, outcome_hash,
    /// divergence?}`; `outcome_hash` is the content ID of the journaled outputs. With
    /// `debug` the result has the `trace` of the journaled instructions up to the first
    /// divergence: `{seq, instruction, args_hash, result_hash}` each.
    pub fn process_replay(&mut self, i: &Value) -> Result<Value, BpaError> {
        let pid = s(i, "process_id").ok_or_else(|| invalid("process_id is required"))?;
        let journal = self.journal_full(pid)?;
        let r = self.replay_process(pid, None, None)?;
        let reproduced = r["outcome"] == json!("identical");
        let mut out = json!({"reproduced": reproduced,
            "outcome_hash": content_id("ubos.chunk.v1", &journal["outputs"])?});
        if !reproduced {
            out["divergence"] = r["divergence"].clone();
        }
        if i.get("debug") == Some(&json!(true)) {
            let upto = r["divergence"]["seq"].as_u64().unwrap_or(u64::MAX);
            let trace: Vec<Value> = journal["records"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|rec| rec["seq"].as_u64().unwrap_or_default() <= upto)
                .map(|rec| {
                    json!({"seq": rec["seq"], "instruction": rec["instruction"],
                        "args_hash": rec["args_hash"], "result_hash": rec["result_ref"]})
                })
                .collect();
            out["trace"] = json!(trace);
        }
        Ok(out)
    }

    /// True when the projections the classes declare are left to `backfill_projection`.
    pub(crate) fn projection_build_deferred(&mut self) -> Result<bool, BpaError> {
        Ok(self.store.meta(BUILD)? == Some(json!("deferred")))
    }

    /// `projection_build {mode?}` (FR-EVT-072): how the rows of a projection that a class
    /// declares over existing entries are built — `at_once` (default: when the classes
    /// are loaded) or `deferred` (the projection is pending, or behind, until
    /// `backfill_projection` built it). Without `mode` the setting is read.
    pub fn projection_build(&mut self, i: &Value) -> Result<Value, BpaError> {
        match s(i, "mode") {
            Some(m @ ("at_once" | "deferred")) => self.store.put_meta(BUILD, &json!(m))?,
            Some(_) => return Err(invalid("mode is at_once or deferred")),
            None if i.get("mode").is_some_and(|m| !m.is_null()) => {
                return Err(invalid("mode is at_once or deferred"));
            }
            None => {}
        }
        let mode = if self.projection_build_deferred()? {
            "deferred"
        } else {
            "at_once"
        };
        Ok(json!({ "mode": mode }))
    }

    fn backfills(&mut self) -> Result<Map<String, Value>, BpaError> {
        Ok(self
            .store
            .meta(BACKFILL)?
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default())
    }

    /// The fork point of a branch: no row is local before it.
    fn fork_point(&mut self, branch: &str) -> Result<u64, BpaError> {
        Ok(self
            .store
            .branch(branch)?
            .and_then(|r| r.parent)
            .map_or(0, |(_, fork)| fork))
    }

    /// The delta rows of the entries the commits `after < cseq <= upto` appended to a
    /// branch, and the number of entries of the class of the projection among them.
    fn chunk_rows(
        &mut self,
        d: &Declaration,
        branch: &str,
        after: u64,
        upto: u64,
    ) -> Result<(Vec<(u64, DeltaRow)>, u64), BpaError> {
        let mut by_commit: BTreeMap<u64, Vec<Value>> = BTreeMap::new();
        let mut entries = 0;
        for e in self.store.entries_between(branch, after, upto)? {
            if s(&e, "class") == Some(d.class.as_str()) {
                let cseq = e.get("cseq").and_then(Value::as_u64).unwrap_or_default();
                by_commit.entry(cseq).or_default().push(e);
                entries += 1;
            }
        }
        let mut set = Set::new();
        set.put(d.clone());
        let mut rows = Vec::new();
        for (cseq, es) in &by_commit {
            let ds = set.deltas(es.iter().map(entry_parts), d.mode)?;
            rows.extend(ds.iter().map(|x| (*cseq, row_of(x))));
        }
        Ok((rows, entries))
    }

    /// `backfill_projection {name, branch?, chunk?, steps?, restart?}` (FR-EVT-072,
    /// DSN-NOD-207): build the rows of a projection from the ledger entries of a branch
    /// (every branch when none is named) in chunks of `chunk` commits (default 1,000). A
    /// call writes at most `steps` chunks per branch (all of them when absent) and
    /// returns; the next call continues where the progress record stands, so a host runs
    /// the backfill as a job beside live writes. `restart` discards the rows of the
    /// branch first and builds them anew.
    ///
    /// The result is `{projection, done, branches: {branch: {state, cursor, target,
    /// progress}}}`: `state` is `running` until the cursor reached the head of the branch
    /// and the projection was switched to live maintenance (`current`). See the module
    /// documentation for the switch.
    pub fn backfill_projection(&mut self, i: &Value) -> Result<Value, BpaError> {
        let d = self.declaration(s(i, "name").unwrap_or_default())?;
        let chunk = match i.get("chunk").filter(|c| !c.is_null()) {
            None => BACKFILL_CHUNK,
            Some(c) => c
                .as_u64()
                .filter(|n| *n >= 1)
                .ok_or_else(|| invalid("chunk is a number of commits, at least 1"))?,
        };
        let steps = match i.get("steps").filter(|c| !c.is_null()) {
            None => u64::MAX,
            Some(c) => c
                .as_u64()
                .filter(|n| *n >= 1)
                .ok_or_else(|| invalid("steps is a number of chunks, at least 1"))?,
        };
        let restart = i.get("restart") == Some(&json!(true));
        let branches = match s(i, "branch") {
            Some(b) => {
                self.branch_head(b)?;
                vec![b.to_string()]
            }
            None => self.store.branch_names()?,
        };
        let mut all = self.backfills()?;
        let mut mine = all
            .get(&d.name)
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        let mut out = Map::new();
        let mut done = true;
        for b in branches {
            let fork = self.fork_point(&b)?;
            if restart {
                // the rows and checkpoints of the branch go in one step; from here the
                // branch is pending (`sync`) or reflects its fork point (`async`)
                self.store.put_deltas(&b, &d.name, &[], true)?;
                let st = self.projections.status.entry(d.name.clone()).or_default();
                match d.mode {
                    Mode::Sync => {
                        st.pending.insert(b.clone());
                    }
                    Mode::Async => {
                        st.watermarks.insert(b.clone(), fork);
                    }
                }
                self.save_projections()?;
                mine.remove(&b);
            }
            let pending = self
                .projections
                .status
                .get(&d.name)
                .is_some_and(|st| st.pending.contains(&b));
            let start = match d.mode {
                Mode::Sync if pending => fork,
                Mode::Sync => self.branch_head(&b)?,
                Mode::Async => self.watermark(&d.name, &b)?.max(fork),
            };
            let mut rec = match mine.get(&b) {
                Some(r) if r["state"] == json!("running") => r.clone(),
                _ => json!({"state": "running", "from": start, "cursor": start,
                    "entries": 0, "rows": 0, "chunks": 0, "started_at": self.now}),
            };
            // an `async` projection moved by `rebuild_projection` since: go on from there
            let mut cursor = rec["cursor"].as_u64().unwrap_or(start);
            if d.mode == Mode::Async || !pending {
                cursor = cursor.max(start);
            }
            let mut left = steps;
            loop {
                let head = self.branch_head(&b)?;
                rec["target"] = json!(head);
                if cursor >= head {
                    // the switch: every commit up to the head is built, every later one
                    // is maintained by its flush (`sync`) or read at the watermark (`async`)
                    let st = self.projections.status.entry(d.name.clone()).or_default();
                    st.pending.remove(&b);
                    if d.mode == Mode::Async {
                        st.watermarks.insert(b.clone(), head);
                    }
                    self.save_projections()?;
                    rec["state"] = json!("current");
                    rec["cursor"] = json!(head);
                    rec["finished_at"] = json!(self.now);
                    break;
                }
                if left == 0 {
                    break;
                }
                left -= 1;
                let upto = cursor.saturating_add(chunk).min(head);
                let (rows, entries) = self.chunk_rows(&d, &b, cursor, upto)?;
                self.store
                    .put_deltas_range(&b, &d.name, cursor, upto, &rows)?;
                cursor = upto;
                let add = |v: &Value, n: u64| json!(v.as_u64().unwrap_or_default() + n);
                rec["cursor"] = json!(cursor);
                rec["entries"] = add(&rec["entries"], entries);
                rec["rows"] = add(&rec["rows"], rows.len() as u64);
                rec["chunks"] = add(&rec["chunks"], 1);
                rec["updated_at"] = json!(self.now);
                if d.mode == Mode::Async {
                    self.projections
                        .status
                        .entry(d.name.clone())
                        .or_default()
                        .watermarks
                        .insert(b.clone(), cursor);
                    self.save_projections()?;
                }
                // the progress is durable after every chunk: a host that stops here
                // continues from the cursor
                mine.insert(b.clone(), rec.clone());
                all.insert(d.name.clone(), Value::Object(mine.clone()));
                self.store.put_meta(BACKFILL, &Value::Object(all.clone()))?;
            }
            done &= rec["state"] == json!("current");
            mine.insert(b.clone(), rec.clone());
            let mut view = rec.clone();
            view["progress"] = progress(&rec);
            out.insert(b, view);
        }
        all.insert(d.name.clone(), Value::Object(mine));
        self.store.put_meta(BACKFILL, &Value::Object(all))?;
        Ok(json!({"projection": d.name, "done": done, "branches": out}))
    }

    /// `backfill_status {name?}` (FR-EVT-072): the progress of the backfills — per
    /// projection and branch `{projection, branch, state, from, cursor, target, progress,
    /// started_at, updated_at?, finished_at?}`. A projection that is pending or behind on
    /// a branch without a backfill under way is listed as `pending`.
    pub fn backfill_status(&mut self, i: &Value) -> Result<Value, BpaError> {
        let only = s(i, "name");
        if let Some(n) = only {
            self.declaration(n)?;
        }
        let all = self.backfills()?;
        let info = self.projections_info(&match only {
            Some(n) => json!({ "name": n }),
            None => json!({}),
        })?;
        let mut out = Vec::new();
        for p in info["projections"].as_array().into_iter().flatten() {
            let name = s(p, "name").unwrap_or_default();
            for row in p["branches"].as_array().into_iter().flatten() {
                let b = s(row, "branch").unwrap_or_default();
                let behind = matches!(s(row, "state"), Some("pending" | "lagging"));
                let mut rec = match all.get(name).and_then(|m| m.get(b)) {
                    Some(r) if r["state"] == json!("running") || !behind => r.clone(),
                    _ if behind => {
                        let fork = self.fork_point(b)?;
                        let at = row["watermark"].as_u64().unwrap_or(fork);
                        json!({"state": "pending", "from": at, "cursor": at})
                    }
                    _ => continue,
                };
                if rec["state"] != json!("current") {
                    rec["target"] = row["head"].clone();
                }
                rec["progress"] = progress(&rec);
                rec["projection"] = json!(name);
                rec["branch"] = json!(b);
                out.push(rec);
            }
        }
        Ok(json!({ "backfills": out }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_trigger_decides_what_a_replayed_delivery_suppresses() {
        assert!(!is_replayed(&json!({"type": "event"})));
        assert!(!is_replayed(&Value::Null));
        assert!(is_replayed(&json!({"type": "event", "replay": true})));
        let mut item = json!({"effect_id": "p/1", "type": "Pinged"});
        mark_effect(&mut item, &json!({"type": "event"}));
        assert!(item.get("replay").is_none());
        mark_effect(&mut item, &json!({"replay": true, "allow_effects": true}));
        assert_eq!(item["replay"], json!(true));
    }

    #[test]
    fn progress_is_counted_in_commits() {
        let p = progress(
            &json!({"from": 10, "cursor": 35, "target": 110, "entries": 7, "rows": 9, "chunks": 1}),
        );
        assert_eq!(p["commits_done"], json!(25));
        assert_eq!(p["commits_total"], json!(100));
        assert_eq!(p["percent"], json!(25));
        assert_eq!(
            progress(&json!({"from": 4, "cursor": 4, "target": 4}))["percent"],
            json!(100)
        );
    }
}

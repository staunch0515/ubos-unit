//! Schedules (BPA 1.0-rc12, STD-TXN-095; DEC-117, findings LV-13, DM-2 and DM-3).
//!
//! A schedule is a Definition object of the genesis class `Schedule` (`DAT-Schedule`,
//! below `ConfigAsset`): a rule, a time zone, an active window, a misfire policy, a target
//! and the principal a firing runs as.
//!
//! - **Rule.** `{cron}` — `minute hour day month weekday` with numbers, `*`, lists, ranges
//!   and steps, weekday 0 is Sunday, and a day that matches either the day or the weekday
//!   when both are restricted — or `{calendar, at}`: one slot at a local time on each
//!   business day of a business calendar. A slot is a local time of the schedule's zone:
//!   one that does not exist is the first instant after the gap, one that occurs twice is
//!   its earlier instant (STD-FND-016).
//! - **Operations.** `schedule_slots` lists the slots of a range; `schedule_due` gives the
//!   slots to fire now after the misfire policy (`skip`, `fire_once`, `fire_all`; a slot
//!   that is due at this instant fires whatever the policy); `fire_schedule` runs the
//!   target for one slot — a port, a function of a logic asset, a workflow or the close of
//!   a period — as one process of the schedule's principal, with `{expr}` values of the
//!   target evaluated over the slot.
//! - **Once.** A slot is fired once per schedule and line: the record of a firing is kept
//!   under `(branch, schedule, slot)` and a second firing answers `duplicate` with the
//!   process of the first. The identifiers of the process, of a workflow instance and of a
//!   close artefact are derived from the schedule and the slot.

use std::collections::BTreeSet;

use serde_json::{Map, Value, json};
use ubos_types::BpaError;
use ubos_types::time::{
    format_instant, instant_to_local, local_to_instant, parse_date, parse_instant,
};
use ubos_version::Repo;

use crate::stateful::Engine;
use crate::workflows::derived_uuid;

/// The genesis class of schedules.
pub const SCHEDULE_CLASS: &str = "Schedule";
/// The most slots one read gives.
pub const MAX_SLOTS: usize = 1000;
/// The longest range of a read, in days (ten years).
const MAX_DAYS: i64 = 3700;
const MISFIRE: &[&str] = &["skip", "fire_once", "fire_all"];
const MEMBERS: &[&str] = &[
    "name",
    "rule",
    "time_zone",
    "window",
    "misfire",
    "target",
    "run_as",
    "enabled",
    "paused",
    "branch",
    "description",
];
const FIELDS: &[(&str, u32, u32)] = &[
    ("minute", 0, 59),
    ("hour", 0, 23),
    ("day", 1, 31),
    ("month", 1, 12),
    ("weekday", 0, 6),
];

fn s<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

fn present<'a>(v: &'a Value, k: &str) -> Option<&'a Value> {
    v.get(k).filter(|x| !x.is_null())
}

fn invalid(reason: &str) -> BpaError {
    BpaError::with_details("MODEL.INVALID_VALUE", json!({"reason": reason}))
}

fn invalid_field(reason: &str, field: &str) -> BpaError {
    BpaError::with_details(
        "MODEL.INVALID_VALUE",
        json!({"reason": reason, "field": field}),
    )
}

fn incomplete(m: &str) -> BpaError {
    BpaError::new("MODEL.DECLARATION_INCOMPLETE", m)
}

/// The members of a target of a kind, and those it needs.
fn target_members(kind: &str) -> Option<(&'static [&'static str], &'static [&'static str])> {
    Some(match kind {
        "port" => (&["target", "port", "params"], &["target", "port"]),
        "logic" => (&["asset", "function", "args"], &["asset", "function"]),
        "workflow" => (&["definition", "variables"], &["definition"]),
        "close_period" => (&["period"], &["period"]),
        _ => return None,
    })
}

/// One field of a cron rule.
#[derive(Debug, Clone)]
struct CronField {
    values: BTreeSet<u32>,
    any: bool,
}

fn number(t: &str) -> Option<u32> {
    if t.is_empty() || !t.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some(t.parse::<u32>().unwrap_or(u32::MAX))
}

/// `minute hour day month weekday`: numbers, `*`, lists, ranges and steps.
fn parse_cron(rule: &Value) -> Result<Vec<CronField>, BpaError> {
    let parts: Vec<&str> = rule
        .as_str()
        .map(|t| t.split_whitespace().collect())
        .unwrap_or_default();
    if parts.len() != 5 {
        return Err(invalid(
            "a cron rule has five fields: minute hour day month weekday",
        ));
    }
    let mut out = Vec::new();
    for (part, (name, lo, hi)) in parts.iter().zip(FIELDS) {
        let mut values = BTreeSet::new();
        for item in part.split(',') {
            let (rng, step) = match item.split_once('/') {
                Some((r, st)) => (r, Some(st)),
                None => (item, None),
            };
            let step = match step {
                None => None,
                Some(st) => Some(
                    number(st)
                        .filter(|n| *n >= 1)
                        .ok_or_else(|| invalid_field("a step is a positive number", name))?,
                ),
            };
            let (a, b) = if rng == "*" {
                (*lo, *hi)
            } else {
                let bad =
                    || invalid_field("a field holds numbers, ranges, lists, steps or *", name);
                match rng.split_once('-') {
                    Some((a, b)) => (number(a).ok_or_else(bad)?, number(b).ok_or_else(bad)?),
                    None => {
                        let a = number(rng).ok_or_else(bad)?;
                        (a, if step.is_some() { *hi } else { a })
                    }
                }
            };
            if !(*lo <= a && a <= b && b <= *hi) {
                return Err(invalid_field("a value is outside the field", name));
            }
            values.extend((a..=b).step_by(step.unwrap_or(1) as usize));
        }
        out.push(CronField {
            values,
            any: *part == "*",
        });
    }
    Ok(out)
}

/// `HH:MM` as a local time with seconds.
fn at_time(v: &Value) -> Result<String, BpaError> {
    let ok = v.as_str().filter(|t| {
        let b = t.as_bytes();
        b.len() == 5
            && b[2] == b':'
            && [0, 1, 3, 4].iter().all(|i| b[*i].is_ascii_digit())
            && t[..2].parse::<u32>().is_ok_and(|h| h < 24)
            && t[3..].parse::<u32>().is_ok_and(|m| m < 60)
    });
    ok.map(|t| format!("{t}:00"))
        .ok_or_else(|| invalid("at is a local time HH:MM"))
}

fn zone(b: &Value) -> Result<&str, BpaError> {
    match present(b, "time_zone") {
        None => Ok("UTC"),
        Some(z) => z.as_str().ok_or_else(|| invalid("unknown time zone")),
    }
}

/// The sources of the `{expr}` values of a target.
fn exprs<'a>(v: &'a Value, out: &mut Vec<&'a str>) -> Result<(), BpaError> {
    match v {
        Value::Object(o) if o.len() == 1 && o.contains_key("expr") => {
            let src = o["expr"]
                .as_str()
                .filter(|t| !t.trim().is_empty())
                .ok_or_else(|| invalid("expr is an L1 expression"))?;
            out.push(src);
        }
        Value::Object(o) => {
            for x in o.values() {
                exprs(x, out)?;
            }
        }
        Value::Array(a) => {
            for x in a {
                exprs(x, out)?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// `DAT-Schedule` (STD-TXN-095): the form of the body of a schedule.
pub fn check_schedule(b: &Value) -> Result<(), BpaError> {
    let Some(members) = b.as_object() else {
        return Err(incomplete("a schedule is an object"));
    };
    if members.keys().any(|k| !MEMBERS.contains(&k.as_str())) {
        return Err(invalid("unknown member of a schedule"));
    }
    let rule = b.get("rule").and_then(Value::as_object);
    let keys: Vec<&str> = rule
        .map(|r| r.keys().map(String::as_str).collect())
        .unwrap_or_default();
    match keys.as_slice() {
        ["cron"] => {
            parse_cron(&b["rule"]["cron"])?;
        }
        ["at", "calendar"] => {
            if !s(&b["rule"], "calendar").is_some_and(|c| c.starts_with("ubos://")) {
                return Err(invalid("calendar is the URI of a business calendar"));
            }
            at_time(&b["rule"]["at"])?;
        }
        _ => return Err(incomplete("a rule is {cron} or {calendar, at}")),
    }
    local_to_instant("2026-01-01", "00:00:00", zone(b)?, None)?;
    if let Some(w) = present(b, "window") {
        let bad = || invalid("a window is {from, to} of dates");
        let o = w.as_object().ok_or_else(bad)?;
        for (k, v) in o {
            if k != "from" && k != "to" {
                return Err(bad());
            }
            parse_date(v.as_str().ok_or_else(bad)?)?;
        }
        if let (Some(f), Some(t)) = (s(w, "from"), s(w, "to"))
            && f >= t
        {
            return Err(invalid("empty window"));
        }
    }
    if !MISFIRE.contains(&misfire(b)) {
        return Err(invalid("misfire is skip, fire_once or fire_all"));
    }
    let t = b.get("target").filter(|t| t.is_object());
    let Some((t, (all, required))) = t.and_then(|t| Some((t, target_members(s(t, "kind")?)?)))
    else {
        return Err(incomplete(
            "a target is {kind: port | logic | workflow | close_period, …}",
        ));
    };
    let known = |k: &str| k == "kind" || all.contains(&k);
    if !t.as_object().is_some_and(|o| o.keys().all(|k| known(k)))
        || required.iter().any(|k| t.get(*k).is_none())
    {
        return Err(BpaError::with_details(
            "MODEL.INVALID_VALUE",
            json!({"reason": format!("the members of a {} target are {}",
                s(t, "kind").unwrap_or_default(), all.join(", "))}),
        ));
    }
    let mut sources = Vec::new();
    exprs(t, &mut sources)?;
    for src in sources {
        ubos_expr::parse(&json!(src))?;
    }
    if !s(b, "run_as").is_some_and(|d| d.starts_with("did:")) {
        return Err(incomplete(
            "run_as is the DID of the principal a firing runs as",
        ));
    }
    Ok(())
}

fn misfire(b: &Value) -> &str {
    match present(b, "misfire") {
        None => "fire_once",
        Some(m) => m.as_str().unwrap_or_default(),
    }
}

fn off(b: &Value) -> bool {
    b.get("enabled") == Some(&json!(false)) || b.get("paused") == Some(&json!(true))
}

fn just_before(instant: &str) -> Result<String, BpaError> {
    Ok(format_instant(
        &(parse_instant(instant)? - chrono::Duration::microseconds(1)),
    ))
}

fn instant_of<'a>(i: &'a Value, k: &str) -> Result<&'a str, BpaError> {
    let t = s(i, k).ok_or_else(|| incomplete(k))?;
    parse_instant(t)?;
    Ok(t)
}

fn fired_key(branch: &str, oid: &str, slot: &str) -> String {
    format!("schedule:{branch}:{oid}:{slot}")
}

impl Engine {
    /// The schedule a reference names (an identifier or a canonical URI) at the head of a
    /// branch, and its body.
    fn schedule_object(
        &mut self,
        branch: &str,
        reference: Option<&Value>,
    ) -> Result<(String, Value), BpaError> {
        let unknown = || BpaError::new("IAM.NOT_FOUND", "unknown schedule");
        let (oid, o) = reference
            .and_then(|r| self.buk_ref(branch, r))
            .ok_or_else(unknown)?;
        let below = self
            .registry
            .class(&o.class)
            .is_ok_and(|c| c.linearization.iter().any(|x| x == SCHEDULE_CLASS));
        if !below || o.timeline.is_empty() {
            return Err(unknown());
        }
        let v = Repo::new(self.store.as_mut(), &self.registry).version(&o.head)?;
        if v["tombstone"] == json!(true) {
            return Err(unknown());
        }
        Ok((oid, v["body"].clone()))
    }

    /// The local times of the slots of a rule on a local date.
    fn schedule_day(
        &mut self,
        branch: &str,
        b: &Value,
        cron: Option<&[CronField]>,
        d: chrono::NaiveDate,
    ) -> Result<Vec<String>, BpaError> {
        use chrono::Datelike;
        let day = d.format("%Y-%m-%d").to_string();
        let w = &b["window"];
        if s(w, "from").is_some_and(|f| day.as_str() < f)
            || s(w, "to").is_some_and(|t| day.as_str() >= t)
        {
            return Ok(Vec::new());
        }
        let Some(c) = cron else {
            let r = self
                .business_day(&json!({"branch": branch, "calendar": b["rule"]["calendar"],
                "fn": "is_business_day", "date": day, "asof": day}))?;
            return Ok(if r["value"] == json!(true) {
                vec![at_time(&b["rule"]["at"])?]
            } else {
                Vec::new()
            });
        };
        let (mi, ho, dom, mon, dow) = (&c[0], &c[1], &c[2], &c[3], &c[4]);
        if !mon.values.contains(&d.month()) {
            return Ok(Vec::new());
        }
        let in_dom = dom.values.contains(&d.day());
        let in_dow = dow.values.contains(&d.weekday().num_days_from_sunday());
        // classic cron: when day and weekday are both restricted, either matches
        let day_ok = if !dom.any && !dow.any {
            in_dom || in_dow
        } else {
            in_dom && in_dow
        };
        if !day_ok {
            return Ok(Vec::new());
        }
        Ok(ho
            .values
            .iter()
            .flat_map(|h| mi.values.iter().map(move |m| format!("{h:02}:{m:02}:00")))
            .collect())
    }

    /// The slots `s` of a schedule with `after < s <= to` (or `< to`), in order.
    fn schedule_range(
        &mut self,
        branch: &str,
        b: &Value,
        after: &str,
        to: &str,
        inclusive: bool,
    ) -> Result<Vec<String>, BpaError> {
        let tz = zone(b)?.to_string();
        let cron = match b["rule"].get("cron") {
            Some(c) => Some(parse_cron(c)?),
            None => None,
        };
        let d0 = parse_instant(after)?.date_naive() - chrono::Duration::days(1);
        let d1 = parse_instant(to)?.date_naive() + chrono::Duration::days(1);
        if (d1 - d0).num_days() > MAX_DAYS {
            return Err(BpaError::new(
                "LOGIC.LIMIT_EXCEEDED",
                "the range of a schedule read is at most ten years",
            ));
        }
        let mut out: Vec<String> = Vec::new();
        let mut d = d0;
        while d <= d1 {
            let day = d.format("%Y-%m-%d").to_string();
            for t in self.schedule_day(branch, b, cron.as_deref(), d)? {
                // a gap: the first instant after it; a fold: the earlier instant
                let slot = local_to_instant(&day, &t, &tz, None)?;
                let within = if inclusive {
                    slot.as_str() <= to
                } else {
                    slot.as_str() < to
                };
                if after < slot.as_str() && within && out.last().is_none_or(|l| *l < slot) {
                    out.push(slot);
                    if out.len() > MAX_SLOTS {
                        return Err(BpaError::new(
                            "LOGIC.LIMIT_EXCEEDED",
                            format!("more than {MAX_SLOTS} slots"),
                        ));
                    }
                }
            }
            d += chrono::Duration::days(1);
        }
        Ok(out)
    }

    /// `schedule_slots {branch, schedule, from, to}`: the slots `s` with `from <= s < to`.
    pub fn schedule_slots(&mut self, i: &Value) -> Result<Value, BpaError> {
        let branch = s(i, "branch").unwrap_or("main").to_string();
        let (oid, b) = self.schedule_object(&branch, i.get("schedule"))?;
        let after = just_before(instant_of(i, "from")?)?;
        let slots = self.schedule_range(&branch, &b, &after, instant_of(i, "to")?, false)?;
        Ok(json!({"schedule": oid, "slots": slots}))
    }

    /// `schedule_due {branch, schedule, after}`: the slots to fire now, after the misfire
    /// policy, and the missed slots the policy leaves out.
    pub fn schedule_due(&mut self, i: &Value) -> Result<Value, BpaError> {
        let branch = s(i, "branch").unwrap_or("main").to_string();
        let (oid, b) = self.schedule_object(&branch, i.get("schedule"))?;
        if off(&b) {
            return Ok(json!({"schedule": oid, "fire": [], "skipped": []}));
        }
        let now = self.now.clone();
        let mut on_time = Vec::new();
        let mut missed = Vec::new();
        for slot in self.schedule_range(&branch, &b, instant_of(i, "after")?, &now, true)? {
            if self.store.meta(&fired_key(&branch, &oid, &slot))?.is_some() {
                continue;
            }
            if slot == now {
                on_time.push(slot);
            } else {
                missed.push(slot);
            }
        }
        let keep = match misfire(&b) {
            "fire_all" => missed.len(),
            "skip" => 0,
            _ => missed.len().min(1),
        };
        let mut fire = missed.split_off(missed.len() - keep);
        fire.extend(on_time);
        Ok(json!({"schedule": oid, "fire": fire, "skipped": missed}))
    }

    /// A value of a target with its `{expr}` members evaluated over the slot.
    fn schedule_value(&self, v: &Value, env: &Value) -> Result<Value, BpaError> {
        Ok(match v {
            Value::Object(o) if o.len() == 1 && o.contains_key("expr") => ubos_expr::eval_expr(
                &json!({"expr": o["expr"], "params_types": env["types"],
                        "params": env["values"], "ctx": {"now": self.now}}),
                None,
            )?["value"]
                .clone(),
            Value::Object(o) => {
                let mut out = Map::new();
                for (k, x) in o {
                    out.insert(k.clone(), self.schedule_value(x, env)?);
                }
                Value::Object(out)
            }
            Value::Array(a) => Value::Array(
                a.iter()
                    .map(|x| self.schedule_value(x, env))
                    .collect::<Result<_, _>>()?,
            ),
            other => other.clone(),
        })
    }

    /// `fire_schedule {branch, schedule, slot, ctx?, grants?}`: run the target for one
    /// slot, once. `ctx` and `grants` are a host's: the principal context of `run_as`.
    pub fn fire_schedule(&mut self, i: &Value) -> Result<Value, BpaError> {
        use chrono::Datelike;
        let branch = s(i, "branch").unwrap_or("main").to_string();
        let now = self.now.clone();
        Repo::new(self.store.as_mut(), &self.registry).check_active(&branch, &now)?;
        let (oid, b) = self.schedule_object(&branch, i.get("schedule"))?;
        let slot = instant_of(i, "slot")?.to_string();
        if off(&b) {
            return Err(BpaError::with_details(
                "FLOW.TRANSITION_NOT_ALLOWED",
                json!({"reason": "the schedule is disabled or paused"}),
            ));
        }
        let slot_error = |reason: &str| {
            BpaError::with_details(
                "MODEL.INVALID_VALUE",
                json!({"reason": reason, "slot": slot}),
            )
        };
        if self.schedule_range(&branch, &b, &just_before(&slot)?, &slot, true)? != [slot.clone()] {
            return Err(slot_error("not a slot of the schedule"));
        }
        if slot > now {
            return Err(slot_error("the slot is in the future"));
        }
        let target = s(&b, "branch").unwrap_or(&branch).to_string();
        let key = fired_key(&target, &oid, &slot);
        if let Some(pid) = self.store.meta(&key)? {
            return Ok(
                json!({"schedule": oid, "slot": slot, "status": "duplicate", "process_id": pid}),
            );
        }
        let local = instant_to_local(&slot, zone(&b)?)?.date();
        let ty = |name: &str, t: &str| json!({"name": name, "type": t});
        let env = json!({
            "types": {"slot": ty("slot", "instant"), "date": ty("date", "date"),
                "year": ty("year", "integer"), "month": ty("month", "integer"),
                "day": ty("day", "integer")},
            "values": {"slot": slot, "date": local.format("%Y-%m-%d").to_string(),
                "year": local.year(), "month": local.month(), "day": local.day()}});
        let kind = s(&b["target"], "kind").unwrap_or_default().to_string();
        let mut members = b["target"].clone();
        if let Some(o) = members.as_object_mut() {
            o.remove("kind");
        }
        let t = self.schedule_value(&members, &env)?;
        let pid = derived_uuid(&json!(["ubos.schedule.v1", oid, slot]))?;
        let mut process = json!({"process_id": pid, "kind": "schedule", "initiator": b["run_as"],
            "trigger": {"type": "schedule", "schedule": oid, "slot": slot}});
        // a host that drives the schedules states what its directory of identities says
        // of the principal the firing runs as (`ctx`: its kind, its role; `grants` of a
        // scoped credential): the target is then authorized as that principal, as a
        // request of it would be. The principal is the schedule's, never the host's.
        let host = i.get("ctx").filter(|c| c.is_object()).cloned();
        if let Some(c) = &host {
            if s(c, "principal").is_some_and(|p| Some(p) != s(&b, "run_as")) {
                return Err(BpaError::with_details(
                    "MODEL.INVALID_VALUE",
                    json!({"reason": "a firing runs as the principal of the schedule",
                        "field": "ctx"}),
                ));
            }
            for k in ["principal_kind", "role", "channel"] {
                if let Some(v) = present(c, k) {
                    process[k] = v.clone();
                }
            }
        }
        let grants = i.get("grants").filter(|g| g.is_array()).cloned();
        // the roles the directory of the host holds of a principal with several
        // (`roles` beside `ctx.role`; DEC-140 item 3)
        let roles = i.get("roles").filter(|r| r.is_array()).cloned();
        let as_principal = |mut input: Value| {
            if let Some(c) = &host {
                input["ctx"] = c.clone();
                input["ctx"]["principal"] = b["run_as"].clone();
            }
            if let Some(g) = &grants {
                input["grants"] = g.clone();
            }
            if let Some(r) = &roles {
                input["roles"] = r.clone();
            }
            input
        };
        let or = |v: &Value, d: Value| if v.is_null() { d } else { v.clone() };
        let result = match kind.as_str() {
            "port" => self.execute(&as_principal(json!({"branch": target,
                "target": t["target"], "port": t["port"],
                "params": or(&t["params"], json!({})), "process": process})))?["result"]
                .clone(),
            "logic" => self.execute(&as_principal(json!({"branch": target,
                "asset": t["asset"], "function": t["function"],
                "args": or(&t["args"], json!([])), "process": process})))?["result"]
                .clone(),
            "workflow" => {
                let iid = derived_uuid(&json!(["ubos.schedule.instance.v1", oid, slot]))?;
                let mut start = json!({"branch": target,
                    "definition": t["definition"], "instance_id": iid,
                    "variables": or(&t["variables"], json!({})), "process": process});
                if let Some(r) = &roles {
                    start["roles"] = r.clone();
                }
                let r = self.start_workflow(&start)?;
                json!({"instance_id": r["instance_id"], "status": r["status"]})
            }
            _ => {
                let period = match self.buk_ref(&target, &t["period"]) {
                    Some((p, _)) => json!(p),
                    None => t["period"].clone(),
                };
                let aid = derived_uuid(&json!(["ubos.schedule.close.v1", oid, slot]))?;
                let r = self.close_period(&json!({"branch": target, "period": period,
                    "process": process, "artefact_id": aid}))?;
                let mut out = Map::new();
                for k in ["tag", "artefact_id", "cseq"] {
                    if let Some(v) = r.get(k) {
                        out.insert(k.to_string(), v.clone());
                    }
                }
                Value::Object(out)
            }
        };
        self.store.put_meta(&key, &json!(pid))?;
        let mut shown = t;
        shown["kind"] = json!(kind);
        Ok(
            json!({"schedule": oid, "slot": slot, "status": "fired", "process_id": pid,
            "target": shown, "result": result}),
        )
    }
}

//! `ubos-ledger-suite` — the ledger routes of the Server (PH-2 step 3, part 3f; DEC-098):
//! the kernel's host operations for reference data, totals and roll-ups, periods,
//! matching and ingestion over `/api/v1/ledger/{vae}` (`ubos_node::ledger`), on a memory
//! VAE or on PostgreSQL.
//!
//! ```text
//! ubos-ledger-suite [--database URL] [--report <file>]
//! ```
//!
//! One Server in the `server` preset serves one VAE whose `main` holds a policy set: the
//! role `admin` may do everything, the role `clerk` may read and query, a principal
//! without a role may do nothing. The cases cover one happy path per route, calls without
//! a credential, without permission and with scoped API keys, the idempotent retry of a
//! mutation and the problem details of kernel errors. The classes are neutral: `Bucket`
//! below the genesis class `LedgerNode`, `Line` in double entry keyed by a node, `Span` a
//! period class that scopes the ledger class `Slip`, `Feed` a second ledger class and
//! `Holding` a class with a money field. With `--database` a second Server over the same
//! node answers the retry of a mutation after a restart from the kernel's record.

use serde_json::{Value, json};
use std::sync::Arc;
use std::time::{Duration, Instant};
use ubos_dvm::crypto;
use ubos_dvm::types::{BpaError, canonical};
use ubos_node::identity::Identity;
use ubos_node::server::{NodeVaes, Preset, Server, VaeHandle, memory_vae};

const PW: &str = "correct horse battery";
const VAE: &str = "acme";

fn err(m: impl std::fmt::Display) -> BpaError {
    BpaError::new("NOD.STORAGE_UNAVAILABLE", m.to_string())
}

fn check(cond: bool, what: impl std::fmt::Display) -> Result<(), BpaError> {
    if cond {
        Ok(())
    } else {
        Err(err(format!("check failed: {what}")))
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn id(n: u32) -> String {
    format!("01890a5d-ac98-7{:03x}-8000-{:012x}", n & 0xfff, n)
}

/// One HTTP/1.1 request: `(status, content type, JSON body)`.
fn http(
    addr: &str,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: Option<&Value>,
) -> Result<(u16, String, Value), BpaError> {
    use std::io::{Read, Write};
    let mut s = std::net::TcpStream::connect(addr).map_err(err)?;
    s.set_read_timeout(Some(Duration::from_secs(60)))
        .map_err(err)?;
    let b = body.map(Value::to_string).unwrap_or_default();
    let mut head = format!(
        "{method} {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n",
        b.len()
    );
    for (k, v) in headers {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    head.push_str("\r\n");
    s.write_all(head.as_bytes()).map_err(err)?;
    s.write_all(b.as_bytes()).map_err(err)?;
    let mut raw = Vec::new();
    s.read_to_end(&mut raw).map_err(err)?;
    let raw = String::from_utf8_lossy(&raw).to_string();
    let status = raw
        .split_whitespace()
        .nth(1)
        .and_then(|c| c.parse().ok())
        .unwrap_or(0);
    let (head, rest) = raw.split_once("\r\n\r\n").unwrap_or((raw.as_str(), ""));
    let lower = head.to_ascii_lowercase();
    let text = if lower.contains("transfer-encoding: chunked") {
        let mut out = String::new();
        let mut rest = rest;
        while let Some((size, tail)) = rest.split_once("\r\n") {
            let n = usize::from_str_radix(size.trim(), 16).unwrap_or(0);
            if n == 0 || tail.len() < n {
                break;
            }
            out.push_str(&tail[..n]);
            rest = tail[n..].trim_start_matches("\r\n");
        }
        out
    } else {
        rest.to_string()
    };
    let content_type = lower
        .lines()
        .find_map(|l| l.strip_prefix("content-type:"))
        .unwrap_or_default()
        .trim()
        .to_string();
    Ok((
        status,
        content_type,
        serde_json::from_str(&text).unwrap_or(Value::Null),
    ))
}

/// The Server under test and its callers.
struct Env {
    addr: String,
    /// A second Server over the same node (PostgreSQL): another actor of the same VAE.
    second: Option<String>,
    admin: String,
    /// A second administrator, who approves the change set of the policies.
    approver: String,
    clerk: String,
    guest: String,
    /// The administrator's API key with the scope `read`.
    read_key: String,
    /// The administrator's API key with the scopes `read:Line` and `read:LedgerNode`.
    class_key: String,
}

impl Env {
    /// A request of the ledger route group as a bearer.
    fn ledger(
        &self,
        token: &str,
        method: &str,
        path: &str,
        body: Option<Value>,
    ) -> Result<(u16, Value), BpaError> {
        self.ledger_with(&self.addr, token, method, path, body, None)
    }

    fn ledger_with(
        &self,
        addr: &str,
        token: &str,
        method: &str,
        path: &str,
        body: Option<Value>,
        key: Option<&str>,
    ) -> Result<(u16, Value), BpaError> {
        let auth = format!("Bearer {token}");
        let mut headers = vec![("Authorization", auth.as_str())];
        if let Some(k) = key {
            headers.push(("Idempotency-Key", k));
        }
        let (status, content_type, v) = http(
            addr,
            method,
            &format!("/api/v1/ledger/{VAE}/{path}"),
            &headers,
            body.as_ref(),
        )?;
        if status >= 400 {
            check(
                content_type.starts_with("application/problem+json"),
                format!("{method} {path}: an error is a problem ({status} {content_type})"),
            )?;
        }
        Ok((status, v))
    }

    /// A successful request of the administrator.
    fn ok(&self, method: &str, path: &str, body: Option<Value>) -> Result<Value, BpaError> {
        let (status, v) = self.ledger(&self.admin, method, path, body)?;
        check(status == 200, format!("{method} {path}: {status} {v}"))?;
        Ok(v)
    }

    /// A refused request: the status and the problem's code.
    fn problem(
        &self,
        token: &str,
        method: &str,
        path: &str,
        body: Option<Value>,
        status: u16,
        code: &str,
    ) -> Result<Value, BpaError> {
        let (st, v) = self.ledger(token, method, path, body)?;
        check(
            st == status && v["code"] == code && v["status"] == status && v["type"].is_string(),
            format!("{method} {path}: expected {status} {code}, got {st} {v}"),
        )?;
        Ok(v)
    }

    /// One UBTP message of the administrator over HTTP: the body of its result.
    fn ubtp(&self, type_: &str, body: Value) -> Result<Value, BpaError> {
        self.ubtp_as(&self.admin, type_, body)
    }

    fn ubtp_as(&self, token: &str, type_: &str, body: Value) -> Result<Value, BpaError> {
        let mut b = body;
        b["vae"] = json!(VAE);
        let msgs = json!([
            {"v": "1.0", "id": "h", "type": "handshake", "body": {"vae": VAE, "versions": ["1.0"],
                "credentials": {"kind": "bearer", "token": token}}},
            {"v": "1.0", "id": "m", "type": type_, "body": b}]);
        let (_, _, r) = http(&self.addr, "POST", "/ubtp/v1", &[], Some(&msgs))?;
        let f = &r["responses"][1];
        check(f["type"] == "result", format!("ubtp {type_}: {f}"))?;
        Ok(f["body"].clone())
    }

    fn commit(&self, changes: Value) -> Result<Value, BpaError> {
        self.ubtp(
            "mutate",
            json!({"branch": "main", "commit": {"changes": changes}}),
        )
    }
}

fn uri(class: &str, slug: &str) -> String {
    format!("ubos://{VAE}/{class}/{slug}")
}

fn money(amount: &str, currency: &str) -> Value {
    json!({"amount": amount, "currency": currency})
}

// ---- the model and the data ----

fn field(name: &str, type_: &str) -> Value {
    json!({"name": name, "type": type_, "label": name, "description": name})
}

fn class(name: &str, parent: &str, kind: &str, fields: Vec<Value>) -> Value {
    json!({"name": name, "label": name, "description": name, "namespace": "acme.suite",
        "parent": parent, "kind": kind, "schema_version": 1, "fields": fields})
}

fn classes() -> Value {
    let mut node = field("node", "reference");
    node["constraints"] = json!({"target_class": "Bucket"});
    let mut line = class(
        "Line",
        "DataObject",
        "ledger",
        vec![node, field("amount", "money")],
    );
    line["ledger"] = json!({"key": ["node"], "amounts": ["amount"], "double_entry": true});
    let slip_fields = || {
        vec![
            field("holder", "text"),
            field("reference", "text"),
            field("amount", "money"),
        ]
    };
    let mut slip = class("Slip", "DataObject", "ledger", slip_fields());
    slip["ledger"] = json!({"key": ["holder"], "amounts": ["amount"], "double_entry": false,
        "period_scope": "Span"});
    let mut feed = class("Feed", "DataObject", "ledger", slip_fields());
    feed["ledger"] = json!({"key": ["holder"], "amounts": ["amount"], "double_entry": false});
    json!([
        class(
            "Bucket",
            "LedgerNode",
            "definition",
            vec![field("category", "text")]
        ),
        line,
        class(
            "Span",
            "DataObject",
            "definition",
            vec![
                field("start", "date"),
                field("end", "date"),
                field("state", "text")
            ]
        ),
        slip,
        feed,
        class(
            "Holding",
            "DataObject",
            "definition",
            vec![field("desk", "text"), field("amount", "money")]
        ),
    ])
}

const PERIOD: u32 = 0x40;

/// The policies of `main` and the reference data the cases read.
fn seed(env: &Env) -> Result<(), BpaError> {
    let valid = json!({"from": "2020-01-01"});
    let bucket = |n: u32, slug: &str, parent: Option<&str>| {
        let mut body = json!({"name": slug});
        if let Some(p) = parent {
            body["parent"] = json!(uri("Bucket", p));
        }
        json!({"op": "create", "class": "Bucket", "object_id": id(n), "slug": slug,
            "body": body, "valid": valid})
    };
    env.commit(json!([
        {"op": "create", "class": "FxRate", "object_id": id(1), "slug": "eur-usd", "valid": valid,
            "body": {"source": "desk", "from": "EUR", "to": "USD", "rate_type": "close", "rate": "1.10"}},
        {"op": "create", "class": "BusinessCalendar", "object_id": id(2), "slug": "bank", "valid": valid,
            "body": {"name": "bank", "weekend": [6, 7], "holidays": ["2026-11-11"]}},
        bucket(10, "top", None),
        bucket(11, "a", Some("top")),
        bucket(12, "b", Some("top")),
        {"op": "create", "class": "Holding", "object_id": id(20), "slug": "h1",
            "body": {"desk": "x", "amount": money("100.00", "USD")}},
        {"op": "create", "class": "Holding", "object_id": id(21), "slug": "h2",
            "body": {"desk": "x", "amount": money("50.00", "EUR")}},
        {"op": "create", "class": "Span", "object_id": id(PERIOD), "slug": "all",
            "body": {"start": "2000-01-01", "end": "2999-01-01", "state": "open"}},
    ]))?;
    let line = |n: u32, slug: &str, amount: &str| {
        json!({"op": "append", "class": "Line", "entry_id": id(n),
            "ledger_key": {"node": uri("Bucket", slug)}, "valid_at": "2026-01-15",
            "posting_group": "g1",
            "body": {"node": uri("Bucket", slug), "amount": money(amount, "USD")}})
    };
    env.commit(json!([line(30, "a", "100.00"), line(31, "b", "-100.00")]))?;
    // the policy set: from here on anything not permitted is denied
    let policy = |n: u32, name: &str, source: &str| {
        json!({"op": "create", "class": "Policy", "object_id": id(n), "slug": name,
            "body": {"name": name, "description": name, "source": source}})
    };
    // policies are governed: they reach `main` through an approved change set
    let branch = "feature/policies";
    env.ubtp("mutate", json!({"create_branch": {"name": branch}}))?;
    env.ubtp(
        "mutate",
        json!({"branch": branch, "commit": {"changes": [
        policy(
            50,
            "admins",
            "permit(principal in UBOS::Role::\"admin\", action, resource);"
        ),
        policy(
            51,
            "clerks",
            "permit(principal in UBOS::Role::\"clerk\", action in [UBOS::Action::\"read\", UBOS::Action::\"query\"], resource);"
        ),
        ]}}),
    )?;
    let change_set = |token: &str, action: &str, extra: Value| {
        let mut cs = json!({"action": action, "id": id(52)});
        for (k, v) in extra.as_object().into_iter().flatten() {
            cs[k] = v.clone();
        }
        env.ubtp_as(token, "mutate", json!({"branch": "main", "change_set": cs}))
    };
    change_set(
        &env.admin,
        "open",
        json!({"source": branch, "title": "policies"}),
    )?;
    change_set(&env.admin, "submit", json!({}))?;
    change_set(&env.approver, "approve", json!({}))?;
    change_set(&env.admin, "merge", json!({}))?;
    Ok(())
}

// ---- cases ----

fn reference_data(env: &Env) -> Result<Value, BpaError> {
    // currencies
    let jpy = env.ok("GET", "currencies?code=JPY", None)?;
    check(jpy["minor_unit"] == 0, "the minor unit of JPY")?;
    let all = env.ok("GET", "currencies", None)?;
    check(
        all["currencies"].as_array().is_some_and(|a| a.len() > 100),
        "the currency table",
    )?;
    env.problem(
        &env.admin,
        "GET",
        "currencies?code=XYZ",
        None,
        422,
        "MODEL.INVALID_VALUE",
    )?;
    // rates and conversion
    let rate = env.ok("GET", "rates?from=EUR&to=USD", None)?;
    check(
        rate["rate"] == "1.1" && rate["object_id"] == json!(id(1)),
        format!("the stored rate: {rate}"),
    )?;
    let none = env.problem(
        &env.admin,
        "GET",
        "rates?from=EUR&to=JPY",
        None,
        422,
        "MODEL.CURRENCY_MISMATCH",
    )?;
    check(
        none["title"] == "MODEL.CURRENCY_MISMATCH" && none.get("explanation").is_some(),
        "the problem carries title and explanation",
    )?;
    let converted = env.ok(
        "POST",
        "rates/convert",
        Some(json!({"amount": money("100.00", "EUR"), "to": "USD"})),
    )?;
    check(
        converted["amount"] == money("110.00", "USD")
            && converted["rate"]["version"] == rate["version"],
        format!("the conversion names its rate: {converted}"),
    )?;
    // calendars
    let bank = uri("BusinessCalendar", "bank");
    let cal = env.ok(
        "GET",
        &format!("calendars?calendar={bank}&asof=2026-06-01"),
        None,
    )?;
    check(
        cal["calendar"]["holidays"] == json!(["2026-11-11"]) && cal["asof"] == "2026-06-01",
        format!("the calendar: {cal}"),
    )?;
    let day = |f: &str, date: &str| {
        env.ok(
            "POST",
            "calendars/business-day",
            Some(json!({"calendar": bank, "fn": f, "date": date})),
        )
    };
    check(
        day("is_business_day", "2026-11-11")?["value"] == false,
        "a holiday",
    )?;
    check(
        day("next_business_day", "2026-11-13")?["value"] == "2026-11-16",
        "the next business day",
    )?;
    env.problem(
        &env.admin,
        "GET",
        "calendars?calendar=ubos://acme/BusinessCalendar/none",
        None,
        404,
        "IAM.NOT_FOUND",
    )?;
    Ok(json!({"rate": rate["rate"], "converted": converted["amount"]}))
}

fn totals_and_rollups(env: &Env) -> Result<Value, BpaError> {
    let totals = env.ok(
        "POST",
        "totals",
        Some(json!({"class": "Line", "ledger_key": {"node": uri("Bucket", "a")}})),
    )?;
    check(
        totals["totals"]["amount"] == json!([money("100.00", "USD")]) && totals["entries"] == 1,
        format!("the totals of a key: {totals}"),
    )?;
    let rollup = env.ok(
        "POST",
        "rollup",
        Some(json!({"class": "Line", "node": uri("Bucket", "top"), "detail": true})),
    )?;
    check(
        rollup["totals"]["amount"] == json!([money("0.00", "USD")])
            && rollup["entries"] == 2
            && rollup["nodes"] == 3
            && rollup["members"].as_array().map(Vec::len) == Some(3),
        format!("the roll-up of a subtree: {rollup}"),
    )?;
    // a roll-up at an earlier commit, by the coordinates of the query string
    let early = env.ok(
        "POST",
        "rollup?asof=2026-01-01",
        Some(json!({"class": "Line", "node": uri("Bucket", "top")})),
    )?;
    check(early["entries"] == 0, "no entries before their valid time")?;
    let hierarchy = env.ok(
        "GET",
        &format!("hierarchy?node={}", uri("Bucket", "top")),
        None,
    )?;
    let nodes = hierarchy["nodes"].as_array().cloned().unwrap_or_default();
    check(
        nodes.len() == 3 && nodes[0]["leaf"] == false && nodes[1]["parent"] == uri("Bucket", "top"),
        format!("the hierarchy: {hierarchy}"),
    )?;
    let sum =
        json!({"from": "Holding", "aggregates": [{"fn": "sum", "path": "amount", "as": "total"}]});
    let plain = env.ok("POST", "aggregates", Some(sum.clone()))?;
    check(
        plain["groups"].as_array().map(Vec::len) == Some(2),
        "one total per currency",
    )?;
    let mut converting = sum;
    converting["convert"] = json!({"currency": "USD", "source": "desk"});
    let one = env.ok("POST", "aggregates", Some(converting))?;
    check(
        one["groups"] == json!([{"currency": "USD", "total": money("155.00", "USD")}])
            && one["rates"].as_array().map(Vec::len) == Some(1),
        format!("a converted total names its rates: {one}"),
    )?;
    env.problem(
        &env.admin,
        "POST",
        "aggregates",
        Some(json!({"from": "Holding"})),
        422,
        "MODEL.INVALID_VALUE",
    )?;
    env.problem(
        &env.admin,
        "POST",
        "totals",
        Some(json!({"class": "Holding", "ledger_key": {}})),
        422,
        "MODEL.INVALID_VALUE",
    )?;
    Ok(json!({"rollup": rollup["totals"], "nodes": nodes.len()}))
}

fn slip(n: u64, reference: &str, amount: &str) -> Value {
    json!({"line": n, "valid_at": "2026-03-10",
        "body": {"holder": "h-1", "reference": reference, "amount": money(amount, "USD")}})
}

fn statement(class: &str, name: &str, lines: Value) -> Value {
    json!({"class": class, "ledger_key": {"holder": "h-1"}, "source": "bank-1",
        "statement": name, "lines": lines})
}

fn ingestion(env: &Env) -> Result<Value, BpaError> {
    let own = statement(
        "Slip",
        "2026-03",
        json!([slip(1, "R-1", "100.00"), slip(2, "R-2", "50.00")]),
    );
    let first = env.ok("POST", "ingestion", Some(own.clone()))?;
    check(
        first["ingested"] == 2 && first["duplicates"] == 0,
        format!("the first delivery: {first}"),
    )?;
    // the statement delivered again: every line once
    let again = env.ok("POST", "ingestion", Some(own.clone()))?;
    check(
        again["ingested"] == 0 && again["duplicates"] == 2,
        format!("the second delivery: {again}"),
    )?;
    check(
        again["lines"][0]["entry_id"] == first["lines"][0]["entry_id"],
        "the same entries",
    )?;
    // with a key, the retry answers what the first attempt answered
    let feed = statement(
        "Feed",
        "2026-03",
        json!([slip(1, "R-1", "100.00"), slip(2, "R-3", "50.00")]),
    );
    let (st, a) = env.ledger_with(
        &env.addr,
        &env.admin,
        "POST",
        "ingestion",
        Some(feed.clone()),
        Some("feed-1"),
    )?;
    check(st == 200 && a["ingested"] == 2, format!("feed: {st} {a}"))?;
    let (st, b) = env.ledger_with(
        &env.addr,
        &env.admin,
        "POST",
        "ingestion",
        Some(feed),
        Some("feed-1"),
    )?;
    check(st == 200 && a == b, "the retry returns the first answer")?;
    let totals = env.ok(
        "POST",
        "totals",
        Some(json!({"class": "Slip", "ledger_key": {"holder": "h-1"}})),
    )?;
    check(
        totals["totals"]["amount"] == json!([money("150.00", "USD")]),
        "the ingested entries are read",
    )?;
    // a kernel error is a problem with its details: one line of a double-entry class
    // cannot balance
    let unbalanced = env.problem(
        &env.admin,
        "POST",
        "ingestion",
        Some(
            json!({"class": "Line", "ledger_key": {"node": uri("Bucket", "a")},
            "source": "bank-1", "statement": "s-9",
            "lines": [{"line": 1, "valid_at": "2026-03-10",
                "body": {"node": uri("Bucket", "a"), "amount": money("0.01", "USD")}}]}),
        ),
        422,
        "LEDG.UNBALANCED",
    )?;
    check(
        unbalanced["explanation"]["groups"][0]["differences"][0]["difference"] == "0.01",
        format!("the problem explains the difference: {unbalanced}"),
    )?;
    Ok(
        json!({"ingested": first["ingested"], "duplicates": again["duplicates"],
        "unbalanced": unbalanced["explanation"]}),
    )
}

fn matching(env: &Env) -> Result<Value, BpaError> {
    let run = |commit: bool| {
        json!({"match_set": "set-1", "commit": commit,
            "left": {"class": "Slip", "ledger_key": {"holder": "h-1"}},
            "right": {"class": "Feed"},
            "rules": [{"id": "exact", "kind": "one_to_one",
                "equal": [["reference", "reference"]], "amount": ["amount", "amount"]}]})
    };
    let dry = env.ok("POST", "matching/run", Some(run(false)))?;
    check(
        dry["matches"].as_array().map(Vec::len) == Some(1)
            && dry.get("cseq").is_none()
            && dry["breaks"]["left"].as_array().map(Vec::len) == Some(1),
        format!("a run without commit: {dry}"),
    )?;
    let (st, done) = env.ledger_with(
        &env.addr,
        &env.admin,
        "POST",
        "matching/run",
        Some(run(true)),
        Some("match-1"),
    )?;
    check(
        st == 200 && done["cseq"].is_u64(),
        format!("a committed run: {st} {done}"),
    )?;
    let (st, retry) = env.ledger_with(
        &env.addr,
        &env.admin,
        "POST",
        "matching/run",
        Some(run(true)),
        Some("match-1"),
    )?;
    check(st == 200 && retry == done, "the retry of a committed run")?;
    // without the key the run is new: nothing is left to match
    let later = env.ok("POST", "matching/run", Some(run(true)))?;
    check(
        later["matches"] == json!([]) && later.get("cseq").is_none(),
        "matched entries are no candidates",
    )?;
    let record = done["matches"][0]["entry_id"].clone();
    let undone = env.ok(
        "POST",
        "matching/undo",
        Some(json!({"match_set": "set-1", "entry_id": record, "reason": "wrong pair"})),
    )?;
    check(
        undone["unmatches"] == record && undone["cseq"].is_u64(),
        format!("an unmatch: {undone}"),
    )?;
    env.problem(
        &env.admin,
        "POST",
        "matching/undo",
        Some(json!({"match_set": "set-1", "entry_id": record})),
        422,
        "MODEL.CONSTRAINT_VIOLATED",
    )?;
    let again = env.ok("POST", "matching/run", Some(run(false)))?;
    check(
        again["matches"].as_array().map(Vec::len) == Some(1),
        "the entries are candidates again",
    )?;
    Ok(json!({"record": record, "cseq": done["cseq"]}))
}

fn set_state(env: &Env, state: &str) -> Result<(), BpaError> {
    let cur = env.ubtp("query", json!({"read": uri("Span", "all")}))?;
    env.commit(json!([{"op": "update", "object_id": id(PERIOD),
        "base": cur["items"][0]["version_hash"], "body": {"state": state}}]))?;
    Ok(())
}

fn periods(env: &Env) -> Result<Value, BpaError> {
    let close = json!({"period": id(PERIOD), "artefact_id": id(0x41), "message": "month end"});
    // not in closing: a kernel error
    env.problem(
        &env.admin,
        "POST",
        "periods/close",
        Some(close.clone()),
        422,
        "MODEL.CONSTRAINT_VIOLATED",
    )?;
    set_state(env, "closing")?;
    let post = |key: Option<&str>, body: Value| {
        env.ledger_with(
            &env.addr,
            &env.admin,
            "POST",
            "periods/close",
            Some(body),
            key,
        )
    };
    let (st, closed) = post(Some("close-1"), close.clone())?;
    check(
        st == 200
            && closed["tag"] == "close-all-1"
            && closed["sequence"] == 1
            && closed["artefact_id"] == json!(id(0x41))
            && closed["balances"][0]["amounts"]["amount"] == json!([money("150.00", "USD")]),
        format!("the close: {st} {closed}"),
    )?;
    // the retry of the mutation: the first answer, no second close
    let (st, retry) = post(Some("close-1"), close.clone())?;
    check(
        st == 200 && retry == closed,
        format!("the retry: {st} {retry}"),
    )?;
    // the key with another request
    let mut other = close.clone();
    other["artefact_id"] = json!(id(0x42));
    let (st, mismatch) = post(Some("close-1"), other)?;
    check(
        st == 422 && mismatch["code"] == "TXN.IDEMPOTENCY_MISMATCH",
        format!("another request under the key: {st} {mismatch}"),
    )?;
    // without the key the request is new, and the period is closed
    let (st, twice) = post(None, close.clone())?;
    check(
        st == 422 && twice["code"] == "MODEL.CONSTRAINT_VIOLATED",
        "a second close is refused",
    )?;
    // another actor of the VAE (a node after a restart): the kernel's record answers
    let mut replayed = Value::Null;
    if let Some(second) = &env.second {
        let (st, r) = env.ledger_with(
            second,
            &env.admin,
            "POST",
            "periods/close",
            Some(close.clone()),
            Some("close-1"),
        )?;
        check(
            st == 200 && r["replayed"] == true && r["cseq"] == closed["cseq"],
            format!("the retry on another actor: {st} {r}"),
        )?;
        replayed = r;
    }
    // the mutation is recorded like other commits: a process of the principal over the API
    let info = env.ubtp(
        "query",
        json!({"commit_info": {"commit": closed["commit_id"]}}),
    )?;
    let pid = info["items"][0]["process_id"].clone();
    let process = env.ubtp("query", json!({"process": {"process_id": pid}}))?;
    let me = http(
        &env.addr,
        "GET",
        "/api/v1/identity/me",
        &[("Authorization", &format!("Bearer {}", env.admin))],
        None,
    )?
    .2;
    let initiator = process["items"][0]["initiator"].clone();
    check(
        initiator.is_string() && (initiator == me["did"] || initiator == me["principal"]["did"]),
        format!("the process names the principal: {process} / {me}"),
    )?;
    // a closed period takes no posting: a kernel error as a problem
    let late = env.problem(
        &env.admin,
        "POST",
        "ingestion",
        Some(statement(
            "Slip",
            "2026-04",
            json!([slip(1, "R-9", "1.00")]),
        )),
        409,
        "LEDG.PERIOD_CLOSED",
    )?;
    env.problem(
        &env.admin,
        "POST",
        "periods/reopen",
        Some(json!({"period": id(PERIOD)})),
        422,
        "MODEL.DECLARATION_INCOMPLETE",
    )?;
    let reopened = env.ok(
        "POST",
        "periods/reopen",
        Some(json!({"period": id(PERIOD), "reason": "late slip"})),
    )?;
    check(
        reopened["state"] == "open"
            && reopened["reason"] == "late slip"
            && reopened["superseded"]["tag"] == "close-all-1",
        format!("the reopening: {reopened}"),
    )?;
    let after = env.ok(
        "POST",
        "ingestion",
        Some(statement(
            "Slip",
            "2026-04",
            json!([slip(1, "R-9", "1.00")]),
        )),
    )?;
    check(after["ingested"] == 1, "posting after the reopening")?;
    // the artefact identifier is generated when the request names none
    set_state(env, "closing")?;
    let second = env.ok("POST", "periods/close", Some(json!({"period": id(PERIOD)})))?;
    check(
        second["sequence"] == 2 && second["artefact_id"].is_string(),
        format!("the second close: {second}"),
    )?;
    env.ok(
        "POST",
        "periods/reopen",
        Some(json!({"period": id(PERIOD), "reason": "suite"})),
    )?;
    Ok(
        json!({"tag": closed["tag"], "process": pid, "initiator": initiator,
        "replayed": replayed, "closed_problem": late["code"]}),
    )
}

fn restatement(env: &Env) -> Result<Value, BpaError> {
    let head = env.ubtp("query", json!({"commit_info": {}}))?;
    let cseq = head["items"][0]["cseq"].clone();
    let name = format!("correction/suite-{}", hex(&crypto::random_bytes::<4>()?));
    let (st, r) = env.ledger_with(
        &env.addr,
        &env.admin,
        "POST",
        "restatements",
        Some(json!({"time": cseq, "name": name})),
        Some("restate-1"),
    )?;
    check(
        st == 200 && r["branch"] == json!(name) && r["mode"] == "as_effective",
        format!("the restatement: {st} {r}"),
    )?;
    let (st, again) = env.ledger_with(
        &env.addr,
        &env.admin,
        "POST",
        "restatements",
        Some(json!({"time": cseq, "name": name})),
        Some("restate-1"),
    )?;
    check(st == 200 && again == r, "the retry of a restatement")?;
    env.problem(
        &env.admin,
        "POST",
        "restatements",
        Some(json!({"time": cseq, "name": "feature/x"})),
        422,
        "MODEL.INVALID_VALUE",
    )?;
    // the correction branch exists and is read by the coordinates of a request
    let on_branch = env.ok("GET", &format!("hierarchy?branch={name}"), None)?;
    check(
        on_branch["nodes"].as_array().map(Vec::len) == Some(3),
        "the correction branch is read",
    )?;
    // the restatement is in the tenant's security log
    let log = http(
        &env.addr,
        "GET",
        "/api/v1/identity/security-log?limit=1000",
        &[("Authorization", &format!("Bearer {}", env.admin))],
        None,
    )?
    .2;
    let logged = log["entries"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|e| e["kind"] == "ledger.restate" && e["record"]["name"] == json!(name))
        .count();
    check(logged == 1, format!("one security log entry, got {logged}"))?;
    Ok(json!({"branch": name, "processes": r["processes"]}))
}

fn authorization(env: &Env) -> Result<Value, BpaError> {
    let totals = json!({"class": "Line", "ledger_key": {"node": uri("Bucket", "a")}});
    let close = json!({"period": id(PERIOD)});
    // no credential
    let (st, content_type, v) = http(
        &env.addr,
        "GET",
        &format!("/api/v1/ledger/{VAE}/rates?from=EUR&to=USD"),
        &[],
        None,
    )?;
    check(
        st == 403 && v["code"] == "IAM.DENIED" && content_type.starts_with("application/problem"),
        format!("no credential: {st} {v}"),
    )?;
    let (st, _, v) = http(
        &env.addr,
        "POST",
        &format!("/api/v1/ledger/{VAE}/periods/close"),
        &[("Authorization", "Bearer acme.forged.token")],
        Some(&close),
    )?;
    check(st == 403 || st == 404, format!("a forged token: {st} {v}"))?;
    // the clerk reads and may not mutate
    let (st, v) = env.ledger(&env.clerk, "POST", "totals", Some(totals.clone()))?;
    check(
        st == 200 && v["entries"] == 1,
        format!("the clerk reads: {st} {v}"),
    )?;
    let (st, v) = env.ledger(&env.clerk, "GET", "rates?from=EUR&to=USD", None)?;
    check(st == 200, format!("the clerk reads rates: {st} {v}"))?;
    let denied = env.problem(
        &env.clerk,
        "POST",
        "periods/close",
        Some(close.clone()),
        403,
        "IAM.DENIED",
    )?;
    for (path, body) in [
        (
            "periods/reopen",
            json!({"period": id(PERIOD), "reason": "x"}),
        ),
        (
            "matching/undo",
            json!({"match_set": "set-1", "entry_id": id(1)}),
        ),
        (
            "ingestion",
            statement("Slip", "s-x", json!([slip(1, "R-x", "1.00")])),
        ),
        (
            "matching/run",
            json!({"match_set": "set-2", "commit": true, "left": {"class": "Slip"},
                "right": {"class": "Feed"}, "rules": []}),
        ),
        ("restatements", json!({"time": 1, "name": "correction/x"})),
    ] {
        env.problem(&env.clerk, "POST", path, Some(body), 403, "IAM.DENIED")?;
    }
    // a run without commit is a read
    let (st, v) = env.ledger(
        &env.clerk,
        "POST",
        "matching/run",
        Some(
            json!({"match_set": "set-1", "left": {"class": "Slip"}, "right": {"class": "Feed"},
            "rules": [{"id": "exact", "kind": "one_to_one",
                "equal": [["reference", "reference"]], "amount": ["amount", "amount"]}]}),
        ),
    )?;
    check(
        st == 200,
        format!("the clerk runs without commit: {st} {v}"),
    )?;
    // a principal no policy permits: not visible, and no mutation
    env.problem(
        &env.guest,
        "GET",
        "rates?from=EUR&to=USD",
        None,
        404,
        "IAM.NOT_FOUND",
    )?;
    env.problem(
        &env.guest,
        "POST",
        "totals",
        Some(totals.clone()),
        404,
        "IAM.NOT_FOUND",
    )?;
    env.problem(&env.guest, "GET", "hierarchy", None, 404, "IAM.NOT_FOUND")?;
    env.problem(
        &env.guest,
        "POST",
        "periods/close",
        Some(close.clone()),
        404,
        "IAM.NOT_FOUND",
    )?;
    let (st, v) = env.ledger(
        &env.guest,
        "POST",
        "aggregates",
        Some(json!({"from": "Holding", "aggregates": [{"fn": "count", "as": "n"}]})),
    )?;
    let rows = v["groups"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|g| g["n"].as_u64())
        .sum::<u64>();
    check(
        st == 200 && rows == 0,
        format!("the guest's query sees no rows: {st} {v}"),
    )?;
    let (st, v) = env.ledger(
        &env.clerk,
        "POST",
        "aggregates",
        Some(json!({"from": "Holding", "aggregates": [{"fn": "count", "as": "n"}]})),
    )?;
    check(
        st == 200 && v["groups"][0]["n"] == 2,
        format!("the clerk's query sees the rows: {st} {v}"),
    )?;
    // an API key with the scope `read`: reads, no mutation though its principal could
    let (st, v) = env.ledger(&env.read_key, "POST", "totals", Some(totals.clone()))?;
    check(st == 200, format!("a read key reads: {st} {v}"))?;
    let scoped = env.problem(
        &env.read_key,
        "POST",
        "periods/close",
        Some(close.clone()),
        403,
        "IAM.DENIED",
    )?;
    check(
        scoped["explanation"]["reason"] == "scope_read_only",
        format!("the scope refuses the mutation: {scoped}"),
    )?;
    // an API key scoped to classes: its classes only
    let (st, v) = env.ledger(&env.class_key, "POST", "totals", Some(totals))?;
    check(st == 200, format!("a class key reads its class: {st} {v}"))?;
    let (st, v) = env.ledger(&env.class_key, "GET", "hierarchy", None)?;
    check(st == 200, format!("a class key reads the nodes: {st} {v}"))?;
    env.problem(
        &env.class_key,
        "GET",
        "rates?from=EUR&to=USD",
        None,
        404,
        "IAM.NOT_FOUND",
    )?;
    env.problem(
        &env.class_key,
        "POST",
        "totals",
        Some(json!({"class": "Slip", "ledger_key": {"holder": "h-1"}})),
        404,
        "IAM.NOT_FOUND",
    )?;
    // the execution context never comes from the request
    for member in ["principal", "role", "process", "signer"] {
        let mut body = close.clone();
        body[member] = json!("did:ubos:acme:01900000-0000-7000-8000-000000000009");
        let p = env.problem(
            &env.clerk,
            "POST",
            "periods/close",
            Some(body),
            400,
            "LOGIC.PARAMETER_FORBIDDEN",
        )?;
        check(p["explanation"]["parameter"] == member, "the parameter")?;
    }
    // unknown routes and methods
    env.problem(&env.admin, "GET", "nothing", None, 404, "IAM.NOT_FOUND")?;
    env.problem(
        &env.admin,
        "GET",
        "periods/close",
        None,
        404,
        "IAM.NOT_FOUND",
    )?;
    let (st, _, _) = http(
        &env.addr,
        "GET",
        "/api/v1/ledger/other/currencies",
        &[("Authorization", &format!("Bearer {}", env.admin))],
        None,
    )?;
    // (the single VAE of the memory preset answers under every authority)
    check(
        env.second.is_none() || st == 403 || st == 404,
        format!("another VAE: {st}"),
    )?;
    // the kernel's denials reach the tenant's security log (mirrored once a second)
    let mut logged = 0;
    for _ in 0..50 {
        let log = http(
            &env.addr,
            "GET",
            "/api/v1/identity/security-log?limit=10000",
            &[("Authorization", &format!("Bearer {}", env.admin))],
            None,
        )?
        .2;
        logged = log["entries"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|e| e["kind"] == "dvm.security" && e["record"]["kind"] == "authz.deny")
            .count();
        if logged > 0 {
            break;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    check(logged > 0, "the denials are in the security log")?;
    Ok(json!({"denied": denied["explanation"], "denials_logged": logged}))
}

// ---- runner ----

type Case = fn(&Env) -> Result<Value, BpaError>;

const CASES: &[(&str, &str, Case)] = &[
    (
        "reference_data",
        "currencies, fx_rate, convert, calendar, business_day",
        reference_data,
    ),
    (
        "totals_and_rollups",
        "ledger_totals, ledger_rollup, ledger_hierarchy, query",
        totals_and_rollups,
    ),
    ("ingestion", "ingest", ingestion),
    ("matching", "match, unmatch", matching),
    ("periods", "close_period, reopen_period", periods),
    ("restatement", "restate", restatement),
    ("authorization", "all", authorization),
];

/// The principals and API keys of the suite on a Server's identity.
fn callers(id: &Identity) -> Result<(String, String, Vec<String>), BpaError> {
    let admin = id.bootstrap_admin("root", PW)?.unwrap_or_default();
    let mut others = Vec::new();
    for (user, role) in [
        ("second", Some("admin")),
        ("clerk", Some("clerk")),
        ("guest", None),
    ] {
        let p = id.create_principal("human", user, role, None)?;
        let did = p["did"].as_str().unwrap_or_default().to_string();
        id.set_password(user, &did, PW)?;
        others.push(did);
    }
    let key = |name: &str, scopes: &[&str]| -> Result<String, BpaError> {
        let k = id.issue_api_key(
            &admin,
            name,
            scopes.iter().map(|s| s.to_string()).collect(),
            Vec::new(),
            None,
        )?;
        Ok(k["key"].as_str().unwrap_or_default().to_string())
    };
    Ok((
        key("read", &["read"])?,
        key("classes", &["read:Line", "read:LedgerNode"])?,
        others,
    ))
}

fn listen(rt: &tokio::runtime::Runtime, server: Arc<Server>) -> Result<String, BpaError> {
    let listener = rt
        .block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))
        .map_err(err)?;
    let addr = listener.local_addr().map_err(err)?.to_string();
    rt.spawn(server.serve_with(listener));
    Ok(addr)
}

fn run(database: Option<&str>) -> Result<Vec<Value>, BpaError> {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(err)?;
    let genesis = classes();
    let (addr, second, read_key, class_key) = match database {
        None => {
            let handle = VaeHandle::spawn(move || memory_vae(Some(&genesis)))?;
            let identity = Arc::new(Identity::memory(VAE, VAE)?);
            let (read_key, class_key, _) = callers(&identity)?;
            let server = Server::single(handle, identity, Preset::Server, VAE, VAE);
            (listen(&rt, server)?, None, read_key, class_key)
        }
        Some(url) => {
            let node = Arc::new(ubos_node::Node::connect(url)?);
            let tenant = format!("ledg{}", hex(&crypto::random_bytes::<4>()?));
            node.provision(&tenant, VAE, None)?;
            let t = node
                .tenant(&tenant)?
                .ok_or_else(|| err("the tenant was provisioned"))?;
            node.open_vae(&t, VAE)?
                .call("load_genesis", &json!({"classes": genesis}))?;
            let server = Server::new(
                Box::new(NodeVaes(node.clone())),
                Preset::Server,
                &tenant,
                VAE,
            );
            let (read_key, class_key, _) = callers(&*server.identity(&tenant)?)?;
            let other = Server::new(Box::new(NodeVaes(node)), Preset::Server, &tenant, VAE);
            (
                listen(&rt, server)?,
                Some(listen(&rt, other)?),
                read_key,
                class_key,
            )
        }
    };
    let sign_in = |user: &str| -> Result<String, BpaError> {
        let (st, _, v) = http(
            &addr,
            "POST",
            "/api/v1/identity/sign-in",
            &[],
            Some(&json!({"username": user, "password": PW})),
        )?;
        check(st == 200, format!("sign-in {user}: {st} {v}"))?;
        Ok(v["token"].as_str().unwrap_or_default().to_string())
    };
    let env = Env {
        admin: sign_in("root")?,
        approver: sign_in("second")?,
        clerk: sign_in("clerk")?,
        guest: sign_in("guest")?,
        addr: addr.clone(),
        second,
        read_key,
        class_key,
    };
    seed(&env)?;
    let mut results = Vec::new();
    for (name, operations, f) in CASES {
        let t = Instant::now();
        let r = f(&env);
        let ms = t.elapsed().as_millis();
        results.push(match r {
            Ok(v) => json!({"case": name, "operations": operations, "result": "pass", "ms": ms,
                "evidence": v}),
            Err(e) => json!({"case": name, "operations": operations, "result": "fail", "ms": ms,
                "detail": e.to_string()}),
        });
    }
    Ok(results)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |k: &str| {
        args.iter()
            .position(|a| a == k)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let db = arg("--database");
    let start = Instant::now();
    let results = match run(db.as_deref()) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    };
    let passed = results.iter().filter(|r| r["result"] == "pass").count();
    for r in &results {
        println!(
            "{:4} {} ({} ms){}",
            if r["result"] == "pass" { "ok" } else { "FAIL" },
            r["case"].as_str().unwrap_or("?"),
            r["ms"],
            r["detail"]
                .as_str()
                .map(|d| format!(" — {d}"))
                .unwrap_or_default()
        );
    }
    let mut report = json!({
        "suite": "ledger routes", "step": "PH-2 3f", "decision": "DEC-098",
        "implementation": {"crate": "ubos-node", "version": env!("CARGO_PKG_VERSION")},
        "environment": {"backend": if db.is_some() { "postgresql" } else { "memory" },
            "os": std::env::consts::OS, "arch": std::env::consts::ARCH},
        "routes": ubos_node::ledger::ROUTES.iter()
            .map(|r| json!({"method": r.method, "path": r.path, "op": r.op}))
            .collect::<Vec<_>>(),
        "cases": results.len(), "passed": passed, "results": results,
        "seconds": (start.elapsed().as_secs_f64() * 10.0).round() / 10.0,
    });
    let seed: [u8; 32] = crypto::random_bytes::<32>().unwrap_or([7u8; 32]);
    let body = canonical(&report).unwrap_or_default();
    let sig = crypto::ed25519_sign(&seed, body.as_bytes());
    report["signature"] =
        json!({"alg": "ed25519", "key": hex(&crypto::ed25519_public(&seed)), "sig": hex(&sig)});
    if let Some(p) = arg("--report") {
        if let Some(d) = std::path::Path::new(&p).parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let _ = std::fs::write(
            &p,
            serde_json::to_string_pretty(&report).unwrap_or_default() + "\n",
        );
    }
    println!(
        "ledger routes: {passed} of {} cases passed ({} s)",
        report["cases"], report["seconds"]
    );
    if passed != report["cases"].as_u64().unwrap_or(0) as usize {
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use ubos_node::ledger::{Kind, ROUTES, find, input_of, mutates};

    /// Every case passes in memory, and on the PostgreSQL named by `UBOS_TEST_DATABASE`
    /// when it is set.
    #[test]
    fn ledger_suite_passes() {
        let mut dbs = vec![None];
        if let Ok(url) = std::env::var("UBOS_TEST_DATABASE") {
            dbs.push(Some(url));
        }
        for db in dbs {
            let r = super::run(db.as_deref()).expect("suite runs");
            let failed: Vec<String> = r
                .iter()
                .filter(|x| x["result"] != "pass")
                .map(|x| x.to_string())
                .collect();
            assert!(failed.is_empty(), "{db:?}: {failed:?}");
        }
    }

    /// Every route is covered by a case, and the route table is consistent.
    #[test]
    fn every_operation_has_a_case() {
        let covered: String = super::CASES.iter().map(|c| format!("{}, ", c.1)).collect();
        for r in ROUTES {
            assert!(covered.contains(r.op), "{} has no case", r.op);
            assert_eq!(find(r.method, r.path).map(|x| x.op), Some(r.op));
        }
        let run = find("POST", "matching/run").expect("route");
        assert_eq!(run.kind, Kind::MutationOnCommit);
        let q = std::collections::HashMap::new();
        let dry = input_of(run, &q, br#"{"match_set": "s"}"#).expect("input");
        assert!(!mutates(run, &dry));
        let wet = input_of(run, &q, br#"{"match_set": "s", "commit": true}"#).expect("input");
        assert!(mutates(run, &wet));
    }
}

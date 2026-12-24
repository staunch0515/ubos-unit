//! Buk archives, version ranges and the resolver (STD-PKG-001…004, -010…012 of BPA
//! 1.0-rc11; DSN-FRG-301…303; FR-PKG-011…023; PH-2 step 7c, DEC-107, DEC-108).
//!
//! The pure part of the package area: nothing here reads a VAE.
//!
//! - the manifest in canonical form ([`check_manifest`], `DAT-PkgManifest`);
//! - the archive `ubos.buk.v1`: [`pack`], [`sign`], [`check_archive`], [`check_signature`]
//!   and [`inspect`]; the root is the content identifier of `{"buk": {format, manifest,
//!   items}}` under `ubos.chunk.v1`, and the publisher signs it with the role `signer`;
//! - versions of Semantic Versioning 2.0.0 and ranges ([`select`], [`satisfies`],
//!   [`abi_compatible`]);
//! - the deterministic resolution with its lock, or every conflict ([`resolve`]);
//! - the object identifier of an installation record ([`record_id`]) and the category
//!   of an item in a plan ([`category`]).
//!
//! The lifecycle of a Buk in a VAE is [`crate::packages`].

use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;
use ubos_types::{BpaError, content_id, names};

/// The format identifier of an archive (STD-PKG-002).
pub const FORMAT: &str = "ubos.buk.v1";
/// The version of the verifier (STD-PKG-050).
pub const VERIFIER: &str = "1.0.0";
/// The ABI of the implementation (STD-ISA-001).
pub const ABI: &str = "1.0";
/// The kinds of content items (STD-PKG-003).
pub const KINDS: &[&str] = &[
    "class",
    "object",
    "seed",
    "migration",
    "scenario",
    // 1.0-rc12 (DEC-117; finding FG-4 and the open point of 1.0-rc11)
    "value_type",
    "opening_entry",
];
/// The members of a manifest (STD-PKG-001).
const MANIFEST: &[&str] = &[
    "name",
    "publisher",
    "version",
    "abi",
    "namespaces",
    "dependencies",
    "capabilities",
    "configuration",
    "licence",
    "description",
    "genesis",
];
/// The branch kinds a seed may name (STD-VER-011).
const BRANCH_KINDS: &[&str] = &[
    "main",
    "release",
    "draft",
    "feature",
    "agent",
    "overlay",
    "loader",
    "evolution",
    "correction",
    "sandbox",
    "device",
];
const SHEET_CLASSES: &[&str] = &[
    "GovernanceSheet",
    "PropertyDecl",
    "DecisionTable",
    "RuleAttachment",
    "RuleTest",
];

fn re(cell: &'static OnceLock<regex::Regex>, pattern: &str) -> &'static regex::Regex {
    cell.get_or_init(|| regex::Regex::new(pattern).expect("grammar"))
}

fn name_re() -> &'static regex::Regex {
    static R: OnceLock<regex::Regex> = OnceLock::new();
    re(&R, r"\A[a-z][a-z0-9-]{0,62}(\.[a-z][a-z0-9-]{0,62}){0,7}\z")
}

fn path_re() -> &'static regex::Regex {
    static R: OnceLock<regex::Regex> = OnceLock::new();
    re(
        &R,
        r"\A[a-z0-9][A-Za-z0-9._-]{0,63}(/[A-Za-z0-9][A-Za-z0-9._-]{0,63}){0,7}\z",
    )
}

fn semver_re() -> &'static regex::Regex {
    static R: OnceLock<regex::Regex> = OnceLock::new();
    re(
        &R,
        r"\A(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(?:-((?:0|[1-9][0-9]*|[0-9]*[A-Za-z-][0-9A-Za-z-]*)(?:\.(?:0|[1-9][0-9]*|[0-9]*[A-Za-z-][0-9A-Za-z-]*))*))?(?:\+([0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*))?\z",
    )
}

fn partial_re() -> &'static regex::Regex {
    static R: OnceLock<regex::Regex> = OnceLock::new();
    re(
        &R,
        r"\A(0|[1-9][0-9]*)(?:\.(0|[1-9][0-9]*))?(?:\.(0|[1-9][0-9]*))?(?:-([0-9A-Za-z.-]+))?(?:\+[0-9A-Za-z.-]+)?\z",
    )
}

fn s<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

fn invalid(m: impl Into<String>) -> BpaError {
    BpaError::new("MODEL.INVALID_VALUE", m)
}

fn bad(code: &'static str, details: Value) -> BpaError {
    BpaError::with_details(code, details)
}

// ---- versions and ranges (STD-PKG-010) ----

/// An identifier of a pre-release: numeric identifiers precede the others.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Pre {
    /// A numeric identifier.
    Num(u64),
    /// An alphanumeric identifier.
    Text(String),
}

/// A version: `MAJOR.MINOR.PATCH` and the identifiers of its pre-release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    /// `MAJOR`, `MINOR`, `PATCH`.
    pub core: (u64, u64, u64),
    /// The pre-release identifiers; empty for a release.
    pub pre: Vec<Pre>,
}

impl Version {
    /// Precedence: a version without a pre-release follows its pre-releases.
    fn key(&self) -> ((u64, u64, u64), u8, &[Pre]) {
        (self.core, u8::from(self.pre.is_empty()), &self.pre)
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.key().cmp(&other.key())
    }
}

fn number(t: &str) -> Result<u64, BpaError> {
    t.parse()
        .map_err(|_| invalid("a version number is out of range"))
}

fn pre_of(text: &str) -> Result<Vec<Pre>, BpaError> {
    text.split('.')
        .map(|p| {
            if p.bytes().all(|b| b.is_ascii_digit()) {
                number(p).map(Pre::Num)
            } else {
                Ok(Pre::Text(p.to_string()))
            }
        })
        .collect()
}

/// A version of Semantic Versioning 2.0.0; build metadata takes no part in precedence.
pub fn parse_version(text: &str) -> Result<Version, BpaError> {
    let m = semver_re()
        .captures(text)
        .ok_or_else(|| invalid("a version is MAJOR.MINOR.PATCH of Semantic Versioning 2.0.0"))?;
    let n = |i: usize| number(m.get(i).map(|x| x.as_str()).unwrap_or_default());
    Ok(Version {
        core: (n(1)?, n(2)?, n(3)?),
        pre: match m.get(4) {
            Some(p) => pre_of(p.as_str())?,
            None => Vec::new(),
        },
    })
}

fn version_of(v: &Value) -> Result<Version, BpaError> {
    parse_version(
        v.as_str().ok_or_else(|| {
            invalid("a version is MAJOR.MINOR.PATCH of Semantic Versioning 2.0.0")
        })?,
    )
}

/// A comparator of a range: the operator, the version and whether it names a pre-release.
#[derive(Debug, Clone)]
pub struct Comparator {
    op: &'static str,
    version: Version,
    named: bool,
}

/// `([major, minor, patch], parts given, pre-release)` of a version in a range.
fn partial(text: &str) -> Result<([u64; 3], usize, Vec<Pre>), BpaError> {
    let not = || invalid(format!("not a version in a range: {text}"));
    let m = partial_re().captures(text).ok_or_else(not)?;
    if m.get(4).is_some() && m.get(3).is_none() {
        return Err(not());
    }
    let mut parts = [0u64; 3];
    let mut n = 0;
    for (i, p) in parts.iter_mut().enumerate() {
        if let Some(x) = m.get(i + 1) {
            *p = number(x.as_str())?;
            n += 1;
        }
    }
    let pre = match m.get(4) {
        Some(p) => parse_version(&format!("0.0.0-{}", p.as_str()))?.pre,
        None => Vec::new(),
    };
    Ok((parts, n, pre))
}

/// A range: comparators separated by spaces that all hold.
pub fn parse_range(text: &str) -> Result<Vec<Comparator>, BpaError> {
    if text.trim().is_empty() {
        return Err(invalid("a range is text"));
    }
    let release = |core: (u64, u64, u64)| Version {
        core,
        pre: Vec::new(),
    };
    let mut out = Vec::new();
    for tok in text.split_whitespace() {
        if tok == "*" {
            out.push(Comparator {
                op: ">=",
                version: release((0, 0, 0)),
                named: false,
            });
            continue;
        }
        let (op, rest) = ["^", "~", ">=", "<=", ">", "<", "="]
            .iter()
            .find_map(|o| tok.strip_prefix(o).map(|r| (*o, r)))
            .unwrap_or(("=", tok));
        if rest.is_empty() {
            return Err(invalid(format!("not a version in a range: {tok}")));
        }
        let (v, n, pre) = partial(rest)?;
        let named = !pre.is_empty();
        let lo = Version {
            core: (v[0], v[1], v[2]),
            pre,
        };
        match op {
            "^" | "~" => {
                let hi = if op == "~" {
                    if n == 1 {
                        (v[0] + 1, 0, 0)
                    } else {
                        (v[0], v[1] + 1, 0)
                    }
                } else if v[0] > 0 || n == 1 {
                    (v[0] + 1, 0, 0)
                } else if v[1] > 0 || n == 2 {
                    (0, v[1] + 1, 0)
                } else {
                    (0, 0, v[2] + 1)
                };
                out.push(Comparator {
                    op: ">=",
                    version: lo,
                    named,
                });
                out.push(Comparator {
                    op: "<",
                    version: release(hi),
                    named: false,
                });
            }
            _ => {
                if n != 3 {
                    return Err(invalid(format!("a comparator names a full version: {tok}")));
                }
                out.push(Comparator {
                    op,
                    version: lo,
                    named,
                });
            }
        }
    }
    Ok(out)
}

fn range_of(v: Option<&Value>) -> Result<Vec<Comparator>, BpaError> {
    parse_range(
        v.and_then(Value::as_str)
            .ok_or_else(|| invalid("a range is text"))?,
    )
}

/// Whether a version satisfies the comparators of a range. A pre-release satisfies a
/// range only when a comparator names a pre-release of the same `MAJOR.MINOR.PATCH`; the
/// upper bound of a caret or tilde range excludes the pre-releases of the bound.
pub fn admits(v: &Version, comps: &[Comparator]) -> bool {
    if !v.pre.is_empty() && !comps.iter().any(|c| c.named && c.version.core == v.core) {
        return false;
    }
    comps.iter().all(|c| {
        let ord = v.cmp(&c.version);
        match c.op {
            ">=" => ord.is_ge(),
            ">" => ord.is_gt(),
            "<=" => ord.is_le(),
            "=" => ord.is_eq(),
            // a bound without a pre-release excludes its own pre-releases
            _ if c.version.pre.is_empty() => v.core < c.version.core,
            _ => ord.is_lt(),
        }
    })
}

/// Whether the version text satisfies the range text.
pub fn satisfies(version: &str, range: &str) -> Result<bool, BpaError> {
    Ok(admits(&parse_version(version)?, &parse_range(range)?))
}

/// The versions in descending precedence; versions of equal precedence keep their order.
fn descending(versions: &mut [String]) {
    versions.sort_by(|a, b| {
        let (x, y) = (parse_version(a).ok(), parse_version(b).ok());
        y.cmp(&x)
    });
}

/// `buk_range {range, versions}`: the versions of the list the range admits, in descending
/// precedence, and the one selected (the highest).
pub fn select(i: &Value) -> Result<Value, BpaError> {
    let comps = range_of(i.get("range"))?;
    let versions = i
        .get("versions")
        .and_then(Value::as_array)
        .ok_or_else(|| invalid("versions is a list"))?;
    let mut ok = Vec::new();
    for v in versions {
        if admits(&version_of(v)?, &comps) {
            ok.push(v.as_str().unwrap_or_default().to_string());
        }
    }
    descending(&mut ok);
    Ok(json!({"selected": ok.first(), "matching": ok}))
}

/// Whether the ABI range of a manifest contains the ABI `MAJOR.MINOR`.
pub fn abi_compatible(range: &str, abi: &str) -> Result<bool, BpaError> {
    let comps = parse_range(range)?;
    let parts: Vec<&str> = abi.split('.').collect();
    let digits = |p: &&str| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit());
    if parts.len() != 2 || !parts.iter().all(digits) {
        return Err(invalid("an ABI is MAJOR.MINOR"));
    }
    let v = Version {
        core: (number(parts[0])?, number(parts[1])?, 0),
        pre: Vec::new(),
    };
    Ok(admits(&v, &comps))
}

// ---- the manifest (STD-PKG-001) ----

fn falsy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => true,
        Some(Value::String(t)) => t.is_empty(),
        Some(Value::Array(a)) => a.is_empty(),
        Some(Value::Object(o)) => o.is_empty(),
        Some(Value::Bool(b)) => !b,
        Some(Value::Number(n)) => n.as_f64() == Some(0.0),
    }
}

/// The canonical form of a manifest (`DAT-PkgManifest`): lists sorted and without
/// duplicates, absent members left out. A missing, malformed or undefined member is
/// refused with `PKG.MANIFEST_INVALID`, the details naming the `member`.
pub fn check_manifest(m: &Value) -> Result<Value, BpaError> {
    let fail = |reason: &str, member: Option<&str>| {
        let mut d = json!({"reason": reason});
        if let Some(k) = member {
            d["member"] = json!(k);
        }
        bad("PKG.MANIFEST_INVALID", d)
    };
    let Some(map) = m.as_object() else {
        return Err(fail("a manifest is a map", None));
    };
    if let Some(k) = map.keys().find(|k| !MANIFEST.contains(&k.as_str())) {
        return Err(fail("unknown member", Some(k)));
    }
    for k in [
        "name",
        "publisher",
        "version",
        "abi",
        "namespaces",
        "licence",
        "description",
    ] {
        let empty = match map.get(k) {
            None | Some(Value::Null) => true,
            Some(Value::String(t)) => t.is_empty(),
            Some(Value::Array(a)) => a.is_empty(),
            _ => false,
        };
        if empty {
            return Err(fail(&format!("a manifest states its {k}"), Some(k)));
        }
    }
    let name = s(m, "name").filter(|n| name_re().is_match(n));
    let Some(name) = name else {
        return Err(fail(
            "the name is lowercase labels joined by dots",
            Some("name"),
        ));
    };
    if !s(m, "publisher").is_some_and(|p| p.starts_with("did:")) {
        return Err(fail("the publisher is a DID", Some("publisher")));
    }
    if version_of(&m["version"]).is_err() || range_of(m.get("abi")).is_err() {
        return Err(fail(
            "the version is a semantic version and abi a range",
            Some("version"),
        ));
    }
    let mut ns: Vec<String> = Vec::new();
    let listed = m["namespaces"].as_array().is_some_and(|l| {
        l.iter().all(|n| {
            let ok = n
                .as_str()
                .is_some_and(|t| names::matches("namespace", t) && !ns.iter().any(|x| x == t));
            if ok {
                ns.push(n.as_str().unwrap_or_default().to_string());
            }
            ok
        })
    });
    if !listed {
        return Err(fail(
            "namespaces is a list of distinct namespaces",
            Some("namespaces"),
        ));
    }
    let none = Vec::new();
    let deps = match map.get("dependencies") {
        d if falsy(d) => &none,
        Some(Value::Array(l)) => l,
        _ => return Err(fail("dependencies is a list", Some("dependencies"))),
    };
    let mut seen = BTreeSet::new();
    for d in deps {
        let dn = s(d, "name").filter(|n| name_re().is_match(n));
        let shaped = d
            .as_object()
            .is_some_and(|o| o.len() == 2 && o.contains_key("name") && o.contains_key("range"));
        match dn {
            Some(n) if shaped && n != name && seen.insert(n.to_string()) => {}
            _ => {
                return Err(fail(
                    "a dependency is {name, range}, each name once",
                    Some("dependencies"),
                ));
            }
        }
        if range_of(d.get("range")).is_err() {
            return Err(fail(
                "the range of a dependency is a version range",
                Some("dependencies"),
            ));
        }
    }
    let caps = match map.get("capabilities") {
        c if falsy(c) => Some(BTreeSet::new()),
        Some(Value::Array(l)) => l
            .iter()
            .map(|c| c.as_str().filter(|t| !t.is_empty()).map(str::to_string))
            .collect::<Option<BTreeSet<String>>>(),
        _ => None,
    };
    let Some(caps) = caps else {
        return Err(fail(
            "capabilities is a list of names",
            Some("capabilities"),
        ));
    };
    let conf = match map.get("configuration") {
        c if falsy(c) => Some(&none),
        Some(Value::Array(l)) => Some(l),
        _ => None,
    };
    let mut entries = BTreeSet::new();
    let shaped = conf.is_some_and(|l| {
        l.iter().all(|c| {
            c.as_object().is_some_and(|o| {
                ["name", "type", "description"]
                    .iter()
                    .all(|k| o.get(*k).is_some_and(Value::is_string))
                    && o.keys().all(|k| {
                        [
                            "name",
                            "type",
                            "description",
                            "required",
                            "constraints",
                            "classes",
                        ]
                        .contains(&k.as_str())
                    })
                    && entries.insert(s(c, "name").unwrap_or_default().to_string())
            })
        })
    });
    if !shaped {
        return Err(fail(
            "a configuration entry is {name, type, description, required, constraints, classes}",
            Some("configuration"),
        ));
    }
    let conf = conf.unwrap_or(&none);
    if !m["licence"].is_string() || !m["description"].is_string() {
        return Err(fail("licence and description are text", Some("licence")));
    }
    let genesis = match map.get("genesis") {
        None | Some(Value::Null | Value::Bool(_)) => true,
        Some(Value::Number(n)) => matches!(n.as_i64(), Some(0 | 1)),
        _ => false,
    };
    if !genesis {
        return Err(fail("genesis is a boolean", Some("genesis")));
    }
    let mut out: Map<String, Value> = map
        .iter()
        .filter(|(_, v)| !v.is_null())
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let by_name = |l: &[Value]| {
        let mut l = l.to_vec();
        l.sort_by(|a, b| s(a, "name").cmp(&s(b, "name")));
        Value::Array(l)
    };
    ns.sort();
    out.insert("dependencies".into(), by_name(deps));
    out.insert("capabilities".into(), json!(caps));
    out.insert("namespaces".into(), json!(ns));
    out.insert("configuration".into(), by_name(conf));
    Ok(Value::Object(out))
}

/// Whether a namespace is one of the owned ones or lies below one.
pub fn in_namespaces(ns: &str, owned: &Value) -> bool {
    owned
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .any(|o| ns == o || ns.strip_prefix(o).is_some_and(|r| r.starts_with('.')))
}

// ---- the archive (STD-PKG-002, -003) ----

fn archive_invalid(path: Option<&Value>, reason: &str) -> BpaError {
    let mut d = json!({"reason": reason});
    if let Some(p) = path {
        d["path"] = p.clone();
    }
    bad("PKG.ARCHIVE_INVALID", d)
}

fn only(c: &Value, keys: &[&str]) -> bool {
    c.as_object()
        .is_some_and(|o| o.keys().all(|k| keys.contains(&k.as_str())))
}

/// The form of an item of its kind (STD-PKG-003).
/// The names of the value types an archive ships (STD-PKG-003 since 1.0-rc12): the class
/// declarations of the same archive may name them.
fn shipped_types<'a>(
    items: impl Iterator<Item = (Option<&'a str>, &'a Value)>,
) -> BTreeSet<String> {
    items
        .filter(|(k, _)| *k == Some("value_type"))
        .filter_map(|(_, c)| s(c, "name").map(str::to_string))
        .collect()
}

fn is_instant(v: Option<&Value>) -> bool {
    v.and_then(Value::as_str).is_some_and(|t| {
        t.len() == 27 && t.ends_with('Z') && ubos_types::time::parse_instant(t).is_ok()
    })
}

/// The members of a scenario and of its steps (`DAT-PkgScenario`, `DAT-PkgScenarioStep`;
/// 1.0-rc12, finding LV-1): a scenario of 1.0-rc11 — no clock, no label, no `as` — is
/// accepted as it was. Since 1.0-rc13 (STD-PKG-003; DEC-119, finding LV-18) a step that
/// names its principal may name the `role` it acts in, a `call` may `defer`, and the steps
/// `approve`, `reject` and `reassign` decide a pending change; a scenario that defers or
/// decides states a `clock`, since a pending change would outlive a sandbox branch of the
/// target.
fn scenario_check(c: &Value, fail: &dyn Fn(&str) -> BpaError) -> Result<(), BpaError> {
    const DECISIONS: &[&str] = &["approve", "reject", "reassign"];
    let clock = c.get("clock").filter(|k| !k.is_null());
    let decides = |x: &Value| s(x, "do").is_some_and(|d| DECISIONS.contains(&d));
    let kind_ok = |x: &Value| match s(x, "do") {
        Some("commit" | "call" | "read" | "approve" | "reject" | "reassign") => true,
        Some("advance") => clock.is_some(),
        _ => false,
    };
    let steps = c["steps"].as_array().filter(|l| !l.is_empty());
    let Some(steps) = steps.filter(|l| l.iter().all(|x| x.is_object() && kind_ok(x))) else {
        return Err(fail(
            "a scenario is {name, steps} of commit, call and read steps",
        ));
    };
    if !c["name"].is_string() {
        return Err(fail(
            "a scenario is {name, steps} of commit, call and read steps",
        ));
    }
    const MEMBERS: &[&str] = &["name", "configuration", "steps", "clock"];
    let plain = clock.is_none()
        && !steps.iter().any(|x| {
            ["label", "as", "role", "defer"]
                .iter()
                .any(|k| x.get(*k).is_some())
                || decides(x)
        })
        && only(c, MEMBERS);
    if plain {
        return Ok(());
    }
    if !only(c, MEMBERS) {
        return Err(fail("unknown member of a scenario"));
    }
    if clock.is_some() && !is_instant(clock) {
        return Err(fail("the clock of a scenario is an instant"));
    }
    let mut labels = BTreeSet::new();
    let mut at = clock
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    for x in steps {
        let own: &[&str] = match s(x, "do") {
            Some("commit") => &["changes"],
            Some("call") => &["target", "port", "params", "defer"],
            Some("read") => &["object", "asof"],
            Some("approve" | "reject") => &["pending_change", "comment"],
            Some("reassign") => &["pending_change", "to", "comment"],
            _ => &["to"],
        };
        let known = |k: &str| {
            ["do", "label", "as", "role", "expect", "error"].contains(&k) || own.contains(&k)
        };
        if !x.as_object().is_some_and(|o| o.keys().all(|k| known(k))) {
            return Err(fail("unknown member of a scenario step"));
        }
        if let Some(l) = x.get("label").filter(|l| !l.is_null()) {
            let name = l.as_str().filter(|n| {
                n.starts_with(|c: char| c.is_ascii_lowercase())
                    && n.chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
            });
            if !name.is_some_and(|n| labels.insert(n.to_string())) {
                return Err(fail(
                    "the label of a step is a name used once in the scenario",
                ));
            }
        }
        if x.get("as")
            .is_some_and(|a| !a.as_str().is_some_and(|d| d.starts_with("did:")))
        {
            return Err(fail("the principal of a step is a DID"));
        }
        if x.get("role")
            .is_some_and(|r| r.as_str().is_none_or(str::is_empty) || x.get("as").is_none())
        {
            return Err(fail(
                "the role of a step is a text and belongs to the principal the step names",
            ));
        }
        if x.get("defer").is_some_and(|d| !d.is_boolean()) {
            return Err(fail("defer is a boolean"));
        }
        if clock.is_none() && (x["defer"] == json!(true) || decides(x)) {
            return Err(fail(
                "a scenario that defers or decides a pending change states a clock",
            ));
        }
        if decides(x) {
            let named = match x.get("pending_change") {
                Some(Value::String(_)) => true,
                Some(Value::Object(o)) => o.len() == 1 && o.contains_key("$step"),
                _ => false,
            };
            if x.get("as").is_none() || !named {
                return Err(fail(
                    "a decision step names the pending change and the principal who decides",
                ));
            }
            if s(x, "do") == Some("reassign") && !s(x, "to").is_some_and(|d| d.starts_with("did:"))
            {
                return Err(fail("a reassign step names the new approver"));
            }
            if x.get("comment").is_some_and(|c| !c.is_string()) {
                return Err(fail("the comment of a decision is a text"));
            }
        }
        if s(x, "do") == Some("advance") {
            let later = is_instant(x.get("to")) && s(x, "to").is_some_and(|t| t > at.as_str());
            if !later
                || ["label", "as", "role", "expect", "error"]
                    .iter()
                    .any(|k| x.get(*k).is_some())
            {
                return Err(fail("an advance step names a later instant"));
            }
            at = s(x, "to").unwrap_or_default().to_string();
        }
    }
    Ok(())
}

fn branch_kinds(c: &Value) -> bool {
    c["branch_kinds"].as_array().is_some_and(|l| {
        !l.is_empty()
            && l.iter()
                .all(|k| k.as_str().is_some_and(|k| BRANCH_KINDS.contains(&k)))
    })
}

fn item_check(
    path: &str,
    kind: &str,
    c: &Value,
    manifest: &Value,
    types: &BTreeSet<String>,
) -> Result<(), BpaError> {
    let p = json!(path);
    let fail = |reason: &str| archive_invalid(Some(&p), reason);
    if !c.is_object() {
        return Err(fail("the content of an item is a map"));
    }
    match kind {
        "class" => {
            if let Err(e) = ubos_model::check_decl(c, types) {
                return Err(bad(
                    "PKG.ARCHIVE_INVALID",
                    json!({"path": path, "reason": "class declaration", "code": e.code}),
                ));
            }
            if !in_namespaces(
                s(c, "namespace").unwrap_or_default(),
                &manifest["namespaces"],
            ) {
                return Err(bad(
                    "PKG.NAMESPACE_VIOLATION",
                    json!({"path": path, "namespace": c.get("namespace"),
                           "reason": "the namespace of the class is not one of the Buk"}),
                ));
            }
        }
        "object" | "seed" => {
            if !s(c, "object_id").is_some_and(|x| names::matches("uuid", x))
                || !c["class"].is_string()
                || !c["slug"].is_string()
                || !c["body"].is_object()
            {
                return Err(fail("an object item is {object_id, class, slug, body}"));
            }
            let seed = kind == "seed";
            let members: &[&str] = if seed {
                &[
                    "object_id",
                    "class",
                    "slug",
                    "body",
                    "valid",
                    "branch_kinds",
                ]
            } else {
                &["object_id", "class", "slug", "body", "valid"]
            };
            if !only(c, members) {
                return Err(fail("unknown member of an object item"));
            }
            if seed {
                let v = &c["valid"];
                if !v.is_object() || !v["from"].is_string() || !only(v, &["from", "to"]) {
                    return Err(fail("a seed declares its valid time {from, to}"));
                }
                if !branch_kinds(c) {
                    return Err(fail("a seed declares the branch kinds it is installed on"));
                }
            }
        }
        "migration" => {
            let step = c["from"]
                .as_i64()
                .is_some_and(|f| c["to"].as_i64() == Some(f + 1));
            if !c["class"].is_string() || !step || !only(c, &["class", "from", "to", "lens"]) {
                return Err(fail(
                    "a migration is {class, from, to, lens} for one schema version step",
                ));
            }
        }
        "value_type" => {
            let checked = ubos_model::check_value_type(c, &BTreeSet::new())
                .and_then(|_| ubos_model::CustomTypes::check(&crate::expressions::ExprTypes, c));
            if let Err(e) = checked {
                return Err(bad(
                    "PKG.ARCHIVE_INVALID",
                    json!({"path": path, "reason": "value type declaration", "code": e.code}),
                ));
            }
        }
        "opening_entry" => {
            const MEMBERS: &[&str] = &[
                "entry_id",
                "class",
                "ledger_key",
                "body",
                "valid_at",
                "branch_kinds",
            ];
            if !s(c, "entry_id").is_some_and(|x| names::matches("uuid", x))
                || !c["class"].is_string()
                || !c["ledger_key"].is_object()
                || !c["body"].is_object()
                || !c["valid_at"].is_string()
                || !only(c, MEMBERS)
            {
                return Err(fail(
                    "an opening entry is {entry_id, class, ledger_key, body, valid_at, branch_kinds}",
                ));
            }
            if !branch_kinds(c) {
                return Err(fail(
                    "an opening entry declares the branch kinds it is appended on",
                ));
            }
        }
        _ => scenario_check(c, &fail)?,
    }
    Ok(())
}

/// The root of an archive: the content identifier of `{"buk": {format, manifest, items}}`.
pub fn archive_root(arch: &Value) -> Result<String, BpaError> {
    content_id(
        "ubos.chunk.v1",
        &json!({"buk": {"format": arch["format"], "manifest": arch["manifest"], "items": arch["items"]}}),
    )
}

/// `buk_pack {manifest, items}`: the canonical archive of a Buk, unsigned. The items are
/// `{path, kind, content}`.
pub fn pack(i: &Value) -> Result<Value, BpaError> {
    let manifest = check_manifest(i.get("manifest").unwrap_or(&Value::Null))?;
    let items = i
        .get("items")
        .and_then(Value::as_array)
        .ok_or_else(|| archive_invalid(None, "items is a list"))?;
    let mut index: Vec<Value> = Vec::new();
    let mut content = Map::new();
    let types = shipped_types(
        items
            .iter()
            .filter_map(|it| it.get("content").map(|c| (s(it, "kind"), c))),
    );
    for it in items {
        let Some(path) = s(it, "path").filter(|p| path_re().is_match(p)) else {
            let given = it.get("path").cloned().unwrap_or(Value::Null);
            return Err(archive_invalid(Some(&given), "an item has a path"));
        };
        let p = json!(path);
        if content.contains_key(path) {
            return Err(archive_invalid(Some(&p), "a path names one item"));
        }
        let Some(kind) = s(it, "kind").filter(|k| KINDS.contains(k)) else {
            return Err(archive_invalid(Some(&p), "unknown kind of item"));
        };
        let c = it.get("content").unwrap_or(&Value::Null);
        item_check(path, kind, c, &manifest, &types)?;
        content.insert(path.to_string(), c.clone());
        index.push(json!({"path": path, "kind": kind,
                          "content_id": content_id("ubos.chunk.v1", c)?}));
    }
    index.sort_by(|a, b| s(a, "path").cmp(&s(b, "path")));
    let mut ids = BTreeSet::new();
    let mut lenses = BTreeSet::new();
    for x in &index {
        let c = &content[s(x, "path").unwrap_or_default()];
        let id = match s(x, "kind") {
            Some("object" | "seed") => s(c, "object_id"),
            Some("opening_entry") => s(c, "entry_id"),
            _ => None,
        };
        if id.is_some_and(|id| !ids.insert(id.to_string())) {
            return Err(archive_invalid(None, "an object identifier names one item"));
        }
        if s(x, "kind") == Some("object") && s(c, "class") == Some(ubos_model::lens::LENS_CLASS) {
            lenses.insert(s(x, "path").unwrap_or_default().to_string());
        }
    }
    for x in &index {
        let c = &content[s(x, "path").unwrap_or_default()];
        if s(x, "kind") == Some("migration")
            && c.get("lens").is_some_and(|l| !l.is_null())
            && !s(c, "lens").is_some_and(|l| lenses.contains(l))
        {
            return Err(archive_invalid(
                x.get("path"),
                "the lens of a migration is a Lens item of the Buk",
            ));
        }
    }
    let mut arch = json!({"format": FORMAT, "manifest": manifest, "items": index,
                          "content": content, "signatures": []});
    arch["root"] = json!(archive_root(&arch)?);
    Ok(arch)
}

/// The integrity of an archive: its format, manifest, item index, contents and root;
/// returns the manifest.
pub fn check_archive(arch: &Value) -> Result<Value, BpaError> {
    if s(arch, "format") != Some(FORMAT) {
        return Err(archive_invalid(None, &format!("the format is {FORMAT}")));
    }
    let manifest = check_manifest(arch.get("manifest").unwrap_or(&Value::Null))?;
    if manifest != arch["manifest"] {
        return Err(archive_invalid(
            None,
            "the manifest is not in canonical form",
        ));
    }
    let (Some(items), Some(content), true) = (
        arch["items"].as_array(),
        arch["content"].as_object(),
        arch["signatures"].is_array(),
    ) else {
        return Err(archive_invalid(
            None,
            "an archive is {format, manifest, items, content, root, signatures}",
        ));
    };
    let paths: Vec<Option<&str>> = items.iter().map(|x| s(x, "path")).collect();
    let ordered = paths.iter().all(Option::is_some)
        && paths.windows(2).all(|w| w[0] < w[1])
        && content.len() == paths.len()
        && paths
            .iter()
            .all(|p| content.contains_key(p.unwrap_or_default()));
    if !ordered {
        return Err(archive_invalid(
            None,
            "the index lists every item once, ordered by path",
        ));
    }
    let types = shipped_types(
        items
            .iter()
            .map(|x| (s(x, "kind"), &content[s(x, "path").unwrap_or_default()])),
    );
    for x in items {
        let path = s(x, "path").unwrap_or_default();
        let Some(kind) = s(x, "kind").filter(|k| KINDS.contains(k)) else {
            return Err(archive_invalid(x.get("path"), "unknown kind of item"));
        };
        if s(x, "content_id") != Some(content_id("ubos.chunk.v1", &content[path])?.as_str()) {
            return Err(archive_invalid(
                x.get("path"),
                "the content does not match its hash",
            ));
        }
        item_check(path, kind, &content[path], &manifest, &types)?;
    }
    if s(arch, "root") != Some(archive_root(arch)?.as_str()) {
        return Err(archive_invalid(
            None,
            "the root does not match the manifest and the index",
        ));
    }
    Ok(manifest)
}

/// `buk_sign {archive, seed, key_id}`: the archive with the publisher's signature over its
/// root (`DAT-Signature`, role `signer`); a signature of the same key is replaced.
pub fn sign(i: &Value) -> Result<Value, BpaError> {
    let mut arch = i.get("archive").cloned().unwrap_or(Value::Null);
    check_archive(&arch)?;
    let seed = ubos_crypto::unhex32(i.get("seed").unwrap_or(&Value::Null), "seed")?;
    let key_id = s(i, "key_id").ok_or_else(|| invalid("key_id is text"))?;
    let sig = ubos_crypto::sign(
        &seed,
        s(&arch, "root").unwrap_or_default(),
        s(&arch["manifest"], "publisher").unwrap_or_default(),
        key_id,
        "signer",
    )?;
    let mut sigs: Vec<Value> = arch["signatures"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|x| x.get("key_id") != sig.get("key_id"))
        .cloned()
        .collect();
    sigs.push(sig);
    sigs.sort_by(|a, b| s(a, "key_id").cmp(&s(b, "key_id")));
    arch["signatures"] = Value::Array(sigs);
    Ok(arch)
}

/// The publisher's signatures over the root: the key identifiers that verify. Every
/// signature must verify against the DID document of the publisher at `at`
/// (`PKG.SIGNATURE_INVALID` with the reason `unsigned`, `unknown publisher` or `invalid
/// signature`). `publishers` maps a DID to its document.
pub fn check_signature(
    arch: &Value,
    publishers: &BTreeMap<String, Value>,
    at: Option<&str>,
) -> Result<Vec<String>, BpaError> {
    let m = &arch["manifest"];
    let sigs = arch["signatures"].as_array().cloned().unwrap_or_default();
    if sigs.is_empty() {
        return Err(bad(
            "PKG.SIGNATURE_INVALID",
            json!({"buk": m["name"], "reason": "unsigned"}),
        ));
    }
    let Some(did) = publishers.get(s(m, "publisher").unwrap_or_default()) else {
        return Err(bad(
            "PKG.SIGNATURE_INVALID",
            json!({"buk": m["name"], "reason": "unknown publisher", "publisher": m["publisher"]}),
        ));
    };
    let root = s(arch, "root").unwrap_or_default();
    let mut good = Vec::new();
    for sig in &sigs {
        if !matches!(ubos_crypto::verify(sig, root, did, at), Ok(true)) {
            return Err(bad(
                "PKG.SIGNATURE_INVALID",
                json!({"buk": m["name"], "reason": "invalid signature", "key_id": sig.get("key_id")}),
            ));
        }
        good.push(s(sig, "key_id").unwrap_or_default().to_string());
    }
    good.sort();
    Ok(good)
}

/// DID documents by their identifier.
pub fn by_did(docs: &[Value]) -> BTreeMap<String, Value> {
    docs.iter()
        .filter_map(|d| s(d, "id").map(|id| (id.to_string(), d.clone())))
        .collect()
}

/// `buk_check {archive, publishers?, at?}`: `{root, name, version, publisher, items}` of a
/// sound archive, with `signed_by` when DID documents are given.
pub fn inspect(i: &Value) -> Result<Value, BpaError> {
    let arch = i.get("archive").unwrap_or(&Value::Null);
    let m = check_archive(arch)?;
    let mut out = json!({"root": arch["root"], "name": m["name"], "version": m["version"],
                         "publisher": m["publisher"],
                         "items": arch["items"].as_array().map_or(0, Vec::len)});
    if let Some(docs) = i.get("publishers").filter(|p| !p.is_null()) {
        let docs = docs.as_array().cloned().unwrap_or_default();
        out["signed_by"] = json!(check_signature(arch, &by_did(&docs), s(i, "at"))?);
    }
    Ok(out)
}

// ---- resolution (STD-PKG-011, -012) ----

#[derive(Debug, Clone)]
struct Req {
    name: String,
    range: String,
    by: String,
}

impl Req {
    fn admits(&self, version: &str) -> bool {
        satisfies(version, &self.range).unwrap_or(false)
    }

    fn report(&self) -> Value {
        json!({"range": self.range, "required_by": self.by})
    }
}

/// The available versions of the Buks, in the order given, and the installed ones.
struct Resolver {
    avail: BTreeMap<String, Vec<(String, Value, Value)>>,
    installed: BTreeMap<String, String>,
    root: Vec<Req>,
    abi: String,
}

/// A selection in the order the names were chosen.
type Chosen = Vec<(String, String)>;

fn chosen_get<'a>(chosen: &'a Chosen, name: &str) -> Option<&'a str> {
    chosen
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, v)| v.as_str())
}

impl Resolver {
    fn manifest(&self, name: &str, version: &str) -> &Value {
        static NONE: Value = Value::Null;
        self.avail
            .get(name)
            .and_then(|l| l.iter().find(|(v, _, _)| v == version))
            .map_or(&NONE, |(_, m, _)| m)
    }

    fn versions(&self, name: &str) -> Vec<String> {
        self.avail
            .get(name)
            .map(|l| l.iter().map(|(v, _, _)| v.clone()).collect())
            .unwrap_or_default()
    }

    /// Candidates in the order tried: the installed version first, then descending.
    fn order(&self, name: &str, mut cands: Vec<String>) -> Vec<String> {
        descending(&mut cands);
        if let Some(inst) = self.installed.get(name)
            && let Some(at) = cands.iter().position(|v| v == inst)
        {
            let v = cands.remove(at);
            cands.insert(0, v);
        }
        cands
    }

    fn deps(&self, name: &str, version: &str) -> Vec<(String, String)> {
        self.manifest(name, version)["dependencies"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|d| {
                (
                    s(d, "name").unwrap_or_default().to_string(),
                    s(d, "range").unwrap_or_default().to_string(),
                )
            })
            .collect()
    }

    /// The requirements on every name: those of the operation, then those of the chosen
    /// versions in the order they were chosen.
    fn constraints(&self, chosen: &Chosen) -> BTreeMap<String, Vec<Req>> {
        let mut out: BTreeMap<String, Vec<Req>> = BTreeMap::new();
        for r in &self.root {
            out.entry(r.name.clone()).or_default().push(r.clone());
        }
        for (n, v) in chosen {
            for (dn, range) in self.deps(n, v) {
                out.entry(dn.clone()).or_default().push(Req {
                    name: dn,
                    range,
                    by: format!("{n} {v}"),
                });
            }
        }
        out
    }

    fn abi_ok(&self, name: &str, version: &str) -> bool {
        s(self.manifest(name, version), "abi")
            .is_some_and(|r| abi_compatible(r, &self.abi).unwrap_or(false))
    }

    fn search(&self, chosen: Chosen) -> Option<Chosen> {
        let cons = self.constraints(&chosen);
        for (n, v) in &chosen {
            if !cons.get(n).is_none_or(|l| l.iter().all(|c| c.admits(v))) {
                return None;
            }
        }
        let Some(name) = cons.keys().find(|n| chosen_get(&chosen, n).is_none()) else {
            return Some(chosen);
        };
        let cands: Vec<String> = self
            .order(name, self.versions(name))
            .into_iter()
            .filter(|v| cons[name].iter().all(|c| c.admits(v)) && self.abi_ok(name, v))
            .collect();
        for v in cands {
            let mut next = chosen.clone();
            next.push((name.clone(), v));
            if let Some(got) = self.search(next) {
                return Some(got);
            }
        }
        None
    }

    fn cycle(&self, chosen: &Chosen) -> Option<Vec<String>> {
        let graph: BTreeMap<String, Vec<String>> = chosen
            .iter()
            .map(|(n, v)| {
                let mut d: Vec<String> = self.deps(n, v).into_iter().map(|x| x.0).collect();
                d.sort();
                (n.clone(), d)
            })
            .collect();
        fn visit(
            n: &str,
            graph: &BTreeMap<String, Vec<String>>,
            state: &mut BTreeMap<String, u8>,
            path: &mut Vec<String>,
        ) -> Option<Vec<String>> {
            state.insert(n.to_string(), 1);
            path.push(n.to_string());
            for d in graph.get(n).into_iter().flatten() {
                match state.get(d) {
                    Some(1) => {
                        let at = path.iter().position(|x| x == d).unwrap_or_default();
                        let mut c = path[at..].to_vec();
                        c.push(d.clone());
                        return Some(c);
                    }
                    None => {
                        if let Some(c) = visit(d, graph, state, path) {
                            return Some(c);
                        }
                    }
                    _ => {}
                }
            }
            path.pop();
            state.insert(n.to_string(), 2);
            None
        }
        let mut state = BTreeMap::new();
        let mut path = Vec::new();
        for n in graph.keys() {
            if !state.contains_key(n)
                && let Some(c) = visit(n, &graph, &mut state, &mut path)
            {
                return Some(c);
            }
        }
        None
    }

    fn namespaces(&self, chosen: &Chosen) -> Vec<Value> {
        let mut owners: Vec<(String, String)> = Vec::new();
        for (n, v) in chosen {
            for ns in self.manifest(n, v)["namespaces"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
            {
                owners.push((ns.to_string(), n.clone()));
            }
        }
        owners.sort();
        let mut out = Vec::new();
        for (a, (ns, n)) in owners.iter().enumerate() {
            for (ns2, n2) in &owners[a + 1..] {
                let below = ns2
                    .strip_prefix(ns.as_str())
                    .is_some_and(|r| r.is_empty() || r.starts_with('.'));
                if n != n2 && below {
                    let mut buks = vec![n.clone(), n2.clone()];
                    buks.sort();
                    out.push(json!({"kind": "namespace", "namespace": ns2, "buks": buks}));
                }
            }
        }
        out
    }
}

/// `buk_resolve {requirements, available, installed?, abi?}`: the lock of a deterministic
/// resolution (`DAT-PkgLock`), or `PKG.RESOLUTION_FAILED` with every conflict
/// (`DAT-PkgConflict`), ordered by kind and then by Buk or namespace.
pub fn resolve(i: &Value) -> Result<Value, BpaError> {
    let incomplete = |m: String| BpaError::new("MODEL.DECLARATION_INCOMPLETE", m);
    let reqs = i
        .get("requirements")
        .and_then(Value::as_array)
        .filter(|l| !l.is_empty())
        .ok_or_else(|| {
            // the vectors compare the statement of this error (VER-CONF-6396)
            bad(
                "MODEL.DECLARATION_INCOMPLETE",
                json!("requirements is a list of {name, range}"),
            )
        })?;
    let abi = s(i, "abi").unwrap_or(ABI).to_string();
    let mut r = Resolver {
        avail: BTreeMap::new(),
        installed: BTreeMap::new(),
        root: Vec::new(),
        abi,
    };
    for a in i["available"].as_array().into_iter().flatten() {
        let m = check_manifest(a.get("manifest").unwrap_or(&Value::Null))?;
        let name = s(&m, "name").unwrap_or_default().to_string();
        let version = s(&m, "version").unwrap_or_default().to_string();
        let root = a.get("root").cloned().unwrap_or(Value::Null);
        let list = r.avail.entry(name).or_default();
        match list.iter_mut().find(|(v, _, _)| *v == version) {
            Some(known) => *known = (version, m, root),
            None => list.push((version, m, root)),
        }
    }
    for x in i["installed"].as_array().into_iter().flatten() {
        let (n, v) = (
            s(x, "name").unwrap_or_default(),
            s(x, "version").unwrap_or_default(),
        );
        r.installed.insert(n.to_string(), v.to_string());
    }
    for (n, v) in &r.installed {
        if r.manifest(n, v).is_null() {
            return Err(incomplete(format!(
                "the manifest of the installed {n} {v} is given"
            )));
        }
    }
    for q in reqs {
        range_of(q.get("range"))?;
        r.root.push(Req {
            name: s(q, "name").unwrap_or_default().to_string(),
            range: s(q, "range").unwrap_or_default().to_string(),
            by: s(q, "by").unwrap_or("(root)").to_string(),
        });
    }
    let mut conflicts: Vec<Value> = Vec::new();
    let chosen = r.search(Vec::new());
    match &chosen {
        None => {
            // the diagnosis: follow the highest candidates and report every name that
            // cannot be chosen
            let mut greedy: Chosen = Vec::new();
            let mut done: BTreeSet<String> = BTreeSet::new();
            loop {
                let cons = r.constraints(&greedy);
                let Some(name) = cons
                    .keys()
                    .find(|n| chosen_get(&greedy, n).is_none() && !done.contains(*n))
                    .cloned()
                else {
                    break;
                };
                done.insert(name.clone());
                let wanted: Vec<Value> = cons[&name].iter().map(Req::report).collect();
                if !r.avail.contains_key(&name) {
                    conflicts.push(json!({"kind": "missing", "buk": name, "requirements": wanted}));
                    continue;
                }
                let in_range: Vec<String> = r
                    .order(&name, r.versions(&name))
                    .into_iter()
                    .filter(|v| cons[&name].iter().all(|c| c.admits(v)))
                    .collect();
                if in_range.is_empty() {
                    let inst = r.installed.get(&name);
                    let mut all: Vec<String> = r
                        .versions(&name)
                        .into_iter()
                        .filter(|v| Some(v) != inst)
                        .collect();
                    all.extend(inst.cloned());
                    conflicts.push(
                        json!({"kind": "version", "buk": name, "requirements": wanted,
                                          "available": r.order(&name, all)}),
                    );
                    continue;
                }
                let ok: Vec<&String> = in_range.iter().filter(|v| r.abi_ok(&name, v)).collect();
                let Some(first) = ok.first() else {
                    let declared: Map<String, Value> = in_range
                        .iter()
                        .map(|v| (v.clone(), r.manifest(&name, v)["abi"].clone()))
                        .collect();
                    conflicts.push(json!({"kind": "abi", "buk": name, "abi": r.abi,
                                          "declared": declared}));
                    continue;
                };
                greedy.push((name, (*first).clone()));
            }
            let cons = r.constraints(&greedy);
            let mut sorted = greedy.clone();
            sorted.sort();
            for (n, v) in &sorted {
                let on = cons.get(n).cloned().unwrap_or_default();
                if on.iter().any(|c| !c.admits(v)) {
                    conflicts.push(json!({"kind": "version", "buk": n, "selected": v,
                        "requirements": on.iter().map(Req::report).collect::<Vec<_>>(),
                        "available": r.order(n, r.versions(n))}));
                }
            }
            conflicts.extend(r.namespaces(&greedy));
            if let Some(c) = r.cycle(&greedy) {
                conflicts.push(json!({"kind": "cycle", "path": c}));
            }
        }
        Some(chosen) => {
            // an installed Buk outside the selection still owns its namespaces
            let mut full = chosen.clone();
            for (n, v) in &r.installed {
                if chosen_get(chosen, n).is_none() {
                    full.push((n.clone(), v.clone()));
                }
            }
            conflicts.extend(r.namespaces(&full));
            if let Some(c) = r.cycle(chosen) {
                conflicts.push(json!({"kind": "cycle", "path": c}));
            }
        }
    }
    if !conflicts.is_empty() {
        conflicts.sort_by(|a, b| {
            let key = |x: &Value| {
                (
                    s(x, "kind").unwrap_or_default().to_string(),
                    s(x, "buk")
                        .or_else(|| s(x, "namespace"))
                        .unwrap_or_default()
                        .to_string(),
                )
            };
            key(a).cmp(&key(b))
        });
        return Err(bad(
            "PKG.RESOLUTION_FAILED",
            json!({"conflicts": conflicts}),
        ));
    }
    let mut chosen = chosen.unwrap_or_default();
    chosen.sort();
    let mut packages = Vec::new();
    for (n, v) in &chosen {
        let deps: Map<String, Value> = r
            .deps(n, v)
            .into_iter()
            .map(|(d, _)| {
                let sel = json!(chosen_get(&chosen, &d));
                (d, sel)
            })
            .collect();
        let root = r
            .avail
            .get(n)
            .and_then(|l| l.iter().find(|(x, _, _)| x == v))
            .map(|(_, _, root)| root.clone())
            .unwrap_or(Value::Null);
        packages.push(json!({"name": n, "version": v, "archive_root": root,
                             "dependencies": deps}));
    }
    let lock_id = content_id(
        "ubos.chunk.v1",
        &json!({"buk_lock": {"abi": r.abi, "packages": packages}}),
    )?;
    Ok(json!({"abi": r.abi, "packages": packages, "lock_id": lock_id}))
}

// ---- records and plans ----

/// The object identifier of the installation record of a Buk, derived from its name: the
/// first 32 hexadecimal digits of SHA-256 over `ubos.buk:` and the name, written as a UUID
/// with the version digit `8` and the variant digit `8` (STD-PKG-004).
pub fn record_id(name: &str) -> String {
    use sha2::{Digest, Sha256};
    let h: String = Sha256::digest(format!("ubos.buk:{name}").as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    format!(
        "{}-{}-8{}-8{}-{}",
        &h[0..8],
        &h[8..12],
        &h[13..16],
        &h[17..20],
        &h[20..32]
    )
}

/// The slug of the installation record of a Buk: `buk-` and the name, its dots as `-`.
pub fn record_slug(name: &str) -> String {
    format!("buk-{}", name.replace('.', "-"))
}

/// The category of an item in a plan, the first that fits (STD-PKG-021); `lin` is the
/// linearization of the class of the object.
pub fn category(kind: &str, lin: &[String], class: &str) -> &'static str {
    let below = |c: &str| lin.iter().any(|x| x == c);
    match kind {
        "class" => "classes",
        "seed" => "seeds",
        _ if class == "ClassExtension" => "extensions",
        _ if SHEET_CLASSES.iter().any(|c| below(c)) => "sheets",
        _ if below("Connector") => "connectors",
        _ if below("Subscription") => "subscriptions",
        _ if below("Schedule") => "schedules",
        _ if below("ViewAsset") => "views",
        _ if below("LogicAsset") => "logic",
        _ => "other",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_follow_semantic_versioning() {
        for (v, r, ok) in [
            ("1.2.3", "^1.2.3", true),
            ("2.0.0", "^1.2.3", false),
            ("2.0.0-rc.1", "^1.2.3", false),
            ("0.2.9", "^0.2.3", true),
            ("0.3.0", "^0.2.3", false),
            ("1.2.10", "~1.2.3", true),
            ("1.3.0", "~1.2", false),
            ("1.9.0", "~1", true),
            ("2.0.0-rc.1", ">=2.0.0-rc.1", true),
            ("2.1.0-rc.1", ">=2.0.0-rc.1", false),
            ("1.0.0-alpha", "*", false),
            ("1.2.3+build.5", "=1.2.3", true),
        ] {
            assert_eq!(satisfies(v, r).expect("range"), ok, "{v} in {r}");
        }
        assert!(parse_range(">=1.2").is_err());
        assert!(parse_range("latest").is_err());
        assert!(
            parse_version("1.0.0-alpha.1").expect("v")
                < parse_version("1.0.0-alpha.beta").expect("v")
        );
        assert!(parse_version("1.0.0-rc.1").expect("v") < parse_version("1.0.0").expect("v"));
    }

    #[test]
    fn the_record_id_is_derived_from_the_name() {
        let id = record_id("acme.gadgets");
        assert!(names::matches("uuid", &id), "{id}");
        assert_eq!(id, record_id("acme.gadgets"));
        assert_ne!(id, record_id("acme.widgets"));
        assert_eq!(record_slug("acme.gadgets"), "buk-acme-gadgets");
    }
}

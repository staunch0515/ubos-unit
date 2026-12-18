//! Rule tests and rule coverage (PH-2 step 5d, DEC-103; CAP-RULE-08; FR-RULE-081…083;
//! DSN-DVM-764).
//!
//! BPA 1.0-rc9 names the tests of a sheet (`DAT-Sheet.tests`, "rule test URIs") and the
//! error `RULE.TESTS_FAILED` ("merge blocked by rule tests"), and has no clause for what a
//! rule test is, how it is run or how coverage is reported: what follows is a kernel
//! extension built to the requirements and to DSN-DVM-764, and it changes nothing for a
//! VAE without rule tests.
//!
//! - **Object (FR-RULE-081).** A rule test is a Definition object of the platform class
//!   `RuleTest` (namespace `ubos.platform`, outside BPA 1.0) below `ConfigAsset`, declared
//!   in a VAE the first time [`Engine::rule_test_define`] runs. Being a `ConfigAsset`, it
//!   reaches a protected branch through a change set, with the rules it tests. Its body
//!   is `{name, kind, rules, given, expect, description?}`: `rules` lists the object
//!   identifiers of the governance sheets, decision tables and attachments the test is
//!   attached to, `given` is the input and `expect` the expected outcome.
//!
//!   | `kind` | `given` | `expect` | evaluated by |
//!   |---|---|---|---|
//!   | `declarations` | `object`, `ctx?`, `asof?` | `properties: {name: value}` | the cascade |
//!   | `decision` | `object`, `port`, `params?`, `ctx?` | `outcome`, `steps?` | `decide` |
//!   | `validation` | `changes`, or `object` as `{class, body}` | `valid?`, `violations?`, `warnings?` (names) | the preview `validate` |
//!   | `table` | `table?` (default: the first of `rules`), `inputs`, `asof?` | `outputs?`, `rows?` | `decide_table` |
//!   | `call` | `object`, `port`, `params?`, `ctx?`, `principal?`, `responses?` | `outcome` (`committed`, `failed`), `result?` | a port call in the `simulation` profile |
//!
//!   `object` is an object identifier or a canonical URI of the branch, or a hypothetical
//!   object `{class, body, slug?}`; `fixtures` are further changes the test needs. Every
//!   kind accepts `expect.error`: the test passes when its evaluation fails with that
//!   code. An expected property that is a number matches a declared `{count}` of that
//!   number (`approvals: 2`).
//! - **Runs.** [`Engine::rule_tests`] runs the live tests of a branch, or of the merged
//!   state of a source and a target: the base of such a run is a sandbox branch made from
//!   the target with the source merged into it. A test that needs fixtures, a
//!   hypothetical object or a port call gets a sandbox branch of its own made from the
//!   base; the others read the base. A port call runs as a simulation re-run does
//!   (`crate::simulation`): in the `simulation` profile, as a child of the run's process,
//!   with the responses the test gives in place of the outside world — no effect is
//!   released, no connector or model is called, and the timers of the sandbox branches
//!   are removed. The sandbox branches stay as the evidence of the run.
//! - **Gate (FR-RULE-082).** A merge into a protected branch that changes a rule object —
//!   a governance sheet, a property declaration, a decision table, an attachment or a rule
//!   test — runs every live test of the merged state first ([`Engine::rule_tests_gate`])
//!   and fails with `RULE.TESTS_FAILED`, listing the failed tests, when one fails. Every
//!   test runs, not only those attached to the changed rules: a sheet changes the cascade
//!   of objects other sheets are tested on. The merge commit of a gated merge carries
//!   `rule_tests: {run_id, branch, tests, passed, coverage}` in its record.
//! - **Coverage (FR-RULE-083).** While a run evaluates, the rule engine collects what it
//!   exercises ([`ubos_rules::Hits`]): the blocks of sheet versions whose selector
//!   matched, the rows of table versions that decided, the attachments in force a rule
//!   was taken through and the class validations evaluated. The report lists, for every
//!   version in the timeline of every live sheet and table of the base, the blocks or
//!   rows hit and those uncovered, with the number of tests attached to the rule; for
//!   every attachment whether a test went through it; and for every class validation
//!   whether a test evaluated it.

use crate::attachments::ATTACHMENT_CLASS;
use crate::simulation::{RULE_CLASSES, Recorded, process_of};
use crate::stateful::Engine;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use ubos_model::Registry;
use ubos_rules::{Hits, TABLE_CLASS};
use ubos_types::{BpaError, content_id, names};
use ubos_version::{ObjectState, PROTECTED, Repo};

/// The genesis class of rule tests (STD-LGS-047).
pub const TEST_CLASS: &str = "RuleTest";
/// The platform class of the tests of kind `call` (namespace `ubos.platform`, outside BPA
/// 1.0): the genesis class admits the four standard kinds only.
pub const CALL_TEST_CLASS: &str = "RuleCallTest";
/// The namespace of the platform class.
pub const NAMESPACE: &str = "ubos.platform";
/// The kinds of a rule test of the standard (STD-LGS-047).
pub const KINDS: &[&str] = &["declarations", "decision", "validation", "table"];
/// The kind of the kernel extension: a port call in the `simulation` profile.
pub const CALL_KIND: &str = "call";
const SHEET_CLASS: &str = "GovernanceSheet";

fn s<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

fn invalid(m: impl Into<String>) -> BpaError {
    BpaError::new("MODEL.INVALID_VALUE", m)
}

/// The declaration of the platform class `RuleCallTest`.
pub fn classes() -> Value {
    let field = |name: &str, ty: &str, required: bool| {
        json!({"name": name, "label": name.replace('_', " "),
            "description": name.replace('_', " "), "type": ty, "required": required})
    };
    json!([{
        "name": CALL_TEST_CLASS, "label": CALL_TEST_CLASS, "namespace": NAMESPACE,
        "description": "A rule test that makes a port call in the simulation profile (FR-RULE-081)",
        "parent": "ConfigAsset", "kind": "definition", "schema_version": 1,
        "fields": [
            field("name", "text", true),
            field("kind", "text", true),
            field("rules", "json", true),
            field("given", "json", true),
            field("expect", "json", true),
            field("description", "text", false),
        ],
    }])
}

/// True when the registry declares the platform class of `call` tests.
pub(crate) fn call_tests_declared(reg: &Registry) -> bool {
    reg.decl(CALL_TEST_CLASS)
        .is_ok_and(|d| d["namespace"] == json!(NAMESPACE))
}

/// The classes of rule tests in a registry.
pub(crate) fn test_classes(reg: &Registry) -> Vec<&'static str> {
    let mut out = vec![TEST_CLASS];
    if call_tests_declared(reg) {
        out.push(CALL_TEST_CLASS);
    }
    out
}

/// True for a class of rule tests.
pub(crate) fn is_test_class(class: &str) -> bool {
    class == TEST_CLASS || class == CALL_TEST_CLASS
}

/// The check of the rule tests a commit writes (STD-LGS-047): a known kind, `given` and
/// `expect` maps and a list `rules` that is not empty (`MODEL.INVALID_VALUE`), naming
/// governance sheets, decision tables or attachments of the state
/// (`MODEL.REFERENCE_INVALID`).
pub(crate) fn check_written(
    repo: &mut Repo<'_>,
    tx: &mut ubos_version::Tx,
    written: &[(String, String)],
) -> Result<(), BpaError> {
    for (oid, vh) in written {
        let Some(class) = tx.state.objects.get(oid).map(|o| o.class.clone()) else {
            continue;
        };
        if !is_test_class(&class) {
            continue;
        }
        let v = repo.version_in(tx, vh)?;
        if v["tombstone"] == json!(true) {
            continue;
        }
        let b = &v["body"];
        let kind = s(b, "kind").unwrap_or_default();
        let known = match class.as_str() {
            CALL_TEST_CLASS => kind == CALL_KIND,
            _ => KINDS.contains(&kind),
        };
        if !known {
            return Err(invalid(
                "kind is declarations, decision, validation or table",
            ));
        }
        if !b["given"].is_object() || !b["expect"].is_object() {
            return Err(invalid("given and expect are maps"));
        }
        let rules = b["rules"].as_array().filter(|r| !r.is_empty());
        let Some(rules) = rules else {
            return Err(invalid("rules lists the rules the test is attached to"));
        };
        for r in rules {
            let found = match r.as_str() {
                Some(id) => repo.obj(tx, id)?,
                None => None,
            };
            let is_rule = found.is_some_and(|o| {
                o.class == SHEET_CLASS
                    || o.class == ATTACHMENT_CLASS
                    || crate::tables::is_table_class(repo.reg, &o.class)
            });
            if !is_rule {
                return Err(BpaError::with_details(
                    "MODEL.REFERENCE_INVALID",
                    json!({"object_id": oid, "field": "rules", "rule": r,
                        "message": "rules names governance sheets, decision tables or attachments of the branch"}),
                ));
            }
        }
    }
    Ok(())
}

/// The name of the sandbox branch of a run: 0 is the merged base, `n` the branch of its
/// `n`-th test.
pub fn sandbox_branch(run_id: &str, n: usize) -> String {
    format!("sandbox/test-{run_id}-{n}")
}

/// True when an expected value is met: equal, or a number that is the `count` of a
/// declared map (`approvals: 2` declares `{count: 2}`).
fn meets(expected: &Value, actual: &Value) -> bool {
    expected == actual || (expected.is_number() && actual.get("count") == Some(expected))
}

/// The names of a list as a sorted set.
fn name_set(v: &Value) -> BTreeSet<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| x.as_str().or_else(|| s(x, "name")).map(str::to_string))
        .collect()
}

/// The members of `expect` a kind compares, in `actual`.
fn compare(kind: &str, expect: &Value, actual: &Value) -> bool {
    let set_eq = |k: &str| {
        expect
            .get(k)
            .is_none_or(|e| name_set(e) == name_set(&actual[k]))
    };
    let eq = |k: &str| expect.get(k).is_none_or(|e| *e == actual[k]);
    match kind {
        "declarations" => expect["properties"]
            .as_object()
            .is_some_and(|m| m.iter().all(|(p, e)| meets(e, &actual["properties"][p]))),
        "decision" => eq("outcome") && set_eq("steps"),
        "validation" => eq("valid") && set_eq("violations") && set_eq("warnings"),
        "table" => eq("outputs") && eq("rows"),
        "call" => eq("outcome") && eq("result"),
        _ => false,
    }
}

impl Engine {
    /// Declare the platform class `RuleCallTest` in a VAE that lacks it. A class of the
    /// same name in another namespace is left alone, and `call` tests are refused there.
    pub fn ensure_call_test_class(&mut self) -> Result<(), BpaError> {
        match self.registry.decl(CALL_TEST_CLASS) {
            Ok(c) if c["namespace"] == json!(NAMESPACE) => Ok(()),
            Ok(_) => Err(BpaError::new(
                "MODEL.DECLARATION_INCOMPLETE",
                "a class RuleCallTest of another namespace exists; call tests are off in this VAE",
            )),
            Err(_) => self.load_genesis(&classes(), None).map(|_| ()),
        }
    }

    /// The object a test names — an identifier or a canonical URI — on a branch, if it
    /// exists there.
    fn test_object(&mut self, branch: &str, name: &str) -> Result<Option<String>, BpaError> {
        if !name.starts_with("ubos://") {
            return Ok(Some(name.to_string()));
        }
        let Ok(p) = ubos_types::addr::parse_uri(&json!(name)) else {
            return Ok(None);
        };
        let mut repo = Repo::new(self.store.as_mut(), &self.registry);
        let cseq = repo.ordinal(branch, None)?;
        Ok(repo
            .object_by_slug(
                branch,
                cseq,
                s(&p, "class").unwrap_or_default(),
                s(&p, "slug").unwrap_or_default(),
            )?
            .map(|(oid, _)| oid))
    }

    /// `rule_test_define {branch?, name, kind, rules, given, expect, description?,
    /// object_id?, slug?}` (FR-RULE-081): store a test case attached to the rules it
    /// names — governance sheets, decision tables or attachments of the branch, by object
    /// identifier or canonical URI. One commit of the caller on the branch under the write
    /// policy of `ConfigAsset` (`change_set`, `process` and `principal` pass through); a
    /// test that exists (`object_id`) is replaced. Returns `{test, version, rules, cseq,
    /// commit_id}`.
    pub fn rule_test_define(&mut self, i: &Value) -> Result<Value, BpaError> {
        let branch = s(i, "branch").unwrap_or("main").to_string();
        let incomplete = |m: &str| BpaError::new("MODEL.DECLARATION_INCOMPLETE", m);
        let name = s(i, "name")
            .filter(|n| !n.is_empty())
            .ok_or_else(|| incomplete("a rule test has a name"))?;
        let kind = s(i, "kind").ok_or_else(|| incomplete("a rule test has a kind"))?;
        if !KINDS.contains(&kind) && kind != CALL_KIND {
            return Err(invalid(format!(
                "kind is one of {}, {CALL_KIND}",
                KINDS.join(", ")
            )));
        }
        // the genesis class has the four standard kinds; a `call` test is an object of the
        // platform class
        let class = if kind == CALL_KIND {
            self.ensure_call_test_class()?;
            CALL_TEST_CLASS
        } else {
            TEST_CLASS
        };
        for k in ["given", "expect"] {
            if !i.get(k).is_some_and(Value::is_object) {
                return Err(incomplete("a rule test has given and expect"));
            }
        }
        let mut rules = Vec::new();
        for r in i["rules"].as_array().into_iter().flatten() {
            let found = match r.as_str() {
                Some(text) => self.test_object(&branch, text)?,
                None => None,
            };
            let class = match &found {
                Some(oid) => self
                    .object_view(&branch, &json!({}), oid)
                    .ok()
                    .map(|o| o.0.class),
                None => None,
            };
            let is_rule = class.as_deref().is_some_and(|c| {
                crate::simulation::is_rule_class(&self.registry, c) || c == ATTACHMENT_CLASS
            });
            if !is_rule {
                return Err(BpaError::with_details(
                    "MODEL.REFERENCE_INVALID",
                    json!({"field": "rules", "rule": r,
                        "message": "rules names governance sheets, decision tables or attachments of the branch"}),
                ));
            }
            rules.push(json!(found.unwrap_or_default()));
        }
        if rules.is_empty() {
            return Err(incomplete("a rule test is attached to at least one rule"));
        }
        let mut body = json!({"name": name, "kind": kind, "rules": rules,
            "given": i["given"], "expect": i["expect"]});
        if let Some(d) = i.get("description").filter(|d| !d.is_null()) {
            body["description"] = d.clone();
        }
        let id = match s(i, "object_id") {
            Some(id) => id.to_string(),
            None => crate::tasks::derived_id(
                "rule-test",
                &format!("{}:{branch}:{name}", self.store.authority()),
            ),
        };
        let existing = Repo::new(self.store.as_mut(), &self.registry)
            .object_at(&branch, None, &id)?
            .filter(|o| o.class == class);
        let change = match &existing {
            Some(o) => json!({"op": "update", "object_id": id, "base": o.head, "body": body}),
            None => json!({"op": "create", "object_id": id, "class": class,
                "slug": s(i, "slug").map(str::to_string)
                    .unwrap_or_else(|| format!("t-{}", id.replace('-', ""))),
                "body": body}),
        };
        let mut commit = json!({"branch": branch, "changes": [change]});
        for k in [
            "process",
            "principal",
            "change_set",
            "idempotency_key",
            "roles",
        ] {
            if let Some(v) = i.get(k).filter(|v| !v.is_null()) {
                commit[k] = v.clone();
            }
        }
        let r = self.commit(&commit)?;
        Ok(
            json!({"test": id, "version": r["versions"][&id], "rules": rules,
            "cseq": r["cseq"], "commit_id": r["commit_id"]}),
        )
    }

    /// The gate of a merge (STD-LGS-047, FR-RULE-082, DSN-DVM-764): when the merge of
    /// `source` into a protected `target` changes a rule object and one of the two
    /// branches has rule tests, run every live test of the merged state.
    /// `RULE.TESTS_FAILED` with `details: {tests, passed, failed: [{test, name, kind,
    /// rules, passed, expected, actual?, error?}]}` (and `run_id`, `branch` of the kernel's
    /// run) when one fails; otherwise the summary `{tests, passed}` the merge commit
    /// carries in its hashed record and the report of the run. `None` when the merge is
    /// not gated, also when the merge itself fails: it then fails with its own error.
    pub(crate) fn rule_tests_gate(
        &mut self,
        source: &str,
        target: &str,
        input: &Value,
    ) -> Result<Option<(Value, Value)>, BpaError> {
        if self.rule_test_trial {
            return Ok(None);
        }
        let Ok(meta) = self.branch_meta(target) else {
            return Ok(None);
        };
        if !PROTECTED.contains(&meta.kind.as_str()) || self.branch_meta(source).is_err() {
            return Ok(None);
        }
        let mut roots: Vec<&str> = RULE_CLASSES.to_vec();
        roots.extend(test_classes(&self.registry));
        roots.push(ATTACHMENT_CLASS);
        let on_source = self.objects_below(source, &roots, true)?;
        let on_target = self.objects_below(target, &roots, true)?;
        let tests = on_source
            .values()
            .chain(on_target.values())
            .any(|o| is_test_class(&o.class));
        // a source without a rule object that differs from the target changes none
        let differs = on_source.iter().any(|(id, o)| {
            on_target
                .get(id)
                .is_none_or(|t| t.head != o.head || t.timeline != o.timeline)
        });
        if !tests || !differs {
            return Ok(None);
        }
        let mut run = json!({"source": source, "target": target});
        if let Some(r) = input.get("resolutions").filter(|r| !r.is_null()) {
            run["resolutions"] = r.clone();
        }
        let report = match self.rule_tests(&run) {
            Ok(r) => r,
            Err(e) if e.code.starts_with("NOD.") => return Err(e),
            // the merge itself fails with its own error
            Err(_) => return Ok(None),
        };
        // the rule objects the merge changes on the target
        let merged = self.objects_below(s(&report, "base").unwrap_or(target), &roots, true)?;
        let changed = merged.iter().any(|(id, o)| {
            on_target
                .get(id)
                .is_none_or(|t| t.head != o.head || t.timeline != o.timeline)
        });
        let count = report["tests"].as_array().map_or(0, Vec::len);
        if report["merged"] == json!(false) || !changed || count == 0 {
            return Ok(None);
        }
        if report["failed"].as_u64().unwrap_or_default() > 0 {
            let failed: Vec<Value> = report["tests"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|t| t["passed"] != json!(true))
                .cloned()
                .collect();
            return Err(BpaError::with_details(
                "RULE.TESTS_FAILED",
                json!({"run_id": report["run_id"], "branch": report["base"],
                    "tests": count, "passed": report["passed"], "failed": failed}),
            ));
        }
        Ok(Some((
            json!({"tests": count, "passed": report["passed"]}),
            json!({"run_id": report["run_id"], "branch": report["base"],
                "coverage": report["coverage"]["summary"]}),
        )))
    }

    /// An identifier of a run nobody gave one: derived from what is run and the clock,
    /// the first whose base sandbox does not exist.
    fn free_run_id(&mut self, what: &str) -> Result<String, BpaError> {
        for n in 0..u32::MAX {
            let id = crate::tasks::derived_id(
                "rule-tests",
                &format!("{}:{what}:{}:{n}", self.store.authority(), self.now),
            );
            let mut repo = Repo::new(self.store.as_mut(), &self.registry);
            if repo.branch_meta(&sandbox_branch(&id, 0)).is_err()
                && repo.branch_meta(&sandbox_branch(&id, 1)).is_err()
                && self.store.process_rec(&process_of(&id, 0))?.is_none()
            {
                return Ok(id);
            }
        }
        Err(BpaError::new("TXN.ALREADY_EXISTS", "rule test run"))
    }

    /// `rule_tests {branch}` or `{source, target?, resolutions?}`, with `tests?`, `rules?`,
    /// `run_id?` and `process?` (FR-RULE-081…083): run the live rule tests of a branch, or
    /// of the merged state of a source and a target (module documentation, *Runs*).
    /// `tests` narrows the run to the tests named, `rules` to the tests attached to one of
    /// the rules named. Returns `{run_id, process_id, branch, source?, target?, tests:
    /// [{test, name, kind, rules, passed, expected, actual?, error?, branch?}], passed,
    /// failed, coverage: {sheets, tables, attachments, validations, summary}}`; `branch`
    /// is the base the tests ran on.
    ///
    /// A test that cannot be evaluated fails with its error; only a storage failure, or a
    /// source that does not merge into the target, stops the run with an error.
    pub fn rule_tests(&mut self, input: &Value) -> Result<Value, BpaError> {
        let source = s(input, "source").map(str::to_string);
        let target = match &source {
            Some(_) => s(input, "target").unwrap_or("main").to_string(),
            None => s(input, "branch").unwrap_or("main").to_string(),
        };
        self.branch_meta(&target)?;
        if let Some(src) = &source {
            self.branch_meta(src)?;
        }
        let run_id = match s(input, "run_id") {
            Some(id) if names::matches("uuid", id) => id.to_string(),
            Some(_) => return Err(invalid("run_id is a UUID")),
            None => self.free_run_id(&format!("{}:{target}", source.as_deref().unwrap_or("")))?,
        };
        // the run is a process of kind `job`; the port calls of its tests are its children
        let mut named = input
            .get("process")
            .filter(|p| p.is_object())
            .cloned()
            .unwrap_or_else(|| json!({}));
        if named.get("process_id").is_none_or(Value::is_null) {
            named["process_id"] = json!(process_of(&run_id, 0));
        }
        let mut next = self.next_process;
        let mut p = crate::versioning::process(
            self.store.as_mut(),
            Some(&named),
            "job",
            &mut next,
            &self.principal,
        )?;
        self.next_process = next;
        p.explicit = true;
        crate::versioning::record(self.store.as_mut(), &p, "running", None, 0)?;
        let earlier = self.rules.hits.replace(Hits::default());
        let mut merged = true;
        let out = self.rule_tests_run(
            input,
            source.as_deref(),
            &target,
            &run_id,
            &p.id,
            &mut merged,
        );
        let hits = std::mem::replace(&mut self.rules.hits, earlier).unwrap_or_default();
        self.simulation = None;
        let dropped = self.drop_test_timers(&run_id);
        let report = out.and_then(|(base, items)| {
            dropped?;
            let coverage = self.rule_coverage(&base, &hits)?;
            Ok((base, items, coverage))
        });
        let (base, items, coverage) = match report {
            Ok(x) => x,
            Err(e) => {
                crate::versioning::record(self.store.as_mut(), &p, "failed", None, 0)?;
                return Err(e);
            }
        };
        crate::versioning::record(self.store.as_mut(), &p, "committed", None, 0)?;
        let passed = items.iter().filter(|t| t["passed"] == json!(true)).count();
        // `branch` is the branch the run is about (STD-LGS-047); `base` is where the tests
        // ran: the branch itself, or the sandbox with the merged state
        let mut report = json!({"run_id": run_id, "process_id": p.id, "branch": target,
            "base": base, "tests": items, "passed": passed, "coverage": coverage});
        report["failed"] = json!(report["tests"].as_array().map_or(0, Vec::len) - passed);
        if let Some(src) = source {
            report["source"] = json!(src);
            report["target"] = json!(target);
            if !merged {
                report["merged"] = json!(false);
            }
        }
        Ok(report)
    }

    /// The base of a run and the results of its tests.
    fn rule_tests_run(
        &mut self,
        input: &Value,
        source: Option<&str>,
        target: &str,
        run_id: &str,
        job: &str,
        merged_out: &mut bool,
    ) -> Result<(String, Vec<Value>), BpaError> {
        // the merged state of a source and a target: a sandbox made from the target with
        // the source merged into it
        let base = match source {
            None => target.to_string(),
            Some(src) => {
                let base = sandbox_branch(run_id, 0);
                self.other("create_branch", &json!({"name": base, "from": target}))?;
                let mut merge = json!({"source": src, "target": base});
                if let Some(r) = input.get("resolutions").filter(|r| !r.is_null()) {
                    merge["resolutions"] = r.clone();
                }
                // the merge of a run is a trial: it is not gated itself
                let earlier = std::mem::replace(&mut self.rule_test_trial, true);
                let merged = self.merge(&merge);
                self.rule_test_trial = earlier;
                *merged_out = merged?["merged"] != json!(false);
                base
            }
        };
        let only: Option<BTreeSet<String>> =
            input.get("tests").filter(|t| t.is_array()).map(name_set);
        let rules: Option<BTreeSet<String>> =
            input.get("rules").filter(|t| t.is_array()).map(name_set);
        let classes = test_classes(&self.registry);
        let tests = self.objects_below(&base, &classes, false)?;
        let mut items = Vec::new();
        for (n, (oid, o)) in tests.iter().enumerate() {
            let body = self.store.version(&o.head)?["body"].clone();
            if only.as_ref().is_some_and(|t| !t.contains(oid))
                || rules
                    .as_ref()
                    .is_some_and(|r| name_set(&body["rules"]).is_disjoint(r))
            {
                continue;
            }
            items.push(self.rule_test_one(&base, run_id, n + 1, job, oid, &body)?);
        }
        Ok((base, items))
    }

    /// Run one test; a failure of its evaluation is its result, a storage failure an error.
    fn rule_test_one(
        &mut self,
        base: &str,
        run_id: &str,
        n: usize,
        job: &str,
        oid: &str,
        body: &Value,
    ) -> Result<Value, BpaError> {
        let kind = s(body, "kind").unwrap_or_default().to_string();
        let expect = body.get("expect").cloned().unwrap_or_else(|| json!({}));
        let mut item = json!({"test": oid, "name": body["name"], "kind": kind,
            "rules": body["rules"], "expected": expect});
        let mut branch = None;
        let evaluated = self.rule_test_eval(base, run_id, n, job, body, &kind, &mut branch);
        self.simulation = None;
        if let Some(b) = branch {
            item["branch"] = json!(b);
        }
        let passed = match evaluated {
            Err(e) if e.code.starts_with("NOD.") => return Err(e),
            Err(e) => {
                let met = s(&expect, "error") == Some(e.code);
                let mut error = json!({"code": e.code});
                if !e.message.is_empty() {
                    error["message"] = json!(e.message);
                }
                if let Some(d) = &e.details {
                    error["details"] = d.clone();
                }
                item["error"] = error;
                met
            }
            Ok(actual) => {
                let met = expect.get("error").is_none_or(Value::is_null)
                    && compare(&kind, &expect, &actual);
                item["actual"] = actual;
                met
            }
        };
        item["passed"] = json!(passed);
        Ok(item)
    }

    /// Evaluate a test: the actual outcome in the members its kind compares. `branch` is
    /// set to the sandbox of the test when it got one.
    #[allow(clippy::too_many_arguments)]
    fn rule_test_eval(
        &mut self,
        base: &str,
        run_id: &str,
        n: usize,
        job: &str,
        body: &Value,
        kind: &str,
        branch: &mut Option<String>,
    ) -> Result<Value, BpaError> {
        let given = body.get("given").cloned().unwrap_or_else(|| json!({}));
        let mut fixtures: Vec<Value> = given["fixtures"].as_array().cloned().unwrap_or_default();
        // a hypothetical object is created on the sandbox of the test; a validation test
        // previews its creation instead
        let hypothetical = given.get("object").filter(|o| o.is_object());
        let hypo_id = crate::tasks::derived_id("rule-test-object", &format!("{run_id}:{n}"));
        let hypo_change = hypothetical.map(|h| {
            json!({"op": "create", "object_id": hypo_id, "class": h["class"],
                "slug": s(h, "slug").map(str::to_string)
                    .unwrap_or_else(|| format!("t-{}", hypo_id.replace('-', ""))),
                "body": h.get("body").cloned().unwrap_or_else(|| json!({}))})
        });
        if kind != "validation"
            && let Some(c) = &hypo_change
        {
            fixtures.push(c.clone());
        }
        let on = if fixtures.is_empty() && kind != CALL_KIND {
            base.to_string()
        } else {
            let sandbox = sandbox_branch(run_id, n);
            self.other("create_branch", &json!({"name": sandbox, "from": base}))?;
            *branch = Some(sandbox.clone());
            if !fixtures.is_empty() {
                // a commit with message and reason, as the strict audit level asks
                self.commit(&json!({"branch": sandbox, "changes": fixtures,
                    "process": {"message": "fixtures of a rule test",
                        "reason": format!("rule test {}", s(body, "name").unwrap_or_default())}}))?;
            }
            sandbox
        };
        // the object the test is about
        let object = match (given.get("object"), hypothetical) {
            (_, Some(_)) => Some(hypo_id.clone()),
            (Some(Value::String(name)), None) => Some(
                self.test_object(&on, name)?
                    .ok_or_else(|| BpaError::new("IAM.NOT_FOUND", "unknown object"))?,
            ),
            _ => None,
        };
        let need_object = || {
            object.clone().ok_or_else(|| {
                BpaError::new("MODEL.DECLARATION_INCOMPLETE", "the test names its object")
            })
        };
        let mut read = json!({"branch": on});
        for k in ["ctx", "asof", "params", "port", "inputs"] {
            if let Some(v) = given.get(k).filter(|v| !v.is_null()) {
                read[k] = v.clone();
            }
        }
        match kind {
            "declarations" => {
                read["object_id"] = json!(need_object()?);
                let r = self.cascade(&read)?;
                let mut properties = Map::new();
                for p in body["expect"]["properties"]
                    .as_object()
                    .map(|m| m.keys())
                    .into_iter()
                    .flatten()
                {
                    properties.insert(p.clone(), r["properties"][p].clone());
                }
                Ok(json!({"properties": properties}))
            }
            "decision" => {
                read["object_id"] = json!(need_object()?);
                let r = self.decide(&read)?;
                Ok(json!({"outcome": r["outcome"],
                    "steps": r.get("steps").cloned().unwrap_or_else(|| json!([])),
                    "explanations": r["explanations"]}))
            }
            "validation" => {
                let changes = match (given.get("changes").filter(|c| c.is_array()), hypo_change) {
                    (Some(c), _) => c.clone(),
                    (None, Some(c)) => json!([c]),
                    (None, None) => {
                        return Err(BpaError::new(
                            "MODEL.DECLARATION_INCOMPLETE",
                            "a validation test gives changes or an object",
                        ));
                    }
                };
                let r = self.validate(&json!({"branch": on, "changes": changes}))?;
                let names = |k: &str| -> Vec<Value> {
                    name_set(&r[k]).into_iter().map(Value::String).collect()
                };
                let violations = names("violations");
                Ok(
                    json!({"valid": violations.is_empty(), "violations": violations,
                    "warnings": names("warnings")}),
                )
            }
            "table" => {
                read["table"] = match given.get("table").filter(|t| !t.is_null()) {
                    Some(t) => t.clone(),
                    None => body["rules"][0].clone(),
                };
                self.decide_table(&read)
            }
            CALL_KIND => self.rule_test_call(&on, run_id, n, job, &given, need_object()?),
            _ => Err(invalid(format!(
                "kind is one of {}, {CALL_KIND}",
                KINDS.join(", ")
            ))),
        }
    }

    /// The port call of a `call` test, as a simulation re-runs a historical call: in the
    /// `simulation` profile on the sandbox of the test, as a child of the run, with the
    /// responses the test gives as the recorded ones. A call that fails is the outcome
    /// `failed`; the test names the code it expects in `expect.error`.
    fn rule_test_call(
        &mut self,
        on: &str,
        run_id: &str,
        n: usize,
        job: &str,
        given: &Value,
        object: String,
    ) -> Result<Value, BpaError> {
        let mut ctx = given
            .get("ctx")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        ctx.insert("profile".into(), json!("simulation"));
        let mut process = json!({"process_id": process_of(run_id, n), "parent_process": job,
            "trigger": {"type": "job", "ref": job}});
        if let Some(who) = s(given, "principal") {
            process["initiator"] = json!(who);
        }
        let inv = json!({"branch": on, "target": object,
            "port": given.get("port").cloned().unwrap_or(Value::Null),
            "params": given.get("params").cloned().unwrap_or_else(|| json!({})),
            "ctx": ctx, "process": process});
        let mut records = Vec::new();
        for r in given["responses"].as_array().into_iter().flatten() {
            records.push(json!({"instruction": r["instruction"],
                "args_hash": content_id("ubos.chunk.v1", r.get("args").unwrap_or(&Value::Null))?,
                "result": r["result"]}));
        }
        self.simulation = Some(Recorded { records });
        let out = self.execute(&inv);
        self.simulation = None;
        let out = out?;
        Ok(
            json!({"outcome": "committed", "result": out.get("result").cloned().unwrap_or(Value::Null)}),
        )
    }

    /// Remove the timers the commits on the sandbox branches of a run wrote: no event is
    /// released for a test.
    fn drop_test_timers(&mut self, run_id: &str) -> Result<(), BpaError> {
        let prefix = format!("sandbox/test-{run_id}-");
        let ids: Vec<String> = self
            .store
            .timers()?
            .iter()
            .filter(|t| t["key"][0].as_str().is_some_and(|b| b.starts_with(&prefix)))
            .filter_map(|t| s(t, "id").map(str::to_string))
            .collect();
        if ids.is_empty() {
            return Ok(());
        }
        self.store.remove_timers(&ids)
    }

    /// The coverage of a run over the rules of its base (FR-RULE-083).
    fn rule_coverage(&mut self, base: &str, hits: &Hits) -> Result<Value, BpaError> {
        // the tests attached to each rule
        let mut attached: BTreeMap<String, u64> = BTreeMap::new();
        let classes = test_classes(&self.registry);
        for o in self.objects_below(base, &classes, false)?.values() {
            for r in name_set(&self.store.version(&o.head)?["body"]["rules"]) {
                *attached.entry(r).or_default() += 1;
            }
        }
        let mut total: BTreeMap<&str, (u64, u64)> = BTreeMap::new();
        let mut count = |k: &'static str, all: u64, hit: u64| {
            let e = total.entry(k).or_default();
            e.0 += all;
            e.1 += hit;
        };
        // the versions in the timelines of the live sheets and tables
        let mut listing = |e: &mut Engine,
                           root: &str,
                           member: &str,
                           seen: &BTreeSet<(String, usize)>,
                           unit: &'static str,
                           whole: &'static str|
         -> Result<Vec<Value>, BpaError> {
            let mut out = Vec::new();
            let objects: BTreeMap<String, ObjectState> = e.objects_below(base, &[root], false)?;
            for (oid, o) in &objects {
                if root == SHEET_CLASS && o.class == "PropertyDecl" {
                    continue;
                }
                let mut done = BTreeSet::new();
                let mut any = false;
                for seg in &o.timeline {
                    if !done.insert(seg.version.clone()) {
                        continue;
                    }
                    let v = e.store.version(&seg.version)?;
                    if v["tombstone"] == json!(true) {
                        continue;
                    }
                    let b = &v["body"];
                    let n = match member {
                        "blocks" => b["ast"]["blocks"].as_array().map_or(0, Vec::len),
                        _ => b[member].as_array().map_or(0, Vec::len),
                    };
                    let hit: Vec<usize> = (0..n)
                        .filter(|i| seen.contains(&(seg.version.clone(), *i)))
                        .collect();
                    let uncovered: Vec<usize> = (0..n).filter(|i| !hit.contains(i)).collect();
                    count(unit, n as u64, hit.len() as u64);
                    any |= !hit.is_empty();
                    let mut item = json!({"object_id": oid, "name": b["name"],
                        "version": seg.version, "valid_from": seg.from,
                        "hit": hit, "uncovered": uncovered,
                        "tests": attached.get(oid).copied().unwrap_or(0)});
                    item[member] = json!(n);
                    out.push(item);
                }
                count(whole, 1, u64::from(any));
            }
            Ok(out)
        };
        let sheets = listing(
            self,
            SHEET_CLASS,
            "blocks",
            &hits.blocks,
            "blocks",
            "sheets",
        )?;
        let tables = listing(self, TABLE_CLASS, "rows", &hits.rows, "rows", "tables")?;
        let mut attachments = Vec::new();
        {
            for (oid, o) in self.objects_below(base, &[ATTACHMENT_CLASS], true)? {
                let Some(first) = o.timeline.first() else {
                    continue;
                };
                let hit = o
                    .timeline
                    .iter()
                    .any(|x| hits.attachments.contains(&x.version));
                let rule = self.store.version(&first.version)?["body"]["rule"].clone();
                count("attachments", 1, u64::from(hit));
                attachments.push(json!({"object_id": oid, "rule": rule, "hit": hit,
                    "tests": attached.get(&oid).copied().unwrap_or(0)}));
            }
        }
        // the validations classes declare: hit when evaluated on the class or on one below
        let mut validations = Vec::new();
        for c in self.registry.classes() {
            // a class lists the validations of its parents with its own
            let inherited: BTreeSet<&str> = c
                .linearization
                .get(1)
                .and_then(|p| self.registry.class(p).ok())
                .map(|p| p.validations.iter().filter_map(|v| s(v, "name")).collect())
                .unwrap_or_default();
            for v in &c.validations {
                let name = s(v, "name").unwrap_or_default();
                if inherited.contains(name) {
                    continue;
                }
                let hit = hits.validations.iter().any(|(class, n)| {
                    n == name
                        && self
                            .registry
                            .class(class)
                            .is_ok_and(|k| k.linearization.contains(&c.name))
                });
                count("validations", 1, u64::from(hit));
                validations.push(json!({"class": c.name, "name": name, "hit": hit}));
            }
        }
        let summary: Map<String, Value> = total
            .iter()
            .map(|(k, (all, hit))| ((*k).to_string(), json!({"total": all, "hit": hit})))
            .collect();
        Ok(
            json!({"sheets": sheets, "tables": tables, "attachments": attachments,
            "validations": validations, "summary": summary}),
        )
    }
}

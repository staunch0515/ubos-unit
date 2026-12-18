//! Decision tables in the kernel (STD-LGS-040, STD-ISA-053; DSN-DVM-722, -723; FR-RULE-041
//! …043; PH-2 step 5a, DEC-103): a table is an object of the genesis class `DecisionTable`
//! (or of a class below it), evaluated in its version valid at `asof`. The pure engine is
//! `ubos_rules::table`; here are the resolution of a table reference to a version at the
//! coordinates of a read, the declaration check of a commit, and the adapter operation
//! `decide_table`. The versions a process evaluates through `run.decision` are listed in
//! the `tables` member of the rule binding of its commit (`ubos_flow::Flow::tables`).

use crate::stateful::Engine;
use serde_json::{Value, json};
use std::sync::Arc;
use ubos_model::Registry;
use ubos_rules::{DecisionTable, TABLE_CLASS};
use ubos_types::BpaError;
use ubos_version::{ObjectState, Repo, Tx};

/// A decision table in one of its versions: what an evaluation, an attachment or a
/// simulation refers to.
#[derive(Debug, Clone)]
pub struct TableVersion {
    /// The table object.
    pub object_id: String,
    /// The version hash, as listed in `rule_binding.tables`.
    pub version: String,
    /// The start of the valid-time segment of the version.
    pub valid_from: String,
    /// The compiled table.
    pub table: Arc<DecisionTable>,
    /// The version of the attachment in force the version was taken through, for an
    /// attached table (PH-2 step 5b, `crate::attachments`).
    pub attachment: Option<String>,
}

/// True for the class of decision tables and the classes below it.
pub fn is_table_class(reg: &Registry, class: &str) -> bool {
    class == TABLE_CLASS
        || reg
            .class(class)
            .is_ok_and(|c| c.linearization.iter().any(|l| l == TABLE_CLASS))
}

fn not_found() -> BpaError {
    BpaError::new("IAM.NOT_FOUND", "unknown decision table")
}

/// The declaration check of the decision tables a commit writes (DSN-DVM-722): a version
/// whose members are not those of `DAT-DecisionTable`, or whose condition cells are not L1
/// expressions over its inputs, fails the commit; the gaps and the overlaps its hit policy
/// forbids (FR-RULE-042) are returned as warnings with their counter-examples, as is a
/// failure of the authoring check itself.
pub(crate) fn check_written(
    repo: &mut Repo<'_>,
    tx: &Tx,
    written: &[(String, String)],
) -> Result<Vec<Value>, BpaError> {
    let mut warnings = Vec::new();
    for (oid, vh) in written {
        if !tx
            .state
            .objects
            .get(oid)
            .is_some_and(|o| is_table_class(repo.reg, &o.class))
        {
            continue;
        }
        let v = repo.version_in(tx, vh)?;
        if v["tombstone"] == json!(true) {
            continue;
        }
        let table = DecisionTable::compile(&v["body"])?;
        table.check_cells()?;
        let name = v["body"]["name"].clone();
        // a condition that fails on a representative value (a division by zero, say) does
        // not fail the commit: the table stays unchecked, with the failure as a warning
        let check = match table.check() {
            Ok(c) => c,
            Err(e) => {
                let mut w = json!({
                    "code": e.code, "object_id": oid, "name": name, "severity": "warning",
                    "message": "the authoring check of the table failed",
                });
                let details = json!(e.details);
                if !details.is_null() {
                    w["details"] = details;
                }
                warnings.push(w);
                continue;
            }
        };
        if !check.gaps.is_empty() {
            warnings.push(json!({
                "code": "RULE.NO_MATCH", "object_id": oid, "name": name, "severity": "warning",
                "message": "no row matches some input combinations",
                "details": {"gaps": check.gaps},
            }));
        }
        if !check.overlaps.is_empty() {
            warnings.push(json!({
                "code": "RULE.MULTIPLE_MATCH", "object_id": oid, "name": name, "severity": "warning",
                "message": "several rows match some input combinations against the hit policy",
                "details": {"overlaps": check.to_json()["overlaps"]},
            }));
        }
    }
    Ok(warnings)
}

impl Engine {
    /// The table object a reference names — an object identifier or a canonical URI — at
    /// the coordinates of a read (`branch` with `time`, `commit`, `tag` or `tx_time`).
    fn table_object(
        &mut self,
        branch: &str,
        input: &Value,
        table: &Value,
    ) -> Result<(String, ObjectState), BpaError> {
        let Some(text) = table.as_str() else {
            return Err(not_found());
        };
        let found = if text.starts_with("ubos://") {
            let p = ubos_types::addr::parse_uri(table)?;
            let member = |k: &str| p.get(k).and_then(Value::as_str).unwrap_or_default();
            if member("tenant") != self.store.authority() || p.get("vae").is_some() {
                return Err(not_found());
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
            .filter(|(_, o)| is_table_class(&self.registry, &o.class))
            .ok_or_else(not_found)
    }

    /// The version of a decision table valid at `asof` (default: today) at the coordinates
    /// of a read, compiled (cached by version hash). An unknown table is `IAM.NOT_FOUND`;
    /// a table without a version at `asof` is `QRY.NOT_FOUND_AT_TIME`.
    pub fn table_version(
        &mut self,
        branch: &str,
        input: &Value,
        table: &Value,
        asof: Option<&str>,
    ) -> Result<TableVersion, BpaError> {
        let (object_id, o) = self.table_object(branch, input, table)?;
        let asof = asof.map(str::to_string).unwrap_or_else(|| self.today());
        // FR-RULE-061…063 (PH-2 step 5b): an attached table is evaluated through the
        // attachment in force at `asof` for the VAE and the kind of the branch
        let attached = self.attachments_at(branch, input)?;
        let ctx = if attached.is_empty() {
            serde_json::Map::new()
        } else {
            self.attachment_ctx(branch, input)?
        };
        let choice = crate::attachments::table_choice(
            &mut Repo::new(self.store.as_mut(), &self.registry),
            None,
            &attached,
            &object_id,
            &o,
            &asof,
            &ctx,
        )?;
        let table = self.compiled_table(&choice.version)?;
        Ok(TableVersion {
            object_id,
            version: choice.version,
            valid_from: choice.valid_from,
            table,
            attachment: choice.attachment,
        })
    }

    /// The compiled table of a version hash (cached; DSN-DVM-722).
    pub fn compiled_table(&mut self, version: &str) -> Result<Arc<DecisionTable>, BpaError> {
        let (store, registry) = (self.store.as_mut(), &self.registry);
        self.rules.tables.table(version, || {
            Ok(Repo::new(store, registry).version(version)?["body"].clone())
        })
    }

    /// `decide_table {branch, table, inputs, asof?}` → `{outputs, rows}` (STD-LGS-040,
    /// STD-CONF-005): evaluate a decision table in its version valid at `asof` (default:
    /// today).
    pub fn decide_table(&mut self, input: &Value) -> Result<Value, BpaError> {
        let branch = input
            .get("branch")
            .and_then(Value::as_str)
            .unwrap_or("main")
            .to_string();
        let asof = input.get("asof").and_then(Value::as_str);
        let tv = self.table_version(
            &branch,
            input,
            input.get("table").unwrap_or(&Value::Null),
            asof,
        )?;
        let decision = tv
            .table
            .evaluate(input.get("inputs").unwrap_or(&Value::Null))?;
        // rule coverage (FR-RULE-083): the rows that decided
        if let Some(h) = self.rules.hits.as_mut() {
            h.rows
                .extend(decision.rows.iter().map(|r| (tv.version.clone(), *r)));
            h.attachments.extend(tv.attachment.iter().cloned());
        }
        Ok(decision.to_json())
    }
}

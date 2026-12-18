//! The L1 function `decide` (STD-LGS-040 and STD-LGS-045, BPA 1.0-rc10; DSN-DVM-722):
//! where an evaluation has a state — the guards of ports and transitions and the computed
//! declarations of sheets — `decide(table, v…)` gives the outputs of the decision table a
//! canonical URI names, in its version valid at the `asof` of the evaluation, for
//! positional inputs in the order the table declares them.
//!
//! [`Deciding`] is the reference data of such an evaluation
//! (`ubos_expr::with_reference`): it holds the decision tables of the state by canonical
//! URI, each resolved to its version at `asof` — through the attachment in force when the
//! table is attached (`crate::attachments::table_choice`) — and compiled. The calendars
//! and rates of the coordinate stay available through the snapshot it wraps. The versions
//! an evaluation consulted are taken with [`Deciding::take_used`]; the kernel adds them to
//! the `tables` (and the attachments to the `attachments`) of the rule binding of the
//! commit.
//!
//! A state that is read in part (a process, a cascade on the index path, a partial
//! transaction) resolves the tables whose URI the expression text holds as a literal
//! ([`literal_uris`]); a state held whole also offers every table in it.

use crate::attachments::{Attached, table_choice};
use crate::money::Snapshot;
use crate::relations::uri_of;
use crate::sheets::version_of;
use serde_json::{Map, Value, json};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;
use ubos_expr::{ReferenceData, Ty, Val};
use ubos_rules::table::{Aggregator, TableCache};
use ubos_rules::{Cache, DecisionTable};
use ubos_types::BpaError;
use ubos_types::error::invalid;
use ubos_version::{ObjectState, Repo, Tx};

struct Entry {
    version: String,
    attachment: Option<String>,
    table: Arc<DecisionTable>,
}

/// One consultation: the table version, the attachment it was taken through and the rows
/// that decided.
pub(crate) struct Used {
    pub version: String,
    pub attachment: Option<String>,
    pub rows: Vec<usize>,
}

/// The decision tables of a state at a coordinate, by canonical URI (module documentation).
#[derive(Default)]
pub(crate) struct Deciding {
    tables: BTreeMap<String, Result<Entry, BpaError>>,
    used: RefCell<Vec<Used>>,
    inner: Option<Rc<Snapshot>>,
}

/// The `(class, slug)` of every canonical URI of `authority` a text holds as a string
/// literal.
pub(crate) fn literal_uris(text: &str, authority: &str) -> Vec<(String, String)> {
    let prefix = format!("\"ubos://{authority}/");
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(i) = rest.find(&prefix) {
        rest = &rest[i + prefix.len()..];
        let Some(end) = rest.find('"') else { break };
        let mut parts = rest[..end].split('/');
        if let (Some(class), Some(slug), None) = (parts.next(), parts.next(), parts.next()) {
            let item = (class.to_string(), slug.to_string());
            if !out.contains(&item) {
                out.push(item);
            }
        }
        rest = &rest[end..];
    }
    out
}

impl Deciding {
    /// The tables `objects` (decision table objects of the state) resolved at `asof` for
    /// the context `ctx`; `attached` are the rule attachments of the state.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn build(
        repo: &mut Repo<'_>,
        tx: Option<&Tx>,
        cache: &mut TableCache,
        objects: &[(String, ObjectState)],
        attached: &Attached,
        asof: &str,
        ctx: &Map<String, Value>,
        inner: Option<Rc<Snapshot>>,
    ) -> Result<Deciding, BpaError> {
        let authority = repo.store.authority();
        let mut tables = BTreeMap::new();
        for (oid, o) in objects {
            if !crate::tables::is_table_class(repo.reg, &o.class) {
                continue;
            }
            let entry = match table_choice(repo, tx, attached, oid, o, asof, ctx) {
                Err(e) => Err(e),
                Ok(choice) => {
                    let body = version_of(repo, tx, &choice.version)?["body"].clone();
                    cache
                        .table(&choice.version, || Ok(body))
                        .map(|table| Entry {
                            version: choice.version,
                            attachment: choice.attachment,
                            table,
                        })
                }
            };
            tables.insert(uri_of(&authority, &o.class, &o.slug), entry);
        }
        Ok(Deciding {
            tables,
            used: RefCell::new(Vec::new()),
            inner,
        })
    }

    /// The consultations since the last call.
    pub(crate) fn take_used(&self) -> Vec<Used> {
        std::mem::take(&mut *self.used.borrow_mut())
    }

    /// Record the consultations since the last call in the rule cache: the versions for
    /// the rule binding of the commit in progress and, during a rule-test run, the rows
    /// for the coverage. Returns the versions (attachments marked) for a process to keep.
    pub(crate) fn settle(&self, cache: &mut Cache) -> Vec<String> {
        let mut out = Vec::new();
        for u in self.take_used() {
            if let Some(h) = cache.hits.as_mut() {
                h.rows
                    .extend(u.rows.iter().map(|r| (u.version.clone(), *r)));
                h.attachments.extend(u.attachment.iter().cloned());
            }
            out.push(u.version);
            out.extend(u.attachment.as_deref().map(crate::attachments::mark));
        }
        cache.consulted.extend(out.iter().cloned());
        out
    }
}

fn output_type(table: &DecisionTable) -> Ty {
    let custom = BTreeMap::new();
    Ty::Obj(
        table
            .outputs
            .iter()
            .map(|c| {
                let decl = json!({"type": c.type_name, "constraints": c.constraints});
                (c.name.clone(), ubos_expr::field_type(&decl, &custom))
            })
            .collect(),
    )
}

impl ReferenceData for Deciding {
    fn calendar(&self, name: &str) -> Result<Option<Value>, BpaError> {
        match &self.inner {
            Some(s) => s.calendar(name),
            None => Ok(None),
        }
    }

    fn rate(&self, rate_ref: &str) -> Result<Option<Value>, BpaError> {
        match &self.inner {
            Some(s) => s.rate(rate_ref),
            None => Ok(None),
        }
    }

    fn decide(
        &self,
        table: &Val,
        inputs: &[Value],
        rows: &mut dyn FnMut(u64),
    ) -> Result<Option<(Value, Ty)>, BpaError> {
        let uri = match table {
            Val::Text(t) if t.starts_with("ubos://") => t,
            _ => return Err(invalid("decide names its table by a canonical URI")),
        };
        let e = match self.tables.get(uri) {
            None => return Err(BpaError::new("IAM.NOT_FOUND", "unknown decision table")),
            Some(Err(e)) => return Err(e.clone()),
            Some(Ok(e)) => e,
        };
        rows(e.table.rows.len() as u64);
        if inputs.len() != e.table.inputs.len() {
            return Err(invalid(format!(
                "decide takes the {} inputs of the table",
                e.table.inputs.len()
            )));
        }
        let given: Map<String, Value> = e
            .table
            .inputs
            .iter()
            .zip(inputs)
            .map(|(c, v)| (c.name.clone(), v.clone()))
            .collect();
        let decision = e.table.evaluate(&Value::Object(given))?;
        self.used.borrow_mut().push(Used {
            version: e.version.clone(),
            attachment: e.attachment.clone(),
            rows: decision.rows.clone(),
        });
        let ty = if decision.outputs.is_array() {
            Ty::List(Box::new(output_type(&e.table)))
        } else if e.table.aggregator == Some(Aggregator::Count) {
            Ty::Obj(BTreeMap::from([("count".to_string(), Ty::Integer)]))
        } else {
            output_type(&e.table)
        };
        Ok(Some((decision.outputs, ty)))
    }
}

impl crate::stateful::Engine {
    /// The decision tables of a state at `asof` for the guards of a context: with `lazy`
    /// (`branch`, commit sequence) the tables and the attachments are read from the
    /// branch, else the state holds them. `inner` keeps the calendars and rates in reach.
    pub(crate) fn deciding_in(
        &mut self,
        st: &ubos_version::State,
        lazy: Option<(String, Option<u64>)>,
        asof: &str,
        ctx: &Map<String, Value>,
        inner: Option<Rc<Snapshot>>,
    ) -> Result<Rc<Deciding>, BpaError> {
        let reg = &self.registry;
        let mut repo = Repo::new(self.store.as_mut(), reg);
        let mut objects: BTreeMap<String, ObjectState> = st
            .objects
            .iter()
            .filter(|(_, o)| {
                crate::tables::is_table_class(reg, &o.class)
                    || o.class == crate::attachments::ATTACHMENT_CLASS
            })
            .map(|(id, o)| (id.clone(), o.clone()))
            .collect();
        if let Some((branch, Some(cseq))) = lazy {
            let mut classes = reg.subclasses(ubos_rules::TABLE_CLASS);
            if crate::attachments::declared(reg) {
                classes.push(crate::attachments::ATTACHMENT_CLASS.to_string());
            }
            for class in classes {
                for (id, o) in repo.objects_in(&branch, cseq, Some(&class))? {
                    objects.entry(id).or_insert(o);
                }
            }
        }
        let (attached, tables): (Vec<_>, Vec<_>) = objects
            .into_iter()
            .partition(|(_, o)| o.class == crate::attachments::ATTACHMENT_CLASS);
        Ok(Rc::new(Deciding::build(
            &mut repo,
            None,
            &mut self.rules.tables,
            &tables,
            &attached,
            asof,
            ctx,
            inner,
        )?))
    }
}

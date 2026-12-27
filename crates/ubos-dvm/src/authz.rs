//! Policy authorization in the kernel (PH-1 step 13b, DEC-073; DSN-DVM-801…807, 820):
//! the entity model of the registry and the compiled policy set of a branch, cached by
//! their hashes (DSN-DVM-803); the decision of a request with the decision log
//! (DSN-DVM-805); the checks of the `Policy` objects a commit writes; the host-facing
//! enforcement points (`commit`, `read`, `query` and `merge` with a `principal`); and
//! the adapter operations `authorize`, `decision_log` and `policy_schema`. The
//! instruction-level enforcement is the executor's (`execution.rs`, `permit`). Without a
//! policy set on the branch the kernel keeps the `grants` of STD-ISA-005, so the released
//! vectors stand; with one, anything not permitted is denied (FR-IAM-041).
//!
//! **The policy set of a branch** (STD-ISA-005 since 1.0-rc13, DEC-125 item 3). A
//! protected branch (`main`, `release`, `overlay`) is governed by the `Policy` objects at
//! its head. Every other branch is governed by the policy set of the protected line it
//! merges into, as that line is at the time of the request, and never by `Policy` objects
//! of its own ([`Engine::policy_line`]): a policy changes through the write policy of the
//! protected line.
//!
//! **Grants from the policy set** (PH-3 step 3, DEC-119 item 4; findings PK-12, DM-7,
//! LV-12; FR-PKG-032, FR-OPS-014). A host that restricts its principals sets
//! [`Cache::policy_access`]. Then the grants of a principal are what the policy set of the
//! branch gives it, computed for every request:
//!
//! * a protected line without an enabled policy has the empty policy set, which permits
//!   nothing — a principal without a grant is allowed nothing;
//! * the named permissions of the operations (`ubos_authz::PERMISSIONS`: `branch.merge`,
//!   `changeset.approve`, `buk.install`, `workflow.start`, …) are decided as actions on
//!   the branch the operation acts on ([`Engine::permitted`]); a `grants` list, when the
//!   host gives one (a scoped credential), narrows them further and never widens them;
//! * the decision context of an instruction carries where it runs: `origin`,
//!   `origin_port` and `origin_asset` (STD-LGS-020 since 1.0-rc12), so that the policies
//!   a Buk ships permit the reads and writes of its classes through its ports only.
//!
//! **The decisions of a page** (PH-3 part 7e, DEC-127 item 3; DSN-DVM-806, -820). The
//! principal, the action and the context of the decisions of one request are built once
//! (`ubos_authz::prepare`) and only the entity of the resource per row. Where no policy
//! that can apply to the objects of a class on the branch looks at the object
//! (`ubos_authz::Compiled::uniform`), the rows of that class in a query page are decided
//! once; otherwise row by row. The rows returned and the denials logged are the same.
//! The changes of a commit share the principal and the context in the same way
//! ([`Engine::enforce_commit`]).
//!
//! **A page refused before the scan** (PH-4 part 2d, DEC-138 item 4; DSN-DVM-820, -805).
//! Where the `where` of a query fixes, by equalities with literals, every attribute of
//! the row that the policies read (`ubos_query::fixed`, `ubos_authz::Compiled::reads`),
//! the rows the query can return are decided once on a row with the fixed values
//! (`ubos_authz::Prepared::decide_fixed`). If that is a denial for every class of the
//! query, no row is scanned, fetched or decided (`Engine::query`): the page is empty, as
//! after the decisions row by row, and one summary record stands for the denials of the
//! page. Anything else — a permitted decision, an attribute the query does not fix, a
//! policy the analysis does not read — leaves the query as it was.
//!
//! Without the setting (the conformance adapter, the `dev` preset with open access) the
//! named permissions are checked against `grants` alone, as STD-PKG-022 and STD-ISA-005
//! describe the adapter. The scenarios of a Buk (STD-PKG-003) run without access control
//! ([`Cache::suspended`]): a scenario declares no directory of principals, and the
//! sandbox of a trial is discarded.

use crate::stateful::Engine;
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::sync::Arc;
use ubos_authz::{Compiled, Decision, Model, Principal, Resource};
use ubos_model::Registry;
use ubos_types::{BpaError, content_id};
use ubos_version::{Repo, State, Tx};

fn s<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

/// The compiled policy engine state of an engine: the entity model of the current
/// registry and the policy sets by hash (DSN-DVM-803, DSN-DVM-806).
#[derive(Default)]
pub struct Cache {
    model: Option<(String, Arc<Model>)>,
    sets: HashMap<String, Arc<Compiled>>,
    /// Whether the grants of every principal are computed from the policy set (PH-3 step
    /// 3): a branch without policies permits nothing and the named permissions are
    /// decided by the policies. Set by a host; off in the conformance adapter.
    pub policy_access: bool,
    /// Set while the scenarios of a Buk run on their sandbox (STD-PKG-003): no policy is
    /// enforced there.
    pub(crate) suspended: bool,
    /// The origin of the instruction whose host-level read is being answered (the rows of
    /// a `search` in logic): `{origin, origin_port?, origin_asset}`, set by the executor
    /// for that call and added to its decision context.
    pub(crate) origin: Option<Value>,
    /// Decide every row of a query page on its own, also where no policy looks at the
    /// row (PH-3 part 7e, DEC-127 item 3; DSN-DVM-820) and where the page would be
    /// refused before the scan (PH-4 part 2d, DEC-138 item 4). The answers are the same
    /// either way, and so is the decision log but for the summary record of a page
    /// refused before the scan; the setting is for showing that, and only the tests set
    /// it ([`Cache::test_row_by_row`]; PH-3 part 7d, DEC-129 item 4).
    pub(crate) row_by_row: bool,
}

impl Cache {
    /// For tests only: decide every row of a query page on its own (`true`), or once
    /// per class where no policy looks at the row (`false`, the behaviour of a node). No
    /// host calls it; `crates/ubos-dvm/tests/policy_access.rs` compares the two.
    #[doc(hidden)]
    pub fn test_row_by_row(&mut self, on: bool) {
        self.row_by_row = on;
    }

    /// Forget the compiled state (the registry changed); the settings stay.
    pub fn clear(&mut self) {
        self.model = None;
        self.sets.clear();
    }
}

/// A policy set in force: the model and the compiled policies.
pub type PolicySet = (Arc<Model>, Arc<Compiled>);

/// The `(name, source)` of the live, enabled `Policy` objects among the given object
/// states.
fn policy_sources(
    repo: &mut Repo<'_>,
    objects: &[(String, ubos_version::ObjectState)],
) -> Result<Vec<(String, String)>, BpaError> {
    let mut out = Vec::new();
    for (_, o) in objects {
        if o.class != "Policy" {
            continue;
        }
        let v = repo.version(&o.head)?;
        if v["tombstone"] == json!(true) || v["body"].get("enabled") == Some(&json!(false)) {
            continue;
        }
        let name = s(&v["body"], "name").unwrap_or(&o.slug).to_string();
        let source = s(&v["body"], "source").unwrap_or_default().to_string();
        out.push((name, source));
    }
    out.sort();
    Ok(out)
}

/// The registry hash the model is keyed by.
fn registry_hash(reg: &Registry) -> Result<String, BpaError> {
    content_id("ubos.chunk.v1", &json!(reg.declarations()))
}

impl Engine {
    /// The entity model of the current registry (DSN-DVM-802), cached by its hash.
    pub(crate) fn authz_model(&mut self) -> Result<Arc<Model>, BpaError> {
        let h = registry_hash(&self.registry)?;
        if let Some((hash, m)) = &self.authz.model
            && *hash == h
        {
            return Ok(m.clone());
        }
        let m = Arc::new(ubos_authz::model_of(&self.registry)?);
        self.authz.model = Some((h, m.clone()));
        Ok(m)
    }

    fn compiled_for(
        &mut self,
        sources: Vec<(String, String)>,
    ) -> Result<Option<PolicySet>, BpaError> {
        if self.authz.suspended || (sources.is_empty() && !self.authz.policy_access) {
            return Ok(None);
        }
        let model = self.authz_model()?;
        let key = content_id(
            "ubos.chunk.v1",
            &json!({"schema": model.hash, "policies": sources}),
        )?;
        if let Some(c) = self.authz.sets.get(&key) {
            return Ok(Some((model, c.clone())));
        }
        let c = Arc::new(ubos_authz::compile(&model, &sources)?);
        self.authz.sets.insert(key, c.clone());
        Ok(Some((model, c)))
    }

    /// The protected line that governs a branch (STD-ISA-005 since 1.0-rc13, DEC-125 item
    /// 3): the branch itself when it is protected (`main`, `release`, `overlay`,
    /// STD-VER-012), else the protected line it merges into — the line it was made from,
    /// directly or through other branches that are not protected. A branch without such a
    /// line (none is made so) is governed by `main`.
    pub(crate) fn policy_line(&mut self, branch: &str) -> Result<String, BpaError> {
        let mut at = branch.to_string();
        // a chain of working branches is short; the bound only guards a damaged record
        for _ in 0..64 {
            if ubos_version::PROTECTED.contains(&ubos_version::branch_kind(&at)) {
                return Ok(at);
            }
            match Repo::new(self.store.as_mut(), &self.registry).branch_source(&at)? {
                Some(source) if source != at => at = source,
                _ => break,
            }
        }
        Ok("main".to_string())
    }

    /// The `Policy` objects at the head of a protected line.
    fn line_policies(
        &mut self,
        line: &str,
    ) -> Result<Vec<(String, ubos_version::ObjectState)>, BpaError> {
        let mut repo = Repo::new(self.store.as_mut(), &self.registry);
        let c = repo.ordinal(line, None)?;
        Ok(repo
            .objects_in(line, c, Some("Policy"))?
            .into_iter()
            .collect())
    }

    /// The policy set in force on a branch at an ordinal (`None` when no enabled policy
    /// governs it and the grants do not come from the policy set).
    ///
    /// A protected branch is governed by the `Policy` objects at its head, which change
    /// through its write policy. A branch that is not protected is governed by the policy
    /// set of the protected line it merges into ([`Engine::policy_line`]), as that line is
    /// now, and never by `Policy` objects of its own (STD-ISA-005 since 1.0-rc13): a
    /// policy written on a working branch takes effect when an approved change set merges
    /// it into the line, so a working branch can neither give itself rights nor be left
    /// without any. Until PH-3 step 7 a branch read its own policies and fell back to
    /// `main` when it held none (step 6b, DEC-124).
    pub(crate) fn policy_set_at(
        &mut self,
        branch: &str,
        cseq: Option<u64>,
    ) -> Result<Option<PolicySet>, BpaError> {
        if self.authz.suspended {
            return Ok(None);
        }
        let line = self.policy_line(branch)?;
        let objects = if line == branch {
            let mut repo = Repo::new(self.store.as_mut(), &self.registry);
            let c = match cseq {
                Some(c) => c,
                None => repo.ordinal(branch, None)?,
            };
            repo.objects_in(branch, c, Some("Policy"))?
                .into_iter()
                .collect()
        } else {
            self.line_policies(&line)?
        };
        let sources = {
            let mut repo = Repo::new(self.store.as_mut(), &self.registry);
            policy_sources(&mut repo, &objects)?
        };
        self.compiled_for(sources)
    }

    /// The policy set in force in a materialised state of a branch: that of the state for
    /// a protected branch, that of its protected line for any other
    /// ([`Engine::policy_set_at`]).
    pub(crate) fn policy_set_in(
        &mut self,
        st: &State,
        branch: &str,
    ) -> Result<Option<PolicySet>, BpaError> {
        if self.authz.suspended {
            return Ok(None);
        }
        let line = self.policy_line(branch)?;
        let objects: Vec<(String, ubos_version::ObjectState)> = if line == branch {
            st.objects
                .iter()
                .filter(|(_, o)| o.class == "Policy")
                .map(|(id, o)| (id.clone(), o.clone()))
                .collect()
        } else {
            self.line_policies(&line)?
        };
        let sources = {
            let mut repo = Repo::new(self.store.as_mut(), &self.registry);
            policy_sources(&mut repo, &objects)?
        };
        self.compiled_for(sources)
    }

    /// Decide a request (DSN-DVM-801) and log a denial (DSN-DVM-805; allows of actions
    /// flagged sensitive come with the security log of step 13c).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn decide_access(
        &mut self,
        set: &PolicySet,
        branch: &str,
        principal: &Principal,
        action: &str,
        resource: &Resource,
        ctx: &Map<String, Value>,
        process: Option<&str>,
    ) -> Result<Decision, BpaError> {
        let vae = self.store.authority();
        let d = ubos_authz::authorize(&set.0, &set.1, principal, action, resource, &vae, ctx)?;
        self.log_denial(branch, principal, action, resource, &d, process)?;
        Ok(d)
    }

    /// Log a denial (DSN-DVM-805): the security log and the decision log.
    pub(crate) fn log_denial(
        &mut self,
        branch: &str,
        principal: &Principal,
        action: &str,
        resource: &Resource,
        d: &Decision,
        process: Option<&str>,
    ) -> Result<(), BpaError> {
        if !d.allow {
            let res = match resource {
                Resource::Vae => json!({"kind": "vae"}),
                Resource::Branch { name, .. } => json!({"kind": "branch", "branch": name}),
                Resource::Class { name } => json!({"kind": "class", "class": name}),
                Resource::Object { oid, class, .. } => {
                    json!({"kind": "object", "class": class, "object_id": oid})
                }
            };
            let mut rec = json!({"principal": principal.id, "action": action, "resource": res, "branch": branch,
                "outcome": "deny", "policies": d.policies, "at": self.now});
            if let Some(p) = process {
                rec["process_id"] = json!(p);
            }
            if !d.errors.is_empty() {
                rec["errors"] = json!(d.errors);
            }
            self.security_append("authz.deny", rec.clone())?;
            self.decision_log.push(rec);
        }
        Ok(())
    }

    /// The members of a host or adapter input that carry its principal context; an
    /// operation that commits on the caller's behalf forwards them to the commit, so the
    /// commit is authorized and recorded with the whole principal (finding R-2, DEC-098).
    pub(crate) const PRINCIPAL_CONTEXT: [&'static str; 7] = [
        "principal",
        "on_behalf_of",
        "principal_kind",
        "role",
        "roles",
        "auth_level",
        "channel",
    ];

    /// The principal of a host or adapter input (`principal`, `principal_kind`, `role`
    /// or `roles`, `auth_level`), or none when the input names no principal.
    pub(crate) fn principal_of(input: &Value) -> Option<Principal> {
        let id = s(input, "principal")?;
        Some(Principal {
            id: id.to_string(),
            kind: s(input, "principal_kind").unwrap_or("human").to_string(),
            // every role once (DEC-140 item 3): a host states the roles of a principal
            // that holds several as `roles`, the role of the context among them
            roles: ubos_proto::role_set(s(input, "role"), input.get("roles")),
            auth_level: s(input, "auth_level").map(str::to_string),
        })
    }

    /// The decision context of a host or adapter input.
    pub(crate) fn access_ctx(
        &mut self,
        input: &Value,
        branch: &str,
    ) -> Result<Map<String, Value>, BpaError> {
        let kind = self.branch_meta(branch)?.kind;
        let mut ctx = Map::new();
        ctx.insert(
            "principal_kind".into(),
            json!(s(input, "principal_kind").unwrap_or("human")),
        );
        ctx.insert(
            "channel".into(),
            json!(s(input, "channel").unwrap_or("api")),
        );
        ctx.insert("vae".into(), json!(self.store.authority()));
        ctx.insert("branch_kind".into(), json!(kind));
        for k in ["role", "auth_level"] {
            if let Some(v) = s(input, k) {
                ctx.insert(k.into(), json!(v));
            }
        }
        // never from the input: the executor names the origin of its own instruction
        if let Some(o) = self.authz.origin.as_ref().and_then(Value::as_object) {
            for (k, v) in o {
                ctx.insert(k.clone(), v.clone());
            }
        }
        Ok(ctx)
    }

    /// Whether the principal of a host or adapter input holds a named permission
    /// (`ubos_authz::PERMISSIONS`) on a branch (PH-3 step 3; findings PK-12, DM-7): the
    /// `grants` of the input, when it gives a list, must name it; and where the grants are
    /// computed from the policy set ([`Cache::policy_access`]) the policies of the branch
    /// must permit it as an action on the branch — an input without a principal holds
    /// nothing there. A denial by policy is in the decision log.
    pub(crate) fn permitted(
        &mut self,
        input: &Value,
        branch: &str,
        permission: &str,
    ) -> Result<bool, BpaError> {
        if let Some(g) = input.get("grants").and_then(Value::as_array)
            && !g.iter().any(|x| x.as_str() == Some(permission))
        {
            return Ok(false);
        }
        if !self.authz.policy_access || self.authz.suspended {
            return Ok(true);
        }
        let Some(principal) = Engine::principal_of(input) else {
            return Ok(false);
        };
        let Some(set) = self.policy_set_at(branch, None)? else {
            return Ok(false);
        };
        let ctx = self.access_ctx(input, branch)?;
        let res = Resource::Branch {
            name: branch.to_string(),
            kind: self.branch_meta(branch)?.kind,
        };
        Ok(self
            .decide_access(&set, branch, &principal, permission, &res, &ctx, None)?
            .allow)
    }

    /// Whether the principal of `input` may start an instance of the workflow definition
    /// `definition` (its object identifier and slug) on `branch` (PH-4 step 4, DEC-141
    /// item 1; finding X-1). `workflow.start` is a permission of the branch
    /// (STD-ISA-005, [`Engine::permitted`]), so a policy that grants it without naming a
    /// workflow would grant the start of every workflow of the branch. Where the grants
    /// are computed from the policy set, the decision therefore names the workflow, in two
    /// ways:
    ///
    /// * the context carries `workflow`, the slug of the definition, and
    ///   `workflow_package`, the package whose installation supplied the definition (none
    ///   for a definition the organisation wrote), so that a policy can permit the start
    ///   of one workflow;
    /// * **the grant a package ships covers the workflows of that package.** A `Policy`
    ///   object that the installation of a package supplied permits `workflow.start` only
    ///   for a definition the same package supplied; a policy no package supplied (one the
    ///   organisation wrote) permits what its text says. A start that only policies of
    ///   other packages permit is denied, and the denial names them.
    ///
    /// The packages are those of the installation records of the protected line that
    /// governs the branch ([`Engine::policy_line`]). A `grants` list narrows as before;
    /// without policy access the permission is that of [`Engine::permitted`].
    pub(crate) fn start_permitted(
        &mut self,
        input: &Value,
        branch: &str,
        definition: (&str, &str),
    ) -> Result<bool, BpaError> {
        const PERMISSION: &str = "workflow.start";
        if let Some(g) = input.get("grants").and_then(Value::as_array)
            && !g.iter().any(|x| x.as_str() == Some(PERMISSION))
        {
            return Ok(false);
        }
        if !self.authz.policy_access || self.authz.suspended {
            return Ok(true);
        }
        let Some(principal) = Engine::principal_of(input) else {
            return Ok(false);
        };
        let Some(set) = self.policy_set_at(branch, None)? else {
            return Ok(false);
        };
        // what each package supplied on the line: object identifier → package
        let line = self.policy_line(branch)?;
        let mut supplied: HashMap<String, String> = HashMap::new();
        for (name, (_, _, body)) in self.buk_records(&line)? {
            for it in body["items"].as_array().into_iter().flatten() {
                if let Some(oid) = s(it, "object_id") {
                    supplied.insert(oid.to_string(), name.clone());
                }
            }
        }
        let (oid, slug) = definition;
        let package = supplied.get(oid).cloned();
        let mut ctx = self.access_ctx(input, branch)?;
        ctx.insert("workflow".into(), json!(slug));
        if let Some(p) = &package {
            ctx.insert("workflow_package".into(), json!(p));
        }
        let res = Resource::Branch {
            name: branch.to_string(),
            kind: self.branch_meta(branch)?.kind,
        };
        let vae = self.store.authority();
        let mut d =
            ubos_authz::authorize(&set.0, &set.1, &principal, PERMISSION, &res, &vae, &ctx)?;
        if d.allow {
            // the packages of the policies that permitted it, by the name of the policy
            let mut owners: HashMap<String, Vec<Option<String>>> = HashMap::new();
            let policies = self.line_policies(&line)?;
            let mut repo = Repo::new(self.store.as_mut(), &self.registry);
            for (id, o) in &policies {
                let v = repo.version(&o.head)?;
                let name = s(&v["body"], "name").unwrap_or(&o.slug).to_string();
                owners
                    .entry(name)
                    .or_default()
                    .push(supplied.get(id).cloned());
            }
            let covers = |policy: &String| {
                owners
                    .get(policy)
                    .is_none_or(|o| o.iter().any(|p| p.is_none() || *p == package))
            };
            if !d.policies.iter().any(covers) {
                d.allow = false;
                d.errors.push(format!(
                    "the grant of a package covers the workflows of that package: {slug} is {}",
                    match &package {
                        Some(p) => format!("of {p}"),
                        None => "of no package".to_string(),
                    }
                ));
            }
        }
        self.log_denial(branch, &principal, PERMISSION, &res, &d, None)?;
        Ok(d.allow)
    }

    /// Whether the principal of `input` may read on `branch` what a request outside the
    /// object reads answers (PH-3 step 3): the entries, totals and projections of a
    /// ledger class — `read` on the class — or, without a class, the records of the
    /// branch itself (commits, processes, previews) — `read` on the branch. Decided only
    /// where grants are computed from the policy set.
    pub(crate) fn read_permitted(
        &mut self,
        input: &Value,
        branch: &str,
        class: Option<&str>,
    ) -> Result<bool, BpaError> {
        if !self.authz.policy_access || self.authz.suspended {
            return Ok(true);
        }
        let Some(principal) = Engine::principal_of(input) else {
            return Ok(false);
        };
        let Some(set) = self.policy_set_at(branch, None)? else {
            return Ok(false);
        };
        let ctx = self.access_ctx(input, branch)?;
        let res = match class {
            Some(name) => Resource::Class {
                name: name.to_string(),
            },
            None => Resource::Branch {
                name: branch.to_string(),
                kind: self.branch_meta(branch)?.kind,
            },
        };
        Ok(self
            .decide_access(&set, branch, &principal, "read", &res, &ctx, None)?
            .allow)
    }

    /// The object resource of an object state and its head version.
    pub(crate) fn object_resource(
        &mut self,
        branch: &str,
        oid: &str,
        o: &ubos_version::ObjectState,
        version: &Value,
    ) -> Result<Resource, BpaError> {
        let kind = self.branch_meta(branch)?.kind;
        let lineage = self.registry.class(&o.class)?.linearization.clone();
        Ok(Resource::Object {
            oid: oid.to_string(),
            class: o.class.clone(),
            lineage,
            branch: branch.to_string(),
            branch_kind: kind,
            slug: o.slug.clone(),
            state: s(version, "state").map(str::to_string),
            body: version["body"].as_object().cloned().unwrap_or_default(),
        })
    }

    /// Enforce an action of a host input on a resource: `IAM.NOT_FOUND` when the principal
    /// may not read the resource (DSN-DVM-804), `IAM.DENIED` otherwise; nothing when the
    /// branch has no policy set or the input names no principal.
    pub(crate) fn enforce(
        &mut self,
        set: &PolicySet,
        branch: &str,
        principal: &Principal,
        action: &str,
        resource: &Resource,
        ctx: &Map<String, Value>,
    ) -> Result<(), BpaError> {
        self.enforce_prepared(
            &mut HashMap::new(),
            set,
            branch,
            principal,
            action,
            resource,
            ctx,
        )
    }

    /// Decide a request with the prepared decisions of its action (PH-3 part 7e, DEC-127
    /// item 3; DSN-DVM-806): `prepared` holds, by action, what the decisions of one
    /// principal and context share, built at the first decision of the action. A denial
    /// is logged as [`Engine::decide_access`] logs it.
    #[allow(clippy::too_many_arguments)]
    fn decide_prepared<'a>(
        &mut self,
        prepared: &mut HashMap<String, ubos_authz::Prepared<'a>>,
        set: &'a PolicySet,
        branch: &str,
        principal: &Principal,
        action: &str,
        resource: &Resource,
        ctx: &Map<String, Value>,
    ) -> Result<Decision, BpaError> {
        if !prepared.contains_key(action) {
            let vae = self.store.authority();
            let p = ubos_authz::prepare(&set.0, &set.1, principal, action, &vae, ctx)?;
            prepared.insert(action.to_string(), p);
        }
        let d = prepared
            .get_mut(action)
            .expect("prepared above")
            .decide(resource)?;
        self.log_denial(branch, principal, action, resource, &d, None)?;
        Ok(d)
    }

    /// [`Engine::enforce`] for the decisions of one request, which share the principal
    /// and the context (the changes of a commit).
    #[allow(clippy::too_many_arguments)]
    fn enforce_prepared<'a>(
        &mut self,
        prepared: &mut HashMap<String, ubos_authz::Prepared<'a>>,
        set: &'a PolicySet,
        branch: &str,
        principal: &Principal,
        action: &str,
        resource: &Resource,
        ctx: &Map<String, Value>,
    ) -> Result<(), BpaError> {
        let d = self.decide_prepared(prepared, set, branch, principal, action, resource, ctx)?;
        if d.allow {
            return Ok(());
        }
        let read_actions = ["read", "read_history", "reflect", "explain"];
        if read_actions.contains(&action) {
            return Err(BpaError::new("IAM.NOT_FOUND", "not visible"));
        }
        let visible =
            self.decide_prepared(prepared, set, branch, principal, "read", resource, ctx)?;
        if !visible.allow {
            return Err(BpaError::new("IAM.NOT_FOUND", "not visible"));
        }
        Err(BpaError::with_details(
            "IAM.DENIED",
            json!({"action": action, "policies": d.policies}),
        ))
    }

    /// The commit of a host input (`principal` given): every change is authorized against
    /// its class or object and the branch (DSN-DVM-807) before anything is written.
    pub(crate) fn enforce_commit(&mut self, input: &Value, branch: &str) -> Result<(), BpaError> {
        let Some(principal) = Engine::principal_of(input) else {
            return Ok(());
        };
        let Some(set) = self.policy_set_at(branch, None)? else {
            return Ok(());
        };
        let mut ctx = self.access_ctx(input, branch)?;
        // STD-LGS-020 (1.0-rc12): a change given in a commit without logic
        ctx.insert("origin".into(), json!("commit"));
        let kind = self.branch_meta(branch)?.kind;
        let changes = input
            .get("changes")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        // the principal and the context are those of the commit: built once per action
        // (PH-3 part 7e, DEC-127 item 3)
        let mut prepared = HashMap::new();
        // the actions already permitted on the branch: the same decision for every change
        let mut on_branch_ok: Vec<&str> = Vec::new();
        for ch in &changes {
            let action = match s(ch, "op") {
                Some("create") => "create",
                Some("end") => "end",
                Some("append") => "append",
                Some("reverse" | "adjust") => "correct",
                _ => "update",
            };
            let resource = match s(ch, "object_id")
                .filter(|_| !matches!(s(ch, "op"), Some("create" | "append")))
            {
                Some(oid) => {
                    let mut repo = Repo::new(self.store.as_mut(), &self.registry);
                    let c = repo.ordinal(branch, None)?;
                    match repo.object_at(branch, Some(c), oid)? {
                        Some(o) => {
                            let v = repo.version(&o.head)?;
                            self.object_resource(branch, oid, &o, &v)?
                        }
                        None => Resource::Branch {
                            name: branch.to_string(),
                            kind: kind.clone(),
                        },
                    }
                }
                None => match s(ch, "class") {
                    Some(c) => Resource::Class {
                        name: c.to_string(),
                    },
                    None => Resource::Branch {
                        name: branch.to_string(),
                        kind: kind.clone(),
                    },
                },
            };
            self.enforce_prepared(
                &mut prepared,
                &set,
                branch,
                &principal,
                action,
                &resource,
                &ctx,
            )?;
            if on_branch_ok.contains(&action) {
                continue;
            }
            let on_branch = Resource::Branch {
                name: branch.to_string(),
                kind: kind.clone(),
            };
            self.enforce_prepared(
                &mut prepared,
                &set,
                branch,
                &principal,
                action,
                &on_branch,
                &ctx,
            )?;
            on_branch_ok.push(action);
        }
        Ok(())
    }

    /// The name of the policy [`Engine::ensure_admin_policy`] writes.
    pub const ADMIN_POLICY: &'static str = "administrators";

    /// Whether the principal of a host input holds a named permission on a branch
    /// ([`Engine::permitted`]), for the hosts' own routes.
    pub fn holds_permission(
        &mut self,
        input: &Value,
        branch: &str,
        permission: &str,
    ) -> Result<bool, BpaError> {
        self.permitted(input, branch, permission)
    }

    /// The first policy of a VAE whose grants come from the policy set (PH-3 step 3,
    /// FR-OPS-014): when `main` holds no `Policy` object at all — a VAE in which nobody
    /// could do anything, not even write the first policy — the policy `administrators`
    /// is written by the platform, as at bootstrap: the role `role` may do everything.
    /// The policy is an ordinary object: a change set narrows, disables or replaces it.
    /// Returns whether it was written.
    pub fn ensure_admin_policy(&mut self, role: &str) -> Result<bool, BpaError> {
        let any = |e: &mut Engine| -> Result<bool, BpaError> {
            let mut repo = Repo::new(e.store.as_mut(), &e.registry);
            let c = repo.ordinal("main", None)?;
            Ok(!repo.objects_in("main", c, Some("Policy"))?.is_empty())
        };
        if any(self)? {
            return Ok(false);
        }
        let source = format!(
            "permit(principal in UBOS::Role::{}, action, resource);",
            serde_json::to_string(role).unwrap_or_default()
        );
        let r = self.platform_policy(
            "0b005700-0000-4000-8000-000000000001",
            Self::ADMIN_POLICY,
            &source,
            "The administrators of the VAE may do everything (written at bootstrap; change it by a change set)",
        );
        match r {
            Ok(_) => Ok(true),
            // another handle of the VAE wrote it between the check and the commit (two
            // first openings at the same time): the policy is there
            Err(e) => match any(self) {
                Ok(true) => Ok(false),
                _ => Err(e),
            },
        }
    }

    /// Write a policy of the platform on `main`, as the kernel.
    fn platform_policy(
        &mut self,
        oid: &str,
        name: &str,
        source: &str,
        description: &str,
    ) -> Result<Value, BpaError> {
        let before = self.registry.packages.clone();
        self.registry.packages.applying = true;
        let r = self.commit(&json!({"branch": "main", "process": {"kind": "kernel"},
            "changes": [{"op": "create", "class": "Policy", "object_id": oid, "slug": name,
                "body": {"name": name, "source": source, "description": description}}]}));
        self.registry.packages.applying = before.applying;
        r
    }

    /// The name of the default policy of the work classes.
    pub const TASK_POLICY: &'static str = "task-workers";

    /// The default policy of the work classes (finding O-9 of PH-3 step 5; PH-3 step 6b,
    /// DEC-124): where the grants come from the policy set, every principal holds
    /// `task.work` — it may claim, release and complete tasks. Which task a principal may
    /// work is not the policy's to say: the kernel admits the assignee of the task, a
    /// member of its queue, the owner (`not_eligible` otherwise), so the assignment is
    /// the grant and the policy only opens the routes. Written once per VAE, also for a
    /// VAE that existed before (the record `policy:default:task-workers` of the settings
    /// says so): an organisation that ends or replaces the policy keeps its choice. The
    /// policy is an ordinary object: a change set narrows it to roles. Returns whether it
    /// was written.
    pub fn ensure_task_policy(&mut self) -> Result<bool, BpaError> {
        let key = format!("policy:default:{}", Self::TASK_POLICY);
        if self.store.meta(&key)?.is_some() {
            return Ok(false);
        }
        let source = "permit(principal, action == UBOS::Action::\"task.work\", resource);";
        let oid = "0b005700-0000-4000-8000-000000000002";
        let r = self.platform_policy(
            oid,
            Self::TASK_POLICY,
            source,
            "Every principal may work the tasks assigned to it: claim, release, complete (the kernel admits only the assignee of a task; written by the platform, change it by a change set)",
        );
        let written = match r {
            Ok(_) => true,
            // the organisation has a policy of this name: the default is not written
            Err(e) if matches!(e.code, "TXN.ALREADY_EXISTS" | "MODEL.KEY_CONFLICT") => false,
            // another handle of the VAE wrote it between the check and the commit
            Err(e) => {
                let mut repo = Repo::new(self.store.as_mut(), &self.registry);
                let c = repo.ordinal("main", None)?;
                if repo.object_at("main", Some(c), oid)?.is_none() {
                    return Err(e);
                }
                false
            }
        };
        self.store.put_meta(&key, &json!({"written": written}))?;
        Ok(written)
    }

    /// `authorize` (adapter operation, kernel-only): decide `{branch, principal, action,
    /// resource: {class | object_id}, …}` against the policy set of the branch.
    pub fn authorize_op(&mut self, input: &Value) -> Result<Value, BpaError> {
        let branch = s(input, "branch").unwrap_or("main").to_string();
        let Some(principal) = Engine::principal_of(input) else {
            return Err(BpaError::new("MODEL.DECLARATION_INCOMPLETE", "principal"));
        };
        let action = s(input, "action").unwrap_or_default().to_string();
        let kind = self.branch_meta(&branch)?.kind;
        let res_in = input.get("resource").cloned().unwrap_or(json!({}));
        let resource = if let Some(oid) = s(&res_in, "object_id") {
            let mut repo = Repo::new(self.store.as_mut(), &self.registry);
            let c = repo.ordinal(&branch, None)?;
            let Some(o) = repo.object_at(&branch, Some(c), oid)? else {
                return Err(BpaError::new("IAM.NOT_FOUND", "unknown object"));
            };
            let v = repo.version(&o.head)?;
            self.object_resource(&branch, oid, &o, &v)?
        } else if let Some(c) = s(&res_in, "class") {
            Resource::Class {
                name: c.to_string(),
            }
        } else if s(&res_in, "kind") == Some("vae") {
            Resource::Vae
        } else {
            Resource::Branch {
                name: branch.clone(),
                kind,
            }
        };
        let ctx = self.access_ctx(input, &branch)?;
        match self.policy_set_at(&branch, None)? {
            None => Ok(json!({"allow": true, "policies": [], "policy_set": null})),
            Some(set) => {
                let d =
                    self.decide_access(&set, &branch, &principal, &action, &resource, &ctx, None)?;
                let mut out =
                    json!({"allow": d.allow, "policies": d.policies, "policy_set": set.1.hash});
                if !d.errors.is_empty() {
                    out["errors"] = json!(d.errors);
                }
                Ok(out)
            }
        }
    }

    /// `decision_log` (adapter operation): the decision records since the last call
    /// (DSN-DVM-805; the host delivers them to the security log).
    pub fn drain_decision_log(&mut self) -> Vec<Value> {
        std::mem::take(&mut self.decision_log)
    }

    /// `policy_schema` (adapter operation): the Cedar schema of the current model.
    pub fn policy_schema(&mut self) -> Result<Value, BpaError> {
        let m = self.authz_model()?;
        Ok(json!({"schema": m.text, "hash": m.hash, "actions": m.actions}))
    }
}

/// STD-CLS-004-like check of the `Policy` objects a commit writes (DSN-DVM-803): the
/// source parses and validates against the entity model of the registry.
pub(crate) fn check_written(
    repo: &mut Repo<'_>,
    tx: &Tx,
    reg: &Registry,
    written: &[(String, String)],
) -> Result<(), BpaError> {
    let mut model: Option<Model> = None;
    for (oid, vh) in written {
        if tx.state.objects.get(oid).map(|o| o.class.as_str()) != Some("Policy") {
            continue;
        }
        let v = repo.version_in(tx, vh)?;
        if v["tombstone"] == json!(true) {
            continue;
        }
        let name = s(&v["body"], "name").unwrap_or_default().to_string();
        let source = s(&v["body"], "source").unwrap_or_default().to_string();
        if model.is_none() {
            model = Some(ubos_authz::model_of(reg)?);
        }
        ubos_authz::check_policy(model.as_ref().expect("model"), &name, &source)?;
    }
    Ok(())
}

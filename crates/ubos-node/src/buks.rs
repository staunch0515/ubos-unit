//! The operator routes of the package operations (PH-2 step 22b, DEC-111; IF-NOD-067,
//! -068; IF-DVM-068…071, -073): trust, verification with the node's key, the staging of
//! an installation, an upgrade or a removal, and the installed Buks of a branch.
//!
//! BPA 1.0-rc11 has no UBTP request kind for the package operations (STD-PROTO-010…015
//! name none), so the Server exposes the kernel's operations as a route group of its
//! operator API:
//!
//! | Method and path under `/api/v1/admin` | Kernel operation | Kind | Input |
//! |---|---|---|---|
//! | `GET buks` | `buks` | read | query `branch?`, `time?`, `commit?`, `tag?` |
//! | `GET buks/item` | `buk_info` | read | query `buk`, `branch?` |
//! | `GET buks/origin` | `buk_origin` | read | query `class` or `object_id`, `branch?` |
//! | `GET buks/trust` | — | read | query `role?` |
//! | `POST buks/trust` | `buk_trust` | mutation | `{did, role?}` |
//! | `POST buks/verify` | `buk_verify` | read | `{archive, previous?, dependencies?, publishers?}` |
//! | `POST buks/install` | `buk_install` | mutation | `{archive, with?, target?, change_set?, verifications?, loader?}` |
//! | `POST buks/remove` | `buk_remove` | mutation | `{buk, target?, change_set?, loader?}` |
//! | `POST buks/configure` | `buk_configure` | mutation | `{buk, values, branch?}` |
//!
//! The VAE is the `vae` query parameter (the default VAE of the node without it), as on
//! the other operator routes.
//!
//! **Verification.** `POST buks/verify` answers `{record, verifier}`: the verification
//! record (`DAT-PkgVerification`) of the archive, made in a clean VAE and signed by the
//! node of the VAE with its own key (the key of the node's hierarchy on PostgreSQL, a key
//! made at the start in the memory preset), and the DID document of that node. The
//! request names no signer: a record of another verifier is made by `forge verify --key
//! --did` and admitted when that verifier is trusted (`POST buks/trust` with the role
//! `verifier`).
//!
//! **Staging.** `POST buks/install` stages an installation, or an upgrade when the Buk is
//! installed on the target, and `POST buks/remove` a removal. The answer is the kernel's:
//! `{buk, version, action, loader, change_set, plan, lock?}` with the plan
//! (`DAT-PkgPlan`) and the open change set, whose identifier the Server makes when the
//! request names none. Nothing of the target changes. The change set is then submitted,
//! A request that names no `loader` is staged on the loader branch the kernel names
//! (`loader/{name}-{version}`); when that branch is left from a staging whose change set
//! has ended — a reverted installation, an abandoned or rejected one —, on that name with
//! `-2`, `-3`, … appended (PH-4 step 4, DEC-141 item 3; finding X-3). The change set is
//! approved and merged like any change set, through the versioning requests of UBTP
//! (`mutate {change_set: {action: "submit" | "approve" | "merge", id}}`, STD-PROTO-014)
//! by principals who may do so (STD-VER-021: the approver is not the maker); `mutate
//! {revert: {change_set}}` takes a merged installation back.
//!
//! **Authorization.** The operator API admits administrators only: the `admin` role and,
//! for a scoped credential, the `admin` scope. That is the node's check; the kernel's
//! permission of the operation (`buk.install`, `buk.upgrade`, `buk.remove`, STD-PKG-022)
//! is computed from the policy set of the target where the Server computes grants from
//! policies (PH-3 step 3, DEC-119 item 4; finding PK-12): the staging is made with the
//! whole principal of the session — DID, kind, role and authentication level — and an
//! administrator whom no policy of the target grants the permission is refused with
//! `IAM.DENIED`. With open access (the `dev` preset) the permission is held by the
//! administrator. The principal of the staging is the administrator: it is the maker of
//! the change set. Identity never comes from the request: a body that names `principal`,
//! `grants`, `signer` or another member of the execution context is refused
//! (STD-CTX-002). Every mutation and every verification is written to the tenant's
//! security log (`admin.buk_trust`, `admin.buk_verify`, `admin.buk_install`,
//! `admin.buk_remove`, `admin.buk_configure`).

use serde_json::{Map, Value, json};
use std::collections::HashMap;
use ubos_dvm::host::Vae;
use ubos_dvm::types::BpaError;

/// One route of the group.
#[derive(Debug, Clone, Copy)]
pub struct Route {
    /// HTTP method.
    pub method: &'static str,
    /// Path under `/api/v1/admin`.
    pub path: &'static str,
    /// The operation.
    pub op: &'static str,
    /// Whether the operation changes the VAE.
    pub mutating: bool,
}

const fn route(
    method: &'static str,
    path: &'static str,
    op: &'static str,
    mutating: bool,
) -> Route {
    Route {
        method,
        path,
        op,
        mutating,
    }
}

/// The routes of the group.
pub const ROUTES: &[Route] = &[
    route("GET", "buks", "buks", false),
    route("GET", "buks/item", "buk_info", false),
    route("GET", "buks/origin", "buk_origin", false),
    route("GET", "buks/trust", "buk_trusted", false),
    route("POST", "buks/trust", "buk_trust", true),
    route("POST", "buks/verify", "buk_verify", false),
    route("POST", "buks/install", "buk_install", true),
    route("POST", "buks/remove", "buk_remove", true),
    route("POST", "buks/configure", "buk_configure", true),
];

/// The permissions of the kernel's package operations (STD-PKG-022) that the operator
/// API lets an administrator use; the kernel also asks the policy set of the target
/// where grants are computed from policies (PK-12).
pub const GRANTS: &[&str] = &["buk.install", "buk.upgrade", "buk.remove"];

/// The members of a request body that come from the session or the node, never from the
/// request (STD-CTX-002).
const FORBIDDEN: &[&str] = &[
    "principal",
    "principal_kind",
    "role",
    "roles",
    "auth_level",
    "grants",
    "channel",
    "signer",
    "process",
    "ctx",
    "__platform",
];

/// The members each operation takes from a request.
fn members(op: &str) -> &'static [&'static str] {
    match op {
        "buks" => &["branch", "time", "commit", "tag"],
        "buk_info" => &["branch", "buk"],
        "buk_origin" => &["branch", "class", "object_id"],
        "buk_trusted" => &["role"],
        "buk_trust" => &["did", "role"],
        "buk_verify" => &["archive", "previous", "dependencies", "publishers"],
        "buk_install" => &[
            "archive",
            "with",
            "target",
            "change_set",
            "verifications",
            "loader",
        ],
        "buk_remove" => &["buk", "target", "change_set", "loader"],
        "buk_configure" => &["branch", "buk", "values"],
        _ => &[],
    }
}

fn invalid(m: impl Into<String>) -> BpaError {
    BpaError::new("MODEL.INVALID_VALUE", m)
}

/// The route of a method and a path under the operator API, if any.
pub fn find(method: &str, path: &str) -> Option<&'static Route> {
    let path = path.trim_matches('/');
    ROUTES.iter().find(|r| r.method == method && r.path == path)
}

/// The operation's input of a request: the JSON map of the body of a `POST`, or the
/// query parameters of a `GET` (`commit` is a number). A member of the execution context
/// is refused, as is a member the operation does not take.
pub fn input_of(
    route: &Route,
    query: &HashMap<String, String>,
    body: &Value,
) -> Result<Value, BpaError> {
    let input: Map<String, Value> = if route.method == "GET" {
        query
            .iter()
            .filter(|(k, _)| k.as_str() != "vae")
            .map(|(k, v)| {
                let value = match k.as_str() {
                    "commit" => v.parse::<u64>().map(Value::from).unwrap_or(json!(v)),
                    _ => json!(v),
                };
                (k.clone(), value)
            })
            .collect()
    } else {
        match body {
            Value::Object(m) => m.clone(),
            _ => return Err(invalid("the body is the JSON map of the operation's input")),
        }
    };
    let taken = members(route.op);
    // `role` of `buk_trust` is the role of the DID document, not of the caller
    if let Some(k) = FORBIDDEN
        .iter()
        .find(|k| input.contains_key(**k) && !taken.contains(*k))
    {
        return Err(BpaError::with_details(
            "LOGIC.PARAMETER_FORBIDDEN",
            json!({"parameter": k,
                "message": "the execution context comes from the session, not from the request"}),
        ));
    }
    if let Some(k) = input.keys().find(|k| !taken.contains(&k.as_str())) {
        return Err(BpaError::with_details(
            "MODEL.INVALID_VALUE",
            json!({"parameter": k, "accepted": taken,
                "message": "the operation does not take this member"}),
        ));
    }
    Ok(Value::Object(input))
}

/// Run one request of the group on the VAE's actor: `{op, input, by}` (the operation of a
/// route, the input of [`input_of`], the DID of the administrator).
pub(crate) fn call(vae: &mut Vae, request: &Value) -> Result<Value, BpaError> {
    let op = request["op"].as_str().unwrap_or_default();
    let by = request["by"].as_str().unwrap_or_default();
    let mut input = match request.get("input") {
        Some(Value::Object(m)) => Value::Object(m.clone()),
        _ => json!({}),
    };
    match op {
        "buks" | "buk_info" | "buk_origin" | "buk_trust" => vae.call(op, &input),
        "buk_trusted" => {
            // the clock is read by the first kernel call
            vae.call("branch_info", &json!({"branch": "main"}))?;
            let roles: &[&str] = match input["role"].as_str() {
                None => &["publisher", "verifier"],
                Some("publisher") => &["publisher"],
                Some("verifier") => &["verifier"],
                Some(_) => return Err(invalid("role is publisher or verifier")),
            };
            let mut items = Vec::new();
            for role in roles {
                for (_, did) in vae.engine_mut().buk_trusted(role)? {
                    items.push(json!({"role": role, "did": did}));
                }
            }
            Ok(json!({"items": items}))
        }
        "buk_verify" => {
            let record = vae.call("buk_verify", &input)?;
            let verifier = vae.call("node_did", &json!({}))?;
            Ok(json!({"record": record, "verifier": verifier}))
        }
        "buk_install" | "buk_remove" => {
            if input.get("change_set").is_none_or(Value::is_null) {
                input["change_set"] = json!(crate::uuid()?);
            }
            input["principal"] = json!(by);
            // the principal of the session, for the policies of the target (PK-12)
            for k in ["principal_kind", "role", "auth_level"] {
                if let Some(v) = request["who"].get(k).filter(|v| v.is_string()) {
                    input[k] = v.clone();
                }
            }
            input["grants"] = json!(GRANTS);
            stage(vae, op, input)
        }
        "buk_configure" => {
            input["principal"] = json!(by);
            vae.call(op, &input)
        }
        _ => Err(BpaError::new("IAM.NOT_FOUND", "unknown operation")),
    }
}

/// Loader branches tried beside the one the kernel names for a staging.
const LOADERS: u32 = 99;

/// Stage an installation, an upgrade or a removal (PH-4 step 4, DEC-141 item 3; finding
/// X-3). The kernel names the loader branch after the Buk and its version and refuses a
/// loader branch that exists (`TXN.ALREADY_EXISTS`, STD-PKG-020); a loader branch stays
/// when its change set has ended, so a version that was installed and reverted — or
/// staged and abandoned or rejected — could be staged again only by a request that names
/// another `loader` (STD-OBJ-013). When the request names none, the Server does that: if
/// every change set staged on the kernel's loader branch has ended, it stages on that
/// name with `-2`, `-3`, … appended, the first that is free. A staging that still waits
/// for its change set is refused as before, and so is a `loader` the request names.
fn stage(vae: &mut Vae, op: &str, mut input: Value) -> Result<Value, BpaError> {
    let named = input.get("loader").is_some_and(|l| !l.is_null());
    let first = match vae.call(op, &input) {
        Err(e) if e.code == "TXN.ALREADY_EXISTS" && !named => e,
        other => return other,
    };
    let Some(taken) = first
        .details
        .as_ref()
        .and_then(|d| d["branch"].as_str())
        .map(str::to_string)
    else {
        // the version is installed: not a matter of the loader branch
        return Err(first);
    };
    let staged: Vec<String> = vae
        .engine_mut()
        .store
        .buk_recs("staged")?
        .into_iter()
        .filter(|(_, st)| {
            st["loader"]
                .as_str()
                .is_some_and(|l| l == taken || is_retry(l, &taken))
        })
        .map(|(cs, _)| cs)
        .collect();
    for cs in staged {
        let state = vae.call("change_set", &json!({"action": "get", "id": cs}))?;
        if matches!(
            state["state"].as_str(),
            Some("open" | "submitted" | "approved")
        ) {
            return Err(first);
        }
    }
    for n in 2..=LOADERS {
        input["loader"] = json!(format!("{taken}-{n}"));
        match vae.call(op, &input) {
            Err(e)
                if e.code == "TXN.ALREADY_EXISTS"
                    && e.details.as_ref().is_some_and(|d| d["branch"].is_string()) => {}
            other => return other,
        }
    }
    Err(first)
}

/// Whether a loader branch is one [`stage`] named after `taken`: `taken-<n>`.
fn is_retry(loader: &str, taken: &str) -> bool {
    loader
        .strip_prefix(taken)
        .and_then(|rest| rest.strip_prefix('-'))
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// What the security log keeps of a request of the group: the Buk and the roots, never
/// the archive.
pub fn audit(op: &str, input: &Value, answer: Option<&Value>, error: Option<&BpaError>) -> Value {
    let manifest = &input["archive"]["manifest"];
    let mut rec = json!({"ok": error.is_none()});
    for (k, v) in [
        ("buk", input.get("buk").unwrap_or_else(|| &manifest["name"])),
        ("version", &manifest["version"]),
        ("archive_root", &input["archive"]["root"]),
        ("target", input.get("target").unwrap_or(&input["branch"])),
        ("did", &input["did"]["id"]),
        ("role", &input["role"]),
    ] {
        if !v.is_null() {
            rec[k] = v.clone();
        }
    }
    if let Some(a) = answer {
        let a = if op == "buk_verify" { &a["record"] } else { a };
        for k in [
            "action",
            "change_set",
            "loader",
            "status",
            "record_id",
            "verified_by",
        ] {
            if let Some(v) = a.get(k).filter(|v| !v.is_null()) {
                rec[k] = v.clone();
            }
        }
    }
    if let Some(e) = error {
        rec["code"] = json!(e.code);
    }
    rec
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEED: &str = "1111111111111111111111111111111111111111111111111111111111111111";
    const PUBLISHER: &str = "did:web:gadgets.example";
    const PUBLIC_KEY: &str = "0EqyMnQrtKs6E2i9RhXk5tAiSrcaAWuvhSCjMsl3hzc";
    const MAKER: &str = "did:ubos:acme:01900000-0000-7000-8000-000000000020";
    const CHECKER: &str = "did:ubos:acme:01900000-0000-7000-8000-000000000021";

    fn ok(vae: &mut Vae, op: &str, input: Value) -> Value {
        vae.call(op, &input)
            .unwrap_or_else(|e| panic!("{op}: {e} {:?}", e.details))
    }

    /// `POST buks/install` of an archive as the administrator `MAKER`.
    fn install(vae: &mut Vae, input: Value) -> Result<Value, BpaError> {
        call(
            vae,
            &json!({"op": "buk_install", "by": MAKER, "input": input}),
        )
    }

    fn change_set(vae: &mut Vae, id: &Value, actions: &[&str]) {
        for action in actions {
            let who = if *action == "approve" {
                "approver"
            } else {
                "principal"
            };
            let by = if *action == "approve" { CHECKER } else { MAKER };
            ok(
                vae,
                "change_set",
                json!({"action": action, "id": id, who: by}),
            );
        }
    }

    /// DEC-141 item 3 (finding X-3): a version whose installation was reverted, or whose
    /// staging was abandoned, is staged again by the same request; a staging that still
    /// waits is refused, and so is a loader branch the request names.
    #[test]
    fn a_reverted_installation_is_staged_again_by_the_same_request() {
        let mut vae = crate::server::memory_vae(None).expect("a VAE");
        let v = &mut vae;
        ok(v, "load_genesis", json!({"classes": []}));
        ok(
            v,
            "buk_trust",
            json!({"did": {"id": PUBLISHER,
                "keys": [{"key_id": format!("{PUBLISHER}#k1"), "public_key": PUBLIC_KEY}]}}),
        );
        let manifest = json!({"name": "acme.gadgets", "publisher": PUBLISHER, "version": "1.0.0",
            "abi": "^1.0", "namespaces": ["acme.gadgets"], "dependencies": [],
            "licence": "Apache-2.0", "description": "gadgets"});
        let items = json!([{"path": "classes/gadget", "kind": "class", "content": {
            "name": "Gadget", "label": "Gadget", "namespace": "acme.gadgets",
            "description": "Gadget", "parent": "DataObject", "kind": "definition",
            "schema_version": 1, "fields": [{"name": "name", "type": "text", "label": "name",
                "description": "name"}]}}]);
        let packed = ok(v, "buk_pack", json!({"manifest": manifest, "items": items}));
        let arch = ok(
            v,
            "buk_sign",
            json!({"archive": packed, "seed": SEED, "key_id": format!("{PUBLISHER}#k1")}),
        );
        let rec = ok(v, "buk_verify", json!({"archive": arch}));
        let request = json!({"archive": arch, "target": "main", "verifications": [rec]});

        // staged on the loader branch the kernel names
        let first = install(v, request.clone()).expect("the first staging");
        assert_eq!(first["loader"], "loader/acme-gadgets-1-0-0", "{first}");
        // while its change set waits, the same request is refused as before
        let e = install(v, request.clone()).expect_err("a second staging beside the first");
        assert_eq!(e.code, "TXN.ALREADY_EXISTS", "{e}");
        // installed, and taken back by the revert of its change set
        change_set(v, &first["change_set"], &["submit", "approve", "merge"]);
        let e = install(v, request.clone()).expect_err("the version is installed");
        assert_eq!(e.code, "TXN.ALREADY_EXISTS", "{e}");
        assert_eq!(e.details.expect("details")["buk"], "acme.gadgets");
        ok(
            v,
            "revert",
            json!({"branch": "main", "change_set": first["change_set"], "principal": MAKER}),
        );
        assert_eq!(ok(v, "buks", json!({"branch": "main"}))["buks"], json!([]));
        // the same request stages it again, on the next loader branch
        let second = install(v, request.clone()).expect("staged again after the revert");
        assert_eq!(second["loader"], "loader/acme-gadgets-1-0-0-2", "{second}");
        assert_eq!(second["action"], "install", "{second}");
        // a staging that waits on the later loader branch counts too
        let e = install(v, request.clone()).expect_err("the second staging waits");
        assert_eq!(e.code, "TXN.ALREADY_EXISTS", "{e}");
        // abandoned, it is no obstacle: the third staging installs the Buk
        change_set(v, &second["change_set"], &["abandon"]);
        let third = install(v, request.clone()).expect("staged again after the abandon");
        assert_eq!(third["loader"], "loader/acme-gadgets-1-0-0-3", "{third}");
        change_set(v, &third["change_set"], &["submit", "approve", "merge"]);
        let buks = ok(v, "buks", json!({"branch": "main"}));
        assert_eq!(buks["buks"][0]["status"], "installed", "{buks}");
        // a loader branch the request names is the caller's: one that exists is refused
        let mut named = request.clone();
        named["loader"] = json!("loader/acme-gadgets-1-0-0");
        ok(
            v,
            "revert",
            json!({"branch": "main", "change_set": third["change_set"], "principal": MAKER}),
        );
        let e = install(v, named).expect_err("a named loader branch that exists");
        assert_eq!(e.code, "TXN.ALREADY_EXISTS", "{e}");
        assert_eq!(
            e.details.expect("details")["branch"],
            "loader/acme-gadgets-1-0-0"
        );
    }
}

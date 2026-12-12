//! The `delegation` steps of the released vectors through the conformance adapter (PH-2
//! step 4d, DEC-101; STD-LGS-041 since BPA 1.0-rc9, STD-CONF-005).
//!
//! The vectors that use the adapter operation `delegation` (VER-CONF-5135…5140, -5172)
//! also defer a commit and approve it, which the kernel implements in the parts 4b and 4c;
//! until the kernel claims them (part 4e), this test runs what part 4d owns: every
//! `delegation` step of every vector at the clock the vector sets, compared with the
//! step's expectation, and the check an approval on behalf of a principal makes
//! (`Engine::delegated`) with the outcome the vector expects of that approval.
//!
//! Runs in memory and, when `UBOS_TEST_DATABASE` names a PostgreSQL connection string, on
//! PostgreSQL as well.

use serde_json::{Value, json};
use std::path::Path;
use ubos_dvm::Adapter;
use ubos_dvm::delegation::Usage;
use ubos_dvm::vectors::subset;

fn vectors() -> Vec<Value> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../standard/vectors/governance");
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).expect("vectors") {
        let path = e.expect("entry").path();
        if path.extension().is_some_and(|x| x == "json") {
            let text = std::fs::read_to_string(&path).expect("vector");
            if text.contains("\"delegation\"") {
                out.push(serde_json::from_str(&text).expect("JSON"));
            }
        }
    }
    out.sort_by_key(|v: &Value| v["id"].as_str().unwrap_or_default().to_string());
    out
}

fn adapters() -> Vec<(&'static str, Adapter)> {
    let mut out = vec![("memory", Adapter::new().expect("memory adapter"))];
    if let Ok(url) = std::env::var("UBOS_TEST_DATABASE") {
        out.push((
            "postgres",
            Adapter::postgres_scope(
                &url,
                "01890a5d-4d01-7000-8000-0000000004d0",
                "01890a5d-4d01-7001-8000-0000000004d0",
            )
            .expect("postgres adapter"),
        ));
    }
    out
}

#[test]
fn delegation_steps_of_the_released_vectors() {
    let vectors = vectors();
    assert!(
        vectors.len() >= 6,
        "the vectors of STD-LGS-041 since 1.0-rc9"
    );
    for (backend, mut a) in adapters() {
        let (mut steps, mut approvals) = (0, 0);
        for v in &vectors {
            let id = v["id"].as_str().unwrap_or_default();
            a.execute("reset", &json!({})).expect("reset");
            let all = v["setup"]
                .as_array()
                .into_iter()
                .flatten()
                .chain(v["steps"].as_array().into_iter().flatten());
            for step in all {
                let (op, input) = (step["op"].as_str().unwrap_or_default(), &step["input"]);
                match op {
                    "set_now" => {
                        a.execute(op, input).expect("set_now");
                    }
                    "delegation" => {
                        steps += 1;
                        let out = a.execute(op, input);
                        let exp = &step["expect"];
                        match (exp["error_code"].as_str(), out) {
                            (Some(code), Err(e)) => assert_eq!(e.code, code, "{backend} {id}"),
                            (None, Ok(r)) => {
                                let ok = if exp["match"] == "exact" {
                                    r == exp["result"]
                                } else {
                                    subset(&exp["result"], &r)
                                };
                                assert!(ok, "{backend} {id}: {r} is not {}", exp["result"]);
                            }
                            (code, out) => panic!("{backend} {id}: expected {code:?}, got {out:?}"),
                        }
                    }
                    // the delegation check of an approval on behalf of a principal
                    "approve" if input["on_behalf_of"].is_string() => {
                        approvals += 1;
                        let (obo, approver) = (
                            input["on_behalf_of"].as_str().unwrap_or_default(),
                            input["approver"].as_str().unwrap_or_default(),
                        );
                        let out = a
                            .engine_mut()
                            .delegated(obo, approver, &Usage::of("approval"));
                        let exp = &step["expect"];
                        let details = exp["details"].clone();
                        match (exp["error_code"].as_str(), out) {
                            (Some("IAM.DELEGATION_EXPIRED"), Err(e)) => {
                                assert_eq!(e.code, "IAM.DELEGATION_EXPIRED", "{backend} {id}");
                            }
                            (Some("IAM.DENIED"), Err(e))
                                if details["approval"] == "no_delegation" =>
                            {
                                assert_eq!(e.code, "IAM.DENIED", "{backend} {id}");
                                assert!(
                                    subset(&details, &e.details.unwrap_or_default()),
                                    "{backend} {id}"
                                );
                            }
                            // another rule of the approval decides: the delegation holds
                            (_, Ok(d)) => assert_eq!(d["delegate"], approver, "{backend} {id}"),
                            (code, Err(e)) => panic!("{backend} {id}: expected {code:?}, got {e}"),
                        }
                    }
                    _ => {}
                }
            }
        }
        assert!(
            steps >= 6 && approvals >= 6,
            "{backend}: {steps} delegation steps, {approvals} approvals"
        );
        eprintln!(
            "{backend}: {steps} delegation steps and {approvals} delegated approvals of {} vectors",
            vectors.len()
        );
    }
}

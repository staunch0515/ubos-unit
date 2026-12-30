//! Installed tests enforce policies and honour the principal of a step (VER-SCN-4550 step
//! 3; FR-DEV-054, FR-DEV-055; DEC-148).
//!
//! The Buk is `docs/buk-reference/examples/a-visits`, copied; its tests are replaced by
//! the ones of each case. The installed fixture of a `kind: scenario` test computes the
//! grants of every principal from the policy set, as a Server with `--access policy`
//! does, so:
//!
//! - a request that needs a named permission is refused without the policy that grants
//!   it — the start of the Buk's workflow once its `workflow.start` policy is removed,
//!   with the refusal the Protocol gives;
//! - a Buk without any policy permits nothing but to the role `admin`;
//! - an `execute` step runs as the principal it names, whether by `as`, by `principal`
//!   or by `ctx.principal`, and a person without the right is refused in each form;
//! - two forms that name different principals, and a principal an operation would
//!   ignore, are test errors.

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

const DESK: &str = "5e5e0000-0000-4000-8000-000000000002";
const WORKFLOW: &str = "5e5e0000-0000-4000-8000-000000000042";
const START_POLICY: &str = "  - object_id: 5e5e0000-0000-4000-8000-0000000000a3";
const NEXT_POLICY: &str = "  - object_id: 5e5e0000-0000-4000-8000-0000000000a4";

/// A copy of the example Buk under the target directory, with `tests` as its only tests.
fn buk(name: &str, tests: &str) -> PathBuf {
    let from =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/buk-reference/examples/a-visits");
    let to = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("access-{name}"));
    let _ = std::fs::remove_dir_all(&to);
    for dir in ["model", "logic", "seed", "sheets"] {
        std::fs::create_dir_all(to.join(dir)).expect("directory");
        for e in std::fs::read_dir(from.join(dir)).expect("directory of the example") {
            let e = e.expect("entry");
            std::fs::copy(e.path(), to.join(dir).join(e.file_name())).expect("copy");
        }
    }
    std::fs::copy(from.join("forge.toml"), to.join("forge.toml")).expect("forge.toml");
    std::fs::create_dir_all(to.join("tests")).expect("tests");
    std::fs::write(to.join("tests/case.yaml"), tests).expect("the tests");
    to
}

/// `forge test --json` of the project: the exit status and the results by test name.
fn run(dir: &Path) -> (i32, Value) {
    let out = Command::new(env!("CARGO_BIN_EXE_forge"))
        .args(["test", "--json"])
        .arg(dir)
        .output()
        .expect("forge runs");
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let report: Value = serde_json::from_str(&text).unwrap_or_else(|e| {
        panic!(
            "forge test: {e}\n{text}\n{}",
            String::from_utf8_lossy(&out.stderr)
        )
    });
    (out.status.code().unwrap_or(-1), report)
}

fn result<'a>(report: &'a Value, name: &str) -> &'a Value {
    report["results"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|r| r["name"] == name)
        .unwrap_or_else(|| panic!("no test {name} in {report}"))
}

/// The announcement of a visit as Rita and a start of the approval workflow as `who`.
fn start_test(name: &str, who: &str, role: &str) -> String {
    format!(
        r#"  - name: {name}
    kind: scenario
    fixture: installed
    steps:
      - {{op: create_branch, input: {{name: feature/t, from: main}}}}
      - op: execute
        label: a
        as: "did:example:rita"
        input: {{branch: feature/t, ctx: {{role: ref.visits.user}}, target: {DESK}, port: announce, params: {{visitor: Ada Lovelace, host: "did:example:hugo", day: "2027-03-03"}}}}
      - op: start_workflow
        as: "{who}"
        input: {{branch: feature/t, ctx: {{role: {role}}}, instance_id: 5e5e0000-0000-4000-8000-0000000000e1, definition: {WORKFLOW}, variables: {{visit: {{"$ref": "a/result/visit"}}, decision: {{"$ref": "a/result/decision"}}, day: "2027-03-03"}}}}
"#
    )
}

#[test]
fn an_installed_test_fails_when_the_workflow_start_policy_is_removed() {
    let tests = format!(
        "tests:\n{}{}",
        start_test("start-as-user", "did:example:rita", "ref.visits.user"),
        start_test("start-as-stranger", "did:example:eve", "other.role"),
    );
    // with the policies the Buk ships, the user starts the workflow and a stranger does not
    let dir = buk("start", &tests);
    let (_, report) = run(&dir);
    assert_eq!(
        result(&report, "start-as-user")["result"],
        "pass",
        "{report}"
    );
    let stranger = result(&report, "start-as-stranger");
    assert_eq!(stranger["result"], "fail", "{report}");
    assert_eq!(stranger["failure"]["step"], 3, "{report}");
    assert_eq!(
        stranger["failure"]["actual"]["error"], "IAM.DENIED",
        "{report}"
    );
    // without the policy that permits `workflow.start`, the same test fails with the
    // refusal a Server gives the request
    let access = dir.join("sheets/access.yaml");
    let text = std::fs::read_to_string(&access).expect("the policies");
    let (from, to) = (
        text.find(START_POLICY).expect("the start policy"),
        text.find(NEXT_POLICY).expect("the policy after it"),
    );
    std::fs::write(&access, format!("{}{}", &text[..from], &text[to..])).expect("write");
    let (status, report) = run(&dir);
    assert_eq!(status, 1, "{report}");
    let user = result(&report, "start-as-user");
    assert_eq!(user["result"], "fail", "{report}");
    assert_eq!(user["failure"]["step"], 3, "{report}");
    assert_eq!(user["failure"]["actual"]["error"], "IAM.DENIED", "{report}");
    assert_eq!(
        user["failure"]["actual"]["message"], "start_workflow needs the workflow.start permission",
        "{report}"
    );
}

#[test]
fn a_buk_without_policies_permits_nothing_but_to_the_administrators() {
    let call = |ctx: &str| {
        format!(
            "{{op: execute, input: {{branch: feature/t, ctx: {ctx}, target: {DESK}, port: announce, params: {{visitor: Ada Lovelace, host: \"did:example:hugo\", day: \"2027-03-03\"}}}}}}"
        )
    };
    let tests = format!(
        r#"tests:
  - name: as-a-user
    kind: scenario
    fixture: installed
    steps:
      - {{op: create_branch, input: {{name: feature/t, from: main}}}}
      - {}
  - name: as-an-administrator
    kind: scenario
    fixture: installed
    steps:
      - {{op: create_branch, input: {{name: feature/t, from: main}}}}
      - {}
"#,
        call(r#"{principal: "did:example:rita", role: ref.visits.user}"#),
        call(r#"{principal: "did:example:rita", role: admin}"#),
    );
    let dir = buk("no-policies", &tests);
    std::fs::remove_file(dir.join("sheets/access.yaml")).expect("the policies");
    let (status, report) = run(&dir);
    assert_eq!(status, 1, "{report}");
    let user = result(&report, "as-a-user");
    assert_eq!(user["result"], "fail", "{report}");
    assert_eq!(user["failure"]["step"], 2, "{report}");
    assert_eq!(
        user["failure"]["actual"]["error"], "IAM.NOT_FOUND",
        "{report}"
    );
    assert_eq!(
        result(&report, "as-an-administrator")["result"],
        "pass",
        "{report}"
    );
}

/// A call of `announce` whose step is `step` (the members beside `op` and `input`) and
/// whose input holds `input` beside the branch, the target, the port and the parameters.
fn announce(step: &str, input: &str) -> String {
    format!(
        "{{op: execute, {step}input: {{{input}branch: feature/t, target: {DESK}, port: announce, params: {{visitor: Ada Lovelace, host: \"did:example:hugo\", day: \"2027-03-03\"}}}}}}"
    )
}

fn scenario(name: &str, steps: &[String]) -> String {
    let mut t = format!(
        "  - name: {name}\n    kind: scenario\n    fixture: installed\n    steps:\n      - {{op: create_branch, input: {{name: feature/t, from: main}}}}\n"
    );
    for s in steps {
        t.push_str(&format!("      - {s}\n"));
    }
    t
}

/// The members of an `execute` step that make it run as `who` in the role `role`, in one
/// of the three forms: `(beside the input, in the input)`.
fn caller(form: &str, who: &str, role: &str) -> (String, String) {
    match form {
        "as" => (
            format!("as: \"{who}\", "),
            format!("ctx: {{role: {role}}}, "),
        ),
        "principal" => (
            String::new(),
            format!("principal: \"{who}\", ctx: {{role: {role}}}, "),
        ),
        _ => (
            String::new(),
            format!("ctx: {{principal: \"{who}\", role: {role}}}, "),
        ),
    }
}

#[test]
fn an_execute_step_runs_as_the_principal_it_names_in_every_form() {
    let mut tests = String::from("tests:\n");
    for form in ["as", "principal", "ctx-principal"] {
        let (eve, eve_in) = caller(form, "did:example:eve", "other.role");
        let (rita, rita_in) = caller(form, "did:example:rita", "ref.visits.user");
        let reject = |who: &str, expect: &str| {
            let (step, input) = caller(form, who, "ref.visits.user");
            format!(
                "{{op: execute, {step}input: {{{input}branch: feature/t, target: {{\"$ref\": \"a/result/visit\"}}, port: reject, params: {{reason: No room}}}}{expect}}}"
            )
        };
        tests.push_str(&scenario(
            &format!("by-{form}"),
            &[
                // a person without the right to the port is refused as that person is
                announce(&eve, &eve_in),
                // the person with the role announces, and is the requester of the visit
                announce(&format!("label: a, {rita}"), &rita_in),
                "{op: read, input: {principal: null, branch: feature/t, object_id: {\"$ref\": \"a/result/visit\"}}, expect: {match: subset, result: {body: {requester: \"did:example:rita\"}}}}".to_string(),
                // the guard of reject names the host: the caller is the one the step names
                reject("did:example:sam", ", expect: {error_code: FLOW.GUARD_FAILED}"),
                reject("did:example:hugo", ""),
            ],
        ));
    }
    let dir = buk("forms", &tests);
    let (_, report) = run(&dir);
    for form in ["as", "principal", "ctx-principal"] {
        let r = result(&report, &format!("by-{form}"));
        // step 2 is the call of the person without the right: it is refused, which the
        // test shows by failing there with the refusal
        assert_eq!(r["result"], "fail", "{form}: {report}");
        assert_eq!(r["failure"]["step"], 2, "{form}: {report}");
        assert_eq!(
            r["failure"]["actual"]["error"], "IAM.NOT_FOUND",
            "{form}: {report}"
        );
    }
    // the same steps with the refusal expected: every later step passes as its principal
    let expected = tests.replace(
        "port: announce, params: {visitor: Ada Lovelace, host: \"did:example:hugo\", day: \"2027-03-03\"}}}\n      - {op: execute, label: a",
        "port: announce, params: {visitor: Ada Lovelace, host: \"did:example:hugo\", day: \"2027-03-03\"}}, expect: {error_code: IAM.NOT_FOUND}}\n      - {op: execute, label: a",
    );
    assert_ne!(expected, tests);
    let dir = buk("forms-expected", &expected);
    let (status, report) = run(&dir);
    assert_eq!(status, 0, "{report}");
    for form in ["as", "principal", "ctx-principal"] {
        assert_eq!(
            result(&report, &format!("by-{form}"))["result"],
            "pass",
            "{form}: {report}"
        );
    }
}

#[test]
fn conflicting_and_unusable_principals_are_test_errors() {
    let tests = format!(
        "tests:\n{}{}{}{}{}",
        scenario(
            "as-against-ctx",
            &[announce(
                "as: \"did:example:rita\", ",
                "ctx: {principal: \"did:example:eve\", role: ref.visits.user}, "
            )]
        ),
        scenario(
            "principal-against-ctx",
            &[announce(
                "",
                "principal: \"did:example:rita\", ctx: {principal: \"did:example:eve\", role: ref.visits.user}, "
            )]
        ),
        // the same principal in two forms is no conflict
        scenario(
            "the-same-twice",
            &[announce(
                "as: \"did:example:rita\", ",
                "ctx: {principal: \"did:example:rita\", role: ref.visits.user}, "
            )]
        ),
        scenario(
            "nothing-to-run-as",
            &[
                "{op: pending_changes, as: \"did:example:rita\", input: {state: pending}}"
                    .to_string()
            ]
        ),
        scenario(
            "not-a-did",
            &[announce("as: 7, ", "ctx: {role: ref.visits.user}, ")]
        ),
    );
    let dir = buk("conflicts", &tests);
    let (status, report) = run(&dir);
    assert_eq!(status, 1, "{report}");
    for (name, says) in [
        ("as-against-ctx", "two principals are named"),
        ("principal-against-ctx", "two principals are named"),
        ("nothing-to-run-as", "takes no principal"),
        ("not-a-did", "a principal is a DID in text"),
    ] {
        let r = result(&report, name);
        assert_eq!(r["result"], "fail", "{name}: {report}");
        assert_eq!(r["failure"]["reason"], "test error", "{name}: {report}");
        assert_eq!(r["failure"]["step"], 2, "{name}: {report}");
        let message = r["failure"]["message"].as_str().unwrap_or_default();
        assert!(message.contains(says), "{name}: {message}");
    }
    assert_eq!(
        result(&report, "the-same-twice")["result"],
        "pass",
        "{report}"
    );
}

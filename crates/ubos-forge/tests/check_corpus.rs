//! `forge check` finds what fails at run time and names its place (VER-SCN-4550;
//! FR-DEV-014, FR-DEV-015; DEC-148).
//!
//! `tests/check_corpus/` holds one small project per kind of defect: the valid project
//! `valid/` with one text changed. `expected.json` of a case states the rule of the
//! finding, its file and the texts its message contains — the class, the port, the
//! lifecycle or the function, the step and the expression. The sample Buks, the examples
//! of the Buk reference and the Buk of the AI trial give no finding.

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn corpus() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/check_corpus")
}

/// `forge check --json` on a project: the exit status and the report.
fn check(dir: &Path) -> (i32, Value) {
    let out = Command::new(env!("CARGO_BIN_EXE_forge"))
        .args(["check", "--json"])
        .arg(dir)
        .output()
        .expect("forge runs");
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let report = serde_json::from_str(&text).unwrap_or_else(|e| {
        panic!(
            "forge check {}: {e}\n{text}\n{}",
            dir.display(),
            String::from_utf8_lossy(&out.stderr)
        )
    });
    (out.status.code().unwrap_or(-1), report)
}

fn findings(report: &Value) -> &[Value] {
    report["findings"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

fn projects(dir: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.join("forge.toml").is_file())
        .collect();
    out.sort();
    out
}

/// The rules FR-DEV-014 asks for; the corpus seeds each at least once.
const RULES: &[&str] = &[
    "rule_invalid",
    "guard_invalid",
    "key_field_unknown",
    "field_rule_field_unknown",
    "effect_invalid",
    "type_error",
    "lifecycle_unknown",
    "port_state_unknown",
    "port_transition_unknown",
    "class_member_unknown",
    "capability_not_granted",
];

/// The two valid projects of the corpus — the one every defect is seeded into, and one of
/// constructs that look like defects and are none — give no finding, and their tests
/// pass: what `forge check` accepts here the kernel runs.
#[test]
fn the_valid_projects_of_the_corpus_have_no_finding_and_run() {
    for name in ["valid", "valid-edge"] {
        let dir = corpus().join(name);
        let (status, report) = check(&dir);
        assert_eq!(findings(&report), &[] as &[Value], "{name}: {report}");
        assert_eq!(status, 0, "{name}");
        let out = Command::new(env!("CARGO_BIN_EXE_forge"))
            .arg("test")
            .arg(&dir)
            .output()
            .expect("forge runs");
        assert!(
            out.status.success(),
            "{name}: forge test\n{}",
            String::from_utf8_lossy(&out.stdout)
        );
    }
}

/// FR-DEV-014 acceptance 1 and FR-DEV-015: each seeded defect is reported as an error
/// with its rule, in its file, with its place in the message; the exit status is not 0;
/// and the defect gives no finding of another rule.
#[test]
fn every_seeded_defect_is_an_error_with_its_place() {
    let mut seen = std::collections::BTreeSet::new();
    let mut cases = 0;
    for dir in projects(&corpus()) {
        let name = dir
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        if name.starts_with("valid") {
            continue;
        }
        let text = std::fs::read_to_string(dir.join("expected.json"))
            .unwrap_or_else(|e| panic!("{name}/expected.json: {e}"));
        let expected: Value = serde_json::from_str(&text).expect("expected.json");
        let rule = expected["rule"].as_str().expect("rule");
        let file = expected["file"].as_str().expect("file");
        let (status, report) = check(&dir);
        let found = findings(&report);
        assert_ne!(status, 0, "{name}: the exit status is not 0\n{report}");
        assert!(
            report["errors"].as_u64().unwrap_or(0) >= 1,
            "{name}: {report}"
        );
        assert!(!found.is_empty(), "{name}: a finding");
        for f in found {
            assert_eq!(
                f["rule"], rule,
                "{name}: only the seeded defect is reported\n{f}"
            );
            assert_eq!(f["severity"], "error", "{name}: {f}");
            assert_eq!(f["file"], file, "{name}: the finding names the file\n{f}");
            // the form of a finding is that of FR-DEV-012
            let mut members: Vec<&str> = f
                .as_object()
                .into_iter()
                .flat_map(|o| o.keys())
                .map(String::as_str)
                .collect();
            members.sort_unstable();
            assert_eq!(
                members,
                ["file", "line", "message", "rule", "severity", "stage"],
                "{name}"
            );
        }
        let message = found[0]["message"].as_str().unwrap_or_default();
        for part in expected["message_contains"]
            .as_array()
            .expect("message_contains")
        {
            let part = part.as_str().expect("text");
            assert!(
                message.contains(part),
                "{name}: the message names {part:?}\n{message}"
            );
        }
        seen.insert(rule.to_string());
        cases += 1;
    }
    assert!(cases >= RULES.len(), "{cases} cases");
    for rule in RULES {
        assert!(seen.contains(*rule), "the corpus seeds {rule}");
    }
}

/// FR-DEV-015 acceptance 1: a type error in the third step of a function names the file,
/// the function, the step and the expression.
#[test]
fn a_type_error_names_file_function_step_and_expression() {
    let (status, report) = check(&corpus().join("logic-third-step"));
    assert_ne!(status, 0);
    let f = &findings(&report)[0];
    assert_eq!(f["rule"], "type_error");
    assert_eq!(f["file"], "logic/tickets.yaml");
    let message = f["message"].as_str().unwrap_or_default();
    for part in [
        "function \"start\"",
        "step 3 ",
        "expression `start`",
        "position 0",
    ] {
        assert!(message.contains(part), "{part:?} in {message}");
    }
}

/// FR-DEV-014 acceptance 2: the sample Buks, the examples of the Buk reference and the
/// Buk of the AI trial give no finding.
#[test]
fn the_sample_buks_and_the_examples_have_no_finding() {
    let root = repo();
    let mut dirs: Vec<PathBuf> = [
        "buks/leave/v1.0",
        "buks/leave/v1.1",
        "buks/leave/v2.0",
        "buks/leave/v2.1",
        "buks/rooms/v1.0",
        "verify/reports/buk-trial-expense/expense",
    ]
    .iter()
    .map(|d| root.join(d))
    .collect();
    let examples = projects(&root.join("docs/buk-reference/examples"));
    assert!(examples.len() >= 16, "{} examples", examples.len());
    dirs.extend(examples);
    for dir in dirs {
        let (status, report) = check(&dir);
        assert_eq!(
            findings(&report),
            &[] as &[Value],
            "{}: no finding",
            dir.display()
        );
        assert_eq!(status, 0, "{}", dir.display());
    }
}

//! The BPA vectors through the in-memory adapter (STD-CONF-001, VER-INSP-0001).
//!
//! This is the test body of the mutation score (EXIT-1-11, DEC-061): every vector of the
//! profiles the kernel claims must pass; the PostgreSQL run is `forge conform --backend
//! postgres`. The kernel claims BPA 1.0-rc1: of the vectors that 1.0-rc2 adds (DEC-064), it
//! runs those whose clauses the steps 11–14 have implemented so far (`RC2_CLAUSES`,
//! DEC-070) until step 11c claims the release's clauses; the vectors a later release
//! supersedes are skipped (DEC-067).

use std::path::{Path, PathBuf};
use ubos_dvm::Adapter;
use ubos_forge::runner::{Outcome, run_vector, superseded};

/// The counting allocator behind the memory probe of the metering vectors.
#[global_allocator]
static ALLOC: cap::Cap<std::alloc::System> = cap::Cap::new(std::alloc::System, usize::MAX);

/// The release the kernel claims (STD-CONF-004): its manifest lists the vectors to run.
const CLAIMED_RELEASE: &str = "1.0-rc1";

/// The release in implementation (PH-1 steps 11–14): a vector of it runs when every clause
/// it verifies is implemented (DEC-070: the governance sheets of step 11b, the rules and
/// the Core clauses of step 11c; DEC-071: the lifecycles of step 12b; DEC-073: the queries
/// of step 13a; DEC-075: the in-process UBTP binding of step 14a; DEC-079: the versioning
/// messages and introspection queries of step 18b; DEC-082: the process of a failed mutate
/// and the replay from the journal's snapshots of step 18d; DEC-083: the revert resolutions
/// and the timer effects of events subscriptions of step 18d-3a; DEC-084: the sheet checks
/// at merge and the sheets of the rule binding of step 18d-3b; DEC-098: the ledger
/// mechanisms of PH-2 step 3; DEC-101: their clauses of 1.0-rc9, delegations and approval
/// requirements of PH-2 step 4; DEC-103: the decision tables of PH-2 step 5a and the
/// simulation of step 5c; DEC-105: BPA 1.0-rc10 with the durable work of PH-2 step 6 —
/// effects, pre-commit calls, bulk, sagas, workflows — and the rule attachments, rule tests
/// and change-set approvals of step 5 as standardised; DEC-107 and DEC-108: BPA 1.0-rc11
/// with the lenses of PH-2 step 7b, the Buk package lifecycle of step 7c and the poison
/// policy of step 7e; the clauses DEC-108 defers to PH-3 are not claimed; DEC-117 and
/// DEC-118: BPA 1.0-rc12, implemented in the parts of PH-3 step 2).
const NEXT_RELEASE: &str = "1.0-rc12";
const RC2_CLAUSES: &[&str] = &[
    "STD-LGS-001",
    "STD-LGS-002",
    "STD-LGS-010",
    "STD-LGS-011",
    "STD-LGS-020",
    "STD-LGS-021",
    "STD-LGS-022",
    "STD-LGS-023",
    "STD-LGS-030",
    "STD-LGS-031",
    "STD-CLS-003",
    "STD-CLS-031",
    "STD-BPU-003",
    "STD-ISA-035",
    "STD-ISA-054",
    // BPA 1.0-rc3 (step 12b): lifecycles, transitions, actions and port availability
    "STD-ISA-001",
    "STD-CLS-004",
    "STD-ISA-017",
    "STD-ISA-036",
    "STD-ISA-050",
    "STD-BPU-011",
    // BPA 1.0-rc2 (step 13a): the textual query form and search.query
    "STD-EXPR-010",
    "STD-ISA-080",
    // BPA 1.0-rc2 (step 14a): the in-process UBTP binding
    "STD-PROTO-001",
    "STD-PROTO-002",
    "STD-PROTO-010",
    "STD-PROTO-011",
    "STD-PROTO-012",
    "STD-PROTO-013",
    "STD-PROTO-020",
    // BPA 1.0-rc4 (step 18b): versioning messages and introspection queries
    "STD-PROTO-014",
    "STD-PROTO-015",
    // BPA 1.0-rc5 (step 18d): replay from the journal's snapshots (implemented in step 18b)
    "STD-CTX-012",
    // BPA 1.0-rc6 (step 18d-3a): revert resolutions, timer effects of events subscriptions
    "STD-VER-070",
    "STD-TIME-050",
    // BPA 1.0-rc7 (step 18d-3b): the sheets of the rule binding
    "STD-TIME-040",
    // BPA 1.0-rc8 (PH-2 step 3d, DEC-098): matching and match records
    "STD-KIND-027",
    "STD-KIND-028",
    // BPA 1.0-rc8 (PH-2 step 3c, DEC-098): periods, close artefacts, re-evaluation and restatement
    "STD-KIND-025",
    "STD-KIND-026",
    "STD-TIME-041",
    "STD-TIME-042",
    // the merge validation of 1.0-rc1 (DEC-041), claimed so that VER-CONF-1108 runs
    "STD-VER-055",
    // BPA 1.0-rc9 (PH-2 step 4e, DEC-101): the ledger mechanisms of PH-2 step 3 as
    // standardised — double entry per amount field, stored calendars and rates, ledger
    // hierarchies, statement ingestion, balance projections, composite idempotency
    "STD-KIND-024",
    "STD-KIND-029",
    "STD-KIND-030",
    "STD-KIND-031",
    "STD-KIND-032",
    "STD-KIND-033",
    "STD-EXPR-005",
    "STD-TXN-040",
    "STD-CLS-041",
    "STD-FND-023",
    "STD-ERR-002",
    // BPA 1.0-rc9 (PH-2 steps 4a–4c, DEC-101): delegations and approval requirements
    "STD-TXN-060",
    "STD-LGS-041",
    "STD-LGS-042",
    "STD-LGS-043",
    // BPA 1.0-rc9 (PH-2 step 5a, DEC-103): decision tables and `run.decision`
    "STD-LGS-040",
    "STD-ISA-053",
    // BPA 1.0-rc9 (PH-2 step 5c, DEC-103): simulation of rule changes
    "STD-LGS-044",
    // BPA 1.0-rc10 (PH-2 step 6b, DEC-105): effects after commit, pre-commit calls and
    // connector calls, bulk processes
    "STD-TXN-050",
    "STD-TXN-051",
    "STD-TXN-070",
    "STD-ISA-090",
    // BPA 1.0-rc10 (PH-2 step 6c, DEC-105): sagas, their outcomes and timeouts
    "STD-TXN-080",
    "STD-TXN-081",
    // BPA 1.0-rc10 (PH-2 step 6d, DEC-105): workflows, human tasks and migration
    "STD-TXN-090",
    "STD-TXN-091",
    "STD-TXN-092",
    // BPA 1.0-rc10 (PH-2 step 6f, DEC-105): decision tables in sheets and guards, rule
    // attachments, rule tests, and change sets on the approval path of pending changes
    "STD-LGS-045",
    "STD-LGS-046",
    "STD-LGS-047",
    "STD-VER-020",
    "STD-VER-021",
    // BPA 1.0-rc10 (PH-2 step 6f): every vector of these clauses passes — the write
    // policy on protected branches, the timeline of an object with a create that has a
    // closed period (`valid: {from, to}`, finding M-7)
    "STD-VER-012",
    "STD-TIME-011",
    // BPA 1.0-rc8 (PH-2 step 7b, DEC-107): schema evolution — change classification,
    // the lens language, lens application and the totality check
    "STD-CLS-050",
    "STD-CLS-060",
    "STD-CLS-061",
    "STD-CLS-062",
    // BPA 1.0-rc11 (PH-2 step 7e, DEC-107): steps that cannot be executed
    "STD-TXN-093",
    // BPA 1.0-rc11 (PH-2 step 7c, DEC-107, DEC-108): Buk packages — manifest, archive,
    // content, provenance; ranges, resolution, conflicts; installation, plan, permissions,
    // namespaces; upgrade, rollback, removal; the verification record. Not claimed in
    // PH-2 (DEC-108): STD-PKG-024, -032, -041, -051, STD-ISA-101, STD-TXN-052
    "STD-PKG-001",
    "STD-PKG-002",
    "STD-PKG-003",
    "STD-PKG-004",
    "STD-PKG-010",
    "STD-PKG-011",
    "STD-PKG-012",
    "STD-PKG-020",
    "STD-PKG-021",
    "STD-PKG-022",
    "STD-PKG-023",
    "STD-PKG-030",
    "STD-PKG-031",
    "STD-PKG-040",
    "STD-PKG-050",
    // BPA 1.0-rc12 (PH-3 step 2a, DEC-117, DEC-118): lenses on every read, class changes
    // on the protected lines and on subclasses — the schema steps an archive carries
    // (finding LN-6) and a rule whose result is null (finding LN-7)
    "STD-PROOF-070",
    "STD-EXPR-003",
];

/// Vectors of 1.0-rc12 whose clauses are claimed above and that the other parts of PH-3
/// step 2 make pass (DEC-118 item 1); part 2d removes the list when the parts are merged.
/// Part 2a (lenses and class changes) leaves none of its own here.
const RC12_PENDING: &[&str] = &[
    // part 2b — packages (scenarios with a clock, value types, opening entries, the trial
    // of a refused staging, the verification record), installing again after a revert,
    // the package requests of the protocol
    "VER-CONF-6353",
    "VER-CONF-6354",
    "VER-CONF-6355",
    "VER-CONF-6443",
    "VER-CONF-6527",
    "VER-CONF-6538",
    "VER-CONF-6563",
    "VER-CONF-6564",
    "VER-CONF-6625",
    "VER-CONF-6628",
    "VER-CONF-6629",
    "VER-CONF-6630",
    "VER-CONF-6631",
    "VER-CONF-6632",
    "VER-CONF-6633",
    "VER-CONF-6637",
    "VER-CONF-6638",
    "VER-CONF-6639",
    "VER-CONF-5673",
    "VER-CONF-6919",
    "VER-CONF-6920",
    "VER-CONF-6921",
    "VER-CONF-6922",
    "VER-CONF-6923",
    "VER-CONF-6924",
    // part 2c — approvers and reassignment, `ctx.principal`, the origin keys of the
    // cascade, `target_expr`, typed parameters and the L1 conversions, the business time
    // zone, the pending change of a deferred saga step
    "VER-CONF-2264",
    "VER-CONF-2838",
    "VER-CONF-3414",
    "VER-CONF-4594",
    "VER-CONF-4595",
    "VER-CONF-4596",
    "VER-CONF-4597",
    "VER-CONF-4598",
    "VER-CONF-4599",
    "VER-CONF-4600",
    "VER-CONF-4601",
    "VER-CONF-4602",
    "VER-CONF-4604",
    "VER-CONF-4968",
    "VER-CONF-4969",
    "VER-CONF-5148",
    "VER-CONF-5149",
    "VER-CONF-6895",
    "VER-CONF-6899",
    "VER-CONF-6900",
    "VER-CONF-6901",
    "VER-CONF-6902",
    "VER-CONF-6903",
    "VER-CONF-6904",
    "VER-CONF-6905",
    "VER-CONF-6906",
    "VER-CONF-6907",
    "VER-CONF-6908",
    "VER-CONF-6909",
    "VER-CONF-6915",
    "VER-CONF-6916",
    "VER-CONF-6917",
];

/// The clauses a vector verifies.
fn clauses(v: &serde_json::Value) -> Vec<String> {
    v["clauses"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| c.as_str().map(str::to_string))
        .collect()
}

/// The vector identifiers of a release, from the `files` of its manifest.
fn released(standard: &Path, version: &str) -> std::collections::BTreeSet<String> {
    let text =
        std::fs::read_to_string(standard.join("release").join(version).join("manifest.json"))
            .expect("release manifest");
    let m: serde_json::Value = serde_json::from_str(&text).expect("manifest json");
    m["files"]
        .as_array()
        .expect("files")
        .iter()
        .filter_map(|f| f["path"].as_str())
        .filter(|p| p.starts_with("vectors/") && p.ends_with(".json"))
        .filter_map(|p| {
            p.rsplit('/')
                .next()
                .map(|n| n.trim_end_matches(".json").to_string())
        })
        .collect()
}

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).expect("vectors directory") {
        let p = e.expect("entry").path();
        if p.is_dir() {
            files(&p, out);
        } else if p.extension().is_some_and(|x| x == "json") {
            out.push(p);
        }
    }
}

#[test]
fn every_vector_passes_in_memory() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../standard/vectors");
    let mut paths = Vec::new();
    files(&dir, &mut paths);
    paths.sort();
    assert!(paths.len() >= 1_000, "{} vectors found", paths.len());
    ubos_dvm::memory::install_probe(|| ALLOC.allocated());
    let mut adapter = Adapter::new().expect("adapter");
    let mut failures = Vec::new();
    let mut skipped = 0usize;
    let superseded = superseded(&dir);
    let claimed = released(&dir.join(".."), CLAIMED_RELEASE);
    let next = released(&dir.join(".."), NEXT_RELEASE);
    for p in &paths {
        let v: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(p).expect("read")).expect("json");
        // every vector of a claimed profile must pass outright: a "not applicable" outcome
        // (an unsupported operation, STD-CONF-005) is a failure here, since 1,227 of 1,227
        // pass (EXIT-1-02); a vector of an unclaimed profile is skipped
        // a vector outside the claimed release, or one a later release supersedes, is skipped
        let id = v["id"].as_str().unwrap_or_default();
        let implemented = next.contains(id)
            && clauses(&v)
                .iter()
                .all(|c| RC2_CLAUSES.contains(&c.as_str()));
        if (!claimed.contains(id) && !implemented)
            || superseded.contains(id)
            || RC12_PENDING.contains(&id)
        {
            skipped += 1;
            continue;
        }
        match run_vector(&mut adapter, &v, None) {
            Outcome::Pass => {}
            Outcome::Fail(d) => failures.push(format!("{} {d}", v["id"])),
            Outcome::NotApplicable(d) => failures.push(format!("{} not applicable: {d}", v["id"])),
        }
    }
    eprintln!(
        "conformance: {} vectors run, {skipped} skipped",
        paths.len() - skipped
    );
    assert!(
        failures.is_empty(),
        "{} of {} vectors fail ({skipped} outside the claimed release skipped):\n{}",
        failures.len(),
        paths.len(),
        failures.join("\n")
    );
}

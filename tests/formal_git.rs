use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use environment_lab::formal_git::{
    pinned_formal_git_model_ref, qualify_formal_git_checker, FormalGitOutcome,
    EXECUTION_MODE_CONTRACT_HARNESS, EXECUTION_MODE_UNAVAILABLE_RUNTIME,
};
use environment_lab::json::{parse_bounded_bytes, ParseLimits};
use environment_lab::receipt::EvaluationReceipt;

static NEXT: AtomicUsize = AtomicUsize::new(0);
struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "envlab-formal-git-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn formal_git_embargo_gate_remains_closed_and_no_proof_runner_is_copied() {
    let pin = pinned_formal_git_model_ref();
    assert!(!pin.corpus_public);
    assert!(!pin.security_disclosure_complete);
    assert!(!pin.release_gate_open());
    assert!(!pin.lean_binary_available);
    assert!(!pin.copied_proof_runner);
}

#[test]
fn formal_git_qualification_separates_formal_and_runtime_channels_and_kills_all_mutants() {
    let report = qualify_formal_git_checker().unwrap();
    assert!(report.passed);
    assert_eq!(report.execution_mode, EXECUTION_MODE_CONTRACT_HARNESS);
    assert_eq!(
        report.lean_binary_status,
        EXECUTION_MODE_UNAVAILABLE_RUNTIME
    );
    assert_eq!(
        report.upstream_corpus_gate_status,
        "blocked_unreleased_embargoed"
    );
    assert_eq!(report.specs.len(), 5);
    assert_eq!(report.controls.len(), 24);
    assert!(report.controls.iter().all(|c| c.passed));
    assert_eq!(report.counts.accounted(), report.counts.planned);
    assert_eq!(report.counts.accepted, 5);
    assert_eq!(report.counts.rejected_known_bad, 5);
    assert_eq!(report.counts.unavailable_lean_binary, 5);
    assert_eq!(report.counts.embargoed_upstream_corpus, 1);
    assert_eq!(report.counts.certificate_runtime_disagreement, 2);
    assert_eq!(report.counts.inconclusive_no_witness, 1);
    assert_eq!(report.mutants.len(), 8);
    assert!(report.mutants.iter().all(|m| m.killed));
    assert!(report.receipt_round_trip_verified);
    assert_eq!(
        EvaluationReceipt::from_json(&report.receipt.to_json()).unwrap(),
        report.receipt
    );

    let embargo = report
        .controls
        .iter()
        .find(|c| c.control_id == "embargoed_upstream_corpus_blocked")
        .unwrap();
    assert_eq!(
        embargo.observed_outcome,
        FormalGitOutcome::EmbargoedUpstreamCorpus
    );
}

#[test]
fn cli_qualify_formal_git_is_byte_identical_with_empty_complete_and_zero_home_leaks() {
    let temp = Temp::new();
    let run1 = temp.0.join("run1");
    let run2 = temp.0.join("run2");
    for out in [&run1, &run2] {
        let status = Command::new(env!("CARGO_BIN_EXE_environment-lab"))
            .args(["qualify-formal-git", "--out"])
            .arg(out)
            .output()
            .unwrap();
        assert!(
            status.status.success(),
            "{}",
            String::from_utf8_lossy(&status.stderr)
        );
    }
    for name in [
        "qualification.json",
        "receipt.json",
        "summary.md",
        "COMPLETE",
    ] {
        let b1 = fs::read(run1.join(name)).unwrap();
        let b2 = fs::read(run2.join(name)).unwrap();
        assert_eq!(b1, b2, "artifact `{name}` diverged between runs");
        let text = String::from_utf8_lossy(&b1);
        assert!(!text.contains("/home/"), "home path leaked in `{name}`");
    }
    assert_eq!(fs::metadata(run1.join("COMPLETE")).unwrap().len(), 0);
    let parsed_receipt = parse_bounded_bytes(
        &fs::read(run1.join("receipt.json")).unwrap(),
        ParseLimits::default(),
    )
    .unwrap();
    EvaluationReceipt::from_json(&parsed_receipt).unwrap();
}

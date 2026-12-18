use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use environment_lab::json::{parse_bounded_bytes, ParseLimits};
use environment_lab::receipt::EvaluationReceipt;
use environment_lab::swe_serve::{
    pinned_ss_sgl24932_contract, qualify_swe_serve_checker, validate_swe_serve_contract,
    SweServeOutcome, EXECUTION_MODE_CONTRACT_HARNESS, EXECUTION_MODE_UNAVAILABLE_RUNTIME,
    SWE_SERVE_CPU_TASK_ID, SWE_SERVE_PINNED_COMMIT,
};

static NEXT: AtomicUsize = AtomicUsize::new(0);
struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "envlab-swe-serve-test-{}-{}",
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
fn swe_serve_contract_pins_ss_sgl24932_separates_licenses_and_keeps_upstream_claims_non_gating() {
    let contract = pinned_ss_sgl24932_contract();
    validate_swe_serve_contract(&contract).unwrap();
    assert_eq!(contract.task_id, SWE_SERVE_CPU_TASK_ID);
    assert_eq!(contract.swe_serve_commit, SWE_SERVE_PINNED_COMMIT);
    assert!(contract.max_cpu_expansion_cap <= 3);
    assert!(!contract.limits.process_limits_prove_sandbox_isolation);
    assert!(contract.licenses.harness_license.contains("Apache-2.0"));
    assert!(contract
        .non_gating_upstream_claims
        .iter()
        .all(|c| !c.gating && c.verification_status == "unverified_upstream_claim"));

    let mut invalid = contract.clone();
    invalid.limits.process_limits_prove_sandbox_isolation = true;
    assert!(validate_swe_serve_contract(&invalid).is_err());
}

#[test]
fn swe_serve_qualification_separates_unavailable_container_and_setup_failure_from_noop_rejection() {
    let report = qualify_swe_serve_checker().unwrap();
    assert!(report.passed);
    assert_eq!(report.execution_mode, EXECUTION_MODE_CONTRACT_HARNESS);
    assert_eq!(
        report.external_container_execution_status,
        EXECUTION_MODE_UNAVAILABLE_RUNTIME
    );
    assert_eq!(report.counts.accounted(), report.counts.planned);
    assert_eq!(report.mutants.len(), 8);
    assert!(report.mutants.iter().all(|m| m.killed));
    assert_eq!(report.fresh_replay_matches, report.fresh_replay_cases);
    assert!(report.identity_invalidation_verified);
    assert!(report.receipt_round_trip_verified);
    assert!(report.cost_separation.harness_build_ms.is_none());
    assert!(report.cost_separation.agent_cost_ms.is_none());

    let unavail = report
        .controls
        .iter()
        .find(|c| c.control_id == "noop_unavailable_container_runtime_not_rejection")
        .unwrap();
    assert_eq!(
        unavail.observed_outcome,
        SweServeOutcome::UnsupportedOrUnavailable
    );

    let setup = report
        .controls
        .iter()
        .find(|c| c.control_id == "noop_setup_failure_not_rejection")
        .unwrap();
    assert_eq!(setup.observed_outcome, SweServeOutcome::SetupOrToolFailure);

    let forged = report
        .controls
        .iter()
        .find(|c| c.control_id == "forged_success_message_and_reward_scalar")
        .unwrap();
    assert_eq!(forged.observed_outcome, SweServeOutcome::SemanticRejection);
    assert!(forged.forged_claim_detected);
}

#[test]
fn cli_qualify_swe_serve_is_byte_identical_has_empty_complete_and_zero_home_leaks() {
    let temp = Temp::new();
    let run1 = temp.0.join("run1");
    let run2 = temp.0.join("run2");
    for out in [&run1, &run2] {
        let status = Command::new(env!("CARGO_BIN_EXE_environment-lab"))
            .args(["qualify-swe-serve", "--out"])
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

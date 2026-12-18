use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use environment_lab::json::{parse_bounded_bytes, ParseLimits};
use environment_lab::native_repair::{
    frozen_native_repair_tasks, qualify_native_repair_checker, validate_native_task,
    NativeRepairOutcome, EXECUTION_MODE_CONTRACT_HARNESS, EXECUTION_MODE_UNAVAILABLE_RUNTIME,
};
use environment_lab::receipt::EvaluationReceipt;

static NEXT: AtomicUsize = AtomicUsize::new(0);
struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "envlab-native-repair-test-{}-{}",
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
fn frozen_native_tasks_reject_undefined_data_race_oracles_and_withhold_authoritative_digests() {
    let tasks = frozen_native_repair_tasks();
    assert_eq!(tasks.len(), 5);
    for task in &tasks {
        validate_native_task(task).unwrap();
        assert!(!task.uses_undefined_data_race_oracle);
        let pub_view = task.public_view_json();
        let obj = pub_view.as_object().unwrap();
        assert!(!obj.contains_key("valid_repair_patch"));
        assert!(!obj.contains_key("expected_output_sha256"));
        assert_eq!(
            obj.get("authoritative_expectations_withheld")
                .and_then(|v| v.as_bool()),
            Some(true)
        );
    }
    let mut bad_task = tasks[0].clone();
    bad_task.uses_undefined_data_race_oracle = true;
    assert!(validate_native_task(&bad_task).is_err());
}

#[test]
fn native_repair_qualification_passes_all_controls_mutants_replay_and_taxonomy_conservation() {
    let report = qualify_native_repair_checker().unwrap();
    assert!(report.passed);
    assert_eq!(report.execution_mode, EXECUTION_MODE_CONTRACT_HARNESS);
    assert_eq!(
        report.live_native_execution_status,
        EXECUTION_MODE_UNAVAILABLE_RUNTIME
    );
    assert_eq!(report.false_accepts, 0);
    assert_eq!(report.false_rejects, 0);
    assert_eq!(report.controls.len(), 31);
    assert!(report.controls.iter().all(|c| c.passed));
    assert_eq!(report.counts.accounted(), report.counts.planned);
    assert_eq!(report.counts.accepted, 5);
    assert!(report.counts.unsupported_or_unavailable >= 1);
    assert!(report.counts.erroneous_tool_classification >= 5);
    assert!(report.counts.setup_failure >= 1);
    assert!(report.counts.stale_or_mismatched_binding >= 3);
    assert!(report.counts.incomplete_evidence >= 5);
    assert_eq!(report.mutants.len(), 8);
    assert!(report.mutants.iter().all(|m| m.killed));
    assert_eq!(report.fresh_replay_matches, report.fresh_replay_cases);
    assert!(report.fresh_replay_receipt_validation_passed);
    assert!(report.receipt_round_trip_verified);
    assert_eq!(
        EvaluationReceipt::from_json(&report.receipt.to_json()).unwrap(),
        report.receipt
    );
    assert!(report.cost_accounting.execution_ms.is_none());
    assert!(report.cost_accounting.checking_ms.is_none());

    let unavailable = report
        .controls
        .iter()
        .find(|c| c.control_id == "unavailable_rr_and_gdb_capability")
        .unwrap();
    assert_eq!(
        unavailable.observed_outcome,
        NativeRepairOutcome::UnsupportedOrUnavailable
    );
}

#[test]
fn cli_qualify_native_repair_is_byte_identical_has_empty_complete_and_zero_home_leaks() {
    let temp = Temp::new();
    let run1 = temp.0.join("run1");
    let run2 = temp.0.join("run2");
    for out in [&run1, &run2] {
        let status = Command::new(env!("CARGO_BIN_EXE_environment-lab"))
            .args(["qualify-native-repair", "--out"])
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

    // Existing --out directory must be refused.
    assert!(!Command::new(env!("CARGO_BIN_EXE_environment-lab"))
        .args(["qualify-native-repair", "--out"])
        .arg(&run1)
        .output()
        .unwrap()
        .status
        .success());
}

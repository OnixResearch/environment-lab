use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use environment_lab::chronological::{
    compare_chronological_observations, validate_utf16_range, ADOPTION_DECISION_DEFERRED,
    EXECUTION_MODE_CONTRACT_HARNESS, EXECUTION_MODE_UNAVAILABLE_RUNTIME,
};
use environment_lab::json::{parse_bounded_bytes, ParseLimits};
use environment_lab::receipt::EvaluationReceipt;

static NEXT: AtomicUsize = AtomicUsize::new(0);
struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "envlab-chrono-test-{}-{}",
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
fn utf16_range_validator_accepts_surrogate_pairs_and_rejects_surrogate_splits() {
    let text = "a🔍b";
    // 'a' = 1 u16 [0..1], '🔍' = 2 u16 [1..3], 'b' = 1 u16 [3..4]
    assert_eq!(validate_utf16_range(text, 1, 3).unwrap(), "🔍");
    assert!(validate_utf16_range(text, 2, 3).is_err());
    assert!(validate_utf16_range(text, 1, 2).is_err());
    assert!(validate_utf16_range(text, 3, 2).is_err());
    assert!(validate_utf16_range(text, 0, 5).is_err());
}

#[test]
fn chronological_comparison_passes_all_validator_controls_and_defers_adoption_without_live_trials()
{
    let report = compare_chronological_observations().unwrap();
    assert!(report.passed);
    assert_eq!(report.execution_mode, EXECUTION_MODE_CONTRACT_HARNESS);
    assert_eq!(
        report.live_model_trials_status,
        EXECUTION_MODE_UNAVAILABLE_RUNTIME
    );
    assert_eq!(
        report.voice_interface_usability_status,
        EXECUTION_MODE_UNAVAILABLE_RUNTIME
    );
    assert_eq!(report.adoption_decision, ADOPTION_DECISION_DEFERRED);
    assert_eq!(report.arm_summaries.len(), 3);
    for s in &report.arm_summaries {
        assert_eq!(s.accounted(), s.planned);
        assert_eq!(s.planned, 6);
    }
    assert_eq!(report.validator_controls.len(), 14);
    assert!(report.validator_controls.iter().all(|c| c.passed));
    assert!(report.receipt_round_trip_verified);
    assert_eq!(
        EvaluationReceipt::from_json(&report.receipt.to_json()).unwrap(),
        report.receipt
    );
}

#[test]
fn cli_compare_chronological_observations_is_byte_identical_with_empty_complete_and_no_home_leaks()
{
    let temp = Temp::new();
    let run1 = temp.0.join("run1");
    let run2 = temp.0.join("run2");
    for out in [&run1, &run2] {
        let status = Command::new(env!("CARGO_BIN_EXE_environment-lab"))
            .args(["compare-chronological-observations", "--out"])
            .arg(out)
            .output()
            .unwrap();
        assert!(
            status.status.success(),
            "{}",
            String::from_utf8_lossy(&status.stderr)
        );
    }
    for name in ["comparison.json", "receipt.json", "summary.md", "COMPLETE"] {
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

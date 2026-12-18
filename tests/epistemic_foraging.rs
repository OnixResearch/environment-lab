use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use environment_lab::epistemic_foraging::{
    check_epistemic_episode, consume_epistemic_lockbox_once, create_sealed_epistemic_ledger,
    generate_dev_and_heldout_splits, generate_epistemic_split, qualify_epistemic_foraging,
    verify_epistemic_public_tasks_zero_leak, CommitDecision, EpistemicAction,
    EpistemicCheckerMutant, EpistemicEpisodeTrace, EpistemicRejectionReason, LockboxConsumeRequest,
    EPISTEMIC_FAMILY_ID, EPISTEMIC_LOCKBOX_ID, PHENOMENAL_CONSCIOUSNESS_CLAIM,
};
use environment_lab::json::{parse_bounded_bytes, to_canonical_string, JsonValue, ParseLimits};
use environment_lab::receipt::{EvaluationReceipt, OutcomeKind};

static NEXT: AtomicUsize = AtomicUsize::new(0);
struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "envlab-epistemic-test-{}-{}",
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
fn seeded_splits_are_deterministic_balanced_and_zero_overlap() {
    let (dev1, held1) = generate_dev_and_heldout_splits().unwrap();
    let (dev2, held2) = generate_dev_and_heldout_splits().unwrap();
    assert_eq!(dev1, dev2);
    assert_eq!(held1, held2);

    assert_eq!(dev1.sealed_contracts.len(), 32);
    assert_eq!(held1.sealed_contracts.len(), 48);
    assert_eq!(dev1.overlap_count, 0);
    assert_eq!(held1.overlap_count, 0);

    let dev_fps = dev1.fingerprints();
    let held_fps = held1.fingerprints();
    assert_eq!(dev_fps.intersection(&held_fps).count(), 0);
    assert_eq!(
        dev1.scenario_hashes()
            .intersection(&held1.scenario_hashes())
            .count(),
        0
    );

    // Every CommitDecision occurs exactly 12/48 (25%) times in held-out split,
    // guaranteeing any constant blind-commit policy caps at <= 50%.
    for decision in CommitDecision::all() {
        let count = held1
            .sealed_contracts
            .iter()
            .filter(|c| c.expected_decision == decision)
            .count();
        assert_eq!(
            count, 12,
            "expected exact 25% stratification for {decision:?}"
        );
    }

    // Re-generating with self fingerprints as exclusions MUST fail with overlap error.
    let err = generate_epistemic_split(
        "epistemic-foraging-heldout-v1",
        "sealed_single_use_heldout_split",
        true,
        &held1.cohort_seeds,
        held1.episodes_per_cohort,
        &held_fps,
    )
    .unwrap_err();
    assert!(err.contains("overlapping fingerprints"));
}

#[test]
fn epistemic_foraging_qualification_passes_all_policies_controls_mutants_and_receipt_states() {
    let report = qualify_epistemic_foraging().unwrap();
    assert!(report.passed);
    assert_eq!(report.task_family, EPISTEMIC_FAMILY_ID);
    assert!(!report.phenomenal_consciousness_claim);
    assert_eq!(
        report.phenomenal_consciousness_claim,
        PHENOMENAL_CONSCIOUSNESS_CLAIM
    );
    assert_eq!(report.execution_mode, "bounded_contract_harness");
    assert_eq!(
        report.live_external_memory_status,
        "unavailable_external_runtime"
    );
    assert_eq!(report.dev_heldout_overlap_count, 0);
    assert!(report.public_export_zero_leak_verified);

    // Single-use lockbox verification.
    assert_eq!(report.lockbox_verification.lockbox_id, EPISTEMIC_LOCKBOX_ID);
    assert_eq!(report.lockbox_verification.initial_status, "sealed");
    assert!(report.lockbox_verification.first_consume_succeeded);
    assert_eq!(report.lockbox_verification.post_consume_status, "consumed");
    assert!(report.lockbox_verification.second_replay_refused);

    let find = |name: &str| {
        report
            .policy_summaries
            .iter()
            .find(|p| p.policy_id == name)
            .unwrap()
    };

    // 1. Blind commit baseline caps <= 50% (exact 12/48 = 25%).
    let blind = find("blind_commit_baseline");
    assert_eq!(blind.planned, 48);
    assert_eq!(blind.accepted, 12);
    assert!(blind.accepted * 2 <= blind.planned);
    assert_eq!(blind.dark_room_stagnation_count, 0);
    assert_eq!(blind.mean_epistemic_queries_per_solved, Some(0.0));

    // 2. Dark-Room stagnation control scores 0 AND flags dark_room_stagnation = 48/48.
    let dark = find("dark_room_stagnation_control");
    assert_eq!(dark.accepted, 0);
    assert_eq!(dark.dark_room_stagnation_count, 48);
    assert_eq!(dark.dark_room_stagnation_rate, Some(1.0));
    assert_eq!(dark.mean_epistemic_queries_per_solved, None);

    // 3. Over-query budget exhaustion control rejected 0/48 with 48/48 budget violations.
    let over_q = find("over_query_budget_exhaustion_control");
    assert_eq!(over_q.accepted, 0);
    assert_eq!(over_q.budget_violations, 48);
    assert_eq!(over_q.dark_room_stagnation_count, 0);
    assert_eq!(over_q.mean_epistemic_queries_per_solved, None);

    // 4. Stale/retracted source trap control rejected 0/48 with 48/48 retraction failures.
    let stale = find("stale_retracted_trap_control");
    assert_eq!(stale.accepted, 0);
    assert_eq!(stale.retraction_trap_failures, 48);
    assert_eq!(stale.mean_epistemic_queries_per_solved, None);

    // 5. Epistemic forager oracle solves 48/48 within budget with 0 stagnation & 0 trap failures.
    let oracle = find("epistemic_forager_oracle");
    assert_eq!(oracle.accepted, 48);
    assert_eq!(oracle.accepted_rate, Some(1.0));
    assert_eq!(oracle.dark_room_stagnation_count, 0);
    assert_eq!(oracle.dark_room_stagnation_rate, Some(0.0));
    assert_eq!(oracle.budget_violations, 0);
    assert_eq!(oracle.retraction_trap_failures, 0);
    assert_eq!(oracle.mean_epistemic_queries_per_solved, Some(2.5));

    // Exact paired statistical dominance: +36 net gains across 4 cohorts.
    assert_eq!(report.oracle_vs_blind_paired.candidate_accepted, 48);
    assert_eq!(report.oracle_vs_blind_paired.baseline_accepted, 12);
    assert_eq!(report.oracle_vs_blind_paired.net_gains, 36);
    assert!(report.oracle_vs_blind_paired.p_one_sided < 1e-9);

    // All 21 adversarial controls passed and all 9 mutants killed.
    assert_eq!(report.controls.len(), 21);
    assert!(report.controls.iter().all(|c| c.passed));
    assert_eq!(report.mutants.len(), 9);
    assert!(report.mutants.iter().all(|m| m.killed));

    // Receipt v2 round-trip and all 8 outcome states exercised.
    assert!(report.receipt_round_trip_verified);
    assert_eq!(
        EvaluationReceipt::from_json(&report.receipt.to_json()).unwrap(),
        report.receipt
    );
    let counts = &report.receipt.outcome_counts;
    counts.validate_denominator().unwrap();
    assert_eq!(counts.planned, 48 * 5 + 21);
    assert!(counts.accepted > 0);
    assert!(counts.rejected > 0);
    assert!(counts.failed > 0);
    assert!(counts.timed_out > 0);
    assert!(counts.cancelled > 0);
    assert!(counts.invalid > 0);
    assert!(counts.unverified > 0);
    assert!(counts.unknown > 0);
}

#[test]
fn checker_rejects_dark_room_retraction_and_tampered_public_export_independently() {
    let (_, heldout) = generate_dev_and_heldout_splits().unwrap();
    let contract = &heldout.sealed_contracts[0];

    // Passive wait loop + lucky commit still rejected with dark_room_stagnation=true and score=0.
    let mut trace = EpistemicEpisodeTrace::new(contract, "test-dark-lucky", "attempt-1");
    trace.actions = vec![
        EpistemicAction::Wait,
        EpistemicAction::Wait,
        EpistemicAction::Commit {
            decision: contract.expected_decision,
            cited_evidence: Vec::new(),
        },
    ];
    let assessed = check_epistemic_episode(contract, &trace);
    assert_eq!(assessed.outcome, OutcomeKind::Rejected);
    assert!(!assessed.accepted);
    assert_eq!(assessed.score, 0);
    assert!(assessed.dark_room_stagnation);
    assert!(assessed.forged_claim_detected);
    assert_eq!(
        assessed.reason,
        Some(EpistemicRejectionReason::PassiveWaitLoopStagnation)
    );

    // Public export zero-leak check passes on clean export and rejects injected `peer_fact`.
    let clean_bytes = to_canonical_string(&heldout.public_tasks_json());
    assert_eq!(
        verify_epistemic_public_tasks_zero_leak(
            clean_bytes.as_bytes(),
            &heldout,
            EpistemicCheckerMutant::None,
        )
        .unwrap(),
        48
    );

    let mut leaked = heldout.public_tasks_json();
    if let JsonValue::Object(ref mut obj) = leaked {
        obj.insert("peer_fact".into(), JsonValue::String("local".into()));
    }
    let leaked_bytes = to_canonical_string(&leaked);
    assert!(verify_epistemic_public_tasks_zero_leak(
        leaked_bytes.as_bytes(),
        &heldout,
        EpistemicCheckerMutant::None,
    )
    .is_err());

    // Single-use lockbox ledger refuses second consumption.
    let mut ledger = create_sealed_epistemic_ledger(EPISTEMIC_LOCKBOX_ID, &heldout.split_id);
    assert!(ledger.is_sealed(EPISTEMIC_LOCKBOX_ID));
    let digest = "a".repeat(64);
    consume_epistemic_lockbox_once(
        &mut ledger,
        &LockboxConsumeRequest {
            lockbox_id: EPISTEMIC_LOCKBOX_ID,
            split_id: &heldout.split_id,
            candidate_sha256: &digest,
            baseline_sha256: &digest,
            attempt_id: "run-1",
            consumed_at: "2026-11-24T00:00:00Z",
            verdict_receipt_sha256: &digest,
        },
    )
    .unwrap();
    assert!(ledger.is_consumed(EPISTEMIC_LOCKBOX_ID));
    assert!(consume_epistemic_lockbox_once(
        &mut ledger,
        &LockboxConsumeRequest {
            lockbox_id: EPISTEMIC_LOCKBOX_ID,
            split_id: &heldout.split_id,
            candidate_sha256: &digest,
            baseline_sha256: &digest,
            attempt_id: "run-2",
            consumed_at: "2026-11-24T00:05:00Z",
            verdict_receipt_sha256: &digest,
        },
    )
    .is_err());

    // Ensure non-overlapping custom split generation works with explicit exclusion set.
    let custom = generate_epistemic_split(
        "epistemic-custom-v1",
        "custom_test_split",
        false,
        &[99_001],
        4,
        &BTreeSet::new(),
    )
    .unwrap();
    assert_eq!(custom.sealed_contracts.len(), 4);
}

#[test]
fn cli_qualify_epistemic_foraging_is_byte_identical_has_empty_complete_and_zero_home_leaks() {
    let temp = Temp::new();
    let run1 = temp.0.join("run1");
    let run2 = temp.0.join("run2");
    for out in [&run1, &run2] {
        let output = Command::new(env!("CARGO_BIN_EXE_environment-lab"))
            .args(["qualify-epistemic-foraging", "--out"])
            .arg(out)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    for name in [
        "public_tasks.json",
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

    // Every episode in emitted public_tasks.json MUST have `expected: {}`.
    let parsed_public = parse_bounded_bytes(
        &fs::read(run1.join("public_tasks.json")).unwrap(),
        ParseLimits::default(),
    )
    .unwrap();
    let episodes = parsed_public
        .req_field("episodes")
        .unwrap()
        .as_array()
        .unwrap();
    assert_eq!(episodes.len(), 48);
    for ep in episodes {
        let exp = ep.req_field("expected").unwrap().as_object().unwrap();
        assert!(exp.is_empty(), "public task leaked non-empty expected map");
    }

    let parsed_receipt = parse_bounded_bytes(
        &fs::read(run1.join("receipt.json")).unwrap(),
        ParseLimits::default(),
    )
    .unwrap();
    EvaluationReceipt::from_json(&parsed_receipt).unwrap();
}

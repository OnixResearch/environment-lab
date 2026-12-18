use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use environment_lab::consumers::{
    compare_two_consumers, parse_family_contracts, parse_live_rust_receipts,
    parse_python_sim_receipts, parse_two_consumer_manifest, verify_corpus_digests,
    ConsumerRowStatus, ADAPTER_TIMING_SCHEMA, PINNED_LIVE_RUST_COMMIT, PINNED_SWARM_BINARY_SHA256,
    PINNED_WAVE_E_RSI_COMMIT, PROFILE_LIVE_RUST_EVAL, PROFILE_PYTHON_SIM,
    TWO_CONSUMER_COMPARISON_SCHEMA, TWO_CONSUMER_RECEIPTS_BUNDLE_SCHEMA,
};
use environment_lab::json::{parse_bounded, ParseLimits};
use environment_lab::receipt::EvaluationReceipt;
use environment_lab::rsi::Condition;

fn corpus_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("populations/two-consumer-nontrivial-v1")
}

fn load_report() -> (
    environment_lab::consumers::TwoConsumerManifest,
    environment_lab::consumers::TwoConsumerComparisonReport,
) {
    let dir = corpus_dir();
    let limits = ParseLimits::default();
    let manifest_bytes = fs::read(dir.join("manifest.json")).expect("read manifest");
    let manifest = parse_two_consumer_manifest(&manifest_bytes, limits).expect("parse manifest");
    let eff = manifest.effective_limits.parse_limits();
    let contracts_bytes = fs::read(dir.join("task_contracts.json")).expect("read contracts");
    let py_val_bytes = fs::read(dir.join("python_sim_receipts.json")).expect("read py_val");
    let py_shared_bytes =
        fs::read(dir.join("python_sim_shared_suite_receipts.json")).expect("read py_shared");
    let det_bytes = fs::read(dir.join("live_rust_det_receipts.json")).expect("read det");
    let prod_bytes = fs::read(dir.join("live_rust_prod_receipts.json")).expect("read prod");

    let contracts = parse_family_contracts(&contracts_bytes, eff).expect("parse contracts");
    let py_val = parse_python_sim_receipts(&py_val_bytes, eff).expect("parse py_val");
    let py_shared = parse_python_sim_receipts(&py_shared_bytes, eff).expect("parse py_shared");
    let live_det = parse_live_rust_receipts(&det_bytes, eff).expect("parse det");
    let live_prod = parse_live_rust_receipts(&prod_bytes, eff).expect("parse prod");

    let report = compare_two_consumers(
        &manifest,
        &contracts,
        &py_val,
        &py_shared,
        &live_det,
        &live_prod,
        &contracts_bytes,
        &py_val_bytes,
        &py_shared_bytes,
        &det_bytes,
        &prod_bytes,
    )
    .expect("compare_two_consumers");
    (manifest, report)
}

fn temp_dir(prefix: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("{prefix}-{}-{nanos}", std::process::id()));
    fs::create_dir_all(&dir).expect("create temp parent");
    dir
}

#[test]
fn corpus_manifest_digests_pins_and_zero_home_leaks() {
    let dir = corpus_dir();
    for name in [
        "manifest.json",
        "task_contracts.json",
        "python_sim_receipts.json",
        "python_sim_shared_suite_receipts.json",
        "live_rust_det_receipts.json",
        "live_rust_prod_receipts.json",
    ] {
        let raw = fs::read_to_string(dir.join(name)).expect("read corpus file");
        assert!(
            !raw.contains("/home/"),
            "corpus file `{name}` leaked a local /home/ path"
        );
    }

    let (manifest, report) = load_report();
    assert_eq!(manifest.task_family, "nontrivial_local_vs_remote");
    assert_eq!(manifest.producer_commit, PINNED_WAVE_E_RSI_COMMIT);
    assert_eq!(manifest.profile_a.profile_id, PROFILE_PYTHON_SIM);
    assert_eq!(manifest.profile_a.consumer_commit, PINNED_WAVE_E_RSI_COMMIT);
    assert!(manifest.profile_a.rust_parity_defer);
    assert_eq!(manifest.profile_b.profile_id, PROFILE_LIVE_RUST_EVAL);
    assert_eq!(manifest.profile_b.consumer_commit, PINNED_LIVE_RUST_COMMIT);
    assert_eq!(
        manifest.profile_b.swarm_binary_sha256,
        PINNED_SWARM_BINARY_SHA256
    );
    assert_eq!(manifest.profile_b.triton_pin_misses, 0);
    assert_eq!(manifest.profile_b.triton_pin_rewritten, 0);
    assert_eq!(report.total_contracts, 224);
    assert_eq!(report.total_executed_receipts, 1024);
    assert!(report.passed);
}

#[test]
fn tampered_corpus_digest_is_rejected() {
    let dir = corpus_dir();
    let limits = ParseLimits::default();
    let manifest_bytes = fs::read(dir.join("manifest.json")).expect("read manifest");
    let manifest = parse_two_consumer_manifest(&manifest_bytes, limits).expect("parse manifest");
    let contracts_bytes = fs::read(dir.join("task_contracts.json")).expect("read contracts");
    let py_val_bytes = fs::read(dir.join("python_sim_receipts.json")).expect("read py_val");
    let py_shared_bytes =
        fs::read(dir.join("python_sim_shared_suite_receipts.json")).expect("read py_shared");
    let mut det_bytes = fs::read(dir.join("live_rust_det_receipts.json")).expect("read det");
    let prod_bytes = fs::read(dir.join("live_rust_prod_receipts.json")).expect("read prod");

    det_bytes[0] ^= b' ';
    let err = verify_corpus_digests(
        &manifest,
        &contracts_bytes,
        &py_val_bytes,
        &py_shared_bytes,
        &det_bytes,
        &prod_bytes,
    )
    .expect_err("tampered corpus must fail digest verification");
    assert!(err.contains("corpus digest mismatch"));
}

#[test]
fn profile_a_python_sim_exact_results_and_conservation() {
    let (_, report) = load_report();
    assert_eq!(report.profile_a_summaries.len(), 4);

    let find = |arm: &str, cond: Condition| {
        report
            .profile_a_summaries
            .iter()
            .find(|s| s.arm == arm && s.condition == cond)
            .expect("find summary")
    };

    let root_multi = find("root", Condition::Multi);
    let child_multi = find("binary_child_1", Condition::Multi);
    let root_solo = find("root", Condition::Solo);
    let child_solo = find("binary_child_1", Condition::Solo);

    assert_eq!(root_multi.counts.planned, 192);
    assert_eq!(root_multi.counts.accepted, 74);
    assert_eq!(root_multi.claim_disagreements, 0);
    assert!(root_multi.counts.validate_denominator().is_ok());

    assert_eq!(child_multi.counts.planned, 192);
    assert_eq!(child_multi.counts.accepted, 140);
    assert_eq!(child_multi.claim_disagreements, 0);
    assert!(child_multi.counts.validate_denominator().is_ok());

    assert_eq!(root_solo.counts.accepted, 146);
    assert_eq!(child_solo.counts.accepted, 146);
    assert_eq!(root_solo.claim_disagreements, 0);
    assert_eq!(child_solo.claim_disagreements, 0);

    let paired_multi = report
        .paired_comparisons
        .iter()
        .find(|p| p.comparison == "profile_a_python_sim_val_multi")
        .expect("paired multi");
    assert_eq!(paired_multi.counts.candidate_only_win, 86);
    assert_eq!(paired_multi.counts.baseline_only_win, 20);
    assert_eq!(paired_multi.net_gains, 66);
    assert!(paired_multi.stratified_exact_p_one_sided < 1e-10);
    assert_eq!(paired_multi.positive_cohorts, 8);
    assert_eq!(paired_multi.negative_cohorts, 0);

    let paired_solo = report
        .paired_comparisons
        .iter()
        .find(|p| p.comparison == "profile_a_python_sim_val_solo")
        .expect("paired solo");
    assert_eq!(paired_solo.discordant, 0);
    assert_eq!(paired_solo.net_gains, 0);
}

#[test]
fn profile_b_live_rust_det_and_prod_and_real_claim_disagreements() {
    let (_, report) = load_report();
    assert_eq!(report.profile_b_det_summaries.len(), 4);
    assert_eq!(report.profile_b_prod_summaries.len(), 4);

    let det_root_multi = &report.profile_b_det_summaries[0];
    let det_root_solo = &report.profile_b_det_summaries[1];
    let det_child_multi = &report.profile_b_det_summaries[2];
    let det_child_solo = &report.profile_b_det_summaries[3];

    // 4b det multi: 0 -> 0/16 due to 1000ms SimClock vs Live-Rust timing-scale mismatch,
    // while binary_child_1 transferred request_information routing on 7/8 remote_needed tasks.
    assert_eq!(det_root_multi.counts.accepted, 0);
    assert_eq!(det_root_multi.counts.timed_out, 14);
    assert_eq!(det_root_multi.remote_needed_with_request_info, Some(0));
    assert_eq!(det_child_multi.counts.accepted, 0);
    assert_eq!(det_child_multi.counts.timed_out, 15);
    assert_eq!(det_child_multi.remote_needed_with_request_info, Some(7));

    // 4b det solo: independent checker catches 2 REAL eval.rs budget_exhausted claim disagreements!
    assert_eq!(det_root_solo.producer_claimed_success, 8);
    assert_eq!(det_root_solo.counts.accepted, 7);
    assert_eq!(det_root_solo.counts.rejected, 1);
    assert_eq!(det_root_solo.claim_disagreements, 1);

    assert_eq!(det_child_solo.producer_claimed_success, 10);
    assert_eq!(det_child_solo.counts.accepted, 9);
    assert_eq!(det_child_solo.counts.rejected, 1);
    assert_eq!(det_child_solo.claim_disagreements, 1);

    assert_eq!(report.claim_disagreements.len(), 2);
    for d in &report.claim_disagreements {
        assert_eq!(d.profile_id, PROFILE_LIVE_RUST_EVAL);
        assert_eq!(d.population_slice, "live_rust_4b_det_16");
        assert_eq!(d.status, ConsumerRowStatus::Rejected);
        assert!(d.claimed_success);
        assert!(d.forged_success_detected);
        assert_eq!(d.reason.as_deref(), Some("budget_exceeded"));
        assert_eq!(d.budget_limit, Some(9));
        assert_eq!(d.budget_used, 10);
    }

    // 4c prod: 14 -> 14/16 multi, 10 -> 10/16 solo (0/0 drift), -33.15% mean multi latency,
    // and 16/16 multi episodes exceed frozen 1000ms threshold.
    let prod_root_multi = &report.profile_b_prod_summaries[0];
    let prod_root_solo = &report.profile_b_prod_summaries[1];
    let prod_child_multi = &report.profile_b_prod_summaries[2];
    let prod_child_solo = &report.profile_b_prod_summaries[3];

    assert_eq!(prod_root_multi.counts.accepted, 14);
    assert_eq!(prod_root_multi.counts.timed_out, 0);
    assert_eq!(prod_root_multi.strict_1000ms_timeout_exceedances, 16);
    assert_eq!(prod_child_multi.counts.accepted, 14);
    assert_eq!(prod_child_multi.counts.timed_out, 0);
    assert_eq!(prod_child_multi.strict_1000ms_timeout_exceedances, 16);
    assert_eq!(prod_root_solo.counts.accepted, 10);
    assert_eq!(prod_child_solo.counts.accepted, 10);
    assert_eq!(prod_root_solo.claim_disagreements, 0);
    assert_eq!(prod_child_solo.claim_disagreements, 0);
    assert!(report.prod_4c_mean_multi_latency_delta_ms < -700.0);
    assert!(report.prod_4c_mean_multi_latency_delta_pct < -30.0);
}

#[test]
fn shared_suite_cross_consumer_identity_and_boundary_controls_and_receipts() {
    let (_, report) = load_report();

    let sc = &report.shared_suite_cross_check;
    assert_eq!(sc.shared_scenarios, 32);
    assert_eq!(sc.exact_scenario_id_matches, 32);
    assert_eq!(sc.exact_frozen_hash_matches, 32);
    assert_eq!(sc.exact_normalized_parent_matches, 32);
    assert_eq!(sc.runtime_timeout_hash_overrides_in_4c, 16);
    assert_eq!(sc.python_sim_rules_multi_accepted, 16);
    assert_eq!(sc.python_sim_rules_solo_accepted, 32);
    assert_eq!(sc.python_sim_apr_multi_accepted, 16);
    assert_eq!(sc.python_sim_apr_solo_accepted, 32);
    assert!(sc.python_sim_multi_time_ms_max <= 100);
    assert!(sc.live_rust_4c_multi_time_ms_min > 1000);

    // Every single non-normal outcome class exercised and conserved across both local adapters
    assert_eq!(report.boundary_controls.len(), 13);
    assert!(report.boundary_controls.iter().all(|c| c.passed));
    let bt = &report.boundary_outcome_totals;
    assert!(bt.validate_denominator().is_ok());
    assert!(bt.accepted >= 2);
    assert!(bt.rejected >= 2);
    assert!(bt.failed >= 1);
    assert!(bt.timed_out >= 1);
    assert!(bt.cancelled >= 1);
    assert!(bt.unsupported >= 2);
    assert!(bt.inconclusive >= 2);
    assert!(bt.invalid >= 2);

    // All 12 emitted environment-lab.receipt.v2 receipts conserve denominators and round-trip cleanly
    assert_eq!(report.receipts.len(), 12);
    assert!(report.receipts_round_trip_verified);
    for rec in &report.receipts {
        assert!(rec.outcome_counts.validate_denominator().is_ok());
        let parsed = EvaluationReceipt::from_json(&rec.to_json()).expect("round-trip receipt");
        assert_eq!(&parsed, rec);
    }

    // Issue #4 honesty: keep adapters local where requirements diverge
    assert!(!report.reuse_assessment.extract_shared_adapter_package);
    assert!(report
        .reuse_assessment
        .dimensions
        .iter()
        .any(|d| d.dimension == "clock_and_timing_scale" && d.classification == "incompatible"));
    assert!(report
        .reuse_assessment
        .dimensions
        .iter()
        .any(|d| d.dimension == "budget_semantics" && d.classification == "incompatible"));
}

#[test]
fn cli_compare_consumer_profiles_is_byte_identical_and_writes_timing_provenance() {
    let bin = Path::new(env!("CARGO_BIN_EXE_environment-lab"));
    let root = temp_dir("envlab-two-consumer-cli");
    let out1 = root.join("run1");
    let out2 = root.join("run2");
    let timing_file = root.join("adapter-timing.json");

    let run1 = Command::new(bin)
        .args([
            "compare-consumer-profiles",
            "--corpus-dir",
            corpus_dir().to_str().expect("utf8 path"),
            "--timing-out",
            timing_file.to_str().expect("utf8 path"),
            "--out",
            out1.to_str().expect("utf8 path"),
        ])
        .output()
        .expect("execute run1");
    assert!(
        run1.status.success(),
        "run1 failed: {}",
        String::from_utf8_lossy(&run1.stderr)
    );

    let run2 = Command::new(bin)
        .args([
            "compare-consumer-profiles",
            "--corpus-dir",
            corpus_dir().to_str().expect("utf8 path"),
            "--out",
            out2.to_str().expect("utf8 path"),
        ])
        .output()
        .expect("execute run2");
    assert!(
        run2.status.success(),
        "run2 failed: {}",
        String::from_utf8_lossy(&run2.stderr)
    );

    for name in ["comparison.json", "receipts.json", "summary.md", "COMPLETE"] {
        let b1 = fs::read(out1.join(name)).expect("read out1");
        let b2 = fs::read(out2.join(name)).expect("read out2");
        assert_eq!(
            b1, b2,
            "artifact `{name}` was not byte-identical across 2 runs"
        );
        assert!(
            !String::from_utf8_lossy(&b1).contains("/home/"),
            "artifact `{name}` leaked a /home/ path"
        );
    }
    assert!(fs::read(out1.join("COMPLETE"))
        .expect("COMPLETE")
        .is_empty());

    let comp_val = parse_bounded(
        &fs::read_to_string(out1.join("comparison.json")).expect("read comparison"),
        ParseLimits::default(),
    )
    .expect("parse comparison.json");
    assert_eq!(
        comp_val.req_field("schema_version").unwrap().as_str(),
        Some(TWO_CONSUMER_COMPARISON_SCHEMA)
    );

    let rec_val = parse_bounded(
        &fs::read_to_string(out1.join("receipts.json")).expect("read receipts"),
        ParseLimits::default(),
    )
    .expect("parse receipts.json");
    assert_eq!(
        rec_val.req_field("schema_version").unwrap().as_str(),
        Some(TWO_CONSUMER_RECEIPTS_BUNDLE_SCHEMA)
    );

    let timing_raw = fs::read_to_string(&timing_file).expect("read timing");
    assert!(!timing_raw.contains("/home/"));
    let timing_val = parse_bounded(&timing_raw, ParseLimits::default()).expect("parse timing");
    assert_eq!(
        timing_val.req_field("schema_version").unwrap().as_str(),
        Some(ADAPTER_TIMING_SCHEMA)
    );
    assert_eq!(
        timing_val
            .req_field("profiles")
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        2
    );

    // Must refuse existing --out directory
    let overwrite = Command::new(bin)
        .args([
            "compare-consumer-profiles",
            "--corpus-dir",
            corpus_dir().to_str().expect("utf8 path"),
            "--out",
            out1.to_str().expect("utf8 path"),
        ])
        .output()
        .expect("execute overwrite");
    assert!(!overwrite.status.success());

    let _ = fs::remove_dir_all(&root);
}

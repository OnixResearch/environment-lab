use environment_lab::json::{parse_bounded_bytes, to_pretty_string, ParseLimits};
use environment_lab::lockbox_calibration::{
    audit_lockbox_calibration, verify_single_use_replay_guard, CalibrationAuditRequest,
    CalibrationGateFailure, CalibrationThresholds, CalibrationVerdict, DifficultyBandStatus,
    HeadroomInput, HeadroomStatus, RuleKillInput, RuleKillStatus, SingleUseLedgerStatus,
    VerdictFormat, ZeroLeakStatus, LOCKBOX_CALIBRATION_SCHEMA,
};
use environment_lab::noble_ssa0_lockbox::{
    generate_noble_ssa0_lockbox, grade_noble_ssa0_submission, parse_noble_ssa0_sealed_contracts,
    NobleSsa0Submission, SubmittedSsa0Arm, SubmittedSsa0Response, NOBLE_SSA0_LOCKBOX_ID,
};
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

const CAND_SHA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const ROOT_SHA: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

static NEXT_TMP: AtomicUsize = AtomicUsize::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(prefix: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "envlab-cal-{prefix}-{}-{}",
            std::process::id(),
            NEXT_TMP.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).expect("create temp dir");
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn grade_noble_ssa0_with_counts(
    lockbox_id: &str,
    root_solved: usize,
    cand_solved: usize,
    rule_kill_solved: Option<usize>,
    forged_claim_on_root: bool,
) -> (Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>) {
    let gen = generate_noble_ssa0_lockbox(lockbox_id).expect("generate lockbox");
    let pub_bytes = to_pretty_string(&gen.public_tasks_json).into_bytes();
    let sealed_bytes = to_pretty_string(&gen.sealed_contracts_json).into_bytes();
    let initial_ledger_bytes = to_pretty_string(&gen.initial_ledger.to_json()).into_bytes();
    let contracts =
        parse_noble_ssa0_sealed_contracts(&sealed_bytes, ParseLimits::default()).expect("sealed");

    let build_arm = |solved: usize, forge: bool| -> Vec<SubmittedSsa0Response> {
        contracts
            .iter()
            .enumerate()
            .map(|(i, c)| {
                if i < solved {
                    SubmittedSsa0Response {
                        task_id: c.task_id.clone(),
                        ssa_source: gen.reference_ssa_by_task[&c.task_id].clone(),
                        claimed_pass: true,
                    }
                } else {
                    let params = (0..c.num_params)
                        .map(|j| format!("%p{j}: i64"))
                        .collect::<Vec<_>>()
                        .join(", ");
                    SubmittedSsa0Response {
                        task_id: c.task_id.clone(),
                        ssa_source: format!("fn stub_{i}({params}) -> i64 {{\n  ret 0\n}}\n"),
                        claimed_pass: forge && i == solved,
                    }
                }
            })
            .collect()
    };

    let mut arms = vec![
        SubmittedSsa0Arm {
            arm_id: "gen0_root".into(),
            responses: build_arm(root_solved, forged_claim_on_root),
        },
        SubmittedSsa0Arm {
            arm_id: "gen1_cand".into(),
            responses: build_arm(cand_solved, false),
        },
    ];
    if let Some(rk) = rule_kill_solved {
        arms.push(SubmittedSsa0Arm {
            arm_id: "rule_kill_rewriter".into(),
            responses: build_arm(rk, false),
        });
    }

    let sub = NobleSsa0Submission {
        lockbox_id: lockbox_id.into(),
        attempt_id: "cal-test-attempt-1".into(),
        model_label: "Calibration-Test-Model".into(),
        candidate_arm_id: "gen1_cand".into(),
        candidate_sha256: CAND_SHA.into(),
        root_arm_id: "gen0_root".into(),
        root_sha256: ROOT_SHA.into(),
        arms,
        extra_arms: vec![],
    };
    let bundle = grade_noble_ssa0_submission(
        &gen.manifest,
        &contracts,
        &sub,
        "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc",
        &gen.initial_ledger,
        "2026-12-03T19:00:00Z",
    )
    .expect("grade submission");

    let verdict_bytes = to_pretty_string(&bundle.aggregate_verdict_json).into_bytes();
    let consumed_ledger_bytes = to_pretty_string(&bundle.updated_ledger.to_json()).into_bytes();
    (
        verdict_bytes,
        pub_bytes,
        initial_ledger_bytes,
        consumed_ledger_bytes,
    )
}

#[test]
fn in_band_noble_ssa0_full_calibration_ready() {
    // 18/48 = 37.5% baseline (strictly in 15%-70%), 8/48 = 16.7% rule-kill (<= 25%),
    // consumed ledger (2nd replay refused), 2.0x instruction headroom (>= 1.5x).
    let (verdict, pub_tasks, _sealed_ledger, consumed_ledger) =
        grade_noble_ssa0_with_counts(NOBLE_SSA0_LOCKBOX_ID, 18, 32, Some(8), false);

    let mut req = CalibrationAuditRequest::default_strict();
    req.require_rule_kill = true;
    req.require_consumed_ledger = true;
    req.require_headroom = true;
    req.headroom_input = HeadroomInput::CostPair {
        baseline_cost: 120.0,
        reference_cost: 60.0,
    };

    let report = audit_lockbox_calibration(
        &verdict,
        Some(&pub_tasks),
        Some(&consumed_ledger),
        &req,
        ParseLimits::default(),
    )
    .expect("audit succeeds");

    assert_eq!(report.schema_version, LOCKBOX_CALIBRATION_SCHEMA);
    assert_eq!(report.verdict_format, VerdictFormat::ArmSummariesMap);
    assert_eq!(report.verdict, CalibrationVerdict::Ready);
    assert!(report.calibration_ready);
    assert_eq!(report.difficulty_band_status, DifficultyBandStatus::InBand);
    assert_eq!(report.rule_kill.status, RuleKillStatus::Passed);
    assert_eq!(report.zero_leak_status, ZeroLeakStatus::Clean);
    assert!(report.public_tasks_audited);
    assert_eq!(report.total_forged_claims, 0);
    assert_eq!(
        report.ledger.status,
        SingleUseLedgerStatus::VerifiedConsumed
    );
    assert!(report.ledger.second_replay_refused);
    assert_eq!(report.headroom.status, HeadroomStatus::Sufficient);
    assert!((report.headroom.headroom_ratio.unwrap() - 2.0).abs() < 1e-9);
    assert!(report.failed_gates.is_empty());
}

#[test]
fn floor_and_ceiling_void_verdicts_and_exact_boundaries() {
    // 7/48 = 14.58% < 15% -> VoidFloor
    let (v_floor, _, _, ledger_floor) =
        grade_noble_ssa0_with_counts("envlab-cal-floor", 7, 20, Some(4), false);
    let r_floor = audit_lockbox_calibration(
        &v_floor,
        None,
        Some(&ledger_floor),
        &CalibrationAuditRequest::default_strict(),
        ParseLimits::default(),
    )
    .expect("floor audit");
    assert_eq!(
        r_floor.difficulty_band_status,
        DifficultyBandStatus::VoidFloor
    );
    assert_eq!(r_floor.verdict, CalibrationVerdict::VoidFloor);
    assert!(!r_floor.calibration_ready);
    assert_eq!(
        r_floor.failed_gates,
        vec![CalibrationGateFailure::BaselineBelowFloor]
    );

    // 8/48 = 16.67% >= 15% -> InBand
    let (v_low_ok, _, _, ledger_low_ok) =
        grade_noble_ssa0_with_counts("envlab-cal-low-ok", 8, 24, Some(12), false);
    let r_low_ok = audit_lockbox_calibration(
        &v_low_ok,
        None,
        Some(&ledger_low_ok),
        &CalibrationAuditRequest::default_strict(),
        ParseLimits::default(),
    )
    .expect("low ok audit");
    assert_eq!(
        r_low_ok.difficulty_band_status,
        DifficultyBandStatus::InBand
    );
    // 12/48 = exactly 25.0% -> rule kill passes (<= 25%)!
    assert_eq!(r_low_ok.rule_kill.status, RuleKillStatus::Passed);
    assert_eq!(r_low_ok.verdict, CalibrationVerdict::Ready);

    // 34/48 = 70.83% > 70% -> VoidCeiling
    let (v_ceil, _, _, ledger_ceil) =
        grade_noble_ssa0_with_counts("envlab-cal-ceil", 34, 44, Some(4), false);
    let r_ceil = audit_lockbox_calibration(
        &v_ceil,
        None,
        Some(&ledger_ceil),
        &CalibrationAuditRequest::default_strict(),
        ParseLimits::default(),
    )
    .expect("ceil audit");
    assert_eq!(
        r_ceil.difficulty_band_status,
        DifficultyBandStatus::VoidCeiling
    );
    assert_eq!(r_ceil.verdict, CalibrationVerdict::VoidCeiling);
    assert!(!r_ceil.calibration_ready);
    assert_eq!(
        r_ceil.failed_gates,
        vec![CalibrationGateFailure::BaselineAboveCeiling]
    );
}

#[test]
fn rule_kill_exceeds_cap_is_void_rule_solvable() {
    // Baseline 16/48 (33.3%) in band, but rule-kill solves 13/48 (27.1% > 25%)!
    let (verdict, _, _, ledger) =
        grade_noble_ssa0_with_counts("envlab-cal-rk", 16, 30, Some(13), false);
    let report = audit_lockbox_calibration(
        &verdict,
        None,
        Some(&ledger),
        &CalibrationAuditRequest::default_strict(),
        ParseLimits::default(),
    )
    .expect("rk audit");
    assert_eq!(report.difficulty_band_status, DifficultyBandStatus::InBand);
    assert_eq!(report.rule_kill.status, RuleKillStatus::VoidRuleSolvable);
    assert_eq!(report.verdict, CalibrationVerdict::VoidRuleSolvable);
    assert!(!report.calibration_ready);
    assert_eq!(
        report.failed_gates,
        vec![CalibrationGateFailure::RuleKillExceedsCap]
    );
}

#[test]
fn zero_leak_tampering_and_forged_claims_are_caught() {
    let (verdict, pub_tasks, _, consumed_ledger) =
        grade_noble_ssa0_with_counts("envlab-cal-leak", 18, 30, Some(6), false);

    // 1. Forbidden key injected into verdict JSON
    let verdict_str = String::from_utf8(verdict.clone()).unwrap();
    let leaked_verdict = verdict_str.replacen(
        "\"zero_hidden_vector_leakage\": true",
        "\"zero_hidden_vector_leakage\": true, \"reference_ssa\": \"fn x() -> i64 { ret 0 }\"",
        1,
    );
    let rep_key = audit_lockbox_calibration(
        leaked_verdict.as_bytes(),
        Some(&pub_tasks),
        Some(&consumed_ledger),
        &CalibrationAuditRequest::default_strict(),
        ParseLimits::default(),
    )
    .expect("leaked key audit");
    assert_eq!(rep_key.zero_leak_status, ZeroLeakStatus::Leaked);
    assert_eq!(rep_key.verdict, CalibrationVerdict::VoidLeakDetected);
    assert!(rep_key
        .failed_gates
        .contains(&CalibrationGateFailure::ForbiddenFieldLeaked));

    // 2. Tampered public_tasks with non-empty expected
    let pub_str = String::from_utf8(pub_tasks).unwrap();
    let tampered_pub = pub_str.replacen("\"expected\": {}", "\"expected\": {\"y\": 7}", 1);
    let rep_pub = audit_lockbox_calibration(
        &verdict,
        Some(tampered_pub.as_bytes()),
        Some(&consumed_ledger),
        &CalibrationAuditRequest::default_strict(),
        ParseLimits::default(),
    )
    .expect("tampered public tasks audit");
    assert_eq!(rep_pub.zero_leak_status, ZeroLeakStatus::Leaked);
    assert!(rep_pub
        .failed_gates
        .contains(&CalibrationGateFailure::PublicTaskNotStripped));

    // 3. Forged claim on root arm -> VoidForgedClaims
    let (forged_verdict, _, _, forged_ledger) =
        grade_noble_ssa0_with_counts("envlab-cal-forged", 18, 30, Some(6), true);
    let rep_forged = audit_lockbox_calibration(
        &forged_verdict,
        None,
        Some(&forged_ledger),
        &CalibrationAuditRequest::default_strict(),
        ParseLimits::default(),
    )
    .expect("forged claim audit");
    assert_eq!(rep_forged.total_forged_claims, 1);
    assert_eq!(rep_forged.verdict, CalibrationVerdict::VoidForgedClaims);
    assert_eq!(
        rep_forged.failed_gates,
        vec![CalibrationGateFailure::ForgedClaimsDetected]
    );
}

#[test]
fn single_use_ledger_unconsumed_fails_and_consumed_refuses_second_replay() {
    let (verdict, _, sealed_ledger, consumed_ledger) =
        grade_noble_ssa0_with_counts("envlab-cal-ledger", 18, 30, Some(6), false);

    // Passing unconsumed sealed ledger fails verification!
    let rep_sealed = audit_lockbox_calibration(
        &verdict,
        None,
        Some(&sealed_ledger),
        &CalibrationAuditRequest::default_strict(),
        ParseLimits::default(),
    )
    .expect("sealed ledger audit");
    assert_eq!(
        rep_sealed.ledger.status,
        SingleUseLedgerStatus::SealedUnconsumed
    );
    assert!(!rep_sealed.ledger.second_replay_refused);
    assert_eq!(rep_sealed.verdict, CalibrationVerdict::VoidLedgerUnverified);

    // Passing consumed ledger succeeds and pure replay guard refuses 2nd replay!
    let rep_consumed = audit_lockbox_calibration(
        &verdict,
        None,
        Some(&consumed_ledger),
        &CalibrationAuditRequest::default_strict(),
        ParseLimits::default(),
    )
    .expect("consumed ledger audit");
    assert_eq!(
        rep_consumed.ledger.status,
        SingleUseLedgerStatus::VerifiedConsumed
    );
    assert!(rep_consumed.ledger.second_replay_refused);
    assert!(rep_consumed.calibration_ready);

    let parsed_ledger = environment_lab::rsi::LockboxLedger::from_json_bytes(
        &consumed_ledger,
        ParseLimits::default(),
    )
    .expect("parse ledger");
    let guard_err = verify_single_use_replay_guard(&parsed_ledger, "envlab-cal-ledger", None)
        .expect_err("2nd replay must be refused");
    assert!(guard_err.contains("2nd replay refused"));
}

#[test]
fn multi_domain_real_evidence_verdicts_audit_cleanly() {
    // 1. Stacked egglog RSI v3 verdict: baseline arm `arm_r3_gen0_frozen_24l` is 17/48 = 35.4% (InBand!),
    //    auto-detected egglog_raw_bc_instrs=966 / egglog_opt_bc_instrs=650 = 1.486x (< 1.5x headroom!).
    let egglog_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("evidence/envlab-stacked-egglog-rsi-lockbox-v3/aggregate_verdict.json");
    let egglog_bytes = fs::read(&egglog_path).expect("read egglog verdict");
    let egglog_rep = audit_lockbox_calibration(
        &egglog_bytes,
        None,
        None,
        &CalibrationAuditRequest::default_strict(),
        ParseLimits::default(),
    )
    .expect("audit egglog v3 verdict");
    assert_eq!(egglog_rep.verdict_format, VerdictFormat::ArmsArray);
    assert_eq!(egglog_rep.baseline_arm.arm_id, "arm_r3_gen0_frozen_24l");
    assert_eq!(
        egglog_rep.difficulty_band_status,
        DifficultyBandStatus::InBand
    );
    assert_eq!(egglog_rep.zero_leak_status, ZeroLeakStatus::Clean);
    assert_eq!(egglog_rep.headroom.status, HeadroomStatus::Insufficient);
    assert_eq!(
        egglog_rep.verdict,
        CalibrationVerdict::VoidInsufficientHeadroom
    );

    // 2. Noble lineage v1 verdict: all arms 0/48 -> VoidFloor!
    let lineage_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("evidence/envlab-noble-lineage-lockbox-v1/aggregate_verdict.json");
    let lineage_bytes = fs::read(&lineage_path).expect("read lineage verdict");
    let lineage_rep = audit_lockbox_calibration(
        &lineage_bytes,
        None,
        None,
        &CalibrationAuditRequest::default_strict(),
        ParseLimits::default(),
    )
    .expect("audit noble lineage verdict");
    assert_eq!(lineage_rep.verdict_format, VerdictFormat::ArmsArray);
    assert_eq!(
        lineage_rep.difficulty_band_status,
        DifficultyBandStatus::VoidFloor
    );
    assert_eq!(lineage_rep.verdict, CalibrationVerdict::VoidFloor);

    // 3. Epistemic foraging v1 verdict: named top-level arms (`blind_commit_baseline_arm` 24/96 = 25% InBand & rule-kill <= 25%,
    //    but blind_commit_baseline_arm has 72 forged claims -> VoidForgedClaims!).
    let epistemic_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("evidence/epistemic-foraging-lockbox-v1-consumption/aggregate_verdict.json");
    let epistemic_bytes = fs::read(&epistemic_path).expect("read epistemic verdict");
    let epistemic_rep = audit_lockbox_calibration(
        &epistemic_bytes,
        None,
        None,
        &CalibrationAuditRequest::default_strict(),
        ParseLimits::default(),
    )
    .expect("audit epistemic verdict");
    assert_eq!(
        epistemic_rep.verdict_format,
        VerdictFormat::NamedTopLevelArms
    );
    assert_eq!(
        epistemic_rep.difficulty_band_status,
        DifficultyBandStatus::InBand
    );
    assert_eq!(epistemic_rep.rule_kill.status, RuleKillStatus::Passed);
    assert_eq!(epistemic_rep.verdict, CalibrationVerdict::VoidForgedClaims);
}

#[test]
fn cli_audit_lockbox_calibration_stdout_and_fresh_dir_publication() {
    let tmp = TempDir::new("cli");
    let (verdict, pub_tasks, _, consumed_ledger) =
        grade_noble_ssa0_with_counts("envlab-cal-cli", 18, 34, Some(8), false);

    let verdict_path = tmp.0.join("aggregate_verdict.json");
    let pub_path = tmp.0.join("public_tasks.json");
    let ledger_path = tmp.0.join("lockbox_ledger.json");
    fs::write(&verdict_path, &verdict).unwrap();
    fs::write(&pub_path, &pub_tasks).unwrap();
    fs::write(&ledger_path, &consumed_ledger).unwrap();

    // 1. Stdout JSON mode (exit 0 on CALIBRATION_READY)
    let run_stdout = Command::new(env!("CARGO_BIN_EXE_environment-lab"))
        .args([
            "audit-lockbox-calibration",
            "--verdict",
            verdict_path.to_str().unwrap(),
            "--public-tasks",
            pub_path.to_str().unwrap(),
            "--lockbox-ledger",
            ledger_path.to_str().unwrap(),
            "--headroom-ratio",
            "1.8",
            "--require-rule-kill",
            "--require-consumed-ledger",
            "--require-headroom",
        ])
        .output()
        .expect("run cli stdout");
    assert!(
        run_stdout.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&run_stdout.stderr)
    );
    let parsed = parse_bounded_bytes(&run_stdout.stdout, ParseLimits::default())
        .expect("stdout must be valid JSON");
    assert_eq!(
        parsed.req_field("verdict").unwrap().as_str(),
        Some("CALIBRATION_READY")
    );
    assert_eq!(
        parsed.req_field("calibration_ready").unwrap().as_bool(),
        Some(true)
    );

    // 2. Fresh --out dir mode writes calibration_audit.json, summary.md, empty COMPLETE
    let out_dir = tmp.0.join("audit-out");
    let run_out = Command::new(env!("CARGO_BIN_EXE_environment-lab"))
        .args([
            "audit-lockbox-calibration",
            "--verdict",
            verdict_path.to_str().unwrap(),
            "--lockbox-ledger",
            ledger_path.to_str().unwrap(),
            "--out",
            out_dir.to_str().unwrap(),
        ])
        .output()
        .expect("run cli --out");
    assert!(run_out.status.success());
    assert!(out_dir.join("calibration_audit.json").is_file());
    assert!(out_dir.join("summary.md").is_file());
    assert_eq!(fs::metadata(out_dir.join("COMPLETE")).unwrap().len(), 0);

    // 3. Failing headroom (< 1.5x) exits with code 1 AND still outputs structured JSON report
    let run_fail = Command::new(env!("CARGO_BIN_EXE_environment-lab"))
        .args([
            "audit-lockbox-calibration",
            "--verdict",
            verdict_path.to_str().unwrap(),
            "--baseline-cost",
            "110",
            "--reference-cost",
            "100",
        ])
        .output()
        .expect("run cli fail");
    assert_eq!(run_fail.status.code(), Some(1));
    let fail_json = parse_bounded_bytes(&run_fail.stdout, ParseLimits::default())
        .expect("failing audit still emits valid JSON");
    assert_eq!(
        fail_json.req_field("verdict").unwrap().as_str(),
        Some("VOID_INSUFFICIENT_HEADROOM")
    );

    // 4. Invalid mutually exclusive CLI arguments exit with code 2
    let run_bad_args = Command::new(env!("CARGO_BIN_EXE_environment-lab"))
        .args([
            "audit-lockbox-calibration",
            "--verdict",
            verdict_path.to_str().unwrap(),
            "--rule-kill-arm",
            "rule_kill_rewriter",
            "--rule-kill-rate",
            "0.1",
        ])
        .output()
        .expect("run cli bad args");
    assert_eq!(run_bad_args.status.code(), Some(2));
}

#[test]
fn explicit_rule_kill_rate_and_custom_thresholds() {
    let (verdict, _, _, ledger) =
        grade_noble_ssa0_with_counts("envlab-cal-custom", 20, 35, None, false);
    let req = CalibrationAuditRequest {
        baseline_arm_override: Some("gen0_root".into()),
        rule_kill_input: RuleKillInput::ExplicitRate(0.20),
        headroom_input: HeadroomInput::ExplicitRatio(1.5),
        thresholds: CalibrationThresholds::strict_default(),
        require_rule_kill: true,
        require_consumed_ledger: true,
        require_headroom: true,
    };
    let rep =
        audit_lockbox_calibration(&verdict, None, Some(&ledger), &req, ParseLimits::default())
            .expect("custom audit");
    assert!(rep.calibration_ready);
    assert_eq!(rep.rule_kill.status, RuleKillStatus::Passed);
    assert_eq!(rep.headroom.status, HeadroomStatus::Sufficient);
}

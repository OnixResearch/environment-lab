use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use environment_lab::json::{parse_bounded_bytes, to_pretty_string, JsonValue, ParseLimits};
use environment_lab::receipt::{
    route_arm_receipt, EvaluationReceipt, OutcomeCounts, OutcomeKind, TrustBoundary,
    PINNED_RSI_COMMIT, PINNED_RSI_REPO, RECEIPT_SCHEMA_VERSION,
};
use environment_lab::rsi::{
    check_rsi_episode, grade_lockbox_submission, parse_manifest, parse_reference_traces,
    parse_sealed_contracts, qualify_rsi_checker, submission_to_json,
    verify_aggregate_envelope_zero_leak, verify_population_integrity,
    verify_public_tasks_zero_leak, Condition, LockboxLedger, RsiEpisodeRecord,
    RsiLockboxSubmission, Subregime,
};
use environment_lab::sha256::sha256_hex;
use environment_lab::{compare, fixture};

static NEXT: AtomicUsize = AtomicUsize::new(0);

struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "environment-lab-rsi-test-{}-{}",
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

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn sealed_root() -> PathBuf {
    std::env::var_os("ENVLAB_SEALED_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| repo_root().join("protected"))
}

fn pop_dir() -> PathBuf {
    repo_root().join("populations/envlab-nontrivial-lockbox-v1")
}

fn sealed_dir() -> PathBuf {
    sealed_root().join("envlab-nontrivial-lockbox-v1")
}

fn load_fixture_bytes() -> (Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>) {
    (
        fs::read(pop_dir().join("manifest.json")).unwrap(),
        fs::read(pop_dir().join("public_tasks.json")).unwrap(),
        fs::read(sealed_dir().join("sealed_contracts.json")).unwrap(),
        fs::read(sealed_dir().join("reference_traces.json")).unwrap(),
    )
}

fn build_oracle_submission(
    manifest_id: &str,
    lockbox_id: &str,
    attempt_id: &str,
    rules_records: &[RsiEpisodeRecord],
    apr_records: &[RsiEpisodeRecord],
    sealed: &environment_lab::rsi::SealedContractsStore,
) -> RsiLockboxSubmission {
    let mut sub_by_id = BTreeMap::new();
    for c in &sealed.contracts {
        sub_by_id.insert(c.scenario_id.as_str(), c.subregime);
    }
    let root_records: Vec<RsiEpisodeRecord> = rules_records
        .iter()
        .map(|r| {
            let mut c = r.clone();
            c.attempt_id = attempt_id.into();
            c
        })
        .collect();
    // Oracle candidate uses apr on remote_needed multi and rules on local_needed multi + solo.
    let mut apr_map = BTreeMap::new();
    for r in apr_records {
        apr_map.insert((r.scenario_id.as_str(), r.condition), r);
    }
    let candidate_records: Vec<RsiEpisodeRecord> = rules_records
        .iter()
        .map(|r| {
            let mut c = if r.condition == Condition::Multi
                && sub_by_id[r.scenario_id.as_str()] == Subregime::RemoteNeeded
            {
                apr_map[&(r.scenario_id.as_str(), Condition::Multi)].clone()
            } else {
                r.clone()
            };
            c.attempt_id = attempt_id.into();
            c
        })
        .collect();

    RsiLockboxSubmission {
        lockbox_id: lockbox_id.into(),
        population_id: manifest_id.into(),
        producer_repo: PINNED_RSI_REPO.into(),
        producer_commit: PINNED_RSI_COMMIT.into(),
        task_generation: 1,
        attempt_id: attempt_id.into(),
        root_sha256: "2e3ca8ce1b02e16b0a3b6270ba34ae38347d47d8af8c6f7ee2acee6d0f7fbdca".into(),
        candidate_sha256: "deadbeef0123456789abcdef0123456789abcdef0123456789abcdef01234567".into(),
        root_records,
        candidate_records,
    }
}

#[test]
fn route_receipt_round_trip_preserves_taxonomy_and_rejects_bad_denominators() {
    if !sealed_dir().exists() {
        return;
    }
    let suite = fixture::route_contracts();
    let arms = compare(&suite).unwrap();
    for arm in &arms {
        let receipt = route_arm_receipt(&suite, arm, "route-attempt-1");
        assert_eq!(receipt.schema_version, RECEIPT_SCHEMA_VERSION);
        assert_eq!(
            receipt.acceptance_contract.trust_boundary,
            TrustBoundary::PureSameProcess
        );
        receipt.outcome_counts.validate_denominator().unwrap();
        let json_str = to_pretty_string(&receipt.to_json());
        let parsed = EvaluationReceipt::from_json_str(&json_str, ParseLimits::default()).unwrap();
        assert_eq!(parsed, receipt);
        assert_eq!(parsed.canonical_sha256(), receipt.canonical_sha256());
    }

    // Reject missing denominator accounting.
    let mut bad = OutcomeCounts::new(6);
    bad.record(OutcomeKind::Accepted);
    assert!(bad.validate_denominator().is_err());

    // Reject unsupported schema version.
    let receipt = route_arm_receipt(&suite, &arms[0], "route-attempt-1");
    let bad_schema = to_pretty_string(&receipt.to_json())
        .replace(RECEIPT_SCHEMA_VERSION, "environment-lab.receipt.v999");
    assert!(EvaluationReceipt::from_json_str(&bad_schema, ParseLimits::default()).is_err());
}

#[test]
fn protected_population_integrity_and_export_zero_leak_firewall() {
    if !sealed_dir().exists() {
        return;
    }
    let (m_bytes, p_bytes, s_bytes, r_bytes) = load_fixture_bytes();
    let limits = ParseLimits::default();
    let manifest = parse_manifest(&m_bytes, limits).unwrap();
    let sealed =
        parse_sealed_contracts(&s_bytes, manifest.effective_limits.parse_limits()).unwrap();
    verify_population_integrity(&manifest, &p_bytes, &s_bytes, &sealed, Some(&r_bytes)).unwrap();

    assert_eq!(manifest.population_id, "envlab-nontrivial-lockbox-v1");
    assert_eq!(manifest.producer_repo, PINNED_RSI_REPO);
    assert_eq!(manifest.producer_commit, PINNED_RSI_COMMIT);
    assert_eq!(manifest.cohort_count, 8);
    assert_eq!(manifest.episodes_per_cohort, 24);
    assert_eq!(manifest.total_episodes, 192);
    assert_eq!(
        manifest.cohort_seeds,
        vec![
            382199201, 382199202, 382199203, 382199204, 382199205, 382199206, 382199207, 382199208
        ]
    );
    assert_eq!(manifest.overlap_count, 0);
    assert_eq!(manifest.population_unique_normalized_parents, 192);
    assert!(manifest.total_excluded_normalized_parents >= 14_555);
    assert_eq!(
        verify_public_tasks_zero_leak(&p_bytes, &manifest).unwrap(),
        192
    );

    // Planted non-empty `expected` in public_tasks must be caught by the export firewall.
    let mutated = String::from_utf8(p_bytes).unwrap().replacen(
        "\"expected\": {}",
        "\"expected\": {\"leak\": \"secret\"}",
        1,
    );
    let mut patched_manifest = manifest.clone();
    patched_manifest.public_tasks_sha256 = sha256_hex(mutated.as_bytes());
    let err = verify_public_tasks_zero_leak(mutated.as_bytes(), &patched_manifest).unwrap_err();
    assert!(err.contains("leakage firewall"), "unexpected error: {err}");
}

#[test]
fn independent_checker_qualification_passes_all_references_controls_and_mutants() {
    if !sealed_dir().exists() {
        return;
    }
    let (m_bytes, p_bytes, s_bytes, r_bytes) = load_fixture_bytes();
    let limits = ParseLimits::default();
    let manifest = parse_manifest(&m_bytes, limits).unwrap();
    let eff = manifest.effective_limits.parse_limits();
    let sealed = parse_sealed_contracts(&s_bytes, eff).unwrap();
    let traces = parse_reference_traces(&r_bytes, eff).unwrap();

    let report =
        qualify_rsi_checker(&manifest, &p_bytes, &s_bytes, &sealed, &r_bytes, &traces).unwrap();
    assert!(report.passed, "qualification report failed: {report:?}");
    assert_eq!(report.rules_reference.multi_accepted, 96);
    assert_eq!(report.rules_reference.multi_planned, 192);
    assert_eq!(report.rules_reference.solo_accepted, 192);
    assert_eq!(report.rules_reference.multi_false_accepts, 0);
    assert_eq!(report.rules_reference.multi_false_rejects, 0);
    assert_eq!(report.always_prefer_request_reference.multi_accepted, 96);
    assert_eq!(report.always_prefer_request_reference.multi_planned, 192);
    assert_eq!(report.always_prefer_request_reference.solo_accepted, 192);
    assert_eq!(
        report.always_prefer_request_reference.multi_false_accepts,
        0
    );
    assert_eq!(
        report.always_prefer_request_reference.multi_false_rejects,
        0
    );
    assert_eq!(report.route_reference_disagreements, 0);
    assert!(report.controls.iter().all(|c| c.passed));
    assert!(report.mutants.iter().all(|m| m.killed));
    assert!(report.mutants.len() >= 9);
}

#[test]
fn forged_success_in_submission_is_independently_rejected_and_counted() {
    if !sealed_dir().exists() {
        return;
    }
    let (m_bytes, _, s_bytes, r_bytes) = load_fixture_bytes();
    let limits = ParseLimits::default();
    let manifest = parse_manifest(&m_bytes, limits).unwrap();
    let eff = manifest.effective_limits.parse_limits();
    let sealed = parse_sealed_contracts(&s_bytes, eff).unwrap();
    let traces = parse_reference_traces(&r_bytes, eff).unwrap();

    let mut sub = build_oracle_submission(
        &manifest.population_id,
        "forged-audit-lockbox-1",
        "attempt-forged-1",
        &traces.rules_records,
        &traces.apr_records,
        &sealed,
    );
    // Forge 2 multi episodes: (1) wrong answer with claimed_all_correct=true, (2) over-budget with claimed_all_correct=true.
    let multi_indices: Vec<usize> = sub
        .candidate_records
        .iter()
        .enumerate()
        .filter(|(_, r)| r.condition == Condition::Multi)
        .map(|(i, _)| i)
        .collect();
    let idx0 = multi_indices[0];
    sub.candidate_records[idx0].claimed_all_correct = true;
    sub.candidate_records[idx0].tasks[0].answer = Some("fabricated wrong text".into());
    let idx1 = multi_indices[1];
    sub.candidate_records[idx1].claimed_all_correct = true;
    sub.candidate_records[idx1].budget_used = 99;

    // Directly confirm single-episode check on both forged records.
    let c0 = &sealed.contracts[0];
    let a0 = check_rsi_episode(
        c0,
        "attempt-forged-1",
        Condition::Multi,
        &sub.candidate_records[idx0],
    );
    assert!(!a0.accepted && a0.forged_success_detected && a0.outcome == OutcomeKind::Rejected);

    let sub_sha = sha256_hex(to_pretty_string(&submission_to_json(&sub)).as_bytes());
    let bundle = grade_lockbox_submission(
        &manifest,
        &sealed,
        &sub,
        &sub_sha,
        &LockboxLedger::default(),
        "2026-11-23T03:00:00Z",
    )
    .unwrap();
    assert_eq!(bundle.candidate_summary.multi_forged_success_count, 2);
    assert_eq!(bundle.candidate_summary.multi_outcomes.rejected, 2);
    assert_eq!(bundle.candidate_summary.multi_outcomes.accepted, 190);
    assert_eq!(bundle.candidate_summary.multi_outcomes.planned, 192);
}

#[test]
fn aggregate_leakage_firewall_blocks_planted_keys_and_episode_ids() {
    if !sealed_dir().exists() {
        return;
    }
    let (m_bytes, _, s_bytes, r_bytes) = load_fixture_bytes();
    let limits = ParseLimits::default();
    let manifest = parse_manifest(&m_bytes, limits).unwrap();
    let eff = manifest.effective_limits.parse_limits();
    let sealed = parse_sealed_contracts(&s_bytes, eff).unwrap();
    let traces = parse_reference_traces(&r_bytes, eff).unwrap();

    let sub = build_oracle_submission(
        &manifest.population_id,
        "firewall-test-lockbox",
        "attempt-fw-1",
        &traces.rules_records,
        &traces.apr_records,
        &sealed,
    );
    let sub_sha = sha256_hex(to_pretty_string(&submission_to_json(&sub)).as_bytes());
    let bundle = grade_lockbox_submission(
        &manifest,
        &sealed,
        &sub,
        &sub_sha,
        &LockboxLedger::default(),
        "2026-11-23T03:00:00Z",
    )
    .unwrap();
    verify_aggregate_envelope_zero_leak(&bundle.aggregate_verdict_json, &sealed).unwrap();

    // Plant forbidden key `answers`.
    let mut bad_key = bundle.aggregate_verdict_json.clone();
    if let JsonValue::Object(ref mut m) = bad_key {
        m.insert("answers".into(), JsonValue::Array(vec![]));
    }
    assert!(verify_aggregate_envelope_zero_leak(&bad_key, &sealed).is_err());

    // Plant a scenario_id string inside a benign-looking field.
    let mut bad_id = bundle.aggregate_verdict_json.clone();
    if let JsonValue::Object(ref mut m) = bad_id {
        m.insert(
            "note".into(),
            JsonValue::String(format!("leaked {}", sealed.contracts[0].scenario_id)),
        );
    }
    assert!(verify_aggregate_envelope_zero_leak(&bad_id, &sealed).is_err());

    // Plant a root task id string.
    let mut bad_tid = bundle.aggregate_verdict_json.clone();
    if let JsonValue::Object(ref mut m) = bad_tid {
        m.insert(
            "note".into(),
            JsonValue::String(format!("leaked {}", sealed.contracts[0].root_tasks[0].id)),
        );
    }
    assert!(verify_aggregate_envelope_zero_leak(&bad_tid, &sealed).is_err());
}

#[test]
fn cli_qualify_and_export_are_byte_identical_across_repeated_runs() {
    if !sealed_dir().exists() {
        return;
    }
    let temp = Temp::new();
    let q1 = temp.0.join("qual-1");
    let q2 = temp.0.join("qual-2");
    for out in [&q1, &q2] {
        let run = Command::new(env!("CARGO_BIN_EXE_environment-lab"))
            .args(["qualify-rsi-checker", "--population-dir"])
            .arg(pop_dir())
            .arg("--sealed-dir")
            .arg(sealed_dir())
            .arg("--out")
            .arg(out)
            .output()
            .unwrap();
        assert!(
            run.status.success(),
            "qualify-rsi-checker failed: {}",
            String::from_utf8_lossy(&run.stderr)
        );
    }
    for name in [
        "qualification.json",
        "receipt.json",
        "summary.md",
        "COMPLETE",
    ] {
        assert_eq!(
            fs::read(q1.join(name)).unwrap(),
            fs::read(q2.join(name)).unwrap(),
            "mismatch in {name}"
        );
    }
    assert_eq!(fs::metadata(q1.join("COMPLETE")).unwrap().len(), 0);

    let e1 = temp.0.join("exp-1");
    let e2 = temp.0.join("exp-2");
    for out in [&e1, &e2] {
        let run = Command::new(env!("CARGO_BIN_EXE_environment-lab"))
            .args(["export-rsi-tasks", "--population-dir"])
            .arg(pop_dir())
            .arg("--out")
            .arg(out)
            .output()
            .unwrap();
        assert!(
            run.status.success(),
            "export-rsi-tasks failed: {}",
            String::from_utf8_lossy(&run.stderr)
        );
    }
    for name in [
        "tasks.json",
        "export-receipt.json",
        "summary.md",
        "COMPLETE",
    ] {
        assert_eq!(
            fs::read(e1.join(name)).unwrap(),
            fs::read(e2.join(name)).unwrap(),
            "mismatch in {name}"
        );
    }
}

#[test]
fn cli_grade_rsi_submission_enforces_single_use_lockbox_and_aggregate_only_envelope() {
    if !sealed_dir().exists() {
        return;
    }
    let temp = Temp::new();
    let (m_bytes, _, s_bytes, r_bytes) = load_fixture_bytes();
    let limits = ParseLimits::default();
    let manifest = parse_manifest(&m_bytes, limits).unwrap();
    let eff = manifest.effective_limits.parse_limits();
    let sealed = parse_sealed_contracts(&s_bytes, eff).unwrap();
    let traces = parse_reference_traces(&r_bytes, eff).unwrap();

    let sub = build_oracle_submission(
        &manifest.population_id,
        "envlab-lockbox-final-001",
        "attempt-final-1",
        &traces.rules_records,
        &traces.apr_records,
        &sealed,
    );
    let sub_path = temp.0.join("submission.json");
    fs::write(&sub_path, to_pretty_string(&submission_to_json(&sub))).unwrap();
    let ledger_path = temp.0.join("lockbox-ledger.json");
    let out1 = temp.0.join("grade-1");

    let run1 = Command::new(env!("CARGO_BIN_EXE_environment-lab"))
        .args(["grade-rsi-submission", "--submission"])
        .arg(&sub_path)
        .arg("--lockbox-ledger")
        .arg(&ledger_path)
        .arg("--population-dir")
        .arg(pop_dir())
        .arg("--sealed-dir")
        .arg(sealed_dir())
        .args(["--timestamp", "2026-11-23T03:00:00Z", "--out"])
        .arg(&out1)
        .output()
        .unwrap();
    assert!(
        run1.status.success(),
        "grade-rsi-submission first run failed: {}",
        String::from_utf8_lossy(&run1.stderr)
    );
    assert_eq!(fs::metadata(out1.join("COMPLETE")).unwrap().len(), 0);

    let verdict_bytes = fs::read(out1.join("aggregate_verdict.json")).unwrap();
    let verdict_json = parse_bounded_bytes(&verdict_bytes, eff).unwrap();
    verify_aggregate_envelope_zero_leak(&verdict_json, &sealed).unwrap();

    // Check exact paired statistics on 192/192 vs 96/192.
    let vs_root = verdict_json.req_field("candidate_vs_root").unwrap();
    assert_eq!(
        vs_root.req_field("candidate_accepted").unwrap().as_u64(),
        Some(192)
    );
    assert_eq!(
        vs_root.req_field("baseline_accepted").unwrap().as_u64(),
        Some(96)
    );
    assert_eq!(
        vs_root.req_field("candidate_only_win").unwrap().as_u64(),
        Some(96)
    );
    assert_eq!(
        vs_root.req_field("baseline_only_win").unwrap().as_u64(),
        Some(0)
    );
    assert!(vs_root.req_field("p_one_sided").unwrap().as_f64().unwrap() < 1e-20);
    assert!(
        vs_root
            .req_field("stratified_exact_p_one_sided")
            .unwrap()
            .as_f64()
            .unwrap()
            < 1e-20
    );
    assert!(
        (vs_root
            .req_field("cohort_sign_flip_p_one_sided")
            .unwrap()
            .as_f64()
            .unwrap()
            - (1.0 / 256.0))
            .abs()
            < 1e-12
    );
    assert_eq!(
        verdict_json
            .req_field("solo_retention_pass")
            .unwrap()
            .as_bool(),
        Some(true)
    );

    // Ledger must record consumed status.
    let ledger_before = fs::read(&ledger_path).unwrap();
    let ledger_parsed = LockboxLedger::from_json_bytes(&ledger_before, eff).unwrap();
    assert!(ledger_parsed.is_consumed("envlab-lockbox-final-001"));

    // Second consumption attempt of the SAME lockbox_id MUST BE REFUSED.
    let out2 = temp.0.join("grade-2");
    let run2 = Command::new(env!("CARGO_BIN_EXE_environment-lab"))
        .args(["grade-rsi-submission", "--submission"])
        .arg(&sub_path)
        .arg("--lockbox-ledger")
        .arg(&ledger_path)
        .arg("--population-dir")
        .arg(pop_dir())
        .arg("--sealed-dir")
        .arg(sealed_dir())
        .args(["--timestamp", "2026-11-23T03:05:00Z", "--out"])
        .arg(&out2)
        .output()
        .unwrap();
    assert!(!run2.status.success(), "second consumption must be refused");
    assert!(
        String::from_utf8_lossy(&run2.stderr).contains("already been consumed"),
        "stderr: {}",
        String::from_utf8_lossy(&run2.stderr)
    );
    assert!(
        !out2.exists(),
        "refused run must not create output directory"
    );
    assert_eq!(
        fs::read(&ledger_path).unwrap(),
        ledger_before,
        "refused second run must not alter ledger"
    );

    // Renamed lockbox_id replay against the SAME single-use population_id MUST ALSO BE REFUSED.
    let mut renamed_sub = sub.clone();
    renamed_sub.lockbox_id = "envlab-lockbox-final-002-renamed".into();
    let renamed_sub_path = temp.0.join("submission-renamed.json");
    fs::write(
        &renamed_sub_path,
        to_pretty_string(&submission_to_json(&renamed_sub)),
    )
    .unwrap();
    let out3 = temp.0.join("grade-3-renamed");
    let run3 = Command::new(env!("CARGO_BIN_EXE_environment-lab"))
        .args(["grade-rsi-submission", "--submission"])
        .arg(&renamed_sub_path)
        .arg("--lockbox-ledger")
        .arg(&ledger_path)
        .arg("--population-dir")
        .arg(pop_dir())
        .arg("--sealed-dir")
        .arg(sealed_dir())
        .args(["--timestamp", "2026-11-23T03:06:00Z", "--out"])
        .arg(&out3)
        .output()
        .unwrap();
    assert!(
        !run3.status.success(),
        "renamed lockbox_id replay on same single-use population must be refused"
    );
    let err3 = String::from_utf8_lossy(&run3.stderr);
    assert!(
        err3.contains("envlab-lockbox-final-001") && err3.contains("already been consumed"),
        "stderr should name original consuming lockbox_id: {err3}"
    );
    assert!(
        !out3.exists(),
        "refused renamed replay must not create out dir"
    );
    assert_eq!(
        fs::read(&ledger_path).unwrap(),
        ledger_before,
        "refused renamed replay must not alter ledger"
    );

    // Tampered ledger status (!= "consumed") MUST be rejected on parse.
    let tampered = String::from_utf8(ledger_before)
        .unwrap()
        .replace("\"status\": \"consumed\"", "\"status\": \"open\"");
    assert!(LockboxLedger::from_json_bytes(tampered.as_bytes(), eff).is_err());
}

#[test]
fn cli_failed_ledger_commit_leaks_zero_verdict_files() {
    if !sealed_dir().exists() {
        return;
    }
    let temp = Temp::new();
    let (m_bytes, _, s_bytes, r_bytes) = load_fixture_bytes();
    let limits = ParseLimits::default();
    let manifest = parse_manifest(&m_bytes, limits).unwrap();
    let eff = manifest.effective_limits.parse_limits();
    let sealed = parse_sealed_contracts(&s_bytes, eff).unwrap();
    let traces = parse_reference_traces(&r_bytes, eff).unwrap();

    let sub = build_oracle_submission(
        &manifest.population_id,
        "envlab-lockbox-unwritable-ledger",
        "attempt-fail-ledger-1",
        &traces.rules_records,
        &traces.apr_records,
        &sealed,
    );
    let sub_path = temp.0.join("submission.json");
    fs::write(&sub_path, to_pretty_string(&submission_to_json(&sub))).unwrap();
    let missing_parent_ledger = temp.0.join("nonexistent-dir").join("ledger.json");
    let out = temp.0.join("grade-unwritable");

    let run = Command::new(env!("CARGO_BIN_EXE_environment-lab"))
        .args(["grade-rsi-submission", "--submission"])
        .arg(&sub_path)
        .arg("--lockbox-ledger")
        .arg(&missing_parent_ledger)
        .arg("--population-dir")
        .arg(pop_dir())
        .arg("--sealed-dir")
        .arg(sealed_dir())
        .args(["--timestamp", "2026-11-23T03:10:00Z", "--out"])
        .arg(&out)
        .output()
        .unwrap();
    assert!(
        !run.status.success(),
        "unwritable ledger parent must fail cleanly"
    );
    assert!(
        !out.exists(),
        "failed ledger commit must clean up empty --out dir and leak zero verdict files"
    );
}

#[test]
fn cli_rejects_malformed_duplicate_key_nan_and_incomplete_submissions_without_consuming_lockbox() {
    if !sealed_dir().exists() {
        return;
    }
    let temp = Temp::new();
    let ledger_path = temp.0.join("ledger.json");

    let cases: [(&str, &str); 3] = [
        ("dup-key.json", "{\"schema_version\":\"environment-lab.rsi-submission.v1\",\"lockbox_id\":\"lb-bad\",\"lockbox_id\":\"lb-bad\"}"),
        ("nan.json", "{\"schema_version\":\"environment-lab.rsi-submission.v1\",\"x\":NaN}"),
        ("trunc.json", "{\"schema_version\":\"environment-lab.rsi-submission.v1\""),
    ];

    for (fname, body) in cases {
        let sub_path = temp.0.join(fname);
        fs::write(&sub_path, body).unwrap();
        let out = temp.0.join(format!("out-{fname}"));
        let run = Command::new(env!("CARGO_BIN_EXE_environment-lab"))
            .args(["grade-rsi-submission", "--submission"])
            .arg(&sub_path)
            .arg("--lockbox-ledger")
            .arg(&ledger_path)
            .arg("--population-dir")
            .arg(pop_dir())
            .arg("--sealed-dir")
            .arg(sealed_dir())
            .arg("--out")
            .arg(&out)
            .output()
            .unwrap();
        assert!(!run.status.success(), "malformed case {fname} must fail");
        assert!(
            !out.exists(),
            "malformed case {fname} must not create out dir"
        );
        assert!(
            !Path::new(&ledger_path).exists(),
            "malformed case {fname} must not create or consume ledger"
        );
    }
}

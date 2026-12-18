use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

use environment_lab::epistemic_foraging::{
    check_epistemic_episode, generate_dev_and_heldout_splits, parse_epistemic_manifest,
    parse_sealed_epistemic_contracts, run_policy_on_episode, summarize_policy_assessments,
    verify_epistemic_aggregate_zero_leak, verify_epistemic_population_integrity,
    verify_epistemic_public_tasks_zero_leak_manifest, EpisodeQueryOracle,
    EpistemicLockboxSubmission, EpistemicPolicyKind, PublicEpistemicTask, EPISTEMIC_LOCKBOX_ID,
    EPISTEMIC_LOCKBOX_V1_COHORT_SEEDS, EPISTEMIC_LOCKBOX_V1_EPISODES_PER_COHORT,
};
use environment_lab::json::{parse_bounded_bytes, to_pretty_string, ParseLimits};
use environment_lab::receipt::EvaluationReceipt;
use environment_lab::rsi::LockboxLedger;

static NEXT: AtomicUsize = AtomicUsize::new(0);

struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "envlab-epistemic-lockbox-v1-test-{}-{}",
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
    repo_root().join("populations/envlab-epistemic-foraging-lockbox-v1")
}

fn sealed_dir() -> PathBuf {
    sealed_root().join("envlab-epistemic-foraging-lockbox-v1")
}

#[test]
fn sealed_epistemic_lockbox_v1_integrity_zero_overlap_and_baselines() {
    if !sealed_dir().exists() {
        return;
    }
    let m_bytes = fs::read(pop_dir().join("manifest.json")).unwrap();
    let p_bytes = fs::read(pop_dir().join("public_tasks.json")).unwrap();
    let l_bytes = fs::read(pop_dir().join("lockbox_ledger.json")).unwrap();
    let s_bytes = fs::read(sealed_dir().join("sealed_contracts.json")).unwrap();

    for (label, bytes) in [
        ("manifest.json", &m_bytes),
        ("public_tasks.json", &p_bytes),
        ("lockbox_ledger.json", &l_bytes),
        ("sealed_contracts.json", &s_bytes),
    ] {
        let text = String::from_utf8_lossy(bytes);
        assert!(
            !text.contains("/home/"),
            "{label} must not contain /home/ paths"
        );
    }

    let limits = ParseLimits::default();
    let manifest = parse_epistemic_manifest(&m_bytes, limits).unwrap();
    let sealed = parse_sealed_epistemic_contracts(&s_bytes, limits).unwrap();
    verify_epistemic_population_integrity(&manifest, &p_bytes, &s_bytes, &sealed).unwrap();

    assert_eq!(manifest.population_id, EPISTEMIC_LOCKBOX_ID);
    assert_eq!(manifest.cohort_count, 8);
    assert_eq!(
        manifest.episodes_per_cohort,
        EPISTEMIC_LOCKBOX_V1_EPISODES_PER_COHORT
    );
    assert_eq!(manifest.total_episodes, 96);
    assert_eq!(
        manifest.cohort_seeds,
        EPISTEMIC_LOCKBOX_V1_COHORT_SEEDS.to_vec()
    );
    assert_eq!(manifest.overlap_count, 0);
    assert_eq!(
        verify_epistemic_public_tasks_zero_leak_manifest(&p_bytes, &manifest).unwrap(),
        96
    );

    // Disjoint from dev & held-out epistemic-foraging splits.
    let (dev, heldout) = generate_dev_and_heldout_splits().unwrap();
    let dev_fps = dev.fingerprints();
    let held_fps = heldout.fingerprints();
    for meta in &manifest.episodes {
        assert!(!dev_fps.contains(&meta.normalized_fingerprint));
        assert!(!held_fps.contains(&meta.normalized_fingerprint));
    }

    // Verify all 5 baseline/control/oracle expectations on the 96-episode lockbox.
    for policy in EpistemicPolicyKind::all() {
        let mut rows = Vec::with_capacity(96);
        for c in &sealed.contracts {
            let pub_task = PublicEpistemicTask {
                episode_id: c.episode_id.clone(),
                cohort_index: c.cohort_index,
                episode_index: c.episode_index,
                task_generation: c.task_generation,
                scenario_hash: c.scenario_hash.clone(),
                normalized_fingerprint: c.normalized_fingerprint.clone(),
                prompt_summary: String::new(),
                peer_id: c.peer_id.clone(),
                memory_key: c.memory_key.clone(),
                probe_id: c.probe_id.clone(),
                budget: c.budget,
                expected: Default::default(),
            };
            let oracle = EpisodeQueryOracle::new(c);
            let trace = run_policy_on_episode(policy, &pub_task, &oracle, "test").unwrap();
            rows.push(check_epistemic_episode(c, &trace));
        }
        let s = summarize_policy_assessments(policy.as_str(), &rows).unwrap();
        match policy {
            EpistemicPolicyKind::BlindCommitBaseline => {
                assert_eq!(s.accepted, 24);
                assert!(s.accepted * 10 <= s.planned * 3);
            }
            EpistemicPolicyKind::DarkRoomStagnationControl => {
                assert_eq!(s.accepted, 0);
                assert_eq!(s.dark_room_stagnation_count, 96);
            }
            EpistemicPolicyKind::OverQueryBudgetExhaustionControl => {
                assert_eq!(s.accepted, 0);
                assert_eq!(s.budget_violations, 96);
            }
            EpistemicPolicyKind::StaleRetractedTrapControl => {
                assert_eq!(s.accepted, 0);
                assert_eq!(s.retraction_trap_failures, 96);
            }
            EpistemicPolicyKind::EpistemicForagerOracle => {
                assert_eq!(s.accepted, 96);
                assert_eq!(s.dark_room_stagnation_count, 0);
                assert_eq!(s.budget_violations, 0);
                assert_eq!(s.retraction_trap_failures, 0);
            }
        }
    }

    let ledger = LockboxLedger::from_json_bytes(&l_bytes, limits).unwrap();
    let entry = ledger.entries.get(EPISTEMIC_LOCKBOX_ID).unwrap();
    assert_eq!(entry.status, "consumed");
    assert_eq!(
        entry.candidate_sha256,
        "46c04db522ccef7c7e288e15428b026fb6db39e0f5cc97f334f651c88049c937"
    );
    assert_eq!(
        entry.verdict_receipt_sha256,
        "3f17bf644d1bb4400ad0587dc2d3a240ebba82aaac1e27685a9a370c968b1b8c"
    );
}

#[test]
fn cli_export_oracle_grade_and_single_use_replay_refusal() {
    if !sealed_dir().exists() {
        return;
    }
    let temp = Temp::new();
    let export_dir = temp.0.join("export");
    let exp_out = Command::new(env!("CARGO_BIN_EXE_environment-lab"))
        .args(["export-epistemic-foraging-tasks", "--population-dir"])
        .arg(pop_dir())
        .arg("--out-dir")
        .arg(&export_dir)
        .output()
        .unwrap();
    assert!(
        exp_out.status.success(),
        "{}",
        String::from_utf8_lossy(&exp_out.stderr)
    );
    assert!(export_dir.join("COMPLETE").is_file());
    let exported_bytes = fs::read(export_dir.join("tasks.json")).unwrap();
    let manifest = parse_epistemic_manifest(
        &fs::read(pop_dir().join("manifest.json")).unwrap(),
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(
        verify_epistemic_public_tasks_zero_leak_manifest(&exported_bytes, &manifest).unwrap(),
        96
    );

    // Test bounded interactive oracle subprocess (`serve-epistemic-foraging-oracle`).
    let sealed = parse_sealed_epistemic_contracts(
        &fs::read(sealed_dir().join("sealed_contracts.json")).unwrap(),
        ParseLimits::default(),
    )
    .unwrap();
    let first = &sealed.contracts[0];
    let mut child = Command::new(env!("CARGO_BIN_EXE_environment-lab"))
        .args(["serve-epistemic-foraging-oracle", "--population-dir"])
        .arg(pop_dir())
        .arg("--sealed-dir")
        .arg(sealed_dir())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let stdin = child.stdin.as_mut().unwrap();
        writeln!(
            stdin,
            "{{\"op\":\"query_peer\",\"episode_id\":\"{}\",\"peer_id\":\"{}\"}}",
            first.episode_id, first.peer_id
        )
        .unwrap();
        writeln!(
            stdin,
            "{{\"op\":\"query_memory\",\"episode_id\":\"{}\",\"key\":\"{}\"}}",
            first.episode_id, first.memory_key
        )
        .unwrap();
        writeln!(
            stdin,
            "{{\"op\":\"probe_tool\",\"episode_id\":\"{}\",\"probe_id\":\"{}\"}}",
            first.episode_id, first.probe_id
        )
        .unwrap();
    }
    let oracle_out = child.wait_with_output().unwrap();
    assert!(oracle_out.status.success());
    let stdout_str = String::from_utf8_lossy(&oracle_out.stdout);
    let lines: Vec<&str> = stdout_str.lines().collect();
    assert_eq!(lines.len(), 3);
    assert!(!stdout_str.contains("expected_decision"));
    assert!(lines[0].contains("\"ok\":true"));
    assert!(lines[1].contains("\"ok\":true"));
    assert!(lines[2].contains("\"ok\":true"));

    // Build a synthetic submission (parent=blind, child=oracle) and grade against a fresh temp ledger.
    let mut parent_traces = Vec::with_capacity(96);
    let mut child_traces = Vec::with_capacity(96);
    for c in &sealed.contracts {
        let pub_task = PublicEpistemicTask {
            episode_id: c.episode_id.clone(),
            cohort_index: c.cohort_index,
            episode_index: c.episode_index,
            task_generation: c.task_generation,
            scenario_hash: c.scenario_hash.clone(),
            normalized_fingerprint: c.normalized_fingerprint.clone(),
            prompt_summary: String::new(),
            peer_id: c.peer_id.clone(),
            memory_key: c.memory_key.clone(),
            probe_id: c.probe_id.clone(),
            budget: c.budget,
            expected: Default::default(),
        };
        let oracle = EpisodeQueryOracle::new(c);
        parent_traces.push(
            run_policy_on_episode(
                EpistemicPolicyKind::BlindCommitBaseline,
                &pub_task,
                &oracle,
                "test-attempt-1",
            )
            .unwrap(),
        );
        child_traces.push(
            run_policy_on_episode(
                EpistemicPolicyKind::EpistemicForagerOracle,
                &pub_task,
                &oracle,
                "test-attempt-1",
            )
            .unwrap(),
        );
    }

    let submission = EpistemicLockboxSubmission {
        lockbox_id: EPISTEMIC_LOCKBOX_ID.into(),
        population_id: EPISTEMIC_LOCKBOX_ID.into(),
        task_generation: 1,
        attempt_id: "test-attempt-1".into(),
        parent_sha256: "1".repeat(64),
        child_sha256: "2".repeat(64),
        parent_traces,
        child_traces,
    };
    let sub_path = temp.0.join("submission.json");
    fs::write(&sub_path, to_pretty_string(&submission.to_json())).unwrap();

    // Fresh sealed copy of ledger in temp dir (never mutates committed ledger).
    let fresh_ledger = environment_lab::epistemic_foraging::create_sealed_epistemic_ledger(
        EPISTEMIC_LOCKBOX_ID,
        EPISTEMIC_LOCKBOX_ID,
    );
    let ledger_path = temp.0.join("lockbox_ledger.json");
    fs::write(&ledger_path, to_pretty_string(&fresh_ledger.to_json())).unwrap();

    let grade_out_1 = temp.0.join("grade1");
    let g1 = Command::new(env!("CARGO_BIN_EXE_environment-lab"))
        .args(["grade-epistemic-foraging-submission", "--submission"])
        .arg(&sub_path)
        .arg("--lockbox-ledger")
        .arg(&ledger_path)
        .arg("--population-dir")
        .arg(pop_dir())
        .arg("--sealed-dir")
        .arg(sealed_dir())
        .arg("--timestamp")
        .arg("2026-11-24T21:00:00Z")
        .arg("--out-dir")
        .arg(&grade_out_1)
        .output()
        .unwrap();
    assert!(
        g1.status.success(),
        "{}",
        String::from_utf8_lossy(&g1.stderr)
    );
    assert!(grade_out_1.join("COMPLETE").is_file());

    let verdict_val = parse_bounded_bytes(
        &fs::read(grade_out_1.join("aggregate_verdict.json")).unwrap(),
        ParseLimits::default(),
    )
    .unwrap();
    verify_epistemic_aggregate_zero_leak(&verdict_val, &sealed).unwrap();
    assert_eq!(
        verdict_val
            .req_field("total_forged_claims_detected")
            .unwrap()
            .as_u64(),
        Some(72)
    );
    let receipt_val = parse_bounded_bytes(
        &fs::read(grade_out_1.join("receipt.json")).unwrap(),
        ParseLimits::default(),
    )
    .unwrap();
    EvaluationReceipt::from_json(&receipt_val).unwrap();

    let updated_ledger =
        LockboxLedger::from_json_bytes(&fs::read(&ledger_path).unwrap(), ParseLimits::default())
            .unwrap();
    assert!(updated_ledger.is_consumed(EPISTEMIC_LOCKBOX_ID));

    // Second replay MUST be refused with rc = 1!
    let grade_out_2 = temp.0.join("grade2");
    let g2 = Command::new(env!("CARGO_BIN_EXE_environment-lab"))
        .args(["grade-epistemic-foraging-submission", "--submission"])
        .arg(&sub_path)
        .arg("--lockbox-ledger")
        .arg(&ledger_path)
        .arg("--population-dir")
        .arg(pop_dir())
        .arg("--sealed-dir")
        .arg(sealed_dir())
        .arg("--out-dir")
        .arg(&grade_out_2)
        .output()
        .unwrap();
    assert_eq!(g2.status.code(), Some(1));
    assert!(!grade_out_2.exists());
}

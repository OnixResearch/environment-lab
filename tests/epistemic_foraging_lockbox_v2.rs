use std::collections::BTreeSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

use environment_lab::epistemic_foraging::{
    check_epistemic_episode, create_sealed_epistemic_ledger, epistemic_lockbox_exclusion_splits,
    epistemic_lockbox_spec, generate_epistemic_rsi_train_mirror, parse_epistemic_manifest,
    parse_sealed_epistemic_contracts, run_policy_on_episode, summarize_policy_assessments,
    verify_epistemic_aggregate_zero_leak, verify_epistemic_population_integrity,
    verify_epistemic_public_tasks_zero_leak_manifest, EpisodeQueryOracle,
    EpistemicLockboxSubmission, EpistemicPolicyKind, PublicEpistemicTask, SealedEpistemicContract,
    EPISTEMIC_LOCKBOX_ID, EPISTEMIC_LOCKBOX_V1_COHORT_SEEDS, EPISTEMIC_LOCKBOX_V2_COHORT_SEEDS,
    EPISTEMIC_LOCKBOX_V2_EPISODES_PER_COHORT, EPISTEMIC_LOCKBOX_V2_ID,
    EPISTEMIC_RSI_CONTINUAL_TRAIN_SPLIT_ID, EPISTEMIC_RSI_TRAIN_SPLIT_ID,
    EPISTEMIC_RSI_TRAIN_WAVE_I_COHORT_SEEDS, EPISTEMIC_RSI_TRAIN_WAVE_J_COHORT_SEEDS,
};
use environment_lab::json::{parse_bounded_bytes, to_pretty_string, ParseLimits};
use environment_lab::receipt::EvaluationReceipt;
use environment_lab::rsi::LockboxLedger;
use environment_lab::sha256::sha256_hex;

/// Absolute home-directory prefix that committed artifacts must never contain.
const HOME_DIR_PREFIX: &str = concat!("/ho", "me/");

static NEXT: AtomicUsize = AtomicUsize::new(0);

struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "envlab-epistemic-lockbox-v2-test-{}-{}",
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

fn pop_dir_for(id: &str) -> PathBuf {
    repo_root().join("populations").join(id)
}

fn sealed_dir_for(id: &str) -> PathBuf {
    sealed_root().join(id)
}

fn pop_dir() -> PathBuf {
    pop_dir_for(EPISTEMIC_LOCKBOX_V2_ID)
}

fn sealed_dir() -> PathBuf {
    sealed_dir_for(EPISTEMIC_LOCKBOX_V2_ID)
}

fn public_task_for(c: &SealedEpistemicContract) -> PublicEpistemicTask {
    PublicEpistemicTask {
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
    }
}

fn run_bin(args: &[&str], extra: &[&Path]) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_environment-lab"));
    cmd.args(args);
    for p in extra {
        cmd.arg(p);
    }
    cmd.output().unwrap()
}

#[test]
fn sealed_epistemic_lockbox_v2_integrity_zero_overlap_baselines_and_sealed_ledger() {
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
            !text.contains(HOME_DIR_PREFIX),
            "{label} must not contain home-directory paths"
        );
    }

    let limits = ParseLimits::default();
    let manifest = parse_epistemic_manifest(&m_bytes, limits).unwrap();
    let sealed = parse_sealed_epistemic_contracts(&s_bytes, limits).unwrap();
    verify_epistemic_population_integrity(&manifest, &p_bytes, &s_bytes, &sealed).unwrap();

    assert_eq!(manifest.population_id, EPISTEMIC_LOCKBOX_V2_ID);
    assert_eq!(manifest.split_class, "sealed_single_use_external_lockbox");
    assert!(manifest.lockbox_single_use);
    assert_eq!(manifest.cohort_count, 8);
    assert_eq!(
        manifest.episodes_per_cohort,
        EPISTEMIC_LOCKBOX_V2_EPISODES_PER_COHORT
    );
    assert_eq!(manifest.total_episodes, 96);
    assert_eq!(
        manifest.cohort_seeds,
        EPISTEMIC_LOCKBOX_V2_COHORT_SEEDS.to_vec()
    );
    assert_eq!(
        manifest.cohort_seeds,
        (59_821_101..=59_821_108).collect::<Vec<u64>>()
    );
    assert_eq!(manifest.overlap_count, 0);
    // dev 32 + held-out 48 + lockbox v1 96 + TRAIN Wave I 128 + TRAIN Wave J 128.
    assert_eq!(manifest.excluded_fingerprints_checked, 432);
    assert_eq!(
        verify_epistemic_public_tasks_zero_leak_manifest(&p_bytes, &manifest).unwrap(),
        96
    );

    // Every manifest episode commits to the exact sealed contract bytes.
    for (c, meta) in sealed.contracts.iter().zip(manifest.episodes.iter()) {
        assert_eq!(
            meta.sealed_contract_sha256,
            sha256_hex(environment_lab::json::to_canonical_string(&c.to_json()).as_bytes())
        );
        assert!(c
            .episode_id
            .starts_with("envlab-epistemic-foraging-lockbox-v2-c"));
    }

    // 0 fingerprint / scenario_hash / cohort-seed overlap against every exclusion split:
    // dev, held-out, lockbox v1, rsi-lab TRAIN Wave I + Wave J.
    let v2_fps: BTreeSet<String> = manifest
        .episodes
        .iter()
        .map(|e| e.normalized_fingerprint.clone())
        .collect();
    let v2_hashes: BTreeSet<String> = manifest
        .episodes
        .iter()
        .map(|e| e.scenario_hash.clone())
        .collect();
    assert_eq!((v2_fps.len(), v2_hashes.len()), (96, 96));
    let splits = epistemic_lockbox_exclusion_splits(EPISTEMIC_LOCKBOX_V2_ID).unwrap();
    let split_ids: Vec<&str> = splits.iter().map(|s| s.split_id.as_str()).collect();
    assert_eq!(
        split_ids,
        vec![
            "epistemic-foraging-dev-v1",
            "epistemic-foraging-heldout-v1",
            EPISTEMIC_LOCKBOX_ID,
            EPISTEMIC_RSI_TRAIN_SPLIT_ID,
            EPISTEMIC_RSI_CONTINUAL_TRAIN_SPLIT_ID,
        ]
    );
    for s in &splits {
        assert_eq!(s.fingerprints().intersection(&v2_fps).count(), 0);
        assert_eq!(s.scenario_hashes().intersection(&v2_hashes).count(), 0);
        assert!(s
            .cohort_seeds
            .iter()
            .all(|seed| !manifest.cohort_seeds.contains(seed)));
    }
    assert_eq!(
        splits[3].cohort_seeds,
        EPISTEMIC_RSI_TRAIN_WAVE_I_COHORT_SEEDS
    );
    assert_eq!(
        splits[4].cohort_seeds,
        EPISTEMIC_RSI_TRAIN_WAVE_J_COHORT_SEEDS
    );
    assert!(splits[3]
        .sealed_contracts
        .iter()
        .all(|c| c.episode_id.starts_with("epistemic-foraging-train-r1-c")));
    assert!(splits[4].sealed_contracts.iter().all(|c| c
        .episode_id
        .starts_with("epistemic-foraging-train-continual-r1-c")));
    assert_eq!(
        generate_epistemic_rsi_train_mirror(
            EPISTEMIC_RSI_CONTINUAL_TRAIN_SPLIT_ID,
            &EPISTEMIC_RSI_TRAIN_WAVE_J_COHORT_SEEDS,
        )
        .unwrap()
        .sealed_contracts
        .len(),
        128
    );

    // Also against the committed lockbox v1 manifest itself.
    let v1_manifest = parse_epistemic_manifest(
        &fs::read(pop_dir_for(EPISTEMIC_LOCKBOX_ID).join("manifest.json")).unwrap(),
        limits,
    )
    .unwrap();
    assert_eq!(
        v1_manifest.cohort_seeds,
        EPISTEMIC_LOCKBOX_V1_COHORT_SEEDS.to_vec()
    );
    for meta in &v1_manifest.episodes {
        assert!(!v2_fps.contains(&meta.normalized_fingerprint));
        assert!(!v2_hashes.contains(&meta.scenario_hash));
    }

    // Exact baselines: blind 24/96, Dark-Room / stale-trap / over-query 0/96, oracle 96/96.
    for policy in EpistemicPolicyKind::all() {
        let mut rows = Vec::with_capacity(96);
        for c in &sealed.contracts {
            let oracle = EpisodeQueryOracle::new(c);
            let trace =
                run_policy_on_episode(policy, &public_task_for(c), &oracle, "test").unwrap();
            rows.push(check_epistemic_episode(c, &trace));
        }
        let s = summarize_policy_assessments(policy.as_str(), &rows).unwrap();
        assert_eq!(s.planned, 96);
        match policy {
            EpistemicPolicyKind::BlindCommitBaseline => assert_eq!(s.accepted, 24),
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

    // Committed ledger is consumed once with exact Wave J verdict receipt SHA-256.
    let ledger = LockboxLedger::from_json_bytes(&l_bytes, limits).unwrap();
    assert_eq!(ledger.entries.len(), 1);
    assert!(ledger.is_consumed(EPISTEMIC_LOCKBOX_V2_ID));
    assert!(!ledger.is_sealed(EPISTEMIC_LOCKBOX_V2_ID));
    let entry = ledger.entries.get(EPISTEMIC_LOCKBOX_V2_ID).unwrap();
    assert_eq!(entry.lockbox_id, EPISTEMIC_LOCKBOX_V2_ID);
    assert_eq!(entry.population_id, EPISTEMIC_LOCKBOX_V2_ID);
    assert_eq!(
        entry.attempt_id,
        "wave-j-continual-r1-unified1-0ac3ab47-vs-child2-5584fa80"
    );
    assert_eq!(
        entry.root_sha256,
        "5584fa80403a64cdc251a7d04a8959f17e3d778c7021d220afabb5ef116215e5"
    );
    assert_eq!(
        entry.candidate_sha256,
        "0ac3ab478c34e982f15099d35b96acb9f3c4838574c78944a4ff6001522d8381"
    );
    assert_eq!(
        entry.verdict_receipt_sha256,
        "83a4da81c6ae42f0af23c6b4fbad7d18bee7ca5cb5d954a38e73d71c1237997f"
    );
    let ev_dir = repo_root().join("evidence/epistemic-foraging-lockbox-v2-consumption");
    assert_eq!(fs::metadata(ev_dir.join("COMPLETE")).unwrap().len(), 0);
    let ev_verdict = parse_bounded_bytes(
        &fs::read(ev_dir.join("aggregate_verdict.json")).unwrap(),
        limits,
    )
    .unwrap();
    assert_eq!(
        ev_verdict
            .req_field("verdict_receipt_sha256")
            .unwrap()
            .as_str(),
        Some(entry.verdict_receipt_sha256.as_str())
    );
}

#[test]
fn seal_cli_reproduces_v1_and_v2_bytes_and_refuses_unknown_ids() {
    if !sealed_dir().exists() {
        return;
    }
    assert!(epistemic_lockbox_spec("envlab-epistemic-foraging-lockbox-v9").is_err());
    let temp = Temp::new();

    for (id, extra_args) in [
        (EPISTEMIC_LOCKBOX_ID, vec![]),
        (
            EPISTEMIC_LOCKBOX_V2_ID,
            vec!["--lockbox-id", EPISTEMIC_LOCKBOX_V2_ID],
        ),
    ] {
        let pop = temp.0.join(format!("{id}-pop"));
        let prot = temp.0.join(format!("{id}-prot"));
        let mut args = vec!["seal-epistemic-foraging-lockbox"];
        args.extend(extra_args.iter().copied());
        args.push("--population-dir");
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_environment-lab"));
        cmd.args(&args).arg(&pop).arg("--sealed-dir").arg(&prot);
        let out = cmd.output().unwrap();
        assert!(
            out.status.success(),
            "seal {id} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        for name in ["manifest.json", "public_tasks.json"] {
            assert_eq!(
                fs::read(pop.join(name)).unwrap(),
                fs::read(pop_dir_for(id).join(name)).unwrap(),
                "{id} {name} must be byte-identical to the committed file"
            );
        }
        assert_eq!(
            fs::read(prot.join("sealed_contracts.json")).unwrap(),
            fs::read(sealed_dir_for(id).join("sealed_contracts.json")).unwrap(),
            "{id} sealed_contracts.json must be byte-identical to the committed file"
        );
        assert_eq!(
            fs::read(pop.join("lockbox_ledger.json")).unwrap(),
            to_pretty_string(&create_sealed_epistemic_ledger(id, id).to_json()).into_bytes()
        );

        // Refuses to overwrite an existing sealed population.
        let again = cmd.output().unwrap();
        assert_eq!(again.status.code(), Some(1));
    }

    let unknown = run_bin(
        &[
            "seal-epistemic-foraging-lockbox",
            "--lockbox-id",
            "envlab-epistemic-foraging-lockbox-v9",
            "--population-dir",
        ],
        &[&temp.0.join("unknown-pop")],
    );
    assert_eq!(unknown.status.code(), Some(2));
    assert!(!temp.0.join("unknown-pop").exists());
}

#[test]
fn v2_cli_export_oracle_anti_forgery_grade_and_single_use_replay_refusal() {
    if !sealed_dir().exists() {
        return;
    }
    let temp = Temp::new();
    let committed_ledger_path = pop_dir().join("lockbox_ledger.json");
    let committed_ledger_before = fs::read(&committed_ledger_path).unwrap();

    let export_dir = temp.0.join("export");
    let exp_out = run_bin(
        &["export-epistemic-foraging-tasks", "--population-dir"],
        &[&pop_dir(), Path::new("--out-dir"), &export_dir],
    );
    assert!(
        exp_out.status.success(),
        "{}",
        String::from_utf8_lossy(&exp_out.stderr)
    );
    assert!(export_dir.join("COMPLETE").is_file());
    let manifest_bytes = fs::read(pop_dir().join("manifest.json")).unwrap();
    let manifest = parse_epistemic_manifest(&manifest_bytes, ParseLimits::default()).unwrap();
    let exported_bytes = fs::read(export_dir.join("tasks.json")).unwrap();
    let exported_val = parse_bounded_bytes(&exported_bytes, ParseLimits::default()).unwrap();
    assert_eq!(
        exported_val.req_field("split_id").unwrap().as_str(),
        Some(EPISTEMIC_LOCKBOX_V2_ID)
    );
    assert_eq!(
        verify_epistemic_public_tasks_zero_leak_manifest(&exported_bytes, &manifest).unwrap(),
        96
    );

    // Anti-forgery: a population copy whose public tasks leak `expected` is refused.
    let public_bytes = fs::read(pop_dir().join("public_tasks.json")).unwrap();
    let forged_pop = temp.0.join("forged-pop");
    fs::create_dir(&forged_pop).unwrap();
    fs::write(forged_pop.join("manifest.json"), &manifest_bytes).unwrap();
    let leaked = String::from_utf8(public_bytes.clone()).unwrap().replacen(
        "\"expected\": {}",
        "\"expected\": {\"decision\": \"x\"}",
        1,
    );
    assert_ne!(leaked.as_bytes(), public_bytes.as_slice());
    fs::write(forged_pop.join("public_tasks.json"), leaked).unwrap();
    let forged_out = temp.0.join("forged-export");
    let forged = run_bin(
        &["export-epistemic-foraging-tasks", "--population-dir"],
        &[&forged_pop, Path::new("--out-dir"), &forged_out],
    );
    assert!(!forged.status.success());
    assert!(!forged_out.exists());

    // Bounded interactive oracle serves the v2 population (lockbox id from manifest).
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
            "{{\"op\":\"probe_tool\",\"episode_id\":\"{}\",\"probe_id\":\"{}\"}}",
            first.episode_id, first.probe_id
        )
        .unwrap();
        writeln!(
            stdin,
            "{{\"op\":\"query_peer\",\"episode_id\":\"envlab-epistemic-foraging-lockbox-v1-c0-e00\",\"peer_id\":\"x\"}}"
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
    assert!(
        lines[2].contains("\"ok\":false"),
        "v1 episode ids are not served"
    );

    // Synthetic submission (parent = blind, child = oracle).
    let mut parent_traces = Vec::with_capacity(96);
    let mut child_traces = Vec::with_capacity(96);
    for c in &sealed.contracts {
        let oracle = EpisodeQueryOracle::new(c);
        let pub_task = public_task_for(c);
        parent_traces.push(
            run_policy_on_episode(
                EpistemicPolicyKind::BlindCommitBaseline,
                &pub_task,
                &oracle,
                "test-attempt-v2",
            )
            .unwrap(),
        );
        child_traces.push(
            run_policy_on_episode(
                EpistemicPolicyKind::EpistemicForagerOracle,
                &pub_task,
                &oracle,
                "test-attempt-v2",
            )
            .unwrap(),
        );
    }
    let submission = EpistemicLockboxSubmission {
        lockbox_id: EPISTEMIC_LOCKBOX_V2_ID.into(),
        population_id: EPISTEMIC_LOCKBOX_V2_ID.into(),
        task_generation: 1,
        attempt_id: "test-attempt-v2".into(),
        parent_sha256: "1".repeat(64),
        child_sha256: "2".repeat(64),
        parent_traces,
        child_traces,
    };
    let sub_path = temp.0.join("submission.json");
    fs::write(&sub_path, to_pretty_string(&submission.to_json())).unwrap();

    // Synthetic temporary sealed ledger copy (never mutates the committed consumed ledger).
    let synthetic_sealed = to_pretty_string(
        &create_sealed_epistemic_ledger(EPISTEMIC_LOCKBOX_V2_ID, EPISTEMIC_LOCKBOX_V2_ID).to_json(),
    )
    .into_bytes();
    let ledger_path = temp.0.join("lockbox_ledger.json");
    fs::write(&ledger_path, &synthetic_sealed).unwrap();

    // Replaying against the committed consumed ledger MUST be refused with rc = 1.
    let committed_replay_out = temp.0.join("grade-committed-replay");
    let g_committed = run_bin(
        &["grade-epistemic-foraging-submission", "--submission"],
        &[
            &sub_path,
            Path::new("--lockbox-ledger"),
            &committed_ledger_path,
            Path::new("--population-dir"),
            &pop_dir(),
            Path::new("--sealed-dir"),
            &sealed_dir(),
            Path::new("--timestamp"),
            Path::new("2026-11-25T04:00:00Z"),
            Path::new("--out-dir"),
            &committed_replay_out,
        ],
    );
    assert_eq!(g_committed.status.code(), Some(1));
    assert!(!committed_replay_out.exists());

    let grade = |sub: &Path, out: &Path| {
        run_bin(
            &["grade-epistemic-foraging-submission", "--submission"],
            &[
                sub,
                Path::new("--lockbox-ledger"),
                &ledger_path,
                Path::new("--population-dir"),
                &pop_dir(),
                Path::new("--sealed-dir"),
                &sealed_dir(),
                Path::new("--timestamp"),
                Path::new("2026-11-25T02:00:00Z"),
                Path::new("--out-dir"),
                out,
            ],
        )
    };

    // Forged submissions are refused before consumption: v1 lockbox id, v1 population id.
    for (field, value) in [
        ("lockbox_id", EPISTEMIC_LOCKBOX_ID),
        ("population_id", EPISTEMIC_LOCKBOX_ID),
    ] {
        let mut forged = submission.clone();
        if field == "lockbox_id" {
            forged.lockbox_id = value.into();
        } else {
            forged.population_id = value.into();
        }
        let forged_path = temp.0.join(format!("forged-{field}.json"));
        fs::write(&forged_path, to_pretty_string(&forged.to_json())).unwrap();
        let forged_out = temp.0.join(format!("grade-forged-{field}"));
        let g = grade(&forged_path, &forged_out);
        assert_eq!(g.status.code(), Some(1), "forged {field} must be refused");
        assert!(!forged_out.exists());
        assert_eq!(fs::read(&ledger_path).unwrap(), synthetic_sealed);
    }

    // First grade succeeds.
    let grade_out_1 = temp.0.join("grade1");
    let g1 = grade(&sub_path, &grade_out_1);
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
        verdict_val.req_field("lockbox_id").unwrap().as_str(),
        Some(EPISTEMIC_LOCKBOX_V2_ID)
    );
    // Blind parent claims success on all 96 but only 24 are correct: 72 forged claims caught.
    assert_eq!(
        verdict_val
            .req_field("total_forged_claims_detected")
            .unwrap()
            .as_u64(),
        Some(72)
    );
    for (arm, accepted) in [("parent_arm", 24), ("child_arm", 96)] {
        assert_eq!(
            verdict_val
                .req_field(arm)
                .unwrap()
                .req_field("accepted")
                .unwrap()
                .as_u64(),
            Some(accepted)
        );
    }
    let receipt_val = parse_bounded_bytes(
        &fs::read(grade_out_1.join("receipt.json")).unwrap(),
        ParseLimits::default(),
    )
    .unwrap();
    EvaluationReceipt::from_json(&receipt_val).unwrap();
    let consumed_bytes = fs::read(&ledger_path).unwrap();
    let updated_ledger =
        LockboxLedger::from_json_bytes(&consumed_bytes, ParseLimits::default()).unwrap();
    assert!(updated_ledger.is_consumed(EPISTEMIC_LOCKBOX_V2_ID));

    // Second replay MUST be refused with rc = 1 and leave the temp ledger unchanged.
    let grade_out_2 = temp.0.join("grade2");
    let g2 = grade(&sub_path, &grade_out_2);
    assert_eq!(g2.status.code(), Some(1));
    assert!(!grade_out_2.exists());
    assert_eq!(fs::read(&ledger_path).unwrap(), consumed_bytes);

    // Committed ledger remains byte-identical and consumed.
    let committed_after = fs::read(&committed_ledger_path).unwrap();
    assert_eq!(committed_after, committed_ledger_before);
    let committed =
        LockboxLedger::from_json_bytes(&committed_after, ParseLimits::default()).unwrap();
    assert!(committed.is_consumed(EPISTEMIC_LOCKBOX_V2_ID));
}

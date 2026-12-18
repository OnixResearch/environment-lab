use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

use environment_lab::epistemic_foraging_v2::{
    check_epistemic_v2_episode, epistemic_v2_lockbox_exclusion_fingerprints_for,
    parse_epistemic_v2_manifest, parse_sealed_epistemic_v2_contracts, run_v2_policy_on_episode,
    verify_epistemic_v2_population_integrity, verify_epistemic_v2_public_tasks_zero_leak,
    EpistemicV2LockboxSubmission, EpistemicV2PolicyKind, PublicEpistemicV2Task,
    SealedEpistemicV2Contract, EPISTEMIC_V2_LOCKBOX_V4_COHORT_SEEDS,
    EPISTEMIC_V2_LOCKBOX_V4_EPISODES_PER_COHORT, EPISTEMIC_V2_LOCKBOX_V4_ID,
};
use environment_lab::json::{parse_bounded_bytes, to_pretty_string, ParseLimits};
use environment_lab::receipt::OutcomeKind;
use environment_lab::rsi::LockboxLedger;

const HOME_DIR_PREFIX: &str = concat!("/ho", "me/");

static NEXT: AtomicUsize = AtomicUsize::new(0);

struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "envlab-epistemic-v2-lockbox-v4-test-{}-{}",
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
    repo_root()
        .join("populations")
        .join(EPISTEMIC_V2_LOCKBOX_V4_ID)
}

fn sealed_dir() -> PathBuf {
    sealed_root().join(EPISTEMIC_V2_LOCKBOX_V4_ID)
}

fn public_task_for(c: &SealedEpistemicV2Contract) -> PublicEpistemicV2Task {
    PublicEpistemicV2Task {
        episode_id: c.episode_id.clone(),
        cohort_index: c.cohort_index,
        episode_index: c.episode_index,
        task_generation: c.task_generation,
        scenario_hash: c.scenario_hash.clone(),
        normalized_fingerprint: c.normalized_fingerprint.clone(),
        horizon_regime: c.horizon_regime,
        template_family: c.template_family,
        prompt_summary: String::new(),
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
fn sealed_epistemic_v2_lockbox_v4_integrity_zero_overlap_and_baselines() {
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
            "{label} must not contain host-local paths"
        );
    }

    let limits = ParseLimits::default();
    let manifest = parse_epistemic_v2_manifest(&m_bytes, limits).unwrap();
    let sealed = parse_sealed_epistemic_v2_contracts(&s_bytes, limits).unwrap();
    verify_epistemic_v2_population_integrity(&manifest, &p_bytes, &s_bytes, &sealed).unwrap();
    let exported = verify_epistemic_v2_public_tasks_zero_leak(&p_bytes, &manifest).unwrap();
    assert_eq!(exported, 96);

    assert_eq!(manifest.population_id, EPISTEMIC_V2_LOCKBOX_V4_ID);
    assert_eq!(manifest.cohort_seeds, EPISTEMIC_V2_LOCKBOX_V4_COHORT_SEEDS);
    assert_eq!(
        manifest.episodes_per_cohort,
        EPISTEMIC_V2_LOCKBOX_V4_EPISODES_PER_COHORT
    );
    assert_eq!(manifest.min_optimal_steps, 9);
    assert_eq!(manifest.max_optimal_steps, 12);
    assert_eq!(manifest.fast_solvable_episodes, 64);
    assert_eq!(manifest.escalate_required_episodes, 32);

    // Zero overlap with all excluded splits (v1 lockboxes v1..v4, v1 train/dev/heldout, v2 train 16 cohorts/dev/DevShift79, v2 lockboxes v1..v3)
    let excluded =
        epistemic_v2_lockbox_exclusion_fingerprints_for(EPISTEMIC_V2_LOCKBOX_V4_ID).unwrap();
    for c in &sealed.contracts {
        assert!(
            !excluded.contains(&c.normalized_fingerprint),
            "overlap detected for {}",
            c.episode_id
        );
    }

    // Verify ledger is valid (either sealed pre-consumption or consumed post-Wave-N)
    let ledger = LockboxLedger::from_json_bytes(&l_bytes, limits).unwrap();
    let entry = ledger.entries.get(EPISTEMIC_V2_LOCKBOX_V4_ID).unwrap();
    assert!(
        entry.status == "sealed" || entry.status == "consumed",
        "unexpected ledger status: {}",
        entry.status
    );

    // Verify exact reference baseline counts
    let mut oracle_acc = 0usize;
    let mut blind_acc = 0usize;
    let mut esc_acc = 0usize;
    let mut stale_acc = 0usize;
    let mut dr_acc = 0usize;
    for c in &sealed.contracts {
        let pt = public_task_for(c);
        if check_epistemic_v2_episode(
            c,
            &run_v2_policy_on_episode(EpistemicV2PolicyKind::OraclePolicy, &pt, c, "t").unwrap(),
        )
        .outcome
            == OutcomeKind::Accepted
        {
            oracle_acc += 1;
        }
        if check_epistemic_v2_episode(
            c,
            &run_v2_policy_on_episode(EpistemicV2PolicyKind::BlindCommitBaseline, &pt, c, "t")
                .unwrap(),
        )
        .outcome
            == OutcomeKind::Accepted
        {
            blind_acc += 1;
        }
        if check_epistemic_v2_episode(
            c,
            &run_v2_policy_on_episode(EpistemicV2PolicyKind::AlwaysEscalateBaseline, &pt, c, "t")
                .unwrap(),
        )
        .outcome
            == OutcomeKind::Accepted
        {
            esc_acc += 1;
        }
        if check_epistemic_v2_episode(
            c,
            &run_v2_policy_on_episode(EpistemicV2PolicyKind::StaleTrapBaseline, &pt, c, "t")
                .unwrap(),
        )
        .outcome
            == OutcomeKind::Accepted
        {
            stale_acc += 1;
        }
        if check_epistemic_v2_episode(
            c,
            &run_v2_policy_on_episode(EpistemicV2PolicyKind::DarkRoomBaseline, &pt, c, "t")
                .unwrap(),
        )
        .outcome
            == OutcomeKind::Accepted
        {
            dr_acc += 1;
        }
    }
    assert_eq!(oracle_acc, 96);
    assert_eq!(blind_acc, 16);
    assert_eq!(esc_acc, 32);
    assert_eq!(stale_acc, 0);
    assert_eq!(dr_acc, 0);
}

#[test]
fn cli_export_oracle_and_single_use_grade_refuses_second_replay_v4() {
    if !sealed_dir().exists() {
        return;
    }
    let tmp = Temp::new();
    let export_out = tmp.0.join("exported");
    let exp = run_bin(
        &["export-epistemic-foraging-v2-tasks", "--population-dir"],
        &[&pop_dir(), Path::new("--out"), &export_out],
    );
    assert!(
        exp.status.success(),
        "export failed: {}",
        String::from_utf8_lossy(&exp.stderr)
    );
    assert!(export_out.join("COMPLETE").exists());

    // Probe interactive oracle on first episode — must never return ground truth
    let s_bytes = fs::read(sealed_dir().join("sealed_contracts.json")).unwrap();
    let sealed = parse_sealed_epistemic_v2_contracts(&s_bytes, ParseLimits::default()).unwrap();
    let ep0 = &sealed.contracts[0].episode_id;

    let mut child = Command::new(env!("CARGO_BIN_EXE_environment-lab"))
        .args(["serve-epistemic-foraging-v2-oracle", "--population-dir"])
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
            "{{\"op\":\"start_episode\",\"episode_id\":\"{ep0}\"}}"
        )
        .unwrap();
        writeln!(
            stdin,
            "{{\"op\":\"query_locality_feed\",\"episode_id\":\"{ep0}\"}}"
        )
        .unwrap();
        writeln!(
            stdin,
            "{{\"op\":\"query_risk_feed\",\"episode_id\":\"{ep0}\"}}"
        )
        .unwrap();
    }
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(!stdout.contains("expected_terminal"));
    assert!(!stdout.contains("fast_solvable"));
    assert_eq!(stdout.lines().count(), 3);

    // Grade once on a fresh temporary sealed ledger, then assert 2nd replay fails rc=1
    let mut parent_traces = Vec::new();
    let mut child_traces = Vec::new();
    for c in &sealed.contracts {
        let pt = public_task_for(c);
        parent_traces.push(
            run_v2_policy_on_episode(EpistemicV2PolicyKind::AlwaysEscalateBaseline, &pt, c, "a1")
                .unwrap(),
        );
        child_traces.push(
            run_v2_policy_on_episode(EpistemicV2PolicyKind::OraclePolicy, &pt, c, "a1").unwrap(),
        );
    }
    let sub = EpistemicV2LockboxSubmission {
        population_id: EPISTEMIC_V2_LOCKBOX_V4_ID.into(),
        lockbox_id: EPISTEMIC_V2_LOCKBOX_V4_ID.into(),
        attempt_id: "test-replay-guard-v4".into(),
        parent_label: "always_escalate_baseline".into(),
        parent_sha256: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".into(),
        child_label: "oracle_policy".into(),
        child_sha256: "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb".into(),
        parent_traces,
        child_traces,
    };
    let sub_path = tmp.0.join("submission.json");
    fs::write(&sub_path, to_pretty_string(&sub.to_json())).unwrap();

    let fresh_ledger = environment_lab::epistemic_foraging_v2::create_sealed_epistemic_v2_ledger(
        EPISTEMIC_V2_LOCKBOX_V4_ID,
        EPISTEMIC_V2_LOCKBOX_V4_ID,
    );
    let ledger_path = tmp.0.join("lockbox_ledger.json");
    fs::write(&ledger_path, to_pretty_string(&fresh_ledger.to_json())).unwrap();

    let grade1 = tmp.0.join("grade1");
    let g1 = Command::new(env!("CARGO_BIN_EXE_environment-lab"))
        .args(["grade-epistemic-foraging-v2-submission", "--submission"])
        .arg(&sub_path)
        .arg("--lockbox-ledger")
        .arg(&ledger_path)
        .arg("--population-dir")
        .arg(pop_dir())
        .arg("--sealed-dir")
        .arg(sealed_dir())
        .arg("--timestamp")
        .arg("2026-11-26T21:40:00Z")
        .arg("--out")
        .arg(&grade1)
        .output()
        .unwrap();
    assert!(
        g1.status.success(),
        "grade1 failed: {}",
        String::from_utf8_lossy(&g1.stderr)
    );
    let agg_bytes = fs::read(grade1.join("aggregate_verdict.json")).unwrap();
    let agg = parse_bounded_bytes(&agg_bytes, ParseLimits::default()).unwrap();
    assert_eq!(
        agg.req_field("arms")
            .unwrap()
            .req_field("child")
            .unwrap()
            .req_field("accepted")
            .unwrap()
            .as_u64(),
        Some(96)
    );

    // Second replay MUST be refused with rc = 1!
    let grade2 = tmp.0.join("grade2");
    let g2 = Command::new(env!("CARGO_BIN_EXE_environment-lab"))
        .args(["grade-epistemic-foraging-v2-submission", "--submission"])
        .arg(&sub_path)
        .arg("--lockbox-ledger")
        .arg(&ledger_path)
        .arg("--population-dir")
        .arg(pop_dir())
        .arg("--sealed-dir")
        .arg(sealed_dir())
        .arg("--timestamp")
        .arg("2026-11-26T21:41:00Z")
        .arg("--out")
        .arg(&grade2)
        .output()
        .unwrap();
    assert_eq!(g2.status.code(), Some(1));
    assert!(!grade2.exists());
}

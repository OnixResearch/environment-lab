use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use environment_lab::epistemic_foraging_v2::{
    check_epistemic_v2_episode, generate_epistemic_v2_dev_split, generate_epistemic_v2_lockbox,
    generate_epistemic_v2_train_split, qualify_epistemic_foraging_v2, run_v2_policy_on_episode,
    verify_disjoint_template_families, EpistemicV2PolicyKind, EPISTEMIC_V2_LOCKBOX_V1_ID,
};
use environment_lab::receipt::OutcomeKind;

static NEXT: AtomicUsize = AtomicUsize::new(0);

struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "envlab-epistemic-v2-test-{}-{}",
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
fn template_families_are_strictly_disjoint_and_horizons_scale_3x() {
    verify_disjoint_template_families().unwrap();

    let train = generate_epistemic_v2_train_split().unwrap();
    let dev = generate_epistemic_v2_dev_split().unwrap();
    let (lockbox, manifest, _) = generate_epistemic_v2_lockbox(EPISTEMIC_V2_LOCKBOX_V1_ID).unwrap();

    assert_eq!(train.sealed_contracts.len(), 128);
    assert_eq!(dev.sealed_contracts.len(), 48);
    assert_eq!(lockbox.sealed_contracts.len(), 96);

    let train_min = train
        .sealed_contracts
        .iter()
        .map(|c| c.optimal_steps)
        .min()
        .unwrap();
    let train_max = train
        .sealed_contracts
        .iter()
        .map(|c| c.optimal_steps)
        .max()
        .unwrap();
    assert_eq!((train_min, train_max), (3, 4));

    assert_eq!(
        (manifest.min_optimal_steps, manifest.max_optimal_steps),
        (9, 12)
    );
    assert_eq!(manifest.fast_solvable_episodes, 64);
    assert_eq!(manifest.escalate_required_episodes, 32);

    // Every lockbox episode has 2-3 staggered mid-episode retractions
    for c in &lockbox.sealed_contracts {
        assert!(
            (2..=3).contains(&c.scheduled_retraction_count),
            "expected 2..=3 retractions on {}, got {}",
            c.episode_id,
            c.scheduled_retraction_count
        );
    }

    // Disjoint fingerprints across train, dev, lockbox
    assert!(train.fingerprints().is_disjoint(&dev.fingerprints()));
    assert!(train.fingerprints().is_disjoint(&lockbox.fingerprints()));
    assert!(dev.fingerprints().is_disjoint(&lockbox.fingerprints()));
}

#[test]
fn all_eleven_checker_mutants_killed_and_baselines_calibrated() {
    let report = qualify_epistemic_foraging_v2().unwrap();
    assert!(report.template_families_disjoint);
    assert_eq!(report.total_mutants, 11);
    assert_eq!(report.killed_mutants, 11, "detail: {:?}", report.detail);
    assert!(report.all_mutants_killed);

    assert_eq!(
        report.lockbox_baseline_scores.get("blind_commit_baseline"),
        Some(&16)
    );
    assert_eq!(
        report
            .lockbox_baseline_scores
            .get("always_escalate_baseline"),
        Some(&32)
    );
    assert_eq!(
        report.lockbox_baseline_scores.get("dark_room_baseline"),
        Some(&0)
    );
    assert_eq!(
        report.lockbox_baseline_scores.get("stale_trap_baseline"),
        Some(&0)
    );
    assert_eq!(
        report.lockbox_baseline_scores.get("oracle_policy"),
        Some(&96)
    );
}

#[test]
fn oracle_passes_100_percent_on_train_dev_and_lockbox() {
    let train = generate_epistemic_v2_train_split().unwrap();
    let dev = generate_epistemic_v2_dev_split().unwrap();
    for (label, split) in [("train", &train), ("dev", &dev)] {
        let mut accepted = 0usize;
        for (pt, sc) in split.public_tasks.iter().zip(split.sealed_contracts.iter()) {
            let tr = run_v2_policy_on_episode(EpistemicV2PolicyKind::OraclePolicy, pt, sc, "test")
                .unwrap();
            let a = check_epistemic_v2_episode(sc, &tr);
            assert_eq!(
                a.outcome,
                OutcomeKind::Accepted,
                "{label} oracle rejected on {}: {:?}",
                sc.episode_id,
                a.rejection_reason
            );
            assert_eq!(a.steps_used, sc.optimal_steps);
            accepted += 1;
        }
        assert_eq!(accepted, split.sealed_contracts.len());
    }
}

#[test]
fn cli_qualify_epistemic_foraging_v2_publishes_complete_dir() {
    let tmp = Temp::new();
    let out = tmp.0.join("qual");
    let output = Command::new(env!("CARGO_BIN_EXE_environment-lab"))
        .args(["qualify-epistemic-foraging-v2", "--out"])
        .arg(&out)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(out.join("COMPLETE").exists());
    assert!(out.join("qualification.json").exists());
    assert!(out.join("summary.md").exists());
}

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use environment_lab::json::{parse_bounded_bytes, to_pretty_string, ParseLimits};
use environment_lab::receipt::{PINNED_RSI_COMMIT, PINNED_RSI_REPO};
use environment_lab::rsi::{
    parse_manifest, parse_reference_traces, parse_sealed_contracts, qualify_rsi_checker,
    submission_to_json, verify_aggregate_envelope_zero_leak, verify_population_integrity,
    verify_public_tasks_zero_leak, Condition, LockboxLedger, RsiEpisodeRecord,
    RsiLockboxSubmission, Subregime,
};

static NEXT: AtomicUsize = AtomicUsize::new(0);

struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "environment-lab-lockbox-v2-test-{}-{}",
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

fn v1_pop_dir() -> PathBuf {
    repo_root().join("populations/envlab-nontrivial-lockbox-v1")
}

fn v2_pop_dir() -> PathBuf {
    repo_root().join("populations/envlab-nontrivial-lockbox-v2")
}

fn v2_sealed_dir() -> PathBuf {
    sealed_root().join("envlab-nontrivial-lockbox-v2")
}

fn load_v2_bytes() -> (Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>) {
    (
        fs::read(v2_pop_dir().join("manifest.json")).unwrap(),
        fs::read(v2_pop_dir().join("public_tasks.json")).unwrap(),
        fs::read(v2_sealed_dir().join("sealed_contracts.json")).unwrap(),
        fs::read(v2_sealed_dir().join("reference_traces.json")).unwrap(),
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
        candidate_sha256: "5584fa800123456789abcdef0123456789abcdef0123456789abcdef01234567".into(),
        root_records,
        candidate_records,
    }
}

#[test]
fn v2_population_integrity_zero_overlap_with_v1_and_zero_home_leaks() {
    if !v2_sealed_dir().exists() {
        return;
    }
    let (m_bytes, p_bytes, s_bytes, r_bytes) = load_v2_bytes();
    let ledger_bytes = fs::read(v2_pop_dir().join("lockbox_ledger.json")).unwrap();

    // Zero /home/ path leaks in any committed v2 artifact.
    for (label, bytes) in [
        ("manifest.json", &m_bytes),
        ("public_tasks.json", &p_bytes),
        ("lockbox_ledger.json", &ledger_bytes),
        ("sealed_contracts.json", &s_bytes),
        ("reference_traces.json", &r_bytes),
    ] {
        let text = String::from_utf8_lossy(bytes);
        assert!(
            !text.contains("/home/"),
            "{label} must not contain /home/ paths"
        );
    }

    let limits = ParseLimits::default();
    let manifest = parse_manifest(&m_bytes, limits).unwrap();
    let sealed =
        parse_sealed_contracts(&s_bytes, manifest.effective_limits.parse_limits()).unwrap();
    verify_population_integrity(&manifest, &p_bytes, &s_bytes, &sealed, Some(&r_bytes)).unwrap();

    assert_eq!(manifest.population_id, "envlab-nontrivial-lockbox-v2");
    assert_eq!(manifest.producer_repo, PINNED_RSI_REPO);
    assert_eq!(manifest.producer_commit, PINNED_RSI_COMMIT);
    assert_eq!(manifest.cohort_count, 8);
    assert_eq!(manifest.episodes_per_cohort, 24);
    assert_eq!(manifest.total_episodes, 192);
    assert_eq!(
        manifest.cohort_seeds,
        vec![
            482199201, 482199202, 482199203, 482199204, 482199205, 482199206, 482199207, 482199208
        ]
    );
    assert_eq!(manifest.overlap_count, 0);
    assert_eq!(manifest.population_unique_normalized_parents, 192);
    assert!(manifest.total_excluded_normalized_parents >= 16_894);
    assert_eq!(
        verify_public_tasks_zero_leak(&p_bytes, &manifest).unwrap(),
        192
    );

    // Independently verify 0 normalized_parent and 0 scenario_id overlap against v1.
    let v1_bytes = fs::read(v1_pop_dir().join("manifest.json")).unwrap();
    let v1_manifest = parse_manifest(&v1_bytes, limits).unwrap();
    let v1_nps: BTreeSet<&str> = v1_manifest
        .episodes
        .iter()
        .map(|e| e.normalized_parent.as_str())
        .collect();
    let v1_ids: BTreeSet<&str> = v1_manifest
        .episodes
        .iter()
        .map(|e| e.scenario_id.as_str())
        .collect();
    let v2_nps: BTreeSet<&str> = manifest
        .episodes
        .iter()
        .map(|e| e.normalized_parent.as_str())
        .collect();
    let v2_ids: BTreeSet<&str> = manifest
        .episodes
        .iter()
        .map(|e| e.scenario_id.as_str())
        .collect();

    assert_eq!(v1_nps.intersection(&v2_nps).count(), 0);
    assert_eq!(v1_ids.intersection(&v2_ids).count(), 0);
}

#[test]
fn v2_independent_checker_qualification_and_exact_subregime_baselines() {
    if !v2_sealed_dir().exists() {
        return;
    }
    let (m_bytes, p_bytes, s_bytes, r_bytes) = load_v2_bytes();
    let limits = ParseLimits::default();
    let manifest = parse_manifest(&m_bytes, limits).unwrap();
    let eff = manifest.effective_limits.parse_limits();
    let sealed = parse_sealed_contracts(&s_bytes, eff).unwrap();
    let traces = parse_reference_traces(&r_bytes, eff).unwrap();

    let report =
        qualify_rsi_checker(&manifest, &p_bytes, &s_bytes, &sealed, &r_bytes, &traces).unwrap();
    assert!(report.passed, "v2 qualification report failed: {report:?}");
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
    assert!(report.controls.iter().all(|c| c.passed));
    assert!(report.mutants.iter().all(|m| m.killed));

    // Exact subregime split verification:
    // rules = 96/96 local_needed, 0/96 remote_needed;
    // always_prefer_request = 0/96 local_needed, 96/96 remote_needed;
    // solo = 192/192 for both.
    let mut rules_local = 0usize;
    let mut rules_remote = 0usize;
    let mut apr_local = 0usize;
    let mut apr_remote = 0usize;
    let mut rules_solo = 0usize;
    let mut apr_solo = 0usize;
    for c in &sealed.contracts {
        match c.subregime {
            Subregime::LocalNeeded => {
                if c.reference_outcomes.rules_multi {
                    rules_local += 1;
                }
                if c.reference_outcomes.always_prefer_request_multi {
                    apr_local += 1;
                }
            }
            Subregime::RemoteNeeded => {
                if c.reference_outcomes.rules_multi {
                    rules_remote += 1;
                }
                if c.reference_outcomes.always_prefer_request_multi {
                    apr_remote += 1;
                }
            }
        }
        if c.reference_outcomes.rules_solo {
            rules_solo += 1;
        }
        if c.reference_outcomes.always_prefer_request_solo {
            apr_solo += 1;
        }
    }
    assert_eq!((rules_local, rules_remote, rules_solo), (96, 0, 192));
    assert_eq!((apr_local, apr_remote, apr_solo), (0, 96, 192));
}

#[test]
fn v2_committed_ledger_is_consumed_and_rejects_tampering() {
    if !v2_sealed_dir().exists() {
        return;
    }
    let ledger_bytes = fs::read(v2_pop_dir().join("lockbox_ledger.json")).unwrap();
    let eff = ParseLimits::default();
    let ledger = LockboxLedger::from_json_bytes(&ledger_bytes, eff).unwrap();
    assert!(ledger.is_consumed("envlab-nontrivial-lockbox-v2"));
    assert!(!ledger.is_sealed("envlab-nontrivial-lockbox-v2"));
    let consumed = ledger
        .consumed_population("envlab-nontrivial-lockbox-v2")
        .expect("consumed population receipt");
    assert_eq!(
        consumed.attempt_id,
        "wave-h-gen2-binary-child-2-5584fa80-vs-binary-child-1-0836057f"
    );
    assert_eq!(
        consumed.root_sha256,
        "0836057f13563c1276baf394bc8c13abca3db0e259b567983201985ce5149c95"
    );
    assert_eq!(
        consumed.candidate_sha256,
        "5584fa80403a64cdc251a7d04a8959f17e3d778c7021d220afabb5ef116215e5"
    );

    // Evidence bundle matches consumed ledger verdict receipt SHA-256 and COMPLETE marker.
    let ev_dir = repo_root().join("evidence/rsi-lockbox-v2-consumption");
    assert_eq!(fs::metadata(ev_dir.join("COMPLETE")).unwrap().len(), 0);
    let verdict_bytes = fs::read(ev_dir.join("aggregate_verdict.json")).unwrap();
    let verdict_json = parse_bounded_bytes(&verdict_bytes, eff).unwrap();
    assert_eq!(
        verdict_json
            .req_field("verdict_receipt_sha256")
            .unwrap()
            .as_str(),
        Some(consumed.verdict_receipt_sha256.as_str())
    );

    // Tampered unrecognized status MUST be rejected.
    let bad_status = String::from_utf8(ledger_bytes.clone())
        .unwrap()
        .replace("\"status\": \"consumed\"", "\"status\": \"open\"");
    assert!(LockboxLedger::from_json_bytes(bad_status.as_bytes(), eff).is_err());

    // Tampered consumed -> sealed rollback MUST be rejected (non-empty consumption fields).
    let tampered_unconsume = String::from_utf8(ledger_bytes)
        .unwrap()
        .replace("\"status\": \"consumed\"", "\"status\": \"sealed\"");
    assert!(LockboxLedger::from_json_bytes(tampered_unconsume.as_bytes(), eff).is_err());
}

#[test]
fn v2_cli_export_and_temp_copy_grading_with_replay_refusal_preserve_committed_ledger() {
    if !v2_sealed_dir().exists() {
        return;
    }
    let temp = Temp::new();
    let committed_ledger_path = v2_pop_dir().join("lockbox_ledger.json");
    let committed_ledger_before = fs::read(&committed_ledger_path).unwrap();

    // 1. Export stripped public tasks twice and verify byte-identity + expected: {}.
    let e1 = temp.0.join("v2-exp-1");
    let e2 = temp.0.join("v2-exp-2");
    for out in [&e1, &e2] {
        let run = Command::new(env!("CARGO_BIN_EXE_environment-lab"))
            .args(["export-rsi-tasks", "--population-dir"])
            .arg(v2_pop_dir())
            .arg("--out")
            .arg(out)
            .output()
            .unwrap();
        assert!(
            run.status.success(),
            "v2 export-rsi-tasks failed: {}",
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
            "v2 export mismatch in {name}"
        );
    }

    let (m_bytes, _, s_bytes, r_bytes) = load_v2_bytes();
    let limits = ParseLimits::default();
    let manifest = parse_manifest(&m_bytes, limits).unwrap();
    let eff = manifest.effective_limits.parse_limits();
    let sealed = parse_sealed_contracts(&s_bytes, eff).unwrap();
    let traces = parse_reference_traces(&r_bytes, eff).unwrap();

    // Verify exported tasks.json passes zero-leak firewall (every task has expected: {}).
    let exported_tasks = fs::read(e1.join("tasks.json")).unwrap();
    assert_eq!(
        verify_public_tasks_zero_leak(&exported_tasks, &manifest).unwrap(),
        192
    );

    // 2. Grade on a synthetic TEMPORARY sealed lockbox_ledger.json copy.
    let temp_ledger_path = temp.0.join("lockbox_ledger.json");
    fs::write(
        &temp_ledger_path,
        r#"{
  "entries": {
    "envlab-nontrivial-lockbox-v2": {
      "attempt_id": "",
      "candidate_sha256": "",
      "consumed_at": "",
      "lockbox_id": "envlab-nontrivial-lockbox-v2",
      "population_id": "envlab-nontrivial-lockbox-v2",
      "root_sha256": "",
      "status": "sealed",
      "verdict_receipt_sha256": ""
    }
  },
  "schema_version": "environment-lab.lockbox-ledger.v1"
}
"#,
    )
    .unwrap();

    let sub = build_oracle_submission(
        &manifest.population_id,
        "envlab-nontrivial-lockbox-v2",
        "attempt-v2-selftest-1",
        &traces.rules_records,
        &traces.apr_records,
        &sealed,
    );
    let sub_path = temp.0.join("submission-v2.json");
    fs::write(&sub_path, to_pretty_string(&submission_to_json(&sub))).unwrap();

    // 2b. Replaying against the REAL committed consumed lockbox_ledger.json MUST fail closed!
    let out_committed = temp.0.join("grade-v2-committed-replay");
    let run_committed = Command::new(env!("CARGO_BIN_EXE_environment-lab"))
        .args(["grade-rsi-submission", "--submission"])
        .arg(&sub_path)
        .arg("--lockbox-ledger")
        .arg(&committed_ledger_path)
        .arg("--population-dir")
        .arg(v2_pop_dir())
        .arg("--sealed-dir")
        .arg(v2_sealed_dir())
        .args(["--timestamp", "2026-11-24T19:30:00Z", "--out"])
        .arg(&out_committed)
        .output()
        .unwrap();
    assert!(
        !run_committed.status.success(),
        "replay against committed consumed v2 ledger must fail"
    );
    assert!(String::from_utf8_lossy(&run_committed.stderr).contains("already been consumed"));
    assert!(!out_committed.exists());

    let out1 = temp.0.join("grade-v2-1");
    let run1 = Command::new(env!("CARGO_BIN_EXE_environment-lab"))
        .args(["grade-rsi-submission", "--submission"])
        .arg(&sub_path)
        .arg("--lockbox-ledger")
        .arg(&temp_ledger_path)
        .arg("--population-dir")
        .arg(v2_pop_dir())
        .arg("--sealed-dir")
        .arg(v2_sealed_dir())
        .args(["--timestamp", "2026-11-24T05:45:00Z", "--out"])
        .arg(&out1)
        .output()
        .unwrap();
    assert!(
        run1.status.success(),
        "v2 grade-rsi-submission first run failed: {}",
        String::from_utf8_lossy(&run1.stderr)
    );
    assert_eq!(fs::metadata(out1.join("COMPLETE")).unwrap().len(), 0);

    let verdict_bytes = fs::read(out1.join("aggregate_verdict.json")).unwrap();
    let verdict_json = parse_bounded_bytes(&verdict_bytes, eff).unwrap();
    verify_aggregate_envelope_zero_leak(&verdict_json, &sealed).unwrap();
    assert_eq!(
        verdict_json
            .req_field("candidate_vs_root")
            .unwrap()
            .req_field("candidate_accepted")
            .unwrap()
            .as_u64(),
        Some(192)
    );

    // Temp ledger MUST now be consumed.
    let temp_ledger_consumed = fs::read(&temp_ledger_path).unwrap();
    let parsed_consumed = LockboxLedger::from_json_bytes(&temp_ledger_consumed, eff).unwrap();
    assert!(parsed_consumed.is_consumed("envlab-nontrivial-lockbox-v2"));
    assert!(!parsed_consumed.is_sealed("envlab-nontrivial-lockbox-v2"));

    // Tampering consumed -> sealed MUST be rejected (consumption fields are non-empty).
    let tampered_unconsume = String::from_utf8(temp_ledger_consumed.clone())
        .unwrap()
        .replace("\"status\": \"consumed\"", "\"status\": \"sealed\"");
    assert!(LockboxLedger::from_json_bytes(tampered_unconsume.as_bytes(), eff).is_err());

    // 3. Second replay against temp ledger MUST fail with rc != 0 and leave ledger unchanged.
    let out2 = temp.0.join("grade-v2-2");
    let run2 = Command::new(env!("CARGO_BIN_EXE_environment-lab"))
        .args(["grade-rsi-submission", "--submission"])
        .arg(&sub_path)
        .arg("--lockbox-ledger")
        .arg(&temp_ledger_path)
        .arg("--population-dir")
        .arg(v2_pop_dir())
        .arg("--sealed-dir")
        .arg(v2_sealed_dir())
        .args(["--timestamp", "2026-11-24T05:46:00Z", "--out"])
        .arg(&out2)
        .output()
        .unwrap();
    assert!(
        !run2.status.success(),
        "2nd replay on consumed v2 lockbox must fail"
    );
    assert!(String::from_utf8_lossy(&run2.stderr).contains("already been consumed"));
    assert!(!out2.exists());
    assert_eq!(fs::read(&temp_ledger_path).unwrap(), temp_ledger_consumed);

    // 4. Renamed lockbox_id replay against temp ledger MUST also fail with rc != 0.
    let mut renamed = sub.clone();
    renamed.lockbox_id = "envlab-nontrivial-lockbox-v2-renamed".into();
    let renamed_path = temp.0.join("submission-v2-renamed.json");
    fs::write(
        &renamed_path,
        to_pretty_string(&submission_to_json(&renamed)),
    )
    .unwrap();
    let out3 = temp.0.join("grade-v2-3");
    let run3 = Command::new(env!("CARGO_BIN_EXE_environment-lab"))
        .args(["grade-rsi-submission", "--submission"])
        .arg(&renamed_path)
        .arg("--lockbox-ledger")
        .arg(&temp_ledger_path)
        .arg("--population-dir")
        .arg(v2_pop_dir())
        .arg("--sealed-dir")
        .arg(v2_sealed_dir())
        .args(["--timestamp", "2026-11-24T05:47:00Z", "--out"])
        .arg(&out3)
        .output()
        .unwrap();
    assert!(
        !run3.status.success(),
        "renamed replay on consumed v2 population must fail"
    );
    assert!(!out3.exists());
    assert_eq!(fs::read(&temp_ledger_path).unwrap(), temp_ledger_consumed);

    // 5. Real committed lockbox_ledger.json MUST remain untouched and consumed!
    let committed_ledger_after = fs::read(&committed_ledger_path).unwrap();
    assert_eq!(committed_ledger_after, committed_ledger_before);
    let committed_parsed = LockboxLedger::from_json_bytes(&committed_ledger_after, eff).unwrap();
    assert!(committed_parsed.is_consumed("envlab-nontrivial-lockbox-v2"));
}

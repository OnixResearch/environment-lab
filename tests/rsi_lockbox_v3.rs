use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use environment_lab::json::{parse_bounded_bytes, to_pretty_string, JsonValue, ParseLimits};
use environment_lab::receipt::{PINNED_RSI_COMMIT, PINNED_RSI_REPO};
use environment_lab::rsi::{
    parse_manifest, parse_reference_traces, parse_sealed_contracts, qualify_rsi_checker,
    submission_to_json, verify_aggregate_envelope_zero_leak, verify_population_integrity,
    verify_public_tasks_zero_leak, Condition, LockboxLedger, RsiEpisodeRecord,
    RsiLockboxSubmission, Subregime,
};
use environment_lab::sha256::sha256_hex;

const V3_ID: &str = "envlab-nontrivial-lockbox-v3";

/// Absolute home-directory prefix that committed artifacts must never contain.
const HOME_DIR_PREFIX: &str = concat!("/ho", "me/");

static NEXT: AtomicUsize = AtomicUsize::new(0);

struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "environment-lab-lockbox-v3-test-{}-{}",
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

fn pop_dir(version: &str) -> PathBuf {
    repo_root().join(format!("populations/envlab-nontrivial-lockbox-{version}"))
}

fn v3_pop_dir() -> PathBuf {
    pop_dir("v3")
}

fn v3_sealed_dir() -> PathBuf {
    sealed_root().join("envlab-nontrivial-lockbox-v3")
}

fn load_v3_bytes() -> (Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>) {
    (
        fs::read(v3_pop_dir().join("manifest.json")).unwrap(),
        fs::read(v3_pop_dir().join("public_tasks.json")).unwrap(),
        fs::read(v3_sealed_dir().join("sealed_contracts.json")).unwrap(),
        fs::read(v3_sealed_dir().join("reference_traces.json")).unwrap(),
    )
}

fn audit_u64(manifest_json: &JsonValue, key: &str) -> u64 {
    manifest_json
        .req_field("disjointness_audit")
        .unwrap()
        .req_field(key)
        .unwrap()
        .as_u64()
        .unwrap()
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
        root_sha256: "1".repeat(64),
        candidate_sha256: "2".repeat(64),
        root_records,
        candidate_records,
    }
}

#[test]
fn v3_population_integrity_sha_commitments_zero_overlap_and_zero_home_leaks() {
    if !v3_sealed_dir().exists() {
        return;
    }
    let (m_bytes, p_bytes, s_bytes, r_bytes) = load_v3_bytes();
    let ledger_bytes = fs::read(v3_pop_dir().join("lockbox_ledger.json")).unwrap();

    for (label, bytes) in [
        ("manifest.json", &m_bytes),
        ("public_tasks.json", &p_bytes),
        ("lockbox_ledger.json", &ledger_bytes),
        ("sealed_contracts.json", &s_bytes),
        ("reference_traces.json", &r_bytes),
    ] {
        let text = String::from_utf8_lossy(bytes);
        assert!(
            !text.contains(HOME_DIR_PREFIX),
            "{label} must not contain home-directory paths"
        );
    }

    let limits = ParseLimits::default();
    let manifest = parse_manifest(&m_bytes, limits).unwrap();
    let sealed =
        parse_sealed_contracts(&s_bytes, manifest.effective_limits.parse_limits()).unwrap();
    verify_population_integrity(&manifest, &p_bytes, &s_bytes, &sealed, Some(&r_bytes)).unwrap();

    // Raw-file SHA-256 commitments recorded in the manifest.
    assert_eq!(manifest.public_tasks_sha256, sha256_hex(&p_bytes));
    assert_eq!(manifest.sealed_contracts_sha256, sha256_hex(&s_bytes));
    assert_eq!(manifest.reference_traces_sha256, sha256_hex(&r_bytes));

    assert_eq!(manifest.population_id, V3_ID);
    assert_eq!(manifest.producer_repo, PINNED_RSI_REPO);
    assert_eq!(manifest.producer_commit, PINNED_RSI_COMMIT);
    assert!(manifest.lockbox_single_use);
    assert_eq!(manifest.cohort_count, 8);
    assert_eq!(manifest.episodes_per_cohort, 24);
    assert_eq!(manifest.total_episodes, 192);
    assert_eq!(
        manifest.cohort_seeds,
        (582199201..=582199208).collect::<Vec<u64>>()
    );
    assert_eq!(manifest.overlap_count, 0);
    assert_eq!(manifest.population_unique_normalized_parents, 192);
    assert!(manifest.total_excluded_normalized_parents >= 17_086);
    assert_eq!(
        verify_public_tasks_zero_leak(&p_bytes, &manifest).unwrap(),
        192
    );

    // Exact 50/50 subregime balance and scenario-id naming.
    let remote = manifest
        .episodes
        .iter()
        .filter(|e| e.subregime == Subregime::RemoteNeeded)
        .count();
    assert_eq!(remote, 96);
    for e in &manifest.episodes {
        assert_eq!(
            e.scenario_id,
            format!("envlab-nt3-c{}-e{:02}", e.cohort_index, e.episode_index)
        );
    }

    // Every public task is stripped: `expected: {}`.
    let public = parse_bounded_bytes(&p_bytes, limits).unwrap();
    let episodes = public.req_field("episodes").unwrap().as_array().unwrap();
    assert_eq!(episodes.len(), 192);
    for ep in episodes {
        let tasks = ep
            .req_field("scenario")
            .unwrap()
            .req_field("tasks")
            .unwrap()
            .as_array()
            .unwrap();
        assert!(!tasks.is_empty());
        for t in tasks {
            assert!(t
                .req_field("expected")
                .unwrap()
                .as_object()
                .unwrap()
                .is_empty());
        }
    }

    // Recorded disjointness audit: v64 exclusions + lockbox v1 + v2 with three ID kinds.
    let manifest_json = parse_bounded_bytes(&m_bytes, limits).unwrap();
    assert_eq!(audit_u64(&manifest_json, "overlap_count"), 0);
    assert_eq!(audit_u64(&manifest_json, "scenario_id_overlap_count"), 0);
    assert_eq!(audit_u64(&manifest_json, "scenario_hash_overlap_count"), 0);
    let sources = manifest_json
        .req_field("disjointness_audit")
        .unwrap()
        .req_field("excluded_sources")
        .unwrap()
        .as_array()
        .unwrap();
    let names: Vec<&str> = sources
        .iter()
        .map(|s| s.req_field("name").unwrap().as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        vec![
            "weight_compiler_exclusions_v64.json",
            "populations/envlab-nontrivial-lockbox-v1/manifest.json",
            "populations/envlab-nontrivial-lockbox-v2/manifest.json",
        ]
    );
    assert_eq!(
        sources[0].req_field("normalized_parents").unwrap().as_u64(),
        Some(17_086)
    );
    for (idx, version) in [(1usize, "v1"), (2usize, "v2")] {
        let prior = fs::read(pop_dir(version).join("manifest.json")).unwrap();
        assert_eq!(
            sources[idx].req_field("sha256").unwrap().as_str(),
            Some(sha256_hex(&prior).as_str()),
            "recorded sha256 of lockbox {version} manifest must match the committed file"
        );
    }

    // Independently re-verify 0 normalized_parent / scenario_id / scenario_hash overlap
    // against the committed v1 and v2 manifests.
    let ids = |m: &environment_lab::rsi::PopulationManifest| {
        let nps: BTreeSet<String> = m
            .episodes
            .iter()
            .map(|e| e.normalized_parent.clone())
            .collect();
        let sids: BTreeSet<String> = m.episodes.iter().map(|e| e.scenario_id.clone()).collect();
        let shs: BTreeSet<String> = m.episodes.iter().map(|e| e.scenario_hash.clone()).collect();
        (nps, sids, shs)
    };
    let (v3_nps, v3_sids, v3_shs) = ids(&manifest);
    assert_eq!((v3_nps.len(), v3_sids.len(), v3_shs.len()), (192, 192, 192));
    for version in ["v1", "v2"] {
        let prior_bytes = fs::read(pop_dir(version).join("manifest.json")).unwrap();
        let prior = parse_manifest(&prior_bytes, limits).unwrap();
        let (nps, sids, shs) = ids(&prior);
        assert_eq!(
            v3_nps.intersection(&nps).count(),
            0,
            "np overlap vs {version}"
        );
        assert_eq!(
            v3_sids.intersection(&sids).count(),
            0,
            "sid overlap vs {version}"
        );
        assert_eq!(
            v3_shs.intersection(&shs).count(),
            0,
            "hash overlap vs {version}"
        );
        assert!(prior
            .cohort_seeds
            .iter()
            .all(|s| !manifest.cohort_seeds.contains(s)));
    }
}

#[test]
fn v3_independent_checker_qualification_and_exact_subregime_baselines() {
    if !v3_sealed_dir().exists() {
        return;
    }
    let (m_bytes, p_bytes, s_bytes, r_bytes) = load_v3_bytes();
    let limits = ParseLimits::default();
    let manifest = parse_manifest(&m_bytes, limits).unwrap();
    let eff = manifest.effective_limits.parse_limits();
    let sealed = parse_sealed_contracts(&s_bytes, eff).unwrap();
    let traces = parse_reference_traces(&r_bytes, eff).unwrap();

    let report =
        qualify_rsi_checker(&manifest, &p_bytes, &s_bytes, &sealed, &r_bytes, &traces).unwrap();
    assert!(report.passed, "v3 qualification report failed: {report:?}");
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

    let (mut rules_local, mut rules_remote, mut rules_solo) = (0usize, 0usize, 0usize);
    let (mut apr_local, mut apr_remote, mut apr_solo) = (0usize, 0usize, 0usize);
    for c in &sealed.contracts {
        match c.subregime {
            Subregime::LocalNeeded => {
                rules_local += usize::from(c.reference_outcomes.rules_multi);
                apr_local += usize::from(c.reference_outcomes.always_prefer_request_multi);
            }
            Subregime::RemoteNeeded => {
                rules_remote += usize::from(c.reference_outcomes.rules_multi);
                apr_remote += usize::from(c.reference_outcomes.always_prefer_request_multi);
            }
        }
        rules_solo += usize::from(c.reference_outcomes.rules_solo);
        apr_solo += usize::from(c.reference_outcomes.always_prefer_request_solo);
    }
    assert_eq!((rules_local, rules_remote, rules_solo), (96, 0, 192));
    assert_eq!((apr_local, apr_remote, apr_solo), (0, 96, 192));

    // Manifest-declared baselines match the independently recomputed ones.
    let manifest_json = parse_bounded_bytes(&m_bytes, limits).unwrap();
    let baselines = manifest_json.req_field("baselines").unwrap();
    for (policy, local, remote) in [("rules_py", 96, 0), ("always_prefer_request", 0, 96)] {
        let b = baselines.req_field(policy).unwrap();
        let get = |k: &str| b.req_field(k).unwrap().as_u64().unwrap();
        assert_eq!(get("local_needed_multi_accepted"), local);
        assert_eq!(get("remote_needed_multi_accepted"), remote);
        assert_eq!(get("multi_accepted"), 96);
        assert_eq!(get("solo_accepted"), 192);
        assert_eq!(
            b.req_field("rust_parity_defer_invariant")
                .unwrap()
                .as_bool(),
            Some(true)
        );
    }

    // CLI qualification over the v3 directories also passes.
    let temp = Temp::new();
    let out = temp.0.join("qualify-v3");
    let run = Command::new(env!("CARGO_BIN_EXE_environment-lab"))
        .args(["qualify-rsi-checker", "--population-dir"])
        .arg(v3_pop_dir())
        .arg("--sealed-dir")
        .arg(v3_sealed_dir())
        .arg("--out")
        .arg(&out)
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "v3 qualify-rsi-checker failed: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(fs::metadata(out.join("COMPLETE")).unwrap().len(), 0);
}

#[test]
fn v3_committed_ledger_is_consumed_and_rejects_tampering() {
    if !v3_sealed_dir().exists() {
        return;
    }
    let ledger_bytes = fs::read(v3_pop_dir().join("lockbox_ledger.json")).unwrap();
    let eff = ParseLimits::default();
    let ledger = LockboxLedger::from_json_bytes(&ledger_bytes, eff).unwrap();
    assert!(ledger.is_consumed(V3_ID));
    assert!(!ledger.is_sealed(V3_ID));
    let consumed = ledger
        .consumed_population(V3_ID)
        .expect("consumed population receipt");
    assert_eq!(
        consumed.attempt_id,
        "wave-j-continual-r1-unified1-0ac3ab47-vs-child2-5584fa80"
    );
    assert_eq!(
        consumed.root_sha256,
        "5584fa80403a64cdc251a7d04a8959f17e3d778c7021d220afabb5ef116215e5"
    );
    assert_eq!(
        consumed.candidate_sha256,
        "0ac3ab478c34e982f15099d35b96acb9f3c4838574c78944a4ff6001522d8381"
    );
    assert_eq!(
        consumed.verdict_receipt_sha256,
        "d7c200b1adc85ebe3e4b4c4d06005d22af4d401203743a554b69d5324654c9e7"
    );

    let ev_dir = repo_root().join("evidence/rsi-lockbox-v3-consumption");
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
fn v3_cli_export_anti_forgery_and_temp_copy_grading_with_replay_refusal() {
    if !v3_sealed_dir().exists() {
        return;
    }
    let temp = Temp::new();
    let committed_ledger_path = v3_pop_dir().join("lockbox_ledger.json");
    let committed_ledger_before = fs::read(&committed_ledger_path).unwrap();

    // 1. Export stripped public tasks twice: byte-identical and `expected: {}`.
    let e1 = temp.0.join("v3-exp-1");
    let e2 = temp.0.join("v3-exp-2");
    for out in [&e1, &e2] {
        let run = Command::new(env!("CARGO_BIN_EXE_environment-lab"))
            .args(["export-rsi-tasks", "--population-dir"])
            .arg(v3_pop_dir())
            .arg("--out")
            .arg(out)
            .output()
            .unwrap();
        assert!(
            run.status.success(),
            "v3 export-rsi-tasks failed: {}",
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
            "v3 export mismatch in {name}"
        );
    }

    let (m_bytes, p_bytes, s_bytes, r_bytes) = load_v3_bytes();
    let limits = ParseLimits::default();
    let manifest = parse_manifest(&m_bytes, limits).unwrap();
    let eff = manifest.effective_limits.parse_limits();
    let sealed = parse_sealed_contracts(&s_bytes, eff).unwrap();
    let traces = parse_reference_traces(&r_bytes, eff).unwrap();
    let exported_tasks = fs::read(e1.join("tasks.json")).unwrap();
    assert_eq!(
        verify_public_tasks_zero_leak(&exported_tasks, &manifest).unwrap(),
        192
    );

    // 2. Anti-forgery: a population copy whose public tasks leak `expected` is refused.
    let forged_pop = temp.0.join("forged-pop");
    fs::create_dir(&forged_pop).unwrap();
    fs::write(forged_pop.join("manifest.json"), &m_bytes).unwrap();
    let leaked = String::from_utf8(p_bytes.clone()).unwrap().replacen(
        "\"expected\": {}",
        "\"expected\": {\"leak\": \"x\"}",
        1,
    );
    assert_ne!(leaked.as_bytes(), p_bytes.as_slice());
    fs::write(forged_pop.join("public_tasks.json"), leaked).unwrap();
    let forged_out = temp.0.join("forged-export");
    let run = Command::new(env!("CARGO_BIN_EXE_environment-lab"))
        .args(["export-rsi-tasks", "--population-dir"])
        .arg(&forged_pop)
        .arg("--out")
        .arg(&forged_out)
        .output()
        .unwrap();
    assert!(!run.status.success(), "leaky public tasks must be refused");
    assert!(!forged_out.exists());

    // 3. Grade on a synthetic TEMPORARY sealed lockbox_ledger.json copy.
    let temp_ledger_path = temp.0.join("lockbox_ledger.json");
    let synthetic_sealed = r#"{
  "entries": {
    "envlab-nontrivial-lockbox-v3": {
      "attempt_id": "",
      "candidate_sha256": "",
      "consumed_at": "",
      "lockbox_id": "envlab-nontrivial-lockbox-v3",
      "population_id": "envlab-nontrivial-lockbox-v3",
      "root_sha256": "",
      "status": "sealed",
      "verdict_receipt_sha256": ""
    }
  },
  "schema_version": "environment-lab.lockbox-ledger.v1"
}
"#;
    fs::write(&temp_ledger_path, synthetic_sealed).unwrap();
    let sub = build_oracle_submission(
        &manifest.population_id,
        V3_ID,
        "attempt-v3-selftest-1",
        &traces.rules_records,
        &traces.apr_records,
        &sealed,
    );
    let sub_path = temp.0.join("submission-v3.json");
    fs::write(&sub_path, to_pretty_string(&submission_to_json(&sub))).unwrap();

    // 3z. Replaying against the REAL committed consumed lockbox_ledger.json MUST fail closed!
    let out_committed = temp.0.join("grade-v3-committed-replay");
    let run_committed = Command::new(env!("CARGO_BIN_EXE_environment-lab"))
        .args(["grade-rsi-submission", "--submission"])
        .arg(&sub_path)
        .arg("--lockbox-ledger")
        .arg(&committed_ledger_path)
        .arg("--population-dir")
        .arg(v3_pop_dir())
        .arg("--sealed-dir")
        .arg(v3_sealed_dir())
        .args(["--timestamp", "2026-11-25T04:00:00Z", "--out"])
        .arg(&out_committed)
        .output()
        .unwrap();
    assert_eq!(run_committed.status.code(), Some(1));
    assert!(!out_committed.exists());

    let grade = |sub: &PathBuf, out: &PathBuf, ts: &str| {
        Command::new(env!("CARGO_BIN_EXE_environment-lab"))
            .args(["grade-rsi-submission", "--submission"])
            .arg(sub)
            .arg("--lockbox-ledger")
            .arg(&temp_ledger_path)
            .arg("--population-dir")
            .arg(v3_pop_dir())
            .arg("--sealed-dir")
            .arg(v3_sealed_dir())
            .args(["--timestamp", ts, "--out"])
            .arg(out)
            .output()
            .unwrap()
    };

    // 3a. Forged submission (claims a different population) is refused before consumption.
    let mut wrong_pop = sub.clone();
    wrong_pop.population_id = "envlab-nontrivial-lockbox-v2".into();
    let wrong_pop_path = temp.0.join("submission-v3-wrong-pop.json");
    fs::write(
        &wrong_pop_path,
        to_pretty_string(&submission_to_json(&wrong_pop)),
    )
    .unwrap();
    let out_wrong = temp.0.join("grade-v3-wrong-pop");
    let run_wrong = grade(&wrong_pop_path, &out_wrong, "2026-11-25T01:00:00Z");
    assert!(!run_wrong.status.success());
    assert!(!out_wrong.exists());
    assert_eq!(
        fs::read(&temp_ledger_path).unwrap(),
        synthetic_sealed.as_bytes()
    );

    // 3b. First grade succeeds and consumes the temp ledger.
    let out1 = temp.0.join("grade-v3-1");
    let run1 = grade(&sub_path, &out1, "2026-11-25T01:01:00Z");
    assert!(
        run1.status.success(),
        "v3 grade-rsi-submission first run failed: {}",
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
    let temp_ledger_consumed = fs::read(&temp_ledger_path).unwrap();
    let parsed_consumed = LockboxLedger::from_json_bytes(&temp_ledger_consumed, eff).unwrap();
    assert!(parsed_consumed.is_consumed(V3_ID));
    assert!(!parsed_consumed.is_sealed(V3_ID));

    // 4. Second replay MUST be refused with rc = 1 and leave the temp ledger unchanged.
    let out2 = temp.0.join("grade-v3-2");
    let run2 = grade(&sub_path, &out2, "2026-11-25T01:02:00Z");
    assert_eq!(run2.status.code(), Some(1), "2nd replay must exit 1");
    assert!(String::from_utf8_lossy(&run2.stderr).contains("already been consumed"));
    assert!(!out2.exists());
    assert_eq!(fs::read(&temp_ledger_path).unwrap(), temp_ledger_consumed);

    // 5. Renamed lockbox_id replay is also refused.
    let mut renamed = sub.clone();
    renamed.lockbox_id = "envlab-nontrivial-lockbox-v3-renamed".into();
    let renamed_path = temp.0.join("submission-v3-renamed.json");
    fs::write(
        &renamed_path,
        to_pretty_string(&submission_to_json(&renamed)),
    )
    .unwrap();
    let out3 = temp.0.join("grade-v3-3");
    let run3 = grade(&renamed_path, &out3, "2026-11-25T01:03:00Z");
    assert_eq!(run3.status.code(), Some(1));
    assert!(!out3.exists());
    assert_eq!(fs::read(&temp_ledger_path).unwrap(), temp_ledger_consumed);

    // 6. Committed ledger is untouched and remains consumed.
    let committed_after = fs::read(&committed_ledger_path).unwrap();
    assert_eq!(committed_after, committed_ledger_before);
    let committed = LockboxLedger::from_json_bytes(&committed_after, eff).unwrap();
    assert!(committed.is_consumed(V3_ID));
}
